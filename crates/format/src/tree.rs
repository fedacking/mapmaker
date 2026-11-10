//! Parsing stage 1: text to a tree of lines, by indentation. Knows nothing
//! about keywords. Comments and blank lines are dropped, each line is split
//! into words, and `|` rows are attached to the line above them.

use crate::Diagnostic;

#[derive(Clone, Debug, PartialEq)]
pub enum Word<'src> {
    Bare(&'src str),
    Quoted(String),
}

#[derive(Debug)]
pub struct Line<'src> {
    pub number: usize,
    /// Never empty.
    pub words: Vec<Word<'src>>,
    /// `|` rows indented under this line, without the `|`.
    pub rows: Vec<&'src str>,
    pub children: Vec<Line<'src>>,
}

/// A line before nesting: its indentation and contents.
struct Flat<'src> {
    indent: usize,
    line: Line<'src>,
}

pub fn build(source: &str) -> Result<Vec<Line<'_>>, Vec<Diagnostic>> {
    let mut diagnostics = Vec::new();
    let mut flat: Vec<Flat> = Vec::new();
    for (number, text) in (1..).zip(source.lines()) {
        if let Err(diagnostic) = add_line(&mut flat, number, text) {
            diagnostics.push(diagnostic);
        }
    }
    let mut lines = flat.into_iter().peekable();
    let tree = nest(&mut lines, &mut diagnostics);
    if diagnostics.is_empty() {
        Ok(tree)
    } else {
        Err(diagnostics)
    }
}

fn add_line<'src>(
    flat: &mut Vec<Flat<'src>>,
    number: usize,
    text: &'src str,
) -> Result<(), Diagnostic> {
    let content = text.trim_start_matches(' ');
    let indent = text.len() - content.len();
    if content.starts_with('\t') {
        return Err(Diagnostic::new(number, "indent with spaces, not tabs"));
    }
    if let Some(row) = content.strip_prefix('|') {
        // The nearest line above that is less indented, as for any child line.
        let parent = flat
            .iter_mut()
            .rev()
            .find(|parent| parent.indent < indent)
            .ok_or_else(|| {
                Diagnostic::new(
                    number,
                    "a `|` row must be indented under a `room ... cells X,Y` line",
                )
            })?;
        parent.line.rows.push(row.trim_end());
        return Ok(());
    }
    let words = split_words(content).map_err(|message| Diagnostic::new(number, message))?;
    if !words.is_empty() {
        flat.push(Flat {
            indent,
            line: Line {
                number,
                words,
                rows: Vec::new(),
                children: Vec::new(),
            },
        });
    }
    Ok(())
}

/// Gathers consecutive lines at the first line's indentation, with deeper
/// lines nested under them, stopping at a shallower line.
fn nest<'src>(
    lines: &mut std::iter::Peekable<impl Iterator<Item = Flat<'src>>>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<Line<'src>> {
    let Some(level) = lines.peek().map(|first| first.indent) else {
        return Vec::new();
    };
    let mut siblings = Vec::new();
    while let Some(next) = lines.next_if(|next| next.indent >= level) {
        if next.indent > level {
            // Deeper than this level but shallower than the line before it.
            diagnostics.push(Diagnostic::new(
                next.line.number,
                "indentation doesn't line up with any line above",
            ));
            continue;
        }
        let mut line = next.line;
        if lines.peek().is_some_and(|child| child.indent > level) {
            line.children = nest(lines, diagnostics);
        }
        siblings.push(line);
    }
    siblings
}

/// Splits on spaces, keeping quoted text together and stopping at a `#`
/// that starts a word.
fn split_words(text: &str) -> Result<Vec<Word<'_>>, String> {
    let mut words = Vec::new();
    let mut rest = text.trim_start();
    while !rest.is_empty() && !rest.starts_with('#') {
        if let Some(after_quote) = rest.strip_prefix('"') {
            let (quoted, remaining) = read_quoted(after_quote)?;
            words.push(Word::Quoted(quoted));
            rest = remaining;
        } else {
            let end = rest.find([' ', '"']).unwrap_or(rest.len());
            words.push(Word::Bare(&rest[..end]));
            rest = &rest[end..];
        }
        rest = rest.trim_start();
    }
    Ok(words)
}

/// Reads up to the closing quote. `\"` is a quote, `\\` a backslash, `\n` a line break.
fn read_quoted(text: &str) -> Result<(String, &str), String> {
    let mut quoted = String::new();
    let mut chars = text.char_indices();
    while let Some((index, char)) = chars.next() {
        match char {
            '"' => return Ok((quoted, &text[index + 1..])),
            '\\' => match chars.next() {
                Some((_, 'n')) => quoted.push('\n'),
                Some((_, escaped @ ('"' | '\\'))) => quoted.push(escaped),
                _ => return Err("unknown escape; use \\\", \\\\ or \\n".into()),
            },
            other => quoted.push(other),
        }
    }
    Err("missing closing quote".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nests_by_indentation_and_attaches_rows() {
        let source = "room 1 \"A\" cells 0,0  # comment\n  note \"N\"\n  |..#\n  pillar 1,1\n  phase \"P\"\n    token G 0,0\nroom 2 \"B\" 5,5 2x2\n";
        let tree = build(source).unwrap();
        assert_eq!(tree.len(), 2);
        assert_eq!(tree[0].words.len(), 5);
        assert_eq!(tree[0].rows, ["..#"]);
        assert_eq!(tree[0].children.len(), 3);
        assert_eq!(tree[0].children[2].children[0].number, 6);
        assert_eq!(tree[0].words[2], Word::Quoted("A".into()));
    }

    #[test]
    fn rejects_bad_indentation() {
        let errors = build("room 1 \"A\" 0,0\n    pillar 1,1\n  pillar 2,2\n").unwrap_err();
        assert_eq!(errors[0].line, 3);
        assert!(build("room 1 \"A\" 0,0\n\tpillar 1,1\n").is_err());
        assert!(build("note \"open\n").is_err());
    }
}
