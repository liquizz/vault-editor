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
  } finally {
    await browser.close();
  }
})();
