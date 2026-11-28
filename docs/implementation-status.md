# Current implementation status

The public baseline is [v5.3.0 for macOS Apple silicon](https://github.com/grootwallet/groot/releases/tag/v5.3.0), published 2026-10-23 from 6a39bf50b2a6a042354b43369765a9af2174d061 under ADRs 0104/0105. Development uses 0.5.4-rc01 under ADR 0107. Later source, passing CI and an internal build do not replace that release or inherit its physical acceptance.

## Desktop candidate

| Area                  | Native scope                                                                                                                            | Boundary                                                                                                                                         |
| --------------------- | --------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------ |
| Software wallets      | 24-word BIP39 generation/recovery, BIP84, passphrase unlock/signing, encrypted portable storage                                         | Secret entry and lifecycle require platform acceptance; existing exact credentials remain valid                                                  |
| Hardware wallets      | BIP84 single-key and BIP48 standard multisig, app PIN, public import/export, identity/address proof, persistent PSBT workflows          | Only the [exact documented models/transports](hardware-certification.md); fresh device identity and final transaction checks remain mandatory    |
| Backup and recovery   | BSMS, Groot JSON, bounded public descriptors and first-address verification                                                             | PDF is human-readable export; no encrypted BSMS rounds or cloud backup                                                                           |
| Labels and coins      | Permanent one-to-five labels, provenance, freeze/selection and BIP329                                                                   | BIP329 is unauthenticated metadata interchange, not backup or live synchronization; address import searches indexes 0–9,999 plus indexed records |
| Payments              | Native PSBT-derived review, software/HWI/file signatures, broadcast, RBF/CPFP, durable proposals and accepted-broadcast reconciliation  | Bitcoin supply/fee/input/change rules remain native; no silent fee fallback                                                                      |
| Core                  | Local/HTTPS remote/managed Mainnet, exact chain/genesis, privacy consent, birthday/gap controls, atomic sync and recovery               | No unavailable-history balance claim; old restored wallets need the required archival history                                                    |
| Local Testnet4 on Mac | Explicit This Mac → Automatic (this Mac), standard Core cookie at 127.0.0.1:48332                                                       | Native private-file read, fresh wallet credential and chain/genesis verification; other endpoints/platforms retain manual credentials (ADR 0125) |
| App lifecycle         | UUID-isolated profiles/sessions, lock/rename/authenticated deletion, encrypted PIN rotation, sanitized logs and persisted notifications | Unsupported data stays intact; no secure-erasure or terminated-app push claim                                                                    |
| UI and updates        | EN/FR/ES, both themes, zoom/discreet mode, bounded QR/file exchange, signed update-manifest verification                                | No automatic installation; native camera/package and physical platform acceptance remain separate                                                |

No existing wallet, registry, credential, backup, proposal or payment-draft format changes in this maintenance work. Read/clear draft requests explicitly bind their wallet target; native queued work must also recheck selection/session before persistence. Operation-local reuse and bounded processing are governed by [ADR 0126](adr/0126-operation-scoped-reuse-and-bounded-processing.md); their acceptance depends on the exact combined source and full harness, not an earlier campaign.

## Separate or unavailable scope

- Partner/Family fixed Miniscript is a Regtest/Testnet4 offline-PSBT preview. Named roles, exact per-coin block maturity and renewal are native. Mainnet Continuity, delayed-policy direct USB, and phone enrollment into these policies remain blocked. Legacy delayed profiles remain compatible; Timelocked/Assisted recovery creation is disabled.
- Fresh phone pairing, phone-key creation and layout work stay on codex/mobile-pairing. This desktop candidate preserves completed-wallet/PSBT and necessary staged-key/recovery compatibility, including fresh-PIN native disclosure of an existing staged key. It creates no new pair or replacement key (ADR 0124).
- Internal Windows/Linux x64 packages are Testnet4-only. Compilation, pinned HWI driver probes and passive inventory do not certify models, native seed UI or public platform support. iOS/Android public support and physical mobile key/camera lifecycle acceptance remain pending.
- Tor RPC and Kyoto P2P are removed. Legacy settings remain readable and fail closed until explicit reconnection; Core basic-filter scans remain. No automatic migration or direct fallback.
- Payjoin V2 recognizes unsupported requests and rejects silent downgrade. Taproot receiving, Bitcoin marketplace work, remote signing coordination, cloud backup, custody and Lightning are not part of this desktop candidate.

## Acceptance

[Testing](testing.md) owns required evidence; [the harness](agent-harness.md) owns exact commands. Final combined tests, independent review, exact-source/package acceptance, physical regression and v0.5.4 release authorization are separate gates. Real native IPC/data-ready and realistic contended measurements, mobile worst-case work and service-operator rollout cannot be inferred from fixtures. Historical progress percentages and “implementation complete” statements are replaced by these explicit boundaries.

Dated audit, device and release records remain accessible through [history](history.md). Update [`bip-support.md`](bip-support.md) whenever behavior or interoperability evidence changes.
