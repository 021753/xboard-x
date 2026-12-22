/** 查询结果导出：先选路径，再分块写入，避免主线程一次拼出巨量字符串。 */

import { invoke } from '@tauri-apps/api/core'

export interface ExportPayload {
  columns: string[]
  rows: Record<string, unknown>[]
  filename?: string
}

const BATCH = 400

export function recordsFromQuery(columns: string[], rows: unknown[]): Record<string, unknown>[] {
  if (!rows.length) return []
  const first = rows[0]
  if (first && typeof first === 'object' && !Array.isArray(first)) {
    return rows as Record<string, unknown>[]
  }
  return (rows as unknown[][]).map((row) => {
    const record: Record<string, unknown> = {}
    columns.forEach((col, i) => {
      record[col] = Array.isArray(row) ? row[i] : null
    })
    return record
  })
}

function cellValue(val: unknown) {
  if (val === null || val === undefined) return ''
  return String(val)
}

function escapeCsv(val: string) {
  if (/[",\n\r]/.test(val)) return `"${val.replace(/"/g, '""')}"`
  return val
}

function escapeHtml(val: string) {
  return val
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
}

function yieldUi() {
  return new Promise<void>((resolve) => {
    const ric = window.requestIdleCallback
    if (ric) ric(() => resolve(), { timeout: 24 })
    else window.setTimeout(() => resolve(), 0)
  })
}

async function pickSavePath(filename: string, extension: string, filterName: string) {
  const defaultName = filename.toLowerCase().endsWith(`.${extension}`)
    ? filename
    : `${filename}.${extension}`
  const path = await invoke<string | null>('pick_file', {
    req: {
      save: true,
      default_name: defaultName,
      filter_name: filterName,
      extensions: [extension],
    },
  })
  if (!path) throw new Error('已取消导出')
  return path
}

async function writeAt(path: string, content: string, append: boolean) {
  await invoke('write_text_file', { req: { path, content, append } })
}

async function writeChunks(path: string, first: string, rest: () => Generator<string>) {
  await writeAt(path, first, false)
  let n = 0
  for (const chunk of rest()) {
    n += 1
    await writeAt(path, chunk, true)
    if (n % 2 === 0) await yieldUi()
  }
}

export async function exportResultJson({ columns, rows, filename = 'query-result' }: ExportPayload) {
  const path = await pickSavePath(filename, 'json', 'JSON')
  const pretty = rows.length <= 200
  if (!rows.length) {
    await writeAt(path, '[]\n', false)
    return path
  }
  await writeChunks(path, pretty ? '[\n' : '[', function* () {
    for (let i = 0; i < rows.length; i += BATCH) {
      const slice = rows.slice(i, i + BATCH).map((row) => {
        const record: Record<string, unknown> = {}
        for (const col of columns) record[col] = row[col] ?? null
        return pretty ? JSON.stringify(record, null, 2) : JSON.stringify(record)
      })
      const body = pretty
        ? slice.map((item) => item.replace(/^/gm, '  ')).join(',\n')
        : slice.join(',')
      const more = i + BATCH < rows.length
      yield pretty ? `${i ? ',\n' : ''}${body}${more ? '' : '\n]'}` : `${i ? ',' : ''}${body}${more ? '' : ']'}`
    }
  })
  return path
}

export async function exportResultCsv({ columns, rows, filename = 'query-result' }: ExportPayload) {
  const path = await pickSavePath(filename, 'csv', 'CSV')
  const header = `\uFEFF${columns.map(escapeCsv).join(',')}\n`
  if (!rows.length) {
    await writeAt(path, header, false)
    return path
  }
  await writeChunks(path, header, function* () {
    for (let i = 0; i < rows.length; i += BATCH) {
      const body = rows
        .slice(i, i + BATCH)
        .map((row) => columns.map((col) => escapeCsv(cellValue(row[col]))).join(','))
        .join('\n')
      yield i + BATCH < rows.length ? `${body}\n` : body
    }
  })
  return path
}

/** Excel 兼容：HTML 表格另存为 .xls */
export async function exportResultExcel({ columns, rows, filename = 'query-result' }: ExportPayload) {
  const path = await pickSavePath(filename, 'xls', 'Excel')
  const th = columns.map((c) => `<th>${escapeHtml(c)}</th>`).join('')
  const head = `<!DOCTYPE html><html><head><meta charset="utf-8"></head><body><table border="1"><thead><tr>${th}</tr></thead><tbody>`
  await writeChunks(path, head, function* () {
    for (let i = 0; i < rows.length; i += BATCH) {
      const trs = rows
        .slice(i, i + BATCH)
        .map((row) => {
          const tds = columns.map((col) => `<td>${escapeHtml(cellValue(row[col]))}</td>`).join('')
          return `<tr>${tds}</tr>`
        })
        .join('')
      yield trs
    }
    yield '</tbody></table></body></html>'
  })
  return path
}
