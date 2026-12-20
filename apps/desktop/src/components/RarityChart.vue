<script lang="ts">
import { PieChart } from "echarts/charts";
import { TooltipComponent } from "echarts/components";
import { init, use, type ECharts } from "echarts/core";
import { CanvasRenderer } from "echarts/renderers";

use([PieChart, TooltipComponent, CanvasRenderer]);
</script>

<script setup lang="ts">
import { onBeforeUnmount, onMounted, useTemplateRef, watch } from "vue";
import type { RaritySlice } from "../app/rarityBuckets";

const props = defineProps<{ slices: RaritySlice[] | null }>();
const element = useTemplateRef<HTMLDivElement>("element");
let chart: ECharts | undefined;
let observer: ResizeObserver | undefined;

function render() {
  if (!element.value || !props.slices) return;
  const data = props.slices.map(({ label, count, percent, color }) => ({
    name: label,
    value: count,
    percent,
    itemStyle: { color },
  }));
  if (chart) {
    chart.setOption({ series: [{ data }] }, { lazyUpdate: true });
    return;
  }

  chart = init(element.value);
  chart.setOption({
    animationDuration: 220,
    tooltip: {
      trigger: "item",
      formatter: (params: { name?: string; value?: number; data?: { percent?: number } }) => {
        const percent = params.data?.percent == null ? "-" : `${(params.data.percent * 100).toFixed(1)}%`;
        return `${params.name ?? ""}: ${params.value ?? 0} (${percent})`;
      },
    },
    series: [{
      type: "pie",
      radius: "66%",
      center: ["48%", "52%"],
      avoidLabelOverlap: true,
      label: { show: true, formatter: "{b}", color: "#33423d", fontSize: 12 },
      labelLine: { show: true, length: 18, length2: 14, lineStyle: { color: "#9aa8a1" } },
      itemStyle: { borderColor: "#ffffff", borderWidth: 2 },
      data,
    }],
  });
  observer = new ResizeObserver(() => chart?.resize());
  observer.observe(element.value);
}

onMounted(render);
watch(() => props.slices, render, { flush: "post" });
onBeforeUnmount(() => {
  observer?.disconnect();
  chart?.dispose();
});
</script>

<template>
  <div ref="element" style="height: 100%"></div>
</template>
