<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'

export interface DauPoint {
  date: string
  fullDate: string
  pv: number
  dau: number
  loginDau: number
}

const props = defineProps<{
  series: DauPoint[]
}>()

const wrapRef = ref<HTMLElement | null>(null)
const hover = ref<number | null>(null)
const width = ref(920)
const height = 248
const pad = { l: 44, r: 20, t: 20, b: 32 }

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
  const rows: DauPoint[] = props.series.length
    ? props.series
    : [{ date: '', fullDate: '', pv: 0, dau: 0, loginDau: 0 }]
  const max = Math.max(1, ...rows.flatMap((item) => [item.dau, item.loginDau]))
  const w = width.value
  const innerW = w - pad.l - pad.r
  const innerH = height - pad.t - pad.b
  const step = rows.length > 1 ? innerW / (rows.length - 1) : innerW
  const points = (key: 'dau' | 'loginDau') =>
    rows.map((item, index) => ({
      x: pad.l + index * step,
      y: pad.t + innerH - (item[key] / max) * innerH,
      value: item[key],
    }))
  const labelEvery = rows.length > 20 ? 5 : rows.length > 12 ? 2 : 1
  return {
    rows,
    max,
    dau: points('dau'),
    loginDau: points('loginDau'),
    ticks: [0, Math.round(max / 2), max],
    labelEvery,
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
  values.value.dau.forEach((point, index) => {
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
        <linearGradient id="admDauFill" x1="0" y1="0" x2="0" y2="1">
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
      <path :d="area(values.dau)" fill="url(#admDauFill)" />
      <path class="line visits" :d="smooth(values.dau)" />
      <path class="line visitors" :d="smooth(values.loginDau)" />
      <g v-if="hover !== null">
        <line class="guide" :x1="values.dau[hover].x" :x2="values.dau[hover].x" :y1="pad.t" :y2="height - pad.b" />
        <circle class="dot visits" :cx="values.dau[hover].x" :cy="values.dau[hover].y" r="4" />
        <circle class="dot visitors" :cx="values.loginDau[hover].x" :cy="values.loginDau[hover].y" r="4" />
      </g>
      <template v-for="(item, index) in values.rows" :key="item.fullDate || index">
        <text
          v-if="index % values.labelEvery === 0 || index === values.rows.length - 1"
          class="axis x"
          :x="values.dau[index].x"
          :y="height - 8"
        >{{ item.date }}</text>
      </template>
    </svg>
    <div v-if="hover !== null" class="adm-tip">
      <strong>{{ values.rows[hover].fullDate }}</strong>
      <span>设备日活 (DAU) {{ values.rows[hover].dau }}</span>
      <span>登录日活 {{ values.rows[hover].loginDau }}</span>
      <span>访问量 (PV) {{ values.rows[hover].pv }}</span>
    </div>
    <ul class="adm-legend">
      <li><i class="visits" />设备日活 (DAU)</li>
      <li><i class="visitors" />登录用户日活</li>
    </ul>
  </div>
</template>
