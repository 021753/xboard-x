<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from 'vue'
import { NButton, NIcon, NInput, NModal, NProgress, useMessage } from 'naive-ui'
import {
  ArrowUpOutline,
  CloudUploadOutline,
  DocumentOutline,
  FolderOpenOutline,
  FolderOutline,
  RefreshOutline,
} from '@vicons/ionicons5'
import { ftpListDir, ftpMkdir, ftpPickLocal, ftpUpload, listenSshTransfer, type FtpFileEntry } from '@/api'

const props = defineProps<{
  show: boolean
  sessionId: string
  initialPath?: string
  mode?: 'file' | 'dir' | 'any'
  acceptExt?: string[]
  title?: string
}>()

const emit = defineEmits<{
  'update:show': [value: boolean]
  select: [payload: { path: string; name: string; isDir: boolean }]
}>()

const message = useMessage()
const currentDir = ref('/www/wwwroot')
const pathInput = ref('/www/wwwroot')
const entries = ref<FtpFileEntry[]>([])
const loading = ref(false)
const uploading = ref(false)
const uploadName = ref('')
const uploadTransferred = ref(0)
const uploadTotal = ref(0)
const uploadIndex = ref(0)
const uploadCount = ref(0)
const uploadSpeed = ref(0)
let lastSpeedAt = 0
let lastSpeedBytes = 0
const dropActive = ref(false)
const selectedName = ref('')
const showNewFolder = ref(false)
const newFolderName = ref('')
const creatingFolder = ref(false)
const filterText = ref('')
let unlistenDrop: (() => void) | null = null
let unlistenTransfer: (() => void) | null = null

const uploadPercent = computed(() => {
  if (uploadTotal.value > 0) {
    return Math.min(100, Math.round((uploadTransferred.value / uploadTotal.value) * 100))
  }
  return uploading.value ? 0 : 100
})

const mode = computed(() => props.mode || 'any')

const breadcrumbs = computed(() => {
  const parts = currentDir.value.split('/').filter(Boolean)
  const list: Array<{ label: string; path: string }> = [{ label: '/', path: '/' }]
  let acc = ''
  for (const part of parts) {
    acc += `/${part}`
    list.push({ label: part, path: acc })
  }
  return list
})

const sortedEntries = computed(() => {
  const q = filterText.value.trim().toLowerCase()
  const list = entries.value.filter((item) => {
    if (item.name === '.' || item.name === '..') return false
    if (q && !item.name.toLowerCase().includes(q)) return false
    return true
  })
  return [...list].sort((a, b) => {
    if (a.is_dir !== b.is_dir) return a.is_dir ? -1 : 1
    return a.name.localeCompare(b.name, undefined, { numeric: true })
  })
})

const selectedEntry = computed(() => entries.value.find((e) => e.name === selectedName.value) || null)

const resolvedPath = computed(() => {
  if (selectedEntry.value) {
    return joinRemote(currentDir.value, selectedEntry.value.name)
  }
  if (mode.value === 'dir' || mode.value === 'any') {
    return currentDir.value
  }
  return ''
})

const canConfirm = computed(() => {
  if (mode.value === 'file') {
    return Boolean(selectedEntry.value && !selectedEntry.value.is_dir)
  }
  if (mode.value === 'dir') {
    return Boolean(currentDir.value)
  }
  return Boolean(resolvedPath.value)
})

function joinRemote(base: string, name: string) {
  const clean = base.replace(/\/+$/, '')
  return clean ? `${clean}/${name}` : `/${name}`
}

function parentDirOf(path: string) {
  const clean = path.trim().replace(/\/+$/, '')
  if (!clean || clean === '/') return '/'
  const idx = clean.lastIndexOf('/')
  return idx <= 0 ? '/' : clean.slice(0, idx)
}

function guessStartDir(raw?: string) {
  const clean = (raw || '').trim().replace(/\/+$/, '')
  if (!clean) return '/www/wwwroot'
  const last = clean.split('/').pop() || ''
  if (/\.[a-z0-9]{1,8}$/i.test(last) && clean.includes('/')) {
    return parentDirOf(clean)
  }
  return clean
}

function isHighlightedExt(name: string) {
  if (!props.acceptExt?.length) return false
  const lower = name.toLowerCase()
  return props.acceptExt.some((ext) => lower.endsWith(ext.toLowerCase()))
}

function formatSize(bytes: number) {
  if (!bytes || bytes < 0) return '-'
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`
  return `${(bytes / 1024 / 1024 / 1024).toFixed(2)} GB`
}

async function loadDir(target: string, selectAfter?: string) {
  if (!props.sessionId) {
    message.warning('当前未连接服务器')
    return
  }
  const clean = target.trim() || '/'
  loading.value = true
  try {
    const res = await ftpListDir(props.sessionId, clean)
    currentDir.value = (res.cwd || clean).replace(/\/+$/, '') || '/'
    pathInput.value = currentDir.value
    entries.value = res.entries || []
    selectedName.value = selectAfter && entries.value.some((e) => e.name === selectAfter) ? selectAfter : ''
  } catch (e) {
    if (clean !== '/www/wwwroot' && clean !== '/') {
      try {
        const fallback = await ftpListDir(props.sessionId, '/www/wwwroot')
        currentDir.value = (fallback.cwd || '/www/wwwroot').replace(/\/+$/, '') || '/'
        pathInput.value = currentDir.value
        entries.value = fallback.entries || []
        selectedName.value = ''
        return
      } catch {
        /* ignore fallback error */
      }
    }
    message.error(`读取目录失败：${e}`)
  } finally {
    loading.value = false
  }
}

function goUp() {
  void loadDir(parentDirOf(currentDir.value))
}

function onEntryClick(entry: FtpFileEntry) {
  selectedName.value = entry.name
}

function onEntryDblClick(entry: FtpFileEntry) {
  if (entry.is_dir) {
    void loadDir(joinRemote(currentDir.value, entry.name))
    return
  }
  if (mode.value !== 'dir') {
    emit('select', {
      path: joinRemote(currentDir.value, entry.name),
      name: entry.name,
      isDir: false,
    })
    emit('update:show', false)
  }
}

function confirmSelect() {
  if (!canConfirm.value) return
  if (selectedEntry.value) {
    emit('select', {
      path: joinRemote(currentDir.value, selectedEntry.value.name),
      name: selectedEntry.value.name,
      isDir: selectedEntry.value.is_dir,
    })
  } else {
    const seg = currentDir.value.split('/').filter(Boolean).pop() || ''
    emit('select', {
      path: currentDir.value,
      name: seg,
      isDir: true,
    })
  }
  emit('update:show', false)
}

async function createFolder() {
  const name = newFolderName.value.trim().replace(/^\/+|\/+$/g, '')
  if (!name) {
    message.warning('请输入文件夹名称')
    return
  }
  if (name.includes('/')) {
    message.warning('文件夹名称不能包含 /')
    return
  }
  creatingFolder.value = true
  try {
    const target = joinRemote(currentDir.value, name)
    await ftpMkdir(props.sessionId, target)
    newFolderName.value = ''
    showNewFolder.value = false
    message.success(`已创建文件夹：${name}`)
    await loadDir(target)
  } catch (e) {
    message.error(`创建文件夹失败：${e}`)
  } finally {
    creatingFolder.value = false
  }
}

async function uploadLocalPaths(localPaths: string[]) {
  if (!props.sessionId || !localPaths.length || uploading.value) return
  uploading.value = true
  uploadName.value = localPaths[0].split(/[/\\]/).filter(Boolean).pop() || ''
  uploadTransferred.value = 0
  uploadTotal.value = 0
  uploadIndex.value = 1
  uploadCount.value = localPaths.length
  uploadSpeed.value = 0
  lastSpeedAt = Date.now()
  lastSpeedBytes = 0
  try {
    const uploadedNames = await ftpUpload(props.sessionId, currentDir.value, localPaths)
    const topNames = localPaths
      .map((p) => p.split(/[/\\]/).filter(Boolean).pop() || '')
      .filter(Boolean)
    const preferred =
      (props.acceptExt?.length
        ? uploadedNames.find((n) => isHighlightedExt(n)) || topNames.find((n) => isHighlightedExt(n))
        : undefined) ||
      topNames[0] ||
      uploadedNames[0] ||
      ''
    const countSuffix = uploadedNames.length > 1 ? `（共 ${uploadedNames.length} 个文件）` : ''
    message.success(preferred ? `已上传 ${preferred}${countSuffix}` : '上传完成')
    await loadDir(currentDir.value, preferred)
  } catch (e) {
    message.error(`上传失败：${e}`)
  } finally {
    uploading.value = false
  }
}

async function pickAndUpload(folders = false) {
  if (!props.sessionId || uploading.value) return
  try {
    const picked = await ftpPickLocal(folders)
    const paths = picked.map((item) => item.path).filter(Boolean)
    if (paths.length) await uploadLocalPaths(paths)
  } catch (e) {
    message.error(`选择${folders ? '文件夹' : '文件'}失败：${e}`)
  }
}

let bindSeq = 0

async function bindDragDrop() {
  unbindDragDrop()
  const seq = ++bindSeq
  try {
    const { getCurrentWebviewWindow } = await import('@tauri-apps/api/webviewWindow')
    if (seq !== bindSeq || !props.show) return
    const win = getCurrentWebviewWindow()
    const fn = await win.onDragDropEvent((event) => {
      if (!props.show) return
      const payload = event.payload as { type: string; paths?: string[] }
      if (payload.type === 'enter' || payload.type === 'over') {
        dropActive.value = true
        return
      }
      if (payload.type === 'leave') {
        dropActive.value = false
        return
      }
      if (payload.type === 'drop') {
        dropActive.value = false
        if (payload.paths?.length) {
          void uploadLocalPaths(payload.paths)
        }
      }
    })
    if (seq !== bindSeq || !props.show) {
      fn()
      return
    }
    unlistenDrop = fn
  } catch {
    unlistenDrop = null
  }
  try {
    const fn = await listenSshTransfer((p) => {
      if (!props.show || !uploading.value) return
      if (p.session_id !== props.sessionId || p.kind !== 'upload') return
      if (p.name) uploadName.value = p.name
      if (p.index) uploadIndex.value = p.index
      if (p.count) uploadCount.value = p.count
      uploadTransferred.value = p.transferred
      uploadTotal.value = p.total
      const now = Date.now()
      const dt = (now - lastSpeedAt) / 1000
      if (dt >= 0.4) {
        const delta = Math.max(0, p.transferred - lastSpeedBytes)
        uploadSpeed.value = delta / dt
        lastSpeedAt = now
        lastSpeedBytes = p.transferred
      }
    })
    if (seq !== bindSeq || !props.show) {
      fn()
      return
    }
    unlistenTransfer = fn
  } catch {
    unlistenTransfer = null
  }
}

function unbindDragDrop() {
  bindSeq += 1
  dropActive.value = false
  if (unlistenDrop) {
    unlistenDrop()
    unlistenDrop = null
  }
  if (unlistenTransfer) {
    unlistenTransfer()
    unlistenTransfer = null
  }
}

watch(
  () => props.show,
  (open) => {
    if (open) {
      filterText.value = ''
      showNewFolder.value = false
      newFolderName.value = ''
      const start = guessStartDir(props.initialPath)
      const preselect =
        props.initialPath && /\.[a-z0-9]{1,8}$/i.test(props.initialPath)
          ? props.initialPath.split('/').pop() || ''
          : ''
      void loadDir(start, preselect)
      void bindDragDrop()
    } else {
      unbindDragDrop()
    }
  },
)

onUnmounted(() => {
  unbindDragDrop()
})
</script>

<template>
  <NModal
    :show="show"
    preset="card"
    :title="title || (mode === 'file' ? '选择服务器文件' : '选择服务器目录')"
    style="width: 760px"
    @update:show="emit('update:show', $event)"
  >
    <div class="picker-wrap" :class="{ dragging: dropActive }">
      <div class="nav-bar">
        <NButton size="small" :disabled="currentDir === '/' || loading" title="返回上一级" @click="goUp">
          <template #icon><NIcon><ArrowUpOutline /></NIcon></template>
        </NButton>
        <NInput
          v-model:value="pathInput"
          size="small"
          placeholder="/www/wwwroot"
          @keydown.enter="loadDir(pathInput)"
        />
        <NButton size="small" :loading="loading" title="刷新" @click="loadDir(currentDir)">
          <template #icon><NIcon><RefreshOutline /></NIcon></template>
        </NButton>
      </div>

      <div class="crumbs">
        <template v-for="(crumb, idx) in breadcrumbs" :key="crumb.path">
          <span v-if="idx > 0" class="sep">/</span>
          <button type="button" class="crumb" @click="loadDir(crumb.path)">{{ crumb.label }}</button>
        </template>
      </div>

      <div class="action-bar">
        <NButton size="small" @click="showNewFolder = !showNewFolder">
          <template #icon><NIcon><FolderOutline /></NIcon></template>
          新建文件夹
        </NButton>
        <NButton size="small" type="primary" ghost :loading="uploading" @click="pickAndUpload(false)">
          <template #icon><NIcon><CloudUploadOutline /></NIcon></template>
          {{ uploading ? '上传中…' : '上传文件' }}
        </NButton>
        <NButton size="small" type="primary" ghost :disabled="uploading" @click="pickAndUpload(true)">
          <template #icon><NIcon><FolderOpenOutline /></NIcon></template>
          上传文件夹
        </NButton>
        <div class="spacer" />
        <NInput v-model:value="filterText" size="small" clearable placeholder="过滤当前目录" style="width: 180px" />
      </div>

      <div v-if="showNewFolder" class="new-folder-bar">
        <NInput
          v-model:value="newFolderName"
          size="small"
          placeholder="输入新文件夹名称，回车创建并进入"
          @keydown.enter="createFolder"
        />
        <NButton size="small" type="primary" :loading="creatingFolder" @click="createFolder">创建</NButton>
        <NButton size="small" @click="showNewFolder = false; newFolderName = ''">取消</NButton>
      </div>

      <div v-if="uploading" class="upload-progress">
        <div class="upload-meta">
          <span class="upload-name" :title="uploadName">
            正在上传 {{ uploadName || '文件' }}<template v-if="uploadCount > 1">（{{ uploadIndex }}/{{ uploadCount }}）</template>
          </span>
          <span class="upload-stats">
            <template v-if="uploadTotal > 0">{{ formatSize(uploadTransferred) }} / {{ formatSize(uploadTotal) }}</template>
            <template v-if="uploadSpeed > 0"> · {{ formatSize(uploadSpeed) }}/s</template>
            <strong> {{ uploadPercent }}%</strong>
          </span>
        </div>
        <NProgress
          type="line"
          :percentage="uploadPercent"
          :processing="uploadPercent < 100"
          :show-indicator="false"
          :height="6"
        />
      </div>

      <div class="drop-tip">
        <NIcon size="15"><CloudUploadOutline /></NIcon>
        <span>
          支持将本地文件或文件夹{{ acceptExt?.length ? `（如 ${acceptExt.join(' / ')}）` : '' }}直接拖入当前弹窗并发上传，上传后自动选中并识别名称
        </span>
      </div>

      <div class="file-list">
        <div class="file-head">
          <span>名称</span>
          <span>类型</span>
          <span>大小</span>
        </div>
        <div v-if="loading && !sortedEntries.length" class="empty">正在读取服务器目录…</div>
        <div v-else-if="!sortedEntries.length" class="empty">当前目录为空，可点击「新建文件夹」或直接拖入文件上传</div>
        <div
          v-for="entry in sortedEntries"
          :key="entry.name"
          class="file-row"
          :class="{
            selected: selectedName === entry.name,
            highlight: !entry.is_dir && isHighlightedExt(entry.name),
          }"
          @click="onEntryClick(entry)"
          @dblclick="onEntryDblClick(entry)"
        >
          <span class="file-name">
            <NIcon size="16" :class="entry.is_dir ? 'icon-dir' : 'icon-file'">
              <FolderOpenOutline v-if="entry.is_dir" />
              <DocumentOutline v-else />
            </NIcon>
            <span class="text" :title="entry.name">{{ entry.name }}</span>
          </span>
          <span class="muted">{{ entry.is_dir ? '文件夹' : '文件' }}</span>
          <span class="muted">{{ entry.is_dir ? '-' : formatSize(entry.size) }}</span>
        </div>
      </div>

      <div v-if="dropActive" class="drop-overlay">
        <NIcon size="36"><CloudUploadOutline /></NIcon>
        <strong>松开鼠标，上传到当前目录</strong>
        <span>{{ currentDir }}</span>
      </div>
    </div>

    <template #footer>
      <div class="footer">
        <span class="picked-path" :title="resolvedPath">
          已选：<strong>{{ resolvedPath || (mode === 'file' ? '请单击或双击选择一个文件' : currentDir) }}</strong>
        </span>
        <div class="footer-btns">
          <NButton @click="emit('update:show', false)">取消</NButton>
          <NButton type="primary" :disabled="!canConfirm || uploading" @click="confirmSelect">确定选择</NButton>
        </div>
      </div>
    </template>
  </NModal>
</template>

<style scoped>
.picker-wrap {
  position: relative;
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.nav-bar {
  display: flex;
  align-items: center;
  gap: 8px;
}
.crumbs {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 2px;
  font-size: 12px;
  color: var(--xb-text-muted);
}
.crumb {
  border: none;
  background: transparent;
  color: var(--xb-text-secondary);
  cursor: pointer;
  padding: 2px 4px;
  border-radius: 4px;
}
.crumb:hover {
  color: var(--xb-primary);
  background: var(--xb-primary-soft);
}
.sep {
  opacity: 0.5;
}
.action-bar {
  display: flex;
  align-items: center;
  gap: 8px;
}
.spacer {
  flex: 1;
}
.new-folder-bar {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 10px;
  border: 1px dashed var(--xb-primary);
  border-radius: 6px;
  background: var(--xb-primary-soft);
}
.drop-tip {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 6px 10px;
  border: 1px dashed var(--xb-border);
  border-radius: 6px;
  font-size: 12px;
  color: var(--xb-text-muted);
  background: var(--xb-surface);
}
.upload-progress {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 8px 12px;
  border: 1px solid var(--xb-border);
  border-radius: 6px;
  background: var(--xb-surface);
  font-size: 12px;
}
.upload-meta {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}
.upload-name {
  color: var(--xb-text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.upload-stats {
  color: var(--xb-text-muted);
  flex-shrink: 0;
}
.upload-stats strong {
  color: var(--xb-primary);
}
.file-list {
  border: 1px solid var(--xb-border);
  border-radius: 8px;
  height: 320px;
  overflow: auto;
}
.file-head,
.file-row {
  display: grid;
  grid-template-columns: 1fr 80px 96px;
  gap: 8px;
  align-items: center;
  padding: 0 12px;
  min-height: 36px;
  font-size: 13px;
}
.file-head {
  position: sticky;
  top: 0;
  z-index: 1;
  background: var(--xb-surface);
  color: var(--xb-text-muted);
  font-size: 12px;
  border-bottom: 1px solid var(--xb-border);
}
.file-row {
  cursor: pointer;
  border-bottom: 1px solid var(--xb-border);
  user-select: none;
}
.file-row:hover {
  background: var(--xb-surface);
}
.file-row.selected {
  background: var(--xb-primary-soft);
}
.file-row.highlight .text {
  color: var(--xb-primary);
  font-weight: 500;
}
.file-name {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}
.file-name .text {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.icon-dir {
  color: #e6a23c;
  flex-shrink: 0;
}
.icon-file {
  color: var(--xb-text-muted);
  flex-shrink: 0;
}
.muted {
  color: var(--xb-text-muted);
  font-size: 12px;
}
.empty {
  padding: 48px 16px;
  text-align: center;
  color: var(--xb-text-muted);
  font-size: 13px;
}
.drop-overlay {
  position: absolute;
  inset: 0;
  z-index: 10;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  border: 2px dashed var(--xb-primary);
  border-radius: 8px;
  background: rgba(24, 160, 88, 0.12);
  backdrop-filter: blur(2px);
  color: var(--xb-primary);
}
.footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}
.picked-path {
  font-size: 12px;
  color: var(--xb-text-muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.picked-path strong {
  color: var(--xb-text);
  font-weight: 500;
}
.footer-btns {
  display: flex;
  gap: 8px;
  flex-shrink: 0;
}
</style>
