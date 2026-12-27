import { expect, test } from "@playwright/test";
import { enterMainHub, startSimulator } from "./helpers/uiRuns";

test("모노 도감에 새 기물과 방벽의 행마 및 능력이 노출되고 기존 일반 조우는 정예로 표시된다", async ({ page }) => {
  await page.goto("/");
  await enterMainHub(page);
  await page.getByRole("button", { name: /^도감/ }).click();
  const codex = page.locator(".codex-shell");
  const list = codex.getByRole("navigation", { name: "기물 선택" });
  for (const [name, ability, destinations] of [
    ["가드맨", "방벽 설치", 8],
    ["방벽", "불괴", 0],
    ["슬라임", "분열", 16],
    ["괴물", "충격파", 16],
  ] as const) {
    await list.locator(".codex-rail-item").filter({ hasText: name }).click();
    await expect(codex.locator(".inspection-identity h2")).toHaveText(name);
    await expect(codex.locator(".codex-stage-wrap")).toContainText(ability);
    await expect(codex.locator('.inspection-mini-board [data-move-kind="both"]')).toHaveCount(destinations);
  }
  await list.locator(".codex-rail-item").filter({ hasText: "슬라임" }).click();
  await codex.getByTestId("codex-open-tree").click();
  const tree = page.getByRole("dialog", { name: "슬라임 · 승급 · 진화 경로" });
  await expect(tree.getByRole("button", { name: / 룩 ·/ })).toBeVisible();
  await expect(tree.getByRole("button", { name: / 슬라임 ·/ })).toBeVisible();
  await tree.getByRole("button", { name: "트리 닫기" }).click();
  await expect(codex.locator(".missing-piece")).toHaveCount(0);
  await codex.getByRole("navigation", { name: "도감 종류" }).getByRole("button", { name: /^몬스터/ }).click();
  await page.getByLabel("던전", { exact: true }).selectOption("mono");
  const tier = page.getByLabel("등급", { exact: true });
  const monsters = page.getByRole("navigation", { name: "몬스터 선택" });
  await tier.selectOption("normal");
  await expect(monsters.locator("strong")).toHaveText(["구행", "마하라자", "텐쿠", "명사수", "더블 킹", "가드맨", "슬라임", "괴물"]);
  await tier.selectOption("elite");
  await expect(monsters.getByRole("button")).toHaveCount(8);
  for (const name of ["순간이동자", "킬러 퀸", "유령 임산부", "혈귀", "은신비숍"]) {
    await expect(monsters.getByRole("button", { name: new RegExp(name) })).toContainText("정예");
  }
});

test("가드맨이 방벽 한 개를 세우고 다음 턴에 행마한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await startSimulator(page, { encounter: 68, relics: [] });
  await expect(page.getByTestId("enemy-intent")).toHaveCount(0);
  await page.locator('.board [data-square="e8"]').click();
  await expect(page.locator('[data-effect-note="build_barrier"]')).toContainText("5곳");
  await expect(page.locator('[data-effect-preview="build_barrier"]')).toHaveCount(5);
  await page.getByRole("button", { name: "턴 종료", exact: true }).click();
  await expect(page.locator('.board [data-piece-key="barrier"]')).toHaveCount(1);
  await page.locator('.board .square[aria-label*="중립 방벽"]').click();
  await expect(page.getByLabel("중립 기물 정보")).toContainText("파괴가 불가능");
  await page.getByRole("button", { name: "턴 종료", exact: true }).click();
  await expect(page.locator('.board [data-square="e8"]')).not.toHaveAccessibleName(/가드맨/);
  await expect(page.locator('.board [data-piece-key="barrier"]')).toHaveCount(1);
  await expect(page.locator(".missing-piece")).toHaveCount(0);
});
