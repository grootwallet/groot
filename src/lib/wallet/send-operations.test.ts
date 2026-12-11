import { describe, expect, it, vi } from 'vitest';
import { feeRate, WalletError, type FeeEstimates } from './contracts';
import type { PaymentDraft } from './payment-draft';
import { createSendOperations } from './send-operations';

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (cause: unknown) => void;
  const promise = new Promise<T>((yes, no) => {
    resolve = yes;
    reject = no;
  });
  return { promise, resolve, reject };
}

const estimates: FeeEstimates = {
  economy: feeRate(1),
  standard: feeRate(2),
  priority: feeRate(5),
  source: 'Regtest policy'
};

function draft(kind: PaymentDraft['kind'] = 'single_key'): PaymentDraft {
  const intent = {
    walletId: 'synthetic-wallet',
    address: 'synthetic-recipient',
    labels: ['Synthetic payment'],
    amount: '8000',
    stage: 2 as const,
    selectedCoins: ['synthetic-coin:0'],
    automaticStrategy: 'balanced' as const
  };
  return kind === 'single_key'
    ? { ...intent, kind, speed: 'custom', customFee: '7' }
    : { ...intent, kind, selectedRate: 7 };
}

function fixture() {
  let walletId: string | null = 'synthetic-wallet';
  const port = {
    estimateFees: vi.fn(async () => estimates),
    savePaymentDraft: vi.fn(async (value: PaymentDraft) => value),
    clearPaymentDraft: vi.fn(async (_walletId: string) => undefined)
  };
  return {
    port,
    operations: createSendOperations(port, () => walletId),
    select: (next: string | null) => (walletId = next)
  };
}

describe('route-owned Send operations', () => {
  it('returns the native fee DTO without choosing or inventing a rate', async () => {
    const { operations, port } = fixture();
    const result = await operations.estimateFees(() => true);
    expect(result).toEqual({ status: 'ready', value: estimates });
    if (result?.status === 'ready') expect(result.value).toBe(estimates);
    expect(port.estimateFees).toHaveBeenCalledExactlyOnceWith();
    expect(port.savePaymentDraft).not.toHaveBeenCalled();
  });

  it('lets a newer fee request supersede a late failure without invalidating a draft save', async () => {
    const { operations, port } = fixture();
    const pending = deferred<FeeEstimates>();
    port.estimateFees.mockImplementationOnce(() => pending.promise);
    const older = operations.estimateFees(() => true);
    expect(await operations.estimateFees(() => true)).toEqual({
      status: 'ready',
      value: estimates
    });
    expect(await operations.saveDraft(draft())).toMatchObject({ status: 'ready' });
    pending.reject(new WalletError('network_unavailable', 'Synthetic offline node'));
    expect(await older).toBeNull();
  });

  it('does not dispatch a cancelled fee request', async () => {
    const { operations, port } = fixture();
    expect(await operations.estimateFees(() => false)).toBeNull();
    expect(port.estimateFees).not.toHaveBeenCalled();
  });

  it('suppresses a late fee success when its wallet-load generation is obsolete', async () => {
    const { operations, port } = fixture();
    const pending = deferred<FeeEstimates>();
    port.estimateFees.mockReturnValueOnce(pending.promise);
    let current = true;
    const result = operations.estimateFees(() => current);
    current = false;
    pending.resolve(estimates);
    expect(await result).toBeNull();
  });

  it.each(['single_key', 'multisig'] as const)(
    'takes a defensive value snapshot of the %s intent before dispatch',
    async (kind) => {
      const { operations, port } = fixture();
      const pending = deferred<PaymentDraft>();
      port.savePaymentDraft.mockReturnValueOnce(pending.promise);
      const input = draft(kind);
      const submitted = structuredClone(input);
      const request = operations.saveDraft(input);
      input.labels.push('Later edit');
      input.selectedCoins.length = 0;
      input.amount = '9000';
      expect(port.savePaymentDraft).toHaveBeenCalledExactlyOnceWith(submitted);
      const adapterInput = port.savePaymentDraft.mock.calls[0][0];
      adapterInput.labels.push('Adapter mutation');
      expect(input.labels).toEqual(['Synthetic payment', 'Later edit']);
      pending.resolve(submitted);
      expect(await request).toEqual({ status: 'ready', value: submitted });
    }
  );

  it('rejects a stale wallet before saving or clearing any draft', async () => {
    const { operations, port, select } = fixture();
    select('another-synthetic-wallet');
    expect(await operations.saveDraft(draft())).toBeNull();
    expect(await operations.discardDraft('synthetic-wallet')).toBeNull();
    expect(port.savePaymentDraft).not.toHaveBeenCalled();
    expect(port.clearPaymentDraft).not.toHaveBeenCalled();
  });

  it('does not publish an older save after discard has started', async () => {
    const { operations, port } = fixture();
    const pending = deferred<PaymentDraft>();
    port.savePaymentDraft.mockReturnValueOnce(pending.promise);
    const save = operations.saveDraft(draft());
    expect(await operations.discardDraft('synthetic-wallet')).toEqual({
      status: 'ready',
      value: undefined
    });
    expect(port.clearPaymentDraft).toHaveBeenCalledExactlyOnceWith('synthetic-wallet');
    pending.resolve(draft());
    expect(await save).toBeNull();
  });

  it('preserves the exact current native rejection and permits a deliberate retry', async () => {
    const { operations, port } = fixture();
    const cause = new WalletError('secure_storage_unavailable', 'Synthetic write failure');
    port.clearPaymentDraft.mockRejectedValueOnce(cause);
    expect(await operations.discardDraft('synthetic-wallet')).toEqual({ status: 'failed', cause });
    expect(await operations.discardDraft('synthetic-wallet')).toEqual({
      status: 'ready',
      value: undefined
    });
    expect(port.clearPaymentDraft).toHaveBeenCalledTimes(2);
  });

  it.each(['fee', 'save', 'discard'] as const)(
    'suppresses a late %s failure after switching wallets',
    async (operation) => {
      const { operations, port, select } = fixture();
      const pending = deferred<never>();
      port.estimateFees.mockReturnValueOnce(pending.promise);
      port.savePaymentDraft.mockReturnValueOnce(pending.promise);
      port.clearPaymentDraft.mockReturnValueOnce(pending.promise);
      const result =
        operation === 'fee'
          ? operations.estimateFees(() => true)
          : operation === 'save'
            ? operations.saveDraft(draft())
            : operations.discardDraft('synthetic-wallet');
      select('another-synthetic-wallet');
      pending.reject(new WalletError('wallet_locked', 'Synthetic obsolete rejection'));
      expect(await result).toBeNull();
    }
  );

  it('dispatches teardown autosave before disposal but never publishes its late completion', async () => {
    const { operations, port } = fixture();
    const pending = deferred<PaymentDraft>();
    port.savePaymentDraft.mockReturnValueOnce(pending.promise);
    const result = operations.saveDraft(draft());
    expect(port.savePaymentDraft).toHaveBeenCalledOnce();
    operations.dispose();
    pending.resolve(draft());
    expect(await result).toBeNull();
    expect(await operations.saveDraft(draft())).toBeNull();
    expect(await operations.discardDraft('synthetic-wallet')).toBeNull();
    expect(await operations.estimateFees(() => true)).toBeNull();
    expect(port.savePaymentDraft).toHaveBeenCalledOnce();
    expect(port.clearPaymentDraft).not.toHaveBeenCalled();
    expect(port.estimateFees).not.toHaveBeenCalled();
  });

  it('keeps a disposed route obsolete after switching away and back, without affecting a new route', async () => {
    const { operations, port, select } = fixture();
    const pending = deferred<FeeEstimates>();
    port.estimateFees.mockReturnValueOnce(pending.promise);
    const oldResult = operations.estimateFees(() => true);
    select('another-synthetic-wallet');
    operations.dispose();
    select('synthetic-wallet');
    const nextRoute = createSendOperations(port, () => 'synthetic-wallet');
    expect(await nextRoute.estimateFees(() => true)).toEqual({ status: 'ready', value: estimates });
    pending.resolve(estimates);
    expect(await oldResult).toBeNull();
  });
});
