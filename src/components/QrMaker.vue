<script setup lang="ts">
import { computed, onActivated, onDeactivated, onMounted, onUnmounted, ref, watch } from 'vue'
import {
  AppsOutline,
  ChevronBackOutline,
  ChevronForwardOutline,
  CloudUploadOutline,
  CopyOutline,
  DownloadOutline,
  ImageOutline,
  LinkOutline,
  MusicalNotesOutline,
  ScanOutline,
  TrashOutline,
} from '@vicons/ionicons5'
import { NButton, NIcon, NInput, NInputNumber, NModal, NSelect, useMessage } from 'naive-ui'
import QRCode from 'qrcode'
import { caoliaoAuthContext, caoliaoCreateFormQr, caoliaoUploadForQr, cloudUploadImage } from '@/api'
import {
  formCategories,
  formTemplates,
  type FormFieldDef,
  type FormFieldType,
} from '@/data/caoliaoFormCatalog'
import { buildCreateQrCodeUrl, type QrErrorCorrection, type QrImageFormat } from '@/utils/caoliaoQr'
import {
  clearCaoliaoApiKey,
  loadCaoliaoApiKey,
  loadCaoliaoBearer,
  saveCaoliaoApiKey,
} from '@/utils/caoliaoAuth'

type TabId = 'text' | 'url' | 'file' | 'image' | 'media' | 'form' | 'batch'

interface PendingFile {
  id: string
  file: File
  preview: string
  /** 已成功上传建码后的草料扫码链接，避免重复点击再建一条活码 */
  caoliaoUrl?: string
  caoliaoKind?: 'file' | 'image' | 'media'
  uploadSig?: string
}

function fileUploadSig(file: File) {
  return `${file.name}\0${file.size}\0${file.lastModified}`
}

interface MadeCode {
  id: string
  name: string
  payload: string
  image: string
}

const IMAGE_LIMIT = 30 * 1024 * 1024
const FILE_LIMIT = 50 * 1024 * 1024
const BATCH_LIMIT = 50

const tabs: Array<{ id: TabId; label: string }> = [
  { id: 'text', label: '文本' },
  { id: 'url', label: '网址' },
  { id: 'file', label: '文件' },
  { id: 'image', label: '图片' },
  { id: 'media', label: '音视频' },
  { id: 'form', label: '表单' },
  { id: 'batch', label: '批量生码' },
]

const QR_SETTINGS_KEY = 'xb-caoliao-qr-settings'

const sizeOptions = [
  { label: '256 px', value: 256 },
  { label: '400 px', value: 400 },
  { label: '512 px', value: 512 },
]

const eccOptions: Array<{ label: string; value: QrErrorCorrection }> = [
  { label: 'L（7%）', value: 'L' },
  { label: 'M（15%）', value: 'M' },
  { label: 'Q（25%）', value: 'Q' },
  { label: 'H（30%）', value: 'H' },
]

const formatOptions: Array<{ label: string; value: QrImageFormat }> = [
  { label: 'PNG', value: 'png' },
  { label: 'SVG', value: 'svg' },
]

const fieldTypeOptions: Array<{ label: string; value: FormFieldType }> = [
  { label: '单行文本', value: 'text' },
  { label: '多行文本', value: 'textarea' },
  { label: '数字', value: 'number' },
  { label: '日期', value: 'date' },
  { label: '单选', value: 'radio' },
  { label: '多选', value: 'checkbox' },
  { label: '图片', value: 'image' },
  { label: '附件', value: 'file' },
]

const message = useMessage()
const tab = ref<TabId>('text')
const text = ref('')
const url = ref('')
const caoliaoApiKey = ref('')
const caoliaoHasKey = ref(false)
const caoliaoKeyBusy = ref(false)
const formCategory = ref(formCategories[0])
const formPick = ref('activity-signup')
const blankName = ref('未命名表单')
const blankFields = ref<FormFieldDef[]>([
  { fieldId: 'name', name: '姓名', type: 'text', required: true },
  { fieldId: 'note', name: '备注', type: 'textarea' },
])
const formLink = ref('')
const visibleFormTemplates = computed(() =>
  formTemplates.filter((item) => item.categories.includes(formCategory.value)),
)
const formIsBlank = computed(() => formPick.value === 'blank')
const pickedForm = computed(() => formTemplates.find((item) => item.id === formPick.value) ?? null)
const activeFormFields = computed(() => (formIsBlank.value ? blankFields.value : (pickedForm.value?.fields ?? [])))
const activeFormName = computed(() => (formIsBlank.value ? blankName.value.trim() : (pickedForm.value?.name ?? '')))
const batchText = ref('')
const files = ref<PendingFile[]>([])
const dragging = ref(false)
const busy = ref(false)
const status = ref('')
const codes = ref<MadeCode[]>([])
const previewIndex = ref(0)
const showAllCodes = ref(false)
const activeCode = computed(() => codes.value[previewIndex.value] ?? null)
const fileInput = ref<HTMLInputElement | null>(null)
let dragDepth = 0

function loadQrSettings() {
  try {
    const raw = JSON.parse(localStorage.getItem(QR_SETTINGS_KEY) || '{}') as {
      size?: number
      ecc?: QrErrorCorrection
      format?: QrImageFormat
      border?: number
    }
    return {
      size: sizeOptions.some((o) => o.value === raw.size) ? (raw.size as number) : 400,
      ecc: (['L', 'M', 'Q', 'H'] as const).includes(raw.ecc as QrErrorCorrection) ? (raw.ecc as QrErrorCorrection) : 'M',
      format: (raw.format === 'svg' ? 'svg' : 'png') as QrImageFormat,
      border: typeof raw.border === 'number' ? Math.min(8, Math.max(0, raw.border)) : 2,
    }
  } catch {
    return { size: 400, ecc: 'M' as QrErrorCorrection, format: 'png' as QrImageFormat, border: 2 }
  }
}

const qrSize = ref(loadQrSettings().size)
const qrEcc = ref<QrErrorCorrection>(loadQrSettings().ecc)
const qrFormat = ref<QrImageFormat>(loadQrSettings().format)
const qrBorder = ref(loadQrSettings().border)

watch([qrSize, qrEcc, qrFormat, qrBorder], () => {
  localStorage.setItem(
    QR_SETTINGS_KEY,
    JSON.stringify({
      size: qrSize.value,
      ecc: qrEcc.value,
      format: qrFormat.value,
      border: qrBorder.value,
    }),
  )
  if (codes.value.length) {
    makeCodes(
      codes.value.map((item) => ({ name: item.name, payload: item.payload })),
      true,
    )
  }
})

const isUploadTab = computed(() => tab.value === 'image' || tab.value === 'file' || tab.value === 'media')
const canLivePreview = computed(() => tab.value === 'text' || tab.value === 'url')
const acceptsUpload = computed(() => isUploadTab.value)
const fileLimit = computed(() => (tab.value === 'image' ? IMAGE_LIMIT : FILE_LIMIT))
const acceptAttr = computed(() => {
  if (tab.value === 'image') return 'image/*'
  if (tab.value === 'media') return 'audio/*,video/*'
  return undefined
})
const dropHint = computed(() => {
  if (tab.value === 'image') return '点击、拖拽或粘贴图片，可多张，单张不超过 30MB'
  if (tab.value === 'media') return '点击、拖拽或粘贴音视频，可多个，单个不超过 50MB'
  return '点击、拖拽或粘贴文件，可多个，单个不超过 50MB'
})

watch(tab, () => {
  codes.value = []
  status.value = ''
  clearFiles()
})

let livePreviewTimer = 0
watch(
  [text, url, tab],
  () => {
    if (!canLivePreview.value) return
    window.clearTimeout(livePreviewTimer)
    livePreviewTimer = window.setTimeout(() => {
      void generate({ silent: true })
    }, 480)
  },
)

function matchesTab(file: File) {
  if (tab.value === 'image') return file.type.startsWith('image/') || /\.(png|jpe?g|gif|webp|bmp|svg|heic|avif)$/i.test(file.name)
  if (tab.value === 'media') return file.type.startsWith('audio/') || file.type.startsWith('video/') || /\.(mp3|wav|m4a|aac|flac|mp4|mov|webm|mkv)$/i.test(file.name)
  return true
}

function addFiles(list: FileList | File[] | null | undefined) {
  const incoming = Array.from(list || [])
  if (!incoming.length) return
  const next = [...files.value]
  let truncated = false
  for (const file of incoming) {
    if (!matchesTab(file)) {
      message.warning(`${file.name || '文件'} 不符合当前类型`)
      continue
    }
    if (file.size > fileLimit.value) {
      const max = tab.value === 'image' ? '30MB' : '50MB'
      message.warning(`${file.name} 超过 ${max}`)
      continue
    }
    if (next.length >= 20) {
      truncated = true
      continue
    }
    next.push({
      id: `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`,
      file,
      preview: file.type.startsWith('image/') ? URL.createObjectURL(file) : '',
    })
  }
  files.value = next
  if (truncated) message.warning('一次最多 20 个文件')
}

function removeFile(id: string) {
  const found = files.value.find((item) => item.id === id)
  if (found?.preview) URL.revokeObjectURL(found.preview)
  files.value = files.value.filter((item) => item.id !== id)
}

function setPendingCaoliaoUrl(pendingId: string, link: string, kind: 'file' | 'image' | 'media', sig: string) {
  files.value = files.value.map((item) =>
    item.id === pendingId ? { ...item, caoliaoUrl: link, caoliaoKind: kind, uploadSig: sig } : item,
  )
}

function clearFiles() {
  files.value.forEach((item) => {
    if (item.preview) URL.revokeObjectURL(item.preview)
  })
  files.value = []
}

function onDragEnter() {
  if (!acceptsUpload.value) return
  dragDepth += 1
  dragging.value = true
}

function onDragLeave() {
  dragDepth = Math.max(0, dragDepth - 1)
  if (!dragDepth) dragging.value = false
}

function onDrop(event: DragEvent) {
  dragDepth = 0
  dragging.value = false
  if (!acceptsUpload.value) return
  addFiles(event.dataTransfer?.files)
}

function onPaste(event: ClipboardEvent) {
  const pasted = Array.from(event.clipboardData?.files || [])
  if (!pasted.length) return
  if (!acceptsUpload.value) return
  event.preventDefault()
  addFiles(pasted)
}

function fileToBase64(file: File) {
  return new Promise<string>((resolve, reject) => {
    const reader = new FileReader()
    reader.onload = () => {
      const raw = String(reader.result || '')
      const comma = raw.indexOf(',')
      resolve(comma >= 0 ? raw.slice(comma + 1) : raw)
    }
    reader.onerror = () => reject(new Error(`读取 ${file.name} 失败`))
    reader.readAsDataURL(file)
  })
}

function qrImageUrl(payload: string) {
  return buildCreateQrCodeUrl({
    data: payload,
    size: qrSize.value,
    format: qrFormat.value,
    errorCorrection: qrEcc.value,
    border: qrBorder.value,
  })
}

function normalizeUrl(raw: string) {
  const value = raw.trim()
  if (!value) throw new Error('请输入网址')
  const withScheme = /^https?:\/\//i.test(value) ? value : `https://${value}`
  let parsed: URL
  try {
    parsed = new URL(withScheme)
  } catch {
    throw new Error('网址格式不正确')
  }
  if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') throw new Error('只支持 http 或 https')
  return parsed.toString()
}

function tryNormalizeUrl(raw: string) {
  try {
    return normalizeUrl(raw)
  } catch {
    return null
  }
}

async function uploadOne(
  file: File,
  pendingId: string,
  index: number,
  total: number,
) {
  const kind = tab.value === 'image' ? 'image' : tab.value === 'media' ? 'media' : 'file'
  const sig = fileUploadSig(file)
  const pending = files.value.find((item) => item.id === pendingId)
  if (pending?.caoliaoUrl && pending.uploadSig === sig && pending.caoliaoKind === kind) {
    return pending.caoliaoUrl
  }
  const data = await fileToBase64(file)
  const mime = file.type || 'application/octet-stream'
  const name = file.name || 'file'
  const bearer = await loadCaoliaoBearer()
  if (bearer) {
    status.value = `正在上传到草料 ${index}/${total}：${name}`
    const res = await caoliaoUploadForQr(bearer, name, mime, data, kind)
    const link = res.webUrl ?? (res as { web_url?: string }).web_url
    if (!link) {
      throw new Error('草料建码成功但未返回扫码链接')
    }
    setPendingCaoliaoUrl(pendingId, link, kind, sig)
    return link
  }
  status.value = `正在上传到云空间 ${index}/${total}：${name}`
  try {
    return await cloudUploadImage(name, mime, data)
  } catch (error) {
    const msg = error instanceof Error ? error.message : String(error)
    if (msg.includes('接口不存在') || msg.includes('连接云端服务失败')) {
      throw new Error('请先在上方填写并保存草料个人 API Key（读写权限，用于文件/图片/音视频上传）')
    }
    throw error
  }
}

async function refreshCaoliaoKeyState() {
  caoliaoHasKey.value = Boolean(await loadCaoliaoApiKey())
}

async function applyCaoliaoApiKey() {
  const key = caoliaoApiKey.value.trim()
  if (!key) {
    message.warning('请输入以 clk_ 开头的个人 API Key')
    return
  }
  if (!key.startsWith('clk_')) {
    message.warning('个人 API Key 一般以 clk_ 开头')
    return
  }
  caoliaoKeyBusy.value = true
  try {
    await caoliaoAuthContext(key)
    await saveCaoliaoApiKey(key)
    caoliaoHasKey.value = true
    caoliaoApiKey.value = ''
    message.success('草料 API Key 已保存')
  } catch (error) {
    message.error(error instanceof Error ? error.message : String(error))
  } finally {
    caoliaoKeyBusy.value = false
  }
}

async function removeCaoliaoApiKey() {
  await clearCaoliaoApiKey()
  caoliaoHasKey.value = false
  caoliaoApiKey.value = ''
  message.success('已清除草料 API Key')
}

function makeCodes(items: Array<{ name: string; payload: string }>, reuse = false) {
  const made: MadeCode[] = []
  for (let index = 0; index < items.length; index += 1) {
    const item = items[index]
    if (!item.payload || typeof item.payload !== 'string') {
      throw new Error(`「${item.name}」未获得有效扫码链接，请检查 API Key 或重试上传`)
    }
    if (item.payload.length > 900) {
      throw new Error(`「${item.name}」内容过长，草料接口建议不超过 900 字符`)
    }
    const prev = reuse ? codes.value[index] : undefined
    const nextImage = qrImageUrl(item.payload)
    if (prev && prev.payload === item.payload && prev.name === item.name && prev.image === nextImage) {
      made.push(prev)
      continue
    }
    made.push({
      id: prev?.id ?? `qr-${item.name}-${index}`,
      name: item.name,
      payload: item.payload,
      image: nextImage,
    })
  }
  codes.value = made
  if (!reuse) previewIndex.value = 0
  else if (previewIndex.value >= made.length) previewIndex.value = 0
}

function stepPreview(delta: number) {
  const total = codes.value.length
  if (total <= 1) return
  previewIndex.value = (previewIndex.value + delta + total) % total
}

function focusPreview(index: number) {
  previewIndex.value = index
  showAllCodes.value = false
}

async function generate(opts?: { silent?: boolean }) {
  const silent = opts?.silent ?? false
  if (!silent && busy.value) return
  const fail = (error: string) => {
    if (silent) return
    throw new Error(error)
  }
  const live = silent && canLivePreview.value
  busy.value = !silent
  status.value = ''
  try {
    if (tab.value === 'text') {
      const value = text.value.trim()
      if (!value) {
        if (silent) {
          codes.value = []
          return
        }
        return fail('请输入文本')
      }
      makeCodes([{ name: '文本', payload: value }], live)
    } else if (tab.value === 'url') {
      const payload = silent ? tryNormalizeUrl(url.value) : normalizeUrl(url.value)
      if (silent && !payload) return
      if (!silent && !url.value.trim()) throw new Error('请输入网址')
      if (!payload) throw new Error('网址格式不正确')
      makeCodes([{ name: '网址', payload }], live)
    } else if (tab.value === 'form') {
      const link = formLink.value.trim()
      if (link) {
        makeCodes([{ name: activeFormName.value || '表单', payload: normalizeUrl(link) }])
      } else {
        const bearer = await loadCaoliaoBearer()
        if (!bearer) throw new Error('请先在上方保存草料 API Key，表单会创建到你的草料账号')
        const name = activeFormName.value
        const fields = activeFormFields.value
        if (!name) throw new Error('请填写表单名称')
        if (!fields.length) throw new Error('请至少添加一个字段')
        status.value = `正在创建草料表单：${name}`
        const res = await caoliaoCreateFormQr(
          bearer,
          name,
          fields.map((item) => ({
            fieldId: item.fieldId,
            name: item.name,
            type: item.type,
            required: item.required,
            options: item.options,
          })),
        )
        const url = res.webUrl ?? (res as { web_url?: string }).web_url
        if (!url) throw new Error('表单已创建，但没有返回扫码链接')
        makeCodes([{ name, payload: url }])
      }
    } else if (tab.value === 'batch') {
      const lines = batchText.value
        .split(/\r?\n/)
        .map((line) => line.trim())
        .filter(Boolean)
      if (!lines.length) throw new Error('请按行填写要生成的内容')
      if (lines.length > BATCH_LIMIT) throw new Error(`一次最多 ${BATCH_LIMIT} 个`)
      makeCodes(lines.map((line, index) => ({ name: `第 ${index + 1} 个`, payload: line })))
    } else if (isUploadTab.value) {
      if (!files.value.length) throw new Error('请先添加文件')
      const uploaded: Array<{ name: string; payload: string }> = []
      const total = files.value.length
      for (let index = 0; index < total; index += 1) {
        const pending = files.value[index]
        const file = pending.file
        const link = await uploadOne(file, pending.id, index + 1, total)
        uploaded.push({ name: file.name || `文件 ${index + 1}`, payload: link })
      }
      makeCodes(uploaded)
    }
    status.value = codes.value.length > 1 ? `已生成 ${codes.value.length} 个二维码` : ''
  } catch (error) {
    if (!silent) message.error(error instanceof Error ? error.message : String(error))
    status.value = ''
  } finally {
    busy.value = false
  }
}

async function download(item: MadeCode) {
  const safeName = item.name.replace(/[\\/:*?"<>|]/g, '_')
  const ext = qrFormat.value === 'svg' ? 'svg' : 'png'
  if (qrFormat.value === 'svg') {
    const anchor = document.createElement('a')
    anchor.href = item.image
    anchor.download = `${safeName}.${ext}`
    anchor.rel = 'noopener'
    anchor.target = '_blank'
    anchor.click()
    return
  }
  const dataUrl = await QRCode.toDataURL(item.payload, {
    errorCorrectionLevel: qrEcc.value,
    margin: qrBorder.value,
    width: qrSize.value,
    color: { dark: '#111111', light: '#ffffff' },
  })
  const anchor = document.createElement('a')
  anchor.href = dataUrl
  anchor.download = `${safeName}.${ext}`
  anchor.click()
}

async function downloadAll() {
  for (const item of codes.value) {
    download(item)
    await new Promise((resolve) => window.setTimeout(resolve, 180))
  }
}

async function copyPayload(item: MadeCode) {
  try {
    await navigator.clipboard.writeText(item.payload)
    message.success('已复制内容')
  } catch {
    message.error('复制失败')
  }
}

async function copyImageLink(item: MadeCode) {
  try {
    await navigator.clipboard.writeText(item.image)
    message.success('已复制草料图片链接')
  } catch {
    message.error('复制失败')
  }
}

function formatSize(bytes: number) {
  if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`
}

function fieldTypeLabel(type: FormFieldType) {
  return fieldTypeOptions.find((item) => item.value === type)?.label ?? type
}

function pickFormCategory(name: string) {
  formCategory.value = name
  if (formPick.value === 'blank') return
  const list = formTemplates.filter((item) => item.categories.includes(name))
  if (!list.some((item) => item.id === formPick.value)) formPick.value = list[0]?.id ?? 'blank'
}

function addBlankField() {
  const index = blankFields.value.length + 1
  blankFields.value = [...blankFields.value, { fieldId: `f${index}`, name: '', type: 'text' }]
}

function removeBlankField(fieldId: string) {
  blankFields.value = blankFields.value.filter((item) => item.fieldId !== fieldId)
}

onMounted(() => {
  window.addEventListener('paste', onPaste)
  void refreshCaoliaoKeyState()
})
onActivated(() => {
  window.addEventListener('paste', onPaste)
})
onDeactivated(() => {
  window.removeEventListener('paste', onPaste)
})
onUnmounted(() => {
  window.removeEventListener('paste', onPaste)
  window.clearTimeout(livePreviewTimer)
  clearFiles()
})
</script>

<template>
  <div class="maker">
    <header class="head">
      <div>
        <h2>
          <NIcon :size="18"><ScanOutline /></NIcon>
          二维码
        </h2>
      </div>
    </header>

    <p class="official-tip" role="note">
      本工具仅提供便捷使用草料公开接口，若有付费或企业需求，请支持
      <a href="https://cli.im/" target="_blank" rel="noopener noreferrer">草料二维码官方正版</a>
      。文件/图片/音视频需填写草料个人 API Key（读写权限）。
    </p>

    <div class="caoliao-auth">
      <span class="auth-label">草料 API Key</span>
      <template v-if="caoliaoHasKey">
        <span class="auth-ok">当前已配置密钥</span>
        <NButton size="small" quaternary @click="removeCaoliaoApiKey">清除</NButton>
      </template>
      <template v-else>
        <NInput
          v-model:value="caoliaoApiKey"
          class="api-key-input"
          type="password"
          show-password-on="click"
          placeholder="clk_ 开头的个人 Key"
        />
        <NButton size="small" type="primary" :loading="caoliaoKeyBusy" @click="applyCaoliaoApiKey">保存</NButton>
        <a href="https://console.cli.im/setting/personalApiKey" target="_blank" rel="noopener noreferrer">创建 Key</a>
      </template>
    </div>

    <div class="qr-settings">
      <label class="setting">
        <span>尺寸</span>
        <NSelect v-model:value="qrSize" :options="sizeOptions" size="small" style="width: 108px" />
      </label>
      <label class="setting">
        <span>纠错</span>
        <NSelect v-model:value="qrEcc" :options="eccOptions" size="small" style="width: 124px" />
      </label>
      <label class="setting">
        <span>格式</span>
        <NSelect v-model:value="qrFormat" :options="formatOptions" size="small" style="width: 92px" />
      </label>
      <label class="setting">
        <span>边框</span>
        <NInputNumber v-model:value="qrBorder" :min="0" :max="8" size="small" style="width: 88px" />
      </label>
    </div>

    <div class="tabs" role="tablist">
      <button
        v-for="item in tabs"
        :key="item.id"
        type="button"
        role="tab"
        :class="{ on: tab === item.id }"
        :aria-selected="tab === item.id"
        @click="tab = item.id"
      >
        {{ item.label }}
      </button>
    </div>

    <div class="work">
      <section class="editor">
        <template v-if="tab === 'text'">
          <label for="qr-text">文本内容</label>
          <textarea id="qr-text" v-model="text" placeholder="输入要写进二维码的文字，输入后右侧实时预览" />
          <p class="note">静态码：内容编码在图案中，扫码直接显示文字，走草料生成接口。</p>
        </template>

        <template v-else-if="tab === 'url'">
          <label for="qr-url">网址</label>
          <textarea id="qr-url" v-model="url" placeholder="https://example.com" />
          <p class="note">没有写 http 时会自动补上 https。二维码里就是这个网址本身。</p>
        </template>

        <template v-else-if="tab === 'form'">
          <div class="form-pane">
          <div class="form-cats">
            <button
              v-for="name in formCategories"
              :key="name"
              type="button"
              class="chip"
              :class="{ on: formCategory === name }"
              @click="pickFormCategory(name)"
            >
              {{ name }}
            </button>
          </div>
          <div class="form-grid">
            <button type="button" class="form-card" :class="{ on: formIsBlank }" @click="formPick = 'blank'">
              <strong>新建空白表单</strong>
              <span>自己加字段，再生成可填写的活码</span>
            </button>
            <button
              v-for="item in visibleFormTemplates"
              :key="item.id"
              type="button"
              class="form-card"
              :class="{ on: formPick === item.id }"
              @click="formPick = item.id"
            >
              <strong>{{ item.name }}</strong>
              <span>{{ item.desc }}</span>
              <em>共 {{ item.fields.length }} 个字段</em>
            </button>
          </div>
          <div v-if="formIsBlank" class="blank-form">
            <label for="qr-blank-name">表单名称</label>
            <input id="qr-blank-name" v-model="blankName" type="text" placeholder="例如：门岗登记" />
            <div v-for="item in blankFields" :key="item.fieldId" class="blank-field">
              <input v-model="item.name" type="text" placeholder="字段名称" />
              <NSelect v-model:value="item.type" :options="fieldTypeOptions" size="small" style="width: 120px" />
              <input
                v-if="item.type === 'radio' || item.type === 'checkbox'"
                :value="(item.options || []).join('，')"
                type="text"
                placeholder="选项用逗号分隔"
                @input="item.options = ($event.target as HTMLInputElement).value.split(/[,，]/).map((part) => part.trim()).filter(Boolean)"
              />
              <button type="button" @click="removeBlankField(item.fieldId)">删除</button>
            </div>
            <button type="button" class="chip" @click="addBlankField">添加字段</button>
          </div>
          <ul v-else-if="pickedForm" class="form-fields">
            <li v-for="item in pickedForm.fields" :key="item.fieldId">
              <span>{{ item.name }}</span>
              <em>{{ fieldTypeLabel(item.type) }}{{ item.required ? ' · 必填' : '' }}</em>
            </li>
          </ul>
          <label for="qr-form-link">已有表单链接（可选）</label>
          <input id="qr-form-link" v-model="formLink" type="url" placeholder="填写后直接把这个链接做成二维码，不再新建表单" />
          <p class="note">
            选中模板后点生成，会用 API Key 在草料创建可填写表单并生成活码。一句话生成、上传文件或图片建表仍在
            <a href="https://console.cli.im/record/template" target="_blank" rel="noopener noreferrer">草料模板库</a>
            。
          </p>
          </div>
        </template>

        <template v-else-if="tab === 'batch'">
          <label for="qr-batch">一行一个</label>
          <textarea id="qr-batch" v-model="batchText" placeholder="会议室 A&#10;https://example.com/a&#10;桌号 12" />
          <p class="note">每行生成一个二维码，一次最多 50 个。</p>
        </template>

        <template v-else-if="isUploadTab">
          <div
            class="drop"
            :class="{ over: dragging }"
            role="button"
            tabindex="0"
            @click="fileInput?.click()"
            @keydown.enter.prevent="fileInput?.click()"
            @dragenter.prevent="onDragEnter"
            @dragover.prevent="dragging = true"
            @dragleave.prevent="onDragLeave"
            @drop.prevent="onDrop"
          >
            <NIcon :size="26"><CloudUploadOutline /></NIcon>
            <strong>{{ dropHint }}</strong>
          </div>
          <input
            ref="fileInput"
            class="file-input"
            type="file"
            multiple
            :accept="acceptAttr"
            @change="addFiles(($event.target as HTMLInputElement).files); ($event.target as HTMLInputElement).value = ''"
          />
          <ul v-if="files.length" class="file-list">
            <li v-for="item in files" :key="item.id">
              <img v-if="item.preview" :src="item.preview" alt="" />
              <NIcon v-else :size="16"><component :is="tab === 'media' ? MusicalNotesOutline : tab === 'image' ? ImageOutline : LinkOutline" /></NIcon>
              <span class="file-name">{{ item.file.name }}</span>
              <em>{{ formatSize(item.file.size) }}</em>
              <button type="button" title="移除" @click="removeFile(item.id)">
                <NIcon :size="14"><TrashOutline /></NIcon>
              </button>
            </li>
          </ul>
          <p v-if="tab === 'file'" class="note">需已保存草料 API Key：上传并建码，二维码为官方扫码链接（单文件 ≤20MB）。</p>
          <p v-else-if="tab === 'image'" class="note">需已保存草料 API Key；图案仍由 2dcode 接口生成。</p>
          <p v-else class="note">mp3 等音频会先转成 mp4 再上传。草料只接收 mp4、mov、avi、flv、webm，单文件 ≤20MB。</p>
        </template>

        <div class="actions">
          <NButton type="primary" :loading="busy" @click="generate()">
            {{ canLivePreview ? '刷新预览' : '生成二维码' }}
          </NButton>
          <span v-if="status">{{ status }}</span>
        </div>
      </section>

      <aside class="preview">
        <div v-if="!activeCode" class="empty">
          <span class="mark" aria-hidden="true"><NIcon :size="22"><ScanOutline /></NIcon></span>
          <p>生成后在这里预览和下载</p>
        </div>
        <template v-else>
          <div v-if="codes.length > 1" class="preview-bar">
            <strong>{{ previewIndex + 1 }} / {{ codes.length }}</strong>
            <div class="preview-bar-actions">
              <NButton size="small" quaternary @click="stepPreview(-1)">
                <template #icon><NIcon><ChevronBackOutline /></NIcon></template>
              </NButton>
              <NButton size="small" quaternary @click="stepPreview(1)">
                <template #icon><NIcon><ChevronForwardOutline /></NIcon></template>
              </NButton>
              <NButton size="small" @click="showAllCodes = true">
                <template #icon><NIcon><AppsOutline /></NIcon></template>
                全部二维码
              </NButton>
              <NButton size="small" @click="downloadAll">
                <template #icon><NIcon><DownloadOutline /></NIcon></template>
                全部下载
              </NButton>
            </div>
          </div>
          <div class="grid single">
            <article>
              <div class="qr-stage">
                <div class="qr-frame">
                  <img
                    :src="activeCode.image"
                    :width="qrSize"
                    :height="qrSize"
                    decoding="async"
                    :alt="`${activeCode.name} 的二维码`"
                  />
                </div>
              </div>
              <div class="preview-foot">
                <NButton type="primary" block class="download-main" @click="download(activeCode)">
                  <template #icon><NIcon><DownloadOutline /></NIcon></template>
                  下载图片
                </NButton>
                <p v-if="isUploadTab" class="payload-line payload-upload-only" :title="activeCode.payload">
                  <span class="payload-filename">{{ activeCode.name }}</span>
                </p>
                <p v-else class="payload-line" :title="activeCode.payload">
                  <span class="payload-label">{{ activeCode.name }}</span>
                  <span class="payload-value">{{ activeCode.payload }}</span>
                </p>
                <div class="code-actions">
                  <button type="button" @click="copyPayload(activeCode)">
                    <NIcon :size="14"><CopyOutline /></NIcon>
                    复制内容
                  </button>
                  <button type="button" @click="copyImageLink(activeCode)">
                    <NIcon :size="14"><LinkOutline /></NIcon>
                    图片链接
                  </button>
                </div>
              </div>
            </article>
          </div>
        </template>
      </aside>

      <NModal
        v-model:show="showAllCodes"
        preset="card"
        :title="`${codes.length} 个二维码`"
        style="width: min(920px, 92vw)"
        :bordered="false"
      >
        <div class="all-codes">
          <article v-for="(item, index) in codes" :key="item.id" :class="{ current: index === previewIndex }">
            <button type="button" class="all-codes-pick" @click="focusPreview(index)">
              <img :src="item.image" alt="" />
              <span>{{ item.name }}</span>
            </button>
            <div class="code-actions">
              <button type="button" @click="download(item)">
                <NIcon :size="14"><DownloadOutline /></NIcon>
                下载
              </button>
              <button type="button" @click="copyPayload(item)">
                <NIcon :size="14"><CopyOutline /></NIcon>
                复制
              </button>
            </div>
          </article>
        </div>
      </NModal>
    </div>
  </div>
</template>

<style scoped>
.maker {
  display: flex;
  flex-direction: column;
  gap: 14px;
  flex: 1;
  width: 100%;
  min-height: 0;
  padding: 22px 26px 28px;
  overflow: auto;
}

.head h2 {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  margin: 0;
  font-size: 20px;
  font-weight: 600;
}

.head p a,
.official-tip a {
  color: var(--xb-primary);
  text-decoration: none;
}

.head p a:hover,
.official-tip a:hover {
  text-decoration: underline;
}

.caoliao-auth {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px 12px;
  padding: 10px 14px;
  border: 1px solid var(--xb-border);
  border-radius: 10px;
  background: var(--xb-surface);
}

.caoliao-auth a {
  font-size: 12.5px;
  color: var(--xb-primary);
  text-decoration: none;
}

.caoliao-auth a:hover {
  text-decoration: underline;
}

.auth-ok {
  flex: 1;
  min-width: 160px;
  font-size: 13px;
  color: var(--xb-text-secondary);
}

.auth-label {
  font-size: 13px;
  font-weight: 600;
  color: var(--xb-text);
}

.api-key-input {
  flex: 1;
  min-width: 200px;
  max-width: 360px;
}

.official-tip {
  margin: 0;
  padding: 10px 14px;
  border: 1px solid color-mix(in srgb, var(--xb-primary) 22%, var(--xb-border));
  border-radius: 10px;
  background: color-mix(in srgb, var(--xb-primary) 6%, var(--xb-surface));
  font-size: 12.5px;
  line-height: 1.6;
  color: var(--xb-text-secondary);
}

.editor .note a {
  color: var(--xb-primary);
  text-decoration: none;
}

.editor .note a:hover {
  text-decoration: underline;
}

.download-main {
  margin: 0;
}

.chip.on {
  border-color: var(--xb-text);
  background: color-mix(in srgb, var(--xb-text) 10%, var(--xb-surface));
  color: var(--xb-text);
  font-weight: 600;
}

.qr-settings {
  display: flex;
  flex-wrap: wrap;
  gap: 12px 16px;
  padding: 10px 14px;
  border: 1px solid var(--xb-border);
  border-radius: 10px;
  background: var(--xb-surface);
}

.setting {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  font-size: 12.5px;
  color: var(--xb-text-muted);
}

.head p,
.note,
.payload,
.code-name {
  margin: 4px 0 0;
  color: var(--xb-text-muted);
  font-size: 13px;
  line-height: 1.6;
}

.tabs {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.tabs button,
.chip,
.code-actions button,
.file-list button {
  border: 1px solid var(--xb-border);
  background: var(--xb-surface);
  color: var(--xb-text-secondary);
  cursor: pointer;
}

.tabs button {
  height: 32px;
  padding: 0 12px;
  border-radius: 999px;
  font-size: 13px;
}

.tabs button.on {
  border-color: var(--xb-text);
  background: var(--xb-text);
  color: var(--xb-on-primary);
}

.work {
  display: grid;
  grid-template-columns: minmax(0, 1.15fr) minmax(0, 0.85fr);
  gap: 16px;
  flex: 1;
  min-height: 0;
  align-items: stretch;
}

.editor,
.preview {
  min-width: 0;
  min-height: 0;
  padding: 16px;
  border: 1px solid var(--xb-border);
  border-radius: 12px;
  background: var(--xb-surface);
}

.editor {
  display: flex;
  flex-direction: column;
  gap: 10px;
  height: 100%;
  min-height: 420px;
  overflow: hidden;
  box-sizing: border-box;
}

.editor .actions {
  margin-top: auto;
}

.editor label {
  font-size: 13px;
  font-weight: 600;
}

textarea,
input[type='url'],
input[type='text'],
input[type='tel'],
input[type='email'] {
  width: 100%;
  border: 1px solid var(--xb-border);
  border-radius: 10px;
  background: var(--xb-surface-inset);
  color: var(--xb-text);
  font: inherit;
  font-size: 14px;
}

textarea {
  flex: 1;
  min-height: 180px;
  resize: none;
  padding: 12px 14px;
  line-height: 1.5;
}

input[type='url'],
input[type='text'],
input[type='tel'],
input[type='email'] {
  height: 40px;
  padding: 0 12px;
}

textarea:focus,
input:focus {
  outline: 2px solid var(--xb-primary-border);
  border-color: var(--xb-text);
}

.chips {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.chip {
  height: 28px;
  padding: 0 10px;
  border-radius: 999px;
  font-size: 12px;
}

.chip.on {
  border-color: var(--xb-text);
  background: var(--xb-text);
  color: var(--xb-on-primary);
}

.form-pane {
  display: flex;
  flex-direction: column;
  gap: 12px;
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding-right: 4px;
}

.form-cats {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  flex-shrink: 0;
}

.form-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
  gap: 10px;
  flex-shrink: 0;
}

.form-card {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 4px;
  min-height: 96px;
  padding: 12px;
  border: 1px solid var(--xb-border);
  border-radius: 10px;
  background: var(--xb-surface);
  text-align: left;
}

.form-card.on {
  border-color: var(--xb-text);
}

.form-card strong {
  font-size: 13px;
}

.form-card span,
.form-card em,
.form-fields em {
  font-size: 12px;
  font-style: normal;
  line-height: 1.45;
  color: var(--xb-text-muted);
}

.form-card span {
  display: block;
}

.form-fields {
  display: flex;
  flex-direction: column;
  gap: 6px;
  flex-shrink: 0;
  margin: 0;
  padding: 0;
  list-style: none;
}

.form-fields li,
.blank-field {
  display: flex;
  align-items: center;
  gap: 8px;
}

.form-fields li span {
  flex: 1;
  min-width: 0;
}

.blank-form,
.blank-field {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.blank-field {
  flex-direction: row;
}

.blank-field input {
  flex: 1;
}

.chip:hover,
.code-actions button:hover,
.file-list button:hover {
  color: var(--xb-text);
}

.drop {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  min-height: 160px;
  padding: 20px;
  border: 1px dashed var(--xb-border);
  border-radius: 12px;
  background: var(--xb-surface-inset);
  color: var(--xb-text-secondary);
  text-align: center;
  cursor: pointer;
}

.drop.over {
  border-color: var(--xb-text);
  color: var(--xb-text);
}

.drop strong {
  font-size: 13px;
  font-weight: 500;
  line-height: 1.5;
}

.file-input {
  display: none;
}

.file-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin: 0;
  padding: 0;
  list-style: none;
  max-height: 220px;
  overflow: auto;
}

.file-list li {
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 36px;
}

.file-list img {
  width: 32px;
  height: 32px;
  object-fit: cover;
  border-radius: 6px;
}

.file-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 13px;
}

.file-list em {
  font-style: normal;
  font-size: 12px;
  color: var(--xb-text-muted);
}

.file-list button {
  display: grid;
  place-items: center;
  width: 28px;
  height: 28px;
  border-radius: 8px;
}

.actions {
  display: flex;
  align-items: center;
  gap: 12px;
}

.actions span {
  font-size: 13px;
  color: var(--xb-text-secondary);
}

.preview {
  display: flex;
  flex-direction: column;
  gap: 10px;
  overflow: auto;
  height: auto;
  min-height: 0;
  box-sizing: border-box;
}

.preview .grid.single {
  flex: 1;
  display: flex;
  min-height: 0;
}

.preview-bar-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: flex-end;
  gap: 6px;
}

.all-codes {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
  gap: 12px;
  max-height: min(70vh, 640px);
  overflow: auto;
}

.all-codes article {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
  padding: 12px;
  border: 1px solid var(--xb-border-soft);
  border-radius: 12px;
  background: var(--xb-surface-inset);
}

.all-codes article.current {
  border-color: var(--xb-text);
}

.all-codes-pick {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 0;
  border: 0;
  background: transparent;
  cursor: pointer;
}

.all-codes-pick img {
  width: 100%;
  aspect-ratio: 1;
  object-fit: contain;
  background: #fff;
  border-radius: 8px;
}

.all-codes-pick span {
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 12px;
  color: var(--xb-text-secondary);
}

.qr-frame {
  display: flex;
  align-items: center;
  justify-content: center;
  width: min(100%, 200px, 32vh);
  height: auto;
  aspect-ratio: 1;
  margin: 0 auto;
  border-radius: 8px;
  background: #fff;
}

.qr-frame img {
  display: block;
  width: 100%;
  height: 100%;
  object-fit: contain;
}

.empty {
  display: flex;
  flex: 1;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 12px;
  min-height: 0;
  border: 1px dashed var(--xb-border);
  border-radius: 12px;
  color: var(--xb-text-muted);
  text-align: center;
}

.empty p {
  margin: 0;
  font-size: 13px;
}

.mark {
  display: grid;
  place-items: center;
  width: 44px;
  height: 44px;
  border-radius: 12px;
  background: var(--xb-bg);
  color: var(--xb-text-secondary);
}

.preview-bar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
  gap: 12px;
}

.grid.single {
  grid-template-columns: 1fr;
}

.grid.single article {
  width: 100%;
  box-sizing: border-box;
  flex: 1;
  gap: 0;
  padding: 0;
  border: 0;
  background: transparent;
}

.grid article {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 6px;
  padding: 12px;
  border: 1px solid var(--xb-border-soft);
  border-radius: 12px;
  background: var(--xb-surface-inset);
}

.qr-stage {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  justify-content: center;
  width: 100%;
  min-height: 0;
}

.preview-foot {
  display: flex;
  flex-direction: column;
  align-items: stretch;
  gap: 6px;
  width: 100%;
  flex-shrink: 0;
  margin-top: 4px;
}

.preview-foot .code-actions {
  justify-content: center;
}

.payload-line {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  min-width: 0;
  margin: 0;
  font-size: 12px;
  line-height: 1.4;
  white-space: nowrap;
  overflow: hidden;
}

.payload-label {
  flex-shrink: 0;
  font-weight: 600;
  color: var(--xb-text-secondary);
}

.payload-value {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  color: var(--xb-text-muted);
}

.payload-upload-only {
  justify-content: center;
}

.payload-filename {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  font-weight: 500;
  color: var(--xb-text-secondary);
}

.payload {
  width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  text-align: center;
}

.code-actions {
  display: flex;
  gap: 8px;
}

.code-actions button {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 28px;
  padding: 0 8px;
  border-radius: 8px;
  font-size: 12px;
}

@media (max-width: 1100px) {
  .work {
    grid-template-columns: 1fr;
  }

  .qr-frame {
    width: min(100%, 200px, 36vw);
  }
}
</style>
