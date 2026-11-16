import { test, expect } from "@playwright/test";
import { mockDesktop, addFiles } from "./helpers/desktop";

test("ten thousand rows are virtualized and scrolling reaches the last row", async ({
  page,
}) => {
  await mockDesktop(page, 10000);
  await page.goto("/");
  await addFiles(page);
  await expect(page.locator(".status-counts")).toContainText("10000");
  await expect(page.locator("tbody tr")).not.toHaveCount(0);
  expect(await page.locator("tbody tr").count()).toBeLessThan(100);
  const first = await page.locator("tbody tr").nth(0).boundingBox();
  const second = await page.locator("tbody tr").nth(1).boundingBox();
  expect(first?.height).toBe(26);
  expect(second!.y - first!.y).toBe(26);
  await page.getByRole("button", { name: /自动编号/ }).click();
  await expect(page.getByRole("button", { name: "执行命名" })).toBeEnabled();
  await page.locator(".file-scroll").evaluate((element) => {
    element.scrollTop = element.scrollHeight;
  });
  await expect(page.locator("tbody")).toContainText("1_image9999.png");
  await page.screenshot({
    path: ".work/screenshots/files.png",
    fullPage: true,
  });
});
test("a running preview is followed only by the latest pending parameters", async ({
  page,
}) => {
  await mockDesktop(page, 2);
  await page.clock.install();
  await page.goto("/");
  await page.evaluate(() => {
    const win = window as any;
    win.__firstPreviewGate = new Promise<void>((resolve) => {
      win.__releaseFirstPreview = resolve;
    });
  });
  await addFiles(page);
  await page.getByRole("button", { name: /自动编号/ }).click();
  const previewStarts = () =>
    page.evaluate(() =>
      (window as any).__previewCalls.filter(Number.isInteger),
    );
  await expect.poll(previewStarts).toEqual([1]);
  const start = page.getByLabel("起始值", { exact: true });
  await start.fill("2");
  await page.clock.runFor(250);
  await start.fill("3");
  await page.clock.runFor(250);
  expect(await previewStarts()).toEqual([1]);
  await expect(page.getByRole("button", { name: "执行命名" })).toBeDisabled();
  await page.evaluate(() => (window as any).__releaseFirstPreview());
  await expect(page.locator("tbody")).toContainText("3_image0.png");
  expect(await previewStarts()).toEqual([1, 3]);
  await expect(page.locator("tbody")).not.toContainText("1_image0.png");
  await expect(page.getByRole("button", { name: "执行命名" })).toBeEnabled();
});
