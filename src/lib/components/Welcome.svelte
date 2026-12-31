<script lang="ts">
  import { fileName } from "$lib/utils";

  let { busy, paths, onNew, onOpen, onRemove }: {
    busy: boolean;
    paths: string[];
    onNew: () => void;
    onOpen: (path?: string) => void;
    onRemove: (path: string) => void;
  } = $props();
</script>

<main class="welcome" inert={busy}>
  <div class="brand">
    <svg class="logo" viewBox="0 0 48 48" aria-hidden="true">
      <rect width="48" height="48" rx="13" fill="#2563eb" />
      <path d="M8 21v6m6-13v20m6-25v30m6-22v14m6-18v22m6-15v8"
        stroke="white" stroke-width="3.3" stroke-linecap="round" />
    </svg>
    <h1>欢迎使用 Doufu</h1>
  </div>

  <div class="actions">
    <button type="button" onclick={onNew} aria-keyshortcuts="Control+N">
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12h14M12 5v14" /></svg>
      新建工程 <kbd aria-hidden="true">Ctrl+N</kbd>
    </button>
    <button type="button" class="ghost" onclick={() => onOpen()} aria-keyshortcuts="Control+O">
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <path d="M3 18V6a2 2 0 0 1 2-2h5l2 3h6a2 2 0 0 1 2 2v1M3 19l3-8h16l-3 8H3Z" />
      </svg>
      打开工程 <kbd aria-hidden="true">Ctrl+O</kbd>
    </button>
  </div>

  <section aria-labelledby="recent-heading">
    <h2 id="recent-heading">近期工程</h2>
    {#if paths.length}
      <ul>
        {#each paths as path (path)}
          <li>
            <button type="button" class="open" title={path} onclick={() => onOpen(path)}>
              <svg viewBox="0 0 24 24" aria-hidden="true">
                <path d="M5 20V4a2 2 0 0 1 2-2h7l5 5v13a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2ZM14 2v6h5M9 12h6m-6 4h4" />
              </svg>
              <span class="details">
                <span>{fileName(path)}</span>
                <small>{path}</small>
              </span>
            </button>
            <button type="button" class="remove"
              aria-label={"从近期工程中移除 " + fileName(path)}
              title="从列表中移除，保留工程文件" onclick={() => onRemove(path)}>
              <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m6 6 12 12M6 18 18 6" /></svg>
            </button>
          </li>
        {/each}
      </ul>
    {:else}
      <div class="empty">
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <path d="M3 5v5h5M3 10a9 9 0 1 1 1 7M12 7v5l3 2" />
        </svg>
        <p>还没有近期工程</p>
        <small>打开或保存的工程会显示在这里</small>
      </div>
    {/if}
  </section>
</main>

<style>
  .welcome {
    max-width: 724px;
    margin: 0 auto;
    padding: clamp(36px, 11vh, 124px) 28px 40px;
  }
  .brand, button, li {
    display: flex;
    align-items: center;
  }
  .brand { gap: 16px; }
  h1 { margin: 0; font-size: 30px; font-weight: 600; }
  svg { width: 20px; height: 20px; flex-shrink: 0; }
  svg:not(.logo) {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.7;
    stroke-linejoin: round;
    stroke-linecap: round;
  }
  .logo { width: 48px; height: 48px; }
  .actions {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 14px;
    margin: 32px 0 40px;
  }
  .actions button {
    padding: 0 19px;
    height: 54px;
    gap: 12px;
    color: white;
    border-radius: 10px;
    font-size: 15px;
  }
  .ghost { border-color: #344257; background: #182233; }
  .ghost:hover:enabled { background: #223049; box-shadow: none; }
  kbd { margin-left: auto; font: 13px system-ui, sans-serif; opacity: 0.8; }
  button:focus-visible { outline: 2px solid #60a5fa; outline-offset: -2px; }
  h2 { margin: 0 0 14px; font-size: 17px; font-weight: 600; }
  .empty, ul {
    margin: 0;
    padding: 0;
    background: #111827;
    border: 1px solid #243044;
    border-radius: 12px;
  }
  .empty { padding: 38px 12px; text-align: center; color: #94a3b8; }
  .empty svg { width: 30px; height: 30px; color: #7186a3; }
  .empty p { color: #d1dbea; margin: 10px 0 5px; font-size: 15px; }
  small { font-size: 13px; color: #94a3b8; }
  ul { overflow: hidden; }
  li { padding-right: 14px; }
  li + li { border-top: 1px solid #243044; }
  li:hover, li:focus-within { background: #182438; }
  li button {
    padding: 0;
    background: transparent;
    border: none;
    font-weight: 500;
  }
  li button:hover:enabled { transform: none; box-shadow: none; }
  .open {
    flex: 1;
    min-width: 0;
    gap: 14px;
    text-align: left;
    padding: 14px 18px;
  }
  .open svg { color: #7eb2ff; }
  .details { display: grid; gap: 4px; min-width: 0; }
  .details > * { overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .remove { width: 30px; height: 30px; color: #8495af; justify-content: center; }
  .remove svg { width: 16px; height: 16px; }
  .remove:hover:enabled { color: white; background: #2b3a52; }
  @media (max-width: 550px) {
    .welcome { padding: 36px 18px; }
    h1 { font-size: 24px; }
    .logo { width: 40px; height: 40px; }
    .actions { grid-template-columns: 1fr; gap: 10px; margin: 24px 0 32px; }
  }
</style>
