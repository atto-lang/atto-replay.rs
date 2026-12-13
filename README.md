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


<!-- atto-cli-bootstrap:begin -->

## AttoLang CLI component

AttoLang deterministic execution replay CLI.

### Responsibilities

Compare and reproduce captured execution decisions.

### Command-line interface

Target launcher interface:

```bash
atto replay --help
```

Command availability depends on implementation,
launcher registration and release qualification.

### Architecture requirements

- All user-facing executables must be written in Rust.
- Use flags-2-env for command-line argument parsing.
- Maintain a versioned .cli-flags.toml.
- Use atto-cli-core.rs for shared CLI infrastructure.
- Support independent installation and versioning.
- Support delegation from the canonical atto launcher.
- Preserve argument ordering, boundaries and exit codes.
- Do not require Python for CLI execution.
- Preserve explicit error handling.
- Reject unsupported operations instead of silently succeeding.

### Installation and distribution

Qualified components should support:

- Atto managed component catalogs.
- Versioned HTTPS release archives.
- Homebrew, where an approved package exists.
- Local Rust source builds.

Installation instructions must distinguish available
release channels from planned distribution methods.

### Testing and conformance

Maintain appropriate:

- Rust unit tests.
- Integration tests.
- CLI argument parsing tests.
- Positive and negative acceptance tests.
- Property-based tests.
- Direct executable conformance tests.
- Launcher-mediated conformance tests.
- Cross-backend equivalence tests.
- Formal models and verification where applicable.

Tests must distinguish:

- PASSED
- FAILED
- UNSUPPORTED
- NOT_EXECUTED
- INCONCLUSIVE

A source-only check, skipped test or zero-step CI
workflow does not establish executable conformance.

### Repository metadata

| Property | Desired value |
| --- | --- |
| Repository | atto-lang/atto-replay.rs |
| Language | Rust |
| Category | deterministic-replay |
| Homepage | https://atto-lang.github.io |
| Topics | atto-lang, rust, cli, developer-tools, deterministic-replay |

### Related repositories

- [AttoLang](https://github.com/atto-lang)
- [atto-cli](https://github.com/atto-lang/atto-cli)
- [atto-cli-core.rs](https://github.com/atto-lang/atto-cli-core.rs)
- [atto-spec](https://github.com/atto-lang/atto-spec)
- [atto-cli-spec.md](https://github.com/atto-lang/atto-cli-spec.md)
- [atto-cli-conformance](https://github.com/atto-lang/atto-cli-conformance)
- [atto-platform-conformance](https://github.com/atto-lang/atto-platform-conformance)
- [atto-tooling-conformance](https://github.com/atto-lang/atto-tooling-conformance)
- [atto-formal-verification](https://github.com/atto-lang/atto-formal-verification)
- [flags-2-env](https://github.com/flags-2-env/flags-2-env)

### Implementation status

Consult the repository implementation, exact-commit
test evidence and qualified release catalog.

This documentation does not independently establish
feature availability or backend parity.

<!-- atto-cli-bootstrap:end -->
