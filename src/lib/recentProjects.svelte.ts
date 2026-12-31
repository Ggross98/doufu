import { projectKey } from "./projectTab.svelte";

const storageKey = "doufu.recentProjects.v1";
const limit = 10;

function loadRecent(): string[] {
  try {
    const data: unknown = JSON.parse(localStorage.getItem(storageKey) ?? "[]");
    if (!Array.isArray(data)) return [];
    const known = new Set<string>();
    const paths: string[] = [];
    for (const path of data) {
      if (typeof path !== "string" || !/\.doufu$/i.test(path)) continue;
      const key = projectKey(path);
      if (known.has(key)) continue;
      known.add(key);
      paths.push(path);
      if (paths.length === limit) break;
    }
    return paths;
  } catch {
    return [];
  }
}

export class RecentProjects {
  paths = $state.raw(loadRecent());

  remember(path: string) {
    const key = projectKey(path);
    this.update([path, ...this.paths.filter((item) => projectKey(item) !== key)].slice(0, limit));
  }

  remove(path: string) {
    this.update(this.paths.filter((item) => item !== path));
  }

  private update(paths: string[]) {
    this.paths = paths;
    try {
      localStorage.setItem(storageKey, JSON.stringify(paths));
    } catch {
      // History is optional. A storage failure must never prevent saving or closing.
    }
  }
}
