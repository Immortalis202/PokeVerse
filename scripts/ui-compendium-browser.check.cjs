// Run Vite at 127.0.0.1:1421. Uses the real preview catalog and fresh profiles.
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || "playwright");
const assert = require("node:assert/strict");
(async () => {
  let b = await chromium.launch({ channel: "msedge", headless: true });
  try {
    for (const [width, height] of [
      [960, 650],
      [1280, 850],
      [1920, 1080],
    ]) {
      const p = await b.newPage({ viewport: { width, height } });
      p.setDefaultTimeout(10000);
      const errors = [];
      p.on("pageerror", (e) => errors.push(e.message));
      let searches = 0;
      p.on("request", (r) => {
        if (r.url().includes("/__catalog/search_catalog")) searches++;
      });
      const nav = (n) =>
        p.getByRole("button", { name: n, exact: true }).click();
      const ready = () =>
        p.locator('.compendium-list[aria-busy="false"]').waitFor();
      const detailReady = () =>
        p.locator('.compendium-detail[aria-busy="false"]').waitFor();
      async function leaveReturn() {
        const before = searches;
        await nav("Library");
        assert.equal(await p.locator(".compendium").isHidden(), true);
        assert.equal(
          await p.getByRole("textbox", { name: "Search compendium" }).count(),
          0,
        );
        await nav("Compendium");
        await ready();
        await detailReady();
        assert.equal(
          searches,
          before,
          "Page navigation must not refetch/reset search",
        );
      }
      async function scroll(selector, top) {
        await p
          .locator(selector)
          .evaluate((el, top) => (el.scrollTop = top), top);
        await p.waitForTimeout(100);
        return p.locator(selector).evaluate((el) => el.scrollTop);
      }
      async function visibleButton(selector, pane) {
        const index = await p
          .locator(selector)
          .evaluateAll((buttons, paneSelector) => {
            const rect = document
              .querySelector(paneSelector)
              .getBoundingClientRect();
            return buttons.findIndex((el) => {
              const r = el.getBoundingClientRect();
              return r.top >= rect.top && r.bottom <= rect.bottom;
            });
          }, pane);
        assert(index >= 0, "A fully visible button should be available");
        return p.locator(selector).nth(index);
      }
      await p.goto("http://127.0.0.1:1421/");
      await p.getByRole("heading", { name: "Ria", exact: true }).waitFor();
      assert.equal(
        await p.locator(".compendium").count(),
        0,
        "Compendium stays lazy until visited",
      );
      await nav("Compendium");
      await ready();
      await p.getByLabel("Search compendium").fill("Pikachu");
      await ready();
      await p.getByRole("button", { name: /^Filters/ }).click();
      await p.getByLabel("Filter by type").selectOption("Electric");
      await ready();
      await detailReady();
      await p.getByRole("tab", { name: "Learnset", exact: true }).click();
      await p.getByLabel("Search learnset moves").fill("Thunder");
      await leaveReturn();
      assert.equal(
        await p.getByLabel("Search compendium").inputValue(),
        "Pikachu",
      );
      assert.equal(
        await p.getByLabel("Filter by type").inputValue(),
        "Electric",
      );
      assert.equal(
        await p
          .getByRole("tab", { name: "Learnset", exact: true })
          .getAttribute("aria-selected"),
        "true",
      );
      assert.equal(
        await p.getByLabel("Search learnset moves").inputValue(),
        "Thunder",
      );
      assert.equal(
        await p
          .getByRole("navigation", { name: "Compendium categories" })
          .getByRole("button", { name: "Pokémon", exact: true })
          .getAttribute("aria-pressed"),
        "true",
      );
      await p.getByLabel("Search learnset moves").fill("");
      await p.locator(".compendium-detail .move-card").first().waitFor();
      let detailTop = await scroll(".compendium-detail", 400);
      assert(detailTop > 0, "Learnset should be scrollable");
      await leaveReturn();
      assert(
        Math.abs(
          (await p
            .locator(".compendium-detail")
            .evaluate((el) => el.scrollTop)) - detailTop,
        ) <= 1,
        "Detail scroll restored",
      );
      let move = await visibleButton(
        ".compendium-detail .move-card",
        ".compendium-detail",
      );
      const moveName = await move
        .locator(".move-card-heading>strong")
        .innerText();
      await move.click();
      await detailReady();
      assert(
        (await p.locator(".compendium-detail").innerText()).includes(moveName),
      );
      await leaveReturn();
      await p.getByRole("button", { name: "Back", exact: true }).click();
      await detailReady();
      assert.equal(
        await p
          .getByRole("tab", { name: "Learnset", exact: true })
          .getAttribute("aria-selected"),
        "true",
      );
      assert(
        Math.abs(
          (await p
            .locator(".compendium-detail")
            .evaluate((el) => el.scrollTop)) - detailTop,
        ) <= 1,
        `Related Back retains original scroll and tab: ${await p.locator(".compendium-detail").evaluate((el) => el.scrollTop)} vs ${detailTop}`,
      );
      await p
        .getByRole("navigation", { name: "Compendium categories" })
        .getByRole("button", { name: "Moves", exact: true })
        .click();
      await p.getByLabel("Search compendium").fill("a");
      await ready();
      await p.getByLabel("Filter by type").selectOption("Electric");
      await ready();
      await detailReady();
      let listTop = await scroll(".compendium-virtual-scroll", 350);
      assert(listTop > 0, "Filtered move list should be scrollable");
      let selected = await visibleButton(
        ".compendium-card",
        ".compendium-virtual-scroll",
      );
      const title = await selected.getAttribute("title");
      await selected.click();
      await detailReady();
      await leaveReturn();
      assert.equal(await p.getByLabel("Search compendium").inputValue(), "a");
      assert.equal(
        await p.getByLabel("Filter by type").inputValue(),
        "Electric",
      );
      assert.equal(
        await p
          .getByRole("navigation", { name: "Compendium categories" })
          .getByRole("button", { name: "Moves", exact: true })
          .getAttribute("aria-pressed"),
        "true",
      );
      assert.equal(
        await p.locator(".compendium-card.selected").getAttribute("title"),
        title,
      );
      assert(
        Math.abs(
          (await p
            .locator(".compendium-virtual-scroll")
            .evaluate((el) => el.scrollTop)) - listTop,
        ) <= 1,
        "Virtual list scroll restored",
      );
      await p.getByLabel("Search compendium").fill("NO_MATCH_AUDIT_123");
      await ready();
      await p
        .getByText("No entries match these filters.", { exact: true })
        .waitFor();
      await leaveReturn();
      assert.equal(
        await p.getByLabel("Search compendium").inputValue(),
        "NO_MATCH_AUDIT_123",
      );
      await p
        .getByText("No entries match these filters.", { exact: true })
        .waitFor();
      assert.deepEqual(errors, []);
      console.log(
        `PASS ${width}x${height}: lazy mount, hidden access, query/category/type/learnset/detail, related Back, list/detail scroll and no-result retention`,
      );
      await p.close();
    }
  } finally {
    await b.close();
  }
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
