export type DbEngine =
  | 'mysql'
  | 'mariadb'
  | 'postgres'
  | 'sqlserver'
  | 'oracle'
  | 'sqlite'
  | 'mongodb'
  | 'redis'

export type CloudVendor =
  | 'aliyun'
  | 'tencent'
  | 'huawei'
  | 'oceanbase'
  | 'aws'
  | 'azure'
  | 'gcp'
  | 'oracle-cloud'
  | 'atlas'
  | 'redis-cloud'

export interface EngineMeta {
  id: DbEngine
  name: string
  defaultPort: number
  defaultUser: string
  defaultPassword: string
  defaultDb?: string
  connectable: boolean
  color: string
}

export interface VendorMeta {
  id: CloudVendor
  name: string
}

export type ServerKind = 'ssh' | 'ssh-tunnel' | 'rdp' | 'telnet' | 'serial'

export interface ConnKindCard {
  id: string
  name: string
  group: 'database' | 'server'
  engine?: DbEngine
  sessionKind?: ServerKind
  vendor?: CloudVendor
  recent?: boolean
  cloud?: boolean
}

export const ENGINE_METAS: EngineMeta[] = [
  { id: 'mysql', name: 'MySQL', defaultPort: 3306, defaultUser: 'root', defaultPassword: 'root', connectable: true, color: '#3d8c40' },
  { id: 'postgres', name: 'PostgreSQL', defaultPort: 5432, defaultUser: 'postgres', defaultPassword: '', connectable: true, color: '#336791' },
  { id: 'sqlserver', name: 'SQL Server', defaultPort: 1433, defaultUser: 'sa', defaultPassword: '', connectable: true, color: '#cc2927' },
  { id: 'oracle', name: 'Oracle', defaultPort: 1521, defaultUser: 'system', defaultPassword: '', connectable: true, color: '#f80000' },
  { id: 'sqlite', name: 'SQLite', defaultPort: 0, defaultUser: '', defaultPassword: '', connectable: true, color: '#0f7b8a' },
  { id: 'mariadb', name: 'MariaDB', defaultPort: 3306, defaultUser: 'root', defaultPassword: 'root', connectable: true, color: '#c0765a' },
  { id: 'mongodb', name: 'MongoDB', defaultPort: 27017, defaultUser: '', defaultPassword: '', connectable: true, color: '#00ed64' },
  { id: 'redis', name: 'Redis', defaultPort: 6379, defaultUser: '', defaultPassword: '', defaultDb: '0', connectable: true, color: '#d82c20' },
]

export const VENDORS: VendorMeta[] = [
  { id: 'aliyun', name: '阿里云' },
  { id: 'tencent', name: '腾讯云' },
  { id: 'huawei', name: '华为云' },
  { id: 'oceanbase', name: 'OceanBase' },
  { id: 'aws', name: 'Amazon AWS' },
  { id: 'azure', name: 'Microsoft Azure' },
  { id: 'gcp', name: 'Google Cloud' },
  { id: 'oracle-cloud', name: 'Oracle Cloud' },
  { id: 'atlas', name: 'MongoDB Atlas' },
  { id: 'redis-cloud', name: 'Redis Enterprise Cloud' },
]

export const ENGINE_CARDS: ConnKindCard[] = ENGINE_METAS.map((m) => ({
  id: m.id,
  engine: m.id,
  name: m.name,
  group: 'database',
}))

export const SERVER_CARDS: ConnKindCard[] = [
  { id: 'ssh', name: 'SSH', group: 'server', sessionKind: 'ssh' },
  { id: 'ssh-tunnel', name: 'SSH 隧道', group: 'server', sessionKind: 'ssh-tunnel' },
  { id: 'rdp', name: 'RDP', group: 'server', sessionKind: 'rdp' },
  { id: 'telnet', name: 'Telnet', group: 'server', sessionKind: 'telnet' },
  { id: 'serial', name: '串口', group: 'server', sessionKind: 'serial' },
]

export const CLOUD_CARDS: ConnKindCard[] = [
  { id: 'aliyun-mysql', engine: 'mysql', vendor: 'aliyun', name: '阿里云 云数据库 RDS MySQL 版', cloud: true, group: 'database' },
  { id: 'aliyun-postgres', engine: 'postgres', vendor: 'aliyun', name: '阿里云 云数据库 RDS PostgreSQL 版', cloud: true, group: 'database' },
  { id: 'aliyun-sqlserver', engine: 'sqlserver', vendor: 'aliyun', name: '阿里云 云数据库 RDS SQL Server 版', cloud: true, group: 'database' },
  { id: 'aliyun-mongodb', engine: 'mongodb', vendor: 'aliyun', name: '阿里云 云数据库 MongoDB 版', cloud: true, group: 'database' },
  { id: 'aliyun-redis', engine: 'redis', vendor: 'aliyun', name: '阿里云 云数据库 Redis 版', cloud: true, group: 'database' },
  { id: 'oceanbase-mysql', engine: 'mysql', vendor: 'oceanbase', name: '阿里云 云数据库 OceanBase 版（MySQL 模式）', cloud: true, group: 'database' },
  { id: 'oceanbase-oracle', engine: 'oracle', vendor: 'oceanbase', name: '阿里云 云数据库 OceanBase 版（Oracle 模式）', cloud: true, group: 'database' },
  { id: 'tencent-mysql', engine: 'mysql', vendor: 'tencent', name: '腾讯云 云数据库 MySQL', cloud: true, group: 'database' },
  { id: 'tencent-postgres', engine: 'postgres', vendor: 'tencent', name: '腾讯云 云数据库 PostgreSQL', cloud: true, group: 'database' },
  { id: 'tencent-sqlserver', engine: 'sqlserver', vendor: 'tencent', name: '腾讯云 云数据库 SQL Server', cloud: true, group: 'database' },
]

const RECENT_KEY = 'xb-recent-conn-kinds'

export function engineMeta(id: DbEngine) {
  return ENGINE_METAS.find((m) => m.id === id)!
}

export function loadRecentKinds(): string[] {
  try {
    const raw = JSON.parse(localStorage.getItem(RECENT_KEY) || '[]')
    return Array.isArray(raw) ? raw.filter((x) => typeof x === 'string') : []
  } catch {
    return []
  }
}

export function pushRecentKind(id: string) {
  const next = [id, ...loadRecentKinds().filter((x) => x !== id)].slice(0, 8)
  localStorage.setItem(RECENT_KEY, JSON.stringify(next))
}

export function allKindCards(): ConnKindCard[] {
  return [...ENGINE_CARDS, ...SERVER_CARDS, ...CLOUD_CARDS]
}

export function isServerCard(card: ConnKindCard) {
  return card.group === 'server' || Boolean(card.sessionKind)
}

export function cardById(id: string) {
  return allKindCards().find((c) => c.id === id)
}

export type SqliteMode = 'existing' | 'create3' | 'create2'

export interface ConnDraft {
  id: string
  engine: DbEngine
  kindId: string
  group: 'database' | 'server'
  sessionKind?: ServerKind
  vendor?: CloudVendor
  name: string
  host: string
  port: number
  username: string
  password: string
  database?: string
  redis_db?: number
  sqliteMode?: SqliteMode
  savePassword?: boolean
  baud?: number
  localPort?: number
  remoteHost?: string
  remotePort?: number
  ssh?: import('@/utils/sshConfig').SshExtras
  tls?: import('@/api').MysqlTls
  sshTunnel?: import('@/api').DbSshTunnelConfig
}

export function isServerDraft(draft: ConnDraft) {
  return draft.group === 'server' || Boolean(draft.sessionKind)
}

export function draftFromCard(card: ConnKindCard): ConnDraft {
  if (isServerCard(card)) {
    const kind = card.sessionKind || 'ssh'
    const port = kind === 'telnet' ? 23 : kind === 'rdp' ? 3389 : 22
    return {
      id: crypto.randomUUID(),
      engine: 'mysql',
      kindId: card.id,
      group: 'server',
      sessionKind: kind,
      name: card.name,
      host: kind === 'serial' ? 'COM1' : '',
      port,
      username: kind === 'serial' || kind === 'telnet' ? '' : 'root',
      password: '',
      baud: 115200,
      localPort: 13306,
      remoteHost: '127.0.0.1',
      remotePort: 3306,
      savePassword: true,
    }
  }
  const engine = card.engine || 'mysql'
  const meta = engineMeta(engine)
  const cloud = Boolean(card.cloud)
  return {
    id: crypto.randomUUID(),
    engine,
    kindId: card.id,
    group: 'database',
    vendor: card.vendor,
    name: card.name,
    host: cloud ? '' : engine === 'sqlite' ? '' : '127.0.0.1',
    port: meta.defaultPort,
    username: meta.defaultUser,
    password: meta.defaultPassword,
    database: engine === 'sqlite' ? '' : undefined,
    redis_db: engine === 'redis' ? 0 : undefined,
    sqliteMode: engine === 'sqlite' ? 'existing' : undefined,
    savePassword: true,
  }
}

export function parseConnUri(raw: string): ConnDraft | null {
  const text = raw.trim()
  if (!text) return null
  try {
    if (text.startsWith('sqlite:')) {
      const path = text.replace(/^sqlite:(?:\/\/\/?)?/, '')
      return {
        ...draftFromCard(ENGINE_CARDS.find((c) => c.engine === 'sqlite')!),
        host: path,
        name: path.split(/[/\\]/).pop() || 'SQLite',
        database: path,
      }
    }
    const url = new URL(text)
    const proto = url.protocol.replace(':', '').toLowerCase()
    const engine: DbEngine =
      proto === 'postgresql' || proto === 'postgres'
        ? 'postgres'
        : proto === 'mssql' || proto === 'sqlserver'
          ? 'sqlserver'
          : proto === 'mongo' || proto === 'mongodb'
            ? 'mongodb'
            : proto === 'mariadb'
              ? 'mariadb'
              : proto === 'redis'
                ? 'redis'
                : proto === 'oracle'
                  ? 'oracle'
                  : 'mysql'
    const meta = engineMeta(engine)
    const dbName = decodeURIComponent(url.pathname.replace(/^\//, ''))
    return {
      id: crypto.randomUUID(),
      engine,
      kindId: engine,
      group: 'database',
      name: `${meta.name} ${url.hostname}`,
      host: url.hostname || '127.0.0.1',
      port: url.port ? Number(url.port) : meta.defaultPort,
      username: decodeURIComponent(url.username || meta.defaultUser),
      password: decodeURIComponent(url.password || ''),
      database: dbName || undefined,
      redis_db: engine === 'redis' && dbName ? Number(dbName) || 0 : engine === 'redis' ? 0 : undefined,
    }
  } catch {
    return null
  }
}

export function isMysqlFamily(engine: DbEngine) {
  return engine === 'mysql' || engine === 'mariadb'
}

export function isSqlBrowseEngine(engine: DbEngine | string | null | undefined) {
  return Boolean(engine && engine !== 'redis')
}

export function systemDatabaseNames(engine?: DbEngine | string | null) {
  if (engine === 'postgres') return new Set(['postgres', 'template0', 'template1'])
  if (engine === 'sqlserver') return new Set(['master', 'model', 'msdb', 'tempdb'])
  if (engine === 'oracle') {
    return new Set([
      'sys',
      'system',
      'outln',
      'xdb',
      'ctxsys',
      'dbsnmp',
      'appqossys',
      'wmsys',
      'ordsys',
      'mdsys',
      'olapsys',
      'exfsys',
      'orddata',
      'gsmadmin_internal',
    ])
  }
  if (engine === 'mongodb') return new Set(['admin', 'local', 'config'])
  if (engine === 'sqlite') return new Set<string>()
  return new Set(['information_schema', 'mysql', 'performance_schema', 'sys'])
}

export function wrapIdent(name: string, engine?: DbEngine | string | null) {
  const quote = (part: string) => {
    if (engine === 'mongodb') return part
    if (engine === 'sqlserver') return `[${part.replace(/]/g, ']]')}]`
    if (engine === 'mysql' || engine === 'mariadb' || !engine) return `\`${part.replace(/`/g, '``')}\``
    return `"${part.replace(/"/g, '""')}"`
  }
  return name.split('.').filter(Boolean).map(quote).join('.')
}

export function limitClause(limit: number, offset = 0, engine?: DbEngine | string | null, hasOrder = false) {
  if (engine === 'sqlserver') {
    const order = hasOrder ? '' : ' ORDER BY (SELECT NULL)'
    return `${order} OFFSET ${offset} ROWS FETCH NEXT ${limit} ROWS ONLY`
  }
  if (engine === 'oracle') {
    return ` OFFSET ${offset} ROWS FETCH NEXT ${limit} ROWS ONLY`
  }
  return ` LIMIT ${limit} OFFSET ${offset}`
}

export function tablePageSql(
  tableIdent: string,
  whereSql: string,
  orderSql: string,
  limit: number,
  offset: number,
  engine?: DbEngine | string | null,
) {
  if (engine === 'mongodb') {
    const collection = tableIdent.replace(/[`"[\]\\]/g, '')
    const raw = whereSql.replace(/^\s*WHERE\s+/i, '').trim()
    let filter: unknown = {}
    if (raw.startsWith('{')) {
      try {
        filter = JSON.parse(raw)
      } catch {
        filter = {}
      }
    }
    return JSON.stringify({ find: collection, filter, skip: offset, limit })
  }
  const base = `SELECT * FROM ${tableIdent}${whereSql}`
  if (engine === 'sqlserver') {
    const order = orderSql.trim() ? orderSql : ' ORDER BY (SELECT NULL)'
    return `${base}${order} OFFSET ${offset} ROWS FETCH NEXT ${limit} ROWS ONLY`
  }
  if (engine === 'oracle') {
    return `${base}${orderSql} OFFSET ${offset} ROWS FETCH NEXT ${limit} ROWS ONLY`
  }
  return `${base}${orderSql} LIMIT ${limit} OFFSET ${offset}`
}

export function hostLabel(engine: DbEngine) {
  if (engine === 'sqlite') return '文件'
  if (engine === 'mongodb') return '主机'
  return '主机'
}
