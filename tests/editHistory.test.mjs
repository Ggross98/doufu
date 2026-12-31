import assert from "node:assert/strict";
import { test } from "node:test";
import { createServer } from "vite";

// Use the project's Svelte transform, without starting an HTTP listener.
const server = await createServer({
  server: { middlewareMode: true, hmr: false, watch: null },
  optimizeDeps: { noDiscovery: true },
  logLevel: "error",
});
const { EditHistory } = await server
  .ssrLoadModule("/src/lib/editHistory.svelte.ts")
  .finally(() => server.close());

function createTab() {
  const tab = {
    regions: [],
    scoreImages: [],
    scorePdf: null,
    activeImageIndex: 0,
    selectedRegionId: null,
    get fingerprint() {
      return JSON.stringify([this.regions, this.scorePdf ?? this.scoreImages]);
    },
  };
  const history = new EditHistory(tab);
  function change(label, group) {
    history.edit("regions", () => {
      tab.regions = [{ id: "a", label }];
    }, group);
  }
  return { tab, history, change };
}

test("two open tabs retain independent undo and redo branches", async () => {
  const a = createTab();
  const b = createTab();
  a.change("one");
  a.change("two");
  b.change("other");
  await a.history.apply("undo");
  await b.history.apply("undo");
  a.change("new branch");
  assert.equal(a.history.canRedo, false);
  assert.equal(b.history.canRedo, true);
  await b.history.apply("redo");
  assert.equal(b.tab.regions[0].label, "other");
  assert.equal(a.tab.regions[0].label, "new branch");
  await a.history.apply("undo");
  assert.equal(a.tab.regions[0].label, "one");
});

test("a continuous edit is one step and a canceled change preserves redo", async () => {
  const { tab, history, change } = createTab();
  change("A");
  change("AB", "typing");
  change("ABC", "typing");
  await history.apply("undo");
  assert.equal(tab.regions[0].label, "A");
  change("AX", "typing");
  change("A", "typing");
  history.finish();
  await history.apply("redo");
  assert.equal(tab.regions[0].label, "ABC");
  history.finish();
  assert.equal(history.canRedo, false);
});

test("undoing a score replacement restores PDF pages atomically", async () => {
  const { tab, history } = createTab();
  tab.scorePdf = { path: "original.pdf", pageCount: 2 };
  tab.scoreImages = ["expired-1", "expired-2"];
  tab.regions = [{ id: "a", pageIndex: 1 }];
  tab.activeImageIndex = 1;
  tab.selectedRegionId = "a";
  history.edit("score", () => {
    tab.scoreImages = ["new.png"];
    tab.scorePdf = null;
    tab.regions = [];
    tab.activeImageIndex = 0;
    tab.selectedRegionId = null;
  });
  await assert.rejects(history.apply("undo", {
    loadPages: async () => { throw new Error("Canceled"); },
  }), /Canceled/);
  assert.deepEqual(tab.scoreImages, ["new.png"]);
  assert.equal(history.canUndo, true);
  assert.equal(history.canRedo, false);
  await history.apply("undo", {
    loadPages: async (images, path, count) => {
      assert.deepEqual(images, []);
      assert.equal(path, "original.pdf");
      assert.equal(count, 2);
      return ["fresh-1", "fresh-2"];
    },
  });
  assert.equal(tab.activeImageIndex, 1);
  assert.equal(tab.regions[0].id, tab.selectedRegionId);
  assert.deepEqual(tab.scoreImages, ["fresh-1", "fresh-2"]);
  assert.equal(history.canRedo, true);
});

test("only the last 100 steps are kept", async () => {
  const { history, change, tab } = createTab();
  for (let i = 0; i <= 100; i++) change(String(i));
  for (let i = 0; i < 100; i++) await history.apply("undo");
  assert.equal(history.canUndo, false);
  assert.equal(tab.regions[0].label, "0");
  for (let i = 0; i < 100; i++) await history.apply("redo");
  assert.equal(history.canRedo, false);
  assert.equal(tab.regions[0].label, "100");
});
