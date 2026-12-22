use super::CA_CN;
use crate::settings::app_data_dir;
use crate::win_process::sys_cmd;
use hudsucker::rcgen::{
    BasicConstraints, CertificateParams, DistinguishedName, DnType, IsCa, KeyIdMethod, KeyPair,
    KeyUsagePurpose,
};
use std::path::PathBuf;

pub(super) fn mitm_dir() -> PathBuf {
    app_data_dir().join("mitm")
}

pub(super) fn ca_paths() -> (PathBuf, PathBuf, PathBuf) {
    let dir = mitm_dir();
    (dir.join("ca.pem"), dir.join("ca.key"), dir.join("ca.cer"))
}

pub(super) fn ca_version_path() -> PathBuf {
    mitm_dir().join("ca.version")
}

pub(super) fn ensure_ca() -> Result<(String, String, PathBuf), String> {
    let dir = mitm_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建证书目录失败: {e}"))?;
    let (pem_path, key_path, cer_path) = ca_paths();
    let ver = std::fs::read_to_string(ca_version_path()).unwrap_or_default();
    if pem_path.exists() && key_path.exists() && ver.trim() == "2" {
        let pem = std::fs::read_to_string(&pem_path).map_err(|e| e.to_string())?;
        let key = std::fs::read_to_string(&key_path).map_err(|e| e.to_string())?;
        return Ok((pem, key, pem_path));
    }
    let key_pair = KeyPair::generate().map_err(|e| format!("生成 CA 密钥失败: {e}"))?;
    let mut params = CertificateParams::default();
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.key_identifier_method = KeyIdMethod::Sha256;
    params.not_before = time::OffsetDateTime::now_utc() - time::Duration::days(1);
    params.not_after = time::OffsetDateTime::now_utc() + time::Duration::days(3650);
    params.key_usages = vec![
        KeyUsagePurpose::DigitalSignature,
        KeyUsagePurpose::KeyCertSign,
        KeyUsagePurpose::CrlSign,
    ];
    let mut dn = DistinguishedName::new();
    dn.push(DnType::CommonName, CA_CN);
    dn.push(DnType::OrganizationName, "Xboard");
    params.distinguished_name = dn;
    let cert = params
        .self_signed(&key_pair)
        .map_err(|e| format!("签发 CA 失败: {e}"))?;
    let pem = cert.pem();
    let key = key_pair.serialize_pem();
    std::fs::write(&pem_path, &pem).map_err(|e| e.to_string())?;
    std::fs::write(&key_path, &key).map_err(|e| e.to_string())?;
    std::fs::write(&cer_path, cert.der().as_ref()).map_err(|e| e.to_string())?;
    std::fs::write(ca_version_path(), "2").map_err(|e| e.to_string())?;
    Ok((pem, key, pem_path))
}

pub(super) fn is_fake_or_loop_ip(ip: &str) -> bool {
    ip == "127.0.0.1"
        || ip == "0.0.0.0"
        || ip.starts_with("198.18.")
        || ip.starts_with("198.19.")
}

pub(super) fn lan_ip() -> String {
    #[cfg(target_os = "macos")]
    {
        for iface in ["en0", "en1", "en2"] {
            if let Ok(out) = sys_cmd("ipconfig").args(["getifaddr", iface]).output() {
                if out.status.success() {
                    let ip = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if !ip.is_empty() && !is_fake_or_loop_ip(&ip) {
                        return ip;
                    }
                }
            }
        }
    }
    std::net::UdpSocket::bind("0.0.0.0:0")
        .ok()
        .and_then(|s| {
            s.connect("1.1.1.1:80").ok()?;
            Some(s.local_addr().ok()?.ip().to_string())
        })
        .filter(|ip| !is_fake_or_loop_ip(ip))
        .unwrap_or_else(|| "127.0.0.1".into())
}

pub(super) fn ca_ssl_trusted() -> bool {
    let (pem_path, _, _) = ca_paths();
    if !pem_path.exists() {
        return false;
    }
    #[cfg(target_os = "macos")]
    {
        sys_cmd("security")
            .args(["verify-cert", "-p", "ssl", "-c"])
            .arg(&pem_path)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
    #[cfg(target_os = "windows")]
    {
        sys_cmd("certutil")
            .args(["-user", "-store", "Root", CA_CN])
            .output()
            .map(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).contains(CA_CN))
            .unwrap_or(false)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        false
    }
}

pub(super) fn ca_installed() -> bool {
    if ca_ssl_trusted() {
        return true;
    }
    let (pem_path, _, cer_path) = ca_paths();
    #[cfg(target_os = "macos")]
    {
        let _ = &cer_path;
        sys_cmd("security")
            .args(["find-certificate", "-c", CA_CN])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
            || sys_cmd("security")
                .args(["verify-cert", "-c"])
                .arg(&pem_path)
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false)
    }
    #[cfg(target_os = "windows")]
    {
        let _ = (&pem_path, &cer_path);
        sys_cmd("certutil")
            .args(["-user", "-store", "Root", CA_CN])
            .output()
            .map(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).contains(CA_CN))
            .unwrap_or(false)
            || sys_cmd("certutil")
                .args(["-user", "-verifystore", "Root"])
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).contains(CA_CN))
                .unwrap_or(false)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = (pem_path, cer_path);
        false
    }
}

