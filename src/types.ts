export type LanguageCode =
  | "tr"
  | "en"
  | "ar"
  | "pt"
  | "es"
  | "fr"
  | "de"
  | "id"
  | "it"
  | "pl"
  | "ja";

export type TrustLevel = "verified" | "community" | "localUnsigned";
export type LinkMethod = "hardlink" | "symlink" | "copyFallback";
export type NavTab = "store" | "library" | "community" | "profiles" | "downloads" | "settings";

export interface DetectedGame {
  fmVersion: string;
  name: string;
  path: string;
  source: string;
  appId: string | null;
  buildHint: string | null;
  hasFmExe: boolean;
}

export interface BepInExStatus {
  installed: boolean;
  coreOk: boolean;
  dotnetOk: boolean;
  doorstopOk: boolean;
  doorstopEnabled: boolean;
  il2cppTargetOk: boolean;
  proxyType: string | null;
  proxyConflict: boolean;
  existingPlugins: string[];
  logExists: boolean;
  interopReady?: boolean;
  versionHint: string | null;
}

export interface ConfigFieldSchema {
  key: string;
  label: string;
  labelEn?: string;
  description?: string;
  type: "boolean" | "slider" | "number" | "select" | "text";
  min?: number;
  max?: number;
  step?: number;
  options?: string[];
}

export interface ConfigSectionSchema {
  name: string;
  label: string;
  labelEn?: string;
  fields: ConfigFieldSchema[];
}

export interface ModManifest {
  schema: number;
  id: string;
  name: string;
  summary?: string;
  version: string;
  author: string;
  category: string;
  game: {
    fm: string;
    buildMin?: string;
    buildMax?: string;
  };
  requires?: {
    bepinex?: string;
    mods?: Array<{ id: string; version?: string }>;
  };
  conflicts: string[];
  configFile?: string;
  configSchema?: {
    sections: ConfigSectionSchema[];
  };
  license: string;
  access: string;
  containsLicensedAssets: boolean;
  executesCode: boolean;
  supportUrl?: string;
  homepageUrl?: string;
  changelog?: string;
  files: Array<{ path: string; sha256: string; size: number }>;
  signature?: string;
}

export interface InstalledModVersion {
  version: string;
  packageDir: string;
  manifest: ModManifest;
  trust: TrustLevel;
  installedAt: string;
}

export interface LaunchableFmGame {
  id: string;
  fmVersion: string;
  label: string;
  name: string;
  path: string;
  source: string;
  appId?: string | null;
  hasFmExe: boolean;
}

export interface FmTarget {
  id: string;
  label: string;
  docsDir: string;
  detected: boolean;
}

export interface InstalledMod {
  id: string;
  name: string;
  author: string;
  category: string;
  activeVersion: string;
  versions: InstalledModVersion[];
  autoUpdate: boolean;
  supportUrl?: string;
  multiFmGraphics?: boolean;
  enabledTargets?: string[];
}

export interface ModProfile {
  id: string;
  name: string;
  enabledMods: string[];
  createdAt: string;
}

export interface DeployedLink {
  modId: string;
  version: string;
  targetRel: string;
  sourceAbs: string;
  method: LinkMethod;
  backedUpOriginal: boolean;
}

export interface SnapshotRecord {
  id: string;
  createdAt: string;
  reason: string;
  activeProfileId: string;
  enabledModsBefore: string[];
  linksBefore: DeployedLink[];
}

export interface PendingAction {
  action: string;
  modId: string;
  version?: string;
  profileId?: string;
  createdAt: string;
}

export interface LauncherSettings {
  language: LanguageCode | string;
  theme: "dark" | "light" | "system";
  downloadLimitMbps: number;
  telemetryEnabled: boolean;
  crashReportsEnabled: boolean;
  onboardingCompleted: boolean;
  apiBaseUrl: string;
  hideBepinexConsole?: boolean;
  discordRpcEnabled?: boolean;
  betaChannelEnabled?: boolean;
  autoSaveBackupEnabled?: boolean;
  lastSeenVersion?: string | null;
  lastSeenShowcaseId?: string | null;
}

export interface LauncherState {
  schema: number;
  gameDir: string;
  libraryDir: string;
  fmTargets?: FmTarget[];
  activeLaunchGameId?: string | null;
  activeProfileId: string;
  profiles: ModProfile[];
  installedMods: InstalledMod[];
  activeLinks: DeployedLink[];
  snapshots: SnapshotRecord[];
  pendingQueue: PendingAction[];
  settings: LauncherSettings;
}

export interface FileConflict {
  targetRel: string;
  modIds: string[];
  winnerModId: string;
}

export type ExternalModKind = "pluginDir" | "pluginDll" | "skin" | "editorData" | "graphics";

export interface ExternalSubItem {
  target: string;
  displayName: string;
  enabled: boolean;
  sizeBytes: number;
}

export interface ExternalModItem {
  id: string;
  kind: ExternalModKind;
  targets: string[];
  displayName: string;
  enabled: boolean;
  activeCount: number;
  totalCount: number;
  sizeBytes: number;
  locationLabel: string;
  parentDir: string;
  companionNote?: string;
  subItems?: ExternalSubItem[];
}

export interface BootstrapResponse {
  state: LauncherState;
  detectedGames: DetectedGame[];
  launchableGames?: LaunchableFmGame[];
  bepinex: BepInExStatus;
  fmRunning: boolean;
  conflicts: FileConflict[];
  externalMods: ExternalModItem[];
}

export interface AudioDemo {
  title: string;
  src: string;
}

export interface CatalogItem {
  id: string;
  slug: string;
  name: string;
  summary: string;
  author: string;
  version: string;
  category: string;
  gameTarget: string;
  executesCode: boolean;
  trust: TrustLevel;
  sizeBytes: number;
  channel?: string;
  multiFmGraphics?: boolean;
  minTier?: PlanTier;
  supporterReleaseAt?: string;
  publicReleaseAt?: string;
  requiresProtectedDownload?: boolean;
  downloadUrl?: string;
  localSourceDir?: string;
  sha256?: string;
  supportUrl?: string;
  homepageUrl?: string;
  status: "available" | "coming_soon";
  screenshots: string[];
  audioDemos: AudioDemo[];
  changelog?: string;
  heroUrl?: string;
  iconUrl?: string;
  deltaPatches?: DeltaPatchStep[];
}

export interface DeltaPatchStep {
  fromVersion: string;
  toVersion: string;
  url: string;
  sizeBytes: number;
  sha256: string;
  imageCount: number;
}

export interface LauncherUpdateInfo {
  currentVersion: string;
  latestVersion: string;
  hasUpdate: boolean;
  downloadUrl?: string;
  sha256?: string;
  notes?: string;
  releaseDate?: string;
  mandatory?: boolean;
  minVersion?: string;
}

export interface ModUpdateInfo {
  modId: string;
  name: string;
  installedVersion: string;
  latestVersion: string;
  downloadUrl?: string;
  localSourceDir?: string;
  sha256?: string;
  sizeBytes?: number;
  fullSizeBytes?: number;
  deltaPatches?: DeltaPatchStep[];
  slug?: string;
  channel?: string;
  requiresProtectedDownload?: boolean;
  isDelta?: boolean;
}

export interface UpdateReport {
  checkedAt: string;
  online: boolean;
  launcher: LauncherUpdateInfo;
  modUpdates: ModUpdateInfo[];
}

export interface DiagnosticCheck {
  id: string;
  title: string;
  status: "ok" | "warn" | "error";
  detail: string;
  fixAction?: string | null;
}

export interface DiagnosticReport {
  checkedAt: string;
  overall: "healthy" | "warnings" | "issues";
  checks: DiagnosticCheck[];
  recentErrors: string[];
}

export interface CacheClearResult {
  removedFiles: number;
  freedBytes: number;
  cacheDir: string;
}

export interface SupportBundleResult {
  zipPath: string;
  parentDir: string;
  fileCount: number;
  sizeBytes: number;
  summaryText: string;
}

export interface LegalDocsBundle {
  terms: string;
  license: string;
  disclaimer: string;
  privacy: string;
  thirdParty: string;
}

export interface ProtectedDownloadInfo {
  downloadUrl: string;
  sha256?: string | null;
  version?: string | null;
}

export interface CfgEntry {
  section: string;
  key: string;
  value: string;
  description: string;
  settingType: string;
  defaultValue: string;
  options: string[];
}

export interface CfgDocument {
  path: string;
  exists: boolean;
  sections: Array<{
    name: string;
    entries: CfgEntry[];
  }>;
}

export interface DownloadProgress {
  modId: string;
  downloaded: number;
  total: number;
  percent: number;
  speedMbps: number;
  stage: string;
  speedLimited?: boolean;
}

export interface NewsItem {
  slug: string;
  title: string;
  summary: string;
  body?: string;
  titleEn?: string;
  summaryEn?: string;
  bodyEn?: string;
  category?: string;
  publishedAt: string;
}

export interface ExtrasStatus {
  performanceProfile: "Lite" | "Standard" | "Ultra";
  nihatFreq: number;
  realNameFixInstalled: boolean;
}

export type PlanTier = "free" | "supporter" | "pro" | "vip";

export interface UserEntitlements {
  planTier: PlanTier;
  rawPlanTier?: PlanTier | null;
  planExpiresAt?: string | null;
  planSource?: string | null;
  vipFreeVoiceUsed: boolean;
  vipSlotsUsed: number;
  vipSlotsMax: number;
  authorizedChannels: string[];
}

export interface RedeemCodeResult {
  ok: boolean;
  tier: PlanTier;
  planExpiresAt?: string | null;
  durationDays: number;
  message: string;
}

export interface AuthUser {
  id: number;
  email: string;
  displayName: string;
  role: string;
  discordUsername?: string;
  discordAvatar?: string;
  preferredLocale?: string;
  emailVerified: boolean;
}

export interface AuthSessionStatus {
  authenticated: boolean;
  offlineCached: boolean;
  user?: AuthUser | null;
  verificationRequired?: boolean;
  pendingEmail?: string | null;
}

export interface SaveBackupResult {
  count: number;
  skipped: number;
  zipPath: string;
  backupDir: string;
  sizeBytes: number;
}

export interface AutoSaveBackupEntry {
  id: string;
  fileName: string;
  careerName: string;
  createdAt: string;
  sizeBytes: number;
  sourceMtimeSecs: number;
  originalDir: string;
  backupPath: string;
}

export interface CreatorApplicationInput {
  creatorName: string;
  category: string;
  contactEmail: string;
  socialHandle: string;
  portfolioUrl: string;
  description: string;
}

export interface CreatorApplicationResult {
  id: number;
  status: string;
  createdAt: string;
}

export interface BugReportInput {
  reportType: "bug" | "player_request" | "suggestion";
  title: string;
  message: string;
  senderName: string;
  discordHandle: string;
  contactEmail: string;
  diagnosticsSummary: string;
  screenshotDataUrl?: string | null;
  screenshotFilename?: string | null;
}

export interface LocalModInspection {
  name: string;
  executesCode: boolean;
  verified: boolean;
}

export interface ManagerPhotoState {
  hasPhoto: boolean;
  enabled: boolean;
  customName: string;
  syncGameFaces: boolean;
  manualUid: number;
  detectedUid: number;
  detectedName: string;
  detectedClub: string;
  effectiveUid: number;
  gameFaceSynced: boolean;
  photoDataUrl: string | null;
  photoPath: string | null;
  gameDirConfigured: boolean;
}

export type StadiumKey = "kadikoy" | "rams_park" | "tupras" | "papara_park";
export type ExternalStadiumPriority = "FMReduxFirst" | "ExternalFirst";

export interface CustomStadiumMappings {
  version: number;
  clubMappings: Record<string, StadiumKey | string>;
  stadiumMappings: Record<string, StadiumKey | string>;
  disabledClubs: number[];
  disabledStadiums: string[];
}

export interface LastMatchIdsInfo {
  homeTeamId: number;
  awayTeamId: number;
  stadiumId: number;
  resolvedStadium: string;
  matchSource: string;
  updatedAtUtc: string;
}

export interface StadiumMappingsResponse {
  mappings: CustomStadiumMappings;
  fileExists: boolean;
  filePath: string;
  corruptError: string | null;
  externalStadiumPriority: ExternalStadiumPriority;
  cfgExists: boolean;
  pluginInstalled: boolean;
  gameDirConfigured: boolean;
  lastMatch?: LastMatchIdsInfo | null;
}

export interface CustomOrderItem {
  id: number;
  orderRef: string;
  orderType: string;
  title: string;
  summary?: string | null;
  status: "pending" | "in_progress" | "delivered" | string;
  modId?: string | null;
  version?: string | null;
  fileSizeBytes?: number | null;
  sha256?: string | null;
  downloadEndpoint?: string | null;
  licenseEndpoint?: string | null;
  requiresLicense: boolean;
  deliveredAt?: string | null;
  createdAt: string;
  notes?: string | null;
}

export interface ShowcasePhoto {
  url: string;
  captionTr: string;
  captionEn: string;
}

export interface ShowcaseAudioDemo {
  titleTr: string;
  titleEn: string;
  src: string;
  durationSec?: number;
}

export interface ShowcaseSlide {
  id: string;
  modId: string;
  tier: "free" | "early_access";
  accessBadgeTr: string;
  accessBadgeEn: string;
  titleTr: string;
  titleEn: string;
  subtitleTr: string;
  subtitleEn: string;
  highlightsTr: string[];
  highlightsEn: string[];
  photos: ShowcasePhoto[];
  audioDemos: ShowcaseAudioDemo[];
  xPostUrl?: string;
}

export interface ShowcaseManifest {
  schema: number;
  campaignId: string;
  badgeTr: string;
  badgeEn: string;
  titleTr: string;
  titleEn: string;
  publishedAt: string;
  slides: ShowcaseSlide[];
}
