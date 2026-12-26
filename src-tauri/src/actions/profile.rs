//! Gestures on the profile: the craft's vocabulary, saved as one document.

use rusqlite::Connection;

use super::gesture_in;
use crate::error::{Error, Result};
use crate::profile::{self, Profile, config::ProfileConfig};
use crate::readiness::Need;

/// Bring a deleted shipped entry back where it ships (v0.181): the document
/// with the entry put back, written as one edit of the profile - the same
/// `profile.update` a person typing it in would make, which an undo takes back.
pub fn restore_shipped(
    conn: &Connection,
    id: &str,
    wanted: &profile::shipped::OfferRef,
) -> Result<Profile> {
    let config = profile::shipped::restored(conn, id, wanted)?;
    update_config(conn, id, &config)
}

/// Whether works of a kind are reminded of a need (v0.268, ADR 0162).
///
/// One edit of the profile, taken back like any other, made over the document
/// as it is stored now - a window with an older copy cannot put the rest of
/// it back. The warnings already in the bell go quiet with it: a line that
/// speaks of nothing but silenced needs is marked seen, since the button
/// pressed on it said there is nothing here to look at.
pub fn set_quiet(conn: &Connection, kind: &str, need: &Need, quiet: bool) -> Result<Profile> {
    let id = super::active_profile_id(conn)?;
    let mut config = profile::config_for(conn, &id)?;
    let entry = config
        .work_kinds
        .iter_mut()
        .find(|entry| entry.key == kind)
        .ok_or_else(|| Error::not_found("kind", kind))?;
    if entry.quiet.contains(need) == quiet {
        return profile::active(conn)?.ok_or_else(|| Error::refused("profile.noneActive"));
    }
    if quiet {
        entry.quiet.push(need.clone());
    } else {
        entry.quiet.retain(|held| held != need);
    }
    let silenced = entry.quiet.clone();
    let saved = update_config(conn, &id, &config)?;
    if quiet {
        crate::journal::settle_needs(conn, &id, kind, &silenced)?;
    }
    Ok(saved)
}

/// Replace a profile's configuration.
///
/// Existing works keep their status and kind even when the vocabulary that
/// named them is edited away — an old value stays visible rather than being
/// rewritten, because the alternative is silently changing what a work is.
///
/// Logged as `profile.update` with the whole document before and after: the
/// vocabulary is part of the workspace a replay rebuilds - statuses, axes and
/// kinds are read through it - and it used to be written past the log, so a
/// rebuilt workspace came back with the profile as it was first seeded.
pub fn update_config(conn: &Connection, id: &str, config: &ProfileConfig) -> Result<Profile> {
    gesture_in(conn, id, "profile.update", |act| {
        let before = profile::config_for(act, id)?;
        act.param("id", id);
        act.json("config", config)?;
        act.json("before", &before)?;
        act.stamped();
        profile::update_config_at(act, id, config, act.at())
    })
}

/// Stand the profile on another base (v1.40, ADR 0209): a shipped profile, or
/// a type of the person's, which it follows from then on.
///
/// Its owner's words come along, what they never touched becomes the new
/// base's. One gesture with the whole footing before and after - the document
/// and what the space was given of its base - so an undo leaves no trace of
/// it.
pub fn change_base(conn: &Connection, id: &str, to: profile::rebase::Onto<'_>) -> Result<Profile> {
    let Some(next) = profile::rebase::footing(conn, id, to)? else {
        return profile::active(conn)?.ok_or_else(|| Error::refused("profile.noneActive"));
    };
    let before = profile::Footing::of(conn, id)?;
    gesture_in(conn, id, "profile.rebase", |act| {
        stand(act, id, &before, &next)
    })
}

/// Bring the profile up to the type it follows as the type reads now (v1.40,
/// ADR 0212). None when nothing in the profile reads otherwise for it: the
/// type is noted as taken, and there is nothing to take back.
///
/// The footing before is written down as having turned this version of the
/// type down: a renewal its owner takes back is not made again at the next
/// start.
pub fn follow_type(
    conn: &Connection,
    id: &str,
    now: &profile::follow::Words,
) -> Result<Option<Profile>> {
    let mut before = profile::Footing::of(conn, id)?;
    let next = profile::follow::renewed(conn, id, now)?;
    let same = serde_json::to_value(&before.config)? == serde_json::to_value(&next.config)?;
    if same && before.name == next.name {
        super::atomically(conn, |conn| {
            profile::follow::write(conn, id, next.follows.as_ref())?;
            profile::shipped::Ledger::replace(
                conn,
                id,
                &profile::shipped::origin_of(&next.key),
                &next.given,
            )
        })?;
        return Ok(None);
    }
    if let Some(follows) = &mut before.follows {
        follows.kept = Some(now.digest.clone());
    }
    gesture_in(conn, id, "profile.renew", |act| {
        stand(act, id, &before, &next)
    })
    .map(Some)
}

/// The one gesture both of them are: the footing before, and the one after.
fn stand(
    act: &super::Act<'_>,
    id: &str,
    before: &profile::Footing,
    next: &profile::Footing,
) -> Result<Profile> {
    act.param("id", id);
    act.json("footing", next)?;
    act.json("before", before)?;
    act.stamped();
    next.write_at(act, id, act.at())
}

/// Whether the profile goes on following its type. Told to again, what the
/// type has gained meanwhile is no longer turned down.
pub fn pin_type(conn: &Connection, id: &str, pinned: bool) -> Result<()> {
    let mut followed =
        profile::follow::read(conn, id)?.ok_or_else(|| Error::refused("profile.followsNoType"))?;
    followed.pinned = pinned;
    if !pinned {
        followed.kept = None;
    }
    profile::follow::write(conn, id, Some(&followed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::config::ReleaseKind;
    use crate::{actions, fixtures, journal, release};

    /// A silenced need stops the whole chase at once: the release is no
    /// longer unready for want of it, the sweep writes no line and hands back
    /// no news, and the line already in the bell is seen. Asked for again, it
    /// is chased again.
    #[test]
    fn a_silenced_need_is_chased_nowhere_until_asked_for_again() {
        let (conn, profile_id) = fixtures::workspace();
        let mut config = profile::config_for(&conn, &profile_id).unwrap();
        let song = config
            .work_kinds
            .iter_mut()
            .find(|kind| kind.key == "song")
            .unwrap();
        let mut door = ReleaseKind::new("clip", "Clip", &[]);
        door.requires_cover = Some(true);
        song.release_kinds.push(door);
        update_config(&conn, &profile_id, &config).unwrap();
        let first = fixtures::song(&conn, &profile_id, "First");
        fixtures::release(&conn, &first.id, "clip", Some("2026-09-02"));
        actions::release::warn_unready(&conn, "2026-09-01").unwrap();
        assert!(journal::unread_count(&conn, &profile_id).unwrap() > 0);

        let needs: Vec<Need> = release::calendar(&conn, &profile_id).unwrap()[0]
            .readiness
            .missing()
            .cloned()
            .collect();
        assert!(needs.len() > 1, "a bare clip lacks several: {needs:?}");
        let (last, rest) = needs.split_last().unwrap();
        for need in rest {
            set_quiet(&conn, "song", need, true).unwrap();
        }
        assert!(
            journal::unread_count(&conn, &profile_id).unwrap() > 0,
            "a line that still names a chased need stays unread"
        );
        set_quiet(&conn, "song", last, true).unwrap();
        assert_eq!(journal::unread_count(&conn, &profile_id).unwrap(), 0);

        let second = fixtures::song(&conn, &profile_id, "Second");
        fixtures::release(&conn, &second.id, "clip", Some("2026-09-02"));
        let before = journal::list(&conn, &profile_id).unwrap().len();
        let swept = actions::release::warn_unready(&conn, "2026-09-01").unwrap();
        assert_eq!(swept.standing, 0);
        assert!(swept.tomorrow.is_empty());
        assert_eq!(journal::list(&conn, &profile_id).unwrap().len(), before);

        set_quiet(&conn, "song", last, false).unwrap();
        let swept = actions::release::warn_unready(&conn, "2026-09-01").unwrap();
        assert_eq!(swept.standing, 2);
        assert_eq!(swept.tomorrow.len(), 1, "the second was never warned about");
        assert_eq!(
            swept.tomorrow[0].readiness.missing().collect::<Vec<_>>(),
            [last]
        );
    }
}
