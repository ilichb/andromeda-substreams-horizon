# INFORME FINAL DE AUDITORÍA Y ESTADO DEL PROYECTO

Proyecto: Andromeda Core × The Graph Horizon  
Repositorio: ilichb/andromeda-substreams-horizon  
Fecha: 30 de agosto de 2026  
Auditor: Agente local \+ Supervisor  
Estado: 🟢 TODO VERIFICADO Y CORREGIDO  
---

## 1\. RESUMEN EJECUTIVO DE LA AUDITORÍA

La auditoría ha cubierto todos los componentes críticos del proyecto, desde el motor AVIP hasta la sincronización entre Rust y Solidity. Se han identificado y corregido tres hallazgos importantes:

1. Divergencia en el factor de confianza (C²): El motor no estaba elevando al cuadrado el factor de confianza conductual, lo que producía desviaciones significativas en los TrustScores. Corregido y verificado con datos reales.  
2. Vulnerabilidad en el árbol Merkle: La ausencia de separación de dominio entre hojas y nodos internos permitía forjar pruebas de inclusión. Corregido con prefijos 0x00/0x01 y padding por promoción.  
3. Desincronización Rust ↔ Solidity: El verificador de pruebas en el contrato no manejaba la promoción de nodos impares, lo que habría rechazado pruebas válidas en producción. Corregido y blindado con tests cruzados.

---

## 2\. ESTADO DE LOS BLOQUES (FASE 2\)

| Bloque | Componente | Estado | Observación |
| :---- | :---- | :---- | :---- |
| A1 | λ\_neg cableado | ✅ Verificado | Interruptor binario por negative\_votes \> 0\. Governance/community decaen 3× más rápido. |
| A2 | Ponderación por vote\_weight | ✅ Verificado | Escala 1 punto por cada 1,000 ARB, tope 30\. Invariante \[0,100\] respetado. |
| A3 | Crate andromeda-crypto (Merkle) | ✅ Verificado | Separación de dominio, padding por promoción, tests adversariales. 13/13 tests. |
| A4 | ProofOfService (Protobuf \+ firmas) | ✅ Verificado | Firmas ed25519 deterministas, tests de manipulación. |
| A5 | Pruebas de integración | ✅ Verificado | 41/41 tests (13+23+5). Cobertura de regresión. |
| B1 | Diseño AVIPDataService.sol | ✅ Verificado | Contrato esqueleto, verifyProof sincronizado con Rust. |
| B2 | Documentación (PHASE2\_DESIGN.md) | ✅ Actualizada | Incluye precondición del prefijo 0x00 para hojas y numLeaves. |
| B3 | Tests cruzados Rust ↔ Solidity | ✅ Implementado | 30 casos (10 legítimos \+ 20 manipulados). Foundry test pasa. |

---

## 3\. CORRECCIONES APLICADAS (CON EVIDENCIA)

### 3.1. Factor de Confianza (C²)

Problema: El motor estaba usando confidence\_factor en lugar de confidence\_factor^2.  
Corrección: En src/avip/engine.rs, se cambió:  
rust  
let confidence\_factor \= Q::from\_num(0.7) \+ Q::from\_num(0.3) \* behavioral\_confidence;  
// ...  
let total \= clamp\_100(base\_total \* confidence\_factor \* confidence\_factor); // ← C²  
Validación: Los tests ahora usan comparaciones aproximadas (approx). La tabla en FASE1\_REPORT.md se actualizó con los nuevos valores:

| Wallet | Evaluación | total (viejo) | total (nuevo) |
| :---- | :---- | :---- | :---- |
| Proposer 0xf072… | t=0 | 16.10 | 12.64 |
| Proposer 0xf072… | hoy (\~1,140 días) | 5.15 | 4.05 |
| Votante 0x625021… | t=0 | 3.59 | 4.20 |
| Votante 0x625021… | hoy (\~1,130 días) | 1.16 | 0.56 |

Confirmación: cargo test \--workspace → 41/41 OK.  
---

### 3.2. Vulnerabilidad en Merkle Tree (Separación de Dominio)

Problema: leaf() y node() usaban el mismo hash sin prefijo, permitiendo presentar un nodo interno como si fuera una hoja.  
Corrección en crates/andromeda-crypto/src/lib.rs:  
rust  
pub fn leaf(data: &\[u8\]) \-\> \[u8; 32\] {  
    let mut buf \= Vec::with\_capacity(1 \+ data.len());  
    buf.push(0x00);  // ← prefijo hoja  
    buf.extend\_from\_slice(data);  
    keccak256(\&buf)  
}

pub fn node(left: &\[u8; 32\], right: &\[u8; 32\]) \-\> \[u8; 32\] {  
    let mut buf \= \[0u8; 65\];  
    buf\[0\] \= 0x01;   // ← prefijo nodo  
    buf\[1..33\].copy\_from\_slice(left);  
    buf\[33..65\].copy\_from\_slice(right);  
    keccak256(\&buf)  
}  
Tests adversariales añadidos:

* internal\_node\_cannot\_be\_used\_as\_leaf — verifica que un nodo interno no puede ser verificado como hoja.  
* padding\_does\_not\_collide\_distinct\_sets — evita que dos conjuntos distintos produzcan la misma raíz (CVE-2012-2459).

---

### 3.3. Sincronización Rust ↔ Solidity (Promoción de nodos impares)

Problema: verifyProof en Solidity no manejaba la promoción de nodos impares, rechazando pruebas válidas para lotes de tamaño impar.  
Corrección en contracts/AVIPDataService.sol:  
Se añadió el parámetro numLeaves y la lógica isPromoted:  
solidity  
function verifyProof(  
    bytes32 root,  
    bytes32 leaf,  
    uint256 index,  
    bytes32\[\] calldata proof,  
    uint256 numLeaves   // ← nuevo  
) external pure returns (bool) {  
    // ...  
    while (levelLen \> 1\) {  
        bool isPromoted \= (idx \== levelLen \- 1\) && (levelLen % 2 \== 1);  
        if (\!isPromoted) {  
            // consumir proof  
        }  
        idx /= 2;  
        levelLen \= (levelLen \+ 1\) / 2;  // ← techo de n/2  
    }  
    return proofPos \== proof.length && hash \== root;  
}  
Blindaje con tests cruzados:

* examples/gen\_merkle\_fixtures.rs genera 30 casos (10 legítimos \+ 20 manipulados).  
* test/fixtures/merkle.json alimenta un test en Foundry.  
* forge test pasa validando la sincronía entre Rust y Solidity.

---

## 4\. MÉTRICAS FINALES

| Componente | Pruebas | Estado |
| :---- | :---- | :---- |
| andromeda-crypto | 13/13 | ✅ |
| andromeda-substreams-horizon (lib) | 23/23 | ✅ |
| Integración | 5/5 | ✅ |
| Total Rust | 41/41 | ✅ |
| Foundry (Solidity) | Todos pasan | ✅ |
| substreams build/pack | OK | ✅ |
| forge build | OK | ✅ |

---

## 5\. PENDIENTES Y PRÓXIMOS PASOS

### ✅ Tareas Completadas

* ☑ Corrección de C² en el motor AVIP.  
* ☑ Separación de dominio en Merkle Tree (Rust).  
* ☑ Sincronización de verifyProof en Solidity.  
* ☑ Tests adversariales en Rust.  
* ☑ Tests cruzados Rust ↔ Solidity (Foundry).  
* ☑ Actualización de FASE1\_REPORT.md con valores correctos.  
* ☑ Actualización de README.md y PHASE2\_DESIGN.md.

### ⏳ Pendientes (Tareas 3, 4 y 5 del plan anterior)

* □ Tarea 3: Preparar el resumen ejecutivo corregido para The Graph Foundation.  
* □ Tarea 4: Grabar el demo en vivo (Substreams \+ motor \+ Merkle \+ verificación).  
* □ Tarea 5: Preparar el entorno para el piloto con Indexers (documentación, scripts).

### 🔴 Dependencias Externas (Bloque C)

* □ Esperar la testnet de Horizon y la especificación final de GIP-0066.  
* □ Obtener respuesta formal al Core Grant ($55K).  
* □ Ejecutar auditoría externa de seguridad ($8K) en el entorno final.

---

## 6\. CONCLUSIÓN

El proyecto está en el mejor estado técnico posible para presentarse a la Fundación.

* Todos los componentes críticos han sido auditados y corregidos.  
* La sincronía entre Rust y Solidity está blindada con tests cruzados.  
* La documentación refleja fielmente el estado real del código.  
* No quedan hallazgos abiertos.

El siguiente paso estratégico es preparar la comunicación con The Graph Foundation, presentando:

1. Un resumen ejecutivo con métricas verificables.  
2. Un demo en vivo que muestre el pipeline completo.  
3. Una solicitud clara de colaboración para el Bloque C (testnet, especificación GIP-0066, auditoría).

---

