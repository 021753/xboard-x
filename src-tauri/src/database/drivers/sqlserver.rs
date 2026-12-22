//! SQL Server 驱动。

use crate::database::connection::{db_name, host, DRIVER_CONNECT_TIMEOUT};
use crate::database::drivers::split_schema_table;
use crate::database::task::is_query_statement;
use crate::database::types::{
    empty_schema, exec_result, nullable_result, ColumnInfo, DatabaseConfig, SchemaObjects,
    SqlResult, MAX_QUERY_ROWS,
};

fn mssql_config(cfg: &DatabaseConfig) -> Result<tiberius::Config, String> {
    let target_host = host(cfg);
    let mut config = tiberius::Config::new();
    config.host(&target_host);
    config.port(cfg.port);
    config.authentication(tiberius::AuthMethod::sql_server(
        cfg.username.trim(),
        &cfg.password,
    ));
    let allow_self_signed = matches!(target_host, "127.0.0.1" | "localhost" | "::1")
        || std::env::var("XB_DB_TRUST_CERT").ok().as_deref() == Some("1");
    if allow_self_signed {
        config.trust_cert();
    }
    config.encryption(tiberius::EncryptionLevel::Required);
    if let Some(db) = db_name(cfg) {
        config.database(db);
    }
    Ok(config)
}

pub(in crate::database) async fn mssql_client(
    cfg: &DatabaseConfig,
) -> Result<tiberius::Client<tokio_util::compat::Compat<tokio::net::TcpStream>>, String> {
    use tokio_util::compat::TokioAsyncWriteCompatExt;
    let config = mssql_config(cfg)?;
    let addr = format!("{}:{}", host(cfg), cfg.port);
    let tcp = tokio::time::timeout(
        DRIVER_CONNECT_TIMEOUT,
        tokio::net::TcpStream::connect(&addr),
    )
    .await
    .map_err(|_| format!("连接 SQL Server 超时: {addr}"))?
    .map_err(|e| format!("连接 SQL Server 失败: {e}"))?;
    tcp.set_nodelay(true)
        .map_err(|e| format!("连接 SQL Server 失败: {e}"))?;
    tokio::time::timeout(
        DRIVER_CONNECT_TIMEOUT,
        tiberius::Client::connect(config, tcp.compat_write()),
    )
    .await
    .map_err(|_| format!("登录 SQL Server 握手超时: {addr}"))?
    .map_err(|e| format!("登录 SQL Server 失败: {e}"))
}

fn mssql_cell(row: &tiberius::Row, i: usize) -> String {
    nullable_mssql_cell(row, i).unwrap_or_default()
}
fn nullable_mssql_cell(row: &tiberius::Row, i: usize) -> Option<String> {
    if let Ok(v) = row.try_get::<&str, usize>(i) {
        return v.map(str::to_owned);
    }
    if let Ok(v) = row.try_get::<i64, usize>(i) {
        return v.map(|n| n.to_string());
    }
    if let Ok(v) = row.try_get::<i32, usize>(i) {
        return v.map(|n| n.to_string());
    }
    if let Ok(v) = row.try_get::<i16, usize>(i) {
        return v.map(|n| n.to_string());
    }
    if let Ok(v) = row.try_get::<u8, usize>(i) {
        return v.map(|n| n.to_string());
    }
    if let Ok(v) = row.try_get::<f64, usize>(i) {
        return v.map(|n| n.to_string());
    }
    if let Ok(v) = row.try_get::<f32, usize>(i) {
        return v.map(|n| n.to_string());
    }
    if let Ok(v) = row.try_get::<bool, usize>(i) {
        return v.map(|n| n.to_string());
    }
    if let Ok(v) = row.try_get::<&[u8], usize>(i) {
        return v.map(|b| String::from_utf8_lossy(b).into_owned());
    }
    use tiberius::ColumnData::{
        Date, DateTime, DateTime2, DateTimeOffset, Guid, Numeric, SmallDateTime, Time, Xml,
    };
    match row.cells().nth(i)?.1 {
        Guid(v) => v.map(|id| id.to_string()),
        Numeric(v) => v.map(|n| n.to_string()),
        Xml(None) | DateTime(None) | SmallDateTime(None) | Time(None) | Date(None)
        | DateTime2(None) | DateTimeOffset(None) => None,
        _ => Some("[unsupported]".into()),
    }
}

pub(super) async fn mssql_test(cfg: DatabaseConfig) -> Result<String, String> {
    let mut client = mssql_client(&cfg).await?;
    let stream = client
        .query("SELECT @@VERSION", &[])
        .await
        .map_err(|e| format!("测试 SQL Server 失败: {e}"))?;
    let rows = stream
        .into_first_result()
        .await
        .map_err(|e| format!("测试 SQL Server 失败: {e}"))?;
    let ver = rows
        .first()
        .map(|r| mssql_cell(r, 0))
        .unwrap_or_else(|| "SQL Server".into());
    Ok(format!(
        "连接成功，{}",
        ver.lines().next().unwrap_or("SQL Server")
    ))
}

pub(super) async fn mssql_version(cfg: DatabaseConfig) -> Result<Option<String>, String> {
    let mut client = mssql_client(&cfg).await?;
    let stream = client
        .query("SELECT @@VERSION", &[])
        .await
        .map_err(|e| e.to_string())?;
    let rows = stream
        .into_first_result()
        .await
        .map_err(|e| e.to_string())?;
    Ok(rows.first().map(|r| mssql_cell(r, 0)))
}

pub(super) async fn mssql_list_databases(cfg: DatabaseConfig) -> Result<Vec<String>, String> {
    let mut client = mssql_client(&cfg).await?;
    let stream = client
        .query("SELECT name FROM sys.databases ORDER BY name", &[])
        .await
        .map_err(|e| format!("获取 SQL Server 数据库失败: {e}"))?;
    let rows = stream
        .into_first_result()
        .await
        .map_err(|e| format!("获取 SQL Server 数据库失败: {e}"))?;
    Ok(rows
        .iter()
        .map(|r| mssql_cell(r, 0))
        .filter(|s| !s.is_empty())
        .collect())
}

pub(super) async fn mssql_schema(cfg: DatabaseConfig) -> Result<SchemaObjects, String> {
    let mut client = mssql_client(&cfg).await?;
    let stream = client
        .query(
            "SELECT TABLE_SCHEMA, TABLE_NAME, TABLE_TYPE FROM INFORMATION_SCHEMA.TABLES ORDER BY TABLE_NAME",
            &[],
        )
        .await
        .map_err(|e| format!("获取 SQL Server 表失败: {e}"))?;
    let rows = stream
        .into_first_result()
        .await
        .map_err(|e| format!("获取 SQL Server 表失败: {e}"))?;
    let mut tables = Vec::new();
    let mut views = Vec::new();
    for row in rows {
        let schema = mssql_cell(&row, 0);
        let name = mssql_cell(&row, 1);
        let kind = mssql_cell(&row, 2);
        let full = if schema.eq_ignore_ascii_case("dbo") {
            name.clone()
        } else {
            format!("{schema}.{name}")
        };
        if kind.to_ascii_uppercase().contains("VIEW") {
            views.push(full);
        } else {
            tables.push(full);
        }
    }
    Ok(empty_schema(tables, views))
}

pub(super) async fn mssql_columns(
    cfg: DatabaseConfig,
    table: String,
) -> Result<Vec<ColumnInfo>, String> {
    let (schema, name) = split_schema_table(&table, "dbo");
    let mut client = mssql_client(&cfg).await?;
    let sql = "SELECT c.COLUMN_NAME, c.DATA_TYPE, c.IS_NULLABLE, c.COLUMN_DEFAULT,
                      CASE WHEN pk.COLUMN_NAME IS NULL THEN '' ELSE 'PRI' END
               FROM INFORMATION_SCHEMA.COLUMNS c
               LEFT JOIN (
                 SELECT ku.TABLE_SCHEMA, ku.TABLE_NAME, ku.COLUMN_NAME
                 FROM INFORMATION_SCHEMA.TABLE_CONSTRAINTS tc
                 JOIN INFORMATION_SCHEMA.KEY_COLUMN_USAGE ku
                   ON tc.CONSTRAINT_NAME = ku.CONSTRAINT_NAME AND tc.TABLE_SCHEMA = ku.TABLE_SCHEMA
                 WHERE tc.CONSTRAINT_TYPE = 'PRIMARY KEY'
               ) pk ON c.TABLE_SCHEMA = pk.TABLE_SCHEMA AND c.TABLE_NAME = pk.TABLE_NAME AND c.COLUMN_NAME = pk.COLUMN_NAME
               WHERE c.TABLE_SCHEMA = @P1 AND c.TABLE_NAME = @P2
               ORDER BY c.ORDINAL_POSITION";
    let stream = client
        .query(sql, &[&schema, &name])
        .await
        .map_err(|e| format!("获取 SQL Server 列失败: {e}"))?;
    let rows = stream
        .into_first_result()
        .await
        .map_err(|e| format!("获取 SQL Server 列失败: {e}"))?;
    Ok(rows
        .iter()
        .map(|r| ColumnInfo {
            collation: None,
            name: mssql_cell(r, 0),
            col_type: mssql_cell(r, 1),
            nullable: mssql_cell(r, 2).eq_ignore_ascii_case("YES"),
            key: mssql_cell(r, 4),
            default: {
                let d = mssql_cell(r, 3);
                if d.is_empty() {
                    None
                } else {
                    Some(d)
                }
            },
            extra: None,
            comment: None,
        })
        .collect())
}

pub(super) async fn mssql_execute(cfg: DatabaseConfig, sql: String) -> Result<SqlResult, String> {
    let mut client = mssql_client(&cfg).await?;
    if is_query_statement(&sql) {
        let mut stream = client
            .query(sql, &[])
            .await
            .map_err(|e| format!("执行 SQL Server 失败: {e}"))?;
        use futures_util::TryStreamExt;
        let columns = stream
            .columns()
            .await
            .map_err(|e| e.to_string())?
            .unwrap_or_default()
            .iter()
            .map(|c| c.name().to_owned())
            .collect();
        let mut data = Vec::new();
        let mut truncated = false;
        while let Some(item) = stream.try_next().await.map_err(|e| e.to_string())? {
            let r = match item {
                tiberius::QueryItem::Metadata(meta) if meta.result_index() == 0 => continue,
                tiberius::QueryItem::Metadata(_) => break,
                tiberius::QueryItem::Row(row) => row,
            };
            if data.len() == MAX_QUERY_ROWS {
                truncated = true;
                break;
            }
            data.push(
                (0..r.columns().len())
                    .map(|i| nullable_mssql_cell(&r, i))
                    .collect(),
            );
        }
        Ok(nullable_result(columns, data, truncated))
    } else {
        let result = client
            .execute(sql, &[])
            .await
            .map_err(|e| format!("执行 SQL Server 失败: {e}"))?;
        Ok(exec_result(result.total()))
    }
}

pub(super) async fn table_ddl(
    cfg: &DatabaseConfig,
    table: &str,
) -> Result<super::TableDdl, String> {
    let mut client = mssql_client(cfg).await?;
    let (schema, name) = split_schema_table(table, "dbo");
    let ident = super::sql_ident_mssql(&format!("{schema}.{name}"));
    let mut ddl = super::TableDdl::default();
    let mut defs = Vec::new();
    let sql = r#"
    SELECT c.name, c.is_identity, c.is_computed, QUOTENAME(c.name)+' '+
      CASE WHEN c.is_computed=1 THEN 'AS '+cc.definition+CASE WHEN cc.is_persisted=1 THEN ' PERSISTED' ELSE '' END
      ELSE QUOTENAME(t.name)+CASE
        WHEN t.name IN ('varchar','nvarchar','char','nchar','binary','varbinary') THEN
          '('+CASE WHEN c.max_length=-1 THEN 'max' ELSE CONVERT(varchar(10),c.max_length/CASE WHEN t.name IN ('nvarchar','nchar') THEN 2 ELSE 1 END) END+')'
        WHEN t.name IN ('decimal','numeric') THEN '('+CONVERT(varchar(10),c.precision)+','+CONVERT(varchar(10),c.scale)+')'
        WHEN t.name IN ('datetime2','time','datetimeoffset') THEN '('+CONVERT(varchar(10),c.scale)+')'
        ELSE '' END
        +COALESCE(' COLLATE '+c.collation_name,'')
        +COALESCE(' IDENTITY('+CONVERT(varchar(50),ic.seed_value)+','+CONVERT(varchar(50),ic.increment_value)+')','')
        +CASE WHEN c.is_nullable=1 THEN ' NULL' ELSE ' NOT NULL' END
        +COALESCE(' CONSTRAINT '+QUOTENAME(dc.name)+' DEFAULT '+dc.definition,'') END,
        t.name
    FROM sys.columns c JOIN sys.types t ON c.user_type_id=t.user_type_id
    LEFT JOIN sys.default_constraints dc ON c.default_object_id=dc.object_id
    LEFT JOIN sys.identity_columns ic ON c.object_id=ic.object_id AND c.column_id=ic.column_id
    LEFT JOIN sys.computed_columns cc ON c.object_id=cc.object_id AND c.column_id=cc.column_id
    WHERE c.object_id=OBJECT_ID(@P1) ORDER BY c.column_id"#;
    let rows = client
        .query(sql, &[&ident])
        .await
        .map_err(|e| e.to_string())?
        .into_first_result()
        .await
        .map_err(|e| e.to_string())?;
    for row in rows {
        ddl.identity |= row.get::<bool, _>(1).unwrap_or(false);
        if row.get::<bool, _>(2).unwrap_or(false)
            || matches!(mssql_cell(&row, 4).as_str(), "timestamp" | "rowversion")
        {
            ddl.generated.push(mssql_cell(&row, 0));
        }
        defs.push(row.get::<&str, _>(3).ok_or("无法读取字段定义")?.to_owned());
    }
    if defs.is_empty() {
        return Err("未找到表结构".into());
    }
    let sql = r#"
    SELECT CASE WHEN i.is_primary_key=1 OR i.is_unique_constraint=1 THEN
      'CONSTRAINT '+QUOTENAME(i.name)+CASE WHEN i.is_primary_key=1 THEN ' PRIMARY KEY ' ELSE ' UNIQUE ' END+i.type_desc+' ('+k.cols+')'
      ELSE 'CREATE '+CASE WHEN i.is_unique=1 THEN 'UNIQUE ' ELSE '' END+i.type_desc+' INDEX '+QUOTENAME(i.name)+' ON '+@P1+
      ' ('+k.cols+')'+COALESCE(' INCLUDE ('+inc.cols+')','')+COALESCE(' WHERE '+i.filter_definition,'') END
    FROM sys.indexes i
    CROSS APPLY (SELECT STRING_AGG(CONVERT(nvarchar(max),QUOTENAME(COL_NAME(x.object_id,x.column_id))+CASE WHEN x.is_descending_key=1 THEN ' DESC' ELSE ' ASC' END),',') WITHIN GROUP (ORDER BY x.key_ordinal) cols FROM sys.index_columns x WHERE x.object_id=i.object_id AND x.index_id=i.index_id AND x.key_ordinal>0) k
    CROSS APPLY (SELECT STRING_AGG(CONVERT(nvarchar(max),QUOTENAME(COL_NAME(x.object_id,x.column_id))),',') cols FROM sys.index_columns x WHERE x.object_id=i.object_id AND x.index_id=i.index_id AND x.is_included_column=1) inc
    WHERE i.object_id=OBJECT_ID(@P1) AND i.type<>0 AND i.is_hypothetical=0
    UNION ALL SELECT 'CONSTRAINT '+QUOTENAME(name)+' CHECK '+definition FROM sys.check_constraints WHERE parent_object_id=OBJECT_ID(@P1)
    UNION ALL SELECT 'ALTER TABLE '+@P1+' ADD CONSTRAINT '+QUOTENAME(f.name)+' FOREIGN KEY ('+k.src+') REFERENCES '+
      QUOTENAME(OBJECT_SCHEMA_NAME(f.referenced_object_id))+'.'+QUOTENAME(OBJECT_NAME(f.referenced_object_id))+' ('+k.dst+') ON DELETE '+
      REPLACE(f.delete_referential_action_desc,'_',' ')+' ON UPDATE '+REPLACE(f.update_referential_action_desc,'_',' ')
    FROM sys.foreign_keys f CROSS APPLY (SELECT
      STRING_AGG(QUOTENAME(COL_NAME(x.parent_object_id,x.parent_column_id)),',') WITHIN GROUP (ORDER BY x.constraint_column_id) src,
      STRING_AGG(QUOTENAME(COL_NAME(x.referenced_object_id,x.referenced_column_id)),',') WITHIN GROUP (ORDER BY x.constraint_column_id) dst
      FROM sys.foreign_key_columns x WHERE x.constraint_object_id=f.object_id) k WHERE f.parent_object_id=OBJECT_ID(@P1)"#;
    let rows = client
        .query(sql, &[&ident])
        .await
        .map_err(|e| e.to_string())?
        .into_first_result()
        .await
        .map_err(|e| e.to_string())?;
    let mut indexes = String::new();
    for row in rows {
        let def = row
            .get::<&str, _>(0)
            .ok_or("无法完整读取索引，请使用原生备份工具")?;
        if def.starts_with("CONSTRAINT ") {
            defs.push(def.into());
        } else if def.starts_with("CREATE ") {
            indexes.push_str(&format!("{def};\n"));
        } else {
            ddl.after.push_str(&format!("{def};\n"));
        }
    }
    ddl.create = format!(
        "CREATE TABLE {ident} (\n  {}\n);\n{indexes}",
        defs.join(",\n  ")
    );
    Ok(ddl)
}
