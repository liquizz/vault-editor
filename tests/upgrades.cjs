const assert = require("node:assert/strict");
module.exports = async function upgrades(p, command) {
  const button = (name) =>
    p.locator(".planner").getByRole("button", { name, exact: true });
  const storage = p.locator('.chamber[aria-label^="Storage · Floor 00"]');
  const upgrade = async () => {
    await button("Upgrade").click();
    await button("Confirm upgrade").click();
  };
  const total = p.locator(".upgrade-total");
  await storage.click();
  assert.match(
    await p.locator(".upgrade-row").innerText(),
    /12540 → 11415 caps/,
  );
  await button("Upgrade").click();
  await p.keyboard.press("Escape");
  assert.equal(await p.locator(".review .change").count(), 0);
  await upgrade();
  assert.match(await total.textContent(), /11415 caps remaining/);
  await upgrade();
  assert(await button("Upgrade").isDisabled());
  assert.match(await storage.getAttribute("aria-label"), /Level 3/);
  await command("overview");
  assert.equal(await p.locator(".metric:has(.caps) b").textContent(), "8040");
  await command("resources");
  const caps = p.locator("#caps");
  assert.equal(await caps.inputValue(), "12540");
  await caps.fill("4499");
  assert.equal(await caps.getAttribute("aria-invalid"), "true");
  assert(await p.getByText("Verify changes").isDisabled());
  await command("undo");
  assert.match(await total.textContent(), /3374 caps remaining/);
  await command("redo");
  await p.locator(".plan-status").getByText("Insufficient caps").waitFor();
  await command("resources");
  await caps.fill("4500");
  await command("redo");
  assert.match(await total.textContent(), /0 caps remaining/);
  await p.getByText("Verify changes").click();
  await p.getByText(/Preview verified in memory/).waitFor();
  await button("Reset layout").click();
  assert.equal(await caps.inputValue(), "4500");
  await p.getByText("Reset all").click();
};
