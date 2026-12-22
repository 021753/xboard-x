import { wrapIdent, type DbEngine } from './connectionKinds'

export function tableDialect(engine: DbEngine | null, table: string) {
  const mysql = !engine || engine === 'mysql' || engine === 'mariadb'
  const source = wrapIdent(table, engine)
  const literal = (s: string) => "N'" + s.replace(/'/g, "''") + "'"
  const newIdent = (name: string) => {
    if (!name.trim() || name.includes('.')) throw new Error('请输入不含库名或架构名的新表名')
    if (engine === 'mongodb') throw new Error('集合不支持该表操作')
    return wrapIdent(name, engine)
  }
  return {
    mysql,
    rename(name: string) {
      const next = newIdent(name)
      if (mysql) return `RENAME TABLE ${source} TO ${next}`
      if (engine === 'sqlserver') return `EXEC sp_rename ${literal(source)}, ${literal(name)}, N'OBJECT'`
      return `ALTER TABLE ${source} RENAME TO ${next}`
    },
    duplicate(name: string) {
      const target = newIdent(name)
      if (mysql) return [`CREATE TABLE ${target} LIKE ${source}`, `INSERT INTO ${target} SELECT * FROM ${source}`]
      if (engine === 'postgres') return [`CREATE TABLE ${target} (LIKE ${source} INCLUDING ALL)`, `INSERT INTO ${target} OVERRIDING SYSTEM VALUE SELECT * FROM ${source}`]
      if (engine === 'sqlserver') return [`SELECT * INTO ${target} FROM ${source}`]
      return [`CREATE TABLE ${target} AS SELECT * FROM ${source}`]
    },
    clear() {
      if (engine === 'mongodb') return JSON.stringify({ delete: table, deletes: [{ q: {}, limit: 0 }] })
      if (engine === 'sqlite') return `DELETE FROM ${source}`
      return `TRUNCATE TABLE ${source}`
    },
    maintenance(action: 'analyze' | 'optimize' | 'check' | 'repair') {
      if (mysql) return `${action.toUpperCase()} TABLE ${source}`
      if (action === 'analyze' && (engine === 'sqlite' || engine === 'postgres')) return `ANALYZE ${source}`
      if (action === 'analyze' && engine === 'sqlserver') return `UPDATE STATISTICS ${source}`
      if (action === 'check' && engine === 'sqlite') return `PRAGMA integrity_check(${source})`
      if (action === 'optimize' && engine === 'postgres') return `VACUUM ANALYZE ${source}`
      throw new Error('当前数据库不支持此维护操作')
    },
  }
}

// Match the qualified names returned by each driver's schema listing.
export function tableCommentSql(engine: DbEngine | null, database: string) {
  switch (engine) {
    case 'mysql':
    case 'mariadb':
      return `SELECT TABLE_NAME, TABLE_COMMENT FROM information_schema.TABLES
              WHERE TABLE_SCHEMA = DATABASE() AND TABLE_TYPE = 'BASE TABLE' AND TABLE_COMMENT <> ''`
    case 'postgres':
      return `SELECT CASE WHEN n.nspname = 'public' THEN c.relname::text ELSE n.nspname || '.' || c.relname END AS table_name,
                     obj_description(c.oid, 'pg_class') AS table_comment
              FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
              WHERE c.relkind IN ('r', 'p') AND obj_description(c.oid, 'pg_class') IS NOT NULL`
    case 'sqlserver':
      return `SELECT CASE WHEN s.name = 'dbo' THEN t.name ELSE s.name + '.' + t.name END AS table_name,
                     CONVERT(nvarchar(max), p.value) AS table_comment
              FROM sys.tables t JOIN sys.schemas s ON s.schema_id = t.schema_id
              JOIN sys.extended_properties p ON p.major_id = t.object_id AND p.minor_id = 0
              WHERE p.class = 1 AND p.name = N'MS_Description'`
    case 'oracle':
      return `SELECT table_name, comments AS table_comment FROM all_tab_comments
              WHERE owner = '${database.toUpperCase().replace(/'/g, "''")}' AND comments IS NOT NULL`
    default:
      return null
  }
}
