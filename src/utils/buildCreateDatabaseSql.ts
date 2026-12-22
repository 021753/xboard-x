export interface CreateDatabaseOptions {
  name: string
  charset: string
  collation: string
}

function escapeIdent(name: string) {
  return `\`${name.replace(/`/g, '``')}\``
}

/** 生成 CREATE DATABASE SQL */
export function buildCreateDatabaseSql(options: CreateDatabaseOptions): string {
  const name = options.name.trim()
  if (!name) throw new Error('请填写数据库名')
  if (!/^[a-zA-Z0-9_]+$/.test(name)) {
    throw new Error('数据库名仅支持字母、数字和下划线')
  }

  const charset = (options.charset || 'utf8mb4').trim()
  if (!/^[a-zA-Z0-9_]+$/.test(charset)) {
    throw new Error('字符集仅支持字母、数字和下划线')
  }
  const collation = (options.collation || '').trim()
  if (collation && !/^[a-zA-Z0-9_]+$/.test(collation)) {
    throw new Error('排序规则仅支持字母、数字和下划线')
  }
  let sql = `CREATE DATABASE ${escapeIdent(name)} DEFAULT CHARACTER SET ${charset}`
  if (collation) {
    sql += ` COLLATE ${collation}`
  }
  return sql
}
