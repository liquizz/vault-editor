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
    await p.getByText("Close file").click();
    await p.setInputFiles("input[type=file]", {
      name: "Vault4.sav",
      mimeType: "application/octet-stream",
      buffer: fs.readFileSync("core/tests/roster.b64"),
    });
    const search = p.getByLabel("Search dwellers");
    await search.fill("alex");
    assert.equal(await p.locator(".matches button").count(), 2);
    await search.fill("#9");
    await p.locator(".matches button").click();
    await caps.fill("42");
    for (const [field, value] of Object.entries({
      "First-name": 'Mări "Ana"',
      Level: "5",
      Happiness: "99.5",
      Strength: "10",
      Health: "121",
    })) {
      await p.locator("#person-9-" + field).fill(value);
    }
    assert(await verify.isDisabled());
    await p.locator("#person-9-Health").fill("100");
    await search.fill("#3");
    await p.locator(".matches button").click();
    assert.equal(await p.locator("#person-3-Health").count(), 0);
    await p.locator("#person-3-Last-name").fill("Long");
    await p.locator("#person-3-Luck").fill("9");
    await p.getByText("8 changes").waitFor();
    assert(
      await p.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth,
      ),
    );
    await verify.click();
    const rosterDownload = p.waitForEvent("download");
    await edited.click();
    const rosterFile = await rosterDownload;
    assert.deepEqual(
      fs.readFileSync(await rosterFile.path()),
      fs.readFileSync("core/tests/roster-edited.b64"),
    );
    await p.getByText("Reset this dweller").click();
    assert.equal(await edited.count(), 0);
    await p.getByText("6 changes").waitFor();
    await p.getByText("Reset all").click();
    assert(await verify.isDisabled());
    assert.deepEqual(requests, []);
    console.log("Dweller workflow passed");
    await p.getByText("Close file").click();
    await p.setInputFiles("input[type=file]", {
      name: "Vault5.sav",
      mimeType: "application/octet-stream",
      buffer: fs.readFileSync("core/tests/inventory.b64"),
    });
    const query = p.getByLabel("Search inventory");
    const category = p.getByLabel("Item category");
    const toy = p.getByLabel("Toy Car quantity");
    assert.equal(await toy.inputValue(), "2");
    await p.getByLabel("Add one Toy Car").click();
    assert.equal(await toy.inputValue(), "3");
    await category.selectOption("Outfit");
    assert.equal(await toy.count(), 0);
    await p.getByLabel("Remove one Formal Wear").click();
    await category.selectOption("Junk");
    await query.fill("globe");
    await p.getByText("Show catalog").click();
    await p.getByLabel("Globe quantity").fill("1000");
    assert(await verify.isDisabled());
    await p.getByLabel("Globe quantity").fill("1");
    await p.getByText("Hide catalog").click();
    await query.fill("");
    assert.equal(await toy.inputValue(), "3");
    await caps.fill("42");
    await p.locator(".matches button").click();
    await p.locator("#person-2-First-name").fill("Sam");
    await p.getByText("5 changes").waitFor();
    assert(
      await p.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth,
      ),
    );
    await verify.click();
    const itemDownload = p.waitForEvent("download");
    await edited.click();
    const invFile = await itemDownload;
    assert.deepEqual(
      fs.readFileSync(await invFile.path()),
      fs.readFileSync("core/tests/inventory-edited.b64"),
    );
    await p.getByText(/Globe .*Undo/).click();
    assert.equal(await edited.count(), 0);
    await p.getByText("Reset all").click();
    assert.equal(await toy.inputValue(), "2");
    assert(await verify.isDisabled());
    assert.deepEqual(requests, []);
    console.log("Inventory workflow passed");
  } finally {
    await browser.close();
  }
})();
