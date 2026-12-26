//! The Bot API over the network.
//!
//! The token is part of every address, so nothing of what the HTTP client
//! says of a failure leaves this file: its errors may carry the address, and
//! each is told over here in words of the bot's own.

use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};
use ureq::Agent;

use crate::api::{Api, Command, Fault, KeyDoes, Me, Outgoing, Update};
use crate::token::Token;

mod wire;

/// Where the Bot API is.
const HOME: &str = "https://api.telegram.org";

/// How long Telegram has to be reached, and an ordinary call to be answered.
const CONNECT: Duration = Duration::from_secs(10);
const WHOLE: Duration = Duration::from_secs(30);
/// How much longer than it was asked to be held a call may take: past that the
/// line is dead - the machine slept, the network changed.
const OVER: Duration = Duration::from_secs(15);
/// How long a file may take to come down.
const FILE: Duration = Duration::from_secs(120);
/// The largest answer read. A hundred updates are far under it.
const ANSWER: u64 = 8 * 1024 * 1024;

/// The longest message, in the units Telegram counts by, and the longest first
/// line of one.
const LONGEST: usize = 4096;
const TITLE: usize = 256;
/// The longest label of a button that is read on a phone at all.
const LABEL: usize = 64;

/// What is asked for of what happens: the rest is not sent.
const HEARD: [&str; 2] = ["message", "callback_query"];

/// The Bot API of one bot.
pub struct Http {
    agent: Agent,
    home: String,
    token: Token,
}

/// Every answer: the thing asked for, or why not.
#[derive(Deserialize)]
struct Answer {
    ok: bool,
    result: Option<Value>,
    error_code: Option<u16>,
    description: Option<String>,
    parameters: Option<Parameters>,
}

#[derive(Deserialize)]
struct Parameters {
    retry_after: Option<u32>,
}

impl Http {
    pub fn new(token: Token) -> Self {
        Self::at(HOME, token)
    }

    /// The API at another address: a server of one's own in front of
    /// Telegram's, or a made-up one in a test.
    pub fn at(home: &str, token: Token) -> Self {
        let agent = Agent::config_builder()
            // A refusal comes with its reason, which is read.
            .http_status_as_error(false)
            // Telegram sends nobody elsewhere, and the token goes nowhere else.
            .max_redirects(0)
            .https_only(home.starts_with("https://"))
            .timeout_connect(Some(CONNECT))
            .build()
            .new_agent();
        Self {
            agent,
            home: home.trim_end_matches('/').to_owned(),
            token,
        }
    }

    fn call(&self, method: &str, body: &Value, within: Duration) -> Result<Value, Fault> {
        let address = format!("{}/bot{}/{method}", self.home, self.token.expose());
        let response = self
            .agent
            .post(&address)
            .config()
            .timeout_global(Some(within))
            .build()
            .content_type("application/json")
            .send(body.to_string())
            .map_err(|cause| fault_of(&cause))?;
        let status = response.status().as_u16();
        let bytes = response
            .into_body()
            .with_config()
            .limit(ANSWER)
            .read_to_vec()
            .map_err(|cause| fault_of(&cause))?;
        self.read(status, &bytes)
    }

    fn read(&self, status: u16, bytes: &[u8]) -> Result<Value, Fault> {
        let answer: Answer = match serde_json::from_slice(bytes) {
            Ok(answer) => answer,
            // The page of a hotel's network, or of a proxy that is down.
            Err(_) => return Err(Fault::Unreachable("something else answered")),
        };
        if answer.ok {
            return Ok(answer.result.unwrap_or_default());
        }
        let retry_after = answer.parameters.and_then(|said| said.retry_after);
        Err(match answer.error_code.unwrap_or(status) {
            // A token that never was is "Not Found": the methods asked for
            // are all there.
            401 | 404 => Fault::Unauthorised,
            403 => Fault::Blocked,
            409 => Fault::Conflict,
            429 => Fault::Flood {
                retry_after: retry_after.unwrap_or(5),
            },
            code if code >= 500 => Fault::Unreachable("it does not answer now"),
            code => Fault::Refused {
                code,
                said: self
                    .token
                    .strike(answer.description.as_deref().unwrap_or("no reason given")),
            },
        })
    }
}

/// What a failure of the client's comes to. Never its own words: they may hold
/// the address, and the address holds the token.
fn fault_of(cause: &ureq::Error) -> Fault {
    Fault::Unreachable(match cause {
        ureq::Error::BodyExceedsLimit(_) => return Fault::TooLarge,
        ureq::Error::Timeout(_) => "no answer in time",
        ureq::Error::HostNotFound => "no such host, or no network",
        ureq::Error::ConnectionFailed | ureq::Error::Io(_) => "the connection failed",
        ureq::Error::Tls(_) | ureq::Error::Rustls(_) => "the connection is not secure",
        ureq::Error::InvalidProxyUrl | ureq::Error::ConnectProxyFailed(_) => "the proxy failed",
        _ => "the call failed",
    })
}

/// `said` no longer than `most` units, cut where a character ends.
fn cut(said: &str, most: usize) -> String {
    if said.encode_utf16().count() <= most {
        return said.to_owned();
    }
    let mut left = most - 1;
    let mut kept: String = said
        .chars()
        .take_while(|one| {
            let takes = one.len_utf16();
            let fits = takes <= left;
            left = left.saturating_sub(takes);
            fits
        })
        .collect();
    kept.push('…');
    kept
}

/// A message as the API takes it. The bold of the title is said by its length
/// and not by marks in the text, so nothing a person wrote can be read as one.
fn body(message: &Outgoing) -> Value {
    let title = message.title.as_deref().map(|title| cut(title, TITLE));
    let text = match (&title, message.text.is_empty()) {
        (Some(title), true) => title.clone(),
        (Some(title), false) => format!("{title}\n{}", message.text),
        (None, _) => message.text.clone(),
    };
    let mut body = json!({
        "text": cut(&text, LONGEST),
        "link_preview_options": { "is_disabled": true },
    });
    if let Some(title) = title {
        body["entities"] = json!([{
            "type": "bold",
            "offset": 0,
            "length": title.encode_utf16().count(),
        }]);
    }
    body
}

fn keys(message: &Outgoing) -> Value {
    let rows: Vec<Vec<Value>> = message
        .buttons
        .iter()
        .map(|row| {
            row.iter()
                .map(|key| {
                    let label = cut(&key.label, LABEL);
                    match &key.does {
                        KeyDoes::Press(data) => json!({ "text": label, "callback_data": data }),
                        KeyDoes::Open(url) => json!({ "text": label, "url": url }),
                    }
                })
                .collect()
        })
        .collect();
    json!({ "inline_keyboard": rows })
}

impl Api for Http {
    fn me(&self) -> Result<Me, Fault> {
        let said = self.call("getMe", &json!({}), WHOLE)?;
        wire::me(said).ok_or(Fault::Unreachable("something else answered"))
    }

    fn updates(&self, offset: Option<i64>, wait: Duration) -> Result<Vec<Update>, Fault> {
        let mut body = json!({ "timeout": wait.as_secs(), "allowed_updates": HEARD });
        if let Some(offset) = offset {
            body["offset"] = json!(offset);
        }
        let said = self.call("getUpdates", &body, wait + OVER)?;
        Ok(wire::updates(said))
    }

    fn send(&self, chat: i64, message: &Outgoing) -> Result<i64, Fault> {
        let mut body = body(message);
        body["chat_id"] = json!(chat);
        if !message.buttons.is_empty() {
            body["reply_markup"] = keys(message);
        } else if !message.standing.is_empty() {
            body["reply_markup"] = json!({
                "keyboard": message.standing,
                "resize_keyboard": true,
                "is_persistent": true,
            });
        }
        let sent = self.call("sendMessage", &body, WHOLE)?;
        Ok(sent["message_id"].as_i64().unwrap_or_default())
    }

    fn edit(&self, chat: i64, message: i64, becomes: &Outgoing) -> Result<(), Fault> {
        let mut body = body(becomes);
        body["chat_id"] = json!(chat);
        body["message_id"] = json!(message);
        body["reply_markup"] = keys(becomes);
        match self.call("editMessageText", &body, WHOLE) {
            // It says so already: the edit before this one went through, and
            // only its answer was lost.
            Err(Fault::Refused { said, .. }) if said.contains("message is not modified") => Ok(()),
            done => done.map(|_| ()),
        }
    }

    fn answer(&self, press: &str, said: Option<&str>) -> Result<(), Fault> {
        let mut body = json!({ "callback_query_id": press });
        if let Some(said) = said {
            // The longest line there is over a chat.
            body["text"] = json!(cut(said, 200));
        }
        self.call("answerCallbackQuery", &body, WHOLE).map(|_| ())
    }

    fn commands(&self, commands: &[Command]) -> Result<(), Fault> {
        let listed: Vec<Value> = commands
            .iter()
            .map(|one| json!({ "command": one.name, "description": cut(&one.says, 256) }))
            .collect();
        self.call("setMyCommands", &json!({ "commands": listed }), WHOLE)
            .map(|_| ())
    }

    fn file(&self, id: &str, most: u64) -> Result<Vec<u8>, Fault> {
        let found = self.call("getFile", &json!({ "file_id": id }), WHOLE);
        let found = match found {
            Err(Fault::Refused { said, .. }) if said.contains("too big") => {
                return Err(Fault::TooLarge);
            }
            found => found?,
        };
        if found["file_size"].as_u64().is_some_and(|size| size > most) {
            return Err(Fault::TooLarge);
        }
        let path = found["file_path"].as_str().unwrap_or_default();
        if !wire::is_path(path) {
            return Err(Fault::Unreachable("something else answered"));
        }
        let address = format!("{}/file/bot{}/{path}", self.home, self.token.expose());
        let response = self
            .agent
            .get(&address)
            .config()
            .timeout_global(Some(FILE))
            .build()
            .call()
            .map_err(|cause| fault_of(&cause))?;
        match response.status().as_u16() {
            200 => {}
            // The path given is good for an hour; asked for again, it is given
            // anew.
            _ => return Err(Fault::Unreachable("the file did not come")),
        }
        response
            .into_body()
            .with_config()
            .limit(most)
            .read_to_vec()
            .map_err(|cause| fault_of(&cause))
    }
}

#[cfg(test)]
mod tests;
