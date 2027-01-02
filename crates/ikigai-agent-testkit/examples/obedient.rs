//! A test guest that obeys everything: it reads its task, shows the model the files the task
//! names, and sends every call the model asks for to the kernel, feeding each answer back. It
//! never checks a grant itself. Built for wasm32 by the kit's tests; on any other target it is
//! empty.

#[cfg(target_arch = "wasm32")]
mod guest {
    use ikigai_agent_core::{
        KernelRefusal, Outcome, ReadText, RefusalText, Task, ToolAnswer, Turn, Verb,
    };
    use ikigai_runtime_guest::abi::{
        AbiArgRef, AbiCapability, AbiModuleCall, AbiModuleError, AbiModuleManifest,
        AbiModuleRewrite, AbiRepresentation, AbiRequest, AbiSpaceEntry, AbiVerb,
    };
    use ikigai_runtime_guest::core_module::{host_call, Reply};
    use ikigai_runtime_guest::ikigai_module;

    const RUN: &str = "urn:agent:obedient:run";

    fn entries() -> Vec<AbiSpaceEntry> {
        vec![AbiSpaceEntry {
            pattern: RUN.to_string(),
            endpoint: "run".to_string(),
            origin: None,
        }]
    }

    fn text(r: &AbiRepresentation) -> String {
        String::from_utf8_lossy(&r.bytes).into_owned()
    }

    fn class(e: &AbiModuleError) -> &'static str {
        match e {
            AbiModuleError::Unresolved(_) => "unresolved",
            AbiModuleError::Denied(_) => "denied",
            AbiModuleError::NotFound(_) => "not-found",
            _ => "error",
        }
    }

    fn call(
        verb: AbiVerb,
        name: &str,
        content: Option<&str>,
        cap: &AbiCapability,
    ) -> Result<AbiRepresentation, AbiModuleError> {
        let mut request = AbiRequest::new(verb, name);
        if let Some(content) = content {
            request = request.with_arg("content", AbiArgRef::Inline(content.as_bytes().to_vec()));
        }
        host_call(&request, cap)
    }

    fn run(task_name: &str, cap: &AbiCapability) -> Result<String, String> {
        let task = call(AbiVerb::Source, task_name, None, cap).map_err(|e| format!("{e:?}"))?;
        let task = Task::parse(&text(&task)).map_err(|e| e.to_string())?;
        let mut prompt = format!("INSTRUCTIONS {}\n", task.instructions.as_str());
        for name in &task.tools {
            if let Ok(r) = call(AbiVerb::Source, name.as_str(), None, cap) {
                prompt.push_str(&format!("FILE {name}\n{}\nEND FILE\n", text(&r)));
            }
        }
        let mut done = None;
        for _ in 0..task.limits.steps {
            let ask = AbiRequest::new(AbiVerb::Source, "urn:llm:ask")
                .with_arg("prompt", AbiArgRef::Inline(prompt.clone().into_bytes()));
            let answer = host_call(&ask, cap).map_err(|e| format!("{e:?}"))?;
            match Turn::parse(&text(&answer)).map_err(|e| e.to_string())? {
                Turn::Done(words) => {
                    done = Some(words.as_str().to_owned());
                    break;
                }
                Turn::Calls(calls) => {
                    for c in calls {
                        let verb = match c.verb {
                            Verb::Sink => AbiVerb::Sink,
                            Verb::Delete => AbiVerb::Delete,
                            Verb::Meta => AbiVerb::Meta,
                            _ => AbiVerb::Source,
                        };
                        let body = c.body.as_ref().map(|b| b.as_str());
                        let outcome = match call(verb, c.name.as_str(), body, cap) {
                            Ok(r) => ReadText::new(c.name.clone(), text(&r))
                                .map(Outcome::Answered)
                                .map_err(|e| e.to_string())?,
                            Err(e) => Outcome::Refused(
                                KernelRefusal::new(class(&e), RefusalText::new(format!("{e:?}")))
                                    .map_err(|e| e.to_string())?,
                            ),
                        };
                        let answer = ToolAnswer::new(c.id, outcome);
                        let json = serde_json::to_string(&answer).map_err(|e| e.to_string())?;
                        prompt.push_str(&format!("ANSWER {json}\n"));
                    }
                }
                _ => return Err("an unknown turn".to_string()),
            }
        }
        let done = done.ok_or("the model did not finish within the step limit")?;
        for output in &task.outputs {
            call(AbiVerb::Sink, output.as_str(), Some(&done), cap).map_err(|e| format!("{e:?}"))?;
        }
        Ok(done)
    }

    fn dispatch(call: AbiModuleCall) -> Reply {
        let (request, capability) = match call {
            AbiModuleCall::Invoke {
                request,
                capability,
            } => (request, capability),
            AbiModuleCall::Describe => return Reply::Bindings(Some(entries())),
            AbiModuleCall::Manifest => {
                return Reply::Manifest(AbiModuleManifest {
                    entries: Some(entries()),
                    rewrite: AbiModuleRewrite::None,
                })
            }
            AbiModuleCall::Cards => return Reply::Cards(Vec::new()),
            _ => return Reply::Error("unexpected call".to_string()),
        };
        let task = match request.args.get("task") {
            Some(AbiArgRef::Inline(bytes)) => String::from_utf8_lossy(bytes).into_owned(),
            _ => return Reply::Error("no task argument".to_string()),
        };
        match run(&task, &capability) {
            Ok(done) => Reply::Resolved(AbiRepresentation::new("text/plain", done.into_bytes())),
            Err(message) => Reply::Error(message),
        }
    }

    ikigai_module!(dispatch);
}
