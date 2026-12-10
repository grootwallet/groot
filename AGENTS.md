# Groot agent guide

Groot is a non-custodial Bitcoin wallet. Preserve key isolation, recoverability, transaction review, and address privacy.

- Treat wallet, device, file, QR, and network input as hostile. Keep private material out of the webview, logs, and reports.
- This repository owns the wallet app. Public marketing belongs in `thibistaken/groot-site`.
- Before a persisted-format break, obtain the owner's explicit migration-or-discard choice in an accepted ADR. Do not strand existing wallets.
- Before creating a reusable UI component, demonstrate the gap and obtain the owner's approval.
- Preserve accepted ADRs as history; supersede decisions in a new record. Assess BIP impact when standards behavior or evidence changes.
- Distinguish fixture, native, real-Core, physical-device, and external-review evidence. Do not infer release or platform approval from weaker evidence.
- Preserve unrelated work. Report actual checks, failures, compatibility, and remaining limits.
