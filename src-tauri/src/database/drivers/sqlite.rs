//! SQLite 文件连接、查询、元数据与转储。

use crate::database::task::leading_sql_text;
use crate::database::types::{
    ColumnInfo, ConnectionInfo, DatabaseConfig, SchemaObjects, SqlResult, MAX_QUERY_ROWS,
};

pub(in crate::database) fn sqlite_path(cfg: &DatabaseConfig) -> Result<String, String> {
    let path = cfg
        .database
        .as_deref()
        .map(str::trim)
        .filter(|s| {
            !s.is_empty()
                && (s.contains('/')
                    || s.contains('\\')
                    || s.ends_with(".db")
                    || s.ends_with(".sqlite")
                    || s.ends_with(".sqlite3"))
        })
        .unwrap_or(cfg.host.trim());
    if path.is_empty() {
        return Err("请选择 SQLite 文件".into());
    }
    Ok(path.to_string())
}

pub(in crate::database) fn sqlite_label(path: &str) -> String {
    std::path::Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("main")
        .to_string()
}

pub(in crate::database) fn open_sqlite(path: &str) -> Result<rusqlite::Connection, String> {
    rusqlite::Connection::open(path).map_err(|e| format!("连接 SQLite 失败: {e}"))
}

fn sqlite_value_to_string(value: rusqlite::types::ValueRef<'_>) -> String {
    match value {
        rusqlite::types::ValueRef::Null => String::new(),
        rusqlite::types::ValueRef::Integer(v) => v.to_string(),
        rusqlite::types::ValueRef::Real(v) => v.to_string(),
        rusqlite::types::ValueRef::Text(v) => String::from_utf8_lossy(v).into_owned(),
        rusqlite::types::ValueRef::Blob(v) => format!("<blob {} bytes>", v.len()),
    }
}

fn sqlite_quote_ident(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

pub(in crate::database) fn sqlite_connect_sync(
    cfg: &DatabaseConfig,
) -> Result<ConnectionInfo, String> {
    let path = sqlite_path(cfg)?;
    let conn = open_sqlite(&path)?;
    let version: String = conn
        .query_row("SELECT sqlite_version()", [], |r| r.get(0))
        .map_err(|e| format!("读取 SQLite 版本失败: {e}"))?;
    Ok(ConnectionInfo {
        version,
        databases: vec![sqlite_label(&path)],
    })
}

pub(in crate::database) fn sqlite_schema_sync(
    cfg: &DatabaseConfig,
) -> Result<SchemaObjects, String> {
    let conn = open_sqlite(&sqlite_path(cfg)?)?;
    let mut stmt = conn
        .prepare(
            "SELECT name, type FROM sqlite_master
             WHERE name NOT LIKE 'sqlite_%' AND type IN ('table','view','trigger')
             ORDER BY name COLLATE NOCASE",
        )
        .map_err(|e| format!("获取对象列表失败: {e}"))?;
    let rows = stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|e| format!("获取对象列表失败: {e}"))?;
    let mut tables = Vec::new();
    let mut views = Vec::new();
    let mut triggers = Vec::new();
    for row in rows {
        let (name, kind) = row.map_err(|e| format!("读取对象失败: {e}"))?;
        match kind.as_str() {
            "view" => views.push(name),
            "trigger" => triggers.push(name),
            _ => tables.push(name),
        }
    }
    Ok(SchemaObjects {
        tables,
        views,
        procedures: vec![],
        functions: vec![],
        triggers,
        events: vec![],
        schemas: vec![],
    })
}

pub(in crate::database) fn sqlite_columns_sync(
    cfg: &DatabaseConfig,
    table: &str,
) -> Result<Vec<ColumnInfo>, String> {
    let conn = open_sqlite(&sqlite_path(cfg)?)?;
    let sql = format!("PRAGMA table_info({})", sqlite_quote_ident(table));
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| format!("获取列信息失败: {e}"))?;
    let rows = stmt
        .query_map([], |row| {
            let name: String = row.get(1)?;
            let col_type: String = row.get(2)?;
            let notnull: i64 = row.get(3)?;
            let default: Option<String> = row.get(4)?;
            let pk: i64 = row.get(5)?;
            Ok(ColumnInfo {
                collation: None,
                name,
                col_type: if col_type.is_empty() {
                    "TEXT".into()
                } else {
                    col_type
                },
                nullable: notnull == 0,
                key: if pk > 0 { "PRI".into() } else { String::new() },
                default,
                extra: None,
                comment: None,
            })
        })
        .map_err(|e| format!("获取列信息失败: {e}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("读取列信息失败: {e}"))
}

pub(in crate::database) fn sqlite_object_ddl_sync(
    cfg: &DatabaseConfig,
    name: &str,
) -> Result<String, String> {
    let conn = open_sqlite(&sqlite_path(cfg)?)?;
    let mut stmt = conn
        .prepare(
            "SELECT sql FROM sqlite_master WHERE sql IS NOT NULL AND
           (name=?1 OR (tbl_name=?1 AND type IN ('index','trigger')))
         ORDER BY CASE type WHEN 'table' THEN 0 WHEN 'index' THEN 1 ELSE 2 END, name",
        )
        .map_err(|e| e.to_string())?;
    let definitions = stmt
        .query_map([name], |row| row.get::<_, String>(0))
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    if definitions.is_empty() {
        return Err("未找到 DDL".into());
    }
    Ok(definitions.join(";\n"))
}

pub(in crate::database) fn sqlite_execute_sync(
    cfg: &DatabaseConfig,
    sql: &str,
    task: &crate::database::task::QueryTask,
) -> Result<SqlResult, String> {
    let trimmed = sql.trim();
    if trimmed.is_empty() {
        return Err("SQL 不能为空".into());
    }
    let conn = open_sqlite(&sqlite_path(cfg)?)?;
    let handle = conn.get_interrupt_handle();
    let _registration = task.register(move || {
        handle.interrupt();
        Ok(())
    })?;
    let leading = leading_sql_text(trimmed);
    let upper = leading.to_ascii_uppercase();
    let is_query = upper.starts_with("SELECT")
        || upper.starts_with("PRAGMA")
        || upper.starts_with("EXPLAIN")
        || upper.starts_with("WITH");
    if is_query {
        let mut stmt = conn
            .prepare(trimmed)
            .map_err(|e| format!("执行 SQL 失败: {e}"))?;
        let columns: Vec<String> = stmt
            .column_names()
            .iter()
            .map(|n| (*n).to_string())
            .collect();
        let mut rows: Vec<Vec<Option<String>>> = Vec::new();
        let mut truncated = false;
        let mut rows_iter = stmt.query([]).map_err(|e| format!("执行 SQL 失败: {e}"))?;
        while let Some(row) = rows_iter.next().map_err(|e| format!("读取结果失败: {e}"))? {
            if rows.len() >= MAX_QUERY_ROWS {
                truncated = true;
                break;
            }
            let mut vals = Vec::with_capacity(columns.len());
            for i in 0..columns.len() {
                vals.push(match row.get_ref(i).map_err(|e| e.to_string())? {
                    rusqlite::types::ValueRef::Null => None,
                    v => Some(sqlite_value_to_string(v)),
                });
            }
            rows.push(vals);
        }
        let count = rows.len();
        let message = if truncated {
            format!("查询成功，已截断显示前 {count} 行")
        } else {
            format!("查询成功，返回 {count} 行")
        };
        Ok(SqlResult {
            mongo_ids: None,
            columns,
            rows,
            affected: 0,
            message,
            truncated,
        })
    } else {
        let affected = conn
            .execute(trimmed, [])
            .map_err(|e| format!("执行 SQL 失败: {e}"))? as u64;
        Ok(SqlResult {
            mongo_ids: None,
            columns: vec![],
            rows: vec![],
            affected,
            message: format!("执行成功，影响 {affected} 行"),
            truncated: false,
        })
    }
}

pub(in crate::database) fn sqlite_script_sync(
    cfg: &DatabaseConfig,
    sql: &str,
) -> Result<String, String> {
    let conn = open_sqlite(&sqlite_path(cfg)?)?;
    conn.execute_batch(sql)
        .map_err(|e| format!("执行脚本失败: {e}"))?;
    Ok("脚本执行成功".into())
}

pub(in crate::database) fn sqlite_dump_sync(
    cfg: &DatabaseConfig,
    mode: &str,
    only: Option<&str>,
) -> Result<(String, usize, u64), String> {
    let mut bytes = Vec::new();
    let (tables, count) = sqlite_dump_to(cfg, mode, only, &mut bytes, &Default::default())?;
    Ok((
        String::from_utf8(bytes).map_err(|e| e.to_string())?,
        tables,
        count,
    ))
}

pub(in crate::database) fn sqlite_dump_to(
    cfg: &DatabaseConfig,
    mode: &str,
    only: Option<&str>,
    out: &mut dyn std::io::Write,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<(usize, u64), String> {
    let check = || {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            Err("已取消导出".to_string())
        } else {
            Ok(())
        }
    };
    let mut tables = 0;
    let mut count = 0;
    let path = sqlite_path(cfg)?;
    let conn = open_sqlite(&path)?;
    let include_data = mode == "full";
    conn.execute_batch("BEGIN").map_err(|e| e.to_string())?;
    let mut write = |s: &str| out.write_all(s.as_bytes()).map_err(|e| e.to_string());
    write("-- x-board SQLite Dump\n")?;
    write(&format!("-- File: {path}\n\n"))?;
    write("PRAGMA foreign_keys = OFF;\nBEGIN TRANSACTION;\n\n")?;

    let mut stmt = conn
        .prepare(
            "SELECT name, type, sql FROM sqlite_master
             WHERE sql IS NOT NULL AND name NOT GLOB 'sqlite_*' AND (?1 IS NULL OR tbl_name = ?1)
             ORDER BY CASE type WHEN 'table' THEN 0 WHEN 'index' THEN 1 WHEN 'trigger' THEN 2 ELSE 3 END, name COLLATE NOCASE",
        )
        .map_err(|e| format!("获取对象失败: {e}"))?;
    let objects: Vec<(String, String, String)> = stmt
        .query_map([only], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .map_err(|e| format!("获取对象失败: {e}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("读取对象失败: {e}"))?;
    drop(stmt);

    for (name, kind, sql) in &objects {
        check()?;
        if kind == "table" {
            tables += 1;
        }
        write(&format!("-- {kind}: {name}\n"))?;
        write(sql)?;
        if !sql.trim_end().ends_with(';') {
            write(";")?;
        }
        write("\n\n")?;
        if include_data && kind == "table" {
            let ident = sqlite_quote_ident(name);
            let mut info = conn
                .prepare("SELECT name FROM pragma_table_xinfo(?1) WHERE hidden=0 ORDER BY cid")
                .map_err(|e| e.to_string())?;
            let fields = info
                .query_map([name], |r| r.get::<_, String>(0))
                .map_err(|e| e.to_string())?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;
            let projection = fields
                .iter()
                .map(|c| sqlite_quote_ident(c))
                .collect::<Vec<_>>()
                .join(", ");
            let mut q = conn
                .prepare(&format!("SELECT {projection} FROM {ident}"))
                .map_err(|e| format!("读取表 {name} 失败: {e}"))?;
            let cols: Vec<String> = q.column_names().iter().map(|n| (*n).to_string()).collect();
            if cols.is_empty() {
                continue;
            }
            let col_list = cols
                .iter()
                .map(|c| sqlite_quote_ident(c))
                .collect::<Vec<_>>()
                .join(", ");
            let mut rows = q
                .query([])
                .map_err(|e| format!("读取表 {name} 失败: {e}"))?;
            while let Some(row) = rows
                .next()
                .map_err(|e| format!("读取表 {name} 失败: {e}"))?
            {
                check()?;
                count += 1;
                let mut vals = Vec::with_capacity(cols.len());
                for i in 0..cols.len() {
                    let v = row.get_ref(i).unwrap_or(rusqlite::types::ValueRef::Null);
                    vals.push(match v {
                        rusqlite::types::ValueRef::Null => "NULL".into(),
                        rusqlite::types::ValueRef::Integer(n) => n.to_string(),
                        rusqlite::types::ValueRef::Real(n) => n.to_string(),
                        rusqlite::types::ValueRef::Text(t) => {
                            format!("'{}'", String::from_utf8_lossy(t).replace('\'', "''"))
                        }
                        rusqlite::types::ValueRef::Blob(b) => format!("X'{}'", hex_bytes(b)),
                    });
                }
                write(&format!(
                    "INSERT INTO {ident} ({col_list}) VALUES ({});\n",
                    vals.join(", ")
                ))?;
            }
            write("\n")?;
        }
    }
    write("COMMIT;\nPRAGMA foreign_keys = ON;\n")?;
    if only.is_some() && tables == 0 {
        return Err("表不存在".into());
    }
    Ok((tables, count))
}

fn hex_bytes(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}

pub(in crate::database) fn test_sqlite_sync(path: &str) -> Result<String, String> {
    let path = path.trim();
    if path.is_empty() {
        return Err("请选择 SQLite 文件".into());
    }
    let conn = rusqlite::Connection::open(path).map_err(|e| format!("连接 SQLite 失败: {e}"))?;
    let version: String = conn
        .query_row("SELECT sqlite_version()", [], |r| r.get(0))
        .map_err(|e| format!("读取 SQLite 版本失败: {e}"))?;
    Ok(format!("连接成功，SQLite 版本: {version}"))
}

// Hold the write lock from the backup snapshot through the DDL commit.
pub(in crate::database) fn rebuild(
    cfg: &DatabaseConfig,
    table: &str,
    path: &str,
) -> Result<(), String> {
    use std::io::Write;
    let mut conn = open_sqlite(&sqlite_path(cfg)?)?;
    let tx = conn
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    let refs: i64 = tx
        .query_row(
            "SELECT count(*) FROM sqlite_master m JOIN pragma_foreign_key_list(m.name) f
         WHERE m.type='table' AND f.\"table\" = ?1 COLLATE NOCASE",
            [table],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    if refs != 0 {
        return Err("存在外键引用，已阻止重建".into());
    }
    let mut stmt = tx.prepare("SELECT sql FROM sqlite_master WHERE tbl_name=?1 AND sql IS NOT NULL
        AND type IN ('table','index','trigger') ORDER BY CASE type WHEN 'table' THEN 0 WHEN 'index' THEN 1 ELSE 2 END")
        .map_err(|e|e.to_string())?;
    let ddl = stmt
        .query_map([table], |r| r.get::<_, String>(0))
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    drop(stmt);
    if !ddl
        .first()
        .is_some_and(|s| s.to_ascii_uppercase().starts_with("CREATE TABLE "))
    {
        return Err("仅支持重建普通 SQLite 表".into());
    }
    let validation = rusqlite::Connection::open_in_memory().map_err(|e| e.to_string())?;
    for sql in &ddl {
        validation
            .execute_batch(sql)
            .map_err(|e| format!("结构预检失败：{e}"))?;
    }
    let file = std::fs::File::create_new(path).map_err(|e| format!("请指定新的备份文件：{e}"))?;
    let mut out = std::io::BufWriter::new(file);
    sqlite_dump_to(cfg, "full", Some(table), &mut out, &Default::default())?;
    out.flush()
        .and_then(|_| out.get_ref().sync_all())
        .map_err(|e| e.to_string())?;
    tx.execute(&format!("DROP TABLE {}", sqlite_quote_ident(table)), [])
        .map_err(|e| e.to_string())?;
    for sql in &ddl {
        tx.execute_batch(sql).map_err(|e| e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn sqlite_table_export_roundtrip_over_limit() {
        let path = std::env::temp_dir().join(format!("xboard-test-{}.db", uuid::Uuid::new_v4()));
        let cfg = super::DatabaseConfig {
            host: path.to_string_lossy().into_owned(),
            port: 0,
            username: String::new(),
            password: String::new(),
            database: None,
            engine: Some("sqlite".into()),
            service: None,
            tls: None,
            ssh_tunnel: None,
        };
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute_batch(
            "CREATE TABLE demo(id INTEGER PRIMARY KEY); CREATE TABLE other(a TEXT);
            WITH RECURSIVE ids(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM ids WHERE i<10001)
            INSERT INTO demo SELECT i FROM ids;
            CREATE UNIQUE INDEX demo_index ON demo(id);
            CREATE TRIGGER demo_trigger BEFORE INSERT ON demo BEGIN SELECT RAISE(ABORT,'blocked'); END;",
        )
        .unwrap();
        drop(db);
        let (sql, tables, rows) = super::sqlite_dump_sync(&cfg, "full", Some("demo")).unwrap();
        let ddl = super::sqlite_object_ddl_sync(&cfg, "demo").unwrap();
        assert!(ddl.contains("demo_trigger") && ddl.contains("demo_index"));
        let backup = path.with_extension("sql");
        assert!(super::rebuild(&cfg, "demo", path.to_str().unwrap()).is_err());
        super::rebuild(&cfg, "demo", backup.to_str().unwrap()).unwrap();
        let db = rusqlite::Connection::open(&path).unwrap();
        assert_eq!(
            db.query_row("SELECT count(*) FROM demo", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert!(db.execute("INSERT INTO demo VALUES(20000)", []).is_err());
        drop(db);
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), sql);
        std::fs::remove_file(backup).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!((tables, rows), (1, 10001));
        let restored = rusqlite::Connection::open_in_memory().unwrap();
        restored.execute_batch(&sql).unwrap();
        assert_eq!(
            restored
                .query_row("SELECT count(*) FROM demo", [], |r| r.get::<_, i32>(0))
                .unwrap(),
            10001
        );
        assert!(!sql.contains("CREATE TABLE other"));
        assert!(sql.contains("CREATE UNIQUE INDEX demo_index"));
        assert!(restored
            .execute("INSERT INTO demo VALUES(20000)", [])
            .is_err());
    }
}
