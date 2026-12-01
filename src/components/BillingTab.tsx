import { useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { Download, FileText, RefreshCw } from "lucide-react";
import { api, formatEpochMs } from "../lib/tauri";
import type { AccountSummary, BillItem, MoneyValue } from "../types/povo";

const TRAILING_CURRENCY = new Set(["円", "圓", "JPY", "yen"]);

function formatMoney(m: MoneyValue | null | undefined): string | null {
  if (!m) return null;
  const isInt = Math.abs(m.value - Math.round(m.value)) < 0.005;
  const numStr = isInt
    ? Math.round(m.value).toLocaleString("ja-JP")
    : m.value.toLocaleString("ja-JP", { maximumFractionDigits: 2 });
  const pre = m.prefix?.trim() ?? "";
  if (pre) {
    return TRAILING_CURRENCY.has(pre) ? `${numStr}${pre}` : `${pre}${numStr}`;
  }
  const post = m.postfix?.trim() ?? "";
  if (post && post !== "JPY") {
    return `${numStr}${post}`;
  }
  return `${numStr}円`;
}

interface BillingTabProps {
  account: AccountSummary;
  onRefreshBills: () => Promise<void>;
  refreshing: boolean;
}

export function BillingTab({
  account,
  onRefreshBills,
  refreshing,
}: BillingTabProps) {
  const [downloadingId, setDownloadingId] = useState<string | null>(null);
  const [pdfNotice, setPdfNotice] = useState<string | null>(null);
  const [pdfError, setPdfError] = useState<string | null>(null);

  const bills = account.bills;

  async function handlePdfAction(bill: BillItem, askSavePath: boolean) {
    if (!bill.billId) return;
    setDownloadingId(bill.billId);
    setPdfError(null);
    setPdfNotice(null);
    try {
      let savePath: string | undefined;
      if (askSavePath) {
        const picked = await save({
          defaultPath: `povo-bill-${bill.billId}.pdf`,
          filters: [{ name: "PDF", extensions: ["pdf"] }],
        });
        if (!picked) {
          setDownloadingId(null);
          return;
        }
        savePath = picked;
      }
      const openedPath = await api.downloadAndOpenBillPdf(
        account.id,
        bill.billId,
        savePath
      );
      setPdfNotice(
        `PDF を開きました (${openedPath})。パスワードは契約者の生年月日（YYYY-MM-DD・ハイフン付き）です。`
      );
    } catch (err) {
      setPdfError(String(err));
    } finally {
      setDownloadingId(null);
    }
  }

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="text-xs" style={{ color: "var(--text-secondary)" }}>
          請求情報更新: {formatEpochMs(account.lastBillsRefreshedAt)}
          <span className="ml-2 opacity-75">
            （PDFのパスワードは生年月日 YYYY-MM-DD）
          </span>
        </div>
        <button
          type="button"
          onClick={onRefreshBills}
          disabled={refreshing}
          className="flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-semibold"
          style={{
            borderColor: "var(--border-strong)",
            backgroundColor: "var(--bg-surface)",
          }}
        >
          <RefreshCw className={`h-3.5 w-3.5 ${refreshing ? "animate-spin" : ""}`} />
          請求・履歴を再取得
        </button>
      </div>

      {pdfNotice ? (
        <div
          className="rounded-xl border px-4 py-2.5 text-xs font-medium"
          style={{
            backgroundColor: "var(--success-soft)",
            color: "var(--success)",
            borderColor: "var(--border-subtle)",
          }}
        >
          {pdfNotice}
        </div>
      ) : null}

      {pdfError ? (
        <div
          className="rounded-xl border px-4 py-2.5 text-xs font-medium"
          style={{
            backgroundColor: "var(--danger-soft)",
            color: "var(--danger)",
            borderColor: "var(--border-subtle)",
          }}
        >
          PDF取得エラー: {pdfError}
        </div>
      ) : null}

      {!bills ? (
        <div
          className="rounded-xl border p-6 text-center text-xs"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
            color: "var(--text-muted)",
          }}
        >
          請求情報がまだ取得されていません。「請求・履歴を再取得」を実行してください。
        </div>
      ) : (
        <div className="space-y-4">
          {/* Upcoming Bills */}
          <BillSection
            title="次回請求予定"
            summaryAmount={formatMoney(bills.upcomingTotal)}
            items={bills.upcoming}
            downloadingId={downloadingId}
            onOpenPdf={(b) => handlePdfAction(b, false)}
            onSavePdf={(b) => handlePdfAction(b, true)}
          />

          {/* Instant Charges */}
          <BillSection
            title="都度課金・即時決済"
            summaryAmount={formatMoney(bills.instantChargesPaid)}
            items={bills.instantCharges}
            downloadingId={downloadingId}
            onOpenPdf={(b) => handlePdfAction(b, false)}
            onSavePdf={(b) => handlePdfAction(b, true)}
          />

          {/* Past Bills */}
          <BillSection
            title="過去の請求"
            items={bills.past}
            downloadingId={downloadingId}
            onOpenPdf={(b) => handlePdfAction(b, false)}
            onSavePdf={(b) => handlePdfAction(b, true)}
          />
        </div>
      )}
    </div>
  );
}

function BillSection({
  title,
  summaryAmount,
  items,
  downloadingId,
  onOpenPdf,
  onSavePdf,
}: {
  title: string;
  summaryAmount?: string | null;
  items: BillItem[];
  downloadingId: string | null;
  onOpenPdf: (b: BillItem) => void;
  onSavePdf: (b: BillItem) => void;
}) {
  return (
    <div
      className="rounded-xl border p-4"
      style={{
        backgroundColor: "var(--bg-surface)",
        borderColor: "var(--border-subtle)",
      }}
    >
      <div className="flex items-center justify-between">
        <h3 className="text-xs font-bold" style={{ color: "var(--text-secondary)" }}>
          {title} ({items.length})
        </h3>
        {summaryAmount ? (
          <span className="text-sm font-extrabold tabular-nums">
            {summaryAmount}
          </span>
        ) : null}
      </div>

      {items.length === 0 ? (
        <div className="mt-2.5 text-xs" style={{ color: "var(--text-muted)" }}>
          該当項目はありません。
        </div>
      ) : (
        <div className="mt-3 divide-y" style={{ borderColor: "var(--border-subtle)" }}>
          {items.map((bill, idx) => (
            <div
              key={`${bill.billId ?? bill.title ?? "bill"}-${idx}`}
              className="flex flex-wrap items-center justify-between gap-3 py-2.5 first:pt-0 last:pb-0"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              <div>
                <div className="flex items-center gap-2">
                  <span className="text-sm font-semibold">
                    {bill.title ?? "請求項目"}
                  </span>
                  <span
                    className="rounded px-1.5 py-0.5 text-[10px] font-bold uppercase"
                    style={{
                      backgroundColor:
                        bill.status === "paid"
                          ? "var(--success-soft)"
                          : bill.status === "unpaid"
                            ? "var(--danger-soft)"
                            : "var(--bg-surface-muted)",
                      color:
                        bill.status === "paid"
                          ? "var(--success)"
                          : bill.status === "unpaid"
                            ? "var(--danger)"
                            : "var(--text-secondary)",
                    }}
                  >
                    {bill.status === "paid"
                      ? "支払済"
                      : bill.status === "unpaid"
                        ? "未払"
                        : bill.status === "upcoming"
                          ? "予定"
                          : bill.status === "instant"
                            ? "都度"
                            : "不明"}
                  </span>
                </div>
                {bill.subtitle ? (
                  <div
                    className="mt-0.5 text-xs"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    {bill.subtitle}
                  </div>
                ) : null}
              </div>

              <div className="flex items-center gap-2.5">
                <span className="text-sm font-extrabold tabular-nums">
                  {formatMoney(bill.amount) ?? "—"}
                </span>
                {bill.hasPdf && bill.billId ? (
                  <div className="flex items-center gap-1.5">
                    <button
                      type="button"
                      disabled={downloadingId === bill.billId}
                      onClick={() => onOpenPdf(bill)}
                      className="flex items-center gap-1 rounded-lg px-2.5 py-1 text-xs font-semibold"
                      style={{
                        backgroundColor: "var(--accent-bg)",
                        color: "var(--accent-fg)",
                      }}
                    >
                      <FileText className="h-3.5 w-3.5" />
                      {downloadingId === bill.billId ? "取得中..." : "開く"}
                    </button>
                    <button
                      type="button"
                      disabled={downloadingId === bill.billId}
                      onClick={() => onSavePdf(bill)}
                      title="名前を付けて保存"
                      className="rounded-lg border p-1.5"
                      style={{ borderColor: "var(--border-strong)" }}
                    >
                      <Download className="h-3.5 w-3.5" />
                    </button>
                  </div>
                ) : null}
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
