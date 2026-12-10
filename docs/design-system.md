# Design system

This page records visual and interaction decisions. `src/app.css`, `src/lib/styles/` and existing components own tokens, dimensions, selectors and implementations. [Brand identity](brand-identity.md) owns the wordmark and type decision; [product behavior](product-spec.md) owns wallet rules.

## Hierarchy and spacing

Give each state one primary action. Use short, action-led copy; state a security consequence once and put optional protocol detail behind disclosure. A page has one clear title, without repeated eyebrows or subtitles. Wallet Settings names the selected wallet.

Separate warnings, actions and list sections with at least 16px of vertical space at desktop and mobile widths. Rows deliberately joined in one container may share an edge when a divider makes their grouping clear. Essential text is at least 13px; 12px is reserved for compact tags and technical identifiers, with smaller text limited to print or nonessential notation. Do not use a status pill as a general card or amber as a general accent: blue indicates action/current selection, amber attention, and red error/destruction. Neutral surfaces stay opaque. Motion may clarify a change but must never delay wallet authority; respect reduced motion.

Keep a durable result in the page or dialog as well as a toast. Empty, loading, offline, invalid and retry states need explicit content. A completed read should not wait for an artificial animation. Loading controls retain their text; skeletons resemble the destination and never imply a fabricated zero balance.

Review both themes at desktop 1180×780 and mobile 390×844, including translated copy, safe areas, keyboard clearance, long identifiers and overflow. Dialogs must stay inside the usable viewport, scroll their body, and keep actions reachable. Hardware-signing dialogs lead near the top on desktop; ordinary dialogs center; mobile uses the established bottom sheet. Long tables and raw JSON scroll inside their container rather than widening the page.

## Reuse and exceptions

Compose the established components for forms, notices, address comparison, policy review, labels, identifiers and hardware progress. Routes arrange a page; components own their control appearance and interaction. A shared style or component should solve a recurring need, not one route's preference. A visual refactor must compare the compiled result, especially portals, print views, conditional styles and the mobile keyboard state.

Discovery **Select to identify** is amber because discovery does not prove policy membership. Saved policy, health and address evidence shows its date; a fresh identity check is still needed for the next protected action. Policy first-address registration uses the same address detail pattern as Receive. Group displayed addresses and xpubs for reading, but copy the exact unspaced value. Descriptor display and export use one receive/change multipath value.

Receive quorum failure presents a clear warning and a prominent path to Policy. A declined scan opens node connection directly. Delete acknowledgement uses the literal DELETE instruction. Unavailable creation options keep their explanation and say **Coming soon**. These exceptions should retain the same visual language as ordinary flows.

The desktop candidate retains the earlier mobile shell, wallet switcher and overview presentation under [ADR 0124](adr/0124-desktop-candidate-and-retired-network-options.md). The newer floating navigation and compact actions stay on `codex/mobile-pairing`. Existing mobile setup keeps controls below status-bar and landscape safe areas; scrolling and recovery actions stay clear of the keyboard, navigation and error notices. Build information belongs in Settings rather than a footer over onboarding actions. Mobile welcome shows one brand mark while network and settings remain visible.

## Amounts and privacy

Use integer satoshis and locale-aware display; tabular numerals keep amounts steady as they change. Overview balance and established amount entry controls can switch BTC/sats; other amounts follow the user's preference. Show fee provenance once. Rust supplies transaction ownership, signer readiness, change, balances, maturity and fees; presentation does not infer them.

Permanent label assignments remain immutable. Show known, mixed and unknown label provenance and intentional reuse clearly. Discreet mode conceals private values and actions without rewriting history. Recovery words stay in native handling and have no webview clipboard action. A fingerprint or public backup must never be presented as spending authority.

## Language and accessibility

Say **bitcoin** for the asset, **Bitcoin** for the network, **wallet** for the tracked account, **hardware signer** for a device, and **signer** rather than cosigner. Say “2 of 3 signatures,” not quorum. Distinguish a software wallet passphrase from a hardware/multisig app PIN. Localize product copy and accessible names in EN/FR/ES; leave user names, labels and protocol data untouched. Plurals follow each language.

Use semantic buttons and links, labelled fields, visible focus, readable disabled states and contained dialogs. Targets are at least 38px on desktop and 44px for touch. Normal text meets WCAG AA 4.5:1, with primary text aimed at 7:1. QR codes retain black/white contrast. Error notices use alert semantics and keep a reachable retry action; a toast alone does not carry failure. Notices align text left even in centered review panels.

Use WarningNotice for actionable errors with danger tone and alert semantics; field borders, status badges and toasts keep their own distinct roles.

Keyboard shortcuts must yield to text entry and open dialogs. Preserve browser zoom and desktop keyboard zoom, with the app's 80–140% persisted range. Native mobile constrains pinch zoom while one-finger scrolling and system accessibility remain usable.
