<script setup lang="ts">
defineProps<{
  flat?: boolean
}>()
</script>

<template>
  <div class="workspace">
    <div class="workspace-body" :class="{ flat }">
      <slot />
    </div>
  </div>
</template>

<style scoped>
.workspace {
  flex: 1 1 0;
  min-height: 0;
  width: 100%;
  height: 100%;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.workspace-body {
  flex: 1 1 0;
  display: flex;
  flex-direction: column;
  min-height: 0;
  min-width: 0;
  width: calc(100% - 32px);
  margin: 12px 16px 16px;
  overflow: hidden;
  background: var(--xb-surface);
  border: 1px solid var(--xb-border);
  border-radius: var(--xb-radius-md);
  box-shadow: var(--xb-shadow-md);
  isolation: isolate;
}

.workspace-body.flat {
  width: 100%;
  margin: 0;
  border: none;
  border-radius: 0;
  box-shadow: none;
  background: transparent;
}

.workspace-body > :deep(*) {
  flex: 1 1 0;
  min-height: 0;
  min-width: 0;
  overflow: hidden;
}

.workspace-body.flat > :deep(*) {
  overflow-x: hidden;
  overflow-y: auto;
}
</style>
