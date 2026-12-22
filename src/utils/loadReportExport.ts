import { formatLoadMs, type LoadReport } from '@/utils/loadTest'

export type LoadExportKind = 'md' | 'html' | 'doc' | 'pdf'

function expectText(report: LoadReport) {
  const expect = report.config.expect
  if (expect === '2xx') return 'HTTP 2xx'
  if (expect === 'any') return '有响应即成功'
  return `状态码 ${expect}`
}

function modeText(report: LoadReport) {
  return report.config.mode === 'count' ? `${report.config.total} 次` : `${report.config.durationSec} 秒`
}

function xmlEscape(s: string) {
  return s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')
}

function reportView(report: LoadReport) {
  const rate = ((report.ok / Math.max(report.sent, 1)) * 100).toFixed(2)
  const qps = (report.qps ?? report.rps).toFixed(2)
  const tps = (report.tps ?? report.ok / Math.max(report.elapsed_ms / 1000, 0.001)).toFixed(2)
  const statuses = Object.entries(report.statuses)
    .sort((a, b) => Number(a[0]) - Number(b[0]))
    .map(([code, n]) => ({ code, n, pct: ((n / Math.max(report.sent, 1)) * 100).toFixed(1) }))
  return {
    title: '接口压力测试报告',
    time: new Date(report.at).toLocaleString(),
    name: report.name,
    verdict: report.fail ? `${report.fail} 次失败` : '全部通过',
    target: `${report.method} ${report.url}`,
    mode: `${modeText(report)} · 并发 ${report.config.vus} · 爬坡 ${report.config.rampSec}s · 间隔 ${report.config.thinkMs}ms`,
    expect: expectText(report),
    kpis: [
      ['耗时', formatLoadMs(report.elapsed_ms)],
      ['总请求', String(report.sent)],
      ['成功', String(report.ok)],
      ['失败', String(report.fail)],
      ['成功率', `${rate}%`],
      ['RPS', report.rps.toFixed(2)],
      ['QPS', qps],
      ['TPS', tps],
      ['传输', `${(report.bytes / 1024).toFixed(1)} KB`],
    ] as [string, string][],
    latency: [
      String(Math.round(report.min)),
      String(Math.round(report.avg)),
      String(Math.round(report.p50)),
      String(Math.round(report.p95)),
      String(Math.round(report.p99)),
      String(Math.round(report.max)),
    ],
    statuses,
    series: report.series,
    errors: report.errors.slice(0, 50).map((item) => [
      new Date(item.at).toLocaleTimeString(),
      String(item.status || '-'),
      `${item.time_ms} ms`,
      item.error || '请求失败',
    ]),
  }
}

export function toLoadReportHtml(report: LoadReport) {
  const v = reportView(report)
  const kpi = v.kpis
    .map(([k, val]) => `<div class="kpi"><span>${xmlEscape(k)}</span><em>${xmlEscape(val)}</em></div>`)
    .join('')
  const status = (v.statuses.length ? v.statuses : [{ code: '-', n: 0, pct: '0.0' }])
    .map((s) => `<tr><td>${xmlEscape(s.code)}</td><td>${s.n}</td><td>${s.pct}%</td></tr>`)
    .join('')
  const series = (v.series.length ? v.series : [{ t: 0, sent: 0, rps: 0, avg: 0, err: 0 }])
    .map((p) => `<tr><td>${p.t}s</td><td>${p.sent}</td><td>${p.rps.toFixed(1)}</td><td>${Math.round(p.avg)} ms</td><td>${p.err}</td></tr>`)
    .join('')
  const errors = (v.errors.length ? v.errors : [['-', '-', '-', '无']])
    .map((row) => `<tr>${row.map((c) => `<td>${xmlEscape(c)}</td>`).join('')}</tr>`)
    .join('')
  return `<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="utf-8" />
<title>${xmlEscape(v.title)}</title>
<style>
  body { font-family: "PingFang SC", "Microsoft YaHei", sans-serif; margin: 32px; color: #111; }
  h1 { font-size: 22px; margin: 0 0 6px; }
  .sub { color: #666; margin-bottom: 18px; }
  .kpis { display: grid; grid-template-columns: repeat(3, 1fr); gap: 10px; margin: 16px 0 24px; }
  .kpi { border: 1px solid #e5e7eb; border-radius: 8px; padding: 10px 12px; }
  .kpi span { display: block; color: #6b7280; font-size: 12px; }
  .kpi em { font-style: normal; font-size: 18px; font-weight: 700; }
  table { border-collapse: collapse; width: 100%; margin: 8px 0 20px; font-size: 13px; }
  th, td { border: 1px solid #e5e7eb; padding: 6px 8px; text-align: left; }
  th { background: #f8fafc; }
  h2 { font-size: 15px; margin: 18px 0 8px; }
</style>
</head>
<body>
  <h1>${xmlEscape(v.title)}</h1>
  <p class="sub">${xmlEscape(v.time)} · ${xmlEscape(v.name)} · ${xmlEscape(v.verdict)}</p>
  <p><strong>目标</strong> ${xmlEscape(v.target)}<br/>
  <strong>模式</strong> ${xmlEscape(v.mode)}<br/>
  <strong>判定</strong> ${xmlEscape(v.expect)}</p>
  <div class="kpis">${kpi}</div>
  <h2>延迟（ms）</h2>
  <table><thead><tr><th>min</th><th>avg</th><th>p50</th><th>p95</th><th>p99</th><th>max</th></tr></thead>
  <tbody><tr>${v.latency.map((c) => `<td>${c}</td>`).join('')}</tr></tbody></table>
  <h2>状态码</h2>
  <table><thead><tr><th>状态</th><th>次数</th><th>占比</th></tr></thead><tbody>${status}</tbody></table>
  <h2>时间序列</h2>
  <table><thead><tr><th>秒</th><th>累计</th><th>RPS</th><th>平均延迟</th><th>失败</th></tr></thead><tbody>${series}</tbody></table>
  <h2>错误样例</h2>
  <table><thead><tr><th>时间</th><th>状态</th><th>延迟</th><th>信息</th></tr></thead><tbody>${errors}</tbody></table>
</body>
</html>`
}

function wText(text: string) {
  return `<w:p><w:r><w:t xml:space="preserve">${xmlEscape(text)}</w:t></w:r></w:p>`
}

function wHeading(text: string) {
  return `<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:rPr><w:b/><w:sz w:val="32"/></w:rPr><w:t>${xmlEscape(text)}</w:t></w:r></w:p>`
}

function wTable(headers: string[], rows: string[][]) {
  const cell = (t: string, header = false) =>
    `<w:tc><w:tcPr><w:tcW w:w="0" w:type="auto"/></w:tcPr><w:p><w:r><w:rPr>${header ? '<w:b/>' : ''}</w:rPr><w:t xml:space="preserve">${xmlEscape(t)}</w:t></w:r></w:p></w:tc>`
  const tr = (cols: string[], header = false) => `<w:tr>${cols.map((c) => cell(c, header)).join('')}</w:tr>`
  return `<w:tbl><w:tblPr><w:tblW w:w="5000" w:type="pct"/><w:tblBorders>
    <w:top w:val="single" w:sz="4" w:color="D0D5DD"/><w:left w:val="single" w:sz="4" w:color="D0D5DD"/>
    <w:bottom w:val="single" w:sz="4" w:color="D0D5DD"/><w:right w:val="single" w:sz="4" w:color="D0D5DD"/>
    <w:insideH w:val="single" w:sz="4" w:color="D0D5DD"/><w:insideV w:val="single" w:sz="4" w:color="D0D5DD"/>
  </w:tblBorders></w:tblPr>${tr(headers, true)}${rows.map((r) => tr(r)).join('')}</w:tbl>`
}

function crc32(buf: Uint8Array) {
  let c = ~0
  for (let i = 0; i < buf.length; i += 1) {
    c ^= buf[i]
    for (let k = 0; k < 8; k += 1) c = (c >>> 1) ^ (0xedb88320 & -(c & 1))
  }
  return ~c >>> 0
}

function u16(n: number) {
  return new Uint8Array([n & 255, (n >>> 8) & 255])
}

function u32(n: number) {
  return new Uint8Array([n & 255, (n >>> 8) & 255, (n >>> 16) & 255, (n >>> 24) & 255])
}

function concatBytes(parts: Uint8Array[]) {
  const out = new Uint8Array(parts.reduce((s, p) => s + p.length, 0))
  let o = 0
  for (const p of parts) {
    out.set(p, o)
    o += p.length
  }
  return out
}

function zipStore(files: { path: string; data: Uint8Array }[]) {
  const locals: Uint8Array[] = []
  const centrals: Uint8Array[] = []
  let offset = 0
  const enc = new TextEncoder()
  for (const file of files) {
    const name = enc.encode(file.path)
    const crc = crc32(file.data)
    const local = concatBytes([
      u32(0x04034b50),
      u16(20),
      u16(0),
      u16(0),
      u16(0),
      u16(0),
      u32(crc),
      u32(file.data.length),
      u32(file.data.length),
      u16(name.length),
      u16(0),
      name,
      file.data,
    ])
    locals.push(local)
    centrals.push(
      concatBytes([
        u32(0x02014b50),
        u16(20),
        u16(20),
        u16(0),
        u16(0),
        u16(0),
        u16(0),
        u32(crc),
        u32(file.data.length),
        u32(file.data.length),
        u16(name.length),
        u16(0),
        u16(0),
        u16(0),
        u16(0),
        u32(0),
        u32(offset),
        name,
      ]),
    )
    offset += local.length
  }
  const central = concatBytes(centrals)
  const eocd = concatBytes([
    u32(0x06054b50),
    u16(0),
    u16(0),
    u16(files.length),
    u16(files.length),
    u32(central.length),
    u32(offset),
    u16(0),
  ])
  return concatBytes([...locals, central, eocd])
}

export function toLoadReportDocx(report: LoadReport) {
  const v = reportView(report)
  const enc = new TextEncoder()
  const body = [
    wHeading(v.title),
    wText(`${v.time} · ${v.name} · ${v.verdict}`),
    wText(`目标：${v.target}`),
    wText(`模式：${v.mode}`),
    wText(`判定：${v.expect}`),
    wText('汇总'),
    wTable(['指标', '值'], v.kpis),
    wText('延迟（ms）'),
    wTable(['min', 'avg', 'p50', 'p95', 'p99', 'max'], [v.latency]),
    wText('状态码'),
    wTable(
      ['状态', '次数', '占比'],
      v.statuses.length ? v.statuses.map((s) => [s.code, String(s.n), `${s.pct}%`]) : [['-', '0', '0%']],
    ),
    wText('时间序列'),
    wTable(
      ['秒', '累计', 'RPS', '平均延迟', '失败'],
      v.series.length
        ? v.series.map((p) => [`${p.t}s`, String(p.sent), p.rps.toFixed(1), `${Math.round(p.avg)} ms`, String(p.err)])
        : [['0s', '0', '0', '0 ms', '0']],
    ),
    wText('错误样例'),
    wTable(['时间', '状态', '延迟', '信息'], v.errors.length ? v.errors : [['-', '-', '-', '无']]),
  ].join('')
  const document = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>${body}<w:sectPr/></w:body></w:document>`
  const contentTypes = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Default Extension="xml" ContentType="application/xml"/>
<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>`
  const rels = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>`
  const docRels = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"></Relationships>`
  return zipStore([
    { path: '[Content_Types].xml', data: enc.encode(contentTypes) },
    { path: '_rels/.rels', data: enc.encode(rels) },
    { path: 'word/_rels/document.xml.rels', data: enc.encode(docRels) },
    { path: 'word/document.xml', data: enc.encode(document) },
  ])
}

async function deflateZlib(data: Uint8Array) {
  if (typeof CompressionStream === 'undefined') return data
  const stream = new Blob([data]).stream().pipeThrough(new CompressionStream('deflate'))
  return new Uint8Array(await new Response(stream).arrayBuffer())
}

async function canvasToPdfPage(canvas: HTMLCanvasElement) {
  const ctx = canvas.getContext('2d')
  if (!ctx) throw new Error('无法绘制 PDF')
  const { width, height } = canvas
  const img = ctx.getImageData(0, 0, width, height).data
  const rgb = new Uint8Array(width * height * 3)
  let o = 0
  for (let i = 0; i < img.length; i += 4) {
    rgb[o] = img[i]
    rgb[o + 1] = img[i + 1]
    rgb[o + 2] = img[i + 2]
    o += 3
  }
  const compressed = await deflateZlib(rgb)
  const useFlate = compressed.length < rgb.length
  const payload = useFlate ? compressed : rgb
  const filter = useFlate ? '/Filter /FlateDecode' : ''
  return { width, height, payload, filter }
}

function wrapText(ctx: CanvasRenderingContext2D, text: string, maxWidth: number) {
  const chars = [...text]
  const lines: string[] = []
  let cur = ''
  for (const ch of chars) {
    const next = cur + ch
    if (ctx.measureText(next).width > maxWidth && cur) {
      lines.push(cur)
      cur = ch
    } else cur = next
  }
  if (cur) lines.push(cur)
  return lines.length ? lines : ['']
}

export async function toLoadReportPdf(report: LoadReport) {
  const v = reportView(report)
  const W = 1190
  const H = 1684
  const margin = 64
  const pages: HTMLCanvasElement[] = []
  let canvas = document.createElement('canvas')
  canvas.width = W
  canvas.height = H
  let ctx = canvas.getContext('2d')
  if (!ctx) throw new Error('无法创建 PDF')
  const font = '"PingFang SC","Hiragino Sans GB","Microsoft YaHei",sans-serif'

  const newPage = () => {
    pages.push(canvas)
    canvas = document.createElement('canvas')
    canvas.width = W
    canvas.height = H
    const next = canvas.getContext('2d')
    if (!next) throw new Error('无法创建 PDF')
    ctx = next
    ctx.fillStyle = '#fff'
    ctx.fillRect(0, 0, W, H)
    ctx.fillStyle = '#111'
    y = margin
  }

  ctx.fillStyle = '#fff'
  ctx.fillRect(0, 0, W, H)
  ctx.fillStyle = '#111'
  let y = margin
  const maxW = W - margin * 2

  const ensure = (need: number) => {
    if (y + need > H - margin) newPage()
  }
  const text = (value: string, size: number, weight = '400') => {
    ctx!.font = `${weight} ${size}px ${font}`
    const lines = wrapText(ctx!, value, maxW)
    for (const line of lines) {
      ensure(size + 10)
      ctx!.fillText(line, margin, y + size)
      y += size + 8
    }
  }
  const table = (headers: string[], rows: string[][]) => {
    const cols = headers.length
    const colW = maxW / cols
    const rowH = 36
    const drawRow = (cells: string[], header = false) => {
      ensure(rowH)
      ctx!.fillStyle = header ? '#f8fafc' : '#fff'
      ctx!.fillRect(margin, y, maxW, rowH)
      ctx!.strokeStyle = '#e5e7eb'
      ctx!.strokeRect(margin, y, maxW, rowH)
      ctx!.fillStyle = '#111'
      ctx!.font = `${header ? '600' : '400'} 18px ${font}`
      cells.forEach((cell, i) => {
        const x = margin + i * colW + 8
        ctx!.save()
        ctx!.beginPath()
        ctx!.rect(margin + i * colW, y, colW, rowH)
        ctx!.clip()
        ctx!.fillText(cell, x, y + 24)
        ctx!.restore()
      })
      y += rowH
    }
    drawRow(headers, true)
    rows.forEach((row) => drawRow(row))
    y += 16
  }

  text(v.title, 36, '700')
  ctx.fillStyle = '#666'
  text(`${v.time} · ${v.name} · ${v.verdict}`, 20)
  ctx.fillStyle = '#111'
  y += 8
  text(`目标：${v.target}`, 20)
  text(`模式：${v.mode}`, 20)
  text(`判定：${v.expect}`, 20)
  y += 12
  text('汇总', 24, '700')
  table(['指标', '值'], v.kpis)
  text('延迟（ms）', 24, '700')
  table(['min', 'avg', 'p50', 'p95', 'p99', 'max'], [v.latency])
  text('状态码', 24, '700')
  table(
    ['状态', '次数', '占比'],
    v.statuses.length ? v.statuses.map((s) => [s.code, String(s.n), `${s.pct}%`]) : [['-', '0', '0%']],
  )
  text('时间序列', 24, '700')
  table(
    ['秒', '累计', 'RPS', '平均延迟', '失败'],
    v.series.length
      ? v.series.map((p) => [`${p.t}s`, String(p.sent), p.rps.toFixed(1), `${Math.round(p.avg)} ms`, String(p.err)])
      : [['0s', '0', '0', '0 ms', '0']],
  )
  text('错误样例', 24, '700')
  table(['时间', '状态', '延迟', '信息'], v.errors.length ? v.errors : [['-', '-', '-', '无']])
  pages.push(canvas)

  const images = []
  for (const page of pages) images.push(await canvasToPdfPage(page))

  const chunks: Uint8Array[] = []
  const enc = new TextEncoder()
  let pos = 0
  const write = (part: string | Uint8Array) => {
    const bytes = typeof part === 'string' ? enc.encode(part) : part
    chunks.push(bytes)
    pos += bytes.length
    return bytes.length
  }
  const objOffsets: number[] = [0]
  write('%PDF-1.4\n')
  const addObj = (body: string, binary?: Uint8Array) => {
    objOffsets.push(pos)
    write(`${objOffsets.length - 1} 0 obj\n`)
    write(body)
    if (binary) {
      write('\nstream\n')
      write(binary)
      write('\nendstream\n')
    }
    write('endobj\n')
  }

  addObj('<< /Type /Catalog /Pages 2 0 R >>\n')
  const kids = images.map((_, i) => `${3 + i * 3} 0 R`).join(' ')
  addObj(`<< /Type /Pages /Count ${images.length} /Kids [${kids}] >>\n`)
  images.forEach((img, i) => {
    const pageNo = 3 + i * 3
    const imgNo = pageNo + 1
    const contentNo = pageNo + 2
    addObj(
      `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /XObject << /Im${i} ${imgNo} 0 R >> >> /Contents ${contentNo} 0 R >>\n`,
    )
    addObj(
      `<< /Type /XObject /Subtype /Image /Width ${img.width} /Height ${img.height} /ColorSpace /DeviceRGB /BitsPerComponent 8 ${img.filter} /Length ${img.payload.length} >>`,
      img.payload,
    )
    const content = `q 595 0 0 842 0 0 cm /Im${i} Do Q`
    addObj(`<< /Length ${content.length} >>\nstream\n${content}\nendstream\n`)
  })
  const xrefPos = pos
  let xref = `xref\n0 ${objOffsets.length}\n0000000000 65535 f \n`
  for (let i = 1; i < objOffsets.length; i += 1) {
    xref += `${String(objOffsets[i]).padStart(10, '0')} 00000 n \n`
  }
  write(xref)
  write(`trailer\n<< /Size ${objOffsets.length} /Root 1 0 R >>\nstartxref\n${xrefPos}\n%%EOF`)
  return concatBytes(chunks)
}

export function loadReportFileName(report: LoadReport, ext: string) {
  const stamp = new Date(report.at).toISOString().slice(0, 19).replace(/[:T]/g, '-')
  return `load-test-${stamp}.${ext}`
}
