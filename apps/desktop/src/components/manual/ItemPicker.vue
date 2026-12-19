<script setup lang="ts">
import { Search } from "lucide-vue-next";
import { computed, nextTick, ref, watch } from "vue";
import type { PityView } from "../../api";
import { useAppContext } from "../../app/context";
import { pityLabel } from "../../app/viewHelpers";
import type { ManualStore } from "./manualStore";
import { shortName } from "./manualText";
import type { Card, Entry, Section } from "./useEntry";

const props = defineProps<{ entry: Entry; store: ManualStore }>();
const app = useAppContext();
const grid = ref<HTMLElement | null>(null);
const active = ref<Section["key"] | "">("");
const form = computed(() => props.entry.form);
const jumps = computed<Section["key"][]>(() => (form.value.pool === "fork_lottery" ? ["5", "4", "3"] : ["5", "4", "3", "0"]));
const locked = computed(() => form.value.mode === "game" || (form.value.row && form.value.mode === "pity"));

function badge(card: Card): PityView | undefined {
  return card.occ ? props.entry.badges.get(`${card.item}|${card.occ.occurrence_id}`) : undefined;
}

let jumped: Section["key"] | "" = "";

function spot() {
  const el = grid.value;
  if (!el) return;
  const sections = [...el.querySelectorAll<HTMLElement>("section")];
  const atEnd = el.scrollTop + el.clientHeight >= el.scrollHeight - 2;
  if (!atEnd) jumped = "";
  const top = sections.filter((section) => section.offsetTop <= el.scrollTop + 8).at(-1) ?? sections[0];
  active.value = jumped || ((top?.dataset.section ?? "") as Section["key"] | "");
}

function jump(key: Section["key"]) {
  const section = grid.value?.querySelector<HTMLElement>(`section[data-section="${key}"]`);
  if (!grid.value || !section) return;
  grid.value.scrollTop = section.offsetTop;
  jumped = key;
  spot();
}

/** Enter picks the first card; an Enter that confirms an input method's characters is left to it. */
function pickFirst(event: KeyboardEvent) {
  if (event.isComposing) return;
  event.preventDefault();
  const card = props.entry.visible[0]?.cards[0];
  if (card) void props.entry.pick(card);
}

watch(() => [form.value.q, form.value.pool, props.entry.year], () => {
  if (grid.value) grid.value.scrollTop = 0;
});
watch(() => props.entry.visible, () => void nextTick(spot), { immediate: true });
</script>

<template>
  <div class="manual-pick">
    <div class="segmented" role="group" :aria-label="app.t('common.banner')">
      <button
        v-for="kind in app.kindOrder"
        :key="kind"
        type="button"
        :class="{ active: kind === form.pool }"
        :aria-pressed="kind === form.pool"
        :disabled="locked && kind !== form.pool"
        :data-pool-kind="kind"
        @click="entry.setPool(kind)"
      >
        {{ app.kindLabels[kind] }}
      </button>
    </div>
    <div class="manual-find">
      <label class="search-box">
        <Search :size="16" />
        <input
          id="manual-search"
          v-model="form.q"
          :placeholder="app.t('manual.search')"
          :aria-label="app.t('manual.search')"
          autocomplete="off"
          data-agent-id="manual-search"
          @keydown.enter="pickFirst"
        />
      </label>
      <div class="segmented manual-jump" role="group" :aria-label="app.t('manual.jumpTo')">
        <button
          v-for="key in jumps"
          :key="key"
          type="button"
          :class="{ active: active === key }"
          :aria-pressed="active === key"
          :disabled="!entry.visible.some((section) => section.key === key)"
          :data-jump="key"
          @click="jump(key)"
        >
          {{ key === "0" ? app.t("manual.other") : `${key}★` }}
        </button>
      </div>
    </div>
    <div v-if="entry.years.length > 1" class="segmented manual-years" role="group" :aria-label="app.t('manual.year')">
      <button
        v-for="year in entry.years"
        :key="year"
        type="button"
        :class="{ active: year === entry.year }"
        :aria-pressed="year === entry.year"
        :data-year="year"
        @click="form.year = year"
      >
        {{ year }}
      </button>
    </div>
    <div ref="grid" class="item-grid" data-agent-id="manual-items" @scroll="spot">
      <section v-for="section in entry.visible" :key="section.title" :data-section="section.key">
        <h4>{{ section.title }}</h4>
        <div class="item-cards">
          <button
            v-for="card in section.cards"
            :key="card.item + (card.occ?.occurrence_id ?? '')"
            type="button"
            :aria-pressed="entry.selected(card)"
            :title="store.item(card.item)?.name"
            :data-item-id="card.item"
            :data-occurrence-id="card.occ?.occurrence_id ?? ''"
            @click="entry.pick(card)"
          >
            <img v-if="store.image(card.item)" :src="store.image(card.item)" alt="" />
            <span v-else class="item-card-blank"></span>
            <span v-if="badge(card)" class="five-wall-pity" :class="app.fiveWallPityTone(badge(card)!, form.pool)">{{ pityLabel(badge(card)!) }}</span>
            <span class="item-card-name">{{ shortName(store.item(card.item)?.name ?? card.item) }}</span>
            <small v-if="card.occ">{{ store.period(card.occ) }}</small>
            <small v-else-if="card.tag" :class="`rarity-${store.item(card.item)?.rarity}`">{{ store.item(card.item)?.rarity }}★</small>
          </button>
        </div>
      </section>
      <p v-if="!entry.visible.length" class="manual-none">{{ app.t("manual.notFound", { q: form.q }) }}</p>
    </div>
  </div>
</template>
