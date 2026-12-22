<script setup lang="ts">
import { NButton, NDataTable, NIcon, NInput, NProgress, type DataTableColumns } from 'naive-ui'
import {
  ArrowBackOutline,
  CloudDownloadOutline,
  CloudUploadOutline,
  FolderOutline,
  RefreshOutline,
} from '@vicons/ionicons5'
import type { FtpFileEntry } from '@/api'

defineProps<{
  files: FtpFileEntry[]
  columns: DataTableColumns<FtpFileEntry>
  checkedNames: Array<string | number>
  dropActive: boolean
  path: string
  prompt: string
  transferring: boolean
  transferLabel: string
  transferPercent: number
  canDownload: boolean
  showTransfer?: boolean
  rowClassName?: (row: FtpFileEntry) => string
  rowProps?: (row: FtpFileEntry) => Record<string, unknown>
}>()

const emit = defineEmits<{
  'update:path': [value: string]
  up: []
  go: []
  refresh: []
  mkdir: []
  upload: []
  download: []
  'batch-remove': []
  'path-focus': []
  'path-blur': []
  'blank-menu': [e: MouseEvent]
  'checked-keys': [keys: Array<string | number>]
}>()
</script>

<template>
  <div class="file-panel" :class="{ 'is-drop-target': dropActive }">
    <div class="panel-head">
      <span class="panel-title"><NIcon size="15"><FolderOutline /></NIcon>远程文件 <b>{{ files.length }}</b></span>
      <span class="panel-host">{{ prompt }}</span>
    </div>
    <div class="path-bar">
      <NButton size="tiny" quaternary @click="emit('up')">
        <template #icon><NIcon><ArrowBackOutline /></NIcon></template>
      </NButton>
      <NInput
        :value="path"
        class="path-input"
        size="tiny"
        placeholder="/www/wwwroot"
        :disabled="transferring"
        @update:value="emit('update:path', $event)"
        @focus="emit('path-focus')"
        @blur="emit('path-blur')"
        @keyup.enter="emit('go')"
      />
      <div class="path-actions">
        <NButton size="tiny" :disabled="transferring" @click="emit('refresh')">
          <template #icon><NIcon><RefreshOutline /></NIcon></template>
          刷新
        </NButton>
        <NButton size="tiny" :disabled="transferring" @click="emit('mkdir')">
          <template #icon><NIcon><FolderOutline /></NIcon></template>
          新建文件夹
        </NButton>
        <NButton size="tiny" type="primary" :loading="transferring" @click="emit('upload')">
          <template #icon><NIcon><CloudUploadOutline /></NIcon></template>
          上传
        </NButton>
        <NButton size="tiny" :disabled="transferring" @click="emit('upload')">批量上传</NButton>
        <NButton size="tiny" :disabled="transferring || !canDownload" @click="emit('download')">
          <template #icon><NIcon><CloudDownloadOutline /></NIcon></template>
          下载
        </NButton>
        <NButton
          size="tiny"
          type="error"
          ghost
          :disabled="transferring || !checkedNames.length"
          @click="emit('batch-remove')"
        >
          {{ `批量删除${checkedNames.length ? ` (${checkedNames.length})` : ''}` }}
        </NButton>
      </div>
    </div>
    <div v-if="showTransfer" class="transfer-bar">
      <div class="transfer-meta">
        <span class="transfer-label">{{ transferLabel }}</span>
        <span class="transfer-pct">{{ transferPercent }}%</span>
      </div>
      <NProgress
        type="line"
        :percentage="transferPercent"
        :show-indicator="false"
        :height="8"
        color="var(--xb-primary)"
        rail-color="var(--xb-primary-soft)"
      />
    </div>
    <slot name="transfer" />
    <div class="file-table-wrap" @contextmenu.prevent="emit('blank-menu', $event)">
      <NDataTable
        class="file-table"
        flex-height
        size="small"
        :columns="columns"
        :data="files"
        :row-key="(row: FtpFileEntry) => row.name"
        :checked-row-keys="checkedNames"
        :bordered="false"
        :row-class-name="rowClassName"
        :row-props="rowProps"
        @update:checked-row-keys="emit('checked-keys', $event)"
      />
    </div>
    <div v-if="dropActive" class="file-drop-mask">
      <span>放到这里，上传到当前目录</span>
    </div>
  </div>
</template>

<style scoped>
.file-panel {
  flex: 1 1 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--xb-surface);
  position: relative;
}

.file-panel.is-drop-target {
  outline: 1px dashed var(--xb-primary);
  outline-offset: -6px;
}

.file-drop-mask {
  position: absolute;
  inset: 8px;
  z-index: 8;
  display: flex;
  align-items: center;
  justify-content: center;
  pointer-events: none;
  border-radius: 10px;
  border: 1px dashed var(--xb-primary);
  background: color-mix(in srgb, var(--xb-primary) 10%, transparent);
  color: var(--xb-primary);
  font-size: 13px;
  font-weight: 600;
}

.panel-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 10px 14px;
  border-bottom: 1px solid var(--n-border-color);
  flex-shrink: 0;
}

.panel-title b {
  color: var(--xb-primary);
  background: var(--xb-primary-soft);
  font-size: 11px;
  padding: 1px 6px;
  border-radius: 4px;
}
.panel-title {
  display: flex;
  align-items: center;
  gap: 6px;
  white-space: nowrap;
  font-size: 12px;
  font-weight: 600;
}

.panel-host {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 11px;
  color: var(--xb-text-muted);
  font-family: 'Cascadia Code', Consolas, monospace;
}

.path-bar {
  flex-wrap: wrap;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 12px;
  flex-shrink: 0;
}

.path-input {
  flex: 1 1 180px;
  min-width: 0;
}

.path-input :deep(.n-input__input-el) {
  font-family: 'Cascadia Code', Consolas, monospace;
  font-size: 12px;
}

.path-actions {
  flex-wrap: wrap;
  max-width: 100%;
  display: flex;
  align-items: center;
  gap: 8px;
  flex-shrink: 0;
}

.transfer-bar {
  padding: 0 12px 10px;
  flex-shrink: 0;
}

.transfer-meta {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 6px;
}

.transfer-label {
  min-width: 0;
  font-size: 12px;
  color: var(--xb-text-secondary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.transfer-pct {
  flex-shrink: 0;
  font-size: 12px;
  font-variant-numeric: tabular-nums;
  color: var(--xb-text);
}

.file-table-wrap {
  flex: 1 1 0;
  min-height: 0;
}

.file-table {
  height: 100%;
}
</style>
