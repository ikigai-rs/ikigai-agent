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

Status: scaffold. The design is being written. Nothing is built and nothing is published.

## License

MIT OR Apache-2.0.
