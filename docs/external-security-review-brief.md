# Independent security review brief

This brief defines the required review of one exact desktop candidate. It does not assert that a reviewer is engaged, that the current candidate has passed, or that it is approved for distribution. Public v5.3.0 and its historical approvals remain separate; use the [current v0.5.4 checklist](mainnet-release-checklist-0.5.4.md), [status](implementation-status.md) and [hardware matrix](hardware-certification.md) for current scope.

The [original detailed campaign plan](https://github.com/grootwallet/groot/blob/8a64ea1575567a09c718009c8d4fe47a5d17f342/docs/external-security-review-brief.md) retains its old source/package digests and first-release assumptions. Those inputs, the former amount ceiling and loopback-only rollout are not current review inputs.

## Freeze the inputs and scope

The packet must name the full candidate commit/tree, released baseline and complete diff; SHA-256 of each source/artifact, both lockfiles, build inputs, HWI/runtime, SBOM, signed package, CI output and update metadata; relevant ADRs; and every supported/unsupported wallet, network, platform, device/firmware/transport tuple. Changed source, dependencies, packaging or entitlements create a new candidate and require affected evidence to be rebuilt and rechecked.

Current standard-wallet Mainnet scope includes configured local Core, managed service and admitted direct HTTPS under native exact-chain/admission/privacy controls. ADR 0099 removes the former 1,000,000-sat rollout amount/debit ceiling; Bitcoin supply bounds, actual-PSBT recipient/change/fee authorization, single external recipient and Mainnet fee protection remain. Network selection is restart-bound with isolated data. Do not reconstruct policy from a historical first-release paragraph.

The desktop candidate retains test-network offline Partner/Family Miniscript and existing paired-wallet compatibility. Fresh mobile pairing/layout, Mainnet Continuity, delayed-policy direct USB, new platform support and other feature branches require their own scope and evidence. Tor/Kyoto are retired. Package compilation and source tests do not certify those unavailable workflows.

## Reviewer independence

The lead reviewer must be independent of implementation and release approval, disclose prior work/financial relationships and scope/tool limitations, control a clean review environment, and have practical Bitcoin/PSBT/descriptor/Rust/desktop/supply-chain expertise or name specialists covering gaps. Payment must not depend on finding no vulnerabilities. Findings go directly to the private [security channel](../SECURITY.md).

Earlier bounded reviews, scanners and AI-assisted analysis are supporting context. Their authors cannot self-attest the final candidate; maintainers cannot replace the independent conclusion.

## Required manual and dynamic work

| Domain                     | Required assessment                                                                                                                                                                                                                                                                                                                                  |
| -------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Architecture and threats   | Trace assets, attacker assumptions, native/webview boundaries, residuals and recovery in [the threat model](mainnet-threat-model.md); identify stale assumptions and missing named failure tests                                                                                                                                                     |
| Secrets and authentication | OS entropy; native mnemonic/recovery UI; exact BIP39 credential semantics; Argon2id/offline guessing; AES-GCM/AAD; supported legacy-envelope migration; zeroization; throttling/session expiry; relocation/deletion; clipboard/accessibility/crash surfaces. Signing secrets stay native; user-entered operation credentials are bounded and cleared |
| Wallet correctness         | BIP84/BIP48 origins/network, descriptor identity, ownership, integer accounting, immutable labels, coin eligibility, actual PSBT review binding, signatures/merge/finalization, RBF/CPFP, accepted broadcast, restart/reorg/history recovery and exact delayed roles/maturity                                                                        |
| Core and services          | Genesis/chain/capability/admission; local/HTTPS/managed privacy; pruning/initial-sync/stale tip, authentication/fees/timeouts/malformed bodies, Merkle/witness/weight integrity, final active target, omission/censorship, no fallback; service key custody, issuance/revocation and restore boundaries                                              |
| Hardware                   | Exact HWI/runtime provenance and helper entitlements, bounded I/O/arguments/errors, isolation, fresh full-account identity, trusted display/policy state, wrong device, interruption and hostile/foreign/stale PSBTs; exact-model scope and limitations                                                                                              |
| Persistence/platform       | Profile/process isolation, explicit queued wallet/session/epoch targets, FIFO mutation admission, symlink/non-regular rejection, private modes, atomic/fsynced writes, SQLite defenses, disk-full/crash/corruption/migration/rollback and native platform artifacts                                                                                  |
| Renderer/IPC               | Every command/capability, DTO/input bounds, credential teardown, late replies/ABA/cancellation, files/QR/camera/clipboard, CSP, external URLs, accessibility/error translation and inconsistent renderer-supplied state                                                                                                                              |
| Build and updates          | Locked clean-checkout validation, advisory/license/SBOM and actual vendored-source provenance, independent builds, stable macOS/architecture/Xcode/Clang/SDK/toolchain/network/HWI input agreement, signing/notarization/entitlements, signed update and rollback rejection                                                                          |
| Complete release diff      | Every newly reachable branch and all required [release checklist](mainnet-release-checklist-0.5.4.md) rows; accepted ADRs, source/package identity, unsupported features and any excluded or unrelated work                                                                                                                                          |

Dynamic work uses disposable Regtest/Signet/Testnet4 profiles and hardware accounts, never a live user wallet or Mainnet funds. Run the complete [harness](agent-harness.md), strict Rust/adversarial and real-Core suites; inspect ignored, skipped, flaky, environment-dependent and unperformed cases. Exercise hostile IPC/files/descriptors/PSBTs/backend/device responses, persistence faults and process interruption. Manual review and dynamic assessment are mandatory; scanner output alone is insufficient.

Independent Build A/Build B and exact package verification follow standing release rules and only the exceptions explicitly accepted for the named release. Physical model/firmware/transport and OS lifecycle remain separate evidence. Source review alone cannot close penetration, hardware or package work.

## Packet, findings and closure

Transfer one immutable encrypted packet with a complete file/digest manifest, source/diff/ADRs, locks and dependency evidence, CI/tests, build comparison, package/update/rollback verification, sanitized recovery/backend/hardware summaries, open checklist rows, unsupported scope, private contact and severity/closure policy. Never include real words/seeds, credentials, wallet databases, addresses, complete fingerprints, xpubs/descriptors, PSBTs, transaction identifiers, device paths, node/RPC or Apple secrets. Use only disposable synthetic vectors.

The reviewer delivers:

- exact source/artifact conclusion; scope, methods, dates, identities/roles, independence, environment and limitations;
- each finding's severity, invariant, prerequisites, impact, affected code, minimal disposable reproduction and remediation;
- residual/unsupported configuration register and checklist mapping of reviewed/unreviewed, passed/failed/not-applicable work;
- a closure addendum naming every fix commit and enforcing-boundary regression, with an explicit distinction between source, dynamic, physical and package evidence.

Critical/high findings block release until fixed and independently rechecked. Medium findings are fixed or explicitly accepted with rationale in an ADR approved by owner and reviewer. Every low/informational finding needs a tracked disposition. UI checks cannot remediate a trusted Rust invariant. Changed runtime/build/package inputs invalidate the previous candidate identity and require proportionate repeated build, signing, dynamic and physical evidence.

Publish only a sanitized summary and closure record. The independent-review gate closes only for the exact final source/artifacts with all dispositions and the addendum complete. Release-owner reconciliation and the separate accepted release/source/package authorization remain mandatory; this review does not itself merge, enable a feature, tag or publish a release.
