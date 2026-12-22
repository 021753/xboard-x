import type { SelectOption } from 'naive-ui'

/** 常用 MySQL / MariaDB 字符集（按常用程度排序） */
export const MYSQL_CHARSETS: string[] = [
  'utf8mb4',
  'utf8mb3',
  'utf8',
  'gbk',
  'gb18030',
  'gb2312',
  'latin1',
  'ascii',
  'big5',
  'utf16',
  'utf32',
  'binary',
]

/** 各字符集对应的常用内置排序规则（服务端动态查询失败或未返回时的兜底与推荐置顶顺序） */
export const MYSQL_COLLATION_MAP: Record<string, string[]> = {
  utf8mb4: [
    'utf8mb4_unicode_ci',
    'utf8mb4_general_ci',
    'utf8mb4_0900_ai_ci',
    'utf8mb4_0900_as_cs',
    'utf8mb4_0900_as_ci',
    'utf8mb4_0900_bin',
    'utf8mb4_bin',
    'utf8mb4_unicode_520_ci',
    'utf8mb4_zh_0900_as_cs',
    'utf8mb4_uca1400_ai_ci',
    'utf8mb4_uca1400_as_cs',
    'utf8mb4_ja_0900_as_cs',
    'utf8mb4_ja_0900_as_cs_ks',
    'utf8mb4_swedish_ci',
  ],
  utf8mb3: [
    'utf8mb3_general_ci',
    'utf8mb3_unicode_ci',
    'utf8mb3_unicode_520_ci',
    'utf8mb3_bin',
  ],
  utf8: [
    'utf8_general_ci',
    'utf8_unicode_ci',
    'utf8_unicode_520_ci',
    'utf8_bin',
  ],
  gbk: ['gbk_chinese_ci', 'gbk_bin'],
  gb18030: ['gb18030_chinese_ci', 'gb18030_unicode_520_ci', 'gb18030_bin'],
  gb2312: ['gb2312_chinese_ci', 'gb2312_bin'],
  latin1: ['latin1_swedish_ci', 'latin1_general_ci', 'latin1_general_cs', 'latin1_bin'],
  ascii: ['ascii_general_ci', 'ascii_bin'],
  big5: ['big5_chinese_ci', 'big5_bin'],
  utf16: ['utf16_general_ci', 'utf16_unicode_ci', 'utf16_bin'],
  utf32: ['utf32_general_ci', 'utf32_unicode_ci', 'utf32_bin'],
  binary: ['binary'],
}

export function buildCharsetOptions(
  dynamicCharsets: string[] = [],
  currentValue = '',
): SelectOption[] {
  const seen = new Set<string>()
  const result: string[] = []
  const push = (val: string) => {
    const clean = val.trim()
    if (!clean || seen.has(clean)) return
    seen.add(clean)
    result.push(clean)
  }
  if (currentValue) push(currentValue)
  if (dynamicCharsets.length) {
    // 优先排入常见字符集（仅保留服务端真实存在的），其余按服务端返回顺序追加
    const dynamicSet = new Set(dynamicCharsets)
    for (const c of MYSQL_CHARSETS) {
      if (dynamicSet.has(c)) push(c)
    }
    for (const c of dynamicCharsets) push(c)
  } else {
    for (const c of MYSQL_CHARSETS) push(c)
  }
  return result.map((v) => ({ label: v, value: v }))
}

export function buildCollationOptions(
  charset: string,
  dynamicMap: Record<string, string[]> = {},
  currentValue = '',
): SelectOption[] {
  const seen = new Set<string>()
  const result: string[] = []
  const push = (val: string) => {
    const clean = val.trim()
    if (!clean || seen.has(clean)) return
    seen.add(clean)
    result.push(clean)
  }

  const key = charset.trim().toLowerCase()
  const builtin = MYSQL_COLLATION_MAP[key] || []
  const dynamic = dynamicMap[key] || []

  if (currentValue) push(currentValue)

  if (dynamic.length) {
    // 若服务端返回了完整排序规则，把常用项置顶，其余全部列出
    const dynamicSet = new Set(dynamic)
    for (const item of builtin) {
      if (dynamicSet.has(item)) push(item)
    }
    for (const item of dynamic) push(item)
  } else {
    for (const item of builtin) push(item)
  }

  return result.map((v) => ({ label: v, value: v }))
}
