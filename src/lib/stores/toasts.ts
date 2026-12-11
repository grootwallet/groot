import { writable } from 'svelte/store';

export type ToastAction = { label: string; run: () => void | Promise<void> };
export type Toast = {
  id: number;
  title: string;
  description?: string;
  tone?: 'default' | 'success' | 'warning' | 'danger';
  action?: ToastAction;
  group?: string;
};
export const toasts = writable<Toast[]>([]);
let nextToastId = 0;

export function toast(input: Omit<Toast, 'id'>) {
  let duplicate = false;
  if (!input.action) {
    toasts.update((items) => {
      duplicate = items.some(
        (item) =>
          !item.action &&
          item.title === input.title &&
          item.description === input.description &&
          item.tone === input.tone
      );
      return items;
    });
  }
  if (duplicate) return;

  const id = ++nextToastId;
  toasts.update((items) => [
    ...items.filter((item) => !input.group || item.group !== input.group),
    { ...input, id }
  ]);
  setTimeout(
    () => toasts.update((items) => items.filter((item) => item.id !== id)),
    input.action ? 8_000 : 4_200
  );
}

export function dismissToast(id: number) {
  toasts.update((items) => items.filter((item) => item.id !== id));
}

export function dismissToastGroup(group: string) {
  toasts.update((items) => items.filter((item) => item.group !== group));
}
