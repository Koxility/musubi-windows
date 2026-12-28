//! The tray icon, which is the way back to a Musubi without a window.

use std::cell::RefCell;
use std::sync::Weak;
use std::sync::atomic::Ordering;

use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

use crate::inner::Inner;
use crate::{Core, CoreEvent};

const OPEN: &str = "open";
const QUIT: &str = "quit";

/// The square picture of the tray icon.
#[derive(Debug, Clone)]
pub struct TrayIcon {
    pub size: u32,
    /// Rows of red, green, blue and alpha bytes.
    pub rgba: Vec<u8>,
}

thread_local! {
    /// Windows ties the icon to the thread that made it, so it stays with that thread.
    static SHOWN: RefCell<Option<tray_icon::TrayIcon>> = const { RefCell::new(None) };
}

fn emit(inner: &Weak<Inner>, event: CoreEvent) {
    if let Some(inner) = inner.upgrade() {
        inner.emit(event);
    }
}

fn menu_action(id: &str) -> Option<CoreEvent> {
    match id {
        OPEN => Some(CoreEvent::ShowWindow),
        QUIT => Some(CoreEvent::Quit),
        _ => None,
    }
}

fn click_action(event: &TrayIconEvent) -> Option<CoreEvent> {
    matches!(
        event,
        TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        }
    )
    .then_some(CoreEvent::ShowWindow)
}

fn build(
    icon: Option<TrayIcon>,
) -> Result<tray_icon::TrayIcon, Box<dyn std::error::Error + Send + Sync>> {
    let menu = Menu::new();
    menu.append(&MenuItem::with_id(OPEN, "Open Musubi", true, None))?;
    menu.append(&PredefinedMenuItem::separator())?;
    menu.append(&MenuItem::with_id(QUIT, "Quit", true, None))?;
    let mut builder = TrayIconBuilder::new()
        .with_tooltip("Musubi")
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false);
    if let Some(icon) = icon {
        builder = builder.with_icon(Icon::from_rgba(icon.rgba, icon.size, icon.size)?);
    }
    Ok(builder.build()?)
}

impl Core {
    /// Shows or hides the tray icon, as the settings say. Has to be called on the thread of
    /// the user interface, whose event loop also serves the icon.
    pub fn update_tray(&self, icon: Option<TrayIcon>) {
        SHOWN.with_borrow_mut(|shown| {
            if !self.config().ui.keep_running {
                *shown = None;
            } else if shown.is_none() {
                let inner = std::sync::Arc::downgrade(&self.inner);
                let clicked = inner.clone();
                MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event: MenuEvent| {
                    if let Some(event) = menu_action(event.id.as_ref()) {
                        emit(&inner, event);
                    }
                })));
                TrayIconEvent::set_event_handler(Some(move |event| {
                    if let Some(event) = click_action(&event) {
                        emit(&clicked, event);
                    }
                }));
                match build(icon) {
                    Ok(icon) => *shown = Some(icon),
                    Err(error) => tracing::info!(%error, "no tray icon yet"),
                }
            }
            self.inner
                .tray_shown
                .store(shown.is_some(), Ordering::Relaxed);
        });
    }

    /// Whether closing the window may leave Musubi running: the user wants it, and a tray
    /// icon leads back to it.
    pub fn stays_in_background(&self) -> bool {
        self.config().ui.keep_running && self.inner.tray_shown.load(Ordering::Relaxed)
    }

    /// Tells the user, once, that closing the window did not end Musubi.
    pub fn explain_background(&self) {
        if self.config().ui.background_explained {
            return;
        }
        let sent = super::notify::send(
            "Musubi keeps running",
            "It goes on with downloads and tells you about new episodes. Quit it from its \
             tray icon, or change this in Settings.",
        );
        if let Err(error) = sent {
            tracing::debug!(%error, "Windows shows no notifications");
        }
        if let Err(error) = self.update_config(|c| c.ui.background_explained = true) {
            tracing::warn!(%error, "could not save that the tray was explained");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_opens_and_quits() {
        assert!(matches!(menu_action(OPEN), Some(CoreEvent::ShowWindow)));
        assert!(matches!(menu_action(QUIT), Some(CoreEvent::Quit)));
        assert!(menu_action("other").is_none());
    }

    #[tokio::test]
    async fn without_a_tray_closing_the_window_ends_the_app() {
        let dir = tempfile::tempdir().unwrap();
        let paths = crate::Paths::under(dir.path()).unwrap();
        let core = Core::open(paths, crate::CoreOptions::default())
            .await
            .unwrap();
        assert!(core.config().ui.keep_running, "on by default");
        assert!(!core.stays_in_background(), "nothing leads back to it");

        core.inner.tray_shown.store(true, Ordering::Relaxed);
        assert!(core.stays_in_background());
        core.update_config(|c| c.ui.keep_running = false).unwrap();
        assert!(!core.stays_in_background());
    }
}
