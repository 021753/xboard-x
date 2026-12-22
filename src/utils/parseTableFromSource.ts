import { newColumn, type TableColumnDef } from '@/utils/buildCreateTableSql'

export interface ParsedTableDef {
  tableName?: string
  tableComment?: string
  columns: TableColumnDef[]
}

type JsonColumn = Record<string, unknown>

function camelToSnake(name: string) {
  return name
    .replace(/([A-Z])/g, '_$1')
    .replace(/__/g, '_')
    .toLowerCase()
    .replace(/^_/, '')
}

function normalizeBool(val: unknown, fallback = false) {
  if (typeof val === 'boolean') return val
  if (typeof val === 'string') return ['true', '1', 'yes'].includes(val.toLowerCase())
  if (typeof val === 'number') return val !== 0
  return fallback
}

function pickString(obj: JsonColumn, keys: string[]) {
  for (const key of keys) {
    const val = obj[key]
    if (typeof val === 'string' && val.trim()) return val.trim()
  }
  return ''
}

function parseJsonColumn(raw: JsonColumn): TableColumnDef | null {
  const name = pickString(raw, ['name', 'column', 'field', 'columnName'])
  if (!name) return null

  let type = pickString(raw, ['type', 'columnType', 'dataType']).toUpperCase()
  let length = pickString(raw, ['length', 'size', 'columnLength'])
  if (!length && typeof raw.length === 'number') length = String(raw.length)

  const typeMatch = type.match(/^([A-Z]+)(?:\((.+)\))?$/i)
  if (typeMatch) {
    type = typeMatch[1].toUpperCase()
    if (!length && typeMatch[2]) length = typeMatch[2]
  }
  if (!type) type = 'VARCHAR'
  if (type === 'VARCHAR' && !length) length = '255'

  const primaryKey = normalizeBool(raw.primaryKey ?? raw.pk ?? raw.isPrimaryKey)
  const autoIncrement = normalizeBool(raw.autoIncrement ?? raw.ai ?? raw.auto_increment)
  const nullable = raw.nullable !== undefined ? normalizeBool(raw.nullable, true) : !primaryKey

  return newColumn({
    name,
    type,
    length,
    primaryKey,
    autoIncrement,
    nullable: primaryKey ? false : nullable,
    defaultValue: pickString(raw, ['default', 'defaultValue']),
    comment: pickString(raw, ['comment', 'remarks', 'desc', 'description']),
  })
}

/** 从 JSON 解析建表结构 */
export function parseTableFromJson(input: string): ParsedTableDef {
  const text = input.trim()
  if (!text) throw new Error('请粘贴 JSON 内容')

  let data: unknown
  try {
    data = JSON.parse(text)
  } catch {
    throw new Error('JSON 格式不正确')
  }

  let tableName = ''
  let tableComment = ''
  let list: JsonColumn[] = []

  if (Array.isArray(data)) {
    list = data as JsonColumn[]
  } else if (data && typeof data === 'object') {
    const obj = data as Record<string, unknown>
    tableName = pickString(obj, ['tableName', 'table', 'name'])
    tableComment = pickString(obj, ['tableComment', 'comment', 'remarks'])
    const cols = obj.columns ?? obj.fields ?? obj.columnList
    if (!Array.isArray(cols)) throw new Error('JSON 需包含 columns 数组')
    list = cols as JsonColumn[]
  } else {
    throw new Error('JSON 需为对象或数组')
  }

  const columns = list.map(parseJsonColumn).filter((c): c is TableColumnDef => !!c)
  if (!columns.length) throw new Error('未解析到有效字段')

  return {
    tableName: tableName || undefined,
    tableComment: tableComment || undefined,
    columns,
  }
}

function javaTypeToMysql(type: string) {
  const t = type.replace(/\s+/g, '')
  const map: Record<string, { type: string; length?: string }> = {
    Long: { type: 'BIGINT' },
    long: { type: 'BIGINT' },
    Integer: { type: 'INT' },
    int: { type: 'INT' },
    Short: { type: 'SMALLINT' },
    short: { type: 'SMALLINT' },
    Byte: { type: 'TINYINT' },
    byte: { type: 'TINYINT' },
    Boolean: { type: 'TINYINT', length: '1' },
    boolean: { type: 'TINYINT', length: '1' },
    String: { type: 'VARCHAR', length: '255' },
    BigDecimal: { type: 'DECIMAL', length: '10,2' },
    Double: { type: 'DOUBLE' },
    double: { type: 'DOUBLE' },
    Float: { type: 'FLOAT' },
    float: { type: 'FLOAT' },
    LocalDateTime: { type: 'DATETIME' },
    Date: { type: 'DATETIME' },
    Timestamp: { type: 'TIMESTAMP' },
    LocalDate: { type: 'DATE' },
    LocalTime: { type: 'TIME' },
    JsonNode: { type: 'JSON' },
    Object: { type: 'JSON' },
  }
  if (map[t]) return map[t]
  if (t.endsWith('[]') || t === 'byte[]') return { type: 'BLOB' }
  return { type: 'VARCHAR', length: '255' }
}

function extractAnnotationValue(block: string, keys: string[]) {
  for (const key of keys) {
    const re = new RegExp(`${key}\\s*\\(\\s*(?:value\\s*=\\s*)?["']([^"']+)["']`, 'i')
    const m = block.match(re)
    if (m?.[1]) return m[1]
    const re2 = new RegExp(`${key}\\s*=\\s*["']([^"']+)["']`, 'i')
    const m2 = block.match(re2)
    if (m2?.[1]) return m2[1]
  }
  return ''
}

function hasAnnotation(block: string, names: string[]) {
  return names.some((n) => new RegExp(`@${n}\\b`).test(block))
}

function isAutoIncrement(block: string) {
  return (
    /IdType\.AUTO/.test(block) ||
    /GenerationType\.IDENTITY/.test(block) ||
    /AUTO_INCREMENT/i.test(block) ||
    hasAnnotation(block, ['TableId'])
  )
}

function isPrimitiveType(type: string) {
  return type === type.toLowerCase() && type !== 'string'
}

/** 从注解或 Javadoc 提取字段注释 */
function extractFieldComment(block: string, javadoc: string) {
  const schema = block.match(/@Schema\s*\([^)]*description\s*=\s*["']([^"']+)["']/i)
  if (schema?.[1]) return schema[1].trim()

  const fromAnno = extractAnnotationValue(block, ['ApiModelProperty', 'Comment', 'Schema'])
  if (fromAnno) return fromAnno

  return javadoc
}

/** 解析 Javadoc / 块注释文本 */
function normalizeBlockComment(lines: string[]) {
  return lines
    .map((l) => l.replace(/^\*\s?/, '').trim())
    .filter((l) => l && l !== '/')
    .join(' ')
    .trim()
}

/** 从 Java 实体类解析建表结构 */
export function parseTableFromJava(input: string): ParsedTableDef {
  const text = input.trim()
  if (!text) throw new Error('请粘贴 Java 实体类代码')

  const tableNameMatch =
    text.match(/@TableName\s*\(\s*(?:value\s*=\s*)?["']([^"']+)["']\s*\)/) ||
    text.match(/@Table\s*\(\s*name\s*=\s*["']([^"']+)["']\s*\)/)
  const classMatch = text.match(/class\s+(\w+)/)
  const tableName = tableNameMatch?.[1] || (classMatch ? camelToSnake(classMatch[1]) : '')

  const lines = text.split(/\r?\n/)
  const columns: TableColumnDef[] = []
  let pendingComment = ''
  let annoBuffer: string[] = []
  let inBlockComment = false
  let blockCommentLines: string[] = []

  const flushField = (annoLines: string[], fieldLine: string) => {
    const block = [...annoLines, fieldLine].join('\n')
    const fieldMatch = fieldLine.match(/private\s+([\w.[\]]+)\s+(\w+)\s*;/)
    if (!fieldMatch) return

    const javaType = fieldMatch[1]
    const fieldName = fieldMatch[2]
    const mysql = javaTypeToMysql(javaType)
    const colName =
      extractAnnotationValue(block, ['TableField', 'Column']) || camelToSnake(fieldName)
    const primaryKey = hasAnnotation(block, ['TableId', 'Id'])
    const autoIncrement = primaryKey && isAutoIncrement(block)
    const nullable = primaryKey ? false : !isPrimitiveType(javaType)
    const comment = extractFieldComment(block, pendingComment)

    columns.push(
      newColumn({
        name: colName,
        type: mysql.type,
        length: mysql.length ?? '',
        primaryKey,
        autoIncrement,
        nullable,
        comment,
      }),
    )
    pendingComment = ''
  }

  for (const line of lines) {
    const trimmed = line.trim()
    if (!trimmed) continue

    // 多行块注释
    if (inBlockComment) {
      if (trimmed.includes('*/')) {
        const beforeClose = trimmed.replace(/\*\/.*$/, '').trim()
        if (beforeClose && beforeClose !== '/**' && beforeClose !== '/*') {
          blockCommentLines.push(beforeClose.replace(/^\*\s?/, ''))
        }
        pendingComment = normalizeBlockComment(blockCommentLines)
        inBlockComment = false
        blockCommentLines = []
      } else {
        blockCommentLines.push(trimmed.replace(/^\*\s?/, ''))
      }
      continue
    }

    // 块注释开始
    if (trimmed.startsWith('/**') || trimmed.startsWith('/*')) {
      const singleLine = trimmed.match(/^\/\*\*?\s*(.+?)\s*\*\/$/)
      if (singleLine) {
        pendingComment = singleLine[1].replace(/^\*\s?/, '').trim()
        continue
      }
      inBlockComment = true
      blockCommentLines = []
      const inlineStart = trimmed.replace(/^\/\*\*?/, '').trim()
      if (inlineStart && inlineStart !== '/**' && inlineStart !== '/*' && !inlineStart.startsWith('*/')) {
        blockCommentLines.push(inlineStart.replace(/^\*\s?/, ''))
      }
      if (trimmed.endsWith('*/') && trimmed.length > 4) {
        pendingComment = normalizeBlockComment(blockCommentLines)
        inBlockComment = false
        blockCommentLines = []
      }
      continue
    }

    const lineComment = trimmed.match(/^\/\/\s*(.+)$/)
    if (lineComment) {
      pendingComment = lineComment[1].trim()
      continue
    }

    if (trimmed.startsWith('@')) {
      annoBuffer.push(trimmed)
      continue
    }

    if (/private\s+[\w.[\]]+\s+\w+\s*;/.test(trimmed)) {
      flushField(annoBuffer, trimmed)
      annoBuffer = []
      continue
    }

    if (!trimmed.startsWith('@') && !trimmed.startsWith('private')) {
      annoBuffer = []
    }
  }

  if (!columns.length) throw new Error('未解析到实体字段，请检查类定义')

  return {
    tableName: tableName || undefined,
    columns,
  }
}

export function applyParsedTable(
  parsed: ParsedTableDef,
  targets: {
    tableName: { value: string }
    tableComment: { value: string }
    columns: { value: TableColumnDef[] }
  },
) {
  if (parsed.tableName) targets.tableName.value = parsed.tableName
  if (parsed.tableComment) targets.tableComment.value = parsed.tableComment
  targets.columns.value = parsed.columns
}
