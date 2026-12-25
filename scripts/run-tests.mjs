import { readdirSync } from "node:fs";
import { join } from "node:path";
import { spawnSync } from "node:child_process";

function testsIn(directory) {
  return readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
    const path = join(directory, entry.name);
    return entry.isDirectory() ? testsIn(path) : entry.name.endsWith(".test.mjs") ? [path] : [];
  });
}
const result = spawnSync(process.execPath, ["--test", ...testsIn("src").sort()], { stdio: "inherit" });
if (result.error) throw result.error;
process.exitCode = result.status ?? 1;
