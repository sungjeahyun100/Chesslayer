import { expect, test } from "@playwright/test";

for (const width of [1440, 390]) {
  test(`살육의 수레 즉시 투척과 진영·프리셋 전환 · ${width}px`, async ({ page }, info) => {
    await page.setViewportSize({ width, height: width === 390 ? 844 : 900 });
    await page.goto("/expedition-debugger.html");
    await page.getByRole("button", { name: /전투 프리셋 보드/ }).click();
    const search = page.getByRole("searchbox");
    await search.fill("살육의 수레");
    await expect(page.locator(".ed-playtest-card")).toHaveCount(1);
    await page.screenshot({ path: info.outputPath("catalog.png") });
    await page.getByRole("button", { name: "아군으로 바로 시작" }).click();
    const bar = page.getByRole("region", { name: "프리셋 제어" });
    await expect(bar).toContainText("시체 투척 · 아군");
    const cart = page.locator('.board [data-square="e4"]');
    await cart.click();
    const skill = page.locator('.battle-skill-bar [data-ability-id="corpse_throw"]');
    await expect(skill).toHaveAttribute("data-state", "usable");
    await skill.click();
    const target = page.locator('.board [data-square="e6"]');
    await expect(target).toHaveClass(/targetable/);
    await page.screenshot({ path: info.outputPath("combat.png") });
    await page.keyboard.press("Escape");
    await expect(target).not.toHaveClass(/targetable/);
    await cart.click();
    await skill.click();
    await target.click();
    await expect(target).toHaveAccessibleName(/역병 2라운드/);
    await expect(page.locator("main.game-layout")).toHaveCount(1);
    await bar.getByText("다시 시작").click();
    await expect(target).not.toHaveAccessibleName(/역병/);
    await bar.locator("summary").click();
    await expect(bar.getByText(/가호 폰/)).toBeVisible();
    await bar.getByText("진영 반전").click();
    await expect(bar).toContainText("시체 투척 · 적군");
    await expect(page.locator('.piece[data-cell="27"] [data-status="corpse_bags"]')).toBeVisible();
    await bar.getByText("다음 프리셋").click();
    await expect(bar).toContainText("사제와 무희의 식사 · 적군");
    await bar.getByText("이전 프리셋").click();
    await bar.getByText("다시 시작").click();
    await expect(bar).toContainText("시체 투척 · 적군");
  });
}
