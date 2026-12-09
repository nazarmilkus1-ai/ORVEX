import assert from "node:assert/strict";
import test from "node:test";

import { classifyMspt, classifyTps, memoryUsagePercent } from "../src/server-monitoring.ts";

test("TPS health uses the 20 TPS target and warning thresholds", () => {
  assert.equal(classifyTps(20), "healthy");
  assert.equal(classifyTps(18), "healthy");
  assert.equal(classifyTps(17.9), "warning");
  assert.equal(classifyTps(15), "warning");
  assert.equal(classifyTps(14.9), "critical");
});

test("MSPT health marks 50 ms as the healthy tick budget", () => {
  assert.equal(classifyMspt(0), "healthy");
  assert.equal(classifyMspt(50), "healthy");
  assert.equal(classifyMspt(50.1), "warning");
  assert.equal(classifyMspt(75), "warning");
  assert.equal(classifyMspt(75.1), "critical");
});

test("missing and invalid metrics remain unknown", () => {
  assert.equal(classifyTps(null), "unknown");
  assert.equal(classifyTps(Number.NaN), "unknown");
  assert.equal(classifyMspt(-1), "unknown");
  assert.equal(classifyMspt(Number.POSITIVE_INFINITY), "unknown");
});

test("JVM memory usage is bounded and rounded", () => {
  assert.equal(memoryUsagePercent(1, 3), 33);
  assert.equal(memoryUsagePercent(75, 100), 75);
  assert.equal(memoryUsagePercent(120, 100), 100);
});

test("JVM memory percentage rejects missing or invalid capacity", () => {
  assert.equal(memoryUsagePercent(null, 100), null);
  assert.equal(memoryUsagePercent(10, null), null);
  assert.equal(memoryUsagePercent(10, 0), null);
  assert.equal(memoryUsagePercent(-1, 100), null);
  assert.equal(memoryUsagePercent(Number.NaN, 100), null);
});
