//! What of the bell goes to the phone, and when (ADR 0303).
//!
//! The bell holds what stands; the phone is told what came. So a thing goes
//! out once, as of the moment something last came to it, and nothing that
//! stood before the phone was bound goes out at all.

use std::collections::BTreeSet;

use kilna_bot::desk::Card;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::arrival::Kept;
use super::proposal::{self, Asked};
use super::reply::{self, Answer};
use super::words::{Says, lines};
use crate::background::HeardComment;
use crate::error::Result;
use crate::notices::{Notice, Source};

/// More new comments of a space than this are told as a number: the first
/// reading of a channel brings years of them.
const COMMENTS: usize = 10;

/// The same of proposals: an agent leaves a hundred of them in an evening.
const PROPOSALS: usize = 10;

/// What a message on the phone is about, as the bot keeps it for its buttons.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "is", rename_all = "camelCase")]
pub enum About {
    /// A line of the bell, by its id.
    Notice {
        space: String,
        id: String,
    },
    Comment {
        space: String,
        id: String,
    },
    /// One proposal, and how it was answered from the phone.
    Proposal(Asked),
    /// An answer to a comment that may go out.
    Reply(Answer),
    /// Something sent from the phone, and the note it became.
    Arrival(Kept),
    /// The proposals of a space, told as a number.
    Proposals {
        space: String,
    },
}

impl About {
    pub fn read(about: &Value) -> Option<Self> {
        Self::deserialize(about).ok()
    }

    pub fn value(&self) -> Value {
        serde_json::to_value(self).unwrap_or_default()
    }
}

/// One thing to tell, and everything it tells of: each by its key and the
/// moment it came.
#[derive(Debug, Clone, PartialEq)]
pub struct Told {
    pub things: Vec<(String, String)>,
    pub card: Card,
}

/// What is looked for.
#[derive(Debug, Clone, Copy)]
pub struct Look<'a> {
    /// When the phone was bound: what came before is the bell's.
    pub since: &'a str,
    pub sources: &'a BTreeSet<Source>,
    /// Somebody is at the window, and sees for themselves what came after
    /// this. What they have not looked at by then is told all the same: a
    /// window in front may stand in an empty room.
    pub settled: Option<&'a str>,
    /// Whether the assistant can draft an answer to a comment of this space
    /// now.
    pub drafts: bool,
}

impl Look<'_> {
    fn takes(&self, source: Source, at: &str) -> bool {
        self.sources.contains(&source)
            && at > self.since
            && self.settled.is_none_or(|settled| at <= settled)
    }
}

/// A line of the bell as a message, when there is anything new in it.
/// Comments and proposals go one by one ([`comments`], [`proposals`]).
pub fn notice(
    look: &Look<'_>,
    notice: &Notice,
    says: &Says<'_>,
    space: Option<&str>,
) -> Option<Told> {
    let is_due = notice.source != Source::Comments
        && !is_proposal(notice)
        && notice.fresh > 0
        && look.takes(notice.source, &notice.at);
    is_due.then(|| Told {
        things: vec![(notice.id.clone(), notice.at.clone())],
        card: says.notice_card(notice, space).about(
            About::Notice {
                space: notice.space_id.clone(),
                id: notice.id.clone(),
            }
            .value(),
        ),
    })
}

/// The comments of a space that came and wait for an answer. `line` is the
/// bell's line of them, and `seen` the moment it was last looked at.
pub fn comments(
    look: &Look<'_>,
    conn: &Connection,
    line: &Notice,
    seen: Option<&str>,
    says: &Says<'_>,
    space: Option<&str>,
    is_told: impl Fn(&str, &str) -> Result<bool>,
) -> Result<Vec<Told>> {
    let profile = crate::actions::active_profile_id(conn)?;
    let since = seen.map_or(look.since, |seen| seen.max(look.since));
    let mut statement = conn.prepare(
        "SELECT id, created_at FROM comment
          WHERE profile_id = ?1 AND state = ?2 AND created_at > ?3
          ORDER BY created_at, rowid",
    )?;
    let rows = statement
        .query_map(params![profile, crate::comment::OPEN, since], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut new = Vec::new();
    for (id, at) in rows {
        let thing = format!("{}:{id}", line.id);
        if look.takes(Source::Comments, &at) && !is_told(&thing, &at)? {
            new.push((id, thing, at));
        }
    }
    if new.len() > COMMENTS {
        let mut things: Vec<_> = new.into_iter().map(|(_, thing, at)| (thing, at)).collect();
        things.insert(0, (line.id.clone(), line.at.clone()));
        return Ok(vec![Told {
            things,
            card: says.notice_card(line, space).about(
                About::Notice {
                    space: line.space_id.clone(),
                    id: line.id.clone(),
                }
                .value(),
            ),
        }]);
    }
    let mut told = Vec::with_capacity(new.len());
    for (id, thing, at) in new {
        let Some(comment) = crate::comment::get(conn, &id)? else {
            continue;
        };
        let is_answerable = reply::is_answerable(conn, &comment, look.drafts)?;
        told.push(Told {
            things: vec![(thing, at)],
            card: says
                .comment_card(&HeardComment::of(conn, comment), space, is_answerable)
                .about(
                    About::Comment {
                        space: line.space_id.clone(),
                        id,
                    }
                    .value(),
                ),
        });
    }
    Ok(told)
}

/// Whether a line of the bell is a proposal to be answered.
pub fn is_proposal(notice: &Notice) -> bool {
    matches!(notice.source, Source::Proposals | Source::Canon) && notice.message_id.is_some()
}

/// The proposals of a space that came and wait for an answer, oldest first.
/// `found` is the bell's lines of them.
pub fn proposals(
    look: &Look<'_>,
    conn: &Connection,
    found: &[&Notice],
    says: &Says<'_>,
    space: Option<&str>,
    is_told: impl Fn(&str, &str) -> Result<bool>,
) -> Result<Vec<Told>> {
    let mut new = Vec::new();
    for notice in found {
        if notice.fresh > 0
            && look.takes(notice.source, &notice.at)
            && !is_told(&notice.id, &notice.at)?
        {
            new.push(*notice);
        }
    }
    new.sort_by(|left, right| left.at.cmp(&right.at));
    let thing = |notice: &Notice| (notice.id.clone(), notice.at.clone());
    if new.len() > PROPOSALS {
        let title = says.say_of("characters.waiting", &[("count", new.len().into())]);
        let about = About::Proposals {
            space: new[0].space_id.clone(),
        };
        return Ok(vec![Told {
            things: new.iter().map(|notice| thing(notice)).collect(),
            card: Card::titled(title, lines([space]))
                .later(says.bot)
                .about(about.value()),
        }]);
    }
    let mut told = Vec::with_capacity(new.len());
    for notice in new {
        let Some(message) = notice.message_id.as_deref() else {
            continue;
        };
        let (title, _) = says.notice(notice);
        let card = match proposal::card(conn, message, &title, says, space) {
            Ok(Some(card)) => card.about(
                About::Proposal(Asked {
                    space: notice.space_id.clone(),
                    message: message.to_owned(),
                    answered: None,
                    variant: 0,
                })
                .value(),
            ),
            Ok(None) => continue,
            // One that cannot be read part by part is told of as the bell
            // tells of it.
            Err(cause) => {
                crate::log::warn("telegram", &format!("a proposal was not read: {cause}"));
                says.notice_card(notice, space).about(
                    About::Notice {
                        space: notice.space_id.clone(),
                        id: notice.id.clone(),
                    }
                    .value(),
                )
            }
        };
        told.push(Told {
            things: vec![thing(notice)],
            card,
        });
    }
    Ok(told)
}

/// Whether a comment still waits for an answer.
pub fn comment_waits(conn: &Connection, id: &str) -> Result<bool> {
    Ok(crate::comment::get(conn, id)?.is_some_and(|comment| comment.state == crate::comment::OPEN))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notices::{Place, of_space};

    const HERE: Place<'_> = Place {
        id: "here",
        name: "",
        here: true,
    };

    fn space() -> (Connection, String) {
        let conn = crate::db::open_in_memory().unwrap();
        crate::profile::seed(&conn, crate::profile::DEFAULT_KIND).unwrap();
        let profile = crate::actions::active_profile_id(&conn).unwrap();
        (conn, profile)
    }

    fn comment(conn: &Connection, profile: &str, id: &str, at: &str) {
        conn.execute(
            "INSERT INTO comment (id, profile_id, channel, author, body, state, created_at,
                                  updated_at)
             VALUES (?1, ?2, 'YouTube', 'Mara', 'Lovely', 'open', ?3, ?3)",
            params![id, profile, at],
        )
        .unwrap();
    }

    fn told_of(look: &Look<'_>, conn: &Connection, seen: Option<&str>) -> Vec<Told> {
        told_after(look, conn, seen, |_| false)
    }

    /// The same, when some of it was told before.
    fn told_after(
        look: &Look<'_>,
        conn: &Connection,
        seen: Option<&str>,
        is_told: impl Fn(&str) -> bool,
    ) -> Vec<Told> {
        let line = of_space(conn, HERE)
            .into_iter()
            .find(|notice| notice.source == Source::Comments)
            .unwrap();
        let is_told = |thing: &str, _: &str| Ok(is_told(thing));
        comments(look, conn, &line, seen, &Says::of("en"), None, is_told).unwrap()
    }

    #[test]
    fn a_comment_is_told_when_it_came_after_the_phone_and_nobody_saw_it() {
        let (conn, profile) = space();
        let sources = BTreeSet::from([Source::Comments]);
        for day in 1..=4 {
            comment(
                &conn,
                &profile,
                &format!("c{day}"),
                &format!("2026-05-0{day}T10:00:00.000Z"),
            );
        }
        let look = Look {
            since: "2026-05-01T12:00:00.000Z",
            sources: &sources,
            settled: None,
            drafts: true,
        };
        let ids = |told: Vec<Told>| -> Vec<String> {
            told.into_iter()
                .map(|one| one.things[0].0.clone())
                .collect()
        };
        assert_eq!(
            ids(told_of(&look, &conn, None)),
            ["here:comments:c2", "here:comments:c3", "here:comments:c4"]
        );
        assert_eq!(
            ids(told_of(&look, &conn, Some("2026-05-03T10:00:00.000Z"))),
            ["here:comments:c4"],
            "the others were seen in the bell"
        );
        let at_the_window = Look {
            settled: Some("2026-05-02T10:00:00.000Z"),
            ..look
        };
        assert_eq!(
            ids(told_of(&at_the_window, &conn, None)),
            ["here:comments:c2"]
        );
        let silent = BTreeSet::new();
        let unwanted = Look {
            sources: &silent,
            ..look
        };
        assert!(told_of(&unwanted, &conn, None).is_empty());

        let card = &told_of(&look, &conn, None)[0].card;
        assert_eq!(card.title.as_deref(), Some("Mara wrote a comment"));
        let labels = |card: &Card| -> Vec<String> {
            card.buttons.iter().map(|one| one.label.clone()).collect()
        };
        assert_eq!(labels(card), ["Reply", "In an hour"]);
        let nobody_drafts = Look {
            drafts: false,
            ..look
        };
        let card = &told_of(&nobody_drafts, &conn, None)[0].card;
        assert_eq!(labels(card), ["In an hour"], "it would lead nowhere");
        assert_eq!(
            About::read(&card.about),
            Some(About::Comment {
                space: "here".into(),
                id: "c2".into()
            })
        );
        assert!(comment_waits(&conn, "c2").unwrap());
        conn.execute("UPDATE comment SET state = 'archived'", [])
            .unwrap();
        assert!(!comment_waits(&conn, "c2").unwrap());
        assert!(!comment_waits(&conn, "gone").unwrap());
    }

    /// The first reading of a channel brings years of comments at once.
    #[test]
    fn a_flood_of_comments_is_told_as_a_number() {
        let (conn, profile) = space();
        let sources = BTreeSet::from([Source::Comments]);
        for one in 10..30 {
            comment(
                &conn,
                &profile,
                &format!("c{one}"),
                &format!("2026-05-{one}T10:00:00.000Z"),
            );
        }
        let look = Look {
            since: "2026-05-01T12:00:00.000Z",
            sources: &sources,
            settled: None,
            drafts: false,
        };
        let told = told_of(&look, &conn, None);
        assert_eq!(told.len(), 1);
        assert_eq!(
            told[0].card.title.as_deref(),
            Some("20 comments wait for an answer")
        );
        // Each is told of by it, or they would follow one by one.
        assert_eq!(told[0].things.len(), 21);
        assert_eq!(told[0].things[0].0, "here:comments");

        // What the phone knows of already makes no flood of the rest.
        let told = told_after(&look, &conn, None, |thing| thing < "here:comments:c28");
        assert_eq!(told.len(), 2);
        assert_eq!(told[0].things[0].0, "here:comments:c28");
    }

    #[test]
    fn a_line_with_nothing_new_in_it_is_not_told() {
        let sources = BTreeSet::from([Source::Cloud, Source::Comments]);
        let look = Look {
            since: "2026-05-01T12:00:00.000Z",
            sources: &sources,
            settled: None,
            drafts: false,
        };
        let line = |source, fresh, at: &str| {
            let mut line = Notice::new(HERE, source, None, "settings");
            line.count = 2;
            line.fresh = fresh;
            at.clone_into(&mut line.at);
            notice(&look, &line, &Says::of("en"), None)
        };
        let later = "2026-05-02T10:00:00.000Z";
        let told = line(Source::Cloud, 1, later).unwrap();
        assert_eq!(told.things, [("here:cloud".to_owned(), later.to_owned())]);
        assert_eq!(line(Source::Cloud, 0, later), None, "seen");
        assert_eq!(line(Source::Cloud, 1, "2026-04-02T10:00:00.000Z"), None);
        assert_eq!(line(Source::Copies, 1, later), None, "not asked for");
        assert_eq!(line(Source::Comments, 1, later), None, "told one by one");
    }
}
