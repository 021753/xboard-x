import type { ApiTab, BodyKind, HttpMethod, KvFieldKind, KvRow } from '@/stores/apiTester'
import { createTab } from '@/stores/apiTester'

const METHODS: HttpMethod[] = ['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'HEAD', 'OPTIONS']

function uid() {
  return `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`
}

function row(key = '', value = '', kind: KvFieldKind = 'text', fileName = ''): KvRow {
  return { id: uid(), enabled: true, key, value, kind, fileName }
}

function parseFormField(raw: string): KvRow {
  const idx = raw.indexOf('=')
  const key = idx >= 0 ? raw.slice(0, idx) : raw
  let value = idx >= 0 ? raw.slice(idx + 1) : ''
  if (value.startsWith('@')) {
    const path = value.slice(1)
    const fileName = path.split(/[/\\]/).pop() || path
    return row(key, fileName, 'file', fileName)
  }
  if (value.includes('\n')) return row(key, value, 'textarea')
  return row(key, value, 'text')
}

function stripQuotes(value: string) {
  const t = value.trim()
  if ((t.startsWith("'") && t.endsWith("'")) || (t.startsWith('"') && t.endsWith('"'))) {
    return t.slice(1, -1)
  }
  return t
}

function tokenize(input: string) {
  const out: string[] = []
  let cur = ''
  let quote = ''
  for (let i = 0; i < input.length; i += 1) {
    const ch = input[i]
    if (quote) {
      if (ch === quote) quote = ''
      else cur += ch
      continue
    }
    if (ch === "'" || ch === '"') {
      quote = ch
      continue
    }
    if (/\s/.test(ch)) {
      if (cur) {
        out.push(cur)
        cur = ''
      }
      continue
    }
    if (ch === '\\' && i + 1 < input.length) {
      cur += input[i + 1]
      i += 1
      continue
    }
    cur += ch
  }
  if (cur) out.push(cur)
  return out
}

const CURL_ARG_FLAGS = new Set([
  '-X',
  '--request',
  '-H',
  '--header',
  '-d',
  '--data',
  '--data-raw',
  '--data-binary',
  '--data-urlencode',
  '-u',
  '--user',
  '--url',
  '-A',
  '--user-agent',
  '-b',
  '--cookie',
  '-e',
  '--referer',
  '-m',
  '--max-time',
  '--connect-timeout',
  '-x',
  '--proxy',
  '-o',
  '--output',
  '-w',
  '--write-out',
  '-F',
  '--form',
])

export function looksLikeCurl(raw: string) {
  return /^\s*curl(\.exe)?(\s|$)/i.test(raw.trim())
}

export function parseCurl(raw: string): Partial<ApiTab> {
  const text = raw
    .trim()
    .replace(/^\uFEFF/, '')
    .replace(/\\\r?\n/g, ' ')
    .replace(/\\\s+/g, ' ')
  const tokens = tokenize(text).filter((t) => t.trim())
  if (!tokens.length) throw new Error('cURL 为空')
  if (/^curl(\.exe)?$/i.test(tokens[0])) tokens.shift()

  let method: HttpMethod = 'GET'
  let url = ''
  const headers: KvRow[] = []
  let body = ''
  let bodyKind: BodyKind = 'none'
  let user = ''
  let pass = ''
  const form: KvRow[] = []

  for (let i = 0; i < tokens.length; i += 1) {
    const tok = tokens[i]
    const next = () => stripQuotes(tokens[++i] || '')
    if (tok.startsWith('--url=')) {
      url = stripQuotes(tok.slice(6))
    } else if (tok === '--url') {
      url = next()
    } else if (tok === '-X' || tok === '--request') {
      const m = next().toUpperCase() as HttpMethod
      if (METHODS.includes(m)) method = m
    } else if (tok.startsWith('-X') && tok.length > 2) {
      const m = tok.slice(2).toUpperCase() as HttpMethod
      if (METHODS.includes(m)) method = m
    } else if (tok === '-H' || tok === '--header') {
      const hv = next()
      const idx = hv.indexOf(':')
      if (idx > 0) headers.push(row(hv.slice(0, idx).trim(), hv.slice(idx + 1).trim()))
    } else if (tok === '-d' || tok === '--data' || tok === '--data-raw' || tok === '--data-binary' || tok === '--data-urlencode') {
      body = body ? `${body}&${next()}` : next()
      if (method === 'GET') method = 'POST'
    } else if (tok === '-F' || tok === '--form') {
      form.push(parseFormField(next()))
      if (method === 'GET') method = 'POST'
    } else if (tok.startsWith('--form=')) {
      form.push(parseFormField(stripQuotes(tok.slice(7))))
      if (method === 'GET') method = 'POST'
    } else if (tok === '-u' || tok === '--user') {
      const uv = next()
      const idx = uv.indexOf(':')
      user = idx >= 0 ? uv.slice(0, idx) : uv
      pass = idx >= 0 ? uv.slice(idx + 1) : ''
    } else if (tok === '-A' || tok === '--user-agent') {
      headers.push(row('User-Agent', next()))
    } else if (tok === '-b' || tok === '--cookie') {
      headers.push(row('Cookie', next()))
    } else if (tok === '-e' || tok === '--referer') {
      headers.push(row('Referer', next()))
    } else if (tok.startsWith('-')) {
      const flag = tok.split('=')[0]
      if (CURL_ARG_FLAGS.has(flag) && !tok.includes('=')) i += 1
    } else if (!url) {
      url = stripQuotes(tok)
    }
  }

  if (form.length) {
    bodyKind = 'form'
  } else if (body) {
    const ct = headers.find((h) => h.key.toLowerCase() === 'content-type')?.value || ''
    if (ct.includes('json') || /^[\[{]/.test(body.trim())) bodyKind = 'json'
    else if (ct.includes('xml') || body.trim().startsWith('<')) bodyKind = 'xml'
    else if (ct.includes('urlencoded') || (body.includes('=') && !body.trim().startsWith('{'))) bodyKind = 'urlencoded'
    else bodyKind = 'text'
  }

  if (bodyKind === 'urlencoded') {
    for (const pair of body.split('&')) {
      if (!pair) continue
      const idx = pair.indexOf('=')
      form.push(row(decodeURIComponent(idx >= 0 ? pair.slice(0, idx) : pair), decodeURIComponent(idx >= 0 ? pair.slice(idx + 1) : '')))
    }
  }

  return {
    name: url ? url.replace(/^https?:\/\//, '').slice(0, 24) : '未命名',
    method,
    url,
    headers: headers.length ? [...headers, row()] : [row(), row()],
    bodyKind,
    bodyText: bodyKind === 'urlencoded' ? '' : body,
    form: form.length ? [...form, row()] : [row(), row()],
    authType: user ? 'basic' : 'none',
    authUser: user,
    authPass: pass,
  }
}

export function parseHttpMessage(raw: string): Partial<ApiTab> {
  const text = raw.replace(/^\uFEFF/, '').trim()
  const split = text.split(/\r?\n\r?\n/)
  const head = split[0] || ''
  const body = split.slice(1).join('\n\n')
  const lines = head.split(/\r?\n/)
  const start = lines[0] || ''
  const m = start.match(/^([A-Z]+)\s+(\S+)/)
  let method: HttpMethod = 'GET'
  let path = '/'
  if (m && METHODS.includes(m[1] as HttpMethod)) {
    method = m[1] as HttpMethod
    path = m[2]
  }
  const headers: KvRow[] = []
  let host = ''
  for (const line of lines.slice(1)) {
    const idx = line.indexOf(':')
    if (idx < 0) continue
    const key = line.slice(0, idx).trim()
    const value = line.slice(idx + 1).trim()
    if (key.toLowerCase() === 'host') host = value
    headers.push(row(key, value))
  }
  const url = path.startsWith('http') ? path : host ? `http://${host}${path.startsWith('/') ? path : `/${path}`}` : path
  let bodyKind: BodyKind = body ? 'text' : 'none'
  const ct = headers.find((h) => h.key.toLowerCase() === 'content-type')?.value || ''
  if (ct.includes('json')) bodyKind = 'json'
  else if (ct.includes('xml')) bodyKind = 'xml'
  else if (ct.includes('urlencoded')) bodyKind = 'urlencoded'
  return {
    name: url.replace(/^https?:\/\//, '').slice(0, 24) || '未命名',
    method,
    url,
    headers: [...headers, row()],
    bodyKind,
    bodyText: body,
  }
}

function headerMap(headers: KvRow[]) {
  const hdr: Record<string, string> = {}
  for (const h of headers) {
    if (h.enabled && h.key.trim()) hdr[h.key] = h.value
  }
  return hdr
}

function hasBody(tab: ApiTab, body?: string) {
  return Boolean(body) && tab.method !== 'GET' && tab.method !== 'HEAD'
}

export function toCurl(tab: ApiTab, finalUrl: string, headers: KvRow[], body?: string) {
  const parts = ['curl']
  parts.push('-X', tab.method)
  parts.push(JSON.stringify(finalUrl))
  for (const h of headers) {
    if (!h.enabled || !h.key.trim()) continue
    parts.push('-H', JSON.stringify(`${h.key}: ${h.value}`))
  }
  if (tab.bodyKind === 'form') {
    for (const row of tab.form || []) {
      if (!row.enabled || !row.key.trim()) continue
      if (row.kind === 'file') parts.push('-F', JSON.stringify(`${row.key}=@${row.fileName || row.value || 'file'}`))
      else parts.push('-F', JSON.stringify(`${row.key}=${row.value}`))
    }
  } else if (body && tab.method !== 'GET' && tab.method !== 'HEAD') {
    parts.push('--data-raw', JSON.stringify(body))
  }
  return parts.join(' ')
}

export function toFetch(tab: ApiTab, finalUrl: string, headers: KvRow[], body?: string) {
  const hdr = headerMap(headers)
  const init: string[] = [`method: '${tab.method}'`]
  if (Object.keys(hdr).length) init.push(`headers: ${JSON.stringify(hdr, null, 2)}`)
  if (hasBody(tab, body)) init.push(`body: ${JSON.stringify(body)}`)
  return `fetch(${JSON.stringify(finalUrl)}, {\n  ${init.join(',\n  ')}\n}).then(r => r.text()).then(console.log)`
}

export function toAxios(tab: ApiTab, finalUrl: string, headers: KvRow[], body?: string) {
  const hdr = headerMap(headers)
  const data = hasBody(tab, body) ? `,\n  data: ${JSON.stringify(body)}` : ''
  return `axios({\n  method: '${tab.method.toLowerCase()}',\n  url: ${JSON.stringify(finalUrl)},\n  headers: ${JSON.stringify(hdr, null, 2)}${data}\n})`
}

export function toPython(tab: ApiTab, finalUrl: string, headers: KvRow[], body?: string) {
  const hdr = headerMap(headers)
  const lines = ['import json', 'import requests', '', `URL = ${JSON.stringify(finalUrl)}`, 'HEADERS = {']
  const keys = Object.keys(hdr)
  keys.forEach((key, i) => {
    lines.push(`    ${JSON.stringify(key)}: ${JSON.stringify(hdr[key])}${i < keys.length - 1 ? ',' : ''}`)
  })
  lines.push('}')
  const method = tab.method.toLowerCase()
  if (hasBody(tab, body) && (tab.bodyKind === 'json' || (body && /^[\[{]/.test(body.trim())))) {
    lines.push('', `PAYLOAD = json.loads(${JSON.stringify(body)})`, `resp = requests.${method}(URL, headers=HEADERS, json=PAYLOAD)`)
  } else if (hasBody(tab, body)) {
    lines.push('', `DATA = ${JSON.stringify(body)}`, `resp = requests.${method}(URL, headers=HEADERS, data=DATA)`)
  } else {
    lines.push('', `resp = requests.${method}(URL, headers=HEADERS)`)
  }
  lines.push('print(resp.status_code)', 'print(resp.text)')
  return lines.join('\n')
}

export function toJava(tab: ApiTab, finalUrl: string, headers: KvRow[], body?: string) {
  const hdr = headerMap(headers)
  const lines = [
    'import java.net.URI;',
    'import java.net.http.HttpClient;',
    'import java.net.http.HttpRequest;',
    'import java.net.http.HttpResponse;',
    '',
    'HttpClient client = HttpClient.newHttpClient();',
    'HttpRequest.Builder builder = HttpRequest.newBuilder()',
    `    .uri(URI.create(${JSON.stringify(finalUrl)}))`,
  ]
  for (const [key, value] of Object.entries(hdr)) {
    lines.push(`    .header(${JSON.stringify(key)}, ${JSON.stringify(value)})`)
  }
  if (hasBody(tab, body)) {
    lines.push(`    .method(${JSON.stringify(tab.method)}, HttpRequest.BodyPublishers.ofString(${JSON.stringify(body)}));`)
  } else {
    lines.push(`    .method(${JSON.stringify(tab.method)}, HttpRequest.BodyPublishers.noBody());`)
  }
  lines.push(
    'HttpRequest request = builder.build();',
    'HttpResponse<String> response = client.send(request, HttpResponse.BodyHandlers.ofString());',
    'System.out.println(response.statusCode());',
    'System.out.println(response.body());',
  )
  return lines.join('\n')
}

export function toGo(tab: ApiTab, finalUrl: string, headers: KvRow[], body?: string) {
  const hdr = headerMap(headers)
  const lines = ['package main', '', 'import (', '    "fmt"', '    "io"', '    "net/http"', '    "strings"', ')', '', 'func main() {']
  if (hasBody(tab, body)) {
    lines.push(`    body := strings.NewReader(${JSON.stringify(body)})`)
    lines.push(`    req, _ := http.NewRequest(${JSON.stringify(tab.method)}, ${JSON.stringify(finalUrl)}, body)`)
  } else {
    lines.push(`    req, _ := http.NewRequest(${JSON.stringify(tab.method)}, ${JSON.stringify(finalUrl)}, nil)`)
  }
  for (const [key, value] of Object.entries(hdr)) {
    lines.push(`    req.Header.Set(${JSON.stringify(key)}, ${JSON.stringify(value)})`)
  }
  lines.push(
    '    resp, err := http.DefaultClient.Do(req)',
    '    if err != nil { panic(err) }',
    '    defer resp.Body.Close()',
    '    data, _ := io.ReadAll(resp.Body)',
    '    fmt.Println(resp.Status)',
    '    fmt.Println(string(data))',
    '}',
  )
  return lines.join('\n')
}

export function toExportMarkdown(tab: ApiTab, finalUrl: string, headers: KvRow[], body?: string) {
  const python = toPython(tab, finalUrl, headers, body)
  const curl = toCurl(tab, finalUrl, headers, body)
  return [
    `# ${tab.method} ${finalUrl}`,
    '',
    '- Header 与 Cookie 沿用当前调试台中的原始值，未做替换。',
    `- 方法：\`${tab.method}\``,
    `- URL：\`${finalUrl}\``,
    '',
    '## Python（requests）',
    '',
    '```python',
    python,
    '```',
    '',
    '## cURL',
    '',
    '```bash',
    curl,
    '```',
    '',
  ].join('\n')
}

export function blankFromPartial(partial: Partial<ApiTab>) {
  return createTab(partial)
}
