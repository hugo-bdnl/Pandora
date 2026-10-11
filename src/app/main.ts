// Prototype entry point (render-dev, lot L2). Disposable: spec 001 section 2.3.
import { run } from "./bootstrap.ts";
import { showMessage } from "./overlay.ts";

run().catch((error: unknown) => {
  console.error(error);
  showMessage("Pandora could not start", [error instanceof Error ? error.message : String(error)]);
});
