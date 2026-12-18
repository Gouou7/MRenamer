import { expect, test, type Page } from "@playwright/test";
import { mockDesktop, addFiles } from "./helpers/desktop";

const row = (page: Page, id: number) =>
  page.locator(`tbody tr[data-row-id="file-${id}"]`);
const surface = (page: Page, id: number) => row(page, id).locator("td").nth(2);
const ids = (page: Page) =>
  page.evaluate(() => (window as any).__previewRequests.at(-1)?.ids);
async function expectOverlayBelowPointer(page: Page, x: number, y: number) {
  const overlay = page.locator(".file-drag-overlay");
  await expect(overlay).toBeVisible();
  await expect
    .poll(async () => {
      const box = (await overlay.boundingBox())!;
      return Math.abs(box.y - (y + 12));
    })
    .toBeLessThan(2);
  const box = (await overlay.boundingBox())!;
  // The label begins beside the pointer, or shifts left to stay inside the window.
  expect(box.x).toBeLessThanOrEqual(x + 13);
  expect(box.x + box.width).toBeGreaterThan(x);
  const width = await page.evaluate(() => innerWidth);
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(width);
}
async function keyboardStart(page: Page, id: number) {
  await row(page, id).focus();
  await page.keyboard.press("Space");
  await expect(page.locator(".file-drag-overlay")).toBeVisible();
  await page.evaluate(
    () =>
      new Promise<void>((resolve) =>
        requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
      ),
  );
}

for (const language of ["zh-CN", "en"]) {
  for (const theme of ["light", "dark"]) {
    test(`preview pointer reorder preserves selection and column sorting ${language} ${theme}`, async ({
      page,
    }) => {
      await mockDesktop(page, 5);
      await page.addInitScript(
        ({ language, theme }) => {
          localStorage.setItem("renamer.language", language);
          localStorage.setItem("renamer.theme", theme);
        },
        { language, theme },
      );
      await page.setViewportSize({ width: 760, height: 620 });
      await page.goto("/");
      if (language === "zh-CN") await addFiles(page);
      else {
        await page.getByRole("menuitem", { name: "File", exact: true }).click();
        await page
          .getByRole("menuitem", { name: "Add files", exact: true })
          .click();
      }
      await page
        .getByRole("button", {
          name: language === "zh-CN" ? "自动编号" : "Numbering",
          exact: true,
        })
        .click();
      await row(page, 1).getByRole("checkbox").uncheck();
      const source = (await surface(page, 0).boundingBox())!;
      const target = (await row(page, 3).boundingBox())!;
      await page.mouse.move(
        source.x + source.width / 2,
        source.y + source.height / 2,
      );
      await page.mouse.down();
      await page.mouse.move(
        source.x + source.width / 2,
        target.y + target.height - 3,
        { steps: 12 },
      );
      await expect(page.locator(".file-drag-overlay")).toContainText(
        "image0.png",
      );
      await expectOverlayBelowPointer(
        page,
        source.x + source.width / 2,
        target.y + target.height - 3,
      );
      await expect(page.locator(".file-insertion-marker")).toHaveAttribute(
        "data-insertion-index",
        "4",
      );
      await expect(page.locator("thead th")).toHaveCount(7);
      await expect(page.locator("[data-file-drag-handle]")).toHaveCount(0);
      await page.screenshot({
        path: `.work/screenshots/preview-drag-${language}-${theme}.png`,
      });
      await page.mouse.up();
      await expect
        .poll(() => ids(page))
        .toEqual(["file-1", "file-2", "file-3", "file-0", "file-4"]);
      await expect
        .poll(() =>
          page.evaluate(
            () => (window as any).__previewRequests.at(-1)?.selected,
          ),
        )
        .toEqual(["file-2", "file-3", "file-0", "file-4"]);
      await expect(row(page, 1).getByRole("checkbox")).not.toBeChecked();
      await expect(page.locator(".files-heading [data-slot=badge]")).toHaveText(
        "5",
      );
      const heading = page.getByRole("button", {
        name: language === "zh-CN" ? "原名称" : "Original name",
        exact: true,
      });
      await heading.click();
      await expect
        .poll(() => ids(page))
        .toEqual(["file-0", "file-1", "file-2", "file-3", "file-4"]);
      await expect(row(page, 1).getByRole("checkbox")).not.toBeChecked();
    });
  }
}

test("keyboard reorder supports confirmation and cancellation", async ({
  page,
}) => {
  await mockDesktop(page, 5);
  await page.goto("/");
  await addFiles(page);
  await keyboardStart(page, 0);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await expect(page.locator(".file-insertion-marker")).toHaveAttribute(
    "data-insertion-index",
    "3",
  );
  await page.keyboard.press("Space");
  await expect
    .poll(() => ids(page))
    .toEqual(["file-1", "file-2", "file-0", "file-3", "file-4"]);
  await expect(row(page, 0)).toBeFocused();
  await keyboardStart(page, 0);
  await page.keyboard.press("ArrowUp");
  await page.keyboard.press("Escape");
  await expect(page.locator(".file-drag-overlay")).toHaveCount(0);
  await expect
    .poll(() => ids(page))
    .toEqual(["file-1", "file-2", "file-0", "file-3", "file-4"]);
});

test("drag label follows both pointer axes from any virtual row and column", async ({
  page,
}) => {
  await mockDesktop(page, 10000);
  await page.goto("/");
  await addFiles(page);
  await page.getByTestId("file-scroll").evaluate((element) => {
    element.scrollTop = 5200;
  });
  const source = row(page, 205).locator("td").nth(3);
  await expect(source).toBeVisible();
  const start = (await source.boundingBox())!;
  let x = start.x + 60;
  let y = start.y + start.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  for (const [dx, dy] of [
    [80, 35],
    [-160, -20],
    [220, 15],
  ]) {
    x += dx;
    y += dy;
    await page.mouse.move(x, y, { steps: 8 });
    await expectOverlayBelowPointer(page, x, y);
    const overlay = (await page.locator(".file-drag-overlay").boundingBox())!;
    expect(Math.abs(overlay.x - (x + 12))).toBeLessThan(2);
  }
  x = await page.evaluate(() => innerWidth - 20);
  await page.mouse.move(x, y, { steps: 8 });
  await expectOverlayBelowPointer(page, x, y);
  await page.keyboard.press("Escape");
  await page.mouse.up();
  await expect(page.locator(".file-drag-overlay")).toHaveCount(0);
});

for (const after of [false, true]) {
  test(`row dragging inserts ${after ? "after" : "before"} the row at the indicated gap`, async ({
    page,
  }) => {
    await mockDesktop(page, 4);
    await page.goto("/");
    await addFiles(page);
    const start = (await surface(page, 0).boundingBox())!;
    const end = (await row(page, 2).boundingBox())!;
    const x = start.x + 30;
    await page.mouse.move(x, start.y + 4);
    await page.mouse.down();
    await page.mouse.move(x, end.y + (after ? end.height - 3 : 3), {
      steps: 10,
    });
    const marker = page.locator(".file-insertion-marker");
    await expect(marker).toHaveAttribute(
      "data-insertion-index",
      after ? "3" : "2",
    );
    expect(
      await marker.evaluate((element) => element.getBoundingClientRect().top),
    ).toBeCloseTo(end.y + (after ? end.height : 0), 0);
    await page.mouse.up();
    await expect
      .poll(() => ids(page))
      .toEqual(
        after
          ? ["file-1", "file-2", "file-0", "file-3"]
          : ["file-1", "file-0", "file-2", "file-3"],
      );
  });
}

test("dropping below the final row appends at the end marker", async ({
  page,
}) => {
  await mockDesktop(page, 4);
  await page.goto("/");
  await addFiles(page);
  const start = (await surface(page, 0).boundingBox())!;
  const end = (await row(page, 3).boundingBox())!;
  const x = start.x + 30;
  await page.mouse.move(x, start.y + 8);
  await page.mouse.down();
  await page.mouse.move(x, end.y + end.height + 35, { steps: 10 });
  await expect(page.locator(".file-insertion-marker")).toHaveAttribute(
    "data-insertion-index",
    "4",
  );
  await page.mouse.up();
  await expect
    .poll(() => ids(page))
    .toEqual(["file-1", "file-2", "file-3", "file-0"]);
});

test("clicking rows and operating their checkboxes does not start a drag", async ({
  page,
}) => {
  await mockDesktop(page, 4);
  await page.goto("/");
  await addFiles(page);
  await surface(page, 0).click();
  await expect(page.locator(".file-drag-overlay")).toHaveCount(0);
  const checkbox = row(page, 1).getByRole("checkbox");
  await checkbox.focus();
  await page.keyboard.press("Space");
  await expect(checkbox).not.toBeChecked();
  await expect(page.locator(".file-drag-overlay")).toHaveCount(0);
  await expect
    .poll(() => ids(page))
    .toEqual(["file-0", "file-1", "file-2", "file-3"]);
});

test("virtual scrolling keeps a drag alive after its source row unmounts", async ({
  page,
}) => {
  await mockDesktop(page, 10000);
  await page.goto("/");
  await addFiles(page);
  const start = (await surface(page, 0).boundingBox())!;
  await page.mouse.move(start.x + start.width / 2, start.y + start.height / 2);
  await page.mouse.down();
  await page.mouse.move(start.x + start.width / 2, start.y + 40, { steps: 8 });
  await expect(page.locator(".file-drag-overlay")).toBeVisible();
  await page.getByTestId("file-scroll").evaluate((element) => {
    element.scrollTop = element.scrollHeight;
  });
  await expect(row(page, 0)).toHaveCount(0);
  await expect(row(page, 9999)).toBeVisible();
  await expectOverlayBelowPointer(
    page,
    start.x + start.width / 2,
    start.y + 40,
  );
  const end = (await row(page, 9999).boundingBox())!;
  await page.mouse.move(start.x + start.width / 2, end.y + end.height - 3, {
    steps: 8,
  });
  await expectOverlayBelowPointer(
    page,
    start.x + start.width / 2,
    end.y + end.height - 3,
  );
  await page.mouse.up();
  await expect
    .poll(async () => (await ids(page))?.slice(-2))
    .toEqual(["file-9999", "file-0"]);
  expect(await page.locator("tbody tr").count()).toBeLessThan(100);
});

test("manual order follows the displayed descending order and survives adding or removing items", async ({
  page,
}) => {
  await mockDesktop(page, 4);
  await page.goto("/");
  await addFiles(page);
  await page.getByRole("button", { name: "原名称", exact: true }).click();
  await expect
    .poll(() => ids(page))
    .toEqual(["file-3", "file-2", "file-1", "file-0"]);
  await keyboardStart(page, 3);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Space");
  await expect
    .poll(() => ids(page))
    .toEqual(["file-2", "file-3", "file-1", "file-0"]);
  await page.getByRole("checkbox", { name: "全选", exact: true }).uncheck();
  await row(page, 1).getByRole("checkbox").check();
  await page.getByRole("menuitem", { name: "编辑", exact: true }).click();
  await page.getByRole("menuitem", { name: "移除所选", exact: true }).click();
  await expect.poll(() => ids(page)).toEqual(["file-2", "file-3", "file-0"]);
  await addFiles(page);
  await expect
    .poll(() => ids(page))
    .toEqual(["file-2", "file-3", "file-0", "file-1"]);
});

test("dropping outside the preview viewport cancels the reorder", async ({
  page,
}) => {
  await mockDesktop(page, 4);
  await page.goto("/");
  await addFiles(page);
  const start = (await surface(page, 0).boundingBox())!;
  const viewport = (await page.getByTestId("file-scroll").boundingBox())!;
  await page.mouse.move(start.x + start.width / 2, start.y + start.height / 2);
  await page.mouse.down();
  await page.mouse.move(start.x + start.width / 2, viewport.y - 40, {
    steps: 8,
  });
  await expect(page.locator(".file-drag-overlay")).toBeVisible();
  await page.mouse.up();
  await expect(page.locator(".file-drag-overlay")).toHaveCount(0);
  await expect
    .poll(() => ids(page))
    .toEqual(["file-0", "file-1", "file-2", "file-3"]);
});

test("dragging near the viewport edge scrolls and updates the drop position", async ({
  page,
}) => {
  await mockDesktop(page, 10000);
  await page.goto("/");
  await addFiles(page);
  const start = (await surface(page, 0).boundingBox())!;
  const viewport = (await page.getByTestId("file-scroll").boundingBox())!;
  await page.mouse.move(start.x + start.width / 2, start.y + start.height / 2);
  await page.mouse.down();
  await page.mouse.move(
    start.x + start.width / 2,
    viewport.y + viewport.height - 8,
    { steps: 12 },
  );
  await expect
    .poll(() =>
      page.getByTestId("file-scroll").evaluate((element) => element.scrollTop),
    )
    .toBeGreaterThan(1200);
  await expect(row(page, 0)).toHaveCount(0);
  await expect(page.locator(".file-drag-overlay")).toBeVisible();
  await page.mouse.up();
  await expect
    .poll(async () => (await ids(page))?.indexOf("file-0"))
    .toBeGreaterThan(40);
});

test("keyboard sorting can cross the virtual viewport", async ({ page }) => {
  await mockDesktop(page, 10000);
  await page.goto("/");
  await addFiles(page);
  await keyboardStart(page, 0);
  for (let index = 1; index <= 45; index++) {
    await page.keyboard.press("ArrowDown");
    await expect(page.locator(".file-insertion-marker")).toHaveAttribute(
      "data-insertion-index",
      String(index + 1),
    );
  }
  await expect(row(page, 0)).toHaveCount(0);
  await page.keyboard.press("Space");
  await expect.poll(async () => (await ids(page))?.indexOf("file-0")).toBe(45);
  await expect(row(page, 0)).toBeFocused();
});

test.describe("touch sorting", () => {
  test.use({ hasTouch: true });
  test("the item row supports touch without changing selection", async ({
    page,
  }) => {
    await mockDesktop(page, 4);
    await page.goto("/");
    await addFiles(page);
    const start = (await surface(page, 0).boundingBox())!;
    const end = (await row(page, 2).boundingBox())!;
    const x = start.x + start.width / 2;
    const y = start.y + start.height / 2;
    const client = await page.context().newCDPSession(page);
    await client.send("Input.dispatchTouchEvent", {
      type: "touchStart",
      touchPoints: [{ x, y }],
    });
    for (let step = 1; step <= 8; step++) {
      await client.send("Input.dispatchTouchEvent", {
        type: "touchMove",
        touchPoints: [{ x, y: y + ((end.y + end.height - 3 - y) * step) / 8 }],
      });
    }
    await expect(page.locator(".file-drag-overlay")).toBeVisible();
    await client.send("Input.dispatchTouchEvent", {
      type: "touchEnd",
      touchPoints: [],
    });
    await expect
      .poll(() => ids(page))
      .toEqual(["file-1", "file-2", "file-0", "file-3"]);
    for (const checkbox of await page
      .locator("tbody")
      .getByRole("checkbox")
      .all()) {
      await expect(checkbox).toBeChecked();
    }
  });
});

test("reordered preview invalidates the old plan and execution locks row order", async ({
  page,
}) => {
  await mockDesktop(page, 4);
  await page.goto("/");
  await addFiles(page);
  await page.getByRole("button", { name: "自动编号", exact: true }).click();
  await expect(
    page.getByRole("button", { name: "执行命名", exact: true }),
  ).toBeEnabled();
  await page.evaluate(() => {
    const win = window as any;
    const original = win.__TAURI_INTERNALS__.invoke;
    win.__executeCalls = [];
    win.__TAURI_INTERNALS__.invoke = async (command: string, args: any) => {
      if (command !== "execute_rename") return original(command, args);
      win.__executeCalls.push(args);
      await new Promise((resolve) => setTimeout(resolve, 500));
      return {
        operation: {
          id: "operation",
          created: 1700000000,
          status: "completed",
          count: 4,
          detail: "",
          pendingPaths: [],
        },
        paths: [],
      };
    };
  });
  await keyboardStart(page, 0);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Space");
  const execute = page.getByRole("button", { name: "执行命名", exact: true });
  await expect(execute).toBeDisabled();
  await expect
    .poll(() => ids(page))
    .toEqual(["file-1", "file-0", "file-2", "file-3"]);
  await expect(execute).toBeEnabled();
  const revision = await page.evaluate(
    () => (window as any).__previewRequests.at(-1).revision,
  );
  await execute.click();
  await expect(row(page, 0)).toHaveAttribute("aria-disabled", "true");
  await expect(
    page.getByRole("button", { name: "原名称", exact: true }),
  ).toBeDisabled();
  await expect
    .poll(() => page.evaluate(() => (window as any).__executeCalls))
    .toEqual([{ planId: `plan-${revision}` }]);
  await expect(row(page, 0)).toHaveAttribute("aria-disabled", "false");
});
