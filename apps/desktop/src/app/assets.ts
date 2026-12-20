import { api, type AssetRefs, type AssetResolver, type BannerSummary, type DisplayRecord, type ItemRank } from "../api";

const itemKeys = ["portrait", "icon", "head_icon"];
const bannerKeys = ["image", "background", "banner", "icon"];
const forkKeys = ["image"];

export function createAssetTools() {
  let resolve: AssetResolver = () => undefined;

  async function loadAssets() {
    resolve = await api.loadAssetResolver();
  }

  function assetUrl(value: unknown, kind: string, decode: boolean) {
    if (typeof value === "string") return resolve(value, kind, decode);
    if (Array.isArray(value)) {
      for (const ref of value) {
        const url = typeof ref === "string" && resolve(ref, kind, decode);
        if (url) return url;
      }
    }
  }

  function firstAssetUrl(refs: AssetRefs | undefined, preferred: string[], decode: boolean) {
    if (!refs) return "";
    for (const key of preferred) {
      const url = assetUrl(refs[key], key, decode);
      if (url) return url;
    }
    for (const key of Object.keys(refs)) {
      if (preferred.includes(key)) continue;
      const url = assetUrl(refs[key], key, decode);
      if (url) return url;
    }
    return "";
  }

  function itemVisualUrl(item?: Pick<ItemRank, "item_asset_refs"> | null, decode = false) {
    return firstAssetUrl(item?.item_asset_refs, itemKeys, decode);
  }

  function bannerVisualUrl(banner?: BannerSummary | DisplayRecord["banner_source"] | null, decode = false) {
    const fork = banner?.banner_type === "fork" || banner?.pool_kind === "fork_lottery";
    return firstAssetUrl(banner?.asset_refs, fork ? forkKeys : bannerKeys, decode);
  }

  return {
    itemVisualUrl,
    bannerVisualUrl,
    hasItemVisual: (item?: ItemRank | null) => Boolean(itemVisualUrl(item)),
    hasBannerVisual: (banner?: BannerSummary | DisplayRecord["banner_source"] | null) => Boolean(bannerVisualUrl(banner)),
    loadAssets,
  };
}
