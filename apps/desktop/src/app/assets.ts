import type { ComputedRef, Ref } from "vue";
import { api, type AssetResolveRequest, type BannerSummary, type DashboardSelectionDetail, type DisplayRecord, type ItemRank, type RecordRow } from "../api";

type AssetRefEntry = { key: string; kind: string; value: unknown };

type AssetToolsOptions = {
  assetUrlCache: Ref<Record<string, string>>;
  bannerSummaries: ComputedRef<BannerSummary[]>;
  recordRows: Ref<RecordRow[]>;
  detail: Ref<DashboardSelectionDetail | null>;
  errorText: Ref<string>;
  formatError(error: unknown): string;
};

export function createAssetTools(options: AssetToolsOptions) {
  const { assetUrlCache, bannerSummaries, recordRows, detail, errorText, formatError } = options;

  function assetRefEntries(assetRefs?: Record<string, unknown> | null, preferredKeys: string[] = []): AssetRefEntry[] {
    if (!assetRefs) return [];
    const all = Object.entries(assetRefs);
    const preferred = preferredKeys
      .map((key) => all.find(([candidate]) => candidate === key))
      .filter((entry): entry is [string, unknown] => Boolean(entry));
    const rest = all.filter(([key]) => !preferredKeys.includes(key));
    return [...preferred, ...rest].flatMap(([key, value]) => {
      if (Array.isArray(value)) return value.map((item, index) => ({ key: `${key}[${index}]`, kind: key, value: item }));
      return [{ key, kind: key, value }];
    });
  }

  function assetCacheKey(assetRef: string, kind?: string | null) {
    return `${kind ?? ""}\0${assetRef}`;
  }

  function cachedAssetUrl(assetRef: string, kind?: string | null) {
    return assetUrlCache.value[assetCacheKey(assetRef, kind)] ?? assetUrlCache.value[assetCacheKey(assetRef, null)];
  }

  function firstAssetUrl(assetRefs?: Record<string, unknown> | null, preferredKeys: string[] = []) {
    for (const entry of assetRefEntries(assetRefs, preferredKeys)) {
      if (typeof entry.value !== "string") continue;
      const url = cachedAssetUrl(entry.value, entry.kind);
      if (url) return url;
    }
    return "";
  }

  function itemVisualUrl(item?: Pick<DisplayRecord, "item_asset_refs"> | Pick<ItemRank, "item_asset_refs"> | null) {
    return item ? firstAssetUrl(item.item_asset_refs, ["portrait", "icon", "head_icon"]) : "";
  }

  function isForkBanner(banner?: BannerSummary | DisplayRecord["banner_source"] | null) {
    return banner?.banner_type === "fork" || banner?.pool_kind === "fork_lottery";
  }

  function bannerVisualUrl(banner?: BannerSummary | DisplayRecord["banner_source"] | null) {
    if (isForkBanner(banner)) return firstAssetUrl(banner?.asset_refs, ["image"]);
    return firstAssetUrl(banner?.asset_refs, ["image", "background", "banner", "icon"]);
  }

  function hasRecordVisual(record?: DisplayRecord | null) {
    return Boolean(itemVisualUrl(record));
  }

  function hasItemVisual(item?: Pick<ItemRank, "item_asset_refs"> | null) {
    return Boolean(itemVisualUrl(item));
  }

  function hasBannerVisual(banner?: BannerSummary | DisplayRecord["banner_source"] | null) {
    return Boolean(bannerVisualUrl(banner));
  }

  function collectAssetRequestsFromRefs(assetRefs?: Record<string, unknown> | null) {
    return assetRefEntries(assetRefs).flatMap((entry): AssetResolveRequest[] =>
      typeof entry.value === "string" ? [{ asset_ref: entry.value, kind: entry.kind }] : [],
    );
  }

  function collectRecordAssetRequests(record: DisplayRecord) {
    return [
      ...collectAssetRequestsFromRefs(record.item_asset_refs),
      ...collectAssetRequestsFromRefs(record.secondary_item_asset_refs),
      ...collectAssetRequestsFromRefs(record.banner_source.asset_refs),
    ];
  }

  function collectVisibleAssetRequests() {
    const requests: AssetResolveRequest[] = [];
    for (const banner of bannerSummaries.value) requests.push(...collectAssetRequestsFromRefs(banner.asset_refs));
    for (const row of recordRows.value) {
      if (row.kind === "record") requests.push(...collectRecordAssetRequests(row.record));
      if (row.kind === "no_detail") requests.push(...collectAssetRequestsFromRefs(row.banner_source.asset_refs));
    }
    for (const hit of detail.value?.five_star_history ?? []) requests.push(...collectRecordAssetRequests(hit.record));
    for (const hit of detail.value?.five_star_wall_history ?? []) requests.push(...collectRecordAssetRequests(hit.record));
    for (const item of detail.value?.item_ranking ?? []) requests.push(...collectAssetRequestsFromRefs(item.item_asset_refs));
    return requests;
  }

  async function resolveRequests(requests: AssetResolveRequest[]) {
    const seen = new Set<string>();
    const missing = requests.filter((request) => {
      const key = assetCacheKey(request.asset_ref, request.kind);
      if (seen.has(key) || assetUrlCache.value[key]) return false;
      seen.add(key);
      return true;
    });
    if (!missing.length) return;
    try {
      const resolved = await api.assetsResolveRefs(missing);
      const next = { ...assetUrlCache.value };
      for (const item of resolved) {
        if (item.url) next[assetCacheKey(item.asset_ref, item.kind)] = item.url;
      }
      assetUrlCache.value = next;
    } catch (error) {
      if (!errorText.value) errorText.value = formatError(error);
    }
  }

  function resolveVisibleAssets() {
    return resolveRequests(collectVisibleAssetRequests());
  }

  function resolveAssetRefs(assetRefsList: Array<Record<string, unknown> | null | undefined>) {
    return resolveRequests(assetRefsList.flatMap((assetRefs) => collectAssetRequestsFromRefs(assetRefs)));
  }

  return {
    itemVisualUrl,
    bannerVisualUrl,
    hasRecordVisual,
    hasItemVisual,
    hasBannerVisual,
    resolveVisibleAssets,
    resolveAssetRefs,
  };
}
