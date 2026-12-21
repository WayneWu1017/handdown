interface FieldBatch {
  tasks: number;
  passed: number | null;
  delivered: number | null;
  delivered_without_native_pass: number | null;
  evidence: string;
}

// A native success may itself require cloud help. Count the intersection
// recorded in the reports, keeping the two levels of evidence separate.
export function fieldBenchmarks(batches: FieldBatch[]) {
  function sum(key: 'passed' | 'delivered' | 'delivered_without_native_pass', evidence?: string) {
    let total = 0;
    for (const batch of batches) {
      const value = batch[key];
      if (value == null) return null;
      if (!evidence || batch.evidence === evidence) total += value;
    }
    return total;
  }
  const known = batches.every(b => b.evidence === 'classified' || b.evidence === 'retrospective');
  const assisted = known ? sum('delivered_without_native_pass', 'classified') : null;
  const retrospective = known ? sum('delivered_without_native_pass', 'retrospective') : null;
  return {
    batches: batches.length,
    tasks: batches.reduce((n, b) => n + b.tasks, 0),
    passed: sum('passed'),
    delivered: sum('delivered'),
    assisted,
    retrospective,
    contributed: assisted == null || retrospective == null ? null : assisted + retrospective,
  };
}
