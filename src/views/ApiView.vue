<script setup lang="ts">
defineOptions({ name: 'ApiView' })

import { computed, defineAsyncComponent, h, markRaw, onActivated, onDeactivated, onMounted, onUnmounted, ref, watch, type VNode } from 'vue'
import { useRoute } from 'vue-router'
import {
  useDialog,
  useMessage,
  NButton,
  NDropdown,
  NIcon,
  NInput,
  NInputNumber,
  NModal,
  NSelect,
  NTabPane,
  NTabs,
  NTooltip,
  type DropdownOption,
  type SelectOption,
} from 'naive-ui'
import {
  RadioOutline,
  SpeedometerOutline,
  PaperPlaneOutline,
  ListOutline,
  AddOutline,
  ArrowBackOutline,
  ChevronDownOutline,
  ChevronForwardOutline,
  CodeSlashOutline,
  CopyOutline,
  CubeOutline,
  DocumentTextOutline,
  EllipsisHorizontalOutline,
  FilmOutline,
  GlobeOutline,
  ImageOutline,
  PauseOutline,
  CreateOutline,
  PlayOutline,
  SearchOutline,
  ShieldCheckmarkOutline,
  SquareOutline,
  TrashOutline,
} from '@vicons/ionicons5'
import { api, type MitmFlow } from '@/api'
import { useMitmStore } from '@/stores/mitm'
import LineNumberEditor from '@/components/LineNumberEditor.vue'
import WorkspaceLayout from '@/components/WorkspaceLayout.vue'
import NetworkIllustration from '@/components/api/NetworkIllustration.vue'
import ApiResponsePane from '@/components/api/ApiResponsePane.vue'
import { usePageAlive } from '@/composables/usePageAlive'
import { useAiDrawerStore } from '@/stores/aiDrawer'

const ApiLoadTest = defineAsyncComponent(() => import('@/components/ApiLoadTest.vue'))
import type { LoadHit } from '@/utils/loadTest'
import {
  createTab,
  useApiTesterStore,
  type ApiCollection,
  type ApiTab,
  type ApiTestCase,
  type TestCaseGroup,
  type AuthType,
  type BodyKind,
  type HttpMethod,
  type KvFieldKind,
  type KvRow,
} from '@/stores/apiTester'
import { looksLikeCurl, parseCurl, parseHttpMessage, toAxios, toCurl, toExportMarkdown, toFetch, toGo, toJava, toPython } from '@/utils/curlHttp'
import { menuIcon } from '@/components/icons/lucideIcons'

const message = useMessage()
const dialog = useDialog()
const route = useRoute()
const store = useApiTesterStore()
const mitm = useMitmStore()
const paneAlive = usePageAlive()

const METHODS: { label: string; value: HttpMethod }[] = [
  { label: 'GET', value: 'GET' },
  { label: 'POST', value: 'POST' },
  { label: 'PUT', value: 'PUT' },
  { label: 'PATCH', value: 'PATCH' },
  { label: 'DELETE', value: 'DELETE' },
  { label: 'HEAD', value: 'HEAD' },
  { label: 'OPTIONS', value: 'OPTIONS' },
]

const editorTab = ref<'params' | 'headers' | 'body' | 'script' | 'auth' | 'settings'>('params')
const respTab = ref<'headers' | 'body' | 'cookies' | 'perf'>('body')
const bodyView = ref<'json' | 'tree' | 'raw' | 'hex'>('json')
const respSearchOpen = ref(false)
const respSearch = ref('')
const jsonExpanded = ref(true)
const showImport = ref(false)
const importKind = ref<'curl' | 'raw'>('curl')
const importText = ref('')
const showCookies = ref(false)
const showEnv = ref(false)
const reqSplit = ref<number | null>(Number(localStorage.getItem('xb-api-req-w')) || null)
const splitting = ref(false)
const aiOpen = ref(false)
const respCollapsed = ref(false)
const aiWidth = ref(Number(localStorage.getItem('xb-api-ai-width')) || 380)
const aiResizing = ref(false)
const loadFocusToken = ref('')
const AI_MIN = 280
const AI_MAX = 640

const tab = computed(() => store.active)
const settingsOpen = ref(true)
const fileInput = ref<HTMLInputElement | null>(null)
const formFileInput = ref<HTMLInputElement | null>(null)
const formFileTarget = ref<KvRow | null>(null)

const formFieldOptions: DropdownOption[] = [
  { label: '文本', key: 'text' },
  { label: '多行文本', key: 'textarea' },
  { label: '文件', key: 'file' },
]

const BODY_TYPES: { label: string; value: BodyKind }[] = [
  { label: '无', value: 'none' },
  { label: 'JSON', value: 'json' },
  { label: 'Text', value: 'text' },
  { label: 'XML', value: 'xml' },
  { label: 'Raw', value: 'raw' },
  { label: 'Form-data', value: 'form' },
  { label: 'Urlencode', value: 'urlencoded' },
  { label: '文件', value: 'file' },
]

const AUTH_TYPES: { label: string; value: AuthType }[] = [
  { label: '无', value: 'none' },
  { label: 'Basic Auth', value: 'basic' },
  { label: 'Bearer Token', value: 'bearer' },
  { label: 'API Key', value: 'apikey' },
  { label: 'Digest Auth', value: 'digest' },
]

const bodyTypeOptions: DropdownOption[] = BODY_TYPES.map((item) => ({ label: item.label, key: item.value }))
const authTypeOptions: DropdownOption[] = AUTH_TYPES.map((item) => ({ label: item.label, key: item.value }))

const bodyTypeLabel = computed(() => BODY_TYPES.find((item) => item.value === tab.value?.bodyKind)?.label || '无')
const authTypeLabel = computed(() => AUTH_TYPES.find((item) => item.value === tab.value?.authType)?.label || '无')
const bodyHasContent = computed(() => {
  const current = tab.value
  if (!current || current.bodyKind === 'none') return false
  if (current.bodyKind === 'form' || current.bodyKind === 'urlencoded') return kvFilled(current.form).length > 0
  if (current.bodyKind === 'file') return Boolean(current.fileName || current.bodyText)
  return Boolean(current.bodyText.trim())
})
const SCRIPT_HINT = `# 测试脚本，发送后执行
# status 200
# body contains ok`

const moreOptions: DropdownOption[] = [
  { label: '下载响应', key: 'download' },
  { label: '重置', key: 'reset' },
  { label: '清除', key: 'clear' },
  { type: 'divider', key: 'd1' },
  { label: '导入报文', key: 'import-raw' },
  { label: '导入 cURL', key: 'import-curl' },
  { label: '导出 cURL', key: 'export-curl' },
  { label: '保存', key: 'save' },
  { label: '我的集合', key: 'collections' },
  { label: '生成代码', key: 'gen-code' },
  { label: '添加接口测试', key: 'add-load' },
  { label: '生成测试用例', key: 'gen-cases' },
  { type: 'divider', key: 'd2' },
  { label: '请求历史', key: 'history' },
  { label: '管理 Cookie', key: 'cookies' },
  { label: '环境变量', key: 'env' },
]

const CODE_LANGS = [
  { id: 'curl', label: 'cURL' },
  { id: 'fetch', label: 'fetch' },
  { id: 'axios', label: 'Axios' },
  { id: 'python', label: 'Python' },
  { id: 'java', label: 'Java' },
  { id: 'go', label: 'Go' },
] as const

const showCode = ref(false)
const codeLang = ref<(typeof CODE_LANGS)[number]['id']>('curl')

function methodColor(method: string) {
  switch (method) {
    case 'GET':
      return '#16a34a'
    case 'POST':
      return '#d97706'
    case 'PUT':
      return '#2563eb'
    case 'PATCH':
      return '#7c3aed'
    case 'DELETE':
      return '#dc2626'
    default:
      return 'var(--xb-text-secondary)'
  }
}

function kvBlank(row: KvRow) {
  return !row.key.trim() && !row.value.trim() && !row.fileName
}

function ensureRows(rows: KvRow[]) {
  if (!rows.length || !kvBlank(rows[rows.length - 1])) {
    rows.push(store.emptyRow())
  }
}

function kvFilled(rows: KvRow[]) {
  return rows.filter((r) => !kvBlank(r))
}

function kvAllChecked(rows: KvRow[]) {
  const filled = kvFilled(rows)
  return filled.length > 0 && filled.every((r) => r.enabled)
}

function kvSomeChecked(rows: KvRow[]) {
  const filled = kvFilled(rows)
  return filled.some((r) => r.enabled) && !kvAllChecked(rows)
}

function toggleKvAll(rows: KvRow[], checked: boolean) {
  for (const row of rows) {
    if (!kvBlank(row)) row.enabled = checked
  }
}

function removeKvRow(rows: KvRow[], id: string) {
  const idx = rows.findIndex((r) => r.id === id)
  if (idx >= 0) rows.splice(idx, 1)
  ensureRows(rows)
}

function removeCheckedKv(rows: KvRow[]) {
  const next = rows.filter((r) => !r.enabled || kvBlank(r))
  rows.splice(0, rows.length, ...next)
  ensureRows(rows)
}

function copyKv(rows: KvRow[]) {
  const text = kvFilled(rows)
    .filter((r) => r.enabled)
    .map((r) => (r.kind === 'file' ? `${r.key}=@${r.fileName || r.value}` : `${r.key}=${r.value}`))
    .join('\n')
  copyText(text || '', text ? '已复制参数' : '没有可复制的参数')
}

function renderMethodLabel(option: SelectOption) {
  return h('span', { class: 'method-opt', style: { color: methodColor(String(option.value)) } }, String(option.label))
}

function renderMethodTag({ option }: { option: SelectOption }) {
  return renderMethodLabel(option)
}

function onKvInput(row: KvRow, rows: KvRow[]) {
  if (!kvBlank(row)) row.enabled = true
  ensureRows(rows)
}

function setFormFieldKind(row: KvRow, key: string) {
  const kind = key as KvFieldKind
  row.kind = kind
  if (kind !== 'file') {
    row.fileB64 = ''
    row.fileMime = ''
  } else {
    if (!row.fileName) pickFormFile(row)
  }
  if (!kvBlank(row)) row.enabled = true
  if (tab.value) ensureRows(tab.value.form)
}

function pickFormFile(row: KvRow) {
  formFileTarget.value = row
  formFileInput.value?.click()
}

function onFormFile(ev: Event) {
  const row = formFileTarget.value
  const input = ev.target as HTMLInputElement
  const file = input.files?.[0]
  input.value = ''
  if (!row || !file) return
  if (file.size > 20 * 1024 * 1024) {
    message.warning('文件超过 20MB，请换更小的文件')
    return
  }
  const reader = new FileReader()
  reader.onload = () => {
    const data = String(reader.result || '')
    row.kind = 'file'
    row.fileName = file.name
    row.fileMime = file.type || 'application/octet-stream'
    row.fileB64 = data.includes(',') ? data.slice(data.indexOf(',') + 1) : data
    row.value = file.name
    row.enabled = true
    if (tab.value) ensureRows(tab.value.form)
  }
  reader.readAsDataURL(file)
}

function onToggleAll(rows: KvRow[], ev: Event) {
  toggleKvAll(rows, (ev.target as HTMLInputElement).checked)
}

function kvPayload(rows: KvRow[]) {
  return rows
    .filter((r) => r.enabled && r.key.trim())
    .map((r) => ({
      key: r.key,
      value: r.kind === 'file' ? '' : r.value,
      enabled: true,
      kind: r.kind || 'text',
      fileName: r.fileName,
      fileMime: r.fileMime,
      fileB64: r.fileB64,
    }))
}

function applyAuth(current: ApiTab, headers: KvRow[], params: KvRow[]) {
  if (current.authType === 'inherit' || current.authType === 'none') {
    return { headers, params }
  }
  if (current.authType === 'bearer' && current.authToken.trim()) {
    headers = headers.filter((h) => h.key.toLowerCase() !== 'authorization')
    headers.push({ id: 'auth', enabled: true, key: 'Authorization', value: `Bearer ${store.applyEnv(current.authToken)}` })
  } else if ((current.authType === 'basic' || current.authType === 'digest') && current.authUser) {
    const token = btoa(`${store.applyEnv(current.authUser)}:${store.applyEnv(current.authPass)}`)
    headers = headers.filter((h) => h.key.toLowerCase() !== 'authorization')
    headers.push({ id: 'auth', enabled: true, key: 'Authorization', value: `Basic ${token}` })
  } else if (current.authType === 'apikey' && current.authKey.trim()) {
    const row = { id: 'apikey', enabled: true, key: store.applyEnv(current.authKey), value: store.applyEnv(current.authValue) }
    if (current.authIn === 'query') params = [...params, row]
    else headers = [...headers, row]
  }
  return { headers, params }
}

function buildBody(current: ApiTab) {
  if (current.bodyKind === 'none') {
    return { bodyKind: 'none', bodyText: '', form: [] as KvRow[] }
  }
  if (current.bodyKind === 'urlencoded' || current.bodyKind === 'form') {
    return { bodyKind: current.bodyKind, bodyText: '', form: current.form }
  }
  return { bodyKind: current.bodyKind, bodyText: store.applyEnv(current.bodyText), form: [] as KvRow[] }
}

function prettyBody(text: string, contentType: string) {
  if (!text) return ''
  if (contentType.includes('json') || /^[\[{]/.test(text.trim())) {
    try {
      return JSON.stringify(JSON.parse(text), null, 2)
    } catch {
      return text
    }
  }
  return text
}

function tryParseJson(text: string) {
  try {
    return { ok: true as const, value: JSON.parse(text) as unknown }
  } catch {
    return { ok: false as const, value: undefined }
  }
}

const parsedJson = computed(() => {
  const body = tab.value?.response?.body
  if (!body) return undefined
  const parsed = tryParseJson(body)
  return parsed.ok ? parsed.value : undefined
})

const prettyJsonText = computed(() => {
  if (parsedJson.value === undefined) return tab.value?.response?.body || ''
  return JSON.stringify(parsedJson.value, null, 2)
})

const MAX_HEX_BYTES = 256 * 1024

function toHexDump(text: string) {
  const full = new TextEncoder().encode(text)
  const truncated = full.length > MAX_HEX_BYTES
  const bytes = truncated ? full.subarray(0, MAX_HEX_BYTES) : full
  const lines: string[] = []
  for (let i = 0; i < bytes.length; i += 16) {
    const slice = bytes.subarray(i, i + 16)
    const hex = Array.from(slice)
      .map((b) => b.toString(16).padStart(2, '0'))
      .join(' ')
    const ascii = Array.from(slice)
      .map((b) => (b >= 32 && b < 127 ? String.fromCharCode(b) : '.'))
      .join('')
    lines.push(`${i.toString(16).padStart(8, '0')}  ${hex.padEnd(47, ' ')}  ${ascii}`)
  }
  if (truncated) {
    lines.push(`... 响应体较大（共 ${full.length} 字节），Hex 预览已截断至前 ${MAX_HEX_BYTES} 字节`)
  }
  return lines.join('\n') || '（空）'
}

const hexDumpText = computed(() => {
  if (respTab.value !== 'body' || bodyView.value !== 'hex') return ''
  const body = tab.value?.response?.body
  return body != null ? toHexDump(body) : ''
})

function currentRespText() {
  const current = tab.value?.response
  if (!current) return ''
  if (respTab.value === 'headers') return current.headers.map((h) => `${h.name}: ${h.value}`).join('\n')
  if (respTab.value === 'cookies') return current.cookies.join('\n')
  if (bodyView.value === 'hex') return toHexDump(current.body)
  if (bodyView.value === 'json' || bodyView.value === 'tree') return prettyJsonText.value
  return current.body
}

const parsedCookies = computed(() =>
  (tab.value?.response?.cookies || []).map((line) => {
    const parts = line.split(';').map((s) => s.trim()).filter(Boolean)
    const nv = parts[0] || ''
    const eq = nv.indexOf('=')
    const attrs: Record<string, string> = {}
    for (const part of parts.slice(1)) {
      const i = part.indexOf('=')
      if (i < 0) attrs[part.toLowerCase()] = 'true'
      else attrs[part.slice(0, i).trim().toLowerCase()] = part.slice(i + 1).trim()
    }
    return {
      name: eq >= 0 ? nv.slice(0, eq) : nv,
      value: eq >= 0 ? nv.slice(eq + 1) : '',
      domain: attrs.domain || '',
      path: attrs.path || '/',
      extra: attrs.expires || attrs['max-age'] || '',
      raw: line,
    }
  }),
)

const respMoreOptions: DropdownOption[] = [
  { label: '复制响应体', key: 'copy-body' },
  { label: '复制响应头', key: 'copy-headers' },
  { label: '复制 Set-Cookie', key: 'copy-cookies' },
  { label: '下载响应', key: 'download' },
]

function builtHeaders(current: ApiTab) {
  const url = store.applyEnv(current.url.trim())
  let headers = current.headers.map((r) => ({ ...r, key: store.applyEnv(r.key), value: store.applyEnv(r.value) }))
  let params = current.params.map((r) => ({ ...r, key: store.applyEnv(r.key), value: store.applyEnv(r.value) }))
  const applied = applyAuth(current, headers, params)
  headers = applied.headers
  if (current.useCookie) {
    const cookie = store.cookiesForUrl(url)
    if (cookie && !headers.some((h) => h.key.toLowerCase() === 'cookie')) {
      headers.push({ id: 'cookie', enabled: true, key: 'Cookie', value: cookie })
    }
  }
  if (current.omitEmptyEquals) {
    params = params.filter((r) => !r.enabled || r.value !== '')
  }
  return { url, headers, params }
}

function runTests(current: ApiTab, res: { status: number; body: string }) {
  if (!current.scriptEnabled) return
  const lines = current.testScript
    .split(/\n/)
    .map((s) => s.trim())
    .filter(Boolean)
  if (!lines.length) return
  const fails: string[] = []
  for (const line of lines) {
    const status = line.match(/^status\s+(\d+)/i)
    const contains = line.match(/^body\s+contains\s+(.+)/i)
    if (status && res.status !== Number(status[1])) fails.push(`status ${res.status} ≠ ${status[1]}`)
    else if (contains && !res.body.includes(contains[1].trim())) fails.push(`body 不含 ${contains[1].trim()}`)
  }
  if (fails.length) message.warning(`测试未通过：${fails.join('；')}`)
  else message.success(`测试通过 ${lines.length} 条`)
}

const sendTabSeq = new Map<string, number>()

async function send() {
  const current = tab.value
  if (!current) return null
  if (looksLikeCurl(current.url)) absorbCurl(current.url, { silent: true })
  if (!current.url.trim() || looksLikeCurl(current.url)) {
    message.warning(looksLikeCurl(current.url) ? 'cURL 解析失败，请检查命令' : '请输入请求 URL')
    return null
  }
  if (current.bodyKind === 'form') {
    const missing = current.form.filter((r) => r.enabled && r.key.trim() && r.kind === 'file' && !r.fileB64)
    if (missing.length) {
      message.warning(`请选择文件：${missing.map((r) => r.key).join('、')}`)
      return null
    }
  }
  const tabReqSeqMap = sendTabSeq
  const seq = (tabReqSeqMap.get(current.id) || 0) + 1
  tabReqSeqMap.set(current.id, seq)
  current.sending = true
  current.error = ''
  try {
    const built = builtHeaders(current)
    const body = buildBody(current)
    const res = await api.httpRequest({
      method: current.method,
      url: built.url,
      query: kvPayload(built.params),
      headers: kvPayload(built.headers),
      bodyKind: body.bodyKind,
      bodyText: body.bodyText,
      form: kvPayload(body.form),
      timeoutMs: current.timeoutMs,
      followRedirects: current.followRedirects,
      sslVerify: current.sslVerify,
    })
    if (tabReqSeqMap.get(current.id) !== seq) return null
    current.response = markRaw(res)
    current.name = current.name === '未命名' && current.url ? current.url.replace(/^https?:\/\//, '').slice(0, 28) : current.name
    if (current.autoSaveHistory) {
      store.rememberRequest(current, {
        status: res.status,
        time_ms: res.time_ms,
        size: res.size,
        contentType: res.content_type,
        httpVersion: res.http_version,
      })
    }
    if (current.useCookie) store.ingestSetCookie(built.url, res.cookies || [])
    if (current.id === store.activeId) {
      respTab.value = 'body'
      bodyView.value = tryParseJson(res.body).ok ? 'json' : res.is_binary ? 'hex' : 'raw'
      respCollapsed.value = false
    }
    runTests(current, res)
    return res
  } catch (e) {
    if (tabReqSeqMap.get(current.id) !== seq) return null
    current.error = String(e)
    current.response = null
    if (current.autoSaveHistory) store.rememberRequest(current, { error: current.error })
    message.error(current.error)
    return null
  } finally {
    if (tabReqSeqMap.get(current.id) === seq) {
      current.sending = false
    }
  }
}

async function executeLoadHit(source: ApiTab): Promise<LoadHit> {
  const current = createTab(source)
  if (!current.url.trim()) return { ok: false, status: 0, time_ms: 0, size: 0, error: '空 URL' }
  const built = builtHeaders(current)
  const body = buildBody(current)
  try {
    const res = await api.httpRequest({
      method: current.method,
      url: built.url,
      query: kvPayload(built.params),
      headers: kvPayload(built.headers),
      bodyKind: body.bodyKind,
      bodyText: body.bodyText,
      form: kvPayload(body.form),
      timeoutMs: current.timeoutMs,
      followRedirects: current.followRedirects,
      sslVerify: current.sslVerify,
    })
    return { ok: true, status: res.status, time_ms: res.time_ms, size: res.size, error: '' }
  } catch (e) {
    return { ok: false, status: 0, time_ms: 0, size: 0, error: String(e) }
  }
}

function applyFromSnippet(snippet: string) {
  const current = tab.value
  if (!current) return
  const text = snippet.trim()
  const parsed = looksLikeCurl(text) ? parseCurl(text) : parseHttpMessage(text)
  const keepId = current.id
  Object.assign(current, parsed, {
    id: keepId,
    sending: false,
    error: current.error,
    response: current.response,
    timeoutMs: current.timeoutMs,
    followRedirects: current.followRedirects,
  })
}

function absorbCurl(snippet: string, opts?: { silent?: boolean }) {
  const current = tab.value
  if (!current || !looksLikeCurl(snippet)) return false
  try {
    applyFromSnippet(snippet)
    if (!current.url.trim() || looksLikeCurl(current.url)) {
      if (!opts?.silent) message.warning('cURL 里没有解析到 URL')
      return false
    }
    if (current.headers.some((h) => h.enabled && h.key)) editorTab.value = 'headers'
    if (current.bodyKind !== 'none') editorTab.value = 'body'
    if (!opts?.silent) message.success('已解析 cURL')
    return true
  } catch (e) {
    if (!opts?.silent) message.warning(String(e))
    return false
  }
}

function onUrlPaste(e: ClipboardEvent) {
  const text = e.clipboardData?.getData('text') || ''
  if (!looksLikeCurl(text)) return
  e.preventDefault()
  absorbCurl(text)
}

function onUrlBlur() {
  const current = tab.value
  if (current && looksLikeCurl(current.url)) absorbCurl(current.url)
}

async function applyAiRequest(snippet: string) {
  applyFromSnippet(snippet)
  store.workspace = 'request'
  message.success('已填入请求')
}

async function runAiRequest(snippet: string) {
  applyFromSnippet(snippet)
  store.workspace = 'request'
  await send()
}

async function executeForAi(snippet: string) {
  applyFromSnippet(snippet)
  const res = await send()
  const current = tab.value
  if (!res) return current?.error || '请求失败'
  return `${res.status} ${res.status_text}\n${res.time_ms} ms · ${res.size} B\n\n${res.body.slice(0, 6000)}`
}

const aiContext = computed(() => {
  const current = tab.value
  if (!current) return '接口测试工作台'
  const headerLines = current.headers
    .filter((r) => r.enabled && r.key)
    .map((r) => `${r.key}: ${r.value}`)
    .join('\n')
  const resp = current.response
    ? `最近响应：${current.response.status} ${current.response.status_text}\n${current.response.body.slice(0, 2000)}`
    : '尚未发送请求'
  return [
    `当前请求：${current.method} ${current.url || '(空 URL)'}`,
    headerLines ? `请求头：\n${headerLines}` : '',
    current.bodyKind !== 'none' ? `请求体类型 ${current.bodyKind}：\n${current.bodyText.slice(0, 1500)}` : '',
    resp,
    '用户可以通过对话让你生成或修改这条请求，并用 ```curl 输出。',
  ]
    .filter(Boolean)
    .join('\n')
})

void _startAiResize
function _startAiResize(ev: MouseEvent) {
  aiResizing.value = true
  const startX = ev.clientX
  const startW = aiWidth.value
  const move = (e: MouseEvent) => {
    const next = Math.min(AI_MAX, Math.max(AI_MIN, startW - (e.clientX - startX)))
    aiWidth.value = next
  }
  const up = () => {
    aiResizing.value = false
    localStorage.setItem('xb-api-ai-width', String(aiWidth.value))
    window.removeEventListener('mousemove', move)
    window.removeEventListener('mouseup', up)
  }
  window.addEventListener('mousemove', move)
  window.addEventListener('mouseup', up)
}

function onMore(key: string) {
  const current = tab.value
  if (!current) return
  if (key === 'download') void downloadResp()
  else if (key === 'reset') store.resetTab(current.id)
  else if (key === 'clear') store.clearResponse(current.id)
  else if (key === 'import-raw') {
    importKind.value = 'raw'
    importText.value = ''
    showImport.value = true
  } else if (key === 'import-curl') {
    importKind.value = 'curl'
    importText.value = ''
    showImport.value = true
  }   else if (key === 'export-curl') void copyText(exportCurl(), '已复制 cURL')
  else if (key === 'save' && current) openSaveApi(current, false)
  else if (key === 'collections') showCollections.value = true
  else if (key === 'gen-code') openGeneratedCode()
  else if (key === 'add-load') openAddLoad()
  else if (key === 'gen-cases') generateTestCasesFromCurrent()
  else if (key === 'history') store.workspace = 'capture'
  else if (key === 'cookies') showCookies.value = true
  else if (key === 'env') showEnv.value = true
}

function exportPayload() {
  const current = tab.value
  if (!current) return null
  const built = builtHeaders(current)
  const body = buildBody(current)
  let bodyText = body.bodyText
  if (body.bodyKind === 'urlencoded') {
    bodyText = kvPayload(body.form)
      .map((r) => `${encodeURIComponent(r.key)}=${encodeURIComponent(r.value)}`)
      .join('&')
  }
  return { current, url: built.url || current.url, headers: built.headers, bodyText }
}

function exportCurl() {
  const payload = exportPayload()
  if (!payload) return ''
  return toCurl(payload.current, payload.url, payload.headers, payload.bodyText)
}

function generatedCodeText() {
  const payload = exportPayload()
  if (!payload) return ''
  const { current, url, headers, bodyText } = payload
  switch (codeLang.value) {
    case 'fetch':
      return toFetch(current, url, headers, bodyText)
    case 'axios':
      return toAxios(current, url, headers, bodyText)
    case 'python':
      return toPython(current, url, headers, bodyText)
    case 'java':
      return toJava(current, url, headers, bodyText)
    case 'go':
      return toGo(current, url, headers, bodyText)
    default:
      return toCurl(current, url, headers, bodyText)
  }
}

function openGeneratedCode() {
  if (!tab.value?.url.trim()) {
    message.warning('请先填写请求 URL')
    return
  }
  showCode.value = true
}

function exportMarkdown() {
  if (store.workspace === 'capture') {
    const flow = selectedFlow.value
    if (!flow) return '# 当前没有选中的抓包请求'
    const snap = createTab(flowToSnapshot(flow))
    return toExportMarkdown(snap, snap.url, snap.headers, snap.bodyText)
  }
  const current = tab.value
  if (!current) return '# 当前没有可导出的请求'
  const built = builtHeaders(current)
  const body = buildBody(current)
  let bodyText = body.bodyText
  if (body.bodyKind === 'urlencoded') {
    bodyText = kvPayload(body.form)
      .map((r) => `${encodeURIComponent(r.key)}=${encodeURIComponent(r.value)}`)
      .join('&')
  }
  return toExportMarkdown(current, built.url || current.url, built.headers, bodyText)
}

async function applyImport() {
  try {
    const parsed = importKind.value === 'curl' ? parseCurl(importText.value) : parseHttpMessage(importText.value)
    store.addTab(parsed)
    showImport.value = false
    message.success('已导入到新标签')
  } catch (e) {
    message.error(String(e))
  }
}

async function copyText(text: string, ok: string) {
  try {
    await navigator.clipboard.writeText(text)
    message.success(ok)
  } catch {
    message.error('复制失败')
  }
}

async function downloadResp() {
  const current = tab.value
  if (!current?.response?.body) {
    message.warning('还没有响应内容')
    return
  }
  try {
    const json = tryParseJson(current.response.body).ok
    const hex = bodyView.value === 'hex'
    const ext = hex ? 'hex' : json ? 'json' : 'txt'
    await api.exportTextFile({
      default_name: `api-response.${ext}`,
      extension: ext,
      filter_name: '响应',
      content: hex ? toHexDump(current.response.body) : prettyBody(current.response.body, current.response.content_type),
    })
  } catch (e) {
    if (!String(e).includes('已取消')) message.error(String(e))
  }
}

function copyResp(kind?: string) {
  const current = tab.value?.response
  if (!current) {
    message.warning('还没有响应内容')
    return
  }
  if (kind === 'copy-headers') void copyText(current.headers.map((h) => `${h.name}: ${h.value}`).join('\n'), '已复制响应头')
  else if (kind === 'copy-cookies') void copyText(current.cookies.join('\n') || '', current.cookies.length ? '已复制 Cookie' : '没有 Set-Cookie')
  else if (kind === 'copy-body') void copyText(prettyJsonText.value || current.body, '已复制响应体')
  else void copyText(currentRespText(), '已复制')
}

function formatRespJson() {
  if (parsedJson.value === undefined) {
    message.warning('当前响应不是有效 JSON')
    return
  }
  bodyView.value = 'json'
  jsonExpanded.value = true
  message.success('已格式化为 JSON')
}

function onRespMore(key: string) {
  if (key === 'download') void downloadResp()
  else copyResp(key)
}

function startSplit(ev: MouseEvent) {
  const work = (ev.currentTarget as HTMLElement).parentElement
  const left = work?.querySelector('.req-pane') as HTMLElement | null
  if (!work || !left) return
  splitting.value = true
  const startX = ev.clientX
  const startW = reqSplit.value ?? left.getBoundingClientRect().width
  const move = (e: MouseEvent) => {
    const max = work.clientWidth - 260
    reqSplit.value = Math.min(max, Math.max(280, startW + (e.clientX - startX)))
  }
  const up = () => {
    splitting.value = false
    if (reqSplit.value != null) localStorage.setItem('xb-api-req-w', String(reqSplit.value))
    window.removeEventListener('mousemove', move)
    window.removeEventListener('mouseup', up)
  }
  window.addEventListener('mousemove', move)
  window.addEventListener('mouseup', up)
}

function setBodyKind(kind: BodyKind) {
  const current = tab.value
  if (!current) return
  current.bodyKind = kind
  if (kind !== 'file') current.fileName = ''
}

function setAuthType(kind: AuthType) {
  const current = tab.value
  if (!current) return
  current.authType = kind
}

function formatBodyJson() {
  const current = tab.value
  if (!current) return
  try {
    current.bodyText = JSON.stringify(JSON.parse(current.bodyText || '{}'), null, 2)
  } catch {
    message.warning('当前内容不是有效 JSON')
  }
}

function pickBodyFile() {
  fileInput.value?.click()
}

function onBodyFile(ev: Event) {
  const current = tab.value
  const file = (ev.target as HTMLInputElement).files?.[0]
  if (!current || !file) return
  current.fileName = file.name
  const reader = new FileReader()
  reader.onload = () => {
    current.bodyText = String(reader.result || '')
  }
  reader.readAsText(file)
}

function onTabClose(id: string) {
  runCloseTabs([id], false)
}

const tabMenu = ref({ show: false, x: 0, y: 0, id: '' })
const showSaveApi = ref(false)
const saveAsMode = ref(false)
const saveName = ref('')
const saveFolderId = ref<string | null>(null)
const saveTargetId = ref('')
const newColName = ref('')
const showNewCol = ref(false)
const showCollections = ref(false)
const browseColId = ref<string | null>(null)

function defaultSaveName(item: ApiTab) {
  if (item.name && item.name !== '未命名') return item.name
  try {
    const full = item.url.includes('://') ? item.url : `http://${item.url}`
    return new URL(full).hostname || '未命名'
  } catch {
    return item.url.replace(/^https?:\/\//, '').slice(0, 28) || '未命名'
  }
}

function curlForTab(item: ApiTab) {
  const built = builtHeaders(item)
  const body = buildBody(item)
  let bodyText = body.bodyText
  if (body.bodyKind === 'urlencoded') {
    bodyText = kvPayload(body.form)
      .map((r) => `${encodeURIComponent(r.key)}=${encodeURIComponent(r.value)}`)
      .join('&')
  }
  return toCurl(item, built.url || item.url, built.headers, bodyText)
}

function openTabMenu(e: MouseEvent, item: ApiTab) {
  tabMenu.value = { show: true, x: e.clientX, y: e.clientY, id: item.id }
}

function tabMenuLabel(text: string, kbd?: string) {
  return () =>
    h(
      'div',
      { style: 'display:flex;align-items:center;justify-content:space-between;gap:28px;min-width:168px;width:100%' },
      [h('span', text), kbd ? h('span', { style: 'color:#9ca3af;font-size:12px' }, kbd) : null],
    )
}

const tabMenuOptions = computed<DropdownOption[]>(() => {
  const id = tabMenu.value.id
  const item = store.tabs.find((t) => t.id === id)
  const idx = store.tabs.findIndex((t) => t.id === id)
  const only = store.tabs.length <= 1
  const noRight = idx < 0 || idx >= store.tabs.length - 1
  const unsaved = !item?.savedId
  return [
    { label: '复制新建', key: 'dup' },
    { label: '复制cURL', key: 'curl' },
    { type: 'divider', key: 'd0' },
    { label: '保存', key: 'save' },
    { label: '另存为', key: 'save-as', disabled: unsaved },
    { type: 'divider', key: 'd1' },
    { label: tabMenuLabel('关闭', kbdMod === '⌘' ? '⌘W' : 'Ctrl+W'), key: 'close' },
    { label: '强制关闭', key: 'force-close' },
    { type: 'divider', key: 'd2' },
    { label: '关闭其他', key: 'close-others', disabled: only },
    { label: '强制关闭其他', key: 'force-close-others', disabled: only },
    { label: '关闭右侧', key: 'close-right', disabled: noRight },
    { label: '强制关闭右侧', key: 'force-close-right', disabled: noRight },
    { label: tabMenuLabel('关闭所有', kbdMod === '⌘' ? '⇧⌘W' : 'Ctrl+Shift+W'), key: 'close-all' },
    { label: '强制关闭所有', key: 'force-all' },
  ]
})

function menuTabIds(key: string) {
  const id = tabMenu.value.id
  const idx = store.tabs.findIndex((t) => t.id === id)
  if (key === 'close' || key === 'force-close') return id ? [id] : []
  if (key === 'close-others' || key === 'force-close-others') return store.tabs.filter((t) => t.id !== id).map((t) => t.id)
  if (key === 'close-right' || key === 'force-close-right') return idx >= 0 ? store.tabs.slice(idx + 1).map((t) => t.id) : []
  if (key === 'close-all' || key === 'force-all') return store.tabs.map((t) => t.id)
  return []
}

function runCloseTabs(ids: string[], force: boolean) {
  if (!ids.length) return
  const busy = store.tabs.filter((t) => ids.includes(t.id) && t.sending)
  const act = () => store.closeTabs(ids)
  if (force || !busy.length) {
    act()
    return
  }
  dialog.warning({
    title: '关闭标签',
    content: busy.length === 1 ? '该请求正在发送，确定关闭？' : `有 ${busy.length} 个请求正在发送，确定关闭？`,
    positiveText: '关闭',
    negativeText: '取消',
    onPositiveClick: act,
  })
}

function onTabMenu(key: string) {
  const id = tabMenu.value.id
  tabMenu.value.show = false
  const item = store.tabs.find((t) => t.id === id)
  if (key === 'dup' && item) store.duplicateTab(item.id)
  else if (key === 'curl' && item) void copyText(curlForTab(item), '已复制 cURL')
  else if (key === 'save' && item) openSaveApi(item, false)
  else if (key === 'save-as' && item) openSaveApi(item, true)
  else if (key.startsWith('force-')) runCloseTabs(menuTabIds(key), true)
  else if (key.startsWith('close')) runCloseTabs(menuTabIds(key), false)
}

function openSaveApi(item: ApiTab, asNew: boolean) {
  store.activeId = item.id
  saveAsMode.value = asNew
  saveName.value = defaultSaveName(item)
  saveFolderId.value = null
  saveTargetId.value = asNew ? '' : item.collectionId || ''
  showNewCol.value = false
  newColName.value = ''
  showSaveApi.value = true
}

const saveFolderCols = computed(() =>
  store.collections.filter((c) => (c.parentId || null) === saveFolderId.value),
)

const saveFolderParent = computed(() => store.collections.find((c) => c.id === saveFolderId.value) || null)

function enterSaveFolder(col: ApiCollection) {
  saveFolderId.value = col.id
  saveTargetId.value = col.id
}

function backSaveFolder() {
  saveFolderId.value = saveFolderParent.value?.parentId || null
  saveTargetId.value = saveFolderId.value || ''
}

function createCollectionInSave() {
  const name = newColName.value.trim()
  if (!name) {
    message.warning('请填写集合名称')
    return
  }
  const col = store.addCollection(name, saveFolderId.value)
  saveTargetId.value = col.id
  newColName.value = ''
  showNewCol.value = false
}

function createCollectionInBrowse() {
  const name = newColName.value.trim()
  if (!name) {
    message.warning('请填写集合名称')
    return
  }
  store.addCollection(name, browseColId.value)
  newColName.value = ''
  showNewCol.value = false
}

function confirmSaveApi() {
  const current = tab.value
  const name = saveName.value.trim()
  if (!current) return
  if (!name) {
    message.warning('请填写名称')
    return
  }
  let collectionId = saveTargetId.value || saveFolderId.value || ''
  if (!collectionId) {
    const col = store.addCollection('默认集合', null)
    collectionId = col.id
  }
  const saved = store.saveRequest({
    id: saveAsMode.value ? undefined : current.savedId || undefined,
    collectionId,
    name,
    snapshot: store.snapshotTab(current),
  })
  current.name = name
  current.savedId = saved.id
  current.collectionId = saved.collectionId
  showSaveApi.value = false
  message.success(saveAsMode.value ? '已另存为' : '已保存')
}

const browseCols = computed(() =>
  store.collections.filter((c) => (c.parentId || null) === browseColId.value),
)

const browseItems = computed(() =>
  browseColId.value ? store.savedRequests.filter((r) => r.collectionId === browseColId.value) : [],
)

const browseParent = computed(() => store.collections.find((c) => c.id === browseColId.value) || null)

function openBrowseFolder(id: string | null) {
  browseColId.value = id
}

function openSavedFromBrowse(id: string) {
  store.openSavedRequest(id)
  showCollections.value = false
  store.workspace = 'request'
}

watch(
  () => route.query.pane,
  (pane) => {
    if (pane === 'capture' || pane === 'request' || pane === 'load' || pane === 'cases') store.workspace = pane
  },
  { immediate: true },
)

const CAPTURE_FILTERS = [
  { id: 'all', label: '全部' },
  { id: 'http', label: 'HTTP' },
  { id: 'https', label: 'HTTPS' },
  { id: 'h1', label: 'HTTP/1' },
  { id: 'h2', label: 'HTTP/2' },
  { id: 'json', label: 'JSON' },
  { id: 'xml', label: 'XML' },
  { id: 'text', label: '文本' },
  { id: 'html', label: 'HTML' },
  { id: 'js', label: 'JS' },
  { id: 'image', label: '图片' },
  { id: 'media', label: '媒体' },
  { id: 'binary', label: '二进制' },
  { id: '1xx', label: '1xx' },
  { id: '2xx', label: '2xx' },
  { id: '3xx', label: '3xx' },
  { id: '4xx', label: '4xx' },
  { id: '5xx', label: '5xx' },
] as const

const captureFilter = ref('all')
const captureQuery = ref('')
const captureDetailTab = ref<'query' | 'headers' | 'cookies' | 'body' | 'res-headers' | 'res-cookies' | 'res-body'>('headers')
const mitmBusy = ref(false)
const selectedFlow = computed(() => mitm.selected)

const captureRows = computed(() => {
  return mitm.flows.filter((item) => {
    if (captureQuery.value.trim()) {
      const q = captureQuery.value.trim().toLowerCase()
      if (
        !`${item.method} ${item.url} ${item.host || ''} ${item.client || ''} ${item.app_name || ''} ${item.status || ''}`
          .toLowerCase()
          .includes(q)
      ) {
        return false
      }
    }
    const url = item.url || ''
    const ct = (item.content_type || '').toLowerCase()
    const ver = (item.http_version || '').toLowerCase()
    switch (captureFilter.value) {
      case 'http':
        return url.startsWith('http://') || item.scheme === 'http'
      case 'https':
        return url.startsWith('https://') || item.scheme === 'https'
      case 'json':
        return ct.includes('json')
      case 'xml':
        return ct.includes('xml')
      case 'text':
        return ct.startsWith('text/')
      case 'html':
        return ct.includes('html')
      case 'js':
        return ct.includes('javascript') || ct.includes('ecmascript') || /\.js(\?|$)/i.test(url)
      case 'image':
        return ct.startsWith('image/')
      case 'media':
        return ct.startsWith('audio/') || ct.startsWith('video/')
      case 'binary':
        return item.res_is_binary || ct.includes('octet-stream') || ct.includes('protobuf')
      case 'h1':
        return ver.includes('1') || !ver
      case 'h2':
        return ver.includes('2')
      case '1xx':
        return (item.status || 0) >= 100 && (item.status || 0) < 200
      case '2xx':
        return (item.status || 0) >= 200 && (item.status || 0) < 300
      case '3xx':
        return (item.status || 0) >= 300 && (item.status || 0) < 400
      case '4xx':
        return (item.status || 0) >= 400 && (item.status || 0) < 500
      case '5xx':
        return (item.status || 0) >= 500
      default:
        return true
    }
  })
})

const captureCountLabel = computed(() => {
  const total = mitm.flows.length
  const shown = captureRows.value.length
  if ((captureQuery.value.trim() || captureFilter.value !== 'all') && shown !== total) {
    return `${shown}/${total}`
  }
  return String(total)
})

function clientLabel(item: MitmFlow) {
  if (item.app_name) return item.app_name
  const ua = item.client || ''
  if (/micromessenger/i.test(ua)) return '微信'
  if (/quark/i.test(ua)) return '夸克'
  if (/edg\//i.test(ua)) return 'Edge'
  if (/firefox/i.test(ua)) return 'Firefox'
  if (/chrome/i.test(ua) && /safari/i.test(ua)) return 'Chrome'
  if (/safari/i.test(ua) && !/chrome/i.test(ua)) return 'Safari'
  if (/cursor/i.test(ua)) return 'Cursor'
  if (/xboard|Xboard/i.test(ua)) return 'Xboard'
  if (/mozilla/i.test(ua)) return '浏览器'
  if (!ua) return '-'
  return ua.split(/[/,]/)[0].slice(0, 18)
}

const capMenu = ref({ show: false, x: 0, y: 0, id: '' })
const capHoverKey = ref('')
const capMenuOptions: DropdownOption[] = [
  { label: '复制 cURL', key: 'copy-curl', icon: menuIcon('terminal-square') },
  {
    label: '复制',
    key: 'copy-group',
    icon: menuIcon('clipboard'),
    children: [
      { label: 'URL', key: 'copy-url' },
      { label: '请求头', key: 'copy-headers' },
      { label: '请求体', key: 'copy-req-body' },
      { label: '响应体', key: 'copy-res-body' },
      { label: 'JSON', key: 'copy-json' },
    ],
  },
  { type: 'divider', key: 'd1' },
  { label: '重发', key: 'replay', icon: menuIcon('refresh-cw') },
  { label: '编辑', key: 'edit', icon: menuIcon('settings-2') },
  { label: '导出', key: 'export', icon: menuIcon('upload') },
  { type: 'divider', key: 'd2' },
  { label: '删除', key: 'delete', icon: menuIcon('trash-2', '#d03050') },
]

function asMenuNode(fn: unknown) {
  if (typeof fn !== 'function') return null
  return { render: () => (fn as () => VNode)() }
}

function closeCapMenu() {
  capMenu.value.show = false
  capHoverKey.value = ''
}

function pickCapItem(opt: DropdownOption) {
  if (opt.disabled || opt.children || opt.type === 'divider') return
  void onCapMenu(String(opt.key))
}

function openCapMenu(e: MouseEvent, item: MitmFlow) {
  mitm.select(item.id)
  capHoverKey.value = ''
  capMenu.value = { show: true, x: e.clientX, y: e.clientY, id: item.id }
}

function capMenuFlow() {
  return mitm.flows.find((f) => f.id === capMenu.value.id) || selectedFlow.value
}

function flowCurl(item: MitmFlow) {
  const snap = createTab(flowToSnapshot(item))
  return toCurl(snap, snap.url, snap.headers, snap.bodyText)
}

function parseFlowUrl(url: string) {
  try {
    const parsed = new URL(url)
    return { host: parsed.host, path: parsed.pathname || '/', query: parsed.search }
  } catch {
    return { host: '', path: url, query: '' }
  }
}

function isStaticAssetUrl(url: string, path: string) {
  return /\.(png|jpe?g|gif|webp|svg|ico|bmp|css|js|mjs|woff2?|ttf|map)(\?|$)/i.test(url) ||
    /\.(png|jpe?g|gif|webp|svg|ico|bmp|css|js|mjs|woff2?|ttf|map)$/i.test(path)
}

function buildCaptureCatalog(rows: MitmFlow[]) {
  const skipStatic = !['image', 'js', 'media', 'html'].includes(captureFilter.value)
  const groups = new Map<
    string,
    Map<string, { method: string; path: string; query: string; status?: number | null; count: number; sample: MitmFlow }>
  >()
  for (const item of rows) {
    const parsed = parseFlowUrl(item.url)
    const host = item.host || parsed.host || '(unknown)'
    if (skipStatic && isStaticAssetUrl(item.url, parsed.path)) continue
    const path = parsed.path || '/'
    const key = `${item.method} ${path}`
    let endpoints = groups.get(host)
    if (!endpoints) {
      endpoints = new Map()
      groups.set(host, endpoints)
    }
    const prev = endpoints.get(key)
    if (prev) {
      prev.count += 1
      if (item.status != null) prev.status = item.status
      if (!prev.sample.req_body && item.req_body) prev.sample = item
      continue
    }
    endpoints.set(key, {
      method: item.method,
      path,
      query: parsed.query,
      status: item.status,
      count: 1,
      sample: item,
    })
  }
  const hostBlocks: string[] = []
  let remaining = 80
  for (const [host, endpoints] of groups) {
    if (remaining <= 0) break
    const lines: string[] = []
    for (const item of endpoints.values()) {
      if (remaining <= 0) break
      remaining -= 1
      const times = item.count > 1 ? ` ×${item.count}` : ''
      const status = item.status != null ? ` ${item.status}` : ''
      const qs = item.query ? `  query${item.query}` : ''
      lines.push(`- ${item.method}${status}${times} ${item.path}${qs}`)
    }
    hostBlocks.push(`域名 ${host}（${endpoints.size} 个接口）：\n${lines.join('\n')}`)
  }
  return { hostCount: groups.size, text: hostBlocks.join('\n') }
}

function flowSampleText(item: MitmFlow) {
  const req = item.req_is_binary ? '（二进制）' : item.req_body.trim().slice(0, 500)
  const res = item.res_is_binary ? '（二进制）' : (item.res_body || item.error || '').trim().slice(0, 700)
  return [
    `${item.method} ${item.url}`,
    req ? `请求体：${req}` : '',
    res ? `响应：${res}` : '',
  ]
    .filter(Boolean)
    .join('\n')
}

const captureAiContext = computed(() => {
  const flow = selectedFlow.value
  const query = captureQuery.value.trim()
  const rows = captureRows.value
  const catalog = buildCaptureCatalog(rows.length ? rows : mitm.flows.slice(-80))
  const sampleMap = new Map<string, MitmFlow>()
  for (const item of rows.length ? rows : mitm.flows) {
    const parsed = parseFlowUrl(item.url)
    if (isStaticAssetUrl(item.url, parsed.path)) continue
    if (!item.req_body && !item.res_body) continue
    const key = `${item.method} ${parsed.host}${parsed.path}`
    const prev = sampleMap.get(key)
    if (!prev || (item.res_body || '').length > (prev.res_body || '').length) sampleMap.set(key, item)
  }
  const samples = [...sampleMap.values()].slice(0, 6).map(flowSampleText).join('\n---\n')
  const headers = flow
    ? flow.req_headers
        .slice(0, 40)
        .map((h) => `${h.name}: ${h.value}`)
        .join('\n')
    : ''
  const selectedBody = flow
    ? flow.req_is_binary
      ? '（二进制请求体）'
      : flow.req_body.slice(0, 1500)
    : ''
  const selectedRes = flow
    ? flow.res_is_binary
      ? '（二进制响应）'
      : (flow.res_body || flow.error || '').slice(0, 2000)
    : ''
  return [
    '你现在在抓包调试台。下面这份「接口清单」就是当前列表（已按搜索框和筛选器过滤）里各域名下的接口，路径已去重。',
    `抓包代理：${proxyHostText()}`,
    query ? `搜索框关键词：「${query}」。用户说「这个」「下面的接口」时，就是指关键词匹配到的这些域名/接口，必须按清单分析，不要说看不到。` : '',
    captureFilter.value !== 'all' ? `内容筛选：${captureFilter.value}` : '',
    `当前列表 ${rows.length} 条 / 全部 ${mitm.flows.length} 条，约 ${catalog.hostCount} 个域名。`,
    catalog.text ? `各域名接口清单：\n${catalog.text}` : '当前列表没有可分析的接口。',
    flow
      ? [
          `用户当前点中的一条（可作为样例，但分析域名时仍要覆盖清单里该域名的全部接口）：${flow.method} ${flow.url}`,
          flow.status != null ? `状态 ${flow.status}${flow.time_ms != null ? ` · ${flow.time_ms} ms` : ''}` : '',
          flow.app_name || flow.client ? `来源应用：${flow.app_name || flow.client}` : '',
          headers ? `请求头：\n${headers}` : '',
          selectedBody ? `请求体：\n${selectedBody}` : '',
          selectedRes ? `响应：\n${selectedRes}` : '',
          `cURL：\n${flowCurl(flow)}`,
        ]
          .filter(Boolean)
          .join('\n')
      : '用户还没点中某一条。请根据接口清单解释这些域名下的接口分别做什么。',
    samples ? `部分接口的请求/响应样例：\n${samples}` : '',
  ]
    .filter(Boolean)
    .join('\n\n')
})

async function onCapMenu(key: string | number) {
  const action = String(key)
  closeCapMenu()
  const item = capMenuFlow()
  if (!item) return
  if (action === 'copy-curl') await copyText(flowCurl(item), '已复制 cURL')
  else if (action === 'copy-url') await copyText(item.url, '已复制 URL')
  else if (action === 'copy-headers') {
    await copyText(item.req_headers.map((h) => `${h.name}: ${h.value}`).join('\n'), '已复制请求头')
  } else if (action === 'copy-req-body') await copyText(item.req_body || '', item.req_body ? '已复制请求体' : '请求体为空')
  else if (action === 'copy-res-body') await copyText(item.res_body || '', item.res_body ? '已复制响应体' : '响应体为空')
  else if (action === 'copy-json') await copyText(JSON.stringify(item, null, 2), '已复制 JSON')
  else if (action === 'replay') await replayCapture(item)
  else if (action === 'edit') editCapture(item)
  else if (action === 'export') {
    try {
      const snap = createTab(flowToSnapshot(item))
      await api.exportTextFile({
        default_name: `${item.host || 'request'}.md`,
        extension: 'md',
        filter_name: '抓包记录',
        content: toExportMarkdown(snap, snap.url, snap.headers, snap.bodyText),
      })
      message.success('已导出')
    } catch (e) {
      message.error(String(e))
    }
  } else if (action === 'delete') {
    mitm.remove(item.id)
    message.success('已删除')
  }
}

function flowKind(item: MitmFlow): keyof typeof FLOW_KIND_ICON {
  const ct = (item.content_type || '').toLowerCase()
  const url = item.url || ''
  if (ct.startsWith('image/') || /\.(png|jpe?g|gif|webp|ico|svg|bmp)(\?|$)/i.test(url)) return 'image'
  if (ct.includes('json') || /\.json(\?|$)/i.test(url)) return 'json'
  if (ct.includes('javascript') || ct.includes('ecmascript') || /\.js(\?|$)/i.test(url)) return 'js'
  if (ct.includes('html') || /\.html(\?|$)/i.test(url)) return 'html'
  if (ct.startsWith('video/') || ct.startsWith('audio/')) return 'media'
  if (item.res_is_binary || ct.includes('octet-stream') || ct.includes('protobuf')) return 'binary'
  return 'http'
}

const FLOW_KIND_ICON = {
  image: ImageOutline,
  json: CubeOutline,
  js: CodeSlashOutline,
  html: DocumentTextOutline,
  media: FilmOutline,
  binary: CubeOutline,
  http: GlobeOutline,
}

const showPortEdit = ref(false)

const proxyState = computed(() => !mitm.status.running ? '未开启' : mitm.status.paused ? '已暂停' : '抓包中')
const proxyAddress = computed(() => {
  const host = mitm.status.lan_ip || '127.0.0.1'
  const port = mitm.status.running ? mitm.status.port : mitm.port
  return host + ':' + port
})

function proxyHostText() {
  return proxyState.value + ' ' + proxyAddress.value
}

function withTimeout<T>(p: Promise<T>, ms = 12000) {
  return new Promise<T>((resolve, reject) => {
    const t = window.setTimeout(() => reject(new Error('操作超时。请完全退出 Xboard 再打开一次。')), ms)
    p.then(
      (v) => {
        window.clearTimeout(t)
        resolve(v)
      },
      (e) => {
        window.clearTimeout(t)
        reject(e)
      },
    )
  })
}

function friendlyMitmError(e: unknown) {
  const s = String(e)
  if (/already in use|Address already in use|os error 48/i.test(s)) {
    return '端口被占用了。请先关掉 Reqable 或其他抓包软件，再点开始抓包。'
  }
  return s.replace(/^Error:\s*/, '')
}

function skipHopHeader(name: string) {
  return /^(connection|proxy-connection|keep-alive|transfer-encoding|te|trailer|upgrade|content-length|host)$/i.test(name)
}

function flowToSnapshot(item: MitmFlow): Partial<ApiTab> {
  const headers = item.req_headers
    .filter((h) => h.name && !skipHopHeader(h.name))
    .map((h) => ({ id: store.uid(), enabled: true, key: h.name, value: h.value }))
  headers.push(store.emptyRow())
  const params = (item.query.length ? item.query : []).map((h) => ({
    id: store.uid(),
    enabled: true,
    key: h.name,
    value: h.value,
  }))
  params.push(store.emptyRow())
  const json = !item.req_is_binary && item.req_body.trim().startsWith('{')
  return {
    method: (['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'HEAD', 'OPTIONS'].includes(item.method)
      ? item.method
      : 'GET') as HttpMethod,
    url: item.url,
    name: item.host || item.url,
    params,
    headers,
    bodyKind: !item.req_body || item.req_is_binary ? 'none' : json ? 'json' : 'raw',
    bodyText: item.req_is_binary ? '' : item.req_body,
  }
}

function openCapture(item: MitmFlow, asNew = false) {
  mitm.select(item.id)
  const snap = flowToSnapshot(item)
  if (asNew) store.addTab(snap)
  else {
    const current = tab.value
    if (!current) return
    Object.assign(current, createTab({ ...snap, id: current.id }), { id: current.id, sending: false })
  }
  store.workspace = 'request'
}

function editCapture(item: MitmFlow) {
  openCapture(item, true)
  message.success('已填入请求，可修改后发送')
}

async function replayCapture(item: MitmFlow) {
  openCapture(item, true)
  await send()
}

async function toggleProxy() {
  if (mitmBusy.value) return
  mitmBusy.value = true
  try {
    if (mitm.status.running) {
      await withTimeout(mitm.stop())
      message.success('已停止')
    } else {
      await withTimeout(mitm.start(true))
      message.success('开始抓包中')
    }
  } catch (e) {
    message.error(friendlyMitmError(e))
  } finally {
    mitmBusy.value = false
  }
}

async function togglePausedUi() {
  if (mitmBusy.value) return
  mitmBusy.value = true
  try {
    await withTimeout(mitm.togglePaused(), 5000)
    if (mitm.status.paused) message.success('已暂停')
    else message.success('继续抓包')
  } catch (e) {
    message.error(friendlyMitmError(e))
  } finally {
    mitmBusy.value = false
  }
}

async function toggleSystemProxy() {
  if (mitmBusy.value) return
  mitmBusy.value = true
  try {
    if (!mitm.status.running) await mitm.start(true)
    else await mitm.toggleSystemProxy()
  } catch (e) {
    message.error(friendlyMitmError(e))
  } finally {
    mitmBusy.value = false
  }
}

async function installCa() {
  if (mitmBusy.value) return
  mitmBusy.value = true
  try {
    await mitm.installCa()
    message.success('SSL已启用')
  } catch (e) {
    message.error(friendlyMitmError(e))
  } finally {
    mitmBusy.value = false
  }
}

const kbdMod = typeof navigator !== 'undefined' && /mac/i.test(navigator.platform || '') ? '⌘' : 'Ctrl+'

const captureQuickPrompts = computed(() => {
  const q = captureQuery.value.trim()
  const host = selectedFlow.value?.host || ''
  const target = q || host || '当前列表'
  return [
    {
      id: 'domain',
      label: '分析域名接口',
      text: `分析「${target}」相关域名下的接口分别做什么。按域名分组，用 Markdown 表格列出方法、路径、用途；路径用行内代码。不要说看不到。`,
      kbd: `${kbdMod}1`,
    },
    {
      id: 'explain',
      label: '解释选中请求',
      text: '详细解释当前点中的这条请求：完整 URL、方法、Header、请求体、响应分别是什么意思。',
      kbd: `${kbdMod}2`,
    },
    {
      id: 'fail',
      label: '找出失败请求',
      text: '从当前列表里找出失败、4xx、5xx 的请求，说明可能原因。',
      kbd: `${kbdMod}3`,
    },
    {
      id: 'curl',
      label: '生成 cURL',
      text: '把当前点中的请求写成完整可重放的 curl。',
      kbd: `${kbdMod}4`,
    },
  ]
})

const requestQuickPrompts = [
  { id: 'explain', label: '解释当前请求', text: '解释当前请求的方法、URL、Header、Body，以及如果已有响应，响应是什么意思。', kbd: `${kbdMod}1` },
  { id: 'fix', label: '修复请求', text: '根据最近一次失败或当前请求内容，给出修好后的完整 curl。', kbd: `${kbdMod}2` },
  { id: 'curl', label: '生成 cURL', text: '把当前请求写成完整可重放的 curl。', kbd: `${kbdMod}3` },
]

let apiViewAlive = true
function onApiKey(e: KeyboardEvent) {
  if (!apiViewAlive) return
  if (!(e.metaKey || e.ctrlKey)) return
  const k = e.key.toLowerCase()
  if (k === 'l' && !e.shiftKey) {
    e.preventDefault()
    aiOpen.value = !aiOpen.value
    return
  }
  if (store.workspace !== 'request') return
  if (k === 'w') {
    e.preventDefault()
    if (e.shiftKey) runCloseTabs(store.tabs.map((t) => t.id), false)
    else if (store.activeId) runCloseTabs([store.activeId], false)
    return
  }
  if (k === 's' && !e.shiftKey) {
    e.preventDefault()
    if (tab.value) openSaveApi(tab.value, false)
  }
}

onMounted(() => {
  apiViewAlive = true
  void mitm.bind()
  window.addEventListener('keydown', onApiKey)
})

onActivated(() => {
  apiViewAlive = true
})

onDeactivated(() => {
  apiViewAlive = false
})

onUnmounted(() => {
  apiViewAlive = false
  window.removeEventListener('keydown', onApiKey)
})

const CASE_GROUPS: { id: TestCaseGroup | 'all'; label: string }[] = [
  { id: 'all', label: '全部' },
  { id: 'positive', label: '正向' },
  { id: 'negative', label: '负向' },
  { id: 'boundary', label: '边界值' },
  { id: 'security', label: '安全性' },
  { id: 'other', label: '其他' },
]

const caseGroup = ref<TestCaseGroup | 'all'>('all')
const caseQuery = ref('')
const casePane = ref<'list' | 'report' | 'docs'>('list')
const showAddCase = ref(false)
const newCaseName = ref('')
const newCaseGroup = ref<TestCaseGroup>('positive')
const runningCases = ref(false)

const caseStats = computed(() => {
  const all = store.testCases
  const ran = all.filter((c) => c.lastOk != null)
  return {
    total: all.length,
    ran: ran.length,
    pass: all.filter((c) => c.lastOk === true).length,
    fail: all.filter((c) => c.lastOk === false).length,
  }
})

const filteredCases = computed(() => {
  return store.testCases.filter((item) => {
    if (caseGroup.value !== 'all' && item.group !== caseGroup.value) return false
    if (caseQuery.value.trim() && !item.name.toLowerCase().includes(caseQuery.value.trim().toLowerCase())) return false
    return true
  })
})

function groupLabel(id: TestCaseGroup) {
  return CASE_GROUPS.find((g) => g.id === id)?.label || id
}

function groupCount(id: TestCaseGroup | 'all') {
  if (id === 'all') return store.testCases.length
  return store.testCases.filter((c) => c.group === id).length
}

function currentSnapshot(extra?: Partial<ApiTab>): Partial<ApiTab> {
  const current = tab.value
  if (!current) return extra || {}
  return JSON.parse(
    JSON.stringify({
      method: current.method,
      url: current.url,
      name: current.name,
      params: current.params,
      headers: current.headers,
      bodyKind: current.bodyKind,
      bodyText: current.bodyText,
      form: current.form,
      authType: current.authType,
      authToken: current.authToken,
      authUser: current.authUser,
      authPass: current.authPass,
      authKey: current.authKey,
      authValue: current.authValue,
      authIn: current.authIn,
      timeoutMs: current.timeoutMs,
      followRedirects: current.followRedirects,
      sslVerify: current.sslVerify,
      useCookie: current.useCookie,
      ...extra,
    }),
  ) as Partial<ApiTab>
}

const showAddLoad = ref(false)
const newLoadName = ref('')

function openAddLoad() {
  const current = tab.value
  if (!current) return
  if (!current.url.trim()) {
    message.warning('请先填写请求 URL')
    return
  }
  newLoadName.value =
    current.name && current.name !== '未命名'
      ? current.name
      : current.url.replace(/^https?:\/\//, '').slice(0, 36)
  showAddLoad.value = true
}

function addCurrentToLoadTest() {
  const current = tab.value
  if (!current) return
  if (!current.url.trim()) {
    message.warning('请先填写请求 URL')
    return
  }
  const name = newLoadName.value.trim() || current.name || current.url
  const item = store.addLoadTarget({ name, snapshot: currentSnapshot({ name }) })
  showAddLoad.value = false
  loadFocusToken.value = item.id
  store.workspace = 'load'
  message.success(`已添加接口测试「${item.name}」`)
}

function addCaseFromCurrent() {
  const current = tab.value
  if (!current) return
  store.addTestCase({
    name: newCaseName.value.trim() || current.name || current.url || '未命名用例',
    group: newCaseGroup.value,
    snapshot: currentSnapshot(),
  })
  showAddCase.value = false
  newCaseName.value = ''
  message.success('已添加用例')
}

function generateTestCasesFromCurrent() {
  const current = tab.value
  if (!current) return
  if (!current.url.trim()) {
    message.warning('请先填写请求 URL')
    return
  }
  const title =
    current.name && current.name !== '未命名'
      ? current.name
      : current.url.replace(/^https?:\/\//, '').slice(0, 36) || '接口'
  const expect = current.response && current.response.status >= 200 && current.response.status < 400 ? current.response.status : 200
  const items: { name: string; group: TestCaseGroup; assertStatus?: number | null; snapshot: Partial<ApiTab> }[] = [
    { name: `${title} · 正向`, group: 'positive', assertStatus: expect, snapshot: currentSnapshot() },
  ]
  const hasParams = current.params.some((r) => r.enabled && r.key.trim())
  if (hasParams) {
    items.push({
      name: `${title} · 缺少参数`,
      group: 'negative',
      snapshot: currentSnapshot({
        params: current.params.map((r) => ({ ...r, enabled: false })),
      }),
    })
  }
  const hasBody =
    current.bodyKind !== 'none' &&
    (current.bodyText.trim() || current.form.some((r) => r.enabled && (r.key.trim() || r.value.trim())))
  if (hasBody) {
    items.push({
      name: `${title} · 空请求体`,
      group: 'negative',
      snapshot: currentSnapshot({
        bodyText: current.bodyKind === 'json' ? '{}' : '',
        form: current.form.map((r) => ({ ...r, enabled: false })),
      }),
    })
  }
  if (current.bodyKind === 'json' && current.bodyText.trim()) {
    items.push({
      name: `${title} · 非法 JSON`,
      group: 'boundary',
      snapshot: currentSnapshot({ bodyKind: 'raw', bodyText: `${current.bodyText.trim()},` }),
    })
  }
  const hasAuth =
    (current.authType !== 'none' && current.authType !== 'inherit') ||
    current.headers.some((h) => h.enabled && /authorization|token/i.test(h.key))
  if (hasAuth) {
    items.push({
      name: `${title} · 无授权`,
      group: 'security',
      assertStatus: 401,
      snapshot: currentSnapshot({
        authType: 'none',
        authToken: '',
        authUser: '',
        authPass: '',
        headers: current.headers.map((h) =>
          /authorization|token/i.test(h.key) ? { ...h, enabled: false } : h,
        ),
      }),
    })
  }
  for (const item of items) store.addTestCase(item)
  store.workspace = 'cases'
  message.success(`已生成 ${items.length} 条测试用例`)
}

function openCase(item: ApiTestCase) {
  const current = tab.value
  if (!current) return
  Object.assign(current, createTab({ ...item.snapshot, id: current.id, name: item.name }), { id: current.id, sending: false })
  store.workspace = 'request'
}

async function runOneCase(item: ApiTestCase) {
  const temp = createTab({ ...item.snapshot, name: item.name })
  const keep = tab.value
  if (!keep) return
  const prevId = keep.id
  Object.assign(keep, temp, { id: prevId, sending: false })
  const res = await send()
  const status = res?.status
  const expect = item.assertStatus
  const ok = expect != null ? status === expect : Boolean(status && status >= 200 && status < 400)
  item.lastStatus = status
  item.lastOk = ok && !keep.error
  item.lastError = keep.error
  item.lastAt = Date.now()
}

async function runCases(list: ApiTestCase[]) {
  const targets = list.filter((c) => c.enabled)
  if (!targets.length) {
    message.warning('没有可运行的用例')
    return
  }
  runningCases.value = true
  try {
    for (const item of targets) await runOneCase(item)
    const pass = targets.filter((c) => c.lastOk).length
    message.success(`运行完成：通过 ${pass} / ${targets.length}`)
  } finally {
    runningCases.value = false
  }
}

const aiDrawer = useAiDrawerStore()
aiDrawer.register('api', () => {
  if (store.workspace === 'load') {
    return aiDrawer.resolveBinding('api-load')
  }
  if (store.workspace === 'capture') {
    return {
      context: captureAiContext.value,
      connected: true,
      requireSession: false,
      domain: 'api',
      defaultMode: 'agent',
      connectionName: '抓包调试',
      currentSql: selectedFlow.value?.url || '',
      lastError: selectedFlow.value?.error || '',
      executeReadonly: executeForAi,
      exportMarkdown,
      quickPrompts: captureQuickPrompts.value,
      placeholder: '问我当前域名下的接口，或点快捷问题…',
      onApplySql: applyAiRequest,
      onRunSql: runAiRequest,
    }
  }
  return {
    context: aiContext.value,
    connected: true,
    requireSession: false,
    domain: 'api',
    defaultMode: 'agent',
    connectionName: '接口测试',
    currentSql: tab.value?.url || '',
    lastError: tab.value?.error || '',
    executeReadonly: executeForAi,
    exportMarkdown,
    quickPrompts: requestQuickPrompts,
    onApplySql: applyAiRequest,
    onRunSql: runAiRequest,
  }
})
onUnmounted(() => aiDrawer.unregister('api'))
</script>

<template>
  <WorkspaceLayout>
  <div v-if="tab" class="api-page">
    <div class="ws-tabs">
      <button type="button" :class="{ on: store.workspace === 'capture' }" @click="store.workspace = 'capture'"><NIcon size="16"><RadioOutline /></NIcon>抓包调试</button>
      <button type="button" :class="{ on: store.workspace === 'request' }" @click="store.workspace = 'request'"><NIcon size="16"><PaperPlaneOutline /></NIcon>API 请求</button>
      <button type="button" :class="{ on: store.workspace === 'load' }" @click="store.workspace = 'load'"><NIcon size="16"><SpeedometerOutline /></NIcon>接口测试</button>
      <button type="button" :class="{ on: store.workspace === 'cases' }" @click="store.workspace = 'cases'"><NIcon size="16"><ListOutline /></NIcon>测试用例</button>
    </div>

    <div v-if="store.workspace === 'capture'" class="capture-page">
      <div class="capture-toolbar">
        <div class="proxy-pill">
          <span class="proxy-dot" :class="{ on: mitm.status.running && !mitm.status.paused, pause: mitm.status.running && mitm.status.paused }"></span>
          <span class="proxy-state">{{ proxyState }}</span>
          <span class="proxy-title">{{ proxyAddress }}</span>
          <NTooltip v-if="mitm.status.running">
            <template #trigger>
              <button type="button" class="icon-btn sm" :disabled="mitmBusy" @click="togglePausedUi">
                <NIcon size="18"><PauseOutline v-if="!mitm.status.paused" /><PlayOutline v-else /></NIcon>
              </button>
            </template>
            {{ mitm.status.paused ? '继续' : '暂停' }}
          </NTooltip>
          <NTooltip>
            <template #trigger>
              <button type="button" class="icon-btn sm" :disabled="mitm.status.running" @click="showPortEdit = !showPortEdit">
                <NIcon size="18"><CreateOutline /></NIcon>
              </button>
            </template>
            修改端口号
          </NTooltip>
          <NInputNumber
            v-if="showPortEdit && !mitm.status.running"
            :value="mitm.port"
            size="small"
            :min="1"
            :max="65535"
            :show-button="false"
            class="port-edit"
            @update:value="(v) => { mitm.port = Number(v) || 9000 }"
            @blur="showPortEdit = false"
          />
        </div>
        <div class="toolbar-icons">
          <NTooltip>
            <template #trigger>
              <button type="button" class="icon-btn" :class="{ active: mitm.status.system_proxy }" :disabled="mitmBusy" @click="toggleSystemProxy">
                <NIcon size="17"><GlobeOutline /></NIcon>系统代理
              </button>
            </template>
            {{ mitm.status.system_proxy ? '系统代理已设置' : '系统代理未设置' }}
          </NTooltip>
          <NTooltip>
            <template #trigger>
              <button type="button" class="icon-btn" :class="{ active: mitm.status.ca_installed }" :disabled="mitmBusy" @click="installCa">
                <NIcon size="17"><ShieldCheckmarkOutline /></NIcon>SSL 证书
              </button>
            </template>
            {{ mitm.status.ca_installed ? 'SSL已启用' : 'SSL未启用' }}
          </NTooltip>
        </div>
        <NButton size="small" :type="mitm.status.running ? 'error' : 'primary'" :loading="mitmBusy" @click="toggleProxy">
          <template #icon><NIcon><SquareOutline v-if="mitm.status.running" /><PlayOutline v-else /></NIcon></template>
          {{ mitm.status.running ? '停止抓包' : '开始抓包' }}
        </NButton>
      </div>
      <div class="capture-body" :class="{ 'with-ai': aiOpen, resizing: aiResizing }">
      <div class="capture-main">
      <div class="session-bar">
        <span class="session-tab">请求列表 <b>{{ captureCountLabel }}</b></span>
        <button type="button" class="icon-btn" title="清空请求列表" :disabled="!mitm.flows.length" @click="mitm.clear()">
          <NIcon size="16"><TrashOutline /></NIcon>
        </button>
        <NInput
          v-model:value="captureQuery"
          class="session-search"
          size="small"
          placeholder="搜索网址、主机、方法…"
          clearable
        >
          <template #prefix>
            <NIcon size="16"><SearchOutline /></NIcon>
          </template>
        </NInput>
      </div>
      <div class="capture-filters">
        <button
          v-for="item in CAPTURE_FILTERS"
          :key="item.id"
          type="button"
          :aria-pressed="captureFilter === item.id"
          :class="{ on: captureFilter === item.id, divider: ['http', 'json', '1xx'].includes(item.id) }"
          @click="captureFilter = item.id"
        >{{ item.label }}</button>
      </div>
      <div v-if="paneAlive" class="capture-split">
      <div class="capture-table">
        <div class="capture-head">
          <span></span>
          <span>#</span>
          <span>类型</span>
          <span>方法</span>
          <span>URL</span>
          <span>应用程序</span>
          <span>状态码</span>
          <span>主机</span>
        </div>
        <div v-if="!captureRows.length" class="capture-guide">
          <NetworkIllustration />
          <template v-if="mitm.flows.length && (captureQuery.trim() || captureFilter !== 'all')">
            <strong>没有匹配的请求</strong>
            <p>清除筛选可查看全部 {{ mitm.flows.length }} 条请求。</p>
            <NButton size="medium" @click="captureQuery = ''; captureFilter = 'all'">清除筛选</NButton>
          </template>
          <template v-else>
            <strong>{{ mitm.status.running ? (mitm.status.paused ? '抓包已暂停' : '等待网络请求') : '准备抓包' }}</strong>
            <p>{{ mitm.status.running ? (mitm.status.paused ? '点击地址旁的播放按钮继续抓包' : '通过代理的请求将在这里实时显示') : '点击右上角「开始抓包」，在这里查看请求与响应' }}</p>
          </template>
        </div>
        <button
          v-for="(item, idx) in captureRows"
          :key="item.id"
          type="button"
          class="capture-row"
          :class="{ on: mitm.selectedId === item.id, stripe: idx % 2 === 1 }"
          @click="mitm.select(item.id)"
          @dblclick="openCapture(item, true)"
          @contextmenu.prevent="openCapMenu($event, item)"
        >
          <span class="row-dot" :class="{ on: (item.status ?? 0) > 0 && (item.status ?? 0) < 400, err: Boolean(item.error) || (item.status ?? 0) >= 400 }"></span>
          <span class="meta">{{ idx + 1 }}</span>
          <span class="kind-icon">
            <NIcon size="18"><component :is="FLOW_KIND_ICON[flowKind(item)]" /></NIcon>
          </span>
          <span class="hist-method" :style="{ color: methodColor(item.method) }">{{ item.method }}</span>
          <span class="cap-url" :title="item.url">{{ item.url }}</span>
          <span class="app-cell" :title="item.client || item.app_name">
            <img v-if="mitm.iconOf(item)" class="app-icon" :src="mitm.iconOf(item)" alt="" />
            {{ clientLabel(item) }}
          </span>
          <span v-if="item.status" class="status-cell" :class="{ err: item.status >= 400 }">{{ item.status }}</span>
          <span v-else-if="item.error" class="status-cell err">失败</span>
          <span v-else class="meta">{{ item.phase === 'request' ? '…' : '-' }}</span>
          <span class="host-cell">{{ item.host || '-' }}</span>
        </button>
      </div>
      <div v-if="selectedFlow" class="capture-detail">
        <div class="detail-head">
          <span class="hist-method" :style="{ color: methodColor(selectedFlow.method) }">{{ selectedFlow.method }}</span>
          <span class="cap-url" :title="selectedFlow.url">{{ selectedFlow.url }}</span>
          <NButton size="tiny" @click="copyText(flowCurl(selectedFlow), '已复制 cURL')">cURL</NButton>
          <NButton size="tiny" @click="replayCapture(selectedFlow)">重放</NButton>
          <NButton size="tiny" type="primary" @click="editCapture(selectedFlow)">修改</NButton>
        </div>
        <div class="detail-tabs">
          <button type="button" :class="{ on: captureDetailTab === 'query' }" @click="captureDetailTab = 'query'">参数 {{ selectedFlow.query.length }}</button>
          <button type="button" :class="{ on: captureDetailTab === 'headers' }" @click="captureDetailTab = 'headers'">请求头</button>
          <button type="button" :class="{ on: captureDetailTab === 'cookies' }" @click="captureDetailTab = 'cookies'">Cookie</button>
          <button type="button" :class="{ on: captureDetailTab === 'body' }" @click="captureDetailTab = 'body'">请求体</button>
          <button type="button" :class="{ on: captureDetailTab === 'res-headers' }" @click="captureDetailTab = 'res-headers'">响应头</button>
          <button type="button" :class="{ on: captureDetailTab === 'res-cookies' }" @click="captureDetailTab = 'res-cookies'">Set-Cookie</button>
          <button type="button" :class="{ on: captureDetailTab === 'res-body' }" @click="captureDetailTab = 'res-body'">响应体</button>
        </div>
        <div class="detail-body">
          <table v-if="captureDetailTab === 'query'" class="kv-table">
            <tr v-for="row in selectedFlow.query" :key="row.name + row.value"><td>{{ row.name }}</td><td>{{ row.value }}</td></tr>
            <tr v-if="!selectedFlow.query.length"><td colspan="2" class="meta">无 Query 参数</td></tr>
          </table>
          <table v-else-if="captureDetailTab === 'headers'" class="kv-table">
            <tr v-for="row in selectedFlow.req_headers" :key="row.name + row.value"><td>{{ row.name }}</td><td>{{ row.value }}</td></tr>
          </table>
          <table v-else-if="captureDetailTab === 'cookies'" class="kv-table">
            <tr v-for="row in selectedFlow.cookies" :key="row.name"><td>{{ row.name }}</td><td>{{ row.value }}</td></tr>
            <tr v-if="!selectedFlow.cookies.length"><td colspan="2" class="meta">无 Cookie</td></tr>
          </table>
          <pre v-else-if="captureDetailTab === 'body'">{{ selectedFlow.req_body || '（空）' }}</pre>
          <table v-else-if="captureDetailTab === 'res-headers'" class="kv-table">
            <tr v-for="row in selectedFlow.res_headers" :key="row.name + row.value"><td>{{ row.name }}</td><td>{{ row.value }}</td></tr>
          </table>
          <pre v-else-if="captureDetailTab === 'res-cookies'">{{ selectedFlow.res_cookies.join('\n') || '无 Set-Cookie' }}</pre>
          <pre v-else>{{ selectedFlow.res_body || selectedFlow.error || '（空）' }}</pre>
        </div>
      </div>
      </div>
      <Teleport to="body">
        <div v-if="capMenu.show" class="xb-ctx-layer" @mousedown.self="closeCapMenu" @contextmenu.self.prevent="closeCapMenu">
          <div class="xb-ctx-menu" :style="{ left: `${capMenu.x}px`, top: `${capMenu.y}px` }" @mousedown.stop @contextmenu.prevent>
            <template v-for="(opt, index) in capMenuOptions" :key="String(opt.key ?? index)">
              <div v-if="opt.type === 'divider'" class="xb-ctx-sep" />
              <div
                v-else
                class="xb-ctx-item"
                :class="{ danger: opt.key === 'delete' }"
                @mouseenter="capHoverKey = String(opt.key ?? '')"
                @click="pickCapItem(opt)"
              >
                <component :is="asMenuNode(opt.icon)" v-if="typeof opt.icon === 'function'" />
                <span>{{ opt.label }}</span>
                <span v-if="opt.children" class="xb-ctx-arrow">›</span>
                <div v-if="opt.children && capHoverKey === String(opt.key)" class="xb-ctx-sub" @click.stop>
                  <div
                    v-for="(child, childIndex) in opt.children"
                    :key="String(child.key ?? childIndex)"
                    class="xb-ctx-item"
                    @click="pickCapItem(child)"
                  >
                    <span>{{ child.label }}</span>
                  </div>
                </div>
              </div>
            </template>
          </div>
        </div>
      </Teleport>
      </div>
      </div>
    </div>

    <ApiLoadTest
      v-else-if="store.workspace === 'load'"
      :current="tab!"
      :cases="store.testCases"
      :execute="executeLoadHit"
      :focus-target="loadFocusToken"
      v-model:ai-open="aiOpen"
    />

    <div v-else-if="store.workspace === 'cases'" class="cases-page">
      <div class="case-subtabs">
        <button type="button" :class="{ on: casePane === 'list' }" @click="casePane = 'list'">用例</button>
        <button type="button" :class="{ on: casePane === 'report' }" @click="casePane = 'report'">测试报告</button>
        <button type="button" :class="{ on: casePane === 'docs' }" @click="casePane = 'docs'">文档</button>
        <span class="case-env">环境变量 {{ store.envVars.filter((v) => v.key).length }} 项</span>
      </div>
      <div v-show="casePane === 'list'" class="case-body">
        <div class="case-groups">
          <button
            v-for="item in CASE_GROUPS"
            :key="item.id"
            type="button"
            :class="{ on: caseGroup === item.id }"
            @click="caseGroup = item.id"
          >{{ item.label }} ({{ groupCount(item.id) }})</button>
          <div class="case-tools">
            <NInput v-model:value="caseQuery" size="small" placeholder="搜索" clearable style="width: 180px" />
            <NButton size="small" @click="showAddCase = true; newCaseName = tab.name">添加用例</NButton>
            <NButton size="small" type="primary" :loading="runningCases" @click="runCases(filteredCases)">全部运行</NButton>
          </div>
        </div>
        <div class="case-table">
          <div class="case-head">
            <span></span>
            <span>名称</span>
            <span>分组</span>
            <span>运行结果</span>
            <span></span>
          </div>
          <div v-if="!filteredCases.length" class="empty-hint">还没有测试用例，把当前请求添加进来即可</div>
          <div v-for="item in filteredCases" :key="item.id" class="case-row">
            <label class="kv-check"><input v-model="item.enabled" class="theme-check" type="checkbox" /></label>
            <button type="button" class="case-name" @click="openCase(item)">{{ item.name }}</button>
            <span>{{ groupLabel(item.group) }}</span>
            <span>
              <template v-if="item.lastOk === true"><span class="badge ok">通过</span> {{ item.lastStatus }}</template>
              <template v-else-if="item.lastOk === false"><span class="badge err">失败</span> {{ item.lastStatus || item.lastError }}</template>
              <span v-else class="meta">未运行</span>
            </span>
            <span class="case-ops">
              <button type="button" @click="runCases([item])">运行</button>
              <button type="button" @click="store.removeTestCase(item.id)">删除</button>
            </span>
          </div>
        </div>
      </div>
      <div v-show="casePane === 'report'" class="case-report">
        <div class="report-cards">
          <div><em>{{ caseStats.total }}</em> 用例</div>
          <div><em>{{ caseStats.pass }}</em> 通过</div>
          <div><em>{{ caseStats.fail }}</em> 失败</div>
          <div><em>{{ caseStats.ran }}</em> 已运行</div>
        </div>
        <div v-if="!store.testCases.length" class="empty-hint">运行用例后会在这里汇总结果</div>
        <div v-for="item in store.testCases" :key="item.id" class="report-row">
          <strong>{{ item.name }}</strong>
          <span>{{ groupLabel(item.group) }}</span>
          <span v-if="item.lastOk === true" class="badge ok">通过 {{ item.lastStatus }}</span>
          <span v-else-if="item.lastOk === false" class="badge err">失败 {{ item.lastStatus || item.lastError }}</span>
          <span v-else class="meta">未运行</span>
        </div>
      </div>
      <div v-show="casePane === 'docs'" class="case-docs">
        <div v-if="!store.testCases.length" class="empty-hint">添加用例后会生成简要文档</div>
        <article v-for="item in store.testCases" :key="item.id" class="case-doc">
          <h4>{{ item.name }}</h4>
          <p>分组：{{ groupLabel(item.group) }} · {{ item.snapshot.method || 'GET' }} {{ item.snapshot.url || '-' }}</p>
        </article>
      </div>
    </div>

    <div v-else class="request-page">
    <div class="api-tabs">
      <NTabs
        :value="store.activeId"
        type="card"
        size="small"
        closable
        addable
        @update:value="store.activeId = $event"
        @close="onTabClose"
        @add="store.addTab()"
      >
        <NTabPane v-for="item in store.tabs" :key="item.id" :name="item.id">
          <template #tab>
            <span class="tab-chip" @contextmenu.prevent.stop="openTabMenu($event, item)">
              <span class="tab-method" :style="{ color: methodColor(item.method) }">{{ item.method }}</span>
              <span class="tab-name">{{ item.name || '未命名' }}</span>
            </span>
          </template>
        </NTabPane>
      </NTabs>
      <NDropdown
        v-if="tabMenu.show"
        placement="bottom-start"
        trigger="manual"
        :show="true"
        :options="tabMenuOptions"
        @select="onTabMenu"
        @clickoutside="tabMenu.show = false"
      >
        <span class="cap-menu-anchor" :style="{ left: `${tabMenu.x}px`, top: `${tabMenu.y}px` }"></span>
      </NDropdown>
    </div>

    <div class="req-title">
      <NIcon size="15"><CreateOutline /></NIcon>
      <input v-model="tab.name" class="name-plain" aria-label="请求名称" placeholder="未命名" />
    </div>

    <div class="req-bar">
      <div class="req-combo">
        <NSelect
          v-model:value="tab.method"
          class="method-select"
          size="small"
          :style="{ '--method-color': methodColor(tab.method) }"
          :options="METHODS"
          :consistent-menu-width="false"
          :show-checkmark="false"
          :render-label="renderMethodLabel"
          :render-tag="renderMethodTag"
        />
        <input
          v-model="tab.url"
          class="url-plain"
          list="xb-api-url-history"
          placeholder="输入请求 URL，或粘贴 cURL"
          @paste="onUrlPaste"
          @blur="onUrlBlur"
          @keyup.enter="send"
        />
        <datalist v-if="tab.urlHint" id="xb-api-url-history">
          <option v-for="item in store.urlHistory" :key="item" :value="item" />
        </datalist>
      </div>
      <NButton type="primary" class="send-btn" :loading="tab.sending" @click="send"><template #icon><NIcon><PaperPlaneOutline /></NIcon></template>发送</NButton>
      <NDropdown trigger="click" :options="moreOptions" @select="onMore">
        <NButton class="side-btn">更多</NButton>
      </NDropdown>
      <button type="button" class="collapse-btn" :class="{ closed: respCollapsed }" :title="respCollapsed ? '展开响应' : '折叠响应'" @click="respCollapsed = !respCollapsed">
        <NIcon size="16"><ChevronForwardOutline /></NIcon>
      </button>
    </div>

    <div class="work-wrap" :class="{ 'with-ai': aiOpen, resizing: aiResizing }">
    <div class="work">
      <div class="req-pane" :style="reqSplit && !respCollapsed ? { flex: `0 0 ${reqSplit}px`, width: `${reqSplit}px` } : undefined">
        <NTabs v-model:value="editorTab" class="editor-tabs" size="small" type="line">
          <NTabPane name="params" :tab="`参数${kvFilled(tab.params).length ? `(${kvFilled(tab.params).length})` : ''}`">
            <div class="kv-block">
              <div class="kv-toolbar">
                <span>参数列表</span>
                <div class="kv-tools">
                  <button type="button" title="复制" @click="copyKv(tab.params)"><NIcon size="15"><CopyOutline /></NIcon></button>
                  <button type="button" title="删除已勾选" @click="removeCheckedKv(tab.params)"><NIcon size="15"><TrashOutline /></NIcon></button>
                </div>
              </div>
              <div class="kv-table">
                <div class="kv-head">
                  <label class="kv-check">
                    <input
                      class="theme-check"
                      type="checkbox"
                      :checked="kvAllChecked(tab.params)"
                      :indeterminate="kvSomeChecked(tab.params)"
                      @change="onToggleAll(tab.params, $event)"
                    />
                  </label>
                  <div>键</div>
                  <div>值</div>
                  <div></div>
                </div>
                <div v-for="(row, i) in tab.params" :key="row.id" class="kv-line">
                  <label class="kv-check"><input v-model="row.enabled" class="theme-check" type="checkbox" /></label>
                  <input v-model="row.key" :placeholder="i === 0 ? '键' : ''" @input="onKvInput(row, tab.params)" />
                  <input v-model="row.value" :placeholder="i === 0 ? '值' : ''" @input="onKvInput(row, tab.params)" />
                  <button type="button" class="kv-del" @click="removeKvRow(tab.params, row.id)">×</button>
                </div>
              </div>
            </div>
          </NTabPane>
          <NTabPane name="headers" :tab="`请求头${kvFilled(tab.headers).length ? `(${kvFilled(tab.headers).length})` : ''}`">
            <div class="kv-block">
              <div class="kv-toolbar">
                <span>请求头</span>
                <div class="kv-tools">
                  <button type="button" title="复制" @click="copyKv(tab.headers)"><NIcon size="15"><CopyOutline /></NIcon></button>
                  <button type="button" title="删除已勾选" @click="removeCheckedKv(tab.headers)"><NIcon size="15"><TrashOutline /></NIcon></button>
                </div>
              </div>
              <div class="kv-table">
                <div class="kv-head">
                  <label class="kv-check">
                    <input
                      class="theme-check"
                      type="checkbox"
                      :checked="kvAllChecked(tab.headers)"
                      :indeterminate="kvSomeChecked(tab.headers)"
                      @change="onToggleAll(tab.headers, $event)"
                    />
                  </label>
                  <div>键</div>
                  <div>值</div>
                  <div></div>
                </div>
                <div v-for="(row, i) in tab.headers" :key="row.id" class="kv-line">
                  <label class="kv-check"><input v-model="row.enabled" class="theme-check" type="checkbox" /></label>
                  <input v-model="row.key" :placeholder="i === 0 ? '键' : ''" @input="onKvInput(row, tab.headers)" />
                  <input v-model="row.value" :placeholder="i === 0 ? '值' : ''" @input="onKvInput(row, tab.headers)" />
                  <button type="button" class="kv-del" @click="removeKvRow(tab.headers, row.id)">×</button>
                </div>
              </div>
            </div>
          </NTabPane>
          <NTabPane name="body">
            <template #tab>
              <span>请求体</span>
              <i v-if="bodyHasContent" class="tab-dot" />
            </template>
            <div class="pane-fill">
              <div class="sub-toolbar">
                <div class="sub-left">
                  <span>数据类型</span>
                  <NDropdown trigger="click" :options="bodyTypeOptions" @select="(key) => setBodyKind(String(key) as BodyKind)">
                    <button type="button" class="link-drop">
                      {{ bodyTypeLabel }}
                      <NIcon size="14"><ChevronDownOutline /></NIcon>
                    </button>
                  </NDropdown>
                </div>
                <div v-if="tab.bodyKind === 'json'" class="sub-right">
                  <button type="button" title="格式化 JSON" @click="formatBodyJson">{}</button>
                </div>
                <div v-else-if="tab.bodyKind === 'form' || tab.bodyKind === 'urlencoded'" class="sub-right">
                  <button type="button" title="复制" @click="copyKv(tab.form)"><NIcon size="15"><CopyOutline /></NIcon></button>
                  <button type="button" title="删除已勾选" @click="removeCheckedKv(tab.form)"><NIcon size="15"><TrashOutline /></NIcon></button>
                </div>
              </div>
              <LineNumberEditor
                v-if="tab.bodyKind === 'json' || tab.bodyKind === 'text' || tab.bodyKind === 'xml' || tab.bodyKind === 'raw'"
                v-model="tab.bodyText"
                :placeholder="tab.bodyKind === 'json' ? '{\n  \n}' : '请求体'"
              />
              <div v-else-if="tab.bodyKind === 'urlencoded'" class="kv-block">
                <div class="kv-table">
                  <div class="kv-head">
                    <label class="kv-check">
                      <input
                        class="theme-check"
                        type="checkbox"
                        :checked="kvAllChecked(tab.form)"
                        :indeterminate="kvSomeChecked(tab.form)"
                        @change="onToggleAll(tab.form, $event)"
                      />
                    </label>
                    <div>键</div>
                    <div>值</div>
                    <div></div>
                  </div>
                  <div v-for="(row, i) in tab.form" :key="row.id" class="kv-line">
                    <label class="kv-check"><input v-model="row.enabled" class="theme-check" type="checkbox" /></label>
                    <input v-model="row.key" :placeholder="i === 0 ? '键' : ''" @input="onKvInput(row, tab.form)" />
                    <input v-model="row.value" :placeholder="i === 0 ? '值' : ''" @input="onKvInput(row, tab.form)" />
                    <button type="button" class="kv-del" @click="removeKvRow(tab.form, row.id)">×</button>
                  </div>
                </div>
              </div>
              <div v-else-if="tab.bodyKind === 'form'" class="kv-block">
                <input ref="formFileInput" type="file" hidden @change="onFormFile" />
                <div class="kv-table">
                  <div class="kv-head">
                    <label class="kv-check">
                      <input
                        class="theme-check"
                        type="checkbox"
                        :checked="kvAllChecked(tab.form)"
                        :indeterminate="kvSomeChecked(tab.form)"
                        @change="onToggleAll(tab.form, $event)"
                      />
                    </label>
                    <div>键</div>
                    <div>值</div>
                    <div></div>
                  </div>
                  <div
                    v-for="(row, i) in tab.form"
                    :key="row.id"
                    class="kv-line"
                    :class="{ 'is-textarea': row.kind === 'textarea' }"
                  >
                    <label class="kv-check"><input v-model="row.enabled" class="theme-check" type="checkbox" /></label>
                    <input v-model="row.key" :placeholder="i === 0 ? '键' : ''" @input="onKvInput(row, tab.form)" />
                    <textarea
                      v-if="row.kind === 'textarea'"
                      v-model="row.value"
                      :placeholder="i === 0 ? '值' : ''"
                      @input="onKvInput(row, tab.form)"
                    />
                    <div v-else-if="row.kind === 'file'" class="kv-file">
                      <button type="button" @click="pickFormFile(row)">{{ row.fileName ? '更换文件' : '选择文件' }}</button>
                      <span class="kv-file-name" :title="row.fileName">{{ row.fileName || '未选择文件' }}</span>
                    </div>
                    <input
                      v-else
                      v-model="row.value"
                      :placeholder="i === 0 ? '值' : ''"
                      @input="onKvInput(row, tab.form)"
                    />
                    <NDropdown
                      trigger="click"
                      :options="formFieldOptions"
                      @select="(key) => setFormFieldKind(row, String(key))"
                    >
                      <button type="button" class="kv-more" title="字段类型">
                        <NIcon size="16"><EllipsisHorizontalOutline /></NIcon>
                      </button>
                    </NDropdown>
                  </div>
                </div>
              </div>
              <div v-else-if="tab.bodyKind === 'file'" class="file-body">
                <input ref="fileInput" type="file" hidden @change="onBodyFile" />
                <NButton size="small" @click="pickBodyFile">选择文件</NButton>
                <span class="file-name">{{ tab.fileName || '未选择文件' }}</span>
              </div>
              <div v-else class="pane-empty">该请求没有 Body</div>
            </div>
          </NTabPane>
          <NTabPane name="script" tab="脚本">
            <div class="pane-fill">
              <div class="sub-toolbar">
                <label class="enable-line">
                  <input v-model="tab.scriptEnabled" class="theme-check" type="checkbox" />
                  启用
                </label>
              </div>
              <LineNumberEditor
                v-model="tab.testScript"
                :disabled="!tab.scriptEnabled"
                :placeholder="SCRIPT_HINT"
              />
            </div>
          </NTabPane>
          <NTabPane name="auth" tab="授权">
            <div class="pane-fill">
              <div class="sub-toolbar">
                <div class="sub-left">
                  <span>授权类型</span>
                  <NDropdown trigger="click" :options="authTypeOptions" @select="(key) => setAuthType(String(key) as AuthType)">
                    <button type="button" class="link-drop">
                      {{ authTypeLabel }}
                      <NIcon size="14"><ChevronDownOutline /></NIcon>
                    </button>
                  </NDropdown>
                </div>
              </div>
              <div v-if="tab.authType === 'bearer'" class="auth-fields">
                <label>Token</label>
                <NInput v-model:value="tab.authToken" placeholder="Bearer Token" />
              </div>
              <div v-else-if="tab.authType === 'basic' || tab.authType === 'digest'" class="auth-fields">
                <label>用户名</label>
                <NInput v-model:value="tab.authUser" placeholder="Username" />
                <label>密码</label>
                <NInput v-model:value="tab.authPass" type="password" show-password-on="click" placeholder="Password" />
              </div>
              <div v-else-if="tab.authType === 'apikey'" class="auth-fields">
                <label>Key</label>
                <NInput v-model:value="tab.authKey" placeholder="Header / Query 名" />
                <label>Value</label>
                <NInput v-model:value="tab.authValue" placeholder="值" />
                <label>位置</label>
                <NSelect v-model:value="tab.authIn" :options="[{ label: '放到 Header', value: 'header' }, { label: '放到 Query', value: 'query' }]" />
              </div>
              <div v-else class="pane-empty">未设置授权</div>
            </div>
          </NTabPane>
          <NTabPane name="settings" tab="设置">
            <div class="settings-list">
              <button type="button" class="settings-fold" @click="settingsOpen = !settingsOpen">
                <span>请求设置</span>
                <NIcon size="16" :class="{ open: settingsOpen }"><ChevronDownOutline /></NIcon>
              </button>
              <template v-if="settingsOpen">
                <label class="setting-item">
                  <input v-model="tab.autoSaveHistory" class="theme-check" type="checkbox" />
                  <div>
                    <strong>自动保存</strong>
                    <p>发送请求后是否自动保存到历史记录。</p>
                  </div>
                </label>
                <label class="setting-item">
                  <input v-model="tab.useCookie" class="theme-check" type="checkbox" />
                  <div>
                    <strong>使用 Cookie</strong>
                    <p>自动保存响应 Cookie，并在请求头中带上相关 Cookie。</p>
                  </div>
                </label>
                <label class="setting-item">
                  <input v-model="tab.sslVerify" class="theme-check" type="checkbox" />
                  <div>
                    <strong>SSL 证书校验</strong>
                    <p>检查服务器返回的 SSL 证书是否合法，仅在发送 HTTPS 时有效。</p>
                  </div>
                </label>
                <label class="setting-item">
                  <input v-model="tab.omitEmptyEquals" class="theme-check" type="checkbox" />
                  <div>
                    <strong>参数省略等号</strong>
                    <p>如果请求参数值为空值，拼接 URL 时将省略等号。</p>
                  </div>
                </label>
                <label class="setting-item">
                  <input v-model="tab.urlHint" class="theme-check" type="checkbox" />
                  <div>
                    <strong>URL 输入提示</strong>
                    <p>在 URL 输入框下拉中显示历史请求的 URL。</p>
                  </div>
                </label>
                <label class="setting-item">
                  <input v-model="tab.followRedirects" class="theme-check" type="checkbox" />
                  <div>
                    <strong>跟随重定向</strong>
                    <p>遇到 301 / 302 时自动跟随跳转。</p>
                  </div>
                </label>
                <div class="setting-item timeout">
                  <div>
                    <strong>超时（毫秒）</strong>
                    <p>请求超过该时间将中止。</p>
                  </div>
                  <NInputNumber v-model:value="tab.timeoutMs" :min="1000" :max="120000" :step="1000" size="small" />
                </div>
              </template>
            </div>
          </NTabPane>
        </NTabs>
      </div>

      <div v-if="!respCollapsed" class="split" :class="{ on: splitting }" @mousedown="startSplit" />

      <ApiResponsePane
        v-if="paneAlive && !respCollapsed"
        :response="tab.response"
        :error="tab.error"
        :sending="tab.sending"
        :parsed-json="parsedJson"
        :parsed-cookies="parsedCookies"
        :hex-dump="hexDumpText"
        :more-options="respMoreOptions"
        v-model:tab="respTab"
        v-model:body-view="bodyView"
        v-model:search="respSearch"
        v-model:search-open="respSearchOpen"
        v-model:json-expanded="jsonExpanded"
        @more="onRespMore"
        @copy="(t, ok) => ok === 'resp' ? copyResp() : copyText(t, ok)"
        @format="formatRespJson"
        @download="downloadResp()"
      />
    </div>

    </div>
    </div>

    <NModal v-model:show="showAddLoad" preset="card" title="添加接口测试" style="width: 440px">
      <div class="auth-fields">
        <label>名称</label>
        <NInput v-model:value="newLoadName" placeholder="接口名称" @keyup.enter="addCurrentToLoadTest" />
      </div>
      <template #footer>
        <div class="modal-actions">
          <NButton @click="showAddLoad = false">取消</NButton>
          <NButton type="primary" @click="addCurrentToLoadTest">添加</NButton>
        </div>
      </template>
    </NModal>

    <NModal v-model:show="showAddCase" preset="card" title="添加测试用例" style="width: 440px">
      <div class="auth-fields">
        <label>名称</label>
        <NInput v-model:value="newCaseName" placeholder="用例名称" />
        <label>分组</label>
        <NSelect
          v-model:value="newCaseGroup"
          :options="CASE_GROUPS.filter((g) => g.id !== 'all').map((g) => ({ label: g.label, value: g.id }))"
        />
      </div>
      <template #footer>
        <div class="modal-actions">
          <NButton @click="showAddCase = false">取消</NButton>
          <NButton type="primary" @click="addCaseFromCurrent">添加</NButton>
        </div>
      </template>
    </NModal>

    <NModal v-model:show="showImport" preset="card" :title="importKind === 'curl' ? '导入 cURL' : '导入报文'" style="width: 640px">
      <NInput v-model:value="importText" type="textarea" :placeholder="importKind === 'curl' ? '粘贴 curl 命令' : '粘贴 HTTP 报文'" :autosize="{ minRows: 10, maxRows: 18 }" />
      <template #footer>
        <div class="modal-actions">
          <NButton @click="showImport = false">取消</NButton>
          <NButton type="primary" @click="applyImport">导入</NButton>
        </div>
      </template>
    </NModal>

    <NModal v-model:show="showCookies" preset="card" title="管理 Cookie" style="width: 720px">
      <div class="cookie-toolbar">
        <NButton size="small" @click="store.addCookie()">新增</NButton>
      </div>
      <div v-for="item in store.cookies" :key="item.id" class="cookie-row">
        <input v-model="item.enabled" class="theme-check" type="checkbox" />
        <NInput v-model:value="item.domain" size="tiny" placeholder="Domain" />
        <NInput v-model:value="item.name" size="tiny" placeholder="Name" />
        <NInput v-model:value="item.value" size="tiny" placeholder="Value" />
        <NInput v-model:value="item.path" size="tiny" placeholder="/" style="max-width: 90px" />
        <NButton size="tiny" quaternary @click="store.removeCookie(item.id)">删除</NButton>
      </div>
      <div v-if="!store.cookies.length" class="empty-hint">暂无 Cookie，发送带 Set-Cookie 的响应后会自动记录</div>
    </NModal>

    <NModal v-model:show="showCode" preset="card" title="生成代码" style="width: 720px">
      <div class="code-langs">
        <button
          v-for="item in CODE_LANGS"
          :key="item.id"
          type="button"
          :class="{ on: codeLang === item.id }"
          @click="codeLang = item.id"
        >{{ item.label }}</button>
      </div>
      <pre class="gen-code">{{ generatedCodeText() }}</pre>
      <template #footer>
        <div class="modal-actions">
          <NButton @click="showCode = false">关闭</NButton>
          <NButton type="primary" @click="copyText(generatedCodeText(), '已复制代码')">复制</NButton>
        </div>
      </template>
    </NModal>

    <NModal v-model:show="showSaveApi" class="save-api-modal" preset="card" :title="saveAsMode ? '另存为' : '保存API'" style="width: 480px">
      <div class="save-api">
        <label class="save-label">名称 <i>*</i></label>
        <NInput v-model:value="saveName" placeholder="接口名称" @keyup.enter="confirmSaveApi" />
        <div class="save-to-head">
          <span>保存至</span>
          <div class="save-to-ops">
            <button type="button" :disabled="!saveFolderId" title="返回上级" @click="backSaveFolder">
              <NIcon size="16"><ArrowBackOutline /></NIcon>
            </button>
            <button type="button" title="新建集合" @click="showNewCol = true; newColName = ''">
              <NIcon size="16"><AddOutline /></NIcon>
            </button>
          </div>
        </div>
        <div class="save-box">
          <div v-if="showNewCol" class="new-col-row">
            <NInput v-model:value="newColName" placeholder="集合名称" @keyup.enter="createCollectionInSave" />
            <NButton size="small" @click="showNewCol = false">取消</NButton>
            <NButton size="small" type="primary" @click="createCollectionInSave">创建</NButton>
          </div>
          <div v-else-if="!saveFolderCols.length" class="save-empty">
            <NIcon size="48"><CubeOutline /></NIcon>
            <p>没有任何集合</p>
            <NButton size="small" type="primary" ghost @click="showNewCol = true; newColName = ''">新建集合</NButton>
          </div>
          <button
            v-for="col in saveFolderCols"
            :key="col.id"
            type="button"
            class="save-col"
            :class="{ on: saveTargetId === col.id }"
            @click="saveTargetId = col.id"
            @dblclick="enterSaveFolder(col)"
          >
            <NIcon size="18"><CubeOutline /></NIcon>
            <span>{{ col.name }}</span>
            <span class="save-col-go" @click.stop="enterSaveFolder(col)">
              <NIcon size="14"><ChevronForwardOutline /></NIcon>
            </span>
          </button>
        </div>
      </div>
      <template #footer>
        <div class="modal-actions">
          <NButton @click="showSaveApi = false">取消</NButton>
          <NButton type="primary" @click="confirmSaveApi">保存</NButton>
        </div>
      </template>
    </NModal>

    <NModal v-model:show="showCollections" preset="card" title="我的集合" style="width: 560px">
      <div class="col-browse">
        <div class="col-browse-bar">
          <button type="button" class="icon-btn" :disabled="!browseColId" @click="openBrowseFolder(browseParent?.parentId || null)">
            <NIcon size="16"><ArrowBackOutline /></NIcon>
          </button>
          <strong>{{ browseParent?.name || '全部集合' }}</strong>
          <NButton size="small" secondary @click="showNewCol = true; newColName = ''">新建集合</NButton>
        </div>
        <div v-if="showNewCol" class="new-col-row">
          <NInput v-model:value="newColName" size="small" placeholder="集合名称" @keyup.enter="createCollectionInBrowse" />
          <NButton size="small" @click="showNewCol = false">取消</NButton>
          <NButton size="small" type="primary" @click="createCollectionInBrowse">创建</NButton>
        </div>
        <div v-if="!browseColId">
          <div v-if="!store.collections.filter((c) => !c.parentId).length" class="save-empty">
            <NIcon size="48"><CubeOutline /></NIcon>
            <p>还没有集合，保存接口时可以新建</p>
          </div>
          <div v-for="col in store.collections.filter((c) => !c.parentId)" :key="col.id" class="browse-row">
            <button type="button" class="browse-name" @click="openBrowseFolder(col.id)">{{ col.name }}</button>
            <span class="meta">{{ store.savedRequests.filter((r) => r.collectionId === col.id).length }} 个接口</span>
            <NButton class="browse-del" size="tiny" quaternary @click="store.removeCollection(col.id)">删除</NButton>
          </div>
        </div>
        <div v-else>
          <div v-for="col in browseCols" :key="col.id" class="browse-row">
            <button type="button" class="browse-name" @click="openBrowseFolder(col.id)">{{ col.name }}</button>
            <NButton class="browse-del" size="tiny" quaternary @click="store.removeCollection(col.id)">删除</NButton>
          </div>
          <div v-if="!browseItems.length && !browseCols.length" class="empty-hint">这个集合还没有接口</div>
          <div v-for="item in browseItems" :key="item.id" class="browse-row">
            <button type="button" class="browse-name" @click="openSavedFromBrowse(item.id)">
              <span class="tab-method" :style="{ color: methodColor(String(item.snapshot.method || 'GET')) }">{{ item.snapshot.method || 'GET' }}</span>
              {{ item.name }}
            </button>
            <NButton class="browse-del" size="tiny" quaternary @click="store.removeSavedRequest(item.id)">删除</NButton>
          </div>
        </div>
      </div>
    </NModal>

    <NModal v-model:show="showEnv" preset="card" title="环境变量" style="width: 520px">
      <p class="hint">在 URL / Header / Body 中使用 <code>&#123;&#123;name&#125;&#125;</code> 引用</p>
      <div class="cookie-toolbar">
        <NButton size="small" @click="store.addEnv()">新增变量</NButton>
      </div>
      <div v-for="item in store.envVars" :key="item.id" class="cookie-row">
        <NInput v-model:value="item.key" size="tiny" placeholder="name" />
        <NInput v-model:value="item.value" size="tiny" placeholder="value" />
        <NButton size="tiny" quaternary @click="store.removeEnv(item.id)">删除</NButton>
      </div>
    </NModal>
  </div>
  </WorkspaceLayout>
</template>

<style scoped>
.api-page {
  flex: 1 1 0;
  min-height: 0;
  min-width: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--xb-surface);
}

.ws-tabs {
  display: flex;
  gap: 4px;
  padding: 0 12px;
  border-bottom: 1px solid var(--xb-border);
  background: var(--xb-surface);
  flex-shrink: 0;
  border-radius: var(--xb-radius-md) var(--xb-radius-md) 0 0;
}

.ws-tabs button {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  height: 42px;
  position: relative;
  border: none;
  background: transparent;
  color: var(--xb-text-secondary);
  padding: 8px 4px;
  margin: 0 10px 0 0;
  font-size: 13px;
  cursor: pointer;
}

.ws-tabs button.on {
  color: var(--xb-primary);
  font-weight: 650;
}

.ws-tabs button.on::after {
  content: '';
  position: absolute;
  left: 0;
  right: 0;
  bottom: -1px;
  height: 2px;
  border-radius: 2px;
  background: var(--xb-primary);
}

.request-page,
.case-body {
  flex: 1 1 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.capture-page,
.cases-page {
  flex: 1 1 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  padding: 10px 12px 12px;
}

.capture-page {
  padding: 0 14px 10px;
  background: var(--xb-surface, #fff);
}

.capture-toolbar {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 8px;
  padding: 10px 0;
  flex-wrap: wrap;
  border-bottom: 1px solid var(--xb-border);
}

.proxy-pill {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  flex: 1 1 auto;
}

.proxy-title {
  font: 500 13px ui-monospace, monospace;
  border-left: 1px solid var(--xb-border);
  padding-left: 12px;
}
.proxy-state { font-weight: 600; font-size: 13px; margin-right: 4px; }
.capture-toolbar .toolbar-icons .icon-btn:not(.active) { color: var(--xb-text-secondary); }
.capture-toolbar .toolbar-icons .icon-btn {
  width: auto;
  padding: 0 9px;
  gap: 5px;
  font-size: 12px;
  border-radius: 6px;
}
.toolbar-icons .icon-btn:hover, .ws-tabs button:hover { color: var(--xb-primary); }
.toolbar-icons .icon-btn.active { background: var(--xb-primary-soft); color: var(--xb-primary); }

.proxy-dot {
  width: 10px;
  height: 10px;
  border-radius: 50%;
  background: #c4c4c4;
  flex: 0 0 auto;
}

.proxy-dot.on {
  background: #22c55e;
  box-shadow: 0 0 0 0 rgba(34, 197, 94, 0.5);
  animation: proxy-breathe 1.8s ease-in-out infinite;
}

.proxy-dot.pause {
  background: #f59e0b;
  animation: none;
}

@keyframes proxy-breathe {
  0%,
  100% {
    opacity: 1;
    box-shadow: 0 0 0 0 rgba(34, 197, 94, 0.5);
  }
  50% {
    opacity: 0.45;
    box-shadow: 0 0 0 6px rgba(34, 197, 94, 0);
  }
}

.toolbar-icons {
  display: flex;
  align-items: center;
  gap: 2px;
  margin-left: auto;
}

.capture-toolbar .icon-btn {
  width: 32px;
  height: 28px;
}

.icon-btn.sm {
  width: 28px;
  height: 28px;
}

.port-edit {
  width: 88px;
}

.cap-menu-anchor {
  position: fixed;
  width: 0;
  height: 0;
  z-index: 4000;
}

.capture-body {
  flex: 1 1 0;
  min-height: 0;
  min-width: 0;
  display: flex;
}

.capture-main {
  flex: 1 1 0;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.icon-btn {
  width: 40px;
  height: 36px;
  border: none;
  background: transparent;
  color: #9aa0a6;
  border-radius: 10px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
}

.icon-btn.active {
  color: #22c55e;
}

.icon-btn:disabled {
  opacity: 0.4;
  cursor: default;
}

.pause-btn {
  height: 40px;
  padding: 0 18px;
  border: 1px solid var(--xb-border);
  background: var(--xb-surface);
  border-radius: 10px;
  display: inline-flex;
  align-items: center;
  gap: 8px;
  font-size: 16px;
  font-weight: 600;
  color: var(--xb-text);
  cursor: pointer;
}

.pause-btn.ghost {
  background: transparent;
}

.pause-btn.stop {
  color: #dc2626;
  border-color: #fecaca;
}

.capture-guide {
  flex: 1 1 auto;
  min-height: 280px;
  margin: 0;
  padding: 32px 16px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  text-align: center;
  color: var(--xb-text-secondary);
  font-size: 15px;
  line-height: 1.7;
}

.capture-guide strong { font-size: 15px; color: var(--xb-text); }
.capture-guide p { font-size: 12px; margin: 4px 0 10px; }
.capture-row .hist-method, .capture-row .status-cell {
  justify-self: start;
  font: 600 11px/18px ui-monospace, monospace;
  padding: 0 5px;
  border-radius: 4px;
  background: color-mix(in srgb, currentColor 9%, transparent);
}
.capture-row .status-cell:not(.err) { color: #16a34a; }

.session-bar {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 4px 0;
}
.session-search {
  max-width: min(40%, 380px);
  margin-left: auto;
}
.session-tab {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  font-size: 13px;
  font-weight: 600;
}
.session-tab b {
  padding: 1px 6px;
  font: 600 11px/16px ui-monospace, monospace;
  background: var(--xb-primary-soft);
  color: var(--xb-primary);
  border-radius: 5px;
}

.capture-split {
  flex: 1 1 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 0;
}

.capture-filters,
.case-groups {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  align-items: center;
  margin-bottom: 10px;
}

.capture-filters {
  gap: 2px;
  margin: 0;
  padding: 4px 0 9px;
  align-items: center;
}

.capture-filters button,
.case-groups > button {
  border: none;
  background: var(--xb-surface-inset);
  color: var(--xb-text-secondary);
  border-radius: 999px;
  padding: 4px 10px;
  font-size: 12px;
  cursor: pointer;
}

.capture-filters button {
  background: transparent;
  border-radius: 5px;
  padding: 4px 8px;
  font-size: 12px;
  position: relative;
}

.capture-filters button.divider { margin-left: 13px; }
.capture-filters button.divider::before {
  transform: translateX(-7px);
  content: '';
  position: absolute;
  left: 0;
  top: 7px;
  bottom: 7px;
  width: 1px;
  background: var(--xb-border);
}

.capture-filters button.on,
.case-groups > button.on {
  background: var(--xb-primary-soft);
  color: var(--xb-text);
  font-weight: 600;
}

.capture-filters button:hover { background: var(--xb-surface-inset); }
.capture-filters button.on { background: var(--xb-primary-soft); color: var(--xb-primary); }

.case-tools {
  margin-left: auto;
  display: flex;
  gap: 8px;
  align-items: center;
}

.capture-table,
.case-table {
  flex: 1 1 0;
  min-height: 0;
  overflow: auto;
  border: 1px solid var(--xb-border);
  border-radius: 8px;
}

.capture-table {
  border: 1px solid var(--xb-border);
  border-radius: 8px;
  overscroll-behavior: none;
  display: flex;
  flex-direction: column;
}

.capture-head,
.capture-row {
  display: grid;
  grid-template-columns: 12px 42px 36px 68px minmax(150px, 1fr) minmax(80px, 13%) 60px minmax(90px, 16%);
  gap: 8px;
  align-items: center;
  padding: 7px 12px;
  font-size: 12px;
  min-width: 640px;
}

.capture-head,
.case-head {
  color: var(--xb-text-secondary);
  border-bottom: 1px solid var(--xb-border);
  background: var(--xb-surface-inset);
  font-weight: 600;
}

.capture-row {
  width: 100%;
  border: none;
  border-bottom: none;
  background: var(--xb-surface);
  text-align: left;
  cursor: pointer;
  color: var(--xb-text);
}

.capture-row.stripe {
  background: var(--xb-surface-inset);
}

.capture-row:hover,
.case-row:hover,
.capture-row.on {
  background: var(--xb-primary-soft);
}

.row-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: #d4d4d8;
}

.row-dot.on {
  background: #22c55e;
}

.row-dot.err {
  background: #ef4444;
}

.kind-icon {
  color: var(--xb-text-muted);
  display: inline-flex;
}

.app-cell,
.host-cell,
.status-cell {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.app-cell {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.app-icon {
  width: 16px;
  height: 16px;
  border-radius: 4px;
  flex: 0 0 auto;
  object-fit: contain;
}

.status-cell.err {
  color: #dc2626;
}

.capture-head {
  position: sticky;
  top: 0;
  z-index: 1;
}

.capture-detail {
  flex: 0 0 42%;
  min-height: 180px;
  border: 1px solid var(--xb-border);
  border-radius: 8px;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.detail-head {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 10px;
  border-bottom: 1px solid var(--xb-border);
}

.detail-tabs {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  padding: 6px 10px;
  border-bottom: 1px solid var(--xb-border);
}

.detail-tabs button {
  border: none;
  background: transparent;
  color: var(--xb-text-secondary);
  font-size: 12px;
  padding: 4px 8px;
  border-radius: 6px;
  cursor: pointer;
}

.detail-tabs button.on {
  background: var(--xb-primary-soft);
  color: var(--xb-text);
  font-weight: 600;
}

.detail-body {
  flex: 1 1 0;
  min-height: 0;
  overflow: auto;
  padding: 8px 10px;
}

.detail-body pre {
  margin: 0;
  font-size: 12px;
  white-space: pre-wrap;
  word-break: break-all;
}

.capture-detail .kv-table {
  width: 100%;
  font-size: 12px;
}

.capture-detail .kv-table td:first-child {
  width: 180px;
  color: var(--xb-text-muted);
  vertical-align: top;
  padding: 3px 8px 3px 0;
}

.cap-url {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.case-head,
.case-row {
  display: grid;
  grid-template-columns: 36px minmax(0, 1.4fr) 90px 160px 110px;
  gap: 8px;
  align-items: center;
  padding: 10px 12px;
  font-size: 13px;
}

.case-name {
  border: none;
  background: transparent;
  text-align: left;
  color: var(--xb-text);
  cursor: pointer;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.case-ops {
  display: flex;
  gap: 6px;
  justify-content: flex-end;
}

.case-ops button {
  border: 1px solid var(--xb-border);
  background: transparent;
  border-radius: 4px;
  padding: 2px 8px;
  font-size: 12px;
  color: var(--xb-text-secondary);
  cursor: pointer;
}

.case-subtabs {
  display: flex;
  align-items: center;
  gap: 4px;
  margin-bottom: 10px;
}

.case-subtabs button {
  border: none;
  background: transparent;
  color: var(--xb-text-secondary);
  padding: 6px 10px;
  font-size: 13px;
  cursor: pointer;
}

.case-subtabs button.on {
  color: var(--xb-text);
  font-weight: 650;
  box-shadow: inset 0 -2px 0 var(--xb-primary);
}

.case-env {
  margin-left: auto;
  font-size: 12px;
  color: var(--xb-text-muted);
}

.case-report,
.case-docs {
  flex: 1 1 0;
  min-height: 0;
  overflow: auto;
}

.report-cards {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 8px;
  margin-bottom: 12px;
}

.report-cards div {
  border: 1px solid var(--xb-border);
  border-radius: 8px;
  padding: 12px;
  background: var(--xb-surface);
  color: var(--xb-text-secondary);
  font-size: 12px;
}

.report-cards em {
  display: block;
  font-style: normal;
  font-size: 22px;
  font-weight: 700;
  color: var(--xb-text);
}

.report-row,
.case-doc {
  display: grid;
  grid-template-columns: minmax(0, 1.4fr) 90px 160px;
  gap: 8px;
  align-items: center;
  padding: 10px 4px;
  border-bottom: 1px solid var(--xb-border);
  font-size: 13px;
}

.case-doc {
  display: block;
}

.case-doc h4 {
  margin: 0 0 4px;
  font-size: 14px;
}

.case-doc p {
  margin: 0;
  color: var(--xb-text-secondary);
  font-size: 12px;
}

.api-tabs {
  display: flex;
  align-items: flex-end;
  gap: 4px;
  padding: 0 8px;
  border-bottom: 1px solid var(--xb-border);
  background: var(--xb-surface);
}

.api-tabs :deep(.n-tabs) {
  flex: 1 1 0;
  min-width: 0;
}

.api-tabs :deep(.n-tabs-tab) { font-size: 12px; padding: 6px 10px; }
.api-tabs :deep(.n-tabs-nav) {
  padding-top: 6px;
}

.api-tabs :deep(.n-tabs-pane-wrapper),
.api-tabs :deep(.n-tab-pane) {
  display: none;
}

.tab-method {
  background: color-mix(in srgb, currentColor 9%, transparent);
  border-radius: 4px;
  padding: 2px 5px;
  font-size: 11px;
  font-weight: 700;
  margin-right: 6px;
}

.tab-chip {
  display: inline-flex;
  align-items: center;
  max-width: 180px;
}

.tab-name {
  max-width: 140px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.req-title {
  padding: 9px 16px 4px;
  display: flex;
  align-items: center;
  color: var(--xb-text-muted);
  gap: 7px;
}

.name-plain {
  font-weight: 600;
  border: none;
  outline: none;
  background: transparent;
  font-size: 14px;
  color: var(--xb-text);
  width: min(360px, 100%);
}

.name-plain::placeholder {
  color: var(--xb-text-muted);
}

.req-bar {
  display: flex;
  gap: 8px;
  padding: 4px 16px 12px;
  align-items: center;
}

.req-combo {
  transition: box-shadow .15s;
  flex: 1 1 0;
  min-width: 0;
  display: flex;
  align-items: center;
  height: 36px;
  border: 1px solid var(--xb-border);
  border-radius: 4px;
  background: var(--xb-surface);
  overflow: hidden;
}

.req-combo:focus-within {
  border-color: var(--xb-primary);
  box-shadow: 0 0 0 3px var(--xb-primary-soft);
}

.method-select {
  border-right: 1px solid var(--xb-border);
  width: 108px;
  flex-shrink: 0;
}

.req-combo :deep(.n-base-selection) {
  --n-height: 34px !important;
  --n-border: none !important;
  --n-border-hover: none !important;
  --n-border-focus: none !important;
  --n-box-shadow-focus: none !important;
  --n-border-active: none !important;
  --n-border-focus-active: none !important;
  background: transparent !important;
}

.method-opt {
  font-weight: 700;
  font-size: 13px;
}

.method-select :deep(.n-base-selection-label),
.method-select :deep(.n-base-selection-overlay),
.method-select :deep(.n-base-selection-input) {
  color: var(--method-color) !important;
  font-weight: 700;
  font-size: 13px;
}

.url-plain {
  flex: 1 1 0;
  min-width: 0;
  height: 100%;
  border: none;
  outline: none;
  background: transparent;
  padding: 0 12px;
  font-family: ui-monospace, monospace;
  font-size: 13px;
  color: var(--xb-text);
}

.url-plain::placeholder {
  color: var(--xb-text-muted);
}

.send-btn,
.side-btn {
  height: 36px;
  padding: 0 16px;
}

.collapse-btn {
  width: 28px;
  height: 28px;
  border: none;
  background: transparent;
  color: var(--xb-text-muted);
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

.collapse-btn.closed {
  transform: rotate(180deg);
}

.req-pane :deep(.n-tabs-tab) {
  font-size: 13px;
}

.req-pane :deep(.n-tabs-tab-wrapper) .tab-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--xb-primary);
  display: inline-block;
  margin-left: 4px;
  vertical-align: 2px;
}

.req-pane :deep(.n-tabs-bar) {
  background: var(--xb-primary);
}

.work-wrap {
  flex: 1 1 0;
  min-height: 0;
  display: flex;
  min-width: 0;
}

.work-wrap.with-ai .work {
  min-width: 0;
}

.ai-resizer {
  flex: 0 0 6px;
  width: 6px;
  cursor: col-resize;
  background: transparent;
}

.ai-resizer:hover,
.ai-resizer.on,
.work-wrap.resizing .ai-resizer {
  background: var(--xb-primary-soft);
}

.ai-pane {
  flex: 0 0 auto;
  min-width: 280px;
  border-left: 1px solid var(--xb-border);
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--xb-surface);
}

.ai-pane :deep(.ai-chat) {
  flex: 1 1 0;
  min-height: 0;
  height: 100%;
}

.work {
  flex: 1 1 0;
  min-height: 0;
  min-width: 0;
  display: flex;
  flex-direction: row;
}

.req-pane {
  flex: 1 1 0;
  min-width: 280px;
  min-height: 0;
  overflow: auto;
  padding: 0;
}

.req-pane :deep(.n-tabs) {
  height: 100%;
  display: flex;
  flex-direction: column;
}

.req-pane :deep(.n-tabs-nav) {
  padding: 0 12px;
}

.req-pane :deep(.n-tabs-pane-wrapper),
.req-pane :deep(.n-tab-pane) {
  flex: 1 1 0;
  min-height: 0;
  overflow: auto;
  display: flex;
  flex-direction: column;
}

.kv-block {
  padding: 0 0 12px;
}

.kv-toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 6px 12px 8px;
  color: var(--xb-text-muted);
  font-size: 12px;
}

.kv-tools {
  display: flex;
  gap: 2px;
}

.kv-tools button {
  width: 26px;
  height: 26px;
  border: none;
  background: transparent;
  color: var(--xb-text-muted);
  cursor: pointer;
  border-radius: 4px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

.kv-tools button:hover {
  background: var(--xb-primary-soft);
  color: var(--xb-text);
}

.kv-table {
  border-top: 1px solid var(--xb-border);
}

.kv-head,
.kv-line {
  display: grid;
  grid-template-columns: 36px minmax(0, 1fr) minmax(0, 1fr) 36px;
  border-bottom: 1px solid var(--xb-border);
  min-height: 34px;
}

.kv-head {
  background: var(--xb-surface-inset);
  color: var(--xb-text-secondary);
  font-size: 12px;
}

.kv-head > div,
.kv-check {
  display: flex;
  align-items: center;
  padding: 0 8px;
  border-right: 1px solid var(--xb-border);
}

.kv-head > div:last-child,
.kv-line > :last-child {
  border-right: none;
}

.kv-line input[type='text'],
.kv-line input:not([type]) {
  border: none;
  outline: none;
  background: transparent;
  min-width: 0;
  padding: 0 10px;
  font-size: 13px;
  color: var(--xb-text);
  border-right: 1px solid var(--xb-border);
}

.kv-line input::placeholder {
  color: #c8c8c8;
}

.kv-del {
  border: none;
  background: transparent;
  color: transparent;
  cursor: pointer;
  font-size: 16px;
}

.kv-line:hover .kv-del {
  color: var(--xb-text-muted);
}

.kv-line.is-textarea {
  align-items: stretch;
  min-height: 72px;
}

.kv-line textarea {
  border: none;
  outline: none;
  resize: vertical;
  min-height: 64px;
  padding: 8px 10px;
  font-size: 13px;
  line-height: 1.4;
  background: transparent;
  color: var(--xb-text);
  border-right: 1px solid var(--xb-border);
  font-family: inherit;
}

.kv-file {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  padding: 0 10px;
  border-right: 1px solid var(--xb-border);
}

.kv-file button {
  flex: none;
  height: 24px;
  padding: 0 8px;
  border: 1px solid var(--xb-border);
  border-radius: 4px;
  background: var(--xb-surface);
  color: var(--xb-text);
  font-size: 12px;
  cursor: pointer;
}

.kv-file button:hover {
  border-color: var(--xb-primary);
  color: var(--xb-primary);
}

.kv-file-name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 12px;
  color: var(--xb-text-muted);
}

.kv-more {
  border: none;
  background: transparent;
  color: var(--xb-text-muted);
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

.kv-more:hover {
  color: var(--xb-text);
}

.theme-check {
  appearance: none;
  -webkit-appearance: none;
  width: 14px;
  height: 14px;
  margin: 0;
  border: 1px solid var(--xb-border);
  border-radius: 2px;
  background: var(--xb-surface);
  cursor: pointer;
  display: inline-grid;
  place-items: center;
}

.theme-check:checked {
  background: var(--xb-primary);
  border-color: var(--xb-primary);
}

.theme-check:checked::after {
  content: '';
  width: 7px;
  height: 4px;
  border: 1.5px solid var(--xb-bg);
  border-top: 0;
  border-right: 0;
  transform: rotate(-45deg) translateY(-0.5px);
}

.theme-check:indeterminate {
  background: var(--xb-primary);
  border-color: var(--xb-primary);
}

.theme-check:indeterminate::after {
  content: '';
  width: 8px;
  height: 0;
  border-top: 1.5px solid var(--xb-bg);
}

.split {
  width: 6px;
  cursor: col-resize;
  flex-shrink: 0;
  background: transparent;
  position: relative;
}

.split::before {
  content: '';
  position: absolute;
  top: 0;
  bottom: 0;
  left: 2px;
  width: 1px;
  background: var(--xb-border);
}

.split:hover,
.split.on {
  background: var(--xb-primary-soft);
}

.resp-pane {
  flex: 1 1 0;
  min-width: 240px;
  min-height: 0;
  border-left: none;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--xb-surface);
}

.resp-tabs,
.resp-subbar {
  display: flex;
  align-items: center;
  min-height: 36px;
  padding: 0 8px 0 12px;
  border-bottom: 1px solid var(--xb-border);
  gap: 4px;
}

.resp-tabs button,
.view-tabs button {
  border: none;
  background: transparent;
  color: var(--xb-text-secondary);
  font-size: 13px;
  padding: 8px 8px;
  cursor: pointer;
}

.resp-tabs button.on,
.view-tabs button.on {
  color: var(--xb-text);
  font-weight: 600;
  box-shadow: inset 0 -2px 0 var(--xb-primary);
}

.view-tabs button:disabled {
  opacity: 0.35;
  cursor: not-allowed;
}

.resp-tabs-right,
.resp-actions,
.view-tabs {
  display: flex;
  align-items: center;
  gap: 4px;
}

.resp-tabs-right {
  margin-left: auto;
}

.resp-actions {
  margin-left: auto;
}

.ver-pill,
.status-pill {
  font-size: 12px;
  font-weight: 700;
  border-radius: 999px;
  padding: 1px 8px;
}

.ver-pill {
  color: #16a34a;
  background: rgba(22, 163, 74, 0.1);
}

.status-pill.ok {
  color: #fff;
  background: #16a34a;
}

.status-pill.warn {
  color: #fff;
  background: #d97706;
}

.status-pill.err {
  color: #fff;
  background: #dc2626;
}

.time-pill {
  font-size: 12px;
  font-weight: 650;
  color: var(--xb-text-secondary);
}

.icon-btn {
  width: 28px;
  height: 28px;
  border: none;
  background: transparent;
  color: var(--xb-text-muted);
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: 4px;
}

.icon-btn:hover {
  background: var(--xb-primary-soft);
  color: var(--xb-text);
}

.resp-search {
  padding: 6px 12px;
  border-bottom: 1px solid var(--xb-border);
}

.resp-search input {
  width: 100%;
  height: 30px;
  border: 1px solid var(--xb-border);
  border-radius: 4px;
  padding: 0 10px;
  outline: none;
  background: var(--xb-surface);
  color: var(--xb-text);
}

.resp-main {
  flex: 1 1 0;
  min-height: 0;
  overflow: auto;
  display: flex;
  flex-direction: column;
}

.json-wrap {
  flex: 1 1 0;
  min-height: 0;
  overflow: auto;
  padding: 6px 0 12px;
}

.hex-view {
  margin: 0;
  padding: 10px 12px;
  font-family: 'Cascadia Code', Consolas, monospace;
  font-size: 12px;
  white-space: pre;
  overflow: auto;
}

.cookie-head,
.cookie-line {
  grid-template-columns: 140px 1fr 80px 36px !important;
}

.resp-main .kv-row {
  grid-template-columns: 180px 1fr 36px;
  align-items: center;
}

.perf-list {
  padding: 16px 20px;
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.perf-list > div {
  display: flex;
  justify-content: space-between;
  gap: 16px;
  font-size: 13px;
}

.perf-list span {
  color: var(--xb-text-muted);
}

.badge {
  font-size: 12px;
  font-weight: 700;
}

.badge.ok { color: #16a34a; }
.badge.warn { color: #d97706; }
.badge.err { color: #dc2626; }

.meta {
  color: var(--xb-text-muted);
  font-size: 12px;
}

.resp-body,
.code-box {
  margin: 0;
  padding: 10px 12px;
  font-family: 'Cascadia Code', Consolas, monospace;
  font-size: 12px;
  white-space: pre-wrap;
  word-break: break-all;
  overflow: auto;
  min-height: 0;
}

.resp-empty {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  color: var(--xb-text-muted);
  gap: 10px;
  font-size: 13px;
}

.empty-clip {
  width: 56px;
  height: 56px;
  opacity: 0.45;
}

.empty-clip .zzz {
  fill: currentColor;
}

.empty-hint {
  padding: 24px;
  color: var(--xb-text-muted);
  text-align: center;
}

.pane-fill {
  display: flex;
  flex-direction: column;
  min-height: 0;
  height: 100%;
  padding: 0 0 8px;
}

.pane-fill :deep(.ln-editor) {
  margin: 0 12px;
}

.sub-toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  min-height: 36px;
  padding: 0 12px;
  color: var(--xb-text-secondary);
  font-size: 13px;
}

.sub-left,
.sub-right,
.enable-line {
  display: flex;
  align-items: center;
  gap: 8px;
}

.link-drop {
  border: none;
  background: transparent;
  color: var(--xb-text);
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  gap: 2px;
  padding: 0;
}

.sub-right button {
  border: none;
  background: transparent;
  color: var(--xb-text-muted);
  cursor: pointer;
  font-family: inherit;
}

.pane-empty {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--xb-text-muted);
  font-size: 13px;
}

.file-body {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 16px 12px;
}

.file-name {
  color: var(--xb-text-secondary);
  font-size: 13px;
}

.auth-fields {
  display: flex;
  flex-direction: column;
  gap: 8px;
  max-width: 420px;
  padding: 8px 12px 16px;
  font-size: 12px;
  color: var(--xb-text-secondary);
}

.settings-list {
  padding: 4px 16px 24px;
}

.settings-fold {
  width: 100%;
  display: flex;
  align-items: center;
  justify-content: space-between;
  border: none;
  background: transparent;
  padding: 10px 0;
  color: var(--xb-text-secondary);
  font-size: 13px;
  cursor: pointer;
}

.settings-fold .open {
  transform: rotate(180deg);
}

.setting-item {
  display: flex;
  gap: 10px;
  align-items: flex-start;
  padding: 12px 0;
  cursor: pointer;
}

.setting-item.timeout {
  align-items: center;
  justify-content: space-between;
  cursor: default;
}

.setting-item strong {
  display: block;
  font-size: 13px;
  color: var(--xb-text);
  font-weight: 600;
}

.setting-item p {
  margin: 4px 0 0;
  font-size: 12px;
  color: var(--xb-text-muted);
  line-height: 1.5;
}

.setting-item .theme-check {
  margin-top: 3px;
}

.kv-list {
  padding: 8px 12px 16px;
}

.kv-row {
  display: grid;
  grid-template-columns: 180px 1fr;
  gap: 12px;
  padding: 6px 0;
  border-bottom: 1px solid var(--xb-border-soft);
  font-size: 12px;
}

.cookie-toolbar {
  margin-bottom: 10px;
}

.cookie-row {
  display: flex;
  gap: 8px;
  align-items: center;
  margin-bottom: 8px;
}

.hint {
  font-size: 12px;
  color: var(--xb-text-muted);
  margin-bottom: 10px;
}

.code-langs {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  margin-bottom: 10px;
}

.code-langs button {
  height: 28px;
  padding: 0 10px;
  border: 1px solid var(--xb-border);
  border-radius: 6px;
  background: transparent;
  color: var(--xb-text-secondary);
  font-size: 12px;
  cursor: pointer;
}

.code-langs button.on {
  color: var(--xb-text);
  font-weight: 650;
  border-color: var(--xb-primary);
  background: var(--xb-primary-soft);
}

.gen-code {
  margin: 0;
  max-height: 420px;
  overflow: auto;
  padding: 12px 14px;
  border: 1px solid var(--xb-border);
  border-radius: 8px;
  background: var(--xb-surface-inset, #f7f8fa);
  font-family: 'Cascadia Code', Consolas, monospace;
  font-size: 12px;
  line-height: 1.55;
  white-space: pre-wrap;
  word-break: break-word;
}

.modal-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}

.save-api {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.save-label {
  font-size: 13px;
  color: var(--xb-text);
}

.save-label i {
  color: #d03050;
  font-style: normal;
}

.save-to-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  color: var(--xb-text-secondary);
  font-size: 13px;
}

.save-to-ops {
  display: flex;
  gap: 2px;
}

.save-to-ops button,
.col-browse-bar > .icon-btn {
  width: 28px;
  height: 28px;
  border: none;
  background: transparent;
  color: var(--xb-text-secondary);
  cursor: pointer;
  border-radius: 6px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex: none;
}

.save-to-ops button:hover:not(:disabled),
.col-browse-bar > .icon-btn:hover:not(:disabled) {
  background: var(--xb-primary-soft);
  color: var(--xb-text);
}

.save-to-ops button:disabled,
.col-browse-bar > .icon-btn:disabled {
  opacity: 0.35;
  cursor: default;
}

.save-box {
  min-height: 220px;
  border: 1px solid var(--xb-border);
  border-radius: 8px;
  padding: 8px;
  overflow: auto;
}

.save-empty {
  min-height: 200px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  color: #9ca3af;
}

.save-empty p {
  margin: 0;
  font-size: 13px;
}

.save-col,
.browse-row {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  min-width: 0;
  box-sizing: border-box;
  padding: 8px 10px;
  border: none;
  background: transparent;
  text-align: left;
  color: var(--xb-text);
  cursor: pointer;
  border-radius: 6px;
}

.save-col:hover,
.browse-row:hover {
  background: var(--xb-primary-soft, #f5f5f5);
}

.save-col.on {
  background: var(--xb-primary-soft);
  color: var(--xb-primary);
}

.save-col-go {
  margin-left: auto;
  color: var(--xb-text-muted);
}

.col-browse {
  min-width: 0;
}

.new-col-row {
  display: flex;
  gap: 8px;
  align-items: center;
  margin-bottom: 12px;
  min-width: 0;
}

.new-col-row :deep(.n-input) {
  flex: 1 1 0;
  min-width: 0;
}

.new-col-row :deep(.n-button) {
  flex: none;
}

.browse-row .meta {
  flex: none;
  font-size: 12px;
  color: var(--xb-text-muted);
}

.browse-del {
  flex: none;
  margin-left: auto;
}

.col-browse-bar {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 10px;
  min-width: 0;
}

.col-browse-bar strong {
  flex: 1 1 0;
  min-width: 0;
  font-size: 13px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.browse-name {
  flex: 1 1 0;
  min-width: 0;
  border: none;
  background: transparent;
  text-align: left;
  color: inherit;
  cursor: pointer;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

</style>
