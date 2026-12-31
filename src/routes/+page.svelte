<script lang="ts">
  import { onMount, tick } from "svelte";
  import { message as showMessage } from "@tauri-apps/plugin-dialog";
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import {
    pickProject,
    pickSavePath,
    readProject,
    validResolution,
    type ProjectAction,
  } from "$lib/project";
  import { ProjectTab, projectKey } from "$lib/projectTab.svelte";
  import type { HistoryAction } from "$lib/editHistory.svelte";
  import ProjectTabs from "$lib/components/ProjectTabs.svelte";
  import { RecentProjects } from "$lib/recentProjects.svelte";
  import { fileName } from "$lib/utils";
  import HeaderBar from "$lib/components/HeaderBar.svelte";
  import PdfImportProgress from "$lib/components/PdfImportProgress.svelte";
  import ProjectEditor from "$lib/components/ProjectEditor.svelte";
  import ResolutionDialog from "$lib/components/ResolutionDialog.svelte";
  import Welcome from "$lib/components/Welcome.svelte";

  const recent = new RecentProjects();
  const tabs = $state<ProjectTab[]>([]);
  let tab = $state<ProjectTab | null>(null);
  let editor = $state.raw<ProjectEditor>();
  let projectBusy = $state(false);
  let showResolutionDialog = $state(false);
  const busy = $derived(projectBusy || showResolutionDialog);
  let pdfImport = $state<{ name: string; done: number; total: number } | null>(null);
  let showRenderModal = $state(false);
  let isRendering = $state(false);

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
    projectBusy = true;
    try {
      await action();
    } catch (error) {
      if (error === "Canceled") return;
      const detail = error instanceof Error ? error.message : String(error);
      await showMessage(detail, { title: "工程操作失败", kind: "error" });
    } finally {
      projectBusy = false;
    }
  }

  function findOpenTab(path: string) {
    const key = projectKey(path);
    return tabs.find((item) => item.path && projectKey(item.path) === key);
  }

  async function saveProject(target: ProjectTab, saveAs = false) {
    target.history.finish();
    const { targetWidth, targetHeight } = target.render;
    if (!validResolution(targetWidth, targetHeight)) {
      throw new Error(`请在「${target.name}」的「编辑 → 视频分辨率」中将宽度和高度设为有效的正整数后再保存。`);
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
    if (target === tab) editor?.captureAudioTime();
    const fingerprint = target.fingerprint;
    await invoke("save_project", { path, project: target.snapshot() });
    target.path = path;
    target.savedContent = fingerprint;
    recent.remember(path);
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

  function activate(next: ProjectTab | null) {
    if (tab === next) return;
    if (tab) {
      tab.history.finish();
      tab.windowScroll = window.scrollY;
      editor?.captureAudioTime();
    }
    tab = next;
    void tick().then(() => {
      if (tab === next) window.scrollTo(0, next?.windowScroll ?? 0);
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
    if (tab === target) activate(tabs[index] ?? tabs[index - 1] ?? null);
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

  async function openProject(recentPath?: string) {
    const path = recentPath ?? await pickProject();
    if (!path) return;
    const existing = findOpenTab(path);
    if (existing) {
      activate(existing);
      recent.remember(existing.path ?? path);
      return;
    }
    const result = await readProject(path);
    if (!result) return;
    const next = new ProjectTab(path, result.project, result.relinked);
    if (next.scorePdf) {
      next.scoreImages = await importPdf(next.id, next.scorePdf.path, next.scorePdf.pageCount);
    }
    addTab(next);
    recent.remember(path);
  }

  function projectAction(action: ProjectAction) {
    if (!tab && action !== "new" && action !== "open") return;
    void withProjectLock(async () => {
      if (action === "new") addTab(new ProjectTab());
      else if (action === "open") await openProject();
      else if (tab) {
        if (action === "close") await closeTab(tab);
        else await saveProject(tab, action === "saveAs");
      }
    });
  }

  function historyAction(action: HistoryAction) {
    if (!tab || !editor || busy || isRendering) return;
    const state = tab.history.next(action);
    if (!state || (showRenderModal && state.kind !== "render")) return;
    const current = editor;
    if (state.kind === "score") {
      void withProjectLock(() => current.applyHistory(action));
    } else {
      void current.applyHistory(action);
    }
  }

  function handleKeyDown(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && !e.altKey) {
      if (e.code === "KeyZ" || e.code === "KeyY") {
        if (e.isComposing || (e.target instanceof HTMLElement && e.target.hasAttribute("data-native-undo"))) return;
        e.preventDefault();
        if (!e.repeat) historyAction(e.code === "KeyZ" && !e.shiftKey ? "undo" : "redo");
        return;
      }
      if (e.code === "Tab") {
        e.preventDefault();
        if (tab && !busy && !showRenderModal && !e.repeat) {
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
    }
  }
</script>

<svelte:window onkeydown={handleKeyDown} />
<div class="workspace-header" inert={busy || showRenderModal}>
  <HeaderBar
    title={tab?.name ?? null}
    path={tab?.path ?? null}
    dirty={tab?.dirty ?? false}
    inert={busy || showRenderModal}
    onProject={projectAction}
    onHistory={historyAction}
    canUndo={tab?.history.canUndo ?? false}
    canRedo={tab?.history.canRedo ?? false}
    onPickScore={() => editor && withProjectLock(editor.pickScore)}
    onPickAudio={() => editor && withProjectLock(editor.pickAudio)}
    resolution={tab ? `${tab.render.targetWidth} × ${tab.render.targetHeight}` : ""}
    onResolution={() => (showResolutionDialog = true)}
  />
  {#if tab}
    <ProjectTabs
      {tabs}
      active={tab}
      onSelect={activate}
      onClose={(target) => withProjectLock(() => closeTab(target))}
      onNew={() => projectAction("new")}
    />
  {/if}
</div>

{#if tab}
  {#key tab.id}
    <ProjectEditor
      bind:this={editor}
      {tab}
      {busy}
      {importPdf}
      {withProjectLock}
      bind:showRenderModal
      bind:isRendering
    />
    {#if showResolutionDialog}
      <ResolutionDialog
        targetWidth={tab.render.targetWidth}
        targetHeight={tab.render.targetHeight}
        onApply={(size) => editor?.updateRender(size)}
        onClose={() => (showResolutionDialog = false)}
      />
    {/if}
  {/key}
{:else}
  <Welcome
    {busy}
    paths={recent.paths}
    onNew={() => projectAction("new")}
    onOpen={(path) => withProjectLock(() => openProject(path))}
    onRemove={(path) => recent.remove(path)}
  />
{/if}

{#if pdfImport}
  <PdfImportProgress {...pdfImport} />
{/if}

<style>
  .workspace-header {
    position: sticky;
    top: 0;
    z-index: 15;
  }
</style>
