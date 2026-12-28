//! Keeps the screen on while a video plays.

use std::sync::mpsc;

use tokio::sync::broadcast::Receiver;

use super::next;
use crate::CoreEvent;

/// Keeps the screen on until it is dropped. Windows ties the wish to a thread, and tasks
/// move between threads, so it gets one of its own.
struct Inhibition {
    _end: mpsc::Sender<()>,
}

impl Inhibition {
    fn start() -> std::io::Result<Self> {
        let (end, ended) = mpsc::channel::<()>();
        std::thread::Builder::new()
            .name("keep-awake".to_owned())
            .spawn(move || {
                let awake = keepawake::Builder::default()
                    .display(true)
                    .idle(true)
                    .create();
                if let Err(error) = &awake {
                    tracing::warn!(%error, "the screen cannot be kept on");
                }
                // Returns once the sender is gone.
                let _ = ended.recv();
            })?;
        Ok(Self { _end: end })
    }
}

/// Whether the screen has to stay on after `event`; `None` if it says nothing about that.
fn wanted(event: &CoreEvent) -> Option<bool> {
    match event {
        CoreEvent::Playback(state) => Some(!state.paused),
        CoreEvent::PlaybackEnded => Some(false),
        _ => None,
    }
}

pub(super) async fn run(mut events: Receiver<CoreEvent>) {
    let mut active: Option<Inhibition> = None;
    while let Some(event) = next(&mut events).await {
        match (wanted(&event), active.is_some()) {
            (Some(true), false) => match Inhibition::start() {
                Ok(inhibition) => active = Some(inhibition),
                Err(error) => {
                    tracing::warn!(%error, "the screen cannot be kept on");
                    return;
                }
            },
            (Some(false), true) => active = None,
            _ => {}
        }
    }
}
