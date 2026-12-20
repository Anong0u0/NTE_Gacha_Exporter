import type { AssetRefs, ImportReport, PoolKind, Profile } from "./base";
import type {
  BannerResolutionIssue,
  DisplayRecord,
  RecordFilterOptions,
  RecordList,
} from "./records";
import type { PityState } from "./user";

export type PoolKindSummary = {
  pool_kind: PoolKind;
  label: string;
  total_pulls: number;
  pull_currency: number;
  ten_pull_size: number;
  current_pity: number;
  current_ten_pull_progress?: number | null;
  hard_pity: number;
  average_5star_pity?: number | null;
  average_4star_pity?: number | null;
  fork_observed_25_75_win_rate?: number | null;
  latest_5star?: Pick<DisplayRecord, "item_name" | "count"> | null;
  latest_5star_any?: Pick<DisplayRecord, "item_name" | "count"> | null;
};

export type BannerSummary = {
  occurrence_id: string;
  source_id: string;
  pool_kind: PoolKind;
  banner_type?: string | null;
  resolution_issue?: BannerResolutionIssue | null;
  title: string;
  version?: string | null;
  asset_refs: AssetRefs;
};

export type PullRarityBucketKey =
  | "five_up"
  | "five_non_up"
  | "five_character"
  | "five_item"
  | "four_character"
  | "four_hit"
  | "four_item"
  | "three"
  | "no_detail"
  | "unknown";

type PullRarityBucket = {
  key: PullRarityBucketKey;
  rarity?: number | null;
  count: number;
  percent: number;
};

export type ItemRank = {
  item_id: string;
  item_name: string;
  item_asset_refs: AssetRefs;
  rarity?: number | null;
  reward_count: number;
  count: number;
};

export type DashboardOverview = {
  profile: Profile;
  last_run?: ImportReport | null;
  total_records: number;
  pool_kinds: PoolKindSummary[];
  banner_occurrences: BannerSummary[];
};

export type FiveStarRecord = {
  record: Pick<DisplayRecord,
    "record_id" | "source_order" | "time" | "pool_kind" | "pool_id" |
    "item_id" | "item_name" | "item_asset_refs" | "rarity" | "count"
  >;
  pity_state: PityState;
};

type FiveStarWallGroup = {
  hits: number[];
  distance: number;
  state: PityState;
  split?: { current: number; other: number };
};

type FiveStarWallMode = {
  actual: FiveStarWallGroup[];
  cost: FiveStarWallGroup[] | null;
};

export type PoolKindDetail = {
  summary: PoolKindSummary;
  five_star_wall_history: FiveStarRecord[];
  five_star_wall: { all: FiveStarWallMode; focused: FiveStarWallMode };
};

export type DashboardSelection =
  | { kind: "pool_kind"; pool_kind: PoolKind }
  | { kind: "banner_occurrence"; pool_kind: PoolKind; occurrence_id: string };

export type DashboardSelectionDetail = PoolKindDetail & {
  pull_rarity_distribution: PullRarityBucket[];
  item_ranking: ItemRank[];
};

export type ProfileAnalysisView = {
  overview: DashboardOverview;
  selected_detail: DashboardSelectionDetail;
  record_filter_options: RecordFilterOptions;
  record_page: RecordList;
};
