<script setup lang="ts">
import { computed, onActivated, onDeactivated, onMounted, onUnmounted, ref } from 'vue'
import {
  AddOutline,
  CloseOutline,

  CopyOutline,
  DownloadOutline,
  ExpandOutline,
  RemoveOutline,
} from '@vicons/ionicons5'
import ToolUploadArt from './ToolUploadArt.vue'
import { NIcon, useMessage } from 'naive-ui'
import { readLocalImage } from '@/api'
import { compressImage, downloadBlob, removeSolidBackground } from '@/utils/mediaTools'

const props = defineProps<{ mode: 'compress' | 'cutout' }>()
const message = useMessage()
const quality = ref(75)
const maxEdge = ref(1920)
const tolerance = ref(36)
const edgeConnected = ref(true)
const feather = ref(1)
const trimEmpty = ref(false)
const bgColor = ref('')
const dragging = ref(false)
const busy = ref(false)
const fileInput = ref<HTMLInputElement | null>(null)
const source = ref<{ name: string; size: number; url: string; file: File } | null>(null)
const result = ref<{ url: string; blob: Blob; size: number; note: string } | null>(null)

// 放大预览弹窗状态
const previewOpen = ref(false)
const previewWhich = ref<'source' | 'result'>('result')
const previewZoom = ref(1)
const previewBg = ref<'checker' | 'dark' | 'light'>('checker')

const BG_PRESETS = [
  { label: '透明', value: '' },
  { label: '纯白', value: '#ffffff' },
  { label: '纯黑', value: '#111111' },
  { label: '证件蓝', value: '#438edb' },
  { label: '证件红', value: '#d93025' },
]

const title = computed(() => (props.mode === 'compress' ? '压缩图片' : '去背景'))
const hint = computed(() =>
  props.mode === 'compress'
    ? '缩小尺寸并转成 JPG。质量越低，文件越小。'
    : '默认采用边缘连通抠图，自动保护人物白色衣服与眼白不被误删，支持柔化去白边、自动裁切与换底色。',
)

const previewUrl = computed(() => {
  if (previewWhich.value === 'result' && result.value) return result.value.url
  return source.value?.url || ''
})

function clearResult() {
  if (result.value) URL.revokeObjectURL(result.value.url)
  result.value = null
}

function setSource(file: File) {
  if (!file.type.startsWith('image/') && !/\.(png|jpe?g|gif|webp|bmp)$/i.test(file.name)) {
    message.warning('请选择图片文件')
    return
  }
  if (source.value) URL.revokeObjectURL(source.value.url)
  clearResult()
  source.value = { name: file.name || 'image', size: file.size, url: URL.createObjectURL(file), file }
}

function takeFiles(list: FileList | File[] | null | undefined) {
  const file = Array.from(list || [])[0]
  if (file) setSource(file)
}

async function addPaths(paths: string[]) {
  const path = paths.find((item) => /\.(png|jpe?g|gif|webp|bmp|heic|avif)$/i.test(item))
  if (!path) {
    message.warning('请拖入图片文件')
    return
  }
  const file = await readLocalImage(path)
  const bytes = Uint8Array.from(atob(file.b64), (char) => char.charCodeAt(0))
  setSource(new File([bytes], file.name, { type: file.mime }))
}

async function run() {
  if (!source.value) return
  busy.value = true
  try {
    clearResult()
    if (props.mode === 'compress') {
      const packed = await compressImage(source.value.file, quality.value / 100, maxEdge.value)
      result.value = {
        blob: packed.blob,
        url: URL.createObjectURL(packed.blob),
        size: packed.blob.size,
        note: `${packed.width} × ${packed.height}`,
      }
    } else {
      const blob = await removeSolidBackground(source.value.file, {
        tolerance: tolerance.value,
        edgeConnected: edgeConnected.value,
        feather: feather.value,
        trim: trimEmpty.value,
        bgColor: bgColor.value,
      })
      result.value = {
        blob,
        url: URL.createObjectURL(blob),
        size: blob.size,
        note: bgColor.value ? '换底 PNG' : '透明 PNG',
      }
    }
  } catch (error) {
    message.error(error instanceof Error ? error.message : String(error))
  } finally {
    busy.value = false
  }
}

async function save() {
  if (!result.value || !source.value) return
  const base = source.value.name.replace(/\.[^.]+$/, '') || 'image'
  try {
    const saved = await downloadBlob(result.value.blob, props.mode === 'compress' ? `${base}.jpg` : `${base}.png`)
    if (saved) message.success(`已保存：${saved}`)
  } catch (error) {
    message.error(error instanceof Error ? error.message : String(error))
  }
}

async function copyResultImage() {
  if (!result.value) return
  try {
    let pngBlob = result.value.blob
    if (pngBlob.type !== 'image/png') {
      const bmp = await createImageBitmap(pngBlob)
      const canvas = document.createElement('canvas')
      canvas.width = bmp.width
      canvas.height = bmp.height
      canvas.getContext('2d')?.drawImage(bmp, 0, 0)
      bmp.close()
      const converted = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, 'image/png'))
      if (converted) pngBlob = converted
    }
    await navigator.clipboard.write([new ClipboardItem({ 'image/png': pngBlob })])
    message.success('已复制图片到剪贴板，可直接粘贴使用')
  } catch (error) {
    message.error(`复制失败：${error instanceof Error ? error.message : String(error)}`)
  }
}

function openPreview(which: 'source' | 'result') {
  previewWhich.value = which
  previewZoom.value = 1
  previewBg.value = props.mode === 'cutout' && which === 'result' && !bgColor.value ? 'checker' : 'dark'
  previewOpen.value = true
}

function adjustZoom(delta: number) {
  previewZoom.value = Math.max(0.25, Math.min(4, Number((previewZoom.value + delta).toFixed(2))))
}

function onPreviewWheel(event: WheelEvent) {
  event.preventDefault()
  adjustZoom(event.deltaY < 0 ? 0.15 : -0.15)
}

let benchActive = true

function onKeyDown(event: KeyboardEvent) {
  if (!benchActive || !previewOpen.value) return
  if (event.key === 'Escape') previewOpen.value = false
  else if (event.key === '+' || event.key === '=') adjustZoom(0.25)
  else if (event.key === '-') adjustZoom(-0.25)
  else if (event.key === '0') previewZoom.value = 1
}

onMounted(() => {
  benchActive = true
  window.addEventListener('keydown', onKeyDown)
})
onActivated(() => {
  benchActive = true
})
onDeactivated(() => {
  benchActive = false
})
onUnmounted(() => {
  benchActive = false
  window.removeEventListener('keydown', onKeyDown)
  if (source.value?.url) URL.revokeObjectURL(source.value.url)
  clearResult()
})

function formatSize(bytes: number) {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(bytes >= 10240 ? 0 : 1)} KB`
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`
}

defineExpose({ addPaths })
</script>

<template>
  <section class="bench">
    <header>
      <h2>{{ title }}</h2>
      <p>{{ hint }}</p>
    </header>
    <div
      class="drop"
      :class="{ over: dragging, compact: !!source }"
      role="button"
      tabindex="0"
      @click="fileInput?.click()"
      @keydown.enter.prevent="fileInput?.click()"
      @keydown.space.prevent="fileInput?.click()"
      @dragenter.prevent="dragging = true"
      @dragover.prevent="dragging = true"
      @dragleave.prevent="dragging = false"
      @drop.prevent="dragging = false; takeFiles($event.dataTransfer?.files)"
    >
      <ToolUploadArt v-if="!source" />
      <strong>{{ source ? '点击或拖入图片以替换' : '点击选择图片，或拖到这里' }}</strong>
    </div>
    <input
      ref="fileInput"
      class="file-input"
      type="file"
      accept="image/*"
      @change="takeFiles(($event.target as HTMLInputElement).files); ($event.target as HTMLInputElement).value = ''"
    />

    <div v-if="source" class="controls-card">
      <div class="controls">
        <template v-if="mode === 'compress'">
          <label>
            质量 {{ quality }}
            <input v-model.number="quality" type="range" min="40" max="95" />
          </label>
          <label>
            最长边 {{ maxEdge }} px
            <input v-model.number="maxEdge" type="range" min="480" max="3840" step="80" />
          </label>
        </template>
        <template v-else>
          <div class="seg-group">
            <span>抠图模式</span>
            <div class="segs">
              <button type="button" :class="{ on: edgeConnected }" @click="edgeConnected = true">边缘连通（推荐）</button>
              <button type="button" :class="{ on: !edgeConnected }" @click="edgeConnected = false">全局同色</button>
            </div>
          </div>
          <label>
            容差 {{ tolerance }}
            <input v-model.number="tolerance" type="range" min="8" max="90" />
          </label>
          <label>
            边缘柔化 {{ feather }}px
            <input v-model.number="feather" type="range" min="0" max="3" step="1" />
          </label>
          <label class="chk">
            <input v-model="trimEmpty" type="checkbox" />
            自动裁切留白
          </label>
        </template>
        <button type="button" class="go" :disabled="busy" @click="run">{{ busy ? '处理中…' : '开始处理' }}</button>
      </div>

      <div v-if="mode === 'cutout'" class="bg-row">
        <span>导出背景：</span>
        <button
          v-for="item in BG_PRESETS"
          :key="item.label"
          type="button"
          class="bg-chip"
          :class="{ on: bgColor === item.value }"
          @click="bgColor = item.value"
        >
          <i class="swatch" :class="{ checker: !item.value }" :style="item.value ? { background: item.value } : undefined" />
          {{ item.label }}
        </button>
      </div>
    </div>

    <div v-if="source" class="pair">
      <figure class="img-card" title="点击放大查看" @click="openPreview('source')">
        <div class="img-wrap">
          <img :src="source.url" alt="" />
          <span class="zoom-badge"><NIcon :size="14"><ExpandOutline /></NIcon> 放大</span>
        </div>
        <figcaption>原图 {{ formatSize(source.size) }}</figcaption>
      </figure>
      <figure
        v-if="result"
        class="img-card"
        :class="{ checker: mode === 'cutout' && !bgColor }"
        title="点击放大查看"
        @click="openPreview('result')"
      >
        <div class="img-wrap">
          <img :src="result.url" alt="" />
          <span class="zoom-badge"><NIcon :size="14"><ExpandOutline /></NIcon> 放大</span>
        </div>
        <figcaption>{{ result.note }} · {{ formatSize(result.size) }}</figcaption>
      </figure>
    </div>

    <div v-if="result" class="foot-actions">
      <button type="button" class="save" @click="save">
        <NIcon :size="16"><DownloadOutline /></NIcon>
        下载
      </button>
      <button type="button" class="save ghost" @click="copyResultImage">
        <NIcon :size="16"><CopyOutline /></NIcon>
        复制图片
      </button>
      <button type="button" class="save ghost" @click="openPreview('result')">
        <NIcon :size="16"><ExpandOutline /></NIcon>
        放大查看
      </button>
    </div>

    <!-- 全屏放大预览弹窗 -->
    <div v-if="previewOpen" class="lightbox" @click.self="previewOpen = false">
      <div class="lb-bar">
        <div class="lb-group">
          <button
            type="button"
            class="lb-btn"
            :class="{ on: previewWhich === 'source' }"
            @click="previewWhich = 'source'"
          >
            原图
          </button>
          <button
            v-if="result"
            type="button"
            class="lb-btn"
            :class="{ on: previewWhich === 'result' }"
            @click="previewWhich = 'result'"
          >
            处理结果
          </button>
        </div>

        <div class="lb-group">
          <button type="button" class="lb-btn" title="缩小 (-)" @click="adjustZoom(-0.25)">
            <NIcon :size="15"><RemoveOutline /></NIcon>
          </button>
          <span class="lb-zoom">{{ Math.round(previewZoom * 100) }}%</span>
          <button type="button" class="lb-btn" title="放大 (+)" @click="adjustZoom(0.25)">
            <NIcon :size="15"><AddOutline /></NIcon>
          </button>
          <button type="button" class="lb-btn" @click="previewZoom = 1">100%</button>
        </div>

        <div class="lb-group">
          <button type="button" class="lb-btn" :class="{ on: previewBg === 'checker' }" @click="previewBg = 'checker'">
            网格
          </button>
          <button type="button" class="lb-btn" :class="{ on: previewBg === 'dark' }" @click="previewBg = 'dark'">
            深底
          </button>
          <button type="button" class="lb-btn" :class="{ on: previewBg === 'light' }" @click="previewBg = 'light'">
            白底
          </button>
          <button type="button" class="lb-btn close" title="关闭 (Esc)" @click="previewOpen = false">
            <NIcon :size="18"><CloseOutline /></NIcon>
          </button>
        </div>
      </div>

      <div class="lb-stage" :class="previewBg" @wheel="onPreviewWheel" @click.self="previewOpen = false">
        <img
          :src="previewUrl"
          alt="放大预览"
          :style="{ transform: `scale(${previewZoom})` }"
        />
      </div>
      <div class="lb-tip">滚轮缩放 · 点击顶部按钮快速对比原图与抠图细节 · 按 Esc 关闭</div>
    </div>
  </section>
</template>

<style scoped>
.bench {
  min-width: 0;
  padding: 22px 28px 28px;
  overflow: auto;
}

header h2 {
  margin: 0;
  font-size: 18px;
  font-weight: 600;
}

header p {
  margin: 4px 0 16px;
  font-size: 13px;
  color: var(--xb-text-muted);
}

.drop {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 6px;
  padding: 28px 16px;
  border: 1px dashed rgba(0, 0, 0, 0.14);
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
  color: var(--xb-text);
}

.file-input {
  display: none;
}

.controls-card {
  margin-top: 16px;
  padding: 14px 16px;
  border: 1px solid var(--xb-border);
  border-radius: 12px;
  background: var(--xb-surface);
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.controls {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-end;
  gap: 16px;
}

.controls label {
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 12px;
  color: var(--xb-text-secondary);
}

.controls label.chk {
  flex-direction: row;
  align-items: center;
  gap: 6px;
  height: 34px;
  cursor: pointer;
  color: var(--xb-text);
}

.seg-group {
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 12px;
  color: var(--xb-text-secondary);
}

.segs {
  display: inline-flex;
  border: 1px solid var(--xb-border);
  border-radius: 8px;
  overflow: hidden;
}

.segs button {
  height: 30px;
  padding: 0 11px;
  border: 0;
  background: var(--xb-bg);
  color: var(--xb-text-secondary);
  font-size: 12px;
  cursor: pointer;
}

.segs button.on {
  background: var(--xb-primary);
  color: var(--xb-on-primary, #fff);
  font-weight: 600;
}

.bg-row {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
  padding-top: 10px;
  border-top: 1px dashed var(--xb-border);
  font-size: 12px;
  color: var(--xb-text-muted);
}

.bg-chip {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 28px;
  padding: 0 10px;
  border: 1px solid var(--xb-border);
  border-radius: 999px;
  background: var(--xb-bg);
  color: var(--xb-text-secondary);
  font-size: 12px;
  cursor: pointer;
}

.bg-chip.on {
  border-color: var(--xb-primary);
  color: var(--xb-text);
  font-weight: 600;
}

.swatch {
  width: 12px;
  height: 12px;
  border-radius: 50%;
  border: 1px solid rgba(0, 0, 0, 0.15);
  display: inline-block;
}

.swatch.checker {
  background-image: linear-gradient(45deg, #ccc 25%, transparent 25%), linear-gradient(-45deg, #ccc 25%, transparent 25%),
    linear-gradient(45deg, transparent 75%, #ccc 75%), linear-gradient(-45deg, transparent 75%, #ccc 75%);
  background-size: 8px 8px;
  background-position: 0 0, 0 4px, 4px -4px, -4px 0;
}

.go,
.save {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 34px;
  padding: 0 16px;
  border: 0;
  border-radius: 8px;
  background: var(--xb-primary);
  color: var(--xb-on-primary, #fff);
  font-size: 13px;
  cursor: pointer;
}

.save.ghost {
  border: 1px solid var(--xb-border);
  background: var(--xb-surface);
  color: var(--xb-text);
}

.save.ghost:hover {
  border-color: var(--xb-primary);
}

.go:disabled {
  opacity: 0.55;
  cursor: not-allowed;
}

.pair {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(240px, 320px));
  gap: 14px;
  margin-top: 16px;
}

figure.img-card {
  margin: 0;
  padding: 10px;
  border: 1px solid var(--xb-border);
  border-radius: 10px;
  background: var(--xb-surface);
  cursor: zoom-in;
  transition: box-shadow 0.15s ease, transform 0.15s ease;
}

figure.img-card:hover {
  transform: translateY(-1px);
  box-shadow: 0 6px 18px -6px rgba(0, 0, 0, 0.12);
}

.img-wrap {
  position: relative;
}

.zoom-badge {
  position: absolute;
  right: 8px;
  bottom: 8px;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 3px 8px;
  border-radius: 999px;
  background: rgba(17, 24, 39, 0.72);
  color: #fff;
  font-size: 11px;
  opacity: 0;
  transition: opacity 0.15s ease;
}

figure.img-card:hover .zoom-badge {
  opacity: 1;
}

figure img {
  display: block;
  width: 100%;
  height: 240px;
  object-fit: contain;
  border-radius: 6px;
}

figure.checker img {
  background-image: linear-gradient(45deg, #e2e5ea 25%, transparent 25%), linear-gradient(-45deg, #e2e5ea 25%, transparent 25%),
    linear-gradient(45deg, transparent 75%, #e2e5ea 75%), linear-gradient(-45deg, transparent 75%, #e2e5ea 75%);
  background-size: 16px 16px;
  background-position: 0 0, 0 8px, 8px -8px, -8px 0;
}

figcaption {
  margin-top: 8px;
  font-size: 12px;
  color: var(--xb-text-muted);
}

.foot-actions {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-top: 14px;
  flex-wrap: wrap;
}

/* Lightbox */
.lightbox {
  position: fixed;
  inset: 0;
  z-index: 5000;
  background: rgba(15, 18, 24, 0.84);
  backdrop-filter: blur(6px);
  display: flex;
  flex-direction: column;
}

.lb-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 12px 20px;
  background: rgba(17, 24, 39, 0.86);
  border-bottom: 1px solid rgba(255, 255, 255, 0.1);
}

.lb-group {
  display: flex;
  align-items: center;
  gap: 6px;
}

.lb-btn {
  height: 30px;
  padding: 0 10px;
  border: 1px solid rgba(255, 255, 255, 0.16);
  border-radius: 7px;
  background: rgba(255, 255, 255, 0.08);
  color: #e5e7eb;
  font-size: 12px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
}

.lb-btn:hover {
  background: rgba(255, 255, 255, 0.16);
}

.lb-btn.on {
  background: #ffffff;
  color: #111827;
  border-color: #ffffff;
  font-weight: 600;
}

.lb-btn.close {
  margin-left: 6px;
  padding: 0 8px;
}

.lb-zoom {
  min-width: 48px;
  text-align: center;
  font-size: 12px;
  color: #f3f4f6;
  font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
}

.lb-stage {
  flex: 1;
  min-height: 0;
  overflow: auto;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 24px;
}

.lb-stage.checker {
  background-color: #f3f4f6;
  background-image: linear-gradient(45deg, #d8dce3 25%, transparent 25%), linear-gradient(-45deg, #d8dce3 25%, transparent 25%),
    linear-gradient(45deg, transparent 75%, #d8dce3 75%), linear-gradient(-45deg, transparent 75%, #d8dce3 75%);
  background-size: 20px 20px;
  background-position: 0 0, 0 10px, 10px -10px, -10px 0;
}

.lb-stage.dark {
  background: #14171f;
}

.lb-stage.light {
  background: #ffffff;
}

.lb-stage img {
  max-width: 86vw;
  max-height: 74vh;
  object-fit: contain;
  transform-origin: center center;
  transition: transform 0.12s ease;
  user-select: none;
}

.lb-tip {
  padding: 8px 16px;
  text-align: center;
  font-size: 12px;
  color: rgba(255, 255, 255, 0.65);
  background: rgba(17, 24, 39, 0.86);
}
</style>
