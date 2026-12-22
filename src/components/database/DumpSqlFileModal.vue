<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { NButton, NModal, NProgress, useMessage } from 'naive-ui'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { api, type DumpProgressEvent, type MysqlConfig } from '@/api'

const props = defineProps<{
  show: boolean
  serverName: string
  database: string
  mode: 'structure' | 'full'
  savePath: string
  cfg: MysqlConfig | null
}>()

const emit = defineEmits<{
  'update:show': [value: boolean]
}>()

const message = useMessage()
const running = ref(false)
const stopping = ref(false)
const finished = ref(false)
const cancelled = ref(false)
const failedMsg = ref('')

const jobId = ref('')
const currentTable = ref('')
const tableIndex = ref(0)
const totalTables = ref(0)
const rows = ref(0)
const bytes = ref(0)
const errors = ref(0)
const elapsedMs = ref(0)
const logs = ref<string[]>([])
const logBoxRef = ref<HTMLElement | null>(null)

let unlisten: UnlistenFn | null = null
let timer: ReturnType<typeof setInterval> | null = null
let startedAt = 0
let scrollRaf = 0

function formatBytes(n: number) {
  if (n >= 1024 * 1024) return `${(n / (1024 * 1024)).toFixed(2)} MB`
  if (n >= 1024) return `${(n / 1024).toFixed(1)} KB`
  return `${n} B`
}

function formatDuration(ms: number) {
  const totalSec = ms / 1000
  const mins = Math.floor(totalSec / 60)
  const secs = totalSec - mins * 60
  return `${String(mins).padStart(2, '0')}:${secs.toFixed(2).padStart(5, '0')}`
}

const percent = computed(() => {
  if (finished.value && !cancelled.value && !failedMsg.value) return 100
  if (totalTables.value <= 0) return 0
  return Math.min(99, Math.round((tableIndex.value / totalTables.value) * 100))
})

const modeLabel = computed(() => (props.mode === 'full' ? '结构和数据' : '仅结构'))

const progressStatus = computed<'default' | 'success' | 'error' | 'warning'>(() => {
  if (failedMsg.value) return 'error'
  if (cancelled.value) return 'warning'
  if (finished.value) return 'success'
  return 'default'
})

const progressColor = computed(() => {
  if (failedMsg.value) return '#ef4444'
  if (cancelled.value) return '#f59e0b'
  return 'var(--xb-primary, #10b981)'
})

const statusTag = computed(() => {
  if (running.value) return { text: `转储中 ${percent.value}%`, cls: 'running' }
  if (failedMsg.value) return { text: '失败', cls: 'err' }
  if (cancelled.value) return { text: '已停止', cls: 'warn' }
  if (finished.value) return { text: '已完成', cls: 'done' }
  return null
})

const speedText = computed(() => {
  if (!bytes.value || elapsedMs.value < 200) return ''
  const bps = bytes.value / (elapsedMs.value / 1000)
  if (bps >= 1024 * 1024) return `${(bps / (1024 * 1024)).toFixed(1)} MB/s`
  if (bps >= 1024) return `${(bps / 1024).toFixed(0)} KB/s`
  return `${Math.round(bps)} B/s`
})

const elapsedText = computed(() => formatDuration(elapsedMs.value))

function scrollLogsToBottom() {
  if (scrollRaf) return
  scrollRaf = requestAnimationFrame(() => {
    scrollRaf = 0
    void nextTick(() => {
      const el = logBoxRef.value
      if (el) el.scrollTop = el.scrollHeight
    })
  })
}

function appendLogs(lines: string[]) {
  if (!lines.length) return
  const next = logs.value.concat(lines)
  logs.value = next.length > 500 ? next.slice(-400) : next
  scrollLogsToBottom()
}

function stopTimer() {
  if (timer) {
    clearInterval(timer)
    timer = null
  }
}

async function startDump() {
  if (!props.cfg || !props.savePath || running.value) return
  running.value = true
  stopping.value = false
  finished.value = false
  cancelled.value = false
  failedMsg.value = ''
  currentTable.value = ''
  tableIndex.value = 0
  totalTables.value = 0
  rows.value = 0
  bytes.value = 0
  errors.value = 0
  elapsedMs.value = 0
  logs.value = []

  const id = `dump-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`
  jobId.value = id
  startedAt = performance.now()
  stopTimer()
  timer = setInterval(() => {
    elapsedMs.value = Math.max(elapsedMs.value, Math.round(performance.now() - startedAt))
  }, 100)

  try {
    if (!unlisten) {
      unlisten = await listen<DumpProgressEvent>('db:dump-progress', (ev) => {
        const p = ev.payload
        if (p.job_id !== jobId.value) return
        if (p.table) currentTable.value = p.table
        tableIndex.value = p.table_index
        if (p.total_tables > 0) totalTables.value = p.total_tables
        rows.value = p.rows
        bytes.value = p.bytes
        errors.value = p.errors
        elapsedMs.value = Math.max(elapsedMs.value, p.elapsed_ms)
        if (p.logs?.length) appendLogs(p.logs)
        if (p.done) {
          cancelled.value = p.cancelled
        }
      })
    }

    const res = await api.dumpDatabaseSqlToFile(props.cfg, props.mode, props.savePath, id)

    if (res.tables > 0) {
      tableIndex.value = res.tables
      if (totalTables.value < res.tables) totalTables.value = res.tables
    }
    rows.value = res.rows
    bytes.value = res.bytes
    errors.value = res.errors
    elapsedMs.value = Math.max(elapsedMs.value, res.elapsed_ms)
    finished.value = true
    cancelled.value = res.cancelled
    if (res.cancelled) {
      message.warning('已停止转储')
    } else {
      message.success(`转储完成，已保存到 ${res.path}`, { duration: 4000 })
    }
  } catch (e) {
    const err = String(e)
    failedMsg.value = err
    errors.value += 1
    appendLogs([`[DTF] ERROR: ${err}`])
    message.error(err)
  } finally {
    running.value = false
    stopping.value = false
    stopTimer()
  }
}

async function stopDump() {
  if (!running.value || !jobId.value || stopping.value) return
  stopping.value = true
  appendLogs(['[DTF] 正在停止转储…'])
  try {
    await api.cancelDumpDatabaseSql(jobId.value)
  } catch (e) {
    // 兼容异常情况：若停止指令失败，允许用户直接关闭弹窗
    appendLogs([`[DTF] 停止指令异常: ${String(e)}`])
    running.value = false
    stopping.value = false
    cancelled.value = true
    stopTimer()
  }
}

async function copyLogs() {
  try {
    await navigator.clipboard.writeText(logs.value.join('\n'))
    message.success('已复制日志', { duration: 1500 })
  } catch {
    message.error('复制失败')
  }
}

async function copyPath() {
  try {
    await navigator.clipboard.writeText(props.savePath)
    message.success('已复制文件路径', { duration: 1500 })
  } catch {
    message.error('复制失败')
  }
}

function closeModal() {
  if (running.value) {
    message.warning('正在转储中，请先点击「停止」')
    return
  }
  emit('update:show', false)
}

watch(
  () => props.show,
  (open) => {
    if (open) {
      void startDump()
    }
  },
  { immediate: true },
)

onBeforeUnmount(() => {
  stopTimer()
  if (scrollRaf) {
    cancelAnimationFrame(scrollRaf)
    scrollRaf = 0
  }
  unlisten?.()
  unlisten = null
})
</script>

<template>
  <NModal
    :show="show"
    preset="card"
    :mask-closable="!running"
    :closable="!running"
    :style="{ width: '660px', maxWidth: 'calc(100vw - 48px)' }"
    @update:show="(v) => { if (!v) closeModal() }"
  >
    <template #header>
      <div class="modal-head">
        <span class="modal-title">转储 SQL 文件</span>
        <span class="db-pill">{{ modeLabel }}</span>
        <span v-if="statusTag" class="status-pill" :class="statusTag.cls">
          <span v-if="running" class="pulse-dot" />
          {{ statusTag.text }}
        </span>
      </div>
    </template>

    <div class="dump-body">
      <div class="target-card">
        <div class="target-top">
          <div class="target-cell">
            <span class="target-k">服务器</span>
            <span class="target-v" :title="serverName">{{ serverName || '—' }}</span>
          </div>
          <div class="target-sep" />
          <div class="target-cell">
            <span class="target-k">数据库</span>
            <span class="target-v">{{ database || '—' }}</span>
          </div>
        </div>
        <div class="target-path-row">
          <span class="target-k">转储路径</span>
          <span class="target-path" :title="savePath">{{ savePath || '—' }}</span>
          <NButton v-if="savePath" size="tiny" quaternary @click="copyPath">复制</NButton>
        </div>
      </div>

      <div class="kpi-grid">
        <div class="kpi-card">
          <span class="kpi-label">已处理表</span>
          <span class="kpi-val">{{ tableIndex }}<small>{{ totalTables > 0 ? ` / ${totalTables}` : '' }}</small></span>
        </div>
        <div class="kpi-card">
          <span class="kpi-label">已传输记录</span>
          <span class="kpi-val">{{ rows.toLocaleString() }}<small> 行</small></span>
        </div>
        <div class="kpi-card">
          <span class="kpi-label">已写入大小</span>
          <span class="kpi-val">{{ formatBytes(bytes) }}<small v-if="speedText"> · {{ speedText }}</small></span>
        </div>
        <div class="kpi-card">
          <span class="kpi-label">耗时 / 错误</span>
          <span class="kpi-val">
            <span>{{ elapsedText }}</span>
            <span class="c-sep">/</span>
            <b :class="errors > 0 ? 'c-err' : 'c-muted'">{{ errors }}</b>
          </span>
        </div>
      </div>

      <div class="progress-block">
        <div class="progress-meta">
          <span class="progress-cur">
            {{ running && currentTable ? `正在导出：${currentTable}` : finished ? (cancelled ? '已停止转储' : '全部对象已转储完成') : '正在准备转储…' }}
          </span>
          <span class="progress-pct">{{ percent }}%</span>
        </div>
        <NProgress
          type="line"
          :percentage="percent"
          :color="progressColor"
          :status="progressStatus"
          :processing="running"
          :height="7"
          :border-radius="4"
          :show-indicator="false"
        />
      </div>

      <div class="console-shell">
        <div class="console-bar">
          <span class="console-title">
            <span class="console-dot" :class="{ active: running, ok: finished && !cancelled && !failedMsg, warn: cancelled, err: !!failedMsg }" />
            转储日志
            <span v-if="logs.length" class="console-count">（{{ logs.length }} 条）</span>
          </span>
          <NButton v-if="logs.length" size="tiny" quaternary @click="copyLogs">复制日志</NButton>
        </div>
        <div ref="logBoxRef" class="log-box">
          <div v-if="!logs.length" class="log-empty">正在初始化转储任务…</div>
          <div
            v-for="(line, idx) in logs"
            :key="idx"
            class="log-line"
            :class="{ error: line.includes('ERROR:'), done: line.includes('转储完成') }"
            :title="line"
          >{{ line }}</div>
        </div>
      </div>
    </div>

    <template #footer>
      <div class="modal-footer">
        <span v-if="running" class="running-tip">
          正在转储{{ speedText ? ` · ${speedText}` : '' }}…
        </span>
        <span v-else-if="finished" class="running-tip">
          {{ cancelled ? '转储已停止' : `转储完成，耗时 ${elapsedText}` }}
        </span>
        <div class="spacer" />
        <NButton v-if="running" size="small" type="error" :loading="stopping" @click="stopDump">停止</NButton>
        <NButton v-else size="small" type="primary" @click="closeModal">关闭</NButton>
      </div>
    </template>
  </NModal>
</template>

<style scoped>
.modal-head {
  display: flex;
  align-items: center;
  gap: 8px;
}

.modal-title {
  font-size: 16px;
  font-weight: 600;
  color: var(--xb-text);
}

.db-pill {
  padding: 2px 8px;
  border-radius: 999px;
  font-size: 12px;
  font-weight: 500;
  color: var(--xb-text-secondary);
  background: var(--xb-surface-inset, #f5f5f5);
  border: 1px solid var(--xb-border-soft);
}

.status-pill {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 2px 9px;
  border-radius: 999px;
  font-size: 12px;
  font-weight: 500;
  font-variant-numeric: tabular-nums;
}

.status-pill.running {
  color: var(--xb-primary, #10b981);
  background: rgba(16, 185, 129, 0.1);
}

.status-pill.done {
  color: #10b981;
  background: rgba(16, 185, 129, 0.12);
}

.status-pill.warn {
  color: #d97706;
  background: rgba(245, 158, 11, 0.12);
}

.status-pill.err {
  color: #dc2626;
  background: rgba(239, 68, 68, 0.12);
}

.pulse-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: currentColor;
  animation: xb-pulse 1.2s ease-in-out infinite;
}

@keyframes xb-pulse {
  0%, 100% { opacity: 1; transform: scale(1); }
  50% { opacity: 0.35; transform: scale(0.8); }
}

.dump-body {
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.target-card {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 10px 14px;
  border-radius: 10px;
  background: var(--xb-surface-inset, #fafafa);
  border: 1px solid var(--xb-border-soft);
}

.target-top {
  display: flex;
  align-items: center;
  gap: 16px;
}

.target-cell {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.target-sep {
  width: 1px;
  height: 26px;
  background: var(--xb-border);
}

.target-k {
  font-size: 11px;
  color: var(--xb-text-muted);
  flex-shrink: 0;
}

.target-v {
  font-size: 13px;
  font-weight: 500;
  color: var(--xb-text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.target-path-row {
  display: flex;
  align-items: center;
  gap: 8px;
  padding-top: 8px;
  border-top: 1px solid var(--xb-border-soft);
}

.target-path {
  flex: 1;
  min-width: 0;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 12px;
  color: var(--xb-text-secondary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.kpi-grid {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 8px;
}

.kpi-card {
  display: flex;
  flex-direction: column;
  gap: 3px;
  padding: 8px 11px;
  border-radius: 9px;
  background: var(--xb-surface-inset, #fafafa);
  border: 1px solid var(--xb-border-soft);
  min-width: 0;
}

.kpi-label {
  font-size: 11px;
  color: var(--xb-text-muted);
  white-space: nowrap;
}

.kpi-val {
  font-size: 13px;
  font-weight: 600;
  color: var(--xb-text);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.kpi-val small {
  font-size: 11px;
  font-weight: 400;
  color: var(--xb-text-muted);
}

.c-err {
  color: #ef4444;
  font-weight: 600;
}

.c-muted {
  color: var(--xb-text-secondary);
  font-weight: 600;
}

.c-sep {
  margin: 0 4px;
  color: var(--xb-text-muted);
  font-weight: 400;
}

.progress-block {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.progress-meta {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 12px;
}

.progress-cur {
  color: var(--xb-text-secondary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.progress-pct {
  font-weight: 600;
  color: var(--xb-text);
  font-variant-numeric: tabular-nums;
}

.console-shell {
  border-radius: 10px;
  border: 1px solid var(--xb-border);
  background: var(--xb-surface-inset, #fafafa);
  overflow: hidden;
}

.console-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 6px 12px;
  border-bottom: 1px solid var(--xb-border-soft);
  background: var(--xb-surface, #ffffff);
}

.console-title {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  font-size: 12px;
  font-weight: 500;
  color: var(--xb-text-secondary);
}

.console-count {
  font-weight: 400;
  color: var(--xb-text-muted);
}

.console-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--xb-text-muted);
}

.console-dot.active {
  background: var(--xb-primary, #10b981);
  animation: xb-pulse 1.2s ease-in-out infinite;
}

.console-dot.ok {
  background: #10b981;
}

.console-dot.warn {
  background: #f59e0b;
}

.console-dot.err {
  background: #ef4444;
}

.log-box {
  height: 232px;
  overflow-y: auto;
  padding: 8px 10px;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 12px;
  line-height: 1.65;
}

.log-empty {
  color: var(--xb-text-muted);
  text-align: center;
  padding-top: 88px;
  font-family: var(--xb-font);
  font-size: 12.5px;
}

.log-line {
  padding: 1px 6px;
  border-radius: 4px;
  color: var(--xb-text-secondary);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.log-line:hover {
  background: var(--xb-primary-soft, rgba(0, 0, 0, 0.04));
}

.log-line.done {
  color: #059669;
  font-weight: 600;
}

.log-line.error {
  color: #dc2626;
  background: rgba(239, 68, 68, 0.08);
  white-space: pre-wrap;
  word-break: break-word;
  margin: 2px 0;
  padding: 3px 6px;
}

.modal-footer {
  display: flex;
  align-items: center;
  gap: 8px;
}

.spacer {
  flex: 1;
}

.running-tip {
  font-size: 12px;
  color: var(--xb-text-muted);
  font-variant-numeric: tabular-nums;
}
</style>
