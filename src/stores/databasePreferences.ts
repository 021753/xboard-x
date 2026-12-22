import { reactive, watch } from 'vue'

const defaults = {
  fontSize: 13,
  lineNumbers: false,
  wrap: true,
  completion: true,
  highlightLine: false,
  columnTypes: true,
  indent: 2,
  keywordCase: 'upper' as 'upper' | 'lower' | 'preserve',
}

const key = 'xb-database-preferences'
const fontKey = 'xb-sql-editor-font-size'
function loadPreferences() {
  const prefs = { ...defaults }
  try {
    const size = Number(localStorage.getItem(fontKey))
    if (Number.isInteger(size) && size >= 10 && size <= 32) prefs.fontSize = size
    const raw = JSON.parse(localStorage.getItem(key) || '{}')
    for (const k of ['lineNumbers', 'wrap', 'completion', 'highlightLine', 'columnTypes'] as const) {
      if (typeof raw?.[k] === 'boolean') prefs[k] = raw[k]
    }
    if ([2, 4].includes(raw?.indent)) prefs.indent = raw.indent
    if (['upper', 'lower', 'preserve'].includes(raw?.keywordCase)) prefs.keywordCase = raw.keywordCase
  } catch { /* 无法读取偏好时使用默认值 */ }
  return prefs
}

export const dbPrefs = reactive(loadPreferences())
watch(dbPrefs, ({ fontSize, ...options }) => {
  try {
    localStorage.setItem(fontKey, String(fontSize))
    localStorage.setItem(key, JSON.stringify(options))
  } catch { /* 存储不可用时仍保留本次会话的设置 */ }
})
