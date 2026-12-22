use super::*;

pub(super) async fn quark_list(share: &Share, parent: &str, credential: &str, cached: &str) -> Result<PanList, String> {
    let drive = drive(&share.kind)?;
    let cookie = cookie_header(credential);
    if cookie.is_empty() {
        return Err("夸克和 UC 需要填写登录 Cookie，里面要有 __puus".into());
    }
    let client = api_client(drive.ua)?;
    let stoken = if cached.trim().is_empty() {
        quark_stoken(&client, &drive, &cookie, &share.share_id, &share.passcode).await?
    } else {
        cached.trim().to_string()
    };
    let mut files = Vec::new();
    let mut truncated = false;
    for page in 1..=20 {
        let page_no = page.to_string();
        let mut req = client
            .get(format!("{}/1/clouddrive/share/sharepage/detail", drive.api))
            .header("Cookie", &cookie)
            .header("Referer", drive.referer)
            .header("Origin", drive.origin)
            .header("Accept", "application/json")
            .query(&[
                ("pr", drive.pr),
                ("fr", "pc"),
                ("sys", "win32"),
                ("ve", drive.ve),
                ("pwd_id", share.share_id.as_str()),
                ("stoken", stoken.as_str()),
                ("pdir_fid", parent),
                ("force", "0"),
                ("_page", page_no.as_str()),
                ("_size", "50"),
                ("_fetch_total", "1"),
                ("_fetch_share", "0"),
                ("ver", "2"),
            ]);
        if drive.kind == "uc" {
            let csrf = cookie_value(&cookie, "ctoken");
            if !csrf.is_empty() {
                req = req.header("x-csrf-token", csrf);
            }
        }
        let resp = req.send().await.map_err(|e| format!("读取分享失败: {e}"))?;
        let v = read_json(resp).await?;
        ensure_ok(&v, "读取分享")?;
        let list = v.pointer("/data/list").and_then(|x| x.as_array()).cloned().unwrap_or_default();
        if list.is_empty() {
            break;
        }
        for it in &list {
            files.push(quark_file(it));
        }
        let total = num_of(v.pointer("/metadata").unwrap_or(&Value::Null), "_total");
        let meta_total = v.pointer("/metadata/_total").and_then(|n| n.as_u64()).unwrap_or(total);
        if meta_total > 0 && files.len() as u64 >= meta_total {
            break;
        }
        if page == 20 && list.len() == 50 {
            truncated = true;
        }
    }
    Ok(PanList {
        kind: drive.kind.into(),
        share_id: share.share_id.clone(),
        pass_token: stoken,
        parent_id: parent.to_string(),
        files,
        truncated,
    })
}

pub(super) fn quark_file(v: &Value) -> PanFile {
    let is_dir = v.get("dir").and_then(|x| x.as_bool()).unwrap_or(false)
        || v.get("file").and_then(|x| x.as_bool()) == Some(false);
    PanFile {
        id: text_of(v, "fid"),
        name: text_of(v, "file_name"),
        size: num_of(v, "size"),
        is_dir,
        token: text_of(v, "share_fid_token"),
    }
}

pub(super) async fn quark_stoken(
    client: &reqwest::Client,
    drive: &Drive,
    cookie: &str,
    share_id: &str,
    passcode: &str,
) -> Result<String, String> {
    let mut req = client
        .post(format!("{}/1/clouddrive/share/sharepage/token", drive.api))
        .header("Cookie", cookie)
        .header("Referer", drive.referer)
        .header("Origin", drive.origin)
        .header("Accept", "application/json")
        .header("Content-Type", "application/json")
        .query(&[("pr", drive.pr), ("fr", "pc"), ("sys", "win32"), ("ve", drive.ve)])
        .json(&json!({ "pwd_id": share_id, "passcode": passcode }));
    if drive.kind == "uc" {
        let csrf = cookie_value(cookie, "ctoken");
        if !csrf.is_empty() {
            req = req.header("x-csrf-token", csrf);
        }
        req = req.header(
            "Sec-Ch-Ua",
            "\"Not=A?Brand\";v=\"99\", \"Chromium\";v=\"100\", \"Google Chrome\";v=\"100\"",
        );
    }
    let v = read_json(req.send().await.map_err(|e| format!("获取分享凭证失败: {e}"))?).await?;
    ensure_ok(&v, "获取分享凭证")?;
    let stoken = v.pointer("/data/stoken").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
    if stoken.is_empty() {
        return Err("没有拿到分享凭证，请检查链接、提取码和 Cookie".into());
    }
    Ok(stoken)
}

pub(super) async fn quark_link(
    client: &reqwest::Client,
    drive: &Drive,
    cookie: &str,
    share: &Share,
    stoken: &str,
    file: &PanFile,
) -> Result<String, String> {
    let body = json!({
        "fids": [file.id],
        "fids_token": [file.token],
        "pwd_id": share.share_id,
        "stoken": stoken,
    });
    let mut last = String::new();
    for entry in ["ft", ""] {
        let mut pairs = vec![
            ("pr", drive.pr),
            ("fr", "pc"),
            ("sys", "win32"),
            ("ve", drive.ve),
        ];
        if !entry.is_empty() {
            pairs.push(("entry", entry));
        }
        let mut req = client
            .post(format!("{}/1/clouddrive/file/download", drive.api))
            .header("Cookie", cookie)
            .header("Referer", drive.referer)
            .header("Origin", drive.origin)
            .header("Accept", "application/json")
            .header("Content-Type", "application/json")
            .query(&pairs)
            .json(&body);
        if drive.kind == "uc" {
            let csrf = cookie_value(cookie, "ctoken");
            if !csrf.is_empty() {
                req = req.header("x-csrf-token", csrf);
            }
        }
        let v = read_json(req.send().await.map_err(|e| format!("获取直链失败: {e}"))?).await?;
        if let Err(err) = ensure_ok(&v, "获取直链") {
            last = err;
            continue;
        }
        if let Some(url) = download_url(v.get("data").unwrap_or(&Value::Null)) {
            return Ok(url);
        }
        last = "分享没有返回下载地址".into();
    }
    Err(if last.is_empty() { "获取直链失败".into() } else { last })
}

pub(super) fn download_url(data: &Value) -> Option<String> {
    if let Some(arr) = data.as_array() {
        for it in arr {
            if let Some(url) = it.get("download_url").and_then(|x| x.as_str()) {
                if !url.is_empty() {
                    return Some(url.to_string());
                }
            }
        }
    }
    data.get("download_url")
        .and_then(|x| x.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
}

