<script setup lang="ts">
import CloudNotes from '@/components/CloudNotes.vue'

defineOptions({ name: 'NotesView' })
</script>

<template>
  <div class="notes-page">
    <CloudNotes />
  </div>
</template>

<style scoped>
.notes-page {
  flex: 1 1 0;
  min-width: 0;
  min-height: 0;
  width: 100%;
  height: 100%;
  display: flex;
  flex-direction: row;
  overflow: hidden;
}
</style>
