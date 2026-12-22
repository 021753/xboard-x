use super::*;

pub(super) async fn aliyun_list(share: &Share, parent: &str, cached: &str) -> Result<PanList, String> {
    let drive = drive("aliyun")?;
    let client = api_client(drive.ua)?;
    let token = if cached.trim().is_empty() {
        aliyun_share_token(&client, &drive, &share.share_id, &share.passcode).await?
    } else {
        cached.trim().to_string()
    };
    let mut files = Vec::new();
    let mut marker = String::new();
    let mut truncated = false;
    for page in 0..10 {
        let v = read_json(
            client
                .post(format!("{}/adrive/v2/file/list_by_share", drive.api))
                .header("Referer", drive.referer)
                .header("Origin", drive.origin)
                .header("Accept", "application/json")
                .header("Content-Type", "application/json")
                .header("x-share-token", &token)
                .header("x-canary", "client=web,app=adrive,version=v6.8.12")
                .json(&json!({
                    "share_id": share.share_id,
                    "parent_file_id": parent,
                    "limit": 100,
                    "marker": marker,
                    "order_by": "name",
                    "order_direction": "ASC",
                }))
                .send()
                .await
                .map_err(|e| format!("读取阿里云盘分享失败: {e}"))?,
        )
        .await?;
        ensure_ok(&v, "读取阿里云盘分享")?;
        let items = v.get("items").and_then(|x| x.as_array()).cloned().unwrap_or_default();
        if items.is_empty() {
            break;
        }
        for it in &items {
            let kind = text_of(it, "type");
            files.push(PanFile {
                id: text_of(it, "file_id"),
                name: text_of(it, "name"),
                size: num_of(it, "size"),
                is_dir: kind == "folder",
                token: String::new(),
            });
        }
        marker = text_of(&v, "next_marker");
        if marker.is_empty() {
            break;
        }
        if page == 9 {
            truncated = true;
        }
    }
    Ok(PanList {
        kind: "aliyun".into(),
        share_id: share.share_id.clone(),
        pass_token: token,
        parent_id: parent.to_string(),
        files,
        truncated,
    })
}

pub(super) async fn aliyun_share_token(
    client: &reqwest::Client,
    drive: &Drive,
    share_id: &str,
    passcode: &str,
) -> Result<String, String> {
    let v = read_json(
        client
            .post(format!("{}/v2/share_link/get_share_token", drive.api))
            .header("Referer", drive.referer)
            .header("Origin", drive.origin)
            .header("Accept", "application/json")
            .header("Content-Type", "application/json")
            .json(&json!({ "share_id": share_id, "share_pwd": passcode }))
            .send()
            .await
            .map_err(|e| format!("获取阿里云盘分享凭证失败: {e}"))?,
    )
    .await?;
    ensure_ok(&v, "获取阿里云盘分享凭证")?;
    let token = text_of(&v, "share_token");
    if token.is_empty() {
        return Err("没有拿到阿里云盘分享凭证，请检查链接和提取码".into());
    }
    Ok(token)
}

pub(super) async fn aliyun_access(client: &reqwest::Client, drive: &Drive, refresh: &str) -> Result<(String, String), String> {
    let refresh = refresh.trim();
    if refresh.is_empty() {
        return Ok((String::new(), String::new()));
    }
    let v = read_json(
        client
            .post(format!("{}/v2/account/token", drive.api))
            .header("Referer", drive.referer)
            .header("Origin", drive.origin)
            .header("Content-Type", "application/json")
            .json(&json!({ "grant_type": "refresh_token", "refresh_token": refresh }))
            .send()
            .await
            .map_err(|e| format!("刷新阿里云盘登录失败: {e}"))?,
    )
    .await?;
    let access = text_of(&v, "access_token");
    let next = text_of(&v, "refresh_token");
    if access.is_empty() {
        return Err("阿里云盘 refresh_token 无效".into());
    }
    Ok((access, if next.is_empty() { refresh.to_string() } else { next }))
}

pub(super) async fn aliyun_link(
    client: &reqwest::Client,
    drive: &Drive,
    share: &Share,
    share_token: &str,
    access: &str,
    file: &PanFile,
) -> Result<String, String> {
    let mut req = client
        .post(format!("{}/v2/file/get_share_link_download_url", drive.api))
        .header("Referer", drive.referer)
        .header("Origin", drive.origin)
        .header("Accept", "application/json")
        .header("Content-Type", "application/json")
        .header("x-share-token", share_token)
        .header("x-canary", "client=web,app=adrive,version=v6.8.12")
        .json(&json!({
            "share_id": share.share_id,
            "file_id": file.id,
            "expire_sec": 14400,
        }));
    if !access.is_empty() {
        req = req.header("Authorization", format!("Bearer {access}"));
    }
    let resp = req.send().await.map_err(|e| format!("获取阿里云盘直链失败: {e}"))?;
    let status = resp.status();
    if status.as_u16() == 410 || status.as_u16() == 404 {
        return Err("阿里云盘没有给出免转存直链。这个分享可能不允许直接下载，或登录已失效".into());
    }
    let v = read_json(resp).await?;
    ensure_ok(&v, "获取阿里云盘直链")?;
    let url = text_of(&v, "url");
    let url = if url.is_empty() { text_of(&v, "download_url") } else { url };
    if url.is_empty() {
        return Err("阿里云盘没有返回下载地址".into());
    }
    Ok(url)
}

