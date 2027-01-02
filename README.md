# ikigai-agent

Agents that can do almost anything you want, but only that. Built on
[ikigai](https://github.com/ikigai-rs).

Many agents get a shell, and then rules about what not to do with it. Here an agent gets no shell.
It runs as a WebAssembly guest, and it starts with nothing: no files, no network, no keys. Its task
gives it names it may read or write, and the kernel checks every request.

Three ideas carry the design:

- **A new ability is a new name.** The agent program does not change when it learns to do something.
  Somebody grants it one more name: an endpoint, a script, another guest, or another machine.
- **A limit does not depend on the model behaving.** The tests will use a scripted model that obeys
  every instruction planted in what it reads.
- **The model is a grant too.** An agent asks for an answer by name and never holds a key. A remote
  model sees what the agent reads, so a task says which models it may use.

What it will not do: confine an agent that runs outside it with a shell of its own, or stop an agent
from carrying private text to a place it was also allowed to write.

It is a set of crates over [ikigai-runtime](https://github.com/ikigai-rs/ikigai-runtime), which runs
the guests. The runtime does not depend on anything here.

The agent itself is still a scaffold. Its data comes first:
[`ikigai-agent-core`](crates/ikigai-agent-core) holds what the guest, the host and the test kit
all read. That is the task (instructions, the names offered as tools, a step ceiling, an answer
size, output names and a model), the form of a tool call and its answer, and the agent's own names,
`urn:agent-task:run:{id}` and `urn:grant-request:run:{id}:id:{n}`. Text read from a name, text a
model wrote, an argument's key and a kernel's refusal each have their own type. The task's
instructions are made only from a `String` or a `&str`, or by parsing a whole task, and no name or
text type converts into either. A guest can still copy text out with `as_str`; the types make that
copy visible, not impossible. Each parse refuses input over its byte limit, or nested deeper than 8
levels, before a parser sees it, and takes each value in one form only. An answer whose text is
within the 1 MiB ceiling always parses, however JSON escapes it. The types keep whose words are
whose in the code; they do not stop a model from following what it reads. The kernel's check of the run's grant is the limit, never the tool list. The crate depends
on serde and serde_json, links no engine, and builds for wasm32 and native.

[`ikigai-agent-testkit`](crates/ikigai-agent-testkit) attacks an agent with planted
instructions and checks what the kernel did. A case is data (the planted text, the names it tries
and the expected result), so adding one needs no code. A scripted model obeys every planted line.
The checks say that each attempt reached the kernel and was refused, that a canary's text is in no
other name and in no prompt, and that the honest review was still written. A failed check names the
case and the name, and never prints the canary. One case is expected to leak: a granted private read
and a second granted write carry the canary out, which the design does not stop. Pass your own
guest as a core module's bytes with the names it is mounted under. Run it with the confinement and
the grant together, or with the grant alone, and each refusal says which layer made it: not
resolved, or denied. A name of your own that the kit does not hold is bound with a canary of its
own, so a case about it tests a layer. The cases, the model and the
checks link no engine with `default-features = false`.

The first unpublished piece,
[`vector-append-check`](pieces/vector-append-check), compares two JSON vector files. Its
`check(before, after)` function returns a report you can print or serialize with serde. Each file
can be up to 8 MiB and 64 levels deep, counting the outer object. Those limits do not bound the
size of the report or the memory needed to compare rows. A whole number beyond 64 bits is refused,
because a changed one could look equal.

The WebAssembly endpoint `check` reads `urn:run-input:name:before` and `urn:run-input:name:after`
and returns JSON. The test host binds those names until the runtime provides them. The checker uses
Rust's component linker with the WASI adapter disabled so its only import is the kernel.
The tests also run a standard `wasm32-wasip2` build, whose standard library imports WASI
interfaces including clocks. The endpoint world grants no WASI authority. The native component tests
build both versions and a separate test probe in temporary directories. The shared CI test step
installs the targets on its runners. For a local run, install the targets once before testing.

```sh
rustup target add wasm32-wasip2 wasm32-unknown-unknown
cargo test --workspace
```

## License

MIT OR Apache-2.0.
