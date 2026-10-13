/**
 * Raw run record written by the harness (tests/perf/results/<date>_<commit>/<scene>_<option>_run<n>_<timestamp>.json)
 * and the pure functions that turn a set of records into the tables and the verdict of the validation report
 * (Annex A and rule of section 7 of spec 001). No fs here: unit-tested in perf-lib.test.ts.
 */
import { evaluateCappedRun, evaluateRun, worstOf } from "./probe-analysis.ts";
import type { CaRow, RunMetrics, Verdict } from "./probe-analysis.ts";

export interface RunRecord {
  readonly schema: 1;
  readonly kind: "perf" | "capped" | "path-b" | "dry-run";
  readonly scene: "r1" | "bench";
  readonly option: "A" | "B" | "C";
  readonly k: number | null;
  readonly run: number;
  readonly url: string;
  readonly query: Readonly<Record<string, string>>;
  /** Short commit (`git rev-parse --short HEAD`) of the measured tree. */
  readonly commit: string;
  readonly dirtyWorkingTree: boolean;
  readonly startedAt: string;
  readonly chromeVersion: string;
  readonly chromeFlags: readonly string[];
  /** Hardware acceleration evidence; a run whose unmasked renderer lacks "RX 6700" is INVALID and not counted. */
  readonly gpu: { readonly unmaskedRenderer: string | null; readonly unmaskedVendor: string | null; readonly featureStatus: unknown; readonly devices: unknown; readonly valid: boolean; readonly reason: string };
  /** True when the probe reported the end of its measurement window (false: run aborted/partial, e.g. dry run). */
  readonly probeDone: boolean;
  readonly perturbedByScreenshots: boolean;
  readonly probeExport: unknown;
  /** Long tasks seen by the harness PerformanceObserver over the whole run (cross-check of the probe list). */
  readonly ownLongTasks: readonly { startMs: number; durationMs: number }[];
  readonly consoleErrors: readonly string[];
  readonly vram: { readonly gpuPid: number | null; readonly baselineMaxBytes: number | null; readonly peakBytes: number | null; readonly deltaBytes: number | null; readonly csvFile: string | null; readonly note: string };
  readonly heaps: { readonly mainMaxBytes: number | null; readonly workers: readonly { url: string; maxUsedBytes: number }[] };
  readonly metrics: RunMetrics;
  readonly rows: readonly CaRow[];
  /** Power plan and busiest processes at the start of the run (CA-30, section 5); absent in records before 2026-10-14. */
  readonly conditions?: { readonly powerPlan: string | null; readonly topProcesses: readonly { name: string; cpuPercent: number }[] | null; readonly unavailable: readonly string[] };
  /** File name of the raw JSON, filled by `summarize` when loading (not written by the harness). */
  readonly file?: string;
}

/** Heap maxima by role from the worker URLs (simulation Worker vs particle shards); unknown names count as simulation. */
export function workerHeapMaxima(workers: readonly { url: string; maxUsedBytes: number }[]): { sim: number | null; particles: number | null } {
  const particles = workers.filter((w) => /particle|shard/i.test(w.url)).map((w) => w.maxUsedBytes);
  const sim = workers.filter((w) => !/particle|shard/i.test(w.url)).map((w) => w.maxUsedBytes);
  return { sim: sim.length > 0 ? Math.max(...sim) : null, particles: particles.length > 0 ? Math.max(...particles) : null };
}

export function rowsFor(metrics: RunMetrics, record: Pick<RunRecord, "vram" | "heaps" | "kind" | "option">): CaRow[] {
  const heaps = workerHeapMaxima(record.heaps.workers);
  if (record.kind === "capped") return [evaluateCappedRun(metrics)];
  return evaluateRun(metrics, {
    vramDeltaBytes: record.vram.deltaBytes,
    mainHeapMaxBytes: record.heaps.mainMaxBytes,
    simWorkerHeapMaxBytes: heaps.sim,
    particleWorkerHeapMaxBytes: heaps.particles,
    requireParticleWorkerHeap: record.option === "C",
  });
}

const f = (x: number | null, d = 2): string => (x === null ? "n/a" : x.toFixed(d));

/** `sim` source of a run: URL query first, then the probe meta, default `real` (as the app does). */
export function simSourceOf(r: RunRecord): string {
  const fromQuery = r.query["sim"];
  if (typeof fromQuery === "string") return fromQuery;
  const params = ((r.probeExport as { meta?: { params?: { sim?: unknown } } } | null)?.meta?.params) ?? {};
  return typeof params.sim === "string" ? params.sim : "real";
}

/** Display name of a run: its raw JSON file when known, otherwise the harness naming scheme. */
export const runName = (r: RunRecord): string => r.file ?? `${r.scene}_${r.option}_run${r.run}.json`;

/**
 * Why a run cannot enter the verdict (empty = counted). A run excluded here is listed by `renderInvalidRuns`,
 * never silently dropped and never counted.
 */
export function exclusionReasons(r: RunRecord): string[] {
  const reasons: string[] = [];
  if (!r.gpu.valid) reasons.push(`GPU invalide : ${r.gpu.reason}`);
  if (r.kind === "dry-run") reasons.push("run à blanc (dry-run)");
  if (!r.probeDone) reasons.push("fenêtre de mesure de la sonde non terminée (probeDone = false)");
  if (simSourceOf(r) === "fake") reasons.push("Worker factice (sim=fake) : ni débit ni occupation représentatifs");
  if (r.dirtyWorkingTree) reasons.push("arbre de travail modifié (src/public/package*.json) : non reproductible depuis le commit");
  if (r.metrics.truncated || (r.probeExport as { truncated?: unknown } | null)?.truncated === true) reasons.push("export de la sonde tronqué");
  if (r.perturbedByScreenshots) reasons.push("run perturbé par les captures d'écran");
  for (const why of r.metrics.invalidReasons ?? []) reasons.push(why);
  return reasons;
}

/** Records usable for the verdict. */
export const isCounted = (r: RunRecord): boolean => exclusionReasons(r).length === 0;

export function renderInvalidRuns(records: readonly RunRecord[]): string {
  const bad = records.map((r) => ({ r, why: exclusionReasons(r) })).filter((x) => x.why.length > 0);
  return bad.length === 0 ? "Aucun run invalide." : bad.map((x) => `- INVALIDE (non compté) ${runName(x.r)} : ${x.why.join(" ; ")}`).join("\n");
}

/** Annex A table "Performance - une ligne par (scene, option, run)": every counted run, reruns included. */
export function renderPerfRows(allRecords: readonly RunRecord[]): string {
  const records = allRecords.filter(isCounted);
  const header = [
    "| Scène | Option | Run | Frame méd. (ms) | p99 (ms) | GPU méd. (ms) | Ans sim./s | Bornages | Événements de bornage (info) | Occupation max Worker | Tâche longue max (ms) | onmessage max (ms) | Latence p99 (ms) | VRAM pic (Go) | Tas principal / Worker (Mo) | JSON |",
    "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|",
  ];
  const lines = records
    .filter((r) => r.kind === "perf")
    .map((r) => {
      const m = r.metrics;
      const w = workerHeapMaxima(r.heaps.workers);
      const mb = (b: number | null): string => (b === null ? "n/a" : (b / 1e6).toFixed(0));
      const frame = m.vsyncLocked ? m.inferredFrameMedianMs : (m.frameMedianMs ?? m.inferredFrameMedianMs);
      return `| ${r.scene} | ${r.option}${r.k !== null ? ` (k=${r.k})` : ""} | ${r.run} | ${f(frame)}${m.vsyncLocked ? " (inféré, vsync)" : ""} | ${f(m.frameP99Ms)} | ${f(m.gpuMedianMs)} | ${f(m.simYearsPerS, 9)} | ${m.clockClamps ?? "n/a"} | ${m.clockClampEvents ?? "n/a"} | ${m.busyRatioMax === null ? "n/a" : `${(m.busyRatioMax * 100).toFixed(0)} %`} | ${f(m.longTaskMaxMs)} | ${f(m.onmessageMaxMs)} | ${m.latencyP99Ms === null ? "non mesurée" : f(m.latencyP99Ms)} | ${r.vram.peakBytes === null ? "n/a" : (r.vram.peakBytes / 1e9).toFixed(3)} | ${mb(r.heaps.mainMaxBytes)} / ${mb(w.sim)} | ${runName(r)} |`;
    });
  return [...header, ...lines].join("\n");
}

// ---------------------------------------------------------------------------------------------------------------
// Spec 001 section 7 in code.
// ---------------------------------------------------------------------------------------------------------------

const SEVERITY: Record<Verdict, number> = { PASS: 0, "non mesuré": 1, FAIL: 2 };

/** Worst verdict: FAIL > non mesuré > PASS; an empty list is "non mesuré" (a missing run is not a pass). */
export function worstVerdict(verdicts: readonly Verdict[]): Verdict {
  if (verdicts.length === 0) return "non mesuré";
  return verdicts.reduce<Verdict>((v, x) => (SEVERITY[x] > SEVERITY[v] ? x : v), "PASS");
}

/** One physics gate result (`tests/physics/results/<id>.json`), as read by `summarize`. */
export interface PhysicsResult {
  /** File base name, e.g. "CA-21_B". */
  readonly id: string;
  readonly ca: string;
  readonly pass: boolean | null;
  readonly commit?: string | undefined;
  readonly dirtyWorkingTree?: boolean | undefined;
}

/** CA of the physics gate that must pass for any performance number to be valid (spec 7, "Porte"). */
export const GATE_CAS: readonly string[] = ["CA-10", "CA-11", "CA-12", "CA-13", "CA-14", "CA-15"];

/** Exactness results that make an ADR-0008 option eligible (spec 7): A: CA-20 ; B: CA-21 ; C: CA-21 and CA-22. */
export const ELIGIBILITY_IDS: Readonly<Record<"A" | "B" | "C", readonly string[]>> = { A: ["CA-20_A"], B: ["CA-21_B"], C: ["CA-21_C", "CA-22"] };

const sameCommit = (a: string, b: string): boolean => a.length > 0 && b.length > 0 && (a.startsWith(b) || b.startsWith(a));

/**
 * Prefixes whose modification cannot change measured behaviour: a physics gate taken at an earlier commit stays valid
 * when `git diff <gate commit> <campaign commit>` touches only these paths (orchestrator rule, 2026-10-14).
 */
export const NON_CODE_PREFIXES: readonly string[] = ["docs/", "tests/physics/results/", "tests/perf/", ".claude/"];

export const isNonCodePath = (file: string): boolean => NON_CODE_PREFIXES.some((p) => file.replaceAll("\\", "/").startsWith(p));

/** Files changed between two commits (`git diff --name-only`), or null when git cannot tell (unknown commit...). */
export type DiffFiles = (fromCommit: string, toCommit: string) => readonly string[] | null;

export interface GateAnalysis {
  readonly problems: readonly string[];
  /** Informative lines: gate commits accepted through the non-code diff rule, with the compared files. */
  readonly notes: readonly string[];
}

/** Blocking problems of the physics gate (any of them makes the verdict "non concluant") and acceptance notes. */
export function analyzeGate(physics: readonly PhysicsResult[] | undefined, campaignCommits: readonly string[], diff?: DiffFiles): GateAnalysis {
  if (physics === undefined) return { problems: ["porte physique non fournie : résultats tests/physics/results absents"], notes: [] };
  const problems: string[] = [];
  const notes: string[] = [];
  const decided = new Set<string>();
  /** Commit mismatch: accepted only when the diff touches no code; reported once per (gate commit, campaign commit). */
  const checkMismatch = (id: string, gateCommit: string, campaignCommit: string): void => {
    const key = `${gateCommit}|${campaignCommit}`;
    const short = gateCommit.slice(0, 9);
    if (diff === undefined) {
      problems.push(`porte physique : ${id} sur le commit ${short} ≠ campagne ${campaignCommit}`);
      return;
    }
    if (decided.has(key)) return;
    decided.add(key);
    const files = diff(gateCommit, campaignCommit);
    if (files === null) {
      problems.push(`porte physique : commit ${short} ≠ campagne ${campaignCommit} et git diff indisponible (commit inconnu ?)`);
      return;
    }
    const code = files.filter((f) => !isNonCodePath(f));
    if (code.length > 0) {
      problems.push(`porte physique : commit ${short} ≠ campagne ${campaignCommit} et le diff touche du code (${code.length} fichier(s) : ${code.slice(0, 10).join(", ")}${code.length > 10 ? ", ..." : ""})`);
      return;
    }
    notes.push(`porte physique ${short} acceptée pour la campagne ${campaignCommit} : git diff ne touche que ${NON_CODE_PREFIXES.join(", ")}. Fichiers comparés (${files.length}) : ${files.length === 0 ? "aucun" : files.join(", ")}`);
  };
  for (const ca of GATE_CAS) {
    const own = physics.filter((p) => p.ca === ca);
    if (own.length === 0) problems.push(`porte physique : aucun résultat pour ${ca}`);
    for (const p of own) {
      if (p.pass !== true) problems.push(`porte physique : ${p.id} en échec (pass = ${String(p.pass)})`);
    }
  }
  for (const p of physics.filter((x) => GATE_CAS.includes(x.ca))) {
    if (p.commit === undefined) problems.push(`porte physique : ${p.id} sans commit (ancien format : relancer \`npx vitest run tests/physics\`)`);
    else if (p.dirtyWorkingTree !== false) problems.push(`porte physique : ${p.id} mesuré sur un arbre modifié`);
    else for (const c of campaignCommits) if (!sameCommit(p.commit, c)) checkMismatch(p.id, p.commit, c);
  }
  return { problems, notes };
}

/** Blocking problems only (see `analyzeGate`). Without `diff`, a gate commit different from the campaign blocks. */
export function gateProblems(physics: readonly PhysicsResult[] | undefined, campaignCommits: readonly string[], diff?: DiffFiles): string[] {
  return [...analyzeGate(physics, campaignCommits, diff).problems];
}

/** Counted perf-like records must all come from one commit (mixing commits invalidates the campaign). */
export function commitProblems(records: readonly RunRecord[]): string[] {
  const commits = [...new Set(records.filter((r) => r.kind !== "dry-run").map((r) => r.commit))];
  return commits.length > 1 ? [`runs de commits différents (${commits.join(", ")}) : campagne refusée, relancer sur un seul commit`] : [];
}

export interface Group {
  readonly scene: "r1" | "bench";
  readonly option: "A" | "B" | "C";
  readonly runs: readonly RunRecord[];
}

/** Counted `perf` runs grouped by (scene, option); reruns are all kept (the worst applies), never overwritten. */
export function groupRuns(records: readonly RunRecord[]): Group[] {
  const map = new Map<string, RunRecord[]>();
  for (const r of records.filter((x) => x.kind === "perf" && isCounted(x))) {
    const key = `${r.scene}|${r.option}`;
    map.set(key, [...(map.get(key) ?? []), r]);
  }
  return [...map].map(([key, runs]) => ({ scene: key.split("|")[0] as Group["scene"], option: key.split("|")[1] as Group["option"], runs })).sort((a, b) => `${a.scene}${a.option}`.localeCompare(`${b.scene}${b.option}`));
}

export const RUNS_PER_GROUP = 3;

/** CA rows of one group: worst of the runs for each CA, plus the derived CA-23 (r1) / CA-24 (bench). */
export interface GroupCa {
  readonly ca: string;
  readonly criterion: string;
  readonly threshold: string;
  readonly measured: readonly string[];
  readonly verdict: Verdict;
  readonly files: readonly string[];
}

export function groupCaRows(g: Group): GroupCa[] {
  const cas = [...new Set(g.runs.flatMap((r) => r.rows.map((x) => x.ca)))].sort();
  const out: GroupCa[] = [];
  for (const ca of cas) {
    const rows = g.runs.map((r) => ({ r, row: r.rows.find((x) => x.ca === ca) }));
    const present = rows.filter((x): x is { r: RunRecord; row: CaRow } => x.row !== undefined);
    // A run without the row (missing) can never turn a FAIL into a PASS: it counts as "non mesuré".
    const verdicts = rows.map((x) => x.row?.verdict ?? "non mesuré");
    out.push({ ca, criterion: present[0]!.row.criterion, threshold: present[0]!.row.threshold, measured: present.map((x) => `#${x.r.run}: ${x.row.measured}`), verdict: worstVerdict(verdicts), files: present.map((x) => runName(x.r)) });
  }
  const occupation = out.find((x) => x.ca === "CA-23/24");
  const p2 = out.find((x) => x.ca === "CA-33");
  if (occupation !== undefined && p2 !== undefined) {
    const id = g.scene === "r1" ? "CA-23" : "CA-24";
    out.push({ ca: id, criterion: `D${g.scene === "r1" ? 1 : 2} option ${g.option}`, threshold: "P2 tenu (CA-33) ET occupation de chaque Worker <= 80 %", measured: [`CA-33 ${p2.verdict} ; occupation ${occupation.verdict}`], verdict: worstVerdict([p2.verdict, occupation.verdict]), files: p2.files });
  }
  return out;
}

export type GoVerdict = "Go" | "Go conditionnel" | "No-go physique" | "No-go rendu" | "Non concluant";

export interface Synthesis {
  readonly blockers: readonly string[];
  readonly warnings: readonly string[];
  /** Informative notes (gate accepted through the non-code diff rule, with the compared files). */
  readonly notes: readonly string[];
  readonly groups: readonly { readonly group: Group; readonly rows: readonly GroupCa[] }[];
  readonly retained: "A" | "B" | "C" | null;
  readonly verdict: GoVerdict;
  readonly reason: string;
}

export interface SynthesisContext {
  /** Physics gate results (undefined = not provided: blocker). */
  readonly physics?: readonly PhysicsResult[] | undefined;
  /** CA-30 `config.json` present in the results directory. */
  readonly hasConfig?: boolean | undefined;
  /** `git diff --name-only` between two commits: enables the "gate at an earlier, code-identical commit" rule. */
  readonly diffFiles?: DiffFiles | undefined;
}

/** Applies spec 001 section 7: gate, option retention (ADR-0008), verdict table. */
export function synthesize(records: readonly RunRecord[], ctx: SynthesisContext = {}): Synthesis {
  const blockers: string[] = [];
  const warnings: string[] = [];
  const counted = records.filter(isCounted);
  blockers.push(...commitProblems(counted));
  const gate = analyzeGate(ctx.physics, [...new Set(counted.map((r) => r.commit))], ctx.diffFiles);
  blockers.push(...gate.problems);
  if (ctx.hasConfig !== true) blockers.push("CA-30 : config.json absent (sans relevé de configuration, pas de verdict)");

  const groups = groupRuns(records).map((group) => ({ group, rows: groupCaRows(group) }));
  for (const { group } of groups) {
    if (group.runs.length < RUNS_PER_GROUP) blockers.push(`${group.scene}/${group.option} : ${group.runs.length} run(s) compté(s), ${RUNS_PER_GROUP} requis`);
    if (group.runs.length > RUNS_PER_GROUP) warnings.push(`${group.scene}/${group.option} : ${group.runs.length} runs comptés (relances) ; le pire de tous s'applique`);
    const ks = new Set(group.runs.map((r) => r.k));
    if (ks.size > 1) blockers.push(`${group.scene}/${group.option} : valeurs de k mélangées`);
  }
  const verdictOf = (scene: Group["scene"], option: Group["option"], ca: string): Verdict => groups.find((x) => x.group.scene === scene && x.group.option === option)?.rows.find((r) => r.ca === ca)?.verdict ?? "non mesuré";

  const physics = ctx.physics ?? [];
  const eligible = (o: "A" | "B" | "C"): boolean => ELIGIBILITY_IDS[o].every((id) => physics.find((p) => p.id === id)?.pass === true);
  const options = (["A", "B", "C"] as const).filter(eligible);
  const strict = options.find((o) => verdictOf("r1", o, "CA-23") === "PASS" && verdictOf("bench", o, "CA-24") === "PASS");
  const lenient = options.find((o) => verdictOf("r1", o, "CA-23") === "PASS");
  const retained = strict ?? lenient ?? null;

  let verdict: GoVerdict;
  let reason: string;
  if (retained === null) {
    const unmeasured = options.some((o) => verdictOf("r1", o, "CA-23") === "non mesuré");
    verdict = unmeasured || options.length === 0 ? "Non concluant" : "No-go physique";
    reason = options.length === 0 ? "aucune option éligible (exactitude CA-20/21/22)" : unmeasured ? "CA-23 non mesuré pour une option éligible" : "aucune option éligible ne passe CA-23 (P2 sur r1)";
  } else {
    const ca32 = verdictOf("bench", retained, "CA-32");
    const ca33r1 = verdictOf("r1", retained, "CA-33");
    const ca33bench = verdictOf("bench", retained, "CA-33");
    const detail = `option ${retained} : CA-32 bench ${ca32}, CA-33 r1 ${ca33r1}, CA-33 bench ${ca33bench}`;
    if (ca33r1 === "FAIL") [verdict, reason] = ["No-go physique", detail];
    else if (ca32 === "FAIL") [verdict, reason] = ["No-go rendu", detail];
    else if (ca32 === "non mesuré" || ca33r1 === "non mesuré" || ca33bench === "non mesuré") [verdict, reason] = ["Non concluant", `${detail} (mesure manquante)`];
    else if (ca33bench === "FAIL") [verdict, reason] = ["Go conditionnel", detail];
    else [verdict, reason] = ["Go", detail];
  }
  if (blockers.length > 0) {
    reason = `${reason} ; verdict calculé écarté : ${verdict}`;
    verdict = "Non concluant";
  }
  return { blockers, warnings, notes: gate.notes, groups, retained, verdict, reason };
}

/** CA-32 only blocks on `bench`; r1 values are informative. */
const blockingNote = (scene: Group["scene"], ca: string): string => (ca === "CA-32" && scene === "r1" ? " (informatif sur r1)" : "");

export function renderSynthesis(records: readonly RunRecord[], ctx: SynthesisContext = {}): string {
  const s = synthesize(records, ctx);
  const lines: string[] = [];
  if (s.blockers.length > 0) lines.push("**BLOQUANT**", ...s.blockers.map((b) => `- ${b}`), "");
  if (s.warnings.length > 0) lines.push("Avertissements", ...s.warnings.map((w) => `- ${w}`), "");
  if (s.notes.length > 0) lines.push("Notes", ...s.notes.map((n) => `- ${n}`), "");
  lines.push("| Scène | Option | CA | Critère | Seuil | Mesuré (par run) | PASS/FAIL/non mesuré (pire des runs) | JSON |", "|---|---|---|---|---|---|---|---|");
  for (const { group, rows } of s.groups) {
    for (const r of rows) lines.push(`| ${group.scene} | ${group.option} | ${r.ca} | ${r.criterion} | ${r.threshold} | ${r.measured.join(" ; ")} | ${r.verdict}${blockingNote(group.scene, r.ca)} | ${r.files.join(", ")} |`);
  }
  lines.push("", `Option ADR-0008 retenue : ${s.retained ?? "aucune"} | Verdict (§ 7) : ${s.verdict} | ${s.reason}`);
  return lines.join("\n");
}

/** CA-35 (capped runs) and CA-40 inputs (path-b runs): listed apart from the main synthesis. */
export function renderAuxiliary(records: readonly RunRecord[]): string {
  const lines = ["| Run | Type | Mesuré | Verdict | JSON |", "|---|---|---|---|---|"];
  for (const r of records.filter((x) => (x.kind === "capped" || x.kind === "path-b"))) {
    const why = exclusionReasons(r);
    if (why.length > 0) continue;
    if (r.kind === "capped") {
      const row = r.rows[0];
      lines.push(`| ${r.scene}/${r.option}#${r.run} | CA-35 plafonné | ${row?.measured ?? "n/a"} | ${row?.verdict ?? "non mesuré"} | ${runName(r)} |`);
    } else {
      lines.push(`| ${r.scene}/${r.option}#${r.run} | CA-40 path=b logdepth=${r.query["logdepth"] ?? "?"} | GPU méd. ${f(r.metrics.gpuMedianMs)} ms | informatif | ${runName(r)} |`);
    }
  }
  return lines.join("\n");
}

/** Worst frame median of runs (used by CA-40: delta of median GPU time, log depth on vs off). */
export function worstGpuMedian(records: readonly RunRecord[]): number | null {
  return worstOf(records.map((r) => r.metrics.gpuMedianMs), true);
}
