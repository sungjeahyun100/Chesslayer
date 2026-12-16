import { expect, test } from "@playwright/test";

test("도감 기물 키는 양쪽 진영의 번들 이미지로 연결된다", async ({ page }) => {
  await page.goto("/");
  const missing = await page.evaluate(async () => {
    const { default: init, compendium } = await import("/src/wasm/chesslayer_web.js");
    const { pieceImage } = await import("/src/PieceImage.tsx");
    await init();
    const pieces = JSON.parse(compendium()) as { key: string }[];
    return pieces.filter(p => !pieceImage(p.key, 0) || !pieceImage(p.key, 1)).map(p => p.key);
  });
  expect(missing).toEqual([]);
});
