<script setup lang="ts">
defineOptions({ name: 'JsonView' })

import { computed, ref, watch } from 'vue'

const props = withDefaults(
  defineProps<{
    data: unknown
    keyName?: string | number
    depth?: number
    search?: string
    mode?: 'json' | 'tree'
    last?: boolean
    expandAll?: boolean
  }>(),
  { depth: 0, mode: 'json', last: true, expandAll: false },
)

const open = ref(props.expandAll || props.depth < 2)
watch(
  () => props.expandAll,
  (v) => {
    if (v) open.value = true
  },
)

function isObject(v: unknown): v is Record<string, unknown> {
  return v !== null && typeof v === 'object' && !Array.isArray(v)
}

const foldable = computed(() => isObject(props.data) || Array.isArray(props.data))
const entries = computed(() => {
  if (Array.isArray(props.data)) return props.data.map((item, i) => [i, item] as const)
  if (isObject(props.data)) return Object.entries(props.data)
  return [] as Array<readonly [string | number, unknown]>
})

function primitiveClass(v: unknown) {
  if (v === null) return 'null'
  const t = typeof v
  if (t === 'string') return 'str'
  if (t === 'number') return 'num'
  if (t === 'boolean') return 'bool'
  return 'str'
}

function primitiveText(v: unknown) {
  if (props.mode === 'tree' && typeof v === 'string') return v
  if (typeof v === 'string') return JSON.stringify(v)
  if (v === null) return 'null'
  return String(v)
}

function hit(text: string) {
  const q = props.search?.trim()
  if (!q) return false
  return text.toLowerCase().includes(q.toLowerCase())
}

function brace(openChar: boolean) {
  if (props.mode === 'tree') return ''
  if (Array.isArray(props.data)) return openChar ? '[' : ']'
  return openChar ? '{' : '}'
}

function preview() {
  const n = entries.value.length
  if (Array.isArray(props.data)) return `Array(${n})`
  return `Object{${n}}`
}
</script>

<template>
  <div class="json-node" :class="{ root: depth === 0 }">
    <div
      class="json-line"
      :class="{ hit: hit(String(keyName ?? '') + primitiveText(data)) }"
      :style="{ '--indent': `${depth * 16}px` }"
    >
      <div class="json-body">
        <button v-if="foldable" type="button" class="fold" :class="{ open }" @click="open = !open">▸</button>
        <span v-else class="fold-sp" />
        <span v-if="keyName !== undefined && keyName !== ''" class="key">{{ mode === 'json' ? JSON.stringify(String(keyName)) : keyName }}</span>
        <span v-if="keyName !== undefined && keyName !== ''" class="colon">{{ mode === 'json' ? ': ' : ': ' }}</span>
        <template v-if="!foldable">
          <span :class="['val', primitiveClass(data)]">{{ primitiveText(data) }}</span>
          <span v-if="mode === 'json' && !last" class="punct">,</span>
        </template>
        <template v-else>
          <span class="punct">{{ brace(true) }}</span>
          <span v-if="!open" class="preview" @click="open = true">{{ preview() }}</span>
          <span v-if="!open" class="punct">{{ brace(false) }}</span>
          <span v-if="mode === 'json' && !open && !last" class="punct">,</span>
        </template>
      </div>
    </div>
    <template v-if="foldable && open">
      <JsonView
        v-for="(item, idx) in entries"
        :key="String(item[0])"
        :data="item[1]"
        :key-name="item[0]"
        :depth="depth + 1"
        :search="search"
        :mode="mode"
        :expand-all="expandAll"
        :last="idx === entries.length - 1"
      />
      <div v-if="mode === 'json'" class="json-line close-line" :style="{ '--indent': `${depth * 16}px` }">
        <div class="json-body">
          <span class="fold-sp" />
          <span class="punct">{{ brace(false) }}</span>
          <span v-if="!last" class="punct">,</span>
        </div>
      </div>
    </template>
  </div>
</template>

<style scoped>
.json-node {
  font-family: 'Cascadia Code', Consolas, monospace;
  font-size: 12px;
  line-height: 20px;
}

.json-node.root {
  counter-reset: json-line;
}

.json-line {
  display: grid;
  grid-template-columns: 44px minmax(0, 1fr);
  align-items: start;
  min-height: 20px;
  counter-increment: json-line;
}

.json-line.hit {
  background: var(--xb-primary-soft);
}

.json-line::before {
  content: counter(json-line);
  grid-column: 1;
  text-align: right;
  padding: 0 8px 0 0;
  color: var(--xb-text-muted);
  user-select: none;
  font-variant-numeric: tabular-nums;
}

.json-body {
  grid-column: 2;
  min-width: 0;
  padding-left: var(--indent, 0px);
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  word-break: break-word;
}

.fold,
.fold-sp {
  width: 16px;
  flex-shrink: 0;
  border: none;
  background: transparent;
  color: var(--xb-text-muted);
  cursor: pointer;
  line-height: 20px;
  padding: 0;
}

.fold {
  transform: rotate(0deg);
}

.fold.open {
  transform: rotate(90deg);
}

.key {
  color: #16a34a;
}

.colon,
.punct {
  color: var(--xb-text-muted);
}

.val.str {
  color: #d97706;
}

.val.num {
  color: #2563eb;
}

.val.bool {
  color: #7c3aed;
}

.val.null {
  color: var(--xb-text-muted);
}

.preview {
  color: var(--xb-text-muted);
  margin-left: 6px;
  cursor: pointer;
}

.close-line {
  padding-left: 0;
}
</style>
