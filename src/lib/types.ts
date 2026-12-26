export type NavSection =
  | "home"
  | "chat"
  | "files"
  | "vigilance"
  | "system"
  | "ollama"
  | "optimizer"
  | "automations"
  | "history"
  | "version"
  | "settings";

export interface AppOverview {
  name: string;
  version: string;
  platform: string;
  arch: string;
  counts: {
    conversations: number;
    messages: number;
    audit_entries: number;
    authorized_folders: number;
    backups: number;
    db_size_bytes: number;
  };
  settings: Record<string, string>;
}

export interface ProviderConfig {
  id: string;
  kind: string;
  name: string;
  base_url: string;
  is_enabled: boolean;
  is_default: boolean;
  updated_at: string;
}

export interface ModelCapabilities {
  vision: boolean;
  tools: boolean;
  thinking: boolean;
  completion: boolean;
  context_length: number | null;
  parameter_size: string | null;
  quantization: string | null;
  family: string | null;
}

export interface ModelInfo {
  id: string;
  name: string;
  provider_id: string;
  provider_kind: string;
  size_bytes: number | null;
  modified_at: string | null;
  available: boolean;
  loaded: boolean;
  vram_bytes: number | null;
  capabilities: ModelCapabilities;
}

export interface ProviderStatus {
  provider_id: string;
  kind: string;
  name: string;
  base_url: string;
  installed: boolean | null;
  running: boolean;
  reachable: boolean;
  version: string | null;
  model_count: number;
  error: string | null;
  checked_at: string;
}

export interface ExternalProviderDescriptor {
  kind: string;
  display_name: string;
  status: string;
  description: string;
  supports_streaming: boolean;
  supports_tools: boolean;
}

export interface DiscoveryResponse {
  statuses: ProviderStatus[];
  models: ModelInfo[];
  external_adapters: ExternalProviderDescriptor[];
}

export interface ChatProject {
  id: string;
  name: string;
  description: string;
  created_at: string;
  updated_at: string;
  conversation_count: number;
}

export interface ProjectFolder {
  id: string;
  project_id: string;
  name: string;
  created_at: string;
  updated_at: string;
  conversation_count: number;
}

export interface ConversationRecord {
  id: string;
  title: string;
  provider_id: string;
  model_id: string;
  system_prompt: string;
  project_id: string | null;
  folder_id: string | null;
  created_at: string;
  updated_at: string;
  message_count: number;
}

export interface FolderAccessRequestRecord {
  id: string;
  conversation_id: string;
  reason: string;
  requested_paths: string[];
  approved_paths: string[];
  denied_paths: string[];
  status: "pending" | "resolved";
  created_at: string;
  resolved_at: string | null;
}

export interface MessageRecord {
  id: string;
  conversation_id: string;
  role: "user" | "assistant" | "system";
  kind: "response" | "plan" | "proposal" | "action_proposal" | "execution" | "error";
  content: string;
  model_id: string | null;
  eval_count: number | null;
  duration_ms: number | null;
  created_at: string;
}

export interface ChatStreamChunk {
  conversation_id: string;
  delta: string;
  done: boolean;
  eval_count: number | null;
  duration_ms: number | null;
  model: string;
}

export interface AuthorizedFolder {
  id: string;
  path: string;
  label: string;
  read_only: boolean;
  created_at: string;
}

export interface FileEntry {
  name: string;
  path: string;
  is_dir: boolean;
  size_bytes: number;
  modified_epoch: number | null;
  extension: string | null;
}

export interface FileReadResult {
  path: string;
  content: string;
  size_bytes: number;
  truncated: boolean;
  untrusted_warning: boolean;
  injection_signals: string[];
}

export interface ProjectAnalysis {
  root_path: string;
  total_files: number;
  total_dirs: number;
  total_size_bytes: number;
  languages: Record<string, number>;
  manifests: string[];
}

export type RiskLevel = "low" | "medium" | "high" | "critical";

export interface PendingAuthorization {
  id: string;
  tool: string;
  action: string;
  target_path: string;
  summary: string;
  consequences: string[];
  diff_preview: string | null;
  risk_level: RiskLevel;
  requires_enhanced_confirm: boolean;
  operation_hash: string;
  params_json: string;
  created_at: string;
  expires_at: string;
  approved: boolean;
  folder_ids?: string[];
  allow_session_remember?: boolean;
  screenshot_base64?: string | null;
  preview_meta?: Record<string, unknown> | null;
}

export interface AiWriteRequestEvent {
  conversation_id: string;
  file_path: string;
  content: string;
  auth: PendingAuthorization;
}

export interface AiActionRequestEvent {
  conversation_id: string;
  kind: "write" | "mkdir" | "move" | "delete" | "batch_move" | "batch_copy";
  file_path: string;
  destination_path?: string | null;
  sources?: string[] | null;
  create_destination_dir?: boolean | null;
  content?: string | null;
  auth: PendingAuthorization;
}

export interface ChatExecutionTrace {
  conversation_id: string;
  model_id: string;
  capability_check_ms: number;
  prompt_build_ms: number;
  model_tool_call_ms: number;
  authorization_ms: number;
  execution_ms: number;
  tool_return_ms: number;
  model_followup_ms: number;
  total_ms: number;
  llm_calls: number;
  retries: number;
  thinking_chars: number;
  tools_used: string[];
  files_processed: number;
  batched: boolean;
  scope_grant_reused: boolean;
  think_suppressed: boolean;
  kv_cache_preserved: boolean;
  short_circuited_final_llm: boolean;
  system_prompt_chars: number;
  history_messages_sent: number;
  pending_user_confirmations?: number;
}

export interface ToolPermission {
  tool_name: string;
  mode: "ask" | "allow" | "deny";
  updated_at: string;
}

export interface AuditLogEntry {
  id: string;
  timestamp: string;
  actor: string;
  tool: string;
  action: string;
  target_path: string | null;
  operation_hash: string;
  risk_level: string;
  status: string;
  summary: string;
  detail_json: string | null;
  backup_id: string | null;
}

export interface BackupRecord {
  id: string;
  audit_id: string | null;
  original_path: string;
  backup_path: string;
  sha256: string;
  size_bytes: number;
  created_at: string;
  restored_at: string | null;
}

export interface CpuMetrics {
  brand: string;
  core_count: number;
  usage_percent: number;
  frequency_mhz: number | null;
  temperature_c: number | null;
}

export interface GpuMetrics {
  name: string;
  usage_percent: number | null;
  vram_used_bytes: number | null;
  vram_total_bytes: number | null;
  vram_usage_percent: number | null;
  temperature_c: number | null;
  power_watts: number | null;
  clock_mhz: number | null;
  driver_version: string | null;
  source: string;
}

export interface MemoryMetrics {
  used_bytes: number;
  available_bytes: number;
  total_bytes: number;
  swap_used_bytes: number;
  swap_total_bytes: number;
  usage_percent: number;
  temperature_c: number | null;
}

export interface SystemAlert {
  component: "cpu" | "ram" | "gpu";
  metric: "usage" | "temperature" | "vram";
  value: number;
  threshold: number;
  severity: "warning" | "critical";
  title: string;
  message: string;
  timestamp: string;
}

export interface DiskMetrics {
  name: string;
  mount_point: string;
  file_system: string;
  total_bytes: number;
  available_bytes: number;
  usage_percent: number;
  is_removable: boolean;
}

export interface ProcessEntry {
  pid: number;
  name: string;
  cpu_percent: number;
  memory_bytes: number;
}

export interface SoftwareSummary {
  os_name: string;
  os_version: string;
  kernel_version: string;
  host_name: string;
  uptime_seconds: number;
  startup_items: string[];
  installed_apps_count: number | null;
  installed_apps_sample: string[];
  note: string;
}

export interface SystemSnapshot {
  timestamp: string;
  platform: string;
  cpu: CpuMetrics;
  gpus: GpuMetrics[];
  memory: MemoryMetrics;
  disks: DiskMetrics[];
  top_processes: ProcessEntry[];
  process_count: number;
  software: SoftwareSummary;
}

export interface OptimizerFixAction {
  action_id: string;
  label: string;
  target: string | null;
  description: string;
}

export interface OptimizerFixResult {
  action_id: string;
  summary: string;
  freed_bytes: number;
  items_affected: number;
}

export interface OptimizationFinding {
  id: string;
  category: "confirmed" | "possible" | "general";
  severity: "high" | "medium" | "low";
  title: string;
  diagnosis: string;
  evidence: string;
  proposed_change: string;
  expected_benefit: string;
  risks: string;
  reversible: boolean;
  requires_authorization: boolean;
  fix_action: OptimizerFixAction | null;
}

export interface AutomationStep {
  action:
    | "optimizer_scan"
    | "clean_temp_safe"
    | "notify"
    | "ai_prompt"
    | "start_ollama"
    | "save_system_report"
    | "open_url";
  param: string;
  sound_mode?: "default" | "off" | "custom";
  sound_path?: string | null;
}

export interface OllamaPullProgress {
  model: string;
  status: string;
  completed: number;
  total: number;
  percent: number | null;
  done: boolean;
  paused: boolean;
  cancelled: boolean;
  error: string | null;
}

export interface LhmStatus {
  installed: boolean;
  running: boolean;
  exe_path: string | null;
  download_url: string;
}

export interface PlaySoundEvent {
  mode: "default" | "off" | "custom";
  path?: string | null;
}

export interface AutomationDefinition {
  id: string;
  name: string;
  description: string;
  trigger_spec: string;
  steps_json: string;
  enabled: boolean;
  status: string;
  created_at: string;
  last_run_at: string | null;
  last_result: string | null;
}

export interface AutomationRunResult {
  automation_id: string;
  name: string;
  ok: boolean;
  summary: string;
  step_outputs: string[];
}

export interface AutomationCapabilityInfo {
  version_target: string;
  execution_enabled: boolean;
  supported_triggers: string[];
  supported_actions: string[];
  security_requirement: string;
  definitions: AutomationDefinition[];
}

export interface ChangelogEntry {
  version: string;
  date: string;
  notes: string;
}

export interface VersionInfo {
  app_name: string;
  current_version: string;
  platform: string;
  arch: string;
  channel: string;
  endpoint: string;
  pubkey_configured: boolean;
  changelog: ChangelogEntry[];
}

export interface UpdateCheckResult {
  current_version: string;
  status: "up_to_date" | "update_available" | "not_configured" | "unreachable";
  next_version: string | null;
  release_date: string | null;
  release_notes: string | null;
  can_install_in_app: boolean;
  endpoint: string;
  checked_at: string;
  message: string;
}

export interface UpdateProgressEvent {
  stage: "downloading" | "installing" | "ready";
  downloaded: number;
  total: number | null;
  percent: number | null;
}

export interface UpdateInstallResult {
  installed_version: string;
  requires_restart: boolean;
  message: string;
}

// --- v0.5.0 Types ---
export interface ChatStatusEvent {
  conversation_id: string;
  turn_id: string;
  stage: string;
  model: string;
}

export interface ChatDoneEvent {
  conversation_id: string;
  turn_id: string;
  message: MessageRecord;
}

export interface ChatCancelledEvent {
  conversation_id: string;
  turn_id?: string | null;
}

export interface ChatActivityEvent {
  id: string;
  conversation_id: string;
  message_id: string | null;
  turn_id: string;
  kind: "tool" | "web_search" | "web_fetch" | "browser_action" | "extension" | "guardian" | "process" | string;
  title: string;
  detail: string;
  target: string | null;
  status: "running" | "executed" | "pending" | "denied" | "error" | string;
  duration_ms: number | null;
  created_at: string;
}

export interface VigilanceSample {
  id: number;
  timestamp: string;
  cpu_pct: number;
  cpu_temp: number | null;
  ram_pct: number;
  ram_temp: number | null;
  gpu_pct: number | null;
  gpu_vram_pct: number | null;
  gpu_temp: number | null;
}

export interface VigilanceSpike {
  id: string;
  timestamp: string;
  component: string;
  metric: string;
  peak_value: number;
  baseline_value: number;
  severity: "info" | "warning" | "critical" | string;
  top_processes_json: string;
  summary: string;
}

export interface VigilancePattern {
  id: string;
  kind: string;
  severity: "info" | "warning" | "critical" | string;
  title: string;
  diagnosis: string;
  evidence: string;
  recommendation: string;
}

export interface VigilanceReport {
  enabled: boolean;
  sample_count: number;
  spike_count: number;
  recent_samples: VigilanceSample[];
  recent_spikes: VigilanceSpike[];
  patterns: VigilancePattern[];
  summary: string;
}

export interface ThermalSensorInfo {
  hardware: string;
  name: string;
  value_c: number;
  kind: "cpu" | "ram" | "other" | string;
}

export interface OnlineCatalogModel {
  slug: string;
  name: string;
  description: string;
  tags: string[];
}

export interface HotkeyConflictReport {
  normalized: string;
  conflicts: string[];
}

export interface DiscoveredBrowserProfile {
  browser_kind: string;
  browser_name: string;
  exe_path: string | null;
  profile_id: string;
  profile_name: string;
  profile_path: string;
  is_managed: boolean;
}

export interface AuthorizedBrowserProfile {
  id: string;
  browser_kind: string;
  browser_name: string;
  profile_id: string;
  profile_name: string;
  profile_path: string;
  is_managed: boolean;
  can_read: boolean;
  can_interact: boolean;
  can_extensions: boolean;
  can_optimize: boolean;
  created_at: string;
}

export interface BrowserAccessRequestRecord {
  id: string;
  conversation_id: string;
  browser_kind: string;
  profile_id: string;
  profile_name: string;
  profile_path: string;
  requested_scopes: string[];
  reason: string;
  status: "pending" | "approved" | "denied" | string;
  created_at: string;
  resolved_at: string | null;
}

export interface BrowserExtensionInfo {
  id: string;
  name: string;
  version: string;
  description: string;
  permissions: string[];
  size_bytes: number;
  path: string;
}

export interface BrowserOptimizationReport {
  profile_path: string;
  cache_bytes: number;
  code_cache_bytes: number;
  gpu_cache_bytes: number;
  service_worker_bytes: number;
  total_reclaimable_bytes: number;
  extensions_count: number;
  heavy_extensions: BrowserExtensionInfo[];
  recommendations: string[];
}

export interface BridgeStatus {
  running: boolean;
  port: number;
  pairing_token: string;
  extension_connected: boolean;
  extension_dir_hint: string;
}

export interface BrowserActionRequestEvent {
  conversation_id: string;
  turn_id: string;
  profile_path: string;
  browser_kind: string;
  action: string;
  url: string;
  selector: string;
  text: string;
  auth: PendingAuthorization;
}

