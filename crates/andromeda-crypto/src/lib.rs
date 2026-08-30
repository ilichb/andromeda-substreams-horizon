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

/// Hoja Merkle (separación de dominio — auditoría 2026-08-30): keccak256(0x00 || data).
/// El prefijo 0x00 distingue hojas de nodos internos (0x01): un nodo interno nunca
/// puede ser presentado como hoja legítima.
pub fn leaf(data: &[u8]) -> [u8; 32] {
    let mut buf = alloc::vec::Vec::with_capacity(1 + data.len());
    buf.push(0x00);
    buf.extend_from_slice(data);
    keccak256(&buf)
}

/// Nodo interno (separación de dominio): keccak256(0x01 || left || right).
pub fn node(left: &[u8; 32], right: &[u8; 32]) -> [u8; 32] {
    let mut buf = [0u8; 65];
    buf[0] = 0x01;
    buf[1..33].copy_from_slice(left);
    buf[33..65].copy_from_slice(right);
    keccak256(&buf)
}

/// Raíz Merkle del conjunto de hojas.
///
/// - Árbol vacío → raíz = `[0u8; 32]` (documentado).
/// - Padding por **promoción de nodo impar** (fix CVE-2012-2459): cuando un nivel
///   tiene un número impar de elementos, el último se promueve al siguiente nivel
///   sin hashear. Conjuntos distintos no colisionan (ej. [A,B,C] ≠ [A,B,C,C]).
pub fn merkle_root(leaves: &[[u8; 32]]) -> [u8; 32] {
    let mut level: Vec<[u8; 32]> = leaves.to_vec();
    if level.is_empty() {
        return [0u8; 32];
    }
    while level.len() > 1 {
        level = next_level(level);
    }
    level[0]
}

/// Eleva un nivel del árbol, promoviendo el nodo impar (si existe).
fn next_level(level: Vec<[u8; 32]>) -> Vec<[u8; 32]> {
    let n = level.len();
    let mut next: Vec<[u8; 32]> = Vec::with_capacity((n + 1) / 2);
    let mut i = 0;
    while i < n {
        if i == n - 1 && n % 2 == 1 {
            // Promover el nodo impar sin hashear
            next.push(level[i]);
            i += 1;
        } else {
            next.push(node(&level[i], &level[i + 1]));
            i += 2;
        }
    }
    next
}

/// Prueba de inclusión de la hoja `index`: camino de hermanos (O(log N)).
pub fn generate_proof(leaves: &[[u8; 32]], index: usize) -> Option<Vec<[u8; 32]>> {
    if leaves.is_empty() || index >= leaves.len() {
        return None;
    }
    let mut level: Vec<[u8; 32]> = leaves.to_vec();
    let mut idx = index;
    let mut proof = Vec::new();
    while level.len() > 1 {
        let n = level.len();
        // Si el elemento se promueve (último de un nivel impar), no tiene hermano.
        if !(idx == n - 1 && n % 2 == 1) {
            let sibling = if idx % 2 == 0 { level[idx + 1] } else { level[idx - 1] };
            proof.push(sibling);
        }
        idx /= 2;
        level = next_level(level);
    }
    Some(proof)
}

/// Verifica que `leaf_data` (bytes brutos del ítem del lote) está incluido en el
/// árbol cuya raíz es `root`. Aplica separación de dominio: la hoja se deriva con
/// `leaf(leaf_data)` (prefijo 0x00) y los nodos se recomponen con prefijo 0x01 —
/// un hash de nodo interno jamás verifica como hoja.
///
/// `num_leaves` es necesario para reconstruir la estructura con la promoción de
/// nodos impares.
pub fn verify(
    root: &[u8; 32],
    leaf_data: &[u8],
    index: usize,
    proof: &[[u8; 32]],
    num_leaves: usize,
) -> bool {
    if num_leaves == 0 || index >= num_leaves {
        return false;
    }
    let mut idx = index;
    let mut current = leaf(leaf_data);
    let mut proof_pos = 0;
    let mut level_len = num_leaves;
    while level_len > 1 {
        let is_promoted = idx == level_len - 1 && level_len % 2 == 1;
        if !is_promoted {
            if proof_pos >= proof.len() {
                return false;
            }
            let sibling = &proof[proof_pos];
            current = if idx % 2 == 0 {
                node(&current, sibling)
            } else {
                node(sibling, &current)
            };
            proof_pos += 1;
        }
        idx /= 2;
        level_len = (level_len + 1) / 2;
    }
    proof_pos == proof.len() && &current == root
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
    use alloc::vec;

    /// Datos brutos de prueba para una hoja.
    fn d(i: u8) -> Vec<u8> {
        vec![i; 33]
    }

    /// Hash de hoja (prefijo 0x00) del dato bruto i.
    fn l(i: u8) -> [u8; 32] {
        leaf(&d(i))
    }

    #[test]
    fn empty_tree_root_is_zero() {
        assert_eq!(merkle_root(&[]), [0u8; 32]);
    }

    #[test]
    fn single_leaf_root_is_leaf() {
        let leaves = [l(1)];
        assert_eq!(merkle_root(&leaves), l(1));
    }

    #[test]
    fn two_leaves_root_is_node() {
        let leaves = [l(1), l(2)];
        assert_eq!(merkle_root(&leaves), node(&l(1), &l(2)));
    }

    #[test]
    fn proofs_verify_for_multiple_sizes() {
        for n in [1usize, 2, 3, 4, 5, 7, 8, 9, 100] {
            let leaves: Vec<[u8; 32]> = (0..n).map(|i| l(i as u8)).collect();
            let root = merkle_root(&leaves);
            for idx in 0..n {
                let proof = generate_proof(&leaves, idx).expect("proof");
                assert!(
                    verify(&root, &d(idx as u8), idx, &proof, n),
                    "verificación falló: n={n}, idx={idx}"
                );
            }
        }
    }

    #[test]
    fn wrong_leaf_fails_verification() {
        let leaves = [l(1), l(2), l(3)];
        let root = merkle_root(&leaves);
        let proof = generate_proof(&leaves, 0).unwrap();
        // Dato equivocado en la misma posición
        assert!(!verify(&root, &d(9), 0, &proof, 3));
        // Índice equivocado
        assert!(!verify(&root, &d(1), 1, &proof, 3));
    }

    #[test]
    fn generate_proof_rejects_invalid_index() {
        let leaves = [l(1), l(2)];
        assert!(generate_proof(&leaves, 2).is_none());
        assert!(generate_proof(&[], 0).is_none());
    }

    #[test]
    fn merkle_is_deterministic() {
        let leaves: Vec<[u8; 32]> = (0..17).map(|i| l(i as u8)).collect();
        let r1 = merkle_root(&leaves);
        let r2 = merkle_root(&leaves);
        assert_eq!(r1, r2);
        assert_eq!(r1, merkle_root(&leaves.clone()));
    }

    // ── Tests adversariales (auditoría 2026-08-30) ───────────────────────────

    #[test]
    fn internal_node_cannot_be_used_as_leaf() {
        let leaves = [l(1), l(2), l(3), l(4)];
        let root = merkle_root(&leaves);
        let n01 = node(&l(1), &l(2));
        let n23 = node(&l(3), &l(4));
        assert_eq!(root, node(&n01, &n23));

        // El atacante presenta los bytes de N01 (hash de nodo) como "dato de hoja"
        assert!(
            !verify(&root, &n01, 0, &[n23], 4),
            "un nodo interno no debe verificar como hoja (separación de dominio)"
        );
    }

    #[test]
    fn padding_does_not_collide_distinct_sets() {
        let abc = [l(1), l(2), l(3)];
        let abcc = [l(1), l(2), l(3), l(3)];
        assert_ne!(
            merkle_root(&abc),
            merkle_root(&abcc),
            "conjuntos distintos no deben producir la misma raíz"
        );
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

