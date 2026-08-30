// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

/// @title MerkleCrossCheckTest — test cruzado Rust ↔ Solidity (Tarea 1)
/// @notice Lee `test/fixtures/merkle.json` (generado por
///         `cargo run --example gen_merkle_fixtures`, que usa `andromeda_crypto` en
///         Rust) y verifica que `MerkleVerifier.verifyProof` acepta las pruebas
///         legítimas y rechaza las manipuladas. Blindaje de la sincronía entre
///         `andromeda_crypto::verify` (Rust) y `verifyProof` (Solidity).
///
/// Uso: `forge test`
import {Test} from "forge-std/Test.sol";
import {MerkleVerifier} from "../../contracts/MerkleVerifier.sol";

contract MerkleCrossCheckTest is Test {
    MerkleVerifier internal verifier;

    function setUp() public {
        verifier = new MerkleVerifier();
    }

    function test_fixtures_cross_language() public {
        string memory json = vm.readFile("test/fixtures/merkle.json");
        // Longitud del array top-level (el path $.length no es soportado por parseJsonUint)
        bytes[] memory items = abi.decode(vm.parseJson(json), (bytes[]));
        uint256 count = items.length;
        assertGt(count, 0, "el fixture debe tener casos");

        for (uint256 i = 0; i < count; i++) {
            string memory p = string.concat("$[", vm.toString(i), "]");
            bytes32 root = vm.parseJsonBytes32(json, string.concat(p, ".root"));
            bytes32 leaf = vm.parseJsonBytes32(json, string.concat(p, ".leaf"));
            uint256 index = vm.parseJsonUint(json, string.concat(p, ".index"));
            uint256 numLeaves = vm.parseJsonUint(json, string.concat(p, ".numLeaves"));
            bool expect = vm.parseJsonBool(json, string.concat(p, ".expect"));
            bytes32[] memory proof = vm.parseJsonBytes32Array(json, string.concat(p, ".proof"));

            bool ok = verifier.verifyProof(root, leaf, index, proof, numLeaves);
            assertEq(
                ok,
                expect,
                string.concat("caso ", vm.toString(i), " (numLeaves=", vm.toString(numLeaves), ", index=", vm.toString(index), ") desincronizado Rust/Solidity")
            );
        }
    }
}
