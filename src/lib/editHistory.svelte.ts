import type { ProjectTab } from "./projectTab.svelte";
import type { PdfSource, Project } from "./project";
import type { Region } from "./types";

export type HistoryAction = "undo" | "redo";
type RegionState = {
  regions: Region[];
  activeImageIndex: number;
  selectedRegionId: string | null;
};
type EditState =
  | ({ kind: "regions" } & RegionState)
  | (RegionState & {
      kind: "score";
      scorePdf: PdfSource | null;
      scoreImages: string[];
      scoreScroll: number;
      regionScroll: number;
    })
  | { kind: "audio"; audioFile: string | null; audioTime: number; outputPath: string }
  | { kind: "render"; render: Project["render"] };

type Change = { before: EditState; after: EditState };
type MediaHandlers = {
  loadPages: (images: string[], pdfPath?: string, expectedPages?: number) => Promise<string[]>;
  setAudio: (file: string | null, time: number, output: string) => void;
};
const limit = 100;

// Region edits replace the array and only the affected region. Share those
// immutable values across steps, never retain DOM nodes or rasterized PDF paths.
function capture(tab: ProjectTab, kind: EditState["kind"]): EditState {
  if (kind === "render") return { kind, render: tab.render };
  if (kind === "audio") {
    return { kind, audioFile: tab.audioFile, audioTime: tab.audioTime, outputPath: tab.outputPath };
  }
  const regions = {
    regions: tab.regions,
    activeImageIndex: tab.activeImageIndex,
    selectedRegionId: tab.selectedRegionId,
  };
  if (kind === "regions") return { kind, ...regions };
  return {
    kind, ...regions,
    scorePdf: tab.scorePdf,
    scoreImages: tab.scorePdf ? [] : tab.scoreImages,
    scoreScroll: tab.scoreScroll,
    regionScroll: tab.regionScroll,
  };
}

export class EditHistory {
  private past = $state.raw<Change[]>([]);
  private future = $state.raw<Change[]>([]);
  private pending = $state.raw<Change | null>(null);
  private group?: { key: string; before: EditState; fingerprint: string };

  constructor(private readonly tab: ProjectTab) {}

  get canUndo() { return !!this.pending || this.past.length > 0; }
  get canRedo() { return !this.pending && this.future.length > 0; }

  edit(kind: EditState["kind"], update: () => void, key?: string) {
    if (!key || key !== this.group?.key) this.finish();
    const before = this.group?.before ?? capture(this.tab, kind);
    const fingerprint = this.group?.fingerprint ?? this.tab.fingerprint;
    update();
    if (key) this.group = { key, before, fingerprint };
    this.pending = this.tab.fingerprint === fingerprint
      ? null
      : { before, after: capture(this.tab, kind) };
    if (!key) this.finish();
  }

  // A gesture that returns to its starting value preserves the redo branch.
  finish() {
    this.group = undefined;
    if (!this.pending) return;
    this.past = [...this.past.slice(1 - limit), this.pending];
    this.future = [];
    this.pending = null;
  }

  next(action: HistoryAction) {
    if (action === "undo") return (this.pending ?? this.past.at(-1))?.before;
    return this.pending ? undefined : this.future.at(-1)?.after;
  }

  async apply(action: HistoryAction, media: MediaHandlers) {
    const state = this.next(action);
    if (!state) return;
    const tab = this.tab;
    if (state.kind === "render") {
      tab.render = state.render;
    } else if (state.kind === "audio") {
      media.setAudio(state.audioFile, state.audioTime, state.outputPath);
    } else {
      if (state.kind === "score") {
        // Rebuild pages first. On failure or cancellation both stacks stay intact.
        const pdf = state.scorePdf;
        tab.scoreImages = await media.loadPages(state.scoreImages, pdf?.path, pdf?.pageCount);
        tab.scorePdf = pdf;
        tab.scoreScroll = state.scoreScroll;
        tab.regionScroll = state.regionScroll;
      }
      tab.regions = state.regions;
      tab.activeImageIndex = state.activeImageIndex;
      tab.selectedRegionId = state.selectedRegionId;
    }
    tab.message = "";
    this.finish();
    const from = action === "undo" ? this.past : this.future;
    const change = from.at(-1);
    if (!change) return;
    if (action === "undo") {
      this.future = [...this.future, change];
      this.past = this.past.slice(0, -1);
    } else {
      this.past = [...this.past, change];
      this.future = this.future.slice(0, -1);
    }
  }
}
