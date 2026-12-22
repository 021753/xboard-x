<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import {
  NButton,
  NCheckbox,
  NInput,
  NModal,
  NProgress,
  NSelect,
  NTabPane,
  NTabs,
  useMessage,
} from 'naive-ui'
import { api, type MysqlConfig, type SqlFileLogLine } from '@/api'
import type { UnlistenFn } from '@tauri-apps/api/event'

const props = defineProps<{
  show: boolean
  serverName: string
  database: string
  cfg: MysqlConfig | null
}>()

const emit = defineEmits<{
  'update:show': [value: boolean]
  done: []
}>()

const message = useMessage()
const activeTab = ref<'general' | 'log'>('general')
const filePath = ref('')
const encoding = ref('utf-8')
const continueOnError = ref(true)
const multiQuery = ref(true)
const disableAutocommit = ref(true)

const picking = ref(false)
const running = ref(false)
const stopping = ref(false)
const currentRunId = ref('')
const processed = ref(0)
const total = ref(0)
const succeeded = ref(0)
const failed = ref(0)
const bytesRead = ref(0)
const totalBytes = ref(0)
const elapsedMs = ref(0)
const finished = ref(false)
const cancelled = ref(false)
const logs = ref<SqlFileLogLine[]>([])
const logBoxRef = ref<HTMLElement | null>(null)

let unlisten: UnlistenFn | null = null
let scrollRaf = 0

const encodingOptions = [
  { label: '65001 (UTF-8)', value: 'utf-8' },
  { label: '1200 (UTF-16LE)', value: 'utf-16le' },
  { label: '1201 (UTF-16BE)', value: 'utf-16be' },
  { label: '936 (GBK / GB18030)', value: 'gbk' },
  { label: '28591 (ISO-8859-1 / Latin1)', value: 'latin1' },
]

const percent = computed(() => {
  if (finished.value) return 100
  if (totalBytes.value > 0) {
    return Math.min(99, Math.round((bytesRead.value / totalBytes.value) * 100))
  }
  if (!total.value) return 0
  return Math.min(100, Math.round((processed.value / total.value) * 100))
})

function formatBytes(n: number) {
  if (n >= 1024 * 1024) return `${(n / (1024 * 1024)).toFixed(1)} MB`
  if (n >= 1024) return `${(n / 1024).toFixed(0)} KB`
  return `${n} B`
}

const bytesText = computed(() => {
  if (!totalBytes.value) return ''
  return `${formatBytes(bytesRead.value)} / ${formatBytes(totalBytes.value)}`
})

const progressStatus = computed<'default' | 'success' | 'error' | 'warning'>(() => {
  if (cancelled.value) return 'warning'
  if (finished.value && failed.value > 0) return 'warning'
  if (finished.value) return 'success'
  return 'default'
})

const elapsedText = computed(() => `${(elapsedMs.value / 1000).toFixed(2)}s`)

const speedText = computed(() => {
  if (!bytesRead.value || elapsedMs.value < 200) return ''
  const bps = bytesRead.value / (elapsedMs.value / 1000)
  if (bps >= 1024 * 1024) return `${(bps / (1024 * 1024)).toFixed(1)} MB/s`
  if (bps >= 1024) return `${(bps / 1024).toFixed(0)} KB/s`
  return `${Math.round(bps)} B/s`
})

const progressColor = computed(() => {
  if (cancelled.value || (finished.value && failed.value > 0)) return '#f59e0b'
  return 'var(--xb-primary, #10b981)'
})

const statusTag = computed(() => {
  if (running.value) return { text: `运行中 ${percent.value}%`, cls: 'running' }
  if (cancelled.value) return { text: '已停止', cls: 'warn' }
  if (finished.value && failed.value > 0) return { text: `完成（${failed.value} 错）`, cls: 'warn' }
  if (finished.value) return { text: '已完成', cls: 'done' }
  return null
})

watch(
  () => props.show,
  (open) => {
    if (!open) return
    if (!running.value) {
      activeTab.value = 'general'
      processed.value = 0
      total.value = 0
      succeeded.value = 0
      failed.value = 0
      bytesRead.value = 0
      totalBytes.value = 0
      elapsedMs.value = 0
      finished.value = false
      cancelled.value = false
      logs.value = []
    }
  },
)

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

let modalDisposed = false
let listenPromise: Promise<void> | null = null

async function ensureListener() {
  if (unlisten || modalDisposed) return
  if (listenPromise) return listenPromise
  listenPromise = api
    .listenSqlFileProgress((ev) => {
      if (ev.run_id !== currentRunId.value) return
      processed.value = ev.processed
      if (ev.total > 0) total.value = ev.total
      succeeded.value = ev.succeeded
      failed.value = ev.failed
      if (typeof ev.bytes_read === 'number') bytesRead.value = ev.bytes_read
      if (typeof ev.total_bytes === 'number') totalBytes.value = ev.total_bytes
      elapsedMs.value = ev.elapsed_ms
      finished.value = ev.finished
      cancelled.value = ev.cancelled
      if (ev.logs?.length) {
        const next = logs.value.concat(ev.logs)
        logs.value = next.length > 500 ? next.slice(-400) : next
        scrollLogsToBottom()
      }
    })
    .then((fn) => {
      if (modalDisposed) {
        fn()
        return
      }
      unlisten = fn
    })
    .finally(() => {
      listenPromise = null
    })
  return listenPromise
}

onBeforeUnmount(() => {
  modalDisposed = true
  if (scrollRaf) {
    cancelAnimationFrame(scrollRaf)
    scrollRaf = 0
  }
  if (unlisten) {
    unlisten()
    unlisten = null
  }
})

async function pickSqlFile() {
  picking.value = true
  try {
    const path = await api.pickFile({
      title: '选择 SQL 文件',
      filter_name: 'SQL 文件',
      extensions: ['sql', 'txt'],
    })
    if (path) filePath.value = path
  } catch (e) {
    const err = String(e)
    if (!err.includes('取消')) message.error(err)
  } finally {
    picking.value = false
  }
}

async function startRun() {
  if (running.value) return
  if (!props.cfg) {
    message.warning('请先连接数据库')
    return
  }
  const path = filePath.value.trim()
  if (!path) {
    message.warning('请先选择要运行的 SQL 文件')
    return
  }

  await ensureListener()
  const runId = crypto.randomUUID()
  currentRunId.value = runId
  running.value = true
  stopping.value = false
  processed.value = 0
  total.value = 0
  succeeded.value = 0
  failed.value = 0
  bytesRead.value = 0
  totalBytes.value = 0
  elapsedMs.value = 0
  finished.value = false
  cancelled.value = false
  logs.value = []
  activeTab.value = 'log'

  try {
    const summary = await api.runSqlFile({
      run_id: runId,
      cfg: props.cfg,
      file_path: path,
      encoding: encoding.value,
      continue_on_error: continueOnError.value,
      multi_query: multiQuery.value,
      disable_autocommit: disableAutocommit.value,
    })
    processed.value = summary.processed
    total.value = summary.total
    succeeded.value = summary.succeeded
    failed.value = summary.failed
    elapsedMs.value = summary.elapsed_ms
    cancelled.value = summary.cancelled
    finished.value = true
    if (summary.cancelled) {
      message.warning('已停止运行 SQL 文件')
    } else if (summary.failed > 0) {
      message.warning(`运行完成，成功 ${summary.succeeded} 条，错误 ${summary.failed} 条`)
    } else {
      message.success(`运行成功，共执行 ${summary.succeeded} 条语句`)
    }
    emit('done')
  } catch (e) {
    const err = String(e)
    logs.value.push({ level: 'error', text: `[ERR] ${err}` })
    scrollLogsToBottom()
    message.error(err)
  } finally {
    running.value = false
    stopping.value = false
  }
}

async function stopRun() {
  if (!running.value || !currentRunId.value || stopping.value) return
  stopping.value = true
  try {
    await api.cancelSqlFile(currentRunId.value)
  } catch (e) {
    message.error(String(e))
  }
}

async function copyLogs() {
  const text = logs.value.map((l) => l.text).join('\n')
  if (!text) return
  try {
    await navigator.clipboard.writeText(text)
    message.success('日志已复制', { duration: 1500 })
  } catch {
    message.error('复制失败')
  }
}

function closeModal() {
  if (running.value) {
    message.warning('SQL 文件正在运行中，请先停止或等待完成')
    return
  }
  emit('update:show', false)
}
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
        <span class="modal-title">运行 SQL 文件</span>
        <span v-if="database" class="db-pill">{{ database }}</span>
        <span v-if="statusTag" class="status-pill" :class="statusTag.cls">
          <span v-if="running" class="pulse-dot" />
          {{ statusTag.text }}
        </span>
      </div>
    </template>

    <NTabs v-model:value="activeTab" type="line" size="small" class="run-sql-tabs">
      <NTabPane name="general" tab="常规">
        <div class="run-form">
          <div class="target-card">
            <div class="target-cell">
              <span class="target-k">服务器</span>
              <span class="target-v" :title="serverName">{{ serverName || '—' }}</span>
            </div>
            <div class="target-sep" />
            <div class="target-cell">
              <span class="target-k">目标数据库</span>
              <span class="target-v">{{ database || '—' }}</span>
            </div>
          </div>

          <div class="form-row">
            <span class="row-label">SQL 文件</span>
            <div class="row-ctrl file-picker">
              <NInput
                v-model:value="filePath"
                size="small"
                :disabled="running"
                placeholder="请选择 .sql 文件"
              />
              <NButton size="small" :disabled="running" :loading="picking" @click="pickSqlFile">选择…</NButton>
            </div>
          </div>
          <div class="form-row">
            <span class="row-label">文件编码</span>
            <div class="row-ctrl">
              <NSelect
                v-model:value="encoding"
                size="small"
                :disabled="running"
                :options="encodingOptions"
              />
            </div>
          </div>
          <div class="form-checks">
            <NCheckbox v-model:checked="continueOnError" :disabled="running">遇到错误时继续执行</NCheckbox>
            <NCheckbox v-model:checked="multiQuery" :disabled="running">批量合并多条查询（大幅提速）</NCheckbox>
            <NCheckbox v-model:checked="disableAutocommit" :disabled="running">关闭自动提交（分批提交事务）</NCheckbox>
          </div>
        </div>
      </NTabPane>

      <NTabPane name="log" tab="消息日志">
        <div class="log-pane">
          <div class="kpi-grid">
            <div class="kpi-card">
              <span class="kpi-label">已处理语句</span>
              <span class="kpi-val">{{ processed.toLocaleString() }}<small>{{ total > 0 ? ` / ${total.toLocaleString()}` : ' 条' }}</small></span>
            </div>
            <div class="kpi-card">
              <span class="kpi-label">读取进度</span>
              <span class="kpi-val">{{ bytesText || '—' }}</span>
            </div>
            <div class="kpi-card">
              <span class="kpi-label">成功 / 错误</span>
              <span class="kpi-val">
                <b class="c-ok">{{ succeeded.toLocaleString() }}</b>
                <span class="c-sep">/</span>
                <b :class="failed > 0 ? 'c-err' : 'c-muted'">{{ failed.toLocaleString() }}</b>
              </span>
            </div>
            <div class="kpi-card">
              <span class="kpi-label">耗时{{ speedText ? ' · 速率' : '' }}</span>
              <span class="kpi-val">{{ elapsedText }}<small v-if="speedText"> · {{ speedText }}</small></span>
            </div>
          </div>

          <div class="progress-wrap">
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
            <span class="progress-pct">{{ percent }}%</span>
          </div>

          <div class="console-shell">
            <div class="console-bar">
              <span class="console-title">
                <span class="console-dot" :class="{ active: running, ok: finished && !failed && !cancelled, warn: cancelled || failed > 0 }" />
                执行日志
                <span v-if="logs.length" class="console-count">（{{ logs.length }} 条）</span>
              </span>
              <NButton v-if="logs.length" size="tiny" quaternary @click="copyLogs">复制日志</NButton>
            </div>
            <div ref="logBoxRef" class="log-box">
              <div v-if="!logs.length" class="log-empty">点击下方「开始」运行 SQL 文件，执行日志将实时显示在这里。</div>
              <div
                v-for="(line, idx) in logs"
                :key="idx"
                class="log-line"
                :class="line.level"
                :title="line.text"
              >{{ line.text }}</div>
            </div>
          </div>
        </div>
      </NTabPane>
    </NTabs>

    <template #footer>
      <div class="modal-footer">
        <span v-if="running" class="running-tip">
          正在导入{{ speedText ? ` · ${speedText}` : '' }}…
        </span>
        <span v-else-if="finished" class="running-tip">
          {{ cancelled ? '导入已手动停止' : `导入完成，耗时 ${elapsedText}` }}
        </span>
        <div class="spacer" />
        <NButton v-if="running" size="small" type="error" :loading="stopping" @click="stopRun">停止</NButton>
        <NButton v-else size="small" type="primary" :disabled="!filePath.trim()" @click="startRun">开始</NButton>
        <NButton size="small" :disabled="running" @click="closeModal">关闭</NButton>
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

.run-sql-tabs :deep(.n-tabs-nav) {
  margin-bottom: 14px;
}

.run-form {
  display: flex;
  flex-direction: column;
  gap: 14px;
  padding: 2px 0 6px;
}

.target-card {
  display: flex;
  align-items: center;
  gap: 16px;
  padding: 10px 14px;
  border-radius: 10px;
  background: var(--xb-surface-inset, #fafafa);
  border: 1px solid var(--xb-border-soft);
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
  height: 28px;
  background: var(--xb-border);
}

.target-k {
  font-size: 11px;
  color: var(--xb-text-muted);
}

.target-v {
  font-size: 13px;
  font-weight: 500;
  color: var(--xb-text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.form-row {
  display: flex;
  align-items: center;
  gap: 12px;
}

.row-label {
  width: 68px;
  flex-shrink: 0;
  font-size: 13px;
  color: var(--xb-text-secondary);
}

.row-ctrl {
  flex: 1;
  min-width: 0;
}

.file-picker {
  display: flex;
  align-items: center;
  gap: 8px;
}

.form-checks {
  display: flex;
  flex-direction: column;
  gap: 9px;
  padding: 10px 14px;
  margin-left: 80px;
  border-radius: 10px;
  background: var(--xb-surface-inset, #fafafa);
  border: 1px solid var(--xb-border-soft);
}

.log-pane {
  display: flex;
  flex-direction: column;
  gap: 12px;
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

.c-ok {
  color: #10b981;
  font-weight: 600;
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

.progress-wrap {
  display: flex;
  align-items: center;
  gap: 10px;
}

.progress-wrap :deep(.n-progress) {
  flex: 1;
}

.progress-pct {
  width: 38px;
  text-align: right;
  font-size: 12px;
  font-weight: 600;
  color: var(--xb-text-secondary);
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

.log-box {
  height: 256px;
  overflow-y: auto;
  padding: 8px 10px;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 12px;
  line-height: 1.65;
}

.log-empty {
  color: var(--xb-text-muted);
  text-align: center;
  padding-top: 96px;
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

.log-line.info {
  color: var(--xb-text);
  font-weight: 500;
}

.log-line.error {
  color: #dc2626;
  background: rgba(239, 68, 68, 0.08);
  white-space: pre-wrap;
  word-break: break-word;
  margin: 2px 0;
  padding: 3px 6px;
}

.log-line.success {
  color: #059669;
  font-weight: 600;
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
