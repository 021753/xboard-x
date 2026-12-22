<script setup lang="ts">
import { computed, ref } from 'vue'
import { NButton, NCheckbox, NIcon, NInput, NPopover } from 'naive-ui'
import { FunnelOutline, SearchOutline } from '@vicons/ionicons5'
import type { ColumnFilter, FilterOption, FilterValue } from '@/utils/columnFilter'

const props = defineProps<{
  field: string
  filter?: ColumnFilter
  allowGlobal: boolean
  options: (global: boolean) => Promise<FilterOption[]>
}>()
const emit = defineEmits<{ apply: [filter?: ColumnFilter] }>()
const open = ref(false)
const global = ref(false)
const search = ref('')
const options = ref<FilterOption[]>([])
const selected = ref(new Set<FilterValue>())
const loading = ref(false)
const error = ref('')
let request = 0
const label = (v: FilterValue) => v === null ? 'NULL' : v === '' ? '（空字符串）' : v
const visible = computed(() => {
  const q = search.value.trim().toLowerCase()
  return options.value.filter(o => label(o.value).toLowerCase().includes(q))
})
const checked = computed(() => visible.value.filter(o => selected.value.has(o.value)).length)
function toggle(value: FilterValue, on: boolean) {
  if (on) selected.value.add(value)
  else selected.value.delete(value)
}
async function load(all: boolean) {
  const id = ++request
  global.value = all
  error.value = ''
  loading.value = true
  options.value = []
  try {
    const items = await props.options(all)
    if (id !== request) return
    const saved = props.filter?.global === all ? props.filter.values : undefined
    selected.value = new Set(saved)
    const missing = new Set(saved)
    for (const item of items) missing.delete(item.value)
    options.value = [...Array.from(missing, value => ({ value, count: 0 })), ...items]
  } catch (e) {
    if (id === request) error.value = String(e)
  } finally {
    if (id === request) loading.value = false
  }
}
function show(on: boolean) {
  open.value = on
  request++
  if (on) {
    search.value = ''
    void load(props.filter?.global ?? false)
  }
}
function apply(clear = false) {
  emit('apply', clear ? undefined : { global: global.value, values: new Set(selected.value) })
  show(false)
}
</script>

<template>
  <NPopover trigger="click" placement="bottom-start" :show="open" :show-arrow="false" @update:show="show">
    <template #trigger>
      <button class="filter-btn" :class="{ active: filter || open }" type="button" :aria-label="'筛选 ' + field" :aria-expanded="open">
        <NIcon size="13"><FunnelOutline /></NIcon>
      </button>
    </template>
    <div class="filter-panel" @keydown.esc.stop="show(false)" @click.stop>
      <div class="line">
        <strong>数据过滤</strong>
        <NCheckbox v-if="allowGlobal" :checked="global" @update:checked="load">全局过滤</NCheckbox>
        <small v-else>已加载数据</small>
      </div>
      <div class="line">
        <NInput v-model:value="search" size="small" clearable placeholder="搜索列值">
          <template #prefix><NIcon><SearchOutline /></NIcon></template>
        </NInput>
        <NCheckbox :checked="!!checked && checked === visible.length" :indeterminate="checked > 0 && checked < visible.length"
          @update:checked="on => visible.forEach(o => toggle(o.value, on))">全选</NCheckbox>
      </div>
      <div class="choices">
        <div v-if="loading">加载中…</div>
        <div v-else-if="error">{{ error }}</div>
        <div v-else-if="!visible.length">没有匹配的值</div>
        <label v-for="o in visible" :key="JSON.stringify(o.value)" class="choice">
          <input type="checkbox" :checked="selected.has(o.value)" @change="toggle(o.value, ($event.target as HTMLInputElement).checked)" />
          <span :title="label(o.value)" :class="{ muted: o.value === null }">{{ label(o.value) }}</span>
          <small>({{ o.count }})</small>
        </label>
      </div>
      <small v-if="global && options.length >= 1000">最多列出 1000 个不同值</small>
      <div class="line">
        <NButton size="tiny" quaternary @click="apply(true)">清除筛选</NButton>
        <NButton type="primary" size="small" :disabled="loading || !!error || !selected.size" @click="apply()">应用 ({{ selected.size }})</NButton>
      </div>
    </div>
  </NPopover>
</template>

<style scoped>
.filter-btn { display: grid; place-items: center; width: 18px; height: 22px; flex: none; cursor: pointer; background: transparent; color: var(--xb-text-muted); border: 0; border-radius: 4px; }
.filter-btn:hover { background: var(--xb-primary-soft); color: var(--xb-text); }
.filter-btn.active { color: #3883ef; background: rgba(59,130,246,.13); }
.filter-panel { width: 252px; display: grid; gap: 10px; font-size: 13px; }
.line, .choice { display: flex; align-items: center; gap: 8px; justify-content: space-between; min-width: 0; }
.line .n-checkbox { flex: none; }
.choices { max-height: 240px; overflow: auto; overscroll-behavior: none; overflow-wrap: anywhere; }
.choice { cursor: pointer; padding: 5px 4px; border-radius: 4px; }
.choice:hover { background: var(--xb-primary-soft); }
.choice span { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: pre; }
small, .muted { color: var(--xb-text-muted); }
</style>
