//! Compare two JSON objects as collections of ordered vector sections.
//!
//! A section may grow at the end. Other members are informational. Row indexes
//! are zero-based. Equality is [`serde_json::Value`] equality, including its
//! number representation: `1` and `1.0` differ, and decimals are equal when
//! they are the same double. A whole number beyond 64 bits is refused, since
//! it would be rounded and a changed one could look equal. When an object
//! repeats a member name, the last one counts. The byte limit applies to each
//! input, not to the parsed values, working memory or report.

use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::{self, Display, Formatter};
use std::hash::{BuildHasherDefault, DefaultHasher};
use std::num::IntErrorKind;

#[cfg(target_arch = "wasm32")]
mod guest;

const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_DEPTH: usize = 64;

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Verdict {
    OnlyAdds,
    NotOnlyAdds,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Present,
    New,
    Gone,
    NoLongerArray,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Change {
    Moved,
    Changed,
    Removed,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Row {
    pub index: usize,
    pub change: Change,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Section {
    pub status: Status,
    pub before: usize,
    pub after: usize,
    pub added: usize,
    pub differences: Vec<Row>,
}

/// Serialize with serde for JSON, or use [`Display`] for plain text.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Report {
    pub verdict: Verdict,
    pub sections: BTreeMap<String, Section>,
    pub plain_changes: Vec<String>,
}

/// Whether the number at the start of `text` is a whole number that neither
/// `i64` nor `u64` holds. Anything that is not a whole number is for serde.
fn beyond_64_bits(text: &str) -> bool {
    let end = text
        .find(|c: char| !matches!(c, '0'..='9' | '-' | '+' | '.' | 'e' | 'E'))
        .unwrap_or(text.len());
    let number = &text[..end];
    let parsed = if number.starts_with('-') {
        number.parse::<i64>().map(|_| ())
    } else {
        number.parse::<u64>().map(|_| ())
    };
    parsed.is_err_and(|error| {
        matches!(
            error.kind(),
            IntErrorKind::PosOverflow | IntErrorKind::NegOverflow
        )
    })
}

/// Refuse excessive nesting without giving a recursive parser the input.
/// Count the outer object. JSON syntax and string decoding belong to serde.
fn parse(file: &str, text: &str) -> Result<Map<String, Value>, String> {
    if text.len() > MAX_BYTES {
        return Err(format!(
            "Reduce the {file} file to 8 MiB or less because it exceeds the limit at byte {}.",
            MAX_BYTES + 1
        ));
    }
    let mut depth = 0usize;
    let mut in_number = false;
    let mut bytes = text.bytes().enumerate();
    while let Some((offset, byte)) = bytes.next() {
        let starts_number = !in_number && matches!(byte, b'-' | b'0'..=b'9');
        in_number = matches!(byte, b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E');
        if starts_number && beyond_64_bits(&text[offset..]) {
            return Err(format!(
                "Use a whole number that fits in 64 bits in the {file} file at byte {}, because a larger one cannot be compared exactly.",
                offset + 1
            ));
        }
        match byte {
            b'"' => {
                while let Some((_, byte)) = bytes.next() {
                    match byte {
                        b'\\' => {
                            bytes.next();
                        }
                        b'"' => break,
                        _ => {}
                    }
                }
            }
            b'{' | b'[' => {
                depth += 1;
                if depth > MAX_DEPTH {
                    return Err(format!(
                        "Reduce nesting in the {file} file at byte {} to at most 64 levels.",
                        offset + 1
                    ));
                }
            }
            b'}' | b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }

    match serde_json::from_str(text).map_err(|error| {
        format!(
            "Fix the invalid JSON in the {file} file at line {}, column {}.",
            error.line(),
            error.column().max(1)
        )
    })? {
        Value::Object(object) => Ok(object),
        _ => {
            let start = text.len() - text.trim_start().len() + 1;
            Err(format!(
                "Use a JSON object at the top of the {file} file at byte {start}."
            ))
        }
    }
}

fn compare_rows(before: &[Value], after: &[Value], status: Status) -> Section {
    // Appends (including new sections) need no index of the added rows.
    if after.starts_with(before) {
        return Section {
            status,
            before: before.len(),
            after: after.len(),
            added: after.len() - before.len(),
            differences: Vec::new(),
        };
    }

    // Keep all exact positions first. Then reserve one destination per move
    // before deciding whether an unmatched old row has a replacement.
    let mut available = HashMap::<&Value, Vec<usize>, BuildHasherDefault<DefaultHasher>>::default();
    for (index, row) in after.iter().enumerate().rev() {
        if before.get(index) != Some(row) {
            available.entry(row).or_default().push(index);
        }
    }
    let mut occupied = vec![false; after.len()];
    let mut differences = Vec::new();
    for (index, row) in before.iter().enumerate() {
        if after.get(index) == Some(row) {
            occupied[index] = true;
            continue;
        }
        let change = if let Some(to) = available.get_mut(row).and_then(Vec::pop) {
            occupied[to] = true;
            Change::Moved
        } else {
            Change::Removed
        };
        differences.push(Row { index, change });
    }
    for row in &mut differences {
        if row.change == Change::Removed && occupied.get(row.index) == Some(&false) {
            row.change = Change::Changed;
            occupied[row.index] = true;
        }
    }
    Section {
        status,
        before: before.len(),
        after: after.len(),
        added: occupied.iter().filter(|&&taken| !taken).count(),
        differences,
    }
}

/// Compare two files, returning a refusal naming the first invalid input.
/// New, missing and modified plain members are listed by name. A transition
/// between an array and a plain member is recorded as a section transition.
///
/// Equal rows keep their positions first, then match in index order across
/// the remaining positions. An unmatched old row is changed if an unmatched
/// new row occupies its index, otherwise removed. Remaining new rows count
/// as additions, including insertions that displaced old rows.
pub fn check(before: &str, after: &str) -> Result<Report, String> {
    let before = parse("before", before)?;
    let after = parse("after", after)?;
    let mut report = Report {
        verdict: Verdict::OnlyAdds,
        sections: BTreeMap::new(),
        plain_changes: Vec::new(),
    };
    for name in before.keys().chain(after.keys()).collect::<BTreeSet<_>>() {
        let section = match (before.get(name), after.get(name)) {
            (Some(Value::Array(old)), Some(Value::Array(new))) => {
                compare_rows(old, new, Status::Present)
            }
            (Some(Value::Array(old)), other) => compare_rows(
                old,
                &[],
                if other.is_none() {
                    Status::Gone
                } else {
                    Status::NoLongerArray
                },
            ),
            (_, Some(Value::Array(new))) => compare_rows(&[], new, Status::New),
            (old, new) => {
                if old != new {
                    report.plain_changes.push(name.clone());
                }
                continue;
            }
        };
        if matches!(section.status, Status::Gone | Status::NoLongerArray)
            || !section.differences.is_empty()
        {
            report.verdict = Verdict::NotOnlyAdds;
        }
        report.sections.insert(name.clone(), section);
    }
    Ok(report)
}

impl Display for Report {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "{}",
            match self.verdict {
                Verdict::OnlyAdds => "Only additions to vector sections.",
                Verdict::NotOnlyAdds => "Vector sections contain changes beyond additions.",
            }
        )?;
        for (name, section) in &self.sections {
            let status = match section.status {
                Status::Present => "is present",
                Status::New => "is new",
                Status::Gone => "was removed",
                Status::NoLongerArray => "is no longer an array",
            };
            writeln!(
                f,
                "Section {name:?} {status}. Rows before {}, after {}, added {}.",
                section.before, section.after, section.added
            )?;
            for row in &section.differences {
                let description = match row.change {
                    Change::Moved => "moved",
                    Change::Changed => "changed",
                    Change::Removed => "was removed",
                };
                writeln!(f, "The row at index {} {description}.", row.index)?;
            }
        }
        for name in &self.plain_changes {
            writeln!(f, "Plain member {name:?} changed.")?;
        }
        Ok(())
    }
}
