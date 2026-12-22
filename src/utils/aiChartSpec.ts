export type AiChartType = 'bar' | 'line' | 'pie'

export interface AiChartStat {
  label: string
  value: string
}

export interface AiChartSpec {
  version: 1
  type: AiChartType
  title?: string
  stats?: AiChartStat[]
  xAxis?: { label?: string; values: (string | number)[] }
  yAxis?: { label?: string }
  series?: { name: string; data: number[] }[]
  data?: { name: string; value: number }[]
}

function num(v: unknown): number | null {
  if (typeof v === 'number' && Number.isFinite(v)) return v
  if (typeof v === 'string' && v.trim()) {
    const n = Number(v.trim())
    return Number.isFinite(n) ? n : null
  }
  return null
}

export function parseAiChartSpec(raw: string): AiChartSpec | null {
  let parsed: unknown
  try {
    parsed = JSON.parse(raw.trim())
  } catch {
    return null
  }
  if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) return null
  const spec = parsed as Record<string, unknown>
  const type = spec.type
  if (type !== 'bar' && type !== 'line' && type !== 'pie') return null

  const stats = Array.isArray(spec.stats)
    ? spec.stats
        .map((row) => {
          if (!row || typeof row !== 'object') return null
          const r = row as Record<string, unknown>
          const label = String(r.label ?? r.name ?? '').trim()
          const value = String(r.value ?? '').trim()
          return label ? { label, value } : null
        })
        .filter((s): s is AiChartStat => !!s)
    : undefined

  if (type === 'pie') {
    const data = Array.isArray(spec.data)
      ? spec.data
          .map((item) => {
            if (!item || typeof item !== 'object') return null
            const row = item as Record<string, unknown>
            const value = num(row.value)
            const name = String(row.name ?? '').trim()
            if (!name || value === null || value < 0) return null
            return { name, value }
          })
          .filter((d): d is { name: string; value: number } => !!d)
      : []
    if (!data.length) return null
    return { version: 1, type, title: typeof spec.title === 'string' ? spec.title : undefined, stats, data }
  }

  const xAxisRaw = spec.xAxis
  if (!xAxisRaw || typeof xAxisRaw !== 'object' || Array.isArray(xAxisRaw)) return null
  const values = (xAxisRaw as { values?: unknown }).values
  if (!Array.isArray(values) || !values.length) return null
  const xValues = values.map((v) => (typeof v === 'number' || typeof v === 'string' ? v : String(v)))
  const series = Array.isArray(spec.series)
    ? spec.series
        .map((item) => {
          if (!item || typeof item !== 'object') return null
          const row = item as Record<string, unknown>
          const name = String(row.name ?? '系列').trim() || '系列'
          const data = Array.isArray(row.data) ? row.data.map((d) => num(d) ?? 0) : []
          if (data.length !== xValues.length) return null
          return { name, data }
        })
        .filter((s): s is { name: string; data: number[] } => !!s)
        .slice(0, 8)
    : []
  if (!series.length) return null
  return {
    version: 1,
    type,
    title: typeof spec.title === 'string' ? spec.title : undefined,
    stats,
    xAxis: { values: xValues, label: typeof (xAxisRaw as { label?: unknown }).label === 'string' ? (xAxisRaw as { label: string }).label : undefined },
    yAxis: spec.yAxis && typeof spec.yAxis === 'object' && !Array.isArray(spec.yAxis) && typeof (spec.yAxis as { label?: unknown }).label === 'string'
      ? { label: (spec.yAxis as { label: string }).label }
      : undefined,
    series,
  }
}

export function parseMermaidPie(raw: string): AiChartSpec | null {
  const lines = raw
    .replace(/```(?:mermaid)?/gi, '')
    .split('\n')
    .map((line) => line.trim())
    .filter(Boolean)
  const start = lines.findIndex((line) => /^pie(\s+showData)?\b/i.test(line))
  if (start < 0) return null
  let title: string | undefined
  const data: { name: string; value: number }[] = []
  for (let i = start + 1; i < lines.length; i += 1) {
    const line = lines[i]
    if (/^pie(\s+showData)?\b/i.test(line) || /^#{1,6}\s/.test(line)) break
    const titled = line.match(/^title\s+(.+)$/i)
    if (titled) {
      title = titled[1].trim()
      continue
    }
    const item = line.match(/^"([^"]+)"\s*[:：]\s*([\d.]+)/)
    if (item) {
      const value = Number(item[2])
      if (Number.isFinite(value) && value >= 0) data.push({ name: item[1], value })
      continue
    }
    if (data.length) break
  }
  if (!data.length) return null
  return { version: 1, type: 'pie', title, data }
}

export const AI_CHART_PROTOCOL = [
  '涉及统计、趋势、分布、对比时，必须额外输出一个 ```chart-json 代码块（不要编造数字）：',
  '{',
  '  "version": 1,',
  '  "type": "bar" | "line" | "pie",',
  '  "title": "标题",',
  '  "stats": [{"label":"指标名","value":"展示值"}],',
  '  "xAxis": {"values": ["2025-11","2025-12"]},',
  '  "series": [{"name":"新增注册数","data": [3200, 8100]}]',
  '}',
  '饼图用 data: [{"name":"分类","value":12}]，不要 series。时间序列用 bar 或 line，占比用 pie。',
  'stats 放 3～8 条关键指标。先给简短结论，再给 Markdown 指标表，最后给 chart-json。',
  '禁止输出 mermaid（pie showData）。图表只能用 ```chart-json。',
].join('\n')
