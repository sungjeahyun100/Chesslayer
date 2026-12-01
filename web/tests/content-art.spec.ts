import { expect, test } from "@playwright/test";

test("도감의 카드와 유물이 고유한 그림을 불러온다", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("button", { name: /도감 보기/ }).click();
  const navigation = page.getByRole("navigation", { name: "도감 종류" });

  for (const [category, tile, art] of [
    ["카드", ".compendium-card", ".card-art"],
    ["유물", ".compendium-relic", ".relic-icon"],
  ]) {
    await navigation.getByRole("button", { name: new RegExp(category) }).click();
    const entries = page.locator(tile);
    await expect(entries.first()).toBeVisible();
    const pictures = entries.locator(art);
    await expect(pictures).toHaveCount(await entries.count());
    await expect(entries.locator("[data-art-placeholder]")).toHaveCount(0);
    const sources = await pictures.evaluateAll((pictures) => Promise.all(pictures.map(async (picture) => {
      if (picture instanceof SVGElement) return picture.querySelector("path")?.getAttribute("d");
      if (!(picture instanceof HTMLImageElement)) throw new Error("그림 요소가 필요합니다.");
      picture.loading = "eager";
      await picture.decode();
      return picture.currentSrc;
    })));
    expect(sources.every(Boolean)).toBe(true);
    expect(new Set(sources).size).toBe(sources.length);
  }
});

test("도감 기물 키는 양쪽 진영의 번들 이미지로 연결된다", async ({ page }) => {
  await page.goto("/");
  const missing = await page.evaluate(async () => {
    const { default: init, compendium } = await import("/src/wasm/chesslayer_web.js");
    const { pieceImage } = await import("/src/PieceImage.tsx");
    await init();
    const [{ pieces }] = JSON.parse(compendium()) as { pieces: { key: string }[] }[];
    return pieces.filter(p => !pieceImage(p.key, 0) || !pieceImage(p.key, 1)).map(p => p.key);
  });
  expect(missing).toEqual([]);
});
