//! What leaves with a question typed in the panel (ADR 0203).
//!
//! A chat about a work is told of the work before the question. What of it is
//! the person's to say (v1.39): the text and the methods unless they take them
//! away, and the work's other texts, its neighbours in the collection and the
//! canon when they add them. The choice is the chat's: a follow-up is answered
//! by what the question before it was.

use rusqlite::Connection;
use serde::Serialize;

use super::prompt;
use crate::error::{Error, Result};
use crate::profile::config::ProfileConfig;
use crate::work::{self, version};

/// The text the conversation is about.
const TEXT: &str = "text";
/// The methods of the space, a line each.
const METHODS: &str = "methods";
/// The same text of the works it stands with in a collection.
const COLLECTION: &str = "collection";
const CANON: &str = "canon";
/// Another text of the work, by its role: `role:style`.
const ROLE: &str = "role:";

/// What goes with a question until the person says otherwise.
const USUAL: [&str; 2] = [TEXT, METHODS];

/// How many letters of a text a conversation is told: a song or a script whole,
/// and the opening of a book.
const TEXT_IN_A_CHAT: usize = 40_000;

/// One thing that can go with a question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(optional_fields)]
pub struct QuestionPart {
    pub key: String,
    /// The role of the text it is, when it is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// Its revision, for the text the conversation is about.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<i64>,
    /// Letters of a text, and how many methods or works.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<usize>,
    /// About how much of a model's reading it is.
    pub tokens: usize,
}

/// Everything a question about a work can take with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct QuestionSight {
    /// What goes whatever is chosen: who answers, and what the work is.
    pub always: usize,
    pub parts: Vec<QuestionPart>,
    /// The keys of those that go until the person says otherwise.
    pub usual: Vec<String>,
}

/// Whether `part` goes with the questions of a chat that chose `told`.
pub fn goes(told: Option<&[String]>, part: &str) -> bool {
    told.map_or_else(
        || USUAL.contains(&part),
        |told| told.iter().any(|one| one == part),
    )
}

/// Whether the questions of a chat have the methods at hand.
pub fn has_methods(told: Option<&[String]>) -> bool {
    goes(told, METHODS)
}

/// What a conversation about a work is told of it before the first question: what
/// it is called and is, its fields, then what the chat chose - its text as it
/// stands, or the version the conversation is about, unless taken away - and
/// which other texts there are to ask for.
pub fn sheet(
    conn: &Connection,
    work_id: &str,
    version_id: Option<&str>,
    told: Option<&[String]>,
) -> Result<String> {
    let about = About::read(conn, work_id, version_id)?;
    let mut out = about.opening();
    let mut withheld = Vec::new();

    match &about.text {
        None => out.push_str("\n\nNothing is written in it yet."),
        Some(text) if goes(told, TEXT) => {
            out.push_str(&format!("\n\n{}", about.text_sheet(text)));
        }
        Some(text) => withheld.push(about.label_of(&text.role)),
    }
    for role in &about.others {
        let text = if goes(told, &format!("{ROLE}{role}")) {
            version::for_role(conn, work_id, role)?
        } else {
            None
        };
        match text {
            Some(text) => out.push_str(&format!("\n\n{}", about.text_sheet(&text))),
            None => withheld.push(about.label_of(role)),
        }
    }
    if goes(told, COLLECTION)
        && let Some(others) = about.neighbours(conn)?
    {
        out.push_str(&format!(
            "\n\nThe works it stands with in its collection:\n\n{}",
            others.sheet()
        ));
    }
    if goes(told, CANON)
        && let Some(canon) = about.canon(conn)?
    {
        out.push_str(&format!("\n\nThe canon of the space.\n\n{canon}"));
    }
    if !withheld.is_empty() {
        out.push_str(&format!(
            "\n\nIt has other texts, which you were not given: {}. Ask for one if the question \
             needs it.",
            withheld.join(", ")
        ));
    }
    Ok(out)
}

/// What a question can take with it: about a work, or about nothing.
pub fn sight(
    conn: &Connection,
    work_id: Option<&str>,
    version_id: Option<&str>,
) -> Result<QuestionSight> {
    let about = work_id
        .map(|id| About::read(conn, id, version_id))
        .transpose()?;
    let config = match &about {
        Some(about) => Some(about.config.clone()),
        None => crate::profile::active(conn)?.map(|profile| profile.config),
    };
    let who = config.as_ref().and_then(|config| config.brief(None));
    let opening = about.as_ref().map(About::opening);
    let mut parts = Vec::new();

    if let Some(about) = &about
        && let Some(text) = &about.text
    {
        parts.push(QuestionPart {
            key: TEXT.to_owned(),
            role: Some(text.role.clone()),
            revision: Some(text.revision),
            count: Some(text.body.chars().count()),
            tokens: tokens(&about.text_sheet(text)),
        });
    }
    let methods = config.as_ref().map_or_else(Vec::new, |config| {
        super::skills::lines(config, about.as_ref().map(|about| about.work.kind.as_str()))
    });
    if !methods.is_empty() {
        parts.push(QuestionPart {
            key: METHODS.to_owned(),
            role: None,
            revision: None,
            count: Some(methods.len()),
            tokens: tokens(&methods.join("\n")),
        });
    }
    if let Some(about) = &about {
        for role in &about.others {
            if let Some(text) = version::for_role(conn, &about.work.id, role)? {
                parts.push(QuestionPart {
                    key: format!("{ROLE}{role}"),
                    role: Some(role.clone()),
                    revision: None,
                    count: None,
                    tokens: tokens(&about.text_sheet(&text)),
                });
            }
        }
        if let Some(others) = about.neighbours(conn)? {
            parts.push(QuestionPart {
                key: COLLECTION.to_owned(),
                role: None,
                revision: None,
                count: Some(others.count()),
                tokens: tokens(&others.sheet()),
            });
        }
        if let Some(canon) = about.canon(conn)? {
            parts.push(QuestionPart {
                key: CANON.to_owned(),
                role: None,
                revision: None,
                count: None,
                tokens: tokens(&canon),
            });
        }
    }
    Ok(QuestionSight {
        always: who.as_deref().map_or(0, tokens) + opening.as_deref().map_or(0, tokens),
        parts,
        usual: USUAL.map(str::to_owned).to_vec(),
    })
}

/// About how many tokens a text is read as: four letters of English to one, and
/// two of anything else. Said as "about", so close is enough.
fn tokens(text: &str) -> usize {
    let plain = text.chars().filter(char::is_ascii).count();
    let other = text.chars().count() - plain;
    plain.div_ceil(4) + other.div_ceil(2)
}

/// A work as a conversation about it reads it.
struct About {
    work: work::Work,
    config: ProfileConfig,
    /// The version the conversation is about, or the current one. None where
    /// nothing is written.
    text: Option<version::Version>,
    /// The roles of its other texts, the latest written first.
    others: Vec<String>,
    /// The rules it is written by: the form of a poem (v1.40).
    rules: Vec<(String, String)>,
}

impl About {
    fn read(conn: &Connection, work_id: &str, version_id: Option<&str>) -> Result<Self> {
        let work = work::get(conn, work_id)?.ok_or_else(|| Error::not_found("work", work_id))?;
        let config = crate::profile::config_for(conn, &work.profile_id)?;
        // A version thrown away since is no reason to know nothing.
        let text = [version_id, work.current_version_id.as_deref()]
            .into_iter()
            .flatten()
            .find_map(|id| version::get(conn, id).transpose())
            .transpose()?
            .filter(|text| text.work_id == work.id && !text.body.trim().is_empty());
        let mut others: Vec<String> = Vec::new();
        for one in version::list(conn, &work.id)? {
            let read = text.as_ref().is_some_and(|text| text.role == one.role);
            if !read && !others.contains(&one.role) {
                others.push(one.role);
            }
        }
        let rules = prompt::rules_of(conn, &config, &work)?;
        Ok(Self {
            work,
            config,
            text,
            others,
            rules,
        })
    }

    fn label_of(&self, role: &str) -> String {
        self.config
            .vocabulary(&self.work.kind)
            .version_roles
            .iter()
            .find(|known| known.key == role)
            .map_or_else(|| role.to_owned(), |known| known.label.as_str().to_owned())
    }

    /// What the work is, and what its fields say.
    fn opening(&self) -> String {
        let work = &self.work;
        let status = self
            .config
            .vocabulary(&work.kind)
            .statuses
            .iter()
            .find(|status| status.key == work.status)
            .map_or(work.status.as_str(), |status| status.label.as_str());
        let label = self
            .config
            .kind(&work.kind)
            .map_or(work.kind.as_str(), |kind| kind.label.as_str());
        let mut out = format!(
            "This conversation is about one work the person keeps in kilna: “{}” ({label}, \
             {status}). You cannot change it: say what you would change, and the person does.",
            work.title
        );
        let fields = prompt::fields_sheet(&self.config, work);
        if fields.starts_with('-') {
            out.push_str(&format!("\n\n{}", fields.trim_end()));
        }
        for (heading, rules) in &self.rules {
            out.push_str(&format!(
                "\n\n{heading}. {}\n{rules}",
                prompt::RULES_ARE_KEPT
            ));
        }
        out
    }

    fn text_sheet(&self, text: &version::Version) -> String {
        let mut sheet = prompt::version_sheet(text, self.work.current_version_id.as_deref());
        if let Some((end, _)) = sheet.char_indices().nth(TEXT_IN_A_CHAT) {
            sheet.truncate(end);
            sheet.push_str("\n\n(The rest is left out: the text is too long.)");
        }
        format!("{} {sheet}", self.label_of(&text.role))
    }

    /// The same text of the works beside it; none where it stands alone.
    fn neighbours(&self, conn: &Connection) -> Result<Option<prompt::Others>> {
        let role = match &self.text {
            Some(text) => text.role.as_str(),
            None => match self
                .config
                .vocabulary(&self.work.kind)
                .version_roles
                .first()
            {
                Some(role) => role.key.as_str(),
                None => return Ok(None),
            },
        };
        Ok(
            prompt::collection_others(conn, &self.config, &self.work, role)?
                .filter(|others| others.count() > 0),
        )
    }

    fn canon(&self, conn: &Connection) -> Result<Option<String>> {
        let canon = prompt::canon_of_work(conn, &self.work, self.text.as_ref())?;
        Ok((canon != prompt::NO_CANON).then_some(canon))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    /// A conversation knows the work it is about: what it is, its text and what
    /// else there is; one about a version, that version.
    #[test]
    fn a_conversation_is_told_of_its_work() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Tide");
        let bare = sheet(&conn, &song.id, None, None).unwrap();
        assert!(bare.contains("“Tide” (Song, "), "{bare}");
        assert!(bare.ends_with("Nothing is written in it yet."), "{bare}");

        let first = fixtures::version(&conn, &song.id, "lyrics", "The water comes in");
        fixtures::version(&conn, &song.id, "style", "slow waltz");
        fixtures::version(&conn, &song.id, "lyrics", "The water goes out");
        let told = sheet(&conn, &song.id, None, None).unwrap();
        assert!(
            told.contains("\n\nLyrics v2 (the current one)\n\nThe water goes out\n\n"),
            "{told}"
        );
        assert!(told.contains("which you were not given: Style"), "{told}");
        assert!(!told.contains("slow waltz"), "{told}");
        let about = |id: &str| sheet(&conn, &song.id, Some(id), None).unwrap();
        assert!(about(&first.id).contains("Lyrics v1\n\nThe water comes in"));
        assert_eq!(about("gone"), told, "a version thrown away");

        let long = fixtures::version(&conn, &song.id, "lyrics", &"я".repeat(TEXT_IN_A_CHAT * 2));
        assert!(about(&long.id).contains("the text is too long"));
        assert!(about(&long.id).chars().count() < TEXT_IN_A_CHAT + 1_000);
    }

    /// What goes is the person's to say: a text taken away is one to ask for, and
    /// another text and the neighbours are read when added.
    #[test]
    fn what_goes_with_a_question_is_chosen() {
        let (conn, profile_id) = fixtures::workspace();
        let song = fixtures::song(&conn, &profile_id, "Tide");
        let pier = fixtures::song(&conn, &profile_id, "Pier");
        fixtures::version(&conn, &song.id, "style", "slow waltz");
        fixtures::version(&conn, &song.id, "lyrics", "The water goes out");
        fixtures::version(&conn, &pier.id, "lyrics", "Planks and rope");
        let keys = || -> Vec<String> {
            let sight = sight(&conn, Some(&song.id), None).unwrap();
            sight.parts.into_iter().map(|part| part.key).collect()
        };
        assert_eq!(keys(), ["text", "methods", "role:style"]);

        let album = crate::collection::create(
            &conn,
            &profile_id,
            crate::collection::NewCollection {
                kind: "album".into(),
                title: "Night ferries".into(),
                description: None,
                meta: None,
                target_size: None,
                due_on: None,
            },
        )
        .unwrap();
        crate::collection::set_contents(&conn, &album.id, &[song.id.clone(), pier.id.clone()])
            .unwrap();
        assert_eq!(keys(), ["text", "methods", "role:style", "collection"]);

        let chosen = |parts: &[&str]| {
            let parts: Vec<String> = parts.iter().map(|&part| part.to_owned()).collect();
            sheet(&conn, &song.id, None, Some(&parts)).unwrap()
        };
        let all = chosen(&["text", "role:style", "collection"]);
        for read in [
            "The water goes out",
            "slow waltz",
            "### 2. Pier\n\nPlanks and rope",
        ] {
            assert!(all.contains(read), "{read} is not in {all}");
        }
        assert!(!all.contains("not given"), "{all}");
        let none = chosen(&[]);
        assert!(!none.contains("The water goes out"), "{none}");
        assert!(none.contains("not given: Lyrics, Style"), "{none}");
        assert!(!has_methods(Some(&[])) && has_methods(None));
    }

    /// A question about nothing has the methods and no text.
    #[test]
    fn a_question_about_nothing_has_the_methods_of_every_kind() {
        let (conn, _) = fixtures::workspace();
        let sight = sight(&conn, None, None).unwrap();
        assert_eq!(sight.always, 0, "nobody is said to answer");
        assert_eq!(sight.parts.len(), 1);
        assert_eq!(sight.parts[0].key, "methods");
        assert!(sight.parts[0].tokens > 0);
        assert_eq!(tokens("four"), 1);
        assert_eq!(tokens("вода"), 2);
    }

    /// The window tells a text from the rest by its role being there at all: an
    /// empty one crossed as `null` and stood in the chips as a word (v1.39).
    #[test]
    fn what_a_part_does_not_have_is_not_sent() {
        let part = QuestionPart {
            key: METHODS.to_owned(),
            role: None,
            revision: None,
            count: None,
            tokens: 10,
        };
        assert_eq!(
            serde_json::to_value(part).unwrap(),
            serde_json::json!({ "key": METHODS, "tokens": 10 })
        );
    }
}
