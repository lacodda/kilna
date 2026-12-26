//! How kilna says a thing on the phone: in the window's language, in the words
//! its bell and its messages say it in.
//!
//! The window composes these from the same keys (`src/lib/notices.ts`,
//! `JournalFeed.tsx`). It may be closed, or not loaded yet, when the phone is
//! told, so they are composed here as well - of the same sentences, of which
//! there is one wording.

use kilna_bot::desk::Card;
use kilna_bot::words::{Language, Word};
use serde_json::{Map, Value};

use crate::background::{HeardComment, WentOut};
use crate::error::Error;
use crate::notices::{Notice, Source};
use crate::speech::Speech;

/// How many names a line gives before it says how many more there are.
const NAMED: usize = 2;

/// The longest piece of somebody else's text shown, in characters: enough to
/// know what it is about.
const PIECE: usize = 500;

/// The language of the phone: the window's.
#[derive(Debug, Clone, Copy)]
pub struct Says<'a> {
    locale: &'a str,
    pub bot: Language,
}

impl<'a> Says<'a> {
    pub fn of(locale: &'a str) -> Self {
        Self {
            locale,
            bot: Language::of(locale),
        }
    }

    pub fn speech(&self) -> Speech<'a> {
        Speech::of(self.locale)
    }

    /// Why something was not done, as the window says it.
    pub fn reason(&self, cause: &Error) -> String {
        self.speech().say_reason(&cause.reason())
    }

    /// The raw sentence of a key, when a locale has one.
    fn sentence(&self, key: &str) -> Option<String> {
        crate::error::said_in(self.locale, key, &Map::new())
    }

    /// A sentence with its values put in, in the form that goes with `count`.
    /// None when no locale has it.
    pub fn say(&self, key: &str, params: &Map<String, Value>) -> Option<String> {
        let by_count = params
            .get("count")
            .and_then(Value::as_u64)
            .and_then(|count| {
                let form = plural(self.bot, count);
                self.sentence(&format!("{key}_{form}"))
                    .or_else(|| self.sentence(&format!("{key}_other")))
            });
        let sentence = by_count.or_else(|| self.sentence(key))?;
        Some(self.fill(&sentence, params))
    }

    /// A value the sentence asks for and nobody kept is cut out, and the
    /// quotes around it: the line still says what happened.
    fn fill(&self, sentence: &str, params: &Map<String, Value>) -> String {
        const HOLE: char = '\u{0}';
        let mut said = String::with_capacity(sentence.len());
        let mut rest = sentence;
        while let Some((before, after)) = rest.split_once("{{") {
            said.push_str(before);
            let Some((asked, tail)) = after.split_once("}}") else {
                break;
            };
            let (name, format) = match asked.split_once(',') {
                Some((name, format)) => (name.trim(), Some(format.trim())),
                None => (asked.trim(), None),
            };
            match params.get(name).filter(|value| !value.is_null()) {
                Some(value) => said.push_str(&self.value(value, format)),
                None => said.push(HOLE),
            }
            rest = tail;
        }
        if !said.contains(HOLE) {
            said.push_str(rest);
            return said;
        }
        said.push_str(rest);
        for (open, close) in [('«', '»'), ('“', '”'), ('"', '"'), ('\'', '\'')] {
            said = said.replace(&format!("{open}{HOLE}{close}"), " ");
        }
        said.replace(HOLE, " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn value(&self, value: &Value, format: Option<&str>) -> String {
        match (value, format) {
            (_, Some("usd")) => value
                .as_f64()
                .map_or_else(|| value.to_string(), |sum| format!("${sum:.2}")),
            (Value::String(text), _) if crate::time::is_date(text) => self.bot.date(text),
            _ => crate::error::say_value(self.locale, value),
        }
    }

    /// The same, for a sentence with a few values.
    pub fn say_of(&self, key: &str, values: &[(&str, Value)]) -> String {
        let params = values
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect();
        self.say(key, &params).unwrap_or_else(|| key.to_owned())
    }

    /// What a notice says, and under it what it is about: as the bell does.
    pub fn notice(&self, notice: &Notice) -> (String, Option<String>) {
        if let Some(entry) = &notice.entry {
            let key = format!("journal.{}", entry.action);
            let said = self.say(&key, &entry.params);
            return (said.unwrap_or_else(|| entry.action.clone()), None);
        }
        let count = [("count", notice.count.into())];
        let title = match (notice.source, notice.kind.as_deref()) {
            (source, None) => self.say_of(&format!("notices.line.{}", source.as_str()), &count),
            (Source::Proposals | Source::Canon, Some(kind)) => {
                self.proposed(kind, notice.work_id.is_some())
            }
            (source, Some(kind)) => {
                self.say_of(&format!("notices.news.{}.{kind}", source.as_str()), &count)
            }
        };
        let names: Vec<&str> = notice
            .names
            .iter()
            .take(NAMED)
            .map(|name| self.speech().word(name))
            .collect();
        if names.is_empty() {
            return (title, None);
        }
        let list = names.join(", ");
        let more = notice.names.len().saturating_sub(NAMED);
        let list = if more == 0 {
            list
        } else {
            self.say_of(
                "notices.andMore",
                &[("list", list.into()), ("count", more.into())],
            )
        };
        (title, Some(list))
    }

    /// What was proposed, in a phrase. A package for a work that is there is
    /// not a work proposed, though it is kept under the same name.
    fn proposed(&self, kind: &str, has_work: bool) -> String {
        let kind = if kind == "work" && has_work {
            "package"
        } else {
            kind
        };
        self.say(&format!("assistant.proposed.{kind}"), &Map::new())
            .unwrap_or_else(|| self.say_of("assistant.proposed.other", &[]))
    }

    /// A notice as a message. `space` is named when there are several.
    pub fn notice_card(&self, notice: &Notice, space: Option<&str>) -> Card {
        let (title, about) = self.notice(notice);
        Card::titled(title, lines([about.as_deref(), space])).later(self.bot)
    }

    /// One comment, whole enough to know whether it is to be answered now.
    pub fn comment_card(
        &self,
        comment: &HeardComment,
        space: Option<&str>,
        is_answerable: bool,
    ) -> Card {
        let author = comment
            .author
            .clone()
            .unwrap_or_else(|| self.say_of("outside.someone", &[]));
        let title = match &comment.title {
            Some(title) => self.say_of(
                "outside.commentOn",
                &[("author", author.into()), ("title", title.clone().into())],
            ),
            None => self.say_of("outside.comment", &[("author", author.into())]),
        };
        let card = Card::titled(title, lines([Some(&piece(&comment.body)), space]));
        let card = if is_answerable {
            card.button(self.bot.say(Word::Reply), super::reply::ANSWER)
        } else {
            card
        };
        card.link(self.bot.say(Word::OpenPage), comment.url.as_deref())
            .later(self.bot)
    }

    /// A release that went out by itself.
    pub fn went_out_card(&self, work: &WentOut, space: Option<&str>) -> Card {
        let title = self.say_of("outside.wentOut", &[("title", work.title.clone().into())]);
        Card::titled(title, lines([space])).link(self.bot.say(Word::OpenPage), work.url.as_deref())
    }
}

pub fn lines<const N: usize>(lines: [Option<&str>; N]) -> String {
    lines
        .into_iter()
        .flatten()
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The beginning of a text.
pub fn piece(text: &str) -> String {
    let text = text.trim();
    match text.char_indices().nth(PIECE) {
        Some((end, _)) => format!("{}…", text[..end].trim_end()),
        None => text.to_owned(),
    }
}

/// The plural form a count takes, as the locales name them.
fn plural(language: Language, count: u64) -> &'static str {
    match (language, count % 10, count % 100) {
        (Language::English, _, _) if count == 1 => "one",
        (Language::English, _, _) => "other",
        (Language::Russian, 1, tens) if tens != 11 => "one",
        (Language::Russian, 2..=4, tens) if !(12..=14).contains(&tens) => "few",
        (Language::Russian, _, _) => "many",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::Record;
    use crate::notices::{Place, of_space};
    use serde_json::json;

    fn params(value: Value) -> Map<String, Value> {
        value.as_object().unwrap().clone()
    }

    #[test]
    fn a_line_takes_the_form_of_its_count_in_either_language() {
        let said = |locale, count: usize| {
            Says::of(locale)
                .say("notices.line.comments", &params(json!({ "count": count })))
                .unwrap()
        };
        assert_eq!(said("en", 1), "1 comment waits for an answer");
        assert_eq!(said("en", 5), "5 comments wait for an answer");
        // Each of the three Russian forms is another sentence.
        let forms: std::collections::BTreeSet<String> = [21, 22, 25, 111]
            .into_iter()
            .map(|count| said("ru-RU", count).replace(char::is_numeric, ""))
            .collect();
        assert_eq!(forms.len(), 3);
        assert_eq!(
            said("ru", 11).replace("11", "5"),
            said("ru", 5),
            "eleven is many, not one"
        );
    }

    #[test]
    fn a_sentence_is_said_without_what_nobody_kept() {
        let says = Says::of("en");
        let whole = params(json!({ "title": "Night Ferry", "date": "2026-12-27" }));
        assert_eq!(
            says.say("journal.release.notReady", &whole).unwrap(),
            "“Night Ferry” goes out on 27 December but is not ready."
        );
        assert_eq!(
            says.say("journal.release.notReady", &Map::new()).unwrap(),
            "goes out on but is not ready."
        );
        let sums = params(json!({ "spent": 12.5, "budget": 10 }));
        assert_eq!(
            says.say("journal.assistant.overBudget", &sums).unwrap(),
            "This week’s runs cost $12.50, over the $10.00 budget."
        );
        assert_eq!(says.say("nowhere.atAll", &whole), None);
    }

    /// Every source has a sentence for the phone, whatever it found: a key
    /// that names itself would be sent as it is.
    #[test]
    fn every_kind_of_notice_is_said_in_words() {
        const HERE: Place<'_> = Place {
            id: "here",
            name: "Harbour",
            here: true,
        };
        let kinds: [(Source, &[&str]); 7] = [
            (Source::Copies, &["failed"]),
            (Source::Packs, &["new", "update"]),
            (Source::Updates, &["app", "plugin"]),
            (Source::Methods, &["skills", "profile"]),
            (Source::Builds, &["made", "failed"]),
            (Source::Playlists, &["check", "unsorted", "apart"]),
            (Source::Proposals, &["version", "work", "something new"]),
        ];
        let bare = [
            Source::Comments,
            Source::Questions,
            Source::Drafts,
            Source::Cloud,
        ];
        let mut said = Vec::new();
        for locale in ["en", "ru"] {
            for (source, kind) in kinds
                .iter()
                .flat_map(|(source, kinds)| kinds.iter().map(|kind| (*source, Some(*kind))))
                .chain(bare.map(|source| (source, None)))
            {
                let mut notice = Notice::new(HERE, source, None, "catalogue");
                notice.kind = kind.map(str::to_owned);
                notice.count = 3;
                let (title, about) = Says::of(locale).notice(&notice);
                assert!(
                    !title.contains(source.as_str()) || locale == "en",
                    "{title}"
                );
                assert!(
                    !title.contains("notices.") && !title.contains("{{"),
                    "{title}"
                );
                assert_eq!(about, None);
                said.push(title);
            }
        }
        assert_eq!(said.len(), 38);
    }

    #[test]
    fn a_warning_is_said_as_the_history_says_it() {
        let conn = crate::db::open_in_memory().unwrap();
        crate::profile::seed(&conn, crate::profile::DEFAULT_KIND).unwrap();
        let profile = crate::actions::active_profile_id(&conn).unwrap();
        crate::journal::record(
            &conn,
            &profile,
            Record::new("release.notReady")
                .param("title", "Night Ferry")
                .param("date", "2026-12-27")
                .warn(),
        );
        let place = Place {
            id: "here",
            name: "",
            here: true,
        };
        let notices = of_space(&conn, place);
        let card = Says::of("en").notice_card(&notices[0], Some("Harbour"));
        assert_eq!(
            card.title.as_deref(),
            Some("“Night Ferry” goes out on 27 December but is not ready.")
        );
        assert_eq!(card.text, "Harbour");
    }

    #[test]
    fn a_comment_is_shown_with_its_page() {
        let comment = HeardComment {
            id: "c1".into(),
            author: None,
            body: "word ".repeat(200),
            title: Some("Night Ferry".into()),
            url: Some("https://example.com/c1".into()),
            picture: None,
        };
        let card = Says::of("en").comment_card(&comment, None, true);
        assert_eq!(card.title.as_deref(), Some("Somebody on “Night Ferry”"));
        assert!(card.text.chars().count() <= PIECE + 1 && card.text.ends_with("word…"));
        let labels: Vec<_> = card.buttons.iter().map(|one| one.label.as_str()).collect();
        assert_eq!(labels, ["Reply", "Open page", "In an hour"]);
    }
}
