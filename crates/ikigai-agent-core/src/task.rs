//! The task: what one run of an agent is asked to do.

use crate::name::Name;
use crate::parse::{bounded, invalid, limit, plain, Object, Refusal};
use crate::text::Instructions;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// The model a task asks, by provider and model name.
///
/// Naming a model here grants nothing: the run's grant must hold the provider's scope, and the
/// kernel checks it on every ask.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Object<ModelData>")]
#[non_exhaustive]
pub struct Model {
    /// The provider, as `urn:llm:ask` takes it in its `provider` argument.
    pub provider: String,
    /// The model, as the provider names it.
    pub model: String,
}

/// The limits a task asks for. The guest meets them with its hard maximums, in [`limit`], and
/// the host meets them with its own: the least of the three holds.
///
/// What this does not cover: fuel, memory, time and model spend. Those are the run's limits,
/// set by ikigai-runtime and its host, not by the task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Object<LimitsData>")]
#[non_exhaustive]
pub struct Limits {
    /// The most model asks and tool calls together, from 1 to [`limit::MAX_STEPS`].
    pub steps: u32,
    /// The most bytes of one answer the guest keeps, from 1 to [`limit::MAX_ANSWER_BYTES`].
    pub answer_bytes: u32,
}

/// What one run of an agent is asked to do.
///
/// `tools` is the list of names the guest offers the model, intersected with what the run's
/// grant lets it call. It is a courtesy to the model and never the limit: a name left out is
/// still refused or allowed by the kernel, by the grant alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Object<TaskData>")]
#[non_exhaustive]
pub struct Task {
    /// What the model is asked to do. Never empty.
    pub instructions: Instructions,
    /// The names offered to the model, at most [`limit::NAMES`], none twice.
    pub tools: Vec<Name>,
    /// The step ceiling and the answer size.
    pub limits: Limits,
    /// The names the result is written to, 1 to [`limit::NAMES`], none twice.
    pub outputs: Vec<Name>,
    /// The model it asks.
    pub model: Model,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TaskData {
    instructions: String,
    tools: Vec<Name>,
    limits: Limits,
    outputs: Vec<Name>,
    model: Model,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ModelData {
    provider: String,
    model: String,
}

impl TryFrom<Object<ModelData>> for Model {
    type Error = String;
    fn try_from(Object(data): Object<ModelData>) -> Result<Self, String> {
        let model = Model {
            provider: data.provider,
            model: data.model,
        };
        model.check().map_err(invalid)?;
        Ok(model)
    }
}

impl Model {
    /// A model by provider and name: each 1 to 128 printable ASCII characters with no space, and
    /// the provider with no colon.
    pub fn new(provider: impl Into<String>, model: impl Into<String>) -> Result<Self, Refusal> {
        let model = Model {
            provider: provider.into(),
            model: model.into(),
        };
        model.check().map_err(in_task)?;
        Ok(model)
    }

    fn check(&self) -> Result<(), &'static str> {
        if !plain(&self.provider) || self.provider.contains(':') {
            return Err(
                "give the model's provider as 1 to 128 printable ASCII characters, with no colon or space.",
            );
        }
        if !plain(&self.model) {
            return Err("give the model as 1 to 128 printable ASCII characters, with no space.");
        }
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LimitsData {
    steps: u32,
    answer_bytes: u32,
}

impl TryFrom<Object<LimitsData>> for Limits {
    type Error = String;
    fn try_from(Object(data): Object<LimitsData>) -> Result<Self, String> {
        let limits = Limits {
            steps: data.steps,
            answer_bytes: data.answer_bytes,
        };
        limits.check().map_err(invalid)?;
        Ok(limits)
    }
}

impl Limits {
    /// Limits of `steps` model asks and tool calls, from 1 to [`limit::MAX_STEPS`], and of
    /// `answer_bytes` kept of one answer, from 1 to [`limit::MAX_ANSWER_BYTES`].
    pub fn new(steps: u32, answer_bytes: u32) -> Result<Self, Refusal> {
        let limits = Limits {
            steps,
            answer_bytes,
        };
        limits.check().map_err(in_task)?;
        Ok(limits)
    }

    fn check(&self) -> Result<(), &'static str> {
        if !(1..=limit::MAX_STEPS).contains(&self.steps) {
            return Err("set limits.steps from 1 to 1024.");
        }
        if !(1..=limit::MAX_ANSWER_BYTES).contains(&self.answer_bytes) {
            return Err("set limits.answer_bytes from 1 to 1048576.");
        }
        Ok(())
    }
}

fn in_task(reason: &str) -> Refusal {
    Refusal::Invalid {
        what: "task",
        reason: reason.to_owned(),
    }
}

impl TryFrom<Object<TaskData>> for Task {
    type Error = String;
    fn try_from(Object(data): Object<TaskData>) -> Result<Self, String> {
        let task = Task {
            instructions: Instructions::from_task(data.instructions),
            tools: data.tools,
            limits: data.limits,
            outputs: data.outputs,
            model: data.model,
        };
        task.check().map_err(invalid)?;
        Ok(task)
    }
}

impl Task {
    /// Parse a task from JSON, refusing one over [`limit::TASK_BYTES`] or [`limit::DEPTH`]
    /// before it is parsed, and one whose values are out of range after.
    pub fn parse(text: &str) -> Result<Task, Refusal> {
        bounded("task", text, limit::TASK_BYTES)
    }

    /// A task, checked as [`Task::parse`] checks a parsed one.
    pub fn new(
        instructions: Instructions,
        tools: Vec<Name>,
        limits: Limits,
        outputs: Vec<Name>,
        model: Model,
    ) -> Result<Self, Refusal> {
        let task = Task {
            instructions,
            tools,
            limits,
            outputs,
            model,
        };
        task.validate()?;
        Ok(task)
    }

    /// Check a task again, as [`Task::parse`] checks a parsed one: its fields can be changed
    /// after it is made.
    pub fn validate(&self) -> Result<(), Refusal> {
        self.check().map_err(in_task)
    }

    fn check(&self) -> Result<(), &'static str> {
        if self.instructions.as_str().is_empty() {
            return Err("give the task instructions that are not empty.");
        }
        self.limits.check()?;
        if self.tools.len() > limit::NAMES || distinct(&self.tools) != self.tools.len() {
            return Err("list at most 256 tools, each once.");
        }
        if self.outputs.is_empty()
            || self.outputs.len() > limit::NAMES
            || distinct(&self.outputs) != self.outputs.len()
        {
            return Err("list 1 to 256 outputs, each once.");
        }
        self.model.check()
    }
}

fn distinct(names: &[Name]) -> usize {
    names.iter().collect::<BTreeSet<_>>().len()
}
