export type DataBucketKind = "basic" | "extra" | "boost" | "bonus" | "plus";

export interface DataBucket {
  kind: DataBucketKind;
  label: string;
  usedKb: number;
  leftKb: number;
  planKb: number | null;
  section: string | null;
  unit: string | null;
  sectionMinValueKb: number | null;
}

export interface PlanUsage {
  buckets: DataBucket[];
  totalLeftKb: number;
  totalUsedKb: number;
  promotionLine1: string | null;
  promotionLine2: string | null;
}

export interface ActiveTopping {
  section: string | null;
  name: string;
  remaining: string | null;
  expiry: string | null;
  expiryDate: string | null;
  expiryRemaining: string | null;
}

export interface PurchasedProduct {
  name: string | null;
  price: string | null;
}

export interface PurchaseRecord {
  orderId: string | null;
  status: string | null;
  orderStatus: string | null;
  purchaseDate: string | null;
  products: PurchasedProduct[];
  succeeded: boolean;
}

export interface MoneyValue {
  value: number;
  prefix: string | null;
  postfix: string | null;
  discount: number | null;
  formatted: string;
}

export type BillStatus = "paid" | "unpaid" | "upcoming" | "instant" | "unknown";

export interface BillItem {
  billId: string | null;
  title: string | null;
  subtitle: string | null;
  status: BillStatus;
  amount: MoneyValue | null;
  timeEpochMillis: number | null;
  hasPdf: boolean;
}

export interface BillsDocument {
  past: BillItem[];
  upcoming: BillItem[];
  instantCharges: BillItem[];
  instantChargesPaid: MoneyValue | null;
  upcomingTotal: MoneyValue | null;
}

export type PovoWebPageKind = "email" | "payment" | "contract";

export interface PovoWebPage {
  kind: PovoWebPageKind;
  link: string;
  exitUrl: string | null;
  needsXauth: boolean;
}

export interface ProfileWebInfo {
  paymentMasked: string | null;
  webPages: PovoWebPage[];
}

export interface ToppingProduct {
  id: string;
  name: string;
  validity: string | null;
  price: string | null;
  requires3ds: boolean;
}

export interface ToppingSection {
  title: string | null;
  products: ToppingProduct[];
}

export interface ToppingOrderResult {
  challengeUrl: string | null;
  orderRef: string | null;
  paymentRef: string | null;
}

export interface SuspensionRule {
  expiryDate: string;
  notifiedFor: string | null;
  updatedAtEpochMs: number;
}

export interface SuspensionForecast {
  expiryDate: string;
  suspendsOn: string;
  terminatesOn: string;
  daysLeft: number;
  overdue: boolean;
}

export interface AccountSummary {
  id: string;
  nickname: string | null;
  msisdn: string | null;
  email: string | null;
  fullName: string | null;
  planName: string | null;
  sin: string | null;
  accountStatus: string | null;
  activatedAt: string | null;
  referralCode: string | null;
  needsRelogin: boolean;
  lastRefreshedAt: number | null;
  lastBillsRefreshedAt: number | null;
  lastError: string | null;
  usage: PlanUsage | null;
  activeToppings: ActiveTopping[];
  purchases: PurchaseRecord[];
  bills: BillsDocument | null;
  profileWeb: ProfileWebInfo | null;
  suspensionRule: SuspensionRule | null;
  suspensionForecast: SuspensionForecast | null;
}

export type ThemeMode = "system" | "light" | "dark" | "povo";

export interface AppSettings {
  theme: ThemeMode;
  uiScale: number;
  minimizeToTray: boolean;
  autostart: boolean;
  autoRefreshEnabled: boolean;
  refreshIntervalMinutes: number;
  notifySuspension: boolean;
  suspensionAlertDays: number;
  notifyLowData: boolean;
  lowDataThresholdMb: number;
  notifyRefreshError: boolean;
}

export interface LoginWizardStartResult {
  wizardId: string;
  requiredActions: string[];
  message: string | null;
}

export interface OtpSentResult {
  authId: string;
  channel: string;
}

export interface LoginCompleteResult {
  accountId: string;
  requiresPin: boolean;
}

export interface ReleaseCheckResult {
  currentVersion: string;
  latestVersion: string | null;
  hasUpdate: boolean;
  releaseUrl: string | null;
  publishedAt: string | null;
  notes: string | null;
  assetName: string | null;
  downloadUrl: string | null;
  sha256Url: string | null;
  installMode: string;
}

export interface UpdateProgressEvent {
  stage: "checking" | "downloading" | "verifying" | "applying" | string;
  downloadedBytes: number;
  totalBytes: number | null;
  percent: number | null;
}

export interface PurchaseExecutionResult {
  order: ToppingOrderResult;
  opened3ds: boolean;
  verified: boolean | null;
  message: string;
}

export interface RefreshItemResult {
  accountId: string;
  ok: boolean;
  error: string | null;
}

export interface ThreeDsCompleteEvent {
  accountId: string;
  orderRef: string | null;
  matchedRedirect: boolean;
}
