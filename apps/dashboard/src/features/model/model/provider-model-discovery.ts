import type { ProviderModel } from '@/shared/api/schemas';
import type { ProviderModelListParams } from '../api/queries';

/** Request identity prevents results from another provider/filter being picked. */
export function providerModelRequestKey(
  provider: string,
  params: ProviderModelListParams,
) {
  return JSON.stringify([provider, params]);
}

export function visibleProviderModels(
  models: readonly ProviderModel[],
  loadedKey: string,
  requestKey: string,
) {
  return loadedKey === requestKey ? models : [];
}

/** Only act on rows in the current page; never select the whole catalogue. */
export function providerModelsToToggle(
  models: readonly ProviderModel[],
  pickedIds: readonly string[],
) {
  const allPicked =
    models.length > 0 && models.every((model) => pickedIds.includes(model.id));
  return models.filter((model) => pickedIds.includes(model.id) === allPicked);
}
