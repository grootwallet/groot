# User flows

These are the supported desktop transitions and retained phone compatibility paths. [Product behavior](product-spec.md) owns policy, [implementation status](implementation-status.md) owns availability, and [design system](design-system.md) owns presentation. Fresh phone enrollment and new mobile layout remain on `codex/mobile-pairing` under [ADR 0124](adr/0124-desktop-candidate-and-retired-network-options.md). Mobile USB signing, multisig broadcast and other mobile platforms/networks remain blocked. The [mobile plan](mobile-5.3-plan.md) and [RC2 record](testing/5.3.0-rc2-mobile-keys.md) retain deferred and historical phone evidence.

## Create and restore

| Flow             | Transition                                                                                                                           | Failure or cancellation                                                                                  |
| ---------------- | ------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------- |
| Software create  | Add wallet → privacy gate → 24 words → verify now/later → name, passphrase and backup acknowledgement → fingerprint → open           | Entropy, credential or storage failure creates no partial wallet; deferred verification remains visible. |
| Software restore | Recover → name/passphrase → native word entry → exact descriptor reconstruction → open                                               | Wrong credential never selects another wallet; cancellation retains no words.                            |
| Hardware add     | Public import or selected device → network/origin validation → full account proof → fingerprint comparison → name and app PIN → open | Private, ambiguous or mismatched input fails closed; reconnect requires fresh selection.                 |
| Multisig create  | Policy → name/threshold → independent public signers → policy/first-address proof → backup/recovery drill → app PIN → open           | Draft contains public state only; unavailable Recovery and Assisted recovery choices remain disabled.    |
| Multisig restore | BSMS/JSON/descriptor → parse actual policy/signers → derive and compare first address → app PIN → open                               | Never substitute a default policy for the import; PDF is not an import format.                           |

Creating a wallet never copies another wallet's node setup. Timelocked wallet recovery is distinct from restoring a backup.

## Open, sync and configure

`unlock selected wallet → show committed state → history consent if needed → approve genesis scan or configure Bitcoin Core`

Consent explains managed-service privacy. Approval saves the selected wallet's settings and starts scanning; errors have a durable retry. Decline never selects a network silently. A partial scan can be retried without inventing verified history.

`Settings → Bitcoin Core → managed, This Mac or custom remote → verify network and genesis → protect per-wallet settings → scan`

Reusing another wallet's node settings is an explicit, authenticated action that copies connection and sync preferences only. Retired Tor/Kyoto choices remain visible as unsupported until explicit authenticated replacement. On macOS Testnet4, **This Mac → Automatic (this Mac) → wallet credential → Save & test** reads the standard local Core cookie. A missing or unsafe cookie gives an inline error and retry; username/password remains available for a custom setup. Saved manual settings survive reopening. Dismissing or changing mode clears temporary credentials; late results cannot update another wallet.

`birthday/gap draft → credential → save → full scan → atomic completion or cancel/failure`

Show retained-history limits for pruned nodes, and distinguish committed history from progress. Resume where supported after lock/restart; cancellation discards unfinished progress. Unavailable refresh retains committed data and offers retry.

`global Settings → network warning/confirmation → restart → isolated profiles for that network`

Global appearance, network and build identity remain available while locked. Wallet node settings and protected data require unlock.

## Receive

`New address → up to five label tokens → atomic reveal → QR/copy → optional device proof/details → payment observed`

Tab commits a label token. Labels are permanent and their normalized text may be reused. Policy failure gives a durable warning and **Open Policy**; verify the required signers before returning to generate. Device verification requires explicit candidate selection, fresh account proof, device display and exact address comparison. Passive discovery and dated evidence never claim live membership. Model-specific unlock/retry remains available; unsupported delayed-policy USB actions stay blocked.

Only an unused awaiting-payment address can be discarded: confirm the exact address and labels, retire it from presentation, and keep monitoring it. An eligible unlabeled multisig received output may receive its first permanent label through native ownership and eligibility checks in one atomic assignment.

## Send and acceleration

`recipient/QR → amount and labels → eligible coins and fee → persisted PSBT → native review → credential or verified signatures → final validation → broadcast → durable result`

Normal review shows the complete destination and native-reviewed amount, fee and total; discreet mode hides the destination until explicit reveal. CPFP shows its additional fee through review, authorization and result. Unknown required payment parameters and unsupported Payjoin fail without ordinary-payment fallback. Frozen coins are ineligible; hardware or imported signatures cannot change reviewed outputs.

Save recipient and label intent to the explicitly selected wallet before advancing. Disable intent fields and duplicate submission while saving. Failure retains intent with inline error and retry. Reads and clears target that wallet; an in-flight discard must not trigger a teardown save. A late result from an abandoned route or wallet cannot navigate or report success.

`pending payment → native RBF/CPFP quote → added cost → persisted proposal review → signing and broadcast`

Invalid or stale quotes block continuation. RBF requires the exact original payment recorded by Groot; node-only history cannot authorize a replacement. Saved proposals without that proof cannot be exported or signed. A confirmed original makes its saved acceleration read-only; discard preserves the original payment. Final submission rechecks the configured node's mempool state. Reopen restores the proposal and collected signatures; destructive discard asks confirmation.

QR capture begins on **Allow camera**. Denied, busy and unavailable errors remain distinct and retryable. Closing releases capture even if permission arrives late; typed payment and PSBT import remain usable.

## Coins, activity and notifications

`Coins → inspect provenance/reuse → confirm freeze/unfreeze → native eligibility state`

Sorting changes neither policy nor history. Reuse refers to canonical external outputs, and privacy warnings explain linked sources without inventing ownership.

`Activity → committed page → search/sort → next page or retained rows with retry`

Receipt, broadcast and first confirmation update durable state. Notifications are wallet/session-bound, persistent and idempotently acknowledged; switch or lock invalidates stale delivery. There is no terminated-app push.

## Backup, labels, PIN and deletion

| Action         | Transition                                                                      | Guard                                                                                                             |
| -------------- | ------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------- |
| Public backup  | PIN → BSMS/JSON copy/save or printable PDF → first-address drill                | Export reveals activity but cannot spend; changing format does not repeat PIN; clear transient data on exit.      |
| Labels         | Privacy warning → native JSONL picker → atomic import/export → inline result    | Foreign/conflicting data changes nothing; matched xpub records keep signer names.                                 |
| Change app PIN | Current/new/confirm → rotate → lock → new-PIN unlock                            | Software passphrase cannot change; failure clears fields; interrupted writes roll back.                           |
| Delete         | Credential → DELETE → backup acknowledgement(s) → removal → next wallet/welcome | Funded software requires verified backup; software passphrase backup and multisig recovery drill remain separate. |
| App logs       | Skeleton → sanitized records → filter/copy/export                               | No identifiers, labels, values, credentials or arbitrary backend errors.                                          |

PIN and deletion work run off the UI thread. Loading, error, cancellation and retry have durable inline results, not only a toast.

## Releases and accepted payments

`first exact-version open → offline localized notes → dismiss → exact-version preference`

`Updates → manual check or daily opt-in → offer/no update/offline/rate limit → signed manifest → bounded download → digest verification → reveal → explicit installation`

Closing cancels in-flight work; failure removes partial output. A missing owner key disables preparation with an inline reason. Wallet dialogs take priority over update toasts and corner actions.

After Core accepts a payment, local recording failure keeps its txid visible with an inline warning and blocks another payment from that result. Sync repairs only the exact canonical saved proposal; a missing snapshot is not an invented balance. Later refresh failure is a separate state ([ADR 0090](adr/0090-preserve-accepted-broadcast-outcomes.md)).

## Retained phone compatibility

Existing phone setup routes remain reachable while another wallet is locked; they do not unlock it or start its background sync. Saved pairing resumes from its selected native session after app switching or restart, with pairing PIN and a repeated final QR if needed. Another session's QR cannot advance it.

`/mobile/pair`, `/mobile/recover` and `/mobile/watch` remain reachable from direct startup and **Add another wallet**; they bypass selected-wallet redirects and sync only, never authentication.

Fresh phone-key acceptance and new desktop invitation are blocked in this candidate. Existing staged keys and completed wallets retain backup, recovery, verification and signing compatibility; resume cannot create, replace or silently mark a key verified. Native recovery words and tokens remain outside the webview. Phone signing never broadcasts.

After a complete QR, release the camera and show a compact success result before credential entry. Watch-only QR import keeps an explicit Back to wallet action and releases late camera permission. The retained mobile layout keeps safe-area, keyboard and error clearance; the redesigned floating navigation remains deferred. See the [mobile plan](mobile-5.3-plan.md) for the separate track and [ADR 0097](adr/0097-groot-credential-ios-key-access.md) for the older-key platform prompt.

## Fixed Continuity rehearsal

On test networks: Partner/Family → assign fixed public signer roles → verify descriptor and first address → preserve public backup → open. Mainnet creation, phone pairing and direct USB Miniscript remain blocked for these policies.

Choose a confirmed policy coin → available named delayed path → recipient, labels and fee → actual-PSBT review and required roles → partial signatures → fresh native finalization/broadcast. Show remaining blocks when unavailable; reorg, frozen input, stale chain or missing role block progress with an inline reason. Restart preserves the path through its exact CSV sequence. Renewal uses primary signatures and a fresh owned output before delayed maturity.

## Failure and retry

Hardware health never replaces saved policy and first-address proof. Coldcard file import is dated **Import recorded**, not device verification. A missing Coldcard policy explains how to save and import the existing policy file without recording address verification. Connection, account and policy errors remain visible after closing a dialog; retry clears only the old error.

Partial Core fee replies enable only available targets. Missing quotes remain unavailable; a validated custom rate stays possible. Invalid or stale rates block preparation. Spend-policy failure explains the specific reason and retry, including the 100,000-sat Mainnet fee limit; Mainnet payment amounts have no rollout ceiling ([ADR 0099](adr/0099-remove-mainnet-rollout-amount-ceiling.md)). Recipient fields disable OS capitalization, correction and spelling so address text is not changed; native network/checksum checks remain authoritative.

Phone reset and teardown invalidate late decode, review and signing replies; clear PIN after dispatch. A dismissed signing result can be reviewed again from the same desktop proposal. Settings actions have separate request lifetimes: one read retry does not cancel another action, and late PIN-change feedback stays quiet after navigation while native completion remains authoritative. Clear credential fields after dispatch, failure and teardown.
