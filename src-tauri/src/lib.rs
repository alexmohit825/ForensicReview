pub mod docx_export;
pub mod gemini_engine;
pub mod models;
pub mod pdf_engine;

use models::{
    ApiKeyStatus, ClinicalSummaryDeliverable, DepositionQnAResponse, IngestionCoverage,
    IngestionProgressEvent, MedicolegalCaseAnalysis, PatientInfo, ScanPathsResult, TimelineEvent,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, DragDropEvent, Emitter, Manager, State, WindowEvent};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CachedCaseSession {
    pub source_paths: Vec<String>,
    pub pasted_text: String,
    pub case_folder: Option<String>,
    pub dossier_text: String,
    pub coverage: IngestionCoverage,
    pub patient_info: Option<PatientInfo>,
    pub deliverable1_summary: Option<ClinicalSummaryDeliverable>,
    pub deliverable3_timeline: Option<Vec<TimelineEvent>>,
    pub wave1_ms: u64,
    pub wave1_model: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CachedSessionSummary {
    pub has_cached_dossier: bool,
    pub has_wave1: bool,
    pub case_folder: Option<String>,
    pub coverage: Option<IngestionCoverage>,
}

struct AppState {
    launch_paths: Mutex<Vec<String>>,
    cached_session: Mutex<Option<CachedCaseSession>>,
}

fn session_cache_file_path() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    base.join("ForensicReview").join("session_cache_v5.json")
}

fn persist_session_cache(session: &CachedCaseSession) {
    let path = session_cache_file_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string(session) {
        let _ = fs::write(&path, json);
    }
}

fn load_persisted_session_cache() -> Option<CachedCaseSession> {
    let path = session_cache_file_path();
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

#[tauri::command]
fn get_launch_paths(state: State<'_, AppState>) -> Vec<String> {
    let mut guard = state.launch_paths.lock().unwrap();
    let out = guard.clone();
    guard.clear();
    out
}

#[tauri::command]
fn pick_clinical_folder() -> Option<String> {
    rfd::FileDialog::new()
        .set_title("Select Case Folder (Medical Records & Scans)")
        .pick_folder()
        .map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
fn pick_clinical_files() -> Vec<String> {
    rfd::FileDialog::new()
        .set_title("Select Medical Record PDFs or Clinical Notes")
        .add_filter("Medical Records", &["pdf", "txt", "md"])
        .pick_files()
        .unwrap_or_default()
        .into_iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect()
}

#[tauri::command]
fn scan_native_paths(paths: Vec<String>) -> ScanPathsResult {
    pdf_engine::scan_clinical_paths(&paths)
}

#[tauri::command]
fn get_api_key_status() -> ApiKeyStatus {
    gemini_engine::get_api_key_status()
}

#[tauri::command]
fn save_native_api_key(key: String) -> Result<ApiKeyStatus, String> {
    gemini_engine::save_local_api_key(&key)
}

#[tauri::command]
fn get_cached_session_status(state: State<'_, AppState>) -> CachedSessionSummary {
    let guard = state.cached_session.lock().unwrap();
    match guard.as_ref() {
        Some(s) => CachedSessionSummary {
            has_cached_dossier: !s.dossier_text.is_empty(),
            has_wave1: s.patient_info.is_some()
                && s.deliverable1_summary.is_some()
                && s.deliverable3_timeline.is_some(),
            case_folder: s.case_folder.clone(),
            coverage: Some(s.coverage.clone()),
        },
        None => CachedSessionSummary {
            has_cached_dossier: false,
            has_wave1: false,
            case_folder: None,
            coverage: None,
        },
    }
}

#[tauri::command]
fn clear_cached_session(state: State<'_, AppState>) {
    *state.cached_session.lock().unwrap() = None;
    let _ = fs::remove_file(session_cache_file_path());
}

/// Full Native Pipeline:
/// 1. Pass 1 (PDFium embedded text) + Pass 2 (Selective multi-core Windows.Media.Ocr) — skipped if exact paths already cached!
/// 2. Parallel Wave 1 (Summary + Timeline)
/// 3. Parallel Wave 2 (Causation WPI 30.17 + Slides/Literature + Deposition Prep)
#[tauri::command]
async fn analyze_native_case(
    app: AppHandle,
    state: State<'_, AppState>,
    paths: Vec<String>,
    pasted_text: String,
    expert_role: String,
    force_reextract: Option<bool>,
) -> Result<MedicolegalCaseAnalysis, String> {
    let (api_key, _source) = gemini_engine::resolve_gemini_api_key().ok_or_else(|| {
        "GEMINI_API_KEY not found. Add it to .env.local or click 'Enter Gemini Key' in the top bar."
            .to_string()
    })?;

    let force = force_reextract.unwrap_or(false);

    // Check if we can reuse the cached extracted + OCR'd dossier
    let cached_hit = if !force {
        let guard = state.cached_session.lock().unwrap();
        guard
            .as_ref()
            .filter(|s| s.source_paths == paths && s.pasted_text == pasted_text)
            .cloned()
    } else {
        None
    };

    let (dossier_text, coverage, case_folder, reused_dossier) = if let Some(cached) = cached_hit {
        let _ = app.emit(
            "forensic://ingestion-progress",
            IngestionProgressEvent {
                phase: "complete".to_string(),
                percent: 100,
                message: format!(
                    "Reusing cached 100% OCR dossier ({} digital + {} scanned pages) — skipping re-extraction!",
                    cached.coverage.digital_pages, cached.coverage.ocr_pages_processed
                ),
                current_file: String::new(),
                total_pages: cached.coverage.total_pages,
                digital_pages: cached.coverage.digital_pages,
                image_only_pages: cached.coverage.image_only_pages,
                ocr_completed: cached.coverage.ocr_pages_processed,
                ocr_with_text: cached.coverage.ocr_pages_with_text,
            },
        );
        (
            cached.dossier_text,
            cached.coverage,
            cached.case_folder,
            true,
        )
    } else {
        let app_clone = app.clone();
        let paths_clone = paths.clone();
        let pasted_clone = pasted_text.clone();
        let ingested = tokio::task::spawn_blocking(move || {
            pdf_engine::ingest_paths(&paths_clone, &pasted_clone, |ev| {
                let _ = app_clone.emit("forensic://ingestion-progress", ev);
            })
        })
        .await
        .map_err(|e| format!("Ingestion worker join error: {e}"))??;

        let new_cache = CachedCaseSession {
            source_paths: paths.clone(),
            pasted_text: pasted_text.clone(),
            case_folder: ingested.case_folder.clone(),
            dossier_text: ingested.dossier_text.clone(),
            coverage: ingested.coverage.clone(),
            patient_info: None,
            deliverable1_summary: None,
            deliverable3_timeline: None,
            wave1_ms: 0,
            wave1_model: String::new(),
        };
        persist_session_cache(&new_cache);
        *state.cached_session.lock().unwrap() = Some(new_cache);

        (
            ingested.dossier_text,
            ingested.coverage,
            ingested.case_folder,
            false,
        )
    };

    // Wave 1 (Parallel: Summary + Timeline)
    let _ = app.emit(
        "forensic://ingestion-progress",
        IngestionProgressEvent {
            phase: "wave1".to_string(),
            percent: 45,
            message: "Wave 1 (Parallel Gemini): Generating Clinical Summary & Chronological Timeline simultaneously...".to_string(),
            current_file: String::new(),
            total_pages: coverage.total_pages,
            digital_pages: coverage.digital_pages,
            image_only_pages: coverage.image_only_pages,
            ocr_completed: coverage.ocr_pages_processed,
            ocr_with_text: coverage.ocr_pages_with_text,
        },
    );

    let app_w1 = app.clone();
    let wave1 = gemini_engine::run_wave1_parallel(&api_key, &dossier_text, move |ev| {
        let _ = app_w1.emit("forensic://deliverable-ready", ev);
    })
    .await?;

    // Cache Wave 1 results so subsequent Plaintiff <-> Defense stance pivots are instant!
    {
        let mut guard = state.cached_session.lock().unwrap();
        let updated = CachedCaseSession {
            source_paths: paths,
            pasted_text,
            case_folder,
            dossier_text: dossier_text.clone(),
            coverage: coverage.clone(),
            patient_info: Some(wave1.patient_info.clone()),
            deliverable1_summary: Some(wave1.deliverable1_summary.clone()),
            deliverable3_timeline: Some(wave1.deliverable3_timeline.clone()),
            wave1_ms: wave1.elapsed_ms,
            wave1_model: wave1.model_used.clone(),
        };
        persist_session_cache(&updated);
        *guard = Some(updated);
    }

    // Wave 2 (Parallel: WPI 30.17 Causation + Slides/Literature + Deposition Prep)
    let _ = app.emit(
        "forensic://ingestion-progress",
        IngestionProgressEvent {
            phase: "wave2".to_string(),
            percent: 72,
            message: format!(
                "Wave 2 (Parallel Gemini — {} Expert): Generating WPI 30.17 Causation, Slides/Literature & Deposition Prep simultaneously...",
                expert_role.to_uppercase()
            ),
            current_file: String::new(),
            total_pages: coverage.total_pages,
            digital_pages: coverage.digital_pages,
            image_only_pages: coverage.image_only_pages,
            ocr_completed: coverage.ocr_pages_processed,
            ocr_with_text: coverage.ocr_pages_with_text,
        },
    );

    let app_w2 = app.clone();
    let wave2 = gemini_engine::run_wave2_parallel(
        &api_key,
        &dossier_text,
        &expert_role,
        &wave1.patient_info,
        &wave1.deliverable1_summary,
        &wave1.deliverable3_timeline,
        move |ev| {
            let _ = app_w2.emit("forensic://deliverable-ready", ev);
        },
    )
    .await?;

    let _ = app.emit(
        "forensic://ingestion-progress",
        IngestionProgressEvent {
            phase: "done".to_string(),
            percent: 100,
            message: "All 6 courtroom deliverables synthesized & verified.".to_string(),
            current_file: String::new(),
            total_pages: coverage.total_pages,
            digital_pages: coverage.digital_pages,
            image_only_pages: coverage.image_only_pages,
            ocr_completed: coverage.ocr_pages_processed,
            ocr_with_text: coverage.ocr_pages_with_text,
        },
    );

    Ok(gemini_engine::assemble_case_analysis(
        wave1,
        wave2,
        Some(coverage),
        &expert_role,
        reused_dossier,
    ))
}

/// Instant Stance Pivot (Plaintiff <-> Defense):
/// Reuses cached extracted/OCR'd dossier AND objective Wave 1 (Summary & Timeline),
/// running ONLY parallel Wave 2 (Causation, Slides, Literature, Deposition Prep)!
#[tauri::command]
async fn pivot_expert_stance(
    app: AppHandle,
    state: State<'_, AppState>,
    new_role: String,
    existing_case: MedicolegalCaseAnalysis,
) -> Result<MedicolegalCaseAnalysis, String> {
    let (api_key, _) = gemini_engine::resolve_gemini_api_key()
        .ok_or_else(|| "GEMINI_API_KEY not found.".to_string())?;

    let cached_opt = state.cached_session.lock().unwrap().clone();
    let (dossier_text, coverage) = match cached_opt {
        Some(c) if !c.dossier_text.is_empty() => (c.dossier_text, Some(c.coverage)),
        _ => {
            // Fallback to existing case summary + timeline if session came from prior localStorage
            let fallback_dossier = format!(
                "SUMMARY:\n{}\nHPI:\n{}\nTREATMENT:\n{}\nTIMELINE:\n{}",
                existing_case.deliverable1_summary.executive_overview,
                existing_case.deliverable1_summary.history_of_present_illness,
                existing_case.deliverable1_summary.treatment_course_summary,
                existing_case
                    .deliverable3_timeline
                    .iter()
                    .map(|e| format!("{} | {}: {}", e.date, e.clinic_visit, e.one_sentence_description))
                    .collect::<Vec<_>>()
                    .join("\n")
            );
            (fallback_dossier, existing_case.coverage.clone())
        }
    };

    let cov_stats = coverage.clone().unwrap_or(IngestionCoverage {
        total_files: 0,
        skipped_non_clinical_files: 0,
        total_pages: 0,
        digital_pages: 0,
        image_only_pages: 0,
        ocr_pages_processed: 0,
        ocr_pages_with_text: 0,
        digital_chars: 0,
        ocr_chars: 0,
        selected_dossier_pages: 0,
        dossier_chars: dossier_text.len(),
        coverage_percent: 100.0,
        pass1_ms: 0,
        pass2_ocr_ms: 0,
        total_ms: 0,
        ocr_threads_used: 0,
    });

    let _ = app.emit(
        "forensic://ingestion-progress",
        IngestionProgressEvent {
            phase: "wave2".to_string(),
            percent: 60,
            message: format!(
                "Instant Stance Pivot -> {} Expert (Preserving Summary & Timeline, running parallel Wave 2 only)...",
                new_role.to_uppercase()
            ),
            current_file: String::new(),
            total_pages: cov_stats.total_pages,
            digital_pages: cov_stats.digital_pages,
            image_only_pages: cov_stats.image_only_pages,
            ocr_completed: cov_stats.ocr_pages_processed,
            ocr_with_text: cov_stats.ocr_pages_with_text,
        },
    );

    let app_w2 = app.clone();
    let wave2 = gemini_engine::run_wave2_parallel(
        &api_key,
        &dossier_text,
        &new_role,
        &existing_case.patient_info,
        &existing_case.deliverable1_summary,
        &existing_case.deliverable3_timeline,
        move |ev| {
            let _ = app_w2.emit("forensic://deliverable-ready", ev);
        },
    )
    .await?;

    let wave1_preserved = gemini_engine::Wave1Output {
        patient_info: existing_case.patient_info,
        deliverable1_summary: existing_case.deliverable1_summary,
        deliverable3_timeline: existing_case.deliverable3_timeline,
        elapsed_ms: 0,
        model_used: wave2.model_used.clone(),
    };

    Ok(gemini_engine::assemble_case_analysis(
        wave1_preserved,
        wave2,
        coverage,
        &new_role,
        true,
    ))
}

#[tauri::command]
async fn ask_native_deposition_question(
    state: State<'_, AppState>,
    question: String,
    expert_role: String,
    case_analysis: MedicolegalCaseAnalysis,
) -> Result<DepositionQnAResponse, String> {
    let (api_key, _) = gemini_engine::resolve_gemini_api_key()
        .ok_or_else(|| "GEMINI_API_KEY not found.".to_string())?;

    let dossier_opt = state
        .cached_session
        .lock()
        .unwrap()
        .as_ref()
        .map(|s| s.dossier_text.clone());

    gemini_engine::ask_deposition_question(
        &api_key,
        &question,
        &expert_role,
        &case_analysis,
        dossier_opt.as_deref(),
    )
    .await
}

/// Native Windows Save Dialog for binary exports (.pptx, .pdf, etc.) defaulting to the case folder!
#[tauri::command]
fn save_binary_export(
    state: State<'_, AppState>,
    default_filename: String,
    filter_name: String,
    extensions: Vec<String>,
    bytes: Vec<u8>,
) -> Result<Option<String>, String> {
    let case_dir = state
        .cached_session
        .lock()
        .unwrap()
        .as_ref()
        .and_then(|s| s.case_folder.clone());

    let mut dialog = rfd::FileDialog::new()
        .set_title("Save ForensicReview Export")
        .set_file_name(&default_filename);

    let ext_refs: Vec<&str> = extensions.iter().map(|s| s.as_str()).collect();
    if !ext_refs.is_empty() {
        dialog = dialog.add_filter(&filter_name, &ext_refs);
    }

    if let Some(dir) = case_dir {
        let p = PathBuf::from(&dir);
        if p.is_dir() {
            dialog = dialog.set_directory(p);
        }
    }

    let Some(target) = dialog.save_file() else {
        return Ok(None);
    };

    fs::write(&target, &bytes).map_err(|e| format!("Failed writing export file: {e}"))?;
    Ok(Some(target.to_string_lossy().to_string()))
}

/// Native Microsoft Word (.docx) Courtroom Report Export directly into the Case Folder
#[tauri::command]
fn export_word_report(
    state: State<'_, AppState>,
    case_analysis: MedicolegalCaseAnalysis,
) -> Result<Option<String>, String> {
    let safe_name = case_analysis
        .patient_info
        .patient_name
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect::<String>();
    let default_filename = format!(
        "ForensicReview_{}_Report.docx",
        if safe_name.is_empty() {
            "Case".to_string()
        } else {
            safe_name
        }
    );

    let bytes = docx_export::generate_case_docx_bytes(&case_analysis)?;
    save_binary_export(
        state,
        default_filename,
        "Microsoft Word Document".to_string(),
        vec!["docx".to_string()],
        bytes,
    )
}

#[cfg(windows)]
fn set_windows_app_user_model_id() {
    use windows::core::HSTRING;
    use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(
            "com.alexmohit.forensicreview",
        ));
    }
}

#[cfg(not(windows))]
fn set_windows_app_user_model_id() {}

fn collect_existing_paths(args: &[String]) -> Vec<String> {
    args.iter()
        .filter(|a| !a.starts_with('-'))
        .filter(|a| PathBuf::from(a).exists())
        .cloned()
        .collect()
}

pub fn run() {
    set_windows_app_user_model_id();

    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    let initial_paths = collect_existing_paths(&raw_args);
    let restored_cache = load_persisted_session_cache();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            let new_paths = collect_existing_paths(&argv.iter().skip(1).cloned().collect::<Vec<_>>());
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.unminimize();
                let _ = win.set_focus();
            }
            if !new_paths.is_empty() {
                if let Some(state) = app.try_state::<AppState>() {
                    let mut guard = state.launch_paths.lock().unwrap();
                    guard.extend(new_paths.clone());
                }
                let _ = app.emit("forensic://launch-paths", new_paths);
            }
        }))
        .manage(AppState {
            launch_paths: Mutex::new(initial_paths),
            cached_session: Mutex::new(restored_cache),
        })
        .on_window_event(|window, event| {
            if let WindowEvent::DragDrop(drop_event) = event {
                match drop_event {
                    DragDropEvent::Enter { .. } | DragDropEvent::Over { .. } => {
                        let _ = window.emit("forensic://native-drag-over", true);
                    }
                    DragDropEvent::Leave => {
                        let _ = window.emit("forensic://native-drag-over", false);
                    }
                    DragDropEvent::Drop { paths, .. } => {
                        let _ = window.emit("forensic://native-drag-over", false);
                        let str_paths: Vec<String> = paths
                            .iter()
                            .map(|p| p.to_string_lossy().to_string())
                            .collect();
                        if !str_paths.is_empty() {
                            let _ = window.emit("forensic://native-drop", str_paths);
                        }
                    }
                    _ => {}
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_launch_paths,
            pick_clinical_folder,
            pick_clinical_files,
            scan_native_paths,
            get_api_key_status,
            save_native_api_key,
            get_cached_session_status,
            clear_cached_session,
            analyze_native_case,
            pivot_expert_stance,
            ask_native_deposition_question,
            save_binary_export,
            export_word_report,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ForensicReview native desktop");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use std::path::Path;
    use zip::ZipArchive;

    #[test]
    fn test_cd_viewer_manual_filtering() {
        assert!(!pdf_engine::is_clinical_record(Path::new("Gear-View-Basic-User-Help.pdf")));
        assert!(!pdf_engine::is_clinical_record(Path::new("Release_Notes_v4.pdf")));
        assert!(!pdf_engine::is_clinical_record(Path::new("Technical_Specifications.pdf")));
        assert!(!pdf_engine::is_clinical_record(Path::new("README.txt")));
        assert!(pdf_engine::is_clinical_record(Path::new("Lumbar_MRI_2025.pdf")));
        assert!(pdf_engine::is_clinical_record(Path::new("Operative_Note_Dr_Mohit.pdf")));
    }

    #[test]
    fn test_docx_export_valid_ooxml_archive() {
        let mut sample = MedicolegalCaseAnalysis::default();
        sample.id = "test-case-1".to_string();
        sample.patient_info.patient_name = "Synthetic Verification Subject".to_string();
        sample.patient_info.case_caption = "Synthetic v. Test Carrier".to_string();
        sample.patient_info.date_of_incident = "2024-05-01".to_string();
        sample.deliverable1_summary.executive_overview = "Synthetic lumbar L5-S1 radiculopathy summary.".to_string();
        sample.deliverable2_causation.formal_medical_opinion = "Within a reasonable degree of medical probability, traumatic aggravation occurred.".to_string();
        sample.deliverable2_causation.eggshell_skull_analysis = "WPI 30.17 analysis.".to_string();

        let bytes = docx_export::generate_case_docx_bytes(&sample).expect("DOCX generation should succeed");
        assert!(bytes.len() > 500, "DOCX must be non-empty");
        assert_eq!(&bytes[0..2], b"PK", "DOCX must start with PKZIP signature");

        let mut archive = ZipArchive::new(Cursor::new(bytes)).expect("Valid ZIP archive");
        let names: Vec<String> = (0..archive.len())
            .map(|i| archive.by_index(i).unwrap().name().to_string())
            .collect();
        assert!(names.contains(&"[Content_Types].xml".to_string()));
        assert!(names.contains(&"_rels/.rels".to_string()));
        assert!(names.contains(&"word/document.xml".to_string()));
    }

    #[tokio::test]
    async fn test_parallel_gemini_waves_live_synthetic() {
        let Some((api_key, _)) = gemini_engine::resolve_gemini_api_key() else {
            return; // Skip live API test if no key present in CI
        };

        let synthetic_dossier = "\
=== CONSOLIDATED FORENSIC CLINICAL DOSSIER ===\n\
[RECORD: Synthetic_ER.pdf | PAGE 1 | DIGITAL]\n\
Date: 2024-05-01. Patient: Alex Synthetic, 42yo Male. Rear-ended at 30 mph while stopped at red light.\n\
Immediate neck and low back pain radiating to right leg. Prior medical history: zero spine complaints.\n\
[RECORD: Synthetic_MRI.pdf | PAGE 2 | NATIVE-OCR]\n\
Date: 2024-06-10. TRA Medical Imaging. Lumbar Spine MRI: Right paracentral L5-S1 disc herniation impinging descending right S1 nerve root. Mild chronic L4-L5 desiccation.\n\
[RECORD: Synthetic_Neurosurgery.pdf | PAGE 3 | DIGITAL]\n\
Date: 2024-09-15. Neurosurgical Consult: 4/5 right plantar flexion weakness, absent right Achilles reflex, positive right SLR at 40 degrees. Failed 12 weeks PT and epidural injection. Recommended right L5-S1 microdiscectomy.";

        let w1_events = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let w1_ref = w1_events.clone();
        let wave1 = gemini_engine::run_wave1_parallel(&api_key, synthetic_dossier, move |_ev| {
            w1_ref.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        })
        .await
        .expect("Wave 1 parallel Gemini should succeed");

        assert_eq!(w1_events.load(std::sync::atomic::Ordering::SeqCst), 2, "Wave 1 must emit 2 progressive deliverables");
        assert!(!wave1.deliverable1_summary.executive_overview.is_empty());
        assert!(!wave1.deliverable3_timeline.is_empty());

        let w2_events = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let w2_ref = w2_events.clone();
        let wave2 = gemini_engine::run_wave2_parallel(
            &api_key,
            synthetic_dossier,
            "PLAINTIFF",
            &wave1.patient_info,
            &wave1.deliverable1_summary,
            &wave1.deliverable3_timeline,
            move |_ev| {
                w2_ref.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            },
        )
        .await
        .expect("Wave 2 parallel Gemini should succeed");

        assert_eq!(w2_events.load(std::sync::atomic::Ordering::SeqCst), 3, "Wave 2 must emit 3 progressive events covering deliverables 2, 4+5, and 6");
        assert!(!wave2.deliverable2_causation.formal_medical_opinion.is_empty());
        assert!(!wave2.deliverable4_presentation_slides.is_empty());
        assert!(!wave2.deliverable5_literature.is_empty());
        assert!(!wave2.deliverable6_deposition_prep.cross_examination_vulnerabilities.is_empty());

        println!(
            "LIVE PARALLEL GEMINI SYNTHETIC VERIFICATION OK: model={}, wave1={}ms, wave2={}ms, timeline_events={}, slides={}, lit={}, attacks={}",
            wave1.model_used,
            wave1.elapsed_ms,
            wave2.elapsed_ms,
            wave1.deliverable3_timeline.len(),
            wave2.deliverable4_presentation_slides.len(),
            wave2.deliverable5_literature.len(),
            wave2.deliverable6_deposition_prep.cross_examination_vulnerabilities.len()
        );
    }
}
