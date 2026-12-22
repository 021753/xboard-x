//! MongoDB 文档操作、命令解析与结果转换。

use crate::database::connection::{db_name, host, DRIVER_CONNECT_TIMEOUT};
use crate::database::types::{
    empty_schema, exec_result, query_result, ColumnInfo, DatabaseConfig, SchemaObjects, SqlResult,
};

fn percent_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn mongo_uri(cfg: &DatabaseConfig) -> String {
    let user = cfg.username.trim();
    if user.is_empty() {
        format!("mongodb://{}:{}", host(cfg), cfg.port)
    } else {
        format!(
            "mongodb://{}:{}@{}:{}",
            percent_encode(user),
            percent_encode(&cfg.password),
            host(cfg),
            cfg.port
        )
    }
}

pub(in crate::database) async fn mongo_client(
    cfg: &DatabaseConfig,
) -> Result<mongodb::Client, String> {
    use mongodb::options::ClientOptions;
    let mut opts = ClientOptions::parse(mongo_uri(cfg))
        .await
        .map_err(|e| format!("连接 MongoDB 失败: {e}"))?;
    opts.server_selection_timeout = Some(DRIVER_CONNECT_TIMEOUT);
    opts.connect_timeout = Some(DRIVER_CONNECT_TIMEOUT);
    mongodb::Client::with_options(opts).map_err(|e| format!("连接 MongoDB 失败: {e}"))
}

pub(in crate::database) fn mongo_db_name(cfg: &DatabaseConfig) -> String {
    db_name(cfg).unwrap_or("test").to_string()
}

fn bson_to_string(value: &mongodb::bson::Bson) -> String {
    match value {
        mongodb::bson::Bson::String(s) => s.clone(),
        mongodb::bson::Bson::Int32(v) => v.to_string(),
        mongodb::bson::Bson::Int64(v) => v.to_string(),
        mongodb::bson::Bson::Double(v) => v.to_string(),
        mongodb::bson::Bson::Boolean(v) => v.to_string(),
        mongodb::bson::Bson::Null => String::new(),
        mongodb::bson::Bson::ObjectId(id) => id.to_hex(),
        mongodb::bson::Bson::DateTime(dt) => dt
            .try_to_rfc3339_string()
            .unwrap_or_else(|_| dt.to_string()),
        mongodb::bson::Bson::Document(doc) => {
            serde_json::to_string(doc).unwrap_or_else(|_| doc.to_string())
        }
        mongodb::bson::Bson::Array(arr) => {
            serde_json::to_string(arr).unwrap_or_else(|_| format!("{arr:?}"))
        }
        other => other.to_string(),
    }
}

pub(super) async fn mongo_test(cfg: DatabaseConfig) -> Result<String, String> {
    let client = mongo_client(&cfg).await?;
    let info = client
        .database("admin")
        .run_command(mongodb::bson::doc! { "buildInfo": 1 })
        .await
        .map_err(|e| format!("测试 MongoDB 失败: {e}"))?;
    let ver = info.get_str("version").unwrap_or("unknown");
    Ok(format!("连接成功，MongoDB 版本: {ver}"))
}

pub(super) async fn mongo_version(cfg: DatabaseConfig) -> Result<Option<String>, String> {
    let client = mongo_client(&cfg).await?;
    let info = client
        .database("admin")
        .run_command(mongodb::bson::doc! { "buildInfo": 1 })
        .await
        .ok();
    Ok(info.map(|d| {
        format!("MongoDB {}", d.get_str("version").unwrap_or(""))
            .trim()
            .to_string()
    }))
}

pub(super) async fn mongo_list_databases(cfg: DatabaseConfig) -> Result<Vec<String>, String> {
    let client = mongo_client(&cfg).await?;
    client
        .list_database_names()
        .await
        .map_err(|e| format!("获取 MongoDB 数据库失败: {e}"))
}

pub(super) async fn mongo_schema(cfg: DatabaseConfig) -> Result<SchemaObjects, String> {
    use futures_util::TryStreamExt;
    use mongodb::results::CollectionType;
    let client = mongo_client(&cfg).await?;
    let db = client.database(&mongo_db_name(&cfg));
    let mut cursor = db
        .list_collections()
        .await
        .map_err(|e| format!("获取 MongoDB 集合失败: {e}"))?;
    let mut tables = Vec::new();
    let mut views = Vec::new();
    while let Some(spec) = cursor
        .try_next()
        .await
        .map_err(|e| format!("读取 MongoDB 集合失败: {e}"))?
    {
        if matches!(spec.collection_type, CollectionType::View) {
            views.push(spec.name);
        } else {
            tables.push(spec.name);
        }
    }
    tables.sort();
    views.sort();
    Ok(empty_schema(tables, views))
}

pub(super) async fn mongo_columns(
    cfg: DatabaseConfig,
    table: String,
) -> Result<Vec<ColumnInfo>, String> {
    use futures_util::TryStreamExt;
    let client = mongo_client(&cfg).await?;
    let coll = client
        .database(&mongo_db_name(&cfg))
        .collection::<mongodb::bson::Document>(&table);
    let mut cursor = coll
        .find(mongodb::bson::doc! {})
        .limit(20)
        .await
        .map_err(|e| format!("读取 MongoDB 集合失败: {e}"))?;
    let mut keys: Vec<String> = Vec::new();
    let mut types: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
    while let Some(doc) = cursor
        .try_next()
        .await
        .map_err(|e| format!("读取 MongoDB 文档失败: {e}"))?
    {
        for (k, v) in doc {
            if !keys.iter().any(|x| x == &k) {
                keys.push(k.clone());
            }
            types.entry(k).or_insert_with(|| mongo_type_name(&v));
        }
    }
    if keys.is_empty() {
        keys.push("_id".into());
        types.insert("_id".into(), "ObjectId".into());
    }
    Ok(keys
        .into_iter()
        .map(|name| ColumnInfo {
            collation: None,
            col_type: types.get(&name).cloned().unwrap_or_else(|| "Mixed".into()),
            nullable: true,
            key: if name == "_id" {
                "PRI".into()
            } else {
                String::new()
            },
            default: None,
            extra: None,
            comment: None,
            name,
        })
        .collect())
}

fn mongo_type_name(v: &mongodb::bson::Bson) -> String {
    match v {
        mongodb::bson::Bson::String(_) => "String",
        mongodb::bson::Bson::Int32(_) => "Int32",
        mongodb::bson::Bson::Int64(_) => "Int64",
        mongodb::bson::Bson::Double(_) => "Double",
        mongodb::bson::Bson::Boolean(_) => "Boolean",
        mongodb::bson::Bson::ObjectId(_) => "ObjectId",
        mongodb::bson::Bson::DateTime(_) => "Date",
        mongodb::bson::Bson::Document(_) => "Object",
        mongodb::bson::Bson::Array(_) => "Array",
        mongodb::bson::Bson::Null => "Null",
        _ => "Mixed",
    }
    .into()
}

struct MongoFind {
    collection: String,
    filter: mongodb::bson::Document,
    skip: u64,
    limit: i64,
    count_only: bool,
}

fn format_mongo_error(action: &str, e: mongodb::error::Error) -> String {
    match e.kind.as_ref() {
        mongodb::error::ErrorKind::Command(cmd) => {
            let code_name = if cmd.code_name.is_empty() {
                format!("code {}", cmd.code)
            } else {
                cmd.code_name.clone()
            };
            if cmd.code == 48 || cmd.code_name == "NamespaceExists" {
                return format!("{action}: 集合已存在 ({code_name}) — {}", cmd.message);
            }
            if cmd.code == 121 || cmd.code_name == "DocumentValidationFailure" {
                return format!(
                    "{action}: 文档未通过集合 Schema 校验 ({code_name}) — {}",
                    cmd.message
                );
            }
            return format!("{action}: {} ({code_name})", cmd.message);
        }
        mongodb::error::ErrorKind::Write(mongodb::error::WriteFailure::WriteError(we)) => {
            if we.code == 11000 {
                return format!("{action}: 主键或唯一索引冲突 (_id 重复) — {}", we.message);
            }
            if we.code == 121 {
                return format!("{action}: 文档未通过集合 Schema 校验 — {}", we.message);
            }
            return format!("{action}: {} (code {})", we.message, we.code);
        }
        mongodb::error::ErrorKind::InsertMany(im) => {
            if let Some(first) = im.write_errors.as_ref().and_then(|v| v.first()) {
                if first.code == 11000 {
                    return format!(
                        "{action}: 主键或唯一索引冲突 (_id 重复) — {}",
                        first.message
                    );
                }
                if first.code == 121 {
                    return format!("{action}: 文档未通过集合 Schema 校验 — {}", first.message);
                }
                return format!("{action}: {} (code {})", first.message, first.code);
            }
        }
        _ => {}
    }
    format!("{action}: {e}")
}

fn parse_json_value(raw: &str) -> Result<serde_json::Value, String> {
    let trimmed = raw.trim();
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(trimmed) {
        return Ok(v);
    }
    let normalized = normalize_mongo_js_to_json(trimmed);
    serde_json::from_str::<serde_json::Value>(&normalized)
        .map_err(|e| format!("MongoDB JSON 无效: {e}"))
}

fn convert_extjson_oids(bson: mongodb::bson::Bson) -> mongodb::bson::Bson {
    match bson {
        mongodb::bson::Bson::Document(doc) => {
            if doc.len() == 1 {
                if let Ok(hex) = doc.get_str("$oid") {
                    if let Ok(oid) = mongodb::bson::oid::ObjectId::parse_str(hex) {
                        return mongodb::bson::Bson::ObjectId(oid);
                    }
                }
            }
            let mut next = mongodb::bson::Document::new();
            for (k, v) in doc {
                next.insert(k, convert_extjson_oids(v));
            }
            mongodb::bson::Bson::Document(next)
        }
        mongodb::bson::Bson::Array(arr) => {
            mongodb::bson::Bson::Array(arr.into_iter().map(convert_extjson_oids).collect())
        }
        other => other,
    }
}

pub(in crate::database) fn parse_json_doc(raw: &str) -> Result<mongodb::bson::Document, String> {
    let v = parse_json_value(raw)?;
    let doc =
        mongodb::bson::to_document(&v).map_err(|e| format!("MongoDB 文档必须为 JSON 对象: {e}"))?;
    match convert_extjson_oids(mongodb::bson::Bson::Document(doc)) {
        mongodb::bson::Bson::Document(d) => Ok(d),
        _ => unreachable!(),
    }
}

/// 将常见 mongosh JS 对象写法（单引号、无引号键名、new Date()、ISODate(...)、尾逗号、注释）规范为标准 JSON
fn normalize_mongo_js_to_json(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let len = chars.len();
    let mut out = String::with_capacity(input.len() + 32);
    let mut i = 0;

    while i < len {
        let ch = chars[i];
        // 行注释 // ...
        if ch == '/' && i + 1 < len && chars[i + 1] == '/' {
            i += 2;
            while i < len && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        // 块注释 /* ... */
        if ch == '/' && i + 1 < len && chars[i + 1] == '*' {
            i += 2;
            while i + 1 < len && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(len);
            continue;
        }
        // 双引号字符串原样保留
        if ch == '"' {
            out.push('"');
            i += 1;
            while i < len {
                let c = chars[i];
                out.push(c);
                i += 1;
                if c == '\\' && i < len {
                    out.push(chars[i]);
                    i += 1;
                } else if c == '"' {
                    break;
                }
            }
            continue;
        }
        // 单引号字符串转双引号
        if ch == '\'' {
            out.push('"');
            i += 1;
            while i < len {
                let c = chars[i];
                i += 1;
                if c == '\\' && i < len {
                    let next = chars[i];
                    i += 1;
                    if next == '\'' {
                        out.push('\'');
                    } else {
                        out.push('\\');
                        out.push(next);
                    }
                } else if c == '\'' {
                    break;
                } else if c == '"' {
                    out.push_str("\\\"");
                } else {
                    out.push(c);
                }
            }
            out.push('"');
            continue;
        }
        // 识别 new Date(...) / ISODate(...) / ObjectId(...) / 无引号对象键名
        if ch.is_ascii_alphabetic() || ch == '_' || ch == '$' {
            let start = i;
            while i < len
                && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i] == '$')
            {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let mut j = i;
            while j < len && chars[j].is_whitespace() {
                j += 1;
            }
            // 处理 `new Date(...)`
            if word == "new" && j + 4 <= len {
                let rest: String = chars[j..].iter().take(4).collect();
                if rest == "Date" {
                    let mut k = j + 4;
                    while k < len && chars[k].is_whitespace() {
                        k += 1;
                    }
                    if k < len && chars[k] == '(' {
                        let arg_start = k + 1;
                        let mut depth = 1;
                        k += 1;
                        while k < len && depth > 0 {
                            if chars[k] == '(' {
                                depth += 1;
                            } else if chars[k] == ')' {
                                depth -= 1;
                            }
                            k += 1;
                        }
                        let inner: String = chars[arg_start..k.saturating_sub(1)].iter().collect();
                        let inner_trim = inner.trim().trim_matches(|c| c == '\'' || c == '"');
                        let iso = if inner_trim.is_empty() {
                            chrono::Utc::now().to_rfc3339()
                        } else {
                            inner_trim.to_string()
                        };
                        out.push('"');
                        out.push_str(&iso.replace('"', "\\\""));
                        out.push('"');
                        i = k;
                        continue;
                    }
                }
            }
            // 处理 `ISODate("...")` / `ObjectId("...")` / `Date(...)` / `Long(...)` / `NumberLong(...)` / `Int32(...)`
            if matches!(
                word.as_str(),
                "ISODate" | "ObjectId" | "Date" | "NumberLong" | "NumberInt" | "Long" | "Int32"
            ) && j < len
                && chars[j] == '('
            {
                let arg_start = j + 1;
                let mut k = j + 1;
                let mut depth = 1;
                while k < len && depth > 0 {
                    if chars[k] == '(' {
                        depth += 1;
                    } else if chars[k] == ')' {
                        depth -= 1;
                    }
                    k += 1;
                }
                let inner: String = chars[arg_start..k.saturating_sub(1)].iter().collect();
                let inner_trim = inner.trim().trim_matches(|c| c == '\'' || c == '"');
                if word == "ObjectId"
                    && inner_trim.len() == 24
                    && inner_trim.chars().all(|c| c.is_ascii_hexdigit())
                {
                    out.push_str(&format!("{{\"$oid\":\"{inner_trim}\"}}"));
                } else if matches!(word.as_str(), "NumberLong" | "NumberInt" | "Long" | "Int32")
                    && inner_trim.parse::<i64>().is_ok()
                {
                    out.push_str(inner_trim);
                } else {
                    let val = if inner_trim.is_empty() && word.contains("Date") {
                        chrono::Utc::now().to_rfc3339()
                    } else {
                        inner_trim.to_string()
                    };
                    out.push('"');
                    out.push_str(&val.replace('"', "\\\""));
                    out.push('"');
                }
                i = k;
                continue;
            }
            // 无引号对象键名：{ key: ... }
            if j < len && chars[j] == ':' {
                out.push('"');
                out.push_str(&word);
                out.push('"');
            } else {
                out.push_str(&word);
            }
            continue;
        }
        out.push(ch);
        i += 1;
    }

    // 清理对象/数组尾逗号 `, }` / `, ]`
    let mut cleaned = String::with_capacity(out.len());
    let b: Vec<char> = out.chars().collect();
    let blen = b.len();
    let mut k = 0;
    let mut in_str = false;
    while k < blen {
        let c = b[k];
        if in_str {
            cleaned.push(c);
            if c == '\\' && k + 1 < blen {
                k += 1;
                cleaned.push(b[k]);
            } else if c == '"' {
                in_str = false;
            }
            k += 1;
            continue;
        }
        if c == '"' {
            in_str = true;
            cleaned.push(c);
            k += 1;
            continue;
        }
        if c == ',' {
            let mut m = k + 1;
            while m < blen && b[m].is_whitespace() {
                m += 1;
            }
            if m < blen && (b[m] == '}' || b[m] == ']') {
                k += 1;
                continue;
            }
        }
        cleaned.push(c);
        k += 1;
    }
    cleaned
}

/// 按顶层括号/引号平衡拆分参数列表（如 `arg1, arg2`）
fn split_top_level_args(raw: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if let Some(q) = quote {
            cur.push(c);
            if c == '\\' {
                if let Some(next) = chars.next() {
                    cur.push(next);
                }
            } else if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '\'' | '"' | '`' => {
                quote = Some(c);
                cur.push(c);
            }
            '{' | '[' | '(' => {
                depth += 1;
                cur.push(c);
            }
            '}' | ']' | ')' => {
                depth -= 1;
                cur.push(c);
            }
            ',' if depth == 0 => {
                let t = cur.trim();
                if !t.is_empty() {
                    args.push(t.to_string());
                }
                cur.clear();
            }
            _ => cur.push(c),
        }
    }
    let t = cur.trim();
    if !t.is_empty() {
        args.push(t.to_string());
    }
    args
}

/// 将多条 MongoDB 命令按顶层分号或独立 `db.` 开头拆分为语句列表
fn split_mongo_statements(raw: &str) -> Vec<String> {
    let mut stmts = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let chars: Vec<char> = raw.chars().collect();
    let len = chars.len();
    let mut i = 0;
    while i < len {
        let c = chars[i];
        if let Some(q) = quote {
            cur.push(c);
            i += 1;
            if c == '\\' && i < len {
                cur.push(chars[i]);
                i += 1;
            } else if c == q {
                quote = None;
            }
            continue;
        }
        // 跳过行注释
        if c == '/' && i + 1 < len && chars[i + 1] == '/' {
            i += 2;
            while i < len && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        // 跳过块注释
        if c == '/' && i + 1 < len && chars[i + 1] == '*' {
            i += 2;
            while i + 1 < len && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(len);
            continue;
        }
        match c {
            '\'' | '"' | '`' => {
                quote = Some(c);
                cur.push(c);
            }
            '{' | '[' | '(' => {
                depth += 1;
                cur.push(c);
            }
            '}' | ']' | ')' => {
                depth -= 1;
                cur.push(c);
            }
            ';' if depth == 0 => {
                let t = cur.trim();
                if !t.is_empty() {
                    stmts.push(t.to_string());
                }
                cur.clear();
            }
            '\n' if depth == 0 => {
                // 若下一行以 `db.` 或 `show ` 或 `{` 开头，且当前已有完整语句，则自动切分
                let mut j = i + 1;
                while j < len && (chars[j] == ' ' || chars[j] == '\t' || chars[j] == '\r') {
                    j += 1;
                }
                let next_starts_cmd = (j + 3 <= len
                    && chars[j..j + 3].iter().collect::<String>() == "db.")
                    || (j + 5 <= len
                        && chars[j..j + 5]
                            .iter()
                            .collect::<String>()
                            .eq_ignore_ascii_case("show "));
                if next_starts_cmd && !cur.trim().is_empty() {
                    stmts.push(cur.trim().to_string());
                    cur.clear();
                } else {
                    cur.push(c);
                }
            }
            _ => cur.push(c),
        }
        i += 1;
    }
    let t = cur.trim();
    if !t.is_empty() {
        stmts.push(t.to_string());
    }
    stmts
}

/// 解析括号配对，返回 `(括号内参数, 括号之后的尾部链式调用)`
fn split_call_parens(s: &str) -> Option<(String, String)> {
    let trimmed = s.trim_start();
    if !trimmed.starts_with('(') {
        return None;
    }
    let chars: Vec<char> = trimmed.chars().collect();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if let Some(q) = quote {
            i += 1;
            if c == '\\' && i < chars.len() {
                i += 1;
            } else if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '\'' | '"' | '`' => quote = Some(c),
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    let inner: String = chars[1..i].iter().collect();
                    let tail: String = chars[i + 1..].iter().collect();
                    return Some((inner, tail));
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn mongo_docs_to_result(mut docs: Vec<mongodb::bson::Document>) -> SqlResult {
    let truncated = docs.len() > crate::database::types::MAX_QUERY_ROWS;
    docs.truncate(crate::database::types::MAX_QUERY_ROWS);
    let mut keys: Vec<String> = Vec::new();
    for doc in &docs {
        for k in doc.keys() {
            if !keys.iter().any(|x| x == k) {
                keys.push(k.clone());
            }
        }
    }
    if keys.is_empty() {
        keys.push("_json".into());
    }
    let rows = docs
        .iter()
        .map(|doc| {
            keys.iter()
                .map(|k| {
                    doc.get(k)
                        .filter(|v| !matches!(v, mongodb::bson::Bson::Null))
                        .map(bson_to_string)
                })
                .collect()
        })
        .collect();
    // Keep BSON identity separate from display text: a string can look exactly like an ObjectId.
    use base64::Engine;
    let mut result = crate::database::types::nullable_result(keys, rows, truncated);
    result.mongo_ids = Some(
        docs.iter()
            .map(|doc| {
                doc.get("_id")
                    .and_then(|id| {
                        mongodb::bson::to_vec(&mongodb::bson::doc! {"_id":id.clone()}).ok()
                    })
                    .map(|bytes| base64::engine::general_purpose::STANDARD.encode(bytes))
                    .unwrap_or_default()
            })
            .collect(),
    );
    result
}

async fn mongo_exec_shell_stmt(
    client: &mongodb::Client,
    db_name: &str,
    stmt: &str,
) -> Result<Option<SqlResult>, String> {
    use futures_util::TryStreamExt;
    let clean = stmt.trim().trim_end_matches(';').trim();
    let lower = clean.to_ascii_lowercase();

    if lower == "show collections" || lower == "show tables" {
        let names = client
            .database(db_name)
            .list_collection_names()
            .await
            .map_err(|e| format!("获取集合列表失败: {e}"))?;
        let rows = names.into_iter().map(|n| vec![n]).collect();
        return Ok(Some(query_result(vec!["collection".into()], rows, false)));
    }
    if lower == "show dbs" || lower == "show databases" {
        let names = client
            .list_database_names()
            .await
            .map_err(|e| format!("获取数据库列表失败: {e}"))?;
        let rows = names.into_iter().map(|n| vec![n]).collect();
        return Ok(Some(query_result(vec!["database".into()], rows, false)));
    }

    let Some(after_db) = clean.strip_prefix("db.") else {
        return Ok(None);
    };
    let db = client.database(db_name);

    // db.dropDatabase()
    if after_db.starts_with("dropDatabase(") {
        db.drop()
            .await
            .map_err(|e| format_mongo_error("删除 MongoDB 数据库失败", e))?;
        return Ok(Some(query_result(
            vec!["acknowledged".into(), "dropped".into()],
            vec![vec!["true".into(), db_name.to_string()]],
            false,
        )));
    }

    // db.createCollection("users") 或 db.createCollection("users", { validator: ... })
    if let Some(rest) = after_db.strip_prefix("createCollection") {
        if let Some((inner, _)) = split_call_parens(rest) {
            let args = split_top_level_args(&inner);
            let coll_name = args
                .first()
                .map(|s| strip_sql_ident_quotes(s))
                .unwrap_or_default();
            if coll_name.is_empty() {
                return Err("db.createCollection 缺少集合名".into());
            }
            let mut cmd = mongodb::bson::doc! { "create": &coll_name };
            if let Some(opts_raw) = args.get(1) {
                let opts_doc = parse_json_doc(opts_raw)?;
                for (k, v) in opts_doc {
                    cmd.insert(k, v);
                }
            }
            let result = db
                .run_command(cmd)
                .await
                .map_err(|e| format_mongo_error("创建 MongoDB 集合失败", e))?;
            return Ok(Some(query_result(
                vec!["result".into()],
                vec![vec![
                    serde_json::to_string_pretty(&result).unwrap_or_else(|_| result.to_string())
                ]],
                false,
            )));
        }
    }

    // 解析 db.getCollection("users").method(...) 或 db.users.method(...)
    let (coll_name, method_part) = if let Some(rest) = after_db.strip_prefix("getCollection") {
        let Some((inner, tail)) = split_call_parens(rest) else {
            return Err("getCollection 语法无效".into());
        };
        let name = strip_sql_ident_quotes(&inner);
        let tail = tail
            .trim_start()
            .strip_prefix('.')
            .unwrap_or(tail.trim_start());
        (name, tail.to_string())
    } else if let Some(dot) = after_db.find('.') {
        (
            after_db[..dot].trim().to_string(),
            after_db[dot + 1..].trim().to_string(),
        )
    } else {
        return Ok(None);
    };

    if coll_name.is_empty() {
        return Ok(None);
    }
    let paren = method_part
        .find('(')
        .ok_or_else(|| format!("MongoDB 命令缺少参数括号: {clean}"))?;
    let method = method_part[..paren].trim();
    let (inner, tail) = split_call_parens(&method_part[paren..])
        .ok_or_else(|| format!("MongoDB 命令括号不匹配: {clean}"))?;
    let args = split_top_level_args(&inner);
    let coll = db.collection::<mongodb::bson::Document>(&coll_name);

    match method {
        "insertOne" => {
            let doc_raw = args
                .first()
                .ok_or_else(|| "insertOne 缺少文档参数".to_string())?;
            let doc = parse_json_doc(doc_raw)?;
            let res = coll
                .insert_one(doc)
                .await
                .map_err(|e| format_mongo_error("insertOne 失败", e))?;
            Ok(Some(query_result(
                vec!["acknowledged".into(), "insertedId".into()],
                vec![vec!["true".into(), bson_to_string(&res.inserted_id)]],
                false,
            )))
        }
        "insertMany" | "insert" => {
            let arg = args
                .first()
                .ok_or_else(|| format!("{method} 缺少文档参数"))?;
            let val = parse_json_value(arg)?;
            let docs: Vec<mongodb::bson::Document> = match val {
                serde_json::Value::Array(arr) => arr
                    .into_iter()
                    .map(|v| mongodb::bson::to_document(&v).map_err(|e| format!("文档项无效: {e}")))
                    .collect::<Result<Vec<_>, _>>()?,
                serde_json::Value::Object(_) => {
                    vec![mongodb::bson::to_document(&val).map_err(|e| format!("文档无效: {e}"))?]
                }
                _ => return Err(format!("{method} 参数必须是对象或对象数组")),
            };
            let count = docs.len() as u64;
            coll.insert_many(docs)
                .await
                .map_err(|e| format_mongo_error(&format!("{method} 失败"), e))?;
            Ok(Some(query_result(
                vec!["acknowledged".into(), "insertedCount".into()],
                vec![vec!["true".into(), count.to_string()]],
                false,
            )))
        }
        "find" | "findOne" => {
            let filter = if let Some(first) = args.first() {
                parse_json_doc(first)?
            } else {
                mongodb::bson::Document::new()
            };
            let mut limit = if method == "findOne" { 1i64 } else { 100i64 };
            let mut skip = 0u64;
            // 解析尾部链式 .limit(N) / .skip(N)
            if let Some(idx) = tail.find(".limit(") {
                if let Some((n_str, _)) = split_call_parens(&tail[idx + 6..]) {
                    if let Ok(n) = n_str.trim().parse::<i64>() {
                        limit = n;
                    }
                }
            }
            if let Some(idx) = tail.find(".skip(") {
                if let Some((n_str, _)) = split_call_parens(&tail[idx + 5..]) {
                    if let Ok(n) = n_str.trim().parse::<u64>() {
                        skip = n;
                    }
                }
            }
            let mut cursor = coll
                .find(filter)
                .skip(skip)
                .limit(limit)
                .await
                .map_err(|e| format!("查询 MongoDB 失败: {e}"))?;
            let mut docs = Vec::new();
            while let Some(d) = cursor
                .try_next()
                .await
                .map_err(|e| format!("读取 MongoDB 文档失败: {e}"))?
            {
                docs.push(d);
                if docs.len() > crate::database::types::MAX_QUERY_ROWS {
                    break;
                }
            }
            Ok(Some(mongo_docs_to_result(docs)))
        }
        "countDocuments" | "count" | "estimatedDocumentCount" => {
            let filter = if let Some(first) = args.first() {
                parse_json_doc(first)?
            } else {
                mongodb::bson::Document::new()
            };
            let n = coll
                .count_documents(filter)
                .await
                .map_err(|e| format!("统计文档数失败: {e}"))?;
            Ok(Some(query_result(
                vec!["count".into()],
                vec![vec![n.to_string()]],
                false,
            )))
        }
        "updateOne" | "updateMany" => {
            if args.len() < 2 {
                return Err(format!("{method} 需要过滤条件和更新内容两个参数"));
            }
            let filter = parse_json_doc(&args[0])?;
            let update = parse_json_doc(&args[1])?;
            let res = if method == "updateOne" {
                coll.update_one(filter, update)
                    .await
                    .map_err(|e| format!("updateOne 失败: {e}"))?
            } else {
                coll.update_many(filter, update)
                    .await
                    .map_err(|e| format!("updateMany 失败: {e}"))?
            };
            Ok(Some(query_result(
                vec![
                    "acknowledged".into(),
                    "matchedCount".into(),
                    "modifiedCount".into(),
                ],
                vec![vec![
                    "true".into(),
                    res.matched_count.to_string(),
                    res.modified_count.to_string(),
                ]],
                false,
            )))
        }
        "deleteOne" | "deleteMany" => {
            let filter = if let Some(first) = args.first() {
                parse_json_doc(first)?
            } else {
                mongodb::bson::Document::new()
            };
            let res = if method == "deleteOne" {
                coll.delete_one(filter)
                    .await
                    .map_err(|e| format!("deleteOne 失败: {e}"))?
            } else {
                coll.delete_many(filter)
                    .await
                    .map_err(|e| format!("deleteMany 失败: {e}"))?
            };
            Ok(Some(query_result(
                vec!["acknowledged".into(), "deletedCount".into()],
                vec![vec!["true".into(), res.deleted_count.to_string()]],
                false,
            )))
        }
        "createIndex" => {
            let keys_raw = args
                .first()
                .ok_or_else(|| "createIndex 缺少索引字段".to_string())?;
            let keys = parse_json_doc(keys_raw)?;
            let mut idx_spec = mongodb::bson::doc! { "key": keys, "name": format!("idx_{}", chrono::Utc::now().timestamp_millis()) };
            if let Some(opts_raw) = args.get(1) {
                let opts = parse_json_doc(opts_raw)?;
                for (k, v) in opts {
                    idx_spec.insert(k, v);
                }
            }
            let cmd = mongodb::bson::doc! {
                "createIndexes": &coll_name,
                "indexes": [idx_spec],
            };
            let result = db
                .run_command(cmd)
                .await
                .map_err(|e| format!("createIndex 失败: {e}"))?;
            Ok(Some(query_result(
                vec!["result".into()],
                vec![vec![
                    serde_json::to_string_pretty(&result).unwrap_or_else(|_| result.to_string())
                ]],
                false,
            )))
        }
        "drop" => {
            coll.drop()
                .await
                .map_err(|e| format_mongo_error(&format!("删除集合 {coll_name} 失败"), e))?;
            Ok(Some(query_result(
                vec!["acknowledged".into(), "dropped".into()],
                vec![vec!["true".into(), coll_name]],
                false,
            )))
        }
        other => Err(format!(
            "暂不支持的 MongoDB 方法: db.{coll_name}.{other}(...)"
        )),
    }
}

fn parse_mongo_query(sql: &str) -> Result<MongoFind, String> {
    let text = sql.trim().trim_end_matches(';').trim();
    if text.starts_with('{') {
        let doc = parse_json_doc(text)?;
        let collection = doc
            .get_str("find")
            .or_else(|_| doc.get_str("collection"))
            .unwrap_or("")
            .to_string();
        if collection.is_empty() {
            return Err(
                "MongoDB JSON 需要 find 集合名，例如 {\"find\":\"users\",\"filter\":{}}".into(),
            );
        }
        let filter = doc
            .get_document("filter")
            .ok()
            .cloned()
            .unwrap_or_else(mongodb::bson::Document::new);
        let limit = doc
            .get_i64("limit")
            .ok()
            .or_else(|| doc.get_i32("limit").ok().map(|v| v as i64))
            .unwrap_or(100);
        let skip = doc
            .get_i64("skip")
            .ok()
            .or_else(|| doc.get_i32("skip").ok().map(|v| v as i64))
            .unwrap_or(0) as u64;
        return Ok(MongoFind {
            collection,
            filter,
            skip,
            limit,
            count_only: false,
        });
    }
    let upper = text.to_ascii_uppercase();
    if !upper.starts_with("SELECT") {
        return Err("MongoDB 请使用 JSON 命令或 SELECT * FROM 集合名".into());
    }
    let from_at = upper
        .find(" FROM ")
        .ok_or_else(|| "MongoDB SELECT 需要 FROM 集合名".to_string())?;
    let select_part = text[..from_at].trim();
    let rest = text[from_at + 6..].trim();
    let mut parts = rest.split_whitespace();
    let collection = parts
        .next()
        .ok_or_else(|| "MongoDB SELECT 缺少集合名".to_string())?
        .trim_matches(|c| c == '"' || c == '`' || c == '[' || c == ']')
        .to_string();
    let mut filter = mongodb::bson::Document::new();
    let mut limit = 100i64;
    let mut skip = 0u64;
    if let Some(where_at) = rest.to_ascii_uppercase().find(" WHERE ") {
        let after = rest[where_at + 7..].trim();
        if after.starts_with('{') {
            let end = after.rfind('}').map(|i| i + 1).unwrap_or(after.len());
            filter = parse_json_doc(&after[..end])?;
        }
    }
    if let Some(idx) = upper.rfind(" LIMIT ") {
        let n = text[idx + 7..]
            .split_whitespace()
            .next()
            .and_then(|s| s.trim_end_matches(';').parse().ok())
            .unwrap_or(100);
        limit = n;
    }
    if let Some(idx) = upper.rfind(" OFFSET ") {
        skip = text[idx + 8..]
            .split_whitespace()
            .next()
            .and_then(|s| s.trim_end_matches(';').parse().ok())
            .unwrap_or(0);
    }
    let count_only = select_part.to_ascii_uppercase().contains("COUNT(");
    Ok(MongoFind {
        collection,
        filter,
        skip,
        limit,
        count_only,
    })
}

fn strip_sql_ident_quotes(raw: &str) -> String {
    raw.trim()
        .trim_end_matches(';')
        .trim()
        .trim_matches(|c| matches!(c, '`' | '"' | '\''))
        .to_string()
}

pub(super) async fn mongo_execute(cfg: DatabaseConfig, sql: String) -> Result<SqlResult, String> {
    use futures_util::TryStreamExt;
    let stmts = split_mongo_statements(&sql);
    if stmts.is_empty() {
        return Err("请输入 MongoDB 命令".into());
    }
    let client = mongo_client(&cfg).await?;
    let mut current_db = mongo_db_name(&cfg);
    let mut last_result = exec_result(0);

    for raw_stmt in stmts {
        let text = raw_stmt.trim();
        if text.is_empty() {
            continue;
        }
        // 支持 `use mydb` 切库
        if let Some(rest) = text
            .strip_prefix("use ")
            .or_else(|| text.strip_prefix("USE "))
        {
            let next_db = strip_sql_ident_quotes(rest);
            if !next_db.is_empty() {
                current_db = next_db;
                last_result = exec_result(0);
                continue;
            }
        }
        if let Some(shell_res) = mongo_exec_shell_stmt(&client, &current_db, text).await? {
            last_result = shell_res;
            continue;
        }
        if text.starts_with('{') {
            if let Ok(doc) = parse_json_doc(text) {
                if !doc.contains_key("find") {
                    let result = client
                        .database(&current_db)
                        .run_command(doc)
                        .await
                        .map_err(|e| format!("执行 MongoDB 命令失败: {e}"))?;
                    last_result = query_result(
                        vec!["result".into()],
                        vec![vec![serde_json::to_string_pretty(&result)
                            .unwrap_or_else(|_| result.to_string())]],
                        false,
                    );
                    continue;
                }
            }
        }
        let clean_stmt = text.trim_end_matches(';').trim();
        let upper = clean_stmt.to_ascii_uppercase();
        if upper.starts_with("DROP DATABASE ") {
            let target_db = strip_sql_ident_quotes(&clean_stmt["DROP DATABASE ".len()..]);
            let target_db = target_db
                .strip_prefix("IF EXISTS ")
                .or_else(|| target_db.strip_prefix("if exists "))
                .map(strip_sql_ident_quotes)
                .unwrap_or(target_db);
            if target_db.is_empty() {
                return Err("请指定要删除的数据库名".into());
            }
            client
                .database(&target_db)
                .drop()
                .await
                .map_err(|e| format!("删除 MongoDB 数据库失败: {e}"))?;
            last_result = exec_result(1);
            continue;
        }
        if upper.starts_with("DROP TABLE ") || upper.starts_with("DROP COLLECTION ") {
            let prefix_len = if upper.starts_with("DROP TABLE ") {
                "DROP TABLE ".len()
            } else {
                "DROP COLLECTION ".len()
            };
            let rest = clean_stmt[prefix_len..].trim();
            let target_coll = if rest.to_ascii_uppercase().starts_with("IF EXISTS ") {
                strip_sql_ident_quotes(&rest["IF EXISTS ".len()..])
            } else {
                strip_sql_ident_quotes(rest)
            };
            if target_coll.is_empty() {
                return Err("请指定要删除的集合名".into());
            }
            client
                .database(&current_db)
                .collection::<mongodb::bson::Document>(&target_coll)
                .drop()
                .await
                .map_err(|e| format!("删除 MongoDB 集合失败: {e}"))?;
            last_result = exec_result(1);
            continue;
        }
        if upper.starts_with("CREATE COLLECTION ") {
            let target_coll = strip_sql_ident_quotes(&clean_stmt["CREATE COLLECTION ".len()..]);
            if target_coll.is_empty() {
                return Err("请指定集合名".into());
            }
            client
                .database(&current_db)
                .create_collection(&target_coll)
                .await
                .map_err(|e| format!("创建 MongoDB 集合失败: {e}"))?;
            last_result = exec_result(1);
            continue;
        }

        let q = parse_mongo_query(text)?;
        let coll = client
            .database(&current_db)
            .collection::<mongodb::bson::Document>(&q.collection);
        if q.count_only {
            let n = coll
                .count_documents(q.filter)
                .await
                .map_err(|e| format!("MongoDB count 失败: {e}"))?;
            last_result = query_result(vec!["cnt".into()], vec![vec![n.to_string()]], false);
            continue;
        }
        let mut cursor = coll
            .find(q.filter)
            .skip(q.skip)
            .limit(q.limit)
            .await
            .map_err(|e| format!("查询 MongoDB 失败: {e}"))?;
        let mut docs = Vec::new();
        while let Some(doc) = cursor
            .try_next()
            .await
            .map_err(|e| format!("读取 MongoDB 文档失败: {e}"))?
        {
            docs.push(doc);
            if docs.len() > crate::database::types::MAX_QUERY_ROWS {
                break;
            }
        }
        last_result = mongo_docs_to_result(docs);
    }

    Ok(last_result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mongo_ids_preserve_type() {
        use mongodb::bson::{doc, oid::ObjectId};
        let id = ObjectId::new();
        let result = super::mongo_docs_to_result(vec![doc! {"_id":id}, doc! {"_id":id.to_hex()}]);
        let keys = result.mongo_ids.unwrap();
        assert!(!keys[0].is_empty());
        assert_ne!(keys[0], keys[1]);
    }

    #[test]
    fn mongo_normalizes_js_objects_and_splits_statements() {
        let script = r#"
            // 创建用户集合
            db.createCollection('users', {
                validator: {
                    $jsonSchema: {
                        bsonType: 'object',
                        required: ['username', 'email'],
                    }
                }
            });
            db.users.insertOne({
                username: 'alice',
                age: 22,
                created_at: new Date(),
            });
        "#;
        let stmts = split_mongo_statements(script);
        assert_eq!(stmts.len(), 2);
        let doc =
            parse_json_doc("{ username: 'alice', age: 22, created_at: new Date(), }").unwrap();
        assert_eq!(doc.get_str("username").unwrap(), "alice");
        assert_eq!(doc.get_i64("age").unwrap(), 22);
        assert!(doc.get_str("created_at").is_ok());
    }
}
