<script setup lang="ts">
defineProps<{
  items: { label: string; value: number; color: string }[]
}>()
</script>

<template>
  <div v-if="!items.length" class="adm-chart-empty">暂无数据</div>
  <div v-else class="adm-vbars">
    <div v-for="item in items" :key="item.label" class="adm-vbar">
      <b>{{ item.value }}</b>
      <i :style="{ height: `${Math.max(8, (item.value / Math.max(1, items[0]?.value || 1)) * 180)}px`, background: item.color }" />
      <span :title="item.label">{{ item.label }}</span>
    </div>
  </div>
</template>
