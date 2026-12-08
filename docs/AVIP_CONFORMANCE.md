# AVIP conformance in Rust

## What is verified

`tests/avip_vectors.rs` loads `tests/fixtures/avip-v1.json` — the same
`vectors/v1.json` used by CoreV — and runs the event-based reference evaluator in
`src/avip/spec.rs`. It checks:

- final score, base score and behavioural confidence within `1e-5` absolute;
- every dimension score;
- `entropy_status`;
- rejection of future events.

```bash
cargo test --test avip_vectors
# 2 passed
```

## What is not verified

The **production** Substreams engine in `src/avip/engine.rs` is still the aggregate,
fixed-point evaluator. It does not consume an event stream, and its confidence term is
`(0.7 + 0.3C)²`, not the spec's `C²`. Therefore:

- `src/avip/spec.rs` is a conformance reference, not the production path;
- TS↔Rust conformance is proven at the **reference** level, not at the deployed
  Substreams map level;
- porting the reference to fixed point and wiring `map_events` to it is the next step.

Do not claim that The Graph data service already serves AVIP-SPEC 1.0 scores until that
port is done and tested against a real block.
