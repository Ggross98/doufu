<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import { message, save } from "@tauri-apps/plugin-dialog";
  import type { Region } from "$lib/types";
  import type { Project } from "$lib/project";

  export let audioFile: string | null = null;
  export let toUrl: (path: string) => string;
  export let fileName: (path: string) => string;
  export let audioTime = 0;
  export let formatSeconds: (value?: number) => string;

  export let onPlay: () => void;
  export let onPause: () => void;
  export let onEnded: () => void;
  export let bindAudio: (el: HTMLAudioElement | null) => void;

  export let scoreImages: string[] = [];
  export let regions: Region[] = [];

  let audioEl: HTMLAudioElement | null = null;
  let renderProgress: number = 0;

  export let showRenderModal = false;
  export let onRenderChange: (patch: Partial<Project["render"]>, group?: string) => void;
  export let onEditEnd: () => void;
  export let targetWidth: number;
  export let targetHeight: number;
  export let videoEncoder: string;
  export let audioEncoder: string;
  export let resumeAt: number;
  export let busy: boolean;
  export let onSeek: (time: number) => void;

  export let outputPath: string;
  let audioDuration = 0;
  let renderStatus = "";
  let renderError = "";
  export let isRendering = false;

  $: renderProgressValue = Number.isFinite(renderProgress)
    ? Math.min(100, Math.max(0, renderProgress))
    : 0;
  $: renderProgressLabel = `${Math.round(renderProgressValue)}%`;

  $: bindAudio(audioEl);

  function updateAudioDuration() {
    audioDuration =
      audioEl && Number.isFinite(audioEl.duration)
        ? Number(audioEl.duration.toFixed(3))
        : 0;
  }

  $: if (audioEl) {
    updateAudioDuration();
  } else {
    audioDuration = 0;
  }

  const encoderOptions = [
    { label: "H.264 (libx264)", value: "libx264" },
    { label: "H.265 (libx265)", value: "libx265" },
    { label: "NVIDIA H.264 (h264_nvenc)", value: "h264_nvenc" },
    { label: "NVIDIA H.265 (hevc_nvenc)", value: "hevc_nvenc" },
  ];

  const audioEncoderOptions = [
    { label: "AAC (aac)", value: "aac" },
    { label: "MP3 (libmp3lame)", value: "libmp3lame" },
    { label: "Copy (copy)", value: "copy" },
  ];

  $: canRenderImages = scoreImages.length > 0;
  $: hasTimedRegions = regions.some((region) => region.start != null);
  $: canStartRender =
    !isRendering &&
    !!audioFile &&
    canRenderImages &&
    hasTimedRegions &&
    outputPath.trim().length > 0 &&
    Number.isFinite(targetWidth) &&
    targetWidth > 0 &&
    Number.isFinite(targetHeight) &&
    targetHeight > 0 &&
    Number.isFinite(audioDuration) &&
    audioDuration > 0;

  const eventHandler = (event: { payload: number }) => {
    console.log("Event received:", event.payload);
    renderProgress = event.payload;
  };

  onMount(() => {
    const unlisten = listen<number>("render-progress", eventHandler);
    return () => { void unlisten.then((stop) => stop()); };
  });

  function openRenderModal() {
    showRenderModal = true;
    renderStatus = "";
    renderError = "";
    renderProgress = 0;
    if (!outputPath && audioFile) {
      outputPath = audioFile.replace(/\.[^.]+$/, ".mp4");
    }
  }

  function closeRenderModal() {
    showRenderModal = false;
  }

  async function pickOutputPath() {
    const selected = await save({
      title: "保存渲染视频",
      filters: [{ name: "MP4", extensions: ["mp4"] }],
      defaultPath: outputPath || undefined,
    });
    if (selected) {
      outputPath = selected;
    }
  }

  async function startRender() {
    if (!audioFile || isRendering) return;
    renderError = "";
    renderStatus = "";
    if (!canRenderImages) {
      renderError = "请先选择谱面";
      return;
    }
    if (!hasTimedRegions) {
      renderError = "请先为区域设置开始时间";
      return;
    }
    if (!outputPath.trim()) {
      renderError = "请选择输出路径";
      return;
    }

    const width = Math.floor(Number(targetWidth));
    const height = Math.floor(Number(targetHeight));
    if (
      !Number.isFinite(width) ||
      width <= 0 ||
      !Number.isFinite(height) ||
      height <= 0
    ) {
      renderError = "目标分辨率无效";
      return;
    }

    const duration = Number(audioDuration);
    if (!Number.isFinite(duration) || duration <= 0) {
      renderError = "渲染时长无效";
      return;
    }

    const payloadRegions = regions.map((region) => ({
      id: region.id,
      x: region.x,
      y: region.y,
      width: region.width,
      height: region.height,
      label: region.label,
      color: region.color,
      page_index: region.pageIndex,
      start: region.start ?? null,
    }));

    const sortedRegions = payloadRegions
      .filter((region) => region.start != null)
      .sort((a, b) => (a.start ?? 0) - (b.start ?? 0));

    if (sortedRegions[0].start! > 0) {
      renderError = "请确保第一个区域的开始时间设置为 0";
      return;
    }

    const destination = outputPath;
    isRendering = true;
    renderProgress = 0;
    renderStatus = "开始渲染...";
    try {
      await invoke("render_video", {
        outputPath: destination,
        musicPath: audioFile,
        imagePaths: scoreImages,
        regions: payloadRegions,
        duration,
        targetWidth: width,
        targetHeight: height,
        videoEncoder: videoEncoder,
        audioEncoder: audioEncoder,
      });
    } catch (err) {
      if (err === "Canceled") {
        renderStatus = "渲染取消";
        return;
      }
      renderStatus = "";
      renderError =
        typeof err === "string" && err.trim()
          ? err
          : "渲染失败，请检查 ffmpeg 与输出路径";
      return;
    } finally {
      isRendering = false;
    }

    // FFmpeg can report 100% before it finishes writing the output file.
    renderProgress = 100;
    renderStatus = "渲染完成";
    try {
      await message(`视频已保存到以下位置：\n${destination}`, {
        title: "渲染完成",
        kind: "info",
        buttons: { ok: "确定" },
      });
    } catch {
      renderStatus = `渲染完成，视频已保存至 ${destination}`;
    }
  }

  async function cancelRender() {
    await invoke('cancel_render');
  }
</script>

{#if audioFile}
  <footer class="audio-bar" inert={busy || showRenderModal}>
    <div class="audio-inner">
      <div class="audio-info">
        <span class="muted">当前时间：{formatSeconds(audioTime)}</span>
        <span class="muted">{fileName(audioFile)}</span>
      </div>
      <audio
        controls
        src={toUrl(audioFile)}
        class="audio"
        bind:this={audioEl}
        on:loadedmetadata={() => {
          updateAudioDuration();
          if (audioEl && resumeAt > 0) audioEl.currentTime = Math.min(resumeAt, audioDuration);
        }}
        on:seeked={(e) => onSeek(e.currentTarget.currentTime)}
        on:durationchange={updateAudioDuration}
        on:play={onPlay}
        on:pause={onPause}
        on:ended={onEnded}
        on:focus={(e) => e.currentTarget.blur()}
      ></audio>
      <button
        type="button"
        class="render-button"
        on:click={openRenderModal}
        disabled={!canRenderImages}
        title={!canRenderImages ? "请先选择谱面" : ""}
      >
        渲染视频
      </button>
    </div>
  </footer>
{/if}

{#if showRenderModal}
  <div
    class="modal-backdrop"
    inert={busy}
    on:click={() => {
      if (!isRendering) closeRenderModal();
    }}
  >
    <div class="modal" role="dialog" aria-modal="true" on:click|stopPropagation>
      <div class="modal-header">
        <div>
          <h3>渲染视频</h3>
          <p class="muted">设置输出路径与渲染参数</p>
        </div>
        <button type="button" class="ghost" disabled={isRendering} on:click={closeRenderModal}
          >关闭</button
        >
      </div>
      <div class="modal-body">
        <div class="modal-row">
          <label>输出文件</label>
          <input
            class="text"
            type="text"
            placeholder="请选择保存路径"
            data-native-undo
            value={outputPath}
            style="width: 90%;"
            on:input={(e) =>
              (outputPath = (e.currentTarget as HTMLInputElement).value)}
          />
          <button type="button" class="ghost" on:click={pickOutputPath}
            >选择</button
          >
        </div>

        <div class="modal-row">
          <label>分辨率</label>
          <div class="modal-grid">
            <input
              type="number"
              min="1"
              step="1"
              value={targetWidth}
              style="max-width: 100px"
              on:input={(e) => onRenderChange({ targetWidth: Number(e.currentTarget.value) }, "targetWidth")}
              on:blur={onEditEnd}
              aria-label="宽度"
            />
            <input
              type="number"
              min="1"
              step="1"
              value={targetHeight}
              style="max-width: 100px"
              on:input={(e) => onRenderChange({ targetHeight: Number(e.currentTarget.value) }, "targetHeight")}
              on:blur={onEditEnd}
              aria-label="高度"
            />
          </div>
        </div>

        <div class="modal-row">
          <label>视频编码</label>
          <select
            value={videoEncoder}
            on:change={(e) => onRenderChange({ videoEncoder: e.currentTarget.value })}
          >
            {#each encoderOptions as option}
              <option value={option.value}>{option.label}</option>
            {/each}
          </select>
        </div>

        <div class="modal-row">
          <label>音频编码</label>
          <select
            value={audioEncoder}
            on:change={(e) => onRenderChange({ audioEncoder: e.currentTarget.value })}
          >
            {#each audioEncoderOptions as option}
              <option value={option.value}>{option.label}</option>
            {/each}
          </select>
        </div>

        <div class="modal-row progress-row">
          <label>渲染进度</label>
          <div
            class="progress-track"
            role="progressbar"
            aria-valuemin="0"
            aria-valuemax="100"
            aria-valuenow={renderProgressValue}
            aria-label="渲染进度"
          >
            <div
              class="progress-fill"
              style={`width: ${renderProgressValue}%`}
            ></div>
          </div>
          <span class="muted">{renderProgressLabel}</span>
        </div>

        <div class="modal-row">
          <label>内容摘要</label>
          <span class="muted">
            谱面 {scoreImages.length} 页，区域 {regions.length} 个
          </span>
        </div>

        {#if renderError}
          <p class="form-error" role="alert">{renderError}</p>
        {/if}
        {#if renderStatus}
          <p class="form-status">{renderStatus}</p>
        {/if}
      </div>
      <div class="modal-actions">
        <button
          type="button"
          class="ghost"
          on:click={cancelRender}
          disabled={!isRendering}
        >
          取消
        </button>
        <button type="button" on:click={startRender} disabled={!canStartRender}>
          {isRendering ? `渲染中...` : "开始渲染"}
        </button>
      </div>
    </div>
  </div>
{/if}
