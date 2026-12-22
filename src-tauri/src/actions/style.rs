//! Gestures on the style dictionary: bricks, their descriptions, and the
//! pictures they were described from.

use std::path::Path;

use rusqlite::Connection;

use super::gesture;
use crate::asset::{self, Asset};
use crate::error::{Error, Result};
use crate::style_brick::{self, NewStyleBrick, StyleBrick, StyleBrickPatch};

pub fn create(conn: &Connection, new: NewStyleBrick) -> Result<StyleBrick> {
    let new = checked(new)?;
    gesture(conn, "style.create", |act| {
        act.json("brick", &new)?;
        let minted = act.mint();
        style_brick::create_minted(act, act.profile_id(), new, minted)
    })
}

/// A brick under an id decided beforehand: a pack's, whose id is its
/// profile's, its pack's and its own key (v0.131). Logged as `style.create`
/// with that id, so a replay and an undo treat it as any brick made by hand.
pub fn create_given(conn: &Connection, id: &str, new: NewStyleBrick) -> Result<StyleBrick> {
    let new = checked(new)?;
    gesture(conn, "style.create", |act| {
        act.json("brick", &new)?;
        let minted = act.mint_as(id);
        style_brick::create_minted(act, act.profile_id(), new, minted)
    })
}

/// A new brick with its contract and its facets as a gesture writes them
/// (v0.175, v1.0).
fn checked(mut new: NewStyleBrick) -> Result<NewStyleBrick> {
    new.contract = new
        .contract
        .map(style_brick::Contract::checked)
        .transpose()?;
    new.facets = new
        .facets
        .map(|facets| crate::style_facet::checked(&facets))
        .transpose()?;
    Ok(new)
}

pub fn update(conn: &Connection, id: &str, mut patch: StyleBrickPatch) -> Result<StyleBrick> {
    // The contract a person typed, each tag checked before anything is
    // written or logged (v0.175).
    patch.contract = patch
        .contract
        .map(style_brick::Contract::checked)
        .transpose()?;
    patch.facets = patch
        .facets
        .map(|facets| crate::style_facet::checked(&facets))
        .transpose()?;
    gesture(conn, "style.update", |act| {
        let before = style_brick::get(act, id)?;
        let patch = match &before {
            Some(brick) => patch.completed(brick),
            None => patch,
        };
        act.param("id", id);
        act.json("patch", &patch)?;
        act.before(before.as_ref(), &patch)?;
        act.stamped();
        style_brick::update_at(act, id, patch, act.at())
    })
}

/// "Restore as it ships": the words of the set or the pack that gave the
/// brick back on it (v0.175: a pack's too), as one `style.update` carrying
/// every field they speak for - undo takes it back like any edit.
pub fn restore(
    conn: &Connection,
    id: &str,
    shipped: &crate::style_set::Shipped,
) -> Result<StyleBrick> {
    if style_brick::get(conn, id)?.is_none() {
        return Err(Error::not_found("style", id));
    }
    update(conn, id, shipped.restoring())
}

/// A brick's description, written as the edit a person would make: the same
/// `style.update` the dictionary records, so it is taken back by undo and
/// played back by a rebuild like any other. A kept description lets the brick
/// out of draft, unless it was dropped.
pub fn describe(conn: &Connection, id: &str, text: &str) -> Result<StyleBrick> {
    let before = style_brick::get(conn, id)?.ok_or_else(|| Error::not_found("style", id))?;
    update(
        conn,
        id,
        StyleBrickPatch {
            description: Some(Some(text.to_owned())),
            status: (before.status != style_brick::DROPPED).then(|| style_brick::READY.to_owned()),
            ..StyleBrickPatch::default()
        },
    )
}

/// A reference picture pasted straight onto a brick.
///
/// The bytes are not written into the log, for the reason a pasted frame's are
/// not: an operation carrying a picture would make the log the size of the
/// pictures. It is recorded as the arrival it is, and not replayed.
pub fn paste_reference(
    conn: &Connection,
    media: &Path,
    id: &str,
    bytes: &[u8],
    name: &str,
) -> Result<Asset> {
    gesture(conn, "style.attachReference", |act| {
        act.param("styleBrickId", id);
        act.param("source", format!("<pasted: {name}>"));
        let attached = asset::attach_bytes(
            act,
            act.profile_id(),
            media,
            bytes,
            name,
            asset::NewAsset {
                style_brick_id: Some(id.to_owned()),
                ..asset::NewAsset::default()
            },
        )?;
        act.param("assetId", attached.id.clone());
        Ok(attached)
    })
}
