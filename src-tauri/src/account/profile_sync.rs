use super::client::request_json;
use super::profiles::{current_owner, load_owned, save_owned, ConnectionProfile as Profile};
use crate::{
    crypto::{local_decrypt, local_encrypt, seal, sync_key, unseal},
    settings::{get_setting, open_app_db},
};
use reqwest::Method;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

type Profiles = BTreeMap<String, Profile>;
static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Deserialize)]
struct Snapshot {
    owner: String,
    revision: String,
    marker: Option<String>,
    profiles: Vec<Profile>,
}

#[derive(Serialize, Deserialize, Default)]
struct Marker {
    deleted: BTreeSet<String>,
    ids: BTreeSet<String>,
}

fn local(conn: &Connection, owner: &str) -> Result<Profiles, String> {
    let b = load_owned(conn, owner)?;
    let profiles: Profiles = b
        .mysql
        .into_iter()
        .chain(b.redis)
        .chain(b.extra)
        .chain(b.ftp)
        .map(|p| (p.id.clone(), p))
        .collect();
    if profiles.values().any(|p| {
        p.password.starts_with("enc:v1:")
            || p.database
                .as_deref()
                .is_some_and(|d| d.starts_with("enc:v1:"))
    }) {
        return Err("本机凭据未能解密，已暂停连接同步".into());
    }
    Ok(profiles)
}

fn merge(
    base: &Profiles,
    local: &Profiles,
    remote: &Profiles,
    deleted: &mut BTreeSet<String>,
) -> Result<Profiles, String> {
    let mut result = Profiles::new();
    let ids: BTreeSet<_> = base
        .keys()
        .chain(local.keys())
        .chain(remote.keys())
        .collect();
    for id in ids {
        let (b, l, r) = (base.get(id), local.get(id), remote.get(id));
        let chosen = if l == r || l == b {
            r
        } else if r == b && !deleted.contains(id) {
            l
        } else {
            return Err(format!(
                "连接「{}」存在修改或删除冲突，两端均已保留，请核对后重试",
                l.or(r).unwrap().name
            ));
        };
        if let Some(p) = chosen {
            result.insert(id.clone(), p.clone());
        } else {
            deleted.insert(id.clone());
        }
    }
    Ok(result)
}

fn encode(key: &[u8; 32], p: &Profile) -> Result<Profile, String> {
    let mut wire = p.clone();
    wire.database = None;
    wire.password = seal(key, &serde_json::to_string(p).map_err(|e| e.to_string())?)?;
    Ok(wire)
}

fn decode(key: &[u8; 32], wire: Profile) -> Result<Profile, String> {
    let p: Profile =
        serde_json::from_str(&unseal(key, &wire.password)?).map_err(|e| e.to_string())?;
    if p.id != wire.id {
        return Err("密文与连接不匹配".into());
    }
    Ok(p)
}

#[tauri::command]
pub async fn sync_profiles(
    token: String,
    owner: String,
    passphrase: Option<String>,
) -> Result<usize, String> {
    let _guard = SERIAL.lock().await;
    if owner != current_owner() || owner == "local" {
        return Err("请先登录当前账号".into());
    }
    let key_slot = format!("sync:v2:key:{owner}");
    let base_slot = format!("sync:v2:base:{owner}");
    let key: [u8; 32] = if let Some(secret) = passphrase {
        if secret.trim().chars().count() < 12 {
            return Err("同步口令至少 12 位".into());
        }
        let id = owner.clone();
        tokio::task::spawn_blocking(move || sync_key(&id, &secret))
            .await
            .map_err(|e| e.to_string())?
    } else {
        let wrapped = get_setting(&key_slot)
            .ok_or("连接仅保存在本机，请在账号中心的数据模式中设置同步口令")?;
        serde_json::from_str(&local_decrypt(&wrapped)?).map_err(|e| e.to_string())?
    };
    let base: Profiles = match get_setting(&base_slot) {
        Some(v) => serde_json::from_str(&local_decrypt(&v)?).map_err(|e| e.to_string())?,
        None => Profiles::new(),
    };
    let before = local(&open_app_db()?, &owner)?;
    let snapshot: Snapshot =
        request_json(Method::GET, "/api/cloud/sync/pull?v=2", Some(&token), None).await?;
    if snapshot.owner != owner {
        return Err("同步账号不一致".into());
    }
    let mut marker: Marker = match &snapshot.marker {
        Some(m) => serde_json::from_str(&unseal(&key, m)?).map_err(|e| e.to_string())?,
        None if !base.is_empty() => return Err("服务器缺少同步版本，已停止同步".into()),
        None => Marker::default(),
    };
    let mut remote = Profiles::new();
    for wire in snapshot.profiles {
        let p = if snapshot.marker.is_some() {
            decode(&key, wire)?
        } else {
            wire
        };
        if remote.insert(p.id.clone(), p).is_some() {
            return Err("云端连接 ID 重复".into());
        }
    }
    if snapshot.marker.is_some() && marker.ids != remote.keys().cloned().collect() {
        return Err("云端连接列表不完整，同步已停止".into());
    }
    let merged = merge(&base, &before, &remote, &mut marker.deleted)?;
    if owner != current_owner() || local(&open_app_db()?, &owner)? != before {
        return Err("本地连接已变动，请重试".into());
    }
    if merged != remote || snapshot.marker.is_none() {
        marker.ids = merged.keys().cloned().collect();
        let encrypted = seal(
            &key,
            &serde_json::to_string(&marker).map_err(|e| e.to_string())?,
        )?;
        let profiles = merged
            .values()
            .map(|p| encode(&key, p))
            .collect::<Result<Vec<_>, _>>()?;
        let payload = json!({"owner":owner,"revision":snapshot.revision,"marker":encrypted,"profiles":profiles});
        let response: serde_json::Value = request_json(
            Method::POST,
            "/api/cloud/sync/push?v=2",
            Some(&token),
            Some(payload),
        )
        .await?;
        if response["count"].as_u64() != Some(merged.len() as u64) {
            return Err("同步条数不符，请重新同步".into());
        }
    }
    let mut conn = open_app_db()?;
    let tx = conn
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    if owner != current_owner() || local(&tx, &owner)? != before {
        return Err("本地连接已变动，请重试".into());
    }
    for id in before.keys().filter(|id| !merged.contains_key(*id)) {
        tx.execute(
            "DELETE FROM connection_profiles WHERE owner_id=? AND id=?",
            params![owner, id],
        )
        .map_err(|e| e.to_string())?;
    }
    for p in merged.values() {
        if before.get(&p.id) != Some(p) {
            save_owned(&tx, p, &owner)?;
        }
    }
    for (slot, value) in [
        (key_slot, serde_json::to_string(&key)),
        (base_slot, serde_json::to_string(&merged)),
    ] {
        let wrapped = local_encrypt(&value.map_err(|e| e.to_string())?)?;
        tx.execute(
            "INSERT OR REPLACE INTO app_settings(key,value) VALUES (?,?)",
            params![slot, wrapped],
        )
        .map_err(|e| e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(merged.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(id: &str) -> Profile {
        Profile {
            id: id.into(),
            profile_type: "mysql".into(),
            name: id.into(),
            host: "localhost".into(),
            port: 3306,
            username: "".into(),
            password: "test-secret".into(),
            database: Some("private".into()),
            redis_db: None,
        }
    }
    #[test]
    fn encrypted_profile_roundtrip() {
        let p = sample("a");
        let wire = encode(&[8; 32], &p).unwrap();
        assert!(wire.database.is_none() && wire.password.starts_with("e2ee:v2:"));
        assert!(decode(&[7; 32], wire.clone()).is_err());
        assert_eq!(decode(&[8; 32], wire).unwrap(), p);
    }
    #[test]
    fn sync_preserves_deletes_and_detects_conflicts() {
        let mut deleted = BTreeSet::new();
        let base = Profiles::from([("a".into(), sample("a"))]);
        let empty = Profiles::new();
        assert!(merge(&base, &base, &empty, &mut deleted)
            .unwrap()
            .is_empty());
        assert!(merge(&empty, &base, &empty, &mut deleted).is_err());
        let mut modified = base.clone();
        modified.get_mut("a").unwrap().name = "edited".into();
        assert!(merge(&base, &modified, &empty, &mut deleted).is_err());
        let other = Profiles::from([("b".into(), sample("b"))]);
        assert_eq!(
            merge(&empty, &base, &other, &mut BTreeSet::new())
                .unwrap()
                .len(),
            2
        );
    }
}
