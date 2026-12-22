use super::*;

pub(super) async fn xunlei_list(share: &Share, parent: &str, credential: &str, cached: &str) -> Result<PanList, String> {
    let drive = drive("xunlei")?;
    let (token, captcha) = xl_cred(credential);
    if token.is_empty() {
        return Err("迅雷需要填写网页版 pan token。第二行或竖线后面填验证码 token，本工具不会自动过验证码".into());
    }
    let client = api_client(drive.ua)?;
    let device = xunlei_device();
    let mut pass_token = cached.trim().to_string();
    let is_root = parent.is_empty();
    if !is_root && pass_token.is_empty() {
        pass_token = xunlei_prime(&client, &drive, share, &token, &captcha, &device).await?;
    }
    let mut files = Vec::new();
    let mut page_token = String::new();
    let mut truncated = false;
    for page in 0..10 {
        let path = if is_root { "/drive/v1/share" } else { "/drive/v1/share/detail" };
        let mut req = client
            .get(format!("{}{path}", drive.api))
            .header("Authorization", format!("Bearer {token}"))
            .header("Referer", drive.referer)
            .header("Origin", drive.origin)
            .header("Accept", "application/json")
            .header("x-device-id", &device)
            .query(&[
                ("share_id", share.share_id.as_str()),
                ("limit", "100"),
                ("page_token", page_token.as_str()),
                ("device_id", device.as_str()),
                ("client_id", XL_CLIENT_ID),
            ]);
        if !captcha.is_empty() {
            req = req.header("x-captcha-token", &captcha);
        }
        if is_root {
            req = req.query(&[("pass_code", share.passcode.as_str())]);
        } else {
            req = req.query(&[("parent_id", parent), ("pass_code_token", pass_token.as_str())]);
        }
        let v = read_json(req.send().await.map_err(|e| format!("读取迅雷分享失败: {e}"))?).await?;
        if is_root {
            let status = text_of(&v, "share_status");
            match status.as_str() {
                "PASS_CODE_EMPTY" | "PASS_CODE_NEED" => {
                    return Err("这个迅雷分享需要提取码".into());
                }
                "PASS_CODE_ERROR" => return Err("迅雷提取码不正确".into()),
                _ => {}
            }
            let got = text_of(&v, "pass_code_token");
            if !got.is_empty() {
                pass_token = got;
            }
        }
        let list = v.get("files").or_else(|| v.get("list")).and_then(|x| x.as_array());
        let Some(list) = list else {
            let msg = message_of(&v);
            let hint = if msg.to_ascii_lowercase().contains("captcha") {
                "。请在迅雷网页完成验证后，把 captcha token 贴到第二行"
            } else {
                ""
            };
            return Err(format!("读取迅雷分享失败：{msg}{hint}"));
        };
        if list.is_empty() {
            break;
        }
        for it in list {
            let kind = text_of(it, "kind");
            files.push(PanFile {
                id: text_of(it, "id"),
                name: text_of(it, "name"),
                size: num_of(it, "size"),
                is_dir: kind.to_ascii_lowercase().contains("folder"),
                token: String::new(),
            });
        }
        page_token = text_of(&v, "next_page_token");
        if page_token.is_empty() {
            break;
        }
        if page == 9 {
            truncated = true;
        }
    }
    Ok(PanList {
        kind: "xunlei".into(),
        share_id: share.share_id.clone(),
        pass_token,
        parent_id: parent.to_string(),
        files,
        truncated,
    })
}

pub(super) async fn xunlei_prime(
    client: &reqwest::Client,
    drive: &Drive,
    share: &Share,
    token: &str,
    captcha: &str,
    device: &str,
) -> Result<String, String> {
    let mut req = client
        .get(format!("{}/drive/v1/share", drive.api))
        .header("Authorization", format!("Bearer {token}"))
        .header("Referer", drive.referer)
        .header("Origin", drive.origin)
        .header("x-device-id", device)
        .query(&[
            ("share_id", share.share_id.as_str()),
            ("pass_code", share.passcode.as_str()),
            ("limit", "1"),
            ("device_id", device),
            ("client_id", XL_CLIENT_ID),
        ]);
    if !captcha.is_empty() {
        req = req.header("x-captcha-token", captcha);
    }
    let v = read_json(req.send().await.map_err(|e| format!("读取迅雷分享失败: {e}"))?).await?;
    let token = text_of(&v, "pass_code_token");
    if token.is_empty() {
        return Err("没有拿到迅雷分享凭证，请检查提取码和登录令牌".into());
    }
    Ok(token)
}

pub(super) async fn xunlei_link(
    client: &reqwest::Client,
    drive: &Drive,
    share: &Share,
    pass_token: &str,
    token: &str,
    captcha: &str,
    device: &str,
    file: &PanFile,
) -> Result<(String, String), String> {
    let mut req = client
        .post(format!("{}/drive/v1/share/restore", drive.api))
        .header("Authorization", format!("Bearer {token}"))
        .header("Referer", drive.referer)
        .header("Origin", drive.origin)
        .header("Content-Type", "application/json")
        .header("x-device-id", device)
        .json(&json!({
            "share_id": share.share_id,
            "pass_code": share.passcode,
            "pass_code_token": pass_token,
            "parent_id": "",
            "ancestor_ids": [],
            "file_ids": [file.id],
            "specify_parent_id": false,
        }));
    if !captcha.is_empty() {
        req = req.header("x-captcha-token", captcha);
    }
    let v = read_json(req.send().await.map_err(|e| format!("迅雷转存失败: {e}"))?).await?;
    let new_id = xunlei_restored_id(&v, &file.id);
    if new_id.is_empty() {
        let msg = message_of(&v);
        let hint = if msg.to_ascii_lowercase().contains("captcha") {
            "请在迅雷网页完成验证，并把 captcha token 贴到第二行。"
        } else {
            "迅雷分享不能直接取直链，转存也没有返回新文件。"
        };
        return Err(format!("{hint}{msg}"));
    }
    let mut info = client
        .get(format!("{}/drive/v1/files/{}", drive.api, urlencoding_id(&new_id)))
        .header("Authorization", format!("Bearer {token}"))
        .header("Referer", drive.referer)
        .header("Origin", drive.origin)
        .header("x-device-id", device)
        .query(&[("device_id", device), ("client_id", XL_CLIENT_ID)]);
    if !captcha.is_empty() {
        info = info.header("x-captcha-token", captcha);
    }
    let meta = read_json(info.send().await.map_err(|e| format!("读取迅雷文件失败: {e}"))?).await?;
    let url = text_of(&meta, "web_content_link");
    if url.is_empty() {
        return Err("迅雷没有返回下载地址".into());
    }
    Ok((url, new_id))
}

pub(super) fn urlencoding_id(id: &str) -> String {
    let mut out = String::new();
    for b in id.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub(super) fn xunlei_restored_id(v: &Value, old_id: &str) -> String {
    if let Some(trace) = v.pointer("/params/trace_file_ids").and_then(|x| x.as_str()) {
        if let Ok(map) = serde_json::from_str::<Value>(trace) {
            let id = text_of(&map, old_id);
            if !id.is_empty() {
                return id;
            }
        }
    }
    for key in ["recycle_files", "restore_files", "files"] {
        if let Some(arr) = v.get(key).and_then(|x| x.as_array()) {
            if let Some(first) = arr.first() {
                let id = text_of(first, "id");
                if !id.is_empty() {
                    return id;
                }
            }
        }
    }
    text_of(v, "file_id")
}

pub(super) async fn xunlei_delete(
    client: &reqwest::Client,
    drive: &Drive,
    token: &str,
    captcha: &str,
    device: &str,
    file_id: &str,
) {
    let mut req = client
        .post(format!("{}/drive/v1/files:batchDelete", drive.api))
        .header("Authorization", format!("Bearer {token}"))
        .header("Referer", drive.referer)
        .header("Origin", drive.origin)
        .header("Content-Type", "application/json")
        .header("x-device-id", device)
        .json(&json!({ "ids": [file_id], "space": "" }));
    if !captcha.is_empty() {
        req = req.header("x-captcha-token", captcha);
    }
    let _ = req.send().await;
}

