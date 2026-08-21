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

## Evidencia de la corrida end-to-end (Incremento 3)

_Pendiente: se documentará aquí el bloque histórico real de Arbitrum DAO usado, los
`CanonicalEvent`s resultantes y el `AVIPScore` calculado._
