//! Helpers de test: construyen logs/eventos sintéticos del Governor de Arbitrum
//! DAO con `ethabi` (misma codificación que producen los contratos reales), y
//! bloques sintéticos del modelo Firehose v2. Solo compilado bajo `cfg(test)`.

#![cfg(test)]

use crate::map_events::CORE_GOVERNOR;
use ethabi::{encode, long_signature, Address, ParamType, Token, Uint};
use substreams_ethereum::pb::eth::v2::{Block, BlockHeader, Log, TransactionTrace};

/// Dirección sintética de proposer/voter para los fixtures.
pub const TEST_ACTOR: [u8; 20] = [
    0xab, 0xcd, 0xef, 0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde, 0xf0, 0x12, 0x34, 0x56, 0x78, 0x9a,
    0xbc, 0xde, 0xf0, 0x12,
];

fn log_with(address: Vec<u8>, topics: Vec<Vec<u8>>, data: Vec<u8>) -> Log {
    Log {
        address,
        topics,
        data,
        index: 0,
        block_index: 0,
        ordinal: 0,
    }
}

/// Log `ProposalCreated` emitido por el Core Governor (firmas OZ v4.7.3).
pub fn proposal_log(proposer: [u8; 20], proposal_id_hex: &str) -> Log {
    let topic0 = long_signature(
        "ProposalCreated",
        &[
            ParamType::Uint(256),
            ParamType::Address,
            ParamType::Array(Box::new(ParamType::Address)),
            ParamType::Array(Box::new(ParamType::Uint(256))),
            ParamType::Array(Box::new(ParamType::String)),
            ParamType::Array(Box::new(ParamType::Bytes)),
            ParamType::Uint(256),
            ParamType::Uint(256),
            ParamType::String,
        ],
    );
    let data = encode(&[
        Token::Uint(Uint::from_str_radix(proposal_id_hex, 16).expect("proposal_id hex")),
        Token::Address(Address::from_slice(&proposer)),
        Token::Array(vec![Token::Address(Address::from_slice(&proposer))]),
        Token::Array(vec![Token::Uint(Uint::from(0u64))]),
        Token::Array(vec![]),
        Token::Array(vec![]),
        Token::Uint(Uint::from(100u64)),
        Token::Uint(Uint::from(1_000u64)),
        Token::String("test proposal".into()),
    ]);
    log_with(CORE_GOVERNOR.to_vec(), vec![topic0.as_bytes().to_vec()], data)
}

/// Log `VoteCast` emitido por el Core Governor.
/// `support`: 0=against, 1=for, 2=abstain (OZ Governor).
pub fn vote_log(voter: [u8; 20], proposal_id: u64, support: u8, weight_dec: &str) -> Log {
    let topic0 = long_signature(
        "VoteCast",
        &[
            ParamType::Address,
            ParamType::Uint(256),
            ParamType::Uint(8),
            ParamType::Uint(256),
            ParamType::String,
        ],
    );
    let mut voter_topic = [0u8; 32];
    voter_topic[12..].copy_from_slice(&voter);
    let data = encode(&[
        Token::Uint(Uint::from(proposal_id)),
        Token::Uint(Uint::from(support)),
        Token::Uint(Uint::from_dec_str(weight_dec).expect("weight decimal")),
        Token::String("".into()),
    ]);
    log_with(
        CORE_GOVERNOR.to_vec(),
        vec![topic0.as_bytes().to_vec(), voter_topic.to_vec()],
        data,
    )
}

/// Log de un contrato que NO es Governor (para probar el filtro de dirección).
pub fn non_governor_log() -> Log {
    Log {
        address: vec![0x11u8; 20],
        topics: vec![vec![0x11u8; 32]],
        data: vec![],
        index: 0,
        block_index: 0,
        ordinal: 0,
    }
}

/// Bloque sintético con `header.timestamp` y las transacciones dadas.
pub fn block_with(ts: u64, txs: Vec<TransactionTrace>) -> Block {
    Block {
        header: Some(BlockHeader {
            timestamp: Some(prost_types::Timestamp {
                seconds: ts as i64,
                nanos: 0,
            }),
            ..Default::default()
        }),
        number: 100_000_000,
        transaction_traces: txs,
        ..Default::default()
    }
}

/// Transacción sintética con hash y receipt con los logs dados.
pub fn trx_with(hash: [u8; 32], logs: Vec<Log>) -> TransactionTrace {
    TransactionTrace {
        hash: hash.to_vec(),
        receipt: Some(TransactionReceipt {
            logs,
            ..Default::default()
        }),
        ..Default::default()
    }
}

use substreams_ethereum::pb::eth::v2::TransactionReceipt;
