import { createHash } from 'node:crypto'
import { safeEqualStr } from './security'

const PAY_API = (process.env.PAY_API || '').replace(/\/$/, '')
const PAY_PID = String(process.env.PAY_PID || '').trim()
const PAY_KEY = String(process.env.PAY_KEY || '').trim()
const PUBLIC_URL = (process.env.XB_PUBLIC_URL || 'https://your-server.example').replace(/\/$/, '')

function ensurePayConfigured() {
  if (!PAY_API || !PAY_PID || !PAY_KEY) {
    throw new Error('支付服务未配置，请设置 PAY_API / PAY_PID / PAY_KEY 环境变量')
  }
}

export type PayType = 'alipay' | 'wxpay'

export function publicUrl() {
  return PUBLIC_URL
}

export function originFromReq(req: { headers: Record<string, string | string[] | undefined> }) {
  const env = (process.env.XB_PUBLIC_URL || '').replace(/\/$/, '')
  if (env) return env
  const hostRaw = req.headers['x-forwarded-host'] ?? req.headers.host
  const host = (Array.isArray(hostRaw) ? hostRaw[0] : hostRaw || '').split(',')[0].trim()
  const protoRaw = req.headers['x-forwarded-proto']
  const proto = (Array.isArray(protoRaw) ? protoRaw[0] : protoRaw || 'https').split(',')[0].trim()
  if (host && !/localhost|127\.0\.0\.1/.test(host)) return `${proto}://${host}`
  return PUBLIC_URL
}

export function moneyText(value: number) {
  return Number(value || 0).toFixed(2)
}

export function signParams(params: Record<string, string | number | undefined | null>) {
  ensurePayConfigured()
  const keys = Object.keys(params)
    .filter((key) => {
      if (key === 'sign' || key === 'sign_type') return false
      const value = params[key]
      return value !== undefined && value !== null && String(value) !== ''
    })
    .sort()
  const raw = keys.map((key) => `${key}=${params[key]}`).join('&')
  return createHash('md5').update(`${raw}${PAY_KEY}`).digest('hex')
}

export function verifyNotify(query: Record<string, string>) {
  const sign = String(query.sign || '')
  if (!sign || !PAY_KEY) return false
  return safeEqualStr(sign.toLowerCase(), signParams(query))
}

export function deviceFromUa(ua: string) {
  const value = ua.toLowerCase()
  if (value.includes('micromessenger')) return 'wechat'
  if (value.includes('alipayclient')) return 'alipay'
  if (/iphone|android|mobile|ipad/.test(value)) return 'mobile'
  return 'pc'
}

export function clientIpFrom(req: { headers: Record<string, string | string[] | undefined>; socket?: { remoteAddress?: string } }) {
  const forwarded = req.headers['x-forwarded-for']
  const raw = Array.isArray(forwarded) ? forwarded[0] : forwarded
  if (raw) return raw.split(',')[0].trim().slice(0, 64)
  const real = req.headers['x-real-ip']
  const realIp = Array.isArray(real) ? real[0] : real
  if (realIp) return realIp.slice(0, 64)
  return (req.socket?.remoteAddress || '127.0.0.1').replace('::ffff:', '')
}

async function postForm(url: string, params: Record<string, string>) {
  const body = new URLSearchParams(params)
  const response = await fetch(url, {
    method: 'POST',
    headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
    body,
  })
  const text = await response.text()
  try {
    return JSON.parse(text) as Record<string, unknown>
  } catch {
    throw new Error(text.slice(0, 180) || '支付接口返回异常')
  }
}

export async function createPayment(input: {
  orderNo: string
  name: string
  money: number
  type: PayType
  clientIp: string
  device: string
  origin: string
}) {
  const origin = input.origin.replace(/\/$/, '')
  const params: Record<string, string> = {
    pid: PAY_PID,
    type: input.type,
    out_trade_no: input.orderNo,
    notify_url: `${origin}/api/pay/notify`,
    return_url: `${origin}/api/pay/return`,
    name: input.name.slice(0, 40),
    money: moneyText(input.money),
    clientip: input.clientIp || '127.0.0.1',
    device: input.device || 'pc',
    sign_type: 'MD5',
  }
  params.sign = signParams(params)
  const data = await postForm(`${PAY_API}/mapi.php`, params)
  if (Number(data.code) !== 1) {
    throw new Error(String(data.msg || '发起支付失败'))
  }
  return {
    tradeNo: String(data.trade_no || ''),
    payurl: String(data.payurl || ''),
    qrcode: String(data.qrcode || ''),
    urlscheme: String(data.urlscheme || ''),
  }
}

export async function queryPayment(orderNo: string) {
  const url = `${PAY_API}/api.php?act=order&pid=${encodeURIComponent(PAY_PID)}&key=${encodeURIComponent(PAY_KEY)}&out_trade_no=${encodeURIComponent(orderNo)}`
  const response = await fetch(url)
  const data = (await response.json().catch(() => ({}))) as { code?: number; status?: number; money?: string; type?: string; trade_no?: string }
  return {
    ok: Number(data.code) === 1,
    paid: Number(data.status) === 1,
    money: data.money,
    type: data.type,
    tradeNo: data.trade_no,
  }
}
