<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useSettingsStore } from '@/stores/settings'
import {
  AddOutline,
  ArrowRedoOutline,
  ArrowUndoOutline,
  ContractOutline,
  RemoveOutline,
  SearchOutline,
  TrashOutline,
} from '@vicons/ionicons5'
import { NIcon } from 'naive-ui'
import LogicFlow, { PolygonNode, PolygonNodeModel } from '@logicflow/core'
import '@logicflow/core/dist/index.css'

const props = defineProps<{ modelValue: string }>()
const emit = defineEmits<{ 'update:modelValue': [value: string] }>()

type Point = [number, number]
type ShapeItem = {
  type: string
  label: string
  text?: string
  properties?: Record<string, unknown>
  kind: 'rect' | 'round' | 'circle' | 'ellipse' | 'diamond' | 'text' | 'poly'
  points?: Point[]
}

const host = ref<HTMLElement | null>(null)
const shapeQuery = ref('')

const polygons: { type: string; label: string; points: Point[] }[] = [
  { type: 'triangle', label: '三角形', points: [[50, 4], [96, 66], [4, 66]] },
  { type: 'right-triangle', label: '直角三角形', points: [[4, 4], [96, 66], [4, 66]] },
  { type: 'parallelogram', label: '平行四边形', points: [[24, 6], [96, 6], [76, 64], [4, 64]] },
  { type: 'trapezoid', label: '梯形', points: [[24, 6], [76, 6], [96, 64], [4, 64]] },
  { type: 'pentagon', label: '五边形', points: [[50, 2], [96, 28], [78, 68], [22, 68], [4, 28]] },
  { type: 'hexagon', label: '六边形', points: [[28, 4], [72, 4], [96, 35], [72, 66], [28, 66], [4, 35]] },
  { type: 'octagon', label: '八边形', points: [[30, 4], [70, 4], [96, 22], [96, 48], [70, 66], [30, 66], [4, 48], [4, 22]] },
  { type: 'chevron', label: '燕尾', points: [[4, 6], [68, 6], [96, 35], [68, 64], [4, 64], [28, 35]] },
  { type: 'arrow-right', label: '右箭头', points: [[4, 20], [58, 20], [58, 6], [96, 35], [58, 64], [58, 50], [4, 50]] },
  { type: 'arrow-left', label: '左箭头', points: [[96, 20], [42, 20], [42, 6], [4, 35], [42, 64], [42, 50], [96, 50]] },
  { type: 'arrow-both', label: '双向箭头', points: [[22, 20], [78, 20], [78, 6], [96, 35], [78, 64], [78, 50], [22, 50], [22, 64], [4, 35], [22, 6]] },
  { type: 'document', label: '文档', points: [[6, 4], [72, 4], [94, 24], [94, 66], [6, 66]] },
  { type: 'flag', label: '旗帜', points: [[8, 4], [92, 4], [76, 24], [92, 44], [8, 44]] },
  { type: 'star', label: '星形', points: [[50, 2], [61, 26], [88, 26], [66, 42], [74, 66], [50, 52], [26, 66], [34, 42], [12, 26], [39, 26]] },
]

const groups: { name: string; items: ShapeItem[] }[] = [
  {
    name: '通用',
    items: [
      { type: 'rect', label: '矩形', kind: 'rect' },
      { type: 'rect', label: '圆角矩形', kind: 'round', properties: { radius: 16 } },
      { type: 'text', label: '文本', kind: 'text', text: '文本' },
      { type: 'ellipse', label: '椭圆', kind: 'ellipse' },
      { type: 'circle', label: '圆形', kind: 'circle' },
      { type: 'diamond', label: '菱形', kind: 'diamond' },
      ...polygons.slice(0, 8).map((item) => ({ ...item, kind: 'poly' as const })),
    ],
  },
  {
    name: '箭头',
    items: polygons.slice(8, 11).map((item) => ({ ...item, kind: 'poly' as const })),
  },
  {
    name: '其他',
    items: polygons.slice(11).map((item) => ({ ...item, kind: 'poly' as const })),
  },
]

const visibleGroups = computed(() => {
  const q = shapeQuery.value.trim().toLowerCase()
  return groups
    .map((group) => ({
      ...group,
      items: group.items.filter((item) => !q || item.label.toLowerCase().includes(q)),
    }))
    .filter((group) => group.items.length)
})

let lf: LogicFlow | null = null
let observer: ResizeObserver | undefined
let ready = false

function pathOf(points: Point[]) {
  return points.map((point, index) => `${index ? 'L' : 'M'}${point[0]} ${point[1]}`).join(' ') + ' Z'
}

function toGraph(raw: string) {
  const text = raw.trim()
  if (text.startsWith('{')) {
    try {
      const data = JSON.parse(text) as { nodes?: unknown; edges?: unknown }
      if (Array.isArray(data.nodes) && Array.isArray(data.edges)) return data
    } catch {
      /* 旧的箭头文本 */
    }
  }
  const steps = (text.includes('->') ? text.split('->') : text.split('\n'))
    .map((item) => item.trim())
    .filter(Boolean)
  const nodes = steps.map((label, index) => ({
    id: `n${index + 1}`,
    type: index === 0 || index === steps.length - 1 ? 'circle' : 'rect',
    x: 160 + index * 180,
    y: 180,
    text: label,
  }))
  const edges = steps.slice(1).map((_, index) => ({
    id: `e${index + 1}`,
    type: 'polyline',
    sourceNodeId: `n${index + 1}`,
    targetNodeId: `n${index + 2}`,
  }))
  return { nodes, edges }
}

function registerShapes(graph: LogicFlow) {
  for (const item of polygons) {
    const points = item.points
    class Model extends PolygonNodeModel {
      setAttributes() {
        super.setAttributes()
        this.points = points
      }
    }
    graph.register({ type: item.type, view: PolygonNode, model: Model })
  }
}

function publish() {
  if (!lf || !ready) return
  const next = JSON.stringify(lf.getGraphData())
  if (next !== props.modelValue) emit('update:modelValue', next)
}

function dragShape(shape: ShapeItem) {
  lf?.dnd.startDrag({
    type: shape.type,
    text: shape.text ?? '',
    properties: shape.properties,
  })
}

function undo() {
  lf?.undo()
}
function redo() {
  lf?.redo()
}
function zoomIn() {
  lf?.zoom(true)
}
function zoomOut() {
  lf?.zoom(false)
}
function fit() {
  lf?.fitView()
}
function removeSelected() {
  if (!lf) return
  const selected = lf.getSelectElements(true)
  for (const node of selected.nodes || []) lf.deleteElement(node.id)
  for (const edge of selected.edges || []) lf.deleteElement(edge.id)
  publish()
}

let stopThemeWatch: (() => void) | null = null

onMounted(() => {
  if (!host.value) return
  const settings = useSettingsStore()
  lf = new LogicFlow({
    container: host.value,
    grid: { size: 20, visible: true },
    keyboard: { enabled: true },
    edgeType: 'polyline',
    themeMode: settings.isDark ? 'dark' : 'default',
    style: { rect: { rx: 8, ry: 8 } },
  })
  stopThemeWatch = watch(
    () => settings.isDark,
    (dark) => {
      lf?.setTheme({}, dark ? 'dark' : 'default')
    },
  )
  registerShapes(lf)
  lf.render(toGraph(props.modelValue) as never)
  lf.on('history:change', publish)
  ready = true
  observer = new ResizeObserver(() => {
    const rect = host.value?.getBoundingClientRect()
    if (rect && rect.width > 0 && rect.height > 0) lf?.resize(rect.width, rect.height)
  })
  observer.observe(host.value)
})

onUnmounted(() => {
  stopThemeWatch?.()
  stopThemeWatch = null
  observer?.disconnect()
  lf?.destroy()
  lf = null
})
</script>

<template>
  <div class="flow-editor">
    <aside>
      <label class="find">
        <NIcon :size="13"><SearchOutline /></NIcon>
        <input v-model="shapeQuery" placeholder="搜索图形" />
      </label>
      <div class="groups">
        <section v-for="group in visibleGroups" :key="group.name">
          <p>{{ group.name }}</p>
          <div class="grid">
            <button
              v-for="(shape, index) in group.items"
              :key="`${shape.type}-${index}`"
              type="button"
              :title="shape.label"
              @pointerdown.prevent="dragShape(shape)"
            >
              <svg viewBox="0 0 100 70">
                <rect v-if="shape.kind === 'rect'" x="8" y="12" width="84" height="46" rx="2" />
                <rect v-else-if="shape.kind === 'round'" x="8" y="12" width="84" height="46" rx="16" />
                <ellipse v-else-if="shape.kind === 'ellipse'" cx="50" cy="35" rx="42" ry="24" />
                <circle v-else-if="shape.kind === 'circle'" cx="50" cy="35" r="24" />
                <polygon v-else-if="shape.kind === 'diamond'" points="50,6 94,35 50,64 6,35" />
                <text v-else-if="shape.kind === 'text'" x="50" y="42" text-anchor="middle">Text</text>
                <path v-else :d="pathOf(shape.points || [])" />
              </svg>
            </button>
          </div>
        </section>
        <p v-if="!visibleGroups.length" class="empty">没有这个图形</p>
      </div>
    </aside>
    <div class="stage">
      <div class="bar">
        <button type="button" data-tip="撤销" @click="undo"><NIcon :size="16"><ArrowUndoOutline /></NIcon></button>
        <button type="button" data-tip="重做" @click="redo"><NIcon :size="16"><ArrowRedoOutline /></NIcon></button>
        <button type="button" data-tip="放大" @click="zoomIn"><NIcon :size="16"><AddOutline /></NIcon></button>
        <button type="button" data-tip="缩小" @click="zoomOut"><NIcon :size="16"><RemoveOutline /></NIcon></button>
        <button type="button" data-tip="适应" @click="fit"><NIcon :size="16"><ContractOutline /></NIcon></button>
        <button type="button" data-tip="删除" @click="removeSelected"><NIcon :size="16"><TrashOutline /></NIcon></button>
      </div>
      <div ref="host" class="canvas" />
    </div>
  </div>
</template>

<style scoped>
.flow-editor {
  flex: 1;
  min-height: 420px;
  display: flex;
  border-top: 1px solid var(--xb-border);
}

aside {
  width: 196px;
  flex: none;
  display: flex;
  flex-direction: column;
  min-height: 0;
  border-right: 1px solid var(--xb-border);
  background: var(--xb-surface);
}

.find {
  display: flex;
  align-items: center;
  gap: 6px;
  margin: 10px;
  height: 30px;
  padding: 0 8px;
  border: 1px solid var(--xb-border);
  border-radius: 8px;
  color: var(--xb-text-muted);
}

.find input {
  width: 100%;
  border: 0;
  outline: none;
  background: transparent;
  color: var(--xb-text);
  font-size: 12px;
}

.groups {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 0 10px 12px;
}

section p,
.empty {
  margin: 8px 2px;
  font-size: 12px;
  color: var(--xb-text-muted);
}

.grid {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 6px;
}

.grid button {
  height: 36px;
  padding: 4px;
  border: 1px solid transparent;
  border-radius: 6px;
  background: transparent;
  color: var(--xb-text);
  cursor: grab;
}

.grid button:hover {
  border-color: var(--xb-border);
  background: var(--xb-primary-soft);
}

.grid button:active {
  cursor: grabbing;
}

svg {
  width: 100%;
  height: 100%;
  fill: none;
  stroke: currentColor;
  stroke-width: 3;
  stroke-linejoin: round;
}

svg text {
  fill: currentColor;
  stroke: none;
  font-size: 22px;
  font-family: sans-serif;
}

.stage {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.bar {
  display: flex;
  gap: 2px;
  padding: 6px 8px;
  border-bottom: 1px solid var(--xb-border);
}

.bar button {
  position: relative;
  display: grid;
  place-items: center;
  width: 30px;
  height: 28px;
  border: 0;
  border-radius: 7px;
  background: transparent;
  color: var(--xb-text-secondary);
  cursor: pointer;
}

.bar button:hover {
  background: var(--xb-primary-soft);
  color: var(--xb-text);
}

.bar button:hover::after {
  content: attr(data-tip);
  position: absolute;
  top: calc(100% + 6px);
  left: 50%;
  transform: translateX(-50%);
  padding: 3px 7px;
  border-radius: 6px;
  background: #111;
  color: #fff;
  font-size: 12px;
  white-space: nowrap;
  z-index: 5;
  pointer-events: none;
}

.canvas {
  flex: 1;
  min-height: 0;
}
</style>
