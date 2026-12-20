<script setup lang="ts">
import { Eye, EyeOff, Pencil, PencilLine, RotateCcw, Trash2, Undo2, UserPen } from "lucide-vue-next";
import { computed } from "vue";
import type { RecordRow } from "../api";
import { useAppContext } from "../app/context";
import { openManualDialog } from "../app/manualDialog";

const props = defineProps<{ row: RecordRow }>();
const app = useAppContext();

const record = computed(() => (props.row.kind === "record" ? props.row.record : null));
const gap = computed(() => (props.row.kind === "no_detail" ? props.row : null));
const currentPity = computed(() => (props.row.kind === "current_pity" ? props.row : null));
const banner = computed(() => record.value ?? gap.value);
const itemImage = computed(() => app.itemVisualUrl(record.value));
const bannerImage = computed(() => app.bannerVisualUrl(banner.value?.banner_source));
const poolPrefix = computed(() => (app.recordPoolKind === "all" && currentPity.value ? `${app.kindLabels[currentPity.value.pool_kind]} · ` : ""));
const editedTitle = computed(() => {
  const original = record.value?.original;
  return original ? app.t("records.markEdited", { item: original.item_name, time: app.formatTime(original.time) }) : "";
});
const canFillPulls = computed(() => record.value?.derived.counts_as_pull && record.value.derived.pity_5_state === "at_least");
const period = computed(() => (record.value?.time ? null : app.periodDays(banner.value?.banner_occurrence)));
const deleteLabel = computed(() => app.t(record.value?.matched_manual_id ? "records.deleteMatched" : "common.delete"));
const editRecord = () => record.value && openManualDialog({ mode: "edit", recordId: record.value.record_id });
</script>

<template>
  <div
    v-if="currentPity"
    class="record-line current-pity-line"
    :class="{ hot: currentPity.id === app.hotRecordId }"
    data-row-kind="current_pity"
    :data-row-id="currentPity.id"
    :data-pool-kind="currentPity.pool_kind"
  >
    <span>{{ poolPrefix }}{{ app.t("records.currentPity", { five: currentPity.five, hard: currentPity.hard_pity, four: currentPity.four ?? "-", size: currentPity.ten_pull_size }) }}</span>
    <button
      type="button"
      class="origin-mark"
      data-origin-mark="pity"
      :title="app.t('records.markPullsSet')"
      @click="openManualDialog({ mode: 'pity', poolKind: currentPity.pool_kind })"
    >
      <PencilLine :size="14" /><span class="sr-only">{{ app.t("records.markPullsSet") }}</span>
    </button>
    <span class="row-actions">
      <button
        type="button"
        :title="app.t('records.resetPity')"
        :aria-label="`${app.t('records.resetPity')} ${app.kindLabels[currentPity.pool_kind]}`"
        :disabled="app.isWorkflowBusy"
        @click="app.resetCurrentPity(currentPity.pool_kind)"
      >
        <RotateCcw :size="15" />
      </button>
      <button
        type="button"
        :title="app.t('records.edit')"
        :aria-label="`${app.t('records.edit')} ${app.kindLabels[currentPity.pool_kind]}`"
        @click="openManualDialog({ mode: 'pity', poolKind: currentPity.pool_kind })"
      >
        <Pencil :size="15" />
      </button>
    </span>
  </div>
  <div
    v-else
    class="record-line history-line"
    :class="{ 'is-hidden': record?.origin === 'hidden', 'no-detail-line': gap, hot: record && (record.record_id === app.hotRecordId || record.matched_manual_id === app.hotRecordId) }"
    :data-row-kind="row.kind"
    :data-record-id="record?.record_id"
    :data-manual-id="record?.matched_manual_id"
    :data-row-id="gap?.id"
    :data-item-id="record?.item_id"
    :data-pool-kind="record?.pool_kind ?? gap?.pool_kind"
    :data-item-kind="record?.item_kind"
    :data-rarity="record ? (record.rarity ?? '') : undefined"
    :data-rate-up-result="record?.derived.rate_up_result"
    :data-origin="record?.origin"
    :style="{ '--history-grid-template': app.visibleRecordGridTemplate }"
  >
    <span v-if="app.isRecordColumnVisible('index')">{{ record ? app.formatPoolKindPullNo(record) : `${gap?.pull_no_from}–${gap?.pull_no_to}` }}</span>
    <span v-if="app.isRecordColumnVisible('time')">
      <span v-if="period" class="record-period"><span>{{ period.from }}</span> ~ <span>{{ period.until }}</span></span>
      <template v-else>{{ app.formatTime(record?.time) }}</template>
    </span>
    <span v-if="app.isRecordColumnVisible('banner')" class="history-banner-cell">
      <span v-if="bannerImage" class="banner-row-thumb">
        <img :src="bannerImage" alt="" />
      </span>
      <span v-else class="banner-row-thumb empty">{{ app.bannerTitle(banner?.banner_source).slice(0, 1) }}</span>
      <span>
        <strong>{{ app.bannerTitle(banner?.banner_source) }}</strong>
        <small v-if="app.bannerMeta(banner?.banner_occurrence)">{{ app.bannerMeta(banner?.banner_occurrence) }}</small>
      </span>
    </span>
    <span v-if="app.isRecordColumnVisible('item')" class="history-item-cell">
      <template v-if="record">
        <span v-if="itemImage" class="history-item-thumb">
          <img :src="itemImage" alt="" />
        </span>
        <span class="history-item-text">
          <span v-if="app.primaryRecordBadge(record) || app.formatPityBadge(record)" class="record-badge-strip">
            <span
              v-if="app.primaryRecordBadge(record)"
              :class="app.isHitBadgeLabel(app.primaryRecordBadge(record)) ? ['hit-badge', `hit-${app.primaryRecordBadge(record).toLowerCase()}`] : 'derived-chip'"
            >
              {{ app.primaryRecordBadge(record) }}
            </span>
            <small v-if="app.formatPityBadge(record)" class="record-guarantee-badge">{{ app.formatPityBadge(record) }}</small>
          </span>
          <strong class="history-item-name" :class="app.recordRarityClass(record)">
            <button v-if="record.origin === 'manual'" type="button" class="origin-mark" data-origin-mark="manual" :title="app.t('records.markManual')" @click="editRecord">
              <UserPen :size="14" /><span class="sr-only">{{ app.t("records.markManual") }}</span>
            </button>
            <button v-else-if="record.matched_manual_id" type="button" class="origin-mark" data-origin-mark="manual" :title="app.t('records.markMatched')" @click="openManualDialog({ mode: 'edit', recordId: record.matched_manual_id })">
              <UserPen :size="14" /><span class="sr-only">{{ app.t("records.markMatched") }}</span>
            </button>
            <span v-else-if="record.origin === 'hidden'" class="origin-mark" data-origin-mark="hidden" :title="app.t('records.originHidden')">
              <EyeOff :size="14" /><span class="sr-only">{{ app.t("records.originHidden") }}</span>
            </span>
            <button v-else-if="record.original" type="button" class="origin-mark" data-origin-mark="edited" :title="editedTitle" @click="editRecord">
              <PencilLine :size="14" /><span class="sr-only">{{ app.t("records.originEdited") }}</span>
            </button>
            {{ app.formatQuantityName(record.item_name, record.count) }}
          </strong>
          <small v-if="record.secondary_item_name">{{ app.formatQuantityName(record.secondary_item_name, record.secondary_count) }}</small>
        </span>
      </template>
      <template v-else>
        <span class="history-item-thumb empty"></span>
        <span class="history-item-text"><strong class="history-item-name">{{ app.t("records.noDetail") }}</strong></span>
      </template>
    </span>
    <span v-if="app.isRecordColumnVisible('rarity')" class="record-rarity" :class="app.recordRarityClass(record)">{{ record?.rarity ? `${record.rarity}★` : "-" }}</span>
    <span v-if="app.isRecordColumnVisible('pullNo')">{{ record ? app.formatPullNo(record) : "-" }}</span>
    <span v-if="app.isRecordColumnVisible('fiveStarProgress')" class="five-progress-cell">
      <template v-if="record">
        <button
          v-if="canFillPulls"
          type="button"
          class="pulls-fill"
          :title="app.t('records.atLeast', { count: record.derived.pity_5_after })"
          @click="editRecord"
        >
          {{ app.formatPity(record) }}<Pencil :size="12" />
        </button>
        <template v-else>{{ app.formatPity(record) }}</template>
        <button v-if="record.pulls_set_by_user" type="button" class="origin-mark" data-origin-mark="pulls" :title="app.t('records.markPullsSet')" @click="editRecord">
          <PencilLine :size="14" /><span class="sr-only">{{ app.t("records.markPullsSet") }}</span>
        </button>
      </template>
      <template v-else>1–{{ gap?.pulls }}</template>
    </span>
    <span v-if="app.isRecordColumnVisible('tenPullProgress')">{{ record ? app.formatTenPullProgress(record) : "-" }}</span>
    <span v-if="app.isRecordColumnVisible('rolls')">{{ record ? app.formatRolls(record) : "-" }}</span>
    <span v-if="record" class="row-actions">
      <template v-if="record.origin === 'hidden'">
        <button type="button" :title="app.t('records.unhide')" :aria-label="`${app.t('records.unhide')} ${record.item_name}`" :disabled="app.isWorkflowBusy" @click="app.setRecordHidden(record, false)">
          <Eye :size="15" />
        </button>
      </template>
      <template v-else>
        <button
          v-if="record.origin === 'manual' || record.matched_manual_id"
          type="button"
          :title="deleteLabel"
          :aria-label="`${deleteLabel} ${record.item_name}`"
          :disabled="app.isWorkflowBusy"
          @click="app.deleteManualRecord(record)"
        >
          <Trash2 :size="15" />
        </button>
        <template v-if="record.origin !== 'manual'">
          <button
            v-if="record.origin === 'edited'"
            type="button"
            :title="app.t('records.revert')"
            :aria-label="`${app.t('records.revert')} ${record.item_name}`"
            :disabled="app.isWorkflowBusy"
            @click="app.revertRecord(record)"
          >
            <Undo2 :size="15" />
          </button>
          <button type="button" :title="app.t('records.hide')" :aria-label="`${app.t('records.hide')} ${record.item_name}`" :disabled="app.isWorkflowBusy" @click="app.setRecordHidden(record, true)">
            <EyeOff :size="15" />
          </button>
        </template>
        <button type="button" :title="app.t('records.edit')" :aria-label="`${app.t('records.edit')} ${record.item_name}`" @click="editRecord">
          <Pencil :size="15" />
        </button>
      </template>
    </span>
  </div>
</template>
