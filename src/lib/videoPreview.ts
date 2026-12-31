import type { Region } from "./types";
import { clamp } from "./utils";

type Crop = Pick<Region, "x" | "y" | "width" | "height">;

// Keep the normalized crop and its four decimal places in sync with the
// crop -> scale -> pad filter in src-tauri/src/lib.rs.
function cropAxis(start: number, length: number, pixels: number) {
  const fraction = clamp(length, 0.001, 1);
  const toPixels = (value: number) => Math.round(pixels * Number(value.toFixed(4)));
  const size = Math.max(1, toPixels(fraction));
  const offset = toPixels(clamp(start, 0, 1 - fraction));
  return { offset: Math.min(offset, pixels - size), size };
}

export function frameLayout(
  region: Crop, imageWidth: number, imageHeight: number, width: number, height: number,
) {
  const x = cropAxis(region.x, region.width, imageWidth);
  const y = cropAxis(region.y, region.height, imageHeight);
  const scale = Math.min(width / x.size, height / y.size);
  const w = Math.max(1, Math.round(x.size * scale));
  const h = Math.max(1, Math.round(y.size * scale));

  // FFmpeg aligns the top-left padding to even pixels for yuv420p.
  return {
    source: { x: x.offset, y: y.offset, width: x.size, height: y.size },
    frame: { x: 2 * Math.floor((width - w) / 4), y: 2 * Math.floor((height - h) / 4), width: w, height: h },
  };
}

export function drawFrame(
  canvas: HTMLCanvasElement, image: HTMLImageElement, region: Crop,
  width: number, height: number, maxSide: number,
) {
  const { source, frame } = frameLayout(region, image.naturalWidth, image.naturalHeight, width, height);
  // Never allocate an output-sized canvas for an arbitrary project resolution.
  const scale = Math.min(1, maxSide / Math.max(width, height));
  const w = Math.max(1, Math.round(width * scale));
  const h = Math.max(1, Math.round(height * scale));
  if (canvas.width !== w) canvas.width = w;
  if (canvas.height !== h) canvas.height = h;

  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  ctx.setTransform(w / width, 0, 0, h / height, 0, 0);
  ctx.fillStyle = "white";
  ctx.fillRect(0, 0, width, height);
  ctx.imageSmoothingQuality = "high";
  ctx.drawImage(image,
    source.x, source.y, source.width, source.height,
    frame.x, frame.y, frame.width, frame.height,
  );
}
