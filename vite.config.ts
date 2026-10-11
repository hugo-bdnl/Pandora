import { defineConfig } from "vite";

// Production build is served as static files (ADR-0006, ADR-0007).
export default defineConfig({
  build: {
    target: "es2023",
    sourcemap: true,
  },
  worker: {
    format: "es",
  },
});
