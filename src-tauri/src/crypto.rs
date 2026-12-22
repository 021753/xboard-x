#![allow(dead_code)]
use crate::settings::{app_data_dir, get_setting, open_app_db, set_setting};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use parking_lot::Mutex;
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM, NONCE_LEN};
use ring::pbkdf2;
use ring::rand::{SecureRandom, SystemRandom};
use rusqlite::params;
use std::fs;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::LazyLock;

const LOCAL_PREFIX: &str = "enc:v1:";
static RNG: LazyLock<SystemRandom> = LazyLock::new(SystemRandom::new);
static LOCAL_KEY: LazyLock<Mutex<Option<[u8; 32]>>> = LazyLock::new(|| Mutex::new(None));


fn vault_key_path() -> PathBuf {
    app_data_dir().join("vault.key")
}

fn read_local_key_file(path: &PathBuf) -> Result<[u8; 32], String> {
    let raw = fs::read_to_string(path).map_err(|e| format!("读取本地密钥失败: {e}"))?;
    let decoded = B64
        .decode(raw.trim())
        .map_err(|e| format!("解析本地密钥失败: {e}"))?;
    if decoded.len() != 32 {
        return Err("本地密钥长度异常".into());
    }
    let mut arr = [0u8; 32];
    arr.copy_from_slice(&decoded);
    Ok(arr)
}

fn load_or_create_local_key() -> Result<[u8; 32], String> {
    let mut guard = LOCAL_KEY.lock();
    if let Some(k) = *guard {
        return Ok(k);
    }
    let path = vault_key_path();
    let key = if path.exists() {
        read_local_key_file(&path)?
    } else {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("创建密钥目录失败: {e}"))?;
        }
        let mut arr = [0u8; 32];
        RNG.fill(&mut arr)
            .map_err(|_| "生成本地随机密钥失败".to_string())?;
        let encoded = B64.encode(arr);
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut f) => {
                use std::io::Write;
                f.write_all(encoded.as_bytes())
                    .map_err(|e| format!("保存本地密钥失败: {e}"))?;
                let _ = f.sync_all();
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
                }
                arr
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                read_local_key_file(&path)?
            }
            Err(e) => return Err(format!("保存本地密钥失败: {e}")),
        }
    };
    *guard = Some(key);
    Ok(key)
}

fn aes_gcm_encrypt(key_bytes: &[u8; 32], prefix: &str, plaintext: &str) -> Result<String, String> {
    if plaintext.is_empty() {
        return Ok(String::new());
    }
    let mut nonce_bytes = [0u8; NONCE_LEN];
    RNG.fill(&mut nonce_bytes)
        .map_err(|_| "生成随机 Nonce 失败".to_string())?;
    let unbound = UnboundKey::new(&AES_256_GCM, key_bytes)
        .map_err(|_| "初始化加密密钥失败".to_string())?;
    let key = LessSafeKey::new(unbound);
    let mut in_out = plaintext.as_bytes().to_vec();
    key.seal_in_place_append_tag(
        Nonce::assume_unique_for_key(nonce_bytes),
        Aad::from(prefix.as_bytes()),
        &mut in_out,
    )
    .map_err(|_| "数据加密失败".to_string())?;
    let mut combined = Vec::with_capacity(NONCE_LEN + in_out.len());
    combined.extend_from_slice(&nonce_bytes);
    combined.extend_from_slice(&in_out);
    Ok(format!("{prefix}{}", B64.encode(combined)))
}

fn aes_gcm_decrypt(key_bytes: &[u8; 32], prefix: &str, encoded: &str) -> Result<String, String> {
    let Some(rest) = encoded.strip_prefix(prefix) else {
        return Ok(encoded.to_string());
    };
    let mut combined = B64
        .decode(rest.trim())
        .map_err(|_| "密文格式无效".to_string())?;
    if combined.len() <= NONCE_LEN {
        return Err("密文数据不完整".into());
    }
    let nonce_bytes: [u8; NONCE_LEN] = combined[..NONCE_LEN]
        .try_into()
        .map_err(|_| "Nonce 长度无效".to_string())?;
    let ct = &mut combined[NONCE_LEN..];
    let unbound = UnboundKey::new(&AES_256_GCM, key_bytes)
        .map_err(|_| "初始化解密密钥失败".to_string())?;
    let key = LessSafeKey::new(unbound);
    let plain = key
        .open_in_place(
            Nonce::assume_unique_for_key(nonce_bytes),
            Aad::from(prefix.as_bytes()),
            ct,
        )
        .map_err(|_| "数据解密失败（密钥不匹配或数据被篡改）".to_string())?;
    String::from_utf8(plain.to_vec()).map_err(|_| "解密结果不是有效 UTF-8".to_string())
}

/// 使用本机主密钥加密敏感字符串（若已加密则不重复加密）
pub fn local_encrypt(plaintext: &str) -> Result<String, String> {
    if plaintext.is_empty() || plaintext.starts_with(LOCAL_PREFIX) {
        return Ok(plaintext.to_string());
    }
    let key = load_or_create_local_key()?;
    aes_gcm_encrypt(&key, LOCAL_PREFIX, plaintext)
}

/// 使用本机主密钥解密敏感字符串（兼容历史明文）
pub fn local_decrypt(value: &str) -> Result<String, String> {
    if !value.starts_with(LOCAL_PREFIX) {
        return Ok(value.to_string());
    }
    let key = load_or_create_local_key()?;
    aes_gcm_decrypt(&key, LOCAL_PREFIX, value)
}

pub(crate) fn sync_key(owner: &str, passphrase: &str) -> [u8; 32] {
    let mut key = [0; 32];
    pbkdf2::derive(pbkdf2::PBKDF2_HMAC_SHA256, NonZeroU32::new(600_000).unwrap(),
        format!("xboard:sync:v2:{owner}").as_bytes(), passphrase.as_bytes(), &mut key);
    key
}

pub(crate) fn seal(key: &[u8; 32], value: &str) -> Result<String, String> {
    aes_gcm_encrypt(key, "e2ee:v2:", value)
}

pub(crate) fn unseal(key: &[u8; 32], value: &str) -> Result<String, String> {
    if !value.starts_with("e2ee:v2:") { return Err("连接密文格式有误".into()); }
    aes_gcm_decrypt(key, "e2ee:v2:", value)
}

fn vault_db_key(key: &str) -> Result<String, String> {
    let trimmed = key.trim();
    if trimmed.is_empty()
        || trimmed.len() > 64
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':' | '.'))
    {
        return Err("保险库键名无效".into());
    }
    Ok(format!("vault:kv:{trimmed}"))
}

#[tauri::command]
pub fn vault_get(key: String) -> Result<Option<String>, String> {
    let db_key = vault_db_key(&key)?;
    match get_setting(&db_key) {
        Some(raw) => Ok(Some(local_decrypt(&raw)?)),
        None => Ok(None),
    }
}

#[tauri::command]
pub fn vault_set(key: String, value: String) -> Result<(), String> {
    let db_key = vault_db_key(&key)?;
    let encrypted = local_encrypt(&value)?;
    set_setting(&db_key, &encrypted)
}

#[tauri::command]
pub fn vault_remove(key: String) -> Result<(), String> {
    let db_key = vault_db_key(&key)?;
    let conn = open_app_db()?;
    conn.execute("DELETE FROM app_settings WHERE key = ?1", params![db_key])
        .map_err(|e| format!("删除安全项失败: {e}"))?;
    Ok(())
}
