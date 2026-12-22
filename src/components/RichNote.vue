<script setup lang="ts">
import { onMounted, ref, watch } from 'vue'
import {
  ArrowRedoOutline,
  ArrowUndoOutline,
  BrushOutline,
  CheckboxOutline,
  ColorWandOutline,
  EllipsisHorizontalOutline,
  ImageOutline,
  LinkOutline,
  ListOutline,
  ReorderFourOutline,
  TextOutline,
} from '@vicons/ionicons5'
import { NIcon } from 'naive-ui'

const props = defineProps<{ noteId: string; modelValue: string }>()
const emit = defineEmits<{
  'update:modelValue': [value: string]
  'pick-image': []
  'paste-image': [file: File]
}>()

const editor = ref<HTMLElement | null>(null)
const block = ref('p')
const font = ref('默认字体')
const size = ref('14')
const menu = ref<'insert' | 'more' | 'color' | 'mark' | ''>('')
const painting = ref(false)
let saved: Range | null = null
let copiedStyle = ''

const fonts = ['默认字体', '宋体', '黑体', '楷体', '微软雅黑', 'Arial', 'Georgia', 'Menlo']
const sizes = ['12', '14', '16', '18', '20', '24', '32']
const ink = ['#111111', '#e11d48', '#d97706', '#16a34a', '#2563eb', '#7c3aed']
const marks = ['transparent', '#fde68a', '#bbf7d0', '#bfdbfe', '#fecdd3', '#e5e7eb']

const FORBIDDEN_TAGS = new Set([
  'script',
  'iframe',
  'object',
  'embed',
  'svg',
  'math',
  'style',
  'link',
  'meta',
  'base',
  'form',
  'textarea',
  'button',
  'template',
])

function isSafeUrl(raw: string, allowDataImage: boolean) {
  const val = raw.trim().replace(/[\u0000-\u0020]+/g, '')
  if (!val) return false
  if (val.startsWith('#') || val.startsWith('/') || val.startsWith('./') || val.startsWith('../')) return true
  const lower = val.toLowerCase()
  if (lower.startsWith('http://') || lower.startsWith('https://') || lower.startsWith('mailto:')) return true
  if (allowDataImage && /^data:image\/(png|jpeg|jpg|gif|webp|bmp|avif);base64,/i.test(val)) return true
  return false
}

function sanitize(html: string) {
  if (!html) return ''
  const doc = new DOMParser().parseFromString(html, 'text/html')
  const walk = (node: Node) => {
    const children = Array.from(node.childNodes)
    for (const child of children) {
      if (child.nodeType === Node.COMMENT_NODE) {
        child.parentNode?.removeChild(child)
        continue
      }
      if (child.nodeType !== Node.ELEMENT_NODE) continue
      const el = child as Element
      const tag = el.tagName.toLowerCase()
      if (FORBIDDEN_TAGS.has(tag)) {
        el.parentNode?.removeChild(el)
        continue
      }
      if (tag === 'input' && (el.getAttribute('type') || '').toLowerCase() !== 'checkbox') {
        el.parentNode?.removeChild(el)
        continue
      }
      for (const attr of Array.from(el.attributes)) {
        const name = attr.name.toLowerCase()
        const val = attr.value
        if (name.startsWith('on') || name === 'srcdoc' || name === 'formaction') {
          el.removeAttribute(attr.name)
          continue
        }
        if (name === 'href' || name === 'xlink:href') {
          if (!isSafeUrl(val, false)) el.removeAttribute(attr.name)
          continue
        }
        if (name === 'src') {
          if (!isSafeUrl(val, tag === 'img')) el.removeAttribute(attr.name)
          continue
        }
        if (name === 'style' && /(expression\s*\(|javascript:|vbscript:|url\s*\(\s*['"]?\s*javascript:)/i.test(val)) {
          el.removeAttribute(attr.name)
        }
      }
      if (tag === 'a' && el.hasAttribute('href')) {
        el.setAttribute('rel', 'noopener noreferrer')
      }
      walk(el)
    }
  }
  walk(doc.body)
  return doc.body.innerHTML
}

function toEditorHtml(content: string) {
  const trimmed = content.trim()
  if (!trimmed) return '<p><br></p>'
  if (/<\/?[a-z][\s\S]*>/i.test(trimmed)) return sanitize(trimmed)
  const text = trimmed
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/\n/g, '<br>')
  return `<p>${text}</p>`
}

function remember() {
  const sel = window.getSelection()
  if (sel && sel.rangeCount && editor.value?.contains(sel.anchorNode)) saved = sel.getRangeAt(0).cloneRange()
}

function restore() {
  if (!saved || !editor.value) return
  const sel = window.getSelection()
  sel?.removeAllRanges()
  sel?.addRange(saved)
}

function emitHtml() {
  const html = sanitize(editor.value?.innerHTML || '')
  emit('update:modelValue', html === '<p><br></p>' || html === '<br>' ? '' : html)
}

function focusEditor() {
  editor.value?.focus()
  restore()
}

function cmd(command: string, value?: string) {
  focusEditor()
  document.execCommand(command, false, value)
  emitHtml()
  menu.value = ''
}

function setBlock(value: string) {
  block.value = value
  cmd('formatBlock', `<${value}>`)
}

function setFont(value: string) {
  font.value = value
  if (value === '默认字体') cmd('fontName', 'inherit')
  else cmd('fontName', value)
}

function setSize(value: string) {
  size.value = value
  focusEditor()
  document.execCommand('fontSize', false, '7')
  editor.value?.querySelectorAll('font[size="7"]').forEach((node) => {
    const span = document.createElement('span')
    span.style.fontSize = `${value}px`
    span.innerHTML = node.innerHTML
    node.replaceWith(span)
  })
  emitHtml()
}

function applyColor(color: string, highlight = false) {
  if (highlight) cmd('hiliteColor', color === 'transparent' ? 'transparent' : color)
  else cmd('foreColor', color)
}

function insertLink() {
  const href = window.prompt('链接地址', 'https://')
  if (!href) return
  cmd('createLink', href)
}

function insertRule() {
  cmd('insertHTML', '<hr>')
}

function insertTask() {
  cmd('insertHTML', '<p class="task"><input type="checkbox" contenteditable="false"> 待办</p>')
}

function pickImage() {
  remember()
  menu.value = ''
  emit('pick-image')
}

function insertHtml(html: string) {
  const root = editor.value
  if (!root) return
  root.focus()
  restore()
  if (!root.textContent?.replace(/\u00a0/g, '').trim()) root.innerHTML = html
  else document.execCommand('insertHTML', false, html)
  emitHtml()
}

function startPaint() {
  const sel = window.getSelection()
  const node = sel?.anchorNode instanceof Element ? sel.anchorNode : sel?.anchorNode?.parentElement
  if (!node) return
  const style = getComputedStyle(node)
  copiedStyle = `font-weight:${style.fontWeight};font-style:${style.fontStyle};text-decoration:${style.textDecorationLine};color:${style.color};background:${style.backgroundColor};font-size:${style.fontSize}`
  painting.value = true
  menu.value = ''
}

function onMouseUp() {
  remember()
  if (!painting.value) return
  const sel = window.getSelection()
  painting.value = false
  if (!sel || sel.isCollapsed) return
  const text = sel.toString()
  document.execCommand('insertHTML', false, `<span style="${copiedStyle}">${text.replace(/&/g, '&amp;').replace(/</g, '&lt;')}</span>`)
  emitHtml()
}

function textToHtml(source: string) {
  const escape = (value: string) => value.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
  const parts: string[] = []
  let list: string[] = []
  const flush = () => {
    if (!list.length) return
    parts.push(`<ul>${list.map((item) => `<li>${item}</li>`).join('')}</ul>`)
    list = []
  }
  for (const raw of source.split('\n')) {
    const line = escape(raw.trim()).replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>')
    if (!line) {
      flush()
      continue
    }
    const item = line.match(/^[-*] (.+)/)
    if (item) {
      list.push(item[1])
      continue
    }
    flush()
    const heading = line.match(/^(#{1,3}) (.+)/)
    if (heading) parts.push(`<h${heading[1].length}>${heading[2]}</h${heading[1].length}>`)
    else parts.push(`<p>${line}</p>`)
  }
  flush()
  return parts.join('') || '<p><br></p>'
}

function onPaste(event: ClipboardEvent) {
  const file = Array.from(event.clipboardData?.files || []).find((item) => item.type.startsWith('image/'))
  if (!file) return
  event.preventDefault()
  remember()
  emit('paste-image', file)
}

function keepSelection(event: MouseEvent) {
  const target = event.target as HTMLElement
  if (target.closest('select, textarea, .pop')) return
  event.preventDefault()
}

function closeMenu(event: MouseEvent) {
  const target = event.target as HTMLElement
  if (target.closest('.bar, .pop')) return
  menu.value = ''
}

function toggle(name: 'insert' | 'more' | 'color' | 'mark') {
  remember()
  menu.value = menu.value === name ? '' : name
}

function loadNote() {
  const root = editor.value
  if (!root) return
  root.innerHTML = toEditorHtml(props.modelValue)
}

watch(() => props.noteId, () => {
  loadNote()
})

onMounted(loadNote)

function insertMarkdown(source: string) {
  insertHtml(textToHtml(source))
}

defineExpose({ insertHtml, insertMarkdown })
</script>

<template>
  <div class="rich" @mousedown="closeMenu">
    <div class="bar" @mousedown="keepSelection">
      <button type="button" class="icon" title="撤销" @click="cmd('undo')"><NIcon :size="15"><ArrowUndoOutline /></NIcon></button>
      <button type="button" class="icon" title="重做" @click="cmd('redo')"><NIcon :size="15"><ArrowRedoOutline /></NIcon></button>
      <i />
      <button type="button" class="icon" title="格式刷" :class="{ on: painting }" @click="startPaint"><NIcon :size="15"><BrushOutline /></NIcon></button>
      <button type="button" class="icon" title="清除格式" @click="cmd('removeFormat')"><NIcon :size="15"><ColorWandOutline /></NIcon></button>
      <i />
      <button type="button" @click.stop="toggle('insert')">插入</button>
      <select :value="block" @change="setBlock(($event.target as HTMLSelectElement).value)">
        <option value="p">正文</option>
        <option value="h1">标题 1</option>
        <option value="h2">标题 2</option>
        <option value="h3">标题 3</option>
      </select>
      <select :value="font" @change="setFont(($event.target as HTMLSelectElement).value)">
        <option v-for="item in fonts" :key="item">{{ item }}</option>
      </select>
      <select :value="size" @change="setSize(($event.target as HTMLSelectElement).value)">
        <option v-for="item in sizes" :key="item" :value="item">{{ item }}</option>
      </select>
      <i />
      <button type="button" class="icon b" title="加粗" @click="cmd('bold')">B</button>
      <button type="button" class="icon i" title="斜体" @click="cmd('italic')">I</button>
      <button type="button" class="icon u" title="下划线" @click="cmd('underline')">U</button>
      <button type="button" class="icon s" title="删除线" @click="cmd('strikeThrough')">S</button>
      <button type="button" class="icon color" title="文字颜色" @click.stop="toggle('color')">A</button>
      <button type="button" class="icon" title="高亮" @click.stop="toggle('mark')">
        <NIcon :size="15"><ColorWandOutline /></NIcon>
      </button>
      <i />
      <button type="button" class="icon" title="待办" @click="insertTask"><NIcon :size="15"><CheckboxOutline /></NIcon></button>
      <button type="button" class="icon" title="无序列表" @click="cmd('insertUnorderedList')"><NIcon :size="15"><ListOutline /></NIcon></button>
      <button type="button" class="icon" title="有序列表" @click="cmd('insertOrderedList')"><NIcon :size="15"><ReorderFourOutline /></NIcon></button>
      <button type="button" title="更多" @click.stop="toggle('more')"><NIcon :size="15"><EllipsisHorizontalOutline /></NIcon> 更多</button>

      <div v-if="menu === 'insert'" class="pop" @mousedown.stop>
        <button type="button" @click="pickImage"><NIcon :size="14"><ImageOutline /></NIcon> 图片</button>
        <button type="button" @click="insertLink"><NIcon :size="14"><LinkOutline /></NIcon> 链接</button>
        <button type="button" @click="insertRule"><NIcon :size="14"><TextOutline /></NIcon> 分割线</button>
      </div>
      <div v-if="menu === 'color'" class="pop colors" @mousedown.stop>
        <button v-for="color in ink" :key="color" type="button" :style="{ background: color }" @click="applyColor(color)" />
      </div>
      <div v-if="menu === 'mark'" class="pop colors" @mousedown.stop>
        <button v-for="color in marks" :key="color" type="button" :style="{ background: color === 'transparent' ? '#fff' : color }" @click="applyColor(color, true)" />
      </div>
      <div v-if="menu === 'more'" class="pop more" @mousedown.stop>
        <button type="button" @click="cmd('justifyLeft')">左对齐</button>
        <button type="button" @click="cmd('justifyCenter')">居中</button>
        <button type="button" @click="cmd('justifyRight')">右对齐</button>
        <button type="button" @click="cmd('formatBlock', '<blockquote>')">引用</button>
        <button type="button" @click="cmd('removeFormat')">清除格式</button>
      </div>
    </div>
    <div
      ref="editor"
      class="page"
      contenteditable="true"
      spellcheck="true"
      :class="{ painting }"
      @input="emitHtml"
      @change="emitHtml"
      @mouseup="onMouseUp"
      @keyup="remember"
      @paste="onPaste"
    />
  </div>
</template>

<style scoped>
.rich {
  position: relative;
  flex: 1;
  width: 100%;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.bar {
  position: relative;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 2px;
  box-sizing: border-box;
  width: auto;
  min-width: 0;
  margin: 0 18px;
  padding: 6px 0;
  border-top: 1px solid var(--xb-border-soft);
  border-bottom: 1px solid var(--xb-border-soft);
}

.bar > button,
.bar select {
  height: 28px;
  flex: none;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--xb-text);
  font-size: 13px;
  cursor: pointer;
}

.bar > button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 4px;
  padding: 0 8px;
  color: var(--xb-text-secondary);
}

.bar > button.icon {
  width: 28px;
  padding: 0;
}

.bar select {
  appearance: none;
  max-width: 132px;
  padding: 0 26px 0 8px;
  color: var(--xb-text);
  background-color: transparent;
  background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='10' height='10' viewBox='0 0 10 10'%3E%3Cpath fill='none' stroke='%23888' stroke-width='1.4' d='M2 3.5 5 6.5 8 3.5'/%3E%3C/svg%3E");
  background-repeat: no-repeat;
  background-position: right 8px center;
}

.bar > button:hover,
.bar > button.on {
  background: var(--xb-primary-soft);
  color: var(--xb-text);
}

.bar select:hover {
  background-color: var(--xb-primary-soft);
  color: var(--xb-text);
}

.bar i {
  width: 1px;
  height: 16px;
  margin: 0 4px;
  background: var(--xb-border);
}

.b { font-weight: 700; }
.i { font-style: italic; }
.u { text-decoration: underline; }
.s { text-decoration: line-through; }
.color { color: #e11d48; font-weight: 700; }

.pop {
  position: absolute;
  top: 40px;
  z-index: 5;
  display: flex;
  flex-direction: column;
  min-width: 140px;
  padding: 6px;
  border: 1px solid var(--xb-border);
  border-radius: 10px;
  background: var(--xb-bg);
  box-shadow: 0 10px 30px rgba(0, 0, 0, 0.12);
}

.pop button {
  display: flex;
  align-items: center;
  gap: 6px;
  height: 30px;
  padding: 0 8px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--xb-text);
  font-size: 13px;
  text-align: left;
  cursor: pointer;
}

.pop button:hover { background: var(--xb-primary-soft); }

.colors {
  flex-direction: row;
  gap: 6px;
  min-width: 0;
}

.colors button {
  width: 22px;
  height: 22px;
  padding: 0;
  border: 1px solid var(--xb-border);
  border-radius: 50%;
}

.more { right: 0; }

.page {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 18px 22px 40px;
  outline: none;
  color: var(--xb-text);
  font-size: 14px;
  line-height: 1.75;
}

.page.painting { cursor: copy; }

.page :deep(h1),
.page :deep(h2),
.page :deep(h3) { margin: 0.6em 0 0.3em; line-height: 1.3; }
.page :deep(p) { margin: 0 0 0.6em; }
.page :deep(ul),
.page :deep(ol) { margin: 0 0 0.6em; padding-left: 1.3em; }
.page :deep(blockquote) {
  margin: 0 0 0.6em;
  padding-left: 12px;
  border-left: 3px solid var(--xb-border);
  color: var(--xb-text-secondary);
}
.page :deep(img) { max-width: 100%; border-radius: 8px; }
.page :deep(a) { color: #2563eb; }
.page :deep(code) {
  padding: 1px 4px;
  border-radius: 4px;
  background: var(--xb-primary-soft);
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
}
.page :deep(.task) { display: flex; align-items: flex-start; gap: 8px; }
.page :deep(.task input) { margin-top: 6px; }
</style>
