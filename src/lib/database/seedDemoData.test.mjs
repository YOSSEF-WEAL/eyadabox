import test from "node:test";
import assert from "node:assert/strict";
import { ensureInitialClinicSettings, seedDemoClinicRecords, shouldSeedDemoData } from "./seedDemoData.ts";

function fakeDatabase(selectResponses) {
  const calls = { selects: [], executes: [] };
  let index = 0;
  return {
    calls,
    async select(sql, params) {
      calls.selects.push({ sql, params });
      return selectResponses[index++] ?? [];
    },
    async execute(sql, params) {
      calls.executes.push({ sql, params });
    },
  };
}

test("demo seeding is opt-in for development only", () => {
  assert.equal(shouldSeedDemoData({ DEV: true, VITE_SEED_DEMO_DATA: "true" }), true);
  assert.equal(shouldSeedDemoData({ DEV: true }), false);
  assert.equal(shouldSeedDemoData({ DEV: false, VITE_SEED_DEMO_DATA: "true" }), false);
  assert.equal(shouldSeedDemoData({ VITE_SEED_DEMO_DATA: "true" }), false);
  assert.equal(shouldSeedDemoData(undefined), false);
  assert.equal(shouldSeedDemoData(null), false);
});

test("ensureInitialClinicSettings creates the default row only when missing", async () => {
  const missing = fakeDatabase([[{ count: 0 }]]);
  await ensureInitialClinicSettings(missing);
  assert.equal(missing.calls.executes.length, 1);
  const insert = missing.calls.executes[0];
  assert.match(insert.sql, /INSERT INTO clinic_settings/);
  assert.equal(insert.params[0], "default");
  assert.equal(insert.params[1], "");
  assert.equal(insert.params[4], "en");

  const present = fakeDatabase([[{ count: 1 }]]);
  await ensureInitialClinicSettings(present);
  assert.equal(present.calls.executes.length, 0);
});

test("seedDemoClinicRecords does nothing when practitioners already exist", async () => {
  const database = fakeDatabase([[{ count: 2 }]]);
  await seedDemoClinicRecords(database);
  assert.equal(database.calls.executes.length, 0);
});

test("seedDemoClinicRecords inserts sample records inside a transaction", async () => {
  const database = fakeDatabase([[{ count: 0 }]]);
  await seedDemoClinicRecords(database);
  const statements = database.calls.executes.map((call) => call.sql);
  assert.equal(statements[0], "BEGIN");
  assert.equal(statements[statements.length - 1], "COMMIT");
  assert.ok(statements.some((sql) => sql.includes("INSERT INTO practitioners")));
  assert.ok(statements.some((sql) => sql.includes("INSERT INTO working_hours")));
  assert.ok(statements.some((sql) => sql.includes("INSERT INTO patients")));
  assert.ok(statements.some((sql) => sql.includes("INSERT INTO appointments")));
});

test("seedDemoClinicRecords rolls back on failure", async () => {
  const database = fakeDatabase([[{ count: 0 }]]);
  database.execute = async (sql) => {
    database.calls.executes.push({ sql });
    if (sql.startsWith("INSERT INTO patients")) throw new Error("boom");
  };
  await assert.rejects(() => seedDemoClinicRecords(database), /boom/);
  assert.equal(database.calls.executes[database.calls.executes.length - 1].sql, "ROLLBACK");
});
