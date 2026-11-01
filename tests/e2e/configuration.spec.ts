import { test, expect } from "@playwright/test";
import { mockDesktop, openSettings, addFiles } from "./helpers/desktop";

test("native settings load without access to legacy WebView storage", async ({
  page,
}) => {
  await mockDesktop(page, 0);
  await page.addInitScript(() => {
    localStorage.setItem("renamer.theme", "light");
    localStorage.setItem(
      "__mockNativeConfiguration",
      JSON.stringify({
        settings: { "renamer.theme": "dark", "renamer.language": "en" },
        uiState: {},
        issues: [],
      }),
    );
    const original = Storage.prototype.getItem;
    Storage.prototype.getItem = function (key) {
      if (key !== "__mockNativeConfiguration")
        throw new Error("Legacy storage unavailable");
      return original.call(this, key);
    };
  });
  await page.goto("/");
  await expect(page.locator("html")).toHaveClass(/dark/);
  await expect(
    page.getByRole("menuitem", { name: "Edit", exact: true }),
  ).toBeVisible();
});

test("rapid native preference changes do not overwrite each other", async ({
  page,
}) => {
  await mockDesktop(page, 0);
  await page.goto("/");
  const settings = await openSettings(page);
  await page.evaluate(() => {
    (window as any).__configurationSaveDelay = 150;
  });
  await settings.getByRole("combobox").first().selectOption("dark");
  await settings.getByRole("combobox").nth(1).selectOption("en");
  await expect(page.locator("html")).toHaveClass(/dark/);
  await expect(
    settings.getByRole("combobox", { name: "Language", exact: true }),
  ).toHaveValue("en");
  await page.reload();
  await expect(page.locator("html")).toHaveClass(/dark/);
  await expect(
    page.getByRole("menuitem", { name: "Edit", exact: true }),
  ).toBeVisible();
});

test("native close flushes a pending layout save", async ({ page }) => {
  await mockDesktop(page, 0);
  await page.goto("/");
  const box = (await page
    .locator("[role=separator][aria-orientation=vertical]")
    .first()
    .boundingBox())!;
  await page.mouse.move(box.x + 1, box.y + 70);
  await page.mouse.down();
  await page.mouse.move(box.x + 30, box.y + 70, { steps: 2 });
  await page.mouse.up();
  await page.evaluate(() =>
    (window as any).__emitWindowEvent("tauri://close-requested", null),
  );
  expect(await page.evaluate(() => (window as any).__destroyCalls)).toBe(1);
  const saved = await page.evaluate(
    () =>
      JSON.parse(localStorage.getItem("__mockNativeConfiguration")!).uiState,
  );
  expect(saved["mrenamer.sidebar-widths"]).toBeTruthy();
});

test("native settings migrate once and remain independent of legacy WebView values", async ({
  page,
}) => {
  await mockDesktop(page, 0);
  await page.addInitScript(() => {
    localStorage.setItem("renamer.theme", "dark");
    localStorage.setItem("renamer.language", "en");
  });
  await page.goto("/");
  let settings = await openSettings(page, false);
  await expect(
    settings.getByRole("combobox", { name: "Appearance", exact: true }),
  ).toHaveValue("dark");
  await settings
    .getByRole("combobox", { name: "Appearance", exact: true })
    .selectOption("light");
  await expect(page.locator("html")).not.toHaveClass(/dark/);
  expect(await page.evaluate(() => localStorage.getItem("renamer.theme"))).toBe(
    "dark",
  );
  await page.reload();
  settings = await openSettings(page, false);
  await expect(
    settings.getByRole("combobox", { name: "Appearance", exact: true }),
  ).toHaveValue("light");
  await settings
    .getByRole("button", { name: "Restore default settings", exact: true })
    .click();
  await expect(settings.getByRole("combobox").first()).toHaveValue("system");
  await page.reload();
  settings = await openSettings(page);
  await expect(settings.getByRole("combobox").first()).toHaveValue("system");
  await expect(settings.getByRole("combobox").nth(1)).toHaveValue("system");
});

test("failed native writes are visible and later changes can retry", async ({
  page,
}) => {
  await mockDesktop(page, 0);
  await page.goto("/");
  const settings = await openSettings(page);
  await page.evaluate(() => {
    (window as any).__configurationSaveError = {
      code: "configurationSave",
      detail: "fixture disk full",
    };
  });
  await settings.getByRole("combobox").first().selectOption("dark");
  await expect(settings.getByRole("alert")).toContainText("无法保存设置");
  await expect(settings.getByRole("combobox").first()).toHaveValue("system");
  await page.evaluate(() => {
    (window as any).__configurationSaveError = null;
  });
  await settings.getByRole("combobox").first().selectOption("dark");
  await expect(settings.getByRole("combobox").first()).toHaveValue("dark");
  await page.reload();
  await expect(page.locator("html")).toHaveClass(/dark/);
});

test("failed loading cannot silently save defaults over existing native configuration", async ({
  page,
}) => {
  await mockDesktop(page, 0);
  await page.addInitScript(() => {
    (window as any).__configurationLoadError = {
      code: "configurationVersion",
      detail: "fixture newer version",
    };
  });
  await page.goto("/");
  await expect(page.locator(".status-error")).toContainText("配置来自较新版本");
  const settings = await openSettings(page);
  await settings.getByRole("combobox").first().selectOption("dark");
  await expect(settings.getByRole("alert")).toContainText("无法保存设置");
  expect(
    await page.evaluate(() =>
      localStorage.getItem("__mockNativeConfiguration"),
    ),
  ).toBeNull();
});

test("native layout persists across widths and reopening and reset preserves workspace", async ({
  page,
  context,
}) => {
  await mockDesktop(page, 2);
  await page.goto("/");
  await addFiles(page);
  await page.getByRole("button", { name: "自动编号", exact: true }).click();
  const separator = page
    .locator("[role=separator][aria-orientation=vertical]")
    .first();
  const box = (await separator.boundingBox())!;
  await page.mouse.move(box.x + 1, box.y + 70);
  await page.mouse.down();
  await page.mouse.move(box.x + 30, box.y + 70, { steps: 8 });
  await page.mouse.up();
  const width = await page
    .locator("#library")
    .evaluate((element) => element.getBoundingClientRect().width);
  await expect
    .poll(() =>
      page.evaluate(
        () =>
          JSON.parse(localStorage.getItem("__mockNativeConfiguration")!)
            .uiState["mrenamer.sidebar-widths"],
      ),
    )
    .toBeTruthy();
  await page.setViewportSize({ width: 760, height: 680 });
  await page.close();
  const reopened = await context.newPage();
  await reopened.goto("/");
  await expect
    .poll(() =>
      reopened
        .locator("#library")
        .evaluate((element) => element.getBoundingClientRect().width),
    )
    .toBeCloseTo(width, 0);
  await addFiles(reopened);
  await reopened.getByRole("button", { name: "自动编号", exact: true }).click();
  const settings = await openSettings(reopened);
  await settings
    .getByRole("button", { name: "重置界面布局", exact: true })
    .click();
  await expect
    .poll(() =>
      reopened.evaluate(
        () =>
          JSON.parse(localStorage.getItem("__mockNativeConfiguration")!)
            .uiState,
      ),
    )
    .toEqual({});
  await settings.getByRole("button", { name: "关闭", exact: true }).click();
  await expect(reopened.getByTestId("rule-item")).toHaveCount(1);
  await expect(reopened.locator("tbody tr")).toHaveCount(2);
  await expect
    .poll(() =>
      reopened
        .locator("#library")
        .evaluate((element) => element.getBoundingClientRect().width),
    )
    .toBeCloseTo(200, 0);
  await reopened.getByRole("button", { name: "删除规则", exact: true }).click();
  await reopened.reload();
  await expect
    .poll(() =>
      reopened
        .locator("#library")
        .evaluate((element) => element.getBoundingClientRect().width),
    )
    .toBeCloseTo(200, 0);
});
