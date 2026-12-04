# ADR 0126: Operation-scoped reuse and bounded processing

Status: Accepted
Date: 2026-11-28

## Decision

The desktop maintenance candidate may remove repeated public work and build overhead while preserving the same wallet/parsing authority and acceptance requirements.

- The default-on app-runtime Cargo feature retains the complete application. Headless parser/fuzz builds compile the same production modules without GUI, hardware or app packaging hooks; they expose no alternate parser or application binary. Debug assertions, overflow checks, sanitizer instrumentation, input bounds and production feature/network checks retain their applicable gates.
- Verified public policy analysis may be reused only within one native operation, bound to immutable metadata and network. Bulk public read lookups belong to one committed snapshot. Neither is a global/persistent cache or reusable authorization: live PSBT, proposal, quorum, coin, chain, wallet/session and hardware identity checks remain fresh, especially across await boundaries.
- Core recovery fetches, checks, applies and releases one full block body at a time. Before application, require the expected block/parent hash, Merkle root, no duplicate transaction IDs within the block, BIP141 witness commitment and consensus weight bound. At and after SegWit activation on the selected network, a present commitment also requires the coinbase's 32-byte reserved witness value; earlier Mainnet/Testnet3 blocks retain their historical rules. The shared Core client checks fetched bodies for the BDK Emitter path, then the application step checks commitment presence using the verified height. Refresh and recovery recheck the active checkpoint after mempool work, with cancellation checked before atomic persistence. This authenticates returned bodies and bounds full-body retention; Bitcoin Core still owns full consensus and complete-history availability.
- Route-local Send helpers may own public-data dispatch, value snapshots and stale-result filtering. Native draft read/save/clear also bind the explicit wallet UUID and initiating selection/session before queued work reaches persistence. Renderer filtering never authorizes or cancels native mutation.

## Compatibility and acceptance

No descriptor, derivation, PSBT, backup, registry, credential, wallet database or payment-draft file format changes. There is no migration, new component, dependency-driven support claim, Mainnet expansion or mobile-pairing merge.

Require call-count/changed-context controls, exact DTO/filter/revision equivalence, malformed-body and cancellation/reorg/write-fault cases, queued wallet ABA/lock/isolation tests, default application/network compilation, the same parser corpus/limits and full combined validation. Performance and physical claims require their own measured exact-source evidence. Earlier passes and the five-minute CI aspiration do not approve this candidate or weaken release gates.
