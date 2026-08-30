# FASE1_REPORT — Andromeda Core × The Graph Horizon (Fase 1)

Reporte de progreso del prototipo `andromeda-substreams-horizon`.

## Contexto

Prototipo Rust/Substreams (Fase 1 del Core Grant de The Graph Horizon): indexa eventos
de gobernanza **reales** del Governor de Arbitrum DAO (`ProposalCreated`, `VoteCast`)
como `CanonicalEvent`s y los alimenta a un motor **AVIP determinista en punto fijo**
(bit-a-bit entre Indexadores).

Red: **Arbitrum One (mainnet), solo lectura** — decisión registrada en
`implementation_plan_graph_horizon_fase1.md` (secciones 6.2 y 9).

## Estado del prototipo (2026-08-21)

- **Incremento 1**: esquema `CanonicalEvent`, ABI del Governor (eventos OZ v4.7.3),
  manifiesto `substreams.yaml` (`map_events`, `initialBlock: 72813216`).
- **Incremento 2**: módulo `map_events` funcional + motor AVIP en punto fijo
  (`substrate-fixed` 0.6, ver sección 6.6 del plan) con **decay corregido** (el bug de
  la versión TS donde el decay nunca se invoca, sección 6.7) + normalizer de Arbitrum.
- **Tests**: 22/22 pasan (determinismo bit-a-bit, decay, invariante `[0,100]`, sanity
  vs TypeScript, decodificación de logs con fixtures `ethabi` — incl. `uint256` con bit
  alto). Build WASM y `substreams build`/`pack` OK.

## Hallazgos técnicos

1. **`fixed` 1.31 no expone `exp`/`ln`/`log2` fraccionales** y `cordic` no trae
   `ln`/`log2` → se aplicó el respaldo documentado en el plan: `substrate-fixed` 0.6
   (MIT/Apache-2.0). Detalle en sección 6.6 del plan.
2. **El Governor de Arbitrum DAO no está en Sepolia** → red decidida: Arbitrum One
   exclusivo, solo lectura. Registrado en secciones 6.2 y 9 del plan.
3. **`vote_weight` como `string`** (decimal) en el proto: el peso de voto ARB
   (~1e26–1e28 wei) desborda `uint64`. Ver `proto/canonical_event.proto`.
4. **`c_square` no eleva al cuadrado nada** (remanente de la versión TS); se mantiene
   el comportamiento idéntico con nombre honesto (`confidence_factor`) en el engine.

## Limitaciones conocidas (Fase 1 — deliberadas)

- **Decay asimétrico solo parcial**: el decay temporal está **corregido y activo**
  (t real en días desde `block_timestamp`), pero el flujo de `calculate_score` usa
  `λ_pos = 0.001` para las tres dimensiones — igual que la versión TypeScript. `λ_neg
  = 0.003` está implementado y testeado a nivel de función
  (`calculate_dimension_score`), pero el pipeline todavía **no distingue eventos
  negativos** (el modelo `AVIPNormalizedInput` no tiene señal de "eventos negativos").
  Implementar `λ_neg` end-to-end requiere decidir qué señal es negativa.
- **El normalizer ignora `vote_weight` y `outcome`**: solo cuenta propuestas y votos;
  un voto con 1 wei puntúa igual que un voto con el 40% del supply en contra. La señal
  de peso y dirección del voto se captura en el `CanonicalEvent` (disponible para la
  Fase 2), pero la ponderación no está implementada en esta Fase 1.
- **`verifiedCount`/`totalMilestones`** en el normalizer se derivan de
  propuestas/votos (no hay milestones on-chain en el Governor).
- No se indexan `Transfer`s de ARB (stake/community) — señal pendiente, sección 6.2
  del plan ("opcional si el tiempo alcanza").

## Evidencia de la corrida end-to-end (Incremento 3 — 2026-08-21)

### Bloque histórico real usado

Primera propuesta on-chain del **Core Governor de Arbitrum DAO**
(`0xf07DeD9dC292157749B6Fd268E37DF6EA38395B9`), en **Arbitrum One**:

| Dato | Valor |
|---|---|
| Bloque | **72,951,811** (días después del deploy del Governor, 23-mar-2023) |
| `block_timestamp` | 1,679,605,512 |
| `proposal_id` | `0x857945cfc24b65bc2a56203fb294e752c38f63a95c66a8c03a005218765544e3` |
| proposer | `0xf07210273de1ad682650f8e283cbc98778b16652` |
| tx | `0x91226f5bfad5d1c0911ed590287734241f6b3101d8b60970911987dfa74fe37e` |

Voto real de esa propuesta (bloque **75,452,638**, voter
`0x625021be5903cde8a394e02ea8d597d5054c02fc`, support `against`, peso
`5,350,396,223,639,863,929,795` wei ≈ 5,350 ARB). Se detectaron **2,906 votos** para
esta propuesta en el rango ~74.95M–75.45M (vía `eth_getLogs`).

### `substreams run` contra Arbitrum One (endpoint Pinax, con API key)

Comando: `substreams run -e arbone.substreams.pinax.network:443 <spkg> map_events -s 72951811 -t 72951812 -o json`

`CanonicalEvent` resultante (real, decodificado por `map_events`):

```json
{
  "chain": "arbitrum-one",
  "txHash": "0x91226f5bfad5d1c0911ed590287734241f6b3101d8b60970911987dfa74fe37e",
  "blockNumber": "72951811",
  "blockTimestamp": "1679605512",
  "wallet": "did:andromeda:evm:0xf07210273de1ad682650f8e283cbc98778b16652",
  "action": "governance.propose",
  "metadata": {
    "proposalId": "0x857945cfc24b65bc2a56203fb294e752c38f63a95c66a8c03a005218765544e3",
    "contractAddress": "0xf07ded9dc292157749b6fd268e37df6ea38395b9"
  }
}
```

`CanonicalEvent` del voto (bloque 75,452,638):

```json
{
  "chain": "arbitrum-one",
  "txHash": "0x6378bb749d45bec4d8bdf54034d42299267b0bfff4f6943fec4aa8e9637ed417",
  "blockNumber": "75452638",
  "blockTimestamp": "1680230617",
  "wallet": "did:andromeda:evm:0x625021be5903cde8a394e02ea8d597d5054c02fc",
  "action": "governance.vote",
  "metadata": {
    "proposalId": "0x857945cfc24b65bc2a56203fb294e752c38f63a95c66a8c03a005218765544e3",
    "voteWeight": "5350396223639863929795",
    "outcome": "against",
    "contractAddress": "0xf07ded9dc292157749b6fd268e37df6ea38395b9"
  }
}
```

### `AVIPScore` calculado con el motor Rust (punto fijo)

Ejecutable: `cargo run --example avip_demo`. El demo reconstruye los `CanonicalEvent`s
**reales** capturados en la corrida y los pasa por `ArbitrumNormalizer::normalize`
(no hay inputs tecleados a mano). Inputs normalizados resultantes:

| Wallet | Input normalizado (tech/gov/com/verified/milestones) |
|---|---|
| proposer `0xf072…` | 25 / 20 / **10** / 1 / 1 |
| votante `0x625021…` | 5 / 5 / 4 / 1 / 0 |

| Wallet | Evaluación | total | technical | governance | community | confianza |
|---|---|---|---|---|---|---|
| proposer `0xf072…` | en el evento (t=0) | **12.64** | 25.00 | 20.00 | 10.00 | 0.2843 |
| proposer `0xf072…` | hoy (~1,140 días) | **4.05** | 8.00 | 6.40 | 3.20 | 0.2843 |
| votante `0x625021…` | en el evento (t=0) | **4.20** | 5.00 | 10.00 | 9.00 | 0.1948 |
| votante `0x625021…` | hoy (~1,130 días, **λ_neg activo**) | **0.56** | 1.61 | **0.34** | **0.30** | 0.1948 |

> **Fase 2 — corrección C² (2026-08-30, auditoría final):** el motor ahora aplica el
> cuadrado del factor de confianza conductual: `total = base_total · C_behaviour²`
> (fórmula comprometida del paper: `TrustScore = (Σ w_d·S_d) · C_behaviour²`). El motor
> TS de referencia (y versiones previas de este motor) no elevaban al cuadrado — bug
> heredado del TS, corregido deliberadamente. Efecto secundario documentado: el piso
> efectivo de la confianza baja de 70% a 49% (0.7²). Valores anteriores: proposer
> 16.10→5.15, votante 5.54→0.73.

> **Fase 2 (Bloque A1+A2, 2026-08-28):** el votante real emitió un voto "against" de
> ~5,350 ARB → el normalizer ahora pondera (`governance=10, community=9`, peso de 5,350
> ARB ≈ 5 puntos) y marca `negative_votes=1`, lo que activa el decaimiento `λ_neg`
> (0.003, 3× más rápido) en governance/community: por eso caen a 0.34/0.30 mientras
> technical (sin señal negativa) queda en 1.61. Antes de A1/A2 el votante daba 3.59 →
> 1.16 sin distinción de peso ni de dirección del voto.

> Corrección registrada (2026-08-21): una versión previa de este reporte tecleaba el
> input del proposer a mano con `community=0`; el valor correcto según la fórmula del
> normalizer es `community=10` (`min(0·4,60)+min(1·10,40)`). El demo ahora deriva los
> inputs desde los `CanonicalEvent`s reales, eliminando esa clase de error.

> El motor TypeScript de referencia (con el bug de la sección 6.7) devolvería siempre
> la fila "t=0": nunca aplica el decay. En este prototipo el decay temporal está
> **realmente activo**, lo que reduce el score de forma monótona según la antigüedad
> del evento.

