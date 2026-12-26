//! What is to be said, kept before it is sent (ADR 0302).
//!
//! A row says how a message should read. The sender makes the chat read that
//! way: a message that is not there is sent, one that reads otherwise is
//! edited. So whatever happens in between - no network, a restart, a second
//! press - what is left to do is on the disk, and doing it twice does no harm.

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::desk::Card;
use crate::error::Result;
use crate::store::Store;

/// How long what was said is remembered, so that its buttons work: two months.
const REMEMBERED: i64 = 60 * 24 * 60 * 60;

/// How long it is remembered that a thing was told of: a year. What still
/// stands after that may well be told again.
const TOLD: i64 = 365 * 24 * 60 * 60;

/// A thing, and as of when it is told.
pub type Mark<'a> = (&'a str, &'a str);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// To what the person did, at any hour.
    Answer,
    /// Unasked: not in the quiet hours.
    Notice,
    /// A notice put off to an hour the person was told of: said then, whatever
    /// the hour.
    Reminder,
    /// Several notices in one.
    Digest,
}

impl Kind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Answer => "answer",
            Self::Notice => "notice",
            Self::Reminder => "reminder",
            Self::Digest => "digest",
        }
    }

    fn parse(raw: &str) -> Self {
        match raw {
            "notice" => Self::Notice,
            "reminder" => Self::Reminder,
            "digest" => Self::Digest,
            _ => Self::Answer,
        }
    }
}

/// A message as it should read.
#[derive(Debug, Clone, PartialEq)]
pub struct Kept {
    pub id: i64,
    pub chat: i64,
    pub kind: Kind,
    pub thing: Option<String>,
    pub card: Card,
    pub version: i64,
    /// Its number in the chat, when it is there.
    pub telegram_id: Option<i64>,
}

const KEPT: &str = "SELECT id, chat, kind, thing, card, version, telegram_id FROM message";

fn read(row: &Row<'_>) -> rusqlite::Result<(Kept, String)> {
    let kind: String = row.get(2)?;
    Ok((
        Kept {
            id: row.get(0)?,
            chat: row.get(1)?,
            kind: Kind::parse(&kind),
            thing: row.get(3)?,
            card: Card::default(),
            version: row.get(5)?,
            telegram_id: row.get(6)?,
        },
        row.get(4)?,
    ))
}

fn whole((mut kept, card): (Kept, String)) -> Result<Kept> {
    kept.card = serde_json::from_str(&card)?;
    Ok(kept)
}

/// Waiting to be sent for the first time, by itself.
const WAITS: &str =
    "unsaid = 1 AND telegram_id IS NULL AND refused IS NULL AND folded_into IS NULL";

impl Store {
    /// Keep a message to be sent, not before `due`: its number.
    ///
    /// A notice of a thing that already waits to be told of takes its place:
    /// the person is told how it is, not how it came to be.
    pub fn put(
        &self,
        chat: i64,
        kind: Kind,
        thing: Option<&str>,
        card: &Card,
        due: i64,
        now: i64,
    ) -> Result<i64> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let id = put(&tx, chat, kind, thing, card, due, now)?;
        tx.commit()?;
        Ok(id)
    }

    /// Keep a message about these things, the first of them its own, and that
    /// they were told of: both or neither.
    pub fn put_new(
        &self,
        chat: i64,
        kind: Kind,
        things: &[Mark<'_>],
        card: &Card,
        now: i64,
    ) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let own = things.first().map(|(thing, _)| *thing);
        put(&tx, chat, kind, own, card, now, now)?;
        for (thing, mark) in things {
            tx.execute(
                "INSERT INTO told (thing, mark, at) VALUES (?1, ?2, ?3)
                 ON CONFLICT (thing) DO UPDATE SET mark = max(mark, excluded.mark),
                                                   at = excluded.at",
                params![thing, mark, now],
            )?;
        }
        tx.execute("DELETE FROM told WHERE at < ?1", [now - TOLD])?;
        tx.commit()?;
        Ok(())
    }

    /// Whether a thing was told of as of `mark`, or of a later one.
    pub fn is_told(&self, (thing, mark): Mark<'_>) -> Result<bool> {
        Ok(self.conn().query_row(
            "SELECT EXISTS (SELECT 1 FROM told WHERE thing = ?1 AND mark >= ?2)",
            [thing, mark],
            |row| row.get(0),
        )?)
    }

    /// A message by its number.
    pub fn message(&self, id: i64) -> Result<Option<Kept>> {
        self.conn()
            .query_row(&format!("{KEPT} WHERE id = ?1"), [id], read)
            .optional()?
            .map(whole)
            .transpose()
    }

    /// The messages that say something is being done.
    pub fn going(&self) -> Result<Vec<Kept>> {
        let conn = self.conn();
        let mut statement = conn.prepare(&format!(
            "{KEPT} WHERE json_extract(card, '$.is_going') = 1 ORDER BY id"
        ))?;
        statement
            .query_map([], read)?
            .map(|row| whole(row?))
            .collect()
    }

    /// Have a message read otherwise from here on.
    pub fn rewrite(&self, id: i64, card: &Card) -> Result<()> {
        self.conn().execute(
            "UPDATE message SET card = ?2, version = version + 1, unsaid = 1 WHERE id = ?1",
            params![id, serde_json::to_string(card)?],
        )?;
        Ok(())
    }

    /// Say a message again at `due`; until then the chat reads `left` where it
    /// stands. Both at once: a press given twice puts it off once.
    pub fn put_off(&self, kept: &Kept, left: &Card, due: i64, now: i64) -> Result<()> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO message (chat, kind, thing, card, due_at, created_at)
             VALUES (?1, 'reminder', ?2, ?3, ?4, ?5)",
            params![
                kept.chat,
                kept.thing,
                serde_json::to_string(&kept.card)?,
                due,
                now
            ],
        )?;
        tx.execute(
            "UPDATE message SET card = ?2, version = version + 1, unsaid = 1 WHERE id = ?1",
            params![kept.id, serde_json::to_string(left)?],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// The next thing to say. In quiet hours, only what was asked for, or other
    /// words in a message that is there already: neither makes a sound at night
    /// that is a surprise.
    pub fn next_out(&self, now: i64, quiet: bool) -> Result<Option<Kept>> {
        self.conn()
            .query_row(
                &format!(
                    "{KEPT} WHERE unsaid = 1 AND refused IS NULL AND folded_into IS NULL
                        AND due_at <= ?1
                        AND (NOT ?2 OR kind IN ('answer', 'reminder') OR telegram_id IS NOT NULL)
                      ORDER BY id LIMIT 1"
                ),
                params![now, quiet],
                read,
            )
            .optional()?
            .map(whole)
            .transpose()
    }

    /// Mark what is due in the quiet hours as held.
    pub fn hold(&self, now: i64) -> Result<()> {
        self.conn().execute(
            &format!(
                "UPDATE message SET held = 1
                  WHERE {WAITS} AND held = 0 AND kind = 'notice' AND due_at <= ?1"
            ),
            [now],
        )?;
        Ok(())
    }

    /// The notices that are due, in their order, and whether the quiet hours
    /// held any of them.
    pub fn due(&self, now: i64) -> Result<(Vec<Kept>, bool)> {
        let conn = self.conn();
        let of = format!("{WAITS} AND kind = 'notice' AND due_at <= ?1");
        let mut statement = conn.prepare(&format!("{KEPT} WHERE {of} ORDER BY id"))?;
        let found = statement
            .query_map([now], read)?
            .map(|row| whole(row?))
            .collect::<Result<Vec<_>>>()?;
        let held = conn.query_row(
            &format!("SELECT EXISTS (SELECT 1 FROM message WHERE {of} AND held = 1)"),
            [now],
            |row| row.get(0),
        )?;
        Ok((found, held))
    }

    /// Tell several notices in one message, of this kind.
    pub fn fold(&self, kind: Kind, notices: &[Kept], card: &Card, now: i64) -> Result<()> {
        let Some(chat) = notices.first().map(|one| one.chat) else {
            return Ok(());
        };
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO message (chat, kind, card, due_at, created_at)
             VALUES (?1, ?2, ?3, ?4, ?4)",
            params![chat, kind.as_str(), serde_json::to_string(card)?, now],
        )?;
        let digest = tx.last_insert_rowid();
        for notice in notices {
            tx.execute(
                "UPDATE message SET folded_into = ?2 WHERE id = ?1",
                params![notice.id, digest],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// The notices a digest tells of.
    pub fn folded(&self, digest: i64) -> Result<Vec<Kept>> {
        let conn = self.conn();
        let mut statement = conn.prepare(&format!("{KEPT} WHERE folded_into = ?1 ORDER BY id"))?;
        statement
            .query_map([digest], read)?
            .map(|row| whole(row?))
            .collect()
    }

    /// Say this one by itself, now, whatever the hour: it was asked for.
    pub fn say_now(&self, id: i64, now: i64) -> Result<()> {
        self.conn().execute(
            "UPDATE message SET folded_into = NULL, kind = 'answer', held = 0, due_at = ?2
              WHERE id = ?1",
            params![id, now],
        )?;
        Ok(())
    }

    /// The chat reads as `kept` said it should - unless it was to read
    /// otherwise by the time it did.
    pub fn is_said(&self, kept: &Kept, telegram_id: i64) -> Result<()> {
        self.conn().execute(
            "UPDATE message SET telegram_id = ?2, unsaid = version <> ?3 WHERE id = ?1",
            params![kept.id, telegram_id, kept.version],
        )?;
        Ok(())
    }

    /// It will never go through. Kept, with the reason.
    pub fn is_refused(&self, id: i64, why: &str) -> Result<()> {
        self.conn().execute(
            "UPDATE message SET unsaid = 0, refused = ?2 WHERE id = ?1",
            params![id, why],
        )?;
        Ok(())
    }

    /// There is nothing to say any more.
    pub fn forget(&self, id: i64) -> Result<()> {
        self.conn()
            .execute("DELETE FROM message WHERE id = ?1", [id])?;
        Ok(())
    }

    /// How many notices should have been said by now and were not: held by the
    /// quiet hours, or kept back by the network.
    pub fn waiting(&self, now: i64) -> Result<usize> {
        let count: i64 = self.conn().query_row(
            "SELECT count(*) FROM message m
              WHERE m.kind IN ('notice', 'reminder') AND m.unsaid = 1 AND m.telegram_id IS NULL
                AND m.refused IS NULL AND m.due_at <= ?1
                AND (m.folded_into IS NULL OR EXISTS (
                      SELECT 1 FROM message d
                       WHERE d.id = m.folded_into AND d.telegram_id IS NULL))",
            [now],
            |row| row.get(0),
        )?;
        Ok(usize::try_from(count).unwrap_or_default())
    }
}

/// Forget everything said and to be said in a chat: another account is not to
/// be told what was meant for this one.
pub(crate) fn clear(conn: &Connection, chat: i64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM message WHERE chat = ?1", [chat])?;
    Ok(())
}

fn put(
    tx: &Connection,
    chat: i64,
    kind: Kind,
    thing: Option<&str>,
    card: &Card,
    due: i64,
    now: i64,
) -> Result<i64> {
    let card = serde_json::to_string(card)?;
    let waits: Option<i64> = tx
        .query_row(
            &format!("SELECT id FROM message WHERE chat = ?1 AND thing = ?2 AND {WAITS}"),
            params![chat, thing],
            |row| row.get(0),
        )
        .optional()?;
    let id = if let Some(id) = waits {
        tx.execute(
            "UPDATE message SET card = ?2, kind = ?3, version = version + 1, due_at = ?4
                  WHERE id = ?1",
            params![id, card, kind.as_str(), due],
        )?;
        id
    } else {
        tx.execute(
            "INSERT INTO message (chat, kind, thing, card, due_at, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![chat, kind.as_str(), thing, card, due, now],
        )?;
        tx.last_insert_rowid()
    };
    // Not by its age alone: what was never said is not forgotten.
    tx.execute(
        "DELETE FROM message WHERE unsaid = 0 AND created_at < ?1",
        [now - REMEMBERED],
    )?;
    Ok(id)
}
