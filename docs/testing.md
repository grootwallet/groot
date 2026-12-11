# Testing

[The maintainer harness](agent-harness.md) owns exact commands, pinned tools, CI inventory and release procedures. This page owns what each layer must prove.

| Layer                  | Required evidence                                                                                                                                                    |
| ---------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Frontend units         | Pure policy, public DTO/value snapshots, operation lifetimes, argument forwarding and typed failures                                                                 |
| Rust units/integration | Native authorization, actual PSBT/prevout/path checks, bounds, selection/session ABA, cancellation, persistence and write-fault recovery                             |
| Isolated real Core     | Funded standard and Continuity transactions, exact maturity/reorg/renewal/restoration, broadcast and chain recovery                                                  |
| Browser acceptance     | Real routes with synthetic fixtures: happy flow, loading, validation, offline/failure/retry, cancellation, stale wallet replies, accessible keyboard/layout behavior |
| Physical acceptance    | Exact package, OS, model/firmware/transport, trusted display, USB/camera, native secret UI, background/lock and recovery                                             |
| Release checks         | Clean/reproduced source, provenance/SBOM, signatures, package verification, upgrade/rollback and exact external authorization                                        |

## Required controls

- Wrong credentials, cancellation, restart and failed writes preserve the original and other wallets. A draft read/save/clear binds its explicit target and initiating native context; queue, selection ABA and lock races must not cross profiles.
- Receive addresses and permanent labels commit atomically; unused-only discard never stops monitoring.
- Send/replacement/CPFP review comes from the actual persisted PSBT. Recheck canonical inputs/change/signatures, eligibility, exact revision and confirmation races before finalization/broadcast. Accepted broadcast survives later local-recording failure.
- Compile Mainnet policy and retain former-ceiling boundary cases, Bitcoin supply bounds, fee protection and specific translated failures (ADR 0099).
- Sync verifies network/genesis, consent, bounded data, complete-history availability, cancellation, reorg, restart and atomic completion. Streamed bodies require expected hash/parent, Merkle root, no duplicate transaction IDs, activation-aware witness commitment, weight bound and final active-target verification. Stripped-witness and duplicate-body responses must fail before wallet persistence. This is body integrity, not independent full consensus validation.
- UI has durable inline results plus toast, loading/empty/offline/retry states, EN/FR/ES, both themes, 1180×780 and 390×844, and keyboard/safe-bottom spacing.
- Harnesses reject missing/skipped aggregate jobs, incomplete shard inventory, mixed approval failures and weakened coverage. Source/release boundary tests remain meaningful controls.

Use the lowest layer that proves the invariant. Share fixture builders, not mutable global state. Tests using Dummy or virtual signers do not prove native IPC, persistence, Bitcoin truth, device compatibility or release readiness. Preserve complete failures and source identities; never carry a pass forward because the version string stayed the same.

## Human acceptance and performance

Start with the [minimal desktop Miniscript check](testing/miniscript-desktop-quick-check.md), [local Testnet4 Mac setup](testing/testnet4-local-mac.md), [manual Regtest plan](manual-regtest-test-plan.md) and [hardware matrix](hardware-certification.md). [Continuity readiness](continuity-v1-test-plan.md) owns the detailed maturity/role/reorg controls.

[The phone/Miniscript checklist](testing/post-5.3-phone-miniscript-human.md) separates current completed-pair compatibility from fresh pairing on codex/mobile-pairing. A missing staged key is a pending compatibility case, not permission to generate one in this desktop candidate. Long delays require isolated Regtest; camera/keychain/background and signer acceptance remain physical work.

Native timing uses five warmups, 100 observations, release mode and exact source/executable receipts where specified by the harness. Measure admission, native result and rendered wallet-data readiness separately; controlled lock sleep is not real contended IPC. Launch only an owned disposable Regtest profile under the existing native temporary-root gate; never repurpose HOME, open the user's saved profile or stop an unrelated app. Worst-valid wallet/parser work and mobile memory are separate from small-fixture timings.

Historical campaign details are indexed in [history](history.md). Keep screenshots, timing data, SBOMs and coverage output outside the tracked tree.
