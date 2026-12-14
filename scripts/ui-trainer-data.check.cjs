// Run from the repository root with Playwright available via PLAYWRIGHT_MODULE.
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || "playwright");
const assert = require("node:assert/strict");
const fs = require("node:fs");
(async () => {
  const { createServer } = await import("vite");
  const pageFile = "apps/desktop/.trainer-data-check.html";
  fs.writeFileSync(
    pageFile,
    `<div id="root"></div><script type="module">
 import React from "react";
 import {createRoot} from "react-dom/client";
 import {CharacterSession} from "./src/characterSession";
 import Dice from "./src/TrainerDice";
 import History from "./src/TrainerRollHistory";
 import Wallet from "./src/TrainerWallet";
 import Banner from "./src/TrainerBanner";
 import "./src/TrainerProfile.css";
 import "./src/style.css";
 const trainer={id:"test",name:"Ria",owner_id:"owner",revision:7,stats:{Strength:2},skills:{Custom:1}};
 let campaign={id:"room",gm_id:"gm",events:[]};
 const root=createRoot(document.querySelector("#root"));
 window.sent=[];
 async function send(a){
 window.sent.push(a);
 if(a.type==="trainer_roll"){
 if(window.rejectRoll)throw Error("Stale ratings");
 campaign.events.push({sequence:window.sent.length,description:a.secret?"Secret":"Campaign",trainer_roll:{trainer_id:"test",secret:a.secret},dice:[1,4,6]});
 }
 if(a.type==="set_balance")campaign.wallets={test:[{balance:a.balance,actor:"owner",revision:1,reason:a.reason}]};
 if(a.type==="set_background")campaign.backgrounds={test:a.region};
 if(a.type==="set_portrait")campaign.portraits={test:{...a,version:a.previous_version+1}};
 render();return campaign
 }
 function render(){root.render(React.createElement(CharacterSession.Provider,{value:{campaign:{...campaign},send}}, React.createElement(Banner,{trainerId:"test",name:"Ria",onEdit:()=>{}},React.createElement(Wallet,{trainer})),React.createElement(Dice,{trainer}),React.createElement(History,{campaign,connected:true})))}
 render();
 </script>`,
    { flag: "wx" },
  );
  let browser, server;
  try {
    server = await createServer({
      configFile: "apps/desktop/vite.config.ts",
      server: { host: "127.0.0.1", port: 1437 },
    });
    await server.listen();
    browser = await chromium.launch({ channel: "msedge", headless: true });
    const page = await browser.newPage({
      viewport: { width: 960, height: 650 },
    });
    page.setDefaultTimeout(5000);
    page.on("pageerror", (e) => console.error(e.message));
    await page.addInitScript(() => {
      window.isTauri = true;
      window.__TAURI_INTERNALS__ = {
        invoke: async () =>
          window.sent.filter((a) => a.type === "set_portrait").at(-1).rgba,
      };
    });
    await page.goto("http://127.0.0.1:1437/.trainer-data-check.html");
    await page.getByText("Balance not recorded", { exact: true }).click();
    await page.getByLabel("New balance").fill("0");
    await page.getByLabel("Reason").fill("Opening");
    await page.getByText("Save balance").click();
    await page.getByText("Money 0", { exact: true }).waitFor();
    await page.getByLabel(/Change canvas/).click();
    await page.getByRole("button", { name: "Kanto" }).click();
    await page.getByText("Add portrait").click();
    const image = await page.screenshot();
    await page.locator("input[type=file]").setInputFiles({
      name: "portrait.png",
      mimeType: "image/png",
      buffer: image,
    });
    await page.getByText("Save portrait").click();
    await page.locator(".trainer-portrait-card img").waitFor();
    const [balance, bg, pic] = await page.evaluate(() => window.sent);
    assert.equal(balance.balance, 0);
    assert.equal(bg.region, "Kanto");
    assert.equal(pic.previous_version, 0);
    assert.ok(pic.width * pic.height <= 80000);
    assert.equal(
      Buffer.from(pic.rgba, "base64").length,
      pic.width * pic.height * 4,
    );
    const open = page.getByLabel("Open trainer dice pool");
    await open.click();
    const audience = page.getByLabel("Roll audience");
    assert.equal(await audience.inputValue(), "campaign");
    await page.getByRole("checkbox", { name: /Strength/ }).check();
    await page.getByRole("checkbox", { name: /Custom/ }).check();
    const roll = page.getByRole("button", { name: "Roll 3d6" });
    await roll.click();
    await open.click();
    await audience.selectOption("secret");
    await roll.click();
    await page.getByText("Trainer rolls · 2 shown").click();
    await page.getByText(/Secret · Sum 11/).waitFor();
    await open.click();
    await page.evaluate(() => (window.rejectRoll = true));
    await roll.click();
    await page.getByText("Stale ratings").waitFor();
    assert.equal(await page.locator(".dice-description").count(), 0);
    await audience.selectOption("local");
    await roll.click();
    await page
      .locator(".dice-description")
      .filter({ hasText: /Local/ })
      .waitFor({ timeout: 3000 });
    const actions = await page.evaluate(() =>
      window.sent.filter((a) => a.type === "trainer_roll"),
    );
    assert.deepEqual(
      actions.map((a) => a.secret),
      [false, true, true],
    );
    assert.deepEqual(actions[0].keys, ["Attributes:Strength", "Skills:Custom"]);
    assert.equal(actions[0].revision, 7);
    console.log("Wallet, background, portrait and trainer roll checks passed");
  } finally {
    await browser?.close();
    await server?.close();
    fs.unlinkSync(pageFile);
  }
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
