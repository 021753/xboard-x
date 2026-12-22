import { exportBytesFile } from '@/api'

export async function compressImage(file: Blob, quality: number, maxEdge: number) {
  const bitmap = await createImageBitmap(file)
  const scale = Math.min(1, maxEdge / Math.max(bitmap.width, bitmap.height))
  const width = Math.max(1, Math.round(bitmap.width * scale))
  const height = Math.max(1, Math.round(bitmap.height * scale))
  const canvas = document.createElement('canvas')
  canvas.width = width
  canvas.height = height
  const ctx = canvas.getContext('2d')
  if (!ctx) throw new Error('无法处理图片')
  ctx.fillStyle = '#ffffff'
  ctx.fillRect(0, 0, width, height)
  ctx.drawImage(bitmap, 0, 0, width, height)
  bitmap.close()
  const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, 'image/jpeg', quality))
  if (!blob) throw new Error('压缩失败')
  return { blob, width, height }
}

export interface CutoutOptions {
  tolerance: number
  /** true = 仅从边缘连通抠图（保护主体内部同色，如白色衣服/眼白）；false = 全局同色去除 */
  edgeConnected?: boolean
  /** 边缘羽化强度 0..3 */
  feather?: number
  /** 是否自动裁切四周空白透明区域 */
  trim?: boolean
  /** 可选纯色背景（如 '#ffffff' / '#438edb'），空字符串表示透明 PNG */
  bgColor?: string
}

export async function removeSolidBackground(file: Blob, options: number | CutoutOptions) {
  const opts: CutoutOptions =
    typeof options === 'number'
      ? { tolerance: options, edgeConnected: true, feather: 1, trim: false, bgColor: '' }
      : { edgeConnected: true, feather: 1, trim: false, bgColor: '', ...options }

  const bitmap = await createImageBitmap(file)
  const maxEdge = 2000
  const scale = Math.min(1, maxEdge / Math.max(bitmap.width, bitmap.height))
  const width = Math.max(1, Math.round(bitmap.width * scale))
  const height = Math.max(1, Math.round(bitmap.height * scale))
  const canvas = document.createElement('canvas')
  canvas.width = width
  canvas.height = height
  const ctx = canvas.getContext('2d', { willReadFrequently: true })
  if (!ctx) throw new Error('无法处理图片')
  ctx.drawImage(bitmap, 0, 0, width, height)
  bitmap.close()

  const image = ctx.getImageData(0, 0, width, height)
  const data = image.data
  const total = width * height

  // 采样四边像素计算背景基准色（抗单个角有杂色干扰）
  let bgR = 0
  let bgG = 0
  let bgB = 0
  let samples = 0
  const addSample = (x: number, y: number) => {
    const idx = (y * width + x) * 4
    if (data[idx + 3] < 20) return
    bgR += data[idx]
    bgG += data[idx + 1]
    bgB += data[idx + 2]
    samples += 1
  }
  const stepX = Math.max(1, Math.floor(width / 16))
  const stepY = Math.max(1, Math.floor(height / 16))
  for (let x = 0; x < width; x += stepX) {
    addSample(x, 0)
    addSample(x, height - 1)
  }
  for (let y = 0; y < height; y += stepY) {
    addSample(0, y)
    addSample(width - 1, y)
  }
  if (samples > 0) {
    bgR /= samples
    bgG /= samples
    bgB /= samples
  } else {
    bgR = 255
    bgG = 255
    bgB = 255
  }

  const tol = Math.max(1, opts.tolerance)
  const hardLimit = tol * tol * 3
  const softLimit = (tol * 1.45) ** 2 * 3

  const colorDistSq = (pixelIndex: number) => {
    const i = pixelIndex * 4
    const dr = data[i] - bgR
    const dg = data[i + 1] - bgG
    const db = data[i + 2] - bgB
    return dr * dr + dg * dg + db * db
  }

  // 0 = 前景, 1 = 背景
  const bgMask = new Uint8Array(total)

  if (opts.edgeConnected !== false) {
    // 从四条边界出发 BFS 洪泛填充，只去除与外边缘连通的背景区域，保护人物内部白色衣服/眼白
    const visited = new Uint8Array(total)
    const queue = new Int32Array(total)
    let head = 0
    let tail = 0

    const tryEnqueue = (p: number) => {
      if (visited[p]) return
      visited[p] = 1
      if (data[p * 4 + 3] < 20 || colorDistSq(p) <= hardLimit) {
        bgMask[p] = 1
        queue[tail++] = p
      }
    }

    for (let x = 0; x < width; x += 1) {
      tryEnqueue(x)
      tryEnqueue((height - 1) * width + x)
    }
    for (let y = 1; y < height - 1; y += 1) {
      tryEnqueue(y * width)
      tryEnqueue(y * width + (width - 1))
    }

    while (head < tail) {
      const p = queue[head++]
      const x = p % width
      const y = (p - x) / width
      if (x > 0) tryEnqueue(p - 1)
      if (x + 1 < width) tryEnqueue(p + 1)
      if (y > 0) tryEnqueue(p - width)
      if (y + 1 < height) tryEnqueue(p + width)
    }
  } else {
    for (let p = 0; p < total; p += 1) {
      if (colorDistSq(p) <= hardLimit) bgMask[p] = 1
    }
  }

  // 清除背景像素，并对紧邻背景的边缘前景像素做柔化去白边
  const feather = Math.max(0, Math.min(3, Math.round(opts.feather ?? 1)))
  for (let p = 0; p < total; p += 1) {
    if (bgMask[p]) {
      data[p * 4 + 3] = 0
    }
  }

  if (feather > 0) {
    for (let y = 0; y < height; y += 1) {
      for (let x = 0; x < width; x += 1) {
        const p = y * width + x
        if (bgMask[p]) continue
        // 检查是否邻接背景像素
        let nearBg = false
        for (let dy = -feather; dy <= feather && !nearBg; dy += 1) {
          const ny = y + dy
          if (ny < 0 || ny >= height) continue
          for (let dx = -feather; dx <= feather; dx += 1) {
            const nx = x + dx
            if (nx < 0 || nx >= width) continue
            if (bgMask[ny * width + nx]) {
              nearBg = true
              break
            }
          }
        }
        if (nearBg) {
          const d = colorDistSq(p)
          if (d <= softLimit) {
            const ratio = Math.max(0, Math.min(1, (d - hardLimit * 0.5) / Math.max(1, softLimit - hardLimit * 0.5)))
            data[p * 4 + 3] = Math.round(data[p * 4 + 3] * ratio)
          }
        }
      }
    }
  }

  ctx.putImageData(image, 0, 0)

  // 可选：自动裁切四周全透明区域
  let outCanvas = canvas
  if (opts.trim) {
    let minX = width
    let minY = height
    let maxX = -1
    let maxY = -1
    for (let y = 0; y < height; y += 1) {
      for (let x = 0; x < width; x += 1) {
        if (data[(y * width + x) * 4 + 3] > 10) {
          if (x < minX) minX = x
          if (x > maxX) maxX = x
          if (y < minY) minY = y
          if (y > maxY) maxY = y
        }
      }
    }
    if (maxX >= minX && maxY >= minY) {
      const pad = 8
      const sx = Math.max(0, minX - pad)
      const sy = Math.max(0, minY - pad)
      const sw = Math.min(width - sx, maxX - minX + 1 + pad * 2)
      const sh = Math.min(height - sy, maxY - minY + 1 + pad * 2)
      const trimmed = document.createElement('canvas')
      trimmed.width = sw
      trimmed.height = sh
      const tctx = trimmed.getContext('2d')
      if (tctx) {
        tctx.drawImage(canvas, sx, sy, sw, sh, 0, 0, sw, sh)
        outCanvas = trimmed
      }
    }
  }

  // 可选：填充新底色（证件照换底）
  if (opts.bgColor) {
    const filled = document.createElement('canvas')
    filled.width = outCanvas.width
    filled.height = outCanvas.height
    const fctx = filled.getContext('2d')
    if (fctx) {
      fctx.fillStyle = opts.bgColor
      fctx.fillRect(0, 0, filled.width, filled.height)
      fctx.drawImage(outCanvas, 0, 0)
      outCanvas = filled
    }
  }

  const blob = await new Promise<Blob | null>((resolve) => outCanvas.toBlob(resolve, 'image/png'))
  if (!blob) throw new Error('导出失败')
  return blob
}

export async function downloadBlob(blob: Blob, name: string): Promise<string | null> {
  const extMatch = name.match(/\.([^.]+)$/)
  const extension = (extMatch?.[1] || 'bin').toLowerCase()

  if (typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window) {
    const bytes = Array.from(new Uint8Array(await blob.arrayBuffer()))
    try {
      const savedPath = await exportBytesFile({
        default_name: name,
        extension,
        filter_name: `${extension.toUpperCase()} 文件`,
        bytes,
      })
      return savedPath || null
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err)
      if (/取消|cancel/i.test(msg)) return null
      throw err
    }
  }

  const url = URL.createObjectURL(blob)
  const link = document.createElement('a')
  link.href = url
  link.download = name
  document.body.appendChild(link)
  link.click()
  link.remove()
  window.setTimeout(() => URL.revokeObjectURL(url), 1000)
  return name
}
