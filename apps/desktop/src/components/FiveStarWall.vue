<script setup lang="ts">
import { Calculator, ChevronDown, ChevronUp, Eye, EyeOff, Hash, ListFilter } from "lucide-vue-next";
import { computed, onBeforeUnmount, onMounted, ref, shallowRef, useTemplateRef, watch } from "vue";
import { useAppContext } from "../app/context";
import FiveWallItem from "./FiveWallItem.vue";

const app = useAppContext();
const fiveWallGrid = useTemplateRef<HTMLElement>("fiveWallGrid");
const groups = computed(() => app.displayedLatestFiveStarGroups);
const multipleHits = computed(() => groups.value.filter((group) => group.hits.length > 1));
const firstRowCount = ref(Infinity);
const fiveWallOverflowsOneRow = computed(() => {
  const last = groups.value.at(-1);
  return !!last && last.offset + last.hits.length > firstRowCount.value;
});
const fiveWallRowHeight = ref(84);
const fiveWallFrameLayouts = shallowRef<FiveWallFrameLayout[]>([]);
const fiveWallGridSize = shallowRef({ width: 0, height: 0 });
let fiveWallResizeObserver: ResizeObserver | null = null;

const fiveWallFrameOffset = 4;
const fiveWallRowTolerance = 1;
const fiveWallGroupPalette = ["#4E79A7", "#F28E2B", "#59A14F", "#B07AA1", "#E15759", "#76B7B2"] as const;

type FiveWallFrameSegment = {
  left: number;
  top: number;
  right: number;
  bottom: number;
};

type FiveWallFrameLayout = {
  key: string;
  segments: FiveWallFrameSegment[];
  paletteIndex: number;
  hitCount: number;
  displayDistance: number;
  pityText: string;
  pityClass: string;
  distanceMode: string;
  recordIds: string;
  label: string;
  distanceLabel: string;
  currentBannerPulls: number | null;
  otherBannerPulls: number | null;
  crossesRows: boolean;
  crossesFirstRow: boolean;
};

const fiveWallShellClasses = computed(() => ({
  "is-collapsible": fiveWallOverflowsOneRow.value,
  "is-collapsed": fiveWallOverflowsOneRow.value && !app.fiveWallExpanded,
  "is-expanded": fiveWallOverflowsOneRow.value && app.fiveWallExpanded,
}));
const fiveWallShellStyle = computed<Record<string, string>>(() => ({
  "--five-wall-row-height": `${fiveWallRowHeight.value}px`,
}));

function updateFiveWallLayout() {
  const grid = fiveWallGrid.value;
  if (!grid) return;
  const items = grid.querySelectorAll<HTMLElement>(".five-wall-item");
  if (!items.length) {
    fiveWallFrameLayouts.value = [];
    return;
  }

  // auto-fill resolves to one track per column, even when the last row is incomplete.
  firstRowCount.value = getComputedStyle(grid).gridTemplateColumns.split(" ").length;

  // Only multi-hit frames need the other tile rectangles.
  const first = items[0].getBoundingClientRect();
  fiveWallRowHeight.value = roundFiveWallCoordinate(first.height);
  if (!multipleHits.value.length) return;

  const gridRect = grid.getBoundingClientRect();
  const gridWidth = roundFiveWallCoordinate(gridRect.width);
  const gridHeight = roundFiveWallCoordinate(gridRect.height);
  const firstTop = roundFiveWallCoordinate(first.top - gridRect.top);
  fiveWallGridSize.value = { width: gridWidth, height: gridHeight };
  fiveWallFrameLayouts.value = multipleHits.value.map((group, paletteOrder) => {
    const groupBoxes = group.hits.map((_, index) => {
      const rect = items[group.offset + index].getBoundingClientRect();
      return {
        left: roundFiveWallCoordinate(rect.left - gridRect.left),
        top: roundFiveWallCoordinate(rect.top - gridRect.top),
        right: roundFiveWallCoordinate(rect.right - gridRect.left),
        bottom: roundFiveWallCoordinate(rect.bottom - gridRect.top),
      };
    });
    const segments = buildFiveWallFrameSegments(groupBoxes, gridWidth, gridHeight);

    return {
      key: group.key,
      segments,
      paletteIndex: paletteOrder % fiveWallGroupPalette.length,
      hitCount: group.hits.length,
      displayDistance: group.displayDistance,
      pityText: app.fiveWallPityText(group),
      pityClass: app.fiveWallPityClass(group, app.selectedPoolKind),
      distanceMode: group.distanceMode,
      recordIds: group.recordIds,
      label: app.fiveWallGroupItemLabel(group),
      distanceLabel: app.fiveWallDistanceLabel(group),
      currentBannerPulls: group.currentBannerPulls,
      otherBannerPulls: group.otherBannerPulls,
      crossesRows: segments.length > 1,
      crossesFirstRow:
        groupBoxes.some((box) => Math.abs(box.top - firstTop) <= fiveWallRowTolerance) &&
        groupBoxes.some((box) => box.top > firstTop + fiveWallRowTolerance),
    };
  });
}

function buildFiveWallFrameSegments(
  boxes: FiveWallFrameSegment[],
  gridWidth: number,
  gridHeight: number,
): FiveWallFrameSegment[] {
  const rows: FiveWallFrameSegment[] = [];

  for (const box of boxes) {
    const row = rows.at(-1);
    if (row && Math.abs(box.top - (row.top + fiveWallFrameOffset)) <= fiveWallRowTolerance) {
      row.right = box.right + fiveWallFrameOffset;
      row.bottom = Math.max(row.bottom, box.bottom + fiveWallFrameOffset);
      continue;
    }
    rows.push({
      left: box.left - fiveWallFrameOffset,
      top: box.top - fiveWallFrameOffset,
      right: box.right + fiveWallFrameOffset,
      bottom: box.bottom + fiveWallFrameOffset,
    });
  }

  return rows.map((row) => ({
    left: clampFiveWallFrame(row.left, gridWidth),
    top: clampFiveWallFrame(row.top, gridHeight),
    right: clampFiveWallFrame(row.right, gridWidth),
    bottom: clampFiveWallFrame(row.bottom, gridHeight),
  }));
}

function clampFiveWallFrame(value: number, limit: number) {
  return roundFiveWallCoordinate(Math.min(Math.max(value, 0.5), Math.max(0.5, limit - 0.5)));
}

function roundFiveWallCoordinate(value: number) {
  return Math.round(value * 100) / 100;
}

function fiveWallGroupFrameStyle(frame: FiveWallFrameLayout) {
  return { "--five-wall-group-color": fiveWallGroupPalette[frame.paletteIndex] };
}

function fiveWallGroupCountStyle(frame: FiveWallFrameLayout) {
  const segment = frame.segments[0];
  return { left: `${segment.right}px`, top: `${segment.top}px` };
}

function fiveWallGroupDistanceStyle(frame: FiveWallFrameLayout, useFirstSegment = false) {
  const segment = useFirstSegment ? frame.segments[0] : frame.segments.at(-1)!;
  return { left: `${segment.right}px`, top: `${segment.bottom}px` };
}

onMounted(() => {
  fiveWallResizeObserver = new ResizeObserver(updateFiveWallLayout);
  fiveWallResizeObserver.observe(fiveWallGrid.value!);
});

onBeforeUnmount(() => fiveWallResizeObserver?.disconnect());

// The grid can stay the same size when the groups or translated labels change.
watch(
  [multipleHits, () => app.uiLocale],
  () => {
    if (multipleHits.value.length) updateFiveWallLayout();
    else if (fiveWallFrameLayouts.value.length) fiveWallFrameLayouts.value = [];
  },
  { flush: "post" },
);
</script>

<template>
  <section class="panel latest-five-wall" data-agent-id="dashboard-latest-five-wall">
    <div class="panel-head">
      <div>
        <span class="eyebrow">{{ app.selectedScopeLabel ?? app.t("dashboard.pool") }}</span>
        <h2>{{ app.t("dashboard.latest5") }}</h2>
      </div>
      <div class="latest-five-actions">
        <button
          v-if="app.showLatestFiveStarDistanceModeToggle"
          type="button"
          class="ghost latest-distance-toggle"
          :aria-pressed="app.latestFiveStarDistanceMode === 'cost'"
          :title="app.latestFiveStarDistanceModeLabel()"
          :aria-label="app.latestFiveStarDistanceModeLabel()"
          @click="app.toggleLatestFiveStarDistanceMode"
        >
          <component :is="app.latestFiveStarDistanceMode === 'cost' ? Calculator : Hash" :size="16" />
          <span>{{ app.latestFiveStarDistanceModeLabel() }}</span>
        </button>
        <button
          v-if="app.showLatestFiveStarWallModeToggle"
          type="button"
          class="ghost latest-item-toggle"
          :aria-pressed="app.latestFiveStarWallMode === 'all'"
          :title="app.latestFiveStarWallToggleLabel()"
          :aria-label="app.latestFiveStarWallToggleLabel()"
          @click="app.toggleLatestFiveStarWallMode"
        >
          <component :is="app.latestFiveStarWallMode === 'all' ? Eye : EyeOff" :size="16" />
          <span>{{ app.latestFiveStarWallToggleLabel() }}</span>
        </button>
        <button
          type="button"
          class="ghost"
          :disabled="!app.displayedLatestFiveStarGroups.length || app.isWorkflowBusy"
          @click="app.showDashboardFiveStarRecords"
        >
          <ListFilter :size="16" />
          <span>{{ app.t("dashboard.viewDetailedRecords") }}</span>
        </button>
      </div>
    </div>
    <div class="five-wall-shell" :class="fiveWallShellClasses" :style="fiveWallShellStyle">
      <div ref="fiveWallGrid" class="five-wall-grid">
        <svg
          v-if="fiveWallFrameLayouts.length"
          class="five-wall-frame-layer"
          :width="fiveWallGridSize.width"
          :height="fiveWallGridSize.height"
          :viewBox="`0 0 ${fiveWallGridSize.width} ${fiveWallGridSize.height}`"
          aria-hidden="true"
        >
          <g
            v-for="frame in fiveWallFrameLayouts"
            :key="frame.key"
            class="five-wall-group-frame"
            :data-five-wall-group-key="frame.key"
            :data-five-wall-group-distance="frame.displayDistance"
            :data-five-wall-group-distance-mode="frame.distanceMode"
            :data-five-wall-group-hit-count="frame.hitCount"
            :data-five-wall-group-record-ids="frame.recordIds"
            :data-five-wall-current-banner-pulls="frame.currentBannerPulls ?? undefined"
            :data-five-wall-other-banner-pulls="frame.otherBannerPulls ?? undefined"
            :data-five-wall-segment-count="frame.segments.length"
            :data-five-wall-crosses-row="frame.crossesRows"
            :data-five-wall-crosses-first-row="frame.crossesFirstRow"
            :data-five-wall-palette-index="frame.paletteIndex"
            :style="fiveWallGroupFrameStyle(frame)"
          >
            <rect
              v-for="(segment, segmentIndex) in frame.segments"
              :key="segmentIndex"
              class="five-wall-frame-segment"
              :data-five-wall-segment-index="segmentIndex"
              :x="segment.left"
              :y="segment.top"
              :width="segment.right - segment.left"
              :height="segment.bottom - segment.top"
              rx="10"
            />
          </g>
        </svg>

        <template v-for="group in groups" :key="group.key">
          <FiveWallItem
            v-for="(hit, hitIndex) in group.hits"
            :key="hit.record.record_id"
            :hit="hit"
            :group="group"
            :hit-index="hitIndex"
            :after-first-row="group.offset + hitIndex >= firstRowCount"
          />
        </template>

        <template v-for="frame in fiveWallFrameLayouts" :key="`${frame.key}:badges`">
          <span
            class="five-wall-group-count"
            :style="fiveWallGroupCountStyle(frame)"
            :data-five-wall-group-key="frame.key"
            aria-hidden="true"
          >x{{ frame.hitCount }}</span>
          <span
            v-if="!frame.crossesFirstRow || app.fiveWallExpanded"
            class="five-wall-pity five-wall-group-distance"
            :class="frame.pityClass"
            :style="fiveWallGroupDistanceStyle(frame)"
            :data-five-wall-group-key="frame.key"
            data-five-wall-distance-placement="terminal"
            :data-five-wall-current-banner-pulls="frame.currentBannerPulls ?? undefined"
            :data-five-wall-other-banner-pulls="frame.otherBannerPulls ?? undefined"
            :title="`${frame.label} · ${frame.distanceLabel}`"
            :aria-label="`${frame.label} ${frame.distanceLabel}`"
          >{{ frame.pityText }}</span>
          <span
            v-else
            class="five-wall-pity five-wall-group-distance"
            :class="frame.pityClass"
            :style="fiveWallGroupDistanceStyle(frame, true)"
            :data-five-wall-group-key="frame.key"
            data-five-wall-distance-placement="proxy"
            :data-five-wall-current-banner-pulls="frame.currentBannerPulls ?? undefined"
            :data-five-wall-other-banner-pulls="frame.otherBannerPulls ?? undefined"
            :title="`${frame.label} · ${frame.distanceLabel}`"
            :aria-label="`${frame.label} ${frame.distanceLabel}`"
          >{{ frame.pityText }}</span>
        </template>
      </div>
      <div v-if="fiveWallOverflowsOneRow" class="five-wall-toolbar">
        <button
          type="button"
          class="ghost"
          data-agent-id="dashboard-five-wall-toggle"
          :title="app.fiveWallExpanded ? app.t('dashboard.collapseFiveWall') : app.t('dashboard.expandFiveWall')"
          :aria-expanded="app.fiveWallExpanded"
          @click="app.toggleFiveWallExpanded"
        >
          <component :is="app.fiveWallExpanded ? ChevronUp : ChevronDown" :size="16" />
          <span>{{ app.fiveWallExpanded ? app.t("dashboard.collapseFiveWall") : app.t("dashboard.expandFiveWall") }}</span>
        </button>
      </div>
    </div>
    <div v-if="app.detailLoading" class="empty-row">{{ app.t("common.loading") }}</div>
    <div v-else-if="!app.displayedLatestFiveStarGroups.length" class="empty-row">{{ app.latestFiveStarEmptyText }}</div>
  </section>
</template>
