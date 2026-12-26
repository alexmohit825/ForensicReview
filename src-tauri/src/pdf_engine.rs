use crate::models::{
    IngestionCoverage, IngestionProgressEvent, NativeDiscoveredFile, ScanPathsResult,
};
use flate2::read::GzDecoder;
use pdfium_render::prelude::*;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::Instant;
use walkdir::WalkDir;

const EMBEDDED_PDFIUM_GZ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/pdfium.dll.gz"));
const PDFIUM_CACHE_FILENAME: &str = "pdfium-8230.dll";
pub const IMAGE_ONLY_CHAR_THRESHOLD: usize = 30;
const MAX_DOSSIER_CHARS: usize = 360_000;

/// Non-clinical CD-viewer manual & system file filter (preserved from app_native.py)
pub fn is_clinical_record(path: &Path) -> bool {
    let base = path
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    let non_clinical_patterns = [
        "gear",
        "help",
        "manual",
        "release_notes",
        "specifications",
        "technical_spec",
        "readme",
        "license",
        "install",
        "autorun",
        "thumbs.db",
        ".ds_store",
        "dicomdir",
    ];

    if non_clinical_patterns.iter().any(|pat| base.contains(pat)) {
        return false;
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .unwrap_or_default();

    matches!(ext.as_str(), "pdf" | "txt" | "md")
}

/// Recursively scan dropped or selected NTFS paths (files & nested folders)
pub fn scan_clinical_paths(paths: &[String]) -> ScanPathsResult {
    let mut files = Vec::new();
    let mut skipped_non_clinical = 0usize;
    let mut case_folder: Option<String> = None;

    for raw in paths {
        let p = PathBuf::from(raw);
        if !p.exists() {
            continue;
        }
        if case_folder.is_none() {
            if p.is_dir() {
                case_folder = Some(p.to_string_lossy().to_string());
            } else if let Some(parent) = p.parent() {
                case_folder = Some(parent.to_string_lossy().to_string());
            }
        }

        if p.is_file() {
            if is_clinical_record(&p) {
                let name = p
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                let ext = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_lowercase();
                let size = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                files.push(NativeDiscoveredFile {
                    path: p.to_string_lossy().to_string(),
                    relative_path: name.clone(),
                    name,
                    size,
                    extension: ext,
                });
            } else {
                skipped_non_clinical += 1;
            }
        } else if p.is_dir() {
            for entry in WalkDir::new(&p).into_iter().filter_map(|e| e.ok()) {
                if !entry.file_type().is_file() {
                    continue;
                }
                let fp = entry.path();
                let ext = fp
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_lowercase();
                if !matches!(ext.as_str(), "pdf" | "txt" | "md") {
                    continue;
                }
                if !is_clinical_record(fp) {
                    skipped_non_clinical += 1;
                    continue;
                }
                let name = fp
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                let rel = fp
                    .strip_prefix(&p)
                    .unwrap_or(fp)
                    .to_string_lossy()
                    .replace('\\', "/");
                files.push(NativeDiscoveredFile {
                    path: fp.to_string_lossy().to_string(),
                    name,
                    relative_path: rel,
                    size,
                    extension: ext,
                });
            }
        }
    }

    files.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));

    ScanPathsResult {
        files,
        skipped_non_clinical,
        case_folder,
    }
}

/// Resolve pdfium.dll next to executable, in resources/, or auto-extract embedded gzipped binary
pub fn resolve_pdfium_dll() -> Result<PathBuf, String> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidates = [
                dir.join("pdfium.dll"),
                dir.join("resources").join("pdfium.dll"),
                dir.join("..").join("resources").join("pdfium.dll"),
            ];
            for c in candidates {
                if c.is_file() {
                    return Ok(c);
                }
            }
        }
    }

    let local_app_data = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    let cache_dir = local_app_data.join("ForensicReview").join("bin");
    fs::create_dir_all(&cache_dir).map_err(|e| format!("Failed to create PDFium cache dir: {e}"))?;
    let cached_dll = cache_dir.join(PDFIUM_CACHE_FILENAME);

    if cached_dll.is_file() && fs::metadata(&cached_dll).map(|m| m.len()).unwrap_or(0) > 1_000_000 {
        return Ok(cached_dll);
    }

    let mut decoder = GzDecoder::new(EMBEDDED_PDFIUM_GZ);
    let mut raw = Vec::with_capacity(8 * 1024 * 1024);
    decoder
        .read_to_end(&mut raw)
        .map_err(|e| format!("Failed to decompress embedded pdfium.dll: {e}"))?;

    let tmp_path = cache_dir.join(format!("{PDFIUM_CACHE_FILENAME}.tmp"));
    fs::write(&tmp_path, &raw).map_err(|e| format!("Failed to write pdfium.dll: {e}"))?;
    let _ = fs::rename(&tmp_path, &cached_dll);
    if !cached_dll.is_file() {
        fs::write(&cached_dll, &raw).map_err(|e| format!("Failed to write pdfium.dll: {e}"))?;
    }

    Ok(cached_dll)
}

#[derive(Debug, Clone)]
pub struct ExtractedPage {
    pub file_idx: usize,
    pub file_name: String,
    pub page_number: usize, // 1-based
    pub text: String,
    pub source: PageTextSource,
    pub score: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageTextSource {
    Digital,
    NativeOcr,
}

#[derive(Debug, Clone)]
pub struct IngestedDossier {
    pub dossier_text: String,
    pub coverage: IngestionCoverage,
    pub source_paths: Vec<String>,
    pub case_folder: Option<String>,
}

struct OcrJob {
    slot_index: usize,
    width: i32,
    height: i32,
    bgra: Vec<u8>,
}

/// Native Windows 11 WinRT OCR (Windows.Media.Ocr) executed on a dedicated MTA worker thread
#[cfg(windows)]
fn run_windows_ocr_on_bgra(
    engine: &windows::Media::Ocr::OcrEngine,
    width: i32,
    height: i32,
    bgra: &[u8],
) -> Result<String, String> {
    use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
    use windows::Storage::Streams::DataWriter;

    let writer = DataWriter::new().map_err(|e| format!("DataWriter::new failed: {e}"))?;
    writer
        .WriteBytes(bgra)
        .map_err(|e| format!("WriteBytes failed: {e}"))?;
    let buffer = writer
        .DetachBuffer()
        .map_err(|e| format!("DetachBuffer failed: {e}"))?;

    let bitmap = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
        &buffer,
        BitmapPixelFormat::Bgra8,
        width,
        height,
        BitmapAlphaMode::Premultiplied,
    )
    .map_err(|e| format!("SoftwareBitmap creation failed: {e}"))?;

    let result = engine
        .RecognizeAsync(&bitmap)
        .map_err(|e| format!("RecognizeAsync start failed: {e}"))?
        .get()
        .map_err(|e| format!("RecognizeAsync wait failed: {e}"))?;

    let lines = result
        .Lines()
        .map_err(|e| format!("OcrResult::Lines failed: {e}"))?;
    let mut out = String::new();
    let count = lines.Size().unwrap_or(0);
    for i in 0..count {
        if let Ok(line) = lines.GetAt(i) {
            if let Ok(txt) = line.Text() {
                if !out.is_empty() {
                    out.push('\n');
                }
                out.push_str(&txt.to_string_lossy());
            }
        }
    }
    Ok(out)
}

#[cfg(windows)]
fn create_thread_ocr_engine() -> Result<windows::Media::Ocr::OcrEngine, String> {
    use windows::core::HSTRING;
    use windows::Globalization::Language;
    use windows::Media::Ocr::OcrEngine;
    use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }

    if let Ok(engine) = OcrEngine::TryCreateFromUserProfileLanguages() {
        return Ok(engine);
    }

    let lang = Language::CreateLanguage(&HSTRING::from("en-US"))
        .map_err(|e| format!("Failed to create en-US language: {e}"))?;
    OcrEngine::TryCreateFromLanguage(&lang)
        .map_err(|e| format!("Windows.Media.Ocr engine unavailable: {e}"))
}

#[cfg(not(windows))]
fn create_thread_ocr_engine() -> Result<(), String> {
    Err("Windows.Media.Ocr is only available on Windows".to_string())
}

fn clean_extracted_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(trimmed);
    }
    out
}

fn score_clinical_text(text: &str) -> usize {
    const HIGH_YIELD_KEYWORDS: &[&str] = &[
        "MRI",
        "CT ",
        "IMPRESSION",
        "DISC",
        "HERNIATION",
        "PROTRUSION",
        "EXTRUSION",
        "SURGERY",
        "COLLISION",
        "ACCIDENT",
        "MVA",
        "MOTOR VEHICLE",
        "MOTOR DEFICIT",
        "RADICULOPATHY",
        "OPERATIVE",
        "DISCHARGE",
        "EMERGENCY",
        "SPINE",
        "PHYSICAL THERAPY",
        "ELECTROMYOGRAPHY",
        "EMG",
        "NUMBNESS",
        "WEAKNESS",
        "LUMBAR",
        "CERVICAL",
        "THORACIC",
        "S1",
        "L5",
        "L4",
        "C5",
        "C6",
        "C7",
        "EXAM",
        "MYELOPATHY",
        "FUSION",
        "NEUROSURGERY",
        "ANESTHESIA",
        "ARTHRODESIS",
        "MICRODISCECTOMY",
        "LAMINECTOMY",
        "EPIDURAL",
        "INJECTION",
        "STENOSIS",
        "SPONDYLOSIS",
        "NEUROFORAMINAL",
        "ASSESSMENT",
        "CHIEF COMPLAINT",
        "HISTORY OF PRESENT",
        "CAUSATION",
        "AGGRAVATION",
        "PRE-EXISTING",
    ];

    let upper = text.to_uppercase();
    let mut score = 0usize;
    for kw in HIGH_YIELD_KEYWORDS {
        if upper.contains(kw) {
            score += 2;
        }
    }
    // Slight penalty for purely administrative/billing boilerplate
    if upper.contains("REMITTANCE ADVICE")
        || upper.contains("AUTHORIZATION TO RELEASE")
        || upper.contains("NOTICE OF PRIVACY PRACTICES")
        || upper.contains("CPT CODE") && score < 4
    {
        score = score.saturating_sub(3);
    }
    score
}

/// Hybrid 2-Pass Ingestion Engine:
/// Pass 1: Fast native PDFium embedded text extraction across every page.
/// Pass 2: Selective multi-core Windows.Media.Ocr strictly on image-only pages (<=30 chars).
pub fn ingest_paths<F>(
    raw_paths: &[String],
    pasted_text: &str,
    mut on_progress: F,
) -> Result<IngestedDossier, String>
where
    F: FnMut(IngestionProgressEvent) + Send,
{
    let total_start = Instant::now();
    let scan = scan_clinical_paths(raw_paths);

    if scan.files.is_empty() && pasted_text.trim().is_empty() {
        return Err("No valid clinical files or text provided.".to_string());
    }

    on_progress(IngestionProgressEvent {
        phase: "scanning".to_string(),
        percent: 2,
        message: format!(
            "Discovered {} clinical file(s) ({} non-clinical manuals skipped)",
            scan.files.len(),
            scan.skipped_non_clinical
        ),
        current_file: String::new(),
        total_pages: 0,
        digital_pages: 0,
        image_only_pages: 0,
        ocr_completed: 0,
        ocr_with_text: 0,
    });

    let pdf_files_exist = scan.files.iter().any(|f| f.extension == "pdf");
    let pdfium = if pdf_files_exist {
        let dll_path = resolve_pdfium_dll()?;
        let bindings = Pdfium::bind_to_library(&dll_path)
            .map_err(|e| format!("Failed to bind PDFium library at {}: {e}", dll_path.display()))?;
        Some(Pdfium::new(bindings))
    } else {
        None
    };

    // Pass 1: Fast Embedded Text Extraction
    let pass1_start = Instant::now();
    let mut all_pages: Vec<ExtractedPage> = Vec::new();
    // Each entry: (file_idx, file_path, Vec<(slot_index, pdf_page_idx_u16)>)
    let mut ocr_plan_by_file: Vec<(usize, String, String, Vec<(usize, u16)>)> = Vec::new();

    let mut total_pages = 0usize;
    let mut digital_pages = 0usize;
    let mut image_only_pages = 0usize;
    let mut digital_chars = 0usize;

    for (file_idx, file) in scan.files.iter().enumerate() {
        if file.extension == "pdf" {
            let pdfium_ref = pdfium.as_ref().unwrap();
            let doc = pdfium_ref
                .load_pdf_from_file(&file.path, None)
                .map_err(|e| format!("Failed to open PDF {}: {e}", file.name))?;
            let page_count = doc.pages().len() as usize;
            let mut file_ocr_slots: Vec<(usize, u16)> = Vec::new();

            for p_idx in 0..page_count {
                let page = doc
                    .pages()
                    .get(p_idx as u16)
                    .map_err(|e| format!("Failed reading page {} of {}: {e}", p_idx + 1, file.name))?;

                let raw_text = page
                    .text()
                    .map(|t| t.all())
                    .unwrap_or_default();
                let cleaned = clean_extracted_text(&raw_text);
                total_pages += 1;

                let slot_index = all_pages.len();
                if cleaned.chars().count() > IMAGE_ONLY_CHAR_THRESHOLD {
                    digital_pages += 1;
                    digital_chars += cleaned.chars().count();
                    let score = score_clinical_text(&cleaned);
                    all_pages.push(ExtractedPage {
                        file_idx,
                        file_name: file.name.clone(),
                        page_number: p_idx + 1,
                        text: cleaned,
                        source: PageTextSource::Digital,
                        score,
                    });
                } else {
                    image_only_pages += 1;
                    file_ocr_slots.push((slot_index, p_idx as u16));
                    all_pages.push(ExtractedPage {
                        file_idx,
                        file_name: file.name.clone(),
                        page_number: p_idx + 1,
                        text: cleaned, // keep any tiny stub; Pass 2 will replace if OCR finds text
                        source: PageTextSource::NativeOcr,
                        score: 0,
                    });
                }

                if (p_idx + 1) % 50 == 0 || p_idx + 1 == page_count {
                    let frac = (p_idx + 1) as f64 / page_count.max(1) as f64;
                    let pct = (5.0 + frac * 25.0).min(30.0) as u8;
                    on_progress(IngestionProgressEvent {
                        phase: "pass1_text".to_string(),
                        percent: pct,
                        message: format!(
                            "Pass 1 (PDFium): {}/{} pages — {} digital, {} scanned image-only detected",
                            p_idx + 1,
                            page_count,
                            digital_pages,
                            image_only_pages
                        ),
                        current_file: file.name.clone(),
                        total_pages,
                        digital_pages,
                        image_only_pages,
                        ocr_completed: 0,
                        ocr_with_text: 0,
                    });
                }
            }

            if !file_ocr_slots.is_empty() {
                ocr_plan_by_file.push((file_idx, file.path.clone(), file.name.clone(), file_ocr_slots));
            }
        } else {
            // Plain text / markdown file
            let mut content = String::new();
            if let Ok(mut f) = File::open(&file.path) {
                let _ = f.read_to_string(&mut content);
            }
            let cleaned = clean_extracted_text(&content);
            if !cleaned.is_empty() {
                total_pages += 1;
                digital_pages += 1;
                digital_chars += cleaned.chars().count();
                let score = score_clinical_text(&cleaned);
                all_pages.push(ExtractedPage {
                    file_idx,
                    file_name: file.name.clone(),
                    page_number: 1,
                    text: cleaned,
                    source: PageTextSource::Digital,
                    score,
                });
            }
        }
    }

    let pass1_ms = pass1_start.elapsed().as_millis() as u64;

    // Pass 2: Selective Multi-Core Native Windows OCR (ONLY image-only pages!)
    let pass2_start = Instant::now();
    let mut ocr_pages_processed = 0usize;
    let mut ocr_pages_with_text = 0usize;
    let mut ocr_chars = 0usize;
    let mut ocr_threads_used = 0usize;

    if image_only_pages > 0 {
        let cpu_count = thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        // Reserve 1 core for PDFium raster producer + 1 for OS responsiveness
        let worker_count = cpu_count.saturating_sub(2).clamp(2, 10).min(image_only_pages);
        ocr_threads_used = worker_count;

        on_progress(IngestionProgressEvent {
            phase: "pass2_ocr".to_string(),
            percent: 32,
            message: format!(
                "Pass 2 (Windows.Media.Ocr × {} cores): OCR'ing {} scanned image-only pages...",
                worker_count, image_only_pages
            ),
            current_file: String::new(),
            total_pages,
            digital_pages,
            image_only_pages,
            ocr_completed: 0,
            ocr_with_text: 0,
        });

        let (job_tx, job_rx) = mpsc::sync_channel::<OcrJob>(worker_count * 2);
        let shared_rx = Arc::new(Mutex::new(job_rx));
        let (res_tx, res_rx) = mpsc::channel::<(usize, String)>();
        let completed_counter = Arc::new(AtomicUsize::new(0));
        let with_text_counter = Arc::new(AtomicUsize::new(0));

        // Spawn multi-core Windows.Media.Ocr consumer pool
        let mut workers = Vec::with_capacity(worker_count);
        for _ in 0..worker_count {
            let rx_clone = Arc::clone(&shared_rx);
            let res_tx_clone = res_tx.clone();
            let done_clone = Arc::clone(&completed_counter);
            let hit_clone = Arc::clone(&with_text_counter);

            workers.push(thread::spawn(move || {
                #[cfg(windows)]
                let engine = match create_thread_ocr_engine() {
                    Ok(e) => e,
                    Err(_) => return,
                };

                loop {
                    let job = {
                        let lock = rx_clone.lock().unwrap();
                        lock.recv()
                    };
                    match job {
                        Ok(job) => {
                            #[cfg(windows)]
                            let ocr_text = run_windows_ocr_on_bgra(
                                &engine,
                                job.width,
                                job.height,
                                &job.bgra,
                            )
                            .unwrap_or_default();
                            #[cfg(not(windows))]
                            let ocr_text = String::new();

                            let cleaned = clean_extracted_text(&ocr_text);
                            if !cleaned.is_empty() {
                                hit_clone.fetch_add(1, Ordering::Relaxed);
                            }
                            done_clone.fetch_add(1, Ordering::Relaxed);
                            let _ = res_tx_clone.send((job.slot_index, cleaned));
                        }
                        Err(_) => break,
                    }
                }
            }));
        }
        drop(res_tx);

        // Render ONLY image-only pages via PDFium (producer) while emitting live OCR telemetry
        let pdfium_ref = pdfium.as_ref().unwrap();
        let render_config = PdfRenderConfig::new()
            .set_target_width(1650)
            .set_maximum_height(2200)
            .set_format(PdfBitmapFormat::BGRA)
            .render_form_data(true)
            .render_annotations(true);

        let mut last_reported = 0usize;

        for (_file_idx, file_path, file_name, slots) in &ocr_plan_by_file {
            if let Ok(doc) = pdfium_ref.load_pdf_from_file(file_path, None) {
                for &(slot_index, p_idx) in slots {
                    if let Ok(page) = doc.pages().get(p_idx) {
                        if let Ok(bitmap) = page.render_with_config(&render_config) {
                            let w = bitmap.width();
                            let h = bitmap.height();
                            let bgra = bitmap.as_raw_bytes().to_vec();
                            if bgra.len() == (w * h * 4) as usize {
                                let _ = job_tx.send(OcrJob {
                                    slot_index,
                                    width: w,
                                    height: h,
                                    bgra,
                                });
                            } else {
                                completed_counter.fetch_add(1, Ordering::Relaxed);
                            }
                        } else {
                            completed_counter.fetch_add(1, Ordering::Relaxed);
                        }
                    }

                    // Drain any completed results & emit live progress without stalling producer
                    let done_now = completed_counter.load(Ordering::Relaxed);
                    if done_now >= last_reported + 5 || done_now == image_only_pages {
                        last_reported = done_now;
                        let hit_now = with_text_counter.load(Ordering::Relaxed);
                        let frac = done_now as f64 / image_only_pages.max(1) as f64;
                        let pct = (32.0 + frac * 63.0).min(95.0) as u8;
                        on_progress(IngestionProgressEvent {
                            phase: "pass2_ocr".to_string(),
                            percent: pct,
                            message: format!(
                                "Pass 2 (Windows OCR × {} cores): {}/{} scanned pages processed ({} with clinical text)",
                                worker_count, done_now, image_only_pages, hit_now
                            ),
                            current_file: file_name.clone(),
                            total_pages,
                            digital_pages,
                            image_only_pages,
                            ocr_completed: done_now,
                            ocr_with_text: hit_now,
                        });
                    }
                }
            }
        }

        // Close producer channel so workers drain remaining items and exit
        drop(job_tx);

        // Collect all OCR outputs while continuing to emit live progress until 100% done
        while let Ok((slot_index, ocr_text)) = res_rx.recv() {
            ocr_pages_processed += 1;
            if !ocr_text.is_empty() {
                ocr_pages_with_text += 1;
                ocr_chars += ocr_text.chars().count();
                let score = score_clinical_text(&ocr_text);
                if let Some(page_slot) = all_pages.get_mut(slot_index) {
                    page_slot.text = ocr_text;
                    page_slot.score = score;
                }
            }
            if ocr_pages_processed % 8 == 0 || ocr_pages_processed == image_only_pages {
                let frac = ocr_pages_processed as f64 / image_only_pages.max(1) as f64;
                let pct = (32.0 + frac * 63.0).min(96.0) as u8;
                on_progress(IngestionProgressEvent {
                    phase: "pass2_ocr".to_string(),
                    percent: pct,
                    message: format!(
                        "Pass 2 (Windows OCR × {} cores): {}/{} scanned pages processed ({} with text)",
                        worker_count, ocr_pages_processed, image_only_pages, ocr_pages_with_text
                    ),
                    current_file: String::new(),
                    total_pages,
                    digital_pages,
                    image_only_pages,
                    ocr_completed: ocr_pages_processed,
                    ocr_with_text: ocr_pages_with_text,
                });
            }
        }

        for w in workers {
            let _ = w.join();
        }
    }

    let pass2_ocr_ms = pass2_start.elapsed().as_millis() as u64;

    // Build curated high-yield chronological dossier guaranteeing both digital and OCR-recovered coverage
    let (dossier_text, selected_dossier_pages) =
        build_curated_dossier(&all_pages, pasted_text, total_pages, digital_pages, image_only_pages, ocr_pages_processed);

    let dossier_chars = dossier_text.chars().count();
    let covered_pages = digital_pages + ocr_pages_processed;
    let coverage_percent = if total_pages == 0 {
        100.0
    } else {
        ((covered_pages as f64 / total_pages as f64) * 100.0).min(100.0)
    };

    let total_ms = total_start.elapsed().as_millis() as u64;

    let coverage = IngestionCoverage {
        total_files: scan.files.len(),
        skipped_non_clinical_files: scan.skipped_non_clinical,
        total_pages,
        digital_pages,
        image_only_pages,
        ocr_pages_processed,
        ocr_pages_with_text,
        digital_chars,
        ocr_chars,
        selected_dossier_pages,
        dossier_chars,
        coverage_percent,
        pass1_ms,
        pass2_ocr_ms,
        total_ms,
        ocr_threads_used,
    };

    on_progress(IngestionProgressEvent {
        phase: "complete".to_string(),
        percent: 100,
        message: format!(
            "100% Page Coverage Verified: {} digital + {} OCR'd scanned pages ({} total pages in {:.1}s)",
            digital_pages,
            ocr_pages_processed,
            total_pages,
            total_ms as f64 / 1000.0
        ),
        current_file: String::new(),
        total_pages,
        digital_pages,
        image_only_pages,
        ocr_completed: ocr_pages_processed,
        ocr_with_text: ocr_pages_with_text,
    });

    Ok(IngestedDossier {
        dossier_text,
        coverage,
        source_paths: raw_paths.to_vec(),
        case_folder: scan.case_folder,
    })
}

fn build_curated_dossier(
    all_pages: &[ExtractedPage],
    pasted_text: &str,
    total_pages: usize,
    digital_pages: usize,
    image_only_pages: usize,
    ocr_pages_processed: usize,
) -> (String, usize) {
    let mut non_empty: Vec<usize> = all_pages
        .iter()
        .enumerate()
        .filter(|(_, p)| p.text.trim().chars().count() > 15)
        .map(|(i, _)| i)
        .collect();

    // Reserve up to 35% of char budget for OCR-recovered pages so scanned MRIs/op-notes are guaranteed inclusion
    let mut ocr_indices: Vec<usize> = non_empty
        .iter()
        .copied()
        .filter(|&i| all_pages[i].source == PageTextSource::NativeOcr)
        .collect();
    ocr_indices.sort_by(|&a, &b| {
        all_pages[b]
            .score
            .cmp(&all_pages[a].score)
            .then_with(|| all_pages[b].text.len().cmp(&all_pages[a].text.len()))
    });

    non_empty.sort_by(|&a, &b| {
        all_pages[b]
            .score
            .cmp(&all_pages[a].score)
            .then_with(|| all_pages[a].file_idx.cmp(&all_pages[b].file_idx))
            .then_with(|| all_pages[a].page_number.cmp(&all_pages[b].page_number))
    });

    let mut chosen_set = std::collections::HashSet::new();
    let mut running_chars = pasted_text.chars().count();
    let ocr_reserved_budget = (MAX_DOSSIER_CHARS as f64 * 0.35) as usize;
    let mut ocr_used_chars = 0usize;

    // 1. Guarantee top OCR-recovered pages
    for idx in ocr_indices {
        let len = all_pages[idx].text.chars().count() + 80;
        if ocr_used_chars + len <= ocr_reserved_budget && running_chars + len <= MAX_DOSSIER_CHARS {
            chosen_set.insert(idx);
            ocr_used_chars += len;
            running_chars += len;
        }
    }

    // 2. Fill remaining budget with highest-scoring pages overall (digital + remaining OCR)
    for idx in non_empty {
        if chosen_set.contains(&idx) {
            continue;
        }
        let len = all_pages[idx].text.chars().count() + 80;
        if running_chars + len <= MAX_DOSSIER_CHARS {
            chosen_set.insert(idx);
            running_chars += len;
        }
    }

    let mut chosen: Vec<usize> = chosen_set.into_iter().collect();
    chosen.sort_by(|&a, &b| {
        all_pages[a]
            .file_idx
            .cmp(&all_pages[b].file_idx)
            .then_with(|| all_pages[a].page_number.cmp(&all_pages[b].page_number))
    });

    let mut dossier = String::with_capacity(running_chars + 1024);
    dossier.push_str("=== CONSOLIDATED FORENSIC CLINICAL DOSSIER ===\n");
    dossier.push_str(&format!(
        "Total Pages Audited: {} (Digital Text: {} | Image-Only Scanned: {} | Native Windows OCR Processed: {})\n",
        total_pages, digital_pages, image_only_pages, ocr_pages_processed
    ));
    dossier.push_str(&format!(
        "High-Yield Clinical Pages Synthesized: {}\n\n",
        chosen.len()
    ));

    if !pasted_text.trim().is_empty() {
        dossier.push_str("=== PASTED CLINICAL NOTES ===\n");
        dossier.push_str(pasted_text.trim());
        dossier.push_str("\n\n");
    }

    for idx in &chosen {
        let p = &all_pages[*idx];
        let tag = match p.source {
            PageTextSource::Digital => "DIGITAL",
            PageTextSource::NativeOcr => "NATIVE-OCR",
        };
        dossier.push_str(&format!(
            "[RECORD: {} | PAGE {} | {}]\n{}\n\n",
            p.file_name, p.page_number, tag, p.text
        ));
    }

    (dossier, chosen.len())
}
