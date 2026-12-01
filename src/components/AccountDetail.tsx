import { useState } from "react";
import { KeyRound, Palette, RefreshCw, Sparkles, Trash2 } from "lucide-react";
import { accountDisplayName, api } from "../lib/tauri";
import type { AccountSummary } from "../types/povo";
import { BillingTab } from "./BillingTab";
import { ContractTab } from "./ContractTab";
import { OverviewTab } from "./OverviewTab";
import { ToppingsTab } from "./ToppingsTab";

export type DetailTab = "overview" | "toppings" | "billing" | "contract";

interface AccountDetailProps {
  account: AccountSummary;
  refreshing: boolean;
  onRefresh: (forceBills: boolean) => Promise<void>;
  onRelogin: () => void;
  onDelete: () => Promise<void>;
  onUpdated: () => Promise<void>;
}

const TABS: { id: DetailTab; label: string }[] = [
  { id: "overview", label: "概要・180日ルール" },
  { id: "toppings", label: "トッピング購入" },
  { id: "billing", label: "請求・PDF" },
  { id: "contract", label: "契約・公式Web" },
];

export function AccountDetail({
  account,
  refreshing,
  onRefresh,
  onRelogin,
  onDelete,
  onUpdated,
}: AccountDetailProps) {
  const [tab, setTab] = useState<DetailTab>("overview");
  const [confirmDelete, setConfirmDelete] = useState(false);

  return (
    <div className="flex h-full flex-col overflow-hidden">
      {/* Top Header */}
      <header
        className="flex flex-wrap items-center justify-between gap-3 border-b px-6 py-4"
        style={{
          backgroundColor: "var(--bg-surface)",
          borderColor: "var(--border-subtle)",
        }}
      >
        <div>
          <div className="flex items-center gap-2.5">
            <h1 className="text-lg font-extrabold tracking-tight">
              {accountDisplayName(account)}
            </h1>
            {account.accountStatus ? (
              <span
                className="rounded-md px-2 py-0.5 text-[11px] font-bold"
                style={{
                  backgroundColor: "var(--bg-surface-muted)",
                  color: "var(--text-secondary)",
                }}
              >
                {account.accountStatus}
              </span>
            ) : null}
          </div>
          <div
            className="mt-0.5 flex flex-wrap items-center gap-3 text-xs tabular-nums"
            style={{ color: "var(--text-secondary)" }}
          >
            {account.msisdn ? <span>{account.msisdn}</span> : null}
            {account.email ? <span>{account.email}</span> : null}
            {account.planName ? <span>{account.planName}</span> : null}
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => void api.openPovoAi(account.id)}
            title="povo AI を WebView で開く"
            className="flex items-center gap-1.5 rounded-lg border px-2.5 py-1.5 text-xs font-semibold transition-colors hover:bg-black/5"
            style={{
              borderColor: "var(--border-strong)",
              backgroundColor: "var(--bg-canvas)",
            }}
          >
            <Sparkles className="h-3.5 w-3.5" />
            povo AI
          </button>
          <button
            type="button"
            onClick={() => void api.openAtelierPovo(account.id)}
            title="アトリエpovo を WebView で開く"
            className="flex items-center gap-1.5 rounded-lg border px-2.5 py-1.5 text-xs font-semibold transition-colors hover:bg-black/5"
            style={{
              borderColor: "var(--border-strong)",
              backgroundColor: "var(--bg-canvas)",
            }}
          >
            <Palette className="h-3.5 w-3.5" />
            アトリエpovo
          </button>

          {account.needsRelogin ? (
            <button
              type="button"
              onClick={onRelogin}
              className="flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-bold"
              style={{
                backgroundColor: "var(--danger)",
                color: "#ffffff",
              }}
            >
              <KeyRound className="h-3.5 w-3.5" />
              再ログイン
            </button>
          ) : null}

          <button
            type="button"
            disabled={refreshing}
            onClick={() => onRefresh(true)}
            className="flex items-center gap-1.5 rounded-lg px-3.5 py-1.5 text-xs font-bold transition-opacity disabled:opacity-60"
            style={{
              backgroundColor: "var(--accent-bg)",
              color: "var(--accent-fg)",
            }}
          >
            <RefreshCw
              className={`h-3.5 w-3.5 ${refreshing ? "animate-spin" : ""}`}
            />
            {refreshing ? "更新中..." : "最新情報に更新"}
          </button>

          {confirmDelete ? (
            <div className="flex items-center gap-1">
              <button
                type="button"
                onClick={async () => {
                  setConfirmDelete(false);
                  await onDelete();
                }}
                className="rounded-lg px-2.5 py-1.5 text-xs font-bold text-white"
                style={{ backgroundColor: "var(--danger)" }}
              >
                削除実行
              </button>
              <button
                type="button"
                onClick={() => setConfirmDelete(false)}
                className="rounded-lg border px-2 py-1.5 text-xs"
                style={{ borderColor: "var(--border-strong)" }}
              >
                戻る
              </button>
            </div>
          ) : (
            <button
              type="button"
              onClick={() => setConfirmDelete(true)}
              title="この回線を削除"
              className="rounded-lg border p-1.5"
              style={{
                borderColor: "var(--border-strong)",
                color: "var(--text-secondary)",
              }}
            >
              <Trash2 className="h-4 w-4" />
            </button>
          )}
        </div>
      </header>

      {/* Error / Relogin notice */}
      {account.lastError || account.needsRelogin ? (
        <div
          className="flex items-center justify-between gap-3 border-b px-6 py-2.5 text-xs"
          style={{
            backgroundColor: "var(--danger-soft)",
            borderColor: "var(--border-subtle)",
            color: "var(--danger)",
          }}
        >
          <span>
            {account.needsRelogin
              ? "セッションの有効期限が切れています。再ログインしてください。"
              : `最終更新エラー: ${account.lastError}`}
          </span>
          <button
            type="button"
            onClick={onRelogin}
            className="shrink-0 rounded-md border px-2.5 py-1 font-bold"
            style={{ borderColor: "var(--danger)" }}
          >
            OTP再ログイン
          </button>
        </div>
      ) : null}

      {/* Tab Bar */}
      <nav
        className="flex gap-1 border-b px-6 pt-2"
        style={{
          backgroundColor: "var(--bg-surface)",
          borderColor: "var(--border-subtle)",
        }}
      >
        {TABS.map((item) => {
          const active = tab === item.id;
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => setTab(item.id)}
              className="border-b-2 px-3.5 py-2 text-xs font-bold transition-colors"
              style={{
                borderColor: active ? "var(--accent-bg)" : "transparent",
                color: active ? "var(--text-primary)" : "var(--text-muted)",
              }}
            >
              {item.label}
            </button>
          );
        })}
      </nav>

      {/* Tab Content */}
      <div className="flex-1 overflow-y-auto p-6">
        {tab === "overview" ? (
          <OverviewTab account={account} onUpdated={onUpdated} />
        ) : tab === "toppings" ? (
          <ToppingsTab account={account} onUpdated={onUpdated} />
        ) : tab === "billing" ? (
          <BillingTab
            account={account}
            refreshing={refreshing}
            onRefreshBills={() => onRefresh(true)}
          />
        ) : (
          <ContractTab account={account} onUpdated={onUpdated} />
        )}
      </div>
    </div>
  );
}
