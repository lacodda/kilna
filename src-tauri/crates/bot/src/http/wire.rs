//! What Telegram sends, as it writes it, read into what the bot goes by.
//!
//! Read loosely: Telegram adds fields and kinds of updates as it goes, and one
//! update that cannot be read must not hold up those after it.

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::api::{Account, FileKind, Heard, Me, Message, Press, Sent, Update};

#[derive(Deserialize)]
struct WireUser {
    id: i64,
    #[serde(default)]
    is_bot: bool,
    #[serde(default)]
    first_name: String,
    username: Option<String>,
}

#[derive(Deserialize)]
struct WireChat {
    id: i64,
    #[serde(rename = "type", default)]
    kind: String,
}

#[derive(Deserialize)]
struct WireMessage {
    message_id: i64,
    from: Option<WireUser>,
    chat: WireChat,
    #[serde(default)]
    date: i64,
    text: Option<String>,
    caption: Option<String>,
    media_group_id: Option<String>,
    voice: Option<WireFile>,
    #[serde(default)]
    photo: Vec<WireFile>,
    document: Option<WireFile>,
    /// What else a message can be of: said to be something the bot does not
    /// take, rather than passed over as if it had not come.
    audio: Option<WireFile>,
    video: Option<WireFile>,
    video_note: Option<WireFile>,
    animation: Option<WireFile>,
    sticker: Option<WireFile>,
}

#[derive(Deserialize)]
struct WireFile {
    file_id: String,
    file_size: Option<u64>,
    #[serde(default)]
    duration: u32,
    mime_type: Option<String>,
}

#[derive(Deserialize)]
struct WirePress {
    id: String,
    from: WireUser,
    message: Option<WirePressed>,
    data: Option<String>,
}

/// The message a button was pressed under: an old one comes with little more
/// than its number.
#[derive(Deserialize)]
struct WirePressed {
    message_id: i64,
    chat: WireChat,
}

/// The largest picture Telegram gives a bot.
const LARGEST: u64 = 20 * 1024 * 1024;

pub(super) fn me(said: Value) -> Option<Me> {
    let user: WireUser = serde_json::from_value(said).ok()?;
    user.is_bot.then(|| Me {
        id: user.id,
        username: user.username.unwrap_or(user.first_name),
    })
}

/// The updates of an answer, in the order they came. One without a number is
/// no update.
pub(super) fn updates(said: Value) -> Vec<Update> {
    let Value::Array(found) = said else {
        return Vec::new();
    };
    found
        .into_iter()
        .filter_map(|mut one| {
            let id = one.get("update_id")?.as_i64()?;
            let mut part = |key: &str| one.get_mut(key).map(Value::take);
            let what = part("message")
                .and_then(read::<WireMessage>)
                .and_then(message)
                .map(Heard::Message)
                .or_else(|| {
                    part("callback_query")
                        .and_then(read::<WirePress>)
                        .and_then(press)
                        .map(Heard::Press)
                });
            Some(Update { id, what })
        })
        .collect()
}

fn read<T: DeserializeOwned>(value: Value) -> Option<T> {
    serde_json::from_value(value).ok()
}

/// Whether what the API calls the path of a file can stand in an address.
pub(super) fn is_path(path: &str) -> bool {
    !path.is_empty()
        && path.split('/').all(|part| {
            !part.is_empty()
                && part != ".."
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        })
}

/// Who wrote, and nobody when it was a bot: two of them would answer each
/// other for ever.
fn account(user: WireUser) -> Option<Account> {
    (!user.is_bot).then(|| Account {
        id: user.id,
        name: user
            .username
            .map_or(user.first_name, |name| format!("@{name}")),
    })
}

fn message(said: WireMessage) -> Option<Message> {
    let file = |kind: FileKind, file: WireFile| Sent {
        id: file.file_id,
        kind,
        size: file.file_size,
    };
    let picture = |one: &WireFile| {
        one.mime_type
            .as_deref()
            .is_some_and(|mime| mime.starts_with("image/"))
    };
    let found = said
        .voice
        .map(|voice| {
            let seconds = voice.duration;
            file(FileKind::Voice { seconds }, voice)
        })
        // The same picture in several sizes, the largest last.
        .or_else(|| {
            said.photo
                .into_iter()
                .rfind(|one| one.file_size.is_none_or(|size| size <= LARGEST))
                .map(|photo| file(FileKind::Picture, photo))
        })
        .or_else(|| {
            said.document.map(|one| {
                let kind = if picture(&one) {
                    FileKind::Picture
                } else {
                    FileKind::Other
                };
                file(kind, one)
            })
        })
        .or_else(|| {
            [
                said.audio,
                said.video,
                said.video_note,
                said.animation,
                said.sticker,
            ]
            .into_iter()
            .flatten()
            .next()
            .map(|one| file(FileKind::Other, one))
        });
    Some(Message {
        id: said.message_id,
        chat: said.chat.id,
        private: said.chat.kind == "private",
        from: account(said.from?)?,
        at: said.date,
        text: said
            .text
            .or(said.caption)
            .filter(|text| !text.trim().is_empty()),
        file: found,
        album: said.media_group_id,
    })
}

fn press(said: WirePress) -> Option<Press> {
    let under = said.message?;
    Some(Press {
        id: said.id,
        from: account(said.from)?,
        chat: under.chat.id,
        private: under.chat.kind == "private",
        message: under.message_id,
        data: said.data?,
    })
}
