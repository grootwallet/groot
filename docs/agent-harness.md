# Maintainer harness

`package.json`, `scripts/quality/validate.mjs`, the native test scripts, and `.github/workflows/` define executable commands and gates. Use their current values; do not copy CI command lists into agent prompts. Node, pnpm and Rust versions are pinned in `package.json`, `.node-version`, and `rust-toolchain.toml` and checked by the supply-chain gate.

## Before editing

Inspect the checkout and live issue. Preserve unrelated work and confirm process, port, wallet-profile, and test-data ownership before running an app or node. Do not reuse funded certification data for automation. State whether any persisted format changes; a breaking format requires the owner's accepted migration-versus-discard choice first. A branch names commit history; a worktree is a separate checkout sharing that history.

## Checks

Run `pnpm validate` before handoff, plus the Rust, real-Core, browser, network-build, coverage, hardware, or platform checks applicable to the change. `pnpm test:full` is the broad local suite. CI's workflow and `scripts/quality/ci-workflows.test.mjs` own the exact job inventory; a local check does not substitute for a skipped required job. Report failures as failures.

`pnpm validate:internal` is development evidence for reviewed internal source; it is **not** public source authorization. The strict public gate remains closed until the exact source/version/tag decision is accepted. Do not refresh public pins, skip a failed security test, or infer package approval from a passing pull request. See [ADR 0109](adr/0109-external-internal-candidate-approval.md) and [ADR 0122](adr/0122-development-ci-and-public-release-approval.md).

Browser fixtures prove presentation and orchestration only. Native IPC, real Core, iOS lifecycle, Windows/Linux drivers, physical signers, privacy, and release certification need their own evidence. Use disposable profiles and match an observation to its exact commit and artifact.

## Native and package work

The development commands in `package.json` use isolated Regtest data. The iOS foundation script builds an unsigned Testnet4 development archive with a separate identifier; do not install it on a phone or call it mobile acceptance without inspected signing, an explicitly selected disposable device, and physical recovery/signing checks. Windows/Linux internal packages remain Testnet4-only previews under [ADR 0106](adr/0106-5-4-cross-platform-testnet4-candidates.md). Compilation and passive HWI detection do not certify a model.

For Windows/Linux handoffs, follow [experimental desktop support](experimental-desktop.md) and read back the protected `internal-candidate-approval` Environment's owner reviewer setting before accepting CI artifacts.

An internal Mac handoff builds from an owner-accepted full commit in a fresh detached checkout, keeps the separate Groot RC identity, verifies its HWI runtime, camera entitlement, app seal, SBOM/provenance and checksums, then inspects the mounted Finder window. Its ad-hoc signature is for internal testing only. The package scripts perform the mechanical checks; retain their output with the artifact.

A public Mac release requires the exact accepted version/tag and source, reproducible executable evidence, the approved frozen signed HWI runtime, Developer ID signing, notarization, stapling, and the [Mainnet checklist](mainnet-release-checklist.md). Earlier candidate approval does not transfer. The [release procedure](release-update-rollback.md) and [signing record](release-git-tag-signing.md) own the remaining manual actions.

## Physical evidence and handoff

Run hardware preflight before a physical test, then record model, firmware, exact candidate, identity/address display, disconnect, cancellation, signing and restart observations in [hardware certification](hardware-certification.md). Keep secrets and live wallet identifiers out of reports. A discovery state or saved policy acknowledgement is not fresh account proof.

Before handoff, review the final diff and report compatibility, BIP impact, checks run, failures, unverified physical work, and the exact commit. Update only the current documents whose claim changed; accepted ADRs and dated evidence remain historical records.

Performance scripts in `scripts/quality/` and parser campaigns in [`fuzz/README.md`](../fuzz/README.md) define their measurement budgets. Browser route timing is not native IPC readiness; synthetic signing is not hardware latency; a quiet finite parser corpus is not security certification. Keep comparable builds, toolchains and evidence outside the tracked source tree.
