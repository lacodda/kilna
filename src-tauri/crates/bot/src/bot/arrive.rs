//! What the person sends: brought here, and given to the desk to keep (ADR
//! 0305).

use super::Bot;
use crate::api::{Fault, FileKind, LARGEST, Message, Sent};
use crate::desk::{Arrival, Brought};
use crate::error::Result;
use crate::words::Word;

impl Bot {
    /// Keep what was sent, or say why it was not: nothing sent goes unanswered.
    pub(super) fn arrived(&self, message: &Message) -> Result<()> {
        let refused = |word| self.say(message.chat, self.desk.language().say(word));
        if message.text.is_none() && message.file.is_none() {
            return refused(Word::OnlyThese);
        }
        let file = match message.file.as_ref().map(|file| self.bring(message, file)) {
            None => None,
            Some(Ok(brought)) => Some(brought),
            Some(Err(Missing::Said(word))) => return refused(word),
            Some(Err(Missing::Now(fault))) => return Err(fault.into()),
        };
        // Messages are numbered from one again for another bot.
        let of = format!("{}:{}", self.store.bot()?, message.chat);
        let kept = self.desk.take_in(&Arrival {
            key: format!("{of}:{}", message.id),
            album: message
                .album
                .as_ref()
                .map(|album| format!("{of}:album:{album}")),
            text: message.text.clone(),
            file,
        })?;
        match kept {
            Some(card) => self.put(message.chat, &card),
            None => Ok(()),
        }
    }

    /// What was sent was tried too often: the person is told, for they have it
    /// and kilna does not.
    pub(super) fn not_taken(&self, message: &Message) -> Result<()> {
        let is_owner = self.store.binding()?.is_some_and(|bound| bound.is(message));
        if is_owner {
            self.say(message.chat, self.desk.language().say(Word::NotTakenIn))?;
        }
        Ok(())
    }

    fn bring(&self, message: &Message, file: &Sent) -> std::result::Result<Brought, Missing> {
        let kind = match file.kind {
            FileKind::Other => return Err(Missing::Said(Word::OnlyThese)),
            kind => kind,
        };
        if file.size.is_some_and(|size| size > LARGEST) {
            return Err(Missing::Said(Word::TooLarge));
        }
        let bytes = self
            .api
            .file(&file.id, LARGEST)
            .map_err(|fault| match fault {
                Fault::TooLarge => Missing::Said(Word::TooLarge),
                Fault::Refused { .. } => Missing::Said(Word::NotTakenIn),
                fault => Missing::Now(fault),
            })?;
        let (name, ending) = match kind {
            FileKind::Voice { .. } => ("voice", sound(&bytes)),
            // A picture sent as a file may be of a sort nobody here can show.
            _ => (
                "picture",
                picture(&bytes).ok_or(Missing::Said(Word::OnlyThese))?,
            ),
        };
        Ok(Brought {
            name: format!("{name}-{}.{ending}", message.id),
            kind,
            bytes,
        })
    }
}

/// Why a file did not come.
enum Missing {
    /// It never will.
    Said(Word),
    /// It did not come now.
    Now(Fault),
}

/// What sort of picture this is, by how it begins.
fn picture(bytes: &[u8]) -> Option<&'static str> {
    Some(match bytes {
        [0xff, 0xd8, 0xff, ..] => "jpg",
        [0x89, b'P', b'N', b'G', ..] => "png",
        [b'G', b'I', b'F', b'8', ..] => "gif",
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => "webp",
        _ => return None,
    })
}

/// A voice message is recorded as Ogg, and one that came through another
/// program may be something else.
fn sound(bytes: &[u8]) -> &'static str {
    match bytes {
        [b'I', b'D', b'3', ..] | [0xff, 0xe0..=0xff, ..] => "mp3",
        [_, _, _, _, b'f', b't', b'y', b'p', ..] => "m4a",
        _ => "ogg",
    }
}

#[cfg(test)]
mod tests;
