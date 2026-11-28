# Testing

[The maintainer harness](agent-harness.md) owns commands, runtime pins and release procedures. This page owns what each layer must prove.

| Layer               | Purpose                                                                                      | Location                                                              |
| ------------------- | -------------------------------------------------------------------------------------------- | --------------------------------------------------------------------- |
| Frontend units      | Pure policy, formatting, state transitions and stable error handling                         | `src/lib/**/*.test.ts`                                                |
| Rust units          | Descriptor/key/credential validation, transaction invariants, bounds and deterministic state | `src-tauri/src/`                                                      |
| Native integration  | Atomic persistence, restart/corruption, isolation, PSBTs, sync and broadcast                 | `src-tauri/tests/`, native wallet tests                               |
| Real Core Regtest   | Funded transactions, replacement/reorg, multisig and recovery against Bitcoin Core           | `scripts/regtest/`                                                    |
| Browser acceptance  | User flow, keyboard/accessibility, failure/retry and responsive layouts                      | `e2e/`                                                                |
| Physical acceptance | Exact model/firmware, trusted display, USB/camera, native secret UI and platform lifecycle   | [Hardware certification](hardware-certification.md)                   |
| Release checks      | Clean source, provenance, SBOM, signatures, packaging and exact authorization                | `scripts/release/`, [Mainnet checklist](mainnet-release-checklist.md) |

## Required cases

- Create/recover/unlock/lock/delete: wrong credentials, backup requirements, interruption and other-wallet preservation.
- Receive: atomic permanent labels, unused-only discard, recovery gap, exact device identity and address proof.
- Send/acceleration: PSBT-derived review, canonical inputs, validated signatures, freeze/eligibility, confirmation races and resumable proposals. Compile Mainnet policy (`GROOT_BUILD_NETWORK=multi`) and verify payments around/above the former 1,000,000-sat boundary, final fee protection, Bitcoin supply bounds, invalid fee-child rejection and specific EN/FR/ES errors (ADR 0099).
- Sync: exact network/genesis, consent, bounded failures, no silent fallback, atomic results, cancellation, reorg and restart.
- UI: durable results plus toast, loading/empty/offline states, 1180×780 and 390×844, both themes, translated copy and keyboard-safe spacing.

Harness fixtures additionally test aggregate failures, missing/skipped results, mixed source-approval failures, coverage ordering, scenario inventory and owned cleanup. CI optimizations preserve assertions and thresholds; command stubs are supplemented by actual tool and integration runs.

Coverage gates protect deterministic policy and native module classification. A percentage is not a substitute for named adversarial assertions. Browser fixtures and virtual signers never establish physical or public-network readiness.

## Keep the suite maintainable

Use the lowest layer that proves the invariant. Share fixture builders, not mutable global test state. Add one named regression for a reproduced defect; expand only when an uncovered contract needs it. Keep test data disposable and isolated from certification profiles.

Delete obsolete tests with their unreachable implementation. Deduplicate only after proving equivalent coverage. Source-boundary tests remain where they protect secrets, reviewed dependencies or release controls; do not replace them with mocks that cannot observe the boundary.

Keep screenshots, SBOMs, coverage output and performance measurements as untracked artifacts. Record physical evidence against exact commit/model/firmware. Candidate-specific [test guides](testing/) are instructions for that candidate, not evergreen specifications.

## Mobile and Continuity

Under [ADR 0124](adr/0124-desktop-candidate-and-retired-network-options.md), current desktop acceptance covers existing paired-wallet signing/recovery and saved staged-key native backup; fresh enrollment is blocked. Fresh pairing and mobile layout acceptance belong to an exact compatible `codex/mobile-pairing` preview. Internal iOS Testnet4 tests cover native capability guards, pairing, complete-prevout PSBT review, bounded QR responses, stale results and key-access ordering. The isolated archive proves compilation and linked-network identity only. Physical camera, background/lock, backup/recovery and returned-signature exchange follow [the human checklist](testing/post-5.3-phone-miniscript-human.md).

Real-Core scenarios cover funded phone-sign/desktop-merge/broadcast and fixed Continuity roles, maturity, reorg, restoration and renewal. They do not certify a signer model or transport. Fresh enrollment remains Standard-only in that preserved mobile preview; the desktop candidate does not offer it, and delayed policies keep USB signing blocked.

The [maintenance record](testing/maintenance-2026-11-07.md) and [CI acceptance record](testing/ci-efficiency-proposal-2026-11-07.md) record their respective checks. Earlier candidate records retain their original scope and source identity. Never carry a passing result forward solely because a later build has the same version.
