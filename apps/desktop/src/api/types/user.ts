import type { AssetRefs, PoolKind } from "./base";
import type { DisplayRecord, ItemKind, ResolvedBannerOccurrence, ResolvedBannerSource } from "./records";

export type RecordOrigin = "game" | "manual" | "edited" | "hidden";
export type PityState = "exact" | "at_least" | "unknown";

export type RecordRow =
  | { kind: "record"; record: DisplayRecord }
  | {
      kind: "no_detail";
      id: string;
      pool_kind: PoolKind;
      pulls: number;
      pull_no_from: number;
      pull_no_to: number;
      banner_occurrence: ResolvedBannerOccurrence;
      banner_source: ResolvedBannerSource;
      time: string | null;
    }
  | {
      kind: "current_pity";
      id: string;
      pool_kind: PoolKind;
      five: number;
      hard_pity: number;
      ten_pull_size: number;
      four: number | null;
    };

type ManualRecord = {
  id: string;
  pool_kind: PoolKind;
  occurrence_id: string | null;
  item_id: string;
  time: string | null;
  pulls: number | null;
  roll_points: number | null;
  count: number | null;
  detail: boolean;
  batch?: string | null;
};

type ManualRecordInput = Omit<ManualRecord, "id"> & { id: string | null };

type CurrentPity = { five: number; four: number | null };

export type UserData = {
  manual: ManualRecord[];
  edits: Record<string, { item_id: string | null; time: string | null }>;
  hidden: string[];
  five_pulls: Record<string, number>;
  current_pity: Partial<Record<PoolKind, CurrentPity>>;
};

export type UserChange =
  | { kind: "put_manual"; record: ManualRecordInput }
  | { kind: "delete_manual"; id: string }
  | { kind: "edit_game"; record_id: string; item_id: string | null; time: string | null; five_pulls: number | null }
  | { kind: "set_hidden"; record_id: string; hidden: boolean }
  | { kind: "set_current_pity"; pool_kind: PoolKind; value: CurrentPity | null }
  | { kind: "batch"; changes: UserChange[] };

export type UserCatalog = {
  today: string;
  opened: string;
  pools: {
    pool_kind: PoolKind;
    hard_pity: number;
    ten_pull_size: number;
    game_from: string | null;
    five_star_items: string[];
    four_star_items: string[];
    three_star_items: string[];
    other_items: string[];
    accepts_roll_points: boolean;
    standard_five: string[];
  }[];
  occurrences: {
    occurrence_id: string;
    pool_kind: PoolKind;
    active_from: string | null;
    active_until: string | null;
    rate_up_5: string[];
    asset_refs: AssetRefs;
  }[];
  items: {
    item_id: string;
    name: string;
    search: string[];
    rarity: number | null;
    item_kind: ItemKind;
    asset_refs: AssetRefs;
  }[];
  user: UserData;
};

export type UserProblem = {
  field: "item" | "time" | "pulls" | "roll_points" | "five" | "four";
  code: "required" | "format" | "range" | "occurrence" | "needs_time";
  min?: number | string;
  max?: number | string;
  occurrences?: string[];
};

export type PityView = { value: number; state: PityState };

export type UserPreview = {
  suggested_occurrence_id?: string;
  problems: UserProblem[];
  ready: boolean;
  pool_kind: PoolKind;
  timeline: { row: RecordRow; role: "focus" | "same" | "five" | "last" | "other"; before: PityView | null }[];
  effects: {
    record_id: string;
    item_id: string;
    item_name: string;
    before: PityView;
    after: PityView;
    from_game: boolean;
  }[];
  current_pity: { before: number; after: number };
  total_pulls: { before: number; after: number };
  warn: boolean;
};

export type UserApplyResult = { undo: UserChange; focus: string | null };

export type ImportSource = { text: string; path: string | null };

export type TableImportRequest = ImportSource & {
  time_shift_hours: number;
  odd_as_new: boolean;
  fixes: Record<string, string>;
};

export type TableImportPreview = {
  total_pulls: UserPreview["total_pulls"] | null;
  rows: {
    line: number;
    item_text: string;
    time_text: string;
    status: "new" | "have" | "check" | "odd" | "skip";
    note: "gift" | "sleep" | "hidden" | "pulls" | "replaces" | null;
    problem: UserProblem | null;
    item_id: string | null;
    suggestions: string[];
    record: ManualRecordInput | null;
  }[];
  counts: { all: number; new: number; have: number; check: number; odd: number; skip: number };
  suggested_shift_hours: number | null;
  changes: UserChange;
};
