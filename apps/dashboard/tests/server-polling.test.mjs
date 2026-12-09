import test from "node:test";
import assert from "node:assert/strict";
import { startPolling } from "../src/server-polling.ts";

function deferred() {
  let resolve;
  let reject;
  const promise = new Promise((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

function harness(fetchSnapshot) {
  let tick;
  let cancelled = false;
  const snapshots = [];
  const errors = [];
  const stop = startPolling({
    fetchSnapshot,
    onSnapshot: (value) => snapshots.push(value),
    onError: (error) => errors.push(error),
    intervalMs: 10_000,
    schedule: (callback, interval) => {
      assert.equal(interval, 10_000);
      tick = callback;
      return "timer";
    },
    cancel: (handle) => {
      assert.equal(handle, "timer");
      cancelled = true;
    },
  });
  return { tick: () => tick(), stop, snapshots, errors, isCancelled: () => cancelled };
}

test("polling fetches immediately and continues on scheduled ticks", async () => {
  let calls = 0;
  const poller = harness(async () => ({ sequence: ++calls }));
  await new Promise((resolve) => setImmediate(resolve));
  assert.deepEqual(poller.snapshots, [{ sequence: 1 }]);
  poller.tick();
  await new Promise((resolve) => setImmediate(resolve));
  assert.deepEqual(poller.snapshots, [{ sequence: 1 }, { sequence: 2 }]);
  poller.stop();
  assert.equal(poller.isCancelled(), true);
});

test("polling prevents overlapping requests", async () => {
  const pending = deferred();
  let calls = 0;
  const poller = harness(() => {
    calls += 1;
    return pending.promise;
  });
  poller.tick();
  poller.tick();
  assert.equal(calls, 1);
  pending.resolve(["online"]);
  await new Promise((resolve) => setImmediate(resolve));
  poller.stop();
});

test("polling reports failures and continues on later ticks", async () => {
  let calls = 0;
  const poller = harness(async () => {
    calls += 1;
    if (calls === 1) throw new Error("temporary failure");
    return ["online"];
  });
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(poller.errors[0].message, "temporary failure");
  poller.tick();
  await new Promise((resolve) => setImmediate(resolve));
  assert.deepEqual(poller.snapshots, [["online"]]);
  poller.stop();
});

test("polling ignores responses that arrive after cleanup", async () => {
  const pending = deferred();
  const poller = harness(() => pending.promise);
  poller.stop();
  pending.resolve(["stale"]);
  await new Promise((resolve) => setImmediate(resolve));
  assert.deepEqual(poller.snapshots, []);
  assert.equal(poller.isCancelled(), true);
});

test("polling rejects invalid intervals", () => {
  assert.throws(() => startPolling({
    fetchSnapshot: async () => null,
    onSnapshot: () => {},
    onError: () => {},
    intervalMs: 0,
    schedule: () => 1,
    cancel: () => {},
  }), RangeError);
});
