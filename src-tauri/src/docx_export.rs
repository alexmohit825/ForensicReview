use crate::models::MedicolegalCaseAnalysis;
use std::io::{Cursor, Write};
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn para_heading(text: &str, level: u8) -> String {
    let (size, color, space_before) = match level {
        1 => ("32", "0F294A", "240"),
        2 => ("26", "1E40AF", "220"),
        _ => ("22", "1E293B", "160"),
    };
    format!(
        r#"<w:p><w:pPr><w:spacing w:before="{space_before}" w:after="100"/><w:keepNext/></w:pPr><w:r><w:rPr><w:b/><w:color w:val="{color}"/><w:sz w:val="{size}"/></w:rPr><w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        xml_escape(text)
    )
}

fn para_body(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        out.push_str(&format!(
            r#"<w:p><w:pPr><w:spacing w:after="110" w:line="276" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:sz w:val="21"/><w:color w:val="1E293B"/></w:rPr><w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
            xml_escape(trimmed)
        ));
    }
    out
}

fn para_label_value(label: &str, value: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:spacing w:after="90"/></w:pPr><w:r><w:rPr><w:b/><w:sz w:val="21"/><w:color w:val="0F294A"/></w:rPr><w:t xml:space="preserve">{}: </w:t></w:r><w:r><w:rPr><w:sz w:val="21"/><w:color w:val="334155"/></w:rPr><w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        xml_escape(label),
        xml_escape(value)
    )
}

fn para_quote(text: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:ind w:left="420" w:right="240"/><w:spacing w:before="60" w:after="120"/><w:pBdr><w:left w:val="single" w:sz="18" w:space="12" w:color="1E40AF"/></w:pBdr></w:pPr><w:r><w:rPr><w:i/><w:sz w:val="21"/><w:color w:val="0F294A"/></w:rPr><w:t xml:space="preserve">"{}"</w:t></w:r></w:p>"#,
        xml_escape(text)
    )
}

/// Generate a standalone native Microsoft Word (.docx) courtroom report in memory
pub fn generate_case_docx_bytes(case: &MedicolegalCaseAnalysis) -> Result<Vec<u8>, String> {
    let mut body = String::with_capacity(64 * 1024);

    // Header Title Block
    body.push_str(&para_heading(
        "FORENSIC MEDICOLEGAL RECORD REVIEW & CAUSATION REPORT",
        1,
    ));
    body.push_str(&para_label_value("Case Caption", &case.patient_info.case_caption));
    body.push_str(&para_label_value("Patient", &case.patient_info.patient_name));
    body.push_str(&para_label_value(
        "Date of Incident",
        &case.patient_info.date_of_incident,
    ));
    if let Some(ref counsel) = case.patient_info.retaining_counsel {
        if !counsel.is_empty() {
            body.push_str(&para_label_value("Retaining Counsel", counsel));
        }
    }
    if let Some(ref prep) = case.deliverable6_deposition_prep {
        body.push_str(&para_label_value("Retained Expert Role", &prep.expert_role));
    }
    if let Some(ref cov) = case.coverage {
        body.push_str(&para_label_value(
            "Record Audit Coverage",
            &format!(
                "{:.1}% ({} total pages: {} native digital + {} native Windows OCR scanned pages across {} clinical files)",
                cov.coverage_percent,
                cov.total_pages,
                cov.digital_pages,
                cov.ocr_pages_processed,
                cov.total_files
            ),
        ));
    }

    // Section 1: Clinical Summary
    body.push_str(&para_heading("1. CLINICAL RECORDS SUMMARY", 2));
    body.push_str(&para_heading("Executive Clinical Overview", 3));
    body.push_str(&para_body(&case.deliverable1_summary.executive_overview));
    body.push_str(&para_heading("History of Present Illness", 3));
    body.push_str(&para_body(&case.deliverable1_summary.history_of_present_illness));
    body.push_str(&para_heading("Treatment Course Summary", 3));
    body.push_str(&para_body(&case.deliverable1_summary.treatment_course_summary));

    if !case.deliverable1_summary.imaging_findings.is_empty() {
        body.push_str(&para_heading("Objective Diagnostic Imaging & Electrodiagnostics", 3));
        for img in &case.deliverable1_summary.imaging_findings {
            body.push_str(&para_label_value(
                &format!("{} ({} — {})", img.scan_type, img.date, img.facility),
                &format!("{} | Correlate: {}", img.findings, img.nerve_root_impingement),
            ));
        }
    }

    // Section 2: Causation Opinion
    body.push_str(&para_heading(
        "2. FORENSIC CAUSATION OPINION & WASHINGTON WPI 30.17 ANALYSIS",
        2,
    ));
    body.push_str(&para_quote(&case.deliverable2_causation.formal_medical_opinion));
    body.push_str(&para_label_value(
        "Standard of Care Determination",
        &case.deliverable2_causation.standard_of_care_determination,
    ));
    body.push_str(&para_heading(
        "Washington WPI 30.17 (Eggshell Skull / Aggravation of Pre-Existing Condition)",
        3,
    ));
    body.push_str(&para_body(&case.deliverable2_causation.eggshell_skull_analysis));
    body.push_str(&para_heading("Biomechanical Causation Analysis", 3));
    body.push_str(&para_body(&case.deliverable2_causation.biomechanical_causation));
    if !case.deliverable2_causation.prognosis_and_future_care.is_empty() {
        body.push_str(&para_heading("Prognosis & Future Medical Necessity", 3));
        body.push_str(&para_body(&case.deliverable2_causation.prognosis_and_future_care));
    }

    // Section 3: Chronological Timeline
    body.push_str(&para_heading("3. CHRONOLOGICAL MEDICAL TIMELINE", 2));
    for ev in &case.deliverable3_timeline {
        body.push_str(&para_label_value(
            &format!("{} — {} [{}]", ev.date, ev.clinic_visit, ev.significance),
            &ev.one_sentence_description,
        ));
        if let Some(ref ex) = ev.verbatim_excerpt {
            if !ex.trim().is_empty() {
                body.push_str(&para_quote(ex));
            }
        }
    }

    // Section 4: Courtroom Exhibit Highlights
    if !case.deliverable4_presentation_slides.is_empty() {
        body.push_str(&para_heading("4. COURTROOM EXHIBIT EXCERPTS", 2));
        for s in &case.deliverable4_presentation_slides {
            body.push_str(&para_heading(
                &format!("Exhibit {} — {} ({})", s.slide_number, s.slide_title, s.date_of_note),
                3,
            ));
            body.push_str(&para_label_value("Authoring Provider", &s.clinic_or_doctor));
            body.push_str(&para_quote(&s.verbatim_excerpt));
            body.push_str(&para_label_value("Clinical Significance", &s.clinical_significance));
        }
    }

    // Section 5: Literature Support
    if !case.deliverable5_literature.is_empty() {
        body.push_str(&para_heading("5. PEER-REVIEWED LITERATURE SUPPORT", 2));
        for (i, art) in case.deliverable5_literature.iter().enumerate() {
            body.push_str(&para_label_value(
                &format!("#{} {} ({}, {})", i + 1, art.title, art.journal, art.year),
                &format!("{} — {} ({})", art.authors, art.key_finding, art.pubmed_url),
            ));
        }
    }

    // Section 6: Deposition Prep
    if let Some(ref prep) = case.deliverable6_deposition_prep {
        body.push_str(&para_heading(
            "6. DEPOSITION STRATEGY & CROSS-EXAMINATION PREPARATION",
            2,
        ));
        body.push_str(&para_label_value(
            "Plaintiff Strategy",
            &prep.plaintiff_specific_strategy,
        ));
        body.push_str(&para_label_value(
            "Defense Strategy",
            &prep.defense_specific_strategy,
        ));
        for (i, atk) in prep.cross_examination_vulnerabilities.iter().enumerate() {
            body.push_str(&para_heading(
                &format!("Attack Angle #{} [{}]: {}", i + 1, atk.category, atk.opposing_counsel_angle),
                3,
            ));
            for q in &atk.likely_questions {
                body.push_str(&para_label_value("Anticipated Question", q));
            }
            body.push_str(&para_label_value("Recommended Response", &atk.recommended_response));
            body.push_str(&para_label_value("Trap to Avoid", &atk.trap_to_avoid));
        }
    }

    // Expert Attestation
    body.push_str(&para_heading("EXPERT ATTESTATION", 2));
    body.push_str(&para_body(
        "A. Alex Mohit, MD, PhD\nBoard-Certified Neurosurgeon & Complex Spine Specialist\nPrepared pursuant to ER 702 and applicable Washington / Federal Rules of Evidence.",
    ));

    let document_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body>
    {body}
    <w:sectPr>
      <w:pgSz w:w="12240" w:h="15840"/>
      <w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/>
    </w:sectPr>
  </w:body>
</w:document>"#
    );

    let content_types = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>"#;

    let root_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;

    let doc_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"/>"#;

    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut cursor);
        let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

        zip.start_file("[Content_Types].xml", opts)
            .map_err(|e| format!("DOCX zip error: {e}"))?;
        zip.write_all(content_types.as_bytes())
            .map_err(|e| format!("DOCX write error: {e}"))?;

        zip.start_file("_rels/.rels", opts)
            .map_err(|e| format!("DOCX zip error: {e}"))?;
        zip.write_all(root_rels.as_bytes())
            .map_err(|e| format!("DOCX write error: {e}"))?;

        zip.start_file("word/_rels/document.xml.rels", opts)
            .map_err(|e| format!("DOCX zip error: {e}"))?;
        zip.write_all(doc_rels.as_bytes())
            .map_err(|e| format!("DOCX write error: {e}"))?;

        zip.start_file("word/document.xml", opts)
            .map_err(|e| format!("DOCX zip error: {e}"))?;
        zip.write_all(document_xml.as_bytes())
            .map_err(|e| format!("DOCX write error: {e}"))?;

        zip.finish().map_err(|e| format!("DOCX finish error: {e}"))?;
    }

    Ok(cursor.into_inner())
}
