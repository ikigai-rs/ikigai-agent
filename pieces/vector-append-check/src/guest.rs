//! The SDK supplies the endpoint world of ikigai-runtime-wit 0.5.0.
use ikigai_runtime_guest::component::{kernel, Error, Guest, Representation, Request};

struct Checker;

fn input(file: &str, iri: &str) -> Result<String, Error> {
    String::from_utf8(kernel::source(iri, &[])?.bytes).map_err(|error| {
        Error::InvalidArgument(format!(
            "Fix the invalid UTF-8 in the {file} file at byte {}.",
            error.utf8_error().valid_up_to() + 1
        ))
    })
}

impl Guest for Checker {
    fn describe() -> String {
        r#"[{"id":"check","title":"Check vector additions","summary":"Check whether vector sections only gained rows at the end.","verbs":["Source"],"inputs":[],"outputs":["application/json"]}]"#.into()
    }

    fn invoke(_: Request) -> Result<Representation, Error> {
        let before = input("before", "urn:run-input:name:before")?;
        let after = input("after", "urn:run-input:name:after")?;
        let report = super::check(&before, &after).map_err(Error::InvalidArgument)?;
        Ok(Representation {
            media_type: "application/json".into(),
            bytes: serde_json::to_vec(&report).expect("reports contain only JSON values"),
        })
    }
}

ikigai_runtime_guest::component::export_endpoint!(Checker);
