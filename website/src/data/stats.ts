import fieldTests from '../../../docs/benchmarks/data/field-tests.json';
import abExperiments from '../../../docs/benchmarks/data/ab-experiments.json';
import { fieldBenchmarks as summarize } from './evidence';

export const experimentCount = abExperiments.experiments.length;
export const fieldBenchmarks = () => summarize(fieldTests.batches);

export type ExperimentId = 'initial' | 'rerun' | 'paired' | 'pilot';

export function cloudExperiments() {
  return abExperiments.experiments.map((e) => ({
    id: e.id,
    source: e.source,
    savingsPct: e.savings_pct ?? null,
    /** How many times as long delegation took as cloud only, 1 decimal. */
    timeRatio: Math.round((e.delegated_seconds / e.cloud_seconds) * 10) / 10,
    /** Individual runs, used for derived per-task guide metrics. */
    runs: e.runs,
  }));
}

export interface PairedRow {
  task: string;
  /** Both delegation attempts summed. */
  delegatedTokens: number;
  /** Both cloud-only attempts summed. */
  cloudTokens: number;
  /** Delegated minus cloud-only tokens. Negative favors delegation. */
  deltaTokens: number;
  /** Percentage change of delegation versus cloud-only, 1 decimal precision. */
  changePct: number;
  delegatedSeconds: number;
  cloudSeconds: number;
  /** Delegated minus cloud-only seconds; positive means delegation was slower. */
  deltaSeconds: number;
}

export interface PairedStudy {
  id: string;
  source: string;
  version: string;
  rows: PairedRow[];
  delegatedTokens: number;
  cloudTokens: number;
  /** 1 − delegated / cloud only, in percent. */
  totalChangePct: number;
  delegatedSeconds: number;
  cloudSeconds: number;
  totalDeltaSeconds: number;
}

/**
 * The paired December experiment: arm A is delegation, arm B cloud-only.
 * Both attempts per task and arm are summed by task id, rows sorted by id.
 */
export function pairedStudy(): PairedStudy {
  const exp = abExperiments.experiments.find((e) => e.id === 'paired');
  if (!exp) throw new Error('ab-experiments.json is missing the paired experiment');
  const totals = new Map<string, { a: number; b: number; aSec: number; bSec: number }>();
  for (const run of exp.runs) {
    const t = totals.get(run.task) ?? { a: 0, b: 0, aSec: 0, bSec: 0 };
    if (run.arm === 'A') {
      t.a += run.weighted_tokens;
      t.aSec += run.seconds;
    } else if (run.arm === 'B') {
      t.b += run.weighted_tokens;
      t.bSec += run.seconds;
    }
    totals.set(run.task, t);
  }
  const rows: PairedRow[] = [...totals.entries()]
    .map(([task, t]) => ({
      task,
      delegatedTokens: t.a,
      cloudTokens: t.b,
      deltaTokens: t.a - t.b,
      changePct: Math.round(((t.a - t.b) / t.b) * 1000) / 10,
      delegatedSeconds: t.aSec,
      cloudSeconds: t.bSec,
      deltaSeconds: t.aSec - t.bSec,
    }))
    .sort((x, y) => x.task.localeCompare(y.task, 'en', { numeric: true }));
  const delegatedTokens = rows.reduce((sum, r) => sum + r.delegatedTokens, 0);
  const cloudTokens = rows.reduce((sum, r) => sum + r.cloudTokens, 0);
  const delegatedSeconds = rows.reduce((sum, r) => sum + r.delegatedSeconds, 0);
  const cloudSeconds = rows.reduce((sum, r) => sum + r.cloudSeconds, 0);
  return {
    id: exp.id,
    source: exp.source,
    version: exp.version,
    rows,
    delegatedTokens,
    cloudTokens,
    totalChangePct: Math.round((1 - delegatedTokens / cloudTokens) * 1000) / 10,
    delegatedSeconds,
    cloudSeconds,
    totalDeltaSeconds: delegatedSeconds - cloudSeconds,
  };
}

/** Row id of the largest saving in the study, e.g. "T8". */
function topSavingRow(study: PairedStudy): PairedRow {
  return study.rows.reduce((best, r) => (r.deltaTokens < best.deltaTokens ? r : best));
}

/** Share of the total savings that the largest single task accounts for. */
export function topTaskSavingsShare(study: PairedStudy): number | null {
  const totalDelta = study.cloudTokens - study.delegatedTokens;
  const topDelta = -topSavingRow(study).deltaTokens;
  if (totalDelta <= 0 || topDelta <= 0) return null;
  return Math.round((topDelta / totalDelta) * 1000) / 10;
}

/** Total savings when the largest-saving task is excluded from the totals. */
export function totalChangePctExcludingTop(study: PairedStudy): number | null {
  const top = topSavingRow(study);
  let cloud = 0;
  let delegated = 0;
  for (const r of study.rows) {
    if (r.task === top.task) continue;
    cloud += r.cloudTokens;
    delegated += r.delegatedTokens;
  }
  if (cloud <= 0) return null;
  return Math.round((1 - delegated / cloud) * 1000) / 10;
}
