//! Demo del motor AVIP con datos REALES del Core Governor de Arbitrum DAO.
//!
//! Los `CanonicalEvent`s de abajo fueron capturados con `substreams run` contra
//! Arbitrum One (ver docs/FASE1_REPORT.md):
//!  - Propuesta 0x857945cf…: bloque 72,951,811 (block_timestamp 1679605512),
//!    proposer did:andromeda:evm:0xf07210273de1ad682650f8e283cbc98778b16652.
//!  - Voto "against" de 0x625021be…: bloque 75,452,638 (block_timestamp 1680230617),
//!    peso 5,350,396,223,639,863,929,795 wei (~5,350 ARB).
//!
//! El pipeline es: CanonicalEvents REALES → ArbitrumNormalizer::normalize → motor
//! AVIP en punto fijo con decay real (block_timestamp).

use andromeda_substreams_horizon::avip::engine::ReputationEngine;
use andromeda_substreams_horizon::avip::normalizer::ArbitrumNormalizer;
use andromeda_substreams_horizon::pb::{CanonicalEvent, EventMetadata};

const PROPOSER: &str = "did:andromeda:evm:0xf07210273de1ad682650f8e283cbc98778b16652";
const VOTER: &str = "did:andromeda:evm:0x625021be5903cde8a394e02ea8d597d5054c02fc";
const GOVERNOR: &str = "0xf07ded9dc292157749b6fd268e37df6ea38395b9";
const PROPOSAL_ID: &str = "0x857945cfc24b65bc2a56203fb294e752c38f63a95c66a8c03a005218765544e3";

/// `CanonicalEvent` real del ProposalCreated (bloque 72,951,811).
fn proposal_event() -> CanonicalEvent {
    CanonicalEvent {
        chain: "arbitrum-one".to_string(),
        tx_hash: "0x91226f5bfad5d1c0911ed590287734241f6b3101d8b60970911987dfa74fe37e".to_string(),
        block_number: 72_951_811,
        block_timestamp: 1_679_605_512,
        wallet: PROPOSER.to_string(),
        action: "governance.propose".to_string(),
        metadata: Some(EventMetadata {
            proposal_id: PROPOSAL_ID.to_string(),
            vote_weight: String::new(),
            outcome: String::new(),
            contract_address: GOVERNOR.to_string(),
            log_index: 0,
        }),
    }
}

/// `CanonicalEvent` real del VoteCast (bloque 75,452,638).
fn vote_event() -> CanonicalEvent {
    CanonicalEvent {
        chain: "arbitrum-one".to_string(),
        tx_hash: "0x6378bb749d45bec4d8bdf54034d42299267b0bfff4f6943fec4aa8e9637ed417".to_string(),
        block_number: 75_452_638,
        block_timestamp: 1_680_230_617,
        wallet: VOTER.to_string(),
        action: "governance.vote".to_string(),
        metadata: Some(EventMetadata {
            proposal_id: PROPOSAL_ID.to_string(),
            vote_weight: "5350396223639863929795".to_string(),
            outcome: "against".to_string(),
            contract_address: GOVERNOR.to_string(),
            log_index: 0,
        }),
    }
}

fn print_score(label: &str, input: &andromeda_substreams_horizon::avip::engine::AVIPNormalizedInput, eval_ts: u64, last_event_ts: u64) {
    let s = ReputationEngine::calculate_score(input, eval_ts, last_event_ts);
    println!(
        "{label}\n  total={:.2} technical={:.2} governance={:.2} community={:.2}\n  behavioral_confidence={:.4} is_anomaly={}\n",
        s.total, s.technical, s.governance, s.community, s.behavioral_confidence, s.is_anomaly
    );
}

fn main() {
    // CanonicalEvents REALES capturados con `substreams run` (bloques 72,951,811 y 75,452,638).
    let events = vec![proposal_event(), vote_event()];

    // PIPELINE REAL: los eventos pasan por ArbitrumNormalizer::normalize (no se teclean inputs).
    let proposer = ArbitrumNormalizer::normalize(&events, PROPOSER);
    let voter = ArbitrumNormalizer::normalize(&events, VOTER);

    println!("=== Motor AVIP (punto fijo) con datos reales del Governor de Arbitrum DAO ===\n");
    println!(
        "[Inputs normalizados desde CanonicalEvents reales]\n  proposer: technical={} governance={} community={} verified={} milestones={}\n  votante : technical={} governance={} community={} verified={} milestones={}\n",
        proposer.technical, proposer.governance, proposer.community, proposer.verified_count, proposer.total_milestones,
        voter.technical, voter.governance, voter.community, voter.verified_count, voter.total_milestones,
    );

    let proposal_ts = 1_679_605_512u64; // block_timestamp real del ProposalCreated
    let vote_ts = 1_680_230_617u64; // block_timestamp real del VoteCast
    let eval_now = 1_778_000_000u64; // evaluación "hoy" (ago-2026) para mostrar decay real

    println!("[Proposer 0xf072…16652 — evaluación en el momento del evento (t=0)]");
    print_score("  Sin decay", &proposer, proposal_ts, proposal_ts);

    println!("[Proposer 0xf072…16652 — evaluación 'hoy', ~1140 días después del evento (decay real)]");
    print_score("  Con decay", &proposer, eval_now, proposal_ts);

    println!("[Votante 0x625021…2fc — evaluación en el momento del evento (t=0)]");
    print_score("  Sin decay", &voter, vote_ts, vote_ts);

    println!("[Votante 0x625021…2fc — evaluación 'hoy', ~1130 días después del evento (decay real)]");
    print_score("  Con decay", &voter, eval_now, vote_ts);

    println!("=== Nota: el motor TS de referencia (con el bug 6.7) SIEMPRE devuelve el caso 'Sin decay', ===");
    println!("=== porque nunca pasa lastEventDays. Aquí el decay queda realmente activo. ===");
}

