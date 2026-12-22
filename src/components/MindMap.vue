<script setup lang="ts">
import { defineComponent, h, ref, watch, type PropType } from 'vue'

interface MindNode {
  text: string
  children: MindNode[]
}

const props = defineProps<{ modelValue: string }>()
const emit = defineEmits<{ 'update:modelValue': [value: string] }>()

const selected = ref<number[]>([])
const menu = ref<{ x: number; y: number; path: number[] } | null>(null)

function parse(text: string): MindNode {
  const rows = text.split('\n').map((line) => ({
    depth: Math.floor((line.match(/^ */)?.[0].length || 0) / 2),
    text: line.trim(),
  })).filter((row) => row.text)
  const root: MindNode = { text: rows[0]?.text || '中心主题', children: [] }
  const stack = [{ depth: rows[0]?.depth ?? 0, node: root }]
  for (const row of rows.slice(1)) {
    const node: MindNode = { text: row.text, children: [] }
    while (stack.length > 1 && stack[stack.length - 1].depth >= row.depth) stack.pop()
    stack[stack.length - 1].node.children.push(node)
    stack.push({ depth: row.depth, node })
  }
  return root
}

function serialize(node: MindNode, depth = 0): string {
  const lines = [`${'  '.repeat(depth)}${node.text || '未命名'}`]
  node.children.forEach((child) => lines.push(serialize(child, depth + 1)))
  return lines.join('\n')
}

const root = ref<MindNode>(parse(props.modelValue))

watch(() => props.modelValue, (value) => {
  if (serialize(parse(value)) !== serialize(root.value)) root.value = parse(value)
})

function commit() {
  emit('update:modelValue', serialize(root.value))
}

function nodeAt(path: number[]) {
  let node = root.value
  for (const index of path) node = node.children[index]
  return node
}

function parentAt(path: number[]) {
  if (!path.length) return null
  return { parent: nodeAt(path.slice(0, -1)), index: path[path.length - 1] }
}

function samePath(a: number[], b: number[]) {
  return a.length === b.length && a.every((item, index) => item === b[index])
}

function choose(path: number[]) {
  selected.value = [...path]
  menu.value = null
}

function openMenu(event: MouseEvent, path: number[]) {
  event.preventDefault()
  event.stopPropagation()
  selected.value = [...path]
  const width = 168
  const height = 220
  menu.value = {
    x: Math.min(event.clientX, window.innerWidth - width - 8),
    y: Math.min(event.clientY, window.innerHeight - height - 8),
    path: [...path],
  }
}

function rename(path: number[], text: string) {
  nodeAt(path).text = text.replace(/\n/g, ' ')
  commit()
}

function addChild(path: number[]) {
  const node = nodeAt(path)
  node.children.push({ text: '分支主题', children: [] })
  selected.value = [...path, node.children.length - 1]
  menu.value = null
  commit()
}

function addSibling(path: number[]) {
  const place = parentAt(path)
  if (!place) return
  place.parent.children.splice(place.index + 1, 0, { text: '分支主题', children: [] })
  selected.value = [...path.slice(0, -1), place.index + 1]
  menu.value = null
  commit()
}

function addParent(path: number[]) {
  const place = parentAt(path)
  if (!place) return
  const current = place.parent.children[place.index]
  place.parent.children[place.index] = { text: '上级主题', children: [current] }
  menu.value = null
  commit()
}

function removeNode(path: number[]) {
  const place = parentAt(path)
  if (!place) return
  place.parent.children.splice(place.index, 1)
  selected.value = path.slice(0, -1)
  menu.value = null
  commit()
}

function moveNode(path: number[], step: number) {
  const place = parentAt(path)
  if (!place) return
  const next = place.index + step
  if (next < 0 || next >= place.parent.children.length) return
  const [item] = place.parent.children.splice(place.index, 1)
  place.parent.children.splice(next, 0, item)
  selected.value = [...path.slice(0, -1), next]
  menu.value = null
  commit()
}

const menuPath = () => menu.value?.path || []
const menuParent = () => parentAt(menuPath())

const MindBranch: ReturnType<typeof defineComponent> = defineComponent({
  name: 'MindBranch',
  props: {
    node: { type: Object as PropType<MindNode>, required: true },
    path: { type: Array as PropType<number[]>, required: true },
    selected: { type: Array as PropType<number[]>, required: true },
    root: { type: Boolean, default: false },
  },
  emits: ['select', 'menu', 'rename'],
  setup(branchProps, { emit: branchEmit }) {
    const draft = ref(branchProps.node.text)
    watch(() => branchProps.node.text, (text) => {
      draft.value = text
    })
    return (): ReturnType<typeof h> => {
      const path = branchProps.path
      const on = samePath(branchProps.selected, path)
      return h('div', { class: ['branch', { root: branchProps.root }] }, [
        h('input', {
          class: ['node', { root: branchProps.root, on }],
          value: draft.value,
          onInput: (event: Event) => {
            draft.value = (event.target as HTMLInputElement).value
            branchEmit('rename', path, draft.value)
          },
          onFocus: () => branchEmit('select', path),
          onClick: (event: MouseEvent) => {
            event.stopPropagation()
            branchEmit('select', path)
          },
          onContextmenu: (event: MouseEvent) => branchEmit('menu', event, path),
        }),
        branchProps.node.children.length
          ? h('div', { class: 'kids' }, branchProps.node.children.map((child, index): ReturnType<typeof h> => h(MindBranch, {
            node: child,
            path: [...path, index],
            selected: branchProps.selected,
            onSelect: (next: number[]) => branchEmit('select', next),
            onMenu: (event: MouseEvent, next: number[]) => branchEmit('menu', event, next),
            onRename: (next: number[], text: string) => branchEmit('rename', next, text),
          })))
          : null,
      ])
    }
  },
})
</script>

<template>
  <div class="map" @click="menu = null" @contextmenu.self.prevent>
    <MindBranch
      :node="root"
      :path="[]"
      :selected="selected"
      root
      @select="choose"
      @menu="openMenu"
      @rename="rename"
    />
    <div v-if="menu" class="menu" :style="{ left: `${menu.x}px`, top: `${menu.y}px` }" @click.stop @contextmenu.prevent>
      <button type="button" :disabled="!menu.path.length" @click="removeNode(menu.path)">删除</button>
      <button type="button" @click="addChild(menu.path)">插入下级主题</button>
      <button type="button" :disabled="!menu.path.length" @click="addSibling(menu.path)">插入同级主题</button>
      <button type="button" :disabled="!menu.path.length" @click="addParent(menu.path)">插入上级主题</button>
      <button type="button" :disabled="!menuParent() || menuParent()!.index === 0" @click="moveNode(menu.path, -1)">上移节点</button>
      <button type="button" :disabled="!menuParent() || menuParent()!.index === menuParent()!.parent.children.length - 1" @click="moveNode(menu.path, 1)">下移节点</button>
    </div>
  </div>
</template>

<style scoped>
.map {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 28px;
  background:
    radial-gradient(circle at 1px 1px, rgba(0, 0, 0, 0.04) 1px, transparent 0) 0 0 / 18px 18px;
}

.menu {
  position: fixed;
  z-index: 20;
  width: 160px;
  padding: 6px;
  border-radius: 10px;
  background: var(--xb-bg);
  box-shadow: 0 12px 32px rgba(15, 23, 42, 0.16);
}

.menu button {
  display: block;
  width: 100%;
  height: 32px;
  padding: 0 10px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--xb-text);
  font-size: 13px;
  text-align: left;
  cursor: pointer;
}

.menu button:hover:not(:disabled) {
  background: #eef4ff;
}

.menu button:disabled {
  color: var(--xb-text-muted);
  cursor: default;
}
</style>

<style>
.branch {
  display: flex;
  align-items: center;
}
.branch .node {
  width: 148px;
  height: 40px;
  padding: 0 12px;
  border: 1px solid #d7e3ff;
  border-radius: 10px;
  background: #f4f7ff;
  color: #243056;
  font-size: 14px;
  text-align: center;
  outline: none;
}
.branch .node.root {
  width: 168px;
  height: 48px;
  border-color: transparent;
  background: #4c8dff;
  color: #fff;
  font-size: 16px;
  font-weight: 600;
}
.branch .node.on {
  box-shadow: 0 0 0 3px rgba(76, 141, 255, 0.28);
}
.kids {
  display: flex;
  flex-direction: column;
  justify-content: center;
  gap: 12px;
  margin-left: 36px;
  position: relative;
}
.kids::before {
  content: '';
  position: absolute;
  left: -18px;
  top: 20px;
  bottom: 20px;
  width: 18px;
  border-left: 2px solid #c5d4ff;
  border-radius: 10px 0 0 10px;
}
.kids > .branch {
  position: relative;
}
.kids > .branch::before {
  content: '';
  position: absolute;
  left: -18px;
  top: 50%;
  width: 18px;
  height: 2px;
  background: #c5d4ff;
}
</style>
