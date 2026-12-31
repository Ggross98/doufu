<script lang="ts">
  import { open, confirm, message as showMessage } from "@tauri-apps/plugin-dialog";
  import { convertFileSrc, invoke, isTauri } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import {
    pickProject,
    pickSavePath,
    readProject,
    type ProjectAction,
  } from "$lib/project";
  import { ProjectTab, projectKey } from "$lib/projectTab.svelte";
  import ProjectTabs from "$lib/components/ProjectTabs.svelte";
  import { onMount, tick } from "svelte";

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

  const initial = new ProjectTab();
  let tabs = $state([initial]);
  let tab = $state(initial);
  let busy = $state(false);
  let pdfImport = $state<{ name: string; done: number; total: number } | null>(null);
  let showRenderModal = $state(false);
  let isRendering = $state(false);
  let audioRef = $state<HTMLAudioElement | null>(null);
  let audioKey = $state(0);
  let resumeAt = $state(0);

  const currentRegions = $derived(
    tab.regions.filter((region) => region.pageIndex === tab.activeImageIndex),
  );
  const visibleRegions = $derived(
    tab.regionFilter === "all" ? tab.regions : currentRegions,
  );
  const sortedRegionsWithStart = $derived(
    tab.regions
      .filter((region) => region.start != null)
      .sort((a, b) => (a.start ?? 0) - (b.start ?? 0)),
  );
  const currentPlayingRegionId = $derived(
    getCurrentPlayingRegion(sortedRegionsWithStart, tab.audioTime)?.id ?? null,
  );

  onMount(() => {
    if (!isTauri()) return;
    const listener = getCurrentWindow().onCloseRequested(async (event) => {
      if (busy || isRendering) {
        event.preventDefault();
        return;
      }
      if (!tabs.some((item) => item.dirty)) return;
      event.preventDefault();
      await withProjectLock(async () => {
        // Don't remove any tabs until every prompt has been accepted.
        for (const item of tabs) {
          if (!(await canClose(item))) return;
        }
        await getCurrentWindow().destroy();
      });
    });
    return () => { void listener.then((unlisten) => unlisten()); };
  });

  async function withProjectLock(action: () => Promise<void>) {
    if (busy || isRendering) return;
    busy = true;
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

  function findOpenTab(path: string) {
    const key = projectKey(path);
    return tabs.find((item) => item.path && projectKey(item.path) === key);
  }

  async function saveProject(target: ProjectTab, saveAs = false) {
    const { targetWidth, targetHeight } = target.render;
    if (![targetWidth, targetHeight].every((n) => Number.isInteger(n) && n > 0)) {
      throw new Error(`请在「${target.name}」的「渲染视频」中将宽度和高度设为正整数后再保存。`);
    }
    let path = target.path;
    if (saveAs || !path) {
      path = await pickSavePath(path ?? target.audioFile ?? target.scorePdf?.path ?? target.scoreImages[0]);
      if (!path) return false;
      const existing = findOpenTab(path);
      if (existing && existing !== target) {
        throw new Error(`「${existing.name}」已在其他标签页中打开，请另选保存路径。`);
      }
    }
    if (target === tab && audioRef?.readyState) target.audioTime = audioRef.currentTime;
    const fingerprint = target.fingerprint;
    await invoke("save_project", { path, project: target.snapshot() });
    target.path = path;
    target.savedContent = fingerprint;
    return true;
  }

  async function canClose(target: ProjectTab) {
    if (!target.dirty) return true;
    const choice = await showMessage("是否保存「" + (target.path ?? target.name) + "」的更改？", {
      title: "未保存的更改",
      kind: "warning",
      buttons: { yes: "保存", no: "不保存", cancel: "取消" },
    });
    if (choice === "保存" || choice === "Yes") return saveProject(target);
    return choice === "不保存" || choice === "No";
  }

  function detachAudio() {
    if (audioRef?.readyState) tab.audioTime = audioRef.currentTime;
    audioRef?.pause();
    stopAudioTimer();
    audioRef = null;
    audioKey++;
  }

  function activate(next: ProjectTab) {
    if (tab === next) return;
    tab.windowScroll = window.scrollY;
    detachAudio();
    tab = next;
    resumeAt = next.audioTime;
    void tick().then(() => {
      if (tab === next) window.scrollTo(0, next.windowScroll);
    });
  }

  function addTab(next: ProjectTab) {
    tabs.push(next);
    activate(next);
  }

  async function closeTab(target: ProjectTab) {
    if (!(await canClose(target))) return;
    if (target.scorePdf) await invoke("clear_pdf", { tabId: target.id });
    const index = tabs.indexOf(target);
    tabs.splice(index, 1);
    if (!tabs.length) addTab(new ProjectTab());
    else if (tab === target) activate(tabs[Math.min(index, tabs.length - 1)]);
  }

  async function importPdf(tabId: number, path: string, expectedPages?: number) {
    const stop = await listen<[number, number]>("pdf-progress", ({ payload }) => {
      if (pdfImport) [pdfImport.done, pdfImport.total] = payload;
    });
    pdfImport = { name: fileName(path), done: 0, total: 0 };
    try {
      return await invoke<string[]>("import_pdf", { tabId, path, expectedPages });
    } finally {
      pdfImport = null;
      void stop();
    }
  }

  async function openProject() {
    const path = await pickProject();
    if (!path) return;
    const existing = findOpenTab(path);
    if (existing) return activate(existing);
    const result = await readProject(path);
    if (!result) return;
    const next = new ProjectTab(path, result.project, result.relinked);
    if (next.scorePdf) {
      next.scoreImages = await importPdf(next.id, next.scorePdf.path, next.scorePdf.pageCount);
    }
    addTab(next);
  }

  function projectAction(action: ProjectAction) {
    void withProjectLock(async () => {
      switch (action) {
        case "new": addTab(new ProjectTab()); break;
        case "open": await openProject(); break;
        case "close": await closeTab(tab); break;
        case "save":
        case "saveAs": await saveProject(tab, action === "saveAs"); break;
      }
    });
  }

  const toUrl = (path: string) => convertFileSrc(path);

  $effect(() => {
    if (tab.activeImageIndex >= tab.scoreImages.length) tab.activeImageIndex = 0;
    if (!currentRegions.some((region) => region.id === tab.selectedRegionId)) {
      tab.selectedRegionId = currentRegions[0]?.id ?? null;
    }
  });

  function handleKeyDown(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && !e.altKey) {
      if (e.code === "Tab") {
        e.preventDefault();
        if (!busy && !showRenderModal && !e.repeat) {
          const step = e.shiftKey ? -1 : 1;
          activate(tabs[(tabs.indexOf(tab) + step + tabs.length) % tabs.length]);
        }
        return;
      }
      const action = e.code === "KeyS" ? (e.shiftKey ? "saveAs" : "save")
        : e.code === "KeyO" ? "open" : e.code === "KeyN" ? "new"
        : e.code === "KeyW" && !e.shiftKey ? "close" : null;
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
      if (tab.selectedRegionId) {
        applyCurrentTime(tab.selectedRegionId);
        jumpToNextRegion();
      }
    } else if (e.code === "KeyN") {
      e.preventDefault();
      addRegion();
    } else if (e.code === "KeyD") {
      e.preventDefault();
      if (tab.selectedRegionId) removeRegion(tab.selectedRegionId);
    }
  }

  async function pickScore() {
    tab.message = "";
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
      tab.message = "请单独选择一份 PDF，不能与其他 PDF 或图片混选。";
      return;
    }

    if (!hasPdf && !hasImg) {
      tab.message = "请选择 PDF 或 PNG/JPG/WebP 图片";
      return;
    }

    if (tab.regions.length && !(await confirm("更换谱面将清空当前工程的所有裁剪区域和时间点。", {
      title: "更换谱面", kind: "warning", okLabel: "更换谱面", cancelLabel: "取消",
    }))) return;
    if (hasPdf) {
      tab.scoreImages = await importPdf(tab.id, files[0]);
      tab.scorePdf = { path: files[0], pageCount: tab.scoreImages.length };
    } else {
      if (tab.scorePdf) await invoke("clear_pdf", { tabId: tab.id });
      tab.scoreImages = files;
      tab.scorePdf = null;
    }
    tab.activeImageIndex = 0;
    tab.scoreScroll = 0;
    tab.regionScroll = 0;
    tab.regions = [];
    tab.selectedRegionId = null;
  }

  async function pickAudio() {
    tab.message = "";
    const selection: Selection = await open({
      multiple: false,
      filters: [audioFilter],
    });
    if (!selection) return;
    detachAudio();
    tab.audioFile = Array.isArray(selection) ? selection[0] : selection;
    tab.audioTime = resumeAt = 0;
    tab.outputPath = "";
  }

  function countRegionsOnPage(pageIndex: number) {
    return tab.regions.filter((region) => region.pageIndex === pageIndex).length;
  }

  function addRegion() {
    if (!tab.scoreImages.length) return;
    const pageIndex = tab.activeImageIndex;
    const seq = countRegionsOnPage(pageIndex) + 1;
    const region = createRegion(pageIndex, seq, REGION_COLOR);
    tab.regions = [...tab.regions, region];
    tab.selectedRegionId = region.id;
  }

  function updateRegion(id: string, patch: Partial<Region>) {
    const idx = tab.regions.findIndex((r) => r.id === id);
    if (idx === -1) return;
    const merged = { ...tab.regions[idx], ...patch } as Region;
    const next = [...tab.regions];
    next[idx] = clampRegion(merged);
    tab.regions = next;
  }

  function removeRegion(id: string) {
    tab.regions = tab.regions.filter((r) => r.id !== id);
    if (tab.selectedRegionId === id) {
      tab.selectedRegionId = null;
    }
  }

  function jumpToNextRegion(direction: 1 | -1 = 1) {
    const currentIndex = tab.regions.findIndex((r) => r.id === tab.selectedRegionId);
    if (currentIndex === -1) return;
    const nextRegion = tab.regions[currentIndex + direction] ?? null;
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
    tab.selectedRegionId = region.id;
    if (region.pageIndex !== tab.activeImageIndex) {
      tab.activeImageIndex = region.pageIndex;
    }
  }

  function fillWidth(region: Region) {
    updateRegion(region.id, { x: 0, width: 1 });
  }

  function exportRegion(region: Region) {
    void exportRegionAsync(tab, region);
  }

  async function exportRegionAsync(source: ProjectTab, region: Region) {
    const imgPath = source.scoreImages[region.pageIndex];
    if (!imgPath) return;

    const pdfPath = source.scorePdf?.path;
    const img = new Image();
    img.crossOrigin = "anonymous";
    img.src = toUrl(imgPath);

    try {
      await img.decode();
    } catch (err) {
      source.message = "图片解码失败，无法导出截图";
      return;
    }

    const naturalW = img.naturalWidth;
    const naturalH = img.naturalHeight;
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

  function handleFilterChange(value: RegionFilter) {
    tab.regionFilter = value;
  }

  function handlePlay() {
    startAudioTimer(() => {
      tab.audioTime = audioRef?.currentTime ?? 0;
    });
  }

  function bindAudio(el: HTMLAudioElement | null) {
    audioRef = el;
  }
</script>

<svelte:window onkeydown={handleKeyDown} />
<div class="workspace-header" inert={busy || showRenderModal}>
  <HeaderBar
    title={tab.name}
    path={tab.path}
    dirty={tab.dirty}
    inert={busy || showRenderModal}
    onProject={projectAction}
    onPickScore={() => withProjectLock(pickScore)}
    onPickAudio={() => withProjectLock(pickAudio)}
  />
  <ProjectTabs
    {tabs}
    active={tab}
    onSelect={activate}
    onClose={(target) => withProjectLock(() => closeTab(target))}
    onNew={() => projectAction("new")}
  />
</div>

<main class="page" inert={busy || showRenderModal}>
  <MessageBanner message={tab.message} />

  {#key tab.id}
    <div class="section layout" id="project-editor" role="tabpanel" aria-labelledby={"tab-" + tab.id}>
      <div class="viewer-col">
        <div class="section-heading">
          <h2>谱面预览</h2>
          <div class="inline-actions">
            <button
              type="button"
              onclick={addRegion}
              disabled={!tab.scoreImages.length}
            >
              添加裁剪区域
            </button>
            <span class="muted">仅对当前页生效</span>
          </div>
        </div>

        {#if tab.scoreImages.length}
          <ImageThumbs
            pdfPath={tab.scorePdf?.path}
            scoreImages={tab.scoreImages}
            activeIndex={tab.activeImageIndex}
            {fileName}
            onSelect={(idx) => (tab.activeImageIndex = idx)}
          />
          <ImageViewer
            imagePath={tab.scoreImages[tab.activeImageIndex]}
            regions={currentRegions}
            selectedRegionId={tab.selectedRegionId}
            {currentPlayingRegionId}
            onSelectRegion={(id) => (tab.selectedRegionId = id)}
            {toUrl}
            {updateRegion}
            bind:scrollTop={tab.scoreScroll}
          />
        {:else}
          <p class="placeholder">未选择谱面文件</p>
        {/if}
      </div>

      <RegionPanel
        scoreImagesCount={tab.scoreImages.length}
        regions={tab.regions}
        {currentRegions}
        {visibleRegions}
        selectedRegionId={tab.selectedRegionId}
        {currentPlayingRegionId}
        regionFilter={tab.regionFilter}
        bind:scrollTop={tab.regionScroll}
        {formatSeconds}
        onFilterChange={handleFilterChange}
        onFocusRegion={focusRegion}
        onUpdateRegion={updateRegion}
        onFillWidth={fillWidth}
        onExportRegion={exportRegion}
        onRemoveRegion={removeRegion}
        onApplyCurrentTime={applyCurrentTime}
      />
    </div>
  {/key}
</main>

{#if pdfImport}
  <PdfImportProgress {...pdfImport} />
{/if}

{#key audioKey}
  <BottomBar
    audioFile={tab.audioFile}
    {toUrl}
    {fileName}
    audioTime={tab.audioTime}
    {formatSeconds}
    scoreImages={tab.scoreImages}
    regions={tab.regions}
    {resumeAt}
    {busy}
    bind:outputPath={tab.outputPath}
    bind:targetWidth={tab.render.targetWidth}
    bind:targetHeight={tab.render.targetHeight}
    bind:audioEncoder={tab.render.audioEncoder}
    bind:videoEncoder={tab.render.videoEncoder}
    bind:showRenderModal
    bind:isRendering
    onSeek={(time) => (tab.audioTime = time)}
    onPlay={handlePlay}
    onPause={stopAudioTimer}
    onEnded={stopAudioTimer}
    {bindAudio}
  />
{/key}

<style>
  .workspace-header {
    position: sticky;
    top: 0;
    z-index: 15;
  }
</style>
