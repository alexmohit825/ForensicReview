# ForensicReview — Native Windows Medicolegal Workstation (v5.0)

[![Tauri v2](https://img.shields.io/badge/Tauri-v2%20Native%20Windows-24C8DB?logo=tauri&logoColor=white)](https://tauri.app/)
[![Rust](https://img.shields.io/badge/Rust-PDFium%20%2B%20WinRT%20OCR-000000?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![React](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black)](https://react.dev/)
[![TypeScript](https://img.shields.io/badge/TypeScript-6.0-3178C6?logo=typescript&logoColor=white)](https://www.typescriptlang.org/)
[![Google Gemini](https://img.shields.io/badge/Google%20Gemini-3.8%20Flash%20Parallel-4285F4?logo=google&logoColor=white)](https://ai.google.dev/)

> Engineered for **Dr. A. Alex Mohit, MD, PhD** — Board-Certified Neurosurgeon & Forensic Medicolegal Expert.

---

## Architecture Highlights (Unified Tauri v2 Desktop)

**ForensicReview v5.0** unifies the React/Vite courtroom UI with a high-speed compiled **Rust Tauri v2 backend** delivering:

1. **Direct NTFS Folder & File Ingestion:** Drag entire hospital discovery folders or 1,000+ page PDFs straight from Windows Explorer (or double-click `.pdf` files). Automatically strips non-clinical CD-viewer manuals (`Gear-View`, `Help`, `Release Notes`, `Manual`).
2. **Hybrid 2-Pass PDFium + Selective Multi-Core Windows 11 OCR:**
   - **Pass 1 (PDFium):** Extracts embedded text from every page natively on NTFS (~1.8s for 1,185 pages).
   - **Pass 2 (Windows.Media.Ocr):** Automatically isolates every scanned image-only page (`<= 30` chars) and runs native WinRT OCR in parallel across CPU cores — capturing 100% of scanned charts with zero external Tesseract install and zero 20 MB upload crashes.
3. **2-Wave Parallel Gemini Synthesis (Rust `tokio::join!`):**
   - **Wave 1 (Parallel):** Deliverable 1 (Clinical Summary) + Deliverable 3 (Chronological Timeline).
   - **Wave 2 (Parallel):** Deliverable 2 (Washington WPI 30.17 Causation) + Deliverables 4 & 5 (Courtroom Slides & Literature) + Deliverable 6 (Deposition Prep & Cross-Examination Attacks).
   - Progressive tab unlock streams each deliverable to the UI the moment it finishes.
4. **Instant Plaintiff ↔ Defense Stance Pivot:** Caches the extracted + OCR'd dossier and objective Wave 1 outputs locally so switching stances re-evaluates only Wave 2 in parallel without re-OCR'ing.
5. **Native Case-Folder Exports:** Save Microsoft PowerPoint (`.pptx`) courtroom exhibits and native Microsoft Word (`.docx`) reports directly into the ingested attorney/case folder via Windows Save dialogs.

---

## Verified Real-World Benchmark (Zero-PHI Telemetry)

Tested on a real 79.77 MB, 1,185-page mixed digital/scanned medicolegal dossier:

| Stage | Result | Elapsed Time |
| :--- | :--- | :--- |
| **Pass 1 — Native PDFium Text** | 921 digital pages (1,838,921 chars) | **1.81 s** |
| **Pass 2 — Multi-Core Windows.Media.Ocr (10 cores)** | 264 / 264 scanned image-only pages (434,316 chars recovered) | **11.55 s** |
| **Total Hybrid Ingestion (100.00% Coverage)** | 1,185 / 1,185 pages (2,273,237 total chars) | **13.90 s** |

---

## Building Standalone Windows Binaries Locally

```powershell
# 1. Download PDFium Windows x64 binary (cached in src-tauri/resources/pdfium.dll)
npm run fetch:pdfium

# 2. Build standalone ForensicReview.exe + NSIS setup + MSI installer
npm run tauri:build
```

Artifacts are staged under `dist-win/`:
- `ForensicReview.exe` — Portable zero-dependency standalone executable (auto-extracts embedded PDFium runtime on first launch)
- `ForensicReview_5.0.0_x64-setup.exe` — Per-user NSIS Windows installer
- `ForensicReview_5.0.0_x64_en-US.msi` — Windows MSI enterprise installer

---

## Security & Privacy

- **Zero Key Exposure:** `GEMINI_API_KEY` is read strictly inside Rust from `%LOCALAPPDATA%\ForensicReview\settings.json` or local git-ignored `.env.local` — never bundled in frontend JS.
- **Direct Machine-to-Google TLS:** Zero intermediary servers or proxies ever touch patient records or API keys.
