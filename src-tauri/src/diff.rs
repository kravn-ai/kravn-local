//! Compara dos versiones de un archivo para mostrarlas al costado del chat.

use serde::Serialize;
use similar::{ChangeTag, TextDiff};

/// Más que esto no se lee: se muestra el principio.
const MAX_LINES: usize = 4_000;
const MAX_SIZE: usize = 2 << 20;

#[derive(Debug, PartialEq, Serialize)]
pub struct Line {
    /// `+`, `-` o un espacio. `~`: lo que se saltea.
    pub kind: char,
    pub old: Option<usize>,
    pub new: Option<usize>,
    pub text: String,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct File {
    pub path: String,
    pub added: usize,
    pub removed: usize,
    pub lines: Vec<Line>,
    /// No es texto, o es demasiado grande.
    pub opaque: bool,
    pub cut: bool,
}

pub fn file(path: &str, before: &str, after: &str) -> File {
    let mut f = File { path: path.into(), added: 0, removed: 0, lines: vec![], opaque: false, cut: false };
    if before.len() + after.len() > MAX_SIZE || before.contains('\0') || after.contains('\0') {
        f.opaque = true;
        return f;
    }
    let diff = TextDiff::configure().timeout(std::time::Duration::from_secs(2)).diff_lines(before, after);
    for (n, group) in diff.grouped_ops(3).iter().enumerate() {
        if n > 0 {
            f.lines.push(Line { kind: '~', old: None, new: None, text: String::new() });
        }
        for change in group.iter().flat_map(|op| diff.iter_changes(op)) {
            let kind = match change.tag() {
                ChangeTag::Insert => '+',
                ChangeTag::Delete => '-',
                ChangeTag::Equal => ' ',
            };
            f.added += (kind == '+') as usize;
            f.removed += (kind == '-') as usize;
            f.lines.push(Line { kind, old: change.old_index().map(|i| i + 1), new: change.new_index().map(|i| i + 1), text: change.value().trim_end_matches(['\n', '\r']).into() });
        }
    }
    f.cut = f.lines.len() > MAX_LINES;
    f.lines.truncate(MAX_LINES);
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_what_changed_with_some_lines_around() {
        let before: String = (1..=30).map(|n| format!("{n}\n")).collect();
        let after = before.replace("\n5\n", "\ncinco\n").replace("\n25\n", "\n25\nñandú\n");
        let f = file("a", &before, &after);
        assert_eq!((f.added, f.removed, f.opaque), (2, 1, false));
        let marks: String = f.lines.iter().map(|l| l.kind).collect();
        assert_eq!(marks, "   -+   ~   +   ");
        let new = f.lines.iter().find(|l| l.text == "ñandú").unwrap();
        assert_eq!((new.old, new.new), (None, Some(26)));
    }

    #[test]
    fn a_new_file_is_all_added_and_a_binary_is_not_shown() {
        assert_eq!(file("a", "", "x\ny\n").added, 2);
        assert!(file("a", "", "\0").opaque && file("a", "", "\0").lines.is_empty());
    }
}
