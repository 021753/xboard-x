<script setup lang="ts">
import { computed, nextTick, onMounted, ref } from 'vue'
import { NDatePicker, NTimePicker } from 'naive-ui'

export type CellEditorKind = 'text' | 'date' | 'datetime' | 'time'

const props = withDefaults(
  defineProps<{
    initial: string
    kind?: CellEditorKind
  }>(),
  { kind: 'text' },
)

const emit = defineEmits<{
  change: [value: string]
  commit: [value: string]
  cancel: []
  tab: [shift: boolean]
}>()

const el = ref<HTMLInputElement | null>(null)
const picking = ref(false)
const composing = ref(false)
let pickerReady = false

function pad(n: number) {
  return String(n).padStart(2, '0')
}

function formatStamp(ts: number, kind: CellEditorKind) {
  const d = new Date(ts)
  const date = `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`
  const time = `${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`
  if (kind === 'date') return date
  if (kind === 'time') return time
  return `${date} ${time}`
}

function parseStamp(raw: string, kind: CellEditorKind): number | null {
  const text = raw.trim()
  if (!text || text.toUpperCase() === 'NULL') return null
  if (kind === 'time') {
    const match = text.match(/^(\d{1,2}):(\d{2})(?::(\d{2}))?/)
    if (!match) return null
    const d = new Date()
    d.setHours(Number(match[1]), Number(match[2]), Number(match[3] || 0), 0)
    return d.getTime()
  }
  const normalized = text.includes('T') ? text : text.replace(' ', 'T')
  const d = new Date(normalized)
  return Number.isNaN(d.getTime()) ? null : d.getTime()
}

const pickerValue = ref<number | null>(parseStamp(props.initial, props.kind))

const pickerType = computed(() => (props.kind === 'date' ? 'date' : 'datetime'))

function formatted() {
  return pickerValue.value == null ? 'NULL' : formatStamp(pickerValue.value, props.kind)
}

function onPick(ts: number | null) {
  pickerValue.value = ts
  emit('change', formatted())
}

function onShow(show: boolean) {
  if (!pickerReady && !show) return
  picking.value = show
  if (!show) emit('commit', formatted())
}

function focusEnd() {
  const input = el.value
  if (!input) return
  input.focus()
  const end = input.value.length
  input.setSelectionRange(end, end)
}

onMounted(() => {
  if (props.kind !== 'text') {
    window.setTimeout(() => {
      pickerReady = true
      picking.value = true
    }, 40)
    return
  }
  const input = el.value
  if (input) input.value = props.initial
  void nextTick(() => {
    focusEnd()
    requestAnimationFrame(() => focusEnd())
  })
})

function current() {
  return el.value?.value ?? props.initial
}

function onInput() {
  emit('change', current())
}

function onKeydown(e: KeyboardEvent) {
  if (composing.value || e.isComposing || e.keyCode === 229) return
  if (e.key === 'Enter') {
    e.preventDefault()
    e.stopPropagation()
    emit('commit', current())
  } else if (e.key === 'Escape') {
    e.preventDefault()
    e.stopPropagation()
    emit('cancel')
  } else if (e.key === 'Tab') {
    e.preventDefault()
    e.stopPropagation()
    emit('tab', e.shiftKey)
  }
}

function onBlur() {
  window.setTimeout(() => {
    if (!el.value || document.activeElement === el.value) return
    emit('commit', current())
  }, 30)
}
</script>

<template>
  <NDatePicker
    v-if="kind === 'date' || kind === 'datetime'"
    class="grid-cell-picker"
    size="small"
    :type="pickerType"
    :value="pickerValue"
    :show="picking"
    :clearable="true"
    :actions="kind === 'datetime' ? ['clear', 'now', 'confirm'] : ['clear', 'confirm']"
    @update:value="onPick"
    @update:show="onShow"
    @mousedown.stop
    @click.stop
  />
  <NTimePicker
    v-else-if="kind === 'time'"
    class="grid-cell-picker"
    size="small"
    format="HH:mm:ss"
    :value="pickerValue"
    :show="picking"
    :clearable="true"
    :actions="['clear', 'now', 'confirm']"
    @update:value="onPick"
    @update:show="onShow"
    @mousedown.stop
    @click.stop
  />
  <input
    v-else
    ref="el"
    class="grid-cell-editor"
    type="text"
    spellcheck="false"
    autocomplete="off"
    @mousedown.stop
    @click.stop
    @input="onInput"
    @keydown="onKeydown"
    @compositionstart="composing = true"
    @compositionend="composing = false"
    @blur="onBlur"
  />
</template>

<style scoped>
.grid-cell-picker {
  width: 100%;
}

.grid-cell-picker :deep(.n-input) {
  --n-height: 22px;
  font-size: 12px;
}
</style>
