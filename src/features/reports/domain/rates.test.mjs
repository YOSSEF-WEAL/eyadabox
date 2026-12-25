import test from "node:test";
import assert from "node:assert/strict";
import { formatRate, reportRates } from "./rates.ts";
test("zero denominators are em dashes and real zero rates are percentages", () => {
  const rates = reportRates({
    completed: 0,
    no_show: 0,
    cancelled: 0,
    total: 0,
  });
  assert.deepEqual(rates, {
    completion: null,
    noShow: null,
    cancellation: null,
  });
  for (const value of Object.values(rates))
    assert.equal(formatRate(value, "en"), "—");
  assert.equal(formatRate(0, "en"), "0%");
});
test("completion and no-show exclude undecided/cancelled appointments", () => {
  const rates = reportRates({
    completed: 6,
    no_show: 2,
    cancelled: 4,
    total: 20,
  });
  assert.deepEqual(rates, {
    completion: 0.75,
    noShow: 0.25,
    cancellation: 0.2,
  });
});
