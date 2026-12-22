/** 建表字段定义 */
export interface TableColumnDef {
  id: string
  name: string
  type: string
  length: string
  scale: string
  nullable: boolean
  primaryKey: boolean
  autoIncrement: boolean
  unsigned: boolean
  zerofill: boolean
  onUpdateCurrentTimestamp: boolean
  virtual: boolean
  generatedStored: boolean
  generatedExpression: string
  charset: string
  collation: string
  defaultValue: string
  comment: string
}

export interface CreateTableOptions {
  tableName: string
  tableComment: string
  engine: string
  charset: string
  columns: TableColumnDef[]
}

export const MYSQL_TYPE_OPTIONS = [
  { label: 'INT', value: 'INT', hasLength: true, defaultLength: '11' },
  { label: 'BIGINT', value: 'BIGINT', hasLength: true, defaultLength: '20' },
  { label: 'TINYINT', value: 'TINYINT', hasLength: true, defaultLength: '4' },
  { label: 'SMALLINT', value: 'SMALLINT', hasLength: true, defaultLength: '6' },
  { label: 'MEDIUMINT', value: 'MEDIUMINT', hasLength: true, defaultLength: '9' },
  { label: 'VARCHAR', value: 'VARCHAR', hasLength: true, defaultLength: '255' },
  { label: 'CHAR', value: 'CHAR', hasLength: true, defaultLength: '32' },
  { label: 'TEXT', value: 'TEXT', hasLength: false },
  { label: 'TINYTEXT', value: 'TINYTEXT', hasLength: false },
  { label: 'MEDIUMTEXT', value: 'MEDIUMTEXT', hasLength: false },
  { label: 'LONGTEXT', value: 'LONGTEXT', hasLength: false },
  { label: 'DECIMAL', value: 'DECIMAL', hasLength: true, defaultLength: '10,2' },
  { label: 'DOUBLE', value: 'DOUBLE', hasLength: true, defaultLength: '' },
  { label: 'FLOAT', value: 'FLOAT', hasLength: true, defaultLength: '' },
  { label: 'DATE', value: 'DATE', hasLength: false },
  { label: 'TIME', value: 'TIME', hasLength: false },
  { label: 'YEAR', value: 'YEAR', hasLength: false },
  { label: 'DATETIME', value: 'DATETIME', hasLength: false },
  { label: 'TIMESTAMP', value: 'TIMESTAMP', hasLength: false },
  { label: 'JSON', value: 'JSON', hasLength: false },
  { label: 'BLOB', value: 'BLOB', hasLength: false },
  { label: 'TINYBLOB', value: 'TINYBLOB', hasLength: false },
  { label: 'MEDIUMBLOB', value: 'MEDIUMBLOB', hasLength: false },
  { label: 'LONGBLOB', value: 'LONGBLOB', hasLength: false },
  { label: 'BINARY', value: 'BINARY', hasLength: true, defaultLength: '16' },
  { label: 'VARBINARY', value: 'VARBINARY', hasLength: true, defaultLength: '255' },
  { label: 'BIT', value: 'BIT', hasLength: true, defaultLength: '1' },
  { label: 'BOOLEAN', value: 'BOOLEAN', hasLength: false },
  { label: 'ENUM', value: 'ENUM', hasLength: true, defaultLength: "'Y','N'" },
  { label: 'SET', value: 'SET', hasLength: true, defaultLength: "'a','b'" },
] as const

export function newColumn(partial?: Partial<TableColumnDef>): TableColumnDef {
  return {
    id: crypto.randomUUID(),
    name: '',
    type: 'INT',
    length: '',
    scale: '',
    nullable: true,
    primaryKey: false,
    autoIncrement: false,
    unsigned: false,
    zerofill: false,
    onUpdateCurrentTimestamp: false,
    virtual: false,
    generatedStored: false,
    generatedExpression: '',
    charset: '',
    collation: '',
    defaultValue: '',
    comment: '',
    ...partial,
  }
}

export function escapeIdent(name: string) {
  return `\`${name.replace(/`/g, '``')}\``
}

function escapeComment(text: string) {
  return text.replace(/\\/g, '\\\\').replace(/'/g, "''")
}

function isNumericType(type: string) {
  return /int|decimal|float|double|numeric|bit|bool/i.test(type)
}

function isTimeType(type: string) {
  return /timestamp|datetime/i.test(type)
}

export function columnTypeSql(col: TableColumnDef) {
  const type = (col.type || 'VARCHAR').toUpperCase()
  let sql = type
  const len = col.length.trim()
  const scale = (col.scale ?? '').trim()
  if (len && scale && /decimal|float|double|numeric/i.test(type)) sql += `(${len},${scale})`
  else if (len) sql += `(${len})`
  if (col.unsigned && isNumericType(type)) sql += ' UNSIGNED'
  if (col.zerofill && isNumericType(type)) sql += ' ZEROFILL'
  return sql
}

export function columnDefSql(col: TableColumnDef) {
  const parts = [columnTypeSql(col)]
  if (col.virtual && col.generatedExpression.trim()) {
    parts.push(`GENERATED ALWAYS AS (${col.generatedExpression.trim()}) ${col.generatedStored ? 'STORED' : 'VIRTUAL'}`)
  } else {
    if (!col.nullable) parts.push('NOT NULL')
    if (col.autoIncrement) parts.push('AUTO_INCREMENT')
    const def = defaultSql(col)
    if (def) parts.push(def)
    if (col.onUpdateCurrentTimestamp && isTimeType(col.type)) parts.push('ON UPDATE CURRENT_TIMESTAMP')
  }
  if (col.comment.trim()) parts.push(`COMMENT '${escapeComment(col.comment.trim())}'`)
  return parts.join(' ')
}

export function snapshotColumns(columns: TableColumnDef[]) {
  return columns.map((col) => ({ ...col }))
}

function sameColumn(a: TableColumnDef, b: TableColumnDef) {
  return (
    a.name.trim() === b.name.trim() &&
    a.type === b.type &&
    a.length.trim() === b.length.trim() &&
    (a.scale ?? '').trim() === (b.scale ?? '').trim() &&
    a.nullable === b.nullable &&
    a.primaryKey === b.primaryKey &&
    a.autoIncrement === b.autoIncrement &&
    a.unsigned === b.unsigned &&
    a.zerofill === b.zerofill &&
    a.onUpdateCurrentTimestamp === b.onUpdateCurrentTimestamp &&
    a.virtual === b.virtual &&
    a.generatedStored === b.generatedStored &&
    a.generatedExpression.trim() === b.generatedExpression.trim() &&
    a.charset.trim() === b.charset.trim() &&
    a.collation.trim() === b.collation.trim() &&
    a.defaultValue.trim() === b.defaultValue.trim() &&
    a.comment.trim() === b.comment.trim()
  )
}

/** 根据字段变更生成 ALTER TABLE */
export function buildAlterTableSql(tableName: string, original: TableColumnDef[], next: TableColumnDef[]) {
  const table = escapeIdent(tableName.trim())
  const orig = original.filter((c) => c.name.trim())
  const cols = next.filter((c) => c.name.trim())
  if (!cols.length) throw new Error('请至少保留一个字段')
  const ops: string[] = []
  const origById = new Map(orig.map((c) => [c.id, c]))
  const nextIds = new Set(cols.map((c) => c.id))

  for (const col of orig) {
    if (!nextIds.has(col.id)) ops.push(`DROP COLUMN ${escapeIdent(col.name)}`)
  }

  cols.forEach((col, index) => {
    const prev = origById.get(col.id)
    const after = index > 0 ? ` AFTER ${escapeIdent(cols[index - 1].name.trim())}` : ' FIRST'
    const def = `${escapeIdent(col.name.trim())} ${columnDefSql(col)}`
    if (!prev) {
      ops.push(`ADD COLUMN ${def}${after}`)
      return
    }
    const renamed = prev.name.trim() !== col.name.trim()
    const changed = !sameColumn(prev, col) || orig.findIndex((c) => c.id === col.id) !== index
    if (renamed) ops.push(`CHANGE COLUMN ${escapeIdent(prev.name)} ${def}${after}`)
    else if (changed) ops.push(`MODIFY COLUMN ${def}${after}`)
  })

  const origPk = orig.filter((c) => c.primaryKey).map((c) => c.name.trim()).join(',')
  const nextPk = cols.filter((c) => c.primaryKey).map((c) => c.name.trim()).join(',')
  const head: string[] = []
  const tail: string[] = []
  if (origPk !== nextPk) {
    if (origPk) head.push('DROP PRIMARY KEY')
    if (nextPk) {
      tail.push(
        `ADD PRIMARY KEY (${cols
          .filter((c) => c.primaryKey)
          .map((c) => escapeIdent(c.name.trim()))
          .join(', ')})`,
      )
    }
  }

  const all = [...head, ...ops, ...tail]
  if (!all.length) return ''
  return `ALTER TABLE ${table}\n  ${all.join(',\n  ')}`
}

function defaultSql(col: TableColumnDef) {
  const val = col.defaultValue.trim()
  if (!val) return ''
  const upper = val.toUpperCase()
  if (upper === 'NULL') return col.nullable ? 'DEFAULT NULL' : ''
  if (/^CURRENT_TIMESTAMP(?:\(\d+\))?$/.test(upper) || upper === 'NOW()') return `DEFAULT ${upper}`
  if (col.autoIncrement) return ''
  if (/^-?\d+(\.\d+)?$/.test(val)) return `DEFAULT ${val}`
  if (val.startsWith("'") && val.endsWith("'")) return `DEFAULT ${val}`
  return `DEFAULT '${val.replace(/\\/g, '\\\\').replace(/'/g, "''")}'`
}

/** 生成 CREATE TABLE SQL */
export function buildCreateTableSql(options: CreateTableOptions): string {
  const table = options.tableName.trim()
  if (!table) throw new Error('请填写表名')

  const cols = options.columns.filter((c) => c.name.trim())
  if (!cols.length) throw new Error('请至少添加一个字段')

  const pkCols = cols.filter((c) => c.primaryKey).map((c) => escapeIdent(c.name.trim()))
  const lines: string[] = []

  for (const col of cols) {
    const name = col.name.trim()
    const parts = [escapeIdent(name), columnTypeSql(col)]
    if (!col.nullable) parts.push('NOT NULL')
    if (col.autoIncrement) parts.push('AUTO_INCREMENT')
    const def = defaultSql(col)
    if (def) parts.push(def)
    if (col.comment.trim()) parts.push(`COMMENT '${escapeComment(col.comment.trim())}'`)
    lines.push(`  ${parts.join(' ')}`)
  }

  if (pkCols.length) {
    lines.push(`  PRIMARY KEY (${pkCols.join(', ')})`)
  }

  const engine = options.engine || 'InnoDB'
  const charset = options.charset || 'utf8mb4'
  let sql = `CREATE TABLE ${escapeIdent(table)} (\n${lines.join(',\n')}\n) ENGINE=${engine} DEFAULT CHARSET=${charset}`
  if (options.tableComment.trim()) {
    sql += ` COMMENT='${escapeComment(options.tableComment.trim())}'`
  }
  return sql
}
