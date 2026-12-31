<script lang="ts">
  import { tick } from "svelte";
  import type { ProjectAction } from "$lib/project";
  import type { HistoryAction } from "$lib/editHistory.svelte";

  export let title: string | null;
  export let path: string | null;
  export let dirty: boolean;
  export let inert: boolean;
  export let onProject: (action: ProjectAction) => void;
  export let onHistory: (action: HistoryAction) => void;
  export let canUndo: boolean;
  export let canRedo: boolean;
  export let onPickScore: () => void;
  export let onPickAudio: () => void;
  export let resolution: string;
  export let onResolution: () => void;

  type MenuItem = {
    label: string;
    shortcut?: string;
    value?: string;
    hint?: string;
    divider?: boolean;
    run?: () => void;
  };

  let menus: { label: string; items: MenuItem[] }[];
  $: menus = [
    {
      label: "文件",
      items: [
        { label: "新建工程", shortcut: "Ctrl+N", run: () => onProject("new") },
        { label: "打开工程", shortcut: "Ctrl+O", run: () => onProject("open") },
        { label: "保存", shortcut: "Ctrl+S", divider: true, run: title ? () => onProject("save") : undefined },
        { label: "另存为", shortcut: "Ctrl+Shift+S", run: title ? () => onProject("saveAs") : undefined },
        { label: "关闭工程", shortcut: "Ctrl+W", divider: true, run: title ? () => onProject("close") : undefined },
      ],
    },
    {
      label: "编辑",
      items: title ? [
        { label: "撤销", shortcut: "Ctrl+Z", run: canUndo ? () => onHistory("undo") : undefined },
        { label: "重做", shortcut: "Ctrl+Y", run: canRedo ? () => onHistory("redo") : undefined },
        { label: "加载乐谱", divider: true, hint: "选择一份 PDF 或多张 PNG、JPG、WebP 图片", run: () => onPickScore() },
        { label: "加载音频", hint: "选择音频文件", run: () => onPickAudio() },
        { label: "视频分辨率", divider: true, value: resolution, run: () => onResolution() },
      ] : [],
    },
    { label: "视图", items: [] },
    { label: "帮助", items: [] },
  ];

  let bar: HTMLDivElement;
  let active = -1;
  let tabStop = 0;
  $: if (!title) tabStop = 0;
  $: if (inert) active = -1;

  function dismiss(event: PointerEvent | FocusEvent) {
    if (!bar.contains(event.target as Node)) active = -1;
  }

  function toggle(event: MouseEvent, index: number) {
    tabStop = index;
    active = active === index ? -1 : index;
    if (active === -1 && event.detail) (event.currentTarget as HTMLButtonElement).blur();
  }

  function hover(event: PointerEvent, index: number) {
    if (event.pointerType === "mouse" && active !== -1 && active !== index && menus[index].items.length) {
      active = tabStop = index;
      (event.currentTarget as HTMLButtonElement).focus();
    }
  }

  function run(item: MenuItem) {
    if (!item.run) return;
    active = -1;
    item.run();
  }

  async function navigate(event: KeyboardEvent) {
    if (event.ctrlKey || event.metaKey || event.altKey) {
      active = -1;
      return; // Let the existing project shortcuts reach the editor.
    }
    const key = event.key;
    if (key === "Tab") {
      active = -1;
      return;
    }
    // Enter and Space use native button activation, never the editor's time marker.
    event.stopPropagation();
    if (key === "Escape") {
      event.preventDefault();
      active = -1;
      const trigger = bar.querySelector<HTMLButtonElement>(".trigger[tabindex='0']");
      if (trigger && event.target === trigger) trigger.blur();
      else trigger?.focus();
      return;
    }
    if (key === "ArrowLeft" || key === "ArrowRight") {
      event.preventDefault();
      const step = key === "ArrowRight" ? 1 : -1;
      do {
        tabStop = (tabStop + step + menus.length) % menus.length;
      } while (!menus[tabStop].items.length);
      if (active !== -1) active = tabStop;
      bar.querySelectorAll<HTMLButtonElement>(".trigger")[tabStop].focus();
      return;
    }
    if (!["ArrowDown", "ArrowUp", "Home", "End"].includes(key)) return;
    event.preventDefault();
    active = tabStop;
    await tick();
    const items = Array.from(bar.querySelectorAll<HTMLButtonElement>(".item:enabled"));
    const current = items.indexOf(document.activeElement as HTMLButtonElement);
    const last = items.length - 1;
    const next = key === "Home" ? 0 : key === "End" ? last
      : key === "ArrowUp" ? (current <= 0 ? last : current - 1)
      : (current + 1) % items.length;
    items[next]?.focus();
  }
</script>

<svelte:window on:pointerdown={dismiss} on:focusin={dismiss} on:blur={() => (active = -1)} />

<header {inert}>
  <div role="menubar" tabindex="-1" aria-label="主菜单" bind:this={bar} on:keydown={navigate}>
    {#each menus as menu, index}
      <div class="group" role="none">
        <button
          type="button"
          class="trigger"
          class:active={active === index}
          role="menuitem"
          aria-haspopup={menu.items.length ? "menu" : undefined}
          aria-expanded={menu.items.length ? active === index : undefined}
          tabindex={tabStop === index ? 0 : -1}
          disabled={!menu.items.length}
          on:click={(event) => toggle(event, index)}
          on:pointerenter={(event) => hover(event, index)}
        >{menu.label}</button>
        {#if active === index}
          <div role="menu" aria-label={menu.label}>
            {#each menu.items as item}
              {#if item.divider}<hr />{/if}
              <button
                type="button"
                class="item"
                role="menuitem"
                tabindex="-1"
                disabled={!item.run}
                title={item.hint}
                aria-label={item.label}
                aria-keyshortcuts={item.shortcut?.replace("Ctrl", "Control")}
                on:click={() => run(item)}
              >
                {item.label}
                {#if item.shortcut}<kbd>{item.shortcut}</kbd>{/if}
                {#if item.value}<span class="value">{item.value}</span>{/if}
              </button>
            {/each}
          </div>
        {/if}
      </div>
    {/each}
  </div>
  {#if title}
    <div class="project">
      <h1 title={path ?? title}>{title}</h1>
      <span class:dirty role="status">
        {dirty ? "有未保存的更改" : path ? "已保存" : "支持多页 PDF 或多张图片"}
      </span>
    </div>
  {/if}
</header>

<style>
  header, [role="menubar"], .project, button {
    display: flex;
    align-items: center;
  }
  header {
    position: relative;
    z-index: 1;
    height: 44px;
    padding: 0 20px 0 14px;
    gap: 12px;
    color: #dce4ef;
    background: #111827;
    border-bottom: 1px solid #263245;
    user-select: none;
  }
  .group {
    position: relative;
  }
  button {
    font: inherit;
    font-size: 14px;
    color: inherit;
    padding: 0 13px;
    border: 0;
    border-radius: 6px;
    height: 32px;
    background: transparent;
    transition: background 100ms;
    white-space: nowrap;
  }
  button:disabled {
    opacity: 1;
    color: #8290a6;
    cursor: default;
  }
  button:hover:enabled, button.active, button:focus-visible {
    transform: none;
    box-shadow: none;
    background: #263449;
    color: #fff;
  }
  button:focus-visible {
    outline: 1px solid #60a5fa;
    outline-offset: -1px;
  }
  [role="menu"] {
    position: absolute;
    top: calc(100% + 4px);
    left: 0;
    min-width: 196px;
    padding: 5px;
    background: #182233;
    border: 1px solid #354259;
    border-radius: 9px;
    box-shadow: 0 12px 28px #02061780;
  }
  .item {
    width: 100%;
    height: 34px;
    justify-content: space-between;
    gap: 36px;
    padding: 0 11px;
  }
  .item:hover:enabled, .item:focus-visible {
    background: #25446f;
  }
  kbd, .value {
    color: #adbed6;
    font: 12px system-ui, sans-serif;
  }
  hr {
    border: 0;
    border-top: 1px solid #354259;
    margin: 5px 8px;
  }
  .project {
    margin-left: auto;
    gap: 14px;
    min-width: 0;
    white-space: nowrap;
  }
  h1 {
    margin: 0;
    font-size: 14px;
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  [role="status"] {
    color: #94a3b8;
    font-size: 12px;
  }
  .dirty {
    color: #fbbf24;
  }
  @media (max-width: 690px) {
    header { padding: 0 8px; gap: 6px; }
    .trigger { padding: 0 9px; }
    [role="status"]:not(.dirty) { display: none; }
  }
  @media (max-width: 475px) {
    .project { gap: 5px; }
    .dirty {
      overflow: hidden;
      width: 7px;
      height: 7px;
      border-radius: 50%;
      background: #fbbf24;
      color: transparent;
      flex-shrink: 0;
    }
  }
</style>
