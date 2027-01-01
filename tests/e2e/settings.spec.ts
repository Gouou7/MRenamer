import { test, expect } from "@playwright/test";
import { addFiles, mockDesktop, openSettings } from "./helpers/desktop";

test("settings stays in the main window and preserves the workspace", async ({
  page,
  context,
}) => {
  await mockDesktop(page, 2);
  await page.goto("/");
  await addFiles(page);
  await page.getByRole("button", { name: "自动编号", exact: true }).click();
  await expect(page.locator("tbody")).toContainText("1_image0.png");
  await openSettings(page);
  const dialog = page.getByRole("dialog");
  const close = dialog.getByRole("button", { name: "关闭", exact: true });
  await expect(close).toHaveText("");
  await expect(close.locator("svg")).toHaveCount(1);
  await expect(close).toHaveClass(/bg-secondary/);
  expect(context.pages()).toHaveLength(1);
  expect(await page.evaluate(() => (window as any).__settingsOpenCalls)).toBe(
    0,
  );
  await expect(dialog.getByRole("tab")).toHaveCount(0);
  await expect(
    dialog.getByRole("button", { name: /^(恢复默认设置|重置界面布局)$/ }),
  ).toHaveCount(0);
  for (const name of ["通用", "添加偏好"])
    await expect(
      dialog.getByRole("group", { name, exact: true }),
    ).toBeVisible();
  await expect(
    dialog.getByRole("button", { name: "可用变量", exact: true }),
  ).toHaveCount(0);
  await dialog
    .getByRole("combobox", { name: "外观", exact: true })
    .selectOption("dark");
  await expect(page.locator("html")).toHaveClass(/dark/);
  await dialog
    .getByRole("combobox", { name: "语言", exact: true })
    .selectOption("en");
  await expect(
    page.getByRole("dialog", { name: "Settings", exact: true }),
  ).toBeVisible();
  await dialog.getByRole("button", { name: "Close", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.locator("[data-settings-entry]")).toBeFocused();
  await expect(page.getByTestId("rule-item")).toHaveCount(1);
  await expect(page.locator("tbody")).toContainText("1_image0.png");
  await openSettings(page, false);
  await expect(
    page.getByRole("combobox", { name: "Appearance", exact: true }),
  ).toHaveValue("dark");
  await page.keyboard.press("Escape");
  await page.reload();
  await expect(page.locator("html")).toHaveClass(/dark/);
  await expect(
    page.getByRole("menuitem", { name: "Edit", exact: true }),
  ).toBeVisible();
});

test("folder contents preferences persist and only affect the contents action", async ({
  page,
}) => {
  await mockDesktop(page, 2);
  await page.goto("/");
  await openSettings(page);
  await expect(
    page.getByRole("checkbox", { name: "包含文件", exact: true }),
  ).toBeChecked();
  await expect(
    page.getByRole("checkbox", { name: "包含文件夹", exact: true }),
  ).toBeChecked();
  await page
    .getByRole("checkbox", { name: "包含文件夹", exact: true })
    .uncheck();
  await page.getByRole("checkbox", { name: "递归", exact: true }).check();
  await page.keyboard.press("Escape");
  await addFiles(page);
  await expect
    .poll(() => page.evaluate(() => (window as any).__scanCalls.at(-1)))
    .toMatchObject({
      command: "scan_entries",
      contents: false,
      recursive: false,
    });
  await page.getByRole("menuitem", { name: "文件", exact: true }).click();
  await page
    .getByRole("menuitem", { name: "添加重命名文件夹", exact: true })
    .click();
  await expect
    .poll(() => page.evaluate(() => (window as any).__scanCalls.at(-1)))
    .toMatchObject({
      command: "scan_entries",
      contents: false,
      recursive: false,
    });
  await page.getByRole("menuitem", { name: "文件", exact: true }).click();
  await page
    .getByRole("menuitem", { name: "添加文件夹内项目", exact: true })
    .click();
  await expect
    .poll(() => page.evaluate(() => (window as any).__scanCalls.at(-1)))
    .toMatchObject({
      command: "scan_folder_contents",
      includeFiles: true,
      includeFolders: false,
      recursive: true,
    });
  await page.reload();
  await openSettings(page);
  await expect(
    page.getByRole("checkbox", { name: "包含文件", exact: true }),
  ).toBeChecked();
  await expect(
    page.getByRole("checkbox", { name: "包含文件夹", exact: true }),
  ).not.toBeChecked();
  await expect(
    page.getByRole("checkbox", { name: "递归", exact: true }),
  ).toBeChecked();
});

for (const language of ["zh-CN", "en"]) {
  for (const theme of ["light", "dark"]) {
    test(`settings align labels and selects at 760px ${language} ${theme}`, async ({
      page,
    }) => {
      await page.addInitScript(
        ({ language, theme }) => {
          localStorage.setItem("renamer.language", language);
          localStorage.setItem("renamer.theme", theme);
        },
        { language, theme },
      );
      await page.setViewportSize({ width: 760, height: 620 });
      await page.goto("/");
      const zh = language === "zh-CN";
      await openSettings(page, zh);
      const dialog = page.getByRole("dialog");
      await dialog.evaluate((el) =>
        Promise.all(el.getAnimations().map((animation) => animation.finished)),
      );
      await expect(dialog.getByRole("tablist")).toHaveCount(0);
      await expect(dialog.locator('[data-slot="dialog-title"]')).toHaveCSS(
        "font-size",
        "13px",
      );
      await expect(dialog.locator(".variable-definitions dt")).toHaveCount(0);
      for (const label of await dialog
        .locator('[data-slot="field-label"]')
        .all())
        await expect(label).toHaveCSS("font-size", "12px");
      for (const desc of await dialog
        .locator('[data-slot="field-description"], .settings-preference-label')
        .all())
        await expect(desc).toHaveCSS("font-size", "11px");
      const selectRows = dialog
        .locator('[data-slot="field"]')
        .filter({ has: page.getByRole("combobox") });
      await expect(selectRows).toHaveCount(3);
      for (const row of await selectRows.all()) {
        const select = row.getByRole("combobox");
        await expect(select).toHaveCSS("font-size", "12px");
        const input = (await select.boundingBox())!;
        const label = (await row.locator("label").boundingBox())!;
        expect(label.x + label.width).toBeLessThan(input.x);
        expect(label.y + label.height / 2).toBeCloseTo(
          input.y + input.height / 2,
          0,
        );
      }
      const appearance = dialog.getByRole("combobox").first();
      // Native option navigation is OS-owned. Verify keyboard traversal
      // separately from choosing a value through Playwright's native select API.
      await appearance.focus();
      await expect(appearance).toBeFocused();
      await appearance.press("Tab");
      await expect(dialog.getByRole("combobox").nth(1)).toBeFocused();
      await appearance.selectOption("system");
      await expect(dialog.getByRole("combobox").first()).toHaveValue("system");
      await dialog.getByRole("combobox").first().selectOption(theme);
      await expect(page.locator("html")).toHaveClass(
        theme === "dark" ? /dark/ : /^$/,
      );
      await expect(dialog).toBeVisible();
      await page.screenshot({
        path: `.work/screenshots/settings-dialog-${language}-${theme}.png`,
      });
      const bounds = (await dialog.boundingBox())!;
      expect(bounds.y).toBeGreaterThanOrEqual(0);
      expect(bounds.y + bounds.height).toBeLessThanOrEqual(620);
      await page.keyboard.press("Escape");
      await expect(dialog).toHaveCount(0);
      await expect(page.locator("[data-settings-entry]")).toBeFocused();
    });
  }
}

test("failed preference writes are reported inside settings", async ({
  page,
}) => {
  await page.goto("/");
  await openSettings(page);
  await page.evaluate(() => {
    const original = Storage.prototype.setItem;
    Storage.prototype.setItem = function (key, value) {
      if (key === "renamer.theme") throw new Error("Storage unavailable");
      return original.call(this, key, value);
    };
  });
  await page
    .getByRole("combobox", { name: "外观", exact: true })
    .selectOption("dark");
  await expect(page.getByRole("dialog").getByRole("alert")).toContainText(
    "无法保存设置",
  );
  await expect(
    page.getByRole("combobox", { name: "外观", exact: true }),
  ).toHaveValue("system");
});

test("language follows the system by default and after an explicit override", async ({
  page,
}) => {
  await page.goto("/");
  await openSettings(page);
  const language = page.getByRole("combobox", { name: "语言", exact: true });
  await expect(language).toHaveValue("system");
  await language.selectOption("en");
  await expect(
    page.getByRole("dialog", { name: "Settings", exact: true }),
  ).toBeVisible();
  await page
    .getByRole("combobox", { name: "Language", exact: true })
    .selectOption("system");
  await expect(language).toHaveValue("system");
  await page.evaluate(() => {
    Object.defineProperty(navigator, "language", {
      configurable: true,
      value: "en-US",
    });
    window.dispatchEvent(new Event("languagechange"));
  });
  await expect(
    page.getByRole("dialog", { name: "Settings", exact: true }),
  ).toBeVisible();
  expect(
    await page.evaluate(() => localStorage.getItem("renamer.language")),
  ).toBe("system");
  await page.reload();
  await openSettings(page);
  await expect(language).toHaveValue("system");
});

test("Command+, opens settings on macOS and media description has no semicolon", async ({
  page,
}) => {
  await mockDesktop(page, 0, "MacIntel");
  await page.goto("/");
  await page.getByRole("menuitem", { name: "编辑", exact: true }).click();
  await expect(
    page.getByRole("menuitem", { name: "设置", exact: true }),
  ).toContainText("⌘,");
  await page.keyboard.press("Escape");
  await page.keyboard.press("Meta+,");
  const dialog = page.getByRole("dialog", { name: "设置", exact: true });
  await expect(dialog).toBeVisible();
  const mediaDesc = dialog.locator("#video-time-local-description");
  await expect(mediaDesc).toContainText("，");
  const text = (await mediaDesc.textContent()) ?? "";
  expect(text).not.toContain("；");
  expect(text).not.toContain(";");
});

for (const platform of ["Win32", "Linux x86_64"]) {
  test(`Ctrl+, opens settings on ${platform}`, async ({ page }) => {
    await mockDesktop(page, 0, platform);
    await page.goto("/");
    await page.getByRole("menuitem", { name: "编辑", exact: true }).click();
    await expect(
      page.getByRole("menuitem", { name: "设置", exact: true }),
    ).toContainText("Ctrl+,");
    await page.keyboard.press("Escape");
    await page.keyboard.press("Meta+,");
    await expect(
      page.getByRole("dialog", { name: "设置", exact: true }),
    ).toHaveCount(0);
    await page.keyboard.press("Control+,");
    await expect(
      page.getByRole("dialog", { name: "设置", exact: true }),
    ).toBeVisible();
  });
}
