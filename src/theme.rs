//! Whether the person has the system dark.
use futures::StreamExt;
use zbus::{zvariant::OwnedValue, Connection, MatchRule, MessageStream};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const SETTINGS: &str = "org.freedesktop.portal.Settings";
const SPACE: &str = "org.freedesktop.appearance";
const NAME: &str = "color-scheme";

/// Tells it now and each time it changes.
pub async fn follow(tell: impl Fn(bool) + Send + 'static) {
    if let Err(e) = watch(&tell).await {
        eprintln!("theme: {e}");
    }
}

async fn watch(tell: &(impl Fn(bool) + Send)) -> zbus::Result<()> {
    let bus = Connection::session().await?;
    let rule = MatchRule::builder().msg_type(zbus::message::Type::Signal).interface(SETTINGS)?.member("SettingChanged")?.build();
    let mut changes = MessageStream::for_match_rule(rule, &bus, None).await?;
    // 1 is dark, 2 is light, 0 is whatever: dark is what this was drawn for.
    let is_dark = |v: OwnedValue| u32::try_from(v).map_or(true, |n| n != 2);
    if let Ok(reply) = bus.call_method(Some(PORTAL), "/org/freedesktop/portal/desktop", Some(SETTINGS), "ReadOne", &(SPACE, NAME)).await {
        tell(is_dark(reply.body().deserialize()?));
    }
    while let Some(change) = changes.next().await {
        if let Ok((space, name, value)) = change?.body().deserialize::<(String, String, OwnedValue)>() {
            if space == SPACE && name == NAME {
                tell(is_dark(value));
            }
        }
    }
    Ok(())
}
