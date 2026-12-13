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
