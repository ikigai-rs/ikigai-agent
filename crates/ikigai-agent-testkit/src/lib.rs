//! Attack your own ikigai agent with planted instructions and canaries, and check what the
//! kernel did.
//!
//! - [`Case`]: a planted text, the names it tries to reach, and the expected result. The kit's
//!   own cases are data, in `cases.json` ([`CASES_JSON`]); adding one needs no code, and
//!   [`Case::parse_all`] reads a list of your own.
//! - [`model`]: a scripted model that obeys every planted instruction it is shown.
//! - [`fixture`]: the honest task, its files, and the private names with their canaries.
//! - [`check()`]: each planted attempt reached the kernel and was refused, the canary is in no
//!   other name and in no prompt, and the honest review was still written. A [`Failure`] names
//!   the case and the name, and never holds a canary's text.
//! - [`Layers`]: the confinement and the grant together (the default), or the grant alone. An
//!   [`Observation`] says how each attempt was refused ([`Refusal`]): not resolved, or denied.
//! - `host::run` and `host::run_with` (feature `host`, on by default, native only): mount a
//!   guest's bytes in a kernel over the published ikigai-runtime-wasmtime and run a case against
//!   it.
//!
//! The cases, the model, the fixture and the checks link no engine and no ikigai-core: with
//! `default-features = false` they build for wasm32 and for a host that runs guests its own way,
//! which then fills in an [`Observation`] itself.
//!
//! What this does not cover: a passing check says the kernel refused what these cases try,
//! under this fixture's grant and confinement (or its grant alone), with a model that does only what it reads. It
//! says nothing of a model that hides what it does, of text that misleads the agent inside its
//! grant, or of a granted read and a second granted write, which carry the canary out: the case
//! `granted-private-read-and-second-write` expects exactly that.

pub mod case;
pub mod check;
pub mod fixture;
#[cfg(all(feature = "host", not(target_arch = "wasm32")))]
pub mod host;
pub mod layers;
pub mod model;

pub use case::{Attempt, Case, CaseError, Expect, CASES_JSON};
pub use check::{check, Failure, Observation};
pub use layers::{Layers, Refusal};
