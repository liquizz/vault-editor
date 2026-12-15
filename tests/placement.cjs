const assert = require("node:assert/strict");

module.exports = async function placement(page, command) {
  await page.setViewportSize({ width: 1280, height: 960 });
  const tool = (name) =>
    page.locator(".planner").getByRole("button", { name, exact: true });
  const room = (name) =>
    page.locator(`.chamber[aria-label^="${name} ·"]`).first();
  const review = page.locator(".review .change");
  await room("Entrance").click();
  assert(await tool("Move").isDisabled());
  await room("Power").click();
  assert(await tool("Move").isDisabled());
  const lab = room("Science lab");
  await lab.click();
  await tool("Move").click();
  await room("Power").click();
  assert(await tool("Confirm").isDisabled());
  await page
    .locator(".plan-status")
    .getByText(/Occupied/)
    .waitFor();
  await page
    .locator(".viewport")
    .evaluate((el) => el.scrollIntoView({ block: "center" }));
  const rock = await page.locator(".rock").first().boundingBox();
  await page.mouse.click(rock.x + rock.width / 2, rock.y + rock.height / 2);
  await page
    .locator(".plan-status")
    .getByText(/Rock blocks/)
    .waitFor();
  await page.keyboard.press("Escape");
  assert.equal(await review.count(), 0);
  await tool("Move").click();
  await page
    .getByRole("button", { name: /^Move Science lab · F02 C10 → F03 C03/ })
    .click();
  await tool("Confirm").click();
  await page.locator(".inspector h3").getByText("Science lab").waitFor();
  assert.match(await lab.getAttribute("aria-label"), /Floor 03 · Col 3 /);
  await lab.dragTo(page.locator('.chamber[aria-label^="Storage · Floor 03"]'));
  await tool("Confirm").click();
  assert.equal(await review.count(), 2);
  assert.match(await lab.getAttribute("aria-label"), /Floor 03 · Col 19 /);
  await review.first().click();
  await page
    .locator(".review")
    .getByText(/later placement/)
    .waitFor();
  assert.equal(await review.count(), 2);
  await command("undo");
  assert.match(await lab.getAttribute("aria-label"), /Floor 03 · Col 3 /);
  await command("redo");
  assert.match(await lab.getAttribute("aria-label"), /Floor 03 · Col 19 /);
  await page.getByText("Verify changes").click();
  await page.getByText(/Preview verified in memory/).waitFor();
  await page.locator("header .brand").click();
  await page.getByText("Keep editing").click();
  await tool("Undo").click();
  await tool("Redo").click();
  await page.getByText("Reset all").click();
  assert.match(await lab.getAttribute("aria-label"), /Floor 02 · Col 10 /);
  assert(await tool("Redo").isDisabled());
  await page.setViewportSize({ width: 375, height: 740 });
};
