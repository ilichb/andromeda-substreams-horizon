//! Demo de cierre de Fase 2 (A3/A4): anclaje verificable de TrustScores.
//!
//! Pipeline: CanonicalEvents reales del Governor de Arbitrum DAO → normalizer →
//! motor AVIP → lote de `AVIPScore` → raíz Merkle (andromeda-crypto) →
//! `ProofOfService` firmado con ed25519 (clave de prueba) → verificación de
//! la firma y de una prueba de inclusión.
//!
//! NOTA: la serialización canónica de cada score (hoja del árbol) es una
//! representación de texto de ejemplo; la definitiva se definirá en el diseño
//! de la Fase 2 (PHASE2_DESIGN) para que Indexer y agregador coincidan.

use andromeda_crypto::{generate_proof, leaf, merkle_root, signing, verify as merkle_verify};
use andromeda_substreams_horizon::avip::engine::{AVIPScore, ReputationEngine};
use andromeda_substreams_horizon::avip::normalizer::ArbitrumNormalizer;
use andromeda_substreams_horizon::pb::{CanonicalEvent, EventMetadata, ProofOfService};

const PROPOSER: &str = "did:andromeda:evm:0xf07210273de1ad682650f8e283cbc98778b16652";
const VOTER: &str = "did:andromeda:evm:0x625021be5903cde8a394e02ea8d597d5054c02fc";
const GOVERNOR: &str = "0xf07ded9dc292157749b6fd268e37df6ea38395b9";
const PROPOSAL_ID: &str = "0x857945cfc24b65bc2a56203fb294e752c38f63a95c66a8c03a005218765544e3";
const INDEXER: &str = "did:andromeda:indexer:0x7f5b2f...test";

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

/// Serialización canónica (de ejemplo) de un score → hoja Merkle.
fn score_canonical(wallet: &str, s: &AVIPScore) -> Vec<u8> {
    format!(
        "{wallet}|{:.12}|{:.12}|{:.12}|{:.12}|{:.12}|{}",
        s.total, s.technical, s.governance, s.community, s.behavioral_confidence, s.is_anomaly
    )
    .into_bytes()
}

fn to_hex(data: &[u8]) -> String {
    let mut s = String::from("0x");
    for b in data {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

fn main() {
    let events = vec![proposal_event(), vote_event()];
    let eval_ts = 1_778_000_000u64; // evaluación "hoy" (ago-2026)

    // Lote de TrustScores (pipeline real)
    let proposer_input = ArbitrumNormalizer::normalize(&events, PROPOSER);
    let voter_input = ArbitrumNormalizer::normalize(&events, VOTER);
    let proposer_score =
        ReputationEngine::calculate_score(&proposer_input, eval_ts, 1_679_605_512);
    let voter_score = ReputationEngine::calculate_score(&voter_input, eval_ts, 1_680_230_617);

    // 1) Hojas + raíz Merkle del lote
    let leaves = [
        leaf(&score_canonical(PROPOSER, &proposer_score)),
        leaf(&score_canonical(VOTER, &voter_score)),
    ];
    let root = merkle_root(&leaves);
    let batch_root = to_hex(&root);
    println!("=== ProofOfService (Fase 2 A3/A4) ===\n");
    println!("Lote de 2 TrustScores reales (proposer + votante)");
    println!("  raíz Merkle del lote: {batch_root}\n");

    // 2) ProofOfService firmado (clave de prueba, ed25519 determinista)
    let timestamp = eval_ts;
    let seed = [0x42u8; 32];
    let key = signing::test_signing_key(&seed);
    let public_key = signing::public_key(&key);
    let signature = signing::sign(INDEXER, &batch_root, timestamp, &key);

    let proof_of_service = ProofOfService {
        indexer_id: INDEXER.to_string(),
        batch_root: batch_root.clone(),
        timestamp,
        signature: to_hex(&signature),
    };
    println!("ProofOfService:");
    println!("  indexer_id : {}", proof_of_service.indexer_id);
    println!("  batch_root : {}", proof_of_service.batch_root);
    println!("  timestamp  : {}", proof_of_service.timestamp);
    println!("  signature  : {}…\n", &proof_of_service.signature[..20]);

    // 3) Verificación (agregador/contrato)
    let sig_bytes: [u8; 64] = signature;
    let sig_ok = signing::verify(INDEXER, &batch_root, timestamp, &sig_bytes, &public_key);
    println!("Verificación de firma ed25519: {}", if sig_ok { "✅ VÁLIDA" } else { "❌ INVÁLIDA" });

    // 4) Prueba de inclusión de un score en la raíz
    let proof = generate_proof(&leaves, 1).expect("proof");
    let included = merkle_verify(&root, &score_canonical(VOTER, &voter_score), 1, &proof, 2);
    println!("Prueba de inclusión del score del votante: {}", if included { "✅ INCLUIDO" } else { "❌ NO INCLUIDO" });

    // 5) Firma inválida con mensaje alterado
    let tampered = signing::verify(INDEXER, &batch_root, timestamp + 1, &sig_bytes, &public_key);
    println!("Firma con timestamp alterado: {}", if tampered { "❌ aceptada (bug)" } else { "✅ rechazada" });
}
