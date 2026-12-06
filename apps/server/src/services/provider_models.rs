//! Provider model discovery. Provider adapters normalize upstream metadata;
//! the pricing catalog is joined only as optional billing metadata.

use chrono::{DateTime, Duration as ChronoDuration, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

use crate::app::AppState;
use crate::error::{AppError, AppResult};
use crate::gateway::catalog::CatalogEntry;
use crate::services::{catalog::EntryView, settings};

// Version the cache so existing deployments refresh once after upgrading.
const CACHE_PREFIX: &str = "provider_model_catalog:v2:";
const CACHE_TTL_HOURS: i64 = 6;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderModel {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub context_length: Option<i64>,
    pub input_modalities: Vec<String>,
    pub output_modalities: Vec<String>,
    pub supports_tools: bool,
    pub supports_vision: bool,
    pub supports_reasoning: bool,
    pub prompt_price_per_million: Option<f64>,
    pub completion_price_per_million: Option<f64>,
    pub catalog_entry: Option<EntryView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProviderModelsPage {
    pub data: Vec<ProviderModel>,
    pub total: usize,
    pub page: usize,
    pub per_page: usize,
    pub source: &'static str,
    pub refreshed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, Deserialize)]
struct CachedCatalog {
    models: Vec<ProviderModel>,
    refreshed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize)]
pub struct ProviderModelFilter {
    pub q: Option<String>,
    pub page: Option<usize>,
    pub per_page: Option<usize>,
    pub price: Option<String>,
    pub tools: Option<bool>,
    pub vision: Option<bool>,
    pub reasoning: Option<bool>,
    pub min_context: Option<i64>,
    pub min_price: Option<f64>,
    pub max_price: Option<f64>,
}

/// The adapter boundary keeps API response shapes out of routes and the UI.
trait ProviderCatalogAdapter {
    fn provider(&self) -> &'static str;
    fn endpoint(&self) -> &'static str;
    fn parse(
        &self,
        body: &str,
        prices: &crate::gateway::catalog::Catalog,
    ) -> Result<Vec<ProviderModel>, String>;
}

struct OpenRouterAdapter;

impl ProviderCatalogAdapter for OpenRouterAdapter {
    fn provider(&self) -> &'static str {
        "openrouter"
    }

    fn endpoint(&self) -> &'static str {
        "https://openrouter.ai/api/v1/models?output_modalities=text"
    }

    fn parse(
        &self,
        body: &str,
        prices: &crate::gateway::catalog::Catalog,
    ) -> Result<Vec<ProviderModel>, String> {
        parse_openrouter(body, prices)
    }
}

fn adapter(provider: &str) -> Option<&'static dyn ProviderCatalogAdapter> {
    static OPENROUTER: OpenRouterAdapter = OpenRouterAdapter;
    match provider {
        "openrouter" => Some(&OPENROUTER),
        _ => None,
    }
}

fn cache_key(provider: &str) -> String {
    format!("{CACHE_PREFIX}{provider}")
}

fn positive_price(value: Option<&Value>) -> Option<f64> {
    value
        .and_then(|value| {
            value
                .as_str()
                .and_then(|s| s.parse::<f64>().ok())
                .or_else(|| value.as_f64())
        })
        .filter(|n| n.is_finite() && *n >= 0.0)
        .map(|usd_per_token| usd_per_token * 1_000_000.0)
}

fn strings(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

fn parse_openrouter(
    body: &str,
    prices: &crate::gateway::catalog::Catalog,
) -> Result<Vec<ProviderModel>, String> {
    let root: Value = serde_json::from_str(body).map_err(|e| e.to_string())?;
    let data = root
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| "OpenRouter response has no data array".to_string())?;
    let mut models = Vec::with_capacity(data.len());
    for raw in data {
        let Some(id) = raw.get("id").and_then(Value::as_str) else {
            continue;
        };
        let architecture = raw.get("architecture").unwrap_or(&Value::Null);
        let input_modalities = strings(architecture.get("input_modalities"));
        let output_modalities = strings(architecture.get("output_modalities"));
        // This gateway serves chat/text models; non-text-only models cannot be
        // called through its existing inference API.
        if !input_modalities.iter().any(|m| m == "text")
            || !output_modalities.iter().any(|m| m == "text")
        {
            continue;
        }
        let supported = strings(raw.get("supported_parameters"));
        let pricing = raw.get("pricing").unwrap_or(&Value::Null);
        let price_entry = prices.find("openrouter", id);
        let catalog_entry =
            price_entry.map(|entry: &CatalogEntry| EntryView::new(entry, id.to_string()));
        models.push(ProviderModel {
            id: id.to_string(),
            name: raw
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or(id)
                .to_string(),
            description: raw
                .get("description")
                .and_then(Value::as_str)
                .map(str::to_string),
            context_length: raw.get("context_length").and_then(Value::as_i64),
            supports_tools: supported.iter().any(|p| p == "tools"),
            supports_vision: input_modalities.iter().any(|m| m == "image"),
            supports_reasoning: supported.iter().any(|p| p == "reasoning"),
            prompt_price_per_million: positive_price(pricing.get("prompt")),
            completion_price_per_million: positive_price(pricing.get("completion")),
            input_modalities,
            output_modalities,
            catalog_entry,
        });
    }
    models.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(models)
}

fn priced_model(entry: &CatalogEntry, model: String) -> ProviderModel {
    ProviderModel {
        id: model.clone(),
        name: model.clone(),
        description: None,
        context_length: entry.max_input_tokens,
        input_modalities: if entry.supports_vision {
            vec!["text".into(), "image".into()]
        } else {
            vec!["text".into()]
        },
        output_modalities: vec!["text".into()],
        supports_tools: entry.supports_function_calling,
        supports_vision: entry.supports_vision,
        supports_reasoning: entry.supports_reasoning,
        prompt_price_per_million: Some(entry.pricing.tokens.input as f64 / 1_000_000.0),
        completion_price_per_million: Some(entry.pricing.tokens.output as f64 / 1_000_000.0),
        catalog_entry: Some(EntryView::new(entry, model)),
    }
}

fn static_models(state: &AppState, provider: &str) -> Vec<ProviderModel> {
    state
        .gateway
        .catalog()
        .models_for(provider, "", 100_000)
        .into_iter()
        .map(|(entry, model)| priced_model(entry, model))
        .collect()
}

async fn refresh(state: &AppState, provider: &str) -> AppResult<CachedCatalog> {
    let source = adapter(provider)
        .ok_or_else(|| AppError::NotFound(format!("no live model catalogue for {provider}")))?;
    let response = reqwest::Client::new()
        .get(source.endpoint())
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| AppError::Upstream(format!("could not fetch {provider} models: {e}")))?;
    if !response.status().is_success() {
        return Err(AppError::Upstream(format!(
            "{} answered {}",
            source.endpoint(),
            response.status()
        )));
    }
    let body = response
        .text()
        .await
        .map_err(|e| AppError::Upstream(format!("could not read {provider} models: {e}")))?;
    let models = source
        .parse(&body, &state.gateway.catalog())
        .map_err(|e| AppError::Upstream(format!("invalid {provider} catalogue: {e}")))?;
    if provider == "openrouter" {
        // Discovery remains available even if the response has no usable
        // prices; retain the last valid price overlay on such a failure.
        if let Err(e) = crate::services::catalog::save_openrouter_prices(state, &body).await {
            log::warn!("could not refresh OpenRouter prices: {e}");
        }
    }
    let cached = CachedCatalog {
        models,
        refreshed_at: Some(Utc::now()),
    };
    let json = serde_json::to_string(&cached)
        .map_err(|e| AppError::Internal(format!("could not encode provider catalogue: {e}")))?;
    settings::set(&state.pool, &cache_key(provider), Some(&json)).await?;
    Ok(cached)
}

async fn load(state: &AppState, provider: &str) -> AppResult<(CachedCatalog, &'static str)> {
    let stored = settings::get(&state.pool, &cache_key(provider)).await?;
    let cached = stored
        .as_deref()
        .and_then(|json| serde_json::from_str::<CachedCatalog>(json).ok());
    let Some(source) = adapter(provider) else {
        if crate::gateway::providers::find(provider).is_none() {
            return Err(AppError::NotFound(format!("unknown provider {provider}")));
        }
        return Ok((
            CachedCatalog {
                models: static_models(state, provider),
                refreshed_at: None,
            },
            "price_catalog",
        ));
    };
    if let Some(cached) = cached {
        if cached
            .refreshed_at
            .is_some_and(|at| at + ChronoDuration::hours(CACHE_TTL_HOURS) > Utc::now())
        {
            return Ok((cached, "provider_api"));
        }
        // A stale but useful catalogue remains available during an outage.
        return match refresh(state, source.provider()).await {
            Ok(fresh) => Ok((fresh, "provider_api")),
            Err(_) => Ok((cached, "provider_api")),
        };
    }
    Ok((refresh(state, source.provider()).await?, "provider_api"))
}

fn matches(model: &ProviderModel, filter: &ProviderModelFilter) -> bool {
    if let Some(q) = filter.q.as_deref().filter(|q| !q.trim().is_empty()) {
        let id = model.id.to_lowercase();
        let name = model.name.to_lowercase();
        if !q
            .split_whitespace()
            .map(str::to_lowercase)
            .all(|word| id.contains(&word) || name.contains(&word))
        {
            return false;
        }
    }
    match filter.price.as_deref() {
        Some("free")
            if !model
                .prompt_price_per_million
                .is_some_and(|price| price == 0.0)
                || !model
                    .completion_price_per_million
                    .is_some_and(|price| price == 0.0) =>
        {
            return false;
        }
        Some("paid")
            if !model
                .prompt_price_per_million
                .is_some_and(|price| price > 0.0)
                && !model
                    .completion_price_per_million
                    .is_some_and(|price| price > 0.0) =>
        {
            return false;
        }
        _ => {}
    }
    for (wanted, supports) in [
        (filter.tools, model.supports_tools),
        (filter.vision, model.supports_vision),
        (filter.reasoning, model.supports_reasoning),
    ] {
        if wanted == Some(true) && !supports {
            return false;
        }
    }
    if filter
        .min_context
        .is_some_and(|min| model.context_length.unwrap_or(0) < min)
    {
        return false;
    }
    if filter
        .min_price
        .is_some_and(|min| model.prompt_price_per_million.unwrap_or(0.0) < min)
        || filter
            .max_price
            .is_some_and(|max| model.prompt_price_per_million.unwrap_or(f64::INFINITY) > max)
    {
        return false;
    }
    true
}

pub async fn list(
    state: &AppState,
    provider: &str,
    filter: &ProviderModelFilter,
) -> AppResult<ProviderModelsPage> {
    let (mut catalog, source) = load(state, provider).await?;
    if adapter(provider).is_some() {
        let prices = state.gateway.catalog();
        for model in &mut catalog.models {
            model.catalog_entry = prices
                .find(provider, &model.id)
                .map(|entry| EntryView::new(entry, model.id.clone()));
        }
    }
    let models: Vec<_> = catalog
        .models
        .into_iter()
        .filter(|model| matches(model, filter))
        .collect();
    let total = models.len();
    let page = filter.page.unwrap_or(1).max(1);
    let per_page = filter.per_page.unwrap_or(25).clamp(1, 100);
    let start = page.saturating_sub(1).saturating_mul(per_page).min(total);
    let data = models.into_iter().skip(start).take(per_page).collect();
    Ok(ProviderModelsPage {
        data,
        total,
        page,
        per_page,
        source,
        refreshed_at: catalog.refreshed_at,
    })
}

/// Production-only background refresh. Existing OpenRouter registrations get
/// rates even if an admin never opens the picker after upgrading. The existing
/// six-hour discovery TTL prevents repeated catalogue downloads.
pub fn spawn_price_refresh(state: actix_web::web::Data<AppState>) {
    actix_web::rt::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(300));
        loop {
            interval.tick().await;
            let registered = sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS(SELECT 1 FROM models WHERE provider = 'openrouter')",
            )
            .fetch_one(&state.pool)
            .await;
            match registered {
                Ok(true) => {
                    if let Err(e) = load(&state, "openrouter").await {
                        log::warn!("OpenRouter price refresh failed: {e}");
                    }
                }
                Ok(false) => {}
                Err(e) => log::warn!("could not check OpenRouter registrations: {e}"),
            }
        }
    });
}

pub async fn refresh_provider(state: &AppState, provider: &str) -> AppResult<usize> {
    if crate::gateway::providers::find(provider).is_none() {
        return Err(AppError::NotFound(format!("unknown provider {provider}")));
    }
    Ok(refresh(state, provider).await?.models.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: &str, prompt: Option<f64>, completion: Option<f64>) -> ProviderModel {
        ProviderModel {
            id: id.into(),
            name: id.into(),
            description: None,
            context_length: Some(32_000),
            input_modalities: vec!["text".into()],
            output_modalities: vec!["text".into()],
            supports_tools: true,
            supports_vision: false,
            supports_reasoning: false,
            prompt_price_per_million: prompt,
            completion_price_per_million: completion,
            catalog_entry: None,
        }
    }

    #[test]
    fn parses_unpriced_openrouter_models_and_metadata() {
        let prices = crate::gateway::catalog::Catalog::builtin();
        let models = parse_openrouter(
            r#"{"data":[{"id":"qwen/qwen4-35b-a3b","name":"Qwen4 35B A3B","context_length":65536,"architecture":{"input_modalities":["text","image"],"output_modalities":["text"]},"supported_parameters":["tools","reasoning"],"pricing":{"prompt":"0.00000006","completion":"0.00000036"}}]}"#,
            &prices,
        )
        .unwrap();
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].id, "qwen/qwen4-35b-a3b");
        assert_eq!(models[0].context_length, Some(65_536));
        assert!(models[0].supports_tools && models[0].supports_vision);
        assert_eq!(models[0].prompt_price_per_million, Some(0.06));
        assert!(models[0].catalog_entry.is_none());
    }

    #[test]
    fn filters_and_paginates_provider_models() {
        let all = vec![
            record("free-tools", Some(0.0), Some(0.0)),
            record("paid-tools", Some(1.0), Some(2.0)),
            record("paid-no-tools", Some(3.0), Some(4.0)),
        ];
        let filter = ProviderModelFilter {
            q: None,
            page: Some(1),
            per_page: Some(1),
            price: Some("paid".into()),
            tools: Some(true),
            vision: None,
            reasoning: None,
            min_context: Some(16_000),
            min_price: Some(0.5),
            max_price: Some(2.0),
        };
        let mut matches = all.into_iter().filter(|m| matches(m, &filter));
        assert_eq!(matches.next().unwrap().id, "paid-tools");
        assert!(matches.next().is_none());
    }

    #[test]
    fn free_and_paid_filters_leave_unknown_pricing_unclassified() {
        let free = record("free", Some(0.0), Some(0.0));
        let paid = record("paid", Some(0.1), Some(0.2));
        let unknown = record("unknown", None, None);
        let filter = |price: &str| ProviderModelFilter {
            q: None,
            page: None,
            per_page: None,
            price: Some(price.into()),
            tools: None,
            vision: None,
            reasoning: None,
            min_context: None,
            min_price: None,
            max_price: None,
        };
        assert!(matches(&free, &filter("free")));
        assert!(!matches(&paid, &filter("free")));
        assert!(!matches(&unknown, &filter("free")));
        assert!(matches(&paid, &filter("paid")));
        assert!(!matches(&free, &filter("paid")));
        assert!(!matches(&unknown, &filter("paid")));
    }
}
