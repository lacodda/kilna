//! The skills of a profile, served two ways: read by the `guide` tool, and
//! offered as the client's own prompts (FR-17).

use rusqlite::Connection;
use serde_json::{Value, json};

use super::call::{Call, active, arg, compact, find_work};
use super::schema::{Told, text_arg};
use super::{Failure, INVALID_PARAMS};
use crate::error::{Error, Result};
use crate::words::folded;
use crate::work::WorkFilter;

/// The skills of a profile as an agent picks among them: what each is, when
/// to reach for it, what it is for and about, and what it answers with -
/// never its method, which `guide` opens one at a time (FR-17).
pub(super) fn guides(
    config: &crate::profile::config::ProfileConfig,
    kind: Option<&str>,
    scope: Option<&str>,
) -> Vec<Value> {
    config
        .prompts
        .iter()
        .filter(|p| kind.is_none_or(|kind| config.offers(p, kind)))
        .filter(|p| scope.is_none_or(|scope| scope_word(p) == scope))
        .map(|p| {
            json!({
                "key": p.key, "label": p.label, "description": p.description,
                "when": p.when, "category": p.category, "kinds": p.kinds,
                "scope": scope_word(p), "produces": p.produces,
                "show_in_ui": p.show_in_ui, "has_method": p.method().is_some(),
            })
        })
        .collect()
}

/// What a skill is about, as one word: `work` when it says nothing.
fn scope_word(prompt: &crate::assistant::prompt::PromptTemplate) -> &str {
    prompt
        .scope
        .as_deref()
        .map(str::trim)
        .filter(|scope| !scope.is_empty())
        .unwrap_or("work")
}

/// How an agent hands back what a skill produces: through the tool that
/// proposes that thing, or as prose for the person to read.
fn answer_with(prompt: &crate::assistant::prompt::PromptTemplate) -> String {
    use crate::assistant::prompt::Produces;
    match prompt.produces() {
        Produces::Prose => "prose: answer the person in the conversation".into(),
        Produces::Score => "`propose_score`, along the kind's axes".into(),
        Produces::Version(role) => format!("`propose_version` in the role `{role}`"),
        Produces::Scenes(_) => "`propose_scenes`".into(),
        Produces::Canon => "`propose_canon`".into(),
        Produces::Words => "`propose_words`".into(),
        Produces::Properties => {
            "`propose_work` with what you would change of its title, `tags`, `marks`, `tier`, \
             `vibe` and `collection`"
                .into()
        }
        Produces::Release => "`propose_release`".into(),
        Produces::CoverIdeas => "`propose_cover`".into(),
        Produces::Trials => "`propose_trials`".into(),
        Produces::Cards(board) => format!("`propose_cards` onto the board `{board}`"),
        Produces::Conception => {
            "`propose_work` with the idea field and the brief as a version".into()
        }
        Produces::Comment
        | Produces::Reply
        | Produces::Description
        | Produces::CardPrompt
        | Produces::CardNote
        | Produces::Bricks => "prose: kilna applies this answer only from the window".into(),
    }
}

/// One skill whole, with what its method leans on in this space: the axes it
/// judges by and their rubrics, the roles it writes into, the statuses, the
/// doors, the boards and the style types - read live, never copied into an
/// agent's own files.
pub(super) fn skill_document(
    config: &crate::profile::config::ProfileConfig,
    prompt: &crate::assistant::prompt::PromptTemplate,
    kind: Option<&str>,
) -> Value {
    let kinds: Vec<Value> = config
        .work_kinds
        .iter()
        .filter(|k| kind.map_or_else(|| config.offers(prompt, &k.key), |kind| k.key == kind))
        .map(|k| {
            json!({
                "key": k.key, "label": k.label,
                "axes": k.axes, "tiers": k.tiers,
                "version_roles": k.version_roles.iter().map(|r| json!({ "key": r.key, "label": r.label })).collect::<Vec<_>>(),
                "statuses": k.statuses.iter().map(|s| json!({ "key": s.key, "label": s.label })).collect::<Vec<_>>(),
                "release_kinds": k.release_kinds.iter().map(|r| json!({ "key": r.key, "label": r.label })).collect::<Vec<_>>(),
                "conception": k.conception,
            })
        })
        .collect();
    let mut entry = guides(config, None, None)
        .into_iter()
        .find(|g| g["key"] == prompt.key.as_str())
        .unwrap_or_default();
    if let Some(entry) = entry.as_object_mut() {
        entry.remove("has_method");
    }
    json!({
        "skill": entry,
        "method": prompt.method(),
        "message": prompt.sends().then_some(prompt.template.as_str()),
        "answer_with": answer_with(prompt),
        "workspace_context": {
            "kinds": kinds,
            // Whole, as `workspace` gives them: a board's kinds of card with
            // their fields and each field's shape, a style type's form and
            // families - what a method that writes onto a board or into the
            // dictionary has to shape its answer by (v0.181).
            "boards": config.boards,
            "style_types": super::tools::style_types(config),
            "reading": "`catalogue`, `work`, `text`, `scores`, `canon`, `notes`, `register`, `brief`, `search`",
            "proposing": "the `propose_*` tools: you propose, the person applies it in kilna",
        },
    })
}

/// The profile's skills as MCP prompts (FR-17): each by its key, with the
/// work it is about and whatever else its message reads - the version, the
/// scene, the lines selected, the style bricks picked, the person's day - as
/// its arguments, and the space it is read from, which `space` may change.
/// The answer names that space in its `_meta`, since a client lists the
/// prompts of one space at a time (v0.181).
pub(super) fn list_prompts(
    conn: &Connection,
    space: Option<&super::SpaceInfo>,
) -> std::result::Result<Value, Failure> {
    let profile = active(conn).map_err(|err| Failure {
        code: INVALID_PARAMS,
        message: err.to_string(),
    })?;
    let prompts: Vec<Value> = profile
        .config
        .prompts
        .iter()
        .map(|p| {
            let said = p
                .when
                .as_ref()
                .or(p.description.as_ref())
                .map(|label| label.as_str().to_owned());
            json!({
                "name": p.key,
                "title": p.label.as_str(),
                "description": said,
                "arguments": arguments_of(p),
            })
        })
        .collect();
    let mut listed = json!({ "prompts": prompts });
    if let Some(space) = space {
        listed["_meta"] = json!({ "kilna/space": space.name, "kilna/spaces": space.others });
    }
    Ok(listed)
}

/// What a skill's prompt takes: the work always, then what its message
/// reads beyond the work, then the space.
fn arguments_of(prompt: &crate::assistant::prompt::PromptTemplate) -> Vec<Value> {
    let reads = prompt.placeholders();
    let reads_any = |names: &[&str]| {
        reads.iter().any(|one| {
            names
                .iter()
                .any(|name| one == name || one.starts_with(&format!("{name}:")))
        })
    };
    let mut out = vec![json!({
        "name": "work",
        "description": "The work it is about, by id or exact title; the method alone when left out",
        "required": false,
    })];
    let mut add = |name: &str, description: &str| {
        out.push(json!({ "name": name, "description": description, "required": false }));
    };
    if prompt.sends() && reads_any(&["body", "role", "version"]) {
        add(
            "version",
            "A version of the work, by id: its text stands for the body; the current one when left out",
        );
    }
    if reads_any(&["version"]) {
        add(
            "against",
            "The version it is held against, by id; the one it follows when left out",
        );
    }
    if reads_any(&["scene"]) {
        add(
            "scene",
            "A scene of the work's storyboard, by its number or id",
        );
    }
    if reads_any(&["selection"]) {
        add(
            "selection",
            "The lines of the text the skill is about, as selected",
        );
    }
    if reads_any(&["styles"]) {
        add(
            "styles",
            "Style bricks picked from the dictionary, by id, separated by commas, in the order picked",
        );
    }
    if reads_any(&[crate::assistant::prompt::WEEK]) {
        add(
            "today",
            "The person's day, YYYY-MM-DD: the week it falls in is the one read",
        );
    }
    add(
        "space",
        "A space by name, as `workspace` lists them; the one kilna last opened when left out",
    );
    out
}

/// What a skill's message is rendered against beside the work, as an agent
/// names it - in a prompt's arguments or in `guide`'s (v0.181). Before it, a
/// message was rendered with nothing: a scene's skill sent a hole where the
/// scene should be, or was refused.
#[derive(Debug, Default)]
struct Beside {
    version: Option<String>,
    against: Option<String>,
    scene: Option<String>,
    selection: Option<String>,
    styles: Vec<String>,
    today: Option<String>,
}

impl Beside {
    /// Read from what `named` answers by an argument's name; a scene named by
    /// its number is found on the work's board.
    fn read(
        conn: &Connection,
        work_id: &str,
        named: impl Fn(&str) -> Option<String>,
    ) -> Result<Self> {
        let scene = match named("scene") {
            Some(scene) => {
                let board = crate::scene::for_work(conn, work_id)?;
                let found = board
                    .iter()
                    .find(|one| one.id == scene || one.position.to_string() == scene)
                    .ok_or_else(|| Error::refused("mcp.unknownScene").param("scene", scene))?;
                Some(found.id.clone())
            }
            None => None,
        };
        Ok(Self {
            version: named("version"),
            against: named("against"),
            scene,
            selection: named("selection"),
            styles: named("styles")
                .map(|list| {
                    list.split(',')
                        .map(str::trim)
                        .filter(|id| !id.is_empty())
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default(),
            today: named("today"),
        })
    }

    fn context(&self) -> crate::assistant::prompt::Context<'_> {
        crate::assistant::prompt::Context {
            version_id: self.version.as_deref(),
            against_id: self.against.as_deref(),
            scene_id: self.scene.as_deref(),
            style_brick_ids: &self.styles,
            selection: self.selection.as_deref(),
            today: self.today.as_deref(),
        }
    }
}

/// An argument as text, trimmed; none when absent or blank. A number is read
/// as its text, so a scene may be named `3`.
fn text_of(value: Option<&Value>) -> Option<String> {
    let text = match value? {
        Value::String(text) => text.trim().to_owned(),
        Value::Number(number) => number.to_string(),
        _ => return None,
    };
    (!text.is_empty()).then_some(text)
}

/// The arguments of a prompt as the person said them, put back together where
/// the client cut a title into words (v1.37).
///
/// Claude Code splits what follows a slash command on spaces, hands the words
/// out to the arguments in the order a prompt lists them, and drops what is
/// left over: `Harbour lights` arrived as the work `Harbour` and its version
/// `lights`. So the longest run of words that is a title is the work, and the
/// words after it are the arguments after it. A title in quotes comes whole
/// and is left as it came.
///
/// `space_is_a_word` is said when what stands for the space names none: it is
/// then one more word of the line.
pub(super) fn regrouped(conn: &Connection, params: &Value, space_is_a_word: bool) -> Result<Value> {
    let profile = active(conn)?;
    let as_it_came = || Ok(params.clone());
    let Some(prompt) = params
        .get("name")
        .and_then(Value::as_str)
        .and_then(|name| profile.config.prompts.iter().find(|p| p.key == name))
    else {
        return as_it_came();
    };
    let names: Vec<String> = arguments_of(prompt)
        .iter()
        .filter_map(|argument| argument["name"].as_str())
        .filter(|name| space_is_a_word || *name != "space")
        .map(str::to_owned)
        .collect();
    let words: Vec<String> = names
        .iter()
        .map_while(|name| text_of(params.pointer(&format!("/arguments/{name}"))))
        .collect();
    let whole = |word: &String| word.contains(char::is_whitespace);
    if words.len() < 2 || whole(&words[0]) || crate::work::get(conn, &words[0])?.is_some() {
        return as_it_came();
    }

    let titles: Vec<String> = crate::work::list(conn, &profile.id, &WorkFilter::default())?
        .into_iter()
        .map(|work| work.title)
        .collect();
    let line = words.join(" ");
    // With every argument taken, the space among them, the client may have
    // dropped the end of the line: a longer title that begins with it is as
    // likely as the one read.
    let mut longer: Vec<&String> = Vec::new();
    if space_is_a_word && words.len() == names.len() {
        let begins = format!("{} ", folded(&line));
        longer = titles
            .iter()
            .filter(|title| folded(title).starts_with(&begins))
            .collect();
    }
    let read = (1..=words.len()).rev().find(|count| {
        let said = folded(&words[..*count].join(" "));
        !said.is_empty() && titles.iter().any(|title| folded(title) == said)
    });
    let (work, taken) = match (read, longer.as_slice()) {
        (Some(count), _) if count < words.len() && longer.is_empty() => {
            (words[..count].join(" "), count)
        }
        (Some(_), []) => (line, words.len()),
        (None, [one]) => ((*one).clone(), words.len()),
        // Nothing by that name: refused by the whole line, not its first word.
        (None, []) => (line, words.len()),
        (_, several) => {
            let near = several
                .iter()
                .map(|title| format!("“{title}”"))
                .collect::<Vec<_>>()
                .join(", ");
            return Err(Error::refused("mcp.titleCut")
                .param("line", line)
                .param("near", near));
        }
    };

    let mut params = params.clone();
    if let Some(arguments) = params.get_mut("arguments").and_then(Value::as_object_mut) {
        for name in &names {
            arguments.remove(name);
        }
        arguments.insert("work".into(), json!(work));
        for (name, word) in names[1..].iter().zip(&words[taken..]) {
            arguments.insert(name.clone(), json!(word));
        }
    }
    Ok(params)
}

/// One skill as a prompt: its method, then its message filled from the work
/// and what its arguments name beside it - or the method alone, to be applied
/// as the person asks.
pub(super) fn get_prompt(conn: &Connection, params: &Value) -> std::result::Result<Value, Failure> {
    let failed = |message: String| Failure {
        code: INVALID_PARAMS,
        message,
    };
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| failed("prompts/get needs a `name`".into()))?;
    let profile = active(conn).map_err(|err| failed(err.to_string()))?;
    let prompt = profile
        .config
        .prompts
        .iter()
        .find(|p| p.key == name)
        .ok_or_else(|| failed(format!("kilna has no skill keyed `{name}`")))?;
    let params = &regrouped(conn, params, false).map_err(|err| failed(err.to_string()))?;
    let argument = |key: &str| text_of(params.pointer(&format!("/arguments/{key}")));
    let work = argument("work");

    let mut text = String::new();
    if let Some(method) = prompt.method() {
        text.push_str(method);
        text.push_str("\n\n---\n\n");
    }
    match (work, prompt.sends()) {
        (Some(named), true) => {
            let found = find_work(conn, &profile.id, &named).map_err(|err| failed(err.to_string()))?;
            let beside =
                Beside::read(conn, &found.id, argument).map_err(|err| failed(err.to_string()))?;
            let rendered = crate::assistant::task::message_about(
                conn,
                &found.id,
                prompt,
                beside.context(),
            )
            .map_err(|err| failed(err.to_string()))?;
            text.push_str(&rendered);
        }
        (Some(named), false) => {
            let found = find_work(conn, &profile.id, &named).map_err(|err| failed(err.to_string()))?;
            text.push_str(&format!(
                "Apply this to the work \"{}\" (id `{}`): read it with `work` and `text`, and propose \
                 through {}.",
                found.title,
                found.id,
                answer_with(prompt)
            ));
        }
        (None, _) => text.push_str(&format!(
            "Apply this to the work the person names: find it with `catalogue`, read it with `work` \
             and `text`, and propose through {}.",
            answer_with(prompt)
        )),
    }
    Ok(json!({
        "description": prompt.label.as_str(),
        "messages": [{ "role": "user", "content": { "type": "text", "text": text } }],
    }))
}

/// What a client is told of `guide`.
pub(super) fn guide_told() -> Told {
    Told::new(
        "The skills of this profile - its methods of critique, scoring, writing, video, covers, \
         styles, canon and release, each with when to use it. Without `skill`: the catalogue, \
         narrowed by `kind` and `scope`. With `skill`: the whole method, the message its button \
         sends, which `propose_*` tool its answer goes through, and the live context of the \
         space - each kind's axes with their rubrics, tiers, roles, statuses and doors, the \
         boards and the style types. Read the method before doing the work it describes.",
        json!({
            "skill": text_arg("A skill's key, as the catalogue lists it"),
            "work": text_arg("With `skill`: a work, by id or exact title - the skill's message written for it, and for a short its stretches, variant and build"),
            "version": text_arg("With `work`: a version of it by id, read as the body in place of the current one"),
            "against": text_arg("With `work`: the version it is held against, by id, for a skill about two versions; the one it follows when left out"),
            "scene": text_arg("With `work`: a scene of its storyboard, by number or id, for a skill about a scene"),
            "selection": text_arg("With `work`: the lines of the text a skill about a selection is about"),
            "styles": text_arg("With `work`: style bricks by id, separated by commas, for a skill that reads the styles picked"),
            "today": text_arg("With `work`: the person's day, YYYY-MM-DD, for a skill that reads the week"),
            "kind": text_arg("A work kind key: only the skills for it, and its context alone"),
            "scope": text_arg("What the skill is about: work, scene, selection, style, comment, canon, release, cover, phrases, lab, board, compare"),
        }),
        &[],
    )
}

/// `guide`: the catalogue of skills, or one skill whole with the live
/// context of the space.
pub(super) fn guide(call: &Call) -> Result<String> {
    let Call { config, args, .. } = *call;
    let kind = arg(args, "kind");
    let scope = arg(args, "scope");
    match arg(args, "skill") {
        None => compact(&json!({ "guides": guides(config, kind, scope) })),
        Some(key) => {
            let skill = config
                .prompts
                .iter()
                .find(|p| p.key == key)
                .ok_or_else(|| {
                    Error::refused("mcp.unknownSkill")
                        .param("skill", key)
                        .param(
                            "known",
                            config
                                .prompts
                                .iter()
                                .map(|p| p.key.as_str())
                                .collect::<Vec<_>>()
                                .join(", "),
                        )
                })?;
            let mut document = skill_document(config, skill, kind);
            // With a work named, the live context of that work (v0.168): the
            // message the skill's button would send about it, and - for a
            // short - its stretches, the variant it wears and its build.
            if let Some(named) = arg(args, "work") {
                let found = find_work(call.conn, &call.profile.id, named)?;
                let message = if skill.sends() {
                    let beside = Beside::read(call.conn, &found.id, |key| text_of(args.get(key)))?;
                    Some(crate::assistant::task::message_about(
                        call.conn,
                        &found.id,
                        skill,
                        beside.context(),
                    )?)
                } else {
                    None
                };
                // Read once, filled (v1.23): with the template beside it an
                // agent took the holes for the message.
                document["message"] = json!(message);
                document["work_context"] = json!({
                    "id": found.id, "title": found.title, "kind": found.kind,
                    "short": crate::short::sheet(call.conn, &found.id)?,
                });
            } else if skill.sends() && !skill.placeholders().is_empty() {
                document["message_reads"] = json!({
                    "placeholders": skill.placeholders(),
                    "note": "A template: name a `work` and `message` comes filled from it",
                });
            }
            compact(&document)
        }
    }
}
