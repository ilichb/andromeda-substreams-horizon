// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

/// @title DataService — base hipotética de Horizon (GIP-0066)
/// @notice SUPOSICIÓN DE DISEÑO, no especificación final. Stub mínimo para que
///         AVIPDataService compile en el prototipo; se reemplazará por los
///         contratos base reales cuando la Fundación publique GIP-0066.
abstract contract DataService {
    modifier onlyDataService() {
        _;
    }
}

/// @title DataServicePausable — base hipotética de Horizon (GIP-0066)
abstract contract DataServicePausable {}

/// @title DataServiceFees — base hipotética de Horizon (GIP-0066)
abstract contract DataServiceFees {}
