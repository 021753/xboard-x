<script setup lang="ts">
import { NDropdown, NIcon, type DropdownOption } from 'naive-ui'
import {
  CopyOutline,
  DownloadOutline,
  EllipsisHorizontalOutline,
  SearchOutline,
} from '@vicons/ionicons5'
import NetworkIllustration from './NetworkIllustration.vue'
import JsonView from '@/components/JsonView.vue'
import LineNumberEditor from '@/components/LineNumberEditor.vue'
import type { ApiResponse } from '@/stores/apiTester'

type RespTab = 'headers' | 'body' | 'cookies' | 'perf'
type BodyView = 'json' | 'tree' | 'raw' | 'hex'

defineProps<{
  response: ApiResponse | null
  error?: string | null
  sending?: boolean
  parsedJson?: unknown
  parsedCookies: { name: string; value: string; path: string; raw: string }[]
  hexDump: string
  moreOptions: DropdownOption[]
}>()

const respTab = defineModel<RespTab>('tab', { default: 'body' })
const bodyView = defineModel<BodyView>('bodyView', { default: 'json' })
const respSearch = defineModel<string>('search', { default: '' })
const searchOpen = defineModel<boolean>('searchOpen', { default: false })
const jsonExpanded = defineModel<boolean>('jsonExpanded', { default: true })

const emit = defineEmits<{
  more: [key: string]
  copy: [text: string, ok: string]
  format: []
  download: []
}>()

function formatSize(size: number) {
  if (size < 1024) return `${size} B`
  if (size < 1024 * 1024) return `${(size / 1024).toFixed(1)} KB`
  return `${(size / 1024 / 1024).toFixed(1)} MB`
}

function statusTone(code: number) {
  if (code >= 200 && code < 300) return 'ok'
  if (code >= 400) return 'err'
  return 'warn'
}
</script>

<template>
  <div class="resp-pane">
    <template v-if="response">
      <div class="resp-tabs">
        <button type="button" :class="{ on: respTab === 'headers' }" @click="respTab = 'headers'">响应头({{ response.headers.length }})</button>
        <button type="button" :class="{ on: respTab === 'body' }" @click="respTab = 'body'">响应体</button>
        <button type="button" :class="{ on: respTab === 'cookies' }" @click="respTab = 'cookies'">Set-Cookies</button>
        <button type="button" :class="{ on: respTab === 'perf' }" @click="respTab = 'perf'">性能</button>
        <div class="resp-tabs-right">
          <span v-if="response.http_version" class="ver-pill">{{ response.http_version }}</span>
          <span class="status-pill" :class="statusTone(response.status)">{{ response.status }}</span>
          <span v-if="response.time_ms != null" class="time-pill">{{ response.time_ms }} ms</span>
          <NDropdown trigger="click" :options="moreOptions" @select="(key: string) => emit('more', key)">
            <button type="button" class="icon-btn" title="更多"><NIcon size="16"><EllipsisHorizontalOutline /></NIcon></button>
          </NDropdown>
        </div>
      </div>
      <div v-if="respTab === 'body'" class="resp-subbar">
        <div class="view-tabs">
          <button type="button" :class="{ on: bodyView === 'json' }" :disabled="parsedJson === undefined" @click="bodyView = 'json'">JSON</button>
          <button type="button" :class="{ on: bodyView === 'tree' }" :disabled="parsedJson === undefined" @click="bodyView = 'tree'">Tree</button>
          <button type="button" :class="{ on: bodyView === 'raw' }" @click="bodyView = 'raw'">Raw</button>
          <button type="button" :class="{ on: bodyView === 'hex' }" @click="bodyView = 'hex'">Hex</button>
        </div>
        <div class="resp-actions">
          <button type="button" class="icon-btn" title="搜索" @click="searchOpen = !searchOpen"><NIcon size="16"><SearchOutline /></NIcon></button>
          <button type="button" class="icon-btn" title="格式化 JSON" @click="emit('format')">{}</button>
          <button type="button" class="icon-btn" title="复制" @click="emit('copy', '', 'resp')"><NIcon size="16"><CopyOutline /></NIcon></button>
          <button type="button" class="icon-btn" title="下载" @click="emit('download')"><NIcon size="16"><DownloadOutline /></NIcon></button>
        </div>
      </div>
      <div v-if="searchOpen && respTab === 'body'" class="resp-search">
        <input v-model="respSearch" placeholder="搜索响应内容" />
      </div>
      <div class="resp-main">
        <div v-if="respTab === 'body' && (bodyView === 'json' || bodyView === 'tree') && parsedJson !== undefined" class="json-wrap">
          <JsonView :data="parsedJson" :mode="bodyView" :search="respSearch" :expand-all="jsonExpanded" />
        </div>
        <LineNumberEditor
          v-else-if="respTab === 'body' && bodyView === 'raw'"
          :model-value="response.body"
          readonly
        />
        <pre v-else-if="respTab === 'body' && bodyView === 'hex'" class="hex-view">{{ hexDump }}</pre>
        <pre v-else-if="respTab === 'body'" class="resp-body">{{ response.body }}</pre>
        <div v-else-if="respTab === 'headers'" class="kv-list">
          <div v-for="(hitem, i) in response.headers" :key="i" class="kv-row">
            <span>{{ hitem.name }}</span>
            <span>{{ hitem.value }}</span>
            <button type="button" class="icon-btn" title="复制" @click="emit('copy', `${hitem.name}: ${hitem.value}`, '已复制')">
              <NIcon size="14"><CopyOutline /></NIcon>
            </button>
          </div>
        </div>
        <div v-else-if="respTab === 'cookies'" class="cookie-table">
          <div v-if="!parsedCookies.length" class="empty-hint">没有 Set-Cookie</div>
          <div v-else class="kv-head cookie-head">
            <div>Name</div><div>Value</div><div>Path</div><div></div>
          </div>
          <div v-for="item in parsedCookies" :key="item.raw" class="kv-row cookie-line">
            <span>{{ item.name }}</span>
            <span>{{ item.value }}</span>
            <span>{{ item.path }}</span>
            <button type="button" class="icon-btn" title="复制" @click="emit('copy', item.raw, '已复制 Cookie')">
              <NIcon size="14"><CopyOutline /></NIcon>
            </button>
          </div>
        </div>
        <div v-else class="perf-list">
          <div><span>HTTP</span><strong>{{ response.http_version || '-' }}</strong></div>
          <div><span>状态</span><strong :class="['badge', statusTone(response.status)]">{{ response.status }} {{ response.status_text }}</strong></div>
          <div><span>总耗时</span><strong>{{ response.time_ms }} ms</strong></div>
          <div><span>大小</span><strong>{{ formatSize(response.size) }}</strong></div>
          <div><span>Content-Type</span><strong>{{ response.content_type || '-' }}</strong></div>
        </div>
      </div>
    </template>
    <template v-else>
      <div class="resp-heading">响应</div>
      <div v-if="error" class="resp-empty" role="alert">
        <strong class="err">请求失败</strong>
        <div>{{ error }}</div>
      </div>
      <div v-else class="resp-empty" role="status">
        <NetworkIllustration response />
        <strong>{{ sending ? '正在发送请求…' : '等待发送请求' }}</strong>
        <div v-if="!sending">输入 URL 或粘贴 cURL，在地址栏按 <kbd>Enter</kbd> 发送</div>
      </div>
    </template>
  </div>
</template>

<style scoped>
.resp-pane {
  container-type: inline-size;
  flex: 1 1 0;
  min-width: 240px;
  min-height: 0;
  border-left: none;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--xb-surface);
}

.resp-tabs,
.resp-subbar {
  display: flex;
  align-items: center;
  min-height: 36px;
  overflow-x: auto;
  white-space: nowrap;
  padding: 0 8px 0 12px;
  border-bottom: 1px solid var(--xb-border);
  gap: 4px;
}

.resp-tabs button,
.view-tabs button {
  border: none;
  background: transparent;
  color: var(--xb-text-secondary);
  font-size: 13px;
  padding: 8px 8px;
  cursor: pointer;
}

.resp-tabs button.on,
.view-tabs button.on {
  color: var(--xb-text);
  font-weight: 600;
  box-shadow: inset 0 -2px 0 var(--xb-primary);
}

.view-tabs button:disabled {
  opacity: 0.35;
  cursor: not-allowed;
}

.resp-tabs-right,
.resp-actions,
.view-tabs {
  display: flex;
  align-items: center;
  gap: 4px;
}

.resp-tabs-right {
  margin-left: auto;
}

.resp-actions {
  margin-left: auto;
}

.ver-pill,
.status-pill {
  font-size: 12px;
  font-weight: 700;
  border-radius: 5px;
  padding: 1px 8px;
}

.ver-pill {
  color: var(--xb-text-secondary);
  background: var(--xb-surface-inset);
}

.status-pill.ok { color: #fff; background: #16a34a; }
.status-pill.warn { color: #fff; background: #d97706; }
.status-pill.err { color: #fff; background: #dc2626; }

.time-pill {
  font-size: 12px;
  font-weight: 650;
  color: var(--xb-text-secondary);
}

.icon-btn {
  width: 28px;
  height: 28px;
  border: none;
  background: transparent;
  color: var(--xb-text-muted);
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: 4px;
}

.icon-btn:hover {
  background: var(--xb-primary-soft);
  color: var(--xb-text);
}

.resp-search {
  padding: 6px 12px;
  border-bottom: 1px solid var(--xb-border);
}

.resp-search input {
  width: 100%;
  height: 30px;
  border: 1px solid var(--xb-border);
  border-radius: 4px;
  padding: 0 10px;
  outline: none;
  background: var(--xb-surface);
  color: var(--xb-text);
}

.resp-main {
  flex: 1 1 0;
  min-height: 0;
  overflow: auto;
  display: flex;
  flex-direction: column;
}

.json-wrap {
  flex: 1 1 0;
  min-height: 0;
  overflow: auto;
  padding: 6px 0 12px;
}

.hex-view,
.resp-body {
  margin: 0;
  padding: 10px 12px;
  font-family: 'Cascadia Code', Consolas, monospace;
  font-size: 12px;
  white-space: pre-wrap;
  word-break: break-all;
  overflow: auto;
}

.hex-view {
  white-space: pre;
}

.kv-list {
  padding: 8px 12px 16px;
}

.kv-head {
  display: grid;
  color: var(--xb-text-muted);
  font-size: 12px;
  border-bottom: 1px solid var(--xb-border);
  min-height: 34px;
}

.kv-row {
  display: grid;
  grid-template-columns: 180px 1fr;
  gap: 12px;
  padding: 6px 0;
  border-bottom: 1px solid var(--xb-border-soft);
  font-size: 12px;
}

.cookie-head,
.cookie-line {
  grid-template-columns: 140px 1fr 80px 36px !important;
}

.resp-main .kv-row {
  grid-template-columns: 180px 1fr 36px;
  align-items: center;
}

.perf-list {
  padding: 16px 20px;
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.badge.err { color: #dc2626; font-weight: 700; }
.badge.ok { color: #16a34a; font-weight: 700; }
.badge.warn { color: #d97706; font-weight: 700; }

.empty-hint {
  padding: 16px;
  color: var(--xb-text-muted);
}

@container (max-width: 500px) {
  .resp-tabs, .resp-subbar { padding: 0 5px; gap: 2px; }
  .resp-tabs button, .view-tabs button { font-size: 12px; padding: 7px 5px; }
  .resp-tabs-right { gap: 3px; }
}
@container (max-width: 400px) {
  .resp-tabs, .resp-subbar { flex-wrap: wrap; flex-shrink: 0; }
}
.resp-heading {
  padding: 0 16px;
  font-size: 13px;
  font-weight: 600;
  line-height: 32px;
  border-bottom: 1px solid var(--xb-border);
}
.resp-empty strong { font-size: 14px; color: var(--xb-text); }
.resp-empty strong.err { color: #dc2626; }
.resp-empty kbd {
  border: 1px solid var(--xb-border);
  border-radius: 4px;
  background: var(--xb-surface-inset);
  padding: 1px 4px;
  font-size: 11px;
}
.resp-empty {
  min-height: 0;
  overflow: auto;
  padding: 16px;
  text-align: center;
  overflow-wrap: anywhere;
  font-size: 12px;
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  color: var(--xb-text-secondary);
  gap: 8px;
}
</style>
