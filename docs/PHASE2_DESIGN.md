# PHASE2_DESIGN — Andromeda AVIP Data Service (diseño)

Proyecto: Andromeda Core × The Graph Horizon · Fase 2 (Bloque B)
Fecha: 2026-08-28 · Estado: **DISEÑO (sin despliegue)** — condicionado a la especificación final de **GIP-0066** de The Graph.

> **Aviso:** este documento especula sobre la forma de los contratos base de Horizon
> (`DataService`, `DataServicePausable`, `DataServiceFees`) porque GIP-0066 aún no está
> confirmada por la Fundación. El diseño es una **base de trabajo**: los nombres de
> contratos base e interfaces se ajustarán a la especificación final sin cambiar el
> flujo lógico.

---

## 1. Objetivo

Convertir el prototipo de Fase 1 (Substreams → CanonicalEvent → motor AVIP determinista)
en un **Data Service verificable en The Graph Horizon**: TrustScores anclados
criptográficamente (Merkle), distribuidos por el Gateway y monetizados con **TAPv2**
(distribución 85% Indexer / 15% protocol fee).

**Fuera de alcance en este bloque**: despliegue, integración real con contratos de
Horizon, testnet (Bloque C) y producción (Fase 4).

---

## 2. Arquitectura de la Fase 2

```
[Arbitrum One — Governor DAO]
        ↓  ProposalCreated / VoteCast
[map_events (Substreams, WASM)]
        ↓  CanonicalEvents { events[], batch_merkle_root }
[AVIP Runtime (Rust, punto fijo)]
        │  normalizer → engine (λ_pos/λ_neg, ponderación)
        ↓  lote de AVIPScore
[andromeda-crypto]
        │  hoja = score canónico → raíz Merkle → ProofOfService (firma ed25519)
        ↓
[AVIPDataService.sol (diseño)]
        │  registra Indexers, stake, ancla batch_root, verifica pruebas
        ↓
[The Graph Gateway — consulta de reputación]
        │  query → Indexer sirve { score, proof, ProofOfService } → TAPv2 receipt
        ↓
[PaymentsEscrow]  85% Indexer / 15% protocol fee (cubre gas de anclaje)
```

---

## 3. Contrato AVIPDataService.sol (diseño)

Esqueleto de referencia en `contracts/AVIPDataService.sol` (no compilado/desplegado).

### Herencia hipotética (según GIP-0066)
- `DataService` (registro de Data Service y subyacente del servicio).
- `DataServicePausable` (pausa de consultas por el servicio).
- `DataServiceFees` (gestión de fees del servicio).

### Funciones clave
| Función | Descripción |
|---|---|
| `registerIndexer(address, uint256 stake)` | Registra un Indexer del servicio con stake inicial |
| `stake()/unstake(uint256)` | Aumenta/retira stake (sujeto a slashing) |
| `submitBatchRoot(bytes32 root, uint256 batchTimestamp)` | El agregador/Indexer ancla la raíz Merkle del lote (solo servicio) |
| `queryReputation(address wallet) → (bytes32 root, uint256 batchIndex)` | Devuelve la raíz vigente del lote que contiene a `wallet` (la evaluación off-chain la sirve el Indexer) |
| `verifyProof(bytes32 root, bytes32 leaf, uint256 index, bytes32[] proof) → bool` | Verifica una prueba de inclusión on-chain (reimplementa el mismo algoritmo de `andromeda-crypto`) |
| `verifyProofOfService(indexer, batchRoot, timestamp, signature)` | Verifica la firma ed25519 del Indexer (en Fase 2 el agregador verifica off-chain; el contrato lo valida como defensa) |
| `pause()/unpause()` | Heredadas de `DataServicePausable` |

### Eventos
`IndexerRegistered`, `StakeChanged`, `BatchRootSubmitted`, `ReputationServed`, `QueryFailed`.

### Notas de determinismo
- La raíz Merkle es la calculada por `andromeda-crypto` (hojas = AVIPScore en
  serialización canónica). El contrato **no recalcula scores** (off-chain); solo
  verifica inclusiones contra la raíz anclada.
- El slashing requiere el flujo de disputas de Horizon (Bloque C: Fishermen).

---

## 4. Integración TAPv2 / PaymentsEscrow (85/15)

Flujo de pago (estándar TAPv2 adaptado a Data Service):

1. El cliente consulta `queryReputation(wallet)` al Gateway.
2. El Gateway selecciona un Indexer del Data Service (el que tiene la raíz vigente
   del lote de `wallet`).
3. El Indexer responde: `{ score, merkleProof, ProofOfService }`.
4. Se genera el **receipt TAPv2** (billable units de la consulta).
5. `PaymentsEscrow` distribuye: **85%** al Indexer, **15%** de protocol fee — la parte
   de Andromeda se destina a cubrir el **gas de anclaje** de `submitBatchRoot`.
6. Si el Indexer sirve una prueba/signature inválida → dispute → slashing (Horizon).

**Dependencia**: la forma exacta de `PaymentsEscrow` y las billable units dependen de
GIP-0066. Este diseño asume el modelo 85/15 del paper.

---

## 5. Anclaje de Merkle roots

- **Frecuencia**: por lote — cada `LOTE_BLOQUES` (propuesta: 1 lote por ventana de
  N bloques de gobernanza, p. ej. al cierre de cada propuesta, o por ventana temporal
  de 1 hora) se calcula la raíz y se ancla con `submitBatchRoot`.
- **Agregador**: centralizado en Fase 2 (Andromeda o el Indexer líder); descentralizado
  en Fase 3.
- **Gas**: cubierto por el 15% de protocol fee (el servicio de Andromeda lo paga).
- **Verificación**: cualquier Indexer/cliente puede verificar la inclusión de un score
  en la raíz anclada usando `andromeda-crypto` (idéntico bit-a-bit).

---

## 6. ProofOfService (ya implementado en Fase 2 A4)

- Proto: `andromeda.avip.v1.ProofOfService` (`indexer_id`, `batch_root`, `timestamp`,
  `signature`).
- Firma: ed25519 (RFC 8032), determinista (sin RNG al firmar), mensaje canónico
  `indexer_id:batch_root:timestamp`.
- Verificación: `andromeda_crypto::signing::verify` (agregador/contrato).

---

## 7. Interfaces y mensajes (resumen)

| Componente | Interfaz |
|---|---|
| Substreams | `map_events → CanonicalEvents { events, batch_merkle_root }` |
| Cripto | `andromeda-crypto`: `merkle_root`, `generate_proof`, `verify`, `signing::sign/verify` |
| On-chain | `AVIPDataService.sol` (diseño, sección 3) |
| Off-chain | serialización canónica del AVIPScore (a fijar: texto canónico de ejemplo en `proof_of_service_demo`) |

> **Auditoría Merkle (2026-08-30) — CORREGIDO**: separación de dominio aplicada
> (`leaf = keccak256(0x00||data)`, `node = keccak256(0x01||left||right)`) y padding
> por **promoción de nodo impar** (fix CVE-2012-2459). `verify` ahora recibe el dato
> bruto de la hoja + `num_leaves` (un hash de nodo interno jamás verifica como hoja).
> Tests adversariales en `andromeda-crypto`.

> **Verificación on-chain sincronizada (2026-08-30)**: `verifyProof` del contrato
> ahora replica exactamente `andromeda_crypto::verify`: recibe **`numLeaves`** (para la
> promoción de nodos impares), usa prefijo 0x01 en nodos internos y consume todo el
> proof (`proofPos == proof.length`). **El `leaf` debe ser `keccak256(0x00 || datos)`
> calculado por el Indexer** (Rust `andromeda_crypto::leaf()`); Solidity NO aplica el
> prefijo 0x00 (responsabilidad off-chain del cliente/Indexer).

> **Pendiente de diseño**: la **serialización canónica definitiva** del AVIPScore
> (hoja Merkle) debe fijarse en el diseño final para que Indexer y agregador coincidan
> byte a byte. La de ejemplo (texto `wallet|total|technical|...`) está en
> `examples/proof_of_service_demo.rs`.

---

## 8. Riesgos y dependencias

1. **GIP-0066**: los nombres/formas de `DataService`/`PaymentsEscrow` son especulativos.
   → Contactar a Edge & Node; ajustar el diseño cuando se publique la especificación.
2. **Testnet Horizon**: no disponible aún → Bloque C condicionado.
3. **Firma on-chain**: ed25519 en Solidity requiere precompiles (0x0b) o libs
   (Solady). Decisión: el contrato valida la firma solo si el precompile está
   disponible; si no, la verificación de `ProofOfService` queda off-chain (agregador)
   y el contrato valida solo la inclusión Merkle.
4. **Stake/slashing**: requiere el DisputeManager de Horizon (Bloque C).

---

## 9. Implementación del Bloque C (preview)

- C1: registrar el Data Service en testnet Horizon, invitar 2–3 Indexers.
- C2: auditoría externa ($8,000): motor AVIP (determinismo, overflow), `andromeda-crypto`,
  contrato.
- C3: simulación de disputas (Fishermen) contra un Indexer malicioso.
- C4: documentación para Indexers y lanzamiento del Trust Index.

