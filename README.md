# andromeda-substreams-horizon

Prototipo **Rust/Substreams** de la Fase 1 del Core Grant de Andromeda Core a The
Graph Horizon: indexa eventos de gobernanza **reales** del Governor de Arbitrum DAO
(`ProposalCreated`, `VoteCast`) y los normaliza en `CanonicalEvent` (Protobuf) para
alimentar el motor **AVIP determinista** en Rust, con aritmética de punto fijo.

## Estado

- **Incremento 1 (completado)**: esquema `CanonicalEvent`, ABI del Governor, manifiesto
  `substreams.yaml`, generación de protobuf y bindings, `substreams build`/`pack` OK.
- **Próximos incrementos**: módulo `map_events` (WASM) y motor AVIP en punto fijo.

## Requisitos

- CLI `substreams` v1.21+ (`~/.local/bin`)
- CLI `buf` (requerido por `substreams build`)
- Rust toolchain con target `wasm32-unknown-unknown`

## Build

```bash
cargo build --release --target wasm32-unknown-unknown
substreams build      # valida manifiesto + protobufs + binario, genera .spkg
substreams pack       # empaqueta andromeda-substreams-horizon-v0.1.0.spkg
```

## Nota de red

Este prototipo indexa exclusivamente **Arbitrum One (mainnet)**, en modo solo lectura.
No se usa Arbitrum Sepolia ni ningún camino de testnet: Substreams solo lee eventos, no
envía transacciones, y el Governor real del DAO de Arbitrum no existe en Sepolia. El
`initialBlock: 72813216` en `substreams.yaml` corresponde al día del deploy/airdrop en
Arbitrum One.
