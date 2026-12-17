const { chromium, firefox, webkit } = require("playwright");
const fs = require("node:fs");
const assert = require("node:assert/strict");

async function check(engine) {
  const browser = await engine.launch();
  try {
    const page = await browser.newPage({
      viewport: { width: 320, height: 640 },
      hasTouch: true,
    });
    page.setDefaultTimeout(10000);
    const errors = [];
    page.on("pageerror", (error) => errors.push(error.message));
    const input = page.locator("input[type=file]");
    const collect = engine === chromium && process.env.COLLECT_COVERAGE === "1";
    const entries = [];
    if (collect) await page.coverage.startJSCoverage();
    const reload = async () => {
      // Capture each document before Chromium discards its execution context.
      if (collect) {
        entries.push(...(await page.coverage.stopJSCoverage()));
        await page.coverage.startJSCoverage();
      }
      await page.reload();
    };
    await page.goto(process.env.VAULT_URL || "http://127.0.0.1:8517/");
    await input.waitFor({ state: "attached" });
    await page.evaluate(() => document.fonts.ready);
    await page.locator(".landing img").evaluate((img) => img.decode());
    await page.locator('link[rel="icon"]').evaluate(async (el) => {
      const icon = new Image();
      icon.src = el.href;
      await icon.decode();
    });
    const home = page.locator("header .brand");
    const requests = [];
    // The local HTTP server may revalidate the shared landing and banner image.
    const emblem = new URL("vault.svg", page.url()).href;
    page.context().on("request", (r) => {
      if (
        r.method() === "GET" &&
        r.resourceType() === "image" &&
        r.url() === emblem
      )
        return;
      if (!r.url().startsWith("blob:")) requests.push(r.url());
    });
    const open = async (buffer) => {
      const chooser = page.waitForEvent("filechooser");
      await page.locator(".picker").tap();
      await (
        await chooser
      ).setFiles({
        name: "Vault2.sav",
        mimeType: "application/octet-stream",
        buffer,
      });
    };
    const sample = fs.readFileSync("core/tests/demo.b64");
    await open(sample);
    const layout = page.locator("nav").getByText("Layout");
    await layout.tap();
    assert.equal(await page.locator(".chamber").count(), 18);
    const tools = page.locator(".map-tools");
    await page.getByLabel("Search rooms").fill("diner");
    await page.locator(".layers").getByText("Power", { exact: true }).tap();
    await tools.getByText("List").tap();
    await tools.getByText("Scan vault").tap();
    await page.locator(".diagnostics").getByText("Power off").tap();
    await page.locator(".inspector h3").getByText("Storage").waitFor();
    await page.locator(".return-results").tap();
    assert.equal(await page.locator(".listing .chamber:visible").count(), 1);
    await page.locator(".room-filters button").tap();
    const diner = page.getByRole("button", { name: /^Diner · Floor 01/ });
    await diner.press("Enter");
    await page.locator(".inspector h3").getByText("Diner").waitFor();
    await tools.getByText("Map").tap();
    await page.getByLabel("Zoom in").tap();
    await page.getByLabel("Zoom out").tap();
    await page.waitForFunction(() => {
      const area = document.querySelector(".viewport").getBoundingClientRect();
      const room = document
        .querySelector('.chamber[aria-pressed="true"]')
        .getBoundingClientRect();
      return (
        Math.abs(area.left + area.width / 2 - room.left - room.width / 2) < 12
      );
    });
    await page
      .locator(".assigned")
      .getByText(/Eli Lane/)
      .tap();
    await page
      .locator(".roster h2")
      .getByText(/Eli Lane/)
      .waitFor();
    await layout.tap();
    assert.equal(await diner.getAttribute("aria-pressed"), "true");
    assert(
      await page
        .locator(".screen")
        .evaluate((el) => el.scrollWidth <= el.clientWidth),
    );
    await page.getByText("No changes", { exact: true }).waitFor();
    assert.deepEqual(await page.evaluate(() => indexedDB.databases()), []);
    await page.getByText("New blueprint").tap();
    await page.locator(".candidates button").first().tap();
    await page.getByText("Confirm transfer").tap();
    await page.getByText("Build", { exact: true }).tap();
    await page.getByLabel("Storage site").selectOption("F02 C22");
    await page.getByText("Confirm build").tap();
    assert.equal(await page.locator(".chamber.planned").count(), 1);
    assert(await page.getByText("Apply plan").isDisabled());
    assert(
      await page.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth,
      ),
    );
    await page.getByLabel("Blueprint name").fill("Diner");
    await page.getByText("Save plan", { exact: true }).tap();
    await page.getByText("Local plans up to date.").waitFor();
    await page.getByText("Close plan").tap();
    await page.getByText("No changes", { exact: true }).waitFor();
    await page.locator("nav").getByText("Resources").tap();
    await page.locator("#caps").fill("101");
    await page.getByText("Verify changes").tap();
    const edited = page.getByText(/Download edited copy/);
    await edited.waitFor();
    await layout.tap();
    await tools.getByText("List").tap();
    await page.getByRole("button", { name: /^Science lab · Floor/ }).tap();
    const planner = page.locator(".planner");
    await planner.getByText("Move", { exact: true }).tap();
    const picker = planner.getByLabel("Move or swap destination");
    await picker.selectOption({
      label: "Move Science lab · F02 C10 → F03 C03",
    });
    await planner.getByText("Confirm", { exact: true }).tap();
    await page.getByText("2 changes", { exact: true }).waitFor();
    assert.equal(await edited.count(), 0);
    await page.getByText("Verify changes").tap();
    await page.getByText(/Preview verified in memory/).waitFor();
    assert.equal(await edited.count(), 0);
    const upgrade = planner.getByRole("button", {
      name: "Upgrade",
      exact: true,
    });
    assert(await upgrade.isDisabled());
    await page.locator("nav").getByText("Resources").tap();
    await page.locator("#caps").fill("5000");
    await layout.tap();
    await upgrade.tap();
    await planner.getByText("Confirm upgrade").tap();
    await page
      .locator(".upgrade-total")
      .getByText(/500 caps remaining/)
      .waitFor();
    await page.locator(".candidates button").first().tap();
    await page.getByText("Confirm transfer").tap();
    await page
      .locator(".assigned")
      .getByText(/Pia West/)
      .waitFor();
    assert.equal(await edited.count(), 0);
    await page.getByText("Verify changes").tap();
    await page.getByText(/Preview verified in memory/).waitFor();
    assert(
      await page
        .locator(".screen")
        .evaluate((el) => el.scrollWidth <= el.clientWidth),
    );
    await planner.getByText("Reset layout").tap();
    await page.getByText("1 change", { exact: true }).waitFor();
    await page.getByText("Verify changes").tap();
    await edited.waitFor();
    await page.getByText("Reset all").tap();
    const original = page.waitForEvent("download");
    await page.locator("a.original").tap();
    assert.deepEqual(fs.readFileSync(await (await original).path()), sample);
    await home.tap();
    await open(fs.readFileSync("core/tests/invalid.b64"));
    await page
      .getByRole("status")
      .filter({ hasText: /does not contain/ })
      .waitFor();
    await open(fs.readFileSync("core/tests/caps.b64"));
    const resources = page
      .locator("nav")
      .getByRole("button", { name: "Resources" });
    const caps = page.locator("#caps");
    await resources.press("Enter");
    await page.keyboard.press("Tab");
    await caps.waitFor();
    await caps.press("ControlOrMeta+a");
    await page.keyboard.type("1000000");
    assert.equal(await caps.getAttribute("aria-invalid"), "true");
    const hint = page.locator(
      "#" + (await caps.getAttribute("aria-describedby")),
    );
    assert.equal(await hint.getAttribute("role"), "status");
    assert.match(await hint.textContent(), /Whole numbers only/);
    assert(
      await caps.evaluate(
        (el) =>
          el.matches(":focus-visible") &&
          getComputedStyle(el).outlineStyle !== "none",
      ),
    );
    const verify = page.getByText("Verify changes");
    assert(await verify.isDisabled());
    await home.tap();
    await page.getByText("Keep editing").tap();
    assert.equal(await caps.inputValue(), "1000000");
    await caps.fill("300");
    await page.getByText("Reset all").tap();
    assert.equal(await caps.inputValue(), "8287");
    await caps.fill("42");
    await page.getByText("8287 → 42 caps").waitFor();
    await verify.tap();
    assert(
      await page
        .locator(".screen")
        .evaluate((el) => el.scrollWidth <= el.clientWidth),
    );
    let bytes;
    for (let i = 0; i < 2; i++) {
      const ready = page.waitForEvent("download");
      await page.getByText(/Download edited copy/).tap();
      const download = await ready;
      assert.equal(download.suggestedFilename(), "Vault2-edited.sav");
      bytes = fs.readFileSync(await download.path());
      assert.deepEqual(bytes, fs.readFileSync("core/tests/edited.b64"));
    }
    await home.tap();
    await open(bytes);
    await resources.tap();
    assert.equal(await caps.inputValue(), "42");
    assert(await verify.isDisabled());
    assert.deepEqual(requests, []);
    await home.tap();
    await require("./history.cjs")(page, requests, reload);
    assert.deepEqual(requests, []);
    assert.deepEqual(errors, []);
    if (collect) {
      entries.push(...(await page.coverage.stopJSCoverage()));
      await require("./coverage.cjs")(entries);
    }
    console.log(engine.name() + " release workflow passed");
  } finally {
    await browser.close();
  }
}

(async () => {
  for (const engine of [chromium, firefox, webkit]) await check(engine);
})();
