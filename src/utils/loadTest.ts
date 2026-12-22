export type LoadMode = 'count' | 'duration'
export type LoadExpect = '2xx' | 'any' | number

export type LoadHit = {
  ok: boolean
  status: number
  time_ms: number
  size: number
  error: string
}

export type LoadPoint = {
  t: number
  sent: number
  rps: number
  avg: number
  err: number
}

export type LoadErrorSample = {
  at: number
  status: number
  time_ms: number
  error: string
}

export type LoadConfig = {
  source: string
  mode: LoadMode
  vus: number
  total: number
  durationSec: number
  rampSec: number
  thinkMs: number
  timeoutMs: number
  expect: LoadExpect
}

export type LoadReport = {
  id: string
  at: number
  name: string
  url: string
  method: string
  config: LoadConfig
  elapsed_ms: number
  sent: number
  ok: number
  fail: number
  bytes: number
  rps: number
  qps?: number
  tps?: number
  min: number
  avg: number
  p50: number
  p95: number
  p99: number
  max: number
  statuses: Record<string, number>
  series: LoadPoint[]
  errors: LoadErrorSample[]
}

export const DEFAULT_LOAD_CONFIG: LoadConfig = {
  source: 'current',
  mode: 'count',
  vus: 10,
  total: 100,
  durationSec: 30,
  rampSec: 3,
  thinkMs: 0,
  timeoutMs: 15000,
  expect: '2xx',
}

export const LOAD_PRESETS: { id: string; label: string; hint: string; patch: Partial<LoadConfig> }[] = [
  { id: 'smoke', label: '冒烟', hint: '1 并发 · 10 次', patch: { mode: 'count', vus: 1, total: 10, rampSec: 0, thinkMs: 0 } },
  { id: 'light', label: '轻量', hint: '5 并发 · 50 次', patch: { mode: 'count', vus: 5, total: 50, rampSec: 2, thinkMs: 0 } },
  { id: 'std', label: '标准', hint: '20 并发 · 30 秒', patch: { mode: 'duration', vus: 20, durationSec: 30, rampSec: 5, thinkMs: 0 } },
  { id: 'stress', label: '压力', hint: '50 并发 · 60 秒', patch: { mode: 'duration', vus: 50, durationSec: 60, rampSec: 10, thinkMs: 0 } },
]

export function hitOk(status: number, expect: LoadExpect) {
  if (expect === 'any') return status > 0
  if (expect === '2xx') return status >= 200 && status < 300
  return status === Number(expect)
}

export function percentile(values: number[], p: number) {
  if (!values.length) return 0
  const sorted = [...values].sort((a, b) => a - b)
  const idx = Math.min(sorted.length - 1, Math.max(0, Math.ceil((p / 100) * sorted.length) - 1))
  return sorted[idx]
}

export function sleep(ms: number) {
  return new Promise<void>((resolve) => window.setTimeout(resolve, ms))
}

export function formatLoadMs(ms: number) {
  if (!ms) return '0'
  if (ms < 1000) return `${Math.round(ms)} ms`
  return `${(ms / 1000).toFixed(2)} s`
}

export function toLoadReportMarkdown(report: LoadReport) {
  const statusLines = Object.entries(report.statuses)
    .sort((a, b) => Number(a[0]) - Number(b[0]))
    .map(([code, n]) => `| ${code} | ${n} | ${((n / Math.max(report.sent, 1)) * 100).toFixed(1)}% |`)
  const errLines = report.errors.slice(0, 20).map((item) => {
    const when = new Date(item.at).toLocaleTimeString()
    return `| ${when} | ${item.status || '-'} | ${item.time_ms} ms | ${(item.error || '请求失败').replace(/\|/g, ' ')} |`
  })
  const seriesLines = report.series.map(
    (p) => `| ${p.t}s | ${p.sent} | ${p.rps.toFixed(1)} | ${Math.round(p.avg)} ms | ${p.err} |`,
  )
  return [
    `# 接口压力测试报告`,
    '',
    `- 时间：${new Date(report.at).toLocaleString()}`,
    `- 目标：\`${report.method} ${report.url}\``,
    `- 场景：${report.name}`,
    `- 模式：${report.config.mode === 'count' ? `${report.config.total} 次` : `${report.config.durationSec} 秒`} · 并发 ${report.config.vus} · 爬坡 ${report.config.rampSec}s · 间隔 ${report.config.thinkMs}ms`,
    `- 判定：${report.config.expect === '2xx' ? 'HTTP 2xx' : report.config.expect === 'any' ? '有响应即成功' : `状态码 ${report.config.expect}`}`,
    '',
    '## 汇总',
    '',
    '| 指标 | 值 |',
    '| --- | --- |',
    `| 耗时 | ${formatLoadMs(report.elapsed_ms)} |`,
    `| 总请求 | ${report.sent} |`,
    `| 成功 | ${report.ok} |`,
    `| 失败 | ${report.fail} |`,
    `| 成功率 | ${((report.ok / Math.max(report.sent, 1)) * 100).toFixed(2)}% |`,
    `| RPS | ${report.rps.toFixed(2)} |`,
    `| QPS | ${(report.qps ?? report.rps).toFixed(2)} |`,
    `| TPS | ${(report.tps ?? report.ok / Math.max(report.elapsed_ms / 1000, 0.001)).toFixed(2)} |`,
    `| 传输 | ${(report.bytes / 1024).toFixed(1)} KB |`,
    '',
    '## 延迟',
    '',
    '| min | avg | p50 | p95 | p99 | max |',
    '| --- | --- | --- | --- | --- | --- |',
    `| ${Math.round(report.min)} | ${Math.round(report.avg)} | ${Math.round(report.p50)} | ${Math.round(report.p95)} | ${Math.round(report.p99)} | ${Math.round(report.max)} |`,
    '',
    '## 状态码',
    '',
    '| 状态 | 次数 | 占比 |',
    '| --- | --- | --- |',
    ...(statusLines.length ? statusLines : ['| - | 0 | 0% |']),
    '',
    '## 时间序列',
    '',
    '| 秒 | 累计 | RPS | 平均延迟 | 失败 |',
    '| --- | --- | --- | --- | --- |',
    ...(seriesLines.length ? seriesLines : ['| 0 | 0 | 0 | 0 | 0 |']),
    '',
    '## 错误样例',
    '',
    '| 时间 | 状态 | 延迟 | 信息 |',
    '| --- | --- | --- | --- |',
    ...(errLines.length ? errLines : ['| - | - | - | 无 |']),
    '',
  ].join('\n')
}
