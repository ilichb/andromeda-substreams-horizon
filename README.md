# andromeda-substreams-horizon

Cargo workspace with two crates + a reference Solidity contract for Andromeda Core ×
The Graph Horizon:

- **`andromeda-substreams-horizon`** — Substreams module that indexes **real** governance
  events from the Arbitrum DAO Governor (`ProposalCreated`, `VoteCast`) as
  `CanonicalEvent` (Protobuf), plus the deterministic **AVIP engine** in Rust
  (fixed-point, bit-identical across machines) and the Arbitrum normalizer.
- **`andromeda-crypto`** — `no_std`/wasm32 cryptography crate: Merkle tree keccak256
  (domain-separated) and ed25519 signing.
- **`contracts/`** — reference Solidity: `MerkleVerifier` (synchronized 1:1 with
  `andromeda_crypto::verify`) and `AVIPDataService` (Phase 2 design, **not deployed**).

## Phases / Roadmap

### Phase 1 — Codesign of Substreams (weeks 1–4) ✅ COMPLETE

Schema, module and deterministic engine verified with **real Arbitrum One data**
(first on-chain proposal, block **72,951,811**). Full evidence in `docs/FASE1_REPORT.md`.
Known Phase-1 limitations (λ_neg not wired, no vote_weight weighting) were **resolved
in Phase 2 Block A**.

### Phase 2 — AVIP Data Service (weeks 5–8) ✅ COMPLETE (Block A + Block B design); deployment blocked by GIP-0066

- **Block A (complete)**: `λ_neg` wired end-to-end, `vote_weight` weighting,
  **C² applied** (audit fix: `total = base·confidence²`, diverging deliberately from the
  reference TS bug), `andromeda-crypto` (Merkle + ed25519), Merkle batch root in
  `map_events`, `ProofOfService` (proto + deterministic signature). **41/41 workspace
  tests** + **2 adversarial Merkle tests** (domain separation, CVE-2012-2459 padding).
- **Block B (design, not deployed)**: `docs/PHASE2_DESIGN.md` +
  `contracts/AVIPDataService.sol`. Deployment requires the final **GIP-0066**
  specification from The Graph Foundation.
- **Cross-language Merkle test**: fixtures generated in Rust
  (`cargo run --example gen_merkle_fixtures`) validated in Solidity
  (`forge test`) — 10 legitimate + 20 tampered cases.
- **Block C (pending)**: testnet Horizon, external audit ($8,000), dispute simulation.

### Phase 3 — Horizon Pilot (weeks 9–12) ⏳ NOT STARTED

Testing with 2–3 selected Indexers, dispute flow validation, Merkle aggregator
decentralization.

### Phase 4 — Production & Trust Index (month 4+) ⏳ NOT STARTED

Mainnet deployment, Andromeda Trust Index on The Graph Explorer.

## Requirements

- Substreams CLI v1.21+ (`~/.local/bin`)
- `buf` CLI (required by `substreams build`)
- Rust toolchain with the `wasm32-unknown-unknown` target
- Foundry (`forge`) — only for the Solidity reference contracts and the cross-language test

## Build & Test

```bash
# Rust workspace
cargo build --workspace
cargo test --workspace          # 41/41 tests (13 andromeda-crypto + 23 lib + 5 integration)

# Substreams package
cargo build --release --target wasm32-unknown-unknown
substreams build                # validates manifest + protobufs + binary, generates .spkg
substreams pack

# Solidity (reference) + cross-language Merkle test
forge build
forge test                      # verifies Rust↔Solidity Merkle sync (test/fixtures/merkle.json)
cargo run --example gen_merkle_fixtures   # regenerates the fixtures
```

## Design docs

- `docs/PHASE2_DESIGN.md` — Data Service design: contract, TAPv2 85/15 flow, Merkle
  anchoring, GIP-0066 risks.
- `docs/FASE1_REPORT.md` — Phase 1 end-to-end evidence (real blocks, scores).
- `docs/AVIP_CONFORMANCE.md` — event-based reference vs the production aggregate engine.

## Contract status

`contracts/AVIPDataService.sol` is a **speculative reference design** (hypothetical
Horizon base contracts per GIP-0066) — **NOT deployed to production** and not to be
used as such. `contracts/MerkleVerifier.sol` holds the single source of truth for
on-chain Merkle verification.

## What's missing / Pending

### Owner: Ilich / team (user-side tasks)
- **Task 3** — Executive summary for The Graph Foundation (corrected claims: no native
  slashing, no TAPv2 integration — both are *designs* pending implementation).
- **Task 4** — Live demo (Substreams run + engine + Merkle proof + Solidity verification
  + ed25519 ProofOfService) — 3–5 min video or runnable script.
- **Task 5** — Indexer pilot prep: registration docs, deployment script (testnet), success
  criteria, outreach to Indexers.

### External dependencies (Block C)
- Horizon testnet availability + final **GIP-0066** spec from The Graph Foundation.
- Formal answer to the Core Grant proposal ($55K).
- External security audit ($8K budgeted).

### Repo / CI
- **CI workflow not created yet** (pending approval per project rules): would run
  `cargo test --workspace` + `forge test` on GitHub Actions.
- Minor: the "2,906 votes" figure in reports refers to `VoteCast` events **detected via
  RPC** for the first proposal; the `substreams run` demo processed specific blocks.


## Network note

This prototype indexes **exclusively Arbitrum One (mainnet)**, in read-only mode.
Arbitrum Sepolia and any testnet path are not used: Substreams only reads events and does
not send transactions, and the real Arbitrum DAO Governor does not exist on Sepolia. The
`initialBlock: 72813216` in `substreams.yaml` corresponds to the day of the
deploy/airdrop on Arbitrum One.


