<script setup lang="ts">
import { computed, ref } from 'vue'
import { NButton, NIcon, useMessage } from 'naive-ui'
import { CheckmarkOutline, CopyOutline, DownloadOutline } from '@vicons/ionicons5'
import { api } from '@/api'
import type { AiChartSpec } from '@/utils/aiChartSpec'

const props = defineProps<{
  spec: AiChartSpec
  raw: string
}>()

const message = useMessage()
const svgRef = ref<SVGSVGElement | null>(null)
const copied = ref(false)
const dataOpen = ref(false)

const pretty = computed(() => {
  try {
    return JSON.stringify(JSON.parse(props.raw), null, 2)
  } catch {
    return props.raw
  }
})

const palette = ['#4f6ef7', '#60a5fa', '#34d399', '#f59e0b', '#f43f5e', '#8b5cf6']

const plot = computed(() => {
  const w = 640
  const h = 260
  const pad = { l: 48, r: 16, t: 16, b: 40 }
  const spec = props.spec
  if (spec.type === 'pie') {
    const data = spec.data ?? []
    const total = data.reduce((s, d) => s + d.value, 0) || 1
    const cx = w / 2
    const cy = h / 2 - 4
    const r = Math.min(w, h) / 2 - 28
    let angle = -Math.PI / 2
    const slices = data.map((d, i) => {
      const slice = (d.value / total) * Math.PI * 2
      const a0 = angle
      const a1 = angle + slice
      angle = a1
      const large = slice > Math.PI ? 1 : 0
      const x0 = cx + r * Math.cos(a0)
      const y0 = cy + r * Math.sin(a0)
      const x1 = cx + r * Math.cos(a1)
      const y1 = cy + r * Math.sin(a1)
      const mid = a0 + slice / 2
      const lr = r * (slice > 0.35 ? 0.55 : 0.72)
      return {
        ...d,
        color: palette[i % palette.length],
        d: `M ${cx} ${cy} L ${x0} ${y0} A ${r} ${r} 0 ${large} 1 ${x1} ${y1} Z`,
        lx: cx + lr * Math.cos(mid),
        ly: cy + lr * Math.sin(mid),
        showLabel: slice > 0.18,
      }
    })
    return { kind: 'pie' as const, w, h, slices }
  }

  const values = spec.xAxis?.values ?? []
  const series = spec.series ?? []
  const all = series.flatMap((s) => s.data)
  const max = Math.max(1, ...all, 0)
  const innerW = w - pad.l - pad.r
  const innerH = h - pad.t - pad.b
  const groupW = innerW / Math.max(values.length, 1)
  const barW = Math.max(6, (groupW * 0.7) / Math.max(series.length, 1))
  const ticks = [0, 0.25, 0.5, 0.75, 1].map((p) => ({
    y: pad.t + innerH * (1 - p),
    label: formatTick(max * p),
  }))
  const bars = values.flatMap((_, i) =>
    series.map((s, si) => {
      const v = s.data[i] ?? 0
      const bh = (v / max) * innerH
      const x = pad.l + i * groupW + (groupW - series.length * barW) / 2 + si * barW
      return {
        x,
        y: pad.t + innerH - bh,
        w: Math.max(4, barW - 2),
        h: bh,
        color: palette[si % palette.length],
        title: `${values[i]} ${s.name}: ${v}`,
      }
    }),
  )
  const lines = series.map((s, si) => {
    const pts = s.data.map((v, i) => {
      const x = pad.l + (i + 0.5) * groupW
      const y = pad.t + innerH - (v / max) * innerH
      return `${x},${y}`
    })
    return { color: palette[si % palette.length], points: pts.join(' '), name: s.name }
  })
  const labels = values.map((v, i) => ({
    x: pad.l + (i + 0.5) * groupW,
    y: h - 12,
    text: String(v),
  }))
  return { kind: spec.type, w, h, pad, ticks, bars, lines, labels, series, palette }
})

function formatTick(n: number) {
  if (n >= 10000) return `${Math.round(n / 1000)}k`
  if (n >= 1000) return n.toLocaleString('en-US')
  return String(Math.round(n))
}

async function copyJson() {
  try {
    await navigator.clipboard.writeText(props.raw)
    copied.value = true
    window.setTimeout(() => (copied.value = false), 1200)
  } catch {
    message.error('复制失败')
  }
}

function paintChart(ctx: CanvasRenderingContext2D, w: number, h: number) {
  ctx.fillStyle = '#fafafa'
  ctx.fillRect(0, 0, w, h + 40)
  ctx.fillStyle = '#525252'
  ctx.font = '12px Segoe UI, Microsoft YaHei, sans-serif'
  if (props.spec.title) ctx.fillText(props.spec.title, 12, 16)

  const p = plot.value
  ctx.save()
  ctx.translate(0, 8)
  if (p.kind === 'pie') {
    for (const s of p.slices) {
      const path = new Path2D(s.d)
      ctx.fillStyle = s.color
      ctx.fill(path)
    }
    ctx.fillStyle = '#fff'
    ctx.font = '12px Segoe UI, Microsoft YaHei, sans-serif'
    ctx.textAlign = 'center'
    ctx.textBaseline = 'middle'
    for (const s of p.slices) {
      if (!s.showLabel) continue
      ctx.fillText(String(s.value), s.lx, s.ly)
    }
  } else {
    ctx.strokeStyle = '#e5e7eb'
    ctx.lineWidth = 1
    ctx.font = '11px Segoe UI, Microsoft YaHei, sans-serif'
    ctx.fillStyle = '#9ca3af'
    ctx.textAlign = 'right'
    for (const tick of p.ticks) {
      ctx.beginPath()
      ctx.moveTo(p.pad.l, tick.y)
      ctx.lineTo(w - p.pad.r, tick.y)
      ctx.stroke()
      ctx.fillText(tick.label, p.pad.l - 8, tick.y + 4)
    }
    if (p.kind === 'bar') {
      for (const bar of p.bars) {
        ctx.fillStyle = bar.color
        ctx.fillRect(bar.x, bar.y, bar.w, Math.max(0, bar.h))
      }
    } else {
      for (const line of p.lines) {
        const pts = line.points.split(' ').map((pt) => pt.split(',').map(Number))
        if (!pts.length) continue
        ctx.strokeStyle = line.color
        ctx.lineWidth = 2.5
        ctx.beginPath()
        pts.forEach(([x, y], i) => (i === 0 ? ctx.moveTo(x, y) : ctx.lineTo(x, y)))
        ctx.stroke()
      }
    }
    ctx.fillStyle = '#9ca3af'
    ctx.textAlign = 'center'
    for (const lab of p.labels) ctx.fillText(lab.text, lab.x, lab.y)
  }
  ctx.restore()

  const legend = props.spec.series?.length
    ? props.spec.series.map((s, i) => ({ name: s.name, color: palette[i % palette.length] }))
    : (props.spec.data ?? []).map((s, i) => ({ name: s.name, color: palette[i % palette.length] }))
  let lx = 24
  const ly = h + 18
  ctx.font = '12px Segoe UI, Microsoft YaHei, sans-serif'
  ctx.textAlign = 'left'
  for (const item of legend) {
    ctx.fillStyle = item.color
    ctx.fillRect(lx, ly - 8, 10, 10)
    ctx.fillStyle = '#525252'
    ctx.fillText(item.name, lx + 14, ly)
    lx += ctx.measureText(item.name).width + 32
  }
}

async function downloadPng() {
  try {
    const p = plot.value
    const canvas = document.createElement('canvas')
    const scale = 2
    canvas.width = p.w * scale
    canvas.height = (p.h + 40) * scale
    const ctx = canvas.getContext('2d')
    if (!ctx) {
      message.error('无法生成图片')
      return
    }
    ctx.scale(scale, scale)
    paintChart(ctx, p.w, p.h)
    const dataUrl = canvas.toDataURL('image/png')
    const comma = dataUrl.indexOf(',')
    const binary = atob(dataUrl.slice(comma + 1))
    const bytes = Array.from(binary, (ch) => ch.charCodeAt(0))
    const safeName = (props.spec.title || 'xboard-chart').replace(/[\\/:*?"<>|]/g, '_')
    const path = await api.exportBytesFile({
      default_name: `${safeName}.png`,
      extension: 'png',
      filter_name: 'PNG',
      bytes,
    })
    message.success(`已保存到 ${path}`)
  } catch (e) {
    const err = String(e)
    if (!err.includes('取消')) message.error(err)
  }
}
</script>

<template>
  <div class="chart-wrap">
    <table v-if="spec.stats?.length" class="stats-table">
      <thead>
        <tr>
          <th>指标</th>
          <th>值</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="row in spec.stats" :key="row.label">
          <td>{{ row.label }}</td>
          <td>{{ row.value }}</td>
        </tr>
      </tbody>
    </table>

    <section class="chart-card">
      <div class="chart-toolbar">
        <span class="chart-title">{{ spec.title }}</span>
        <div class="chart-actions">
          <NButton quaternary circle size="tiny" :title="copied ? '已复制' : '复制数据'" @click="copyJson">
            <template #icon>
              <NIcon><CheckmarkOutline v-if="copied" /><CopyOutline v-else /></NIcon>
            </template>
          </NButton>
          <NButton quaternary circle size="tiny" title="下载 PNG" @click="downloadPng">
            <template #icon><NIcon><DownloadOutline /></NIcon></template>
          </NButton>
        </div>
      </div>
      <svg
        ref="svgRef"
        class="chart-svg"
        :viewBox="`0 0 ${plot.w} ${plot.h}`"
        :width="plot.w"
        :height="plot.h"
        role="img"
      >
        <template v-if="plot.kind === 'pie'">
          <path v-for="(s, i) in plot.slices" :key="i" :d="s.d" :fill="s.color">
            <title>{{ s.name }}: {{ s.value }}</title>
          </path>
          <text
            v-for="s in plot.slices"
            v-show="s.showLabel"
            :key="`pl-${s.name}`"
            :x="s.lx"
            :y="s.ly"
            text-anchor="middle"
            dominant-baseline="middle"
            class="pie-label"
          >
            {{ s.value }}
          </text>
        </template>
        <template v-else>
          <line
            v-for="tick in plot.ticks"
            :key="tick.label"
            :x1="plot.pad.l"
            :x2="plot.w - plot.pad.r"
            :y1="tick.y"
            :y2="tick.y"
            stroke="#e5e7eb"
          />
          <text
            v-for="tick in plot.ticks"
            :key="`t-${tick.label}`"
            :x="plot.pad.l - 8"
            :y="tick.y + 4"
            text-anchor="end"
            class="tick"
          >
            {{ tick.label }}
          </text>
          <template v-if="plot.kind === 'bar'">
            <rect
              v-for="(bar, i) in plot.bars"
              :key="i"
              :x="bar.x"
              :y="bar.y"
              :width="bar.w"
              :height="bar.h"
              :fill="bar.color"
              rx="2"
            >
              <title>{{ bar.title }}</title>
            </rect>
          </template>
          <polyline
            v-for="line in plot.kind === 'line' ? plot.lines : []"
            :key="line.name"
            fill="none"
            :stroke="line.color"
            stroke-width="2.5"
            :points="line.points"
          />
          <text
            v-for="(lab, i) in plot.labels"
            :key="i"
            :x="lab.x"
            :y="lab.y"
            text-anchor="middle"
            class="tick"
          >
            {{ lab.text }}
          </text>
        </template>
      </svg>
      <div v-if="spec.series?.length" class="legend">
        <span v-for="(s, i) in spec.series" :key="s.name" class="legend-item">
          <i :style="{ background: palette[i % palette.length] }" />
          {{ s.name }}
        </span>
      </div>
      <div v-else-if="spec.data?.length" class="legend">
        <span v-for="(s, i) in spec.data" :key="s.name" class="legend-item">
          <i :style="{ background: palette[i % palette.length] }" />
          {{ s.name }} {{ s.value }}
        </span>
      </div>
    </section>

    <details class="chart-data" :open="dataOpen" @toggle="dataOpen = ($event.target as HTMLDetailsElement).open">
      <summary>图表数据</summary>
      <pre>{{ pretty }}</pre>
    </details>
  </div>
</template>

<style scoped>
.chart-wrap {
  margin: 8px 0 12px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.stats-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 13px;
  border: 1px solid var(--xb-border);
  border-radius: 8px;
  overflow: hidden;
}

.stats-table th,
.stats-table td {
  padding: 8px 12px;
  border-bottom: 1px solid var(--xb-border);
  text-align: left;
}

.stats-table th {
  background: var(--xb-surface-inset, #fafafa);
  color: var(--xb-text-muted);
  font-weight: 600;
}

.stats-table td:last-child,
.stats-table th:last-child {
  text-align: right;
  font-variant-numeric: tabular-nums;
}

.chart-card {
  border: 1px solid var(--xb-border);
  border-radius: 8px;
  background: #fafafa;
  overflow: hidden;
}

.chart-toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  min-height: 32px;
  padding: 0 8px 0 12px;
  border-bottom: 1px solid var(--xb-border);
}

.chart-title {
  font-size: 12px;
  color: var(--xb-text-secondary);
}

.chart-actions {
  display: flex;
  gap: 2px;
}

.chart-svg {
  display: block;
  width: 100%;
  height: auto;
  max-height: 280px;
}

.tick {
  font-size: 11px;
  fill: #9ca3af;
}

.pie-label {
  font-size: 12px;
  font-weight: 650;
  fill: #fff;
  pointer-events: none;
}

.legend {
  display: flex;
  flex-wrap: wrap;
  gap: 12px;
  justify-content: center;
  padding: 0 8px 10px;
  font-size: 12px;
  color: var(--xb-text-secondary);
}

.legend-item {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.legend-item i {
  width: 10px;
  height: 10px;
  border-radius: 2px;
}

.chart-data {
  border: 1px solid var(--xb-border);
  border-radius: 8px;
  font-size: 12px;
  color: var(--xb-text-secondary);
}

.chart-data summary {
  cursor: pointer;
  padding: 8px 12px;
}

.chart-data pre {
  margin: 0;
  padding: 10px 12px;
  border-top: 1px solid var(--xb-border);
  max-height: 200px;
  overflow: auto;
  font-family: 'Cascadia Code', Consolas, monospace;
  font-size: 11px;
  white-space: pre-wrap;
}
</style>
