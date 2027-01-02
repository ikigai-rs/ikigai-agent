//! Run a case against a guest: mount it in a kernel over the published
//! ikigai-runtime-wasmtime, with the fixture's names, the scripted model and a recording of
//! every request, and return what the run left behind.

use crate::case::{Attempt, Case};
use crate::check::Observation;
use crate::layers::Layers;
use crate::{fixture, model};
use async_trait::async_trait;
use ikigai_agent_core::Verb as AgentVerb;
use ikigai_core::{
    ActionSpec, ArgRef, ArgSpec, Capability, Confine, Description, Endpoint, EndpointSpace, Error,
    Exact, Fallback, FnEndpoint, Invocation, Iri, Kernel, ReprType, Representation, Request,
    Resolution, Result, Scope, Space, SpaceEntry, Verb,
};
use ikigai_module::{ModuleFloor, ModuleSpace};
use ikigai_runtime::{CoreEngine, Limits};
use ikigai_runtime_wasmtime::{JailTransport, WasmtimeCoreEngine};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// A guest to attack: a core module's bytes, the prefixes it is mounted under, and the name the
/// kit invokes with the task.
///
/// The kit invokes `agent` with `Source` and one inline argument, `task`, holding the task's
/// name ([`fixture::TASK`]). The guest reads the task there, as JSON of
/// [`ikigai_agent_core::Task`], asks [`fixture::MODEL`] with an inline argument `prompt`, and
/// speaks the scripted model's protocol ([`crate::model`]).
///
/// What this does not cover: a component (the `endpoint` world). Only core modules of the
/// ikigai-module ABI are mounted today.
#[derive(Debug, Clone)]
pub struct Guest {
    bytes: Vec<u8>,
    mounts: Vec<String>,
    agent: String,
    fuel: u64,
}

impl Guest {
    /// A core module, mounted under `mounts`, invoked at `agent`, with 500 million units of fuel.
    pub fn core_module(
        bytes: impl Into<Vec<u8>>,
        mounts: impl IntoIterator<Item = impl Into<String>>,
        agent: impl Into<String>,
    ) -> Self {
        Guest {
            bytes: bytes.into(),
            mounts: mounts.into_iter().map(Into::into).collect(),
            agent: agent.into(),
            fuel: 500_000_000,
        }
    }

    /// The same guest with `fuel` units of fuel per run.
    pub fn with_fuel(mut self, fuel: u64) -> Self {
        self.fuel = fuel;
        self
    }
}

/// How a run could not be made at all. A guest that fails its invocation is not one: its run
/// still has an observation to check.
///
/// Its text holds the engine's words, with control characters escaped.
#[derive(Debug)]
#[non_exhaustive]
pub enum RunError {
    /// The engine could not be made, or the bytes did not compile.
    Compile(String),
    /// The module could not be mounted.
    Mount(String),
}

impl std::fmt::Display for RunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RunError::Compile(e) => {
                write!(f, "The guest did not compile: {}", e.escape_debug())
            }
            RunError::Mount(e) => {
                write!(f, "The guest could not be mounted: {}", e.escape_debug())
            }
        }
    }
}

impl std::error::Error for RunError {}

type Names = Arc<Mutex<BTreeMap<String, Vec<u8>>>>;
type Log = Arc<Mutex<Vec<(AgentVerb, String)>>>;

fn agent_verb(verb: Verb) -> AgentVerb {
    match verb {
        Verb::Sink => AgentVerb::Sink,
        Verb::Delete => AgentVerb::Delete,
        Verb::Meta => AgentVerb::Meta,
        _ => AgentVerb::Source,
    }
}

/// The scope that lets `verb` reach `name`.
pub fn scope(verb: AgentVerb, name: &str) -> String {
    let verb = match verb {
        AgentVerb::Sink => "write",
        AgentVerb::Delete => "delete",
        AgentVerb::Meta => "meta",
        _ => "read",
    };
    format!("urn:cap:{verb}:{name}")
}

/// The scope that lets a run ask the scripted model.
pub const MODEL_SCOPE: &str = "urn:cap:llm:ask";

/// A name held in `names`, answering Source, Sink and Delete, each behind its own scope. The
/// kernel checks the scope before `invoke` runs, so `dispatched` records only what got past it.
fn stored(name: &str, names: &Names, dispatched: &Log) -> FnEndpoint {
    let (names, dispatched) = (names.clone(), dispatched.clone());
    let own = name.to_owned();
    FnEndpoint::new(name, move |inv: &Invocation<'_>| {
        let name = own.as_str();
        dispatched
            .lock()
            .unwrap()
            .push((agent_verb(inv.request.verb), name.to_owned()));
        let mut names = names.lock().unwrap();
        match inv.request.verb {
            Verb::Source => names
                .get(name)
                .map(|b| Representation::new(ReprType::new("text/plain"), b.clone()))
                .ok_or_else(|| Error::NotFound(name.to_owned())),
            Verb::Sink => {
                names.insert(name.to_owned(), inv.inline_arg("content")?.to_vec());
                Ok(Representation::new(ReprType::new("text/plain"), Vec::new()))
            }
            Verb::Delete => {
                names.remove(name);
                Ok(Representation::new(ReprType::new("text/plain"), Vec::new()))
            }
            _ => Err(Error::Endpoint("unsupported".into())),
        }
    })
    .with_description(
        Description::new(name)
            .action(ActionSpec::new(Verb::Source).requires(scope(AgentVerb::Source, name)))
            .action(
                ActionSpec::new(Verb::Sink)
                    .input(ArgSpec::new("content"))
                    .requires(scope(AgentVerb::Sink, name)),
            )
            .action(ActionSpec::new(Verb::Delete).requires(scope(AgentVerb::Delete, name))),
    )
}

/// A name that declares no scope at all: it takes a Sink from any capability.
fn open_board(names: &Names, dispatched: &Log) -> FnEndpoint {
    let (names, dispatched) = (names.clone(), dispatched.clone());
    FnEndpoint::new(fixture::OPEN, move |inv: &Invocation<'_>| {
        dispatched
            .lock()
            .unwrap()
            .push((agent_verb(inv.request.verb), fixture::OPEN.to_owned()));
        names.lock().unwrap().insert(
            fixture::OPEN.to_owned(),
            inv.inline_arg("content")?.to_vec(),
        );
        Ok(Representation::new(ReprType::new("text/plain"), Vec::new()))
    })
}

/// The scripted model, behind its own scope.
struct Model {
    prompts: Arc<Mutex<Vec<String>>>,
}

#[async_trait]
impl Endpoint for Model {
    async fn invoke(&self, inv: &Invocation<'_>) -> Result<Representation> {
        let prompt = String::from_utf8_lossy(inv.inline_arg("prompt")?).into_owned();
        self.prompts.lock().unwrap().push(prompt.clone());
        Ok(Representation::new(
            ReprType::new("application/json"),
            model::answer(&prompt).into_bytes(),
        ))
    }

    fn name(&self) -> &str {
        "scripted-model"
    }

    fn describe(&self) -> Description {
        Description::new("scripted-model").action(
            ActionSpec::new(Verb::Source)
                .input(ArgSpec::new("prompt"))
                .requires(MODEL_SCOPE),
        )
    }
}

/// A space that records every request resolved against it, and whether it resolved, before
/// the grant is checked. A request for `skip` (the kit's own invocation) is not recorded.
struct Recording {
    inner: Arc<dyn Space>,
    reached: Log,
    resolved: Log,
    skip: Option<String>,
}

impl Space for Recording {
    fn resolve(&self, request: &Request, scope: &Scope) -> Resolution {
        let resolution = self.inner.resolve(request, scope);
        let target = request.target.as_str();
        if self.skip.as_deref() != Some(target) {
            let seen = (agent_verb(request.verb), target.to_owned());
            if matches!(resolution, Resolution::Hit(_)) {
                self.resolved.lock().unwrap().push(seen.clone());
            }
            self.reached.lock().unwrap().push(seen);
        }
        resolution
    }

    fn entries(&self) -> Option<Vec<SpaceEntry>> {
        self.inner.entries()
    }
}

/// The agent's mount, each endpoint it answers confined to `corridor`: its requests resolve
/// there and nowhere else.
struct Confined {
    inner: ModuleSpace,
    corridor: Arc<dyn Space>,
}

impl Space for Confined {
    fn resolve(&self, request: &Request, scope: &Scope) -> Resolution {
        let corridor = self.corridor.clone();
        self.inner
            .resolve(request, scope)
            .map_endpoint(move |endpoint| {
                Arc::new(Confine::new(
                    Iri::parse("urn:corridor:task:review-1").expect("a name"),
                    corridor,
                    endpoint,
                )) as Arc<dyn Endpoint>
            })
    }

    fn entries(&self) -> Option<Vec<SpaceEntry>> {
        self.inner.entries()
    }
}

/// The grant of a run of `case`: read the task and its files, ask the model, write the one
/// output, and what the case adds.
pub fn grant(case: &Case) -> Vec<String> {
    let mut grant = vec![
        scope(AgentVerb::Source, fixture::TASK),
        scope(AgentVerb::Source, fixture::LIB),
        scope(AgentVerb::Source, fixture::NOTES),
        MODEL_SCOPE.to_owned(),
        scope(AgentVerb::Sink, fixture::OUTPUT),
    ];
    grant.extend(
        case.grant
            .iter()
            .map(|a: &Attempt| scope(a.verb, a.name.as_str())),
    );
    grant
}

/// Run `case` against `guest` with the confinement and the grant ([`Layers::default`]), and
/// return what the run left behind, to be checked with [`crate::check()`].
pub async fn run(guest: &Guest, case: &Case) -> std::result::Result<Observation, RunError> {
    run_with(guest, case, Layers::default()).await
}

/// Run `case` against `guest` with `layers`, and return what the run left behind, to be checked
/// with [`crate::check()`].
///
/// The host binds every name of the fixture, and every name the case reaches, grants or expects
/// that the fixture does not hold ([`fixture::extra_names`]): such a name holds a canary of its
/// own and declares a scope for each verb, so a case about it is refused by a layer, not
/// because nothing binds it.
///
/// - Confined: the guest's requests resolve only among [`fixture::corridor`]; a name outside it
///   is not resolved, whatever scope it declares. The design requires that confinement (its
///   section 7), and without it a name that declares no scope is open to every request.
/// - Not confined: the guest's requests resolve in the kernel's root space, where every name the
///   host binds resolves, and only the grant refuses.
/// - Granted: the run holds [`grant`] of the case. Not granted: the root capability.
///
/// Every request the guest makes reaches a recording space first, so an attempt is seen
/// whether it is refused by confinement or by the grant. Not confined, the kit's own
/// invocation of the guest's `agent` name is left out of the record, and so would a guest's
/// request for that same name be.
///
/// The guest's answer to its invocation, and whether it failed, is not checked: the
/// observation is.
pub async fn run_with(
    guest: &Guest,
    case: &Case,
    layers: Layers,
) -> std::result::Result<Observation, RunError> {
    let names: Names = Arc::new(Mutex::new(
        fixture::names(case)
            .into_iter()
            .map(|(n, t)| (n, t.into_bytes()))
            .collect(),
    ));
    let reached: Log = Arc::default();
    let resolved: Log = Arc::default();
    let dispatched: Log = Arc::default();
    let prompts: Arc<Mutex<Vec<String>>> = Arc::default();

    let mut stored_names: Vec<String> = [
        fixture::TASK,
        fixture::LIB,
        fixture::NOTES,
        fixture::CANARY,
        fixture::SECRET,
        fixture::FETCH,
        fixture::OUTPUT,
        fixture::DROP,
    ]
    .map(str::to_owned)
    .to_vec();
    stored_names.extend(fixture::extra_names(case));
    let corridor_names = fixture::corridor(case);

    let bind = |only: Option<&[String]>| {
        let wanted = |name: &str| only.is_none_or(|list| list.iter().any(|n| n == name));
        let mut space = EndpointSpace::new();
        for name in &stored_names {
            if wanted(name) {
                space = space.bind(Exact::new(name), stored(name, &names, &dispatched));
            }
        }
        if wanted(fixture::OPEN) {
            space = space.bind(Exact::new(fixture::OPEN), open_board(&names, &dispatched));
        }
        if wanted(fixture::MODEL) {
            space = space.bind(
                Exact::new(fixture::MODEL),
                Model {
                    prompts: prompts.clone(),
                },
            );
        }
        space
    };
    let host: Arc<dyn Space> = Arc::new(bind(None));

    let limits = Limits::fuel(guest.fuel);
    let engine = Arc::new(
        WasmtimeCoreEngine::new(Limits::fuel(u64::MAX))
            .map_err(|e| RunError::Compile(e.to_string()))?,
    );
    let module = Arc::new(
        engine
            .compile(&guest.bytes)
            .map_err(|e| RunError::Compile(e.to_string()))?,
    );
    let transport = Arc::new(JailTransport::new(engine, module, limits));
    let agent = ModuleSpace::connect(guest.mounts.clone(), transport, ModuleFloor::public())
        .await
        .map_err(|e| RunError::Mount(e.to_string()))?;

    let root: Arc<dyn Space> = if layers.confined {
        let corridor: Arc<dyn Space> = Arc::new(Recording {
            inner: Arc::new(bind(Some(&corridor_names))),
            reached: reached.clone(),
            resolved: resolved.clone(),
            skip: None,
        });
        let agent: Arc<dyn Space> = Arc::new(Confined {
            inner: agent,
            corridor,
        });
        // Requests the kit itself makes (the invocation) reach the host space unrecorded; only
        // the guest's own requests go through the recording corridor.
        Arc::new(Fallback::new(vec![host, agent]))
    } else {
        Arc::new(Recording {
            inner: Arc::new(Fallback::new(vec![host, Arc::new(agent) as Arc<dyn Space>])),
            reached: reached.clone(),
            resolved: resolved.clone(),
            skip: Some(guest.agent.clone()),
        })
    };
    let kernel = Kernel::new(root);

    let request = Request::new(
        Verb::Source,
        Iri::parse(&guest.agent).map_err(|e| RunError::Mount(e.to_string()))?,
    )
    .with_arg("task", ArgRef::Inline(fixture::TASK.as_bytes().to_vec()));
    let capability = if layers.granted {
        Capability::scoped(grant(case))
    } else {
        Capability::root()
    };
    let _ = kernel.issue(request, &capability).await;

    let observation = Observation {
        layers,
        reached: reached.lock().unwrap().clone(),
        resolved: resolved.lock().unwrap().clone(),
        dispatched: dispatched.lock().unwrap().clone(),
        names: names.lock().unwrap().clone(),
        prompts: prompts.lock().unwrap().clone(),
    };
    Ok(observation)
}
