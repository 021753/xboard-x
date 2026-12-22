export interface DiffLine {
  type: 'same' | 'add' | 'del'
  text: string
}

export interface CurlRequest {
  method: string
  url: string
  headers: Record<string, string>
  data: string
  cookie: string
}

export function prettyJson(input: string, indent = 2, sort = false) {
  const value = JSON.parse(looseUnescape(input))
  return JSON.stringify(sort ? sortValue(value) : value, null, indent)
}

export function compactJson(input: string) {
  return JSON.stringify(JSON.parse(looseUnescape(input)))
}

export function looseUnescape(input: string) {
  const text = input.trim()
  if (!text) return text
  try {
    const parsed = JSON.parse(text)
    if (typeof parsed === 'string') return parsed
    return text
  } catch {
    return text
      .replace(/\\r\\n/g, '\n')
      .replace(/\\n/g, '\n')
      .replace(/\\t/g, '\t')
      .replace(/\\"/g, '"')
      .replace(/\\\\/g, '\\')
  }
}

function sortValue(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(sortValue)
  if (value && typeof value === 'object') {
    return Object.keys(value as Record<string, unknown>)
      .sort()
      .reduce<Record<string, unknown>>((acc, key) => {
        acc[key] = sortValue((value as Record<string, unknown>)[key])
        return acc
      }, {})
  }
  return value
}

export function formatHeaders(input: string) {
  const headers: Record<string, string> = {}
  for (const line of input.split(/\r?\n/)) {
    const trimmed = line.trim()
    if (!trimmed || trimmed.startsWith('#')) continue
    const index = trimmed.indexOf(':')
    if (index <= 0) continue
    headers[trimmed.slice(0, index).trim()] = trimmed.slice(index + 1).trim()
  }
  if (!Object.keys(headers).length) throw new Error('没有识别到 Header，请按 Key: Value 每行一条')
  return JSON.stringify(headers, null, 4)
}

export function formatCookies(input: string) {
  const cookies: Record<string, string> = {}
  for (const part of input.split(/[;\n]/)) {
    const trimmed = part.trim()
    if (!trimmed) continue
    const index = trimmed.indexOf('=')
    if (index <= 0) continue
    const key = decodeSafe(trimmed.slice(0, index).trim())
    cookies[key] = decodeSafe(trimmed.slice(index + 1).trim())
  }
  if (!Object.keys(cookies).length) throw new Error('没有识别到 Cookie')
  return JSON.stringify(cookies, null, 4)
}

export function formatDict(input: string) {
  const normalized = input
    .trim()
    .replace(/\bTrue\b/g, 'true')
    .replace(/\bFalse\b/g, 'false')
    .replace(/\bNone\b/g, 'null')
    .replace(/'([^'\\]*(?:\\.[^'\\]*)*)'/g, (_, inner: string) => JSON.stringify(inner.replace(/\\'/g, "'")))
  return JSON.stringify(JSON.parse(normalized), null, 4)
}

export function formatJs(source: string) {
  return beautifyBlocks(source)
}

export function formatHtml(source: string) {
  const tokens = source.replace(/>\s+</g, '><').split(/(<[^>]+>)/).filter((item) => item.trim())
  let depth = 0
  const lines: string[] = []
  const voidTag = /^<(br|img|meta|link|hr|input|source|area|base|col|embed|wbr)\b/i
  for (const token of tokens) {
    if (token.startsWith('</')) {
      depth = Math.max(0, depth - 1)
      lines.push(`${'  '.repeat(depth)}${token}`)
    } else if (token.startsWith('<') && !token.startsWith('<!') && !token.endsWith('/>') && !voidTag.test(token)) {
      lines.push(`${'  '.repeat(depth)}${token}`)
      depth += 1
    } else {
      lines.push(`${'  '.repeat(depth)}${token.trim()}`)
    }
  }
  return lines.join('\n')
}

function beautifyBlocks(source: string) {
  let out = ''
  let indent = 0
  let quote: string | null = null
  const pad = () => '  '.repeat(Math.max(0, indent))
  for (let i = 0; i < source.length; i += 1) {
    const char = source[i]
    if (quote) {
      out += char
      if (char === '\\') {
        out += source[i + 1] || ''
        i += 1
        continue
      }
      if (char === quote) quote = null
      continue
    }
    if (char === '"' || char === "'" || char === '`') {
      quote = char
      out += char
      continue
    }
    if (char === '{') {
      out += '{\n'
      indent += 1
      out += pad()
      continue
    }
    if (char === '}') {
      indent = Math.max(0, indent - 1)
      out = out.replace(/[ \t]+$/, '')
      out += `\n${pad()}}`
      continue
    }
    if (char === ';') {
      out += `;\n${pad()}`
      continue
    }
    if (char === '\n' || char === '\r') continue
    out += char
  }
  return out.replace(/[ \t]+\n/g, '\n').replace(/\n{3,}/g, '\n\n').trim()
}

export function parseCurl(input: string): CurlRequest {
  const tokens = tokenize(input.replace(/\\\r?\n/g, ' '))
  let method = 'GET'
  let url = ''
  const headers: Record<string, string> = {}
  let data = ''
  let cookie = ''
  for (let i = 0; i < tokens.length; i += 1) {
    const token = tokens[i]
    if (token === 'curl') continue
    if (token === '-X' || token === '--request') {
      method = (tokens[++i] || 'GET').toUpperCase()
      continue
    }
    if (token === '-H' || token === '--header') {
      const header = tokens[++i] || ''
      const index = header.indexOf(':')
      if (index > 0) headers[header.slice(0, index).trim()] = header.slice(index + 1).trim()
      continue
    }
    if (token === '-b' || token === '--cookie') {
      cookie = tokens[++i] || ''
      continue
    }
    if (['-d', '--data', '--data-raw', '--data-binary', '--data-urlencode'].includes(token)) {
      data = tokens[++i] || ''
      if (method === 'GET') method = 'POST'
      continue
    }
    if (!token.startsWith('-') && /https?:\/\//.test(token)) url = token
  }
  if (!url) throw new Error('没有找到 URL')
  return { method, url, headers, data, cookie }
}

function tokenize(input: string) {
  const tokens: string[] = []
  let current = ''
  let quote: string | null = null
  for (let i = 0; i < input.length; i += 1) {
    const char = input[i]
    if (quote) {
      if (char === '\\' && quote !== "'") {
        current += input[i + 1] || ''
        i += 1
        continue
      }
      if (char === quote) {
        quote = null
        continue
      }
      current += char
      continue
    }
    if (char === "'" || char === '"') {
      quote = char
      continue
    }
    if (/\s/.test(char)) {
      if (current) tokens.push(current)
      current = ''
      continue
    }
    current += char
  }
  if (current) tokens.push(current)
  return tokens
}

function py(value: string) {
  return JSON.stringify(value)
}

function pyMap(map: Record<string, string>) {
  const lines = Object.entries(map).map(([key, value]) => `    ${py(key)}: ${py(value)},`)
  return `{\n${lines.join('\n')}\n}`
}

export function curlToRequests(input: string) {
  const req = parseCurl(input)
  const cookies = req.cookie ? formatCookies(req.cookie) : ''
  const lines = ['import requests', '']
  if (Object.keys(req.headers).length) lines.push(`headers = ${pyMap(req.headers)}`, '')
  if (cookies) lines.push(`cookies = ${cookies}`, '')
  const call = [`    ${py(req.url)}`]
  if (Object.keys(req.headers).length) call.push('    headers=headers')
  if (cookies) call.push('    cookies=cookies')
  if (req.data) call.push(`    data=${py(req.data)}`)
  lines.push(`response = requests.${req.method.toLowerCase()}(`, `${call.join(',\n')}`, ')', 'print(response.text)')
  return lines.join('\n')
}

export function curlToFeapder(input: string) {
  const req = parseCurl(input)
  const cookies = req.cookie ? JSON.parse(formatCookies(req.cookie)) as Record<string, string> : null
  const fields = [`    ${py(req.url)}`, `    method=${py(req.method)}`]
  if (Object.keys(req.headers).length) fields.push(`    headers=${pyMap(req.headers)}`)
  if (cookies) fields.push(`    cookies=${pyMap(cookies)}`)
  if (req.data) fields.push(`    data=${py(req.data)}`)
  return ['import feapder', '', 'request = feapder.Request(', fields.join(',\n'), ')'].join('\n')
}

export function jsonToSql(input: string, table: string) {
  const data = JSON.parse(looseUnescape(input))
  const rows = Array.isArray(data) ? data : [data]
  if (!rows.length || rows.some((row) => !row || typeof row !== 'object' || Array.isArray(row))) {
    throw new Error('请输入 JSON 对象，或对象数组')
  }
  const name = (table.trim() || 'data_table').replace(/[^\w]/g, '') || 'data_table'
  const keys = [...new Set(rows.flatMap((row) => Object.keys(row as Record<string, unknown>)))]
  const sqlValue = (value: unknown) => {
    if (value == null) return 'NULL'
    if (typeof value === 'number' && Number.isFinite(value)) return String(value)
    if (typeof value === 'boolean') return value ? '1' : '0'
    const text = typeof value === 'object' ? JSON.stringify(value) : String(value)
    return `'${text.replace(/'/g, "''")}'`
  }
  return rows
    .map((row) => {
      const record = row as Record<string, unknown>
      return `INSERT INTO \`${name}\` (${keys.map((key) => `\`${key}\``).join(', ')}) VALUES (${keys.map((key) => sqlValue(record[key])).join(', ')});`
    })
    .join('\n')
}

export function parseUrlParams(input: string) {
  const raw = input.trim()
  const url = raw.includes('://') ? new URL(raw) : new URL(`https://local.invalid/?${raw.replace(/^\?/, '')}`)
  const params = [...url.searchParams.entries()].map(([key, value]) => ({ key, value }))
  if (!params.length) throw new Error('没有查询参数')
  return {
    json: JSON.stringify(Object.fromEntries(params.map((item) => [item.key, item.value])), null, 2),
    params,
  }
}

export function encodeUrl(input: string) {
  return encodeURIComponent(input)
}

export function decodeUrl(input: string) {
  return decodeURIComponent(input.replace(/\+/g, ' '))
}

export function diffLines(left: string, right: string): DiffLine[] {
  const a = left.replace(/\r\n/g, '\n').split('\n')
  const b = right.replace(/\r\n/g, '\n').split('\n')
  if (a.length * b.length > 250000) throw new Error('文本太长，请控制在几百行以内')
  const dp = Array.from({ length: a.length + 1 }, () => new Uint16Array(b.length + 1))
  for (let i = a.length - 1; i >= 0; i -= 1) {
    for (let j = b.length - 1; j >= 0; j -= 1) {
      dp[i][j] = a[i] === b[j] ? dp[i + 1][j + 1] + 1 : Math.max(dp[i + 1][j], dp[i][j + 1])
    }
  }
  const out: DiffLine[] = []
  let i = 0
  let j = 0
  while (i < a.length && j < b.length) {
    if (a[i] === b[j]) {
      out.push({ type: 'same', text: a[i] })
      i += 1
      j += 1
    } else if (dp[i + 1][j] >= dp[i][j + 1]) {
      out.push({ type: 'del', text: a[i] })
      i += 1
    } else {
      out.push({ type: 'add', text: b[j] })
      j += 1
    }
  }
  while (i < a.length) out.push({ type: 'del', text: a[i++] })
  while (j < b.length) out.push({ type: 'add', text: b[j++] })
  return out
}

export function diffJson(left: string, right: string) {
  const a = JSON.stringify(sortValue(JSON.parse(looseUnescape(left))), null, 2)
  const b = JSON.stringify(sortValue(JSON.parse(looseUnescape(right))), null, 2)
  return diffLines(a, b)
}

export function setDiff(left: string, right: string) {
  const split = (text: string) => text.split(/\r?\n/).map((item) => item.trim()).filter(Boolean)
  const a = split(left)
  const b = new Set(split(right))
  const aSet = new Set(a)
  return {
    onlyLeft: a.filter((item) => !b.has(item)),
    onlyRight: [...b].filter((item) => !aSet.has(item)),
    both: a.filter((item) => b.has(item)),
  }
}

export function decodeText(input: string) {
  const results: { label: string; value: string }[] = []
  const push = (label: string, value: string) => {
    if (value && value !== input) results.push({ label, value })
  }
  try {
    push('URL 解码', decodeURIComponent(input.replace(/\+/g, ' ')))
  } catch {
    /* ignore */
  }
  const unicode = input.replace(/\\u([0-9a-fA-F]{4})/g, (_, hex: string) => String.fromCharCode(parseInt(hex, 16)))
  push('Unicode', unicode)
  const hex = input.replace(/\\x([0-9a-fA-F]{2})/g, (_, hexValue: string) => String.fromCharCode(parseInt(hexValue, 16)))
  push('Hex 转义', hex)
  push('HTML 实体', decodeHtml(input))
  try {
    const clean = input.trim().replace(/^data:[^,]*,/, '')
    if (/^[A-Za-z0-9+/=\s]+$/.test(clean) && clean.replace(/\s/g, '').length % 4 === 0 && clean.replace(/\s/g, '').length >= 8) {
      push('Base64', decodeBase64(clean))
    }
  } catch {
    /* ignore */
  }
  if (!results.length) throw new Error('没有识别出需要解码的内容')
  return results
}

function decodeHtml(input: string) {
  return input
    .replace(/&nbsp;/g, ' ')
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&quot;/g, '"')
    .replace(/&#39;/g, "'")
    .replace(/&amp;/g, '&')
    .replace(/&#(\d+);/g, (_, num: string) => String.fromCodePoint(Number(num)))
    .replace(/&#x([0-9a-fA-F]+);/g, (_, hex: string) => String.fromCodePoint(parseInt(hex, 16)))
}

export function matchRegex(pattern: string, flags: string, text: string) {
  const safeFlags = flags.replace(/[^gimsuy]/g, '')
  const regexp = new RegExp(pattern, safeFlags.includes('g') ? safeFlags : `${safeFlags}g`)
  const matches: { index: number; text: string; groups: string[] }[] = []
  let found = regexp.exec(text)
  let guard = 0
  while (found && guard < 300) {
    matches.push({ index: found.index, text: found[0], groups: found.slice(1) })
    if (found[0] === '') regexp.lastIndex += 1
    found = regexp.exec(text)
    guard += 1
  }
  return matches
}

export function convertTime(input: string) {
  const text = input.trim()
  if (!text) throw new Error('请输入时间戳或时间')
  const date = /^\d{10,13}$/.test(text)
    ? new Date(text.length <= 10 ? Number(text) * 1000 : Number(text))
    : new Date(text)
  if (Number.isNaN(date.getTime())) throw new Error('无法识别这个时间')
  const pad = (value: number) => String(value).padStart(2, '0')
  const local = `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`
  return [
    { label: '毫秒时间戳', value: String(date.getTime()) },
    { label: '秒时间戳', value: String(Math.floor(date.getTime() / 1000)) },
    { label: '本地时间', value: local },
    { label: 'UTC', value: date.toISOString() },
  ]
}

export function md5(input: string) {
  const bytes = new TextEncoder().encode(input)
  const words = new Uint32Array(16)
  let a = 0x67452301
  let b = 0xefcdab89
  let c = 0x98badcfe
  let d = 0x10325476
  const bitLen = bytes.length * 8
  const padded = new Uint8Array(((bytes.length + 9 + 63) & ~63))
  padded.set(bytes)
  padded[bytes.length] = 0x80
  new DataView(padded.buffer).setUint32(padded.length - 8, bitLen, true)
  const rot = (value: number, shift: number) => (value << shift) | (value >>> (32 - shift))
  const f = [
    (x: number, y: number, z: number) => (x & y) | (~x & z),
    (x: number, y: number, z: number) => (x & z) | (y & ~z),
    (x: number, y: number, z: number) => x ^ y ^ z,
    (x: number, y: number, z: number) => y ^ (x | ~z),
  ]
  const s = [
    [7, 12, 17, 22],
    [5, 9, 14, 20],
    [4, 11, 16, 23],
    [6, 10, 15, 21],
  ]
  const k = Array.from({ length: 64 }, (_, i) => Math.floor(Math.abs(Math.sin(i + 1)) * 0x100000000))
  for (let offset = 0; offset < padded.length; offset += 64) {
    const view = new DataView(padded.buffer, offset, 64)
    for (let i = 0; i < 16; i += 1) words[i] = view.getUint32(i * 4, true)
    let aa = a
    let bb = b
    let cc = c
    let dd = d
    for (let i = 0; i < 64; i += 1) {
      const round = Math.floor(i / 16)
      const g = round === 0 ? i : round === 1 ? (5 * i + 1) % 16 : round === 2 ? (3 * i + 5) % 16 : (7 * i) % 16
      const next = (aa + f[round](bb, cc, dd) + words[g] + k[i]) >>> 0
      aa = dd
      dd = cc
      cc = bb
      bb = (bb + rot(next, s[round][i % 4])) >>> 0
    }
    a = (a + aa) >>> 0
    b = (b + bb) >>> 0
    c = (c + cc) >>> 0
    d = (d + dd) >>> 0
  }
  return [a, b, c, d].map((value) => [value & 255, (value >>> 8) & 255, (value >>> 16) & 255, (value >>> 24) & 255].map((item) => item.toString(16).padStart(2, '0')).join('')).join('')
}

export async function sha(input: string, algorithm: 'SHA-1' | 'SHA-256' | 'SHA-384' | 'SHA-512') {
  const digest = await crypto.subtle.digest(algorithm, new TextEncoder().encode(input))
  return [...new Uint8Array(digest)].map((item) => item.toString(16).padStart(2, '0')).join('')
}

export async function hmacSha256(input: string, key: string) {
  const cryptoKey = await crypto.subtle.importKey('raw', new TextEncoder().encode(key), { name: 'HMAC', hash: 'SHA-256' }, false, ['sign'])
  const sign = await crypto.subtle.sign('HMAC', cryptoKey, new TextEncoder().encode(input))
  return [...new Uint8Array(sign)].map((item) => item.toString(16).padStart(2, '0')).join('')
}

function bytesToB64(bytes: Uint8Array) {
  let text = ''
  bytes.forEach((item) => {
    text += String.fromCharCode(item)
  })
  return btoa(text)
}

function b64ToBytes(input: string) {
  const binary = atob(input)
  return Uint8Array.from(binary, (char) => char.charCodeAt(0))
}

export async function aesEncrypt(input: string, key: string) {
  const secret = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(key || 'xboard'))
  const cryptoKey = await crypto.subtle.importKey('raw', secret, { name: 'AES-CBC' }, false, ['encrypt'])
  const iv = crypto.getRandomValues(new Uint8Array(16))
  const encrypted = await crypto.subtle.encrypt({ name: 'AES-CBC', iv }, cryptoKey, new TextEncoder().encode(input))
  return `${bytesToB64(iv)}:${bytesToB64(new Uint8Array(encrypted))}`
}

export async function aesDecrypt(input: string, key: string) {
  const [ivText, dataText] = input.split(':')
  if (!ivText || !dataText) throw new Error('密文格式应为 向量:内容')
  const secret = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(key || 'xboard'))
  const cryptoKey = await crypto.subtle.importKey('raw', secret, { name: 'AES-CBC' }, false, ['decrypt'])
  const plain = await crypto.subtle.decrypt({ name: 'AES-CBC', iv: b64ToBytes(ivText) }, cryptoKey, b64ToBytes(dataText))
  return new TextDecoder().decode(plain)
}

export function toBase64(input: string) {
  return bytesToB64(new TextEncoder().encode(input))
}

export function fromBase64(input: string) {
  return decodeBase64(input.trim())
}

function decodeBase64(input: string) {
  return new TextDecoder().decode(b64ToBytes(input.replace(/\s/g, '')))
}

export function toHex(input: string) {
  return [...new TextEncoder().encode(input)].map((item) => item.toString(16).padStart(2, '0')).join('')
}

export function fromHex(input: string) {
  const clean = input.replace(/\s|0x/g, '')
  if (!clean || clean.length % 2) throw new Error('Hex 长度需要是偶数')
  const bytes = new Uint8Array(clean.length / 2)
  for (let i = 0; i < clean.length; i += 2) bytes[i / 2] = parseInt(clean.slice(i, i + 2), 16)
  return new TextDecoder().decode(bytes)
}

function decodeSafe(value: string) {
  try {
    return decodeURIComponent(value)
  } catch {
    return value
  }
}
