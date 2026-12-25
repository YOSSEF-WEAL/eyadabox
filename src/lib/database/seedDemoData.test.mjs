import test from "node:test";
import assert from "node:assert/strict";
import { shouldSeedDemoData } from "./seedDemoData.ts";

test("demo seeding is opt-in for development only", () => {
  assert.equal(shouldSeedDemoData({ DEV: true, VITE_SEED_DEMO_DATA: "true" }), true);
  assert.equal(shouldSeedDemoData({ DEV: true }), false);
  assert.equal(shouldSeedDemoData({ DEV: false, VITE_SEED_DEMO_DATA: "true" }), false);
  assert.equal(shouldSeedDemoData({ VITE_SEED_DEMO_DATA: "true" }), false);
  assert.equal(shouldSeedDemoData(undefined), false);
  assert.equal(shouldSeedDemoData(null), false);
});
