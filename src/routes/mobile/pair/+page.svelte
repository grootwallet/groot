<script lang="ts">
  import { goto } from '$app/navigation';
  import { onDestroy, onMount } from 'svelte';
  import { ArrowLeft, Check, LockKeyhole, ScanLine, ShieldCheck, Smartphone } from '@lucide/svelte';
  import AnimatedUrQr from '$lib/components/AnimatedUrQr.svelte';
  import WarningNotice from '$lib/components/WarningNotice.svelte';
  import Button from '$lib/components/Button.svelte';
  import InstructionCard from '$lib/components/InstructionCard.svelte';
  import PasswordField from '$lib/components/PasswordField.svelte';
  import SetupProgress from '$lib/components/SetupProgress.svelte';
  import UrQrScanner from '$lib/components/UrQrScanner.svelte';
  import { locale } from '$lib/i18n';
  import { localizedError, translate } from '$lib/i18n-catalog';
  import { toast } from '$lib/stores/toasts';
  import {
    walletService,
    WalletError,
    type PairingResponse,
    type PendingMobilePairing
  } from '$lib/wallet';

  let stage = $state<'invite' | 'confirm' | 'response' | 'final'>('invite');
  let invitationFrames = $state<string[]>([]);
  let invitationJson = $state('');
  let walletName = $state('');
  let network = $state('');
  let threshold = $state(0);
  let signerCount = $state(0);
  let comparisonCode = $state('');
  let signerLabel = $state('My iPhone');
  let pin = $state('');
  let confirmation = $state('');
  let response = $state<PairingResponse | null>(null);
  let finalFrames = $state<string[]>([]);
  let finalSessionId = $state('');
  let busy = $state(false);
  let error = $state('');
  let pendingPairings = $state<PendingMobilePairing[]>([]);
  let pendingPairingsLoaded = $state(false);
  let selectedPendingSession = $state('');
  let resumePin = $state('');
  let resumeError = $state('');
  let resumeNotice = $state('');
  let backupPin = $state('');
  let backupBusy = $state(false);
  let backupError = $state('');
  let backupNotice = $state('');
  let backupGeneration = 0;
  const backupSessionId = $derived(response?.sessionId ?? selectedPendingSession);
  let pairingPage: HTMLDivElement | undefined;
  let keyboardActive = $state(false);
  let disposed = false;
  const pairingSteps = $derived([
    translate($locale, 'Invitation'),
    translate($locale, 'Phone key'),
    translate($locale, 'Desktop'),
    translate($locale, 'Wallet policy')
  ]);
  const pairingStep = $derived(
    stage === 'invite'
      ? pendingPairings.length > 0
        ? 3
        : 1
      : stage === 'confirm'
        ? 2
        : stage === 'response'
          ? 3
          : 4
  );
  const pageTitle = $derived(
    stage === 'invite' && pendingPairings.length === 0
      ? translate($locale, 'Join a shared wallet')
      : translate($locale, 'Pair phone')
  );

  function isTextEntry(element: Element | null): element is HTMLInputElement | HTMLTextAreaElement {
    return element instanceof HTMLInputElement || element instanceof HTMLTextAreaElement;
  }

  function centerFocusedInput(event: FocusEvent) {
    const input = event.target;
    if (!(input instanceof HTMLInputElement || input instanceof HTMLTextAreaElement)) return;
    keyboardActive = true;
  }

  function finishInputFocus() {
    setTimeout(() => {
      keyboardActive =
        isTextEntry(document.activeElement) && !!pairingPage?.contains(document.activeElement);
    }, 0);
  }

  async function loadPendingPairings() {
    pendingPairingsLoaded = false;
    resumeError = '';
    try {
      pendingPairings = await walletService.pendingMobilePairings();
      selectedPendingSession = pendingPairings[0]?.sessionId ?? '';
    } catch (cause) {
      resumeError = localizedError(cause, $locale, 'Pending pairing could not be checked.');
    } finally {
      pendingPairingsLoaded = true;
    }
  }

  onMount(() => {
    void loadPendingPairings();
    const clearBackgroundCredentials = () => {
      if (document.visibilityState !== 'visible') {
        pin = '';
        confirmation = '';
        resumePin = '';
        backupPin = '';
      }
    };
    document.addEventListener('visibilitychange', clearBackgroundCredentials);
    return () => document.removeEventListener('visibilitychange', clearBackgroundCredentials);
  });

  onDestroy(() => {
    disposed = true;
    pin = '';
    confirmation = '';
    resumePin = '';
    backupPin = '';
    ++backupGeneration;
  });

  function resetPendingBackup() {
    backupPin = '';
    backupError = '';
    backupNotice = '';
    ++backupGeneration;
  }

  async function revealPendingBackup() {
    const sessionId = backupSessionId;
    if (!sessionId || !backupPin || busy || backupBusy) return;
    const credential = backupPin;
    backupPin = '';
    backupError = '';
    backupNotice = '';
    backupBusy = true;
    const generation = ++backupGeneration;
    const current = () =>
      !disposed && generation === backupGeneration && sessionId === backupSessionId;
    try {
      const result = await walletService.revealPendingMobilePairingBackup(sessionId, credential);
      if (!current()) return;
      backupNotice = translate(
        $locale,
        result.cancelled
          ? 'Backup closed. Your saved phone setup is unchanged.'
          : result.verified
            ? 'Recovery backup checked in the native window. Your saved phone setup is unchanged.'
            : 'Recovery words were shown only in the native window. Your saved phone setup is unchanged.'
      );
      toast({
        title: 'Saved phone backup',
        description: backupNotice,
        tone: result.cancelled ? 'default' : 'success'
      });
    } catch (cause) {
      if (!current()) return;
      backupError = localizedError(cause, $locale, 'The saved phone backup could not be opened.');
      toast({ title: 'Saved phone backup', description: backupError, tone: 'danger' });
    } finally {
      backupPin = '';
      backupBusy = false;
    }
  }

  async function resumePendingPairing() {
    if (!selectedPendingSession || !resumePin || busy || backupBusy) return;
    busy = true;
    resumeError = '';
    resumeNotice = '';
    try {
      response = await walletService.resumePairingOnMobile(selectedPendingSession, resumePin);
      comparisonCode = response.comparisonCode;
      stage = response.awaitingFinalPolicy ? 'final' : 'response';
    } catch (cause) {
      resumeError = localizedError(cause, $locale, 'The pending pairing could not be resumed.');
    } finally {
      resumePin = '';
      busy = false;
    }
  }

  async function cancelPendingPairing() {
    if (!selectedPendingSession || busy || backupBusy) return;
    resetPendingBackup();
    busy = true;
    resumeError = '';
    resumeNotice = '';
    try {
      await walletService.cancelPairing(selectedPendingSession);
      pendingPairings = pendingPairings.filter(
        (pairing) => pairing.sessionId !== selectedPendingSession
      );
      selectedPendingSession = pendingPairings[0]?.sessionId ?? '';
      resumeNotice = translate(
        $locale,
        'Pending pairing cancelled. Scan a new invitation to restart.'
      );
      toast({
        title: 'Pending pairing cancelled',
        description: 'The staged phone key was removed.',
        tone: 'success'
      });
    } catch (cause) {
      resumeError = localizedError(cause, $locale, 'The pending pairing could not be cancelled.');
    } finally {
      resumePin = '';
      busy = false;
    }
  }

  async function receiveInvitation(frame: string) {
    invitationFrames = [...invitationFrames, frame];
    try {
      const decoded = await walletService.decodePairingInvitation(invitationFrames);
      invitationJson = decoded.invitationJson;
      comparisonCode = decoded.comparisonCode;
      const invitation = JSON.parse(invitationJson) as {
        walletName: string;
        network: string;
        threshold: number;
        signerCount: number;
        token: string;
        sessionId: string;
      };
      walletName = invitation.walletName;
      network = invitation.network;
      threshold = invitation.threshold;
      signerCount = invitation.signerCount;
      stage = 'confirm';
      error = '';
      return true;
    } catch (cause) {
      if (cause instanceof WalletError && cause.code === 'qr_incomplete') return false;
      throw cause;
    }
  }

  async function createSigner() {
    if (
      busy ||
      backupBusy ||
      !invitationJson ||
      pin !== confirmation ||
      !pin ||
      !signerLabel.trim()
    )
      return;
    busy = true;
    error = '';
    try {
      response = await walletService.acceptPairingOnMobile(invitationJson, signerLabel, pin);
      comparisonCode = response.comparisonCode;
      stage = 'response';
    } catch (cause) {
      if (cause instanceof WalletError && cause.code === 'pairing_in_progress') {
        stage = 'invite';
        await loadPendingPairings();
      } else {
        error = localizedError(cause, $locale, 'The mobile signer could not be created.');
      }
    } finally {
      pin = '';
      confirmation = '';
      busy = false;
    }
  }

  async function awaitFinalPolicy() {
    if (!response || !pin || busy || backupBusy) return;
    busy = true;
    error = '';
    try {
      await walletService.awaitFinalPairingPolicy(response.sessionId, pin);
      response = { ...response, awaitingFinalPolicy: true };
      stage = 'final';
    } catch (cause) {
      error = localizedError(cause, $locale, 'Pairing progress could not be saved.');
    } finally {
      pin = '';
      busy = false;
    }
  }

  async function receiveFinal(frame: string) {
    finalFrames = [...finalFrames, frame];
    try {
      const sessionId = await walletService.inspectFinalPairingOnMobile(finalFrames);
      if (sessionId !== response?.sessionId) {
        throw new WalletError('pairing_authentication_failed', 'Scan the QR for this pairing.');
      }
      finalSessionId = sessionId;
      error = '';
      return true;
    } catch (cause) {
      if (cause instanceof WalletError && cause.code === 'qr_incomplete') return false;
      throw cause;
    }
  }

  async function completePairing() {
    if (!finalSessionId || !pin || busy || backupBusy) return;
    busy = true;
    error = '';
    try {
      await walletService.completePairingOnMobile(finalFrames, pin);
      if (disposed) return;
      toast({ title: 'Shared wallet paired', tone: 'success' });
      await goto('/multisig');
    } catch (cause) {
      error = localizedError(cause, $locale, 'The final wallet policy could not be accepted.');
    } finally {
      pin = '';
      busy = false;
    }
  }
</script>

<div
  bind:this={pairingPage}
  class="page narrow-page pairing-page"
  class:keyboard-active={keyboardActive}
  onfocusin={centerFocusedInput}
  onfocusout={finishInputFocus}
>
  <header class="page-header">
    <div>
      <h1>{pageTitle}</h1>
    </div>
  </header>

  <SetupProgress
    steps={pairingSteps}
    current={pairingStep}
    label={translate($locale, 'Pairing progress')}
  />

  {#if response && !response.backupVerified}
    <WarningNotice
      title={translate($locale, 'Recovery backup not verified')}
      body={translate($locale, 'Verify your written words later in Policy.')}
    />
  {/if}

  {#if stage === 'invite'}
    {#if pendingPairings.length > 0}
      <InstructionCard>
        <span class="step-icon"><LockKeyhole size={22} /></span>
        <div>
          <strong>{translate($locale, 'Phone key saved')}</strong>
        </div>
        {#if pendingPairings.length > 1}
          <label class="field"
            ><span>{translate($locale, 'Pending session')}</span><select
              bind:value={selectedPendingSession}
              disabled={busy || backupBusy}
              onchange={resetPendingBackup}
            >
              {#each pendingPairings as pairing}
                <option value={pairing.sessionId}>{pairing.sessionId.slice(0, 8)}</option>
              {/each}
            </select></label
          >
        {/if}
        <PasswordField
          size="large"
          bind:value={resumePin}
          label={translate($locale, 'Local app PIN')}
        />
        {#if resumeError}<WarningNotice
            tone="danger"
            icon
            role="alert"
            ariaLive="polite"
            body={resumeError}
          />{/if}
        <div class="pending-actions">
          <Button
            size="large"
            class="full"
            loading={busy}
            disabled={backupBusy || !selectedPendingSession || !resumePin}
            onclick={resumePendingPairing}>{translate($locale, 'Resume pairing')}</Button
          >
          <Button
            size="large"
            variant="secondary"
            class="full"
            disabled={busy || backupBusy || !selectedPendingSession}
            onclick={cancelPendingPairing}>{translate($locale, 'Cancel pending pairing')}</Button
          >
        </div>
      </InstructionCard>
    {/if}
    {#if resumeNotice}<p class="inline-success" role="status">{resumeNotice}</p>{/if}
    {#if pendingPairingsLoaded && resumeError && pendingPairings.length === 0}
      <InstructionCard>
        <WarningNotice tone="danger" icon role="alert" ariaLive="polite" body={resumeError} />
        <Button size="large" variant="secondary" class="full" onclick={loadPendingPairings}
          >{translate($locale, 'Try again')}</Button
        >
      </InstructionCard>
    {:else if pendingPairingsLoaded && pendingPairings.length === 0}
      <InstructionCard>
        <span class="step-icon"><ScanLine size={22} /></span>
        <div>
          <strong>{translate($locale, 'Scan the desktop invitation')}</strong><small
            >{translate(
              $locale,
              'The invitation expires in 15 minutes and can add one phone.'
            )}</small
          >
        </div>
        <UrQrScanner
          acceptedTypes={['groot-invite']}
          prompt={translate($locale, 'Point the camera at the Groot desktop invitation')}
          onframe={receiveInvitation}
          onreset={() => {
            invitationFrames = [];
            error = '';
          }}
        />
      </InstructionCard>
    {/if}
  {:else if stage === 'confirm'}
    <InstructionCard>
      <span class="step-icon"><Smartphone size={22} /></span>
      <div>
        <strong>{walletName}</strong><small>{network} · {threshold} of {signerCount}</small>
      </div>
      <div class="security-note">
        <ShieldCheck size={18} /><small
          >{translate($locale, 'Write down all 24 words. The PIN unlocks this phone only.')}</small
        >
      </div>
      <div class="comparison" aria-label={translate($locale, 'Pairing comparison code')}>
        <small>{translate($locale, 'Both devices must show')}</small><strong
          >{comparisonCode}</strong
        >
      </div>
      <label class="field"
        ><span>{translate($locale, 'Phone name')}</span><input
          bind:value={signerLabel}
          maxlength="48"
          autocomplete="off"
        /></label
      >
      <PasswordField bind:value={pin} label={translate($locale, 'Local app PIN')} />
      <PasswordField bind:value={confirmation} label={translate($locale, 'Confirm PIN')} />
      {#if error}<WarningNotice
          tone="danger"
          icon
          role="alert"
          ariaLive="polite"
          body={error}
        />{/if}
      <Button
        class="full"
        loading={busy}
        disabled={backupBusy || !pin || pin !== confirmation || !signerLabel.trim()}
        onclick={createSigner}>{translate($locale, 'Create phone key')}</Button
      >
    </InstructionCard>
  {:else if stage === 'response' && response}
    <InstructionCard>
      <span class="step-icon"><LockKeyhole size={22} /></span>
      <div>
        <strong>{translate($locale, 'Scan this QR on desktop')}</strong>
      </div>
      <AnimatedUrQr
        frames={response.frames}
        intervalMs={1400}
        expandable
        label={translate($locale, 'Encrypted mobile signer QR')}
      />
      <p class="qr-guidance">
        {translate($locale, 'Tap the QR to enlarge it.')}
      </p>
      <div class="comparison" aria-label={translate($locale, 'Pairing comparison code')}>
        <small>{translate($locale, 'Both devices must show')}</small><strong
          >{comparisonCode}</strong
        >
      </div>
      <div class="identity">
        <Check size={16} /><span
          >{translate($locale, 'Phone key fingerprint')} {response.fingerprint}</span
        >
      </div>
      <PasswordField size="large" bind:value={pin} label={translate($locale, 'Local app PIN')} />
      {#if error}<WarningNotice
          tone="danger"
          icon
          role="alert"
          ariaLive="polite"
          body={error}
        />{/if}
      <Button
        size="large"
        class="full"
        loading={busy}
        disabled={backupBusy || !pin}
        onclick={awaitFinalPolicy}>{translate($locale, 'Desktop scanned this phone key')}</Button
      >
    </InstructionCard>
  {:else}
    <InstructionCard>
      <span class="step-icon"><ScanLine size={22} /></span>
      <div>
        <strong>{translate($locale, 'Scan the final wallet policy')}</strong>
      </div>
      {#if error}<WarningNotice
          tone="danger"
          icon
          role="alert"
          ariaLive="polite"
          body={error}
        />{/if}
      <UrQrScanner
        acceptedTypes={['groot-wallet']}
        prompt={translate($locale, 'Point the camera at the final Groot wallet QR')}
        onframe={receiveFinal}
        onreset={() => {
          finalFrames = [];
          finalSessionId = '';
          error = '';
        }}
      />
      {#if finalSessionId}
        <PasswordField size="large" bind:value={pin} label={translate($locale, 'Local app PIN')} />
        <Button
          size="large"
          class="full"
          loading={busy}
          disabled={backupBusy || !pin}
          onclick={completePairing}>{translate($locale, 'Accept wallet policy')}</Button
        >
      {/if}
    </InstructionCard>
  {/if}

  {#if backupSessionId}
    <section aria-label={translate($locale, 'Saved phone backup')}>
      <InstructionCard>
        <strong>{translate($locale, 'Keep the saved phone key recoverable')}</strong>
        <p>
          {translate(
            $locale,
            'Use the native backup window to save this phone key’s recovery words. This does not finish an interrupted desktop pairing.'
          )}
        </p>
        <PasswordField
          size="large"
          bind:value={backupPin}
          label={translate($locale, 'App PIN for saved phone backup')}
          disabled={busy || backupBusy}
        />
        {#if backupError}<WarningNotice
            tone="danger"
            icon
            role="alert"
            ariaLive="polite"
            body={backupError}
          />{/if}
        {#if backupNotice}<p class="inline-success" role="status">{backupNotice}</p>{/if}
        <Button
          size="large"
          variant="secondary"
          class="full"
          loading={backupBusy}
          disabled={busy || !backupPin}
          onclick={revealPendingBackup}
          >{translate($locale, 'Show saved phone recovery words')}</Button
        >
      </InstructionCard>
    </section>
  {/if}

  <Button size="large" variant="secondary" class="full pairing-exit" href="/"
    ><ArrowLeft size={16} />{translate($locale, 'Back to wallet')}</Button
  >
</div>

<style>
  .pairing-page {
    padding-bottom: max(2rem, env(safe-area-inset-bottom));
  }
  .pairing-page > .page-header {
    margin-bottom: 0.85rem;
  }
  .pairing-page :global(.setup-progress) {
    margin-bottom: 1rem;
  }
  .pairing-page.keyboard-active {
    padding-bottom: max(45dvh, env(safe-area-inset-bottom));
  }
  .pairing-page :global(input:focus),
  .pairing-page :global(textarea:focus) {
    scroll-margin-block: 35dvh;
  }
  .pairing-page :global(input),
  .pairing-page :global(textarea),
  .pairing-page :global(select) {
    font-size: 16px;
  }
  .pending-actions {
    display: grid;
    gap: 0.65rem;
  }
  .pairing-page :global(.warning-notice) {
    margin-bottom: 1rem;
  }
  .pairing-page :global(.instruction-card > div:first-of-type) {
    display: grid;
    gap: 0.25rem;
  }
  .pairing-page :global(.instruction-card small) {
    color: var(--muted);
  }
  .step-icon {
    width: 2.75rem;
    height: 2.75rem;
    display: grid;
    place-items: center;
    border-radius: 0.8rem;
    color: var(--link);
    background: color-mix(in srgb, var(--link) 12%, transparent);
  }
  .security-note {
    display: flex;
    gap: 0.75rem;
    padding: 0.9rem;
    border-radius: 0.8rem;
    background: var(--surface-inset);
  }
  .comparison {
    display: grid;
    justify-items: center;
    gap: 0.25rem;
    padding: 0.8rem;
    border: 1px solid var(--border);
    border-radius: 0.8rem;
  }
  .comparison strong {
    font-size: 1.7rem;
    letter-spacing: 0.18em;
    font-variant-numeric: tabular-nums;
  }
  .identity {
    display: flex;
    justify-content: center;
    gap: 0.5rem;
    color: var(--muted);
    font-family: var(--font-mono);
  }
  .qr-guidance {
    margin: -0.25rem 0 0;
    color: var(--muted);
    font-size: 0.82rem;
    line-height: 1.45;
    text-align: center;
  }
  .inline-success {
    color: var(--success);
    margin: 0 0 1rem;
  }
  .pairing-page :global(.pairing-exit) {
    margin-top: 1rem;
  }
  .pairing-page .page-header {
    min-height: 0;
    margin-bottom: 1.25rem;
  }
</style>
