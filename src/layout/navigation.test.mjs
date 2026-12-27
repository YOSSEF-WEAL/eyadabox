import test from "node:test";
import assert from "node:assert/strict";
import { navigationForRole } from "./navigation.ts";
test("staff, settings and reports are for administrators and billing is hidden from doctors", () => {
  const admin = navigationForRole("admin").map((item) => item.path);
  for (const path of ["/staff", "/settings", "/reports", "/billing"])
    assert.ok(admin.includes(path));
  for (const role of ["doctor", "receptionist"]) {
    const paths = navigationForRole(role).map((item) => item.path);
    assert.deepEqual(paths, [
      "/",
      "/appointments",
      "/waiting",
      "/patients",
      ...(role === "receptionist" ? ["/billing"] : []),
      "/practitioners",
    ]);
  }
  assert.deepEqual(navigationForRole(undefined), []);
});
