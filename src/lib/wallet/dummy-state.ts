import { defaultConfig } from '$lib/config';
import { receiveAddresses, transactions, utxos, wallet } from '$lib/data';
import type { PolicyDraft } from '$lib/multisig/policy';
import { descriptorPreview, MULTISIG_ACCOUNT_PATH } from '$lib/multisig/policy';
import type {
  LabelSuggestion,
  PolicyPathCoinStatus,
  PolicyPathDefinition,
  PolicyRenewalRecommendation,
  PolicySignerGroup,
  Utxo
} from '$lib/types';
import { addressPrefixForNetwork } from './policy';
import type {
  CoreNodeConfig,
  ExternalSignerWallet,
  MultisigProposal,
  MultisigWallet,
  PaymentProposal,
  RecoveryScanStatus,
  WalletEvent,
  WalletProfile,
  WalletSyncSource
} from './contracts';

export const prototypeCredential = 'prototype-passphrase';
type FixtureDelayedPolicyType = 'recovery' | 'inheritance';

function fixtureDelayedPolicyType(): FixtureDelayedPolicyType | null {
  if (typeof location === 'undefined') return null;
  const params = new URLSearchParams(location.search);
  if (params.has('fixture-policy-inheritance')) return 'inheritance';
  return params.has('fixture-policy-maturity') ? 'recovery' : null;
}
const fixtureDelayedPolicy = fixtureDelayedPolicyType();
const fixtureContinuity =
  typeof location === 'undefined'
    ? null
    : new URLSearchParams(location.search).get('fixture-continuity');

export const fixtureCosigners: PolicyDraft['cosigners'] = [
  {
    id: 'fixture-coldcard',
    label: 'Coldcard',
    fingerprint: 'f00dbabe',
    xpub: 'tpubD6NzVbkrYhZ4Y-fixture-coldcard-public-key',
    derivationPath: MULTISIG_ACCOUNT_PATH,
    source: 'virtual',
    deviceType: 'coldcard'
  },
  {
    id: 'fixture-trezor',
    label: 'Trezor',
    fingerprint: 'c0ffee01',
    xpub: 'tpubD6NzVbkrYhZ4Y-fixture-trezor-public-key',
    derivationPath: MULTISIG_ACCOUNT_PATH,
    source: 'virtual',
    deviceType: 'trezor'
  },
  {
    id: 'fixture-backup',
    label: 'Offline backup',
    fingerprint: 'deadbeef',
    xpub: 'tpubD6NzVbkrYhZ4Y-fixture-backup-public-key',
    derivationPath: MULTISIG_ACCOUNT_PATH,
    source: 'manual'
  }
];

export function fixtureAddressForNetwork(address: string): string {
  return address.replace(/^(tb1|bcrt1)/, addressPrefixForNetwork(defaultConfig.network));
}

function fixtureCoins(): Utxo[] {
  const coins = structuredClone(utxos);
  if (
    typeof location !== 'undefined' &&
    new URLSearchParams(location.search).has('fixture-unlabeled-receive')
  ) {
    coins[0].primaryLabel = null;
    coins[0].label = '';
    coins[0].provenance = {
      state: 'unknown',
      context: 'received',
      labels: [],
      clusterCount: 0,
      addressReused: false
    };
  }
  if (fixtureContinuity === 'partner' || fixtureContinuity === 'family') {
    const ages = [40_000, 53_000, 13_139, 0];
    const continuityCoins = [
      ...coins,
      {
        ...structuredClone(coins.at(-1)!),
        outpoint: 'fixture-unconfirmed-continuity-output:0',
        amount: 125_000,
        address: coins.at(-1)!.address.replace(/.$/, 'x'),
        label: 'New continuity payment',
        primaryLabel: null,
        provenance: {
          state: 'known' as const,
          context: 'received' as const,
          labels: [],
          clusterCount: 1,
          addressReused: false
        }
      }
    ];
    return continuityCoins.map((coin, index) => {
      const confirmations = ages[index] ?? 1;
      const remaining = confirmations === 0 ? null : Math.max(0, 13_140 - confirmations);
      return {
        ...coin,
        confirmations,
        policyMaturity: {
          policyType:
            fixtureContinuity === 'partner'
              ? ('partner_continuity_v1' as const)
              : ('family_continuity_v1' as const),
          state:
            confirmations === 0
              ? ('unconfirmed' as const)
              : remaining === 0
                ? ('mature' as const)
                : remaining !== null && remaining <= 1_314
                  ? ('approaching' as const)
                  : ('immature' as const),
          delayBlocks: 13_140,
          ageBlocks: confirmations,
          remainingBlocks: remaining,
          approachingAtBlocks: 1_314,
          maturityHeight: confirmations === 0 ? null : 250_000 - confirmations + 1 + 13_140,
          approximateSecondsRemaining: remaining === null ? null : remaining * 600,
          delayedSpendSupported: true
        },
        policyPathStatuses: fixturePolicyPathStatuses(confirmations, coin.frozen),
        policyRenewalRecommendation: fixtureRenewalRecommendation(confirmations)
      };
    });
  }
  const maturityFixture = fixtureDelayedPolicy !== null;

  if (!maturityFixture) return coins;

  return [
    ...coins,
    {
      ...structuredClone(coins[2]),
      outpoint: 'fixture-unconfirmed-policy-output:0',
      amount: 125_000,
      confirmations: 0,
      label: 'New payment',
      primaryLabel: null,
      provenance: {
        state: 'known',
        context: 'received',
        labels: [],
        clusterCount: 1,
        addressReused: false
      }
    }
  ];
}

export function fixtureMultisigWallet(): MultisigWallet {
  if (fixtureContinuity === 'partner' || fixtureContinuity === 'family') {
    const partnerLabels = [
      'Owner signer 1',
      'Owner signer 2',
      'Owner signer 3',
      'Partner signer 1',
      'Partner signer 2',
      'Estate guardian 1',
      'Estate guardian 2',
      'Estate guardian 3'
    ];
    const familyLabels = [
      'Parent 1',
      'Parent 2',
      'Child assistance signer 1',
      'Child assistance signer 2',
      'Inheritance signer 1',
      'Inheritance signer 2',
      'Executor'
    ];
    const cosigners = Array.from(
      { length: fixtureContinuity === 'partner' ? 8 : 7 },
      (_, index) => ({
        id: `key-${index}`,
        label: (fixtureContinuity === 'partner' ? partnerLabels : familyLabels)[index],
        fingerprint: (index + 1).toString(16).padStart(8, '0'),
        xpub: `tpub-continuity-synthetic-${index}`,
        derivationPath: MULTISIG_ACCOUNT_PATH,
        source: 'file' as const
      })
    );
    const family = fixtureContinuity === 'family';
    const recoveryTemplate: NonNullable<MultisigWallet['recoveryTemplate']> = family
      ? {
          type: 'family_continuity_v1',
          parents: { threshold: 2, signerIds: ['key-0', 'key-1'] },
          childAssistance: { threshold: 1, signerIds: ['key-2', 'key-3'] },
          childInheritance: { threshold: 2, signerIds: ['key-4', 'key-5'] },
          executorSignerId: 'key-6'
        }
      : {
          type: 'partner_continuity_v1',
          owner: { threshold: 2, signerIds: ['key-0', 'key-1', 'key-2'] },
          partner: { threshold: 2, signerIds: ['key-3', 'key-4'] },
          estate: { threshold: 2, signerIds: ['key-5', 'key-6', 'key-7'] }
        };
    return {
      kind: 'multisig',
      name: 'Disposable Continuity fixture',
      threshold: 2,
      cosigners,
      externalDescriptor: 'wsh(continuity-fixture/0/*)#prototype',
      internalDescriptor: 'wsh(continuity-fixture/1/*)#prototype',
      createdAt: '2026-01-01',
      policyType: family ? 'family_continuity_v1' : 'partner_continuity_v1',
      recoveryTemplate
    };
  }
  const policyType = fixtureDelayedPolicy;
  const maturityFixture = policyType !== null;
  const delayBlocks = policyType === 'inheritance' ? 52_560 : 4_320;
  const policyCosigners = maturityFixture
    ? [
        ...fixtureCosigners,
        {
          id: 'fixture-recovery',
          label: policyType === 'inheritance' ? 'Heir key' : 'Recovery key',
          fingerprint: 'a11ce404',
          xpub: 'tpubD6NzVbkrYhZ4Y-fixture-recovery-public-key',
          derivationPath: MULTISIG_ACCOUNT_PATH,
          source: 'manual' as const
        }
      ]
    : fixtureCosigners;
  return {
    kind: 'multisig',
    name: 'Family wallet',
    threshold: 2,
    cosigners: structuredClone(policyCosigners),
    externalDescriptor: descriptorPreview(2, fixtureCosigners, 0),
    internalDescriptor: descriptorPreview(2, fixtureCosigners, 1),
    createdAt: '2026-07-17T10:00:00.000Z',
    policyType: policyType ?? 'standard',
    recoveryTemplate: maturityFixture
      ? {
          type: 'recovery',
          immediate: {
            threshold: 2,
            signerIds: policyCosigners.map((signer) => signer.id).slice(0, 3)
          },
          recovery: {
            availableAfterBlocks: delayBlocks,
            threshold: 1,
            signerIds: [policyCosigners[3].id]
          }
        }
      : undefined,
    spendingPaths: maturityFixture
      ? [
          {
            availableAfterBlocks: 0,
            threshold: 2,
            signerIds: policyCosigners.map((signer) => signer.id).slice(0, 3)
          },
          { availableAfterBlocks: delayBlocks, threshold: 1, signerIds: [policyCosigners[3].id] }
        ]
      : undefined
  };
}

function fixtureSignerGroup(
  wallet: MultisigWallet,
  code: string,
  label: string,
  required: number,
  signerRoles: Array<[string, string]>
): PolicySignerGroup {
  return {
    code,
    label,
    required,
    signers: signerRoles.map(([id, role]) => {
      const signer = wallet.cosigners.find((candidate) => candidate.id === id);
      if (!signer) throw new Error('Fixture policy references an unknown signer.');
      return { label: signer.label, fingerprint: signer.fingerprint.toLowerCase(), role };
    })
  };
}

export function fixturePolicyPaths(): PolicyPathDefinition[] {
  const wallet = fixtureMultisigWallet();
  const template = wallet.recoveryTemplate;
  if (!template) return [];
  const definition = (
    index: number,
    code: string,
    name: string,
    availableAfterBlocks: number,
    signerGroups: PolicySignerGroup[]
  ): PolicyPathDefinition => {
    const fingerprints = signerGroups.flatMap((group) =>
      group.signers.map((signer) => signer.fingerprint)
    );
    return {
      index,
      code,
      name,
      required: signerGroups.reduce((total, group) => total + group.required, 0),
      eligibleSignerFingerprints: [...new Set(fingerprints)],
      signerGroups,
      availableAfterBlocks
    };
  };
  const oneGroup = (
    code: string,
    label: string,
    required: number,
    signerIds: string[],
    role: string
  ) =>
    fixtureSignerGroup(
      wallet,
      code,
      label,
      required,
      signerIds.map((id) => [id, role])
    );

  if (template.type === 'partner_continuity_v1') {
    return [
      definition(0, 'partner_owner', 'Owner: 2 of 3', 0, [
        oneGroup('owner_signers', 'Owner signers', 2, template.owner.signerIds, 'owner')
      ]),
      definition(1, 'partner_assistance', 'Both partner signers', 13_140, [
        oneGroup('partner_signers', 'Partner signers', 2, template.partner.signerIds, 'partner')
      ]),
      definition(2, 'partner_solo', 'Either partner signer', 39_420, [
        oneGroup('partner_signers', 'Partner signers', 1, template.partner.signerIds, 'partner')
      ]),
      definition(3, 'partner_estate', 'Estate guardians: 2 of 3', 52_560, [
        oneGroup(
          'estate_guardians',
          'Estate guardians',
          2,
          template.estate.signerIds,
          'estate_guardian'
        )
      ])
    ];
  }
  if (template.type === 'family_continuity_v1') {
    return [
      definition(0, 'family_parents', 'Both parents', 0, [
        oneGroup('parents', 'Parents', 2, template.parents.signerIds, 'parent')
      ]),
      definition(1, 'family_assistance', 'One parent and one child assistance signer', 13_140, [
        oneGroup('parents', 'Parents', 1, template.parents.signerIds, 'parent'),
        oneGroup(
          'child_assistance_signers',
          'Child assistance signers',
          1,
          template.childAssistance.signerIds,
          'child_assistance'
        )
      ]),
      definition(2, 'family_inheritance', 'Inheritance: 2 of 3', 52_560, [
        fixtureSignerGroup(wallet, 'inheritance_signers', 'Inheritance signers', 2, [
          ...template.childInheritance.signerIds.map(
            (id) => [id, 'child_inheritance'] as [string, string]
          ),
          [template.executorSignerId, 'executor']
        ])
      ])
    ];
  }
  if (template.type === 'recovery') {
    const delayedLabel = wallet.policyType === 'inheritance' ? 'Heir signer' : 'Recovery signer';
    const delayedRole = wallet.policyType === 'inheritance' ? 'heir' : 'recovery';
    return [
      definition(0, 'primary', 'Primary signers', 0, [
        oneGroup(
          'primary_signers',
          'Primary signers',
          template.immediate.threshold,
          template.immediate.signerIds,
          'primary'
        )
      ]),
      definition(1, 'recovery', 'Recovery signers', template.recovery.availableAfterBlocks, [
        oneGroup(
          `${delayedRole}_signers`,
          delayedLabel,
          template.recovery.threshold,
          template.recovery.signerIds,
          delayedRole
        )
      ])
    ];
  }
  return [];
}

export function fixturePolicyPathStatuses(
  confirmations: number,
  frozen = false,
  chainCurrent = true
): PolicyPathCoinStatus[] {
  return fixturePolicyPaths().map((path) => {
    const primary = path.availableAfterBlocks === 0;
    const remaining = primary
      ? 0
      : confirmations === 0
        ? null
        : Math.max(0, path.availableAfterBlocks - confirmations);
    const confirmationHeight = confirmations > 0 ? 250_000 - confirmations + 1 : null;
    return {
      pathIndex: path.index,
      policyState: primary
        ? 'available'
        : !chainCurrent
          ? 'unknown'
          : confirmations === 0
            ? 'unconfirmed'
            : remaining === 0
              ? 'available'
              : 'waiting',
      ageBlocks: confirmations,
      blocksUntilBroadcastEligible: remaining,
      confirmationHeight,
      earliestInclusionHeight:
        primary || confirmationHeight === null
          ? null
          : confirmationHeight + path.availableAfterBlocks,
      approximateSecondsRemaining: remaining === null ? null : remaining * 600,
      actionBlockers: [
        ...(frozen ? (['frozen'] as const) : []),
        ...(!chainCurrent ? (['stale_chain'] as const) : [])
      ]
    };
  });
}

export function fixtureRenewalRecommendation(
  confirmations: number
): PolicyRenewalRecommendation | null {
  if (fixtureContinuity !== 'partner' && fixtureContinuity !== 'family') return null;
  const remaining = confirmations === 0 ? null : Math.max(0, 26_280 - confirmations);
  const confirmationHeight = confirmations > 0 ? 250_000 - confirmations + 1 : null;
  return {
    recommendedAtAgeBlocks: 26_280,
    remainingBlocks: remaining,
    recommendedAtHeight: confirmationHeight === null ? null : confirmationHeight + 26_280 - 1,
    approximateSecondsRemaining: remaining === null ? null : remaining * 600,
    due: remaining === 0
  };
}

export abstract class DummyWalletState {
  protected _exists =
    typeof location === 'undefined' || !new URLSearchParams(location.search).has('fixture-empty');
  protected _listeners = new Set<(event: WalletEvent) => void>();
  protected _proposals = new Map<string, PaymentProposal>();
  protected _accelerations = new Map<string, { originalTxid: string; method: 'rbf' | 'cpfp' }>();
  protected _transactions = structuredClone(transactions);
  protected _multisig: MultisigWallet | null = this._exists ? fixtureMultisigWallet() : null;
  protected _multisigCredential = this._exists ? prototypeCredential : '';
  protected _multisigProfileId: string | null = this._exists ? 'fixture-multisig' : null;
  protected _multisigProposals = new Map<string, MultisigProposal>();
  protected _recoveryVerified = false;
  protected _externalWallet: ExternalSignerWallet | null = null;
  protected _externalProposals = new Map<string, MultisigProposal>();
  protected _profiles: WalletProfile[] = this._exists
    ? [
        {
          id: 'fixture-single',
          name: 'Everyday wallet',
          network: defaultConfig.network,
          kind: 'single_key',
          descriptorChecksum: 'fixture01',
          createdAt: 1,
          backupVerified:
            typeof location === 'undefined' ||
            !new URLSearchParams(location.search).has('fixture-unverified-backup')
        },
        {
          id: 'fixture-multisig',
          name: 'Family wallet',
          network: defaultConfig.network,
          kind: 'multisig',
          descriptorChecksum: 'demo2of3',
          createdAt: 2,
          backupVerified: true
        }
      ]
    : [];
  protected _selectedWalletId: string | null =
    fixtureDelayedPolicy !== null ||
    fixtureContinuity !== null ||
    (typeof location !== 'undefined' &&
      new URLSearchParams(location.search).has('fixture-selected-multisig'))
      ? (this._multisigProfileId ?? this._profiles[0]?.id ?? null)
      : (this._profiles[0]?.id ?? null);
  protected _labelSuggestionsByWallet = new Map<string, LabelSuggestion[]>([
    [
      'fixture-single',
      [
        {
          id: 'receive-invoice-104',
          text: 'Invoice #104',
          assignmentCount: 1,
          usedForReceive: true,
          usedForPayment: false
        },
        {
          id: 'payment-hardware-order',
          text: 'Hardware order',
          assignmentCount: 1,
          usedForReceive: false,
          usedForPayment: true
        },
        {
          id: 'receive-savings',
          text: 'Savings',
          assignmentCount: 1,
          usedForReceive: true,
          usedForPayment: false
        }
      ]
    ],
    [
      'fixture-multisig',
      [
        {
          id: 'multisig-family-reserve',
          text: 'Family reserve',
          assignmentCount: 2,
          usedForReceive: true,
          usedForPayment: true
        }
      ]
    ]
  ]);
  protected _inactivityTimeoutMinutes = 5;
  protected _credentials = new Map<string, string>(
    this._profiles.map((profile) => [profile.id, prototypeCredential])
  );
  protected _unlockedWalletIds = new Set<string>(
    typeof location !== 'undefined' &&
      new URLSearchParams(location.search).has('fixture-locked-wallet-switch')
      ? []
      : typeof location !== 'undefined' &&
          (new URLSearchParams(location.search).has('fixture-delayed-wallet-switch') ||
            fixtureDelayedPolicy !== null)
        ? this._profiles.map((profile) => profile.id)
        : this._selectedWalletId
          ? [this._selectedWalletId]
          : []
  );
  protected _coins = fixtureCoins().map((coin, index) => {
    const confirmations =
      fixtureDelayedPolicy !== null
        ? index === 0
          ? fixtureDelayedPolicy === 'inheritance'
            ? 52_560
            : 4_320
          : index === 1
            ? fixtureDelayedPolicy === 'inheritance'
              ? 48_000
              : 3_500
            : index === 2
              ? 12
              : 0
        : coin.confirmations;
    return {
      ...coin,
      confirmations,
      address: fixtureAddressForNetwork(coin.address),
      policyMaturity:
        fixtureDelayedPolicy !== null
          ? (() => {
              const policyType = fixtureDelayedPolicy;
              const delayBlocks = policyType === 'inheritance' ? 52_560 : 4_320;
              const approachingAge = policyType === 'inheritance' ? 48_000 : 3_500;
              const approachingRemaining = delayBlocks - approachingAge;
              const immatureRemaining = delayBlocks - 12;
              return {
                state:
                  index === 0
                    ? ('mature' as const)
                    : index === 1
                      ? ('approaching' as const)
                      : index === 2
                        ? ('immature' as const)
                        : ('unconfirmed' as const),
                policyType,
                delayBlocks,
                ageBlocks: confirmations,
                remainingBlocks:
                  index === 0
                    ? 0
                    : index === 1
                      ? approachingRemaining
                      : index === 2
                        ? immatureRemaining
                        : null,
                approachingAtBlocks: policyType === 'inheritance' ? 5_256 : 1_008,
                maturityHeight:
                  index === 0
                    ? 250_000
                    : index === 1
                      ? 250_000 + approachingRemaining
                      : index === 2
                        ? 250_000 + immatureRemaining
                        : null,
                approximateSecondsRemaining:
                  index === 0
                    ? 0
                    : index === 1
                      ? approachingRemaining * 600
                      : index === 2
                        ? immatureRemaining * 600
                        : null,
                delayedSpendSupported: true
              };
            })()
          : (coin.policyMaturity ?? null),
      policyPathStatuses:
        fixtureDelayedPolicy !== null
          ? fixturePolicyPathStatuses(confirmations, coin.frozen)
          : (coin.policyPathStatuses ?? []),
      policyRenewalRecommendation:
        fixtureDelayedPolicy !== null
          ? null
          : (coin.policyRenewalRecommendation ?? fixtureRenewalRecommendation(confirmations))
    };
  });
  protected _addresses = structuredClone(receiveAddresses).map((address) => ({
    ...address,
    address: fixtureAddressForNetwork(address.address)
  }));
  protected _balance = wallet.balance;

  protected recordLabelUsage(text: string, kind: 'receive' | 'payment'): LabelSuggestion | null {
    const walletId = this._selectedWalletId;
    if (!walletId) return null;
    const normalized = text.trim().replace(/\s+/g, ' ');
    const key = normalized.toLocaleLowerCase();
    const suggestions = this._labelSuggestionsByWallet.get(walletId) ?? [];
    const existing = suggestions.find((item) => item.text.toLocaleLowerCase() === key);
    const next: LabelSuggestion = existing
      ? {
          ...existing,
          assignmentCount: existing.assignmentCount + 1,
          usedForReceive: existing.usedForReceive || kind === 'receive',
          usedForPayment: existing.usedForPayment || kind === 'payment'
        }
      : {
          id: `fixture-label-${walletId}-${suggestions.length + 1}`,
          text: normalized,
          assignmentCount: 1,
          usedForReceive: kind === 'receive',
          usedForPayment: kind === 'payment'
        };
    this._labelSuggestionsByWallet.set(walletId, [
      next,
      ...suggestions.filter((item) => item.id !== next.id)
    ]);
    return next;
  }
  protected _pendingBalance = wallet.pending;
  protected _nodeConfig: CoreNodeConfig =
    typeof location !== 'undefined' &&
    new URLSearchParams(location.search).has('fixture-retired-tor')
      ? {
          backend: { type: 'remote_core', url: 'http://' + 'a'.repeat(56) + '.onion:8332' },
          auth: 'user_pass',
          username: 'synthetic-client',
          torProxy: '127.0.0.1:9050'
        }
      : {
          backend: { type: 'local_core', url: 'http://127.0.0.1:18443' },
          auth: 'cookie',
          username: null
        };
  protected _syncSource: WalletSyncSource =
    typeof location !== 'undefined' &&
    new URLSearchParams(location.search).has('fixture-retired-sync')
      ? {
          type: 'compact_filters',
          peers: ['127.0.0.1:18444'],
          requiredPeers: 1,
          discoverPeers: false,
          torProxy: '127.0.0.1:9050'
        }
      : { type: 'bitcoin_core' };
  protected _scanSettings = { birthdayHeight: 0, gapLimit: 20 };
  protected _scanStatus: RecoveryScanStatus = {
    status: 'idle',
    birthdayHeight: 0,
    gapLimit: 20,
    currentHeight: 0,
    targetHeight: 0,
    processedBlocks: 0,
    totalBlocks: 0,
    startedAt: 0,
    updatedAt: 0
  };
  protected _holdFirstRecoveryScan =
    typeof location !== 'undefined' &&
    new URLSearchParams(location.search).has('fixture-hold-first-recovery-scan');
  protected _initialHistoryRequired =
    typeof location !== 'undefined' &&
    new URLSearchParams(location.search).has('fixture-initial-history-required');
  protected _recoveryScanAttempts = 0;
  protected _initialHistoryCompleted = false;
  protected _trezorPinUnlocked = false;
  protected _secureStorageRetryPending =
    typeof location !== 'undefined' &&
    new URLSearchParams(location.search).has('fixture-secure-storage-retry');
  protected _delayedWalletDataPending =
    typeof location !== 'undefined' &&
    new URLSearchParams(location.search).has('fixture-delayed-wallet-data');
  protected _delayedWalletSwitch =
    typeof location !== 'undefined' &&
    new URLSearchParams(location.search).has('fixture-delayed-wallet-switch');
  protected _partialFeeEstimates =
    typeof location !== 'undefined' &&
    new URLSearchParams(location.search).has('fixture-partial-fee-estimates');
  protected _feeEstimatesUnavailable =
    typeof location !== 'undefined' &&
    new URLSearchParams(location.search).has('fixture-fee-estimates-unavailable');
  protected _emptyActivitySyncScheduled = false;
}
