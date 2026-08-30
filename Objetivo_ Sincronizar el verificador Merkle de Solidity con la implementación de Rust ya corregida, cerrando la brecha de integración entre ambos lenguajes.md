Objetivo: Sincronizar el verificador Merkle de Solidity con la implementación de Rust ya corregida, cerrando la brecha de integración entre ambos lenguajes.  
Contexto:  
El auditor ha confirmado que la crate andromeda-crypto en Rust está 100% correcta (separación de dominio, padding por promoción y tests adversariales). Sin embargo, el contrato AVIPDataService.sol aún usa la lógica antigua (asumiendo árboles perfectamente binarios con relleno por duplicación). Esto provoca que, para lotes de tamaño impar (la mayoría en producción), las pruebas generadas por el Indexer (Rust) sean rechazadas por el contrato, ya que el orden de los nodos en el hash final no coincide.  
Pasos a ejecutar en local:

1. Abrir el archivo del contrato:  
2. bash  
3. nano contracts/AVIPDataService.sol  
4. Reemplazar la función verifyProof existente (línea 74 en adelante) por la siguiente implementación corregida. Copia y pega este código exactamente:  
5. solidity

/// @notice Verifica una prueba de inclusión Merkle contra una raíz anclada.  
/// @dev Este verificador está sincronizado con \`andromeda\_crypto::verify\` (Rust).  
///      Aplica separación de dominio: nodos internos usan prefijo 0x01.  
///      IMPORTANTE: El parámetro \`leaf\` DEBE ser el hash de la hoja calculado  
///      como \`keccak256(0x00 || datos\_crudos)\`, igual que \`andromeda\_crypto::leaf()\`.  
///      Esta función NO aplica el prefijo 0x00 automáticamente.  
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
    bytes32\[\] calldata proof,  
    uint256 numLeaves  
) external pure returns (bool) {  
    if (numLeaves \== 0 || index \>= numLeaves) return false;

    bytes32 hash \= leaf;  
    uint256 idx \= index;  
    uint256 levelLen \= numLeaves;  
    uint256 proofPos \= 0;

    while (levelLen \> 1\) {  
        // Detectar si la posición actual es el nodo impar que se promueve  
        bool isPromoted \= (idx \== levelLen \- 1\) && (levelLen % 2 \== 1);  
          
        if (\!isPromoted) {  
            // Si no se promueve, debe haber un hermano en la prueba  
            if (proofPos \>= proof.length) return false;  
            bytes32 sibling \= proof\[proofPos\];  
              
            // Recombinar usando prefijo 0x01 para nodos internos (igual que Rust)  
            if (idx % 2 \== 0\) {  
                hash \= keccak256(abi.encodePacked(bytes1(0x01), hash, sibling));  
            } else {  
                hash \= keccak256(abi.encodePacked(bytes1(0x01), sibling, hash));  
            }  
            proofPos++;  
        }  
        // Si es promovido, avanzamos sin combinar ni consumir proof.

        // Calcular el índice en el siguiente nivel  
        idx /= 2;  
        // Calcular la longitud del siguiente nivel (techo de n/2)  
        levelLen \= (levelLen \+ 1\) / 2;  
    }

    // Verificar que se consumieron TODOS los elementos de la prueba  
    // y que el hash final coincide con la raíz.  
    return proofPos \== proof.length && hash \== root;

6. }  
7. Verificar la compilación del contrato:  
   Asegúrate de que el contrato compila con el nuevo parámetro numLeaves:  
8. bash

\# Si tienes Foundry/Forge  
forge build contracts/AVIPDataService.sol

9. \# O simplemente revisa que no haya errores de sintaxis.  
10. Actualizar la documentación del diseño:  
    Edita docs/PHASE2\_DESIGN.md y añade/actualiza la sección de verificación on-chain para reflejar que:  
    * El contrato ahora recibe numLeaves para manejar la promoción de nodos impares.  
    * El leaf debe ser hasheado con 0x00 por el Indexer antes de ser pasado a verifyProof.  
11. Hacer commit y push:  
12. bash

git add contracts/AVIPDataService.sol docs/PHASE2\_DESIGN.md  
git commit \-m "fix: sincronizar verifyProof de Solidity con el nuevo esquema Merkle (separación de dominio \+ promoción de nodos impares). Añadido parámetro numLeaves y lógica isPromoted."

13. git push origin main  
14. Reporte de cierre:  
    Una vez aplicado el parche, responde a este prompt confirmando que:  
    * El contrato compila sin errores.  
    * Se verificó manualmente que la lógica isPromoted está presente.  
    * Se añadió el comentario NatSpec especificando la precondición del prefijo 0x00 para el parámetro leaf.  
    * Se actualizó la documentación de diseño.

---

Nota final para el agente:  
El auditor ya validó la lógica de Rust. Este parche en Solidity replica exactamente esa lógica (isPromoted, numLeaves, proofPos \== proof.length) para que los Indexers puedan enviar pruebas generadas en Rust y el contrato las acepte en cadena. Esto cierra la brecha de integración entre ambos lenguajes. No olvides documentar que el prefijo 0x00 para la hoja es responsabilidad del cliente/Indexer, ya que Solidity no puede aplicar este prefijo mágicamente a un bytes32 que ya está fijo en memoria.

