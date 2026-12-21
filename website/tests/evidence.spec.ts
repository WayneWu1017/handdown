import { test, expect } from '@playwright/test';
import { fieldBenchmarks } from '../src/data/evidence';

// Unit tests for the evidence aggregation behind the home-page summary.
// These run without a browser: fieldBenchmarks is pure TypeScript.

test('unknown delivery does not assume success but keeps known totals', () => {
  const result = fieldBenchmarks([
    { tasks: 4, passed: 3, delivered: 4, assisted: 3, delivered_without_native_pass: 1, evidence: 'classified' },
    { tasks: 2, passed: 2, delivered: null, assisted: null, delivered_without_native_pass: null, evidence: 'unknown' },
  ]);
  // delivered is unknown for one batch: never assume it succeeded
  expect(result.delivered).toBeNull();
  expect(result.contributed).toBeNull();
  // known fields are still summed
  expect(result.passed).toBe(5);
  expect(result.tasks).toBe(6);
  expect(result.batches).toBe(2);
});

test('mixed evidence counts delivered_without_native_pass, not assisted', () => {
  const result = fieldBenchmarks([
    // classified batch with a passed-but-assisted task
    { tasks: 5, passed: 3, delivered: 5, assisted: 4, delivered_without_native_pass: 2, evidence: 'classified' },
    // retrospective batch without a separate assisted count
    { tasks: 3, passed: 2, delivered: 3, assisted: null, delivered_without_native_pass: 1, evidence: 'retrospective' },
  ]);
  expect(result.assisted).toBe(2);
  expect(result.retrospective).toBe(1);
  expect(result.contributed).toBe(3);
});

test('cloud help is counted only over batches that recorded it', () => {
  const result = fieldBenchmarks([
    { tasks: 5, passed: 3, delivered: 5, assisted: 4, delivered_without_native_pass: 2, evidence: 'classified' },
    { tasks: 3, passed: 2, delivered: 3, assisted: null, delivered_without_native_pass: 1, evidence: 'retrospective' },
  ]);
  expect(result.cloudHelp).toEqual({ helped: 4, delivered: 5 });
});

test('cloud help is unknown when no batch recorded it', () => {
  const result = fieldBenchmarks([
    { tasks: 3, passed: 2, delivered: 3, assisted: null, delivered_without_native_pass: 1, evidence: 'retrospective' },
  ]);
  expect(result.cloudHelp).toBeNull();
});
