// The Rust root tested from TypeScript: `nsh test` runs this file in a
// headless runner it builds with the crate, and `open(".")` starts the root
// (`nsh.json` "root"). It reads this machine, so it only checks what every
// machine has; tests/ui.rs drives the app on a fake machine in detail.
import { expect, open, test } from "nsh/test";

test("shows this machine's CPU and memory", async () => {
  const app = await open(".");
  await app.waitFor("CPU");
  expect(app.texts()).toContain("RAM");
  await app.press("Tiến trình");
  await app.waitFor("process-search");
});
