export type MdPart =
  | { type: 'text'; text: string }
  | { type: 'strong'; text: string }
  | { type: 'em'; text: string }
  | { type: 'code'; text: string }
  | { type: 'link'; text: string; href: string }

export type MdBlock =
  | { type: 'p'; parts: MdPart[] }
  | { type: 'h'; level: 1 | 2 | 3; parts: MdPart[] }
  | { type: 'list'; items: MdPart[][] }
  | { type: 'ol'; items: MdPart[][] }
  | { type: 'table'; headers: MdPart[][]; rows: MdPart[][][] }
  | { type: 'code'; lang: string; text: string }

function normalize(src: string) {
  return src
    .replace(/\r\n/g, '\n')
    .replace(/\uFF0A/g, '*')
    .replace(/([：:。；;])\s*-\s+/g, '$1\n- ')
    .replace(/([^\n])\s+-\s+(?=\S)/g, '$1\n- ')
}

export function parseInline(text: string): MdPart[] {
  const parts: MdPart[] = []
  const re =
    /\[([^\]]+)\]\((https?:\/\/[^)\s]+)\)|`([^`]+)`|\*\*(.+?)\*\*|__(.+?)__|\*(.+?)\*|_(.+?)_|(https?:\/\/[^\s<>\]），。；、]+)/g
  let last = 0
  let match: RegExpExecArray | null
  while ((match = re.exec(text))) {
    if (match.index > last) parts.push({ type: 'text', text: text.slice(last, match.index) })
    if (match[1] != null && match[2] != null) {
      parts.push({ type: 'link', text: match[1], href: match[2] })
    } else if (match[3] != null) {
      parts.push({ type: 'code', text: match[3] })
    } else if (match[4] != null || match[5] != null) {
      parts.push({ type: 'strong', text: match[4] ?? match[5] ?? '' })
    } else if (match[6] != null || match[7] != null) {
      parts.push({ type: 'em', text: match[6] ?? match[7] ?? '' })
    } else if (match[8] != null) {
      const href = match[8].replace(/[.,;:]+$/, '')
      parts.push({ type: 'link', text: href, href })
    }
    last = match.index + match[0].length
  }
  if (last < text.length) parts.push({ type: 'text', text: text.slice(last) })
  return parts.length ? parts : [{ type: 'text', text }]
}

function splitCells(line: string) {
  return line
    .trim()
    .replace(/^\|/, '')
    .replace(/\|$/, '')
    .split('|')
    .map((c) => parseInline(c.trim()))
}

function isTableSep(line: string) {
  return /^\s*\|?[\s:|-]+\|[\s:|-]*\|?\s*$/.test(line) && /-/.test(line)
}

function isTableRow(line: string) {
  const t = line.trim()
  return t.startsWith('|') && t.includes('|', 1)
}

function isFence(line: string) {
  return /^\s*```/.test(line)
}

function isHeading(line: string) {
  return /^#{1,3}\s+/.test(line)
}

function isBullet(line: string) {
  return /^\s*[-*]\s+/.test(line)
}

function isOrdered(line: string) {
  return /^\s*\d+\.\s+/.test(line)
}

function isHardBreak(line: string) {
  return isHeading(line) || isFence(line) || isBullet(line) || isOrdered(line)
}

function readListItem(lines: string[], start: number, marker: RegExp) {
  const chunks = [lines[start].replace(marker, '')]
  let i = start + 1
  while (i < lines.length) {
    const line = lines[i]
    if (marker.test(line) || isHeading(line) || isFence(line) || isBullet(line) || isOrdered(line)) break
    if (isTableRow(line) && i + 1 < lines.length && isTableSep(lines[i + 1])) break
    if (!line.trim()) {
      const next = lines[i + 1]
      if (next == null || marker.test(next) || isHardBreak(next)) break
      chunks.push('')
      i += 1
      continue
    }
    chunks.push(line)
    i += 1
  }
  return { parts: parseInline(chunks.join('\n').trim()), next: i }
}

export function parseAiMarkdown(src: string): MdBlock[] {
  const lines = normalize(src).split('\n')
  const blocks: MdBlock[] = []
  let i = 0
  while (i < lines.length) {
    if (!lines[i].trim()) {
      i += 1
      continue
    }
    if (isFence(lines[i])) {
      const lang = lines[i].trim().replace(/^```/, '').trim().split(/\s+/)[0] || ''
      i += 1
      const body: string[] = []
      while (i < lines.length && !isFence(lines[i])) {
        body.push(lines[i])
        i += 1
      }
      if (i < lines.length) i += 1
      blocks.push({ type: 'code', lang, text: body.join('\n').replace(/\n+$/, '') })
      continue
    }
    if (isTableRow(lines[i]) && i + 1 < lines.length && isTableSep(lines[i + 1])) {
      const headers = splitCells(lines[i])
      i += 2
      const rows: MdPart[][][] = []
      while (i < lines.length && isTableRow(lines[i]) && !isTableSep(lines[i])) {
        rows.push(splitCells(lines[i]))
        i += 1
      }
      blocks.push({ type: 'table', headers, rows })
      continue
    }
    const heading = lines[i].match(/^(#{1,3})\s+(.+)$/)
    if (heading) {
      blocks.push({
        type: 'h',
        level: heading[1].length as 1 | 2 | 3,
        parts: parseInline(heading[2]),
      })
      i += 1
      continue
    }
    if (isBullet(lines[i])) {
      const items: MdPart[][] = []
      while (i < lines.length && isBullet(lines[i])) {
        const item = readListItem(lines, i, /^\s*[-*]\s+/)
        items.push(item.parts)
        i = item.next
      }
      blocks.push({ type: 'list', items })
      continue
    }
    if (isOrdered(lines[i])) {
      const items: MdPart[][] = []
      while (i < lines.length && isOrdered(lines[i])) {
        const item = readListItem(lines, i, /^\s*\d+\.\s+/)
        items.push(item.parts)
        i = item.next
      }
      blocks.push({ type: 'ol', items })
      continue
    }
    const para: string[] = []
    while (
      i < lines.length &&
      lines[i].trim() &&
      !isFence(lines[i]) &&
      !isTableRow(lines[i]) &&
      !isHeading(lines[i]) &&
      !isBullet(lines[i]) &&
      !isOrdered(lines[i])
    ) {
      para.push(lines[i])
      i += 1
    }
    blocks.push({ type: 'p', parts: parseInline(para.join('\n')) })
  }
  return blocks
}
