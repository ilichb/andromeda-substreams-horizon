//! andromeda-substreams-horizon — Fase 1 (Core Grant The Graph Horizon)
//!
//! Incremento 1: esqueleto del crate.
//!  - `pb`   : tipos Protobuf generados para `CanonicalEvent` / `CanonicalEvents`.
//!  - `governor` : bindings ABI generados para los eventos del Governor de Arbitrum DAO.
//!
//! Incrementos posteriores (no incluidos aún):
//!  - módulo `map_events` (Substreams, compila a wasm32-unknown-unknown)
//!  - motor AVIP determinista en punto fijo (`avip/`)

pub mod pb {
    include!(concat!(env!("OUT_DIR"), "/andromeda.avip.v1.rs"));
}

#[path = "abi/governor.rs"]
pub mod governor;
