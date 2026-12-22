<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import {
  NAlert,
  NButton,
  NCheckbox,
  NDataTable,
  NIcon,
  NInput,
  NSpin,
  NTag,
  useMessage,
} from 'naive-ui'
import {
  CopyOutline,
  PlayOutline,
  RefreshOutline,
  SaveOutline,
} from '@vicons/ionicons5'
import { api, type MysqlCfg, type QueryResult } from '@/api'
import SqlEditor from '@/components/SqlEditor.vue'

interface RoutineParam {
  direction: 'IN' | 'OUT' | 'INOUT'
  name: string
  dataType: string
  value: string
  isNull: boolean
}

const props = defineProps<{
  cfg: MysqlCfg | null
  connectionName: string
  database: string
  name: string
  routineKind: 'procedure' | 'function'
  initialMode?: 'edit' | 'execute'
}>()

const emit = defineEmits<{
  saved: []
  'update:mode': [mode: 'edit' | 'execute']
}>()

const message = useMessage()
const mode = ref<'edit' | 'execute'>(props.initialMode || 'edit')
const loading = ref(false)
const saving = ref(false)
const running = ref(false)
const editorSql = ref('')
const originalSql = ref('')
const params = ref<RoutineParam[]>([])
const customCallSql = ref('')
const execError = ref('')
const execResult = ref<QueryResult | null>(null)
const execElapsedMs = ref<number | null>(null)

const isDirty = computed(() => editorSql.value !== originalSql.value)

watch(
  () => props.initialMode,
  (next) => {
    if (next) mode.value = next
  },
)

function setMode(next: 'edit' | 'execute') {
  mode.value = next
  emit('update:mode', next)
  if (next === 'execute') {
    syncParamsFromSql(editorSql.value)
  }
}

function escapeIdent(ident: string) {
  return `\`${ident.replace(/`/g, '``')}\``
}

function formatEditableDdl(raw: string) {
  const clean = raw.trim().replace(/;+\s*$/, '')
  const kw = props.routineKind === 'function' ? 'FUNCTION' : 'PROCEDURE'
  const dbPart = props.database ? `${escapeIdent(props.database)}.` : ''
  const dropLine = `DROP ${kw} IF EXISTS ${dbPart}${escapeIdent(props.name)};`
  return `${dropLine}\nDELIMITER $$\n${clean}$$\nDELIMITER ;\n`
}

function parseParamsFromDdl(sql: string): RoutineParam[] {
  const kw = props.routineKind === 'function' ? 'FUNCTION' : 'PROCEDURE'
  const headerRe = new RegExp(`\\b${kw}\\s+(?:\`[^\`]+\`\\.)?\`?[^\\s(\`]+\`?\\s*\\(`, 'i')
  const match = headerRe.exec(sql)
  if (!match) return []
  let idx = match.index + match[0].length
  let depth = 1
  let body = ''
  while (idx < sql.length && depth > 0) {
    const ch = sql[idx]
    if (ch === '(') depth++
    else if (ch === ')') depth--
    if (depth > 0) body += ch
    idx++
  }
  const trimmed = body.trim()
  if (!trimmed) return []

  const items: string[] = []
  let cur = ''
  let paren = 0
  let quote = ''
  for (let i = 0; i < trimmed.length; i++) {
    const ch = trimmed[i]
    if (quote) {
      cur += ch
      if (ch === quote && trimmed[i - 1] !== '\\') quote = ''
      continue
    }
    if (ch === '\'' || ch === '"' || ch === '`') {
      quote = ch
      cur += ch
      continue
    }
    if (ch === '(') paren++
    else if (ch === ')') paren = Math.max(0, paren - 1)
    if (ch === ',' && paren === 0) {
      if (cur.trim()) items.push(cur.trim())
      cur = ''
    } else {
      cur += ch
    }
  }
  if (cur.trim()) items.push(cur.trim())

  return items.map((item, i) => {
    const tokens = item.replace(/\s+/g, ' ').trim()
    const m = /^(?:(INOUT|IN|OUT)\s+)?`?([^`\s]+)`?\s+(.+)$/i.exec(tokens)
    const dir = (m?.[1]?.toUpperCase() as 'IN' | 'OUT' | 'INOUT') || 'IN'
    return {
      direction: props.routineKind === 'function' ? 'IN' : dir,
      name: m?.[2] || `param_${i + 1}`,
      dataType: m?.[3]?.trim() || 'VARCHAR',
      value: '',
      isNull: false,
    }
  })
}

function syncParamsFromSql(sql: string) {
  const parsed = parseParamsFromDdl(sql)
  const prevMap = new Map(params.value.map((p) => [p.name, p]))
  params.value = parsed.map((p) => {
    const prev = prevMap.get(p.name)
    return prev ? { ...p, value: prev.value, isNull: prev.isNull } : p
  })
}

function isNumericType(t: string) {
  return /\b(int|tinyint|smallint|mediumint|bigint|decimal|numeric|float|double|real|bit|bool|boolean)\b/i.test(t)
}

function sqlLiteral(p: RoutineParam) {
  if (p.isNull) return 'NULL'
  const v = p.value.trim()
  if (!v) return isNumericType(p.dataType) ? '0' : "''"
  if (isNumericType(p.dataType) && /^-?\d+(?:\.\d+)?$/.test(v)) return v
  return `'${v.replace(/\\/g, '\\\\').replace(/'/g, "\\'")}'`
}

const generatedCallSql = computed(() => {
  const target = escapeIdent(props.name)
  if (props.routineKind === 'function') {
    const args = params.value.map(sqlLiteral).join(', ')
    return `SELECT ${target}(${args}) AS result;`
  }
  const args = params.value.map((p) => {
    if (p.direction === 'OUT' || p.direction === 'INOUT') {
      return `@${p.name}`
    }
    return sqlLiteral(p)
  })
  const lines: string[] = []
  for (const p of params.value) {
    if (p.direction === 'INOUT') {
      lines.push(`SET @${p.name} = ${sqlLiteral(p)};`)
    }
  }
  lines.push(`CALL ${target}(${args.join(', ')});`)
  const outParams = params.value.filter((p) => p.direction === 'OUT' || p.direction === 'INOUT')
  if (outParams.length) {
    lines.push(`SELECT ${outParams.map((p) => `@${p.name} AS ${escapeIdent(p.name)}`).join(', ')};`)
  }
  return lines.join('\n')
})

watch(generatedCallSql, (sql) => {
  customCallSql.value = sql
}, { immediate: true })

async function loadDdl() {
  if (!props.cfg) return
  loading.value = true
  try {
    const ddl = await api.getObjectDdl(
      { ...props.cfg, database: props.database },
      props.routineKind,
      props.name,
    )
    const formatted = formatEditableDdl(ddl)
    editorSql.value = formatted
    originalSql.value = formatted
    syncParamsFromSql(formatted)
  } catch (e) {
    message.error(`加载定义失败: ${String(e)}`)
  } finally {
    loading.value = false
  }
}

function extractSaveStatements(raw: string): string[] {
  let text = raw.replace(/\r\n/g, '\n')
  const delimMatch = /^\s*DELIMITER\s+(\S+)\s*$/im.exec(text)
  const customDelim = delimMatch?.[1] && delimMatch[1] !== ';' ? delimMatch[1] : null

  const lines = text.split('\n').filter((line) => !/^\s*DELIMITER\s+\S+\s*$/i.test(line))
  text = lines.join('\n').trim()

  const kw = props.routineKind === 'function' ? 'FUNCTION' : 'PROCEDURE'
  const createRe = new RegExp(`\\bCREATE\\b[\\s\\S]*?\\b${kw}\\b`, 'i')
  const createMatch = createRe.exec(text)
  if (!createMatch) {
    return [text.replace(/;+\s*$/, '')]
  }

  const before = text.slice(0, createMatch.index).trim()
  let createBody = text.slice(createMatch.index).trim()
  if (customDelim && createBody.endsWith(customDelim)) {
    createBody = createBody.slice(0, -customDelim.length).trim()
  }
  createBody = createBody.replace(/;+\s*$/, '').trim()

  const stmts: string[] = []
  if (before) {
    for (const part of before.split(';')) {
      const s = part.trim()
      if (s) stmts.push(s)
    }
  }
  if (createBody) stmts.push(createBody)
  return stmts
}

async function save() {
  if (!props.cfg || saving.value) return
  const stmts = extractSaveStatements(editorSql.value)
  if (!stmts.length) {
    message.warning('定义内容不能为空')
    return
  }
  saving.value = true
  try {
    const dbCfg: MysqlCfg = { ...props.cfg, database: props.database }
    for (const stmt of stmts) {
      await api.executeSql(dbCfg, stmt)
    }
    originalSql.value = editorSql.value
    syncParamsFromSql(editorSql.value)
    message.success('保存成功', { duration: 1800 })
    emit('saved')
  } catch (e) {
    message.error(`保存失败: ${String(e)}`)
  } finally {
    saving.value = false
  }
}

async function copyDdl() {
  try {
    await navigator.clipboard.writeText(editorSql.value)
    message.success('已复制定义', { duration: 1500 })
  } catch {
    message.error('复制失败')
  }
}

async function runRoutine() {
  if (!props.cfg || running.value) return
  const sql = customCallSql.value.trim()
  if (!sql) return
  running.value = true
  execError.value = ''
  execResult.value = null
  execElapsedMs.value = null
  const t0 = performance.now()
  try {
    const dbCfg: MysqlCfg = { ...props.cfg, database: props.database }
    const statements = sql
      .split(';')
      .map((s) => s.trim())
      .filter(Boolean)
    let lastRes: QueryResult | null = null
    for (const stmt of statements) {
      lastRes = await api.executeSql(dbCfg, stmt)
    }
    execResult.value = lastRes
    execElapsedMs.value = Math.round(performance.now() - t0)
    message.success(lastRes?.message || '执行成功', { duration: 1800 })
  } catch (e) {
    execElapsedMs.value = Math.round(performance.now() - t0)
    execError.value = String(e)
    message.error(execError.value)
  } finally {
    running.value = false
  }
}

function resetParams() {
  params.value = params.value.map((p) => ({ ...p, value: '', isNull: false }))
}

const resultColumns = computed(() => {
  const cols = execResult.value?.columns ?? []
  return cols.map((col) => ({
    title: col,
    key: col,
    minWidth: 110,
    ellipsis: { tooltip: true },
  }))
})

const resultRows = computed(() => {
  const res = execResult.value
  if (!res?.columns?.length || !res.rows?.length) return []
  return res.rows.map((row, idx) => {
    const obj: Record<string, unknown> = { __key: idx }
    if (Array.isArray(row)) {
      res.columns.forEach((col, i) => {
        obj[col] = row[i] ?? ''
      })
    } else if (row && typeof row === 'object') {
      for (const col of res.columns) {
        obj[col] = (row as Record<string, unknown>)[col] ?? ''
      }
    }
    return obj
  })
})

defineExpose({ save })

onMounted(() => {
  void loadDdl()
})
</script>

<template>
  <div class="routine-ws">
    <div class="routine-toolbar">
      <div class="toolbar-left">
        <span class="db-badge">
          {{ connectionName }}
          <span class="sep">/</span>
          <strong>{{ database }}</strong>
        </span>
        <template v-if="mode === 'edit'">
          <NButton
            size="small"
            quaternary
            type="primary"
            :loading="saving"
            :disabled="loading"
            @click="save"
          >
            <template #icon><NIcon><SaveOutline /></NIcon></template>
            保存 (Ctrl+S)
          </NButton>
          <NTag v-if="isDirty" size="tiny" type="warning" bordered>未保存</NTag>
          <NButton size="small" quaternary :loading="loading" @click="loadDdl">
            <template #icon><NIcon><RefreshOutline /></NIcon></template>
            刷新
          </NButton>
          <NButton size="small" quaternary @click="copyDdl">
            <template #icon><NIcon><CopyOutline /></NIcon></template>
            复制
          </NButton>
        </template>
        <template v-else>
          <NButton size="small" type="primary" :loading="running" @click="runRoutine">
            <template #icon><NIcon><PlayOutline /></NIcon></template>
            执行
          </NButton>
          <NButton v-if="params.length" size="small" quaternary :disabled="running" @click="resetParams">
            重置参数
          </NButton>
        </template>
      </div>

      <div class="toolbar-right">
        <span class="mode-label">模式:</span>
        <div class="mode-switch">
          <button
            type="button"
            class="mode-btn"
            :class="{ active: mode === 'edit' }"
            @click="setMode('edit')"
          >编辑模式</button>
          <button
            type="button"
            class="mode-btn"
            :class="{ active: mode === 'execute' }"
            @click="setMode('execute')"
          >执行模式</button>
        </div>
      </div>
    </div>

    <NSpin :show="loading" class="routine-body-spin">
      <div v-if="mode === 'edit'" class="edit-pane">
        <SqlEditor
          v-model="editorSql"
          :tables="[]"
          placeholder="存储过程 / 函数定义"
          @run="save"
        />
      </div>

      <div v-else class="exec-pane">
        <div class="exec-section">
          <div class="section-head">
            <span>参数列表</span>
            <span class="section-sub">{{ params.length ? `共 ${params.length} 个参数` : '无参数' }}</span>
          </div>
          <div v-if="params.length" class="param-table">
            <div class="param-head">
              <span>参数名</span>
              <span>方向</span>
              <span>类型</span>
              <span>参数值</span>
              <span>NULL</span>
            </div>
            <div v-for="p in params" :key="p.name" class="param-row">
              <span class="param-name">{{ p.name }}</span>
              <span>
                <NTag size="tiny" :type="p.direction === 'OUT' ? 'info' : p.direction === 'INOUT' ? 'warning' : 'success'" bordered>
                  {{ p.direction }}
                </NTag>
              </span>
              <span class="param-type">{{ p.dataType }}</span>
              <span>
                <NInput
                  v-if="p.direction !== 'OUT'"
                  v-model:value="p.value"
                  size="small"
                  :disabled="p.isNull || running"
                  :placeholder="`输入 ${p.name}`"
                  @keyup.enter="runRoutine"
                />
                <span v-else class="out-hint">输出变量 @{{ p.name }}</span>
              </span>
              <span>
                <NCheckbox v-if="p.direction !== 'OUT'" v-model:checked="p.isNull" :disabled="running" />
              </span>
            </div>
          </div>
        </div>

        <div class="exec-section">
          <div class="section-head">
            <span>调用语句</span>
            <span class="section-sub">可按需微调后点击上方「执行」</span>
          </div>
          <NInput
            v-model:value="customCallSql"
            type="textarea"
            :autosize="{ minRows: 2, maxRows: 5 }"
            class="call-sql-input"
          />
        </div>

        <div class="exec-section exec-result">
          <div class="section-head">
            <span>执行结果</span>
            <span v-if="execElapsedMs !== null" class="section-sub">耗时 {{ execElapsedMs }} ms</span>
          </div>
          <NAlert v-if="execError" type="error" :bordered="false">{{ execError }}</NAlert>
          <template v-else-if="execResult">
            <div class="exec-msg">{{ execResult.message }}</div>
            <NDataTable
              v-if="resultColumns.length"
              size="small"
              :bordered="false"
              :single-line="false"
              :columns="resultColumns"
              :data="resultRows"
              :row-key="(r: Record<string, unknown>) => String(r.__key)"
              :max-height="300"
            />
          </template>
          <div v-else class="exec-empty">填写参数后点击「执行」即可运行该{{ routineKind === 'function' ? '函数' : '存储过程' }}。</div>
        </div>
      </div>
    </NSpin>
  </div>
</template>

<style scoped>
.routine-ws {
  flex: 1 1 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--xb-surface);
  overflow: hidden;
}

.routine-toolbar {
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 6px 12px;
  border-bottom: 1px solid var(--xb-border);
  background: var(--xb-surface);
}

.toolbar-left,
.toolbar-right {
  display: flex;
  align-items: center;
  gap: 8px;
}

.db-badge {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 2px 10px;
  border-radius: 6px;
  border: 1px solid var(--xb-border);
  background: var(--xb-surface-inset, #f8fafc);
  font-size: 12px;
  color: var(--xb-text-muted);
}

.db-badge strong {
  color: var(--xb-text);
  font-weight: 600;
}

.mode-label {
  font-size: 12px;
  color: var(--xb-text-muted);
}

.mode-switch {
  display: inline-flex;
  border: 1px solid var(--xb-border);
  border-radius: 6px;
  overflow: hidden;
  background: var(--xb-surface-inset, #f8fafc);
}

.mode-btn {
  appearance: none;
  border: none;
  background: transparent;
  padding: 4px 12px;
  font-size: 12px;
  color: var(--xb-text-muted);
  cursor: pointer;
  transition: background 0.15s, color 0.15s;
}

.mode-btn + .mode-btn {
  border-left: 1px solid var(--xb-border);
}

.mode-btn.active {
  background: var(--xb-surface, #fff);
  color: var(--xb-text);
  font-weight: 600;
}

.routine-body-spin {
  flex: 1 1 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.routine-body-spin :deep(.n-spin-content) {
  flex: 1 1 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.edit-pane {
  flex: 1 1 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.exec-pane {
  flex: 1 1 0;
  min-height: 0;
  overflow-y: auto;
  padding: 14px 16px;
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.exec-section {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.section-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 13px;
  font-weight: 600;
  color: var(--xb-text);
}

.section-sub {
  font-size: 12px;
  font-weight: 400;
  color: var(--xb-text-muted);
}

.param-table {
  border: 1px solid var(--xb-border);
  border-radius: 8px;
  overflow: hidden;
}

.param-head,
.param-row {
  display: grid;
  grid-template-columns: 160px 72px 150px 1fr 56px;
  align-items: center;
  gap: 10px;
  padding: 8px 12px;
  font-size: 12px;
}

.param-head {
  background: var(--xb-surface-inset, #f8fafc);
  color: var(--xb-text-muted);
  font-weight: 600;
  border-bottom: 1px solid var(--xb-border);
}

.param-row + .param-row {
  border-top: 1px solid var(--xb-border-soft, #f1f5f9);
}

.param-name {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-weight: 600;
  color: var(--xb-text);
}

.param-type {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  color: var(--xb-text-muted);
}

.out-hint {
  font-size: 12px;
  color: var(--xb-text-muted);
}

.call-sql-input :deep(textarea) {
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 12px;
}

.exec-msg {
  font-size: 12px;
  color: #10b981;
  font-weight: 500;
}

.exec-empty {
  padding: 24px 12px;
  text-align: center;
  font-size: 12px;
  color: var(--xb-text-muted);
  border: 1px dashed var(--xb-border);
  border-radius: 8px;
}
</style>
