use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NativeDiscoveredFile {
    pub path: String,
    pub name: String,
    pub relative_path: String,
    pub size: u64,
    pub extension: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanPathsResult {
    pub files: Vec<NativeDiscoveredFile>,
    pub skipped_non_clinical: usize,
    pub case_folder: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IngestionCoverage {
    pub total_files: usize,
    pub skipped_non_clinical_files: usize,
    pub total_pages: usize,
    pub digital_pages: usize,
    pub image_only_pages: usize,
    pub ocr_pages_processed: usize,
    pub ocr_pages_with_text: usize,
    pub digital_chars: usize,
    pub ocr_chars: usize,
    pub selected_dossier_pages: usize,
    pub dossier_chars: usize,
    pub coverage_percent: f64,
    pub pass1_ms: u64,
    pub pass2_ocr_ms: u64,
    pub total_ms: u64,
    pub ocr_threads_used: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IngestionProgressEvent {
    pub phase: String, // "scanning" | "pass1_text" | "pass2_ocr" | "complete" | "wave1" | "wave2" | "done"
    pub percent: u8,
    pub message: String,
    pub current_file: String,
    pub total_pages: usize,
    pub digital_pages: usize,
    pub image_only_pages: usize,
    pub ocr_completed: usize,
    pub ocr_with_text: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeliverableReadyEvent {
    pub wave: u8,
    pub key: String,
    pub elapsed_ms: u64,
    pub patient_info: Option<PatientInfo>,
    pub data: serde_json::Value,
    pub extra_key: Option<String>,
    pub extra_data: Option<serde_json::Value>,
}

// =========================================================================
// Exact TypeScript Schema Parity (src/types/medicolegal.ts)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PatientInfo {
    #[serde(default)]
    pub patient_name: String,
    #[serde(default)]
    pub patient_age: Option<serde_json::Value>,
    #[serde(default)]
    pub patient_sex: Option<String>,
    #[serde(default)]
    pub date_of_incident: String,
    #[serde(default)]
    pub case_caption: String,
    #[serde(default)]
    pub retaining_counsel: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImagingFinding {
    #[serde(default)]
    pub scan_type: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub facility: String,
    #[serde(default)]
    pub findings: String,
    #[serde(default)]
    pub nerve_root_impingement: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PhysicalExamHighlight {
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub provider: String,
    #[serde(default)]
    pub cervical_range_of_motion: Option<String>,
    #[serde(default)]
    pub lumbar_findings: Option<String>,
    #[serde(default)]
    pub neurological_deficits: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ClinicalSummaryDeliverable {
    #[serde(default)]
    pub executive_overview: String,
    #[serde(default)]
    pub history_of_present_illness: String,
    #[serde(default)]
    pub imaging_findings: Vec<ImagingFinding>,
    #[serde(default)]
    pub physical_exam_highlights: Vec<PhysicalExamHighlight>,
    #[serde(default)]
    pub treatment_course_summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CausationOpinionDeliverable {
    #[serde(default)]
    pub formal_medical_opinion: String,
    #[serde(default)]
    pub standard_of_care_determination: String,
    #[serde(default)]
    pub biomechanical_causation: String,
    #[serde(default)]
    pub eggshell_skull_analysis: String,
    #[serde(default)]
    pub prognosis_and_future_care: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TimelineEvent {
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub clinic_visit: String,
    #[serde(default)]
    pub one_sentence_description: String,
    #[serde(default)]
    pub verbatim_excerpt: Option<String>,
    #[serde(default = "default_significance")]
    pub significance: String,
}

fn default_significance() -> String {
    "ROUTINE".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PresentationSlide {
    #[serde(default)]
    pub slide_number: usize,
    #[serde(default)]
    pub slide_title: String,
    #[serde(default)]
    pub date_of_note: String,
    #[serde(default)]
    pub clinic_or_doctor: String,
    #[serde(default)]
    pub verbatim_excerpt: String,
    #[serde(default)]
    pub clinical_significance: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LiteratureArticle {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub authors: String,
    #[serde(default)]
    pub journal: String,
    #[serde(default)]
    pub year: serde_json::Value,
    #[serde(default)]
    pub key_finding: String,
    #[serde(default)]
    pub relevance_to_case: String,
    #[serde(default)]
    pub pubmed_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DepositionAttackAngle {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub opposing_counsel_angle: String,
    #[serde(default)]
    pub likely_questions: Vec<String>,
    #[serde(default)]
    pub recommended_response: String,
    #[serde(default)]
    pub trap_to_avoid: String,
    #[serde(default)]
    pub key_record_citations: Vec<String>,
    #[serde(default)]
    pub supporting_literature: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DepositionPrepDeliverable {
    #[serde(default)]
    pub expert_role: String,
    #[serde(default)]
    pub cross_examination_vulnerabilities: Vec<DepositionAttackAngle>,
    #[serde(default)]
    pub plaintiff_specific_strategy: String,
    #[serde(default)]
    pub defense_specific_strategy: String,
    #[serde(default)]
    pub golden_rules_for_deposition: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MedicolegalCaseAnalysis {
    pub id: String,
    pub created_at: String,
    pub patient_info: PatientInfo,
    #[serde(rename = "deliverable1_summary")]
    pub deliverable1_summary: ClinicalSummaryDeliverable,
    #[serde(rename = "deliverable2_causation")]
    pub deliverable2_causation: CausationOpinionDeliverable,
    #[serde(rename = "deliverable3_timeline")]
    pub deliverable3_timeline: Vec<TimelineEvent>,
    #[serde(rename = "deliverable4_presentationSlides")]
    pub deliverable4_presentation_slides: Vec<PresentationSlide>,
    #[serde(rename = "deliverable5_literature")]
    pub deliverable5_literature: Vec<LiteratureArticle>,
    #[serde(rename = "deliverable6_depositionPrep")]
    pub deliverable6_deposition_prep: Option<DepositionPrepDeliverable>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coverage: Option<IngestionCoverage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ai_timing: Option<AiTimingMetrics>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AiTimingMetrics {
    pub wave1_ms: u64,
    pub wave2_ms: u64,
    pub total_ai_ms: u64,
    pub model_used: String,
    pub stance: String,
    pub reused_cached_dossier: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DepositionQnAResponse {
    pub answer: String,
    pub opposing_counsel_trap: String,
    pub key_evidentiary_points: Vec<String>,
    pub recommended_citations: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyStatus {
    pub has_key: bool,
    pub source: String,
    pub masked_prefix: String,
}
