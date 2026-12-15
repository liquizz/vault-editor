const assert = require("node:assert/strict");
module.exports = async function staffing(p, command) {
  await p.setViewportSize({ width: 1280, height: 1000 });
  await command("layout");
  const lab = p.locator('.chamber[aria-label^="Science lab ·"]');
  const power = p.locator('.chamber[aria-label^="Power ·"]');
  const top = p.locator(".candidates button").first();
  const preview = p.locator(".transfer-lines");
  await lab.click();
  assert.match(await top.textContent(), /Pia West.*9\/10/);
  await top.press("Enter");
  assert.match(
    await preview.textContent(),
    /Miles Chen, Pia West → Miles Chen.*Empty → Pia West/,
  );
  await p.keyboard.press("Escape");
  assert.equal(await preview.count(), 0);
  await power.click();
  await p.locator(".assigned").getByText(/Miles/).click();
  await p.locator("#person-2-Intelligence").fill("10");
  await command("layout");
  await lab.click();
  assert.match(await top.textContent(), /Miles Chen.*10\/10/);
  await power.click();
  await p.locator(".assigned").getByText(/Pia/).dragTo(lab);
  await p.getByText("Confirm transfer").click();
  await command("overlay fit");
  assert.match(await lab.textContent(), /I · 9.0/);
  await command("overlay staffing");
  assert.match(await power.textContent(), /1 assigned/);
  await p.getByText("Verify changes").click();
  await p.getByText(/Preview verified in memory/).waitFor();
  await command("undo");
  assert.match(await power.textContent(), /2 assigned/);
  await command("redo");
  assert.match(await lab.textContent(), /1 assigned/);
  await p.getByText("Reset all").click();
  await command("overlay off");
  await p.setViewportSize({ width: 375, height: 740 });
};
