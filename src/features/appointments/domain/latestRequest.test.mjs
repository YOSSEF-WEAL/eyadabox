import test from "node:test";
import assert from "node:assert/strict";
import { LatestRequest } from "./latestRequest.ts";
const deferred = () => {
  let resolve, reject;
  const promise = new Promise((yes, no) => {
    resolve = yes;
    reject = no;
  });
  return { promise, resolve, reject };
};
test("a slow previous period cannot replace a newer period or clear its loading state", async () => {
  const guard = new LatestRequest(),
    old = deferred(),
    current = deferred(),
    values = [];
  const start = (request) =>
    guard.run(
      () => request.promise,
      (v) => values.push(v),
      () => values.push("error"),
      () => values.push("settled"),
    );
  const first = start(old),
    second = start(current);
  old.resolve("old");
  await first;
  assert.deepEqual(values, []);
  current.resolve("new");
  await second;
  assert.deepEqual(values, ["new", "settled"]);
});
test("stale failures cannot erase a newer successful period", async () => {
  const guard = new LatestRequest(),
    old = deferred(),
    values = [];
  const first = guard.run(
    () => old.promise,
    (v) => values.push(v),
    () => values.push("error"),
    () => values.push("old-settled"),
  );
  await guard.run(
    async () => "new",
    (v) => values.push(v),
    () => values.push("error"),
    () => {},
  );
  old.reject(Error("late"));
  await first;
  assert.deepEqual(values, ["new"]);
});
test("cleanup cancels success, errors and finalizers after unmount", async () => {
  const guard = new LatestRequest(),
    old = deferred(),
    values = [];
  const first = guard.run(
    () => old.promise,
    (v) => values.push(v),
    () => values.push("error"),
    () => values.push("settled"),
  );
  guard.cancel();
  old.resolve("late");
  await first;
  assert.deepEqual(values, []);
});
