# User flows

Current desktop state transitions and retained mobile compatibility paths. New phone enrollment/layout work is deferred under ADR 0124; it is preserved on `codex/mobile-pairing`. The [5.3 mobile plan](mobile-5.3-plan.md) owns mobile candidate flows; historical internal iOS Testnet4 key/QR flows remain a separate preview, and fresh enrollment is blocked in this desktop candidate. Mobile USB signing, mobile multisig broadcast and other mobile platforms/networks remain blocked. [Product behavior](product-spec.md) owns policy; [design system](design-system.md) owns presentation; [status](implementation-status.md) owns availability. Do not append historical overrides here.

ADR 0093 requires phone software create/restore and desktop-led multisig phone pairing/recovery/signing as distinct mobile flows. They are recorded in the historical RC2 candidate; this desktop candidate preserves existing-wallet compatibility and defers fresh enrollment. Complete physical acceptance remains pending. QR shares public policy and PSBTs, never private keys; the [RC2 record](testing/5.3.0-rc2-mobile-keys.md) records what is actually verified.

## Create and restore

| Flow             | Transition                                                                                                                                 | Failure/cancel                                                                                       |
| ---------------- | ------------------------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------- |
| Software create  | Add wallet → native privacy gate → 24 words → verify now/later → name + confirmed passphrase + backup acknowledgement → fingerprint → open | Entropy/credential/storage errors create no partial wallet; deferred verification remains visible    |
| Software restore | Recover → name/passphrase → native word entry → exact descriptor reconstruction → open                                                     | Wrong credential does not select another wallet; cancellation retains no words                       |
| Hardware add     | Public file/text/QR or selected device → network/origin validation → full account proof → fingerprint comparison → name + app PIN → open   | Private/ambiguous/mismatched data fail closed; reconnect requires fresh selection                    |
| Multisig create  | Standard policy → name/threshold → independent public signers → policy/first-address proof → backup/recovery drill → app PIN → open        | Draft persists public state only; Recovery and Assisted recovery cards are disabled with Coming soon |
| Multisig restore | Select BSMS/JSON/descriptor → parse actual policy/signers → derive/compare first address → app PIN → open                                  | Never substitute default 2-of-3/2-of-4 for the imported model; PDF is not importable                 |

No creation form copies another wallet's network setup. Timelocked restoration is not what **restore a backup** means.

## Open, sync and configure

`unlock selected wallet → paint committed state → history consent if needed → approve genesis scan OR open Bitcoin Core connection directly`

Consent names managed-service privacy. Approval pauses automatic sync, persists the selected wallet's genesis settings and starts the scan. Error returns a durable standard notice with retry; targeted genesis retry remains possible after partial observations. Decline does not silently choose a network.

`Settings → Bitcoin Core connection → Groot managed / local / custom remote → validate exact network/genesis → protect per-wallet settings → scan`

Settings reuse is a separate explicit source-wallet action; its source must be unlocked. Copy connection/sync preferences only. Mainnet managed renewal is explicit. Retired Tor/Kyoto settings remain visible as unsupported; replacing them with a supported Core setting is explicit and authenticated, never a silent fallback.

On macOS Testnet4: This Mac → Automatic (this Mac) → wallet PIN/passphrase → Save & test. Rust reads the standard local Core cookie and verifies the chain/genesis before saving. Missing/unsafe cookies produce an inline error and retry; username/password is the explicit alternative for a custom setup. Opening preserves saved manual settings. Changing mode and dispatching a request clears temporary credentials; stale results cannot update another wallet's form.

`Settings → birthday/gap draft → credential → save → full scan → atomic completion OR cancel/failure`

Show retained-history facts for pruned nodes. Keep old committed state distinct from current progress. Resume after lock/restart when possible; cancelled run progress is discarded. Normal automatic sync is selected-wallet, single-flight and 35-second post-attempt. Explicit activity/actions pause it; unavailable refresh keeps existing data with retry.

`global Settings → Bitcoin network → warning/confirmation → process restart → isolated selected-network profiles`

Global appearance/network/build identity stays available while locked or without a wallet. Wallet node settings and protected data require unlock.

## Receive

`New receive address → up to five label tokens → native atomic reveal → QR/copy → optional hardware verification/address details → payment observed`

Tab commits a label in the shared editor. Labels are permanent; text may be reused. Policy-verification failure uses WarningNotice plus the blue outlined Open Policy action. Verify the required signers, return, then generate.

`address/policy verification → passive device scan → explicitly select candidate → fresh account proof → device display → exact address comparison → optional Address details`

All devices use the same comparison and derivation rows. **Select to identify** is amber and never claims membership. A selected device may need unlock; fresh proof precedes display. Historical evidence is dated and not live readiness. Trezor PIN/reconnect and BitBox retry remain model-specific. Unsupported delayed-policy USB actions stay unavailable.

`unused awaiting request → discard exact address/labels → confirm → retire from presentation, continue monitoring`

`eligible unlabeled multisig received output → Add first permanent label → shared token editor → native ownership/eligibility → one atomic assignment`

## Send and acceleration

`recipient or parsed QR → amount/labels → eligible coins + fee → native persisted PSBT → authoritative review → software credential OR verified hardware/file signatures → final validation → broadcast → durable result`

Final approval shows the complete destination for comparison in normal mode, plus the native-reviewed amount, fee and total. Discreet mode keeps the destination hidden until explicit reveal. CPFP names its additional fee in review, authorization and result; it does not describe a fee-paying action as a zero-cost send.

Recipient/label intent is persisted to the explicitly targeted wallet before advancing to amount. While saving, the intent fields and duplicate submission are disabled. Failure keeps the same intent with an inline result and toast; retry remains available. Draft reads/clears also carry the captured UUID and native queued context. Discard in flight suppresses teardown autosave, and stale route/wallet results never navigate or announce success.

Unknown required payment parameters and unsupported Payjoin requests fail without conventional-payment fallback. Frozen coins remain ineligible. Hardware approval and imported signatures cannot replace the transaction or its intended outputs.

`pending payment → RBF/CPFP native quote → added cost → optional fee detail → reviewed persisted proposal → normal signing/broadcast`

Invalid/stale quotes disable continuation. Confirmed originals make saved proposals read-only; explicit discard preserves the payment. Final submission rechecks the configured node's original mempool state. Reopen resumes a proposal and collected signatures; navigation preserves it, destructive discard asks confirmation.

Camera QR import starts with **Allow camera**. Denied, busy and unavailable capture have distinct localized errors and an in-place retry. Closing releases capture, including permission granted after closure. Payment entry and PSBT file import remain available when capture fails.

## Coins, activity and notifications

`Coins → inspect provenance/reuse → select or confirm freeze/unfreeze → native eligibility state`

Sorting never changes policy/history. Reuse describes canonical external outputs, not duplicate replaced versions. Privacy warnings explain linked sources without inventing ownership.

`Activity → committed page → search/sort → next page OR retain rows with retry`

Receipt, broadcast and first-confirmation results update durable state. Notifications are wallet/session-bound, persisted and acknowledged idempotently; switching/locking invalidates stale frontend delivery. No terminated-app push.

## Backup, labels, PIN and deletion

| Action         | Transition                                                                                        | Guard                                                                                                              |
| -------------- | ------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------ |
| Public backup  | PIN → prepare BSMS/JSON → copy/save or printable PDF → first-address drill                        | Export reveals activity, cannot spend; changing format does not repeat PIN; clear memory on exit                   |
| Labels         | Settings → privacy warning → native JSONL picker → atomic import/export → inline result + toast   | Foreign/conflicting data changes nothing; matched xpub records keep current signer names                           |
| Change app PIN | Hardware/multisig Settings → current/new/confirm → rotation → lock → new PIN unlock               | Software passphrase cannot change; failures clear fields; interrupted writes roll back before authentication       |
| Delete         | Settings → credential → DELETE → spaced backup acknowledgement(s) → removal → next wallet/welcome | Funded software needs verified backup; software requires separate passphrase backup; multisig needs recovery drill |
| App logs       | Settings → immediate skeleton → sanitized records → filter/copy/export                            | No identifiers, labels, values, credentials or arbitrary backend messages                                          |

Delete and PIN work run off the native UI thread. Error/loading/cancel/retry remain explicit; no toast is the sole result.

## Release notes and updates

`first exact version open → localized offline notes → dismiss → exact-version app preference`

Settings exposes Updates beside build identity; the side menu exposes it only after detecting a newer stable release.

`Updates → manual check OR daily opt-in → newer stable offer / no update / offline / rate limit → signed-manifest verification → bounded installer download → digest verification → reveal → explicit user installation`

Closing in-flight work cancels it; failed/cancelled stages are removed. Missing owner trust key disables preparation with an inline reason. Wallet dialogs take precedence; corner actions and release toasts do not overlap them.

## Accepted payment with local recording pending

After Core accepts a payment, local storage failure keeps the accepted transaction ID visible with an inline warning and success notification. Do not offer another payment from that result. Sync repairs the existing saved proposal from exact canonical transaction identity; a missing snapshot is never replaced by an invented balance. Later refresh failure after a committed broadcast remains a separate pending-refresh state (ADR 0090).

Separate mobile setup (`/mobile/pair`, `/mobile/recover`, `/mobile/watch`) remains reachable when an existing selected wallet is locked, including direct startup and Add another wallet. These routes pause selected-wallet session redirects and background sync; they never unlock that wallet. Phone-key creation/recovery still requires its own native backup and credential/device authorization. Background locking and authenticated wallet/signing routes remain protected.

With a phone key saved, switch apps or restart Groot while desktop verifies its other signers. Switching apps returns to the pairing screen after lock. After restart, choose **Resume pairing** on Welcome or Unlock. Enter the pairing PIN and continue from the saved step. If a final QR scan was interrupted, scan it again. A QR for a different pending session cannot advance the current pairing.

The desktop candidate retains the earlier mobile presentation and existing signing/recovery callbacks. Shared guards still reject obsolete sync/scan/signing replies, clear backup credentials and preserve saved payments. New overview/navigation refinements remain on the mobile branch; desktop verified-balance and first-sync behavior remain unchanged.

Existing staged phone key → fresh pairing PIN → native recovery-word sheet → record/verify words or cancel → unchanged staged key, no wallet creation. The action loads only the selected saved session; it does not require a registered profile or reconstruct a lost desktop session. No token or mnemonic crosses the webview boundary.

Existing phone staging keeps its original backup-verification marker, PIN-protected key and public policy. Resume accepts only the saved state and cannot create or replace a key. Native fresh phone acceptance is unsupported in this candidate. Previously saved keys and completed wallets retain their recovery/verification paths; no state is silently discarded or declared verified.

After a QR is completely verified, release its camera stream and replace the preview with a compact success result before credential entry. Native mobile content scrolls between the fixed safe header and bottom controls, never beneath them. Keep setup copy brief; phone signer connections are QR. iOS uses Groot credentials without repeated platform prompts; an old key may need one final platform approval (ADR 0097).

The earlier mobile shell/navigation presentation is retained. Safe-area and keyboard clearance, existing touch targets and durable errors still apply; the newer floating bar and compact overview design are deferred with mobile development.

Watch-only QR import retains an explicit Back to wallet action when mobile branding is hidden; leaving before camera permission resolves releases the eventual stream.

Coldcard receive and policy-address checks report a missing device policy with instructions to save and import the existing policy file. They do not record address verification on this error. Other device, cancellation and transport errors retain their existing classification.

Recipient fields disable OS capitalization, autocorrection and spellcheck so the system does not alter Bitcoin address text. Native network and checksum validation remains authoritative.

Spend policy failures explain the specific reason inline and in the existing toast, including the 100,000-sat Mainnet fee limit and how to retry. Mainnet payment amounts have no rollout ceiling; standard PSBT review and authorization remain required (ADR 0099).

## Fixed continuity rehearsal

On test networks, choose Partner or Family → assign the fixed public signer roles → verify descriptor/first address → preserve the public backup → open the wallet. Mainnet creation is blocked. Phone pairing and direct USB Miniscript are not offered for these policies.

Coins → choose a confirmed policy coin → choose an available named delayed path → recipient, labels and fee → review the actual PSBT and required roles → export/import partial signatures → finalize and broadcast after fresh native checks. Unavailable paths show the remaining blocks; a reorg, frozen input, stale chain state or missing role blocks progress with an inline error. Restart preserves the selected path through the transaction's exact CSV sequence. Renewal uses primary signatures and a fresh owned output; it is available before the delayed paths mature.

## Failure and retry behavior

Hardware health checks do not replace saved policy/first-address evidence. Coldcard file import is an acknowledgement, dated **Import recorded**. Connection, account-read and policy errors stay visible after a dialog closes; retry clears only the obsolete error. Use WarningNotice with the existing actions and error classification.

Partial Core fee responses enable only available targets. Missing estimates stay unavailable; a validated custom rate remains possible. Invalid or stale rates/quotes block preparation. Mobile errors retain scroll clearance above fixed navigation.

Phone reset and teardown invalidate pending decode, review and signing replies. Clear the PIN immediately after dispatch. Signing does not broadcast; an intentionally dismissed result can be reviewed again from the same desktop proposal.

Settings actions own independent request lifetimes. A read retry must not invalidate another same-wallet action. PIN-change success/failure after navigation stays quiet; native completion remains authoritative and the next session read reflects it. Clear credential fields after dispatch, on failure and on teardown.
