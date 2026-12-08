//! Motor AVIP determinista en Rust (aritmética de punto fijo).
//!
//! Port de `reputation-engine.service.ts` (monorepo coreV) con la corrección del
//! decay de la sección 6.7 del plan: `lastEventDays` real calculado desde
//! `block_timestamp` de los `CanonicalEvent`s — no el bug de la versión TS donde el
//! decay nunca se invoca.

pub mod engine;
pub mod fixed_math;
pub mod normalizer;
pub mod spec;

#[cfg(test)]
mod tests;
