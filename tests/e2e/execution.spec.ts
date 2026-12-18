import { test, expect, type Page } from "@playwright/test";
import { mockDesktop, addFiles } from "./helpers/desktop";

async function prepare(page: Page) {
  await mockDesktop(page, 2);
  await page.goto("/");
  await addFiles(page);
  await page.getByRole("button", { name: "自动编号", exact: true }).click();
  const execute = page.getByRole("button", { name: "执行命名", exact: true });
  await expect(execute).toBeEnabled();
  return execute;
}

test("execute uses the current plan once, refreshes target paths and can be undone", async ({
  page,
}) => {
  const execute = await prepare(page);
  const revision = await page.evaluate(
    () => (window as any).__previewRequests.at(-1).revision,
  );
  await page.evaluate(() => {
    (window as any).__executeDelay = 500;
  });
  await execute.dblclick();
  await expect(execute).toBeDisabled();
  await expect(page.locator(".status-bar")).toContainText("已重命名2项");
  expect(await page.evaluate(() => (window as any).__executeCalls)).toEqual([
    `plan-${revision}`,
  ]);
  expect(
    await page.evaluate(() => (window as any).__scanCalls.at(-1).paths),
  ).toEqual(["/fixtures/1_image0.png", "/fixtures/1_image1.png"]);
  await expect(page.locator("tbody")).toContainText("1_image0.png");
  await expect(
    page.getByRole("checkbox", { name: "选择对象", exact: true }).first(),
  ).not.toBeChecked();
  await expect(page.getByTestId("rule-item")).toHaveCount(1);
  await page.getByRole("button", { name: "操作记录", exact: true }).click();
  const drawer = page.getByRole("dialog");
  await drawer.getByRole("button", { name: "撤销命名", exact: true }).click();
  await expect
    .poll(() => page.evaluate(() => (window as any).__undoCalls))
    .toEqual(["operation-1"]);
  await expect(
    drawer.getByRole("button", { name: "撤销命名", exact: true }),
  ).toHaveCount(0);
  await drawer.getByRole("button", { name: "关闭", exact: true }).click();
  await expect(page.locator(".status-bar")).toContainText("已恢复2项");
  await expect(page.locator("tbody tr")).toHaveCount(0);
});

test("a refresh error preserves completed history and removes stale paths", async ({
  page,
}) => {
  const execute = await prepare(page);
  await page.evaluate(() => {
    (window as any).__rescanError = {
      code: "io",
      detail: "fixture access denied",
    };
  });
  await execute.click();
  await expect(page.locator(".status-error")).toContainText(
    "重命名已完成 列表刷新失败",
  );
  await expect(page.locator("tbody tr")).toHaveCount(0);
  await expect(execute).toBeDisabled();
  expect(
    await page.evaluate(() => (window as any).__historyEntries[0].status),
  ).toBe("completed");
  await page.getByRole("button", { name: "操作记录", exact: true }).click();
  await page
    .getByRole("dialog")
    .getByRole("button", { name: "撤销命名", exact: true })
    .click();
  await expect
    .poll(() => page.evaluate(() => (window as any).__historyEntries[0].status))
    .toBe("undone");
});

test("a partial execution refreshes both successful and unchanged names", async ({
  page,
}) => {
  const execute = await prepare(page);
  await page.evaluate(() => {
    (window as any).__executeFailedRow = 1;
  });
  await execute.click();
  await expect(page.locator(".status-error")).toContainText(
    "已重命名1项 1项保留原名称",
  );
  await expect(page.locator("tbody")).toContainText("/fixtures/1_image0.png");
  await expect(page.locator("tbody")).toContainText("/fixtures/image1.png");
  expect(
    await page.evaluate(() => (window as any).__scanCalls.at(-1).paths),
  ).toEqual(["/fixtures/1_image0.png", "/fixtures/image1.png"]);
});

test("a rolled back execution keeps the original list and releases the busy state", async ({
  page,
}) => {
  const execute = await prepare(page);
  await page.evaluate(() => {
    (window as any).__executeError = { code: "rolledBack", detail: "fixture" };
  });
  await execute.click();
  await expect(page.locator(".status-error")).toContainText("已恢复原名称");
  await expect(page.locator("tbody")).toContainText("/fixtures/image0.png");
  expect(await page.evaluate(() => (window as any).__scanCalls.length)).toBe(1);
  await expect(execute).toBeEnabled();
  await page.evaluate(() => {
    (window as any).__executeError = null;
  });
  await execute.click();
  await expect(page.locator(".status-bar")).toContainText("已重命名2项");
});

test("an unfinished execution blocks renaming until recovery completes", async ({
  page,
}) => {
  const execute = await prepare(page);
  await page.evaluate(() => {
    (window as any).__executeError = {
      code: "recoveryRequired",
      detail: "fixture",
    };
  });
  await execute.click();
  const recover = page
    .locator(".status-bar")
    .getByRole("button", { name: "恢复操作", exact: true });
  await expect(recover).toBeEnabled();
  await expect(execute).toBeDisabled();
  await recover.click();
  await expect(recover).toHaveCount(0);
  await expect(page.locator(".status-bar")).toContainText("已恢复2项");
  expect(await page.evaluate(() => (window as any).__undoCalls)).toEqual([
    "operation-1",
  ]);
});
