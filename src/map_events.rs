//! Módulo Substreams `map_events`: filtra logs del Governor de Arbitrum DAO
//! (Core + Treasury) y los normaliza en `CanonicalEvent`s.
//!
//! Direcciones verificadas on-chain (plan, sección 6.2):
//!  - Core Governor    `0xf07DeD9dC292157749B6Fd268E37DF6EA38395B9`
//!  - Treasury Governor `0x789fC99093B09aD01C34DC7251D0C89ce743e5a4`

use crate::canonical_event;
use crate::governor::events::{ProposalCreated, VoteCast};
use crate::pb::CanonicalEvents;
use substreams::hex;
use substreams_ethereum::pb::eth::v2 as eth;

pub const CORE_GOVERNOR: [u8; 20] = hex!("f07DeD9dC292157749B6Fd268E37DF6EA38395B9");
pub const TREASURY_GOVERNOR: [u8; 20] = hex!("789fC99093B09aD01C34DC7251D0C89ce743e5a4");

fn is_governor(addr: &[u8]) -> bool {
    addr == CORE_GOVERNOR || addr == TREASURY_GOVERNOR
}

/// Lógica pura de `map_events` (separada del handler para poder testearla: la
/// macro `#[substreams::handlers::map]` genera un export WASM con el mismo
/// nombre, que ensombrece la función en los tests).
fn map_events_impl(block: eth::Block) -> Result<CanonicalEvents, substreams::errors::Error> {
    let mut events = Vec::new();

    for trx in &block.transaction_traces {
        let tx_hash = trx.hash.clone();
        let Some(receipt) = trx.receipt.as_ref() else {
            continue;
        };
        for log in receipt.logs.iter() {
            if !is_governor(&log.address) {
                continue;
            }

            if ProposalCreated::match_log(log) {
                if let Ok(evt) = ProposalCreated::decode(log) {
                    events.push(canonical_event::proposal_created(&block, &tx_hash, log, &evt));
                }
            } else if VoteCast::match_log(log) {
                if let Ok(evt) = VoteCast::decode(log) {
                    events.push(canonical_event::vote_cast(&block, &tx_hash, log, &evt));
                }
            }
        }
    }

    // Fase 2 (A3): raíz Merkle del lote. Hojas = cada CanonicalEvent serializado
    // canónicamente (prost encode, orden de campos determinista). Verificable por
    // cualquier Indexer/agregador con `andromeda-crypto`.
    use prost::Message;
    let mut leaves: Vec<[u8; 32]> = Vec::with_capacity(events.len());
    for event in &events {
        leaves.push(andromeda_crypto::leaf(&event.encode_to_vec()));
    }
    let root = andromeda_crypto::merkle_root(&leaves);
    let batch_merkle_root = format!("0x{}", hex::encode(root));

    Ok(CanonicalEvents {
        events,
        batch_merkle_root,
    })
}

/// `map_events` — input `sf.ethereum.type.v2.Block`, output
/// `andromeda.avip.v1.CanonicalEvents`.
#[substreams::handlers::map]
pub fn map_events(block: eth::Block) -> Result<CanonicalEvents, substreams::errors::Error> {
    map_events_impl(block)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_utils::{block_with, non_governor_log, proposal_log, trx_with, vote_log, TEST_ACTOR};

    #[test]
    fn map_events_decodes_real_governor_logs() {
        let block = block_with(
            1_685_000_000,
            vec![trx_with(
                [0xaa; 32],
                vec![
                    proposal_log(TEST_ACTOR, "01"),
                    vote_log(TEST_ACTOR, 1, 1, "1000"),
                ],
            )],
        );

        let out = map_events_impl(block).expect("map_events");
        assert_eq!(out.events.len(), 2);
        assert!(
            out.batch_merkle_root.starts_with("0x") && out.batch_merkle_root.len() == 66,
            "batch_merkle_root debe ser 0x + 32 bytes hex, fue: {}",
            out.batch_merkle_root
        );

        let propose = &out.events[0];
        assert_eq!(propose.action, crate::canonical_event::ACTION_PROPOSE);
        assert_eq!(propose.block_timestamp, 1_685_000_000);
        assert_eq!(propose.tx_hash, format!("0x{}", "aa".repeat(32)));
        assert_eq!(
            propose.wallet,
            "did:andromeda:evm:0xabcdef123456789abcdef0123456789abcdef012"
        );

        let vote = &out.events[1];
        assert_eq!(vote.action, crate::canonical_event::ACTION_VOTE);
        assert_eq!(vote.metadata.as_ref().expect("metadata").outcome, "for");
        assert_eq!(vote.metadata.as_ref().expect("metadata").vote_weight, "1000");
    }

    #[test]
    fn map_events_ignores_non_governor_logs() {
        let block = block_with(
            1_600_000_000,
            vec![trx_with(
                [0xbb; 32],
                vec![non_governor_log(), proposal_log(TEST_ACTOR, "02")],
            )],
        );

        let out = map_events_impl(block).expect("map_events");
        assert_eq!(out.events.len(), 1, "solo el log del Governor debe decodificarse");
        assert_eq!(out.events[0].metadata.as_ref().expect("metadata").proposal_id, "0x02");
    }

    #[test]
    fn map_events_empty_block_produces_empty_output() {
        let out = map_events_impl(eth::Block::default()).expect("map_events");
        assert!(out.events.is_empty());
        // Árbol vacío → raíz documentada = 0x + 32 bytes cero
        assert_eq!(out.batch_merkle_root, format!("0x{}", "00".repeat(32)));
    }

    #[test]
    fn batch_merkle_root_is_deterministic_and_consistent() {
        use prost::Message;
        let block = block_with(
            1_685_000_000,
            vec![trx_with(
                [0xaa; 32],
                vec![proposal_log(TEST_ACTOR, "01"), vote_log(TEST_ACTOR, 1, 1, "1000")],
            )],
        );
        let o1 = map_events_impl(block.clone()).expect("map");
        let o2 = map_events_impl(block).expect("map");
        assert_eq!(o1.batch_merkle_root, o2.batch_merkle_root, "root determinista");

        // El root debe coincidir con el calculado manualmente con andromeda-crypto
        // sobre la serialización canónica (prost) de cada CanonicalEvent.
        let leaves: Vec<[u8; 32]> = o1
            .events
            .iter()
            .map(|e| andromeda_crypto::leaf(&e.encode_to_vec()))
            .collect();
        let expected = andromeda_crypto::merkle_root(&leaves);
        assert_eq!(o1.batch_merkle_root, format!("0x{}", hex::encode(expected)));
    }

    #[test]
    fn is_governor_only_accepts_dao_governors() {
        assert!(is_governor(&CORE_GOVERNOR));
        assert!(is_governor(&TREASURY_GOVERNOR));
        assert!(!is_governor(&[0x11; 20]));
        assert!(!is_governor(&[]));
        assert!(!is_governor(&CORE_GOVERNOR[..19]), "19 bytes no deben matchear");
    }
}
