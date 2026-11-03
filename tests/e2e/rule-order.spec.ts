import { expect, test } from "@playwright/test";

for (const language of ["zh-CN", "en"]) {
  for (const theme of ["light", "dark"]) {
    test(`rule cards drag directly and preserve action clicks ${language} ${theme}`, async ({
      page,
    }) => {
      await page.addInitScript(
        ({ language, theme }) => {
          localStorage.setItem("renamer.language", language);
          localStorage.setItem("renamer.theme", theme);
        },
        { language, theme },
      );
      await page.setViewportSize({ width: 760, height: 680 });
      await page.goto("/");
      const zh = language === "zh-CN";
      const names = zh
        ? {
            number: "自动编号",
            replace: "替换",
            add: "添加与补齐",
            copy: "复制规则",
            remove: "删除规则",
            enabled: "启用规则",
            up: "上移",
            down: "下移",
          }
        : {
            number: "Numbering",
            replace: "Replace",
            add: "Add and pad",
            copy: "Duplicate rule",
            remove: "Delete rule",
            enabled: "Enabled",
            up: "Move up",
            down: "Move down",
          };
      for (const name of [names.number, names.replace, names.add]) {
        await page
          .locator(".rule-library")
          .getByRole("button", { name, exact: true })
          .click();
      }
      const cards = page.getByTestId("rule-item");
      const order = () => cards.locator(".rule-name").allTextContents();
      for (const selector of [
        ".rule-name",
        ".rule-summary",
        ".rule-item-footer",
      ]) {
        const before = await order();
        const source = (await cards.first().locator(selector).boundingBox())!;
        const target = (await cards.last().boundingBox())!;
        // The footer's center is blank between the move and copy buttons.
        const x = source.x + source.width / 2;
        await page.mouse.move(x, source.y + source.height / 2);
        await page.mouse.down();
        await page.mouse.move(x, target.y + target.height / 2, { steps: 15 });
        await expect(page.locator(".rule-item.is-dragging")).toHaveCount(1);
        await page.mouse.up();
        await expect.poll(order).toEqual([...before.slice(1), before[0]]);
      }
      await cards.first().locator(".rule-name").click();
      await expect(cards.first()).toHaveClass(/is-active/);
      await cards
        .first()
        .getByRole("button", { name: names.copy, exact: true })
        .click();
      await expect(cards).toHaveCount(4);
      await cards.first().getByRole("switch").click();
      await expect(cards.first()).toHaveClass(/is-disabled/);
      await cards
        .first()
        .getByRole("button", { name: names.remove, exact: true })
        .click();
      await expect(cards).toHaveCount(3);
      const before = await order();
      await cards
        .first()
        .getByRole("button", { name: names.down, exact: true })
        .click();
      await expect.poll(order).toEqual([before[1], before[0], before[2]]);
      await cards
        .nth(1)
        .getByRole("button", { name: names.up, exact: true })
        .click();
      await expect.poll(order).toEqual(before);
      // Space on a nested action must activate the action rather than the card's drag sensor.
      await cards
        .first()
        .getByRole("button", { name: names.copy, exact: true })
        .press("Space");
      await expect(cards).toHaveCount(4);
      await expect(page.locator(".rule-item.is-dragging")).toHaveCount(0);
      await page.screenshot({
        path: `.work/screenshots/rule-order-${language}-${theme}.png`,
      });
    });
  }
}
