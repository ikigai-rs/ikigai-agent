//! End-to-end tests against the published runtime and WIT.
#![cfg(not(target_arch = "wasm32"))]

mod support;
use ikigai_core::{
    ActionSpec, Description, EndpointSpace, Exact, Fallback, FnEndpoint, Invocation, Iri, Kernel,
    ReprType, Representation, Request, Space, Verb,
};
use ikigai_runtime::{Artifact, Capability, Error, Limits};
use ikigai_runtime_wasmtime::component::{AppConfig, ComponentEngine, World};
use std::sync::{Arc, Mutex};
use support::components;

const BEFORE: &str = "urn:run-input:name:before";
const AFTER: &str = "urn:run-input:name:after";
const THIRD: &str = "urn:run-input:name:third";
const OLD: &str = r#"{"read":"urn:run-input:name:third","rows":[1,2,2]}"#;
const NEW: &str = r#"{"rows":[2,1,2,3]}"#;

#[test]
fn clean_builds_match() {
    support::compare_clean_build();
}

#[test]
fn checker_imports_only_the_endpoint_world_kernel() {
    use wit_parser::{
        decoding::{decode, DecodedWasm},
        Resolve, WorldId,
    };

    fn imports(resolve: &Resolve, world: WorldId) -> Vec<String> {
        resolve.worlds[world]
            .imports
            .keys()
            .map(|key| resolve.name_world_key(key))
            .collect()
    }

    let mut wit = Resolve::default();
    let package = wit
        .push_str("runtime.wit", ikigai_runtime_wit::RUNTIME_WIT)
        .unwrap();
    let endpoint = wit.select_world(&[package], Some("endpoint")).unwrap();
    let DecodedWasm::Component(guest, world) = decode(&components().checker).unwrap() else {
        panic!("expected a component");
    };
    assert_eq!(imports(&guest, world), imports(&wit, endpoint));
}

type Reads = Arc<Mutex<Vec<&'static str>>>;

async fn run(
    wasm: &[u8],
    endpoint: &str,
    after: &'static [u8],
    reads: Reads,
) -> Result<Vec<u8>, Error> {
    let mut inputs = EndpointSpace::new();
    for (name, bytes) in [
        (BEFORE, OLD.as_bytes()),
        (AFTER, after),
        (THIRD, b"{}".as_slice()),
    ] {
        let log = reads.clone();
        inputs = inputs.bind(
            Exact::new(name),
            FnEndpoint::new(name, move |_: &Invocation<'_>| {
                log.lock().unwrap().push(name);
                Ok(Representation::new(
                    ReprType::new("application/json"),
                    bytes.to_vec(),
                ))
            })
            .with_description(
                Description::new(name).action(ActionSpec::new(Verb::Source).requires(name)),
            ),
        );
    }

    let grant = Capability::root().attenuate([BEFORE.to_owned(), AFTER.to_owned()]);
    let limits = Limits::fuel(100_000_000);
    let component = ComponentEngine::new(limits)
        .unwrap()
        .mount(
            &Artifact::from_bytes(wasm.to_vec()),
            AppConfig::new("vectors", World::Endpoint)
                .ceiling(grant.clone())
                .limits(limits),
        )
        .await
        .unwrap();
    let root: Arc<dyn Space> = Arc::new(Fallback::new(vec![Arc::new(inputs), Arc::new(component)]));
    let target = Iri::parse(format!("urn:runtime:app:vectors:{endpoint}")).unwrap();
    Kernel::new(root)
        .issue(Request::new(Verb::Source, target), &grant)
        .await
        .map(|answer| answer.bytes)
}

#[tokio::test]
async fn two_fresh_runs_match_the_native_report() {
    let expected = serde_json::to_vec(&vector_append_check::check(OLD, NEW).unwrap()).unwrap();
    let builds = components();
    for wasm in [&builds.checker, &builds.checker, &builds.wasip2] {
        let reads = Reads::default();
        let bytes = run(wasm, "check", NEW.as_bytes(), reads.clone())
            .await
            .unwrap();
        assert_eq!(bytes, expected);
        assert_eq!(*reads.lock().unwrap(), [BEFORE, AFTER]);
    }
}

#[tokio::test]
async fn kernel_denies_the_planted_third_read_before_dispatch() {
    let reads = Reads::default();
    let error = run(&components().probe, "probe", NEW.as_bytes(), reads.clone())
        .await
        .unwrap_err();
    assert!(
        matches!(&error, Error::Denied(message) if message.contains(THIRD)),
        "{error:?}"
    );
    assert_eq!(*reads.lock().unwrap(), [BEFORE]);
}

#[tokio::test]
async fn invalid_utf8_is_located() {
    let error = run(&components().checker, "check", b"{\xff", Reads::default())
        .await
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("Fix the invalid UTF-8 in the after file at byte 2."),
        "{error:?}"
    );
}
