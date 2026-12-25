import test from "node:test";
import assert from "node:assert/strict";
import { openPrintDialog } from "./printDialog.ts";

for (const mode of ["printed", "cancelled", "failed"]) {
  test(`print payload is cleared and listeners removed when ${mode}`, () => {
    const listeners = new Set();
    let cleared = 0;
    const host = {
      addEventListener(_type, listener) {
        listeners.add(listener);
      },
      removeEventListener(_type, listener) {
        listeners.delete(listener);
      },
      print() {
        assert.equal(cleared, 0);
        if (mode === "printed") for (const callback of listeners) callback();
        if (mode === "failed") throw new Error("Print failure");
      },
    };
    const action = () =>
      openPrintDialog(host, () => {
        cleared++;
      });
    if (mode === "failed") assert.throws(action, /Print failure/);
    else action();
    assert.equal(cleared, 1);
    assert.equal(listeners.size, 0);
  });
}
