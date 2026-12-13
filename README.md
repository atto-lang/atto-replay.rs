# Find the first divergence in event traces

Compare an expected and an observed event transcript. Report the first changed, missing or extra event with its zero-based position and both records.

## Input

Each non-comment TSV row contains exactly `SEQUENCE`, `ACTOR`, `KIND` and `VALUE`. Sequences must start at zero and advance by one. Actor, kind and value fields are compared as text.

## Run

```sh
cargo run --locked -- examples/expected.tsv examples/observed.tsv
```

Expected stdout:

```text
event 1: expected Some(Event { actor: "beta", kind: "receive", value: "42" }), observed Some(Event { actor: "beta", kind: "receive", value: "41" })
```

The sample exits 1 for divergence. Matching traces exit 0 and invalid inputs exit 2.

Run the Rust tests with `cargo test --locked`.

## Future work

This pass compares saved transcripts. Capturing runtime schedules and driving replay execution are future work.

## Input limits

File inputs must be regular files and are limited to 1 MiB per file.

## CLI layout

The sole package lives at `cli/Cargo.toml` with entry point `cli/src/main.rs`. The root virtual workspace preserves root `cargo run --locked`, `cargo test --locked`, binary names and the existing lockfile. Existing integration tests remain in `tests/` and are explicitly registered. Metadata does not authorize release or MCP registration.

## CLI contract

Current standalone replay compares expected and observed saved transcript files: `cargo run --locked -- EXPECTED OBSERVED`. Exit 0 matching, 1 divergence, 2 invalid input. The [inventory/layout candidate](https://github.com/atto-lang/atto-cli-spec.md/pull/5) lists replay as standalone saved-trace comparison; deterministic runtime capture/execution and launcher registration are not established.

Follow candidate v1 [command inventory](https://github.com/atto-lang/atto-cli-spec.md/blob/35de2dfed406db2ad4b74a78ce99ae7b6ff81362/spec/commands-v1.md), [dispatch](https://github.com/atto-lang/atto-cli-spec.md/blob/35de2dfed406db2ad4b74a78ce99ae7b6ff81362/spec/dispatch-v1.md), [Rust layout](https://github.com/atto-lang/atto-cli-spec.md/blob/35de2dfed406db2ad4b74a78ce99ae7b6ff81362/spec/repository-layout-v1.md), [distribution](https://github.com/atto-lang/atto-cli-spec.md/blob/35de2dfed406db2ad4b74a78ce99ae7b6ff81362/spec/cli-manifest-v1.md) and [conformance](https://github.com/atto-lang/atto-cli-spec.md/blob/35de2dfed406db2ad4b74a78ce99ae7b6ff81362/spec/conformance-v1.md). The [recovered command reference PR](https://github.com/atto-lang/atto-cli-spec.md/pull/6) is a separate draft inventory. Source invocation is README evidence, not a complete parser audit or executed qualification. Component-specific arguments belong to the Rust component; a descriptor or a help response alone is not managed release admission; direct and launcher-mediated real operations require executed positive and negative fixtures. Unsupported/not-executed are not passes.
