// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

/// @title AVIPDataService — diseño de referencia (Fase 2, Bloque B)
/// @author Andromeda Core
/// @notice DISEÑO ESPECULATIVO — NO DESPLEGADO. Basado en la suposición de los
///         contratos base de Horizon (GIP-0066: DataService, DataServicePausable,
///         DataServiceFees). Los nombres/interfaces se ajustarán a la especificación
///         final de la Fundación sin cambiar el flujo lógico.
/// @dev La lógica de cálculo de TrustScores es OFF-CHAIN (Substreams + motor AVIP en
///      Rust). Este contrato solo: registra Indexers, gestiona stake, ancla raíces
///      Merkle de lotes y verifica pruebas de inclusión contra ellas.
///      Ver docs/PHASE2_DESIGN.md.
contract AVIPDataService is DataService, DataServicePausable, DataServiceFees {
    // ── Estado ──────────────────────────────────────────────────────────────
    struct Batch {
        bytes32 root;          // raíz Merkle del lote (andromeda-crypto)
        uint256 batchTimestamp;
        address submitter;     // agregador/Indexer que ancló
    }

    mapping(address => uint256) public stakeOf;        // indexer → stake
    mapping(uint256 => Batch) public batches;          // batchIndex → Batch
    uint256 public nextBatchIndex;

    // wallet → (batchIndex de la raíz vigente que lo contiene)
    mapping(address => uint256) public walletBatchIndex;

    // ── Eventos ─────────────────────────────────────────────────────────────
    event IndexerRegistered(address indexed indexer, uint256 stake);
    event StakeChanged(address indexed indexer, uint256 newStake);
    event BatchRootSubmitted(uint256 indexed batchIndex, bytes32 root, uint256 batchTimestamp);
    event ReputationServed(address indexed wallet, uint256 batchIndex);

    // ── Registro y stake ────────────────────────────────────────────────────
    function registerIndexer(address indexer, uint256 initialStake) external onlyDataService {
        stakeOf[indexer] = initialStake;
        emit IndexerRegistered(indexer, initialStake);
    }

    function stake() external payable {
        stakeOf[msg.sender] += msg.value;
        emit StakeChanged(msg.sender, stakeOf[msg.sender]);
    }

    function unstake(uint256 amount) external {
        require(stakeOf[msg.sender] >= amount, "AVIP: stake insuficiente");
        stakeOf[msg.sender] -= amount;
        payable(msg.sender).transfer(amount);
        emit StakeChanged(msg.sender, stakeOf[msg.sender]);
    }

    // ── Anclaje de raíz Merkle (agregador) ──────────────────────────────────
    function submitBatchRoot(bytes32 root, uint256 batchTimestamp) external onlyDataService {
        uint256 idx = nextBatchIndex++;
        batches[idx] = Batch({root: root, batchTimestamp: batchTimestamp, submitter: msg.sender});
        emit BatchRootSubmitted(idx, root, batchTimestamp);
    }

    // ── Consulta ────────────────────────────────────────────────────────────
    /// @dev Devuelve la raíz vigente del lote que contiene a `wallet`. El score
    ///      concreto y su prueba de inclusión los sirve el Indexer off-chain.
    ///      (El evento ReputationServed se emite en la ruta no-view del servicio;
    ///      un contrato view no puede emitir eventos.)
    function queryReputation(address wallet) external view returns (bytes32 root, uint256 batchIndex) {
        batchIndex = walletBatchIndex[wallet];
        require(batchIndex < nextBatchIndex, "AVIP: wallet sin lote");
        root = batches[batchIndex].root;
    }

    // ── Verificación on-chain ───────────────────────────────────────────────
    /// @notice Verifica una prueba de inclusión Merkle contra una raíz anclada.
    /// @dev Este verificador está sincronizado con `andromeda_crypto::verify` (Rust).
    ///      Aplica separación de dominio: nodos internos usan prefijo 0x01.
    ///      IMPORTANTE: el parámetro `leaf` DEBE ser el hash de la hoja calculado
    ///      como `keccak256(0x00 || datos_crudos)`, igual que `andromeda_crypto::leaf()`.
    ///      Esta función NO aplica el prefijo 0x00 automáticamente (responsabilidad
    ///      del Indexer off-chain; Solidity no puede aplicarlo a un bytes32 fijo).
    /// @param root Raíz del árbol Merkle anclada en el contrato.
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

    // ── Pausa (heredada) ────────────────────────────────────────────────────
    // pause()/unpause() provienen de DataServicePausable (suposición GIP-0066).
}
