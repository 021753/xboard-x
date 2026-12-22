/** SQL 查询记录（本地 localStorage） */

export interface SqlQueryHistoryItem {
  id: string
  profileId: string
  database: string
  sql: string
  createdAt: number
}

const STORAGE_KEY = 'x-board-sql-query-history'
const MAX_ITEMS = 200

function readAll(): SqlQueryHistoryItem[] {
  try {
    const raw = localStorage.getItem(STORAGE_KEY)
    if (!raw) return []
    const parsed = JSON.parse(raw) as SqlQueryHistoryItem[]
    return Array.isArray(parsed) ? parsed : []
  } catch {
    return []
  }
}

function writeAll(items: SqlQueryHistoryItem[]) {
  localStorage.setItem(STORAGE_KEY, JSON.stringify(items.slice(0, MAX_ITEMS)))
}

export function loadSqlQueryHistory(profileId?: string): SqlQueryHistoryItem[] {
  const items = readAll()
  if (!profileId) return items
  return items.filter((item) => item.profileId === profileId)
}

export function addSqlQueryHistory(entry: {
  profileId: string
  database: string
  sql: string
}): SqlQueryHistoryItem[] {
  const sql = entry.sql.trim()
  if (!sql) return readAll()

  const items = readAll()
  const duplicated = items.find(
    (item) =>
      item.profileId === entry.profileId &&
      item.database === entry.database &&
      item.sql.trim() === sql,
  )
  const rest = duplicated ? items.filter((item) => item.id !== duplicated.id) : items
  const next: SqlQueryHistoryItem = {
    id: crypto.randomUUID(),
    profileId: entry.profileId,
    database: entry.database,
    sql,
    createdAt: Date.now(),
  }
  writeAll([next, ...rest])
  return readAll()
}

export function removeSqlQueryHistory(id: string): SqlQueryHistoryItem[] {
  writeAll(readAll().filter((item) => item.id !== id))
  return readAll()
}

export function clearSqlQueryHistory(profileId?: string): SqlQueryHistoryItem[] {
  if (!profileId) {
    writeAll([])
    return []
  }
  writeAll(readAll().filter((item) => item.profileId !== profileId))
  return readAll()
}
