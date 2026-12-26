//! What an action appends to its prompt, so that the answer holds a block
//! kilna can find and read.

use super::*;

/// What a scoring action appends to its prompt.
///
/// Spelled out rather than left to the model's judgement: the block has to be
/// findable, and "reply with JSON" produces a different shape every time. The
/// axes are named with their scales because a number without its ceiling is
/// meaningless — 7 out of 10 and 7 out of 100 are different opinions. And
/// they are named with everything else the profile says about them — the
/// label, the question the axis asks, the marks of its rubric, its weight —
/// because that is the judgement the author wrote down, and a model handed
/// only `"hook": <0-10>` judges by its own. The tiers follow, so the answer
/// knows what its total means.
pub fn scoring_instruction(config: &ProfileConfig, kind: &str) -> String {
    let vocabulary = config.vocabulary(kind);

    let mut guide = String::new();
    for axis in &vocabulary.axes {
        guide.push_str(&format!(
            "- `{}` — {} (0 to {}, weight {})",
            axis.key, axis.label, axis.scale, axis.weight
        ));
        if let Some(description) = axis
            .description
            .as_ref()
            .map(Label::as_str)
            .filter(|d| !d.trim().is_empty())
        {
            guide.push_str(&format!(": {}", description.trim()));
        }
        guide.push('\n');
        if !axis.options.is_empty() {
            let options = axis
                .options
                .iter()
                .map(|option| format!("{} = {}", option.value, option.label))
                .collect::<Vec<_>>()
                .join("; ");
            guide.push_str(&format!("  answers: {options}\n"));
        }
        for mark in &axis.rubric {
            guide.push_str(&format!("  {} — {}\n", mark.at, mark.label));
        }
    }

    let tiers = if vocabulary.tiers.is_empty() {
        String::new()
    } else {
        let mut sorted: Vec<_> = vocabulary.tiers.iter().collect();
        sorted.sort_by(|a, b| {
            b.min
                .partial_cmp(&a.min)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        format!(
            "\nThe total is the weighted mean of the axes on a 0–100 scale; the tiers are: {}.\n",
            sorted
                .iter()
                .map(|tier| format!("{} from {}", tier.label, tier.min))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };

    let shape = vocabulary
        .axes
        .iter()
        .map(|axis| format!("  \"{}\": <0-{}>", axis.key, axis.scale))
        .collect::<Vec<_>>()
        .join(",\n");

    // What it feels like (FR-02), asked beside the marks and never in
    // their place: the words of the profile's three lines, any of which may
    // be left out. Kept only where the author has said nothing themselves.
    let axes = config.vibe();
    let words = |keys: Vec<&str>| keys.join(" | ");
    let vibe_shape = format!(
        ",\n  \"vibe\": {{ \"mood\": \"{}\", \"character\": \"{}\", \"complexity\": \"{}\" }}",
        words(axes.moods.iter().map(|m| m.key.as_str()).collect()),
        words(axes.characters.iter().map(|c| c.key.as_str()).collect()),
        words(axes.complexities.iter().map(|c| c.key.as_str()).collect()),
    );

    format!(
        "\n\nJudge it along these axes, exactly as the profile defines them:\n\n{guide}{tiers}\n\
         End your reply with a fenced json block, exactly this shape and \
         nothing else inside it:\n\n```json\n{{\n  \"axes\": {{\n{shape}\n  }},\n  \
         \"note\": \"one sentence on why\"{vibe_shape}\n}}\n```\n\nSay whatever you like \
         above the block. Use every axis listed and no others. The `vibe` is what \
         the work feels like: one word from each list, or leave out a line you \
         cannot tell."
    )
}

/// What an action that refines a conception appends to its prompt: the idea
/// as one paragraph for its field, when the kind has one, and the brief set
/// straight under the headings it was written in (ADR 0065).
pub fn conception_instruction(idea: Option<&str>, brief: &str) -> String {
    let idea_line = match idea {
        Some(label) => format!("  \"idea\": \"the {label}, two to four sentences\",\n"),
        None => String::new(),
    };
    format!(
        "\n\nEnd your reply with a fenced json block, exactly this shape and nothing else \
         inside it:\n\n```json\n{{\n{idea_line}  \"brief\": \"the {brief}, set straight, in \
         markdown, under the headings it was written in\"\n}}\n```\n\nSay whatever you like \
         above the block."
    )
}

/// What an action that produces a version appends to its prompt.
///
/// The whole answer is what gets kept, verbatim, so the model is told not to
/// wrap it: a preamble or a closing question would become part of the text.
pub fn version_instruction(role_label: &str) -> String {
    format!(
        "\n\nYour whole reply is kept as the {role_label}, word for word: write only it — no \
         preamble, no closing question, no fences around the whole."
    )
}

/// What an action that reads a comment off a screenshot appends to its prompt.
///
/// `today` is given because a screenshot says "3 weeks ago", and turning that
/// into a day needs to know which day it is now.
pub fn comment_instruction(today: &str) -> String {
    format!(
        "\n\nToday is {today}. End your reply with a fenced json block, exactly this shape and \
         nothing else inside it:\n\n```json\n{{\n  \"author\": \"<the name shown, or null>\",\n  \
         \"text\": \"<the comment, word for word, in its own language>\",\n  \
         \"day\": \"<YYYY-MM-DD it was written, or null>\",\n  \
         \"about\": \"<the title of what it was written under, if the picture shows it, or null>\"\n}}\n```\n\n\
         Copy the text exactly: do not translate it, correct it or shorten it. A relative time \
         (\"3 weeks ago\") becomes the day it means; leave `day` null when the picture shows none. \
         If the picture holds several comments, take the one that is not a reply."
    )
}

/// What a reply action appends to its prompt since v0.162 (FR-22 22.3): three
/// replies in the commenter's language, each translated into `language`, the
/// comment translated and its cultural context said - all in one block the
/// window lays out to choose from.
pub fn replies_instruction(language: &str) -> String {
    format!(
        "\n\nWrite three replies that answer the comment in different ways - each in the \
         language the comment is written in, as the channel speaks: live speech, no long \
         dashes, never repeating the commenter's words back at them. Then translate the \
         comment and each reply into {language}, and say in {language} what in the comment a \
         literal reading misses - sarcasm, slang, a reference - or leave it empty. Answer with \
         one ```json block and nothing else:\n\n```json\n{{\"language\": \"<the comment's \
         language>\", \"translation\": \"<the comment in {language}>\", \"context\": \"<what \
         is cultural, or empty>\", \"variants\": [{{\"reply\": \"<a reply>\", \"translation\": \
         \"<it in {language}>\"}}, {{...}}, {{...}}]}}\n```"
    )
}

/// What an action that writes a release's metadata appends to its prompt.
///
/// Every field the release kind names is listed with its word, its hint and
/// its limit, in the order the profile gives them, because a key the kind
/// does not have is dropped on the way in and a model handed only `{}`
/// invents its own. The shape is the one `propose_release` takes from an
/// agent, so both arrive as the same proposal. The `playlists` are the
/// space's own, which a field of them chooses among.
pub fn release_instruction(
    fields: &[crate::profile::config::ReleaseField],
    playlists: &[crate::playlist::Playlist],
) -> String {
    let mut listed = String::new();
    for field in fields {
        // None to choose among, and nothing to ask.
        if field.is_playlists() && playlists.is_empty() {
            continue;
        }
        listed.push_str(&format!("- `{}`: {}", field.key, field.label));
        match field.field_type {
            crate::profile::config::ReleaseFieldType::Line => listed.push_str(" (one line)"),
            crate::profile::config::ReleaseFieldType::Text => listed.push_str(" (paragraphs)"),
            crate::profile::config::ReleaseFieldType::Tags => {
                listed.push_str(" (words separated by commas)");
            }
            crate::profile::config::ReleaseFieldType::Playlists => {
                listed.push_str(
                    " (names of the playlists below that it belongs in, separated by commas)",
                );
            }
        }
        if let Some(hint) = &field.hint {
            listed.push_str(&format!(" — {hint}"));
        }
        if let Some(limit) = field.limit {
            listed.push_str(&format!(" At most {limit} characters."));
        }
        listed.push('\n');
        if field.is_playlists() {
            for one in playlists {
                listed.push_str(&format!("  - {}\n", one.line()));
            }
        }
    }
    format!(
        "\n\nEnd your reply with a fenced json block, exactly this shape - one key per field \
         below, each holding the text it goes out under:\n\n```json\n{{\n  \"fields\": {{ \
         \"<key>\": \"<text>\" }}\n}}\n```\n\nThe fields:\n{}\nWrite every field. Write in the \
         language the work itself is in, not the language of these instructions.",
        listed.trim_end()
    )
}

/// What an action that produces scenes appends to its prompt.
///
/// The kind's words are spelled out with their labels and hints, the way a
/// score's axes are, because a block under a key the kind does not name is
/// refused whole and a model handed only `"blocks": {}` invents its own. The
/// shape differs by what the action does to the board: a replaced board is
/// numbered from 1 in order, an added scene may leave its number out, and a
/// revision names the numbers it changes. `only` narrows a revision to one
/// scene — the one the action was started on — and `only_block` narrows it
/// further to one prompt block of that scene.
pub fn scenes_instruction(
    kind: &WorkKind,
    change: BoardChange,
    only: Option<i64>,
    only_block: Option<&str>,
) -> String {
    let shots = if kind.shot_types.is_empty() {
        String::new()
    } else {
        format!(
            "\nKinds of shot, by key: {}.\n",
            kind.shot_types
                .iter()
                .map(|shot| format!("`{}` = {}", shot.key, shot.label))
                .collect::<Vec<_>>()
                .join("; ")
        )
    };
    let layers = if kind.layers.is_empty() {
        String::new()
    } else {
        format!(
            "
Layers, by key - which strand of the piece a scene belongs to: {}.
",
            kind.layers
                .iter()
                .map(|layer| format!("`{}` = {}", layer.key, layer.label))
                .collect::<Vec<_>>()
                .join("; ")
        )
    };
    let blocks = if kind.scene_blocks.is_empty() {
        String::new()
    } else {
        let mut listed =
            String::from("\nPrompt blocks, by key — each is the text a generator is given:\n");
        for block in &kind.scene_blocks {
            listed.push_str(&format!("- `{}` — {}", block.key, block.label));
            if let Some(hint) = block
                .hint
                .as_ref()
                .map(Label::as_str)
                .filter(|hint| !hint.trim().is_empty())
            {
                listed.push_str(&format!(": {}", hint.trim()));
            }
            listed.push('\n');
        }
        listed
    };

    let seconds = kind.scene_seconds.map_or_else(String::new, |length| {
        format!(
            "\nA scene lasts from {} to {} seconds: where you give `starts_at` and `ends_at`, keep to it, and split what needs longer.\n",
            length.min, length.max
        )
    });

    let numbering = match (change, only) {
        (BoardChange::Replace, _) => {
            "The scenes are the whole board, numbered from 1 in order; give every field you can."
        }
        (BoardChange::Add, _) => {
            "The scenes go after the last one on the board; leave `position` out."
        }
        (BoardChange::Revise, None) => {
            "Give only the scenes you change, each with its `position` as numbered on the board, and only the fields you change: a field left out is kept, `blocks` are set together."
        }
        (BoardChange::Revise, Some(_)) => {
            "Give this one scene only, with its `position` exactly as numbered on the board, and only the fields you change: a field left out is kept, `blocks` are set together."
        }
    };
    let only = match (only, only_block) {
        // Aimed at one block: the scene is given whole so its other prompts
        // are there to write against, but only this one comes back. The
        // others are not the answer's to touch — and an answer that brought
        // them would be laid over the scene, not put in its place.
        (Some(position), Some(block)) => format!(
            " The scene is number {position}. Give the `{block}` block only: leave every other block out, and change nothing else about the scene."
        ),
        (Some(position), None) => format!(" The scene is number {position}."),
        (None, _) => String::new(),
    };

    let shot_line = if kind.shot_types.is_empty() {
        String::new()
    } else {
        "      \"shot_type\": \"<a key from the kinds of shot>\",\n".to_owned()
    };
    let layer_line = if kind.layers.is_empty() {
        String::new()
    } else {
        "      \"layer\": \"<a key from the layers>\",
"
        .to_owned()
    };
    let block_lines = kind
        .scene_blocks
        .iter()
        .map(|block| format!("        \"{}\": \"<text>\"", block.key))
        .collect::<Vec<_>>()
        .join(",\n");
    let blocks_line = if kind.scene_blocks.is_empty() {
        String::new()
    } else {
        format!("      \"blocks\": {{\n{block_lines}\n      }}\n")
    };

    format!(
        "\n\nEnd your reply with a fenced json block, exactly this shape and nothing else \
         inside it:\n\n```json\n{{\n  \"scenes\": [\n    {{\n      \"position\": <number from 1>,\n      \
         \"section\": \"<the part of the text it plays against>\",\n      \"starts_at\": <seconds>,\n      \
         \"ends_at\": <seconds>,\n{shot_line}{layer_line}      \"description\": \"<what happens in the scene>\",\n{blocks_line}    }}\n  ]\n}}\n```\n\n\
         {numbering}{only} Leave out a field you have nothing for rather than inventing it.\n{shots}{layers}{seconds}{blocks}\
         Say whatever you like above the block. Use only the keys listed."
    )
}
