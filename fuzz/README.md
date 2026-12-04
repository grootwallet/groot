# Isolated parser fuzzing

This workspace compiles the application's actual production parser modules with `default-features = false`. The default-on `app-runtime` feature retains the complete application, hardware runtime and release identity checks; the headless graph has none of those dependencies or build hooks. Parser implementations and target oracles are shared, not copied. See [ADR 0126](../docs/adr/0126-operation-scoped-reuse-and-bounded-processing.md).

Use cargo-fuzz **0.13.2** (MIT/Apache-2.0), libfuzzer-sys **0.4.13** (MIT/Apache-2.0 plus LLVM NCSA), and Rust **nightly-2026-10-22**. Install with `cargo install cargo-fuzz --version 0.13.2 --locked --root /absolute/private/tools` and an explicit PATH; never change `rustup default`. Both lockfiles keep their shared dependency versions and checksums. The isolated additions are libfuzzer-sys, arbitrary and jobserver.

The reviewed cargo-fuzz invocation code uses argument arrays and has no build script. libfuzzer-sys compiles bundled LLVM C++ sources with cc, without downloading code. Never set `CUSTOM_LIBFUZZER_PATH` or `CUSTOM_LIBFUZZER_STD_CXX`. Its FFI/unsafe sanitizer runtime is test-only. This tooling review does not audit LLVM or every transitive crate.

From the repository root, generate synthetic seeds and run all three bounded campaigns:

```sh
export GROOT_FUZZ_TARGET_DIR="$(mktemp -d "${TMPDIR:-/tmp}/groot-fuzz-target.XXXXXX")"
export GROOT_FUZZ_CORPUS_DIR="$(mktemp -d "${TMPDIR:-/tmp}/groot-fuzz-corpus.XXXXXX")"
export GROOT_FUZZ_EVIDENCE_DIR="$(mktemp -d "${TMPDIR:-/tmp}/groot-fuzz-evidence.XXXXXX")"
CARGO_TARGET_DIR="$GROOT_FUZZ_TARGET_DIR/seeds" cargo run --manifest-path src-tauri/Cargo.toml --locked --no-default-features --example fuzz_seed_corpus -- fuzz/corpus
scripts/quality/fuzz-parsers.sh all
```

Keep source fixed throughout. The runner canonicalizes external output paths and copies all starting seeds into the active corpus. One locked, headless ASan build produces every target. It verifies sanitizer symbols and runs those exact binaries concurrently, avoiding cargo-fuzz's second build before execution. Source and binary drift fail closed. Receipts retain source identity, binary and starting-seed hashes, compiler/runtime options, arguments, run counts and results. Logs and crash inputs stay in the external evidence directory; use a fresh evidence directory for each run and preserve synthetic crashes as ordinary regressions. Reuse build caches and evolved corpora without putting mutable output under application source watchers.

| Target            | Time | Per-input timeout | Memory  | Maximum input bytes |
| ----------------- | ---- | ----------------- | ------- | ------------------- |
| `psbt_roundtrip`  | 90 s | 2 s               | 512 MiB | 1,048,577           |
| `ur_composition`  | 90 s | 2 s               | 512 MiB | 4,195,329           |
| `pairing_records` | 90 s | 2 s               | 512 MiB | 524,353             |

`all` rejects budget overrides. Individual targets accept explicit extended arguments, for example `scripts/quality/fuzz-parsers.sh ur_composition -max_total_time=7200 -rss_limit_mb=1024`. Extended PSBT/pairing campaigns use 1,800 seconds; composition uses 7,200 seconds. Only extended composition has the reviewed 1,024 MiB allowance; the [historical memory record](https://github.com/grootwallet/groot/blob/8a64ea1575567a09c718009c8d4fe47a5d17f342/docs/testing/post-5.3-ur-memory.md) records its calibration. Keep the two-second timeout, parser limits and sanitizer instrumentation. Short diagnostics do not count as extended campaigns.

Oracles cover PSBT/descriptor encode/decode identity, QR-to-PSBT consistency, typed transport round trips, invitation validation, public policies, and BIP129 authenticated decryption/re-encryption identity. These targets perform no signing, persistence or network calls. Native unit/Core coverage owns command authorization and persistence.

The build retains `--no-cfg-fuzzing` to exercise normal cryptographic branches, plus AddressSanitizer, coverage instrumentation, explicit debug assertions and overflow checks. On macOS the reviewed classic-linker flag remains; newer Xcode may report that it is ignored. Missing sanitizer symbols or a failed campaign fails validation. No application release profile changes.

Run `node --test scripts/quality/fuzz-cargo-wrapper.test.mjs scripts/quality/fuzz-campaigns.test.mjs` after runner changes. The Cargo wrapper inserts `--locked` before program arguments. A quiet campaign is bounded regression evidence, not a security or hardware certification.
