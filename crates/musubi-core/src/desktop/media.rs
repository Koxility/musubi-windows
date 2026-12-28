//! Media keys and the media controls of Windows, which it shows next to the volume and on
//! the lock screen.

use std::path::{Path, PathBuf};
use std::sync::Weak;
use std::time::Duration;

use tokio::runtime::Handle;
use tokio::sync::broadcast::Receiver;
use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Media::Playback::MediaPlayer;
use windows::Media::{
    MediaPlaybackStatus, MediaPlaybackType, PlaybackPositionChangeRequestedEventArgs,
    SystemMediaTransportControls, SystemMediaTransportControlsButton as Button,
    SystemMediaTransportControlsButtonPressedEventArgs,
    SystemMediaTransportControlsTimelineProperties,
};
use windows::Storage::StorageFile;
use windows::Storage::Streams::RandomAccessStreamReference;
use windows::core::{HSTRING, Result};

use super::next;
use crate::inner::Inner;
use crate::{Core, CoreEvent, PlaybackState, PlayerCommand};

const ART_TIMEOUT: Duration = Duration::from_secs(5);

/// The two lines Windows shows: the episode above its series. A movie has only one.
fn lines(state: &PlaybackState) -> (&str, &str) {
    match &state.episode {
        Some(episode) => (episode, &state.name),
        None => (&state.name, ""),
    }
}

fn command(button: Button) -> Option<PlayerCommand> {
    match button {
        Button::Play => Some(PlayerCommand::SetPaused(false)),
        Button::Pause => Some(PlayerCommand::SetPaused(true)),
        Button::Stop => Some(PlayerCommand::Stop),
        Button::Next => Some(PlayerCommand::Next),
        Button::Previous => Some(PlayerCommand::Previous),
        _ => None,
    }
}

fn span(secs: f64) -> TimeSpan {
    Duration::try_from_secs_f64(secs)
        .ok()
        .and_then(|span| span.try_into().ok())
        .unwrap_or_default()
}

fn send(runtime: &Handle, inner: &Weak<Inner>, command: PlayerCommand) {
    if let Some(inner) = inner.upgrade() {
        runtime.spawn(async move {
            if let Err(error) = (Core { inner }).player_command(command).await {
                tracing::debug!(%error, "a media key had no effect");
            }
        });
    }
}

struct Controls {
    /// Never plays anything. It is how a program without a UWP window gets the controls.
    _player: MediaPlayer,
    transport: SystemMediaTransportControls,
}

impl Controls {
    /// Has to be called within the runtime, which carries out what the buttons ask for.
    fn new(inner: &Weak<Inner>) -> Result<Self> {
        let player = MediaPlayer::new()?;
        // Otherwise the player answers the buttons itself.
        player.CommandManager()?.SetIsEnabled(false)?;
        let transport = player.SystemMediaTransportControls()?;
        transport.SetIsPlayEnabled(true)?;
        transport.SetIsPauseEnabled(true)?;
        transport.SetIsStopEnabled(true)?;

        let (runtime, target) = (Handle::current(), inner.clone());
        transport.ButtonPressed(&TypedEventHandler::<
            _,
            SystemMediaTransportControlsButtonPressedEventArgs,
        >::new(move |_, args| {
            if let Some(command) = command(args.ok()?.Button()?) {
                send(&runtime, &target, command);
            }
            Ok(())
        }))?;
        let (runtime, target) = (Handle::current(), inner.clone());
        transport.PlaybackPositionChangeRequested(&TypedEventHandler::<
            _,
            PlaybackPositionChangeRequestedEventArgs,
        >::new(move |_, args| {
            let position = args.ok()?.RequestedPlaybackPosition()?;
            // Before the start is no place to go to.
            let position = Duration::try_from(position).unwrap_or_default();
            let command = PlayerCommand::SeekAbsolute(position.as_secs_f64());
            send(&runtime, &target, command);
            Ok(())
        }))?;
        Ok(Self {
            _player: player,
            transport,
        })
    }

    /// Names what plays. Drops the cover, which belongs to what played before.
    fn show_title(&self, state: &PlaybackState) -> Result<()> {
        let display = self.transport.DisplayUpdater()?;
        display.ClearAll()?;
        display.SetType(MediaPlaybackType::Video)?;
        let (title, subtitle) = lines(state);
        let video = display.VideoProperties()?;
        video.SetTitle(&HSTRING::from(title))?;
        video.SetSubtitle(&HSTRING::from(subtitle))?;
        display.Update()
    }

    async fn show_cover(&self, path: &Path) -> Result<()> {
        let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path))?.await?;
        let display = self.transport.DisplayUpdater()?;
        display.SetThumbnail(&RandomAccessStreamReference::CreateFromFile(&file)?)?;
        display.Update()
    }

    fn show_progress(&self, state: &PlaybackState) -> Result<()> {
        self.transport.SetIsEnabled(true)?;
        self.transport.SetPlaybackStatus(if state.paused {
            MediaPlaybackStatus::Paused
        } else {
            MediaPlaybackStatus::Playing
        })?;
        self.transport.SetIsNextEnabled(state.has_next)?;
        self.transport.SetIsPreviousEnabled(state.has_previous)?;
        let end = span(state.duration.unwrap_or(state.position));
        let timeline = SystemMediaTransportControlsTimelineProperties::new()?;
        timeline.SetStartTime(span(0.0))?;
        timeline.SetMinSeekTime(span(0.0))?;
        timeline.SetEndTime(end)?;
        timeline.SetMaxSeekTime(end)?;
        timeline.SetPosition(span(state.position))?;
        self.transport.UpdateTimelineProperties(&timeline)
    }

    fn hide(&self) -> Result<()> {
        self.transport
            .SetPlaybackStatus(MediaPlaybackStatus::Closed)?;
        self.transport.SetIsEnabled(false)
    }
}

/// The cover of what plays, once it is in the image cache.
async fn cover(inner: &Weak<Inner>, library_id: &str) -> Option<PathBuf> {
    let core = Core {
        inner: inner.upgrade()?,
    };
    tokio::time::timeout(ART_TIMEOUT, core.poster(library_id))
        .await
        .ok()?
        .ok()
}

/// Shows up while something plays, and only then, so Windows does not list an idle Musubi
/// among its players.
pub(super) async fn run(mut events: Receiver<CoreEvent>, inner: Weak<Inner>) {
    let mut shown: Option<(Controls, String)> = None;
    while let Some(event) = next(&mut events).await {
        match event {
            CoreEvent::Playback(state) => {
                let (controls, item) = match &mut shown {
                    Some(shown) => shown,
                    None => match Controls::new(&inner) {
                        Ok(controls) => shown.insert((controls, String::new())),
                        // For example on the N editions, which come without media features.
                        Err(error) => {
                            tracing::warn!(%error, "no media controls on this computer");
                            return;
                        }
                    },
                };
                if let Err(error) = controls.show_progress(&state) {
                    tracing::debug!(%error, "the media controls were not updated");
                }
                if *item == state.item_id {
                    continue;
                }
                item.clone_from(&state.item_id);
                if let Err(error) = controls.show_title(&state) {
                    tracing::debug!(%error, "the media controls show no title");
                }
                if let Some(path) = cover(&inner, &state.library_id).await
                    && let Err(error) = controls.show_cover(&path).await
                {
                    tracing::debug!(%error, "the media controls show no cover");
                }
            }
            CoreEvent::PlaybackEnded => {
                if let Some((controls, _)) = shown.take()
                    && let Err(error) = controls.hide()
                {
                    tracing::debug!(%error, "the media controls did not close");
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing() -> PlaybackState {
        PlaybackState {
            item_id: "ab-12".into(),
            library_id: "s1".into(),
            name: "Frieren".into(),
            episode: Some("S1:E3 · Killing Magic".into()),
            position: 10.0,
            duration: Some(1440.0),
            paused: false,
            has_next: true,
            has_previous: false,
        }
    }

    #[test]
    fn an_episode_stands_above_its_series() {
        let mut state = playing();
        assert_eq!(lines(&state), ("S1:E3 · Killing Magic", "Frieren"));
        state.episode = None;
        assert_eq!(lines(&state), ("Frieren", ""));
    }

    #[test]
    fn only_buttons_that_are_offered_do_something() {
        assert!(matches!(
            command(Button::Pause),
            Some(PlayerCommand::SetPaused(true))
        ));
        assert!(matches!(command(Button::Next), Some(PlayerCommand::Next)));
        assert!(command(Button::Record).is_none());
    }

    #[test]
    fn an_impossible_position_counts_as_the_start() {
        assert_eq!(
            Duration::try_from(span(1.5)).unwrap(),
            Duration::from_millis(1500)
        );
        assert_eq!(Duration::try_from(span(-1.0)).unwrap(), Duration::ZERO);
        assert_eq!(Duration::try_from(span(f64::NAN)).unwrap(), Duration::ZERO);
    }

    /// Talks to the real service, which some editions of Windows lack.
    #[tokio::test]
    async fn windows_takes_over_what_plays() {
        let Ok(controls) = Controls::new(&Weak::new()) else {
            eprintln!("no media controls on this computer");
            return;
        };
        let state = playing();
        controls.show_title(&state).unwrap();
        controls.show_progress(&state).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let cover = dir.path().join("cover.png");
        image::RgbaImage::new(8, 8).save(&cover).unwrap();
        controls.show_cover(&cover).await.unwrap();
        let display = controls.transport.DisplayUpdater().unwrap();
        assert_eq!(
            display.VideoProperties().unwrap().Title().unwrap(),
            "S1:E3 · Killing Magic"
        );
        controls.hide().unwrap();
    }
}
