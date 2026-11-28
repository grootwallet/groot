# Desktop 0.5.4 separation and audit reconciliation

Refs #121 and #17. Date: 2026-11-27. Baseline: published `main` `6a39bf50b2a6a042354b43369765a9af2174d061`. Integrated reference: `af6d4f1db247db95953bf6e6dda11cfa6fbdda0c`. Candidate branch: `codex/desktop-0.5.4`. Preserved mobile branch: `codex/mobile-pairing` at the integrated reference. Scope and compatibility are owned by [ADR 0124](../adr/0124-desktop-candidate-and-retired-network-options.md).

## Source selection

The candidate starts from main and carries a combined patch from the reviewed integrated source. It does not merge that branch's history. The preserved reference retains every original commit. Source selection then removes the dedicated experimental network implementations and defers mobile presentation/enrollment behavior, preserving shared security and recovery fixes. Final per-file selection and validation results must be recorded below before handoff; this preparation record is not a completion claim.

## Accepted obligations

The original review-chat inventory covered 76 turns. The earlier October completion percentages and November measurements describe their recorded sources, not this candidate. Reconciliation must preserve frontend lifecycle ownership, native profile/notification/recovery ownership, complete previous-output authentication, bounded QR/parser work, failure-atomic persistence, shared fountain validation, isolated fuzz tooling, operation-local policy analysis, prepared SQL reuse, responsiveness and all release-source gates. Package-size attribution was accepted with no safe reduction; removing hardware runtimes was not accepted.

Later remediation includes paired-policy signature attribution (`276dc459`), queued metadata/unlock context binding (`10a87973`), durable bounded gateway enrollment (`1b23ccdb`, source only, not deployment) and staged-key overwrite prevention (`ce0f0623`). The Tor deadline fix (`e676bf3e`) becomes retired implementation when the transport is removed. The gateway's operator key custody/rollout remains separately reviewed; desktop changes do not deploy it.

## Remaining acceptance

Record current dependency audit results rather than repeating historical warning counts. Record bounded larger-wallet, native operation-phase, contention and block-memory measurements without claiming real IPC/UI or physical hardware certification. Phone worst-case/camera/Keychain acceptance stays with mobile development. Exact Miniscript model/firmware/platform evidence, current-source approval and public release remain separate gates.

## Verification checkpoint — 28 November

The frozen application changes have passed 640 library tests, six original integration tests, all 14 retained funded Core cases, 955 frontend tests with unchanged 100% policy coverage, strict Clippy/formatting, Rust docs, all five native network compilations and deterministic SBOM generation. The Kyoto-only Core case is removed with its implementation; all 14 remaining cases and all coverage thresholds are retained. Thirty-three coverage-orchestration fixtures pass. These working-tree results are not automatically exact-commit or physical evidence.

The fresh advisory check found two newly published vulnerability records. The targeted dependency change updates `url` to exactly 2.5.9, transitive `cookie` to 0.18.3 and the required `form_urlencoded` to 1.2.3 in both native and fuzz lockfiles. No other surviving package source/checksum/version changes or new audit ignores are permitted. A disposable old-URL helper reproduced a nested-blob stack abort; three new locked native regressions cover bounded origin handling, legitimate origins and cookie parsing/removal. Current native/fuzz audits report zero vulnerability advisories and six informational warnings. This is not a claim that every dependency risk is eliminated or that a deployed service was upgraded.

The mobile branch preserves the integrated work; its next build must inherit these shared dependency fixes. Existing af6 test artifacts remain historical artifacts and are not relabelled as the desktop candidate.

Independent reviews separately cover the networking/dependency cut, phone/UI cut and test-only measurement harness. Review caught an Overview backup-opener regression and the missing backup path for an existing staged key; the corrected callbacks and compatibility-only native reader/action require their own final review and regressions. A full-browser diagnostic also exposed mobile role/readiness gating lost with the old visual shell; those functional gates are retained rather than weakening the tests. Production-profile timings/resource observations require a clean committed source build. The full browser suite, instrumented native coverage, relevant parser campaigns and reviewed internal critical-source snapshot remain final-source gates. Public source approval stays frozen and is not waived by internal regression evidence. Final results are retained with the exact candidate identity outside the tracked tree; this checkpoint does not claim later jobs passed.

Main, all tag objects and published v5.3.0 must remain unchanged. No merge is part of this implementation handoff.

The test-only measurement modules additionally mark their two ignored entry functions with cfg(test). The unchanged production database-boundary verifier can therefore prove their compiler exclusion without new filename exemptions or relaxed checks. The updated three-file harness patch is 4a0c0546fb404630f1b31e4c45edb803749fa8b0bd584cfeb05309ed242ba9ac; compared with the previously reviewed harness, only those two attributes change.

The complete local browser diagnostic ran all 530 cases on unchanged application source: 492 passed, 31 pre-existing applicability/opt-in cases skipped, seven mobile tests failed on obsolete picker/choice/CSS expectations. These failures are retained, not relabelled as a pass. Only those three test files changed afterward; all 14 critical application hashes remained unchanged. The affected scenarios are rerun in both projects, and CI must run the complete final-head browser shard inventory before acceptance. Updated frontend types report zero errors/warnings and all 960 frontend unit tests pass.

Final manual visual review found 38px pairing actions and 32px visibility toggles below the documented 44px touch target. The follow-up uses the existing 46px Button large variant and adds an optional component-owned 44px PasswordField large variant while preserving its defaults. All 24 measured action/toggle targets pass across both required viewports/themes; binding, visibility, disabled-native-request and clear/retry checks pass. The two-file runtime diff from 673dfd1f is 2820c925b2e4b80a01b465743a1cecb96c60c2d38191a95e5358c33f0f65e748. No 14-source authority hash changes. C0 release compilation is diagnostic warming only; production measurements must rebuild against the new clean commit.
