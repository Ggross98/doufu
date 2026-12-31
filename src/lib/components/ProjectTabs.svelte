<script lang="ts">
  import { tick } from "svelte";
  import type { ProjectTab } from "$lib/projectTab.svelte";

  let { tabs, active, onSelect, onClose, onNew }: {
    tabs: ProjectTab[];
    active: ProjectTab;
    onSelect: (tab: ProjectTab) => void;
    onClose: (tab: ProjectTab) => void;
    onNew: () => void;
  } = $props();

  let strip: HTMLDivElement;

  // Keep the entire selected tab, including the close button, in view.
  $effect(() => {
    const item = strip.querySelector<HTMLElement>(`[data-tab="${active.id}"]`);
    if (item) {
      const start = item.offsetLeft;
      const end = start + item.offsetWidth;
      if (start < strip.scrollLeft) strip.scrollLeft = start;
      else if (end > strip.scrollLeft + strip.clientWidth) strip.scrollLeft = end - strip.clientWidth;
    }
  });

  async function handleKey(event: KeyboardEvent) {
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    event.stopPropagation();
    if (event.key === "Escape") {
      (event.currentTarget as HTMLButtonElement).blur();
      return;
    }
    const index = tabs.indexOf(active);
    const next = event.key === "ArrowRight" ? (index + 1) % tabs.length
      : event.key === "ArrowLeft" ? (index + tabs.length - 1) % tabs.length
      : event.key === "Home" ? 0 : event.key === "End" ? tabs.length - 1 : -1;
    if (next < 0) return;
    event.preventDefault();
    onSelect(tabs[next]);
    await tick();
    strip.querySelector<HTMLButtonElement>('[aria-selected="true"]')?.focus();
  }
</script>

<div class="bar">
  <div class="strip" role="tablist" aria-label="已打开的工程" bind:this={strip}>
    {#each tabs as tab (tab.id)}
      <div class="tab" class:active={tab === active} data-tab={tab.id} role="none">
        <button
          type="button"
          class="name"
          id={"tab-" + tab.id}
          role="tab"
          aria-controls="project-editor"
          aria-selected={tab === active}
          tabindex={tab === active ? 0 : -1}
          title={tab.path ?? tab.name}
          onkeydown={handleKey}
          onclick={(event) => {
            if (event.detail) event.currentTarget.blur();
            onSelect(tab);
          }}
        >
          <span>{tab.name}</span>
          {#if tab.dirty}<strong aria-label="未保存">*</strong>{/if}
        </button>
        <button
          type="button"
          class="close"
          aria-label={"关闭 " + tab.name}
          title={"关闭 " + tab.name + " (Ctrl+W)"}
          onkeydown={handleKey}
          onclick={() => onClose(tab)}
        >×</button>
      </div>
    {/each}
  </div>
  <button type="button" class="add" title="新建工程 (Ctrl+N)" aria-label="新建工程"
    onkeydown={handleKey} onclick={onNew}>+</button>
</div>

<style>
  .bar, .strip, .tab, button {
    display: flex;
    align-items: center;
  }
  .bar {
    padding: 4px 12px 0;
    gap: 5px;
    background: #0b1220;
    border-bottom: 1px solid #263245;
    user-select: none;
  }
  .strip {
    position: relative;
    min-width: 0;
    overflow-x: auto;
    scrollbar-width: thin;
    scrollbar-color: #354259 transparent;
    gap: 3px;
  }
  .tab {
    flex: none;
    max-width: min(236px, 70vw);
    padding-right: 5px;
    border-radius: 6px 6px 0 0;
    color: #a3b2c8;
  }
  .tab:hover { background: #162134; }
  .tab.active {
    background: #1b2a40;
    box-shadow: inset 0 2px #60a5fa;
    color: #f1f5f9;
  }
  button {
    border: 0;
    padding: 0;
    border-radius: 5px;
    background: transparent;
    color: inherit;
    font: inherit;
    font-size: 13px;
    justify-content: center;
  }
  button:hover:enabled {
    box-shadow: none;
    transform: none;
    color: white;
  }
  button:focus-visible { outline: 1px solid #60a5fa; outline-offset: -2px; }
  .name {
    min-width: 0;
    height: 34px;
    padding: 0 10px 0 13px;
    gap: 4px;
  }
  span { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  strong { color: #fbbf24; }
  .close, .add {
    flex: none;
    width: 22px;
    height: 22px;
    font-size: 17px;
    color: #94a3b8;
  }
  .add { width: 26px; height: 26px; font-size: 19px; }
  .close:hover:enabled, .add:hover:enabled { background: #344259; }
</style>
