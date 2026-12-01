import { useMemo, useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { ArrowUpDown, Download } from "lucide-react";
import { accountDisplayName, api, formatEpochMs, formatKb } from "../lib/tauri";
import type { AccountSummary } from "../types/povo";

interface CompareViewProps {
  accounts: AccountSummary[];
  onSelectAccount: (id: string) => void;
}

type SortKey = "name" | "leftKb" | "daysLeft" | "toppings";

export function CompareView({ accounts, onSelectAccount }: CompareViewProps) {
  const [sortKey, setSortKey] = useState<SortKey>("daysLeft");
  const [sortAsc, setSortAsc] = useState(true);
  const [exportMessage, setExportMessage] = useState<string | null>(null);
  const [exportError, setExportError] = useState<string | null>(null);

  const sorted = useMemo(() => {
    const copy = [...accounts];
    copy.sort((a, b) => {
      let cmp = 0;
      if (sortKey === "name") {
        cmp = accountDisplayName(a).localeCompare(accountDisplayName(b), "ja");
      } else if (sortKey === "leftKb") {
        cmp =
          (a.usage?.totalLeftKb ?? -1) - (b.usage?.totalLeftKb ?? -1);
      } else if (sortKey === "daysLeft") {
        cmp =
          (a.suspensionForecast?.daysLeft ?? 99999) -
          (b.suspensionForecast?.daysLeft ?? 99999);
      } else {
        cmp = a.activeToppings.length - b.activeToppings.length;
      }
      return sortAsc ? cmp : -cmp;
    });
    return copy;
  }, [accounts, sortKey, sortAsc]);

  function toggleSort(key: SortKey) {
    if (sortKey === key) {
      setSortAsc((v) => !v);
    } else {
      setSortKey(key);
      setSortAsc(true);
    }
  }

  async function handleExport(format: "csv" | "json") {
    setExportError(null);
    setExportMessage(null);
    try {
      const dest = await save({
        defaultPath: `povo-accounts.${format}`,
        filters: [
          {
            name: format.toUpperCase(),
            extensions: [format],
          },
        ],
      });
      if (!dest) return;
      const savedPath = await api.exportAccountsFile(format, dest);
      setExportMessage(
        `${format.toUpperCase()} を書き出しました: ${savedPath}（認証トークン等の秘密情報は除外されています）`
      );
    } catch (err) {
      setExportError(String(err));
    }
  }

  const totalLeftAllKb = useMemo(
    () =>
      accounts.reduce(
        (acc, item) => acc + (item.usage?.totalLeftKb ?? 0),
        0
      ),
    [accounts]
  );

  return (
    <div className="flex h-full flex-col overflow-hidden">
      <header
        className="flex flex-wrap items-center justify-between gap-3 border-b px-6 py-4"
        style={{
          backgroundColor: "var(--bg-surface)",
          borderColor: "var(--border-subtle)",
        }}
      >
        <div>
          <h1 className="text-lg font-extrabold tracking-tight">
            全回線比較・エクスポート
          </h1>
          <div
            className="mt-0.5 text-xs tabular-nums"
            style={{ color: "var(--text-secondary)" }}
          >
            登録 {accounts.length} 回線 / 合計残量 {formatKb(totalLeftAllKb)}
          </div>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            disabled={accounts.length === 0}
            onClick={() => handleExport("csv")}
            className="flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-semibold disabled:opacity-50"
            style={{
              borderColor: "var(--border-strong)",
              backgroundColor: "var(--bg-surface)",
            }}
          >
            <Download className="h-3.5 w-3.5" />
            CSV 出力
          </button>
          <button
            type="button"
            disabled={accounts.length === 0}
            onClick={() => handleExport("json")}
            className="flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-bold disabled:opacity-50"
            style={{
              backgroundColor: "var(--accent-bg)",
              color: "var(--accent-fg)",
            }}
          >
            <Download className="h-3.5 w-3.5" />
            JSON 出力
          </button>
        </div>
      </header>

      <div className="flex-1 overflow-y-auto p-6">
        {exportMessage ? (
          <div
            className="mb-4 rounded-xl border px-4 py-2.5 text-xs font-medium"
            style={{
              backgroundColor: "var(--success-soft)",
              color: "var(--success)",
              borderColor: "var(--border-subtle)",
            }}
          >
            {exportMessage}
          </div>
        ) : null}
        {exportError ? (
          <div
            className="mb-4 rounded-xl border px-4 py-2.5 text-xs font-medium"
            style={{
              backgroundColor: "var(--danger-soft)",
              color: "var(--danger)",
              borderColor: "var(--border-subtle)",
            }}
          >
            {exportError}
          </div>
        ) : null}

        <div
          className="overflow-x-auto rounded-xl border"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <table className="w-full text-left text-xs">
            <thead>
              <tr
                className="border-b"
                style={{
                  borderColor: "var(--border-subtle)",
                  backgroundColor: "var(--bg-surface-muted)",
                  color: "var(--text-secondary)",
                }}
              >
                <th className="px-4 py-2.5">
                  <button
                    type="button"
                    onClick={() => toggleSort("name")}
                    className="inline-flex items-center gap-1 font-bold"
                  >
                    回線名
                    <ArrowUpDown className="h-3 w-3" />
                  </button>
                </th>
                <th className="px-4 py-2.5 font-bold">電話番号</th>
                <th className="px-4 py-2.5">
                  <button
                    type="button"
                    onClick={() => toggleSort("leftKb")}
                    className="inline-flex items-center gap-1 font-bold"
                  >
                    データ残量
                    <ArrowUpDown className="h-3 w-3" />
                  </button>
                </th>
                <th className="px-4 py-2.5">
                  <button
                    type="button"
                    onClick={() => toggleSort("toppings")}
                    className="inline-flex items-center gap-1 font-bold"
                  >
                    利用中トッピング
                    <ArrowUpDown className="h-3 w-3" />
                  </button>
                </th>
                <th className="px-4 py-2.5">
                  <button
                    type="button"
                    onClick={() => toggleSort("daysLeft")}
                    className="inline-flex items-center gap-1 font-bold"
                  >
                    180日ルール残日数
                    <ArrowUpDown className="h-3 w-3" />
                  </button>
                </th>
                <th className="px-4 py-2.5 font-bold">お支払い</th>
                <th className="px-4 py-2.5 font-bold">最終更新</th>
              </tr>
            </thead>
            <tbody className="divide-y" style={{ borderColor: "var(--border-subtle)" }}>
              {sorted.length === 0 ? (
                <tr>
                  <td
                    colSpan={7}
                    className="px-4 py-8 text-center"
                    style={{ color: "var(--text-muted)" }}
                  >
                    比較対象の回線がありません。
                  </td>
                </tr>
              ) : (
                sorted.map((acc) => {
                  const sus = acc.suspensionForecast;
                  return (
                    <tr
                      key={acc.id}
                      onClick={() => onSelectAccount(acc.id)}
                      className="cursor-pointer transition-colors hover:bg-black/5"
                      style={{ borderColor: "var(--border-subtle)" }}
                    >
                      <td className="px-4 py-3 font-bold">
                        {accountDisplayName(acc)}
                      </td>
                      <td className="px-4 py-3 tabular-nums">
                        {acc.msisdn ?? "—"}
                      </td>
                      <td className="px-4 py-3 font-extrabold tabular-nums">
                        {acc.usage ? formatKb(acc.usage.totalLeftKb) : "未取得"}
                      </td>
                      <td className="px-4 py-3 tabular-nums">
                        {acc.activeToppings.length > 0
                          ? `${acc.activeToppings.length}件 (${acc.activeToppings[0].name})`
                          : "なし"}
                      </td>
                      <td className="px-4 py-3 tabular-nums">
                        {sus ? (
                          <span
                            className="rounded px-2 py-0.5 font-bold"
                            style={{
                              backgroundColor:
                                sus.daysLeft <= 14
                                  ? "var(--danger-soft)"
                                  : "var(--bg-surface-muted)",
                              color:
                                sus.daysLeft <= 14
                                  ? "var(--danger)"
                                  : "var(--text-primary)",
                            }}
                          >
                            {sus.overdue
                              ? `超過 ${Math.abs(sus.daysLeft)}日`
                              : `残り ${sus.daysLeft}日 (${sus.suspendsOn})`}
                          </span>
                        ) : (
                          <span style={{ color: "var(--text-muted)" }}>
                            未設定
                          </span>
                        )}
                      </td>
                      <td className="px-4 py-3 font-mono">
                        {acc.profileWeb?.paymentMasked ?? "—"}
                      </td>
                      <td
                        className="px-4 py-3 tabular-nums"
                        style={{ color: "var(--text-secondary)" }}
                      >
                        {formatEpochMs(acc.lastRefreshedAt)}
                      </td>
                    </tr>
                  );
                })
              )}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
}
