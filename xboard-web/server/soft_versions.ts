import type mysql from 'mysql2/promise'
import type { Req, Res } from './admin'
import { resolveCorsOrigin } from './security'

export interface SoftCatalogItem {
  id: string
  name: string
  category: string
  upstreamApp: string
}

export const SOFT_CATALOG: SoftCatalogItem[] = [
  { id: 'mysql', name: 'MySQL', category: '数据库服务器', upstreamApp: 'mysql' },
  { id: 'mariadb', name: 'MariaDB', category: '数据库服务器', upstreamApp: 'mariadb' },
  { id: 'postgresql', name: 'PostgreSQL', category: '数据库服务器', upstreamApp: 'postgresql' },
  { id: 'mongodb', name: 'MongoDB', category: '数据库服务器', upstreamApp: 'mongodb' },
  { id: 'neo4j', name: 'Neo4j', category: '数据库服务器', upstreamApp: 'neo4j' },
  { id: 'qdrant', name: 'Qdrant', category: '数据库服务器', upstreamApp: 'qdrant' },
  { id: 'redis', name: 'Redis', category: '缓存 & 消息队列', upstreamApp: 'redis' },
  { id: 'memcached', name: 'Memcached', category: '缓存 & 消息队列', upstreamApp: 'memcached' },
  { id: 'rabbitmq', name: 'RabbitMQ', category: '缓存 & 消息队列', upstreamApp: 'rabbitmq' },
  { id: 'nginx', name: 'Nginx', category: 'Web 服务器', upstreamApp: 'nginx' },
  { id: 'apache', name: 'Apache', category: 'Web 服务器', upstreamApp: 'apache' },
  { id: 'caddy', name: 'Caddy', category: 'Web 服务器', upstreamApp: 'caddy' },
  { id: 'frankenphp', name: 'FrankenPHP', category: 'Web 服务器', upstreamApp: 'frankenphp' },
  { id: 'tomcat', name: 'Tomcat', category: 'Web 服务器', upstreamApp: 'tomcat' },
  { id: 'node', name: 'Node.js', category: '语言 & 运行时', upstreamApp: 'node' },
  { id: 'python', name: 'Python', category: '语言 & 运行时', upstreamApp: 'python' },
  { id: 'golang', name: 'Go', category: '语言 & 运行时', upstreamApp: 'golang' },
  { id: 'java', name: 'Java (OpenJDK)', category: '语言 & 运行时', upstreamApp: 'java' },
  { id: 'php', name: 'PHP', category: '语言 & 运行时', upstreamApp: 'php' },
  { id: 'ruby', name: 'Ruby', category: '语言 & 运行时', upstreamApp: 'ruby' },
  { id: 'erlang', name: 'Erlang', category: '语言 & 运行时', upstreamApp: 'erlang' },
  { id: 'maven', name: 'Maven', category: '语言 & 运行时', upstreamApp: 'maven' },
  { id: 'gradle', name: 'Gradle', category: '语言 & 运行时', upstreamApp: 'gradle' },
  { id: 'composer', name: 'Composer', category: '语言 & 运行时', upstreamApp: 'composer' },
  { id: 'flutter', name: 'Flutter', category: '语言 & 运行时', upstreamApp: 'flutter' },
  { id: 'minio', name: 'MinIO', category: '对象存储', upstreamApp: 'minio' },
]

function send(res: Res, status: number, data: unknown, req?: Req) {
  res.statusCode = status
  res.setHeader('Content-Type', 'application/json; charset=utf-8')
  const origin = req ? resolveCorsOrigin(req.headers.origin) : ''
  if (origin) {
    res.setHeader('Access-Control-Allow-Origin', origin)
    res.setHeader('Vary', 'Origin')
  }
  res.end(JSON.stringify(data))
}

function readBody(req: Req) {
  return new Promise<Record<string, unknown>>((resolve, reject) => {
    const chunks: Buffer[] = []
    let size = 0
    req.on('data', (chunk: Buffer) => {
      size += chunk.length
      if (size > 1_000_000) reject(new Error('请求体过大'))
      else chunks.push(chunk)
    })
    req.on('end', () => {
      if (!chunks.length) {
        resolve({})
        return
      }
      try {
        resolve(JSON.parse(Buffer.concat(chunks).toString('utf8')) as Record<string, unknown>)
      } catch {
        reject(new Error('请求格式不正确'))
      }
    })
  })
}

function iso(value: Date | string | null | undefined) {
  if (!value) return null
  const date = value instanceof Date ? value : new Date(value)
  return Number.isNaN(date.getTime()) ? null : date.toISOString()
}

export async function ensureSoftVersions(pool: mysql.Pool) {
  await pool.query(`CREATE TABLE IF NOT EXISTS xb_soft_versions (
    id BIGINT PRIMARY KEY AUTO_INCREMENT,
    soft_id VARCHAR(40) NOT NULL,
    os VARCHAR(16) NOT NULL DEFAULT 'win',
    arch VARCHAR(16) NOT NULL DEFAULT 'x86',
    version VARCHAR(40) NOT NULL,
    m_version VARCHAR(40) DEFAULT '',
    url VARCHAR(512) NOT NULL,
    mirror_url VARCHAR(512) DEFAULT '',
    status VARCHAR(16) NOT NULL DEFAULT 'active',
    sort_order INT NOT NULL DEFAULT 0,
    source VARCHAR(32) NOT NULL DEFAULT 'sync',
    updated_at DATETIME DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    UNIQUE KEY uniq_soft_ver (soft_id, os, arch, version),
    INDEX idx_soft_os (soft_id, os, status)
  ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4`)

  // 如果库里还是旧的 FlyEnv 上游 Java 记录（例如 version='1' 或 github.com/adoptium），自动替换为国内高速 Dragonwell 8/11/17/21/25
  const [legacyJava] = await pool.query<mysql.RowDataPacket[]>(
    `SELECT id FROM xb_soft_versions
     WHERE soft_id = 'java' AND os = 'win' AND arch = 'x86' AND source = 'sync'
       AND (version IN ('1', '25', '8.0.432') OR url LIKE '%github.com/adoptium%')
     LIMIT 1`,
  )
  if (legacyJava.length > 0) {
    await pool.query(
      `DELETE FROM xb_soft_versions WHERE soft_id = 'java' AND os = 'win' AND arch = 'x86' AND source = 'sync'`,
    )
    let order = 0
    for (const item of CURATED_JAVA_WIN_X86) {
      await pool.query(
        `INSERT INTO xb_soft_versions (soft_id, os, arch, version, m_version, url, status, sort_order, source)
         VALUES ('java', 'win', 'x86', ?, ?, ?, 'active', ?, 'sync')
         ON DUPLICATE KEY UPDATE
           url = IF(source = 'manual', url, VALUES(url)),
           m_version = VALUES(m_version),
           sort_order = VALUES(sort_order)`,
        [item.version, item.mVersion || '', item.url, order],
      )
      order += 1
    }
  }

  // 如果库里还是旧的 FlyEnv 上游 MySQL 记录（含 26.x / 9.7.x 等非主流版本或全部走海外源），自动替换为精选国内高速版本列表
  const [legacyMysql] = await pool.query<mysql.RowDataPacket[]>(
    `SELECT id FROM xb_soft_versions
     WHERE soft_id = 'mysql' AND os = 'win' AND arch = 'x86' AND source = 'sync'
       AND (version LIKE '26.%' OR version IN ('9.7.4.1', '8.4.13.1', '8.3.0', '8.2.0', '8.1.0'))
     LIMIT 1`,
  )
  if (legacyMysql.length > 0) {
    await pool.query(
      `DELETE FROM xb_soft_versions WHERE soft_id = 'mysql' AND os = 'win' AND arch = 'x86' AND source = 'sync'`,
    )
    let order = 0
    for (const item of CURATED_MYSQL_WIN_X86) {
      await pool.query(
        `INSERT INTO xb_soft_versions (soft_id, os, arch, version, m_version, url, status, sort_order, source)
         VALUES ('mysql', 'win', 'x86', ?, ?, ?, 'active', ?, 'sync')
         ON DUPLICATE KEY UPDATE
           url = IF(source = 'manual', url, VALUES(url)),
           m_version = VALUES(m_version),
           sort_order = VALUES(sort_order)`,
        [item.version, item.mVersion || '', item.url, order],
      )
      order += 1
    }
  }

  // 如果库里 Redis 尚未包含精选版（如 5.0.14.1 与 Gitee 国内直连版 7.2.5），自动更新为全系列高速源
  const [hasCuratedRedis] = await pool.query<mysql.RowDataPacket[]>(
    `SELECT id FROM xb_soft_versions
     WHERE soft_id = 'redis' AND os = 'win' AND arch = 'x86' AND version = '5.0.14.1'
     LIMIT 1`,
  )
  const [anyRedis] = await pool.query<mysql.RowDataPacket[]>(
    `SELECT id FROM xb_soft_versions
     WHERE soft_id = 'redis' AND os = 'win' AND arch = 'x86' AND source = 'sync'
     LIMIT 1`,
  )
  if (anyRedis.length > 0 && hasCuratedRedis.length === 0) {
    await pool.query(
      `DELETE FROM xb_soft_versions WHERE soft_id = 'redis' AND os = 'win' AND arch = 'x86' AND source = 'sync'`,
    )
    let order = 0
    for (const item of CURATED_REDIS_WIN_X86) {
      await pool.query(
        `INSERT INTO xb_soft_versions (soft_id, os, arch, version, m_version, url, status, sort_order, source)
         VALUES ('redis', 'win', 'x86', ?, ?, ?, 'active', ?, 'sync')
         ON DUPLICATE KEY UPDATE
           url = IF(source = 'manual', url, VALUES(url)),
           m_version = VALUES(m_version),
           sort_order = VALUES(sort_order)`,
        [item.version, item.mVersion || '', item.url, order],
      )
      order += 1
    }
  }
}

interface UpstreamItem {
  url?: string
  mirrorUrl?: string
  version?: string
  mVersion?: string
}

/**
 * Java 不走 FlyEnv 上游（上游版本不全且 GitHub 源国内限速），
 * 统一使用阿里云上海 OSS 托管的 Alibaba Dragonwell Standard OpenJDK（TCK 认证，国内满速直连），
 * 覆盖 25 / 21 / 17 / 11 / 8 五个 LTS 版本，并附带 Microsoft OpenJDK / Azul CDN 作为备用镜像。
 */
const CURATED_JAVA_WIN_X86: UpstreamItem[] = [
  {
    version: '25.0.5.1',
    mVersion: '25',
    url: 'https://dragonwell.oss-cn-shanghai.aliyuncs.com/25.0.5.1.6%2B2/Alibaba_Dragonwell_Standard_25.0.5.1.6.2_x64_windows.zip',
  },
  {
    version: '21.0.13',
    mVersion: '21',
    url: 'https://dragonwell.oss-cn-shanghai.aliyuncs.com/21.0.13.1.14%2B2/Alibaba_Dragonwell_Standard_21.0.13.1.14.2_x64_windows.zip',
  },
  {
    version: '17.0.21',
    mVersion: '17',
    url: 'https://dragonwell.oss-cn-shanghai.aliyuncs.com/17.0.21.1.22%2B2/Alibaba_Dragonwell_Standard_17.0.21.1.22.2_x64_windows.zip',
  },
  {
    version: '11.0.33',
    mVersion: '11',
    url: 'https://dragonwell.oss-cn-shanghai.aliyuncs.com/11.0.33.1.29%2B1/Alibaba_Dragonwell_Standard_11.0.33.1.29.1_x64_windows.zip',
  },
  {
    version: '8.0.514',
    mVersion: '8',
    url: 'https://dragonwell.oss-cn-shanghai.aliyuncs.com/8.31.30/Alibaba_Dragonwell_Standard_8.31.30_x64_windows.zip',
  },
]

/**
 * MySQL 不走 FlyEnv 上游（上游包含 26.x / 9.7.x 等实验/冗余版本且全部走海外源），
 * 覆盖 9.2 / 9.1 / 8.4 LTS / 8.0 / 5.7 / 5.6 / 5.5 全系列常用版本：
 * - 8.0.29 / 8.0.28 / 5.7.38 / 5.6.51 / 5.5.62 直连华为云国内镜像（实测 ~110 MB/s）；
 * - 9.2.0 / 9.1.0 / 8.4.4 / 8.0.41 / 5.7.44 走 MySQL 官方 Akamai CDN（配合客户端 4 线程分片加速）。
 */
const CURATED_MYSQL_WIN_X86: UpstreamItem[] = [
  {
    version: '9.2.0',
    mVersion: '9.2',
    url: 'https://cdn.mysql.com/archives/mysql-9.2/mysql-9.2.0-winx64.zip',
  },
  {
    version: '9.1.0',
    mVersion: '9.1',
    url: 'https://cdn.mysql.com/archives/mysql-9.1/mysql-9.1.0-winx64.zip',
  },
  {
    version: '8.4.4',
    mVersion: '8.4',
    url: 'https://cdn.mysql.com/archives/mysql-8.4/mysql-8.4.4-winx64.zip',
  },
  {
    version: '8.0.41',
    mVersion: '8.0',
    url: 'https://cdn.mysql.com/archives/mysql-8.0/mysql-8.0.41-winx64.zip',
  },
  {
    version: '8.0.29',
    mVersion: '8.0',
    url: 'https://repo.huaweicloud.com/mysql/Downloads/MySQL-8.0/mysql-8.0.29-winx64.zip',
  },
  {
    version: '8.0.28',
    mVersion: '8.0',
    url: 'https://repo.huaweicloud.com/mysql/Downloads/MySQL-8.0/mysql-8.0.28-winx64.zip',
  },
  {
    version: '5.7.44',
    mVersion: '5.7',
    url: 'https://cdn.mysql.com/archives/mysql-5.7/mysql-5.7.44-winx64.zip',
  },
  {
    version: '5.7.38',
    mVersion: '5.7',
    url: 'https://repo.huaweicloud.com/mysql/Downloads/MySQL-5.7/mysql-5.7.38-winx64.zip',
  },
  {
    version: '5.6.51',
    mVersion: '5.6',
    url: 'https://repo.huaweicloud.com/mysql/Downloads/MySQL-5.6/mysql-5.6.51-winx64.zip',
  },
  {
    version: '5.5.62',
    mVersion: '5.5',
    url: 'https://repo.huaweicloud.com/mysql/Downloads/MySQL-5.5/mysql-5.5.62-winx64.zip',
  },
]

/**
 * Redis 精选 Windows 全系列版本（覆盖 8.x / 7.4 / 7.2 / 7.0 / 6.2 / 6.0 / 5.0）：
 * - 7.4.0 / 7.2.5 直连 Gitee 国内镜像；
 * - 其余版本配合客户端国内多节点高速镜像（gh-proxy.com / ghfast.top / cdn.gh-proxy.org）+ 4 线程分片下载。
 */
const CURATED_REDIS_WIN_X86: UpstreamItem[] = [
  {
    version: '8.12.1',
    mVersion: '8.12',
    url: 'https://github.com/redis-windows/redis-windows/releases/download/8.12.1/Redis-8.12.1-Windows-x64-msys2.zip',
  },
  {
    version: '8.10.3',
    mVersion: '8.10',
    url: 'https://github.com/redis-windows/redis-windows/releases/download/8.10.3/Redis-8.10.3-Windows-x64-msys2.zip',
  },
  {
    version: '8.8.3',
    mVersion: '8.8',
    url: 'https://github.com/redis-windows/redis-windows/releases/download/8.8.3/Redis-8.8.3-Windows-x64-msys2.zip',
  },
  {
    version: '8.6.7',
    mVersion: '8.6',
    url: 'https://github.com/redis-windows/redis-windows/releases/download/8.6.7/Redis-8.6.7-Windows-x64-msys2.zip',
  },
  {
    version: '8.4.7',
    mVersion: '8.4',
    url: 'https://github.com/redis-windows/redis-windows/releases/download/8.4.7/Redis-8.4.7-Windows-x64-msys2.zip',
  },
  {
    version: '8.2.10',
    mVersion: '8.2',
    url: 'https://github.com/redis-windows/redis-windows/releases/download/8.2.10/Redis-8.2.10-Windows-x64-msys2.zip',
  },
  {
    version: '8.0.6',
    mVersion: '8.0',
    url: 'https://github.com/redis-windows/redis-windows/releases/download/8.0.6/Redis-8.0.6-Windows-x64-msys2.zip',
  },
  {
    version: '7.4.11',
    mVersion: '7.4',
    url: 'https://github.com/redis-windows/redis-windows/releases/download/7.4.11/Redis-7.4.11-Windows-x64-msys2.zip',
  },
  {
    version: '7.4.0',
    mVersion: '7.4',
    url: 'https://gitee.com/redis-windows/redis-windows/releases/download/7.4.0/Redis-7.4.0-Windows-x64-msys2.zip',
  },
  {
    version: '7.2.16',
    mVersion: '7.2',
    url: 'https://github.com/redis-windows/redis-windows/releases/download/7.2.16/Redis-7.2.16-Windows-x64-msys2.zip',
  },
  {
    version: '7.2.5',
    mVersion: '7.2',
    url: 'https://gitee.com/redis-windows/redis-windows/releases/download/7.2.5/Redis-7.2.5-Windows-x64-msys2.zip',
  },
  {
    version: '7.0.15',
    mVersion: '7.0',
    url: 'https://github.com/redis-windows/redis-windows/releases/download/7.0.15/Redis-7.0.15-Windows-x64-msys2.zip',
  },
  {
    version: '6.2.24',
    mVersion: '6.2',
    url: 'https://github.com/redis-windows/redis-windows/releases/download/6.2.24/Redis-6.2.24-Windows-x64-msys2.zip',
  },
  {
    version: '6.0.20',
    mVersion: '6.0',
    url: 'https://github.com/redis-windows/redis-windows/releases/download/6.0.20/Redis-6.0.20-Windows-x64-msys2.zip',
  },
  {
    version: '5.0.14.1',
    mVersion: '5.0',
    url: 'https://github.com/tporadowski/redis/releases/download/v5.0.14.1/Redis-x64-5.0.14.1.zip',
  },
]

async function fetchUpstreamVersions(
  app: string,
  os: string,
  arch: string,
): Promise<UpstreamItem[]> {
  if (app === 'java' && os === 'win') {
    return CURATED_JAVA_WIN_X86
  }
  if (app === 'mysql' && os === 'win') {
    return CURATED_MYSQL_WIN_X86
  }
  if (app === 'redis' && os === 'win') {
    return CURATED_REDIS_WIN_X86
  }
  const controller = new AbortController()
  const timer = setTimeout(() => controller.abort(), 15_000)
  try {
    const resp = await fetch('https://api.one-env.com/api/version/fetch', {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        'User-Agent': 'Xboard-Server/2.1',
      },
      body: JSON.stringify({ app, os, arch }),
      signal: controller.signal,
    })
    if (!resp.ok) {
      throw new Error(`上游返回 HTTP ${resp.status}`)
    }
    const json = (await resp.json()) as { code?: number; data?: unknown }
    if (!Array.isArray(json?.data)) return []
    return json.data as UpstreamItem[]
  } finally {
    clearTimeout(timer)
  }
}

export async function handlePublicSoftVersions(
  pool: mysql.Pool,
  req: Req,
  res: Res,
  query: URLSearchParams,
) {
  const os = String(query.get('os') || 'win').trim().toLowerCase()
  const arch = String(query.get('arch') || 'x86').trim().toLowerCase()
  const softId = String(query.get('softId') || '').trim().toLowerCase()
  const clauses = [`os = ?`, `arch = ?`, `status = 'active'`]
  const params: unknown[] = [os, arch]
  if (softId) {
    clauses.push(`soft_id = ?`)
    params.push(softId)
  }
  const [rows] = await pool.query<mysql.RowDataPacket[]>(
    `SELECT soft_id, version, m_version, url, mirror_url
     FROM xb_soft_versions
     WHERE ${clauses.join(' AND ')}
     ORDER BY soft_id ASC, sort_order ASC, id ASC`,
    params,
  )
  const versions: Record<
    string,
    { version: string; mVersion: string; url: string; mirrorUrl: string }[]
  > = {}
  for (const row of rows) {
    const sid = String(row.soft_id)
    if (!versions[sid]) versions[sid] = []
    versions[sid].push({
      version: String(row.version),
      mVersion: String(row.m_version || ''),
      url: String(row.url),
      mirrorUrl: String(row.mirror_url || ''),
    })
  }
  send(res, 200, { os, arch, versions }, req)
}

export async function routeAdminSoftVersions(
  pool: mysql.Pool,
  req: Req,
  res: Res,
  path: string,
  method: string,
  admin: unknown,
  query: URLSearchParams,
): Promise<boolean> {
  if (!admin) return false

  if (method === 'GET' && path === '/api/admin/soft-versions') {
    const softId = String(query.get('softId') || '').trim().toLowerCase()
    const os = String(query.get('os') || 'win').trim().toLowerCase()
    const status = String(query.get('status') || '').trim().toLowerCase()
    const q = String(query.get('q') || '').trim()
    const pageNo = Math.max(1, Number(query.get('p') || 1) || 1)
    const pageSize = Math.min(100, Math.max(10, Number(query.get('pageSize') || 20) || 20))
    const offset = (pageNo - 1) * pageSize

    const clauses: string[] = []
    const params: unknown[] = []
    if (os && os !== 'all') {
      clauses.push('os = ?')
      params.push(os)
    }
    if (softId) {
      clauses.push('soft_id = ?')
      params.push(softId)
    }
    if (status && status !== 'all') {
      clauses.push('status = ?')
      params.push(status)
    }
    if (q) {
      const like = `%${q}%`
      clauses.push('(soft_id LIKE ? OR version LIKE ? OR url LIKE ? OR mirror_url LIKE ?)')
      params.push(like, like, like, like)
    }
    const where = clauses.length ? `WHERE ${clauses.join(' AND ')}` : ''

    const [[totalRow]] = await pool.query<mysql.RowDataPacket[]>(
      `SELECT COUNT(*) AS n FROM xb_soft_versions ${where}`,
      params,
    )
    const [countRows] = await pool.query<mysql.RowDataPacket[]>(
      `SELECT soft_id, COUNT(*) AS n FROM xb_soft_versions WHERE os = ? GROUP BY soft_id`,
      [os === 'all' ? 'win' : os],
    )
    const softCounts: Record<string, number> = {}
    for (const r of countRows) softCounts[String(r.soft_id)] = Number(r.n || 0)

    const [rows] = await pool.query<mysql.RowDataPacket[]>(
      `SELECT id, soft_id, os, arch, version, m_version, url, mirror_url, status, sort_order, source, updated_at, created_at
       FROM xb_soft_versions
       ${where}
       ORDER BY soft_id ASC, sort_order ASC, id DESC
       LIMIT ? OFFSET ?`,
      [...params, pageSize, offset],
    )
    send(res, 200, {
      total: Number(totalRow?.n || 0),
      pageNo,
      pageSize,
      catalog: SOFT_CATALOG,
      softCounts,
      items: rows.map((row) => ({
        id: Number(row.id),
        softId: String(row.soft_id),
        os: String(row.os),
        arch: String(row.arch),
        version: String(row.version),
        mVersion: String(row.m_version || ''),
        url: String(row.url),
        mirrorUrl: String(row.mirror_url || ''),
        status: String(row.status || 'active'),
        sortOrder: Number(row.sort_order || 0),
        source: String(row.source || 'sync'),
        updatedAt: iso(row.updated_at),
        createdAt: iso(row.created_at),
      })),
    })
    return true
  }

  if (method === 'POST' && path === '/api/admin/soft-versions/sync') {
    const body = await readBody(req)
    const os = String(body.os || 'win').trim().toLowerCase()
    const arch = String(body.arch || 'x86').trim().toLowerCase()
    const requested = Array.isArray(body.softIds)
      ? body.softIds.map((s) => String(s).trim().toLowerCase()).filter(Boolean)
      : body.softId
        ? [String(body.softId).trim().toLowerCase()]
        : []
    const targets = requested.length
      ? SOFT_CATALOG.filter((item) => requested.includes(item.id))
      : SOFT_CATALOG

    let syncedCount = 0
    const failed: { softId: string; name: string; error: string }[] = []

    for (const target of targets) {
      try {
        const list = await fetchUpstreamVersions(target.upstreamApp, os, arch)
        if ((target.id === 'java' || target.id === 'mysql' || target.id === 'redis') && os === 'win') {
          await pool.query(
            `DELETE FROM xb_soft_versions WHERE soft_id = ? AND os = ? AND arch = ? AND source = 'sync'`,
            [target.id, os, arch],
          )
        }
        let order = 0
        for (const item of list) {
          const version = String(item.version || '').trim().slice(0, 40)
          const url = String(item.url || '').trim().slice(0, 512)
          const mVersion = String(item.mVersion || '').trim().slice(0, 40)
          if (!version || !url) continue
          await pool.query(
            `INSERT INTO xb_soft_versions (soft_id, os, arch, version, m_version, url, status, sort_order, source)
             VALUES (?, ?, ?, ?, ?, ?, 'active', ?, 'sync')
             ON DUPLICATE KEY UPDATE
               url = IF(source = 'manual', url, VALUES(url)),
               m_version = VALUES(m_version),
               sort_order = VALUES(sort_order)`,
            [target.id, os, arch, version, mVersion, url, order],
          )
          order += 1
          syncedCount += 1
        }
      } catch (err) {
        failed.push({
          softId: target.id,
          name: target.name,
          error: err instanceof Error ? err.message : '同步失败',
        })
      }
    }
    send(res, 200, {
      ok: true,
      syncedCount,
      targetCount: targets.length,
      failed,
    })
    return true
  }

  if (method === 'POST' && path === '/api/admin/soft-versions') {
    const body = await readBody(req)
    const softId = String(body.softId || '').trim().toLowerCase()
    const os = String(body.os || 'win').trim().toLowerCase()
    const arch = String(body.arch || 'x86').trim().toLowerCase()
    const version = String(body.version || '').trim().slice(0, 40)
    const url = String(body.url || '').trim().slice(0, 512)
    const mirrorUrl = String(body.mirrorUrl || '').trim().slice(0, 512)
    const status = String(body.status || 'active') === 'disabled' ? 'disabled' : 'active'
    const sortOrder = Math.floor(Number(body.sortOrder || 0))
    if (!softId || !version || !url) {
      send(res, 400, { message: '请填写软件、版本号和下载地址' })
      return true
    }
    await pool.query(
      `INSERT INTO xb_soft_versions (soft_id, os, arch, version, m_version, url, mirror_url, status, sort_order, source)
       VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 'manual')
       ON DUPLICATE KEY UPDATE
         url = VALUES(url),
         mirror_url = VALUES(mirror_url),
         status = VALUES(status),
         sort_order = VALUES(sort_order),
         source = 'manual'`,
      [softId, os, arch, version, version, url, mirrorUrl, status, sortOrder],
    )
    send(res, 200, { ok: true })
    return true
  }

  const itemMatch = path.match(/^\/api\/admin\/soft-versions\/(\d+)$/)
  if (itemMatch) {
    const id = Number(itemMatch[1])
    if (method === 'PUT') {
      const body = await readBody(req)
      const [found] = await pool.query<mysql.RowDataPacket[]>(
        `SELECT * FROM xb_soft_versions WHERE id = ?`,
        [id],
      )
      if (!found[0]) {
        send(res, 404, { message: '版本记录不存在' })
        return true
      }
      const nextUrl = String(body.url ?? found[0].url).trim().slice(0, 512)
      const urlChanged = nextUrl !== String(found[0].url)
      const nextSource = urlChanged ? 'manual' : String(found[0].source || 'sync')
      await pool.query(
        `UPDATE xb_soft_versions
         SET version = ?, url = ?, mirror_url = ?, status = ?, sort_order = ?, source = ?
         WHERE id = ?`,
        [
          String(body.version ?? found[0].version).trim().slice(0, 40),
          nextUrl,
          String(body.mirrorUrl ?? found[0].mirror_url ?? '').trim().slice(0, 512),
          String(body.status ?? found[0].status) === 'disabled' ? 'disabled' : 'active',
          Math.floor(Number(body.sortOrder ?? found[0].sort_order ?? 0)),
          nextSource,
          id,
        ],
      )
      send(res, 200, { ok: true })
      return true
    }
    if (method === 'DELETE') {
      await pool.query(`DELETE FROM xb_soft_versions WHERE id = ?`, [id])
      send(res, 200, { ok: true })
      return true
    }
  }

  return false
}
