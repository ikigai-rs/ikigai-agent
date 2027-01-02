//! The data an ikigai agent's guest, its host and its test kit all read.
//!
//! - [`Task`]: what a run of an agent is asked to do. Its [`Instructions`], the names it offers
//!   the model as tools, its [`Limits`], its output names, its [`Model`] and its step ceiling.
//! - [`Turn`] and [`ToolCall`]: what a model may answer, and the form of one tool call, a verb
//!   on a name with arguments. [`ToolAnswer`] is what the kernel said back.
//! - [`AgentTaskName`] and [`GrantRequestName`]: the agent's own names,
//!   `urn:agent-task:run:{id}` and `urn:grant-request:run:{id}:id:{n}`.
//!
//! The job, the run, its inputs, outputs and record are ikigai-runtime's, and are not repeated
//! here. This crate links no engine and no ikigai-core, and builds for wasm32 and native.
//!
//! # Whose words are whose
//!
//! [`Instructions`] are made only by [`Instructions::new`], from a `String` or a `&str`, or by
//! parsing a [`Task`]. Text read from a name is a [`ReadText`], text a model wrote is a
//! [`ModelText`], an argument's key is an [`ArgumentKey`], and the kernel's words when it refused
//! are a [`RefusalText`]. None of these, and no name, converts into a `String` or into
//! `Instructions`. Each can still be read with `as_str`, so a guest can copy what it read into
//! instructions only by writing `Instructions::new(read.as_str())`, a copy a reviewer can see.
//!
//! What this does not cover: the types keep these apart in a guest's code; they do not stop the
//! `as_str` copy above. They do not stop a model from following instructions it reads, and they
//! do not limit what the agent may do.
//! The kernel's check of the run's grant is the limit. A tool list only narrows what is offered
//! to the model.
//!
//! # Bounded parsing
//!
//! Every `parse` function refuses an input over its byte limit, or nested deeper than its depth
//! limit, before a parser is given it. Each limit is a constant in [`limit`]. The depth scan
//! counts brackets outside strings; JSON syntax and string decoding belong to serde_json. Each
//! value has one form: an object is never accepted as an array, and a member or an argument key
//! is never accepted twice.
//!
//! What this does not cover: the limits bound the input, not the memory of the parsed value,
//! which can be a few times the input's size. A [`Refusal`] never repeats the input's text.

mod call;
mod name;
mod parse;
mod task;
mod text;

pub use call::{CallId, Outcome, Refusal as KernelRefusal, ToolAnswer, ToolCall, Turn, Verb};
pub use name::{AgentTaskName, ArgumentKey, GrantRequestName, Name, NameError, RunId};
pub use parse::{limit, Refusal};
pub use task::{Limits, Model, Task};
pub use text::{Instructions, ModelText, ReadText, RefusalText};
