import type { ColumnInfo } from '@/api'

function escapeIdent(name: string) {
  return `\`${name.replace(/`/g, '``')}\``
}

function escapeStr(val: string) {
  return `'${val.replace(/\\/g, '\\\\').replace(/'/g, "''")}'`
}

/** 按列类型生成示例值 */
function mockValue(col: ColumnInfo): string {
  const type = col.column_type.toLowerCase()

  if (type.includes('bigint')) return '1'
  if (type.includes('int')) return '1'
  if (type.includes('decimal') || type.includes('numeric')) return '0.00'
  if (type.includes('float') || type.includes('double')) return '0'
  if (type === 'tinyint(1)' || type.includes('bool')) return '1'
  if (type.includes('json')) return "'{}'"
  if (type.includes('datetime') || type.includes('timestamp')) return "'2024-01-01 12:00:00'"
  if (type === 'date') return "'2024-01-01'"
  if (type.includes('time')) return "'12:00:00'"
  if (type.includes('enum')) {
    const m = type.match(/enum\((.+)\)/)
    if (m) {
      const first = m[1].split(',')[0]?.trim().replace(/^'|'$/g, '')
      if (first) return escapeStr(first)
    }
  }
  if (type.includes('char') || type.includes('text')) return escapeStr(`示例_${col.name}`)
  if (type.includes('blob') || type.includes('binary')) return "''"
  return "''"
}

/** 生成带示例值的 INSERT 语句 */
export function buildInsertSql(table: string, columns: ColumnInfo[]): string {
  const tableEsc = escapeIdent(table)
  const insertCols = columns.filter((c) => !c.extra?.toLowerCase().includes('auto_increment'))
  if (!insertCols.length) {
    return `INSERT INTO ${tableEsc} () VALUES ();`
  }

  const names = insertCols.map((c) => escapeIdent(c.name))
  const values = insertCols.map((c) => mockValue(c))
  return `INSERT INTO ${tableEsc} (${names.join(', ')})\nVALUES (${values.join(', ')});`
}
