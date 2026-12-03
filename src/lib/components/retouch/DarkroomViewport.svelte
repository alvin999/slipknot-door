<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { t } from "$lib/i18n";
  import {
    darkroomState,
    type DiffMode,
  } from "$lib/stores/darkroomState.svelte";
  import {
    photoLibrary,
    type PhotoPlateItem,
  } from "$lib/stores/photoLibrary.svelte";
  import { aiPipeline } from "$lib/stores/aiPipeline.svelte";
  import { WebglLutRenderer } from "$lib/services/webglLutRenderer";
  import {
    HSL_BAND_KEYS,
    createDefaultHslAdjustments,
    type HslAdjustments,
  } from "$lib/types/photo";
  import { getTargetAspectRatio } from "$lib/utils/cropGeometry";

  interface Props {
    activePhoto?: PhotoPlateItem | null;
    photos?: PhotoPlateItem[];
    activeQueue?: PhotoPlateItem[];
    exportNotice?: string;
    monochrome?: boolean;
    exposure?: number;
    highlights?: number;
    contrast?: number;
    shadows?: number;
    blacks?: number;
    colorTemp?: number;
    tint?: number;
    vibrance?: number;
    lutIntensity?: number;
    clarity?: number;
    sharpness?: number;
    colorDensity?: number;
    shadowHue?: number;
    shadowTintAmount?: number;
    highlightHue?: number;
    highlightTintAmount?: number;
    halation?: number;
    grainAmount?: number;
    vignette?: number;
    hsl?: HslAdjustments;
    cropX?: number;
    cropY?: number;
    cropWidth?: number;
    cropHeight?: number;
    cropRotation?: number;
    keystoneV?: number;
    keystoneH?: number;
    cropAspectRatio?: any;
    flipH?: boolean;
    flipV?: boolean;
    isCropMode?: boolean;
    aiCropRationale?: string;
    diffMode?: DiffMode;
    splitPosition?: number;
    showABComparison?: boolean;
    previewHoverProfileId?: string | null;
    hasApiKey?: boolean;
    isAiAnalyzing?: boolean;
    isBatchAiRunning?: boolean;
    batchProgress?: {
      current: number;
      total: number;
      countdown: number;
    } | null;
    aiSceneTitle?: string;
    aiTerminalLogs?: string[];
    hasAiBaseline?: boolean;
    isModifiedFromAi?: boolean;
    isMobileDrawerOpen?: boolean;
    onRestoreAiTuning?: () => void;
    onOpenAiDrawer?: () => void;
    onOpenVault?: () => void;
    onSelectPhoto: (p: PhotoPlateItem) => void;
    onOpenQuickExport?: () => void;
    onGoToCatalog?: () => void;
    onPickDirectory?: () => void;
    onPickGallery?: () => void;
    onRefreshMounts?: () => void;
    onResetCropState?: () => void;
    onSyncCropToActivePhoto?: () => void;
  }

  let {
    activePhoto: propsActivePhoto = null,
    photos: propsPhotos = [],
    activeQueue: propsActiveQueue = [],
    exportNotice = "",
    monochrome: propsMonochrome,
    exposure: propsExposure,
    highlights: propsHighlights,
    contrast: propsContrast,
    shadows: propsShadows,
    blacks: propsBlacks,
    colorTemp: propsColorTemp,
    tint: propsTint,
    vibrance: propsVibrance,
    lutIntensity: propsLutIntensity,
    clarity: propsClarity,
    sharpness: propsSharpness,
    colorDensity: propsColorDensity,
    shadowHue: propsShadowHue,
    shadowTintAmount: propsShadowTintAmount,
    highlightHue: propsHighlightHue,
    highlightTintAmount: propsHighlightTintAmount,
    halation: propsHalation,
    grainAmount: propsGrainAmount,
    vignette: propsVignette,
    hsl: propsHsl,
    cropX: propsCropX,
    cropY: propsCropY,
    cropWidth: propsCropWidth,
    cropHeight: propsCropHeight,
    cropRotation: propsCropRotation,
    keystoneV: propsKeystoneV,
    keystoneH: propsKeystoneH,
    cropAspectRatio: propsCropAspectRatio,
    flipH: propsFlipH,
    flipV: propsFlipV,
    isCropMode: propsIsCropMode,
    aiCropRationale: propsAiCropRationale,
    diffMode: propsDiffMode,
    splitPosition: propsSplitPosition,
    showABComparison: propsShowABComparison,
    previewHoverProfileId: propsPreviewHoverProfileId,
    hasApiKey = false,
    isAiAnalyzing: propsIsAiAnalyzing,
    isBatchAiRunning: propsIsBatchAiRunning,
    batchProgress: propsBatchProgress,
    aiSceneTitle: propsAiSceneTitle,
    aiTerminalLogs: propsAiTerminalLogs,
    hasAiBaseline = false,
    isModifiedFromAi = false,
    isMobileDrawerOpen = false,
    onRestoreAiTuning,
    onOpenAiDrawer,
    onOpenVault,
    onSelectPhoto,
    onOpenQuickExport,
    onGoToCatalog,
    onPickDirectory,
    onPickGallery,
    onRefreshMounts,
    onResetCropState,
    onSyncCropToActivePhoto,
  }: Props = $props();

  const activePhoto = $derived(propsActivePhoto ?? photoLibrary.activePhoto);
  const activeQueue = $derived(
    propsActiveQueue && propsActiveQueue.length > 0
      ? propsActiveQueue
      : propsPhotos && propsPhotos.length > 0
        ? propsPhotos
        : photoLibrary.activeQueue.length > 0
          ? photoLibrary.activeQueue
          : photoLibrary.photoPlates,
  );
  const flaggedCount = $derived(
    activeQueue.filter((p) => p.flagged).length || photoLibrary.flaggedCount,
  );
  const activeQueueIndex = $derived(
    activePhoto ? activeQueue.findIndex((p) => p.id === activePhoto.id) : -1,
  );
  let isMobileStripCollapsed = $state(false);

  /**
   * 切換目前主畫布相片的挑選書籤狀態；若取消選取後該相片離開佇列，自動補位鄰近相片
   */
  function toggleActivePhotoFlag(event?: MouseEvent): void {
    if (event) event.stopPropagation();
    if (!activePhoto) return;
    const prevIdx = activeQueueIndex;
    photoLibrary.togglePhotoFlag(activePhoto);

    const nextQueue =
      propsPhotos && propsPhotos.length > 0
        ? propsPhotos
        : photoLibrary.activeQueue.length > 0
          ? photoLibrary.activeQueue
          : photoLibrary.photoPlates;

    if (
      nextQueue.length > 0 &&
      !nextQueue.some((p) => p.id === activePhoto.id)
    ) {
      const fallbackIdx = Math.min(Math.max(0, prevIdx), nextQueue.length - 1);
      onSelectPhoto(nextQueue[fallbackIdx]);
    }
  }
  const isLoadingPhotos = $derived(photoLibrary.isLoadingPhotos);
  const isScanningMounts = $derived(photoLibrary.isScanningMounts);

  // AI 執行狀態與即時進度膠囊資料解析
  const currentIsAiAnalyzing = $derived(
    propsIsAiAnalyzing ?? aiPipeline.isAiAnalyzing,
  );
  const currentIsBatchAiRunning = $derived(
    propsIsBatchAiRunning ?? aiPipeline.isBatchAiRunning,
  );
  const currentBatchProgress = $derived(
    propsBatchProgress ?? aiPipeline.batchProgress,
  );
  const currentAiSceneTitle = $derived(
    propsAiSceneTitle ?? aiPipeline.aiSceneTitle,
  );
  const currentAiLogs = $derived(
    propsAiTerminalLogs ?? aiPipeline.aiTerminalLogs,
  );

  function formatProfileShortName(profileId?: string): string {
    if (!profileId) return t("darkroom.profileOriginal");
    if (profileId === "Profile_00_StandardNatural") return t("darkroom.profileStandard");
    const match = profileId.match(/^Profile_\d+_(.+)$/);
    return match ? match[1] : profileId;
  }

  function extractLatestLogSnippet(logs: string[]): string {
    if (!logs || logs.length === 0) return "";
    const last = logs[logs.length - 1] || "";
    const firstLine = last.split("\n")[0].trim();
    if (!firstLine || /^-+$/.test(firstLine)) return "";
    return firstLine.replace(/^>\s*(\[[^\]]+\]\s*)?/, "").trim();
  }

  const mobileAiPill = $derived.by(() => {
    const snippet = extractLatestLogSnippet(currentAiLogs);
    const analyzingPhoto = aiPipeline.analyzingPhoto;
    const analyzingThumb =
      analyzingPhoto?.gradedThumbnail || analyzingPhoto?.thumbnail || "";
    const phase = aiPipeline.analyzingPhase;
    const isTwoPhase = aiPipeline.isTwoPhaseActive;
    const phaseBadge = isTwoPhase
      ? phase === "pass2_critic"
        ? "P2"
        : "P1"
      : "AI";
    const phaseShortText = isTwoPhase
      ? phase === "pass2_critic"
        ? "P2/2 審美精修"
        : phase === "pass1_geometry"
          ? "P1/2 幾何構圖"
          : "P1/2 視覺調色"
      : phase === "pass1_geometry"
        ? "幾何構圖"
        : "AI 顯影中";
    const isViewingDifferent = Boolean(
      analyzingPhoto && activePhoto?.id !== analyzingPhoto.id,
    );

    if (currentIsBatchAiRunning) {
      const cur = currentBatchProgress?.current || 1;
      const tot = currentBatchProgress?.total || 1;
      const pct = Math.min(100, Math.round((cur / Math.max(1, tot)) * 100));
      if (
        currentBatchProgress?.countdown &&
        currentBatchProgress.countdown > 0
      ) {
        return {
          status: "batch" as const,
          icon: "hourglass_top",
          text: t("darkroom.batchCooldown", { cur, tot, sec: currentBatchProgress.countdown }),
          progressPct: pct,
          analyzingThumb,
          phaseBadge: `${currentBatchProgress.countdown}s`,
          isViewingDifferent,
          isPhase2: false,
        };
      }
      return {
        status: "batch" as const,
        icon: "auto_mode",
        text: analyzingPhoto
          ? `${cur}/${tot} ${phaseShortText} · #${analyzingPhoto.frameNo}`
          : t("darkroom.batchDeveloping", { cur, tot, snippet: snippet || t("darkroom.aiAnalyzingDefault") }),
        progressPct: pct,
        analyzingThumb,
        phaseBadge,
        isViewingDifferent,
        isPhase2: phase === "pass2_critic",
      };
    }

    if (currentIsAiAnalyzing) {
      return {
        status: "running" as const,
        icon: "progress_activity",
        text: analyzingPhoto
          ? `${phaseShortText} · #${analyzingPhoto.frameNo}`
          : snippet || t("darkroom.aiScanning"),
        progressPct: isTwoPhase ? (phase === "pass2_critic" ? 85 : 48) : null,
        analyzingThumb,
        phaseBadge,
        isViewingDifferent,
        isPhase2: phase === "pass2_critic",
      };
    }

    const sceneLabel =
      activePhoto?.aiDecision?.scene_title ||
      activePhoto?.aiDecision?.scene_type ||
      currentAiSceneTitle ||
      (activePhoto?.sceneTag && activePhoto.sceneTag !== "本機相簿幀"
        ? activePhoto.sceneTag
        : "");

    if (sceneLabel || activePhoto?.aiTuningSnapshot) {
      const profLabel = formatProfileShortName(activePhoto?.appliedProfile);
      return {
        status: "done" as const,
        icon: "auto_awesome",
        text: `${sceneLabel || t("darkroom.aiDeveloped")} · ${profLabel}`,
        progressPct: null,
        analyzingThumb: "",
        phaseBadge: "",
        isViewingDifferent: false,
        isPhase2: false,
      };
    }

    return {
      status: "idle" as const,
      icon: "auto_awesome",
      text: t("darkroom.idleHint"),
      progressPct: null,
      analyzingThumb: "",
      phaseBadge: "",
      isViewingDifferent: false,
      isPhase2: false,
    };
  });

  // 行動端點選 AI 辨識標題膠囊時，就地展開詳細分析卡片（避免開啟整個抽屜後還要上滑）
  let isMobileAiDetailOpen = $state<boolean>(false);

  const mobileAiDetail = $derived.by(() => {
    const sceneTitle =
      activePhoto?.aiDecision?.scene_title ||
      activePhoto?.aiDecision?.scene_type ||
      currentAiSceneTitle ||
      (activePhoto?.sceneTag && activePhoto.sceneTag !== "本機相簿幀"
        ? activePhoto.sceneTag
        : "") ||
      t("darkroom.aiDeveloped");
    const recommendedMood =
      activePhoto?.aiDecision?.recommended_mood ||
      aiPipeline.aiRecommendedMood ||
      "";
    const profileLabel = formatProfileShortName(activePhoto?.appliedProfile);
    const styleInsight =
      activePhoto?.aiDecision?.style_insight ||
      aiPipeline.aiStyleInsight ||
      "";
    const cropRationale =
      activePhoto?.aiDecision?.crop_rationale ||
      propsAiCropRationale ||
      darkroomState.aiCropRationale ||
      "";
    const visionTags =
      activePhoto?.aiDecision?.tags &&
      activePhoto.aiDecision.tags.length > 0
        ? activePhoto.aiDecision.tags
        : aiPipeline.aiVisionTags || [];

    return {
      sceneTitle,
      recommendedMood,
      profileLabel,
      styleInsight,
      cropRationale,
      visionTags,
    };
  });

  $effect(() => {
    const _photoId = activePhoto?.id;
    const _drawerOpen = isMobileDrawerOpen;
    const _status = mobileAiPill.status;
    if (_drawerOpen || _status !== "done") {
      isMobileAiDetailOpen = false;
    }
    void _photoId;
  });

  $effect(() => {
    const _photoId = activePhoto?.id;
    untrack(() => {
      isMobileAiDetailOpen = false;
    });
    void _photoId;
  });

  function handleMobileAiPillClick(): void {
    if (mobileAiPill.status === "done") {
      isMobileAiDetailOpen = !isMobileAiDetailOpen;
      return;
    }
    onOpenAiDrawer?.();
  }

  // 參數解析：優先使用傳入的 prop，若未傳入則使用 darkroomState
  const currentMonochrome = $derived(
    propsMonochrome ?? darkroomState.monochrome,
  );
  const currentExposure = $derived(propsExposure ?? darkroomState.exposure);
  const currentHighlights = $derived(
    propsHighlights ?? darkroomState.highlights,
  );
  const currentContrast = $derived(propsContrast ?? darkroomState.contrast);
  const currentShadows = $derived(propsShadows ?? darkroomState.shadows);
  const currentBlacks = $derived(propsBlacks ?? darkroomState.blacks);
  const currentColorTemp = $derived(propsColorTemp ?? darkroomState.colorTemp);
  const currentTint = $derived(propsTint ?? darkroomState.tint);
  const currentVibrance = $derived(propsVibrance ?? darkroomState.vibrance);
  const currentLutIntensity = $derived(
    propsLutIntensity ?? darkroomState.lutIntensity,
  );
  const currentClarity = $derived(propsClarity ?? darkroomState.clarity);
  const currentSharpness = $derived(propsSharpness ?? darkroomState.sharpness);
  const currentColorDensity = $derived(
    propsColorDensity ?? darkroomState.colorDensity,
  );
  const currentShadowHue = $derived(propsShadowHue ?? darkroomState.shadowHue);
  const currentShadowTintAmount = $derived(
    propsShadowTintAmount ?? darkroomState.shadowTintAmount,
  );
  const currentHighlightHue = $derived(
    propsHighlightHue ?? darkroomState.highlightHue,
  );
  const currentHighlightTintAmount = $derived(
    propsHighlightTintAmount ?? darkroomState.highlightTintAmount,
  );
  const currentHalation = $derived(propsHalation ?? darkroomState.halation);
  const currentGrainAmount = $derived(
    propsGrainAmount ?? darkroomState.grainAmount,
  );
  const currentVignette = $derived(propsVignette ?? darkroomState.vignette);
  const currentHsl = $derived(propsHsl ?? darkroomState.hsl);

  const currentCropX = $derived(propsCropX ?? darkroomState.cropX);
  const currentCropY = $derived(propsCropY ?? darkroomState.cropY);
  const currentCropWidth = $derived(propsCropWidth ?? darkroomState.cropWidth);
  const currentCropHeight = $derived(
    propsCropHeight ?? darkroomState.cropHeight,
  );
  const currentCropRotation = $derived(
    propsCropRotation ?? darkroomState.cropRotation,
  );
  const currentKeystoneV = $derived(propsKeystoneV ?? darkroomState.keystoneV);
  const currentKeystoneH = $derived(propsKeystoneH ?? darkroomState.keystoneH);
  const currentCropAspectRatio = $derived(
    propsCropAspectRatio ?? darkroomState.cropAspectRatio,
  );
  const currentFlipH = $derived(propsFlipH ?? darkroomState.flipH);
  const currentFlipV = $derived(propsFlipV ?? darkroomState.flipV);
  const currentIsCropMode = $derived(
    propsIsCropMode ?? darkroomState.isCropMode,
  );
  const currentAiCropRationale = $derived(
    propsAiCropRationale ?? darkroomState.aiCropRationale,
  );

  // ── 桌面端畫布自由縮放與平移檢視 (Zoom & Pan) ──
  let desktopZoom = $state<number>(1.0);
  let panOffsetX = $state<number>(0);
  let panOffsetY = $state<number>(0);
  let isPanningCanvas = $state<boolean>(false);
  let panStartX = 0;
  let panStartY = 0;
  let initialPanX = 0;
  let initialPanY = 0;

  function resetDesktopZoom() {
    desktopZoom = 1.0;
    panOffsetX = 0;
    panOffsetY = 0;
    isPanningCanvas = false;
  }

  function handleCanvasWheel(e: WheelEvent) {
    if (currentIsCropMode || darkroomState.isDraggingSplit) return;
    e.preventDefault();
    const zoomFactor = e.deltaY < 0 ? 1.15 : 0.88;
    let next = Math.max(1.0, Math.min(4.0, desktopZoom * zoomFactor));
    if (next <= 1.03) {
      next = 1.0;
      panOffsetX = 0;
      panOffsetY = 0;
    }
    desktopZoom = parseFloat(next.toFixed(2));
  }

  function toggleDesktopZoom() {
    if (currentIsCropMode || darkroomState.isDraggingSplit) return;
    if (desktopZoom > 1.05) {
      resetDesktopZoom();
    } else {
      desktopZoom = 2.0;
    }
  }

  // 裁切手柄初始位置記憶（防突跳）
  let cropDragStartX = 0;
  let cropDragStartY = 0;
  let cropInitialBox = { x: 0, y: 0, width: 1, height: 1 };

  // 組合幾何變換樣式（包含 3D 透視梯形校正 Keystone V/H、翻轉與旋轉）
  const viewportImageTransform = $derived.by(() => {
    const flipX = currentFlipH ? -1 : 1;
    const flipY = currentFlipV ? -1 : 1;
    const rot = currentCropRotation;
    const kv = currentKeystoneV;
    const kh = currentKeystoneH;
    const zoom = isMobileZoomed ? 1.8 : desktopZoom;
    const pan =
      desktopZoom > 1.0 ? `translate(${panOffsetX}px, ${panOffsetY}px) ` : "";

    if (!kv && !kh) {
      return `${pan}scaleX(${flipX}) scaleY(${flipY}) rotate(${rot}deg) scale(${zoom})`;
    }

    // 垂直透視校正：負 rotateX 使頂部往觀察者拉近（拉寬）、底部遠離（縮窄），補償仰拍產生的上窄下寬
    return `${pan}perspective(1000px) rotateX(${-kv}deg) rotateY(${kh}deg) scaleX(${flipX}) scaleY(${flipY}) rotate(${rot}deg) scale(${zoom})`;
  });

  const currentDiffMode = $derived(propsDiffMode ?? darkroomState.diffMode);
  const currentSplitPosition = $derived(
    propsSplitPosition ?? darkroomState.splitPosition,
  );
  const currentShowABComparison = $derived(
    propsShowABComparison ?? darkroomState.showABComparison,
  );
  const currentHoverProfile = $derived(
    propsPreviewHoverProfileId ?? darkroomState.previewHoverProfileId,
  );

  // DOM 參考與 WebGL 2.0 狀態
  let canvasContainerRef = $state<HTMLDivElement | null>(null);
  let rightPaneRef = $state<HTMLDivElement | null>(null);
  let mediaFrameRef = $state<HTMLDivElement | null>(null);
  let stripScrollRef = $state<HTMLDivElement | null>(null);
  let rightPaneSize = $state<{ width: number; height: number }>({ width: 0, height: 0 });
  let imgNaturalRatio = $state<number>(1.5);

  $effect(() => {
    const el = rightPaneRef;
    if (!el || typeof ResizeObserver === "undefined") return;
    const updateSize = () => {
      rightPaneSize = { width: el.clientWidth, height: el.clientHeight };
    };
    updateSize();
    const ro = new ResizeObserver(updateSize);
    ro.observe(el);
    return () => ro.disconnect();
  });

  const mediaFrameLayout = $derived.by(() => {
    const pw = rightPaneSize.width;
    const ph = rightPaneSize.height;
    const ratio = imgNaturalRatio > 0.05 ? imgNaturalRatio : 1.5;
    if (pw <= 0 || ph <= 0) {
      return { width: 0, height: 0, availW: 0, availH: 0 };
    }
    const availW = pw * (currentDiffMode === "sideBySide" ? 0.94 : 0.95);
    const availH = ph * (currentDiffMode === "sideBySide" ? 0.86 : 0.88);
    let fw = availW;
    let fh = fw / ratio;
    if (fh > availH) {
      fh = availH;
      fw = fh * ratio;
    }
    return {
      width: Math.max(1, Math.round(fw)),
      height: Math.max(1, Math.round(fh)),
      availW,
      availH,
    };
  });

  const hasSubFrameCrop = $derived(
    currentCropWidth < 0.999 ||
      currentCropHeight < 0.999 ||
      currentCropX > 0.001 ||
      currentCropY > 0.001,
  );

  const cropPreviewStyle = $derived.by(() => {
    if (currentIsCropMode || !hasSubFrameCrop) {
      return { clipPath: "none", transform: "none" };
    }
    const top = (currentCropY * 100).toFixed(3);
    const right = (Math.max(0, 1 - currentCropX - currentCropWidth) * 100).toFixed(3);
    const bottom = (Math.max(0, 1 - currentCropY - currentCropHeight) * 100).toFixed(3);
    const left = (currentCropX * 100).toFixed(3);

    const { width: fw, height: fh, availW, availH } = mediaFrameLayout;
    let scaleCrop = 1;
    if (fw > 0 && fh > 0 && availW > 0 && availH > 0) {
      scaleCrop = Math.min(
        availW / Math.max(1, currentCropWidth * fw),
        availH / Math.max(1, currentCropHeight * fh),
      );
    } else {
      scaleCrop = Math.min(1 / Math.max(0.08, currentCropWidth), 1 / Math.max(0.08, currentCropHeight));
    }
    const cx = currentCropX + currentCropWidth / 2;
    const cy = currentCropY + currentCropHeight / 2;
    const dxPct = ((0.5 - cx) * 100).toFixed(3);
    const dyPct = ((0.5 - cy) * 100).toFixed(3);

    return {
      clipPath: `inset(${top}% ${right}% ${bottom}% ${left}%)`,
      transform: `scale(${scaleCrop.toFixed(4)}) translate(${dxPct}%, ${dyPct}%)`,
    };
  });

  // 底部膠卷切換相片時自動平滑滾動至置中視角 (Auto Scroll Into View)
  $effect(() => {
    const currentId = activePhoto?.id;
    if (currentId && stripScrollRef) {
      setTimeout(() => {
        const activeCard = stripScrollRef?.querySelector(
          ".film-frame-card.selected",
        ) as HTMLElement | null;
        if (activeCard) {
          activeCard.scrollIntoView({
            behavior: "smooth",
            block: "nearest",
            inline: "center",
          });
        }
      }, 50);
    }
  });
  let webglCanvas = $state<HTMLCanvasElement | null>(null);
  let sourceImgElement = $state<HTMLImageElement | null>(null);
  let webglRenderer: WebglLutRenderer | null = null;
  let currentBoundCanvas: HTMLCanvasElement | null = null;
  let lastBoundImageSrc = "";
  let hasRenderedFirstFrame = $state<boolean>(false);
  let isWebglActive = $state<boolean>(false);
  let isExifSlateOpen = $state<boolean>(false);

  // ── 行動端觸控手勢 (Mobile Touch Gestures: Swipe & Double-Tap Zoom) ──
  let touchStartX = 0;
  let touchStartY = 0;
  let touchStartTime = 0;
  let lastTapTime = 0;
  let isMobileZoomed = $state<boolean>(false);

  function handleTouchStart(e: TouchEvent) {
    if (e.touches.length === 1) {
      touchStartX = e.touches[0].clientX;
      touchStartY = e.touches[0].clientY;
      touchStartTime = performance.now();
    }
  }

  function handleTouchEnd(e: TouchEvent) {
    if (e.changedTouches.length === 1) {
      const touchEndX = e.changedTouches[0].clientX;
      const touchEndY = e.changedTouches[0].clientY;
      const deltaX = touchEndX - touchStartX;
      const deltaY = touchEndY - touchStartY;
      const deltaTime = performance.now() - touchStartTime;

      // 1. 雙擊縮放偵測 (Double-Tap Zoom)
      const now = performance.now();
      if (Math.abs(deltaX) < 15 && Math.abs(deltaY) < 15 && deltaTime < 280) {
        if (now - lastTapTime < 320) {
          isMobileZoomed = !isMobileZoomed;
          lastTapTime = 0;
          return;
        }
        lastTapTime = now;
      }

      // 2. 左右滑動切換底片 (Swipe Left / Right)
      // 在非縮放、非裁切調整與非簾幕拖曳狀態下觸發
      if (
        !isMobileZoomed &&
        !currentIsCropMode &&
        !darkroomState.isDraggingSplit
      ) {
        if (deltaX < -50 && Math.abs(deltaY) < 60) {
          // 向左滑動 -> 下一張
          photoLibrary.selectAdjacentPhoto(1);
        } else if (deltaX > 50 && Math.abs(deltaY) < 60) {
          // 向右滑動 -> 前一張
          photoLibrary.selectAdjacentPhoto(-1);
        }
      }
    }
  }

  // 簾幕比對拖曳
  function handleSplitPointerDown(e: MouseEvent) {
    darkroomState.isDraggingSplit = true;
    updateSplitFromEvent(e);
  }

  function updateSplitFromEvent(e: MouseEvent) {
    if (!canvasContainerRef) return;
    const rect = canvasContainerRef.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const pct = Math.max(3, Math.min(97, (x / rect.width) * 100));
    darkroomState.splitPosition = Math.round(pct);
  }

  // 畫布滑鼠按下（若處於放大檢視則啟動自由平移拖曳）
  function handleCanvasPointerDown(e: MouseEvent) {
    if (e.button !== 0) return;
    if (currentIsCropMode || darkroomState.isDraggingSplit) return;
    if (desktopZoom > 1.0) {
      isPanningCanvas = true;
      panStartX = e.clientX;
      panStartY = e.clientY;
      initialPanX = panOffsetX;
      initialPanY = panOffsetY;
    }
  }

  // 裁切手柄互動拖曳（記憶起始點以防游標置中跳動，並對齊實際影像邊界）
  function handleCropStart(handle: string, e: MouseEvent) {
    e.stopPropagation();
    darkroomState.isDraggingCrop = handle;
    const targetRef = mediaFrameRef || canvasContainerRef;
    if (!targetRef) return;
    const rect = targetRef.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return;
    cropDragStartX = (e.clientX - rect.left) / rect.width;
    cropDragStartY = (e.clientY - rect.top) / rect.height;
    cropInitialBox = {
      x: currentCropX,
      y: currentCropY,
      width: currentCropWidth,
      height: currentCropHeight,
    };
  }

  function updateCropFromEvent(e: MouseEvent) {
    const targetRef = mediaFrameRef || canvasContainerRef;
    if (!targetRef || !darkroomState.isDraggingCrop) return;
    const rect = targetRef.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return;
    const curX = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
    const curY = Math.max(0, Math.min(1, (e.clientY - rect.top) / rect.height));
    const dx = curX - cropDragStartX;
    const dy = curY - cropDragStartY;
    const handle = darkroomState.isDraggingCrop;

    const targetRatio = getTargetAspectRatio(
      currentCropAspectRatio,
      imgNaturalRatio,
    );
    // 正規化座標系下的目標寬高比：w / h = targetRatio / imgNaturalRatio
    const normRatio = targetRatio !== null ? targetRatio / Math.max(0.05, imgNaturalRatio) : null;

    const applyLockedCorner = (
      anchorX: number,
      anchorY: number,
      maxW: number,
      maxH: number,
      rawW: number,
      rawH: number,
      anchorLeft: boolean,
      anchorTop: boolean,
    ) => {
      if (normRatio === null) {
        const w = Math.max(0.08, Math.min(maxW, rawW));
        const h = Math.max(0.08, Math.min(maxH, rawH));
        const x = anchorLeft ? anchorX : anchorX - w;
        const y = anchorTop ? anchorY : anchorY - h;
        darkroomState.cropX = parseFloat(x.toFixed(3));
        darkroomState.cropY = parseFloat(y.toFixed(3));
        darkroomState.cropWidth = parseFloat(w.toFixed(3));
        darkroomState.cropHeight = parseFloat(h.toFixed(3));
        return;
      }

      // 依較大幅度變化軸計算等比例矩形，並夾緊在可用邊界內
      let w = Math.max(0.08, rawW);
      let h = w / normRatio;
      if (Math.abs(dy) > Math.abs(dx)) {
        h = Math.max(0.08, rawH);
        w = h * normRatio;
      }
      if (w > maxW) {
        w = maxW;
        h = w / normRatio;
      }
      if (h > maxH) {
        h = maxH;
        w = h * normRatio;
      }
      if (w < 0.08) {
        w = 0.08;
        h = w / normRatio;
      }
      if (h < 0.08) {
        h = 0.08;
        w = h * normRatio;
      }

      const x = anchorLeft ? anchorX : anchorX - w;
      const y = anchorTop ? anchorY : anchorY - h;
      darkroomState.cropX = parseFloat(Math.max(0, x).toFixed(3));
      darkroomState.cropY = parseFloat(Math.max(0, y).toFixed(3));
      darkroomState.cropWidth = parseFloat(Math.min(1, w).toFixed(3));
      darkroomState.cropHeight = parseFloat(Math.min(1, h).toFixed(3));
    };

    if (handle === "move") {
      const newX = Math.max(
        0,
        Math.min(1 - cropInitialBox.width, cropInitialBox.x + dx),
      );
      const newY = Math.max(
        0,
        Math.min(1 - cropInitialBox.height, cropInitialBox.y + dy),
      );
      darkroomState.cropX = parseFloat(newX.toFixed(3));
      darkroomState.cropY = parseFloat(newY.toFixed(3));
    } else if (handle === "se") {
      applyLockedCorner(
        cropInitialBox.x,
        cropInitialBox.y,
        1 - cropInitialBox.x,
        1 - cropInitialBox.y,
        cropInitialBox.width + dx,
        cropInitialBox.height + dy,
        true,
        true,
      );
    } else if (handle === "nw") {
      const anchorX = cropInitialBox.x + cropInitialBox.width;
      const anchorY = cropInitialBox.y + cropInitialBox.height;
      applyLockedCorner(
        anchorX,
        anchorY,
        anchorX,
        anchorY,
        cropInitialBox.width - dx,
        cropInitialBox.height - dy,
        false,
        false,
      );
    } else if (handle === "ne") {
      const anchorX = cropInitialBox.x;
      const anchorY = cropInitialBox.y + cropInitialBox.height;
      applyLockedCorner(
        anchorX,
        anchorY,
        1 - anchorX,
        anchorY,
        cropInitialBox.width + dx,
        cropInitialBox.height - dy,
        true,
        false,
      );
    } else if (handle === "sw") {
      const anchorX = cropInitialBox.x + cropInitialBox.width;
      const anchorY = cropInitialBox.y;
      applyLockedCorner(
        anchorX,
        anchorY,
        anchorX,
        1 - anchorY,
        cropInitialBox.width - dx,
        cropInitialBox.height + dy,
        false,
        true,
      );
    } else {
      // 拖曳四邊中點時，自動切換為自由裁切比例
      if (darkroomState.cropAspectRatio !== "free") {
        darkroomState.cropAspectRatio = "free";
      }
      if (handle === "n") {
        const newY = Math.max(
          0,
          Math.min(
            cropInitialBox.y + cropInitialBox.height - 0.08,
            cropInitialBox.y + dy,
          ),
        );
        darkroomState.cropHeight = parseFloat(
          (cropInitialBox.y + cropInitialBox.height - newY).toFixed(3),
        );
        darkroomState.cropY = parseFloat(newY.toFixed(3));
      } else if (handle === "s") {
        const newH = Math.max(
          0.08,
          Math.min(1 - cropInitialBox.y, cropInitialBox.height + dy),
        );
        darkroomState.cropHeight = parseFloat(newH.toFixed(3));
      } else if (handle === "w") {
        const newX = Math.max(
          0,
          Math.min(
            cropInitialBox.x + cropInitialBox.width - 0.08,
            cropInitialBox.x + dx,
          ),
        );
        darkroomState.cropWidth = parseFloat(
          (cropInitialBox.x + cropInitialBox.width - newX).toFixed(3),
        );
        darkroomState.cropX = parseFloat(newX.toFixed(3));
      } else if (handle === "e") {
        const newW = Math.max(
          0.08,
          Math.min(1 - cropInitialBox.x, cropInitialBox.width + dx),
        );
        darkroomState.cropWidth = parseFloat(newW.toFixed(3));
      }
    }
  }

  function handleStagePointerMove(e: MouseEvent) {
    if (isPanningCanvas) {
      panOffsetX = initialPanX + (e.clientX - panStartX);
      panOffsetY = initialPanY + (e.clientY - panStartY);
    }
    if (darkroomState.isDraggingSplit && canvasContainerRef) {
      updateSplitFromEvent(e);
    }
    if (darkroomState.isDraggingCrop && canvasContainerRef) {
      updateCropFromEvent(e);
    }
  }

  function handleStagePointerUp() {
    const wasDraggingCrop = Boolean(darkroomState.isDraggingCrop);
    isPanningCanvas = false;
    darkroomState.isDraggingSplit = false;
    darkroomState.isDraggingCrop = null;
    if (wasDraggingCrop) {
      onSyncCropToActivePhoto?.();
      darkroomState.recordSnapshot(true);
    }
  }

  function ensureImageTexture(): boolean {
    if (
      !webglRenderer ||
      !sourceImgElement ||
      !sourceImgElement.complete ||
      !sourceImgElement.naturalWidth
    ) {
      return false;
    }
    const currentSrc = sourceImgElement.currentSrc || sourceImgElement.src;
    if (lastBoundImageSrc !== currentSrc) {
      webglRenderer.setImageSource(sourceImgElement);
      lastBoundImageSrc = currentSrc;
    }
    return true;
  }

  export function triggerWebglRender() {
    if (!ensureImageTexture() || !webglRenderer || !sourceImgElement) {
      return;
    }

    const imgWidth = sourceImgElement.naturalWidth;
    const imgHeight = sourceImgElement.naturalHeight;

    if (currentShowABComparison) {
      webglRenderer.render(
        {
          monochrome: false,
          exposure: 0.0,
          highlights: 0.0,
          contrast: 0.0,
          blacks: 0.0,
          colorTemp: 5500,
          tint: 0.0,
          vibrance: 0.0,
          lutIntensity: 0.0,
          shadowLift: 0.0,
          bypassLut: true,
          clarity: 0.0,
          sharpness: 0.0,
          colorDensity: 0.0,
          shadowHue: 200,
          shadowTintAmount: 0.0,
          highlightHue: 40,
          highlightTintAmount: 0.0,
          halation: 0.0,
          grainAmount: 0.0,
          vignette: 0.0,
          hsl: createDefaultHslAdjustments(),
        },
        imgWidth,
        imgHeight,
      );
      return;
    }

    const currentPid = currentHoverProfile
      ? currentHoverProfile
      : activePhoto
        ? activePhoto.appliedProfile
        : "Profile_00_StandardNatural";
    const isBypass = currentPid === "Profile_00_StandardNatural";

    webglRenderer.setProfile(currentPid);
    webglRenderer.render(
      {
        monochrome: currentMonochrome,
        exposure: currentExposure,
        highlights: currentHighlights,
        contrast: currentContrast,
        blacks: currentBlacks,
        colorTemp: currentColorTemp,
        tint: currentTint,
        vibrance: currentVibrance,
        shadowLift: currentShadows,
        lutIntensity: currentLutIntensity,
        bypassLut: isBypass,
        clarity: currentClarity,
        sharpness: currentSharpness,
        colorDensity: currentColorDensity,
        shadowHue: currentShadowHue,
        shadowTintAmount: currentShadowTintAmount,
        highlightHue: currentHighlightHue,
        highlightTintAmount: currentHighlightTintAmount,
        halation: currentHalation,
        grainAmount: currentGrainAmount,
        vignette: currentVignette,
        hsl: currentHsl,
      },
      imgWidth,
      imgHeight,
    );
    hasRenderedFirstFrame = true;
  }

  function onSourceImgLoaded() {
    lastBoundImageSrc = "";
    if (webglCanvas && (!webglRenderer || webglCanvas !== currentBoundCanvas)) {
      currentBoundCanvas = webglCanvas;
      webglRenderer = new WebglLutRenderer();
      isWebglActive = webglRenderer.initialize(webglCanvas);
    }
    if (
      webglRenderer &&
      sourceImgElement &&
      sourceImgElement.naturalWidth > 0
    ) {
      const ratio = sourceImgElement.naturalWidth / Math.max(1, sourceImgElement.naturalHeight);
      imgNaturalRatio = ratio;
      darkroomState.activeImageAspectRatio = ratio;
      ensureImageTexture();
      triggerWebglRender();
    }
  }

  // 響應式追蹤：調色滑桿、相片切換與比對模式切換時即時著色
  $effect(() => {
    const _photoId = activePhoto?.id;
    const _thumb = activePhoto?.thumbnail;
    const _profile = activePhoto?.appliedProfile;
    const _monochrome = currentMonochrome;
    const _exp = currentExposure;
    const _highlights = currentHighlights;
    const _contrast = currentContrast;
    const _shadows = currentShadows;
    const _blacks = currentBlacks;
    const _temp = currentColorTemp;
    const _tint = currentTint;
    const _vibrance = currentVibrance;
    const _lut = currentLutIntensity;
    const _clarity = currentClarity;
    const _sharpness = currentSharpness;
    const _colorDensity = currentColorDensity;
    const _shadowHue = currentShadowHue;
    const _shadowTint = currentShadowTintAmount;
    const _highlightHue = currentHighlightHue;
    const _highlightTint = currentHighlightTintAmount;
    const _halation = currentHalation;
    const _grain = currentGrainAmount;
    const _vignette = currentVignette;
    const _hslSig = currentHsl
      ? HSL_BAND_KEYS.map(
          (k) =>
            `${currentHsl[k].hue},${currentHsl[k].sat},${currentHsl[k].lum}`,
        ).join(";")
      : "";
    const _ab = currentShowABComparison;
    const _diff = currentDiffMode;
    const _hover = currentHoverProfile;
    const canvas = webglCanvas;

    if (canvas && (!webglRenderer || canvas !== currentBoundCanvas)) {
      currentBoundCanvas = canvas;
      webglRenderer = new WebglLutRenderer();
      isWebglActive = webglRenderer.initialize(canvas);
      lastBoundImageSrc = "";
    }

    if (aiPipeline.isBatchAiRunning) return;

    if (
      isWebglActive &&
      sourceImgElement &&
      (sourceImgElement.complete || sourceImgElement.naturalWidth > 0)
    ) {
      ensureImageTexture();
      triggerWebglRender();
    }
  });
</script>

<div
  class="photo-stage-viewport"
  class:mobile-drawer-split={isMobileDrawerOpen}
>
  {#if exportNotice}
    <div class="export-notice-banner hairline-all font-mono">
      <span
        class="material-symbols-outlined"
        style="color: var(--amber-highlight); font-size: 18px;"
      >
        check_circle
      </span>
      {exportNotice}
    </div>
  {/if}

  {#if activePhoto}
    <!-- CANVAS CONTAINER (SINGLE / SPLIT / SIDE-BY-SIDE 共享同一 WebGL 畫布與頂部標籤) -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div
      class="plate-canvas-wrapper hairline-all"
      class:is-side-by-side={currentDiffMode === "sideBySide"}
      class:is-zoomed={desktopZoom > 1.0}
      bind:this={canvasContainerRef}
      onwheel={handleCanvasWheel}
      onmousedown={handleCanvasPointerDown}
      ondblclick={toggleDesktopZoom}
      onmousemove={handleStagePointerMove}
      onmouseup={handleStagePointerUp}
      onmouseleave={handleStagePointerUp}
      ontouchstart={handleTouchStart}
      ontouchend={handleTouchEnd}
      role="region"
      aria-label={t("darkroom.canvasAria")}
    >
      <!-- 頂部浮動列 (整齊置頂於照片上方中央，唯一的 plate-tag-bar) -->
      <div class="plate-tag-bar font-mono">
        <div class="plate-id-badge">
          <span class="film-code">PLATE #{activePhoto.frameNo}</span>
          <span class="film-file">{activePhoto.filename}</span>
        </div>

        <!-- STAGE HUD TOOLBAR (DIFF & CROP) 位於照片上方中央 -->
        <div class="stage-hud-bar font-mono hairline-all">
          <div class="hud-left">
            <span class="hud-title">VIEW DIFF:</span>
            <div class="diff-btn-group">
              <button
                type="button"
                class="diff-mode-btn"
                class:active={currentDiffMode === "off"}
                onclick={() => darkroomState.setDiffMode("off")}
              >
                {t("darkroom.viewSingle")}
              </button>
              <button
                type="button"
                class="diff-mode-btn"
                class:active={currentDiffMode === "split"}
                onclick={() => darkroomState.setDiffMode("split")}
                title={t("darkroom.viewSplitTitle")}
              >
                <span class="material-symbols-outlined" style="font-size: 13px;"
                  >vertical_split</span
                >
                <span>{t("darkroom.viewSplit")}</span>
              </button>
              <button
                type="button"
                class="diff-mode-btn"
                class:active={currentDiffMode === "sideBySide"}
                onclick={() => darkroomState.setDiffMode("sideBySide")}
                title={t("darkroom.viewDiptychTitle")}
              >
                <span class="material-symbols-outlined" style="font-size: 13px;"
                  >view_column</span
                >
                <span>{t("darkroom.viewDiptych")}</span>
              </button>
            </div>
          </div>

          <!-- ZOOM HUD INDICATOR -->
          <div class="hud-center">
            <button
              type="button"
              class="zoom-hud-btn font-mono"
              class:zoomed={desktopZoom > 1.0}
              onclick={resetDesktopZoom}
              title={desktopZoom > 1.0
                ? t("darkroom.zoomResetTitle")
                : t("darkroom.zoomHintTitle")}
            >
              <span class="material-symbols-outlined" style="font-size: 13px;">
                {desktopZoom > 1.0 ? "zoom_out_map" : "fit_screen"}
              </span>
              <span
                >{desktopZoom > 1.0
                  ? `${Math.round(desktopZoom * 100)}%`
                  : "FIT"}</span
              >
            </button>
          </div>

          <div class="hud-right">
            {#if activePhoto}
              <button
                type="button"
                class="flag-toggle-btn"
                class:active={activePhoto.flagged}
                onclick={toggleActivePhotoFlag}
                title={activePhoto.flagged
                  ? t("darkroom.badgeFlaggedTitle")
                  : t("catalog.touchTapOrHold")}
                aria-label={activePhoto.flagged ? "Unpick photo" : "Pick photo"}
              >
                <span class="material-symbols-outlined" style="font-size: 14px;"
                  >{activePhoto.flagged ? "bookmark" : "bookmark_border"}</span
                >
              </button>
            {/if}
            <button
              type="button"
              class="crop-toggle-btn"
              class:active={currentIsCropMode}
              onclick={() => (darkroomState.isCropMode = !currentIsCropMode)}
              title={t("darkroom.cropToggleTitle")}
            >
              <span class="material-symbols-outlined" style="font-size: 14px;"
                >crop</span
              >
              <span>{currentIsCropMode ? t("darkroom.cropDone") : t("darkroom.cropStart")}</span>
            </button>
          </div>
        </div>

        <div class="plate-profile-badge">
          <span
            class="profile-dot"
            style:background={activePhoto.appliedProfile
              ? "var(--amber-highlight)"
              : "var(--parchment-dim)"}
          ></span>
          <span>{activePhoto.appliedProfile}</span>
        </div>
      </div>

      <!-- Source Image for WebGL 3D LUT Texture Ingestion (常駐 DOM) -->
      <img
        bind:this={sourceImgElement}
        src={activePhoto.thumbnail}
        alt={activePhoto.filename}
        class="source-hidden-img"
        onload={onSourceImgLoaded}
      />

      <!-- DIPTYCH LEFT PANE (雙聯並排時顯示的原圖) -->
      {#if currentDiffMode === "sideBySide"}
        <div class="diptych-pane left hairline-all">
          <div class="diptych-badge font-mono">{t("darkroom.diptychOriginal")}</div>
          <img
            src={activePhoto.thumbnail}
            alt="Original RAW"
            class="plate-render-img"
          />
        </div>
      {/if}

      <!-- DIPTYCH RIGHT PANE / MAIN VIEWPORT (唯一的 WebGL 畫布所在) -->
      <div
        bind:this={rightPaneRef}
        class="diptych-pane right"
        class:hairline-all={currentDiffMode === "sideBySide"}
      >
        {#if currentDiffMode === "sideBySide"}
          <div class="diptych-badge font-mono amber">
            {t("darkroom.diptychGraded", { profile: activePhoto.appliedProfile })}
          </div>
        {/if}

        <div
          class="media-crop-zoom-layer"
          style:transform={cropPreviewStyle.transform}
        >
          <div
            bind:this={mediaFrameRef}
            class="viewport-media-frame"
            style:width={mediaFrameLayout.width > 0 ? `${mediaFrameLayout.width}px` : undefined}
            style:height={mediaFrameLayout.height > 0 ? `${mediaFrameLayout.height}px` : undefined}
          >
            <div
              class="media-crop-clip-layer"
              style:clip-path={cropPreviewStyle.clipPath}
            >
              <!-- WebGL 2.0 3D LUT Hardware-Accelerated Viewport Canvas -->
              <canvas
                bind:this={webglCanvas}
                class="plate-render-canvas"
                class:canvas-hidden={!hasRenderedFirstFrame}
                style:transform={viewportImageTransform}
              ></canvas>

              <!-- 零延遲預載入／回退底圖：在 WebGL 首幀著色完成前立即顯示原圖，杜絕死黑 -->
              {#if !hasRenderedFirstFrame || !isWebglActive}
                <img
                  src={activePhoto.thumbnail}
                  alt={activePhoto.filename}
                  class="plate-render-img"
                  style:transform={viewportImageTransform}
                />
              {/if}

              <!-- SPLIT DIFF OVERLAY (Top layer: Original RAW with clip-path) -->
              {#if currentDiffMode === "split"}
                <div
                  class="split-original-layer"
                  style:clip-path={`polygon(0 0, ${currentSplitPosition}% 0, ${currentSplitPosition}% 100%, 0 100%)`}
                >
                  <img
                    src={activePhoto.thumbnail}
                    alt="Original RAW"
                    class="plate-render-img"
                    style:transform={viewportImageTransform}
                  />
                  <div class="split-label original font-mono">{t("darkroom.splitOriginal")}</div>
                </div>
                <div class="split-label graded font-mono">{t("darkroom.splitGraded")}</div>

                <!-- Interactive Divider Handle -->
                <div
                  class="split-divider-line"
                  style:left={`${currentSplitPosition}%`}
                  onmousedown={handleSplitPointerDown}
                  role="slider"
                  aria-label={t("darkroom.splitDividerAria")}
                  aria-valuenow={currentSplitPosition}
                  tabindex="0"
                >
                  <div class="split-handle-grip font-mono">
                    <span>‹</span>
                    <span>›</span>
                  </div>
                </div>
              {/if}
            </div>

            {#if currentIsCropMode}
              <div class="crop-overlay-stage">
                <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
                <div
                  class="crop-box-element"
                  style:left={`${currentCropX * 100}%`}
                  style:top={`${currentCropY * 100}%`}
                  style:width={`${currentCropWidth * 100}%`}
                  style:height={`${currentCropHeight * 100}%`}
                  onmousedown={(e) => handleCropStart("move", e)}
                  role="region"
                  aria-label={t("darkroom.cropBoxAria")}
                >
                  <!-- Thirds Grid Lines -->
                  <div class="crop-grid-line v1"></div>
                  <div class="crop-grid-line v2"></div>
                  <div class="crop-grid-line h1"></div>
                  <div class="crop-grid-line h2"></div>

                  <!-- 8 向互動把手 (Corners & Edges) -->
                  <div
                    class="crop-handle nw"
                    onmousedown={(e) => handleCropStart("nw", e)}
                    role="button"
                    tabindex="0"
                    aria-label={t("darkroom.cropHandleNW")}
                  ></div>
                  <div
                    class="crop-handle ne"
                    onmousedown={(e) => handleCropStart("ne", e)}
                    role="button"
                    tabindex="0"
                    aria-label={t("darkroom.cropHandleNE")}
                  ></div>
                  <div
                    class="crop-handle se"
                    onmousedown={(e) => handleCropStart("se", e)}
                    role="button"
                    tabindex="0"
                    aria-label={t("darkroom.cropHandleSE")}
                  ></div>
                  <div
                    class="crop-handle sw"
                    onmousedown={(e) => handleCropStart("sw", e)}
                    role="button"
                    tabindex="0"
                    aria-label={t("darkroom.cropHandleSW")}
                  ></div>
                  <div
                    class="crop-handle edge-n"
                    onmousedown={(e) => handleCropStart("n", e)}
                    role="button"
                    tabindex="0"
                    aria-label={t("darkroom.cropHandleN")}
                  ></div>
                  <div
                    class="crop-handle edge-s"
                    onmousedown={(e) => handleCropStart("s", e)}
                    role="button"
                    tabindex="0"
                    aria-label={t("darkroom.cropHandleS")}
                  ></div>
                  <div
                    class="crop-handle edge-w"
                    onmousedown={(e) => handleCropStart("w", e)}
                    role="button"
                    tabindex="0"
                    aria-label={t("darkroom.cropHandleW")}
                  ></div>
                  <div
                    class="crop-handle edge-e"
                    onmousedown={(e) => handleCropStart("e", e)}
                    role="button"
                    tabindex="0"
                    aria-label={t("darkroom.cropHandleE")}
                  ></div>

                  <div class="crop-readout font-mono">
                    {currentCropAspectRatio.toUpperCase()} · {(
                      currentCropWidth * 100
                    ).toFixed(0)}% × {(currentCropHeight * 100).toFixed(0)}%
                    {#if currentCropRotation !== 0}
                      · {currentCropRotation > 0
                        ? `+${currentCropRotation}°`
                        : `${currentCropRotation}°`}
                    {/if}
                    {#if currentAiCropRationale}
                      · <span
                        class="amber truncate"
                        style="max-width: 280px; display: inline-block; vertical-align: bottom;"
                      >
                        {currentAiCropRationale}
                      </span>
                    {/if}
                  </div>
                </div>
              </div>
            {/if}
          </div>
        </div>

        <!-- A/B Comparison Toggle Floater -->
        <button
          type="button"
          class="ab-toggle-btn hairline-all font-mono"
          class:active={currentShowABComparison}
          onmousedown={() => (darkroomState.showABComparison = true)}
          onmouseup={() => (darkroomState.showABComparison = false)}
          onmouseleave={() => (darkroomState.showABComparison = false)}
          ontouchstart={() => (darkroomState.showABComparison = true)}
          ontouchend={() => (darkroomState.showABComparison = false)}
          ontouchcancel={() => (darkroomState.showABComparison = false)}
        >
          <span class="material-symbols-outlined" style="font-size: 15px;"
            >compare</span
          >
          <span>
            {#if currentShowABComparison}
              {t("darkroom.abOriginal")}
            {:else}
              {t("darkroom.abHoldHint")}<span class="ab-shortcut-hint"> (Space)</span>
            {/if}
          </span>
        </button>
      </div>

      <!-- 底部底片邊緣印字光學遙測條 (FILM REBATE OPTICAL TELEMETRY SLATE) -->
      <div class="plate-rebate-bar font-mono">
        <div class="rebate-camera-block truncate">
          <span class="material-symbols-outlined rebate-camera-icon"
            >photo_camera</span
          >
          <span class="rebate-camera-model truncate"
            >{activePhoto.camera || "CAMERA"}</span
          >
          {#if activePhoto.lens}
            <span class="rebate-sep">/</span>
            <span class="rebate-lens truncate" title={activePhoto.lens}
              >{activePhoto.lens}</span
            >
          {/if}
        </div>

        <div class="rebate-optical-chips">
          {#if activePhoto.focalLength && activePhoto.focalLength !== "--"}
            <span class="rebate-chip">{activePhoto.focalLength}</span>
          {/if}
          <span class="rebate-chip highlight"
            >{activePhoto.aperture || "ƒ/--"}</span
          >
          <span class="rebate-chip highlight"
            >{activePhoto.shutter || "--s"}</span
          >
          <span class="rebate-chip amber">
            {activePhoto.iso > 0 ? `ISO ${activePhoto.iso}` : "ISO --"}
          </span>
          {#if activePhoto.exposureBias !== undefined}
            <span class="rebate-chip">
              {activePhoto.exposureBias > 0
                ? `+${activePhoto.exposureBias.toFixed(1)}`
                : activePhoto.exposureBias.toFixed(1)} EV
            </span>
          {/if}
          <span class="rebate-chip">
            {activePhoto.asShotTemp ? `${activePhoto.asShotTemp}K` : "5500K"}
          </span>
          <span class="rebate-chip dim">{activePhoto.colorSpace || "sRGB"}</span
          >

          <button
            type="button"
            class="rebate-detail-btn"
            class:active={isExifSlateOpen}
            onclick={() => (isExifSlateOpen = !isExifSlateOpen)}
            title={t("darkroom.exifBtnTitle")}
          >
            <span class="material-symbols-outlined" style="font-size: 13px;"
              >info</span
            >
            <span>EXIF</span>
          </button>
        </div>

        {#if isExifSlateOpen}
          <div class="rebate-exif-popover hairline-all font-mono">
            <div class="popover-title">
              <span>{t("darkroom.exifTitle")}</span>
              <button
                type="button"
                class="popover-close-btn"
                onclick={() => (isExifSlateOpen = false)}
              >
                <span class="material-symbols-outlined" style="font-size: 13px;"
                  >close</span
                >
              </button>
            </div>
            <div class="popover-grid">
              <div class="pop-row">
                <span>{t("darkroom.exifCamera")}</span>
                <strong class="truncate">{activePhoto.camera || "--"}</strong>
              </div>
              <div class="pop-row">
                <span>{t("darkroom.exifLens")}</span>
                <strong class="truncate">{activePhoto.lens || "--"}</strong>
              </div>
              <div class="pop-row">
                <span>{t("darkroom.exifProgram")}</span>
                <strong>{activePhoto.exposureProgram || "--"}</strong>
              </div>
              <div class="pop-row">
                <span>{t("darkroom.exifMetering")}</span>
                <strong>{activePhoto.meteringMode || "--"}</strong>
              </div>
              <div class="pop-row">
                <span>{t("darkroom.exifFlash")}</span>
                <strong>{activePhoto.flash || t("darkroom.exifFlashOff")}</strong>
              </div>
              <div class="pop-row">
                <span>{t("darkroom.exifTemp")}</span>
                <strong
                  >{activePhoto.asShotTemp
                    ? `${activePhoto.asShotTemp}K`
                    : "5500K"}</strong
                >
              </div>
              <div class="pop-row">
                <span>{t("darkroom.exifTint")}</span>
                <strong
                  >{activePhoto.asShotTint
                    ? `${activePhoto.asShotTint.toFixed(1)}`
                    : "0.0"}</strong
                >
              </div>
              <div class="pop-row">
                <span>{t("darkroom.exifColorSpace")}</span>
                <strong>{activePhoto.colorSpace || "sRGB"}</strong>
              </div>
            </div>
          </div>
        {/if}
      </div>
    </div>

    <!-- 行動端畫布下方單行即時 AI 進度／判讀結果小膠囊 -->
    <div
      class="mobile-ai-status-pill font-mono hairline-all"
      class:is-running={mobileAiPill.status === "running" ||
        mobileAiPill.status === "batch"}
      class:is-phase2={mobileAiPill.isPhase2}
      class:is-done={mobileAiPill.status === "done"}
      class:is-detail-open={isMobileAiDetailOpen &&
        mobileAiPill.status === "done"}
    >
      <button
        type="button"
        class="ai-pill-main"
        onclick={handleMobileAiPillClick}
        aria-expanded={mobileAiPill.status === "done"
          ? isMobileAiDetailOpen
          : undefined}
        title={t("darkroom.aiCapsuleTitle")}
      >
        {#if (mobileAiPill.status === "running" || mobileAiPill.status === "batch") && mobileAiPill.analyzingThumb}
          <span class="ai-pill-thumb-wrap">
            <img
              src={mobileAiPill.analyzingThumb}
              alt="AI processing"
              class="ai-pill-thumb-img"
            />
            <span class="ai-pill-phase-tag" class:p2={mobileAiPill.isPhase2}>
              {mobileAiPill.phaseBadge}
            </span>
          </span>
        {:else}
          <span
            class="material-symbols-outlined ai-pill-icon"
            class:spin={mobileAiPill.status === "running" ||
              mobileAiPill.status === "batch"}
          >
            {mobileAiPill.icon}
          </span>
        {/if}
        <span class="ai-pill-text">{mobileAiPill.text}</span>
      </button>

      {#if (mobileAiPill.status === "running" || mobileAiPill.status === "batch") && mobileAiPill.isViewingDifferent}
        <button
          type="button"
          class="ai-pill-restore-btn font-mono"
          onclick={() => aiPipeline.focusAnalyzingPhoto()}
          title="切換檢視正在顯影的相片"
        >
          <span>查看</span>
        </button>
      {:else if hasAiBaseline && isModifiedFromAi && onRestoreAiTuning && mobileAiPill.status === "done"}
        <button
          type="button"
          class="ai-pill-restore-btn font-mono"
          onclick={onRestoreAiTuning}
          title={t("darkroom.restoreAiTitle")}
        >
          <span class="material-symbols-outlined" style="font-size: 12px;"
            >settings_backup_restore</span
          >
          <span>{t("darkroom.restoreAi")}</span>
        </button>
      {:else if mobileAiPill.status === "done"}
        <span
          class="ai-pill-chevron material-symbols-outlined"
          aria-hidden="true"
          >{isMobileAiDetailOpen ? "expand_more" : "expand_less"}</span
        >
      {/if}

      {#if mobileAiPill.progressPct !== null}
        <div
          class="ai-pill-progress-bar"
          style:width={`${mobileAiPill.progressPct}%`}
        ></div>
      {/if}
    </div>

    {#if isMobileAiDetailOpen && mobileAiPill.status === "done"}
      <div
        class="mobile-ai-detail-backdrop"
        onclick={() => (isMobileAiDetailOpen = false)}
        aria-hidden="true"
      ></div>
      <div
        class="mobile-ai-detail-sheet hairline-all"
        role="dialog"
        aria-modal="true"
        aria-label={t("aiAssist.reportTitle")}
      >
        <div class="mobile-ai-detail-header hairline-b">
          <div class="mobile-ai-detail-title-row">
            <span class="mobile-ai-detail-dot"></span>
            <span class="mobile-ai-detail-title font-mono"
              >{t("aiAssist.reportTitle")}</span
            >
            {#if mobileAiDetail.recommendedMood}
              <span class="mobile-ai-detail-mood font-mono"
                >⚡ {mobileAiDetail.recommendedMood}</span
              >
            {/if}
          </div>
          <button
            type="button"
            class="mobile-ai-detail-close"
            onclick={() => (isMobileAiDetailOpen = false)}
            aria-label="Close"
          >
            <span class="material-symbols-outlined" style="font-size: 16px;"
              >close</span
            >
          </button>
        </div>

        <div class="mobile-ai-detail-body custom-scroll">
          <div class="mobile-ai-detail-summary">
            <div class="mobile-ai-summary-cell">
              <span class="mobile-ai-summary-label font-mono">判讀場景</span>
              <span class="mobile-ai-summary-value font-headline"
                >{mobileAiDetail.sceneTitle}</span
              >
            </div>
            <div class="mobile-ai-summary-cell">
              <span class="mobile-ai-summary-label font-mono">套用色彩檔</span>
              <span class="mobile-ai-summary-value profile font-mono"
                >{mobileAiDetail.profileLabel}</span
              >
            </div>
          </div>

          {#if mobileAiDetail.styleInsight}
            <div class="mobile-ai-detail-block">
              <div class="mobile-ai-block-title font-mono">
                <span class="material-symbols-outlined" style="font-size: 14px;"
                  >lightbulb</span
                >
                <span>{t("aiAssist.rationaleTitle")}</span>
              </div>
              <p class="mobile-ai-block-text font-body">
                {mobileAiDetail.styleInsight}
              </p>
            </div>
          {/if}

          {#if mobileAiDetail.cropRationale}
            <div class="mobile-ai-detail-block crop">
              <div class="mobile-ai-block-title font-mono">
                <span class="material-symbols-outlined" style="font-size: 14px;"
                  >crop</span
                >
                <span>{t("aiAssist.cropAdviceTitle")}</span>
              </div>
              <p class="mobile-ai-block-text font-body">
                {mobileAiDetail.cropRationale}
              </p>
            </div>
          {/if}

          {#if mobileAiDetail.visionTags.length > 0}
            <div class="mobile-ai-detail-tags">
              {#each mobileAiDetail.visionTags as tag}
                <span class="mobile-ai-tag-chip font-mono">#{tag}</span>
              {/each}
            </div>
          {/if}
        </div>

        <div class="mobile-ai-detail-actions hairline-t">
          {#if hasAiBaseline && isModifiedFromAi && onRestoreAiTuning}
            <button
              type="button"
              class="mobile-ai-action-secondary font-mono"
              onclick={() => {
                onRestoreAiTuning?.();
                isMobileAiDetailOpen = false;
              }}
            >
              <span class="material-symbols-outlined" style="font-size: 14px;"
                >settings_backup_restore</span
              >
              <span>{t("darkroom.restoreAi")}</span>
            </button>
          {/if}
          <button
            type="button"
            class="mobile-ai-action-primary font-mono"
            onclick={() => {
              isMobileAiDetailOpen = false;
              onOpenAiDrawer?.();
            }}
          >
            <span class="material-symbols-outlined" style="font-size: 14px;"
              >auto_awesome</span
            >
            <span>開啟 AI 助手微調</span>
          </button>
        </div>
      </div>
    {/if}
  {:else}
    <!-- Empty State -->
    <div class="empty-stage-box">
      <span class="material-symbols-outlined empty-stage-icon">camera_roll</span
      >
      <h3 class="font-headline empty-stage-title">
        {#if (propsPhotos && propsPhotos.length > 0) || photoLibrary.photoPlates.length > 0}
          {t("darkroom.emptySelectedTitle")}
        {:else}
          {t("darkroom.emptyWaitTitle")}
        {/if}
      </h3>
      <p class="font-body empty-stage-desc">
        {#if (propsPhotos && propsPhotos.length > 0) || photoLibrary.photoPlates.length > 0}
          {t("darkroom.emptySelectedDesc")}
        {:else}
          {t("darkroom.emptyWaitDesc")}
        {/if}
      </p>
      <div class="empty-actions">
        {#if ((propsPhotos && propsPhotos.length > 0) || photoLibrary.photoPlates.length > 0) && onGoToCatalog}
          <button
            type="button"
            class="archival-btn-primary"
            onclick={onGoToCatalog}
          >
            <span class="material-symbols-outlined" style="font-size: 16px;"
              >photo_library</span
            >
            <span>{t("darkroom.backToCatalogBtn")}</span>
          </button>
        {:else}
          {#if onPickGallery}
            <button
              type="button"
              class="archival-btn-primary"
              onclick={onPickGallery}
              disabled={isLoadingPhotos}
            >
              <span class="material-symbols-outlined" style="font-size: 16px;"
                >photo_library</span
              >
              <span
                >{isLoadingPhotos
                  ? t("darkroom.parsingRaw")
                  : t("catalog.heroPickGallery")}</span
              >
            </button>
          {/if}
          {#if onPickDirectory}
            <button
              type="button"
              class={onPickGallery ? "empty-ghost-btn font-mono" : "archival-btn-primary"}
              onclick={onPickDirectory}
              disabled={isLoadingPhotos}
            >
              <span class="material-symbols-outlined" style="font-size: 16px;"
                >folder_open</span
              >
              <span
                >{isLoadingPhotos
                  ? t("darkroom.parsingRaw")
                  : t("darkroom.openPhotoDir")}</span
              >
            </button>
          {/if}
        {/if}
        {#if onRefreshMounts}
          <button
            type="button"
            class="empty-ghost-btn font-mono"
            onclick={onRefreshMounts}
            disabled={isScanningMounts}
          >
            <span class="material-symbols-outlined" style="font-size: 16px;"
              >cable</span
            >
            <span
              >{isScanningMounts
                ? t("darkroom.searchingMounts")
                : t("darkroom.rescanMounts")}</span
            >
          </button>
        {/if}
      </div>

      {#if !hasApiKey && onOpenVault}
        <div class="key-vault-empty-banner font-mono">
          <div class="banner-left">
            <span class="material-symbols-outlined banner-icon"
              >vpn_key_alert</span
            >
            <div class="banner-texts">
              <span class="banner-title">{t("darkroom.noKeyTitle")}</span>
              <span class="banner-desc"
                >{t("darkroom.noKeyDesc")}</span
              >
            </div>
          </div>
          <button
            type="button"
            class="banner-action-hint font-mono"
            onclick={onOpenVault}
          >
            <span>{t("darkroom.configNow")}</span>
          </button>
        </div>
      {/if}
    </div>
  {/if}
</div>

<!-- PERSISTENT BOTTOM CONTACT SHEET LIGHT-TABLE STRIP (FILTERED BY SELECTION) -->
<footer
  class="contact-sheet-strip hairline-t"
  class:mobile-drawer-split={isMobileDrawerOpen}
  class:mobile-collapsed={isMobileStripCollapsed}
>
  <button
    type="button"
    class="mobile-strip-toggle font-mono"
    onclick={() => (isMobileStripCollapsed = !isMobileStripCollapsed)}
    aria-expanded={!isMobileStripCollapsed}
  >
    <span class="mobile-strip-count" class:amber={flaggedCount > 0}>
      {activeQueueIndex >= 0 ? activeQueueIndex + 1 : 0} / {activeQueue.length}
      {flaggedCount > 0 ? t("darkroom.queuePicked") : t("darkroom.queueAll")}
    </span>
    <span class="material-symbols-outlined mobile-strip-chevron"
      >{isMobileStripCollapsed
        ? "keyboard_arrow_up"
        : "keyboard_arrow_down"}</span
    >
  </button>
  <div class="strip-header font-mono">
    <div class="strip-info-left">
      <span class="strip-label">CONTACT SHEET // EXPOSURE RACK</span>
      <span class="strip-count" class:amber={flaggedCount > 0}>
        {activeQueue.length} FRAMES {flaggedCount > 0
          ? t("darkroom.queuePicked")
          : t("darkroom.queueAll")}
      </span>
    </div>
    <div class="strip-actions-right">
      <button
        type="button"
        class="strip-ctrl-btn"
        onclick={() => photoLibrary.selectAdjacentPhoto(-1)}
        title={t("darkroom.prevTitle")}
      >
        <span class="material-symbols-outlined" style="font-size: 14px;"
          >arrow_back</span
        >
        <span>{t("darkroom.prevBtn")}</span>
      </button>
      <button
        type="button"
        class="strip-ctrl-btn"
        onclick={() => photoLibrary.selectAdjacentPhoto(1)}
        title={t("darkroom.nextTitle")}
      >
        <span>{t("darkroom.nextBtn")}</span>
        <span class="material-symbols-outlined" style="font-size: 14px;"
          >arrow_forward</span
        >
      </button>
      {#if onGoToCatalog}
        <button
          type="button"
          class="strip-ctrl-btn highlight"
          onclick={onGoToCatalog}
          title={t("darkroom.reselectTitle")}
        >
          <span class="material-symbols-outlined" style="font-size: 14px;"
            >grid_view</span
          >
          <span>{t("darkroom.reselectBtn")}</span>
        </button>
      {/if}
    </div>
  </div>
  <div class="strip-frames-scroll custom-scroll" bind:this={stripScrollRef}>
    {#if activeQueue.length > 0}
      {#each activeQueue as plate (plate.id)}
        {@const isGraded = !!(
          plate.tuning ||
          plate.gradedThumbnail ||
          (plate.appliedProfile &&
            plate.appliedProfile !== "Profile_00_StandardNatural") ||
          plate.crop
        )}
        {@const isAiDeveloping =
          aiPipeline.isAiAnalyzing && aiPipeline.analyzingPhotoId === plate.id}
        {@const aiPhaseTag = aiPipeline.isTwoPhaseActive
          ? aiPipeline.analyzingPhase === "pass2_critic"
            ? "P2"
            : "P1"
          : "AI"}
        <button
          type="button"
          class="film-frame-card"
          class:selected={plate.selected}
          class:is-graded={isGraded}
          class:is-ai-developing={isAiDeveloping}
          class:is-phase2={isAiDeveloping && aiPipeline.analyzingPhase === "pass2_critic"}
          onclick={() => onSelectPhoto(plate)}
        >
          <div class="film-frame-outer">
            <img
              src={plate.gradedThumbnail || plate.thumbnail}
              alt={plate.filename}
              class="film-frame-thumb"
            />
            {#if isAiDeveloping}
              <span
                class="frame-ai-badge font-mono"
                class:p2={aiPipeline.analyzingPhase === "pass2_critic"}
                title="AI 正在顯影調整此相片"
              >
                {aiPhaseTag}
              </span>
            {:else if isGraded}
              <span class="frame-graded-badge" title={t("darkroom.badgeGradedTitle")}></span>
            {/if}
            {#if plate.flagged}
              <span class="frame-flag-badge" title={t("darkroom.badgeFlaggedTitle")}>★</span>
            {/if}
          </div>
          <div class="film-frame-meta font-mono">
            <span class="frame-num">{plate.frameNo}</span>
            <span class="frame-tag"
              >{plate.camera ? plate.camera.split(" ")[0] : "RAW"}</span
            >
          </div>
        </button>
      {/each}
    {:else}
      <div class="empty-strip-hint font-mono">
        <span class="material-symbols-outlined" style="font-size: 14px;"
          >exposure_zero</span
        >
        <span>{t("darkroom.stripEmptyHint")}</span>
      </div>
    {/if}
  </div>
</footer>

<style>
  .photo-stage-viewport {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 24px;
    position: relative;
    overflow: hidden;
  }

  .export-notice-banner {
    position: absolute;
    top: 16px;
    background-color: var(--surface-overlay);
    padding: 8px 16px;
    border-radius: var(--radius-sm);
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: var(--parchment-bright);
    z-index: 10;
    box-shadow: 0 4px 20px rgba(0, 0, 0, 0.6);
  }

  .plate-canvas-wrapper {
    position: relative;
    width: 100%;
    height: 100%;
    max-width: 100%;
    max-height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    background-color: #08090b;
    border-radius: var(--radius-sm);
    overflow: hidden;
    box-shadow:
      inset 0 0 100px rgba(0, 0, 0, 0.8),
      0 16px 48px rgba(0, 0, 0, 0.7);
  }

  .plate-canvas-wrapper.is-side-by-side {
    flex-direction: row;
    gap: 14px;
    padding: 56px 14px 48px 14px;
    align-items: stretch;
  }

  .source-hidden-img {
    position: absolute;
    width: 1px;
    height: 1px;
    opacity: 0;
    pointer-events: none;
  }

  .media-crop-zoom-layer {
    display: flex;
    align-items: center;
    justify-content: center;
    transition: transform 0.22s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .viewport-media-frame {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    max-width: 95%;
    max-height: 88%;
  }

  .media-crop-clip-layer {
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    overflow: hidden;
    border-radius: 2px;
    box-shadow: 0 12px 40px rgba(0, 0, 0, 0.85);
  }

  .plate-render-canvas,
  .plate-render-img {
    width: 100%;
    height: 100%;
    object-fit: contain;
    display: block;
    user-select: none;
    -webkit-user-drag: none;
    transition: transform 0.2s ease;
  }

  .diptych-pane.left .plate-render-img {
    max-width: 95%;
    max-height: 88%;
    width: auto;
    height: auto;
    border-radius: 2px;
    box-shadow: 0 12px 40px rgba(0, 0, 0, 0.85);
  }

  .canvas-hidden {
    position: absolute;
    opacity: 0;
    pointer-events: none;
  }

  .plate-tag-bar {
    position: absolute;
    top: 14px;
    left: 16px;
    right: 16px;
    display: flex;
    justify-content: space-between;
    align-items: center;
    pointer-events: none;
    z-index: 20;
  }
  .plate-tag-bar > * {
    pointer-events: auto;
  }
  .plate-id-badge {
    background-color: rgba(14, 15, 18, 0.82);
    backdrop-filter: blur(12px);
    -webkit-backdrop-filter: blur(12px);
    border: 1px solid rgba(255, 255, 255, 0.1);
    padding: 6px 12px;
    border-radius: var(--radius-sm);
    font-size: 11px;
    display: flex;
    align-items: center;
    gap: 10px;
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.5);
  }
  .film-code {
    color: var(--amber-highlight);
    font-weight: 600;
  }
  .film-file {
    color: var(--parchment-bright);
    letter-spacing: 0.05em;
  }

  .plate-profile-badge {
    background-color: rgba(14, 15, 18, 0.82);
    backdrop-filter: blur(12px);
    -webkit-backdrop-filter: blur(12px);
    border: 1px solid rgba(255, 255, 255, 0.1);
    padding: 6px 12px;
    border-radius: var(--radius-sm);
    font-size: 11px;
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--parchment-bright);
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.5);
  }
  .profile-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
  }

  .ab-toggle-btn {
    position: absolute;
    bottom: 48px;
    right: 14px;
    background-color: rgba(18, 19, 23, 0.88);
    backdrop-filter: blur(12px);
    -webkit-backdrop-filter: blur(12px);
    color: var(--parchment-bright);
    border: 1px solid rgba(255, 255, 255, 0.12);
    padding: 6px 12px;
    border-radius: var(--radius-sm);
    cursor: pointer;
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 10.5px;
    box-shadow: 0 6px 20px rgba(0, 0, 0, 0.6);
    transition: all 0.15s ease;
    z-index: 12;
  }
  .ab-toggle-btn.active,
  .ab-toggle-btn:hover {
    background-color: var(--primary-indigo);
    color: var(--canvas-base);
    border-color: var(--primary-indigo);
  }

  /* FILM REBATE OPTICAL TELEMETRY SLATE */
  .plate-rebate-bar {
    position: absolute;
    bottom: 12px;
    left: 14px;
    right: 14px;
    background-color: rgba(12, 13, 16, 0.85);
    backdrop-filter: blur(12px);
    -webkit-backdrop-filter: blur(12px);
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: var(--radius-sm);
    padding: 6px 12px;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    z-index: 15;
    box-shadow: 0 4px 20px rgba(0, 0, 0, 0.65);
    pointer-events: auto;
  }

  .rebate-camera-block {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    color: var(--parchment-bright);
    min-width: 0;
    max-width: 45%;
  }
  .rebate-camera-icon {
    font-size: 14px;
    color: var(--amber-highlight);
    flex-shrink: 0;
  }
  .rebate-camera-model {
    font-weight: 600;
    letter-spacing: 0.03em;
  }
  .rebate-sep {
    color: var(--parchment-dim);
    opacity: 0.4;
  }
  .rebate-lens {
    color: var(--parchment-muted);
    font-size: 10.5px;
  }

  .rebate-optical-chips {
    display: flex;
    align-items: center;
    gap: 5px;
    flex-shrink: 0;
  }
  .rebate-chip {
    font-size: 10.5px;
    padding: 2px 6px;
    background-color: rgba(255, 255, 255, 0.04);
    border: 1px solid rgba(255, 255, 255, 0.06);
    border-radius: 2px;
    color: var(--parchment-muted);
    letter-spacing: 0.04em;
  }
  .rebate-chip.highlight {
    color: var(--parchment-bright);
    font-weight: 500;
  }
  .rebate-chip.amber {
    color: var(--amber-highlight);
    font-weight: 600;
    border-color: rgba(212, 163, 115, 0.25);
  }
  .rebate-chip.dim {
    color: var(--parchment-dim);
    font-size: 9.5px;
  }

  .rebate-detail-btn {
    display: flex;
    align-items: center;
    gap: 3px;
    padding: 2px 6px;
    background-color: var(--surface-elevated);
    border: 1px solid var(--hairline-slate);
    border-radius: 2px;
    color: var(--parchment-dim);
    font-size: 10px;
    cursor: pointer;
    transition: all 0.15s ease;
  }
  .rebate-detail-btn:hover,
  .rebate-detail-btn.active {
    color: var(--amber-highlight);
    border-color: var(--amber-highlight);
    background-color: var(--surface-overlay);
  }

  .rebate-exif-popover {
    position: absolute;
    bottom: calc(100% + 8px);
    right: 0;
    width: 290px;
    background-color: rgba(14, 15, 19, 0.94);
    backdrop-filter: blur(16px);
    -webkit-backdrop-filter: blur(16px);
    border: 1px solid var(--hairline-slate);
    border-radius: var(--radius-sm);
    padding: 10px 12px;
    box-shadow: 0 10px 32px rgba(0, 0, 0, 0.85);
    z-index: 25;
  }
  .popover-title {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 9.5px;
    letter-spacing: 0.08em;
    color: var(--amber-highlight);
    padding-bottom: 6px;
    border-bottom: 1px solid var(--hairline-slate);
    margin-bottom: 8px;
  }
  .popover-close-btn {
    background: transparent;
    border: none;
    color: var(--parchment-dim);
    cursor: pointer;
    display: flex;
    align-items: center;
  }
  .popover-close-btn:hover {
    color: var(--parchment-bright);
  }
  .popover-grid {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .pop-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 10px;
  }
  .pop-row span {
    color: var(--parchment-dim);
  }
  .pop-row strong {
    color: var(--parchment-bright);
    font-weight: 500;
  }

  .mobile-strip-toggle {
    display: none;
  }

  /* BOTTOM CONTACT SHEET STRIP */
  .contact-sheet-strip {
    height: var(--contact-strip-height);
    background-color: var(--surface-panel);
    display: flex;
    flex-direction: column;
    padding: 6px 12px;
    flex-shrink: 0;
  }
  .strip-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 10px;
    color: var(--parchment-dim);
    margin-bottom: 6px;
    letter-spacing: 0.08em;
  }
  .strip-info-left {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .strip-count.amber {
    color: var(--amber-highlight);
    font-weight: 600;
  }
  .strip-actions-right {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .strip-ctrl-btn {
    background-color: var(--surface-elevated);
    border: 1px solid var(--hairline-slate);
    color: var(--parchment-dim);
    padding: 3px 8px;
    border-radius: var(--radius-xs);
    font-size: 10px;
    cursor: pointer;
    display: flex;
    align-items: center;
    gap: 4px;
    transition: all 0.15s ease;
  }
  .strip-ctrl-btn:hover {
    color: var(--parchment-bright);
    background-color: var(--surface-overlay);
    border-color: var(--parchment-dim);
  }
  .strip-ctrl-btn.highlight {
    color: var(--amber-highlight);
    border-color: rgba(226, 157, 82, 0.4);
    background-color: rgba(226, 157, 82, 0.1);
  }
  .strip-ctrl-btn.highlight:hover {
    background-color: rgba(226, 157, 82, 0.2);
  }
  .strip-frames-scroll {
    display: flex;
    gap: 8px;
    overflow-x: auto;
    padding-bottom: 2px;
  }
  .film-frame-card {
    display: flex;
    flex-direction: column;
    align-items: center;
    cursor: pointer;
    flex-shrink: 0;
    background: transparent;
    border: none;
    padding: 0;
    outline: none;
  }
  .film-frame-outer {
    width: 64px;
    height: 48px;
    border: 1px solid var(--hairline-slate);
    overflow: hidden;
    position: relative;
    border-radius: 0;
  }
  .film-frame-thumb {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .film-frame-card.selected .film-frame-outer {
    border: 1.5px solid var(--amber-highlight);
    outline: 1px solid var(--canvas-base);
  }
  .film-frame-meta {
    display: flex;
    gap: 4px;
    font-size: 9px;
    color: var(--parchment-dim);
    margin-top: 2px;
  }
  .film-frame-card.selected .frame-num {
    color: var(--amber-highlight);
    font-weight: 600;
  }
  .film-frame-card.is-ai-developing .film-frame-outer {
    border: 1.5px solid var(--amber-highlight);
    box-shadow: 0 0 10px rgba(226, 157, 82, 0.45);
    animation: film-ai-pulse 1.4s ease-in-out infinite;
  }
  .film-frame-card.is-ai-developing.is-phase2 .film-frame-outer {
    border-color: #60a5fa;
    box-shadow: 0 0 10px rgba(96, 165, 250, 0.45);
  }
  .frame-ai-badge {
    position: absolute;
    left: 3px;
    top: 3px;
    font-size: 8.5px;
    font-weight: 700;
    line-height: 1;
    padding: 2px 4px;
    border-radius: 3px;
    background: rgba(15, 17, 22, 0.9);
    color: var(--amber-highlight);
    border: 1px solid rgba(226, 157, 82, 0.65);
  }
  .frame-ai-badge.p2 {
    color: #93c5fd;
    border-color: rgba(96, 165, 250, 0.7);
  }
  @keyframes film-ai-pulse {
    0%, 100% { opacity: 1; }
    50% { opacity: 0.78; }
  }

  /* KEY VAULT GUIDANCE BANNER */
  .key-vault-empty-banner {
    margin-top: 24px;
    width: 100%;
    padding: 12px 16px;
    background: rgba(226, 157, 82, 0.05);
    border: none;
    border-left: 2px solid var(--amber-highlight);
    border-radius: var(--radius-sm);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    text-align: left;
    box-sizing: border-box;
  }
  .key-vault-empty-banner .banner-left {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }
  .key-vault-empty-banner .banner-icon {
    font-size: 20px;
    color: var(--amber-highlight);
    flex-shrink: 0;
  }
  .key-vault-empty-banner .banner-texts {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .key-vault-empty-banner .banner-title {
    font-size: 12px;
    font-weight: 600;
    color: var(--amber-highlight);
    letter-spacing: 0.04em;
  }
  .key-vault-empty-banner .banner-desc {
    font-size: 11px;
    color: var(--parchment-muted);
    line-height: 1.4;
  }
  .key-vault-empty-banner .banner-action-hint {
    background: transparent;
    border: none;
    color: var(--amber-highlight);
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
    padding: 4px 8px;
    transition: all 0.15s ease;
  }
  .key-vault-empty-banner .banner-action-hint:hover {
    transform: translateX(2px);
    color: #f0a855;
  }

  /* EMPTY STAGE & STRIP */
  .empty-stage-box {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 48px 32px;
    background-color: var(--surface-panel);
    border: 1px solid var(--hairline-slate);
    border-radius: var(--radius-md);
    max-width: 520px;
    text-align: center;
    box-shadow: 0 16px 36px rgba(0, 0, 0, 0.4);
  }

  .empty-ghost-btn {
    background: transparent;
    border: none;
    color: var(--parchment-muted);
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    cursor: pointer;
    padding: 8px 12px;
    transition: all 0.15s ease;
    border-radius: var(--radius-xs);
  }
  .empty-ghost-btn:hover {
    color: var(--parchment-bright);
    background: rgba(255, 255, 255, 0.04);
  }
  .empty-stage-icon {
    font-size: 56px;
    color: var(--parchment-dim);
    margin-bottom: 16px;
    opacity: 0.7;
  }
  .empty-stage-title {
    font-size: 20px;
    color: var(--parchment-bright);
    margin: 0 0 8px 0;
  }
  .empty-stage-desc {
    font-size: 13px;
    color: var(--parchment-muted);
    line-height: 1.6;
    margin: 0 0 24px 0;
  }
  .empty-actions {
    display: flex;
    gap: 12px;
    flex-wrap: wrap;
    justify-content: center;
  }
  .empty-strip-hint {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 11px;
    color: var(--parchment-dim);
    padding: 12px 4px;
  }

  /* STAGE HUD TOOLBAR (DIFF & CROP) - 懸浮於照片上方中央 */
  .stage-hud-bar {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 3px 8px;
    background-color: rgba(14, 15, 18, 0.88);
    backdrop-filter: blur(12px);
    -webkit-backdrop-filter: blur(12px);
    border: 1px solid rgba(255, 255, 255, 0.12);
    border-radius: var(--radius-sm);
    font-size: 11px;
    pointer-events: auto;
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.5);
    z-index: 15;
  }
  .hud-left {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .hud-title {
    color: var(--parchment-dim);
    font-size: 10px;
    letter-spacing: 0.06em;
  }
  .diff-btn-group {
    display: flex;
    align-items: center;
    background-color: var(--canvas-base);
    border: 1px solid var(--hairline-slate);
    border-radius: var(--radius-xs);
    padding: 2px;
    gap: 2px;
  }
  .diff-mode-btn {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 3px 8px;
    background: transparent;
    border: none;
    border-radius: 2px;
    color: var(--parchment-dim);
    font-size: 10px;
    cursor: pointer;
    transition: all 0.15s ease;
  }
  .diff-mode-btn:hover {
    color: var(--parchment-bright);
    background-color: var(--surface-elevated);
  }
  .diff-mode-btn.active {
    background-color: var(--surface-overlay);
    color: var(--amber-highlight);
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.5);
  }
  .hud-right {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .crop-toggle-btn,
  .flag-toggle-btn {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 3px 8px;
    background-color: var(--surface-elevated);
    border: 1px solid var(--hairline-slate);
    border-radius: var(--radius-xs);
    color: var(--parchment-muted);
    font-size: 10.5px;
    cursor: pointer;
    transition: all 0.15s ease;
  }
  .flag-toggle-btn {
    padding: 3px 6px;
  }
  .crop-toggle-btn:hover,
  .flag-toggle-btn:hover {
    color: var(--parchment-bright);
    border-color: var(--parchment-dim);
  }
  .crop-toggle-btn.active,
  .flag-toggle-btn.active {
    background-color: rgba(212, 163, 115, 0.18);
    color: var(--amber-highlight);
    border-color: var(--amber-highlight);
  }

  /* SIDE-BY-SIDE DIPTYCH DIFF */
  .diptych-pane {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    overflow: hidden;
  }

  .plate-canvas-wrapper.is-side-by-side .diptych-pane {
    flex: 1 1 50%;
    height: 100%;
    min-width: 0;
    background-color: #0b0c0e;
    border: 1px solid var(--hairline-slate);
    border-radius: var(--radius-xs);
    box-shadow: inset 0 0 30px rgba(0, 0, 0, 0.7);
  }

  .plate-canvas-wrapper:not(.is-side-by-side) .diptych-pane {
    flex: 1 1 100%;
    width: 100%;
    height: 100%;
    border: none;
    background-color: transparent;
  }

  .diptych-badge {
    position: absolute;
    top: 10px;
    left: 10px;
    font-size: 10px;
    padding: 3px 8px;
    background: rgba(18, 19, 22, 0.88);
    backdrop-filter: blur(6px);
    -webkit-backdrop-filter: blur(6px);
    border: 1px solid var(--hairline-slate);
    color: var(--parchment-bright);
    z-index: 5;
    letter-spacing: 0.05em;
    border-radius: 2px;
  }
  .diptych-badge.amber {
    color: var(--amber-highlight);
    border-color: var(--amber-highlight);
  }

  /* SPLIT CURTAIN DIFF */
  .split-original-layer {
    position: absolute;
    inset: 0;
    pointer-events: none;
    z-index: 2;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .split-label {
    position: absolute;
    bottom: 12px;
    font-size: 10px;
    padding: 3px 8px;
    background: rgba(18, 19, 22, 0.85);
    border: 1px solid var(--hairline-slate);
    letter-spacing: 0.06em;
    pointer-events: none;
  }
  .split-label.original {
    left: 12px;
    color: var(--parchment-muted);
  }
  .split-label.graded {
    right: 12px;
    color: var(--amber-highlight);
    border-color: var(--amber-highlight);
    z-index: 1;
  }
  .split-divider-line {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 2px;
    background-color: var(--amber-highlight);
    box-shadow: 0 0 8px rgba(212, 163, 115, 0.6);
    cursor: ew-resize;
    z-index: 6;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .split-handle-grip {
    width: 26px;
    height: 26px;
    border-radius: 50%;
    background-color: var(--surface-panel);
    border: 1px solid var(--amber-highlight);
    color: var(--amber-highlight);
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 13px;
    font-weight: 700;
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.8);
    user-select: none;
  }

  /* INTERACTIVE CROP OVERLAY */
  .crop-overlay-stage {
    position: absolute;
    inset: 0;
    pointer-events: none;
    z-index: 4;
  }
  .crop-box-element {
    position: absolute;
    border: 1px solid var(--amber-highlight);
    box-shadow: 0 0 0 9999px rgba(0, 0, 0, 0.65);
    pointer-events: auto;
    cursor: move;
  }
  .crop-grid-line {
    position: absolute;
    background-color: rgba(232, 228, 220, 0.25);
    pointer-events: none;
  }
  .crop-grid-line.v1 {
    top: 0;
    bottom: 0;
    left: 33.33%;
    width: 1px;
  }
  .crop-grid-line.v2 {
    top: 0;
    bottom: 0;
    left: 66.66%;
    width: 1px;
  }
  .crop-grid-line.h1 {
    left: 0;
    right: 0;
    top: 33.33%;
    height: 1px;
  }
  .crop-grid-line.h2 {
    left: 0;
    right: 0;
    top: 66.66%;
    height: 1px;
  }

  .crop-handle {
    position: absolute;
    width: 14px;
    height: 14px;
    background-color: var(--amber-highlight);
    border: 1px solid #121316;
  }
  .crop-handle.nw {
    top: -7px;
    left: -7px;
    cursor: nwse-resize;
  }
  .crop-handle.ne {
    top: -7px;
    right: -7px;
    cursor: nesw-resize;
  }
  .crop-handle.se {
    bottom: -7px;
    right: -7px;
    cursor: nwse-resize;
  }
  .crop-handle.sw {
    bottom: -7px;
    left: -7px;
    cursor: nesw-resize;
  }
  .crop-handle.edge-n {
    top: -5px;
    left: 50%;
    transform: translateX(-50%);
    width: 24px;
    height: 8px;
    cursor: ns-resize;
    border-radius: 2px;
  }
  .crop-handle.edge-s {
    bottom: -5px;
    left: 50%;
    transform: translateX(-50%);
    width: 24px;
    height: 8px;
    cursor: ns-resize;
    border-radius: 2px;
  }
  .crop-handle.edge-w {
    left: -5px;
    top: 50%;
    transform: translateY(-50%);
    width: 8px;
    height: 24px;
    cursor: ew-resize;
    border-radius: 2px;
  }
  .crop-handle.edge-e {
    right: -5px;
    top: 50%;
    transform: translateY(-50%);
    width: 8px;
    height: 24px;
    cursor: ew-resize;
    border-radius: 2px;
  }

  .zoom-hud-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 3px 8px;
    background: transparent;
    border: 1px solid var(--hairline-slate);
    border-radius: var(--radius-xs);
    color: var(--parchment-dim);
    font-size: 10px;
    cursor: pointer;
    transition: all 0.15s ease;
  }
  .zoom-hud-btn:hover {
    color: var(--parchment-bright);
    background-color: var(--surface-overlay);
    border-color: var(--parchment-muted);
  }
  .zoom-hud-btn.zoomed {
    color: var(--amber-highlight);
    border-color: var(--amber-highlight);
    background-color: rgba(212, 163, 115, 0.12);
  }
  .plate-canvas-wrapper.is-zoomed {
    cursor: grab;
  }
  .plate-canvas-wrapper.is-zoomed:active {
    cursor: grabbing;
  }

  .crop-readout {
    position: absolute;
    bottom: -22px;
    left: 0;
    font-size: 9.5px;
    color: var(--amber-highlight);
    background: rgba(18, 19, 22, 0.9);
    padding: 1px 6px;
    border-radius: 2px;
    white-space: nowrap;
    border: 1px solid var(--hairline-slate);
  }
  .mobile-ai-status-pill {
    display: none;
  }
  /* ── 行動端暗房觸控與排版優化 (Mobile Darkroom Responsive Layout) ── */
  @media (max-width: 768px) {
    .key-vault-empty-banner {
      flex-direction: column;
      align-items: stretch;
      gap: 12px;
      padding: 14px;
    }
    .key-vault-empty-banner .banner-action-hint {
      width: 100%;
      padding: 8px 10px;
      font-size: 12px;
      text-align: center;
    }
    .photo-stage-viewport {
      padding: 6px;
      gap: 6px;
      overflow: hidden;
    }

    .plate-canvas-wrapper {
      flex: 1;
      min-height: 0;
      height: auto;
      -webkit-touch-callout: none;
      -webkit-user-select: none;
      user-select: none;
      touch-action: manipulation;
    }

    /* 行動端畫布下方單行 AI 進度／判讀結果小膠囊 */
    .mobile-ai-status-pill {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 6px;
      width: 100%;
      height: 30px;
      padding: 0 10px;
      background-color: rgba(16, 17, 21, 0.92);
      border: 1px solid var(--hairline-slate);
      border-radius: 999px;
      position: relative;
      overflow: hidden;
      flex-shrink: 0;
    }
    .mobile-ai-status-pill.is-running {
      border-color: rgba(226, 157, 82, 0.55);
      background-color: rgba(226, 157, 82, 0.08);
      height: 34px;
      padding: 0 8px 0 4px;
    }
    .mobile-ai-status-pill.is-running.is-phase2 {
      border-color: rgba(96, 165, 250, 0.6);
      background-color: rgba(96, 165, 250, 0.09);
    }
    .ai-pill-thumb-wrap {
      position: relative;
      width: 26px;
      height: 26px;
      border-radius: 999px;
      overflow: hidden;
      flex-shrink: 0;
      border: 1px solid rgba(226, 157, 82, 0.65);
      background: var(--surface-elevated);
    }
    .mobile-ai-status-pill.is-phase2 .ai-pill-thumb-wrap {
      border-color: rgba(96, 165, 250, 0.75);
    }
    .ai-pill-thumb-img {
      width: 100%;
      height: 100%;
      object-fit: cover;
      display: block;
    }
    .ai-pill-phase-tag {
      position: absolute;
      inset: 0;
      display: flex;
      align-items: center;
      justify-content: center;
      font-size: 8.5px;
      font-weight: 700;
      color: #fff;
      background: rgba(12, 14, 18, 0.52);
      text-shadow: 0 1px 2px rgba(0, 0, 0, 0.8);
    }
    .ai-pill-phase-tag.p2 {
      color: #bfdbfe;
    }
    .mobile-ai-status-pill.is-done {
      border-color: rgba(212, 163, 115, 0.35);
    }
    .ai-pill-main {
      flex: 1;
      min-width: 0;
      display: flex;
      align-items: center;
      gap: 6px;
      background: transparent;
      border: none;
      padding: 0;
      color: var(--parchment-muted);
      font-family: inherit;
      font-size: 10.5px;
      text-align: left;
      cursor: pointer;
    }
    .mobile-ai-status-pill.is-running .ai-pill-main,
    .mobile-ai-status-pill.is-done .ai-pill-main {
      color: var(--parchment-bright);
    }
    .ai-pill-icon {
      font-size: 14px;
      color: var(--amber-highlight);
      flex-shrink: 0;
    }
    .ai-pill-icon.spin {
      animation: ai-pill-spin 1.1s linear infinite;
    }
    @keyframes ai-pill-spin {
      from {
        transform: rotate(0deg);
      }
      to {
        transform: rotate(360deg);
      }
    }
    .ai-pill-text {
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
    .ai-pill-chevron {
      font-size: 14px;
      color: var(--parchment-dim);
      flex-shrink: 0;
      pointer-events: none;
    }
    .ai-pill-restore-btn {
      display: inline-flex;
      align-items: center;
      gap: 3px;
      padding: 2px 7px;
      border-radius: 999px;
      border: 1px solid rgba(226, 157, 82, 0.45);
      background: rgba(226, 157, 82, 0.14);
      color: var(--amber-highlight);
      font-size: 10px;
      flex-shrink: 0;
      cursor: pointer;
    }
    .ai-pill-progress-bar {
      position: absolute;
      left: 0;
      bottom: 0;
      height: 2px;
      background: linear-gradient(90deg, var(--amber-highlight), #f5c37e);
      transition: width 0.25s ease;
      pointer-events: none;
    }

    .mobile-ai-status-pill.is-detail-open {
      border-color: var(--amber-highlight);
      background-color: rgba(212, 163, 115, 0.14);
    }

    .mobile-ai-detail-backdrop {
      position: fixed;
      inset: 0;
      background: rgba(0, 0, 0, 0.55);
      backdrop-filter: blur(2px);
      z-index: 1040;
    }

    .mobile-ai-detail-sheet {
      position: fixed;
      left: 10px;
      right: 10px;
      bottom: calc(58px + env(safe-area-inset-bottom, 0px));
      max-height: 62dvh;
      display: flex;
      flex-direction: column;
      background: rgba(16, 17, 21, 0.97);
      backdrop-filter: blur(14px);
      border: 1px solid rgba(212, 163, 115, 0.35);
      border-radius: 14px;
      box-shadow: 0 12px 36px rgba(0, 0, 0, 0.85);
      z-index: 1050;
      overflow: hidden;
      animation: mobile-ai-detail-in 0.18s cubic-bezier(0.16, 1, 0.3, 1);
    }

    @keyframes mobile-ai-detail-in {
      from {
        opacity: 0;
        transform: translateY(10px);
      }
      to {
        opacity: 1;
        transform: translateY(0);
      }
    }

    .mobile-ai-detail-header {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 8px;
      padding: 11px 12px;
      background: rgba(255, 255, 255, 0.02);
      flex-shrink: 0;
    }

    .mobile-ai-detail-title-row {
      display: flex;
      align-items: center;
      gap: 7px;
      min-width: 0;
      flex: 1;
    }

    .mobile-ai-detail-dot {
      width: 7px;
      height: 7px;
      border-radius: 50%;
      background: var(--amber-highlight);
      box-shadow: 0 0 8px rgba(212, 163, 115, 0.65);
      flex-shrink: 0;
    }

    .mobile-ai-detail-title {
      font-size: 11.5px;
      font-weight: 600;
      color: var(--parchment-bright);
      letter-spacing: 0.02em;
      white-space: nowrap;
    }

    .mobile-ai-detail-mood {
      font-size: 10px;
      color: var(--amber-highlight);
      background: rgba(212, 163, 115, 0.12);
      border: 1px solid rgba(212, 163, 115, 0.3);
      padding: 1px 7px;
      border-radius: 999px;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }

    .mobile-ai-detail-close {
      display: inline-flex;
      align-items: center;
      justify-content: center;
      width: 26px;
      height: 26px;
      border-radius: 999px;
      border: 1px solid var(--hairline-slate);
      background: rgba(255, 255, 255, 0.04);
      color: var(--parchment-dim);
      cursor: pointer;
      flex-shrink: 0;
    }

    .mobile-ai-detail-body {
      padding: 12px;
      overflow-y: auto;
      display: flex;
      flex-direction: column;
      gap: 10px;
      min-height: 0;
    }

    .mobile-ai-detail-summary {
      display: grid;
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: 8px;
    }

    .mobile-ai-summary-cell {
      display: flex;
      flex-direction: column;
      gap: 3px;
      padding: 8px 10px;
      border-radius: 8px;
      background: rgba(255, 255, 255, 0.03);
      border: 1px solid var(--hairline-slate);
      min-width: 0;
    }

    .mobile-ai-summary-label {
      font-size: 9.5px;
      color: var(--parchment-dim);
      text-transform: uppercase;
      letter-spacing: 0.04em;
    }

    .mobile-ai-summary-value {
      font-size: 12.5px;
      color: var(--parchment-bright);
      font-weight: 600;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }

    .mobile-ai-summary-value.profile {
      font-size: 11.5px;
      color: var(--amber-highlight);
    }

    .mobile-ai-detail-block {
      display: flex;
      flex-direction: column;
      gap: 5px;
      padding: 9px 10px;
      border-radius: 8px;
      background: rgba(212, 163, 115, 0.06);
      border: 1px solid rgba(212, 163, 115, 0.18);
    }

    .mobile-ai-detail-block.crop {
      background: rgba(96, 165, 250, 0.06);
      border-color: rgba(96, 165, 250, 0.2);
    }

    .mobile-ai-block-title {
      display: flex;
      align-items: center;
      gap: 5px;
      font-size: 10.5px;
      color: var(--amber-highlight);
      font-weight: 600;
    }

    .mobile-ai-detail-block.crop .mobile-ai-block-title {
      color: #93c5fd;
    }

    .mobile-ai-block-text {
      margin: 0;
      font-size: 12.5px;
      line-height: 1.55;
      color: var(--parchment-bright);
      white-space: pre-wrap;
    }

    .mobile-ai-detail-tags {
      display: flex;
      flex-wrap: wrap;
      gap: 5px;
    }

    .mobile-ai-tag-chip {
      font-size: 10px;
      color: var(--parchment-muted);
      background: rgba(255, 255, 255, 0.04);
      border: 1px solid var(--hairline-slate);
      padding: 2px 7px;
      border-radius: 999px;
    }

    .mobile-ai-detail-actions {
      display: flex;
      align-items: center;
      justify-content: flex-end;
      gap: 8px;
      padding: 10px 12px;
      background: rgba(255, 255, 255, 0.02);
      flex-shrink: 0;
    }

    .mobile-ai-action-secondary,
    .mobile-ai-action-primary {
      display: inline-flex;
      align-items: center;
      justify-content: center;
      gap: 5px;
      padding: 7px 12px;
      border-radius: 8px;
      font-size: 11px;
      font-weight: 600;
      cursor: pointer;
    }

    .mobile-ai-action-secondary {
      background: rgba(226, 157, 82, 0.1);
      border: 1px solid rgba(226, 157, 82, 0.35);
      color: var(--amber-highlight);
    }

    .mobile-ai-action-primary {
      flex: 1;
      background: rgba(212, 163, 115, 0.18);
      border: 1px solid rgba(212, 163, 115, 0.5);
      color: var(--parchment-bright);
    }

    .plate-tag-bar {
      top: 6px;
      left: 6px;
      right: 6px;
      gap: 6px;
      justify-content: space-between;
      align-items: center;
    }

    .plate-id-badge {
      font-size: 10px;
      padding: 4px 7px;
      flex-shrink: 0;
      white-space: nowrap;
    }

    .film-file,
    .plate-profile-badge {
      display: none;
    }

    .stage-hud-bar {
      flex: 1;
      min-width: 0;
      padding: 2px 6px;
      gap: 4px;
      overflow-x: auto;
      scrollbar-width: none;
    }

    .stage-hud-bar::-webkit-scrollbar {
      display: none;
    }

    .hud-left,
    .hud-center,
    .hud-right {
      flex-shrink: 0;
    }

    .hud-left {
      gap: 3px;
    }

    .hud-title {
      display: none;
    }

    .diff-mode-btn,
    .zoom-hud-btn,
    .crop-toggle-btn,
    .flag-toggle-btn {
      font-size: 10px;
      padding: 3px 6px;
      white-space: nowrap;
      flex-shrink: 0;
    }

    /* 原圖比對按鈕：浮動在手機右下方拇指舒適區 */
    .ab-toggle-btn {
      bottom: 42px;
      right: 10px;
      padding: 6px 10px;
      font-size: 11px;
      border-radius: 20px;
      background: rgba(18, 19, 22, 0.85);
      backdrop-filter: blur(8px);
      box-shadow: 0 4px 12px rgba(0, 0, 0, 0.5);
    }

    .ab-shortcut-hint {
      display: none;
    }

    /* 光學遙測條：緊湊橫向滑動，防相機型號折行與焦段重疊 */
    .plate-rebate-bar {
      height: 32px;
      padding: 0 8px;
      gap: 8px;
      font-size: 10px;
      overflow-x: auto;
      scrollbar-width: none;
      white-space: nowrap;
    }

    .plate-rebate-bar::-webkit-scrollbar {
      display: none;
    }

    .rebate-camera-block {
      flex-shrink: 0;
      max-width: 110px;
      white-space: nowrap;
    }

    .rebate-camera-model {
      min-width: 0;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }

    .rebate-lens,
    .rebate-sep,
    .rebate-chip.dim {
      display: none;
    }

    /* 底部底片軌道：手機版移除按鈕列，改為可收合大縮圖軌 */
    .contact-sheet-strip {
      height: auto;
      padding: 0;
    }

    .strip-header {
      display: none;
    }

    .mobile-strip-toggle {
      display: flex;
      align-items: center;
      justify-content: space-between;
      width: 100%;
      height: 26px;
      padding: 0 10px;
      background: transparent;
      border: none;
      color: var(--parchment-dim);
      font-size: 10px;
      letter-spacing: 0.06em;
      cursor: pointer;
      flex-shrink: 0;
    }

    .mobile-strip-count.amber {
      color: var(--amber-highlight);
      font-weight: 600;
    }

    .mobile-strip-chevron {
      font-size: 16px;
      color: var(--parchment-muted);
    }

    .contact-sheet-strip.mobile-collapsed .strip-frames-scroll {
      display: none;
    }

    .strip-frames-scroll {
      padding: 2px 8px 8px;
      gap: 6px;
    }

    .film-frame-card {
      position: relative;
      width: 84px;
      height: auto;
    }

    .film-frame-outer {
      width: 84px;
      height: 64px;
    }

    .film-frame-meta {
      position: absolute;
      left: 3px;
      bottom: 3px;
      margin-top: 0;
      padding: 1px 4px;
      background: rgba(12, 13, 16, 0.72);
      border-radius: 2px;
      font-size: 9px;
      line-height: 1.2;
      pointer-events: none;
    }

    .film-frame-meta .frame-tag {
      display: none;
    }

    /* 手機版展開微調／風格抽屜時，隱藏非必要底欄以最大化上方照片預覽區 */
    .photo-stage-viewport.mobile-drawer-split {
      padding: 4px;
    }

    .photo-stage-viewport.mobile-drawer-split .plate-render-canvas,
    .photo-stage-viewport.mobile-drawer-split .plate-render-img {
      max-width: 98%;
      max-height: 94%;
    }

    .photo-stage-viewport.mobile-drawer-split .plate-rebate-bar,
    .photo-stage-viewport.mobile-drawer-split .mobile-ai-status-pill,
    .contact-sheet-strip.mobile-drawer-split {
      display: none;
    }

    .photo-stage-viewport.mobile-drawer-split .ab-toggle-btn {
      bottom: 10px;
    }
  }
</style>
