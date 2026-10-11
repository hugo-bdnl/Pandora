import { defineConfig } from "@playwright/test";

// Spec 001 section 5: production build served statically, Chrome stable, 1920x1080, DPR 1,
// vsync and frame-rate limit disabled for performance runs.
export default defineConfig({
  testDir: "tests/e2e",
  fullyParallel: false,
  workers: 1,
  reporter: [["list"], ["json", { outputFile: "test-results/e2e.json" }]],
  use: {
    baseURL: "http://localhost:4173",
    viewport: { width: 1920, height: 1080 },
    deviceScaleFactor: 1,
    channel: "chrome",
    launchOptions: {
      args: ["--disable-gpu-vsync", "--disable-frame-rate-limit"],
    },
  },
  webServer: {
    command: "npm run build && npm run preview -- --port 4173 --strictPort",
    url: "http://localhost:4173",
    reuseExistingServer: true,
    timeout: 120_000,
  },
});
