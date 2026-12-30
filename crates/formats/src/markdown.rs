//! Markdown import and export via `craft-markdown`.

use wordcraft_doc::{Block, Document, SectionProps};

pub use craft_markdown::{Refs, escape, parse, parse_inlines};

use crate::{from_shared, shared_section, to_shared};

pub fn import(text: &str) -> Result<Document, String> {
    from_shared(craft_markdown::import(text))
}

pub fn import_on(text: &str, page: &SectionProps) -> Result<Document, String> {
    from_shared(craft_markdown::import_on(text, &shared_section(page)?))
}

/// [`import_on`] returning the document and the 0-based starting line of each top-level block.
pub fn import_on_with_lines(text: &str, page: &SectionProps) -> Result<(Document, Vec<usize>), String> {
    let doc = import_on(text, page)?;
    let src_lines: Vec<&str> = text.strip_prefix('\u{FEFF}').unwrap_or(text).lines().collect();
    let mut out = Vec::with_capacity(doc.body.len());
    let mut cursor = 0usize;
    for block in &doc.body {
        let needle = match block.as_ref() {
            Block::Para(p) => p.text.split_whitespace().next().unwrap_or(""),
            Block::Table(t) => t
                .rows
                .first()
                .and_then(|r| r.cells.first())
                .and_then(|c| c.blocks.first())
                .and_then(|b| match b.as_ref() {
                    Block::Para(p) => p.text.split_whitespace().next(),
                    _ => None,
                })
                .unwrap_or(""),
        };
        let mut found = cursor;
        if !needle.is_empty() {
            let matching_line = |line: &&str| line.contains(needle);
            let rel = src_lines[cursor..]
                .iter()
                .enumerate()
                .filter(|(_, line)| matching_line(line))
                .find_map(|(rel, _)| is_markdown_block_start(&src_lines, cursor + rel).then_some(rel))
                .or_else(|| src_lines[cursor..].iter().position(matching_line));
            if let Some(rel) = rel {
                found = cursor + rel;
                cursor = found + 1;
                if matches!(block.as_ref(), Block::Table(_)) {
                    while src_lines.get(cursor).is_some_and(|l| l.trim_start().starts_with('|')) {
                        cursor += 1;
                    }
                }
            }
        } else if cursor >= src_lines.len() {
            found = src_lines.len();
        } else if let Some(rel) = src_lines[cursor..].iter().position(|l| !l.trim().is_empty()) {
            found = cursor + rel;
            cursor = found + 1;
        }
        out.push(found.min(src_lines.len()));
    }
    Ok((doc, out))
}

/// Whether a Markdown source line can begin a block rather than continue the preceding paragraph.
fn is_markdown_block_start(lines: &[&str], index: usize) -> bool {
    if index == 0 || lines[index - 1].trim().is_empty() {
        return true;
    }
    let line = lines[index];
    let trimmed = line.trim_start_matches([' ', '\t']);
    let indent = &line[..line.len() - trimmed.len()];
    if indent.len() >= 4 || indent.contains('\t') {
        return false;
    }
    let hashes = trimmed.chars().take_while(|&c| c == '#').count();
    let heading_rest = trimmed.get(hashes..).unwrap_or("");
    if (1..=6).contains(&hashes) && (heading_rest.is_empty() || heading_rest.starts_with([' ', '\t'])) {
        return true;
    }
    if trimmed.starts_with('>') {
        return true;
    }
    let mut thematic = None;
    let mut marks = 0;
    let mut is_thematic = true;
    for c in trimmed.chars() {
        if c.is_whitespace() {
            continue;
        }
        if !matches!(c, '*' | '-' | '_') || thematic.is_some_and(|mark| mark != c) {
            is_thematic = false;
            break;
        }
        thematic = Some(c);
        marks += 1;
    }
    if is_thematic && marks >= 3 {
        return true;
    }
    let first = trimmed.chars().next();
    let (ordered, marker_len, start) = match first {
        Some('-' | '+' | '*') => {
            if !trimmed.get(1..).is_some_and(|s| s.starts_with([' ', '\t'])) {
                return false;
            }
            (false, 1, 1)
        }
        Some(c) if c.is_ascii_digit() => {
            let digits = trimmed.chars().take_while(char::is_ascii_digit).count();
            if !(1..=9).contains(&digits) || !trimmed.get(digits..).is_some_and(|s| s.starts_with(['.', ')'])) {
                return false;
            }
            if !trimmed.get(digits + 1..).is_some_and(|s| s.starts_with([' ', '\t'])) {
                return false;
            }
            let start = trimmed.get(..digits).and_then(|s| s.parse::<u32>().ok()).unwrap_or(1);
            (true, digits + 1, start)
        }
        _ => return false,
    };
    let rest = trimmed.get(marker_len..).unwrap_or("");
    (!ordered || start == 1) && !rest.trim().is_empty()
}

pub fn export(doc: &Document) -> Result<String, String> {
    Ok(craft_markdown::export(&to_shared(doc)?))
}

#[cfg(test)]
mod tests {
    use super::import_on_with_lines;

    #[test]
    fn block_lines_skip_a_multiline_paragraph_continuation() {
        let text = "Intro\ncontinued text mentions Second.\n\nSecond block.\n\nThird.";
        let (_, lines) = import_on_with_lines(text, &wordcraft_doc::SectionProps::default()).unwrap();

        assert_eq!(lines, [0, 3, 5]);

        for (text, expected) in [
            ("Intro\ncontinued text mentions Heading.\n# Heading", [0, 2]),
            ("Intro\ncontinued text mentions Second.\n- Second", [0, 2]),
            ("Intro\ncontinued text mentions Second.\n-Second\n\nSecond block.", [0, 4]),
        ] {
            let (_, lines) = import_on_with_lines(text, &wordcraft_doc::SectionProps::default()).unwrap();
            assert_eq!(lines, expected);
        }
    }

    #[test]
    fn list_markers_need_whitespace_before_item_text() {
        for line in ["-Second", "+Second", "*Second", "1.Second", "2)Second"] {
            assert!(!super::is_markdown_block_start(&["Intro", line], 1), "{line}");
        }
    }
}
