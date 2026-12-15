const { chromium } = require("playwright"),
  fs = require("fs"),
  assert = require("assert");
(async () => {
  const browser = await chromium.launch();
  try {
    const p = await browser.newPage({ viewport: { width: 375, height: 740 } });
    p.setDefaultTimeout(5000);
    const pageErrors = [];
    p.on("pageerror", (error) => pageErrors.push(error.message));
    // Observe real playback while leaving Web Audio connected to the destination.
    await p.addInitScript(() => {
      window.cues = [];
      const start = AudioBufferSourceNode.prototype.start;
      AudioBufferSourceNode.prototype.start = function (...args) {
        const result = start.apply(this, args);
        window.cues.push(this);
        window.lastCueTime = this.context.currentTime;
        return result;
      };
    });
    await p.goto(process.env.VAULT_URL || "http://127.0.0.1:8517");
    await p.locator("input[type=file]").waitFor({ state: "attached" });
    await p.evaluate(() => document.fonts.ready);
    const sound = p.getByRole("button", { name: "Terminal sounds" });
    const played = () => p.evaluate(() => window.cues.length);
    assert.equal(await played(), 0);
    await sound.click();
    await p.locator("#command").fill("demo");
    await p.locator("header .brand").click();
    assert.equal(await p.locator("#command").inputValue(), "");
    assert.equal(await sound.getAttribute("aria-pressed"), "false");
    await p.reload();
    await sound.waitFor();
    assert.equal(await sound.getAttribute("aria-pressed"), "false");
    await p.locator("#command").pressSequentially("help");
    await p.locator("#command").press("Enter");
    assert.equal(await played(), 0);
    await sound.click();
    await p.waitForFunction(() => window.cues[0]?.context.state === "running");
    await sound.click();
    await p.waitForFunction(() => window.cues[0].context.state === "closed");
    await sound.click();
    const crt = p.getByRole("button", { name: "CRT effects" });
    await crt.click();
    assert.equal(await crt.getAttribute("aria-pressed"), "false");
    assert.equal(await p.locator(".crt").count(), 0);
    await crt.click();
    await p.emulateMedia({ reducedMotion: "reduce" });
    assert.equal(
      await p
        .locator(".cursor")
        .evaluate((el) => getComputedStyle(el).animationName),
      "none",
    );
    const command = async (value) => {
      const prompt = p.getByLabel("Terminal command");
      await prompt.fill(value);
      await prompt.press("Enter");
    };
    const line = p.getByLabel("Terminal command");
    const suffix = p.locator(".ghost b");
    await line.fill("de");
    await p.evaluate(() => {
      window.keyClick = window.cues.at(-1).buffer;
    });
    assert.equal(await suffix.textContent(), "mo");
    assert.equal(await line.inputValue(), "de");
    await line.press("Escape");
    assert.equal(await suffix.count(), 0);
    await line.fill("h");
    await p.getByRole("button", { name: "Complete help" }).click();
    assert.equal(await line.inputValue(), "help");
    await line.press("Enter");
    await p
      .locator(".response")
      .getByText(/open.*demo/)
      .waitFor();
    const confirmed = await p.evaluate(
      () => window.cues.at(-1).buffer.duration,
    );
    await command("unknown");
    assert.notEqual(
      await p.evaluate(() => window.cues.at(-1).buffer.duration),
      confirmed,
    );
    await p.getByText(/Unknown command/).waitFor();
    const [chooser] = await Promise.all([
      p.waitForEvent("filechooser"),
      command("open"),
    ]);
    await chooser.setFiles([]);
    await command("DEMO");
    await line.fill("lay");
    assert.equal(await suffix.textContent(), "out");
    await command("layout");
    await p.locator(".chamber").first().waitFor();
    await p.locator(".chamber").first().click();
    await p
      .locator(".assigned")
      .getByText(/Ada Park/)
      .waitFor();
    // Selecting a room should neither stretch the map nor recenter a panned view.
    const mapPosition = () =>
      p.locator(".viewport").evaluate(async (map) => {
        await new Promise((resolve) =>
          requestAnimationFrame(() => requestAnimationFrame(resolve)),
        );
        return [
          map.offsetHeight,
          map.scrollLeft,
          map.scrollTop,
          document.querySelector(".mini").offsetTop,
        ];
      });
    for (const width of [1280, 375]) {
      await p.setViewportSize({ width, height: width === 1280 ? 900 : 740 });
      await p.locator(".viewport").evaluate((map) => {
        map.scrollIntoView({ block: "center" });
        map.scrollTo(60, 15);
      });
      const position = await mapPosition();
      for (const [name, count] of [
        ["Elevator", 0],
        ["Power", 2],
        ["Entrance", 1],
      ]) {
        // Click the visible center without Playwright scrolling the whole tile into view.
        const tile = await p
          .locator(`.chamber[aria-label^="${name} ·"]`)
          .first()
          .boundingBox();
        await p.mouse.click(tile.x + tile.width / 2, tile.y + tile.height / 2);
        assert.equal(await p.locator(".assigned button").count(), count);
        assert.deepEqual(await mapPosition(), position);
      }
    }
    await require("./placement.cjs")(p, command);
    await require("./upgrades.cjs")(p, command);
    await require("./staffing.cjs")(p, command);
    await line.fill("scan");
    assert.equal(await suffix.textContent(), " vault");
    await command("find quarters");
    const roomCount = p.locator(".layers small");
    assert.equal(await roomCount.textContent(), "2 / 18 rooms");
    await p.getByLabel("Floor", { exact: true }).selectOption("3");
    await p.getByLabel("Room level", { exact: true }).selectOption("1");
    await p.getByLabel("Occupancy").selectOption("Empty");
    assert.equal(await roomCount.textContent(), "1 / 18 rooms");
    await p.getByLabel("Occupancy").selectOption("Occupied");
    await p.getByText(/No matching rooms/).waitFor();
    await command("find CAFETERIA");
    assert.equal(await roomCount.textContent(), "1 / 18 rooms");
    await p.locator(".inspector h3").getByText("Diner").waitFor();
    await command("overlay staffing");
    assert.equal(
      await p.locator(".chamber:enabled em").textContent(),
      "1 assigned",
    );
    await command("overlay level");
    assert.equal(
      await p.locator(".chamber:enabled em").textContent(),
      "Level 2",
    );
    await command("overlay power");
    await p.locator(".map-tools").getByText("List").click();
    await command("scan vault");
    await p.locator(".diagnostics").getByText("Power unknown").waitFor();
    await p.locator(".diagnostics").getByText("Power off").click();
    await p.locator(".inspector h3").getByText("Storage").waitFor();
    assert.equal(
      await p.locator(".chamber[aria-pressed=true]").getAttribute("data-tone"),
      "low",
    );
    await p.locator(".return-results").click();
    assert.equal(await p.locator(".listing .chamber:visible").count(), 1);
    await p.locator(".inspector h3").getByText("Diner").waitFor();
    await p.locator(".room-filters button").click();
    await p.getByRole("button", { name: "Locate Science lab F2 C10" }).click();
    await p.locator(".inspector h3").getByText("Science lab").waitFor();
    assert.equal(
      await p.locator(".chamber[aria-pressed=true]").getAttribute("data-tone"),
      "unknown",
    );
    await command("overlay off");
    await p.getByText("No changes", { exact: true }).waitFor();
    await line.fill("de");
    assert.equal(await suffix.count(), 0);
    await line.fill("res");
    assert.equal(await suffix.textContent(), "ources");
    await line.press("ArrowLeft");
    assert.equal(await suffix.count(), 0);
    await line.press("End");
    await line.press("Tab");
    assert.equal(await line.inputValue(), "resources");
    await line.press("Enter");
    await p.locator("#caps").waitFor();
    await line.fill("Ov");
    await line.press("ArrowRight");
    assert.equal(await line.inputValue(), "Overview");
    await line.press("Enter");
    await p.locator(".banner").waitFor();
    await p.getByText("Close file").click();
    const requests = [];
    p.on("request", (r) => requests.push(r.url()));
    for (const name of ["invalid", "sample"]) {
      const buffer = fs.readFileSync("core/tests/" + name + ".b64");
      await p.setInputFiles("input[type=file]", {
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
      await p.getByText("Close file").click();
      await p.locator("input[type=file]").waitFor({ state: "attached" });
      assert.deepEqual(requests, []);
      console.log("Passed");
    }
    const go = (name) =>
      p.locator("nav").getByRole("button", { name, exact: true }).click();
    await p.getByText("Try demo", { exact: false }).click();
    for (const viewport of [
      { width: 1280, height: 800 },
      { width: 375, height: 740 },
    ]) {
      await p.setViewportSize(viewport);
      const footer = p.locator("footer");
      const bounds = await footer.boundingBox();
      assert.equal(Math.round(bounds.y + bounds.height), viewport.height);
      for (const section of [
        "Resources",
        "Dwellers",
        "Inventory",
        "Layout",
        "Overview",
      ]) {
        await go(section);
        assert.deepEqual(await footer.boundingBox(), bounds);
      }
      await p.locator(".screen").evaluate((el) => {
        el.scrollTop = el.scrollHeight;
      });
      assert.deepEqual(await footer.boundingBox(), bounds);
      const review = await p.locator(".review").boundingBox();
      assert(review.y + review.height <= bounds.y);
      await p.locator(".screen").evaluate((el) => {
        el.scrollTop = 0;
      });
    }
    await p.locator(".metric").first().click();
    const checkCue = async (action, typing = true) => {
      // Allow the short key repeat limiter to expire between synthetic events.
      await p.waitForFunction(() => {
        const last = window.cues.at(-1);
        return last.context.currentTime > window.lastCueTime + 0.03;
      });
      const before = await played();
      await action();
      assert.equal(await played(), before + 1);
      assert.equal(
        await p.evaluate(
          () => window.cues.at(-1).buffer.duration === window.keyClick.duration,
        ),
        typing,
      );
    };
    await sound.click();
    const muted = await played();
    await p.locator("#caps").fill("222");
    assert.equal(await played(), muted);
    await sound.click();
    await checkCue(() => p.locator("#caps").fill("443"));
    await go("Dwellers");
    await checkCue(() => p.getByLabel("Search dwellers").fill("Ada"));
    await checkCue(() => p.locator(".matches button").first().click(), false);
    await checkCue(() => p.locator("#person-1-First-name").fill("Anne"));
    await checkCue(() => p.locator("#person-1-Level").fill("10"));
    await p.getByText("Reset this dweller").click();
    await go("Inventory");
    await checkCue(() => p.getByLabel("Search inventory").fill("toy"));
    await checkCue(
      () => p.getByLabel("Item category").selectOption("Junk"),
      false,
    );
    await checkCue(() => p.getByLabel("Toy Car quantity").fill("5"));
    await checkCue(() => p.getByLabel("Remove one Toy Car").click(), false);
    await checkCue(() => p.getByLabel("Add one Toy Car").click(), false);
    await go("Overview");
    assert.equal(await p.locator(".totals b").last().innerText(), "12");
    assert.equal(await p.locator(".metric b").first().innerText(), "443");
    await p.locator(".review .change").first().click();
    await p.getByText("Verify changes").click();
    await p.getByText(/Demo changes verified/).waitFor();
    assert.equal(await p.locator("a[download]").count(), 0);
    const home = p.locator("header .brand");
    const dialog = p.getByRole("dialog");
    await home.click();
    await dialog.waitFor();
    assert(
      await dialog
        .getByText("Keep editing")
        .evaluate((el) => el === document.activeElement),
    );
    await p.keyboard.press("Escape");
    await dialog.waitFor({ state: "hidden" });
    await p.getByText(/Demo changes verified/).waitFor();
    await home.click();
    await dialog.getByRole("button", { name: "Discard changes" }).click();
    await p.locator(".landing").waitFor();
    console.log("Demo passed");

    await p.setInputFiles("input[type=file]", {
      name: "Vault2.sav",
      mimeType: "application/octet-stream",
      buffer: fs.readFileSync("core/tests/caps.b64"),
    });
    const caps = p.locator("#caps");
    await go("Resources");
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
    await dialog.getByRole("button", { name: "Discard changes" }).click();
    assert.deepEqual(requests, []);
    console.log("Caps workflow passed");
    await p.setInputFiles("input[type=file]", {
      name: "Vault3.sav",
      mimeType: "application/octet-stream",
      buffer: fs.readFileSync("core/tests/resources.b64"),
    });
    await go("Resources");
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
    await go("Dwellers");
    const search = p.getByLabel("Search dwellers");
    await search.fill("alex");
    assert.equal(await p.locator(".matches button").count(), 2);
    await search.fill("#9");
    await p.locator(".matches button").click();
    await go("Resources");
    await caps.fill("42");
    await go("Dwellers");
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
    await go("Inventory");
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
    await go("Resources");
    await caps.fill("42");
    await go("Dwellers");
    await p.locator(".matches button").click();
    await p.locator("#person-2-First-name").fill("Sam");
    await p.getByText("5 changes").waitFor();
    assert.equal(await p.locator(".review .change").count(), 5);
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
    assert(
      await p.evaluate(
        () => new Set(window.cues.map((n) => n.buffer.duration)).size >= 7,
      ),
    );
    assert.deepEqual(pageErrors, []);
    console.log("Inventory and audio workflows passed");
    await require("./blueprints.cjs")(browser);
  } finally {
    await browser.close();
  }
})();
