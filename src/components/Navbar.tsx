import React from 'react';
import {
  Scale,
  Key,
  Plus,
  CheckCircle2,
  FileDown,
  RefreshCw,
  Shield,
  UserCheck,
  Cpu,
} from 'lucide-react';
import type { ExpertRole, IngestionCoverage } from '../types/medicolegal';

interface NavbarProps {
  activeTab: number;
  onSelectTab: (tab: number) => void;
  patientName: string;
  hasAnalysis: boolean;
  hasApiKey: boolean;
  isNative: boolean;
  activeRole?: ExpertRole;
  isPivotingStance?: boolean;
  isExportingWord?: boolean;
  unlockedTabs?: Set<number>;
  coverage?: IngestionCoverage;
  onOpenApiKeyModal: () => void;
  onNewCase: () => void;
  onPivotStance?: (newRole: ExpertRole) => void;
  onExportWord?: () => void;
}

export const Navbar: React.FC<NavbarProps> = ({
  activeTab,
  onSelectTab,
  patientName,
  hasAnalysis,
  hasApiKey,
  isNative,
  activeRole = 'PLAINTIFF',
  isPivotingStance = false,
  isExportingWord = false,
  unlockedTabs,
  coverage,
  onOpenApiKeyModal,
  onNewCase,
  onPivotStance,
  onExportWord,
}) => {
  const nextRole: ExpertRole = activeRole === 'PLAINTIFF' ? 'DEFENSE' : 'PLAINTIFF';

  const tabReady = (tabNum: number) => !unlockedTabs || unlockedTabs.has(tabNum);

  return (
    <header className="sticky top-0 z-50 bg-white/95 backdrop-blur border-b border-slate-200 shadow-sm">
      <div className="max-w-7xl mx-auto px-4 sm:px-6 lg:px-8">
        {/* Top Header Row */}
        <div className="h-16 flex items-center justify-between gap-3">
          {/* Logo & Clinical Branding */}
          <div className="flex items-center gap-3 min-w-0">
            <div className="flex items-center justify-center w-10 h-10 rounded-xl bg-[#F5EFE2] text-[#141414] border border-[#E4DAC6] shadow-xs shrink-0">
              <Scale className="w-5 h-5" />
            </div>
            <div className="min-w-0">
              <div className="flex items-center gap-1.5 flex-wrap">
                <span className="font-extrabold text-base sm:text-lg tracking-tight text-slate-900">
                  Forensic<span className="text-blue-600">Review</span>
                </span>
                <span className="hidden md:inline-block text-[10px] uppercase font-bold tracking-wider px-2 py-0.5 rounded bg-blue-50 text-blue-700 border border-blue-200">
                  {isNative ? 'Native Rust + Windows OCR' : 'AI Medicolegal Workstation'}
                </span>
                <span className="hidden lg:inline-block text-[10px] font-mono font-bold px-2 py-0.5 rounded bg-emerald-50 text-emerald-700 border border-emerald-300">
                  v5.0 • {isNative ? 'Tauri Desktop' : 'Web'}
                </span>
              </div>
              <div className="text-xs text-slate-500 font-medium truncate max-w-md flex items-center gap-2">
                <span className="truncate">
                  {patientName ? `Active Case: ${patientName}` : 'Awaiting Medical Records Ingestion'}
                </span>
                {coverage && coverage.totalPages > 0 && (
                  <span className="hidden sm:inline-flex items-center gap-1 px-1.5 py-0.5 rounded bg-emerald-50 text-emerald-800 border border-emerald-200 text-[10px] font-mono font-bold shrink-0">
                    <Cpu className="w-3 h-3 text-emerald-600" />
                    {coverage.coveragePercent.toFixed(0)}% Coverage ({coverage.digitalPages} digital + {coverage.ocrPagesProcessed} OCR)
                  </span>
                )}
              </div>
            </div>
          </div>

          {/* Right Action Bar */}
          <div className="flex items-center gap-2 shrink-0">
            {/* Instant Stance Pivot Button */}
            {hasAnalysis && onPivotStance && (
              <button
                onClick={() => onPivotStance(nextRole)}
                disabled={isPivotingStance}
                className={`hidden md:flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-bold border transition-all ${
                  isPivotingStance
                    ? 'bg-slate-100 text-slate-400 border-slate-200 cursor-wait'
                    : activeRole === 'PLAINTIFF'
                      ? 'bg-slate-900 hover:bg-slate-800 text-white border-slate-900'
                      : 'bg-blue-600 hover:bg-blue-700 text-white border-blue-600'
                }`}
                title="Re-evaluate Causation, Slides, Literature & Deposition Prep for the opposite stance without re-OCR'ing records"
              >
                {isPivotingStance ? (
                  <>
                    <RefreshCw className="w-3.5 h-3.5 animate-spin" />
                    <span>Pivoting to {nextRole}...</span>
                  </>
                ) : nextRole === 'DEFENSE' ? (
                  <>
                    <Shield className="w-3.5 h-3.5" />
                    <span>Pivot → Defense</span>
                  </>
                ) : (
                  <>
                    <UserCheck className="w-3.5 h-3.5" />
                    <span>Pivot → Plaintiff</span>
                  </>
                )}
              </button>
            )}

            {/* Native Word (.docx) Export */}
            {hasAnalysis && isNative && onExportWord && (
              <button
                onClick={onExportWord}
                disabled={isExportingWord}
                className="hidden sm:flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold bg-emerald-50 hover:bg-emerald-100 text-emerald-800 border border-emerald-300 transition-colors"
                title="Save complete courtroom Word report (.docx) directly to case folder"
              >
                <FileDown className="w-3.5 h-3.5 text-emerald-700" />
                <span>{isExportingWord ? 'Saving...' : 'Export .DOCX'}</span>
              </button>
            )}

            {/* Gemini API Key Trigger */}
            <button
              onClick={onOpenApiKeyModal}
              className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium border transition-colors ${
                hasApiKey
                  ? 'bg-slate-50 text-slate-700 border-slate-300 hover:bg-slate-100'
                  : 'bg-amber-50 text-amber-800 border-amber-300 animate-pulse'
              }`}
              title="Configure Google Gemini API Key"
            >
              <Key className="w-3.5 h-3.5 text-slate-500" />
              <span className="hidden sm:inline">
                {hasApiKey ? 'Gemini Key Active' : 'Enter Gemini Key'}
              </span>
              {hasApiKey && <CheckCircle2 className="w-3.5 h-3.5 text-emerald-600" />}
            </button>

            {/* New Case Button */}
            <button
              onClick={onNewCase}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold bg-blue-600 hover:bg-blue-700 text-white shadow-xs transition-colors"
            >
              <Plus className="w-4 h-4" />
              <span>New Case</span>
            </button>
          </div>
        </div>

        {/* The 6 Deliverables Navigation Bar (Progressive Unlock) */}
        {hasAnalysis && (
          <div className="flex items-center gap-1 border-t border-slate-100 py-2 overflow-x-auto text-xs font-semibold">
            {[
              { id: 1, label: '1. Clinical Summary' },
              { id: 2, label: '2. Causation & Opinion' },
              { id: 3, label: '3. Timeline (Graphic & Table)' },
              { id: 4, label: '4. PowerPoint Deck (PPT)' },
              { id: 5, label: '5. Literature Support' },
            ].map((tab) => {
              const ready = tabReady(tab.id);
              return (
                <button
                  key={tab.id}
                  onClick={() => ready && onSelectTab(tab.id)}
                  disabled={!ready}
                  className={`flex items-center gap-2 px-3.5 py-2 rounded-lg transition-all whitespace-nowrap ${
                    activeTab === tab.id
                      ? 'bg-blue-600 text-white shadow-sm font-bold'
                      : ready
                        ? 'text-slate-600 hover:text-slate-900 hover:bg-slate-100'
                        : 'text-slate-400 bg-slate-50 cursor-wait'
                  }`}
                >
                  {!ready && (
                    <span className="w-2.5 h-2.5 rounded-full border-2 border-slate-300 border-t-blue-500 animate-spin" />
                  )}
                  <span>{tab.label}</span>
                </button>
              );
            })}

            <button
              onClick={() => tabReady(6) && onSelectTab(6)}
              disabled={!tabReady(6)}
              className={`flex items-center gap-2 px-3.5 py-2 rounded-lg transition-all whitespace-nowrap ${
                activeTab === 6
                  ? 'bg-rose-600 text-white shadow-sm font-bold'
                  : tabReady(6)
                    ? 'text-rose-700 bg-rose-50/70 hover:bg-rose-100 border border-rose-200/60'
                    : 'text-slate-400 bg-slate-50 cursor-wait'
              }`}
            >
              <span className="flex items-center gap-1.5">
                {tabReady(6) ? (
                  <span className="w-2 h-2 rounded-full bg-rose-500 animate-pulse" />
                ) : (
                  <span className="w-2.5 h-2.5 rounded-full border-2 border-slate-300 border-t-rose-500 animate-spin" />
                )}
                <span>6. Deposition Prep ({activeRole})</span>
              </span>
            </button>
          </div>
        )}
      </div>
    </header>
  );
};
