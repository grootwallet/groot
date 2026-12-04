# ADR 0125: Automatic local Testnet4 authentication on macOS

- Status: accepted implementation scope; exact-candidate verification pending
- Date: 2026-11-28
- Refs: #121 and #17
- Narrowly supersedes: ADRs 0015 and 0027 where cookie discovery is restricted to Regtest
- Preserves: ADR 0061 Mainnet authentication and ADR 0069 network isolation

## Context

The owner cannot connect the desktop candidate to an already running local Testnet4 node without finding and copying Core RPC credentials. This Mac offers automatic authentication only on Regtest. A Core restart rotates its cookie, making a manually copied cookie password unsuitable as a durable connection.

## Decision

On macOS desktop, Testnet4 This Mac may explicitly use automatic local authentication. Rust resolves only the standard OS-home-relative Bitcoin Core Testnet4 cookie. No cookie path or content is supplied by, returned to, or persisted in the webview. Custom data directories and ports retain explicit username/password authentication.

Before resolving or reading the file, native policy requires Testnet4, macOS desktop, LocalCore and exactly `http://127.0.0.1:48332/`, with no URL credentials, query or fragment. DNS names, IPv6, alternate endpoints and RemoteCore cannot receive the cookie. Mainnet, Signet, mobile and other desktop platforms retain their existing explicit-credential requirements. Regtest retains its isolated-cookie behavior.

Resolve fixed directory components through held no-follow directory descriptors, then use one no-follow, nonblocking file descriptor for regular-file, owner, private-permission and bounded-content checks and the read itself. Reject malformed, missing, oversized or unsafe files with a stable actionable error. Keep credential buffers zeroized and native; pass them directly to the existing bounded, no-redirect RPC transport. Read the cookie again for each new client so a Core restart needs no saved-password replacement. Apply the caller's timeout.

Saving still requires a fresh wallet PIN/passphrase and normal throttling. Capture the initiating wallet/session before queued save or reuse work; recheck it under the operation guard before credential, cookie or RPC access. Verify Core's exact chain and genesis before committing the connection. A failed switch from manual authentication must preserve the old encrypted secret until the new cookie configuration is durably committed. Do not silently choose a different authentication mode or node.

## Compatibility and scope

The existing Cookie configuration value is reused. No wallet, registry, node, credential-envelope, backup or proposal format changes, migrations or data discards are introduced. Opening a dialog preserves its saved configuration; the user explicitly chooses This Mac or changes authentication. Unsaved Testnet4 profiles retain their manual native default until the user saves this choice. Cookie content is never persisted as a password.

The new filesystem/platform helper belongs to the existing wallet adapter/orchestration coverage scope; whole-library coverage still includes it. No test, coverage threshold, public source pin or release gate is weakened. BIP impact: none. Derivation, descriptors, Testnet4 genesis checks, Miniscript maturity, PSBTs and transaction authority are unchanged.

## Acceptance

Prove native platform/network/endpoint rejection before file access; bounded regular-file permissions and symlink handling; missing/malformed-cookie errors; cookie rotation; timeout propagation; wrong-chain rejection without saved-state mutation; queued wallet/ABA/lock rejection; and failed-save preservation. Verify the existing-component form on both required viewports/themes, including short/zoomed desktop layouts, credential clearing, failure/retry and accessible actions. Final-source checks, scoped independent review and exact-commit package acceptance remain required.
