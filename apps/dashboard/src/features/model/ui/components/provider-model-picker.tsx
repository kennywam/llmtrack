import {
  Button,
  Checkbox,
  Input,
  NewIcon,
  RefreshIcon,
  SearchIcon,
  SelectedIcon,
} from '@rustrak/ui';
import { useEffect, useMemo, useState } from 'react';
import { toast } from 'sonner';
import { useFormatter, useTranslations } from 'use-intl';
import type { CatalogEntry, ProviderModel } from '@/shared/api/schemas';
import { cn } from '@/shared/lib/utils';
import { Choice } from '@/shared/ui/components/choice';
import { useMoney } from '@/shared/ui/hooks/use-money';
import type { ProviderModelListParams } from '../../api/queries';
import { listProviderModels, refreshProviderModels } from '../../api/queries';

const PAGE_SIZE = 25;

/** Search and filter provider models; only explicitly picked rows are added. */
export function ProviderModelPicker({
  provider,
  picked,
  onToggle,
  onCustom,
  onLoaded,
}: {
  provider: string;
  picked: readonly string[];
  onToggle: (entry: ProviderModel) => void;
  onCustom: (model: string) => void;
  onLoaded: (entries: CatalogEntry[]) => void;
}) {
  const t = useTranslations('models');
  const format = useFormatter();
  const money = useMoney();
  const [models, setModels] = useState<ProviderModel[]>([]);
  const [total, setTotal] = useState(0);
  const [page, setPage] = useState(1);
  const [search, setSearch] = useState('');
  const [price, setPrice] = useState('all');
  const [tools, setTools] = useState(false);
  const [vision, setVision] = useState(false);
  const [reasoning, setReasoning] = useState(false);
  const [minContext, setMinContext] = useState('');
  const [minPrice, setMinPrice] = useState('');
  const [maxPrice, setMaxPrice] = useState('');
  const [custom, setCustom] = useState('');
  const [loading, setLoading] = useState(true);
  const [refreshing, setRefreshing] = useState(false);
  const [refreshedAt, setRefreshedAt] = useState<string | null>(null);
  const [loadedKey, setLoadedKey] = useState('');

  const params = useMemo<ProviderModelListParams>(
    () => ({
      q: search.trim() || undefined,
      page,
      per_page: PAGE_SIZE,
      price: price === 'all' ? undefined : (price as 'free' | 'paid'),
      tools: tools || undefined,
      vision: vision || undefined,
      reasoning: reasoning || undefined,
      min_context: numberFilter(minContext),
      min_price: numberFilter(minPrice),
      max_price: numberFilter(maxPrice),
    }),
    [
      search,
      page,
      price,
      tools,
      vision,
      reasoning,
      minContext,
      minPrice,
      maxPrice,
    ],
  );
  const requestKey = JSON.stringify([provider, params]);
  const visibleModels = useMemo(
    () => (loadedKey === requestKey ? models : []),
    [loadedKey, models, requestKey],
  );

  useEffect(() => {
    let current = true;
    setLoading(true);
    const timer = window.setTimeout(() => {
      listProviderModels(provider, params).then((result) => {
        if (!current) return;
        setLoading(false);
        if (!result.success) return;
        setModels(result.data.data);
        setLoadedKey(requestKey);
        setTotal(result.data.total);
        setRefreshedAt(result.data.refreshed_at);
        onLoaded(
          result.data.data.flatMap((model) =>
            model.catalog_entry ? [model.catalog_entry] : [],
          ),
        );
      });
    }, 180);
    return () => {
      current = false;
      window.clearTimeout(timer);
    };
  }, [provider, params, onLoaded, requestKey]);

  const selectedOnPage = visibleModels.filter((model) =>
    picked.includes(model.id),
  );
  const allOnPageSelected =
    visibleModels.length > 0 && selectedOnPage.length === visibleModels.length;

  const addCustom = () => {
    if (custom.trim()) onCustom(custom.trim());
    setCustom('');
  };

  const refresh = async () => {
    setRefreshing(true);
    const result = await refreshProviderModels(provider);
    setRefreshing(false);
    if (!result.success) {
      toast.error(result.error.message);
      return;
    }
    toast.success(t('picker.refreshed', { count: result.data.entries }));
    setPage(1);
    // Re-run the current query after the explicit cache refresh.
    setLoading(true);
    const refreshedParams = { ...params, page: 1 };
    const updated = await listProviderModels(provider, refreshedParams);
    if (updated.success) {
      setModels(updated.data.data);
      setLoadedKey(JSON.stringify([provider, refreshedParams]));
      setTotal(updated.data.total);
      setRefreshedAt(updated.data.refreshed_at);
      onLoaded(
        updated.data.data.flatMap((model) =>
          model.catalog_entry ? [model.catalog_entry] : [],
        ),
      );
    }
    setLoading(false);
  };

  const filterChecks = [
    ['tools', tools, setTools],
    ['vision', vision, setVision],
    ['reasoning', reasoning, setReasoning],
  ] as const;

  return (
    <div className="space-y-2">
      <div className="flex gap-2">
        <Input
          leading={<SearchIcon size="md" />}
          className="font-mono"
          placeholder={t('picker.search', { count: total })}
          aria-label={t('picker.searchLabel')}
          value={search}
          onChange={(event) => {
            setSearch(event.target.value);
            setPage(1);
          }}
        />
        {provider === 'openrouter' && (
          <Button
            type="button"
            variant="secondary"
            icon={RefreshIcon}
            loading={refreshing}
            onClick={refresh}
          >
            {t('picker.refresh')}
          </Button>
        )}
      </div>
      <div className="grid grid-cols-2 gap-2">
        <Choice
          aria-label={t('picker.priceStatus')}
          value={price}
          onChange={(value) => {
            setPrice(value);
            setPage(1);
          }}
          options={[
            { value: 'all', label: t('picker.allPrices') },
            { value: 'free', label: t('picker.free') },
            { value: 'paid', label: t('picker.paid') },
          ]}
        />
        <Input
          type="number"
          min="0"
          inputMode="numeric"
          aria-label={t('picker.minimumContext')}
          placeholder={t('picker.minimumContext')}
          value={minContext}
          onChange={(event) => {
            setMinContext(event.target.value);
            setPage(1);
          }}
        />
        <Input
          type="number"
          min="0"
          step="any"
          aria-label={t('picker.minimumPrice')}
          placeholder={t('picker.minimumPrice')}
          value={minPrice}
          onChange={(event) => {
            setMinPrice(event.target.value);
            setPage(1);
          }}
        />
        <Input
          type="number"
          min="0"
          step="any"
          aria-label={t('picker.maximumPrice')}
          placeholder={t('picker.maximumPrice')}
          value={maxPrice}
          onChange={(event) => {
            setMaxPrice(event.target.value);
            setPage(1);
          }}
        />
      </div>
      <div className="flex flex-wrap gap-x-4 gap-y-1">
        {filterChecks.map(([name, checked, setChecked]) => (
          <label
            key={name}
            className="flex items-center gap-1.5 text-hint text-fg-subtle"
          >
            <Checkbox
              aria-label={t(`picker.capabilities.${name}`)}
              checked={checked}
              onCheckedChange={(next) => {
                setChecked(next === true);
                setPage(1);
              }}
            />
            {t(`picker.capabilities.${name}`)}
          </label>
        ))}
      </div>
      {refreshedAt && (
        <p className="text-hint text-fg-subtle">
          {t('picker.cached', {
            time: format.dateTime(new Date(refreshedAt), {
              dateStyle: 'short',
              timeStyle: 'short',
            }),
          })}
        </p>
      )}
      {visibleModels.length > 0 && (
        <div className="flex items-center justify-between text-hint text-fg-subtle">
          <span>
            {t('picker.pageSummary', {
              first: (page - 1) * PAGE_SIZE + 1,
              last: Math.min(page * PAGE_SIZE, total),
              total,
            })}
          </span>
          <Button
            type="button"
            size="xs"
            variant="ghost"
            onClick={() =>
              visibleModels.forEach((model) => {
                if (allOnPageSelected) {
                  if (picked.includes(model.id)) onToggle(model);
                } else if (!picked.includes(model.id)) {
                  onToggle(model);
                }
              })
            }
          >
            {allOnPageSelected ? t('picker.clearPage') : t('picker.selectPage')}
          </Button>
        </div>
      )}
      <div className="max-h-56 divide-y divide-border-divider overflow-y-auto rounded-lg border border-border-subtle bg-surface">
        {visibleModels.map((model) => {
          const selected = picked.includes(model.id);
          const capabilities = [
            model.supports_tools && 'tools',
            model.supports_vision && 'vision',
            model.supports_reasoning && 'reasoning',
          ].filter((capability): capability is string => Boolean(capability));
          return (
            <button
              key={model.id}
              type="button"
              onClick={() => onToggle(model)}
              className={cn(
                'flex w-full items-start gap-2.5 px-3 py-2 text-left transition-[background-color] duration-fast hover:bg-surface-hover',
                selected && 'bg-surface-selected',
              )}
            >
              <SelectedIcon
                size="md"
                className={cn(
                  'mt-0.5 shrink-0 text-fg-brand',
                  !selected && 'invisible',
                )}
              />
              <div className="min-w-0 flex-1 space-y-0.5">
                <p className="truncate font-mono text-mono text-fg">
                  {model.id}
                </p>
                <p className="truncate text-hint text-fg-subtle">
                  {model.name}
                </p>
                {model.description && (
                  <p className="line-clamp-2 text-hint text-fg-subtle">
                    {model.description}
                  </p>
                )}
                <p className="text-hint text-fg-subtle">
                  {model.context_length != null &&
                    t('picker.contextTokens', { count: model.context_length })}
                  {capabilities
                    .map(
                      (capability) =>
                        ` · ${t(`picker.capabilities.${capability}`)}`,
                    )
                    .join('')}
                  {model.prompt_price_per_million != null &&
                    ` · ${t('picker.promptPrice', { price: money.usd(model.prompt_price_per_million) })}`}
                  {model.completion_price_per_million != null &&
                    ` · ${t('picker.completionPrice', { price: money.usd(model.completion_price_per_million) })}`}
                </p>
              </div>
            </button>
          );
        })}
        {!loading && visibleModels.length === 0 && (
          <p className="px-3 py-4 text-center text-meta text-fg-subtle">
            {t('picker.noMatch')}
          </p>
        )}
        {loading && (
          <p className="px-3 py-4 text-center text-meta text-fg-subtle">
            {t('picker.loading')}
          </p>
        )}
      </div>
      <div className="flex items-center justify-between">
        <Button
          type="button"
          variant="ghost"
          disabled={loading || page <= 1}
          onClick={() => setPage((current) => Math.max(1, current - 1))}
        >
          {t('picker.previous')}
        </Button>
        <span className="text-hint text-fg-subtle">
          {t('picker.page', {
            page,
            pages: Math.max(1, Math.ceil(total / PAGE_SIZE)),
          })}
        </span>
        <Button
          type="button"
          variant="ghost"
          disabled={loading || page >= Math.ceil(total / PAGE_SIZE)}
          onClick={() => setPage((current) => current + 1)}
        >
          {t('picker.next')}
        </Button>
      </div>
      <div className="flex gap-2">
        <Input
          boxClassName="flex-1"
          className="font-mono"
          placeholder={
            total > 0 ? t('picker.customPlaceholder') : t('picker.customOnly')
          }
          aria-label={t('picker.customLabel')}
          value={custom}
          onChange={(event) => setCustom(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === 'Enter') {
              event.preventDefault();
              addCustom();
            }
          }}
        />
        <Button
          type="button"
          variant="secondary"
          icon={NewIcon}
          onClick={addCustom}
          disabled={!custom.trim()}
        >
          {t('picker.addCustom')}
        </Button>
      </div>
    </div>
  );
}

function numberFilter(value: string) {
  const number = Number(value);
  return value.trim() === '' || !Number.isFinite(number) ? undefined : number;
}
