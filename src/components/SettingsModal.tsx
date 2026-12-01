import { useEffect, useState } from "react";
import { Download, ExternalLink, RefreshCw, X } from "lucide-react";
import { api, onUpdateProgress } from "../lib/tauri";
import type {
  AppSettings,
  ReleaseCheckResult,
  ThemeMode,
  UpdateProgressEvent,
} from "../types/povo";

interface SettingsModalProps {
  settings: AppSettings;
  onSave: (next: AppSettings) => Promise<void>;
  onClose: () => void;
}

const THEMES: { id: ThemeMode; label: string }[] = [
  { id: "system", label: "システム" },
  { id: "light", label: "ライト" },
  { id: "dark", label: "ダーク" },
  { id: "povo", label: "povo カラー" },
];

const SCALE_PRESETS = [0.8, 0.9, 1.0, 1.1, 1.25, 1.5];

export function SettingsModal({
  settings,
  onSave,
  onClose,
}: SettingsModalProps) {
  const [draft, setDraft] = useState<AppSettings>(settings);
  const [saving, setSaving] = useState(false);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [installingUpdate, setInstallingUpdate] = useState(false);
  const [updateProgress, setUpdateProgress] =
    useState<UpdateProgressEvent | null>(null);
  const [releaseInfo, setReleaseInfo] = useState<ReleaseCheckResult | null>(
    null
  );
  const [updateError, setUpdateError] = useState<string | null>(null);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    void onUpdateProgress((evt) => {
      setUpdateProgress(evt);
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      unlisten?.();
    };
  }, []);

  async function previewScale(nextScale: number) {
    const clamped = Math.round(Math.min(1.5, Math.max(0.7, nextScale)) * 100) / 100;
    setDraft((prev) => ({ ...prev, uiScale: clamped }));
    await api.setUiScale(clamped).catch(() => {});
  }

  async function handleCancel() {
    if (draft.uiScale !== settings.uiScale) {
      await api.setUiScale(settings.uiScale).catch(() => {});
    }
    onClose();
  }

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    setSaving(true);
    try {
      await onSave(draft);
      onClose();
    } finally {
      setSaving(false);
    }
  }

  async function handleCheckUpdates() {
    setCheckingUpdate(true);
    setUpdateError(null);
    try {
      const res = await api.checkGithubUpdates();
      setReleaseInfo(res);
    } catch (err) {
      setUpdateError(String(err));
    } finally {
      setCheckingUpdate(false);
    }
  }

  async function handleInstallUpdate() {
    setInstallingUpdate(true);
    setUpdateError(null);
    setUpdateProgress({
      stage: "checking",
      downloadedBytes: 0,
      totalBytes: null,
      percent: null,
    });
    try {
      await api.downloadAndInstallUpdate();
    } catch (err) {
      setUpdateError(String(err));
      setInstallingUpdate(false);
    }
  }

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4">
      <div
        className="max-h-[90vh] w-full max-w-lg overflow-y-auto rounded-2xl border p-5 shadow-xl"
        style={{
          backgroundColor: "var(--bg-surface)",
          borderColor: "var(--border-strong)",
        }}
      >
        <div className="flex items-center justify-between">
          <h2 className="text-base font-extrabold">アプリ設定</h2>
          <button
            type="button"
            onClick={handleCancel}
            className="rounded-lg p-1 hover:bg-black/5"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <form onSubmit={handleSubmit} className="mt-4 space-y-5 text-xs">
          {/* Theme */}
          <div>
            <div className="mb-2 font-bold">テーマ</div>
            <div className="grid grid-cols-4 gap-2">
              {THEMES.map((t) => (
                <button
                  key={t.id}
                  type="button"
                  onClick={() => setDraft({ ...draft, theme: t.id })}
                  className="rounded-lg border px-2.5 py-2 text-center font-semibold"
                  style={{
                    backgroundColor:
                      draft.theme === t.id
                        ? "var(--accent-bg)"
                        : "var(--bg-canvas)",
                    color:
                      draft.theme === t.id
                        ? "var(--accent-fg)"
                        : "var(--text-primary)",
                    borderColor: "var(--border-strong)",
                  }}
                >
                  {t.label}
                </button>
              ))}
            </div>
          </div>

          {/* Display Scale */}
          <div className="space-y-2.5">
            <div className="flex items-center justify-between">
              <span className="font-bold">画面の倍率（ズーム）</span>
              <span className="font-extrabold tabular-nums">
                {Math.round((draft.uiScale ?? 1.0) * 100)}%
              </span>
            </div>
            <input
              type="range"
              min={70}
              max={150}
              step={5}
              value={Math.round((draft.uiScale ?? 1.0) * 100)}
              onChange={(e) =>
                void previewScale(Number.parseInt(e.target.value, 10) / 100)
              }
              className="w-full accent-current"
            />
            <div className="grid grid-cols-6 gap-1.5">
              {SCALE_PRESETS.map((preset) => {
                const active = Math.abs((draft.uiScale ?? 1.0) - preset) < 0.01;
                return (
                  <button
                    key={preset}
                    type="button"
                    onClick={() => void previewScale(preset)}
                    className="rounded-lg border px-2 py-1 text-center font-semibold tabular-nums"
                    style={{
                      backgroundColor: active
                        ? "var(--accent-bg)"
                        : "var(--bg-canvas)",
                      color: active ? "var(--accent-fg)" : "var(--text-primary)",
                      borderColor: "var(--border-strong)",
                    }}
                  >
                    {Math.round(preset * 100)}%
                  </button>
                );
              })}
            </div>
            <div style={{ color: "var(--text-muted)" }}>
              Ctrl + / Ctrl - / Ctrl 0 でも倍率を変更できます。
            </div>
          </div>

          {/* Windows Behavior */}
          <div className="space-y-2.5">
            <div className="font-bold">Windows 常駐・自動起動</div>
            <label className="flex items-center justify-between gap-3">
              <span>閉じる（×）ボタンでタスクトレイに最小化する</span>
              <input
                type="checkbox"
                checked={draft.minimizeToTray}
                onChange={(e) =>
                  setDraft({ ...draft, minimizeToTray: e.target.checked })
                }
              />
            </label>
            <label className="flex items-center justify-between gap-3">
              <span>Windows サインイン時に自動起動する</span>
              <input
                type="checkbox"
                checked={draft.autostart}
                onChange={(e) =>
                  setDraft({ ...draft, autostart: e.target.checked })
                }
              />
            </label>
          </div>

          {/* Background Refresh */}
          <div className="space-y-2.5">
            <div className="font-bold">バックグラウンド定期更新</div>
            <label className="flex items-center justify-between gap-3">
              <span>定期一括更新を有効にする（請求・履歴は約60分間隔に間引き）</span>
              <input
                type="checkbox"
                checked={draft.autoRefreshEnabled}
                onChange={(e) =>
                  setDraft({ ...draft, autoRefreshEnabled: e.target.checked })
                }
              />
            </label>
            <div className="flex items-center justify-between gap-3">
              <span>更新間隔（分・最短5分）</span>
              <input
                type="number"
                min={5}
                max={1440}
                value={draft.refreshIntervalMinutes}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    refreshIntervalMinutes: Math.max(
                      5,
                      Number.parseInt(e.target.value, 10) || 15
                    ),
                  })
                }
                className="w-24 rounded-lg border px-2.5 py-1 text-right tabular-nums"
                style={{
                  borderColor: "var(--border-strong)",
                  backgroundColor: "var(--bg-canvas)",
                }}
              />
            </div>
          </div>

          {/* Notifications */}
          <div className="space-y-2.5">
            <div className="font-bold">Windows トースト通知</div>
            <label className="flex items-center justify-between gap-3">
              <span>180日ルールの利用停止警告を通知する</span>
              <input
                type="checkbox"
                checked={draft.notifySuspension}
                onChange={(e) =>
                  setDraft({ ...draft, notifySuspension: e.target.checked })
                }
              />
            </label>
            <div className="flex items-center justify-between gap-3">
              <span>何日前から通知するか（1〜180日）</span>
              <input
                type="number"
                min={1}
                max={180}
                value={draft.suspensionAlertDays}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    suspensionAlertDays: Math.min(
                      180,
                      Math.max(1, Number.parseInt(e.target.value, 10) || 14)
                    ),
                  })
                }
                className="w-24 rounded-lg border px-2.5 py-1 text-right tabular-nums"
                style={{
                  borderColor: "var(--border-strong)",
                  backgroundColor: "var(--bg-canvas)",
                }}
              />
            </div>
            <label className="flex items-center justify-between gap-3">
              <span>データ残量低下を通知する</span>
              <input
                type="checkbox"
                checked={draft.notifyLowData}
                onChange={(e) =>
                  setDraft({ ...draft, notifyLowData: e.target.checked })
                }
              />
            </label>
            <div className="flex items-center justify-between gap-3">
              <span>残量低下のしきい値 (MB)</span>
              <input
                type="number"
                min={0}
                max={102400}
                value={draft.lowDataThresholdMb}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    lowDataThresholdMb:
                      Number.parseFloat(e.target.value) || 512,
                  })
                }
                className="w-24 rounded-lg border px-2.5 py-1 text-right tabular-nums"
                style={{
                  borderColor: "var(--border-strong)",
                  backgroundColor: "var(--bg-canvas)",
                }}
              />
            </div>
            <label className="flex items-center justify-between gap-3">
              <span>定期更新エラー時に通知する</span>
              <input
                type="checkbox"
                checked={draft.notifyRefreshError}
                onChange={(e) =>
                  setDraft({ ...draft, notifyRefreshError: e.target.checked })
                }
              />
            </label>
          </div>

          {/* GitHub Releases Check */}
          <div
            className="rounded-xl border p-3.5"
            style={{
              backgroundColor: "var(--bg-surface-muted)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <div className="flex items-center justify-between gap-2">
              <div>
                <div className="font-bold">バージョン・GitHub 更新確認</div>
                <div style={{ color: "var(--text-secondary)" }}>
                  現在: v{releaseInfo?.currentVersion ?? "1.0.2"}
                </div>
              </div>
              <button
                type="button"
                disabled={checkingUpdate || installingUpdate}
                onClick={handleCheckUpdates}
                className="flex items-center gap-1 rounded-lg border px-3 py-1.5 font-semibold"
                style={{
                  borderColor: "var(--border-strong)",
                  backgroundColor: "var(--bg-surface)",
                }}
              >
                <RefreshCw
                  className={`h-3.5 w-3.5 ${checkingUpdate ? "animate-spin" : ""}`}
                />
                更新を確認
              </button>
            </div>
            {releaseInfo ? (
              <div className="mt-2.5 space-y-2">
                <div>
                  {releaseInfo.hasUpdate
                    ? `新しいバージョン v${releaseInfo.latestVersion} が利用可能です。`
                    : releaseInfo.latestVersion
                      ? `最新バージョンです (v${releaseInfo.latestVersion})。`
                      : releaseInfo.notes}
                </div>

                {releaseInfo.hasUpdate && releaseInfo.downloadUrl ? (
                  <div className="space-y-2">
                    <button
                      type="button"
                      disabled={installingUpdate}
                      onClick={handleInstallUpdate}
                      className="flex w-full items-center justify-center gap-1.5 rounded-lg px-3.5 py-2 text-xs font-bold disabled:opacity-60"
                      style={{
                        backgroundColor: "var(--accent-bg)",
                        color: "var(--accent-fg)",
                      }}
                    >
                      <Download className="h-3.5 w-3.5" />
                      {installingUpdate
                        ? "更新を適用中..."
                        : `v${releaseInfo.latestVersion} へ今すぐ更新して再起動`}
                    </button>
                    {updateProgress ? (
                      <div className="space-y-1">
                        <div
                          className="flex justify-between text-[11px] tabular-nums"
                          style={{ color: "var(--text-secondary)" }}
                        >
                          <span>
                            {updateProgress.stage === "checking"
                              ? "リリースを確認中..."
                              : updateProgress.stage === "downloading"
                                ? "ダウンロード中..."
                                : updateProgress.stage === "verifying"
                                  ? "SHA-256 を検証中..."
                                  : "更新を適用して再起動中..."}
                          </span>
                          {updateProgress.percent !== null ? (
                            <span>{updateProgress.percent}%</span>
                          ) : null}
                        </div>
                        <div
                          className="h-1.5 w-full overflow-hidden rounded-full"
                          style={{ backgroundColor: "var(--bg-surface)" }}
                        >
                          <div
                            className="h-full transition-all"
                            style={{
                              width: `${updateProgress.percent ?? 100}%`,
                              backgroundColor: "var(--accent-bg)",
                            }}
                          />
                        </div>
                      </div>
                    ) : null}
                  </div>
                ) : null}

                {releaseInfo.releaseUrl ? (
                  <button
                    type="button"
                    onClick={() => api.openExternalUrl(releaseInfo.releaseUrl!)}
                    className="inline-flex items-center gap-1 font-bold underline"
                  >
                    リリースノートを見る
                    <ExternalLink className="h-3 w-3" />
                  </button>
                ) : null}
              </div>
            ) : null}
            {updateError ? (
              <div className="mt-2" style={{ color: "var(--danger)" }}>
                {updateError}
              </div>
            ) : null}
          </div>

          <div className="flex justify-end gap-2 pt-1">
            <button
              type="button"
              onClick={handleCancel}
              className="rounded-lg border px-4 py-2 font-semibold"
              style={{ borderColor: "var(--border-strong)" }}
            >
              閉じる
            </button>
            <button
              type="submit"
              disabled={saving}
              className="rounded-lg px-4 py-2 font-bold"
              style={{
                backgroundColor: "var(--accent-bg)",
                color: "var(--accent-fg)",
              }}
            >
              {saving ? "保存中..." : "設定を保存"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
