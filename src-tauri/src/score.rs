use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::{Error, Result};
use crate::minted::Minted;
use crate::profile;

/// A score is a snapshot pinned to a version, never an overwrite of the work.
/// That is what makes the effect of a revision visible — the reason scoring
/// exists at all. See ADR 0002.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct Score {
    pub id: String,
    pub work_id: String,
    pub version_id: Option<String>,
    /// Axis keys are profile strings, not foreign keys, so reconfiguring a
    /// profile never invalidates a past snapshot.
    pub axes: Map<String, Value>,
    pub total: f64,
    pub tier: Option<String>,
    pub note: Option<String>,
    /// Who judged. `None` is the author; a name is a second opinion brought
    /// in beside their own and kept apart from it.
    pub rater: Option<String>,
    pub scored_at: String,
    /// Revision of the scored version, when it still exists.
    pub revision: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(optional_fields)]
pub struct NewScore {
    pub axes: Map<String, Value>,
    /// Defaults to the work's current version.
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    /// Who judged; absent is the author.
    #[serde(default)]
    pub rater: Option<String>,
}

/// Reads one of the JSON string arrays a work carries — `tags`, `marks`.
///
/// Unreadable text becomes an empty list rather than an error. The catalogue is
/// the one screen that has to draw *every* work, and a single malformed array
/// must not be what stops a person seeing the other two hundred. The card,
/// which reads the same columns through `Work`, still reports the failure.
fn parse_string_list(raw: &str) -> Vec<String> {
    serde_json::from_str(raw).unwrap_or_default()
}

/// The verdict of the work a publication was made from (v1.37): the tier its
/// releases are planned by, for the row of a clip nobody judged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
pub struct OriginTier {
    pub title: String,
    /// Its kind, whose tiers the key is one of.
    pub kind: String,
    pub tier: String,
}

/// A work with its most recent score, for the catalogue.
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct ScoredWork {
    pub work_id: String,
    pub title: String,
    pub kind: String,
    pub status: String,
    pub total: Option<f64>,
    /// The verdict: the tier a person is holding the work at when one is
    /// pinned, otherwise the tier of the speaking score.
    pub tier: Option<String>,
    /// True when `tier` is the person's, not the score's.
    pub tier_pinned: bool,
    pub scored_at: Option<String>,
    /// True when the text has moved on since it was last scored - a version
    /// written, or a draft rewritten, after it - so the score describes an
    /// older draft. A status, a tag or a name changing is not the text moving
    /// (v0.198): keeping a score restates the work, and the score read "out of
    /// date" the moment it was kept.
    pub stale: bool,
    /// How many releases of this work have gone out.
    pub released: i64,
    /// How many hold a slot in the calendar.
    pub scheduled: i64,
    /// When the work was last touched at all — a new version, a rename, a
    /// status change. What tells a draft still being worked on from one that
    /// stopped.
    pub updated_at: String,
    /// When the work was first written down. Read beside `updated_at` it says
    /// how long something has been in hand, which is the question a catalogue
    /// sorted by age is really asking.
    pub created_at: String,
    /// The collection this belongs to, for grouping. `None` is not an error
    /// state — most works belong to nothing until an album gathers them.
    pub collection_id: Option<String>,
    /// The author's own words for what this is — see 0010.
    pub tags: Vec<String>,
    /// Keys into the profile's `marks`, drawn only while the profile still
    /// defines them.
    pub marks: Vec<String>,
    /// How many versions the work holds — its bodies, across every role that
    /// stands as the work itself. Roles that comment on another (a review, a
    /// critique) are left out: they are written about the work rather than as
    /// a draft of it, and counting them told a song with four texts that it
    /// had eleven versions. The count a person reads as "how many times this
    /// was written".
    pub version_count: i64,
    /// Set when the person marked this one to come back to — the star on the
    /// row, and what the catalogue's star filter reads.
    pub bookmarked_at: Option<String>,
    /// How finished the work is, as the author judges it: one of the five
    /// stops.
    pub stage: i64,
    /// What the work feels like, as it shows it (FR-02): its own vibe, or
    /// the one of what it was made from. Absent when nobody has said.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub vibe: Option<crate::work::ShownVibe>,
    /// For a work that never goes out itself - a song - everything made from
    /// it, down the links: the works whose releases are its own facts, so the
    /// row's next release is its audio's or its clip's (v0.86, ADR 0047).
    /// Empty for a work that goes out through doors of its own.
    pub publications: Vec<String>,
    /// How many times its release was watched, as YouTube Studio's export
    /// said when it was last read (v0.160).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub views: Option<f64>,
    /// When its cover last changed (v0.235): the moment the picture was made
    /// the cover, or came in as one. Absent for a work with no cover.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub cover_at: Option<String>,
    /// What the work it was made from stands at, for a publication with no
    /// tier of its own (v1.37) - the tier the calendar plans its releases by.
    /// Beside `tier`, never in it: a filter, a group and a finding read the
    /// verdict on the work itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub origin: Option<OriginTier>,
}

/// The score that speaks for a work, as a subquery returning one `work_score.id`.
///
/// **Finalised is the work.** Once a version is named as the current one, that
/// version *is* the work, and its score is the work's score — not the newest
/// snapshot on the record. Going back to judge an old draft otherwise announces
/// that the work got worse. With no current version, or none that was ever
/// judged, the strongest score stands: the best it has been shown to be, rather
/// than whatever happened last.
///
/// Written once and shared because three places used to answer this question
/// differently — the catalogue by this rule, the calendar and the displacement
/// contest by "latest". One work read 68.1 on one screen and 77.8 on the next,
/// and the rule that decides which release keeps a date used a third number
/// nothing displayed. `{work}` is the column holding the work id.
///
/// Among the scores of that version the author's own stands first, however
/// much later anyone else's came (FR-01): a score with no `rater` is the
/// person's verdict, and one with a rater - an assistant, a plugin, a text
/// scored by itself - is an opinion beside it. Until v0.123 the newest won,
/// whoever it was by, and a score kept from a chat stood over the author's.
pub const SPEAKING_SCORE: &str = "SELECT id FROM work_score WHERE work_id = {work} \
     AND version_id IS NOT NULL \
     AND version_id = (SELECT current_version_id FROM work WHERE id = {work}) \
     ORDER BY (rater IS NULL) DESC, scored_at DESC, rowid DESC LIMIT 1";

/// The fallback half of [`SPEAKING_SCORE`]: strongest, then most recent.
pub const STRONGEST_SCORE: &str = "SELECT id FROM work_score WHERE work_id = {work} \
     ORDER BY total DESC, scored_at DESC, rowid DESC LIMIT 1";

/// Both halves as one `coalesce`, ready to join against.
pub fn speaking_score_for(work_column: &str) -> String {
    format!(
        "coalesce(({}), ({}))",
        SPEAKING_SCORE.replace("{work}", work_column),
        STRONGEST_SCORE.replace("{work}", work_column),
    )
}

/// The tier every work of a profile stands at, by work: the one a person
/// holds it at, or its speaking score's. Works at no tier are left out.
pub fn tiers(
    conn: &Connection,
    profile_id: &str,
) -> Result<std::collections::HashMap<String, String>> {
    let mut statement = conn.prepare(&format!(
        "SELECT w.id, coalesce(w.tier_pinned, s.tier) FROM work w
           LEFT JOIN work_score s ON s.id = {speaking}
          WHERE w.profile_id = ?1 AND coalesce(w.tier_pinned, s.tier) IS NOT NULL",
        speaking = speaking_score_for("w.id"),
    ))?;
    let rows = statement.query_map(params![profile_id], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The work whose tier a publication goes by, up the chain it was made from:
/// the furthest that stands at one - the song, past the clip a short was cut
/// from. None for a work made from nothing, or from nothing judged.
pub fn origin_of<'a>(
    chain: &'a [String],
    tiers: &std::collections::HashMap<String, String>,
) -> Option<&'a str> {
    chain
        .iter()
        .rev()
        .find(|id| tiers.contains_key(*id))
        .map(String::as_str)
}

/// Record a score for a work.
///
/// The total and tier are computed from the active profile rather than accepted
/// from the caller: two clients must not be able to disagree about what a set
/// of axis values is worth.
pub fn create(conn: &Connection, work_id: &str, new: NewScore) -> Result<Score> {
    create_minted(conn, work_id, new, Minted::fresh())
}

/// Record a score with the id and timestamp already decided.
///
/// The seam a replay comes back through: live, `create` mints them; replaying,
/// the log supplies what the first run generated, so the score lands under the
/// id everything else already names. See ADR 0014.
pub fn create_minted(
    conn: &Connection,
    work_id: &str,
    new: NewScore,
    minted: Minted,
) -> Result<Score> {
    let (profile_id, current_version, kind): (String, Option<String>, String) = conn
        .query_row(
            "SELECT profile_id, current_version_id, kind FROM work WHERE id = ?1",
            params![work_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?
        .ok_or_else(|| Error::not_found("work", work_id))?;

    // Weighed by the work's own kind: a song and a video are judged on
    // different axes, and a total is only a number against its own scale.
    let config = profile::config_for(conn, &profile_id)?;
    let total = config.total(&kind, &new.axes);
    let tier = config.tier_for(&kind, total).map(|tier| tier.key.clone());

    // Left unnamed, a score reads the work's current text - when that is a
    // draft of it. A work with no draft at all is scored as a whole, against
    // no text: its style prompt or its brief is no text of the work, and a
    // score pinned to one read a prompt as the song (wish 3649).
    let version_id = match new.version_id {
        Some(named) => Some(named),
        None => match current_version {
            Some(current) => {
                let role: Option<String> = conn
                    .query_row(
                        "SELECT role FROM work_version WHERE id = ?1",
                        params![current],
                        |row| row.get(0),
                    )
                    .optional()?;
                match role {
                    Some(role) if crate::work::version::is_draft(conn, work_id, &role)? => {
                        Some(current)
                    }
                    _ => None,
                }
            }
            None => None,
        },
    };
    if let Some(version_id) = &version_id {
        let belongs: bool = conn
            .query_row(
                "SELECT 1 FROM work_version WHERE id = ?1 AND work_id = ?2",
                params![version_id, work_id],
                |_| Ok(true),
            )
            .optional()?
            .unwrap_or(false);
        if !belongs {
            return Err(Error::refused("score.versionNotOfWork")
                .param("version", version_id.clone())
                .param("work", work_id));
        }
    }

    let id = minted.id().to_owned();
    let scored_at = minted.at().to_owned();

    // The text as it stands this moment: a version is edited in place, and
    // what a later edit is measured against is what this score read (v0.170).
    let judged_text: Option<String> = match &version_id {
        Some(version_id) => conn
            .query_row(
                "SELECT body FROM work_version WHERE id = ?1",
                params![version_id],
                |row| row.get(0),
            )
            .optional()?,
        None => None,
    };

    conn.execute(
        "INSERT INTO work_score
            (id, work_id, version_id, axes, total, tier, note, rater, scored_at, judged_text)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            id,
            work_id,
            version_id,
            Value::Object(new.axes).to_string(),
            total,
            tier,
            new.note,
            new.rater.filter(|rater| !rater.trim().is_empty()),
            scored_at,
            judged_text,
        ],
    )?;

    get(conn, &id)?.ok_or_else(|| Error::Internal("the score vanished after insert".into()))
}

const SELECT_SCORE: &str = "SELECT s.id, s.work_id, s.version_id, s.axes, s.total, s.tier, \
     s.note, s.scored_at, v.revision, s.rater \
     FROM work_score s LEFT JOIN work_version v ON v.id = s.version_id";

pub fn get(conn: &Connection, id: &str) -> Result<Option<Score>> {
    let raw = conn
        .query_row(
            &format!("{SELECT_SCORE} WHERE s.id = ?1"),
            params![id],
            read_row,
        )
        .optional()?;

    raw.map(RawScore::into_score).transpose()
}

/// Every score of a work, newest first.
pub fn history(conn: &Connection, work_id: &str) -> Result<Vec<Score>> {
    let mut statement = conn.prepare(&format!(
        "{SELECT_SCORE} WHERE s.work_id = ?1 ORDER BY s.scored_at DESC, s.rowid DESC"
    ))?;
    let raw = statement
        .query_map(params![work_id], read_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    raw.into_iter().map(RawScore::into_score).collect()
}

/// The most recent score of a work.
pub fn latest(conn: &Connection, work_id: &str) -> Result<Option<Score>> {
    let raw = conn
        .query_row(
            &format!("{SELECT_SCORE} WHERE s.work_id = ?1 ORDER BY s.scored_at DESC, s.rowid DESC LIMIT 1"),
            params![work_id],
            read_row,
        )
        .optional()?;

    raw.map(RawScore::into_score).transpose()
}

/// Delete a score snapshot. History is otherwise append-only.
pub fn delete(conn: &Connection, id: &str) -> Result<()> {
    if conn.execute("DELETE FROM work_score WHERE id = ?1", params![id])? == 0 {
        return Err(Error::not_found("score", id));
    }
    Ok(())
}

/// The catalogue: every work with the score that speaks for it, best first.
///
/// Unscored works sort last — they are not bad, they are unjudged.
///
/// **Which score speaks for a work.** Once a version is named as the current
/// one, that version *is* the work, and the catalogue reads the score of that
/// version — not the newest score on the record. The difference shows the
/// moment a person judges an old draft to see how far it has come: the newest
/// snapshot then describes the version they went back to, and reading it would
/// have the catalogue announce that the work got worse. A work with no current
/// version, or one whose current version was never judged, falls back to its
/// strongest score: the best it has been shown to be.
pub fn catalogue(conn: &Connection, profile_id: &str) -> Result<Vec<ScoredWork>> {
    // Roles that are not a time the work itself was written: a critique is
    // written ABOUT the lyrics, and a style prompt is written about the song
    // rather than being a draft of it. Counting them made a song with four
    // texts read "11 versions", which is the number of things written near
    // the work rather than the number of times the work was written.
    //
    // The profile answers, through `counts_as_version` — see the field for
    // why the craft has to be the one to say. A role the profile no longer
    // names counts as a body: the safe direction, since the alternative is to
    // hide drafts that are really there.
    let config = profile::config_for(conn, profile_id)?;
    let commenting: Vec<String> = config
        .all_version_roles()
        .into_iter()
        .filter(|role| !role.counts_as_a_version())
        .map(|role| role.key)
        .collect();

    let excluded = if commenting.is_empty() {
        String::new()
    } else {
        // Quoted here rather than bound, because the list is as long as the
        // profile says and a prepared statement wants a fixed shape. The keys
        // are the profile's own identifiers, and a quote inside one is
        // doubled the way SQL expects.
        let names = commenting
            .iter()
            .map(|key| format!("'{}'", key.replace('\'', "''")))
            .collect::<Vec<_>>()
            .join(", ");
        format!(" AND v.role NOT IN ({names})")
    };

    let mut statement = conn.prepare(&format!(
        "SELECT w.id, w.title, w.kind, w.status, s.total,
                coalesce(w.tier_pinned, s.tier) AS tier, s.scored_at,
                s.scored_at IS NOT NULL AND EXISTS (
                    SELECT 1 FROM work_version v
                     WHERE v.work_id = w.id{excluded}
                       AND coalesce(v.edited_at, v.created_at) > s.scored_at
                ) AS stale,
                (SELECT count(*) FROM release r
                  WHERE r.work_id = w.id AND r.status = 'released') AS released,
                (SELECT count(*) FROM release r
                  WHERE r.work_id = w.id AND r.status = 'planned'
                    AND r.scheduled_at IS NOT NULL) AS scheduled,
                w.updated_at, w.created_at, w.collection_id, w.tags, w.marks,
                (SELECT count(*) FROM work_version v
                  WHERE v.work_id = w.id{excluded}) AS version_count,
                w.tier_pinned IS NOT NULL AS tier_pinned,
                w.bookmarked_at, w.stage
         FROM work w
         LEFT JOIN work_score s ON s.id = {speaking}
         WHERE w.profile_id = ?1
         ORDER BY s.total IS NULL, s.total DESC, w.title",
        speaking = speaking_score_for("w.id"),
        excluded = excluded,
    ))?;

    let rows = statement.query_map(params![profile_id], |row| {
        Ok(ScoredWork {
            work_id: row.get(0)?,
            title: row.get(1)?,
            kind: row.get(2)?,
            status: row.get(3)?,
            total: row.get(4)?,
            tier: row.get(5)?,
            scored_at: row.get(6)?,
            stale: row.get::<_, i64>(7)? == 1,
            released: row.get(8)?,
            scheduled: row.get(9)?,
            updated_at: row.get(10)?,
            created_at: row.get(11)?,
            collection_id: row.get(12)?,
            tags: parse_string_list(&row.get::<_, String>(13)?),
            marks: parse_string_list(&row.get::<_, String>(14)?),
            version_count: row.get(15)?,
            tier_pinned: row.get::<_, i64>(16)? == 1,
            bookmarked_at: row.get(17)?,
            stage: crate::profile::config::normalize_stage(row.get(18)?),
            vibe: None,
            publications: Vec::new(),
            views: None,
            cover_at: None,
            origin: None,
        })
    })?;

    let mut rows = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    // What each feels like: its own vibe, or the one of what it was made
    // from (FR-02).
    let mut vibes = crate::work::shown_vibes(conn, profile_id)?;
    for row in &mut rows {
        row.vibe = vibes.remove(&row.work_id);
    }
    let mut covers = crate::asset::covers_changed(conn, profile_id)?;
    for row in &mut rows {
        row.cover_at = covers.remove(&row.work_id);
    }
    // What a publication nobody judged goes by: its song's tier, as the
    // calendar reads it (`release::calendar`).
    let tiers = tiers(conn, profile_id)?;
    let up = crate::link::ancestors_by_work(conn, profile_id)?;
    let named: std::collections::HashMap<String, (String, String)> = rows
        .iter()
        .map(|row| (row.work_id.clone(), (row.title.clone(), row.kind.clone())))
        .collect();
    for row in rows.iter_mut().filter(|row| row.tier.is_none()) {
        row.origin = up
            .get(&row.work_id)
            .and_then(|chain| origin_of(chain, &tiers))
            .and_then(|id| Some((named.get(id)?, tiers.get(id)?)))
            .map(|((title, kind), tier)| OriginTier {
                title: title.clone(),
                kind: kind.clone(),
                tier: tier.clone(),
            });
    }
    // What each release was watched, as the last export read said (v0.160).
    {
        let mut statement = conn.prepare(
            "SELECT r.work_id, json_extract(r.meta, '$.analytics.views')
               FROM release r JOIN work w ON w.id = r.work_id
              WHERE w.profile_id = ?1
                AND json_extract(r.meta, '$.analytics.views') IS NOT NULL",
        )?;
        let watched: std::collections::HashMap<String, f64> = statement
            .query_map(params![profile_id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, f64>(1)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        for row in &mut rows {
            row.views = watched.get(&row.work_id).copied();
        }
    }
    // A work with no door speaks through what was made from it: its counts
    // are theirs, as its status is (`work::status::speaking_for`).
    for row in &mut rows {
        if config.vocabulary(&row.kind).has_doors() {
            continue;
        }
        row.publications = crate::link::descendants(conn, &row.work_id)?
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        if row.publications.is_empty() {
            continue;
        }
        let mut speaking = row.publications.clone();
        speaking.push(row.work_id.clone());
        let (released, scheduled): (i64, i64) = conn.query_row(
            "SELECT coalesce(sum(status = 'released'), 0),
                    coalesce(sum(status = 'planned' AND scheduled_at IS NOT NULL), 0)
               FROM release WHERE work_id IN (SELECT value FROM json_each(?1))",
            params![serde_json::to_string(&speaking)?],
            |found| Ok((found.get(0)?, found.get(1)?)),
        )?;
        row.released = released;
        row.scheduled = scheduled;
    }
    Ok(rows)
}

struct RawScore {
    id: String,
    work_id: String,
    version_id: Option<String>,
    axes: String,
    total: f64,
    tier: Option<String>,
    note: Option<String>,
    scored_at: String,
    revision: Option<i64>,
    rater: Option<String>,
}

fn read_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<RawScore> {
    Ok(RawScore {
        id: row.get(0)?,
        work_id: row.get(1)?,
        version_id: row.get(2)?,
        axes: row.get(3)?,
        total: row.get(4)?,
        tier: row.get(5)?,
        note: row.get(6)?,
        scored_at: row.get(7)?,
        revision: row.get(8)?,
        rater: row.get(9)?,
    })
}

impl RawScore {
    fn into_score(self) -> Result<Score> {
        Ok(Score {
            axes: serde_json::from_str(&self.axes)?,
            id: self.id,
            work_id: self.work_id,
            version_id: self.version_id,
            total: self.total,
            tier: self.tier,
            note: self.note,
            rater: self.rater,
            scored_at: self.scored_at,
            revision: self.revision,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::fixtures;
    use crate::work::version::{self, NewVersion};
    use crate::work::{self, NewWork};
    use serde_json::json;

    fn a_work(conn: &Connection, profile_id: &str, title: &str) -> String {
        fixtures::song(conn, profile_id, title).id
    }

    fn axes(values: serde_json::Value) -> Map<String, Value> {
        values.as_object().cloned().unwrap()
    }

    /// Score one named version, with every axis at the same mark so the total
    /// is that mark on a 0–100 scale whatever the profile weights.
    fn score_version(conn: &Connection, work_id: &str, version_id: &str, mark: f64) {
        create(
            conn,
            work_id,
            NewScore {
                axes: axes(json!({ "hook": mark, "text": mark, "voice": mark, "reach": mark })),
                version_id: Some(version_id.to_owned()),
                note: None,
                rater: None,
            },
        )
        .unwrap();
    }

    fn catalogue_row(conn: &Connection, profile_id: &str, work_id: &str) -> ScoredWork {
        catalogue(conn, profile_id)
            .unwrap()
            .into_iter()
            .find(|row| row.work_id == work_id)
            .expect("the work is missing from the catalogue")
    }

    #[test]
    fn the_total_and_tier_are_computed_from_the_profile() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id, "Subject");

        // Every axis at full marks must reach the top tier.
        let score = create(
            &conn,
            &work_id,
            NewScore {
                axes: axes(json!({
                    "hook": 10, "lyrics": 10, "emotion": 10,
                    "production": 10, "originality": 10, "visual": 10
                })),
                version_id: None,
                note: None,
                rater: None,
            },
        )
        .unwrap();

        assert!((score.total - 100.0).abs() < 1e-9, "got {}", score.total);
        assert_eq!(score.tier.as_deref(), Some("clip"));
    }

    #[test]
    fn a_weak_score_lands_in_the_bottom_tier() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id, "Weak");

        let score = create(
            &conn,
            &work_id,
            NewScore {
                axes: axes(json!({ "hook": 2, "lyrics": 3 })),
                version_id: None,
                note: None,
                rater: None,
            },
        )
        .unwrap();

        assert_eq!(score.tier.as_deref(), Some("hold"));
    }

    /// The rule that decides which snapshot a work is judged by: the one on the
    /// version that currently *is* the work, not the one taken most recently.
    /// The counts behind the catalogue's "nothing planned yet" filter. A
    /// release with no date is an intention, not a slot — the same rule the
    /// status automation follows, and it has to mean the same thing in both
    /// places or the two screens disagree about the same work.
    #[test]
    fn the_catalogue_counts_slots_and_releases() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id, "Subject");

        let row = catalogue_row(&conn, &profile_id, &work_id);
        assert_eq!((row.released, row.scheduled), (0, 0));

        let undated = crate::release::create(
            &conn,
            crate::release::NewRelease {
                work_id: work_id.clone(),
                kind: "clip".into(),
                scheduled_at: None,
                meta: None,
                scheduled_time: None,
                time_zone: None,
            },
        )
        .unwrap();
        let row = catalogue_row(&conn, &profile_id, &work_id);
        assert_eq!(
            (row.released, row.scheduled),
            (0, 0),
            "a release with no date holds no slot"
        );

        crate::release::schedule(&conn, &undated.id, "2026-09-01").unwrap();
        let row = catalogue_row(&conn, &profile_id, &work_id);
        assert_eq!((row.released, row.scheduled), (0, 1));

        crate::release::mark_released(&conn, &undated.id, None, None).unwrap();
        let row = catalogue_row(&conn, &profile_id, &work_id);
        assert_eq!(
            (row.released, row.scheduled),
            (1, 0),
            "one that went out no longer holds its slot"
        );
    }

    #[test]
    fn the_catalogue_reads_the_score_of_the_current_version() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id, "Subject");

        let first = version::create(
            &conn,
            &work_id,
            NewVersion {
                role: "lyrics".into(),
                body: "a first pass".into(),
                label: None,
                meta: None,
                make_current: true,
                parent_version_id: None,
                trial_id: None,
            },
        )
        .unwrap();
        score_version(&conn, &work_id, &first.id, 9.0);

        let second = version::create(
            &conn,
            &work_id,
            NewVersion {
                role: "lyrics".into(),
                body: "the one that stands".into(),
                label: None,
                meta: None,
                make_current: true,
                parent_version_id: None,
                trial_id: None,
            },
        )
        .unwrap();
        score_version(&conn, &work_id, &second.id, 7.0);

        // Judged last, and the weaker of the two — but it is the version the
        // work currently is, so it is the number the catalogue shows.
        let row = catalogue_row(&conn, &profile_id, &work_id);
        assert_eq!(row.total.unwrap().round(), 70.0);

        // Going back to judge the older draft again must not restate the work
        // as a 9: that snapshot describes a version nobody is looking at.
        score_version(&conn, &work_id, &first.id, 9.0);
        let row = catalogue_row(&conn, &profile_id, &work_id);
        assert_eq!(row.total.unwrap().round(), 70.0);
    }

    /// The author's own score of the text that stands is the one that
    /// speaks, however much later an assistant's opinion of it came (FR-01).
    #[test]
    fn the_authors_score_stands_over_a_later_opinion() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id, "Subject");
        let text = version::create(
            &conn,
            &work_id,
            NewVersion {
                role: "lyrics".into(),
                body: "the one that stands".into(),
                label: None,
                meta: None,
                make_current: true,
                parent_version_id: None,
                trial_id: None,
            },
        )
        .unwrap();
        let opinion = |mark: f64, rater: &str| {
            create(
                &conn,
                &work_id,
                NewScore {
                    axes: axes(json!({ "hook": mark, "text": mark, "voice": mark, "reach": mark })),
                    version_id: Some(text.id.clone()),
                    note: None,
                    rater: Some(rater.to_owned()),
                },
            )
            .unwrap();
        };

        // With nothing of the author's, the newest opinion speaks.
        opinion(4.0, "auto");
        assert_eq!(
            catalogue_row(&conn, &profile_id, &work_id)
                .total
                .unwrap()
                .round(),
            40.0
        );

        score_version(&conn, &work_id, &text.id, 8.0);
        assert_eq!(
            catalogue_row(&conn, &profile_id, &work_id)
                .total
                .unwrap()
                .round(),
            80.0
        );

        // Later, and lower, and by somebody else: the author's still stands,
        // and the opinions are in the history beside it.
        opinion(3.0, "auto");
        opinion(5.0, "Claude Code");
        assert_eq!(
            catalogue_row(&conn, &profile_id, &work_id)
                .total
                .unwrap()
                .round(),
            80.0
        );
        assert_eq!(history(&conn, &work_id).unwrap().len(), 4);
    }

    /// With nothing named as the work, the best it has ever been shown to be is
    /// the fairest thing to show — a half-finished experiment scored at 3 should
    /// not become the work's number just by being last.
    #[test]
    fn a_work_with_no_current_version_is_read_at_its_strongest() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id, "Subject");

        create(
            &conn,
            &work_id,
            NewScore {
                axes: axes(json!({ "hook": 9, "text": 9, "voice": 9, "reach": 9 })),
                version_id: None,
                note: None,
                rater: None,
            },
        )
        .unwrap();
        create(
            &conn,
            &work_id,
            NewScore {
                axes: axes(json!({ "hook": 3, "text": 3, "voice": 3, "reach": 3 })),
                version_id: None,
                note: None,
                rater: None,
            },
        )
        .unwrap();

        let row = catalogue_row(&conn, &profile_id, &work_id);
        assert_eq!(row.total.unwrap().round(), 90.0);
    }

    /// A work whose current version is no draft of it - its style prompt, a
    /// brief - is scored as a whole, not against that text (wish 3649).
    #[test]
    fn a_score_is_not_pinned_to_a_text_that_is_no_draft() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id, "Subject");
        let config = profile::config_for(&conn, &profile_id).unwrap();
        let about = config
            .vocabulary("song")
            .version_roles
            .iter()
            .find(|role| !role.counts_as_a_version())
            .expect("a song has a role that is written about it")
            .key
            .clone();
        let prompt = fixtures::version(&conn, &work_id, &about, "a prompt, not the song");
        conn.execute(
            "UPDATE work SET current_version_id = ?2 WHERE id = ?1",
            params![work_id, prompt.id],
        )
        .unwrap();

        let score = create(
            &conn,
            &work_id,
            NewScore {
                axes: axes(json!({ "hook": 7 })),
                version_id: None,
                note: None,
                rater: None,
            },
        )
        .unwrap();

        assert_eq!(score.version_id, None);
    }

    #[test]
    fn a_score_pins_itself_to_the_works_current_version() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id, "Subject");
        let draft = version::create(
            &conn,
            &work_id,
            NewVersion {
                role: "lyrics".into(),
                body: "a draft".into(),
                label: None,
                meta: None,
                make_current: true,
                parent_version_id: None,
                trial_id: None,
            },
        )
        .unwrap();

        let score = create(
            &conn,
            &work_id,
            NewScore {
                axes: axes(json!({ "hook": 8 })),
                version_id: None,
                note: None,
                rater: None,
            },
        )
        .unwrap();

        assert_eq!(score.version_id.as_deref(), Some(draft.id.as_str()));
        assert_eq!(score.revision, Some(1));
    }

    #[test]
    fn scoring_does_not_overwrite_the_previous_snapshot() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id, "Subject");
        version::create(
            &conn,
            &work_id,
            NewVersion {
                role: "lyrics".into(),
                body: "first".into(),
                label: None,
                meta: None,
                make_current: true,
                parent_version_id: None,
                trial_id: None,
            },
        )
        .unwrap();
        create(
            &conn,
            &work_id,
            NewScore {
                axes: axes(json!({ "hook": 5 })),
                version_id: None,
                note: None,
                rater: None,
            },
        )
        .unwrap();

        // Revise, then score again.
        version::create(
            &conn,
            &work_id,
            NewVersion {
                role: "lyrics".into(),
                body: "second, better".into(),
                label: None,
                meta: None,
                make_current: true,
                parent_version_id: None,
                trial_id: None,
            },
        )
        .unwrap();
        create(
            &conn,
            &work_id,
            NewScore {
                axes: axes(json!({ "hook": 9 })),
                version_id: None,
                note: None,
                rater: None,
            },
        )
        .unwrap();

        let history = history(&conn, &work_id).unwrap();

        assert_eq!(history.len(), 2, "both snapshots survive");
        assert_eq!(history[0].revision, Some(2), "newest first");
        assert_eq!(history[1].revision, Some(1));
        assert!(
            history[0].total > history[1].total,
            "the revision must be visible as a change in score"
        );
    }

    /// Two scores written inside the same millisecond keep their order.
    ///
    /// The test above waits for the clock to move and is therefore only as
    /// good as the machine is slow: it passed for months on every runner and
    /// failed on macOS the moment timestamps were narrowed to milliseconds.
    /// The collision is arranged here rather than hoped for -- `scored_at` is
    /// written by hand, which `create` never lets you do -- so the guarantee is
    /// tested instead of the hardware.
    #[test]
    fn scores_sharing_a_timestamp_come_back_newest_first() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id, "Tied");

        for total in [5.0_f64, 9.0_f64] {
            conn.execute(
                "INSERT INTO work_score (id, work_id, version_id, axes, total, tier, note, scored_at)
                 VALUES (?1, ?2, NULL, '{}', ?3, NULL, NULL, '2026-08-28T08:48:32.000Z')",
                rusqlite::params![uuid::Uuid::new_v4().to_string(), work_id, total],
            )
            .unwrap();
        }

        let history = history(&conn, &work_id).unwrap();
        assert_eq!(history.len(), 2);
        assert_eq!(
            history[0].total, 9.0,
            "the score written last must come back first when both share a timestamp"
        );

        // `latest` answers the same question through a different query, and it
        // is the one the catalogue and the calendar actually read.
        let latest = latest(&conn, &work_id).unwrap().unwrap();
        assert_eq!(
            latest.total, 9.0,
            "`latest` disagrees with `history` about which snapshot is newest"
        );
    }

    #[test]
    fn a_score_cannot_point_at_another_works_version() {
        let (conn, profile_id) = fixtures::workspace();
        let mine = a_work(&conn, &profile_id, "Mine");
        let theirs = a_work(&conn, &profile_id, "Theirs");
        let stranger = version::create(
            &conn,
            &theirs,
            NewVersion {
                role: "lyrics".into(),
                body: "theirs".into(),
                label: None,
                meta: None,
                make_current: true,
                parent_version_id: None,
                trial_id: None,
            },
        )
        .unwrap();

        let result = create(
            &conn,
            &mine,
            NewScore {
                axes: axes(json!({ "hook": 5 })),
                version_id: Some(stranger.id),
                note: None,
                rater: None,
            },
        );

        assert!(result.is_err());
    }

    #[test]
    fn a_snapshot_survives_the_profile_being_reconfigured() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id, "Subject");
        let score = create(
            &conn,
            &work_id,
            NewScore {
                axes: axes(json!({ "hook": 7, "lyrics": 6 })),
                version_id: None,
                note: None,
                rater: None,
            },
        )
        .unwrap();

        // Drop an axis from the profile entirely.
        let mut config = profile::active(&conn).unwrap().unwrap().config;
        config.work_kinds[0]
            .axes
            .retain(|axis| axis.key != "lyrics");
        conn.execute(
            "UPDATE profile SET config = ?2 WHERE id = ?1",
            params![profile_id, serde_json::to_string(&config).unwrap()],
        )
        .unwrap();

        let reloaded = get(&conn, &score.id).unwrap().unwrap();

        assert_eq!(
            reloaded.axes.get("lyrics").unwrap(),
            &json!(6),
            "the old value is still readable"
        );
        assert!(
            (reloaded.total - score.total).abs() < 1e-9,
            "the total is not recomputed"
        );
    }

    #[test]
    fn the_version_count_leaves_out_what_only_comments_on_the_work() {
        // The owner read "11 versions" on a song he had written four texts
        // for: the count was every row of `work_version`, and a critique and
        // a style prompt are rows too. A critique is written ABOUT the lyrics
        // and is not a draft of the song, so it is not a time the song was
        // written; a style prompt stands on its own and is.
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id, "Subject");

        let write = |role: &str, body: &str| {
            version::create(
                &conn,
                &work_id,
                NewVersion {
                    role: role.into(),
                    body: body.into(),
                    label: None,
                    meta: None,
                    make_current: false,
                    parent_version_id: None,
                    trial_id: None,
                },
            )
            .unwrap();
        };

        write("lyrics", "a first pass");
        write("lyrics", "a second pass");
        // Written about the song rather than being a draft of it: the profile
        // says so with `counts_as_version: false`. The owner read "many
        // versions" on songs he had written twice, and the style prompts were
        // most of the difference.
        write("style", "post-punk, cold");
        // Both of these comment on the lyrics; neither is a draft of anything.
        write("critique", "the second verse does not land");
        write("review", "closer, but the chorus repeats");

        let row = catalogue_row(&conn, &profile_id, &work_id);

        assert_eq!(
            row.version_count, 2,
            "the song was written twice; the style prompt, the critique and \
             the review were all written about it"
        );
    }

    #[test]
    fn the_version_count_keeps_a_role_the_profile_forgot() {
        // The other direction, and the one that must not silently hide work:
        // a role no longer named by the profile cannot be shown to be
        // commentary, so it counts. A draft that stopped being counted because
        // its role was renamed would read as work that never happened.
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id, "Subject");

        version::create(
            &conn,
            &work_id,
            NewVersion {
                role: "lyrics".into(),
                body: "a first pass".into(),
                label: None,
                meta: None,
                make_current: false,
                parent_version_id: None,
                trial_id: None,
            },
        )
        .unwrap();

        conn.execute(
            "INSERT INTO work_version (id, work_id, role, revision, body, created_at)
             VALUES ('v-orphan', ?1, 'a-role-since-renamed', 1, 'still a draft', '2026-01-01')",
            params![&work_id],
        )
        .unwrap();

        let row = catalogue_row(&conn, &profile_id, &work_id);

        assert_eq!(row.version_count, 2, "an unknown role counts as a body");
    }

    #[test]
    fn the_catalogue_sorts_by_total_and_puts_unscored_works_last() {
        let (conn, profile_id) = fixtures::workspace();
        let weak = a_work(&conn, &profile_id, "Weak");
        let strong = a_work(&conn, &profile_id, "Strong");
        a_work(&conn, &profile_id, "Unjudged");
        create(
            &conn,
            &weak,
            NewScore {
                axes: axes(json!({ "hook": 3 })),
                version_id: None,
                note: None,
                rater: None,
            },
        )
        .unwrap();
        create(
            &conn,
            &strong,
            NewScore {
                axes: axes(json!({ "hook": 9 })),
                version_id: None,
                note: None,
                rater: None,
            },
        )
        .unwrap();

        let catalogue = catalogue(&conn, &profile_id).unwrap();

        assert_eq!(catalogue[0].title, "Strong");
        assert_eq!(catalogue[1].title, "Weak");
        assert_eq!(catalogue[2].title, "Unjudged");
        assert!(catalogue[2].total.is_none());
    }

    #[test]
    fn a_score_goes_stale_when_the_text_moves_on_and_not_before() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id, "Subject");
        // An earlier draft, and the current one the score reads and freezes.
        let draft = fixtures::version(&conn, &work_id, "lyrics", "first lines");
        fixtures::version(&conn, &work_id, "lyrics", "second lines");
        create(
            &conn,
            &work_id,
            NewScore {
                axes: axes(json!({ "hook": 8 })),
                version_id: None,
                note: None,
                rater: None,
            },
        )
        .unwrap();
        let stale = |conn: &Connection| catalogue(conn, &profile_id).unwrap()[0].stale;
        assert!(!stale(&conn));

        // The work touched - its status, its tags - is not the text moving.
        conn.execute(
            "UPDATE work SET updated_at = '2099-01-01T00:00:00.000Z', status = 'scored' WHERE id = ?1",
            params![work_id],
        )
        .unwrap();
        assert!(!stale(&conn), "keeping a score must not make it stale");

        // An unjudged draft rewritten in place after the score is.
        crate::work::version::update_body_at(
            &conn,
            &draft.id,
            "first lines, rewritten",
            "2099-01-01T00:00:00.000Z",
        )
        .unwrap();
        assert!(stale(&conn), "the score describes an older draft");
    }

    #[test]
    fn a_version_written_after_the_score_makes_it_stale() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id, "Subject");
        create(
            &conn,
            &work_id,
            NewScore {
                axes: axes(json!({ "hook": 8 })),
                version_id: None,
                note: None,
                rater: None,
            },
        )
        .unwrap();
        assert!(!catalogue(&conn, &profile_id).unwrap()[0].stale);

        fixtures::version(&conn, &work_id, "lyrics", "a second draft");
        conn.execute(
            "UPDATE work_version SET created_at = '2099-01-01T00:00:00.000Z' WHERE work_id = ?1",
            params![work_id],
        )
        .unwrap();
        assert!(catalogue(&conn, &profile_id).unwrap()[0].stale);
    }

    #[test]
    fn scoring_an_unknown_work_fails() {
        let (conn, _) = fixtures::workspace();

        let result = create(
            &conn,
            "nope",
            NewScore {
                axes: axes(json!({ "hook": 5 })),
                version_id: None,
                note: None,
                rater: None,
            },
        );

        assert!(result.is_err());
    }

    #[test]
    fn a_pinned_tier_speaks_for_the_work_in_the_catalogue() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id, "Held");
        create(
            &conn,
            &work_id,
            NewScore {
                axes: axes(json!({ "hook": 2, "text": 2 })),
                version_id: None,
                note: None,
                rater: None,
            },
        )
        .unwrap();
        let before = catalogue_row(&conn, &profile_id, &work_id);
        assert!(!before.tier_pinned);
        let scored_tier = before.tier.clone();

        work::pin_tier(
            &conn,
            &work_id,
            "clip",
            "the label already booked the shoot",
        )
        .unwrap();

        let held = catalogue_row(&conn, &profile_id, &work_id);
        assert_eq!(held.tier.as_deref(), Some("clip"));
        assert!(held.tier_pinned);
        assert_eq!(held.total, before.total, "the score itself is untouched");

        work::unpin_tier(&conn, &work_id).unwrap();
        let freed = catalogue_row(&conn, &profile_id, &work_id);
        assert_eq!(freed.tier, scored_tier);
        assert!(!freed.tier_pinned);
    }

    #[test]
    fn a_score_names_who_gave_it_and_a_blank_name_is_the_author() {
        let (conn, profile_id) = fixtures::workspace();
        let work_id = a_work(&conn, &profile_id, "Judged");
        let theirs = create(
            &conn,
            &work_id,
            NewScore {
                axes: axes(json!({ "hook": 7 })),
                version_id: None,
                note: None,
                rater: Some("the producer".into()),
            },
        )
        .unwrap();
        let mine = create(
            &conn,
            &work_id,
            NewScore {
                axes: axes(json!({ "hook": 8 })),
                version_id: None,
                note: None,
                rater: Some("   ".into()),
            },
        )
        .unwrap();

        assert_eq!(theirs.rater.as_deref(), Some("the producer"));
        assert_eq!(mine.rater, None);
        let history = history(&conn, &work_id).unwrap();
        assert_eq!(history.len(), 2);
        assert!(
            history
                .iter()
                .any(|s| s.rater.as_deref() == Some("the producer"))
        );
    }

    /// A kind with no axes — a video in a workspace whose owner has not yet
    /// written its judgement — is scored empty: a total of nothing and no
    /// tier, rather than a crash or the song's axes borrowed in silence.
    #[test]
    fn a_kind_without_axes_is_scored_empty_rather_than_on_anothers() {
        let conn = db::open_in_memory().unwrap();
        profile::seed(&conn, profile::DEFAULT_KIND).unwrap();
        let profile_id = profile::active(&conn).unwrap().unwrap().id;
        let raw: String = conn
            .query_row(
                "SELECT config FROM profile WHERE id = ?1",
                params![profile_id],
                |row| row.get(0),
            )
            .unwrap();
        let mut config: crate::profile::config::ProfileConfig = serde_json::from_str(&raw).unwrap();
        let video = config
            .work_kinds
            .iter_mut()
            .find(|k| k.key == "video")
            .unwrap();
        video.axes.clear();
        video.tiers.clear();
        conn.execute(
            "UPDATE profile SET config = ?2 WHERE id = ?1",
            params![profile_id, serde_json::to_string(&config).unwrap()],
        )
        .unwrap();

        let work_id = work::create(
            &conn,
            &profile_id,
            NewWork {
                kind: "video".into(),
                title: "Cut one".into(),
                ..NewWork::default()
            },
        )
        .unwrap()
        .id;
        let new_score: NewScore =
            serde_json::from_value(serde_json::json!({ "axes": { "hook": 9 } })).unwrap();
        let score = create(&conn, &work_id, new_score).unwrap();

        assert_eq!(score.total, 0.0);
        assert_eq!(score.tier, None);
    }
}
