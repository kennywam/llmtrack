import { describe, expect, it } from 'vitest';
import type { ProviderModel } from '@/shared/api/schemas';
import {
  providerModelRequestKey,
  providerModelsToToggle,
  visibleProviderModels,
} from './provider-model-discovery';

const model = (id: string) => ({ id }) as ProviderModel;

describe('provider model discovery state', () => {
  it('hides results when the provider or query changes', () => {
    const loadedKey = providerModelRequestKey('openrouter', {
      q: 'qwen',
      page: 1,
    });
    const currentKey = providerModelRequestKey('openrouter', {
      q: 'deepseek',
      page: 1,
    });
    expect(
      visibleProviderModels([model('qwen/model')], loadedKey, currentKey),
    ).toEqual([]);
    expect(
      visibleProviderModels(
        [model('qwen/model')],
        loadedKey,
        providerModelRequestKey('openrouter', { q: 'qwen', page: 1 }),
      ),
    ).toHaveLength(1);
  });

  it('bulk toggles only the current page and preserves other selections', () => {
    const page = [model('provider/a'), model('provider/b')];
    expect(providerModelsToToggle(page, ['provider/elsewhere'])).toEqual(page);
    expect(
      providerModelsToToggle(page, ['provider/a', 'provider/elsewhere']),
    ).toEqual([model('provider/b')]);
    expect(
      providerModelsToToggle(page, [
        'provider/a',
        'provider/b',
        'provider/elsewhere',
      ]),
    ).toEqual(page);
  });
});
