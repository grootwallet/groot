# Architecture

## Trust boundary

Routes and components present wallet state through `WalletPort`; the native adapter crosses IPC to Rust. Rust owns entropy, secrets, credentials, wallet identity, descriptors, policy, transaction construction and authorization, persistence, sync and broadcast. IPC carries bounded public DTOs and stable errors. Private key material never enters the webview. The browser fixture is presentation evidence, not a native wallet fallback.

The wallet application lives in this repository. Public-site code and presentation belong in `thibistaken/groot-site`. [Implementation status](implementation-status.md) records which surfaces are live; accepted [ADRs](adr/) record why boundaries changed.

## Secrets and credentials

Native generation and recovery keep mnemonic words out of IPC. A software wallet's credential selects its BIP39 identity; a hardware or multisig app PIN protects local state without changing signer identity. Wrong credentials never select another wallet.

### Portable secret-envelope flow

Encrypted envelopes bind wallet identity and secret purpose, not one machine or path. Correct older-version unlock may migrate atomically; wrong credentials or failed writes preserve the original. An older app cannot read a migrated v5 profile. Portable encrypted files permit offline guessing, so device security and strong credentials remain important. PIN rotation preserves the selected profile and rolls back interrupted writes before authentication. [ADR 0037](adr/0037-portable-credential-encrypted-secret-envelopes.md), [ADR 0081](adr/0081-bind-security-critical-state-to-its-final-context.md), and [ADR 0085](adr/0085-hardware-pin-change-and-feedback-followup.md) own the accepted details.

## Identity and durable state

Network namespaces and wallet UUIDs isolate profiles. The exact canonical public receive descriptors define wallet identity; names and checksums alone do not. One process owns the data root. Unsupported formats stay intact until an explicit owner-approved compatibility or deletion choice. Registry, wallet state, labels, proposals and notification markers must retain their atomicity and recovery behavior.

Every queued wallet-specific operation binds its initiating wallet and session, then rechecks them after waiting and before access or authorization. Wallet switch, lock, deletion, cancellation and teardown invalidate stale results. Long credential, filesystem, RPC and signing work stays off the UI thread. A prior screen review or snapshot does not replace final native checks.

## Transactions and continuity

Rust derives review from the actual unsigned PSBT, binds the proposal to that identity, and verifies signer identity and imported signatures before merge. Finalization rechecks canonical prevouts, outputs, change, policy and current chain facts. A broadcast accepted by Core remains accepted even if local persistence fails; the app records a pending state and repairs only against the exact canonical transaction identity. [ADR 0090](adr/0090-preserve-accepted-broadcast-outcomes.md) owns the recovery contract.

Fixed Continuity paths compile and authorize in Rust. Delayed paths bind their exact block sequence to the persisted PSBT and descriptor metadata; current input age and reorg state are checked again at signing and finalization. UI path availability and calendar estimates are presentation only. Direct USB and phone Miniscript enrollment remain blocked in this candidate. [ADR 0100](adr/0100-unified-5-3-fixed-continuity-rehearsal.md) owns the path decision.

## Network and privacy

Bitcoin Core is the authority for selected chain, genesis, block history, fees and broadcast. A saved route must pass platform, network, endpoint and credential policy before wallet-data access. Local Core is loopback only. Direct remote Core uses HTTPS with certificate validation, bounded I/O and no redirect. Standard macOS desktop Testnet4 may use native automatic-cookie authentication under [ADR 0125](adr/0125-local-testnet4-macos-authentication.md). The desktop candidate retires executable Tor RPC and Kyoto discovery; legacy selections remain readable but inert and require explicit reconnection, with no silent fallback ([ADR 0124](adr/0124-desktop-candidate-and-retired-network-options.md)).

Managed Mainnet relies on an operator for availability, omission resistance and metadata privacy. Its private history index must agree with Core's tip; matching transactions are checked against active-chain blocks. Genesis scans need explicit privacy consent. A pruned Core cannot supply missing history. Public-network support remains subject to the accepted release checklist and service review.

## Hardware, phone and updates

Passive device discovery is not account proof. Each hardware action must establish the exact saved identity under a bounded lease; cancellation and wallet changes revoke stale access. A compiled runtime or upstream-supported model is not physical certification. Windows/Linux internal packages remain Testnet4 previews pending platform signing and device evidence ([ADR 0106](adr/0106-5-4-cross-platform-testnet4-candidates.md)).

Phone pairing and its new layout remain on the separate `codex/mobile-pairing` branch. Fresh invitations and phone-key creation are disabled in this desktop candidate; existing completed identities and compatible pending data remain recoverable. The desktop keeps verified public-policy, PSBT and signature-only merge paths. No relay or live cross-device sync is implied by retained data. [ADR 0124](adr/0124-desktop-candidate-and-retired-network-options.md) owns this boundary.

Update checks are application-wide and do not read wallet state. Native code owns selected assets and reveal capabilities; IPC never accepts raw file paths, URLs or signing keys as authority. A checked update is not automatically installed or approved for release. [ADR 0086](adr/0086-verified-installer-preparation.md) and the [release procedure](release-update-rollback.md) own the details.

## Evidence and change control

The [product spec](product-spec.md) owns intended behavior, [implementation status](implementation-status.md) owns current capability claims, and the [Mainnet checklist](mainnet-release-checklist.md) owns exact-candidate release evidence. Browser fixtures, native tests, real Core, physical devices and independent review answer different questions. A documentation reduction cannot change an accepted ADR, persisted-format authorization, frozen source pin or release gate.
