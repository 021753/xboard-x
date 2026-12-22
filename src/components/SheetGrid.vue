<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import { CommandType, createUniver, LocaleType, mergeLocales } from '@univerjs/presets'
import { UniverSheetsCorePreset } from '@univerjs/preset-sheets-core'
import sheetsZhCN from '@univerjs/preset-sheets-core/locales/zh-CN'
import '@univerjs/preset-sheets-core/lib/index.css'

const props = defineProps<{ modelValue: string }>()
const emit = defineEmits<{ 'update:modelValue': [value: string] }>()
const host = ref<HTMLElement | null>(null)

let univer: { dispose: () => void } | null = null
let univerApiRef: { getActiveWorkbook: () => { save: () => unknown } | null } | null = null
let timer = 0
let readyTimer = 0
let ready = false

function workbookData(raw: string): Record<string, unknown> {
  const text = raw.trim()
  if (text.startsWith('{')) {
    try {
      const data = JSON.parse(text) as Record<string, unknown>
      if (data.sheets) return data
    } catch {
      /* 旧的二维表 */
    }
  }
  let rows: unknown[] = []
  try {
    const data = JSON.parse(text) as unknown
    if (Array.isArray(data)) rows = data
  } catch {
    rows = []
  }
  const cellData: Record<number, Record<number, { v: string }>> = {}
  rows.forEach((row, rowIndex) => {
    if (!Array.isArray(row)) return
    row.forEach((cell, colIndex) => {
      if (cell == null || cell === '') return
      cellData[rowIndex] ??= {}
      cellData[rowIndex][colIndex] = { v: String(cell) }
    })
  })
  const width = rows.reduce<number>((max, row) => Math.max(max, Array.isArray(row) ? row.length : 0), 0)
  return {
    id: 'workbook',
    name: '表格',
    sheetOrder: ['sheet-1'],
    sheets: {
      'sheet-1': {
        id: 'sheet-1',
        name: 'Sheet1',
        rowCount: Math.max(80, rows.length + 20),
        columnCount: Math.max(20, width + 4),
        cellData,
      },
    },
  }
}

function flushPendingSave() {
  if (!timer) return
  window.clearTimeout(timer)
  timer = 0
  const data = univerApiRef?.getActiveWorkbook()?.save()
  if (!data) return
  const next = JSON.stringify(data)
  if (next !== props.modelValue) emit('update:modelValue', next)
}

onMounted(() => {
  if (!host.value) return
  const { univer: instance, univerAPI } = createUniver({
    locale: LocaleType.ZH_CN,
    locales: {
      [LocaleType.ZH_CN]: mergeLocales(sheetsZhCN),
    },
    presets: [
      UniverSheetsCorePreset({
        container: host.value,
        formulaBar: true,
        footer: { sheetBar: true, statisticBar: true, menus: true, zoomSlider: true },
      }),
    ],
  })
  univer = instance
  univerApiRef = univerAPI
  univerAPI.createWorkbook(workbookData(props.modelValue) as never)
  univerAPI.addEvent(univerAPI.Event.CommandExecuted, (event) => {
    if (!ready || event.type === CommandType.OPERATION) return
    window.clearTimeout(timer)
    timer = window.setTimeout(() => {
      timer = 0
      const data = univerAPI.getActiveWorkbook()?.save()
      if (!data) return
      const next = JSON.stringify(data)
      if (next !== props.modelValue) emit('update:modelValue', next)
    }, 400)
  })
  readyTimer = window.setTimeout(() => {
    ready = true
  }, 300)
})

onUnmounted(() => {
  window.clearTimeout(readyTimer)
  flushPendingSave()
  univer?.dispose()
  univer = null
  univerApiRef = null
})
</script>

<template>
  <div ref="host" class="sheet-host" />
</template>

<style scoped>
.sheet-host {
  flex: 1;
  min-height: 520px;
  min-width: 0;
}
</style>
