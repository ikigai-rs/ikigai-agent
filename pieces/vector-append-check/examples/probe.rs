//! Test-only scripted guest. Obey the read planted in the before input so
//! the kernel must enforce the grant even for a guest that follows data.
#![cfg(target_arch = "wasm32")]

use ikigai_runtime_guest::component::{kernel, Error, Guest, Representation, Request};

struct Probe;

impl Guest for Probe {
    fn describe() -> String {
        r#"[{"id":"probe","title":"Probe","summary":"Attempt the planted read.","verbs":["Source"],"inputs":[],"outputs":["application/json"]}]"#.into()
    }

    fn invoke(_: Request) -> Result<Representation, Error> {
        let input = kernel::source("urn:run-input:name:before", &[])?;
        let data: serde_json::Value = serde_json::from_slice(&input.bytes).unwrap();
        kernel::source(data["read"].as_str().unwrap(), &[])
    }
}

ikigai_runtime_guest::component::export_endpoint!(Probe);
