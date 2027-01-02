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
| Published at | unpublished |
| Owner | the maintainers of this repository |
| Report a barrier | [a GitHub issue](https://github.com/ikigai-rs/ikigai-agent/issues/new) |
| Private channel | [private vulnerability reporting](https://github.com/ikigai-rs/ikigai-agent/security/advisories/new), for anything security-sensitive |
| Target | WCAG 2.2 Level AA, for any page or terminal that presents this output |
| Status | Evaluation in progress. No conformance claim. |
| Last reviewed | 2027-01-02 |
| Next review | when a crate adds or changes output people read |

## Commitment

A person decides what an agent may do, and answers it when it asks for more. They may do that through
a screen reader, in a terminal or on a page. So a request has to say in plain words what is being
asked for and what granting it would allow, and never carry that in layout, color or a symbol alone.

## Scope

### In scope

The [vector append check](pieces/vector-append-check) returns a JSON report and offers a plain
text rendering. The first line states the verdict in words. Each section gives row counts and
identifies any moved, changed or removed rows by zero-based index. Plain member changes follow.
The text quotes member names and escapes control characters. A refusal names the before or after
file, gives a one-based location and suggests a correction.

`ikigai-agent-core` refuses a task, a model's turn, a tool call or a tool answer in one sentence
that names which input, what was wrong and what to do: too large (with the byte limit), too deep
(with a one-based byte and the level limit), not JSON of the expected form (with a one-based line
and column), or a value out of range (with the range). A refused name gets the same kind of
sentence. No refusal repeats the input's text, so none carries a model's words or a terminal
control character.

### Not currently in scope

What a model writes: an agent passes it on as it came. How a host presents it is that host's to
cover. Text from a model or a source is still cleared of terminal control characters before a
terminal shows it.

## The rules that output follows

Output follows the rules ikigai's other crates follow: one sentence per refusal that
names what was wrong and what to do; no meaning carried by color, symbols or alignment alone; no
terminal control characters from untrusted input; American English.

## Conformance status

Evaluation is in progress. No conformance claim.

## Evidence

| Check | Result | Evidence |
|---|---|---|
| Refusal sentences pinned by tests | Pass | `refusals_locate_the_file_and_the_problem`, `whole_numbers_beyond_64_bits_are_refused`, `depth_65_in_child_on_two_mib_stack` and `invalid_utf8_is_located` |
| Verdict and counts in words without layout cues | Pass | `append_and_object_member_order` and `text_is_linear_and_escapes_untrusted_names` |
| Terminal controls escaped in plain text | Pass | `text_is_linear_and_escapes_untrusted_names` |
| Agent-core refusal sentences pinned by tests | Pass | `a_malformed_tool_call_is_refused_at_its_place`, `values_out_of_range_are_refused_in_words`, `too_large_is_refused_before_parsing`, `too_deep_is_refused_before_parsing` and `malformed_names_are_refused` |
| Agent-core refusals never repeat the input or carry control characters | Pass | `a_refusal_never_repeats_the_input` |
| Text read by a screen reader | Blocked | No screen-reader session has been run. |

## Known limitations

A long list of moved rows can be repetitive when read aloud. The tests check the sentences
and their order. They do not evaluate speech or how a host presents decoded JSON strings.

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

- 2027-01-02: Added the refusals of `ikigai-agent-core` and their test evidence.
- 2027-01-01 Added vector reports, input refusals and their test evidence.
- 2026-12-31: first version, for the scaffold.

## References

- [WCAG 2.2](https://www.w3.org/TR/WCAG22/)
- [ikigai-cli's ACCESSIBILITY.md](https://github.com/ikigai-rs/ikigai-cli/blob/main/ACCESSIBILITY.md), the model this file follows
