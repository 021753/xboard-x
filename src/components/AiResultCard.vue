<script setup lang="ts">
import { computed, ref } from 'vue'
import { NButton, NIcon, NModal, useMessage } from 'naive-ui'
import { ChevronDownOutline, ChevronUpOutline, CloseOutline, DownloadOutline, ExpandOutline } from '@vicons/ionicons5'
import { exportResultCsv, exportResultExcel } from '@/utils/exportResult'
import type { AiQueryTable } from '@/utils/aiConversations'

const props = defineProps<{ table: AiQueryTable }>()
const message = useMessage()
const expanded = ref(false)
const fullscreen = ref(false)
const PREVIEW = 8

const total = computed(() => props.table.total ?? props.table.rows.length)
const visibleRows = computed(() =>
  expanded.value ? props.table.rows.slice(0, 80) : props.table.rows.slice(0, PREVIEW),
)
const canExpand = computed(() => props.table.rows.length > PREVIEW)

function cell(val: unknown) {
  if (val === null || val === undefined) return 'NULL'
  return String(val)
}

async function download(kind: 'csv' | 'excel') {
  const filename = (props.table.filename || 'query-result').replace(/[\\/:*?"<>|]/g, '_')
  try {
    const payload = { columns: props.table.columns, rows: props.table.rows, filename }
    const path = kind === 'csv' ? await exportResultCsv(payload) : await exportResultExcel(payload)
    message.success(`已保存到 ${path}`)
  } catch (e) {
    const err = String(e)
    if (!err.includes('取消')) message.error(err)
  }
}
</script>

<template>
  <div class="result-card">
    <div class="result-toolbar">
      <span class="result-title">结果预览 · {{ total }} 行 / {{ table.columns.length }} 列</span>
      <div class="result-actions">
        <NButton size="tiny" @click="fullscreen = true">
          <template #icon><NIcon><ExpandOutline /></NIcon></template>
          全屏
        </NButton>
        <NButton size="tiny" @click="download('csv')">
          <template #icon><NIcon><DownloadOutline /></NIcon></template>
          CSV
        </NButton>
        <NButton size="tiny" type="primary" @click="download('excel')">
          <template #icon><NIcon><DownloadOutline /></NIcon></template>
          Excel
        </NButton>
      </div>
    </div>
    <div class="result-table-wrap">
      <table class="result-table">
        <thead>
          <tr>
            <th v-for="col in table.columns" :key="col">{{ col }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="(row, i) in visibleRows" :key="i">
            <td v-for="col in table.columns" :key="col">{{ cell(row[col]) }}</td>
          </tr>
        </tbody>
      </table>
    </div>
    <button v-if="canExpand" type="button" class="result-more" @click="expanded = !expanded">
      <NIcon size="14">
        <ChevronUpOutline v-if="expanded" />
        <ChevronDownOutline v-else />
      </NIcon>
      {{ expanded ? '收起预览' : `展开预览（共 ${table.rows.length} 行）` }}
    </button>

    <NModal
      v-model:show="fullscreen"
      :show-icon="false"
      :auto-focus="false"
      :trap-focus="false"
      :z-index="4000"
    >
      <div class="fs-card">
        <div class="result-toolbar">
          <span class="result-title">结果预览 · {{ total }} 行 / {{ table.columns.length }} 列</span>
          <div class="result-actions">
            <NButton size="tiny" @click="download('csv')">
              <template #icon><NIcon><DownloadOutline /></NIcon></template>
              CSV
            </NButton>
            <NButton size="tiny" type="primary" @click="download('excel')">
              <template #icon><NIcon><DownloadOutline /></NIcon></template>
              Excel
            </NButton>
            <NButton size="tiny" quaternary @click="fullscreen = false">
              <template #icon><NIcon><CloseOutline /></NIcon></template>
              关闭
            </NButton>
          </div>
        </div>
        <div class="fs-table-wrap">
          <table class="result-table fs">
            <thead>
              <tr>
                <th v-for="col in table.columns" :key="col">{{ col }}</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="(row, i) in table.rows" :key="i">
                <td v-for="col in table.columns" :key="col" :title="cell(row[col])">{{ cell(row[col]) }}</td>
              </tr>
            </tbody>
          </table>
        </div>
      </div>
    </NModal>
  </div>
</template>

<style scoped>
.result-card {
  margin: 8px 0 12px;
  border: 1px solid var(--xb-border);
  border-radius: 8px;
  overflow: hidden;
  background: var(--xb-surface);
}

.result-toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 6px 10px;
  border-bottom: 1px solid var(--xb-border);
  background: var(--xb-surface-inset, #fafafa);
}

.result-title {
  font-size: 12px;
  font-weight: 600;
  color: var(--xb-text);
  min-width: 0;
}

.result-actions {
  display: flex;
  gap: 6px;
  flex-shrink: 0;
}

.result-table-wrap {
  max-height: 240px;
  overflow: auto;
}

.result-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 12px;
}

.result-table th,
.result-table td {
  padding: 6px 10px;
  border-bottom: 1px solid var(--xb-border);
  text-align: left;
  white-space: nowrap;
  max-width: 220px;
  overflow: hidden;
  text-overflow: ellipsis;
  color: var(--xb-text);
}

.result-table th {
  position: sticky;
  top: 0;
  background: var(--xb-surface-inset);
  font-weight: 650;
  color: var(--xb-text-muted);
  z-index: 1;
}

.result-more {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 4px;
  width: 100%;
  border: 0;
  border-top: 1px solid var(--xb-border);
  background: transparent;
  padding: 6px;
  font-size: 12px;
  color: var(--xb-text-secondary);
  cursor: pointer;
}

.result-more:hover {
  background: var(--xb-primary-soft);
}

.fs-card {
  width: min(1280px, 94vw);
  height: min(860px, 90vh);
  display: flex;
  flex-direction: column;
  background: var(--xb-surface-raised);
  color: var(--xb-text);
  border-radius: 10px;
  overflow: hidden;
}

.fs-table-wrap {
  flex: 1 1 0;
  min-height: 0;
  overflow: auto;
}

.result-table.fs th,
.result-table.fs td {
  max-width: 360px;
}
</style>
