use crate::db::{self, DbState, Series};

#[tauri::command]
pub fn get_series(state: tauri::State<'_, DbState>) -> Result<Vec<Series>, String> {
    let conn = state.conn.lock().map_err(|e| e.to_string())?;
    db::get_series(&conn).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn create_series(
    state: tauri::State<'_, DbState>,
    name: String,
    description: Option<String>,
    accent_color: Option<String>,
) -> Result<i64, String> {
    let conn = state.conn.lock().map_err(|e| e.to_string())?;
    db::create_series(
        &conn,
        &name,
        description,
        accent_color.as_deref().unwrap_or("#61DAFB"),
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_series(
    state: tauri::State<'_, DbState>,
    id: i64,
    name: String,
    description: Option<String>,
    accent_color: Option<String>,
) -> Result<(), String> {
    let conn = state.conn.lock().map_err(|e| e.to_string())?;
    db::update_series(
        &conn,
        id,
        &name,
        description,
        accent_color.as_deref().unwrap_or("#61DAFB"),
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_series(state: tauri::State<'_, DbState>, id: i64) -> Result<(), String> {
    let conn = state.conn.lock().map_err(|e| e.to_string())?;
    db::delete_series(&conn, id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn assign_course_series(
    state: tauri::State<'_, DbState>,
    course_id: i64,
    series_id: Option<i64>,
) -> Result<(), String> {
    let conn = state.conn.lock().map_err(|e| e.to_string())?;
    db::assign_course_series(&conn, course_id, series_id).map_err(|e| e.to_string())
}
