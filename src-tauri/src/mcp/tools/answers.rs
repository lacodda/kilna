//! The assistant's answers a person starred to come back to (v1.37).

use serde_json::{Value, json};

use crate::assistant;
use crate::error::Result;
use crate::mcp::call::{Call, Page, arg, compact, find_work};
use crate::mcp::schema::{Told, limit_arg, offset_arg, summary_arg, text_arg};

/// What a client is told of `starred_answers`.
pub(super) fn starred_answers_told() -> Told {
    Told::new(
        "The answers of kilna's own assistant the person starred to come back to, the latest \
         star first: `answer`, the text whole, with the question its chat began with, the work it \
         is about, when it was said and when starred. What a person kept from a critique or a \
         plan is here, and nowhere else in what an agent reads. `work` narrows to one work.",
        json!({
            "work": text_arg("Only the answers said about this work, by id or exact title"),
            "limit": limit_arg(20),
            "offset": offset_arg(),
            "summary": summary_arg("the beginning of each answer in place of the whole"),
        }),
        &[],
    )
}

/// `starred_answers`: what the person starred, a page at a time.
pub(super) fn starred_answers(call: &Call) -> Result<String> {
    let Call {
        conn,
        profile,
        args,
        ..
    } = *call;
    let work = match arg(args, "work") {
        Some(named) => Some(find_work(conn, &profile.id, named)?.id),
        None => None,
    };
    let page = Page::of(args, 20);
    let starred = assistant::starred(conn, &profile.id, work.as_deref())?
        .into_iter()
        .map(|one| {
            json!({
                "message": one.message_id,
                "chat": one.chat_title.or(one.first_prompt),
                "work": one.work_id.map(|id| json!({ "id": id, "title": one.work_title })),
                "answer": one.excerpt,
                "said_at": one.created_at, "starred_at": one.starred_at,
            })
        })
        .collect();
    let mut answer = page.cut("answers", starred);
    // Whole for the page alone: a year of stars is a year of long answers.
    if !page.summary
        && let Some(Value::Array(shown)) = answer.get_mut("answers")
    {
        for one in shown {
            let id = one["message"].as_str().unwrap_or_default().to_owned();
            if let Some(message) = assistant::message(conn, &id)? {
                one["answer"] = json!(message.body);
            }
        }
    }
    compact(&answer)
}
