//! Desktop notifications.

use windows::Data::Xml::Dom::XmlDocument;
use windows::UI::Notifications::{
    NotificationSetting, ToastNotification, ToastNotificationManager,
};
use windows::core::HSTRING;

use crate::CoreEvent;
use crate::inner::Inner;

/// The name Windows knows Musubi by. The installer registers it, see `packaging/musubi.wxs`.
const APP_ID: &str = "Koxility.Musubi";

#[derive(Debug, thiserror::Error)]
pub(crate) enum NotifyError {
    #[error(transparent)]
    Windows(#[from] windows::core::Error),
    #[error("notifications are switched off for Musubi")]
    SwitchedOff,
}

/// Text as it may stand between XML tags. Characters XML does not allow are left out.
fn escape(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .fold(String::new(), |mut escaped, c| {
            match c {
                '&' => escaped.push_str("&amp;"),
                '<' => escaped.push_str("&lt;"),
                '>' => escaped.push_str("&gt;"),
                c => escaped.push(c),
            }
            escaped
        })
}

fn toast(title: &str, body: &str) -> windows::core::Result<XmlDocument> {
    let document = XmlDocument::new()?;
    document.LoadXml(&HSTRING::from(format!(
        "<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text>\
         </binding></visual></toast>",
        escape(title),
        escape(body),
    )))?;
    Ok(document)
}

/// Shows a notification, or says why Windows does not.
pub(crate) fn send(title: &str, body: &str) -> Result<(), NotifyError> {
    let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))?;
    // Fails for a copy that was not installed, whose name Windows does not know.
    if notifier.Setting()? != NotificationSetting::Enabled {
        return Err(NotifyError::SwitchedOff);
    }
    notifier.Show(&ToastNotification::CreateToastNotification(&toast(
        title, body,
    )?)?)?;
    Ok(())
}

/// Shows a notification, or a message in the window if Windows shows none.
pub(crate) fn announce(inner: &Inner, title: &str, body: &str) {
    if let Err(error) = send(title, body) {
        tracing::warn!(%error, "Windows shows no notifications");
        inner.emit(CoreEvent::Notice {
            ok: true,
            message: format!("{title}: {body}"),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_cannot_break_the_notification() {
        assert_eq!(escape("<b> & \u{7}co"), "&lt;b&gt; &amp; co");
        let document = toast("K-On! & <Friends>", "S1:E3 · \"Tea\"").unwrap();
        assert_eq!(
            document.InnerText().unwrap(),
            "K-On! & <Friends>S1:E3 · \"Tea\""
        );
    }
}
