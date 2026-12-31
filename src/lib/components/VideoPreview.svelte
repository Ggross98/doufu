<script lang="ts">
  import { validResolution } from "$lib/project";
  import type { Region } from "$lib/types";
  import { drawFrame } from "$lib/videoPreview";

  let { image, region, width, height }: {
    image: HTMLImageElement | null;
    region: Region | undefined;
    width: number;
    height: number;
  } = $props();

  let expanded = $state(true);
  let canvas = $state<HTMLCanvasElement>();
  let dialog = $state<HTMLDialogElement>();
  let enlarged = $state<HTMLCanvasElement>();
  const valid = $derived(validResolution(width, height));
  const message = $derived(
    !valid ? "请在「编辑 → 视频分辨率」中设置有效的宽高" :
    !region ? "添加裁剪区域后即可预览" :
    !image ? "正在加载谱面…" :
    !image.naturalWidth ? "谱面加载失败，无法预览" : "",
  );

  $effect(() => {
    if (!expanded || message || !image || !region || !canvas) return;
    const preview = canvas;
    const source = image;
    const crop = region;
    const w = width;
    const h = height;
    const frame = requestAnimationFrame(() => drawFrame(preview, source, crop, w, h, 1024));
    return () => cancelAnimationFrame(frame);
  });

  function handleActivation(e: KeyboardEvent) {
    if (e.key === "Enter" || e.key === " ") e.stopPropagation();
  }

  function enlarge() {
    if (!image || !region || message || !dialog || !enlarged) return;
    drawFrame(enlarged, image, region, width, height, 3840);
    dialog.showModal();
  }
</script>

<details class="video-preview" bind:open={expanded}>
  <summary class="heading" onkeydown={handleActivation} title={expanded ? "收起视频预览" : "展开视频预览"}>
    <h2>视频预览</h2>
    <span class="region-name" title={region?.label}>{region?.label ?? ""}</span>
    {#if valid}<span class="muted">{width} × {height}</span>{/if}
  </summary>
  {#if message}
    <div class="stage muted">{message}</div>
  {:else}
    <button
      class="stage"
      type="button"
      aria-label="放大视频预览"
      title="点击放大预览"
      onclick={enlarge}
      onkeydown={handleActivation}
    >
      <canvas bind:this={canvas} aria-label="当前裁剪区域的视频画面"></canvas>
    </button>
    <dialog
      bind:this={dialog}
      aria-label="放大视频预览"
      onkeydown={(e) => e.stopPropagation()}
      onclose={() => { if (enlarged) enlarged.width = 0; }}
    >
      <div class="heading">
        <span class="region-name">{region?.label}</span>
        <span class="muted">{width} × {height}</span>
        <button type="button" class="ghost" onclick={() => dialog?.close()}>关闭</button>
      </div>
      <canvas bind:this={enlarged} aria-label="放大后的视频画面"></canvas>
    </dialog>
  {/if}
</details>

<style>
  .video-preview {
    flex: none;
    padding: 12px 16px 14px;
    background: #0f172a;
    border: 1px solid #1f2937;
    border-radius: 12px;
    min-width: 0;
  }
  .heading {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 10px;
    white-space: nowrap;
  }
  summary {
    cursor: pointer;
    user-select: none;
  }
  summary::after {
    content: "";
    width: 7px;
    height: 7px;
    margin: 0 3px 4px 0;
    border: solid #94a3b8;
    border-width: 0 2px 2px 0;
    transform: rotate(45deg);
  }
  details:not([open]) summary {
    margin-bottom: 0;
  }
  details:not([open]) summary::after {
    transform: rotate(-45deg);
    margin-bottom: 0;
  }
  h2 {
    margin: 0;
  }
  .region-name {
    flex: 1;
    color: #67e8f9;
    font-size: 13px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .stage {
    width: 100%;
    height: clamp(110px, 100vh - 520px, 240px);
    display: grid;
    place-items: center;
    grid-template: minmax(0, 1fr) / minmax(0, 1fr);
    padding: 0;
    background: #080e19;
    border: 0;
    border-radius: 6px;
  }
  button.stage {
    cursor: zoom-in;
  }
  button.stage:hover {
    transform: none;
    box-shadow: 0 0 0 1px #60a5fa;
  }
  canvas {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: contain;
  }
  dialog {
    width: min(92vw, 1600px);
    padding: 12px 16px 16px;
    border: 1px solid #334155;
    border-radius: 12px;
    background: #0b1220;
  }
  dialog::backdrop {
    background: rgba(2, 6, 23, 0.8);
  }
  dialog canvas {
    height: 80vh;
  }
  @media (max-width: 960px) {
    .video-preview {
      grid-row: 1;
      position: sticky;
      top: 84px;
      z-index: 2;
    }
    .stage {
      height: 22vh;
    }
  }
</style>
