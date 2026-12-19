<script setup lang="ts">
import { onBeforeUnmount, watch } from "vue";
import { hideToast, toast, type ToastAction } from "../app/toast";

const toastLifetimeMs = 9000;
let hideTimer: ReturnType<typeof setTimeout> | undefined;

watch(
  () => toast.value?.id,
  (id) => {
    clearTimeout(hideTimer);
    if (id != null) hideTimer = setTimeout(hideToast, toastLifetimeMs);
  },
);

onBeforeUnmount(() => clearTimeout(hideTimer));

function runAction(action: ToastAction) {
  hideToast();
  void action.run();
}
</script>

<template>
  <div aria-live="polite">
    <div v-if="toast" :key="toast.id" class="app-toast" role="status" data-agent-id="app-toast">
      <span>{{ toast.text }}</span>
      <button v-for="action in toast.actions" :key="action.label" type="button" @click="runAction(action)">{{ action.label }}</button>
    </div>
  </div>
</template>
