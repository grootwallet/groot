import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { readUiStyles } from '../testing/ui-styles';

const routeSource = readFileSync(
  fileURLToPath(new URL('../../routes/mobile/pair/+page.svelte', import.meta.url)),
  'utf8'
);
const recoveryRouteSource = readFileSync(
  fileURLToPath(new URL('../../routes/mobile/recover/+page.svelte', import.meta.url)),
  'utf8'
);
const signingRouteSource = readFileSync(
  fileURLToPath(new URL('../../routes/mobile/sign/+page.svelte', import.meta.url)),
  'utf8'
);
const watchRouteSource = readFileSync(
  fileURLToPath(new URL('../../routes/mobile/watch/+page.svelte', import.meta.url)),
  'utf8'
);
const appStyles = readUiStyles();
const mobileViewport = readFileSync(
  fileURLToPath(new URL('../mobile-viewport.ts', import.meta.url)),
  'utf8'
);
const desktopRouteSource = readFileSync(
  fileURLToPath(new URL('../../routes/multisig/new/+page.svelte', import.meta.url)),
  'utf8'
);
const modalSource = readFileSync(
  fileURLToPath(new URL('../components/Modal.svelte', import.meta.url)),
  'utf8'
);
const scannerSource = readFileSync(
  fileURLToPath(new URL('../components/UrQrScanner.svelte', import.meta.url)),
  'utf8'
);
const overviewSource = readFileSync(
  fileURLToPath(new URL('../../routes/+page.svelte', import.meta.url)),
  'utf8'
);
const iosNativeSource = readFileSync(
  fileURLToPath(new URL('../../../src-tauri/src/native_backup/ios.mm', import.meta.url)),
  'utf8'
);
const appShellSource = readFileSync(
  fileURLToPath(new URL('../components/AppShell.svelte', import.meta.url)),
  'utf8'
);
const animatedQrSource = readFileSync(
  fileURLToPath(new URL('../components/AnimatedUrQr.svelte', import.meta.url)),
  'utf8'
);
const deviceDetailsSource = readFileSync(
  fileURLToPath(new URL('../components/DeviceDetailsModal.svelte', import.meta.url)),
  'utf8'
);
const multisigRouteSource = readFileSync(
  fileURLToPath(new URL('../../routes/multisig/+page.svelte', import.meta.url)),
  'utf8'
);
const coordinationCommandsSource = readFileSync(
  fileURLToPath(new URL('../../../src-tauri/src/wallet/coordination_commands.rs', import.meta.url)),
  'utf8'
);
const macosCameraEntitlements = readFileSync(
  fileURLToPath(new URL('../../../src-tauri/Entitlements.camera.plist', import.meta.url)),
  'utf8'
);
const macosRegtestConfig = readFileSync(
  fileURLToPath(new URL('../../../src-tauri/tauri.macos-regtest-dev.conf.json', import.meta.url)),
  'utf8'
);

describe('mobile pairing lifecycle UI', () => {
  it('offers credential-gated resume and explicit cancellation for native staging', () => {
    expect(routeSource).toContain('walletService.pendingMobilePairings()');
    expect(routeSource).toContain(
      'walletService.resumePairingOnMobile(selectedPendingSession, resumePin)'
    );
    expect(routeSource).toContain('walletService.cancelPairing(selectedPendingSession)');
    expect(routeSource).not.toContain('pin = resumePin;');
    expect(routeSource).toContain("resumePin = '';");
    expect(routeSource).toContain("stage = response.awaitingFinalPolicy ? 'final' : 'response';");
    expect(routeSource).toContain('walletService.awaitFinalPairingPolicy(response.sessionId, pin)');
    expect(routeSource).toContain('walletService.inspectFinalPairingOnMobile(finalFrames)');
    expect(routeSource).toContain('sessionId !== response?.sessionId');
    expect(routeSource).toContain('role="status"');
    expect(routeSource).toContain('role="alert"');
  });

  it('clears every mobile credential after success or failure and re-authenticates each pairing step', () => {
    expect(routeSource).toMatch(/resumePendingPairing[\s\S]*?finally\s*\{[\s\S]*?resumePin = '';/);
    expect(routeSource).toMatch(/cancelPendingPairing[\s\S]*?finally\s*\{[\s\S]*?resumePin = '';/);
    expect(routeSource).not.toContain('walletService.acceptPairingOnMobile(');
    expect(routeSource).not.toContain('Create phone key');
    expect(routeSource).toMatch(/awaitFinalPolicy[\s\S]*?finally\s*\{[\s\S]*?pin = '';/);
    expect(routeSource).toMatch(/completePairing[\s\S]*?finally\s*\{[\s\S]*?pin = '';/);
    expect(signingRouteSource).toMatch(/async function sign[\s\S]*?finally\s*\{[\s\S]*?pin = '';/);
    expect(recoveryRouteSource).toMatch(
      /async function recover[\s\S]*?finally\s*\{[\s\S]*?pin = '';[\s\S]*?confirmation = '';/
    );
    expect(watchRouteSource).toMatch(
      /async function create[\s\S]*?finally\s*\{[\s\S]*?pin = '';[\s\S]*?confirmation = '';/
    );
  });

  it('shows one explicit pairing path with navigation and persistent step progress', () => {
    expect(routeSource).toContain(
      "import SetupProgress from '$lib/components/SetupProgress.svelte'"
    );
    expect(routeSource).toContain("translate($locale, 'Pairing progress')");
    expect(routeSource).toContain('href="/"');
    expect(routeSource).toContain("translate($locale, 'Back to wallet')");
    expect(routeSource).toContain(
      '{:else if pendingPairingsLoaded && pendingPairings.length === 0}'
    );
    expect(routeSource).toContain("translate($locale, 'Desktop scanned this phone key')");
  });

  it('keeps comparison and final-policy binding for an existing staged key', () => {
    expect(routeSource).toContain('comparisonCode = response.comparisonCode;');
    expect(routeSource).toContain('sessionId !== response?.sessionId');
    expect(routeSource).not.toContain('createSigner');
    expect(routeSource).toContain('Phone pairing paused');
  });

  it('uses the current shared warning component for desktop pairing', () => {
    expect(desktopRouteSource).toContain('<WarningNotice');
    expect(desktopRouteSource).toContain('Phone pairing paused');
    expect(desktopRouteSource).not.toContain('class="warning-box"');
  });

  it('removes fresh enrollment while retaining intentional legacy cancellation', () => {
    expect(desktopRouteSource).not.toContain('onclick={startMobilePairing}');
    expect(desktopRouteSource).not.toContain('walletService.createPairingInvitation(');
    expect(routeSource).toContain('walletService.cancelPairing(selectedPendingSession)');
    expect(modalSource).toContain('if (dismissible)');
    expect(modalSource).toContain('activateAttention();');
  });

  it('retries camera permission and centers non-zooming phone inputs in the visible viewport', () => {
    expect(scannerSource).toMatch(/cameraError\(\s*cause,/);
    expect(scannerSource).toContain('createQrCamera(video,');
    expect(scannerSource).toContain("error ? 'Try camera again' : 'Allow camera'");
    expect(scannerSource).toContain('class="camera-frame"');
    expect(scannerSource).toContain('class:camera-inactive={!cameraActive}');
    expect(scannerSource).toContain('.camera-frame.camera-inactive');
    expect(scannerSource).toContain('class="scanner-retry full"');
    expect(scannerSource).toContain('class:camera-active={cameraActive}');
    expect(scannerSource).toMatch(/\.scanner\s*\{[\s\S]*?width:\s*100%/);
    expect(scannerSource).toContain('.scanner.camera-active');
    expect(scannerSource).toMatch(/\.camera-frame\s*\{[\s\S]*?position:\s*relative/);
    expect(appShellSource).toContain("document.addEventListener('focusin', centerMobileField)");
    expect(appShellSource).toContain("field.scrollIntoView({ block: 'center'");
    expect(mobileViewport).toContain('user-scalable=no');
    expect(routeSource).toContain('font-size: 16px');
    expect(routeSource).toContain('class:keyboard-active={keyboardActive}');
    expect(routeSource).toContain('padding-bottom: max(45dvh');
  });

  it('keeps pairing focused by hiding wallet navigation and explaining the desktop handoff', () => {
    expect(appShellSource).toContain('isMobileSetupRoute(page.url.pathname)');
    expect(appShellSource).toContain('!mobileSetupRoute');
    expect(desktopRouteSource).toContain('New phone pairing is paused in this desktop release.');
    expect(routeSource).toContain('Scan the final wallet policy');
    expect(routeSource).toContain('class="full pairing-exit" href="/"');
  });

  it('refreshes the shell after mobile profile creation and keeps new profiles in navigation', () => {
    expect(appShellSource).toContain("'/mobile/pair'");
    expect(appShellSource).toContain("'/mobile/watch'");
    expect(appShellSource).toContain("'/mobile/recover'");
    expect(appShellSource).toContain('const known = profiles.some');
    expect(appShellSource).toContain(': [...profiles, event.profile]');
    expect(appShellSource).toContain('selectedWalletId = event.profile.id;');
  });

  it('keeps signing keys before backup actions and limits hardware checks to desktop device capabilities', () => {
    expect(multisigRouteSource).toContain('selectedSigner?.deviceType');
    expect(multisigRouteSource).toContain("selectedSigner.deviceType !== 'groot-mobile'");
    expect(multisigRouteSource).toContain("coordination?.role !== 'mobile_cosigner'");
  });

  it('keeps phone drafts intact and rejects their creation before dispatch', () => {
    expect(desktopRouteSource).toContain("signer.deviceType === 'groot-mobile'");
    const creation = desktopRouteSource.slice(
      desktopRouteSource.indexOf('async function create()')
    );
    expect(creation.indexOf('if (hasGrootPhoneSigner)')).toBeLessThan(
      creation.indexOf('walletService.createMultisig(')
    );
    expect(desktopRouteSource).toContain('disabled={hasGrootPhoneSigner ||');
    expect(desktopRouteSource).toContain('Your saved phone setup is kept.');
    expect(desktopRouteSource).toContain('Do not create this wallet again.');
  });

  it('retains phone response identity without restoring fresh desktop enrollment', () => {
    expect(routeSource).toContain("translate($locale, 'Phone key fingerprint')");
    expect(routeSource).toContain('response.fingerprint');
    expect(desktopRouteSource).not.toContain('mobileCandidate.xpub.slice(-8)');
    expect(desktopRouteSource).not.toContain('Add a Groot phone');
  });

  it('does not leave an empty signer-detail grid cell', () => {
    expect(deviceDetailsSource).toContain('class="connection-detail"');
    expect(appStyles).toMatch(/\.connection-detail\s*\{[\s\S]*?grid-column:\s*1 \/ -1/);
  });

  it('keeps the mobile policy actions aligned to both card edges', () => {
    expect(appStyles).toMatch(
      /\.vault-actions\s*\{[\s\S]*?display:\s*grid;[\s\S]*?grid-template-columns:/
    );
  });

  it('shows bounded multipart QR scan progress on desktop and mobile', () => {
    expect(scannerSource).toContain('expectedParts');
    expect(scannerSource).toContain('Math.min(99');
    expect(scannerSource).toContain('scanComplete');
    expect(scannerSource).toContain('<progress max="100"');
    expect(scannerSource).toContain("translate($locale, 'QR scan progress')");
    expect(scannerSource).toContain("'{scanned} frames scanned · about {progress}%'");
    expect(scannerSource).toContain('expectedParts * 2');
    expect(scannerSource).toContain('pendingFrames.push(frame)');
    expect(scannerSource).toContain('await processPendingFrames()');
    expect(scannerSource).toMatch(/\.camera-frame\s*\{[\s\S]*?aspect-ratio:\s*1/);
    expect(scannerSource).toMatch(/\.scan-guide\s*\{[\s\S]*?inset:\s*12%/);
    expect(scannerSource).toMatch(/\.scanner\s*\{[\s\S]*?38rem/);
    expect(desktopRouteSource).not.toContain('wide={mobilePairScan && !mobileCandidate}');
    expect(desktopRouteSource).toContain('return true;');
    expect(routeSource).toContain('return true;');
  });

  it('uses lower-density expandable phone-response QR frames at a readable cadence', () => {
    expect(coordinationCommandsSource).toContain('MOBILE_RESPONSE_FRAGMENT_BYTES: usize = 160');
    expect(routeSource).toContain('intervalMs={1400}');
    expect(routeSource).toContain('expandable');
    expect(animatedQrSource).toContain('class="qr-overlay"');
    expect(animatedQrSource).toContain('overlay?.focus()');
  });

  it('keeps macOS camera permission separate from audio and screen capture', () => {
    expect(macosCameraEntitlements).toContain('com.apple.security.device.camera');
    expect(macosCameraEntitlements).not.toContain('audio-input');
    expect(macosCameraEntitlements).not.toContain('screen');
    expect(macosRegtestConfig).toContain('app.groot.wallet.regtest.desktop.dev');
    expect(macosRegtestConfig).toContain('Entitlements.camera.plist');
  });

  it('surfaces staged pairing on overview before the user returns to the pairing route', () => {
    expect(overviewSource).toMatch(/walletService\s*\.pendingMobilePairings\(\)/);
    expect(overviewSource).toContain("translate($locale, 'Wallet pairing in progress')");
    expect(overviewSource).toContain('href="/mobile/pair"');
  });

  it('keeps mobile recovery words native in a padded two-column non-scrolling grid', () => {
    expect(iosNativeSource).toContain('groot_present_ios_recovery_words');
    expect(iosNativeSource).toContain('makeColumn(0), makeColumn(12)');
    expect(iosNativeSource).toContain('UIStackViewDistributionFillEqually');
    expect(iosNativeSource).toContain('monospacedSystemFontOfSize:16.0');
    expect(iosNativeSource).toContain('Bitcoin recovery words');
    expect(iosNativeSource).not.toContain('UIScrollView');
  });

  it('fails closed before iOS capture state is available and preserves VoiceOver backup', () => {
    expect(iosNativeSource).toContain('BOOL hidden = screen == nil || screen.isCaptured;');
    expect(iosNativeSource).toMatch(
      /viewWillAppear:[\s\S]*?applyCaptureVisibility[\s\S]*?viewDidAppear:[\s\S]*?applyCaptureVisibility/
    );
    expect(iosNativeSource).toContain('@"Word %ld, %@"');
    expect(iosNativeSource).not.toContain('@"Word %ld", (long)index + 1');
  });

  it('restores a replacement phone only through native words and exact public-policy validation', () => {
    expect(multisigRouteSource).toContain('walletService.mobileRecoveryRecord()');
    expect(multisigRouteSource).toContain("translate($locale, 'Restore Groot phone')");
    expect(multisigRouteSource).toContain('<AnimatedUrQr');
    expect(recoveryRouteSource).toContain('walletService.inspectMobileRecoveryRecord(nextFrames)');
    expect(recoveryRouteSource).toContain('walletService.recoverMobileSigner(frames, pin)');
    expect(recoveryRouteSource).not.toMatch(/mnemonic|recoveryWords|seed/i);
    expect(iosNativeSource).toContain('groot_recover_ios_mnemonic');
    expect(iosNativeSource).toContain('Enter exactly 24 words.');
    expect(coordinationCommandsSource).toContain('validate_mobile_wallet_record');
    expect(coordinationCommandsSource).toContain('descriptor.first_address');
    expect(coordinationCommandsSource).toContain('derive_mobile_account(mnemonic)');
  });
});
