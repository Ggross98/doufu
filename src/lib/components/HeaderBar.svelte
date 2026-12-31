<script lang="ts">
  import type { ProjectAction } from "$lib/project";

  export let title: string;
  export let path: string | null;
  export let dirty: boolean;
  export let onProject: (action: ProjectAction) => void;
  export let onPickScore: () => void;
  export let onPickAudio: () => void;
</script>

<header class="section header">
  <div class="project">
    <h1 title={path ?? title}>{title}</h1>
    <p class:dirty class="hint" role="status">
      {dirty ? "有未保存的更改" : path ? "已保存" : "支持多页 PDF 或多张图片"}
    </p>
  </div>
  <div class="actions">
    <div class="project-actions">
      <button class="ghost" title="新建工程 (Ctrl+N)" on:click={() => onProject("new")}>新建</button>
      <button class="ghost" title="打开工程 (Ctrl+O)" on:click={() => onProject("open")}>打开工程</button>
      <button title="保存工程 (Ctrl+S)" on:click={() => onProject("save")}>保存</button>
      <button class="ghost" title="另存为 (Ctrl+Shift+S)" on:click={() => onProject("saveAs")}>另存为</button>
    </div>
    <button title="选择一份 PDF 或多张 PNG、JPG、WebP 图片" on:click={onPickScore}>选择谱面</button>
    <button on:click={onPickAudio}>选择音频</button>
  </div>
</header>

<style>
  .header {
    flex-wrap: wrap;
    align-items: center;
  }
  .project {
    flex: 1 1 180px;
    min-width: 0;
  }
  h1 {
    font-size: 20px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .dirty {
    color: #fbbf24;
  }
  .project-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding-right: 12px;
    border-right: 1px solid #334155;
  }
</style>
