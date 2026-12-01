import { useEffect, useMemo, useState } from "react";
import { RefreshCw, ShieldCheck, ShoppingBag } from "lucide-react";
import { accountDisplayName, api, onThreeDsComplete } from "../lib/tauri";
import type {
  AccountSummary,
  ToppingProduct,
  ToppingSection,
} from "../types/povo";

interface ToppingsTabProps {
  account: AccountSummary;
  onUpdated: () => Promise<void>;
}

export function ToppingsTab({ account, onUpdated }: ToppingsTabProps) {
  const [sections, setSections] = useState<ToppingSection[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [confirmProduct, setConfirmProduct] = useState<ToppingProduct | null>(
    null
  );
  const [submitting, setSubmitting] = useState(false);
  const [statusBanner, setStatusBanner] = useState<{
    tone: "info" | "success" | "warning" | "error";
    text: string;
  } | null>(null);

  async function loadCatalogue() {
    setLoading(true);
    setError(null);
    try {
      const data = await api.fetchToppingCatalogue(account.id);
      setSections(data);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    void loadCatalogue();
  }, [account.id]);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    void onThreeDsComplete(async (evt) => {
      if (evt.accountId !== account.id) return;
      if (!evt.matchedRedirect) {
        setStatusBanner({
          tone: "warning",
          text: "3-D Secure 認証ウィンドウが閉じられました。完了していない場合、課金は行われていません。",
        });
        return;
      }
      setStatusBanner({
        tone: "info",
        text: "3-D Secure 認証の完了を検知しました。注文履歴を照合しています...",
      });
      try {
        const verified = await api.verify3dsPurchase(account.id, evt.orderRef);
        setStatusBanner({
          tone: verified.verified ? "success" : "warning",
          text: verified.message,
        });
        await onUpdated();
      } catch (err) {
        setStatusBanner({ tone: "error", text: String(err) });
      }
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      unlisten?.();
    };
  }, [account.id, onUpdated]);

  const filteredSections = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return sections;
    return sections
      .map((sec) => ({
        ...sec,
        products: sec.products.filter(
          (p) =>
            p.name.toLowerCase().includes(q) ||
            (p.validity ?? "").toLowerCase().includes(q) ||
            (p.price ?? "").toLowerCase().includes(q)
        ),
      }))
      .filter((sec) => sec.products.length > 0);
  }, [sections, query]);

  async function handleConfirmPurchase() {
    if (!confirmProduct || submitting) return;
    setSubmitting(true);
    setStatusBanner(null);
    try {
      const res = await api.purchaseTopping(account.id, confirmProduct.id);
      setConfirmProduct(null);
      setStatusBanner({
        tone: res.opened3ds ? "info" : res.verified ? "success" : "warning",
        text: res.message,
      });
      if (!res.opened3ds) {
        await onUpdated();
      }
    } catch (err) {
      setConfirmProduct(null);
      setStatusBanner({ tone: "error", text: String(err) });
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <input
          type="search"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder="トッピング名・価格で検索..."
          className="w-72 rounded-lg border px-3 py-1.5 text-sm"
          style={{
            borderColor: "var(--border-strong)",
            backgroundColor: "var(--bg-surface)",
          }}
        />
        <button
          type="button"
          onClick={loadCatalogue}
          disabled={loading}
          className="flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-semibold"
          style={{
            borderColor: "var(--border-strong)",
            backgroundColor: "var(--bg-surface)",
          }}
        >
          <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
          カタログ再読込
        </button>
      </div>

      {statusBanner ? (
        <div
          className="rounded-xl border px-4 py-3 text-xs font-semibold"
          style={{
            backgroundColor:
              statusBanner.tone === "success"
                ? "var(--success-soft)"
                : statusBanner.tone === "error"
                  ? "var(--danger-soft)"
                  : "var(--warning-soft)",
            borderColor: "var(--border-subtle)",
            color:
              statusBanner.tone === "success"
                ? "var(--success)"
                : statusBanner.tone === "error"
                  ? "var(--danger)"
                  : "var(--warning)",
          }}
        >
          {statusBanner.text}
        </div>
      ) : null}

      {error ? (
        <div
          className="rounded-xl border px-4 py-3 text-xs"
          style={{
            backgroundColor: "var(--danger-soft)",
            color: "var(--danger)",
            borderColor: "var(--border-subtle)",
          }}
        >
          カタログ取得エラー: {error}
        </div>
      ) : null}

      {!loading && filteredSections.length === 0 ? (
        <div
          className="rounded-xl border p-6 text-center text-xs"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
            color: "var(--text-muted)",
          }}
        >
          表示できるトッピングがありません。
        </div>
      ) : null}

      {filteredSections.map((sec, sIdx) => (
        <div key={`${sec.title ?? "sec"}-${sIdx}`} className="space-y-2">
          <h3
            className="text-xs font-bold tracking-wide"
            style={{ color: "var(--text-secondary)" }}
          >
            {sec.title ?? "トッピング"}
          </h3>
          <div className="grid grid-cols-1 gap-2.5 md:grid-cols-2">
            {sec.products.map((prod) => (
              <div
                key={prod.id}
                className="flex items-center justify-between gap-3 rounded-xl border p-3.5"
                style={{
                  backgroundColor: "var(--bg-surface)",
                  borderColor: "var(--border-subtle)",
                }}
              >
                <div className="min-w-0 flex-1">
                  <div className="text-sm font-bold leading-snug">
                    {prod.name}
                  </div>
                  <div className="mt-1 flex flex-wrap items-center gap-2 text-xs">
                    {prod.validity ? (
                      <span style={{ color: "var(--text-secondary)" }}>
                        {prod.validity}
                      </span>
                    ) : null}
                    {prod.requires3ds ? (
                      <span
                        className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10px] font-semibold"
                        style={{
                          backgroundColor: "var(--bg-surface-muted)",
                          color: "var(--text-secondary)",
                        }}
                      >
                        <ShieldCheck className="h-3 w-3" />
                        3DS対象
                      </span>
                    ) : null}
                  </div>
                </div>
                <div className="flex shrink-0 items-center gap-3">
                  <div className="text-sm font-extrabold tabular-nums">
                    {prod.price ?? "—"}
                  </div>
                  <button
                    type="button"
                    onClick={() => setConfirmProduct(prod)}
                    className="flex items-center gap-1 rounded-lg px-3 py-1.5 text-xs font-bold transition-opacity hover:opacity-90"
                    style={{
                      backgroundColor: "var(--accent-bg)",
                      color: "var(--accent-fg)",
                    }}
                  >
                    <ShoppingBag className="h-3.5 w-3.5" />
                    購入
                  </button>
                </div>
              </div>
            ))}
          </div>
        </div>
      ))}

      {/* Purchase Confirmation Modal */}
      {confirmProduct ? (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4">
          <div
            className="w-full max-w-md rounded-2xl border p-5 shadow-xl"
            style={{
              backgroundColor: "var(--bg-surface)",
              borderColor: "var(--border-strong)",
            }}
          >
            <h3 className="text-base font-bold">トッピング購入の確認</h3>
            <p
              className="mt-1 text-xs"
              style={{ color: "var(--text-secondary)" }}
            >
              以下の内容で注文を送信します。自動再試行は行いません。
            </p>

            <dl
              className="mt-4 space-y-2 rounded-xl p-3.5 text-xs"
              style={{ backgroundColor: "var(--bg-surface-muted)" }}
            >
              <div className="flex justify-between gap-2">
                <dt style={{ color: "var(--text-secondary)" }}>対象回線</dt>
                <dd className="font-bold">{accountDisplayName(account)}</dd>
              </div>
              <div className="flex justify-between gap-2">
                <dt style={{ color: "var(--text-secondary)" }}>電話番号</dt>
                <dd className="tabular-nums">{account.msisdn ?? "—"}</dd>
              </div>
              <div className="flex justify-between gap-2">
                <dt style={{ color: "var(--text-secondary)" }}>商品名</dt>
                <dd className="font-bold text-right">{confirmProduct.name}</dd>
              </div>
              <div className="flex justify-between gap-2">
                <dt style={{ color: "var(--text-secondary)" }}>金額</dt>
                <dd className="text-sm font-extrabold tabular-nums">
                  {confirmProduct.price ?? "—"}
                </dd>
              </div>
            </dl>

            <div
              className="mt-3 text-[11px] leading-relaxed"
              style={{ color: "var(--text-muted)" }}
            >
              3-D Secure 本人認証が必要な場合は別ウィンドウでカード会社画面が開きます。認証を完了するまで課金されません。
            </div>

            <div className="mt-5 flex justify-end gap-2">
              <button
                type="button"
                disabled={submitting}
                onClick={() => setConfirmProduct(null)}
                className="rounded-lg border px-4 py-2 text-xs font-semibold"
                style={{ borderColor: "var(--border-strong)" }}
              >
                キャンセル
              </button>
              <button
                type="button"
                disabled={submitting}
                onClick={handleConfirmPurchase}
                className="rounded-lg px-4 py-2 text-xs font-bold disabled:opacity-60"
                style={{
                  backgroundColor: "var(--accent-bg)",
                  color: "var(--accent-fg)",
                }}
              >
                {submitting ? "送信中..." : "購入を確定"}
              </button>
            </div>
          </div>
        </div>
      ) : null}
    </div>
  );
}
