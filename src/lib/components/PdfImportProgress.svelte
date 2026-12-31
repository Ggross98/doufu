<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";

  export let name: string;
  export let done: number;
  export let total: number;
  let cancelling = false;

  async function cancel() {
    cancelling = true;
    try {
      await invoke("cancel_pdf_import");
    } catch {
      cancelling = false;
    }
  }
</script>

<div class="modal-backdrop">
  <div class="modal" role="dialog" aria-modal="true" aria-labelledby="pdf-title">
    <div class="modal-header">
      <h3 id="pdf-title">正在导入 PDF</h3>
      <span class="muted">{total ? `${done} / ${total} 页` : "读取中…"}</span>
    </div>
    <div class="muted">{name}</div>
    <progress value={total ? done : undefined} max={total || 1} aria-label="PDF 导入进度"></progress>
    <div class="modal-actions">
      <button type="button" class="ghost" disabled={cancelling} on:click={cancel}>
        {cancelling ? "正在取消…" : "取消导入"}
      </button>
    </div>
  </div>
</div>

<style>
  .modal {
    width: min(420px, 90%);
    box-sizing: border-box;
    overflow-wrap: anywhere;
  }
  progress {
    width: 100%;
    accent-color: #38bdf8;
  }
</style>
