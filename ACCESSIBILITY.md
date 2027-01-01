# Accessibility

How this repository approaches accessibility: what it emits that people read, the standard we
aim at, the evidence that exists today and what it does not cover, the barriers we know about,
and how to report one. It is a working agreement for contributors, maintainers and coding agents.
It is not a conformance claim, an Accessibility Conformance Report or a VPAT, and it is not legal
advice.

Adapted from the [ACCESSIBILITY.md template](https://github.com/mgifford/ACCESSIBILITY.md)
(MIT).

## Project information

| Field | Value |
|---|---|
| Project | ikigai-agent: agents that run as WebAssembly guests, as Rust crates |
| Published at | not published: a scaffold |
| Owner | the maintainers of this repository |
| Report a barrier | [a GitHub issue](https://github.com/ikigai-rs/ikigai-agent/issues/new) |
| Private channel | [private vulnerability reporting](https://github.com/ikigai-rs/ikigai-agent/security/advisories/new), for anything security-sensitive |
| Target | WCAG 2.2 Level AA, for any page or terminal that presents this output |
| Status | Evaluation in progress. No conformance claim. |
| Last reviewed | 2026-12-31 |
| Next review | when a crate first emits a sentence a person reads |

## Commitment

A person decides what an agent may do, and answers it when it asks for more. They may do that through
a screen reader, in a terminal or on a page. So a request has to say in plain words what is being
asked for and what granting it would allow, and never carry that in layout, color or a symbol alone.

## Scope

### In scope

Nothing is emitted yet. As the crates add output people read, each kind is listed here with its form
and its test:

- what an agent asks a person for, and the refusal that led to it;
- the record of a run: what it read, what it wrote and what it was refused;
- the sentences that refuse a task that is not written correctly.

### Not currently in scope

What a model writes: an agent passes it on as it came. How a host presents it is that host's to
cover. Text from a model or a source is still cleared of terminal control characters before a
terminal shows it.

## The rules that output follows

When output arrives, it follows the rules ikigai's other crates follow: one sentence per refusal that
names what was wrong and what to do; no meaning carried by color, symbols or alignment alone; no
terminal control characters from untrusted input; American English.

## Conformance status

No conformance claim. There is no output to evaluate yet.

## Evidence

| Check | Result | Evidence |
|---|---|---|
| Refusal sentences pinned by tests | Blocked | no crate emits a refusal yet |
| Text read by a screen reader | Blocked | nothing to read yet; no screen-reader session has been run |

## Known limitations

None known, because nothing is emitted yet.

## Contributor requirements

A pull request that adds output people read lists it under "In scope" above, pins it in a test,
and fills the pull request's `## Accessibility` section with a result for every check: Pass, Fail
or Blocked, with its evidence.

## Reporting a barrier

[Open an issue](https://github.com/ikigai-rs/ikigai-agent/issues/new) and put "accessibility"
in its title. Useful details: what you were trying to do, what happened and what you expected,
whether you found a way around it, and your tools and any assistive technology, if you are
comfortable sharing them. You never need to disclose a disability.

Anything security-sensitive, or anything you would rather not post publicly, goes through
[private vulnerability reporting](https://github.com/ikigai-rs/ikigai-agent/security/advisories/new).
If neither route works for you, say so in whichever you can reach and we will find another.

## Ownership and review

The maintainers of this repository own this file and review it whenever a crate first emits
output people read.

### Change history

- 2026-12-31: first version, for the scaffold.

## References

- [WCAG 2.2](https://www.w3.org/TR/WCAG22/)
- [ikigai-cli's ACCESSIBILITY.md](https://github.com/ikigai-rs/ikigai-cli/blob/main/ACCESSIBILITY.md), the model this file follows
