//! Construcción de `CanonicalEvent` (Protobuf) a partir de logs decodificados
//! del Governor de Arbitrum DAO (eventos OZ `ProposalCreated` y `VoteCast`).

use crate::governor::events::{ProposalCreated, VoteCast};
use crate::pb::{CanonicalEvent, EventMetadata};
use substreams::scalar::BigInt;
use substreams_ethereum::pb::eth::v2::{Block, Log};

/// Cadena del prototipo (decisión registrada en el plan, secciones 6.2/9).
pub const CHAIN: &str = "arbitrum-one";
pub const ACTION_PROPOSE: &str = "governance.propose";
pub const ACTION_VOTE: &str = "governance.vote";

/// 0x + hex minúsculo de un slice de bytes (address, tx hash, etc.).
fn to_hex(data: &[u8]) -> String {
    let mut s = String::from("0x");
    for b in data {
        s.push_str(&format!("{:02x}", b));
    }
    s
}

/// uint256 → representación 0x-hex canónica (para proposal_id).
///
/// Se usa `to_signed_bytes_be` (BigInt de substreams no expone la variante
/// unsigned); para uint256 con el bit alto encendido esto añade un byte 0x00 de
/// signo al frente, que se recorta aquí para obtener un hex canónico.
fn bigint_hex(v: &BigInt) -> String {
    let bytes = v.to_signed_bytes_be();
    if bytes.is_empty() {
        return String::from("0x0");
    }
    let mut start = 0;
    while start < bytes.len() && bytes[start] == 0 {
        start += 1;
    }
    if start == bytes.len() {
        return String::from("0x0");
    }
    to_hex(&bytes[start..])
}

/// support de OZ Governor: 0=against, 1=for, 2=abstain.
fn outcome(support: &BigInt) -> String {
    match support.to_string().as_str() {
        "0" => "against",
        "1" => "for",
        "2" => "abstain",
        _ => "",
    }
    .to_string()
}

/// did:andromeda:evm:0x...
fn wallet(addr: &[u8]) -> String {
    format!("did:andromeda:evm:{}", to_hex(addr))
}

/// `CanonicalEvent` para `ProposalCreated` (acción `governance.propose`).
pub fn proposal_created(
    block: &Block,
    tx_hash: &[u8],
    log: &Log,
    evt: &ProposalCreated,
) -> CanonicalEvent {
    CanonicalEvent {
        chain: CHAIN.to_string(),
        tx_hash: to_hex(tx_hash),
        block_number: block.number,
        block_timestamp: block_ts(block),
        wallet: wallet(&evt.proposer),
        action: ACTION_PROPOSE.to_string(),
        metadata: Some(EventMetadata {
            proposal_id: bigint_hex(&evt.proposal_id),
            vote_weight: String::new(),
            outcome: String::new(),
            contract_address: to_hex(&log.address),
            log_index: log.index,
        }),
    }
}

/// `CanonicalEvent` para `VoteCast` (acción `governance.vote`).
pub fn vote_cast(block: &Block, tx_hash: &[u8], log: &Log, evt: &VoteCast) -> CanonicalEvent {
    CanonicalEvent {
        chain: CHAIN.to_string(),
        tx_hash: to_hex(tx_hash),
        block_number: block.number,
        block_timestamp: block_ts(block),
        wallet: wallet(&evt.voter),
        action: ACTION_VOTE.to_string(),
        metadata: Some(EventMetadata {
            proposal_id: bigint_hex(&evt.proposal_id),
            vote_weight: evt.weight.to_string(),
            outcome: outcome(&evt.support),
            contract_address: to_hex(&log.address),
            log_index: log.index,
        }),
    }
}

/// Timestamp Unix (segundos) del bloque. En el modelo Firehose v2 es
/// `header.timestamp: Option<prost_types::Timestamp>` (segundos + nanos).
fn block_ts(block: &Block) -> u64 {
    block
        .header
        .as_ref()
        .and_then(|h| h.timestamp.as_ref())
        .map(|t| t.seconds as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::governor::events::{ProposalCreated, VoteCast};
    use crate::test_utils::{block_with, proposal_log, vote_log, TEST_ACTOR};
    use substreams::scalar::BigInt;

    #[test]
    fn decodes_proposal_created_to_canonical_event() {
        let id_hex = "0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20";
        let log = proposal_log(TEST_ACTOR, id_hex);
        assert!(ProposalCreated::match_log(&log));

        let evt = ProposalCreated::decode(&log).expect("decode ProposalCreated");
        let block = block_with(1_684_000_000, vec![]);
        let ce = proposal_created(&block, &[0xaa; 32], &log, &evt);

        assert_eq!(ce.chain, CHAIN);
        assert_eq!(ce.action, ACTION_PROPOSE);
        assert_eq!(
            ce.wallet,
            "did:andromeda:evm:0xabcdef123456789abcdef0123456789abcdef012"
        );
        assert_eq!(ce.block_number, 100_000_000);
        assert_eq!(ce.block_timestamp, 1_684_000_000);
        assert_eq!(ce.tx_hash, format!("0x{}", "aa".repeat(32)));

        let m = ce.metadata.expect("metadata");
        assert_eq!(m.proposal_id, format!("0x{id_hex}"));
        assert_eq!(m.contract_address, "0xf07ded9dc292157749b6fd268e37df6ea38395b9");
        assert_eq!(m.outcome, "");
        assert_eq!(m.vote_weight, "");
        assert_eq!(m.log_index, 0);
    }

    #[test]
    fn decodes_vote_cast_outcome_weight_and_wallet() {
        // Peso > u64::MAX para probar el manejo uint256 completo (1.5e25 wei).
        let weight = "15000000000000000000000000";
        let log = vote_log(TEST_ACTOR, 42, 1, weight);
        assert!(VoteCast::match_log(&log));

        let evt = VoteCast::decode(&log).expect("decode VoteCast");
        let block = block_with(1_685_000_000, vec![]);
        let ce = vote_cast(&block, &[0xbb; 32], &log, &evt);

        assert_eq!(ce.action, ACTION_VOTE);
        assert_eq!(
            ce.wallet,
            "did:andromeda:evm:0xabcdef123456789abcdef0123456789abcdef012"
        );
        assert_eq!(ce.block_timestamp, 1_685_000_000);

        let m = ce.metadata.expect("metadata");
        assert_eq!(m.outcome, "for");
        assert_eq!(m.vote_weight, weight);
        assert_eq!(m.proposal_id, "0x2a");
    }

    #[test]
    fn vote_support_maps_to_outcome() {
        for (support, expected) in [(0u8, "against"), (1u8, "for"), (2u8, "abstain")] {
            let log = vote_log(TEST_ACTOR, 1, support, "1000");
            let evt = VoteCast::decode(&log).expect("decode VoteCast");
            let block = block_with(1_600_000_000, vec![]);
            let ce = vote_cast(&block, &[0xcc; 32], &log, &evt);
            assert_eq!(ce.metadata.expect("metadata").outcome, expected);
        }
    }

    #[test]
    fn bigint_hex_handles_high_bit_uint256() {
        // Caso límite: 2^255 (bit alto encendido) — `to_signed_bytes_be` añade un
        // byte 0x00 de signo que `bigint_hex` debe recortar.
        let mut v = [0u8; 32];
        v[0] = 0x80;
        let big = BigInt::from_unsigned_bytes_be(&v);
        assert_eq!(bigint_hex(&big), format!("0x{}", "80".to_string() + &"00".repeat(31)));

        // 2^256 - 1
        let max = BigInt::from_unsigned_bytes_be(&[0xffu8; 32]);
        assert_eq!(bigint_hex(&max), format!("0x{}", "ff".repeat(32)));

        // Cero
        let zero = BigInt::from_unsigned_bytes_be(&[0u8; 32]);
        assert_eq!(bigint_hex(&zero), "0x0");

        // Valor pequeño (sin byte de signo extra)
        let small = BigInt::from_unsigned_bytes_be(&[0x2a]);
        assert_eq!(bigint_hex(&small), "0x2a");
    }

    #[test]
    fn wallet_uses_did_andromeda_evm_format() {
        let addr = [
            0xde, 0xad, 0xbe, 0xef, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1,
        ];
        assert_eq!(
            wallet(&addr),
            "did:andromeda:evm:0xdeadbeef00000000000000000000000000000001"
        );
    }
}
