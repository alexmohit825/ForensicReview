import React, { useEffect, useState } from 'react';
import { Key, ShieldCheck, ExternalLink, X, CheckCircle2 } from 'lucide-react';
import { getSavedGeminiApiKey, saveGeminiApiKey } from '../services/geminiService';
import {
  isNativeDesktop,
  nativeGetApiKeyStatus,
  nativeSaveApiKey,
} from '../utils/nativeBridge';
import type { ApiKeyStatus } from '../types/medicolegal';

interface ApiKeyModalProps {
  isOpen: boolean;
  onClose: () => void;
  onSaved: () => void;
}

export const ApiKeyModal: React.FC<ApiKeyModalProps> = ({
  isOpen,
  onClose,
  onSaved,
}) => {
  const nativeMode = isNativeDesktop();
  const [keyInput, setKeyInput] = useState<string>(() =>
    nativeMode ? '' : getSavedGeminiApiKey()
  );
  const [nativeStatus, setNativeStatus] = useState<ApiKeyStatus | null>(null);
  const [savedSuccess, setSavedSuccess] = useState<boolean>(false);
  const [errorMsg, setErrorMsg] = useState<string>('');

  useEffect(() => {
    if (isOpen && nativeMode) {
      nativeGetApiKeyStatus()
        .then(setNativeStatus)
        .catch(() => setNativeStatus(null));
    }
  }, [isOpen, nativeMode]);

  if (!isOpen) return null;

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    setErrorMsg('');
    try {
      if (nativeMode) {
        const status = await nativeSaveApiKey(keyInput);
        setNativeStatus(status);
        setKeyInput('');
      } else {
        saveGeminiApiKey(keyInput);
      }
      setSavedSuccess(true);
      setTimeout(() => {
        setSavedSuccess(false);
        onSaved();
        onClose();
      }, 700);
    } catch (err: unknown) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    }
  };

  return (
    <div className="fixed inset-0 z-50 bg-slate-900/50 backdrop-blur-xs flex items-center justify-center p-4">
      <div className="bg-white rounded-2xl border border-slate-200 shadow-xl max-w-md w-full p-6 space-y-5">
        <div className="flex items-center justify-between pb-3 border-b border-slate-100">
          <div className="flex items-center gap-2">
            <div className="w-8 h-8 rounded-lg bg-blue-100 text-blue-600 flex items-center justify-center">
              <Key className="w-4 h-4" />
            </div>
            <h3 className="font-bold text-slate-900 text-sm">
              Google Gemini API Key {nativeMode ? '(Rust Local Vault)' : ''}
            </h3>
          </div>
          <button
            onClick={onClose}
            className="text-slate-400 hover:text-slate-600 p-1 rounded-lg"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <p className="text-xs text-slate-600 leading-relaxed">
          {nativeMode
            ? 'In Native Windows Desktop mode, your Gemini API key stays strictly inside the Rust process (loaded from .env.local or %LOCALAPPDATA%\\ForensicReview\\settings.json) and connects over direct TLS to Google Gemini with zero frontend exposure.'
            : "ForensicReview connects directly to Google Gemini's frontier long-context engine to synthesize clinical records and Washington WPI 30.17 legal causation."}
        </p>

        {nativeMode && nativeStatus?.hasKey && (
          <div className="p-3 rounded-xl bg-emerald-50 border border-emerald-200 text-xs text-emerald-900 flex items-center gap-2">
            <CheckCircle2 className="w-4 h-4 text-emerald-600 shrink-0" />
            <div>
              <span className="font-bold">Active Key Detected:</span>{' '}
              <code className="font-mono">{nativeStatus.maskedPrefix}</code>{' '}
              <span className="text-emerald-700">(source: {nativeStatus.source})</span>
            </div>
          </div>
        )}

        <form onSubmit={handleSave} className="space-y-4">
          <div>
            <label className="text-xs font-bold text-slate-700 uppercase tracking-wider block mb-1.5">
              {nativeMode && nativeStatus?.hasKey
                ? 'Replace Local Gemini API Key (Optional)'
                : 'Enter Gemini API Key (starts with AIza... or AQ...)'}
            </label>
            <input
              type="password"
              value={keyInput}
              onChange={(e) => setKeyInput(e.target.value)}
              placeholder="AIzaSy... or AQ..."
              className="w-full text-xs font-mono px-3.5 py-2.5 rounded-xl border border-slate-300 focus:outline-none focus:ring-2 focus:ring-blue-500"
              required
            />
          </div>

          {errorMsg && (
            <div className="p-2.5 rounded-lg bg-red-50 border border-red-200 text-xs text-red-700">
              {errorMsg}
            </div>
          )}

          <div className="p-3 rounded-xl bg-slate-50 border border-slate-200 text-[11px] text-slate-600 space-y-1">
            <div className="flex items-center gap-1.5 font-bold text-slate-800">
              <ShieldCheck className="w-3.5 h-3.5 text-emerald-600" />
              <span>Direct HIPAA-Grade Machine Isolation:</span>
            </div>
            <p>
              {nativeMode
                ? 'Stored exclusively on your local Windows machine. Zero third-party proxy servers touch your key or patient records.'
                : 'Saved exclusively in localStorage on this browser. Never sent to any intermediary server.'}
            </p>
          </div>

          <div className="flex items-center justify-between pt-2">
            <a
              href="https://aistudio.google.com/app/apikey"
              target="_blank"
              rel="noopener noreferrer"
              className="text-xs text-blue-600 hover:text-blue-800 font-semibold inline-flex items-center gap-1"
            >
              <span>Get a key from Google AI Studio</span>
              <ExternalLink className="w-3 h-3" />
            </a>

            <button
              type="submit"
              className="px-4 py-2 rounded-xl bg-blue-600 hover:bg-blue-700 text-white text-xs font-bold shadow-xs transition-colors"
            >
              {savedSuccess ? 'Saved!' : 'Save Key'}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
};
