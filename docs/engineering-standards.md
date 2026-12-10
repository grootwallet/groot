# Engineering standards

The executable dependency, import, secret-surface, supply-chain, formatting, coverage, release, and CI rules live in `scripts/quality/`, `scripts/release/`, `package.json`, `src-tauri/`, and `.github/workflows/`. Run the relevant gates rather than treating this page as proof that a rule holds. The [product contract](product-spec.md), [implementation status](implementation-status.md), and [BIP matrix](bip-support.md) own their separate claims.

Update the BIP matrix when standards behavior or evidence changes; otherwise record an explicit no-impact assessment.

## Changes and review

State the live issue, changed invariant, and acceptance criteria before a non-trivial change. Use the smallest owning layer; add a meaningful pure test, integration test, or user-flow test for the behavior changed. Keep policy and wallet truth outside routes and global UI state. Review new external inputs and asynchronous work for bounds, stale wallet/session results, and final authorization. A new abstraction needs a concrete secret, platform, or stable-contract boundary.

Commits and PRs reference the tracking issue. Close it only after complete accepted work is merged and read back, or after an accepted ADR rejects it. Keep unpatched vulnerability details out of public issues; use an owner-approved private channel. Emergency fixes may precede issue triage when delay increases risk, then acquire a tracker promptly.

Existing reusable components own common UI patterns. A new reusable component requires a demonstrated gap and the owner's explicit approval. Browser and simulator checks cannot prove native, hardware, or Mainnet behavior.

## Persisted data

Wallet databases, registry, encrypted credentials, proposals, backups, labels, and certification profiles are product interfaces. Before a format change, state the affected existing data, networks and recovery path. A breaking change requires an accepted ADR and the owner's explicit choice between migration and discard **before implementation**. Public-network wallet data is not disposable by agent inference. Unsupported data remains untouched until an explicit authorized action, with a distinct user-visible incompatibility result.

A compatible migration still needs an idempotent preservation test and a schema marker where semantics change. Keep the last supported and first unsupported formats in regression fixtures. An additive label or entity update must not rewrite historical assignments merely to simplify storage.

## Dependencies and releases

Dependency changes need a capability and threat-boundary reason connected to the task. Changes to either lockfile, vendored Rust, CI workflows, package-manager settings, Tauri capabilities, or release scripts receive an explicit supply-chain/security review. The automated supply-chain and SBOM gates prove only their declared properties; provenance, maintainer risk, licensing, and feature exposure still need review.

An installable internal candidate needs external acceptance of its exact full commit and a clean detached build with source-bound evidence. A public Mainnet release needs its own accepted version/tag decision, completed checklist, independent evidence, signing, and owner authorization. Earlier releases do not transfer approval. Never refresh a frozen source pin or relax a check to make an unauthorized candidate pass.

## Evidence

Select tests by the changed boundary: pure policy, native storage/PSBT/Core/HWI, or browser interaction. Record actual commands and failures. Distinguish deterministic fixtures, Rust/native integration, isolated real Core, physical device observations, and independent review in every handoff. Coverage percentages and a green scanner do not replace assertions about the security-critical path. Preserve unrelated work and disclose unverified requirements.
