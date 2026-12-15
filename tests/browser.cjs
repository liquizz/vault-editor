const { chromium } = require("playwright"),
  fs = require("fs"),
  assert = require("assert");
(async () => {
  const browser = await chromium.launch();
  try {
    const p = await browser.newPage({ viewport: { width: 375, height: 740 } });
    p.setDefaultTimeout(5000);
    p.on("pageerror", console.error);
    await p.goto("http://127.0.0.1:8517");
    await p.locator("input").waitFor({ state: "attached" });
    const requests = [];
    p.on("request", (r) => requests.push(r.url()));
    for (const name of ["invalid", "sample"]) {
      const buffer = fs.readFileSync("core/tests/" + name + ".b64");
      await p.setInputFiles("input", {
        name: "Vault1.sav",
        mimeType: "application/octet-stream",
        buffer,
      });
      if (name === "invalid") {
        await p.getByText(/does not contain/).waitFor();
        continue;
      }
      const event = p.waitForEvent("download");
      await p.locator("a").click();
      const dl = await event;
      assert.equal(dl.suggestedFilename(), "Vault1-copy.sav");
      assert.deepEqual(fs.readFileSync(await dl.path()), buffer);
      await p.locator("button").click();
      await p.locator("input").waitFor({ state: "attached" });
      assert.deepEqual(requests, []);
      console.log("Passed");
    }
    // editor tests

    await p.setInputFiles("input", {
      name: "Vault2.sav",
      mimeType: "application/octet-stream",
      buffer: fs.readFileSync("core/tests/caps.b64"),
    });
    const caps = p.locator("#caps");
    await caps.waitFor();
    assert.equal(await caps.inputValue(), "8287");
    const verify = p.getByText("Verify changes");
    for (const bad of ["", "-2", "0.1", "1000000", "3e2"]) {
      await caps.fill(bad);
      assert(await verify.isDisabled());
    }
    await caps.fill("300");
    await verify.click();
    const edited = p.getByText("Download edited copy", { exact: false });
    await edited.waitFor();
    await p.getByText("Reset").click();
    assert.equal(await caps.inputValue(), "8287");
    assert.equal(await edited.count(), 0);
    await caps.fill("42");
    await p.getByText("8287 → 42 caps").waitFor();
    await verify.click();
    const ready = p.waitForEvent("download");
    await edited.click();
    const result = await ready;
    assert.equal(result.suggestedFilename(), "Vault2-edited.sav");
    assert.deepEqual(
      fs.readFileSync(await result.path()),
      fs.readFileSync("core/tests/edited.b64"),
    );
    await caps.fill("43");
    assert.equal(await edited.count(), 0);
    await p.getByText("Close file").click();
    assert.deepEqual(requests, []);
    console.log("Caps workflow passed");
    await p.setInputFiles("input", {
      name: "Vault3.sav",
      mimeType: "application/octet-stream",
      buffer: fs.readFileSync("core/tests/resources.b64"),
    });
    await caps.waitFor();
    const update = {
      food: "0",
      power: "245.75",
      water: "4.5",
      stimpaks: "3",
      radaway: "12",
      quantum: "42",
      caps: "19",
    };
    for (const [id, n] of Object.entries(update))
      await p.locator("#" + id).fill(n);
    await p.getByText("7 changes").waitFor();
    assert(
      await p.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth,
      ),
    );
    await p.locator("#stimpaks").fill("3.5");
    assert(await verify.isDisabled());
    await p.locator("#stimpaks").fill("3");
    await verify.click();
    await edited.waitFor();
    const downloading = p.waitForEvent("download");
    await edited.click();
    const output = await downloading;
    assert.deepEqual(
      fs.readFileSync(await output.path()),
      fs.readFileSync("core/tests/stocked.b64"),
    );
    await p.locator("#water").fill("10");
    assert.equal(await edited.count(), 0);
    await p.getByText("Reset all").click();
    assert.equal(await p.locator("#power").inputValue(), "119.53");
    assert.equal(await p.locator("#food").inputValue(), "99.1");
    assert(await verify.isDisabled());
    assert.deepEqual(requests, []);
    console.log("Resource dashboard passed");
  } finally {
    await browser.close();
  }
})();
