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
const { screenshotPath } = await server
  .ssrLoadModule("/src/lib/utils.ts")
  .finally(() => server.close());

const region = { pageIndex: 1, label: "2-1" };

test("use the project folder and the selected image's basename", () => {
  const image = "D:/scores/part.02.png";
  assert.equal(
    screenshotPath("C:\\工程\\A.doufu", image, undefined, region),
    "C:\\工程\\part.02_2-1.png",
  );
  assert.equal(
    screenshotPath(null, image, undefined, { ...region, label: "A / B" }),
    "D:/scores/part.02_A_B.png",
  );
});

test("use the original PDF, never the raster cache, and number pages from one", () => {
  const cached = "C:/tmp/page-0002.png";
  const pdf = "D:/scores/Resphoina.pdf";
  assert.equal(screenshotPath(null, cached, pdf, region), "D:/scores/Resphoina_p2_2-1.png");
  assert.equal(
    screenshotPath("C:/B.doufu", cached, pdf, { ...region, label: "" }),
    "C:/Resphoina_p2_region.png",
  );
});
