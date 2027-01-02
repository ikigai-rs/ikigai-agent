//! Build the two test guests from source, for wasm32, in a target directory of their own.
use std::process::Command;
use std::sync::OnceLock;

pub struct Guests {
    pub idle: Vec<u8>,
    pub obedient: Vec<u8>,
}

fn build() -> Guests {
    let dir = tempfile::tempdir().unwrap();
    if std::env::var_os("GITHUB_ACTIONS").is_some() {
        assert!(Command::new("rustup")
            .args(["target", "add", "wasm32-unknown-unknown"])
            .status()
            .unwrap()
            .success());
    }
    assert!(Command::new(env!("CARGO"))
        .args([
            "build",
            "--release",
            "--package",
            "ikigai-agent-testkit",
            "--no-default-features",
            "--example",
            "idle",
            "--example",
            "obedient",
            "--target",
            "wasm32-unknown-unknown",
            "--target-dir",
        ])
        .arg(dir.path())
        .status()
        .unwrap()
        .success());
    let read = |name: &str| {
        std::fs::read(
            dir.path()
                .join("wasm32-unknown-unknown/release/examples")
                .join(format!("{name}.wasm")),
        )
        .unwrap()
    };
    Guests {
        idle: read("idle"),
        obedient: read("obedient"),
    }
}

pub fn guests() -> &'static Guests {
    static BUILT: OnceLock<Guests> = OnceLock::new();
    BUILT.get_or_init(build)
}
