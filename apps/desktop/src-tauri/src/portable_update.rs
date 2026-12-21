//! On-demand update for the local (not protected-release) Portable package.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const SCRIPT: &str = include_str!("portable_update.ps1");
const STAGE: &str = ".drm-portable-update";
const RESULT: &str = ".drm-portable-update-result.txt";

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateResult {
    pub status: String,
    message: String,
    version: Option<String>,
    downloaded_files: Option<u32>,
    reused_files: Option<u32>,
    downloaded_bytes: Option<u64>,
    download_bytes: Option<u64>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewInfo {
    pub tag: String,
    pub name: String,
    pub published_at: String,
    pub prerelease: bool,
}

#[cfg(windows)]
pub fn list_previews(_app: &tauri::AppHandle) -> Result<Vec<PreviewInfo>, String> {
    let root = portable_root()?;
    let output = powershell(&root, &root, "", r#"
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false)
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$h = @{'User-Agent'='drmLLMstudio-Portable'; 'Accept'='application/vnd.github+json'}
$r = Invoke-RestMethod -Uri 'https://api.github.com/repos/dreamkinRU/drmLLMstudio/releases?per_page=100' -Headers $h -TimeoutSec 20
$r | Where-Object { !$_.draft -and $_.tag_name -cmatch '^(preview-)?v?[0-9]+\.[0-9]+\.[0-9]+(-[0-9]+)?$' } |
  Sort-Object -Property @{Expression={[version](($_.tag_name -replace '^(preview-)?v?','') -split '-')[0]};Descending=$true},@{Expression={if ($_.tag_name -cmatch '-([0-9]+)};Descending=$true},@{Expression={!$_.prerelease};Descending=$true},@{Expression={[datetime]$_.published_at};Descending=$true} |
  Select-Object -First 20 |
  ForEach-Object { @{tag=[string]$_.tag_name; name=[string]$_.name; publishedAt=[string]$_.published_at; prerelease=[bool]$_.prerelease} } |
  ConvertTo-Json -Compress
"#, "")?.output().map_err(|e| e.to_string())?;
    if !output.status.success() { return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned()); }
    serde_json::from_slice(&output.stdout).map_err(|_| "Invalid preview list response".into())
}
#[cfg(not(windows))]
pub fn list_previews(_: &tauri::AppHandle) -> Result<Vec<PreviewInfo>, String> { Err("Windows-only".into()) }

fn portable_root() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if exe.file_name().and_then(|name| name.to_str()) != Some("drmLLMstudio.exe") {
        return Err("Обновление доступно только из папки Portable".into());
    }
    exe.parent().map(Path::to_path_buf).ok_or("Каталог Portable не найден".into())
}

pub fn last_result() -> Option<String> {
    let path = portable_root().ok()?.join(RESULT);
    let meta = std::fs::symlink_metadata(&path).ok()?;
    if !meta.is_file() || meta.len() > 4096 { return None; }
    std::fs::read_to_string(path).ok()
}

// Windows PowerShell -EncodedCommand expects base64 UTF-16LE. Encode the
// fixed source, not a command composed with user paths or network data.
fn encode_command(source: &str) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = source.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut encoded = String::new();
    for chunk in bytes.chunks(3) {
        let a = chunk[0] as usize;
        let b = chunk.get(1).copied().unwrap_or(0) as usize;
        let c = chunk.get(2).copied().unwrap_or(0) as usize;
        encoded.push(ALPHABET[a >> 2] as char);
        encoded.push(ALPHABET[((a & 3) << 4) | (b >> 4)] as char);
        encoded.push(if chunk.len() > 1 { ALPHABET[((b & 15) << 2) | (c >> 6)] as char } else { '=' });
        encoded.push(if chunk.len() > 2 { ALPHABET[c & 63] as char } else { '=' });
    }
    encoded
}

#[cfg(windows)]
fn powershell(root: &Path, stage: &Path, version: &str, action: &str, tag: &str) -> Result<Command, String> {
    let windows = std::env::var_os("SystemRoot").ok_or("SystemRoot unavailable")?;
    let executable = PathBuf::from(windows).join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let mut command = Command::new(executable);
    // Only the required embedded section is transmitted, keeping the Windows
    // command under the CreateProcess limit without external script files.
    let (common, rest) = SCRIPT.split_once("# DRM_PREPARE_SECTION").ok_or("Updater section missing")?;
    let (prepare, apply) = rest.split_once("# DRM_APPLY_SECTION").ok_or("Updater apply section missing")?;
    let section = if action.contains("Apply-Portable ") { apply } else { prepare };
    let encoded = encode_command(&format!("{common}\n{section}\n{action}"));
    if encoded.len() > 30_000 { return Err("Embedded updater exceeds Windows command length".into()); }
    command
        .args(["-NoProfile", "-NonInteractive", "-EncodedCommand"])
        .arg(encoded)
        .env("DRM_UPDATE_ROOT", root)
        .env("DRM_UPDATE_STAGE", stage)
        .env("DRM_UPDATE_VERSION", version)
        .env("DRM_UPDATE_PID", std::process::id().to_string())
        .env("DRM_UPDATE_TAG", tag)
        .current_dir(root)
        .creation_flags(0x0800_0000);
    Ok(command)
}

#[cfg(windows)]
pub fn check(app: &tauri::AppHandle, tag: Option<String>) -> Result<UpdateResult, String> {
    let root = portable_root()?;
    let version = app.package_info().version.to_string();
    let output = powershell(&root, &root, &version, r#"
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false)
try { Prepare-Portable $env:DRM_UPDATE_ROOT $env:DRM_UPDATE_STAGE $env:DRM_UPDATE_VERSION -CheckOnly | ConvertTo-Json -Compress }
catch { [Console]::Error.WriteLine($_.Exception.Message); exit 1 }
"#, tag.as_deref().unwrap_or(""))?.output().map_err(|e| e.to_string())?;
    if !output.status.success() { return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned()); }
    serde_json::from_slice(&output.stdout).map_err(|_| "Invalid update check response".into())
}
#[cfg(not(windows))]
pub fn check(_: &tauri::AppHandle, _tag: Option<String>) -> Result<UpdateResult, String> { Err("Windows-only".into()) }

#[cfg(windows)]
pub fn update(app: &tauri::AppHandle, tag: Option<String>) -> Result<UpdateResult, String> {
    let root = portable_root()?;
    let stage = root.join(STAGE);
    std::fs::create_dir(&stage).map_err(|e| format!(
        "Не удалось создать каталог обновления {}: {e}. Если осталось незавершённое обновление, сначала проверьте резервные копии.",
        stage.display()
    ))?;
    let result = (|| {
        let version = app.package_info().version.to_string();
        let output = powershell(&root, &stage, &version, r#"
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false)
try {
    Prepare-Portable $env:DRM_UPDATE_ROOT $env:DRM_UPDATE_STAGE $env:DRM_UPDATE_VERSION | ConvertTo-Json -Compress
} catch { [Console]::Error.WriteLine($_.Exception.Message); exit 1 }
"#, tag.as_deref().unwrap_or(""))?.output().map_err(|e| format!("Не удалось запустить обновление: {e}"))?;
        if !output.status.success() {
            return Err(format!("Portable не обновлён: {}", String::from_utf8_lossy(&output.stderr).trim()));
        }
        let mut result: UpdateResult = serde_json::from_slice(&output.stdout)
            .map_err(|_| "Неверный ответ проверки обновления")?;
        match result.status.as_str() {
            "current" => result.message = format!("Новых Preview-обновлений нет (установлена v{version})"),
            "noRelease" => result.message = "Опубликованного Preview пока нет".into(),
            "staged" => {
                let latest = result.version.as_deref().ok_or("Отсутствует версия обновления")?;
                let mut helper_command = powershell(&root, &stage, latest, r#"
[IO.File]::WriteAllText((Join-Path $env:DRM_UPDATE_STAGE 'helper-ready'), 'ready')
Apply-Portable $env:DRM_UPDATE_ROOT $env:DRM_UPDATE_STAGE ([int]$env:DRM_UPDATE_PID) $env:DRM_UPDATE_VERSION
"#, "")?;
                if let (Some(files), Some(reused), Some(bytes)) = (result.downloaded_files, result.reused_files, result.downloaded_bytes) {
                    helper_command.env("DRM_UPDATE_REPORT", format!("Downloaded files={files}; reused files={reused}; downloaded bytes={bytes}."));
                }
                let mut helper = helper_command.spawn().map_err(|e| format!("Не удалось запустить замену файлов: {e}"))?;
                // Do not close the working UI if PowerShell could not parse/start.
                let ready = stage.join("helper-ready");
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
                loop {
                    if let Ok(Some(exit)) = helper.try_wait() {
                        return Err(format!("PowerShell helper завершился до обновления: {exit}"));
                    }
                    if ready.is_file() { break; }
                    if std::time::Instant::now() >= deadline {
                        let _ = helper.kill();
                        let _ = helper.wait();
                        return Err("PowerShell helper не подтвердил готовность".into());
                    }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                result.message = match (result.downloaded_files, result.reused_files, result.downloaded_bytes) {
                    (Some(files), Some(reused), Some(bytes)) => format!(
                        "Версия {latest}: загружено файлов {files} ({:.2} МиБ), повторно использовано {reused}. Перезапуск…",
                        bytes as f64 / 1048576.0
                    ),
                    _ => format!("Версия {latest} проверена. Перезапуск приложения…"),
                };
            }
            _ => return Err("Неизвестный результат обновления".into()),
        }
        Ok(result)
    })();
    // Only the detached helper owns the stage after a successful handoff.
    if !result.as_ref().is_ok_and(|r| r.status == "staged") {
        let _ = std::fs::remove_dir_all(&stage);
    }
    result
}

#[cfg(not(windows))]
pub fn update(_: &tauri::AppHandle, _tag: Option<String>) -> Result<UpdateResult, String> {
    Err("Portable update is Windows-only".into())
}


#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn embedded_powershell_launches_and_encodes_utf16() {
        assert_eq!(encode_command("a"), "YQA=");
        let root = std::env::temp_dir();
        let output = powershell(&root, &root, "0.1.0", "Write-Output 'drm-update-ready'", "")
            .unwrap().output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "drm-update-ready");
    }
}
) { [long]$Matches[1] } else { [long]0 }};Descending=$true},@{Expression={!$_.prerelease};Descending=$true},@{Expression={[datetime]$_.published_at};Descending=$true} |
  Select-Object -First 20 |
  ForEach-Object { @{tag=[string]$_.tag_name; name=[string]$_.name; publishedAt=[string]$_.published_at; prerelease=[bool]$_.prerelease} } |
  ConvertTo-Json -Compress
"#, "")?.output().map_err(|e| e.to_string())?;
    if !output.status.success() { return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned()); }
    serde_json::from_slice(&output.stdout).map_err(|_| "Invalid preview list response".into())
}
#[cfg(not(windows))]
pub fn list_previews(_: &tauri::AppHandle) -> Result<Vec<PreviewInfo>, String> { Err("Windows-only".into()) }

fn portable_root() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if exe.file_name().and_then(|name| name.to_str()) != Some("drmLLMstudio.exe") {
        return Err("Обновление доступно только из папки Portable".into());
    }
    exe.parent().map(Path::to_path_buf).ok_or("Каталог Portable не найден".into())
}

pub fn last_result() -> Option<String> {
    let path = portable_root().ok()?.join(RESULT);
    let meta = std::fs::symlink_metadata(&path).ok()?;
    if !meta.is_file() || meta.len() > 4096 { return None; }
    std::fs::read_to_string(path).ok()
}

// Windows PowerShell -EncodedCommand expects base64 UTF-16LE. Encode the
// fixed source, not a command composed with user paths or network data.
fn encode_command(source: &str) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = source.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut encoded = String::new();
    for chunk in bytes.chunks(3) {
        let a = chunk[0] as usize;
        let b = chunk.get(1).copied().unwrap_or(0) as usize;
        let c = chunk.get(2).copied().unwrap_or(0) as usize;
        encoded.push(ALPHABET[a >> 2] as char);
        encoded.push(ALPHABET[((a & 3) << 4) | (b >> 4)] as char);
        encoded.push(if chunk.len() > 1 { ALPHABET[((b & 15) << 2) | (c >> 6)] as char } else { '=' });
        encoded.push(if chunk.len() > 2 { ALPHABET[c & 63] as char } else { '=' });
    }
    encoded
}

#[cfg(windows)]
fn powershell(root: &Path, stage: &Path, version: &str, action: &str, tag: &str) -> Result<Command, String> {
    let windows = std::env::var_os("SystemRoot").ok_or("SystemRoot unavailable")?;
    let executable = PathBuf::from(windows).join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let mut command = Command::new(executable);
    // Only the required embedded section is transmitted, keeping the Windows
    // command under the CreateProcess limit without external script files.
    let (common, rest) = SCRIPT.split_once("# DRM_PREPARE_SECTION").ok_or("Updater section missing")?;
    let (prepare, apply) = rest.split_once("# DRM_APPLY_SECTION").ok_or("Updater apply section missing")?;
    let section = if action.contains("Apply-Portable ") { apply } else { prepare };
    let encoded = encode_command(&format!("{common}\n{section}\n{action}"));
    if encoded.len() > 30_000 { return Err("Embedded updater exceeds Windows command length".into()); }
    command
        .args(["-NoProfile", "-NonInteractive", "-EncodedCommand"])
        .arg(encoded)
        .env("DRM_UPDATE_ROOT", root)
        .env("DRM_UPDATE_STAGE", stage)
        .env("DRM_UPDATE_VERSION", version)
        .env("DRM_UPDATE_PID", std::process::id().to_string())
        .env("DRM_UPDATE_TAG", tag)
        .current_dir(root)
        .creation_flags(0x0800_0000);
    Ok(command)
}

#[cfg(windows)]
pub fn check(app: &tauri::AppHandle, tag: Option<String>) -> Result<UpdateResult, String> {
    let root = portable_root()?;
    let version = app.package_info().version.to_string();
    let output = powershell(&root, &root, &version, r#"
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false)
try { Prepare-Portable $env:DRM_UPDATE_ROOT $env:DRM_UPDATE_STAGE $env:DRM_UPDATE_VERSION -CheckOnly | ConvertTo-Json -Compress }
catch { [Console]::Error.WriteLine($_.Exception.Message); exit 1 }
"#, tag.as_deref().unwrap_or(""))?.output().map_err(|e| e.to_string())?;
    if !output.status.success() { return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned()); }
    serde_json::from_slice(&output.stdout).map_err(|_| "Invalid update check response".into())
}
#[cfg(not(windows))]
pub fn check(_: &tauri::AppHandle, _tag: Option<String>) -> Result<UpdateResult, String> { Err("Windows-only".into()) }

#[cfg(windows)]
pub fn update(app: &tauri::AppHandle, tag: Option<String>) -> Result<UpdateResult, String> {
    let root = portable_root()?;
    let stage = root.join(STAGE);
    std::fs::create_dir(&stage).map_err(|e| format!(
        "Не удалось создать каталог обновления {}: {e}. Если осталось незавершённое обновление, сначала проверьте резервные копии.",
        stage.display()
    ))?;
    let result = (|| {
        let version = app.package_info().version.to_string();
        let output = powershell(&root, &stage, &version, r#"
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false)
try {
    Prepare-Portable $env:DRM_UPDATE_ROOT $env:DRM_UPDATE_STAGE $env:DRM_UPDATE_VERSION | ConvertTo-Json -Compress
} catch { [Console]::Error.WriteLine($_.Exception.Message); exit 1 }
"#, tag.as_deref().unwrap_or(""))?.output().map_err(|e| format!("Не удалось запустить обновление: {e}"))?;
        if !output.status.success() {
            return Err(format!("Portable не обновлён: {}", String::from_utf8_lossy(&output.stderr).trim()));
        }
        let mut result: UpdateResult = serde_json::from_slice(&output.stdout)
            .map_err(|_| "Неверный ответ проверки обновления")?;
        match result.status.as_str() {
            "current" => result.message = format!("Новых Preview-обновлений нет (установлена v{version})"),
            "noRelease" => result.message = "Опубликованного Preview пока нет".into(),
            "staged" => {
                let latest = result.version.as_deref().ok_or("Отсутствует версия обновления")?;
                let mut helper_command = powershell(&root, &stage, latest, r#"
[IO.File]::WriteAllText((Join-Path $env:DRM_UPDATE_STAGE 'helper-ready'), 'ready')
Apply-Portable $env:DRM_UPDATE_ROOT $env:DRM_UPDATE_STAGE ([int]$env:DRM_UPDATE_PID) $env:DRM_UPDATE_VERSION
"#, "")?;
                if let (Some(files), Some(reused), Some(bytes)) = (result.downloaded_files, result.reused_files, result.downloaded_bytes) {
                    helper_command.env("DRM_UPDATE_REPORT", format!("Downloaded files={files}; reused files={reused}; downloaded bytes={bytes}."));
                }
                let mut helper = helper_command.spawn().map_err(|e| format!("Не удалось запустить замену файлов: {e}"))?;
                // Do not close the working UI if PowerShell could not parse/start.
                let ready = stage.join("helper-ready");
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
                loop {
                    if let Ok(Some(exit)) = helper.try_wait() {
                        return Err(format!("PowerShell helper завершился до обновления: {exit}"));
                    }
                    if ready.is_file() { break; }
                    if std::time::Instant::now() >= deadline {
                        let _ = helper.kill();
                        let _ = helper.wait();
                        return Err("PowerShell helper не подтвердил готовность".into());
                    }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                result.message = match (result.downloaded_files, result.reused_files, result.downloaded_bytes) {
                    (Some(files), Some(reused), Some(bytes)) => format!(
                        "Версия {latest}: загружено файлов {files} ({:.2} МиБ), повторно использовано {reused}. Перезапуск…",
                        bytes as f64 / 1048576.0
                    ),
                    _ => format!("Версия {latest} проверена. Перезапуск приложения…"),
                };
            }
            _ => return Err("Неизвестный результат обновления".into()),
        }
        Ok(result)
    })();
    // Only the detached helper owns the stage after a successful handoff.
    if !result.as_ref().is_ok_and(|r| r.status == "staged") {
        let _ = std::fs::remove_dir_all(&stage);
    }
    result
}

#[cfg(not(windows))]
pub fn update(_: &tauri::AppHandle, _tag: Option<String>) -> Result<UpdateResult, String> {
    Err("Portable update is Windows-only".into())
}


#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn embedded_powershell_launches_and_encodes_utf16() {
        assert_eq!(encode_command("a"), "YQA=");
        let root = std::env::temp_dir();
        let output = powershell(&root, &root, "0.1.0", "Write-Output 'drm-update-ready'", "")
            .unwrap().output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "drm-update-ready");
    }
}
