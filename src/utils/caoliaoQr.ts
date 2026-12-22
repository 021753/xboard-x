export const CAOLIAO_QR_BASE = 'https://api.2dcode.biz/v1'

export type QrErrorCorrection = 'L' | 'M' | 'Q' | 'H'
export type QrImageFormat = 'png' | 'svg'

export interface CreateQrCodeOptions {
  data: string
  size?: number
  format?: QrImageFormat
  errorCorrection?: QrErrorCorrection
  border?: number
}

/** 草料免鉴权生成接口，与 cli.im 网站同源 */
export function buildCreateQrCodeUrl(opts: CreateQrCodeOptions): string {
  const params = new URLSearchParams()
  params.set('data', opts.data)
  const px = opts.size ?? 400
  params.set('size', `${px}x${px}`)
  const format = opts.format ?? 'png'
  if (format !== 'png') params.set('format', format)
  const ecc = opts.errorCorrection ?? 'M'
  if (ecc !== 'M') params.set('error_correction', ecc)
  const border = opts.border ?? 2
  if (border !== 2) params.set('border', String(border))
  return `${CAOLIAO_QR_BASE}/create-qr-code?${params.toString()}`
}
