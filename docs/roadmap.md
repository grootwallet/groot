# Product roadmap

Implemented scope is in [current status](implementation-status.md); live work and acceptance belong in the repository's [issues](https://github.com/grootwallet/groot/issues). Proposed capabilities are not commitments.

The public baseline is the historical **v5.3.0 macOS Apple-silicon desktop release**. ADR 0107 restores pre-1.0 numbering for the next release.

## Desktop candidate

- Complete exact-source automated and independent review for Miniscript and maintenance, preserving the public approval gate.
- Rehearse existing-wallet compatibility, offline Partner/Family test-network paths, the seven supported hardware models and the [v5.3.0 upgrade/rollback](release-update-rollback.md#manual-macos-upgrade-from-v530) on the accepted Mac candidate.
- Keep new mobile pairing/layout work on codex/mobile-pairing. Existing paired-wallet compatibility is part of desktop regression; fresh enrollment is a separate preview.
- Windows/Linux remain internal Testnet4 candidates until platform signing, filesystem/HWI/package verification and exact-device physical acceptance.
- Follow [maintenance acceptance order](engineering-roadmap.md); measure native IPC and meaningful contention before making performance-completion claims.

## Separately reviewed work

| Work                                             | Required boundary                                                                                                                                                                           |
| ------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Phone/desktop coordination                       | Authenticated encrypted enrollment/messages, replay/substitution resistance, minimal relay metadata, offline PSBT recovery and independent review; a relay never acquires signing authority |
| Mainnet Continuity or additional hardware        | Exact policy/role/maturity, backup/recovery, transport and physical-signer evidence                                                                                                         |
| Taproot, marketplace, Payjoin or other standards | Separate coherent product/interop/security decisions; see [BIP candidates](bip-support.md#candidate-bips)                                                                                   |
| New P2P network transport                        | New product/privacy/recovery decision; retired Tor/Kyoto code is not an active backlog requirement                                                                                          |
| Optional hosted services                         | Key custody, admission/revocation, backup/restore, privacy and operator acceptance before deployment                                                                                        |

The Apache-2.0 base wallet must retain supported local signing, public interchange and independent recovery. No custody, recovery-key escrow, proprietary exit format, mandatory transaction routing or sale of wallet activity. Prior plans and evidence remain in [history](history.md).
