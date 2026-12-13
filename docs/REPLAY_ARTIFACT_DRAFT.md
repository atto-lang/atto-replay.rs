# Draft: versioned deterministic replay artifact

Status: proposed contract, not a released wire format or runtime capability. Main currently compares four-field TSV transcripts; PR #5 proposes the incremental fail-sticky cursor and incorporates the bounded comparison work of #4. Preserve that API and CLI behavior.

## Distinguish replay modes

- Transcript comparison: compare expected and observed semantic events; no execution.
- Logical replay: a compatible runtime consumes recorded scheduling choices and controlled external inputs, checks legal eligibility, executes transitions, and compares observed events.
- Machine replay: an optional provider such as Volucro restores compatible machine state and supplies environment-level recording/replay. This is a separate capability and does not automatically provide semantic equivalence.
- Antithesis may independently exercise whole deployments; accept its results as external evidence with provenance, not as a guarantee of Atto logical replay.

## Proposed artifact envelope (v1 design)

A versioned manifest refers to immutable, bounded streams. Required logical fields:

| Field | Meaning |
| --- | --- |
| format_version / event_schema_version | reject unknown major or unsupported schema |
| source_tree / guest_build_digest | exact source and executable identity |
| backend / runtime_build_digest / adapter_version | replay compatibility tuple |
| scenario_digest / config_digest | identity of fixture and declared environment |
| seed / rng_algorithm_version | diagnostic reproduction metadata, not authoritative replay |
| capabilities / environment_identity | declared controlled sources of nondeterminism and provider identity |
| event_count / choice_count / stream_digests | exact lengths and cryptographic content digests |
| terminal_outcome / property_id | expected observed failure or successful completion |
| parent_artifact_digest / prefix_length (optional pair) | explicit branch lineage |

Use canonical byte encoding and SHA-256 for content identity; freeze encoding and test vectors only after cross-backend review. Manifest metadata is not an attestation. Verify actual stream contents, compatibility and provenance separately. No executable commands, ambient credentials or automatically restored untrusted machine images.

## Logical streams

Keep observations distinct from driving choices. Existing TSV may serve as an observation projection (sequence, actor, kind, value), not a complete recording format. Logical IDs are allocated from stable creation identity and generation, never addresses. A choice records ordinal, logical time, choice class, stable selected ID and canonical enabled-set identity. External result records refer to a specific authorized request identity and contain bounded typed data or references to verified fixture content. Observation records describe logical transition outcome; do not normalize away semantic differences.

Candidate event families: actor spawn/exit, generation, admission/delivery, dispatch, explicit suspend/resume, cancellation, timer, virtual I/O completion, supervisor/control notice and assertion outcome. Backend spec decides legality; do not inject observations as if they were authorized runtime operations.

## Replay state machine

Validate complete artifact and exact compatibility before guest execution. For each step:
1. Runtime computes eligible choices using current state.
2. Check recorded choice and enabled-set identity; reject missing or illegal choice without dispatch.
3. Execute the selected authorized transition under adapter control.
4. Compare observed event(s) with recorded sequence via the sticky cursor; on first mismatch stop and retain index and expected/actual identity.
5. At completion require all required streams consumed and expected terminal outcome observed.

A mismatch is sticky; no retry, fallback to live inputs, implicit skip or prefix-only success. Distinguish invalid artifact, incompatible build, unsupported capability, incomplete run and semantic divergence. A replay matching an original failing assertion reproduces the failure, not a passing test. Distinguish execution reproduction from cross-backend differential comparison (the latter intentionally uses different build identities).

## Branching and snapshots

Initially reconstruct a state by rerunning a compatible build against an exact verified prefix. Fork only at explicit legal choice boundaries, record parent digest and consumed prefix, and require matching observations before branching. Snapshot references are optional provider-specific records: identity of environment image, runtime, state generation, captured streams and integrity digest. No claim of arbitrary snapshot portability. Provider restores must be isolated and explicitly authorized.

## Resource and confidentiality rules

Keep the existing 1 MiB per input limit for TSV. New parsers require explicit versioned ceilings for total bytes, records, field sizes, nesting and referenced content; reject over-budget input before unbounded allocation. Reject malformed/ambiguous encodings, duplicate manifest fields, unknown required types, inconsistent counts/digests, missing terminal evidence and trailing data. Treat replay inputs as data, not shell scripts or permission grants. Use test fixtures for captured values by default; sensitive production payloads require explicit opt-in, scoped access and retention. Redacted/incomplete input cannot be advertised as exact replay.

## Acceptance and formal obligations

- Roundtrip canonical vectors including empty streams (valid only with legitimate terminal evidence), one event and boundary counts.
- Reject unknown version, wrong build, wrong capability, changed digest, truncation, reordering, duplicate fields and over-budget records.
- Check zero/one/many legal enabled choices, absent selected ID, generation mismatch, virtual time regression and missing/extra event.
- Prove within explicit finite bounds: no unauthorized transition; cursor monotonicity; first mismatch sticky; successful completion implies full consumption and matching terminal outcome. Include mutants for prefix-only pass, ignored illegal choice, skipped mismatch and failure reset.
- Run real compiled guest replay on at least one backend; use formal counterexample fixtures and trace comparison across supported backends. Host comparator and abstract models are not evidence of runtime replay.
- Verify provider snapshots against same compatible identity before any replay success claim.

## Integration order

Depend conceptually on PR #5's cursor and dispatch authority invariants; do not create a competing cursor or replace #4's formal work. Coordinate with atto-test.rs campaign draft and its existing native runner/receipt implementation. This PR is specification-only, independent of cursor implementation merge order; implementation follow-ups should base on the qualified canonical cursor. No runtime hooks, VM snapshot implementation, dependency changes or private-source transfer are part of this draft.

## Property-test reproduction

Persist stable property ID, failure class, generator version and canonical generated inputs alongside original and minimized schedule artifacts. A minimized witness is a separate artifact with parent identity, not an overwrite of the original. Shrink acceptance requires fresh compatible execution observing the same property ID and failure class. Missing precondition, unsupported capability, skipped assertion, timeout and unrelated failure must not count. Cursor PR #5 includes generated host-level comparison coverage; this does not establish runtime replay. Distinguish artifact validation from guest execution and test assertion outcome.

## Experimental Rust binary framing (not a frozen wire specification)

The new `src/artifact.rs` codec uses ATRP followed by version byte 1, an externally supplied 32-byte build identity, a one-byte terminal code (0 pass, 1 fail), and a big-endian u32 step count. Each step has u64 logical time, a u32 enabled count, sorted unique triples of u64 actor/generation/operation IDs, the selected triple, a u32 observation count, and three u32-length-prefixed printable ASCII fields per observation. Strict decoding rejects unknown versions, wrong build identity, invalid choices, time regression, noncanonical fields, truncated data and trailing bytes. Maximum wire size is 1 MiB, maximum steps and per-step event/choice counts are 4096, and maximum field bytes are 256.

This framing is a separate experimental binary representation, not a replacement for the earlier JSON host reference, not a complete runtime capture API, and not an authenticated or tamper-evident artifact. A caller must independently establish the executable and toolchain identity and verify artifact integrity before using recorded inputs. A terminal code is a recorded claim, not an execution verdict. The scheduler must still establish legal dispatch, actual observations and complete execution. No runtime replay support is inferred from parse success. The printable ASCII restriction is a temporary experimental profile, not a language-wide restriction.

The independent `node formal/artifact-wire-reference.mjs` reference executed 512 roundtrips, rejected 95,328 proper truncated prefixes, and rejected 1,035 other negative controls. The Rust test pins the same golden bytes, but Rust execution remains pending. Before stabilizing: add manifest/stream digests and property/generator provenance, establish cross-language golden vector equality through real Rust CI, and bind actual runtime terminal evidence.

### Digest-bound adapter admission (experimental)

`adapter::replay` now requires independent expected build and SHA-256 artifact digests before invoking any runtime boundary. Reject oversized artifacts before hashing, reject digest mismatch before decoding, then require valid canonical framing and build identity. The SHA-256 primitive is reused byte-identically from atto-source.rs at 6ced90bca6592d3863f5ce44694f08484dcc37d4 (blob 636364bd47a05f122c8d90c1e0c9469177cdcaa8); its standard vectors and the independently computed 131-byte fixture digest are Rust test gates. Python hashlib confirmed the fixture digest 7c29bb289572cf1aef0a71b98d441efeffe267224935f73e960bb997d0117250 and detected all 131 single-byte bit flips. The exact SMT abstraction blob 6376adb063351fdb6f5bc34b385db689e4a7cb01 yielded four UNSAT obligations and two SAT controls locally. Not a cryptographic collision proof or actual Rust execution. Expected digests must originate outside the untrusted artifact (e.g. verified manifest); no signed manifest, toolchain provenance, or guest attestation yet.
