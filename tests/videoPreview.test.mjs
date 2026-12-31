import assert from "node:assert/strict";
import { test } from "node:test";
import { createServer } from "vite";

// Load the TypeScript helper without starting a development server.
const server = await createServer({
  configFile: false,
  server: { middlewareMode: true, ws: false, hmr: false, watch: null },
  optimizeDeps: { noDiscovery: true },
  logLevel: "error",
});
const { frameLayout, drawFrame } = await server
  .ssrLoadModule("/src/lib/videoPreview.ts")
  .finally(() => server.close());

const strip = { x: 0, y: 0.25, width: 1, height: 0.2 };

test("a wide score strip stays centered in landscape and portrait output", () => {
  const source = { x: 0, y: 180, width: 640, height: 144 };
  assert.deepEqual(frameLayout(strip, 640, 720, 1920, 1080), {
    source, frame: { x: 0, y: 324, width: 1920, height: 432 },
  });
  assert.deepEqual(frameLayout(strip, 640, 720, 360, 640), {
    source, frame: { x: 0, y: 278, width: 360, height: 81 },
  });
});

test("a tall selection fits by height with white space on both sides", () => {
  const region = { x: 0.25, y: 0.5, width: 0.15, height: 0.5 };
  assert.deepEqual(frameLayout(region, 1000, 600, 1280, 720), {
    source: { x: 250, y: 300, width: 150, height: 300 },
    frame: { x: 460, y: 0, width: 360, height: 720 },
  });
});

test("match FFmpeg crop rounding and yuv420p pad alignment", () => {
  const region = { x: 0.0624, y: 0.2544, width: 0.8833, height: 0.201 };
  assert.deepEqual(frameLayout(region, 640, 720, 1920, 1080), {
    source: { x: 40, y: 183, width: 565, height: 145 },
    frame: { x: 0, y: 292, width: 1920, height: 493 },
  });
});

test("limit preview memory and draw only the selection over white", () => {
  const image = { naturalWidth: 640, naturalHeight: 720 };
  const calls = [];
  const context = {
    setTransform(...args) { calls.push(args); },
    fillRect(...args) { calls.push([this.fillStyle, ...args]); },
    drawImage(...args) { calls.push(args); },
  };
  const canvas = { getContext: () => context };
  drawFrame(canvas, image, strip, 7680, 4320, 1024);
  assert.deepEqual([canvas.width, canvas.height], [1024, 576]);
  assert.deepEqual(calls, [
    [1024 / 7680, 0, 0, 576 / 4320, 0, 0],
    ["white", 0, 0, 7680, 4320],
    [image, 0, 180, 640, 144, 0, 1296, 7680, 1728],
  ]);
});
