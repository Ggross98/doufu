<script lang="ts">
  import { onMount } from "svelte";
  import { validResolution, type Project } from "$lib/project";

  type Resolution = Pick<Project["render"], "targetWidth" | "targetHeight">;
  let { targetWidth, targetHeight, onApply, onClose }: Resolution & {
    onApply: (size: Resolution) => void;
    onClose: () => void;
  } = $props();

  let dialog: HTMLDialogElement;
  const valid = $derived(validResolution(targetWidth, targetHeight));

  onMount(() => dialog.showModal());
</script>

<dialog bind:this={dialog} aria-labelledby="resolution-title" onclose={onClose}>
  <form class="modal" method="dialog" onsubmit={() => onApply({ targetWidth, targetHeight })}>
    <div class="modal-header">
      <h3 id="resolution-title">视频分辨率</h3>
    </div>
    <div class="modal-grid">
      <label>
        宽度（像素）
        <input type="number" min="1" step="1" required data-native-undo bind:value={targetWidth} />
      </label>
      <label>
        高度（像素）
        <input type="number" min="1" step="1" required data-native-undo bind:value={targetHeight} />
      </label>
    </div>
    {#if !valid}
      <p class="form-error" role="alert">请输入有效的正整数宽高。</p>
    {/if}
    <div class="modal-actions">
      <button type="button" class="ghost" onclick={() => dialog.close()}>取消</button>
      <button type="submit" disabled={!valid}>确定</button>
    </div>
  </form>
</dialog>

<style>
  dialog {
    color: inherit;
    background: transparent;
    border: 0;
    padding: 0;
    border-radius: 14px;
  }
  dialog::backdrop {
    background: rgba(2, 6, 23, 0.72);
  }
  .modal {
    box-sizing: border-box;
    width: min(380px, 90vw);
  }
  label {
    display: grid;
    gap: 6px;
    font-size: 14px;
    color: #cbd5e1;
  }
</style>
