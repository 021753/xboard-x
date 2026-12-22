<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { PulseOutline, SpeedometerOutline } from '@vicons/ionicons5'
import { NButton, NIcon, NInput, NInputNumber, useMessage } from 'naive-ui'
import {
  netIdentity,
  netScan,
  netSpeed,
  onNetSpeed,
  type NetCheckItem,
  type NetIdentity,
  type NetNode,
  type SpeedTick,
} from '@/api'

const message = useMessage()
const target = ref('')
const publicPort = ref<number | null>(null)
const busy = ref(false)
const speedBusy = ref(false)
const identity = ref<NetIdentity | null>(null)
const nodes = ref<NetNode[]>([])
const local = ref<NetCheckItem[]>([])
const verdict = ref('')
const notice = ref('')
interface SpeedPoint {
  t: number
  mbps: number
}

const down = ref<SpeedPoint[]>([])
const up = ref<SpeedPoint[]>([])
const downStarted = ref(0)
const upStarted = ref(0)
const chartBox = ref<HTMLElement | null>(null)
const chartW = ref(960)
const chartH = 300
const speedSpan = 3
const pingAreas = ['本机', '国内', '港澳台', '海外']
const localSlots = ['Ping', 'TCP 80', 'TCP 443', 'HTTP', 'HTTPS']
const httpSlots = ['国内', '港澳台', '海外']
const downMbps = ref<number | null>(null)
const upMbps = ref<number | null>(null)
const downError = ref('')
const upError = ref('')
let unlisten: (() => void) | null = null

const bands = [
  { label: '< 80ms', color: '#16a34a' },
  { label: '< 160ms', color: '#65a30d' },
  { label: '< 300ms', color: '#ca8a04' },
  { label: '< 500ms', color: '#ea580c' },
  { label: '更慢或不通', color: '#dc2626' },
]

const riskBands = [
  { until: 15, label: '极度纯净', color: '#16a34a' },
  { until: 25, label: '纯净', color: '#65a30d' },
  { until: 40, label: '中性', color: '#84cc16' },
  { until: 50, label: '轻微', color: '#ca8a04' },
  { until: 70, label: '稍高', color: '#ea580c' },
  { until: 100, label: '极高', color: '#dc2626' },
]

function chipTone(value: string, good: string) {
  if (!value) return ''
  return value.includes(good) ? 'good' : 'warn'
}

function riskActive(index: number) {
  if (!identity.value?.riskLabel) return false
  const risk = identity.value.risk
  const prev = index === 0 ? -1 : riskBands[index - 1].until
  return risk > prev && risk <= riskBands[index].until
}

function tone(ms: number | null | undefined, ok: boolean) {
  if (!ok || ms == null) return '#dc2626'
  if (ms < 80) return '#16a34a'
  if (ms < 160) return '#65a30d'
  if (ms < 300) return '#ca8a04'
  if (ms < 500) return '#ea580c'
  return '#dc2626'
}

function msText(ms: number | null | undefined, ok: boolean) {
  if (!ok) return '不通'
  if (ms == null) return '通'
  return `${Math.round(ms)} ms`
}

const pingGroups = computed(() => {
  const order = ['本机', '国内', '港澳台', '海外']
  return order
    .map((area) => ({
      area,
      rows: nodes.value.filter((node) => node.area === area && node.kind === 'ping'),
    }))
    .filter((group) => group.rows.length)
})

const tcpRows = computed(() => nodes.value.filter((node) => node.kind === 'tcp'))

const pingMax = computed(() => {
  const values = nodes.value
    .filter((node) => (node.kind === 'ping' || node.kind === 'tcp') && node.ok && node.latencyMs != null)
    .map((node) => node.latencyMs || 0)
  return Math.max(80, ...values, 1)
})

const httpPlaces = computed(() => {
  const map = new Map<string, { key: string; place: string; area: string; http?: NetNode; https?: NetNode }>()
  for (const node of nodes.value) {
    if (node.kind !== 'http' && node.kind !== 'https') continue
    const key = `${node.area}-${node.place}-${node.network}`
    const row = map.get(key) || { key, place: node.network ? `${node.place} · ${node.network}` : node.place, area: node.area }
    if (node.kind === 'http') row.http = node
    else row.https = node
    map.set(key, row)
  }
  const rank = (area: string) => (area === '国内' ? 0 : area === '港澳台' ? 1 : 2)
  return [...map.values()].sort((a, b) => rank(a.area) - rank(b.area) || a.place.localeCompare(b.place, 'zh'))
})

const summary = computed(() => {
  const ping = nodes.value.filter((node) => node.kind === 'ping' && node.area !== '本机')
  const ok = ping.filter((node) => node.ok).length
  const cn = ping.filter((node) => node.area === '国内')
  const abroad = ping.filter((node) => node.area !== '国内')
  const avg = (rows: NetNode[]) => {
    const hit = rows.filter((node) => node.ok && node.latencyMs != null).map((node) => node.latencyMs || 0)
    if (!hit.length) return null
    return hit.reduce((sum, value) => sum + value, 0) / hit.length
  }
  return {
    ok,
    all: ping.length,
    cn: avg(cn),
    abroad: avg(abroad),
  }
})

const plot = computed(() => ({
  left: 58,
  right: Math.max(120, chartW.value - 16),
  top: 28,
  bottom: chartH - 36,
}))

const speedMax = computed(() => {
  const peak = Math.max(0, ...down.value.map((point) => point.mbps), ...up.value.map((point) => point.mbps))
  const padded = Math.max(peak * 1.08, 1)
  const pow = 10 ** Math.floor(Math.log10(padded))
  const steps = [1, 2, 2.5, 4, 5, 8, 10]
  return (steps.find((step) => step * pow >= padded) || 10) * pow
})

const yTicks = computed(() => [0, 0.25, 0.5, 0.75, 1].map((ratio) => speedMax.value * ratio))
const xTicks = [0, 1, 2, 3]

function speedPoints(values: SpeedPoint[]) {
  const max = speedMax.value
  const area = plot.value
  const width = area.right - area.left
  const height = area.bottom - area.top
  return values.map((point) => {
    const x = area.left + (Math.min(Math.max(point.t, 0), speedSpan) / speedSpan) * width
    const y = area.bottom - (Math.min(Math.max(point.mbps, 0), max) / max) * height
    return { x, y }
  })
}

function linePath(values: SpeedPoint[]) {
  return speedPoints(values)
    .map((point, index) => `${index === 0 ? 'M' : 'L'}${point.x.toFixed(1)},${point.y.toFixed(1)}`)
    .join(' ')
}

function areaPath(values: SpeedPoint[]) {
  const points = speedPoints(values)
  if (!points.length) return ''
  const first = points[0]
  const last = points[points.length - 1]
  const line = points.map((point, index) => `${index === 0 ? 'M' : 'L'}${point.x.toFixed(1)},${point.y.toFixed(1)}`).join(' ')
  return `${line} L${last.x.toFixed(1)},${plot.value.bottom} L${first.x.toFixed(1)},${plot.value.bottom} Z`
}

function lastPoint(values: SpeedPoint[]) {
  const points = speedPoints(values)
  return points[points.length - 1] || null
}

function axisX(second: number) {
  const area = plot.value
  return area.left + (second / speedSpan) * (area.right - area.left)
}

function axisY(mbps: number) {
  const area = plot.value
  const max = speedMax.value || 1
  return area.bottom - (mbps / max) * (area.bottom - area.top)
}

function formatTick(value: number) {
  if (value >= 100) return String(Math.round(value))
  if (Number.isInteger(value)) return String(value)
  return value.toFixed(1).replace(/\.0$/, '')
}

function pointsFromSamples(samples: number[]) {
  if (!samples.length) return []
  if (samples.length === 1) return [{ t: speedSpan, mbps: samples[0] }]
  return samples.map((mbps, index) => ({ t: (index / (samples.length - 1)) * speedSpan, mbps }))
}

function applyTick(tick: SpeedTick) {
  const isUp = tick.source === 'up'
  const bucket = isUp ? up : down
  const started = isUp ? upStarted : downStarted
  const headline = isUp ? upMbps : downMbps
  const problem = isUp ? upError : downError
  if (tick.error) {
    problem.value = tick.error
    return
  }
  if (!tick.done) {
    if (!bucket.value.length) started.value = performance.now()
    const t = Math.min(speedSpan, (performance.now() - started.value) / 1000)
    bucket.value = [...bucket.value, { t, mbps: tick.mbps }]
  }
  if (tick.done) headline.value = tick.mbps
}

async function loadIdentity() {
  try {
    identity.value = await netIdentity()
  } catch {
    identity.value = identity.value
  }
}

async function runScan() {
  const value = target.value.trim()
  if (!value) {
    message.warning('请输入域名或 IP')
    return
  }
  busy.value = true
  notice.value = ''
  try {
    const report = await netScan(value, publicPort.value)
    nodes.value = report.nodes || []
    local.value = report.local || []
    verdict.value = report.verdict || ''
    notice.value = report.notice || ''
    if (report.identity) identity.value = report.identity
  } catch (error) {
    nodes.value = []
    local.value = []
    verdict.value = ''
    message.error(error instanceof Error ? error.message : String(error))
  } finally {
    busy.value = false
  }
}

async function runSpeed() {
  speedBusy.value = true
  downError.value = ''
  upError.value = ''
  down.value = []
  up.value = []
  downStarted.value = 0
  upStarted.value = 0
  downMbps.value = null
  upMbps.value = null
  try {
    const result = await netSpeed()
    if (!down.value.length) down.value = pointsFromSamples(result.downSamples || [])
    if (!up.value.length) up.value = pointsFromSamples(result.upSamples || [])
    downMbps.value = result.downError ? null : result.downMbps ?? null
    upMbps.value = result.upError ? null : result.upMbps ?? null
    downError.value = result.downError || ''
    upError.value = result.upError || ''
  } catch (error) {
    downError.value = error instanceof Error ? error.message : String(error)
    message.error(downError.value)
  } finally {
    speedBusy.value = false
  }
}

let chartObserver: ResizeObserver | null = null

function measureChart() {
  const width = chartBox.value?.clientWidth || 0
  if (width > 0) chartW.value = Math.round(width)
}

let disposed = false

onMounted(async () => {
  void loadIdentity()
  measureChart()
  if (chartBox.value && typeof ResizeObserver !== 'undefined') {
    chartObserver = new ResizeObserver(measureChart)
    chartObserver.observe(chartBox.value)
  }
  try {
    const fn = await onNetSpeed(applyTick)
    if (disposed) {
      fn()
      return
    }
    unlisten = fn
  } catch {
    unlisten = null
  }
})

onUnmounted(() => {
  disposed = true
  unlisten?.()
  unlisten = null
  chartObserver?.disconnect()
})
</script>

<template>
  <div class="net">
    <header class="head">
      <div>
        <h2>
          <NIcon :size="18"><PulseOutline /></NIcon>
          网络检测
        </h2>
        <p>服务器能 ping 通、某个地区打不开时，用多地结果区分是机器故障还是局部线路。NAT 填映射后的公网端口。网站不通时同时看 80 和 443。</p>
      </div>
    </header>

    <section class="identity">
      <div class="id-main">
        <span class="k">当前出口</span>
        <strong>{{ identity?.ip || '—' }}</strong>
        <em>{{ identity?.location || '等待检测' }}</em>
      </div>
      <div class="chips">
        <template v-if="identity">
          <span class="chip">{{ identity.asn || 'ASN —' }}</span>
          <span class="chip" :class="chipTone(identity.ipType, '家庭')">{{ identity.ipType || 'IP 类型 —' }}</span>
          <span class="chip" :class="chipTone(identity.native, '原生')">{{ identity.native || '原生 IP —' }}</span>
          <span class="chip">{{ identity.share ? `共享 ${identity.share}` : '共享 —' }}</span>
        </template>
        <template v-else>
          <span class="chip">ASN</span>
          <span class="chip">线路类型</span>
          <span class="chip">原生 IP</span>
          <span class="chip">共享</span>
        </template>
      </div>
      <div class="risk">
        <div class="risk-top">
          <span>风控值 {{ identity?.riskLabel ? Math.round(identity.risk) : '—' }}</span>
          <b v-if="identity?.riskLabel" :style="{ color: tone(identity.risk <= 15 ? 10 : identity.risk <= 40 ? 120 : identity.risk <= 70 ? 360 : 900, true) }">{{ identity.riskLabel }}</b>
          <b v-else>未检测</b>
        </div>
        <div class="risk-bar">
          <i v-for="(band, index) in riskBands" :key="band.label" :style="{ background: band.color }" :class="{ on: riskActive(index) }" />
          <s v-if="identity?.riskLabel" :style="{ left: `${Math.min(identity.risk, 100)}%` }" />
        </div>
        <div class="risk-labels">
          <span v-for="band in riskBands" :key="band.label">{{ band.label }}</span>
        </div>
      </div>
      <p class="owner">{{ identity?.owner || '运营商信息会显示在这里' }}</p>
    </section>

    <div class="toolbar">
      <NInput v-model:value="target" placeholder="域名或 IP，例如 example.com" @keyup.enter="runScan" />
      <NInputNumber v-model:value="publicPort" :min="1" :max="65535" placeholder="公网端口" :show-button="false" />
      <NButton type="primary" :loading="busy" @click="runScan">开始检测</NButton>
      <NButton :disabled="speedBusy" @click="runSpeed">
        <template #icon><NIcon><SpeedometerOutline /></NIcon></template>
        {{ speedBusy ? '测速中' : '网页测速' }}
      </NButton>
    </div>

    <p class="verdict">{{ verdict || '还没有检测结论' }}</p>
    <p v-if="notice" class="notice">{{ notice }}</p>

    <section class="stats">
      <div>
        <em :style="{ color: summary.all ? (summary.ok === summary.all ? '#16a34a' : '#ea580c') : undefined }">{{ summary.all ? `${summary.ok}/${summary.all}` : '—' }}</em>
        <span>多地 Ping 通</span>
      </div>
      <div>
        <em :style="{ color: summary.cn == null ? undefined : tone(summary.cn, true) }">{{ summary.cn == null ? '—' : Math.round(summary.cn) }}</em>
        <span>国内平均 ms</span>
      </div>
      <div>
        <em :style="{ color: summary.abroad == null ? undefined : tone(summary.abroad, true) }">{{ summary.abroad == null ? '—' : Math.round(summary.abroad) }}</em>
        <span>海外平均 ms</span>
      </div>
    </section>

    <section class="panel">
      <div class="panel-head">
        <h3>多地延迟</h3>
        <div class="legend">
          <span v-for="band in bands" :key="band.label"><i :style="{ background: band.color }" />{{ band.label }}</span>
        </div>
      </div>
      <div v-if="!pingGroups.length" class="group">
        <div v-for="area in pingAreas" :key="area" class="bar-row placeholder">
          <div class="bar-name">
            <strong>{{ area }}</strong>
            <span>等待检测</span>
          </div>
          <div class="track" />
          <b>—</b>
        </div>
      </div>
      <div v-for="group in pingGroups" :key="group.area" class="group">
        <h4>{{ group.area }}</h4>
        <div v-for="node in group.rows" :key="`${node.area}-${node.place}-${node.network}`" class="bar-row">
          <div class="bar-name">
            <strong>{{ node.place }}</strong>
            <span>{{ node.network }}</span>
          </div>
          <div class="track">
            <i
              :style="{
                width: node.ok && node.latencyMs != null ? `${Math.max(4, (node.latencyMs / pingMax) * 100)}%` : '100%',
                background: tone(node.latencyMs, node.ok),
                opacity: node.ok ? 1 : 0.35,
              }"
            />
          </div>
          <b :style="{ color: tone(node.latencyMs, node.ok) }">{{ msText(node.latencyMs, node.ok) }}</b>
        </div>
      </div>
    </section>

    <section class="panel">
      <div class="panel-head">
        <h3>公网端口</h3>
        <span class="hint">多地 TCP 连接耗时，测的是映射后的公网端口</span>
      </div>
      <div v-if="!tcpRows.length" class="bar-row placeholder">
        <div class="bar-name">
          <strong>公网端口</strong>
          <span>填写端口并开始检测后显示</span>
        </div>
        <div class="track" />
        <b>—</b>
      </div>
      <div v-for="node in tcpRows" :key="`${node.area}-${node.place}-${node.network}`" class="bar-row">
        <div class="bar-name">
          <strong>{{ node.area }} · {{ node.place }}</strong>
          <span>{{ node.network }}</span>
        </div>
        <div class="track">
          <i
            :style="{
              width: node.ok && node.latencyMs != null ? `${Math.max(4, (node.latencyMs / pingMax) * 100)}%` : '100%',
              background: tone(node.latencyMs, node.ok),
              opacity: node.ok ? 1 : 0.35,
            }"
          />
        </div>
        <b :style="{ color: tone(node.latencyMs, node.ok) }">{{ msText(node.latencyMs, node.ok) }}</b>
      </div>
    </section>

    <section class="panel">
      <div class="panel-head">
        <h3>80 和 443</h3>
        <span class="hint">同一地点两列并排，颜色按耗时区分</span>
      </div>
      <div class="http-table">
        <div class="http-head"><span>地点</span><span>80</span><span>443</span></div>
        <div v-if="!httpPlaces.length" class="http-rows">
          <div v-for="area in httpSlots" :key="area" class="http-row placeholder">
            <span>{{ area }}</span>
            <b>—</b>
            <b>—</b>
          </div>
        </div>
        <div v-for="row in httpPlaces" :key="row.key" class="http-row">
          <span>{{ row.area }} · {{ row.place }}</span>
          <b :style="{ background: tone(row.http?.latencyMs, !!row.http?.ok) }">{{ row.http ? msText(row.http.latencyMs, row.http.ok) : '—' }}</b>
          <b :style="{ background: tone(row.https?.latencyMs, !!row.https?.ok) }">{{ row.https ? msText(row.https.latencyMs, row.https.ok) : '—' }}</b>
        </div>
      </div>
    </section>

    <section class="panel">
      <h3>本机端口</h3>
      <div class="local">
        <div v-if="!local.length" class="local-slots">
          <div v-for="name in localSlots" :key="name" class="local-card placeholder">
            <span>{{ name }}</span>
            <strong>—</strong>
            <em>等待检测</em>
          </div>
        </div>
        <div v-for="item in local" :key="`${item.kind}-${item.target}`" class="local-card" :class="item.ok ? 'ok' : 'bad'">
          <span>{{ item.kind }}</span>
          <strong>{{ item.target }}</strong>
          <em>{{ item.ok ? '通' : '不通' }} · {{ item.rttMs != null ? Math.round(item.rttMs) + ' ms' : item.elapsedMs + ' ms' }}</em>
          <small>{{ item.detail }}</small>
        </div>
      </div>
    </section>

    <section class="panel">
      <div class="panel-head">
        <h3>网页测速</h3>
        <span class="hint">绿色是下行，红色是上行</span>
      </div>
      <div class="speed-nums">
        <div class="speed-card down">
          <span>下行</span>
          <strong>{{ downMbps == null ? '—' : downMbps.toFixed(1) }}</strong>
          <em>Mbps</em>
        </div>
        <div class="speed-card up">
          <span>上行</span>
          <strong>{{ upMbps == null ? '—' : upMbps.toFixed(1) }}</strong>
          <em>Mbps</em>
        </div>
      </div>
      <div ref="chartBox" class="chart-box">
        <svg :viewBox="`0 0 ${chartW} ${chartH}`" class="chart" role="img" aria-label="上下行测速曲线">
          <defs>
            <linearGradient id="down-fill" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stop-color="#16a34a" stop-opacity="0.28" />
              <stop offset="100%" stop-color="#16a34a" stop-opacity="0" />
            </linearGradient>
            <linearGradient id="up-fill" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stop-color="#dc2626" stop-opacity="0.22" />
              <stop offset="100%" stop-color="#dc2626" stop-opacity="0" />
            </linearGradient>
          </defs>
          <text :x="plot.left" y="16" class="unit">Mbps</text>
          <line
            v-for="tick in yTicks"
            :key="`y-${tick}`"
            :x1="plot.left"
            :x2="plot.right"
            :y1="axisY(tick)"
            :y2="axisY(tick)"
            class="grid"
          />
          <line
            v-for="second in xTicks"
            :key="`x-${second}`"
            :x1="axisX(second)"
            :x2="axisX(second)"
            :y1="plot.top"
            :y2="plot.bottom"
            class="grid-x"
          />
          <text v-for="tick in yTicks" :key="`yl-${tick}`" x="52" :y="axisY(tick) + 4" text-anchor="end">{{ formatTick(tick) }}</text>
          <text
            v-for="second in xTicks"
            :key="`xl-${second}`"
            :x="axisX(second)"
            :y="chartH - 12"
            :text-anchor="second === 0 ? 'start' : second === speedSpan ? 'end' : 'middle'"
          >{{ second }}秒</text>
          <path v-if="areaPath(down)" :d="areaPath(down)" fill="url(#down-fill)" />
          <path v-if="linePath(down)" :d="linePath(down)" class="stroke-down" />
          <path v-if="areaPath(up)" :d="areaPath(up)" fill="url(#up-fill)" />
          <path v-if="linePath(up)" :d="linePath(up)" class="stroke-up" />
          <circle v-if="lastPoint(down)" :cx="lastPoint(down)!.x" :cy="lastPoint(down)!.y" r="3.5" class="dot-down" />
          <circle v-if="lastPoint(up)" :cx="lastPoint(up)!.x" :cy="lastPoint(up)!.y" r="3.5" class="dot-up" />
        </svg>
      </div>
      <p v-if="downError || upError" class="notice">{{ [downError, upError].filter(Boolean).join(' · ') }}</p>
      <p v-else-if="!down.length && !up.length" class="empty">点「网页测速」后，这里画出下行和上行。</p>
    </section>
  </div>
</template>

<style scoped>
.net {
  display: flex;
  flex-direction: column;
  gap: 16px;
  flex: 1;
  min-height: 0;
  padding: 22px 26px 32px;
  overflow: auto;
}

.head h2 {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  margin: 0 0 6px;
  font-size: 20px;
  font-weight: 600;
}

.head p,
.owner,
.hint,
.empty,
.notice {
  margin: 0;
  color: var(--xb-text-secondary);
  font-size: 13px;
  line-height: 1.6;
}

.identity,
.panel,
.verdict {
  border: 1px solid var(--xb-border);
  border-radius: 14px;
  background: var(--xb-surface);
}

.identity {
  display: grid;
  grid-template-columns: minmax(180px, 240px) minmax(160px, 1fr) minmax(220px, 320px);
  gap: 16px;
  padding: 16px 18px;
  align-items: center;
}

.identity .owner {
  grid-column: 1 / -1;
}

.id-main {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.id-main .k,
.bar-name span,
.local-card span,
.speed-nums span,
.risk-labels {
  color: var(--xb-text-muted);
  font-size: 12px;
}

.id-main strong {
  font-size: 16px;
  word-break: break-all;
}

.id-main em,
.owner {
  font-style: normal;
}

.chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}

.chip {
  padding: 3px 8px;
  border-radius: 999px;
  background: var(--xb-surface-inset);
  border: 1px solid var(--xb-border);
  font-size: 12px;
}

.chip.good {
  color: #166534;
  background: #dcfce7;
  border-color: #86efac;
}

.chip.warn {
  color: #9a3412;
  background: #ffedd5;
  border-color: #fdba74;
}

.risk-top {
  display: flex;
  justify-content: space-between;
  font-size: 12px;
  margin-bottom: 6px;
}

.risk-bar {
  position: relative;
  display: grid;
  grid-template-columns: repeat(6, 1fr);
  height: 10px;
  overflow: hidden;
  border-radius: 999px;
}

.risk-bar i {
  opacity: 0.35;
}

.risk-bar i.on {
  opacity: 1;
}

.risk-bar s {
  position: absolute;
  top: -2px;
  width: 2px;
  height: 14px;
  background: var(--xb-text);
}

.risk-labels {
  display: flex;
  justify-content: space-between;
  margin-top: 4px;
}

.toolbar {
  display: flex;
  gap: 8px;
  align-items: center;
  flex-wrap: wrap;
}

.toolbar .n-input {
  max-width: 360px;
}

.verdict {
  padding: 12px 14px;
  background: color-mix(in srgb, #ca8a04 12%, var(--xb-surface));
  border-color: color-mix(in srgb, #ca8a04 35%, var(--xb-border));
  color: var(--xb-text);
  font-size: 13px;
  line-height: 1.6;
}

.stats {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 10px;
}

.stats div {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 12px 14px;
  border-radius: 12px;
  border: 1px solid var(--xb-border);
  background: var(--xb-surface-inset);
}

.stats em {
  font-style: normal;
  font-size: 26px;
  font-weight: 650;
  line-height: 1.1;
}

.panel {
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 14px 16px 16px;
}

.panel h3,
.group h4 {
  margin: 0;
  font-size: 14px;
}

.panel-head,
.legend,
.speed-nums {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
}

.legend {
  justify-content: flex-end;
  gap: 10px;
  color: var(--xb-text-muted);
  font-size: 12px;
}

.legend i,
.dot {
  display: inline-block;
  width: 8px;
  height: 8px;
  margin-right: 4px;
  border-radius: 99px;
}

.group {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.bar-row,
.http-row,
.http-head {
  display: grid;
  grid-template-columns: 180px 1fr 72px;
  gap: 10px;
  align-items: center;
}

.bar-name {
  display: flex;
  flex-direction: column;
  min-width: 0;
}

.bar-name strong,
.bar-name span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.track {
  height: 10px;
  border-radius: 99px;
  background: var(--xb-surface-inset);
  overflow: hidden;
}

.track i {
  display: block;
  height: 100%;
  border-radius: inherit;
}

.http-table {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.http-head,
.http-row {
  grid-template-columns: 1.4fr 120px 120px;
}

.http-head {
  color: var(--xb-text-muted);
  font-size: 12px;
}

.local-slots,
.http-rows {
  display: contents;
}

.placeholder b,
.placeholder strong,
.placeholder em {
  color: var(--xb-text-muted);
  font-weight: 500;
}

.http-row.placeholder b {
  color: var(--xb-text-muted);
  background: var(--xb-surface-inset);
}

.http-row b {
  display: inline-flex;
  justify-content: center;
  padding: 4px 8px;
  border-radius: 8px;
  color: #fff;
  font-size: 12px;
  font-weight: 600;
}

.local {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.local-card {
  display: flex;
  flex-direction: column;
  gap: 2px;
  width: 220px;
  padding: 10px 12px;
  border-radius: 12px;
  border: 1px solid var(--xb-border);
}

.local-card.ok {
  background: color-mix(in srgb, #16a34a 10%, var(--xb-surface));
  border-color: color-mix(in srgb, #16a34a 35%, var(--xb-border));
}

.local-card.bad {
  background: color-mix(in srgb, #dc2626 10%, var(--xb-surface));
  border-color: color-mix(in srgb, #dc2626 35%, var(--xb-border));
}

.local-card em {
  font-style: normal;
  font-weight: 650;
}

.local-card small {
  color: var(--xb-text-muted);
  word-break: break-all;
}

.speed-nums {
  display: flex;
  justify-content: flex-start;
  gap: 10px;
}

.speed-card {
  display: flex;
  align-items: baseline;
  gap: 8px;
  min-width: 168px;
  padding: 12px 14px;
  border-radius: 12px;
  border: 1px solid var(--xb-border);
  background: var(--xb-surface-inset);
}

.speed-card span,
.speed-card em {
  color: var(--xb-text-muted);
  font-size: 12px;
  font-style: normal;
}

.speed-card strong {
  font-size: 28px;
  font-weight: 650;
  line-height: 1;
}

.speed-card.down {
  border-color: color-mix(in srgb, #16a34a 40%, var(--xb-border));
}

.speed-card.down strong { color: #16a34a; }

.speed-card.up {
  border-color: color-mix(in srgb, #dc2626 40%, var(--xb-border));
}

.speed-card.up strong { color: #dc2626; }

.chart-box {
  width: 100%;
}

.chart {
  display: block;
  width: 100%;
  height: 300px;
  border-radius: 12px;
  background: var(--xb-surface-inset);
}

.chart .unit {
  font-size: 12px;
  font-weight: 600;
}

.chart text {
  fill: var(--xb-text-muted);
  font-size: 11px;
}

.grid,
.grid-x {
  stroke: var(--xb-border);
  stroke-width: 1;
}

.grid-x {
  stroke-opacity: 0.45;
}

.stroke-down,
.stroke-up {
  fill: none;
  stroke-width: 2.4;
  stroke-linecap: round;
  stroke-linejoin: round;
}

.stroke-down { stroke: #16a34a; }
.stroke-up { stroke: #dc2626; }
.dot-down { fill: #16a34a; }
.dot-up { fill: #dc2626; }

@media (max-width: 900px) {
  .identity,
  .stats,
  .bar-row {
    grid-template-columns: 1fr;
  }
}
</style>
