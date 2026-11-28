# Local Testnet4 connection review — 28 November 2026

Refs #121 and #17. This is a scoped internal regression review of changes after desktop commit `aca42b29690203fd0f7af8cfa8d9b431720b733d`. It grants no public source approval, package authorization or merge authority. ADR 0125 defines the narrow macOS Testnet4 exception; the public source map remains frozen.

## Exact source and independent review

The four-file native patch has SHA-256 `e72dda0e28f11a0a3385e7f27c7f4fc06d5077668569e4fb8014060c34729cd1`. The eight-file frontend patch has SHA-256 `ac891a66bc500c62fa9772f10b0390ab30e15e0f592078c9cc51802de640194d`. An independent reviewer verified the C3 preimages, reconstructed each patch postimage and checked the manifest digests against the frozen files. No remaining source revision was requested for these versions.

The separate two-file source-test update has SHA-256 `e597b12c0dfac0f2df43f1e0df4c08df9dd42c49034045cf866a499a17ff7206`. Full validation exposed three assertions tied to the former guard name and redundant viewport height. Their replacements retain cancellation ordering and fixed-inset containment, add initiating-context and pre-write checks, and leave the reviewed runtime postimages unchanged. The initial failures remain in the evidence record; final full runs must establish the corrected result.

Review traced Settings through WalletPort, candidate/configured RPC clients, fresh wallet credential verification, initiating wallet/session guards, exact chain/genesis checks and persistence. Cookie access is limited to macOS desktop Testnet4 LocalCore at port 48332 before filesystem access, using held no-follow directory descriptors and a bounded private-file read. Credentials stay native and are reread per new client. Unsaved profiles retain manual native defaults; existing saved manual settings remain unchanged until explicit selection. Cookie configuration commits before obsolete encrypted-password cleanup. No persisted format, dependency, permission or BIP changes are introduced.

The first native draft's parent-directory replacement race was closed before its frozen review. Frontend revision 1 incorrectly restricted configurable Regtest Cookie URLs; revision 2 restores that supported control and tests it. Revision 3 makes the dialog description accurate for automatic authentication without changing manual-connection copy or behavior. Superseded artifacts remain historical evidence. The shared Modal change removes its redundant desktop viewport height while retaining fixed insets, focus handling, scrolling and mobile rules. Both normal and fixed-viewport callers have focused geometry controls, including desktop zoom.

## Internal-only critical postimages

These three existing critical-source entries may use the reviewed internal digests below. This changes no public pin and does not authorize other bytes.

| Source                                   | SHA-256                                                          |
| ---------------------------------------- | ---------------------------------------------------------------- |
| src-tauri/src/wallet.rs                  | 556b52409e10b0096d7910bf9a9c3d32c666392f9fc1e1a64fca7e2a246f5d59 |
| src-tauri/src/wallet/profile_commands.rs | 358edde72c78facda3b6fe0b0cb69f8b21a7a60fe97d57e1719edf026ddac19d |
| src/routes/settings/+page.svelte         | 50c2d38154bbeb9d12fc9edea249d1d15be5c1d961116f15bf6a5dbb80916249 |

## Evidence and remaining acceptance

Frozen-source native tests cover unsupported network/platform/endpoint rejection, unsafe/malformed/missing files, anchored directory replacement, cookie rotation, transport timeout, wrong chain/genesis without writes, queued wallet switch/ABA/lock and failed-save preservation. Frontend controls cover saved manual settings, Regtest custom ports, mode/dispatch secret clearing, fresh-credential retry, stale dismissal, other platforms and dialog geometry. Exact logs, the final risk assessment and subsequent CI results belong to the target-bound evidence collection; test existence alone is not a passing-run claim.

Read-only checks confirmed this Mac's already-running, synced Testnet4 node accepts its standard private cookie. This is node evidence, not proof that an installed Groot build contains the change. Final exact-head checks and external full-commit acceptance are required before an installable handoff. Human acceptance still needs the corrected package's Save & test flow and the [minimal Miniscript checks](miniscript-desktop-quick-check.md). Mainnet, tags, the published v5.3.0 release and separate mobile-pairing work remain outside this change.
