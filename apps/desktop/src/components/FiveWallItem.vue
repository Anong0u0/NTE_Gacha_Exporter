<script setup lang="ts">
import { computed } from "vue";
import type { FiveStarRecord } from "../api";
import { useAppContext } from "../app/context";
import type { FiveStarWallDisplayGroup } from "../app/dashboardUi";
import { openManualDialog } from "../app/manualDialog";

const props = defineProps<{ hit: FiveStarRecord; group: FiveStarWallDisplayGroup; hitIndex: number; afterFirstRow: boolean }>();
const app = useAppContext();

const record = computed(() => props.hit.record);
const imageUrl = computed(() => app.itemVisualUrl(record.value));
const name = computed(() => app.formatQuantityName(record.value.item_name, record.value.count));
const canFillPulls = computed(() => props.hit.pity_state === "at_least");
const title = computed(() => {
  if (props.group.pityState === "at_least") return `${name.value} · ${app.t("records.atLeast", { count: props.group.displayDistance })}`;
  if (props.group.pityState === "unknown") return `${name.value} · ${app.t("records.pullsUnknown")}`;
  return `${name.value} · ${app.fiveWallDistanceLabel(props.group)} · ${app.formatTime(record.value.time)}`;
});
const isAnchor = computed(() => props.hitIndex === 0);
</script>

<template>
  <component
    :is="canFillPulls ? 'button' : 'div'"
    :type="canFillPulls ? 'button' : undefined"
    class="five-wall-item"
    :class="[app.recordRarityClass(record), { 'is-after-first-row': afterFirstRow }]"
    :data-record-id="record.record_id"
    :data-source-order="record.source_order"
    :data-time="record.time ?? ''"
    :data-pool-kind="record.pool_kind"
    :data-pool-id="record.pool_id"
    :data-item-id="record.item_id"
    :data-rarity="record.rarity ?? ''"
    :data-pity-state="hit.pity_state"
    :data-five-wall-group-key="group.key"
    :data-five-wall-group-position="hitIndex + 1"
    :data-five-wall-group-anchor="isAnchor ? 'true' : undefined"
    :data-five-wall-group-record-ids="isAnchor ? group.recordIds : undefined"
    :data-five-wall-group-distance="isAnchor ? group.displayDistance : undefined"
    :data-five-wall-group-distance-mode="isAnchor ? group.distanceMode : undefined"
    :data-five-wall-group-hit-count="isAnchor ? group.hits.length : undefined"
    :data-five-wall-current-banner-pulls="group.currentBannerPulls ?? undefined"
    :data-five-wall-other-banner-pulls="group.otherBannerPulls ?? undefined"
    :title="title"
    :aria-label="`${name} ${app.fiveWallDistanceLabel(group)}`"
    @click="canFillPulls && openManualDialog({ mode: 'edit', recordId: record.record_id })"
  >
    <span class="five-wall-thumb" :class="{ empty: !imageUrl }">
      <img v-if="imageUrl" :src="imageUrl" :alt="name" />
      <span v-else>{{ record.item_name.slice(0, 1) }}</span>
    </span>
    <span v-if="(record.count ?? 1) > 1" class="five-wall-quantity" aria-hidden="true">x{{ record.count }}</span>
    <span
      v-if="group.hits.length === 1"
      class="five-wall-pity"
      :class="app.fiveWallPityClass(group, record.pool_kind)"
      :data-five-wall-group-key="group.key"
      data-five-wall-distance-placement="tile"
    >{{ app.fiveWallPityText(group) }}</span>
  </component>
</template>
