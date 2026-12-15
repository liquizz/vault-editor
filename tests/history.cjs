const assert = require("node:assert/strict");
const fs = require("node:fs");

module.exports = async function history(page, requests, reloadPage) {
  const reload = async () => {
    assert.deepEqual(requests, []);
    await reloadPage();
    await page.locator(".history").waitFor();
    await page.evaluate(() => document.fonts.ready);
    await page.locator(".landing img").evaluate((img) => img.decode());
    requests.length = 0;
  };
  const file = fs.readFileSync("core/tests/caps.b64");
  const open = () =>
    page.setInputFiles('input[type="file"]', {
      name: "Vault2.sav",
      mimeType: "application/octet-stream",
      buffer: file,
    });
  const close = () => page.getByText("Close file").click();
  const list = () => page.getByText(/Local history/).click();
  const edit = async () => {
    await page.locator("nav").getByText("Resources").click();
    await page.locator("#caps").fill("42");
    await page.getByText("Verify changes").click();
  };
  const saveEdit = () => page.getByText("Save edit to history").click();
  await open();
  await edit();
  await close();
  await page.getByRole("button", { name: "Discard changes" }).click();
  assert.deepEqual(
    await page.evaluate(async () =>
      (await indexedDB.databases()).map((row) => row.name),
    ),
    ["vault-editor-blueprints"],
  );
  await open();
  await page.getByText("Save original to history").click();
  await page.getByText(/Local revision #1/).waitFor();
  await close();
  await reload();
  await list();
  const rows = page.locator(".history li");
  await rows.getByText("Reopen").click();
  await edit();
  await saveEdit();
  await page.getByText(/Local revision #2/).waitFor();
  await page.locator("#caps").fill("43");
  assert.equal(await page.getByText("Save edit to history").count(), 0);
  await close();
  await page.getByRole("button", { name: "Discard changes" }).click();
  await list();
  const child = rows.first();
  await child.getByText(/From #1/).waitFor();
  assert.equal(await rows.count(), 2);
  assert(
    await page
      .locator(".screen")
      .evaluate((el) => el.scrollWidth <= el.clientWidth),
  );
  await child.getByText("Export").click();
  const ready = page.waitForEvent("download");
  await page.locator(".history a").click();
  assert.deepEqual(
    fs.readFileSync(await (await ready).path()),
    fs.readFileSync("core/tests/edited.b64"),
  );
  page.once("dialog", (dialog) => dialog.dismiss());
  await rows.last().getByText("Delete").click();
  assert.equal(await rows.count(), 2);
  page.once("dialog", (dialog) => dialog.accept());
  await rows.last().getByText("Delete").click();
  await page.getByText("Revision deleted.").waitFor();
  assert.equal(await rows.count(), 1);
  await child.getByText("Reopen").click();
  await page.locator("nav").getByText("Resources").click();
  assert.equal(await page.locator("#caps").inputValue(), "42");
  await close();
  await list();
  page.once("dialog", (dialog) => dialog.accept());
  await rows.getByText("Delete").click();
  await page.getByText("Revision deleted.").waitFor();
  await reload();
  await list();
  await page.getByText("No saved revisions.").waitFor();

  // Simulate denied access and then a quota failure during the payload write.
  await page.evaluate(() => {
    window.originalOpen = IDBFactory.prototype.open;
    IDBFactory.prototype.open = () => {
      throw new DOMException("Denied", "SecurityError");
    };
  });
  await list();
  await list();
  await page.getByText(/History unavailable/).waitFor();
  await page.evaluate(() => {
    IDBFactory.prototype.open = window.originalOpen;
    const add = IDBObjectStore.prototype.add;
    IDBObjectStore.prototype.add = function (...args) {
      if (this.name === "files") {
        this.transaction.abort();
        return;
      }
      return add.apply(this, args);
    };
  });
  await open();
  await edit();
  await saveEdit();
  await page.getByText(/Could not save/).waitFor();
  const retry = page.waitForEvent("download");
  await page.getByText(/Download edited copy/).click();
  assert.deepEqual(
    fs.readFileSync(await (await retry).path()),
    fs.readFileSync("core/tests/edited.b64"),
  );
  await close();
  await list();
  await page.getByText("No saved revisions.").waitFor();
};
