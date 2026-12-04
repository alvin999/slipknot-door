<script lang="ts">
  import { t } from '$lib/i18n';
  import { updaterService } from '$lib/services/updaterService.svelte';

  function handleKeydown(e: KeyboardEvent) {
    if (!updaterService.isModalOpen) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      updaterService.closeModal();
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

{#if updaterService.isModalOpen}
  <div
    class="modal-backdrop"
    onclick={(e) => {
      if (e.target === e.currentTarget) updaterService.closeModal();
    }}
    onkeydown={(e) => {
      if (e.key === 'Escape' && e.target === e.currentTarget) updaterService.closeModal();
    }}
    role="dialog"
    aria-modal="true"
    aria-labelledby="updater-modal-title"
    tabindex="-1"
  >
    <div class="modal-card hairline-all">
      <header class="modal-header hairline-b">
        <div class="header-title-box">
          <span class="material-symbols-outlined update-icon">system_update_alt</span>
          <div>
            <h2 id="updater-modal-title" class="title font-headline">
              {t('updater.modalTitle')}
            </h2>
            <p class="subtitle font-mono">{t('updater.modalSubtitle')}</p>
          </div>
        </div>

        <button
          type="button"
          class="close-btn"
          onclick={() => updaterService.closeModal()}
          disabled={updaterService.status === 'downloading'}
          aria-label={t('updater.close')}
        >
          <span class="material-symbols-outlined">close</span>
        </button>
      </header>

      <div class="modal-body custom-scroll">
        <div class="version-compare hairline-all">
          <div class="version-cell">
            <span class="version-label font-mono">{t('updater.currentVersionLabel')}</span>
            <span class="version-value font-mono">
              v{updaterService.currentVersion || '—'}
            </span>
          </div>
          <span class="material-symbols-outlined arrow-icon">arrow_forward</span>
          <div class="version-cell">
            <span class="version-label font-mono">{t('updater.latestVersionLabel')}</span>
            <span class="version-value version-new font-mono">
              v{updaterService.latestVersion || '—'}
            </span>
          </div>
        </div>

        <div class="notes-section">
          <h3 class="notes-label font-mono">{t('updater.releaseNotesLabel')}</h3>
          <div class="notes-box hairline-all custom-scroll">
            {#if updaterService.releaseNotes}
              <pre class="notes-text">{updaterService.releaseNotes}</pre>
            {:else}
              <p class="notes-empty">{t('updater.noReleaseNotes')}</p>
            {/if}
          </div>
        </div>

        {#if updaterService.status === 'downloading'}
          <div class="progress-section">
            <div class="progress-header font-mono">
              <span>{t('updater.downloadingProgress', { percent: String(updaterService.progressPercent) })}</span>
            </div>
            <div class="progress-track">
              <div
                class="progress-fill"
                style="width: {updaterService.progressPercent}%"
              ></div>
            </div>
          </div>
        {:else if updaterService.status === 'ready'}
          <div class="status-banner status-ready hairline-all">
            <span class="material-symbols-outlined">check_circle</span>
            <span>{t('updater.readyToRestart')}</span>
          </div>
        {:else if updaterService.status === 'error' && updaterService.errorMessage}
          <div class="status-banner status-error hairline-all">
            <span class="material-symbols-outlined">error</span>
            <span class="error-detail">{updaterService.errorMessage}</span>
          </div>
        {/if}
      </div>

      <footer class="modal-footer hairline-t">
        <div class="footer-left">
          {#if updaterService.status === 'available'}
            <button
              type="button"
              class="btn-ghost font-mono"
              onclick={() => updaterService.skipCurrentVersion()}
            >
              {t('updater.skipVersion')}
            </button>
          {/if}
        </div>

        <div class="footer-actions">
          {#if updaterService.status === 'ready'}
            <button
              type="button"
              class="btn-primary"
              onclick={() => updaterService.restartApp()}
            >
              {t('updater.relaunchNow')}
            </button>
          {:else if updaterService.status === 'downloading'}
            <button type="button" class="btn-primary" disabled>
              {t('updater.downloadingProgress', { percent: String(updaterService.progressPercent) })}
            </button>
          {:else}
            <button
              type="button"
              class="btn-secondary"
              onclick={() => updaterService.closeModal()}
            >
              {t('updater.later')}
            </button>
            <button
              type="button"
              class="btn-primary"
              onclick={() => updaterService.downloadAndInstall()}
            >
              {updaterService.status === 'error' ? t('updater.retry') : t('updater.installNow')}
            </button>
          {/if}
        </div>
      </footer>
    </div>
  </div>
{/if}

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background-color: rgba(8, 9, 11, 0.82);
    backdrop-filter: blur(8px);
    -webkit-backdrop-filter: blur(8px);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 2200;
  }

  .modal-card {
    width: 520px;
    max-width: 92vw;
    max-height: 82vh;
    background-color: var(--surface-panel);
    border-radius: var(--radius-md);
    box-shadow: 0 20px 60px rgba(0, 0, 0, 0.85);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .modal-header {
    padding: 16px 20px;
    background-color: var(--surface-elevated);
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  .header-title-box {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .update-icon {
    font-size: 24px;
    color: var(--amber-highlight);
  }

  .title {
    margin: 0;
    font-size: 16px;
    color: var(--parchment-bright);
  }

  .subtitle {
    margin: 2px 0 0;
    font-size: 10px;
    letter-spacing: 0.08em;
    color: var(--parchment-dim);
  }

  .close-btn {
    background: transparent;
    border: none;
    color: var(--parchment-dim);
    cursor: pointer;
    padding: 4px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: var(--radius-xs);
  }

  .close-btn:hover:not(:disabled) {
    color: var(--parchment-bright);
    background-color: var(--surface-hover);
  }

  .close-btn:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .modal-body {
    padding: 18px 20px;
    display: flex;
    flex-direction: column;
    gap: 16px;
    overflow-y: auto;
  }

  .version-compare {
    display: flex;
    align-items: center;
    justify-content: space-around;
    padding: 12px 16px;
    background-color: var(--surface-elevated);
    border-radius: var(--radius-sm);
  }

  .version-cell {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
  }

  .version-label {
    font-size: 10px;
    text-transform: uppercase;
    color: var(--parchment-dim);
  }

  .version-value {
    font-size: 15px;
    color: var(--parchment-bright);
  }

  .version-new {
    color: var(--amber-highlight);
    font-weight: 600;
  }

  .arrow-icon {
    color: var(--parchment-dim);
    font-size: 18px;
  }

  .notes-section {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .notes-label {
    margin: 0;
    font-size: 11px;
    color: var(--parchment-muted);
    letter-spacing: 0.04em;
  }

  .notes-box {
    max-height: 200px;
    overflow-y: auto;
    padding: 12px;
    background-color: var(--surface-base);
    border-radius: var(--radius-sm);
  }

  .notes-text {
    margin: 0;
    white-space: pre-wrap;
    word-break: break-word;
    font-family: var(--font-body);
    font-size: 13px;
    line-height: 1.55;
    color: var(--parchment-bright);
  }

  .notes-empty {
    margin: 0;
    font-size: 13px;
    color: var(--parchment-dim);
  }

  .progress-section {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .progress-header {
    font-size: 11px;
    color: var(--parchment-muted);
  }

  .progress-track {
    height: 6px;
    width: 100%;
    background-color: var(--surface-base);
    border-radius: 999px;
    overflow: hidden;
  }

  .progress-fill {
    height: 100%;
    background-color: var(--amber-highlight);
    transition: width 0.15s ease-out;
  }

  .status-banner {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    font-size: 13px;
  }

  .status-ready {
    background-color: rgba(74, 222, 128, 0.1);
    color: var(--success-green);
  }

  .status-error {
    background-color: rgba(239, 68, 68, 0.1);
    color: var(--alert-red);
  }

  .error-detail {
    word-break: break-word;
  }

  .modal-footer {
    padding: 12px 20px;
    background-color: var(--surface-elevated);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .footer-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .btn-primary,
  .btn-secondary,
  .btn-ghost {
    padding: 7px 14px;
    border-radius: var(--radius-xs);
    font-size: 12px;
    cursor: pointer;
    border: 1px solid transparent;
  }

  .btn-primary {
    background-color: var(--primary-indigo);
    color: var(--parchment-bright);
  }

  .btn-primary:hover:not(:disabled) {
    filter: brightness(1.1);
  }

  .btn-primary:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  .btn-secondary {
    background-color: var(--surface-panel);
    border-color: var(--hairline-slate);
    color: var(--parchment-muted);
  }

  .btn-secondary:hover {
    color: var(--parchment-bright);
  }

  .btn-ghost {
    background: transparent;
    color: var(--parchment-dim);
    padding: 6px 8px;
  }

  .btn-ghost:hover {
    color: var(--parchment-muted);
  }
</style>
