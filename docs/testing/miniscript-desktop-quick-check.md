# Minimal desktop Miniscript check

Use the exact accepted Mac test build, disposable Testnet4 keys and tiny test amounts.

1. In Settings choose **Testnet4 → This Mac → Automatic (this Mac)**. Enter your app PIN and **Save & test**. Require Connected and a synced node.
2. Create a genuinely new, never-funded **Partner** test wallet. This local node is pruned: before funding, set **Settings → Full wallet rescan → Wallet birthday block** to its known current creation block, then **Save & rescan**. Save its public backup and check that recovery derives the same first receive address.
3. Receive a tiny amount. Expand it in **Coins**: the signer roles and block countdowns must be clear; unavailable delayed paths must stay blocked.
4. Make a primary-path payment using **offline PSBT**. Check recipient, amount, fee and change; reject once, retry, sign/import and broadcast. Restart and confirm the payment/history remain.
5. Repeat with **Family**. Its assistance path must show **one parent plus one child-assistance signer**, not any two keys.

For an existing/restored wallet, keep its true birthday; older history needs an archival node. Do not wait months for delayed paths: exact maturity/reorg cases belong to the automated Core suite. Phone pairing and direct USB Miniscript are not part of this test. Stop on any address, policy, signer, amount or fee mismatch.
