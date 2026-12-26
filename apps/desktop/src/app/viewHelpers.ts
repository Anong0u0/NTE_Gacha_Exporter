import type { DisplayRecord, ForkResultMark, ImportReport, PityBadge, PityView, RecordOrigin, ResolvedBannerOccurrence, RollBucket } from "../api";
import type { I18nKey } from "./i18n";

type Translator = (key: I18nKey, params?: Record<string, string | number | boolean | null | undefined>) => string;
type BannerLike = {
  source_id?: string | null;
  pool_kind?: string | null;
  banner_type?: string | null;
  resolution_issue?: string | null;
  title?: string | null;
  version?: string | null;
  active_from?: string | null;
  active_until?: string | null;
};

export function countParts(t: Translator, counts: [I18nKey, number][]) {
  return counts.filter(([, count]) => count > 0).map(([key, count]) => ` · ${t(key)} ${count}`).join("");
}

export function manualSummary(t: Translator, report: ImportReport) {
  return countParts(t, [
    ["import.manualAmbiguous", report.manual_ambiguous],
    ["import.manualMatched", report.manual_matched],
    ["import.manualKept", report.manual_kept],
  ]);
}

export function saveWarning(t: Translator, warnings?: string[]) {
  return warnings?.length ? ` · ${t("status.savedWithWarnings", { details: warnings.join(", ") })}` : "";
}

export function percent(value?: number | null) {
  if (value === null || value === undefined) return "-";
  return `${(value * 100).toFixed(1)}%`;
}

export function numberOrDash(value?: number | null) {
  return value === null || value === undefined ? "-" : value.toFixed(1);
}

export function formatTime(value?: string | null) {
  return value?.replace("T", " ").replace("Z", "") ?? "-";
}

export function periodDays(occurrence?: Pick<ResolvedBannerOccurrence, "active_from" | "active_until"> | null) {
  const from = occurrence?.active_from?.slice(0, 10) ?? "";
  const until = occurrence?.active_until?.slice(0, 10) ?? "";
  return from || until ? { from, until } : null;
}

export function formatOrigin(value: RecordOrigin, t: Translator) {
  if (value === "game") return t("records.originGame");
  if (value === "manual") return t("records.originManual");
  if (value === "edited") return t("records.originEdited");
  return t("records.originHidden");
}

export function formatQuantityName(name: string, count?: number | null) {
  const quantity = count ?? 1;
  return Number.isFinite(quantity) && quantity > 1 ? `${name} x${quantity}` : name;
}

export function formatResult(value: string, t: Translator) {
  if (value === "up") return "UP";
  if (value === "not_applicable") return t("format.notApplicable");
  if (value === "unknown") return t("common.unknown");
  if (value === "off_rate") return t("format.offRate");
  return "";
}

export function formatRecordResultBadge(value: string, t: Translator) {
  if (value === "unknown") return "";
  if (value === "not_applicable") return t("records.nonUpFiveStar");
  return formatResult(value, t);
}

export function primaryRecordBadge(record: DisplayRecord, t: Translator) {
  const forkBadge = forkHitBadge(record);
  if (forkBadge) return forkBadge;
  if (
    record.pool_kind === "monopoly_standard" &&
    record.item_kind === "character" &&
    record.rarity === 5 &&
    record.derived.rate_up_result === "up"
  ) return "";
  return formatRecordResultBadge(record.derived.rate_up_result, t);
}

export function isHitBadgeLabel(value: string) {
  return value === "W" || value === "G" || value === "L";
}

export function formatRollBucket(value: RollBucket, t: Translator) {
  if (value === "gift") return t("records.rollGift");
  if (value === "sleep") return t("records.rollSleep");
  if (value === "not_applicable") return t("records.rollNotApplicable");
  if (["1", "2", "3", "4", "5", "6"].includes(value)) return value;
  return "";
}

export function bannerTitle(banner: BannerLike | null | undefined, t: Translator) {
  if (isSyntheticLimitedBanner(banner)) return t("banner.unmappedLimited");
  const title = banner?.title?.trim() || banner?.source_id?.trim() || "";
  return (isForkBanner(banner) ? stripForkPrefix(title) : title) || t("banner.unknown");
}

export function bannerMeta(banner?: BannerLike | null) {
  return banner?.version ?? "";
}

function isSyntheticLimitedBanner(banner?: BannerLike | null) {
  return Boolean(
    banner?.resolution_issue &&
      banner.pool_kind === "monopoly_limited",
  );
}

function isForkBanner(banner?: BannerLike | null) {
  return Boolean(
    banner?.banner_type === "fork" ||
      banner?.pool_kind === "fork_lottery" ||
      banner?.source_id?.startsWith("ForkLottery_"),
  );
}

function stripForkPrefix(value: string) {
  return value.startsWith("ForkLottery_") ? value.slice("ForkLottery_".length) : value;
}

export function formatBannerWindow(start: string | null | undefined, end: string | null | undefined, t: Translator) {
  if (!start && !end) return t("format.windowUnknown");
  return `${start ?? t("common.unknown").toLowerCase()} -> ${end ?? t("format.ongoing")}`;
}

export function formatPullNo(record: DisplayRecord) {
  return record.derived.pull_no_in_banner_occurrence
    ?? record.derived.pull_no_in_banner_source
    ?? record.derived.pull_no_in_pool_kind
    ?? "-";
}

export function formatPoolKindPullNo(record: DisplayRecord) {
  return record.derived.pull_no_in_pool_kind ?? "-";
}

export function forkHitBadge(record: DisplayRecord) {
  if (record.fork_result_mark === "win") return "W";
  if (record.fork_result_mark === "guaranteed") return "G";
  if (record.fork_result_mark === "lose") return "L";
  return "";
}

export function formatForkResultMark(value: ForkResultMark, t: Translator) {
  if (value === "win") return t("records.forkResultWin");
  if (value === "guaranteed") return t("records.forkResultGuaranteed");
  if (value === "lose") return t("records.forkResultLose");
  return "";
}

export function forkWinRate(summary?: { fork_observed_25_75_win_rate?: number | null } | null) {
  return percent(summary?.fork_observed_25_75_win_rate);
}

export function pityView({ derived }: DisplayRecord): PityView {
  return { value: derived.pity_5_after, state: derived.pity_5_state };
}

export function pityLabel({ value, state }: PityView) {
  if (state === "unknown") return "?";
  return state === "at_least" ? `${value}+` : String(value);
}

export function formatPity(record: DisplayRecord) {
  return record.derived.counts_as_pull ? pityLabel(pityView(record)) : "-";
}

export function formatTenPullProgress(record: DisplayRecord) {
  const progress = record.derived.ten_pull_progress_before;
  return progress == null ? "-" : String(progress);
}

export function formatPityBadge(record: DisplayRecord, t: Translator) {
  const badge = record.derived.pity_badge;
  if (!badge) return "";
  return formatPityBadgeValue(badge, t);
}

export function formatRolls(record: DisplayRecord) {
  if (record.pool_kind === "fork_lottery") return "-";
  return record.roll_label ?? record.roll_points ?? "-";
}

export function formatPityBadgeValue(value: PityBadge, t: Translator) {
  if (value === "fork_up_guarantee") return t("records.pityBadgeForkUpGuarantee");
  if (value === "fork_5star_guarantee") return t("records.pityBadgeForkFiveStarGuarantee");
  if (value === "fork_4star_guarantee") return t("records.pityBadgeForkFourStarGuarantee");
  return "";
}

export function formatCaptureState(value: string | null | undefined, t: Translator) {
  if (!value) return "-";
  if (value === "starting") return t("capture.stateStarting");
  if (value === "running") return t("capture.stateRunning");
  if (value === "stopping") return t("capture.stateStopping");
  if (value === "completed") return t("capture.stateCompleted");
  if (value === "partial") return t("capture.statePartial");
  if (value === "failed") return t("capture.stateFailed");
  if (value === "cancelled") return t("capture.stateCancelled");
  return "";
}

export function formatCaptureMode(value: string | null | undefined, t: Translator) {
  if (value === "live_only") return t("capture.liveOnly");
  if (value === "auto_page_full") return t("capture.fullUpdate");
  if (value === "auto_page_incremental") return t("capture.autoPage");
  return "";
}

export function captureRecordName(record: Record<string, unknown>) {
  return String(record.item_name ?? record.item_id ?? "-");
}

export function captureRecordMeta(record: Record<string, unknown>) {
  return String(record.pool_name ?? record.pool_id ?? record.record_type ?? "-");
}

export function formatError(error: unknown, t: Translator) {
  if (typeof error === "object" && error !== null && "message" in error) {
    const apiError = error as { code?: string; message?: string };
    if (apiError.code === "invalid_profile_name") return t("profile.nameInvalid");
    if (apiError.code === "profile_already_exists") return t("profile.nameTaken");
    return apiError.code ? `${apiError.code}: ${apiError.message ?? ""}` : (apiError.message ?? String(error));
  }
  return error instanceof Error ? error.message : String(error);
}
