import type { Paragraph } from 'docx'
import type { jsPDF as JsPDFClass } from 'jspdf'
import type * as PdfjsType from 'pdfjs-dist'
import { exportBatchToFolder, officeConvertToPdf } from '@/api'
import { downloadBlob } from '@/utils/mediaTools'

let pdfjsPromise: Promise<typeof PdfjsType> | null = null
async function loadPdfjs(): Promise<typeof PdfjsType> {
  if (!pdfjsPromise) {
    pdfjsPromise = Promise.all([
      import('pdfjs-dist'),
      import('pdfjs-dist/build/pdf.worker.min.mjs?url'),
    ]).then(([pdfjsMod, workerMod]) => {
      pdfjsMod.GlobalWorkerOptions.workerSrc = workerMod.default
      return pdfjsMod
    })
  }
  return pdfjsPromise
}

export interface ConvertOutput {
  savedPath: string
  engine: string
  pages?: number
  detail?: string
}

export interface RenderedPdfPage {
  page: number
  name: string
  dataUrl: string
  blob: Blob
  width: number
  height: number
}

type ProgressFn = (text: string) => void

interface PdfTextItem {
  str?: string
  transform?: number[]
  height?: number
}

function extractStyledLines(items: PdfTextItem[]) {
  const rows: { y: number; fontSize: number; parts: { x: number; text: string }[] }[] = []
  for (const item of items) {
    const text = item.str || ''
    if (!text.trim() || !item.transform) continue
    const x = item.transform[4] || 0
    const y = item.transform[5] || 0
    const fontSize = Math.abs(item.transform[0] || item.transform[3] || item.height || 12)
    const row = rows.find((entry) => Math.abs(entry.y - y) < Math.max(2.5, fontSize * 0.35))
    if (row) {
      row.parts.push({ x, text })
      row.fontSize = Math.max(row.fontSize, fontSize)
    } else {
      rows.push({ y, fontSize, parts: [{ x, text }] })
    }
  }
  return rows
    .sort((a, b) => b.y - a.y)
    .map((row) => ({
      fontSize: row.fontSize,
      text: row.parts
        .sort((a, b) => a.x - b.x)
        .map((part) => part.text)
        .join('')
        .replace(/\s+/g, ' ')
        .trim(),
    }))
    .filter((r) => Boolean(r.text))
}

async function renderPdfPageAsJpg(
  page: PdfjsType.PDFPageProxy,
  scale = 2,
): Promise<{ data: Uint8Array; width: number; height: number }> {
  const viewport = page.getViewport({ scale })
  const canvas = document.createElement('canvas')
  canvas.width = Math.max(1, Math.floor(viewport.width))
  canvas.height = Math.max(1, Math.floor(viewport.height))
  const ctx = canvas.getContext('2d')
  if (!ctx) throw new Error('画布初始化失败')
  ctx.fillStyle = '#ffffff'
  ctx.fillRect(0, 0, canvas.width, canvas.height)
  await page.render({ canvasContext: ctx, viewport }).promise
  const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, 'image/jpeg', 0.92))
  if (!blob) throw new Error('页面渲染失败')
  const data = new Uint8Array(await blob.arrayBuffer())
  // 适配 Word A4 可打印区域（约 590px × 830px）
  const maxW = 590
  const maxH = 820
  const ratio = Math.min(maxW / canvas.width, maxH / canvas.height, 1)
  return {
    data,
    width: Math.max(1, Math.round(canvas.width * ratio)),
    height: Math.max(1, Math.round(canvas.height * ratio)),
  }
}

export async function pdfToWord(file: File, onProgress?: ProgressFn): Promise<ConvertOutput | null> {
  onProgress?.('正在解析 PDF 文档…')
  const [pdfjs, { Document, HeadingLevel, ImageRun, Packer, Paragraph, TextRun }] = await Promise.all([
    loadPdfjs(),
    import('docx'),
  ])
  const data = new Uint8Array(await file.arrayBuffer())
  const pdf = await pdfjs.getDocument({ data }).promise

  interface PageData {
    index: number
    rows: { fontSize: number; text: string }[]
    image?: { data: Uint8Array; width: number; height: number }
  }

  const pagesData: PageData[] = []
  let textPageCount = 0
  let imagePageCount = 0

  for (let index = 1; index <= pdf.numPages; index += 1) {
    onProgress?.(`正在解析第 ${index} / ${pdf.numPages} 页…`)
    const page = await pdf.getPage(index)
    const content = await page.getTextContent()
    const pageRows = extractStyledLines(content.items as PdfTextItem[])
    if (pageRows.length) {
      textPageCount += 1
      pagesData.push({ index, rows: pageRows })
    } else {
      onProgress?.(`第 ${index} / ${pdf.numPages} 页无文字层，正在高清渲染嵌入…`)
      const img = await renderPdfPageAsJpg(page, 2)
      imagePageCount += 1
      pagesData.push({ index, rows: [], image: img })
    }
  }

  const sizes = pagesData
    .flatMap((p) => p.rows)
    .filter((r) => r.text.length > 0)
    .map((r) => r.fontSize)
    .sort((a, b) => a - b)
  const medianSize = sizes[Math.floor(sizes.length / 2)] || 12

  const paragraphs: Paragraph[] = []
  pagesData.forEach((pageInfo, idx) => {
    const needBreak = idx > 0
    if (pageInfo.image) {
      paragraphs.push(
        new Paragraph({
          pageBreakBefore: needBreak,
          children: [
            new ImageRun({
              type: 'jpg',
              data: pageInfo.image.data,
              transformation: {
                width: pageInfo.image.width,
                height: pageInfo.image.height,
              },
            }),
          ],
        }),
      )
      return
    }
    pageInfo.rows.forEach((row, rIdx) => {
      const pageBreakBefore = needBreak && rIdx === 0
      if (row.fontSize >= medianSize * 1.45 && row.text.length <= 60) {
        paragraphs.push(
          new Paragraph({
            pageBreakBefore,
            heading: HeadingLevel.HEADING_1,
            spacing: { before: 200, after: 120 },
            children: [new TextRun({ text: row.text, bold: true })],
          }),
        )
      } else if (row.fontSize >= medianSize * 1.2 && row.text.length <= 80) {
        paragraphs.push(
          new Paragraph({
            pageBreakBefore,
            heading: HeadingLevel.HEADING_2,
            spacing: { before: 160, after: 80 },
            children: [new TextRun({ text: row.text, bold: true })],
          }),
        )
      } else {
        paragraphs.push(
          new Paragraph({
            pageBreakBefore,
            spacing: { after: 100 },
            children: [new TextRun({ text: row.text })],
          }),
        )
      }
    })
  })

  onProgress?.('正在生成 Word 文档…')
  const doc = new Document({ sections: [{ children: paragraphs }] })
  const blob = await Packer.toBlob(doc)
  const name = file.name.replace(/\.pdf$/i, '') || 'document'
  const savedPath = await downloadBlob(blob, `${name}.docx`)
  if (!savedPath) return null

  const engine =
    textPageCount > 0 && imagePageCount === 0
      ? '内置文本排版引擎'
      : textPageCount === 0
        ? '图片保真模式（扫描件 / 图片型 PDF）'
        : '文本 + 图片混合引擎'
  const detail =
    textPageCount === 0
      ? `共 ${pdf.numPages} 页（未检测到可选中文字层，已高清渲染并原样嵌入 Word）`
      : imagePageCount === 0
        ? `共提取 ${pdf.numPages} 页可编辑文字`
        : `共 ${pdf.numPages} 页（${textPageCount} 页提取文字，${imagePageCount} 页原样嵌入图片）`

  return {
    savedPath,
    engine,
    pages: pdf.numPages,
    detail,
  }
}

/**
 * 在分页边界附近向上寻找整行纯白像素，避免将一行文字拦腰截断
 */
function findSmartPageBreak(
  ctx: CanvasRenderingContext2D,
  width: number,
  targetY: number,
  minY: number,
): number {
  const scanLimit = Math.min(180, Math.max(0, targetY - minY - 40))
  if (scanLimit <= 0) return targetY
  const startY = Math.max(minY, targetY - scanLimit)
  const height = targetY - startY
  if (height <= 0) return targetY
  const data = ctx.getImageData(0, startY, width, height).data
  const stepX = Math.max(1, Math.floor(width / 160))
  for (let row = height - 1; row >= 0; row -= 1) {
    let allWhite = true
    const rowOffset = row * width * 4
    for (let x = 0; x < width; x += stepX) {
      const idx = rowOffset + x * 4
      if (data[idx] < 246 || data[idx + 1] < 246 || data[idx + 2] < 246) {
        allWhite = false
        break
      }
    }
    if (allWhite) return startY + row
  }
  return targetY
}

export async function wordToPdf(
  file: File,
  localPath?: string,
  onProgress?: ProgressFn,
): Promise<ConvertOutput | null> {
  const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
  if (isTauri && localPath) {
    onProgress?.('正在尝试本机 LibreOffice 高保真转换…')
    try {
      const nativeRes = await officeConvertToPdf(localPath)
      return {
        savedPath: nativeRes.saved_path,
        engine: nativeRes.engine,
        detail: '原生排版与可选文字已完整保留',
      }
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err)
      if (/取消|cancel/i.test(msg)) return null
      if (!msg.includes('NO_NATIVE_ENGINE')) {
        // LibreOffice 报错但不是未安装，若为 .doc 则直接抛出，.docx 尝试回退内置引擎
        if (/\.doc$/i.test(file.name)) throw new Error(msg)
      }
    }
  }

  if (/\.doc$/i.test(file.name) && !/\.docx$/i.test(file.name)) {
    throw new Error('旧版 .doc 格式需要本机安装 LibreOffice 才能转换，或先另存为 .docx')
  }

  onProgress?.('正在解析 Word 文档…')
  const [{ default: mammoth }, { default: html2canvas }, { jsPDF }] = await Promise.all([
    import('mammoth'),
    import('html2canvas'),
    import('jspdf'),
  ])
  const result = await mammoth.convertToHtml({ arrayBuffer: await file.arrayBuffer() })
  const html = result.value.trim()
  if (!html) throw new Error('这份 Word 里没有可转换的内容')

function sanitizeDocxHtml(raw: string): string {
  const doc = new DOMParser().parseFromString(raw, 'text/html')
  const blockedTags = 'script,iframe,object,embed,link,style,meta,base,form'
  doc.body.querySelectorAll(blockedTags).forEach((el) => el.remove())
  doc.body.querySelectorAll('*').forEach((el) => {
    for (const attr of Array.from(el.attributes)) {
      const name = attr.name.toLowerCase()
      const val = attr.value.trim()
      if (name.startsWith('on') || name === 'srcdoc') {
        el.removeAttribute(attr.name)
        continue
      }
      if (name === 'href' || name === 'src' || name === 'xlink:href') {
        const safe =
          val.startsWith('#') ||
          /^https?:\/\//i.test(val) ||
          /^mailto:/i.test(val) ||
          /^data:image\/(png|jpe?g|gif|webp|bmp);base64,/i.test(val)
        if (!safe) el.removeAttribute(attr.name)
      }
    }
  })
  return doc.body.innerHTML
}

  onProgress?.('正在渲染页面与智能分页…')
  const host = document.createElement('div')
  host.className = 'xb-docx-pdf-host'
  host.style.cssText =
    'position:fixed;left:-10000px;top:0;width:720px;padding:36px 40px;background:#fff;color:#111;font:15px/1.75 -apple-system,BlinkMacSystemFont,"PingFang SC","Microsoft YaHei",sans-serif;box-sizing:border-box;'
  const styleEl = document.createElement('style')
  styleEl.textContent = `
    .xb-docx-pdf-host h1,.xb-docx-pdf-host h2,.xb-docx-pdf-host h3,.xb-docx-pdf-host h4 { margin: 16px 0 8px; line-height: 1.4; color: #111; }
    .xb-docx-pdf-host h1 { font-size: 22px; } .xb-docx-pdf-host h2 { font-size: 18px; } .xb-docx-pdf-host h3 { font-size: 16px; }
    .xb-docx-pdf-host p { margin: 0 0 10px; }
    .xb-docx-pdf-host table { width: 100%; border-collapse: collapse; margin: 12px 0; font-size: 13px; }
    .xb-docx-pdf-host th, .xb-docx-pdf-host td { border: 1px solid #d4d4d8; padding: 6px 8px; text-align: left; }
    .xb-docx-pdf-host th { background: #f4f4f5; font-weight: 600; }
    .xb-docx-pdf-host img { max-width: 100%; height: auto; display: block; margin: 8px 0; }
    .xb-docx-pdf-host ul, .xb-docx-pdf-host ol { padding-left: 22px; margin: 6px 0 10px; }
  `
  host.appendChild(styleEl)
  const contentWrap = document.createElement('div')
  contentWrap.innerHTML = sanitizeDocxHtml(html)
  host.appendChild(contentWrap)
  document.body.appendChild(host)

  try {
    const canvas = await html2canvas(host, { scale: 2, backgroundColor: '#ffffff', useCORS: true })
    const ctx = canvas.getContext('2d', { willReadFrequently: true })
    const pdf = new jsPDF({ unit: 'pt', format: 'a4' })
    const pageWidth = pdf.internal.pageSize.getWidth()
    const pageHeight = pdf.internal.pageSize.getHeight()
    const margin = 28
    const contentWidthPt = pageWidth - margin * 2
    const contentHeightPt = pageHeight - margin * 2
    const pxPerPt = canvas.width / contentWidthPt
    const maxSliceHeightPx = Math.floor(contentHeightPt * pxPerPt)

    let cursorY = 0
    let pageCount = 0
    while (cursorY < canvas.height) {
      let nextY = Math.min(canvas.height, cursorY + maxSliceHeightPx)
      if (nextY < canvas.height && ctx) {
        nextY = findSmartPageBreak(ctx, canvas.width, nextY, cursorY)
        if (nextY <= cursorY + 20) nextY = Math.min(canvas.height, cursorY + maxSliceHeightPx)
      }
      const sliceH = nextY - cursorY
      if (sliceH <= 0) break

      const sliceCanvas = document.createElement('canvas')
      sliceCanvas.width = canvas.width
      sliceCanvas.height = sliceH
      const sctx = sliceCanvas.getContext('2d')
      if (sctx) {
        sctx.fillStyle = '#ffffff'
        sctx.fillRect(0, 0, sliceCanvas.width, sliceCanvas.height)
        sctx.drawImage(canvas, 0, cursorY, canvas.width, sliceH, 0, 0, canvas.width, sliceH)
      }
      const imgData = sliceCanvas.toDataURL('image/jpeg', 0.93)
      const sliceHeightPt = sliceH / pxPerPt
      if (pageCount > 0) pdf.addPage()
      pdf.addImage(imgData, 'JPEG', margin, margin, contentWidthPt, sliceHeightPt)
      pageCount += 1
      cursorY = nextY
    }

    onProgress?.('等待选择保存路径…')
    const blob = pdf.output('blob')
    const name = file.name.replace(/\.docx?$/i, '') || 'document'
    const savedPath = await downloadBlob(blob, `${name}.pdf`)
    if (!savedPath) return null
    return {
      savedPath,
      engine: '内置智能分页引擎',
      pages: pageCount,
      detail: `共生成 ${pageCount} 页（安装 LibreOffice 可自动升级为可选文字高保真模式）`,
    }
  } finally {
    host.remove()
  }
}

function loadImageElement(file: File): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const url = URL.createObjectURL(file)
    const img = new Image()
    img.onload = () => {
      URL.revokeObjectURL(url)
      resolve(img)
    }
    img.onerror = () => {
      URL.revokeObjectURL(url)
      reject(new Error(`无法读取图片：${file.name}`))
    }
    img.src = url
  })
}

export async function imagesToPdf(
  files: File[],
  options: { pageMode: 'a4' | 'fit'; marginPt: number },
  onProgress?: ProgressFn,
): Promise<ConvertOutput | null> {
  if (!files.length) throw new Error('请先添加至少一张图片')
  const { jsPDF } = await import('jspdf')
  let pdf: JsPDFClass | null = null

  for (let i = 0; i < files.length; i += 1) {
    const file = files[i]
    onProgress?.(`正在处理第 ${i + 1} / ${files.length} 张图片…`)
    const img = await loadImageElement(file)
    const canvas = document.createElement('canvas')
    canvas.width = img.naturalWidth || img.width
    canvas.height = img.naturalHeight || img.height
    const ctx = canvas.getContext('2d')
    if (!ctx) throw new Error('画布初始化失败')
    ctx.fillStyle = '#ffffff'
    ctx.fillRect(0, 0, canvas.width, canvas.height)
    ctx.drawImage(img, 0, 0)
    const dataUrl = canvas.toDataURL('image/jpeg', 0.92)

    if (options.pageMode === 'fit') {
      const wPt = (canvas.width * 72) / 96
      const hPt = (canvas.height * 72) / 96
      const orient = wPt > hPt ? 'landscape' : 'portrait'
      if (!pdf) {
        pdf = new jsPDF({ unit: 'pt', format: [wPt, hPt], orientation: orient })
      } else {
        pdf.addPage([wPt, hPt], orient)
      }
      pdf.addImage(dataUrl, 'JPEG', 0, 0, wPt, hPt)
    } else {
      if (!pdf) {
        pdf = new jsPDF({ unit: 'pt', format: 'a4', orientation: 'portrait' })
      } else {
        pdf.addPage('a4', 'portrait')
      }
      const pw = pdf.internal.pageSize.getWidth()
      const ph = pdf.internal.pageSize.getHeight()
      const m = Math.max(0, options.marginPt)
      const availW = pw - m * 2
      const availH = ph - m * 2
      const ratio = Math.min(availW / canvas.width, availH / canvas.height)
      const drawW = canvas.width * ratio
      const drawH = canvas.height * ratio
      const x = (pw - drawW) / 2
      const y = (ph - drawH) / 2
      pdf.addImage(dataUrl, 'JPEG', x, y, drawW, drawH)
    }
  }

  if (!pdf) throw new Error('生成 PDF 失败')
  onProgress?.('等待选择保存路径…')
  const blob = pdf.output('blob')
  const baseName = files.length === 1 ? files[0].name.replace(/\.[^.]+$/, '') : `images_${files.length}p`
  const savedPath = await downloadBlob(blob, `${baseName || 'images'}.pdf`)
  if (!savedPath) return null
  return {
    savedPath,
    engine: '内置 PDF 合成引擎',
    pages: files.length,
    detail: `共合并 ${files.length} 张图片`,
  }
}

export async function pdfToImages(
  file: File,
  options: { format: 'png' | 'jpeg'; scale: number },
  onProgress?: ProgressFn,
): Promise<RenderedPdfPage[]> {
  onProgress?.('正在加载 PDF 文档…')
  const pdfjs = await loadPdfjs()
  const data = new Uint8Array(await file.arrayBuffer())
  const pdf = await pdfjs.getDocument({ data }).promise
  const baseName = file.name.replace(/\.pdf$/i, '') || 'page'
  const mime = options.format === 'png' ? 'image/png' : 'image/jpeg'
  const ext = options.format === 'png' ? 'png' : 'jpg'
  const pages: RenderedPdfPage[] = []

  for (let i = 1; i <= pdf.numPages; i += 1) {
    onProgress?.(`正在渲染第 ${i} / ${pdf.numPages} 页…`)
    const page = await pdf.getPage(i)
    const viewport = page.getViewport({ scale: options.scale })
    const canvas = document.createElement('canvas')
    canvas.width = Math.max(1, Math.floor(viewport.width))
    canvas.height = Math.max(1, Math.floor(viewport.height))
    const ctx = canvas.getContext('2d')
    if (!ctx) throw new Error('画布初始化失败')
    ctx.fillStyle = '#ffffff'
    ctx.fillRect(0, 0, canvas.width, canvas.height)
    await page.render({ canvasContext: ctx, viewport }).promise
    const blob = await new Promise<Blob | null>((resolve) =>
      canvas.toBlob(resolve, mime, options.format === 'jpeg' ? 0.92 : undefined),
    )
    if (!blob) throw new Error(`第 ${i} 页导出失败`)
    pages.push({
      page: i,
      name: `${baseName}_p${String(i).padStart(2, '0')}.${ext}`,
      dataUrl: canvas.toDataURL(mime, options.format === 'jpeg' ? 0.85 : undefined),
      blob,
      width: canvas.width,
      height: canvas.height,
    })
  }
  return pages
}

export async function exportPdfImagesToFolder(pages: RenderedPdfPage[]): Promise<string | null> {
  if (!pages.length) return null
  const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
  if (isTauri) {
    const payload: { name: string; bytes: number[] }[] = []
    for (const p of pages) {
      payload.push({ name: p.name, bytes: Array.from(new Uint8Array(await p.blob.arrayBuffer())) })
    }
    try {
      return await exportBatchToFolder(payload)
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err)
      if (/取消|cancel/i.test(msg)) return null
      throw err
    }
  }
  for (const p of pages) {
    await downloadBlob(p.blob, p.name)
  }
  return `${pages.length} 张图片`
}

export function parsePageRange(input: string, maxPages: number): number[] {
  const raw = input.trim()
  if (!raw) {
    return Array.from({ length: maxPages }, (_, idx) => idx + 1)
  }
  const result: number[] = []
  const seen = new Set<number>()
  for (const token of raw.split(/[,，\s]+/)) {
    if (!token) continue
    const rangeMatch = token.match(/^(\d+)\s*[-~到]\s*(\d+)$/)
    if (rangeMatch) {
      const start = Math.max(1, Math.min(maxPages, Number(rangeMatch[1])))
      const end = Math.max(1, Math.min(maxPages, Number(rangeMatch[2])))
      const step = start <= end ? 1 : -1
      for (let p = start; step > 0 ? p <= end : p >= end; p += step) {
        if (!seen.has(p)) {
          seen.add(p)
          result.push(p)
        }
      }
      continue
    }
    const single = Number(token)
    if (Number.isInteger(single) && single >= 1 && single <= maxPages && !seen.has(single)) {
      seen.add(single)
      result.push(single)
    }
  }
  return result
}

export async function mergeOrSplitPdfs(
  files: File[],
  pageRange: string,
  onProgress?: ProgressFn,
): Promise<ConvertOutput | null> {
  if (!files.length) throw new Error('请先添加至少一个 PDF 文件')
  const [pdfjs, { jsPDF }] = await Promise.all([loadPdfjs(), import('jspdf')])
  let outPdf: JsPDFClass | null = null
  let totalOutPages = 0

  for (let fIdx = 0; fIdx < files.length; fIdx += 1) {
    const file = files[fIdx]
    const data = new Uint8Array(await file.arrayBuffer())
    const doc = await pdfjs.getDocument({ data }).promise
    const pageNums =
      files.length === 1
        ? parsePageRange(pageRange, doc.numPages)
        : Array.from({ length: doc.numPages }, (_, idx) => idx + 1)

    if (!pageNums.length) {
      throw new Error(`页码范围「${pageRange}」超出总页数（共 ${doc.numPages} 页）`)
    }

    for (let i = 0; i < pageNums.length; i += 1) {
      const pageNo = pageNums[i]
      onProgress?.(
        files.length === 1
          ? `正在提取第 ${pageNo} 页（${i + 1}/${pageNums.length}）…`
          : `正在合并文件 ${fIdx + 1}/${files.length} 第 ${pageNo}/${doc.numPages} 页…`,
      )
      const page = await doc.getPage(pageNo)
      const baseVp = page.getViewport({ scale: 1 })
      const renderVp = page.getViewport({ scale: 2 })
      const canvas = document.createElement('canvas')
      canvas.width = Math.max(1, Math.floor(renderVp.width))
      canvas.height = Math.max(1, Math.floor(renderVp.height))
      const ctx = canvas.getContext('2d')
      if (!ctx) throw new Error('画布初始化失败')
      ctx.fillStyle = '#ffffff'
      ctx.fillRect(0, 0, canvas.width, canvas.height)
      await page.render({ canvasContext: ctx, viewport: renderVp }).promise

      const wPt = (baseVp.width * 72) / 96
      const hPt = (baseVp.height * 72) / 96
      const orient = wPt > hPt ? 'landscape' : 'portrait'
      if (!outPdf) {
        outPdf = new jsPDF({ unit: 'pt', format: [wPt, hPt], orientation: orient })
      } else {
        outPdf.addPage([wPt, hPt], orient)
      }
      outPdf.addImage(canvas.toDataURL('image/jpeg', 0.92), 'JPEG', 0, 0, wPt, hPt)
      totalOutPages += 1
    }
  }

  if (!outPdf || totalOutPages === 0) throw new Error('未生成任何页面')
  onProgress?.('等待选择保存路径…')
  const blob = outPdf.output('blob')
  const baseName =
    files.length === 1
      ? `${files[0].name.replace(/\.pdf$/i, '') || 'document'}_extract`
      : `merged_${files.length}_files`
  const savedPath = await downloadBlob(blob, `${baseName}.pdf`)
  if (!savedPath) return null
  return {
    savedPath,
    engine: files.length === 1 ? 'PDF 拆分提取' : 'PDF 多文件合并',
    pages: totalOutPages,
    detail: `共输出 ${totalOutPages} 页`,
  }
}
