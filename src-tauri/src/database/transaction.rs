//! 表格编辑的事务边界和影响行数校验。普通脚本不经过此路径。

use crate::database::connection::{engine_key, get_pool, is_extra, is_sqlite, resolve_cfg};
use crate::database::drivers::mongodb::{mongo_client, mongo_db_name, parse_json_doc};
use crate::database::drivers::oracle::ora_connect;
use crate::database::drivers::postgres::{pg_client, pg_err};
use crate::database::drivers::sqlite::{open_sqlite, sqlite_path};
use crate::database::drivers::sqlserver::mssql_client;
use crate::database::task::block_on;
use crate::database::types::DatabaseConfig;
use mysql::prelude::Queryable;

use parking_lot::Mutex;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::sync::LazyLock;

static PENDING_EDITS: LazyLock<Mutex<HashSet<u64>>> = LazyLock::new(Default::default);

// Hold the guard in the worker, even when its IPC caller stops waiting.
struct PendingEdit(u64);
impl PendingEdit {
    fn acquire(cfg: &DatabaseConfig, table: &str, edits: &[String]) -> Result<Self, String> {
        let mut key = std::collections::hash_map::DefaultHasher::new();
        (
            engine_key(cfg),
            &cfg.host,
            cfg.port,
            &cfg.service,
            &cfg.database,
            &cfg.username,
            crate::db_tunnel::fingerprint(cfg.ssh_tunnel.as_ref()),
            table,
            edits,
        )
            .hash(&mut key);
        let key = key.finish();
        if !PENDING_EDITS.lock().insert(key) {
            return Err("相同修改正在提交，请勿重复保存".into());
        }
        Ok(Self(key))
    }
}
impl Drop for PendingEdit {
    fn drop(&mut self) {
        PENDING_EDITS.lock().remove(&self.0);
    }
}

fn expect_one(rows: u64) -> Result<(), String> {
    if rows == 1 {
        Ok(())
    } else {
        Err(format!(
            "预期修改 1 行，实际影响 {rows} 行，已中止提交，请刷新核对"
        ))
    }
}

fn sqlite_edits(conn: &mut rusqlite::Connection, edits: &[String]) -> Result<(), String> {
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    for sql in edits {
        expect_one(tx.execute(sql, []).map_err(|e| e.to_string())? as u64)?;
    }
    tx.commit().map_err(|e| e.to_string())
}

// Grid edits have stricter semantics than arbitrary scripts. Never retry a timed out commit.
pub(super) async fn save_table_edits(
    cfg: DatabaseConfig,
    table: String,
    edits: Vec<String>,
) -> Result<(), String> {
    let pending = PendingEdit::acquire(&cfg, &table, &edits)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _pending = pending;
        if edits.is_empty() || table.is_empty() { return Err("没有可提交的数据".into()); }
        if is_extra(&cfg) {
            return save_edits(&cfg, &table, &edits);
        }
        if is_sqlite(&cfg) {
            return sqlite_edits(&mut open_sqlite(&sqlite_path(&cfg)?)?, &edits);
        }
        let mut conn = get_pool(&cfg)?.get_conn().map_err(|e| e.to_string())?;
        let engine: Option<String> = conn.exec_first(
            "SELECT ENGINE FROM information_schema.TABLES WHERE TABLE_SCHEMA = DATABASE() AND TABLE_NAME = ?",
            (table,),
        ).map_err(|e| e.to_string())?;
        if !engine.is_some_and(|e| e.eq_ignore_ascii_case("innodb")) {
            return Err("仅支持对 InnoDB 表进行事务编辑".into());
        }
        let mut tx = conn.start_transaction(mysql::TxOpts::default()).map_err(|e| e.to_string())?;
        for sql in edits {
            tx.exec_drop(sql, ()).map_err(|e| e.to_string())?;
            expect_one(tx.affected_rows())?;
        }
        tx.commit().map_err(|e| format!("提交状态未知，请先刷新核对：{e}"))
    }).await.map_err(|e| e.to_string())?
}

fn save_edits(cfg: &DatabaseConfig, table: &str, edits: &[String]) -> Result<(), String> {
    let cfg = resolve_cfg(cfg)?;
    let err = |e: &dyn std::fmt::Display| e.to_string();
    match engine_key(&cfg).as_str() {
        "postgres" => {
            let mut client = pg_client(&cfg, None)?;
            let mut tx = client.transaction().map_err(|e| err(&e))?;
            for sql in edits {
                expect_one(
                    tx.execute(sql.as_str(), &[])
                        .map_err(|e| pg_err("保存失败", e))?,
                )?;
            }
            tx.commit()
                .map_err(|e| format!("提交状态未知，请先刷新核对：{e}"))
        }
        "oracle" => {
            let conn = ora_connect(&cfg)?;
            for sql in edits {
                let stmt = conn
                    .execute(sql.trim_end_matches(';'), &[])
                    .map_err(|e| err(&e))?;
                expect_one(stmt.row_count().map_err(|e| err(&e))?)?;
            }
            conn.commit()
                .map_err(|e| format!("提交状态未知，请先刷新核对：{e}"))
        }
        "sqlserver" => block_on(async {
            let mut client = mssql_client(&cfg).await?;
            client
                .execute("SET XACT_ABORT ON; BEGIN TRANSACTION", &[])
                .await
                .map_err(|e| err(&e))?;
            for sql in edits {
                let result = client
                    .execute(sql.as_str(), &[])
                    .await
                    .map_err(|e| err(&e))?;
                expect_one(result.total())?;
            }
            client
                .execute("COMMIT TRANSACTION", &[])
                .await
                .map_err(|e| format!("提交状态未知，请先刷新核对：{e}"))?;
            Ok(())
        }),
        "mongodb" => block_on(async {
            let client = mongo_client(&cfg).await?;
            let coll = client
                .database(&mongo_db_name(&cfg))
                .collection::<mongodb::bson::Document>(table);
            let mut session = client.start_session().await.map_err(|e| err(&e))?;
            let batch = edits.len() > 1;
            if batch {
                session.start_transaction().await.map_err(|e| err(&e))?;
            }
            let write_error = |e: mongodb::error::Error| {
                if batch {
                    e.to_string()
                } else {
                    format!("提交状态未知，请先刷新核对：{e}")
                }
            };
            for raw in edits {
                let (op, body) = raw.split_once(':').ok_or("无效的文档操作")?;
                use base64::Engine;
                let doc: mongodb::bson::Document = if op == "insert" {
                    parse_json_doc(body)?
                } else {
                    let bytes = base64::engine::general_purpose::STANDARD
                        .decode(body.lines().next().ok_or("缺少文档")?)
                        .map_err(|e| err(&e))?;
                    let mut identity: mongodb::bson::Document =
                        mongodb::bson::from_slice(&bytes).map_err(|e| err(&e))?;
                    let id = identity.remove("_id").ok_or("缺少 _id")?;
                    mongodb::bson::doc! {"_id":{"$eq":id}}
                };
                match op {
                    "insert" => {
                        coll.insert_one(doc)
                            .session(&mut session)
                            .await
                            .map_err(&write_error)?;
                    }
                    "delete" => expect_one(
                        coll.delete_one(doc)
                            .session(&mut session)
                            .await
                            .map_err(&write_error)?
                            .deleted_count,
                    )?,
                    "update" => {
                        let changes =
                            parse_json_doc(raw.split_once('\n').ok_or("缺少修改内容")?.1)?;
                        expect_one(
                            coll.update_one(doc, mongodb::bson::doc! {"$set": changes})
                                .session(&mut session)
                                .await
                                .map_err(&write_error)?
                                .matched_count,
                        )?;
                    }
                    _ => return Err("未知文档操作".into()),
                }
            }
            if batch {
                session
                    .commit_transaction()
                    .await
                    .map_err(|e| format!("提交状态未知，请先刷新核对：{e}"))?;
            }
            Ok(())
        }),
        _ => Err("此引擎暂不支持事务编辑".into()),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn duplicate_batch_is_locked_until_worker_finishes() {
        let cfg: super::DatabaseConfig = serde_json::from_value(serde_json::json!({
            "host":"test.db","username":"","password":"","port":0,"engine":"sqlite"
        }))
        .unwrap();
        let edits = vec!["INSERT INTO t VALUES(1)".to_string()];
        let pending = super::PendingEdit::acquire(&cfg, "t", &edits).unwrap();
        assert!(super::PendingEdit::acquire(&cfg, "t", &edits).is_err());
        assert!(super::PendingEdit::acquire(&cfg, "other", &edits).is_ok());
        drop(pending);
        assert!(super::PendingEdit::acquire(&cfg, "t", &edits).is_ok());
    }

    #[test]
    fn grid_edits_are_atomic() {
        let mut db = rusqlite::Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE t(id INTEGER PRIMARY KEY,n TEXT);INSERT INTO t VALUES(1,'a'),(2,'a')",
        )
        .unwrap();
        for bad in [
            "UPDATE t SET n='x'",
            "DELETE FROM t WHERE id=99",
            "INSERT INTO t VALUES(1,'x')",
        ] {
            assert!(super::sqlite_edits(
                &mut db,
                &["UPDATE t SET n='b' WHERE id=1".into(), bad.into()]
            )
            .is_err());
            assert_eq!(
                db.query_row("SELECT count(*) FROM t WHERE n='a'", [], |r| r
                    .get::<_, i32>(0))
                    .unwrap(),
                2
            );
        }
        super::sqlite_edits(
            &mut db,
            &[
                "DELETE FROM t WHERE id=2".into(),
                "INSERT INTO t VALUES(3,'b')".into(),
            ],
        )
        .unwrap();
    }
}
