//! Genera `test/fixtures/merkle.json` — vectores de prueba cruzada Rust↔Solidity.
//!
//! Para cada tamaño de lote [3, 5, 7, 9, 100] emite un caso legítimo (expect true)
//! y casos manipulados (expect false). El test de Foundry
//! (`test/foundry/MerkleCrossCheck.t.sol`) lee este archivo y llama a
//! `MerkleVerifier.verifyProof` para blindar la sincronía con
//! `andromeda_crypto::verify`.
//!
//! Uso: `cargo run --example gen_merkle_fixtures` (escribe test/fixtures/merkle.json).

use andromeda_crypto::{generate_proof, leaf, merkle_root};

fn to_hex(data: &[u8]) -> String {
    let mut s = String::from("0x");
    for b in data {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

/// Hex con comillas (elemento de array JSON).
fn to_hex_json(data: &[u8]) -> String {
    format!("\"{}\"", to_hex(data))
}

fn main() {
    let mut cases: Vec<String> = Vec::new();
    for n in [3usize, 5, 7, 9, 100] {
        // Lote de `n` hojas (datos brutos [i; 33], prefijo 0x00 por andromeda_crypto::leaf)
        let leaves: Vec<[u8; 32]> = (0..n).map(|i| leaf(&[i as u8; 33])).collect();
        let root = merkle_root(&leaves);

        // Índice de prueba: mitad del lote (y un índice par/impar variado)
        for idx in [0usize, n - 1] {
            let proof = generate_proof(&leaves, idx).expect("proof");
            let proof_hex: Vec<String> = proof.iter().map(|x| to_hex_json(&x[..])).collect();

            // Caso legítimo
            cases.push(format!(
                r#"{{"leaves":[{leaves_hex}],"numLeaves":{n},"root":"{root_hex}","leaf":"{leaf_hex}","index":{idx},"proof":[{proof_hex}],"expect":true}}"#,
                leaves_hex = leaves.iter().map(|x| to_hex_json(&x[..])).collect::<Vec<_>>().join(","),
                root_hex = to_hex(&root),
                leaf_hex = to_hex(&leaves[idx]),
                proof_hex = proof_hex.join(","),
            ));

            // Caso manipulado 1: hoja equivocada (mismo proof e índice)
            let wrong_leaf = leaves[(idx + 1) % n];
            cases.push(format!(
                r#"{{"numLeaves":{n},"root":"{root_hex}","leaf":"{wrong_leaf}","index":{idx},"proof":[{proof_hex}],"expect":false}}"#,
                root_hex = to_hex(&root),
                wrong_leaf = to_hex(&wrong_leaf),
                proof_hex = proof_hex.join(","),
            ));

            // Caso manipulado 2: un hash de nodo interno presentado como hoja
            // (regresión de separación de dominio)
            let mut node_bytes = [0u8; 33];
            node_bytes[0] = 0xAA;
            let internal_node_as_leaf = leaf(&node_bytes);
            cases.push(format!(
                r#"{{"numLeaves":{n},"root":"{root_hex}","leaf":"{internal}","index":{idx},"proof":[{proof_hex}],"expect":false}}"#,
                root_hex = to_hex(&root),
                internal = to_hex(&internal_node_as_leaf),
                proof_hex = proof_hex.join(","),
            ));
        }
    }

    let json = format!("[\n  {}\n]\n", cases.join(",\n  "));
    let out_dir = "test/fixtures";
    std::fs::create_dir_all(out_dir).expect("crear test/fixtures");
    let out_path = format!("{out_dir}/merkle.json");
    std::fs::write(&out_path, &json).expect("escribir fixture");
    println!("fixture escrito: {out_path} ({} casos)", cases.len());
}
