//! Files made beside kilna, proposed for the works they belong to.

use serde_json::{Value, json};

use crate::assistant::proposal::{self, Proposal};
use crate::error::{Error, Result};
use crate::mcp::call::{Call, arg, find_work, required};
use crate::mcp::deliver::deliver;
use crate::mcp::schema::Told;

/// What a client is told of `propose_media`.
pub(super) fn propose_media_told() -> Told {
    Told::new(
        "Propose files you made beside kilna - takes from a music generator, pictures \
         from an image one, a rendered video - each for a work and as what (v0.156). One \
         proposal into the chat named after you; applied by the person, each file is \
         checked, moved into its work's folder (made if it is not there yet) under a name \
         of the work's, and given its role: `final_audio` and `video` become the work's \
         finished file where the kind's rule takes such a file, `final_cover` its cover, \
         `candidate_cover` a picture beside the cover to choose from, `candidate_audio` a \
         take kept in its folder's `candidates`, `asset` a file that only lies in its \
         folder. A path must be a whole path to a file on this machine; a file of the \
         wrong kind for its role refuses the whole proposal. Nothing moves until the \
         person applies it.",
        json!({
            "items": {
                "type": "array",
                "description": "Each: {work (id or exact title), path (whole), role: candidate_audio | final_audio | candidate_cover | final_cover | video | asset, rename_to_work?: true, reason?: why it is that work's, confidence?: 0..1}",
                "items": { "type": "object" },
            },
        }),
        &["items"],
    )
}

/// `propose_media`: files made beside kilna, each for a work and as what.
pub(super) fn propose_media(call: &Call) -> Result<String> {
    let Call {
        conn,
        session,
        profile,
        args,
        ..
    } = *call;
    let raw = args
        .get("items")
        .and_then(Value::as_array)
        .ok_or_else(|| Error::refused("mcp.missingArg").param("key", "items"))?;
    let mut items = Vec::new();
    for one in raw {
        let one = one
            .as_object()
            .ok_or_else(|| Error::refused("mcp.missingArg").param("key", "items"))?;
        let work = find_work(conn, &profile.id, required(one, "work")?)?;
        let path = required(one, "path")?.trim().to_owned();
        let said = required(one, "role")?;
        let role: crate::actions::media::MediaRole =
            serde_json::from_value(Value::String(said.to_owned()))
                .map_err(|_| Error::refused("mcp.badMediaRole").param("role", said))?;
        let file = std::path::Path::new(&path);
        let name = file
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        if !file.is_absolute() || !file.is_file() {
            return Err(Error::refused("media.notAFile").param("path", path));
        }
        if !role.fits(file) {
            return Err(Error::refused("media.wrongKind")
                .param("name", name)
                .param("role", said));
        }
        items.push(proposal::MediaItem {
            work_id: work.id,
            work_title: work.title,
            path,
            role,
            rename: one
                .get("rename_to_work")
                .and_then(Value::as_bool)
                .unwrap_or(true),
            reason: arg(one, "reason").map(str::to_owned),
            confidence: one
                .get("confidence")
                .and_then(Value::as_f64)
                .map(|sure| sure.clamp(0.0, 1.0)),
        });
    }
    if items.is_empty() {
        return Err(Error::refused("proposal.nothingTaken"));
    }
    let mut body = String::new();
    for item in &items {
        body.push_str(&format!(
            "- {} -> {} ({})\n",
            item.path,
            item.work_title,
            serde_json::to_value(item.role)?
                .as_str()
                .unwrap_or_default()
        ));
    }
    let count = items.len();
    deliver(
        conn,
        &profile.id,
        session,
        None,
        Proposal::Media { items },
        body.trim_end(),
        None,
    )?;
    Ok(format!(
        "Proposed {count} files to take into their works. They wait in the chat named after you; nothing moves until the person applies it."
    ))
}
