<script setup lang="ts">
import { computed, ref, shallowRef, watch } from 'vue'
import {
  ArrowDownOutline,
  ArrowUpOutline,
  CheckmarkCircleOutline,
  CloudUploadOutline,
  DownloadOutline,
  FolderOpenOutline,
  TrashOutline,
} from '@vicons/ionicons5'
import { NButton, NIcon, NInput, NInputNumber, NSelect, NTag, useMessage } from 'naive-ui'
import { pickFile, readLocalBytes } from '@/api'
import {
  exportPdfImagesToFolder,
  imagesToPdf,
  mergeOrSplitPdfs,
  pdfToImages,
  pdfToWord,
  wordToPdf,
  type ConvertOutput,
  type RenderedPdfPage,
} from '@/utils/fileConvert'
import { downloadBlob } from '@/utils/mediaTools'

export type FileToolMode = 'pdf-word' | 'word-pdf' | 'img-pdf' | 'pdf-img' | 'pdf-merge'

interface QueuedFile {
  id: string
  file: File
  localPath?: string
}

const props = defineProps<{ mode: FileToolMode }>()
const message = useMessage()
const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window

const dragging = ref(false)
const busy = ref(false)
const progressText = ref('')
const fileInput = ref<HTMLInputElement | null>(null)
const pickedName = ref('')
const lastResult = ref<ConvertOutput | null>(null)

// 多文件队列（img-pdf / pdf-merge）
const queue = ref<QueuedFile[]>([])
// 图片转 PDF 参数
const pageMode = ref<'a4' | 'fit'>('a4')
const marginPt = ref(24)
// PDF 转图片参数与结果
const imgFormat = ref<'png' | 'jpeg'>('png')
const imgScale = ref<number>(2)
const renderedPages = shallowRef<RenderedPdfPage[]>([])
// PDF 合并/拆分 页码范围
const pageRange = ref('')
let runSeq = 0

const isMultiMode = computed(() => props.mode === 'img-pdf' || props.mode === 'pdf-merge')

const title = computed(() => {
  switch (props.mode) {
    case 'pdf-word':
      return 'PDF 转 Word'
    case 'word-pdf':
      return 'Word 转 PDF'
    case 'img-pdf':
      return '图片转 PDF'
    case 'pdf-img':
      return 'PDF 转图片'
    case 'pdf-merge':
      return 'PDF 合并 / 拆分'
  }
})

const hint = computed(() => {
  switch (props.mode) {
    case 'pdf-word':
      return '自动提取文字并识别标题层级生成 .docx；遇到扫描件或图片型 PDF 时自动转为高清图片保真嵌入，不会报错。'
    case 'word-pdf':
      return '支持 .docx / .doc：本机装有 LibreOffice 时自动启用高保真原生转换，否则使用内置防截字智能分页引擎。'
    case 'img-pdf':
      return '选择或拖入多张图片（JPG / PNG / WebP），支持调整顺序并合并导出为一份 PDF。'
    case 'pdf-img':
      return '将 PDF 逐页渲染为高清 PNG / JPG 图片，支持预览、单页保存或一键导出全部页面到文件夹。'
    case 'pdf-merge':
      return '拖入多个 PDF 可合并为一份；只放 1 个 PDF 时可输入页码范围（如 1-3, 5）进行拆分提取。'
  }
})

const accept = computed(() => {
  switch (props.mode) {
    case 'pdf-word':
    case 'pdf-img':
    case 'pdf-merge':
      return '.pdf,application/pdf'
    case 'word-pdf':
      return '.docx,.doc,application/vnd.openxmlformats-officedocument.wordprocessingml.document,application/msword'
    case 'img-pdf':
      return 'image/png,image/jpeg,image/webp,image/bmp,.png,.jpg,.jpeg,.webp,.bmp'
  }
})

function resetState() {
  runSeq += 1
  dragging.value = false
  busy.value = false
  progressText.value = ''
  pickedName.value = ''
  lastResult.value = null
  queue.value = []
  renderedPages.value = []
  pageRange.value = ''
}

watch(() => props.mode, resetState)

function matchesFile(name: string, type = '') {
  if (props.mode === 'pdf-word' || props.mode === 'pdf-img' || props.mode === 'pdf-merge') {
    return /\.pdf$/i.test(name) || type === 'application/pdf'
  }
  if (props.mode === 'word-pdf') {
    return /\.docx?$/i.test(name)
  }
  return /\.(png|jpe?g|webp|bmp)$/i.test(name) || type.startsWith('image/')
}

function formatSize(bytes: number) {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`
}

async function runSingleFile(file: File, localPath?: string) {
  if (busy.value) return
  if (!matchesFile(file.name, file.type)) {
    message.warning(
      props.mode === 'word-pdf'
        ? '请选择 .docx 或 .doc 文件'
        : '请选择有效的 PDF 文件',
    )
    return
  }
  const seq = ++runSeq
  pickedName.value = file.name
  lastResult.value = null
  renderedPages.value = []
  busy.value = true
  progressText.value = '准备中…'
  try {
    if (props.mode === 'pdf-word') {
      const res = await pdfToWord(file, (t) => {
        if (seq === runSeq) progressText.value = t
      })
      if (seq !== runSeq) return
      if (!res) {
        message.info('已取消保存')
      } else {
        lastResult.value = res
        message.success('转换并保存成功')
      }
      return
    }
    if (props.mode === 'word-pdf') {
      const res = await wordToPdf(file, localPath, (t) => {
        if (seq === runSeq) progressText.value = t
      })
      if (seq !== runSeq) return
      if (!res) {
        message.info('已取消保存')
      } else {
        lastResult.value = res
        message.success(`已通过「${res.engine}」转换保存`)
      }
      return
    }
    if (props.mode === 'pdf-img') {
      const pages = await pdfToImages(
        file,
        { format: imgFormat.value, scale: imgScale.value },
        (t) => {
          if (seq === runSeq) progressText.value = t
        },
      )
      if (seq !== runSeq) return
      renderedPages.value = pages
      message.success(`已渲染 ${pages.length} 页图片，可预览或一键导出`)
    }
  } catch (error) {
    if (seq === runSeq) message.error(error instanceof Error ? error.message : String(error))
  } finally {
    if (seq === runSeq) {
      busy.value = false
      progressText.value = ''
    }
  }
}

function appendQueueFiles(files: { file: File; localPath?: string }[]) {
  let added = 0
  for (const item of files) {
    if (!matchesFile(item.file.name, item.file.type)) continue
    queue.value.push({
      id: `${Date.now()}_${Math.random().toString(36).slice(2, 8)}`,
      file: item.file,
      localPath: item.localPath,
    })
    added += 1
  }
  if (!added && files.length) {
    message.warning(props.mode === 'img-pdf' ? '请选择 PNG / JPG / WebP 图片文件' : '请选择 PDF 文件')
  }
}

async function handleFileList(list: FileList | null | undefined) {
  if (!list || !list.length) return
  if (isMultiMode.value) {
    appendQueueFiles(Array.from(list).map((file) => ({ file })))
  } else {
    await runSingleFile(list[0])
  }
}

async function addPaths(paths: string[]) {
  if (!paths.length || busy.value) return
  const valid = paths.filter((p) => matchesFile(p))
  if (!valid.length) {
    message.warning('拖入的文件格式与当前工具不匹配')
    return
  }
  try {
    if (!isMultiMode.value) {
      const target = valid[0]
      const data = await readLocalBytes(target)
      const file = new File([new Uint8Array(data.bytes)], data.name)
      await runSingleFile(file, data.path)
      return
    }
    const loaded: { file: File; localPath: string }[] = []
    for (const p of valid) {
      const data = await readLocalBytes(p)
      loaded.push({
        file: new File([new Uint8Array(data.bytes)], data.name),
        localPath: data.path,
      })
    }
    appendQueueFiles(loaded)
  } catch (error) {
    message.error(error instanceof Error ? error.message : String(error))
  }
}

async function triggerPick() {
  if (busy.value) return
  // Word 转 PDF 在 Tauri 下优先用原生选文件，获取真实路径以启用 LibreOffice 高保真转换
  if (isTauri && props.mode === 'word-pdf') {
    try {
      const path = await pickFile({
        title: '选择 Word 文档',
        filter_name: 'Word 文档',
        extensions: ['docx', 'doc'],
      })
      if (!path) return
      await addPaths([path])
      return
    } catch {
      /* 回退普通文件选择器 */
    }
  }
  fileInput.value?.click()
}

function moveItem(index: number, delta: number) {
  const next = index + delta
  if (next < 0 || next >= queue.value.length) return
  const arr = [...queue.value]
  const [item] = arr.splice(index, 1)
  arr.splice(next, 0, item)
  queue.value = arr
}

function removeItem(id: string) {
  queue.value = queue.value.filter((item) => item.id !== id)
}

async function runQueueAction() {
  if (!queue.value.length || busy.value) return
  busy.value = true
  lastResult.value = null
  progressText.value = '正在处理…'
  try {
    const files = queue.value.map((q) => q.file)
    const res =
      props.mode === 'img-pdf'
        ? await imagesToPdf(files, { pageMode: pageMode.value, marginPt: marginPt.value }, (t) => {
            progressText.value = t
          })
        : await mergeOrSplitPdfs(files, pageRange.value, (t) => {
            progressText.value = t
          })
    if (!res) {
      message.info('已取消保存')
    } else {
      lastResult.value = res
      message.success('导出成功')
    }
  } catch (error) {
    message.error(error instanceof Error ? error.message : String(error))
  } finally {
    busy.value = false
    progressText.value = ''
  }
}

async function saveSinglePage(page: RenderedPdfPage) {
  try {
    const saved = await downloadBlob(page.blob, page.name)
    if (saved) message.success(`已保存 ${page.name}`)
  } catch (error) {
    message.error(error instanceof Error ? error.message : String(error))
  }
}

async function exportAllPages() {
  if (!renderedPages.value.length || busy.value) return
  busy.value = true
  progressText.value = '正在批量导出图片…'
  try {
    const dir = await exportPdfImagesToFolder(renderedPages.value)
    if (!dir) {
      message.info('已取消导出')
    } else {
      lastResult.value = {
        savedPath: dir,
        engine: 'PDF 逐页渲染',
        pages: renderedPages.value.length,
        detail: `已导出 ${renderedPages.value.length} 张 ${imgFormat.value.toUpperCase()} 图片`,
      }
      message.success(`已导出 ${renderedPages.value.length} 张图片`)
    }
  } catch (error) {
    message.error(error instanceof Error ? error.message : String(error))
  } finally {
    busy.value = false
    progressText.value = ''
  }
}

defineExpose({ addPaths })
</script>

<template>
  <section class="convert">
    <header>
      <h2>{{ title }}</h2>
      <p>{{ hint }}</p>
    </header>

    <!-- 工具专属选项栏 -->
    <div v-if="mode === 'pdf-img'" class="opts-bar">
      <div class="opt-item">
        <span>输出格式</span>
        <NSelect
          v-model:value="imgFormat"
          size="small"
          style="width: 100px"
          :options="[
            { label: 'PNG', value: 'png' },
            { label: 'JPG', value: 'jpeg' },
          ]"
        />
      </div>
      <div class="opt-item">
        <span>清晰度</span>
        <NSelect
          v-model:value="imgScale"
          size="small"
          style="width: 120px"
          :options="[
            { label: '标准 (1x)', value: 1 },
            { label: '高清 (2x)', value: 2 },
            { label: '超清 (3x)', value: 3 },
          ]"
        />
      </div>
    </div>

    <div v-if="mode === 'img-pdf'" class="opts-bar">
      <div class="opt-item">
        <span>页面尺寸</span>
        <NSelect
          v-model:value="pageMode"
          size="small"
          style="width: 140px"
          :options="[
            { label: 'A4 居中自适应', value: 'a4' },
            { label: '按原图尺寸', value: 'fit' },
          ]"
        />
      </div>
      <div v-if="pageMode === 'a4'" class="opt-item">
        <span>页边距 (pt)</span>
        <NInputNumber v-model:value="marginPt" size="small" :min="0" :max="80" style="width: 96px" />
      </div>
    </div>

    <div v-if="mode === 'pdf-merge' && queue.length === 1" class="opts-bar">
      <div class="opt-item" style="flex: 1">
        <span>提取页码范围</span>
        <NInput
          v-model:value="pageRange"
          size="small"
          placeholder="例如：1-3, 5, 7-9（留空表示保留全部页面）"
          style="max-width: 340px"
        />
      </div>
    </div>

    <!-- 上传 / 拖拽区 -->
    <div
      class="drop"
      :class="{ over: dragging, compact: isMultiMode && queue.length > 0 }"
      role="button"
      tabindex="0"
      @click="triggerPick"
      @keydown.enter.prevent="triggerPick"
      @dragenter.prevent="dragging = true"
      @dragover.prevent="dragging = true"
      @dragleave.prevent="dragging = false"
      @drop.prevent="dragging = false; handleFileList($event.dataTransfer?.files)"
    >
      <NIcon :size="28"><CloudUploadOutline /></NIcon>
      <strong>{{ busy ? progressText || '正在处理…' : isMultiMode ? '点击或拖入添加文件（支持多选）' : '点击或拖入文件' }}</strong>
      <span v-if="!isMultiMode && pickedName">{{ pickedName }}</span>
    </div>

    <input
      ref="fileInput"
      class="file-input"
      type="file"
      :accept="accept"
      :multiple="isMultiMode"
      @change="handleFileList(($event.target as HTMLInputElement).files); ($event.target as HTMLInputElement).value = ''"
    />

    <!-- 多文件队列 -->
    <div v-if="isMultiMode && queue.length" class="queue-box">
      <div class="queue-head">
        <span>已选 {{ queue.length }} 个文件</span>
        <div class="queue-actions">
          <NButton size="small" quaternary @click="queue = []">清空</NButton>
          <NButton size="small" type="primary" :loading="busy" @click="runQueueAction">
            {{ mode === 'img-pdf' ? '合成 PDF' : queue.length === 1 ? '拆分导出 PDF' : '合并导出 PDF' }}
          </NButton>
        </div>
      </div>
      <div class="queue-list">
        <div v-for="(item, idx) in queue" :key="item.id" class="queue-row">
          <span class="q-idx">{{ idx + 1 }}</span>
          <span class="q-name" :title="item.file.name">{{ item.file.name }}</span>
          <span class="q-size">{{ formatSize(item.file.size) }}</span>
          <div class="q-ops">
            <NButton size="tiny" quaternary :disabled="idx === 0" @click="moveItem(idx, -1)">
              <template #icon><NIcon><ArrowUpOutline /></NIcon></template>
            </NButton>
            <NButton size="tiny" quaternary :disabled="idx === queue.length - 1" @click="moveItem(idx, 1)">
              <template #icon><NIcon><ArrowDownOutline /></NIcon></template>
            </NButton>
            <NButton size="tiny" quaternary type="error" @click="removeItem(item.id)">
              <template #icon><NIcon><TrashOutline /></NIcon></template>
            </NButton>
          </div>
        </div>
      </div>
    </div>

    <!-- PDF 转图片预览列表 -->
    <div v-if="mode === 'pdf-img' && renderedPages.length" class="pages-box">
      <div class="queue-head">
        <span>共渲染 {{ renderedPages.length }} 页</span>
        <NButton size="small" type="primary" :loading="busy" @click="exportAllPages">
          <template #icon><NIcon><FolderOpenOutline /></NIcon></template>
          全部导出到文件夹
        </NButton>
      </div>
      <div class="pages-grid">
        <div v-for="p in renderedPages" :key="p.page" class="page-card">
          <img :src="p.dataUrl" :alt="p.name" />
          <div class="page-foot">
            <span>第 {{ p.page }} 页 · {{ p.width }}×{{ p.height }}</span>
            <NButton size="tiny" secondary @click="saveSinglePage(p)">
              <template #icon><NIcon><DownloadOutline /></NIcon></template>
              保存
            </NButton>
          </div>
        </div>
      </div>
    </div>

    <!-- 转换结果反馈卡 -->
    <div v-if="lastResult" class="result-card">
      <div class="result-top">
        <NIcon :size="18" color="#18a058"><CheckmarkCircleOutline /></NIcon>
        <strong>转换完成</strong>
        <NTag size="small" type="success" :bordered="false">{{ lastResult.engine }}</NTag>
      </div>
      <div v-if="lastResult.detail" class="result-detail">{{ lastResult.detail }}</div>
      <div class="result-path" :title="lastResult.savedPath">保存位置：{{ lastResult.savedPath }}</div>
    </div>
  </section>
</template>

<style scoped>
.convert {
  min-width: 0;
  padding: 22px 28px 28px;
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

.opts-bar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 16px;
  margin-bottom: 14px;
}

.opt-item {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 13px;
  color: var(--xb-text-secondary);
}

.drop {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 6px;
  padding: 40px 16px;
  border: 1px dashed rgba(0, 0, 0, 0.14);
  border-radius: 12px;
  background: var(--xb-surface);
  color: var(--xb-text-secondary);
  cursor: pointer;
  transition: border-color 0.15s, background 0.15s;
}

.drop.compact {
  padding: 20px 16px;
}

.drop.over {
  border-color: var(--xb-text-muted);
  background: var(--xb-primary-soft);
}

.drop strong {
  color: var(--xb-text);
}

.drop span {
  font-size: 12px;
  color: var(--xb-text-muted);
}

.file-input {
  display: none;
}

.queue-box,
.pages-box {
  margin-top: 16px;
  border: 1px solid rgba(0, 0, 0, 0.08);
  border-radius: 10px;
  background: var(--xb-surface);
  padding: 12px 14px;
}

.queue-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 10px;
  font-size: 13px;
  font-weight: 500;
}

.queue-actions {
  display: flex;
  align-items: center;
  gap: 8px;
}

.queue-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.queue-row {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 6px 10px;
  border-radius: 8px;
  background: rgba(0, 0, 0, 0.025);
  font-size: 13px;
}

.q-idx {
  width: 20px;
  text-align: center;
  color: var(--xb-text-muted);
  font-size: 12px;
}

.q-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.q-size {
  font-size: 12px;
  color: var(--xb-text-muted);
}

.q-ops {
  display: flex;
  align-items: center;
  gap: 2px;
}

.pages-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
  gap: 12px;
}

.page-card {
  border: 1px solid rgba(0, 0, 0, 0.08);
  border-radius: 8px;
  overflow: hidden;
  background: #fff;
}

.page-card img {
  display: block;
  width: 100%;
  height: 210px;
  object-fit: contain;
  background: #fafafa;
}

.page-foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 6px 8px;
  font-size: 12px;
  color: var(--xb-text-secondary);
  border-top: 1px solid rgba(0, 0, 0, 0.06);
}

.result-card {
  margin-top: 16px;
  padding: 12px 14px;
  border-radius: 10px;
  border: 1px solid rgba(24, 160, 88, 0.28);
  background: rgba(24, 160, 88, 0.06);
}

.result-top {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 13.5px;
}

.result-detail {
  margin-top: 4px;
  font-size: 12.5px;
  color: var(--xb-text-secondary);
}

.result-path {
  margin-top: 4px;
  font-size: 12px;
  color: var(--xb-text-muted);
  word-break: break-all;
}

html.dark .drop {
  border-color: rgba(255, 255, 255, 0.14);
}

html.dark .queue-box,
html.dark .pages-box,
html.dark .page-card {
  border-color: rgba(255, 255, 255, 0.1);
}

html.dark .queue-row {
  background: rgba(255, 255, 255, 0.04);
}
</style>
