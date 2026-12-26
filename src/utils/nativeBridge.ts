import type {
  ApiKeyStatus,
  CachedSessionSummary,
  DeliverableReadyEvent,
  ExpertRole,
  IngestionProgressEvent,
  MedicolegalCaseAnalysis,
  ScanPathsResult,
} from '../types/medicolegal';

interface TauriInternals {
  invoke: <T = unknown>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
}

declare global {
  interface Window {
    __TAURI_INTERNALS__?: TauriInternals;
  }
}

export function isNativeDesktop(): boolean {
  return typeof window !== 'undefined' && typeof window.__TAURI_INTERNALS__?.invoke === 'function';
}

async function tauriInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!window.__TAURI_INTERNALS__?.invoke) {
    throw new Error('ForensicReview Native Desktop runtime is not active');
  }
  return window.__TAURI_INTERNALS__.invoke<T>(cmd, args);
}

export async function listenNativeEvent<T>(
  eventName: string,
  handler: (payload: T) => void
): Promise<() => void> {
  if (!isNativeDesktop()) {
    return () => {};
  }
  const { listen } = await import('@tauri-apps/api/event');
  const unlisten = await listen<T>(eventName, (event) => {
    handler(event.payload);
  });
  return unlisten;
}

export async function nativeGetLaunchPaths(): Promise<string[]> {
  if (!isNativeDesktop()) return [];
  return tauriInvoke<string[]>('get_launch_paths');
}

export async function nativePickFolder(): Promise<string | null> {
  return tauriInvoke<string | null>('pick_clinical_folder');
}

export async function nativePickFiles(): Promise<string[]> {
  return tauriInvoke<string[]>('pick_clinical_files');
}

export async function nativeScanPaths(paths: string[]): Promise<ScanPathsResult> {
  return tauriInvoke<ScanPathsResult>('scan_native_paths', { paths });
}

export async function nativeGetApiKeyStatus(): Promise<ApiKeyStatus> {
  return tauriInvoke<ApiKeyStatus>('get_api_key_status');
}

export async function nativeSaveApiKey(key: string): Promise<ApiKeyStatus> {
  return tauriInvoke<ApiKeyStatus>('save_native_api_key', { key });
}

export async function nativeGetCachedSessionStatus(): Promise<CachedSessionSummary> {
  return tauriInvoke<CachedSessionSummary>('get_cached_session_status');
}

export async function nativeClearCachedSession(): Promise<void> {
  return tauriInvoke<void>('clear_cached_session');
}

export async function nativeAnalyzeCase(
  paths: string[],
  pastedText: string,
  expertRole: ExpertRole,
  forceReextract = false
): Promise<MedicolegalCaseAnalysis> {
  return tauriInvoke<MedicolegalCaseAnalysis>('analyze_native_case', {
    paths,
    pastedText,
    expertRole,
    forceReextract,
  });
}

export async function nativePivotExpertStance(
  newRole: ExpertRole,
  existingCase: MedicolegalCaseAnalysis
): Promise<MedicolegalCaseAnalysis> {
  return tauriInvoke<MedicolegalCaseAnalysis>('pivot_expert_stance', {
    newRole,
    existingCase,
  });
}

export async function nativeAskDepositionQuestion(
  question: string,
  expertRole: ExpertRole,
  caseAnalysis: MedicolegalCaseAnalysis
): Promise<{
  answer: string;
  opposingCounselTrap: string;
  keyEvidentiaryPoints: string[];
  recommendedCitations: string[];
}> {
  return tauriInvoke('ask_native_deposition_question', {
    question,
    expertRole,
    caseAnalysis,
  });
}

export async function nativeSaveBinaryExport(
  defaultFilename: string,
  filterName: string,
  extensions: string[],
  bytes: Uint8Array
): Promise<string | null> {
  return tauriInvoke<string | null>('save_binary_export', {
    defaultFilename,
    filterName,
    extensions,
    bytes: Array.from(bytes),
  });
}

export async function nativeExportWordReport(
  caseAnalysis: MedicolegalCaseAnalysis
): Promise<string | null> {
  return tauriInvoke<string | null>('export_word_report', {
    caseAnalysis,
  });
}

export function onIngestionProgress(
  handler: (event: IngestionProgressEvent) => void
): Promise<() => void> {
  return listenNativeEvent<IngestionProgressEvent>('forensic://ingestion-progress', handler);
}

export function onDeliverableReady(
  handler: (event: DeliverableReadyEvent) => void
): Promise<() => void> {
  return listenNativeEvent<DeliverableReadyEvent>('forensic://deliverable-ready', handler);
}

export function onNativeDrop(handler: (paths: string[]) => void): Promise<() => void> {
  return listenNativeEvent<string[]>('forensic://native-drop', handler);
}

export function onNativeDragOver(handler: (isOver: boolean) => void): Promise<() => void> {
  return listenNativeEvent<boolean>('forensic://native-drag-over', handler);
}

export function onLaunchPaths(handler: (paths: string[]) => void): Promise<() => void> {
  return listenNativeEvent<string[]>('forensic://launch-paths', handler);
}
