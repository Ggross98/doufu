<script lang="ts">
  export let scoreImages: string[] = [];
  export let pdfPath: string | undefined;
  export let activeIndex = 0;
  export let fileName: (path: string) => string;
  export let onSelect: (index: number) => void;
</script>

{#if scoreImages.length}
  <div class="file-chip" title={pdfPath}>
    {#if pdfPath}
      PDF · {fileName(pdfPath)} · 第 {activeIndex + 1} / {scoreImages.length} 页
    {:else}
      已选图片 {scoreImages.length} 张
    {/if}
  </div>
  <div class="thumbs">
    {#each scoreImages as img, idx}
      <button
        type="button"
        class:selected={idx === activeIndex}
        on:click={() => onSelect(idx)}
        title={pdfPath ? `第 ${idx + 1} 页` : fileName(img)}
      >
        {idx + 1}
      </button>
    {/each}
  </div>
{/if}
