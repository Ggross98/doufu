use std::io::Write;
use std::path::Path;
use tauri::ipc::{InvokeBody, Request};
use tauri::Manager;
use tempfile::NamedTempFile;

#[tauri::command]
pub async fn save_screenshot(app: tauri::AppHandle, request: Request<'_>) -> Result<(), String> {
    // Keep the PNG binary. The dialog's path is percent-encoded for non-ASCII filenames.
    let header = request
        .headers()
        .get("X-Screenshot-Path")
        .ok_or("未选择截图保存位置")?;
    let decoded = percent_encoding::percent_decode(header.as_bytes())
        .decode_utf8()
        .map_err(|_| "截图保存路径无效")?;
    let path = Path::new(decoded.as_ref());
    if !app.asset_protocol_scope().is_allowed(path) {
        return Err("无权写入所选位置，请重新选择保存路径。".into());
    }
    let InvokeBody::Raw(data) = request.body() else {
        return Err("未收到截图数据".into());
    };
    write_png(path, data)
}

fn write_png(path: &Path, data: &[u8]) -> Result<(), String> {
    if !path.is_absolute()
        || !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
    {
        return Err("请使用 .png 扩展名保存截图。".into());
    }
    if !data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err("截图不是有效的 PNG 数据".into());
    }

    // Do not truncate an existing image if a write fails.
    let dir = path.parent().ok_or("截图保存路径无效")?;
    let mut temp =
        NamedTempFile::new_in(dir).map_err(|e| format!("无法在所选目录创建截图：{e}"))?;
    temp.write_all(data)
        .and_then(|_| temp.as_file().sync_all())
        .map_err(|e| format!("截图写入失败：{e}"))?;
    temp.persist(path)
        .map_err(|e| format!("无法保存截图：{}", e.error))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_png_and_preserves_existing_file_on_invalid_input() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("谱面 100%_p1_1-1.PNG");
        let png = include_bytes!("../icons/32x32.png");
        std::fs::write(&path, b"old").unwrap();
        assert!(write_png(&path, b"invalid").is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"old");
        assert!(write_png(&path.with_extension("doufu"), png).is_err());
        write_png(&path, png).unwrap();
        assert_eq!(std::fs::read(path).unwrap(), png);
    }
}
