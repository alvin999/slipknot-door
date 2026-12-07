/**
 * Tauri 桌面版自動更新服務（Svelte 5 Runes）
 *
 * 設計考量（Design Rationale）:
 * 1. 雙模隔離：在 Web / PWA 環境下完全靜默，不載入或呼叫任何 Tauri Updater / Process 外掛。
 * 2. 延遲與靜默背景檢查：啟動時延遲檢查，離線或端點尚未就緒時僅記錄警告，不干擾使用者修圖流程。
 * 3. Toast → Modal 漸進通知：背景發現新版本時先以持久 Toast 提示，點擊「查看更新」後再展開完整視窗。
 */

import { t } from '#lib/i18n';
import { toastStore } from '#lib/stores/toastStore.svelte';

export type UpdaterStatus =
  | 'idle'
  | 'checking'
  | 'available'
  | 'downloading'
  | 'ready'
  | 'up-to-date'
  | 'error';

const SKIPPED_VERSION_KEY = 'slipknot_updater_skipped_version';

type TauriUpdateHandle = Awaited<ReturnType<(typeof import('@tauri-apps/plugin-updater'))['check']>>;

class UpdaterService {
  public isTauri = $state(false);
  public status = $state<UpdaterStatus>('idle');
  public currentVersion = $state<string>('');
  public latestVersion = $state<string>('');
  public releaseNotes = $state<string>('');
  public errorMessage = $state<string>('');
  public downloadedBytes = $state<number>(0);
  public totalBytes = $state<number | null>(null);
  public isModalOpen = $state<boolean>(false);

  public progressPercent = $derived.by(() => {
    if (!this.totalBytes || this.totalBytes <= 0) return 0;
    return Math.min(100, Math.round((this.downloadedBytes / this.totalBytes) * 100));
  });

  private initialized = false;
  private pendingUpdate: TauriUpdateHandle = null;
  private startupTimer: ReturnType<typeof setTimeout> | null = null;

  private detectTauri(): boolean {
    if (typeof window === 'undefined') return false;
    return '__TAURI_INTERNALS__' in window || '__TAURI__' in window;
  }

  /**
   * 初始化更新服務並排程啟動後的靜默檢查（僅限 Tauri 桌面環境）
   */
  public init(delayMs = 3500): () => void {
    this.isTauri = this.detectTauri();
    if (!this.isTauri || this.initialized) {
      return () => {};
    }
    this.initialized = true;

    void this.loadCurrentVersion();

    this.startupTimer = setTimeout(() => {
      void this.checkForUpdates({ silent: true });
    }, delayMs);

    return () => {
      if (this.startupTimer) {
        clearTimeout(this.startupTimer);
        this.startupTimer = null;
      }
    };
  }

  public async loadCurrentVersion(): Promise<string> {
    if (!this.detectTauri()) return '';
    if (this.currentVersion) return this.currentVersion;
    try {
      const { getVersion } = await import('@tauri-apps/api/app');
      this.currentVersion = await getVersion();
      return this.currentVersion;
    } catch (err) {
      console.warn('[Updater] 無法讀取目前版本號：', err);
      return '';
    }
  }

  private getSkippedVersion(): string | null {
    if (typeof localStorage === 'undefined') return null;
    return localStorage.getItem(SKIPPED_VERSION_KEY);
  }

  /**
   * 僅保留 Changelog 區段，過濾 Release body 附帶的跨平台安裝說明
   */
  private formatReleaseNotes(rawBody?: string | null): string {
    if (!rawBody) return '';
    return rawBody
      .split(/\r?\n(?=## 📦)/)[0]
      .replace(/\r?\n---\s*$/, '')
      .trim();
  }

  /**
   * 檢查是否有新版本
   * @param options.silent true 代表背景靜默檢查（忽略已略過版本與網路錯誤提示）
   */
  public async checkForUpdates(options: { silent?: boolean } = {}): Promise<boolean> {
    const { silent = false } = options;
    if (!this.detectTauri()) return false;
    if (this.status === 'checking' || this.status === 'downloading') return false;

    this.status = 'checking';
    this.errorMessage = '';

    try {
      await this.loadCurrentVersion();
      const { check } = await import('@tauri-apps/plugin-updater');
      const update = await check();

      if (!update) {
        this.pendingUpdate = null;
        this.status = silent ? 'idle' : 'up-to-date';
        if (!silent) {
          toastStore.show(t('updater.upToDateToast', { version: this.currentVersion || '-' }), 'success');
        }
        return false;
      }

      if (silent && this.getSkippedVersion() === update.version) {
        this.status = 'idle';
        return false;
      }

      this.pendingUpdate = update;
      this.latestVersion = update.version;
      this.releaseNotes = this.formatReleaseNotes(update.body);
      this.status = 'available';

      if (silent) {
        toastStore.show(
          t('updater.availableToast', { version: update.version }),
          'info',
          0,
          {
            label: t('updater.viewUpdate'),
            onClick: () => {
              this.isModalOpen = true;
            },
          },
        );
      } else {
        this.isModalOpen = true;
      }

      return true;
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      if (silent) {
        console.warn('[Updater] 背景檢查更新失敗（已靜默忽略）：', msg);
        this.status = 'idle';
      } else {
        this.errorMessage = msg;
        this.status = 'error';
        toastStore.show(t('updater.checkFailedToast'), 'error');
      }
      return false;
    }
  }

  /**
   * 下載並安裝已偵測到的更新包
   */
  public async downloadAndInstall(): Promise<void> {
    if (!this.pendingUpdate || this.status === 'downloading') return;

    this.status = 'downloading';
    this.downloadedBytes = 0;
    this.totalBytes = null;
    this.errorMessage = '';

    try {
      await this.pendingUpdate.downloadAndInstall((event) => {
        switch (event.event) {
          case 'Started':
            this.totalBytes = event.data.contentLength ?? null;
            break;
          case 'Progress':
            this.downloadedBytes += event.data.chunkLength;
            break;
          case 'Finished':
            if (this.totalBytes) {
              this.downloadedBytes = this.totalBytes;
            }
            break;
        }
      });

      this.status = 'ready';
    } catch (err) {
      this.errorMessage = err instanceof Error ? err.message : String(err);
      this.status = 'error';
    }
  }

  /**
   * 完成安裝後重新啟動應用程式
   */
  public async restartApp(): Promise<void> {
    if (!this.detectTauri()) return;
    const { relaunch } = await import('@tauri-apps/plugin-process');
    await relaunch();
  }

  /**
   * 略過目前偵測到的版本，不再於啟動時提示
   */
  public skipCurrentVersion(): void {
    if (this.latestVersion && typeof localStorage !== 'undefined') {
      localStorage.setItem(SKIPPED_VERSION_KEY, this.latestVersion);
    }
    this.isModalOpen = false;
    this.status = 'idle';
  }

  public openModal(): void {
    this.isModalOpen = true;
  }

  public closeModal(): void {
    if (this.status === 'downloading') return;
    this.isModalOpen = false;
  }
}

export const updaterService = new UpdaterService();
