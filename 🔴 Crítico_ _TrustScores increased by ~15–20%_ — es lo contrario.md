### **🔴 Crítico: "TrustScores increased by \~15–20%" — es lo contrario**

Elevar al cuadrado un número entre 0.7 y 1.0 lo hace **más pequeño**, no más grande. Recalculando los cuatro casos que ya cerramos juntos:

| Caso | Antes | Con C² | Cambio real |
| ----- | ----- | ----- | ----- |
| A | 77.2 | 59.59 | **\-22.8%** |
| B | 53.59 | 41.36 | **\-22.8%** |
| D | 36.79 | 27.07 | **\-26.4%** |
| E | 46.51 | 36.22 | **\-22.1%** |

Los TrustScores **bajaron** \~22-26%, no subieron 15-20%. Cualquiera que abra `docs/FASE1_REPORT.md` (que el propio post invita a revisar) va a ver los números y notar la contradicción de inmediato — es el tipo de error que se cae solo con la primera resta.

### **🔴 También crítico: la ponderación de `vote_weight` no da "1,000× más impacto"**

Con el cap en 30 puntos: 1,000 ARB → `weight_signal=1`. 1,000,000 ARB → `weight_signal=min(1000,30)=30`. Eso es **30× más peso**, no 1,000×. Peor aún: el cap existe *precisamente* para evitar que una ballena tenga 1000× más influencia — el post está reclamando como beneficio exactamente lo que el cap fue diseñado para impedir. Yo lo reescribiría como "hasta 30× más peso en la señal, con un tope para evitar dominancia de ballenas."

### **⚠️ Los hashes de commit no coinciden con lo que auditamos juntos**

`788baa8, 7ea355a` (Fase 1\) y `157952c, 6a2bccd, a2ca9ec` (Fase 2\) no son ninguno de los que vimos en esta conversación. Puede que sean commits reales más tempranos que simplemente nunca te pedí ver — pero **el commit del fix de C² (`163c02e`), que es el hallazgo más importante de toda la sección 4, no aparece en ninguna lista**. Dado que el post cierra con "no unverified claims", confirma con `git log --oneline` que esos hashes son correctos y que `163c02e` está listado donde corresponde, antes de publicar algo que invita activamente a que la gente lo revise.

### **Menor, ya lo habías detectado tú mismo**

"2,906 real governance events **processed**" sigue sin resolver el matiz que tú mismo señalaste — detectados vía RPC ≠ procesados por el módulo. El paréntesis "(VoteCast RPC data...)" ayuda pero no lo deja inequívoco; yo cambiaría el verbo a "detected" o "found via RPC" directamente.

**Todo lo demás** (λ\_neg binario, Merkle con separación de dominio, 41/41, test cruzado Foundry, el resumen de qué falta para Fase 3\) está descrito con precisión y coincide con lo que verificamos. Con esos tres puntos corregidos, el post es honesto y defendible — tal como está ahora, el cierre "no unverified claims" no se sostiene con los dos números que sí lo son.

El modelo matemático de **Andromeda Core**, conocido como **AVIP v2.0 (Andromeda Verifiable Immutable Proof)**, es el motor determinista diseñado para transformar el historial de actividad de una entidad en múltiples blockchains en métricas de reputación confiables, portables y resistentes a la manipulación1more\_horiz.  
Este modelo se desglosa en los siguientes componentes matemáticos y lógicos:  
---

1\. La Fórmula Central del TrustScore ($T$)  
Para cada entidad, el **TrustScore global (**$T$**)** se calcula combinando sus puntuaciones dimensionales con un factor de comportamiento que penaliza anomalías y actividades automatizadas4more\_horiz:  
$$T \= \\left( \\sum\_{d \\in D} w\_d \\cdot S\_d \\right) \\cdot C\_{\\text{behaviour}}^2$$4more\_horiz  
Donde:

* $D$ es el conjunto de las **cinco dimensiones de reputación**4more\_horiz: $D \= \\{\\text{tech, gov, com, rel, innov}\\}$4more\_horiz.  
* $w\_d$ es el peso asignado a la dimensión $d$, con la condición de que la suma de todos los pesos sea igual a uno ($\\sum\_{d \\in D} w\_d \= 1$)6. Estos pesos son contextuales y parametrizables por la dApp o DAO consumidora78.  
* $S\_d$ es la puntuación acumulada por el builder en la dimensión específica $d$6.  
* $C\_{\\text{behaviour}}$ es el **Factor de Confianza Conductual** (un multiplicador en el rango 9)10. Nótese que este factor se eleva al cuadrado en la fórmula, lo que amplifica drásticamente cualquier penalización por comportamiento anómalo4more\_horiz.

---

2\. Puntuaciones Dimensionales ($S\_d$) y Decaimiento Exponencial  
La puntuación de cada dimensión $S\_d$ no es un acumulado estático, sino una suma agregada de eventos históricos sometidos a un **decaimiento temporal exponencial**4more\_horiz. Esto garantiza que la reputación sea perecedera, obligando a la consistencia conductual a largo plazo y evitando el atrincheramiento reputacional de los primeros participantes1013:  
$$S\_d \= \\sum\_{i \\in \\text{events}} w\_i \\cdot e^{-\\lambda\_d \\cdot \\Delta t\_i}$$4more\_horiz

* $w\_i$: Es el peso base del evento $i$, determinado por su impacto y complejidad1214. Por ejemplo, solucionar una vulnerabilidad crítica de código tiene mayor peso que actualizar documentación12.  
* $\\Delta t\_i$: Es el tiempo transcurrido (medido en días) desde que ocurrió el evento $i$1214.  
* $\\lambda\_d$: Es la tasa de decaimiento específica de la dimensión1214.

El Principio de Decaimiento Asimétrico (Redención)  
El motor AVIP aplica políticas asimétricas para gestionar los errores del pasado sin condenar permanentemente al desarrollador, permitiendo lo que se denomina una **segunda oportunidad justa**1516: $$\\lambda\_{\\text{positive}} \< \\lambda\_{\\text{negative}}$$16  
En la parametrización de Andromeda Core, las tasas se definen como16:

* $\\lambda\_{\\text{positive}} \= 0.001 \\text{ días}^{-1}$: Los eventos positivos decaen lentamente (manteniendo aproximadamente el **70%** de su valor original después de un año)16.  
* $\\lambda\_{\\text{negative}} \= 0.003 \\text{ días}^{-1}$: Los eventos negativos decaen tres veces más rápido (reduciéndose a aproximadamente el **33%** de su impacto negativo tras un año)16. Esto incentiva a los builders que cometieron fallas en el pasado a mantenerse activos y recuperar su puntuación mediante comportamiento ejemplar continuo16.

---

3\. El Factor de Confianza Conductual ($C\_{\\text{behaviour}}$)  
El multiplicador $C\_{\\text{behaviour}} \\in$9 actúa como un escudo inmunológico contra granjas de bots, ataques Sybil y anillos de colusión1017. Se modela a través de una **función sigmoide** aplicada a una combinación lineal de señales de anomalía ($s\_m$)4more\_horiz:  
$$C\_{\\text{behaviour}} \= \\sigma\\left( \\sum\_m w\_m \\cdot s\_m \\right)$$4more\_horiz  
Las señales de anomalía ($s\_m$) provienen de análisis multimodales detallados en el grafo de conocimiento4more\_horiz:

1. **Entropía Temporal (**$s\_1$**)**: Los humanos actúan con aleatoriedad natural1819. El motor calcula la entropía de Shannon sobre la serie de intervalos de tiempo entre acciones ($H(I) \= \-\\sum p\_k \\log p\_k$)19. Si la entropía es baja (por ejemplo, menor a $2.5$ bits, típico de scripts automáticos que ejecutan transacciones a intervalos exactos), el sistema aplica una fuerte penalización1819. Los humanos promedian entropías superiores a $3.8$ bits19.  
2. **Topología de Red (**$s\_2$**)**: Analiza las estructuras de conexión de la identidad en el grafo de relaciones18more\_horiz. Las identidades de ataque (Sybils o granjas de reputación) suelen formar agrupaciones densamente interconectadas entre sí (cliques) con escasos enlaces hacia nodos externos legítimos18more\_horiz.  
3. **Relación Impacto-Volumen (**$s\_3$**)**: Evalúa la utilidad real de las contribuciones18more\_horiz. Un bot que genera cientos de contribuciones triviales (como commits vacíos o spam de votos) sin adopción downstream o interacción orgánica es severamente penalizado por tener un ratio de impacto/volumen cercano a cero18more\_horiz.

Determinismo de Ejecución  
Para evitar disputas en entornos de ejecución descentralizados (como *Graph Horizon*), el cómputo de $C\_{\\text{behaviour}}$ se ejecuta exclusivamente con **aritmética de punto fijo en Rust/TypeScript** sobre datos canónicos de bloque (número de slot y marca de tiempo)1324. Esto garantiza que el cálculo sea idéntico bit a bit en cualquier arquitectura de hardware, eliminando el no-determinismo de coma flotante1324.  
---

4\. Mitigación del Arranque en Frío: Endoso de Pares (Peer Endorsements)  
Un nuevo desarrollador inicia con un TrustScore de cero ($T \\approx 0$)24. Para solucionar esto sin abrir un vector de vulnerabilidad Sybil, AVIP implementa un sistema de **endosos (Peer Endorsements)** con estrictas restricciones matemáticas24:

1. **Restricción de Umbral**: Solo los desarrolladores con reputación consolidada (TrustScore $\\ge 70$, tiers Oro/Platino) o backers con una delegación alta de stRIF pueden emitir endosos válidos2425.  
2. **Decaimiento Logarítmico del Volumen**: Para evitar que una cuenta de alta reputación "siembre" múltiples identidades falsas, el peso de un endoso decae de forma logarítmica según la cantidad de endosos activos ($n$) que el emisor ha realizado25: $$w\_{\\text{endoso}} \= \\frac{w\_0}{1 \+ \\ln(1 \+ n)}$$25  
3. **Consistencia del Grafo**: Si dos cuentas se endosan mutuamente sin un historial previo de colaboración real en el grafo (commits conjuntos, co-votaciones, etc.), el peso de dicho endoso se devalúa automáticamente hasta niveles insignificantes25.

---

5\. Resolución de Identidad Multicadena ($\\phi$)  
Debido a que un desarrollador puede operar bajo múltiples billeteras en diferentes entornos (Ethereum, Solana, Arbitrum, etc.)26, Andromeda no asume correspondencias directas estáticas, sino que modela la unificación de identidades como una inferencia probabilística basada en correlaciones temporales, firmas explícitas y análisis conductual de código27.  
El sistema calcula un **factor de confianza de unificación (**$\\phi \\in$9**)**28\. Si $\\phi$ excede el umbral por defecto de $0.95$, las actividades se agregan en un único perfil unificado para el cálculo acumulado de AVIP29.  
---

6\. Verificabilidad sin Confianza y Árbol de Merkle  
Para evitar que los Indexadores o servidores de Andromeda actúen como intermediarios de confianza, cada lote de TrustScores calculado localmente por un operador se compila en una estructura de **Árbol de Merkle (o Merkle Mountain Ranges)**30more\_horiz.  
La raíz Merkle de cada lote se ancla periódicamente en contratos inteligentes en blockchains de capa de liquidación de alta seguridad3133:

* **Arbitrum Sepolia**: Contrato `AVIPRegistry` (`0xf1db80d21d8596fE1571cAe2Da0b1Be089c8cA0C`)3134.  
* **Solana Devnet**: Programa `AndromedaRegistry` (`ID: FBYJTCxPU6PsGLwasEV8YemKsKaMgSkEfPKrudpLbhYx`)3134.

Cualquier consumidor o protocolo DeFi puede consultar un TrustScore de manera aislada y recibir una **Merkle Proof (Prueba de Inclusión)**32\. Esto permite realizar la verificación local e independiente mediante herramientas estáticas en su navegador o smart contract, confirmando de manera matemática que el score coincide exactamente con la raíz anclada on-chain3235.  
