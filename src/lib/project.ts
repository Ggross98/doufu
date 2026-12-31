import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import type { Region, RegionFilter } from "./types";
import { audioFilter, imageFilter, pdfFilter, fileName } from "./utils";

export const defaultRender = {
  targetWidth: 1920,
  targetHeight: 1080,
  videoEncoder: "libx264",
  audioEncoder: "aac",
};

export function validResolution(width: number, height: number) {
  // Both the project file and the render command use Rust u32 dimensions.
  return [width, height].every((n) => Number.isInteger(n) && n > 0 && n <= 0xffffffff);
}

export type PdfSource = { path: string; pageCount: number };

export type Project = {
  version: 1 | 2;
  scorePdf?: PdfSource | null;
  scoreImages: string[];
  audioFile: string | null;
  regions: Region[];
  render: typeof defaultRender;
  activeImageIndex: number;
  selectedRegionId: string | null;
  regionFilter: RegionFilter;
  audioTime: number;
};

export type ProjectAction = "new" | "open" | "save" | "saveAs" | "close";

const filters = [{ name: "Doufu 工程", extensions: ["doufu"] }];

export function pickProject() {
  return open({ title: "打开工程", filters, multiple: false });
}

export async function pickSavePath(suggestion?: string) {
  const path = await save({
    title: "保存工程",
    filters,
    defaultPath: suggestion?.replace(/\.[^./\\]+$/, ".doufu") ?? "未命名.doufu",
  });
  if (!path || /\.doufu$/i.test(path)) return path;
  // The native dialog must confirm overwrites for the actual destination.
  throw new Error("请以 .doufu 为扩展名保存工程");
}

export async function readProject(path: string) {
  const { project, missing } = await invoke<{ project: Project; missing: string[] }>(
    "load_project", { path },
  );
  for (const old of new Set(missing)) {
    const isAudio = old === project.audioFile;
    const isPdf = old === project.scorePdf?.path;
    const asset = isAudio ? "音频" : isPdf ? "PDF 谱面" : `第 ${project.scoreImages.indexOf(old) + 1} 页`;
    const filter = isAudio ? audioFilter : isPdf ? pdfFilter : imageFilter;
    const replacement = await open({
      title: `重新定位${asset} · ${fileName(old)}`,
      filters: [filter],
      multiple: false,
    });
    if (!replacement) return null;
    const extension = replacement.split(".").pop()?.toLowerCase();
    if (!extension || !filter.extensions.includes(extension)) {
      throw new Error("替换素材格式不支持，请重新打开工程。");
    }
    if (isAudio) project.audioFile = replacement;
    else if (isPdf && project.scorePdf) project.scorePdf.path = replacement;
    else project.scoreImages = project.scoreImages.map((p) => p === old ? replacement : p);
  }
  return { project, relinked: missing.length > 0 };
}
