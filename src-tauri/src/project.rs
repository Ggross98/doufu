use crate::types::Region;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use tauri::Manager;
use tempfile::NamedTempFile;

const MAX_BYTES: usize = 16 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PdfSource {
    path: PathBuf,
    page_count: u32,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    version: u32,
    score_images: Vec<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    score_pdf: Option<PdfSource>,
    audio_file: Option<PathBuf>,
    regions: Vec<Region>,
    active_image_index: usize,
    selected_region_id: Option<String>,
    region_filter: String,
    audio_time: f64,
    render: RenderSettings,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RenderSettings {
    target_width: u32,
    target_height: u32,
    video_encoder: String,
    audio_encoder: String,
}

#[derive(Serialize)]
pub struct LoadedProject {
    project: Project,
    missing: Vec<PathBuf>,
}

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

fn project_dir(path: &Path) -> Result<&Path, String> {
    if !path.is_absolute() || extension(path) != "doufu" {
        return Err("请选择 .doufu 工程文件".into());
    }
    path.parent().ok_or_else(|| "工程路径无效".into())
}

impl Project {
    fn assets(&self) -> impl Iterator<Item = &PathBuf> {
        self.score_images
            .iter()
            .chain(self.score_pdf.iter().map(|pdf| &pdf.path))
            .chain(&self.audio_file)
    }

    fn assets_mut(&mut self) -> impl Iterator<Item = &mut PathBuf> {
        self.score_images
            .iter_mut()
            .chain(self.score_pdf.iter_mut().map(|pdf| &mut pdf.path))
            .chain(&mut self.audio_file)
    }

    fn validate(&self) -> Result<(), String> {
        let pages = match (self.version, &self.score_pdf) {
            (1, None) => self.score_images.len(),
            (2, Some(pdf))
                if self.score_images.is_empty()
                    && extension(&pdf.path) == "pdf"
                    && pdf.page_count > 0 =>
            {
                pdf.page_count as usize
            }
            (1 | 2, _) => return Err("工程中的 PDF 谱面信息无效".into()),
            _ => return Err(format!("不支持工程版本 {}", self.version)),
        };
        if self
            .score_images
            .iter()
            .any(|p| !matches!(extension(p).as_str(), "png" | "jpg" | "jpeg" | "webp"))
            || self.audio_file.as_ref().is_some_and(|p| {
                !matches!(
                    extension(p).as_str(),
                    "wav" | "mp3" | "flac" | "ogg" | "m4a" | "aac"
                )
            })
        {
            return Err("工程中有不支持的素材格式".into());
        }
        if self.active_image_index >= pages.max(1)
            || !matches!(self.region_filter.as_str(), "all" | "current")
            || !self.audio_time.is_finite()
            || self.audio_time < 0.0
        {
            return Err("工程页码、筛选方式或播放位置无效".into());
        }
        let mut ids = HashSet::new();
        for (i, r) in self.regions.iter().enumerate() {
            if r.id.is_empty()
                || !ids.insert(&r.id)
                || r.page_index as usize >= pages
                || !(r.x >= 0.0
                    && r.y >= 0.0
                    && r.width > 0.0
                    && r.height > 0.0
                    && r.x + r.width <= 1.0 + 1e-9
                    && r.y + r.height <= 1.0 + 1e-9)
                || r.start.is_some_and(|t| !t.is_finite() || t < 0.0)
                || r.color.len() != 7
                || !r.color.starts_with('#')
                || !r.color.bytes().skip(1).all(|b| b.is_ascii_hexdigit())
            {
                return Err(format!(
                    "第 {} 个裁剪区域无效，请检查页码、坐标和时间",
                    i + 1
                ));
            }
        }
        let s = &self.render;
        if s.target_width == 0
            || s.target_height == 0
            || !matches!(
                s.video_encoder.as_str(),
                "libx264" | "libx265" | "h264_nvenc" | "hevc_nvenc"
            )
            || !matches!(s.audio_encoder.as_str(), "aac" | "libmp3lame" | "copy")
        {
            return Err("请检查渲染分辨率和编码设置".into());
        }
        Ok(())
    }
}

#[tauri::command]
pub fn save_project(path: PathBuf, mut project: Project) -> Result<(), String> {
    let dir = project_dir(&path)?;
    project.validate()?;
    for asset in project.assets_mut() {
        if !asset.is_absolute() {
            return Err("素材路径无效".into());
        }
        if let Ok(relative) = asset.strip_prefix(dir) {
            *asset = relative.to_owned();
        }
    }
    let bytes = serde_json::to_vec_pretty(&project).map_err(|e| e.to_string())?;
    if bytes.len() > MAX_BYTES {
        return Err("工程文件超过 16 MiB，无法保存".into());
    }
    // Keep the previous file intact until the new project is fully written.
    let mut tmp = NamedTempFile::new_in(dir).map_err(|e| format!("无法在工程目录创建文件：{e}"))?;
    tmp.write_all(&bytes)
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|e| format!("工程写入失败：{e}"))?;
    tmp.persist(&path)
        .map_err(|e| format!("无法保存工程：{}", e.error))?;
    Ok(())
}

fn read_project(path: &Path) -> Result<LoadedProject, String> {
    let dir = project_dir(path)?;
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|f| f.take((MAX_BYTES + 1) as u64).read_to_end(&mut bytes))
        .map_err(|e| format!("读取工程失败：{e}"))?;
    if bytes.len() > MAX_BYTES {
        return Err("工程文件超过 16 MiB，无法打开".into());
    }
    let mut project: Project =
        serde_json::from_slice(&bytes).map_err(|e| format!("工程文件格式错误：{e}"))?;
    project.validate()?;
    let mut missing = Vec::new();
    for asset in project.assets_mut() {
        if !asset.is_absolute() {
            if !asset
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)))
            {
                return Err("工程中的相对路径无效".into());
            }
            *asset = dir.join(&*asset);
        }
        if !asset.is_file() {
            missing.push(asset.clone());
        }
    }
    Ok(LoadedProject { project, missing })
}

#[tauri::command]
pub async fn load_project(app: tauri::AppHandle, path: PathBuf) -> Result<LoadedProject, String> {
    let loaded = read_project(&path)?;
    // Opening a project grants access to the project file, not its media.
    let scope = app.asset_protocol_scope();
    let missing: HashSet<_> = loaded.missing.iter().collect();
    for asset in loaded.project.assets() {
        if !missing.contains(asset) {
            scope
                .allow_file(asset)
                .map_err(|e| format!("无法加载素材 {}：{e}", asset.display()))?;
        }
    }
    Ok(loaded)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tempfile::tempdir;

    fn example(root: &Path) -> Project {
        serde_json::from_value(json!({
            "version": 1,
            "scoreImages": [root.join("第一页.png"), root.join("谱面/二.jpg")],
            "audioFile": root.join("演奏.wav"),
            "regions": [
                {"id":"one","pageIndex":0,"x":0.0,"y":0.1,"width":1.0,"height":0.2,"label":"A","color":"#22d3ee","start":0},
                {"id":"two","pageIndex":1,"x":0.2,"y":0.3,"width":0.8,"height":0.2,"label":"B","color":"#22d3ee","start":5.137},
                {"id":"three","pageIndex":1,"x":0.2,"y":0.6,"width":0.8,"height":0.2,"label":"待标记","color":"#22d3ee"}
            ],
            "activeImageIndex": 1, "selectedRegionId": "two", "regionFilter": "all",
            "audioTime": 5.137,
            "render": {"targetWidth":1280,"targetHeight":720,"videoEncoder":"libx265","audioEncoder":"aac"}
        })).unwrap()
    }

    #[test]
    fn round_trip_and_move_with_media() {
        let tmp = tempdir().unwrap();
        let root = tmp.path().join("曲谱 1");
        fs::create_dir_all(root.join("谱面")).unwrap();
        let original = example(&root);
        for file in original.assets() {
            fs::write(file, []).unwrap();
        }
        let path = root.join("进度.doufu");
        save_project(path.clone(), original).unwrap();
        let json = fs::read_to_string(&path).unwrap();
        assert!(!json.contains("曲谱 1"));
        assert!(json.contains("pageIndex"));
        let moved = tmp.path().join("新目录");
        fs::rename(&root, &moved).unwrap();
        let restored = read_project(&moved.join("进度.doufu")).unwrap();
        assert!(restored.missing.is_empty());
        assert_eq!(
            serde_json::to_value(restored.project).unwrap(),
            serde_json::to_value(example(&moved)).unwrap()
        );
    }

    #[test]
    fn missing_files_and_save_as_keep_original_paths() {
        let tmp = tempdir().unwrap();
        let dir = tmp.path().join("工程");
        fs::create_dir(&dir).unwrap();
        let path = dir.join("test.doufu");
        let p = example(tmp.path());
        let expected = p.assets().cloned().collect::<Vec<_>>();
        save_project(path.clone(), p).unwrap();
        let loaded = read_project(&path).unwrap();
        assert_eq!(loaded.missing, expected);
        let mut updated = loaded.project;
        updated.regions[0].start = Some(0.123);
        save_project(path.clone(), updated).unwrap();
        assert_eq!(
            read_project(&path).unwrap().project.regions[0].start,
            Some(0.123)
        );
    }

    #[test]
    fn pdf_project_keeps_only_the_original_and_checks_page_numbers() {
        let dir = tempdir().unwrap();
        let mut p = example(dir.path());
        p.version = 2;
        p.score_images.clear();
        let pdf_path = dir.path().join("完整谱面.pdf");
        p.score_pdf = Some(PdfSource {
            path: pdf_path.clone(),
            page_count: 2,
        });
        let path = dir.path().join("PDF.doufu");
        save_project(path.clone(), p).unwrap();
        let json: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(json["scorePdf"]["path"], "完整谱面.pdf");
        assert_eq!(json["scoreImages"], json!([]));
        let mut loaded = read_project(&path).unwrap();
        assert!(loaded.missing.contains(&pdf_path));
        assert_eq!(loaded.project.regions[1].page_index, 1);
        loaded.project.active_image_index = 0;
        loaded.project.score_pdf.as_mut().unwrap().page_count = 1;
        assert!(loaded.project.validate().is_err());
    }

    #[test]
    fn unfinished_projects_can_be_saved() {
        let tmp = tempdir().unwrap();
        let path = tmp.path().join("empty.doufu");
        let mut p = example(tmp.path());
        p.regions.clear();
        p.score_images.clear();
        p.audio_file = None;
        p.selected_region_id = None;
        p.active_image_index = 0;
        p.audio_time = 0.0;
        save_project(path.clone(), p).unwrap();
        let loaded = read_project(&path).unwrap();
        assert!(loaded.missing.is_empty());
        assert!(loaded.project.regions.is_empty());
    }

    #[test]
    fn reject_damaged_or_unsupported_projects_and_preserve_previous_save() {
        let tmp = tempdir().unwrap();
        let path = tmp.path().join("safe.doufu");
        save_project(path.clone(), example(tmp.path())).unwrap();
        let before = fs::read(&path).unwrap();
        let mut bad = example(tmp.path());
        bad.regions[0].page_index = 2;
        assert!(save_project(path.clone(), bad).is_err());
        assert_eq!(fs::read(&path).unwrap(), before);
        assert!(save_project(tmp.path().join("audio.wav"), example(tmp.path())).is_err());
        for (pointer, value) in [
            ("/version", json!(99)),
            ("/regions/1/id", json!("one")),
            ("/regions/1/x", json!(0.7)),
            ("/regions/0/start", json!(-1)),
            ("/scoreImages/0", json!("../out.png")),
            ("/audioFile", json!("other.txt")),
            ("/render/audioEncoder", json!("bad")),
        ] {
            let mut doc: serde_json::Value = serde_json::from_slice(&before).unwrap();
            *doc.pointer_mut(pointer).unwrap() = value;
            fs::write(&path, doc.to_string()).unwrap();
            assert!(read_project(&path).is_err(), "{pointer}");
        }
        fs::write(&path, b"{broken").unwrap();
        assert!(read_project(&path).is_err());
    }
}
