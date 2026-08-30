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
    ///         Mismo algoritmo que `andromeda_crypto` (keccak256, pad = last leaf).
    function verifyProof(
        bytes32 root,
        bytes32 leaf,
        uint256 index,
        bytes32[] calldata proof
    ) external pure returns (bool) {
        bytes32 hash = leaf;
        for (uint256 i = 0; i < proof.length; i++) {
            if (index % 2 == 0) {
                hash = keccak256(abi.encodePacked(bytes1(0x01), hash, proof[i]));
            } else {
                hash = keccak256(abi.encodePacked(bytes1(0x01), proof[i], hash));
            }
            index /= 2;
        }
        return hash == root;
    }

    // ── Pausa (heredada) ────────────────────────────────────────────────────
    // pause()/unpause() provienen de DataServicePausable (suposición GIP-0066).
}
