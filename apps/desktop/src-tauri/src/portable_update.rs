//! On-demand update for the local (not protected-release) Portable package.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::io::{BufRead, Write};
#[cfg(windows)]
use std::process::{Child, Command, Output, Stdio};
#[cfg(windows)]
use tauri::Emitter;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const SCRIPT: &str = include_str!("portable_update.ps1");
const STAGE: &str = ".drm-portable-update";
const RESULT: &str = ".drm-portable-update-result.txt";

// Release identity is compiled into the executable, not read from a mutable
// marker or guessed from the base Tauri version. Local builds have no tag.
pub fn release_tag() -> Option<&'static str> {
    option_env!("DRM_BUILD_RELEASE_TAG").filter(|tag| !tag.is_empty() && *tag != "local")
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateResult {
    pub status: String,
    message: String,
    version: Option<String>,
    downloaded_files: Option<u32>,
    downloaded_file_names: Option<Vec<String>>,
    reused_files: Option<u32>,
    downloaded_bytes: Option<u64>,
    download_bytes: Option<u64>,
    removed_files: Option<u32>,
}

#[cfg(any(windows, test))]
fn downloaded_file_count(result: &UpdateResult) -> usize {
    result
        .downloaded_file_names
        .as_ref()
        .map_or_else(|| result.downloaded_files.unwrap_or(0) as usize, Vec::len)
}

#[cfg(any(windows, test))]
fn download_report(result: &UpdateResult) -> Option<String> {
    let reused = result.reused_files?;
    let bytes = result.downloaded_bytes?;
    let names = result.downloaded_file_names.as_deref().unwrap_or(&[]);
    let files = downloaded_file_count(result);
    let list = if names.is_empty() {
        String::new()
    } else {
        format!(" Files: {}.", names.join(", "))
    };
    Some(format!(
        "Downloaded files={files}; reused files={reused}; downloaded bytes={bytes}.{list}"
    ))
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
$items = @(Get-SortedPortableReleases $r | Where-Object { $_.prerelease -and $_.tag_name -cmatch '^preview-(?:modular-)?v' } | Select-Object -First 20 |
  ForEach-Object { @{tag=[string]$_.tag_name; name=[string]$_.name; publishedAt=[string]$_.published_at; prerelease=[bool]$_.prerelease} })
ConvertTo-Json -InputObject $items -Compress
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
struct EmbeddedPowerShell {
    command: Command,
    source: String,
}

#[cfg(windows)]
impl EmbeddedPowerShell {
    fn env(&mut self, key: &str, value: String) {
        self.command.env(key, value);
    }

    fn spawn(&mut self) -> std::io::Result<Child> {
        let mut child = self.command.stdin(Stdio::piped()).spawn()?;
        let result = child.stdin.take().expect("piped stdin").write_all(self.source.as_bytes());
        if let Err(error) = result {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
        Ok(child)
    }

    fn output(mut self) -> std::io::Result<Output> {
        self.command.stdout(Stdio::piped()).stderr(Stdio::piped());
        self.spawn()?.wait_with_output()
    }

    /// Stream stdout line by line: DRMPROGRESS lines go to the callback, the
    /// remaining output is collected and returned as the final JSON payload.
    fn run_streaming(mut self, mut on_progress: impl FnMut(&str)) -> std::io::Result<Output> {
        self.command.stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = self.spawn()?;
        let mut collected = String::new();
        if let Some(stdout) = child.stdout.take() {
            for line in std::io::BufReader::new(stdout).lines() {
                let line = line?;
                if let Some(payload) = line.strip_prefix("DRMPROGRESS ") {
                    on_progress(payload);
                } else {
                    collected.push_str(&line);
                    collected.push('\n');
                }
            }
        }
        let output = child.wait_with_output()?;
        Ok(Output { status: output.status, stdout: collected.into_bytes(), stderr: output.stderr })
    }
}

#[cfg(windows)]
fn powershell(root: &Path, stage: &Path, version: &str, action: &str, tag: &str) -> Result<EmbeddedPowerShell, String> {
    let windows = std::env::var_os("SystemRoot").ok_or("SystemRoot unavailable")?;
    let executable = PathBuf::from(windows).join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let mut command = Command::new(executable);
    // Send the fixed embedded source over stdin, not the Windows command line.
    // The short bootstrap reads UTF-8 bytes before executing the script.
    let (common, rest) = SCRIPT.split_once("# DRM_PREPARE_SECTION").ok_or("Updater section missing")?;
    let (prepare, apply) = rest.split_once("# DRM_APPLY_SECTION").ok_or("Updater apply section missing")?;
    let section = if action.contains("Apply-Portable ") { apply } else { prepare };
    let source = format!("{common}\n{section}\n{action}");
    let encoded = encode_command("$reader = New-Object System.IO.StreamReader([Console]::OpenStandardInput(), [System.Text.Encoding]::UTF8); $source = $reader.ReadToEnd(); $reader.Dispose(); & ([scriptblock]::Create($source))");
    command
        .args(["-NoProfile", "-NonInteractive", "-EncodedCommand"])
        .arg(encoded)
        .env("DRM_UPDATE_ROOT", root)
        .env("DRM_UPDATE_STAGE", stage)
        .env("DRM_UPDATE_VERSION", version)
        .env("DRM_UPDATE_PID", std::process::id().to_string())
        .env("DRM_UPDATE_TAG", tag)
        .env("DRM_INSTALLED_TAG", release_tag().unwrap_or(""))
        .current_dir(root)
        .creation_flags(0x0800_0000);
    Ok(EmbeddedPowerShell { command, source })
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

#[cfg(any(windows, test))]
fn create_update_stage(root: &Path) -> Result<PathBuf, String> {
    let stage = root.join(STAGE);
    std::fs::create_dir(&stage).map_err(|e| format!(
        "Не удалось создать каталог обновления {}: {e}. Если осталось незавершённое обновление, сначала проверьте резервные копии.",
        stage.display()
    ))?;
    Ok(stage)
}

#[cfg(any(windows, test))]
fn cleanup_update_stage(stage: &Path, preserve: bool) {
    if !preserve {
        let _ = std::fs::remove_dir_all(stage);
    }
}

#[cfg(windows)]
pub fn update(app: &tauri::AppHandle, tag: Option<String>) -> Result<UpdateResult, String> {
    let root = portable_root()?;
    let stage = create_update_stage(&root)?;
    let result = (|| {
        let version = app.package_info().version.to_string();
        let progress_app = app.clone();
        let output = powershell(&root, &stage, &version, r#"
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false)
try {
    Prepare-Portable $env:DRM_UPDATE_ROOT $env:DRM_UPDATE_STAGE $env:DRM_UPDATE_VERSION | ConvertTo-Json -Compress
} catch { [Console]::Error.WriteLine($_.Exception.Message); exit 1 }
"#, tag.as_deref().unwrap_or(""))?.run_streaming(|payload| {
            let _ = progress_app.emit("portable-update-progress", payload);
        }).map_err(|e| format!("Не удалось запустить обновление: {e}"))?;
        if !output.status.success() {
            return Err(format!("Portable не обновлён: {}", String::from_utf8_lossy(&output.stderr).trim()));
        }
        let mut result: UpdateResult = serde_json::from_slice(&output.stdout)
            .map_err(|_| "Неверный ответ проверки обновления")?;
        match result.status.as_str() {
            "current" => result.message = format!("Сборка {} уже установлена (SHA-256 совпадает)", result.version.as_deref().unwrap_or("—")),
            "older" => result.message = format!("Выбранная сборка {} старее установленной {}. Автоматический откат не выполнен.", result.version.as_deref().unwrap_or("—"), release_tag().map(str::to_owned).unwrap_or_else(|| version.clone())),
            "noRelease" => {
                if let Some(tag) = tag.as_deref() { result.message = format!("Сборка {tag} не опубликована"); }
                else if result.message.is_empty() { result.message = "Нет опубликованной сборки для текущего канала".into(); }
            },
            "staged" => {
                let latest = result.version.as_deref().ok_or("Отсутствует версия обновления")?;
                let mut helper_command = powershell(&root, &stage, latest, r#"
[IO.File]::WriteAllText((Join-Path $env:DRM_UPDATE_STAGE 'helper-ready'), 'ready')
Apply-Portable $env:DRM_UPDATE_ROOT $env:DRM_UPDATE_STAGE ([int]$env:DRM_UPDATE_PID) $env:DRM_UPDATE_VERSION
"#, "")?;
                if let Some(report) = download_report(&result) {
                    helper_command.env("DRM_UPDATE_REPORT", report);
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
                result.message = match (result.reused_files, result.downloaded_bytes) {
                    (Some(reused), Some(bytes)) => {
                        let names = result.downloaded_file_names.as_deref().unwrap_or(&[]);
                        let files = downloaded_file_count(&result);
                        let list = if names.is_empty() {
                            String::new()
                        } else {
                            format!(" Файлы: {}.", names.join(", "))
                        };
                        format!(
                            "Версия {latest}: загружено файлов {files} ({:.2} МиБ), повторно использовано {reused}.{list} Перезапуск…",
                            bytes as f64 / 1048576.0
                        )
                    }
                    _ => format!("Версия {latest} проверена. Перезапуск приложения…"),
                };
            }
            _ => return Err("Неизвестный результат обновления".into()),
        }
        Ok(result)
    })();
    // Only the detached helper owns the stage after a successful handoff.
    cleanup_update_stage(&stage, result.as_ref().is_ok_and(|r| r.status == "staged"));
    result
}

#[cfg(not(windows))]
pub fn update(_: &tauri::AppHandle, _tag: Option<String>) -> Result<UpdateResult, String> {
    Err("Portable update is Windows-only".into())
}

#[cfg(test)]
mod result_tests {
    use super::*;

    #[test]
    fn downloaded_count_prefers_present_file_list() {
        let listed: UpdateResult = serde_json::from_str(r#"{"status":"staged","message":"","version":null,"downloadedFiles":7,"downloadedFileNames":["a.exe","SHA256SUMS.txt"],"reusedFiles":9,"downloadedBytes":123}"#).unwrap();
        let empty: UpdateResult = serde_json::from_str(r#"{"status":"staged","message":"","version":null,"downloadedFiles":7,"downloadedFileNames":[],"reusedFiles":9,"downloadedBytes":123}"#).unwrap();
        let legacy: UpdateResult = serde_json::from_str(r#"{"status":"staged","message":"","version":null,"downloadedFiles":7,"reusedFiles":9,"downloadedBytes":123}"#).unwrap();
        assert_eq!(downloaded_file_count(&listed), 2);
        assert_eq!(downloaded_file_count(&empty), 0);
        assert_eq!(downloaded_file_count(&legacy), 7);
        assert_eq!(
            download_report(&listed).as_deref(),
            Some("Downloaded files=2; reused files=9; downloaded bytes=123. Files: a.exe, SHA256SUMS.txt.")
        );
        assert_eq!(
            download_report(&empty).as_deref(),
            Some("Downloaded files=0; reused files=9; downloaded bytes=123.")
        );
        assert_eq!(
            download_report(&legacy).as_deref(),
            Some("Downloaded files=7; reused files=9; downloaded bytes=123.")
        );
    }

    fn stage_test_root(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("drm-{name}-{}-stage", std::process::id()))
    }

    #[test]
    fn failed_update_stage_is_cleaned() {
        let root = stage_test_root("cleanup");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir(&root).unwrap();
        let stage = create_update_stage(&root).unwrap();
        std::fs::create_dir(stage.join("next")).unwrap();
        std::fs::write(stage.join("next/drmLLMstudio.exe"), b"partial").unwrap();
        cleanup_update_stage(&stage, false);
        assert!(!stage.exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn leftover_stage_is_preserved_until_explicit_cleanup() {
        let root = stage_test_root("leftover");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir(&root).unwrap();
        let stage = create_update_stage(&root).unwrap();
        let backup = stage.join("backup");
        std::fs::create_dir(&backup).unwrap();
        let marker = backup.join("INTERRUPTED.marker");
        std::fs::write(&marker, b"preserve").unwrap();
        assert!(create_update_stage(&root).is_err());
        cleanup_update_stage(&stage, true);
        assert!(marker.exists());
        cleanup_update_stage(&stage, false);
        assert!(!stage.exists());
        std::fs::remove_dir_all(root).unwrap();
    }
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
        let action = format!("# {}\nWrite-Output 'drm-update-ready'", "x".repeat(40_000));
        let output = powershell(&root, &root, "0.1.0", &action, "")
            .unwrap().output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "drm-update-ready");
    }
}
