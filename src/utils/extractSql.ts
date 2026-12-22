import { parseAiChartSpec, parseMermaidPie, type AiChartSpec } from '@/utils/aiChartSpec'

export function extractCurlBlocks(markdown: string): string[] {
  const blocks: string[] = []
  const re = /```([a-zA-Z0-9_-]*)[^\n]*\n([\s\S]*?)```/g
  let match: RegExpExecArray | null
  while ((match = re.exec(markdown))) {
    const lang = (match[1] || '').toLowerCase()
    const body = match[2].trim()
    if (!body) continue
    if (lang === 'curl' || lang === 'http' || lang === 'bash' || lang === 'sh' || lang === 'shell' || !lang) {
      if (body.startsWith('curl') || /^(GET|POST|PUT|PATCH|DELETE|HEAD|OPTIONS)\s+\S+/i.test(body) || lang === 'curl' || lang === 'http') {
        blocks.push(body)
      }
    }
  }
  if (!blocks.length) {
    const trimmed = markdown.trim()
    if (trimmed.startsWith('curl ') || trimmed.startsWith('curl\n')) blocks.push(trimmed)
  }
  return blocks
}

export function extractShellBlocks(markdown: string): string[] {
  const blocks: string[] = []
  const re = /```([a-zA-Z0-9_-]*)[^\n]*\n([\s\S]*?)```/g
  let match: RegExpExecArray | null
  while ((match = re.exec(markdown))) {
    const lang = (match[1] || '').toLowerCase()
    const body = match[2].trim()
    if (!body) continue
    if (lang === 'sql' || lang === 'mysql' || lang === 'json' || lang === 'chart-json') continue
    if (
      !lang ||
      lang === 'bash' ||
      lang === 'sh' ||
      lang === 'shell' ||
      lang === 'zsh' ||
      lang === 'console' ||
      lang === 'text'
    ) {
      blocks.push(body)
    }
  }
  return blocks
}

export function extractSqlBlocks(markdown: string): string[] {
  const blocks: string[] = []
  const re = /```(sql|mysql|postgresql|postgres|mongodb|mongo|javascript|js|json)?[^\n]*\n([\s\S]*?)```/gi
  let match: RegExpExecArray | null
  while ((match = re.exec(markdown))) {
    const lang = (match[1] || '').toLowerCase()
    const body = match[2].trim()
    if (!body) continue
    if (lang === 'json' && !body.startsWith('{')) continue
    blocks.push(body)
  }
  if (!blocks.length) {
    const trimmed = markdown.trim()
    if (
      /^\s*(select|insert|update|delete|with|create|alter|drop|show|describe|desc|explain|replace|truncate|call|delimiter|db\.)/i.test(
        trimmed,
      )
    ) {
      blocks.push(trimmed)
    }
  }
  return blocks
}

const SQL_HEAD =
  /^(with|select|insert|update|delete|create|alter|drop|show|describe|desc|explain|replace|truncate|call|use|set|begin|start|commit|rollback|do|handler|load|grant|revoke|analyze|optimize|repair|check|flush|kill|help|delimiter|pragma|vacuum|attach|detach)\b/i

export function looksLikeSql(text: string): boolean {
  const t = text
    .trim()
    .replace(/^\/\*[\s\S]*?\*\//, '')
    .replace(/^(?:\s*--[^\n]*\n)+/, '')
    .trim()
  if (!t) return false
  if (SQL_HEAD.test(t) || /^\(\s*(select|with)\b/i.test(t)) return true
  if (/^db\s*\./i.test(t) || (t.startsWith('{') && t.endsWith('}'))) return true
  if (t.includes(';') && SQL_HEAD.test(t.split(';').map((s) => s.trim()).find(Boolean) || '')) return true
  return false
}

export function isWriteSql(sql: string): boolean {
  return /^\s*(insert|update|delete|drop|alter|truncate|create|replace|grant|revoke|rename|call|delimiter)\b/i.test(
    sql.replace(/^\s*\/\*[\s\S]*?\*\/\s*/g, ''),
  )
}

export type ContentSegment =
  | { type: 'text'; text: string }
  | { type: 'sql'; sql: string }
  | { type: 'md'; markdown: string }
  | { type: 'chart'; spec: AiChartSpec; raw: string }

function isPieStart(line: string) {
  return /^pie(\s+showData)?\b/i.test(line.trim())
}

function isPieLine(line: string) {
  const t = line.trim()
  return (
    isPieStart(t) ||
    /^title\s+/i.test(t) ||
    /^"[^"]+"\s*[:：]\s*[\d.]+/.test(t)
  )
}

function splitMermaidInText(text: string): ContentSegment[] {
  const src = text.replace(/\r\n/g, '\n').replace(/\r/g, '\n')
  const lines = src.split('\n')
  const out: ContentSegment[] = []
  const buf: string[] = []
  const flush = () => {
    const chunk = buf.join('\n')
    buf.length = 0
    if (chunk.trim()) out.push({ type: 'text', text: chunk })
  }
  for (let i = 0; i < lines.length; i += 1) {
    const headingThenPie =
      /^#{1,6}\s+/.test(lines[i].trim()) && i + 1 < lines.length && isPieStart(lines[i + 1])
    if (!isPieStart(lines[i]) && !headingThenPie) {
      buf.push(lines[i])
      continue
    }
    flush()
    if (headingThenPie) {
      out.push({ type: 'text', text: lines[i].trim() })
      i += 1
    }
    const body: string[] = []
    while (i < lines.length && isPieLine(lines[i])) {
      body.push(lines[i])
      i += 1
    }
    i -= 1
    const raw = body.join('\n')
    const spec = parseMermaidPie(raw)
    if (spec) out.push({ type: 'chart', spec, raw })
    else out.push({ type: 'text', text: raw })
  }
  flush()
  return out.length ? out : [{ type: 'text', text: src }]
}

export function parseAssistantSegments(content: string): ContentSegment[] {
  const src = content.replace(/\r\n/g, '\n').replace(/\r/g, '\n')
  const segs: ContentSegment[] = []
  const re = /```([a-zA-Z0-9_-]*)[^\n]*\n([\s\S]*?)```/g
  let last = 0
  let match: RegExpExecArray | null
  while ((match = re.exec(src))) {
    if (match.index > last) {
      const text = src.slice(last, match.index)
      if (text.trim()) segs.push(...splitMermaidInText(text))
    }
    const lang = (match[1] || '').toLowerCase()
    const body = match[2].trim()
    const mermaidSpec = lang === 'mermaid' || isPieStart(body) ? parseMermaidPie(body) : null
    if (lang === 'chart-json' || lang === 'json') {
      const spec = parseAiChartSpec(body)
      if (spec) segs.push({ type: 'chart', spec, raw: body })
      else segs.push({ type: 'text', text: match[0] })
    } else if (mermaidSpec) {
      segs.push({ type: 'chart', spec: mermaidSpec, raw: body })
    } else if (lang === 'markdown' || lang === 'md') {
      if (body) segs.push({ type: 'md', markdown: body })
    } else if (
      !lang ||
      lang === 'sql' ||
      lang === 'mysql' ||
      lang === 'bash' ||
      lang === 'sh' ||
      lang === 'shell' ||
      lang === 'zsh' ||
      lang === 'curl' ||
      lang === 'http'
    ) {
      if (body) segs.push({ type: 'sql', sql: body })
    } else if (body) {
      segs.push({ type: 'text', text: `\`\`\`${lang}\n${body}\n\`\`\`` })
    }
    last = match.index + match[0].length
  }
  if (last < src.length) {
    const text = src.slice(last)
    if (text.trim()) segs.push(...splitMermaidInText(text))
  }
  return segs
}
