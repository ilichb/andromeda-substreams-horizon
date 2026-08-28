# INFORME TÉCNICO DE AUDITORÍA Y PLAN DE ACCIÓN PARA FASE 2 (VERSIÓN CORREGIDA)

Proyecto: Andromeda Core × The Graph Horizon  
Repositorio: ilichb/andromeda-substreams-horizon  
Fecha de análisis: 28 de agosto de 2026  
Versión del informe: 2.0 (correcciones por verificación local)  
---

## 1\. RESUMEN EJECUTIVO (Corregido)

Estado general: La Fase 1 está completada al 100%. Todos los módulos críticos existen y están testeados (22/22 pruebas pasan). El repositorio contiene:

* src/map\_events.rs (4 tests directos) que filtra y decodifica eventos del Governor de Arbitrum DAO.  
* src/avip/normalizer.rs que convierte CanonicalEvent en AVIPNormalizedInput.  
* src/avip/engine.rs con el motor de punto fijo determinista.  
* src/avip/fixed\_math.rs con las operaciones trascendentales sobre FixedI64\<U40\>.

Precisiones técnicas clave (correcciones respecto a la versión anterior del informe):

1. El tipo de punto fijo es FixedI64\<U40\> (Q24.40), no Q32.32. Esto da 24 bits para la parte entera y 40 bits para la parte fraccionaria, con rango y precisión más que suficientes para el cálculo de reputación.  
2. El redondeo es puramente aritmético ((x \* 100).round() / 100), sin conversión a f64 en ningún punto del pipeline. El motor no utiliza to\_num() en la ruta crítica, manteniendo el determinismo bit-a-bit absoluto.  
3. La cifra de 2,906 eventos se refiere a los VoteCast detectados vía RPC para la primera propuesta de gobernanza; la corrida de substreams run procesó bloques puntuales (propuesta y voto) como prueba de concepto. La afirmación de que "se procesaron datos reales de Arbitrum One" sigue siendo válida, pero se matiza la magnitud.

Brechas críticas para la Fase 2 (sin cambios, siguen vigentes):

1. λ\_neg no está cableado – la función lambda\_neg() existe pero no se invoca en calculate\_score.  
2. Ponderación por vote\_weight ausente – el normalizador cuenta eventos, no acumula pesos.  
3. No hay generación de Merkle Trees ni pruebas de inclusión – componente esencial para la verificabilidad sin confianza.

Recomendación estratégica (sin cambios): Iniciar la Fase 2 de inmediato enfocándose en el Bloque A (cableado de λ\_neg, ponderación por peso y creación de la crate criptográfica).  
---

## 2\. ANÁLISIS DE CÓDIGO POR COMPONENTE (CORREGIDO)

### 2.1. Motor AVIP (src/avip/engine.rs)

| Aspecto | Estado | Observación corregida |
| :---- | :---- | :---- |
| Tipo numérico | ✅ FixedI64\<U40\> | Q24.40 (24 bits enteros, 40 fraccionales). Rango: ±16 millones, precisión de 9e-13, más que suficiente. |
| Redondeo | ✅ Puro punto fijo | No usa f64. Operaciones: round\_2, round\_3, round\_4 sobre Q. |
| Decaimiento temporal | ✅ Correcto | t\_days real, exp(-λ\*t). |
| λ\_pos | ✅ Usado | LAMBDA\_POS \= 0.001. |
| λ\_neg | ⚠️ Definido pero no usado | LAMBDA\_NEG \= 0.003 existe, \#\[allow(dead\_code)\], no se invoca. |
| Ponderación por vote\_weight | ❌ Ausente | AVIPNormalizedInput solo contiene conteos. |

Comprobación de determinismo: El motor nunca convierte a coma flotante en la ruta de cálculo. Todas las operaciones (exp, log2, sigmoid) operan sobre FixedI64\<U40\>. Esto garantiza bit-a-bit idéntico entre Indexers, clave para el sistema de disputas.  
---

### 2.2. Esquema Protobuf (proto/canonical\_event.proto)

| Campo | Estado | Observación |
| :---- | :---- | :---- |
| vote\_weight | ✅ Capturado como string | Correcto para uint256 (hasta 1e28 wei). |
| outcome | ✅ Capturado | "for", "against", "abstain". |
| block\_timestamp | ✅ Capturado | Clave para decaimiento. |

Conclusión: El esquema contiene toda la información necesaria para la Fase 2\.  
---

### 2.3. Módulo de Mapeo (src/map\_events.rs) – CORRECCIÓN: SÍ EXISTE

El informe anterior indicaba que este archivo no se había proporcionado. Verificación local confirma que existe (4,510 bytes) con 4 pruebas directas integradas.  
Funcionalidad verificada:

* Filtra eventos del Governor de Arbitrum DAO (Core y Treasury).  
* Decodifica ProposalCreated y VoteCast utilizando la ABI de OpenZeppelin v4.7.3.  
* Construye CanonicalEvent con todos los metadatos (incluyendo vote\_weight y outcome).  
* Incluye tests de fixtures con ethabi para casos borde (uint256 con bit alto).

Estado: ✅ Operativo y testeado.  
---

### 2.4. Normalizador de Arbitrum (src/avip/normalizer.rs) – CORRECCIÓN: SÍ EXISTE

El informe anterior indicaba que no se había proporcionado. Verificación local confirma que existe y está implementado.  
Funcionalidad verificada:

* Toma un vector de CanonicalEvent y una wallet objetivo.  
* Cuenta propuestas (governance.propose) y votos (governance.vote).  
* Aplica fórmulas lineales con saturación a 100 para technical, governance y community.  
* Ignora eventos de otras wallets.

Limitación confirmada (brecha para Fase 2):

* Solo cuenta eventos, no utiliza vote\_weight ni distingue outcome.  
* Un voto de 1 wei tiene el mismo impacto que un voto de 1M ARB.

Estado: ✅ Funcional para Fase 1, ❌ Insuficiente para Fase 2\.  
---

### 2.5. Pruebas de Integración (tests/integration\_test.rs)

* 22/22 pruebas pasan.  
* Cubren decodificación de logs, normalización, motor, determinismo y rango \[0,100\].  
* No cubren λ\_neg ni ponderación por peso (porque no están implementados).

---

## 3\. GAP ANALYSIS: FASE 1 → FASE 2 (Sin cambios)

| Requisito de la Propuesta (PDF) | Estado Actual | Trabajo Pendiente |
| :---- | :---- | :---- |
| Decaimiento asimétrico (λ\_neg \= 0.003) | ❌ No cableado | Definir señal de "evento negativo" (outcome \== "against"). Modificar calculate\_score. |
| Ponderación por vote\_weight | ❌ No implementada | Acumular pesos en normalizador. Escalar contribuciones. |
| Generación de Merkle Roots | ❌ No existe | Crear crate andromeda-crypto con árboles balanceados (keccak). |
| Verificación de pruebas (Merkle Inclusion) | ❌ No existe | Implementar verificador off-chain. |
| Firma de Proof of Service por Indexer | ❌ No existe | Definir estructura y flujo. |
| Smart Contract AVIPDataService.sol | ❌ No existe | Diseñar contrato base Horizon (GIP-0066). |
| Integración con TAPv2 / PaymentsEscrow | ❌ No existe | Configurar flujo de pagos 85/15. |
| Eventos Transfer de ARB | ❌ No indexados | Ampliar Substreams (señal de stake/community). |

---

## 4\. PLAN DE ACCIÓN PARA LA FASE 2 (Sin cambios estructurales)

### Bloque A – Inmediato (1-2 semanas) – Sin dependencias externas

A1. Cablear λ\_neg en el motor AVIP

* Añadir campo negative\_events\_count (o total\_negative\_weight) al AVIPNormalizedInput.  
* Modificar calculate\_score: si existen eventos negativos, usar lambda\_neg para el decaimiento de las dimensiones afectadas.  
* Actualizar el normalizador para contar/acumular votos "against".

A2. Ponderación por vote\_weight

* En normalizer.rs, acumular la suma de vote\_weight (convertido de string a FixedI64\<U40\>).  
* Normalizar: dividir por el máximo peso del conjunto o por el supply total del bloque.  
* Aplicar el factor de ponderación a las dimensiones (especialmente governance).

A3. Crear crate criptográfica andromeda-crypto (Merkle)

* Implementar árbol binario balanceado con hashes keccak256 (crate sha3 o tiny-keccak, compatibles con no\_std y wasm32).  
* Generación de prueba de inclusión (ruta de hermanos, O(log N)).  
* Verificación de prueba off-chain.  
* Nota sobre coreV: Si el proyecto madre ya tiene esta lógica, se podrá extraer y unificar posteriormente. Por ahora, se puede implementar desde cero en este repo para no bloquear el avance.

A4. Definir estructura ProofOfService (Protobuf)

* Campos: indexer\_id, batch\_root, timestamp, signature.  
* Firma con secp256k1 o ed25519.

A5. Actualizar pruebas

* Añadir tests con votos en contra y diferentes pesos.  
* Verificar determinismo con λ\_neg activo.

---

### Bloque B – Diseño y Preparación (2-3 semanas) – Parcialmente dependiente

B1. Diseño del contrato AVIPDataService.sol

* Basado en especulación de GIP-0066 (DataService, DataServicePausable, DataServiceFees).  
* Funciones de registro, stake y consulta.

B2. Integración con TAPv2 / PaymentsEscrow

* Definir flujo de pagos a través del Gateway.  
* Configurar distribución 85/15.

B3. Especificar anclaje de Merkle roots

* Frecuencia de anclaje (por lotes o por bloques).  
* Gas coste cubierto por el 15% de protocol fee.

B4. Documentación técnica (PHASE2\_DESIGN.md)  
---

### Bloque C – Testnet, Auditoría y Piloto (3-4 semanas) – Dependiente de la Fundación

C1. Despliegue en testnet de Horizon (cuando esté disponible)  
C2. Auditoría externa de seguridad (presupuestada: $8,000)  
C3. Simulación de disputas (Fishermen)  
C4. Preparación para producción y lanzamiento del Trust Index  
---

## 5\. RECOMENDACIONES ARQUITECTÓNICAS (Actualizadas)

1. Unificar el motor AVIP en una crate (andromeda-avip-engine) para que pueda ser usado por el Substreams, coreV y futuros servicios.  
2. Unificar la lógica Merkle en andromeda-merkle cuando se extraiga de coreV.  
3. Documentar el determinismo en la guía para Indexers, destacando que el tipo FixedI64\<U40\> y el redondeo puro garantizan identidad bit-a-bit.  
4. Establecer contacto directo con Edge & Node para seguimiento de GIP-0066.

---

## 6\. CRONOGRAMA ESTIMADO (Fase 2\)

| Bloque | Actividades | Duración | Dependencias |
| :---- | :---- | :---- | :---- |
| A | λ\_neg, ponderación, Merkle, pruebas | 2 semanas | Ninguna (inmediato) |
| B | Diseño de contratos, especificaciones | 2 semanas | Conocimiento parcial de GIP-0066 |
| C | Testnet, auditoría, piloto | 3-4 semanas | Fundación \+ testnet Horizon |
| Total |  | \~7-8 semanas |  |

---

## 7\. CONCLUSIONES FINALES

El informe ajustado refleja fielmente el estado real del repositorio. Las correcciones de los agentes locales han sido incorporadas:

* ✅ Se reconoce la existencia de map\_events.rs y normalizer.rs.  
* ✅ Se corrige el tipo de punto fijo a FixedI64\<U40\> (Q24.40).  
* ✅ Se aclara que el redondeo es puro, sin f64.  
* ✅ Se matiza la cifra de 2,906 eventos.

La viabilidad de la Fase 2 sigue siendo del 100% para el Bloque A. Recomiendo iniciar el desarrollo de inmediato mientras se espera la respuesta de la Fundación. El Bloque B puede diseñarse en paralelo, y el Bloque C queda condicionado a hitos externos.  

---

## 8\\. ESTADO DE IMPLEMENTACIÓN (actualización 2026-08-28)

* **Bloque A — COMPLETO**: A1 λ_neg cableado end-to-end · A2 ponderación por vote_weight · A3 crate andromeda-crypto (Merkle keccak256) + raíz Merkle por lote en map_events · A4 ProofOfService (proto) + firma ed25519 determinista · A5 pruebas (39/39 workspace). Todo compila a wasm32 y `substreams build`/`pack` OK.
* **Bloque B — ENTREGADO COMO DISEÑO (sin despliegue)**: `docs/PHASE2_DESIGN.md` (arquitectura, contrato AVIPDataService.sol, flujo TAPv2 85/15, anclaje Merkle, riesgos GIP-0066) + esqueleto de referencia `contracts/AVIPDataService.sol`. Condicionado a la especificación final de GIP-0066.
* **Bloque C — PENDIENTE**: requiere testnet Horizon, aprobación de la Fundación y auditoría externa ($8,000).
