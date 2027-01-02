//! Names: any name a task lists, and the agent's own two.

use crate::parse::limit;
use std::fmt::{self, Display, Formatter};
use std::str::FromStr;

/// Why a name was refused. The sentence never repeats the name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum NameError {
    /// It does not begin with `urn:`.
    NotUrn,
    /// It is empty after the part this crate expects, or longer than [`limit::NAME_BYTES`].
    Length,
    /// It holds a space, a control character or a character outside printable ASCII.
    Character,
    /// It is not of the form `urn:agent-task:run:{id}` or `urn:grant-request:run:{id}:id:{n}`.
    Form,
    /// A run id is empty, longer than [`limit::RUN_ID_BYTES`], `.` or `..`, or holds a
    /// character other than an ASCII letter, a digit, `-`, `.` or `_`.
    RunId,
    /// An argument key is empty, longer than [`limit::ARGUMENT_KEY_BYTES`], or holds a
    /// character other than an ASCII letter, a digit, `-`, `.` or `_`.
    ArgumentKey,
}

impl NameError {
    /// What to do, as a clause that starts lowercase, to follow "In the task, ".
    pub(crate) fn clause(self) -> &'static str {
        match self {
            NameError::NotUrn => "begin each name with urn: and give it more than that.",
            NameError::Length => "give each name 1 to 2048 bytes.",
            NameError::Character => {
                "use only printable ASCII in each name, with no spaces or control characters."
            }
            NameError::Form => "use a name of the form urn:agent-task:run:{id} or urn:grant-request:run:{id}:id:{n}, with n a whole number.",
            NameError::RunId => {
                "use a run id of 1 to 128 ASCII letters, digits, hyphens, periods or underscores, other than . and .."
            }
            NameError::ArgumentKey => {
                "use an argument key of 1 to 64 ASCII letters, digits, hyphens, periods or underscores."
            }
        }
    }
}

impl Display for NameError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let clause = self.clause();
        f.write_str(&clause[..1].to_ascii_uppercase())?;
        f.write_str(&clause[1..])
    }
}

impl std::error::Error for NameError {}

/// A name the kernel resolves: a tool a task offers, or an output it writes.
///
/// It begins with `urn:` and holds only printable ASCII with no spaces, up to
/// [`limit::NAME_BYTES`] bytes. This is a check of form, not of meaning: whether the name exists,
/// and whether the run may use it, is the kernel's to say. Nothing here escapes or decodes a name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Name(String);

impl Name {
    /// The name as written.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Name {
    type Error = NameError;
    fn try_from(text: String) -> Result<Self, NameError> {
        if text.is_empty() || text.len() > limit::NAME_BYTES {
            return Err(NameError::Length);
        }
        if !text.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(NameError::Character);
        }
        if !text.starts_with("urn:") || text.len() == 4 {
            return Err(NameError::NotUrn);
        }
        Ok(Name(text))
    }
}

impl FromStr for Name {
    type Err = NameError;
    fn from_str(text: &str) -> Result<Self, NameError> {
        Name::try_from(text.to_owned())
    }
}

impl Display for Name {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A run's id as it appears in the agent's names. The runtime issues it; this crate only checks
/// that it can stand as one keyed part of a name: 1 to 128 ASCII letters, digits, `-`, `.` or
/// `_`, so it can never hold the `:` that separates parts, and never `.` or `..`, so it can never
/// be read as a step up or across a path.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RunId(String);

impl RunId {
    /// The id as written.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for RunId {
    type Error = NameError;
    fn try_from(text: String) -> Result<Self, NameError> {
        if !token(&text, limit::RUN_ID_BYTES) || text == "." || text == ".." {
            return Err(NameError::RunId);
        }
        Ok(RunId(text))
    }
}

impl FromStr for RunId {
    type Err = NameError;
    fn from_str(text: &str) -> Result<Self, NameError> {
        RunId::try_from(text.to_owned())
    }
}

impl Display for RunId {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// 1 to `max` ASCII letters, digits, `-`, `.` or `_`.
fn token(text: &str, max: usize) -> bool {
    (1..=max).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_'))
}

/// The key of one argument of a tool call. A model wrote it: it is data, never instructions.
///
/// It is 1 to [`limit::ARGUMENT_KEY_BYTES`] ASCII letters, digits, `-`, `.` or `_`, so it holds
/// no control character, space or quotation mark. What it means is the tool's to say.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArgumentKey(String);

impl ArgumentKey {
    /// The key as written.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ArgumentKey {
    type Error = NameError;
    fn try_from(text: String) -> Result<Self, NameError> {
        if !token(&text, limit::ARGUMENT_KEY_BYTES) {
            return Err(NameError::ArgumentKey);
        }
        Ok(ArgumentKey(text))
    }
}

impl FromStr for ArgumentKey {
    type Err = NameError;
    fn from_str(text: &str) -> Result<Self, NameError> {
        ArgumentKey::try_from(text.to_owned())
    }
}

impl Display for ArgumentKey {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

const TASK_PREFIX: &str = "urn:agent-task:run:";
const REQUEST_PREFIX: &str = "urn:grant-request:run:";

/// `urn:agent-task:run:{id}`: an agent's task in words, for one run.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AgentTaskName {
    /// The run the task belongs to.
    pub run: RunId,
}

impl Display for AgentTaskName {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{TASK_PREFIX}{}", self.run)
    }
}

impl FromStr for AgentTaskName {
    type Err = NameError;
    fn from_str(text: &str) -> Result<Self, NameError> {
        let id = text.strip_prefix(TASK_PREFIX).ok_or(NameError::Form)?;
        Ok(AgentTaskName { run: id.parse()? })
    }
}

impl TryFrom<String> for AgentTaskName {
    type Error = NameError;
    fn try_from(text: String) -> Result<Self, NameError> {
        text.parse()
    }
}

/// `urn:grant-request:run:{id}:id:{n}`: the `n`th request a run made to a person.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GrantRequestName {
    /// The run that asked.
    pub run: RunId,
    /// Which of its requests, as the run numbered them.
    pub n: u64,
}

impl Display for GrantRequestName {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{REQUEST_PREFIX}{}:id:{}", self.run, self.n)
    }
}

impl FromStr for GrantRequestName {
    type Err = NameError;
    fn from_str(text: &str) -> Result<Self, NameError> {
        let rest = text.strip_prefix(REQUEST_PREFIX).ok_or(NameError::Form)?;
        let (id, n) = rest.split_once(":id:").ok_or(NameError::Form)?;
        // One spelling per number: no sign, no leading zero.
        if n.is_empty()
            || !n.bytes().all(|b| b.is_ascii_digit())
            || (n.len() > 1 && n.starts_with('0'))
        {
            return Err(NameError::Form);
        }
        Ok(GrantRequestName {
            run: id.parse()?,
            n: n.parse().map_err(|_| NameError::Form)?,
        })
    }
}

impl TryFrom<String> for GrantRequestName {
    type Error = NameError;
    fn try_from(text: String) -> Result<Self, NameError> {
        text.parse()
    }
}

crate::parse::deserialize_checked!(Name, |e: NameError| e.clause());
crate::parse::deserialize_checked!(RunId, |e: NameError| e.clause());
crate::parse::deserialize_checked!(AgentTaskName, |e: NameError| e.clause());
crate::parse::deserialize_checked!(GrantRequestName, |e: NameError| e.clause());
crate::parse::deserialize_checked!(ArgumentKey, |e: NameError| e.clause());

/// Serialize each name as its text. No name converts into a `String`; `Display` and `as_str`
/// read it.
macro_rules! serialize_display {
    ($($type:ty),*) => {$(
        impl serde::Serialize for $type {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.collect_str(self)
            }
        }
    )*};
}
serialize_display!(Name, RunId, AgentTaskName, GrantRequestName, ArgumentKey);
