import { defineConfig } from "vitest/config";

// Spec 001 CA-02: sim-core tests run in the Vitest "node" environment (no DOM, no GPU).
export default defineConfig({
  test: {
    environment: "node",
    include: ["src/**/*.test.ts", "tests/physics/**/*.test.ts", "tests/unit/**/*.test.ts", "tests/perf/**/*.test.ts"],
    passWithNoTests: false,
    coverage: {
      provider: "v8",
      include: ["src/sim-core/**/*.ts", "src/contracts/**/*.ts"],
      exclude: ["**/*.test.ts"],
    },
  },
});
