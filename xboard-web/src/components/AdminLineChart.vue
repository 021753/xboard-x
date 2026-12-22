<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'

const props = defineProps<{
  series: { date: string; visits: number; visitors: number; clicks: number }[]
}>()

const wrapRef = ref<HTMLElement | null>(null)
const hover = ref<number | null>(null)
const width = ref(920)
const height = 256
const pad = { l: 46, r: 20, t: 20, b: 32 }

let ro: ResizeObserver | null = null
onMounted(() => {
  const el = wrapRef.value
  if (!el) return
  const sync = () => {
    const w = Math.round(el.clientWidth)
    if (w >= 320) width.value = w
  }
  sync()
  ro = new ResizeObserver(sync)
  ro.observe(el)
})
onUnmounted(() => {
  ro?.disconnect()
})

const values = computed(() => {
  const rows = props.series.length ? props.series : [{ date: '', visits: 0, visitors: 0, clicks: 0 }]
  const max = Math.max(1, ...rows.flatMap((item) => [item.visits, item.visitors, item.clicks]))
  const w = width.value
  const innerW = w - pad.l - pad.r
  const innerH = height - pad.t - pad.b
  const step = rows.length > 1 ? innerW / (rows.length - 1) : innerW
  const points = (key: 'visits' | 'visitors' | 'clicks') =>
    rows.map((item, index) => ({
      x: pad.l + index * step,
      y: pad.t + innerH - (item[key] / max) * innerH,
      value: item[key],
    }))
  return {
    rows,
    max,
    visits: points('visits'),
    visitors: points('visitors'),
    clicks: points('clicks'),
    ticks: [0, Math.round(max / 2), max],
  }
})

function smooth(points: { x: number; y: number }[]) {
  if (!points.length) return ''
  if (points.length === 1) return `M ${points[0].x} ${points[0].y}`
  let d = `M ${points[0].x} ${points[0].y}`
  for (let i = 0; i < points.length - 1; i++) {
    const p0 = points[i - 1] ?? points[i]
    const p1 = points[i]
    const p2 = points[i + 1]
    const p3 = points[i + 2] ?? p2
    const c1x = p1.x + (p2.x - p0.x) / 6
    const c1y = p1.y + (p2.y - p0.y) / 6
    const c2x = p2.x - (p3.x - p1.x) / 6
    const c2y = p2.y - (p3.y - p1.y) / 6
    d += ` C ${c1x} ${c1y}, ${c2x} ${c2y}, ${p2.x} ${p2.y}`
  }
  return d
}

function area(points: { x: number; y: number }[]) {
  if (!points.length) return ''
  const base = height - pad.b
  return `${smooth(points)} L ${points[points.length - 1].x} ${base} L ${points[0].x} ${base} Z`
}

function onMove(event: MouseEvent) {
  const svg = event.currentTarget as SVGSVGElement
  const box = svg.getBoundingClientRect()
  const x = ((event.clientX - box.left) / box.width) * width.value
  let nearest = 0
  let dist = Infinity
  values.value.visits.forEach((point, index) => {
    const next = Math.abs(point.x - x)
    if (next < dist) {
      dist = next
      nearest = index
    }
  })
  hover.value = nearest
}
</script>

<template>
  <div ref="wrapRef" class="adm-line">
    <svg :viewBox="`0 0 ${width} ${height}`" @mousemove="onMove" @mouseleave="hover = null">
      <defs>
        <linearGradient id="admVisitFill" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stop-color="#1677ff" stop-opacity="0.18" />
          <stop offset="100%" stop-color="#1677ff" stop-opacity="0" />
        </linearGradient>
      </defs>
      <line
        v-for="tick in values.ticks"
        :key="tick"
        class="grid"
        :x1="pad.l"
        :x2="width - pad.r"
        :y1="pad.t + (height - pad.t - pad.b) * (1 - tick / values.max)"
        :y2="pad.t + (height - pad.t - pad.b) * (1 - tick / values.max)"
      />
      <text
        v-for="tick in values.ticks"
        :key="`t-${tick}`"
        class="axis"
        :x="pad.l - 8"
        :y="pad.t + (height - pad.t - pad.b) * (1 - tick / values.max) + 4"
      >{{ tick }}</text>
      <path class="fill" :d="area(values.visits)" />
      <path class="line visits" :d="smooth(values.visits)" />
      <path class="line visitors" :d="smooth(values.visitors)" />
      <path class="line clicks" :d="smooth(values.clicks)" />
      <g v-if="hover !== null">
        <line class="guide" :x1="values.visits[hover].x" :x2="values.visits[hover].x" :y1="pad.t" :y2="height - pad.b" />
        <circle class="dot visits" :cx="values.visits[hover].x" :cy="values.visits[hover].y" r="4" />
        <circle class="dot visitors" :cx="values.visitors[hover].x" :cy="values.visitors[hover].y" r="4" />
        <circle class="dot clicks" :cx="values.clicks[hover].x" :cy="values.clicks[hover].y" r="4" />
      </g>
      <text
        v-for="(item, index) in values.rows"
        :key="item.date"
        class="axis x"
        :x="values.visits[index].x"
        :y="height - 8"
      >{{ item.date }}</text>
    </svg>
    <div v-if="hover !== null" class="adm-tip">
      <strong>{{ values.rows[hover].date }}</strong>
      <span>访问 {{ values.rows[hover].visits }}</span>
      <span>访客 {{ values.rows[hover].visitors }}</span>
      <span>广告点击 {{ values.rows[hover].clicks }}</span>
    </div>
    <ul class="adm-legend">
      <li><i class="visits" />访问量</li>
      <li><i class="visitors" />独立访客</li>
      <li><i class="clicks" />广告点击</li>
    </ul>
  </div>
</template>
