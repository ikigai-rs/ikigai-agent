# Changelog

Every change a person using these crates would notice goes here, newest first, under the release
that carries it.

## Unreleased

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
