import { defineStore } from 'pinia'
import { computed, ref, watch } from 'vue'
import { vaultGet, vaultSet } from '@/api'

export type HttpMethod = 'GET' | 'POST' | 'PUT' | 'PATCH' | 'DELETE' | 'HEAD' | 'OPTIONS'
export type BodyKind = 'none' | 'json' | 'text' | 'xml' | 'raw' | 'urlencoded' | 'form' | 'file'
export type AuthType = 'inherit' | 'none' | 'bearer' | 'basic' | 'apikey' | 'digest'
export type ApiWorkspace = 'capture' | 'request' | 'load' | 'cases'
export type TestCaseGroup = 'positive' | 'negative' | 'boundary' | 'security' | 'other'

export type KvFieldKind = 'text' | 'textarea' | 'file'

export interface KvRow {
  id: string
  enabled: boolean
  key: string
  value: string
  kind?: KvFieldKind
  fileName?: string
  fileMime?: string
  fileB64?: string
}

export interface ApiCookie {
  id: string
  domain: string
  name: string
  value: string
  path: string
  enabled: boolean
}

export interface ApiEnvVar {
  id: string
  key: string
  value: string
}

export interface ApiHistoryItem {
  id: string
  at: number
  method: HttpMethod
  url: string
  name: string
  status?: number
  time_ms?: number
  error?: string
  size?: number
  host?: string
  contentType?: string
  httpVersion?: string
  snapshot: Partial<ApiTab>
}

export interface ApiLoadTarget {
  id: string
  name: string
  snapshot: Partial<ApiTab>
}

export interface ApiTestCase {
  id: string
  name: string
  group: TestCaseGroup
  enabled: boolean
  snapshot: Partial<ApiTab>
  assertStatus?: number | null
  lastStatus?: number
  lastOk?: boolean
  lastError?: string
  lastAt?: number
}

export interface ApiResponse {
  status: number
  status_text: string
  time_ms: number
  size: number
  headers: { name: string; value: string }[]
  cookies: string[]
  content_type: string
  body: string
  is_binary: boolean
  http_version?: string
}

export interface ApiTab {
  id: string
  name: string
  method: HttpMethod
  url: string
  params: KvRow[]
  headers: KvRow[]
  bodyKind: BodyKind
  bodyText: string
  form: KvRow[]
  authType: AuthType
  authToken: string
  authUser: string
  authPass: string
  authKey: string
  authValue: string
  authIn: 'header' | 'query'
  timeoutMs: number
  followRedirects: boolean
  preScript: string
  testScript: string
  scriptEnabled: boolean
  autoSaveHistory: boolean
  useCookie: boolean
  sslVerify: boolean
  omitEmptyEquals: boolean
  urlHint: boolean
  fileName: string
  sending: boolean
  error: string
  response: ApiResponse | null
  savedId: string
  collectionId: string
}

export interface ApiCollection {
  id: string
  name: string
  parentId: string | null
}

export interface ApiSavedRequest {
  id: string
  collectionId: string
  name: string
  snapshot: Partial<ApiTab>
  updatedAt: number
}

const TABS_KEY = 'xb-api-tabs-v1'
const COOKIE_KEY = 'xb-api-cookies-v1'
const ENV_KEY = 'xb-api-env-v1'
const HISTORY_KEY = 'xb-api-url-history-v1'
const REQUEST_HISTORY_KEY = 'xb-api-request-history-v1'
const CASES_KEY = 'xb-api-cases-v1'
const LOAD_TARGETS_KEY = 'xb-api-load-targets-v1'
const WORKSPACE_KEY = 'xb-api-workspace-v1'
const COLLECTIONS_KEY = 'xb-api-collections-v1'
const SAVED_KEY = 'xb-api-saved-v1'

function uid() {
  return `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`
}

function emptyRow(): KvRow {
  return { id: uid(), enabled: false, key: '', value: '', kind: 'text' }
}

export function createTab(partial?: Partial<ApiTab>): ApiTab {
  return {
    id: uid(),
    name: '未命名',
    method: 'GET',
    url: '',
    params: [emptyRow()],
    headers: [emptyRow()],
    bodyKind: 'none',
    bodyText: '',
    form: [emptyRow()],
    authType: 'none',
    authToken: '',
    authUser: '',
    authPass: '',
    authKey: '',
    authValue: '',
    authIn: 'header',
    timeoutMs: 30000,
    followRedirects: true,
    preScript: '',
    testScript: '',
    scriptEnabled: true,
    autoSaveHistory: true,
    useCookie: true,
    sslVerify: true,
    omitEmptyEquals: true,
    urlHint: true,
    fileName: '',
    sending: false,
    error: '',
    response: null,
    savedId: '',
    collectionId: '',
    ...partial,
  }
}

function loadJson<T>(key: string, fallback: T): T {
  try {
    const raw = localStorage.getItem(key)
    if (!raw) return fallback
    return JSON.parse(raw) as T
  } catch {
    return fallback
  }
}

export const useApiTesterStore = defineStore('apiTester', () => {
  const tabs = ref<ApiTab[]>(loadJson<Partial<ApiTab>[]>(TABS_KEY, [createTab()]).map((item) => createTab(item)))
  const activeId = ref(tabs.value[0]?.id || '')
  const cookies = ref<ApiCookie[]>(loadJson(COOKIE_KEY, []))
  const envVars = ref<ApiEnvVar[]>(loadJson(ENV_KEY, []))
  const urlHistory = ref<string[]>(loadJson(HISTORY_KEY, []))
  const requestHistory = ref<ApiHistoryItem[]>(loadJson(REQUEST_HISTORY_KEY, []))
  const testCases = ref<ApiTestCase[]>(loadJson(CASES_KEY, []))
  const loadTargets = ref<ApiLoadTarget[]>(loadJson(LOAD_TARGETS_KEY, []))
  const collections = ref<ApiCollection[]>(loadJson(COLLECTIONS_KEY, []))
  const savedRequests = ref<ApiSavedRequest[]>(loadJson(SAVED_KEY, []))
  const workspace = ref<ApiWorkspace>((localStorage.getItem(WORKSPACE_KEY) as ApiWorkspace) || 'request')
  if (!['capture', 'request', 'load', 'cases'].includes(workspace.value)) workspace.value = 'request'

  if (!requestHistory.value.length && urlHistory.value.length) {
    requestHistory.value = urlHistory.value.map((url) => ({
      id: uid(),
      at: 0,
      method: 'GET' as HttpMethod,
      url,
      name: url.replace(/^https?:\/\//, '').slice(0, 28),
      snapshot: { method: 'GET' as HttpMethod, url },
    }))
  }

  if (!tabs.value.length) {
    const tab = createTab()
    tabs.value = [tab]
    activeId.value = tab.id
  }

  const active = computed(() => tabs.value.find((t) => t.id === activeId.value) || tabs.value[0])

  let vaultHydrated = false
  void (async () => {
    try {
      const [vCookies, vEnv, vAuth] = await Promise.all([
        vaultGet('api_cookies'),
        vaultGet('api_env'),
        vaultGet('api_tab_auth'),
      ])
      if (vCookies) {
        const parsed = JSON.parse(vCookies)
        if (Array.isArray(parsed)) cookies.value = parsed
      } else if (cookies.value.length) {
        void vaultSet('api_cookies', JSON.stringify(cookies.value)).catch(() => undefined)
      }
      localStorage.removeItem(COOKIE_KEY)

      if (vEnv) {
        const parsed = JSON.parse(vEnv)
        if (Array.isArray(parsed)) envVars.value = parsed
      } else if (envVars.value.length) {
        void vaultSet('api_env', JSON.stringify(envVars.value)).catch(() => undefined)
      }
      localStorage.removeItem(ENV_KEY)

      if (vAuth) {
        const map = JSON.parse(vAuth) as Record<string, { authToken?: string; authPass?: string; authValue?: string }>
        if (map && typeof map === 'object') {
          tabs.value.forEach((t) => {
            const sec = map[t.id]
            if (!sec) return
            if (sec.authToken) t.authToken = sec.authToken
            if (sec.authPass) t.authPass = sec.authPass
            if (sec.authValue) t.authValue = sec.authValue
          })
        }
      }
    } catch {
      /* ignore vault init failure in non-tauri browser preview */
    } finally {
      vaultHydrated = true
    }
  })()

  function safeSetItem(key: string, value: string) {
    try {
      localStorage.setItem(key, value)
    } catch {
      /* ignore quota exceeded */
    }
  }

  function makeDebounced(fn: () => void, delay = 400) {
    let timer: ReturnType<typeof setTimeout> | null = null
    return () => {
      if (timer) clearTimeout(timer)
      timer = setTimeout(() => {
        timer = null
        fn()
      }, delay)
    }
  }

  const persistTabs = makeDebounced(() => {
    const authMap: Record<string, { authToken: string; authPass: string; authValue: string }> = {}
    const slim = tabs.value.map(({ sending: _s, response: _res, error: _err, authToken, authPass, authValue, ...rest }) => {
      if (authToken || authPass || authValue) {
        authMap[rest.id] = { authToken, authPass, authValue }
      }
      return {
        ...rest,
        authToken: '',
        authPass: '',
        authValue: '',
        sending: false,
        response: null,
        error: '',
        form: rest.form.map((row) => {
          if (row.fileB64 && row.fileB64.length > 400_000) {
            const { fileB64: _omit, ...keep } = row
            return keep
          }
          return row
        }),
      }
    })
    safeSetItem(TABS_KEY, JSON.stringify(slim))
    if (vaultHydrated) {
      void vaultSet('api_tab_auth', JSON.stringify(authMap)).catch(() => undefined)
    }
  }, 400)

  watch(tabs, persistTabs, { deep: true })
  watch(
    cookies,
    makeDebounced(() => {
      if (vaultHydrated) void vaultSet('api_cookies', JSON.stringify(cookies.value)).catch(() => undefined)
    }, 350),
    { deep: true },
  )
  watch(
    envVars,
    makeDebounced(() => {
      if (vaultHydrated) void vaultSet('api_env', JSON.stringify(envVars.value)).catch(() => undefined)
    }, 350),
    { deep: true },
  )
  watch(urlHistory, makeDebounced(() => safeSetItem(HISTORY_KEY, JSON.stringify(urlHistory.value)), 300), { deep: true })
  watch(requestHistory, makeDebounced(() => safeSetItem(REQUEST_HISTORY_KEY, JSON.stringify(requestHistory.value)), 400), { deep: true })
  watch(testCases, makeDebounced(() => safeSetItem(CASES_KEY, JSON.stringify(testCases.value)), 350), { deep: true })
  watch(loadTargets, makeDebounced(() => safeSetItem(LOAD_TARGETS_KEY, JSON.stringify(loadTargets.value)), 350), { deep: true })
  watch(collections, makeDebounced(() => safeSetItem(COLLECTIONS_KEY, JSON.stringify(collections.value)), 350), { deep: true })
  watch(savedRequests, makeDebounced(() => safeSetItem(SAVED_KEY, JSON.stringify(savedRequests.value)), 350), { deep: true })
  watch(workspace, (v) => safeSetItem(WORKSPACE_KEY, v))

  function rememberUrl(url: string) {
    const next = url.trim()
    if (!next) return
    urlHistory.value = [next, ...urlHistory.value.filter((item) => item !== next)].slice(0, 30)
  }

  function snapshotTab(tab: ApiTab): Partial<ApiTab> {
    const { id: _id, sending: _sending, error: _error, response: _response, ...rest } = tab
    return JSON.parse(JSON.stringify(rest)) as Partial<ApiTab>
  }

  function rememberRequest(
    tab: ApiTab,
    extra?: { status?: number; time_ms?: number; error?: string; size?: number; contentType?: string; httpVersion?: string },
  ) {
    const url = tab.url.trim()
    if (!url) return
    const full = url.includes('://') ? url : `http://${url}`
    rememberUrl(full)
    let host = ''
    try {
      host = new URL(full).hostname
    } catch {
      host = ''
    }
    const item: ApiHistoryItem = {
      id: uid(),
      at: Date.now(),
      method: tab.method,
      url: full,
      name: tab.name || url,
      status: extra?.status,
      time_ms: extra?.time_ms,
      error: extra?.error,
      size: extra?.size,
      host,
      contentType: extra?.contentType,
      httpVersion: extra?.httpVersion,
      snapshot: snapshotTab(tab),
    }
    requestHistory.value = [item, ...requestHistory.value].slice(0, 200)
  }

  function removeHistory(id: string) {
    requestHistory.value = requestHistory.value.filter((item) => item.id !== id)
  }

  function clearHistory() {
    requestHistory.value = []
  }

  function addTab(tab?: Partial<ApiTab>) {
    const next = createTab(tab)
    tabs.value.push(next)
    activeId.value = next.id
    return tabs.value[tabs.value.length - 1]!
  }

  function closeTab(id: string) {
    closeTabs([id])
  }

  function closeTabs(ids: string[]) {
    if (!ids.length) return
    const drop = new Set(ids)
    const remain = tabs.value.filter((t) => !drop.has(t.id))
    if (!remain.length) {
      const tab = createTab()
      tabs.value = [tab]
      activeId.value = tab.id
      return
    }
    const lostActive = drop.has(activeId.value)
    tabs.value = remain
    if (lostActive) activeId.value = remain[remain.length - 1].id
  }

  function duplicateTab(id: string) {
    const tab = tabs.value.find((t) => t.id === id)
    if (!tab) return
    const snap = snapshotTab(tab)
    return addTab({
      ...snap,
      name: `${tab.name || '未命名'} 副本`,
      savedId: '',
      collectionId: '',
    })
  }

  function addCollection(name: string, parentId: string | null = null) {
    const item: ApiCollection = {
      id: uid(),
      name: name.trim() || '新建集合',
      parentId,
    }
    collections.value.push(item)
    return collections.value[collections.value.length - 1]!
  }

  function removeCollection(id: string) {
    const ids = new Set<string>([id])
    let growing = true
    while (growing) {
      growing = false
      for (const col of collections.value) {
        if (col.parentId && ids.has(col.parentId) && !ids.has(col.id)) {
          ids.add(col.id)
          growing = true
        }
      }
    }
    collections.value = collections.value.filter((c) => !ids.has(c.id))
    savedRequests.value = savedRequests.value.filter((r) => !ids.has(r.collectionId))
  }

  function saveRequest(opts: { collectionId: string; name: string; snapshot: Partial<ApiTab>; id?: string }) {
    const name = opts.name.trim() || '未命名'
    if (opts.id) {
      const existed = savedRequests.value.find((r) => r.id === opts.id)
      if (existed) {
        existed.name = name
        existed.collectionId = opts.collectionId
        existed.snapshot = opts.snapshot
        existed.updatedAt = Date.now()
        return existed
      }
    }
    const item: ApiSavedRequest = {
      id: uid(),
      collectionId: opts.collectionId,
      name,
      snapshot: opts.snapshot,
      updatedAt: Date.now(),
    }
    savedRequests.value.push(item)
    return savedRequests.value[savedRequests.value.length - 1]!
  }

  function removeSavedRequest(id: string) {
    savedRequests.value = savedRequests.value.filter((r) => r.id !== id)
  }

  function openSavedRequest(id: string) {
    const item = savedRequests.value.find((r) => r.id === id)
    if (!item) return null
    const opened = tabs.value.find((t) => t.savedId === item.id)
    if (opened) {
      activeId.value = opened.id
      return opened
    }
    return addTab({
      ...item.snapshot,
      name: item.name,
      savedId: item.id,
      collectionId: item.collectionId,
    })
  }

  function resetTab(id: string) {
    const idx = tabs.value.findIndex((t) => t.id === id)
    if (idx < 0) return
    const keepId = tabs.value[idx].id
    tabs.value[idx] = createTab({ id: keepId })
  }

  function clearResponse(id: string) {
    const tab = tabs.value.find((t) => t.id === id)
    if (!tab) return
    tab.response = null
    tab.error = ''
  }

  function applyEnv(text: string) {
    return text.replace(/\{\{\s*([a-zA-Z0-9_.-]+)\s*\}\}/g, (_, key) => {
      const found = envVars.value.find((item) => item.key === key)
      return found ? found.value : `{{${key}}}`
    })
  }

  function cookiesForUrl(url: string) {
    let host = ''
    try {
      host = new URL(url.includes('://') ? url : `http://${url}`).hostname
    } catch {
      return ''
    }
    return cookies.value
      .filter((c) => c.enabled && c.name && (host === c.domain || host.endsWith(`.${c.domain}`) || !c.domain))
      .map((c) => `${c.name}=${c.value}`)
      .join('; ')
  }

  function ingestSetCookie(url: string, raw: string[]) {
    let host = ''
    try {
      host = new URL(url.includes('://') ? url : `http://${url}`).hostname
    } catch {
      host = ''
    }
    for (const line of raw) {
      const parts = line.split(';').map((p) => p.trim()).filter(Boolean)
      const nv = parts[0]
      if (!nv || !nv.includes('=')) continue
      const eq = nv.indexOf('=')
      const name = nv.slice(0, eq).trim()
      const value = nv.slice(eq + 1).trim()
      let domain = host
      let path = '/'
      for (const part of parts.slice(1)) {
        const [k, v] = part.split('=').map((s) => s.trim())
        if (k.toLowerCase() === 'domain' && v) domain = v.replace(/^\./, '')
        if (k.toLowerCase() === 'path' && v) path = v
      }
      const existed = cookies.value.find((c) => c.name === name && c.domain === domain)
      if (existed) {
        existed.value = value
        existed.path = path
      } else {
        cookies.value.push({ id: uid(), domain, name, value, path, enabled: true })
      }
    }
  }

  function addCookie() {
    cookies.value.push({ id: uid(), domain: '', name: '', value: '', path: '/', enabled: true })
  }

  function removeCookie(id: string) {
    cookies.value = cookies.value.filter((c) => c.id !== id)
  }

  function addLoadTarget(partial: { name: string; snapshot: Partial<ApiTab> }) {
    const item: ApiLoadTarget = {
      id: uid(),
      name: partial.name.trim() || '未命名接口',
      snapshot: partial.snapshot || snapshotTab(active.value),
    }
    loadTargets.value.push(item)
    return loadTargets.value[loadTargets.value.length - 1]!
  }

  function updateLoadTarget(id: string, snapshot: Partial<ApiTab>) {
    const item = loadTargets.value.find((t) => t.id === id)
    if (item) item.snapshot = snapshot
  }

  function removeLoadTarget(id: string) {
    loadTargets.value = loadTargets.value.filter((t) => t.id !== id)
  }

  function addTestCase(partial?: Partial<ApiTestCase>) {
    const item: ApiTestCase = {
      id: uid(),
      name: partial?.name || '未命名用例',
      group: partial?.group || 'positive',
      enabled: partial?.enabled ?? true,
      snapshot: partial?.snapshot || snapshotTab(active.value),
      assertStatus: partial?.assertStatus ?? null,
    }
    testCases.value.push(item)
    return testCases.value[testCases.value.length - 1]!
  }

  function removeTestCase(id: string) {
    testCases.value = testCases.value.filter((item) => item.id !== id)
  }

  function addEnv() {
    envVars.value.push({ id: uid(), key: '', value: '' })
  }

  function removeEnv(id: string) {
    envVars.value = envVars.value.filter((item) => item.id !== id)
  }

  return {
    tabs,
    activeId,
    active,
    cookies,
    envVars,
    urlHistory,
    requestHistory,
    testCases,
    loadTargets,
    collections,
    savedRequests,
    workspace,
    rememberUrl,
    rememberRequest,
    removeHistory,
    clearHistory,
    addTab,
    closeTab,
    closeTabs,
    duplicateTab,
    resetTab,
    clearResponse,
    applyEnv,
    cookiesForUrl,
    ingestSetCookie,
    addCookie,
    removeCookie,
    addLoadTarget,
    updateLoadTarget,
    removeLoadTarget,
    addTestCase,
    removeTestCase,
    addEnv,
    removeEnv,
    addCollection,
    removeCollection,
    saveRequest,
    removeSavedRequest,
    openSavedRequest,
    snapshotTab,
    emptyRow,
    uid,
  }
})
