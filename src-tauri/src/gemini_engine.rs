use crate::models::{
    AiTimingMetrics, ApiKeyStatus, CausationOpinionDeliverable, ClinicalSummaryDeliverable,
    DeliverableReadyEvent, DepositionPrepDeliverable, DepositionQnAResponse, IngestionCoverage,
    LiteratureArticle, MedicolegalCaseAnalysis, PatientInfo, PresentationSlide, TimelineEvent,
};
use reqwest::Client;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const CANDIDATE_MODELS: &[&str] = &[
    "gemini-3.8-flash",
    "gemini-3.5-flash",
    "gemini-3.1-pro-preview",
];

fn settings_file_path() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    base.join("ForensicReview").join("settings.json")
}

fn parse_env_file_for_key(path: &PathBuf) -> Option<String> {
    let content = fs::read_to_string(path).ok()?;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') || trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("GEMINI_API_KEY=") {
            let cleaned = rest.trim().trim_matches('"').trim_matches('\'').to_string();
            if !cleaned.is_empty() && cleaned != "your_key_here" {
                return Some(cleaned);
            }
        }
    }
    None
}

/// Resolve GEMINI_API_KEY strictly inside Rust (never bundled in frontend JS)
pub fn resolve_gemini_api_key() -> Option<(String, String)> {
    // 1. Local app settings (%LOCALAPPDATA%\ForensicReview\settings.json)
    let settings_path = settings_file_path();
    if let Ok(raw) = fs::read_to_string(&settings_path) {
        if let Ok(val) = serde_json::from_str::<Value>(&raw) {
            if let Some(k) = val.get("geminiApiKey").and_then(|v| v.as_str()) {
                let trimmed = k.trim();
                if !trimmed.is_empty() {
                    return Some((trimmed.to_string(), "local_settings".to_string()));
                }
            }
        }
    }

    // 2. .env.local or .env next to executable, cwd, or parent workspace
    let mut candidate_dirs: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            candidate_dirs.push(d.to_path_buf());
            if let Some(p1) = d.parent() {
                candidate_dirs.push(p1.to_path_buf());
                if let Some(p2) = p1.parent() {
                    candidate_dirs.push(p2.to_path_buf());
                    if let Some(p3) = p2.parent() {
                        candidate_dirs.push(p3.to_path_buf());
                    }
                }
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidate_dirs.push(cwd.clone());
        if let Some(p) = cwd.parent() {
            candidate_dirs.push(p.to_path_buf());
        }
    }

    for dir in candidate_dirs {
        for name in [".env.local", ".env"] {
            let p = dir.join(name);
            if p.is_file() {
                if let Some(k) = parse_env_file_for_key(&p) {
                    return Some((k, name.to_string()));
                }
            }
        }
    }

    // 3. Process environment variable
    if let Ok(env_k) = std::env::var("GEMINI_API_KEY") {
        let trimmed = env_k.trim();
        if !trimmed.is_empty() {
            return Some((trimmed.to_string(), "env".to_string()));
        }
    }

    None
}

pub fn get_api_key_status() -> ApiKeyStatus {
    match resolve_gemini_api_key() {
        Some((key, source)) => {
            let prefix: String = key.chars().take(6).collect();
            ApiKeyStatus {
                has_key: true,
                source,
                masked_prefix: format!("{prefix}••••••••"),
            }
        }
        None => ApiKeyStatus {
            has_key: false,
            source: "none".to_string(),
            masked_prefix: String::new(),
        },
    }
}

pub fn save_local_api_key(key: &str) -> Result<ApiKeyStatus, String> {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return Err("API key cannot be empty".to_string());
    }
    let path = settings_file_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed creating settings dir: {e}"))?;
    }
    let payload = json!({ "geminiApiKey": trimmed });
    fs::write(
        &path,
        serde_json::to_string_pretty(&payload).unwrap_or_default(),
    )
    .map_err(|e| format!("Failed saving API key: {e}"))?;
    Ok(get_api_key_status())
}

fn strip_json_fences(raw: &str) -> &str {
    let mut s = raw.trim();
    if let Some(rest) = s.strip_prefix("```json") {
        s = rest;
    } else if let Some(rest) = s.strip_prefix("```") {
        s = rest;
    }
    if let Some(rest) = s.strip_suffix("```") {
        s = rest;
    }
    s.trim()
}

fn build_http_client() -> Result<Client, String> {
    Client::builder()
        .timeout(Duration::from_secs(180))
        .connect_timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| format!("Failed creating HTTPS client: {e}"))
}

async fn call_gemini_json(
    client: &Client,
    api_key: &str,
    prompt: &str,
    thinking_budget: Option<u32>,
) -> Result<(Value, String), String> {
    let mut last_err = String::new();

    for &model in CANDIDATE_MODELS {
        let url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"
        );

        let mut gen_cfg = json!({
            "temperature": 0.2,
            "responseMimeType": "application/json"
        });
        if let Some(budget) = thinking_budget {
            gen_cfg["thinkingConfig"] = json!({ "thinkingBudget": budget });
        }

        let payload = json!({
            "contents": [{
                "role": "user",
                "parts": [{ "text": prompt }]
            }],
            "generationConfig": gen_cfg
        });

        let resp = match client
            .post(&url)
            .header("Content-Type", "application/json")
            .header("x-goog-api-key", api_key)
            .json(&payload)
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => {
                last_err = format!("{model} network error: {e}");
                continue;
            }
        };

        // If a fallback model rejects thinkingConfig with HTTP 400, retry once without it
        let resp = if resp.status().as_u16() == 400 && thinking_budget.is_some() {
            let fallback_payload = json!({
                "contents": [{
                    "role": "user",
                    "parts": [{ "text": prompt }]
                }],
                "generationConfig": {
                    "temperature": 0.2,
                    "responseMimeType": "application/json"
                }
            });
            match client
                .post(&url)
                .header("Content-Type", "application/json")
                .header("x-goog-api-key", api_key)
                .json(&fallback_payload)
                .send()
                .await
            {
                Ok(r) => r,
                Err(e) => {
                    last_err = format!("{model} retry error: {e}");
                    continue;
                }
            }
        } else {
            resp
        };

        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            let body = resp.text().await.unwrap_or_default();
            last_err = format!(
                "{model} HTTP {status}: {}",
                body.chars().take(300).collect::<String>()
            );
            continue;
        }

        let body: Value = match resp.json().await {
            Ok(v) => v,
            Err(e) => {
                last_err = format!("{model} JSON envelope error: {e}");
                continue;
            }
        };

        let text_opt = body["candidates"][0]["content"]["parts"]
            .as_array()
            .and_then(|parts| {
                parts.iter().rev().find_map(|p| {
                    if p.get("thought").and_then(|t| t.as_bool()).unwrap_or(false) {
                        None
                    } else {
                        p.get("text").and_then(|t| t.as_str())
                    }
                })
            });

        let Some(raw_text) = text_opt else {
            last_err = format!("{model} returned empty candidate text");
            continue;
        };

        let cleaned = strip_json_fences(raw_text);
        match serde_json::from_str::<Value>(cleaned) {
            Ok(parsed) => return Ok((parsed, model.to_string())),
            Err(e) => {
                last_err = format!("{model} JSON parse error: {e}");
                continue;
            }
        }
    }

    Err(if last_err.is_empty() {
        "All Gemini models failed to produce a valid JSON response.".to_string()
    } else {
        last_err
    })
}

fn stance_prompt_block(expert_role: &str) -> String {
    if expert_role.eq_ignore_ascii_case("DEFENSE") {
        "RETAINED EXPERT ROLE: DEFENSE EXPERT (Retaining Insurer / Defense Counsel).\n\
         Frame causation, objective record scrutiny, biomechanical attenuation, treatment gaps, \
         pre-existing chronic degenerative spondylosis, and cross-examination preparation from the \
         perspective of a Board-Certified Neurosurgeon testifying objectively for the Defense."
            .to_string()
    } else {
        "RETAINED EXPERT ROLE: PLAINTIFF EXPERT (Injured Party).\n\
         Frame causation, Washington Pattern Jury Instruction WPI 30.17 (Eggshell Skull / Traumatic \
         Aggravation of Asymptomatic Pre-Existing Condition), objective MRI/EMG correlates, \
         biomechanical shear forces, and cross-examination preparation from the perspective of a \
         Board-Certified Neurosurgeon testifying for the Plaintiff."
            .to_string()
    }
}

pub struct Wave1Output {
    pub patient_info: PatientInfo,
    pub deliverable1_summary: ClinicalSummaryDeliverable,
    pub deliverable3_timeline: Vec<TimelineEvent>,
    pub elapsed_ms: u64,
    pub model_used: String,
}

pub struct Wave2Output {
    pub deliverable2_causation: CausationOpinionDeliverable,
    pub deliverable4_presentation_slides: Vec<PresentationSlide>,
    pub deliverable5_literature: Vec<LiteratureArticle>,
    pub deliverable6_deposition_prep: DepositionPrepDeliverable,
    pub elapsed_ms: u64,
    pub model_used: String,
}

/// WAVE 1 (Concurrent tokio::join!): Deliverable 1 (Clinical Summary + PatientInfo) + Deliverable 3 (Timeline)
pub async fn run_wave1_parallel<F>(
    api_key: &str,
    dossier_text: &str,
    on_deliverable: F,
) -> Result<Wave1Output, String>
where
    F: Fn(DeliverableReadyEvent) + Send + Sync,
{
    let client = build_http_client()?;
    let wave_start = Instant::now();

    let prompt_summary = format!(
        r#"You are a Board-Certified Neurosurgeon and premier Forensic Medicolegal Expert.
Extract objective clinical facts directly from the provided medical record dossier (which includes both native digital PDF pages and Windows OCR'd scanned pages). Never invent dates, facilities, or patient names not found in the records.

Return STRICT JSON matching this EXACT schema:
{{
  "patientInfo": {{
    "patientName": "Full Patient Name from records",
    "patientAge": 45,
    "patientSex": "Male or Female",
    "dateOfIncident": "YYYY-MM-DD",
    "caseCaption": "Patient Last Name — Medicolegal Spine & Neurosurgical Review",
    "retainingCounsel": "Retaining counsel or firm if present in records, else empty string"
  }},
  "deliverable1_summary": {{
    "executiveOverview": "Comprehensive 2-3 paragraph neurosurgical executive synthesis covering mechanism, pre-incident baseline, imaging/EMG, conservative care, and current surgical status.",
    "historyOfPresentIllness": "Detailed chronological narrative of trauma mechanism, initial symptom onset, and symptom progression.",
    "imagingFindings": [
      {{
        "scanType": "e.g. Lumbar Spine MRI Without Contrast",
        "date": "YYYY-MM-DD",
        "facility": "Facility Name",
        "findings": "Detailed objective radiographic findings with exact spinal levels",
        "nerveRootImpingement": "Specific nerve root compression, foraminal narrowing, or electrodiagnostic correlate"
      }}
    ],
    "physicalExamHighlights": [
      {{
        "date": "YYYY-MM-DD",
        "provider": "Doctor / Clinic",
        "cervicalRangeOfMotion": "Cervical ROM / spasm findings if documented",
        "lumbarFindings": "Lumbar tenderness, SLR, ROM if documented",
        "neurologicalDeficits": "Objective motor strength (e.g. 4/5 EHL), sensory dermatomes, reflexes"
      }}
    ],
    "treatmentCourseSummary": "Structured summary of conservative therapy (PT, chiropractic, meds, injections) and surgical consultations/procedures with outcomes."
  }}
}}

CLINICAL DOSSIER:
{dossier_text}"#
    );

    let prompt_timeline = format!(
        r#"You are a Board-Certified Neurosurgeon extracting an objective chronological medicolegal encounter timeline from clinical records (including both digital and OCR'd scanned pages).
Extract every distinct, clinically meaningful encounter, imaging study, emergency visit, physical therapy milestone, injection, and surgical consultation in strict chronological order.

Return STRICT JSON matching this EXACT schema:
{{
  "deliverable3_timeline": [
    {{
      "date": "YYYY-MM-DD",
      "clinicVisit": "Facility / Clinic — Provider Name",
      "oneSentenceDescription": "EXACTLY ONE high-impact clinical sentence summarizing this encounter.",
      "verbatimExcerpt": "Short exact verbatim quote from the medical note (without outer quotes).",
      "significance": "CRITICAL or ROUTINE"
    }}
  ]
}}

CLINICAL DOSSIER:
{dossier_text}"#
    );

    // Parallel execution: Summary (thinkingBudget=2048) + Timeline (thinkingBudget=0 for ultra-fast extraction)
    let fut_summary = async {
        let t0 = Instant::now();
        let (val, model) = call_gemini_json(&client, api_key, &prompt_summary, Some(2048)).await?;
        let elapsed_ms = t0.elapsed().as_millis() as u64;

        let patient_info: PatientInfo = serde_json::from_value(
            val.get("patientInfo").cloned().unwrap_or_else(|| json!({})),
        )
        .unwrap_or_default();
        let summary: ClinicalSummaryDeliverable = serde_json::from_value(
            val.get("deliverable1_summary")
                .or_else(|| val.get("clinicalSummary"))
                .cloned()
                .unwrap_or_else(|| json!({})),
        )
        .unwrap_or_default();

        on_deliverable(DeliverableReadyEvent {
            wave: 1,
            key: "deliverable1_summary".to_string(),
            elapsed_ms,
            patient_info: Some(patient_info.clone()),
            data: serde_json::to_value(&summary).unwrap_or_default(),
            extra_key: None,
            extra_data: None,
        });

        Ok::<(PatientInfo, ClinicalSummaryDeliverable, String), String>((
            patient_info,
            summary,
            model,
        ))
    };

    let fut_timeline = async {
        let t0 = Instant::now();
        let (val, model) = call_gemini_json(&client, api_key, &prompt_timeline, Some(0)).await?;
        let elapsed_ms = t0.elapsed().as_millis() as u64;

        let timeline: Vec<TimelineEvent> = serde_json::from_value(
            val.get("deliverable3_timeline")
                .or_else(|| val.get("timelineEvents"))
                .cloned()
                .unwrap_or_else(|| json!([])),
        )
        .unwrap_or_default();

        on_deliverable(DeliverableReadyEvent {
            wave: 1,
            key: "deliverable3_timeline".to_string(),
            elapsed_ms,
            patient_info: None,
            data: serde_json::to_value(&timeline).unwrap_or_default(),
            extra_key: None,
            extra_data: None,
        });

        Ok::<(Vec<TimelineEvent>, String), String>((timeline, model))
    };

    let (res_summary, res_timeline) = tokio::join!(fut_summary, fut_timeline);
    let (patient_info, deliverable1_summary, model_used) = res_summary?;
    let (deliverable3_timeline, _) = res_timeline?;

    Ok(Wave1Output {
        patient_info,
        deliverable1_summary,
        deliverable3_timeline,
        elapsed_ms: wave_start.elapsed().as_millis() as u64,
        model_used,
    })
}

/// WAVE 2 (Concurrent tokio::join!): Deliverable 2 (Causation WPI 30.17) + Deliverables 4 & 5 (Slides + Literature) + Deliverable 6 (Deposition Prep)
pub async fn run_wave2_parallel<F>(
    api_key: &str,
    dossier_text: &str,
    expert_role: &str,
    patient_info: &PatientInfo,
    summary: &ClinicalSummaryDeliverable,
    timeline: &[TimelineEvent],
    on_deliverable: F,
) -> Result<Wave2Output, String>
where
    F: Fn(DeliverableReadyEvent) + Send + Sync,
{
    let client = build_http_client()?;
    let wave_start = Instant::now();
    let role_upper = if expert_role.eq_ignore_ascii_case("DEFENSE") {
        "DEFENSE"
    } else {
        "PLAINTIFF"
    };
    let stance_block = stance_prompt_block(role_upper);

    let wave1_anchor = format!(
        "PATIENT: {} | INCIDENT: {} | CAPTION: {}\nEXECUTIVE SUMMARY: {}\nIMAGING: {}\nKEY TIMELINE MILESTONES:\n{}",
        patient_info.patient_name,
        patient_info.date_of_incident,
        patient_info.case_caption,
        summary.executive_overview,
        serde_json::to_string(&summary.imaging_findings).unwrap_or_default(),
        timeline
            .iter()
            .take(25)
            .map(|e| format!("- {} | {}: {}", e.date, e.clinic_visit, e.one_sentence_description))
            .collect::<Vec<_>>()
            .join("\n")
    );

    let prompt_causation = format!(
        r#"You are a Board-Certified Neurosurgeon and premier Forensic Medicolegal Causation Expert in Washington State.
{stance_block}

Synthesize a rigorous, courtroom-ready Causation Determination & Washington Pattern Jury Instruction WPI 30.17 analysis grounded strictly in the clinical dossier and Wave 1 objective anchor.

Return STRICT JSON matching this EXACT schema:
{{
  "deliverable2_causation": {{
    "formalMedicalOpinion": "Formal opinion stated explicitly 'Within a reasonable degree of medical probability...'",
    "standardOfCareDetermination": "Concise determination (e.g. 'MET — ...' or specific clinical assessment)",
    "biomechanicalCausation": "Detailed biomechanical force vector, rotational/axial shear, delta-V, and structural tissue tolerance analysis",
    "eggshellSkullAnalysis": "Rigorous application of Washington Pattern Jury Instruction WPI 30.17 (Aggravation of Pre-Existing Condition / Eggshell Skull rule) tied to pre-incident baseline vs post-incident symptoms",
    "prognosisAndFutureCare": "Future surgical/non-surgical medical necessity, prognosis, functional disability, and estimated care trajectory"
  }}
}}

OBJECTIVE WAVE 1 CLINICAL ANCHOR:
{wave1_anchor}

CLINICAL DOSSIER:
{dossier_text}"#
    );

    let prompt_slides_lit = format!(
        r#"You are a Board-Certified Neurosurgeon preparing courtroom demonstrative PowerPoint exhibits and peer-reviewed medical literature support.
{stance_block}

Produce:
1. 7 to 10 high-impact PowerPoint exhibit slides featuring exact verbatim clinical record excerpts and the date of each note.
2. EXACTLY 5 high-quality peer-reviewed medical journal articles (e.g. Spine, Neurosurgery, JNS Spine, The Spine Journal, NEJM, Acta Neurochirurgica) supporting your neurosurgical causation and standard-of-care analysis, with valid PubMed URLs.

Return STRICT JSON matching this EXACT schema:
{{
  "deliverable4_presentationSlides": [
    {{
      "slideNumber": 1,
      "slideTitle": "High-impact courtroom exhibit title",
      "dateOfNote": "YYYY-MM-DD",
      "clinicOrDoctor": "Authoring Facility — Physician Name",
      "verbatimExcerpt": "Exact verbatim clinical quote from the medical record",
      "clinicalSignificance": "Why this record proves causation, anatomy, or clinical course"
    }}
  ],
  "deliverable5_literature": [
    {{
      "title": "Exact peer-reviewed article title",
      "authors": "Author list",
      "journal": "Journal Name",
      "year": 2021,
      "keyFinding": "Key empirical clinical finding supporting the expert opinion",
      "relevanceToCase": "Specific application to this patient's records",
      "pubmedUrl": "https://pubmed.ncbi.nlm.nih.gov/..."
    }}
  ]
}}

OBJECTIVE WAVE 1 CLINICAL ANCHOR:
{wave1_anchor}

CLINICAL DOSSIER:
{dossier_text}"#
    );

    let prompt_deposition = format!(
        r#"You are a Board-Certified Neurosurgeon and elite Medicolegal Trial Consultant preparing Dr. A. Alex Mohit, MD, PhD for videotaped adversarial deposition.
{stance_block}

Anticipate 5 to 6 ruthless cross-examination attack angles from opposing counsel tailored specifically to this patient's actual dates, imaging, pre-existing findings, mechanism, and care intervals.

Return STRICT JSON matching this EXACT schema:
{{
  "deliverable6_depositionPrep": {{
    "expertRole": "{role_upper}",
    "plaintiffSpecificStrategy": "Comprehensive strategic roadmap if retained by Plaintiff (WPI 30.17, objective MRI/EMG anchors, rebutting degenerative defenses)",
    "defenseSpecificStrategy": "Comprehensive strategic roadmap if retained by Defense (chronic spondylosis, delta-V thresholds, care gaps, objective exam scrutiny)",
    "goldenRulesForDeposition": [
      "Rule 1...",
      "Rule 2...",
      "Rule 3...",
      "Rule 4...",
      "Rule 5..."
    ],
    "crossExaminationVulnerabilities": [
      {{
        "id": "atk-1",
        "category": "PRE_EXISTING_CONDITIONS | MECHANISM_OF_INJURY | OBJECTIVE_VS_SUBJECTIVE | GAP_IN_CARE | SURGICAL_NECESSITY | CREDIBILITY_BIAS",
        "opposingCounselAngle": "How opposing counsel frames this attack",
        "likelyQuestions": ["Aggressive trap question 1", "Aggressive trap question 2"],
        "recommendedResponse": "Authoritative, calm, under-oath neurosurgical script for Dr. Mohit",
        "trapToAvoid": "Specific concession opposing counsel is baiting",
        "keyRecordCitations": ["Exact date / MRI / clinic note citation 1", "Citation 2"],
        "supportingLiterature": "Peer-reviewed article or WPI 30.17 citation"
      }}
    ]
  }}
}}

OBJECTIVE WAVE 1 CLINICAL ANCHOR:
{wave1_anchor}

CLINICAL DOSSIER:
{dossier_text}"#
    );

    // Parallel Wave 2: Causation (thinkingBudget=4096) + Slides/Lit (thinkingBudget=512) + Deposition (thinkingBudget=4096)
    let fut_causation = async {
        let t0 = Instant::now();
        let (val, model) = call_gemini_json(&client, api_key, &prompt_causation, Some(4096)).await?;
        let elapsed_ms = t0.elapsed().as_millis() as u64;

        let causation: CausationOpinionDeliverable = serde_json::from_value(
            val.get("deliverable2_causation")
                .or_else(|| val.get("causationOpinion"))
                .cloned()
                .unwrap_or_else(|| json!({})),
        )
        .unwrap_or_default();

        on_deliverable(DeliverableReadyEvent {
            wave: 2,
            key: "deliverable2_causation".to_string(),
            elapsed_ms,
            patient_info: None,
            data: serde_json::to_value(&causation).unwrap_or_default(),
            extra_key: None,
            extra_data: None,
        });

        Ok::<(CausationOpinionDeliverable, String), String>((causation, model))
    };

    let fut_slides_lit = async {
        let t0 = Instant::now();
        let (val, model) =
            call_gemini_json(&client, api_key, &prompt_slides_lit, Some(512)).await?;
        let elapsed_ms = t0.elapsed().as_millis() as u64;

        let mut slides: Vec<PresentationSlide> = serde_json::from_value(
            val.get("deliverable4_presentationSlides")
                .or_else(|| val.get("presentationSlides"))
                .cloned()
                .unwrap_or_else(|| json!([])),
        )
        .unwrap_or_default();
        for (i, s) in slides.iter_mut().enumerate() {
            if s.slide_number == 0 {
                s.slide_number = i + 1;
            }
        }

        let literature: Vec<LiteratureArticle> = serde_json::from_value(
            val.get("deliverable5_literature")
                .or_else(|| val.get("literatureList"))
                .cloned()
                .unwrap_or_else(|| json!([])),
        )
        .unwrap_or_default();

        on_deliverable(DeliverableReadyEvent {
            wave: 2,
            key: "deliverable4_presentationSlides".to_string(),
            elapsed_ms,
            patient_info: None,
            data: serde_json::to_value(&slides).unwrap_or_default(),
            extra_key: Some("deliverable5_literature".to_string()),
            extra_data: Some(serde_json::to_value(&literature).unwrap_or_default()),
        });

        Ok::<(Vec<PresentationSlide>, Vec<LiteratureArticle>, String), String>((
            slides, literature, model,
        ))
    };

    let fut_deposition = async {
        let t0 = Instant::now();
        let (val, model) =
            call_gemini_json(&client, api_key, &prompt_deposition, Some(4096)).await?;
        let elapsed_ms = t0.elapsed().as_millis() as u64;

        let mut prep: DepositionPrepDeliverable = serde_json::from_value(
            val.get("deliverable6_depositionPrep")
                .cloned()
                .unwrap_or_else(|| json!({})),
        )
        .unwrap_or_default();
        if prep.expert_role.is_empty() {
            prep.expert_role = role_upper.to_string();
        }
        if prep.golden_rules_for_deposition.is_empty() {
            prep.golden_rules_for_deposition = vec![
                "Never adopt opposing counsel's loaded adjectives or rhetorical framing.".to_string(),
                "Anchor every causation answer on objective MRI, EMG, and neurological exam findings.".to_string(),
                "Acknowledge asymptomatic pre-existing degeneration readily under Washington WPI 30.17.".to_string(),
                "Pause 2–3 seconds before answering to permit retaining counsel to state objections.".to_string(),
                "Never speculate beyond the four corners of the audited medical record.".to_string(),
            ];
        }

        on_deliverable(DeliverableReadyEvent {
            wave: 2,
            key: "deliverable6_depositionPrep".to_string(),
            elapsed_ms,
            patient_info: None,
            data: serde_json::to_value(&prep).unwrap_or_default(),
            extra_key: None,
            extra_data: None,
        });

        Ok::<(DepositionPrepDeliverable, String), String>((prep, model))
    };

    let (res_causation, res_slides_lit, res_deposition) =
        tokio::join!(fut_causation, fut_slides_lit, fut_deposition);

    let (deliverable2_causation, model_used) = res_causation?;
    let (deliverable4_presentation_slides, deliverable5_literature, _) = res_slides_lit?;
    let (deliverable6_deposition_prep, _) = res_deposition?;

    Ok(Wave2Output {
        deliverable2_causation,
        deliverable4_presentation_slides,
        deliverable5_literature,
        deliverable6_deposition_prep,
        elapsed_ms: wave_start.elapsed().as_millis() as u64,
        model_used,
    })
}

pub fn assemble_case_analysis(
    wave1: Wave1Output,
    wave2: Wave2Output,
    coverage: Option<IngestionCoverage>,
    stance: &str,
    reused_cached_dossier: bool,
) -> MedicolegalCaseAnalysis {
    let total_ai_ms = wave1.elapsed_ms + wave2.elapsed_ms;
    let model_used = if !wave2.model_used.is_empty() {
        wave2.model_used
    } else {
        wave1.model_used
    };

    MedicolegalCaseAnalysis {
        id: format!("case-{}", chrono::Utc::now().timestamp_millis()),
        created_at: chrono::Utc::now().to_rfc3339(),
        patient_info: wave1.patient_info,
        deliverable1_summary: wave1.deliverable1_summary,
        deliverable2_causation: wave2.deliverable2_causation,
        deliverable3_timeline: wave1.deliverable3_timeline,
        deliverable4_presentation_slides: wave2.deliverable4_presentation_slides,
        deliverable5_literature: wave2.deliverable5_literature,
        deliverable6_deposition_prep: Some(wave2.deliverable6_deposition_prep),
        coverage,
        ai_timing: Some(AiTimingMetrics {
            wave1_ms: wave1.elapsed_ms,
            wave2_ms: wave2.elapsed_ms,
            total_ai_ms,
            model_used,
            stance: stance.to_uppercase(),
            reused_cached_dossier,
        }),
    }
}

pub async fn ask_deposition_question(
    api_key: &str,
    question: &str,
    expert_role: &str,
    case_analysis: &MedicolegalCaseAnalysis,
    cached_dossier_excerpt: Option<&str>,
) -> Result<DepositionQnAResponse, String> {
    let client = build_http_client()?;
    let role_upper = if expert_role.eq_ignore_ascii_case("DEFENSE") {
        "DEFENSE"
    } else {
        "PLAINTIFF"
    };
    let opposing = if role_upper == "PLAINTIFF" {
        "Defense counsel"
    } else {
        "Plaintiff counsel"
    };

    let timeline_snippet = case_analysis
        .deliverable3_timeline
        .iter()
        .take(15)
        .map(|e| format!("{} ({}): {}", e.date, e.clinic_visit, e.one_sentence_description))
        .collect::<Vec<_>>()
        .join("\n");

    let extra_record_context = cached_dossier_excerpt
        .map(|d| {
            let truncated: String = d.chars().take(60_000).collect();
            format!("\nSOURCE MEDICAL RECORD EXCERPT:\n{truncated}")
        })
        .unwrap_or_default();

    let prompt = format!(
        r#"You are a premier Medicolegal Trial Consultant and Board-Certified Neurosurgeon Expert Witness preparing Dr. A. Alex Mohit, MD, PhD for videotaped deposition.

ACTIVE CASE:
Patient: {} | Incident: {} | Caption: {}
Formal Opinion: {}
Biomechanical Causation: {}
WPI 30.17 Analysis: {}
Key Timeline:
{}
{}

DOCTOR'S RETAINED ROLE: {}
OPPOSING COUNSEL ({}) DEPOSITION QUESTION / TOPIC:
"{}"

Return STRICT JSON matching this EXACT structure:
{{
  "answer": "Comprehensive, authoritative, under-oath courtroom response scripted for Dr. Mohit.",
  "opposingCounselTrap": "Deconstruction of the rhetorical or evidentiary trap opposing counsel is laying.",
  "keyEvidentiaryPoints": ["Point 1", "Point 2", "Point 3"],
  "recommendedCitations": ["Citation 1", "Citation 2"]
}}"#,
        case_analysis.patient_info.patient_name,
        case_analysis.patient_info.date_of_incident,
        case_analysis.patient_info.case_caption,
        case_analysis.deliverable2_causation.formal_medical_opinion,
        case_analysis.deliverable2_causation.biomechanical_causation,
        case_analysis.deliverable2_causation.eggshell_skull_analysis,
        timeline_snippet,
        extra_record_context,
        role_upper,
        opposing,
        question
    );

    let (val, _) = call_gemini_json(&client, api_key, &prompt, Some(2048)).await?;

    Ok(DepositionQnAResponse {
        answer: val["answer"].as_str().unwrap_or_default().to_string(),
        opposing_counsel_trap: val["opposingCounselTrap"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        key_evidentiary_points: val["keyEvidentiaryPoints"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default(),
        recommended_citations: val["recommendedCitations"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default(),
    })
}
