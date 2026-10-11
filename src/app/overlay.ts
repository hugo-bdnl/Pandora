/** Minimal full-screen message used for refused parameters and fatal start-up errors (no silent defaults). */
export function showMessage(title: string, lines: readonly string[]): void {
  const box = document.createElement("div");
  box.setAttribute("role", "alert");
  box.style.cssText =
    "position:fixed;inset:0;display:flex;flex-direction:column;align-items:center;justify-content:center;" +
    "background:#05070b;color:#d8dee9;font:15px/1.5 system-ui,sans-serif;padding:2rem;text-align:center;";
  const h = document.createElement("h1");
  h.textContent = title;
  h.style.cssText = "font-size:20px;margin:0 0 1rem;font-weight:600;";
  box.append(h);
  for (const line of lines) {
    const p = document.createElement("p");
    p.textContent = line;
    p.style.cssText = "margin:.25rem 0;max-width:60rem;font-family:ui-monospace,Consolas,monospace;";
    box.append(p);
  }
  document.body.append(box);
}
