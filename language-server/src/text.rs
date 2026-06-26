use tower_lsp::lsp_types::{Position, Range};

#[derive(Clone, Copy)]
pub enum ListKind {
    Unordered,
    Numbered,
}

impl ListKind {
    pub fn title(self) -> &'static str {
        match self {
            Self::Unordered => "Convert to unordered list",
            Self::Numbered => "Convert to numbered list",
        }
    }
}

pub fn convert_selection_to_list(selection: &str, kind: ListKind) -> Option<String> {
    let mut converted = String::with_capacity(selection.len());
    let mut next_number = 1;
    let mut converted_any = false;

    for line in split_lines_preserving_endings(selection) {
        let (content, line_ending) = split_line_ending(line);

        if content.trim().is_empty() {
            converted.push_str(content);
            converted.push_str(line_ending);
            continue;
        }

        let indentation_len = content
            .find(|character: char| !character.is_whitespace())
            .unwrap_or(content.len());
        let indentation = &content[..indentation_len];
        let text = &content[indentation_len..];
        let normalized = strip_list_marker(text);
        let marker = match kind {
            ListKind::Unordered => "- ".to_string(),
            ListKind::Numbered => {
                let marker = format!("{}. ", next_number);
                next_number += 1;
                marker
            }
        };

        converted.push_str(indentation);
        converted.push_str(&marker);
        converted.push_str(normalized);
        converted.push_str(line_ending);
        converted_any = true;
    }

    converted_any.then_some(converted)
}

pub fn range_is_empty(range: &Range) -> bool {
    range.start == range.end
}

pub fn slice_range(text: &str, range: &Range) -> Option<String> {
    let start = offset_at(text, range.start)?;
    let end = offset_at(text, range.end)?;
    text.get(start..end).map(ToString::to_string)
}

pub fn expand_range_to_full_lines(text: &str, range: &Range) -> Option<Range> {
    let start_line = range.start.line;
    let mut end_line = range.end.line;

    if range.end.character == 0 && end_line > start_line {
        end_line -= 1;
    }

    let end_line_text = line_text(text, end_line)?;

    Some(Range {
        start: Position {
            line: start_line,
            character: 0,
        },
        end: Position {
            line: end_line,
            character: end_line_text.encode_utf16().count() as u32,
        },
    })
}

fn line_text(text: &str, line: u32) -> Option<&str> {
    text.lines().nth(line as usize)
}

fn split_lines_preserving_endings(text: &str) -> Vec<&str> {
    if text.is_empty() {
        return Vec::new();
    }

    text.split_inclusive('\n').collect()
}

fn split_line_ending(line: &str) -> (&str, &str) {
    if let Some(content) = line.strip_suffix("\r\n") {
        (content, "\r\n")
    } else if let Some(content) = line.strip_suffix('\n') {
        (content, "\n")
    } else {
        (line, "")
    }
}

fn strip_list_marker(text: &str) -> &str {
    let trimmed = text.trim_start();

    if let Some(rest) = trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))
        .or_else(|| trimmed.strip_prefix("+ "))
        .or_else(|| trimmed.strip_prefix("-\t"))
        .or_else(|| trimmed.strip_prefix("*\t"))
        .or_else(|| trimmed.strip_prefix("+\t"))
    {
        return rest.trim_start();
    }

    strip_numbered_marker(trimmed).unwrap_or(trimmed)
}

fn strip_numbered_marker(text: &str) -> Option<&str> {
    let mut digits_end = 0;

    for character in text.chars() {
        if character.is_ascii_digit() {
            digits_end += character.len_utf8();
        } else {
            break;
        }
    }

    if digits_end == 0 {
        return None;
    }

    let suffix = text.get(digits_end..)?;
    let suffix = suffix
        .strip_prefix(". ")
        .or_else(|| suffix.strip_prefix(") "))
        .or_else(|| suffix.strip_prefix(".\t"))
        .or_else(|| suffix.strip_prefix(")\t"))?;

    Some(suffix.trim_start())
}

fn offset_at(text: &str, position: Position) -> Option<usize> {
    let mut line = 0_u32;
    let mut column = 0_u32;

    for (index, character) in text.char_indices() {
        if line == position.line && column == position.character {
            return Some(index);
        }

        if character == '\n' {
            line += 1;
            column = 0;
            continue;
        }

        column += character.len_utf16() as u32;
    }

    if line == position.line && column == position.character {
        Some(text.len())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{convert_selection_to_list, expand_range_to_full_lines, slice_range, ListKind};
    use tower_lsp::lsp_types::{Position, Range};

    #[test]
    fn converts_selection_to_unordered_list() {
        let converted = convert_selection_to_list("apples\nbananas", ListKind::Unordered).unwrap();

        assert_eq!(converted, "- apples\n- bananas");
    }

    #[test]
    fn converts_selection_to_numbered_list() {
        let converted = convert_selection_to_list("apples\nbananas", ListKind::Numbered).unwrap();

        assert_eq!(converted, "1. apples\n2. bananas");
    }

    #[test]
    fn preserves_indentation_and_blank_lines() {
        let converted = convert_selection_to_list("  apples\n\n    bananas\n", ListKind::Unordered).unwrap();

        assert_eq!(converted, "  - apples\n\n    - bananas\n");
    }

    #[test]
    fn normalizes_existing_markers() {
        let converted = convert_selection_to_list("- apples\n2. bananas\n+ carrots", ListKind::Numbered).unwrap();

        assert_eq!(converted, "1. apples\n2. bananas\n3. carrots");
    }

    #[test]
    fn ignores_selections_without_content() {
        assert!(convert_selection_to_list("\n  \n", ListKind::Unordered).is_none());
    }

    #[test]
    fn slices_multiline_ranges() {
        let text = "alpha\nbravo\ncharlie\n";
        let range = Range {
            start: Position {
                line: 0,
                character: 2,
            },
            end: Position {
                line: 1,
                character: 3,
            },
        };

        assert_eq!(slice_range(text, &range).unwrap(), "pha\nbra");
    }

    #[test]
    fn expands_partial_selection_to_full_touched_lines() {
        let text = "alpha\nbravo\ncharlie\n";
        let range = Range {
            start: Position {
                line: 0,
                character: 2,
            },
            end: Position {
                line: 1,
                character: 3,
            },
        };

        let expanded = expand_range_to_full_lines(text, &range).unwrap();

        assert_eq!(slice_range(text, &expanded).unwrap(), "alpha\nbravo");
    }

    #[test]
    fn does_not_expand_to_next_line_at_column_zero() {
        let text = "alpha\nbravo\ncharlie\n";
        let range = Range {
            start: Position {
                line: 0,
                character: 2,
            },
            end: Position {
                line: 1,
                character: 0,
            },
        };

        let expanded = expand_range_to_full_lines(text, &range).unwrap();

        assert_eq!(slice_range(text, &expanded).unwrap(), "alpha");
    }
}
