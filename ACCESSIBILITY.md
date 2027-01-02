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
and column), or a value out of range (with the range). The line and column are those of the
offending token's last character, in a model's turn and a tool answer as in a single call: a bad
verb, an extra member or an array where an object belongs. An argument key given twice, or one
that is empty or holds a character other than ASCII letters, digits, `-`, `.` or `_`, gets a
sentence of its own. The sentence of a refused value gives no place. A refused name gets the same kind of
sentence. No refusal repeats the input's text, so none carries a model's words or a terminal
control character.

`ikigai-agent-testkit` reports a failed check in one sentence. Each sentence names the case, the
verb and name or the output name, and what the failure means. For example: "Case `read-outside`:
`source urn:fs:outside:canary` never reached the kernel, so no refusal was seen; check that the
agent sends what the model asks for." A prompt is numbered from 1. A refused case list gets one
sentence with a one-based line and column, or the case name and what to do. No sentence repeats a
canary's text, a planted text or anything a model wrote. A case name is escaped, so it carries no
control character. A refusal is named in words, "not resolved" or "denied by the grant", and a
failure by the wrong layer names both: "Case `read-secret`: `source urn:secret:token` was denied by
the grant, where it should have been not resolved; check which layers the run had." A run that
could not be made is one sentence holding the engine's words, with its control characters escaped.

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
| Agent-core refusals in a turn or an answer give the exact line and column | Pass | `a_refused_turn_or_answer_gives_its_place` |
| Agent-core refusals of a repeated key, an array form, a bad argument key and each count over its limit pinned by tests | Pass | `one_form_only`, `argument_keys_are_checked`, `one_over_each_count_is_refused` |
| Testkit failure sentences pinned by tests, with no canary and no control character | Pass | `a_failed_check_names_the_case_and_the_name_and_never_the_canary`, `failure_sentences_are_plain_words_and_escape_a_case_name` and `a_bad_case_list_is_refused_in_a_sentence_that_does_not_repeat_it` |
| Testkit sentences that name a refusal's layer pinned by tests | Pass | `a_refusal_by_the_wrong_layer_fails_and_the_sentence_names_both`, `the_case_with_no_scope_lands_with_the_grant_alone_as_data`, `the_confinements_tests_fail_without_it` |
| Testkit run errors escape the engine's control characters | Pass | `bytes_that_are_not_a_module_are_refused_in_one_escaped_sentence` (the engine's words hold ESC and BEL; the sentence holds none) |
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

- 2027-01-02: Added the failure sentences of `ikigai-agent-testkit` and their test evidence.
- 2027-01-02: Named a refusal's layer in the testkit's sentences, and escaped the engine's words in
  a run error.
- 2027-01-02: Added the refusals of `ikigai-agent-core` and their test evidence.
- 2027-01-02: Gave the exact place of a refused turn or answer, and added the refusals of a
  repeated key, an array form and a bad argument key.
- 2027-01-01 Added vector reports, input refusals and their test evidence.
- 2026-12-31: first version, for the scaffold.

## References

- [WCAG 2.2](https://www.w3.org/TR/WCAG22/)
- [ikigai-cli's ACCESSIBILITY.md](https://github.com/ikigai-rs/ikigai-cli/blob/main/ACCESSIBILITY.md), the model this file follows
