//! Test de integración del pipeline AVIP: `CanonicalEvent`s (como los que
//! produce `map_events`) → normalizer de Arbitrum → motor AVIP determinista.
//!
//! Los `CanonicalEvent`s del fixture replican la forma exacta del output del
//! módulo Substreams (wallet `did:andromeda:evm:0x...`, action, block_timestamp).

use andromeda_substreams_horizon::avip::engine::ReputationEngine;
use andromeda_substreams_horizon::avip::fixed_math::{Q, Q0};
use andromeda_substreams_horizon::avip::normalizer::ArbitrumNormalizer;
use andromeda_substreams_horizon::pb::{CanonicalEvent, EventMetadata};

const WALLET: &str = "did:andromeda:evm:0xabcdef1234567890abcdef1234567890abcdef12";
const OTHER_WALLET: &str = "did:andromeda:evm:0x1111111111111111111111111111111111111111";

fn event(action: &str, block_ts: u64, proposal_id: &str, wallet: &str) -> CanonicalEvent {
    CanonicalEvent {
        chain: "arbitrum-one".to_string(),
        tx_hash: "0xdeadbeef".to_string(),
        block_number: 100_000_000,
        block_timestamp: block_ts,
        wallet: wallet.to_string(),
        action: action.to_string(),
        metadata: Some(EventMetadata {
            proposal_id: proposal_id.to_string(),
            vote_weight: "1000000000000000000000".to_string(), // 1,000 ARB
            outcome: if action == "governance.vote" {
                "for".to_string()
            } else {
                String::new()
            },
            contract_address: "0xf07ded9dc292157749b6fd268e37df6ea38395b9".to_string(),
            log_index: 0,
        }),
    }
}

/// Voto parametrizable (outcome y peso en wei) para tests de Fase 2 (A1/A2).
fn vote_event(outcome: &str, weight_wei: &str, block_ts: u64, wallet: &str) -> CanonicalEvent {
    CanonicalEvent {
        chain: "arbitrum-one".to_string(),
        tx_hash: "0xdeadbeef".to_string(),
        block_number: 100_000_000,
        block_timestamp: block_ts,
        wallet: wallet.to_string(),
        action: "governance.vote".to_string(),
        metadata: Some(EventMetadata {
            proposal_id: "0x1".to_string(),
            vote_weight: weight_wei.to_string(),
            outcome: outcome.to_string(),
            contract_address: "0xf07ded9dc292157749b6fd268e37df6ea38395b9".to_string(),
            log_index: 0,
        }),
    }
}

/// Fixture: una wallet con 2 propuestas y 4 votos (actividad gobernanza real).
fn governance_fixture() -> Vec<CanonicalEvent> {
    vec![
        event("governance.propose", 1_684_000_000, "0x1", WALLET),
        event("governance.propose", 1_684_500_000, "0x2", WALLET),
        event("governance.vote", 1_685_000_000, "0x1", WALLET),
        event("governance.vote", 1_685_100_000, "0x1", WALLET),
        event("governance.vote", 1_685_200_000, "0x2", WALLET),
        event("governance.vote", 1_685_300_000, "0x2", WALLET),
        // Eventos de OTRA wallet: el normalizer debe ignorarlos.
        event("governance.propose", 1_685_400_000, "0x3", OTHER_WALLET),
        event("governance.vote", 1_685_500_000, "0x3", OTHER_WALLET),
    ]
}

#[test]
fn normalizer_produces_expected_input() {
    let events = governance_fixture();
    let input = ArbitrumNormalizer::normalize(&events, WALLET);

    // 2 propuestas + 4 votos de WALLET (1,000 ARB cada voto → total 4,000 ARB → peso=4):
    //   technical  = min(2*25,75) + min(4*5,25)  = 50 + 20          = 70
    //   governance = min(2*20,60) + min(4*5,30) + peso(4) + 10 ambos = 40+20+4+10 = 74
    //   community  = min(4*4,60)  + min(2*10,40) + peso(4) = 16+20+4 = 40
    assert_eq!(input.technical, 70);
    assert_eq!(input.governance, 74);
    assert_eq!(input.community, 40);
    assert_eq!(input.verified_count, 6);
    assert_eq!(input.total_milestones, 2);
    assert_eq!(input.negative_votes, 0);
}

#[test]
fn normalizer_weights_votes_and_counts_against() {
    let events = vec![
        vote_event("against", "20000000000000000000000", 1_684_000_000, WALLET), // 20,000 ARB
        vote_event("against", "3000000000000000000000", 1_684_100_000, WALLET), // 3,000 ARB
        vote_event("for", "999", 1_684_200_000, WALLET), // 0 ARB (peso insignificante)
    ];
    let input = ArbitrumNormalizer::normalize(&events, WALLET);

    assert_eq!(input.negative_votes, 2, "2 votos against deben contarse");
    // Peso total = 23,000 ARB → weight_signal = min(23, 30) = 23; votes = 3
    assert_eq!(input.governance, 15 + 23, "governance = votos(15) + peso(23)");
    assert_eq!(input.community, 12 + 23, "community = votos(12) + peso(23)");
    assert_eq!(input.technical, 15, "technical = votos(15), no pondera por peso");
}

#[test]
fn weighted_votes_increase_governance_score() {
    // Mismo nº de votos, más peso → governance/community más altos (A2).
    let light = vec![vote_event("for", "1000000000000000000000", 1_684_000_000, WALLET)]; // 1,000 ARB
    let heavy = vec![vote_event("for", "1000000000000000000000000", 1_684_000_000, WALLET)]; // 1,000,000 ARB

    let l = ArbitrumNormalizer::normalize(&light, WALLET);
    let h = ArbitrumNormalizer::normalize(&heavy, WALLET);

    assert!(h.governance > l.governance, "más peso debe subir governance");
    assert!(h.community > l.community, "más peso debe subir community");
    assert!(h.governance <= 100 && h.community <= 100, "invariante [0,100]");
}

#[test]
fn normalizer_empty_and_hostile_inputs_clamped() {
    let empty = ArbitrumNormalizer::normalize(&[], WALLET);
    assert_eq!(empty.technical, 0);
    assert_eq!(empty.governance, 0);
    assert_eq!(empty.community, 0);
    assert_eq!(empty.verified_count, 0);

    // 100 propuestas + 100 votos → todas las dimensiones saturan a 100 (clamp).
    let mut big = Vec::new();
    for i in 0..100 {
        big.push(event("governance.propose", 1_680_000_000 + i, &format!("0x{i}"), WALLET));
        big.push(event("governance.vote", 1_680_000_000 + i, &format!("0x{i}"), WALLET));
    }
    let input = ArbitrumNormalizer::normalize(&big, WALLET);
    assert!(input.technical <= 100 && input.technical >= 0);
    assert!(input.governance <= 100 && input.governance >= 0);
    assert!(input.community <= 100 && input.community >= 0);
}

#[test]
fn pipeline_normalizer_to_engine_uses_real_decay() {
    let events = governance_fixture();
    let input = ArbitrumNormalizer::normalize(&events, WALLET);

    let eval_ts = 1_700_000_000u64; // momento de evaluación (bloque actual)
    let last_event_ts = 1_685_300_000u64; // block_timestamp del último evento de WALLET

    let score = ReputationEngine::calculate_score(&input, eval_ts, last_event_ts);

    // Invariante [0,100]
    for v in [score.total, score.technical, score.governance, score.community] {
        assert!(v >= Q0 && v <= Q::from_num(100));
    }
    assert!(!score.is_anomaly);
    assert_eq!(score.decayed_at, eval_ts);

    // El decay REAL reduce el score frente a evaluar en el momento del último evento.
    let no_decay = ReputationEngine::calculate_score(&input, last_event_ts, last_event_ts);
    assert!(
        score.total < no_decay.total,
        "con eventos hace ~170 días el score debe ser menor que con t=0"
    );

    // Determinismo del pipeline completo.
    let score2 = ReputationEngine::calculate_score(&input, eval_ts, last_event_ts);
    assert_eq!(score.total.to_bits(), score2.total.to_bits());
    assert_eq!(score.technical.to_bits(), score2.technical.to_bits());
    assert_eq!(score.behavioral_confidence.to_bits(), score2.behavioral_confidence.to_bits());
}
