//! Front matter as YAML a reader's parser reads as it was meant (v0.230).
//!
//! Until format 9 every value of a page's front matter was put in double
//! quotes with only its quotes escaped: `bpm: "96"` read as text, a
//! backslash in a title read as an escape, and a field of several lines
//! broke the block - a parser stopped at it, and Obsidian showed the page
//! with no properties at all. The parcel at the page's foot is what kilna
//! reads back, so nothing was lost; this is for the eyes and the tools of
//! whoever opens the folder.
//!
//! So a value is written the plainest way that reads back as itself: a
//! number, a yes or no and a list as what they are; a text bare when no
//! parser could take it for anything else, in double quotes with every
//! escape when one could, and as a block under its key when it has several
//! lines. [`text`] reads back what a page from outside says, in the forms a
//! person writes by hand.

use serde_json::Value;

/// One `key: value` line - or a key and the block under it - for a text.
pub fn field(page: &mut String, key: &str, value: &str) {
    page.push_str(&key_of(key));
    page.push(':');
    if let Some(block) = block(value) {
        page.push_str(&block);
        return;
    }
    page.push(' ');
    page.push_str(&scalar(value));
    page.push('\n');
}

/// One `key: value` line for what a field holds: a number, a yes or no or
/// a list as itself, a text as [`field`] writes it.
pub fn value(page: &mut String, key: &str, value: &Value) {
    match value {
        Value::String(text) => field(page, key, text),
        Value::Null => page.push_str(&format!("{}: null\n", key_of(key))),
        // A number, a boolean, a list and a map in JSON are YAML already, and
        // a reader takes each as what it is.
        other => page.push_str(&format!("{}: {other}\n", key_of(key))),
    }
}

/// One `key: [a, b]` line for a list of texts.
pub fn list(page: &mut String, key: &str, items: &[String]) {
    let items: Vec<String> = items.iter().map(|item| flow_item(item)).collect();
    page.push_str(&format!("{}: [{}]\n", key_of(key), items.join(", ")));
}

/// A key as it is written: bare when it is a plain word, quoted otherwise.
fn key_of(key: &str) -> String {
    let bare = !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
        && !key.starts_with('-');
    if bare { key.to_owned() } else { quoted(key) }
}

/// A one-line text as YAML: bare when that reads back as the same text,
/// double-quoted otherwise.
fn scalar(text: &str) -> String {
    if plain(text) {
        text.to_owned()
    } else {
        quoted(text)
    }
}

/// An item of a flow list: bare only when nothing in it could close the
/// list or split it.
fn flow_item(text: &str) -> String {
    if plain(text) && !text.contains([',', '[', ']', '{', '}']) {
        text.to_owned()
    } else {
        quoted(text)
    }
}

/// Whether a text can stand bare and still read back as that text.
///
/// Begun by a letter, on one line, with nothing a parser reads as a comment
/// or a mapping, and not one of the words YAML takes for a yes, a no or
/// nothing. A text that begins with a digit is quoted, though most would
/// read back fine: `1984`, `1_000`, `1:30` and `2026-01-02` are a number, a
/// number, a number of minutes and a date to one parser or another, and a
/// quote costs nothing.
fn plain(text: &str) -> bool {
    let Some(first) = text.chars().next() else {
        return false;
    };
    if !first.is_alphabetic() || text.ends_with(char::is_whitespace) {
        return false;
    }
    if text.contains(": ") || text.contains(" #") || text.ends_with(':') {
        return false;
    }
    if text.chars().any(|c| c.is_control() || is_break(c)) {
        return false;
    }
    const WORDS: [&str; 10] = [
        "true", "false", "yes", "no", "on", "off", "y", "n", "null", "nan",
    ];
    let lower = text.to_lowercase();
    !WORDS.contains(&lower.as_str()) && lower != "inf" && lower != "infinity"
}

/// A line break YAML 1.1 counts that a text field may hold besides `\n`.
fn is_break(c: char) -> bool {
    matches!(c, '\r' | '\u{85}' | '\u{2028}' | '\u{2029}' | '\u{feff}')
}

/// A text in double quotes, every character a parser would read otherwise
/// escaped.
fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() || is_break(c) => {
                out.push_str(&format!("\\u{:04X}", u32::from(c)));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A text of several lines as a literal block under its key: ` |` and the
/// lines indented by two, exactly as they are - or `None` when it is one
/// line, or holds what a block cannot carry and is quoted instead.
fn block(text: &str) -> Option<String> {
    if !text.contains('\n') || text.trim().is_empty() {
        return None;
    }
    if text
        .chars()
        .any(|c| (c.is_control() && c != '\n' && c != '\t') || is_break(c))
    {
        return None;
    }
    let lines: Vec<&str> = text.split('\n').collect();
    // How the last line break is kept: none (`-`), one (the default), or
    // every one after the text (`+`).
    let trailing = lines
        .iter()
        .rev()
        .take_while(|line| line.is_empty())
        .count();
    let chomp = match trailing {
        0 => "-",
        1 => "",
        _ => "+",
    };
    // The indentation is read from the first line with anything on it; one
    // that opens with a space says how deep the block is instead.
    let deep = lines
        .iter()
        .find(|line| !line.is_empty())
        .is_some_and(|line| line.starts_with(' '));
    let mut out = format!(" |{}{chomp}\n", if deep { "2" } else { "" });
    let written = if trailing > 0 {
        &lines[..lines.len() - 1]
    } else {
        &lines[..]
    };
    for line in written {
        if !line.is_empty() {
            out.push_str("  ");
            out.push_str(line);
        }
        out.push('\n');
    }
    Some(out)
}

/// What a one-line value of front matter says, its quotes taken off and its
/// escapes read: `"a \"b\""` is `a "b"`, `'it''s'` is `it's`.
pub fn text(value: &str) -> String {
    let value = value.trim();
    if let Some(inside) = value
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
    {
        return unescaped(inside);
    }
    if let Some(inside) = value
        .strip_prefix('\'')
        .and_then(|rest| rest.strip_suffix('\''))
    {
        return inside.replace("''", "'");
    }
    value.to_owned()
}

/// A double-quoted text's escapes, read.
fn unescaped(inside: &str) -> String {
    let mut out = String::with_capacity(inside.len());
    let mut chars = inside.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('0') => out.push('\0'),
            Some(kind @ ('x' | 'u' | 'U')) => {
                let digits = match kind {
                    'x' => 2,
                    'u' => 4,
                    _ => 8,
                };
                let code: String = chars.by_ref().take(digits).collect();
                match u32::from_str_radix(&code, 16).ok().and_then(char::from_u32) {
                    Some(decoded) => out.push(decoded),
                    None => {
                        out.push('\\');
                        out.push(kind);
                        out.push_str(&code);
                    }
                }
            }
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

/// The text of a block whose header is `header` (`|`, `|-`, `>+`, `|2`…),
/// from the lines under it - or `None` when the header opens no block.
pub fn block_text(header: &str, lines: &[&str]) -> Option<String> {
    let header = header.trim();
    let mut marks = header.chars();
    let style = marks.next().filter(|c| *c == '|' || *c == '>')?;
    let mut chomp = ' ';
    let mut indent: Option<usize> = None;
    for mark in marks {
        match mark {
            '-' | '+' => chomp = mark,
            digit @ '1'..='9' => indent = digit.to_digit(10).map(|d| d as usize),
            _ => return None,
        }
    }
    let indent = indent.unwrap_or_else(|| {
        lines
            .iter()
            .find(|line| !line.trim().is_empty())
            .map_or(0, |line| line.len() - line.trim_start_matches(' ').len())
    });
    let body: Vec<&str> = lines
        .iter()
        .map(|line| line.get(indent..).unwrap_or(""))
        .collect();
    let mut joined = if style == '|' {
        body.join("\n")
    } else {
        // Folded: lines of one paragraph join with a space, and each empty
        // line between them is one break.
        let mut folded = String::new();
        for (at, line) in body.iter().enumerate() {
            if line.is_empty() {
                folded.push('\n');
                continue;
            }
            if at > 0 && !body[at - 1].is_empty() {
                folded.push(' ');
            }
            folded.push_str(line);
        }
        folded
    };
    let content = joined.trim_end_matches('\n').len();
    match chomp {
        '-' => joined.truncate(content),
        '+' => joined.push('\n'),
        _ => {
            joined.truncate(content);
            joined.push('\n');
        }
    }
    Some(joined)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn one(key: &str, value: &str) -> String {
        let mut page = String::new();
        field(&mut page, key, value);
        page
    }

    /// The lines a block took, as the reader is handed them.
    fn read_back(written: &str) -> String {
        let (head, rest) = written.split_once('\n').unwrap();
        let header = head.split_once(':').unwrap().1;
        let lines: Vec<&str> = rest
            .strip_suffix('\n')
            .unwrap_or(rest)
            .split('\n')
            .collect();
        match block_text(header, &lines) {
            Some(text) => text,
            None => text(header),
        }
    }

    #[test]
    fn a_text_stands_bare_when_nothing_could_read_it_otherwise() {
        assert_eq!(one("title", "Harbour lights"), "title: Harbour lights\n");
        assert_eq!(one("title", "Don't stop"), "title: Don't stop\n");
        assert_eq!(one("title", "Огни гавани"), "title: Огни гавани\n");
        assert_eq!(one("status", "draft"), "status: draft\n");
    }

    #[test]
    fn a_text_a_parser_would_misread_is_quoted() {
        for text in [
            "1984",
            "2026-12-18T07:19:37Z",
            "yes",
            "No",
            "null",
            "a: b",
            "a #b",
            "- list",
            "\"quoted\"",
            "ends with space ",
            "",
            "[x]",
        ] {
            let written = one("k", text);
            assert!(written.starts_with("k: \""), "{text:?} -> {written}");
            assert_eq!(read_back(&written), text, "{written}");
        }
    }

    #[test]
    fn every_escape_a_quoted_text_needs_is_written() {
        let written = one("title", "a \\ b \"c\" \t\r");
        assert_eq!(written, "title: \"a \\\\ b \\\"c\\\" \\t\\r\"\n");
        assert_eq!(read_back(&written), "a \\ b \"c\" \t\r");
    }

    #[test]
    fn a_text_of_several_lines_is_a_block_under_its_key() {
        assert_eq!(one("note", "one\ntwo"), "note: |-\n  one\n  two\n");
        assert_eq!(one("note", "one\n\ntwo\n"), "note: |\n  one\n\n  two\n");
        assert_eq!(one("note", "one\n\n"), "note: |+\n  one\n\n");
        assert_eq!(
            one("note", "  indented\nnot"),
            "note: |2-\n    indented\n  not\n"
        );
        for text in [
            "one\ntwo",
            "one\n\ntwo\n",
            "one\n\n",
            "  indented\nnot",
            "\nopens empty",
            "a line that reads ---\n---",
        ] {
            assert_eq!(read_back(&one("note", text)), text, "{text:?}");
        }
        // A break a block cannot hold goes in quotes instead.
        assert_eq!(one("note", "a\r\nb"), "note: \"a\\r\\nb\"\n");
    }

    #[test]
    fn a_number_a_yes_and_a_list_are_themselves() {
        let mut page = String::new();
        value(&mut page, "bpm", &json!(96));
        value(&mut page, "explicit", &json!(true));
        value(&mut page, "moods", &json!(["calm", "dark"]));
        value(&mut page, "language", &json!("ru"));
        value(&mut page, "nothing", &json!(null));
        assert_eq!(
            page,
            "bpm: 96\nexplicit: true\nmoods: [\"calm\",\"dark\"]\nlanguage: ru\nnothing: null\n"
        );
    }

    #[test]
    fn a_list_of_texts_quotes_what_would_split_it() {
        let mut page = String::new();
        list(
            &mut page,
            "aliases",
            &["Wren".into(), "the girl, older".into()],
        );
        assert_eq!(page, "aliases: [Wren, \"the girl, older\"]\n");
    }

    #[test]
    fn a_key_that_is_no_plain_word_is_quoted() {
        assert_eq!(one("lyrics_note", "x"), "lyrics_note: x\n");
        assert_eq!(one("a key", "x"), "\"a key\": x\n");
    }

    #[test]
    fn a_folded_block_joins_its_lines() {
        assert_eq!(
            block_text(">", &["  one", "  two", "", "  three"]).unwrap(),
            "one two\nthree\n"
        );
        assert_eq!(text("'it''s'"), "it's");
        assert_eq!(text("\"caf\\u00E9\""), "café");
    }
}
