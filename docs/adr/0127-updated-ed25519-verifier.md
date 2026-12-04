# ADR 0127: Update Ed25519 verifier dependency

Status: Accepted.
Date: 2026-12-04.

## Decision

Pin `ed25519-dalek` 3.0.0 without default features for Groot's signed update verifier. Its locked `curve25519-dalek` 5.1.0 resolves [RUSTSEC-2026-0620](https://rustsec.org/advisories/RUSTSEC-2026-0620.html). Keep strict raw Ed25519 verification, the pinned public key, signed manifest format, and the Rust audit gate. No audit exception or alternate verifier is introduced.

The 2.2.0 dependency selection in ADR 0086 is superseded. The update path still uses only public-key verification in production. The locked graph replaces the v2 Ed25519/signature and v4 curve packages with their v3/v5 lines; the new crates remain registry-locked and license-checked. A fixed RFC 8032 signature vector and the existing signed-manifest, tampering, download, and release fixtures check compatibility.

## Compatibility

Update signatures and manifest bytes do not change. No wallet, backup, credential, proposal, registry, or BIP behavior changes; no migration is needed. This is a security dependency and test change for the 0.5.4 desktop candidate. It does not approve public source, packaging, or a release.

## Scoped internal source review

Against desktop commit `22148306d9d102e1a50a751f626a50ad0ecb173f`, `Cargo.toml` changes only the verifier dependency and removes its retired `std` feature (SHA-256 `fffb4f37fe3a3f15fe73aa7ca39705f00eb3cd00b0ab01dbbd0e63d96ba02cce`). `updates.rs` adds only an RFC 8032 signature and tampering test; the production verifier is unchanged (SHA-256 `04692037764e0f3e6b9aa59ad040224f7f8d25cc44c398975aff62535a049a12`). The reviewed `Cargo.lock` digest is `ec862155092c8e314c8e461fb73b59e28ff0692861c8d76dee4655374a5fa4b8`. The corresponding internal source overrides are regression pins, not public approval.
