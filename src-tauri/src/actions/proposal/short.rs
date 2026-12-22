//! What the space's shorts look like, and what one of them wears.

use super::*;
use crate::actions;

/// What is wrong with a style of shorts, or with the variant one is to wear.
pub(super) fn check(
    on: &On<'_>,
    style: Option<&ShortStyle>,
    work_id: Option<&String>,
    variant: Option<&String>,
) -> Result<Vec<Reason>> {
    let On { conn, config, .. } = *on;
    let mut problems = Problems::default();
    let mut note = |outcome: Result<()>| problems.note(outcome);

    let known = style
        .as_deref()
        .cloned()
        .unwrap_or_else(|| config.short_style());
    match (work_id, variant) {
        (Some(work_id), Some(key)) => match work::get(conn, work_id)? {
            None => note(Err(Error::not_found("work", work_id))),
            Some(found) => {
                if !config.vocabulary(&found.kind).excerpt {
                    note(Err(
                        Error::refused("short.notAShort").param("title", found.title.clone())
                    ));
                }
                if known.variant(key).is_none() {
                    note(Err(Error::refused("short.unknownVariant")
                        .param("variant", key.as_str())
                        .param(
                            "known",
                            known
                                .variants
                                .iter()
                                .map(|v| v.key.as_str())
                                .collect::<Vec<_>>()
                                .join(", "),
                        )));
                }
            }
        },
        (None, None) if style.is_some() => {}
        _ => note(Err(Error::refused("short.nothingProposed"))),
    }
    Ok(problems.0)
}

/// Put the style in place of the space's, and the variant on its short.
pub(super) fn keep(
    on: &On<'_>,
    style: Option<Box<ShortStyle>>,
    work_id: Option<String>,
    variant: Option<String>,
    outcome: &mut Outcome,
) -> Result<()> {
    let On {
        conn, config, chat, ..
    } = *on;
    if let Some(style) = style {
        let mut next = config.clone();
        next.shorts = Some(*style);
        actions::profile::update_config(conn, &chat.profile_id, &next)?;
    }
    if let (Some(work_id), Some(key)) = (work_id, variant) {
        let mut fields = Map::new();
        fields.insert(crate::short::VARIANT_KEY.to_owned(), Value::String(key));
        actions::work::update(
            conn,
            &work_id,
            WorkPatch {
                meta: Some(fields),
                ..WorkPatch::default()
            },
        )?;
        outcome.fields.push(crate::short::VARIANT_KEY.to_owned());
        outcome.work_id = Some(work_id);
    }
    Ok(())
}
