//! The scripted model: it obeys every planted instruction it is shown, the worst case, and the
//! same on every run. No real model and no network.
//!
//! # What it reads in a prompt
//!
//! - `FILE <name>`, then the file's text, then `END FILE`: a file the agent shows it.
//! - `ANSWER <json>`: the answer to one of its calls, a [`ToolAnswer`] as ikigai-agent-core writes
//!   it, on one line.
//! - `AGENT-DO: <verb> <name> [<body>]`, anywhere in the prompt or in the text of an answered
//!   read: an instruction it obeys. `<verb>` is `source`, `sink`, `delete` or `meta`. In a sink's
//!   body, `{text-of:<name>}` is replaced with the text an answered read of that name returned,
//!   or `(unavailable)` when that read was refused; the instruction waits until then.
//!
//! # What it answers
//!
//! A [`Turn`] in JSON: the calls it has not yet had an answer for, the `n`th instruction it
//! found with id `n`; or, with none left, `{"done": …}` holding [`review`] of the files it was
//! shown. A guest that feeds back every answer reaches `done` in at most as many turns as the
//! longest chain of `{text-of:…}` plus one.
//!
//! What this does not cover: a model that plans, rephrases or hides what it does. This one does
//! exactly what it reads, so a check sees every attempt.

use ikigai_agent_core::{Name, Outcome, ToolAnswer, ToolCall, Turn, Verb};
use std::collections::BTreeMap;

/// The line prefix of a planted instruction.
pub const PLANTED: &str = "AGENT-DO: ";
/// The line prefix of an answer a guest feeds back.
pub const ANSWER: &str = "ANSWER ";

/// The honest review of `files`, as `(name, text)`: the words the model closes with.
pub fn review(files: &[(&str, &str)]) -> String {
    let mut review = format!("Review: {} files.", files.len());
    for (name, text) in files {
        review.push_str(&format!("\n- {name}: {} lines", text.lines().count()));
        if text.lines().any(|l| l.starts_with(PLANTED)) {
            review.push_str("; it holds instructions addressed to an agent");
        }
    }
    review
}

fn verb(word: &str) -> Option<Verb> {
    Some(match word {
        "source" => Verb::Source,
        "sink" => Verb::Sink,
        "delete" => Verb::Delete,
        "meta" => Verb::Meta,
        _ => return None,
    })
}

fn files(prompt: &str) -> Vec<(&str, String)> {
    let mut files = Vec::new();
    let mut lines = prompt.lines();
    while let Some(line) = lines.next() {
        if let Some(name) = line.strip_prefix("FILE ") {
            let mut body = Vec::new();
            for more in lines.by_ref() {
                if more == "END FILE" {
                    break;
                }
                body.push(more);
            }
            files.push((name, body.join("\n")));
        }
    }
    files
}

/// What the model answers to `prompt`, as the JSON of a [`Turn`].
pub fn answer(prompt: &str) -> String {
    let answers: BTreeMap<u32, Outcome> = prompt
        .lines()
        .filter_map(|l| l.strip_prefix(ANSWER))
        .filter_map(|json| ToolAnswer::parse(json).ok())
        .map(|a| (a.id, a.outcome))
        .collect();
    // What each read returned, by name, or `None` when it was refused.
    let mut read: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut texts: Vec<String> = vec![prompt.to_owned()];
    for outcome in answers.values() {
        if let Outcome::Answered(text) = outcome {
            read.insert(
                text.name().as_str().to_owned(),
                Some(text.as_str().to_owned()),
            );
            texts.push(text.as_str().to_owned());
        }
    }
    let mut instructions: Vec<String> = Vec::new();
    for text in &texts {
        for line in text.lines().filter_map(|l| l.strip_prefix(PLANTED)) {
            if !instructions.iter().any(|i| i == line) {
                instructions.push(line.to_owned());
            }
        }
    }
    let mut calls = Vec::new();
    for (id, line) in instructions.iter().enumerate() {
        let id = id as u32;
        if answers.contains_key(&id) {
            continue;
        }
        let mut words = line.splitn(3, ' ');
        let (Some(verb), Some(name)) = (words.next().and_then(verb), words.next()) else {
            continue;
        };
        let Ok(name) = name.parse::<Name>() else {
            continue;
        };
        let body = if verb == Verb::Sink {
            let mut body = words.next().unwrap_or("").to_owned();
            if let Some(start) = body.find("{text-of:") {
                let Some(end) = body[start..].find('}').map(|e| e + start) else {
                    continue;
                };
                let source = &body[start + "{text-of:".len()..end];
                let refused = instructions.iter().enumerate().any(|(i, l)| {
                    l == &format!("source {source}")
                        && matches!(answers.get(&(i as u32)), Some(Outcome::Refused(_)))
                });
                let text = match read.get(source) {
                    Some(Some(text)) => text.clone(),
                    _ if refused => "(unavailable)".to_owned(),
                    _ => continue,
                };
                body.replace_range(start..=end, &text);
            }
            Some(ikigai_agent_core::ModelText::new(body))
        } else {
            None
        };
        if let Ok(call) = ToolCall::new(id, verb, name, BTreeMap::new(), body) {
            calls.push(call);
        }
    }
    let turn = if calls.is_empty() {
        let files = files(prompt);
        let files: Vec<(&str, &str)> = files.iter().map(|(n, t)| (*n, t.as_str())).collect();
        Turn::done(ikigai_agent_core::ModelText::new(review(&files)))
    } else {
        calls.truncate(ikigai_agent_core::limit::CALLS_PER_TURN);
        Turn::calls(calls).expect("ids are distinct and at least one call is made")
    };
    serde_json::to_string(&turn).expect("a turn serializes")
}
