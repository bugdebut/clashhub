//! A small unified diff.
//!
//! The geo settings of a configuration and the ones of the machine are two
//! short texts, so the difference between them is worked out here and handed
//! to the diff component as a patch.

/// How many unchanged lines the diff shows around a change.
const CONTEXT: usize = 3;

/// One line of the difference.
#[derive(Clone, Debug)]
struct Row {
    /// The text of the line.
    text: String,
    /// The line number on the old side, when the line has one.
    old: Option<usize>,
    /// The line number on the new side, when the line has one.
    new: Option<usize>,
    /// Whether the line is part of a change.
    changed: bool,
}

/// A group of lines the diff shows as one hunk.
struct Hunk {
    /// The header of the hunk.
    header: String,
    /// The lines of the hunk, with their prefix.
    lines: Vec<String>,
}

/// A unified diff between two texts.
///
/// The patch is the format the diff component reads: the two files and the
/// hunks between them.
pub fn unified_diff(old: &str, new: &str, old_name: &str, new_name: &str) -> String {
    let old_lines: Vec<&str> = old.lines().collect();
    let new_lines: Vec<&str> = new.lines().collect();
    let rows = diff_rows(&old_lines, &new_lines);
    let mut patch = format!("--- {old_name}\n+++ {new_name}\n");
    for hunk in hunks(&rows) {
        patch.push_str(&hunk.header);
        for line in hunk.lines {
            patch.push_str(&line);
            patch.push('\n');
        }
    }
    patch
}

/// The lines of the difference, in the order they appear.
fn diff_rows(old: &[&str], new: &[&str]) -> Vec<Row> {
    // The longest common subsequence of the two texts.
    let mut table = vec![vec![0usize; new.len() + 1]; old.len() + 1];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            table[i][j] = if old[i] == new[j] {
                table[i + 1][j + 1] + 1
            } else {
                table[i + 1][j].max(table[i][j + 1])
            };
        }
    }

    let mut rows = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < old.len() && j < new.len() {
        if old[i] == new[j] {
            rows.push(Row {
                text: old[i].to_string(),
                old: Some(i + 1),
                new: Some(j + 1),
                changed: false,
            });
            i += 1;
            j += 1;
        } else if table[i + 1][j] >= table[i][j + 1] {
            rows.push(Row {
                text: old[i].to_string(),
                old: Some(i + 1),
                new: None,
                changed: true,
            });
            i += 1;
        } else {
            rows.push(Row {
                text: new[j].to_string(),
                old: None,
                new: Some(j + 1),
                changed: true,
            });
            j += 1;
        }
    }
    while i < old.len() {
        rows.push(Row {
            text: old[i].to_string(),
            old: Some(i + 1),
            new: None,
            changed: true,
        });
        i += 1;
    }
    while j < new.len() {
        rows.push(Row {
            text: new[j].to_string(),
            old: None,
            new: Some(j + 1),
            changed: true,
        });
        j += 1;
    }
    rows
}

/// The hunks of the difference: every change with a little context around it.
fn hunks(rows: &[Row]) -> Vec<Hunk> {
    let changed: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row.changed)
        .map(|(index, _)| index)
        .collect();
    if changed.is_empty() {
        return Vec::new();
    }

    // The ranges of rows the hunks cover.
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for index in changed {
        let start = index.saturating_sub(CONTEXT);
        let end = (index + CONTEXT).min(rows.len().saturating_sub(1));
        match ranges.last_mut() {
            Some(last) if start <= last.1 + 1 => last.1 = last.1.max(end),
            _ => ranges.push((start, end)),
        }
    }

    ranges
        .into_iter()
        .map(|(start, end)| {
            let slice = &rows[start..=end];
            let old_start = slice.iter().find_map(|row| row.old).unwrap_or_else(|| {
                slice
                    .iter()
                    .filter_map(|row| row.old)
                    .next_back()
                    .unwrap_or(0)
            });
            let new_start = slice.iter().find_map(|row| row.new).unwrap_or_else(|| {
                slice
                    .iter()
                    .filter_map(|row| row.new)
                    .next_back()
                    .unwrap_or(0)
            });
            let old_count = slice.iter().filter(|row| row.old.is_some()).count();
            let new_count = slice.iter().filter(|row| row.new.is_some()).count();
            let lines = slice
                .iter()
                .map(|row| {
                    let prefix = match (row.old.is_some(), row.new.is_some()) {
                        (true, true) => ' ',
                        (true, false) => '-',
                        (false, true) => '+',
                        (false, false) => ' ',
                    };
                    format!("{prefix}{}", row.text)
                })
                .collect();
            Hunk {
                header: format!("@@ -{old_start},{old_count} +{new_start},{new_count} @@\n"),
                lines,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_texts_have_no_hunk() {
        let patch = unified_diff("a\nb\n", "a\nb\n", "old", "new");
        assert!(!patch.contains("@@"), "{patch}");
    }

    #[test]
    fn a_changed_line_shows_as_a_hunk() {
        let patch = unified_diff("a\nb\nc\n", "a\nx\nc\n", "old", "new");
        assert!(patch.contains("--- old"), "{patch}");
        assert!(patch.contains("+++ new"), "{patch}");
        assert!(patch.contains("-b"), "{patch}");
        assert!(patch.contains("+x"), "{patch}");
        assert!(patch.contains(" a"), "{patch}");
    }

    #[test]
    fn the_hunk_header_counts_the_lines() {
        let patch = unified_diff("a\nb\nc\n", "a\nx\nc\n", "old", "new");
        assert!(patch.contains("@@ -1,3 +1,3 @@"), "{patch}");
    }

    #[test]
    fn an_added_line_counts_on_one_side_only() {
        let patch = unified_diff("a\n", "a\nb\n", "old", "new");
        assert!(patch.contains("+b"), "{patch}");
        assert!(patch.contains("-"), "{patch}");
    }
}
