const assert = require("node:assert/strict");
module.exports = async function blueprints(browser) {
  const p = await browser.newPage({ viewport: { width: 980, height: 940 } });
  p.setDefaultTimeout(5000);
  const errors = [];
  p.on("pageerror", (e) => errors.push(e.message));
  const ui = p.locator(".bp-tools");
  const click = (name) => p.getByText(name, { exact: true }).click();
  const command = async (cmd) => {
    const input = p.locator("#command");
    await input.fill(cmd);
    await input.press("Enter");
  };
  const demo = async () => {
    await click("Try demo");
    await command("layout");
  };
  const lab = p.locator('.chamber[aria-label^="Science lab ·"]');
  const upgrade = async () => {
    await lab.click();
    await click("Upgrade");
    await click("Confirm upgrade");
  };
  const ready = () => ui.getByText("Local plans up to date.").waitFor();
  const name = p.getByLabel("Blueprint name");
  const select = p.getByLabel("Local blueprint");
  const review = p.locator(".review .change");
  await p.goto(process.env.VAULT_URL || "http://127.0.0.1:8517");
  await demo();
  await click("New blueprint");
  await ready();
  await upgrade();
  await p.locator(".candidates button").first().click();
  await click("Confirm transfer");
  assert.equal(await review.count(), 0);
  await p.getByLabel("Zoom in").click();
  await p.evaluate(
    () =>
      new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))),
  );
  const view = p.locator(".viewport");
  await view.evaluate((el) => (el.scrollLeft = 74));
  await click("Starting layout");
  await p.waitForFunction(
    () => document.querySelector(".viewport").scrollLeft === 74,
  );
  assert.match(await lab.getAttribute("aria-label"), /Level 2/);
  await click("Proposal");
  assert.match(await lab.getAttribute("aria-label"), /Level 3/);
  await command("blueprint save Alpha");
  await ready();
  assert.equal(await name.inputValue(), "Alpha");
  await click("Save plan");
  await ui.getByText(/Overwrite/).waitFor();
  await click("Go back");
  await command("undo");
  await command("blueprint save Delta");
  await ready();
  await p.getByLabel("Compare saved plan").selectOption("Alpha");
  assert.match(await ui.innerText(), /1 transfer/i);
  await click("Proposal");
  assert.match(await ui.innerText(), /0 transfers/i);
  await click("Close plan");
  await p.reload();
  await demo();
  await click("Local plans");
  await ready();
  await select.selectOption("Alpha");
  await click("Open plan");
  assert.match(await lab.getAttribute("aria-label"), /Level 3/);
  await command("resources");
  await p.locator("#caps").fill("100");
  await command("layout");
  await ui.getByText(/Starting draft changed/).waitFor();
  assert(await ui.getByText("Apply plan").isDisabled());
  await command("resources");
  await p.locator("#caps").fill("12540");
  await command("layout");
  await click("Apply plan");
  await click("Yes, proceed");
  assert.equal(await review.count(), 1);
  assert.match(await review.textContent(), /Blueprint · Alpha/);
  await click("Verify changes");
  await p.getByText(/Preview verified in memory/).waitFor();
  await command("undo");
  assert.match(await lab.getAttribute("aria-label"), /Level 2/);
  await command("redo");
  await review.click();
  assert.equal(await review.count(), 0);
  await name.fill("Beta");
  await click("Rename");
  await ready();
  await select.selectOption("Beta");
  await click("Delete plan");
  await click("Yes, proceed");
  await ready();
  assert.equal(await select.locator("option").count(), 2);
  await p.reload();
  await p.locator("input[type=file]").setInputFiles("core/tests/demo.b64");
  await command("resources");
  await p.locator("#caps").fill("9000");
  await click("Verify changes");
  const link = p.getByText(/Download edited copy/);
  const verified = await link.getAttribute("href");
  await command("layout");
  await click("New blueprint");
  await upgrade();
  await click("Close plan");
  await click("Yes, proceed");
  assert.equal(await link.getAttribute("href"), verified);
  const file = p.waitForEvent("download");
  await p.getByText(/Download edited copy/).click();
  const path = await (await file).path();
  await p.reload();
  await p.locator("input[type=file]").setInputFiles(path);
  await command("layout");
  await click("Local plans");
  await ready();
  await select.selectOption("Delta");
  await click("Open plan");
  await ui.getByText(/different vault file/).waitFor();
  await p.addInitScript(() =>
    Object.defineProperty(window, "indexedDB", {
      get() {
        throw Error("denied");
      },
    }),
  );
  await p.reload();
  await demo();
  await click("New blueprint");
  await ui.getByText(/Storage unavailable/).waitFor();
  await upgrade();
  await p.locator("header .brand").click();
  await p.getByRole("dialog").getByText("Keep editing").click();
  await click("Close plan");
  await ui.getByText(/Discard unsaved/).waitFor();
  await click("Yes, proceed");
  assert.equal(await review.count(), 0);
  assert.deepEqual(errors, []);
  await p.close();
  console.log("Blueprint workflow passed");
};
