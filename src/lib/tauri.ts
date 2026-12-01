import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AccountSummary,
  AppSettings,
  LoginCompleteResult,
  LoginWizardStartResult,
  OtpSentResult,
  PurchaseExecutionResult,
  RefreshItemResult,
  ReleaseCheckResult,
  ThreeDsCompleteEvent,
  ToppingSection,
  UpdateProgressEvent,
} from "../types/povo";

export const api = {
  listAccounts: () => invoke<AccountSummary[]>("list_accounts"),
  refreshAccount: (accountId: string, forceBills = false) =>
    invoke<AccountSummary>("refresh_account", { accountId, forceBills }),
  refreshAllAccounts: (forceBills = false) =>
    invoke<RefreshItemResult[]>("refresh_all_accounts", { forceBills }),

  loginStart: (params: {
    email?: string;
    phoneNo?: string;
    existingAccountId?: string;
  }) => invoke<LoginWizardStartResult>("login_start", params),

  loginSendOtp: (wizardId: string, channel: "email" | "sms" | "verify_email") =>
    invoke<OtpSentResult>("login_send_otp", { wizardId, channel }),

  loginSubmit: (params: {
    wizardId: string;
    emailAuthId?: string;
    emailOtp?: string;
    mobileAuthId?: string;
    mobileOtp?: string;
  }) => invoke<LoginCompleteResult>("login_submit", params),

  loginSubmitPin: (wizardId: string, pin: string) =>
    invoke<LoginCompleteResult>("login_submit_pin", { wizardId, pin }),

  setAccountNickname: (accountId: string, nickname: string | null) =>
    invoke<void>("set_account_nickname", { accountId, nickname }),

  deleteAccount: (accountId: string) =>
    invoke<void>("delete_account", { accountId }),

  setSuspensionRule: (params: {
    accountId: string;
    expiryDate?: string;
    purchaseDate?: string;
    durationDays?: number;
  }) => invoke<void>("set_suspension_rule", params),

  clearSuspensionRule: (accountId: string) =>
    invoke<void>("clear_suspension_rule", { accountId }),

  fetchToppingCatalogue: (accountId: string) =>
    invoke<ToppingSection[]>("fetch_topping_catalogue", { accountId }),

  purchaseTopping: (accountId: string, sku: string) =>
    invoke<PurchaseExecutionResult>("purchase_topping", { accountId, sku }),

  verify3dsPurchase: (accountId: string, orderRef?: string | null) =>
    invoke<PurchaseExecutionResult>("verify_3ds_purchase", {
      accountId,
      orderRef: orderRef ?? null,
    }),

  downloadAndOpenBillPdf: (
    accountId: string,
    billId: string,
    savePath?: string
  ) =>
    invoke<string>("download_and_open_bill_pdf", {
      accountId,
      billId,
      savePath: savePath ?? null,
    }),

  openOfficialWebPage: (params: {
    accountId: string;
    title: string;
    link: string;
    exitUrl: string | null;
    needsXauth: boolean;
  }) => invoke<void>("open_official_web_page", params),

  openPovoAi: (accountId: string) =>
    invoke<void>("open_povo_ai", { accountId }),

  openAtelierPovo: (accountId: string) =>
    invoke<void>("open_atelier_povo", { accountId }),

  setUiScale: (scale: number) => invoke<number>("set_ui_scale", { scale }),
  getSettings: () => invoke<AppSettings>("get_settings"),
  saveSettings: (settings: AppSettings) =>
    invoke<void>("save_settings", { settings }),

  exportAccountsFile: (format: "csv" | "json", destinationPath: string) =>
    invoke<string>("export_accounts_file", { format, destinationPath }),

  checkGithubUpdates: () =>
    invoke<ReleaseCheckResult>("check_github_updates"),

  downloadAndInstallUpdate: () =>
    invoke<void>("download_and_install_update"),

  openExternalUrl: (url: string) =>
    invoke<void>("open_external_url", { url }),

  rawApiGet: (accountId: string, path: string) =>
    invoke<unknown>("raw_api_get", { accountId, path }),
};

export function onAccountsUpdated(cb: () => void): Promise<UnlistenFn> {
  return listen("povo://accounts-updated", () => cb());
}

export function onSelectAccount(
  cb: (accountId: string) => void
): Promise<UnlistenFn> {
  return listen<string>("povo://select-account", (e) => cb(e.payload));
}

export function onThreeDsComplete(
  cb: (payload: ThreeDsCompleteEvent) => void
): Promise<UnlistenFn> {
  return listen<ThreeDsCompleteEvent>("povo://3ds-complete", (e) =>
    cb(e.payload)
  );
}

export function onOfficialWebClosed(
  cb: (payload: { accountId: string; completed: boolean }) => void
): Promise<UnlistenFn> {
  return listen<{ accountId: string; completed: boolean }>(
    "povo://official-web-closed",
    (e) => cb(e.payload)
  );
}

export function onUpdateProgress(
  cb: (payload: UpdateProgressEvent) => void
): Promise<UnlistenFn> {
  return listen<UpdateProgressEvent>("povo://update-progress", (e) =>
    cb(e.payload)
  );
}

export function formatKb(kb: number): string {
  if (kb >= 1024 * 1024) {
    return `${(kb / (1024 * 1024)).toFixed(2)} GB`;
  }
  if (kb >= 1024) {
    return `${(kb / 1024).toFixed(1)} MB`;
  }
  return `${Math.round(kb)} KB`;
}

export function formatEpochMs(ms: number | null): string {
  if (!ms) return "—";
  return new Date(ms).toLocaleString("ja-JP", {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function accountDisplayName(acc: AccountSummary): string {
  return (
    acc.nickname ||
    acc.msisdn ||
    acc.email ||
    `回線 (${acc.id.slice(0, 6)})`
  );
}
