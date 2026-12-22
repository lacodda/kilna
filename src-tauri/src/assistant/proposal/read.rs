//! Finding what an answer proposes in what it says, and holding it to the
//! profile: the axes, the fields and the scenes the space has.

use super::*;

/// The shape an answer is asked to produce.
#[derive(Debug, Clone, Deserialize)]
struct RawScore {
    #[serde(default)]
    axes: Map<String, Value>,
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    vibe: Option<crate::work::Vibe>,
}

/// The idea and the brief a refining answer proposes: the fenced block's two
/// texts, either of which may be missing. None when the answer holds no
/// block, or the block says nothing.
pub fn read_conception(body: &str) -> Option<(Option<String>, Option<String>)> {
    let block = fenced_json(body)?;
    let raw: Value = serde_json::from_str(&block).ok()?;
    let text = |key: &str| {
        raw.get(key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
    };
    let (idea, brief) = (text("idea"), text("brief"));
    (idea.is_some() || brief.is_some()).then_some((idea, brief))
}

/// The proposal a reply's answer makes: three replies when it holds the
/// block (v0.162), the whole answer as the one reply otherwise.
pub fn read_reply(body: &str, comment_id: &str) -> Proposal {
    let plain = || Proposal::Reply {
        comment_id: comment_id.to_owned(),
        variants: Vec::new(),
        translation: None,
        context: None,
        language: None,
    };
    let Some(block) = fenced_json(body) else {
        return plain();
    };
    let Ok(raw) = serde_json::from_str::<Map<String, Value>>(&block) else {
        return plain();
    };
    let text = |key: &str| {
        raw.get(key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    };
    let variants: Vec<ReplyVariant> = raw
        .get("variants")
        .and_then(Value::as_array)
        .map(|all| {
            all.iter()
                .filter_map(|one| {
                    let reply = one.get("reply").and_then(Value::as_str)?.trim().to_owned();
                    (!reply.is_empty()).then(|| ReplyVariant {
                        reply,
                        translation: one
                            .get("translation")
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|said| !said.is_empty())
                            .map(str::to_owned),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    if variants.is_empty() {
        return plain();
    }
    Proposal::Reply {
        comment_id: comment_id.to_owned(),
        variants,
        translation: text("translation"),
        context: text("context"),
        language: text("language"),
    }
}

/// Find what a release goes out under in an answer.
///
/// Accepts the block the instruction asks for - `{"fields": {...}}` - and the
/// bare object a model sometimes writes instead, since both say the same
/// thing. Only the kind's own keys are kept, each tidied to its shape (a line
/// stays one line, tags lose repeats); a key the kind does not name is listed
/// in `unknown`. An answer that fills no field at all is refused with the
/// reason: an empty proposal is a button that does nothing.
pub fn read_release(
    body: &str,
    release_id: &str,
    fields: &[crate::profile::config::ReleaseField],
) -> std::result::Result<Proposal, String> {
    let block = fenced_json(body).ok_or("the answer holds no json block")?;
    let raw: Value =
        serde_json::from_str(&block).map_err(|err| format!("the block is not JSON: {err}"))?;
    release_from_value(&raw, release_id, fields)
}

/// A release's fields read out of the value an answer gave. See
/// [`read_release`]. What it left empty it had nothing to say of.
fn release_from_value(
    raw: &Value,
    release_id: &str,
    fields: &[crate::profile::config::ReleaseField],
) -> std::result::Result<Proposal, String> {
    let (kept, unknown) = release_words(raw, fields, false)?;
    if kept.is_empty() {
        return Err("the block fills none of the release's fields".to_owned());
    }
    Ok(Proposal::Release {
        release_id: release_id.to_owned(),
        fields: kept,
        unknown,
        unknown_playlists: Vec::new(),
        slot: None,
    })
}

/// A release's fields as `raw` says them, each a text tidied to its shape,
/// and the keys its kind does not have. With `clears`, a field said empty -
/// `""`, `[]`, null - is kept as an empty text: an agent that names a field
/// and leaves it empty is clearing it (v0.250), where an answer that fills a
/// form leaves empty what it had no words for.
pub fn release_words(
    raw: &Value,
    fields: &[crate::profile::config::ReleaseField],
    clears: bool,
) -> std::result::Result<(Map<String, Value>, Vec<String>), String> {
    let object = raw
        .get("fields")
        .and_then(Value::as_object)
        .or_else(|| raw.as_object())
        .ok_or("the block is not an object of fields")?;
    let mut kept = Map::new();
    let mut unknown = Vec::new();
    for (key, value) in object {
        let Some(field) = fields.iter().find(|field| field.key == *key) else {
            unknown.push(key.clone());
            continue;
        };
        let text = match value {
            Value::String(text) => text.clone(),
            Value::Array(items) => items
                .iter()
                .map(|item| match item {
                    Value::String(text) => text.clone(),
                    other => other.to_string(),
                })
                .collect::<Vec<_>>()
                .join(", "),
            Value::Null => String::new(),
            other => other.to_string(),
        };
        let text = crate::release_meta::tidy(&text, field);
        if text.is_empty() && !clears {
            continue;
        }
        kept.insert(key.clone(), Value::String(text));
    }
    Ok((kept, unknown))
}

/// Find a comment in an answer to a screenshot.
///
/// `channel` and `work_id` are where the screenshot was pasted. An answer
/// with no block, or with a block that holds no text, is refused with the
/// reason rather than proposing an empty comment: a comment is its words.
pub fn read_comment(
    body: &str,
    channel: &str,
    work_id: Option<String>,
) -> std::result::Result<Proposal, String> {
    let block = fenced_json(body).ok_or("the answer holds no comment block")?;
    let raw: Map<String, Value> = serde_json::from_str(&block)
        .map_err(|err| format!("the comment block is not JSON: {err}"))?;
    let text = |key: &str| {
        raw.get(key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty() && *value != "null")
            .map(str::to_owned)
    };
    let body = text("text").ok_or("the comment block holds no text")?;
    // A day that is not one is dropped rather than refusing the comment: the
    // words are what matter, and the day is a field the person can fill in.
    let commented_on = text("day").filter(|day| crate::comment::is_day(day));
    Ok(Proposal::Comment {
        channel: channel.to_owned(),
        work_id,
        author: text("author"),
        body,
        commented_on,
        about: text("about"),
    })
}

/// What reading a storyboard out of an answer came to.
#[derive(Debug, Clone, PartialEq)]
pub enum ReadScenes {
    /// No block: an answer to read.
    Nothing,
    /// A board, checked against the kind.
    Proposal(Box<Proposal>),
    /// A block that could not become a board, and why — said rather than
    /// dropped, because a button that never appears is a silent nothing.
    Refused(String),
}

/// Find a storyboard in an answer, if it holds one.
///
/// A block in the wrong words is not silently nothing: the answer is still
/// an answer, but the reason there is no button travels with it. `only`
/// narrows a revision to the scene the action was about — a revision that
/// numbers another scene is refused rather than applied to a stranger — and
/// `only_block` narrows it to one prompt block of that scene the same way.
pub fn read_scenes(
    body: &str,
    kind: &WorkKind,
    change: BoardChange,
    only: Option<i64>,
    only_block: Option<&str>,
) -> ReadScenes {
    let Some(block) = fenced_json(body) else {
        return ReadScenes::Nothing;
    };
    let raw: RawScenes = match serde_json::from_str(&block) {
        Ok(raw) => raw,
        Err(error) => {
            return ReadScenes::Refused(format!("the json block is not a board: {error}"));
        }
    };
    if raw.scenes.is_empty() {
        return ReadScenes::Refused("the json block names no scenes".into());
    }
    let scenes = match scenes_from(&raw.scenes, kind) {
        Ok(scenes) => scenes,
        Err(error) => return ReadScenes::Refused(error.to_string()),
    };
    if change == BoardChange::Revise {
        if let Some(missing) = scenes.iter().position(|scene| scene.position.is_none()) {
            return ReadScenes::Refused(format!(
                "scene {} of the revision has no `position`; a revision names the numbers it changes",
                missing + 1
            ));
        }
        if let Some(only) = only
            && let Some(other) = scenes
                .iter()
                .find(|scene| scene.position != Some(only))
                .and_then(|scene| scene.position)
        {
            return ReadScenes::Refused(format!(
                "the answer revised scene {other}; the action was about scene {only}"
            ));
        }
        // Aimed at one block, an answer that writes another is refused the
        // same way an answer about another scene is. It would be applied —
        // the blocks are laid over, not put in place — but it would still
        // rewrite a prompt nobody asked it to, and quietly.
        if let Some(only_block) = only_block
            && let Some(other) = scenes
                .iter()
                .flat_map(|scene| scene.blocks.keys())
                .find(|key| key.as_str() != only_block)
        {
            return ReadScenes::Refused(format!(
                "the answer wrote the `{other}` block; the action was about `{only_block}`"
            ));
        }
    }
    ReadScenes::Proposal(Box::new(Proposal::Scenes { scenes, change }))
}

#[derive(Deserialize)]
struct RawScenes {
    #[serde(default)]
    scenes: Vec<Value>,
}

/// Find a scoring proposal in an answer, if it holds one.
///
/// Returns `None` rather than an error when there is no block: an action can be
/// asked for a score and answer in prose anyway, and that is a reply to read,
/// not a failure to report.
pub fn read_score(body: &str, config: &ProfileConfig, kind: &str) -> Option<Proposal> {
    let raw: RawScore = serde_json::from_str(&fenced_json(body)?).ok()?;
    let mut proposal = score_from(raw.axes, raw.note, config.vocabulary(kind))?;
    if let Proposal::Score {
        vibe, vibe_dropped, ..
    } = &mut proposal
    {
        (*vibe, *vibe_dropped) = vibe_from(raw.vibe, config);
    }
    Some(proposal)
}

/// A vibe an answer or an agent proposed, as it can be kept: only the lines
/// said with a word of the profile's (FR-02). A word the profile does not
/// have is dropped rather than refusing the score it came with - the marks
/// are the answer, the vibe a suggestion beside them. The words dropped come
/// back beside it, in the order of the lines, to be named on the card.
pub fn vibe_from(
    raw: Option<crate::work::Vibe>,
    config: &ProfileConfig,
) -> (Option<crate::work::Vibe>, Vec<String>) {
    let axes = config.vibe();
    let Some(raw) = raw.and_then(crate::work::Vibe::kept) else {
        return (None, Vec::new());
    };
    let mut dropped = Vec::new();
    let mut known = |key: Option<String>, words: Vec<&str>| match key {
        Some(key) if words.contains(&key.as_str()) => Some(key),
        Some(key) => {
            dropped.push(key);
            None
        }
        None => None,
    };
    let kept = crate::work::Vibe {
        mood: known(
            raw.mood,
            axes.moods.iter().map(|m| m.key.as_str()).collect(),
        ),
        character: known(
            raw.character,
            axes.characters.iter().map(|c| c.key.as_str()).collect(),
        ),
        complexity: known(
            raw.complexity,
            axes.complexities.iter().map(|c| c.key.as_str()).collect(),
        ),
    }
    .kept();
    (kept, dropped)
}

/// A scoring proposal out of marks by axis key, checked against the profile.
///
/// The check the fenced block gets, and the same one an agent's `propose_score`
/// gets: unknown axes are named rather than dropped silently, marks are clamped
/// to the axis scale, and marks on no known axis at all are nothing to propose.
pub fn score_from(
    raw: Map<String, Value>,
    note: Option<String>,
    config: &WorkKind,
) -> Option<Proposal> {
    let Marks {
        axes,
        note,
        unknown,
        missing,
    } = marks_from(raw, note, config)?;
    Some(Proposal::Score {
        vibe: None,
        vibe_dropped: Vec::new(),
        axes,
        note,
        unknown,
        missing,
    })
}

/// Marks by axis key, checked against a kind — see [`score_from`].
pub fn marks_from(
    raw: Map<String, Value>,
    note: Option<String>,
    config: &WorkKind,
) -> Option<Marks> {
    let mut axes = Map::new();
    let mut unknown = Vec::new();

    for (key, value) in raw {
        match config.axes.iter().find(|axis| axis.key == key) {
            // Clamped rather than refused: an answer that says 11 out of 10
            // means "as high as it goes", and throwing the whole proposal away
            // over one number would waste the rest of it.
            Some(axis) => {
                if let Some(number) = value.as_f64() {
                    let bounded = number.clamp(0.0, axis.scale);
                    axes.insert(key, serde_json::json!(bounded));
                } else {
                    unknown.push(key);
                }
            }
            None => unknown.push(key),
        }
    }

    let missing: Vec<String> = config
        .axes
        .iter()
        .filter(|axis| !axes.contains_key(&axis.key))
        .map(|axis| axis.key.clone())
        .collect();

    // Nothing usable is nothing to propose. A block naming only axes the
    // profile dropped is not a score, and offering to apply it would be
    // offering to write an empty snapshot.
    if axes.is_empty() {
        return None;
    }

    unknown.sort();

    Some(Marks {
        axes,
        note: note.filter(|note| !note.trim().is_empty()),
        unknown,
        missing,
    })
}

/// Overview fields out of a map by key, checked against the profile.
///
/// The same bargain as the axes: a key the profile has no field for is named
/// rather than written — a value under an unknown key would sit in `meta`
/// where no screen shows it. Values are kept as given; the overview stores
/// what is typed and a number that is not one yet stays as typed there too.
/// Empty values are dropped: an agent that sends `""` for a field it has
/// nothing to say about must not blank what is there.
/// The fields of a proposed release, split into what the release kind has and
/// what it does not.
///
/// The same rule a work's overview fields follow: an unknown key is reported
/// rather than stored, and a blank value is dropped rather than written as an
/// empty box. The vocabulary is the release kind's, not the profile's — a
/// clip and a beta read are asked for different things, and a key belonging
/// to the other one is as unknown here as a key belonging to nothing.
pub fn release_fields_from(
    raw: Map<String, Value>,
    kind: &crate::profile::config::ReleaseKind,
) -> (Map<String, Value>, Vec<String>) {
    let mut fields = Map::new();
    let mut unknown = Vec::new();

    for (key, value) in raw {
        if !kind.fields.iter().any(|field| field.key == key) {
            unknown.push(key);
            continue;
        }
        let empty = match &value {
            Value::Null => true,
            Value::String(text) => text.trim().is_empty(),
            _ => false,
        };
        if !empty {
            fields.insert(key, value);
        }
    }

    unknown.sort();
    (fields, unknown)
}

pub fn fields_from(
    raw: Map<String, Value>,
    config: &ProfileConfig,
) -> (Map<String, Value>, Vec<String>) {
    let mut fields = Map::new();
    let mut unknown = Vec::new();

    for (key, value) in raw {
        if !config.work_meta_fields.iter().any(|field| field.key == key) {
            unknown.push(key);
            continue;
        }
        let empty = match &value {
            Value::Null => true,
            Value::String(text) => text.trim().is_empty(),
            _ => false,
        };
        if !empty {
            fields.insert(key, value);
        }
    }

    unknown.sort();
    (fields, unknown)
}

/// Scenes out of what an agent sent, checked against the kind — the check
/// the storyboard's own writer makes, made here so the package is refused
/// whole before it lands, the way an unknown role refuses a package.
///
/// A shot type or a block key the kind does not name is a refusal, not an
/// omission: a scene typed as `closeup` when the vocabulary says `close`
/// would never be found by the board's filter, and a block under a key no
/// template reads would never be shown. A kind with no storyboard at all
/// takes no scenes. Numbers, when given, start at 1; a scene cannot end
/// before it starts.
pub fn scenes_from(raw: &[Value], kind: &WorkKind) -> crate::error::Result<Vec<PackagedScene>> {
    use crate::error::Error;

    if kind.shot_types.is_empty() && kind.scene_blocks.is_empty() {
        return Err(Error::refused("scene.noStoryboard").param(
            "kind",
            serde_json::to_value(&kind.label).unwrap_or_default(),
        ));
    }
    let names = |keys: &mut dyn Iterator<Item = &str>| {
        let listed: Vec<String> = keys.map(|key| format!("`{key}`")).collect();
        if listed.is_empty() {
            "none".to_owned()
        } else {
            listed.join(", ")
        }
    };

    let mut scenes = Vec::with_capacity(raw.len());
    for (index, item) in raw.iter().enumerate() {
        let Some(item) = item.as_object() else {
            return Err(Error::refused("proposal.sceneNotObject").param("index", index + 1));
        };
        let text = |key: &str| {
            item.get(key)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        };
        let number = |key: &str| item.get(key).and_then(Value::as_f64);

        let position = match item.get("position") {
            None | Some(Value::Null) => None,
            Some(value) => match value.as_i64() {
                Some(position) if position >= 1 => Some(position),
                _ => {
                    return Err(
                        Error::refused("proposal.sceneBadPosition").param("index", index + 1)
                    );
                }
            },
        };

        let shot_type = text("shot_type");
        if let Some(shot) = shot_type.as_deref()
            && !kind.shot_types.iter().any(|s| s.key == shot)
        {
            return Err(Error::refused("proposal.unknownShotType")
                .param("index", index + 1)
                .param("shot", shot)
                .param(
                    "kind",
                    serde_json::to_value(&kind.label).unwrap_or_default(),
                )
                .param(
                    "known",
                    names(&mut kind.shot_types.iter().map(|s| s.key.as_str())),
                ));
        }

        let layer = text("layer");
        if let Some(layer) = layer.as_deref()
            && !kind.layers.iter().any(|l| l.key == layer)
        {
            return Err(Error::refused("proposal.unknownLayer")
                .param("index", index + 1)
                .param("layer", layer)
                .param(
                    "kind",
                    serde_json::to_value(&kind.label).unwrap_or_default(),
                )
                .param(
                    "known",
                    names(&mut kind.layers.iter().map(|l| l.key.as_str())),
                ));
        }

        let mut blocks = Map::new();
        if let Some(given) = item.get("blocks") {
            let Some(given) = given.as_object() else {
                return Err(Error::refused("proposal.blocksNotObject").param("index", index + 1));
            };
            for (key, value) in given {
                if !kind.scene_blocks.iter().any(|b| b.key == *key) {
                    return Err(Error::refused("proposal.unknownBlock")
                        .param("index", index + 1)
                        .param("block", key.clone())
                        .param(
                            "kind",
                            serde_json::to_value(&kind.label).unwrap_or_default(),
                        )
                        .param(
                            "known",
                            names(&mut kind.scene_blocks.iter().map(|b| b.key.as_str())),
                        ));
                }
                // A block is text; a blank one is no block, so an agent that
                // sends "" for what it has nothing to say about leaves the box
                // empty rather than filling it with nothing.
                match value {
                    Value::String(body) if !body.trim().is_empty() => {
                        blocks.insert(key.clone(), Value::String(body.clone()));
                    }
                    Value::String(_) | Value::Null => {}
                    other => {
                        blocks.insert(key.clone(), Value::String(other.to_string()));
                    }
                }
            }
        }

        let starts_at = number("starts_at");
        let ends_at = number("ends_at");
        if let (Some(from), Some(to)) = (starts_at, ends_at)
            && to < from
        {
            return Err(Error::refused("proposal.badSpan")
                .param("index", index + 1)
                .param("from", from)
                .param("to", to));
        }
        for at in [starts_at, ends_at].into_iter().flatten() {
            if !(at.is_finite() && at >= 0.0) {
                return Err(Error::refused("proposal.negativeSeconds").param("index", index + 1));
            }
        }

        // The scene's own bricks and movements, by id (v0.134): checked
        // against the dictionary when the scene is kept.
        let cover_bricks = match item.get("cover_bricks") {
            None | Some(Value::Null) => None,
            Some(value) => Some(
                serde_json::from_value::<crate::cover::Bricks>(value.clone()).map_err(|why| {
                    Error::refused("proposal.sceneBadBricks")
                        .param("index", index + 1)
                        .param("why", why.to_string())
                })?,
            ),
        };
        let motion_bricks = match item.get("motion_bricks") {
            None | Some(Value::Null) => None,
            Some(Value::Array(list)) => Some(
                list.iter()
                    .filter_map(Value::as_str)
                    .map(str::trim)
                    .filter(|id| !id.is_empty())
                    .map(str::to_owned)
                    .collect(),
            ),
            Some(_) => {
                return Err(Error::refused("proposal.sceneBadBricks")
                    .param("index", index + 1)
                    .param("why", "motion_bricks is a list of ids"));
            }
        };
        // How the shot is staged (v0.174): each word the code's, or refused.
        let staging = scene_staging(item).map_err(|why| {
            Error::refused("proposal.sceneBadStaging")
                .param("index", index + 1)
                .param("why", why)
        })?;

        scenes.push(PackagedScene {
            position,
            section: text("section"),
            starts_at,
            ends_at,
            shot_type,
            layer,
            description: text("description").unwrap_or_default(),
            blocks,
            cover_bricks,
            motion_bricks,
            staging,
        });
    }
    Ok(scenes)
}

/// A scene's `subject`, `disc` and `ground`, as its own staging - or none
/// when it says none of them.
fn scene_staging(
    item: &Map<String, Value>,
) -> std::result::Result<Option<crate::scene::SceneStaging>, String> {
    fn word<T: serde::de::DeserializeOwned>(
        item: &Map<String, Value>,
        key: &str,
    ) -> std::result::Result<Option<T>, String> {
        match item.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(value) => serde_json::from_value(value.clone())
                .map(Some)
                .map_err(|_| format!("{key} is not one of its words: {value}")),
        }
    }
    let staging = crate::scene::SceneStaging {
        subject: word(item, "subject")?,
        disc: word(item, "disc")?,
        ground: word(item, "ground")?,
    };
    Ok((!staging.is_empty()).then_some(staging))
}

/// The contents of the last fenced json block in a body.
///
/// The last, not the first: an answer may show an example of the shape before
/// filling it in, and what it settled on is what comes last. The fence is
/// required — a bare object in prose is too easy to find by accident.
pub fn fenced_json(body: &str) -> Option<String> {
    let mut found: Option<String> = None;
    let mut current: Option<Vec<&str>> = None;

    for line in body.lines() {
        let trimmed = line.trim();
        match &mut current {
            None => {
                // ```json, ```JSON, or ``` json. Anything else — prose, or a
                // fence of another language — is skipped rather than ending
                // the search: the block worth reading usually comes after
                // several lines that are neither.
                if let Some(rest) = trimmed.strip_prefix("```")
                    && rest.trim().eq_ignore_ascii_case("json")
                {
                    current = Some(Vec::new());
                }
            }
            Some(collected) => {
                if trimmed.starts_with("```") {
                    found = Some(collected.join("\n"));
                    current = None;
                } else {
                    collected.push(line);
                }
            }
        }
    }

    found
}
