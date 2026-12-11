# ADR 0124: Desktop candidate and retired experimental network options

- Status: accepted scope; exact-candidate verification and merge pending
- Date: 2026-11-27
- Extends: ADRs 0035, 0104, 0107, 0109 and 0122
- Supersedes: the Tor transport scope of ADR 0025 and Kyoto/P2P scope of ADRs 0031–0033 in this desktop candidate; the direct Core transport and Payjoin restrictions remain in force
- Narrows: fresh phone enrollment from ADRs 0093–0096 in this desktop candidate only; the preserved mobile development branch retains that work

## Decision

Prepare a desktop-focused 0.5.4 candidate from published `main` at `6a39bf50b2a6a042354b43369765a9af2174d061`. Preserve the integrated maintenance source at `af6d4f1db247db95953bf6e6dda11cfa6fbdda0c` on `codex/mobile-pairing`. Carry forward the desktop Miniscript presentation, shared security, persistence, lifecycle, measured SQL, maintainability and release/CI improvements. Defer new phone pairing and mobile layout development. No merge, tag, public release or coordinator deployment is authorized by this implementation step.

The owner requested this separation and retirement on 27 November. Removing fresh phone enrollment is a deliberate narrowing of an existing Testnet4 source preview, not a claim that phone code was absent from v5.3.0. Existing Mainnet BIP84/BIP48 requirements, fixed test-network Continuity limits, supported hardware flows and offline recovery remain unchanged. Windows/Linux packaging remains an internal Testnet4 preview; mobile Mainnet, direct USB Miniscript and phone Continuity remain blocked.

## Network retirement and compatibility

Remove the custom Tor Core-RPC transport and experimental Kyoto peer-to-peer discovery backend, including the dedicated Kyoto dependency. These paths were not admitted on Mainnet. Keep Bitcoin Core's active basic block-filter index, `scanblocks`, matching-block validation, fee/mempool authority and broadcast. Managed Mainnet retains its HTTPS gateway and verified history path.

Keep legacy serialized Tor fields and compact-filter selections readable as compatibility data. Preserve exact node-configuration binding in encrypted node authentication. Reads, unlock and Settings must not silently rewrite settings, clear credentials, select Core or route directly. New saves, setup-copy/adoption and all executable network boundaries reject retired choices before I/O. Display an explicit unsupported/reconnect state, and allow deliberate authenticated replacement with a supported Core connection. An old unsupported selection is never interpreted as a missing setting with a default.

No wallet database, registry, descriptor, backup, proposal, credential envelope or persisted setting format is migrated or discarded. Existing bytes remain intact until an explicit supported user operation replaces its connection setting. If implementation discovers a required format break, stop before implementing it and use ADR 0035's explicit migration-versus-discard approval gate.

## Phone boundary and compatibility

Do not offer or issue new desktop pairing invitations, or create a fresh phone signing key through the retired enrollment command. Enforce this in Rust before entropy, native secret UI or persistence; renderer hiding alone is insufficient. Keep submitted credential zeroization.

Preserve completed phone-cosigner wallets, public account identities, saved keys and metadata, backup/recovery, complete-prevout authorization, paired-policy signature attribution and standard PSBT export/import/merge. Retain necessary compatibility completion/cancellation/recovery for previously saved states. A phone key cannot be overwritten, and removing communication access cannot revoke a Bitcoin signer.

Desktop invitation sessions were process-local while drafts could persist public cosigners without a session ID. Do not promise arbitrary invitation resume after restart. Preserve unfinished drafts and make their incomplete state explicit. A release must prove the retained completion/recovery path or provide an explicit handoff to the preserved compatible preview; never silently regenerate keys, delete a draft, finalize an incomplete policy or rewrite signer identities.

A compatibility-only pending-key backup action authenticates the exact saved session with its existing PIN and device-protection context, then presents that saved 24-word mnemonic only in the existing native backup sheet. It requires no registered wallet or live desktop invitation. It never exports the token or mnemonic through a DTO, creates/replaces a key, rewrites the staged envelope, creates a wallet or declares a missing policy complete. Wrong PIN, malformed or mismatched session, cancel and native-sheet failure preserve staging. Merely showing words does not update backup verification. This closes key recoverability when a desktop process-local session has been lost; it does not promise arbitrary pairing completion.

New phone layout, enrollment and any future encrypted coordinator belong to the mobile branch. A coordinator is separate future work: client-side encrypted delivery does not replace local policy/PSBT verification, blockchain sync, receive authority or independent recovery.

## Verification and release boundary

Reconcile the accepted audit obligations against the final source, including the five November security follow-ups and pending-key overwrite protection. Remove only tests specific to removed transports; retain all active-path checks, full Core/maturity/reorg/restoration/signature cases, parser limits and coverage thresholds. Add legacy-setting no-fallback and fresh-enrollment rejection regressions.

Run mandatory validation, locked Rust format/lint/tests/docs, full Core/coverage, browser layouts, dependency/SBOM checks, native network compilation, relevant sanitizer campaigns and an independent exact-diff review. Record failures and hardware/IPC limitations precisely. Larger fixtures and synthetic timings are not whole-app or physical-device certification.

The extracted tree has a new source identity. Earlier CI, approval and packages for `af6d4f1d` do not certify it. Public source pins remain frozen; reviewed internal regression snapshots may be updated only after scoped review and grant no public release authority. Recap the candidate and actual check results to the owner before any merge. Keep all tags and the published v5.3.0 release unchanged.
