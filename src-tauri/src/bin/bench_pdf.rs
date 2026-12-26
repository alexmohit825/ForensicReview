use forensicreview_lib::pdf_engine;
use std::env;

/// Privacy-Safe PDF + Selective Native Windows OCR Benchmark Harness
/// STRICT PRIVACY: Prints ONLY timing, page counts, and character-count metrics — ZERO PHI or clinical text.
fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("Usage: bench_pdf <path-to-pdf-or-folder>");
        std::process::exit(2);
    }

    println!("=== ForensicReview Native Rust Hybrid PDF + Selective Windows OCR Benchmark ===");
    println!("Target Path Count: {}", args.len());

    let result = pdf_engine::ingest_paths(&args, "", |ev| {
        if ev.phase == "pass1_text" && ev.total_pages % 250 == 0 {
            println!(
                "[Progress {:>3}%] {} (digital={}, image_only={})",
                ev.percent, ev.phase, ev.digital_pages, ev.image_only_pages
            );
        } else if ev.phase == "pass2_ocr" && (ev.ocr_completed % 50 == 0 || ev.ocr_completed == ev.image_only_pages) {
            println!(
                "[Progress {:>3}%] {} (ocr_done={}/{}, with_text={})",
                ev.percent, ev.phase, ev.ocr_completed, ev.image_only_pages, ev.ocr_with_text
            );
        }
    });

    match result {
        Ok(ingested) => {
            let c = ingested.coverage;
            println!("\n=== BENCHMARK RESULTS (ZERO-PHI TELEMETRY ONLY) ===");
            println!("Total Clinical Files        : {}", c.total_files);
            println!("Skipped Non-Clinical Files  : {}", c.skipped_non_clinical_files);
            println!("Total Pages                 : {}", c.total_pages);
            println!("Digital Text Pages (>30 ch) : {}", c.digital_pages);
            println!("Image-Only Pages (<=30 ch)  : {}", c.image_only_pages);
            println!("OCR Pages Processed         : {}", c.ocr_pages_processed);
            println!("OCR Pages With Text         : {}", c.ocr_pages_with_text);
            println!("Digital Characters Extracted: {}", c.digital_chars);
            println!("OCR Characters Extracted    : {}", c.ocr_chars);
            println!("Total Characters Extracted  : {}", c.digital_chars + c.ocr_chars);
            println!("Curated Dossier Pages       : {}", c.selected_dossier_pages);
            println!("Curated Dossier Characters  : {}", c.dossier_chars);
            println!("Page Coverage (%)           : {:.2}%", c.coverage_percent);
            println!("OCR Worker Threads Used     : {}", c.ocr_threads_used);
            println!("Pass 1 (PDFium Text) Time   : {} ms ({:.2} s)", c.pass1_ms, c.pass1_ms as f64 / 1000.0);
            println!("Pass 2 (Selective OCR) Time : {} ms ({:.2} s)", c.pass2_ocr_ms, c.pass2_ocr_ms as f64 / 1000.0);
            println!("Total Ingestion Time        : {} ms ({:.2} s)", c.total_ms, c.total_ms as f64 / 1000.0);
        }
        Err(err) => {
            eprintln!("BENCHMARK FAILED: {err}");
            std::process::exit(1);
        }
    }
}
