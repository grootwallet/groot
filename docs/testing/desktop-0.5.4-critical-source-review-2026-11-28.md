# Desktop critical-source regression review — 28 November 2026

Refs #121 and #17. This records the scoped independent review for the internal development regression gate. It is not public source approval, package authorization, a merge decision or physical certification. The frozen public map and strict release stop remain unchanged.

## Evidence and limits

The selected desktop source derives from af6d4f1db247db95953bf6e6dda11cfa6fbdda0c. Independent reviews traced byte-exact postimages into callers and tests. The native pending-backup patch is 6211d534bd24319b1fae507ba41c3277700663c41804f6d85a9af0ca8b82541b. The final phone/UI/API patch is 49bcf6917bef4e028c5cab78574ac53683d5b0b90b92e22699418011dd3542bf; revision 03f50102ac6669e965a1d17bfe745adbe72db13ebfb15e6097b5db8b0c3748f3 changes only unit-test formatting, not reviewed application bytes. Historical pre-fix verdicts remain recorded. The subsequent test-only revision 413c34c2ab6a504a4c91bf1178e9316b8d36fb3f2cac0f694dab48480d4a3299 updates the seven confirmed menu/choice/semantic-link expectations in three E2E files; all 14 reviewed application postimages remain unchanged. It preserves PIN authorization, stale-result, secret-clearing and wallet-state assertions.

Review confirmed no new enrollment before entropy/writes; exact session/PIN/device binding for native-only backup; immutable legacy files and Core discovery; explicit reconnect without fallback; PSBT and selected-wallet authorization; and preserved mobile role/readiness, credential, stale-result and background-lock guards. The Overview opener again uses its guarded helper. Native recovery retains operation and metadata serialization through presentation. IPC returns only cancellation/verification booleans.

Seven recovery controls, 20 secure-store tests and focused browser/type/unit checks support these boundaries. Full browser, instrumented coverage, sanitizer campaigns, clean production measurements and final exact-commit evidence remain separate gates. Physical iOS/Keychain/hardware acceptance is not inferred.

## Exact internal-only postimages

Every source below belongs to the unchanged public critical-source inventory. This internal gate accepts only the reviewed digest according to its existing contract and grants no public authority.

| Source                                             | SHA-256                                                          |
| -------------------------------------------------- | ---------------------------------------------------------------- |
| src-tauri/Cargo.toml                               | 37af55618d2ff4bb40c878e116467fe37651d1540f40ac391edd5f11caca6969 |
| src-tauri/src/lib.rs                               | 91e921773be90cf46567cd19c6e263cedee373a89f27e5f34b1bc1248da0f527 |
| src-tauri/src/network.rs                           | 817f626a10ec1d40f89e4c30f5ed24d7567a779450921d046e94103a214bab35 |
| src-tauri/src/wallet.rs                            | 0fce91b3e08841f9a47ee7c83e4aac885cbefa7358685c7b62630df91436647b |
| src-tauri/src/wallet/error_translation.rs          | e917f105c83675ddb1b0e2b04f03e54b4e39b33c89a1c8b8f1622ae1b9f072e5 |
| src-tauri/src/wallet/multisig_proposal_commands.rs | c87b6a3c9f0f5b7eb9020db7f3cd4788abddc0b6c65f23db6cb46213ab4167ad |
| src-tauri/src/wallet/profile_commands.rs           | db94731d40976d39249881ce77e1a517fe4ab8b19f0d6d6762d07620188379a5 |
| src/lib/components/AppShell.svelte                 | b03ce6c36665cec4947e6871bc68c1965746998c170786535daf4f63296f8952 |
| src/routes/welcome/+page.svelte                    | ebc05850794164ed005d3abf35d9cb94baf99e2ae0da3958e39d000ce81a64d5 |
| src/routes/+page.svelte                            | d7b639e08e1dbb599355ddf9108abedb238aeb8d3a148a3f9995c4e64b0454fe |
| src/routes/settings/+page.svelte                   | 5a731e2b2890c2299be6ee6c032c1af4019a1e845f016f3bcbe0d34a5880d660 |
| src/routes/multisig/new/+page.svelte               | fe1e846822601e9380ba660819867a6570093acdc166bd4232ca56e4bb348327 |
| src-tauri/src/secure_store.rs                      | d694f758b83eff2b5686bd71cc8453c5404c4b9e296cb0ac7c6ea84f38ec04f6 |
| src/lib/wallet/tauri.ts                            | 12543d103e98989b840b5e120ad44c72e63f02f4756a6bf8af8a6763b79ddd36 |

Independent rationale and identity proofs are retained in the target-bound Codex Security collection under artifacts/desktop-054: critical-source-review-2026-11-28.json, reviewed-critical-digests-2026-11-28.json and final-phone-ui-api-identity-proof.json. Source changes require another exact review; values must not be regenerated automatically merely to pass a gate.
