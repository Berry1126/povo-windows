import { useCallback, useEffect, useState } from "react";
import { Download, Plus, Smartphone, X } from "lucide-react";
import { AccountDetail } from "./components/AccountDetail";
import { CompareView } from "./components/CompareView";
import { LoginWizardModal } from "./components/LoginWizardModal";
import { SettingsModal } from "./components/SettingsModal";
import { Sidebar } from "./components/Sidebar";
import {
  api,
  onAccountsUpdated,
  onOfficialWebClosed,
  onSelectAccount,
  onUpdateProgress,
} from "./lib/tauri";
import type {
  AccountSummary,
  AppSettings,
  ReleaseCheckResult,
  ThemeMode,
  UpdateProgressEvent,
} from "./types/povo";

const DEFAULT_SETTINGS: AppSettings = {
  theme: "system",
  uiScale: 1.0,
  minimizeToTray: true,
  autostart: false,
  autoRefreshEnabled: true,
  refreshIntervalMinutes: 15,
  notifySuspension: true,
  suspensionAlertDays: 14,
  notifyLowData: true,
  lowDataThresholdMb: 512,
  notifyRefreshError: false,
};

function applyDocumentTheme(mode: ThemeMode) {
  let effective: "light" | "dark" | "povo" = "light";
  if (mode === "system") {
    effective = window.matchMedia("(prefers-color-scheme: dark)").matches
      ? "dark"
      : "light";
  } else {
    effective = mode;
  }
  document.documentElement.setAttribute("data-theme", effective);
}

export function App() {
  const [accounts, setAccounts] = useState<AccountSummary[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [viewMode, setViewMode] = useState<"detail" | "compare">("detail");
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [refreshingAll, setRefreshingAll] = useState(false);
  const [refreshingIds, setRefreshingIds] = useState<Set<string>>(new Set());
  const [loginTarget, setLoginTarget] = useState<{
    existingAccountId?: string | null;
    email?: string | null;
    phone?: string | null;
  } | null>(null);
  const [showSettings, setShowSettings] = useState(false);
  const [availableUpdate, setAvailableUpdate] =
    useState<ReleaseCheckResult | null>(null);
  const [updateBannerDismissed, setUpdateBannerDismissed] = useState(false);
  const [updatingApp, setUpdatingApp] = useState(false);
  const [updateProgress, setUpdateProgress] =
    useState<UpdateProgressEvent | null>(null);
  const [updateError, setUpdateError] = useState<string | null>(null);

  const loadAll = useCallback(async () => {
    const [accs, cfg] = await Promise.all([
      api.listAccounts(),
      api.getSettings(),
    ]);
    setAccounts(accs);
    setSettings(cfg);
    applyDocumentTheme(cfg.theme);
    setSelectedId((prev) => {
      if (prev && accs.some((a) => a.id === prev)) return prev;
      return accs[0]?.id ?? null;
    });
  }, []);

  useEffect(() => {
    void loadAll();
    const timer = setTimeout(() => {
      void api
        .checkGithubUpdates()
        .then((res) => {
          if (res.hasUpdate && res.downloadUrl) {
            setAvailableUpdate(res);
          }
        })
        .catch(() => {});
    }, 3000);
    return () => clearTimeout(timer);
  }, [loadAll]);

  useEffect(() => {
    applyDocumentTheme(settings.theme);
    if (settings.theme !== "system") return;
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const listener = () => applyDocumentTheme("system");
    mq.addEventListener("change", listener);
    return () => mq.removeEventListener("change", listener);
  }, [settings.theme]);

  useEffect(() => {
    const unlisteners: Array<() => void> = [];
    void onAccountsUpdated(() => {
      void api.listAccounts().then((list) => {
        setAccounts(list);
        setSelectedId((prev) =>
          prev && list.some((a) => a.id === prev) ? prev : list[0]?.id ?? null
        );
      });
    }).then((u) => unlisteners.push(u));

    void onSelectAccount((id) => {
      setViewMode("detail");
      setSelectedId(id);
    }).then((u) => unlisteners.push(u));

    void onOfficialWebClosed(async (evt) => {
      if (evt.completed) {
        await api.refreshAccount(evt.accountId, true).catch(() => {});
        const list = await api.listAccounts();
        setAccounts(list);
      }
    }).then((u) => unlisteners.push(u));

    void onUpdateProgress((evt) => {
      setUpdateProgress(evt);
    }).then((u) => unlisteners.push(u));

    return () => {
      for (const u of unlisteners) u();
    };
  }, []);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (!e.ctrlKey && !e.metaKey) return;
      let next: number | null = null;
      if (e.key === "=" || e.key === "+") {
        next = (settings.uiScale ?? 1.0) + 0.1;
      } else if (e.key === "-") {
        next = (settings.uiScale ?? 1.0) - 0.1;
      } else if (e.key === "0") {
        next = 1.0;
      }
      if (next !== null) {
        e.preventDefault();
        void api.setUiScale(next).then((applied) => {
          setSettings((prev) => ({ ...prev, uiScale: applied }));
        });
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [settings.uiScale]);

  async function handleRefreshAll() {
    setRefreshingAll(true);
    try {
      await api.refreshAllAccounts(false);
      await loadAll();
    } finally {
      setRefreshingAll(false);
    }
  }

  async function handleRefreshOne(accountId: string, forceBills: boolean) {
    setRefreshingIds((prev) => new Set(prev).add(accountId));
    try {
      await api.refreshAccount(accountId, forceBills);
      await loadAll();
    } finally {
      setRefreshingIds((prev) => {
        const next = new Set(prev);
        next.delete(accountId);
        return next;
      });
    }
  }

  async function handleDeleteAccount(accountId: string) {
    await api.deleteAccount(accountId);
    await loadAll();
  }

  async function handleSaveSettings(next: AppSettings) {
    await api.saveSettings(next);
    setSettings(next);
    applyDocumentTheme(next.theme);
  }

  async function handleBannerUpdate() {
    setUpdatingApp(true);
    setUpdateError(null);
    try {
      await api.downloadAndInstallUpdate();
    } catch (err) {
      setUpdateError(String(err));
      setUpdatingApp(false);
    }
  }

  const selectedAccount =
    accounts.find((a) => a.id === selectedId) ?? accounts[0] ?? null;

  return (
    <div className="flex h-screen w-screen overflow-hidden">
      <Sidebar
        accounts={accounts}
        selectedId={selectedAccount?.id ?? null}
        viewMode={viewMode}
        refreshingAll={refreshingAll}
        refreshingIds={refreshingIds}
        theme={settings.theme}
        onSelectAccount={(id) => {
          setViewMode("detail");
          setSelectedId(id);
        }}
        onShowCompare={() => setViewMode("compare")}
        onRefreshAll={handleRefreshAll}
        onAddAccount={() => setLoginTarget({})}
        onOpenSettings={() => setShowSettings(true)}
      />

      <main
        className="flex flex-1 flex-col overflow-hidden"
        style={{ backgroundColor: "var(--bg-canvas)" }}
      >
        {availableUpdate && !updateBannerDismissed ? (
          <div
            className="flex flex-wrap items-center justify-between gap-2 border-b px-5 py-2 text-xs"
            style={{
              backgroundColor: "var(--accent-soft)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <div className="flex items-center gap-2 font-semibold">
              <Download className="h-3.5 w-3.5 shrink-0" />
              <span>
                新しいバージョン v{availableUpdate.latestVersion} が利用可能です
                {updateProgress?.percent !== null &&
                updateProgress?.percent !== undefined
                  ? ` (${updateProgress.percent}%)`
                  : ""}
              </span>
              {updateError ? (
                <span style={{ color: "var(--danger)" }}>— {updateError}</span>
              ) : null}
            </div>
            <div className="flex items-center gap-2">
              <button
                type="button"
                disabled={updatingApp}
                onClick={handleBannerUpdate}
                className="rounded-lg px-3 py-1 text-xs font-bold disabled:opacity-60"
                style={{
                  backgroundColor: "var(--accent-bg)",
                  color: "var(--accent-fg)",
                }}
              >
                {updatingApp ? "更新中..." : "今すぐ更新"}
              </button>
              {!updatingApp ? (
                <button
                  type="button"
                  onClick={() => setUpdateBannerDismissed(true)}
                  title="閉じる"
                  className="rounded p-1 hover:bg-black/10"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              ) : null}
            </div>
          </div>
        ) : null}

        <div className="flex-1 overflow-hidden">
          {viewMode === "compare" ? (
            <CompareView
              accounts={accounts}
              onSelectAccount={(id) => {
                setSelectedId(id);
                setViewMode("detail");
              }}
            />
          ) : selectedAccount ? (
            <AccountDetail
              account={selectedAccount}
              refreshing={refreshingIds.has(selectedAccount.id) || refreshingAll}
              onRefresh={(forceBills) =>
                handleRefreshOne(selectedAccount.id, forceBills)
              }
              onRelogin={() =>
                setLoginTarget({
                  existingAccountId: selectedAccount.id,
                  email: selectedAccount.email,
                  phone: selectedAccount.msisdn,
                })
              }
              onDelete={() => handleDeleteAccount(selectedAccount.id)}
              onUpdated={loadAll}
            />
          ) : (
            <div className="flex h-full flex-col items-center justify-center p-8 text-center">
              <div
                className="flex h-14 w-14 items-center justify-center rounded-2xl"
                style={{
                  backgroundColor: "var(--brand-yellow)",
                  color: "var(--brand-ink)",
                }}
              >
                <Smartphone className="h-7 w-7" />
              </div>
              <h1 className="mt-4 text-xl font-extrabold tracking-tight">
                povo2.0 マルチアカウント管理
              </h1>
              <p
                className="mt-2 max-w-md text-xs leading-relaxed"
                style={{ color: "var(--text-secondary)" }}
              >
                複数の povo2.0 回線のデータ残量、契約中トッピング、請求書PDF、180日ルールの利用停止目安をデスクトップで一括管理できます。認証情報は Windows DPAPI で暗号化してローカルに保存されます。
              </p>
              <button
                type="button"
                onClick={() => setLoginTarget({})}
                className="mt-5 flex items-center gap-1.5 rounded-xl px-5 py-2.5 text-xs font-bold"
                style={{
                  backgroundColor: "var(--accent-bg)",
                  color: "var(--accent-fg)",
                }}
              >
                <Plus className="h-4 w-4" />
                最初の回線を追加する
              </button>
            </div>
          )}
        </div>
      </main>

      {loginTarget ? (
        <LoginWizardModal
          existingAccountId={loginTarget.existingAccountId}
          initialEmail={loginTarget.email}
          initialPhone={loginTarget.phone}
          onClose={() => setLoginTarget(null)}
          onSuccess={async (newId) => {
            await loadAll();
            setViewMode("detail");
            setSelectedId(newId);
          }}
        />
      ) : null}

      {showSettings ? (
        <SettingsModal
          settings={settings}
          onSave={handleSaveSettings}
          onClose={() => setShowSettings(false)}
        />
      ) : null}
    </div>
  );
}
export default App;
