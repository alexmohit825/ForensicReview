# ForensicReview Architecture Contract (v5.0 — Unified Native Windows Tauri v2)

## Overview
ForensicReview is a strictly private, physician-operated standalone native Windows desktop medicolegal workstation for Board-Certified Neurosurgical Causation analysis under Washington Pattern Jury Instruction (WPI 30.17). It unifies the React 19 + TypeScript + Vite frontend with a compiled Rust (`Tauri v2`) native backend providing hybrid PDFium text extraction, selective multi-core Windows 11 native OCR (`Windows.Media.Ocr`), 2-wave parallel Gemini synthesis, and native NTFS file export.

## Infrastructure & Runtime Architecture
- **Desktop Shell & Packaging:** Tauri v2 (`src-tauri/`) compiled to a single standalone Windows x64 executable (`ForensicReview.exe`) plus NSIS (`x64-setup.exe`) and WiX (`x64_en-US.msi`) installers staged in `dist-win/` and built automatically via `.github/workflows/build-windows.yml`.
- **Windows Shell Integration:**
  - Single-instance enforcement (`tauri-plugin-single-instance`) forwarding Explorer double-click `.pdf` paths to the active window.
  - Explicit Windows `AppUserModelID` (`com.alexmohit.forensicreview`) binding the custom ForensicReview gold/navy scales-and-spine `.ico` to the Windows taskbar.
  - Native Windows Explorer folder/file pickers (`rfd`) + native NTFS drag-and-drop (`WindowEvent::DragDrop`) + automatic non-clinical CD-viewer manual filtering (`gear`, `help`, `manual`, `release_notes`, `specifications`, `technical_spec`, `readme`, `license`, `install`).
- **Hybrid 2-Pass Ingestion Engine (`src-tauri/src/pdf_engine.rs`):**
  - **Pass 1 (Native PDFium Text Extraction):** Direct NTFS parsing via `pdfium-render` (`pdfium.dll` bundled in `resources/` and embedded gzip-compressed inside `ForensicReview.exe` for zero-dependency single-EXE portability). Extracts 1,000+ digital pages in ~1.8 seconds with zero browser RAM spikes.
  - **Pass 2 (Selective Multi-Core Native Windows OCR):** Automatically detects every image-only page (`<= 30` extracted characters) and runs a bounded producer-consumer pipeline where PDFium renders ONLY those pages to BGRA8 bitmaps while a multi-core WinRT MTA thread pool invokes Windows 11's built-in `Windows.Media.Ocr` (`OcrEngine`) in parallel. Achieves 100% page coverage with zero external Tesseract installation and zero 20 MB Gemini `inlineData` payload crashes.
  - **Session Caching:** Extracted + OCR'd dossier and Wave 1 objective outputs are cached in memory and `%LOCALAPPDATA%\ForensicReview\session_cache_v5.json` so Plaintiff ↔ Defense stance pivots require zero re-OCR.
- **2-Wave Parallel Gemini Synthesis Engine (`src-tauri/src/gemini_engine.rs`):**
  - **Wave 1 (`tokio::join!`):** Concurrently synthesizes Deliverable 1 (Clinical Summary + Patient Info, `thinkingBudget: 2048`) and Deliverable 3 (Chronological Timeline, `thinkingBudget: 0`).
  - **Wave 2 (`tokio::join!`):** Concurrently synthesizes Deliverable 2 (WPI 30.17 Causation Opinion, `thinkingBudget: 4096`), Deliverables 4 & 5 (Courtroom Exhibits + Literature, `thinkingBudget: 512`), and Deliverable 6 (Deposition Prep & Cross-Examination Attacks, `thinkingBudget: 4096`).
  - Emits `forensic://deliverable-ready` immediately as each task completes for progressive React tab unlocking.
- **Native Windows Export (`src-tauri/src/docx_export.rs` & `save_binary_export`):**
  - Native Windows Save dialogs (`rfd`) pre-targeted to the ingested attorney/case folder (e.g., `OneDrive\Desktop\Farthing\`) for both Microsoft PowerPoint (`.pptx`) courtroom decks and pure-Rust Microsoft Word (`.docx`) reports.

## Security, Privacy & Rule 11 Compliance (Private Physician Tool Exception)
- **Zero Public Surface Area:** ForensicReview has zero public web listeners, zero third-party proxy servers, and zero multi-tenant cloud storage.
- **Zero Frontend Secret Exposure:** `GEMINI_API_KEY` is resolved strictly inside Rust from `%LOCALAPPDATA%\ForensicReview\settings.json`, git-ignored `.env.local` / `.env`, or process environment variables. It is never bundled into frontend JavaScript.
- **Direct Client-to-Google Enterprise TLS:** All Gemini API requests travel directly from the physician's local workstation over `rustls` HTTPS to Google's `generativelanguage.googleapis.com` API endpoint under Google commercial API zero-training terms.

## Empirical Benchmark Verification (Zero-PHI Telemetry)
Verified locally on `Farthing.pdf` (79.77 MB, 1,185 pages, 10 Windows OCR worker threads):
- **Total Pages Audited:** 1,185 (100.00% coverage)
- **Pass 1 (PDFium Embedded Text):** 921 digital pages (1,838,921 chars) in **1.81 s**
- **Pass 2 (Selective Native Windows OCR):** 264/264 image-only scanned pages processed (264/264 yielded text; 434,316 chars recovered) in **11.55 s**
- **Total End-to-End Ingestion + 100% OCR Time:** **13.90 s**
