import { defaultRender, type PdfSource, type Project } from "./project";
import type { Region, RegionFilter } from "./types";
import { fileName } from "./utils";
import { EditHistory } from "./editHistory.svelte";

let nextId = 1;
let nextUntitled = 1;

// Only the active tab owns a mounted editor. Media elements and timers stay out
// of the document, and the tab id (not the save path) owns its PDF cache.
export class ProjectTab {
  readonly id = nextId++;
  readonly history = new EditHistory(this);
  readonly untitled: string;
  path = $state<string | null>(null);
  scoreImages = $state<string[]>([]);
  scorePdf = $state<PdfSource | null>(null);
  audioFile = $state<string | null>(null);
  regions = $state.raw<Region[]>([]);
  render = $state.raw({ ...defaultRender });

  activeImageIndex = $state(0);
  selectedRegionId = $state<string | null>(null);
  regionFilter = $state<RegionFilter>("current");
  audioTime = $state(0);
  outputPath = $state("");
  message = $state("");
  scoreScroll = $state(0);
  regionScroll = $state(0);
  windowScroll = 0;

  // Page selection and playback are saved but do not mark the document dirty.
  // PDF thumbnails are temporary, never write their paths into a .doufu file.
  private content = $derived({
    scoreImages: this.scorePdf ? [] : this.scoreImages,
    scorePdf: this.scorePdf,
    audioFile: this.audioFile,
    regions: this.regions,
    render: this.render,
  });
  fingerprint = $derived(JSON.stringify(this.content));
  savedContent = $state("");
  dirty = $derived(this.fingerprint !== this.savedContent);

  constructor(path: string | null = null, project?: Project, relinked = false) {
    this.path = path;
    this.untitled = path ? "" : `未命名工程 ${nextUntitled++}`;
    if (project) {
      this.scoreImages = project.scoreImages;
      this.scorePdf = project.scorePdf ?? null;
      this.audioFile = project.audioFile;
      this.regions = project.regions;
      this.render = project.render;
      this.activeImageIndex = project.activeImageIndex;
      this.selectedRegionId = project.selectedRegionId;
      this.regionFilter = project.regionFilter;
      this.audioTime = project.audioTime;
    }
    if (!relinked) this.savedContent = this.fingerprint;
  }

  get name() {
    return this.path ? fileName(this.path) : this.untitled;
  }

  snapshot(): Project {
    return $state.snapshot({
      version: this.scorePdf ? 2 : 1,
      ...this.content,
      activeImageIndex: this.activeImageIndex,
      selectedRegionId: this.selectedRegionId,
      regionFilter: this.regionFilter,
      audioTime: this.audioTime,
    });
  }
}

// Native dialogs return absolute paths. Treat Windows drive and UNC paths
// consistently even if the same file was selected with different casing.
export function projectKey(path: string) {
  return /^(?:[A-Za-z]:[\\/]|\\\\)/.test(path)
    ? path.replaceAll("/", "\\").toLowerCase()
    : path;
}
