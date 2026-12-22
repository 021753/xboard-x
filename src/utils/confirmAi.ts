import { defineComponent, h, ref, type VNodeChild } from 'vue'
import { NButton, NCheckbox, type DialogApi } from 'naive-ui'

type RiskLevel = 'read' | 'write' | 'danger'

const SQL_KEYWORDS = new Set([
  'SELECT', 'FROM', 'WHERE', 'AND', 'OR', 'NOT', 'IN', 'IS', 'NULL', 'LIKE', 'ILIKE',
  'ORDER', 'BY', 'GROUP', 'HAVING', 'LIMIT', 'OFFSET', 'JOIN', 'LEFT', 'RIGHT', 'INNER',
  'OUTER', 'FULL', 'CROSS', 'ON', 'AS', 'DISTINCT', 'INSERT', 'INTO', 'VALUES', 'UPDATE',
  'SET', 'DELETE', 'CREATE', 'TABLE', 'DATABASE', 'SCHEMA', 'VIEW', 'INDEX', 'ALTER',
  'ADD', 'COLUMN', 'DROP', 'TRUNCATE', 'RENAME', 'TO', 'SHOW', 'DESCRIBE', 'DESC', 'ASC',
  'EXPLAIN', 'USE', 'CASE', 'WHEN', 'THEN', 'ELSE', 'END', 'BETWEEN', 'EXISTS', 'UNION',
  'ALL', 'IF', 'PRIMARY', 'KEY', 'FOREIGN', 'REFERENCES', 'DEFAULT', 'AUTO_INCREMENT',
  'UNIQUE', 'CHECK', 'CONSTRAINT', 'ENGINE', 'CHARSET', 'COLLATE', 'COMMENT', 'TRUE', 'FALSE',
  'COUNT', 'SUM', 'AVG', 'MIN', 'MAX', 'COALESCE', 'CONCAT', 'NOW', 'REPLACE', 'WITH',
  'OBJECTID', 'LONG', 'ISODATE', 'NUMBERINT', 'NUMBERLONG', 'DECIMAL128',
  'GETCOLLECTION', 'FIND', 'FINDONE', 'INSERTONE', 'INSERTMANY', 'UPDATEONE', 'UPDATEMANY',
  'DELETEONE', 'DELETEMANY', 'CREATECOLLECTION', 'AGGREGATE', 'DROPDATABASE',
])

const TOKEN_RE =
  /(\/\*[\s\S]*?\*\/|--[^\n]*|'(?:\\.|''|[^'\\])*'|"(?:\\.|""|[^"\\])*"|`[^`]*`|\b\d+(?:\.\d+)?\b|\b[A-Za-z_][A-Za-z0-9_]*\b|[=<>!]+|[(),;.*])/g

function renderHighlightedSql(code: string): VNodeChild[] {
  const nodes: VNodeChild[] = []
  let lastIndex = 0
  let match: RegExpExecArray | null
  TOKEN_RE.lastIndex = 0
  while ((match = TOKEN_RE.exec(code)) !== null) {
    if (match.index > lastIndex) {
      nodes.push(code.slice(lastIndex, match.index))
    }
    const tok = match[0]
    if (tok.startsWith('/*') || tok.startsWith('--')) {
      nodes.push(h('span', { class: 'xb-sql-tok-comment' }, tok))
    } else if (tok.startsWith("'") || tok.startsWith('"')) {
      nodes.push(h('span', { class: 'xb-sql-tok-string' }, tok))
    } else if (tok.startsWith('`')) {
      nodes.push(h('span', { class: 'xb-sql-tok-ident' }, tok))
    } else if (/^\d/.test(tok)) {
      nodes.push(h('span', { class: 'xb-sql-tok-number' }, tok))
    } else if (/^[A-Za-z_]/.test(tok)) {
      if (SQL_KEYWORDS.has(tok.toUpperCase())) {
        nodes.push(h('span', { class: 'xb-sql-tok-keyword' }, tok))
      } else {
        nodes.push(tok)
      }
    } else {
      nodes.push(h('span', { class: 'xb-sql-tok-punct' }, tok))
    }
    lastIndex = match.index + tok.length
  }
  if (lastIndex < code.length) {
    nodes.push(code.slice(lastIndex))
  }
  return nodes
}

function detectRisk(command: string): RiskLevel {
  const s = command.trim()
  if (/\b(DROP|TRUNCATE|DELETE|FLUSHDB|FLUSHALL)\b|\.(drop|dropDatabase|deleteMany|deleteOne)\s*\(/i.test(s)) {
    return 'danger'
  }
  if (/\b(INSERT|UPDATE|MERGE|UPSERT|ALTER|CREATE|REPLACE|RENAME|GRANT|REVOKE|SET|DEL)\b|\.(insert|insertOne|insertMany|update|updateOne|updateMany|replaceOne|createCollection)\s*\(/i.test(s)) {
    return 'write'
  }
  return 'read'
}

const RISK_META: Record<RiskLevel, { label: string; cls: string }> = {
  read: { label: '只读查询', cls: 'is-read' },
  write: { label: '数据变更', cls: 'is-write' },
  danger: { label: '高危操作', cls: 'is-danger' },
}

const AiConfirmBody = defineComponent({
  name: 'AiConfirmBody',
  props: {
    target: { type: String, required: true },
    command: { type: String, required: true },
    risk: { type: String as () => RiskLevel, required: true },
  },
  setup(props) {
    const copied = ref(false)
    let timer: ReturnType<typeof setTimeout> | null = null

    async function copyCommand() {
      try {
        await navigator.clipboard.writeText(props.command)
        copied.value = true
        if (timer) clearTimeout(timer)
        timer = setTimeout(() => {
          copied.value = false
        }, 1600)
      } catch {
        // ignore clipboard error
      }
    }

    return () => {
      const meta = RISK_META[props.risk]
      return h('div', { class: 'xb-ai-confirm' }, [
        // Header row: target chip + risk badge
        h('div', { class: 'xb-ai-confirm-meta' }, [
          h('div', { class: 'xb-ai-confirm-target', title: props.target || '当前工作区' }, [
            h(
              'svg',
              {
                class: 'xb-ai-confirm-target-ico',
                viewBox: '0 0 16 16',
                fill: 'none',
                stroke: 'currentColor',
                'stroke-width': '1.5',
              },
              [
                h('ellipse', { cx: '8', cy: '3.5', rx: '5.5', ry: '2' }),
                h('path', { d: 'M2.5 3.5v4.5c0 1.1 2.46 2 5.5 2s5.5-.9 5.5-2V3.5' }),
                h('path', { d: 'M2.5 8v4.5c0 1.1 2.46 2 5.5 2s5.5-.9 5.5-2V8' }),
              ],
            ),
            h('span', { class: 'xb-ai-confirm-target-text' }, props.target || '当前工作区'),
          ]),
          h('span', { class: ['xb-ai-confirm-badge', meta.cls] }, meta.label),
        ]),

        // Code preview box
        h('div', { class: 'xb-ai-confirm-codebox' }, [
          h('div', { class: 'xb-ai-confirm-codebar' }, [
            h('span', { class: 'xb-ai-confirm-codelabel' }, '待执行语句'),
            h(
              'button',
              {
                type: 'button',
                class: ['xb-ai-confirm-copy', copied.value ? 'is-copied' : ''],
                onClick: copyCommand,
              },
              copied.value ? '已复制' : '复制',
            ),
          ]),
          h('pre', { class: 'xb-ai-confirm-pre' }, renderHighlightedSql(props.command)),
        ]),

        // Subtle warning note
        h('div', { class: 'xb-ai-confirm-note' }, [
          h(
            'svg',
            {
              class: 'xb-ai-confirm-note-ico',
              viewBox: '0 0 16 16',
              fill: 'none',
              stroke: 'currentColor',
              'stroke-width': '1.5',
            },
            [
              h('circle', { cx: '8', cy: '8', r: '6.25' }),
              h('path', { d: 'M8 5v3.5M8 11h.01', 'stroke-linecap': 'round' }),
            ],
          ),
          h(
            'span',
            '请核对目标与完整内容。操作可能修改数据，执行结果可能发送给 AI 服务。',
          ),
        ]),
      ])
    }
  },
})

export function confirmAi(dialog: DialogApi, target: string, command: string, onRememberQuery?: () => void) {
  const remember = ref(false)
  const risk = detectRisk(command)
  return new Promise<boolean>((resolve) => {
    let settled = false
    const finish = (ok: boolean) => {
      if (settled) return
      settled = true
      if (ok && remember.value) onRememberQuery?.()
      resolve(ok)
    }

    const inst = dialog.create({
      class: 'xb-ai-confirm-dialog',
      style: 'width: 520px; max-width: calc(100vw - 32px); border-radius: 14px;',
      showIcon: false,
      closable: true,
      maskClosable: true,
      title: () =>
        h('div', { class: 'xb-ai-confirm-header' }, [
          h('span', { class: ['xb-ai-confirm-icon', RISK_META[risk].cls] }, [
            risk === 'read'
              ? h(
                  'svg',
                  {
                    viewBox: '0 0 20 20',
                    fill: 'none',
                    stroke: 'currentColor',
                    'stroke-width': '1.7',
                  },
                  [
                    h('path', {
                      d: 'M10 2.5l1.6 4.4L16 8.5l-4.4 1.6L10 14.5l-1.6-4.4L4 8.5l4.4-1.6L10 2.5z',
                      'stroke-linejoin': 'round',
                    }),
                  ],
                )
              : h(
                  'svg',
                  {
                    viewBox: '0 0 20 20',
                    fill: 'none',
                    stroke: 'currentColor',
                    'stroke-width': '1.7',
                  },
                  [
                    h('path', {
                      d: 'M10 3L2.5 16.2h15L10 3z',
                      'stroke-linejoin': 'round',
                    }),
                    h('path', { d: 'M10 8v3.6M10 14h.01', 'stroke-linecap': 'round' }),
                  ],
                ),
          ]),
          h('span', { class: 'xb-ai-confirm-title' }, risk === 'read' ? '确认执行 AI 生成的操作' : '请再次确认 AI 生成的变更操作'),
        ]),
      content: () =>
        [
          h(AiConfirmBody, { target, command, risk }),
          onRememberQuery && risk === 'read'
            ? h(NCheckbox, {
                style: { marginTop: '14px' },
                checked: remember.value,
                'onUpdate:checked': (checked: boolean) => { remember.value = checked },
              }, { default: () => '以后所有连接的 AI 只读查询都不再确认（含助手自主查询）' })
            : null,
        ],
      action: () =>
        h('div', { class: 'xb-ai-confirm-actions' }, [
          h(
            NButton,
            {
              size: 'small',
              onClick: () => {
                finish(false)
                inst.destroy()
              },
            },
            { default: () => '取消' },
          ),
          h(
            NButton,
            {
              size: 'small',
              type: risk === 'read' ? 'primary' : 'error',
              onClick: () => {
                finish(true)
                inst.destroy()
              },
            },
            { default: () => risk === 'read' ? '确认执行' : '确认执行变更' },
          ),
        ]),
      onClose: () => finish(false),
      onMaskClick: () => finish(false),
      onEsc: () => finish(false),
      onAfterLeave: () => finish(false),
    })
  })
}
