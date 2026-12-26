import React, { useState, useRef, useEffect } from 'react';
import {
  Upload,
  FileText,
  Sparkles,
  ArrowRight,
  Shield,
  UserCheck,
  FolderOpen,
  Cpu,
  CheckCircle2,
  Filter,
} from 'lucide-react';
import type {
  ExpertRole,
  IngestionProgressEvent,
  NativeDiscoveredFile,
} from '../types/medicolegal';
import {
  isNativeDesktop,
  nativePickFiles,
  nativePickFolder,
  nativeScanPaths,
  onNativeDragOver,
  onNativeDrop,
} from '../utils/nativeBridge';

interface UploadAndAnalyzeProps {
  onAnalyzeBrowser: (files: File[], text: string, role: ExpertRole) => Promise<void>;
  onAnalyzeNative: (paths: string[], text: string, role: ExpertRole) => Promise<void>;
  initialNativePaths?: string[];
  isLoading: boolean;
  statusMessage: string;
  progressEvent?: IngestionProgressEvent | null;
  errorMessage?: string;
  hasApiKey: boolean;
  onOpenApiKeyModal: () => void;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export const UploadAndAnalyze: React.FC<UploadAndAnalyzeProps> = ({
  onAnalyzeBrowser,
  onAnalyzeNative,
  initialNativePaths,
  isLoading,
  statusMessage,
  progressEvent,
  errorMessage,
  hasApiKey,
  onOpenApiKeyModal,
}) => {
  const nativeMode = isNativeDesktop();
  const [selectedRole, setSelectedRole] = useState<ExpertRole>('PLAINTIFF');
  const [selectedFiles, setSelectedFiles] = useState<File[]>([]);
  const [nativeFiles, setNativeFiles] = useState<NativeDiscoveredFile[]>([]);
  const [skippedNonClinical, setSkippedNonClinical] = useState<number>(0);
  const [caseFolder, setCaseFolder] = useState<string | null>(null);
  const [pastedText, setPastedText] = useState<string>('');
  const [isDragging, setIsDragging] = useState<boolean>(false);
  const fileInputRef = useRef<HTMLInputElement>(null);

  const ingestNativePathsList = async (paths: string[]) => {
    if (!paths || paths.length === 0) return;
    try {
      const result = await nativeScanPaths(paths);
      setNativeFiles((prev) => {
        const seen = new Set(prev.map((f) => f.path));
        const merged = [...prev];
        for (const f of result.files) {
          if (!seen.has(f.path)) {
            seen.add(f.path);
            merged.push(f);
          }
        }
        return merged;
      });
      setSkippedNonClinical((prev) => prev + result.skipped_non_clinical);
      if (result.case_folder) {
        setCaseFolder(result.case_folder);
      }
    } catch (err) {
      console.error('Native scan failed:', err);
    }
  };

  // Load any paths passed via Explorer double-click or single-instance relaunch
  useEffect(() => {
    if (nativeMode && initialNativePaths && initialNativePaths.length > 0) {
      ingestNativePathsList(initialNativePaths);
    }
  }, [nativeMode, initialNativePaths]);

  // Subscribe to native OS NTFS drag-and-drop events
  useEffect(() => {
    if (!nativeMode) return;
    let unlistenDrop: (() => void) | undefined;
    let unlistenDrag: (() => void) | undefined;

    onNativeDrop((paths) => {
      setIsDragging(false);
      ingestNativePathsList(paths);
    }).then((u) => {
      unlistenDrop = u;
    });

    onNativeDragOver((over) => {
      setIsDragging(over);
    }).then((u) => {
      unlistenDrag = u;
    });

    return () => {
      unlistenDrop?.();
      unlistenDrag?.();
    };
  }, [nativeMode]);

  const handlePickNativeFolder = async () => {
    const folder = await nativePickFolder();
    if (folder) {
      await ingestNativePathsList([folder]);
    }
  };

  const handlePickNativeFiles = async () => {
    const paths = await nativePickFiles();
    if (paths.length > 0) {
      await ingestNativePathsList(paths);
    }
  };

  const handleDragOver = (e: React.DragEvent) => {
    e.preventDefault();
    setIsDragging(true);
  };

  const handleDragLeave = (e: React.DragEvent) => {
    e.preventDefault();
    setIsDragging(false);
  };

  const handleDrop = (e: React.DragEvent) => {
    e.preventDefault();
    setIsDragging(false);
    if (!nativeMode && e.dataTransfer.files && e.dataTransfer.files.length > 0) {
      const droppedFiles = Array.from(e.dataTransfer.files);
      setSelectedFiles((prev) => [...prev, ...droppedFiles]);
    }
  };

  const handleFileChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    if (e.target.files && e.target.files.length > 0) {
      const chosen = Array.from(e.target.files);
      setSelectedFiles((prev) => [...prev, ...chosen]);
    }
  };

  const handleRemoveBrowserFile = (index: number) => {
    setSelectedFiles((prev) => prev.filter((_, i) => i !== index));
  };

  const handleRemoveNativeFile = (path: string) => {
    setNativeFiles((prev) => prev.filter((f) => f.path !== path));
  };

  const hasInputs = nativeMode
    ? nativeFiles.length > 0 || Boolean(pastedText.trim())
    : selectedFiles.length > 0 || Boolean(pastedText.trim());

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!hasApiKey) {
      onOpenApiKeyModal();
      return;
    }
    if (!hasInputs) return;

    if (nativeMode) {
      await onAnalyzeNative(
        nativeFiles.map((f) => f.path),
        pastedText,
        selectedRole
      );
    } else {
      await onAnalyzeBrowser(selectedFiles, pastedText, selectedRole);
    }
  };

  return (
    <div className="max-w-4xl mx-auto space-y-6 py-4">
      {/* Welcome & Directive Hero */}
      <div className="text-center space-y-2.5">
        <div className="inline-flex items-center gap-2 px-3 py-1 rounded-full bg-blue-50 border border-blue-200 text-blue-700 text-xs font-semibold">
          <Sparkles className="w-3.5 h-3.5 text-blue-600" />
          <span>
            {nativeMode
              ? 'Native Rust PDFium + Selective Multi-Core Windows OCR + Parallel Gemini Engine'
              : 'Multimodal Frontier Reasoning Engine'}
          </span>
        </div>
        <h1 className="text-3xl sm:text-4xl font-extrabold text-slate-900 tracking-tight">
          Forensic Record Review & Causation
        </h1>
        <p className="text-sm sm:text-base text-slate-600 max-w-2xl mx-auto">
          {nativeMode
            ? 'Drag entire NTFS case folders or 1,000+ page medical PDFs straight from File Explorer. Embedded text extracts in seconds while scanned image-only pages run through native Windows 11 OCR across all CPU cores.'
            : 'Drop clinical charts, operative notes, and radiology reads. Google Gemini AI reads the records to deliver your comprehensive forensic deliverables in seconds.'}
        </p>
      </div>

      {/* Live Hybrid Ingestion & OCR Telemetry Card */}
      {isLoading && (
        <div className="bg-slate-900 text-white rounded-2xl border border-slate-700 p-6 shadow-lg space-y-4">
          <div className="flex items-center justify-between gap-4">
            <div className="flex items-center gap-2.5">
              <div className="w-8 h-8 rounded-lg bg-blue-500/20 border border-blue-400/30 flex items-center justify-center">
                <Cpu className="w-4 h-4 text-blue-400 animate-pulse" />
              </div>
              <div>
                <div className="text-sm font-bold">
                  {progressEvent?.phase === 'pass1_text'
                    ? 'Pass 1: Native PDFium Text Extraction'
                    : progressEvent?.phase === 'pass2_ocr'
                      ? 'Pass 2: Selective Multi-Core Windows.Media.Ocr'
                      : progressEvent?.phase === 'wave1'
                        ? 'Wave 1: Parallel Clinical Summary & Timeline'
                        : progressEvent?.phase === 'wave2'
                          ? 'Wave 2: Parallel WPI 30.17 Causation, Exhibits & Deposition'
                          : 'Processing Forensic Case Dossier...'}
                </div>
                <div className="text-xs text-slate-300 mt-0.5">
                  {progressEvent?.message || statusMessage}
                </div>
              </div>
            </div>
            <span className="font-mono text-sm font-extrabold text-blue-400">
              {progressEvent?.percent ?? 15}%
            </span>
          </div>

          <div className="w-full h-2.5 rounded-full bg-slate-800 overflow-hidden">
            <div
              className="h-full bg-gradient-to-r from-blue-500 to-emerald-400 transition-all duration-300"
              style={{ width: `${Math.max(5, progressEvent?.percent ?? 15)}%` }}
            />
          </div>

          {progressEvent && progressEvent.totalPages > 0 && (
            <div className="grid grid-cols-2 sm:grid-cols-4 gap-3 pt-1">
              <div className="p-3 rounded-xl bg-slate-800/80 border border-slate-700">
                <div className="text-[10px] uppercase tracking-wider text-slate-400 font-bold">
                  Total Pages
                </div>
                <div className="text-lg font-mono font-extrabold text-white mt-0.5">
                  {progressEvent.totalPages.toLocaleString()}
                </div>
              </div>
              <div className="p-3 rounded-xl bg-slate-800/80 border border-slate-700">
                <div className="text-[10px] uppercase tracking-wider text-slate-400 font-bold">
                  Digital Text
                </div>
                <div className="text-lg font-mono font-extrabold text-blue-400 mt-0.5">
                  {progressEvent.digitalPages.toLocaleString()}
                </div>
              </div>
              <div className="p-3 rounded-xl bg-slate-800/80 border border-slate-700">
                <div className="text-[10px] uppercase tracking-wider text-slate-400 font-bold">
                  Scanned Image-Only
                </div>
                <div className="text-lg font-mono font-extrabold text-amber-400 mt-0.5">
                  {progressEvent.imageOnlyPages.toLocaleString()}
                </div>
              </div>
              <div className="p-3 rounded-xl bg-slate-800/80 border border-slate-700">
                <div className="text-[10px] uppercase tracking-wider text-slate-400 font-bold">
                  Windows OCR Done
                </div>
                <div className="text-lg font-mono font-extrabold text-emerald-400 mt-0.5">
                  {progressEvent.ocrCompleted.toLocaleString()} / {progressEvent.imageOnlyPages.toLocaleString()}
                </div>
              </div>
            </div>
          )}
        </div>
      )}

      {/* Main Ingestion Card */}
      <form
        onSubmit={handleSubmit}
        className="bg-white rounded-2xl border border-slate-200 p-6 sm:p-8 shadow-sm space-y-6"
      >
        {/* Retained Expert Role Selector */}
        <div className="space-y-3">
          <div className="flex items-center justify-between flex-wrap gap-2">
            <label className="text-xs font-bold text-slate-800 uppercase tracking-wider block">
              1. Select Your Retained Expert Role
            </label>
            <span className="text-xs text-slate-500 font-medium">
              Instant Plaintiff ↔ Defense pivot available after ingestion with zero re-OCR
            </span>
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
            {/* Plaintiff Option */}
            <button
              type="button"
              onClick={() => setSelectedRole('PLAINTIFF')}
              className={`p-4 rounded-xl border-2 text-left transition-all flex items-start gap-3.5 ${
                selectedRole === 'PLAINTIFF'
                  ? 'border-blue-600 bg-blue-50/70 shadow-sm ring-1 ring-blue-500/30'
                  : 'border-slate-200 hover:border-slate-300 bg-slate-50/50'
              }`}
            >
              <div
                className={`p-2.5 rounded-lg ${
                  selectedRole === 'PLAINTIFF'
                    ? 'bg-blue-600 text-white'
                    : 'bg-slate-200 text-slate-600'
                }`}
              >
                <UserCheck className="w-5 h-5" />
              </div>
              <div className="flex-1 min-w-0">
                <div className="flex items-center justify-between mb-1">
                  <span
                    className={`text-sm font-bold ${
                      selectedRole === 'PLAINTIFF' ? 'text-blue-900' : 'text-slate-800'
                    }`}
                  >
                    Plaintiff Expert (Injured Party)
                  </span>
                  {selectedRole === 'PLAINTIFF' && (
                    <span className="text-[10px] uppercase font-bold tracking-wider px-2 py-0.5 rounded bg-blue-600 text-white">
                      Selected
                    </span>
                  )}
                </div>
                <p className="text-xs text-slate-600 line-clamp-2">
                  Prove collision causation, traumatic aggravation of asymptomatic pre-existing spine degeneration under WPI 30.17 Eggshell doctrine, and counter defense attacks.
                </p>
              </div>
            </button>

            {/* Defense Option */}
            <button
              type="button"
              onClick={() => setSelectedRole('DEFENSE')}
              className={`p-4 rounded-xl border-2 text-left transition-all flex items-start gap-3.5 ${
                selectedRole === 'DEFENSE'
                  ? 'border-slate-800 bg-slate-100 shadow-sm ring-1 ring-slate-700/30'
                  : 'border-slate-200 hover:border-slate-300 bg-slate-50/50'
              }`}
            >
              <div
                className={`p-2.5 rounded-lg ${
                  selectedRole === 'DEFENSE'
                    ? 'bg-slate-800 text-white'
                    : 'bg-slate-200 text-slate-600'
                }`}
              >
                <Shield className="w-5 h-5" />
              </div>
              <div className="flex-1 min-w-0">
                <div className="flex items-center justify-between mb-1">
                  <span
                    className={`text-sm font-bold ${
                      selectedRole === 'DEFENSE' ? 'text-slate-900' : 'text-slate-800'
                    }`}
                  >
                    Defense Expert (Retaining Insurer / Counsel)
                  </span>
                  {selectedRole === 'DEFENSE' && (
                    <span className="text-[10px] uppercase font-bold tracking-wider px-2 py-0.5 rounded bg-slate-800 text-white">
                      Selected
                    </span>
                  )}
                </div>
                <p className="text-xs text-slate-600 line-clamp-2">
                  Highlight chronic natural degenerative spondylosis, minor delta-V mechanics, treatment gaps, lack of objective neurological deficit, and counter plaintiff claims.
                </p>
              </div>
            </button>
          </div>
        </div>

        {/* Drag and Drop Zone */}
        <div className="space-y-2">
          <label className="text-xs font-bold text-slate-800 uppercase tracking-wider block">
            2. Drop Case Folders or Patient Medical Records (Zero 20 MB Limit)
          </label>
          <div
            onDragOver={handleDragOver}
            onDragLeave={handleDragLeave}
            onDrop={handleDrop}
            onClick={() => {
              if (nativeMode) {
                handlePickNativeFiles();
              } else {
                fileInputRef.current?.click();
              }
            }}
            className={`border-2 border-dashed rounded-xl p-8 flex flex-col items-center justify-center cursor-pointer transition-all ${
              isDragging
                ? 'border-blue-500 bg-blue-50/70 scale-[1.01]'
                : 'border-slate-300 hover:border-blue-400 bg-slate-50/60'
            }`}
          >
            {!nativeMode && (
              <input
                ref={fileInputRef}
                type="file"
                multiple
                accept=".pdf,.png,.jpg,.jpeg,.txt,.md,.docx"
                onChange={handleFileChange}
                className="hidden"
              />
            )}

            <div className="w-14 h-14 rounded-2xl bg-blue-100 text-blue-600 flex items-center justify-center mb-3">
              <Upload className="w-7 h-7" />
            </div>

            <p className="text-sm font-bold text-slate-900 text-center">
              {isDragging
                ? 'Release NTFS folder or medical PDFs to ingest...'
                : nativeMode
                  ? 'Drag entire case folders or PDFs from Windows Explorer here'
                  : 'Click to select or drag and drop patient medical records (PDF)'}
            </p>
            <p className="text-xs text-slate-500 mt-1 text-center">
              {nativeMode
                ? 'Auto-filters hospital CD viewer manuals (Gear-View, Help, Release Notes) • Hybrid PDFium + Multi-Core Windows OCR'
                : 'Upload multi-page PDFs, hospital charts, MRI/CT scans, operative notes, or clinical photos'}
            </p>

            <div className="mt-4 flex flex-wrap items-center justify-center gap-2.5">
              {nativeMode ? (
                <>
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      handlePickNativeFolder();
                    }}
                    className="flex items-center gap-1.5 px-4 py-2 rounded-lg bg-blue-600 hover:bg-blue-700 text-white text-xs font-semibold shadow-xs"
                  >
                    <FolderOpen className="w-3.5 h-3.5" />
                    <span>Open Case Folder (Explorer)</span>
                  </button>
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      handlePickNativeFiles();
                    }}
                    className="flex items-center gap-1.5 px-4 py-2 rounded-lg bg-white border border-slate-300 text-slate-700 text-xs font-semibold shadow-xs hover:bg-slate-50"
                  >
                    <FileText className="w-3.5 h-3.5" />
                    <span>Select PDF Files</span>
                  </button>
                </>
              ) : (
                <button
                  type="button"
                  className="px-4 py-2 rounded-lg bg-white border border-slate-300 text-slate-700 text-xs font-semibold shadow-xs hover:bg-slate-50"
                >
                  Browse Computer Files
                </button>
              )}
            </div>
          </div>
        </div>

        {/* Selected Native NTFS Files List */}
        {nativeMode && nativeFiles.length > 0 && (
          <div className="space-y-2.5">
            <div className="flex items-center justify-between flex-wrap gap-2">
              <span className="text-xs font-bold text-slate-700 uppercase tracking-wider flex items-center gap-1.5">
                <CheckCircle2 className="w-4 h-4 text-emerald-600" />
                <span>
                  Staged Clinical Records ({nativeFiles.length} file
                  {nativeFiles.length === 1 ? '' : 's'} •{' '}
                  {formatBytes(nativeFiles.reduce((acc, f) => acc + f.size, 0))})
                </span>
              </span>
              <div className="flex items-center gap-2">
                {skippedNonClinical > 0 && (
                  <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-amber-50 border border-amber-200 text-amber-800 text-[11px] font-semibold">
                    <Filter className="w-3 h-3" />
                    {skippedNonClinical} CD viewer manual(s) filtered
                  </span>
                )}
                <button
                  type="button"
                  onClick={() => {
                    setNativeFiles([]);
                    setSkippedNonClinical(0);
                    setCaseFolder(null);
                  }}
                  className="text-xs text-slate-500 hover:text-red-600 font-semibold"
                >
                  Clear All
                </button>
              </div>
            </div>

            {caseFolder && (
              <div className="text-[11px] font-mono text-slate-500 bg-slate-50 px-3 py-1.5 rounded-lg border border-slate-200 truncate">
                Export Default Folder: {caseFolder}
              </div>
            )}

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-2 max-h-48 overflow-y-auto pr-1">
              {nativeFiles.map((file) => (
                <div
                  key={file.path}
                  className="flex items-center justify-between p-2.5 rounded-lg bg-slate-50 border border-slate-200 text-xs"
                >
                  <div className="flex items-center gap-2 min-w-0">
                    <FileText className="w-4 h-4 text-blue-600 shrink-0" />
                    <div className="min-w-0">
                      <div className="font-medium text-slate-800 truncate">{file.name}</div>
                      <div className="text-[10px] text-slate-400 font-mono">
                        {formatBytes(file.size)}
                      </div>
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={() => handleRemoveNativeFile(file.path)}
                    className="text-slate-400 hover:text-red-600 font-bold ml-2 px-1"
                  >
                    ×
                  </button>
                </div>
              ))}
            </div>
          </div>
        )}

        {/* Selected Browser Files List */}
        {!nativeMode && selectedFiles.length > 0 && (
          <div className="space-y-2">
            <span className="text-xs font-bold text-slate-700 uppercase tracking-wider block">
              Selected Case Records ({selectedFiles.length})
            </span>
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
              {selectedFiles.map((file, idx) => (
                <div
                  key={idx}
                  className="flex items-center justify-between p-3 rounded-lg bg-slate-50 border border-slate-200 text-xs"
                >
                  <div className="flex items-center gap-2 truncate">
                    <FileText className="w-4 h-4 text-blue-600 flex-shrink-0" />
                    <span className="font-medium text-slate-800 truncate">{file.name}</span>
                  </div>
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      handleRemoveBrowserFile(idx);
                    }}
                    className="text-slate-400 hover:text-red-600 font-bold ml-2"
                  >
                    ×
                  </button>
                </div>
              ))}
            </div>
          </div>
        )}

        {/* Text Paste Fallback */}
        <div className="space-y-2">
          <label className="text-xs font-bold text-slate-700 uppercase tracking-wider block">
            Or Paste Clinic Notes / Summary Text
          </label>
          <textarea
            value={pastedText}
            onChange={(e) => setPastedText(e.target.value)}
            placeholder="Paste raw doctor notes, HPI, MRI impressions, or prior clinical summaries here..."
            rows={3}
            className="w-full rounded-xl border border-slate-300 px-3.5 py-2.5 text-xs text-slate-900 focus:outline-none focus:ring-2 focus:ring-blue-500 font-mono"
          />
        </div>

        {/* Primary Action Button */}
        <div className="pt-1">
          <button
            type="submit"
            disabled={isLoading || !hasInputs}
            className={`w-full py-4 px-6 rounded-xl text-sm font-bold flex items-center justify-center gap-2 text-white shadow-md transition-all ${
              isLoading || !hasInputs
                ? 'bg-slate-300 cursor-not-allowed shadow-none'
                : selectedRole === 'PLAINTIFF'
                  ? 'bg-blue-600 hover:bg-blue-700 shadow-blue-500/25 hover:scale-[1.005]'
                  : 'bg-slate-900 hover:bg-slate-800 shadow-slate-900/25 hover:scale-[1.005]'
            }`}
          >
            {isLoading ? (
              <div className="flex items-center gap-2">
                <div className="w-4 h-4 rounded-full border-2 border-white border-t-transparent animate-spin" />
                <span>{statusMessage || 'Analyzing records with Parallel Gemini Engine...'}</span>
              </div>
            ) : (
              <>
                <Sparkles className="w-4 h-4" />
                <span>
                  Analyze Records as{' '}
                  {selectedRole === 'PLAINTIFF' ? 'Plaintiff Expert' : 'Defense Expert'}
                </span>
                <ArrowRight className="w-4 h-4 ml-1" />
              </>
            )}
          </button>
        </div>

        {/* Error Banner */}
        {errorMessage && (
          <div className="p-4 rounded-xl bg-red-50 border border-red-200 text-red-800 flex items-start gap-3">
            <span className="text-lg">⚠️</span>
            <div className="flex-1 text-xs space-y-1">
              <span className="font-bold block">Processing / Analysis Failed:</span>
              <p className="font-mono whitespace-pre-wrap">{errorMessage}</p>
            </div>
          </div>
        )}
      </form>
    </div>
  );
};
