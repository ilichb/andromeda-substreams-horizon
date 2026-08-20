# andromeda-substreams-horizon

Rust/Substreams prototype for **Phase 1** of Andromeda Core's Core Grant to The Graph
Horizon: it indexes **real** governance events from the Arbitrum DAO Governor
(`ProposalCreated`, `VoteCast`) and normalizes them into `CanonicalEvent` (Protobuf) to
feed the deterministic **AVIP engine** in Rust, using fixed-point arithmetic.

## Status

- **Increment 1 (complete)**: `CanonicalEvent` schema, Governor ABI, `substreams.yaml`
  manifest, protobuf and bindings generation, `substreams build`/`pack` OK.
- **Next increments**: `map_events` module (WASM) and the fixed-point AVIP engine.

## Requirements

- Substreams CLI v1.21+ (`~/.local/bin`)
- `buf` CLI (required by `substreams build`)
- Rust toolchain with the `wasm32-unknown-unknown` target

## Build

```bash
cargo build --release --target wasm32-unknown-unknown
substreams build      # validates manifest + protobufs + binary, generates .spkg
substreams pack       # packages andromeda-substreams-horizon-v0.1.0.spkg
```

## Network note

This prototype indexes **exclusively Arbitrum One (mainnet)**, in read-only mode.
Arbitrum Sepolia and any testnet path are not used: Substreams only reads events and does
not send transactions, and the real Arbitrum DAO Governor does not exist on Sepolia. The
`initialBlock: 72813216` in `substreams.yaml` corresponds to the day of the
deploy/airdrop on Arbitrum One.

