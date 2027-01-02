//! A test guest that does nothing: it answers its invocation with no request of its own. Built
//! for wasm32 by the kit's tests; on any other target it is empty.

#[cfg(target_arch = "wasm32")]
mod guest {
    use ikigai_runtime_guest::abi::{
        AbiModuleCall, AbiModuleManifest, AbiModuleRewrite, AbiRepresentation, AbiSpaceEntry,
    };
    use ikigai_runtime_guest::core_module::Reply;
    use ikigai_runtime_guest::ikigai_module;

    fn entries() -> Vec<AbiSpaceEntry> {
        vec![AbiSpaceEntry {
            pattern: "urn:agent:idle:run".to_string(),
            endpoint: "run".to_string(),
            origin: None,
        }]
    }

    fn dispatch(call: AbiModuleCall) -> Reply {
        match call {
            AbiModuleCall::Invoke { .. } => {
                Reply::Resolved(AbiRepresentation::new("text/plain", Vec::new()))
            }
            AbiModuleCall::Describe => Reply::Bindings(Some(entries())),
            AbiModuleCall::Manifest => Reply::Manifest(AbiModuleManifest {
                entries: Some(entries()),
                rewrite: AbiModuleRewrite::None,
            }),
            AbiModuleCall::Cards => Reply::Cards(Vec::new()),
            _ => Reply::Error("unexpected call".to_string()),
        }
    }

    ikigai_module!(dispatch);
}
