import assert from "node:assert/strict";
import test from "node:test";

import { buildMetricChart, metricValue } from "../src/server-metrics.ts";

const samples = [
  { bucket: "2026-12-09T10:00:00Z", avg_tps: 19.5, avg_mspt: 20, avg_memory_used_bytes: 500, avg_memory_max_bytes: 1000, avg_online_players: 2, max_players: 20, sample_count: 20 },
  { bucket: "2026-12-09T10:05:00Z", avg_tps: 18, avg_mspt: 60, avg_memory_used_bytes: 750, avg_memory_max_bytes: 1000, avg_online_players: 3, max_players: 20, sample_count: 20 },
];

test("metric values select TPS and MSPT and calculate RAM percentage", () => {
  assert.equal(metricValue(samples[0], "tps"), 19.5);
  assert.equal(metricValue(samples[1], "mspt"), 60);
  assert.equal(metricValue(samples[1], "memory"), 75);
});

test("metric values reject absent and invalid RAM capacity", () => {
  assert.equal(metricValue({ ...samples[0], avg_tps: null }, "tps"), null);
  assert.equal(metricValue({ ...samples[0], avg_memory_max_bytes: 0 }, "memory"), null);
});

test("TPS chart uses the fixed 0 to 20 scale", () => {
  const chart = buildMetricChart(samples, "tps");
  assert.equal(chart.min, 0);
  assert.equal(chart.max, 20);
  assert.equal(chart.latest, 18);
  assert.match(chart.coordinates, /^0\.0,/);
});

test("MSPT chart expands its scale for high latency", () => {
  const chart = buildMetricChart(samples, "mspt");
  assert.equal(chart.max, 100);
  assert.equal(chart.latest, 60);
});

test("RAM chart stays within 0 to 100 percent", () => {
  const chart = buildMetricChart(samples, "memory");
  assert.equal(chart.max, 100);
  assert.equal(chart.latest, 75);
});

test("empty chart data has no coordinates or latest value", () => {
  const chart = buildMetricChart([], "tps");
  assert.equal(chart.coordinates, "");
  assert.equal(chart.latest, null);
});
