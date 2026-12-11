<script lang="ts">
  import { locale } from '$lib/i18n';
  import { translate } from '$lib/i18n-catalog';
  import { Gauge } from '@lucide/svelte';
  import Amount from './Amount.svelte';
  import WarningNotice from './WarningNotice.svelte';
  import type { FeeEstimates } from '$lib/wallet';

  let {
    estimates,
    loading = false,
    value,
    estimatedFee,
    error = '',
    onchange
  } = $props<{
    estimates: FeeEstimates | null;
    loading?: boolean;
    value: number;
    estimatedFee: number;
    error?: string;
    onchange: (value: number) => void;
  }>();
  let custom = $state('');
  let customChosen = $state(false);
  let options = $derived([
    { name: 'Economy', rate: Number(estimates?.economy ?? 0) },
    { name: 'Standard', rate: Number(estimates?.standard ?? 0) },
    { name: 'Priority', rate: Number(estimates?.priority ?? 0) }
  ]);
  let customActive = $derived(
    customChosen || !options.some((option) => option.rate > 0 && option.rate === value)
  );
</script>

<div class="field fee-selector">
  <span>{translate($locale, 'Network fee')}</span>
  <div class="fee-options">
    {#each options as option}
      <button
        type="button"
        class:active={!customActive && value === option.rate}
        disabled={option.rate <= 0}
        onclick={() => {
          customChosen = false;
          onchange(option.rate);
        }}
        ><span><strong>{translate($locale, option.name)}</strong></span><b
          >{translate(
            $locale,
            option.rate > 0 ? `${option.rate} sat/vB` : loading ? 'Loading…' : 'Unavailable'
          )}</b
        ></button
      >
    {/each}
    <div class="custom-fee-option" class:active={customActive}>
      <button
        type="button"
        class="custom-fee-choice"
        onclick={() => {
          customChosen = true;
          onchange(Number(custom || 0));
        }}
        ><strong>{translate($locale, 'Custom')}</strong><small
          >{translate($locale, 'Set rate')}</small
        ></button
      >
      {#if customActive}<div class="custom-fee-input">
          <input
            aria-label={translate($locale, 'Custom fee rate')}
            value={custom || (value ? String(value) : '')}
            oninput={(event) => {
              custom = event.currentTarget.value;
              onchange(Number(custom || 0));
            }}
            inputmode="decimal"
            placeholder="0"
          /><b>{translate($locale, 'sat/vB')}</b>
        </div>{:else}<Gauge size={17} />{/if}
    </div>
  </div>
  <span class="fee-source">
    {#if value > 0}{translate($locale, 'Estimated fee')}
      <Amount value={estimatedFee} />{:else if loading}<span role="status"
        >{translate($locale, 'Loading…')}</span
      >{:else}{translate($locale, 'Estimate\n      unavailable · Enter a custom rate')}{/if}
  </span>
  {#if error}<WarningNotice
      tone="danger"
      icon
      role="alert"
      title={translate($locale, 'Fee estimates unavailable')}
      body={error}
    />
  {:else if estimates && options.some((option) => option.rate <= 0)}<WarningNotice
      icon
      role="status"
      title={translate($locale, 'Some fee estimates are unavailable')}
      body={translate($locale, 'Choose an available estimate or enter a custom rate.')}
    />{/if}
</div>

<style>
  /* Keep the original cascade weight while constraining these rules to this owner. */

  :global(.fee-options):where(.fee-options) :global(input) {
    width: 100%;
    color: var(--text);
    background: var(--surface-control);
    border: 1px solid var(--control-border);
    border-radius: var(--radius-control);
    outline: none;
    padding: 0 12px;
  }
  :global(.fee-options):where(.fee-options) :global(input:focus) {
    border-color: var(--border-strong);
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--link) 18%, transparent);
  }
  :global(.fee-options):where(.fee-options) {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 7px;
  }

  :global(.fee-source):where(.fee-source) {
    color: var(--muted);
    font-size: var(--font-size-meta);
    line-height: 1.5;
  }
  :global(.fee-options):where(.fee-options) > :global(button) {
    min-height: 61px;
    border: 1px solid var(--border);
    background: var(--surface-control);
    border-radius: var(--radius-control);
    padding: 9px 10px;
    color: inherit;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    text-align: left;
    cursor: pointer;
  }
  :global(.fee-options):where(.fee-options) > :global(button.active),
  :global(.fee-options):where(.fee-options) > :global(.custom-fee-option.active) {
    border-color: var(--border-strong);
    background: var(--surface-active);
  }
  :global(.fee-options):where(.fee-options) :global(button span) {
    display: flex;
    width: 100%;
    justify-content: space-between;
    gap: 4px;
  }
  :global(.fee-options):where(.fee-options) :global(strong) {
    font-size: 14px;
  }
  :global(.fee-options):where(.fee-options) :global(small) {
    color: var(--muted);
    font-size: var(--font-size-meta);
  }
  :global(.fee-options):where(.fee-options) :global(b) {
    color: var(--text-soft);
    font-size: var(--font-size-meta);
    font-weight: 500;
  }
  :global(.fee-options):where(.fee-options) > :global(.custom-fee-option) {
    grid-column: 1 / -1;
    min-height: 46px;
    border: 1px solid var(--border);
    background: var(--surface-control);
    border-radius: var(--radius-control);
    padding: 9px 10px;
    color: inherit;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  :global(.fee-options):where(.fee-options) :global(.custom-fee-choice) {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 1px;
    border: 0;
    padding: 0;
    color: inherit;
    background: transparent;
    cursor: pointer;
    text-align: left;
  }
  :global(.fee-options):where(.fee-options) :global(.custom-fee-choice:focus-visible) {
    outline: 2px solid var(--focus);
    outline-offset: 4px;
  }
  :global(.fee-options):where(.fee-options) :global(.custom-fee-input) {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  :global(.fee-options):where(.fee-options) :global(.custom-fee-input b) {
    white-space: nowrap;
  }
  :global(.fee-options):where(.fee-options) :global(input) {
    width: 90px;
    height: 31px;
  }

  @media (max-width: 760px) {
    :global(.fee-options):where(.fee-options) {
      grid-template-columns: 1fr;
    }
    :global(.fee-options):where(.fee-options) > :global(.custom-fee-option) {
      grid-column: auto;
    }
  }
</style>
