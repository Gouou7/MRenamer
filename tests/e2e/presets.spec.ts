import { test, expect } from "@playwright/test";

test("save, overwrite, replace, append, and delete rule presets", async ({
  page,
}) => {
  await page.setViewportSize({ width: 760, height: 680 });
  await page.addInitScript(() => {
    localStorage.setItem("renamer.language", "zh-CN");
    localStorage.setItem("renamer.theme", "light");
  });
  await page.goto("/");

  const saveQuick = page
    .locator(".execution-panel .panel-heading")
    .getByRole("button", { name: "保存预设", exact: true });
  const presetsBtn = page
    .locator(".execution-panel .panel-heading")
    .getByRole("button", { name: "预设", exact: true });
  await expect(saveQuick).toBeDisabled();
  await expect(presetsBtn).toBeInViewport();

  // Add two rules.
  await page.getByRole("button", { name: "添加与补齐", exact: true }).click();
  await page.getByRole("button", { name: "字母大小写", exact: true }).click();
  await expect(saveQuick).toBeEnabled();

  // Open presets dialog via quick save button and save a preset.
  await saveQuick.click();
  const dialog = page.getByRole("dialog");
  await expect(dialog).toBeVisible();
  const input = dialog.getByLabel("预设名称");
  await expect(input).toBeFocused();
  await input.fill("照片归档");
  await dialog.getByRole("button", { name: "保存预设", exact: true }).click();

  const card = dialog.getByTestId("preset-card");
  await expect(card).toHaveCount(1);
  await expect(card.first()).toContainText("照片归档");
  await expect(card.first()).toContainText("2 项");

  // Duplicate name prompts overwrite confirmation.
  await input.fill("照片归档");
  await dialog.getByRole("button", { name: "保存预设", exact: true }).click();
  await expect(dialog).toContainText("预设「照片归档」已存在");
  await dialog.getByRole("button", { name: "覆盖保存", exact: true }).click();
  await expect(dialog).not.toContainText("是否覆盖原配置");

  // Close dialog, delete current rules, then reload from preset.
  await dialog.getByRole("button", { name: "关闭", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  for (let i = 0; i < 2; i++) {
    await page
      .getByTestId("rule-item")
      .first()
      .getByRole("button", { name: "删除规则" })
      .click();
  }
  await expect(page.getByTestId("rule-item")).toHaveCount(0);

  await presetsBtn.click();
  await expect(dialog).toBeVisible();
  await card.first().getByRole("button", { name: "加载", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByTestId("rule-item")).toHaveCount(2);

  // Append preset to existing rules.
  await presetsBtn.click();
  await card.first().getByRole("button", { name: "追加", exact: true }).click();
  await expect(page.getByTestId("rule-item")).toHaveCount(4);

  // Delete preset with two-step confirmation.
  await presetsBtn.click();
  await card
    .first()
    .getByRole("button", { name: "删除预设", exact: true })
    .click();
  await card
    .first()
    .getByRole("button", { name: "确认删除", exact: true })
    .click();
  await expect(card).toHaveCount(0);
  await expect(dialog).toContainText("暂无已保存的预设");
});
