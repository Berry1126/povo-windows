import { useState } from "react";
import {
  CreditCard,
  ExternalLink,
  Mail,
  Palette,
  ShieldAlert,
  Sparkles,
  UserCheck,
} from "lucide-react";
import { api } from "../lib/tauri";
import type { AccountSummary, PovoWebPage, PovoWebPageKind } from "../types/povo";

interface ContractTabProps {
  account: AccountSummary;
  onUpdated: () => Promise<void>;
}

const WEB_PAGE_LABELS: Record<PovoWebPageKind, { title: string; desc: string }> = {
  payment: {
    title: "お支払い方法の変更",
    desc: "クレジットカード / あと払い(ペイディ)の登録・変更を povo 公式ページで開きます",
  },
  email: {
    title: "メールアドレスの変更",
    desc: "登録メールアドレスの確認・変更を povo 公式ページで開きます",
  },
  contract: {
    title: "契約管理・SIM手続き",
    desc: "プラン確認、SIM再発行、各種申込手続き（解約・MNP等）の公式ページを開きます",
  },
};

export function ContractTab({ account, onUpdated }: ContractTabProps) {
  const [openingKind, setOpeningKind] = useState<string | null>(null);
  const [webError, setWebError] = useState<string | null>(null);
  const [editingNick, setEditingNick] = useState(false);
  const [nickInput, setNickInput] = useState(account.nickname ?? "");
  const [savingNick, setSavingNick] = useState(false);

  async function handleOpenWebPage(page: PovoWebPage) {
    setOpeningKind(page.kind);
    setWebError(null);
    try {
      await api.openOfficialWebPage({
        accountId: account.id,
        title: `povo 公式 - ${WEB_PAGE_LABELS[page.kind].title}`,
        link: page.link,
        exitUrl: page.exitUrl,
        needsXauth: page.needsXauth,
      });
    } catch (err) {
      setWebError(String(err));
    } finally {
      setOpeningKind(null);
    }
  }

  async function handleSaveNickname(e: React.FormEvent) {
    e.preventDefault();
    setSavingNick(true);
    try {
      await api.setAccountNickname(account.id, nickInput.trim() || null);
      setEditingNick(false);
      await onUpdated();
    } finally {
      setSavingNick(false);
    }
  }

  const webPages = account.profileWeb?.webPages ?? [];

  return (
    <div className="space-y-4">
      {/* Contract info table */}
      <div
        className="rounded-xl border p-4"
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
            <UserCheck className="h-3.5 w-3.5" />
            契約・回線情報
          </span>
          <button
            type="button"
            onClick={() => {
              setNickInput(account.nickname ?? "");
              setEditingNick((v) => !v);
            }}
            className="rounded-md px-2.5 py-1 text-xs font-semibold hover:bg-black/5"
            style={{ color: "var(--text-secondary)" }}
          >
            表示名を編集
          </button>
        </div>

        {editingNick ? (
          <form
            onSubmit={handleSaveNickname}
            className="mt-3 flex items-center gap-2"
          >
            <input
              type="text"
              value={nickInput}
              onChange={(e) => setNickInput(e.target.value)}
              placeholder="例: メイン回線 / サブ端末用"
              className="flex-1 rounded-lg border px-3 py-1.5 text-sm"
              style={{
                borderColor: "var(--border-strong)",
                backgroundColor: "var(--bg-canvas)",
              }}
            />
            <button
              type="submit"
              disabled={savingNick}
              className="rounded-lg px-3.5 py-1.5 text-xs font-bold"
              style={{
                backgroundColor: "var(--accent-bg)",
                color: "var(--accent-fg)",
              }}
            >
              保存
            </button>
          </form>
        ) : null}

        <dl className="mt-4 grid grid-cols-1 gap-x-6 gap-y-3 text-xs sm:grid-cols-2">
          <InfoRow label="契約者名義" value={account.fullName} />
          <InfoRow label="電話番号" value={account.msisdn} mono />
          <InfoRow label="メールアドレス" value={account.email} />
          <InfoRow label="プラン" value={account.planName} />
          <InfoRow label="回線ステータス" value={account.accountStatus} />
          <InfoRow label="開通日" value={account.activatedAt} mono />
          <InfoRow label="紹介コード" value={account.referralCode} mono />
          <InfoRow
            label="お支払い方法"
            value={account.profileWeb?.paymentMasked}
            mono
          />
          <InfoRow label="SIN (回線識別子)" value={account.sin} mono />
        </dl>
      </div>

      {/* Official WebView Launchers */}
      <div
        className="rounded-xl border p-4"
        style={{
          backgroundColor: "var(--bg-surface)",
          borderColor: "var(--border-subtle)",
        }}
      >
        <div className="flex items-center gap-1.5 text-xs font-semibold" style={{ color: "var(--text-secondary)" }}>
          <ExternalLink className="h-3.5 w-3.5" />
          povo 公式ページ（認証済み WebView で開く）
        </div>
        <p className="mt-1 text-xs" style={{ color: "var(--text-muted)" }}>
          カード番号や新しいメールアドレスの入力はすべて povo / GMO の公式ドメイン上で行われ、本アプリを経由しません。
        </p>

        {webError ? (
          <div
            className="mt-3 rounded-lg px-3 py-2 text-xs"
            style={{
              backgroundColor: "var(--danger-soft)",
              color: "var(--danger)",
            }}
          >
            {webError}
          </div>
        ) : null}

        {webPages.length === 0 ? (
          <div className="mt-3 text-xs" style={{ color: "var(--text-muted)" }}>
            プロフィール更新を実行すると公式ページへのリンクが利用可能になります。
          </div>
        ) : (
          <div className="mt-3 grid grid-cols-1 gap-2.5 md:grid-cols-3">
            {webPages.map((page) => {
              const meta = WEB_PAGE_LABELS[page.kind];
              const Icon =
                page.kind === "payment"
                  ? CreditCard
                  : page.kind === "email"
                    ? Mail
                    : ShieldAlert;
              return (
                <button
                  key={page.kind}
                  type="button"
                  disabled={openingKind === page.kind}
                  onClick={() => handleOpenWebPage(page)}
                  className="flex flex-col items-start rounded-xl border p-3.5 text-left transition-colors hover:bg-black/5"
                  style={{
                    borderColor: "var(--border-strong)",
                    backgroundColor: "var(--bg-canvas)",
                  }}
                >
                  <div className="flex w-full items-center justify-between">
                    <Icon className="h-4 w-4" />
                    <ExternalLink className="h-3.5 w-3.5 opacity-60" />
                  </div>
                  <div className="mt-2.5 text-xs font-bold">{meta.title}</div>
                  <div
                    className="mt-1 text-[11px] leading-relaxed"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    {meta.desc}
                  </div>
                </button>
              );
            })}
          </div>
        )}
      </div>

      {/* povo AI & Atelier povo */}
      <div
        className="rounded-xl border p-4"
        style={{
          backgroundColor: "var(--bg-surface)",
          borderColor: "var(--border-subtle)",
        }}
      >
        <div
          className="flex items-center gap-1.5 text-xs font-semibold"
          style={{ color: "var(--text-secondary)" }}
        >
          <Sparkles className="h-3.5 w-3.5" />
          povo AI / アトリエpovo（認証済み WebView で開く）
        </div>
        <p className="mt-1 text-xs" style={{ color: "var(--text-muted)" }}>
          この回線の認証トークン（Cookie + 専用 JS ブリッジ）を引き継いで独立した WebView ウィンドウで開きます。
        </p>

        <div className="mt-3 grid grid-cols-1 gap-2.5 md:grid-cols-2">
          <button
            type="button"
            disabled={openingKind === "povo_ai"}
            onClick={async () => {
              setOpeningKind("povo_ai");
              setWebError(null);
              try {
                await api.openPovoAi(account.id);
              } catch (err) {
                setWebError(String(err));
              } finally {
                setOpeningKind(null);
              }
            }}
            className="flex flex-col items-start rounded-xl border p-3.5 text-left transition-colors hover:bg-black/5"
            style={{
              borderColor: "var(--border-strong)",
              backgroundColor: "var(--bg-canvas)",
            }}
          >
            <div className="flex w-full items-center justify-between">
              <Sparkles className="h-4 w-4" />
              <ExternalLink className="h-3.5 w-3.5 opacity-60" />
            </div>
            <div className="mt-2.5 text-xs font-bold">povo AI</div>
            <div
              className="mt-1 text-[11px] leading-relaxed"
              style={{ color: "var(--text-secondary)" }}
            >
              aistore.circles.life 上の公式 povo AI チャットを開きます
            </div>
          </button>

          <button
            type="button"
            disabled={openingKind === "atelier_povo"}
            onClick={async () => {
              setOpeningKind("atelier_povo");
              setWebError(null);
              try {
                await api.openAtelierPovo(account.id);
              } catch (err) {
                setWebError(String(err));
              } finally {
                setOpeningKind(null);
              }
            }}
            className="flex flex-col items-start rounded-xl border p-3.5 text-left transition-colors hover:bg-black/5"
            style={{
              borderColor: "var(--border-strong)",
              backgroundColor: "var(--bg-canvas)",
            }}
          >
            <div className="flex w-full items-center justify-between">
              <Palette className="h-4 w-4" />
              <ExternalLink className="h-3.5 w-3.5 opacity-60" />
            </div>
            <div className="mt-2.5 text-xs font-bold">アトリエpovo</div>
            <div
              className="mt-1 text-[11px] leading-relaxed"
              style={{ color: "var(--text-secondary)" }}
            >
              explore.povo-innov.net のアトリエpovo（Explore）を開きます
            </div>
          </button>
        </div>
      </div>
    </div>
  );
}

function InfoRow({
  label,
  value,
  mono,
}: {
  label: string;
  value: string | null | undefined;
  mono?: boolean;
}) {
  return (
    <div
      className="flex items-center justify-between border-b pb-2"
      style={{ borderColor: "var(--border-subtle)" }}
    >
      <dt style={{ color: "var(--text-muted)" }}>{label}</dt>
      <dd
        className={`font-semibold ${mono ? "tabular-nums font-mono" : ""}`}
      >
        {value || "—"}
      </dd>
    </div>
  );
}
