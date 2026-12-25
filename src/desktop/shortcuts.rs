//! The global shortcut. On Plasma through KGlobalAccel, which asks nothing and says when the keys are let go; elsewhere through
//! the portal.
use futures::StreamExt;
use std::collections::HashMap;
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};
use zbus::{
    zvariant::{OwnedObjectPath, OwnedValue, Value},
    Connection, MatchRule, MessageStream,
};

const SERVICE: &str = "org.freedesktop.portal.Desktop";
const ROOT: &str = "/org/freedesktop/portal/desktop";
const IFACE: &str = "org.freedesktop.portal.GlobalShortcuts";

const ACCEL: &str = "org.kde.kglobalaccel";
const COMPONENT: &str = "io.github.skydive_linux";
const TALK: &str = "talk";
const STOP: &str = "stop";
/// `Qt::Key_Escape`.
const ESCAPE: i32 = 0x0100_0000;

#[derive(Clone, Debug, PartialEq)]
pub enum ShortcutEvent {
    Pressed,
    Released,
    Escape,
    /// Another program has these keys, or nobody here can listen to them.
    Refused(String),
}

enum Order {
    Keys(String),
    Escape(bool),
}

#[derive(Clone)]
pub struct Shortcuts(UnboundedSender<Order>);

impl Shortcuts {
    pub fn spawn(tx: UnboundedSender<ShortcutEvent>, keys: String) -> Self {
        let (orders, receiver) = unbounded_channel();
        let _ = std::thread::Builder::new().name("global-shortcuts".into()).spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
            rt.block_on(async {
                let is_plasma = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_ascii_uppercase().contains("KDE");
                let done = if is_plasma { run_plasma(&tx, receiver, keys).await } else { run_portal(&tx, &keys).await };
                if let Err(e) = done {
                    let _ = tx.send(ShortcutEvent::Refused(e.to_string()));
                }
            });
        });
        Self(orders)
    }

    pub fn set(&self, keys: &str) {
        let _ = self.0.send(Order::Keys(keys.to_owned()));
    }

    /// Esc is taken from the programs only while there is something to stop.
    pub fn take_escape(&self, on: bool) {
        let _ = self.0.send(Order::Escape(on));
    }
}

/// "CTRL+ALT+space" as Qt counts it.
pub fn qt_key(keys: &str) -> Option<i32> {
    let mut number = 0;
    let mut parts = keys.split('+').map(str::trim).peekable();
    while let Some(part) = parts.next() {
        let lower = part.to_ascii_lowercase();
        if parts.peek().is_some() {
            number |= match lower.as_str() {
                "ctrl" | "control" => 0x0400_0000,
                "shift" => 0x0200_0000,
                "alt" => 0x0800_0000,
                "meta" | "super" | "logo" => 0x1000_0000,
                _ => return None,
            };
            continue;
        }
        let mut letters = part.chars();
        number |= match (letters.next()?, letters.next()) {
            (c, None) => c.to_uppercase().next()? as i32,
            _ if lower == "space" => 0x20,
            _ if lower.starts_with('f') => 0x0100_0030 + lower[1..].parse::<i32>().ok().filter(|n| (1..=24).contains(n))? - 1,
            _ => match lower.as_str() {
                "escape" => ESCAPE,
                "tab" => 0x0100_0001,
                "backspace" => 0x0100_0003,
                "return" | "enter" => 0x0100_0004,
                "insert" => 0x0100_0006,
                "pause" => 0x0100_0008,
                "print" => 0x0100_0009,
                "home" => 0x0100_0010,
                "end" => 0x0100_0011,
                "pageup" => 0x0100_0016,
                "pagedown" => 0x0100_0017,
                _ => return None,
            },
        };
    }
    (number != 0).then_some(number)
}

/// Up to four keys, one after the other.
type Sequence = (Vec<i32>,);

async fn set_keys(bus: &Connection, action: &[&str; 4], key: i32) -> zbus::Result<bool> {
    let keys: Vec<Sequence> = if key == 0 { Vec::new() } else { vec![(vec![key, 0, 0, 0],)] };
    accel(bus, "doRegister", &(action.to_vec(),)).await?;
    // Present, and these keys rather than the ones of last time.
    let given: Vec<Sequence> = accel(bus, "setShortcutKeys", &(action.to_vec(), keys, 2u32 | 4u32)).await?.body().deserialize()?;
    Ok(key == 0 || given.iter().any(|(k,)| k.first() == Some(&key)))
}

async fn accel<B: serde::Serialize + zbus::zvariant::DynamicType>(bus: &Connection, method: &str, body: &B) -> zbus::Result<zbus::Message> {
    bus.call_method(Some(ACCEL), "/kglobalaccel", Some("org.kde.KGlobalAccel"), method, body).await
}

async fn run_plasma(tx: &UnboundedSender<ShortcutEvent>, mut orders: UnboundedReceiver<Order>, keys: String) -> zbus::Result<()> {
    let bus = Connection::session().await?;
    let talk = [COMPONENT, TALK, "Skydive Linux", "Skydive ile konuş"];
    let stop = [COMPONENT, STOP, "Skydive Linux", "Durdur"];
    let refused = |keys: &str| ShortcutEvent::Refused(format!("{keys} kısayolu kullanılamıyor. Ayarlar'dan başka bir tane seçin."));
    let rule = MatchRule::builder().msg_type(zbus::message::Type::Signal).interface("org.kde.kglobalaccel.Component")?.build();
    let mut signals = MessageStream::for_match_rule(rule, &bus, None).await?;
    if !set_keys(&bus, &talk, qt_key(&keys).unwrap_or(0)).await? {
        let _ = tx.send(refused(&keys));
    }
    loop {
        tokio::select! {
            order = orders.recv() => match order {
                Some(Order::Keys(keys)) => {
                    if !set_keys(&bus, &talk, qt_key(&keys).unwrap_or(0)).await.unwrap_or(false) {
                        let _ = tx.send(refused(&keys));
                    }
                }
                Some(Order::Escape(true)) => {
                    let _ = set_keys(&bus, &stop, ESCAPE).await;
                }
                Some(Order::Escape(false)) => {
                    let _ = accel(&bus, "unregister", &(COMPONENT, STOP)).await;
                }
                None => {
                    // The keys belong to the programs again.
                    let _ = accel(&bus, "setInactive", &(talk.to_vec(),)).await;
                    return Ok(());
                }
            },
            message = signals.next() => {
                let Some(Ok(message)) = message else { return Ok(()) };
                let Ok((component, action, _)) = message.body().deserialize::<(String, String, i64)>() else { continue };
                if component != COMPONENT {
                    continue;
                }
                let is_press = message.header().member().is_some_and(|m| m.as_str() == "globalShortcutPressed");
                let is_release = message.header().member().is_some_and(|m| m.as_str() == "globalShortcutReleased");
                let event = match action.as_str() {
                    TALK if is_press => ShortcutEvent::Pressed,
                    TALK if is_release => ShortcutEvent::Released,
                    STOP if is_press => ShortcutEvent::Escape,
                    _ => continue,
                };
                let _ = tx.send(event);
            }
        }
    }
}

async fn run_portal(tx: &UnboundedSender<ShortcutEvent>, keys: &str) -> zbus::Result<()> {
    let bus = Connection::session().await?;
    let rule_resp = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(SERVICE)?
        .interface("org.freedesktop.portal.Request")?
        .member("Response")?
        .build();
    let mut responses = MessageStream::for_match_rule(rule_resp, &bus, None).await?;

    let rule_act = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(SERVICE)?
        .interface(IFACE)?
        .build();
    let mut activated = MessageStream::for_match_rule(rule_act, &bus, None).await?;

    let tok = || format!("skydive_{}", uuid::Uuid::new_v4().simple());
    let mut create_opts: HashMap<&str, Value<'_>> = HashMap::new();
    let h1 = tok();
    let s1 = tok();
    create_opts.insert("handle_token", Value::from(h1.as_str()));
    create_opts.insert("session_handle_token", Value::from(s1.as_str()));

    let reply = bus
        .call_method(Some(SERVICE), ROOT, Some(IFACE), "CreateSession", &create_opts)
        .await?;
    let req_path: OwnedObjectPath = reply.body().deserialize()?;
    let session_path = wait_session_handle(&mut responses, &req_path).await?;

    let mut about: HashMap<&str, Value<'_>> = HashMap::new();
    about.insert("description", Value::from("Skydive Linux ile konuş"));
    about.insert("preferred_trigger", Value::from(keys));
    let shortcuts: Vec<(&str, HashMap<&str, Value<'_>>)> = vec![(TALK, about)];

    let mut bind_opts: HashMap<&str, Value<'_>> = HashMap::new();
    let h2 = tok();
    bind_opts.insert("handle_token", Value::from(h2.as_str()));

    let bind_reply = bus
        .call_method(
            Some(SERVICE),
            ROOT,
            Some(IFACE),
            "BindShortcuts",
            &(&session_path, shortcuts, "", bind_opts),
        )
        .await?;
    let bind_req: OwnedObjectPath = bind_reply.body().deserialize()?;
    let _ = wait_response(&mut responses, &bind_req).await;

    while let Some(Ok(msg)) = activated.next().await {
        if let Ok((sess, id, _ts, _opts)) =
            msg.body()
                .deserialize::<(OwnedObjectPath, String, u64, HashMap<String, OwnedValue>)>()
        {
            if sess != session_path {
                continue;
            }
            let member = msg.header().member().map(|m| m.to_string()).unwrap_or_default();
            match member.as_str() {
                "Activated" if id == TALK => drop(tx.send(ShortcutEvent::Pressed)),
                "Deactivated" if id == TALK => drop(tx.send(ShortcutEvent::Released)),
                _ => {}
            }
        }
    }
    Ok(())
}

async fn wait_response(
    stream: &mut MessageStream,
    expected_path: &OwnedObjectPath,
) -> Option<(u32, HashMap<String, OwnedValue>)> {
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(15);
    loop {
        let msg = tokio::time::timeout_at(deadline, stream.next()).await.ok()??.ok()?;
        let header = msg.header();
        if header.path() == Some(expected_path) {
            return msg.body().deserialize().ok();
        }
    }
}

async fn wait_session_handle(
    stream: &mut MessageStream,
    expected_path: &OwnedObjectPath,
) -> zbus::Result<OwnedObjectPath> {
    let (code, mut props) = wait_response(stream, expected_path)
        .await
        .ok_or_else(|| zbus::Error::Failure("GlobalShortcuts yanıtı alınamadı".into()))?;
    if code != 0 {
        return Err(zbus::Error::Failure("GlobalShortcuts reddedildi".into()));
    }
    let handle_val = props
        .remove("session_handle")
        .ok_or_else(|| zbus::Error::Failure("session_handle eksik".into()))?;
    let handle_str: String = handle_val
        .try_into()
        .map_err(|_| zbus::Error::Failure("Geçersiz session_handle".into()))?;
    OwnedObjectPath::try_from(handle_str)
        .map_err(|_| zbus::Error::Failure("Geçersiz ObjectPath".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_as_qt_counts_them() {
        assert_eq!(qt_key("CTRL+ALT+space"), Some(0x0c00_0020));
        assert_eq!(qt_key("CTRL+SHIFT+v"), Some(0x0600_0056));
        assert_eq!(qt_key("Meta+F5"), Some(0x1100_0034));
        assert_eq!(qt_key("escape"), Some(ESCAPE));
        assert_eq!(qt_key(""), None);
        assert_eq!(qt_key("Hyper+x"), None);
        assert_eq!(qt_key("CTRL+nothing"), None);
    }
}
