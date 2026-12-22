//! PostgreSQL 驱动。

use crate::database::connection::{db_name, host, DRIVER_CONNECT_TIMEOUT};
use crate::database::drivers::split_schema_table;
use crate::database::task::{is_query_statement, split_sql_statements};
use crate::database::types::{
    exec_result, nullable_result, ColumnInfo, DatabaseConfig, SchemaObjects, SqlResult,
    MAX_QUERY_ROWS,
};

fn format_pg_error(e: &postgres::Error) -> String {
    if let Some(db) = e.as_db_error() {
        let mut msg = db.message().to_string();
        if let Some(postgres::error::ErrorPosition::Original(pos)) = db.position() {
            msg.push_str(&format!(" (位置 {pos})"));
        }
        if let Some(detail) = db.detail() {
            if !detail.trim().is_empty() {
                msg.push_str(&format!("；详情: {detail}"));
            }
        }
        if let Some(hint) = db.hint() {
            if !hint.trim().is_empty() {
                msg.push_str(&format!("；建议: {hint}"));
            }
        }
        let code = db.code().code();
        if !code.is_empty() {
            msg.push_str(&format!(" [{code}]"));
        }
        let lower = db.message().to_ascii_lowercase();
        if code == "42601"
            && (lower.contains('`')
                || lower.contains("auto_increment")
                || lower.contains("engine")
                || lower.contains("charset"))
        {
            msg.push_str(
                "（提示：PostgreSQL 请使用双引号 \"name\" 代替反引号，自增用 BIGSERIAL / IDENTITY，且不支持 ENGINE/CHARSET 或行内 INDEX）",
            );
        }
        return msg;
    }
    if let Some(src) = std::error::Error::source(e) {
        let base = e.to_string();
        let detail = src.to_string();
        if !detail.is_empty() && !base.contains(&detail) {
            return format!("{base}: {detail}");
        }
    }
    e.to_string()
}

pub(in crate::database) fn pg_err(action: &str, e: postgres::Error) -> String {
    format!("{action}: {}", format_pg_error(&e))
}

pub(in crate::database) fn pg_client(
    cfg: &DatabaseConfig,
    override_db: Option<&str>,
) -> Result<postgres::Client, String> {
    let mut c = postgres::Config::new();
    c.host(host(cfg));
    c.port(cfg.port);
    c.user(cfg.username.trim());
    c.password(&cfg.password);
    c.connect_timeout(DRIVER_CONNECT_TIMEOUT);
    let db = override_db.or_else(|| db_name(cfg)).unwrap_or("postgres");
    c.dbname(db);
    c.connect(postgres::NoTls)
        .map_err(|e| pg_err("连接 PostgreSQL 失败", e))
}

// Option<RawValue> also distinguishes NULL for types without a text decoder.
#[derive(Debug)]
struct RawValue;
impl<'a> postgres::types::FromSql<'a> for RawValue {
    fn accepts(_: &postgres::types::Type) -> bool {
        true
    }
    fn from_sql(
        _: &postgres::types::Type,
        _: &'a [u8],
    ) -> Result<Self, Box<dyn std::error::Error + Sync + Send>> {
        Ok(Self)
    }
}

fn pg_cell(row: &postgres::Row, idx: usize) -> Option<String> {
    if let Ok(v) = row.try_get::<_, Option<String>>(idx) {
        return v;
    }
    if let Ok(v) = row.try_get::<_, Option<i64>>(idx) {
        return v.map(|n| n.to_string());
    }
    if let Ok(v) = row.try_get::<_, Option<i32>>(idx) {
        return v.map(|n| n.to_string());
    }
    if let Ok(v) = row.try_get::<_, Option<f64>>(idx) {
        return v.map(|n| n.to_string());
    }
    if let Ok(v) = row.try_get::<_, Option<bool>>(idx) {
        return v.map(|n| n.to_string());
    }
    if let Ok(v) = row.try_get::<_, Option<&[u8]>>(idx) {
        return v.map(|b| String::from_utf8_lossy(b).into_owned());
    }
    if let Ok(v) = row.try_get::<_, Option<i16>>(idx) {
        return v.map(|v| v.to_string());
    }
    if let Ok(v) = row.try_get::<_, Option<f32>>(idx) {
        return v.map(|v| v.to_string());
    }
    row.get::<_, Option<RawValue>>(idx)
        .map(|_| "[unsupported]".into())
}

pub(super) fn pg_schema(cfg: &DatabaseConfig) -> Result<SchemaObjects, String> {
    let mut client = pg_client(cfg, None)?;
    let mut schemas: Vec<String> = client
        .query(
            "SELECT schema_name
             FROM information_schema.schemata
             WHERE schema_name NOT IN ('pg_catalog', 'information_schema')
               AND schema_name NOT LIKE 'pg_toast%'
               AND schema_name NOT LIKE 'pg_temp_%'
             ORDER BY CASE WHEN schema_name = 'public' THEN 0 ELSE 1 END, schema_name",
            &[],
        )
        .ok()
        .map(|rows| rows.iter().map(|r| r.get::<_, String>(0)).collect())
        .unwrap_or_default();
    if schemas.is_empty() {
        schemas.push("public".into());
    }
    let tables = client
        .query(
            "SELECT CASE WHEN schemaname = 'public' THEN tablename ELSE schemaname || '.' || tablename END
             FROM pg_catalog.pg_tables
             WHERE schemaname NOT IN ('pg_catalog', 'information_schema')
             ORDER BY 1",
            &[],
        )
        .map_err(|e| pg_err("获取 PostgreSQL 表失败", e))?
        .iter()
        .map(|r| r.get::<_, String>(0))
        .collect();
    let views = client
        .query(
            "SELECT CASE WHEN schemaname = 'public' THEN viewname ELSE schemaname || '.' || viewname END
             FROM pg_catalog.pg_views
             WHERE schemaname NOT IN ('pg_catalog', 'information_schema')
             ORDER BY 1",
            &[],
        )
        .ok()
        .map(|rows| rows.iter().map(|r| r.get::<_, String>(0)).collect())
        .unwrap_or_default();
    let functions = client
        .query(
            "SELECT DISTINCT CASE WHEN n.nspname = 'public' THEN p.proname ELSE n.nspname || '.' || p.proname END
             FROM pg_catalog.pg_proc p
             JOIN pg_catalog.pg_namespace n ON n.oid = p.pronamespace
             WHERE n.nspname NOT IN ('pg_catalog', 'information_schema')
               AND p.prokind = 'f'
             ORDER BY 1",
            &[],
        )
        .ok()
        .map(|rows| rows.iter().map(|r| r.get::<_, String>(0)).collect())
        .unwrap_or_default();
    Ok(SchemaObjects {
        tables,
        views,
        procedures: Vec::new(),
        functions,
        triggers: Vec::new(),
        events: Vec::new(),
        schemas,
    })
}

pub(super) fn pg_columns(cfg: &DatabaseConfig, table: &str) -> Result<Vec<ColumnInfo>, String> {
    let (schema, name) = split_schema_table(table, "public");
    let mut client = pg_client(cfg, None)?;
    let rows = client
        .query(
            "SELECT c.column_name, c.data_type, c.is_nullable, c.column_default,
                    CASE WHEN bool_or(tc.constraint_type = 'PRIMARY KEY') THEN 'PRI' ELSE '' END AS col_key
             FROM information_schema.columns c
             LEFT JOIN information_schema.key_column_usage kcu
               ON c.table_schema = kcu.table_schema AND c.table_name = kcu.table_name AND c.column_name = kcu.column_name
             LEFT JOIN information_schema.table_constraints tc
               ON kcu.constraint_name = tc.constraint_name AND kcu.table_schema = tc.table_schema AND kcu.table_name = tc.table_name
             WHERE c.table_schema = $1 AND c.table_name = $2
             GROUP BY c.column_name, c.data_type, c.is_nullable, c.column_default, c.ordinal_position
             ORDER BY c.ordinal_position",
            &[&schema, &name],
        )
        .map_err(|e| pg_err("获取 PostgreSQL 列失败", e))?;
    Ok(rows
        .iter()
        .map(|r| ColumnInfo {
            collation: None,
            name: r.get(0),
            col_type: r.get::<_, Option<String>>(1).unwrap_or_default(),
            nullable: r
                .get::<_, Option<String>>(2)
                .unwrap_or_default()
                .eq_ignore_ascii_case("YES"),
            key: r.get::<_, Option<String>>(4).unwrap_or_default(),
            default: r.get(3),
            extra: None,
            comment: None,
        })
        .collect())
}

pub(super) fn pg_execute(
    cfg: &DatabaseConfig,
    sql: &str,
    task: &crate::database::task::QueryTask,
) -> Result<SqlResult, String> {
    let mut client = pg_client(cfg, None)?;
    let token = client.cancel_token();
    let _registration = task.register(move || {
        token
            .cancel_query(postgres::NoTls)
            .map_err(|e| e.to_string())
    })?;
    let stmts = split_sql_statements(sql);
    if stmts.len() > 1 && !is_query_statement(sql) {
        client
            .batch_execute(sql)
            .map_err(|e| pg_err("执行 PostgreSQL 失败", e))?;
        return Ok(exec_result(0));
    }
    if is_query_statement(sql) {
        use postgres::fallible_iterator::FallibleIterator;
        let stmt = client.prepare(sql).map_err(|e| pg_err("准备查询失败", e))?;
        let columns = stmt.columns().iter().map(|c| c.name().to_owned()).collect();
        let mut rows = client
            .query_raw(&stmt, std::iter::empty::<&str>())
            .map_err(|e| pg_err("查询失败", e))?;
        let mut data = Vec::new();
        let mut truncated = false;
        while let Some(r) = rows.next().map_err(|e| pg_err("读取结果失败", e))? {
            if data.len() == MAX_QUERY_ROWS {
                truncated = true;
                break;
            }
            data.push((0..r.len()).map(|i| pg_cell(&r, i)).collect());
        }
        Ok(nullable_result(columns, data, truncated))
    } else {
        let n = client
            .execute(sql, &[])
            .map_err(|e| pg_err("执行 PostgreSQL 失败", e))?;
        Ok(exec_result(n))
    }
}

pub(super) fn table_ddl(cfg: &DatabaseConfig, table: &str) -> Result<super::TableDdl, String> {
    let mut client = pg_client(cfg, None)?;
    let (schema, name) = split_schema_table(table, "public");
    let ident = super::sql_ident_pg(&format!("{schema}.{name}"));
    let mut ddl = super::TableDdl::default();
    let mut defs = Vec::new();
    let rows = client
        .query(
            r#"
        SELECT a.attname::text, format_type(a.atttypid,a.atttypmod), a.attnotnull,
               a.attidentity::text, coalesce(to_jsonb(a)->>'attgenerated',''),
               pg_get_expr(d.adbin,d.adrelid),
               pg_get_serial_sequence($1,a.attname)
        FROM pg_attribute a LEFT JOIN pg_attrdef d ON d.adrelid=a.attrelid AND d.adnum=a.attnum
        WHERE a.attrelid=to_regclass($1) AND a.attnum>0 AND NOT a.attisdropped ORDER BY a.attnum
    "#,
            &[&ident],
        )
        .map_err(|e| pg_err("读取表定义失败", e))?;
    if rows.is_empty() {
        return Err("未找到表结构".into());
    }
    for row in rows {
        let col: String = row.get(0);
        let quoted = super::quote_col_ident("postgres", &col);
        let mut def = format!("{quoted} {}", row.get::<_, String>(1));
        let default: Option<String> = row.get(5);
        let seq: Option<String> = row.get(6);
        let identity: String = row.get(3);
        if !identity.is_empty() {
            ddl.identity = true;
            let mode = if identity == "a" {
                "ALWAYS"
            } else {
                "BY DEFAULT"
            };
            def.push_str(&format!(" GENERATED {mode} AS IDENTITY"));
        } else if !row.get::<_, String>(4).is_empty() {
            ddl.generated.push(col.clone());
            def.push_str(&format!(
                " GENERATED ALWAYS AS ({}) STORED",
                default.ok_or("缺少生成表达式")?
            ));
        } else if let Some(expr) = default {
            if let Some(ref seq) = seq {
                ddl.create
                    .push_str(&format!("CREATE SEQUENCE IF NOT EXISTS {seq};\n"));
                ddl.after.push_str(&format!(
                    "ALTER SEQUENCE {seq} OWNED BY {ident}.{quoted};\n"
                ));
            }
            def.push_str(&format!(" DEFAULT {expr}"));
        }
        if seq.is_some() {
            ddl.after.push_str(&format!("SELECT setval(pg_get_serial_sequence('{}','{}'),max({quoted}),true) FROM {ident} HAVING max({quoted}) IS NOT NULL;\n",ident.replace('\'',"''"),col.replace('\'',"''")));
        }
        if row.get::<_, bool>(2) {
            def.push_str(" NOT NULL");
        }
        defs.push(def);
    }
    for row in client.query("SELECT contype::text,quote_ident(conname)||' '||pg_get_constraintdef(oid) FROM pg_constraint WHERE conrelid=to_regclass($1) AND contype IN ('p','u','f','c','x') ORDER BY conname",&[&ident]).map_err(|e|pg_err("读取约束失败",e))? {
        let def = format!("CONSTRAINT {}",row.get::<_,String>(1));
        if row.get::<_,String>(0)=="f" {
            ddl.after.push_str(&format!("ALTER TABLE {ident} ADD {def};\n"));
        } else { defs.push(def); }
    }
    ddl.create.push_str(&format!(
        "CREATE TABLE {ident} (\n  {}\n);\n",
        defs.join(",\n  ")
    ));
    for row in client.query("SELECT pg_get_indexdef(i.indexrelid) FROM pg_index i WHERE indrelid=to_regclass($1) AND NOT EXISTS (SELECT FROM pg_constraint c WHERE c.conindid=i.indexrelid AND c.conrelid=i.indrelid AND c.contype IN ('p','u','x')) ORDER BY 1",&[&ident]).map_err(|e|pg_err("读取索引失败",e))? {
        ddl.create.push_str(&format!("{};\n",row.get::<_,String>(0)));
    }
    Ok(ddl)
}
