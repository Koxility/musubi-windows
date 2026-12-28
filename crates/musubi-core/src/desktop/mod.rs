//! What Musubi tells Windows: media controls, notifications, the tray and more. Everything
//! here is optional: where a service is missing, the app works the same, just less integrated.

mod autostart;
mod inhibit;
mod instance;
mod media;
pub(crate) mod notify;
mod tray;

pub use autostart::forget_autostart;
pub use instance::Instance;
pub use tray::TrayIcon;

use tokio::sync::broadcast::{Receiver, error::RecvError};

use crate::{Core, CoreEvent};

/// The next event, or `None` once the core is gone.
async fn next(events: &mut Receiver<CoreEvent>) -> Option<CoreEvent> {
    loop {
        match events.recv().await {
            Ok(event) => return Some(event),
            // The next position report brings everything up to date again.
            Err(RecvError::Lagged(_)) => {}
            Err(RecvError::Closed) => return None,
        }
    }
}

impl Core {
    /// Offers playback to the media controls of Windows and keeps the screen on while a
    /// video plays. Only for a running window, not for commands such as `musubi-cli sync`.
    pub fn join_desktop(&self) {
        tokio::spawn(media::run(
            self.subscribe(),
            std::sync::Arc::downgrade(&self.inner),
        ));
        tokio::spawn(inhibit::run(self.subscribe()));
    }
}
