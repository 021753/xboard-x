//! 单表与整库转储、进度上报和临时文件提交。

use crate::database::connection::{
    build_mysql_import_conn, engine_key, get_pool, is_extra, is_sqlite, resolve_cfg,
};
use crate::database::drivers::mongodb::{mongo_client, mongo_db_name};
use crate::database::drivers::mysql::{escape_ident, escape_sql_literal, value_to_sql_literal};
use crate::database::drivers::oracle::ora_connect;
use crate::database::drivers::postgres::{pg_client, pg_err};
use crate::database::drivers::sqlite::sqlite_dump_sync;
use crate::database::drivers::sqlserver::mssql_client;
use crate::database::drivers::{
    list_columns_sync, list_schema_sync, quote_col_ident, sql_ident_mssql, sql_ident_oracle,
    sql_ident_pg, table_ddl,
};
use crate::database::task::{block_on, run_db_with_timeout, EXECUTE_TASK_TIMEOUT};
use crate::database::types::{DatabaseConfig, DumpProgressEvent, DumpSqlFileResult};
use mysql::prelude::Queryable;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::LazyLock;
use std::time::Duration;

fn mysql_data_projection(
    conn: &mut impl Queryable,
    db: &str,
    table: &str,
) -> Result<String, String> {
    // Generated columns cannot be supplied by INSERT, invisible stored fields must be explicit.
    let names: Vec<String> = conn.exec(
        "SELECT COLUMN_NAME FROM information_schema.COLUMNS WHERE TABLE_SCHEMA=? AND TABLE_NAME=?
         AND EXTRA NOT LIKE '%VIRTUAL GENERATED%' AND EXTRA NOT LIKE '%STORED GENERATED%' ORDER BY ORDINAL_POSITION",
        (db,table)).map_err(|e| e.to_string())?;
    if names.is_empty() {
        return Err(format!("无法获取 {table} 可写字段"));
    }
    Ok(names
        .iter()
        .map(|n| escape_ident(n))
        .collect::<Vec<_>>()
        .join(", "))
}

fn dump_database_sql_sync(cfg: DatabaseConfig, mode: String) -> Result<String, String> {
    let db = cfg
        .database
        .as_ref()
        .filter(|d| !d.is_empty())
        .ok_or_else(|| "请先选择数据库".to_string())?;
    let include_data = mode == "full";
    let pool = get_pool(&cfg)?;
    let mut conn = pool
        .get_conn()
        .map_err(|e| format!("连接 MySQL 失败: {e}"))?;

    let schema_sql = format!(
        "SELECT DEFAULT_CHARACTER_SET_NAME, DEFAULT_COLLATION_NAME FROM information_schema.SCHEMATA WHERE SCHEMA_NAME = '{}'",
        escape_sql_literal(db)
    );
    let schema_info: Option<(String, String)> = conn
        .query_first(schema_sql)
        .map_err(|e| format!("获取数据库信息失败: {e}"))?;

    let mut out = String::new();
    out.push_str("-- x-board SQL Dump\n");
    out.push_str(&format!("-- Database: {db}\n\n"));
    out.push_str("SET NAMES utf8mb4;\n");
    out.push_str("SET FOREIGN_KEY_CHECKS = 0;\n\n");

    let db_esc = escape_ident(db);
    if let Some((charset, collation)) = schema_info {
        out.push_str(&format!(
            "CREATE DATABASE IF NOT EXISTS {db_esc} DEFAULT CHARACTER SET {charset} DEFAULT COLLATE {collation};\n"
        ));
    } else {
        out.push_str(&format!("CREATE DATABASE IF NOT EXISTS {db_esc};\n"));
    }
    out.push_str(&format!("USE {db_esc};\n\n"));

    let tables_sql = format!(
        "SELECT TABLE_NAME FROM information_schema.TABLES WHERE TABLE_SCHEMA = '{}' AND TABLE_TYPE = 'BASE TABLE' ORDER BY TABLE_NAME",
        escape_sql_literal(db)
    );
    let tables: Vec<String> = conn
        .query(tables_sql)
        .map_err(|e| format!("获取表列表失败: {e}"))?;

    for table in tables {
        let table_esc = escape_ident(&table);
        let show_sql = format!("SHOW CREATE TABLE {db_esc}.{table_esc}");
        let ddl_row: Option<(String, String)> = conn
            .query_first(show_sql)
            .map_err(|e| format!("获取表 {table} DDL 失败: {e}"))?;
        if let Some((_, ddl)) = ddl_row {
            out.push_str(&format!(
                "\n-- ----------------------------\n-- Table structure for {table_esc}\n-- ----------------------------\n"
            ));
            out.push_str(&format!("DROP TABLE IF EXISTS {table_esc};\n"));
            out.push_str(&ddl);
            if !ddl.ends_with(';') {
                out.push(';');
            }
            out.push('\n');
        }

        if include_data {
            let projection = mysql_data_projection(&mut conn, &db, &table)?;
            let select_sql = format!("SELECT {projection} FROM {db_esc}.{table_esc}");
            let mut result = conn
                .query_iter(select_sql)
                .map_err(|e| format!("读取表 {table} 数据失败: {e}"))?;
            let cols: Vec<String> = result
                .columns()
                .as_ref()
                .iter()
                .map(|c| c.name_str().to_string())
                .collect();
            let col_list = cols
                .iter()
                .map(|c| escape_ident(c))
                .collect::<Vec<_>>()
                .join(", ");
            let mut wrote_header = false;
            while let Some(item) = result.next() {
                let row = item.map_err(|e| format!("读取表 {table} 行数据失败: {e}"))?;
                if !wrote_header {
                    out.push_str(&format!("\n-- Data for table {table_esc}\n"));
                    wrote_header = true;
                }
                let vals: Vec<String> =
                    row.unwrap().into_iter().map(value_to_sql_literal).collect();
                out.push_str(&format!(
                    "INSERT INTO {table_esc} ({col_list}) VALUES ({});\n",
                    vals.join(", ")
                ));
            }
        }
    }

    out.push_str("\nSET FOREIGN_KEY_CHECKS = 1;\n");
    Ok(out)
}

struct DumpCancelHandle {
    flag: std::sync::Arc<std::sync::atomic::AtomicBool>,
    mysql_conn_id: std::sync::Arc<std::sync::atomic::AtomicU32>,
    cfg: DatabaseConfig,
}

static DUMP_CANCEL_FLAGS: LazyLock<Mutex<HashMap<String, DumpCancelHandle>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub(super) fn cancel_dump_database_sql(job_id: String) -> Result<(), String> {
    let kill_info = {
        let map = DUMP_CANCEL_FLAGS.lock();
        map.get(&job_id).map(|h| {
            h.flag.store(true, std::sync::atomic::Ordering::Relaxed);
            (
                h.cfg.clone(),
                h.mysql_conn_id.load(std::sync::atomic::Ordering::Relaxed),
            )
        })
    };
    // 异步发送 KILL QUERY 中断正在读取的大表结果集，避免 QueryResult::drop 耗尽剩余行导致卡住
    if let Some((cfg, conn_id)) = kill_info {
        if conn_id > 0 && !is_sqlite(&cfg) && !is_extra(&cfg) {
            std::thread::spawn(move || {
                if let Ok(mut killer) = build_mysql_import_conn(&cfg, false) {
                    let _ = killer.query_drop(format!("KILL QUERY {conn_id}"));
                }
            });
        }
    }
    Ok(())
}

fn dump_mysql_to_file_sync(
    app: &tauri::AppHandle,
    cfg: DatabaseConfig,
    mode: String,
    path: String,
    job_id: String,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    conn_id_slot: std::sync::Arc<std::sync::atomic::AtomicU32>,
    only: Option<String>,
) -> Result<DumpSqlFileResult, String> {
    use std::io::{BufWriter, Write};
    use std::sync::atomic::Ordering;
    use std::time::Instant;
    use tauri::Emitter;

    let started = Instant::now();
    let db = cfg
        .database
        .as_ref()
        .filter(|d| !d.is_empty())
        .ok_or_else(|| "请先选择数据库".to_string())?
        .clone();
    let include_data = mode == "full";

    let mut pending_logs: Vec<String> = vec![format!(
        "[DTF] 0> 连接数据库 {db}（{}）",
        if include_data {
            "结构和数据"
        } else {
            "仅结构"
        }
    )];
    let emit_progress = |logs: &mut Vec<String>,
                         table: &str,
                         idx: usize,
                         total_tables: usize,
                         rows: u64,
                         bytes: u64,
                         errors: u64,
                         done: bool,
                         cancelled: bool| {
        let batch = std::mem::take(logs);
        let _ = app.emit(
            "db:dump-progress",
            DumpProgressEvent {
                job_id: job_id.clone(),
                table: table.to_string(),
                table_index: idx,
                total_tables,
                rows,
                bytes,
                errors,
                elapsed_ms: started.elapsed().as_millis() as u64,
                logs: batch,
                done,
                cancelled,
            },
        );
    };

    emit_progress(&mut pending_logs, "", 0, 0, 0, 0, 0, false, false);

    let mut conn = build_mysql_import_conn(&cfg, false)?;
    conn_id_slot.store(conn.connection_id(), Ordering::Relaxed);
    let file = std::fs::File::create(&path).map_err(|e| format!("创建转储文件失败: {e}"))?;
    let mut writer = BufWriter::with_capacity(256 * 1024, file);
    let mut total_bytes: u64 = 0;
    let mut total_rows: u64 = 0;
    let errors: u64 = 0;
    let mut cancelled = false;

    let write_str =
        |w: &mut BufWriter<std::fs::File>, bytes: &mut u64, s: &str| -> Result<(), String> {
            w.write_all(s.as_bytes())
                .map_err(|e| format!("写入转储文件失败: {e}"))?;
            *bytes += s.len() as u64;
            Ok(())
        };

    let schema_sql = format!(
        "SELECT DEFAULT_CHARACTER_SET_NAME, DEFAULT_COLLATION_NAME FROM information_schema.SCHEMATA WHERE SCHEMA_NAME = '{}'",
        escape_sql_literal(&db)
    );
    let schema_info: Option<(String, String)> = conn
        .query_first(schema_sql)
        .map_err(|e| format!("获取数据库信息失败: {e}"))?;

    let db_esc = escape_ident(&db);
    write_str(&mut writer, &mut total_bytes, "-- x-board SQL Dump\n")?;
    write_str(
        &mut writer,
        &mut total_bytes,
        &format!("-- Database: {db}\n\n"),
    )?;
    write_str(
        &mut writer,
        &mut total_bytes,
        "SET NAMES utf8mb4;\nSET FOREIGN_KEY_CHECKS = 0;\n\n",
    )?;
    if let Some((charset, collation)) = schema_info {
        write_str(
            &mut writer,
            &mut total_bytes,
            &format!(
                "CREATE DATABASE IF NOT EXISTS {db_esc} DEFAULT CHARACTER SET {charset} DEFAULT COLLATE {collation};\n"
            ),
        )?;
    } else {
        write_str(
            &mut writer,
            &mut total_bytes,
            &format!("CREATE DATABASE IF NOT EXISTS {db_esc};\n"),
        )?;
    }
    write_str(&mut writer, &mut total_bytes, &format!("USE {db_esc};\n\n"))?;

    let tables_sql = format!(
        "SELECT TABLE_NAME FROM information_schema.TABLES WHERE TABLE_SCHEMA = '{}' AND TABLE_TYPE = 'BASE TABLE' ORDER BY TABLE_NAME",
        escape_sql_literal(&db)
    );
    let tables: Vec<String> = conn
        .query(tables_sql)
        .map_err(|e| format!("获取表列表失败: {e}"))?;
    let tables = if let Some(table) = only {
        if !tables.contains(&table) {
            return Err("表不存在".into());
        }
        vec![table]
    } else {
        tables
    };
    let total_tables = tables.len();
    pending_logs.push(format!("[DTF] 0> 共发现 {total_tables} 张数据表"));
    emit_progress(
        &mut pending_logs,
        "",
        0,
        total_tables,
        total_rows,
        total_bytes,
        errors,
        false,
        false,
    );
    let mut last_emit = Instant::now();

    const BATCH_ROWS: usize = 200;
    const BATCH_BYTES: usize = 256 * 1024;
    let mut processed_tables = 0usize;

    for (idx, table) in tables.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            cancelled = true;
            pending_logs.push("[DTF] 用户已停止转储".into());
            break;
        }
        let seq = idx + 1;
        let table_esc = escape_ident(table);
        pending_logs.push(format!("[DTF] {seq}> {table}: 获取表结构"));
        if last_emit.elapsed() >= Duration::from_millis(160) || idx == 0 {
            emit_progress(
                &mut pending_logs,
                table,
                seq,
                total_tables,
                total_rows,
                total_bytes,
                errors,
                false,
                false,
            );
            last_emit = Instant::now();
        }

        let show_sql = format!("SHOW CREATE TABLE {db_esc}.{table_esc}");
        let ddl_row: Option<(String, String)> = conn
            .query_first(show_sql)
            .map_err(|e| format!("获取表 {table} DDL 失败: {e}"))?;
        let (_, ddl) = ddl_row.ok_or_else(|| format!("未获取到 {table} 的表结构"))?;
        {
            write_str(
                &mut writer,
                &mut total_bytes,
                &format!(
                    "\n-- ----------------------------\n-- Table structure for {table_esc}\n-- ----------------------------\nDROP TABLE IF EXISTS {table_esc};\n{ddl}"
                ),
            )?;
            if !ddl.ends_with(';') {
                write_str(&mut writer, &mut total_bytes, ";")?;
            }
            write_str(&mut writer, &mut total_bytes, "\n")?;
        }

        if include_data {
            let projection = mysql_data_projection(&mut conn, &db, &table)?;
            let select_sql = format!("SELECT {projection} FROM {db_esc}.{table_esc}");
            let mut result = conn
                .query_iter(select_sql)
                .map_err(|e| format!("读取表 {table} 数据失败: {e}"))?;
            let cols: Vec<String> = result
                .columns()
                .as_ref()
                .iter()
                .map(|c| c.name_str().to_string())
                .collect();
            let col_list = cols
                .iter()
                .map(|c| escape_ident(c))
                .collect::<Vec<_>>()
                .join(", ");
            let insert_prefix = format!("INSERT INTO {table_esc} ({col_list}) VALUES\n");
            let mut wrote_header = false;
            let mut batch_buf = String::new();
            let mut batch_count = 0usize;
            let mut table_rows: u64 = 0;

            while let Some(item) = result.next() {
                if cancel.load(Ordering::Relaxed) {
                    cancelled = true;
                    pending_logs.push("[DTF] 用户已停止转储".into());
                    break;
                }
                let row = match item {
                    Ok(r) => r,
                    Err(e) => {
                        if cancel.load(Ordering::Relaxed) {
                            cancelled = true;
                            pending_logs.push("[DTF] 用户已停止转储".into());
                            break;
                        }
                        return Err(format!("读取表 {table} 行数据失败: {e}"));
                    }
                };
                if !wrote_header {
                    write_str(
                        &mut writer,
                        &mut total_bytes,
                        &format!("\n-- Data for table {table_esc}\n"),
                    )?;
                    wrote_header = true;
                }
                let vals: Vec<String> =
                    row.unwrap().into_iter().map(value_to_sql_literal).collect();
                if batch_count == 0 {
                    batch_buf.push_str(&insert_prefix);
                } else {
                    batch_buf.push_str(",\n");
                }
                batch_buf.push('(');
                batch_buf.push_str(&vals.join(", "));
                batch_buf.push(')');
                batch_count += 1;
                table_rows += 1;
                total_rows += 1;

                if batch_count >= BATCH_ROWS || batch_buf.len() >= BATCH_BYTES {
                    batch_buf.push_str(";\n");
                    write_str(&mut writer, &mut total_bytes, &batch_buf)?;
                    batch_buf.clear();
                    batch_count = 0;
                    if cancel.load(Ordering::Relaxed) {
                        cancelled = true;
                        pending_logs.push("[DTF] 用户已停止转储".into());
                        break;
                    }
                    if last_emit.elapsed() >= Duration::from_millis(180) {
                        emit_progress(
                            &mut pending_logs,
                            table,
                            seq,
                            total_tables,
                            total_rows,
                            total_bytes,
                            errors,
                            false,
                            false,
                        );
                        last_emit = Instant::now();
                    }
                }
            }
            if batch_count > 0 {
                batch_buf.push_str(";\n");
                write_str(&mut writer, &mut total_bytes, &batch_buf)?;
                batch_buf.clear();
            }
            if cancelled {
                break;
            }
            if table_rows > 0 {
                pending_logs.push(format!("[DTF] {seq}> {table}: 已传输 {table_rows} 行"));
            }
        }
        processed_tables = seq;
        if last_emit.elapsed() >= Duration::from_millis(180) {
            emit_progress(
                &mut pending_logs,
                table,
                seq,
                total_tables,
                total_rows,
                total_bytes,
                errors,
                false,
                false,
            );
            last_emit = Instant::now();
        }
    }

    write_str(
        &mut writer,
        &mut total_bytes,
        "\nSET FOREIGN_KEY_CHECKS = 1;\n",
    )?;
    writer
        .flush()
        .map_err(|e| format!("刷新转储文件失败: {e}"))?;
    if !cancelled {
        pending_logs.push(format!(
            "[DTF] 转储完成：共 {processed_tables} 张表，{total_rows} 行"
        ));
    }
    emit_progress(
        &mut pending_logs,
        "",
        processed_tables,
        total_tables,
        total_rows,
        total_bytes,
        errors,
        true,
        cancelled,
    );

    Ok(DumpSqlFileResult {
        path,
        tables: processed_tables,
        rows: total_rows,
        bytes: total_bytes,
        errors,
        elapsed_ms: started.elapsed().as_millis() as u64,
        cancelled,
    })
}

pub(super) async fn dump_database_sql_to_file(
    app: tauri::AppHandle,
    cfg: DatabaseConfig,
    mode: String,
    path: String,
    job_id: String,
    table: Option<String>,
) -> Result<DumpSqlFileResult, String> {
    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let conn_id_slot = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    DUMP_CANCEL_FLAGS.lock().insert(
        job_id.clone(),
        DumpCancelHandle {
            flag: cancel.clone(),
            mysql_conn_id: conn_id_slot.clone(),
            cfg: cfg.clone(),
        },
    );
    let job_key = job_id.clone();

    let res = tauri::async_runtime::spawn_blocking(move || {
        use std::time::Instant;
        let started = Instant::now();
        use std::io::Write;
        let tmp = format!("{path}.{}.part", uuid::Uuid::new_v4());
        let result = (|| -> Result<DumpSqlFileResult, String> {
            if !is_sqlite(&cfg) && !is_extra(&cfg) {
                return dump_mysql_to_file_sync(
                    &app,
                    cfg,
                    mode,
                    tmp.clone(),
                    job_id.clone(),
                    cancel.clone(),
                    conn_id_slot,
                    table,
                );
            }
            let mut file =
                std::io::BufWriter::new(std::fs::File::create(&tmp).map_err(|e| e.to_string())?);
            let (tables, rows) = if is_sqlite(&cfg) {
                super::drivers::sqlite::sqlite_dump_to(
                    &cfg,
                    &mode,
                    table.as_deref(),
                    &mut file,
                    &cancel,
                )?
            } else {
                dump_to(&cfg, &mode, table.as_deref(), &mut file, &cancel)?
            };
            file.flush().map_err(|e| e.to_string())?;
            let bytes = file.get_ref().metadata().map_err(|e| e.to_string())?.len();
            Ok(DumpSqlFileResult {
                path: tmp.clone(),
                tables,
                rows,
                bytes,
                errors: 0,
                elapsed_ms: started.elapsed().as_millis() as u64,
                cancelled: false,
            })
        })();
        let result = result.and_then(|mut r| {
            r.path = path.clone();
            r.cancelled |= cancel.load(std::sync::atomic::Ordering::Relaxed);
            if !r.cancelled {
                std::fs::rename(&tmp, &path).map_err(|e| format!("保存转储失败: {e}"))?;
            }
            Ok(r)
        });
        if result.as_ref().map_or(true, |r| r.cancelled) {
            let _ = std::fs::remove_file(tmp);
        }
        result
    })
    .await
    .map_err(|e| format!("转储任务失败: {e}"))?;

    DUMP_CANCEL_FLAGS.lock().remove(&job_key);
    res
}

pub(super) async fn dump_database_sql(cfg: DatabaseConfig, mode: String) -> Result<String, String> {
    run_db_with_timeout(EXECUTE_TASK_TIMEOUT, move || {
        if is_sqlite(&cfg) {
            sqlite_dump_sync(&cfg, &mode, None).map(|r| r.0)
        } else if is_extra(&cfg) {
            dump_sync(&cfg, &mode)
        } else {
            dump_database_sql_sync(cfg, mode)
        }
    })
    .await
}

fn dump_sync(cfg: &DatabaseConfig, mode: &str) -> Result<String, String> {
    let mut buf = Vec::new();
    dump_to(
        cfg,
        mode,
        None,
        &mut buf,
        &std::sync::atomic::AtomicBool::new(false),
    )?;
    String::from_utf8(buf).map_err(|e| e.to_string())
}

fn dump_to(
    cfg: &DatabaseConfig,
    mode: &str,
    only: Option<&str>,
    out: &mut dyn std::io::Write,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<(usize, u64), String> {
    use futures_util::TryStreamExt;
    use postgres::fallible_iterator::FallibleIterator;
    let cfg = resolve_cfg(cfg)?;
    let eng = engine_key(&cfg);
    let tables = if let Some(name) = only {
        vec![name.to_owned()]
    } else {
        list_schema_sync(&cfg)?.tables
    };
    let mut count = 0;
    let check = || {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            Err("已取消导出".to_string())
        } else {
            Ok(())
        }
    };
    let mut deferred = Vec::new();
    for table in &tables {
        check()?;
        if eng == "mongodb" {
            block_on(async {
                let client = mongo_client(&cfg).await?;
                let coll = client
                    .database(&mongo_db_name(&cfg))
                    .collection::<mongodb::bson::Document>(table);
                let name = serde_json::to_string(table).map_err(|e| e.to_string())?;
                writeln!(out, "db.createCollection({name});").map_err(|e| e.to_string())?;
                if mode == "full" {
                    let mut cursor = coll
                        .find(mongodb::bson::doc! {})
                        .await
                        .map_err(|e| e.to_string())?;
                    while let Some(doc) = cursor.try_next().await.map_err(|e| e.to_string())? {
                        check()?;
                        let json = mongodb::bson::Bson::Document(doc).into_canonical_extjson();
                        writeln!(
                            out,
                            "db.getCollection({name}).insertOne(EJSON.deserialize({json}));"
                        )
                        .map_err(|e| e.to_string())?;
                        count += 1;
                    }
                }
                Ok(())
            })?;
            continue;
        }
        let ddl = table_ddl(&cfg, table)?;
        let mut cols = list_columns_sync(&cfg, table)?;
        cols.retain(|c| !ddl.generated.contains(&c.name));
        if cols.is_empty() {
            return Err(format!("无法加载 {table} 的字段"));
        }
        writeln!(out, "{}", ddl.create).map_err(|e| e.to_string())?;
        deferred.push(ddl.after);
        if mode != "full" {
            continue;
        }
        let ident = match eng.as_str() {
            "sqlserver" => sql_ident_mssql(table),
            "oracle" => sql_ident_oracle(table),
            _ => sql_ident_pg(table),
        };
        let fields: Vec<_> = cols
            .iter()
            .map(|c| quote_col_ident(&eng, &c.name))
            .collect();
        let names = fields.join(", ");
        if eng == "sqlserver" && ddl.identity {
            writeln!(out, "SET IDENTITY_INSERT {ident} ON;").map_err(|e| e.to_string())?;
        }
        let override_id = if eng == "postgres" && ddl.identity {
            " OVERRIDING SYSTEM VALUE"
        } else {
            ""
        };
        let mut emit = |values: Vec<SqlDumpVal>| -> Result<(), String> {
            check()?;
            if let Some(i) = values
                .iter()
                .position(|v| matches!(v, SqlDumpVal::Unsupported))
            {
                return Err(format!(
                    "无法无损导出 {table}.{}，请使用数据库原生备份工具",
                    fields[i]
                ));
            }
            let data = values
                .iter()
                .map(|v| format_dump_val(&eng, v))
                .collect::<Vec<_>>()
                .join(", ");
            writeln!(
                out,
                "INSERT INTO {ident} ({names}){override_id} VALUES ({data});"
            )
            .map_err(|e| e.to_string())?;
            count += 1;
            Ok(())
        };
        match eng.as_str() {
            "postgres" => {
                let mut client = pg_client(&cfg, None)?;
                let select = fields
                    .iter()
                    .map(|c| format!("{c}::text"))
                    .collect::<Vec<_>>()
                    .join(", ");
                let sql = format!("SELECT {select} FROM {ident}");
                let mut rows = client
                    .query_raw(&sql, std::iter::empty::<&str>())
                    .map_err(|e| pg_err("导出失败", e))?;
                while let Some(row) = rows.next().map_err(|e| pg_err("读取失败", e))? {
                    emit(
                        (0..fields.len())
                            .map(|i| {
                                row.get::<_, Option<String>>(i)
                                    .map(SqlDumpVal::Text)
                                    .unwrap_or(SqlDumpVal::Null)
                            })
                            .collect(),
                    )?;
                }
            }
            "oracle" => {
                let conn = ora_connect(&cfg)?;
                let sql = format!("SELECT {names} FROM {ident}");
                for row in conn.query(&sql, &[]).map_err(|e| e.to_string())? {
                    let row = row.map_err(|e| e.to_string())?;
                    emit((0..fields.len()).map(|i| ora_dump_val(&row, i)).collect())?;
                }
            }
            "sqlserver" => block_on(async {
                let mut client = mssql_client(&cfg).await?;
                let sql = format!("SELECT {names} FROM {ident}");
                let mut rows = client
                    .query(sql, &[])
                    .await
                    .map_err(|e| e.to_string())?
                    .into_row_stream();
                while let Some(row) = rows.try_next().await.map_err(|e| e.to_string())? {
                    emit((0..fields.len()).map(|i| mssql_dump_val(&row, i)).collect())?;
                }
                Ok(())
            })?,
            _ => return Err("不支持该数据库导出".into()),
        }
        if eng == "sqlserver" && ddl.identity {
            writeln!(out, "SET IDENTITY_INSERT {ident} OFF;").map_err(|e| e.to_string())?;
        }
    }
    for sql in deferred {
        check()?;
        out.write_all(sql.as_bytes()).map_err(|e| e.to_string())?;
    }
    Ok((tables.len(), count))
}

enum SqlDumpVal {
    Unsupported,
    Null,
    Num(String),
    Bool(bool),
    Text(String),
    Bytes(Vec<u8>),
}

fn format_dump_val(engine: &str, val: &SqlDumpVal) -> String {
    match val {
        SqlDumpVal::Unsupported => unreachable!(),
        SqlDumpVal::Null => "NULL".into(),
        SqlDumpVal::Num(n) => n.clone(),
        SqlDumpVal::Bool(b) => match engine {
            "sqlserver" | "oracle" => if *b { "1" } else { "0" }.into(),
            _ => if *b { "TRUE" } else { "FALSE" }.into(),
        },
        SqlDumpVal::Text(s) => format!("'{}'", s.replace('\'', "''")),
        SqlDumpVal::Bytes(b) => {
            let mut hex = String::with_capacity(b.len() * 2);
            for byte in b {
                use std::fmt::Write;
                let _ = write!(&mut hex, "{byte:02X}");
            }
            match engine {
                "sqlserver" => format!("0x{hex}"),
                "oracle" => format!("HEXTORAW('{hex}')"),
                _ => format!("E'\\\\x{hex}'"),
            }
        }
    }
}

fn ora_dump_val(row: &oracle::Row, idx: usize) -> SqlDumpVal {
    if let Ok(v) = row.get::<usize, Option<String>>(idx) {
        return v.map(SqlDumpVal::Text).unwrap_or(SqlDumpVal::Null);
    }
    if let Ok(v) = row.get::<usize, Option<Vec<u8>>>(idx) {
        return v.map(SqlDumpVal::Bytes).unwrap_or(SqlDumpVal::Null);
    }
    SqlDumpVal::Unsupported
}

fn mssql_dump_val(row: &tiberius::Row, idx: usize) -> SqlDumpVal {
    if let Ok(v) = row.try_get::<bool, usize>(idx) {
        return v.map(SqlDumpVal::Bool).unwrap_or(SqlDumpVal::Null);
    }
    if let Ok(v) = row.try_get::<i64, usize>(idx) {
        return v
            .map(|n| SqlDumpVal::Num(n.to_string()))
            .unwrap_or(SqlDumpVal::Null);
    }
    if let Ok(v) = row.try_get::<i32, usize>(idx) {
        return v
            .map(|n| SqlDumpVal::Num(n.to_string()))
            .unwrap_or(SqlDumpVal::Null);
    }
    if let Ok(v) = row.try_get::<i16, usize>(idx) {
        return v
            .map(|n| SqlDumpVal::Num(n.to_string()))
            .unwrap_or(SqlDumpVal::Null);
    }
    if let Ok(v) = row.try_get::<u8, usize>(idx) {
        return v
            .map(|n| SqlDumpVal::Num(n.to_string()))
            .unwrap_or(SqlDumpVal::Null);
    }
    if let Ok(v) = row.try_get::<f64, usize>(idx) {
        return v
            .map(|n| {
                if n.is_finite() {
                    SqlDumpVal::Num(n.to_string())
                } else {
                    SqlDumpVal::Null
                }
            })
            .unwrap_or(SqlDumpVal::Null);
    }
    if let Ok(v) = row.try_get::<f32, usize>(idx) {
        return v
            .map(|n| {
                if n.is_finite() {
                    SqlDumpVal::Num(n.to_string())
                } else {
                    SqlDumpVal::Null
                }
            })
            .unwrap_or(SqlDumpVal::Null);
    }
    if let Ok(v) = row.try_get::<&str, usize>(idx) {
        return v
            .map(|s| SqlDumpVal::Text(s.to_string()))
            .unwrap_or(SqlDumpVal::Null);
    }
    if let Ok(v) = row.try_get::<&[u8], usize>(idx) {
        return v
            .map(|b| SqlDumpVal::Bytes(b.to_vec()))
            .unwrap_or(SqlDumpVal::Null);
    }
    SqlDumpVal::Unsupported
}
