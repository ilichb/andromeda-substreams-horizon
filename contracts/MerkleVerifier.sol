// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

/// @title MerkleVerifier — verificador de inclusión Merkle (referencia única)
/// @author Andromeda Core
/// @notice Lógica sincronizada 1:1 con `andromeda_crypto::verify` (Rust).
///         Este contrato es la ÚNICA fuente de verdad on-chain de la verificación
///         de inclusiones Merkle; `AVIPDataService` lo hereda.
contract MerkleVerifier {
    /// @notice Verifica una prueba de inclusión Merkle contra una raíz anclada.
    /// @dev Este verificador está sincronizado con `andromeda_crypto::verify` (Rust).
    ///      Aplica separación de dominio: nodos internos usan prefijo 0x01.
    ///      IMPORTANTE: el parámetro `leaf` DEBE ser el hash de la hoja calculado
    ///      como `keccak256(0x00 || datos_crudos)`, igual que `andromeda_crypto::leaf()`.
    ///      Esta función NO aplica el prefijo 0x00 automáticamente (responsabilidad
    ///      del Indexer off-chain; Solidity no puede aplicarlo a un bytes32 fijo).
    /// @param root Raíz del árbol Merkle anclada.
    /// @param leaf Hash de la hoja (prefijo 0x00 ya aplicado off-chain).
    /// @param index Índice original de la hoja en el lote.
    /// @param proof Vector de hashes de los nodos hermanos (camino de verificación).
    /// @param numLeaves Número total de hojas del lote. NECESARIO para calcular
    ///                  la promoción de nodos impares en cada nivel.
    function verifyProof(
        bytes32 root,
        bytes32 leaf,
        uint256 index,
        bytes32[] calldata proof,
        uint256 numLeaves
    ) external pure returns (bool) {
        if (numLeaves == 0 || index >= numLeaves) return false;

        bytes32 hash = leaf;
        uint256 idx = index;
        uint256 levelLen = numLeaves;
        uint256 proofPos = 0;

        while (levelLen > 1) {
            // Detectar si la posición actual es el nodo impar que se promueve
            bool isPromoted = (idx == levelLen - 1) && (levelLen % 2 == 1);

            if (!isPromoted) {
                // Si no se promueve, debe haber un hermano en la prueba
                if (proofPos >= proof.length) return false;
                bytes32 sibling = proof[proofPos];

                // Recombinar usando prefijo 0x01 para nodos internos (igual que Rust)
                if (idx % 2 == 0) {
                    hash = keccak256(abi.encodePacked(bytes1(0x01), hash, sibling));
                } else {
                    hash = keccak256(abi.encodePacked(bytes1(0x01), sibling, hash));
                }
                proofPos++;
            }
            // Si es promovido, avanzamos sin combinar ni consumir proof.

            // Calcular el índice en el siguiente nivel
            idx /= 2;
            // Calcular la longitud del siguiente nivel (techo de n/2)
            levelLen = (levelLen + 1) / 2;
        }

        // Verificar que se consumieron TODOS los elementos de la prueba
        // y que el hash final coincide con la raíz.
        return proofPos == proof.length && hash == root;
    }
}
