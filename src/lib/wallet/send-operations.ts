import type { FeeEstimates, WalletPort } from './contracts';
import type { PaymentDraft } from './payment-draft';

export type SendOperationResult<T> =
  { status: 'ready'; value: T } | { status: 'failed'; cause: unknown };

/** Route-owned public-data requests. Native code still authorizes every operation. */
export function createSendOperations(
  port: Pick<WalletPort, 'estimateFees' | 'savePaymentDraft' | 'clearPaymentDraft'>,
  selectedWalletId: () => string | null
) {
  let active = true;
  let feeRevision = 0;
  let draftRevision = 0;

  async function settle<T>(
    request: () => Promise<T>,
    current: () => boolean
  ): Promise<SendOperationResult<T> | null> {
    if (!current()) return null;
    try {
      const value = await request();
      return current() ? { status: 'ready', value } : null;
    } catch (cause) {
      return current() ? { status: 'failed', cause } : null;
    }
  }

  function estimateFees(current: () => boolean): Promise<SendOperationResult<FeeEstimates> | null> {
    const revision = ++feeRevision;
    const walletId = selectedWalletId();
    return settle(
      () => port.estimateFees(),
      () => active && revision === feeRevision && walletId === selectedWalletId() && current()
    );
  }

  function draftCurrent(walletId: string) {
    const revision = ++draftRevision;
    return () => active && revision === draftRevision && walletId === selectedWalletId();
  }

  function saveDraft(draft: PaymentDraft): Promise<SendOperationResult<PaymentDraft> | null> {
    // Snapshot form values; later edits and adapter mutation cannot change each other's arrays.
    const submitted = {
      ...draft,
      labels: [...draft.labels],
      selectedCoins: [...draft.selectedCoins]
    };
    return settle(() => port.savePaymentDraft(submitted), draftCurrent(submitted.walletId));
  }

  function discardDraft(walletId: string): Promise<SendOperationResult<void> | null> {
    return settle(() => port.clearPaymentDraft(walletId), draftCurrent(walletId));
  }

  function dispose() {
    active = false;
  }

  return { estimateFees, saveDraft, discardDraft, dispose };
}
