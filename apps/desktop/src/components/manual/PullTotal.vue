<script setup lang="ts">
import { ArrowRight, Ticket } from "lucide-vue-next";
import { useAppContext } from "../../app/context";

defineProps<{ before: number; after: number }>();
const app = useAppContext();
</script>

<template>
  <div class="manual-total" :data-from="before" :data-to="after" data-agent-id="manual-total">
    <Ticket :size="16" />
    <span>{{ app.t("manual.totalPulls") }}</span>
    <b>{{ before }}</b>
    <span v-if="before === after" class="same">{{ app.t("manual.unchanged") }}</span>
    <template v-else>
      <ArrowRight :size="16" />
      <b class="to">{{ after }}</b>
    </template>
  </div>
</template>
