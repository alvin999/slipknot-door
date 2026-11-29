<script lang="ts">
  import {
    IngestionService,
    type CameraMountInfo,
  } from "$lib/services/ingestionService";
  import { KeyVaultService } from "$lib/services/keyVaultService";
  import {
    ModelDiscoveryService,
    PROVIDER_DEFAULT_MODELS,
  } from "$lib/services/modelDiscoveryService";
  import type { AiProviderId } from "$lib/services/ai/types";
  import { aiPipeline } from "$lib/stores/aiPipeline.svelte";
  import type { AiScopePreferences } from "$lib/types/photo";
  import { photoLibrary } from "$lib/stores/photoLibrary.svelte";
  import { t, type TranslationKey } from "$lib/i18n";

  interface Props {
    cameraMounts: CameraMountInfo[];
    isScanningMounts: boolean;
    geminiKeyStatus: { exists: boolean; mode: string | null };
    groqKeyStatus?: { exists: boolean; mode: string | null };
    onRefreshMounts: () => void;
    onOpenVault: () => void;
    onLoadMount?: (mount: CameraMountInfo) => void;
    onAppendMount?: (mount: CameraMountInfo) => void;
    onRescanSingleMount?: (mount: CameraMountInfo) => void;
    onPickDirectory?: () => void;
    onGoToCatalog?: () => void;
    onGoToRetouch?: () => void;
  }

  let {
    cameraMounts = [],
    isScanningMounts = false,
    geminiKeyStatus,
    groqKeyStatus = { exists: false, mode: null },
    onRefreshMounts,
    onOpenVault,
    onLoadMount,
    onAppendMount,
    onRescanSingleMount,
    onPickDirectory,
    onGoToCatalog,
    onGoToRetouch,
  }: Props = $props();

  let showWebSandboxDetails = $state<boolean>(false);
  let showTroubleshoot = $state<boolean>(false);
  let isWebMode = $derived(!IngestionService.isTauri());
  let recentDirs = $derived(IngestionService.getRecentDirectories());

  function getProtocolBadge(mount: CameraMountInfo): string {
    if (mount.is_custom || mount.protocol === "custom") return "自訂路徑";
    if (mount.protocol === "mtp") return "MTP 相機";
    if (mount.protocol === "ptp") return "PTP 相機";
    if (mount.is_camera) return t("devices.tagDcim");
    return t("devices.tagExternalDisk");
  }

  const SCOPE_ITEMS: {
    key: keyof AiScopePreferences;
    labelKey: TranslationKey;
  }[] = [
    { key: "lutProfile", labelKey: "devices.scopeLutProfile" },
    { key: "tone", labelKey: "devices.scopeTone" },
    { key: "whiteBalance", labelKey: "devices.scopeWhiteBalance" },
    { key: "filmPhysics", labelKey: "devices.scopeFilmPhysics" },
    { key: "splitToning", labelKey: "devices.scopeSplitToning" },
    { key: "filmTexture", labelKey: "devices.scopeFilmTexture" },
    { key: "crop", labelKey: "devices.scopeCrop" },
    { key: "keystone", labelKey: "devices.scopeKeystone" },
  ];

  const DEVICE_PROVIDERS: { id: AiProviderId; label: string }[] = [
    { id: "gemini", label: "Google Gemini" },
    { id: "openai", label: "OpenAI" },
    { id: "anthropic", label: "Anthropic Claude" },
    { id: "groq", label: "Groq Cloud" },
    { id: "openrouter", label: "OpenRouter" },
    { id: "ollama", label: t("devices.ollamaLocal") },
  ];

  function getModelsForProvider(
    provider: string,
    currentId: string,
    visionOnly = false,
  ): { id: string; displayName: string }[] {
    const prov = (provider as AiProviderId) || "gemini";
    const raw = ModelDiscoveryService.getCachedModels(prov);
    const filtered = visionOnly ? raw.filter((m) => m.isVisionCapable) : raw;
    const cached = (filtered.length > 0 ? filtered : raw).map((m) => ({
      id: m.id,
      displayName: m.displayName || m.id,
    }));
    const fallback = visionOnly
      ? PROVIDER_DEFAULT_MODELS[prov]?.vision || "gemini-2.5-flash"
      : PROVIDER_DEFAULT_MODELS[prov]?.text || "llama-3.3-70b-versatile";
    const targetId = currentId || fallback;
    if (cached.some((m) => m.id === targetId)) return cached;
    return [{ id: targetId, displayName: targetId }, ...cached];
  }

  function formatVaultMode(status: {
    exists: boolean;
    mode: string | null;
  }): string {
    if (!status.exists) return t("devices.keyNotSet");
    if (status.mode === "password") return t("devices.keyModePassword");
    if (status.mode === "transparent") return t("devices.keyModeTransparent");
    return t("devices.keyModePlain");
  }
</script>

<div class="devices-viewport">
  <header class="devices-toolbar hairline-b font-mono">
    <div class="header-left">
      <span class="tool-title font-headline">{t("devices.headerTitle")}</span>
      <span class="counter-badge">{cameraMounts.length} CONNECTED</span>
    </div>
    <div class="header-right">
      <button
        type="button"
        class="tool-btn"
        onclick={onRefreshMounts}
        disabled={isScanningMounts}
      >
        <span
          class="material-symbols-outlined"
          class:spin={isScanningMounts}
          style="font-size: 15px;"
        >
          sync
        </span>
        <span
          >{isScanningMounts
            ? t("devices.scanning")
            : t("devices.rescanMounts")}</span
        >
      </button>
      <button type="button" class="tool-btn" onclick={onOpenVault}>
        <span class="material-symbols-outlined" style="font-size: 15px;"
          >vpn_key</span
        >
        <span>{t("devices.manageKeys")}</span>
      </button>
    </div>
  </header>

  <div class="devices-content custom-scroll">
    <div class="devices-deck max-w-4xl">
      <!-- WEB SANDBOX COMPACT BANNER (When running in browser/mobile without mounts) -->
      {#if isWebMode && cameraMounts.length === 0}
        <div class="web-compact-banner hairline-all font-mono">
          <div class="web-banner-top">
            <div class="web-banner-info">
              <span
                class="material-symbols-outlined"
                style="font-size: 18px; color: var(--amber-highlight);"
                >folder_open</span
              >
              <span>{t("devices.webSandboxBanner")}</span>
            </div>
            <div class="web-banner-actions">
              <button
                type="button"
                class="tool-btn subtle"
                onclick={() => (showWebSandboxDetails = !showWebSandboxDetails)}
              >
                {showWebSandboxDetails
                  ? t("devices.collapseHelp")
                  : t("devices.sandboxHelp")}
              </button>
              {#if onPickDirectory}
                <button
                  type="button"
                  class="archival-btn-primary compact-load"
                  onclick={onPickDirectory}
                >
                  {t("devices.openDir")}
                </button>
              {/if}
            </div>
          </div>
          {#if showWebSandboxDetails}
            <p class="web-banner-detail font-body">
              {@html t("devices.webSandboxDesc")}
            </p>
          {/if}
        </div>
      {/if}

      <!-- AI INFERENCE ENGINE, TEMPERATURE & GRANULAR SCOPE CARD -->
      <div class="status-section hairline-all">
        <div class="section-top font-mono">
          <div class="status-indicator-box">
            <span
              class="material-symbols-outlined"
              style="font-size: 18px; color: var(--amber-highlight);"
              >psychology</span
            >
            <span class="section-heading font-headline"
              >{t("devices.aiEngineHeading")}</span
            >
          </div>
          <span class="hint-pill">{t("devices.syncHint")}</span>
        </div>

        <div class="ai-settings-grid font-mono">
          <!-- Vision Engine + Temperature -->
          <div class="ai-setting-block hairline-all">
            <div class="setting-block-head">
              <span class="setting-title">{t("devices.visionEngineTitle")}</span
              >
              <span class="temp-badge"
                >Temp {aiPipeline.visionTemperature.toFixed(2)}</span
              >
            </div>
            <div class="provider-model-row">
              <select
                class="compact-select"
                value={aiPipeline.visionProvider}
                onchange={(e) => {
                  const prov =
                    (e.currentTarget.value as AiProviderId) || "gemini";
                  const fallback =
                    PROVIDER_DEFAULT_MODELS[prov]?.vision || "gemini-2.5-flash";
                  const list = getModelsForProvider(prov, fallback, true);
                  aiPipeline.setVisionEngineSelection(
                    prov,
                    list[0]?.id ?? fallback,
                  );
                }}
              >
                {#each DEVICE_PROVIDERS as p}
                  <option value={p.id}>{p.label}</option>
                {/each}
              </select>
              <select
                class="compact-select flex-1"
                value={aiPipeline.visionModelId}
                onchange={(e) =>
                  aiPipeline.setVisionEngineSelection(
                    aiPipeline.visionProvider,
                    e.currentTarget.value,
                  )}
              >
                {#each getModelsForProvider(aiPipeline.visionProvider, aiPipeline.visionModelId, true) as m}
                  <option value={m.id}>{m.displayName || m.id}</option>
                {/each}
              </select>
            </div>
            <div class="slider-control-row">
              <span class="slider-lbl">{t("devices.creativityLabel")}</span>
              <input
                type="range"
                min="0"
                max="1.2"
                step="0.05"
                value={aiPipeline.visionTemperature}
                oninput={(e) =>
                  aiPipeline.setVisionTemperature(
                    parseFloat(e.currentTarget.value),
                  )}
                class="amber-slider"
              />
            </div>
            <div class="preset-chip-row">
              <button
                type="button"
                class="preset-chip"
                class:active={Math.abs(aiPipeline.visionTemperature - 0.1) <
                  0.03}
                onclick={() => aiPipeline.setVisionTemperature(0.1)}
                >{t("devices.tempRealistic")}</button
              >
              <button
                type="button"
                class="preset-chip"
                class:active={Math.abs(aiPipeline.visionTemperature - 0.4) <
                  0.03}
                onclick={() => aiPipeline.setVisionTemperature(0.4)}
                >{t("devices.tempBalanced")}</button
              >
              <button
                type="button"
                class="preset-chip"
                class:active={Math.abs(aiPipeline.visionTemperature - 0.8) <
                  0.03}
                onclick={() => aiPipeline.setVisionTemperature(0.8)}
                >{t("devices.tempArtistic")}</button
              >
            </div>
          </div>

          <!-- Grading Strength & Pass 2 Critic -->
          <div class="ai-setting-block hairline-all">
            <div class="setting-block-head">
              <span class="setting-title">{t("devices.strengthTitle")}</span>
              <span class="temp-badge"
                >{t("devices.strengthBadge", {
                  pct: Math.round(aiPipeline.aiTuningStrength * 100),
                })}</span
              >
            </div>
            <div class="slider-control-row">
              <span class="slider-lbl">{t("devices.strengthLabel")}</span>
              <input
                type="range"
                min="0.4"
                max="1.5"
                step="0.05"
                value={aiPipeline.aiTuningStrength}
                oninput={(e) =>
                  aiPipeline.setAiTuningStrength(
                    parseFloat(e.currentTarget.value),
                  )}
                class="amber-slider"
              />
            </div>
            <div class="preset-chip-row">
              <button
                type="button"
                class="preset-chip"
                class:active={Math.abs(aiPipeline.aiTuningStrength - 0.7) <
                  0.03}
                onclick={() => aiPipeline.setAiTuningStrength(0.7)}
                >{t("devices.strengthRestrained")}</button
              >
              <button
                type="button"
                class="preset-chip"
                class:active={Math.abs(aiPipeline.aiTuningStrength - 1.0) <
                  0.03}
                onclick={() => aiPipeline.setAiTuningStrength(1.0)}
                >{t("devices.strengthStandard")}</button
              >
              <button
                type="button"
                class="preset-chip"
                class:active={Math.abs(aiPipeline.aiTuningStrength - 1.3) <
                  0.03}
                onclick={() => aiPipeline.setAiTuningStrength(1.3)}
                >{t("devices.strengthStrong")}</button
              >
            </div>

            <div class="critic-divider"></div>
            <div class="critic-toggle-row">
              <label class="critic-check-label">
                <input
                  type="checkbox"
                  checked={aiPipeline.criticEnabled}
                  onchange={(e) =>
                    aiPipeline.setCriticEnabled(e.currentTarget.checked)}
                />
                <span>{t("devices.enableCritic")}</span>
              </label>
              {#if aiPipeline.criticEnabled}
                <span class="temp-badge"
                  >Temp {aiPipeline.criticTemperature.toFixed(2)}</span
                >
              {/if}
            </div>
            {#if aiPipeline.criticEnabled}
              <div class="slider-control-row">
                <span class="slider-lbl">{t("devices.criticTempLabel")}</span>
                <input
                  type="range"
                  min="0"
                  max="0.8"
                  step="0.05"
                  value={aiPipeline.criticTemperature}
                  oninput={(e) =>
                    aiPipeline.setCriticTemperature(
                      parseFloat(e.currentTarget.value),
                    )}
                  class="amber-slider"
                />
              </div>
            {/if}
          </div>

          <!-- Copywriting Engine + Temperature -->
          <div class="ai-setting-block hairline-all">
            <div class="setting-block-head">
              <span class="setting-title">{t("devices.copyEngineTitle")}</span>
              <span class="temp-badge"
                >Temp {aiPipeline.copywritingTemperature.toFixed(2)}</span
              >
            </div>
            <div class="provider-model-row">
              <select
                class="compact-select"
                value={aiPipeline.copywritingProvider}
                onchange={(e) => {
                  const prov =
                    (e.currentTarget.value as AiProviderId) || "groq";
                  const fallback =
                    PROVIDER_DEFAULT_MODELS[prov]?.text ||
                    "llama-3.3-70b-versatile";
                  const list = getModelsForProvider(prov, fallback, false);
                  aiPipeline.setCopywritingEngineSelection(
                    prov,
                    list[0]?.id ?? fallback,
                  );
                }}
              >
                {#each DEVICE_PROVIDERS as p}
                  <option value={p.id}>{p.label}</option>
                {/each}
              </select>
              <select
                class="compact-select flex-1"
                value={aiPipeline.copywritingModelId}
                onchange={(e) =>
                  aiPipeline.setCopywritingEngineSelection(
                    aiPipeline.copywritingProvider,
                    e.currentTarget.value,
                  )}
              >
                {#each getModelsForProvider(aiPipeline.copywritingProvider, aiPipeline.copywritingModelId, false) as m}
                  <option value={m.id}>{m.displayName || m.id}</option>
                {/each}
              </select>
            </div>
            <div class="slider-control-row">
              <span class="slider-lbl">{t("devices.copyTempLabel")}</span>
              <input
                type="range"
                min="0"
                max="1.2"
                step="0.05"
                value={aiPipeline.copywritingTemperature}
                oninput={(e) =>
                  aiPipeline.setCopywritingTemperature(
                    parseFloat(e.currentTarget.value),
                  )}
                class="amber-slider"
              />
            </div>
          </div>

          <!-- Default Granular AI Scope -->
          <div class="ai-setting-block hairline-all">
            <div class="setting-block-head">
              <span class="setting-title">{t("devices.defaultScopeTitle")}</span
              >
              <span class="hint-sub">{t("devices.beforeRetouchHint")}</span>
            </div>
            <div class="scope-chip-grid">
              {#each SCOPE_ITEMS as item}
                {@const isChecked =
                  item.key === "splitToning"
                    ? (aiPipeline.aiScope.splitToning ??
                      aiPipeline.aiScope.filmPhysics)
                    : item.key === "filmTexture"
                      ? (aiPipeline.aiScope.filmTexture ??
                        aiPipeline.aiScope.filmPhysics)
                      : Boolean(aiPipeline.aiScope[item.key])}
                <button
                  type="button"
                  class="scope-toggle-chip"
                  class:active={isChecked}
                  onclick={() => aiPipeline.toggleAiScope(item.key)}
                >
                  <span class="scope-dot"></span>
                  <span>{t(item.labelKey)}</span>
                </button>
              {/each}
            </div>
            {#if aiPipeline.aiScope.crop}
              <label class="crop-lock-inline">
                <input
                  type="checkbox"
                  checked={Boolean(aiPipeline.aiScope.lockCropAspectRatio)}
                  onchange={() =>
                    aiPipeline.toggleAiScope("lockCropAspectRatio")}
                />
                <span>{t("devices.lockAspectRatio")}</span>
              </label>
            {/if}
          </div>
        </div>
      </div>

      <!-- KEY VAULT QUICK STATUS CARD (Gemini + Groq Dual Status) -->
      <div class="status-section hairline-all">
        <div class="section-top font-mono">
          <div class="status-indicator-box">
            <span
              class="material-symbols-outlined"
              style="font-size: 18px; color: var(--amber-highlight);">lock</span
            >
            <span class="section-heading font-headline"
              >{t("devices.vaultHeading")}</span
            >
          </div>
          <button
            type="button"
            class="tool-btn font-mono"
            onclick={onOpenVault}
          >
            {t("devices.manageVaultBtn")}
          </button>
        </div>

        <div class="vault-info-box font-mono">
          {#each DEVICE_PROVIDERS as prov}
            {#if prov.id === "ollama"}
              <div class="vault-row">
                <span class="vault-lbl">{prov.label}</span>
                <span class="vault-val"
                  >{t("devices.ollamaEndpoint", {
                    endpoint: KeyVaultService.getOllamaEndpoint(),
                  })}</span
                >
              </div>
            {:else}
              {@const st =
                prov.id === "gemini"
                  ? geminiKeyStatus
                  : prov.id === "groq"
                    ? groqKeyStatus
                    : KeyVaultService.getKeyStatus(prov.id)}
              <div class="vault-row">
                <span class="vault-lbl">{prov.label}</span>
                <span class={st.exists ? "vault-val green" : "vault-val dim"}>
                  {st.exists
                    ? t("devices.vaultConfigured", {
                        mode: formatVaultMode(st),
                      })
                    : t("devices.vaultUnconfigured")}
                </span>
              </div>
            {/if}
          {/each}
          <div class="vault-row">
            <span class="vault-lbl">{t("devices.securityLabel")}</span>
            <span class="vault-val">{t("devices.securityVal")}</span>
          </div>
        </div>
      </div>

      <!-- HARDWARE INGESTION STATUS CARD (Unified for Desktop & Web Dev Bridge) -->
      <div class="status-section hairline-all">
        <div class="section-top font-mono">
          <div class="status-indicator-box">
            <span class="live-dot" class:active={cameraMounts.length > 0}
            ></span>
            <span class="section-heading font-headline">
              {cameraMounts.length > 0
                ? t("devices.cameraMounted")
                : t("devices.cameraWaiting")}
            </span>
          </div>
          <div class="poll-controls">
            <label class="auto-poll-label font-mono">
              <input
                type="checkbox"
                checked={photoLibrary.autoPolling}
                onchange={(e) =>
                  photoLibrary.setAutoPolling(e.currentTarget.checked)}
              />
              <span>{t("devices.usbHotplugHint")}</span>
            </label>
            <label
              class="auto-poll-label font-mono"
              title="工作區空白時，偵測到新相機即自動載入"
            >
              <input
                type="checkbox"
                checked={photoLibrary.autoLoadNewCamera}
                onchange={(e) =>
                  photoLibrary.setAutoLoadNewCamera(e.currentTarget.checked)}
              />
              <span>空工作區自動載入</span>
            </label>
          </div>
        </div>

        {#if photoLibrary.lastDetectionReport}
          {@const rep = photoLibrary.lastDetectionReport}
          <div class="scan-diagnostic-bar font-mono">
            <span>
              最近偵測：檢查 {rep.checked_points} 個掛載點 · {rep.elapsed_ms} ms
              · 發現 {cameraMounts.length} 台裝置
            </span>
            {#if rep.notes && rep.notes.length > 0}
              <span class="diag-note">{rep.notes[0]}</span>
            {/if}
          </div>
        {/if}

        {#if cameraMounts.length > 0}
          <div class="mounts-list font-mono">
            {#each cameraMounts as mount}
              <div class="mount-item hairline-all">
                <div class="mount-icon-box">
                  <span class="material-symbols-outlined mount-icon">
                    {mount.is_camera ? "photo_camera" : "usb"}
                  </span>
                </div>
                <div class="mount-details">
                  <div class="mount-name-row">
                    <span class="mount-vol font-headline"
                      >{mount.volume_name}</span
                    >
                    <span class="mount-tag">{getProtocolBadge(mount)}</span>
                  </div>
                  <div class="mount-path-row font-mono truncate">
                    <span
                      >{t("devices.mountPath", {
                        path: mount.mount_path,
                      })}</span
                    >
                    {#if mount.dcim_path}
                      <span class="divider">|</span>
                      <span
                        >{t("devices.dcimPath", {
                          path: mount.dcim_path,
                        })}</span
                      >
                    {/if}
                  </div>
                </div>
                <div class="mount-action-box">
                  <div class="mount-count-pill font-mono">
                    <span class="num">{mount.file_count}</span>
                    <span class="lbl">FRAMES</span>
                  </div>
                  {#if onRescanSingleMount}
                    <button
                      type="button"
                      class="tool-btn subtle"
                      onclick={() => onRescanSingleMount?.(mount)}
                      disabled={isScanningMounts}
                      title="重新掃描此裝置張數"
                    >
                      <span
                        class="material-symbols-outlined"
                        style="font-size: 14px;">refresh</span
                      >
                    </button>
                  {/if}
                  {#if onAppendMount && photoLibrary.photoPlates.length > 0}
                    <button
                      type="button"
                      class="tool-btn"
                      onclick={() => onAppendMount?.(mount)}
                      title="追加至目前相卷"
                    >
                      <span
                        class="material-symbols-outlined"
                        style="font-size: 14px;">playlist_add</span
                      >
                      <span>追加</span>
                    </button>
                  {/if}
                  {#if onLoadMount}
                    <button
                      type="button"
                      class="archival-btn-primary compact-load"
                      onclick={() => onLoadMount?.(mount)}
                    >
                      <span
                        class="material-symbols-outlined"
                        style="font-size: 14px;">input</span
                      >
                      <span>{t("devices.loadPhotos")}</span>
                    </button>
                  {/if}
                  {#if mount.is_custom}
                    <button
                      type="button"
                      class="tool-btn subtle"
                      onclick={() =>
                        photoLibrary.unpinCustomCameraPath(mount.mount_path)}
                      title="移除此自訂相機路徑"
                    >
                      <span
                        class="material-symbols-outlined"
                        style="font-size: 14px;">delete_outline</span
                      >
                    </button>
                  {:else}
                    <button
                      type="button"
                      class="tool-btn subtle"
                      onclick={() =>
                        photoLibrary.toggleIgnoreMount(mount.mount_path, true)}
                      title="忽略此裝置提示"
                    >
                      <span
                        class="material-symbols-outlined"
                        style="font-size: 14px;">visibility_off</span
                      >
                    </button>
                  {/if}
                </div>
              </div>
            {/each}
          </div>
        {:else}
          <div class="empty-device-hint font-mono hairline-all">
            <span
              class="material-symbols-outlined"
              style="font-size: 32px; color: var(--parchment-dim);">cable</span
            >
            <div class="hint-text">
              <div class="hint-title">{t("devices.noCameraTitle")}</div>
              <div class="hint-desc">
                {t("devices.noCameraDesc")}
              </div>
            </div>
            <div class="empty-device-actions">
              <button
                type="button"
                class="archival-btn-secondary"
                onclick={onRefreshMounts}
                disabled={isScanningMounts}
              >
                {isScanningMounts
                  ? t("devices.scanning")
                  : t("devices.manualRescan")}
              </button>
              {#if onPickDirectory}
                <button
                  type="button"
                  class="tool-btn"
                  onclick={onPickDirectory}
                >
                  <span
                    class="material-symbols-outlined"
                    style="font-size: 14px;">folder_open</span
                  >
                  <span>手動載入目錄</span>
                </button>
              {/if}
              <button
                type="button"
                class="tool-btn subtle"
                onclick={() => (showTroubleshoot = !showTroubleshoot)}
              >
                {showTroubleshoot ? "收合排錯建議" : "接了相機卻沒出現？"}
              </button>
            </div>
          </div>

          {#if showTroubleshoot}
            <div class="troubleshoot-card hairline-all font-mono">
              <div class="troubleshoot-title">相機連線排錯與手動釘選</div>
              <ul class="troubleshoot-list">
                <li>
                  <strong>確認相機 USB 模式</strong>：請在相機選單將 USB
                  連線設為「Mass Storage (大容量儲存)」或「MTP」。
                </li>
                <li>
                  <strong>Linux GVFS / 檔案總管</strong>：若相機使用 MTP
                  模式，請先在系統檔案總管點開一次相機以觸發 GVFS
                  掛載，再按「重新偵測」。
                </li>
                <li>
                  <strong>若需使用手動目錄作為相機來源</strong
                  >：從下方「最近載入目錄」可直接釘選，之後重掃會自動追蹤該目錄。
                </li>
              </ul>
              {#if recentDirs.length > 0}
                <div class="pin-recent-row">
                  <span class="pin-lbl">釘選最近目錄為相機裝置：</span>
                  {#each recentDirs.slice(0, 3) as dir}
                    <button
                      type="button"
                      class="preset-chip"
                      onclick={() =>
                        photoLibrary.pinCustomCameraPath(dir.path, dir.name)}
                    >
                      + {dir.name}
                    </button>
                  {/each}
                </div>
              {/if}
            </div>
          {/if}
        {/if}

        {#if photoLibrary.ignoredMountPaths.length > 0}
          <div class="ignored-mounts-bar font-mono">
            <span>已忽略 {photoLibrary.ignoredMountPaths.length} 個裝置：</span>
            {#each photoLibrary.ignoredMountPaths as ignoredPath}
              <button
                type="button"
                class="preset-chip"
                onclick={() =>
                  photoLibrary.toggleIgnoreMount(ignoredPath, false)}
                title="點擊恢復顯示"
              >
                恢復 {ignoredPath.split("/").pop() || ignoredPath}
              </button>
            {/each}
          </div>
        {/if}
      </div>
    </div>
  </div>
</div>

<style>
  .devices-viewport {
    display: flex;
    flex-direction: column;
    height: 100%;
    width: 100%;
    background-color: var(--canvas-base);
    overflow: hidden;
  }

  .devices-toolbar {
    height: 48px;
    background-color: var(--surface-panel);
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 16px;
    flex-shrink: 0;
  }

  .header-left,
  .header-right {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .tool-title {
    font-size: 14px;
    font-weight: 600;
    color: var(--parchment-bright);
    letter-spacing: 0.05em;
  }

  .counter-badge {
    font-size: 11px;
    background-color: var(--surface-elevated);
    color: var(--parchment-dim);
    padding: 2px 8px;
    border-radius: var(--radius-xs);
    border: 1px solid var(--hairline-slate);
  }

  .tool-btn {
    background-color: var(--surface-elevated);
    border: 1px solid var(--hairline-slate);
    color: var(--parchment-muted);
    font-family: inherit;
    font-size: 11px;
    padding: 5px 12px;
    border-radius: var(--radius-xs);
    cursor: pointer;
    display: flex;
    align-items: center;
    gap: 6px;
    transition: all 0.15s ease;
  }

  .tool-btn:hover {
    background-color: var(--surface-overlay);
    color: var(--parchment-bright);
  }

  .devices-content {
    flex: 1;
    overflow-y: auto;
    overflow-x: hidden;
    width: 100%;
    box-sizing: border-box;
    padding: 24px;
  }

  .devices-deck {
    width: 100%;
    max-width: 900px;
    min-width: 0;
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    gap: 20px;
  }

  .status-section {
    background-color: var(--surface-panel);
    border-radius: var(--radius-md);
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 16px;
    min-width: 0;
    max-width: 100%;
    box-sizing: border-box;
  }

  .section-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
  }

  .status-indicator-box {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }

  .live-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background-color: var(--parchment-dim);
    flex-shrink: 0;
  }

  .live-dot.active {
    background-color: #4ade80;
    box-shadow: 0 0 8px rgba(74, 222, 128, 0.5);
  }

  .section-heading {
    font-size: 16px;
    color: var(--parchment-bright);
    overflow-wrap: break-word;
  }

  .auto-poll-label {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    color: var(--parchment-muted);
    cursor: pointer;
  }

  .mounts-list {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .mount-item {
    background-color: var(--surface-elevated);
    border-radius: var(--radius-sm);
    padding: 12px 16px;
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .mount-icon-box {
    width: 36px;
    height: 36px;
    border-radius: var(--radius-xs);
    background-color: var(--canvas-base);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .mount-icon {
    font-size: 20px;
    color: var(--amber-highlight);
  }

  .mount-details {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }

  .mount-name-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .mount-vol {
    font-size: 14px;
    color: var(--parchment-bright);
  }

  .mount-tag {
    font-size: 10px;
    background-color: var(--canvas-base);
    color: var(--parchment-dim);
    padding: 1px 6px;
    border-radius: var(--radius-xs);
  }

  .mount-path-row {
    font-size: 11px;
    color: var(--parchment-dim);
    display: flex;
    gap: 6px;
  }

  .mount-count-pill {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
  }

  .mount-count-pill .num {
    font-size: 16px;
    font-weight: 600;
    color: var(--amber-highlight);
  }

  .mount-count-pill .lbl {
    font-size: 9px;
    color: var(--parchment-dim);
  }

  .mount-action-box {
    display: flex;
    align-items: center;
    gap: 16px;
  }

  .compact-load {
    padding: 6px 12px;
    font-size: 11px;
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .empty-device-hint {
    background-color: var(--surface-elevated);
    border-radius: var(--radius-sm);
    padding: 24px;
    display: flex;
    align-items: center;
    gap: 16px;
  }

  .hint-text {
    flex: 1;
  }

  .hint-title {
    font-size: 13px;
    font-weight: 600;
    color: var(--parchment-bright);
    margin-bottom: 4px;
  }

  .hint-desc {
    font-size: 11px;
    color: var(--parchment-muted);
    line-height: 1.5;
  }

  .vault-info-box {
    background-color: var(--surface-elevated);
    border-radius: var(--radius-sm);
    padding: 12px 16px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .vault-row {
    display: flex;
    justify-content: space-between;
    font-size: 11px;
  }

  .vault-lbl {
    color: var(--parchment-dim);
  }

  .vault-val {
    max-width: 100%;
    overflow-wrap: anywhere;
    word-break: break-word;
  }

  .vault-val.green {
    color: #4ade80;
  }

  .vault-val.dim {
    color: var(--parchment-dim);
  }

  .spin {
    animation: spin 1s linear infinite;
  }

  @keyframes spin {
    from {
      transform: rotate(0deg);
    }
    to {
      transform: rotate(360deg);
    }
  }

  .truncate {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* Web Compact Banner */
  .web-compact-banner {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px 14px;
    background: rgba(212, 163, 115, 0.06);
    border-radius: 6px;
    border-color: rgba(212, 163, 115, 0.25);
  }

  .web-banner-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
  }

  .web-banner-info {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: var(--parchment);
    min-width: 0;
    flex: 1 1 200px;
  }

  .web-banner-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .tool-btn.subtle {
    background: transparent;
    border-color: var(--hairline-slate);
    font-size: 11px;
    padding: 5px 10px;
  }

  .web-banner-detail {
    margin: 0;
    font-size: 12px;
    line-height: 1.55;
    color: var(--parchment-muted);
    padding-top: 6px;
    border-top: 1px solid rgba(255, 255, 255, 0.06);
    overflow-wrap: anywhere;
    word-break: break-word;
  }

  .web-banner-detail :global(code) {
    color: var(--amber-highlight);
    background: rgba(0, 0, 0, 0.35);
    padding: 1px 5px;
    border-radius: 3px;
  }

  /* AI Settings Card */
  .hint-pill {
    font-size: 10px;
    padding: 2px 8px;
    border-radius: 999px;
    background: rgba(212, 163, 115, 0.12);
    border: 1px solid rgba(212, 163, 115, 0.35);
    color: var(--amber-highlight);
  }

  .ai-settings-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }

  .ai-setting-block {
    background: var(--surface-panel);
    padding: 12px 14px;
    border-radius: 6px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
    max-width: 100%;
    box-sizing: border-box;
  }

  .setting-block-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 6px 8px;
  }

  .setting-title {
    font-size: 12px;
    font-weight: 600;
    color: var(--parchment);
  }

  .temp-badge {
    font-size: 11px;
    color: var(--amber-highlight);
    background: rgba(212, 163, 115, 0.1);
    border: 1px solid rgba(212, 163, 115, 0.25);
    padding: 1px 7px;
    border-radius: 4px;
  }

  .hint-sub {
    font-size: 10px;
    color: var(--parchment-dim);
  }

  .provider-model-row {
    display: flex;
    gap: 8px;
    align-items: center;
  }

  .compact-select {
    background: var(--surface-canvas);
    border: 1px solid var(--hairline-slate);
    color: var(--parchment);
    font-family: inherit;
    font-size: 11px;
    padding: 6px 8px;
    border-radius: 4px;
    outline: none;
    min-width: 0;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    box-sizing: border-box;
  }

  .compact-select:focus {
    border-color: var(--amber-highlight);
  }

  .flex-1 {
    flex: 1;
  }

  .slider-control-row {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .slider-lbl {
    font-size: 11px;
    color: var(--parchment-dim);
  }

  .amber-slider {
    width: 100%;
    accent-color: var(--amber-highlight);
    cursor: pointer;
    height: 4px;
  }

  .preset-chip-row {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }

  .preset-chip {
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--hairline-slate);
    color: var(--parchment-muted);
    font-family: inherit;
    font-size: 10px;
    padding: 4px 8px;
    border-radius: 4px;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .preset-chip:hover {
    color: var(--parchment);
    border-color: rgba(212, 163, 115, 0.45);
  }

  .preset-chip.active {
    background: rgba(212, 163, 115, 0.16);
    border-color: var(--amber-highlight);
    color: var(--amber-highlight);
    font-weight: 600;
  }

  .critic-divider {
    height: 1px;
    background: rgba(255, 255, 255, 0.06);
    margin: 2px 0;
  }

  .critic-toggle-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 6px 8px;
  }

  .critic-check-label {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 11px;
    color: var(--parchment);
    cursor: pointer;
  }

  .critic-check-label input {
    accent-color: var(--amber-highlight);
  }

  .scope-chip-grid {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .scope-toggle-chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 5px 9px;
    border-radius: 999px;
    border: 1px solid var(--hairline-slate);
    background: rgba(255, 255, 255, 0.03);
    color: var(--parchment-dim);
    font-family: inherit;
    font-size: 11px;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .scope-toggle-chip .scope-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: rgba(255, 255, 255, 0.25);
  }

  .scope-toggle-chip.active {
    background: rgba(212, 163, 115, 0.14);
    border-color: rgba(212, 163, 115, 0.5);
    color: var(--parchment);
  }

  .scope-toggle-chip.active .scope-dot {
    background: var(--amber-highlight);
    box-shadow: 0 0 6px var(--amber-highlight);
  }

  .crop-lock-inline {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 11px;
    color: var(--parchment-muted);
    padding-top: 6px;
    border-top: 1px solid rgba(255, 255, 255, 0.06);
    cursor: pointer;
  }

  .crop-lock-inline input {
    accent-color: var(--amber-highlight);
  }

  @media (max-width: 768px) {
    .devices-toolbar {
      padding: 10px 14px;
      height: auto;
      min-height: 46px;
      flex-wrap: wrap;
      gap: 8px;
    }

    .header-left {
      flex: 1 1 auto;
      gap: 8px;
      min-width: 0;
    }

    .header-right {
      flex-wrap: wrap;
      gap: 8px;
    }

    .tool-title {
      font-size: 12px;
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
    }

    .counter-badge {
      flex-shrink: 0;
      white-space: nowrap;
    }

    .devices-content {
      padding: 12px 12px calc(84px + env(safe-area-inset-bottom, 0px));
    }

    .devices-deck {
      gap: 12px;
    }

    .status-section {
      padding: 14px;
      gap: 12px;
    }

    .section-top {
      flex-wrap: wrap;
      gap: 8px;
    }

    .section-heading {
      font-size: 14px;
    }

    .ai-settings-grid {
      grid-template-columns: 1fr;
    }

    .provider-model-row {
      flex-direction: column;
      align-items: stretch;
    }

    .provider-model-row .compact-select,
    .provider-model-row .compact-select.flex-1 {
      width: 100%;
      flex: none;
    }

    .vault-row {
      flex-direction: column;
      align-items: flex-start;
      gap: 3px;
    }

    .mount-item {
      flex-direction: column;
      align-items: stretch;
      gap: 10px;
      padding: 12px;
    }

    .mount-action-box {
      justify-content: space-between;
      width: 100%;
    }

    .empty-device-hint {
      flex-direction: column;
      align-items: flex-start;
      padding: 16px;
      gap: 12px;
    }
  }

  .poll-controls {
    display: flex;
    align-items: center;
    gap: 14px;
    flex-wrap: wrap;
  }

  .scan-diagnostic-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 8px;
    padding: 7px 10px;
    font-size: 11px;
    color: var(--parchment-muted);
    background: rgba(255, 255, 255, 0.025);
    border-radius: 4px;
  }

  .diag-note {
    color: var(--parchment-dim);
  }

  .empty-device-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .troubleshoot-card {
    padding: 12px 14px;
    background: rgba(255, 184, 77, 0.05);
    border-color: rgba(255, 184, 77, 0.25);
    border-radius: 6px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    font-size: 11px;
  }

  .troubleshoot-title {
    font-weight: 600;
    color: var(--amber-highlight);
  }

  .troubleshoot-list {
    margin: 0;
    padding-left: 18px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    color: var(--parchment-muted);
  }

  .pin-recent-row,
  .ignored-mounts-bar {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    font-size: 11px;
    color: var(--parchment-dim);
  }
</style>
