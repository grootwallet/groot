import { afterEach, describe, expect, it, vi } from 'vitest';
import { DummyWalletAdapter } from './dummy';
import { TauriWalletAdapter } from './tauri';
import { invoke } from '@tauri-apps/api/core';
import type { PaymentDraft } from './payment-draft';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

function intent(walletId: string, label = 'Synthetic draft'): PaymentDraft {
  return {
    kind: 'single_key',
    walletId,
    address: 'synthetic-recipient',
    labels: [label],
    amount: '',
    stage: 2,
    selectedCoins: [],
    automaticStrategy: 'balanced',
    speed: 'custom',
    customFee: '7'
  };
}

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

describe('payment drafts', () => {
  it('keeps unfinished payment intent isolated by wallet and returns defensive copies', async () => {
    const adapter = new DummyWalletAdapter();
    const registry = await adapter.profiles();
    const walletId = registry.selectedWalletId;
    expect(walletId).toBeTruthy();

    await adapter.savePaymentDraft({
      kind: 'multisig',
      walletId: walletId!,
      address: 'tb1qrecipient',
      labels: ['Hardware certification'],
      amount: '',
      stage: 2,
      selectedCoins: [],
      automaticStrategy: 'balanced',
      selectedRate: 1
    });

    const firstRead = await adapter.paymentDraft(walletId!);
    expect(firstRead).toMatchObject({
      kind: 'multisig',
      address: 'tb1qrecipient',
      labels: ['Hardware certification'],
      stage: 2
    });
    firstRead?.labels.push('mutated');
    expect((await adapter.paymentDraft(walletId!))?.labels).toEqual(['Hardware certification']);

    await adapter.clearPaymentDraft(walletId!);
    expect(await adapter.paymentDraft(walletId!)).toBeNull();
  });

  it('passes the explicit wallet target through real native adapter read and clear calls', async () => {
    const adapter = new TauriWalletAdapter();
    vi.mocked(invoke).mockResolvedValueOnce(null).mockResolvedValueOnce(undefined);
    expect(await adapter.paymentDraft('synthetic-wallet')).toBeNull();
    await adapter.clearPaymentDraft('synthetic-wallet');
    expect(invoke).toHaveBeenNthCalledWith(1, 'payment_draft', { walletId: 'synthetic-wallet' });
    expect(invoke).toHaveBeenNthCalledWith(2, 'payment_draft_clear', {
      walletId: 'synthetic-wallet'
    });
  });

  it('keeps both fixture wallets intact when an old target attempts read, save or clear', async () => {
    const adapter = new DummyWalletAdapter();
    const registry = await adapter.profiles();
    const first = registry.selectedWalletId!;
    const second = registry.wallets.find((profile) => profile.id !== first)!.id;
    await adapter.savePaymentDraft(intent(first, 'First synthetic draft'));
    await adapter.selectWallet(second);
    await adapter.unlock('prototype-passphrase');
    await adapter.savePaymentDraft(intent(second, 'Second synthetic draft'));
    await expect(adapter.paymentDraft(first)).rejects.toMatchObject({
      code: 'wallet_selection_changed'
    });
    await expect(
      adapter.savePaymentDraft(intent(first, 'Obsolete replacement'))
    ).rejects.toMatchObject({ code: 'wallet_selection_changed' });
    await expect(adapter.clearPaymentDraft(first)).rejects.toMatchObject({
      code: 'wallet_selection_changed'
    });
    expect((await adapter.paymentDraft(second))?.labels).toEqual(['Second synthetic draft']);
    await adapter.selectWallet(first);
    expect((await adapter.paymentDraft(first))?.labels).toEqual(['First synthetic draft']);
  });

  it('keeps a locked fixture draft intact until the wallet is unlocked again', async () => {
    const adapter = new DummyWalletAdapter();
    const walletId = (await adapter.profiles()).selectedWalletId!;
    await adapter.savePaymentDraft(intent(walletId));
    await adapter.lock();
    await expect(adapter.paymentDraft(walletId)).rejects.toMatchObject({ code: 'wallet_locked' });
    await expect(
      adapter.savePaymentDraft(intent(walletId, 'Locked replacement'))
    ).rejects.toMatchObject({ code: 'wallet_locked' });
    await expect(adapter.clearPaymentDraft(walletId)).rejects.toMatchObject({
      code: 'wallet_locked'
    });
    await adapter.unlock('prototype-passphrase');
    expect((await adapter.paymentDraft(walletId))?.labels).toEqual(['Synthetic draft']);
  });

  it.each(['wallet ABA', 'lock', 'lock and unlock'] as const)(
    'rejects a delayed fixture read after %s instead of returning a later session draft',
    async (change) => {
      vi.useFakeTimers();
      vi.stubGlobal('location', { search: '?fixture-delayed-wallet-details' });
      const adapter = new DummyWalletAdapter();
      const registry = await adapter.profiles();
      const walletId = registry.selectedWalletId!;
      await adapter.savePaymentDraft(intent(walletId));
      const pending = adapter.paymentDraft(walletId);
      const rejection = expect(pending).rejects.toMatchObject({
        code: change === 'lock' ? 'wallet_locked' : 'wallet_selection_changed'
      });
      if (change === 'wallet ABA') {
        await adapter.selectWallet(registry.wallets.find((profile) => profile.id !== walletId)!.id);
        await adapter.selectWallet(walletId);
      } else {
        await adapter.lock();
        if (change === 'lock and unlock') await adapter.unlock('prototype-passphrase');
      }
      await vi.advanceTimersByTimeAsync(1500);
      await rejection;
    }
  );
});
