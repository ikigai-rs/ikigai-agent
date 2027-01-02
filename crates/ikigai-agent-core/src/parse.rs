//! The bounded parse every `parse` function goes through.

use serde::de::DeserializeOwned;
use std::fmt::{self, Display, Formatter};

/// The limits of each `parse`, and the hard maximums a task cannot raise.
pub mod limit {
    /// The largest task, in bytes.
    pub const TASK_BYTES: usize = 1024 * 1024;
    /// The largest model turn, in bytes.
    pub const TURN_BYTES: usize = 256 * 1024;
    /// The largest single tool call, in bytes.
    pub const CALL_BYTES: usize = 64 * 1024;
    /// The largest tool answer, in bytes.
    ///
    /// The promise is [`MAX_ANSWER_BYTES`] of text: any answer whose text is within it parses.
    /// JSON writes a control character such as U+0001 as six bytes (`\u0001`), so this is six
    /// times the text ceiling, plus room for the name (each of its bytes at most two when
    /// escaped), the refusal fields and the framing.
    pub const ANSWER_BYTES: usize = 6 * MAX_ANSWER_BYTES as usize + 16 * 1024;
    /// The deepest nesting of any input, counting the outer object.
    pub const DEPTH: usize = 8;
    /// The most tool calls in one turn.
    pub const CALLS_PER_TURN: usize = 64;
    /// The most arguments in one tool call.
    pub const ARGUMENTS: usize = 64;
    /// The most tools, or outputs, a task may list.
    pub const NAMES: usize = 256;
    /// The step ceiling no task can raise: model asks and tool calls together.
    pub const MAX_STEPS: u32 = 1024;
    /// The ceiling no task can raise on one answer the guest keeps, in bytes.
    pub const MAX_ANSWER_BYTES: u32 = 1024 * 1024;
    /// The longest name, in bytes.
    pub const NAME_BYTES: usize = 2048;
    /// The longest argument key, in bytes.
    pub const ARGUMENT_KEY_BYTES: usize = 64;
    /// The longest text of a kernel's refusal, in bytes.
    pub const REFUSAL_TEXT_BYTES: usize = 4096;
    /// The longest run id, in bytes.
    pub const RUN_ID_BYTES: usize = 128;
}

/// Why an input was refused. Its sentence names the problem and what to do, and never repeats
/// the input's text.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refusal {
    /// The input is longer than `limit` bytes.
    TooLarge { what: &'static str, limit: usize },
    /// The input nests deeper than `limit` levels at one-based byte `at`.
    TooDeep {
        what: &'static str,
        limit: usize,
        at: usize,
    },
    /// The input is not JSON of the expected form at a one-based line and column.
    Malformed {
        what: &'static str,
        line: usize,
        column: usize,
    },
    /// The input is JSON of the right shape with a value this crate refuses.
    Invalid { what: &'static str, reason: String },
}

impl Display for Refusal {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::TooLarge { what, limit } => write!(
                f,
                "Shorten the {what} to {limit} bytes or less, because it is longer than that."
            ),
            Refusal::TooDeep { what, limit, at } => write!(
                f,
                "Reduce nesting in the {what} at byte {at} to at most {limit} levels."
            ),
            Refusal::Malformed { what, line, column } => write!(
                f,
                "Fix the {what} at line {line}, column {column}, which is not JSON of the expected form."
            ),
            Refusal::Invalid { what, reason } => write!(f, "In the {what}, {reason}"),
        }
    }
}

impl std::error::Error for Refusal {}

/// Check the size and the depth of `text`, then hand it to serde_json.
pub(crate) fn bounded<T: DeserializeOwned>(
    what: &'static str,
    text: &str,
    max_bytes: usize,
) -> Result<T, Refusal> {
    if text.len() > max_bytes {
        return Err(Refusal::TooLarge {
            what,
            limit: max_bytes,
        });
    }
    let mut depth = 0usize;
    let mut bytes = text.bytes().enumerate();
    while let Some((offset, byte)) = bytes.next() {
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
                if depth > limit::DEPTH {
                    return Err(Refusal::TooDeep {
                        what,
                        limit: limit::DEPTH,
                        at: offset + 1,
                    });
                }
            }
            b'}' | b']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    serde_json::from_str(text).map_err(|error| {
        // A value refused by a check in this crate carries its own clause, which quotes no
        // input. Every other serde message may quote the input, so only its place is kept.
        let message = error.to_string();
        match message.strip_prefix(INVALID) {
            Some(rest) => Refusal::Invalid {
                what,
                reason: rest
                    .rsplit_once(" at line ")
                    .map_or(rest, |(reason, _)| reason)
                    .to_owned(),
            },
            None => Refusal::Malformed {
                what,
                line: error.line(),
                column: error.column().max(1),
            },
        }
    })
}

/// The mark on a refusal this crate wrote, so it can be told from a serde message.
pub(crate) const INVALID: &str = "ikigai-agent-core: ";

/// A refusal from a check below, marked as this crate's own clause.
pub(crate) fn invalid(clause: &str) -> String {
    format!("{INVALID}{clause}")
}

/// Deserialize a type from a string through its `TryFrom<String>`, with the refusal marked as
/// this crate's own clause so the bounded parse can keep it.
macro_rules! deserialize_checked {
    ($type:ty, $clause:expr) => {
        impl<'de> serde::Deserialize<'de> for $type {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let text = <String as serde::Deserialize>::deserialize(d)?;
                <$type>::try_from(text).map_err(|error| {
                    <D::Error as serde::de::Error>::custom($crate::parse::invalid(($clause)(error)))
                })
            }
        }
    };
}
pub(crate) use deserialize_checked;

/// A JSON object and only an object: serde's derived structs also take an array of their
/// fields in order, which would give one value two forms. This refuses the array.
pub(crate) struct Object<T>(pub(crate) T);

impl<'de, T: serde::Deserialize<'de>> serde::Deserialize<'de> for Object<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Visit<T>(std::marker::PhantomData<T>);
        impl<'de, T: serde::Deserialize<'de>> serde::de::Visitor<'de> for Visit<T> {
            type Value = T;
            fn expecting(&self, f: &mut Formatter<'_>) -> fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, map: A) -> Result<T, A::Error> {
                T::deserialize(serde::de::value::MapAccessDeserializer::new(map))
            }
        }
        d.deserialize_map(Visit(std::marker::PhantomData))
            .map(Object)
    }
}

/// Whether `text` is 1 to 128 bytes of printable ASCII with no space.
pub(crate) fn plain(text: &str) -> bool {
    (1..=128).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_graphic())
}
