<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { buildCharsetOptions, buildCollationOptions } from '@/constants/mysqlCharsets'
import {
  NButton,
  NCheckbox,
  NIcon,
  NInput,
  NSelect,
  NSpin,
  NTabPane,
  NTabs,
  useMessage,
} from 'naive-ui'
import {
  AddOutline,
  ArrowDownOutline,
  ArrowUpOutline,
  CopyOutline,
  EyeOutline,
  GridOutline,
  KeyOutline,
  RefreshOutline,
  TrashOutline,
  EnterOutline,
  ChevronForwardOutline,
  OptionsOutline,
  TimeOutline,
  SaveOutline,
} from '@vicons/ionicons5'
import { api, type MysqlCfg, type QueryResult } from '@/api'
import {
  MYSQL_TYPE_OPTIONS,
  newColumn,
  snapshotColumns,
  type TableColumnDef,
} from '@/utils/buildCreateTableSql'
import {
  buildCreateTableFullScript,
  buildTableDesignScript,
  newFk,
  newIndex,
  newTrigger,
  type TableFkDef,
  type TableIndexDef,
  type TableMetaDef,
  type TableTriggerDef,
} from '@/utils/tableDesignSql'
import { withTimeout } from '@/utils/timeout'

const props = withDefaults(
  defineProps<{
    cfg: MysqlCfg | null
    database: string
    table: string
    connectionName: string
    tables?: string[]
    creating?: boolean
  }>(),
  { creating: false },
)

const emit = defineEmits<{
  saved: []
  created: [tableName: string]
  viewData: []
}>()

const message = useMessage()
const loading = ref(false)
const saving = ref(false)
const pane = ref<'fields' | 'indexes' | 'fks' | 'checks' | 'triggers' | 'options' | 'comment' | 'sql'>('fields')
const selectedColId = ref('')
const tableName = ref('')
const tableComment = ref('')
const engine = ref('InnoDB')
const charset = ref('utf8mb4')
const collation = ref('')
const columns = ref<TableColumnDef[]>([])
const original = ref<TableColumnDef[]>([])
const originalMeta = ref<TableMetaDef>({ comment: '', engine: 'InnoDB', charset: 'utf8mb4', collation: '' })
const ddl = ref('')
const indexes = ref<TableIndexDef[]>([])
const originalIndexes = ref<TableIndexDef[]>([])
const fks = ref<TableFkDef[]>([])
const originalFks = ref<TableFkDef[]>([])
const triggers = ref<TableTriggerDef[]>([])
const originalTriggers = ref<TableTriggerDef[]>([])
const typeOptions = MYSQL_TYPE_OPTIONS.map((t) => ({
  label: t.label,
  value: t.value,
}))
const engineOptions = [
  { label: 'InnoDB', value: 'InnoDB' },
  { label: 'MyISAM', value: 'MyISAM' },
  { label: 'MEMORY', value: 'MEMORY' },
  { label: 'ARCHIVE', value: 'ARCHIVE' },
]
const charsetOptions = computed(() => buildCharsetOptions([], charset.value || ''))
const collationOptions = computed(() =>
  buildCollationOptions(charset.value || 'utf8mb4', {}, collation.value || ''),
)
const defaultOptions = [
  { label: '(空)', value: '' },
  { label: 'NULL', value: 'NULL' },
  { label: '0', value: '0' },
  { label: 'CURRENT_TIMESTAMP', value: 'CURRENT_TIMESTAMP' },
  { label: 'CURRENT_TIMESTAMP(3)', value: 'CURRENT_TIMESTAMP(3)' },
  { label: 'CURRENT_TIMESTAMP(6)', value: 'CURRENT_TIMESTAMP(6)' },
]
const indexTypeOptions = [
  { label: 'BTREE', value: 'BTREE' },
  { label: 'HASH', value: 'HASH' },
  { label: 'FULLTEXT', value: 'FULLTEXT' },
  { label: 'SPATIAL', value: 'SPATIAL' },
]
const fkActionOptions = [
  { label: 'RESTRICT', value: 'RESTRICT' },
  { label: 'CASCADE', value: 'CASCADE' },
  { label: 'SET NULL', value: 'SET NULL' },
  { label: 'NO ACTION', value: 'NO ACTION' },
  { label: 'SET DEFAULT', value: 'SET DEFAULT' },
]
const timingOptions = [
  { label: 'BEFORE', value: 'BEFORE' },
  { label: 'AFTER', value: 'AFTER' },
]
const eventOptions = [
  { label: 'INSERT', value: 'INSERT' },
  { label: 'UPDATE', value: 'UPDATE' },
  { label: 'DELETE', value: 'DELETE' },
]
const tableOptions = computed(() =>
  (props.tables || []).filter((name) => name !== props.table).map((name) => ({ label: name, value: name })),
)

function typeHasLength(type: string) {
  return MYSQL_TYPE_OPTIONS.find((t) => t.value === type)?.hasLength ?? !!String(type).match(/char|enum|set|binary|decimal|int/i)
}

function typeHasScale(type: string) {
  return /decimal|float|double|numeric/i.test(type)
}

function isIntegerType(type: string) {
  return /^(tiny|small|medium|big)?int$/i.test(type)
}

function isNumericType(type: string) {
  return isIntegerType(type) || /decimal|float|double|numeric|bit/i.test(type)
}

function isTimeType(type: string) {
  return /^(datetime|timestamp)$/i.test(type)
}

function typeColor(type: string) {
  if (/int|bit|bool/i.test(type)) return '#2563eb'
  if (/decimal|float|double|numeric/i.test(type)) return '#7c3aed'
  if (/char|text|enum|set/i.test(type)) return '#16a34a'
  if (/date|time|year/i.test(type)) return '#ea580c'
  return '#db2777'
}

const fieldGrid = ref<HTMLElement>()
const selectedIndex = computed(() => columns.value.findIndex((col) => col.id === selectedCol.value?.id))
const fieldOptions = computed(() => columns.value.map((c, i) => ({
  label: c.name || '未命名字段 ' + (i + 1),
  value: c.id,
})))

async function revealField(id: string, focusName = false) {
  selectedColId.value = id
  await nextTick()
  const row = fieldGrid.value?.querySelector('tr.active')
  row?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  if (focusName) row?.querySelector('input')?.focus({ preventScroll: true })
}

function sqlBlank(val: unknown) {
  if (val == null) return ''
  const text = String(val).trim()
  if (!text || text.toUpperCase() === 'NULL') return ''
  return text
}

function records(result: QueryResult | null | undefined) {
  if (!result?.columns?.length) return [] as Record<string, string>[]
  return (result.rows as unknown[]).map((row) => {
    if (row && typeof row === 'object' && !Array.isArray(row)) {
      return Object.fromEntries(Object.entries(row as Record<string, unknown>).map(([k, v]) => [k, sqlBlank(v)]))
    }
    const rec: Record<string, string> = {}
    result.columns.forEach((col, i) => {
      rec[col] = sqlBlank((row as unknown[])[i])
    })
    return rec
  })
}

function pick(row: Record<string, string>, keys: string[]) {
  const map = Object.fromEntries(Object.entries(row).map(([k, v]) => [k.toLowerCase(), v]))
  for (const key of keys) {
    const val = sqlBlank(map[key.toLowerCase()])
    if (val) return val
  }
  return ''
}

function parseColumnType(columnType: string) {
  const text = columnType.trim()
  const unsigned = /\bunsigned\b/i.test(text)
  const zerofill = /\bzerofill\b/i.test(text)
  const match = text.match(/^([a-zA-Z]+)(?:\(([\s\S]*)\))?/)
  const type = (match?.[1] || 'VARCHAR').toUpperCase()
  const inner = match?.[2] || ''
  let length = inner
  let scale = ''
  if (/decimal|float|double|numeric/i.test(type) && inner.includes(',')) {
    const [len, sc] = inner.split(',')
    length = (len || '').trim()
    scale = (sc || '').trim()
  }
  return { type, length, scale, unsigned, zerofill }
}

function fromInfoRow(row: Record<string, string>): TableColumnDef {
  const parsed = parseColumnType(pick(row, ['COLUMN_TYPE', 'Type']))
  const extra = pick(row, ['EXTRA', 'Extra']).toLowerCase()
  const nullable = ['YES', 'Y'].includes(pick(row, ['IS_NULLABLE', 'Null']).toUpperCase())
  const stringType = /char|text|enum|set|blob/i.test(parsed.type)
  return newColumn({
    name: pick(row, ['COLUMN_NAME', 'Field']),
    type: parsed.type,
    length: parsed.length,
    scale: parsed.scale,
    nullable,
    primaryKey: pick(row, ['COLUMN_KEY', 'Key']).toUpperCase() === 'PRI',
    autoIncrement: extra.includes('auto_increment'),
    unsigned: parsed.unsigned,
    zerofill: parsed.zerofill,
    onUpdateCurrentTimestamp: extra.includes('on update'),
    virtual: extra.includes('virtual generated') || extra.includes('stored generated'),
    generatedStored: extra.includes('stored generated'),
    generatedExpression: pick(row, ['GENERATION_EXPRESSION']),
    charset: stringType ? pick(row, ['CHARACTER_SET_NAME']) : '',
    collation: stringType ? pick(row, ['COLLATION_NAME', 'Collation']) : '',
    defaultValue: pick(row, ['COLUMN_DEFAULT', 'Default']),
    comment: pick(row, ['COLUMN_COMMENT', 'Comment']),
  })
}

function onTypeChange(col: TableColumnDef, type: string) {
  col.type = type
  const opt = MYSQL_TYPE_OPTIONS.find((t) => t.value === type)
  if (opt && 'defaultLength' in opt && opt.defaultLength && !col.length) {
    const [len, scale] = String(opt.defaultLength).split(',')
    col.length = len || ''
    col.scale = scale || ''
  }
  if (!typeHasLength(type)) col.length = ''
  if (!/decimal|float|double|numeric/i.test(type)) col.scale = ''
}

function groupIndexes(rows: Record<string, string>[]) {
  const map = new Map<string, TableIndexDef>()
  for (const row of rows) {
    const name = pick(row, ['Key_name'])
    if (!name) continue
    let item = map.get(name)
    if (!item) {
      item = newIndex({
        name,
        unique: pick(row, ['Non_unique']) === '0',
        type: pick(row, ['Index_type']) || 'BTREE',
        comment: pick(row, ['Index_comment']),
        primary: name === 'PRIMARY',
        columns: '',
      })
      map.set(name, item)
    }
    const col = pick(row, ['Column_name'])
    item.columns = item.columns ? `${item.columns},${col}` : col
  }
  return [...map.values()]
}

function groupFks(rows: Record<string, string>[]) {
  const map = new Map<string, TableFkDef>()
  for (const row of rows) {
    const name = pick(row, ['CONSTRAINT_NAME'])
    if (!name) continue
    let item = map.get(name)
    if (!item) {
      item = newFk({
        name,
        refTable: pick(row, ['REFERENCED_TABLE_NAME']),
        onDelete: pick(row, ['DELETE_RULE']) || 'RESTRICT',
        onUpdate: pick(row, ['UPDATE_RULE']) || 'RESTRICT',
      })
      map.set(name, item)
    }
    const col = pick(row, ['COLUMN_NAME'])
    const ref = pick(row, ['REFERENCED_COLUMN_NAME'])
    item.columns = item.columns ? `${item.columns},${col}` : col
    item.refColumns = item.refColumns ? `${item.refColumns},${ref}` : ref
  }
  return [...map.values()]
}

function parseTriggerBody(createSql: string, fallback: string) {
  const match = createSql.match(/FOR EACH ROW\s+([\s\S]+)$/i)
  return (match?.[1] || fallback || 'BEGIN\nEND').trim()
}

function seedCreateTable() {
  if (!tableName.value.trim()) tableName.value = 'table_name'
  columns.value = [
    newColumn({ name: 'id', type: 'BIGINT', length: '20', primaryKey: true, autoIncrement: true, nullable: false }),
    newColumn({ name: 'created_at', type: 'DATETIME', defaultValue: 'CURRENT_TIMESTAMP' }),
  ]
  original.value = []
  indexes.value = []
  originalIndexes.value = []
  fks.value = []
  originalFks.value = []
  triggers.value = []
  originalTriggers.value = []
  tableComment.value = ''
  engine.value = 'InnoDB'
  charset.value = 'utf8mb4'
  collation.value = 'utf8mb4_general_ci'
  originalMeta.value = { comment: '', engine: 'InnoDB', charset: 'utf8mb4', collation: 'utf8mb4_general_ci' }
  ddl.value = ''
  selectedColId.value = columns.value[0]?.id || ''
}

async function load() {
  if (props.creating) {
    if (!columns.value.length) seedCreateTable()
    return
  }
  if (!props.cfg || !props.table) return
  loading.value = true
  try {
    const cfg = { ...props.cfg, database: props.database }
    const ident = props.table.replace(/`/g, '``')
    const db = props.database.replace(/'/g, "''")
    const table = props.table.replace(/'/g, "''")
    const [colRows, create, status, indexRows, triggerRows, fkRows] = await Promise.all([
      withTimeout(
        api.executeSql(
          cfg,
          `SELECT COLUMN_NAME, COLUMN_TYPE, IS_NULLABLE, COLUMN_KEY, COLUMN_DEFAULT, EXTRA, COLUMN_COMMENT,
                  CHARACTER_SET_NAME, COLLATION_NAME, GENERATION_EXPRESSION
           FROM information_schema.COLUMNS
           WHERE TABLE_SCHEMA = '${db}' AND TABLE_NAME = '${table}'
           ORDER BY ORDINAL_POSITION`,
        ),
        10000,
        '加载字段超时',
      ).catch(() => null),
      withTimeout(api.getTableDdl(cfg, props.table), 10000, '加载 DDL 超时').catch(() => ''),
      withTimeout(
        api.executeSql(cfg, `SHOW TABLE STATUS LIKE '${props.table.replace(/'/g, "''")}'`),
        10000,
        '加载表信息超时',
      ).catch(() => null),
      withTimeout(api.executeSql(cfg, `SHOW INDEX FROM \`${ident}\``), 10000, '加载索引超时').catch(() => null),
      withTimeout(api.executeSql(cfg, `SHOW TRIGGERS FROM \`${props.database.replace(/`/g, '``')}\``), 10000, '加载触发器超时').catch(() => null),
      withTimeout(
        api.executeSql(
          cfg,
          `SELECT kcu.CONSTRAINT_NAME, kcu.COLUMN_NAME, kcu.REFERENCED_TABLE_NAME, kcu.REFERENCED_COLUMN_NAME,
                  rc.UPDATE_RULE, rc.DELETE_RULE
           FROM information_schema.KEY_COLUMN_USAGE kcu
           LEFT JOIN information_schema.REFERENTIAL_CONSTRAINTS rc
             ON rc.CONSTRAINT_SCHEMA = kcu.CONSTRAINT_SCHEMA
            AND rc.CONSTRAINT_NAME = kcu.CONSTRAINT_NAME
            AND rc.TABLE_NAME = kcu.TABLE_NAME
           WHERE kcu.TABLE_SCHEMA = '${db}'
             AND kcu.TABLE_NAME = '${table}'
             AND kcu.REFERENCED_TABLE_NAME IS NOT NULL
           ORDER BY kcu.ORDINAL_POSITION`,
        ),
        10000,
        '加载外键超时',
      ).catch(() => null),
    ])
    let defs = records(colRows).map(fromInfoRow)
    if (!defs.length) {
      const cols = await withTimeout(api.listColumns(cfg, props.table), 10000, '加载字段超时')
      defs = cols.map((col) => {
        const parsed = parseColumnType(col.column_type || '')
        const extra = (col.extra || '').toLowerCase()
        return newColumn({
          name: col.name,
          type: parsed.type,
          length: parsed.length,
          scale: parsed.scale,
          nullable: col.nullable,
          primaryKey: (col.key || '').toUpperCase() === 'PRI',
          autoIncrement: extra.includes('auto_increment'),
          unsigned: parsed.unsigned,
          zerofill: parsed.zerofill,
          onUpdateCurrentTimestamp: extra.includes('on update'),
          virtual: extra.includes('generated'),
          generatedStored: extra.includes('stored generated'),
          defaultValue: sqlBlank(col.default),
          comment: col.comment ?? '',
        })
      })
    }
    columns.value = defs
    original.value = snapshotColumns(defs)
    selectedColId.value = defs[0]?.id || ''
    ddl.value = create
    const statusRow = records(status)[0]
    const meta: TableMetaDef = {
      comment: statusRow ? pick(statusRow, ['Comment']) : '',
      engine: statusRow ? pick(statusRow, ['Engine']) || 'InnoDB' : 'InnoDB',
      collation: statusRow ? pick(statusRow, ['Collation']) : '',
      charset: '',
    }
    meta.charset = meta.collation.split('_')[0] || 'utf8mb4'
    tableComment.value = meta.comment
    engine.value = meta.engine
    collation.value = meta.collation
    charset.value = meta.charset
    originalMeta.value = { ...meta }
    const nextIndexes = groupIndexes(records(indexRows))
    indexes.value = nextIndexes.map((item) => ({ ...item }))
    originalIndexes.value = nextIndexes.map((item) => ({ ...item }))
    const nextFks = groupFks(records(fkRows))
    fks.value = nextFks.map((item) => ({ ...item }))
    originalFks.value = nextFks.map((item) => ({ ...item }))
    const triggerRecs = records(triggerRows).filter((row) => pick(row, ['Table']) === props.table)
    const loadedTriggers: TableTriggerDef[] = []
    for (const row of triggerRecs) {
      const name = pick(row, ['Trigger'])
      const createSql = name ? await api.getObjectDdl(cfg, 'trigger', name).catch(() => '') : ''
      loadedTriggers.push(
        newTrigger({
          name,
          timing: pick(row, ['Timing']) || 'BEFORE',
          event: pick(row, ['Event']) || 'INSERT',
          statement: parseTriggerBody(createSql, pick(row, ['Statement'])),
        }),
      )
    }
    triggers.value = loadedTriggers.map((item) => ({ ...item }))
    originalTriggers.value = loadedTriggers.map((item) => ({ ...item }))
  } catch (e) {
    message.error(String(e))
  } finally {
    loading.value = false
  }
}

const nextMeta = computed<TableMetaDef>(() => ({
  comment: tableComment.value,
  engine: engine.value,
  charset: charset.value,
  collation: collation.value,
}))

const designSql = computed(() => {
  try {
    if (props.creating) {
      return buildCreateTableFullScript({
        table: tableName.value,
        comment: tableComment.value,
        engine: engine.value,
        charset: charset.value,
        columns: columns.value,
        indexes: indexes.value,
        fks: fks.value,
        triggers: triggers.value,
      })
    }
    return buildTableDesignScript({
      table: props.table,
      originalCols: original.value,
      nextCols: columns.value,
      originalMeta: originalMeta.value,
      nextMeta: nextMeta.value,
      originalIndexes: originalIndexes.value,
      nextIndexes: indexes.value,
      originalFks: originalFks.value,
      nextFks: fks.value,
      originalTriggers: originalTriggers.value,
      nextTriggers: triggers.value,
    })
  } catch (e) {
    return `-- ${String(e)}`
  }
})

const dirty = computed(() => !!designSql.value && !designSql.value.startsWith('--'))

const selectedCol = computed(() => columns.value.find((c) => c.id === selectedColId.value) ?? columns.value[0] ?? null)

function deleteField() {
  const col = selectedCol.value
  if (!col) return
  const index = columns.value.findIndex((c) => c.id === col.id)
  removeColumn(col.id)
  selectedColId.value = columns.value[Math.min(index, columns.value.length - 1)]?.id || ''
}

function togglePk() {
  const col = selectedCol.value
  if (!col) return
  col.primaryKey = !col.primaryKey
  if (col.primaryKey) {
    col.nullable = false
    if (col.defaultValue.trim().toUpperCase() === 'NULL') col.defaultValue = ''
  }
}

function moveSelected(delta: number) {
  const col = selectedCol.value
  if (!col) return
  moveColumn(col.id, delta)
  void revealField(col.id)
}

function setNotNull(col: TableColumnDef, notNull: boolean) {
  col.nullable = !notNull
  if (notNull && col.defaultValue.trim().toUpperCase() === 'NULL') col.defaultValue = ''
}

function addColumn(at = columns.value.length) {
  const col = newColumn({ type: 'VARCHAR', length: '255' })
  columns.value.splice(at, 0, col)
  void revealField(col.id, true)
}

function removeColumn(id: string) {
  if (columns.value.length <= 1) {
    message.warning('至少保留一个字段')
    return
  }
  columns.value = columns.value.filter((c) => c.id !== id)
}

function moveColumn(id: string, delta: number) {
  const index = columns.value.findIndex((c) => c.id === id)
  const next = index + delta
  if (index < 0 || next < 0 || next >= columns.value.length) return
  const copy = columns.value.slice()
  const [item] = copy.splice(index, 1)
  copy.splice(next, 0, item)
  columns.value = copy
}

async function save() {
  if (!props.cfg) return
  if (props.creating && !tableName.value.trim()) {
    message.warning('请填写表名')
    return
  }
  if (!dirty.value) {
    message.info('没有需要保存的修改')
    return
  }
  saving.value = true
  try {
    await withTimeout(api.executeSqlScript({ ...props.cfg, database: props.database }, designSql.value), 30000, '保存超时')
    if (props.creating) {
      const name = tableName.value.trim()
      message.success('表已创建')
      emit('created', name)
      emit('saved')
      return
    }
    message.success('表结构已更新')
    emit('saved')
    await load()
  } catch (e) {
    message.error(String(e))
  } finally {
    saving.value = false
  }
}

const previewSql = computed(() => (designSql.value || ddl.value || '').trim())

async function copySql() {
  const text = previewSql.value
  if (!text) return
  try {
    await navigator.clipboard.writeText(text)
    message.success('已复制 SQL', { duration: 1200 })
  } catch {
    try {
      const el = document.createElement('textarea')
      el.value = text
      el.style.position = 'fixed'
      el.style.left = '-9999px'
      document.body.appendChild(el)
      el.select()
      document.execCommand('copy')
      document.body.removeChild(el)
      message.success('已复制 SQL', { duration: 1200 })
    } catch {
      message.error('复制失败')
    }
  }
}

defineExpose({ save })

onMounted(() => {
  void load()
})

watch(
  () => [props.cfg?.host, props.database, props.table, props.creating],
  () => {
    void load()
  },
)
</script>

<template>
  <div class="design-wrap">
    <div class="design-head">
      <div class="crumb">
        <span class="table-mark"><NIcon size="15"><GridOutline /></NIcon></span>
        <span>{{ connectionName }}</span>
        <NIcon size="12"><ChevronForwardOutline /></NIcon>
        <span>{{ database }}</span>
        <NIcon size="12"><ChevronForwardOutline /></NIcon>
        <NInput
          v-if="creating"
          v-model:value="tableName"
          size="small"
          class="table-name-input"
          placeholder="表名"
        />
        <strong v-else>{{ table }}</strong>
      </div>
      <div class="head-actions">
        <NButton v-if="!creating" size="small" quaternary @click="emit('viewData')">
          <template #icon><NIcon><EyeOutline /></NIcon></template>
          查看数据
        </NButton>
        <NButton v-if="!creating" size="small" quaternary :loading="loading" @click="load">
          <template #icon><NIcon><RefreshOutline /></NIcon></template>
          刷新结构
        </NButton>
        <NButton size="small" quaternary :disabled="!previewSql" @click="copySql">
          <template #icon><NIcon><CopyOutline /></NIcon></template>
          复制 SQL
        </NButton>
        <span class="separator" />
        <NButton size="small" type="primary" :loading="saving" :disabled="!dirty" @click="save">
          <template #icon><NIcon><SaveOutline /></NIcon></template>
          保存
        </NButton>
      </div>
    </div>

    <div class="design-card">
      <NSpin :show="loading" class="design-spin">
        <NTabs v-model:value="pane" type="line" size="small" class="design-tabs">
          <NTabPane name="fields">
            <template #tab>字段<span class="tab-count">{{ columns.length }}</span></template>
            <div class="fields-pane">
              <div class="nav-toolbar">
                <NButton size="small" secondary type="primary" @click="addColumn()">
                  <template #icon><NIcon><AddOutline /></NIcon></template>添加字段
                </NButton>
                <NButton size="small" quaternary :disabled="selectedIndex < 0" @click="addColumn(selectedIndex)">
                  <template #icon><NIcon><EnterOutline /></NIcon></template>插入字段
                </NButton>
                <NButton size="small" quaternary class="remove-field" :disabled="columns.length <= 1" @click="deleteField">
                  <template #icon><NIcon><TrashOutline /></NIcon></template>删除字段
                </NButton>
                <span class="separator" />
                <NButton size="small" quaternary :aria-pressed="!!selectedCol?.primaryKey"
                  :type="selectedCol?.primaryKey ? 'primary' : 'default'" @click="togglePk">
                  <template #icon><NIcon><KeyOutline /></NIcon></template>主键
                </NButton>
                <span class="separator" />
                <NButton size="small" quaternary :disabled="selectedIndex <= 0" @click="moveSelected(-1)">
                  <template #icon><NIcon><ArrowUpOutline /></NIcon></template>上移
                </NButton>
                <NButton size="small" quaternary :disabled="selectedIndex >= columns.length - 1" @click="moveSelected(1)">
                  <template #icon><NIcon><ArrowDownOutline /></NIcon></template>下移
                </NButton>
                <NSelect class="field-jump" size="small" filterable :value="null" :options="fieldOptions"
                  placeholder="定位字段" @update:value="(id: string) => revealField(id)" />
              </div>
              <div ref="fieldGrid" class="table-card">
                <table class="design-table">
                  <colgroup>
                    <col class="col-idx" />
                    <col class="field-name-col" />
                    <col class="field-type-col" />
                    <col class="col-len" />
                    <col class="col-scale" />
                    <col class="col-flag" />
                    <col class="col-flag" />
                    <col class="col-key" />
                    <col class="col-comment" />
                  </colgroup>
                  <thead>
                    <tr>
                      <th class="center">#</th>
                      <th>字段名</th>
                      <th>数据类型</th>
                      <th>长度</th>
                      <th>小数位</th>
                      <th class="center">非空</th>
                      <th class="center">虚拟</th>
                      <th class="center">键</th>
                      <th>注释</th>
                    </tr>
                  </thead>
                  <tbody>
                    <tr
                      v-for="(col, index) in columns"
                      :key="col.id"
                      :class="{ active: selectedColId === col.id }"
                      @mousedown="selectedColId = col.id"
                      @focusin="selectedColId = col.id"
                    >
                      <td class="center idx-cell">{{ index + 1 }}</td>
                      <td><NInput v-model:value="col.name" size="small" placeholder="字段名" class="field-name" /></td>
                      <td>
                        <div class="type-cell">
                          <span class="type-mark" :style="{ color: typeColor(col.type) }">
                            <NIcon v-if="/date|time|year/i.test(col.type)" size="14"><TimeOutline /></NIcon>
                            <template v-else>{{ isNumericType(col.type) ? '#' : /char|text|enum|set/i.test(col.type) ? 'Aa' : '{}' }}</template>
                          </span>
                          <NSelect
                            size="small"
                            :value="col.type"
                            :options="typeOptions"
                            :consistent-menu-width="false"
                            @update:value="(v: string) => onTypeChange(col, v)"
                          />
                        </div>
                      </td>
                      <td>
                        <NInput v-model:value="col.length" size="small" placeholder="—" :disabled="!typeHasLength(col.type)" />
                      </td>
                      <td>
                        <NInput v-model:value="col.scale" size="small" placeholder="—" :disabled="!typeHasScale(col.type)" />
                      </td>
                      <td class="center">
                        <NCheckbox :checked="!col.nullable" @update:checked="(v: boolean) => setNotNull(col, v)" />
                      </td>
                      <td class="center">
                        <NCheckbox v-model:checked="col.virtual" />
                      </td>
                      <td class="center">
                        <span v-if="col.primaryKey" class="pk-badge"><NIcon size="12"><KeyOutline /></NIcon>PK</span>
                      </td>
                      <td><NInput v-model:value="col.comment" size="small" placeholder="—" /></td>
                    </tr>
                  </tbody>
                </table>
              </div>
              <div v-if="selectedCol" class="field-inspector">
                <div class="inspector-title">
                  <NIcon size="15"><OptionsOutline /></NIcon>字段属性
                  <span class="separator" />
                  <strong>{{ selectedCol.name || '未命名' }}</strong>
                  <span class="inspector-type" :style="{ color: typeColor(selectedCol.type) }">{{ selectedCol.type }}</span>
                </div>
                <div class="inspector-grid">
                  <label class="inspector-item">
                    <span>默认值</span>
                    <NSelect
                      size="small"
                      filterable
                      tag
                      :value="selectedCol.defaultValue"
                      :options="defaultOptions"
                      placeholder="无默认值"
                      @update:value="(v: string) => { selectedCol.defaultValue = v || '' }"
                    />
                  </label>
                  <div class="inspector-flags">
                    <NCheckbox v-model:checked="selectedCol.autoIncrement" :disabled="!isIntegerType(selectedCol.type)">自动递增</NCheckbox>
                    <NCheckbox v-model:checked="selectedCol.unsigned" :disabled="!isNumericType(selectedCol.type)">无符号</NCheckbox>
                    <NCheckbox v-model:checked="selectedCol.zerofill" :disabled="!isNumericType(selectedCol.type)">填充零</NCheckbox>
                    <NCheckbox v-model:checked="selectedCol.onUpdateCurrentTimestamp" :disabled="!isTimeType(selectedCol.type)">自动更新时间</NCheckbox>
                  </div>
                </div>
              </div>
            </div>
          </NTabPane>
          <NTabPane name="indexes">
            <template #tab>索引<span class="tab-count">{{ indexes.length }}</span></template>
            <div class="pane-toolbar">
              <NButton size="small" quaternary @click="indexes.push(newIndex())">添加索引</NButton>
            </div>
            <div class="table-fill">
              <table class="design-table">
                <thead>
                  <tr>
                    <th>索引名</th>
                    <th>字段</th>
                    <th>唯一</th>
                    <th>类型</th>
                    <th>注释</th>
                    <th></th>
                  </tr>
                </thead>
                <tbody>
                  <tr v-for="item in indexes" :key="item.id">
                    <td><NInput v-model:value="item.name" size="small" :disabled="item.primary" /></td>
                    <td><NInput v-model:value="item.columns" size="small" :disabled="item.primary" placeholder="col1,col2" /></td>
                    <td class="center"><NCheckbox v-model:checked="item.unique" :disabled="item.primary" /></td>
                    <td><NSelect v-model:value="item.type" size="small" :options="indexTypeOptions" :disabled="item.primary" /></td>
                    <td><NInput v-model:value="item.comment" size="small" :disabled="item.primary" /></td>
                    <td>
                      <NButton v-if="!item.primary" quaternary size="tiny" @click="indexes = indexes.filter((i) => i.id !== item.id)">删除</NButton>
                    </td>
                  </tr>
                </tbody>
              </table>
            </div>
          </NTabPane>
          <NTabPane name="fks" tab="外键">
            <div class="pane-toolbar">
              <NButton size="small" quaternary @click="fks.push(newFk())">添加外键</NButton>
            </div>
            <div class="table-fill">
              <table class="design-table">
                <thead>
                  <tr>
                    <th>约束名</th>
                    <th>字段</th>
                    <th>引用表</th>
                    <th>引用字段</th>
                    <th>删除时</th>
                    <th>更新时</th>
                    <th></th>
                  </tr>
                </thead>
                <tbody>
                  <tr v-for="item in fks" :key="item.id">
                    <td><NInput v-model:value="item.name" size="small" /></td>
                    <td><NInput v-model:value="item.columns" size="small" /></td>
                    <td><NSelect v-model:value="item.refTable" size="small" filterable tag :options="tableOptions" /></td>
                    <td><NInput v-model:value="item.refColumns" size="small" /></td>
                    <td><NSelect v-model:value="item.onDelete" size="small" :options="fkActionOptions" /></td>
                    <td><NSelect v-model:value="item.onUpdate" size="small" :options="fkActionOptions" /></td>
                    <td>
                      <NButton quaternary size="tiny" @click="fks = fks.filter((i) => i.id !== item.id)">删除</NButton>
                    </td>
                  </tr>
                </tbody>
              </table>
            </div>
          </NTabPane>
          <NTabPane name="checks" tab="检查">
            <div class="empty">检查约束请在 SQL 预览中核对后保存。当前版本随字段/索引/外键一并提交。</div>
          </NTabPane>
          <NTabPane name="triggers" tab="触发器">
            <div class="pane-toolbar">
              <NButton size="small" quaternary @click="triggers.push(newTrigger({ name: `${table}_bi` }))">添加触发器</NButton>
            </div>
            <div class="table-fill trigger-list">
              <div v-for="item in triggers" :key="item.id" class="trigger-card">
                <div class="trigger-row">
                  <NInput v-model:value="item.name" size="small" placeholder="名称" style="width: 220px" />
                  <NSelect v-model:value="item.timing" size="small" :options="timingOptions" style="width: 120px" />
                  <NSelect v-model:value="item.event" size="small" :options="eventOptions" style="width: 120px" />
                  <NButton quaternary size="tiny" @click="triggers = triggers.filter((i) => i.id !== item.id)">删除</NButton>
                </div>
                <NInput v-model:value="item.statement" type="textarea" :autosize="{ minRows: 4, maxRows: 12 }" />
              </div>
              <div v-if="!triggers.length" class="empty">暂无触发器</div>
            </div>
          </NTabPane>
          <NTabPane name="options" tab="选项">
            <div class="options-grid">
              <label>存储引擎 <NSelect v-model:value="engine" size="small" :options="engineOptions" style="width: 200px" /></label>
              <label>字符集 <NSelect v-model:value="charset" size="small" :options="charsetOptions" filterable tag style="width: 200px" /></label>
              <label>排序规则 <NSelect v-model:value="collation" size="small" :options="collationOptions" filterable tag clearable placeholder="选择或输入排序规则" style="width: 260px" /></label>
            </div>
          </NTabPane>
          <NTabPane name="comment" tab="注释">
            <NInput v-model:value="tableComment" type="textarea" :autosize="{ minRows: 6, maxRows: 16 }" placeholder="表注释" />
          </NTabPane>
          <NTabPane name="sql" tab="SQL 预览">
            <div class="sql-pane">
              <div class="sql-pane-bar">
                <NButton size="tiny" tertiary :disabled="!previewSql" @click="copySql">
                  <template #icon><NIcon><CopyOutline /></NIcon></template>
                  复制
                </NButton>
              </div>
              <pre class="ddl">{{ previewSql || '暂无变更' }}</pre>
            </div>
          </NTabPane>
        </NTabs>
      </NSpin>
    </div>
  </div>
</template>

<style scoped>
.design-wrap {
  container-type: inline-size;
  min-width: 0;
  flex: 1 1 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--xb-surface);
}

.design-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 10px 12px 2px;
  flex-wrap: wrap;
}

.crumb {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 13px;
  color: var(--xb-text-secondary);
}

.crumb strong {
  color: var(--xb-text);
}

.table-name-input {
  width: 180px;
}

.head-actions,
.nav-toolbar,
.trigger-row {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.table-mark, .type-mark, .tab-count {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: 5px;
}

.table-mark {
  width: 26px;
  height: 26px;
  color: var(--xb-primary);
  background: var(--xb-primary-soft);
  margin-right: 3px;
}

.crumb > .n-icon { color: var(--xb-text-muted); }
.crumb strong { font-size: 15px; }
.head-actions, .nav-toolbar { gap: 2px; }
.head-actions { margin-left: auto; }
.separator {
  height: 14px;
  width: 1px;
  background: var(--xb-border);
  margin: 0 6px;
}

.tab-count {
  padding: 0 5px;
  margin-left: 6px;
  font: 600 11px/17px ui-monospace, monospace;
  background: color-mix(in srgb, currentColor 9%, transparent);
}

.nav-toolbar :deep(.n-button), .head-actions :deep(.n-button) {
  font-size: 12px;
  padding: 0 9px;
}
.nav-toolbar .remove-field:hover { color: #dc4545; }
.nav-toolbar .field-jump { width: 150px; margin-left: auto; }
.design-tabs :deep(.n-tab-pane) { padding-top: 8px; }

.design-card {
  flex: 1 1 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  padding: 0 12px 8px;
}

.design-spin,
.design-tabs {
  flex: 1 1 0;
  min-height: 0;
  height: 100%;
  display: flex;
  flex-direction: column;
}

.design-spin :deep(.n-spin-container),
.design-spin :deep(.n-spin-content),
.design-tabs :deep(.n-tabs-pane-wrapper),
.design-tabs :deep(.n-tab-pane) {
  height: 100%;
  display: flex;
  flex-direction: column;
  min-height: 0;
}

.fields-pane {
  flex: 1 1 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.pane-toolbar {
  padding: 6px 0;
}

.table-fill,
.table-card {
  flex: 1 1 0;
  min-height: 0;
  overflow: auto;
}

.table-card {
  border: 1px solid var(--xb-border, var(--n-border-color));
  border-radius: 7px;
  overscroll-behavior: none;
  scroll-padding-top: 34px;
  background: var(--xb-surface, #fff);
}

.design-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 12px;
  background: transparent;
  color-scheme: inherit;
  table-layout: fixed;
}

.table-card .design-table {
  min-width: 760px;
  border-collapse: separate;
  border-spacing: 0;
}
.col-idx { width: 40px; }
.field-name-col { width: 21%; }
.field-type-col { width: 162px; }
.col-len { width: 76px; }
.col-scale { width: 66px; }
.col-flag { width: 52px; }
.col-key { width: 56px; }

.design-table th,
.design-table td {
  padding: 6px 8px;
  border-bottom: 1px solid var(--xb-border-soft, var(--n-border-color));
  vertical-align: middle;
  background: transparent;
}

.design-table th {
  position: sticky;
  top: 0;
  z-index: 1;
  font-weight: 600;
  color: var(--xb-text-secondary);
  text-align: left;
  white-space: nowrap;
  background: var(--xb-surface-inset, #fafafa);
}

.design-table tbody tr:hover td {
  background: var(--xb-surface-inset);
}

.design-table tr.active td {
  background: color-mix(in srgb, var(--xb-primary, #111) 6%, transparent);
}

.idx-cell {
  color: var(--xb-text-muted);
  font-variant-numeric: tabular-nums;
}

.design-table .center { text-align: center; }
.table-card th { padding: 7px 10px; }
.table-card td { padding: 3px; }
.table-card tr > :not(:last-child) { border-right: 1px solid var(--xb-border-soft); }
.table-card .active .idx-cell { color: var(--xb-primary); font-weight: 600; }
.table-card :deep(.n-input), .type-cell :deep(.n-base-selection-label) {
  background: transparent;
  font-size: 13px;
}
.table-card :deep(.n-input .n-input-wrapper) { padding: 0 7px; }
.table-card :deep(.n-input:not(:hover, :focus-within) .n-input__border),
.table-card :deep(.n-input.n-input--disabled .n-input__border),
.type-cell :deep(.n-base-selection:not(:hover, :focus-within) .n-base-selection__border) {
  opacity: 0;
}
.table-card :deep(.n-input:not(.n-input--disabled):is(:hover, :focus-within)),
.type-cell :deep(.n-base-selection:is(:hover, :focus-within) .n-base-selection-label) {
  background: var(--xb-surface);
}
.field-name :deep(input), .type-cell :deep(.n-base-selection-label), .inspector-title strong {
  font-family: ui-monospace, monospace;
  font-size: 12px;
  font-weight: 500;
}
.type-cell { display: flex; align-items: center; padding-left: 6px; }
.type-cell :deep(.n-select) { min-width: 0; flex: 1; }
.type-mark {
  width: 21px;
  height: 19px;
  background: color-mix(in srgb, currentColor 10%, transparent);
  font: 600 11px/1 ui-monospace, monospace;
}
.pk-badge {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  border-radius: 4px;
  background: color-mix(in srgb, #d97706 12%, transparent);
  color: color-mix(in srgb, #ea930b 75%, var(--xb-text));
  font: 600 10px/18px ui-monospace, monospace;
  padding: 0 4px;
}

.field-inspector {
  flex-shrink: 0;
  padding: 9px 12px;
  border: 1px solid var(--xb-border, var(--n-border-color));
  border-radius: 7px;
  background: var(--xb-surface-inset, #fafafa);
}

.inspector-title {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 7px;
  font-size: 12px;
  color: var(--xb-text-secondary);
}

.inspector-title strong {
  color: var(--xb-text);
  font-size: 13px;
}

.inspector-type {
  background: color-mix(in srgb, currentColor 9%, transparent);
  border-radius: 4px;
  padding: 1px 5px;
  font-size: 11px;
  font-weight: 650;
}

.inspector-grid {
  display: grid;
  grid-template-columns: minmax(240px, 320px) minmax(0, 1fr);
  gap: 12px 24px;
  align-items: center;
}

.inspector-item {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
  font-size: 12px;
  color: var(--xb-text-secondary);
}

.inspector-item :deep(.n-select) {
  flex: 1 1 0;
  min-width: 0;
}

.inspector-flags {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 4px 16px;
}

@container (max-width: 710px) {
  .inspector-grid {
    grid-template-columns: 1fr;
  }
}

.options-grid {
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 12px 4px;
  max-width: 520px;
}

.options-grid label {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  font-size: 12px;
  color: var(--xb-text-secondary);
}

.sql-pane {
  display: flex;
  flex-direction: column;
  min-height: 0;
  height: 100%;
}

.sql-pane-bar {
  display: flex;
  justify-content: flex-end;
  padding: 0 0 6px;
}

.ddl {
  margin: 0;
  padding: 8px 4px;
  font-size: 12px;
  line-height: 1.5;
  font-family: 'Cascadia Code', 'JetBrains Mono', Consolas, monospace;
  white-space: pre-wrap;
  overflow: auto;
}

.trigger-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.trigger-card {
  border: 1px solid var(--n-border-color);
  border-radius: 8px;
  padding: 8px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.empty {
  padding: 24px;
  color: var(--xb-text-secondary);
}
</style>

