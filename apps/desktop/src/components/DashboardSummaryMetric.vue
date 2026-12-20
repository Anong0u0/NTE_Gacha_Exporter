<script setup lang="ts">
import { ref, type Component } from "vue";

type SummaryMetricTone = "default" | "rarity-5" | "rarity-4" | "currency";

const props = withDefaults(defineProps<{
  icon: Component;
  title: string;
  value: string | number;
  tone?: SummaryMetricTone;
  progressWidth?: string;
}>(), {
  tone: "default",
});

const settledWidth = ref(props.progressWidth);

// A reversal can cancel a transition and start its replacement in the same frame.
// Show the exact-width fill only once the slide has settled.
function trackSlide(event: TransitionEvent) {
  const bar = event.currentTarget as HTMLElement;
  settledWidth.value = bar.getAnimations().length ? undefined : props.progressWidth;
}
</script>

<template>
  <div class="summary-metric-card" :class="`summary-metric-card--${tone}`">
    <div class="summary-metric-header">
      <div class="summary-metric-title">
        <component :is="icon" class="summary-metric-icon" :size="15" aria-hidden="true" />
        <span>{{ title }}</span>
      </div>
      <strong class="summary-metric-value">{{ value }}</strong>
    </div>
    <div
      v-if="progressWidth"
      class="summary-metric-progress"
      :class="{ 'is-sliding': settledWidth !== progressWidth }"
      aria-hidden="true"
    >
      <span :style="{ width: progressWidth }"></span>
      <span
        class="summary-metric-slide"
        :style="{ transform: `translateX(calc(${progressWidth} - 100%))` }"
        @transitionrun="trackSlide"
        @transitionend="trackSlide"
        @transitioncancel="trackSlide"
      ></span>
    </div>
  </div>
</template>
