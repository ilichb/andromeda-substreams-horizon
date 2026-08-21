# Plan de Implementación — Andromeda Core × The Graph Horizon (Fase 1)

### Prototipo Substreams + Motor AVIP Determinista en Rust

**Para:** un agente de desarrollo sin contexto previo del proyecto
**De:** Ilich Blanco (CEO, Andromeda Computer / Andromeda Core Protocol)
**Contexto de esta tarea:** el agente que trabajó el diseño previo agotó su cuota. Este documento reemplaza esa continuidad — contiene todo lo que ese agente y yo ya decidimos, para que no tengas que redescubrirlo ni adivinarlo.

---

## 0. Lo primero que debes saber — límites duros

1. **Trabajas en un repositorio NUEVO y AISLADO**: `andromeda-substreams-horizon` (organización GitHub `AndromedaCore`). No es este mismo documento el que vive ahí — el repo probablemente está vacío o casi vacío cuando empieces.
2. **NUNCA toques el monorepo `coreV`** (a veces referenciado como `andromeda-core1` en local). Ese repo corre en producción real — incluye el **FES Pilot de Rootstock**, que está en revisión activa con el equipo de Rootstock Collective y fue aprobado apenas el 10 de agosto de 2026. Cualquier cambio ahí, aunque sea accidental, tiene riesgo real de negocio. Si necesitas leer algo de ese repo como referencia, este documento ya te da todo lo necesario citado textualmente — no deberías necesitar clonarlo ni tocarlo.
3. **NUNCA** propongas ni implementes cambios sobre la cadena **Rootstock (RSK)** para este trabajo. RSK no tiene endpoint Firehose/Substreams nativo hoy. La cadena objetivo de este prototipo es **Arbitrum**.
4. Si algo en este documento es ambiguo o parece contradecir lo que encuentres en el código, **detente y pregunta** en vez de asumir — no inventes alcance nuevo.

---

## 1. Contexto del proyecto (resumen)

**Andromeda Core** es un protocolo de reputación multi-chain (AVIP — Andromeda Verifiable Identity Protocol). Calcula un `TrustScore` (0-100) para wallets/builders combinando actividad técnica, de gobernanza y comunitaria, con decaimiento temporal y detección de anomalías.

Andromeda presentó una propuesta de **Core Grant ($55,000 USD)** a **The Graph Foundation** para construir el primer "Verifiable Reputation Data Service" sobre **Graph Horizon**: un servicio que transforma flujos de datos indexados por **Substreams** en TrustScores anclados criptográficamente, distribuidos vía The Graph Gateway y monetizados nativamente con **TAPv2**.

La propuesta ya fue presentada a The Graph (reunión + equipo de grants), está en espera de respuesta. Independiente de esa respuesta, se decidió empezar a construir el prototipo técnico ahora.

**Esta tarea cubre únicamente la Fase 1 del roadmap del grant** (semanas 1-4 según el documento de propuesta): *"Codesign of Substreams: Event schema, chain filters, and Rust prototype of the Substreams."*

---

## 2. Objetivo de esta tarea

Construir, en el repo nuevo y aislado, un prototipo funcional que:

1. Defina el esquema `CanonicalEvent` (Protobuf) para eventos de gobernanza en una cadena EVM soportada por Substreams.
2. Extraiga eventos reales de gobernanza on-chain (no simulados) vía un módulo Substreams en Rust, apuntando a **Arbitrum** (One o Sepolia testnet).
3. Reimplemente el motor de cálculo AVIP (`ReputationEngineService`) en Rust, usando **aritmética de punto fijo** (determinismo bit-a-bit, requerido por el sistema de disputas de Graph Horizon) — **corrigiendo** un bug de decaimiento temporal que existe en la versión actual TypeScript (ver sección 6.7, es importante).
4. Deje el pipeline probado end-to-end contra al menos un bloque histórico real de Arbitrum DAO.

**No** es objetivo de esta tarea: Merkle proofs de indexadores, integración TAPv2/PaymentsEscrow, registro como Data Service en Horizon, ni ningún despliegue a producción. Eso es Fase 2 (tarea separada, futura).

---

## 3. Alcance — Dentro y Fuera

### ✅ Dentro de alcance
- Repo nuevo `andromeda-substreams-horizon`, estructura de proyecto Rust/Substreams desde cero.
- Esquema Protobuf `CanonicalEvent.proto`.
- Manifiesto `substreams.yaml` apuntando a Arbitrum.
- Módulo Rust que filtra y decodifica eventos de un contrato Governor real de Arbitrum DAO (ver sección 6.2).
- Motor AVIP reimplementado en Rust con punto fijo (`fixed` + `cordic`), incluyendo la corrección del decay.
- Tests unitarios de determinismo y de decay.
- `substreams build` / `substreams pack` funcionando sin warnings.
- Una corrida manual (`substreams run`) contra un bloque histórico real donde ocurrió una propuesta de Arbitrum DAO, con el `CanonicalEvent` resultante documentado.

### ❌ Fuera de alcance — no lo hagas aunque el paper de la propuesta lo mencione
- Merkle proofs / aggregator de indexadores.
- Integración con TAPv2, GraphTally o PaymentsEscrow.
- Registro real como Data Service en Graph Horizon (eso requiere stake GRT real).
- Cualquier cambio a Rootstock, al monorepo `coreV`, o al FES Pilot.
- Desplegar nada a mainnet de producción.
- Modificar `reputation-engine.service.ts` original en TypeScript — solo lo **lees** como referencia (está pegado completo en la sección 6.5, no necesitas ir a buscarlo).

---

## 4. Reglas no negociables

| Regla | Por qué |
|---|---|
| Todo el cálculo de score usa aritmética de **punto fijo**, nunca `f32`/`f64` | El sistema de disputas de Horizon exige que dos Indexadores distintos obtengan el **mismo resultado bit-a-bit**. Punto flotante no lo garantiza entre plataformas/arquitecturas. |
| El código target es **`wasm32-unknown-unknown`** (Substreams compila a WASM) | Cualquier crate que dependa de `std` o de funciones de libm de la plataforma puede no compilar o no ser determinista. Verifica `no_std` compatibility de cada dependencia. |
| Usa datos **reales** de gobernanza de Arbitrum DAO, no contratos mock, como demo principal | Un TrustScore calculado sobre actividad inventada es una demo débil frente a The Graph. Mock data solo como fixture de test unitario, no como demo. |
| `technical`, `governance`, `community` del `CanonicalEvent`/output final siempre en rango **[0, 100]**, garantizado programáticamente | Es el invariante documentado en el contrato TypeScript existente (`ecosystem-normalizer.interface.ts`) — dos servicios del sistema TypeScript ya lo asumen así. |
| No agregues dependencias con licencias no permisivas sin preguntar | Estándar de higiene para un proyecto que se va a auditar externamente. |

---

## 5. Arquitectura objetivo (flujo de datos de este prototipo)

```
[Arbitrum One / Arbitrum Sepolia]
        |
        ↓  (eventos ProposalCreated, VoteCast del contrato Governor)
[Substreams Module — Rust, compila a WASM]
        |  filtra + decodifica logs del contrato Governor
        ↓
[CanonicalEvent (Protobuf)]
        |
        ↓
[AVIP Runtime — Rust, punto fijo]
        |  normaliza → calcula technical/governance/community
        |  aplica decay asimétrico (usando block_timestamp real)
        |  calcula entropía de Shannon + sigmoid de confianza
        ↓
[AVIPScore { total, technical, governance, community, behavioralConfidence, isAnomaly }]
```

Este flujo reemplaza, **solo dentro de este repo nuevo**, lo que en el sistema TypeScript actual hacen en conjunto `rootstock-connector.ts` → `rootstock.normalizer.ts` → `reputation-engine.service.ts` — pero para Arbitrum, en Rust, y de forma determinista.

---

## 6. Especificación técnica

### 6.1 Estructura del repositorio nuevo

```
andromeda-substreams-horizon/
├── Cargo.toml                         # workspace root
├── substreams.yaml                    # manifiesto Substreams
├── proto/
│   └── canonical_event.proto
├── src/
│   ├── lib.rs                         # entry point del substreams module (map_events, etc.)
│   ├── governor_abi.rs                # bindings/ABI del contrato Governor (via substreams-ethereum + abigen)
│   ├── canonical_event.rs             # construcción del CanonicalEvent desde logs decodificados
│   └── avip/
│       ├── mod.rs
│       ├── engine.rs                  # port de reputation-engine.service.ts
│       ├── fixed_math.rs              # wrappers sobre fixed + cordic
│       └── tests.rs                   # determinismo + decay
├── tests/
│   └── integration_test.rs            # corrida contra bloque histórico conocido
└── README.md
```

### 6.2 Cadena y contrato objetivo — Arbitrum DAO Governor

- Target primario: **Arbitrum Sepolia** (testnet, para desarrollo/CI). Target de demo final: **Arbitrum One** (mainnet), solo lectura, contra un bloque histórico conocido.
- Contrato: el **Governor** de Arbitrum DAO — mismo patrón OpenZeppelin Governor que indexa Tally (Arbitrum DAO usa `ArbitrumGovernor`, extendiendo OZ Governor con voto por delegación). Busca la dirección oficial del contrato Governor de Arbitrum DAO en la documentación pública de Arbitrum o en Tally (`tally.xyz/gov/arbitrum`) — no la inventes, verifícala antes de hardcodearla.
- Eventos a indexar (estándar OZ Governor):
  - `ProposalCreated(uint256 proposalId, address proposer, ...)`
  - `VoteCast(address indexed voter, uint256 proposalId, uint8 support, uint256 weight, string reason)`
  - Opcional si el tiempo alcanza: `Transfer` del token de gobernanza (ARB), para aproximar señal de stake/community igual que hace `rootstockNormalizer` con `totalStaked`.
- Usa `substreams-ethereum` (crate oficial de StreamingFast) para el ABI binding y la decodificación de logs — no decodifiques logs a mano.

> **DECISIÓN DE RED — registrada el 2026-08-20 (no reabrir sin Ilich).**
> Tras verificar on-chain y en la doc oficial de Arbitrum, este prototipo indexa **exclusivamente Arbitrum One (mainnet), en modo solo lectura**. No se usa Arbitrum Sepolia ni ningún camino de testnet: (1) Substreams solo **lee** eventos, no envía transacciones, así que no hay riesgo de escritura en mainnet; (2) el Governor real del DAO de Arbitrum **no existe en Sepolia**. Direcciones verificadas en Arbitrum One: Core Governor `0xf07DeD9dC292157749B6Fd268E37DF6EA38395B9`, Treasury Governor `0x789fC99093B09aD01C34DC7251D0C89ce743e5a4`, token ARB `0x912CE59144191C1204E64559FE8253a0e49E6548`. `initialBlock: 72813216` en `substreams.yaml` = día del deploy del Governor/airdrop en Arbitrum One.

### 6.3 Esquema CanonicalEvent (Protobuf)

Este es el esquema base — adaptado del propuesto en el paper original de Andromeda (que estaba pensado para Solana) al contexto EVM/Arbitrum:

```protobuf
syntax = "proto3";

package andromeda.avip.v1;

message CanonicalEvent {
  string chain = 1;             // "arbitrum-one" | "arbitrum-sepolia"
  string tx_hash = 2;           // 0x...
  uint64 block_number = 3;      // equivalente EVM a block_slot en el paper
  uint64 block_timestamp = 4;   // Unix timestamp del bloque — CRÍTICO, alimenta el decay
  string wallet = 5;            // formato: did:andromeda:evm:0x...
  string action = 6;            // "governance.propose" | "governance.vote"
  EventMetadata metadata = 7;
}

message EventMetadata {
  string proposal_id = 1;
  uint64 vote_weight = 2;       // peso del voto, ya en unidades del token (no wei crudo)
  string outcome = 3;           // "for" | "against" | "abstain" | "" (vacío si es propuesta, no voto)
  string contract_address = 4;
  uint32 log_index = 5;
}
```

Nota de diseño: `block_timestamp` existe específicamente para resolver el punto de la sección 6.7 — sin este campo, el decay no se puede calcular nunca, que es exactamente el bug actual.

> **Nota de implementación (Incremento 1, 2026-08-20):** en el `.proto` real del repo, `EventMetadata.vote_weight` se implementó como `string` (decimal ASCII) en vez de `uint64`, porque el peso de voto del token ARB (~1e26–1e28 wei) desborda `uint64` (máx 1.8e19). Además se añadió el mensaje contenedor `CanonicalEvents { repeated CanonicalEvent events = 1; }`, porque los módulos `map` de Substreams devuelven un único mensaje. Ambas adaptaciones están documentadas en el propio `proto/canonical_event.proto`.

### 6.4 Manifiesto `substreams.yaml`

Sigue la convención estándar de un manifiesto Substreams para Ethereum/Arbitrum:
- `specVersion: v0.1.0`
- Define el módulo `map_events` (`kind: map`), input `sf.ethereum.type.v2.Block`, output `andromeda.avip.v1.CanonicalEvent` (o un `repeated CanonicalEvent` si un bloque trae varios eventos).
- `network: arbitrum-sepolia` para desarrollo (verifica el nombre exacto de red que use el endpoint Firehose que consigas — StreamingFast o Pinax son los proveedores típicos de endpoints Substreams para Arbitrum).
- Filtra por la dirección del contrato Governor (sección 6.2) usando `initialBlock` cercano al despliegue del contrato para no indexar desde el génesis innecesariamente.

> **Nota de implementación (2026-08-20):** en `specVersion: v0.1.0` el campo `network` **no existe** en el manifiesto (el CLI lo rechaza); la red la determina el endpoint Firehose al correr (`substreams run -e <endpoint>`). El manifiesto real usa `initialBlock: 72813216`. Endpoints verificados: Arbitrum One → `arbone.substreams.pinax.network:443` / `arb-one.streamingfast.io:443`.

### 6.5 Motor AVIP — lógica de referencia (fuente de verdad, PORTAR TAL CUAL salvo la corrección de 6.7)

Este es el código TypeScript real y actual del motor AVIP (`reputation-engine.service.ts` en el repo `coreV`, ruta `src/lib/services/reputation/`). **No lo vayas a buscar en ningún repo — está completo aquí, es la fuente de verdad para portar a Rust:**

```typescript
export interface AVIPScore {
    total: number;      // 0..100
    technical: number;
    governance: number;
    community: number;
    behavioralConfidence: number; // 0..1
    isAnomaly: boolean;
    decayedAt: string;   // ISO timestamp
}

export class ReputationEngineService {
    // Constants from Core Paper v3.1
    private readonly LAMBDA_POS = 0.001;   // positive events decay
    private readonly LAMBDA_NEG = 0.003;   // negative events (3x faster)
    private readonly ENTROPY_THRESHOLD = 3.8;
    private readonly MIN_CONFIDENCE = 0.1;

    // Weights
    private readonly TECH_WEIGHT = 0.5;
    private readonly GOV_WEIGHT = 0.3;
    private readonly COM_WEIGHT = 0.2;

    async calculateScore(data: any): Promise<AVIPScore> {
        const anomalyScore = this.detectAnomalies(data);
        const behavioralConfidence = this.sigmoid(2 - anomalyScore);

        const technical = this.calculateDimensionScore(data.technical || 0, this.LAMBDA_POS);
        const governance = this.calculateDimensionScore(data.governance || 0, this.LAMBDA_POS);
        const community = this.calculateDimensionScore(data.community || 0, this.LAMBDA_POS);

        const confidenceFactor = 0.7 + (0.3 * behavioralConfidence);
        const cSquare = confidenceFactor;

        const baseTotal = (technical * this.TECH_WEIGHT) +
                          (governance * this.GOV_WEIGHT) +
                          (community * this.COM_WEIGHT);

        const total = Math.min(100, Math.max(0, baseTotal * cSquare));

        return {
            total: parseFloat(total.toFixed(2)),
            technical: parseFloat(technical.toFixed(2)),
            governance: parseFloat(governance.toFixed(2)),
            community: parseFloat(community.toFixed(2)),
            behavioralConfidence: parseFloat(behavioralConfidence.toFixed(4)),
            isAnomaly: anomalyScore > this.ENTROPY_THRESHOLD,
            decayedAt: new Date().toISOString()
        };
    }

    private calculateDimensionScore(baseScore: number, lambda: number, lastEventDays: number = 0): number {
        // R(t) = R0 * exp(-λ * t) — asymmetric decay from Core Paper v3.1
        const t = Math.max(0, lastEventDays);
        return baseScore * Math.exp(-lambda * t);
    }

    private detectAnomalies(data: any): number {
        // Shannon entropy H(X) = -Σ p(x) * log2(p(x))
        const events: number[] = [
            data.technical || 0,
            data.governance || 0,
            data.community || 0,
            data.verifiedCount || 0,
            data.totalMilestones || 0,
        ].filter(v => v > 0);

        if (events.length === 0) return 2.5;
        const total = events.reduce((sum, v) => sum + v, 0);
        if (total === 0) return 2.5;

        const probs = events.map(v => v / total);
        const entropy = -probs.reduce((sum, p) => {
            if (p <= 0) return sum;
            return sum + p * Math.log2(p);
        }, 0);

        const maxEntropy = Math.log2(events.length);
        const normalizedEntropy = maxEntropy > 0 ? entropy / maxEntropy : 0;

        return parseFloat((normalizedEntropy * 4).toFixed(3));
    }

    private sigmoid(z: number): number {
        return 1 / (1 + Math.exp(-z));
    }
}
```

Y el contrato de input estándar (`AVIPNormalizedInput`, de `ecosystem-normalizer.interface.ts`), que debes replicar como el tipo de entrada de tu motor Rust:

```typescript
export interface AVIPNormalizedInput {
  technical:       number;   // 0..100
  governance:      number;   // 0..100
  community:       number;   // 0..100
  verifiedCount:   number;   // entero ≥ 0  (usado en entropía)
  totalMilestones: number;   // entero ≥ 0
}
```

Constantes que **debes preservar exactamente** al portar: `LAMBDA_POS = 0.001`, `LAMBDA_NEG = 0.003`, `TECH_WEIGHT = 0.5`, `GOV_WEIGHT = 0.3`, `COM_WEIGHT = 0.2`, `ENTROPY_THRESHOLD = 3.8`, `MIN_CONFIDENCE = 0.1`. No las cambies ni las "mejores" — son parte del Core Paper v3.1 y cambiar el resultado numérico frente a la versión TypeScript existente rompería consistencia entre sistemas.

> **Nota de implementación (2026-08-20):** el código anterior fue contrastado byte a byte con el archivo real del monorepo `coreV` y **coincide exactamente** (excepto por comentarios). Se confirma el bug de la sección 6.7.

### 6.6 Librería de punto fijo

Usa **`fixed`** (versión **1.x estable**, NO la 2.0 alpha — esa requiere compilador nightly y `generic_const_exprs`, riesgo innecesario para un proyecto con timeline de grant) combinado con **`cordic`** para las funciones `exp`/`ln` (usadas en el decay y en el sigmoid). Ambas son `no_std`-compatibles y no dependen de libm de la plataforma — CORDIC calcula estas funciones con shifts y sumas puramente enteras, lo cual es lo que garantiza el determinismo bit-a-bit entre Indexadores.

Elige un tipo con suficiente precisión fraccional para que el resultado final, redondeado a 2 decimales, coincida razonablemente con lo que produciría la versión TypeScript (usa esto como test de sanity, no como requisito de igualdad exacta — punto fijo y punto flotante nunca van a coincidir bit a bit entre sí, lo que debe coincidir bit a bit es Rust-vs-Rust en máquinas distintas).

Si en el camino `fixed`+`cordic` da problemas de compilación bajo `wasm32-unknown-unknown`, la alternativa de respaldo es **`substrate-fixed`** (fork de `fixed` hecho para runtimes de Substrate/Polkadot, con `exp`/`log`/`pow` ya integrados) — pero empieza con `fixed`+`cordic` como plan principal.

> **Nota de implementación (2026-08-20, actualizada 2026-08-21):** hallazgo con evidencia — `fixed` 1.31.0 **no expone** `exp`/`ln`/`log2` fraccionales (solo `int_log2` entero) y `cordic` 0.1.5 solo trae `exp`/trig, sin `ln`/`log2`; por lo tanto la combinación principal del plan no puede calcular el decay ni la entropía de Shannon. Se aplicó el **respaldo que este mismo plan documenta: `substrate-fixed` 0.6.0** (MIT/Apache-2.0, `no_std`, fork de `fixed` con `transcendental::{exp, ln, log2, pow}` integrados y usados en runtimes de Substrate). La API es la de `fixed` 0.5.x (`FixedI64<U40>`, `from_num`, `round`, `to_bits`). Verificado: compila a `wasm32-unknown-unknown` y los sanity tests contra el TS pasan.


### 6.7 El bug de decay que DEBES corregir, no portar

En el código TypeScript de referencia (sección 6.5), `calculateDimensionScore` recibe un tercer parámetro `lastEventDays` con default `0` — y en `calculateScore`, se llama **sin pasar ese tercer argumento**:

```typescript
const technical = this.calculateDimensionScore(data.technical || 0, this.LAMBDA_POS);
```

Como resultado, `Math.exp(-lambda * 0) = 1` siempre, y el decaimiento nunca se aplica en producción hoy — aunque la fórmula "existe" en el código.

**En tu implementación Rust, esto debe corregirse.** Ahora sí tienes el dato que faltaba: `block_timestamp` viene en cada `CanonicalEvent` (sección 6.3). Calcula `lastEventDays` como la diferencia entre el timestamp del bloque actual (o el momento de evaluación) y el `block_timestamp` del evento correspondiente, en días, y pásalo de verdad a la función de decay. El decay asimétrico (`λ_pos = 0.001` para eventos positivos, `λ_neg = 0.003` para negativos — 3x más rápido) debe quedar realmente funcional en este prototipo. Esto es, de hecho, una mejora real sobre el sistema actual, y vale la pena mencionarlo así en cualquier reporte de progreso.

### 6.8 Invariante de escala 0..100

Cualquier valor `technical`, `governance`, `community` que tu módulo produzca — antes y después de pasar por el motor AVIP — debe estar garantizado programáticamente en el rango `[0, 100]` (clamp explícito, no solo "debería quedar así por construcción"). Este invariante ya está documentado y asumido por otros servicios del sistema TypeScript existente (`ecosystem-normalizer.interface.ts`), y hay al menos un caso conocido en ese mismo sistema (fuera de este repo, no lo toques) donde no se respetó y produjo un bug de escala. No repitas ese patrón aquí.

---

## 7. Plan de verificación

**Tests automatizados (Rust):**
- Test de determinismo: mismos inputs → misma salida binaria exacta, corrido al menos dos veces / en modos de compilación distintos si es posible.
- Test de decay: verificar que un evento con `lastEventDays = 0` da score sin decaer, y que `lastEventDays` creciente reduce el score de forma monótona, con `λ_neg` decayendo más rápido que `λ_pos` para el mismo `t`.
- `substreams build` y `substreams pack` sin warnings.
- Validación estática del `.proto`.

**Verificación manual:**
- `substreams run` local contra el endpoint Firehose de Arbitrum (Sepolia primero, luego One), apuntado a un bloque histórico conocido donde ocurrió una propuesta real de Arbitrum DAO.
- Documentar el `CanonicalEvent` resultante y el `AVIPScore` calculado, con capturas o logs, como evidencia para el reporte de progreso de la Fase 1.

---

## 8. Entregables esperados al final de esta tarea

1. Repo `andromeda-substreams-horizon` con la estructura de la sección 6.1, pusheado a GitHub bajo la organización `AndromedaCore`.
2. Módulo Substreams funcional, compilando a WASM sin errores.
3. Motor AVIP en Rust con punto fijo, con el decay corregido (sección 6.7) y tests pasando.
4. Un `README.md` en el repo nuevo explicando cómo correr el prototipo localmente.
5. Un resumen corto (puede ser el mismo README o un archivo aparte) de qué bloque histórico de Arbitrum DAO se usó para la prueba manual y qué resultado dio.

---

## 9. Si algo no cuadra

Si en el camino descubres que el contrato Governor de Arbitrum DAO no es fácilmente indexable, que el endpoint Firehose de Arbitrum tiene restricciones inesperadas, o que `fixed`+`cordic` no compila bien a wasm32 y necesitas cambiar de librería — **para y reporta el hallazgo antes de improvisar una solución distinta al plan**. Este documento representa decisiones ya discutidas con Ilich; un cambio de rumbo técnico grande debería confirmarse con él, no asumirse.

> **DECISIÓN DE RED — registro en sección 9 (2026-08-20, Ilich).**
> La red quedó decidida como **Arbitrum One (mainnet) exclusivamente**, en modo solo lectura, y NO debe reabrirse esta pregunta en sesiones futuras: el Governor de Arbitrum DAO no está desplegado en Arbitrum Sepolia (verificado on-chain y en la doc oficial de Arbitrum); Substreams solo lee eventos y no envía transacciones. Detalle completo en la nota de la sección 6.2. Cualquier mención futura a "Sepolia para desarrollo" en este documento debe leerse como superada por esta decisión.






