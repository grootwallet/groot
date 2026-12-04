# Physical hardware certification

The public baseline is v5.3.0 macOS Apple silicon under ADRs 0104/0105. Its seven named standard BIP84/BIP48 hardware models are listed below. No current 0.5.4 package, other host, firmware, transport, delayed policy or mobile client inherits that acceptance.

The owner confirmed the earlier complete supported matrix on 2026-10-04. The 2026-10-22 RC18 owner rehearsal reported fast health/identity/address/signing flows on the seven models, with acceptable Coldcard speed, network switching and error checks. That ad-hoc candidate was 8b6361ce; no new numeric firmware inventory or per-action timings were captured. These reports are distinct from exact final-package acceptance.

## Exact-model evidence

Captured firmware below belongs to the dated evidence, not a declaration that later versions passed. The [original consolidated matrix and all checkpoints](https://github.com/grootwallet/groot/blob/8a64ea1575567a09c718009c8d4fe47a5d17f342/docs/hardware-certification.md) retain exact package/commit limitations and earlier open rows.

| Model                      | Captured historical firmware                                                             | Evidence and transport boundary                                                                                                                                              |
| -------------------------- | ---------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Coldcard Mk4               | 5.6.1                                                                                    | Regtest and packaged Testnet4 USB/Virtual Disk/microSD, address/signature/restart/rejection/RBF/CPFP evidence; no family inheritance                                         |
| Trezor Model One           | Release-target declaration 1.14.1; not a new physical version capture                    | USB with PIN matrix; core and packaged BIP48 signing/restart/threshold evidence; standard wallet requires explicit confirmation and host hidden-wallet passphrase is blocked |
| Ledger Nano S Plus         | Release-target declaration 1.6.1 / Bitcoin app 2.5.0; not a new physical version capture | USB, Bitcoin Test on test chains; policy/address, funded BIP48, rejection/retry and recovery evidence; passphrase-attached PIN stays on device                               |
| BitBox02 Bitcoin-only      | 9.26.3                                                                                   | USB; independent BIP84/BIP48, funded signing, negative/persistence and descriptor recovery evidence; vendor pairing/password stays vendor-controlled                         |
| BitBox02 Nova              | 9.26.3                                                                                   | Separate exact-model Regtest and packaged Testnet4 USB evidence, including BIP48/recovery; no original-BitBox02 or Whisper/BLE inheritance                                   |
| Trezor Safe 3 Bitcoin-only | 2.12.3                                                                                   | Separate Regtest/recovery and packaged Testnet4 BIP84/BIP48 evidence; PIN/passphrase stays on touchscreen                                                                    |
| Blockstream Jade Classic   | 1.0.40                                                                                   | Regtest and focused packaged Testnet4 USB evidence; device login/passphrase stays on Jade; QR/BLE are separate                                                               |

Jade Plus, other Trezor Safe models/Model T, Passport Core/Prime, KeepKey, legacy Digital BitBox and every unlisted model/transport remain uncertified or unsupported until an explicit scope decision, implementation and physical record. HWI family admission for Coldcard/Jade in ADR 0054 does not transfer model-specific physical evidence.

Historical firmware/OS/HWI/package facts and limits are preserved in [the dated records](history.md#device-and-release-rehearsals). Native compile, passive host inventory, a browser fixture or a virtual signer is not physical certification. Current Windows/Linux x64 support remains an internal Testnet4 packaging exercise.

## Required current-candidate rehearsal

Record the exact commit and package digest, OS, model, firmware, HWI version, network, transport, date and pass/fail/limitation using the [private worksheet](hardware-certification-template.md) and [sanitized summary](hardware-certification-summary-template.md). Keep sensitive records in the ignored hardware-certification.local directory; publish no seeds, credentials, addresses, complete fingerprints, xpubs, PSBTs, RPC details or device paths.

1. Begin with an initialized signer and verified offline recovery material. Groot must never initialize a signer or request its seed.
2. Import its public account, compare identity on the trusted device, and repeat exact full-account proof after reconnect, including file/QR-imported signers.
3. Exercise model-specific [policy readiness](hardware-policy-readiness.md) and exact first-address comparison. Coldcard file-import acknowledgement is not interactive cryptographic address proof; Trezor has no persistent registration task.
4. Fund disposable test bitcoin. Review recipient, amount, fee and change on device; test rejection and unchanged retry, wrong device, disconnect/reconnect, cancellation and timeout.
5. Reject altered recipient/amount/input/sighash/origin/final scripts, foreign/stale PSBTs and invalid signatures without mutating the reviewed proposal.
6. Restart after a partial signature; complete the threshold with an independent signer, export/import, broadcast, confirm and verify accounting/history.
7. Restore a public descriptor backup in a genuinely clean isolated profile and independently compare the first address and recoverable balance/history.
8. Repeat the supported BIP84/BIP48 and acceleration paths and backend/network matrix for each exact intended model. One signer pair does not prove every permutation.

Coldcard address display returns the address without a fictional approval/rejection step. For vendor operations that remain active on device after the host closes, wait for device rejection and drain the response before retry; do not convert a close request into verification. The current UI must truthfully distinguish locked/unavailable, setup required, policy verified and no setup needed.

## Public-key files, QR and delayed policies

Only bounded public account files are accepted: at most 256 KiB, correct selected network and BIP48 origin, valid fingerprint/key, and no seed/private/recovery fields. Groot JSON and supported Coldcard-shaped public records require exact native validation; another vendor format needs disposable vectors and a reviewed parser.

UR crypto-psbt parsing is native and bounded for payload, fragments, frame size/count, duplicate/out-of-order data and malicious inputs. Each platform still needs camera permission/denial/retry, interruption, vendor-vector and complete offline signing acceptance. File/text fallback remains available where the webview cannot decode QR.

Partner/Family is an offline-PSBT Regtest/Testnet4 preview. Direct delayed-policy USB enrollment/registration/address/signing and phone enrollment remain blocked before device interaction. Firmware capability or an offline parser is not Groot model certification; use the [Continuity checklist](continuity-v1-test-plan.md).
