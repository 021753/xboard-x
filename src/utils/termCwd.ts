const OSC7 = /\x1b\]7;file:\/\/[^/\x07\x1b]*([^\x07\x1b]*)(?:\x07|\x1b\\)/g
const BRACKET_PROMPT = /\[(?:[^\s@\]]+)@(?:[^\s\]]+)\s+([^\]]+)\]\s*[#$]/g
const COLON_PROMPT = /(?:[^\s@]+)@(?:[^\s:]+):([^\s#$]+)\s*[#$]/g

export function stripAnsi(text: string) {
  return text
    .replace(/\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)/g, '')
    .replace(/\x1b\[[0-9;?]*[A-Za-z]/g, '')
    .replace(/\x1b[()]./g, '')
    .replace(/\r/g, '')
}

function lastMatch(re: RegExp, text: string) {
  let found = ''
  re.lastIndex = 0
  for (const match of text.matchAll(re)) {
    if (match[1]) found = match[1]
  }
  return found
}

export function parseTerminalCwd(raw: string): string {
  if (!raw) return ''
  const osc = lastMatch(OSC7, raw)
  if (osc.startsWith('/')) return osc
  const plain = stripAnsi(raw)
  const tail = plain.slice(-8000)
  const bracket = lastMatch(BRACKET_PROMPT, tail)
  if (bracket) return bracket.trim()
  const colon = lastMatch(COLON_PROMPT, tail)
  if (colon) return colon.trim()
  return ''
}

export function normalizeRemotePath(path: string) {
  const trimmed = path.trim()
  if (!trimmed) return ''
  if (trimmed === '/') return '/'
  return trimmed.replace(/\/{2,}/g, '/').replace(/\/+$/, '') || '/'
}
