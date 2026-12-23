import { createHash, randomBytes, randomInt, scryptSync, timingSafeEqual } from 'node:crypto'

const SCRYPT_PREFIX = 'scrypt$'
const SCRYPT_KEYLEN = 32

export function sha256Hex(input: string): string {
  return createHash('sha256').update(input).digest('hex')
}

export function hashPassword(salt: string, password: string): string {
  const derived = scryptSync(password, salt, SCRYPT_KEYLEN).toString('hex')
  return `${SCRYPT_PREFIX}${derived}`
}

export function isLegacyHash(hash: string): boolean {
  return !hash.startsWith(SCRYPT_PREFIX)
}

export function passwordOk(hash: string, salt: string, password: string): boolean {
  if (!hash) return false
  if (hash.startsWith(SCRYPT_PREFIX)) {
    const expectedHex = hash.slice(SCRYPT_PREFIX.length)
    const actual = scryptSync(password, salt, SCRYPT_KEYLEN)
    const expected = Buffer.from(expectedHex, 'hex')
    return actual.length === expected.length && timingSafeEqual(actual, expected)
  }
  const actual = Buffer.from(sha256Hex(`${salt}:${password}`), 'utf8')
  const expected = Buffer.from(hash, 'utf8')
  return actual.length === expected.length && timingSafeEqual(actual, expected)
}

export function generateSalt(): string {
  return randomBytes(16).toString('hex')
}

export function generateVerifyCode(): string {
  return String(randomInt(0, 10000)).padStart(4, '0')
}

export function safeEqualStr(a: string, b: string): boolean {
  const bufA = Buffer.from(a, 'utf8')
  const bufB = Buffer.from(b, 'utf8')
  return bufA.length === bufB.length && timingSafeEqual(bufA, bufB)
}

interface RateBucket {
  count: number
  resetAt: number
}

const RATE_BUCKETS = new Map<string, RateBucket>()

/** 内存滑动窗口限流：超限时返回 false */
export function checkRateLimit(key: string, max: number, windowMs: number): boolean {
  const now = Date.now()
  if (RATE_BUCKETS.size > 10_000) {
    for (const [k, b] of RATE_BUCKETS) {
      if (b.resetAt <= now) RATE_BUCKETS.delete(k)
    }
  }
  const cur = RATE_BUCKETS.get(key)
  if (!cur || cur.resetAt <= now) {
    RATE_BUCKETS.set(key, { count: 1, resetAt: now + windowMs })
    return true
  }
  if (cur.count >= max) return false
  cur.count += 1
  return true
}

export function extractClientIp(
  headers: { [key: string]: string | string[] | undefined },
  remoteAddress?: string | null,
): string {
  const pick = (name: string) => {
    const val = headers[name] ?? headers[name.toLowerCase()]
    return Array.isArray(val) ? val[0] || '' : val || ''
  }
  const clean = (raw: string) => raw.trim().replace(/^::ffff:/i, '').slice(0, 64)
  const cf = pick('cf-connecting-ip')
  if (cf) return clean(cf)
  const forwarded = pick('x-forwarded-for')
  if (forwarded) return clean(forwarded.split(',')[0] || '')
  const real = pick('x-real-ip')
  if (real) return clean(real)
  if (remoteAddress) return clean(remoteAddress)
  return 'unknown'
}

const DEFAULT_ORIGINS = ['https://your-server.example', 'https://www.your-server.example']

function configuredOrigins(): string[] {
  const raw = (process.env.XB_CORS_ORIGINS || '').trim()
  if (!raw) return DEFAULT_ORIGINS
  return raw
    .split(',')
    .map((s) => s.trim().replace(/\/$/, ''))
    .filter(Boolean)
}

export function resolveCorsOrigin(originHeader: string | string[] | undefined): string {
  const origin = (Array.isArray(originHeader) ? originHeader[0] : originHeader || '').trim().replace(/\/$/, '')
  if (!origin) return ''
  if (
    /^https?:\/\/(localhost|127\.0\.0\.1)(:\d+)?$/i.test(origin) ||
    origin === 'tauri://localhost' ||
    origin === 'http://tauri.localhost' ||
    origin === 'https://tauri.localhost'
  ) {
    return origin
  }
  if (configuredOrigins().includes(origin)) return origin
  return ''
}
