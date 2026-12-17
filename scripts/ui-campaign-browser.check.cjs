// Start Vite on 127.0.0.1:1421, then run with PLAYWRIGHT_MODULE set if needed.
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || "playwright");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const root = path.resolve(__dirname, "..");
const source = path.join(root, "apps/desktop/src/.campaign-regression.tsx");
const html = path.join(root, "apps/desktop/.campaign-regression.html");
const output = path.join(root, "target/gm-review");
(async () => {
  assert(
    !fs.existsSync(source) && !fs.existsSync(html),
    "Temporary harness already exists",
  );
  fs.copyFileSync(path.join(__dirname, "fixtures/campaignBrowser.tsx"), source);
  fs.writeFileSync(
    html,
    '<div id="root"></div><script type="module" src="/src/.campaign-regression.tsx"></script>',
  );
  let browser;
  try {
    fs.mkdirSync(output, { recursive: true });
    browser = await chromium.launch({ headless: true });
    for (const [width, height] of [
      [960, 650],
      [1280, 850],
      [1920, 1080],
    ]) {
      const page = await browser.newPage({ viewport: { width, height } });
      page.setDefaultTimeout(4000);
      const errors = [];
      page.on("pageerror", (error) => errors.push(error.message));
      await page.goto("http://127.0.0.1:1421/.campaign-regression.html");
      const capture = async (name) => {
        await page.waitForTimeout(300);
        assert.deepEqual(errors, [], `Page errors on ${name}`);
        const overflow = await page.evaluate(() => ({
          scroll: document.documentElement.scrollWidth,
          client: document.documentElement.clientWidth,
          mainScroll: document.querySelector("main").scrollWidth,
          mainClient: document.querySelector("main").clientWidth,
        }));
        assert(
          overflow.scroll <= overflow.client &&
            overflow.mainScroll <= overflow.mainClient,
          `${name} ${width}x${height}: horizontal overflow ${JSON.stringify(overflow)}`,
        );
        await page.screenshot({
          path: path.join(
            output,
            `${width}x${height}-${name.toLowerCase().replaceAll(" ", "-")}.png`,
          ),
          fullPage: true,
        });
      };
      for (const name of [
        "Today",
        "Party",
        "Requests",
        "NPCs",
        "Enemies",
        "Encounters",
        "Notes",
        "GM Handouts",
      ]) {
        await page
          .getByRole("navigation", { name: "Campaign sections" })
          .getByRole("button", { name, exact: true })
          .click();
        await capture(name);
        const detail = {
          Party: "Alex Explorer",
          NPCs: "Harbor guide NPC",
          Enemies: "Forest rivals Wild Pokémon",
          Encounters: "Moonlit clearing",
          Notes: "The ancient lighthouse",
          "GM Handouts": "Welcome to the region",
        }[name];
        if (detail) {
          await page
            .getByRole("button", { name: detail, exact: true })
            .first()
            .click();
          if (name === "GM Handouts")
            assert.equal(
              await page.locator(".notebook-editor textarea").inputValue(),
              "A new adventure begins.",
            );
          await capture(`${name} detail`);
          if (name === "Notes") {
            await page
              .getByRole("button", { name: "To a player", exact: true })
              .click();
            await page
              .getByRole("button", { name: "New note", exact: true })
              .click();
            await page
              .locator(".notebook-editor select")
              .selectOption("player");
            await page
              .locator(".notebook-editor input")
              .first()
              .fill("A private message");
            await page
              .locator(".notebook-editor textarea")
              .fill("Meet me at the harbor.");
            await page
              .getByRole("button", { name: "Save", exact: true })
              .click();
            await page
              .getByText("Recipient cannot be changed after saving.")
              .waitFor();
            assert.equal(
              await page.locator(".notebook-editor select").isDisabled(),
              true,
            );
            await capture("Directed note saved");
          }
        }
      }
      await page.getByRole("button", { name: "Open Journal" }).click();
      await capture("Journal");
      await page
        .getByRole("button", { name: "Player Journal", exact: true })
        .click();
      await capture("Player Journal");
      await page
        .getByRole("button", { name: "Travel journal", exact: true })
        .click();
      assert.equal(
        await page.locator(".notebook-editor textarea").inputValue(),
        "A journey begins.",
      );
      await capture("Player Journal detail");
      await page
        .getByRole("button", { name: "Open player journal", exact: true })
        .click();
      await page
        .getByRole("button", { name: "Player Journal", exact: true })
        .click();
      await page.getByRole("button", { name: "From GM", exact: true }).click();
      await page
        .getByRole("button", { name: "A private message", exact: true })
        .click();
      assert.equal(
        await page.locator(".notebook-editor textarea").inputValue(),
        "Meet me at the harbor.",
      );
      assert.equal(
        await page
          .locator(".notebook-editor textarea")
          .getAttribute("readonly"),
        "",
      );
      await capture("From GM detail");
      await page.close();
    }
    console.log("PASS: campaign sections and journal at three viewport sizes");
  } finally {
    if (browser) await browser.close();
    fs.rmSync(source, { force: true });
    fs.rmSync(html, { force: true });
  }
})().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
