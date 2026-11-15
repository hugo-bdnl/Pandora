#!/usr/bin/env node
// PostToolUse hook: formats a Rust file right after Edit/Write so `cargo fmt --check` passes at the gate.
// Reads the tool input on stdin, runs rustfmt on the edited .rs file, fails silently otherwise.
const { spawnSync } = require("child_process");
let raw = "";
process.stdin.setEncoding("utf8");
process.stdin.on("data", (c) => { raw += c; });
process.stdin.on("end", () => {
  try {
    const input = JSON.parse(raw);
    const file = input && input.tool_input && input.tool_input.file_path;
    if (typeof file === "string" && file.endsWith(".rs")) {
      spawnSync("rustfmt", ["--edition", "2024", file], { stdio: "ignore", timeout: 20000 });
    }
  } catch (_) { /* never block the tool */ }
  process.stdout.write(raw);
});
