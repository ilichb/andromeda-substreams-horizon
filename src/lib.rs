//! andromeda-substreams-horizon — Fase 1 (Core Grant The Graph Horizon)
//!
//! Módulo Substreams `map_events`: indexa eventos de gobernanza reales del
//! Governor de Arbitrum DAO (ProposalCreated, VoteCast) como `CanonicalEvent`,
//! y motor AVIP determinista en punto fijo (`avip/`).

pub mod avip;
mod canonical_event;
mod map_events;

#[cfg(test)]
mod test_utils;

pub mod pb {
    include!(concat!(env!("OUT_DIR"), "/andromeda.avip.v1.rs"));
}

#[path = "abi/governor.rs"]
pub mod governor;

pub use map_events::map_events;

// Inicialización requerida por substreams-ethereum (getrandom en wasm32).
substreams_ethereum::init!();

