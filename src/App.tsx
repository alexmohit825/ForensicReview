import React, { useState, useEffect } from 'react';
import type {
  MedicolegalCaseAnalysis,
  ExpertRole,
  IngestionProgressEvent,
  DeliverableReadyEvent,
} from './types/medicolegal';
import {
  analyzeRecordsWithGemini,
  getSavedGeminiApiKey,
  hasGeminiApiKey,
} from './services/geminiService';
import {
  isNativeDesktop,
  nativeAnalyzeCase,
  nativeClearCachedSession,
  nativeExportWordReport,
  nativeGetApiKeyStatus,
  nativeGetLaunchPaths,
  nativePivotExpertStance,
  onDeliverableReady,
  onIngestionProgress,
  onLaunchPaths,
} from './utils/nativeBridge';
import { Navbar } from './components/Navbar';
import { UploadAndAnalyze } from './components/UploadAndAnalyze';
import { Deliverable1Summary } from './components/Deliverable1Summary';
import { Deliverable2Causation } from './components/Deliverable2Causation';
import { Deliverable3Timeline } from './components/Deliverable3Timeline';
import { Deliverable4Presentation } from './components/Deliverable4Presentation';
import { Deliverable5Literature } from './components/Deliverable5Literature';
import { Deliverable6DepositionPrep } from './components/Deliverable6DepositionPrep';
import { ApiKeyModal } from './components/ApiKeyModal';
import { CheckCircle2, Cpu, Zap } from 'lucide-react';

const ACTIVE_ANALYSIS_STORAGE_KEY = 'forensicreview_active_analysis_v5';

function createEmptyAnalysis(role: ExpertRole): MedicolegalCaseAnalysis {
  return {
    id: `case-${Date.now()}`,
    createdAt: new Date().toISOString(),
    patientInfo: {
      patientName: 'Synthesizing Case...',
      dateOfIncident: '',
      caseCaption: 'Forensic Medicolegal Review',
    },
    deliverable1_summary: {
      executiveOverview: '',
      historyOfPresentIllness: '',
      imagingFindings: [],
      physicalExamHighlights: [],
      treatmentCourseSummary: '',
    },
    deliverable2_causation: {
      formalMedicalOpinion: '',
      standardOfCareDetermination: '',
      biomechanicalCausation: '',
      eggshellSkullAnalysis: '',
      prognosisAndFutureCare: '',
    },
    deliverable3_timeline: [],
    deliverable4_presentationSlides: [],
    deliverable5_literature: [],
    deliverable6_depositionPrep: {
      expertRole: role,
      crossExaminationVulnerabilities: [],
      plaintiffSpecificStrategy: '',
      defenseSpecificStrategy: '',
      goldenRulesForDeposition: [],
    },
  };
}

export const App: React.FC = () => {
  const nativeMode = isNativeDesktop();

  const [caseAnalysis, setCaseAnalysis] = useState<MedicolegalCaseAnalysis | null>(() => {
    const saved = localStorage.getItem(ACTIVE_ANALYSIS_STORAGE_KEY);
    if (saved) {
      try {
        return JSON.parse(saved);
      } catch (e) {
        console.error('Failed to parse saved case analysis', e);
      }
    }
    return null;
  });

  const [activeTab, setActiveTab] = useState<number>(1);
  const [unlockedTabs, setUnlockedTabs] = useState<Set<number>>(
    () => new Set([1, 2, 3, 4, 5, 6])
  );
  const [activeRole, setActiveRole] = useState<ExpertRole>('PLAINTIFF');
  const [isLoading, setIsLoading] = useState<boolean>(false);
  const [isPivotingStance, setIsPivotingStance] = useState<boolean>(false);
  const [isExportingWord, setIsExportingWord] = useState<boolean>(false);
  const [exportBanner, setExportBanner] = useState<string | null>(null);
  const [statusMessage, setStatusMessage] = useState<string>('');
  const [progressEvent, setProgressEvent] = useState<IngestionProgressEvent | null>(null);
  const [errorMessage, setErrorMessage] = useState<string>('');
  const [isApiKeyModalOpen, setIsApiKeyModalOpen] = useState<boolean>(false);
  const [hasApiKey, setHasApiKey] = useState<boolean>(() =>
    nativeMode ? true : hasGeminiApiKey()
  );
  const [launchPaths, setLaunchPaths] = useState<string[]>([]);

  // Check Rust local API key status & Explorer double-click launch paths on startup
  useEffect(() => {
    if (!nativeMode) return;

    nativeGetApiKeyStatus()
      .then((s) => setHasApiKey(s.hasKey))
      .catch(() => setHasApiKey(false));

    nativeGetLaunchPaths()
      .then((paths) => {
        if (paths.length > 0) {
          setCaseAnalysis(null);
          setLaunchPaths(paths);
        }
      })
      .catch(() => {});

    let unlistenLaunch: (() => void) | undefined;
    let unlistenProgress: (() => void) | undefined;
    let unlistenDeliverable: (() => void) | undefined;

    onLaunchPaths((paths) => {
      if (paths.length > 0) {
        setCaseAnalysis(null);
        setLaunchPaths(paths);
      }
    }).then((u) => {
      unlistenLaunch = u;
    });

    onIngestionProgress((ev) => {
      setProgressEvent(ev);
      setStatusMessage(ev.message);
    }).then((u) => {
      unlistenProgress = u;
    });

    // Progressive tab unlock: surface each deliverable immediately as its parallel Gemini wave finishes!
    onDeliverableReady((ev: DeliverableReadyEvent) => {
      setCaseAnalysis((prev) => {
        const base = prev ? { ...prev } : createEmptyAnalysis(activeRole);
        if (ev.patientInfo) {
          base.patientInfo = ev.patientInfo;
        }
        if (ev.key === 'deliverable1_summary') {
          base.deliverable1_summary = ev.data;
        } else if (ev.key === 'deliverable2_causation') {
          base.deliverable2_causation = ev.data;
        } else if (ev.key === 'deliverable3_timeline') {
          base.deliverable3_timeline = ev.data;
        } else if (ev.key === 'deliverable4_presentationSlides') {
          base.deliverable4_presentationSlides = ev.data;
        } else if (ev.key === 'deliverable6_depositionPrep') {
          base.deliverable6_depositionPrep = ev.data;
        }
        if (ev.extraKey === 'deliverable5_literature' && ev.extraData) {
          base.deliverable5_literature = ev.extraData;
        }
        return base;
      });

      setUnlockedTabs((prev) => {
        const next = new Set(prev);
        if (ev.key === 'deliverable1_summary') next.add(1);
        if (ev.key === 'deliverable2_causation') next.add(2);
        if (ev.key === 'deliverable3_timeline') next.add(3);
        if (ev.key === 'deliverable4_presentationSlides') next.add(4);
        if (ev.extraKey === 'deliverable5_literature') next.add(5);
        if (ev.key === 'deliverable6_depositionPrep') next.add(6);
        return next;
      });
    }).then((u) => {
      unlistenDeliverable = u;
    });

    return () => {
      unlistenLaunch?.();
      unlistenProgress?.();
      unlistenDeliverable?.();
    };
  }, [nativeMode, activeRole]);

  // Save active analysis to localStorage
  useEffect(() => {
    if (caseAnalysis) {
      try {
        localStorage.setItem(ACTIVE_ANALYSIS_STORAGE_KEY, JSON.stringify(caseAnalysis));
      } catch (e) {
        console.warn('Could not save case analysis to localStorage', e);
      }
      if (caseAnalysis.deliverable6_depositionPrep?.expertRole) {
        setActiveRole(caseAnalysis.deliverable6_depositionPrep.expertRole);
      }
    }
  }, [caseAnalysis]);

  const refreshApiKeyState = async () => {
    if (nativeMode) {
      try {
        const s = await nativeGetApiKeyStatus();
        setHasApiKey(s.hasKey);
      } catch {
        setHasApiKey(false);
      }
    } else {
      setHasApiKey(hasGeminiApiKey());
    }
  };

  const handleAnalyzeBrowser = async (files: File[], text: string, role: ExpertRole) => {
    const apiKey = getSavedGeminiApiKey();
    if (!apiKey) {
      setIsApiKeyModalOpen(true);
      return;
    }

    try {
      setIsLoading(true);
      setActiveRole(role);
      setErrorMessage('');
      const result = await analyzeRecordsWithGemini(files, text, apiKey, role, (msg) => {
        setStatusMessage(msg);
      });
      setCaseAnalysis(result);
      setUnlockedTabs(new Set([1, 2, 3, 4, 5, 6]));
      setActiveTab(1);
    } catch (err: any) {
      console.error('Analysis failed:', err);
      const msg =
        err.message ||
        'Failed to analyze records with Gemini. Please check your API key and connection.';
      setErrorMessage(msg);
    } finally {
      setIsLoading(false);
      setStatusMessage('');
    }
  };

  const handleAnalyzeNative = async (paths: string[], text: string, role: ExpertRole) => {
    if (!hasApiKey) {
      setIsApiKeyModalOpen(true);
      return;
    }

    try {
      setIsLoading(true);
      setActiveRole(role);
      setErrorMessage('');
      setProgressEvent(null);
      setUnlockedTabs(new Set());
      setStatusMessage('Initializing native Rust PDFium + Windows OCR pipeline...');

      const finalResult = await nativeAnalyzeCase(paths, text, role, false);
      setCaseAnalysis(finalResult);
      setUnlockedTabs(new Set([1, 2, 3, 4, 5, 6]));
      setActiveTab(1);
    } catch (err: unknown) {
      console.error('Native analysis failed:', err);
      setCaseAnalysis(null);
      setErrorMessage(err instanceof Error ? err.message : String(err));
    } finally {
      setIsLoading(false);
      setStatusMessage('');
    }
  };

  const handlePivotStance = async (newRole: ExpertRole) => {
    if (!caseAnalysis || isPivotingStance) return;
    if (!nativeMode) {
      setActiveRole(newRole);
      return;
    }

    try {
      setIsPivotingStance(true);
      setErrorMessage('');
      setActiveRole(newRole);
      // Summary (1) and Timeline (3) stay unlocked & untouched!
      setUnlockedTabs(new Set([1, 3]));
      const updated = await nativePivotExpertStance(newRole, caseAnalysis);
      setCaseAnalysis(updated);
      setUnlockedTabs(new Set([1, 2, 3, 4, 5, 6]));
      setExportBanner(
        `Instant Stance Pivot Complete (${newRole} Expert) — Wave 2 re-synthesized in ${((updated.aiTiming?.wave2Ms ?? 0) / 1000).toFixed(1)}s with zero re-OCR.`
      );
      setTimeout(() => setExportBanner(null), 6000);
    } catch (err: unknown) {
      setUnlockedTabs(new Set([1, 2, 3, 4, 5, 6]));
      setErrorMessage(err instanceof Error ? err.message : String(err));
    } finally {
      setIsPivotingStance(false);
    }
  };

  const handleExportWord = async () => {
    if (!caseAnalysis || !nativeMode) return;
    try {
      setIsExportingWord(true);
      const savedPath = await nativeExportWordReport(caseAnalysis);
      if (savedPath) {
        setExportBanner(`Saved Word courtroom report directly to: ${savedPath}`);
        setTimeout(() => setExportBanner(null), 7000);
      }
    } catch (err: unknown) {
      setErrorMessage(err instanceof Error ? err.message : String(err));
    } finally {
      setIsExportingWord(false);
    }
  };

  const handleNewCase = () => {
    setCaseAnalysis(null);
    setErrorMessage('');
    setProgressEvent(null);
    setLaunchPaths([]);
    setUnlockedTabs(new Set([1, 2, 3, 4, 5, 6]));
    localStorage.removeItem(ACTIVE_ANALYSIS_STORAGE_KEY);
    if (nativeMode) {
      nativeClearCachedSession().catch(() => {});
    }
    setActiveTab(1);
  };

  return (
    <div className="min-h-screen bg-slate-50 text-slate-900 font-sans selection:bg-blue-600 selection:text-white flex flex-col overflow-x-hidden w-full">
      {/* Light Theme Navbar */}
      <Navbar
        activeTab={activeTab}
        onSelectTab={(tab) => setActiveTab(tab)}
        patientName={caseAnalysis?.patientInfo.patientName || ''}
        hasAnalysis={Boolean(caseAnalysis)}
        hasApiKey={hasApiKey}
        isNative={nativeMode}
        activeRole={activeRole}
        isPivotingStance={isPivotingStance}
        isExportingWord={isExportingWord}
        unlockedTabs={unlockedTabs}
        coverage={caseAnalysis?.coverage}
        onOpenApiKeyModal={() => setIsApiKeyModalOpen(true)}
        onNewCase={handleNewCase}
        onPivotStance={nativeMode ? handlePivotStance : undefined}
        onExportWord={nativeMode ? handleExportWord : undefined}
      />

      {/* Main Workspace */}
      <main className="flex-1 max-w-7xl w-full mx-auto px-4 sm:px-6 lg:px-8 py-6">
        {/* Live Progressive Synthesis Banner while Wave 2 is completing */}
        {caseAnalysis && (isLoading || isPivotingStance) && (
          <div className="mb-5 p-4 rounded-xl bg-slate-900 text-white border border-slate-700 flex items-center justify-between gap-4 shadow-md">
            <div className="flex items-center gap-3">
              <div className="w-4 h-4 rounded-full border-2 border-blue-400 border-t-transparent animate-spin shrink-0" />
              <div className="text-xs">
                <span className="font-bold text-blue-300">Parallel Wave Pipeline Active: </span>
                <span>{statusMessage || 'Synthesizing remaining courtroom deliverables...'}</span>
              </div>
            </div>
            <span className="text-[11px] font-mono text-emerald-400 shrink-0">
              {unlockedTabs.size}/6 tabs ready
            </span>
          </div>
        )}

        {/* Export / Pivot Confirmation Banner */}
        {exportBanner && (
          <div className="mb-5 p-3.5 rounded-xl bg-emerald-50 border border-emerald-200 text-emerald-900 text-xs flex items-center gap-2 shadow-xs">
            <CheckCircle2 className="w-4 h-4 text-emerald-600 shrink-0" />
            <span className="font-medium break-all">{exportBanner}</span>
          </div>
        )}

        {/* 100% Page Coverage & Parallel AI Performance Strip */}
        {caseAnalysis?.coverage && !isLoading && (
          <div className="mb-5 p-3.5 rounded-xl bg-white border border-slate-200 shadow-xs flex flex-wrap items-center justify-between gap-3 text-xs">
            <div className="flex flex-wrap items-center gap-2.5">
              <span className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-emerald-50 border border-emerald-200 text-emerald-800 font-bold">
                <Cpu className="w-3.5 h-3.5 text-emerald-600" />
                {caseAnalysis.coverage.coveragePercent.toFixed(0)}% Page Coverage Verified
              </span>
              <span className="text-slate-600 font-mono">
                {caseAnalysis.coverage.totalPages.toLocaleString()} pages ({caseAnalysis.coverage.digitalPages.toLocaleString()} digital +{' '}
                {caseAnalysis.coverage.ocrPagesProcessed.toLocaleString()} native Windows OCR)
              </span>
              <span className="text-slate-400">•</span>
              <span className="text-slate-600 font-mono">
                Extraction + OCR: {(caseAnalysis.coverage.totalMs / 1000).toFixed(1)}s
              </span>
            </div>
            {caseAnalysis.aiTiming && (
              <div className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-blue-50 border border-blue-200 text-blue-800 font-mono font-semibold">
                <Zap className="w-3.5 h-3.5 text-blue-600" />
                <span>
                  Parallel Gemini ({caseAnalysis.aiTiming.modelUsed}):{' '}
                  {(caseAnalysis.aiTiming.totalAiMs / 1000).toFixed(1)}s
                </span>
              </div>
            )}
          </div>
        )}

        {/* If no analysis, show Upload & Ingestion Screen */}
        {!caseAnalysis && (
          <UploadAndAnalyze
            onAnalyzeBrowser={handleAnalyzeBrowser}
            onAnalyzeNative={handleAnalyzeNative}
            initialNativePaths={launchPaths}
            isLoading={isLoading}
            statusMessage={statusMessage}
            progressEvent={progressEvent}
            errorMessage={errorMessage}
            hasApiKey={hasApiKey}
            onOpenApiKeyModal={() => setIsApiKeyModalOpen(true)}
          />
        )}

        {/* When Analysis is Loaded, Render the 6 Deliverables */}
        {caseAnalysis && (
          <div>
            {activeTab === 1 && (
              <Deliverable1Summary
                summary={caseAnalysis.deliverable1_summary}
                patientInfo={caseAnalysis.patientInfo}
              />
            )}

            {activeTab === 2 && (
              <Deliverable2Causation
                causation={caseAnalysis.deliverable2_causation}
                patientInfo={caseAnalysis.patientInfo}
              />
            )}

            {activeTab === 3 && (
              <Deliverable3Timeline
                timeline={caseAnalysis.deliverable3_timeline}
                patientInfo={caseAnalysis.patientInfo}
              />
            )}

            {activeTab === 4 && <Deliverable4Presentation caseData={caseAnalysis} />}

            {activeTab === 5 && (
              <Deliverable5Literature
                literature={caseAnalysis.deliverable5_literature}
                patientInfo={caseAnalysis.patientInfo}
              />
            )}

            {activeTab === 6 && (
              <Deliverable6DepositionPrep
                caseData={caseAnalysis}
                onOpenApiKeyModal={() => setIsApiKeyModalOpen(true)}
                hasApiKey={hasApiKey}
              />
            )}
          </div>
        )}
      </main>

      {/* Footer */}
      <footer className="border-t border-slate-200 bg-white py-5 mt-12 text-center text-xs text-slate-500">
        <div className="max-w-7xl mx-auto px-4">
          <p className="font-medium text-slate-700">
            ForensicReview — Native Windows Medicolegal Workstation for Dr. A. Alex Mohit
          </p>
          <p className="mt-1 text-[11px] text-slate-400">
            Hybrid Rust PDFium + Selective Multi-Core Windows.Media.Ocr + Parallel Gemini Engine. Direct Machine-to-Google TLS Isolation.
          </p>
        </div>
      </footer>

      {/* Gemini API Key Modal */}
      <ApiKeyModal
        isOpen={isApiKeyModalOpen}
        onClose={() => setIsApiKeyModalOpen(false)}
        onSaved={refreshApiKeyState}
      />
    </div>
  );
};

export default App;
