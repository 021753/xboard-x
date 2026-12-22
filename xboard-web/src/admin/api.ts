const TOKEN_KEY = 'xb-admin-token'

export function getToken() {
  return sessionStorage.getItem(TOKEN_KEY)
}

export function setToken(token: string | null) {
  if (token) sessionStorage.setItem(TOKEN_KEY, token)
  else sessionStorage.removeItem(TOKEN_KEY)
}

export class ApiError extends Error {
  status: number

  constructor(status: number, message: string) {
    super(message)
    this.status = status
  }
}

export async function uploadRelease(file: File) {
  const headers: Record<string, string> = { 'X-Filename': encodeURIComponent(file.name) }
  const token = getToken()
  if (token) headers.Authorization = `Bearer ${token}`
  const response = await fetch('/api/admin/releases/upload', { method: 'POST', headers, body: file })
  const data = (await response.json().catch(() => ({}))) as { message?: string; filename?: string; filepath?: string; sizeBytes?: number; sizeLabel?: string }
  if (!response.ok) {
    if (response.status === 401) setToken(null)
    throw new ApiError(response.status, data.message || '上传失败')
  }
  return data as { filename: string; filepath: string; sizeBytes: number; sizeLabel: string }
}

export async function uploadImage(file: File) {
  const data = await new Promise<string>((resolve, reject) => {
    const reader = new FileReader()
    reader.onload = () => resolve(String(reader.result || ''))
    reader.onerror = () => reject(new Error('读取图片失败'))
    reader.readAsDataURL(file)
  })
  return api<{ url: string }>('/api/admin/upload', {
    method: 'POST',
    body: { filename: file.name, mime: file.type, data },
  })
}

export async function api<T>(path: string, options: { method?: string; body?: unknown; auth?: boolean } = {}): Promise<T> {
  const headers: Record<string, string> = { 'Content-Type': 'application/json' }
  if (options.auth !== false) {
    const token = getToken()
    if (token) headers.Authorization = `Bearer ${token}`
  }
  const response = await fetch(path, {
    method: options.method ?? 'GET',
    headers,
    body: options.body === undefined ? undefined : JSON.stringify(options.body),
  })
  const data = (await response.json().catch(() => ({}))) as { message?: string }
  if (!response.ok) {
    if (response.status === 401) setToken(null)
    throw new ApiError(response.status, data.message || '请求失败')
  }
  return data as T
}

export function visitorId() {
  const key = 'xb-visitor'
  const existing = localStorage.getItem(key)
  if (existing) return existing
  const next = `v_${Math.random().toString(36).slice(2)}${Date.now().toString(36)}`
  localStorage.setItem(key, next)
  return next
}

export function trackVisit(path: string) {
  if (path.startsWith('/admin')) return
  void fetch('/api/admin/track', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      path,
      referrer: document.referrer,
      visitorId: visitorId(),
    }),
  }).catch(() => undefined)
}
