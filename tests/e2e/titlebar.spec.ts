import { test, expect } from "@playwright/test";
import { mockDesktop, openSettings, addFiles } from "./helpers/desktop";

for (const language of ["zh-CN", "en"]) {
  for (const theme of ["light", "dark"]) {
    test(`single titlebar fits the narrow desktop window ${language} ${theme}`, async ({
      page,
    }) => {
      await mockDesktop(page, 0);
      await page.addInitScript(
        ({ language, theme }) => {
          localStorage.setItem("renamer.language", language);
          localStorage.setItem("renamer.theme", theme);
        },
        { language, theme },
      );
      await page.setViewportSize({ width: 760, height: 620 });
      await page.goto("/");
      const header = page.locator(".window-titlebar");
      await expect(header).toHaveCSS("height", "34px");
      await expect(page.locator(".window-controls button")).toHaveCount(3);
      await expect(page.locator(".window-controls")).toHaveCSS(
        "border-left-width",
        "0px",
      );
      await expect(header.getByRole("img")).toHaveCount(0);
      await expect(header).not.toContainText("MRenamer");
      const drag = (await page
        .getByTestId("titlebar-drag-region")
        .boundingBox())!;
      expect(drag.width).toBeGreaterThanOrEqual(80);
      for (const item of await page
        .locator(".header-left, .header-actions, .window-controls button")
        .all()) {
        await expect(item).toBeInViewport();
        const bounds = (await item.boundingBox())!;
        expect(bounds.y).toBeLessThan(34);
        expect(bounds.y + bounds.height).toBeLessThanOrEqual(34);
      }
      const controls = page.getByRole("group", {
        name: language === "zh-CN" ? "窗口控制" : "Window controls",
        exact: true,
      });
      await controls
        .getByRole("button", {
          name: language === "zh-CN" ? "最小化" : "Minimize",
          exact: true,
        })
        .click();
      await expect
        .poll(() => page.evaluate(() => (window as any).__windowCalls))
        .toContain("plugin:window|minimize");
      await controls
        .getByRole("button", {
          name: language === "zh-CN" ? "最大化" : "Maximize",
          exact: true,
        })
        .focus();
      await page.keyboard.press("Enter");
      const restore = controls.getByRole("button", {
        name: language === "zh-CN" ? "还原窗口" : "Restore window",
        exact: true,
      });
      await expect(restore).toBeVisible();
      await restore.focus();
      await page.keyboard.press("Space");
      await expect(
        controls.getByRole("button", {
          name: language === "zh-CN" ? "最大化" : "Maximize",
          exact: true,
        }),
      ).toBeVisible();
      expect(
        await page.evaluate(
          () => document.documentElement.scrollWidth <= innerWidth,
        ),
      ).toBeTruthy();
      await page.screenshot({
        path: `.work/screenshots/titlebar-${language}-${theme}.png`,
      });
    });
  }
}

for (const language of ["zh-CN", "en"]) {
  for (const theme of ["light", "dark"]) {
    test(`macOS reserves native controls without toolbar branding ${language} ${theme}`, async ({
      page,
    }) => {
      await mockDesktop(page, 0, "MacIntel");
      await page.addInitScript(
        ({ language, theme }) => {
          localStorage.setItem("renamer.language", language);
          localStorage.setItem("renamer.theme", theme);
        },
        { language, theme },
      );
      await page.setViewportSize({ width: 760, height: 620 });
      await page.goto("/");
      const header = page.locator(".window-titlebar");
      await expect(header).toHaveAttribute("data-native-controls", "macos");
      await expect(header.locator(".window-controls")).toHaveCount(0);
      await expect(header.getByRole("img")).toHaveCount(0);
      await expect(header).not.toContainText("MRenamer");
      expect(
        (await page.getByRole("menubar").boundingBox())!.x,
      ).toBeGreaterThanOrEqual(80);
      for (const button of await header.locator(".header-actions button").all())
        await expect(button).toBeInViewport();
      const chinese = language === "zh-CN";
      await page
        .getByRole("menuitem", {
          name: chinese ? "关于" : "About",
          exact: true,
        })
        .click();
      await page
        .getByRole("menuitem", {
          name: chinese ? "关于 MRenamer" : "About MRenamer",
          exact: true,
        })
        .click();
      const dialog = page.getByRole("dialog");
      await expect(dialog.getByRole("heading")).toContainText("MRenamer");
      await expect(dialog.locator("img")).toBeVisible();
      expect(
        await dialog
          .locator("img")
          .evaluate(
            (img: HTMLImageElement) => img.complete && img.naturalWidth > 0,
          ),
      ).toBeTruthy();
      await page.evaluate(() =>
        (window as any).__emitWindowEvent("tauri://close-requested", null),
      );
      expect(await page.evaluate(() => (window as any).__destroyCalls)).toBe(1);
      await page.keyboard.press("Escape");
      await expect(dialog).toHaveCount(0);
      await page.screenshot({
        path: `.work/screenshots/macos-toolbar-${language}-${theme}.png`,
      });
      await page.evaluate(() =>
        (window as any).__emitWindowEvent("tauri://close-requested", null),
      );
      await expect
        .poll(() => page.evaluate(() => (window as any).__destroyCalls))
        .toBe(2);
    });
  }
}

test("Linux keeps the app toolbar below the native titlebar", async ({
  page,
}) => {
  await mockDesktop(page, 0, "Linux x86_64");
  await page.setViewportSize({ width: 760, height: 620 });
  await page.goto("/");
  const toolbar = page.locator(".app-header");
  await expect(toolbar).toHaveCSS("height", "34px");
  await expect(toolbar.locator(".window-controls")).toHaveCount(0);
  await expect(toolbar.getByTestId("titlebar-drag-region")).toHaveCount(0);
  const menu = toolbar.getByRole("menubar");
  const actions = toolbar.locator(".header-actions");
  await expect(menu).toBeInViewport();
  await expect(actions).toBeInViewport();
  expect((await menu.boundingBox())!.x).toBe(10);
  const actionBounds = (await actions.boundingBox())!;
  expect(actionBounds.x + actionBounds.width).toBe(750);
  await page.mouse.dblclick(380, 17);
  expect(await page.evaluate(() => (window as any).__windowCalls)).toEqual([]);
  await expect(
    actions.getByRole("button", { name: "执行命名", exact: true }),
  ).toBeDisabled();
  await actions.getByRole("button", { name: "操作记录", exact: true }).focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog", { name: "操作记录" })).toBeVisible();
});

test("Linux native close works with rule presets open", async ({ page }) => {
  await mockDesktop(page, 0, "Linux x86_64");
  await page.goto("/");
  await page.getByRole("button", { name: "预设", exact: true }).click();
  await expect(page.getByRole("dialog", { name: "规则预设" })).toBeVisible();
  await page.evaluate(() =>
    (window as any).__emitWindowEvent("tauri://close-requested", null),
  );
  expect(await page.evaluate(() => (window as any).__destroyCalls)).toBe(1);
});

for (const [os, platform] of [
  ["macOS", "MacIntel"],
  ["Linux", "Linux x86_64"],
]) {
  test(`${os} can close from history after file operations finish`, async ({
    page,
  }) => {
    await mockDesktop(page, 2, platform);
    await page.goto("/");
    await addFiles(page);
    await page.getByRole("button", { name: "自动编号", exact: true }).click();
    await page.getByLabel("起始值", { exact: true }).fill("2");
    const execute = page.getByRole("button", { name: "执行命名", exact: true });
    await expect(execute).toBeEnabled();
    await page.evaluate(() => {
      (window as any).__executeDelay = 1500;
    });
    await execute.click();
    await expect(execute).toBeDisabled();
    await page.getByRole("button", { name: "操作记录", exact: true }).click();
    const history = page.getByRole("dialog", { name: "操作记录" });
    await expect(history).toBeVisible();
    await page.evaluate(() =>
      (window as any).__emitWindowEvent("tauri://close-requested", null),
    );
    expect(await page.evaluate(() => (window as any).__destroyCalls)).toBe(0);
    await expect(page.locator(".status-bar")).toContainText("已重命名2项");
    await expect(history).toBeVisible();
    await page.evaluate(() =>
      (window as any).__emitWindowEvent("tauri://close-requested", null),
    );
    await expect
      .poll(() => page.evaluate(() => (window as any).__destroyCalls))
      .toBe(1);
  });
}

test("Windows titlebar can close the app with history open", async ({
  page,
}) => {
  await mockDesktop(page, 0);
  await page.setViewportSize({ width: 760, height: 620 });
  await page.goto("/");
  const opener = page.getByRole("button", { name: "操作记录", exact: true });
  const history = page.getByRole("dialog", { name: "操作记录" });
  const dialogClose = history.getByRole("button", {
    name: "关闭",
    exact: true,
  });
  await opener.click();
  await expect(history).toBeVisible();
  await expect(dialogClose).toBeFocused();
  await page
    .locator('[data-slot="dialog-overlay"]')
    .click({ position: { x: 24, y: 100 } });
  await expect(history).toHaveCount(0);
  await expect(opener).toBeFocused();
  await opener.press("Enter");
  await expect(history).toBeVisible();
  const controls = page.locator(".window-controls");
  await expect(controls.locator('button[title="最大化"]')).toBeDisabled();
  const close = controls.locator('button[title="关闭"]');
  await expect(close).toBeEnabled();
  await close.click();
  expect(await page.evaluate(() => (window as any).__closeCalls)).toBe(1);
  await expect(history).toBeVisible();
  await page.evaluate(() =>
    (window as any).__emitWindowEvent("tauri://close-requested", null),
  );
  expect(await page.evaluate(() => (window as any).__destroyCalls)).toBe(1);
});

test("Windows titlebar can close the app with rule presets open", async ({
  page,
}) => {
  await mockDesktop(page, 0);
  await page.setViewportSize({ width: 760, height: 620 });
  await page.goto("/");
  const presets = page.getByRole("button", { name: "预设", exact: true });
  const dialog = page.getByRole("dialog", { name: "规则预设" });
  const dialogClose = dialog.getByRole("button", { name: "关闭", exact: true });
  await presets.click();
  await expect(dialogClose).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(dialogClose).toBeFocused();
  await page.locator('[data-slot="dialog-overlay"]').click({
    position: { x: 24, y: 100 },
  });
  await expect(dialog).toHaveCount(0);
  await expect(presets).toBeFocused();
  await presets.press("Enter");
  await expect(dialog).toBeVisible();

  const close = page.locator('.window-controls button[title="关闭"]');
  await expect(close).toBeEnabled();
  await close.click();
  expect(await page.evaluate(() => (window as any).__closeCalls)).toBe(1);
  await expect(dialog).toBeVisible();
  await page.evaluate(() =>
    (window as any).__emitWindowEvent("tauri://close-requested", null),
  );
  expect(await page.evaluate(() => (window as any).__destroyCalls)).toBe(1);
});

test("dragging is confined to noninteractive titlebar areas and follows native window state", async ({
  page,
}) => {
  await mockDesktop(page, 0);
  await page.goto("/");
  const drag = page.getByTestId("titlebar-drag-region");
  await drag.click({ button: "right" });
  expect(await page.evaluate(() => (window as any).__windowCalls)).toEqual([]);
  await drag.click();
  await expect
    .poll(() => page.evaluate(() => (window as any).__windowCalls))
    .toContain("plugin:window|start_dragging");
  await drag.dblclick();
  await expect(
    page.getByRole("button", { name: "还原窗口", exact: true }),
  ).toBeVisible();
  await page.evaluate(() => {
    (window as any).__maximized = false;
    (window as any).__emitWindowEvent("tauri://resize", {
      width: 1000,
      height: 700,
    });
    (window as any).__emitWindowEvent("tauri://blur", false);
  });
  await expect(
    page.getByRole("button", { name: "最大化", exact: true }),
  ).toBeVisible();
  await expect(page.locator(".window-titlebar")).toHaveAttribute(
    "data-focused",
    "false",
  );
  await page.evaluate(() => {
    (window as any).__windowCalls = [];
  });
  await page.getByRole("menuitem", { name: "文件", exact: true }).click();
  await expect(
    page.getByRole("menu", { name: "文件", exact: true }),
  ).toBeFocused();
  expect(await page.evaluate(() => (window as any).__windowCalls)).toEqual([]);
  await page.keyboard.press("Escape");
  await expect(
    page.getByRole("menu", { name: "文件", exact: true }),
  ).toHaveCount(0);
  await page.getByRole("button", { name: "关闭", exact: true }).click();
  await expect
    .poll(() => page.evaluate(() => (window as any).__closeCalls))
    .toBe(1);
});

test("modal dialogs detach the native snap target until they close", async ({
  page,
}) => {
  await mockDesktop(page, 0);
  await page.goto("/");
  await expect(page.locator("#window-maximize")).toBeVisible();
  await page.getByRole("menuitem", { name: "关于", exact: true }).click();
  await page
    .getByRole("menuitem", { name: "关于 MRenamer", exact: true })
    .click();
  await expect(page.getByRole("dialog")).toBeVisible();
  await expect(page.locator("#window-maximize")).toHaveCount(0);
  await expect(page.locator(".window-controls button").nth(1)).toBeDisabled();
  await page
    .getByRole("dialog")
    .getByRole("button", { name: "关闭", exact: true })
    .click();
  await expect(page.locator("#window-maximize")).toBeVisible();
  await page.getByRole("button", { name: "操作记录", exact: true }).click();
  await expect(page.locator("#window-maximize")).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(page.locator("#window-maximize")).toBeVisible();
});

test("settings modal disables the titlebar snap target and keeps variables separate", async ({
  page,
}) => {
  await mockDesktop(page, 0);
  await page.goto("/");
  const settings = await openSettings(page);
  await expect(settings.locator("#window-maximize")).toHaveCount(0);
  await expect(
    settings.locator(".window-controls button").first(),
  ).toBeDisabled();
  await expect(
    settings.getByRole("heading", { name: "设置", exact: true }),
  ).toHaveCSS("font-size", "13px");
  await expect(
    settings.getByRole("button", { name: "可用变量", exact: true }),
  ).toHaveCount(0);
  await settings.screenshot({
    path: ".work/screenshots/titlebar-settings.png",
  });
  await settings.getByRole("button", { name: "关闭", exact: true }).click();
  await expect(settings.getByRole("dialog")).toHaveCount(0);
  await expect(settings.locator("#window-maximize")).toBeVisible();
});

test("window failures use the existing translated status error", async ({
  page,
}) => {
  await mockDesktop(page, 0);
  await page.goto("/");
  await page.evaluate(() => {
    (window as any).__windowError = true;
  });
  await page.getByRole("button", { name: "最小化", exact: true }).click();
  await expect(page.locator(".status-error")).toContainText("无法操作窗口");
  await expect(
    page.getByRole("button", { name: "最大化", exact: true }),
  ).toBeEnabled();
});
