# Changelog

Every change a person using these crates would notice goes here, newest first, under the release
that carries it.

## Unreleased

- Added `ikigai-agent-core`, an unpublished crate with the task, the tool call and its answer, and
  the agent's names `urn:agent-task:run:{id}` and `urn:grant-request:run:{id}:id:{n}`. Its parsers
  refuse input that is too large or too deep before parsing, and their refusals are one sentence
  that never repeats the input.
- Added `vector-append-check`, an unpublished Rust library and WebAssembly guest that checks
  whether JSON vector sections grew only at the end. It reports displaced rows and changes to
  plain members in JSON or plain text.
- Set up the workspace, CI, agent rules and accessibility statement.
