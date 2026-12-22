//! Resolve bundled packages separately from platform-specific cloud overrides.
#[derive(Clone, Copy)]
pub(super) enum Target {
    Mac(bool), // Apple Silicon
    Windows,
    Other,
}

pub(super) fn current() -> Target {
    if cfg!(target_os = "macos") {
        Target::Mac(cfg!(target_arch = "aarch64"))
    } else if cfg!(windows) {
        Target::Windows
    } else {
        Target::Other
    }
}

impl Target {
    pub(super) fn accepts(self, url: &str) -> bool {
        let path = url
            .split(['?', '#'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if !path.starts_with("https://") && !path.starts_with("http://") {
            return false;
        }
        let has = |words: &[&str]| words.iter().any(|w| path.contains(w));
        if has(&["-linux", "/linux", "_linux"]) {
            return matches!(self, Self::Other);
        }
        match self {
            Self::Mac(arm) => {
                !has(&[
                    "windows",
                    "win32",
                    "win64",
                    "winx64",
                    "-win-x64",
                    "/win-x64",
                    "_win-x64",
                    "win_x64",
                    "-win-arm",
                    "/win-arm",
                    "_win-arm",
                    "mingit",
                    "msvc",
                    "strawberry-perl",
                    "rubyinstaller",
                    "embed-amd64",
                ]) && !path.ends_with(".exe")
                    && !path.ends_with(".msi")
                    && !(arm && has(&["-x64", "_x64", "x86_64", "amd64"]))
                    && !(!arm && has(&["arm64", "aarch64"]))
            }
            Self::Windows => !has(&[
                "darwin",
                "macos",
                "-mac-",
                "_mac_",
                "-osx-",
                "generic-unix",
                "/mac/",
                "/osx/",
                "-unix.tar",
                "apple-darwin",
            ]),
            Self::Other => true,
        }
    }

    pub(super) fn bundled(self, id: &str, v: &str, win: &str) -> Option<String> {
        let Self::Mac(arm) = self else {
            if matches!(self, Self::Windows) && id == "frankenphp" {
                return None;
            }
            return Some(win.to_owned());
        };
        let cpu = if arm { "aarch64" } else { "x86_64" };
        let arch = if arm { "arm64" } else { "x64" };
        let go = if arm { "arm64" } else { "amd64" };
        let gh = "https://github.com";
        Some(match id {
            "caddy" => format!("{gh}/caddyserver/caddy/releases/download/v{v}/caddy_{v}_mac_{go}.tar.gz"),
            "frankenphp" => format!("{gh}/php/frankenphp/releases/download/v{v}/frankenphp-mac-{}", if arm {"arm64"} else {"x86_64"}),
            "http-serve" => format!("{gh}/svenstaro/miniserve/releases/download/v{v}/miniserve-{v}-{cpu}-apple-darwin"),
            "tomcat" => win.replace("-windows-x64.zip", ".tar.gz"),
            "postgresql" => {
                let tag = if v.matches('.').count() == 1 { format!("{v}.0") } else { v.into() };
                format!("{gh}/theseus-rs/postgresql-binaries/releases/download/{tag}/postgresql-{tag}-{cpu}-apple-darwin.tar.gz")
            }
            "mongodb" => format!("https://fastdl.mongodb.org/osx/mongodb-macos-{}-{v}.tgz",if arm {"arm64"} else {"x86_64"}),
            "neo4j" => format!("https://dist.neo4j.org/neo4j-community-{v}-unix.tar.gz"),
            "qdrant" => format!("{gh}/qdrant/qdrant/releases/download/v{v}/qdrant-{cpu}-apple-darwin.tar.gz"),
            "rabbitmq" => format!("{gh}/rabbitmq/rabbitmq-server/releases/download/v{v}/rabbitmq-server-generic-unix-{v}.tar.xz"),
            "node" => format!("https://nodejs.org/dist/v{v}/node-v{v}-darwin-{arch}.tar.gz"),
            "golang" => format!("https://go.dev/dl/go{v}.darwin-{go}.tar.gz"),
            "bun" => format!("{gh}/oven-sh/bun/releases/download/bun-v{v}/bun-darwin-{arch}.zip"),
            "deno" => format!("{gh}/denoland/deno/releases/download/v{v}/deno-{cpu}-apple-darwin.zip"),
            "dotnet" => format!("https://builds.dotnet.microsoft.com/dotnet/Sdk/{v}/dotnet-sdk-{v}-osx-{arch}.tar.gz"),
            "flutter" => format!("https://storage.googleapis.com/flutter_infra_release/releases/stable/macos/flutter_macos_{}{v}-stable.zip", if arm {"arm64_"} else {""}),
            "rust" => format!("https://static.rust-lang.org/rustup/dist/{cpu}-apple-darwin/rustup-init"),
            "zig" => format!("https://ziglang.org/download/{v}/zig-macos-{cpu}-{v}.tar.xz"),
            "gradle" => win.into(),
            "minio" => win.replace("windows-amd64", &format!("darwin-{go}")).replace("minio.exe","minio"),
            "rustfs" => format!("{gh}/rustfs/rustfs/releases/download/{v}/rustfs-macos-{cpu}-v{v}.zip"),
            _ => return None,
        })
    }
}

#[cfg(test)]
mod platform_tests {
    use super::super::{paths::ai_cli_spec, registry::MODULES};
    use super::*;

    #[test]
    fn bundled_packages_match_target() {
        for def in MODULES {
            if ai_cli_spec(def.id).is_some() {
                continue;
            }
            for v in def.versions {
                for target in [Target::Mac(true), Target::Mac(false), Target::Windows] {
                    let package = target.bundled(def.id, v.version, v.url_win);
                    if matches!(target, Target::Windows) {
                        assert_eq!(package.is_some(), def.id != "frankenphp");
                    }
                    if let Some(url) = package {
                        assert!(target.accepts(&url), "{}: {}", def.id, url);
                        if matches!(target, Target::Mac(_)) && def.id != "gradle" {
                            assert_ne!(url, v.url_win);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn reject_foreign_mirrors() {
        assert!(!Target::Mac(true).accepts("https://example.org/windows-x64.zip?key=x"));
        assert!(!Target::Mac(false).accepts("https://example.org/darwin-arm64.zip"));
        assert!(!Target::Windows.accepts("https://example.org/darwin-x64.zip"));
    }
}
