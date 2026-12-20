<script setup lang="ts">
import { Crown, Gem, ListOrdered, Target, Ticket, TrendingDown, TrendingUp, X, Zap } from "lucide-vue-next";
import { computed, type Component } from "vue";
import { useAppContext } from "../app/context";
import RarityChart from "./RarityChart.vue";
import DashboardSummaryMetric from "./DashboardSummaryMetric.vue";
import FiveStarWall from "./FiveStarWall.vue";

const app = useAppContext();

type SummaryMetricTone = "default" | "rarity-5" | "rarity-4" | "currency";

type SummaryMetricCard = {
  key: string;
  title: string;
  value: string | number;
  icon: Component;
  tone?: SummaryMetricTone;
  progressWidth?: string;
  className: string;
};

const summaryMetricCards = computed<SummaryMetricCard[]>(() => {
  const summary = app.selectedSummary;
  const cards: SummaryMetricCard[] = [
    {
      key: "five-pity",
      title: app.t("dashboard.selected5Pity"),
      value: `${summary?.current_pity ?? 0}/${summary?.hard_pity ?? 0}`,
      icon: Crown,
      tone: "rarity-5",
      progressWidth: summaryProgressWidth(summary?.current_pity, summary?.hard_pity),
      className: "summary-metric-card--five-pity",
    },
    {
      key: "four-progress",
      title: app.summaryProgressLabel(summary),
      value: summary?.current_ten_pull_progress == null ? "-" : app.formatPityRatio(summary.current_ten_pull_progress, summary.ten_pull_size),
      icon: Zap,
      tone: "rarity-4",
      progressWidth: summaryProgressWidth(summary?.current_ten_pull_progress, summary?.ten_pull_size),
      className: "summary-metric-card--four-progress",
    },
    {
      key: "total-pulls",
      title: app.t("dashboard.totalPulls"),
      value: summary?.total_pulls ?? 0,
      icon: Ticket,
      className: "summary-metric-card--total-pulls",
    },
    {
      key: "currency",
      title: app.t("dashboard.convertedCurrency"),
      value: (summary?.pull_currency ?? 0).toLocaleString(),
      icon: Gem,
      tone: "currency",
      className: "summary-metric-card--currency",
    },
    {
      key: "avg-five-pity",
      title: app.t("dashboard.avg5Pity"),
      value: app.numberOrDash(summary?.average_5star_pity),
      icon: TrendingUp,
      className: "summary-metric-card--avg-five-pity",
    },
    {
      key: "avg-four-pity",
      title: app.t("dashboard.avg4Pity"),
      value: app.numberOrDash(summary?.average_4star_pity),
      icon: TrendingDown,
      className: "summary-metric-card--avg-four-pity",
    },
  ];

  if (summary?.pool_kind === "fork_lottery") {
    cards.push({
      key: "fork-win-rate",
      title: app.t("dashboard.forkWinRate"),
      value: app.forkWinRate(summary),
      icon: Target,
      className: "summary-metric-card--fork-win-rate",
    });
  }

  return cards;
});
const summaryMetricColumns = computed(() => ({
  pity: summaryMetricCards.value.slice(0, 2),
  detail: summaryMetricCards.value.slice(2),
}));

function summaryProgressWidth(current?: number | null, max?: number | null) {
  const total = max ?? 0;
  if (total <= 0) return "0%";
  return `${Math.min(100, Math.max(0, ((current ?? 0) / total) * 100))}%`;
}
</script>

<template>
      <section class="view-stack dashboard-workbench" data-agent-id="view-dashboard">
        <section class="pool-strip">
          <button
            v-for="pool in app.allPoolSummaries"
            :key="pool.pool_kind"
            v-memo="[pool, app.uiLocale, app.isSelectedDashboardPool(pool.pool_kind)]"
            :class="{ active: app.isSelectedDashboardPool(pool.pool_kind) }"
            type="button"
            :data-pool-kind="pool.pool_kind"
            :data-current-pity="pool.current_pity"
            :data-hard-pity="pool.hard_pity"
            :data-current-ten-pull-progress="pool.current_ten_pull_progress ?? ''"
            :aria-pressed="app.isSelectedDashboardPool(pool.pool_kind)"
            @pointerdown.left="app.prepareDashboardSelection(pool.pool_kind)"
            @keydown.space="app.prepareDashboardSelection(pool.pool_kind)"
            @click="app.selectDashboardScope(pool.pool_kind)"
          >
            <span class="pool-main">
              <strong>{{ pool.label }}</strong>
              <small>{{ app.kindLabels[pool.pool_kind] }} · {{ app.t("dashboard.pulls", { count: pool.total_pulls }) }}</small>
            </span>
            <span class="pool-pity-stack">
              <span class="pool-pity-line rarity-5">
                <span>5★</span>
                <strong>{{ app.formatPityRatio(pool.current_pity, pool.hard_pity) }}</strong>
              </span>
              <span class="pool-pity-line rarity-4">
                <span>4★</span>
                <strong>{{ app.formatPityRatio(pool.current_ten_pull_progress, pool.ten_pull_size) }}</strong>
              </span>
            </span>
            <span class="pool-latest">{{ app.t("dashboard.latest5") }} · {{ app.latestFiveStarNameForPool(pool) }}</span>
          </button>
        </section>

        <section v-if="app.showDashboardBannerRail" class="banner-thumb-rail" data-agent-id="dashboard-banner-rail">
          <button
            class="banner-rail-all"
            type="button"
            :class="{ active: app.isDashboardPoolScope }"
            :aria-pressed="app.isDashboardPoolScope"
            :title="app.t('common.all')"
            :aria-label="app.t('common.all')"
            @pointerdown.left="app.prepareDashboardSelection(app.selectedPoolKind)"
            @keydown.space="app.prepareDashboardSelection(app.selectedPoolKind)"
            @click="app.selectDashboardScope(app.selectedPoolKind)"
          >
            <span>{{ app.t("common.all") }}</span>
          </button>
          <button
            v-for="banner in app.selectedPoolBannerSummaries"
            :key="banner.occurrence_id"
            v-memo="[banner, app.uiLocale, app.isSelectedDashboardBanner(banner.occurrence_id)]"
            :class="{ active: app.isSelectedDashboardBanner(banner.occurrence_id), 'is-fork-banner': banner.banner_type === 'fork' || banner.pool_kind === 'fork_lottery' }"
            type="button"
            :title="[app.bannerTitle(banner), app.bannerMeta(banner)].filter(Boolean).join(' · ')"
            :aria-label="[app.bannerTitle(banner), app.bannerMeta(banner)].filter(Boolean).join(' · ')"
            :aria-pressed="app.isSelectedDashboardBanner(banner.occurrence_id)"
            @pointerdown.left="app.prepareDashboardSelection(banner)"
            @keydown.space="app.prepareDashboardSelection(banner)"
            @click="app.selectDashboardScope(banner)"
          >
            <span v-if="app.hasBannerVisual(banner)" class="rail-thumb">
              <img :src="app.bannerVisualUrl(banner)" alt="" />
            </span>
            <span v-else class="rail-thumb empty">
              <span>{{ app.bannerTitle(banner) }}</span>
            </span>
            <small v-if="app.bannerMeta(banner)" class="rail-meta">{{ app.bannerMeta(banner) }}</small>
          </button>
        </section>

        <FiveStarWall />

        <section class="panel selected-detail-panel" data-agent-id="dashboard-selected-detail">
          <div class="panel-head">
            <div>
              <h2>{{ app.selectedDetailTitle }}</h2>
            </div>
            <button
              v-if="app.hasItemRankingRows"
              type="button"
              class="ranking-details ghost"
              @click="app.openRankingDialog"
            >
              <ListOrdered :size="16" />
              <span>{{ app.t("dashboard.itemRanking") }}</span>
            </button>
          </div>
          <div class="selected-detail-body">
            <div class="detail-analysis">
              <div class="detail-analysis-head">
                <span class="eyebrow">{{ app.t("dashboard.rarity") }}</span>
                <strong>{{ app.t("dashboard.distribution") }}</strong>
              </div>
              <div class="rarity-distribution">
                <div class="chart rarity-pie">
                  <RarityChart :slices="app.detail ? app.selectedRarityShares : null" />
                </div>
                <div class="rarity-share-list">
                  <div
                    v-for="bucket in app.selectedRarityShares"
                    :key="bucket.key"
                    class="rarity-share-row"
                    :class="bucket.className"
                  >
                    <span class="rarity-dot" aria-hidden="true"></span>
                    <span>{{ bucket.label }}</span>
                    <strong>{{ bucket.count }} <span>[{{ bucket.percentText }}]</span></strong>
                  </div>
                </div>
              </div>
            </div>
            <div class="selected-summary-grid">
              <div class="summary-metric-grid">
                <div class="summary-metric-column summary-metric-column--pity">
                  <DashboardSummaryMetric
                    v-for="card in summaryMetricColumns.pity"
                    :key="card.key"
                    :class="card.className"
                    :icon="card.icon"
                    :title="card.title"
                    :value="card.value"
                    :tone="card.tone"
                    :progress-width="card.progressWidth"
                  />
                </div>
                <div class="summary-metric-column summary-metric-column--detail">
                  <DashboardSummaryMetric
                    v-for="card in summaryMetricColumns.detail"
                    :key="card.key"
                    :class="card.className"
                    :icon="card.icon"
                    :title="card.title"
                    :value="card.value"
                    :tone="card.tone"
                    :progress-width="card.progressWidth"
                  />
                </div>
              </div>
            </div>
          </div>
        </section>
        <div v-if="app.rankingDialogOpen" class="ranking-dialog-backdrop" @click.self="app.closeRankingDialog">
          <section class="ranking-dialog" role="dialog" aria-modal="true" :aria-label="app.rankingDialogTitle">
            <div class="ranking-dialog-head">
              <div>
                <h2>{{ app.rankingDialogTitle }}</h2>
              </div>
              <div class="ranking-rarity-toggle" role="group" :aria-label="app.t('dashboard.rankingRarityFilter')">
                <button
                  v-for="option in app.rankingRarityOptions"
                  :key="option.rarity"
                  type="button"
                  :class="[option.className, { active: option.active }]"
                  :aria-pressed="option.active"
                  @click="app.toggleRankingRarity(option.rarity)"
                >
                  {{ option.label }}
                </button>
              </div>
              <button type="button" :title="app.t('common.close')" :aria-label="app.t('common.close')" @click="app.closeRankingDialog">
                <X :size="17" />
              </button>
            </div>
            <div class="ranking-share-list">
              <div v-if="!app.itemRankingShares.length" class="ranking-empty">{{ app.t("dashboard.noRankingRarityItems") }}</div>
              <div v-for="item in app.itemRankingShares" :key="`${item.item_id}:${item.reward_count}`" class="ranking-share-row" :class="app.recordRarityClass(item)">
                <span v-if="app.hasItemVisual(item)" class="ranking-item-thumb">
                  <img :src="app.itemVisualUrl(item)" alt="" />
                </span>
                <span v-else class="ranking-item-thumb empty">{{ item.item_name.slice(0, 1) }}</span>
                <span class="ranking-name">{{ app.formatQuantityName(item.item_name, item.reward_count) }}</span>
                <strong>{{ item.count }}</strong>
                <span>{{ app.percent(item.share) }}</span>
                <span class="ranking-share-bar" aria-hidden="true">
                  <span :style="{ width: item.shareWidth }"></span>
                </span>
              </div>
            </div>
          </section>
        </div>
      </section>
</template>
