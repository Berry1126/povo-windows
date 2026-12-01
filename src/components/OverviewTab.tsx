import { useState } from "react";
import { CalendarClock, Database, Layers, Pencil, Trash2 } from "lucide-react";
import { api, formatEpochMs, formatKb } from "../lib/tauri";
import type { AccountSummary } from "../types/povo";

interface OverviewTabProps {
  account: AccountSummary;
  onUpdated: () => Promise<void>;
}

export function OverviewTab({ account, onUpdated }: OverviewTabProps) {
  const [editingRule, setEditingRule] = useState(false);
  const [ruleMode, setRuleMode] = useState<"expiry" | "purchase">("expiry");
  const [expiryInput, setExpiryInput] = useState(
    account.suspensionRule?.expiryDate ?? ""
  );
  const [purchaseInput, setPurchaseInput] = useState("");
  const [durationInput, setDurationInput] = useState("30");
  const [ruleError, setRuleError] = useState<string | null>(null);
  const [savingRule, setSavingRule] = useState(false);

  const usage = account.usage;
  const forecast = account.suspensionForecast;

  async function handleSaveRule(e: React.FormEvent) {
    e.preventDefault();
    setRuleError(null);
    setSavingRule(true);
    try {
      if (ruleMode === "expiry") {
        await api.setSuspensionRule({
          accountId: account.id,
          expiryDate: expiryInput,
        });
      } else {
        const days = Number.parseInt(durationInput, 10);
        await api.setSuspensionRule({
          accountId: account.id,
          purchaseDate: purchaseInput,
          durationDays: Number.isFinite(days) ? days : 0,
        });
      }
      setEditingRule(false);
      await onUpdated();
    } catch (err) {
      setRuleError(String(err));
    } finally {
      setSavingRule(false);
    }
  }

  async function handleClearRule() {
    setSavingRule(true);
    try {
      await api.clearSuspensionRule(account.id);
      setEditingRule(false);
      await onUpdated();
    } finally {
      setSavingRule(false);
    }
  }

  return (
    <div className="space-y-5">
      {/* Summary Strip */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
        <div
          className="rounded-xl border p-4 lg:col-span-2"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <div className="flex items-center justify-between">
            <span
              className="flex items-center gap-1.5 text-xs font-semibold"
              style={{ color: "var(--text-secondary)" }}
            >
              <Database className="h-3.5 w-3.5" />
              データ残量合計
            </span>
            <span
              className="text-xs tabular-nums"
              style={{ color: "var(--text-muted)" }}
            >
              更新: {formatEpochMs(account.lastRefreshedAt)}
            </span>
          </div>

          <div className="mt-2 flex items-baseline gap-3">
            <div className="text-3xl font-extrabold tracking-tight tabular-nums">
              {usage ? formatKb(usage.totalLeftKb) : "未取得"}
            </div>
            {usage ? (
              <div
                className="text-xs tabular-nums"
                style={{ color: "var(--text-secondary)" }}
              >
                使用済み: {formatKb(usage.totalUsedKb)}
              </div>
            ) : null}
          </div>

          {usage?.promotionLine1 || usage?.promotionLine2 ? (
            <div
              className="mt-2 rounded-lg px-3 py-1.5 text-xs"
              style={{
                backgroundColor: "var(--bg-surface-muted)",
                color: "var(--text-secondary)",
              }}
            >
              {[usage.promotionLine1, usage.promotionLine2]
                .filter(Boolean)
                .join(" / ")}
            </div>
          ) : null}

          {/* 5-bucket breakdown */}
          {usage && usage.buckets.length > 0 ? (
            <div className="mt-4 space-y-2.5">
              {usage.buckets.map((b) => {
                const total = b.planKb ?? b.leftKb + b.usedKb;
                const pct =
                  total > 0 ? Math.min(100, (b.leftKb / total) * 100) : 0;
                return (
                  <div key={b.kind} className="space-y-1">
                    <div className="flex items-center justify-between text-xs">
                      <span className="font-semibold">
                        {b.label}
                        {b.section ? (
                          <span
                            className="ml-1.5 font-normal"
                            style={{ color: "var(--text-muted)" }}
                          >
                            ({b.section})
                          </span>
                        ) : null}
                      </span>
                      <span className="tabular-nums font-medium">
                        残り {formatKb(b.leftKb)}
                        <span
                          className="ml-2 text-[11px]"
                          style={{ color: "var(--text-muted)" }}
                        >
                          / 使用 {formatKb(b.usedKb)}
                          {b.planKb ? ` (上限 ${formatKb(b.planKb)})` : ""}
                        </span>
                      </span>
                    </div>
                    <div
                      className="h-2 w-full overflow-hidden rounded-full"
                      style={{ backgroundColor: "var(--bg-surface-muted)" }}
                    >
                      <div
                        className="h-full rounded-full transition-all"
                        style={{
                          width: `${pct}%`,
                          backgroundColor: "var(--accent-bg)",
                        }}
                      />
                    </div>
                  </div>
                );
              })}
            </div>
          ) : null}
        </div>

        {/* 180-day suspension card */}
        <div
          className="flex flex-col justify-between rounded-xl border p-4"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <div>
            <div className="flex items-center justify-between">
              <span
                className="flex items-center gap-1.5 text-xs font-semibold"
                style={{ color: "var(--text-secondary)" }}
              >
                <CalendarClock className="h-3.5 w-3.5" />
                180日ルール目安
              </span>
              <button
                type="button"
                onClick={() => {
                  setExpiryInput(account.suspensionRule?.expiryDate ?? "");
                  setRuleError(null);
                  setEditingRule((v) => !v);
                }}
                className="flex items-center gap-1 rounded-md px-2 py-1 text-xs font-medium hover:bg-black/5"
                style={{ color: "var(--text-secondary)" }}
              >
                <Pencil className="h-3 w-3" />
                設定
              </button>
            </div>

            {forecast ? (
              <div className="mt-3">
                <div
                  className="text-2xl font-extrabold tabular-nums"
                  style={{
                    color:
                      forecast.daysLeft <= 14
                        ? "var(--danger)"
                        : "var(--text-primary)",
                  }}
                >
                  {forecast.overdue
                    ? `予定日を ${Math.abs(forecast.daysLeft)}日 超過`
                    : `残り ${forecast.daysLeft}日`}
                </div>
                <dl
                  className="mt-3 space-y-1 text-xs tabular-nums"
                  style={{ color: "var(--text-secondary)" }}
                >
                  <div className="flex justify-between">
                    <dt>最終期限（基準）</dt>
                    <dd className="font-semibold">{forecast.expiryDate}</dd>
                  </div>
                  <div className="flex justify-between">
                    <dt>利用停止予定日</dt>
                    <dd className="font-semibold">{forecast.suspendsOn}</dd>
                  </div>
                  <div className="flex justify-between">
                    <dt>契約解除目安</dt>
                    <dd>{forecast.terminatesOn}</dd>
                  </div>
                </dl>
              </div>
            ) : (
              <div
                className="mt-3 text-xs leading-relaxed"
                style={{ color: "var(--text-secondary)" }}
              >
                未設定です。最後に有効期限が切れる有料トッピングの期限日（または購入日＋日数）を登録してください。
              </div>
            )}
          </div>

          <div
            className="mt-3 border-t pt-2.5 text-[11px] leading-relaxed"
            style={{
              borderColor: "var(--border-subtle)",
              color: "var(--text-muted)",
            }}
          >
            ※ 期間内の従量通話料＋SMS送信料が税込660円超の場合は対象外（本アプリでは自動判定しません）。
          </div>
        </div>
      </div>

      {/* Inline 180-day editor */}
      {editingRule ? (
        <form
          onSubmit={handleSaveRule}
          className="rounded-xl border p-4"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--border-strong)",
          }}
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h3 className="text-sm font-bold">180日ルール起算日の登録</h3>
            <div className="flex gap-1.5 text-xs">
              <button
                type="button"
                onClick={() => setRuleMode("expiry")}
                className="rounded-md px-2.5 py-1 font-medium"
                style={{
                  backgroundColor:
                    ruleMode === "expiry"
                      ? "var(--accent-bg)"
                      : "var(--bg-surface-muted)",
                  color:
                    ruleMode === "expiry"
                      ? "var(--accent-fg)"
                      : "var(--text-secondary)",
                }}
              >
                有効期限日で指定
              </button>
              <button
                type="button"
                onClick={() => setRuleMode("purchase")}
                className="rounded-md px-2.5 py-1 font-medium"
                style={{
                  backgroundColor:
                    ruleMode === "purchase"
                      ? "var(--accent-bg)"
                      : "var(--bg-surface-muted)",
                  color:
                    ruleMode === "purchase"
                      ? "var(--accent-fg)"
                      : "var(--text-secondary)",
                }}
              >
                購入日＋日数で計算
              </button>
            </div>
          </div>

          {ruleMode === "expiry" ? (
            <div className="mt-3 flex flex-wrap items-end gap-3">
              <div>
                <label className="mb-1 block text-xs font-medium">
                  最終トッピング有効期限 (YYYY-MM-DD)
                </label>
                <input
                  type="date"
                  required
                  value={expiryInput}
                  onChange={(e) => setExpiryInput(e.target.value)}
                  className="rounded-lg border px-3 py-1.5 text-sm"
                  style={{
                    borderColor: "var(--border-strong)",
                    backgroundColor: "var(--bg-canvas)",
                  }}
                />
              </div>
              <button
                type="submit"
                disabled={savingRule}
                className="rounded-lg px-4 py-1.5 text-xs font-bold"
                style={{
                  backgroundColor: "var(--accent-bg)",
                  color: "var(--accent-fg)",
                }}
              >
                保存
              </button>
              {account.suspensionRule ? (
                <button
                  type="button"
                  onClick={handleClearRule}
                  disabled={savingRule}
                  className="flex items-center gap-1 rounded-lg border px-3 py-1.5 text-xs font-semibold"
                  style={{
                    borderColor: "var(--danger)",
                    color: "var(--danger)",
                  }}
                >
                  <Trash2 className="h-3.5 w-3.5" />
                  解除
                </button>
              ) : null}
            </div>
          ) : (
            <div className="mt-3 flex flex-wrap items-end gap-3">
              <div>
                <label className="mb-1 block text-xs font-medium">購入日</label>
                <input
                  type="date"
                  required
                  value={purchaseInput}
                  onChange={(e) => setPurchaseInput(e.target.value)}
                  className="rounded-lg border px-3 py-1.5 text-sm"
                  style={{
                    borderColor: "var(--border-strong)",
                    backgroundColor: "var(--bg-canvas)",
                  }}
                />
              </div>
              <div>
                <label className="mb-1 block text-xs font-medium">
                  有効日数
                </label>
                <input
                  type="number"
                  min={1}
                  max={730}
                  required
                  value={durationInput}
                  onChange={(e) => setDurationInput(e.target.value)}
                  className="w-24 rounded-lg border px-3 py-1.5 text-sm tabular-nums"
                  style={{
                    borderColor: "var(--border-strong)",
                    backgroundColor: "var(--bg-canvas)",
                  }}
                />
              </div>
              <button
                type="submit"
                disabled={savingRule}
                className="rounded-lg px-4 py-1.5 text-xs font-bold"
                style={{
                  backgroundColor: "var(--accent-bg)",
                  color: "var(--accent-fg)",
                }}
              >
                計算して保存
              </button>
            </div>
          )}

          {ruleError ? (
            <div
              className="mt-2 text-xs font-medium"
              style={{ color: "var(--danger)" }}
            >
              {ruleError}
            </div>
          ) : null}
        </form>
      ) : null}

      {/* Active Toppings */}
      <div
        className="rounded-xl border p-4"
        style={{
          backgroundColor: "var(--bg-surface)",
          borderColor: "var(--border-subtle)",
        }}
      >
        <div className="flex items-center gap-1.5 text-xs font-semibold" style={{ color: "var(--text-secondary)" }}>
          <Layers className="h-3.5 w-3.5" />
          契約中のトッピング ({account.activeToppings.length})
        </div>

        {account.activeToppings.length === 0 ? (
          <div
            className="mt-3 text-xs"
            style={{ color: "var(--text-muted)" }}
          >
            現在利用中のトッピングはありません。
          </div>
        ) : (
          <div className="mt-3 divide-y" style={{ borderColor: "var(--border-subtle)" }}>
            {account.activeToppings.map((t, idx) => (
              <div
                key={`${t.name}-${idx}`}
                className="flex flex-wrap items-center justify-between gap-2 py-2.5 first:pt-0 last:pb-0"
                style={{ borderColor: "var(--border-subtle)" }}
              >
                <div>
                  {t.section ? (
                    <span
                      className="mr-2 rounded px-1.5 py-0.5 text-[10px] font-semibold"
                      style={{
                        backgroundColor: "var(--bg-surface-muted)",
                        color: "var(--text-secondary)",
                      }}
                    >
                      {t.section}
                    </span>
                  ) : null}
                  <span className="text-sm font-semibold">{t.name}</span>
                </div>
                <div className="text-right text-xs tabular-nums">
                  {t.remaining ? (
                    <div className="font-bold">{t.remaining}</div>
                  ) : null}
                  {t.expiryDate ? (
                    <div style={{ color: "var(--text-secondary)" }}>
                      {t.expiryDate}
                      {t.expiryRemaining ? ` (${t.expiryRemaining})` : ""}
                    </div>
                  ) : null}
                </div>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Purchase History */}
      <div
        className="rounded-xl border p-4"
        style={{
          backgroundColor: "var(--bg-surface)",
          borderColor: "var(--border-subtle)",
        }}
      >
        <div className="text-xs font-semibold" style={{ color: "var(--text-secondary)" }}>
          最近の購入履歴 ({account.purchases.length})
        </div>
        {account.purchases.length === 0 ? (
          <div className="mt-3 text-xs" style={{ color: "var(--text-muted)" }}>
            購入履歴はありません。
          </div>
        ) : (
          <div className="mt-3 overflow-x-auto">
            <table className="w-full text-left text-xs">
              <thead>
                <tr style={{ color: "var(--text-muted)" }}>
                  <th className="pb-2 font-medium">購入日</th>
                  <th className="pb-2 font-medium">商品名</th>
                  <th className="pb-2 font-medium">金額</th>
                  <th className="pb-2 font-medium">状態</th>
                </tr>
              </thead>
              <tbody className="divide-y" style={{ borderColor: "var(--border-subtle)" }}>
                {account.purchases.slice(0, 15).map((p, idx) => (
                  <tr
                    key={`${p.orderId ?? "ord"}-${idx}`}
                    style={{ borderColor: "var(--border-subtle)" }}
                  >
                    <td className="py-2 pr-3 tabular-nums">
                      {p.purchaseDate ?? "—"}
                    </td>
                    <td className="py-2 pr-3 font-medium">
                      {p.products.map((pr) => pr.name).filter(Boolean).join(" / ") ||
                        "—"}
                    </td>
                    <td className="py-2 pr-3 tabular-nums">
                      {p.products.map((pr) => pr.price).filter(Boolean).join(" / ") ||
                        "—"}
                    </td>
                    <td className="py-2">
                      <span
                        className="rounded px-1.5 py-0.5 text-[11px] font-semibold"
                        style={{
                          backgroundColor: p.succeeded
                            ? "var(--success-soft)"
                            : "var(--bg-surface-muted)",
                          color: p.succeeded
                            ? "var(--success)"
                            : "var(--text-secondary)",
                        }}
                      >
                        {p.status ?? p.orderStatus ?? "—"}
                      </span>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </div>
  );
}
