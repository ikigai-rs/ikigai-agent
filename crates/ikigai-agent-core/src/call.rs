//! A model's turn, the form of one tool call, and the kernel's answer to it.

use crate::name::Name;
use crate::parse::{bounded, invalid, limit, Refusal as ParseRefusal};
use crate::text::{ModelText, ReadText};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A kernel verb a tool call may ask for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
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
#[serde(try_from = "CallData")]
pub struct ToolCall {
    /// Its number in the turn.
    pub id: CallId,
    /// The verb.
    pub verb: Verb,
    /// The name.
    pub name: Name,
    /// Its arguments, at most [`limit::ARGUMENTS`]. A model wrote both keys and values.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub arguments: BTreeMap<String, ModelText>,
    /// What a [`Verb::Sink`] writes. A model wrote it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<ModelText>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CallData {
    id: CallId,
    verb: Verb,
    name: Name,
    #[serde(default)]
    arguments: BTreeMap<String, ModelText>,
    #[serde(default)]
    body: Option<ModelText>,
}

impl TryFrom<CallData> for ToolCall {
    type Error = String;
    fn try_from(data: CallData) -> Result<Self, String> {
        if data.arguments.len() > limit::ARGUMENTS {
            return Err(invalid("give a tool call at most 64 arguments."));
        }
        if data.body.is_some() != (data.verb == Verb::Sink) {
            return Err(invalid("give a body to a sink call and to no other."));
        }
        Ok(ToolCall {
            id: data.id,
            verb: data.verb,
            name: data.name,
            arguments: data.arguments,
            body: data.body,
        })
    }
}

impl ToolCall {
    /// Parse one tool call, refusing one over [`limit::CALL_BYTES`] or [`limit::DEPTH`] before it
    /// is parsed.
    pub fn parse(text: &str) -> Result<ToolCall, ParseRefusal> {
        bounded("tool call", text, limit::CALL_BYTES)
    }
}

/// What a model answers in one step: tool calls to make, or that it is done.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "turn", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Turn {
    /// Make these calls, 1 to [`limit::CALLS_PER_TURN`] of them, each id once.
    Calls {
        #[serde(deserialize_with = "calls")]
        calls: Vec<ToolCall>,
    },
    /// Stop. The text is the model's closing words, which the guest may write to an output.
    Done { text: ModelText },
}

fn calls<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<ToolCall>, D::Error> {
    let calls = Vec::<ToolCall>::deserialize(d)?;
    let ids: std::collections::BTreeSet<_> = calls.iter().map(|call| call.id).collect();
    if calls.is_empty() || calls.len() > limit::CALLS_PER_TURN || ids.len() != calls.len() {
        return Err(serde::de::Error::custom(invalid(
            "give a turn 1 to 64 calls, each with its own id.",
        )));
    }
    Ok(calls)
}

impl Turn {
    /// Parse a model's turn, refusing one over [`limit::TURN_BYTES`] or [`limit::DEPTH`] before
    /// it is parsed.
    pub fn parse(text: &str) -> Result<Turn, ParseRefusal> {
        bounded("model's turn", text, limit::TURN_BYTES)
    }
}

/// The kernel's refusal of a call, in the kernel's words.
///
/// The guest copies it from the kernel's structured denial; it never writes one itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Refusal {
    /// The error's class, as the kernel names it.
    pub class: String,
    /// The kernel's sentence.
    pub text: String,
}

/// What came of one call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Outcome {
    /// The kernel answered. What it answered is data read from the name.
    Answered { answer: ReadText },
    /// The kernel refused.
    Refused { refusal: Refusal },
}

/// The answer to one tool call, fed back to the model.
///
/// What this does not cover: a binary answer. The host gives the guest text, or a refusal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolAnswer {
    /// The call it answers.
    pub id: CallId,
    /// What came of it.
    pub outcome: Outcome,
}

impl ToolAnswer {
    /// Parse an answer, refusing one over [`limit::ANSWER_BYTES`] or [`limit::DEPTH`] before it
    /// is parsed.
    pub fn parse(text: &str) -> Result<ToolAnswer, ParseRefusal> {
        bounded("tool answer", text, limit::ANSWER_BYTES)
    }
}
