import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { api } from '../lib/api/commands';
import { appStore } from '../lib/stores/app.svelte';
import SettingsView from './SettingsView.svelte';

const defaults = { ...appStore.settings };
const root = document.documentElement;
const fontSize = () => root.style.getPropertyValue('--user-font-size');

beforeEach(() => {
  vi.spyOn(api, 'getWriteAuditLog').mockResolvedValue([]);
  vi.spyOn(api, 'updateSettings').mockImplementation(async (settings) => settings);
  render(SettingsView);
});

afterEach(async () => {
  await appStore.flushSettings();
  cleanup();
  appStore.settings = { ...defaults };
  appStore.clearError();
  root.style.removeProperty('--user-font-size');
  delete root.dataset.density;
  delete root.dataset.theme;
  vi.restoreAllMocks();
});

it('keeps an explicit font size across density changes until reset to the density default', async () => {
  const select = screen.getByLabelText('Font size');
  expect(screen.getByDisplayValue('Default (13 px)')).toBe(select);
  await fireEvent.change(select, { target: { value: '11' } });
  await fireEvent.click(screen.getByRole('button', { name: 'Standard' }));
  await appStore.flushSettings();
  expect(fontSize()).toBe('11px');
  expect(api.updateSettings).toHaveBeenLastCalledWith(
    expect.objectContaining({ font_size: 11, density: 'standard' }),
  );
  await fireEvent.change(select, { target: { value: '' } });
  await appStore.flushSettings();
  expect(fontSize()).toBe('');
  expect(screen.getByDisplayValue('Default (14 px)')).toBe(select);
  expect(api.updateSettings).toHaveBeenLastCalledWith(
    expect.objectContaining({ font_size: null, density: 'standard' }),
  );
});

it('previews immediately and rolls back only the failed save before writing the next change', async () => {
  await appStore.setFontSizeQuick(16);
  let fail!: (error: Error) => void;
  vi.mocked(api.updateSettings).mockImplementationOnce(
    () =>
      new Promise((_, reject) => {
        fail = reject;
      }),
  );
  const select = screen.getByLabelText('Font size');
  try {
    await fireEvent.change(select, { target: { value: '20' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Standard' }));
    expect(fontSize()).toBe('20px');
    expect(api.updateSettings).toHaveBeenCalledTimes(2);
  } finally {
    fail(new Error('Save failed'));
  }
  await appStore.flushSettings();
  expect(appStore.lastError?.message).toBe('Save failed');
  expect(fontSize()).toBe('16px');
  expect(screen.getByDisplayValue('16 px')).toBe(select);
  expect(api.updateSettings).toHaveBeenLastCalledWith(
    expect.objectContaining({ font_size: 16, density: 'standard' }),
  );
});
