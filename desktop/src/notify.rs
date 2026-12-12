use crate::UiEvent;
use tao::event_loop::EventLoopProxy;
use windows::{
    Data::Xml::Dom::XmlDocument,
    Foundation::TypedEventHandler,
    UI::Notifications::{NotificationSetting, ToastNotification, ToastNotificationManager},
    core::{HSTRING, IInspectable, h},
};

const APP: &HSTRING = h!("Freehand.Desktop");

pub fn parse(message: &str) -> Option<UiEvent> {
    if message.len() > 200 {
        return None;
    }
    let body: serde_json::Value = serde_json::from_str(message).ok()?;
    let id = body["session"].as_str()?;
    if !crate::valid_session(id) {
        return None;
    }
    Some(UiEvent::Notice(id.to_owned(), body["done"].as_bool()?))
}

// Never expose chat text, paths or errors on the lock screen.
pub fn show(
    id: String,
    done: bool,
    proxy: EventLoopProxy<UiEvent>,
) -> windows::core::Result<Option<ToastNotification>> {
    let notifier = ToastNotificationManager::CreateToastNotifierWithId(APP)?;
    match notifier.Setting() {
        Ok(NotificationSetting::Enabled) => (),
        Ok(_) => return Ok(None),
        // Windows creates the per-app setting on the first Show call.
        Err(e) if e.code() == windows::core::HRESULT::from_win32(1168) => (),
        Err(e) => return Err(e),
    }
    let text = if cfg!(test) {
        "Freehand Desktop notification test"
    } else if done {
        "Your reply is ready."
    } else {
        "The task stopped. Open Freehand to check what happened."
    };
    let doc = XmlDocument::new()?;
    doc.LoadXml(&HSTRING::from(format!(r#"<toast><visual><binding template="ToastGeneric"><text>Freehand Desktop</text><text>{text}</text></binding></visual></toast>"#)))?;
    let note = ToastNotification::CreateToastNotification(&doc)?;
    note.Activated(&TypedEventHandler::<ToastNotification, IInspectable>::new(
        move |_, _| {
            let _ = proxy.send_event(UiEvent::OpenSession(id.clone()));
            Ok(())
        },
    ))?;
    #[cfg(test)]
    note.SetTag(h!("fh-test"))?;
    notifier.Show(&note)?;
    Ok(Some(note))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "displays a test notification on a registered Windows desktop"]
    fn toast_reaches_windows() -> windows::core::Result<()> {
        use tao::{event_loop::EventLoopBuilder, platform::windows::EventLoopBuilderExtWindows};
        let events = EventLoopBuilder::<UiEvent>::with_user_event()
            .with_any_thread(true)
            .build();
        let _toast =
            show("sample".into(), true, events.create_proxy())?.expect("Notifications disabled");
        let history = ToastNotificationManager::History()?;
        for _ in 0..20 {
            std::thread::sleep(std::time::Duration::from_millis(250));
            let items = history.GetHistoryWithId(APP)?;
            for i in 0..items.Size()? {
                if items.GetAt(i)?.Tag()? == *h!("fh-test") {
                    return Ok(());
                }
            }
        }
        panic!("Test notification missing from history");
    }
    #[test]
    fn strict_notification_payload() {
        assert!(matches!(
            parse(r#"{"session":"123-ab_cd","done":true}"#),
            Some(UiEvent::Notice(_, true))
        ));
        for bad in [
            r#"{"session":"/x","done":true}"#,
            r#"{"session":"x","done":0}"#,
            r#"{"done":true}"#,
            "{}",
            "null",
        ] {
            assert!(parse(bad).is_none());
        }
    }
}
