import type { ColumnInfo } from '@/api'
import { wrapIdent, type DbEngine } from '@/utils/connectionKinds'

export function escapeIdent(name: string, engine: DbEngine = 'mysql') {
  return wrapIdent(name, engine)
}

function supportsDmlLimit(engine: DbEngine) {
  return engine === 'mysql' || engine === 'mariadb'
}

export function isNullValue(val: unknown) {
  return val === null || val === undefined
}

export function isAutoIncrement(col: ColumnInfo) {
  const extra = (col.extra ?? '').toLowerCase()
  return extra.includes('auto_increment') || extra.includes('identity') || extra.includes('nextval(')
}

export function pkColumns(columns: ColumnInfo[]) {
  return columns.filter((c) => (c.key ?? '').toUpperCase() === 'PRI')
}

export function valuesEqual(a: unknown, b: unknown) {
  if (isNullValue(a) || isNullValue(b)) return isNullValue(a) && isNullValue(b)
  return String(a ?? '') === String(b ?? '')
}

export function sqlLiteral(val: unknown, col: ColumnInfo, engine: DbEngine = 'mysql'): string {
  if (isNullValue(val)) return 'NULL'
  const s = String(val)
  const type = (col.column_type ?? '').toLowerCase()
  const numeric =
    type.includes('int') ||
    type.includes('decimal') ||
    type.includes('float') ||
    type.includes('double') ||
    type.includes('numeric') ||
    type.includes('bit') ||
    type.includes('bool')
  if (numeric) {
    const trimmed = s.trim()
    if (!trimmed) return col.nullable ? 'NULL' : '0'
    if (/^[-+]?\d+(\.\d+)?$/.test(trimmed) || /^(true|false)$/i.test(trimmed)) {
      return trimmed
    }
  }
  const escaped = supportsDmlLimit(engine)
    ? s.replace(/\\/g, '\\\\').replace(/'/g, "''")
    : s.replace(/'/g, "''")
  return `'${escaped}'`
}

function whereClause(columns: ColumnInfo[], original: Record<string, unknown>, engine: DbEngine = 'mysql') {
  const keys = pkColumns(columns)
  if (!keys.length || keys.some(c => isNullValue(original[c.name]))) {
    throw new Error('缺少完整主键，无法安全修改或删除记录')
  }
  return keys
    .map((col) => {
      const val = original[col.name]
      if (isNullValue(val)) return `${escapeIdent(col.name, engine)} IS NULL`
      return `${escapeIdent(col.name, engine)} = ${sqlLiteral(val, col, engine)}`
    })
    .join(' AND ')
}

export function buildUpdateSql(
  table: string,
  columns: ColumnInfo[],
  original: Record<string, unknown>,
  current: Record<string, unknown>,
  engine: DbEngine = 'mysql',
) {
  const sets: string[] = []
  for (const col of columns) {
    if (valuesEqual(original[col.name], current[col.name])) continue
    sets.push(`${escapeIdent(col.name, engine)} = ${sqlLiteral(current[col.name], col, engine)}`)
  }
  if (!sets.length) return null
  const limit = supportsDmlLimit(engine) ? ' LIMIT 1' : ''
  return `UPDATE ${escapeIdent(table, engine)} SET ${sets.join(', ')} WHERE ${whereClause(columns, original, engine)}${limit};`
}

export function buildInsertRowSql(
  table: string,
  columns: ColumnInfo[],
  row: Record<string, unknown>,
  engine: DbEngine = 'mysql',
) {
  const cols = columns.filter((col) => {
    if (!isAutoIncrement(col)) return true
    const val = row[col.name]
    return !isNullValue(val) && String(val).trim() !== ''
  })
  if (!cols.length) return null
  const names = cols.map((c) => escapeIdent(c.name, engine)).join(', ')
  const values = cols.map((c) => sqlLiteral(row[c.name], c, engine)).join(', ')
  return `INSERT INTO ${escapeIdent(table, engine)} (${names}) VALUES (${values});`
}

export function buildDeleteSql(
  table: string,
  columns: ColumnInfo[],
  original: Record<string, unknown>,
  engine: DbEngine = 'mysql',
) {
  const limit = supportsDmlLimit(engine) ? ' LIMIT 1' : ''
  return `DELETE FROM ${escapeIdent(table, engine)} WHERE ${whereClause(columns, original, engine)}${limit};`
}

function isNumericColumnType(type: string) {
  return /int|decimal|float|double|bit|bool|numeric|real/i.test(type)
}

/** 把 username=demo 自动补成 username = 'demo'，数字列保持原样 */
export function quoteWhereLiterals(where: string, columns: ColumnInfo[] = []) {
  const text = where.trim().replace(/;+\s*$/, '')
  if (!text) return ''
  const byName = new Map(columns.map((col) => [col.name.toLowerCase(), col]))
  return text.replace(
    /(\b`[^`]+`|\b[A-Za-z_][\w]*)\s*(=|!=|<>|>=|<=|>|<|(?:NOT\s+)?LIKE)\s*(?![`'"])([^\s]+)/gi,
    (all, col: string, op: string, value: string) => {
      if (/^(NULL|TRUE|FALSE)$/i.test(value)) return all
      const name = col.replace(/`/g, '').toLowerCase()
      const meta = byName.get(name)
      const numeric = meta ? isNumericColumnType(meta.column_type || '') : /^[-+]?\d+(\.\d+)?$/.test(value)
      if (numeric && /^[-+]?\d+(\.\d+)?$/.test(value)) return `${col} ${op} ${value}`
      return `${col} ${op} '${value.replace(/'/g, "''")}'`
    },
  )
}

// Only direct columns from one unqualified table can be mapped back to a row.
export function editableSelectTable(sql: string, resultColumns: string[]): string | null {
  const text = sql.trim().replace(/;$/, '').trim()
  if (!resultColumns.length || new Set(resultColumns).size !== resultColumns.length ||
      /;|--|#|\/\*|\*\//.test(text)) return null
  const match = /^select\s+([\s\S]+?)\s+from\s+(`[\w$]+`|[\w$]+)([\s\S]*)$/i.exec(text)
  if (!match) return null
  const [, fields, table, rest] = match
  const tail = rest.trim()
  if (tail && !/^(where|order\s+by|limit|offset|fetch)\b/i.test(tail)) return null
  if (/\b(select|join|union|intersect|except|group|having|into|from)\b/i.test(tail)) return null
  if (fields.trim() !== '*') {
    const names = fields.split(',').map(field => field.trim())
    if (names.length !== resultColumns.length || names.some((name, i) =>
      !/^(`[\w$]+`|[\w$]+)$/.test(name) || name.replace(/`/g, '') !== resultColumns[i])) return null
  }
  return table.replace(/`/g, '')
}
