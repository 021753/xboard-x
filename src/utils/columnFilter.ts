import type { ColumnInfo } from '@/api'
import { escapeIdent, sqlLiteral } from './tableEditSql'
import type { DbEngine } from './connectionKinds'

export type FilterValue = string | null
export type ColumnFilter = { global: boolean; values: Set<FilterValue> }
export type FilterOption = { value: FilterValue; count: number }

export function filterValue(value: unknown): FilterValue {
  return value == null ? null : String(value)
}

export function valueCounts(rows: Record<string, unknown>[], field: string): FilterOption[] {
  const counts = new Map<FilterValue, number>()
  for (const row of rows) {
    const value = filterValue(row[field])
    counts.set(value, (counts.get(value) ?? 0) + 1)
  }
  return Array.from(counts, ([value, count]) => ({ value, count }))
}

export function filterPredicate(col: ColumnInfo, values: Set<FilterValue>, engine: DbEngine) {
  const field = escapeIdent(col.name, engine)
  const literals = Array.from(values).filter(v => v !== null).map(v => sqlLiteral(v, col, engine))
  const clauses = []
  if (literals.length) clauses.push(field + ' IN (' + literals.join(', ') + ')')
  if (values.has(null)) clauses.push(field + ' IS NULL')
  return clauses.length ? '(' + clauses.join(' OR ') + ')' : '1 = 0'
}

type Row = Record<string, unknown>

export function filterRows(rows: Row[], filters?: Map<string, ColumnFilter>, originals?: Row[], skip?: string) {
  const local = Array.from(filters ?? []).filter(([key, f]) => !f.global && key !== skip)
  if (!local.length) return rows
  // Use the pre-edit values so changing a filtered field doesn't hide pending edits.
  return rows.filter((row, i) => {
    if (originals && i >= originals.length) return true
    const source = originals?.[i] ?? row
    return local.every(([key, f]) => f.values.has(filterValue(source[key])))
  })
}

export function updateVisibleRows(rows: Row[], targets: Set<Row>, col: string, value: FilterValue) {
  return rows.map(row => targets.has(row) ? { ...row, [col]: value } : row)
}
