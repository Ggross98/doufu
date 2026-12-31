<script lang="ts">
  import { open, confirm, message as showMessage } from "@tauri-apps/plugin-dialog";
  import { convertFileSrc, invoke, isTauri } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import {
    defaultRender,
    pickProject,
    pickSavePath,
    readProject,
    type PdfSource,
    type Project,
    type ProjectAction,
  } from "$lib/project";
  import { onMount } from "svelte";

  import BottomBar from "$lib/components/BottomBar.svelte";
  import HeaderBar from "$lib/components/HeaderBar.svelte";
  import ImageThumbs from "$lib/components/ImageThumbs.svelte";
  import ImageViewer from "$lib/components/ImageViewer.svelte";
  import MessageBanner from "$lib/components/MessageBanner.svelte";
  import PdfImportProgress from "$lib/components/PdfImportProgress.svelte";
  import RegionPanel from "$lib/components/RegionPanel.svelte";

  import type { Region, RegionFilter, Selection } from "$lib/types";
  import {
    startAudioTimer,
    stopAudioTimer,
    getCurrentPlayingRegion,
  } from "$lib/audio";
  import { createRegion } from "$lib/regions";
  import {
    audioFilter,
    clamp,
    clampRegion,
    fileName,
    formatSeconds,
    imageFilter,
    pdfFilter,
    REGION_COLOR,
  } from "$lib/utils";

  let scoreImages = $state<string[]>([]);
  let scorePdf = $state<PdfSource | null>(null);
  let pdfImport = $state<{ name: string; done: number; total: number } | null>(null);
  let audioFile = $state<string | null>(null);
  let message = $state("");
  let activeImageIndex = $state(0);

  let regions = $state<Region[]>([]);
  let selectedRegionId = $state<string | null>(null);
  let regionFilter = $state<RegionFilter>("current");
  let audioRef = $state<HTMLAudioElement | null>(null);
  let audioTime = $state(0);
  let imageSize = $state({
    naturalWidth: 0,
    naturalHeight: 0,
    displayHeight: 0,
  });

  let isPlayingState = $state(false);

  const currentRegions = $derived.by(() =>
    regions.filter((region) => region.pageIndex === activeImageIndex),
  );

  const visibleRegions = $derived.by(() =>
    regionFilter === "all" ? regions : currentRegions,
  );

  const selectedRegion = $derived.by(
    () => regions.find((region) => region.id === selectedRegionId) ?? null,
  );

  let sortedRegionsWithStart = $derived.by(() =>
    regions
      .filter((region) => region.start != null)
      .sort((a, b) => (a.start ?? 0) - (b.start ?? 0)),
  );

  const currentPlaying = $derived.by(() =>
    getCurrentPlayingRegion(sortedRegionsWithStart, audioTime),
  );

  const currentPlayingRegionId = $derived.by(() => currentPlaying?.id ?? null);

  let projectPath = $state<string | null>(null);
  let savedContent = $state<string | null>(null);
  let busy = $state(false);
  let render = $state({ ...defaultRender });
  let showRenderModal = $state(false);
  let isRendering = $state(false);
  let audioKey = $state(0);
  let resumeAt = $state(0);

  // Navigation and playback are saved with the document, but do not dirty it.
  // Only the original PDF belongs in a project, never its temporary page files.
  const content = $derived({
    scoreImages: scorePdf ? [] : scoreImages,
    scorePdf,
    audioFile,
    regions,
    render,
  });
  const fingerprint = $derived(JSON.stringify(content));
  const dirty = $derived(savedContent !== null && savedContent !== fingerprint);
  const projectName = $derived(projectPath ? fileName(projectPath) : "未命名工程");

  onMount(() => {
    savedContent = fingerprint;
    if (!isTauri()) return;
    const listener = getCurrentWindow().onCloseRequested(async (event) => {
      if (busy || isRendering) {
        event.preventDefault();
        return;
      }
      if (!dirty) return;
      event.preventDefault();
      await withProjectLock(async () => {
        if (await canLeaveProject()) await getCurrentWindow().destroy();
      });
    });
    return () => { void listener.then((unlisten) => unlisten()); };
  });

  async function withProjectLock(action: () => Promise<void>) {
    if (busy) return;
    busy = true;
    message = "";
    try {
      await action();
    } catch (error) {
      if (error === "Canceled") return;
      const detail = error instanceof Error ? error.message : String(error);
      await showMessage(detail, { title: "工程操作失败", kind: "error" });
    } finally {
      busy = false;
    }
  }

  async function saveProject(saveAs = false) {
    if (![render.targetWidth, render.targetHeight].every((n) => Number.isInteger(n) && n > 0)) {
      throw new Error("请在「渲染视频」中将宽度和高度设为正整数后再保存。");
    }
    let path = projectPath;
    if (saveAs || !path) {
      path = await pickSavePath(projectPath ?? audioFile ?? scorePdf?.path ?? scoreImages[0]);
      if (!path) return false;
    }
    const project: Project = {
      version: scorePdf ? 2 : 1,
      ...content,
      activeImageIndex,
      selectedRegionId,
      regionFilter,
      audioTime: audioRef?.readyState ? audioRef.currentTime : audioTime,
    };
    const snapshot = fingerprint;
    await invoke("save_project", { path, project: $state.snapshot(project) });
    projectPath = path;
    savedContent = snapshot;
    return true;
  }

  async function canLeaveProject() {
    if (!dirty) return true;
    const choice = await showMessage("是否保存「" + projectName + "」的更改？", {
      title: "未保存的更改",
      kind: "warning",
      buttons: { yes: "保存", no: "不保存", cancel: "取消" },
    });
    if (choice === "保存" || choice === "Yes") return saveProject();
    return choice === "不保存" || choice === "No";
  }

  function resetAudio(path: string | null, time = 0) {
    audioRef?.pause();
    stopAudioTimer();
    isPlayingState = false;
    audioFile = path;
    audioTime = time;
    resumeAt = time;
    audioKey++;
  }

  async function setScore(images: string[], pdfPath?: string, expectedPages?: number) {
    if (pdfPath) {
      const stop = await listen<[number, number]>("pdf-progress", ({ payload }) => {
        if (pdfImport) [pdfImport.done, pdfImport.total] = payload;
      });
      pdfImport = { name: fileName(pdfPath), done: 0, total: 0 };
      try {
        images = await invoke<string[]>("import_pdf", { path: pdfPath, expectedPages });
      } finally {
        pdfImport = null;
        void stop();
      }
    } else if (scorePdf) {
      await invoke("clear_pdf");
    }
    scoreImages = images;
    scorePdf = pdfPath ? { path: pdfPath, pageCount: images.length } : null;
  }

  async function replaceProject(path: string | null, project?: Project, relinked = false) {
    await setScore(project?.scoreImages ?? [], project?.scorePdf?.path, project?.scorePdf?.pageCount);
    resetAudio(project?.audioFile ?? null, project?.audioTime);
    projectPath = path;
    regions = project?.regions ?? [];
    activeImageIndex = project?.activeImageIndex ?? 0;
    selectedRegionId = project?.selectedRegionId ?? null;
    regionFilter = project?.regionFilter ?? "current";
    render = project?.render ?? { ...defaultRender };
    savedContent = relinked ? "" : fingerprint;
  }

  function projectAction(action: ProjectAction) {
    if (isRendering) return;
    void withProjectLock(async () => {
      if (action === "save" || action === "saveAs") {
        await saveProject(action === "saveAs");
      } else if (action === "new") {
        if (await canLeaveProject()) await replaceProject(null);
      } else {
        const path = await pickProject();
        if (!path || !(await canLeaveProject())) return;
        const result = await readProject(path);
        if (result) await replaceProject(path, result.project, result.relinked);
      }
    });
  }

  const toUrl = (path: string) => convertFileSrc(path);

  $effect(() => {
    // keep active index valid
    if (activeImageIndex >= scoreImages.length) {
      activeImageIndex = 0;
    }

    if (!scoreImages.length) {
      selectedRegionId = null;
      return;
    }

    if (selectedRegionId && !selectedRegion) {
      selectedRegionId = null;
    }

    // const playing = isPlayingState;
    // const current = currentPlaying;
    // // auto page-turn: follow current playing region (across pages)
    // if (playing && current) {
    //   if (current.pageIndex !== activeImageIndex) {
    //     activeImageIndex = current.pageIndex;
    //   }
    // }

    if (selectedRegion && selectedRegion.pageIndex !== activeImageIndex) {
      selectedRegionId = currentRegions[0]?.id ?? null;
    }

    if (!selectedRegionId) {
      selectedRegionId = currentRegions[0]?.id ?? null;
    }
  });

  function handleKeyDown(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && !e.altKey) {
      const action = e.code === "KeyS" ? (e.shiftKey ? "saveAs" : "save")
        : e.code === "KeyO" ? "open" : e.code === "KeyN" ? "new" : null;
      if (action) {
        e.preventDefault();
        if (!e.repeat && (!showRenderModal || action === "save" || action === "saveAs")) {
          projectAction(action);
        }
      }
      return;
    }
    if (busy || showRenderModal || e.altKey || e.target instanceof HTMLInputElement) return;
    const availableKeys = [
      "Space",
      "ArrowLeft",
      "ArrowRight",
      "ArrowUp",
      "ArrowDown",
      "Enter",
      "KeyN",
      "KeyD",
    ];
    if (!availableKeys.includes(e.code)) return;
    if (e.repeat) return; // ignore held-down keys
    if (e.code === "Space") {
      e.preventDefault();
      if (audioRef) {
        if (audioRef.paused) {
          audioRef.play();
        } else {
          audioRef.pause();
        }
      }
    } else if (e.code === "ArrowLeft") {
      e.preventDefault();
      if (audioRef) {
        audioRef.currentTime = Math.max(0, (audioRef.currentTime ?? 0) - 5);
      }
    }
    else if (e.code === "ArrowRight") {
      e.preventDefault();
      if (audioRef) {
        audioRef.currentTime = Math.max(0, (audioRef.currentTime ?? 0) + 5);
      }
    } 
    else if (e.code === "ArrowUp") {
      e.preventDefault();
      jumpToNextRegion(-1);
    } else if (e.code === "ArrowDown") {
      e.preventDefault();
      jumpToNextRegion(1);
    }
    else if (e.code === "Enter") {
      e.preventDefault(); 
      if (selectedRegionId) {
        applyCurrentTime(selectedRegionId);
        jumpToNextRegion();
      }
    } else if (e.code === "KeyN") {
      e.preventDefault();
      addRegion();
    } else if (e.code === "KeyD") {
      e.preventDefault();
      if (selectedRegionId) removeRegion(selectedRegionId);
    }
  }

  async function pickScore() {
    message = "";
    const selection: Selection = await open({
      multiple: true,
      title: "选择一份 PDF 或多张谱面图片",
      filters: [
        { name: "谱面", extensions: [...imageFilter.extensions, ...pdfFilter.extensions] },
        pdfFilter, imageFilter,
      ],
    });
    if (!selection) return;

    const files = Array.isArray(selection) ? selection : [selection];
    const hasPdf = files.some((f) => f.toLowerCase().endsWith(".pdf"));
    const hasImg = files.every((f) => /\.(png|jpe?g|webp)$/i.test(f));

    if (hasPdf && files.length !== 1) {
      message = "请单独选择一份 PDF，不能与其他 PDF 或图片混选。";
      return;
    }

    if (!hasPdf && !hasImg) {
      message = "请选择 PDF 或 PNG/JPG/WebP 图片";
      return;
    }

    if (regions.length && !(await confirm("更换谱面将清空当前工程的所有裁剪区域和时间点。", {
      title: "更换谱面", kind: "warning", okLabel: "更换谱面", cancelLabel: "取消",
    }))) return;
    await setScore(files, hasPdf ? files[0] : undefined);
    activeImageIndex = 0;
    regions = [];
    selectedRegionId = null;
  }

  async function pickAudio() {
    message = "";
    const selection: Selection = await open({
      multiple: false,
      filters: [audioFilter],
    });
    if (!selection) return;
    resetAudio(Array.isArray(selection) ? selection[0] : selection);
  }

  function countRegionsOnPage(pageIndex: number) {
    return regions.filter((region) => region.pageIndex === pageIndex).length;
  }

  function addRegion() {
    if (!scoreImages.length) return;
    const pageIndex = activeImageIndex;
    const seq = countRegionsOnPage(pageIndex) + 1;
    const region = createRegion(pageIndex, seq, REGION_COLOR);
    regions = [...regions, region];
    selectedRegionId = region.id;
  }

  function updateRegion(id: string, patch: Partial<Region>) {
    const idx = regions.findIndex((r) => r.id === id);
    if (idx === -1) return;
    const merged = { ...regions[idx], ...patch } as Region;
    const next = [...regions];
    next[idx] = clampRegion(merged);
    regions = next;
  }

  function removeRegion(id: string) {
    regions = regions.filter((r) => r.id !== id);
    if (selectedRegionId === id) {
      selectedRegionId = null;
    }
  }

  function jumpToNextRegion(direction: 1 | -1 = 1) {
    const currentIndex = regions.findIndex((r) => r.id === selectedRegionId);
    if (currentIndex === -1) return;
    const nextRegion = regions[currentIndex + direction] ?? null;
    if (nextRegion) {
      focusRegion(nextRegion);
    } else {
      // end jumping
      return;
    }
  }

  function applyCurrentTime(id: string) {
    if (!audioRef) return;
    const t = Number((audioRef.currentTime ?? 0).toFixed(3));
    updateRegion(id, { start: t });
  }

  function focusRegion(region: Region) {
    selectedRegionId = region.id;
    if (region.pageIndex !== activeImageIndex) {
      activeImageIndex = region.pageIndex;
    }
  }

  function fillWidth(region: Region) {
    updateRegion(region.id, { x: 0, width: 1 });
  }

  function exportRegion(region: Region) {
    void exportRegionAsync(region);
  }

  async function exportRegionAsync(region: Region) {
    const imgPath = scoreImages[region.pageIndex];
    if (!imgPath) return;

    const pdfPath = scorePdf?.path;
    const img = new Image();
    img.crossOrigin = "anonymous";
    img.src = toUrl(imgPath);

    try {
      await img.decode();
    } catch (err) {
      message = "图片解码失败，无法导出截图";
      return;
    }

    const naturalW = img.naturalWidth || imageSize.naturalWidth;
    const naturalH = img.naturalHeight || imageSize.naturalHeight;
    if (!naturalW || !naturalH) return;

    const x = Math.floor(clamp(region.x, 0, 1) * naturalW);
    const y = Math.floor(clamp(region.y, 0, 1) * naturalH);
    const w = Math.max(
      1,
      Math.floor(Math.min(region.width, 1 - region.x) * naturalW),
    );
    const h = Math.max(
      1,
      Math.floor(Math.min(region.height, 1 - region.y) * naturalH),
    );

    const canvas = document.createElement("canvas");
    canvas.width = w;
    canvas.height = h;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.drawImage(img, x, y, w, h, 0, 0, w, h);

    canvas.toBlob((blob) => {
      if (!blob) return;
      const url = URL.createObjectURL(blob);
      const base = fileName(pdfPath ?? imgPath).replace(/\.[^.]+$/, "") +
        (pdfPath ? `_p${region.pageIndex + 1}` : "");
      const safeLabel = (region.label || "region").replace(/[^\w-]+/g, "_");
      const a = document.createElement("a");
      a.href = url;
      a.download = `${base}_${safeLabel}.png`;
      a.click();
      URL.revokeObjectURL(url);
    }, "image/png");
  }

  function handleImageLoad(e: Event) {
    const img = e.currentTarget as HTMLImageElement;
    imageSize = {
      naturalWidth: img.naturalWidth,
      naturalHeight: img.naturalHeight,
      displayHeight: img.clientHeight,
    };
  }

  function handleFilterChange(value: RegionFilter) {
    regionFilter = value;
  }

  function handlePlay() {
    startAudioTimer(() => {
      audioTime = audioRef?.currentTime ?? 0;
    });
    isPlayingState = true;
  }

  function handlePause() {
    stopAudioTimer();
    isPlayingState = false;
  }

  function handleEnded() {
    stopAudioTimer();
    isPlayingState = false;
  }

  function bindAudio(el: HTMLAudioElement | null) {
    audioRef = el;
  }
</script>

<svelte:window on:keydown={handleKeyDown} />
<HeaderBar
  title={projectName}
  path={projectPath}
  {dirty}
  inert={busy || showRenderModal}
  onProject={projectAction}
  onPickScore={() => withProjectLock(pickScore)}
  onPickAudio={() => withProjectLock(pickAudio)}
/>

<main class="page" inert={busy || showRenderModal}>
  <MessageBanner {message} />

  <section class="section layout">
    <div class="viewer-col">
      <div class="section-heading">
        <h2>谱面预览</h2>
        <div class="inline-actions">
          <button
            type="button"
            on:click={addRegion}
            disabled={!scoreImages.length}
          >
            添加裁剪区域
          </button>
          <span class="muted">仅对当前页生效</span>
        </div>
      </div>

      {#if scoreImages.length}
        <ImageThumbs
          pdfPath={scorePdf?.path}
          {scoreImages}
          activeIndex={activeImageIndex}
          {fileName}
          onSelect={(idx) => (activeImageIndex = idx)}
        />
        <ImageViewer
          imagePath={scoreImages[activeImageIndex]}
          regions={currentRegions}
          {selectedRegionId}
          {currentPlayingRegionId}
          onSelectRegion={(id) => (selectedRegionId = id)}
          {toUrl}
          {updateRegion}
          onImageLoad={handleImageLoad}
        />
      {:else}
        <p class="placeholder">未选择谱面文件</p>
      {/if}
    </div>

    <RegionPanel
      scoreImagesCount={scoreImages.length}
      {regions}
      {currentRegions}
      {visibleRegions}
      {selectedRegionId}
      {currentPlayingRegionId}
      {regionFilter}
      {formatSeconds}
      onFilterChange={handleFilterChange}
      onFocusRegion={focusRegion}
      onUpdateRegion={updateRegion}
      onFillWidth={fillWidth}
      onExportRegion={exportRegion}
      onRemoveRegion={removeRegion}
      onApplyCurrentTime={applyCurrentTime}
    />
  </section>
</main>

{#if pdfImport}
  <PdfImportProgress {...pdfImport} />
{/if}

{#key audioKey}
  <BottomBar
    {audioFile}
    {toUrl}
    {fileName}
    {audioTime}
    {formatSeconds}
    {scoreImages}
    {regions}
    {resumeAt}
    {busy}
    bind:targetWidth={render.targetWidth}
    bind:targetHeight={render.targetHeight}
    bind:audioEncoder={render.audioEncoder}
    bind:videoEncoder={render.videoEncoder}
    bind:showRenderModal
    bind:isRendering
    onSeek={(time) => (audioTime = time)}
    onPlay={handlePlay}
    onPause={handlePause}
    onEnded={handleEnded}
    {bindAudio}
  />
{/key}
