import { test, expect } from "@playwright/test";
import { addFiles, mockDesktop, openSettings } from "./helpers/desktop";

for (const language of ["zh-CN", "en"]) {
  for (const theme of ["light", "dark"]) {
    test(`history dialog scrolls and restores focus ${language} ${theme}`, async ({
      page,
    }) => {
      await mockDesktop(page, 0);
      await page.addInitScript(
        ({ language, theme }) => {
          localStorage.setItem("renamer.language", language);
          localStorage.setItem("renamer.theme", theme);
          (window as any).__historyEntries = Array.from(
            { length: 60 },
            (_, index) => ({
              id: `history-${index}`,
              created: 1700000000 - index,
              status: "completed",
              count: index + 1,
              detail: `Operation detail ${index}`,
              pendingPaths: [],
            }),
          );
        },
        { language, theme },
      );
      await page.setViewportSize({ width: 760, height: 620 });
      await page.goto("/");
      const zh = language === "zh-CN";
      const opener = page.getByRole("button", {
        name: zh ? "操作记录" : "History",
        exact: true,
      });
      await opener.click();
      const dialog = page.getByRole("dialog", {
        name: zh ? "操作记录" : "History",
        exact: true,
      });
      await expect(
        page.locator('[data-slot="drawer-swipe-handle"]'),
      ).toHaveCount(0);
      const title = dialog.locator('[data-slot="dialog-title"]');
      await expect(title).toHaveCSS("font-size", "13px");
      await expect(title).toHaveCSS("user-select", "none");
      await expect(dialog.locator(".history-item")).toHaveCount(60);
      await expect(
        dialog.getByRole("button", {
          name: zh ? "删除记录" : "Delete record",
          exact: true,
        }),
      ).toHaveCount(60);
      const firstRecord = dialog.locator(".history-item").first();
      const undo = firstRecord.getByRole("button", {
        name: zh ? "撤销命名" : "Undo rename",
        exact: true,
      });
      const deleteRecord = firstRecord.getByRole("button", {
        name: zh ? "删除记录" : "Delete record",
        exact: true,
      });
      await expect(firstRecord).toContainText(zh ? "1 项" : "1 item");
      await expect(undo).toHaveText(zh ? "撤销命名" : "Undo rename");
      await expect(deleteRecord).toHaveText(zh ? "删除记录" : "Delete record");
      await expect(undo.locator('svg[data-icon="inline-start"]')).toHaveCount(
        1,
      );
      await expect(
        deleteRecord.locator('svg[data-icon="inline-start"]'),
      ).toHaveCount(1);
      await expect(undo).toHaveClass(/(?:^|\s)bg-primary(?:\s|$)/);
      const [badge, time, undoBounds, deleteBounds] =
        await firstRecord.evaluate((record) =>
          Array.from(
            record.querySelectorAll('[data-slot="badge"], time, button'),
            (el) => el.getBoundingClientRect().toJSON(),
          ),
        );
      expect(time.left).toBeGreaterThan(badge.right);
      expect(time.top + time.height / 2).toBeCloseTo(
        badge.top + badge.height / 2,
        0,
      );
      expect(undoBounds.top).toBeGreaterThanOrEqual(time.bottom);
      expect(deleteBounds.left).toBeGreaterThan(undoBounds.right);
      expect(deleteBounds.top).toBeCloseTo(undoBounds.top, 0);
      await undo.focus();
      await page.keyboard.press("Tab");
      await expect(deleteRecord).toBeFocused();
      const close = dialog.getByRole("button", {
        name: zh ? "关闭" : "Close",
        exact: true,
      });
      await expect(close).toHaveText("");
      await expect(close.locator("svg")).toHaveCount(1);
      await expect(close).toHaveClass(/bg-secondary/);
      await dialog
        .locator(".history-item")
        .first()
        .getByText(zh ? "详细信息" : "Details", { exact: true })
        .click();
      await expect(dialog.locator("pre").first()).toHaveText(
        "Operation detail 0",
      );
      await expect(dialog.locator("pre").first()).toHaveCSS(
        "user-select",
        "text",
      );
      await dialog.locator(".history-item").last().scrollIntoViewIfNeeded();
      await expect(dialog.locator(".history-item").last()).toBeInViewport();
      await expect(dialog).toBeVisible();
      const bounds = (await dialog.boundingBox())!;
      expect(bounds.x).toBeGreaterThan(0);
      expect(bounds.width).toBeLessThanOrEqual(480);
      expect(bounds.y).toBeGreaterThan(0);
      expect(bounds.y + bounds.height).toBeLessThan(620);
      await page.screenshot({
        path: `.work/screenshots/history-dialog-${language}-${theme}.png`,
      });
      await page.keyboard.press("Escape");
      await expect(dialog).toHaveCount(0);
      await expect(opener).toBeFocused();
      await expect(page.locator("#window-maximize")).toBeVisible();
    });
  }
}

test("history undo still uses the backend command and refreshes the records", async ({
  page,
}) => {
  await mockDesktop(page, 0);
  await page.addInitScript(() => {
    (window as any).__historyEntries = [
      {
        id: "operation",
        created: 1700000000,
        status: "completed",
        count: 3,
        detail: "",
        pendingPaths: [],
      },
    ];
  });
  await page.goto("/");
  await page.getByRole("button", { name: "操作记录", exact: true }).click();
  const drawer = page.getByRole("dialog");
  await drawer.getByRole("button", { name: "撤销命名", exact: true }).click();
  await expect
    .poll(() => page.evaluate(() => (window as any).__undoCalls))
    .toEqual(["operation"]);
  await expect(
    drawer.getByRole("button", { name: "撤销命名", exact: true }),
  ).toHaveCount(0);
  await drawer.getByRole("button", { name: "关闭", exact: true }).click();
  await expect(page.locator(".status-bar")).toContainText("已恢复3项");
});

for (const theme of ["light", "dark"]) {
  test(`all dialogs use dimmed unblurred overlay and frosted blurred surface ${theme}`, async ({
    page,
  }) => {
    await mockDesktop(page, 0);
    await page.addInitScript((theme) => {
      localStorage.setItem("renamer.language", "zh-CN");
      localStorage.setItem("renamer.theme", theme);
    }, theme);
    await page.setViewportSize({ width: 760, height: 620 });
    await page.goto("/");

    const parseRgba = (color: string) => {
      const m = color.match(
        /rgba?\(\s*([\d.]+)[,\s]+([\d.]+)[,\s]+([\d.]+)(?:[,\s/]+([\d.]+))?\s*\)/,
      );
      if (!m) return { r: -1, g: -1, b: -1, a: 1 };
      return {
        r: Number(m[1]),
        g: Number(m[2]),
        b: Number(m[3]),
        a: m[4] === undefined ? 1 : Number(m[4]),
      };
    };

    const assertDialogTreatment = async () => {
      const overlay = page.locator('[data-slot="dialog-overlay"]');
      const content = page.locator('[data-slot="dialog-content"]');
      await expect(overlay).toBeVisible();
      await expect(content).toBeVisible();
      const styles = await page.evaluate(() => {
        const ov = document.querySelector('[data-slot="dialog-overlay"]')!;
        const ct = document.querySelector('[data-slot="dialog-content"]')!;
        const ovStyle = getComputedStyle(ov);
        const ctStyle = getComputedStyle(ct);
        return {
          overlayBg: ovStyle.backgroundColor,
          overlayBackdrop: ovStyle.backdropFilter,
          contentBg: ctStyle.backgroundColor,
          contentBackdrop: ctStyle.backdropFilter,
        };
      });
      expect(styles.overlayBackdrop).toBe("none");
      const ovColor = parseRgba(styles.overlayBg);
      expect(ovColor.r).toBe(0);
      expect(ovColor.g).toBe(0);
      expect(ovColor.b).toBe(0);
      expect(ovColor.a).toBeGreaterThan(0.25);
      expect(styles.contentBackdrop).toMatch(/blur\(/);
      const ctColor = parseRgba(styles.contentBg);
      expect(ctColor.a).toBeGreaterThan(0);
      expect(ctColor.a).toBeLessThan(1);
    };

    // History dialog + click overlay dismissal
    const historyBtn = page.getByRole("button", {
      name: "操作记录",
      exact: true,
    });
    await historyBtn.click();
    await assertDialogTreatment();
    if (theme === "dark") {
      await page.screenshot({
        path: ".work/screenshots/history-dialog-empty-zh-CN-dark.png",
      });
    }
    await page
      .locator('[data-slot="dialog-overlay"]')
      .click({ position: { x: 24, y: 100 } });
    await expect(page.getByRole("dialog")).toHaveCount(0);
    await expect(historyBtn).toBeFocused();

    // Settings dialog
    await openSettings(page, true);
    await assertDialogTreatment();
    await page.keyboard.press("Escape");
    await expect(page.getByRole("dialog")).toHaveCount(0);

    // Available variables dialog
    await page.getByRole("menuitem", { name: "编辑", exact: true }).click();
    await page.getByRole("menuitem", { name: "可用变量", exact: true }).click();
    await assertDialogTreatment();
    await page.keyboard.press("Escape");
    await expect(page.getByRole("dialog")).toHaveCount(0);

    // Presets dialog
    await page.getByRole("button", { name: "预设", exact: true }).click();
    await assertDialogTreatment();
    await page.keyboard.press("Escape");
    await expect(page.getByRole("dialog")).toHaveCount(0);

    // About dialog
    await page.getByRole("menuitem", { name: "关于", exact: true }).click();
    await page
      .getByRole("menuitem", { name: "关于 MRenamer", exact: true })
      .click();
    await assertDialogTreatment();
    await page.keyboard.press("Escape");
    await expect(page.getByRole("dialog")).toHaveCount(0);
  });
}

test("individual and bulk cleanup preserve recovery records and the workspace", async ({
  page,
}) => {
  await mockDesktop(page, 2);
  await page.addInitScript(() => {
    (window as any).__historyEntries = [
      "completed",
      "undone",
      "rolledBack",
      "recoveryNeeded",
    ].map((status, index) => ({
      id: `record-${index}`,
      created: 1700000000 - index,
      status,
      count: 1,
      detail: "",
      pendingPaths:
        status === "recoveryNeeded" ? ["/fixtures/pending.txt"] : [],
    }));
  });
  await page.goto("/");
  await addFiles(page);
  await page.getByRole("button", { name: "自动编号", exact: true }).click();
  await page.getByRole("button", { name: "操作记录", exact: true }).click();
  const drawer = page.getByRole("dialog");
  const clear = drawer.getByRole("button", { name: "删除记录", exact: true });
  await expect(clear).toHaveCount(4);
  await expect(clear.last()).toBeDisabled();
  await clear.first().focus();
  await page.keyboard.press("Enter");
  await expect(clear).toHaveCount(3);
  await expect
    .poll(() => page.evaluate(() => (window as any).__clearHistoryCalls))
    .toEqual(["record-0"]);
  const clearAll = drawer.getByRole("button", {
    name: "全部清除",
    exact: true,
  });
  await clearAll.click();
  await expect(clear).toHaveCount(1);
  await expect(clear.first()).toBeDisabled();
  await expect(clearAll).toBeDisabled();
  await expect(drawer).toContainText("需要恢复");
  await expect(drawer).toContainText("/fixtures/pending.txt");
  const recover = drawer.getByRole("button", {
    name: "恢复操作",
    exact: true,
  });
  await expect(recover).toHaveClass(/(?:^|\s)bg-primary(?:\s|$)/);
  await expect(recover.locator('svg[data-icon="inline-start"]')).toHaveCount(1);
  await expect
    .poll(() => page.evaluate(() => (window as any).__clearHistoryCalls))
    .toEqual(["record-0", null]);
  await drawer.getByRole("button", { name: "关闭", exact: true }).click();
  await expect(page.locator(".files-heading [data-slot=badge]")).toHaveText(
    "2",
  );
  await expect(page.getByTestId("rule-item")).toHaveCount(1);
  await page.getByRole("button", { name: "操作记录", exact: true }).click();
  await expect(drawer.locator(".history-item")).toHaveCount(1);
  await expect(drawer).toContainText("需要恢复");
});

test("cleanup errors keep records and busy state prevents duplicate requests", async ({
  page,
}) => {
  await mockDesktop(page, 0);
  await page.addInitScript(() => {
    const win = window as any;
    win.__historyEntries = [
      {
        id: "record",
        created: 1700000000,
        status: "completed",
        count: 1,
        detail: "",
        pendingPaths: [],
      },
    ];
    win.__clearHistoryDelay = 400;
    win.__clearHistoryError = { code: "historyClear", detail: "fixture" };
  });
  await page.goto("/");
  await page.getByRole("button", { name: "操作记录", exact: true }).click();
  const drawer = page.getByRole("dialog");
  const clear = drawer.getByRole("button", { name: "删除记录", exact: true });
  const clearAll = drawer.getByRole("button", {
    name: "全部清除",
    exact: true,
  });
  await clear.click();
  await expect(clear).toBeDisabled();
  await expect(clearAll).toBeDisabled();
  await expect(clear).toBeEnabled();
  await expect(drawer.locator(".history-item")).toHaveCount(1);
  await expect(page.locator(".status-bar")).toContainText("无法清除操作记录");
  await expect(drawer.getByRole("alert")).toContainText("无法清除操作记录");
  expect(
    await page.evaluate(() => (window as any).__clearHistoryCalls),
  ).toEqual(["record"]);
  await page.evaluate(() => {
    (window as any).__clearHistoryError = null;
  });
  await clearAll.click();
  await expect(drawer).toContainText("暂无操作记录");
  await expect(clearAll).toBeDisabled();
});

test("opens the available log and hides the shortcut after disabling logging", async ({
  page,
}) => {
  await mockDesktop(page, 0);
  await page.goto("/");
  const history = page.getByRole("button", { name: "操作记录", exact: true });
  await history.click();
  const drawer = page.getByRole("dialog", { name: "操作记录" });
  const openLog = drawer.getByRole("button", { name: "打开记录文件" });
  await expect(openLog).toHaveCount(0);
  await page.evaluate(() => {
    const win = window as any;
    win.__renameLogStatus = { available: true, issue: null };
    return win.__emitWindowEvent("rename-log-status", win.__renameLogStatus);
  });
  await expect(openLog).toBeVisible();
  await page.evaluate(() => {
    (window as any).__openLogError = {
      code: "renameLogOpen",
      detail: "fixture",
    };
  });
  await openLog.click();
  await expect(drawer.getByRole("alert")).toContainText("无法打开记录文件");
  await page.evaluate(() => {
    (window as any).__openLogError = null;
  });
  await openLog.click();
  await expect(drawer.getByRole("alert")).toHaveCount(0);
  expect(await page.evaluate(() => (window as any).__openLogCalls)).toBe(2);
  await drawer.getByRole("button", { name: "关闭", exact: true }).click();
  const settings = await openSettings(page);
  const retention = settings.getByRole("combobox", { name: "日志保存期限" });
  await expect(retention).toHaveValue("7d");
  await expect(retention.locator("option")).toHaveText([
    "1 天",
    "7 天",
    "30 天",
    "3 个月",
    "1 年",
    "永久",
    "关闭",
  ]);
  await retention.selectOption("off");
  await expect(retention).toHaveValue("off");
  await settings.getByRole("button", { name: "关闭", exact: true }).click();
  await history.click();
  await expect(openLog).toHaveCount(0);
});
