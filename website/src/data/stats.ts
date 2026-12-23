import fieldTests from '../../../docs/benchmarks/data/field-tests.json';
import abExperiments from '../../../docs/benchmarks/data/ab-experiments.json';
import threeWayExperiments from '../../../docs/benchmarks/data/three-way-experiments.json';
import modelComparisons from '../../../docs/benchmarks/data/model-comparisons.json';
import { fieldBenchmarks as summarize } from './evidence';

export const experimentCount =
  abExperiments.experiments.length + threeWayExperiments.experiments.length;
export const fieldBenchmarks = () => summarize(fieldTests.batches);

type AbExperiment = (typeof abExperiments.experiments)[number];
type MultiExperiment = (typeof threeWayExperiments.experiments)[number];
type LocalizedText = { en: string; 'zh-tw': string };

export interface CloudArm {
  arm: string;
  model: string;
  savingsPct: number;
  timeRatio: number;
}

interface CloudExperimentBase {
  id: string;
  source: string;
  date: string;
  version: string;
  title: LocalizedText;
  summary: LocalizedText;
  arms: CloudArm[];
}

export type CloudExperiment =
  | (CloudExperimentBase & {
      kind: 'pair';
      savingsPct: number | null;
      /** How many times as long delegation took as cloud only, 1 decimal. */
      timeRatio: number;
      /** Individual runs, used for derived per-task guide metrics. */
      runs: AbExperiment['runs'];
    })
  | (CloudExperimentBase & {
      kind: 'multi';
      /** Legacy aggregate fields; per-model values are in `arms`. */
      savingsPct: number;
      timeRatio: number;
      runs: MultiExperiment['runs'];
      /** Set on a later model run that reuses that experiment's cloud-only runs. */
      baselineId?: string;
    });

const timeRatio = (delegatedSeconds: number, cloudSeconds: number) =>
  Math.round((delegatedSeconds / cloudSeconds) * 10) / 10;

export function cloudExperiments(): CloudExperiment[] {
  const pairs: CloudExperiment[] = abExperiments.experiments.map((e) => ({
    id: e.id,
    source: e.source,
    kind: 'pair',
    date: e.date,
    version: e.version,
    title: e.title,
    summary: e.summary,
    savingsPct: e.savings_pct ?? null,
    timeRatio: timeRatio(e.delegated_seconds, e.cloud_seconds),
    runs: e.runs,
    arms: [],
  }));
  const multi: CloudExperiment[] = threeWayExperiments.experiments.map((e) => ({
    id: e.id,
    source: e.source,
    kind: 'multi',
    date: e.date,
    version: e.version,
    title: e.title,
    summary: e.summary,
    // Retain the old scalar shape for consumers that do not discriminate by kind.
    // Multi-arm rendering always uses `arms`, never these first-arm fallbacks.
    savingsPct: e.delegated[0].savings_pct,
    timeRatio: timeRatio(e.delegated[0].delegated_seconds, e.cloud_seconds),
    runs: e.runs,
    baselineId: 'baseline_id' in e ? String(e.baseline_id) : undefined,
    arms: e.delegated.map((d) => ({
      arm: d.arm,
      model: d.model,
      savingsPct: d.savings_pct,
      timeRatio: timeRatio(d.delegated_seconds, e.cloud_seconds),
    })),
  }));
  return [...pairs, ...multi].sort(
    (a, b) => b.date.localeCompare(a.date) || b.source.localeCompare(a.source),
  );
}

export interface CloudExperimentSummary {
  id: string;
  source: string;
  date: string;
  version: string;
  title: LocalizedText;
  cloudTokens: number;
  cloudSeconds: number;
  arms: {
    name: string;
    savingsPct: number;
    timeRatio: number;
    delegatedTokens: number;
    delegatedSeconds: number;
  }[];
}

/** Published aggregate totals for the guide's experiment summary table. */
export function cloudExperimentSummaries(): CloudExperimentSummary[] {
  return ([
    ...abExperiments.experiments.map((experiment) => ({
      id: experiment.id,
      source: experiment.source,
      date: experiment.date,
      version: experiment.version,
      title: experiment.title,
      cloudTokens: experiment.cloud_tokens,
      cloudSeconds: experiment.cloud_seconds,
      arms: [{
        name: 'Delegated',
        savingsPct: experiment.savings_pct ?? 0,
        timeRatio: timeRatio(experiment.delegated_seconds, experiment.cloud_seconds),
        delegatedTokens: experiment.delegated_tokens,
        delegatedSeconds: experiment.delegated_seconds,
      }],
    })),
    ...threeWayExperiments.experiments.flatMap((experiment) =>
      experiment.delegated.map((arm) => ({
        id: experiment.id,
        source: experiment.source,
        date: experiment.date,
        version: experiment.version,
        title: experiment.title,
        cloudTokens: experiment.cloud_tokens,
        cloudSeconds: experiment.cloud_seconds,
        arms: [{
          name: modelLabel(arm.model),
          savingsPct: arm.savings_pct,
          timeRatio: timeRatio(arm.delegated_seconds, experiment.cloud_seconds),
          delegatedTokens: arm.delegated_tokens,
          delegatedSeconds: arm.delegated_seconds,
        }],
      })),
    ),
  ]).sort((a, b) => b.date.localeCompare(a.date) || b.source.localeCompare(a.source));
}

export interface TaskSizeArmResult {
  /** Aggregate saving across the tasks in this size group. */
  savingsPct: number;
  /** Median of the unrounded per-task savings. */
  medianPct: number;
}

export interface TaskSizeBreakdown {
  smallMedium: Record<string, TaskSizeArmResult>;
  large: Record<string, TaskSizeArmResult>;
}

/** Split the Dec 23 three-arm run data into the report's T and W task groups. */
export function taskSizeBreakdown(experimentId: string): TaskSizeBreakdown {
  const experiment = threeWayExperiments.experiments.find((item) => item.id === experimentId);
  if (!experiment) throw new Error(`three-way-experiments.json is missing ${experimentId}`);
  const result: TaskSizeBreakdown = { smallMedium: {}, large: {} };
  for (const delegated of experiment.delegated) {
    for (const [group, prefix] of [['smallMedium', 'T'], ['large', 'W']] as const) {
      const changes: number[] = [];
      let delegatedTokens = 0;
      let cloudTokens = 0;
      const taskIds = [...new Set(experiment.runs.map((run) => run.task))].filter((task) =>
        task.startsWith(prefix),
      );
      for (const task of taskIds) {
        const runs = experiment.runs.filter((run) => run.task === task);
        const local = runs
          .filter((run) => run.arm === delegated.arm)
          .reduce((sum, run) => sum + run.weighted_tokens, 0);
        const cloud = runs
          .filter((run) => run.arm === 'B')
          .reduce((sum, run) => sum + run.weighted_tokens, 0);
        delegatedTokens += local;
        cloudTokens += cloud;
        if (cloud > 0) changes.push(1 - local / cloud);
      }
      changes.sort((a, b) => a - b);
      const middle = Math.floor(changes.length / 2);
      const median = changes.length % 2 === 0
        ? (changes[middle - 1] + changes[middle]) / 2
        : changes[middle];
      result[group][delegated.arm] = {
        savingsPct: Math.round((1 - delegatedTokens / cloudTokens) * 1000) / 10,
        medianPct: Math.round(median * 1000) / 10,
      };
    }
  }
  return result;
}

/** The eight controlled local-model configurations, newest study first. */
export const modelComparisonSuite = () =>
  [...modelComparisons.results].sort((a, b) => b.source.localeCompare(a.source));

export interface LatestExperimentArm {
  arm: string;
  label: string;
  delegatedTokens: number;
  changePct: number | null;
  delegatedSeconds: number;
}

export interface LatestExperimentTask {
  task: string;
  cloudTokens: number;
  cloudSeconds: number;
  arms: LatestExperimentArm[];
}

export interface LatestExperimentBreakdown {
  id: string;
  source: string;
  date: string;
  version: string;
  title: LocalizedText;
  kind: CloudExperiment['kind'];
  cloudTokens: number;
  cloudSeconds: number;
  arms: LatestExperimentArm[];
  tasks: LatestExperimentTask[];
}

function modelLabel(model: string): string {
  if (model.includes('muse')) return 'Muse';
  if (model.includes('qwen4')) return 'Qwen4';
  if (model.includes('mistral')) return 'Mistral 5 Nano';
  if (model.includes('flash-next') || model.includes('qwen3.8-fn')) return 'Flash-Next';
  return model;
}

/**
 * Aggregate the newest cloud experiment by task and arm. Sum repeated attempts,
 * rather than averaging them, so the table totals reconcile with the run data.
 */
export function latestExperimentBreakdown(): LatestExperimentBreakdown {
  const all = cloudExperiments();
  // A follow-up only adds columns to the experiment whose cloud-only runs it reuses.
  const experiment = all.find((item) => !(item.kind === 'multi' && item.baselineId));
  if (!experiment) throw new Error('No cloud experiment is available');
  const followUps = all.flatMap((item) =>
    item.kind === 'multi' && item.baselineId === experiment.id ? [item] : [],
  );
  const runs = [experiment, ...followUps].flatMap((item) => item.runs);
  const multiArms = [experiment, ...followUps].flatMap((item) => (item.kind === 'multi' ? item.arms : []));

  const armInfo = new Map<string, { label: string }>();
  for (const arm of multiArms) armInfo.set(arm.arm, { label: modelLabel(arm.model) });
  for (const run of runs) {
    if (run.arm !== 'B' && !armInfo.has(run.arm)) {
      armInfo.set(run.arm, { label: experiment.kind === 'pair' ? 'Delegated' : run.arm });
    }
  }

  const tasks = new Map<string, {
    cloudTokens: number;
    cloudSeconds: number;
    arms: Map<string, { delegatedTokens: number; delegatedSeconds: number }>;
  }>();
  for (const run of runs) {
    const task = tasks.get(run.task) ?? {
      cloudTokens: 0,
      cloudSeconds: 0,
      arms: new Map(),
    };
    if (run.arm === 'B') {
      task.cloudTokens += run.weighted_tokens;
      task.cloudSeconds += run.seconds;
    } else {
      const arm = task.arms.get(run.arm) ?? { delegatedTokens: 0, delegatedSeconds: 0 };
      arm.delegatedTokens += run.weighted_tokens;
      arm.delegatedSeconds += run.seconds;
      task.arms.set(run.arm, arm);
      if (!armInfo.has(run.arm)) armInfo.set(run.arm, { label: run.arm });
    }
    tasks.set(run.task, task);
  }

  const makeArm = (arm: string, delegatedTokens: number, delegatedSeconds: number, cloudTokens: number) => ({
    arm,
    label: armInfo.get(arm)?.label ?? arm,
    delegatedTokens,
    changePct: cloudTokens > 0 ? Math.round(((delegatedTokens - cloudTokens) / cloudTokens) * 1000) / 10 : null,
    delegatedSeconds,
  });
  const taskRows = [...tasks.entries()]
    .map(([task, totals]) => ({
      task,
      cloudTokens: totals.cloudTokens,
      cloudSeconds: totals.cloudSeconds,
      arms: [...totals.arms.entries()].map(([arm, totalsForArm]) =>
        makeArm(arm, totalsForArm.delegatedTokens, totalsForArm.delegatedSeconds, totals.cloudTokens),
      ),
    }))
    .sort((a, b) => a.task.localeCompare(b.task, 'en', { numeric: true }));

  const cloudTokens = taskRows.reduce((sum, row) => sum + row.cloudTokens, 0);
  const cloudSeconds = taskRows.reduce((sum, row) => sum + row.cloudSeconds, 0);
  const armIds = [...new Set(taskRows.flatMap((row) => row.arms.map((arm) => arm.arm)))];
  const reportArmOrder = experiment.kind === 'multi'
    ? multiArms.map((arm) => arm.arm)
    : ['A'];
  armIds.sort((a, b) => {
    const aIndex = reportArmOrder.indexOf(a);
    const bIndex = reportArmOrder.indexOf(b);
    if (aIndex !== bIndex) {
      if (aIndex === -1) return 1;
      if (bIndex === -1) return -1;
      return aIndex - bIndex;
    }
    return a.localeCompare(b);
  });
  const arms = armIds.map((arm) => {
    const delegatedTokens = taskRows.reduce(
      (sum, row) => sum + (row.arms.find((item) => item.arm === arm)?.delegatedTokens ?? 0),
      0,
    );
    const delegatedSeconds = taskRows.reduce(
      (sum, row) => sum + (row.arms.find((item) => item.arm === arm)?.delegatedSeconds ?? 0),
      0,
    );
    const armCloudTokens = taskRows.reduce(
      (sum, row) => sum + (row.arms.some((item) => item.arm === arm) ? row.cloudTokens : 0),
      0,
    );
    return makeArm(arm, delegatedTokens, delegatedSeconds, armCloudTokens);
  });

  return {
    id: experiment.id,
    source: experiment.source,
    date: experiment.date,
    version: experiment.version,
    title: experiment.title,
    kind: experiment.kind,
    cloudTokens,
    cloudSeconds,
    arms,
    tasks: taskRows,
  };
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
