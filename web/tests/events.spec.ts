import { expect, test } from "@playwright/test";
import { startAtNode } from "./helpers/uiRuns";

test("운수 좋은 날에서 카드를 열람·선택해 획득하고 지도로 돌아간다", async ({ page }) => {
  await startAtNode(page, "event", { seed: 3 });
  const game = page.getByRole("region", { name: "실제 게임 화면" });
  await expect(game.getByRole("heading", { name: "운수 좋은 날" })).toBeVisible();

  const skipDeal = game.getByRole("button", { name: /연출 건너뛰기/ });
  if (await skipDeal.isVisible()) {
    await skipDeal.click();
  }

  const cards = game.locator(".event-card-grid button");
  await expect(cards).toHaveCount(15);
  const lastCard = cards.last();
  const name = (await lastCard.getByRole("heading").textContent())!.trim();
  await lastCard.click();

  await expect(game.locator(".event-card-inspector")).toContainText(name);
  await game.getByRole("button", { name: "이 카드 획득하기" }).click();

  // 연출 완료 후 결과 메시지와 복귀 버튼이 표시된다.
  await expect(game.locator(".event-result")).toContainText(name, { timeout: 6000 });
  await game.locator(".location-actions button").click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
});

test("엠부쉬의 상대와 승리 보상을 확인한 뒤 우회할 수 있다", async ({ page }) => {
  await startAtNode(page, "event", { seed: 0 });
  const game = page.getByRole("region", { name: "실제 게임 화면" });
  await expect(game.getByRole("heading", { name: "엠부쉬" })).toBeVisible();
  await expect(game.getByText("선봉대", { exact: true })).toBeVisible();
  await expect(game.getByText(/승리 보상 · 45골드 · 영웅 이상 카드/)).toBeVisible();
  await expect(game.getByRole("button", { name: "기습에 맞선다" })).toBeEnabled();
  await game.getByRole("button", { name: "우회한다" }).click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
});

test("룰렛은 확정 전 결과 텍스트를 숨기고 연출 건너뛰기로 즉시 결과를 표시한다", async ({ page }) => {
  await startAtNode(page, "event", { seed: 2 });
  const game = page.getByRole("region", { name: "실제 게임 화면" });
  await expect(game.getByRole("heading", { name: "룰렛" })).toBeVisible();

  await game.getByRole("button", { name: "룰렛을 돌린다" }).click();
  await expect(game.locator(".event-roulette-stage")).toBeVisible();
  await expect(game.locator(".event-result")).toHaveCount(0);

  await game.getByRole("button", { name: /연출 건너뛰기/ }).click();
  await expect(game.locator(".event-result")).toBeVisible();
  await game.locator(".location-actions button").click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
});

test("무작위 카드 소각은 후보를 먼저 보여준 뒤 연출하고 복원 시 중복 실행되지 않는다", async ({ page }) => {
  await startAtNode(page, "event", { seed: 20 });
  const game = page.getByRole("region", { name: "실제 게임 화면" });
  await expect(game.getByRole("heading", { name: "무작위 카드 소각" })).toBeVisible();

  // 진입 직후 추첨 무대가 열리며 소각 전 후보 카드들이 표시되고 결과 문구는 아직 숨겨진다.
  await expect(game.locator(".event-draw-grid .event-draw-tile").first()).toBeVisible();
  await expect(game.locator(".event-result")).toHaveCount(0);

  await expect(game.locator(".event-result")).toBeVisible({ timeout: 7000 });
  const resultText = await game.locator(".event-result").textContent();

  // 디버거의 자동 저장 복원 시 효과가 중복 실행되지 않고 확정 화면이 유지된다.
  await page.getByText("스냅샷 · 재현").click();
  await page.getByRole("button", { name: "자동 저장 불러오기" }).click();
  await expect(game.locator(".event-result")).toHaveText(resultText!);
  await expect(game.locator(".event-draw-stage")).toHaveCount(0);
});

test("선택 카드 2장 소각은 진행 상황을 1/2·2/2로 표시하고 인스턴스를 구별한다", async ({ page }) => {
  await startAtNode(page, "event", { seed: 5 });
  const game = page.getByRole("region", { name: "실제 게임 화면" });
  await expect(game.getByRole("heading", { name: "선택 카드 2장 소각" })).toBeVisible();
  await expect(game.locator(".event-burn-progress-count")).toHaveText("선택 진행 0/2");

  const cards = game.locator(".event-card-grid button");
  await expect(cards.first().locator(".event-card-instance-id")).toContainText("#");
  await cards.nth(0).click();
  await game.getByRole("button", { name: "1/2 소각 대상으로 선택" }).click();

  await expect(game.locator(".event-burn-progress-count")).toHaveText("선택 진행 1/2");
  await expect(cards.nth(0)).toBeDisabled();

  await cards.nth(1).click();
  await game.getByRole("button", { name: "2/2 선택하고 함께 소각" }).click();

  await expect(game.locator(".event-result")).toContainText("영구 소각 완료", { timeout: 6000 });
});

test("운수 나쁜 날에서 보유 골드가 없으면 골드 손실 선택지가 비활성화되고 사유가 표시된다", async ({ page }) => {
  await startAtNode(page, "event", { seed: 19, gold: 0 });
  const game = page.getByRole("region", { name: "실제 게임 화면" });
  await expect(game.getByRole("heading", { name: "운수 나쁜 날" })).toBeVisible();

  const goldChoice = game.getByRole("button", { name: /현재 골드의 50%를 잃는다/ });
  await expect(goldChoice).toBeDisabled();
  await expect(goldChoice).toContainText("보유 골드가 0골드여서 잃을 골드가 없습니다.");
});

test("보급품 상자는 개봉 연출 후 확정 결과를 표시하고 reduced-motion을 존중한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await startAtNode(page, "event", { seed: 14 });
  const game = page.getByRole("region", { name: "실제 게임 화면" });
  await expect(game.getByRole("heading", { name: "보급품 상자" })).toBeVisible();

  await game.getByRole("button", { name: "상자를 연다" }).click();
  await expect(game.locator(".event-ceremony-shell")).toHaveCount(0);
  await expect(game.locator(".event-result")).toBeVisible();
});

test("히든(수상한 계약·운명의 반전), 폐기물 처리장, 작은 식당이 연출과 함께 완료된다", async ({ page }) => {
  // 히든 · 수상한 계약
  await startAtNode(page, "event", { seed: 8 });
  const game = page.getByRole("region", { name: "실제 게임 화면" });
  await expect(game.getByRole("heading", { name: "히든 · 수상한 계약" })).toBeVisible();
  await game.getByRole("button", { name: /희생을 받아들인다/ }).click();
  await expect(game.locator(".event-ceremony-shell")).toBeVisible();
  await expect(game.locator(".event-result")).toHaveCount(0);
  await game.getByRole("button", { name: /연출 건너뛰기/ }).click();
  await expect(game.locator(".event-result")).toBeVisible();

  // 히든 · 운명의 반전
  await startAtNode(page, "event", { seed: 4 });
  await expect(game.getByRole("heading", { name: "히든 · 운명의 반전" })).toBeVisible();
  await game.getByRole("button", { name: /운명을 바꾼다/ }).click();
  await expect(game.locator(".event-ceremony-shell")).toBeVisible();
  await game.getByRole("button", { name: /연출 건너뛰기/ }).click();
  await expect(game.locator(".event-result")).toBeVisible();

  // 폐기물 처리장
  await startAtNode(page, "event", { seed: 11 });
  await expect(game.getByRole("heading", { name: "폐기물 처리장" })).toBeVisible();
  await game.locator(".event-card-grid button").first().click();
  await game.getByRole("button", { name: "이 카드 무료 소각" }).click();
  await expect(game.locator(".event-result")).toContainText("무료 소각 완료", { timeout: 6000 });

  // 작은 식당
  await startAtNode(page, "event", { seed: 1 });
  await expect(game.getByRole("heading", { name: "작은 식당" })).toBeVisible();
  await game.getByRole("button", { name: /식사하기/ }).click();
  await expect(game.locator(".event-result")).toContainText("식당을 떠날 준비가 되었습니다", { timeout: 6000 });
});
