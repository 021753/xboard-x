<script setup lang="ts">
import { nextTick, onMounted, onUnmounted, ref, toRef, watch } from 'vue'
import { dbPrefs } from '@/stores/databasePreferences'
import { indentUnit } from '@codemirror/language'
import { EditorView, lineNumbers, highlightActiveLine, drawSelection, keymap, placeholder as cmPlaceholder } from '@codemirror/view'
import { EditorState, Compartment, Prec, type Extension } from '@codemirror/state'
import {
  defaultKeymap,
  history,
  historyKeymap,
  indentWithTab,
  redo,
  redoDepth,
  selectAll,
  undo,
  undoDepth,
} from '@codemirror/commands'
import { useMessage } from 'naive-ui'
import { lucideIcon } from '@/components/icons/lucideIcons'
import { sql, MySQL } from '@codemirror/lang-sql'
import {
  autocompletion,
  startCompletion,
  type Completion,
  type CompletionContext,
  type CompletionResult,
} from '@codemirror/autocomplete'
import { oneDark } from '@codemirror/theme-one-dark'
import { defaultHighlightStyle, syntaxHighlighting } from '@codemirror/language'

export type SqlColumnHint = {
  name: string
  type?: string | null
  comment?: string | null
}

const props = defineProps<{
  modelValue: string
  autofocus?: boolean
  schema?: Record<string, SqlColumnHint[]>
  tableComments?: Record<string, string>
  defaultTable?: string
  dark?: boolean
  placeholder?: string
}>()

const emit = defineEmits<{
  'update:modelValue': [value: string]
  execute: []
}>()

const message = useMessage()
const hostRef = ref<HTMLDivElement | null>(null)
const menuRef = ref<HTMLElement | null>(null)
const SQL_FONT_DEFAULT = 13
const SQL_FONT_MIN = 10
const SQL_FONT_MAX = 32
const sharedSqlFontSize = toRef(dbPrefs, 'fontSize')
let editor: EditorView | null = null

const showZoomHint = ref(false)
let zoomHintTimer: ReturnType<typeof setTimeout> | null = null

function setSqlFontSize(nextSize: number) {
  const clamped = Math.max(SQL_FONT_MIN, Math.min(SQL_FONT_MAX, Math.round(nextSize)))
  if (clamped !== sharedSqlFontSize.value) {
    sharedSqlFontSize.value = clamped

  }
  showZoomHint.value = true
  if (zoomHintTimer) clearTimeout(zoomHintTimer)
  zoomHintTimer = setTimeout(() => {
    showZoomHint.value = false
  }, 1200)
}

function handleEditorWheel(e: WheelEvent) {
  if (!e.ctrlKey && !e.metaKey) return
  e.preventDefault()
  e.stopPropagation()
  if (e.deltaY === 0) return
  setSqlFontSize(sharedSqlFontSize.value + (e.deltaY < 0 ? 1 : -1))
}

const ctxMenu = ref({
  show: false,
  x: 0,
  y: 0,
  hasSel: false,
  canUndo: false,
  canRedo: false,
  hasText: false,
  hoverQuote: false,
  flipSubLeft: false,
})

function findCurrentStatementRange(doc: string, pos: number): { from: number; to: number } | null {
  if (!doc.trim()) return null
  const len = doc.length
  const ranges: Array<{ from: number; to: number }> = []
  let start = 0
  let quote: string | null = null
  let lineComment = false
  let blockComment = false

  for (let i = 0; i < len; i++) {
    const ch = doc[i]
    const next = doc[i + 1]
    if (lineComment) {
      if (ch === '\n') lineComment = false
      continue
    }
    if (blockComment) {
      if (ch === '*' && next === '/') {
        blockComment = false
        i++
      }
      continue
    }
    if (quote) {
      if (ch === '\\' && quote !== '`') {
        i++
        continue
      }
      if (ch === quote) {
        if (next === quote) {
          i++
          continue
        }
        quote = null
      }
      continue
    }
    if (ch === '-' && next === '-') {
      lineComment = true
      i++
      continue
    }
    if (ch === '/' && next === '*') {
      blockComment = true
      i++
      continue
    }
    if (ch === '\'' || ch === '"' || ch === '`') {
      quote = ch
      continue
    }
    if (ch === ';') {
      ranges.push({ from: start, to: i + 1 })
      start = i + 1
    }
  }
  if (start < len) ranges.push({ from: start, to: len })

  const trimmedRanges = ranges
    .map((r) => {
      let a = r.from
      let b = r.to
      while (a < b && /\s/.test(doc[a]!)) a++
      while (b > a && /\s/.test(doc[b - 1]!)) b--
      return a < b ? { from: a, to: b } : null
    })
    .filter((r): r is { from: number; to: number } => Boolean(r))

  if (!trimmedRanges.length) return null
  for (const r of trimmedRanges) {
    if (pos >= r.from && pos <= r.to) return r
  }
  // 光标在空白处时，选最近的前一条语句，否则选第一条
  let best = trimmedRanges[0]!
  for (const r of trimmedRanges) {
    if (r.from <= pos) best = r
  }
  return best
}

function openContextMenu(e: MouseEvent) {
  if (!editor) return
  e.preventDefault()
  e.stopPropagation()
  const state = editor.state
  const { from, to } = state.selection.main
  const rawX = e.clientX
  const rawY = e.clientY
  ctxMenu.value = {
    show: true,
    x: Math.max(8, Math.min(rawX, window.innerWidth - 200)),
    y: Math.max(8, Math.min(rawY, window.innerHeight - 320)),
    hasSel: to > from,
    canUndo: undoDepth(state) > 0,
    canRedo: redoDepth(state) > 0,
    hasText: state.doc.toString().trim().length > 0,
    hoverQuote: false,
    flipSubLeft: rawX > window.innerWidth - 360,
  }
  void nextTick(() => {
    const el = menuRef.value
    if (!el) return
    const pad = 8
    const w = el.offsetWidth || 180
    const h = el.offsetHeight || 280
    ctxMenu.value.x = Math.max(pad, Math.min(rawX, window.innerWidth - w - pad))
    ctxMenu.value.y = Math.max(pad, Math.min(rawY, window.innerHeight - h - pad))
    ctxMenu.value.flipSubLeft = ctxMenu.value.x + w + 170 > window.innerWidth
  })
}

function closeContextMenu() {
  ctxMenu.value.show = false
  ctxMenu.value.hoverQuote = false
}

function selectCurrentStatement(): boolean {
  if (!editor) return false
  const doc = editor.state.doc.toString()
  const range = findCurrentStatementRange(doc, editor.state.selection.main.head)
  if (!range) return false
  editor.dispatch({
    selection: { anchor: range.from, head: range.to },
    scrollIntoView: true,
  })
  editor.focus()
  return true
}

function runCurrentStatement() {
  closeContextMenu()
  if (!editor) return
  const { from, to } = editor.state.selection.main
  if (from === to) {
    selectCurrentStatement()
  }
  emit('execute')
}

function createSnippet() {
  closeContextMenu()
  const text = selectedText().trim()
  if (!text) return
  try {
    const key = 'xb-sql-snippets'
    const list = JSON.parse(localStorage.getItem(key) || '[]') as Array<{ id: string; sql: string; createdAt: number }>
    list.unshift({ id: crypto.randomUUID(), sql: text, createdAt: Date.now() })
    localStorage.setItem(key, JSON.stringify(list.slice(0, 50)))
    void navigator.clipboard.writeText(text)
    message.success('已保存为 SQL 片段并复制到剪贴板', { duration: 1800 })
  } catch {
    message.error('保存片段失败')
  }
}

function doUndo() {
  closeContextMenu()
  if (!editor) return
  undo(editor)
  editor.focus()
}

function doRedo() {
  closeContextMenu()
  if (!editor) return
  redo(editor)
  editor.focus()
}

async function doCut() {
  closeContextMenu()
  if (!editor) return
  const { from, to } = editor.state.selection.main
  if (from === to) return
  const text = editor.state.sliceDoc(from, to)
  try {
    await navigator.clipboard.writeText(text)
  } catch {
    /* ignore */
  }
  editor.dispatch({ changes: { from, to, insert: '' } })
  editor.focus()
}

async function doCopy() {
  closeContextMenu()
  const text = selectedText()
  if (!text) return
  try {
    await navigator.clipboard.writeText(text)
    message.success('已复制', { duration: 1200 })
  } catch {
    message.error('复制失败')
  }
}

async function doCopyQuoted(style: 'single' | 'double' | 'backtick' | 'string-concat' | 'json') {
  closeContextMenu()
  if (!editor) return
  let text = selectedText()
  if (!text) {
    const doc = editor.state.doc.toString()
    const range = findCurrentStatementRange(doc, editor.state.selection.main.head)
    text = range ? doc.slice(range.from, range.to) : doc.trim()
  }
  if (!text) return
  let out = text
  if (style === 'single') {
    out = `'${text.replace(/'/g, "''")}'`
  } else if (style === 'double') {
    out = `"${text.replace(/\\/g, '\\\\').replace(/"/g, '\\"')}"`
  } else if (style === 'backtick') {
    out = `\`${text.replace(/`/g, '``')}\``
  } else if (style === 'string-concat') {
    const lines = text.replace(/\r\n/g, '\n').split('\n')
    out = lines
      .map((line, i) => `"${line.replace(/\\/g, '\\\\').replace(/"/g, '\\"')}${i < lines.length - 1 ? ' ' : ''}"`)
      .join(' +\n')
  } else if (style === 'json') {
    out = JSON.stringify(text)
  }
  try {
    await navigator.clipboard.writeText(out)
    message.success('已含引号复制', { duration: 1400 })
  } catch {
    message.error('复制失败')
  }
}

async function doPaste() {
  closeContextMenu()
  if (!editor) return
  try {
    const text = await navigator.clipboard.readText()
    if (!text) return
    const { from, to } = editor.state.selection.main
    editor.dispatch({
      changes: { from, to, insert: text },
      selection: { anchor: from + text.length },
    })
    editor.focus()
  } catch {
    message.warning('请使用 Ctrl+V 粘贴')
  }
}

function doSelectCurrent() {
  closeContextMenu()
  selectCurrentStatement()
}

function doSelectAll() {
  closeContextMenu()
  if (!editor) return
  selectAll(editor)
  editor.focus()
}

const ctxIcons = {
  run: { render: () => lucideIcon('play', undefined, 12) },
  snippet: { render: () => lucideIcon('file-plus-2', undefined, 12) },
  undo: { render: () => lucideIcon('undo-2', undefined, 12) },
  redo: { render: () => lucideIcon('redo-2', undefined, 12) },
  cut: { render: () => lucideIcon('scissors', undefined, 12) },
  copy: { render: () => lucideIcon('copy', undefined, 12) },
  quote: { render: () => lucideIcon('code-2', undefined, 12) },
  paste: { render: () => lucideIcon('clipboard-paste', undefined, 12) },
  selectStmt: { render: () => lucideIcon('text-select', undefined, 12) },
  selectAll: { render: () => lucideIcon('check-square', undefined, 12) },
}

const themeComp = new Compartment()
const schemaComp = new Compartment()

interface SqlCompletion extends Completion {
  columnType?: string
}

function typeBadge(option: SqlCompletion) {
  if (!option.columnType) return null
  const badge = document.createElement('span')
  badge.className = 'sql-type'
  badge.textContent = option.columnType
  badge.title = option.columnType
  return badge
}

function columnCompletion(col: SqlColumnHint, table?: string): SqlCompletion {
  const detail = [table, col.comment?.trim()].filter(Boolean).join(' · ')
  const lower = col.name.toLowerCase()
  const boost = lower === 'id' ? 5 : lower.endsWith('_id') ? 4 : 2
  return {
    label: col.name,
    type: 'property',
    columnType: col.type?.trim(),
    detail,
    boost,
  }
}

function tableCompletion(name: string, cols: SqlColumnHint[]): Completion {
  const comment = props.tableComments?.[name]?.trim()
  const detail = comment ? `→ ${comment}` : cols.length ? `${cols.length} 字段` : '表'
  return {
    label: name,
    type: 'class',
    detail,
    boost: 2,
  }
}

const SQL_ALIAS_STOP = new Set([
  'where', 'set', 'order', 'group', 'having', 'limit', 'offset', 'union', 'join',
  'left', 'right', 'inner', 'outer', 'cross', 'full', 'on', 'using', 'values', 'select', 'as',
])

function resolveSchemaTable(schema: Record<string, SqlColumnHint[]>, rawName: string): string | null {
  if (!rawName) return null
  if (schema[rawName]) return rawName
  const lower = rawName.toLowerCase()
  for (const key of Object.keys(schema)) {
    if (key.toLowerCase() === lower) return key
  }
  return null
}

function extractStatementTables(
  doc: string,
  pos: number,
  schema: Record<string, SqlColumnHint[]>,
): { tables: string[]; aliases: Record<string, string> } {
  const range = findCurrentStatementRange(doc, pos)
  const stmt = range ? doc.slice(range.from, range.to) : doc
  const tables: string[] = []
  const aliases: Record<string, string> = {}
  const re =
    /\b(?:from|join|update|into)\s+(?:(?:`[^`]+`|"[^"]+"|[A-Za-z0-9_]+)\s*\.\s*)?(`[^`]+`|"[^"]+"|[A-Za-z0-9_]+)(?:\s+(?:as\s+)?(`[^`]+`|"[^"]+"|[A-Za-z0-9_]+))?/gi
  let m: RegExpExecArray | null
  while ((m = re.exec(stmt)) !== null) {
    const rawTable = (m[1] || '').replace(/^[`"]|[`"]$/g, '')
    const resolved = resolveSchemaTable(schema, rawTable)
    if (!resolved) continue
    if (!tables.includes(resolved)) tables.push(resolved)
    const rawAlias = (m[2] || '').replace(/^[`"]|[`"]$/g, '')
    if (rawAlias && !SQL_ALIAS_STOP.has(rawAlias.toLowerCase())) {
      aliases[rawAlias.toLowerCase()] = resolved
    }
  }
  return { tables, aliases }
}

const AFTER_TABLE_CLAUSE_RE = /\b(from|join|into|update|table)\s+[`"]?[A-Za-z0-9_]*$/i
const AFTER_COLUMN_CLAUSE_RE =
  /(?:\b(?:where|and|or|on|set|having|select|by)\s+|[=<>!,(\s]\s*(?:and|or)\s+|,\s*)[`"]?[A-Za-z0-9_]*$/i
const AUTO_TRIGGER_AFTER_SPACE_RE =
  /(?:\b(?:where|and|or|on|set|having|select|from|join|into|update|table|order\s+by|group\s+by)\s+|,\s*)$/i

const SQL_KEYWORDS: Completion[] = [
  'SELECT', 'FROM', 'WHERE', 'AND', 'OR', 'NOT', 'IN', 'IS NULL', 'IS NOT NULL',
  'LIKE', 'BETWEEN', 'ORDER BY', 'GROUP BY', 'HAVING', 'LIMIT', 'OFFSET',
  'LEFT JOIN', 'INNER JOIN', 'RIGHT JOIN', 'JOIN', 'ON', 'AS', 'DISTINCT',
  'INSERT INTO', 'VALUES', 'UPDATE', 'SET', 'DELETE FROM', 'DESC', 'ASC',
  'COUNT(*)', 'SUM(', 'AVG(', 'MAX(', 'MIN(', 'CASE WHEN', 'UNION ALL',
  'CREATE TABLE', 'ALTER TABLE', 'DROP TABLE', 'SHOW TABLES', 'EXPLAIN',
].map((kw) => ({ label: kw, type: 'keyword', boost: 0 }))

function extraSource(context: CompletionContext): CompletionResult | null {
  const word = context.matchBefore(/[`"A-Za-z0-9_]*$/)
  const textBefore = context.state.doc.sliceString(Math.max(0, context.pos - 200), context.pos)
  const afterDot = /(?:[`"]?[A-Za-z0-9_]+[`"]?)\.\s*[`"]?[A-Za-z0-9_]*$/.test(textBefore)
  const afterFrom = AFTER_TABLE_CLAUSE_RE.test(textBefore)
  const afterColumnClause = AFTER_COLUMN_CLAUSE_RE.test(textBefore)
  const emptyWord = !word || word.from === word.to

  if (emptyWord && !context.explicit && !afterDot && !afterFrom && !afterColumnClause) {
    return null
  }

  const schema = props.schema ?? {}
  const allTableNames = Object.keys(schema)
  const docText = context.state.doc.toString()
  const { tables: stmtTables, aliases } = extractStatementTables(docText, context.pos, schema)
  const activeTables = stmtTables.length
    ? stmtTables
    : props.defaultTable && schema[props.defaultTable]
      ? [props.defaultTable]
      : []

  const options: Completion[] = []

  if (afterDot) {
    const match = textBefore.match(/[`"]?([A-Za-z0-9_]+)[`"]?\.\s*[`"]?[A-Za-z0-9_]*$/)
    const rawRef = match?.[1] || ''
    const table = aliases[rawRef.toLowerCase()] || resolveSchemaTable(schema, rawRef) || activeTables[0] || ''
    const cols = table ? schema[table] || [] : []
    options.push(...cols.map((col) => columnCompletion(col, table)))
  } else if (afterFrom) {
    options.push(...allTableNames.map((name) => tableCompletion(name, schema[name] || [])))
  } else if (afterColumnClause && activeTables.length) {
    for (const table of activeTables) {
      for (const col of schema[table] || []) {
        options.push(columnCompletion(col, table))
      }
    }
  } else {
    if (activeTables.length) {
      for (const table of activeTables) {
        for (const col of schema[table] || []) {
          options.push(columnCompletion(col, table))
        }
      }
    } else {
      for (const [table, cols] of Object.entries(schema)) {
        for (const col of cols) {
          options.push(columnCompletion(col, table))
        }
      }
    }
    options.push(...allTableNames.map((name) => tableCompletion(name, schema[name] || [])))
    options.push(...SQL_KEYWORDS)
  }

  if (!options.length && !context.explicit) return null
  return {
    from: word?.from ?? context.pos,
    options,
    validFor: /^[`"A-Za-z0-9_]*$/,
  }
}

function sqlConfig() {
  return sql({
    dialect: MySQL,
    upperCaseKeywords: true,
  })
}

function schemaExtensions() {
  return [sqlConfig()]
}

function selectedText() {
  if (!editor) return ''
  const { from, to } = editor.state.selection.main
  if (from === to) return ''
  return editor.state.sliceDoc(from, to)
}

function replaceSelection(text: string) {
  if (!editor) return
  const { from, to } = editor.state.selection.main
  if (from === to) {
    const len = editor.state.doc.length
    editor.dispatch({ changes: { from: 0, to: len, insert: text } })
    emit('update:modelValue', text)
    return
  }
  editor.dispatch({
    changes: { from, to, insert: text },
    selection: { anchor: from, head: from + text.length },
  })
  emit('update:modelValue', editor.state.doc.toString())
}

const preferenceComp = new Compartment()
function preferenceExtensions(): Extension[] {
  return [
    dbPrefs.wrap ? EditorView.lineWrapping : [],
    dbPrefs.lineNumbers ? lineNumbers() : [],
    dbPrefs.highlightLine ? highlightActiveLine() : [],
    indentUnit.of(' '.repeat(dbPrefs.indent)),
    autocompletion({
      override: [extraSource],
      activateOnTyping: dbPrefs.completion,
      icons: true,
      closeOnBlur: false,
      maxRenderedOptions: 80,
      addToOptions: [{ render: typeBadge, position: 90 }],
    }),
  ]
}

watch(preferenceExtensions, (extensions) => {
  editor?.dispatch({ effects: preferenceComp.reconfigure(extensions) })
})

function buildExtensions(): Extension[] {
  return [
    preferenceComp.of(preferenceExtensions()),
    drawSelection(),
    Prec.highest(
      keymap.of([
        {
          key: 'Mod-Enter',
          run: () => {
            emit('execute')
            return true
          },
        },
        {
          key: 'F5',
          run: () => {
            emit('execute')
            return true
          },
        },
        {
          key: 'Mod-=',
          run: () => {
            setSqlFontSize(sharedSqlFontSize.value + 1)
            return true
          },
        },
        {
          key: 'Mod--',
          run: () => {
            setSqlFontSize(sharedSqlFontSize.value - 1)
            return true
          },
        },
        {
          key: 'Mod-0',
          run: () => {
            setSqlFontSize(SQL_FONT_DEFAULT)
            return true
          },
        },
      ]),
    ),
    history(),
    keymap.of([...historyKeymap, ...defaultKeymap, indentWithTab]),
    schemaComp.of(schemaExtensions()),
    themeComp.of(props.dark ? oneDark : []),
    ...(props.dark ? [] : [syntaxHighlighting(defaultHighlightStyle, { fallback: true })]),
    ...(props.placeholder ? [cmPlaceholder(props.placeholder)] : []),
    EditorView.updateListener.of((update) => {
      if (!update.docChanged) return
      emit('update:modelValue', update.state.doc.toString())
      // 在 WHERE / AND / OR / ON / SET / ORDER BY / FROM / JOIN 后敲空格或点号时，立即弹出字段/表补全
      const isUserType = update.transactions.some((tr) => tr.isUserEvent('input.type'))
      if (!isUserType || !dbPrefs.completion) return
      const head = update.state.selection.main.head
      const prevChar = head > 0 ? update.state.doc.sliceString(head - 1, head) : ''
      if (prevChar === '.' || prevChar === ' ') {
        const before = update.state.doc.sliceString(Math.max(0, head - 120), head)
        if (prevChar === '.' || AUTO_TRIGGER_AFTER_SPACE_RE.test(before)) {
          requestAnimationFrame(() => startCompletion(update.view))
        }
      }
    }),
    EditorView.theme({
      '&': {
        height: '100%',
        fontSize: 'var(--xb-sql-font-size, 13px)',
        backgroundColor: 'var(--xb-surface)',
      },
      '.cm-scroller': {
        fontFamily: '"Cascadia Code", "JetBrains Mono", Consolas, monospace',
        lineHeight: '1.6',
        backgroundColor: 'var(--xb-surface)',
      },
      '.cm-gutters': {
        backgroundColor: 'var(--xb-surface)',
        border: 'none',
        color: 'var(--xb-text-muted)',
      },
      '.cm-activeLine, .cm-activeLineGutter': {
        backgroundColor: 'var(--xb-primary-soft)',
      },
      '.cm-content': { padding: '10px 14px', caretColor: 'var(--xb-primary, #111111)' },
      '.cm-line': { padding: '0' },
      '.cm-cursor': { borderLeft: '2px solid var(--xb-text)' },
      '&.cm-focused': { outline: 'none' },
      '.cm-placeholder': { color: 'var(--xb-text-muted, #9ca3af)' },
      '.cm-tooltip.cm-tooltip-autocomplete': {
        border: '1px solid var(--xb-border, rgba(0, 0, 0, 0.1))',
        borderRadius: '10px',
        backgroundColor: 'var(--xb-surface, #ffffff)',
        boxShadow: '0 8px 28px rgba(15, 23, 42, 0.12), 0 2px 6px rgba(15, 23, 42, 0.06)',
        padding: '4px',
        overflow: 'hidden',
        fontSize: '12.5px',
      },
      '.cm-tooltip.cm-tooltip-autocomplete > ul': {
        maxHeight: 'min(270px, 60vh)',
        width: 'min(424px, 84vw)',
        maxWidth: '100%',
        fontFamily: '"Cascadia Code", "JetBrains Mono", Consolas, monospace',
        scrollbarWidth: 'thin',
      },
      '.cm-tooltip-autocomplete > ul::-webkit-scrollbar': {
        display: 'block',
        width: '5px',
        height: '5px',
      },
      '.cm-tooltip-autocomplete > ul::-webkit-scrollbar-button': {
        display: 'none',
        width: '0',
        height: '0',
      },
      '.cm-tooltip-autocomplete > ul::-webkit-scrollbar-track': {
        backgroundColor: 'transparent',
      },
      '.cm-tooltip-autocomplete > ul::-webkit-scrollbar-thumb': {
        borderRadius: '999px',
        backgroundColor: 'rgba(0, 0, 0, 0.15)',
      },
      '.cm-tooltip-autocomplete > ul::-webkit-scrollbar-thumb:hover': {
        backgroundColor: 'rgba(0, 0, 0, 0.28)',
      },
      '.cm-completionIcon': {
        width: '15px',
        height: '15px',
        paddingRight: '0',
        display: 'inline-block',
        opacity: '1',
        flexShrink: '0',
        backgroundRepeat: 'no-repeat',
        backgroundPosition: 'center',
        backgroundSize: '15px 15px',
      },
      '.cm-completionIcon::after': {
        content: '""',
      },
      '.cm-completionIcon-class': {
        backgroundImage:
          'url("data:image/svg+xml,%3Csvg xmlns=\'http://www.w3.org/2000/svg\' viewBox=\'0 0 24 24\' fill=\'none\' stroke=\'%2316a34a\' stroke-width=\'2\' stroke-linecap=\'round\' stroke-linejoin=\'round\'%3E%3Crect x=\'3\' y=\'3\' width=\'7.5\' height=\'7.5\' rx=\'1.8\'/%3E%3Crect x=\'13.5\' y=\'3\' width=\'7.5\' height=\'7.5\' rx=\'1.8\'/%3E%3Crect x=\'3\' y=\'13.5\' width=\'7.5\' height=\'7.5\' rx=\'1.8\'/%3E%3Crect x=\'13.5\' y=\'13.5\' width=\'7.5\' height=\'7.5\' rx=\'1.8\'/%3E%3C/svg%3E")',
      },
      '.cm-completionIcon-property': {
        backgroundImage:
          'url("data:image/svg+xml,%3Csvg xmlns=\'http://www.w3.org/2000/svg\' viewBox=\'0 0 24 24\' fill=\'none\' stroke=\'%233b82f6\' stroke-width=\'2\' stroke-linecap=\'round\' stroke-linejoin=\'round\'%3E%3Crect x=\'3\' y=\'3\' width=\'18\' height=\'18\' rx=\'2.5\'/%3E%3Cline x1=\'12\' y1=\'3\' x2=\'12\' y2=\'21\'/%3E%3C/svg%3E")',
      },
      '.cm-completionIcon-keyword': {
        backgroundImage:
          'url("data:image/svg+xml,%3Csvg xmlns=\'http://www.w3.org/2000/svg\' viewBox=\'0 0 24 24\' fill=\'none\' stroke=\'%238b5cf6\' stroke-width=\'2\' stroke-linecap=\'round\' stroke-linejoin=\'round\'%3E%3Cpolyline points=\'8 7 3 12 8 17\'/%3E%3Cpolyline points=\'16 7 21 12 16 17\'/%3E%3C/svg%3E")',
      },
      '.cm-completionLabel': {
        fontFamily: '"Cascadia Code", "JetBrains Mono", Consolas, monospace',
        fontWeight: '550',
        overflow: 'hidden',
        textOverflow: 'ellipsis',
        minWidth: '0',
      },
      '.cm-completionMatchedText': {
        textDecoration: 'none',
        color: 'var(--xb-primary, #10b981)',
      },
      '.cm-completionDetail': {
        color: 'var(--xb-text-secondary, #6b7280)',
        marginLeft: 'auto',
        maxWidth: '32%',
        fontStyle: 'normal',
        fontSize: '11.5px',
        overflow: 'hidden',
        textOverflow: 'ellipsis',
        whiteSpace: 'nowrap',
      },
    }),
  ]
}

function initEditor() {
  if (!hostRef.value) return
  editor = new EditorView({
    parent: hostRef.value,
    state: EditorState.create({
      doc: props.modelValue,
      extensions: buildExtensions(),
    }),
  })
}

function syncDoc(value: string) {
  if (!editor) return
  const current = editor.state.doc.toString()
  if (current !== value) {
    editor.dispatch({ changes: { from: 0, to: current.length, insert: value } })
  }
}

function syncSchema() {
  editor?.dispatch({
    effects: schemaComp.reconfigure(schemaExtensions()),
  })
}

function syncDark(dark: boolean) {
  editor?.dispatch({
    effects: themeComp.reconfigure(dark ? oneDark : []),
  })
}

onMounted(() => {
  initEditor()
  if (props.autofocus && editor) {
    editor.focus()
    void nextTick(() => editor?.requestMeasure())
  }
})
onUnmounted(() => {
  if (zoomHintTimer) {
    clearTimeout(zoomHintTimer)
    zoomHintTimer = null
  }
  editor?.destroy()
  editor = null
})

watch(() => props.modelValue, syncDoc)
watch(() => [props.schema, props.defaultTable], syncSchema)
watch(() => props.dark, (d) => syncDark(!!d))
watch(sharedSqlFontSize, () => {
  void nextTick(() => editor?.requestMeasure())
})

defineExpose({ selectedText, replaceSelection })
</script>

<template>
  <div
    class="sql-cm-wrap"
    :style="{ '--xb-sql-font-size': `${sharedSqlFontSize}px` }"
    @contextmenu="openContextMenu"
    @wheel="handleEditorWheel"
  >
    <div ref="hostRef" class="sql-cm-host" />
    <Transition name="sql-zoom-fade">
      <div v-if="showZoomHint" class="sql-zoom-badge">
        {{ sharedSqlFontSize }}px
        <span v-if="sharedSqlFontSize !== SQL_FONT_DEFAULT" class="sql-zoom-reset">· Ctrl+0 重置</span>
      </div>
    </Transition>
    <Teleport to="body">
      <div
        v-if="ctxMenu.show"
        class="xb-ctx-layer"
        @mousedown.self="closeContextMenu"
        @contextmenu.self.prevent="closeContextMenu"
      >
        <div
          ref="menuRef"
          class="xb-ctx-menu sql-ctx-menu"
          :style="{ left: `${ctxMenu.x}px`, top: `${ctxMenu.y}px` }"
          @mousedown.stop
          @contextmenu.prevent
        >
          <div class="xb-ctx-item" :class="{ disabled: !ctxMenu.hasText }" @mouseenter="ctxMenu.hoverQuote = false" @click="runCurrentStatement">
            <component :is="ctxIcons.run" />
            <span>运行当前语句</span>
          </div>
          <div class="xb-ctx-sep" />
          <div class="xb-ctx-item" :class="{ disabled: !ctxMenu.hasSel }" @mouseenter="ctxMenu.hoverQuote = false" @click="createSnippet">
            <component :is="ctxIcons.snippet" />
            <span>创建片段</span>
          </div>
          <div class="xb-ctx-sep" />
          <div class="xb-ctx-item" :class="{ disabled: !ctxMenu.canUndo }" @mouseenter="ctxMenu.hoverQuote = false" @click="doUndo">
            <component :is="ctxIcons.undo" />
            <span>撤销</span>
            <span class="xb-ctx-keys"><kbd class="xb-ctx-kbd">Ctrl</kbd><kbd class="xb-ctx-kbd">Z</kbd></span>
          </div>
          <div class="xb-ctx-item" :class="{ disabled: !ctxMenu.canRedo }" @mouseenter="ctxMenu.hoverQuote = false" @click="doRedo">
            <component :is="ctxIcons.redo" />
            <span>重做</span>
            <span class="xb-ctx-keys"><kbd class="xb-ctx-kbd">Ctrl</kbd><kbd class="xb-ctx-kbd">Y</kbd></span>
          </div>
          <div class="xb-ctx-sep" />
          <div class="xb-ctx-item" :class="{ disabled: !ctxMenu.hasSel }" @mouseenter="ctxMenu.hoverQuote = false" @click="doCut">
            <component :is="ctxIcons.cut" />
            <span>剪切</span>
          </div>
          <div class="xb-ctx-item" :class="{ disabled: !ctxMenu.hasSel }" @mouseenter="ctxMenu.hoverQuote = false" @click="doCopy">
            <component :is="ctxIcons.copy" />
            <span>复制</span>
          </div>
          <div
            class="xb-ctx-item"
            :class="{ disabled: !ctxMenu.hasText }"
            @mouseenter="ctxMenu.hoverQuote = true"
          >
            <component :is="ctxIcons.quote" />
            <span>含引号复制</span>
            <span class="xb-ctx-arrow">›</span>
            <div
              v-if="ctxMenu.hoverQuote && ctxMenu.hasText"
              class="xb-ctx-sub"
              :style="ctxMenu.flipSubLeft ? { left: 'auto', right: 'calc(100% - 4px)' } : undefined"
              @click.stop
            >
              <div class="xb-ctx-item" @click="doCopyQuoted('single')"><span>单引号 ('...')</span></div>
              <div class="xb-ctx-item" @click="doCopyQuoted('double')"><span>双引号 ("...")</span></div>
              <div class="xb-ctx-item" @click="doCopyQuoted('backtick')"><span>反引号 (`...`)</span></div>
              <div class="xb-ctx-sep" />
              <div class="xb-ctx-item" @click="doCopyQuoted('string-concat')"><span>Java / JS 拼接字符串</span></div>
              <div class="xb-ctx-item" @click="doCopyQuoted('json')"><span>JSON 字符串</span></div>
            </div>
          </div>
          <div class="xb-ctx-item" @mouseenter="ctxMenu.hoverQuote = false" @click="doPaste">
            <component :is="ctxIcons.paste" />
            <span>粘贴</span>
          </div>
          <div class="xb-ctx-sep" />
          <div class="xb-ctx-item" :class="{ disabled: !ctxMenu.hasText }" @mouseenter="ctxMenu.hoverQuote = false" @click="doSelectCurrent">
            <component :is="ctxIcons.selectStmt" />
            <span>选择当前语句</span>
          </div>
          <div class="xb-ctx-item" :class="{ disabled: !ctxMenu.hasText }" @mouseenter="ctxMenu.hoverQuote = false" @click="doSelectAll">
            <component :is="ctxIcons.selectAll" />
            <span>全选</span>
          </div>
        </div>
      </div>
    </Teleport>
  </div>
</template>

<style scoped>
.sql-cm-wrap {
  position: relative;
  flex: 1 1 0;
  min-height: 0;
  overflow: hidden;
  background: var(--xb-surface);
}

.sql-cm-host,
.sql-cm-host :deep(.cm-editor) {
  height: 100%;
}

.sql-cm-host :deep(.cm-editor),
.sql-cm-host :deep(.cm-scroller),
.sql-cm-host :deep(.cm-gutters) {
  background: var(--xb-surface) !important;
}

.sql-cm-host :deep(.cm-gutters) {
  border: none;
  color: var(--xb-text-muted);
}

.sql-cm-host :deep(.cm-activeLine),
.sql-cm-host :deep(.cm-activeLineGutter) {
  background: var(--xb-primary-soft) !important;
}

/* CodeMirror paints selections behind the editable content. */
.sql-cm-host :deep(.cm-content) {
  background: transparent !important;
  user-select: text;
  -webkit-user-select: text;
}
.sql-cm-host :deep(.cm-editor .cm-selectionBackground) {
  background-color: color-mix(in srgb, var(--xb-primary) 24%, transparent) !important;
}
.sql-cm-host :deep(.cm-tooltip.cm-tooltip-autocomplete > ul > li) {
  display: flex;
  height: 30px;
  border-radius: 6px;
  padding: 0 9px;
  align-items: center;
  gap: 9px;
  cursor: pointer;
}
.sql-cm-host :deep(.cm-tooltip-autocomplete li:hover) {
  background: var(--xb-surface-inset);
}
.sql-cm-host :deep(.cm-tooltip-autocomplete li[aria-selected=true]) {
  background: var(--xb-primary-soft);
  color: var(--xb-text);
}
.sql-cm-host :deep(.sql-type) {
  flex: none;
  min-width: 48px;
  text-align: center;
  max-width: 32%;
  overflow: hidden;
  text-overflow: ellipsis;
  padding: 1px 6px;
  border-radius: 5px;
  color: var(--xb-text-secondary);
  background: var(--xb-border-soft);
  font-size: 11px;
  line-height: 17px;
}
.sql-cm-host :deep(li[aria-selected=true] .sql-type) {
  color: var(--xb-primary);
  background: var(--xb-surface);
}

.sql-zoom-badge {
  position: absolute;
  right: 12px;
  bottom: 10px;
  z-index: 6;
  pointer-events: none;
  padding: 3px 9px;
  border-radius: 999px;
  font-size: 11px;
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  color: var(--xb-text);
  background: var(--xb-surface-subtle, rgba(127, 127, 127, 0.12));
  border: 1px solid var(--xb-border);
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.08);
  backdrop-filter: blur(6px);
}

.sql-zoom-reset {
  color: var(--xb-text-muted);
  margin-left: 2px;
}

.sql-zoom-fade-enter-active,
.sql-zoom-fade-leave-active {
  transition: opacity 0.18s ease;
}

.sql-zoom-fade-enter-from,
.sql-zoom-fade-leave-to {
  opacity: 0;
}
</style>
