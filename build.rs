//! Build script del crate andromeda-substreams-horizon.
//!
//! 1. Genera los bindings del contrato Governor (eventos `ProposalCreated`,
//!    `VoteCast`) desde `abi/governor_abi.json` hacia `src/abi/governor.rs`
//!    usando el Abigen de substreams-ethereum.
//! 2. Compila `proto/canonical_event.proto` con prost-build (salida en OUT_DIR).

fn main() {
    // 1) Bindings del Governor (OpenZeppelin IGovernor v4.7.3, la versión que usa
    //    el Governor real de Arbitrum DAO).
    let governor_abi = "abi/governor_abi.json";
    std::fs::create_dir_all("src/abi").expect("crear directorio src/abi");
    let generated = substreams_ethereum_abigen::build::Abigen::new("Governor", governor_abi)
        .expect("cargar ABI del Governor")
        .generate()
        .expect("generar bindings del Governor");
    generated
        .write_to_file("src/abi/governor.rs")
        .expect("escribir src/abi/governor.rs");
    println!("cargo:rerun-if-changed={}", governor_abi);

    // 2) Esquema CanonicalEvent
    prost_build::compile_protos(&["proto/canonical_event.proto"], &["proto/"])
        .expect("compilar proto/canonical_event.proto");
    println!("cargo:rerun-if-changed=proto/canonical_event.proto");
}
