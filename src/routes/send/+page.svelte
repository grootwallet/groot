<script lang="ts">
  import { locale } from '$lib/i18n';
  import { translate, localizedError } from '$lib/i18n-catalog';
  import {
    AlertTriangle,
    ArrowRight,
    Check,
    CircleDot,
    Copy,
    Cpu,
    Download,
    FileUp,
    Gauge,
    ExternalLink,
    LockKeyhole,
    QrCode,
    RefreshCw,
    ScanLine,
    Trash2,
    X
  } from '@lucide/svelte';
  import { onDestroy, onMount } from 'svelte';
  import LoadFailure from '$lib/components/LoadFailure.svelte';
  import { goto } from '$app/navigation';
  import { page } from '$app/state';
  import Button from '$lib/components/Button.svelte';
  import PermanentLabelEditor from '$lib/components/PermanentLabelEditor.svelte';
  import HardwareActionPrompt from '$lib/components/HardwareActionPrompt.svelte';
  import HardwareDeviceList from '$lib/components/HardwareDeviceList.svelte';
  import TransactionReviewDetails from '$lib/components/TransactionReviewDetails.svelte';
  import PasswordField from '$lib/components/PasswordField.svelte';
  import Modal from '$lib/components/Modal.svelte';
  import UrQrScanner from '$lib/components/UrQrScanner.svelte';
  import PaymentRequestQrScanner from '$lib/components/PaymentRequestQrScanner.svelte';
  import RecipientAddressModal from '$lib/components/RecipientAddressModal.svelte';
  import SendProgress from '$lib/components/SendProgress.svelte';
  import SignerSummary from '$lib/components/SignerSummary.svelte';
  import TrezorPinModal from '$lib/components/TrezorPinModal.svelte';
  import WarningNotice from '$lib/components/WarningNotice.svelte';
  import { psbtFilename, readTransferFile } from '$lib/transfer';
  import { copyText } from '$lib/clipboard';
  import { toast } from '$lib/stores/toasts';
  import {
    feeRate as asFeeRate,
    sats,
    walletService,
    WalletError,
    type AutomaticSelectionStrategy,
    type AccelerationQuote,
    type CpfpAccelerationQuote,
    type CoinSelection,
    type CoinSelectionPreview,
    type ExternalSignerWallet,
    type FeeEstimates,
    type HardwareDevice,
    type HardwareIdentity,
    type MultisigProposal,
    type PaymentProposal,
    type WalletErrorCode
  } from '$lib/wallet';
  import type { LabelSuggestion, Utxo } from '$lib/types';
  import { defaultConfig, networkName, transactionExplorerUrl } from '$lib/config';
  import {
    addressPrefixForNetwork,
    hasAddressPrefixForNetwork,
    normalizePermanentLabel
  } from '$lib/wallet/policy';
  import { compactAddress, compactIdentifier, groupAddressForDisplay } from '$lib/address-display';
  import {
    addressForHardwareDisplay,
    testnetAddressDisplayName
  } from '$lib/wallet/hardware-display';
  import { latestActiveProposal } from '$lib/wallet/proposal-resume';
  import {
    isCurrentMaxSpendResponse,
    matchingMaxSpendFee,
    validatedMaxSpendQuote,
    type MaxSpendQuote
  } from '$lib/wallet/max-spend-quote';
  import {
    permanentLabelsForSubmission,
    visibleLabelSuggestions,
    VISIBLE_LABEL_SUGGESTION_LIMIT
  } from '$lib/wallet/label-suggestions';
  import {
    accelerationOriginalConfirmed,
    accelerationUnavailableDescription,
    accelerationUnavailableTitle,
    coldcardDefaultFeeLimitExceededPercent
  } from '$lib/wallet/acceleration-presentation';
  import { hardwareDeviceStateLabel, type HardwareWalletMembership } from '$lib/hardware/discovery';
  import {
    automaticStrategyMessage,
    presentedCoinSelection,
    toggleManualCoin
  } from '$lib/wallet/coin-selection-presentation';
  import { discreetMode } from '$lib/privacy';
  import WalletSkeleton from '$lib/components/WalletSkeleton.svelte';
  import PermanentLabelTags from '$lib/components/PermanentLabelTags.svelte';
  import FeeSelector from '$lib/components/FeeSelector.svelte';
  import Amount from '$lib/components/Amount.svelte';
  import {
    amountInputValue,
    amountUnit,
    convertAmountInput,
    denomination,
    formatAmount,
    hasOnlyAmountInputCharacters,
    parseAmountInput,
    setDenomination
  } from '$lib/denomination';
  import { fly } from 'svelte/transition';
  import { useWalletShellContext } from '$lib/wallet/shell-context';

  import { requestAccelerationQuote } from '$lib/wallet/acceleration-quotes';
  import { createSendOperations } from '$lib/wallet/send-operations';

  const walletShell = useWalletShellContext();
  const sendOperations = createSendOperations(walletService, () => walletShell.selectedWalletId());
  const initialAcceleration: { txid: string; method: 'rbf' | 'cpfp' } | null = (() => {
    const method = page.url.searchParams.get('accelerate');
    const txid = page.url.searchParams.get('txid');
    if (!txid || (method !== 'rbf' && method !== 'cpfp')) return null;
    return { txid, method };
  })();

  let step = $state(1);
  let draftStep = $state<1 | 2>(1);
  let draftWalletId = '';
  let address = $state('');
  let label = $state('');
  let selectedLabels = $state<string[]>([]);
  let labelSuggestions = $state<LabelSuggestion[]>([]);
  let visibleSuggestions = $derived(
    visibleLabelSuggestions(labelSuggestions, label, VISIBLE_LABEL_SUGGESTION_LIMIT, selectedLabels)
  );
  let submissionLabels = $derived(permanentLabelsForSubmission(selectedLabels, label));
  let amount = $state('');
  let speed = $state('medium');
  let customFee = $state('');
  let passphrase = $state('');
  let credentialError = $state('');
  let retryAfterSeconds = $state(0);
  let retryTimer: ReturnType<typeof setInterval> | undefined;
  let broadcasting = $state(false);
  let savingPsbt = $state(false);
  let preparing = $state(false);
  let available = $state(0);
  let estimates = $state<FeeEstimates | null>(null);
  let feeLoading = $state(false);
  let feeChoiceRevision = 0;
  let feeEstimateError = $state('');
  let draftError = $state('');
  let savingDraft = $state(false);
  let paymentScanOpen = $state(false);
  let paymentScanError = $state('');
  let paymentRequestNotice = $state('');
  let hasPaymentDraft = $state(false);
  let discardDraftOpen = $state(false);
  let discardingDraft = $state(false);
  let discardDraftError = $state('');
  let suppressDraftSave = false;
  let proposal = $state<PaymentProposal | MultisigProposal | null>(null);
  let maxSpendQuote = $state<MaxSpendQuote | null>(null);
  let maxSpendActive = $state(false);
  let maxSpendRequestRevision = 0;
  let txid = $state('');
  let persistencePending = $state(false);
  let broadcastTxidCopied = $state(false);
  let broadcastExplorerError = $state('');
  let sentAmount = $state(0);
  let balanceSyncPending = $state(false);
  let accelerationMethod = $state<'rbf' | 'cpfp' | null>(initialAcceleration?.method ?? null);
  let accelerationRequest = $state<{ txid: string; method: 'rbf' | 'cpfp' } | null>(
    initialAcceleration
  );
  let accelerationLoading = $state(Boolean(initialAcceleration));
  let rbfQuote = $state<AccelerationQuote | null>(null);
  let cpfpQuote = $state<CpfpAccelerationQuote | null>(null);
  let accelerationQuoteFailed = $state(false);
  let accelerationConfirmed = $state(false);
  let accelerationQuoteRevision = 0;
  let accelerationQuoteTimer: ReturnType<typeof setTimeout> | undefined;
  let accelerationSyncPaused = false;
  let sendDestroyed = false;
  const broadcastExplorerUrl = $derived(
    txid ? transactionExplorerUrl(defaultConfig.network, txid) : null
  );
  let coins = $state<Utxo[]>([]);
  let selectedCoins = $state<string[]>([]);
  let showCoins = $state(false);
  let automaticStrategy = $state<AutomaticSelectionStrategy>('balanced');
  let selectionPreview = $state<CoinSelectionPreview | null>(null);
  let selectionPreviewRevision = 0;
  let externalWallet = $state<ExternalSignerWallet | null>(null);
  let signerSummaryReady = $state(false);
  let hardwareScanGeneration = 0;
  let externalSigner = $state(false),
    externalProposal = $state<MultisigProposal | null>(null),
    deviceOpen = $state(false),
    addressOpen = $state(false),
    changeAddressOpen = $state(false),
    hardwareAddressOpen = $state(false),
    hardwareChangeAddressOpen = $state(false),
    importOpen = $state(false),
    qrOpen = $state(false),
    qrScanOpen = $state(false),
    cancelOpen = $state(false),
    cancelError = $state(''),
    discardSignatureOpen = $state(false),
    discardSignatureError = $state(''),
    devices = $state<HardwareDevice[]>([]),
    deviceError = $state(''),
    imported = $state(''),
    urFrames = $state<string[]>([]),
    scannedFrames = $state<string[]>([]);
  let pinOpen = $state(false),
    pinBusy = $state(false),
    pinChallenge = $state(''),
    pinPositions = $state(''),
    pinError = $state(''),
    pinErrorCode = $state<WalletErrorCode | ''>(''),
    pinDevice = $state<HardwareDevice | null>(null);
  let importError = $state('');
  let hardwareAction = $state<'scan' | 'identify' | 'sign'>('scan');
  let identifiedDevices = $state<Record<string, HardwareIdentity>>({});
  let unrelatedDeviceIds = $state<string[]>([]);
  let hardwareAttentionSignal = $state(0),
    hardwareCancelRequested = $state(false);
  const selection = $derived<CoinSelection>(
    presentedCoinSelection(selectedCoins, automaticStrategy)
  );
  const automaticStrategyLabel = $derived(
    translate($locale, automaticStrategyMessage(automaticStrategy))
  );
  const frozenAmount = $derived(
    coins.filter((coin) => coin.frozen).reduce((total, coin) => total + coin.amount, 0)
  );
  const fees = $derived({
    slow: Number(estimates?.economy ?? 0),
    medium: Number(estimates?.standard ?? 0),
    fast: Number(estimates?.priority ?? 0)
  });
  const selectedFeeRate = $derived(
    speed === 'custom' ? Number(customFee || 0) : fees[speed as keyof typeof fees]
  );
  const customFeeValid = $derived(
    Number.isFinite(Number(customFee)) && Number(customFee) > 0 && Number(customFee) <= 10_000
  );
  const amountSats = $derived(parseAmountInput(amount, $denomination));
  const quotedMaxFee = $derived(
    matchingMaxSpendFee(maxSpendQuote, {
      recipient: address,
      feeRate: selectedFeeRate,
      coinSelection: selection,
      amount: amountSats
    })
  );
  const fee = $derived(
    Number(proposal?.fee ?? quotedMaxFee ?? Math.max(0, Math.round(selectedFeeRate * 141)))
  );
  const amountFeedback = $derived(
    !amount.trim()
      ? ''
      : !Number.isSafeInteger(amountSats) || amountSats <= 0
        ? 'Enter an amount greater than zero in the selected unit.'
        : amountSats + fee > available
          ? 'Amount plus fee exceeds your available balance.'
          : ''
  );
  const addressValid = $derived(hasAddressPrefixForNetwork(address, defaultConfig.network));
  const valid = $derived(
    addressValid &&
      submissionLabels.length > 0 &&
      Number.isSafeInteger(amountSats) &&
      amountSats > 0 &&
      amountSats + fee <= available &&
      selectedFeeRate > 0
  );
  const intentValid = $derived(addressValid && submissionLabels.length > 0);
  const progressStep = $derived<1 | 2 | 3>(step === 1 ? draftStep : 3);
  const signerItems = $derived(
    externalSigner && externalWallet
      ? [
          {
            label: externalWallet.signer.label,
            fingerprint: externalWallet.signer.fingerprint,
            detail: externalWallet.signer.deviceType ?? 'External hardware signer'
          }
        ]
      : [{ label: 'Groot app', detail: 'Software signer · This device', software: true }]
  );
  const hardwareSignerIdentity = $derived(externalWallet?.signer.deviceType ?? '');
  const hardwareQrTransferAvailable = $derived(
    !externalSigner || !/ledger/i.test(hardwareSignerIdentity)
  );
  const hardwareTestnetAddressDevice = $derived(
    proposal?.recipientTestnetAlias ? testnetAddressDisplayName(hardwareSignerIdentity) : null
  );
  const hardwareRecipient = $derived(
    addressForHardwareDisplay(
      proposal?.recipient ?? '',
      proposal?.recipientTestnetAlias,
      hardwareSignerIdentity
    )
  );
  const hardwareChangeAddress = $derived(
    addressForHardwareDisplay(
      proposal?.changeAddresses[0] ?? '',
      proposal?.changeTestnetAliases[0],
      hardwareSignerIdentity
    )
  );
  const coldcardCpfpFeePercent = $derived.by(() => {
    if (proposal?.acceleration?.method !== 'cpfp' || !/coldcard/i.test(hardwareSignerIdentity))
      return null;
    const outputValue = Number(proposal.amount) + Number(proposal.change);
    return coldcardDefaultFeeLimitExceededPercent(Number(proposal.fee), outputValue);
  });

  $effect(() => {
    const outpoints = selectedCoins;
    const target = Number.isSafeInteger(amountSats) && amountSats > 0 ? amountSats : 0;
    const revision = ++selectionPreviewRevision;
    if (!outpoints.length) {
      selectionPreview = null;
      return;
    }
    selectionPreview = null;
    const timer = window.setTimeout(() => {
      void walletService
        .previewCoinSelection(outpoints, sats(target))
        .then((preview) => {
          if (revision === selectionPreviewRevision) selectionPreview = preview;
        })
        .catch(() => {
          if (revision === selectionPreviewRevision) selectionPreview = null;
        });
    }, 200);
    return () => window.clearTimeout(timer);
  });

  let walletLoadError = $state('');
  let walletLoading = $state(true);
  let walletLoadGeneration = 0;
  let nextPaymentRequested = false;
  onMount(() => {
    if (initialAcceleration) {
      void walletShell.pauseAutomaticSync().then(() => {
        if (sendDestroyed) {
          walletShell.resumeAutomaticSync();
          return;
        }
        accelerationSyncPaused = true;
        void loadWallet();
      });
    } else {
      void loadWallet();
    }
    return walletService.subscribe((event) => {
      if (
        event.type !== 'wallet_updated' ||
        event.walletKind === 'multisig' ||
        event.walletId !== walletShell.selectedWalletId()
      )
        return;
      if (
        !accelerationConfirmed &&
        accelerationOriginalConfirmed(
          accelerationRequest?.txid ?? proposal?.acceleration?.originalTxid,
          event.snapshot.transactions
        )
      ) {
        markAccelerationConfirmed();
        toast({
          title: translate($locale, 'Transaction already confirmed'),
          description: translate(
            $locale,
            proposal
              ? 'The original transaction is confirmed. Discard this obsolete proposal; your confirmed payment is unchanged.'
              : 'No fee increase is needed. You can return to Overview.'
          ),
          tone: 'success'
        });
      }
    });
  });
  function markAccelerationConfirmed() {
    if (deviceOpen && broadcasting) {
      void walletService.cancelHardwareOperations(true).catch((cause) => {
        cancelError = localizedError(cause, $locale);
      });
    }
    accelerationConfirmed = true;
    if (proposal) step = 2;
    passphrase = '';
    importOpen = false;
    qrScanOpen = false;
    deviceOpen = false;
    hardwareCancelRequested = true;
  }
  async function savedProposal(proposalId: string | null) {
    if (externalSigner) {
      const proposals = await walletService.externalSignerProposals();
      return proposalId
        ? (proposals.find((item) => item.proposalId === proposalId) ?? null)
        : latestActiveProposal(proposals);
    }
    const proposals = await walletService.paymentProposals();
    return proposalId
      ? (proposals.find((item) => item.proposalId === proposalId) ?? null)
      : (proposals[0] ?? null);
  }
  function restoreProposal(active: PaymentProposal | MultisigProposal) {
    externalProposal = 'canFinalize' in active ? active : null;
    proposal = active;
    address = active.recipient;
    selectedLabels = active.labels ?? [active.label];
    label = '';
    amount = String(active.amount);
    step = externalProposal?.canFinalize ? 3 : 2;
  }
  async function loadFeeEstimates(current: () => boolean) {
    const feeChoice = feeChoiceRevision;
    feeLoading = true;
    feeEstimateError = '';
    const result = await sendOperations.estimateFees(current);
    if (!result) return;
    feeLoading = false;
    if (result.status === 'ready') {
      estimates = result.value;
    } else {
      feeEstimateError = localizedError(
        result.cause,
        $locale,
        'Bitcoin Core fee estimates are unavailable.'
      );
      if (!hasPaymentDraft && feeChoice === feeChoiceRevision) speed = 'custom';
      toast({
        title: 'Fee estimates unavailable',
        description: feeEstimateError,
        tone: 'warning'
      });
    }
  }
  async function loadWallet() {
    const generation = ++walletLoadGeneration;
    let walletId = walletShell.selectedWalletId();
    const current = () => {
      const selected = walletShell.selectedWalletId();
      return (
        !sendDestroyed &&
        generation === walletLoadGeneration &&
        (!walletId || !selected || walletId === selected)
      );
    };
    const params = page.url.searchParams;
    const requestedProposalId = params.get('proposal');
    const acceleration = params.get('accelerate');
    const accelerationTxid = params.get('txid');
    const acceleratedEntry =
      accelerationTxid && (acceleration === 'rbf' || acceleration === 'cpfp');
    let dataLoaded = false;
    walletLoadError = '';
    walletLoading = true;
    if (accelerationRequest) accelerationQuoteFailed = false;
    try {
      const shellWallets = walletShell.profiles();
      const shellSelectedWalletId = walletShell.selectedWalletId();
      const registry =
        shellWallets.length && shellSelectedWalletId
          ? { wallets: shellWallets, selectedWalletId: shellSelectedWalletId }
          : await walletService.profiles();
      if (!current()) return;
      walletId = registry.selectedWalletId;
      externalSigner =
        registry.wallets.find((profile) => profile.id === registry.selectedWalletId)?.kind ===
        'watch_only';
      draftWalletId = registry.selectedWalletId ?? '';
      // Saved public identity is independent of the expensive coin snapshot.
      // It never asserts that a physical device is currently connected.
      const identity = externalSigner
        ? walletService.externalSignerWallet().then((value) => {
            if (!current()) return;
            externalWallet = value;
            signerSummaryReady = true;
          })
        : Promise.resolve().then(() => {
            if (current()) signerSummaryReady = true;
          });
      // The persisted review already includes its amount, fee and inputs.
      // Only saved acceleration proposals need transaction history to tell
      // whether the original has confirmed.
      const explicitResume = requestedProposalId && !acceleratedEntry;
      const [requestedProposal] = explicitResume
        ? await Promise.all([savedProposal(requestedProposalId), identity])
        : [null];
      if (!current()) return;
      if (requestedProposal && !requestedProposal.acceleration) {
        if (draftWalletId) await walletService.clearPaymentDraft(draftWalletId);
        if (current()) restoreProposal(requestedProposal);
        return;
      }
      if (acceleratedEntry) await walletService.sync().catch(() => undefined);
      if (!current()) return;
      const [snapshot] = await Promise.all([walletService.snapshot(), identity]);
      if (!current()) return;
      dataLoaded = true;
      coins = snapshot.utxos;
      labelSuggestions = snapshot.labelSuggestions;
      const requested = params.get('coins')?.split(',').filter(Boolean) ?? [];
      selectedCoins = requested.filter((outpoint) =>
        snapshot.utxos.some((coin) => coin.outpoint === outpoint && !coin.frozen)
      );
      available = snapshot.utxos
        .filter(
          (coin) => !coin.frozen && (!selectedCoins.length || selectedCoins.includes(coin.outpoint))
        )
        .reduce((total, coin) => total + coin.amount, 0);
      if (accelerationTxid && (acceleration === 'rbf' || acceleration === 'cpfp')) {
        accelerationMethod = acceleration;
        accelerationRequest = { txid: accelerationTxid, method: acceleration };
        await loadFeeEstimates(current);
        if (!current()) return;
        if (acceleration === 'rbf') {
          const quote = await walletService.quoteRbf(accelerationTxid);
          if (!current()) return;
          rbfQuote = quote;
          customFee = String(rbfQuote.targetFeeRate);
          speed = 'custom';
          accelerationQuoteFailed = false;
        } else if (estimates) {
          const quote = await walletService.quoteCpfp(accelerationTxid);
          if (!current()) return;
          cpfpQuote = quote;
          customFee = String(cpfpQuote.targetFeeRate);
          speed = 'custom';
          accelerationQuoteFailed = false;
        } else {
          customFee = '';
        }
      } else if (!nextPaymentRequested) {
        const active = explicitResume ? requestedProposal : await savedProposal(null);
        if (!current()) return;
        if (active) {
          if (draftWalletId) await walletService.clearPaymentDraft(draftWalletId);
          if (!current()) return;
          restoreProposal(active);
        }
      }
      if (
        accelerationOriginalConfirmed(
          accelerationRequest?.txid ?? proposal?.acceleration?.originalTxid,
          snapshot.transactions
        )
      ) {
        markAccelerationConfirmed();
      }
      if (!proposal && !accelerationRequest) {
        const savedDraft = draftWalletId ? await walletService.paymentDraft(draftWalletId) : null;
        if (!current()) return;
        if (savedDraft?.kind === 'single_key') {
          hasPaymentDraft = true;
          address = savedDraft.address;
          selectedLabels = savedDraft.labels;
          label = '';
          amount = savedDraft.amount;
          draftStep = savedDraft.stage;
          speed = savedDraft.speed;
          customFee = savedDraft.customFee;
          automaticStrategy = savedDraft.automaticStrategy;
          if (!requested.length) {
            selectedCoins = savedDraft.selectedCoins.filter((outpoint) =>
              snapshot.utxos.some((coin) => coin.outpoint === outpoint && !coin.frozen)
            );
          }
          available = snapshot.utxos
            .filter(
              (coin) =>
                !coin.frozen && (!selectedCoins.length || selectedCoins.includes(coin.outpoint))
            )
            .reduce((total, coin) => total + coin.amount, 0);
        }
        void loadFeeEstimates(current);
      }
    } catch (cause) {
      if (!current()) return;
      walletLoadError =
        accelerationRequest && dataLoaded
          ? ''
          : localizedError(cause, $locale, 'The wallet data could not be read.');
      const description = accelerationRequest
        ? accelerationUnavailableDescription(accelerationRequest.method, cause, $locale)
        : cause instanceof WalletError && cause.code === 'insufficient_funds'
          ? `The amount plus network fee exceeds the ${selectedCoins.length ? 'selected coin balance' : 'available balance'}.`
          : localizedError(cause, $locale);
      if (accelerationRequest) {
        accelerationQuoteFailed = true;
        feeEstimateError = description ?? 'Could not prepare fee acceleration.';
      } else {
        toast({ title: 'Could not load wallet', description, tone: 'danger' });
      }
    } finally {
      if (current()) {
        accelerationLoading = false;
        walletLoading = false;
      }
    }
  }

  onDestroy(() => {
    if (!suppressDraftSave && !savingDraft) void saveCurrentDraft();
    sendOperations.dispose();
    sendDestroyed = true;
    ++walletLoadGeneration;
    accelerationQuoteRevision += 1;
    if (accelerationQuoteTimer) clearTimeout(accelerationQuoteTimer);
    hardwareScanGeneration += 1;
    passphrase = '';
    pinPositions = '';
    pinChallenge = '';
    if (retryTimer) clearInterval(retryTimer);
    if (accelerationSyncPaused) walletShell.resumeAutomaticSync();
  });

  function startRetryCountdown(seconds: number) {
    retryAfterSeconds = Math.max(1, Math.ceil(seconds));
    credentialError = `Too many incorrect attempts. Try again in ${retryAfterSeconds} seconds.`;
    if (retryTimer) clearInterval(retryTimer);
    retryTimer = setInterval(() => {
      retryAfterSeconds = Math.max(0, retryAfterSeconds - 1);
      if (retryAfterSeconds > 0) {
        credentialError = `Too many incorrect attempts. Try again in ${retryAfterSeconds} seconds.`;
        return;
      }
      if (retryTimer) clearInterval(retryTimer);
      retryTimer = undefined;
      credentialError = '';
    }, 1_000);
  }

  async function saveCurrentDraft(stage: 1 | 2 = draftStep) {
    if (
      walletLoading ||
      walletLoadError ||
      suppressDraftSave ||
      !draftWalletId ||
      proposal ||
      !addressValid ||
      submissionLabels.length === 0
    )
      return;
    const result = await sendOperations.saveDraft({
      kind: 'single_key',
      walletId: draftWalletId,
      address,
      labels: [...submissionLabels],
      amount,
      stage,
      selectedCoins: [...selectedCoins],
      automaticStrategy,
      speed,
      customFee
    });
    if (result?.status === 'ready') hasPaymentDraft = true;
    return result;
  }

  async function confirmDiscardPaymentDraft() {
    if (!hasPaymentDraft || proposal || discardingDraft || savingDraft || !draftWalletId) return;
    discardingDraft = true;
    discardDraftError = '';
    // Leaving while this request is pending must not save the discarded draft again.
    suppressDraftSave = true;
    const result = await sendOperations.discardDraft(draftWalletId);
    if (!result) return;
    discardingDraft = false;
    if (result.status === 'ready') {
      hasPaymentDraft = false;
      discardDraftOpen = false;
      toast({
        title: translate($locale, 'Payment draft discarded'),
        description: translate(
          $locale,
          'The unfinished payment was removed. No transaction was created.'
        ),
        tone: 'success'
      });
      try {
        await goto('/');
      } catch (cause) {
        if (!sendDestroyed && draftWalletId === walletShell.selectedWalletId()) {
          toast({
            title: 'Could not open wallet',
            description: localizedError(cause, $locale),
            tone: 'danger'
          });
        }
      }
    } else {
      suppressDraftSave = false;
      discardDraftError = localizedError(
        result.cause,
        $locale,
        'The payment draft could not be discarded.'
      );
      toast({
        title: 'Could not discard payment draft',
        description: discardDraftError,
        tone: 'danger'
      });
    }
  }

  async function prepare() {
    if (!valid) return;
    preparing = true;
    try {
      proposal = await walletService.preparePayment(
        address,
        submissionLabels,
        sats(amountSats),
        asFeeRate(selectedFeeRate),
        selection
      );
      if (draftWalletId) {
        await walletService.clearPaymentDraft(draftWalletId);
        hasPaymentDraft = false;
      }
      if (externalSigner)
        externalProposal =
          (await walletService.externalSignerProposals()).find(
            (item) => item.proposalId === proposal?.proposalId
          ) ?? null;
      step = 2;
    } catch (cause) {
      toast({
        title: 'Could not prepare payment',
        description: localizedError(cause, $locale),
        tone: 'danger'
      });
    } finally {
      preparing = false;
    }
  }

  async function useMaxAmount(requestedFeeRate = selectedFeeRate, announce = true) {
    if (!addressValid || requestedFeeRate <= 0) return;
    const requestRevision = ++maxSpendRequestRevision;
    const request = {
      recipient: address,
      feeRate: requestedFeeRate,
      coinSelection:
        selection.mode === 'manual'
          ? { mode: 'manual' as const, outpoints: [...selection.outpoints] }
          : { mode: 'auto' as const, strategy: selection.strategy }
    };
    try {
      const maximum = await walletService.maxSpend(
        request.recipient,
        asFeeRate(request.feeRate),
        request.coinSelection
      );
      if (
        !isCurrentMaxSpendResponse(requestRevision, maxSpendRequestRevision, request, {
          recipient: address,
          feeRate: selectedFeeRate,
          coinSelection: selection
        })
      )
        return;
      const quote = validatedMaxSpendQuote(maximum, request);
      if (!quote) throw new Error('Native maximum-spend quote was invalid.');
      maxSpendQuote = quote;
      maxSpendActive = true;
      amount = amountInputValue(quote.amount, $denomination);
      if (announce) {
        toast({
          title: 'Maximum spendable amount selected',
          description:
            frozenAmount > 0
              ? 'Frozen coins remain in this wallet. Unfreeze them first to include them.'
              : 'The amount uses all spendable coins after the network fee.',
          tone: 'success'
        });
      }
    } catch (cause) {
      toast({
        title: 'Maximum unavailable',
        description: localizedError(cause, $locale),
        tone: 'danger'
      });
    }
  }

  function toggleAmountInputDenomination() {
    const next = $denomination === 'btc' ? 'sats' : 'btc';
    const converted = convertAmountInput(amount, $denomination, next);
    if (converted === null) return;
    amount = converted;
    setDenomination(next);
  }

  function updateFeeRate(rate: number) {
    feeChoiceRevision += 1;
    const refreshMaximum = maxSpendActive;
    const match = Object.entries(fees).find(([, value]) => value > 0 && value === rate);
    if (match) speed = match[0];
    else {
      speed = 'custom';
      customFee = rate ? String(rate) : '';
    }
    if (refreshMaximum && Number.isFinite(rate) && rate > 0) void useMaxAmount(rate, false);
  }

  async function refreshAccelerationQuote(revision = ++accelerationQuoteRevision) {
    const request = accelerationRequest;
    if (!request || !customFeeValid) return;
    const result = await requestAccelerationQuote(
      walletService,
      request,
      asFeeRate(Number(customFee)),
      () =>
        revision === accelerationQuoteRevision &&
        accelerationRequest?.txid === request.txid &&
        accelerationRequest.method === request.method
    );
    if (!result) return;
    if (result.status === 'failed') {
      if (result.cause instanceof WalletError && result.cause.code === 'transaction_confirmed') {
        markAccelerationConfirmed();
        return;
      }
      accelerationQuoteFailed = true;
      feeEstimateError = accelerationUnavailableDescription(request.method, result.cause, $locale);
      return;
    }
    if (result.method === 'rbf') rbfQuote = result.quote;
    else cpfpQuote = result.quote;
    customFee = String(result.quote.targetFeeRate);
    feeEstimateError = '';
    accelerationQuoteFailed = false;
  }

  function scheduleAccelerationQuote() {
    const revision = ++accelerationQuoteRevision;
    if (accelerationQuoteTimer) clearTimeout(accelerationQuoteTimer);
    accelerationQuoteTimer = undefined;
    feeEstimateError = '';
    accelerationQuoteFailed = false;
    if (!customFeeValid) return;
    accelerationQuoteTimer = setTimeout(() => {
      accelerationQuoteTimer = undefined;
      void refreshAccelerationQuote(revision);
    }, 240);
  }

  async function prepareCustomAcceleration() {
    if (accelerationConfirmed) return;
    const request = accelerationRequest;
    if (!request || !customFeeValid) return;
    preparing = true;
    try {
      const selectedFeeRate = asFeeRate(Number(customFee));
      accelerationQuoteFailed = false;
      proposal = await walletService.prepareAcceleration(
        request.txid,
        request.method,
        selectedFeeRate
      );
      address = proposal.recipient;
      selectedLabels = proposal.labels ?? [proposal.label];
      label = '';
      amount = String(proposal.amount);
      if (externalSigner)
        externalProposal =
          (await walletService.externalSignerProposals()).find(
            (item) => item.proposalId === proposal?.proposalId
          ) ?? null;
      accelerationRequest = null;
      step = 2;
    } catch (cause) {
      if (cause instanceof WalletError && cause.code === 'transaction_confirmed') {
        markAccelerationConfirmed();
        return;
      }
      accelerationQuoteFailed = true;
      feeEstimateError = accelerationUnavailableDescription(request.method, cause, $locale);
      toast({
        title: accelerationUnavailableTitle(request.method),
        description: feeEstimateError,
        tone: 'warning'
      });
    } finally {
      preparing = false;
    }
  }

  function useAutomatic() {
    selectedCoins = [];
    showCoins = false;
    available = coins
      .filter((coin) => !coin.frozen)
      .reduce((total, coin) => total + coin.amount, 0);
  }
  function toggleCoin(outpoint: string, checked: boolean) {
    selectedCoins = toggleManualCoin(selectedCoins, outpoint, checked);
    available = coins
      .filter((coin) => !coin.frozen && selectedCoins.includes(coin.outpoint))
      .reduce((total, coin) => total + coin.amount, 0);
  }

  async function broadcast() {
    if (accelerationConfirmed || retryAfterSeconds > 0) return;
    if (!passphrase || !proposal) return;
    credentialError = '';
    broadcasting = true;
    try {
      let result;
      if (externalSigner) {
        result = await walletService.broadcastExternalSignerProposal(
          proposal.proposalId,
          externalProposal?.psbt ?? '',
          passphrase
        );
      } else {
        if (!('reviewBinding' in proposal))
          throw new WalletError('proposal_mismatch', 'The payment changed after review.');
        result = await walletService.signAndBroadcast(
          proposal.proposalId,
          proposal.reviewBinding,
          passphrase
        );
      }
      txid = result.txid;
      persistencePending = result.persistencePending === true;
      if (persistencePending) toast({ title: 'Local recording pending', tone: 'warning' });
      sentAmount = Number(proposal.amount);
      balanceSyncPending = result.syncPending;
      if (result.snapshot) available = result.snapshot.balance.total;
      passphrase = '';
      step = 4;
    } catch (cause) {
      if (cause instanceof WalletError && cause.code === 'transaction_confirmed') {
        markAccelerationConfirmed();
        return;
      }
      if (cause instanceof WalletError && cause.code === 'rate_limited') {
        const messageSeconds = Number(cause.message.match(/(\d+)\s+seconds?/)?.[1] ?? 0);
        startRetryCountdown(cause.details?.retryAfterSeconds ?? messageSeconds ?? 1);
      } else {
        credentialError = localizedError(cause, $locale, 'Could not sign or broadcast.');
      }
      passphrase = '';
    } finally {
      broadcasting = false;
    }
  }
  async function startNextPayment() {
    nextPaymentRequested = true;
    step = 1;
    draftStep = 1;
    address = '';
    label = '';
    selectedLabels = [];
    amount = '';
    passphrase = '';
    proposal = null;
    externalProposal = null;
    txid = '';
    sentAmount = 0;
    balanceSyncPending = false;
    persistencePending = false;
    accelerationMethod = null;
    accelerationRequest = null;
    broadcastExplorerError = '';
    if (accelerationSyncPaused) {
      walletShell.resumeAutomaticSync();
      accelerationSyncPaused = false;
    }
    walletLoading = true;
    if (page.url.search) await goto('/send', { replaceState: true });
    if (!sendDestroyed) await loadWallet();
  }
  async function copyBroadcastTxid() {
    if (!txid) return;
    try {
      await copyText(txid, 'identifier');
      broadcastTxidCopied = true;
      toast({ title: 'Transaction ID copied', tone: 'success' });
      setTimeout(() => (broadcastTxidCopied = false), 1_500);
    } catch {
      toast({ title: 'Copy failed', tone: 'danger' });
    }
  }
  async function openBroadcastExplorer() {
    if (!txid || !broadcastExplorerUrl) return;
    broadcastExplorerError = '';
    try {
      await walletService.openTransactionExplorer(txid);
    } catch (cause) {
      broadcastExplorerError = localizedError(
        cause,
        $locale,
        'The system browser could not open the explorer.'
      );
      toast({
        title: translate($locale, 'Could not open explorer'),
        description: broadcastExplorerError,
        tone: 'danger'
      });
    }
  }
  function clearSigningTransportError() {
    importError = '';
    credentialError = '';
  }
  function openPsbtImport() {
    imported = '';
    clearSigningTransportError();
    importOpen = true;
  }
  function closePsbtImport() {
    if (broadcasting) return;
    const durableError = importError;
    imported = '';
    importOpen = false;
    importError = durableError;
    credentialError = durableError;
  }
  async function redirectExpiredHardwareSession(cause?: unknown): Promise<boolean> {
    if (cause && (!(cause instanceof WalletError) || cause.code !== 'wallet_locked')) return false;
    hardwareScanGeneration += 1;
    broadcasting = false;
    deviceOpen = false;
    pinOpen = false;
    pinChallenge = '';
    pinPositions = '';
    pinDevice = null;
    deviceError = '';
    toast({
      title: 'Wallet locked',
      description: 'Your session expired. Unlock this wallet before using a hardware signer.'
    });
    await goto('/unlock');
    return true;
  }
  async function hardwareSessionIsUnlocked(): Promise<boolean> {
    try {
      if ((await walletService.session()).unlocked) return true;
      await redirectExpiredHardwareSession();
      return false;
    } catch (cause) {
      if (await redirectExpiredHardwareSession(cause)) return false;
      deviceError = localizedError(cause, $locale, 'Could not verify the wallet session.');
      return false;
    }
  }
  async function scanHardware() {
    if (accelerationConfirmed) return;
    if (!(await hardwareSessionIsUnlocked())) return;
    const releaseHardwareReview = walletShell.beginHardwareReview();
    const generation = ++hardwareScanGeneration;
    identifiedDevices = {};
    unrelatedDeviceIds = [];
    clearSigningTransportError();
    deviceOpen = true;
    hardwareAction = 'scan';
    broadcasting = true;
    deviceError = '';
    try {
      const discovered = await walletService.listHardwareDevices();
      if (generation !== hardwareScanGeneration || !deviceOpen) return;
      devices = discovered;
    } catch (cause) {
      if (generation !== hardwareScanGeneration) return;
      if (await redirectExpiredHardwareSession(cause)) return;
      devices = [];
      deviceError = localizedError(cause, $locale, 'Could not find hardware.');
    } finally {
      releaseHardwareReview();
      if (generation === hardwareScanGeneration) broadcasting = false;
    }
  }
  function closeHardwareScan() {
    if (broadcasting && hardwareAction !== 'scan') {
      hardwareCancelRequested = true;
      hardwareAttentionSignal += 1;
      return;
    }
    hardwareScanGeneration += 1;
    identifiedDevices = {};
    unrelatedDeviceIds = [];
    broadcasting = false;
    deviceOpen = false;
    void walletService.cancelHardwareOperations(true).catch((cause) => {
      const description = localizedError(cause, $locale, 'Could not stop the hardware scan.');
      deviceError = description;
      toast({
        title: translate($locale, 'Could not stop hardware scan'),
        description,
        tone: 'danger'
      });
    });
  }
  async function startHardwarePin(device: HardwareDevice) {
    const releaseHardwareReview = walletShell.beginHardwareReview();
    let continueWithoutPin = false;
    pinBusy = true;
    deviceError = '';
    pinError = '';
    pinErrorCode = '';
    pinPositions = '';
    pinChallenge = '';
    pinDevice = device;
    deviceOpen = false;
    pinOpen = true;
    try {
      const prompt = await walletService.promptHardwarePin(device.id);
      if (!prompt.pinRequired) {
        pinOpen = false;
        pinDevice = null;
        deviceOpen = true;
        continueWithoutPin = true;
      } else {
        pinChallenge = prompt.challengeId ?? '';
      }
    } catch (cause) {
      if (await redirectExpiredHardwareSession(cause)) return;
      pinErrorCode = cause instanceof WalletError ? cause.code : 'internal_error';
      pinError = localizedError(cause, $locale, 'Could not start the PIN matrix.');
    } finally {
      releaseHardwareReview();
      pinBusy = false;
    }
    if (continueWithoutPin) await signHardware(device, true);
  }
  async function submitHardwarePin() {
    if (!pinChallenge || !pinPositions || pinBusy) return;
    if (!pinDevice) return;
    const releaseHardwareReview = walletShell.beginHardwareReview();
    pinBusy = true;
    pinError = '';
    pinErrorCode = '';
    const positions = pinPositions;
    const unlockedDevice: HardwareDevice = {
      ...pinDevice,
      status: 'ready',
      message: 'Unlocked. Select this signer to continue.'
    };
    pinPositions = '';
    try {
      await walletService.sendHardwarePin(pinChallenge, positions);
      pinChallenge = '';
      pinOpen = false;
      pinDevice = null;
      devices = devices.map((device) =>
        device.id === unlockedDevice.id ? unlockedDevice : device
      );
      toast({ title: 'Hardware signer unlocked', tone: 'success' });
      deviceOpen = true;
      await signHardware(unlockedDevice, true);
    } catch (cause) {
      if (await redirectExpiredHardwareSession(cause)) return;
      pinChallenge = '';
      pinErrorCode = cause instanceof WalletError ? cause.code : 'internal_error';
      pinError = localizedError(cause, $locale, 'Trezor did not accept that matrix entry.');
    } finally {
      releaseHardwareReview();
      pinBusy = false;
    }
  }
  async function signHardware(device: HardwareDevice, pinReady = false) {
    if (accelerationConfirmed || broadcasting) return;
    if (!proposal || !externalProposal) return;
    if (unrelatedDeviceIds.includes(device.id)) return;
    if (device.action === 'prompt_pin' && !pinReady && !identifiedDevices[device.id]) {
      await startHardwarePin(device);
      return;
    }
    if (!identifiedDevices[device.id]) {
      await identifyHardware(device);
      return;
    }
    const releaseHardwareReview = walletShell.beginHardwareReview();
    hardwareAction = 'sign';
    hardwareCancelRequested = false;
    broadcasting = true;
    deviceError = '';
    try {
      externalProposal = await walletService.signExternalWithHardware(
        proposal.proposalId,
        device.id,
        externalProposal.psbt
      );
      deviceOpen = false;
      toast({ title: 'Hardware signature added', tone: 'success' });
    } catch (cause) {
      if (await redirectExpiredHardwareSession(cause)) return;
      deviceOpen = !hardwareCancelRequested && !accelerationConfirmed;
      deviceError = hardwareCancelRequested
        ? ''
        : localizedError(cause, $locale, 'Hardware signing failed.');
    } finally {
      releaseHardwareReview();
      broadcasting = false;
      hardwareCancelRequested = false;
    }
  }
  async function identifyHardware(device: HardwareDevice) {
    const releaseHardwareReview = walletShell.beginHardwareReview();
    const generation = hardwareScanGeneration;
    hardwareAction = 'identify';
    broadcasting = true;
    deviceError = '';
    try {
      const identity = await walletService.identifySavedHardwareDevice(device.id);
      if (generation !== hardwareScanGeneration || !deviceOpen) return;
      identifiedDevices = { ...identifiedDevices, [device.id]: identity };
      toast({
        title: 'Signer identified',
        description: translate($locale, '{signer} is ready.', { signer: identity.label }),
        tone: 'success'
      });
    } catch (cause) {
      if (generation !== hardwareScanGeneration) return;
      if (await redirectExpiredHardwareSession(cause)) return;
      if (cause instanceof WalletError && cause.code === 'unknown_signer') {
        unrelatedDeviceIds = [...unrelatedDeviceIds, device.id];
        deviceError = 'This signer is not part of this wallet.';
      } else {
        deviceError = localizedError(cause, $locale, 'Could not identify this signer.');
      }
    } finally {
      releaseHardwareReview();
      broadcasting = false;
    }
  }
  async function importSigned() {
    if (accelerationConfirmed) return;
    if (!proposal || !externalProposal || !imported.trim()) return;
    broadcasting = true;
    credentialError = '';
    importError = '';
    try {
      externalProposal = await walletService.importExternalSignerProposal(
        proposal.proposalId,
        externalProposal.psbt,
        imported
      );
      imported = '';
      importOpen = false;
      toast({ title: 'Signed PSBT validated', tone: 'success' });
    } catch (cause) {
      importError = localizedError(cause, $locale, 'Signed PSBT was rejected.');
      credentialError = importError;
      toast({ title: 'Signed PSBT rejected', description: importError, tone: 'danger' });
    } finally {
      broadcasting = false;
    }
  }
  async function loadSignedFile(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    importError = '';
    credentialError = '';
    try {
      imported = await readTransferFile(file);
    } catch (cause) {
      importError = localizedError(cause, $locale, 'Could not read PSBT.');
      credentialError = importError;
      toast({ title: 'Could not read PSBT', description: importError, tone: 'danger' });
    }
  }
  async function showPsbtQr() {
    if (accelerationConfirmed) return;
    if (!externalProposal) return;
    clearSigningTransportError();
    broadcasting = true;
    try {
      urFrames = await walletService.encodePsbtUr(externalProposal.psbt);
      qrOpen = true;
    } catch (cause) {
      credentialError = localizedError(cause, $locale, 'Could not encode the PSBT QR.');
    } finally {
      broadcasting = false;
    }
  }
  async function saveExternalPsbt() {
    if (!externalProposal || savingPsbt) return;
    clearSigningTransportError();
    savingPsbt = true;
    try {
      const saved = await walletService.savePsbt(
        psbtFilename(externalProposal.proposalId, externalProposal.signed),
        externalProposal.psbt
      );
      if (saved.saved)
        toast({
          title: externalProposal.signed ? 'Signed PSBT saved' : 'PSBT saved',
          description: externalProposal.signed
            ? 'The signed transaction was saved to the selected file.'
            : 'The unsigned transaction was saved to the selected file.',
          tone: 'success',
          action:
            saved.revealToken && saved.revealLabel
              ? {
                  label: saved.revealLabel,
                  run: async () => {
                    try {
                      await walletService.revealSavedFile(saved.revealToken!);
                    } catch (cause) {
                      toast({
                        title: 'Could not show saved PSBT',
                        description: localizedError(cause, $locale),
                        tone: 'danger'
                      });
                    }
                  }
                }
              : undefined
        });
    } catch (cause) {
      credentialError = localizedError(cause, $locale, 'Could not save the PSBT.');
      toast({ title: 'Could not save PSBT', description: credentialError, tone: 'danger' });
    } finally {
      savingPsbt = false;
    }
  }
  async function confirmCancelProposal() {
    if (!proposal || broadcasting || (externalSigner && !externalProposal)) return;
    broadcasting = true;
    cancelError = '';
    try {
      if (externalSigner) await walletService.cancelExternalSignerProposal(proposal.proposalId);
      else await walletService.cancelPaymentProposal(proposal.proposalId);
      suppressDraftSave = true;
      proposal = null;
      externalProposal = null;
      address = '';
      label = '';
      amount = '';
      passphrase = '';
      step = 1;
      draftStep = 1;
      cancelOpen = false;
      toast({
        title: translate(
          $locale,
          accelerationConfirmed ? 'Proposal discarded' : 'Payment canceled'
        ),
        description: 'The transaction and any collected signatures were discarded.'
      });
      await goto('/');
    } catch (cause) {
      cancelError = localizedError(cause, $locale, 'The payment could not be canceled.');
    } finally {
      broadcasting = false;
    }
  }
  async function confirmDiscardExternalSignature() {
    if (!proposal || !externalProposal || broadcasting) return;
    broadcasting = true;
    discardSignatureError = '';
    try {
      externalProposal = await walletService.discardExternalSignerSignature(
        proposal.proposalId,
        externalProposal.psbt
      );
      discardSignatureOpen = false;
      toast({
        title: 'Local signature discarded',
        description: 'The transaction details are unchanged and ready for hardware signing again.',
        tone: 'success'
      });
    } catch (cause) {
      discardSignatureError = localizedError(
        cause,
        $locale,
        'The local signature could not be discarded.'
      );
    } finally {
      broadcasting = false;
    }
  }
  async function receiveUrFrame(frame: string) {
    if (scannedFrames.includes(frame)) return;
    scannedFrames = [...scannedFrames, frame];
    try {
      imported = await walletService.decodePsbtUr(scannedFrames);
      qrScanOpen = false;
      await importSigned();
    } catch (cause) {
      const message = localizedError(cause, $locale, '');
      if (!message.includes('Keep scanning'))
        credentialError = message || 'The QR frame was rejected.';
    }
  }
  async function receivePaymentRequest(value: string) {
    paymentScanError = '';
    try {
      const request = await walletService.inspectPaymentRequest(value);
      if (request.payjoin) {
        throw new WalletError(
          'invalid_payment_request',
          'This request requires Payjoin, which this Groot release cannot safely complete. Ask the recipient for a standard Bitcoin payment request instead.'
        );
      }
      address = request.address;
      amount = '';
      maxSpendRequestRevision += 1;
      maxSpendActive = false;
      maxSpendQuote = null;
      if (request.amountSats !== null) {
        const parsedAmount = Number(request.amountSats);
        if (!Number.isSafeInteger(parsedAmount) || parsedAmount < 0) {
          throw new WalletError(
            'invalid_payment_request',
            'The payment request amount is outside Groot’s supported range.'
          );
        }
        if (parsedAmount > 0) amount = amountInputValue(parsedAmount, $denomination);
      }

      const requestedLabel = request.message ?? request.label;
      let labelNote = '';
      if (submissionLabels.length === 0 && requestedLabel) {
        try {
          label = normalizePermanentLabel(requestedLabel);
          selectedLabels = [];
        } catch {
          labelNote = ' Its description is too long for a Groot label, so enter a label manually.';
        }
      } else if (submissionLabels.length > 0 && requestedLabel) {
        labelNote = ' Your existing payment label was kept.';
      }
      paymentRequestNotice = `Payment request scanned. Review the recipient${request.amountSats === null ? '' : ' and amount'}.${labelNote}`;
      draftError = '';
      paymentScanOpen = false;
      toast({
        title: 'Payment request scanned',
        description: paymentRequestNotice,
        tone: 'success'
      });
    } catch (cause) {
      paymentScanError = localizedError(
        cause,
        $locale,
        'This QR code is not a valid payment request for this wallet network.'
      );
    }
  }
  async function continueToAmount() {
    if (
      !intentValid ||
      savingDraft ||
      suppressDraftSave ||
      proposal ||
      walletLoading ||
      walletLoadError ||
      !draftWalletId
    )
      return;
    savingDraft = true;
    draftError = '';
    selectedLabels = submissionLabels;
    label = '';
    const result = await saveCurrentDraft(2);
    if (!result) return;
    savingDraft = false;
    if (result?.status === 'failed') {
      draftError = localizedError(result.cause, $locale, 'Could not save payment draft.');
      toast({
        title: 'Could not save payment draft',
        description: draftError,
        tone: 'danger'
      });
    } else draftStep = 2;
  }
</script>

<div class="page narrow-page send-page signing-page">
  <header class="page-header">
    <div>
      <h1>{translate($locale, 'Send bitcoin')}</h1>
    </div>
    {#if hasPaymentDraft && !proposal && !accelerationRequest}<div class="page-header-actions">
        <Button
          variant="ghost-danger"
          size="small"
          disabled={savingDraft}
          onclick={() => {
            discardDraftError = '';
            discardDraftOpen = true;
          }}><Trash2 size={14} />{translate($locale, 'Discard draft')}</Button
        ><Button variant="secondary" size="small" href="/">{translate($locale, 'Back')}</Button>
      </div>{/if}
  </header>
  {#if walletLoading && !accelerationMethod}
    <div class="send-flow-layout" class:with-signers={signerSummaryReady}>
      <div class="send-flow-content"><WalletSkeleton /></div>
      {#if signerSummaryReady}<aside class="signer-side-panel">
          <SignerSummary signers={signerItems} loading={false} />
        </aside>{/if}
    </div>
  {:else if walletLoadError && !accelerationMethod}
    <LoadFailure
      title={translate($locale, 'Wallet details are unavailable')}
      description={walletLoadError}
      onretry={loadWallet}
    />
  {:else if accelerationConfirmed && !proposal}
    <section class="form-card" role="status">
      <h2>{translate($locale, 'Transaction already confirmed')}</h2>
      <p>{translate($locale, 'No fee increase is needed. You can return to Overview.')}</p>
      <Button href="/">{translate($locale, 'Back to overview')}</Button>
    </section>
  {:else}
    {#if step < 4}<SendProgress current={progressStep} />{/if}
    <div
      class="send-flow-layout"
      class:with-signers={step < 4 && (!walletLoadError || signerSummaryReady)}
    >
      <div class="send-flow-content">
        {#if walletLoadError}
          <LoadFailure
            title={translate($locale, 'Wallet details are unavailable')}
            description={walletLoadError}
            onretry={loadWallet}
          />
        {/if}
        {#if accelerationLoading}
          <section class="form-card send-stage-card acceleration-loading-card" aria-live="polite">
            <RefreshCw class="spin" size={28} />
            <div class="send-stage-heading">
              <h2>{translate($locale, 'Preparing fee acceleration')}</h2>
              <p>
                {translate(
                  $locale,
                  'Reading the original transaction and current fee policy from Bitcoin Core.'
                )}
              </p>
            </div>
            <div class="acceleration-loading-lines" aria-hidden="true"><i></i><i></i><i></i></div>
          </section>
        {:else if step === 1 && accelerationRequest}
          <form
            class="form-card send-stage-card"
            onsubmit={(event) => {
              event.preventDefault();
              prepareCustomAcceleration();
            }}
          >
            <div class="send-stage-heading" class:compact={Boolean(rbfQuote || cpfpQuote)}>
              <h2>
                {translate(
                  $locale,
                  (accelerationRequest.method === 'rbf' && rbfQuote) ||
                    (accelerationRequest.method === 'cpfp' && cpfpQuote)
                    ? 'Speed up transaction'
                    : 'Enter a custom fee rate'
                )}
              </h2>
              {#if !rbfQuote && !cpfpQuote}<p>
                  {translate(
                    $locale,
                    'Bitcoin Core has no usable estimate. Groot will not invent one; choose the sat/vB rate you\n          want to review.'
                  )}
                </p>{/if}
            </div>
            {#if (accelerationRequest.method === 'rbf' && rbfQuote) || (accelerationRequest.method === 'cpfp' && cpfpQuote)}
              <div class="acceleration-default-choice">
                <span>{translate($locale, 'Additional fee')}</span>
                <Amount
                  value={accelerationRequest.method === 'rbf'
                    ? (rbfQuote?.incrementalFee ?? 0)
                    : (cpfpQuote?.childFee ?? 0)}
                  interactive
                />
                <p>
                  {translate(
                    $locale,
                    accelerationRequest.method === 'rbf'
                      ? 'Your payment amount and recipient will not change.'
                      : 'This extra fee may help the payment confirm sooner.'
                  )}
                </p>
              </div>
              <details class="acceleration-optional-control acceleration-more-details">
                <summary
                  ><span class="details-closed">{translate($locale, 'View more details')}</span
                  ><span class="details-open">{translate($locale, 'View less details')}</span
                  ></summary
                >
                <label class="field"
                  ><span
                    >{translate(
                      $locale,
                      accelerationRequest.method === 'cpfp' ? 'Package fee rate' : 'New fee rate'
                    )}</span
                  >
                  <div class="amount-input fee-rate-input">
                    <input
                      aria-label={translate($locale, 'Custom acceleration fee rate')}
                      bind:value={customFee}
                      oninput={() => queueMicrotask(scheduleAccelerationQuote)}
                      inputmode="decimal"
                      placeholder={translate($locale, 'Enter a fee rate')}
                    /><b>{translate($locale, 'sat/vB')}</b>
                  </div>
                  <small
                    >{translate($locale, 'Minimum {rate} sat/vB', {
                      rate:
                        accelerationRequest.method === 'rbf'
                          ? (rbfQuote?.minimumFeeRate ?? 0)
                          : (cpfpQuote?.minimumFeeRate ?? 0)
                    })}</small
                  ></label
                >
                {#if accelerationRequest.method === 'rbf' && rbfQuote}<dl
                    class="details-list acceleration-quote-details"
                  >
                    <div>
                      <dt>{translate($locale, 'Original fee rate')}</dt>
                      <dd>{rbfQuote.originalEffectiveFeeRate} {translate($locale, 'sat/vB')}</dd>
                    </div>
                    <div>
                      <dt>{translate($locale, 'New fee rate')}</dt>
                      <dd>{rbfQuote.targetFeeRate} {translate($locale, 'sat/vB')}</dd>
                    </div>
                    <div>
                      <dt>{translate($locale, 'New total network fee')}</dt>
                      <dd><Amount value={rbfQuote.estimatedReplacementFee} interactive /></dd>
                    </div>
                  </dl>{:else if cpfpQuote}<dl class="details-list acceleration-quote-details">
                    <div>
                      <dt>{translate($locale, 'Original fee rate')}</dt>
                      <dd>{cpfpQuote.parentEffectiveFeeRate} {translate($locale, 'sat/vB')}</dd>
                    </div>
                    <div>
                      <dt>{translate($locale, 'New package fee rate')}</dt>
                      <dd>{cpfpQuote.targetFeeRate} {translate($locale, 'sat/vB')}</dd>
                    </div>
                    <div>
                      <dt>{translate($locale, 'New total network fee')}</dt>
                      <dd><Amount value={cpfpQuote.packageFee} interactive /></dd>
                    </div>
                  </dl>{/if}
              </details>
            {:else}
              <label class="field"
                ><span>{translate($locale, 'Custom fee rate')}</span>
                <div class="amount-input fee-rate-input">
                  <input
                    aria-label={translate($locale, 'Custom acceleration fee rate')}
                    bind:value={customFee}
                    oninput={() => queueMicrotask(scheduleAccelerationQuote)}
                    inputmode="decimal"
                    placeholder={translate($locale, 'Enter a fee rate')}
                  /><b>{translate($locale, 'sat/vB')}</b>
                </div>
                <small
                  >{translate(
                    $locale,
                    'Required · greater than 0 and at most 10,000 sat/vB'
                  )}</small
                ></label
              >
            {/if}
            {#if feeEstimateError}<WarningNotice
                title={translate($locale, accelerationUnavailableTitle(accelerationRequest.method))}
                body={feeEstimateError}
                role="alert"
                icon
                class="acceleration-unavailable-notice inline-action"
                ><Button variant="secondary" size="small" onclick={() => refreshAccelerationQuote()}
                  ><RefreshCw size={14} />{translate($locale, 'Try again')}</Button
                ></WarningNotice
              >{/if}
            <Button
              type="submit"
              disabled={!customFeeValid || accelerationQuoteFailed}
              loading={preparing}
              loadingLabel={translate($locale, 'Preparing acceleration…')}
              size="large"
              class="full">{translate($locale, 'Continue to sign')}<ArrowRight size={17} /></Button
            >
          </form>
        {:else if step === 1 && draftStep === 1}
          <form
            class="form-card send-stage-card"
            onsubmit={(event) => {
              event.preventDefault();
              continueToAmount();
            }}
            in:fly={{ x: 8, duration: 180 }}
          >
            <div class="send-stage-heading compact">
              <h2>{translate($locale, 'What is this payment for?')}</h2>
            </div>
            <fieldset disabled={savingDraft} style="display: contents">
              <PermanentLabelEditor
                id="send-label-input"
                title={translate($locale, 'Payment label')}
                placeholder={translate($locale, 'e.g. Pay Alex')}
                showCounter={false}
                discreet={$discreetMode}
                suggestions={visibleSuggestions}
                bind:labels={selectedLabels}
                bind:value={label}
              />
              <div class="field">
                <span>{translate($locale, 'Bitcoin address')}</span>
                <div class="address-input-control">
                  <input
                    aria-label={translate($locale, 'Bitcoin address')}
                    autocapitalize="none"
                    autocorrect="off"
                    spellcheck={false}
                    bind:value={address}
                    oninput={() => {
                      draftError = '';
                      paymentRequestNotice = '';
                    }}
                    placeholder="{addressPrefixForNetwork(defaultConfig.network)}q…"
                  /><button
                    type="button"
                    aria-label={translate($locale, 'Scan Bitcoin payment QR')}
                    title={translate($locale, 'Scan Bitcoin payment QR')}
                    onclick={() => {
                      paymentScanError = '';
                      paymentScanOpen = true;
                    }}><QrCode size={19} /></button
                  >
                </div>
                {#if address && !addressValid}<em
                    >{translate($locale, 'Enter a valid')}
                    {networkName(defaultConfig.network)}
                    {translate($locale, 'address')}</em
                  >{/if}{#if paymentRequestNotice}<small
                    class="payment-request-result"
                    role="status">{paymentRequestNotice}</small
                  >{/if}
              </div>
            </fieldset>
            <Button
              type="submit"
              disabled={!intentValid || walletLoading || Boolean(walletLoadError)}
              loading={savingDraft}
              loadingLabel={translate($locale, 'Saving payment draft…')}
              size="large"
              class="full"
              >{translate($locale, 'Continue to amount')}<ArrowRight size={17} /></Button
            >
            {#if draftError}<WarningNotice
                tone="danger"
                icon
                role="alert"
                ariaLive="polite"
                class="send-form-error"
                title={translate($locale, 'Could not save payment draft')}
                body={draftError}
              />{/if}
          </form>
        {:else if step === 1}
          <form
            class="form-card send-stage-card"
            onsubmit={(event) => {
              event.preventDefault();
              prepare();
            }}
            in:fly={{ x: 8, duration: 180 }}
          >
            <div class="send-stage-heading compact">
              <h2>{translate($locale, 'Fund the payment')}</h2>
            </div>
            <label class="field"
              ><span>{translate($locale, 'Amount')}</span>
              <div class="amount-input">
                <input
                  aria-label={translate($locale, 'Amount')}
                  value={amount}
                  onbeforeinput={(event) => {
                    if (event.data && !hasOnlyAmountInputCharacters(event.data, $denomination)) {
                      event.preventDefault();
                    }
                  }}
                  oninput={(event) => {
                    const next = event.currentTarget.value;
                    if (!hasOnlyAmountInputCharacters(next, $denomination)) {
                      event.currentTarget.value = amount;
                      return;
                    }
                    amount = next;
                    maxSpendRequestRevision += 1;
                    maxSpendActive = false;
                    maxSpendQuote = null;
                  }}
                  inputmode={$denomination === 'btc' ? 'decimal' : 'numeric'}
                  placeholder="0"
                /><button
                  class="amount-unit-toggle"
                  type="button"
                  aria-label={translate(
                    $locale,
                    $denomination === 'btc'
                      ? 'Show transaction amount in sats'
                      : 'Show transaction amount in BTC'
                  )}
                  onclick={toggleAmountInputDenomination}
                  >{translate($locale, $denomination === 'btc' ? 'BTC' : 'sats')}</button
                ><button class="amount-max-action" type="button" onclick={() => void useMaxAmount()}
                  >{translate($locale, 'Max')}</button
                >
              </div>
              <small class="available-balance-summary"
                ><span
                  >{translate($locale, 'Available:')}
                  <Amount value={available} hidden={$discreetMode} /></span
                >{#if frozenAmount > 0}<span class="frozen-balance-guidance"
                    ><Amount value={frozenAmount} hidden={$discreetMode} />
                    {translate($locale, 'frozen')} ·
                    <a href="/coins">{translate($locale, 'Review frozen coins')}</a></span
                  >{/if}</small
              ></label
            >
            {#if amountFeedback}<WarningNotice
                title={translate($locale, 'Check amount')}
                body={translate($locale, amountFeedback)}
                role="alert"
                icon
                class="send-amount-notice"
              />{/if}
            {#if maxSpendActive && !amountFeedback}<WarningNotice
                title={translate($locale, 'Maximum spendable amount selected')}
                body={frozenAmount > 0
                  ? translate($locale, 'Frozen coins remain in this wallet.')
                  : ''}
                role="status"
                class="send-amount-notice"
              />{/if}
            <div class="coin-control-field">
              <span>{translate($locale, 'Coin selection')}</span><button
                type="button"
                class="coin-mode"
                class:open={showCoins}
                aria-expanded={showCoins}
                onclick={() => (showCoins = !showCoins)}
                ><CircleDot size={16} /><span
                  ><strong
                    >{selectedCoins.length
                      ? translate(
                          $locale,
                          selectedCoins.length === 1
                            ? 'Manual · {count} coin'
                            : 'Manual · {count} coins',
                          { count: selectedCoins.length }
                        )
                      : translate($locale, 'Automatic selection')}</strong
                  ><small
                    >{selectedCoins.length
                      ? translate($locale, '{amount} {unit} available', {
                          amount: $discreetMode ? '••••••' : formatAmount(available, $denomination),
                          unit: amountUnit($denomination)
                        })
                      : translate($locale, '{strategy} · Frozen coins stay untouched', {
                          strategy: automaticStrategyLabel
                        })}</small
                  ></span
                ><b>{translate($locale, showCoins ? 'Done' : 'Choose')}</b></button
              >
              {#if showCoins}<div class="send-coin-picker">
                  <fieldset class="automatic-strategies">
                    <legend>{translate($locale, 'Automatic strategy')}</legend
                    >{#each [{ id: 'balanced', name: 'Balanced', detail: 'Limit privacy merges without excessive fees' }, { id: 'private', name: 'More private', detail: 'Avoid reused, unknown, and unrelated coins' }, { id: 'lower_fee', name: 'Lower fee', detail: 'Prefer fewer, larger inputs' }] as option}<button
                        type="button"
                        class:active={automaticStrategy === option.id && !selectedCoins.length}
                        onclick={() => {
                          automaticStrategy = option.id as AutomaticSelectionStrategy;
                          selectedCoins = [];
                          available = coins
                            .filter((coin) => !coin.frozen)
                            .reduce((total, coin) => total + coin.amount, 0);
                        }}><strong>{option.name}</strong><small>{option.detail}</small></button
                      >{/each}
                  </fieldset>
                  {#each coins as coin}<label class:frozen={coin.frozen}
                      ><input
                        type="checkbox"
                        checked={selectedCoins.includes(coin.outpoint)}
                        disabled={coin.frozen}
                        onchange={(event) => toggleCoin(coin.outpoint, event.currentTarget.checked)}
                      /><span
                        ><span class="coin-picker-title-line"
                          ><PermanentLabelTags
                            labels={coin.provenance.labels.length
                              ? coin.provenance.labels
                              : [coin.label]}
                            hidden={$discreetMode}
                            prominent
                          /></span
                        ><small
                          >{translate(
                            $locale,
                            $discreetMode
                              ? '•••••• · Provenance hidden'
                              : `${formatAmount(coin.amount, $denomination)} ${amountUnit($denomination)}${coin.provenance.state === 'unknown' ? ' · Source unknown' : ''}${coin.provenance.addressReused ? ' · Address reused' : ''}`
                          )}{translate($locale, coin.frozen ? ' · Frozen' : '')}</small
                        ></span
                      ></label
                    >{/each}<button type="button" onclick={useAutomatic}
                    >{translate($locale, 'Use automatic selection')}</button
                  >
                </div>{/if}
              {#if selectionPreview}<div
                  class:warning={selectionPreview.newClusterLinks > 0 ||
                    selectionPreview.hasUnknownProvenance ||
                    selectionPreview.hasAddressReuse}
                  class="selection-review manual-selection-preview"
                >
                  <strong
                    >{selectionPreview.selectedInputCount}
                    {translate($locale, 'selected ·')}
                    <Amount
                      value={selectionPreview.selectedAmount}
                      hidden={$discreetMode}
                    /></strong
                  >{#if $discreetMode}<span
                      >{translate($locale, 'Funding provenance hidden in discreet mode.')}</span
                    >{:else}<div class="selection-labels">
                      <PermanentLabelTags labels={selectionPreview.fundingLabels} />
                    </div>
                    <span
                      >{translate(
                        $locale,
                        selectionPreview.newClusterLinks
                          ? `${selectionPreview.newClusterLinks} new public link${selectionPreview.newClusterLinks === 1 ? '' : 's'}.`
                          : 'No new links between existing groups.'
                      )}</span
                    >{#if selectionPreview.oneExistingGroupCanFund && selectionPreview.newClusterLinks > 0}<div
                        class="selection-recommendation"
                      >
                        <strong>{translate($locale, 'Privacy recommendation')}</strong><span
                          >{translate(
                            $locale,
                            'One existing group can fund this payment without linking these groups.'
                          )}</span
                        ><button
                          type="button"
                          onclick={() => {
                            automaticStrategy = 'private';
                            useAutomatic();
                          }}>{translate($locale, 'Use privacy-first selection')}</button
                        >
                      </div>{/if}
                  {/if}
                </div>{/if}
            </div>
            <FeeSelector
              {estimates}
              loading={feeLoading}
              value={selectedFeeRate}
              estimatedFee={fee}
              error={feeEstimateError}
              onchange={updateFeeRate}
            />
            <div class="split-actions">
              <Button variant="secondary" size="large" onclick={() => (draftStep = 1)}
                >{translate($locale, 'Back')}</Button
              ><Button
                type="submit"
                disabled={!valid}
                loading={preparing}
                loadingLabel={translate($locale, 'Preparing payment…')}
                size="large">{translate($locale, 'Review payment')}<ArrowRight size={17} /></Button
              >
            </div>
          </form>
        {:else if (step === 2 || accelerationConfirmed) && proposal}
          <section class="form-card">
            <div class="review-amount">
              <span
                >{translate(
                  $locale,
                  proposal.acceleration?.method === 'cpfp' ? 'Additional fee' : 'You send'
                )}</span
              ><Amount
                value={proposal.acceleration?.method === 'cpfp'
                  ? proposal.acceleration.incrementalFee
                  : proposal.amount}
                interactive
              />
            </div>
            <dl class="details-list">
              <div class="review-recipient-row">
                <dt>{translate($locale, 'To')}</dt>
                <dd>
                  <button
                    class="address-review-trigger mono review-recipient-address"
                    aria-label={`${translate($locale, 'View complete recipient address')}${$discreetMode ? '' : `: ${proposal.recipient}`}`}
                    onclick={() => (addressOpen = true)}
                    >{$discreetMode
                      ? compactAddress(proposal.recipient)
                      : groupAddressForDisplay(proposal.recipient).join(' ')}</button
                  >
                </dd>
              </div>
              <div class="label-details-row">
                <dt>{translate($locale, 'Label')}</dt>
                <dd>
                  <PermanentLabelTags labels={proposal.labels ?? [proposal.label]} prominent />
                </dd>
              </div>
              <div>
                <dt>{translate($locale, 'Network')}</dt>
                <dd>{proposal.network}</dd>
              </div>
              <div>
                <dt>{translate($locale, 'Network fee')}</dt>
                <dd><Amount value={proposal.fee} interactive /></dd>
              </div>
              <div class="total">
                <dt>{translate($locale, 'Total')}</dt>
                <dd><Amount value={proposal.total} interactive /></dd>
              </div>
            </dl>
            <TransactionReviewDetails
              {proposal}
              interactiveAmounts
              onChangeAddress={() => (changeAddressOpen = true)}
            />
            {#if accelerationConfirmed}
              <div class="hardware-inline-error" role="status">
                <AlertTriangle size={18} /><span
                  ><strong>{translate($locale, 'Transaction already confirmed')}</strong><small
                    >{translate(
                      $locale,
                      'The original transaction is confirmed. Discard this obsolete proposal; your confirmed payment is unchanged.'
                    )}</small
                  ></span
                >
              </div>
            {/if}
            <div class="split-actions">
              <Button
                variant="danger-outline"
                size="large"
                onclick={() => {
                  cancelError = '';
                  cancelOpen = true;
                }}
                >{translate(
                  $locale,
                  accelerationConfirmed ? 'Discard proposal' : 'Cancel payment'
                )}</Button
              >{#if !accelerationConfirmed}<Button size="large" onclick={() => (step = 3)}
                  >{translate($locale, 'Continue to sign')}<ArrowRight size={17} /></Button
                >{/if}
            </div>
          </section>
        {:else if step === 3 && proposal && externalSigner}
          <section class="form-card sign-card">
            {#if externalProposal?.canFinalize}
              <span class="sign-icon success"><Check size={25} /></span>
              <h2>{translate($locale, 'Review signed transaction')}</h2>
              <p>
                {translate(
                  $locale,
                  'The hardware signature is verified. Review the transaction once more before broadcasting.'
                )}
              </p>
            {:else}
              <span class="sign-icon"><Cpu size={25} /></span>
              <h2>{translate($locale, 'Sign on your hardware')}</h2>
              <p>
                {translate($locale, 'Verify and approve on the device.')}
              </p>
            {/if}
            <section
              class="signed-transaction-review"
              aria-label={translate(
                $locale,
                externalProposal?.canFinalize ? 'Signed transaction review' : 'Transaction review'
              )}
            >
              <dl class="details-list">
                <div class="review-recipient-row">
                  <dt>{translate($locale, 'To')}</dt>
                  <dd>
                    <button
                      class="address-review-trigger mono review-recipient-address"
                      aria-label={`${translate($locale, 'View complete recipient address')}${$discreetMode ? '' : `: ${proposal.recipient}`}`}
                      onclick={() => (addressOpen = true)}
                      >{$discreetMode
                        ? compactAddress(proposal.recipient)
                        : groupAddressForDisplay(proposal.recipient).join(' ')}</button
                    >
                  </dd>
                </div>
                <div class="label-details-row">
                  <dt>{translate($locale, 'Label')}</dt>
                  <dd>
                    <PermanentLabelTags labels={proposal.labels ?? [proposal.label]} prominent />
                  </dd>
                </div>
                <div>
                  <dt>{translate($locale, 'Amount')}</dt>
                  <dd><Amount value={proposal.amount} interactive /></dd>
                </div>
                <div>
                  <dt>{translate($locale, 'Network')}</dt>
                  <dd>{proposal.network}</dd>
                </div>
                <div>
                  <dt>{translate($locale, 'Network fee')}</dt>
                  <dd><Amount value={proposal.fee} interactive /></dd>
                </div>
                <div class="total">
                  <dt>{translate($locale, 'Total')}</dt>
                  <dd><Amount value={proposal.total} interactive /></dd>
                </div>
              </dl>
              <TransactionReviewDetails
                {proposal}
                interactiveAmounts
                onChangeAddress={() => (changeAddressOpen = true)}
              />
            </section>
            {#if externalProposal?.canFinalize}
              <div class="ready-panel">
                <Check size={18} />
                <div>
                  <strong>{translate($locale, 'Signature verified')}</strong><small
                    >{translate(
                      $locale,
                      'Enter this wallet’s Groot app PIN to broadcast this exact signed transaction.'
                    )}</small
                  >
                </div>
              </div>
              <PasswordField
                label={translate($locale, 'App PIN')}
                bind:value={passphrase}
                oninput={() => (credentialError = '')}
                autocomplete="current-password"
                error={credentialError}
              /><Button
                size="large"
                class="full"
                disabled={!passphrase}
                loading={broadcasting}
                loadingLabel={translate($locale, 'Broadcasting…')}
                onclick={broadcast}>{translate($locale, 'Finalize & broadcast')}</Button
              >
            {:else}
              <div class="psbt-actions">
                <Button variant="secondary" onclick={scanHardware}
                  ><Cpu size={16} />{translate($locale, 'Sign with cable')}</Button
                >{#if hardwareQrTransferAvailable}<Button variant="secondary" onclick={showPsbtQr}
                    ><QrCode size={16} />{translate($locale, 'Show unsigned QR')}</Button
                  ><Button
                    variant="secondary"
                    onclick={() => {
                      clearSigningTransportError();
                      scannedFrames = [];
                      qrScanOpen = true;
                    }}><ScanLine size={16} />{translate($locale, 'Scan signed QR')}</Button
                  >{/if}<Button variant="secondary" onclick={openPsbtImport}
                  ><FileUp size={16} />{translate($locale, 'Import signed PSBT')}</Button
                ><Button
                  variant="secondary"
                  loading={savingPsbt}
                  loadingLabel={translate($locale, 'Saving PSBT…')}
                  onclick={saveExternalPsbt}
                  ><Download size={16} />{translate($locale, 'Save unsigned PSBT')}</Button
                >
              </div>
              {#if importError}<WarningNotice
                  tone="danger"
                  icon
                  role="alert"
                  ariaLive="polite"
                  class="signing-transport-error"
                  title={translate($locale, 'Signed PSBT rejected')}
                  body={importError}
                />{:else if credentialError}<WarningNotice
                  tone="danger"
                  icon
                  role="alert"
                  body={credentialError}
                />{/if}
            {/if}
            <Button
              variant="ghost"
              size="large"
              class="full sign-back-action"
              onclick={() => (step = 2)}>{translate($locale, 'Back to review')}</Button
            >
            <Button
              variant="ghost-danger"
              size="large"
              class="full proposal-cancel-action"
              disabled={broadcasting}
              onclick={() => {
                cancelError = '';
                cancelOpen = true;
              }}><X size={15} />{translate($locale, 'Cancel payment')}</Button
            >
          </section>
        {:else if step === 3 && proposal}
          <form
            class="form-card sign-card"
            onsubmit={(event) => {
              event.preventDefault();
              broadcast();
            }}
          >
            <span class="sign-icon"><LockKeyhole size={25} /></span>
            <h2>{translate($locale, 'Authorize payment')}</h2>
            <p>
              {translate(
                $locale,
                'Enter your wallet passphrase to unlock the signing keys. It never leaves this device.'
              )}
            </p>
            <section
              class="signed-transaction-review"
              aria-label={translate($locale, 'Transaction authorization review')}
            >
              <dl class="details-list">
                <div class="review-recipient-row">
                  <dt>{translate($locale, 'To')}</dt>
                  <dd>
                    <button
                      type="button"
                      class="address-review-trigger mono review-recipient-address"
                      aria-label={`${translate($locale, 'View complete recipient address')}${$discreetMode ? '' : `: ${proposal.recipient}`}`}
                      onclick={() => (addressOpen = true)}
                      >{$discreetMode
                        ? compactAddress(proposal.recipient)
                        : groupAddressForDisplay(proposal.recipient).join(' ')}</button
                    >
                  </dd>
                </div>
                <div class="label-details-row">
                  <dt>{translate($locale, 'Label')}</dt>
                  <dd>
                    <PermanentLabelTags labels={proposal.labels ?? [proposal.label]} prominent />
                  </dd>
                </div>
                <div>
                  <dt>{translate($locale, 'Amount')}</dt>
                  <dd><Amount value={proposal.amount} interactive /></dd>
                </div>
                <div>
                  <dt>{translate($locale, 'Network')}</dt>
                  <dd>{proposal.network}</dd>
                </div>
                <div>
                  <dt>{translate($locale, 'Network fee')}</dt>
                  <dd><Amount value={proposal.fee} interactive /></dd>
                </div>
                <div class="total">
                  <dt>{translate($locale, 'Total')}</dt>
                  <dd><Amount value={proposal.total} interactive /></dd>
                </div>
              </dl>
              <TransactionReviewDetails
                {proposal}
                interactiveAmounts
                onChangeAddress={() => (changeAddressOpen = true)}
              />
            </section>
            <PasswordField
              label={translate($locale, 'Wallet passphrase')}
              bind:value={passphrase}
              oninput={() => {
                if (retryAfterSeconds === 0) credentialError = '';
              }}
              placeholder={translate($locale, 'Enter wallet passphrase')}
              autocomplete="current-password"
              error={credentialError}
              hint={translate(
                $locale,
                'The BIP39 passphrase kept with this software wallet’s recovery words.'
              )}
            />
            <Button
              type="submit"
              size="large"
              class="full"
              disabled={!passphrase || retryAfterSeconds > 0}
              loading={broadcasting}
              loadingLabel={translate($locale, 'Signing & broadcasting…')}
              >{#if proposal.acceleration?.method === 'cpfp'}{translate(
                  $locale,
                  'Sign & broadcast fee increase'
                )}{:else}{translate($locale, 'Sign & broadcast')}
                {formatAmount(Number(proposal.amount), $denomination)}
                {amountUnit($denomination)}{/if}</Button
            >
            <Button
              variant="ghost"
              size="large"
              class="full sign-back-action"
              onclick={() => (step = 2)}>{translate($locale, 'Back to review')}</Button
            >
            <Button
              variant="ghost-danger"
              size="large"
              class="full proposal-cancel-action"
              disabled={broadcasting}
              onclick={() => {
                cancelError = '';
                cancelOpen = true;
              }}><X size={15} />{translate($locale, 'Cancel payment')}</Button
            >
          </form>
        {:else}
          <section class="empty-state success-state">
            <span class="empty-icon success"><Check size={25} /></span>
            <h2>
              {translate(
                $locale,
                accelerationMethod === 'cpfp'
                  ? 'Transaction accelerated'
                  : accelerationMethod === 'rbf'
                    ? 'Transaction accelerated'
                    : 'Payment sent'
              )}
            </h2>
            {#if accelerationMethod === 'cpfp'}<span class="success-fee-label"
                >{translate($locale, 'Additional fee')}</span
              >{/if}
            <div class="success-amount">
              <Amount
                value={accelerationMethod === 'cpfp' ? Number(proposal?.fee ?? 0) : sentAmount}
                interactive
              />
            </div>
            <p>
              {#if accelerationMethod === 'cpfp'}{translate(
                  $locale,
                  'The additional fee was accepted. Confirmation is pending.'
                )}{:else if accelerationMethod === 'rbf'}{translate(
                  $locale,
                  'The higher fee was accepted. Your payment amount and recipient stayed the same.'
                )}{:else}{translate(
                  $locale,
                  'Your payment was accepted by the Bitcoin network.'
                )}{/if}{#if balanceSyncPending && !persistencePending}{' '}
                {translate(
                  $locale,
                  'Balance refresh is pending; sync when the node is available.'
                )}{/if}
            </p>
            {#if persistencePending}
              <WarningNotice
                title={translate($locale, 'Local recording pending')}
                body={translate(
                  $locale,
                  'The transaction was accepted, but its local record could not be saved. Sync this wallet before making another payment. Do not resend it.'
                )}
              />
            {/if}
            <button class="hash-box" type="button" onclick={copyBroadcastTxid}
              ><span>{translate($locale, 'Transaction ID')}</span><code
                >{compactIdentifier(txid)}</code
              >{#if broadcastTxidCopied}<Check size={16} />{:else}<Copy size={16} />{/if}</button
            >
            <div class="success-actions">
              <Button href="/activity">{translate($locale, 'View transaction')}</Button>
              <Button variant="secondary" disabled={persistencePending} onclick={startNextPayment}
                >{translate($locale, 'Make another payment')}</Button
              >
            </div>
            {#if broadcastExplorerUrl}<div class="explorer-panel">
                <button class="explorer-link" type="button" onclick={openBroadcastExplorer}
                  >{translate($locale, 'View on mempool.space')} <ExternalLink size={14} /></button
                >{#if broadcastExplorerError}<WarningNotice
                    tone="danger"
                    icon
                    role="alert"
                    body={broadcastExplorerError}
                  />{/if}
                <p class="explorer-privacy">
                  {translate(
                    $locale,
                    'Opening this shares the transaction lookup with mempool.space.'
                  )}
                </p>
              </div>{/if}
          </section>
        {/if}
      </div>
      {#if step < 4 && (!walletLoadError || signerSummaryReady)}<aside class="signer-side-panel">
          <SignerSummary
            signers={signerItems}
            signedFingerprints={externalProposal?.signedFingerprints ?? []}
            collecting={externalSigner && Boolean(proposal)}
            loading={!signerSummaryReady && !walletLoadError}
            ondiscard={externalSigner && !accelerationConfirmed
              ? () => {
                  discardSignatureError = '';
                  discardSignatureOpen = true;
                }
              : undefined}
          />
        </aside>{/if}
    </div>
  {/if}
</div>

<Modal
  open={deviceOpen && !accelerationConfirmed}
  title={translate($locale, 'Sign with hardware')}
  description={translate($locale, 'Use the signer imported for this wallet.')}
  onclose={closeHardwareScan}
  attentionSignal={hardwareAttentionSignal}
  upper
  wide
  ><div class="single-hardware-signing-layout">
    <div class="single-hardware-review-pane">
      {#if proposal}<section
          class="hardware-review"
          aria-label={translate($locale, 'Authoritative transaction details')}
        >
          <div class="hardware-review-amount">
            <span
              >{translate(
                $locale,
                proposal.acceleration?.method === 'cpfp' ? 'Additional fee' : 'You send'
              )}</span
            ><Amount
              value={proposal.acceleration?.method === 'cpfp'
                ? proposal.acceleration.incrementalFee
                : proposal.amount}
              interactive
            />
          </div>
          <dl class="details-list hardware-review-primary">
            <div class="review-recipient-row">
              <dt>{translate($locale, 'To')}</dt>
              <dd>
                <button
                  type="button"
                  class="compact-address-button review-recipient-address"
                  aria-label={`${translate($locale, 'View complete recipient address')}${$discreetMode ? '' : `: ${hardwareRecipient}`}`}
                  onclick={() => (hardwareAddressOpen = true)}
                  >{$discreetMode
                    ? compactAddress(hardwareRecipient)
                    : groupAddressForDisplay(hardwareRecipient).join(' ')}</button
                >
              </dd>
            </div>
            <div class="label-details-row">
              <dt>{translate($locale, 'Label')}</dt>
              <dd><PermanentLabelTags labels={proposal.labels ?? [proposal.label]} prominent /></dd>
            </div>
            <div>
              <dt>{translate($locale, 'Network')}</dt>
              <dd>{proposal.network}</dd>
            </div>
            <div>
              <dt>{translate($locale, 'Network fee')}</dt>
              <dd><Amount value={proposal.fee} interactive /></dd>
            </div>
            <div class="total">
              <dt>{translate($locale, 'Total')}</dt>
              <dd><Amount value={proposal.total} interactive /></dd>
            </div>
          </dl>
          {#if hardwareTestnetAddressDevice}<p class="verification-network-note">
              {hardwareTestnetAddressDevice}
              {translate($locale, 'shows the Regtest output with a')}
              <code>{translate($locale, 'tb1')}</code>
              {translate(
                $locale,
                'prefix. Rust\n          supplied this alias only after proving it decodes to the identical Bitcoin output script.'
              )}
            </p>{/if}<TransactionReviewDetails
            {proposal}
            compact
            interactiveAmounts
            changeAddressOverride={hardwareChangeAddress}
            onChangeAddress={() => (hardwareChangeAddressOpen = true)}
          />
        </section>{/if}
    </div>
    <div class="single-hardware-device-pane">
      {#if coldcardCpfpFeePercent !== null}<WarningNotice
          title={translate($locale, 'Coldcard fee limit')}
          body={translate(
            $locale,
            "Fee is {percent}% of outputs. Coldcard's 10% limit may reject it. Lower the fee, wait, or change the device limit.",
            { percent: coldcardCpfpFeePercent }
          )}
          role="note"
          icon
        />{/if}
      {#if broadcasting}<HardwareActionPrompt
          title={translate(
            $locale,
            hardwareCancelRequested
              ? 'Cancel on your hardware device'
              : hardwareAction === 'identify'
                ? 'Identifying signer'
                : hardwareAction === 'sign'
                  ? 'Check your hardware device'
                  : 'Looking for hardware devices'
          )}
          detail={translate(
            $locale,
            hardwareCancelRequested
              ? 'Reject the request on the device.'
              : hardwareAction === 'identify'
                ? 'Unlock or approve the public-key request on the selected device.'
                : hardwareAction === 'sign'
                  ? 'Review and approve on the device.'
                  : 'Keep the signer connected and follow its prompts.'
          )}
          label={translate(
            $locale,
            hardwareCancelRequested
              ? 'Waiting for hardware cancellation'
              : hardwareAction === 'identify'
                ? 'Waiting for signer identity'
                : hardwareAction === 'sign'
                  ? 'Waiting for hardware signature'
                  : 'Hardware device scan in progress'
          )}
        />{:else}<HardwareDeviceList
          {devices}
          savedSigners={externalWallet ? [externalWallet.signer] : []}
          detailedStatus={Boolean(externalWallet)}
          membershipOverrides={Object.fromEntries(
            devices
              .filter(
                (device) => identifiedDevices[device.id] || unrelatedDeviceIds.includes(device.id)
              )
              .map((device) => [
                device.id,
                unrelatedDeviceIds.includes(device.id)
                  ? ('unrelated' as const)
                  : ('candidate' as const)
              ])
          )}
          deviceDisplayName={(device) => identifiedDevices[device.id]?.label ?? device.label}
          deviceSecondaryLabel={(device) => identifiedDevices[device.id]?.fingerprint ?? ''}
          deviceDisabled={(device, membership) =>
            membership === 'unrelated' ||
            unrelatedDeviceIds.includes(device.id) ||
            device.action === 'none'}
          deviceStateLabel={(device, membership: HardwareWalletMembership) =>
            identifiedDevices[device.id] && membership === 'candidate'
              ? 'Ready'
              : hardwareDeviceStateLabel(device, membership)}
          emptyMessage={translate(
            $locale,
            'Connect the signer and scan again. If another wallet app is open, quit it so Groot can use USB.'
          )}
          onselect={signHardware}
          onrescan={scanHardware}
          showRescan
        />{/if}{#if deviceError}<WarningNotice
          tone="danger"
          icon
          role="alert"
          ariaLive="polite"
          title={translate(
            $locale,
            hardwareAction === 'identify'
              ? 'Signer identification failed'
              : 'Hardware signing failed'
          )}
          body={deviceError}
          ><Button variant="secondary" size="small" onclick={scanHardware}
            >{translate($locale, 'Rescan')}</Button
          ></WarningNotice
        >{/if}
    </div>
  </div></Modal
>
<TrezorPinModal
  open={pinOpen && !accelerationConfirmed}
  busy={pinBusy}
  challengeReady={Boolean(pinChallenge)}
  positions={pinPositions}
  device={pinDevice}
  errorCode={pinErrorCode}
  error={pinError}
  onappend={(position) => (pinPositions += position)}
  ondelete={() => (pinPositions = pinPositions.slice(0, -1))}
  onclear={() => (pinPositions = '')}
  onsubmit={submitHardwarePin}
  onretry={() => {
    pinOpen = false;
    pinPositions = '';
    pinChallenge = '';
    pinDevice = null;
    pinError = '';
    pinErrorCode = '';
    void scanHardware();
  }}
  onclose={() => {
    pinOpen = false;
    pinPositions = '';
    pinChallenge = '';
    pinDevice = null;
    pinError = '';
    pinErrorCode = '';
    deviceOpen = true;
  }}
/>
<Modal
  open={importOpen && !accelerationConfirmed}
  title={translate($locale, 'Import signed PSBT')}
  description={translate(
    $locale,
    'Only a valid signature from this wallet’s exact fingerprint is accepted.'
  )}
  onclose={closePsbtImport}
  ><label class="file-action"
    ><FileUp size={16} />{translate($locale, 'Choose signed PSBT')}<input
      aria-label={translate($locale, 'Choose signed PSBT file')}
      type="file"
      accept=".psbt,text/plain"
      onchange={loadSignedFile}
    /></label
  ><label class="field"
    ><span>{translate($locale, 'Signed PSBT')}</span><textarea
      rows="6"
      bind:value={imported}
      oninput={() => {
        importError = '';
        credentialError = '';
      }}
      placeholder={translate($locale, 'cHNidP8…')}></textarea></label
  >{#if importError}<WarningNotice
      tone="danger"
      icon
      role="alert"
      ariaLive="polite"
      title={translate($locale, 'Signed PSBT rejected')}
      body={importError}
    />{/if}
  <div class="modal-footer">
    <Button variant="secondary" disabled={broadcasting} onclick={closePsbtImport}
      >{translate($locale, 'Cancel')}</Button
    ><Button
      disabled={!imported.trim()}
      loading={broadcasting}
      loadingLabel={translate($locale, 'Validating…')}
      onclick={importSigned}>{translate($locale, 'Validate signature')}</Button
    >
  </div></Modal
>
<Modal
  open={qrOpen && !accelerationConfirmed}
  title={translate($locale, 'Unsigned PSBT')}
  description={translate($locale, 'Scan with an offline signer. No private key data is encoded.')}
  onclose={() => (qrOpen = false)}
  >{#await import('$lib/components/AnimatedUrQr.svelte')}
    <p role="status">{translate($locale, 'Preparing QR…')}</p>
  {:then { default: AnimatedUrQr }}
    <AnimatedUrQr frames={urFrames} />
  {:catch}
    <WarningNotice
      tone="danger"
      role="alert"
      title={translate($locale, 'Could not generate QR code')}
    />
  {/await}</Modal
>
<Modal
  open={paymentScanOpen}
  wide
  fixedViewport
  title={translate($locale, 'Scan payment request')}
  description={translate(
    $locale,
    'Scan a Bitcoin address or payment URI. You will review every imported detail before sending.'
  )}
  onclose={() => (paymentScanOpen = false)}
>
  <PaymentRequestQrScanner onscan={receivePaymentRequest} />
  {#if paymentScanError}<WarningNotice
      tone="danger"
      icon
      role="alert"
      ariaLive="polite"
      title={translate($locale, 'QR code rejected')}
      body={paymentScanError}
    />{/if}
</Modal>

<Modal
  open={qrScanOpen && !accelerationConfirmed}
  title={translate($locale, 'Scan signed PSBT')}
  description={translate(
    $locale,
    'Groot accepts only crypto-psbt UR frames and verifies the exact proposal before importing.'
  )}
  onclose={() => (qrScanOpen = false)}><UrQrScanner onframe={receiveUrFrame} /></Modal
>
<Modal
  open={discardDraftOpen}
  title={translate($locale, 'Discard this payment draft?')}
  description={translate($locale, 'Remove the unfinished payment without creating a transaction.')}
  onclose={() => {
    if (!discardingDraft) {
      discardDraftOpen = false;
      discardDraftError = '';
    }
  }}
  ><dl class="details-list cancel-proposal-details">
    <div>
      <dt>{translate($locale, 'Payment')}</dt>
      <dd><PermanentLabelTags labels={submissionLabels} prominent /></dd>
    </div>
  </dl>
  {#if discardDraftError}<WarningNotice
      tone="danger"
      icon
      role="alert"
      body={discardDraftError}
    />{/if}
  <div class="modal-footer">
    <Button
      variant="secondary"
      disabled={discardingDraft}
      onclick={() => {
        discardDraftOpen = false;
        discardDraftError = '';
      }}>{translate($locale, 'Keep draft')}</Button
    ><Button
      variant="danger"
      loading={discardingDraft}
      loadingLabel={translate($locale, 'Discarding draft…')}
      onclick={confirmDiscardPaymentDraft}>{translate($locale, 'Discard draft')}</Button
    >
  </div></Modal
>
<Modal
  open={discardSignatureOpen && !accelerationConfirmed}
  title={translate($locale, 'Discard local signature?')}
  description={translate(
    $locale,
    'Keep this transaction and remove its hardware signature from Groot.'
  )}
  onclose={() => {
    if (!broadcasting) {
      discardSignatureOpen = false;
      discardSignatureError = '';
    }
  }}
  >{#if proposal && externalProposal}<WarningNotice
      tone="danger"
      title={translate($locale, 'This does not revoke the signature.')}
      body={translate(
        $locale,
        'Any PSBT copy already exported or shared may still contain it and remain broadcastable.'
      )}
    />
    <dl class="details-list cancel-proposal-details">
      <div>
        <dt>{translate($locale, 'Payment')}</dt>
        <dd><PermanentLabelTags labels={proposal.labels ?? [proposal.label]} prominent /></dd>
      </div>
      <div>
        <dt>{translate($locale, 'Signature progress')}</dt>
        <dd>{externalProposal.signed} {translate($locale, 'of 1 → 0 of 1')}</dd>
      </div>
    </dl>
    {#if discardSignatureError}<WarningNotice
        tone="danger"
        icon
        role="alert"
        body={discardSignatureError}
      />{/if}
    <div class="modal-footer">
      <Button
        variant="secondary"
        disabled={broadcasting}
        onclick={() => {
          discardSignatureOpen = false;
          discardSignatureError = '';
        }}>{translate($locale, 'Keep signature')}</Button
      ><Button
        variant="danger"
        loading={broadcasting}
        loadingLabel={translate($locale, 'Discarding signature…')}
        onclick={confirmDiscardExternalSignature}
        >{translate($locale, 'Discard local signature')}</Button
      >
    </div>{/if}</Modal
>
<Modal
  open={cancelOpen}
  title={translate($locale, accelerationConfirmed ? 'Discard proposal?' : 'Cancel this payment?')}
  description={translate($locale, 'Review what will be discarded before continuing.')}
  onclose={() => {
    if (!broadcasting) {
      cancelOpen = false;
      cancelError = '';
    }
  }}
  >{#if proposal}<WarningNotice
      title={translate($locale, 'This cannot be undone.')}
      body={translate(
        $locale,
        accelerationConfirmed
          ? 'Your confirmed payment is unchanged. Only this proposal and its signatures will be removed.'
          : 'You will need to prepare and sign this payment again.'
      )}
    />
    <dl class="details-list cancel-proposal-details">
      <div>
        <dt>{translate($locale, 'Payment')}</dt>
        <dd><PermanentLabelTags labels={proposal.labels ?? [proposal.label]} prominent /></dd>
      </div>
      <div>
        <dt>{translate($locale, 'Amount')}</dt>
        <dd><Amount value={proposal.amount} /></dd>
      </div>
      <div>
        <dt>{translate($locale, 'Signatures lost')}</dt>
        <dd>
          {translate($locale, '{signed} of {required} collected', {
            signed: externalProposal?.signed ?? 0,
            required: externalProposal?.required ?? 1
          })}
        </dd>
      </div>
    </dl>
    {#if cancelError}<WarningNotice tone="danger" icon role="alert" body={cancelError} />{/if}
    <div class="modal-footer">
      <Button
        variant="secondary"
        disabled={broadcasting}
        onclick={() => {
          cancelOpen = false;
          cancelError = '';
        }}>{translate($locale, accelerationConfirmed ? 'Back' : 'Keep payment')}</Button
      ><Button
        variant="danger"
        loading={broadcasting}
        loadingLabel={translate($locale, 'Canceling payment…')}
        onclick={confirmCancelProposal}
        >{translate($locale, accelerationConfirmed ? 'Discard proposal' : 'Cancel payment')}</Button
      >
    </div>{/if}</Modal
>
<RecipientAddressModal
  open={addressOpen}
  address={proposal?.recipient ?? ''}
  label={translate($locale, proposal?.label ?? '')}
  labels={proposal?.labels ?? (proposal ? [proposal.label] : [])}
  onclose={() => (addressOpen = false)}
/>
<RecipientAddressModal
  open={changeAddressOpen}
  address={proposal?.changeAddresses[0] ?? ''}
  label={translate($locale, 'Wallet change')}
  title={translate($locale, 'Change address')}
  description={translate(
    $locale,
    'This output was verified by the Rust wallet as controlled by this wallet.'
  )}
  detail={translate($locale, 'Internal wallet output · not the recipient')}
  onclose={() => (changeAddressOpen = false)}
/>
<RecipientAddressModal
  open={hardwareAddressOpen}
  address={hardwareRecipient}
  label={translate($locale, proposal?.label ?? '')}
  labels={proposal?.labels ?? (proposal ? [proposal.label] : [])}
  title={translate($locale, 'Address shown on hardware')}
  description=""
  detail=""
  onclose={() => (hardwareAddressOpen = false)}
/>
<RecipientAddressModal
  open={hardwareChangeAddressOpen}
  address={hardwareChangeAddress}
  label={translate($locale, 'Wallet change')}
  title={translate($locale, 'Change shown on hardware')}
  description={translate(
    $locale,
    'Compare this exact wallet-controlled output with the hardware device.'
  )}
  detail={translate($locale, 'Internal wallet output · not the recipient')}
  onclose={() => (hardwareChangeAddressOpen = false)}
/>

<style>
  .send-page :global(.signing-transport-error) {
    margin-top: 14px;
  }

  /* Keep the original cascade weight while constraining these rules to this owner. */

  :global(.sign-card):where(.sign-card) {
    text-align: center;
  }
  .send-page .review-recipient-row {
    display: block;
    padding-block: 10px;
  }
  .send-page .review-recipient-row dd {
    width: 100%;
    max-width: 100%;
    margin-top: 5px;
    text-align: left;
  }
  .send-page .review-recipient-row .review-recipient-address {
    max-width: 100%;
    margin-left: 0;
    padding-inline: 0;
    overflow-wrap: anywhere;
    white-space: normal;
    text-align: left;
  }
  .send-page .success-fee-label {
    display: block;
    margin-top: 8px;
    color: var(--muted);
    font-size: var(--font-size-meta);
  }
  :global(.sign-card):where(.sign-card) :global(.sign-icon) {
    margin: 5px auto 18px;
  }
  :global(.sign-card):where(.sign-card) :global(h2) {
    font-size: 18px;
    margin: 0;
  }
  :global(.sign-card):where(.sign-card) > :global(p) {
    color: var(--muted);
    font-size: var(--font-size-meta);
    line-height: 1.5;
    max-width: 380px;
    margin: 8px auto 24px;
  }
  :global(.sign-card):where(.sign-card) :global(.sign-back-action) {
    margin-top: 8px;
  }
  :global(.sign-card):where(.sign-card) :global(.field) {
    text-align: left;
  }
  :global(.signed-transaction-review):where(.signed-transaction-review) > :global(.details-list) {
    border-top: 0;
  }
  :global(.signed-transaction-review):where(.signed-transaction-review)
    > :global(.details-list > div:last-child) {
    border-bottom: 0;
  }
  :global(.signed-transaction-review):where(.signed-transaction-review) {
    width: 100%;
    box-sizing: border-box;
    margin: 4px 0 12px;
    padding: 0 14px 5px;
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    background: var(--surface-control);
    text-align: left;
  }
  :global(.signed-transaction-review):where(.signed-transaction-review) :global(.details-list) {
    margin: 0;
  }
  :global(.signed-transaction-review):where(.signed-transaction-review) > :global(.details-list) {
    border-top: 0;
  }
  :global(.signed-transaction-review):where(.signed-transaction-review)
    :global(.proposal-review-details) {
    margin-top: 2px;
    border-bottom: 0;
  }
  @media (max-width: 760px) {
    .send-stage-card :global(.split-actions .button) {
      scroll-margin-block: calc(160px + env(safe-area-inset-bottom));
    }
  }
</style>
