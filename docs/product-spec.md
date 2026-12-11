# Product behavior

Canonical behavior for the `0.5.4-rc01` maintenance candidate, based on the historically published desktop [v5.3.0](https://github.com/grootwallet/groot/releases/tag/v5.3.0), published 2026-10-23. ADR 0105 owns that release's exact authorization; ADR 0107 restores the intended pre-1.0 numbering and ADR 0106 permits unsigned internal Windows/Linux Testnet4 packages only. This does not authorize final v0.5.4 or certify the separate Testnet4 iOS, Windows/Linux hardware, or Continuity previews; [current status](implementation-status.md) separates implementation from physical acceptance.

## Desktop candidate and deferred mobile work

[ADR 0124](adr/0124-desktop-candidate-and-retired-network-options.md) narrows this candidate to desktop improvements. New phone enrollment and mobile layout development continue on `codex/mobile-pairing`, preserved at the previously approved integrated source. No coordinator, new mobile distribution or Mainnet capability is introduced.

Desktop does not offer a new phone invitation, and Rust rejects both fresh invitations and fresh phone-key creation before entropy, native secret UI or writes. Existing completed BIP48 phone-cosigner wallets, keys, public policy, backup/recovery and PSBT exchange remain compatible. Keep pending data intact and show incomplete setup explicitly; restarting cannot recover a process-local desktop invitation merely from a persisted draft. Use the documented completion/recovery or preserved-preview handoff, never regenerate a key or silently complete an incomplete wallet.

For a previously staged phone key, a fresh pairing PIN can open its saved recovery words in the existing native backup sheet even without a completed wallet. This action preserves the encrypted staging file and exports no secret to the webview. It cannot replace a key or complete a missing desktop policy. A saved final-policy QR can still complete its exact matching staged session; an earlier lost desktop session remains an explicitly incomplete setup.

Retained phone signing requires complete previous transactions for every input and exact paired-descriptor key/origin/witness-script attribution. Checked amounts, policy-map limits and projected signed-response QR limits remain enforced before key access. Shared/watch-only receive requests remain allocated on desktop. Keys stay native; QR never transfers a seed, private descriptor, app credential or RPC credential. Mainnet mobile, Android key operations, mobile USB signing, mobile multisig broadcast and phone Miniscript enrollment remain blocked. Existing source previews and physical acceptance are separate from public support.

## Wallets and credentials

Groot is an onchain wallet for software keys, a single hardware signer, and standard multisig. Software wallets use BIP84 `wpkh`; multisig uses BIP48 `wsh(sortedmulti)`. Account 0 uses the active network's coin type. Standard setup defaults to 2 of 3; it must not infer a restored backup's threshold or keys from that default.

- Software: 24 BIP39 words plus the exact wallet passphrase. The passphrase also unlocks and signs in Groot. New creation requires at least 16 Unicode characters without composition rules; recovery accepts the historical non-empty passphrase. It cannot be changed or reset without selecting another Bitcoin wallet.
- Hardware/multisig: an independent app PIN protects local public-wallet access. It is not the device PIN, hardware passphrase or seed backup. Settings → Security can change it with current/new confirmation; success locks that wallet. Interrupted rotation preserves recovery with the old PIN.
- Wrong credentials return `invalid_credential`, never a different wallet. Clear credential fields after success, failure and teardown; never log them.

## Create and restore

Software creation requests exactly 32 bytes from the OS CSPRNG in Rust and fails if entropy is unavailable. Optional bounded coin-flip/die transcripts mix with, never replace, that source. Recovery words and signing secrets never enter the webview.

Native backup/recovery sheets require an explicit privacy gate. Users record the 24 words and reconstruct their exact order from a shuffled pool. **Verify later** leaves a durable reminder; merely viewing the words does not verify a backup. Later verification requires fresh passphrase authorization (the local app PIN for a paired phone signer). Phone pairing may continue with an unverified backup; the shared wallet keeps a durable reminder and native verify/reveal actions. Recovery supplies the complete mnemonic through native UI and counts as verification. Unsupported native platforms fail closed. Groot warns against digital capture but does not override user-initiated OS screenshots (ADR 0078).

After creation show the public master fingerprint, with copy, and an optional watch-only descriptor disclosure. Neither can restore a software wallet without its words and passphrase.

Hardware import accepts bounded public BIP84 descriptor/xpub material over device, file, text or supported QR. Reject private data, wrong networks and ambiguous origins. Prove the device's account identity before accepting it; a fingerprint alone is insufficient.

Standard multisig restoration accepts public BSMS, Groot JSON or narrowly supported descriptor text. Read the threshold, origins and signers from the backup. Verify the derived first address; users may reshare public keys from devices. PDF is a human-readable backup view, not an import format. Timelocked **Recovery** creation is disabled with **Coming soon**, as is Assisted recovery. Existing delayed-policy profiles remain compatible; their detailed semantics are recorded in ADRs 0042/0044 and are not a certified creation feature.

Creation offers no other-wallet network-copy option. Existing Settings reuse remains explicit and copies only independently protected connection settings, never history or scan state.

## Profiles, sessions and networks

Wallet UUIDs, databases and credentials are isolated. Exact canonical receive descriptors determine duplicate identity; checksums do not. A duplicate opens its authoritative existing profile. Local wallet/signer names are editable without changing identity or keys.

Each wallet has an independent inactivity session. Switching does not lock other wallets; background reads do not extend idle deadlines. Explicit lock immediately hides wallet details and cancels coordinated activity. Groot opens the unlock screen after native lock succeeds. One native process owns each app-data root.

The multi-network desktop app switches Regtest/Testnet4/Mainnet through global Settings and a confirmed restart. Each network owns separate wallet/node state. Global appearance, build identity and cached public network status remain available while locked; wallet operations and node credentials require unlock.

## History and connectivity

Before first history verification, do not present a numeric balance as verified. Ask for privacy approval: use Groot's network for simplicity and speed, or set up a private node. Resolve the configured backend before showing its specific privacy disclosure or enabling approval; a failed lookup stays blocked with an inline retry. Approval saves genesis height 0 and starts a resumable scan. Overview immediately shows scan startup/progress and loading placeholders instead of another approval prompt or an unverified zero balance; an interrupted scan offers a retry. On native mobile, local Core and missing remote RPC configuration require setup before approval; Testnet4 has no Groot managed access. The dialog states this limitation and opens the remote node connection form. Declining opens the Bitcoin Core connection dialog directly. Partial observations do not block an explicitly targeted genesis retry (ADRs 0084/0085).

Retained mobile compatibility screens use the earlier presentation; the newer navigation, overview and enrollment design stays on the mobile branch. They must distinguish committed verified balance from unavailable/stale history, preserve saved payments independently of new-spend availability, and keep receive allocation on desktop for paired/watch-only wallets. These retained flows are not a public mobile release claim.

Settings owns authenticated birthday, recovery gap and full-rescan controls. A birthday must precede possible wallet activity and cannot exceed the verified tip. Gaps remain 20–1,000 and cannot be reduced below already revealed receive/change runs. A pruned node must retain required history; errors show the native retention facts and a retry. Progress reaches 100% only after pending transactions and the atomic result are reconciled. Lock/restart can reattach to saved progress; cancellation never presents discarded run progress as completed history.

- Core is the fee/broadcast/mempool authority. Local Core is loopback-only. Custom remote Core uses validated HTTPS; credentials never appear in URLs. Wrong chain/genesis, unavailable fees and missing permissions fail explicitly with no silent fallback.
- On macOS Testnet4, This Mac offers automatic local authentication using Core's standard cookie entirely in Rust (ADR 0125). The app PIN/passphrase still authorizes saving. Cookie content and file paths never enter the webview; each new client reads the current cookie. Custom data directories/ports use manual credentials. Existing saved choices remain unchanged until explicitly replaced. Mainnet, Signet, mobile and other desktop platforms retain their existing authentication restrictions.
- Managed Mainnet enrolls a per-wallet principal inside Rust, encrypts its password, and verifies Core/index agreement and matched full blocks. Its operator can associate public script history with the connection. Keys and labels are not sent. Returning to managed access is explicit, not a fallback.
- Experimental Tor RPC and Kyoto peer-to-peer discovery are retired. Legacy settings remain readable but cannot execute, be saved as a new choice or be copied into another wallet. Show an explicit reconnect state; replacing a connection is deliberate and authenticated, never a direct/Core fallback. Bitcoin Core basic-filter matching and `scanblocks` remain supported, including custom remote Mainnet sync.

The selected unlocked wallet syncs on a 35-second post-attempt cadence. Slow work coalesces. Explicit scans and exclusive actions pause it. Failed refreshes retain committed data with a durable retry state. Terminated-app push is unavailable.

## Receive and labels

Every revealed receive address atomically gets one to five non-empty permanent labels. Tab commits a label token in both Receive and unknown-source labeling. Label text can be reused to group activity; assignments and history cannot be edited or erased. Unknown-source initial labeling is available only for an eligible unlabeled external received output.

Allow concurrent payment requests. Only an unused awaiting-payment address may be discarded: remove it from presentation while continuing to monitor it. Confirmation shows the exact target and labels. Never reveal beyond the recoverable gap.

Full address/xpub views group four characters with a short final block; copy returns the exact unspaced value. Descriptor view/copy/QR/export presents one public receive/change multipath descriptor.

Hardware address verification is address-specific. Discovery candidates use amber **Select to identify**; selected-device unlock instructions remain distinct. Fresh full-account identity proof precedes device display, policy registration and signing. A failed connection/identity health check does not revoke or recolour the separate saved policy-import acknowledgement. Coldcard microSD/Virtual Disk import is explicitly acknowledged by the user; its timestamp says Import recorded rather than implying USB policy/address verification. Standard multisig must have policy/first-address verification on enough signers to intersect every signing quorum before receiving. Policy first-address detail uses the same comparison/derivation component as Receive for all devices.

BIP329 exports representable public labels/spendability deterministically. Import is bounded, additive and atomic: conflicts leave the wallet unchanged. Restored-wallet address ownership is derived in Rust across receive indexes 0–9,999 plus indexed ownership, but an import that would exceed Groot's supported recovery gap is rejected atomically. Matching xpub records report matched signer keys and preserve current editable signer names. Labels are not a seed/descriptor backup or live synchronization protocol.

## Send, coins and activity

Use integer satoshis and positive validated sat/vB rates. Economy/Standard/Priority come from the exact configured Core backend. Preserve each available target when another target has insufficient data; missing targets stay unavailable and cannot be selected. Never substitute a longer-target rate for a missing shorter-target estimate. A validated custom rate remains possible. Regtest alone has a deterministic fee policy.

Coin selection offers automatic strategies or exact eligible inputs. Frozen coins never enter either path. Review explains amounts, fees, change and source linkage from the actual unsigned PSBT. Self-transfers show Rust-proven **Consolidating** totals and a fee-only wallet debit; labels do not prove ownership.

Proposals and collected signatures persist across restart. Leaving signing preserves the proposal; discarding requires confirmation. Each imported partial signature must cryptographically verify against the unchanged proposal. Final authorization rechecks wallet/session identity, canonical prevouts, outputs and policy before broadcast. A successful broadcast remains success if later sync fails; show the pending refresh separately. If local recording fails after Core accepts it, retain the accepted transaction ID with a durable warning, no fabricated snapshot, and no invitation to resend. Sync reconciles the exact saved proposal with canonical wallet history; the pending-result screen directs the user to sync instead of resending (ADR 0090).

Resuming a saved proposal shows the fee from its persisted PSBT review. Live estimates belong to new payment preparation. Overview loads verified local history separately from optional details and labels an actual node admission check explicitly. These responsiveness changes have no BIP or storage-format impact.

RBF is available only for a payment Groot reviewed and recorded as broadcast in this wallet, and preserves its intended recipient amount; CPFP spends an eligible wallet output. An unconfirmed transaction learned only from a node cannot be RBF-signed. Failed or stale quotes block signing. Before final submission verify the original is still in the configured mempool. A confirmed original leaves the saved proposal read-only with explicit discard; never erase the confirmed payment. Separate RPC checks and submission are not atomic.

Mainnet payments have no rollout amount ceiling (ADR 0099). Positive amounts, Bitcoin supply bounds and the single-recipient rule remain enforced. The final-PSBT **100,000-sat fee limit** still applies, including acceleration. Policy errors explain the actual rejection in EN/FR/ES. Sparse estimates are capped, not extrapolated without bound.

Activity paginates committed history and retains it on failed later reads. Reuse counts canonical external outputs, including spent receipts; replaced/evicted transaction versions do not create phantom receipts. Preserve original history and labels. Receipt/first-confirmation notification markers persist atomically and are acknowledged idempotently for the current wallet/session.

## Delete and local utilities

Deletion requires the selected wallet credential, exact DELETE, and backup acknowledgement. Software additionally requires separately backed-up passphrase acknowledgement. An empty unverified software wallet may be deleted; a funded one requires a successful native backup test. Multisig retains its public-descriptor recovery test. Run deletion on a worker, preserve other profiles and provide durable errors. This is file removal, not secure flash erasure.

Appearance/language/discreet/zoom preferences stay local. EN/FR/ES translate product copy, never user/protocol data. Discreet mode hides wallet data and optional actions, not underlying history. Public build version/commit is visible and explicitly copyable.

App logs contain allowlisted lifecycle/outcome codes and safe scalar context, never credentials, keys, descriptors, PSBTs, full identifiers, endpoints, names, labels or amounts. Logs are optional diagnostics, not the wallet ledger. Copy/export and explorer opening are explicit; explorer access discloses the privacy tradeoff.

Camera scanning requires an explicit user action and system permission, uses local QR decoding without audio, and releases capture on completion or closure. Failure explains denial, camera contention or unavailable capture, with retry and manual/file alternatives.

## App releases

On the first opening of each new exact version, show dismissible baked-in EN/FR/ES notes offline. Dismissal is an app preference, independent of wallet identity. Updates offers a manual GitHub check and an explicit once-daily opt-in; explain IP/app-version disclosure before enabling it. Settings places a small text Updates action beside the build identity. The side-menu text action appears only for a detected newer stable release. Newer stable releases expose a small corner action without covering wallet modals, toasts or mobile navigation.

Rust selects exact repository/platform assets and verifies the signed Ed25519 manifest and streamed installer digest before offering Reveal installer. No automatic replacement or wallet migration. The production public verification key is source-pinned; missing or invalid signatures fail closed. Offline, no-update, failure, retry, loading and cancellation remain visible. See [update procedure](release-update-rollback.md).

## Exclusions

No cloud backup, editable permanent labels, Lightning, address book, arbitrary policy editor, terminated-app push or Payjoin sessions. Public platform support and future policy/services require the [roadmap](roadmap.md) gates. The Apache-2.0 core must remain recoverable and usable without paid services.

On iOS, Groot credentials authorize key access without repeated iOS passcode prompts (ADR 0097). Existing protected keys may need one final device approval when first accessed; encrypted wallet files and original Keychain entries remain intact.

## Retained Miniscript track

Partner and Family continuity are fixed native-SegWit templates under ADRs 0050/0100. Internal test-network setup exposes their fixed roles. Primary proposals select a lock-free BDK path; delayed proposals explicitly select a named path and show its required signers, block delay and remaining blocks. Availability is per coin and rechecked from current native state before signature import and finalization. Family assistance requires one parent and one child-assistance signer; it must never be presented as a flat 2-of-4 rule.

Coins is the everyday source for Continuity timing. Expanding a coin shows every verified spending path, its named signer groups and fingerprints, its state, and its exact earliest eligible inclusion block. A relative lock starts when that individual coin confirms, so coins received at different times have different timelines. A path does not expire when a later path becomes available: the primary path and all earlier matured paths remain available unless current chain state, a reorganization, frozen status or another native authorization check blocks the action. Unconfirmed coins say the wait starts after confirmation. Stale chain state hides any claim that a delayed path is ready until sync refreshes it. Groot JSON recovery inspection shows the same exact named paths and role groups; it must not flatten a Partner or Family policy into a misleading threshold over every key in the backup.

Calendar times are explicitly estimates derived for display from the last recent verified chain observation and the remaining block count. They never participate in authorization. Regtest shows no calendar estimate because blocks are mined manually. The exact block target and remaining-block count are the durable facts. Continuity may recommend renewal at 26,280 confirmations; renewal is optional, uses the primary signers, creates an onchain self-transfer to a fresh owned output, and restarts every relative wait only after the new output confirms.

Renewal uses primary signers and sends to a fresh owned output before or after delayed maturity. Mainnet creation, direct USB Miniscript and phone enrollment into these templates remain blocked. Firmware capability alone is insufficient: Ledger, Jade/Jade Plus, BitBox02 and BitBox02 Nova are candidate families only; no direct USB Miniscript workflow is certified. Coldcard and Trezor are unsupported for delayed policies through the current integration. Phone pairing remains standard multisig only. Offline PSBT exchange requires exact descriptor/model/firmware/transport verification. Physical acceptance and independent review remain requirements before expanding these previews. The per-coin view adds transient verified DTOs only; existing backups, drafts, descriptors, wallets and proposal tables remain compatible without migration.
