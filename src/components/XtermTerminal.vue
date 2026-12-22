<script setup lang="ts">
import { computed, nextTick, onActivated, onDeactivated, onMounted, onUnmounted, reactive, ref, watch, type VNode } from 'vue'
import { Terminal, type ILink } from '@xterm/xterm'
import { FitAddon } from '@xterm/addon-fit'
import '@xterm/xterm/css/xterm.css'
import { CloseOutline, ContractOutline, CopyOutline, ExpandOutline, CodeSlashOutline, SettingsOutline } from '@vicons/ionicons5'
import {
  NButton,
  NColorPicker,
  NIcon,
  NInput,
  NInputNumber,
  NModal,
  NRadioButton,
  NRadioGroup,
  NSelect,
  NSlider,
  NSwitch,
  NTooltip,
  useMessage,
  type DropdownOption,
} from 'naive-ui'
import MatrixRain from './MatrixRain.vue'
import { ftpResize, ftpWrite } from '@/api'
import { menuIcon } from '@/components/icons/lucideIcons'

const PREFS_KEY = 'xb-term-prefs-v1'
const FONT_OPTIONS = [
  { label: 'Cascadia Code', value: "'Cascadia Code', Consolas, monospace" },
  { label: 'Fira Code', value: "'Fira Code', Consolas, monospace" },
  { label: 'JetBrains Mono', value: "'JetBrains Mono', Consolas, monospace" },
  { label: 'Consolas', value: 'Consolas, monospace' },
  { label: 'Courier New', value: "'Courier New', monospace" },
]

type TermPrefs = {
  fontFamily: string
  fontSize: number
  foreground: string
  background: string
  cursor: string
  bgImage: string
  overlay: number
  cursorBlink: boolean
  cursorStyle: 'block' | 'bar' | 'underline'
  scrollback: number
  matrix: boolean
}

function defaultPrefs(): TermPrefs {
  return {
    fontFamily: "'Cascadia Code', Consolas, monospace",
    fontSize: 13,
    foreground: '#33ff66',
    background: '#0a120a',
    cursor: '#33ff66',
    bgImage: '',
    overlay: 0.55,
    cursorBlink: true,
    cursorStyle: 'block',
    scrollback: 5000,
    matrix: true,
  }
}

function loadPrefs(): TermPrefs {
  try {
    const raw = JSON.parse(localStorage.getItem(PREFS_KEY) || '{}')
    const prefs = { ...defaultPrefs(), ...raw }
    const known = FONT_OPTIONS.find(
      (opt) => opt.value === prefs.fontFamily || prefs.fontFamily.includes(opt.label),
    )
    if (known) prefs.fontFamily = known.value
    return prefs
  } catch {
    return defaultPrefs()
  }
}

const URL_RE = /https?:\/\/[^\s"'<>\\]+/gi

const props = withDefaults(
  defineProps<{
    sessionId?: string | null
    matrix?: boolean
    closable?: boolean
  }>(),
  { matrix: true, sessionId: null, closable: false },
)

const emit = defineEmits<{
  reconnect: []
  disconnect: []
  splitVertical: []
  splitHorizontal: []
  newTerminal: []
  close: []
}>()

const message = useMessage()
const containerRef = ref<HTMLElement | null>(null)
const termRef = ref<HTMLElement | null>(null)
const isFullscreen = ref(false)
const showSettings = ref(false)
const showCmdBox = ref(false)
const cmdText = ref('')
const findOpen = ref(false)
const findQuery = ref('')
const findIndex = ref(0)
const ctxMenu = ref({ show: false, x: 0, y: 0 })
const hasSelection = ref(false)
const findInputRef = ref<HTMLInputElement | null>(null)
const HINTS = [
  '右键打开操作菜单',
  '复制 Ctrl+Shift+C · 粘贴 Ctrl+Shift+V',
  'Ctrl + 滚轮缩放字号',
  'Ctrl / ⌘ 点击打开链接',
  '新终端窗口 Ctrl+Shift+N',
  '垂直分屏 Ctrl+Shift+= · 水平分屏 Ctrl+Shift+-',
  '搜索输出 Ctrl+F',
  '选中文本后右键可粘贴选中内容',
  '右键可重新连接、清屏、断开',
  '右键「唤起输入框」可单独发一行命令',
  '分屏后点右上角叉关闭当前窗格',
  '顶部齿轮可改字体、配色和背景图',
]
const hintIndex = ref(0)
const hintDir = ref<'up' | 'down'>('up')
const hintPaused = ref(false)
let hintTimer: number | null = null
const currentHint = computed(() => HINTS[hintIndex.value] || HINTS[0])
const prefs = reactive(loadPrefs())
const showMatrix = ref(prefs.matrix && props.matrix)

let term: Terminal | null = null
let fitAddon: FitAddon | null = null
let fsListener: (() => void) | null = null
let wheelEl: HTMLElement | null = null
let pasteEl: HTMLTextAreaElement | null = null
let ctxEl: HTMLElement | null = null
let resizeObs: ResizeObserver | null = null
let rendererAlpha = false
let lastPasteAt = 0

function dumpTermText() {
  if (!term) return ''
  const buffer = term.buffer.active
  const lines: string[] = []
  for (let i = 0; i < buffer.length; i += 1) {
    lines.push(buffer.getLine(i)?.translateToString(true) ?? '')
  }
  return lines.join('\r\n').replace(/(\r\n)+$/, '')
}

function persistPrefs() {
  try {
    localStorage.setItem(PREFS_KEY, JSON.stringify({ ...prefs, matrix: showMatrix.value }))
  } catch {
    message.warning('终端背景图过大，无法持久化到本地存储，建议选择小于 2MB 的图片')
  }
}

function applyPrefs() {
  persistPrefs()
  const image = Boolean(prefs.bgImage)
  const matrix = showMatrix.value
  const clearBg = matrix || image
  if (clearBg && term && !rendererAlpha) {
    remountTerm()
    return
  }
  if (!term) return
  term.options.fontFamily = prefs.fontFamily
  term.options.fontSize = prefs.fontSize
  term.options.cursorBlink = prefs.cursorBlink
  term.options.cursorStyle = prefs.cursorStyle
  term.options.scrollback = prefs.scrollback
  term.options.allowTransparency = true
  term.options.theme = {
    ...term.options.theme,
    background: clearBg ? '#00000000' : prefs.background,
    foreground: prefs.foreground,
    cursor: prefs.cursor,
    cursorAccent: clearBg ? '#00000000' : prefs.background,
    selectionBackground: `${prefs.foreground}48`,
    green: prefs.foreground,
    brightGreen: prefs.foreground,
  }
  term.refresh(0, Math.max(0, term.rows - 1))
  fit()
}

function fit() {
  const el = termRef.value
  if (!el || el.clientWidth < 40 || el.clientHeight < 24) return
  requestAnimationFrame(() => {
    if (!termRef.value || termRef.value.clientWidth < 40) return
    fitAddon?.fit()
    syncSize()
  })
}

function bindTermResize() {
  resizeObs?.disconnect()
  const el = termRef.value
  if (!el || typeof ResizeObserver === 'undefined') return
  resizeObs = new ResizeObserver(() => fit())
  resizeObs.observe(el)
}

let lastSize = ''
function syncSize() {
  if (!term || !props.sessionId) return
  const size = [props.sessionId, term.cols, term.rows].join(':')
  if (size === lastSize) return
  lastSize = size
  ftpResize(props.sessionId, term.cols, term.rows).catch(() => {
    if (lastSize === size) lastSize = ''
  })
}

function toggleFullscreen() {
  const el = containerRef.value
  if (!el) return
  if (document.fullscreenElement) document.exitFullscreen()
  else el.requestFullscreen()
}

function applyMatrixVisual() {
  applyPrefs()
}

function onTermWheel(event: WheelEvent) {
  if (!event.ctrlKey && !event.metaKey) return
  event.preventDefault()
  const next = Math.min(32, Math.max(10, prefs.fontSize + (event.deltaY < 0 ? 1 : -1)))
  if (next === prefs.fontSize) return
  prefs.fontSize = next
  applyPrefs()
}

function pickBgImage() {
  const input = document.createElement('input')
  input.type = 'file'
  input.accept = 'image/*'
  input.onchange = () => {
    const file = input.files?.[0]
    if (!file) return
    if (file.size > 2.5 * 1024 * 1024) {
      message.warning('背景图超过 2.5MB，请压缩后再选择')
      return
    }
    const reader = new FileReader()
    reader.onload = () => {
      prefs.bgImage = String(reader.result || '')
      showMatrix.value = false
      remountTerm()
    }
    reader.readAsDataURL(file)
  }
  input.click()
}

function clearBgImage() {
  prefs.bgImage = ''
  applyPrefs()
}

function resetPrefs() {
  Object.assign(prefs, defaultPrefs())
  showMatrix.value = prefs.matrix
  applyPrefs()
}

function cleanUrl(raw: string) {
  return raw.replace(/[),.;:\]}>]+$/g, '')
}

async function openExternal(url: string) {
  try {
    const { open } = await import('@tauri-apps/plugin-shell')
    await open(url)
  } catch {
    window.open(url, '_blank', 'noopener')
  }
}

function collapseDuplicatedText(text: string) {
  const value = text.replace(/\r\n/g, '\n')
  const trimmed = value.trim()
  const half = Math.floor(trimmed.length / 2)
  if (half >= 8 && trimmed.slice(0, half) === trimmed.slice(half)) {
    return trimmed.slice(0, half)
  }
  return value
}

async function copySelection() {
  const text = collapseDuplicatedText(term?.getSelection()?.trim() || '')
  if (!text) return false
  try {
    await navigator.clipboard.writeText(text)
    return true
  } catch {
    return false
  }
}

function pasteSelection() {
  const text = collapseDuplicatedText(term?.getSelection() || '')
  if (text) pasteOnce(text)
}

function clearScreen() {
  term?.reset()
  term?.clear()
}

function openFind() {
  findOpen.value = true
  void nextTick(() => findInputRef.value?.focus())
}

function findNext() {
  const q = findQuery.value.trim()
  if (!q || !term) return
  const buffer = term.buffer.active
  const needle = q.toLowerCase()
  const total = buffer.length
  if (!total) {
    message.info('未找到')
    return
  }
  for (let i = 0; i < total; i += 1) {
    const row = (findIndex.value + i) % total
    const line = buffer.getLine(row)?.translateToString(true) ?? ''
    const col = line.toLowerCase().indexOf(needle)
    if (col >= 0) {
      findIndex.value = row + 1
      term.scrollToLine(row)
      try {
        term.select(col, row, q.length)
      } catch {
        /* ignore */
      }
      return
    }
  }
  message.info('未找到')
}

function sendCommand() {
  const line = cmdText.value
  if (!line) {
    showCmdBox.value = false
    return
  }
  if (!props.sessionId) {
    message.warning('当前没有活动会话')
    return
  }
  ftpWrite(props.sessionId, `${line}\r`).catch(() => {})
  cmdText.value = ''
  showCmdBox.value = false
  term?.focus()
}

function closeCtxMenu() {
  ctxMenu.value.show = false
}

function asMenuNode(fn: unknown) {
  if (typeof fn !== 'function') return null
  return { render: () => (fn as () => VNode)() }
}

const ctxMenuOptions = computed<DropdownOption[]>(() => {
  const connected = Boolean(props.sessionId)
  const selected = hasSelection.value
  return [
    { label: '复制', key: 'copy', icon: menuIcon('copy'), disabled: !selected },
    { label: '粘贴', key: 'paste', icon: menuIcon('clipboard'), disabled: !connected },
    { label: '粘贴选中文本', key: 'paste-sel', icon: menuIcon('clipboard-paste'), disabled: !connected || !selected },
    { label: '搜索', key: 'search', icon: menuIcon('search') },
    { type: 'divider', key: 'd-1' },
    { label: '新终端窗口', key: 'new-term', icon: menuIcon('square-plus'), disabled: !connected },
    { label: '重新连接', key: 'reconnect', icon: menuIcon('refresh-cw'), disabled: !connected },
    { label: '清屏', key: 'clear', icon: menuIcon('eraser') },
    { label: '断开连接', key: 'disconnect', icon: menuIcon('unplug'), disabled: !connected },
    { type: 'divider', key: 'd-2' },
    { label: '唤起输入框', key: 'input', icon: menuIcon('keyboard'), disabled: !connected },
    { label: '垂直分屏', key: 'split-v', icon: menuIcon('columns-2'), disabled: !connected },
    { label: '水平分屏', key: 'split-h', icon: menuIcon('rows-2'), disabled: !connected },
    { type: 'divider', key: 'd-3' },
    { label: '终端设置', key: 'settings', icon: menuIcon('settings-2') },
  ]
})

function pickCtxItem(opt: DropdownOption) {
  if (opt.disabled || opt.type === 'divider' || !opt.key) return
  closeCtxMenu()
  switch (String(opt.key)) {
    case 'copy':
      void copySelection()
      break
    case 'paste':
      void pasteClipboard()
      break
    case 'paste-sel':
      pasteSelection()
      break
    case 'search':
      openFind()
      break
    case 'new-term':
      emit('newTerminal')
      break
    case 'reconnect':
      emit('reconnect')
      break
    case 'clear':
      clearScreen()
      break
    case 'disconnect':
      emit('disconnect')
      break
    case 'input':
      showCmdBox.value = true
      break
    case 'split-v':
      emit('splitVertical')
      break
    case 'split-h':
      emit('splitHorizontal')
      break
    case 'settings':
      showSettings.value = true
      break
    default:
      break
  }
}

function onTermContext(event: MouseEvent) {
  event.preventDefault()
  event.stopPropagation()
  hasSelection.value = Boolean(term?.hasSelection())
  const x = Math.max(8, Math.min(event.clientX, window.innerWidth - 220))
  const y = Math.max(8, Math.min(event.clientY, window.innerHeight - 320))
  ctxMenu.value = { show: true, x, y }
}

function pasteOnce(text: string) {
  const now = Date.now()
  if (!text || now - lastPasteAt < 400) return
  lastPasteAt = now
  term?.paste(collapseDuplicatedText(text))
}

async function pasteClipboard() {
  try {
    const text = await navigator.clipboard.readText()
    if (text) pasteOnce(text)
  } catch {
    /* ignore */
  }
}

function onTermPaste(event: ClipboardEvent) {
  event.preventDefault()
  event.stopImmediatePropagation()
  const text = event.clipboardData?.getData('text') || ''
  if (text) pasteOnce(text)
  else void pasteClipboard()
}

function registerUrlLinks(instance: Terminal) {
  instance.registerLinkProvider({
    provideLinks(y, callback) {
      const line = instance.buffer.active.getLine(y - 1)
      if (!line) {
        callback(undefined)
        return
      }
      let text = ''
      for (let x = 0; x < instance.cols; x += 1) {
        text += line.getCell(x)?.getChars() || ' '
      }
      const links: ILink[] = []
      URL_RE.lastIndex = 0
      for (const match of text.matchAll(URL_RE)) {
        const raw = match[0]
        const href = cleanUrl(raw)
        const start = (match.index ?? 0) + 1
        const end = start + href.length - 1
        links.push({
          range: {
            start: { x: start, y },
            end: { x: end, y },
          },
          text: href,
          decorations: { pointerCursor: true, underline: true },
          activate(event) {
            if (event.ctrlKey || event.metaKey) void openExternal(href)
          },
        })
      }
      callback(links.length ? links : undefined)
    },
  })
}

watch(showMatrix, () => {
  applyMatrixVisual()
})

watch(findQuery, () => {
  findIndex.value = 0
})

const handleFullscreenChange = () => {
  isFullscreen.value = document.fullscreenElement === containerRef.value
  fit()
}

function destroyTerm() {
  resizeObs?.disconnect()
  resizeObs = null
  wheelEl?.removeEventListener('wheel', onTermWheel)
  wheelEl = null
  pasteEl?.removeEventListener('paste', onTermPaste, true)
  pasteEl = null
  ctxEl?.removeEventListener('contextmenu', onTermContext)
  ctxEl = null
  term?.dispose()
  term = null
  fitAddon = null
  rendererAlpha = false
}

function createTerm(restore = '') {
  if (!termRef.value) return
  const clearBg = showMatrix.value || Boolean(prefs.bgImage)
  rendererAlpha = true
  term = new Terminal({
    cursorBlink: prefs.cursorBlink,
    cursorStyle: prefs.cursorStyle,
    fontSize: prefs.fontSize,
    lineHeight: 1.25,
    fontFamily: prefs.fontFamily,
    scrollback: prefs.scrollback,
    convertEol: false,
    rightClickSelectsWord: false,
    allowProposedApi: true,
    allowTransparency: true,
    theme: {
      background: clearBg ? '#00000000' : prefs.background,
      foreground: prefs.foreground,
      cursor: prefs.cursor,
      cursorAccent: clearBg ? '#00000000' : prefs.background,
      selectionBackground: `${prefs.foreground}48`,
      black: '#0a120a',
      brightBlack: '#1a3a1a',
      green: prefs.foreground,
      brightGreen: prefs.foreground,
    },
  })
  fitAddon = new FitAddon()
  term.loadAddon(fitAddon)
  term.open(termRef.value)
  registerUrlLinks(term)
  wheelEl = term.element ?? null
  wheelEl?.addEventListener('wheel', onTermWheel, { passive: false })
  pasteEl = term.textarea ?? term.element?.querySelector('textarea') ?? null
  pasteEl?.addEventListener('paste', onTermPaste, true)
  ctxEl = term.element ?? null
  ctxEl?.addEventListener('contextmenu', onTermContext)
  bindTermResize()

  term.attachCustomKeyEventHandler((event) => {
    const key = event.key.toLowerCase()
    const mod = event.metaKey || event.ctrlKey
    const copyCombo = mod && key === 'c' && (event.shiftKey || Boolean(term?.hasSelection()))
    const pasteCombo = mod && key === 'v'
    const findCombo = mod && (key === 'f' || (event.shiftKey && key === 'f'))
    if (copyCombo) {
      if (event.type === 'keydown' && !event.repeat) void copySelection()
      return false
    }
    if (pasteCombo) {
      if (event.type === 'keydown' && !event.repeat) {
        window.setTimeout(() => {
          if (Date.now() - lastPasteAt > 80) void pasteClipboard()
        }, 40)
      }
      return false
    }
    if (findCombo) {
      if (event.type === 'keydown' && !event.repeat) openFind()
      return false
    }
    if (mod && event.shiftKey && (key === '=' || key === '+')) {
      if (event.type === 'keydown' && !event.repeat) emit('splitVertical')
      return false
    }
    if (mod && event.shiftKey && key === '_') {
      if (event.type === 'keydown' && !event.repeat) emit('splitHorizontal')
      return false
    }
    if (mod && event.shiftKey && key === '-') {
      if (event.type === 'keydown' && !event.repeat) emit('splitHorizontal')
      return false
    }
    if (mod && event.shiftKey && key === 'n') {
      if (event.type === 'keydown' && !event.repeat) emit('newTerminal')
      return false
    }
    return true
  })

  term.onData((data) => {
    if (!props.sessionId) return
    ftpWrite(props.sessionId, data).catch(() => {})
  })
  term.onResize(syncSize)

  if (restore) term.write(restore)
  persistPrefs()
  fit()
}

function remountTerm() {
  const restore = dumpTermText()
  destroyTerm()
  createTerm(restore)
}

function stepHint(delta: number) {
  hintDir.value = delta >= 0 ? 'up' : 'down'
  hintIndex.value = (hintIndex.value + delta + HINTS.length) % HINTS.length
}

function startHintLoop() {
  stopHintLoop()
  hintTimer = window.setInterval(() => {
    if (!hintPaused.value) stepHint(1)
  }, 3800)
}

function stopHintLoop() {
  if (hintTimer != null) {
    window.clearInterval(hintTimer)
    hintTimer = null
  }
}

function onHintWheel(event: WheelEvent) {
  event.preventDefault()
  event.stopPropagation()
  stepHint(event.deltaY > 0 ? 1 : -1)
  startHintLoop()
}

onMounted(() => {
  createTerm()
  fsListener = handleFullscreenChange
  document.addEventListener('fullscreenchange', fsListener)
  window.addEventListener('resize', fit)
  startHintLoop()
})

onActivated(() => {
  startHintLoop()
})

onDeactivated(() => {
  stopHintLoop()
})

onUnmounted(() => {
  window.removeEventListener('resize', fit)
  if (fsListener) document.removeEventListener('fullscreenchange', fsListener)
  stopHintLoop()
  destroyTerm()
})

defineExpose({
  writeRaw: (text: string) => {
    term?.write(text)
  },
  loadBuffer: (text: string) => {
    if (!term) return
    term.reset()
    if (text) term.write(text)
    fit()
  },
  clearScreen: () => term?.reset(),
  copySelection,
  getBufferText: () => {
    if (!term) return ''
    const buffer = term.buffer.active
    const lines: string[] = []
    for (let i = 0; i < buffer.length; i += 1) {
      lines.push(buffer.getLine(i)?.translateToString(true) ?? '')
    }
    return lines.join('\n')
  },
  fit,
})
</script>

<template>
  <div
    ref="containerRef"
    class="term-container"
    :class="{ fullscreen: isFullscreen }"
    :style="{
      '--term-bg': prefs.background,
      '--term-fg': prefs.foreground,
      '--term-overlay': String(prefs.overlay),
    }"
  >
    <div class="term-topbar">
      <span class="term-badge">❯_ &nbsp;TERMINAL</span>
      <div
        class="term-hint"
        title="滚轮或点击切换提示"
        @mouseenter="hintPaused = true"
        @mouseleave="hintPaused = false"
        @wheel.prevent="onHintWheel"
        @click="stepHint(1); startHintLoop()"
      >
        <Transition :name="hintDir === 'up' ? 'hint-up' : 'hint-down'">
          <span :key="hintIndex" class="term-hint-text">{{ currentHint }}</span>
        </Transition>
      </div>
      <div class="term-actions">
        <NTooltip trigger="hover">
          <template #trigger>
            <NButton quaternary circle size="tiny" class="fs-btn" @click="showSettings = true">
              <template #icon>
                <NIcon><SettingsOutline /></NIcon>
              </template>
            </NButton>
          </template>
          终端设置
        </NTooltip>
        <NTooltip trigger="hover">
          <template #trigger>
            <NButton quaternary circle size="tiny" class="fs-btn" @click="copySelection">
              <template #icon>
                <NIcon><CopyOutline /></NIcon>
              </template>
            </NButton>
          </template>
          复制选中内容
        </NTooltip>
        <NTooltip trigger="hover">
          <template #trigger>
            <NButton
              quaternary
              circle
              size="tiny"
              class="fs-btn"
              :class="{ active: showMatrix }"
              @click="showMatrix = !showMatrix"
            >
              <template #icon>
                <NIcon>
                  <CodeSlashOutline />
                </NIcon>
              </template>
            </NButton>
          </template>
          {{ showMatrix ? '隐藏代码雨' : '显示代码雨' }}
        </NTooltip>
        <NTooltip trigger="hover">
          <template #trigger>
            <NButton quaternary circle size="tiny" class="fs-btn" @click="toggleFullscreen">
              <template #icon>
                <NIcon>
                  <ExpandOutline v-if="!isFullscreen" />
                  <ContractOutline v-else />
                </NIcon>
              </template>
            </NButton>
          </template>
          {{ isFullscreen ? '退出全屏' : '全屏' }}
        </NTooltip>
        <NTooltip v-if="closable" trigger="hover">
          <template #trigger>
            <NButton quaternary circle size="tiny" class="fs-btn close-btn" @click="emit('close')">
              <template #icon>
                <NIcon><CloseOutline /></NIcon>
              </template>
            </NButton>
          </template>
          关闭此终端
        </NTooltip>
      </div>
    </div>
    <div
      class="term-body"
      :class="{ 'matrix-on': showMatrix, 'has-image': Boolean(prefs.bgImage) && !showMatrix }"
      :style="
        prefs.bgImage && !showMatrix
          ? {
              backgroundImage: `url('${prefs.bgImage}')`,
              backgroundSize: 'cover',
              backgroundPosition: 'center',
            }
          : undefined
      "
    >
      <div v-if="showMatrix" class="matrix-bg">
        <MatrixRain />
      </div>
      <div v-if="!showMatrix" class="term-scrim" />
      <div v-if="findOpen" class="term-find">
        <input
          ref="findInputRef"
          v-model="findQuery"
          class="term-find-input"
          placeholder="搜索终端输出"
          @keydown.enter.prevent="findNext"
          @keydown.escape.prevent="findOpen = false"
        />
        <button type="button" class="term-find-btn" @click="findNext">下一个</button>
        <button type="button" class="term-find-btn" @click="findOpen = false">关闭</button>
      </div>
      <div ref="termRef" class="xterm-wrap" :class="{ 'matrix-on': showMatrix || Boolean(prefs.bgImage) }" />
    </div>

    <NModal
      v-model:show="showSettings"
      preset="card"
      title="终端设置"
      class="term-settings-modal"
      :style="{ width: '500px' }"
      :bordered="false"
      :mask-closable="true"
      :segmented="{ content: 'soft', footer: 'soft' }"
    >
      <div class="term-settings">
        <div
          class="term-preview"
          :style="{
            color: prefs.foreground,
            backgroundColor: prefs.background,
            fontFamily: prefs.fontFamily,
            fontSize: `${prefs.fontSize}px`,
            backgroundImage: prefs.bgImage && !showMatrix ? `url(${prefs.bgImage})` : 'none',
          }"
        >
          <span class="pv-scrim" :style="{ opacity: prefs.bgImage && !showMatrix ? prefs.overlay : 0, background: prefs.background }" />
          <div class="pv-lines">
            <div><span class="pv-muted">Welcome to XBoard</span></div>
            <div>
              <span class="pv-prompt">root@host</span><span class="pv-muted">:</span><span class="pv-path">~</span><span class="pv-muted">$ </span>ls
              <span
                class="pv-cursor"
                :class="[prefs.cursorStyle, { blink: prefs.cursorBlink }]"
                :style="{ background: prefs.cursor, color: prefs.background }"
              />
            </div>
          </div>
        </div>

        <div class="set-grid">
          <label class="set-field">
            <span>字体</span>
            <NSelect
              size="small"
              :value="prefs.fontFamily"
              :options="FONT_OPTIONS"
              @update:value="(v) => { prefs.fontFamily = v; applyPrefs() }"
            />
          </label>
          <label class="set-field">
            <span>字号 {{ prefs.fontSize }}</span>
            <NSlider
              :value="prefs.fontSize"
              :min="10"
              :max="32"
              :step="1"
              :tooltip="false"
              @update:value="(v) => { prefs.fontSize = Number(v) || 13; applyPrefs() }"
            />
          </label>

          <label class="set-field">
            <span>文字颜色</span>
            <div class="color-chip">
              <NColorPicker
                :value="prefs.foreground"
                :show-alpha="false"
                :show-preview="false"
                size="small"
                @update:value="(v) => { prefs.foreground = v; applyPrefs() }"
              />
              <em>{{ prefs.foreground }}</em>
            </div>
          </label>
          <label class="set-field">
            <span>光标颜色</span>
            <div class="color-chip">
              <NColorPicker
                :value="prefs.cursor"
                :show-alpha="false"
                :show-preview="false"
                size="small"
                @update:value="(v) => { prefs.cursor = v; applyPrefs() }"
              />
              <em>{{ prefs.cursor }}</em>
            </div>
          </label>

          <label class="set-field">
            <span>背景颜色</span>
            <div class="color-chip">
              <NColorPicker
                :value="prefs.background"
                :show-alpha="false"
                :show-preview="false"
                size="small"
                @update:value="(v) => { prefs.background = v; applyPrefs() }"
              />
              <em>{{ prefs.background }}</em>
            </div>
          </label>
          <div class="set-field">
            <span>背景图片</span>
            <div class="bg-row">
              <div v-if="prefs.bgImage" class="bg-thumb" :style="{ backgroundImage: `url(${prefs.bgImage})` }" />
              <NButton size="tiny" secondary @click="pickBgImage">选择</NButton>
              <NButton size="tiny" quaternary :disabled="!prefs.bgImage" @click="clearBgImage">清除</NButton>
            </div>
          </div>

          <label v-if="prefs.bgImage" class="set-field span-2">
            <span>遮罩 {{ Math.round(prefs.overlay * 100) }}%</span>
            <NSlider
              :value="prefs.overlay"
              :min="0"
              :max="0.9"
              :step="0.05"
              :tooltip="false"
              @update:value="(v) => { prefs.overlay = Number(v); applyPrefs() }"
            />
          </label>

          <div class="set-field">
            <span>光标样式</span>
            <NRadioGroup
              size="small"
              :value="prefs.cursorStyle"
              @update:value="(v) => { prefs.cursorStyle = v; applyPrefs() }"
            >
              <NRadioButton value="block">方块</NRadioButton>
              <NRadioButton value="bar">竖线</NRadioButton>
              <NRadioButton value="underline">下划线</NRadioButton>
            </NRadioGroup>
          </div>
          <label class="set-field">
            <span>光标闪烁</span>
            <NSwitch size="small" :value="prefs.cursorBlink" @update:value="(v) => { prefs.cursorBlink = v; applyPrefs() }" />
          </label>

          <label class="set-field">
            <span>回滚行数</span>
            <NInputNumber
              size="small"
              :value="prefs.scrollback"
              :min="500"
              :max="20000"
              :step="500"
              :show-button="false"
              @update:value="(v) => { prefs.scrollback = Number(v) || 5000; applyPrefs() }"
            >
              <template #suffix>行</template>
            </NInputNumber>
          </label>
          <label class="set-field">
            <span>代码雨</span>
            <NSwitch size="small" v-model:value="showMatrix" />
          </label>
        </div>

        <p class="set-hint">Ctrl + 鼠标滚轮可缩放字号</p>
      </div>
      <template #footer>
        <div class="set-footer">
          <NButton size="small" quaternary @click="resetPrefs">恢复默认</NButton>
          <NButton size="small" type="primary" @click="showSettings = false">完成</NButton>
        </div>
      </template>
    </NModal>

    <NModal
      v-model:show="showCmdBox"
      preset="card"
      title="输入命令"
      :style="{ width: '420px' }"
      :bordered="false"
      :mask-closable="true"
    >
      <NInput
        v-model:value="cmdText"
        placeholder="输入后回车发送到终端"
        @keydown.enter.prevent="sendCommand"
      />
      <template #footer>
        <NButton size="small" @click="showCmdBox = false">取消</NButton>
        <NButton size="small" type="primary" @click="sendCommand">发送</NButton>
      </template>
    </NModal>

    <Teleport to="body">
      <div v-if="ctxMenu.show" class="xb-ctx-layer" @mousedown.self="closeCtxMenu" @contextmenu.self.prevent="closeCtxMenu">
        <div class="xb-ctx-menu" :style="{ left: `${ctxMenu.x}px`, top: `${ctxMenu.y}px` }" @mousedown.stop @contextmenu.prevent>
          <template v-for="(opt, index) in ctxMenuOptions" :key="String(opt.key ?? index)">
            <div v-if="opt.type === 'divider'" class="xb-ctx-sep" />
            <div
              v-else
              class="xb-ctx-item"
              :class="{ disabled: opt.disabled, danger: opt.key === 'disconnect' }"
              @click="pickCtxItem(opt)"
            >
              <component :is="asMenuNode(opt.icon)" v-if="typeof opt.icon === 'function'" />
              <span>{{ opt.label }}</span>
            </div>
          </template>
        </div>
      </div>
    </Teleport>
  </div>
</template>

<style scoped>
.term-container {
  position: relative;
  flex: 1 1 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  border-radius: 10px;
  overflow: hidden;
  background: var(--term-bg, #050805);
  border: 1px solid rgba(255, 255, 255, 0.16);
  box-shadow: 0 1px 4px rgba(15, 23, 42, 0.06);
}

.term-container.fullscreen {
  border-radius: 0;
  border: none;
}

.term-topbar {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 6px 10px;
  border-bottom: 1px solid rgba(255, 255, 255, 0.12);
  background: color-mix(in srgb, var(--term-bg, #0a120a) 88%, #000);
  flex-shrink: 0;
  z-index: 3;
}

.term-badge {
  white-space: nowrap;
  padding-right: 10px;
  border-right: 1px solid color-mix(in srgb, currentColor 22%, transparent);
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.12em;
  color: var(--term-fg, #33ff66);
}

.term-hint {
  position: relative;
  flex: 1;
  min-width: 0;
  height: 18px;
  overflow: hidden;
  cursor: pointer;
}

.term-hint-text {
  position: absolute;
  inset: 0;
  display: block;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 11px;
  line-height: 18px;
  color: rgba(51, 255, 102, 0.55);
}

.hint-up-enter-active,
.hint-up-leave-active,
.hint-down-enter-active,
.hint-down-leave-active {
  transition: transform 0.28s ease, opacity 0.28s ease;
}

.hint-up-enter-from {
  transform: translateY(12px);
  opacity: 0;
}
.hint-up-leave-to {
  transform: translateY(-12px);
  opacity: 0;
}
.hint-down-enter-from {
  transform: translateY(-12px);
  opacity: 0;
}
.hint-down-leave-to {
  transform: translateY(12px);
  opacity: 0;
}

.term-actions {
  display: flex;
  align-items: center;
  gap: 2px;
}

.fs-btn {
  color: var(--term-fg, #33ff66) !important;
  opacity: 0.72;
}

.fs-btn.active {
  opacity: 1;
  background: rgba(51, 255, 102, 0.12) !important;
}

.close-btn {
  opacity: 0.7;
}

.close-btn:hover {
  opacity: 1;
  color: #ff6b6b !important;
}

.term-body {
  position: relative;
  flex: 1 1 0;
  min-height: 0;
  overflow: hidden;
  background: var(--term-bg, #050805);
}

.term-body.has-image {
  background-color: transparent;
}

.matrix-bg {
  position: absolute;
  inset: 0;
  z-index: 0;
}

.term-scrim {
  position: absolute;
  inset: 0;
  z-index: 1;
  background: color-mix(in srgb, var(--term-bg, #080c0a) calc(var(--term-overlay, 0.55) * 100%), transparent);
  pointer-events: none;
}

.term-settings {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.term-preview {
  position: relative;
  overflow: hidden;
  border-radius: 8px;
  min-height: 72px;
  padding: 12px 14px;
  background-size: cover;
  background-position: center;
  border: 1px solid rgba(128, 128, 128, 0.18);
  font-variant-ligatures: none;
}

.pv-scrim {
  position: absolute;
  inset: 0;
  pointer-events: none;
}

.pv-lines {
  position: relative;
  z-index: 1;
  line-height: 1.45;
}

.pv-muted {
  opacity: 0.55;
}

.pv-prompt {
  font-weight: 600;
}

.pv-path {
  color: inherit;
  filter: brightness(1.15);
}

.pv-cursor {
  display: inline-block;
  vertical-align: text-bottom;
  margin-left: 1px;
}

.pv-cursor.block {
  width: 0.62em;
  height: 1em;
}

.pv-cursor.bar {
  width: 2px;
  height: 1em;
}

.pv-cursor.underline {
  width: 0.62em;
  height: 2px;
  margin-bottom: 1px;
}

.pv-cursor.blink {
  animation: pv-blink 1s step-end infinite;
}

@keyframes pv-blink {
  50% {
    opacity: 0;
  }
}

.set-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 12px 16px;
}

.set-field {
  display: flex;
  flex-direction: column;
  gap: 6px;
  min-width: 0;
}

.set-field > span {
  font-size: 12px;
  color: var(--n-text-color-2, #5c6370);
}

.set-field.span-2 {
  grid-column: 1 / -1;
}

.color-chip {
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 28px;
  font-size: 12px;
  color: var(--n-text-color-2, #5c6370);
}

.color-chip em {
  font-style: normal;
  font-variant-numeric: tabular-nums;
  font-size: 12px;
  color: var(--n-text-color-3, #8b91a0);
}

.color-chip :deep(.n-color-picker) {
  width: 28px;
}

.color-chip :deep(.n-color-picker-trigger) {
  width: 28px;
  height: 28px;
  padding: 2px;
  border-radius: 8px;
}

.color-chip :deep(.n-color-picker-trigger__fill) {
  border-radius: 6px;
}

.color-chip :deep(.n-color-picker-trigger__value) {
  display: none;
}

.bg-row {
  display: flex;
  align-items: center;
  gap: 8px;
  flex: 1;
}

.bg-thumb {
  width: 36px;
  height: 24px;
  border-radius: 4px;
  background-size: cover;
  background-position: center;
  border: 1px solid rgba(128, 128, 128, 0.22);
  flex-shrink: 0;
}

.set-hint {
  margin: 0;
  font-size: 12px;
  color: var(--xb-text-muted, #8b91a0);
}

.set-footer {
  display: flex;
  justify-content: space-between;
  width: 100%;
}

.xterm-wrap {
  position: absolute;
  inset: 0;
  z-index: 2;
  padding: 8px 10px;
  box-sizing: border-box;
  background: var(--term-bg, #0a120a);
}

.xterm-wrap.matrix-on {
  background: transparent;
}

.xterm-wrap :deep(.xterm) {
  height: 100%;
  width: 100%;
}

.xterm-wrap.matrix-on :deep(.xterm),
.xterm-wrap.matrix-on :deep(.xterm-screen),
.xterm-wrap.matrix-on :deep(.xterm-viewport),
.xterm-wrap.matrix-on :deep(canvas) {
  background: transparent !important;
}

.xterm-wrap :deep(.xterm-viewport) {
  background: var(--term-bg, #0a120a) !important;
  overflow-y: auto;
  scrollbar-width: none;
}

.xterm-wrap.matrix-on :deep(.xterm-viewport) {
  background: transparent !important;
}

.xterm-wrap :deep(.xterm-viewport::-webkit-scrollbar) {
  display: none;
}

.xterm-wrap :deep(.xterm-screen) {
  background: var(--term-bg, #0a120a) !important;
}

.xterm-wrap.matrix-on :deep(.xterm-screen) {
  background: transparent !important;
}

.xterm-wrap :deep(.xterm-rows) {
  line-height: 1.25;
}

.term-find {
  position: absolute;
  top: 8px;
  right: 10px;
  z-index: 6;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 4px 6px;
  border-radius: 8px;
  background: rgba(8, 12, 8, 0.88);
  border: 1px solid rgba(255, 255, 255, 0.16);
}

.term-find-input {
  width: 180px;
  height: 24px;
  padding: 0 8px;
  border: 1px solid rgba(255, 255, 255, 0.18);
  border-radius: 6px;
  background: rgba(0, 0, 0, 0.35);
  color: var(--term-fg, #33ff66);
  font-size: 12px;
  outline: none;
}

.term-find-btn {
  height: 24px;
  padding: 0 8px;
  border: none;
  border-radius: 6px;
  background: rgba(255, 255, 255, 0.1);
  color: var(--term-fg, #33ff66);
  font-size: 12px;
  cursor: pointer;
}
</style>

<style>
.term-settings-modal.n-card,
.term-settings-modal .n-card {
  border-radius: 12px;
}
.term-settings-modal .n-card-header {
  padding: 16px 20px 10px;
  font-size: 15px;
}
.term-settings-modal .n-card__content {
  padding: 4px 20px 16px;
}
.term-settings-modal .n-card__footer {
  padding: 12px 20px 16px;
}
.term-settings-modal .n-radio-group {
  display: flex;
}
.term-settings-modal .n-radio-button {
  flex: 1;
  text-align: center;
}
</style>
