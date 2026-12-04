<script lang="ts">
  import { locale } from '$lib/i18n';
  import { translate, localizedError } from '$lib/i18n-catalog';
  import {
    AlertTriangle,
    Check,
    CircleDot,
    Copy,
    Cpu,
    Download,
    ExternalLink,
    FileUp,
    LockKeyhole,
    QrCode,
    RefreshCw,
    ScanLine,
    Trash2,
    X
  } from '@lucide/svelte';
  import { onDestroy, onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { page } from '$app/state';
  import Button from '$lib/components/Button.svelte';
  import LoadFailure from '$lib/components/LoadFailure.svelte';
  import WalletSkeleton from '$lib/components/WalletSkeleton.svelte';
  import PermanentLabelEditor from '$lib/components/PermanentLabelEditor.svelte';
  import HardwareActionPrompt from '$lib/components/HardwareActionPrompt.svelte';
  import HardwareDeviceList from '$lib/components/HardwareDeviceList.svelte';
  import TransactionReviewDetails from '$lib/components/TransactionReviewDetails.svelte';
  import Modal from '$lib/components/Modal.svelte';
  import PasswordField from '$lib/components/PasswordField.svelte';
  import UrQrScanner from '$lib/components/UrQrScanner.svelte';
  import PaymentRequestQrScanner from '$lib/components/PaymentRequestQrScanner.svelte';
  import RecipientAddressModal from '$lib/components/RecipientAddressModal.svelte';
  import SendProgress from '$lib/components/SendProgress.svelte';
  import SignerSummary from '$lib/components/SignerSummary.svelte';
  import TrezorPinModal from '$lib/components/TrezorPinModal.svelte';
  import SignerPolicyReview from '$lib/components/SignerPolicyReview.svelte';
  import ColdcardPolicySetup from '$lib/components/ColdcardPolicySetup.svelte';
  import WarningNotice from '$lib/components/WarningNotice.svelte';
  import { copyText } from '$lib/clipboard';
  import { toast } from '$lib/stores/toasts';
  import { coldcardPolicyFilename, psbtFilename, readTransferFile } from '$lib/transfer';
  import {
    feeRate,
    isPrototypeWallet,
    sats,
    walletService,
    WalletError,
    type AutomaticSelectionStrategy,
    type CoinSelection,
    type CoinSelectionPreview,
    type FeeEstimates,
    type AccelerationQuote,
    type CpfpAccelerationQuote,
    type HardwareDevice,
    type HardwareIdentity,
    type MultisigProposal,
    type MultisigWallet,
    type PolicyVerificationAddress,
    type SignerPolicyVerification,
    type WalletErrorCode
  } from '$lib/wallet';
  import type { LabelSuggestion, PolicySignerGroup, Utxo } from '$lib/types';
  import { defaultConfig, networkName, transactionExplorerUrl } from '$lib/config';
  import {
    addressPrefixForNetwork,
    hasAddressPrefixForNetwork,
    normalizePermanentLabel,
    isContinuityPolicyType,
    policySignerRoleLabel,
    validPolicyMaturity,
    walletPolicyPresentation
  } from '$lib/wallet/policy';
  import { compactAddress, compactIdentifier, groupAddressForDisplay } from '$lib/address-display';
  import {
    accelerationOriginalConfirmed,
    accelerationUnavailableDescription,
    accelerationUnavailableTitle
  } from '$lib/wallet/acceleration-presentation';
  import {
    automaticStrategyMessage,
    presentedCoinSelection,
    toggleManualCoin
  } from '$lib/wallet/coin-selection-presentation';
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
    addressForHardwareDisplay,
    testnetAddressDisplayName
  } from '$lib/wallet/hardware-display';
  import {
    matchingPolicyVerification,
    policyReadinessLabel,
    policyRegistrationProfile,
    repeatsPolicyAuthorizationWhenSigning,
    requiresInteractivePolicyVerification,
    requiresPolicySetup,
    savedSignerCandidatesForDevice,
    shouldShowColdcardPolicyHelp
  } from '$lib/hardware/policy-readiness';
  import {
    hardwareDeviceStateLabel,
    hardwareWalletMembership,
    type HardwareWalletMembership
  } from '$lib/hardware/discovery';
  import { fly } from 'svelte/transition';
  import { discreetMode } from '$lib/privacy';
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
  import { latestActiveProposal, proposalInputsUnavailable } from '$lib/wallet/proposal-resume';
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
  let wallet = $state<MultisigWallet | null>(null),
    proposal = $state<MultisigProposal | null>(null),
    estimates = $state<FeeEstimates | null>(null);
  let feeLoading = $state(false);
  let feeChoiceRevision = 0;
  let address = $state(''),
    label = $state(''),
    amount = $state(''),
    selectedRate = $state<number | ''>(0),
    pin = $state(''),
    imported = $state(''),
    txid = $state(''),
    persistencePending = $state(false),
    broadcastExplorerError = $state(''),
    error = $state(''),
    importError = $state(''),
    feeEstimateError = $state(''),
    deviceError = $state(''),
    cancelError = $state('');
  let selectedLabels = $state<string[]>([]);
  let broadcastTxidCopied = $state(false);
  let psbtCopied = $state(false);
  let signingMethodsOpen = $state(false);
  let labelSuggestions = $state<LabelSuggestion[]>([]);
  let visibleSuggestions = $derived(
    visibleLabelSuggestions(labelSuggestions, label, VISIBLE_LABEL_SUGGESTION_LIMIT, selectedLabels)
  );
  let submissionLabels = $derived(permanentLabelsForSubmission(selectedLabels, label));
  let discardError = $state(''),
    discardSigner = $state<{ label: string; fingerprint?: string | null } | null>(null);
  let busy = $state(false),
    savingPsbt = $state(false),
    deviceOpen = $state(false),
    addressOpen = $state(false),
    changeAddressOpen = $state(false),
    hardwareAddressOpen = $state(false),
    hardwareChangeAddressOpen = $state(false),
    importOpen = $state(false),
    qrOpen = $state(false),
    qrScanOpen = $state(false),
    paymentScanOpen = $state(false),
    cancelOpen = $state(false),
    exitOpen = $state(false),
    devices = $state<HardwareDevice[]>([]),
    activeHardwareDevice = $state<HardwareDevice | null>(null),
    urFrames = $state<string[]>([]),
    scannedFrames = $state<string[]>([]);
  let paymentScanError = $state('');
  let paymentRequestNotice = $state('');
  let pinOpen = $state(false),
    pinBusy = $state(false),
    pinChallenge = $state(''),
    pinPositions = $state(''),
    pinError = $state(''),
    pinErrorCode = $state<WalletErrorCode | ''>(''),
    pinDevice = $state<HardwareDevice | null>(null);
  let policyReviewOpen = $state(false),
    policyReviewBusy = $state(false),
    policyReviewError = $state(''),
    policyReviewDevice = $state<HardwareDevice | null>(null),
    policyVerifications = $state<SignerPolicyVerification[]>([]);
  let policyAddress = $state<PolicyVerificationAddress | null>(null);
  let coldcardSetupOpen = $state(false),
    coldcardSetupBusy = $state(false),
    coldcardSetupError = $state(''),
    coldcardSetupDevice = $state<HardwareDevice | null>(null);
  let accelerationRequest = $state<{ txid: string; method: 'rbf' | 'cpfp' } | null>(
    initialAcceleration
  );
  let accelerationLoading = $state(Boolean(initialAcceleration));
  let accelerationConfirmed = $state(false);
  let rbfQuote = $state<AccelerationQuote | null>(null);
  let cpfpQuote = $state<CpfpAccelerationQuote | null>(null);
  let accelerationQuoteFailed = $state(false);
  let accelerationQuoteRevision = 0;
  let accelerationQuoteTimer: ReturnType<typeof setTimeout> | undefined;
  let accelerationSyncPaused = false;
  const broadcastExplorerUrl = $derived(
    txid ? transactionExplorerUrl(defaultConfig.network, txid) : null
  );
  let hardwareAction = $state<'scan' | 'identify' | 'sign'>('scan');
  let identifiedDevices = $state<Record<string, HardwareIdentity>>({});
  let unrelatedDeviceIds = $state<string[]>([]);
  let hardwareAttentionSignal = $state(0),
    hardwareCancelRequested = $state(false);
  let hardwareScanGeneration = 0;
  let coins = $state<Utxo[]>([]),
    selectedCoins = $state<string[]>([]),
    showCoins = $state(false),
    available = $state(0);
  let automaticStrategy = $state<AutomaticSelectionStrategy>('balanced');
  let maxSpendQuote = $state<MaxSpendQuote | null>(null);
  let maxSpendActive = $state(false);
  let maxSpendRefreshing = $state(false);
  let maxSpendRequestRevision = 0;
  let maxSpendFeeTimer: ReturnType<typeof setTimeout> | undefined;
  let renewalMode = $state(false),
    renewalCoin = $state<Utxo | null>(null);
  let delayedSpendMode = $state(false),
    delayedSpendCoin = $state<Utxo | null>(null);
  let selectionPreview = $state<CoinSelectionPreview | null>(null),
    selectionPreviewRevision = 0;
  let draftStep = $state<1 | 2>(1);
  let draftWalletId = '';
  let restoredPaymentDraft = false;
  let hasPaymentDraft = $state(false);
  let savingDraft = $state(false);
  let discardDraftOpen = $state(false);
  let discardingDraft = $state(false);
  let discardDraftError = $state('');
  let suppressDraftSave = false;
  const selection = $derived<CoinSelection>(
    presentedCoinSelection(selectedCoins, automaticStrategy)
  );
  const automaticStrategyLabel = $derived(
    translate($locale, automaticStrategyMessage(automaticStrategy))
  );
  const frozenAmount = $derived(
    coins.filter((coin) => coin.frozen).reduce((total, coin) => total + coin.amount, 0)
  );
  const selectedReadyCoins = $derived(
    coins.filter((coin) => {
      const maturity = validPolicyMaturity(coin);
      return (
        selectedCoins.includes(coin.outpoint) &&
        maturity?.state === 'mature' &&
        maturity.delayedSpendSupported
      );
    })
  );
  const recoveryReadyCoins = $derived(
    coins.filter((coin) => {
      const maturity = validPolicyMaturity(coin);
      return !coin.frozen && maturity?.state === 'mature' && maturity.delayedSpendSupported;
    })
  );
  const recoveryReadyKeyName = $derived(
    (recoveryReadyCoins[0] ? validPolicyMaturity(recoveryReadyCoins[0]) : null)?.policyType ===
      'inheritance'
      ? 'heir key'
      : 'recovery key'
  );
  const regularRequired = $derived(
    wallet?.recoveryTemplate?.type === 'recovery'
      ? wallet.recoveryTemplate.immediate.threshold
      : (wallet?.threshold ?? 1)
  );
  const proposalReadyCoins = $derived.by(() => {
    const reviewed = proposal;
    return reviewed
      ? coins.filter(
          (coin) =>
            reviewed.selectedOutpoints.includes(coin.outpoint) &&
            validPolicyMaturity(coin)?.state === 'mature'
        )
      : [];
  });
  const showColdcardPolicyHelp = $derived(
    shouldShowColdcardPolicyHelp(wallet?.cosigners ?? [], devices, policyVerifications)
  );
  const selectedRateNumber = $derived(Number(selectedRate)),
    customFeeValid = $derived(
      Number.isFinite(selectedRateNumber) && selectedRateNumber > 0 && selectedRateNumber <= 10_000
    );
  const amountSats = $derived(parseAmountInput(amount, $denomination)),
    quotedMaxFee = $derived(
      matchingMaxSpendFee(maxSpendQuote, {
        recipient: address,
        feeRate: selectedRateNumber,
        coinSelection: selection,
        amount: amountSats
      })
    ),
    estimatedFee = $derived(quotedMaxFee ?? Math.ceil(selectedRateNumber * 220)),
    amountFeedback = $derived(
      !amount.trim()
        ? ''
        : !Number.isSafeInteger(amountSats) || amountSats <= 0
          ? 'Enter an amount greater than zero in the selected unit.'
          : amountSats + estimatedFee > available
            ? 'Amount plus fee exceeds your available balance.'
            : ''
    ),
    addressValid = $derived(hasAddressPrefixForNetwork(address, defaultConfig.network)),
    valid = $derived(
      addressValid &&
        submissionLabels.length > 0 &&
        Number.isSafeInteger(amountSats) &&
        amountSats > 0 &&
        amountSats + estimatedFee <= available &&
        customFeeValid &&
        !maxSpendRefreshing &&
        (!maxSpendActive || quotedMaxFee !== null)
    );
  const intentValid = $derived(addressValid && submissionLabels.length > 0);
  const progressStep = $derived<1 | 2 | 3>(proposal ? 3 : draftStep);
  const renewalMaturity = $derived(renewalCoin ? validPolicyMaturity(renewalCoin) : null);
  const renewalKeyName = $derived(
    renewalMaturity?.policyType === 'inheritance' ? 'Heir key' : 'Recovery key'
  );
  let namedPaths = $state<import('$lib/wallet/contracts').SpendingPathDetails[]>([]);
  let namedPathIndex = $state(1);
  const selectedNamedPath = $derived(
    namedPaths.find((path) => path.index === Number(namedPathIndex))
  );
  const pathGroupRequirement = (group: PolicySignerGroup) =>
    translate($locale, '{count} of {total} {group}', {
      count: group.required,
      total: group.signers.length,
      group: translate($locale, group.label)
    });
  const delayedSpendMaturity = $derived(
    delayedSpendCoin ? validPolicyMaturity(delayedSpendCoin) : null
  );
  const delayedSpendKeyName = $derived(
    isContinuityPolicyType(wallet?.policyType)
      ? 'selected signers'
      : delayedSpendMaturity?.policyType === 'inheritance'
        ? 'heir key'
        : 'recovery key'
  );
  const renewalValid = $derived(
    renewalMode && renewalCoin !== null && submissionLabels.length > 0 && customFeeValid
  );
  const delayedSpendValid = $derived(
    delayedSpendMode &&
      delayedSpendCoin !== null &&
      (namedPaths.length === 0 || selectedNamedPath?.available === true) &&
      addressValid &&
      submissionLabels.length > 0 &&
      customFeeValid
  );
  const signaturesRemaining = $derived(
    proposal ? Math.max(0, proposal.required - proposal.signed) : 0
  );
  const signatureRequirementLabel = $derived(
    proposal?.spendingPathDetails?.available === false
      ? translate(
          $locale,
          proposal.spendingPathDetails.reason ?? 'The selected spending path is unavailable.'
        )
      : proposal && !proposal.canFinalize && signaturesRemaining === 0
        ? translate(
            $locale,
            'Required signer roles are still missing. Review the selected spending path.'
          )
        : translate(
            $locale,
            signaturesRemaining === 1
              ? '{count} more signature required'
              : '{count} more signatures required',
            { count: signaturesRemaining }
          )
  );
  const eligibleSignerSet = $derived.by(() => {
    if (proposal)
      return new Set(proposal.eligibleSignerFingerprints.map((item) => item.toLowerCase()));
    if (wallet?.recoveryTemplate?.type !== 'recovery') return null;
    const ids = new Set(
      delayedSpendMode
        ? wallet.recoveryTemplate.recovery.signerIds
        : wallet.recoveryTemplate.immediate.signerIds
    );
    return new Set(
      wallet.cosigners
        .filter((item) => ids.has(item.id))
        .map((item) => item.fingerprint.toLowerCase())
    );
  });
  const signerItems = $derived(
    (wallet?.cosigners ?? [])
      .filter(
        (signer) => !eligibleSignerSet || eligibleSignerSet.has(signer.fingerprint.toLowerCase())
      )
      .map((signer) => ({
        label: signer.label,
        fingerprint: signer.fingerprint,
        detail:
          signer.deviceType ??
          translate($locale, '{source} signer', { source: translate($locale, signer.source) })
      }))
  );
  const hardwareDeviceIdentity = $derived(
    activeHardwareDevice ? `${activeHardwareDevice.label} ${activeHardwareDevice.model}` : ''
  );
  const hardwareTestnetAddressDevice = $derived(
    proposal?.recipientTestnetAlias ? testnetAddressDisplayName(hardwareDeviceIdentity) : null
  );
  const hardwareRecipient = $derived(
    addressForHardwareDisplay(
      proposal?.recipient ?? '',
      proposal?.recipientTestnetAlias,
      hardwareDeviceIdentity
    )
  );
  const hardwareChangeAddress = $derived(
    addressForHardwareDisplay(
      proposal?.changeAddresses[0] ?? '',
      proposal?.changeTestnetAliases[0],
      hardwareDeviceIdentity
    )
  );
  $effect(() => {
    const outpoints = selectedCoins,
      target = Number.isSafeInteger(amountSats) && amountSats > 0 ? amountSats : 0,
      revision = ++selectionPreviewRevision;
    if (!outpoints.length) {
      selectionPreview = null;
      return;
    }
    selectionPreview = null;
    const timer = window.setTimeout(() => {
      void walletService
        .previewMultisigCoinSelection(outpoints, sats(target))
        .then((preview) => {
          if (revision === selectionPreviewRevision) selectionPreview = preview;
        })
        .catch(() => {
          if (revision === selectionPreviewRevision) selectionPreview = null;
        });
    }, 200);
    return () => window.clearTimeout(timer);
  });
  function clearDraftError() {
    error = '';
  }
  function activateDelayedSpend(candidate: Utxo) {
    delayedSpendMode = true;
    delayedSpendCoin = candidate;
    renewalMode = false;
    renewalCoin = null;
    selectedCoins = [candidate.outpoint];
    error = '';
  }
  let walletLoadActive = true;
  let walletLoadGeneration = 0;
  let walletLoading = $state(true);
  let walletLoadError = $state('');
  onDestroy(() => {
    if (!suppressDraftSave && !savingDraft) void saveCurrentDraft();
    sendOperations.dispose();
    walletLoadActive = false;
    accelerationQuoteRevision += 1;
    if (accelerationQuoteTimer) clearTimeout(accelerationQuoteTimer);
    if (maxSpendFeeTimer) clearTimeout(maxSpendFeeTimer);
    hardwareScanGeneration += 1;
    pin = '';
    imported = '';
    pinPositions = '';
    pinChallenge = '';
    if (accelerationSyncPaused) walletShell.resumeAutomaticSync();
  });
  onMount(() => {
    if (initialAcceleration) {
      void walletShell.pauseAutomaticSync().then(() => {
        if (!walletLoadActive) {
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
        event.walletKind !== 'multisig' ||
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
    if (busy && (deviceOpen || pinOpen || policyReviewOpen)) {
      void walletService.cancelHardwareOperations(true).catch((cause) => {
        cancelError = localizedError(cause, $locale);
      });
    }
    accelerationConfirmed = true;
    pin = '';
    importOpen = false;
    qrScanOpen = false;
    pinOpen = false;
    deviceOpen = false;
    hardwareCancelRequested = true;
  }
  async function loadFeeEstimates(current: () => boolean, restoredPaymentDraft: boolean) {
    const feeChoice = feeChoiceRevision;
    feeLoading = true;
    feeEstimateError = '';
    const result = await sendOperations.estimateFees(current);
    if (!result) return;
    feeLoading = false;
    if (result.status === 'ready') {
      estimates = result.value;
      if (!restoredPaymentDraft && feeChoice === feeChoiceRevision) {
        selectedRate = Number(estimates.standard);
      }
    } else {
      feeEstimateError = localizedError(
        result.cause,
        $locale,
        'Bitcoin Core fee estimates are unavailable.'
      );
      toast({
        title: 'Fee estimates unavailable',
        description: feeEstimateError,
        tone: 'danger'
      });
    }
  }
  async function loadWallet() {
    const generation = ++walletLoadGeneration;
    const walletId = walletShell.selectedWalletId();
    const current = () =>
      walletLoadActive &&
      generation === walletLoadGeneration &&
      walletId === walletShell.selectedWalletId();
    walletLoading = true;
    walletLoadError = '';
    if (accelerationRequest) accelerationQuoteFailed = false;
    const params = page.url.searchParams,
      requested = params.get('coins')?.split(',').filter(Boolean) ?? [],
      requestedProposalId = params.get('proposal'),
      renewalRequested = params.get('renewProtection') === '1',
      delayedSpendRequested = params.get('delayedSpend') === '1',
      method = params.get('accelerate'),
      txid = params.get('txid');
    const acceleratedEntry = txid && (method === 'rbf' || method === 'cpfp');
    try {
      const [loadedWallet, preloadedSnapshot, proposals, registry] = await Promise.all([
        walletService.multisigWallet().then((value) => {
          if (current()) wallet = value;
          return value;
        }),
        requestedProposalId && !acceleratedEntry ? null : walletService.multisigSnapshot(),
        walletService.multisigProposals(),
        walletService.profiles()
      ]);
      if (!current()) return;
      wallet = loadedWallet;
      const selectedProfile = registry.wallets.find(
        (profile) => profile.id === registry.selectedWalletId
      );
      draftWalletId = selectedProfile?.kind === 'multisig' ? selectedProfile.id : '';
      const active = acceleratedEntry
        ? null
        : requestedProposalId
          ? (proposals.find((item) => item.proposalId === requestedProposalId) ?? null)
          : latestActiveProposal(proposals);
      // A standard saved review already has authoritative amounts and inputs.
      // Special policies still need coin maturity and acceleration needs the
      // saved original's confirmation status.
      const standardReview =
        loadedWallet &&
        active?.spendPath === 'primary' &&
        !active.acceleration &&
        !loadedWallet.recoveryTemplate &&
        (!loadedWallet.policyType || loadedWallet.policyType === 'standard');
      const snapshot =
        preloadedSnapshot ?? (standardReview ? null : await walletService.multisigSnapshot());
      if (!current()) return;
      if (snapshot) {
        coins = snapshot.utxos;
        labelSuggestions = snapshot.labelSuggestions;
      }
      void walletService
        .multisigSignerPolicyVerifications()
        .then((verifications) => {
          if (current()) policyVerifications = verifications;
        })
        .catch(() => undefined);
      void walletService
        .multisigPolicyVerificationAddress()
        .then((verificationAddress) => {
          if (current()) policyAddress = verificationAddress;
        })
        .catch(() => undefined);
      selectedCoins = requested.filter((outpoint) =>
        coins.some((coin) => coin.outpoint === outpoint && !coin.frozen)
      );
      const snapshotCurrent = snapshot?.chainTip.status === 'recent';
      if (renewalRequested && proposals.length === 0 && selectedCoins.length === 1) {
        const candidate = coins.find((coin) => coin.outpoint === selectedCoins[0]) ?? null;
        const maturity = candidate ? validPolicyMaturity(candidate) : null;
        if (
          candidate &&
          (maturity?.state === 'mature' ||
            (isContinuityPolicyType(maturity?.policyType) && candidate.confirmations > 0)) &&
          snapshotCurrent
        ) {
          renewalMode = true;
          renewalCoin = candidate;
        } else {
          toast({
            title: translate($locale, 'Protection renewal unavailable'),
            description: translate(
              $locale,
              snapshotCurrent
                ? 'Choose one coin whose recovery or heir key can already spend.'
                : 'Sync the wallet before renewing protection.'
            ),
            tone: 'danger'
          });
        }
      } else if (renewalRequested && proposals.length > 0) {
        toast({
          title: translate($locale, 'Payment already in progress'),
          description: translate($locale, 'Finish or cancel it before renewing another coin.'),
          tone: 'danger'
        });
      } else if (delayedSpendRequested && proposals.length === 0 && selectedCoins.length === 1) {
        const candidate = coins.find((coin) => coin.outpoint === selectedCoins[0]) ?? null;
        const maturity = candidate ? validPolicyMaturity(candidate) : null;
        if (
          candidate &&
          maturity?.state === 'mature' &&
          maturity.delayedSpendSupported &&
          snapshotCurrent
        ) {
          delayedSpendMode = true;
          delayedSpendCoin = candidate;
          const nextnamedPaths = await walletService.multisigSpendingPaths(candidate.outpoint);
          if (!current()) return;
          namedPaths = nextnamedPaths;
          namedPathIndex = namedPaths.find((path) => path.index > 0 && path.available)?.index ?? 1;
        } else {
          toast({
            title: translate($locale, 'Recovery key unavailable'),
            description: translate(
              $locale,
              snapshotCurrent
                ? 'Choose one coin whose extra key is ready.'
                : 'Sync the wallet before using the extra key.'
            ),
            tone: 'danger'
          });
        }
      }
      if (!acceleratedEntry) {
        if (active) {
          if (draftWalletId) await walletService.clearPaymentDraft(draftWalletId);
          if (!current()) return;
          proposal = active;
          address = active.recipient;
          selectedLabels = active.labels ?? [active.label];
          label = '';
          amount = String(active.amount);
          draftStep = 2;
        } else if (requestedProposalId) {
          error = translate($locale, 'This saved payment is no longer available.');
        }
      }
      if (
        accelerationOriginalConfirmed(
          proposal?.acceleration?.originalTxid ?? txid,
          snapshot?.transactions ?? []
        )
      ) {
        markAccelerationConfirmed();
      }
      if (!proposal && !renewalMode && !delayedSpendMode && !accelerationRequest && draftWalletId) {
        const savedDraft = await walletService.paymentDraft(draftWalletId);
        if (!current()) return;
        if (savedDraft?.kind === 'multisig') {
          restoredPaymentDraft = true;
          hasPaymentDraft = true;
          address = savedDraft.address;
          selectedLabels = savedDraft.labels;
          label = '';
          amount = savedDraft.amount;
          draftStep = savedDraft.stage;
          selectedRate = savedDraft.selectedRate;
          automaticStrategy = savedDraft.automaticStrategy;
          if (!requested.length) {
            selectedCoins = savedDraft.selectedCoins.filter((outpoint) =>
              coins.some((coin) => coin.outpoint === outpoint && !coin.frozen)
            );
          }
        }
      }
      updateAvailable();
      if (proposal) return;
      if (!acceleratedEntry && !renewalMode && !delayedSpendMode) {
        void loadFeeEstimates(current, restoredPaymentDraft);
        return;
      }
      await loadFeeEstimates(current, restoredPaymentDraft);
      if (!current()) return;
      if (txid && (method === 'rbf' || method === 'cpfp')) {
        accelerationRequest = { txid, method };
        if (method === 'rbf') {
          const nextrbfQuote = await walletService.quoteRbf(txid);
          if (!current()) return;
          rbfQuote = nextrbfQuote;
          selectedRate = Number(rbfQuote.targetFeeRate);
          accelerationQuoteFailed = false;
        } else if (estimates) {
          const nextcpfpQuote = await walletService.quoteCpfp(txid);
          if (!current()) return;
          cpfpQuote = nextcpfpQuote;
          selectedRate = Number(cpfpQuote.targetFeeRate);
          accelerationQuoteFailed = false;
        } else {
          selectedRate = '';
        }
      }
    } catch (cause) {
      if (!current()) return;
      if (accelerationRequest) {
        accelerationQuoteFailed = true;
        if (accelerationRequest.method === 'rbf' && !rbfQuote) selectedRate = '';
        feeEstimateError = accelerationUnavailableDescription(
          accelerationRequest.method,
          cause,
          $locale
        );
      } else walletLoadError = localizedError(cause, $locale, 'Could not load wallet.');
    } finally {
      if (current()) {
        accelerationLoading = false;
        walletLoading = false;
      }
    }
  }
  function submitIntentOnEnter(event: KeyboardEvent) {
    if (event.key !== 'Enter') return;
    event.preventDefault();
    continueToAmount();
  }
  async function continueToAmount() {
    if (
      !intentValid ||
      savingDraft ||
      suppressDraftSave ||
      proposal ||
      renewalMode ||
      delayedSpendMode ||
      walletLoading ||
      walletLoadError ||
      (!draftWalletId && !isPrototypeWallet)
    )
      return;
    error = '';
    selectedLabels = submissionLabels;
    label = '';
    // The browser prototype can browse this route with a single-key wallet
    // selected. Keep that preview ephemeral; never save against another wallet.
    if (!draftWalletId) {
      draftStep = 2;
      return;
    }
    savingDraft = true;
    const result = await saveCurrentDraft(2);
    if (!result) return;
    savingDraft = false;
    if (result?.status === 'failed') {
      error = localizedError(result.cause, $locale, 'Could not save payment draft.');
      toast({ title: 'Could not save payment draft', description: error, tone: 'danger' });
    } else draftStep = 2;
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
      error = '';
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
  async function saveCurrentDraft(stage: 1 | 2 = draftStep) {
    if (
      walletLoading ||
      walletLoadError ||
      suppressDraftSave ||
      !draftWalletId ||
      proposal ||
      renewalMode ||
      delayedSpendMode ||
      !addressValid ||
      submissionLabels.length === 0
    )
      return;
    const result = await sendOperations.saveDraft({
      kind: 'multisig',
      walletId: draftWalletId,
      address,
      labels: [...submissionLabels],
      amount,
      stage,
      selectedCoins: [...selectedCoins],
      automaticStrategy,
      selectedRate: selectedRateNumber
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
        if (walletLoadActive && draftWalletId === walletShell.selectedWalletId()) {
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
    busy = true;
    error = '';
    try {
      proposal = await walletService.prepareMultisigPayment(
        address,
        submissionLabels,
        sats(amountSats),
        feeRate(selectedRateNumber),
        selection
      );
      if (draftWalletId) {
        await walletService.clearPaymentDraft(draftWalletId);
        hasPaymentDraft = false;
      }
    } catch (cause) {
      error =
        cause instanceof WalletError && cause.code === 'insufficient_funds'
          ? `The amount plus network fee exceeds the ${selectedCoins.length ? 'selected coin balance' : 'available balance'}.`
          : localizedError(cause, $locale, 'Could not prepare payment.');
    } finally {
      busy = false;
    }
  }
  async function prepareRenewal() {
    if (!renewalValid || !renewalCoin) return;
    busy = true;
    error = '';
    try {
      proposal = await walletService.prepareMultisigPolicyRenewal(
        renewalCoin.outpoint,
        submissionLabels,
        feeRate(selectedRateNumber)
      );
    } catch (cause) {
      error = localizedError(cause, $locale, 'Could not prepare the protection renewal.');
    } finally {
      busy = false;
    }
  }
  async function prepareDelayedSpend() {
    if (!delayedSpendValid || !delayedSpendCoin) return;
    busy = true;
    error = '';
    try {
      proposal = await walletService.prepareMultisigDelayedSpend(
        delayedSpendCoin.outpoint,
        address,
        submissionLabels,
        feeRate(selectedRateNumber),
        Number(namedPathIndex)
      );
    } catch (cause) {
      error = localizedError(cause, $locale, 'Could not prepare recovery-key payment.');
    } finally {
      busy = false;
    }
  }
  async function useMaxAmount(requestedFeeRate = selectedRateNumber, announce = true) {
    if (!addressValid || requestedFeeRate <= 0) return;
    if (maxSpendFeeTimer) clearTimeout(maxSpendFeeTimer);
    maxSpendFeeTimer = undefined;
    const requestRevision = ++maxSpendRequestRevision;
    maxSpendRefreshing = true;
    error = '';
    const request = {
      recipient: address,
      feeRate: requestedFeeRate,
      coinSelection:
        selection.mode === 'manual'
          ? { mode: 'manual' as const, outpoints: [...selection.outpoints] }
          : { mode: 'auto' as const, strategy: selection.strategy }
    };
    try {
      const maximum = await walletService.maxMultisigSpend(
        request.recipient,
        feeRate(request.feeRate),
        request.coinSelection
      );
      if (
        !isCurrentMaxSpendResponse(requestRevision, maxSpendRequestRevision, request, {
          recipient: address,
          feeRate: selectedRateNumber,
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
      if (requestRevision === maxSpendRequestRevision)
        error = localizedError(cause, $locale, 'Maximum amount could not be calculated.');
    } finally {
      if (requestRevision === maxSpendRequestRevision) maxSpendRefreshing = false;
    }
  }

  function toggleAmountInputDenomination() {
    const next = $denomination === 'btc' ? 'sats' : 'btc';
    const converted = convertAmountInput(amount, $denomination, next);
    if (converted === null) return;
    amount = converted;
    setDenomination(next);
  }
  function updatePaymentFeeRate(rate: number) {
    feeChoiceRevision += 1;
    const refreshMaximum = maxSpendActive;
    selectedRate = rate;
    clearDraftError();
    if (maxSpendFeeTimer) clearTimeout(maxSpendFeeTimer);
    if (refreshMaximum) {
      // Invalid intermediate edits must not leave the previous fee's maximum spendable.
      maxSpendRequestRevision += 1;
      maxSpendQuote = null;
      maxSpendRefreshing = Number.isFinite(rate) && rate > 0;
      if (maxSpendRefreshing) {
        maxSpendFeeTimer = setTimeout(() => void useMaxAmount(rate, false), 180);
      }
    }
  }
  async function refreshAccelerationQuote(revision = ++accelerationQuoteRevision) {
    const request = accelerationRequest;
    if (!request || !customFeeValid) return;
    const result = await requestAccelerationQuote(
      walletService,
      request,
      feeRate(selectedRateNumber),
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
    selectedRate = Number(result.quote.targetFeeRate);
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
    busy = true;
    feeEstimateError = '';
    try {
      if (request.method === 'rbf') {
        rbfQuote = await walletService.quoteRbf(request.txid, feeRate(selectedRateNumber));
        selectedRate = Number(rbfQuote.targetFeeRate);
      } else {
        cpfpQuote = await walletService.quoteCpfp(request.txid, feeRate(selectedRateNumber));
        selectedRate = Number(cpfpQuote.targetFeeRate);
      }
      accelerationQuoteFailed = false;
      proposal = await walletService.prepareMultisigAcceleration(
        request.txid,
        request.method,
        feeRate(selectedRateNumber)
      );
      accelerationRequest = null;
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
      busy = false;
    }
  }
  function updateAvailable() {
    available = coins
      .filter(
        (coin) => !coin.frozen && (!selectedCoins.length || selectedCoins.includes(coin.outpoint))
      )
      .reduce((total, coin) => total + coin.amount, 0);
  }
  function toggleCoin(outpoint: string, checked: boolean) {
    error = '';
    selectedCoins = toggleManualCoin(selectedCoins, outpoint, checked);
    updateAvailable();
  }
  function useAutomatic() {
    error = '';
    selectedCoins = [];
    showCoins = false;
    updateAvailable();
  }
  function deviceHasSigned(device: HardwareDevice) {
    const fingerprint = identifiedDevices[device.id]?.fingerprint;
    return Boolean(
      fingerprint &&
      proposal?.signedFingerprints.some(
        (signedFingerprint) => signedFingerprint.toLowerCase() === fingerprint.toLowerCase()
      )
    );
  }
  function savedSignerForDevice(device: HardwareDevice) {
    const candidates = savedSignerCandidatesForDevice(
      { ...device, fingerprint: identifiedDevices[device.id]?.fingerprint ?? device.fingerprint },
      wallet?.cosigners ?? [],
      proposal?.eligibleSignerFingerprints ?? []
    );
    return candidates.length === 1 ? candidates[0] : null;
  }
  function devicePolicyVerification(device: HardwareDevice) {
    const signer = savedSignerForDevice(device);
    return signer ? matchingPolicyVerification(signer, policyVerifications) : null;
  }
  async function redirectExpiredHardwareSession(cause?: unknown): Promise<boolean> {
    if (cause && (!(cause instanceof WalletError) || cause.code !== 'wallet_locked')) return false;
    hardwareScanGeneration += 1;
    busy = false;
    pinBusy = false;
    deviceOpen = false;
    pinOpen = false;
    policyReviewOpen = false;
    coldcardSetupOpen = false;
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
  async function scan() {
    if (accelerationConfirmed) return;
    const releaseHardwareReview = walletShell.beginHardwareReview();
    const generation = ++hardwareScanGeneration;
    identifiedDevices = {};
    unrelatedDeviceIds = [];
    deviceOpen = true;
    activeHardwareDevice = null;
    hardwareAction = 'scan';
    busy = true;
    deviceError = '';
    try {
      if (!(await hardwareSessionIsUnlocked())) return;
      if (generation !== hardwareScanGeneration || !deviceOpen) return;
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
      if (generation === hardwareScanGeneration) busy = false;
    }
  }
  function closeHardwareScan() {
    if (busy && hardwareAction !== 'scan') {
      hardwareCancelRequested = true;
      hardwareAttentionSignal += 1;
      if (policyReviewOpen) {
        policyReviewError = 'Reject the request on the device.';
      }
      return;
    }
    hardwareScanGeneration += 1;
    busy = false;
    deviceOpen = false;
    identifiedDevices = {};
    unrelatedDeviceIds = [];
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
  function closePolicyReview() {
    if (policyReviewBusy) {
      if (busy && hardwareAction === 'sign') closeHardwareScan();
      return;
    }
    policyReviewOpen = false;
    policyReviewDevice = null;
    policyReviewError = '';
    deviceOpen = true;
  }
  async function handleHardware(device: HardwareDevice, pinResolved = false) {
    if (unrelatedDeviceIds.includes(device.id)) return;
    if (
      hardwareWalletMembership(
        device,
        (wallet?.cosigners ?? []).map((signer) => signer.fingerprint),
        (wallet?.cosigners ?? [])
          .map((signer) => signer.deviceType)
          .filter((deviceType): deviceType is string => Boolean(deviceType)),
        wallet?.cosigners ?? []
      ) === 'unrelated'
    )
      return;
    if (deviceHasSigned(device)) return;
    if (device.action === 'prompt_pin' && !pinResolved && !identifiedDevices[device.id]) {
      await startHardwarePin(device);
      return;
    }
    if (device.action === 'retry' || device.action === 'none') {
      deviceError = device.message;
      return;
    }
    if (!identifiedDevices[device.id]) {
      await identifyHardware(device);
      return;
    }
    const signer = savedSignerForDevice(device);
    const signerCandidates = savedSignerCandidatesForDevice(
      device,
      wallet?.cosigners ?? [],
      proposal?.eligibleSignerFingerprints ?? []
    );
    if (!signer && requiresInteractivePolicyVerification(device)) {
      deviceError =
        signerCandidates.length > 1
          ? 'More than one saved signer uses this device family. Select the intended signer to identify it.'
          : 'This device did not match an eligible signer for this payment.';
      return;
    }
    if (
      proposal &&
      signer &&
      !proposal.eligibleSignerFingerprints.some(
        (fingerprint) => fingerprint.toLowerCase() === signer.fingerprint.toLowerCase()
      )
    ) {
      deviceError = 'This payment needs a different wallet key.';
      return;
    }
    const profile = policyRegistrationProfile(device);
    if (!profile.supported && profile.registration === 'unsupported') {
      deviceError = `${profile.name} is not supported by Groot's pinned HWI release and is not physically certified.`;
      return;
    }
    const verification = signer ? matchingPolicyVerification(signer, policyVerifications) : null;
    if (
      signer &&
      wallet?.recoveryTemplate?.type !== 'recovery' &&
      profile.registration === 'file_once' &&
      !verification
    ) {
      coldcardSetupDevice = device;
      coldcardSetupError = '';
      deviceOpen = false;
      coldcardSetupOpen = true;
      return;
    }
    if (
      signer &&
      wallet?.recoveryTemplate?.type !== 'recovery' &&
      requiresInteractivePolicyVerification(device) &&
      (repeatsPolicyAuthorizationWhenSigning(device) || !verification)
    ) {
      policyReviewDevice = device;
      policyReviewError = '';
      deviceOpen = false;
      policyReviewOpen = true;
      return;
    }
    await sign(device);
  }
  async function identifyHardware(device: HardwareDevice) {
    if (busy) return;
    const releaseHardwareReview = walletShell.beginHardwareReview();
    const generation = hardwareScanGeneration;
    hardwareAction = 'identify';
    busy = true;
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
      busy = false;
    }
  }
  async function startHardwarePin(device: HardwareDevice) {
    const releaseHardwareReview = walletShell.beginHardwareReview();
    let continueWithoutPin = false;
    busy = true;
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
      const message = localizedError(cause, $locale, 'Could not start the PIN matrix.');
      pinErrorCode = cause instanceof WalletError ? cause.code : 'internal_error';
      pinError = message;
    } finally {
      releaseHardwareReview();
      busy = false;
      pinBusy = false;
    }
    if (continueWithoutPin) await handleHardware(device, true);
  }
  async function submitHardwarePin() {
    if (!pinChallenge || !pinPositions || pinBusy) return;
    const releaseHardwareReview = walletShell.beginHardwareReview();
    pinBusy = true;
    pinError = '';
    pinErrorCode = '';
    let positions = pinPositions;
    const unlockedDevice = pinDevice;
    pinPositions = '';
    try {
      await walletService.sendHardwarePin(pinChallenge, positions);
      pinChallenge = '';
      pinOpen = false;
      pinDevice = null;
      toast({
        title: 'Hardware signer unlocked',
        description: 'Continuing with this signer.',
        tone: 'success'
      });
      deviceOpen = true;
      if (unlockedDevice) await handleHardware(unlockedDevice, true);
      else await scan();
    } catch (cause) {
      if (await redirectExpiredHardwareSession(cause)) return;
      pinChallenge = '';
      pinErrorCode = cause instanceof WalletError ? cause.code : 'internal_error';
      pinError = localizedError(cause, $locale, 'Trezor did not accept that matrix entry.');
    } finally {
      releaseHardwareReview();
      positions = '';
      pinBusy = false;
    }
  }
  function closeHardwareReviewOverlays() {
    hardwareAddressOpen = false;
    hardwareChangeAddressOpen = false;
  }
  async function sign(device: HardwareDevice) {
    if (accelerationConfirmed || busy || policyReviewBusy) return;
    if (!proposal) return;
    const releaseHardwareReview = walletShell.beginHardwareReview();
    const reviewingPolicy = policyReviewOpen && policyReviewDevice?.id === device.id;
    activeHardwareDevice = device;
    hardwareAction = 'sign';
    hardwareCancelRequested = false;
    busy = true;
    policyReviewBusy = true;
    deviceError = '';
    policyReviewError = '';
    if (!reviewingPolicy) deviceOpen = true;
    try {
      proposal = await walletService.signMultisigWithHardware(
        proposal.proposalId,
        device.id,
        proposal.psbt
      );
      closeHardwareReviewOverlays();
      policyReviewOpen = false;
      policyReviewDevice = null;
      deviceOpen = false;
      toast({
        title: 'Signature added',
        description:
          proposal.spendingPathDetails?.available === false ||
          (!proposal.canFinalize && proposal.signed >= proposal.required)
            ? signatureRequirementLabel
            : translate($locale, '{signed} of {required} signatures', {
                signed: proposal.signed,
                required: proposal.required
              }),
        tone: 'success'
      });
    } catch (cause) {
      if (await redirectExpiredHardwareSession(cause)) return;
      closeHardwareReviewOverlays();
      policyReviewOpen = false;
      deviceOpen = !hardwareCancelRequested && !accelerationConfirmed;
      deviceError = hardwareCancelRequested
        ? ''
        : localizedError(cause, $locale, 'Device signing failed.');
    } finally {
      releaseHardwareReview();
      busy = false;
      policyReviewBusy = false;
      hardwareCancelRequested = false;
    }
  }
  function showTransactionDuringSigning() {
    policyReviewOpen = false;
    deviceOpen = true;
  }
  function showPolicyDuringSigning() {
    if (!busy || !policyReviewDevice) return;
    deviceOpen = false;
    policyReviewOpen = true;
  }
  async function verifyPolicyBeforeSigning() {
    const device = policyReviewDevice,
      signer = device ? savedSignerForDevice(device) : null;
    if (!device || !signer || policyReviewBusy) return;
    policyReviewBusy = true;
    policyReviewError = '';
    try {
      const verification = await walletService.verifyMultisigSignerPolicy(
        device.id,
        signer.fingerprint
      );
      policyVerifications = [
        verification,
        ...policyVerifications.filter(
          (item) =>
            item.signerFingerprint.toLowerCase() !== verification.signerFingerprint.toLowerCase()
        )
      ];
      toast({
        title: 'Wallet policy verified',
        description:
          'The device returned the correct first address. Continue to transaction signing.',
        tone: 'success'
      });
    } catch (cause) {
      policyReviewError = localizedError(
        cause,
        $locale,
        'The wallet policy could not be verified.'
      );
    } finally {
      policyReviewBusy = false;
    }
  }
  async function confirmColdcardPolicy() {
    const device = coldcardSetupDevice,
      signer = device ? savedSignerForDevice(device) : null;
    if (!device || !signer || coldcardSetupBusy) return;
    coldcardSetupBusy = true;
    coldcardSetupError = '';
    try {
      const verification = await walletService.acknowledgeColdcardPolicy(signer.fingerprint);
      policyVerifications = [
        verification,
        ...policyVerifications.filter(
          (item) =>
            item.signerFingerprint.toLowerCase() !== verification.signerFingerprint.toLowerCase()
        )
      ];
      coldcardSetupOpen = false;
      toast({
        title: 'Coldcard policy recorded',
        description: 'Continue with the transaction review on-device.',
        tone: 'success'
      });
      await sign(device);
    } catch (cause) {
      coldcardSetupError = localizedError(
        cause,
        $locale,
        'Could not record the Coldcard policy check.'
      );
    } finally {
      coldcardSetupBusy = false;
    }
  }
  async function importPsbt() {
    if (accelerationConfirmed) return;
    if (!proposal || !imported.trim()) return;
    busy = true;
    importError = '';
    error = '';
    try {
      proposal = await walletService.importMultisigProposal(
        proposal.proposalId,
        proposal.psbt,
        imported
      );
      imported = '';
      importOpen = false;
      toast({
        title: 'Signed PSBT merged',
        description: translate($locale, '{signed} of {required} signatures', {
          signed: proposal.signed,
          required: proposal.required
        }),
        tone: 'success'
      });
    } catch (cause) {
      importError = localizedError(cause, $locale, 'PSBT import failed.');
      toast({ title: 'Signed PSBT rejected', description: importError, tone: 'danger' });
    } finally {
      busy = false;
    }
  }
  function openPsbtImport() {
    imported = '';
    importError = '';
    error = '';
    importOpen = true;
  }
  function closePsbtImport() {
    if (busy) return;
    const durableError = importError;
    imported = '';
    importError = '';
    importOpen = false;
    error = durableError;
  }
  async function broadcast() {
    if (accelerationConfirmed) return;
    if (!proposal || !pin) return;
    busy = true;
    error = '';
    try {
      const result = await walletService.broadcastMultisigProposal(
        proposal.proposalId,
        proposal.psbt,
        pin
      );
      txid = result.txid;
      persistencePending = result.persistencePending === true;
      if (persistencePending) toast({ title: 'Local recording pending', tone: 'warning' });
    } catch (cause) {
      if (cause instanceof WalletError && cause.code === 'transaction_confirmed') {
        markAccelerationConfirmed();
        return;
      }
      error = localizedError(cause, $locale, 'Broadcast failed.');
    } finally {
      pin = '';
      busy = false;
    }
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
  async function confirmCancel() {
    if (!proposal || busy) return;
    busy = true;
    cancelError = '';
    try {
      await walletService.cancelMultisigProposal(proposal.proposalId);
      suppressDraftSave = true;
      proposal = null;
      address = '';
      label = '';
      amount = '';
      pin = '';
      draftStep = 1;
      cancelOpen = false;
      toast({
        title: translate(
          $locale,
          accelerationConfirmed ? 'Proposal discarded' : 'Payment canceled'
        ),
        description: 'The unsigned transaction and any collected signatures were discarded.'
      });
      await goto('/');
    } catch (cause) {
      cancelError = localizedError(cause, $locale, 'The payment could not be canceled.');
    } finally {
      busy = false;
    }
  }
  async function confirmDiscardSignature() {
    if (!proposal || !discardSigner?.fingerprint || busy) return;
    busy = true;
    discardError = '';
    try {
      proposal = await walletService.discardMultisigSignature(
        proposal.proposalId,
        proposal.psbt,
        discardSigner.fingerprint
      );
      discardSigner = null;
      toast({
        title: 'Local signature discarded',
        description: translate($locale, '{signed} of {required} signatures remain', {
          signed: proposal.signed,
          required: proposal.required
        }),
        tone: 'success'
      });
    } catch (cause) {
      discardError = localizedError(cause, $locale, 'The local signature could not be discarded.');
    } finally {
      busy = false;
    }
  }
  async function copyPsbt() {
    if (!proposal) return;
    await copyText(proposal.psbt, 'transaction-data');
    psbtCopied = true;
    toast({ title: 'PSBT copied', tone: 'success' });
    setTimeout(() => (psbtCopied = false), 1_500);
  }
  async function saveProposalPsbt() {
    if (!proposal || savingPsbt) return;
    savingPsbt = true;
    error = '';
    try {
      const signed = proposal.signed > 0;
      const saved = await walletService.savePsbt(
        psbtFilename(proposal.proposalId, proposal.signed),
        proposal.psbt
      );
      if (saved.saved)
        toast({
          title: signed ? 'Signed PSBT saved' : 'PSBT saved',
          description: translate(
            $locale,
            signed
              ? 'The signed transaction was saved to the selected file.'
              : 'The unsigned transaction was saved to the selected file.'
          ),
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
      error = localizedError(cause, $locale, 'Could not save the PSBT.');
      toast({ title: 'Could not save PSBT', description: error, tone: 'danger' });
    } finally {
      savingPsbt = false;
    }
  }
  async function loadPsbtFile(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    importError = '';
    try {
      imported = await readTransferFile(file);
      toast({ title: 'Signed PSBT file loaded', tone: 'success' });
    } catch (cause) {
      importError = localizedError(cause, $locale, 'Could not read PSBT file.');
      toast({ title: 'Could not read PSBT file', description: importError, tone: 'danger' });
    }
  }
  async function showPsbtQr() {
    if (accelerationConfirmed) return;
    if (!proposal) return;
    busy = true;
    error = '';
    try {
      urFrames = await walletService.encodePsbtUr(proposal.psbt);
      qrOpen = true;
    } catch (cause) {
      error = localizedError(cause, $locale, 'Could not encode the PSBT QR.');
    } finally {
      busy = false;
    }
  }
  async function saveColdcardPolicy() {
    if (!wallet || coldcardSetupBusy) return;
    coldcardSetupBusy = true;
    coldcardSetupError = '';
    try {
      const saved = await walletService.savePublicBackup(
        coldcardPolicyFilename(wallet.name),
        `# Groot multisig policy for COLDCARD\n# Import from Settings > Multisig Wallets > Import\n${wallet.externalDescriptor}\n`
      );
      if (saved.saved)
        toast({
          title: 'Coldcard policy saved',
          description: 'Import and verify it on the Coldcard before signing.',
          tone: 'success',
          action:
            saved.revealToken && saved.revealLabel
              ? {
                  label: saved.revealLabel,
                  run: () => walletService.revealSavedFile(saved.revealToken!)
                }
              : undefined
        });
    } catch (cause) {
      coldcardSetupError = localizedError(cause, $locale, 'Could not save the Coldcard policy.');
    } finally {
      coldcardSetupBusy = false;
    }
  }
  async function receiveUrFrame(frame: string) {
    if (scannedFrames.includes(frame)) return;
    scannedFrames = [...scannedFrames, frame];
    try {
      imported = await walletService.decodePsbtUr(scannedFrames);
      qrScanOpen = false;
      await importPsbt();
      return true;
    } catch (cause) {
      if (cause instanceof WalletError && cause.code === 'qr_incomplete') return false;
      error = localizedError(cause, $locale, 'The QR frame was rejected.');
      throw cause;
    }
  }
</script>

{#snippet labelTokenPicker(id: string, title: string, placeholder: string)}
  <PermanentLabelEditor
    {id}
    {title}
    {placeholder}
    showCounter={false}
    discreet={$discreetMode}
    suggestions={visibleSuggestions}
    bind:labels={selectedLabels}
    bind:value={label}
    onedit={clearDraftError}
  />
{/snippet}

<div class="page narrow-page send-page signing-page">
  <header class="page-header">
    <div>
      <h1>
        {translate(
          $locale,
          renewalMode
            ? 'Renew protection'
            : delayedSpendMode
              ? translate($locale, 'Use {key}', { key: delayedSpendKeyName })
              : 'Send bitcoin'
        )}
      </h1>
    </div>
    <div class="page-header-actions">
      {#if hasPaymentDraft && !proposal && !renewalMode && !delayedSpendMode && !accelerationRequest}<Button
          variant="ghost-danger"
          size="small"
          disabled={savingDraft}
          onclick={() => {
            discardDraftError = '';
            discardDraftOpen = true;
          }}><Trash2 size={14} />{translate($locale, 'Discard draft')}</Button
        >{/if}{#if proposal}<Button
          variant="secondary"
          ariaLabel="Back to overview"
          onclick={() => (exitOpen = true)}>{translate($locale, 'Back')}</Button
        >{:else}<Button variant="secondary" ariaLabel="Back to overview" href="/"
          >{translate($locale, 'Back')}</Button
        >{/if}
    </div>
  </header>
  {#if walletLoading}
    <WalletSkeleton />
  {:else if walletLoadError}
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
    {#if !txid && ((!renewalMode && !delayedSpendMode) || proposal)}<SendProgress
        current={progressStep}
      />{/if}
    <div
      class="send-flow-layout"
      class:with-signers={Boolean(wallet && !proposal && !renewalMode && !delayedSpendMode)}
    >
      <div class="send-flow-content">
        {#if !txid && !proposal && !renewalMode && !delayedSpendMode && recoveryReadyCoins.length}<section
            class="recovery-key-option"
            aria-live="polite"
          >
            <span><LockKeyhole size={17} /></span>
            <div>
              <strong
                >{translate(
                  $locale,
                  recoveryReadyCoins.length === 1
                    ? 'Your {key} can spend 1 coin'
                    : 'Your {key} can spend {count} coins',
                  { key: recoveryReadyKeyName, count: recoveryReadyCoins.length }
                )}</strong
              ><small
                >{translate(
                  $locale,
                  isContinuityPolicyType(wallet?.policyType)
                    ? 'Choose a named delayed path, or continue with the primary signers.'
                    : 'Use the one-key recovery flow, or continue here with your normal 2-of-3 keys.'
                )}</small
              >
            </div>
            <Button
              size="small"
              variant="secondary"
              onclick={recoveryReadyCoins.length === 1
                ? () => activateDelayedSpend(recoveryReadyCoins[0])
                : undefined}
              href={recoveryReadyCoins.length === 1
                ? `/multisig/send?coins=${encodeURIComponent(recoveryReadyCoins[0].outpoint)}&delayedSpend=1${typeof window !== 'undefined' && new URL(window.location.href).searchParams.get('fixture-policy-maturity') === '1' ? '&fixture-policy-maturity=1' : ''}`
                : '/coins'}
              >{translate(
                $locale,
                recoveryReadyCoins.length === 1 ? 'Use {key}' : 'Choose a coin',
                {
                  key: recoveryReadyKeyName
                }
              )}</Button
            >
          </section>{/if}
        {#if delayedSpendMode && delayedSpendCoin && delayedSpendMaturity}<section
            class="policy-renewal-banner"
            aria-live="polite"
          >
            <span><LockKeyhole size={18} /></span>
            <div>
              <strong
                >{translate(
                  $locale,
                  isContinuityPolicyType(wallet?.policyType)
                    ? 'Delayed spending is available'
                    : 'The {key} is ready',
                  { key: delayedSpendKeyName }
                )}</strong
              >
              <p>
                {translate(
                  $locale,
                  isContinuityPolicyType(wallet?.policyType)
                    ? 'A delayed path is available. Review its required signers before spending. Primary signers remain available.'
                    : 'It can now move this coin by itself. Your usual 2-of-3 keys still work too.'
                )}
              </p>
              <details>
                <summary>{translate($locale, 'What happens')}</summary>
                <ul>
                  <li>
                    {translate(
                      $locale,
                      'This sends one coin to the address you choose. No other wallet coins are combined.'
                    )}
                  </li>
                  <li>
                    {translate(
                      $locale,
                      'The network fee is deducted from that coin, so the recipient gets the remainder.'
                    )}
                  </li>
                  <li>
                    {translate(
                      $locale,
                      isContinuityPolicyType(wallet?.policyType)
                        ? 'Only the signers in the selected spending path can approve this payment.'
                        : 'Only the extra key signs this payment.'
                    )}
                  </li>
                </ul>
              </details>
            </div>
          </section>
        {:else if renewalMode && renewalCoin && renewalMaturity}<section
            class="policy-renewal-banner"
            aria-live="polite"
          >
            <span><RefreshCw size={18} /></span>
            <div>
              <strong>{translate($locale, 'Lock the extra key again')}</strong>
              <p>
                {translate(
                  $locale,
                  'Only this coin moves. Its protection restarts after the new coin confirms.'
                )}
              </p>
              <details>
                <summary>{translate($locale, 'How it works')}</summary>
                <ul>
                  <li>
                    {translate(
                      $locale,
                      'The primary signers approve the renewal. Delayed signers are not used.',
                      { key: translate($locale, renewalKeyName) }
                    )}
                  </li>
                  <li>
                    {translate(
                      $locale,
                      'After confirmation, the new coin gets a fresh {count}-block wait.',
                      { count: renewalMaturity.delayBlocks.toLocaleString() }
                    )}
                  </li>
                  <li>
                    {translate(
                      $locale,
                      'The fee comes from this coin. No other coin is combined, but the move remains visible onchain.'
                    )}
                  </li>
                </ul>
              </details>
            </div>
          </section>{/if}
        {#if txid}<section class="empty-state success-state">
            <span class="empty-icon success"><Check size={25} /></span>
            <h2>
              {translate(
                $locale,
                renewalMode
                  ? 'Protection renewal broadcast'
                  : delayedSpendMode
                    ? 'Recovery-key payment broadcast'
                    : proposal?.acceleration
                      ? 'Transaction accelerated'
                      : 'Transaction broadcast'
              )}
            </h2>
            {#if proposal?.acceleration?.method === 'cpfp'}<span class="success-fee-label"
                >{translate($locale, 'Additional fee')}</span
              >{/if}
            {#if proposal}<div class="success-amount">
                <Amount
                  value={proposal.acceleration?.method === 'cpfp'
                    ? Number(proposal.fee)
                    : Number(proposal.amount)}
                  interactive
                />
              </div>{/if}
            <p>
              {#if proposal?.acceleration?.method === 'rbf'}{translate(
                  $locale,
                  'The higher fee was accepted. Your payment amount and recipient stayed the same.'
                )}{:else if proposal?.acceleration?.method === 'cpfp'}{translate(
                  $locale,
                  'The additional fee was accepted. Confirmation is pending.'
                )}{:else}{translate($locale, 'The signed transaction was accepted by the')}
                {networkName(defaultConfig.network)}
                {translate($locale, 'network.')}{/if}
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
              <Button variant="secondary" href="/">{translate($locale, 'Return to wallet')}</Button>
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
        {:else if accelerationLoading}<section
            class="form-card send-stage-card acceleration-loading-card"
            aria-live="polite"
          >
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
        {:else if accelerationRequest}<form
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
                    'Bitcoin Core has no usable estimate. Groot will not invent one; choose the sat/vB rate\n          every signer will review.'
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
                      bind:value={selectedRate}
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
                    bind:value={selectedRate}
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
              >{/if}<Button
              type="submit"
              size="large"
              class="full"
              disabled={!customFeeValid || accelerationQuoteFailed}
              loading={busy}
              loadingLabel={translate($locale, 'Preparing acceleration…')}
              >{translate($locale, 'Continue to sign')}</Button
            >
          </form>
        {:else if delayedSpendMode && delayedSpendCoin && !proposal}<form
            class="form-card send-stage-card"
            onsubmit={(event) => {
              event.preventDefault();
              prepareDelayedSpend();
            }}
            in:fly={{ x: 8, duration: 180 }}
          >
            <div class="send-stage-heading">
              <span>{translate($locale, 'RECOVERY PAYMENT')}</span>
              <h2>{translate($locale, 'Where should this coin go?')}</h2>
              <p>
                {translate(
                  $locale,
                  isContinuityPolicyType(wallet?.policyType)
                    ? 'The selected path determines the required signers. The fee is deducted from this coin.'
                    : 'The {key} signs alone. The fee is deducted from this coin.',
                  { key: delayedSpendKeyName }
                )}
              </p>
            </div>
            {#if namedPaths.length}
              <label class="field"
                ><span>{translate($locale, 'Spending path')}</span>
                <select
                  aria-label={translate($locale, 'Spending path')}
                  bind:value={namedPathIndex}
                >
                  {#each namedPaths.filter((path) => path.index > 0) as path (path.index)}
                    <option value={path.index} disabled={!path.available}
                      >{translate($locale, path.name)} · {path.availableAfterBlocks}
                      {translate($locale, 'blocks')}{path.available
                        ? ''
                        : ` · ${path.remainingBlocks ?? '—'} ${translate($locale, 'blocks remaining')}`}</option
                    >
                  {/each}
                </select>
              </label>
              {#if selectedNamedPath}<WarningNotice
                  title={translate($locale, selectedNamedPath.name)}
                  body={translate(
                    $locale,
                    'Only the signer groups shown below can authorize this path.'
                  )}
                />
                <div class="named-path-groups">
                  {#each selectedNamedPath.signerGroups ?? [] as group (group.code)}<div>
                      <strong>{pathGroupRequirement(group)}</strong>
                      <ul>
                        {#each group.signers as signer (signer.fingerprint)}<li>
                            <span
                              ><strong>{signer.label}</strong><small
                                >{translate($locale, policySignerRoleLabel(signer.role))}</small
                              ></span
                            ><code>{signer.fingerprint}</code>
                          </li>{/each}
                      </ul>
                    </div>{/each}
                </div>{/if}
            {/if}
            <div class="renewal-coin-summary">
              <span>{translate($locale, 'Coin available')}</span>
              <strong><Amount value={delayedSpendCoin.amount} hidden={$discreetMode} /></strong>
              <small
                >{translate($locale, 'Ready for the {key}', { key: delayedSpendKeyName })}</small
              >
            </div>
            <label class="field"
              ><span>{translate($locale, 'Send to')}</span><input
                aria-label={translate($locale, 'Bitcoin address')}
                autocapitalize="none"
                autocorrect="off"
                spellcheck={false}
                bind:value={address}
                oninput={clearDraftError}
                placeholder="{addressPrefixForNetwork(defaultConfig.network)}q…"
              />{#if address && !addressValid}<em
                  >{translate($locale, 'Enter a valid')}
                  {networkName(defaultConfig.network)}
                  {translate($locale, 'address')}</em
                >{/if}</label
            >
            {@render labelTokenPicker(
              'delayed-spend-label-input',
              translate($locale, 'Label'),
              translate($locale, 'e.g. Emergency recovery')
            )}
            <details class="selection-technical">
              <summary
                >{translate($locale, 'Network fee · {rate} sat/vB', {
                  rate: selectedRateNumber || '—'
                })}</summary
              >
              <FeeSelector
                {estimates}
                value={selectedRateNumber}
                {estimatedFee}
                error={feeEstimateError}
                onchange={(rate) => {
                  selectedRate = rate;
                  clearDraftError();
                }}
              />
            </details>
            {#if error}<WarningNotice
                tone="danger"
                icon
                role="alert"
                ariaLive="polite"
                class="send-form-error"
                title={translate($locale, 'Payment could not be prepared')}
                body={error}
              />{/if}
            <Button
              type="submit"
              size="large"
              class="full"
              disabled={!delayedSpendValid}
              loading={busy}
              loadingLabel={translate($locale, 'Preparing payment…')}
              >{translate($locale, 'Review {key} payment', { key: delayedSpendKeyName })}</Button
            >
          </form>
        {:else if renewalMode && renewalCoin && !proposal}<form
            class="form-card send-stage-card"
            onsubmit={(event) => {
              event.preventDefault();
              prepareRenewal();
            }}
            in:fly={{ x: 8, duration: 180 }}
          >
            <div class="send-stage-heading">
              <span>{translate($locale, 'COIN PROTECTION')}</span>
              <h2>{translate($locale, 'Renew this coin’s protection')}</h2>
              <p>
                {translate(
                  $locale,
                  'Choose a label and fee. You will review everything before signing.'
                )}
              </p>
            </div>
            <div class="renewal-coin-summary">
              <span>{translate($locale, 'Coin being renewed')}</span>
              <strong><Amount value={renewalCoin.amount} hidden={$discreetMode} /></strong>
              <small
                >{translate($locale, '{key} can spend now', {
                  key: translate($locale, renewalKeyName)
                })}</small
              >
            </div>
            {@render labelTokenPicker(
              'renewal-label-input',
              translate($locale, 'Transaction label'),
              translate($locale, 'e.g. Renew savings protection')
            )}
            <details class="selection-technical">
              <summary
                >{translate($locale, 'Network fee · {rate} sat/vB', {
                  rate: selectedRateNumber || '—'
                })}</summary
              >
              <FeeSelector
                {estimates}
                value={selectedRateNumber}
                {estimatedFee}
                error={feeEstimateError}
                onchange={(rate) => {
                  selectedRate = rate;
                  clearDraftError();
                }}
              />
            </details>
            {#if error}<WarningNotice
                tone="danger"
                icon
                role="alert"
                ariaLive="polite"
                class="send-form-error"
                title={translate($locale, 'Protection renewal could not be prepared')}
                body={error}
              />{/if}
            <Button
              type="submit"
              size="large"
              class="full"
              disabled={!renewalValid}
              loading={busy}
              loadingLabel={translate($locale, 'Preparing renewal…')}
              >{translate($locale, 'Review protection renewal')}</Button
            >
          </form>
        {:else if !proposal && draftStep === 1}
          <form
            class="form-card send-stage-card"
            onsubmit={(e) => {
              e.preventDefault();
              continueToAmount();
            }}
            in:fly={{ x: 8, duration: 180 }}
          >
            <div class="send-stage-heading compact">
              <h2>{translate($locale, 'What is this payment for?')}</h2>
            </div>
            <fieldset disabled={savingDraft} style="display: contents">
              {@render labelTokenPicker(
                'multisig-send-label-input',
                translate($locale, 'Payment label'),
                translate($locale, 'e.g. Pay Alex')
              )}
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
                      clearDraftError();
                      paymentRequestNotice = '';
                    }}
                    onkeydown={submitIntentOnEnter}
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
              size="large"
              class="full"
              disabled={!intentValid}
              loading={savingDraft}
              loadingLabel={translate($locale, 'Saving payment draft…')}
              >{translate($locale, 'Continue to amount')}</Button
            >
            {#if error}<WarningNotice
                tone="danger"
                icon
                role="alert"
                ariaLive="polite"
                class="send-form-error"
                title={translate($locale, 'Could not save payment draft')}
                body={error}
              />{/if}
          </form>
        {:else if !proposal}
          <form
            class="form-card send-stage-card"
            onsubmit={(e) => {
              e.preventDefault();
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
                    if (maxSpendFeeTimer) clearTimeout(maxSpendFeeTimer);
                    maxSpendRequestRevision += 1;
                    maxSpendActive = false;
                    maxSpendRefreshing = false;
                    maxSpendQuote = null;
                    clearDraftError();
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
              >{#if showCoins}<div class="send-coin-picker">
                  <fieldset class="automatic-strategies">
                    <legend>{translate($locale, 'Automatic strategy')}</legend
                    >{#each [{ id: 'balanced', name: 'Balanced', detail: 'Limit privacy merges without excessive fees' }, { id: 'private', name: 'More private', detail: 'Avoid reused, unknown, and unrelated coins' }, { id: 'lower_fee', name: 'Lower fee', detail: 'Prefer fewer, larger inputs' }] as option}<button
                        type="button"
                        class:active={automaticStrategy === option.id && !selectedCoins.length}
                        onclick={() => {
                          automaticStrategy = option.id as AutomaticSelectionStrategy;
                          selectedCoins = [];
                          updateAvailable();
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
                          )}{translate(
                            $locale,
                            coin.frozen
                              ? ' · Frozen'
                              : validPolicyMaturity(coin)?.state === 'mature'
                                ? ' · Backup key available'
                                : ''
                          )}</small
                        ></span
                      ></label
                    >{/each}<button type="button" onclick={useAutomatic}
                    >{translate($locale, 'Use automatic selection')}</button
                  >
                </div>{/if}
            </div>
            {#if selectionPreview}<div
                class:warning={selectionPreview.newClusterLinks > 0 ||
                  selectionPreview.hasUnknownProvenance ||
                  selectionPreview.hasAddressReuse}
                class="selection-review manual-selection-preview"
              >
                <strong
                  >{selectionPreview.selectedInputCount}
                  {translate($locale, 'selected ·')}
                  <Amount value={selectionPreview.selectedAmount} hidden={$discreetMode} /></strong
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
            {#if selectedReadyCoins.length}<div class="selection-review renewal-review">
                <strong
                  >{translate(
                    $locale,
                    selectedReadyCoins.length === 1
                      ? 'This coin already has its backup key available'
                      : '{count} selected coins already have their backup keys available',
                    { count: selectedReadyCoins.length }
                  )}</strong
                >
                <span
                  >{translate(
                    $locale,
                    'Spending them is safe with your normal keys. Any wallet change starts a fresh wait after confirmation.'
                  )}</span
                >
              </div>{/if}
            <FeeSelector
              {estimates}
              loading={feeLoading}
              value={selectedRateNumber}
              {estimatedFee}
              error={feeEstimateError}
              onchange={updatePaymentFeeRate}
            />
            {#if maxSpendRefreshing}<p class="available-balance-summary" role="status">
                {translate($locale, 'Updating the maximum spendable amount for this fee…')}
              </p>{/if}
            {#if error}<WarningNotice
                tone="danger"
                icon
                role="alert"
                ariaLive="polite"
                class="send-form-error"
                title={translate($locale, 'Payment could not be prepared')}
                body={error}
              />{/if}
            <div class="split-actions">
              <Button
                variant="secondary"
                size="large"
                onclick={() => {
                  error = '';
                  draftStep = 1;
                }}>{translate($locale, 'Back')}</Button
              ><Button
                type="submit"
                size="large"
                disabled={!valid}
                loading={busy}
                loadingLabel={translate($locale, 'Preparing payment…')}
                >{translate($locale, 'Review payment')}</Button
              >
            </div>
          </form>
        {:else}<div class="multisig-signing-layout">
            <section
              class="form-card"
              aria-label={translate(
                $locale,
                proposal.canFinalize ? 'Signed transaction review' : 'Transaction review'
              )}
            >
              <div class="review-amount">
                <span
                  >{translate(
                    $locale,
                    proposal.acceleration?.method === 'cpfp'
                      ? 'Additional fee'
                      : renewalMode
                        ? 'New protected coin'
                        : delayedSpendMode
                          ? 'Recipient receives'
                          : 'You send'
                  )}</span
                ><Amount
                  value={proposal.acceleration?.method === 'cpfp'
                    ? Number(proposal.acceleration.incrementalFee)
                    : Number(proposal.amount)}
                  interactive
                />
              </div>
              <dl class="details-list proposal-review-primary">
                <div class="review-recipient-row">
                  <dt>{translate($locale, renewalMode ? 'New wallet address' : 'To')}</dt>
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
                  <dd><Amount value={Number(proposal.fee)} interactive /></dd>
                </div>
                <div class="total">
                  <dt>{translate($locale, 'Total')}</dt>
                  <dd><Amount value={Number(proposal.total)} interactive /></dd>
                </div>
              </dl>
              {#if proposal.spendingPathDetails}<WarningNotice
                  title={translate($locale, 'Spending path')}
                  body={`${translate($locale, proposal.spendingPathDetails.name)} · ${proposal.spendingPathDetails.availableAfterBlocks} ${translate($locale, 'blocks')}`}
                />
                <div class="named-path-groups review-path-groups">
                  {#each proposal.spendingPathDetails.signerGroups ?? [] as group (group.code)}<div>
                      <strong>{pathGroupRequirement(group)}</strong>
                      <ul>
                        {#each group.signers as signer (signer.fingerprint)}<li>
                            <span
                              ><strong>{signer.label}</strong><small
                                >{translate($locale, policySignerRoleLabel(signer.role))}</small
                              ></span
                            ><code>{signer.fingerprint}</code>
                          </li>{/each}
                      </ul>
                    </div>{/each}
                </div>{/if}
              {#if delayedSpendMode}<div class="selection-review renewal-review">
                  <strong
                    >{translate(
                      $locale,
                      isContinuityPolicyType(wallet?.policyType)
                        ? 'Signed with the selected path’s signer groups'
                        : 'Signed by the {key}',
                      { key: delayedSpendKeyName }
                    )}</strong
                  >
                  <span
                    >{translate(
                      $locale,
                      'One coin goes to one address. The network fee is deducted from it.'
                    )}</span
                  >
                </div>{/if}
              {#if renewalMode}<div class="selection-review renewal-review">
                  <strong>{translate($locale, 'Protection restarts after confirmation')}</strong
                  ><span
                    >{translate(
                      $locale,
                      'Only this coin moves. The network fee is the only amount leaving your wallet.'
                    )}</span
                  >
                </div>{/if}
              {#if !renewalMode && !delayedSpendMode && proposalReadyCoins.length}<div
                  class="selection-review renewal-review"
                >
                  <strong
                    >{translate(
                      $locale,
                      proposalReadyCoins.length === 1
                        ? 'One recovery-ready coin is being spent'
                        : '{count} recovery-ready coins are being spent',
                      { count: proposalReadyCoins.length }
                    )}</strong
                  >
                  <span
                    >{translate(
                      $locale,
                      'Your normal keys approve this payment. Any wallet change begins a fresh wait after confirmation.'
                    )}</span
                  >
                </div>{/if}
              <TransactionReviewDetails
                {proposal}
                interactiveAmounts
                policy={proposal.spendPath === 'delayed'
                  ? isContinuityPolicyType(wallet?.policyType)
                    ? (proposal.spendingPathDetails?.name ?? '')
                    : `${delayedSpendKeyName} only`
                  : wallet?.recoveryTemplate?.type === 'recovery'
                    ? '2 of 3 primary keys'
                    : wallet
                      ? walletPolicyPresentation(wallet).summary
                      : ''}
                onChangeAddress={() => (changeAddressOpen = true)}
              />
              {#if accelerationConfirmed}<div class="hardware-inline-error" role="status">
                  <AlertTriangle size={18} /><span
                    ><strong>{translate($locale, 'Transaction already confirmed')}</strong><small
                      >{translate(
                        $locale,
                        'The original transaction is confirmed. Discard this obsolete proposal; your confirmed payment is unchanged.'
                      )}</small
                    ></span
                  >
                </div>{:else if proposalInputsUnavailable(proposal)}<WarningNotice
                  tone="danger"
                  icon
                  role="alert"
                  ariaLive="polite"
                  class="signing-transport-error"
                  title={translate($locale, 'Payment inputs unavailable')}
                  body={translate(
                    $locale,
                    'This proposal uses coins no longer available in this wallet. Sync, then cancel it and prepare a new payment. Do not sign or broadcast this PSBT.'
                  )}
                />{:else}
                {#if !proposal.canFinalize}
                  {#if wallet?.recoveryTemplate}<Button
                      size="large"
                      class="full"
                      loading={savingPsbt}
                      loadingLabel={translate($locale, 'Saving PSBT…')}
                      onclick={saveProposalPsbt}
                      ><Download size={16} />{translate($locale, 'Save PSBT')}</Button
                    >{:else}<Button size="large" class="full" onclick={scan}
                      ><Cpu size={16} />{translate($locale, 'Sign with device')}</Button
                    >{/if}
                  <details
                    class="signing-methods signed-psbt-options acceleration-optional-control"
                    bind:open={signingMethodsOpen}
                  >
                    <summary>{translate($locale, 'Other ways to sign')}</summary>
                    <div class="psbt-actions">
                      <Button variant="secondary" onclick={showPsbtQr}
                        ><QrCode size={16} />{translate($locale, 'Show unsigned QR')}</Button
                      ><Button
                        variant="secondary"
                        onclick={() => {
                          scannedFrames = [];
                          qrScanOpen = true;
                        }}><ScanLine size={16} />{translate($locale, 'Scan signed QR')}</Button
                      ><Button variant="secondary" onclick={openPsbtImport}
                        ><FileUp size={16} />{translate($locale, 'Import signed PSBT')}</Button
                      ><Button variant="secondary" onclick={copyPsbt}
                        >{#if psbtCopied}<Check size={16} />{:else}<Copy
                            size={16}
                          />{/if}{translate($locale, 'Copy PSBT')}</Button
                      >{#if !wallet?.recoveryTemplate}<Button
                          variant="secondary"
                          loading={savingPsbt}
                          loadingLabel={translate($locale, 'Saving PSBT…')}
                          onclick={saveProposalPsbt}
                          ><Download size={16} />{translate($locale, 'Save PSBT')}</Button
                        >{/if}
                    </div>
                  </details>
                {/if}
                {#if !proposal.canFinalize && wallet?.recoveryTemplate}<div
                    class="selection-review"
                    role="note"
                  >
                    <strong
                      >{translate($locale, 'Sign on another device with a QR or file.')}</strong
                    ><span
                      >{translate(
                        $locale,
                        'Direct USB signing is unavailable for this wallet policy.'
                      )}</span
                    >
                  </div>{/if}
                {#if proposal.canFinalize}<div class="ready-panel">
                    <LockKeyhole size={18} />
                    <div>
                      <strong>{translate($locale, 'Ready to finalize')}</strong><small
                        >{translate(
                          $locale,
                          'Enter the coordinator app PIN. Hardware signatures are already inside the PSBT.'
                        )}</small
                      >
                    </div>
                  </div>
                  <PasswordField
                    label={translate($locale, 'App PIN')}
                    inputLabel="App PIN"
                    bind:value={pin}
                    autocomplete="current-password"
                  /><Button
                    size="large"
                    class="full"
                    disabled={!pin}
                    loading={busy}
                    loadingLabel={translate($locale, 'Finalizing & broadcasting…')}
                    onclick={broadcast}>{translate($locale, 'Finalize & broadcast')}</Button
                  >
                  <details class="signed-psbt-options acceleration-optional-control">
                    <summary>{translate($locale, 'Other options')}</summary>
                    <Button
                      variant="secondary"
                      loading={savingPsbt}
                      loadingLabel={translate($locale, 'Saving signed PSBT…')}
                      onclick={saveProposalPsbt}
                      ><Download size={16} />{translate($locale, 'Save signed PSBT')}</Button
                    >
                  </details>{:else if proposal.spendingPathDetails?.available === false || signaturesRemaining === 0}<WarningNotice
                    role="status"
                    ariaLive="polite"
                    title={translate(
                      $locale,
                      proposal.spendingPathDetails?.available === false
                        ? 'Spending path'
                        : 'Signatures required'
                    )}
                    body={signatureRequirementLabel}
                  />{:else}<Button
                    size="large"
                    class="full signature-requirement-action"
                    disabled
                    ariaLabel={signatureRequirementLabel}>{signatureRequirementLabel}</Button
                  >{/if}{#if error}<WarningNotice
                    tone="danger"
                    icon
                    role="alert"
                    ariaLive="polite"
                    class="signing-transport-error"
                    title={translate($locale, 'Payment action failed')}
                    body={error}
                  />{/if}{/if}<Button
                variant="ghost-danger"
                class="full proposal-cancel-action"
                disabled={busy}
                onclick={() => {
                  cancelError = '';
                  cancelOpen = true;
                }}
                ><X size={15} />{translate(
                  $locale,
                  accelerationConfirmed ? 'Discard proposal' : 'Cancel payment'
                )}</Button
              >
            </section>
            {#if wallet}<aside class="signer-side-panel">
                <SignerSummary
                  signers={signerItems}
                  required={proposal.required}
                  signedFingerprints={proposal.signedFingerprints}
                  signerGroups={proposal.spendingPathDetails?.signerGroups ?? []}
                  collecting
                  ondiscard={accelerationConfirmed
                    ? undefined
                    : (signer) => {
                        discardError = '';
                        discardSigner = signer;
                      }}
                />
              </aside>{/if}
          </div>{/if}
      </div>
      {#if wallet && !proposal && !renewalMode && !delayedSpendMode}<aside
          class="signer-side-panel"
        >
          <SignerSummary
            signers={signerItems}
            required={regularRequired}
            signedFingerprints={[]}
            collecting={false}
          />
        </aside>{/if}
    </div>
  {/if}
</div>

<Modal
  open={deviceOpen && !accelerationConfirmed}
  title={translate($locale, 'Sign with hardware')}
  description={translate($locale, 'Compare every value below with the device before approving.')}
  onclose={closeHardwareScan}
  attentionSignal={hardwareAttentionSignal}
  upper
  wide
>
  <div class="single-hardware-signing-layout">
    <div class="single-hardware-review-pane">
      {#if proposal}
        <section
          class="hardware-review"
          aria-label={translate($locale, 'Authoritative transaction details')}
        >
          {#if busy && policyReviewDevice && requiresInteractivePolicyVerification(policyReviewDevice)}<p
              class="hardware-review-step"
            >
              {translate($locale, 'Step 2 of 2 · Transaction review')}
            </p>{/if}
          <div class="hardware-review-amount">
            <span
              >{translate(
                $locale,
                proposal.acceleration?.method === 'cpfp' ? 'Additional fee' : 'You send'
              )}</span
            ><Amount
              value={proposal.acceleration?.method === 'cpfp'
                ? Number(proposal.acceleration.incrementalFee)
                : Number(proposal.amount)}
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
              <dd><Amount value={Number(proposal.fee)} interactive /></dd>
            </div>
            <div class="total">
              <dt>{translate($locale, 'Total')}</dt>
              <dd><Amount value={Number(proposal.total)} interactive /></dd>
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
            </p>{/if}
          <TransactionReviewDetails
            {proposal}
            compact
            interactiveAmounts
            policy={proposal.spendPath === 'delayed'
              ? isContinuityPolicyType(wallet?.policyType)
                ? (proposal.spendingPathDetails?.name ?? '')
                : `${delayedSpendKeyName} only`
              : wallet?.recoveryTemplate?.type === 'recovery'
                ? '2 of 3 primary keys'
                : wallet
                  ? walletPolicyPresentation(wallet).summary
                  : ''}
            changeAddressOverride={hardwareChangeAddress}
            onChangeAddress={() => (hardwareChangeAddressOpen = true)}
          />
        </section>
      {/if}
    </div>
    <div class="single-hardware-device-pane">
      {#if busy}
        {#if policyReviewDevice && requiresInteractivePolicyVerification(policyReviewDevice)}<div
            class="hardware-phase-reference"
          >
            <span
              ><strong>{translate($locale, 'Device still showing the wallet policy?')}</strong
              ><small
                >{translate(
                  $locale,
                  'Return to the saved policy reference without interrupting this signing request.'
                )}</small
              ></span
            ><Button variant="secondary" size="small" onclick={showPolicyDuringSigning}
              >{translate($locale, 'View policy reference')}</Button
            >
          </div>{/if}
        <HardwareActionPrompt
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
                  : 'Keep each signer connected and follow its prompts.'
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
        />
      {:else if devices.length === 0}
        <div class="device-scan">
          <strong>{translate($locale, 'No device found')}</strong><span
            >{translate(
              $locale,
              'Connect an HWI-compatible device, or use signed PSBT import.'
            )}</span
          ><Button variant="secondary" onclick={scan}>{translate($locale, 'Scan again')}</Button>
        </div>
      {:else}
        <HardwareDeviceList
          {devices}
          emptyMessage=""
          onselect={handleHardware}
          onrescan={scan}
          showRescan
          detailedStatus
          savedSigners={wallet?.cosigners ?? []}
          eligibleFingerprints={(wallet?.cosigners ?? []).map((signer) => signer.fingerprint)}
          eligibleDeviceTypes={(wallet?.cosigners ?? [])
            .map((signer) => signer.deviceType)
            .filter((deviceType): deviceType is string => Boolean(deviceType))}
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
            deviceHasSigned(device) ||
            device.action === 'none' ||
            policyRegistrationProfile(device).registration === 'unsupported'}
          deviceStateLabel={(device, membership: HardwareWalletMembership) => {
            const policyRequired = requiresPolicySetup(device);
            const policyVerified = devicePolicyVerification(device);
            if (deviceHasSigned(device)) return 'Already signed';
            if (membership !== 'candidate') return hardwareDeviceStateLabel(device, membership);
            if (identifiedDevices[device.id] && (!policyRequired || policyVerified)) return 'Ready';
            if (
              policyRegistrationProfile(device).registration === 'unsupported' ||
              (policyRequired && !policyVerified)
            ) {
              return policyReadinessLabel(device, policyVerified);
            }
            return hardwareDeviceStateLabel(device, membership);
          }}
        />
      {/if}
      {#if !busy && showColdcardPolicyHelp}<div class="hardware-policy-help">
          <strong>{translate($locale, 'Coldcard must know this wallet policy')}</strong><span
            >{translate(
              $locale,
              'If it reports an unknown multisig wallet, import this public descriptor from Settings →\n        Multisig Wallets → Import.'
            )}</span
          ><Button variant="secondary" size="small" onclick={saveColdcardPolicy}
            ><Download size={14} />{translate($locale, 'Save wallet policy')}</Button
          >
        </div>{/if}
      {#if deviceError}<WarningNotice
          tone="danger"
          icon
          role="alert"
          ariaLive="polite"
          title={translate(
            $locale,
            hardwareAction === 'identify'
              ? 'Signer identification failed'
              : 'This device could not sign'
          )}
          body={deviceError}
          ><Button variant="secondary" size="small" onclick={scan}
            >{translate($locale, 'Rescan')}</Button
          ></WarningNotice
        >{/if}
    </div>
  </div>
</Modal>
<Modal
  open={policyReviewOpen && !accelerationConfirmed}
  title={translate($locale, 'Review wallet policy')}
  onclose={closePolicyReview}
  attentionSignal={hardwareAttentionSignal}
>
  {#if wallet && policyAddress && policyReviewDevice && savedSignerForDevice(policyReviewDevice)}{@const signer =
      savedSignerForDevice(policyReviewDevice)!}{@const verification = matchingPolicyVerification(
      signer,
      policyVerifications
    )}<SignerPolicyReview
      {wallet}
      {signer}
      {policyAddress}
      {verification}
      busy={policyReviewBusy}
      error={policyReviewError}
      action={verification ? 'sign' : 'verify'}
      showAddressReference={policyRegistrationProfile(signer).kind !== 'ledger'}
      onverify={verifyPolicyBeforeSigning}
      oncontinue={() => sign(policyReviewDevice!)}
      onshowtransaction={showTransactionDuringSigning}
      onback={() => {
        policyReviewOpen = false;
        policyReviewDevice = null;
        policyReviewError = '';
        deviceOpen = true;
      }}
    />{/if}
</Modal>
<Modal
  open={coldcardSetupOpen && !accelerationConfirmed}
  title={translate($locale, 'Prepare Coldcard for this wallet')}
  description={translate(
    $locale,
    'Complete the one-time policy-file import before transaction signing.'
  )}
  onclose={() => {
    if (!coldcardSetupBusy) {
      coldcardSetupOpen = false;
      coldcardSetupDevice = null;
      coldcardSetupError = '';
      deviceOpen = true;
    }
  }}
>
  {#if wallet && coldcardSetupDevice && savedSignerForDevice(coldcardSetupDevice)}<ColdcardPolicySetup
      {wallet}
      signer={savedSignerForDevice(coldcardSetupDevice)!}
      busy={coldcardSetupBusy}
      error={coldcardSetupError}
      ondownload={saveColdcardPolicy}
      onconfirm={confirmColdcardPolicy}
      onback={() => {
        coldcardSetupOpen = false;
        coldcardSetupDevice = null;
        coldcardSetupError = '';
        deviceOpen = true;
      }}
    />{/if}
</Modal>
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
    void scan();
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
  description={translate($locale, 'Only signatures for this exact proposal are accepted.')}
  onclose={closePsbtImport}
  ><label class="file-action"
    ><FileUp size={16} />{translate($locale, 'Choose PSBT file')}<input
      aria-label={translate($locale, 'Choose signed PSBT file')}
      type="file"
      accept=".psbt,text/plain"
      onchange={loadPsbtFile}
    /></label
  ><label class="field"
    ><span>{translate($locale, 'Signed PSBT')}</span><textarea
      aria-label={translate($locale, 'Signed PSBT')}
      rows="6"
      bind:value={imported}
      oninput={() => (importError = '')}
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
    <Button variant="secondary" disabled={busy} onclick={closePsbtImport}
      >{translate($locale, 'Cancel')}</Button
    ><Button
      disabled={!imported.trim()}
      loading={busy}
      loadingLabel={translate($locale, 'Validating signatures…')}
      onclick={importPsbt}>{translate($locale, 'Validate & merge')}</Button
    >
  </div></Modal
>
<Modal
  open={qrOpen && !accelerationConfirmed}
  title={translate($locale, 'Unsigned PSBT')}
  description={translate($locale, 'Scan with an offline signer. No private data is encoded.')}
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
    'Groot accepts only crypto-psbt UR frames and verifies the exact proposal before merging.'
  )}
  onclose={() => (qrScanOpen = false)}
  ><UrQrScanner
    onframe={receiveUrFrame}
    onreset={() => {
      scannedFrames = [];
      error = '';
    }}
  /></Modal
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
  open={cancelOpen}
  title={translate($locale, accelerationConfirmed ? 'Discard proposal?' : 'Cancel this payment?')}
  description={translate($locale, 'Review what will be discarded before continuing.')}
  onclose={() => {
    if (!busy) {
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
        <dd><Amount value={Number(proposal.amount)} /></dd>
      </div>
      <div>
        <dt>{translate($locale, 'Signatures lost')}</dt>
        <dd>{proposal.signed} of {proposal.required} {translate($locale, 'collected')}</dd>
      </div>
    </dl>
    {#if cancelError}<WarningNotice tone="danger" icon role="alert" body={cancelError} />{/if}
    <div class="modal-footer">
      <Button
        variant="secondary"
        disabled={busy}
        onclick={() => {
          cancelOpen = false;
          cancelError = '';
        }}>{translate($locale, accelerationConfirmed ? 'Back' : 'Keep payment')}</Button
      ><Button
        variant="danger"
        loading={busy}
        loadingLabel={translate($locale, 'Canceling payment…')}
        onclick={confirmCancel}
        >{translate($locale, accelerationConfirmed ? 'Discard proposal' : 'Cancel payment')}</Button
      >
    </div>{/if}</Modal
>
<Modal
  open={Boolean(discardSigner) && !accelerationConfirmed}
  title={translate($locale, 'Discard local signature?')}
  description={translate($locale, "Remove this signer from Groot's current proposal.")}
  onclose={() => {
    if (!busy) {
      discardSigner = null;
      discardError = '';
    }
  }}
  >{#if proposal && discardSigner}<WarningNotice
      tone="danger"
      title={translate($locale, 'This does not revoke the signature.')}
      body={translate(
        $locale,
        'Any PSBT copy already exported or shared may still contain it and can remain broadcastable\n        if it has enough signatures.'
      )}
    />
    <dl class="details-list cancel-proposal-details">
      <div>
        <dt>{translate($locale, 'Signer')}</dt>
        <dd>{discardSigner.label}</dd>
      </div>
      <div>
        <dt>{translate($locale, 'Signature progress')}</dt>
        <dd>
          {proposal.signed} of {proposal.required} → {Math.max(0, proposal.signed - 1)} of {proposal.required}
        </dd>
      </div>
    </dl>
    {#if discardError}<WarningNotice tone="danger" icon role="alert" body={discardError} />{/if}
    <div class="modal-footer">
      <Button
        variant="secondary"
        disabled={busy}
        onclick={() => {
          discardSigner = null;
          discardError = '';
        }}>{translate($locale, 'Keep signature')}</Button
      ><Button
        variant="danger"
        loading={busy}
        loadingLabel={translate($locale, 'Discarding signature…')}
        onclick={confirmDiscardSignature}>{translate($locale, 'Discard local signature')}</Button
      >
    </div>{/if}</Modal
>
<Modal
  open={exitOpen}
  title={translate($locale, 'Leave signing?')}
  description={translate($locale, 'Confirm before returning to the overview.')}
  onclose={() => (exitOpen = false)}
  >{#if proposal}<div class="ready-panel">
      <Check size={18} />
      <div>
        <strong>{translate($locale, 'Your proposal will stay saved.')}</strong><small
          >{translate(
            $locale,
            'You can return to signing without rebuilding the transaction or losing collected\n          signatures.'
          )}</small
        >
      </div>
    </div>
    <dl class="details-list cancel-proposal-details">
      <div>
        <dt>{translate($locale, 'Payment')}</dt>
        <dd><PermanentLabelTags labels={proposal.labels ?? [proposal.label]} prominent /></dd>
      </div>
      <div>
        <dt>{translate($locale, 'Amount')}</dt>
        <dd><Amount value={Number(proposal.amount)} /></dd>
      </div>
      <div>
        <dt>{translate($locale, 'Signatures saved')}</dt>
        <dd>{proposal.signed} of {proposal.required} {translate($locale, 'collected')}</dd>
      </div>
    </dl>
    <div class="modal-footer">
      <Button variant="secondary" onclick={() => (exitOpen = false)}
        >{translate($locale, 'Keep signing')}</Button
      ><Button href="/">{translate($locale, 'Leave to overview')}</Button>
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
    'Compare this wallet-controlled output with the hardware device.'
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

  /* Keep the original cascade weight while constraining these rules to this owner. */

  :global(.policy-renewal-banner):where(.policy-renewal-banner) {
    display: grid;
    grid-template-columns: 34px minmax(0, 1fr);
    gap: 12px;
    margin-bottom: 14px;
    padding: 14px;
    border: 1px solid color-mix(in srgb, var(--link) 30%, var(--border));
    border-radius: var(--radius-inset);
    background: color-mix(in srgb, var(--link) 6%, var(--panel));
  }
  :global(.policy-renewal-banner):where(.policy-renewal-banner) > :global(span) {
    width: 34px;
    height: 34px;
    display: grid;
    place-items: center;
    border-radius: var(--radius-control);
    color: var(--link);
    background: var(--surface-icon);
  }
  :global(.policy-renewal-banner):where(.policy-renewal-banner) > :global(div) {
    min-width: 0;
  }
  :global(.policy-renewal-banner):where(.policy-renewal-banner) :global(strong) {
    font-size: 14px;
  }
  :global(.policy-renewal-banner):where(.policy-renewal-banner) :global(p),
  :global(.policy-renewal-banner):where(.policy-renewal-banner) :global(ul),
  :global(.policy-renewal-banner):where(.policy-renewal-banner) :global(details) {
    margin: 4px 0 0;
    color: var(--text-soft);
    font-size: var(--font-size-meta);
    line-height: 1.5;
  }
  :global(.policy-renewal-banner):where(.policy-renewal-banner) :global(ul) {
    padding-left: 17px;
  }
  :global(.policy-renewal-banner):where(.policy-renewal-banner) :global(summary) {
    width: fit-content;
    cursor: pointer;
    color: var(--link);
    font-weight: 650;
  }
  :global(.policy-renewal-banner):where(.policy-renewal-banner) :global(details[open] summary) {
    margin-bottom: 4px;
  }
  :global(.renewal-coin-summary):where(.renewal-coin-summary) {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 2px 12px;
    margin-bottom: 18px;
    padding: 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    background: var(--surface-inset);
  }
  :global(.renewal-coin-summary):where(.renewal-coin-summary) :global(span),
  :global(.renewal-coin-summary):where(.renewal-coin-summary) :global(small) {
    color: var(--muted);
    font-size: var(--font-size-meta);
  }
  :global(.renewal-coin-summary):where(.renewal-coin-summary) :global(strong) {
    grid-row: 1 / 3;
    grid-column: 2;
    align-self: center;
    font-size: 13px;
  }
  :global(.named-path-groups):where(.named-path-groups) {
    display: grid;
    gap: 7px;
    margin: -7px 0 18px;
  }
  :global(.named-path-groups):where(.named-path-groups) > :global(div) {
    min-width: 0;
    display: grid;
    gap: 3px;
    padding: 10px 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius-control);
    background: var(--surface-inset);
  }
  :global(.named-path-groups):where(.named-path-groups) :global(strong) {
    font-size: var(--font-size-meta);
  }
  :global(.named-path-groups):where(.named-path-groups) :global(ul) {
    display: grid;
    gap: 4px;
    margin: 3px 0 0;
    padding: 0;
    list-style: none;
  }
  :global(.named-path-groups):where(.named-path-groups) :global(li) {
    min-width: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  :global(.named-path-groups):where(.named-path-groups) :global(li span) {
    min-width: 0;
    display: grid;
    gap: 1px;
  }
  :global(.named-path-groups):where(.named-path-groups) :global(li strong),
  :global(.named-path-groups):where(.named-path-groups) :global(li small) {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  :global(.named-path-groups):where(.named-path-groups) :global(li strong) {
    font-weight: 550;
  }
  :global(.named-path-groups):where(.named-path-groups) :global(li small),
  :global(.named-path-groups):where(.named-path-groups) :global(code) {
    overflow-wrap: anywhere;
    color: var(--muted);
    font-size: var(--font-size-meta);
    line-height: 1.45;
  }
  :global(.named-path-groups):where(.named-path-groups) :global(li small) {
    font-size: 11px;
  }
  :global(.named-path-groups):where(.named-path-groups) :global(code) {
    flex: 0 0 auto;
  }
  :global(.review-path-groups):where(.review-path-groups) {
    margin-top: -3px;
  }
  :global(.renewal-review):where(.renewal-review) {
    border-color: color-mix(in srgb, var(--link) 24%, var(--border));
  }
  :global(.multisig-signing-layout):where(.multisig-signing-layout) {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 250px;
    align-items: start;
    gap: 16px;
  }
  .proposal-review-primary {
    border-top: 0;
  }
  .proposal-review-primary > :global(div:last-child) {
    border-bottom: 0;
  }
  :global(.hardware-phase-reference):where(.hardware-phase-reference) {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 12px;
    margin-bottom: 10px;
    padding: 10px 12px;
    border: 1px solid color-mix(in srgb, var(--fr-blue) 42%, var(--border));
    border-radius: var(--radius-control);
    background: color-mix(in srgb, var(--fr-blue) 6%, var(--panel));
  }
  :global(.hardware-phase-reference):where(.hardware-phase-reference) :global(span) {
    display: grid;
    gap: 3px;
  }
  :global(.hardware-phase-reference):where(.hardware-phase-reference) :global(strong) {
    font-size: var(--font-size-meta);
  }
  :global(.hardware-phase-reference):where(.hardware-phase-reference) :global(small) {
    color: var(--muted);
    font-size: var(--font-size-meta);
    line-height: 1.4;
  }
  :global(.hardware-policy-help):where(.hardware-policy-help) {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 4px 12px;
    align-items: center;
    margin-top: 12px;
    padding: 11px 12px;
    border: 1px solid color-mix(in srgb, var(--accent) 28%, var(--border));
    border-radius: var(--radius-control);
    background: var(--accent-soft);
  }
  :global(.hardware-policy-help):where(.hardware-policy-help) :global(strong),
  :global(.hardware-policy-help):where(.hardware-policy-help) :global(span) {
    grid-column: 1;
  }
  :global(.hardware-policy-help):where(.hardware-policy-help) :global(strong) {
    font-size: var(--font-size-meta);
  }
  :global(.hardware-policy-help):where(.hardware-policy-help) :global(span) {
    color: var(--text-soft);
    font-size: var(--font-size-meta);
    line-height: 1.45;
  }
  :global(.hardware-policy-help):where(.hardware-policy-help) :global(.button) {
    grid-column: 2;
    grid-row: 1 / 3;
  }

  :global(.hardware-review-step):where(.hardware-review-step) {
    margin: 0 0 2px;
    color: var(--link);
    font-size: 0.78rem;
    font-weight: 800;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  .signed-psbt-options {
    margin-top: 14px;
    border-bottom: 0;
  }
  .signing-methods > .psbt-actions {
    margin: 0 0 14px;
  }
  .signed-psbt-options > :global(.button) {
    margin: 0 0 12px;
  }
  :global(.selection-technical):where(.selection-technical) {
    margin-top: 4px;
    color: var(--muted);
    font-size: var(--font-size-meta);
  }
  :global(.selection-technical):where(.selection-technical) :global(summary) {
    width: fit-content;
    cursor: pointer;
  }
  :global(.selection-technical):where(.selection-technical) > :global(span) {
    display: block;
    margin-top: 4px;
  }
  :global(.recovery-key-option):where(.recovery-key-option) {
    display: grid;
    grid-template-columns: 30px minmax(0, 1fr) auto;
    align-items: center;
    gap: 10px;
    margin-bottom: 14px;
    padding: 12px 14px;
    border: 1px solid color-mix(in srgb, var(--danger) 34%, var(--border));
    border-radius: var(--radius-inset);
    background: color-mix(in srgb, var(--danger) 6%, var(--panel));
  }
  :global(.recovery-key-option):where(.recovery-key-option) > :global(span) {
    display: grid;
    width: 30px;
    height: 30px;
    place-items: center;
    border-radius: var(--radius-control);
    color: var(--link);
    background: var(--surface-icon);
  }
  :global(.recovery-key-option):where(.recovery-key-option) > :global(div) {
    display: grid;
    gap: 2px;
  }
  :global(.recovery-key-option):where(.recovery-key-option) :global(strong) {
    font-size: var(--font-size-meta);
  }
  :global(.recovery-key-option):where(.recovery-key-option) :global(small) {
    color: var(--muted);
    font-size: var(--font-size-meta);
    line-height: 1.4;
  }

  @media (max-width: 700px) {
    :global(.recovery-key-option):where(.recovery-key-option) {
      grid-template-columns: 30px minmax(0, 1fr);
    }

    :global(.recovery-key-option):where(.recovery-key-option) :global(.button) {
      grid-column: 1 / -1;
      width: 100%;
    }
  }

  @media (max-width: 760px) {
    :global(.multisig-signing-layout):where(.multisig-signing-layout) {
      grid-template-columns: 1fr;
    }
  }

  @media (min-width: 761px) and (max-width: 1050px) {
    :global(.multisig-signing-layout):where(.multisig-signing-layout) {
      grid-template-columns: 1fr;
    }
  }
  @media (max-width: 760px) {
    .send-stage-card :global(.split-actions .button) {
      scroll-margin-block: calc(160px + env(safe-area-inset-bottom));
    }
  }
</style>
