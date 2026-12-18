//! Explicit on-demand GitHub Releases check; no background requests or downloaded code execution.
use serde::{Deserialize, Serialize};
use tauri::Manager;
use std::os::windows::process::CommandExt;

const ZIP_NAME: &str = "drmLLMstudio-Portable.zip";
const SHA_NAME: &str = "drmLLMstudio-Portable.zip.sha256";
const RELEASES: &str = "https://github.com/dreamkinRU/drmLLMstudio/releases/latest";
const API: &str = "https://api.github.com/repos/dreamkinRU/drmLLMstudio/releases/latest";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateResult {
    status: String,
    message: String,
    version: Option<String>,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<ReleaseAsset>,
}

#[derive(Deserialize)]
struct ReleaseAsset {
    name: String,
}

fn version(tag: &str) -> Option<(u64, u64, u64)> {
    let source = tag.strip_prefix('v').unwrap_or(tag);
    let mut parts = source.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() { return None; }
    Some((major, minor, patch))
}

fn update_check(release: Release, current: &str) -> Result<UpdateResult, String> {
    if release.draft || release.prerelease {
        return Err("Доступна только стабильная опубликованная версия".into());
    }
    let installed = version(current).ok_or("Некорректная версия приложения")?;
    let latest = version(&release.tag_name).ok_or("Некорректная версия релиза")?;
    if latest <= installed {
        return Ok(UpdateResult {
            status: "current".into(),
            message: format!("Установлена актуальная версия v{current}"),
            version: Some(release.tag_name),
        });
    }
    let zip = release.assets.iter().filter(|asset| asset.name == ZIP_NAME).count();
    let sha = release.assets.iter().filter(|asset| asset.name == SHA_NAME).count();
    if zip != 1 || sha != 1 {
        return Err("Релиз не содержит проверяемого Portable ZIP и SHA-256".into());
    }
    Ok(UpdateResult {
        status: "available".into(),
        message: format!("Доступна версия {}. Открыта страница GitHub Releases для скачивания Portable ZIP.", release.tag_name),
        version: Some(release.tag_name),
    })
}

pub fn update(app: &tauri::AppHandle) -> Result<UpdateResult, String> {
    let output = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(format!(
            "$ErrorActionPreference='Stop'; $ProgressPreference='SilentlyContinue'; (Invoke-RestMethod -Uri '{}' -Headers @{{'User-Agent'='drmLLMstudio-Portable';'Accept'='application/vnd.github+json'}} -TimeoutSec 20) | ConvertTo-Json -Depth 10 -Compress",
            API
        ))
        .creation_flags(0x0800_0000)
        .output()
        .map_err(|e| format!("Не удалось проверить GitHub Releases: {e}"))?;
    if !output.status.success() {
        return Err("GitHub Releases недоступен. Проверьте сеть и повторите попытку.".into());
    }
    let release: Release = serde_json::from_slice(&output.stdout)
        .map_err(|_| "Неверный ответ GitHub Releases")?;
    let result = update_check(release, &app.package_info().version.to_string())?;
    if result.status == "available" {
        std::process::Command::new("rundll32.exe")
            .arg("url.dll,FileProtocolHandler")
            .arg(RELEASES)
            .creation_flags(0x0800_0000)
            .spawn().map_err(|e| format!("Не удалось открыть GitHub Releases: {e}"))?;
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn version_comparison() {
        assert_eq!(version("v0.1.1"), Some((0,1,1)));
        assert_eq!(version("v0.1.1-rc"), None);
        let release = Release {tag_name:"v0.1.0".into(), draft:false, prerelease:false, assets:vec![]};
        assert_eq!(update_check(release,"0.1.0").unwrap().status,"current");
    }
}
