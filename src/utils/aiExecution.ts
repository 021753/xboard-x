import type { AppSettings } from '@/api'
import type { AiDomain } from './aiSkills'

type AutoSettings = Pick<AppSettings, 'ai_confirm_query' | 'ai_confirm_insert' | 'ai_confirm_update' | 'ai_confirm_delete' | 'ai_auto_redis'>
type Source = 'query' | 'repair' | 'agent' | 'card'

// This is a prompt preference, not a substitute for database permissions.
// Keep unfamiliar syntax, batches, locks and arbitrary functions behind confirmation.
const safeFunctions = new Set([
  'COUNT', 'SUM', 'MIN', 'MAX', 'AVG', 'ROUND', 'ABS', 'LENGTH', 'CHAR_LENGTH',
  'UPPER', 'LOWER', 'TRIM', 'COALESCE', 'IFNULL', 'NULLIF', 'CONCAT', 'SUBSTRING',
  'DATE_FORMAT', 'DATE_SUB', 'DATE_ADD', 'CURDATE', 'DATE', 'YEAR', 'MONTH', 'DAY', 'NOW', 'CURRENT_DATE', 'CURRENT_TIMESTAMP',
  'IN', 'EXISTS', 'WHERE', 'AND', 'OR', 'NOT', 'AS', 'FROM', 'DISTINCT', 'SELECT',
])

export function simpleReadQuery(command: string) {
  if (command.length > 4096) return false
  const sql = command.trim().replace(/;$/, '').trim()
  if (!/^(?:SELECT|SHOW|DESC|DESCRIBE)\s/i.test(sql)) return false
  if (/;|--|#|\/\*|\*\/|\\|@|:|\$|\0/.test(sql)) return false
  const body = sql.replace(/'(?:[^']|'')*'/g, '?')
  if (/^SHOW\s+CREATE\s+TABLE\s+[\w.`"]+$/i.test(body)) return true
  if (body.includes("'") || /\b(?:INSERT|UPDATE|DELETE|REPLACE|MERGE|UPSERT|DROP|ALTER|CREATE|TRUNCATE|RENAME|GRANT|REVOKE|SET|CALL|EXEC(?:UTE)?|COPY|INTO|OUTFILE|DUMPFILE|LOCK|FOR|NEXTVAL|OPENROWSET|OPENQUERY|BULK|PROCEDURE|ANALYZE)\b/i.test(body)) return false
  if (/^(?:DESC|DESCRIBE)\s/i.test(body) && !/^(?:DESC|DESCRIBE)\s+[\w.`"]+$/i.test(body)) return false
  if (/^(?:SHOW)\s/i.test(body) && !/^SHOW\s+(?:(?:FULL\s+)?(?:TABLES|COLUMNS)|INDEX(?:ES)?|DATABASES)\b/i.test(body)) return false
  for (const match of body.matchAll(/([^\s(),]+)\s*\(/g)) {
    if (!safeFunctions.has(match[1].toUpperCase())) return false
  }
  return true
}

export function canAutoExecute(settings: AutoSettings, domain: AiDomain, source: Source, command: string) {
  if (domain === 'redis') {
    return settings.ai_auto_redis === true && !/[\r\n;]/.test(command) &&
      /^(?:GET|MGET|HGET|HMGET|HGETALL|HEXISTS|HLEN|LLEN|SCARD|ZCARD|TYPE|TTL|PTTL|EXISTS|STRLEN|GETRANGE|LRANGE|ZRANGE|DBSIZE|PING)(?:\s|$)/i.test(command.trim())
  }
  if (domain !== 'sql') return false
  if (simpleReadQuery(command)) return settings.ai_confirm_query === false
  // Autonomous actions and retries never gain write permission from a card preference.
  if (source === 'agent' || source === 'repair') return false
  const sql = command.trim().replace(/;$/, '').trim()
  if (/;|--|#|\/\*|\*\/|\\|\0/.test(sql)) return false
  const body = sql.replace(/'(?:[^']|'')*'/g, '?')
  if (body.includes("'")) return false
  const match = /^(INSERT\s+INTO|UPDATE|DELETE\s+FROM)\s+(.+)$/is.exec(body)
  if (!match || /\b(?:INSERT|UPDATE|DELETE|MERGE|REPLACE|DROP|ALTER|CREATE|TRUNCATE|CALL|EXEC(?:UTE)?|GRANT|REVOKE|COPY|OUTFILE|DUMPFILE|BEGIN|COMMIT|ROLLBACK|GO)\b/i.test(match[2])) return false
  switch (match[1].split(/\s/)[0].toUpperCase()) {
    case 'INSERT': return settings.ai_confirm_insert === false
    case 'UPDATE': return settings.ai_confirm_update === false
    case 'DELETE': return settings.ai_confirm_delete === false
    default: return false
  }
}
