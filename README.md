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

The library also exposes `read_trace`, `first_difference`, and `ReplayCursor` for host runtime adapters. The cursor checks observations in order, latches the first mismatch, and rejects an incomplete transcript at finish. `peek()` exposes the next expected observation; it is not an execution authorization.

The VM must still validate dispatch eligibility and generation, serialize observations in logical order, and stop on divergence. Capturing runtime schedules, recording external inputs, injecting replay stimuli, and driving real backend execution remain future work. The cursor does not provide those guarantees.

## Input limits

File inputs must be regular files and are limited to 1 MiB per file.

## VM dispatch composition (bounded reference)

`node formal/dispatch-replay-composition.mjs` exhausts every transcript of length 0..3 over two slots, two generations and two dispatch slices. A serialized VM admission first checks phase, readiness and exact actor/slice identity; only then may it compare the next recorded dispatch. An eligible mismatch latches replay failure before any execution claim, whereas denied proposals cannot consume trace entries. Matching replay events do not grant eligibility. Accepted physical work must still complete against its exact identity after divergence or retirement; close cannot publish while physical execution debt remains. The model abstracts the atomic admission boundary, not a distributed protocol, real worker scheduling, fairness, I/O drainage or guest execution. Its nine faulty variants must each produce a counterexample.
