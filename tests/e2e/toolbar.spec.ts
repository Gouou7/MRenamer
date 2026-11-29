import { test, expect } from "@playwright/test";
import { mockDesktop, addFiles } from "./helpers/desktop";
import { getBuildVersion } from "../../scripts/version.ts";

test("edit menu retains list actions without search or filters", async ({
  page,
}) => {
  await mockDesktop(page, 2);
  await page.goto("/");
  await addFiles(page);
  const edit = page.getByRole("menuitem", { name: "编辑", exact: true });
  await edit.click();
  await expect(
    page.getByRole("menuitem", { name: "撤销", exact: true }),
  ).toBeDisabled();
  await expect(
    page.getByRole("menuitem", { name: "搜索名称", exact: true }),
  ).toHaveCount(0);
  await expect(
    page.getByRole("menuitem", { name: "处理对象", exact: true }),
  ).toHaveCount(0);
  await page.getByRole("menuitem", { name: "移除所选", exact: true }).click();
  await expect(page.locator(".files-heading [data-slot=badge]")).toHaveText(
    "0",
  );
  await addFiles(page);
  await edit.click();
  await page.getByRole("menuitem", { name: "清空", exact: true }).click();
  await expect(page.locator(".files-heading [data-slot=badge]")).toHaveText(
    "0",
  );
});

for (const [language, theme] of [
  ["zh-CN", "dark"],
  ["en", "light"],
]) {
  test(`file list actions appear when populated and use the checked rows ${language} ${theme}`, async ({
    page,
  }) => {
    await mockDesktop(page, 2);
    await page.addInitScript(
      ({ language, theme }) => {
        localStorage.setItem("renamer.language", language);
        localStorage.setItem("renamer.theme", theme);
      },
      { language, theme },
    );
    await page.setViewportSize({ width: 760, height: 620 });
    await page.goto("/");

    const chinese = language === "zh-CN";
    const heading = page.locator(".files-heading");
    const count = heading.locator("[data-slot=badge]");
    const remove = heading.getByRole("button", {
      name: chinese ? "移除所选" : "Remove selected",
      exact: true,
    });
    const clear = heading.getByRole("button", {
      name: chinese ? "清空" : "Clear",
      exact: true,
    });
    await expect(heading.getByRole("button")).toHaveCount(0);
    await page
      .getByRole("menuitem", { name: chinese ? "文件" : "File", exact: true })
      .click();
    await page
      .getByRole("menuitem", {
        name: chinese ? "添加重命名文件" : "Add files",
        exact: true,
      })
      .click();
    await expect(count).toHaveText("2");
    await expect(heading).toHaveCSS("height", "34px");
    await expect(remove).toBeInViewport({ ratio: 1 });
    await expect(clear).toBeInViewport({ ratio: 1 });

    await page.locator("thead").getByRole("checkbox").uncheck();
    await expect(remove).toBeDisabled();
    await expect(clear).toBeEnabled();
    const rows = page.locator("tbody tr");
    await rows.filter({ hasText: "image0.png" }).getByRole("checkbox").check();
    await expect(remove).toBeEnabled();
    await remove.focus();
    await page.keyboard.press("Enter");
    await expect(count).toHaveText("1");
    await expect(rows).toHaveCount(1);
    await expect(rows.first()).toContainText("image1.png");
    await expect(remove).toBeDisabled();

    await clear.click();
    await expect(count).toHaveText("0");
    await expect(heading.getByRole("button")).toHaveCount(0);
  });
}

test("about and exit menu actions work without extra toolbar buttons", async ({
  page,
}) => {
  await mockDesktop(page, 0);
  await page.goto("/");
  const about = page.getByRole("menuitem", { name: "关于", exact: true });
  await about.click();
  await page
    .getByRole("menuitem", { name: "关于 MRenamer", exact: true })
    .click();
  await expect(page.getByRole("dialog")).toContainText(
    `版本 ${getBuildVersion().displayVersion}`,
  );
  await page
    .getByRole("dialog")
    .locator(".app-dialog-header")
    .getByRole("button", { name: "关闭", exact: true })
    .click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(about).toBeFocused();
  await page.getByRole("menuitem", { name: "文件", exact: true }).click();
  await page.getByRole("menuitem", { name: "退出", exact: true }).click();
  await expect
    .poll(() => page.evaluate(() => (window as any).__closeCalls))
    .toBe(1);
  await expect(page.locator(".header-actions button")).toHaveCount(2);
  await expect(page.locator(".execution-panel .execution-actions")).toHaveCount(
    0,
  );
});
