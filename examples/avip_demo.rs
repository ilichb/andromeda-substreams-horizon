//! Demo del motor AVIP con datos REALES del Core Governor de Arbitrum DAO.
//!
//! Datos capturados con `substreams run` contra Arbitrum One (ver docs/FASE1_REPORT.md):
//!  - Propuesta 0x857945cf…: bloque 72,951,811 (block_timestamp 1679605512),
//!    proposer did:andromeda:evm:0xf07210273de1ad682650f8e283cbc98778b16652.
//!  - Voto "against" de 0x625021be…: bloque 75,452,638 (block_timestamp 1680230617),
//!    peso 5,350,396,223,639,863,929,795 wei (~5,350 ARB).
//!
//! El normalizer de Arbitrum convierte esos eventos en AVIPNormalizedInput
//! (1 propuesta / 1 voto), y el motor aplica el decay real con `block_timestamp`.

use andromeda_substreams_horizon::avip::engine::{AVIPNormalizedInput, ReputationEngine};

fn print_score(label: &str, input: &AVIPNormalizedInput, eval_ts: u64, last_event_ts: u64) {
    let s = ReputationEngine::calculate_score(input, eval_ts, last_event_ts);
    println!(
        "{label}\n  total={:.2} technical={:.2} governance={:.2} community={:.2}\n  behavioral_confidence={:.4} is_anomaly={}\n",
        s.total, s.technical, s.governance, s.community, s.behavioral_confidence, s.is_anomaly
    );
}

fn main() {
    // Inputs normalizados derivados de los eventos reales (docs/FASE1_REPORT.md):
    //   proposer: 1 propuesta → technical=25, governance=20, community=0, verified=1, milestones=1
    //   votante : 1 voto     → technical=5,  governance=5,  community=4, verified=1, milestones=0
    let proposer = AVIPNormalizedInput::new(25, 20, 0, 1, 1);
    let voter = AVIPNormalizedInput::new(5, 5, 4, 1, 0);

    // Timestamps reales de los eventos (block_timestamp) y de "hoy" (ago-2026)
    // para demostrar el decay temporal CORREGIDO (sección 6.7 del plan).
    let proposal_ts = 1_679_605_512u64;
    let vote_ts = 1_680_230_617u64;
    let eval_now = 1_778_000_000u64;

    println!("=== Motor AVIP (punto fijo) con datos reales del Governor de Arbitrum DAO ===\n");

    println!("[Proposer 0xf072…16652 — 1 propuesta, evaluación en el momento del evento (t=0)]");
    print_score("  Sin decay", &proposer, proposal_ts, proposal_ts);

    println!("[Proposer 0xf072…16652 — evaluación 'hoy', ~1140 días después del evento (decay real)]");
    print_score("  Con decay", &proposer, eval_now, proposal_ts);

    println!("[Votante 0x625021…2fc — 1 voto 'against', evaluación en el momento del evento (t=0)]");
    print_score("  Sin decay", &voter, vote_ts, vote_ts);

    println!("[Votante 0x625021…2fc — evaluación 'hoy', ~1130 días después del evento (decay real)]");
    print_score("  Con decay", &voter, eval_now, vote_ts);

    println!("=== Nota: el motor TS de referencia (con el bug 6.7) SIEMPRE devuelve el caso 'Sin decay', ===");
    println!("=== porque nunca pasa lastEventDays. Aquí el decay queda realmente activo. ===");
}
