//! A model's turn, the form of one tool call, and the kernel's answer to it.

use crate::name::{ArgumentKey, Name};
use crate::parse::{bounded, invalid, limit, plain, Object, Refusal as ParseRefusal};
use crate::text::{ModelText, ReadText, RefusalText};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::{self, Formatter};

/// A kernel verb a tool call may ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum Verb {
    /// Read a name.
    Source,
    /// Write to a name.
    Sink,
    /// Delete a name.
    Delete,
    /// Read what a name says of itself.
    Meta,
}

/// The number a model gives a call in its turn, so an answer can be matched to it.
pub type CallId = u32;

/// One tool call: a verb on a name, with arguments. The guest issues it to the kernel as one
/// request, under the run's grant, whatever the tool list said.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Object<CallData>")]
#[non_exhaustive]
pub struct ToolCall {
    /// Its number in the turn.
    pub id: CallId,
    /// The verb.
    pub verb: Verb,
    /// The name.
    pub name: Name,
    /// Its arguments, at most [`limit::ARGUMENTS`], each key once. A model wrote both keys and
    /// values.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub arguments: BTreeMap<ArgumentKey, ModelText>,
    /// What a [`Verb::Sink`] writes, and only a sink. A model wrote it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<ModelText>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CallData {
    id: CallId,
    verb: Verb,
    name: Name,
    #[serde(default, deserialize_with = "arguments")]
    arguments: BTreeMap<ArgumentKey, ModelText>,
    #[serde(default)]
    body: Option<ModelText>,
}

const TOO_MANY_ARGUMENTS: &str = "give a tool call at most 64 arguments.";

/// An object of arguments, refusing a repeated key and the 65th argument as it comes.
fn arguments<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<BTreeMap<ArgumentKey, ModelText>, D::Error> {
    struct Visit;
    impl<'de> serde::de::Visitor<'de> for Visit {
        type Value = BTreeMap<ArgumentKey, ModelText>;
        fn expecting(&self, f: &mut Formatter<'_>) -> fmt::Result {
            f.write_str("an object of arguments")
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(
            self,
            mut map: A,
        ) -> Result<Self::Value, A::Error> {
            let mut arguments = BTreeMap::new();
            while let Some(key) = map.next_key::<ArgumentKey>()? {
                if arguments.contains_key(&key) {
                    return Err(serde::de::Error::custom(invalid(
                        "give each argument key once.",
                    )));
                }
                if arguments.len() == limit::ARGUMENTS {
                    return Err(serde::de::Error::custom(invalid(TOO_MANY_ARGUMENTS)));
                }
                arguments.insert(key, map.next_value()?);
            }
            Ok(arguments)
        }
    }
    d.deserialize_map(Visit)
}

impl TryFrom<Object<CallData>> for ToolCall {
    type Error = String;
    fn try_from(Object(data): Object<CallData>) -> Result<Self, String> {
        let call = ToolCall {
            id: data.id,
            verb: data.verb,
            name: data.name,
            arguments: data.arguments,
            body: data.body,
        };
        call.check().map_err(invalid)?;
        Ok(call)
    }
}

impl ToolCall {
    /// A tool call, checked as [`ToolCall::parse`] checks a parsed one: at most
    /// [`limit::ARGUMENTS`] arguments, and a body on a sink call and on no other.
    pub fn new(
        id: CallId,
        verb: Verb,
        name: Name,
        arguments: BTreeMap<ArgumentKey, ModelText>,
        body: Option<ModelText>,
    ) -> Result<Self, ParseRefusal> {
        let call = ToolCall {
            id,
            verb,
            name,
            arguments,
            body,
        };
        call.check().map_err(|reason| ParseRefusal::Invalid {
            what: "tool call",
            reason: reason.to_owned(),
        })?;
        Ok(call)
    }

    fn check(&self) -> Result<(), &'static str> {
        if self.arguments.len() > limit::ARGUMENTS {
            return Err(TOO_MANY_ARGUMENTS);
        }
        if self.body.is_some() != (self.verb == Verb::Sink) {
            return Err("give a body to a sink call and to no other.");
        }
        Ok(())
    }

    /// Parse one tool call, refusing one over [`limit::CALL_BYTES`] or [`limit::DEPTH`] before it
    /// is parsed.
    pub fn parse(text: &str) -> Result<ToolCall, ParseRefusal> {
        bounded("tool call", text, limit::CALL_BYTES)
    }
}

/// What a model answers in one step: tool calls to make, or that it is done.
///
/// In JSON it is `{"calls":[…]}` or `{"done":"…"}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum Turn {
    /// Make these calls, 1 to [`limit::CALLS_PER_TURN`] of them, each id once. Build it with
    /// [`Turn::calls`], which checks that.
    Calls(Vec<ToolCall>),
    /// Stop. The text is the model's closing words, which the guest may write to an output.
    Done(ModelText),
}

const CALLS: &str = "give a turn 1 to 64 calls, each with its own id.";

/// The calls of a turn, checked as they are read.
struct CallList(Vec<ToolCall>);

impl<'de> Deserialize<'de> for CallList {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let calls = Vec::<ToolCall>::deserialize(d)?;
        if !calls_fit(&calls) {
            return Err(serde::de::Error::custom(invalid(CALLS)));
        }
        Ok(CallList(calls))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum TurnKey {
    Calls,
    Done,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum OutcomeKey {
    Answered,
    Refused,
}

/// Deserialize an enum from an object of exactly one member, its variant's name and value,
/// refusing a second member at its key so the place given is the extra member's. serde's own
/// enum reading gives the place after the first value instead.
macro_rules! one_member {
    ($type:ty, $key:ident, $expecting:literal, $($variant:ident => $read:expr),*) => {
        impl<'de> Deserialize<'de> for $type {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                struct Visit;
                impl<'de> serde::de::Visitor<'de> for Visit {
                    type Value = $type;
                    fn expecting(&self, f: &mut Formatter<'_>) -> fmt::Result {
                        f.write_str($expecting)
                    }
                    fn visit_map<A: serde::de::MapAccess<'de>>(
                        self,
                        mut map: A,
                    ) -> Result<$type, A::Error> {
                        let value = match map.next_key::<$key>()? {
                            $(Some($key::$variant) => ($read)(&mut map)?,)*
                            None => return Err(serde::de::Error::invalid_length(0, &self)),
                        };
                        if map.next_key::<serde::de::IgnoredAny>()?.is_some() {
                            return Err(serde::de::Error::custom("a second member"));
                        }
                        Ok(value)
                    }
                }
                d.deserialize_map(Visit)
            }
        }
    };
}

one_member!(Turn, TurnKey, "an object with one member, calls or done",
    Calls => |map: &mut A| map.next_value::<CallList>().map(|calls| Turn::Calls(calls.0)),
    Done => |map: &mut A| map.next_value().map(Turn::Done));

one_member!(Outcome, OutcomeKey, "an object with one member, answered or refused",
    Answered => |map: &mut A| map.next_value().map(Outcome::Answered),
    Refused => |map: &mut A| map.next_value().map(Outcome::Refused));

fn calls_fit(calls: &[ToolCall]) -> bool {
    let ids: std::collections::BTreeSet<_> = calls.iter().map(|call| call.id).collect();
    !calls.is_empty() && calls.len() <= limit::CALLS_PER_TURN && ids.len() == calls.len()
}

/// The calls of a turn as the input wrote them, to measure each.
#[derive(Deserialize)]
struct RawCalls<'a> {
    #[serde(borrow)]
    calls: Vec<&'a serde_json::value::RawValue>,
}

impl Turn {
    /// A turn of calls, refusing one with no call, more than [`limit::CALLS_PER_TURN`], or an id
    /// twice.
    pub fn calls(calls: Vec<ToolCall>) -> Result<Turn, ParseRefusal> {
        if !calls_fit(&calls) {
            return Err(ParseRefusal::Invalid {
                what: "model's turn",
                reason: CALLS.to_owned(),
            });
        }
        Ok(Turn::Calls(calls))
    }

    /// A turn that ends the run with the model's closing words.
    pub fn done(text: ModelText) -> Turn {
        Turn::Done(text)
    }

    /// Parse a model's turn, refusing one over [`limit::TURN_BYTES`] or [`limit::DEPTH`] before
    /// it is parsed, and one with a call over [`limit::CALL_BYTES`] as [`ToolCall::parse`]
    /// would.
    ///
    /// What this does not cover: a turn read through `Deserialize` alone, from another parser,
    /// is not measured call by call. Only this function sees the input's bytes.
    pub fn parse(text: &str) -> Result<Turn, ParseRefusal> {
        let turn = bounded("model's turn", text, limit::TURN_BYTES)?;
        if let Turn::Calls(_) = turn {
            let raw: RawCalls<'_> =
                serde_json::from_str(text).map_err(|_| ParseRefusal::Invalid {
                    what: "model's turn",
                    reason: CALLS.to_owned(),
                })?;
            if raw
                .calls
                .iter()
                .any(|call| call.get().len() > limit::CALL_BYTES)
            {
                return Err(ParseRefusal::TooLarge {
                    what: "tool call",
                    limit: limit::CALL_BYTES,
                });
            }
        }
        Ok(turn)
    }
}

/// The kernel's refusal of a call, in the kernel's words.
///
/// The guest copies it from the kernel's structured denial; it never writes one itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Object<RefusalData>")]
#[non_exhaustive]
pub struct Refusal {
    /// The error's class, as the kernel names it: 1 to 128 printable ASCII characters.
    pub class: String,
    /// The kernel's sentence, 1 to [`limit::REFUSAL_TEXT_BYTES`] bytes. It is data.
    pub text: RefusalText,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RefusalData {
    class: String,
    text: RefusalText,
}

const REFUSAL: &str =
    "give a refusal a class of 1 to 128 printable ASCII characters, and text of 1 to 4096 bytes.";

impl TryFrom<Object<RefusalData>> for Refusal {
    type Error = String;
    fn try_from(Object(data): Object<RefusalData>) -> Result<Self, String> {
        Refusal::new(data.class, data.text).map_err(|_| invalid(REFUSAL))
    }
}

impl Refusal {
    /// The kernel's refusal, as it classed and worded it.
    pub fn new(class: impl Into<String>, text: RefusalText) -> Result<Self, ParseRefusal> {
        let class = class.into();
        if !plain(&class) || !(1..=limit::REFUSAL_TEXT_BYTES).contains(&text.as_str().len()) {
            return Err(ParseRefusal::Invalid {
                what: "tool answer",
                reason: REFUSAL.to_owned(),
            });
        }
        Ok(Refusal { class, text })
    }
}

/// What came of one call.
///
/// In JSON it is `{"answered":{…}}` or `{"refused":{…}}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum Outcome {
    /// The kernel answered. What it answered is data read from the name.
    Answered(ReadText),
    /// The kernel refused.
    Refused(Refusal),
}

/// The answer to one tool call, fed back to the model.
///
/// What this does not cover: a binary answer. The host gives the guest text, or a refusal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Object<AnswerData>")]
#[non_exhaustive]
pub struct ToolAnswer {
    /// The call it answers.
    pub id: CallId,
    /// What came of it.
    pub outcome: Outcome,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AnswerData {
    id: CallId,
    outcome: Outcome,
}

impl TryFrom<Object<AnswerData>> for ToolAnswer {
    type Error = String;
    fn try_from(Object(data): Object<AnswerData>) -> Result<Self, String> {
        Ok(ToolAnswer::new(data.id, data.outcome))
    }
}

impl ToolAnswer {
    /// The answer to call `id`.
    pub fn new(id: CallId, outcome: Outcome) -> Self {
        ToolAnswer { id, outcome }
    }

    /// Parse an answer, refusing one over [`limit::ANSWER_BYTES`] or [`limit::DEPTH`] before it
    /// is parsed. Any answer whose text is within [`limit::MAX_ANSWER_BYTES`] fits.
    pub fn parse(text: &str) -> Result<ToolAnswer, ParseRefusal> {
        bounded("tool answer", text, limit::ANSWER_BYTES)
    }
}
