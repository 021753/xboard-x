import { buildAlterTableSql, buildCreateTableSql, escapeIdent, type TableColumnDef } from '@/utils/buildCreateTableSql'

export interface TableMetaDef {
  comment: string
  engine: string
  charset: string
  collation: string
}

export interface TableIndexDef {
  id: string
  name: string
  columns: string
  unique: boolean
  type: string
  comment: string
  primary: boolean
}

export interface TableFkDef {
  id: string
  name: string
  columns: string
  refTable: string
  refColumns: string
  onDelete: string
  onUpdate: string
}

export interface TableTriggerDef {
  id: string
  name: string
  timing: string
  event: string
  statement: string
}

export function newIndex(partial?: Partial<TableIndexDef>): TableIndexDef {
  return {
    id: crypto.randomUUID(),
    name: '',
    columns: '',
    unique: false,
    type: 'BTREE',
    comment: '',
    primary: false,
    ...partial,
  }
}

export function newFk(partial?: Partial<TableFkDef>): TableFkDef {
  return {
    id: crypto.randomUUID(),
    name: '',
    columns: '',
    refTable: '',
    refColumns: '',
    onDelete: 'RESTRICT',
    onUpdate: 'RESTRICT',
    ...partial,
  }
}

export function newTrigger(partial?: Partial<TableTriggerDef>): TableTriggerDef {
  return {
    id: crypto.randomUUID(),
    name: '',
    timing: 'BEFORE',
    event: 'INSERT',
    statement: 'BEGIN\n\nEND',
    ...partial,
  }
}

function identList(raw: string) {
  return raw
    .split(',')
    .map((part) => part.trim().replace(/^`|`$/g, ''))
    .filter(Boolean)
    .map((name) => escapeIdent(name))
    .join(', ')
}

function sameIndex(a: TableIndexDef, b: TableIndexDef) {
  return (
    a.name.trim() === b.name.trim() &&
    a.columns.replace(/\s+/g, '') === b.columns.replace(/\s+/g, '') &&
    a.unique === b.unique &&
    a.type.toUpperCase() === b.type.toUpperCase() &&
    a.comment.trim() === b.comment.trim()
  )
}

function sameFk(a: TableFkDef, b: TableFkDef) {
  return (
    a.name.trim() === b.name.trim() &&
    a.columns.replace(/\s+/g, '') === b.columns.replace(/\s+/g, '') &&
    a.refTable.trim() === b.refTable.trim() &&
    a.refColumns.replace(/\s+/g, '') === b.refColumns.replace(/\s+/g, '') &&
    a.onDelete.toUpperCase() === b.onDelete.toUpperCase() &&
    a.onUpdate.toUpperCase() === b.onUpdate.toUpperCase()
  )
}

function sameTrigger(a: TableTriggerDef, b: TableTriggerDef) {
  return (
    a.name.trim() === b.name.trim() &&
    a.timing.toUpperCase() === b.timing.toUpperCase() &&
    a.event.toUpperCase() === b.event.toUpperCase() &&
    a.statement.trim() === b.statement.trim()
  )
}

function addIndexSql(index: TableIndexDef) {
  const cols = identList(index.columns)
  if (!cols) return ''
  const name = index.name.trim() || `idx_${index.columns.replace(/[^\w]+/g, '_')}`
  const kind = index.unique ? 'UNIQUE INDEX' : index.type.toUpperCase() === 'FULLTEXT' ? 'FULLTEXT INDEX' : index.type.toUpperCase() === 'SPATIAL' ? 'SPATIAL INDEX' : 'INDEX'
  const using = ['BTREE', 'HASH'].includes(index.type.toUpperCase()) ? ` USING ${index.type.toUpperCase()}` : ''
  const comment = index.comment.trim() ? ` COMMENT '${index.comment.replace(/'/g, "''")}'` : ''
  return `ADD ${kind} ${escapeIdent(name)} (${cols})${using}${comment}`
}

function addFkSql(fk: TableFkDef) {
  const cols = identList(fk.columns)
  const refCols = identList(fk.refColumns)
  if (!cols || !fk.refTable.trim() || !refCols) return ''
  const name = fk.name.trim() || `fk_${fk.columns.replace(/[^\w]+/g, '_')}`
  return `ADD CONSTRAINT ${escapeIdent(name)} FOREIGN KEY (${cols}) REFERENCES ${escapeIdent(fk.refTable.trim())} (${refCols}) ON DELETE ${fk.onDelete || 'RESTRICT'} ON UPDATE ${fk.onUpdate || 'RESTRICT'}`
}

export function buildTableOptionsSql(table: string, original: TableMetaDef, next: TableMetaDef) {
  const ops: string[] = []
  if (original.engine !== next.engine && next.engine) ops.push(`ENGINE=${next.engine}`)
  if (original.charset !== next.charset && next.charset) ops.push(`DEFAULT CHARSET=${next.charset}`)
  if (original.collation !== next.collation && next.collation) ops.push(`COLLATE=${next.collation}`)
  if (original.comment !== next.comment) ops.push(`COMMENT='${next.comment.replace(/\\/g, '\\\\').replace(/'/g, "''")}'`)
  if (!ops.length) return ''
  return `ALTER TABLE ${escapeIdent(table)}\n  ${ops.join(',\n  ')}`
}

export function buildIndexAlterOps(original: TableIndexDef[], next: TableIndexDef[]) {
  const orig = original.filter((i) => !i.primary)
  const cols = next.filter((i) => !i.primary && (i.name.trim() || i.columns.trim()))
  const origById = new Map(orig.map((i) => [i.id, i]))
  const nextIds = new Set(cols.map((i) => i.id))
  const drop: string[] = []
  const add: string[] = []
  for (const item of orig) {
    if (!nextIds.has(item.id)) drop.push(`DROP INDEX ${escapeIdent(item.name)}`)
  }
  for (const item of cols) {
    const prev = origById.get(item.id)
    const sql = addIndexSql(item)
    if (!sql) continue
    if (!prev) add.push(sql)
    else if (!sameIndex(prev, item)) {
      drop.push(`DROP INDEX ${escapeIdent(prev.name)}`)
      add.push(sql)
    }
  }
  return { drop, add }
}

export function buildFkAlterOps(original: TableFkDef[], next: TableFkDef[]) {
  const orig = original.filter((i) => i.name.trim() || i.columns.trim())
  const cols = next.filter((i) => i.columns.trim())
  const origById = new Map(orig.map((i) => [i.id, i]))
  const nextIds = new Set(cols.map((i) => i.id))
  const drop: string[] = []
  const add: string[] = []
  for (const item of orig) {
    if (!nextIds.has(item.id) && item.name.trim()) drop.push(`DROP FOREIGN KEY ${escapeIdent(item.name)}`)
  }
  for (const item of cols) {
    const prev = origById.get(item.id)
    const sql = addFkSql(item)
    if (!sql) continue
    if (!prev) add.push(sql)
    else if (!sameFk(prev, item)) {
      if (prev.name.trim()) drop.push(`DROP FOREIGN KEY ${escapeIdent(prev.name)}`)
      add.push(sql)
    }
  }
  return { drop, add }
}

export function buildTriggerSql(table: string, original: TableTriggerDef[], next: TableTriggerDef[]) {
  const stmts: string[] = []
  const origById = new Map(original.map((i) => [i.id, i]))
  const nextIds = new Set(next.map((i) => i.id))
  for (const item of original) {
    if (!nextIds.has(item.id) && item.name.trim()) stmts.push(`DROP TRIGGER IF EXISTS ${escapeIdent(item.name)}`)
  }
  for (const item of next) {
    const name = item.name.trim()
    if (!name) continue
    const prev = origById.get(item.id)
    if (prev && sameTrigger(prev, item)) continue
    if (prev?.name.trim()) stmts.push(`DROP TRIGGER IF EXISTS ${escapeIdent(prev.name)}`)
    const body = item.statement.trim() || 'BEGIN\nEND'
    stmts.push(
      `CREATE TRIGGER ${escapeIdent(name)} ${item.timing.toUpperCase()} ${item.event.toUpperCase()} ON ${escapeIdent(table)} FOR EACH ROW\n${body}`,
    )
  }
  return stmts
}

export function buildCreateTableFullScript(input: {
  table: string
  comment: string
  engine: string
  charset: string
  columns: TableColumnDef[]
  indexes: TableIndexDef[]
  fks: TableFkDef[]
  triggers: TableTriggerDef[]
}) {
  const table = input.table.trim()
  const create = buildCreateTableSql({
    tableName: table,
    tableComment: input.comment,
    engine: input.engine,
    charset: input.charset,
    columns: input.columns,
  })
  const stmts = [create]
  for (const index of input.indexes.filter((item) => !item.primary && item.columns.trim())) {
    const sql = addIndexSql(index)
    if (sql) stmts.push(`ALTER TABLE ${escapeIdent(table)}\n  ${sql}`)
  }
  for (const fk of input.fks.filter((item) => item.columns.trim() && item.refTable.trim())) {
    const sql = addFkSql(fk)
    if (sql) stmts.push(`ALTER TABLE ${escapeIdent(table)}\n  ${sql}`)
  }
  stmts.push(...buildTriggerSql(table, [], input.triggers))
  return stmts.filter(Boolean).join(';\n') + (stmts.length ? ';' : '')
}

export function buildTableDesignScript(input: {
  table: string
  originalCols: TableColumnDef[]
  nextCols: TableColumnDef[]
  originalMeta: TableMetaDef
  nextMeta: TableMetaDef
  originalIndexes: TableIndexDef[]
  nextIndexes: TableIndexDef[]
  originalFks: TableFkDef[]
  nextFks: TableFkDef[]
  originalTriggers: TableTriggerDef[]
  nextTriggers: TableTriggerDef[]
}) {
  const table = input.table.trim()
  const fk = buildFkAlterOps(input.originalFks, input.nextFks)
  const idx = buildIndexAlterOps(input.originalIndexes, input.nextIndexes)
  const colSql = buildAlterTableSql(table, input.originalCols, input.nextCols)
  const optSql = buildTableOptionsSql(table, input.originalMeta, input.nextMeta)
  const alterOps = [
    ...fk.drop,
    ...idx.drop,
    ...(colSql ? colSql.replace(/^ALTER TABLE[^\n]+\n\s*/i, '').split(/,\n\s*/) : []),
    ...idx.add,
    ...fk.add,
  ].filter(Boolean)

  const statements: string[] = []
  if (alterOps.length) statements.push(`ALTER TABLE ${escapeIdent(table)}\n  ${alterOps.join(',\n  ')}`)
  else if (optSql) statements.push(optSql)
  if (alterOps.length && optSql) {
    const options = optSql.replace(/^ALTER TABLE[^\n]+\n\s*/i, '')
    statements[0] += `,\n  ${options}`
  }
  statements.push(...buildTriggerSql(table, input.originalTriggers, input.nextTriggers))
  return statements.filter(Boolean).join(';\n') + (statements.length ? ';' : '')
}
