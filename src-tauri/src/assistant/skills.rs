//! The methods of a space, at hand for a question typed in the panel (v1.38,
//! ADR 0202).
//!
//! A button briefs its run with one method. A question typed in the panel had
//! none: asked to score a song "as we do", the assistant made up a way. It is
//! now given the space's methods as skills of Claude Code, each by a line that
//! says when to reach for it, and reads one whole when the question asks.
//!
//! They are given for the one run, as a plugin in a temporary folder: the
//! directory a run starts in stays empty (ADR 0008), and nothing is written
//! into the person's own Claude Code.

use std::path::Path;

use tempfile::TempDir;

use super::prompt::{PromptTemplate, Scope};
use crate::error::Result;
use crate::profile::config::ProfileConfig;

/// What the skills are called by, before the colon: `kilna:score`.
const PLUGIN: &str = "kilna";

/// What a method is followed by. It was written for a button, whose answer
/// kilna reads and offers to keep.
const IN_A_CHAT: &str = "This is how it is done in this space. The question was asked in a \
conversation: answer there, for a person to read. If the method needs a text you were not \
given, ask for it.";

/// The methods a chat about a work of `kind` may need - about no work, every
/// kind's - written out for one run. None when there is nothing to give.
pub fn write(config: &ProfileConfig, kind: Option<&str>) -> Result<Option<TempDir>> {
    let given = given(config, kind);
    if given.is_empty() {
        return Ok(None);
    }

    let dir = tempfile::Builder::new().prefix("kilna-skills-").tempdir()?;
    put(
        &dir.path().join(".claude-plugin").join("plugin.json"),
        &serde_json::json!({
            "name": PLUGIN,
            "version": env!("CARGO_PKG_VERSION"),
            "description": "How things are done in this space of kilna",
        })
        .to_string(),
    )?;
    for (name, action, method) in given {
        // A string of JSON is one of YAML too, whatever is in it.
        let description = serde_json::Value::from(describe(action));
        put(
            &dir.path().join("skills").join(&name).join("SKILL.md"),
            &format!(
                "---\nname: {name}\ndescription: {description}\n---\n\n{method}\n\n{IN_A_CHAT}\n"
            ),
        )?;
    }
    Ok(Some(dir))
}

/// The methods themselves, each by the name it is called by.
fn given<'a>(
    config: &'a ProfileConfig,
    kind: Option<&str>,
) -> Vec<(String, &'a PromptTemplate, &'a str)> {
    let mut given: Vec<(String, &PromptTemplate, &str)> = Vec::new();
    for action in &config.prompts {
        let Some(method) = action.method().filter(|_| serves(config, action, kind)) else {
            continue;
        };
        let name = name_of(&action.key);
        if !name.is_empty() && !given.iter().any(|(taken, ..)| *taken == name) {
            given.push((name, action, method));
        }
    }
    given
}

/// What a question typed in the panel is told of the methods at hand, a line
/// each: the rest of one is read when the question asks for it.
pub fn lines(config: &ProfileConfig, kind: Option<&str>) -> Vec<String> {
    given(config, kind)
        .into_iter()
        .map(|(_, action, _)| describe(action))
        .collect()
}

/// Whether a conversation can do it: it is about a work or its text, and does
/// not read the web - a run that does has nothing else at hand (ADR 0066), and
/// a method is no way around that.
fn serves(config: &ProfileConfig, action: &PromptTemplate, kind: Option<&str>) -> bool {
    !action.web
        && matches!(
            action.scope(),
            Scope::Work | Scope::Selection | Scope::Compare
        )
        && kind.is_none_or(|kind| config.offers(action, kind))
}

/// An action's key as a skill may be named: letters, digits and hyphens.
fn name_of(key: &str) -> String {
    let name: String = key
        .to_lowercase()
        .chars()
        .map(|letter| {
            if letter.is_ascii_alphanumeric() {
                letter
            } else {
                '-'
            }
        })
        .collect();
    name.trim_matches('-').to_owned()
}

/// What the assistant picks it by: its name, then when to reach for it.
fn describe(action: &PromptTemplate) -> String {
    let label = action.label.as_str().trim();
    let when = action
        .when
        .as_ref()
        .or(action.description.as_ref())
        .map(|text| text.as_str().trim())
        .filter(|text| !text.is_empty());
    match when {
        Some(when) => format!("{label}. {when}"),
        None => label.to_owned(),
    }
}

fn put(path: &Path, text: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, text)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    fn names(dir: &TempDir) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir.path().join("skills"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_question_has_the_methods_of_its_kind_of_work() {
        let (conn, profile_id) = fixtures::workspace();
        let mut config = crate::profile::config_for(&conn, &profile_id).unwrap();
        let mut critique = config
            .prompts
            .iter()
            .find(|action| action.key == "critique")
            .unwrap()
            .clone();
        critique.key = "Hard_look".into();
        critique.method = Some("Read it aloud first.".into());
        critique.when = Some("Asked to be \"hard\": or\nnot at all".into());
        critique.kinds = vec!["song".into()];
        let changed = |change: &dyn Fn(&mut PromptTemplate)| {
            let mut action = critique.clone();
            change(&mut action);
            action
        };
        config.prompts = vec![
            critique.clone(),
            changed(&|one| {
                one.key = "for-clips".into();
                one.kinds = vec!["video".into()];
            }),
            changed(&|one| {
                one.key = "research".into();
                one.web = true;
            }),
            changed(&|one| {
                one.key = "shot".into();
                one.scope = Some("scene".into());
            }),
            changed(&|one| {
                one.key = "button".into();
                one.method = None;
            }),
        ];

        let song = write(&config, Some("song")).unwrap().unwrap();
        assert_eq!(names(&song), ["hard-look"]);
        assert_eq!(lines(&config, Some("song")).len(), 1);
        let text = std::fs::read_to_string(song.path().join("skills/hard-look/SKILL.md")).unwrap();
        let label = critique.label.as_str();
        assert!(
            text.starts_with(&format!(
                "---\nname: hard-look\n\
                 description: \"{label}. Asked to be \\\"hard\\\": or\\nnot at all\"\n---\n\n\
                 Read it aloud first.\n"
            )),
            "{text}"
        );
        let told = std::fs::read_to_string(song.path().join(".claude-plugin/plugin.json"));
        let told: serde_json::Value = serde_json::from_str(&told.unwrap()).unwrap();
        assert_eq!(told["name"], PLUGIN);

        let anything = write(&config, None).unwrap().unwrap();
        assert_eq!(names(&anything), ["for-clips", "hard-look"]);
        assert!(write(&config, Some("post")).unwrap().is_none());

        let place = song.path().to_owned();
        drop(song);
        assert!(!place.exists(), "it is there for one run");
    }
}
