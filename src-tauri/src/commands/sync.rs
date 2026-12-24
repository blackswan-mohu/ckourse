use std::path::PathBuf;
use std::process::Command;

use tauri::Manager;

fn enriched_path() -> String {
    let extra_path = "/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin";
    let base_path = std::env::var("PATH").unwrap_or_default();
    if base_path.is_empty() {
        extra_path.to_string()
    } else {
        format!("{extra_path}:{base_path}")
    }
}

fn db_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("ckourse.db"))
}

fn py_script(repo: &str) -> PathBuf {
    PathBuf::from(repo).join("scripts").join("learning_sync.py")
}

fn run_py(repo: &str, args: &[&str], db: &PathBuf) -> Result<String, String> {
    let script = py_script(repo);
    if !script.is_file() {
        return Err(format!("找不到同步脚本：{}", script.display()));
    }
    let mut cmd = Command::new("python3");
    cmd.arg(&script).args(args).arg("--db").arg(db);
    let output = cmd
        .current_dir(repo)
        .env("PATH", enriched_path())
        .output()
        .map_err(|e| format!("无法启动 python3：{e}"))?;

    let mut text = String::new();
    text.push_str(&String::from_utf8_lossy(&output.stdout));
    if !output.stderr.is_empty() {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&String::from_utf8_lossy(&output.stderr));
    }
    if !output.status.success() {
        return Err(format!("同步失败（退出码 {:?}）\n{text}", output.status.code()));
    }
    Ok(text)
}

/// Best-effort guess of the ckourse git checkout next to the data directory.
#[tauri::command]
pub fn sync_default_repo(app: tauri::AppHandle) -> Result<String, String> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Ok(dir) = app.path().app_data_dir() {
        if let Ok(canon) = std::fs::canonicalize(&dir) {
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
        if c.join("scripts").join("learning_sync.py").is_file() {
            return Ok(c.to_string_lossy().to_string());
        }
    }
    Ok(candidates
        .into_iter()
        .find(|p| p.to_string_lossy().contains("ckourse"))
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default())
}

/// Export learning data into `<repo>/learning/progress.json` (no network/git).
#[tauri::command]
pub fn sync_export(app: tauri::AppHandle, repo_path: String) -> Result<String, String> {
    let db = db_path(&app)?;
    run_py(&repo_path, &["export"], &db)
}

/// Merge `<repo>/learning/progress.json` into this database and re-link subtitles.
/// No network/git — safe to run offline; merge never rolls progress backwards.
#[tauri::command]
pub fn sync_import(app: tauri::AppHandle, repo_path: String) -> Result<String, String> {
    let db = db_path(&app)?;
    let progress = PathBuf::from(&repo_path).join("learning").join("progress.json");
    if !progress.is_file() {
        return Err(format!("找不到进度文件：{}", progress.display()));
    }
    let mut out = run_py(
        &repo_path,
        &["import", "--in", &progress.to_string_lossy(), "--mode", "merge"],
        &db,
    )?;
    out.push('\n');
    out.push_str(&run_py(&repo_path, &["link-subs"], &db)?);
    Ok(out)
}

/// Open the Terminal launcher for git push/pull (SSH/agent works in Terminal).
/// The in-app webview deliberately does not perform git-over-SSH itself.
#[tauri::command]
pub fn sync_open_launcher(repo_path: String, action: String) -> Result<(), String> {
    let name = if action == "pull" {
        "同步进度-从GitHub拉取.command"
    } else {
        "同步进度-推送到GitHub.command"
    };
    let path = PathBuf::from(&repo_path).join(name);
    if !path.is_file() {
        return Err(format!("找不到启动器：{}", path.display()));
    }
    let status = Command::new("open")
        .arg(&path)
        .status()
        .map_err(|e| format!("无法打开终端脚本：{e}"))?;
    if !status.success() {
        return Err("打开终端脚本失败".to_string());
    }
    Ok(())
}

/// Run the git wrapper directly (kept for advanced/terminal-less flows).
#[tauri::command]
pub fn sync_run(
    app: tauri::AppHandle,
    action: String,
    repo_path: String,
) -> Result<String, String> {
    if action != "push" && action != "pull" {
        return Err(format!("未知同步动作：{action}"));
    }
    let db = db_path(&app)?;
    let script = PathBuf::from(&repo_path).join("scripts").join("sync-learning.sh");
    if !script.is_file() {
        return Err(format!("在仓库路径里找不到 scripts/sync-learning.sh：{}", script.display()));
    }
    let output = Command::new("/bin/bash")
        .arg(&script)
        .arg(&action)
        .arg("--db")
        .arg(&db)
        .current_dir(&repo_path)
        .env("PATH", enriched_path())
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
        return Err(format!("同步脚本退出码 {:?}\n{text}", output.status.code()));
    }
    Ok(text)
}
