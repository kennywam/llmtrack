import { z } from 'zod';
import { request } from '@/shared/api/http';
import {
  catalogEntrySchema,
  catalogStatusSchema,
  modelSchema,
  pagedSchema,
  providerModelsPageSchema,
  providerSchema,
  routerSettingsSchema,
} from '@/shared/api/schemas';
import { type ListParams, toQuery } from '@/shared/lib/list-params';

export interface ModelListParams extends ListParams {
  provider?: string;
  status?: 'active' | 'inactive';
}

export const listModels = (params: ModelListParams = {}) =>
  request(
    'GET',
    `/api/models${toQuery({ ...params })}`,
    pagedSchema(modelSchema.extend({ deployments: z.number() })),
  );

export const listProviders = () =>
  request('GET', '/api/providers', z.array(providerSchema));

export interface ProviderModelListParams {
  q?: string;
  page?: number;
  per_page?: number;
  price?: 'free' | 'paid';
  tools?: boolean;
  vision?: boolean;
  reasoning?: boolean;
  min_context?: number;
  min_price?: number;
  max_price?: number;
}

/** Provider metadata with an optional match in the gateway's price catalog. */
export const listProviderModels = (
  provider: string,
  params: ProviderModelListParams = {},
) =>
  request(
    'GET',
    `/api/providers/${encodeURIComponent(provider)}/models?${new URLSearchParams(
      Object.entries(params)
        .filter(
          ([, value]) => value !== undefined && value !== false && value !== '',
        )
        .map(([key, value]) => [key, String(value)]),
    )}`,
    providerModelsPageSchema,
  );

export const refreshProviderModels = (provider: string) =>
  request(
    'POST',
    `/api/providers/${encodeURIComponent(provider)}/models/refresh`,
    z.object({ provider: z.string(), entries: z.number() }),
  );

export const getCatalogStatus = () =>
  request('GET', '/api/catalog/status', catalogStatusSchema);

/** Admins only: anyone else gets a 403, which the page reads as "hide it". */
export const getRouterSettings = () =>
  request('GET', '/api/router-settings', routerSettingsSchema);

/** Any entry of the price list, by the words of its key. */
export const searchCatalog = (q: string) =>
  request(
    'GET',
    `/api/catalog?${new URLSearchParams({ q, limit: '8' })}`,
    z.array(catalogEntrySchema),
  );
