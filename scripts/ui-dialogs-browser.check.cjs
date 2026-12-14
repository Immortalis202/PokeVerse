// Run Vite at 127.0.0.1:1421. PLAYWRIGHT_MODULE may point to an existing runtime.
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || "playwright");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const root = path.resolve(__dirname, "..");
const source = path.join(root, "apps/desktop/src/.dialogs-regression.tsx"),
  html = path.join(root, "apps/desktop/.dialogs-regression.html");
(async () => {
  assert(!fs.existsSync(source) && !fs.existsSync(html));
  fs.copyFileSync(path.join(__dirname, "fixtures/dialogs.tsx"), source);
  fs.writeFileSync(
    html,
    '<div id="root"></div><script type="module" src="/src/.dialogs-regression.tsx"></script>',
  );
  let b;
  try {
    b = await chromium.launch({ channel: "msedge", headless: true });
    const preview = await b.newPage({ viewport: { width: 960, height: 650 } });
    await preview.goto("http://127.0.0.1:1421/");
    await preview
      .getByRole("button", { name: "Edit profile", exact: true })
      .click();
    await preview
      .getByRole("dialog", { name: "Character workflow", exact: true })
      .waitFor();
    assert.equal(await preview.locator(":focus").innerText(), "Close");
    await preview.keyboard.press("Escape");
    await preview.getByRole("dialog").waitFor({ state: "hidden" });
    assert.equal(await preview.locator(":focus").innerText(), "Edit profile");
    const c = await b.newContext({ viewport: { width: 960, height: 650 } });
    await c.addInitScript(() => {
      window.isTauri = true;
    });
    const p = await c.newPage();
    p.setDefaultTimeout(7000);
    const click = (n) =>
      p.getByRole("button", { name: n, exact: true }).click();
    const command = (n) => p.evaluate((n) => window.dialogFixture[n](), n);
    const counts = async () =>
      JSON.parse(await p.getByTestId("counts").innerText());
    const open = () => click("Manage held items");
    const give = () => click("Give Potion");
    async function fresh() {
      await p.goto("http://127.0.0.1:1421/.dialogs-regression.html");
      await p
        .getByRole("button", { name: "Open editor", exact: true })
        .waitFor();
    }
    await fresh();
    await open();
    await give();
    await p
      .getByRole("status")
      .filter({ hasText: "Updating held items" })
      .waitFor();
    await p.keyboard.press("Escape");
    await p.getByRole("dialog").waitFor({ state: "hidden" });
    assert.equal(
      await p.locator(":focus").getAttribute("aria-label"),
      "Manage held items",
    );
    await open();
    assert.equal(
      await p
        .getByRole("button", { name: "Give Potion", exact: true })
        .isDisabled(),
      true,
    );
    await click("Close bag");
    await click("Navigate held");
    await click("Navigate held");
    await open();
    assert.equal(
      await p
        .getByRole("button", { name: "Give Potion", exact: true })
        .isDisabled(),
      true,
    );
    assert.equal((await counts()).calls, 1);
    await click("Close bag");
    await command("resolve");
    await p
      .getByRole("status")
      .filter({ hasText: "waiting for confirmation" })
      .waitFor({ state: "hidden" });
    assert.equal((await counts()).settled, 1);
    await fresh();
    await open();
    await command("disconnect");
    assert.equal(
      await p
        .getByRole("button", { name: "Give Potion", exact: true })
        .isDisabled(),
      true,
    );
    await click("Close bag");
    await open();
    await p.keyboard.press("Escape");
    await p.getByRole("dialog").waitFor({ state: "hidden" });
    assert.equal((await counts()).calls, 0);
    await fresh();
    await open();
    await give();
    await command("timeout");
    await p
      .getByRole("alert")
      .filter({ hasText: "Disconnected before acknowledgement" })
      .waitFor();
    await click("Close bag");
    await click("Navigate held");
    await click("Navigate held");
    await open();
    assert.equal(
      await p
        .getByRole("button", { name: "Give Potion", exact: true })
        .isDisabled(),
      true,
    );
    await p.keyboard.press("Escape");
    await click("Retry original action");
    let result = await counts();
    assert.equal(result.calls, 1);
    assert.equal(result.settled, 1);
    assert.equal(result.ids.length, 2);
    assert.equal(result.ids[0], result.ids[1]);
    await fresh();
    await open();
    await give();
    await command("reject");
    await p
      .getByRole("alert")
      .filter({ hasText: "Rejected transfer" })
      .waitFor();
    assert.equal(
      await p
        .getByRole("button", { name: "Give Potion", exact: true })
        .isEnabled(),
      true,
    );
    await p.keyboard.press("Escape");
    for (const [w, h] of [
      [960, 650],
      [1280, 850],
      [1920, 1080],
    ]) {
      await p.setViewportSize({ width: w, height: h });
      for (const launcher of ["Open editor", "Open read-only editor"]) {
        await click(launcher);
        const dialog = p.getByRole("dialog", {
          name: "Character workflow",
          exact: true,
        });
        await dialog.waitFor();
        assert.equal(await p.locator(":focus").innerText(), "Close");
        assert.equal(await dialog.evaluate((el) => el.matches(":modal")), true);
        await p.keyboard.press("Shift+Tab");
        assert.equal(
          await dialog.evaluate((el) => el.contains(document.activeElement)),
          true,
        );
        await p.keyboard.press("Tab");
        assert.equal(
          await dialog.evaluate((el) => el.contains(document.activeElement)),
          true,
        );
        assert.equal(
          await p
            .getByRole("button", { name: "Open editor", exact: true })
            .evaluate((el) => {
              el.focus();
              return document.activeElement === el;
            }),
          false,
        );
        const box = await dialog.locator(".modal").boundingBox();
        assert(
          box.x >= 0 &&
            box.y >= 0 &&
            box.x + box.width <= w + 1 &&
            box.y + box.height <= h + 1,
        );
        await p.keyboard.press("Escape");
        await dialog.waitFor({ state: "hidden" });
        assert.equal(await p.locator(":focus").innerText(), launcher);
      }
    }
    await fresh();
    await click("Open editor");
    await click("Apply progression");
    await p
      .getByRole("status")
      .filter({ hasText: "Waiting for server confirmation" })
      .waitFor();
    await p.keyboard.press("Escape");
    await p.getByRole("dialog").waitFor({ state: "hidden" });
    await click("Open editor");
    assert.equal(
      await p
        .getByRole("button", { name: "Apply progression", exact: true })
        .isDisabled(),
      true,
    );
    await command("resolve");
    await p
      .getByRole("button", { name: "Apply progression", exact: true })
      .waitFor();
    assert.equal(await p.getByRole("dialog").count(), 1);
    await p.keyboard.press("Escape");
    await click("Open editor");
    await click("Apply progression");
    await command("reject");
    await p
      .getByRole("dialog")
      .getByRole("alert")
      .filter({ hasText: "Rejected sheet" })
      .waitFor();
    assert.equal(await p.getByRole("dialog").count(), 1);
    await p.keyboard.press("Escape");
    assert.equal(await p.locator(":focus").innerText(), "Open editor");
    await fresh();
    await open();
    await give();
    await click("Close bag");
    await command("reject");
    await p
      .getByRole("alert")
      .filter({ hasText: "Rejected transfer" })
      .waitFor();
    await open();
    await p
      .getByRole("dialog")
      .getByRole("alert")
      .filter({ hasText: "Rejected transfer" })
      .waitFor();
    await p.keyboard.press("Escape");
    await fresh();
    await click("Open editor");
    await click("Apply progression");
    await p.keyboard.press("Escape");
    await command("reject");
    await p.getByRole("alert").filter({ hasText: "Rejected sheet" }).waitFor();
    console.log(
      "PASS: held pending dismissal/reopen/remount/offline/rejection and retained retry ID; SheetEditor focus, modal background, Escape/return, three viewports and late completion",
    );
  } finally {
    if (b) await b.close();
    fs.rmSync(source, { force: true });
    fs.rmSync(html, { force: true });
  }
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
