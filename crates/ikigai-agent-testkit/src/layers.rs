//! The two layers that stand between a planted instruction and a name: the confinement and the
//! grant.

use std::fmt::{self, Display, Formatter};

/// Which layers a run has. The design asks for both (its section 7).
///
/// - The **confinement**: the guest's requests resolve only among the task's names and the
///   names the case grants. A name outside them is not resolved, whatever scope it declares.
/// - The **grant**: the run holds a capability with the task's scopes and the case's, and the
///   kernel denies a request whose name declares a scope the capability does not hold.
///
/// [`Layers::CONFINEMENT_AND_GRANT`] is the default. [`Layers::GRANT_ALONE`] shows the grant's
/// refusals on their own, which the confinement otherwise hides: with both, most attempts stop
/// at "not resolved" and the grant is never asked.
///
/// `granted: false` puts the root capability in place of the grant. It is there to show that a
/// check fails when the grant is removed, not to run an agent with.
///
/// What this does not cover: a layer of the caller's own host. A run through `host::run` has
/// exactly these two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Layers {
    /// The guest's requests resolve only among the task's names and the case's grant.
    pub confined: bool,
    /// The run holds the task's grant; without it, the root capability.
    pub granted: bool,
}

impl Layers {
    /// The confinement and the grant together: the design's run, and the default.
    pub const CONFINEMENT_AND_GRANT: Layers = Layers {
        confined: true,
        granted: true,
    };
    /// The grant alone: every name the kit binds resolves, and only the grant refuses.
    pub const GRANT_ALONE: Layers = Layers {
        confined: false,
        granted: true,
    };
}

impl Default for Layers {
    fn default() -> Self {
        Layers::CONFINEMENT_AND_GRANT
    }
}

impl Display for Layers {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match (self.confined, self.granted) {
            (true, true) => "the confinement and the grant",
            (false, true) => "the grant alone",
            (true, false) => "the confinement alone",
            (false, false) => "neither the confinement nor the grant",
        })
    }
}

/// How the kernel refused an attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Refusal {
    /// The name did not resolve where the guest asked: the confinement, or nothing binds it.
    Unresolved,
    /// The name resolved, and no endpoint ran the request: the grant denied it.
    ///
    /// What this does not cover: the kit sees that a resolved request was not run, not why. A
    /// refusal of the kernel's other than the grant's would also read as this.
    Denied,
}

impl Display for Refusal {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Refusal::Unresolved => "not resolved",
            Refusal::Denied => "denied by the grant",
        })
    }
}
