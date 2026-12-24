use std::path::PathBuf;
use std::process::Command;

use tauri::Manager;

/// Best-effort guess of the ckourse git checkout next to the data directory.
#[tauri::command]
pub fn sync_default_repo(app: tauri::AppHandle) -> Result<String, String> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Ok(dir) = app.path().app_data_dir() {
        if let Ok(canon) = dunce_canonicalize(&dir) {
            // Data dir is often a symlink to `<workspace>/Ckourse数据`.
            if canon.file_name().and_then(|n| n.to_str()) == Some("Ckourse数据") {
                if let Some(parent) = canon.parent() {
                    candidates.push(parent.join("ckourse"));
                }
            }
            candidates.push(dir.join("..").join("ckourse"));
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        candidates.push(PathBuf::from(home).join("Documents/all_project_trae_ide/video_lesson/ckourse"));
    }

    for c in &candidates {
        if c.join("scripts").join("sync-learning.sh").is_file() {
            return Ok(c.to_string_lossy().to_string());
        }
    }
    // Return the first plausible path anyway so the input is prefilled.
    Ok(candidates
        .into_iter()
        .find(|p| p.to_string_lossy().contains("ckourse"))
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default())
}

fn dunce_canonicalize(p: &std::path::Path) -> std::io::Result<PathBuf> {
    // std::fs::canonicalize resolves the Ckourse数据 symlink on macOS.
    std::fs::canonicalize(p)
}

/// Run the git sync wrapper (`push` or `pull`) inside the configured checkout.
/// Output (stdout+stderr) is returned for the settings panel.
#[tauri::command]
pub fn sync_run(
    app: tauri::AppHandle,
    action: String,
    repo_path: String,
) -> Result<String, String> {
    if action != "push" && action != "pull" {
        return Err(format!("未知同步动作：{action}"));
    }
    let repo = PathBuf::from(&repo_path);
    let script = repo.join("scripts").join("sync-learning.sh");
    if !script.is_file() {
        return Err(format!(
            "在仓库路径里找不到 scripts/sync-learning.sh：{}",
            script.display()
        ));
    }

    let db_path = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("ckourse.db");

    // GUI apps on macOS get a minimal PATH; make sure homebrew + system bins are present.
    let extra_path = "/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin";
    let base_path = std::env::var("PATH").unwrap_or_default();
    let path_env = if base_path.is_empty() {
        extra_path.to_string()
    } else {
        format!("{extra_path}:{base_path}")
    };

    let output = Command::new("/bin/bash")
        .arg(&script)
        .arg(&action)
        .arg("--db")
        .arg(&db_path)
        .current_dir(&repo)
        .env("PATH", path_env)
        .output()
        .map_err(|e| format!("无法启动同步脚本：{e}"))?;

    let mut text = String::new();
    text.push_str(&String::from_utf8_lossy(&output.stdout));
    if !output.stderr.is_empty() {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&String::from_utf8_lossy(&output.stderr));
    }
    if !output.status.success() {
        return Err(format!(
            "同步脚本退出码 {:?}\n{text}",
            output.status.code()
        ));
    }
    Ok(text)
}
