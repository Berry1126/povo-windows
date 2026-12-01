import {
  AlertTriangle,
  Columns3,
  Plus,
  RefreshCw,
  Settings,
  Smartphone,
} from "lucide-react";
import { accountDisplayName, formatKb } from "../lib/tauri";
import type { AccountSummary, ThemeMode } from "../types/povo";

interface SidebarProps {
  accounts: AccountSummary[];
  selectedId: string | null;
  viewMode: "detail" | "compare";
  refreshingAll: boolean;
  refreshingIds: Set<string>;
  theme: ThemeMode;
  onSelectAccount: (id: string) => void;
  onShowCompare: () => void;
  onRefreshAll: () => void;
  onAddAccount: () => void;
  onOpenSettings: () => void;
}

export function Sidebar({
  accounts,
  selectedId,
  viewMode,
  refreshingAll,
  refreshingIds,
  theme,
  onSelectAccount,
  onShowCompare,
  onRefreshAll,
  onAddAccount,
  onOpenSettings,
}: SidebarProps) {
  const isPovoTheme = theme === "povo";

  return (
    <aside
      className="flex h-full w-[280px] shrink-0 flex-col border-r"
      style={{
        backgroundColor: "var(--bg-sidebar)",
        borderColor: "var(--border-subtle)",
      }}
    >
      {/* Header */}
      <div
        className="flex items-center justify-between border-b px-4 py-3.5"
        style={{ borderColor: "var(--border-subtle)" }}
      >
        <div className="flex items-center gap-2.5">
          <div
            className="flex h-8 w-8 items-center justify-center rounded-lg font-extrabold tracking-tight"
            style={{
              backgroundColor: isPovoTheme ? "#1b1a26" : "var(--brand-yellow)",
              color: isPovoTheme ? "#ffe34b" : "var(--brand-ink)",
            }}
          >
            p
          </div>
          <div>
            <div className="text-sm font-bold leading-tight">povo マネージャー</div>
            <div
              className="text-[11px]"
              style={{ color: "var(--text-secondary)" }}
            >
              {accounts.length} 回線登録済み
            </div>
          </div>
        </div>
        <button
          type="button"
          onClick={onOpenSettings}
          title="設定"
          className="rounded-lg p-1.5 transition-colors hover:bg-black/10"
          style={{ color: "var(--text-secondary)" }}
        >
          <Settings className="h-4 w-4" />
        </button>
      </div>

      {/* Primary Toolbar */}
      <div
        className="grid grid-cols-2 gap-2 border-b p-3"
        style={{ borderColor: "var(--border-subtle)" }}
      >
        <button
          type="button"
          onClick={onAddAccount}
          className="flex items-center justify-center gap-1.5 rounded-lg px-2.5 py-2 text-xs font-semibold transition-opacity hover:opacity-90"
          style={{
            backgroundColor: "var(--accent-bg)",
            color: "var(--accent-fg)",
          }}
        >
          <Plus className="h-3.5 w-3.5" />
          回線を追加
        </button>
        <button
          type="button"
          onClick={onRefreshAll}
          disabled={refreshingAll || accounts.length === 0}
          className="flex items-center justify-center gap-1.5 rounded-lg border px-2.5 py-2 text-xs font-semibold transition-colors disabled:opacity-50"
          style={{
            borderColor: "var(--border-strong)",
            backgroundColor: "var(--bg-surface)",
            color: "var(--text-primary)",
          }}
        >
          <RefreshCw
            className={`h-3.5 w-3.5 ${refreshingAll ? "animate-spin" : ""}`}
          />
          {refreshingAll ? "更新中" : "すべて更新"}
        </button>
      </div>

      {/* Compare Switch */}
      <div className="px-3 pt-2.5">
        <button
          type="button"
          onClick={onShowCompare}
          className="flex w-full items-center justify-between rounded-lg px-3 py-2 text-xs font-semibold transition-colors"
          style={{
            backgroundColor:
              viewMode === "compare" ? "var(--accent-bg)" : "transparent",
            color:
              viewMode === "compare"
                ? "var(--accent-fg)"
                : "var(--text-secondary)",
          }}
        >
          <span className="flex items-center gap-2">
            <Columns3 className="h-3.5 w-3.5" />
            全回線比較ビュー
          </span>
          <span className="tabular-nums text-[11px] opacity-80">
            {accounts.length}
          </span>
        </button>
      </div>

      {/* Account List */}
      <div className="flex-1 space-y-1.5 overflow-y-auto p-3">
        {accounts.length === 0 ? (
          <div
            className="rounded-xl border border-dashed p-4 text-center text-xs"
            style={{
              borderColor: "var(--border-strong)",
              color: "var(--text-secondary)",
            }}
          >
            「回線を追加」から povo2.0 アカウントを登録してください。
          </div>
        ) : (
          accounts.map((acc) => {
            const isSelected = viewMode === "detail" && selectedId === acc.id;
            const isRefreshing = refreshingIds.has(acc.id);
            const leftText = acc.usage
              ? formatKb(acc.usage.totalLeftKb)
              : "未取得";
            const sus = acc.suspensionForecast;
            const isUrgentSus = sus ? sus.daysLeft <= 14 : false;

            return (
              <button
                key={acc.id}
                type="button"
                onClick={() => onSelectAccount(acc.id)}
                className="w-full rounded-xl border p-3 text-left transition-all"
                style={{
                  backgroundColor: isSelected
                    ? isPovoTheme
                      ? "#1b1a26"
                      : "var(--bg-surface)"
                    : isPovoTheme
                      ? "rgba(255,255,255,0.72)"
                      : "var(--bg-surface)",
                  color:
                    isSelected && isPovoTheme
                      ? "#ffe34b"
                      : "var(--text-primary)",
                  borderColor: isSelected
                    ? isPovoTheme
                      ? "#1b1a26"
                      : "var(--accent-bg)"
                    : "var(--border-subtle)",
                  boxShadow: isSelected
                    ? "0 1px 3px rgba(0,0,0,0.08)"
                    : "none",
                }}
              >
                <div className="flex items-start justify-between gap-2">
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-1.5">
                      <Smartphone className="h-3.5 w-3.5 shrink-0 opacity-70" />
                      <span className="truncate text-xs font-bold">
                        {accountDisplayName(acc)}
                      </span>
                    </div>
                    {acc.msisdn && acc.nickname ? (
                      <div className="mt-0.5 truncate pl-5 text-[11px] opacity-70 tabular-nums">
                        {acc.msisdn}
                      </div>
                    ) : null}
                  </div>
                  {isRefreshing ? (
                    <RefreshCw className="h-3.5 w-3.5 shrink-0 animate-spin opacity-80" />
                  ) : acc.needsRelogin || acc.lastError ? (
                    <AlertTriangle
                      className="h-3.5 w-3.5 shrink-0"
                      style={{ color: "var(--danger)" }}
                    />
                  ) : null}
                </div>

                <div className="mt-2.5 flex items-baseline justify-between gap-2">
                  <span className="text-base font-extrabold tracking-tight tabular-nums">
                    {leftText}
                  </span>
                  {sus ? (
                    <span
                      className="rounded-md px-1.5 py-0.5 text-[10px] font-bold tabular-nums"
                      style={{
                        backgroundColor: isUrgentSus
                          ? "var(--danger-soft)"
                          : isSelected && isPovoTheme
                            ? "rgba(255,227,75,0.18)"
                            : "var(--bg-surface-muted)",
                        color: isUrgentSus
                          ? "var(--danger)"
                          : isSelected && isPovoTheme
                            ? "#ffe34b"
                            : "var(--text-secondary)",
                      }}
                    >
                      {sus.overdue
                        ? `超過 ${Math.abs(sus.daysLeft)}日`
                        : `停止まで ${sus.daysLeft}日`}
                    </span>
                  ) : (
                    <span className="text-[10px] opacity-60">180日未設定</span>
                  )}
                </div>
              </button>
            );
          })
        )}
      </div>
    </aside>
  );
}
