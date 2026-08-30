# INFORME DE ACCIÓN INMEDIATA — VULNERABILIDAD CRÍTICA EN MERKLE TREE

Proyecto: Andromeda Core × Graph Horizon  
Componente: crates/andromeda-crypto (Merkle Tree)  
Fecha: 30 de agosto de 2026  
Prioridad: 🔴 CRÍTICA — Bloquea cualquier comunicación pública y auditoría externa.  
---

## 1\. RESUMEN EJECUTIVO

Se ha identificado una vulnerabilidad de separación de dominio en la implementación del árbol Merkle (leaf() y node() usan el mismo hash sin prefijo). Esto permite que un nodo interno sea presentado como una hoja legítima, rompiendo la garantía de que la raíz compromete de forma única al conjunto exacto de ítems. El padding por duplicación de última hoja hereda además el problema de CVE-2012-2459 (Bitcoin).  
Impacto: Un Indexer malicioso puede forjar pruebas de inclusión para valores que nunca fueron hojas reales del lote, socavando el eslogan central "no es una opinión, es una prueba matemática".  
Acción requerida: Aplicar separación de dominio (prefijos 0x00 para hoja, 0x01 para nodo) y cambiar padding a "promover nodo impar". Tiempo estimado: 2-4 horas. Esto debe hacerse antes de cualquier presentación a la Fundación o auditoría externa.  
---

## 2\. HALLAZGO DETALLADO

### 2.1. Código Vulnerable (actual)

rust  
// crates/andromeda-crypto/src/lib.rs (líneas 13-26)

pub fn leaf(data: &\[u8\]) \-\> \[u8; 32\] {  
    keccak256(data)   // ❌ SIN PREFIJO  
}

pub fn node(left: &\[u8; 32\], right: &\[u8; 32\]) \-\> \[u8; 32\] {  
    let mut buf \= \[0u8; 64\];  
    buf\[..32\].copy\_from\_slice(left);  
    buf\[32..\].copy\_from\_slice(right);  
    keccak256(\&buf)   // ❌ SIN PREFIJO  
}

### 2.2. Demostración del Ataque

Dado un árbol de 4 hojas reales \[L0, L1, L2, L3\]:  
text  
N01 \= node(L0, L1)   // nodo interno real  
N23 \= node(L2, L3)   // nodo interno real  
root \= node(N01, N23)  
Un atacante que conozca N01 y N23 (públicos) puede llamar:  
rust  
verify(\&root, \&N01, 0, &\[N23\])   // devuelve true  
Esto demuestra que N01 (un hash interno) es aceptado como si fuera una hoja legítima.  
Un Indexer podría presentar un TrustScore falso atado a una wallet inexistente y demostrar su inclusión.

### 2.3. Padding Vulnerable (CVE-2012-2459)

El código actual rellena duplicando la última hoja:  
rust  
let last \= level\[level.len() \- 1\];  
while level.len() \< padded {  
    level.push(last);  
}  
Esto permite que dos conjuntos de datos distintos produzcan la misma raíz (ej: \[A, B, C\] y \[A, B, C, C\]). Rompe la unicidad del compromiso.  
---

## 3\. PLAN DE CORRECCIÓN (PASOS CONCRETOS)

### 3.1. Modificar leaf() y node() con Separación de Dominio

Reemplazar el contenido actual de leaf() y node() por:  
rust  
/// Hoja Merkle: prefijo 0x00 \+ data → keccak256.  
pub fn leaf(data: &\[u8\]) \-\> \[u8; 32\] {  
    let mut buf \= alloc::vec::Vec::with\_capacity(1 \+ data.len());  
    buf.push(0x00);  
    buf.extend\_from\_slice(data);  
    keccak256(\&buf)  
}

/// Nodo interno: prefijo 0x01 \+ left \+ right → keccak256.  
pub fn node(left: &\[u8; 32\], right: &\[u8; 32\]) \-\> \[u8; 32\] {  
    let mut buf \= \[0u8; 65\];  
    buf\[0\] \= 0x01;  
    buf\[1..33\].copy\_from\_slice(left);  
    buf\[33..65\].copy\_from\_slice(right);  
    keccak256(\&buf)  
}  
Impacto: Cambia la raíz de todos los árboles existentes. Esto es esperado y necesario. No hay compatibilidad hacia atrás porque no hay datos anclados en producción todavía.

### 3.2. Cambiar Padding a "Promover Nodo Impar"

Reemplazar la función merkle\_root() por:  
rust  
pub fn merkle\_root(leaves: &\[\[u8; 32\]\]) \-\> \[u8; 32\] {  
    let mut level: Vec\<\[u8; 32\]\> \= leaves.to\_vec();  
    if level.is\_empty() {  
        return \[0u8; 32\];  
    }  
    while level.len() \> 1 {  
        let mut next \= Vec::with\_capacity((level.len() \+ 1\) / 2);  
        let mut i \= 0;  
        while i \< level.len() {  
            if i \+ 1 \< level.len() {  
                next.push(node(\&level\[i\], \&level\[i \+ 1\]));  
            } else {  
                next.push(level\[i\]);  // promover, no duplicar  
            }  
            i \+= 2;  
        }  
        level \= next;  
    }  
    level\[0\]  
}  
Actualizar generate\_proof() para que refleje el nuevo padding:  
rust  
pub fn generate\_proof(leaves: &\[\[u8; 32\]\], index: usize) \-\> Option\<Vec\<\[u8; 32\]\>\> {  
    if leaves.is\_empty() || index \>= leaves.len() {  
        return None;  
    }  
    let mut level: Vec\<\[u8; 32\]\> \= leaves.to\_vec();  
    let mut idx \= index;  
    let mut proof \= Vec::new();

    while level.len() \> 1 {  
        let mut next \= Vec::with\_capacity((level.len() \+ 1\) / 2);  
        let mut next\_idx \= 0;  
        let mut i \= 0;  
        while i \< level.len() {  
            if i \+ 1 \< level.len() {  
                let left \= level\[i\];  
                let right \= level\[i \+ 1\];  
                if i \== idx {  
                    proof.push(right);  
                    next\_idx \= next.len();  
                } else if i \+ 1 \== idx {  
                    proof.push(left);  
                    next\_idx \= next.len();  
                }  
                next.push(node(\&left, \&right));  
            } else {  
                // nodo impar promovido  
                if i \== idx {  
                    // si el índice es el último impar, no hay hermano  
                    // (la prueba no incluye nada en este nivel)  
                }  
                next.push(level\[i\]);  
                if i \== idx {  
                    next\_idx \= next.len() \- 1;  
                }  
            }  
            i \+= 2;  
        }  
        level \= next;  
        idx \= next\_idx;  
    }  
    Some(proof)  
}  
Nota: La lógica de generate\_proof() con padding por promoción requiere manejar el caso donde el índice apunta al último nodo impar (no hay hermano). El código anterior esboza la idea; se recomienda probar exhaustivamente.  
Alternativa más simple: Mantener el padding por duplicación pero añadir un contador de longitud en la raíz (como hace OpenZeppelin con MerkleProof). Sin embargo, la separación de dominio es obligatoria; el padding puede cambiarse por promoción para mayor claridad.  
Recomendación: Implementar ambos cambios (separación de dominio \+ promoción) para cumplir con los estándares modernos.

### 3.3. Añadir Test Adversarial

Agregar al final de mod tests en crates/andromeda-crypto/src/lib.rs:  
rust  
\#\[test\]  
fn internal\_node\_cannot\_be\_used\_as\_leaf() {  
    let leaves \= \[h(1), h(2), h(3), h(4)\];  
    let root \= merkle\_root(\&leaves);  
    // Calcular nodo interno N01 \= node(h(1), h(2))  
    let n01 \= node(\&h(1), \&h(2));  
    let n23 \= node(\&h(3), \&h(4));  
    // Esto debe devolver false después del fix  
    assert\!(\!verify(\&root, \&n01, 0, &\[n23\]));  
}  
Ejecutar: Antes del fix, este test falla. Después del fix, pasa. Esto garantiza que la vulnerabilidad no se reintroduzca.

### 3.4. Actualizar AVIPDataService.sol

El contrato debe reflejar el mismo algoritmo (prefijos). Cambiar verifyProof():  
solidity  
function verifyProof(  
    bytes32 root,  
    bytes32 leaf,  
    uint256 index,  
    bytes32\[\] calldata proof  
) external pure returns (bool) {  
    bytes32 hash \= leaf;  
    for (uint256 i \= 0; i \< proof.length; i++) {  
        if (index % 2 \== 0\) {  
            hash \= keccak256(abi.encodePacked(bytes1(0x01), hash, proof\[i\]));  
        } else {  
            hash \= keccak256(abi.encodePacked(bytes1(0x01), proof\[i\], hash));  
        }  
        index /= 2;  
    }  
    // Nota: el prefijo 0x00 para hojas debe aplicarse OFFLINE al generar la hoja.  
    // El contrato solo verifica nodos internos con prefijo 0x01.  
    return hash \== root;  
}  
El contrato no necesita el prefijo 0x00 porque la hoja ya se pasa como bytes32 (se asume que es el hash de la hoja con prefijo ya aplicado off-chain).  
---

## 4\. ACTUALIZACIÓN DE AFIRMACIONES EN EL RESUMEN EJECUTIVO

| Afirmación Actual | Corrección Requerida |
| :---- | :---- |
| "Slashing nativo a través del DisputeManager de Horizon" | Cambiar a: "Diseño de mecanismo de disputa propio, pendiente de implementación (basado en primitivas de staking de Horizon)." |
| "Integración TAPv2 para distribución 85/15 ✅" | Cambiar a: "Diseño de integración con GraphTally, pendiente de implementación en el contrato." |
| "Crate criptográfica auditable" | Cambiar a: "Crate criptográfica implementada; pendiente de corrección de separación de dominio (en progreso)." |

Estas correcciones deben reflejarse en el documento antes de cualquier envío a la Fundación.  
---

## 5\. CRONOGRAMA DE ACCIÓN

| Paso | Tarea | Responsable | Tiempo |
| :---- | :---- | :---- | :---- |
| 1 | Aplicar separación de dominio en leaf() y node() | Agente local | 15 min |
| 2 | Cambiar padding a promoción en merkle\_root() y generate\_proof() | Agente local | 30 min |
| 3 | Añadir test adversarial (internal\_node\_cannot\_be\_used\_as\_leaf) | Agente local | 10 min |
| 4 | Ejecutar cargo test \-p andromeda-crypto y verificar 12/12 tests | Agente local | 5 min |
| 5 | Actualizar AVIPDataService.sol con prefijo 0x01 en verifyProof() | Agente local | 15 min |
| 6 | Actualizar docs/PHASE2\_DESIGN.md y resumen ejecutivo | Líder | 30 min |
| 7 | Hacer commit y push con mensaje claro: fix: separación de dominio en Merkle (previene forja de nodos internos) | Agente local | 5 min |
| Total |  |  | \~2 horas |

---

## 6\. VERIFICACIÓN POST-FIX

Después de aplicar los cambios, ejecutar:  
bash  
cargo test \-p andromeda-crypto \-- \--nocapture  
Deben pasar 12 tests (los 11 existentes \+ el nuevo adversarial). Luego:  
bash  
cargo test \--workspace  
Deben pasar 39/39 tests.  
---

## 7\. CONCLUSIÓN Y SIGUIENTES PASOS

* El fix es pequeño, bien delimitado y no afecta al resto del sistema.  
* No hay datos anclados en producción que dependan de la antigua raíz, por lo que el cambio es seguro.  
* Este hallazgo debe ser tratado como prioritario antes de cualquier comunicación externa o auditoría.

El agente local debe ejecutar los pasos 1 a 7 hoy mismo. Una vez aplicado, se puede considerar el Bloque A como realmente completo y seguro.

