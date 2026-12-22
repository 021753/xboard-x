import { format } from 'sql-formatter'

/** 格式化 MySQL SQL 语句 */
export function formatSql(sql: string, options?: {
  indent: number
  keywordCase: 'upper' | 'lower' | 'preserve'
}): string {
  const trimmed = sql.trim()
  if (!trimmed) return sql
  return format(trimmed, {
    language: 'mysql',
    tabWidth: options?.indent ?? 2,
    keywordCase: options?.keywordCase ?? 'upper',
    linesBetweenQueries: 2,
  })
}
