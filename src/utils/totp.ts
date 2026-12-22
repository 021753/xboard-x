const BASE32 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567'

export type TotpAlgorithm = 'SHA1' | 'SHA256' | 'SHA512'

export interface TotpInput {
  secret: string
  period: number
  digits: number
  algorithm: TotpAlgorithm
  label: string
}

export interface TotpCode {
  code: string
  /** 当前窗口还剩多少秒，范围 1..period */
  remaining: number
  period: number
  /** 和 2fa.cn 一样的展示文本：密钥 | 验证码 */
  text: string
}

export function normalizeBase32(input: string) {
  return input.toUpperCase().replace(/[\s\-_]+/g, '').replace(/=+$/g, '')
}

export function decodeBase32(input: string) {
  const clean = normalizeBase32(input)
  if (!clean || /[^A-Z2-7]/.test(clean)) {
    throw new Error('密钥需要是 Base32，只包含 A-Z 和 2-7')
  }
  let bits = 0
  let value = 0
  const bytes: number[] = []
  for (const char of clean) {
    value = (value << 5) | BASE32.indexOf(char)
    bits += 5
    if (bits >= 8) {
      bits -= 8
      bytes.push((value >>> bits) & 0xff)
    }
  }
  if (!bytes.length) throw new Error('密钥太短，无法生成验证码')
  return Uint8Array.from(bytes)
}

function clampInt(raw: string | null, fallback: number, min: number, max: number) {
  const value = Number(raw)
  if (!Number.isFinite(value)) return fallback
  return Math.min(max, Math.max(min, Math.trunc(value)))
}

export function parseOtpInput(raw: string): TotpInput {
  const text = raw.trim()
  if (!text) throw new Error('请输入 2FA 密钥')
  if (/^otpauth:\/\//i.test(text)) {
    let url: URL
    try {
      url = new URL(text)
    } catch {
      throw new Error('otpauth 链接无法解析')
    }
    const secret = url.searchParams.get('secret') || ''
    if (!secret.trim()) throw new Error('链接里没有 secret')
    const algo = (url.searchParams.get('algorithm') || 'SHA1').toUpperCase().replace(/-/g, '')
    const algorithm: TotpAlgorithm = algo === 'SHA256' || algo === 'SHA512' ? algo : 'SHA1'
    return {
      secret,
      period: clampInt(url.searchParams.get('period'), 30, 15, 120),
      digits: clampInt(url.searchParams.get('digits'), 6, 6, 8),
      algorithm,
      label: decodeURIComponent(url.pathname.replace(/^\//, '')),
    }
  }
  return { secret: text, period: 30, digits: 6, algorithm: 'SHA1', label: '' }
}

const HASH: Record<TotpAlgorithm, 'SHA-1' | 'SHA-256' | 'SHA-512'> = {
  SHA1: 'SHA-1',
  SHA256: 'SHA-256',
  SHA512: 'SHA-512',
}

async function hotp(key: Uint8Array, counter: number, digits: number, algorithm: TotpAlgorithm) {
  const buf = new ArrayBuffer(8)
  const view = new DataView(buf)
  view.setUint32(0, Math.floor(counter / 0x100000000), false)
  view.setUint32(4, counter >>> 0, false)
  const cryptoKey = await crypto.subtle.importKey('raw', key, { name: 'HMAC', hash: HASH[algorithm] }, false, ['sign'])
  const mac = new Uint8Array(await crypto.subtle.sign('HMAC', cryptoKey, buf))
  const offset = mac[mac.length - 1] & 0x0f
  const bin =
    ((mac[offset] & 0x7f) << 24) |
    (mac[offset + 1] << 16) |
    (mac[offset + 2] << 8) |
    mac[offset + 3]
  return String(bin % 10 ** digits).padStart(digits, '0')
}

export async function generateTotp(input: TotpInput, now = Date.now()): Promise<TotpCode> {
  const secret = normalizeBase32(input.secret)
  const key = decodeBase32(secret)
  const counter = Math.floor(now / 1000 / input.period)
  const code = await hotp(key, counter, input.digits, input.algorithm)
  const elapsed = Math.floor(now / 1000) % input.period
  const remaining = elapsed === 0 ? input.period : input.period - elapsed
  const text = `${secret} | ${code}`
  return { code, remaining, period: input.period, text }
}
