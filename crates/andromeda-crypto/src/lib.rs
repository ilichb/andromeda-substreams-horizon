//! andromeda-crypto — primitivas criptográficas del protocolo Andromeda.
//!
//! Fase 2 (Bloque A3 del informe): árbol **Merkle keccak256** para anclar
//! TrustScores de forma verificable (raíz + pruebas de inclusión). Diseñado para
//! ser `no_std` y compatible con `wasm32-unknown-unknown`, determinista
//! bit-a-bit (mismo input → misma raíz/prueba en cualquier máquina).
//!
//! Esquema del árbol: balanceado y **rellenado a la siguiente potencia de 2
//! duplicando la última hoja** (pad = last leaf). Documentado explícitamente
//! para que el verificador de un Indexer obtenga la misma raíz.

#![no_std]

extern crate alloc;

use alloc::vec::Vec;
use sha3::{Digest, Keccak256};

/// Hash keccak256 de un dato arbitrario.
pub fn keccak256(data: &[u8]) -> [u8; 32] {
    let mut hasher = Keccak256::new();
    hasher.update(data);
    hasher.finalize().into()
}

/// Hoja Merkle: keccak256 de los bytes serializados del ítem del lote
/// (p. ej., el AVIPScore o su representación canónica).
pub fn leaf(data: &[u8]) -> [u8; 32] {
    keccak256(data)
}

/// Nodo interno: keccak256(left || right).
pub fn node(left: &[u8; 32], right: &[u8; 32]) -> [u8; 32] {
    let mut buf = [0u8; 64];
    buf[..32].copy_from_slice(left);
    buf[32..].copy_from_slice(right);
    keccak256(&buf)
}

/// Siguiente potencia de 2 mayor o igual que `n`.
fn next_pow2(n: usize) -> usize {
    let mut p = 1usize;
    while p < n {
        p <<= 1;
    }
    p
}

/// Raíz Merkle del conjunto de hojas.
///
/// - Árbol vacío → raíz = `[0u8; 32]` (documentado).
/// - El nivel se rellena a la siguiente potencia de 2 duplicando la última hoja.
pub fn merkle_root(leaves: &[[u8; 32]]) -> [u8; 32] {
    let mut level: Vec<[u8; 32]> = leaves.to_vec();
    if level.is_empty() {
        return [0u8; 32];
    }
    let padded = next_pow2(level.len());
    let last = level[level.len() - 1];
    while level.len() < padded {
        level.push(last);
    }
    while level.len() > 1 {
        let mut next: Vec<[u8; 32]> = Vec::with_capacity(level.len() / 2);
        let mut i = 0;
        while i < level.len() {
            next.push(node(&level[i], &level[i + 1]));
            i += 2;
        }
        level = next;
    }
    level[0]
}

/// Prueba de inclusión de la hoja `index`: camino de hermanos (O(log N)).
pub fn generate_proof(leaves: &[[u8; 32]], index: usize) -> Option<Vec<[u8; 32]>> {
    if leaves.is_empty() || index >= leaves.len() {
        return None;
    }
    let mut level: Vec<[u8; 32]> = leaves.to_vec();
    let padded = next_pow2(level.len());
    let last = level[level.len() - 1];
    while level.len() < padded {
        level.push(last);
    }

    let mut idx = index;
    let mut proof = Vec::new();
    while level.len() > 1 {
        let sibling = if idx % 2 == 0 {
            level[idx + 1]
        } else {
            level[idx - 1]
        };
        proof.push(sibling);

        let mut next: Vec<[u8; 32]> = Vec::with_capacity(level.len() / 2);
        let mut i = 0;
        while i < level.len() {
            next.push(node(&level[i], &level[i + 1]));
            i += 2;
        }
        level = next;
        idx /= 2;
    }
    Some(proof)
}

/// Verifica que `leaf` está incluida en el árbol cuya raíz es `root`, usando la
/// prueba de inclusión y el índice original de la hoja.
pub fn verify(root: &[u8; 32], leaf: &[u8; 32], index: usize, proof: &[[u8; 32]]) -> bool {
    let mut idx = index;
    let mut current = *leaf;
    for sibling in proof {
        current = if idx % 2 == 0 {
            node(&current, sibling)
        } else {
            node(sibling, &current)
        };
        idx /= 2;
    }
    &current == root
}

/// Firma del Indexer (Fase 2 A4) — ed25519 (RFC 8032).
///
/// La firma ed25519 es **determinista**: el nonce se deriva del hash del mensaje y
/// de la clave (no requiere RNG al firmar), lo que la hace adecuada para wasm32/
/// no_std. La clave privada de prueba se deriva de una semilla fija (solo test/CI;
/// en producción las claves viven en un HSM o enclave del Indexer).

pub mod signing {
    use alloc::string::ToString;
    use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};

    /// Longitud de una firma ed25519 (64 bytes).
    pub const SIGNATURE_LEN: usize = 64;

    /// Mensaje canónico firmado por el Indexer: `indexer_id:batch_root:timestamp`.
    ///
    /// Definido explícitamente para que el agregador/contrato recompute el mismo
    /// mensaje al verificar (misma canonicalización en todos los nodos).
    pub fn signing_message(indexer_id: &str, batch_root: &str, timestamp: u64) -> alloc::vec::Vec<u8> {
        let mut m = alloc::vec::Vec::with_capacity(indexer_id.len() + batch_root.len() + 24);
        m.extend_from_slice(indexer_id.as_bytes());
        m.push(b':');
        m.extend_from_slice(batch_root.as_bytes());
        m.push(b':');
        m.extend_from_slice(timestamp.to_string().as_bytes());
        m
    }

    /// Clave de firma derivada de una semilla fija (test/CI).
    pub fn test_signing_key(seed: &[u8; 32]) -> SigningKey {
        SigningKey::from_bytes(seed)
    }

    /// Firma el `ProofOfService` (mensaje canónico) y devuelve los 64 bytes.
    pub fn sign(indexer_id: &str, batch_root: &str, timestamp: u64, key: &SigningKey) -> [u8; SIGNATURE_LEN] {
        let msg = signing_message(indexer_id, batch_root, timestamp);
        key.sign(&msg).to_bytes()
    }

    /// Verifica la firma contra el mensaje canónico usando la clave pública (32 bytes).
    pub fn verify(
        indexer_id: &str,
        batch_root: &str,
        timestamp: u64,
        signature: &[u8; SIGNATURE_LEN],
        public_key: &[u8; 32],
    ) -> bool {
        let Ok(sig) = Signature::from_slice(signature) else {
            return false;
        };
        let Ok(pk) = VerifyingKey::from_bytes(public_key) else {
            return false;
        };
        let msg = signing_message(indexer_id, batch_root, timestamp);
        pk.verify_strict(&msg, &sig).is_ok()
    }

    /// Clave pública (32 bytes) de una `SigningKey`.
    pub fn public_key(key: &SigningKey) -> [u8; 32] {
        key.verifying_key().to_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(i: u8) -> [u8; 32] {
        let mut b = [0u8; 32];
        b[31] = i;
        b
    }

    #[test]
    fn empty_tree_root_is_zero() {
        assert_eq!(merkle_root(&[]), [0u8; 32]);
    }

    #[test]
    fn single_leaf_root_is_leaf() {
        let leaves = [h(1)];
        assert_eq!(merkle_root(&leaves), h(1));
    }

    #[test]
    fn two_leaves_root_is_node() {
        let leaves = [h(1), h(2)];
        assert_eq!(merkle_root(&leaves), node(&h(1), &h(2)));
    }

    #[test]
    fn proofs_verify_for_multiple_sizes() {
        for n in [1usize, 2, 3, 4, 5, 7, 8, 9, 100] {
            let leaves: Vec<[u8; 32]> = (0..n).map(|i| h(i as u8)).collect();
            let root = merkle_root(&leaves);
            for idx in 0..n {
                let proof = generate_proof(&leaves, idx).expect("proof");
                assert!(
                    verify(&root, &leaves[idx], idx, &proof),
                    "verificación falló: n={n}, idx={idx}"
                );
            }
        }
    }

    #[test]
    fn wrong_leaf_fails_verification() {
        let leaves = [h(1), h(2), h(3)];
        let root = merkle_root(&leaves);
        let proof = generate_proof(&leaves, 0).unwrap();
        // Hoja equivocada en la misma posición
        assert!(!verify(&root, &h(9), 0, &proof));
        // Índice equivocado
        assert!(!verify(&root, &leaves[0], 1, &proof));
    }

    #[test]
    fn generate_proof_rejects_invalid_index() {
        let leaves = [h(1), h(2)];
        assert!(generate_proof(&leaves, 2).is_none());
        assert!(generate_proof(&[], 0).is_none());
    }

    #[test]
    fn merkle_is_deterministic() {
        let leaves: Vec<[u8; 32]> = (0..17).map(|i| h(i as u8)).collect();
        let r1 = merkle_root(&leaves);
        let r2 = merkle_root(&leaves);
        assert_eq!(r1, r2);
        assert_eq!(r1, merkle_root(&leaves.clone()));
    }

    // ── Firma ed25519 (Fase 2 A4) ───────────────────────────────────────────

    #[test]
    fn sign_and_verify_ok() {
        let seed = [7u8; 32];
        let key = signing::test_signing_key(&seed);
        let pk = signing::public_key(&key);
        let sig = signing::sign("did:andromeda:indexer:0xabc", "0xdeadbeef", 1_778_000_000, &key);
        assert!(signing::verify("did:andromeda:indexer:0xabc", "0xdeadbeef", 1_778_000_000, &sig, &pk));
    }

    #[test]
    fn tampered_message_fails() {
        let seed = [7u8; 32];
        let key = signing::test_signing_key(&seed);
        let pk = signing::public_key(&key);
        let sig = signing::sign("idx-1", "0xaaa", 100, &key);
        // Mismo indexer/root pero timestamp distinto
        assert!(!signing::verify("idx-1", "0xaaa", 101, &sig, &pk));
        // Root distinto
        assert!(!signing::verify("idx-1", "0xbbb", 100, &sig, &pk));
        // Indexer distinto
        assert!(!signing::verify("idx-2", "0xaaa", 100, &sig, &pk));
    }

    #[test]
    fn wrong_key_fails() {
        let key_a = signing::test_signing_key(&[1u8; 32]);
        let key_b = signing::test_signing_key(&[2u8; 32]);
        let pk_b = signing::public_key(&key_b);
        let sig = signing::sign("idx", "0xroot", 100, &key_a);
        assert!(!signing::verify("idx", "0xroot", 100, &sig, &pk_b));
    }

    #[test]
    fn signature_is_deterministic() {
        let key = signing::test_signing_key(&[9u8; 32]);
        let s1 = signing::sign("idx", "0xroot", 100, &key);
        let s2 = signing::sign("idx", "0xroot", 100, &key);
        assert_eq!(s1, s2, "ed25519 (RFC 8032) debe firmar de forma determinista");
    }
}

