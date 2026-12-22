//! 阻塞任务调度、SQL 语句切分、文件导入进度和取消。

use crate::database::connection::{build_mysql_import_conn, is_extra, is_sqlite};
use crate::database::drivers::execute_sync;
use crate::database::drivers::sqlite::{open_sqlite, sqlite_path};
use crate::database::types::{
    RunSqlFileReq, RunSqlFileSummary, SqlFileLogLine, SqlFileProgressEvent,
};
use mysql::prelude::Queryable;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::LazyLock;
use std::time::Duration;

const TASK_TIMEOUT: Duration = Duration::from_secs(12);
pub(super) const EXECUTE_TASK_TIMEOUT: Duration = Duration::from_secs(180);

use std::sync::Arc;

type Interrupt = Box<dyn FnOnce() -> Result<(), String> + Send>;
static RUNNING: LazyLock<Mutex<HashMap<String, Arc<QueryTask>>>> = LazyLock::new(Default::default);

#[derive(Default)]
pub(in crate::database) struct QueryTask {
    cancelled: std::sync::atomic::AtomicBool,
    notify: tokio::sync::Notify,
    interrupt: Mutex<Option<Interrupt>>,
}

pub(in crate::database) struct Registration<'a>(&'a QueryTask);
impl Drop for Registration<'_> {
    fn drop(&mut self) {
        // Finish any in-flight interrupt before returning this connection to its pool.
        self.0.interrupt.lock().take();
    }
}

impl QueryTask {
    pub fn check(&self) -> Result<(), String> {
        if self.cancelled.load(std::sync::atomic::Ordering::Acquire) {
            Err("查询已取消，写入结果请刷新核对".into())
        } else {
            Ok(())
        }
    }
    pub fn register(
        &self,
        f: impl FnOnce() -> Result<(), String> + Send + 'static,
    ) -> Result<Registration<'_>, String> {
        let mut callback = self.interrupt.lock();
        self.check()?;
        *callback = Some(Box::new(f));
        Ok(Registration(self))
    }
    async fn cancel(self: Arc<Self>) -> Result<(), String> {
        self.cancelled
            .store(true, std::sync::atomic::Ordering::Release);
        self.notify.notify_one();
        tauri::async_runtime::spawn_blocking(move || {
            let mut callback = self.interrupt.lock();
            if let Some(f) = callback.take() {
                f()?;
            }
            Ok(())
        })
        .await
        .map_err(|e| e.to_string())?
    }
    pub fn wait<T>(
        &self,
        future: impl std::future::Future<Output = Result<T, String>>,
    ) -> Result<T, String> {
        block_on(async {
            tokio::select! {
                biased;
                _ = self.notify.notified() => Err("已断开查询，写入结果请刷新核对".into()),
                result = future => result,
            }
        })
    }
}

pub(super) async fn cancel_query(id: &str) -> Result<(), String> {
    let task = RUNNING.lock().get(id).cloned();
    if let Some(task) = task {
        task.cancel().await?;
    }
    Ok(())
}

struct RunningQuery(String);
impl Drop for RunningQuery {
    fn drop(&mut self) {
        RUNNING.lock().remove(&self.0);
    }
}

pub(super) async fn run_query(
    id: Option<String>,
    cfg: super::types::DatabaseConfig,
    sql: String,
) -> Result<super::types::SqlResult, String> {
    let id = id.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let task = Arc::new(QueryTask::default());
    {
        let mut running = RUNNING.lock();
        if running.contains_key(&id) {
            return Err("查询正在执行，请勿重复提交".into());
        }
        running.insert(id.clone(), task.clone());
    }
    let worker = task.clone();
    let handle = tauri::async_runtime::spawn_blocking(move || {
        let _running = RunningQuery(id);
        worker.check()?;
        super::drivers::execute_tracked(&cfg, &sql, &worker)
    });
    match tokio::time::timeout(EXECUTE_TASK_TIMEOUT, handle).await {
        Ok(result) => result.map_err(|e| e.to_string())?,
        Err(_) => {
            task.cancel()
                .await
                .map_err(|e| format!("查询超时且取消失败：{e}"))?;
            Err("查询超时，已请求取消，写入结果请刷新核对".into())
        }
    }
}

pub(super) async fn run_db<F, T>(f: F) -> Result<T, String>
where
    F: FnOnce() -> Result<T, String> + Send + 'static,
    T: Send + 'static,
{
    run_db_with_timeout(TASK_TIMEOUT, f).await
}

pub(super) async fn run_db_with_timeout<F, T>(timeout: Duration, f: F) -> Result<T, String>
where
    F: FnOnce() -> Result<T, String> + Send + 'static,
    T: Send + 'static,
{
    let handle = tauri::async_runtime::spawn_blocking(f);
    match tokio::time::timeout(timeout, handle).await {
        Ok(Ok(Ok(v))) => Ok(v),
        Ok(Ok(Err(e))) => Err(e),
        Ok(Err(e)) => Err(format!("数据库任务异常: {e}")),
        Err(_) => Err("数据库操作超时，请检查数据库服务与网络".into()),
    }
}

fn is_comment_only_statement(s: &str) -> bool {
    leading_sql_text(s).is_empty()
}

pub(super) fn leading_sql_text(s: &str) -> &str {
    let mut rest = s.trim_start();
    loop {
        if rest.starts_with('#') {
            rest = rest
                .split_once('\n')
                .map(|(_, r)| r)
                .unwrap_or("")
                .trim_start();
            continue;
        }
        if rest.starts_with("--") {
            let after = &rest[2..];
            if after.is_empty() || after.starts_with(char::is_whitespace) {
                rest = rest
                    .split_once('\n')
                    .map(|(_, r)| r)
                    .unwrap_or("")
                    .trim_start();
                continue;
            }
        }
        if rest.starts_with("/*") {
            rest = rest
                .split_once("*/")
                .map(|(_, r)| r)
                .unwrap_or("")
                .trim_start();
            continue;
        }
        break;
    }
    rest.trim()
}

fn starts_with_ascii_ci(bytes: &[u8], i: usize, word: &[u8]) -> bool {
    if i + word.len() > bytes.len() {
        return false;
    }
    bytes[i..i + word.len()].eq_ignore_ascii_case(word)
}

fn is_ascii_ws(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | b'\n' | 0x0B | 0x0C)
}

fn finish_statement_buf(buf: &mut Vec<u8>) -> Option<String> {
    let raw = String::from_utf8_lossy(buf);
    let trimmed = raw.trim();
    let out = if !trimmed.is_empty() && !is_comment_only_statement(trimmed) {
        Some(trimmed.to_string())
    } else {
        None
    };
    buf.clear();
    out
}

/// 流式 SQL 语句切分器：按行读取 UTF-8 字节流，常驻内存 O(单条语句)，支持数 GB 大文件不卡顿/不 OOM。
struct SqlStreamSplitter<R: std::io::BufRead> {
    reader: R,
    line_buf: Vec<u8>,
    stmt_buf: Vec<u8>,
    delimiter: Vec<u8>,
    in_single: bool,
    in_double: bool,
    in_backtick: bool,
    in_block_comment: bool,
    prev_escape: bool,
    first_line: bool,
    eof: bool,
    pending: std::collections::VecDeque<String>,
    pub bytes_read: u64,
}

impl<R: std::io::BufRead> SqlStreamSplitter<R> {
    fn new(reader: R) -> Self {
        Self {
            reader,
            line_buf: Vec::with_capacity(16 * 1024),
            stmt_buf: Vec::with_capacity(16 * 1024),
            delimiter: vec![b';'],
            in_single: false,
            in_double: false,
            in_backtick: false,
            in_block_comment: false,
            prev_escape: false,
            first_line: true,
            eof: false,
            pending: std::collections::VecDeque::new(),
            bytes_read: 0,
        }
    }

    fn next_statement(&mut self) -> Result<Option<String>, String> {
        loop {
            if let Some(stmt) = self.pending.pop_front() {
                return Ok(Some(stmt));
            }
            if self.eof {
                if let Some(stmt) = finish_statement_buf(&mut self.stmt_buf) {
                    return Ok(Some(stmt));
                }
                return Ok(None);
            }

            self.line_buf.clear();
            let n = self
                .reader
                .read_until(b'\n', &mut self.line_buf)
                .map_err(|e| format!("读取 SQL 文件失败: {e}"))?;
            if n == 0 {
                self.eof = true;
                continue;
            }
            self.bytes_read += n as u64;

            let start_idx = if self.first_line {
                self.first_line = false;
                if self.line_buf.starts_with(&[0xEF, 0xBB, 0xBF]) {
                    3
                } else {
                    0
                }
            } else {
                0
            };

            let len = self.line_buf.len();
            let mut i = start_idx;
            let mut in_line_comment = false;

            while i < len {
                let b = self.line_buf[i];
                let next = if i + 1 < len { self.line_buf[i + 1] } else { 0 };

                if self.prev_escape {
                    self.stmt_buf.push(b);
                    self.prev_escape = false;
                    i += 1;
                    continue;
                }
                if in_line_comment {
                    self.stmt_buf.push(b);
                    if b == b'\n' {
                        in_line_comment = false;
                    }
                    i += 1;
                    continue;
                }
                if self.in_block_comment {
                    self.stmt_buf.push(b);
                    if b == b'*' && next == b'/' {
                        self.stmt_buf.push(next);
                        i += 2;
                        self.in_block_comment = false;
                        continue;
                    }
                    i += 1;
                    continue;
                }

                if !self.in_single && !self.in_double && !self.in_backtick {
                    if b == b'#'
                        || (b == b'-'
                            && next == b'-'
                            && (i + 2 >= len || is_ascii_ws(self.line_buf[i + 2])))
                    {
                        in_line_comment = true;
                        self.stmt_buf.push(b);
                        i += 1;
                        continue;
                    }
                    if b == b'/' && next == b'*' {
                        self.in_block_comment = true;
                        self.stmt_buf.push(b);
                        i += 1;
                        continue;
                    }
                    if self.stmt_buf.iter().all(|&c| is_ascii_ws(c))
                        && starts_with_ascii_ci(&self.line_buf, i, b"DELIMITER")
                    {
                        let after = i + 9;
                        let delim_ok = self
                            .line_buf
                            .get(after)
                            .map(|&c| is_ascii_ws(c))
                            .unwrap_or(true);
                        if delim_ok {
                            let mut j = after;
                            while j < len
                                && is_ascii_ws(self.line_buf[j])
                                && self.line_buf[j] != b'\n'
                            {
                                j += 1;
                            }
                            let d_start = j;
                            while j < len && !is_ascii_ws(self.line_buf[j]) {
                                j += 1;
                            }
                            if d_start < j {
                                self.delimiter = self.line_buf[d_start..j].to_vec();
                            }
                            self.stmt_buf.clear();
                            break;
                        }
                    }
                    let dlen = self.delimiter.len();
                    if dlen > 0
                        && i + dlen <= len
                        && &self.line_buf[i..i + dlen] == self.delimiter.as_slice()
                    {
                        if let Some(stmt) = finish_statement_buf(&mut self.stmt_buf) {
                            self.pending.push_back(stmt);
                        }
                        i += dlen;
                        continue;
                    }
                }

                match b {
                    b'\\' if self.in_single || self.in_double => self.prev_escape = true,
                    b'\'' if !self.in_double && !self.in_backtick => {
                        self.in_single = !self.in_single
                    }
                    b'"' if !self.in_single && !self.in_backtick => {
                        self.in_double = !self.in_double
                    }
                    b'`' if !self.in_single && !self.in_double => {
                        self.in_backtick = !self.in_backtick
                    }
                    _ => {}
                }
                self.stmt_buf.push(b);
                i += 1;
            }
        }
    }
}

pub(super) fn split_sql_statements(sql: &str) -> Vec<String> {
    let mut splitter = SqlStreamSplitter::new(std::io::Cursor::new(sql.as_bytes()));
    let mut statements = Vec::new();
    while let Ok(Some(stmt)) = splitter.next_statement() {
        statements.push(stmt);
    }
    statements
}

pub(super) fn is_query_statement(stmt: &str) -> bool {
    let lead = leading_sql_text(stmt);
    let prefix: String = lead
        .chars()
        .take(12)
        .map(|c| c.to_ascii_uppercase())
        .collect();
    prefix.starts_with("SELECT")
        || prefix.starts_with("SHOW")
        || prefix.starts_with("DESC")
        || prefix.starts_with("DESCRIBE")
        || prefix.starts_with("EXPLAIN")
        || prefix.starts_with("WITH")
        || prefix.starts_with("CALL")
        || prefix.starts_with("TABLE")
        || prefix.starts_with("VALUES")
}

static SQL_FILE_CANCELS: LazyLock<
    Mutex<HashMap<String, std::sync::Arc<std::sync::atomic::AtomicBool>>>,
> = LazyLock::new(|| Mutex::new(HashMap::new()));

pub(super) fn cancel_sql_file(run_id: String) -> Result<(), String> {
    if let Some(flag) = SQL_FILE_CANCELS.lock().get(&run_id) {
        flag.store(true, std::sync::atomic::Ordering::SeqCst);
    }
    Ok(())
}

fn decode_sql_bytes(bytes: &[u8], encoding: &str) -> Result<String, String> {
    let enc = encoding.trim().to_ascii_lowercase();
    if enc.contains("utf-16le") || enc == "1200" {
        let slice = bytes.strip_prefix(&[0xFF, 0xFE]).unwrap_or(bytes);
        let units: Vec<u16> = slice
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return Ok(String::from_utf16_lossy(&units));
    }
    if enc.contains("utf-16be") || enc == "1201" {
        let slice = bytes.strip_prefix(&[0xFE, 0xFF]).unwrap_or(bytes);
        let units: Vec<u16> = slice
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return Ok(String::from_utf16_lossy(&units));
    }
    if enc.contains("gbk") || enc.contains("gb2312") || enc.contains("gb18030") || enc == "936" {
        #[cfg(windows)]
        {
            extern "system" {
                fn MultiByteToWideChar(
                    code_page: u32,
                    flags: u32,
                    mb_str: *const u8,
                    mb_len: i32,
                    wide_str: *mut u16,
                    wide_len: i32,
                ) -> i32;
            }
            if !bytes.is_empty() && bytes.len() <= i32::MAX as usize {
                let cp = if enc.contains("gb18030") { 54936 } else { 936 };
                let needed = unsafe {
                    MultiByteToWideChar(
                        cp,
                        0,
                        bytes.as_ptr(),
                        bytes.len() as i32,
                        std::ptr::null_mut(),
                        0,
                    )
                };
                if needed > 0 {
                    let mut wide = vec![0u16; needed as usize];
                    let written = unsafe {
                        MultiByteToWideChar(
                            cp,
                            0,
                            bytes.as_ptr(),
                            bytes.len() as i32,
                            wide.as_mut_ptr(),
                            needed,
                        )
                    };
                    if written > 0 {
                        wide.truncate(written as usize);
                        return Ok(String::from_utf16_lossy(&wide));
                    }
                }
            }
        }
    }
    if enc.contains("latin1") || enc.contains("iso-8859") || enc == "28591" {
        return Ok(bytes.iter().map(|&b| b as char).collect());
    }
    let slice = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    match std::str::from_utf8(slice) {
        Ok(s) => Ok(s.to_string()),
        Err(_) => Ok(String::from_utf8_lossy(slice).into_owned()),
    }
}

fn sql_preview(stmt: &str) -> String {
    const MAX_CHARS: usize = 160;
    let mut out = String::with_capacity(MAX_CHARS + 4);
    let mut count = 0usize;
    let mut prev_ws = true;
    for ch in stmt.chars() {
        if ch.is_whitespace() {
            if !prev_ws && count < MAX_CHARS {
                out.push(' ');
                count += 1;
                prev_ws = true;
            }
        } else {
            if count >= MAX_CHARS {
                out.push_str("...");
                return out;
            }
            out.push(ch);
            count += 1;
            prev_ws = false;
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

fn is_utf8_encoding(encoding: &str) -> bool {
    let enc = encoding.trim().to_ascii_lowercase();
    enc.is_empty() || enc == "utf-8" || enc == "utf8" || enc == "65001"
}

fn is_batchable_mysql_stmt(stmt: &str) -> bool {
    let lead = leading_sql_text(stmt);
    let prefix: String = lead
        .chars()
        .take(20)
        .map(|c| c.to_ascii_uppercase())
        .collect();
    // 事务控制、切库、锁表、存储过程/触发器/事件、带注释条件块等单独执行更安全
    if prefix.starts_with("USE ")
        || prefix.starts_with("LOCK ")
        || prefix.starts_with("UNLOCK")
        || prefix.starts_with("BEGIN")
        || prefix.starts_with("COMMIT")
        || prefix.starts_with("ROLLBACK")
        || prefix.starts_with("START ")
        || prefix.starts_with("DELIMITER")
        || prefix.starts_with("CREATE PROCEDURE")
        || prefix.starts_with("CREATE FUNCTION")
        || prefix.starts_with("CREATE TRIGGER")
        || prefix.starts_with("CREATE EVENT")
        || prefix.starts_with("CREATE DEFINER")
        || prefix.starts_with("CALL ")
    {
        return false;
    }
    true
}

fn run_sql_file_sync(
    app: tauri::AppHandle,
    req: RunSqlFileReq,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> Result<RunSqlFileSummary, String> {
    use std::io::BufReader;
    use std::sync::atomic::Ordering;
    use std::time::Instant;
    use tauri::Emitter;

    let started = Instant::now();
    let path = std::path::Path::new(req.file_path.trim());
    if !path.exists() {
        return Err(format!("SQL 文件不存在: {}", req.file_path));
    }
    let meta = std::fs::metadata(path).map_err(|e| format!("读取 SQL 文件信息失败: {e}"))?;
    let file_size = meta.len();

    // UTF-8 直接流式读取磁盘文件（常数内存，支持数 GB 大文件）；其他编码先解码后释放原始字节再流式切分
    let mut splitter: SqlStreamSplitter<Box<dyn std::io::BufRead>> =
        if is_utf8_encoding(&req.encoding) {
            let file = std::fs::File::open(path).map_err(|e| format!("打开 SQL 文件失败: {e}"))?;
            SqlStreamSplitter::new(Box::new(BufReader::with_capacity(256 * 1024, file)))
        } else {
            let bytes = std::fs::read(path).map_err(|e| format!("读取 SQL 文件失败: {e}"))?;
            let decoded = decode_sql_bytes(&bytes, &req.encoding)?;
            drop(bytes);
            SqlStreamSplitter::new(Box::new(std::io::Cursor::new(decoded.into_bytes())))
        };
    let total_bytes = if is_utf8_encoding(&req.encoding) {
        file_size
    } else {
        file_size.max(1)
    };

    const MAX_LOG_ERRORS: usize = 300;
    const EMIT_INTERVAL: Duration = Duration::from_millis(200);
    const MAX_BATCH_STMTS: usize = 50;
    const MAX_BATCH_BYTES: usize = 512 * 1024;
    const COMMIT_EVERY_STMTS: usize = 2000;
    const COMMIT_EVERY_BYTES: usize = 8 * 1024 * 1024;

    let size_mb = (file_size as f64) / (1024.0 * 1024.0);
    let mut pending_logs: Vec<SqlFileLogLine> = vec![SqlFileLogLine {
        level: "info".into(),
        text: format!("[SQL] 开始流式导入: {} ({size_mb:.2} MB)", req.file_path),
    }];
    let mut last_emit = Instant::now();
    let mut processed = 0usize;
    let mut succeeded = 0usize;
    let mut failed = 0usize;
    let mut error_logged = 0usize;
    let mut error_overflow_notified = false;
    let mut cancelled = false;

    let emit_now = |logs: &mut Vec<SqlFileLogLine>,
                    processed: usize,
                    total: usize,
                    succeeded: usize,
                    failed: usize,
                    bytes_read: u64,
                    finished: bool,
                    cancelled: bool| {
        let payload = SqlFileProgressEvent {
            run_id: req.run_id.clone(),
            processed,
            total,
            succeeded,
            failed,
            bytes_read: bytes_read.min(total_bytes),
            total_bytes,
            elapsed_ms: started.elapsed().as_millis() as u64,
            finished,
            cancelled,
            logs: std::mem::take(logs),
        };
        let _ = app.emit("sql-file-progress", payload);
    };

    let push_err_log = |pending_logs: &mut Vec<SqlFileLogLine>,
                        error_logged: &mut usize,
                        error_overflow_notified: &mut bool,
                        stmt_no: usize,
                        err: &str,
                        stmt: &str| {
        if *error_logged < MAX_LOG_ERRORS {
            *error_logged += 1;
            pending_logs.push(SqlFileLogLine {
                level: "error".into(),
                text: format!("[ERR] 第 {stmt_no} 条: {err}\n      {}", sql_preview(stmt)),
            });
        } else if !*error_overflow_notified {
            *error_overflow_notified = true;
            pending_logs.push(SqlFileLogLine {
                level: "info".into(),
                text: format!(
                    "[Msg] 错误日志已达 {MAX_LOG_ERRORS} 条上限，后续错误仅计入统计以防界面卡顿"
                ),
            });
        }
    };

    emit_now(&mut pending_logs, 0, 0, 0, 0, 0, false, false);

    let sqlite_mode = is_sqlite(&req.cfg);
    let extra_mode = !sqlite_mode && is_extra(&req.cfg);

    if sqlite_mode {
        let db_path = sqlite_path(&req.cfg)?;
        let conn = open_sqlite(&db_path)?;
        let mut uncommitted = 0usize;
        if req.disable_autocommit {
            let _ = conn.execute_batch("BEGIN TRANSACTION;");
            pending_logs.push(SqlFileLogLine {
                level: "info".into(),
                text: "[SQL] BEGIN TRANSACTION".into(),
            });
        }
        while let Some(stmt) = splitter.next_statement()? {
            if cancel.load(Ordering::Relaxed) {
                cancelled = true;
                break;
            }
            processed += 1;
            match conn.execute_batch(&stmt) {
                Ok(_) => {
                    succeeded += 1;
                    uncommitted += 1;
                    if processed <= 20 {
                        pending_logs.push(SqlFileLogLine {
                            level: "sql".into(),
                            text: format!("[SQL] {}", sql_preview(&stmt)),
                        });
                    }
                }
                Err(e) => {
                    failed += 1;
                    push_err_log(
                        &mut pending_logs,
                        &mut error_logged,
                        &mut error_overflow_notified,
                        processed,
                        &e.to_string(),
                        &stmt,
                    );
                    if !req.continue_on_error {
                        break;
                    }
                }
            }
            if req.disable_autocommit && uncommitted >= 5000 {
                let _ = conn.execute_batch("COMMIT; BEGIN TRANSACTION;");
                uncommitted = 0;
            }
            if last_emit.elapsed() >= EMIT_INTERVAL {
                emit_now(
                    &mut pending_logs,
                    processed,
                    0,
                    succeeded,
                    failed,
                    splitter.bytes_read,
                    false,
                    false,
                );
                last_emit = Instant::now();
            }
        }
        if req.disable_autocommit {
            if cancelled {
                let _ = conn.execute_batch("ROLLBACK;");
                pending_logs.push(SqlFileLogLine {
                    level: "info".into(),
                    text: "[SQL] 已停止，当前批次事务已回滚 (ROLLBACK)".into(),
                });
            } else {
                let _ = conn.execute_batch("COMMIT;");
                pending_logs.push(SqlFileLogLine {
                    level: "info".into(),
                    text: "[SQL] COMMIT".into(),
                });
            }
        }
    } else if extra_mode {
        while let Some(stmt) = splitter.next_statement()? {
            if cancel.load(Ordering::Relaxed) {
                cancelled = true;
                break;
            }
            processed += 1;
            match execute_sync(&req.cfg, &stmt) {
                Ok(_) => {
                    succeeded += 1;
                    if processed <= 20 {
                        pending_logs.push(SqlFileLogLine {
                            level: "sql".into(),
                            text: format!("[SQL] {}", sql_preview(&stmt)),
                        });
                    }
                }
                Err(e) => {
                    failed += 1;
                    push_err_log(
                        &mut pending_logs,
                        &mut error_logged,
                        &mut error_overflow_notified,
                        processed,
                        &e,
                        &stmt,
                    );
                    if !req.continue_on_error {
                        break;
                    }
                }
            }
            if last_emit.elapsed() >= EMIT_INTERVAL {
                emit_now(
                    &mut pending_logs,
                    processed,
                    0,
                    succeeded,
                    failed,
                    splitter.bytes_read,
                    false,
                    false,
                );
                last_emit = Instant::now();
            }
        }
    } else {
        // 使用独立连接，不阻塞主界面连接池，并配置长超时与真正的多语句批量发送
        let mut conn = build_mysql_import_conn(&req.cfg, req.multi_query)?;
        struct ImportSessionGuard<'a> {
            conn: &'a mut mysql::Conn,
            autocommit_disabled: bool,
        }
        impl Drop for ImportSessionGuard<'_> {
            fn drop(&mut self) {
                let _ = self.conn.query_drop("SET FOREIGN_KEY_CHECKS=1");
                let _ = self.conn.query_drop("SET UNIQUE_CHECKS=1");
                if self.autocommit_disabled {
                    let _ = self.conn.query_drop("SET AUTOCOMMIT=1");
                }
            }
        }

        let _ = conn.query_drop("SET FOREIGN_KEY_CHECKS=0");
        let _ = conn.query_drop("SET UNIQUE_CHECKS=0");
        let mut guard = ImportSessionGuard {
            conn: &mut conn,
            autocommit_disabled: false,
        };
        if req.disable_autocommit {
            let _ = guard.conn.query_drop("SET AUTOCOMMIT=0");
            guard.autocommit_disabled = true;
            pending_logs.push(SqlFileLogLine {
                level: "info".into(),
                text: "[SQL] SET AUTOCOMMIT=0（每 2000 条自动分段提交以防大事务卡死）".into(),
            });
        }

        let mut batch_stmts: Vec<String> = Vec::with_capacity(MAX_BATCH_STMTS);
        let mut batch_bytes = 0usize;
        let mut uncommitted_stmts = 0usize;
        let mut uncommitted_bytes = 0usize;
        let mut stop_now = false;

        let flush_batch = |conn: &mut mysql::Conn,
                           batch_stmts: &mut Vec<String>,
                           batch_bytes: &mut usize,
                           processed: &mut usize,
                           succeeded: &mut usize,
                           failed: &mut usize,
                           uncommitted_stmts: &mut usize,
                           uncommitted_bytes: &mut usize,
                           pending_logs: &mut Vec<SqlFileLogLine>,
                           error_logged: &mut usize,
                           error_overflow_notified: &mut bool,
                           stop_now: &mut bool| {
            if batch_stmts.is_empty() {
                return;
            }
            let count = batch_stmts.len();
            if count == 1 {
                let stmt = &batch_stmts[0];
                *processed += 1;
                match conn.query_drop(stmt) {
                    Ok(_) => {
                        *succeeded += 1;
                        *uncommitted_stmts += 1;
                        *uncommitted_bytes += stmt.len();
                        if *processed <= 20 {
                            pending_logs.push(SqlFileLogLine {
                                level: "sql".into(),
                                text: format!("[SQL] {}", sql_preview(stmt)),
                            });
                        }
                    }
                    Err(e) => {
                        *failed += 1;
                        push_err_log(
                            pending_logs,
                            error_logged,
                            error_overflow_notified,
                            *processed,
                            &e.to_string(),
                            stmt,
                        );
                        if !req.continue_on_error {
                            *stop_now = true;
                        }
                    }
                }
            } else {
                // 真正的多语句批量发送：一次网络往返执行最多 50 条 / 512 KB
                let mut combined = String::with_capacity(*batch_bytes + count * 2);
                for (i, s) in batch_stmts.iter().enumerate() {
                    if i > 0 {
                        combined.push_str(";\n");
                    }
                    combined.push_str(s);
                }
                match conn.query_drop(&combined) {
                    Ok(_) => {
                        let start_no = *processed + 1;
                        *processed += count;
                        *succeeded += count;
                        *uncommitted_stmts += count;
                        *uncommitted_bytes += *batch_bytes;
                        if start_no <= 20 {
                            for (offset, s) in batch_stmts.iter().enumerate() {
                                if start_no + offset <= 20 {
                                    pending_logs.push(SqlFileLogLine {
                                        level: "sql".into(),
                                        text: format!("[SQL] {}", sql_preview(s)),
                                    });
                                }
                            }
                        }
                    }
                    Err(_) => {
                        // 批量中有语句报错：自动回退为逐条执行，精准定位错误并遵守 continue_on_error
                        for stmt in batch_stmts.iter() {
                            if cancel.load(Ordering::Relaxed) {
                                break;
                            }
                            *processed += 1;
                            match conn.query_drop(stmt) {
                                Ok(_) => {
                                    *succeeded += 1;
                                    *uncommitted_stmts += 1;
                                    *uncommitted_bytes += stmt.len();
                                }
                                Err(e) => {
                                    *failed += 1;
                                    push_err_log(
                                        pending_logs,
                                        error_logged,
                                        error_overflow_notified,
                                        *processed,
                                        &e.to_string(),
                                        stmt,
                                    );
                                    if !req.continue_on_error {
                                        *stop_now = true;
                                        break;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            batch_stmts.clear();
            *batch_bytes = 0;
        };

        while let Some(stmt) = splitter.next_statement()? {
            if cancel.load(Ordering::Relaxed) {
                cancelled = true;
                break;
            }
            let stmt_len = stmt.len();
            let can_batch = req.multi_query
                && splitter.delimiter == b";"
                && stmt_len < MAX_BATCH_BYTES
                && is_batchable_mysql_stmt(&stmt);

            if !can_batch {
                flush_batch(
                    guard.conn,
                    &mut batch_stmts,
                    &mut batch_bytes,
                    &mut processed,
                    &mut succeeded,
                    &mut failed,
                    &mut uncommitted_stmts,
                    &mut uncommitted_bytes,
                    &mut pending_logs,
                    &mut error_logged,
                    &mut error_overflow_notified,
                    &mut stop_now,
                );
                if stop_now {
                    break;
                }
                batch_stmts.push(stmt);
                batch_bytes = stmt_len;
                flush_batch(
                    guard.conn,
                    &mut batch_stmts,
                    &mut batch_bytes,
                    &mut processed,
                    &mut succeeded,
                    &mut failed,
                    &mut uncommitted_stmts,
                    &mut uncommitted_bytes,
                    &mut pending_logs,
                    &mut error_logged,
                    &mut error_overflow_notified,
                    &mut stop_now,
                );
            } else {
                if !batch_stmts.is_empty()
                    && (batch_stmts.len() >= MAX_BATCH_STMTS
                        || batch_bytes + stmt_len > MAX_BATCH_BYTES)
                {
                    flush_batch(
                        guard.conn,
                        &mut batch_stmts,
                        &mut batch_bytes,
                        &mut processed,
                        &mut succeeded,
                        &mut failed,
                        &mut uncommitted_stmts,
                        &mut uncommitted_bytes,
                        &mut pending_logs,
                        &mut error_logged,
                        &mut error_overflow_notified,
                        &mut stop_now,
                    );
                    if stop_now {
                        break;
                    }
                }
                batch_bytes += stmt_len;
                batch_stmts.push(stmt);
            }

            if req.disable_autocommit
                && (uncommitted_stmts >= COMMIT_EVERY_STMTS
                    || uncommitted_bytes >= COMMIT_EVERY_BYTES)
            {
                flush_batch(
                    guard.conn,
                    &mut batch_stmts,
                    &mut batch_bytes,
                    &mut processed,
                    &mut succeeded,
                    &mut failed,
                    &mut uncommitted_stmts,
                    &mut uncommitted_bytes,
                    &mut pending_logs,
                    &mut error_logged,
                    &mut error_overflow_notified,
                    &mut stop_now,
                );
                let _ = guard.conn.query_drop("COMMIT");
                uncommitted_stmts = 0;
                uncommitted_bytes = 0;
            }

            if last_emit.elapsed() >= EMIT_INTERVAL {
                emit_now(
                    &mut pending_logs,
                    processed,
                    0,
                    succeeded,
                    failed,
                    splitter.bytes_read,
                    false,
                    false,
                );
                last_emit = Instant::now();
            }
            if stop_now {
                break;
            }
        }

        if !cancelled && !stop_now {
            flush_batch(
                guard.conn,
                &mut batch_stmts,
                &mut batch_bytes,
                &mut processed,
                &mut succeeded,
                &mut failed,
                &mut uncommitted_stmts,
                &mut uncommitted_bytes,
                &mut pending_logs,
                &mut error_logged,
                &mut error_overflow_notified,
                &mut stop_now,
            );
        }

        if req.disable_autocommit {
            if cancelled {
                let _ = guard.conn.query_drop("ROLLBACK");
                pending_logs.push(SqlFileLogLine {
                    level: "info".into(),
                    text: "[SQL] 已停止，当前未提交批次已回滚 (ROLLBACK)".into(),
                });
            } else if let Err(e) = guard.conn.query_drop("COMMIT") {
                failed += 1;
                pending_logs.push(SqlFileLogLine {
                    level: "error".into(),
                    text: format!("[ERR] COMMIT 失败: {e}"),
                });
            } else {
                pending_logs.push(SqlFileLogLine {
                    level: "info".into(),
                    text: "[SQL] COMMIT".into(),
                });
            }
            let _ = guard.conn.query_drop("SET AUTOCOMMIT=1");
            guard.autocommit_disabled = false;
        }
        drop(guard);
    }

    if processed == 0 && !cancelled {
        return Err("SQL 文件中没有可执行的语句".into());
    }

    let total = processed;
    let elapsed_ms = started.elapsed().as_millis() as u64;
    let elapsed_s = (elapsed_ms as f64) / 1000.0;
    let summary_text = if cancelled {
        format!("[Msg] 已手动停止 - 已执行 {processed} 条，成功 {succeeded}，错误 {failed}，耗时 {elapsed_s:.2}s")
    } else if failed > 0 {
        format!("[Msg] Finished - 已执行 {processed} 条，成功 {succeeded}，错误 {failed}，耗时 {elapsed_s:.2}s")
    } else {
        format!("[Msg] Finished successfully - 共执行 {succeeded} 条语句，耗时 {elapsed_s:.2}s")
    };
    pending_logs.push(SqlFileLogLine {
        level: if cancelled || failed > 0 {
            "info".into()
        } else {
            "success".into()
        },
        text: summary_text,
    });
    let final_bytes = if cancelled {
        splitter.bytes_read
    } else {
        total_bytes
    };
    emit_now(
        &mut pending_logs,
        processed,
        total,
        succeeded,
        failed,
        final_bytes,
        true,
        cancelled,
    );

    Ok(RunSqlFileSummary {
        total,
        processed,
        succeeded,
        failed,
        elapsed_ms,
        cancelled,
    })
}

pub(super) async fn run_sql_file(
    app: tauri::AppHandle,
    req: RunSqlFileReq,
) -> Result<RunSqlFileSummary, String> {
    let run_id = req.run_id.clone();
    let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    SQL_FILE_CANCELS
        .lock()
        .insert(run_id.clone(), cancel.clone());
    struct CancelGuard(String);
    impl Drop for CancelGuard {
        fn drop(&mut self) {
            SQL_FILE_CANCELS.lock().remove(&self.0);
        }
    }
    let _guard = CancelGuard(run_id);

    tokio::task::spawn_blocking(move || run_sql_file_sync(app, req, cancel))
        .await
        .map_err(|e| format!("后台执行 SQL 文件任务异常: {e}"))?
}

pub(super) fn block_on<T>(
    fut: impl std::future::Future<Output = Result<T, String>>,
) -> Result<T, String> {
    tauri::async_runtime::block_on(fut)
}

#[cfg(test)]
mod tests {
    use super::split_sql_statements;

    #[test]
    fn split_plain_statements() {
        let stmts = split_sql_statements("SELECT 1; SELECT 2;");
        assert_eq!(stmts, vec!["SELECT 1", "SELECT 2"]);
    }

    #[test]
    fn split_procedure_with_delimiter() {
        let sql = r#"
DELIMITER $$
CREATE PROCEDURE sp_batch_insert_sys_user(IN n INT)
BEGIN
  SET i = i + 1;
END$$
DELIMITER ;
CALL sp_batch_insert_sys_user(10000);
"#;
        let stmts = split_sql_statements(sql);
        assert_eq!(stmts.len(), 2);
        assert!(stmts[0].to_uppercase().starts_with("CREATE PROCEDURE"));
        assert!(stmts[0].to_uppercase().contains("SET I = I + 1;"));
        assert_eq!(
            stmts[1].to_uppercase(),
            "CALL SP_BATCH_INSERT_SYS_USER(10000)"
        );
    }

    #[test]
    fn ignores_semicolon_inside_strings() {
        let stmts = split_sql_statements("SELECT 'a;b'; SELECT 2");
        assert_eq!(stmts, vec!["SELECT 'a;b'", "SELECT 2"]);
    }
}
