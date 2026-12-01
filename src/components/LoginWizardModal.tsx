import { useEffect, useState } from "react";
import { KeyRound, Mail, Smartphone, X } from "lucide-react";
import { api } from "../lib/tauri";

interface LoginWizardModalProps {
  existingAccountId?: string | null;
  initialEmail?: string | null;
  initialPhone?: string | null;
  onClose: () => void;
  onSuccess: (accountId: string) => Promise<void>;
}

export function LoginWizardModal({
  existingAccountId = null,
  initialEmail = "",
  initialPhone = "",
  onClose,
  onSuccess,
}: LoginWizardModalProps) {
  const [step, setStep] = useState<"identifier" | "otp" | "pin">("identifier");
  const [email, setEmail] = useState(initialEmail ?? "");
  const [phoneNo, setPhoneNo] = useState(initialPhone ?? "");
  const [wizardId, setWizardId] = useState("");
  const [actions, setActions] = useState<string[]>([]);
  const [emailAuthId, setEmailAuthId] = useState<string | null>(null);
  const [mobileAuthId, setMobileAuthId] = useState<string | null>(null);
  const [emailOtp, setEmailOtp] = useState("");
  const [mobileOtp, setMobileOtp] = useState("");
  const [pin, setPin] = useState("");
  const [cooldown, setCooldown] = useState(0);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (cooldown <= 0) return;
    const t = setInterval(() => {
      setCooldown((c) => Math.max(0, c - 1));
    }, 1000);
    return () => clearInterval(t);
  }, [cooldown]);

  const needsEmailOtp = actions.some((a) => a.toLowerCase().includes("email"));
  const needsSmsOtp = actions.some((a) => a.toLowerCase().includes("loginotp"));

  async function handleStart(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    if (!email.trim() && !phoneNo.trim()) {
      setError("メールアドレスまたは電話番号を入力してください。");
      return;
    }
    setBusy(true);
    try {
      const start = await api.loginStart({
        email: email.trim() || undefined,
        phoneNo: phoneNo.trim() || undefined,
        existingAccountId: existingAccountId ?? undefined,
      });
      setWizardId(start.wizardId);
      setActions(start.requiredActions);

      const needEmail = start.requiredActions.some((a) =>
        a.toLowerCase().includes("email")
      );
      const needSms = start.requiredActions.some((a) =>
        a.toLowerCase().includes("loginotp")
      );

      if (needEmail && email.trim()) {
        const res = await api.loginSendOtp(start.wizardId, "email");
        setEmailAuthId(res.authId);
      }
      if (needSms && phoneNo.trim()) {
        const res = await api.loginSendOtp(start.wizardId, "sms");
        setMobileAuthId(res.authId);
      }
      setCooldown(30);
      setStep("otp");
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleResend(channel: "email" | "sms") {
    if (cooldown > 0 || !wizardId) return;
    setError(null);
    setBusy(true);
    try {
      const res = await api.loginSendOtp(wizardId, channel);
      if (channel === "email") {
        setEmailAuthId(res.authId);
      } else {
        setMobileAuthId(res.authId);
      }
      setCooldown(30);
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleSubmitOtp(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    setBusy(true);
    try {
      const res = await api.loginSubmit({
        wizardId,
        emailAuthId: emailAuthId ?? undefined,
        emailOtp: emailOtp.trim() || undefined,
        mobileAuthId: mobileAuthId ?? undefined,
        mobileOtp: mobileOtp.trim() || undefined,
      });
      if (res.requiresPin) {
        setStep("pin");
      } else {
        await onSuccess(res.accountId);
        onClose();
      }
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleSubmitPin(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    setBusy(true);
    try {
      const res = await api.loginSubmitPin(wizardId, pin.trim());
      await onSuccess(res.accountId);
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4">
      <div
        className="w-full max-w-md rounded-2xl border p-5 shadow-xl"
        style={{
          backgroundColor: "var(--bg-surface)",
          borderColor: "var(--border-strong)",
        }}
      >
        <div className="flex items-center justify-between">
          <h2 className="text-base font-extrabold">
            {existingAccountId ? "povo アカウント再ログイン" : "povo 回線を追加"}
          </h2>
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg p-1 hover:bg-black/5"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {step === "identifier" ? (
          <form onSubmit={handleStart} className="mt-4 space-y-3.5">
            <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
              povo2.0 に登録しているメールアドレスまたは電話番号を入力してください（サーバーの指示に応じてOTPを送信します）。
            </p>
            <div>
              <label className="mb-1 flex items-center gap-1 text-xs font-semibold">
                <Mail className="h-3.5 w-3.5" />
                メールアドレス
              </label>
              <input
                type="email"
                value={email}
                onChange={(e) => setEmail(e.target.value)}
                placeholder="name@example.com"
                className="w-full rounded-lg border px-3 py-2 text-sm"
                style={{
                  borderColor: "var(--border-strong)",
                  backgroundColor: "var(--bg-canvas)",
                }}
              />
            </div>
            <div>
              <label className="mb-1 flex items-center gap-1 text-xs font-semibold">
                <Smartphone className="h-3.5 w-3.5" />
                電話番号（SMS OTP が必要な場合・任意）
              </label>
              <input
                type="tel"
                value={phoneNo}
                onChange={(e) => setPhoneNo(e.target.value)}
                placeholder="09012345678"
                className="w-full rounded-lg border px-3 py-2 text-sm tabular-nums"
                style={{
                  borderColor: "var(--border-strong)",
                  backgroundColor: "var(--bg-canvas)",
                }}
              />
            </div>

            {error ? (
              <div
                className="rounded-lg px-3 py-2 text-xs font-medium"
                style={{
                  backgroundColor: "var(--danger-soft)",
                  color: "var(--danger)",
                }}
              >
                {error}
              </div>
            ) : null}

            <div className="flex justify-end gap-2 pt-2">
              <button
                type="button"
                onClick={onClose}
                className="rounded-lg border px-4 py-2 text-xs font-semibold"
                style={{ borderColor: "var(--border-strong)" }}
              >
                キャンセル
              </button>
              <button
                type="submit"
                disabled={busy}
                className="rounded-lg px-4 py-2 text-xs font-bold disabled:opacity-60"
                style={{
                  backgroundColor: "var(--accent-bg)",
                  color: "var(--accent-fg)",
                }}
              >
                {busy ? "確認中..." : "認証コード送信へ"}
              </button>
            </div>
          </form>
        ) : step === "otp" ? (
          <form onSubmit={handleSubmitOtp} className="mt-4 space-y-3.5">
            <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
              要求された認証ステップ: {actions.join(", ") || "EMAIL_OTP"}
            </p>

            {needsEmailOtp || emailAuthId ? (
              <div>
                <div className="mb-1 flex items-center justify-between">
                  <label className="text-xs font-semibold">
                    メール認証コード (6桁)
                  </label>
                  <button
                    type="button"
                    disabled={cooldown > 0 || busy}
                    onClick={() => handleResend("email")}
                    className="text-[11px] font-semibold underline disabled:opacity-50"
                  >
                    {cooldown > 0 ? `再送 (${cooldown}s)` : "メール再送"}
                  </button>
                </div>
                <input
                  type="text"
                  inputMode="numeric"
                  value={emailOtp}
                  onChange={(e) => setEmailOtp(e.target.value)}
                  placeholder="123456"
                  className="w-full rounded-lg border px-3 py-2 text-sm tracking-widest tabular-nums"
                  style={{
                    borderColor: "var(--border-strong)",
                    backgroundColor: "var(--bg-canvas)",
                  }}
                />
              </div>
            ) : null}

            {needsSmsOtp || mobileAuthId ? (
              <div>
                <div className="mb-1 flex items-center justify-between">
                  <label className="text-xs font-semibold">
                    SMS 認証コード
                  </label>
                  <button
                    type="button"
                    disabled={cooldown > 0 || busy}
                    onClick={() => handleResend("sms")}
                    className="text-[11px] font-semibold underline disabled:opacity-50"
                  >
                    {cooldown > 0 ? `再送 (${cooldown}s)` : "SMS再送"}
                  </button>
                </div>
                <input
                  type="text"
                  inputMode="numeric"
                  value={mobileOtp}
                  onChange={(e) => setMobileOtp(e.target.value)}
                  placeholder="123456"
                  className="w-full rounded-lg border px-3 py-2 text-sm tracking-widest tabular-nums"
                  style={{
                    borderColor: "var(--border-strong)",
                    backgroundColor: "var(--bg-canvas)",
                  }}
                />
              </div>
            ) : null}

            {error ? (
              <div
                className="rounded-lg px-3 py-2 text-xs font-medium"
                style={{
                  backgroundColor: "var(--danger-soft)",
                  color: "var(--danger)",
                }}
              >
                {error}
              </div>
            ) : null}

            <div className="flex justify-between pt-2">
              <button
                type="button"
                onClick={() => setStep("identifier")}
                className="rounded-lg border px-3 py-2 text-xs font-semibold"
                style={{ borderColor: "var(--border-strong)" }}
              >
                戻る
              </button>
              <button
                type="submit"
                disabled={busy}
                className="rounded-lg px-4 py-2 text-xs font-bold disabled:opacity-60"
                style={{
                  backgroundColor: "var(--accent-bg)",
                  color: "var(--accent-fg)",
                }}
              >
                {busy ? "認証中..." : "ログイン完了"}
              </button>
            </div>
          </form>
        ) : (
          <form onSubmit={handleSubmitPin} className="mt-4 space-y-3.5">
            <div className="flex items-center gap-1.5 text-xs font-semibold">
              <KeyRound className="h-3.5 w-3.5" />
              追加 PIN 認証
            </div>
            <input
              type="password"
              value={pin}
              onChange={(e) => setPin(e.target.value)}
              placeholder="PINコードを入力"
              required
              className="w-full rounded-lg border px-3 py-2 text-sm"
              style={{
                borderColor: "var(--border-strong)",
                backgroundColor: "var(--bg-canvas)",
              }}
            />
            {error ? (
              <div
                className="rounded-lg px-3 py-2 text-xs font-medium"
                style={{
                  backgroundColor: "var(--danger-soft)",
                  color: "var(--danger)",
                }}
              >
                {error}
              </div>
            ) : null}
            <div className="flex justify-end gap-2">
              <button
                type="submit"
                disabled={busy}
                className="rounded-lg px-4 py-2 text-xs font-bold"
                style={{
                  backgroundColor: "var(--accent-bg)",
                  color: "var(--accent-fg)",
                }}
              >
                {busy ? "確認中..." : "PIN を送信"}
              </button>
            </div>
          </form>
        )}
      </div>
    </div>
  );
}
