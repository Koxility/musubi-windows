//! The update check and where it shows: a small pill in the bar at the top, a
//! button in Settings, and a dialog when the update has to be done by hand.

use iced::widget::{button, column, row, text};
use iced::{Element, Task};
use musubi_core::{InstallKind, Update, UpdateOutcome, Version};

use crate::app::{App, Message};
use crate::{theme, ui, window};

#[derive(Default)]
pub struct State {
    status: Status,
    /// The setup is ready, so the app makes way for it at the next good moment.
    restart: bool,
    manual: Option<Manual>,
}

#[derive(Default)]
enum Status {
    /// Not known yet, or the check failed. Shown like "up to date": nothing to offer.
    #[default]
    Unknown,
    UpToDate,
    Available(Update),
    Installing(Update),
    /// Downloaded; the setup runs once the app has ended.
    Ready,
}

/// What the dialog for an update by hand shows.
struct Manual {
    version: Version,
    page: String,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Checked(Result<Option<Update>, String>),
    Install,
    Finished(Result<UpdateOutcome, String>),
    OpenPage,
    CloseDialog,
}

impl State {
    /// The version that waits to be installed.
    pub fn waiting(&self) -> Option<Version> {
        match &self.status {
            Status::Available(update) | Status::Installing(update) => Some(update.version),
            _ => None,
        }
    }

    /// Closes the dialog; `false` if none was open.
    pub fn close_modal(&mut self) -> bool {
        self.manual.take().is_some()
    }
}

/// Asks for a newer release, once, at startup.
pub fn check(app: &App) -> Task<Message> {
    let core = app.core.clone();
    ui::perform(async move { core.check_for_update().await }, |result| {
        Message::Update(Msg::Checked(result))
    })
}

pub fn update(app: &mut App, msg: Msg) -> Task<Message> {
    match msg {
        Msg::Checked(Ok(Some(update))) => app.updates.status = Status::Available(update),
        Msg::Checked(Ok(None)) => app.updates.status = Status::UpToDate,
        // Being offline is no reason for a notice; the next start asks again.
        Msg::Checked(Err(error)) => tracing::debug!(%error, "the update check failed"),
        Msg::Install => {
            let Status::Available(update) = std::mem::take(&mut app.updates.status) else {
                return Task::none();
            };
            let (core, job) = (app.core.clone(), update.clone());
            app.updates.status = Status::Installing(update);
            return ui::perform(async move { core.install_update(&job).await }, |result| {
                Message::Update(Msg::Finished(result))
            });
        }
        Msg::Finished(result) => {
            let Status::Installing(update) = std::mem::take(&mut app.updates.status) else {
                return Task::none();
            };
            let version = update.version;
            app.updates.status = Status::Available(update);
            match result {
                Ok(UpdateOutcome::Ready) => {
                    app.updates.status = Status::Ready;
                    app.updates.restart = true;
                    app.toast(
                        format!("Musubi {version} is ready. Musubi restarts to install it."),
                        true,
                    );
                }
                Ok(UpdateOutcome::Manual { page }) => {
                    app.updates.manual = Some(Manual { version, page });
                }
                Err(error) => app.toast(error, false),
            }
        }
        Msg::OpenPage => {
            if let Some(manual) = &app.updates.manual
                && let Err(error) = open::that_detached(&manual.page)
            {
                app.toast(format!("Could not open the browser: {error}"), false);
            }
        }
        Msg::CloseDialog => app.updates.manual = None,
    }
    Task::none()
}

/// Makes way for the setup once the user is not in the middle of something. The setup
/// starts the new version.
pub fn tick(app: &mut App) -> Task<Message> {
    if !app.updates.restart || app.is_busy() {
        return Task::none();
    }
    app.updates.restart = false;
    match app.core.prepare_restart(app.window.is_none()) {
        Ok(()) => window::quit(app),
        Err(error) => {
            app.updates.status = Status::Unknown;
            app.toast(error.to_string(), false);
            Task::none()
        }
    }
}

/// The button for Settings: greyed out unless there is an update to install.
pub fn action(state: &State) -> Element<'_, Message> {
    let (label, message) = match &state.status {
        Status::Unknown | Status::UpToDate => ("Up to date".to_owned(), None),
        Status::Available(update) => (
            format!("Update to {}", update.version),
            Some(Message::Update(Msg::Install)),
        ),
        Status::Installing(_) => ("Updating…".to_owned(), None),
        Status::Ready => ("Restarting…".to_owned(), None),
    };
    button(text(label).size(theme::T_SMALL).font(theme::MEDIUM))
        .padding([theme::S2, 14.0])
        .style(theme::info)
        .on_press_maybe(message)
        .into()
}

/// One line under the button's row that says how this copy gets its update.
pub fn hint(state: &State) -> Option<Element<'_, Message>> {
    let Status::Available(update) = &state.status else {
        return None;
    };
    Some(ui::muted(match &update.install {
        InstallKind::Setup => {
            "Downloads the setup, checks it and restarts Musubi to install it.".to_owned()
        }
        InstallKind::Other => "Shows how to update this copy by hand.".to_owned(),
    }))
}

/// How to update by hand, to be laid over the page.
pub fn dialog(app: &App) -> Option<Element<'_, Message>> {
    let manual = app.updates.manual.as_ref()?;
    let body = column![
        ui::muted(
            "This copy was not installed by the setup, so Musubi cannot replace it itself. The \
             release page has the setup and the steps to build Musubi yourself.",
        ),
        row![
            ui::primary("Open release page", Message::Update(Msg::OpenPage)),
            ui::secondary("Close", Message::Update(Msg::CloseDialog)),
        ]
        .spacing(theme::S2),
    ]
    .spacing(theme::S4);
    Some(ui::modal(
        format!("Update to Musubi {}", manual.version),
        520.0,
        body.into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::app;

    #[tokio::test]
    async fn a_setup_that_is_gone_leaves_the_app_running() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = app(dir.path()).await;
        app.setup = None;
        app.updates.status = Status::Ready;
        app.updates.restart = true;
        let _ = tick(&mut app);
        assert!(!app.updates.restart);
        assert!(matches!(app.updates.status, Status::Unknown));
        assert!(app.core.replacement().is_none(), "nothing takes over");
    }
}
