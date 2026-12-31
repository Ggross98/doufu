use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{Emitter, Manager};
use tempfile::TempDir;

#[derive(Default)]
pub struct PdfCache {
    pages: Mutex<HashMap<u32, TempDir>>,
    // PDF imports are serialized by the editor, even across tabs.
    cancel: AtomicBool,
}

impl PdfCache {
    fn replace(&self, tab_id: u32, dir: TempDir) {
        self.pages.lock().unwrap().insert(tab_id, dir);
    }

    fn remove(&self, tab_id: u32) {
        self.pages.lock().unwrap().remove(&tab_id);
    }

    pub fn clear(&self) {
        self.pages.lock().unwrap().clear();
    }
}

#[tauri::command]
pub fn clear_pdf(cache: tauri::State<'_, PdfCache>, tab_id: u32) {
    cache.remove(tab_id);
}

#[tauri::command]
pub fn cancel_pdf_import(cache: tauri::State<'_, PdfCache>) {
    cache.cancel.store(true, Ordering::Relaxed);
}

#[tauri::command]
pub async fn import_pdf(
    app: tauri::AppHandle,
    tab_id: u32,
    path: PathBuf,
    expected_pages: Option<u32>,
) -> Result<Vec<PathBuf>, String> {
    if !path.is_absolute()
        || !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
        || !app.asset_protocol_scope().is_allowed(&path)
    {
        return Err("请选择可访问的本地 PDF 文件".into());
    }
    app.state::<PdfCache>()
        .cancel
        .store(false, Ordering::Relaxed);
    tokio::task::spawn_blocking(move || {
        let cache = app.state::<PdfCache>();
        let dir = tempfile::Builder::new()
            .prefix("doufu-pdf-")
            .tempdir()
            .map_err(|e| format!("无法创建 PDF 临时目录：{e}"))?;
        let pages = rasterize(&path, dir.path(), expected_pages, |done, total| {
            let _ = app.emit("pdf-progress", (done, total));
            !cache.cancel.load(Ordering::Relaxed)
        })?;
        let scope = app.asset_protocol_scope();
        for page in &pages {
            scope
                .allow_file(page)
                .map_err(|e| format!("无法加载 PDF 页面：{e}"))?;
        }
        // Keep the previous score usable until every page has succeeded.
        cache.replace(tab_id, dir);
        Ok(pages)
    })
    .await
    .map_err(|e| format!("PDF 导入任务失败：{e}"))?
}

#[cfg(not(windows))]
fn rasterize(
    _: &Path,
    _: &Path,
    _: Option<u32>,
    _: impl FnMut(u32, u32) -> bool,
) -> Result<Vec<PathBuf>, String> {
    Err("当前仅 Windows 版支持 PDF 导入".into())
}

#[cfg(windows)]
fn rasterize(
    path: &Path,
    dir: &Path,
    expected: Option<u32>,
    mut progress: impl FnMut(u32, u32) -> bool,
) -> Result<Vec<PathBuf>, String> {
    use windows::{
        core::HSTRING,
        Data::Pdf::{PdfDocument, PdfPage, PdfPageRenderOptions},
        Graphics::Imaging::BitmapEncoder,
        Storage::{
            StorageFile,
            Streams::{DataReader, InMemoryRandomAccessStream},
        },
        Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
        UI::Color,
    };

    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            // SAFETY: this guard is created only after RoInitialize on this worker.
            unsafe { RoUninitialize() }
        }
    }

    fn open(path: &Path) -> windows::core::Result<PdfDocument> {
        let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.get()?;
        PdfDocument::LoadFromFileAsync(&file)?.get()
    }

    fn render(page: &PdfPage, scale: f32) -> windows::core::Result<Vec<u8>> {
        let size = page.Size()?;
        let options = PdfPageRenderOptions::new()?;
        options.SetDestinationWidth(((size.Width * scale).round() as u32).max(1))?;
        options.SetDestinationHeight(((size.Height * scale).round() as u32).max(1))?;
        options.SetBitmapEncoderId(BitmapEncoder::PngEncoderId()?)?;
        options.SetBackgroundColor(Color {
            A: 255,
            R: 255,
            G: 255,
            B: 255,
        })?;
        options.SetIsIgnoringHighContrast(true)?;
        let stream = InMemoryRandomAccessStream::new()?;
        page.RenderWithOptionsToStreamAsync(&stream, &options)?
            .get()?;
        let input = stream.GetInputStreamAt(0)?;
        let reader = DataReader::CreateDataReader(&input)?;
        let len = stream.Size()? as u32;
        let read = reader.LoadAsync(len)?.get()?;
        if read != len || len < 24 {
            return Err(windows::core::Error::new(
                windows::Win32::Foundation::E_FAIL,
                "PDF 页面数据不完整",
            ));
        }
        let mut bytes = vec![0; len as usize];
        reader.ReadBytes(&mut bytes)?;
        Ok(bytes)
    }

    // SAFETY: synchronous worker, with a matching RoUninitialize on all return paths.
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }
        .map_err(|e| format!("无法初始化 Windows PDF 组件：{e}"))?;
    let _apartment = Apartment;
    let doc = open(path)
        .map_err(|e| format!("无法打开 PDF，请检查文件是否加密、损坏或不可访问。\n{e}"))?;
    let total = doc
        .PageCount()
        .map_err(|e| format!("无法读取 PDF 页数：{e}"))?;
    if total == 0 {
        return Err("PDF 中没有页面".into());
    }
    if let Some(wanted) = expected {
        if total != wanted {
            return Err(format!(
                "工程需要 {wanted} 页谱面，但 PDF 有 {total} 页。请恢复原文件后重试。"
            ));
        }
    }
    let mut pages = Vec::new();
    let mut pixels_per_dip = None;
    for index in 0..total {
        if !progress(index, total) {
            return Err("Canceled".into());
        }
        let n = index + 1;
        let page = doc
            .GetPage(index)
            .map_err(|e| format!("无法读取第 {n} 页：{e}"))?;
        let size = page
            .Size()
            .map_err(|e| format!("无法读取第 {n} 页尺寸：{e}"))?;
        let long_side = size.Width.max(size.Height);
        if !long_side.is_finite() || size.Width <= 0.0 || size.Height <= 0.0 {
            return Err(format!("第 {n} 页尺寸无效"));
        }
        // Windows.Data.Pdf applies display scaling even in DPI-unaware processes.
        // Measure a 96-DIP preview once, using the PNG IHDR pixel dimensions.
        let factor = match pixels_per_dip {
            Some(factor) => factor,
            None => {
                let preview =
                    render(&page, 96.0 / long_side).map_err(|e| format!("PDF 预览失败：{e}"))?;
                let w = u32::from_be_bytes(preview[16..20].try_into().unwrap());
                let h = u32::from_be_bytes(preview[20..24].try_into().unwrap());
                let factor = w.max(h).max(1) as f32 / 96.0;
                pixels_per_dip = Some(factor);
                factor
            }
        };
        // Aim for 300 dpi while bounding memory for large page sizes.
        let scale = (300.0_f32 / 96.0).min(4096.0 / long_side) / factor;
        let bytes = render(&page, scale).map_err(|e| format!("第 {n} 页转换失败：{e}"))?;
        page.Close()
            .map_err(|e| format!("无法关闭第 {n} 页：{e}"))?;
        let output = dir.join(format!("page-{n:04}.png"));
        std::fs::write(&output, bytes).map_err(|e| format!("无法写入第 {n} 页：{e}"))?;
        pages.push(output);
    }
    if !progress(total, total) {
        return Err("Canceled".into());
    }
    Ok(pages)
}

#[cfg(test)]
#[test]
fn pdf_cache_is_scoped_to_each_tab() {
    let cache = PdfCache::default();
    let insert = |id| {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("page.png");
        std::fs::write(&path, b"page").unwrap();
        cache.replace(id, dir);
        path
    };
    let first = insert(1);
    let second = insert(2);
    assert!(first.exists() && second.exists());
    let replacement = insert(1);
    assert!(!first.exists() && second.exists());
    cache.remove(2);
    assert!(!second.exists() && replacement.exists());
    cache.clear();
    assert!(!replacement.exists());
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::fmt::Write;
    use std::fs;

    // Two physical page sizes with simple vector marks. No external fixtures.
    fn sample_pdf() -> String {
        let draw = "10 10 50 10 re f\n";
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Count 2 /Kids [3 0 R 4 0 R] >>".to_string(),
            "<< /Type /Page /Parent 2 0 R /Resources << >> /MediaBox [0 0 144 216] /Contents 5 0 R >>".to_string(),
            "<< /Type /Page /Parent 2 0 R /Resources << >> /MediaBox [0 0 216 144] /Contents 5 0 R >>".to_string(),
            format!("<< /Length {} >>\nstream\n{draw}endstream",draw.len()),
        ];
        let mut pdf = String::from("%PDF-1.4\n");
        let mut offsets = String::new();
        for (i, obj) in objects.iter().enumerate() {
            writeln!(offsets, "{:010} 00000 n ", pdf.len()).unwrap();
            writeln!(pdf, "{} 0 obj\n{obj}\nendobj", i + 1).unwrap();
        }
        let start = pdf.len();
        write!(pdf,"xref\n0 6\n0000000000 65535 f \n{offsets}trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n").unwrap();
        pdf
    }

    #[test]
    fn imports_in_order_and_preserves_aspect_ratios() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("测试 谱面.PDF");
        fs::write(&path, sample_pdf()).unwrap();
        let mut events = Vec::new();
        let pages = rasterize(&path, dir.path(), Some(2), |done, total| {
            events.push((done, total));
            true
        })
        .unwrap();
        assert_eq!(events, [(0, 2), (1, 2), (2, 2)]);
        assert_eq!(pages.len(), 2);
        for (page, (w, h)) in pages.iter().zip([(600u32, 900u32), (900, 600)]) {
            let png = fs::read(page).unwrap();
            assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
            // Integer DIP rounding at fractional display scale can cost a pixel.
            assert!(u32::from_be_bytes(png[16..20].try_into().unwrap()).abs_diff(w) <= 3);
            assert!(u32::from_be_bytes(png[20..24].try_into().unwrap()).abs_diff(h) <= 3);
        }
    }

    #[test]
    fn rejects_damaged_or_changed_pdf_and_allows_cancel() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sample.pdf");
        fs::write(&path, sample_pdf()).unwrap();
        assert!(rasterize(&path, dir.path(), Some(3), |_, _| true)
            .unwrap_err()
            .contains("3 页"));
        assert_eq!(
            rasterize(&path, dir.path(), None, |_, _| false).unwrap_err(),
            "Canceled"
        );
        fs::write(&path, b"invalid").unwrap();
        assert!(rasterize(&path, dir.path(), None, |_, _| true).is_err());
    }
}
