<script setup lang="ts">
import { computed, defineAsyncComponent, onActivated, onDeactivated, onMounted, onUnmounted, ref } from 'vue'
import {
  AppsOutline,
  BriefcaseOutline,
  ChevronBackOutline,
  ChevronDownOutline,
  ChevronForwardOutline,
  ChevronUpOutline,
  CloudUploadOutline,
  CodeSlashOutline,
  CopyOutline,
  DocumentTextOutline,
  GitCompareOutline,
  GlobeOutline,
  ImageOutline,
  KeyOutline,
  LinkOutline,
  SearchOutline,
  SparklesOutline,
  SwapHorizontalOutline,
  TextOutline,
  TrashOutline,
} from '@vicons/ionicons5'
import { NIcon, NInput, useMessage } from 'naive-ui'
import { cloudUploadImage, readLocalImage } from '@/api'
import ToolUploadArt from '@/components/ToolUploadArt.vue'
import AiKit from '@/components/AiKit.vue'
import type { FileToolMode } from '@/components/FileConvert.vue'

const FileConvert = defineAsyncComponent(() => import('@/components/FileConvert.vue'))
const ImageBench = defineAsyncComponent(() => import('@/components/ImageBench.vue'))
const OfficeTools = defineAsyncComponent(() => import('@/components/OfficeTools.vue'))
const SpiderTools = defineAsyncComponent(() => import('@/components/SpiderTools.vue'))
const AddressMaker = defineAsyncComponent(() => import('@/components/AddressMaker.vue'))
const NetworkCheck = defineAsyncComponent(() => import('@/components/NetworkCheck.vue'))
const NetdiskPanel = defineAsyncComponent(() => import('@/components/NetdiskPanel.vue'))
const QrMaker = defineAsyncComponent(() => import('@/components/QrMaker.vue'))
const TwoFactorTool = defineAsyncComponent(() => import('@/components/TwoFactorTool.vue'))
const CloudNotes = defineAsyncComponent(() => import('@/components/CloudNotes.vue'))
const DevToolsKit = defineAsyncComponent(() => import('@/components/DevToolsKit.vue'))
const WebCryptoToolsKit = defineAsyncComponent(() => import('@/components/WebCryptoToolsKit.vue'))

const HISTORY_KEY = 'xb-image-bed'
const MAX_BYTES = 12 * 1024 * 1024

type ToolKey = string

interface BedItem {
  id: string
  name: string
  size: number
  preview: string
  url: string
  status: 'uploading' | 'done' | 'error'
  error?: string
  at: number
}

const message = useMessage()
const tool = ref<ToolKey>('ai')
const dragging = ref(false)
const items = ref<BedItem[]>([])
const fileInput = ref<HTMLInputElement | null>(null)
const bench = ref<{ addPaths: (paths: string[]) => Promise<void> } | null>(null)
const fileConv = ref<{ addPaths: (paths: string[]) => Promise<void> } | null>(null)
const FILE_TOOLS = new Set<string>(['pdf-word', 'word-pdf', 'img-pdf', 'pdf-img', 'pdf-merge'])
function isFileTool(value: string): value is FileToolMode {
  return FILE_TOOLS.has(value)
}

const spiderGroups = [
  { name: '格式化', icon: CodeSlashOutline, items: [['json', 'JSON格式化'], ['header', 'Header格式化'], ['cookie', 'Cookie格式化'], ['dict', 'Dict格式化'], ['js', 'JS格式化'], ['html', 'HTML格式化'], ['html-render', 'HTML渲染']] },
  { name: '转换工具', icon: SwapHorizontalOutline, items: [['curl-requests', 'curl转requests'], ['curl-feapder', 'curl转feapder'], ['json-sql', 'JSON转SQL']] },
  { name: 'URL工具', icon: LinkOutline, items: [['url-params', 'url参数提取'], ['url-encode', 'url编码'], ['url-decode', 'url解码']] },
  { name: '文本对比', icon: GitCompareOutline, items: [['json-diff', 'JSON对比'], ['text-diff', '文本对比'], ['set-diff', '字符串差集']] },
  { name: '文本处理', icon: TextOutline, items: [['text-decode', '文本解码'], ['regex', '正则校验']] },
  { name: '其他工具', icon: AppsOutline, items: [['time', '时间转换'], ['crypto', '加解密'], ['b64img', 'Base64转图片'], ['code', '代码分享']] },
]

const sections: Array<{
  name: string
  icon: typeof SparklesOutline
  directTool?: string
  items: string[][]
  groups?: typeof spiderGroups
}> = [
  { name: 'AI 工具集', icon: SparklesOutline, directTool: 'ai', items: [] },
  { name: '云笔记', icon: DocumentTextOutline, directTool: 'notes', items: [] },
  { name: '图床', icon: CloudUploadOutline, directTool: 'image', items: [] },
  {
    name: '日常办公',
    icon: BriefcaseOutline,
    items: [
      ['wechat-multi', '微信多开'],
      ['port-killer', '清除端口'],
      ['totp', '2FA 验证器'],
      ['qr', '二维码'],
      ['address', '地址生成器'],
      ['netcheck', '网络检测'],
    ],
  },
  {
    name: '开发',
    icon: CodeSlashOutline,
    items: [
      ['dev-json', 'JSON解析'],
      ['dev-git', 'GIT备忘录'],
      ['dev-regex-cheat', '正则备忘录'],
      ['dev-regex-test', '正则测试'],
      ['dev-req-time', 'URL请求计时分析'],
      ['dev-file-info', '文件信息'],
      ['port-killer', '端口查杀'],
      ['dev-chmod', 'Chmod计算器'],
      ['dev-cron', 'Cron 表达式解析器'],
      ['dev-diff', 'Diff 差异对比'],
      ['dev-ws', 'WebSocket / SSE 连接'],
    ],
  },
  {
    name: '加密',
    icon: KeyOutline,
    items: [
      ['crypto-token', 'Token 生成器'],
      ['crypto-hash', '文本 Hash'],
      ['crypto-aes', '文本加解密 (AES)'],
      ['crypto-rsa', 'RSA 密钥对生成'],
    ],
  },
  {
    name: '转换器',
    icon: SwapHorizontalOutline,
    items: [
      ['conv-timestamp', '时间戳转换'],
      ['conv-b64-str', 'Base64 字符串转换'],
      ['conv-b64-file', 'Base64 文件转换'],
      ['conv-url-encode', 'URL 编解码'],
      ['conv-html-escape', 'HTML 转义'],
      ['conv-markdown', 'Markdown 预览'],
    ],
  },
  {
    name: 'Web',
    icon: GlobeOutline,
    items: [
      ['web-jwt', 'JWT 解析器'],
      ['web-url-parse', 'URL 解析器'],
      ['web-http-status', 'HTTP 状态码速查'],
      ['web-mime', 'MIME 类型速查'],
      ['web-keycode', '键盘 Keycode 信息'],
    ],
  },
  {
    name: '图片和视频',
    icon: ImageOutline,
    items: [
      ['compress', '压缩图片'],
      ['cutout', '去背景'],
      ['media-wifi-qr', 'Wi-Fi 二维码生成'],
    ],
  },
]

const openSection = ref('')
const openGroup = ref('')
const menuFolded = ref(false)

const toolQuery = ref('')
const normalize = (text: string) => text.toLowerCase().replace(/\s/g, '')
const matches = computed(() => {
  const query = normalize(toolQuery.value)
  if (!query) return []
  return sections.flatMap(section => {
    const entries = section.directTool ? [[section.directTool, section.name]] : section.items
    return entries.map(([id, label]) => ({ id, label, section }))
      .filter(({ id, label }) => normalize([section.name, label, id].join(' ')).includes(query))
  })
})

function chooseMatch(match = matches.value[0]) {
  if (!match) return
  tool.value = match.id
  openSection.value = match.section.directTool ? '' : match.section.name
  toolQuery.value = ''
}

function toggleSection(name: string) {
  openSection.value = openSection.value === name ? '' : name
}

function toggleGroup(name: string) {
  openGroup.value = openGroup.value === name ? '' : name
}

const doneCount = computed(() => items.value.filter((item) => item.status === 'done').length)

function loadHistory() {
  try {
    const raw = JSON.parse(localStorage.getItem(HISTORY_KEY) || '[]') as BedItem[]
    items.value = Array.isArray(raw)
      ? raw.filter((item) => item && item.url).map((item) => ({ ...item, status: 'done' as const, preview: item.url }))
      : []
  } catch {
    items.value = []
  }
}

function saveHistory() {
  const done = items.value
    .filter((item) => item.status === 'done' && item.url)
    .slice(0, 40)
    .map(({ id, name, size, url, at }) => ({ id, name, size, preview: url, url, status: 'done' as const, at }))
  localStorage.setItem(HISTORY_KEY, JSON.stringify(done))
}

function formatSize(bytes: number) {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(bytes >= 10240 ? 0 : 1)} KB`
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`
}

function fileToBase64(file: File) {
  return new Promise<string>((resolve, reject) => {
    const reader = new FileReader()
    reader.onload = () => {
      const text = String(reader.result || '')
      const comma = text.indexOf(',')
      resolve(comma >= 0 ? text.slice(comma + 1) : text)
    }
    reader.onerror = () => reject(new Error('读取图片失败'))
    reader.readAsDataURL(file)
  })
}

function isImage(file: File) {
  return file.type.startsWith('image/') || /\.(png|jpe?g|gif|webp|bmp|svg|heic|avif)$/i.test(file.name)
}

async function uploadPrepared(name: string, size: number, mime: string, fileB64: string, preview: string) {
  if (size > MAX_BYTES) {
    message.error(`${name} 超过 12MB`)
    if (preview.startsWith('blob:')) URL.revokeObjectURL(preview)
    return
  }
  const id = `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`
  const row: BedItem = {
    id,
    name: name || 'image',
    size,
    preview,
    url: '',
    status: 'uploading',
    at: Date.now(),
  }
  items.value = [row, ...items.value]
  try {
    const url = await cloudUploadImage(row.name, mime || 'application/octet-stream', fileB64)
    URL.revokeObjectURL(preview)
    items.value = items.value.map((item) =>
      item.id === id ? { ...item, status: 'done', url, preview: url, error: undefined } : item,
    )
    saveHistory()
  } catch (error) {
    items.value = items.value.map((item) =>
      item.id === id ? { ...item, status: 'error', error: error instanceof Error ? error.message : String(error) } : item,
    )
  }
}

function takeFiles(list: FileList | File[] | null | undefined) {
  const files = Array.from(list || []).filter(isImage)
  if (!files.length) {
    message.warning('请选择图片文件')
    return
  }
  void Promise.all(files.map((file) => uploadOne(file)))
}

const dragDepth = ref(0)

function onDragEnter() {
  dragDepth.value += 1
  dragging.value = true
}

function onDragLeave() {
  dragDepth.value = Math.max(0, dragDepth.value - 1)
  if (!dragDepth.value) dragging.value = false
}

function onDrop(event: DragEvent) {
  dragDepth.value = 0
  dragging.value = false
  takeFiles(event.dataTransfer?.files)
}

function onPaste(event: ClipboardEvent) {
  if (!toolboxAlive || tool.value !== 'image') return
  const files = Array.from(event.clipboardData?.files || [])
  if (!files.length) return
  event.preventDefault()
  takeFiles(files)
}

async function copy(text: string, label: string) {
  try {
    await navigator.clipboard.writeText(text)
    message.success(`已复制${label}`)
  } catch (error) {
    message.error(String(error))
  }
}

async function uploadOne(file: File) {
  if (!isImage(file)) {
    message.warning(`${file.name || '文件'} 不是图片`)
    return
  }
  await uploadPrepared(file.name || 'image', file.size, file.type || 'application/octet-stream', await fileToBase64(file), URL.createObjectURL(file))
}

async function uploadPaths(paths: string[]) {
  const images = paths.filter((path) => /\.(png|jpe?g|gif|webp|bmp|svg|heic|avif)$/i.test(path))
  if (!images.length) {
    message.warning('请拖入图片文件')
    return
  }
  for (const path of images) {
    try {
      const file = await readLocalImage(path)
      const bytes = Uint8Array.from(atob(file.b64), (char) => char.charCodeAt(0))
      const preview = URL.createObjectURL(new Blob([bytes], { type: file.mime }))
      await uploadPrepared(file.name, file.size, file.mime, file.b64, preview)
    } catch (error) {
      message.error(error instanceof Error ? error.message : String(error))
    }
  }
}

function removeItem(id: string) {
  const found = items.value.find((item) => item.id === id)
  if (found?.preview.startsWith('blob:')) URL.revokeObjectURL(found.preview)
  items.value = items.value.filter((item) => item.id !== id)
  saveHistory()
}

let unlistenDrop: (() => void) | undefined
let toolboxAlive = true

let toolboxDisposed = false

onMounted(() => {
  toolboxDisposed = false
  toolboxAlive = true
  loadHistory()
  window.addEventListener('paste', onPaste)
  void import('@tauri-apps/api/webviewWindow')
    .then(({ getCurrentWebviewWindow }) => {
      if (toolboxDisposed) return null
      return getCurrentWebviewWindow().onDragDropEvent((event) => {
        if (!toolboxAlive) return
        const active = tool.value
        const acceptsDrop =
          active === 'image' ||
          active === 'compress' ||
          active === 'cutout' ||
          isFileTool(active)
        if (!acceptsDrop) return
        const payload = event.payload
        if (payload.type === 'enter' || payload.type === 'over') {
          if (active === 'image') dragging.value = true
          return
        }
        if (payload.type === 'leave') {
          dragging.value = false
          return
        }
        if (payload.type === 'drop') {
          dragging.value = false
          const paths = payload.paths || []
          if (active === 'compress' || active === 'cutout') void bench.value?.addPaths(paths)
          else if (isFileTool(active)) void fileConv.value?.addPaths(paths)
          else if (active === 'image') void uploadPaths(paths)
        }
      })
    })
    .then((stop) => {
      if (!stop) return
      if (toolboxDisposed) {
        stop()
        return
      }
      unlistenDrop = stop
    })
    .catch(() => {
      /* 浏览器预览没有系统级拖拽 */
    })
})

onActivated(() => {
  toolboxAlive = true
})

onDeactivated(() => {
  toolboxAlive = false
  dragging.value = false
})

onUnmounted(() => {
  toolboxDisposed = true
  toolboxAlive = false
  unlistenDrop?.()
  unlistenDrop = undefined
  window.removeEventListener('paste', onPaste)
  items.value.forEach((item) => {
    if (item.preview.startsWith('blob:')) URL.revokeObjectURL(item.preview)
  })
})
</script>

<template>
  <div class="toolbox" :class="{ folded: menuFolded }">
    <aside :inert="menuFolded">
      <p class="menu-title"><NIcon size="17"><AppsOutline /></NIcon>工具箱</p>
      <NInput v-model:value="toolQuery" class="tool-search" size="small" placeholder="搜索工具箱" clearable
        @keydown.esc="toolQuery = ''" @keydown.enter="!$event.isComposing && chooseMatch()">
        <template #prefix><NIcon><SearchOutline /></NIcon></template>
      </NInput>
      <template v-if="toolQuery.trim()">
        <button v-for="match in matches" :key="match.section.name + match.id" type="button"
          class="match" :class="{ on: tool === match.id }" @click="chooseMatch(match)">
          <NIcon size="16"><component :is="match.section.icon" /></NIcon>
          <span>{{ match.label }}<small v-if="!match.section.directTool">{{ match.section.name }}</small></span>
        </button>
        <p v-if="!matches.length" class="empty">没有匹配的工具</p>
      </template>
      <template v-else>
        <div v-for="section in sections" :key="section.name" class="group" :class="{ direct: section.directTool }">
          <button
            v-if="section.directTool"
            type="button"
            class="group-btn"
            :class="{ on: tool === section.directTool }"
            @click="tool = section.directTool"
          >
            <span class="group-name">
              <NIcon :size="16"><component :is="section.icon" /></NIcon>
              {{ section.name }}
            </span>
          </button>
          <template v-else>
            <button type="button" class="group-btn" :aria-expanded="openSection === section.name" @click="toggleSection(section.name)">
              <span class="group-name">
                <NIcon :size="16"><component :is="section.icon" /></NIcon>
                {{ section.name }}
              </span>
              <NIcon :size="14"><ChevronUpOutline v-if="openSection === section.name" /><ChevronDownOutline v-else /></NIcon>
            </button>
            <div v-if="openSection === section.name" class="subs">
              <p v-if="!section.items.length && !section.groups?.length" class="empty">还没有工具</p>
              <button
                v-for="item in section.items"
                :key="item[0]"
                type="button"
                class="sub"
                :class="{ on: tool === item[0] }"
                @click="tool = item[0]"
              >
                {{ item[1] }}
              </button>
              <template v-for="group in section.groups || []" :key="group.name">
                <button type="button" class="sub nest" :aria-expanded="openGroup === group.name" @click="toggleGroup(group.name)">
                  <span class="group-name">
                    <NIcon :size="14"><component :is="group.icon" /></NIcon>
                    {{ group.name }}
                  </span>
                  <NIcon :size="12"><ChevronUpOutline v-if="openGroup === group.name" /><ChevronDownOutline v-else /></NIcon>
                </button>
                <div v-if="openGroup === group.name" class="subs inner">
                  <button
                    v-for="item in group.items"
                    :key="item[0]"
                    type="button"
                    class="sub"
                    :class="{ on: tool === item[0] }"
                    @click="tool = item[0]"
                  >
                    {{ item[1] }}
                  </button>
                </div>
              </template>
            </div>
          </template>
        </div>
      </template>
    </aside>
    <button type="button" class="fold" :title="menuFolded ? '展开菜单' : '收起菜单'" @click="menuFolded = !menuFolded">
      <NIcon :size="14"><ChevronForwardOutline v-if="menuFolded" /><ChevronBackOutline v-else /></NIcon>
    </button>

    <section
      v-if="tool === 'image'"
      class="pane image-bed"
      @dragenter.prevent="onDragEnter"
      @dragover.prevent="dragging = true"
      @dragleave.prevent="onDragLeave"
      @drop.prevent="onDrop"
    >
      <header class="pane-head">
        <div>
          <h2>图床</h2>
          <p>上传后可复制图片链接、Markdown 或 HTML。</p>
        </div>
        <span v-if="doneCount">{{ doneCount }} 张</span>
      </header>

      <div
        class="drop"
        :class="{ over: dragging, compact: items.length > 0 }"
        role="button"
        tabindex="0"
        @click="fileInput?.click()"
        @keydown.space.prevent="fileInput?.click()"
        @keydown.enter.prevent="fileInput?.click()"
      >
        <ToolUploadArt v-if="!items.length" />
        <strong>点击、拖拽或粘贴图片</strong>
        <span>支持 PNG、JPG、GIF、WebP，单张不超过 12MB</span>
      </div>
      <input
        ref="fileInput"
        class="file-input"
        type="file"
        accept="image/*"
        multiple
        @change="takeFiles(($event.target as HTMLInputElement).files); ($event.target as HTMLInputElement).value = ''"
      />

      <div v-if="items.length" class="list">
        <article v-for="item in items" :key="item.id" class="card">
          <img :src="item.preview" :alt="item.name" />
          <div class="meta">
            <strong>{{ item.name }}</strong>
            <p v-if="item.status === 'uploading'">正在上传…</p>
            <p v-else-if="item.status === 'error'" class="err">{{ item.error || '上传失败' }}</p>
            <div class="meta-foot">
              <span>{{ formatSize(item.size) }}</span>
              <div v-if="item.status === 'done'" class="copies">
                <button type="button" @click="copy(item.url, '链接')">链接</button>
                <button type="button" @click="copy(`![${item.name}](${item.url})`, ' Markdown')">Markdown</button>
                <button type="button" @click="copy(`<img src=&quot;${item.url}&quot; alt=&quot;${item.name}&quot; />`, ' HTML')">HTML</button>
              </div>
            </div>
          </div>
          <button v-if="item.status === 'done'" type="button" class="icon-btn" title="复制链接" @click="copy(item.url, '链接')">
            <NIcon :size="16"><CopyOutline /></NIcon>
          </button>
          <button type="button" class="icon-btn" title="移除" @click="removeItem(item.id)">
            <NIcon :size="16"><TrashOutline /></NIcon>
          </button>
        </article>
      </div>
    </section>

    <section v-else-if="tool === 'ai'" class="pane ai-pane">
      <AiKit />
    </section>

    <section
      v-else-if="tool === 'wechat-multi' || tool === 'port-killer'"
      class="pane dev-pane"
    >
      <OfficeTools :mode="tool" />
    </section>

    <section v-else-if="tool === 'notes'" class="pane notes-pane">
      <CloudNotes />
    </section>

    <section v-else-if="tool === 'totp'" class="pane dev-pane">
      <TwoFactorTool />
    </section>

    <section v-else-if="tool === 'qr'" class="pane dev-pane">
      <QrMaker />
    </section>

    <section v-else-if="tool === 'address'" class="pane dev-pane">
      <AddressMaker />
    </section>

    <section v-else-if="tool === 'netcheck'" class="pane dev-pane">
      <NetworkCheck />
    </section>

    <section v-else-if="tool === 'netdisk'" class="pane dev-pane">
      <NetdiskPanel />
    </section>

    <section v-else-if="tool.startsWith('dev-')" class="pane dev-pane">
      <DevToolsKit :tool="tool" />
    </section>

    <section
      v-else-if="
        tool.startsWith('crypto-') ||
        tool.startsWith('conv-') ||
        tool.startsWith('web-') ||
        tool === 'media-wifi-qr'
      "
      class="pane dev-pane"
    >
      <WebCryptoToolsKit :tool="tool" />
    </section>

    <section v-else-if="tool === 'compress' || tool === 'cutout'" class="pane dev-pane">
      <ImageBench ref="bench" :mode="tool === 'cutout' ? 'cutout' : 'compress'" />
    </section>

    <section v-else-if="isFileTool(tool)" class="pane dev-pane">
      <FileConvert ref="fileConv" :mode="tool" />
    </section>

    <section v-else class="pane dev-pane">
      <SpiderTools :tool="tool" />
    </section>
  </div>
</template>

<style scoped>
.toolbox {
  position: relative;
  display: grid;
  grid-template-columns: 204px minmax(0, 1fr);
  min-height: 0;
  height: 100%;
  background: var(--xb-bg);
  color: var(--xb-text);
  transition: grid-template-columns 0.24s ease;
}

.toolbox.folded {
  grid-template-columns: 0px minmax(0, 1fr);
}

.notes-pane {
  padding: 0 !important;
  overflow: hidden !important;
  display: flex;
  flex-direction: row;
  min-height: 0;
  height: 100%;
}

aside {
  min-width: 0;
  min-height: 0;
  overflow: auto;
  border-right: 1px solid var(--xb-border);
  padding: 16px 12px;
  background: var(--xb-surface);
  display: flex;
  flex-direction: column;
  gap: 4px;
  opacity: 1;
  transition: opacity 0.2s ease, padding 0.24s ease;
}

.toolbox.folded aside {
  overflow: hidden;
  padding-left: 0;
  padding-right: 0;
  opacity: 0;
  pointer-events: none;
  border-right-color: transparent;
}

.fold {
  position: absolute;
  z-index: 6;
  top: 50%;
  left: 204px;
  width: 28px;
  height: 28px;
  display: grid;
  place-items: center;
  border: 1px solid var(--xb-border);
  border-radius: 50%;
  background: var(--xb-surface);
  color: var(--xb-text-secondary);
  box-shadow: var(--xb-shadow-md);
  cursor: pointer;
  transform: translate(-50%, -50%);
  transition: left 0.24s ease, transform 0.24s ease, background 0.15s ease, color 0.15s ease;
}

.toolbox.folded .fold {
  left: 0;
  transform: translate(0, -50%);
}

.fold:hover {
  background: var(--xb-primary-soft);
  color: var(--xb-text);
}

.menu-title {
  display: flex;
  align-items: center;
  gap: 9px;
  margin: 2px 10px 12px;
  font-size: 16px;
  font-weight: 600;
  color: var(--xb-text);
}

aside button {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 38px;
  padding: 0 10px;
  border: 0;
  border-radius: 8px;
  background: transparent;
  color: var(--xb-text-secondary);
  cursor: pointer;
  font-size: 13px;
  text-align: left;
}

aside button.on,
aside button:hover {
  background: var(--xb-primary-soft);
  color: var(--xb-text);
}

aside em {
  margin-left: auto;
  font-style: normal;
  font-size: 11px;
  color: var(--xb-text-muted);
}

.pane {
  min-width: 0;
  min-height: 0;
  overflow: auto;
  padding: 22px 28px 28px;
}

.pane.notes-pane,
.pane.dev-pane,
.pane.ai-pane {
  padding: 0;
  overflow: hidden;
  display: flex;
  flex-direction: column;
}

.group.direct + .group:not(.direct) {
  border-top: 1px solid var(--xb-border);
  margin-top: 8px;
  padding-top: 12px;
}
.group-btn[aria-expanded=true] {
  color: var(--xb-text);
  font-weight: 600;
}

.group-btn,
.sub {
  width: 100%;
}

.group-btn {
  display: flex;
  align-items: center;
  justify-content: space-between;
  color: var(--xb-text-secondary);
}

.group-name {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.subs {
  display: flex;
  flex-direction: column;
  gap: 2px;
  margin: 3px 0 6px 18px;
  border-left: 1px solid var(--xb-border);
  padding-left: 6px;
}

.sub {
  height: 32px;
  padding-left: 12px;
  font-size: 12px;
  color: var(--xb-text-secondary);
}

.sub.on,
.group-btn.on {
  background: var(--xb-primary-soft);
  color: var(--xb-primary);
  font-weight: 600;
}

.sub.nest {
  justify-content: space-between;
}

.empty {
  margin: 4px 0 6px;
  padding-left: 12px;
  font-size: 12px;
  color: var(--xb-text-muted);
}

.subs.inner {
  margin-left: 10px;
}

.pane-head {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 16px;
  margin-bottom: 16px;
}

.pane-head h2,
.soon h2 {
  margin: 0;
  font-size: 18px;
  font-weight: 600;
}

.pane-head p,
.soon p {
  margin: 4px 0 0;
  font-size: 13px;
  color: var(--xb-text-muted);
}

.pane-head > span {
  font-size: 12px;
  color: var(--xb-text-muted);
}

.drop {
  width: 100%;
  cursor: pointer;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 6px;
  padding: 36px 16px;
  border: 1px dashed rgba(0, 0, 0, 0.12);
  border-radius: 12px;
  background: var(--xb-surface);
  color: var(--xb-text-secondary);
  cursor: pointer;
}

.drop.over {
  border-color: var(--xb-text-muted);
  background: var(--xb-primary-soft);
}

.drop strong {
  font-size: 14px;
  color: var(--xb-text);
  font-weight: 600;
}

.drop span {
  font-size: 12px;
  color: var(--xb-text-muted);
}

.file-input {
  display: none;
}

.list {
  display: flex;
  flex-direction: column;
  gap: 10px;
  margin-top: 16px;
}

.card {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 10px 12px;
  border: 1px solid var(--xb-border-soft);
  border-radius: 8px;
  background: var(--xb-surface);
}

.card img {
  width: 52px;
  height: 52px;
  object-fit: cover;
  border-radius: 6px;
  background: var(--xb-surface-inset);
  flex-shrink: 0;
}

.meta {
  min-width: 0;
  flex: 1;
}

.meta strong {
  display: block;
  font-size: 13px;
  font-weight: 600;
}

.meta p {
  margin: 3px 0 0;
  font-size: 12px;
  color: var(--xb-text-muted);
}

.meta .err {
  color: #e11d48;
}

.meta-foot {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-top: 6px;
  font-size: 12px;
  color: var(--xb-text-muted);
}

.copies {
  display: flex;
  gap: 6px;
}

.copies button,
.icon-btn {
  border: 0;
  background: transparent;
  color: var(--xb-text-secondary);
  cursor: pointer;
  border-radius: 6px;
}

.copies button {
  height: 22px;
  padding: 0 6px;
  font-size: 12px;
}

.copies button:hover,
.icon-btn:hover {
  background: var(--xb-primary-soft);
  color: var(--xb-text);
}

.icon-btn {
  width: 28px;
  height: 28px;
  display: grid;
  place-items: center;
  flex-shrink: 0;
}

.soon {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  text-align: center;
}

.soon-icon {
  width: 56px;
  height: 56px;
  margin-bottom: 12px;
  border: 1px solid var(--xb-border-soft);
  border-radius: 14px;
  display: grid;
  place-items: center;
  color: var(--xb-text-muted);
}

html.dark .drop {
  border-color: rgba(255, 255, 255, 0.14);
}

@media (max-width: 760px) {
  .toolbox { grid-template-columns: 170px minmax(0, 1fr); }
  .fold { left: 170px; }
  aside { padding-inline: 8px; }
  .sub { height: auto; min-height: 32px; padding: 5px; }
}

.tool-search { flex: none; margin-bottom: 8px; }
aside .match { flex: none; height: auto; min-height: 40px; padding-block: 7px; }
.match small { display: block; color: var(--xb-text-muted); font-size: 11px; }
.toolbox .dev-pane, .image-bed { background: var(--xb-surface-inset); }
.dev-pane { container-type: inline-size; }
.dev-pane :deep(.kit-wrap) { padding: 0 22px 22px; gap: 16px; min-height: 0; }
.dev-pane :deep(.kit-head) {
  margin: 0 -22px;
  padding: 16px 22px;
  background: var(--xb-surface);
  border-bottom: 1px solid var(--xb-border);
  flex: none;
}
.dev-pane :deep(.kit-head h3) { font-size: 17px; display: flex; align-items: center; gap: 9px; }
.dev-pane :deep(.kit-head h3)::before {
  content: '';
  width: 4px;
  height: 16px;
  background: var(--xb-primary);
  border-radius: 4px;
}
.dev-pane :deep(.split-2) { grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 16px; }
.dev-pane :deep(.tool-editors) { flex: 1 0 320px; grid-template-rows: minmax(0, 1fr); }
.dev-pane :deep(:is(.off-card, .stat-card, .sub-box, .cheat-list, .opts-bar)) {
  background: var(--xb-surface);
  border: 1px solid var(--xb-border);
  border-radius: 12px;
}
.dev-pane :deep(.bench) { flex: 1; min-height: 0; }
.image-bed .drop, .dev-pane :deep(.bench .drop) {
  border: 1px dashed var(--xb-primary-border);
  border-radius: 16px;
  background: radial-gradient(ellipse at center, var(--xb-primary-soft), transparent 72%), var(--xb-surface);
  padding: clamp(40px, 10vh, 104px) 16px;
  text-align: center;
  transition: border-color .16s, background-color .16s;
}
.image-bed .drop.compact, .dev-pane :deep(.bench .drop.compact) { padding: 18px; }
.image-bed .drop:is(:hover, :focus-visible, .over), .dev-pane :deep(.bench .drop:is(:hover, :focus-visible, .over)) {
  border-color: var(--xb-primary);
  background-color: var(--xb-primary-soft);
}
@container (max-width: 650px) {
  .dev-pane :deep(.split-2) { grid-template-columns: minmax(0, 1fr); }
  .dev-pane :deep(.tool-editors) { flex-basis: 560px; grid-template-rows: repeat(2, minmax(0, 1fr)); }
}
</style>
