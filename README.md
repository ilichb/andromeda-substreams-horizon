# andromeda-substreams-horizon

Rust/Substreams prototype for **Phase 1** of Andromeda Core's Core Grant to The Graph
Horizon: it indexes **real** governance events from the Arbitrum DAO Governor
(`ProposalCreated`, `VoteCast`) and normalizes them into `CanonicalEvent` (Protobuf) to
feed the deterministic **AVIP engine** in Rust, using fixed-point arithmetic.

## Phases / Roadmap

### Phase 1 — Codesign of Substreams (weeks 1–4) ✅ COMPLETE

**Completed**

- **Increment 1** — `CanonicalEvent` schema, Governor ABI, `substreams.yaml` manifest,
  protobuf and bindings generation, `substreams build`/`pack` OK.
- **Increment 2** — `map_events` module (decodes real `ProposalCreated`/`VoteCast` from
  the Arbitrum DAO Governors) and the fixed-point AVIP engine with the **decay bug
  corrected** (section 6.7 of the plan), plus the Arbitrum normalizer. **22 tests pass**,
  including direct tests for the log-decoding layer with `ethabi` fixtures and the
  `uint256` high-bit edge case. Builds to `wasm32-unknown-unknown`.
- **Increment 3** — End-to-end run on **real Arbitrum One data** (`substreams run`,
  Pinax endpoint): first on-chain proposal of the Core Governor, block **72,951,811**
  (`ProposalCreated`) and block **75,452,638** (`VoteCast`), decoded into real
  `CanonicalEvent`s. `AVIPScore` computed with the fixed-point engine
  (`examples/avip_demo`, inputs derived from the real events through
  `ArbitrumNormalizer::normalize`). Full evidence in `docs/FASE1_REPORT.md`.

**Known limitations (Phase 1, deliberate)**

- Asymmetric decay (`λ_neg = 0.003`) is implemented and tested at function level but
  **not wired end-to-end**: `calculate_score` uses `λ_pos` for all dimensions (same as
  the reference TypeScript engine). Needs a defined "negative event" signal.
- The normalizer counts proposals/votes only; `vote_weight` and `outcome` are captured
  in the `CanonicalEvent` but **not yet weighted** (planned for Phase 2).
- ARB `Transfer` events (stake/community signal) are not indexed yet.
- `substreams run` requires a Substreams API key (Pinax/StreamingFast) for Arbitrum One.

### Phase 2 — AVIP Data Service (weeks 5–8) 🔨 IN PROGRESS (design done; deployment blocked by GIP-0066)

- **Block A (complete)**: `λ_neg` wired end-to-end, `vote_weight` weighting, crate
  `andromeda-crypto` (Merkle keccak256 + ed25519 signing), Merkle batch root in
  `map_events`, `ProofOfService` (proto + deterministic signature). 39/39 workspace tests.
- **Block B (design delivered, not deployed)**: `docs/PHASE2_DESIGN.md` +
  `contracts/AVIPDataService.sol` (reference skeleton). Deployment requires the final
  GIP-0066 specification from The Graph Foundation.
- **Block C (pending)**: testnet Horizon, external audit ($8,000), dispute simulation.

### Phase 3 — Horizon Pilot (weeks 9–12) ⏳ NOT STARTED

- Testing with 2–3 selected Indexers, dispute flow validation, determinism audits,
  Merkle aggregator decentralization.

### Phase 4 — Production & Trust Index (month 4+) ⏳ NOT STARTED

- Mainnet deployment, Andromeda Trust Index on The Graph Explorer.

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

