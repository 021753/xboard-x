<script setup lang="ts">
import { computed } from 'vue'

const props = defineProps<{
  items: { label: string; value: number; color: string }[]
  centerValue?: number
  centerLabel?: string
}>()

const cx = 88
const cy = 88
const r = 70
const r0 = 44

function polar(radius: number, angle: number) {
  return [cx + radius * Math.cos(angle), cy + radius * Math.sin(angle)]
}

function slicePath(start: number, end: number) {
  const large = end - start > Math.PI ? 1 : 0
  const [x1, y1] = polar(r, start)
  const [x2, y2] = polar(r, end)
  const [x3, y3] = polar(r0, end)
  const [x4, y4] = polar(r0, start)
  return `M ${x1} ${y1} A ${r} ${r} 0 ${large} 1 ${x2} ${y2} L ${x3} ${y3} A ${r0} ${r0} 0 ${large} 0 ${x4} ${y4} Z`
}

const slices = computed(() => {
  const total = props.items.reduce((sum, item) => sum + item.value, 0)
  if (!total) return []
  if (props.items.length === 1) {
    return [{ ...props.items[0], d: slicePath(-Math.PI / 2, Math.PI * 1.5) }]
  }
  let angle = -Math.PI / 2
  return props.items.map((item) => {
    const next = angle + (item.value / total) * Math.PI * 2
    const d = slicePath(angle, next)
    angle = next
    return { ...item, d }
  })
})

const total = computed(() => props.items.reduce((sum, item) => sum + item.value, 0))
</script>

<template>
  <div v-if="!items.length" class="adm-chart-empty">暂无数据</div>
  <div v-else class="adm-donut">
    <svg viewBox="0 0 176 176">
      <path v-for="item in slices" :key="item.label" :d="item.d" :fill="item.color" />
      <text x="88" y="84" text-anchor="middle" class="adm-donut-total">
        {{ centerValue ?? total }}
      </text>
      <text x="88" y="104" text-anchor="middle" class="adm-donut-sub">
        {{ centerLabel || 'UV' }}
      </text>
    </svg>
    <ul>
      <li v-for="item in items" :key="item.label">
        <i :style="{ background: item.color }" />
        <span>{{ item.label }}</span>
        <b>{{ item.value }}</b>
      </li>
    </ul>
  </div>
</template>
