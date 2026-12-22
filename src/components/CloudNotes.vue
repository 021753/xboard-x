<script setup lang="ts">
import { computed, defineAsyncComponent, onActivated, onDeactivated, onMounted, onUnmounted, ref, watch, type VNode } from 'vue'
import {
  AddOutline,
  ChevronBackOutline,
  CloudDoneOutline,
  ColorPaletteOutline,
  CreateOutline,
  DocumentTextOutline,
  EllipsisHorizontal,
  EyeOutline,
  FolderOutline,
  GitNetworkOutline,
  GridOutline,
  ImageOutline,
  LogoMarkdown,
  SearchOutline,
  ShareSocialOutline,
  SparklesOutline,
  Star,
  StarOutline,
  TrashOutline,
} from '@vicons/ionicons5'
import { NButton, NIcon, NInput, NModal, useDialog, useMessage, type DropdownOption } from 'naive-ui'
import { aiChat, cloudNotesPull, cloudNotesPush, cloudUploadImage, type CloudNote } from '@/api'
import { menuIcon } from '@/components/icons/lucideIcons'
const BoardCanvas = defineAsyncComponent(() => import('@/components/BoardCanvas.vue'))
const FlowChart = defineAsyncComponent(() => import('@/components/FlowChart.vue'))
const MindMap = defineAsyncComponent(() => import('@/components/MindMap.vue'))
const SheetGrid = defineAsyncComponent(() => import('@/components/SheetGrid.vue'))
const RichNote = defineAsyncComponent(() => import('@/components/RichNote.vue'))
import { useCloudStore } from '@/stores/cloud'

type NoteKind = CloudNote['kind']

const KINDS: NoteKind[] = ['doc', 'markdown', 'mind', 'flow', 'sheet', 'board', 'folder']
const CREATE_KINDS: { kind: NoteKind; label: string; color: string; icon: object }[] = [
  { kind: 'doc', label: '空白文档', color: '#4c8dff', icon: DocumentTextOutline },
  { kind: 'markdown', label: 'Markdown', color: '#3aa0ff', icon: LogoMarkdown },
  { kind: 'mind', label: '脑图', color: '#5b7cff', icon: GitNetworkOutline },
  { kind: 'flow', label: '流程图', color: '#f5a524', icon: ShareSocialOutline },
  { kind: 'sheet', label: '协同表格', color: '#2fbf71', icon: GridOutline },
  { kind: 'board', label: '白板', color: '#7c6cf0', icon: ColorPaletteOutline },
]

const cloud = useCloudStore()
const message = useMessage()
const notes = ref<CloudNote[]>([])
const activeId = ref('')
const query = ref('')
const preview = ref(false)
const syncing = ref(false)
const syncText = ref('仅保存在本机')
const confirmDelete = ref(false)
const createOpen = ref(false)
const draftKind = ref<NoteKind>('doc')
const draftName = ref('')
const currentFolder = ref('')
const richRef = ref<{ insertHtml: (html: string) => void; insertMarkdown: (text: string) => void } | null>(null)
const aiOpen = ref(false)
const aiPrompt = ref('')
const aiBusy = ref(false)
const imageInput = ref<HTMLInputElement | null>(null)
const bodyRef = ref<HTMLTextAreaElement | null>(null)
const listWidth = ref(Number(localStorage.getItem('xb-notes-list-width')) || 240)
const resizing = ref(false)
const dirtyIds = new Set<string>()
let saveTimer = 0

const storageKey = computed(() => `xb-cloud-notes:${cloud.user?.id || 'local'}`)
const canSync = computed(() => cloud.loggedIn && cloud.dataMode === 'cloud' && Boolean(cloud.user?.token))
const active = computed(() => notes.value.find((item) => item.id === activeId.value && !item.deleted && item.kind !== 'folder') || null)
const folderTrail = computed(() => {
  const trail: CloudNote[] = []
  const seen = new Set<string>()
  let id = currentFolder.value
  while (id && !seen.has(id)) {
    seen.add(id)
    const folder = notes.value.find((item) => item.id === id && item.kind === 'folder' && !item.deleted)
    if (!folder) break
    trail.unshift(folder)
    id = folder.parent_id
  }
  return trail
})
const visible = computed(() => {
  const q = query.value.trim().toLowerCase()
  return notes.value
    .filter((item) => !item.deleted)
    .filter((item) => {
      if (q) return `${item.title}\n${item.content}`.toLowerCase().includes(q)
      return (item.parent_id || '') === currentFolder.value
    })
    .slice()
    .sort((a, b) => {
      const folderDelta = Number(b.kind === 'folder') - Number(a.kind === 'folder')
      if (folderDelta) return folderDelta
      return Number(b.pinned) - Number(a.pinned) || b.updated_ms - a.updated_ms
    })
})
const previewHtml = computed(() => (active.value ? renderMarkdown(active.value.content) : ''))
const currentFolderNote = computed(() => notes.value.find((item) => item.id === currentFolder.value && item.kind === 'folder' && !item.deleted) || null)

function normalize(item: Partial<CloudNote> | null | undefined): CloudNote | null {
  if (!item?.id) return null
  const kind = KINDS.includes(item.kind as NoteKind) ? (item.kind as NoteKind) : 'markdown'
  return {
    id: item.id,
    title: item.title || '',
    content: item.content || '',
    pinned: Boolean(item.pinned),
    deleted: Boolean(item.deleted),
    updated_ms: item.updated_ms || 0,
    kind,
    parent_id: item.parent_id || '',
  }
}

function loadLocal() {
  try {
    const raw = JSON.parse(localStorage.getItem(storageKey.value) || '[]') as Partial<CloudNote>[]
    notes.value = Array.isArray(raw) ? raw.map(normalize).filter((item): item is CloudNote => Boolean(item)) : []
  } catch {
    notes.value = []
  }
  if (!folderTrail.value.length) currentFolder.value = ''
  if (!notes.value.some((item) => item.id === activeId.value && !item.deleted && item.kind !== 'folder')) {
    activeId.value = visible.value.find((item) => item.kind !== 'folder')?.id || ''
  }
}

function saveLocal() {
  const kept = notes.value
    .slice()
    .sort((a, b) => b.updated_ms - a.updated_ms)
    .slice(0, 300)
  try {
    localStorage.setItem(storageKey.value, JSON.stringify(kept))
  } catch {
    /* ignore quota exceeded */
  }
}

function merge(remote: CloudNote[]) {
  const map = new Map(notes.value.map((item) => [item.id, item]))
  for (const raw of remote) {
    const item = normalize(raw)
    if (!item) continue
    const local = map.get(item.id)
    if (!local || item.updated_ms >= local.updated_ms) map.set(item.id, item)
  }
  notes.value = [...map.values()]
  saveLocal()
  if (!notes.value.some((item) => item.id === activeId.value && !item.deleted && item.kind !== 'folder')) {
    activeId.value = visible.value.find((item) => item.kind !== 'folder')?.id || ''
  }
}

function markDirty(note: CloudNote, immediate = false) {
  note.updated_ms = Date.now()
  dirtyIds.add(note.id)
  if (immediate) saveLocal()
}

async function pushDirty(remote?: CloudNote[]) {
  const token = cloud.user?.token
  if (!canSync.value || !token) return
  if (remote) {
    const remoteTime = new Map(remote.map((item) => [item.id, item.updated_ms]))
    for (const item of notes.value) {
      if ((remoteTime.get(item.id) ?? -1) < item.updated_ms) dirtyIds.add(item.id)
    }
  }
  const dirty = notes.value.filter((item) => dirtyIds.has(item.id))
  if (!dirty.length) return
  await cloudNotesPush(token, dirty)
  dirty.forEach((item) => dirtyIds.delete(item.id))
}

async function syncAll() {
  if (!canSync.value || !cloud.user?.token) {
    syncText.value = cloud.loggedIn ? '离线模式，仅保存在本机' : '未登录，仅保存在本机'
    return
  }
  syncing.value = true
  syncText.value = '正在同步'
  try {
    const remote = await cloudNotesPull(cloud.user.token)
    await pushDirty(remote)
    const latest = await cloudNotesPull(cloud.user.token)
    merge(latest)
    syncText.value = '已同步到云端'
  } catch (error) {
    syncText.value = '云端同步失败，已保存在本机'
    message.error(error instanceof Error ? error.message : String(error))
  } finally {
    syncing.value = false
  }
}

function scheduleSave(note: CloudNote | null = active.value) {
  if (!note) return
  markDirty(note, false)
  window.clearTimeout(saveTimer)
  saveTimer = window.setTimeout(() => {
    saveLocal()
    void pushDirty()
      .then(() => {
        if (canSync.value) syncText.value = '已同步到云端'
      })
      .catch(() => {
        syncText.value = '云端同步失败，已保存在本机'
      })
  }, 500)
}

function starter(kind: NoteKind) {
  if (kind === 'mind') return '中心主题\n  分支一\n    要点\n  分支二'
  if (kind === 'flow') {
    return JSON.stringify({
      nodes: [
        { id: 'start', type: 'circle', x: 180, y: 180, text: '开始' },
        { id: 'step', type: 'rect', x: 380, y: 180, text: '处理' },
        { id: 'end', type: 'circle', x: 580, y: 180, text: '结束' },
      ],
      edges: [
        { id: 'e1', type: 'polyline', sourceNodeId: 'start', targetNodeId: 'step' },
        { id: 'e2', type: 'polyline', sourceNodeId: 'step', targetNodeId: 'end' },
      ],
    })
  }
  if (kind === 'sheet' || kind === 'board') return ''
  return ''
}

function createOf(kind: NoteKind, title = '', content?: string) {
  const note: CloudNote = {
    id: crypto.randomUUID(),
    title,
    content: content ?? starter(kind),
    pinned: false,
    deleted: false,
    updated_ms: Date.now(),
    kind,
    parent_id: currentFolder.value,
  }
  notes.value = [note, ...notes.value]
  createOpen.value = false
  draftKind.value = 'doc'
  draftName.value = ''
  preview.value = false
  confirmDelete.value = false
  if (kind === 'folder') {
    currentFolder.value = note.id
    activeId.value = ''
  } else {
    activeId.value = note.id
  }
  markDirty(note)
  void pushDirty().catch(() => {
    syncText.value = '云端同步失败，已保存在本机'
  })
}

function startResize(event: MouseEvent) {
  const startX = event.clientX
  const startW = listWidth.value
  resizing.value = true
  const move = (ev: MouseEvent) => {
    listWidth.value = Math.min(520, Math.max(180, startW + ev.clientX - startX))
  }
  const up = () => {
    resizing.value = false
    localStorage.setItem('xb-notes-list-width', String(listWidth.value))
    window.removeEventListener('mousemove', move)
    window.removeEventListener('mouseup', up)
  }
  window.addEventListener('mousemove', move)
  window.addEventListener('mouseup', up)
}

function openCreate() {
  draftKind.value = 'doc'
  draftName.value = ''
  createOpen.value = true
}

function confirmCreate() {
  const name = draftName.value.trim()
  if (draftKind.value === 'folder') createOf('folder', name || '新建文件夹', '')
  else createOf(draftKind.value, name)
}

function setRich(html: string) {
  const note = active.value
  if (!note) return
  note.content = html
  scheduleSave(note)
}

function setMind(text: string) {
  const note = active.value
  if (!note || note.content === text) return
  note.content = text
  scheduleSave(note)
}

async function aiWrite() {
  const prompt = aiPrompt.value.trim()
  if (!prompt) {
    message.warning('先写一句想写的内容')
    return
  }
  const targetNote = active.value
  aiBusy.value = true
  try {
    const reply = await aiChat([
      { role: 'system', content: '你是写作助手。根据要求直接输出正文，可以使用 Markdown 标题、列表和加粗。不要解释写作过程。' },
      { role: 'user', content: prompt },
    ])
    if (targetNote && active.value?.id === targetNote.id) {
      richRef.value?.insertMarkdown(reply.trim())
    } else if (targetNote) {
      targetNote.content = targetNote.content ? `${targetNote.content}\n\n${reply.trim()}` : reply.trim()
    }
    if (targetNote && !targetNote.title.trim()) targetNote.title = prompt.replace(/\s+/g, ' ').slice(0, 24)
    if (targetNote) scheduleSave(targetNote)
    aiPrompt.value = ''
    aiOpen.value = false
    message.success('已写入')
  } catch (error) {
    const text = error instanceof Error ? error.message : String(error)
    message.error(text.includes('invoke') ? '请在桌面版中使用，并先在设置里填好模型密钥' : text)
  } finally {
    aiBusy.value = false
  }
}

function selectNote(item: CloudNote) {
  if (item.kind === 'folder') {
    currentFolder.value = item.id
    query.value = ''
    activeId.value = ''
    confirmDelete.value = false
    return
  }
  activeId.value = item.id
  preview.value = false
  confirmDelete.value = false
}

function togglePin() {
  const note = active.value
  if (!note) return
  note.pinned = !note.pinned
  scheduleSave()
}

function removeNote() {
  const note = active.value
  if (!note) return
  if (!confirmDelete.value) {
    confirmDelete.value = true
    return
  }
  note.deleted = true
  confirmDelete.value = false
  markDirty(note)
  activeId.value = visible.value.find((item) => item.kind !== 'folder')?.id || ''
  void pushDirty().catch(() => {
    syncText.value = '云端同步失败，已保存在本机'
  })
}

const pendingFolder = ref('')
const dialog = useDialog()
const itemMenu = ref({ show: false, x: 0, y: 0, id: '' })
const renameModal = ref({ show: false, id: '', value: '' })

const FOLDER_META = { kind: 'folder' as NoteKind, label: '文件夹', color: '#f5b942', icon: FolderOutline }

function kindMeta(kind: NoteKind) {
  if (kind === 'folder') return FOLDER_META
  return CREATE_KINDS.find((k) => k.kind === kind) || CREATE_KINDS[0]
}

function asMenuNode(fn: unknown) {
  if (typeof fn !== 'function') return null
  return { render: () => (fn as () => VNode)() }
}

function closeItemMenu() {
  itemMenu.value.show = false
}

function openItemMenu(e: MouseEvent, item: CloudNote, anchorEl?: HTMLElement | null) {
  const rect = anchorEl?.getBoundingClientRect()
  const rawX = rect ? rect.right + 4 : e.clientX
  const rawY = rect ? rect.top : e.clientY
  const x = Math.max(8, Math.min(rawX, window.innerWidth - 200))
  const y = Math.max(8, Math.min(rawY, window.innerHeight - 280))
  itemMenu.value = { show: true, x, y, id: item.id }
}

const itemMenuOptions = computed<DropdownOption[]>(() => {
  const item = notes.value.find((n) => n.id === itemMenu.value.id && !n.deleted)
  if (!item) return []
  if (item.kind === 'folder') {
    return [
      { label: '打开文件夹', key: 'open', icon: menuIcon('folder-open') },
      { label: '重命名', key: 'rename', icon: menuIcon('file-pen') },
      { label: '复制名称', key: 'copy-title', icon: menuIcon('clipboard') },
      { type: 'divider', key: 'd-1' },
      { label: '删除文件夹', key: 'remove', icon: menuIcon('trash-2', '#d03050') },
    ]
  }
  return [
    { label: '打开笔记', key: 'open', icon: menuIcon('folder-open') },
    { label: item.pinned ? '取消置顶' : '置顶', key: 'pin', icon: menuIcon('pin') },
    { type: 'divider', key: 'd-1' },
    { label: '重命名', key: 'rename', icon: menuIcon('file-pen') },
    { label: '创建副本', key: 'duplicate', icon: menuIcon('copy') },
    { label: '复制标题', key: 'copy-title', icon: menuIcon('clipboard') },
    { type: 'divider', key: 'd-2' },
    { label: '删除笔记', key: 'remove', icon: menuIcon('trash-2', '#d03050') },
  ]
})

function duplicateNote(item: CloudNote) {
  const now = Date.now()
  const baseTitle = item.title.trim() || '无标题'
  const copy: CloudNote = {
    ...item,
    id: `${now.toString(36)}-${Math.random().toString(36).slice(2, 8)}`,
    title: `${baseTitle} (副本)`,
    pinned: false,
    deleted: false,
    updated_ms: now,
  }
  notes.value.unshift(copy)
  activeId.value = copy.id
  markDirty(copy)
  void pushDirty().catch(() => {
    syncText.value = '云端同步失败，已保存在本机'
  })
  message.success('已创建副本')
}

function removeItemDirect(item: CloudNote) {
  if (item.kind === 'folder') {
    const title = item.title.trim() || '未命名文件夹'
    dialog.warning({
      title: '删除文件夹',
      content: `确定删除「${title}」及其包含的所有笔记吗？`,
      positiveText: '删除',
      negativeText: '取消',
      onPositiveClick: () => {
        const ids = new Set([item.id])
        let grew = true
        while (grew) {
          grew = false
          for (const note of notes.value) {
            if (!note.deleted && ids.has(note.parent_id) && !ids.has(note.id)) {
              ids.add(note.id)
              grew = true
            }
          }
        }
        for (const note of notes.value) {
          if (ids.has(note.id)) {
            note.deleted = true
            markDirty(note)
          }
        }
        if (ids.has(activeId.value)) {
          activeId.value = visible.value.find((n) => n.kind !== 'folder')?.id || ''
        }
        if (ids.has(currentFolder.value)) {
          currentFolder.value = item.parent_id || ''
        }
        void pushDirty().catch(() => {
          syncText.value = '云端同步失败，已保存在本机'
        })
        message.success('已删除文件夹')
      },
    })
    return
  }
  const title = item.title.trim() || '无标题'
  dialog.warning({
    title: '删除笔记',
    content: `确定删除「${title}」吗？`,
    positiveText: '删除',
    negativeText: '取消',
    onPositiveClick: () => {
      item.deleted = true
      markDirty(item)
      if (activeId.value === item.id) {
        activeId.value = visible.value.find((n) => n.kind !== 'folder')?.id || ''
      }
      void pushDirty().catch(() => {
        syncText.value = '云端同步失败，已保存在本机'
      })
      message.success('已删除')
    },
  })
}

async function pickItemMenu(opt: DropdownOption) {
  if (opt.disabled) return
  const item = notes.value.find((n) => n.id === itemMenu.value.id && !n.deleted)
  closeItemMenu()
  if (!item) return
  const key = String(opt.key || '')
  if (key === 'open') {
    selectNote(item)
    return
  }
  if (key === 'pin') {
    item.pinned = !item.pinned
    scheduleSave(item)
    message.success(item.pinned ? '已置顶' : '已取消置顶')
    return
  }
  if (key === 'rename') {
    renameModal.value = { show: true, id: item.id, value: item.title }
    return
  }
  if (key === 'duplicate') {
    duplicateNote(item)
    return
  }
  if (key === 'copy-title') {
    const label = item.title.trim() || (item.kind === 'folder' ? '未命名文件夹' : '无标题')
    try {
      await navigator.clipboard.writeText(label)
      message.success('已复制标题')
    } catch {
      message.error('复制失败')
    }
    return
  }
  if (key === 'remove') {
    removeItemDirect(item)
  }
}

function saveRename() {
  const item = notes.value.find((n) => n.id === renameModal.value.id && !n.deleted)
  if (!item) {
    renameModal.value.show = false
    return
  }
  item.title = renameModal.value.value.trim()
  scheduleSave(item)
  renameModal.value.show = false
  message.success('已重命名')
}

function deleteFolder() {
  const item = notes.value.find((note) => note.id === currentFolder.value && note.kind === 'folder' && !note.deleted)
  if (!item) return
  if (pendingFolder.value !== item.id) {
    pendingFolder.value = item.id
    return
  }
  const ids = new Set([item.id])
  let grew = true
  while (grew) {
    grew = false
    for (const note of notes.value) {
      if (!note.deleted && ids.has(note.parent_id) && !ids.has(note.id)) {
        ids.add(note.id)
        grew = true
      }
    }
  }
  for (const note of notes.value) {
    if (ids.has(note.id)) {
      note.deleted = true
      markDirty(note)
    }
  }
  pendingFolder.value = ''
  currentFolder.value = item.parent_id || ''
  void pushDirty().catch(() => {
    syncText.value = '云端同步失败，已保存在本机'
  })
}

function insertAtCursor(text: string) {
  const note = active.value
  const el = bodyRef.value
  if (!note) return
  const start = el?.selectionStart ?? note.content.length
  const end = el?.selectionEnd ?? start
  note.content = `${note.content.slice(0, start)}${text}${note.content.slice(end)}`
  scheduleSave()
}

function fileToBase64(file: File) {
  return new Promise<string>((resolve, reject) => {
    const reader = new FileReader()
    reader.onload = () => {
      const raw = String(reader.result || '')
      const comma = raw.indexOf(',')
      resolve(comma >= 0 ? raw.slice(comma + 1) : raw)
    }
    reader.onerror = () => reject(new Error('读取图片失败'))
    reader.readAsDataURL(file)
  })
}

async function insertImage(fileOrEvent: File | Event) {
  const file = fileOrEvent instanceof File
    ? fileOrEvent
    : (fileOrEvent.target as HTMLInputElement).files?.[0]
  if (!(fileOrEvent instanceof File)) (fileOrEvent.target as HTMLInputElement).value = ''
  if (!file) return
  if (!file.type.startsWith('image/')) {
    message.warning('请选择图片')
    return
  }
  const prevSyncText = syncText.value
  syncText.value = '正在插入图片'
  try {
    const url = await cloudUploadImage(file.name, file.type || 'application/octet-stream', await fileToBase64(file))
    const safeName = file.name.replace(/"/g, '')
    if (active.value?.kind === 'doc') richRef.value?.insertHtml(`<img src="${url}" alt="${safeName}" />`)
    else insertAtCursor(`![${file.name}](${url})`)
    message.success('图片已插入')
  } catch (error) {
    message.error(error instanceof Error ? error.message : String(error))
  } finally {
    if (syncText.value === '正在插入图片') syncText.value = prevSyncText
  }
}

function snippet(item: CloudNote) {
  if (item.kind === 'folder') return '文件夹'
  if (item.kind === 'sheet') return '表格'
  if (item.kind === 'board') return '白板'
  if (item.kind === 'mind') return '脑图'
  if (item.kind === 'flow') return '流程图'
  const source = item.kind === 'doc' ? item.content.replace(/<[^>]+>/g, ' ') : item.content
  const line = source
    .replace(/```[\s\S]*?```/g, ' ')
    .replace(/[#>*_`[\]]/g, '')
    .split('\n')
    .map((row) => row.trim())
    .find(Boolean)
  return line || '空白笔记'
}

function setFlow(content: string) {
  if (!active.value) return
  active.value.content = content
  scheduleSave()
}

function setSheet(content: string) {
  if (!active.value) return
  active.value.content = content
  scheduleSave()
}

function setBoard(content: string) {
  if (!active.value) return
  active.value.content = content
  scheduleSave()
}

function timeLabel(ms: number) {
  const diff = Date.now() - ms
  if (diff < 60_000) return '刚刚'
  if (diff < 3_600_000) return `${Math.floor(diff / 60_000)} 分钟前`
  if (diff < 86_400_000) return `${Math.floor(diff / 3_600_000)} 小时前`
  const date = new Date(ms)
  return `${date.getMonth() + 1}/${date.getDate()}`
}

function escapeHtml(value: string) {
  return value
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;')
}

function renderMarkdown(source: string) {
  const blocks: string[] = []
  let text = escapeHtml(source).replace(/```([\s\S]*?)```/g, (_, code: string) => {
    blocks.push(`<pre><code>${code.replace(/^\n/, '')}</code></pre>`)
    return `\u0000${blocks.length - 1}\u0000`
  })
  text = text.replace(/`([^`]+)`/g, '<code>$1</code>')
  text = text.replace(/^###### (.*)$/gm, '<h6>$1</h6>')
  text = text.replace(/^##### (.*)$/gm, '<h5>$1</h5>')
  text = text.replace(/^#### (.*)$/gm, '<h4>$1</h4>')
  text = text.replace(/^### (.*)$/gm, '<h3>$1</h3>')
  text = text.replace(/^## (.*)$/gm, '<h2>$1</h2>')
  text = text.replace(/^# (.*)$/gm, '<h1>$1</h1>')
  text = text.replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>')
  text = text.replace(/(^|[\s])\*([^*\n]+)\*/g, '$1<em>$2</em>')
  text = text.replace(/!\[([^\]]*)\]\((https?:\/\/[^\s)]+)\)/g, '<img src="$2" alt="$1" />')
  text = text.replace(/\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)/g, '<a href="$2" target="_blank" rel="noreferrer">$1</a>')
  text = text.replace(/^(?:- .*(?:\n|$))+/gm, (block) => {
    const items = block
      .trim()
      .split('\n')
      .map((line) => `<li>${line.replace(/^- /, '')}</li>`)
      .join('')
    return `<ul>${items}</ul>`
  })
  text = text
    .split(/\n{2,}/)
    .map((part) => {
      if (/^<(h\d|ul|pre)/.test(part) || part.startsWith('\u0000')) return part
      return `<p>${part.replace(/\n/g, '<br>')}</p>`
    })
    .join('')
  return text.replace(/\u0000(\d+)\u0000/g, (_, index: string) => blocks[Number(index)] || '')
}

let notesAlive = true
function onKeydown(event: KeyboardEvent) {
  if (!notesAlive) return
  if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 's') {
    event.preventDefault()
    scheduleSave()
    message.success('已保存')
  }
}

watch(storageKey, () => {
  currentFolder.value = ''
  loadLocal()
  void syncAll()
})

watch(
  () => [cloud.loggedIn, cloud.dataMode] as const,
  () => {
    void syncAll()
  },
)

onMounted(() => {
  notesAlive = true
  loadLocal()
  void syncAll()
  window.addEventListener('keydown', onKeydown)
})

onActivated(() => {
  notesAlive = true
})

onDeactivated(() => {
  notesAlive = false
  saveLocal()
})

onUnmounted(() => {
  notesAlive = false
  window.clearTimeout(saveTimer)
  window.removeEventListener('keydown', onKeydown)
  saveLocal()
})
</script>

<template>
  <div class="notes" :style="{ '--list-w': listWidth + 'px' }">
    <aside class="list">
      <div class="list-tools">
        <label class="search">
          <NIcon :size="14"><SearchOutline /></NIcon>
          <input v-model="query" placeholder="搜索笔记" />
        </label>
        <button type="button" class="new" title="新建" @click="openCreate">
          <NIcon :size="16"><AddOutline /></NIcon>
        </button>
      </div>
      <div v-if="folderTrail.length && !query.trim()" class="crumb">
        <button type="button" @click="currentFolder = ''">
          <NIcon :size="13"><ChevronBackOutline /></NIcon>
          全部
        </button>
        <button
          v-for="folder in folderTrail"
          :key="folder.id"
          type="button"
          :class="{ on: folder.id === currentFolder }"
          @click="currentFolder = folder.id"
        >
          {{ folder.title.trim() || '未命名文件夹' }}
        </button>
      </div>
      <div class="items">
        <div
          v-for="item in visible"
          :key="item.id"
          role="button"
          tabindex="0"
          class="item"
          :class="{ on: item.id === activeId, folder: item.kind === 'folder', 'menu-open': itemMenu.show && itemMenu.id === item.id }"
          @click="selectNote(item)"
          @keydown.enter.prevent="selectNote(item)"
          @contextmenu.prevent.stop="openItemMenu($event, item)"
        >
          <div class="item-head">
            <strong>
              <NIcon v-if="item.kind === 'folder'" :size="14"><FolderOutline /></NIcon>
              <NIcon v-else-if="item.pinned" :size="12"><Star /></NIcon>
              <span class="item-title-text">{{ item.title.trim() || (item.kind === 'folder' ? '未命名文件夹' : '无标题') }}</span>
            </strong>
            <button
              type="button"
              class="item-more"
              title="更多操作"
              @click.stop="openItemMenu($event, item, $event.currentTarget as HTMLElement)"
            >
              <NIcon :size="15"><EllipsisHorizontal /></NIcon>
            </button>
          </div>
          <span class="item-sub">
            <NIcon :size="13" :style="{ color: kindMeta(item.kind).color }">
              <component :is="kindMeta(item.kind).icon" />
            </NIcon>
            <span class="item-snippet">{{ snippet(item) }}</span>
            <em class="item-time">{{ timeLabel(item.updated_ms) }}</em>
          </span>
        </div>
        <p v-if="!visible.length" class="empty-list">{{ query.trim() ? '没有匹配的笔记' : '这里还是空的' }}</p>
      </div>
    </aside>
    <div class="splitter" :class="{ on: resizing }" title="拖动调整宽度" @mousedown.prevent="startResize" />

    <section v-if="active" class="editor">
      <header>
        <input v-model="active.title" class="title" placeholder="无标题" @input="scheduleSave()" />
        <div class="tools">
          <span class="sync" :class="{ bad: syncText.includes('失败') }">
            <NIcon :size="14"><CloudDoneOutline /></NIcon>
            {{ syncing ? '正在同步' : syncText }}
          </span>
          <button v-if="active.kind === 'markdown'" type="button" @click="imageInput?.click()">
            <NIcon :size="15"><ImageOutline /></NIcon>
            图片
          </button>
          <button v-if="active.kind === 'markdown'" type="button" @click="preview = !preview">
            <NIcon :size="15"><EyeOutline v-if="!preview" /><CreateOutline v-else /></NIcon>
            {{ preview ? '编辑' : '预览' }}
          </button>
          <div v-if="active.kind === 'doc'" class="ai-wrap">
            <button type="button" :class="{ on: aiOpen }" @click="aiOpen = !aiOpen">
              <NIcon :size="15"><SparklesOutline /></NIcon>
              AI 帮写
            </button>
            <div v-if="aiOpen" class="ai-pop">
              <textarea v-model="aiPrompt" rows="4" placeholder="比如：写一份项目周报，包含本周进展、风险和下周计划" @keydown.meta.enter="aiWrite" @keydown.ctrl.enter="aiWrite" />
              <div class="ai-actions">
                <button type="button" class="ghost" @click="aiOpen = false">取消</button>
                <button type="button" class="create" :disabled="aiBusy" @click="aiWrite">{{ aiBusy ? '正在写' : '帮我写' }}</button>
              </div>
            </div>
          </div>
          <button type="button" @click="togglePin">
            <NIcon :size="15"><Star v-if="active.pinned" /><StarOutline v-else /></NIcon>
            {{ active.pinned ? '已置顶' : '置顶' }}
          </button>
          <button type="button" class="danger" @click="removeNote">
            <NIcon :size="15"><TrashOutline /></NIcon>
            {{ confirmDelete ? '确认删除' : '删除' }}
          </button>
        </div>
      </header>
      <RichNote
        v-if="active.kind === 'doc'"
        ref="richRef"
        :note-id="active.id"
        :model-value="active.content"
        @update:model-value="setRich"
        @pick-image="imageInput?.click()"
        @paste-image="insertImage"
      />
      <textarea
        v-else-if="active.kind === 'markdown' && !preview"
        ref="bodyRef"
        v-model="active.content"
        class="body"
        placeholder="支持 Markdown。可以写标题、列表、代码，也可以插入图片。"
        @input="scheduleSave()"
      />
      <article v-else-if="active.kind === 'markdown'" class="preview" v-html="previewHtml" />
      <MindMap
        v-else-if="active.kind === 'mind'"
        :model-value="active.content"
        @update:model-value="setMind"
      />
      <FlowChart
        v-else-if="active.kind === 'flow'"
        :key="active.id"
        :model-value="active.content"
        @update:model-value="setFlow"
      />
      <SheetGrid
        v-else-if="active.kind === 'sheet'"
        :key="active.id"
        :model-value="active.content"
        @update:model-value="setSheet"
      />
      <BoardCanvas
        v-else-if="active.kind === 'board'"
        :key="active.id"
        :model-value="active.content"
        @update:model-value="setBoard"
      />
      <input ref="imageInput" class="file" type="file" accept="image/*" @change="insertImage" />
    </section>

    <section v-else class="editor blank">
        <template v-if="currentFolderNote">
        <input v-model="currentFolderNote.title" class="title" placeholder="文件夹名称" @input="scheduleSave(currentFolderNote)" />
        <p>{{ visible.length ? '从左边打开一篇，或继续新建' : '这个文件夹还是空的' }}</p>
        <button type="button" class="create" @click="openCreate">新建</button>
        <button type="button" class="quiet danger" @click="deleteFolder">
          {{ pendingFolder === currentFolder ? '确认删除文件夹及里面的内容' : '删除文件夹' }}
        </button>
      </template>
      <template v-else>
        <NIcon class="note-art" size="34"><DocumentTextOutline /></NIcon>
        <h2>创建第一篇笔记</h2>
        <span>{{ cloud.loggedIn ? '登录状态下会同步到云端' : '登录后可在其他设备继续编辑' }}</span>
        <button type="button" class="create" @click="openCreate">新建笔记</button>
      </template>
    </section>

    <div v-if="createOpen" class="mask" @click.self="createOpen = false">
      <div class="dialog" role="dialog" aria-label="新建笔记">
        <header>
          <h3>新建笔记</h3>
          <button type="button" class="close" @click="createOpen = false">关闭</button>
        </header>
        <div class="kinds">
          <button
            v-for="item in CREATE_KINDS"
            :key="item.kind"
            type="button"
            class="kind"
            :class="{ on: draftKind === item.kind }"
            @click="draftKind = item.kind"
          >
            <span class="tile" :style="{ background: item.color }">
              <NIcon :size="22"><component :is="item.icon" /></NIcon>
            </span>
            {{ item.label }}
          </button>
          <button type="button" class="kind" :class="{ on: draftKind === 'folder' }" @click="draftKind = 'folder'">
            <span class="tile" style="background: #f5b942">
              <NIcon :size="22"><FolderOutline /></NIcon>
            </span>
            文件夹
          </button>
        </div>
        <label class="extra">
          <span>{{ draftKind === 'folder' ? '文件夹名称' : '文件名称' }}</span>
          <input
            v-model="draftName"
            :placeholder="draftKind === 'folder' ? '文件夹名称' : '文件名称'"
            @keydown.enter="confirmCreate"
          />
        </label>
        <div class="dialog-actions">
          <button type="button" class="ghost" @click="createOpen = false">取消</button>
          <button type="button" class="create" @click="confirmCreate">创建</button>
        </div>
      </div>
    </div>

    <NModal v-model:show="renameModal.show" preset="card" title="重命名" style="width: 380px" :bordered="false">
      <NInput
        v-model:value="renameModal.value"
        placeholder="输入新名称"
        autofocus
        @keyup.enter="saveRename"
      />
      <template #footer>
        <div style="display: flex; justify-content: flex-end; gap: 8px">
          <NButton size="small" @click="renameModal.show = false">取消</NButton>
          <NButton size="small" type="primary" @click="saveRename">确定</NButton>
        </div>
      </template>
    </NModal>

    <Teleport to="body">
      <div v-if="itemMenu.show" class="xb-ctx-layer" @mousedown.self="closeItemMenu" @contextmenu.self.prevent="closeItemMenu">
        <div class="xb-ctx-menu" :style="{ left: `${itemMenu.x}px`, top: `${itemMenu.y}px` }" @mousedown.stop @contextmenu.prevent>
          <template v-for="(opt, index) in itemMenuOptions" :key="String(opt.key ?? index)">
            <div v-if="opt.type === 'divider'" class="xb-ctx-sep" />
            <div
              v-else
              class="xb-ctx-item"
              :class="{ disabled: opt.disabled, danger: opt.key === 'remove' }"
              @click="pickItemMenu(opt)"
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
.notes {
  display: flex;
  flex: 1 1 0;
  flex-direction: row;
  width: 100%;
  min-width: 0;
  height: 100%;
  min-height: 0;
  background: var(--xb-bg);
}

.list {
  background: var(--xb-surface-inset);
  width: var(--list-w);
  flex: none;
  min-height: 0;
  border-right: 0;
  display: flex;
  flex-direction: column;
}

.splitter {
  position: relative;
  flex: 0 0 8px;
  width: 8px;
  margin: 0 -4px;
  cursor: col-resize;
  z-index: 2;
}

.splitter::after {
  content: '';
  position: absolute;
  top: 0;
  bottom: 0;
  left: 3px;
  width: 1px;
  background: var(--xb-border);
}

.splitter:hover::after,
.splitter.on::after {
  width: 1px;
  background: var(--xb-primary-border);
}

.list-tools {
  display: flex;
  gap: 8px;
  padding: 12px;
}

.search {
  flex: 1;
  display: flex;
  align-items: center;
  gap: 6px;
  height: 32px;
  padding: 0 8px;
  border: 1px solid var(--xb-border-soft);
  border-radius: 8px;
  color: var(--xb-text-muted);
}

.search input {
  width: 100%;
  border: 0;
  outline: none;
  background: transparent;
  color: var(--xb-text);
  font-size: 13px;
}

.new,
.create {
  border: 0;
  background: var(--xb-primary);
  color: var(--xb-on-primary);
  border-radius: 8px;
  cursor: pointer;
}

.new {
  width: 32px;
  height: 32px;
  display: grid;
  place-items: center;
}

.items {
  min-height: 0;
  overflow: auto;
  padding: 0 8px 12px;
}

.item {
  width: 100%;
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 10px;
  border: 0;
  border-radius: 8px;
  background: transparent;
  text-align: left;
  cursor: pointer;
  color: inherit;
}

.item.on { box-shadow: inset 3px 0 var(--xb-primary); }
.item.on strong { color: var(--xb-primary); }
.item.on,
.item:hover,
.item.menu-open {
  background: var(--xb-primary-soft);
}

.item-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  min-width: 0;
}

.item strong {
  display: flex;
  align-items: center;
  gap: 4px;
  flex: 1;
  min-width: 0;
  font-size: 13px;
  font-weight: 600;
}

.item .item-title-text {
  font-size: 13px;
  font-weight: 600;
  color: inherit;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.item-more {
  flex-shrink: 0;
  width: 24px;
  height: 24px;
  padding: 0;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--xb-text-muted);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  opacity: 0;
  pointer-events: none;
  transition: opacity 0.12s, background 0.12s, color 0.12s;
}

.item:hover .item-more,
.item.menu-open .item-more {
  opacity: 1;
  pointer-events: auto;
}

.item-more:hover {
  background: rgba(0, 0, 0, 0.07);
  color: var(--xb-text);
}

html.dark .item-more:hover {
  background: rgba(255, 255, 255, 0.1);
}

.item span,
.item em,
.empty-list,
.blank span {
  font-size: 12px;
  color: var(--xb-text-muted);
  font-style: normal;
}

.item .item-sub {
  display: flex;
  align-items: center;
  gap: 5px;
  min-width: 0;
}

.item .item-snippet {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.item .item-time {
  flex-shrink: 0;
  margin-left: 6px;
  font-size: 11px;
  color: var(--xb-text-muted);
  font-style: normal;
  white-space: nowrap;
}

.empty-list {
  margin: 16px 8px;
}

.editor {
  flex: 1;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
  display: flex;
  flex-direction: column;
}

.editor header {
  padding: 14px 18px 8px;
}

.title {
  width: 100%;
  border: 0;
  outline: none;
  background: transparent;
  color: var(--xb-text);
  font-size: 22px;
  font-weight: 600;
}

.tools {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 4px;
  margin-top: 8px;
}

.tools button,
.sync {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 28px;
  padding: 0 8px;
  border: 0;
  border-radius: 7px;
  background: transparent;
  color: var(--xb-text-secondary);
  font-size: 12px;
}

.tools button {
  cursor: pointer;
}

.tools button:hover,
.tools button.on {
  background: var(--xb-primary-soft);
  color: var(--xb-text);
}

.ai-wrap {
  position: relative;
}

.ai-pop {
  position: absolute;
  z-index: 12;
  top: calc(100% + 6px);
  right: 0;
  width: 300px;
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 12px;
  border: 1px solid var(--xb-border);
  border-radius: 12px;
  background: var(--xb-bg);
  box-shadow: 0 16px 40px rgba(0, 0, 0, 0.14);
}

.ai-pop textarea {
  width: 100%;
  min-height: 88px;
  padding: 8px 10px;
  border: 1px solid var(--xb-border);
  border-radius: 8px;
  background: transparent;
  color: var(--xb-text);
  font: inherit;
  font-size: 13px;
  resize: vertical;
}

.ai-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}

.ai-pop .ghost,
.ai-pop .create {
  height: 32px;
  padding: 0 12px;
  border-radius: 8px;
  font-size: 13px;
}

.ai-pop .ghost {
  border: 1px solid var(--xb-border);
  background: transparent;
  color: var(--xb-text);
}

.ai-pop .create {
  border: 0;
  background: var(--xb-primary);
  color: var(--xb-on-primary);
}

.sync {
  margin-right: auto;
  padding-left: 0;
  color: var(--xb-text-muted);
}

.sync.bad,
.danger {
  color: #e11d48;
}

.body,
.preview {
  flex: 1;
  min-height: 0;
  margin: 0 18px 16px;
  overflow: auto;
}

.body {
  border: 0;
  outline: none;
  resize: none;
  background: transparent;
  color: var(--xb-text);
  font: 14px/1.7 var(--xb-font);
}

.preview {
  font-size: 14px;
  line-height: 1.7;
  color: var(--xb-text);
}

.preview :deep(h1),
.preview :deep(h2),
.preview :deep(h3) {
  margin: 0.8em 0 0.4em;
  line-height: 1.3;
}

.preview :deep(p) {
  margin: 0 0 0.8em;
}

.preview :deep(ul) {
  margin: 0 0 0.8em;
  padding-left: 1.2em;
}

.preview :deep(code) {
  padding: 1px 4px;
  border-radius: 4px;
  background: var(--xb-primary-soft);
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 0.92em;
}

.preview :deep(pre) {
  margin: 0 0 0.8em;
  padding: 10px 12px;
  border-radius: 8px;
  background: var(--xb-surface-inset);
  overflow: auto;
}

.preview :deep(pre code) {
  padding: 0;
  background: transparent;
}

.preview :deep(img) {
  max-width: 100%;
  border-radius: 8px;
}

.preview :deep(a) {
  color: var(--xb-text);
}

.file {
  display: none;
}

.blank:has(.note-art) {
  background: radial-gradient(ellipse at center, var(--xb-primary-soft), transparent 58%);
}
.blank h2 { font-size: 18px; color: var(--xb-text); margin: 6px 0 0; }
.note-art { color: var(--xb-primary); }
.blank h2 ~ .create { margin-top: 10px; }
.blank {
  align-items: center;
  justify-content: center;
  gap: 10px;
  color: var(--xb-text-secondary);
}

.create {
  height: 34px;
  padding: 0 14px;
}

.create:disabled {
  opacity: 0.6;
  cursor: default;
}

.crumb {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  padding: 0 12px 8px;
}

.crumb button {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  max-width: 120px;
  height: 24px;
  padding: 0 6px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--xb-text-secondary);
  font-size: 12px;
  cursor: pointer;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.crumb button.on,
.crumb button:hover {
  background: var(--xb-primary-soft);
  color: var(--xb-text);
}

.blank .title {
  width: min(360px, 80%);
  text-align: center;
}

.quiet {
  border: 0;
  background: transparent;
  cursor: pointer;
  font-size: 12px;
}

.mask {
  position: fixed;
  inset: 0;
  z-index: 30;
  display: grid;
  place-items: center;
  background: rgba(15, 18, 24, 0.36);
}

.dialog {
  width: min(560px, calc(100vw - 32px));
  padding: 18px 18px 16px;
  border-radius: 16px;
  background: var(--xb-bg);
  box-shadow: 0 18px 50px rgba(0, 0, 0, 0.18);
}

.dialog header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 14px;
}

.dialog h3 {
  margin: 0;
  font-size: 16px;
}

.close {
  border: 0;
  background: transparent;
  color: var(--xb-text-muted);
  cursor: pointer;
}

.kinds {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 10px;
}

.kind {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
  padding: 12px 8px 10px;
  border: 1.5px solid transparent;
  border-radius: 12px;
  background: transparent;
  color: var(--xb-text-secondary);
  font-size: 12px;
  font-weight: 500;
  cursor: pointer;
  transition: background 0.16s ease, border-color 0.16s ease, color 0.16s ease, box-shadow 0.16s ease;
}

.kind:hover {
  background: var(--xb-hover, rgba(128, 128, 128, 0.06));
  color: var(--xb-text);
}

.kind.on {
  border-color: transparent;
  background: color-mix(in srgb, var(--xb-primary) 7%, var(--xb-surface, transparent));
  color: var(--xb-text);
  font-weight: 600;
}

.kind.on::after {
  content: '';
  position: absolute;
  top: 7px;
  right: 7px;
  width: 16px;
  height: 16px;
  border-radius: 50%;
  background: var(--xb-primary)
    url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 12 12' fill='none'%3E%3Cpath d='M2.8 6.2L5 8.4L9.4 3.8' stroke='white' stroke-width='1.7' stroke-linecap='round' stroke-linejoin='round'/%3E%3C/svg%3E")
    center / 10px 10px no-repeat;
}

.tile {
  width: 44px;
  height: 44px;
  display: grid;
  place-items: center;
  border-radius: 12px;
  color: #fff;
  box-shadow: 0 4px 10px -2px rgba(0, 0, 0, 0.12);
  transition: transform 0.16s ease, box-shadow 0.16s ease;
}

.kind:hover .tile,
.kind.on .tile {
  transform: translateY(-1px);
  box-shadow: 0 6px 14px -3px rgba(0, 0, 0, 0.18);
}

.dialog-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  margin-top: 16px;
}

.ghost {
  height: 34px;
  padding: 0 14px;
  border: 1px solid var(--xb-border);
  border-radius: 8px;
  background: transparent;
  color: var(--xb-text);
  cursor: pointer;
}

.name-step {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 4px;
}

.back {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  height: 28px;
  margin-bottom: 8px;
  padding: 0 6px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--xb-text-secondary);
  font-size: 12px;
  cursor: pointer;
}

.back:hover {
  background: var(--xb-primary-soft);
  color: var(--xb-text);
}

.name-step .extra {
  width: 100%;
  margin-top: 8px;
  padding-top: 0;
  border-top: 0;
}

.name-step > .create {
  margin-top: 14px;
}

.extra {
  display: flex;
  flex-direction: column;
  gap: 8px;
  margin-top: 16px;
  padding-top: 14px;
  border-top: 1px solid var(--xb-border-soft);
  color: var(--xb-text-secondary);
  font-size: 12px;
}

.extra span {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}

.extra input,
.extra textarea {
  width: 100%;
  border: 1px solid var(--xb-border);
  border-radius: 8px;
  background: transparent;
  color: var(--xb-text);
  font: inherit;
  font-size: 13px;
}

.extra input {
  height: 34px;
  padding: 0 10px;
}

.extra textarea {
  padding: 8px 10px;
  resize: vertical;
}

.extra .create {
  align-self: flex-start;
}

@media (max-width: 760px) {
  .notes {
    flex-direction: column;
  }
  .list {
    width: 100%;
    max-height: 220px;
    border-bottom: 1px solid var(--xb-border);
  }
  .splitter {
    display: none;
  }
  .kinds {
    grid-template-columns: repeat(3, 1fr);
  }
}
</style>
