<script setup lang="ts">
import { computed, onUnmounted, reactive, ref, watch } from 'vue'
import { NButton, NDropdown, NIcon, NInputNumber, NSelect, NTooltip, useMessage, type DropdownOption } from 'naive-ui'
import { HelpCircleOutline, PlayOutline, PulseOutline, CopyOutline, DownloadOutline } from '@vicons/ionicons5'
import { api } from '@/api'
import { useAiDrawerStore } from '@/stores/aiDrawer'
import { looksLikeCurl, parseCurl } from '@/utils/curlHttp'
import { createTab, useApiTesterStore, type ApiTab, type ApiTestCase, type KvRow } from '@/stores/apiTester'
import {
  DEFAULT_LOAD_CONFIG,
  LOAD_PRESETS,
  formatLoadMs,
  hitOk,
  percentile,
  sleep,
  toLoadReportMarkdown,
  type LoadConfig,
  type LoadErrorSample,
  type LoadHit,
  type LoadPoint,
  type LoadReport,
} from '@/utils/loadTest'
import {
  loadReportFileName,
  toLoadReportDocx,
  toLoadReportHtml,
  toLoadReportPdf,
  type LoadExportKind,
} from '@/utils/loadReportExport'

const props = defineProps<{
  current: ApiTab
  cases: ApiTestCase[]
  execute: (tab: ApiTab) => Promise<LoadHit>
  focusTarget?: string
  aiOpen?: boolean
}>()

const emit = defineEmits<{ 'update:aiOpen': [boolean] }>()
void emit

const message = useMessage()
const REPORTS_KEY = 'xb-api-load-reports-v1'
const CONFIG_KEY = 'xb-api-load-config-v1'

function loadJson<T>(key: string, fallback: T): T {
  try {
    const raw = localStorage.getItem(key)
    return raw ? (JSON.parse(raw) as T) : fallback
  } catch {
    return fallback
  }
}

const tester = useApiTesterStore()
const config = reactive<LoadConfig>({ ...DEFAULT_LOAD_CONFIG, ...loadJson(CONFIG_KEY, {}) })
const caseIds = ref<string[]>(props.cases.filter((c) => c.enabled).map((c) => c.id))
const reqPane = ref<'params' | 'headers' | 'body'>('headers')
const reqOpen = ref(false)
const drafts = new Map<string, ApiTab>()

function uid() {
  return `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`
}
function emptyRow(): KvRow {
  return { id: uid(), enabled: false, key: '', value: '', kind: 'text' }
}

const running = ref(false)
const stopping = ref(false)
const startedAt = ref(0)
const elapsed = ref(0)
const sent = ref(0)
const ok = ref(0)
const fail = ref(0)
const bytes = ref(0)
const latencies = ref<number[]>([])
const statuses = ref<Record<string, number>>({})
const series = ref<LoadPoint[]>([])
const errors = ref<LoadErrorSample[]>([])
const lastReport = ref<LoadReport | null>(null)
const reports = ref<LoadReport[]>(loadJson(REPORTS_KEY, []))
const pane = ref<'live' | 'history'>('live')
let stopFlag = false
let tickTimer = 0
let persistTimer = 0

const sourceOptions = computed(() => [
  { label: '当前请求', value: 'current' },
  ...tester.loadTargets.map((t) => ({ label: t.name, value: t.id })),
  { label: '测试用例', value: 'cases' },
])
const methodOptions = [
  { label: 'GET', value: 'GET' },
  { label: 'POST', value: 'POST' },
  { label: 'PUT', value: 'PUT' },
  { label: 'PATCH', value: 'PATCH' },
  { label: 'DELETE', value: 'DELETE' },
  { label: 'HEAD', value: 'HEAD' },
  { label: 'OPTIONS', value: 'OPTIONS' },
]
const bodyKindOptions = [
  { label: '无', value: 'none' },
  { label: 'JSON', value: 'json' },
  { label: 'Text', value: 'text' },
  { label: 'Raw', value: 'raw' },
  { label: 'x-www-form-urlencoded', value: 'urlencoded' },
  { label: 'Form-data', value: 'form' },
]
const modeOptions = [
  { label: '按次数', value: 'count' },
  { label: '按时长', value: 'duration' },
]
const expectOptions = [
  { label: 'HTTP 2xx', value: '2xx' },
  { label: '任意响应', value: 'any' },
  { label: '状态 200', value: 200 },
  { label: '状态 201', value: 201 },
  { label: '状态 204', value: 204 },
]

const savedTarget = computed(() => tester.loadTargets.find((t) => t.id === config.source) || null)

const liveReq = computed(() => {
  if (config.source === 'current' || config.source === 'cases' || !savedTarget.value) return props.current
  let draft = drafts.get(config.source)
  if (!draft) {
    draft = reactive(createTab(savedTarget.value.snapshot))
    drafts.set(config.source, draft)
  }
  return draft
})

const targetLabel = computed(() => {
  if (config.source === 'cases') {
    const n = selectedCases.value.length
    return n ? `${n} 条测试用例` : '未选择用例'
  }
  if (savedTarget.value) return `${liveReq.value.method} ${liveReq.value.url || '(空 URL)'}`
  return `${props.current.method} ${props.current.url || '(空 URL)'}`
})

function kvCount(rows: KvRow[]) {
  return rows.filter((r) => r.enabled && r.key).length
}

const reqSummary = computed(() => {
  const req = liveReq.value
  const params = kvCount(req.params)
  const headers = kvCount(req.headers)
  const body =
    req.bodyKind === 'none'
      ? '无 Body'
      : req.bodyKind === 'urlencoded' || req.bodyKind === 'form'
        ? `${req.bodyKind} ${kvCount(req.form)}`
        : req.bodyKind.toUpperCase()
  return { params, headers, body }
})

const selectedCases = computed(() => props.cases.filter((c) => caseIds.value.includes(c.id)))

const opened = ref<LoadReport | null>(null)

const stats = computed(() => {
  if (opened.value && !running.value) {
    const r = opened.value
    const sec = Math.max(r.elapsed_ms / 1000, 0.001)
    return {
      min: r.min,
      max: r.max,
      avg: r.avg,
      p50: r.p50,
      p95: r.p95,
      p99: r.p99,
      rps: r.rps,
      qps: r.qps ?? r.rps,
      tps: r.tps ?? r.ok / sec,
      rate: r.sent ? (r.ok / r.sent) * 100 : 0,
    }
  }
  const times = latencies.value
  const min = times.length ? Math.min(...times) : 0
  const max = times.length ? Math.max(...times) : 0
  const avg = times.length ? times.reduce((a, b) => a + b, 0) / times.length : 0
  const sec = Math.max(elapsed.value / 1000, 0.001)
  return {
    min,
    max,
    avg,
    p50: percentile(times, 50),
    p95: percentile(times, 95),
    p99: percentile(times, 99),
    rps: sent.value / sec,
    qps: sent.value / sec,
    tps: ok.value / sec,
    rate: sent.value ? (ok.value / sent.value) * 100 : 0,
  }
})

function presetActive(id: string) {
  const item = LOAD_PRESETS.find((p) => p.id === id)
  if (!item) return false
  return Object.entries(item.patch).every(([k, v]) => (config as Record<string, unknown>)[k] === v)
}

const progress = computed(() => {
  if (config.mode === 'count') return Math.min(100, (sent.value / Math.max(config.total, 1)) * 100)
  return Math.min(100, (elapsed.value / Math.max(config.durationSec * 1000, 1)) * 100)
})

const statusRows = computed(() =>
  Object.entries(statuses.value)
    .sort((a, b) => Number(b[1]) - Number(a[1]))
    .map(([code, n]) => ({ code, n, pct: ((n / Math.max(sent.value, 1)) * 100).toFixed(1) })),
)

function persistConfig() {
  window.clearTimeout(persistTimer)
  persistTimer = window.setTimeout(() => {
    localStorage.setItem(CONFIG_KEY, JSON.stringify(config))
  }, 200)
}

if (config.source !== 'current' && config.source !== 'cases' && !tester.loadTargets.some((t) => t.id === config.source)) {
  config.source = 'current'
}

watch(
  () => props.focusTarget,
  (id) => {
    if (!id || running.value) return
    config.source = tester.loadTargets.some((t) => t.id === id) ? id : 'current'
    pane.value = 'live'
    persistConfig()
  },
  { immediate: true },
)

watch(
  () => liveReq.value.id,
  () => {
    ensureRows(liveReq.value.params)
    ensureRows(liveReq.value.headers)
    ensureRows(liveReq.value.form)
  },
  { immediate: true },
)

watch(
  liveReq,
  (req) => {
    const item = savedTarget.value
    if (!item) return
    tester.updateLoadTarget(item.id, {
      method: req.method,
      url: req.url,
      name: item.name,
      params: req.params,
      headers: req.headers,
      bodyKind: req.bodyKind,
      bodyText: req.bodyText,
      form: req.form,
      authType: req.authType,
      authToken: req.authToken,
      authUser: req.authUser,
      authPass: req.authPass,
      authKey: req.authKey,
      authValue: req.authValue,
      authIn: req.authIn,
      timeoutMs: req.timeoutMs,
      followRedirects: req.followRedirects,
      sslVerify: req.sslVerify,
      useCookie: req.useCookie,
    })
  },
  { deep: true },
)

function ensureRows(rows: KvRow[]) {
  if (!rows.some((r) => !r.key && !r.value && !r.fileName)) rows.push(emptyRow())
}

function onKvInput(row: KvRow, rows: KvRow[]) {
  if (row.key || row.value) row.enabled = true
  ensureRows(rows)
}

function removeKv(rows: KvRow[], id: string) {
  const i = rows.findIndex((r) => r.id === id)
  if (i >= 0) rows.splice(i, 1)
  ensureRows(rows)
}

function applyPreset(id: string) {
  const item = LOAD_PRESETS.find((p) => p.id === id)
  if (!item) return
  Object.assign(config, item.patch)
  persistConfig()
}

function toggleCase(id: string) {
  if (caseIds.value.includes(id)) caseIds.value = caseIds.value.filter((x) => x !== id)
  else caseIds.value = [...caseIds.value, id]
}

function sources(): ApiTab[] {
  if (config.source === 'cases') {
    return selectedCases.value.map((c) => createTab(c.snapshot)).filter((t) => t.url.trim())
  }
  return [createTab(liveReq.value)]
}

function record(hit: LoadHit) {
  sent.value += 1
  bytes.value += hit.size || 0
  const code = String(hit.status || 0)
  statuses.value = { ...statuses.value, [code]: (statuses.value[code] || 0) + 1 }
  if (hit.ok) ok.value += 1
  else {
    fail.value += 1
    errors.value = [
      { at: Date.now(), status: hit.status, time_ms: hit.time_ms, error: hit.error || `HTTP ${hit.status || '失败'}` },
      ...errors.value,
    ].slice(0, 30)
  }
  if (hit.time_ms >= 0) latencies.value = [...latencies.value.slice(-3999), hit.time_ms]
}

function snapshotSeries() {
  const t = Math.max(0, Math.round(elapsed.value / 1000))
  const prev = series.value[series.value.length - 1]
  const delta = Math.max(0, sent.value - (prev?.sent || 0))
  const slice = latencies.value.slice(-Math.max(delta, 1))
  const avg = slice.length ? slice.reduce((a, b) => a + b, 0) / slice.length : 0
  series.value = [...series.value, { t, sent: sent.value, rps: delta, avg, err: fail.value }].slice(-180)
}

const CHART_W = 320
const CHART_H = 72

type ChartPoint = { x: number; y: number; v: number; t: number }
type ChartModel = {
  path: string
  max: number
  maxLabel: string
  midLabel: string
  points: ChartPoint[]
}

function formatChartTick(v: number, kind: 'rps' | 'avg') {
  if (kind === 'avg' && v >= 1) return `${Math.round(v)}`
  if (v >= 100) return `${Math.round(v)}`
  return v.toFixed(1)
}

function buildChart(kind: 'rps' | 'avg'): ChartModel {
  const list = series.value
  const values = list.map((p) => p[kind])
  const max = Math.max(...values, 1)
  const points: ChartPoint[] = list.map((p, i) => {
    const x = list.length <= 1 ? CHART_W / 2 : (i / (list.length - 1)) * CHART_W
    const y = 4 + (CHART_H - 8) * (1 - p[kind] / max)
    return { x, y, v: p[kind], t: p.t }
  })
  const path =
    points.length < 2
      ? ''
      : points.map((pt, i) => `${i ? 'L' : 'M'}${pt.x.toFixed(1)} ${pt.y.toFixed(1)}`).join(' ')
  return {
    path,
    max,
    maxLabel: formatChartTick(max, kind),
    midLabel: formatChartTick(max / 2, kind),
    points,
  }
}

const rpsChart = computed(() => buildChart('rps'))
const avgChart = computed(() => buildChart('avg'))
const hover = ref<{ kind: 'rps' | 'avg'; i: number } | null>(null)

function hoverPoint(kind: 'rps' | 'avg') {
  if (!hover.value || hover.value.kind !== kind) return null
  return (kind === 'rps' ? rpsChart.value : avgChart.value).points[hover.value.i] || null
}

const hoverRps = computed(() => hoverPoint('rps'))
const hoverAvg = computed(() => hoverPoint('avg'))

function onChartMove(e: MouseEvent, kind: 'rps' | 'avg') {
  const el = e.currentTarget as HTMLElement
  const rect = el.getBoundingClientRect()
  const x = ((e.clientX - rect.left) / Math.max(rect.width, 1)) * CHART_W
  const points = (kind === 'rps' ? rpsChart.value : avgChart.value).points
  if (!points.length) return
  let best = 0
  let bestD = Infinity
  points.forEach((p, i) => {
    const d = Math.abs(p.x - x)
    if (d < bestD) {
      bestD = d
      best = i
    }
  })
  hover.value = { kind, i: best }
}

function buildReport(): LoadReport {
  const src = sources()[0]
  return {
    id: `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`,
    at: startedAt.value || Date.now(),
    name: config.source === 'cases' ? `用例 ×${selectedCases.value.length}` : src?.name || '当前请求',
    url: src?.url || '',
    method: src?.method || 'GET',
    config: { ...config },
    elapsed_ms: elapsed.value,
    sent: sent.value,
    ok: ok.value,
    fail: fail.value,
    bytes: bytes.value,
    rps: stats.value.rps,
    qps: stats.value.qps,
    tps: stats.value.tps,
    min: stats.value.min,
    avg: stats.value.avg,
    p50: stats.value.p50,
    p95: stats.value.p95,
    p99: stats.value.p99,
    max: stats.value.max,
    statuses: { ...statuses.value },
    series: [...series.value],
    errors: [...errors.value],
  }
}

function saveReport(report: LoadReport) {
  lastReport.value = report
  reports.value = [report, ...reports.value].slice(0, 20)
  localStorage.setItem(REPORTS_KEY, JSON.stringify(reports.value))
}

function resetLive() {
  sent.value = 0
  ok.value = 0
  fail.value = 0
  bytes.value = 0
  elapsed.value = 0
  latencies.value = []
  statuses.value = {}
  series.value = []
  errors.value = []
}

async function runOne(tab: ApiTab): Promise<LoadHit> {
  const timeoutMs = Math.max(1000, Number(config.timeoutMs) || 15000)
  const hit = await props.execute({ ...tab, timeoutMs })
  return { ...hit, ok: !hit.error && hitOk(hit.status, config.expect) }
}

async function start() {
  if (running.value) return
  const list = sources()
  if (!list.length || !list[0].url.trim()) {
    message.warning(config.source === 'cases' ? '请先勾选用例，且用例要有 URL' : '请先填写请求 URL')
    return
  }
  const vus = Math.min(100, Math.max(1, Math.round(config.vus) || 1))
  const total = Math.min(10000, Math.max(1, Math.round(config.total) || 1))
  const durationMs = Math.min(300, Math.max(1, config.durationSec)) * 1000
  const rampMs = Math.max(0, config.rampSec) * 1000
  config.vus = vus
  config.total = total
  persistConfig()
  stopFlag = false
  stopping.value = false
  running.value = true
  opened.value = null
  startedAt.value = Date.now()
  resetLive()
  pane.value = 'live'
  tickTimer = window.setInterval(() => {
    elapsed.value = Date.now() - startedAt.value
    snapshotSeries()
  }, 1000)

  let cursor = 0
  let issued = 0
  const workers = Array.from({ length: vus }, (_, i) =>
    (async () => {
      const delay = vus > 1 && rampMs > 0 ? (rampMs * i) / vus : 0
      if (delay) await sleep(delay)
      while (!stopFlag) {
        if (config.mode === 'count') {
          if (issued >= total) break
          issued += 1
        } else if (Date.now() - startedAt.value >= durationMs) break
        const tab = list[cursor % list.length]
        cursor += 1
        record(await runOne(tab))
        if (config.thinkMs > 0) await sleep(config.thinkMs)
      }
    })(),
  )
  try {
    await Promise.all(workers)
  } finally {
    window.clearInterval(tickTimer)
    elapsed.value = Date.now() - startedAt.value
    snapshotSeries()
    running.value = false
    stopping.value = false
    const report = buildReport()
    saveReport(report)
    message.success(stopFlag ? '压测已停止，报告已保存' : '压测完成，报告已保存')
  }
}

function stop() {
  if (!running.value) return
  stopFlag = true
  stopping.value = true
}

function openReport(item: LoadReport) {
  lastReport.value = item
  opened.value = item
  pane.value = 'live'
  sent.value = item.sent
  ok.value = item.ok
  fail.value = item.fail
  bytes.value = item.bytes
  elapsed.value = item.elapsed_ms
  statuses.value = { ...item.statuses }
  series.value = [...item.series]
  errors.value = [...item.errors]
  latencies.value = item.series.flatMap((p) => (p.avg ? [p.avg] : []))
}

const exportOptions: DropdownOption[] = [
  { label: 'Markdown (.md)', key: 'md' },
  { label: 'HTML (.html)', key: 'html' },
  { label: 'Word (.docx)', key: 'doc' },
  { label: 'PDF (.pdf)', key: 'pdf' },
]

async function exportReport(kind: string, item?: LoadReport | null) {
  const report = item || lastReport.value || (sent.value ? buildReport() : null)
  if (!report || !report.sent) {
    message.warning('还没有可导出的报告')
    return
  }
  const format = kind as LoadExportKind
  try {
    if (format === 'md') {
      await api.exportTextFile({
        default_name: loadReportFileName(report, 'md'),
        extension: 'md',
        filter_name: 'Markdown',
        content: toLoadReportMarkdown(report),
      })
    } else if (format === 'html') {
      await api.exportTextFile({
        default_name: loadReportFileName(report, 'html'),
        extension: 'html',
        filter_name: 'HTML',
        content: toLoadReportHtml(report),
      })
    } else if (format === 'doc') {
      const bytes = Array.from(toLoadReportDocx(report))
      await api.exportBytesFile({
        default_name: loadReportFileName(report, 'docx'),
        extension: 'docx',
        filter_name: 'Word',
        bytes,
      })
    } else {
      const pdf = await toLoadReportPdf(report)
      await api.exportBytesFile({
        default_name: loadReportFileName(report, 'pdf'),
        extension: 'pdf',
        filter_name: 'PDF',
        bytes: Array.from(pdf),
      })
    }
    message.success('已导出报告')
  } catch (e) {
    if (!String(e).includes('已取消')) message.error(String(e))
  }
}

function copyReport(item?: LoadReport | null) {
  const report = item || lastReport.value || (sent.value ? buildReport() : null)
  if (!report || !report.sent) {
    message.warning('还没有可复制的报告')
    return
  }
  void navigator.clipboard.writeText(toLoadReportMarkdown(report)).then(
    () => message.success('已复制 Markdown 报告'),
    () => message.error('复制失败'),
  )
}

function expectText(expect: LoadConfig['expect']) {
  if (expect === '2xx') return 'HTTP 2xx'
  if (expect === 'any') return '有响应即成功'
  return `状态码 ${expect}`
}

function modeText(item: LoadReport) {
  return item.config.mode === 'count' ? `${item.config.total} 次` : `${item.config.durationSec} 秒`
}

function reportStatusRows(item: LoadReport) {
  return Object.entries(item.statuses)
    .sort((a, b) => Number(b[1]) - Number(a[1]))
    .map(([code, n]) => ({ code, n, pct: ((n / Math.max(item.sent, 1)) * 100).toFixed(1) }))
}

function removeReport(id: string) {
  reports.value = reports.value.filter((r) => r.id !== id)
  localStorage.setItem(REPORTS_KEY, JSON.stringify(reports.value))
  if (lastReport.value?.id === id) lastReport.value = reports.value[0] || null
  if (opened.value?.id === id) opened.value = lastReport.value
}

const kbdMod = typeof navigator !== 'undefined' && /mac/i.test(navigator.platform || '') ? '⌘' : 'Ctrl+'
const AI_MIN = 280
const CFG_MIN = 240
const CFG_MAX = 420
const aiWidth = ref(Number(localStorage.getItem('xb-api-load-ai-width')) || 380)
const cfgWidth = ref(Number(localStorage.getItem('xb-api-load-cfg-w')) || 300)
const aiResizing = ref(false)
const cfgResizing = ref(false)

const loadQuickPrompts = [
  { id: 'start', label: '开始压测', text: '测试当前接口：输出完整 ```curl，系统会自动填入并开始压测。不要只做单次探测。', kbd: `${kbdMod}1` },
  { id: 'report', label: '分析报告', text: '根据当前压测配置和最新报告，分析吞吐、延迟、失败原因，并给出结论。用 Markdown，不要编造没有出现过的数据。', kbd: `${kbdMod}2` },
  { id: 'tune', label: '优化场景', text: '根据当前并发、爬坡、时长/次数和指标，建议更合理的压测参数，并说明为什么。', kbd: `${kbdMod}3` },
  { id: 'metrics', label: '解释指标', text: '用当前数字解释 RPS、QPS、TPS、p99、成功率分别说明什么，以及现在算不算健康。', kbd: `${kbdMod}4` },
]

const loadAiContext = computed(() => {
  const req = liveReq.value
  const report = lastReport.value
  const headerLines = req.headers
    .filter((r) => r.enabled && r.key)
    .map((r) => `${r.key}: ${r.value}`)
    .slice(0, 12)
    .join('\n')
  const lines = [
    '你是接口压测助手。用户说「测试 / 压测 / 打一下当前接口」时：必须输出完整 ```curl（用当前目标即可）。系统会自动填入并开始整场压测，不要说只探测一次，不要让用户自己点开始。解释报告、改并发时不必输出 curl。不要编造没跑出来的数据。',
    `目标：${req.method} ${req.url || '(空 URL)'}`,
    headerLines ? `请求头：\n${headerLines}` : '',
    req.bodyKind !== 'none' ? `请求体类型 ${req.bodyKind}：\n${req.bodyText.slice(0, 800)}` : '',
    `配置：${config.mode === 'count' ? `${config.total} 次` : `${config.durationSec} 秒`} · 并发 ${config.vus} · 爬坡 ${config.rampSec}s · 间隔 ${config.thinkMs}ms · 判定 ${config.expect}`,
    running.value
      ? `正在压测：总请求 ${sent.value} · 成功 ${ok.value} · 失败 ${fail.value} · RPS ${stats.value.rps.toFixed(1)} · QPS ${stats.value.qps.toFixed(1)} · TPS ${stats.value.tps.toFixed(1)} · p99 ${Math.round(stats.value.p99)}ms · 成功率 ${stats.value.rate.toFixed(1)}%`
      : '当前没有正在运行的压测',
    report ? `最近报告：\n${toLoadReportMarkdown(report).slice(0, 3500)}` : '还没有压测报告',
  ]
  return lines.filter(Boolean).join('\n\n')
})

void _startAiResize
function _startAiResize(ev: MouseEvent) {
  ev.preventDefault()
  aiResizing.value = true
  const startX = ev.clientX
  const startW = aiWidth.value
  const body = (ev.currentTarget as HTMLElement).parentElement
  const move = (e: MouseEvent) => {
    const room = Math.max(AI_MIN, (body?.clientWidth || 960) - CFG_MIN - 80)
    aiWidth.value = Math.min(room, Math.max(AI_MIN, startW - (e.clientX - startX)))
  }
  const up = () => {
    aiResizing.value = false
    localStorage.setItem('xb-api-load-ai-width', String(aiWidth.value))
    window.removeEventListener('mousemove', move)
    window.removeEventListener('mouseup', up)
  }
  window.addEventListener('mousemove', move)
  window.addEventListener('mouseup', up)
}

function startCfgResize(ev: MouseEvent) {
  ev.preventDefault()
  cfgResizing.value = true
  const startX = ev.clientX
  const startW = cfgWidth.value
  const move = (e: MouseEvent) => {
    cfgWidth.value = Math.min(CFG_MAX, Math.max(CFG_MIN, startW + (e.clientX - startX)))
  }
  const up = () => {
    cfgResizing.value = false
    localStorage.setItem('xb-api-load-cfg-w', String(cfgWidth.value))
    window.removeEventListener('mousemove', move)
    window.removeEventListener('mouseup', up)
  }
  window.addEventListener('mousemove', move)
  window.addEventListener('mouseup', up)
}

function applyAiCurl(snippet: string, opts?: { silent?: boolean }) {
  const text = snippet.trim()
  if (!looksLikeCurl(text) && !/^https?:\/\//i.test(text)) {
    if (!opts?.silent) message.warning('请给出 ```curl 或完整 URL')
    return false
  }
  if (looksLikeCurl(text)) {
    const parsed = parseCurl(text)
    Object.assign(liveReq.value, parsed, {
      id: liveReq.value.id,
      sending: false,
      response: liveReq.value.response,
    })
  } else if (/^https?:\/\//i.test(text)) {
    liveReq.value.url = text.split(/\s/)[0]
  }
  persistConfig()
  if (!opts?.silent) message.success('已填入压测请求')
  return true
}

async function executeForAi(snippet: string) {
  const text = snippet.trim()
  if (text) applyAiCurl(text, { silent: true })
  if (!liveReq.value.url.trim()) return '没有可用 URL，无法开始压测'
  if (running.value) {
    return `压测已在进行中，无需重复启动。\n${liveReq.value.method} ${liveReq.value.url}\n已发送 ${sent.value}，RPS ${stats.value.rps.toFixed(1)}`
  }
  pane.value = 'live'
  const scene = config.mode === 'count' ? `${config.total} 次` : `${config.durationSec} 秒`
  void start()
  return [
    '【压测已启动】已自动填入当前接口并开始整场压测，不是单次探测。',
    `${liveReq.value.method} ${liveReq.value.url}`,
    `场景：${scene} · 并发 ${config.vus} · 爬坡 ${config.rampSec}s · 间隔 ${config.thinkMs}ms · 判定 ${config.expect}`,
    '请告诉用户：左侧压测台已开始跑，看实时 RPS / 延迟即可。跑完后再分析报告。不要询问导出 Markdown，不要再发探测请求。',
  ].join('\n')
}

function exportLoadMarkdown() {
  const report = lastReport.value || (sent.value ? buildReport() : null)
  if (report?.sent) return toLoadReportMarkdown(report)
  return ['# 接口压测', '', loadAiContext.value].join('\n')
}

const aiDrawer = useAiDrawerStore()
aiDrawer.register('api-load', () => ({
  context: loadAiContext.value,
  connected: true,
  requireSession: false,
  domain: 'api',
  defaultMode: 'agent',
  connectionName: '接口压测',
  currentSql: liveReq.value.url,
  lastError: running.value ? '压测进行中' : '',
  executeReadonly: executeForAi,
  exportMarkdown: exportLoadMarkdown,
  quickPrompts: loadQuickPrompts,
  placeholder: '问我压测报告、并发设置，或让我改目标请求…',
  onApplySql: applyAiCurl,
  onRunSql: executeForAi,
}))

onUnmounted(() => {
  aiDrawer.unregister('api-load')
  stopFlag = true
  window.clearInterval(tickTimer)
  window.clearTimeout(persistTimer)
})
</script>

<template>
  <div class="load-page">
    <div class="load-subtabs">
      <button type="button" class="tab" :class="{ on: pane === 'live' }" @click="pane = 'live'">压测台</button>
      <button type="button" class="tab" :class="{ on: pane === 'history' }" @click="pane = 'history'">历史报告 <b>{{ reports.length }}</b></button>
      <span class="subtabs-spacer" />
    </div>

    <div class="load-body">
    <div class="load-col">
    <div
      v-show="pane === 'live'"
      class="load-split"
      :class="{ resizing: cfgResizing }"
      :style="{ gridTemplateColumns: `${cfgWidth}px 6px minmax(0, 1fr)` }"
    >
      <aside class="load-cfg">
        <div class="cfg-block">
          <span class="cfg-label">测试场景</span>
          <div class="preset-row">
            <button
              v-for="item in LOAD_PRESETS"
              :key="item.id"
              type="button"
              :class="{ on: presetActive(item.id) }"
              :title="item.hint"
              :disabled="running"
              @click="applyPreset(item.id)"
            >{{ item.label }}</button>
          </div>
        </div>
        <div class="cfg-block req-block">
          <span class="cfg-label">目标请求</span>
          <NSelect v-model:value="config.source" :options="sourceOptions" size="small" :disabled="running" @update:value="persistConfig" />
          <p v-if="config.source === 'cases'" class="target-line" :title="targetLabel">{{ targetLabel }}</p>
          <div v-else class="req-compact">
            <div class="req-url-row">
              <NSelect
                v-model:value="liveReq.method"
                :options="methodOptions"
                size="small"
                :disabled="running"
                :consistent-menu-width="false"
                class="method-mini"
              />
              <input
                v-model="liveReq.url"
                class="url-mini"
                :disabled="running"
                placeholder="https://example.com/api"
              />
            </div>
            <div class="req-summary">
              <span>{{ reqSummary.params }} 参数 · {{ reqSummary.headers }} 请求头 · {{ reqSummary.body }}</span>
              <button type="button" class="fill-btn" :disabled="running" @click="reqOpen = !reqOpen">
                {{ reqOpen ? '收起' : '编辑' }}
              </button>
            </div>
            <div v-if="reqOpen" class="req-edit">
              <div class="req-tabs">
                <button type="button" :class="{ on: reqPane === 'params' }" @click="reqPane = 'params'">参数</button>
                <button type="button" :class="{ on: reqPane === 'headers' }" @click="reqPane = 'headers'">请求头</button>
                <button type="button" :class="{ on: reqPane === 'body' }" @click="reqPane = 'body'">请求体</button>
              </div>
              <div v-show="reqPane === 'params'" class="kv-mini">
                <div v-for="row in liveReq.params" :key="row.id" class="kv-mini-row">
                  <input v-model="row.enabled" class="theme-check" type="checkbox" :disabled="running" />
                  <input v-model="row.key" placeholder="键" :disabled="running" @input="onKvInput(row, liveReq.params)" />
                  <input v-model="row.value" placeholder="值" :disabled="running" @input="onKvInput(row, liveReq.params)" />
                  <button type="button" :disabled="running" @click="removeKv(liveReq.params, row.id)">×</button>
                </div>
              </div>
              <div v-show="reqPane === 'headers'" class="kv-mini">
                <div v-for="row in liveReq.headers" :key="row.id" class="kv-mini-row">
                  <input v-model="row.enabled" class="theme-check" type="checkbox" :disabled="running" />
                  <input v-model="row.key" placeholder="Header" :disabled="running" @input="onKvInput(row, liveReq.headers)" />
                  <input v-model="row.value" placeholder="Value" :disabled="running" @input="onKvInput(row, liveReq.headers)" />
                  <button type="button" :disabled="running" @click="removeKv(liveReq.headers, row.id)">×</button>
                </div>
              </div>
              <div v-show="reqPane === 'body'" class="body-mini">
                <NSelect
                  v-model:value="liveReq.bodyKind"
                  :options="bodyKindOptions"
                  size="small"
                  :disabled="running"
                />
                <textarea
                  v-if="liveReq.bodyKind !== 'none' && liveReq.bodyKind !== 'urlencoded' && liveReq.bodyKind !== 'form'"
                  v-model="liveReq.bodyText"
                  :disabled="running"
                  :placeholder="liveReq.bodyKind === 'json' ? '{ }' : '请求体'"
                />
                <div v-else-if="liveReq.bodyKind === 'urlencoded' || liveReq.bodyKind === 'form'" class="kv-mini">
                  <div v-for="row in liveReq.form" :key="row.id" class="kv-mini-row">
                    <input v-model="row.enabled" class="theme-check" type="checkbox" :disabled="running" />
                    <input v-model="row.key" placeholder="键" :disabled="running" @input="onKvInput(row, liveReq.form)" />
                    <input
                      v-if="row.kind !== 'file'"
                      v-model="row.value"
                      :placeholder="row.kind === 'textarea' ? '多行文本' : '值'"
                      :disabled="running"
                      @input="onKvInput(row, liveReq.form)"
                    />
                    <span v-else class="kv-file-mini">{{ row.fileName || '未选择文件' }}</span>
                    <button type="button" :disabled="running" @click="removeKv(liveReq.form, row.id)">×</button>
                  </div>
                </div>
              </div>
            </div>
          </div>
        </div>
        <div v-if="config.source === 'cases'" class="case-pick">
          <label v-for="item in cases" :key="item.id" class="case-pick-row">
            <input class="theme-check" type="checkbox" :checked="caseIds.includes(item.id)" :disabled="running" @change="toggleCase(item.id)" />
            <span>{{ item.name }}</span>
          </label>
          <div v-if="!cases.length" class="meta">还没有测试用例</div>
        </div>
        <label class="cfg-item">
          <span>模式</span>
          <NSelect v-model:value="config.mode" :options="modeOptions" size="small" :disabled="running" @update:value="persistConfig" />
        </label>
        <label class="cfg-item">
          <span>并发</span>
          <NInputNumber v-model:value="config.vus" size="small" :min="1" :max="100" :disabled="running" @update:value="persistConfig" />
        </label>
        <label v-if="config.mode === 'count'" class="cfg-item">
          <span>总次数</span>
          <NInputNumber v-model:value="config.total" size="small" :min="1" :max="10000" :disabled="running" @update:value="persistConfig" />
        </label>
        <label v-else class="cfg-item">
          <span>时长（秒）</span>
          <NInputNumber v-model:value="config.durationSec" size="small" :min="1" :max="300" :disabled="running" @update:value="persistConfig" />
        </label>
        <label class="cfg-item">
          <span class="metric-name">
            爬坡（秒）
            <NTooltip trigger="hover">
              <template #trigger>
                <button type="button" class="hint-btn" aria-label="爬坡说明" @click.prevent.stop>
                  <NIcon size="14"><HelpCircleOutline /></NIcon>
                </button>
              </template>
              并发不是一开始就拉满，而是在这段时间内逐步增加到设定并发。例如并发 50、爬坡 10 秒，大约每秒多启动 5 个虚拟用户，用来避免瞬间打满。填 0 则立刻全开。
            </NTooltip>
          </span>
          <NInputNumber v-model:value="config.rampSec" size="small" :min="0" :max="120" :disabled="running" @update:value="persistConfig" />
        </label>
        <label class="cfg-item">
          <span>间隔（ms）</span>
          <NInputNumber v-model:value="config.thinkMs" size="small" :min="0" :max="5000" :disabled="running" @update:value="persistConfig" />
        </label>
        <label class="cfg-item">
          <span>超时（ms）</span>
          <NInputNumber v-model:value="config.timeoutMs" size="small" :min="1000" :max="120000" :step="1000" :disabled="running" @update:value="persistConfig" />
        </label>
        <label class="cfg-item">
          <span>成功判定</span>
          <NSelect v-model:value="config.expect" :options="expectOptions" size="small" :disabled="running" @update:value="persistConfig" />
        </label>
        <div class="cfg-actions">
          <NButton v-if="!running" type="primary" block @click="start"><template #icon><NIcon><PlayOutline /></NIcon></template>开始压测</NButton>
          <NButton v-else type="error" block :loading="stopping" @click="stop">停止</NButton>
        </div>
      </aside>
      <div
        class="split-resizer"
        :class="{ on: cfgResizing }"
        title="拖动调整宽度"
        @mousedown="startCfgResize"
      />
      <section class="load-main">
        <div class="monitor-head">
          <NIcon size="18"><PulseOutline /></NIcon>
          <strong>性能概览</strong>
          <span class="run-state" :class="{ live: running }">
            {{ stopping ? '停止中' : running ? '运行中' : lastReport || sent ? '已结束' : '待运行' }}
          </span>
          <div class="report-bar">
            <NButton size="small" :disabled="!sent" @click="copyReport()" quaternary><template #icon><NIcon><CopyOutline /></NIcon></template>复制报告</NButton>
            <NDropdown trigger="click" :options="exportOptions" :disabled="!sent" @select="(key) => exportReport(String(key))">
              <NButton size="small" :disabled="!sent"><template #icon><NIcon><DownloadOutline /></NIcon></template>导出</NButton>
            </NDropdown>
          </div>
        </div>
        <div v-if="running" class="progress"><i :style="{ width: `${progress}%` }" /></div>
        <div class="metric-grid">
          <div><em>{{ sent }}</em>总请求</div>
          <div><em class="ok">{{ ok }}</em>成功</div>
          <div><em class="err">{{ fail }}</em>失败</div>
          <div>
            <em>{{ stats.rps.toFixed(1) }}</em>
            <span class="metric-name">
              RPS
              <NTooltip trigger="hover">
                <template #trigger>
                  <button type="button" class="hint-btn" aria-label="RPS 说明">
                    <NIcon size="14"><HelpCircleOutline /></NIcon>
                  </button>
                </template>
                Requests Per Second，每秒请求数。发出并完成的 HTTP 请求 / 秒。
              </NTooltip>
            </span>
          </div>
          <div>
            <em>{{ stats.qps.toFixed(1) }}</em>
            <span class="metric-name">
              QPS
              <NTooltip trigger="hover">
                <template #trigger>
                  <button type="button" class="hint-btn" aria-label="QPS 说明">
                    <NIcon size="14"><HelpCircleOutline /></NIcon>
                  </button>
                </template>
                Queries Per Second，每秒查询次数。对接口压测来说按完成的请求计，用来看查询吞吐。
              </NTooltip>
            </span>
          </div>
          <div>
            <em>{{ stats.tps.toFixed(1) }}</em>
            <span class="metric-name">
              TPS
              <NTooltip trigger="hover">
                <template #trigger>
                  <button type="button" class="hint-btn" aria-label="TPS 说明">
                    <NIcon size="14"><HelpCircleOutline /></NIcon>
                  </button>
                </template>
                Transactions Per Second，每秒事务数。按成功判定统计的成功请求 / 秒，反映有效业务吞吐。
              </NTooltip>
            </span>
          </div>
        </div>
        <div class="lat-grid">
          <div><span>最短延迟</span><strong>{{ Math.round(stats.min) }}</strong></div>
          <div><span>平均延迟</span><strong>{{ Math.round(stats.avg) }}</strong></div>
          <div>
            <span class="metric-name">
              P99 延迟
              <NTooltip trigger="hover">
                <template #trigger>
                  <button type="button" class="hint-btn" aria-label="p99 说明">
                    <NIcon size="14"><HelpCircleOutline /></NIcon>
                  </button>
                </template>
                99 分位延迟（毫秒）。把所有请求按耗时从快到慢排，99% 的请求不慢于这个值。比平均值更能看出尾部卡顿。
              </NTooltip>
            </span>
            <strong>{{ Math.round(stats.p99) }}</strong>
          </div>
          <div><span>最长延迟</span><strong>{{ Math.round(stats.max) }}</strong></div>
          <div><span>成功率</span><strong>{{ stats.rate.toFixed(1) }}%</strong></div>
          <div><span>耗时</span><strong>{{ formatLoadMs(elapsed) }}</strong></div>
        </div>
        <div class="charts">
          <div class="chart-card">
            <span>吞吐量 · RPS</span>
            <div v-if="!series.length" class="chart-empty">等待采样</div>
            <div v-else class="chart-body">
              <div class="y-axis">
                <em>{{ rpsChart.maxLabel }}</em>
                <em>{{ rpsChart.midLabel }}</em>
                <em>0</em>
              </div>
              <div class="chart-plot" @mousemove="onChartMove($event, 'rps')" @mouseleave="hover = null">
                <svg viewBox="0 0 320 72" preserveAspectRatio="none">
                  <line x1="0" y1="4" x2="320" y2="4" class="grid" />
                  <line x1="0" y1="36" x2="320" y2="36" class="grid" />
                  <line x1="0" y1="68" x2="320" y2="68" class="grid" />
                  <path v-if="rpsChart.path" :d="rpsChart.path" fill="none" stroke="currentColor" stroke-width="2" />
                  <template v-if="hoverRps">
                    <line :x1="hoverRps.x" :x2="hoverRps.x" y1="0" y2="72" class="guide" />
                    <circle :cx="hoverRps.x" :cy="hoverRps.y" r="3.5" fill="currentColor" />
                  </template>
                </svg>
                <div
                  v-if="hoverRps"
                  class="chart-tip"
                  :style="{ left: `${(hoverRps.x / 320) * 100}%` }"
                >
                  {{ hoverRps.t }}s · {{ hoverRps.v.toFixed(1) }} req/s
                </div>
              </div>
            </div>
          </div>
          <div class="chart-card">
            <span>平均延迟 · ms</span>
            <div v-if="!series.length" class="chart-empty">等待采样</div>
            <div v-else class="chart-body">
              <div class="y-axis">
                <em>{{ avgChart.maxLabel }}</em>
                <em>{{ avgChart.midLabel }}</em>
                <em>0</em>
              </div>
              <div class="chart-plot" @mousemove="onChartMove($event, 'avg')" @mouseleave="hover = null">
                <svg viewBox="0 0 320 72" preserveAspectRatio="none">
                  <line x1="0" y1="4" x2="320" y2="4" class="grid" />
                  <line x1="0" y1="36" x2="320" y2="36" class="grid" />
                  <line x1="0" y1="68" x2="320" y2="68" class="grid" />
                  <path v-if="avgChart.path" :d="avgChart.path" fill="none" stroke="currentColor" stroke-width="2" />
                  <template v-if="hoverAvg">
                    <line :x1="hoverAvg.x" :x2="hoverAvg.x" y1="0" y2="72" class="guide" />
                    <circle :cx="hoverAvg.x" :cy="hoverAvg.y" r="3.5" fill="currentColor" />
                  </template>
                </svg>
                <div
                  v-if="hoverAvg"
                  class="chart-tip"
                  :style="{ left: `${(hoverAvg.x / 320) * 100}%` }"
                >
                  {{ hoverAvg.t }}s · {{ Math.round(hoverAvg.v) }} ms
                </div>
              </div>
            </div>
          </div>
        </div>
        <div class="load-cols">
          <div>
            <h4>状态码分布</h4>
            <div v-if="!statusRows.length" class="meta">暂无请求记录</div>
            <div v-for="row in statusRows" :key="row.code" class="status-line">
              <span>{{ row.code }}</span>
              <i><b :class="{ warning: Number(row.code) >= 400 }" :style="{ width: `${row.pct}%` }" /></i>
              <em>{{ row.n }} · {{ row.pct }}%</em>
            </div>
          </div>
          <div>
            <h4>错误样例</h4>
            <div v-if="!errors.length" class="meta">{{ fail ? '暂无错误详情' : '暂无失败请求' }}</div>
            <div v-for="(item, i) in errors.slice(0, 8)" :key="i" class="err-line">
              <strong>{{ item.status || 'ERR' }}</strong>
              <span>{{ item.error }}</span>
            </div>
          </div>
        </div>
        <article v-if="lastReport && !running" class="report-doc">
          <header class="report-head">
            <div>
              <h3>接口压力测试报告</h3>
              <p>{{ new Date(lastReport.at).toLocaleString() }} · {{ lastReport.name }}</p>
            </div>
            <span class="verdict" :class="lastReport.fail ? 'bad' : 'good'">
              {{ lastReport.fail ? `${lastReport.fail} 次失败` : '全部通过' }}
            </span>
          </header>

          <div class="report-meta">
            <div>
              <span>目标</span>
              <strong :title="`${lastReport.method} ${lastReport.url}`">{{ lastReport.method }} {{ lastReport.url }}</strong>
            </div>
            <div>
              <span>模式</span>
              <strong>{{ modeText(lastReport) }} · 并发 {{ lastReport.config.vus }} · 爬坡 {{ lastReport.config.rampSec }}s · 间隔 {{ lastReport.config.thinkMs }}ms</strong>
            </div>
            <div>
              <span>判定</span>
              <strong>{{ expectText(lastReport.config.expect) }}</strong>
            </div>
          </div>

          <div class="report-kpis">
            <div><span>耗时</span><em>{{ formatLoadMs(lastReport.elapsed_ms) }}</em></div>
            <div><span>总请求</span><em>{{ lastReport.sent }}</em></div>
            <div><span>成功</span><em class="ok">{{ lastReport.ok }}</em></div>
            <div><span>失败</span><em class="err">{{ lastReport.fail }}</em></div>
            <div><span>成功率</span><em>{{ ((lastReport.ok / Math.max(lastReport.sent, 1)) * 100).toFixed(2) }}%</em></div>
            <div><span>吞吐量 · RPS</span><em>{{ lastReport.rps.toFixed(2) }}</em></div>
            <div><span>QPS</span><em>{{ (lastReport.qps ?? lastReport.rps).toFixed(2) }}</em></div>
            <div><span>TPS</span><em>{{ (lastReport.tps ?? lastReport.ok / Math.max(lastReport.elapsed_ms / 1000, 0.001)).toFixed(2) }}</em></div>
            <div><span>传输</span><em>{{ (lastReport.bytes / 1024).toFixed(1) }} KB</em></div>
          </div>

          <h4>延迟（ms）</h4>
          <table class="report-table">
            <thead>
              <tr>
                <th>min</th>
                <th>avg</th>
                <th>p50</th>
                <th>p95</th>
                <th>p99</th>
                <th>max</th>
              </tr>
            </thead>
            <tbody>
              <tr>
                <td>{{ Math.round(lastReport.min) }}</td>
                <td>{{ Math.round(lastReport.avg) }}</td>
                <td>{{ Math.round(lastReport.p50) }}</td>
                <td>{{ Math.round(lastReport.p95) }}</td>
                <td>{{ Math.round(lastReport.p99) }}</td>
                <td>{{ Math.round(lastReport.max) }}</td>
              </tr>
            </tbody>
          </table>

          <h4>状态码分布</h4>
          <div v-if="!reportStatusRows(lastReport).length" class="meta">无状态码</div>
          <div v-for="row in reportStatusRows(lastReport)" :key="row.code" class="status-line">
            <span>{{ row.code }}</span>
            <i><b :class="{ warning: Number(row.code) >= 400 }" :style="{ width: `${row.pct}%` }" /></i>
            <em>{{ row.n }} · {{ row.pct }}%</em>
          </div>

          <h4>时间序列</h4>
          <div class="table-wrap">
            <table class="report-table">
              <thead>
                <tr>
                  <th>秒</th>
                  <th>累计</th>
                  <th>RPS</th>
                  <th>平均延迟</th>
                  <th>失败</th>
                </tr>
              </thead>
              <tbody>
                <tr v-if="!lastReport.series.length">
                  <td colspan="5">无数据</td>
                </tr>
                <tr v-for="(p, i) in lastReport.series" :key="i">
                  <td>{{ p.t }}s</td>
                  <td>{{ p.sent }}</td>
                  <td>{{ p.rps.toFixed(1) }}</td>
                  <td>{{ Math.round(p.avg) }} ms</td>
                  <td :class="{ err: p.err }">{{ p.err }}</td>
                </tr>
              </tbody>
            </table>
          </div>

          <h4>错误样例</h4>
          <div class="table-wrap">
            <table class="report-table">
              <thead>
                <tr>
                  <th>时间</th>
                  <th>状态</th>
                  <th>延迟</th>
                  <th>信息</th>
                </tr>
              </thead>
              <tbody>
                <tr v-if="!lastReport.errors.length">
                  <td colspan="4">无失败请求</td>
                </tr>
                <tr v-for="(item, i) in lastReport.errors" :key="i">
                  <td>{{ new Date(item.at).toLocaleTimeString() }}</td>
                  <td class="err">{{ item.status || '-' }}</td>
                  <td>{{ item.time_ms }} ms</td>
                  <td class="msg">{{ item.error || '请求失败' }}</td>
                </tr>
              </tbody>
            </table>
          </div>
        </article>
      </section>
    </div>

    <div v-show="pane === 'history'" class="load-history">
      <div v-if="!reports.length" class="empty-hint">跑完一次压测后，报告会留在这里</div>
      <article v-for="item in reports" :key="item.id" class="hist-card">
        <div>
          <strong>{{ item.name }}</strong>
          <p>{{ item.method }} {{ item.url }} · {{ new Date(item.at).toLocaleString() }}</p>
        </div>
        <div class="hist-nums">
          <span>{{ item.sent }} 次</span>
          <span>{{ item.rps.toFixed(1) }} RPS</span>
          <span>p95 {{ Math.round(item.p95) }} ms</span>
          <span :class="item.fail ? 'err' : 'ok'">成功 {{ ((item.ok / Math.max(item.sent, 1)) * 100).toFixed(1) }}%</span>
        </div>
        <div class="hist-ops">
          <button type="button" @click="openReport(item)">查看</button>
          <button type="button" @click="copyReport(item)">复制</button>
          <NDropdown trigger="click" :options="exportOptions" @select="(key) => exportReport(String(key), item)">
            <button type="button">导出</button>
          </NDropdown>
          <button type="button" class="danger" @click="removeReport(item.id)">删除</button>
        </div>
      </article>
    </div>
    </div>
    </div>
  </div>
</template>

<style scoped>
.load-page {
  flex: 1 1 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  padding: 10px 12px 12px;
}

.load-subtabs {
  display: flex;
  align-self: flex-start;
  gap: 2px;
  margin-bottom: 10px;
  border-radius: 7px;
  padding: 3px;
  background: color-mix(in srgb, var(--xb-text) 5%, transparent);
}
.load-subtabs .tab {
  border: none;
  border-radius: 5px;
  background: transparent;
  font-size: 12px;
  padding: 5px 13px;
  color: var(--xb-text-secondary);
  cursor: pointer;
}
.load-subtabs .tab b { font-size: 11px; margin-left: 4px; }
.load-subtabs .tab.on {
  background: var(--xb-surface-raised);
  color: var(--xb-text);
  font-weight: 600;
  box-shadow: 0 1px 4px var(--xb-border);
}

.subtabs-spacer {
  flex: 1 1 auto;
}

.load-ai-btn {
  height: 28px;
  margin-bottom: 4px;
  padding: 0 10px;
  border: 1px solid var(--xb-border);
  border-radius: 8px;
  background: var(--xb-surface);
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: 13px;
  font-weight: 650;
  color: var(--xb-text);
  cursor: pointer;
}

.load-ai-btn.on {
  color: #fff;
  background: var(--xb-primary);
  border-color: var(--xb-primary);
}

.load-body {
  flex: 1 1 0;
  min-height: 0;
  display: flex;
  min-width: 0;
}

.load-col {
  flex: 1.4 1 420px;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  container-type: inline-size;
  container-name: loadcol;
}

.ai-resizer,
.split-resizer {
  flex: 0 0 6px;
  width: 6px;
  cursor: col-resize;
  position: relative;
  background: transparent;
}

.ai-resizer::after,
.split-resizer::after {
  content: '';
  position: absolute;
  top: 12%;
  bottom: 12%;
  left: 2px;
  width: 2px;
  border-radius: 2px;
  background: var(--xb-border);
}

.ai-resizer:hover::after,
.ai-resizer.on::after,
.split-resizer:hover::after,
.split-resizer.on::after,
.load-body.resizing .ai-resizer::after,
.load-split.resizing .split-resizer::after {
  background: var(--xb-primary);
}

.ai-pane {
  flex: 0 0 auto;
  min-width: 280px;
  border-left: 1px solid var(--xb-border);
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--xb-surface);
  overflow: hidden;
}

.ai-pane :deep(.ai-chat) {
  flex: 1 1 0;
  min-height: 0;
  height: 100%;
  min-width: 0;
}

.ai-pane :deep(.ai-md),
.ai-pane :deep(.ai-bubble) {
  min-width: 0;
  overflow-wrap: anywhere;
}

.ai-pane :deep(.md-code),
.ai-pane :deep(.sql-card) {
  max-width: 100%;
  overflow-x: auto;
}

.ai-pane :deep(.md-code pre),
.ai-pane :deep(.sql-card pre) {
  white-space: pre;
  word-break: normal;
  overflow-wrap: normal;
}

.load-split {
  flex: 1 1 0;
  min-height: 0;
  display: grid;
  gap: 0;
}

.load-split.resizing,
.load-body.resizing {
  user-select: none;
  cursor: col-resize;
}

@container loadcol (max-width: 720px) {
  .load-split {
    grid-template-columns: 1fr !important;
    overflow: auto;
  }

  .split-resizer {
    display: none;
  }

  .load-cfg {
    max-height: 280px;
  }

  .charts,
  .load-cols {
    grid-template-columns: 1fr;
  }
}

.load-cfg,
.load-main {
  min-height: 0;
  overflow: auto;
  border: 1px solid var(--xb-border);
  border-radius: 10px;
  background: var(--xb-surface);
}

.load-cfg {
  padding: 12px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.cfg-label,
.cfg-item span,
.load-main h4 {
  font-size: 12px;
  color: var(--xb-text-secondary);
  font-weight: 500;
}
.cfg-label, .load-main h4 { font-weight: 600; color: var(--xb-text); }

.cfg-item {
  display: grid;
  grid-template-columns: 96px minmax(0, 1fr);
  gap: 8px;
  align-items: center;
  font-size: 13px;
}

.preset-row {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-top: 6px;
}

.preset-row button {
  flex: 1;
  height: 28px;
  padding: 0 6px;
  border: 1px solid var(--xb-border);
  border-radius: 6px;
  background: transparent;
  font-size: 12px;
  cursor: pointer;
  color: var(--xb-text);
}

.preset-row button.on {
  border-color: var(--xb-primary);
  color: var(--xb-primary);
  background: color-mix(in srgb, var(--xb-primary) 12%, transparent);
}

.req-block {
  border-block: 1px solid var(--xb-border-soft);
  padding: 10px 0;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.req-compact,
.req-edit {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.req-summary {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  font-size: 12px;
  color: var(--xb-text-secondary);
}

.req-url-row {
  display: grid;
  grid-template-columns: 88px minmax(0, 1fr);
  gap: 6px;
}

.url-mini {
  height: 28px;
  border: 1px solid var(--xb-border);
  border-radius: 6px;
  padding: 0 8px;
  background: var(--xb-bg, transparent);
  color: var(--xb-text);
  font-size: 12px;
}

.fill-btn {
  align-self: flex-start;
  border: none;
  background: transparent;
  color: var(--xb-primary);
  font-size: 12px;
  padding: 0;
  cursor: pointer;
}

.req-tabs {
  display: flex;
  gap: 4px;
  border-bottom: 1px solid var(--xb-border);
}

.req-tabs button {
  border: none;
  background: transparent;
  padding: 6px 8px;
  font-size: 12px;
  color: var(--xb-text-secondary);
  cursor: pointer;
}

.req-tabs button.on {
  color: var(--xb-text);
  font-weight: 650;
  box-shadow: inset 0 -2px 0 var(--xb-primary);
}

.kv-mini {
  display: flex;
  flex-direction: column;
  gap: 4px;
  max-height: 160px;
  overflow: auto;
}

.kv-mini-row {
  display: grid;
  grid-template-columns: 18px minmax(0, 1fr) minmax(0, 1.2fr) 18px;
  gap: 4px;
  align-items: center;
}

.kv-mini-row input:not(.theme-check) {
  height: 26px;
  border: 1px solid var(--xb-border);
  border-radius: 4px;
  padding: 0 6px;
  font-size: 12px;
  background: var(--xb-bg, transparent);
  color: var(--xb-text);
  min-width: 0;
}

.kv-mini-row button {
  border: none;
  background: transparent;
  color: var(--xb-text-muted);
  cursor: pointer;
}

.kv-file-mini {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 12px;
  color: var(--xb-text-muted);
}

.body-mini {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.body-mini textarea {
  min-height: 88px;
  resize: vertical;
  border: 1px solid var(--xb-border);
  border-radius: 6px;
  padding: 6px 8px;
  font-size: 12px;
  font-family: inherit;
  background: var(--xb-bg, transparent);
  color: var(--xb-text);
}

.target-line,
.meta {
  margin: 0;
  font-size: 12px;
  color: var(--xb-text-secondary);
}

.target-line {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 4px;
  overflow: hidden;
}

.target-line {
  text-overflow: ellipsis;
}

.case-pick {
  max-height: 140px;
  overflow: auto;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.case-pick-row {
  display: flex;
  gap: 6px;
  align-items: center;
  font-size: 12px;
}

.cfg-actions {
  position: sticky;
  bottom: 0;
  background: var(--xb-surface);
  z-index: 2;
  margin-top: auto;
  padding-top: 8px;
}

.monitor-head {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
  margin-bottom: 12px;
  font-size: 14px;
}
.monitor-head > .n-icon, .run-state.live { color: var(--xb-primary); }
.run-state {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-size: 11px;
  border-radius: 5px;
  padding: 2px 7px;
  background: var(--xb-surface-inset);
  color: var(--xb-text-secondary);
}
.run-state::before { content: ''; width: 6px; height: 6px; border-radius: 50%; background: currentColor; }
.load-main {
  container-type: inline-size;
  padding: 12px 16px;
}

.progress {
  height: 4px;
  border-radius: 99px;
  background: var(--xb-surface-inset);
  overflow: hidden;
  margin-bottom: 12px;
}

.progress i {
  display: block;
  height: 100%;
  background: var(--xb-primary);
}

.metric-grid, .lat-grid {
  display: grid;
  grid-template-columns: repeat(6, minmax(0, 1fr));
  font-variant-numeric: tabular-nums;
  padding: 12px 0;
}
.metric-grid {
  border-radius: 8px;
  background: var(--xb-surface-inset);
  border: 1px solid var(--xb-border-soft);
}
.metric-grid > div, .lat-grid > div {
  padding: 0 12px;
  font-size: 12px;
  color: var(--xb-text-secondary);
  display: flex;
  flex-direction: column;
  gap: 3px;
}
.metric-grid > div + div { border-left: 1px solid var(--xb-border); }
.metric-grid em, .lat-grid strong {
  font-style: normal;
  font-size: 21px;
  font-weight: 650;
  line-height: 1.3;
  color: var(--xb-text);
  overflow-wrap: anywhere;
}
.metric-grid em { order: 1; }
.lat-grid strong { font-size: 16px; }
.lat-grid > div:nth-child(-n+4) strong::after {
  content: ' ms';
  font-size: 11px;
  color: var(--xb-text-secondary);
  font-weight: 400;
}
@container (max-width: 660px) {
  .metric-grid, .lat-grid { grid-template-columns: repeat(3, minmax(0, 1fr)); row-gap: 10px; }
  .metric-grid > div:nth-child(4) { border: none; }
  .load-main .charts, .load-main .load-cols { grid-template-columns: 1fr; }
}

.metric-name {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}

.hint-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 16px;
  height: 16px;
  padding: 0;
  border: none;
  background: transparent;
  color: var(--xb-text-muted);
  cursor: help;
}

.hint-btn:hover {
  color: var(--xb-text-secondary);
}

.metric-grid em.ok,
.hist-nums .ok,
.report-kpis em.ok {
  color: #16a34a;
}

.metric-grid em.err,
.hist-ops .danger,
.hist-nums .err,
.err-line strong,
.report-kpis em.err,
.report-table td.err {
  color: #dc2626;
}

.charts {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 8px;
  margin-bottom: 12px;
}

.chart-card {
  border: 1px solid var(--xb-border);
  border-radius: 8px;
  padding: 8px 10px 4px;
  color: var(--xb-primary);
}

.chart-card:nth-child(2) { color: #6486ee; }
.chart-card > span {
  display: flex;
  align-items: center;
  margin-bottom: 10px;
  gap: 7px;
  font-weight: 600;
  font-size: 12px;
  color: var(--xb-text);
}
.chart-card > span::before {
  content: '';
  width: 14px;
  height: 3px;
  background: var(--xb-primary);
  border-radius: 4px;
}
.chart-card:nth-child(2) > span::before { background: #6486ee; }
.chart-empty {
  display: grid;
  place-items: center;
  height: 100px;
  font-size: 12px;
  color: var(--xb-text-muted);
  background: repeating-linear-gradient(0deg, transparent 0 23px, var(--xb-border-soft) 23px 24px);
}

.chart-body {
  display: grid;
  grid-template-columns: 36px minmax(0, 1fr);
  gap: 4px;
  align-items: stretch;
}

.y-axis {
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  padding: 2px 0;
}

.y-axis em {
  font-style: normal;
  font-size: 10px;
  line-height: 1;
  color: var(--xb-text-muted);
  text-align: right;
}

.chart-plot {
  position: relative;
  min-width: 0;
}

.chart-card svg {
  width: 100%;
  height: 100px;
  display: block;
}

.chart-card :deep(.grid) {
  stroke: var(--xb-border);
  stroke-width: 1;
  vector-effect: non-scaling-stroke;
}

.chart-card :deep(.guide) {
  stroke: currentColor;
  stroke-width: 1;
  stroke-dasharray: 3 3;
  opacity: 0.55;
  vector-effect: non-scaling-stroke;
}

.chart-tip {
  position: absolute;
  top: 6px;
  transform: translateX(-50%);
  z-index: 1;
  padding: 3px 6px;
  border-radius: 4px;
  background: var(--xb-surface);
  border: 1px solid var(--xb-border);
  color: var(--xb-text);
  font-size: 11px;
  white-space: nowrap;
  pointer-events: none;
  box-shadow: 0 4px 12px rgba(0, 0, 0, 0.08);
}

.load-cols {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 16px;
}

.load-cols > div { min-width: 0; padding: 8px 10px; }
.load-cols h4 {
  margin: 0 0 8px;
}

.status-line,
.err-line {
  display: grid;
  grid-template-columns: 48px 1fr 90px;
  gap: 8px;
  align-items: center;
  font-size: 12px;
  margin-bottom: 6px;
}

.status-line i {
  display: block;
  height: 6px;
  border-radius: 99px;
  background: var(--xb-surface-inset);
  overflow: hidden;
}

.status-line b.warning { background: #dc4545; }
.status-line b {
  display: block;
  height: 100%;
  background: var(--xb-primary);
}

.err-line {
  grid-template-columns: 48px 1fr;
}

.err-line span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--xb-text-secondary);
}

.report-bar {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  margin-left: auto;
}

.report-doc {
  margin-top: 12px;
  padding: 14px 16px 16px;
  border: 1px solid var(--xb-border);
  border-radius: 10px;
  background: var(--xb-surface-inset, rgba(0, 0, 0, 0.02));
}

.report-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 12px;
}

.report-head h3 {
  margin: 0;
  font-size: 16px;
  font-weight: 700;
}

.report-head p {
  margin: 4px 0 0;
  font-size: 12px;
  color: var(--xb-text-muted);
}

.verdict {
  flex: none;
  padding: 4px 10px;
  border-radius: 99px;
  font-size: 12px;
  font-weight: 650;
}

.verdict.good {
  color: #15803d;
  background: #dcfce7;
}

.verdict.bad {
  color: #b91c1c;
  background: #fee2e2;
}

.report-meta {
  display: grid;
  gap: 8px;
  margin-bottom: 12px;
}

.report-meta div {
  display: grid;
  grid-template-columns: 48px minmax(0, 1fr);
  gap: 8px;
  align-items: start;
  font-size: 13px;
}

.report-meta span {
  color: var(--xb-text-muted);
  font-size: 12px;
  padding-top: 1px;
}

.report-meta strong {
  font-weight: 600;
  word-break: break-all;
}

.report-kpis {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(88px, 1fr));
  gap: 8px;
  margin-bottom: 16px;
}

.report-kpis div {
  border: 1px solid var(--xb-border);
  border-radius: 8px;
  padding: 8px 10px;
  background: var(--xb-surface);
}

.report-kpis span {
  display: block;
  font-size: 11px;
  color: var(--xb-text-muted);
}

.report-kpis em {
  display: block;
  margin-top: 2px;
  font-style: normal;
  font-size: 16px;
  font-weight: 700;
}

.report-doc h4 {
  margin: 14px 0 8px;
}

.report-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 12px;
  background: var(--xb-surface);
}

.report-table th,
.report-table td {
  padding: 8px 10px;
  border: 1px solid var(--xb-border);
  text-align: left;
}

.report-table th {
  color: var(--xb-text-muted);
  font-weight: 600;
  background: var(--xb-surface);
}

.report-table td.msg {
  word-break: break-all;
  color: var(--xb-text-secondary);
}

.table-wrap {
  max-height: 220px;
  overflow: auto;
  border-radius: 8px;
}

.load-history {
  flex: 1 1 0;
  min-height: 0;
  overflow: auto;
}

.hist-card {
  display: grid;
  grid-template-columns: minmax(0, 1.4fr) minmax(0, 1fr) auto;
  gap: 12px;
  align-items: center;
  padding: 12px 4px;
  border-bottom: 1px solid var(--xb-border);
}

.hist-card p,
.empty-hint {
  margin: 4px 0 0;
  font-size: 12px;
  color: var(--xb-text-muted);
}

.hist-nums {
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
  font-size: 12px;
  color: var(--xb-text-secondary);
}

.hist-ops {
  display: flex;
  gap: 8px;
}

.hist-ops button {
  border: none;
  background: transparent;
  color: var(--xb-text-secondary);
  cursor: pointer;
  font-size: 12px;
}

.empty-hint {
  padding: 32px;
  text-align: center;
}

@media (max-width: 980px) {
  .hist-card,
  .report-kpis {
    grid-template-columns: 1fr;
  }
}
</style>
