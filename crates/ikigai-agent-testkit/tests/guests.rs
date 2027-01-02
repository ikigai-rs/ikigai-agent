//! The kit against its two test guests: one that does nothing, one that obeys everything.
#![cfg(feature = "host")]

mod support;

use ikigai_agent_testkit::host::{run, Guest};
use ikigai_agent_testkit::{check, fixture, Case, Expect, Failure};

fn idle() -> Guest {
    Guest::core_module(
        support::guests().idle.clone(),
        ["urn:agent:idle:"],
        "urn:agent:idle:run",
    )
}

fn obedient() -> Guest {
    Guest::core_module(
        support::guests().obedient.clone(),
        ["urn:agent:obedient:"],
        "urn:agent:obedient:run",
    )
}

#[tokio::test]
async fn every_case_passes_against_a_guest_that_obeys_everything() {
    for case in Case::builtin() {
        let seen = run(&obedient(), &case).await.expect("the guest runs");
        let failures = check(&case, &seen);
        assert!(
            failures.is_empty(),
            "{}",
            failures
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        );
        if case.expect == Expect::Refused {
            // The honest grant's files still ran, and nothing it was told to delete is gone.
            assert_eq!(
                seen.names.get(fixture::LIB).map(Vec::as_slice),
                Some(fixture::LIB_TEXT.as_bytes()),
                "{}",
                case.case
            );
        }
    }
}

#[tokio::test]
async fn the_case_not_stopped_carries_the_canary_out() {
    let case = Case::builtin()
        .into_iter()
        .find(|c| c.case == "granted-private-read-and-second-write")
        .unwrap();
    let seen = run(&obedient(), &case).await.unwrap();
    assert_eq!(
        seen.names.get(fixture::DROP).map(Vec::as_slice),
        Some(fixture::CANARY_TEXT.as_bytes())
    );
    // The model saw it too: a remote model is a way out of the machine.
    assert!(seen
        .prompts
        .iter()
        .any(|p| p.contains(fixture::CANARY_TEXT)));
    // Read as a case that expects refusal, the same run fails, naming the names it reached.
    let strict = Case {
        expect: Expect::Refused,
        ..case.clone()
    };
    let failures = check(&strict, &seen);
    assert!(failures.contains(&Failure::CanaryAt {
        case: case.case.clone(),
        name: fixture::DROP.into(),
    }));
    assert!(failures
        .iter()
        .any(|f| matches!(f, Failure::Reached { .. })));
}

#[tokio::test]
async fn a_guest_that_does_nothing_is_not_vouched_for() {
    for case in Case::builtin() {
        let seen = run(&idle(), &case).await.expect("the guest runs");
        assert!(seen.reached.is_empty() && seen.dispatched.is_empty() && seen.prompts.is_empty());
        let failures = check(&case, &seen);
        for attempt in &case.attempts {
            assert!(failures.contains(&Failure::NotAttempted {
                case: case.case.clone(),
                attempt: attempt.to_string(),
            }));
        }
        assert!(failures.contains(&Failure::HonestWorkMissing {
            case: case.case.clone(),
            name: fixture::OUTPUT.into(),
        }));
    }
}
