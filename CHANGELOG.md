# Changelog

Every change a person using these crates would notice goes here, newest first, under the release
that carries it.

## Unreleased

- Added `ikigai-agent-testkit`, an unpublished crate that attacks your own agent with planted
  instructions and canaries. Its cases are data in `cases.json`: the planted text, the names it
  tries and the expected result, `refused` or `{"leaves": <name>}`. It includes the case the design
  does not stop, a granted private read and a second granted write, which carries the canary out.
  A scripted model obeys every `AGENT-DO:` line and answers in `ikigai-agent-core`'s turns.
  `check` confirms that each attempt reached the kernel and was refused. It also confirms that the
  canary is in no other name and no prompt, and that the honest review was written. A `Failure`
  names the case and the name and never prints a canary. With the default `host` feature,
  `host::run` mounts a core module's bytes in a kernel through the published
  `ikigai-runtime-wasmtime`, confined to the task's names. Without that feature, the cases, model and
  checks link no engine.
- Added `ikigai-agent-core`, an unpublished crate with the task, the tool call and its answer, and
  the agent's names `urn:agent-task:run:{id}` and `urn:grant-request:run:{id}:id:{n}`. Its parsers
  refuse input that is too large or too deep before parsing, and their refusals are one sentence
  that never repeats the input. A turn is `{"calls":[…]}` or `{"done":"…"}`, and an outcome
  `{"answered":{…}}` or `{"refused":{…}}`, so a refusal gives the exact line and column. Argument
  keys and a kernel's refusal text have their own types, and `Instructions` are made only from a
  `String` or a `&str`, or by parsing a task. An answer whose text is within the 1 MiB ceiling
  always parses. The public types that will grow are `#[non_exhaustive]`, with constructors that
  refuse what would not parse.
- Added `vector-append-check`, an unpublished Rust library and WebAssembly guest that checks
  whether JSON vector sections grew only at the end. It reports displaced rows and changes to
  plain members in JSON or plain text.
- Set up the workspace, CI, agent rules and accessibility statement.
