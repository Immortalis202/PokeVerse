// Start Vite on 127.0.0.1:1421, then run with Playwright available as
// `playwright` or the module path in PLAYWRIGHT_MODULE. Uses synthetic data only.
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || "playwright");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const root = path.resolve(__dirname, "..");
const source = path.join(root, "apps/desktop/src/.notes-regression.tsx");
const html = path.join(root, "apps/desktop/.notes-regression.html");
(async () => {
  assert(
    !fs.existsSync(source) && !fs.existsSync(html),
    "Temporary harness already exists",
  );
  fs.copyFileSync(path.join(__dirname, "fixtures/notesDrafts.tsx"), source);
  fs.writeFileSync(
    html,
    '<div id="root"></div><script type="module" src="/src/.notes-regression.tsx"></script>',
  );
  let browser;
  try {
    browser = await chromium.launch({ channel: "msedge", headless: true });
    const preview = await browser.newPage({
      viewport: { width: 960, height: 650 },
    });
    await preview.goto("http://127.0.0.1:1421/");
    await preview.getByRole("tab", { name: "Notes", exact: true }).click();
    await preview
      .getByRole("button", { name: "Edit sheet", exact: true })
      .click();
    await preview
      .getByLabel("Character notes", { exact: true })
      .fill("App navigation journal");
    await preview
      .getByRole("button", { name: "Compendium", exact: true })
      .click();
    await preview.getByRole("button", { name: "Library", exact: true }).click();
    await preview.getByRole("tab", { name: "Notes", exact: true }).click();
    assert.equal(
      await preview.getByLabel("Character notes", { exact: true }).inputValue(),
      "App navigation journal",
    );
    await preview.getByRole("button", { name: "Cancel", exact: true }).click();
    await preview
      .getByRole("button", { name: "Edit sheet", exact: true })
      .click();
    assert.notEqual(
      await preview.getByLabel("Character notes", { exact: true }).inputValue(),
      "App navigation journal",
    );
    await preview.getByRole("button", { name: "Cancel", exact: true }).click();
    const context = await browser.newContext({
      viewport: { width: 960, height: 650 },
    });
    await context.addInitScript(() => {
      window.isTauri = true;
    });
    const page = await context.newPage();
    await page.goto("http://127.0.0.1:1421/.notes-regression.html");
    const click = (name) =>
      page.getByRole("button", { name, exact: true }).click();
    const journal = () => page.getByLabel("Character notes", { exact: true });
    const choose = (name, value) =>
      page.getByLabel(name, { exact: true }).selectOption(value);
    const unloadBlocked = () =>
      page.evaluate(() => {
        const event = new Event("beforeunload", { cancelable: true });
        window.dispatchEvent(event);
        return event.defaultPrevented;
      });
    await click("Edit sheet");
    await journal().fill("Campaign A / one draft");
    assert.equal(await unloadBlocked(), true);
    await choose("Trainer", "two");
    assert.equal(
      await page
        .getByRole("button", { name: "Edit sheet", exact: true })
        .count(),
      1,
    );
    await click("Edit sheet");
    await journal().fill("Campaign A / two draft");
    await choose("Campaign", "B");
    assert.equal(
      await page
        .getByRole("button", { name: "Edit sheet", exact: true })
        .count(),
      1,
    );
    await click("Edit sheet");
    await journal().fill("Campaign B / two draft");
    await choose("Campaign", "A");
    assert.equal(await journal().inputValue(), "Campaign A / two draft");
    await choose("Trainer", "one");
    assert.equal(await journal().inputValue(), "Campaign A / one draft");
    await click("Navigate");
    await click("Navigate");
    assert.equal(await journal().inputValue(), "Campaign A / one draft");
    await click("Remote edit");
    assert.equal(
      await page
        .getByRole("button", { name: "Save changes", exact: true })
        .isDisabled(),
      true,
    );
    assert.equal(await journal().inputValue(), "Campaign A / one draft");
    await click("Cancel");
    await click("Edit sheet");
    assert.equal(await journal().inputValue(), "New remote value");
    await choose("Response", "rejected");
    await journal().fill("Retained rejected draft");
    await click("Save changes");
    await page
      .getByRole("alert")
      .filter({ hasText: "JavaScript rejection preserved" })
      .waitFor();
    await click("Navigate");
    await click("Navigate");
    assert.equal(await journal().inputValue(), "Retained rejected draft");
    await choose("Response", "delay");
    await click("Save changes");
    await click("Navigate");
    await click("Navigate");
    assert.equal(
      await page
        .getByRole("button", { name: "Saving…", exact: true })
        .isDisabled(),
      true,
    );
    await choose("Trainer", "two");
    assert.equal(await journal().inputValue(), "Campaign A / two draft");
    await page.waitForTimeout(1600);
    assert.equal(await journal().inputValue(), "Campaign A / two draft");
    await choose("Trainer", "one");
    await page
      .getByRole("button", { name: "Edit sheet", exact: true })
      .waitFor();
    assert(
      (await page.locator(".trainer-notes").innerText()).includes(
        "Retained rejected draft",
      ),
    );
    await click("Change viewer");
    await choose("Trainer", "two");
    await page
      .getByRole("button", { name: "Edit sheet", exact: true })
      .waitFor();
    assert(
      !(await page.locator(".trainer-notes").innerText()).includes(
        "Campaign A / two draft",
      ),
    );
    assert.equal(await unloadBlocked(), false);
    assert.equal(await page.locator("output").innerText(), "2 requests");
    console.log(
      "PASS: App navigation, cancel, campaign/trainer/viewer isolation, stale/rejected saves, pending completion and unload guard",
    );
  } finally {
    if (browser) await browser.close();
    fs.rmSync(source, { force: true });
    fs.rmSync(html, { force: true });
  }
})().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
