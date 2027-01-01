//! Native fixture builds for the shared workflow's cargo test step.
use std::process::Command;
use std::sync::OnceLock;

pub struct Components {
    pub checker: Vec<u8>,
    pub wasip2: Vec<u8>,
    pub probe: Vec<u8>,
}

fn build() -> Components {
    // Use a separate target directory so the guest builds never contend
    // with the host build, and each reproducibility check starts empty.
    let dir = tempfile::tempdir().unwrap();
    let cargo = |subcommand: &str, target: &str| {
        let mut cmd = Command::new(env!("CARGO"));
        cmd.args([
            subcommand,
            "--locked",
            "--release",
            "--lib",
            "--target",
            target,
            "--target-dir",
        ])
        .arg(dir.path());
        cmd
    };
    assert!(cargo("build", "wasm32-wasip2")
        .args(["--example", "probe"])
        .status()
        .unwrap()
        .success());
    // Use the same component linker without the standard library's WASI imports.
    assert!(cargo("rustc", "wasm32-unknown-unknown")
        .args([
            "--",
            "-C",
            "linker=wasm-component-ld",
            "-C",
            "link-arg=--wasi-adapter=none"
        ])
        .status()
        .unwrap()
        .success());
    let read = |path: &str| std::fs::read(dir.path().join(path)).unwrap();
    Components {
        checker: read("wasm32-unknown-unknown/release/vector_append_check.wasm"),
        wasip2: read("wasm32-wasip2/release/vector_append_check.wasm"),
        probe: read("wasm32-wasip2/release/examples/probe.wasm"),
    }
}

pub fn components() -> &'static Components {
    static BUILT: OnceLock<Components> = OnceLock::new();
    BUILT.get_or_init(|| {
        // The shared workflow installs native Rust in the test job. Only
        // provision targets on CI runners, leaving local toolchains alone.
        if std::env::var_os("GITHUB_ACTIONS").is_some() {
            assert!(Command::new("rustup")
                .args(["target", "add", "wasm32-wasip2", "wasm32-unknown-unknown"])
                .status()
                .unwrap()
                .success());
        }
        build()
    })
}

pub fn compare_clean_build() {
    let first = components();
    let second = build();
    assert!(first.checker == second.checker, "kernel-only builds differ");
    assert!(first.wasip2 == second.wasip2, "WASI builds differ");
}
