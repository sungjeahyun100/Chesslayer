import { expect, test, type Page } from "@playwright/test";
import { enterMainHub } from "./helpers/uiRuns";

const profileKey = "chesslayer.profile.v1";

async function seedProfile(page: Page, extraPawns = 0) {
  await page.goto("/");
  await page.evaluate(async ({ profileKey, extraPawns }) => {
    const { default: init, WebProfile } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const profile = new WebProfile();
    try {
      profile.developer_set_meta_currency(2000);
      profile.developer_add_discoveries("pawn", 3);
      for (let i = 0; i < extraPawns; i++) {
        profile.craft("pawn");
      }
      localStorage.setItem(profileKey, profile.export_state());
    } finally {
      profile.free();
    }
  }, { profileKey, extraPawns });
  await page.reload();
  await enterMainHub(page);
}

async function clickCells(page: Page, cells: number[]) {
  for (const cell of cells) {
    await page.locator(`[data-cell="${cell}"]`).click();
  }
}

test("기물 유일성·위치 영속성·E6 폐기·로얄 조건부 원정 시작이 동작한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.setViewportSize({ width: 1440, height: 900 });
  await seedProfile(page, 0);

  const hub = page.getByRole("main", { name: "메인 허브" });
  const board = hub.locator(".board");
  await expect(board.locator(".piece-layer .piece")).toHaveCount(2);

  // Deselect King (5,5 -> cell 60), then move Queen (4,6 -> cell 70) straight north to (4,2 -> cell 26)
  await clickCells(page, [60, 70, 26]);
  await expect(board.locator('.piece[data-actor-id="owned:2"]')).toHaveAttribute("data-actor-square", "e9");

  // Open Compendium by striking lectern (2,2 -> cell 24), then return to hub
  await board.locator('[data-cell="24"]').click();
  const codex = page.getByRole("main", { name: "전술 도감" });
  await expect(codex).toBeVisible();
  await codex.getByRole("button", { name: /돌아가기|닫기|허브/ }).first().click();
  await expect(hub).toHaveAttribute("data-room-id", "main");

  // Positions persisted! Queen STILL at e9, King STILL at f6
  await expect(board.locator('.piece[data-actor-id="owned:2"]')).toHaveAttribute("data-actor-square", "e9");
  await expect(board.locator('.piece[data-actor-id="owned:1"]')).toHaveAttribute("data-actor-square", "f6");

  // Move ONLY Queen north through door (5,0 -> cell 5): move to (5,2 -> 27) -> door (5,0 -> 5)
  await clickCells(page, [27, 5]);
  await expect(hub).toHaveAttribute("data-room-id", "expedition");
  // NO auto-follow! Only Queen is in expedition, NO King, NO E6 trigger!
  await expect(board.locator(".piece-layer .piece")).toHaveCount(1);
  await expect(board.locator('.piece[data-actor-id="owned:2"]')).toHaveCount(1);
  await expect(board.locator('.piece[data-actor-id="owned:1"]')).toHaveCount(0);
  await expect(board.locator(".is-departure-trigger")).toHaveCount(0);

  // Start button is DISABLED because no royal piece is in 8x2
  const startBtn = page.getByRole("button", { name: "원정 시작", exact: true });
  await expect(startBtn).toBeDisabled();

  // Deselect Queen, click South Door (4,6 -> cell 52) camera-only back to main
  await board.locator('[data-actor-id="owned:2"]').first().click();
  await board.locator('[data-cell="52"]').click();
  await expect(hub).toHaveAttribute("data-room-id", "main");
  // Queen is NOT duplicated in main! Only King remains in main
  await expect(board.locator(".piece-layer .piece")).toHaveCount(1);
  await expect(board.locator('.piece[data-actor-id="owned:1"]')).toHaveCount(1);

  // King is auto-selected on camera-only entry back to main -> walk north into expedition (5,0 -> cell 5)
  await clickCells(page, [49, 38, 27, 16, 5]);
  await expect(hub).toHaveAttribute("data-room-id", "expedition");
  await expect(board.locator(".piece-layer .piece")).toHaveCount(2);
  // Now Royal King is inside 8x2 -> '원정 시작' enabled!
  await expect(startBtn).toBeEnabled();
  await startBtn.click();
  await expect(page.locator(".act-map-screen")).toBeVisible();
});

test("뽑기 방에서 나온 기물은 뽑기 방 바닥에 물리 스폰되어 즉시 선택·이동할 수 있다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.setViewportSize({ width: 1440, height: 900 });
  await seedProfile(page, 0);

  const hub = page.getByRole("main", { name: "메인 허브" });
  const board = hub.locator(".board");

  // Walk King south into Draw room (5,5 -> 5,10)
  await clickCells(page, [71, 82, 93, 104, 115]);
  await expect(hub).toHaveAttribute("data-room-id", "draw");
  await expect(board.locator(".piece-layer .piece")).toHaveCount(1); // Just King

  // Move to (3,2 -> 17) and strike gacha machine (3,3 -> 24)
  await clickCells(page, [17, 24]);
  await expect(page.getByRole("dialog")).toHaveCount(0);

  // NEW owned piece spawned physically right inside Draw room!
  await expect(board.locator(".piece-layer .piece")).toHaveCount(2);
  const drawnPiece = board.locator('.piece[data-entity-kind="owned"]:not([data-actor-id="owned:1"])').first();
  await expect(drawnPiece).toBeVisible();
  const drawnBefore = await drawnPiece.getAttribute("data-actor-square");

  // Newly drawn piece is auto-selected -> has legal moves -> move it immediately!
  const legalMove = board.locator('.square[data-move="true"]:not(.is-door)').first();
  await expect(legalMove).toBeVisible();
  await legalMove.click();
  await expect.poll(() => drawnPiece.getAttribute("data-actor-square")).not.toBe(drawnBefore);
});

test("뽑기 장치에서 기물이 뿅 튀어나오는 연출과 함께 뽑기 방 빈칸에 연속 스폰된다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.setViewportSize({ width: 1440, height: 900 });
  await seedProfile(page, 0);

  const hub = page.getByRole("main", { name: "메인 허브" });
  const board = hub.locator(".board");

  // Walk King south into Draw room (5,5 -> 5,10) and stand adjacent to gacha machine (3,2 -> 17)
  await clickCells(page, [71, 82, 93, 104, 115]);
  await expect(hub).toHaveAttribute("data-room-id", "draw");
  await clickCells(page, [17, 24]);

  // Pop-out animation & machine dispense wobble play immediately
  const popFx = board.locator(".lobby-draw-pop-fx");
  await expect(popFx).toBeVisible();
  await expect(popFx.locator(".lobby-draw-pop-burst")).toBeVisible();
  await expect(popFx.locator(".lobby-draw-pop-arc")).toBeVisible();
  await expect(board.locator('.square[data-object-id="draw_machine"]')).toHaveClass(/is-dispensing/);

  // After animation finishes, fx is removed and the drawn piece sits visibly in the draw room
  await expect(popFx).toHaveCount(0);
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(board.locator(".piece-layer .piece")).toHaveCount(2);
  const firstOwned = board.locator('.piece[data-entity-kind="owned"]:not([data-actor-id="owned:1"])').first();
  await expect(firstOwned).toBeVisible();
  await expect(firstOwned).not.toHaveClass(/is-pop-hidden/);
  const firstSq = await firstOwned.getAttribute("data-actor-square");
  expect(firstSq).not.toBe("d4");

  // Select King again and trigger a second draw -> second distinct piece spawns inside draw room
  await board.locator('button[data-actor-id="owned:1"]').click();
  await board.locator('[data-cell="24"]').click();
  await expect(popFx).toBeVisible();
  await expect(popFx).toHaveCount(0);
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(board.locator(".piece-layer .piece")).toHaveCount(3);
  const ownedPieces = board.locator('.piece[data-entity-kind="owned"]:not([data-actor-id="owned:1"])');
  await expect(ownedPieces).toHaveCount(2);
  const sq0 = await ownedPieces.nth(0).getAttribute("data-actor-square");
  const sq1 = await ownedPieces.nth(1).getAttribute("data-actor-square");
  expect(sq0).not.toBe(sq1);
  expect(sq0).not.toBe("d4");
  expect(sq1).not.toBe("d4");
});

test("강화 방·제물 방은 자동 소환 없이 직접 올린 기물을 이중 확인 없이 즉시 처리한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.setViewportSize({ width: 1440, height: 900 });
  await seedProfile(page, 4);

  const hub = page.getByRole("main", { name: "메인 허브" });
  const board = hub.locator(".board");

  // First verify enhance & sacrifice have ZERO auto-spawned inventory pieces (camera-only!)
  await board.locator('[data-cell="60"]').click(); // Deselect King
  await board.locator('[data-cell="55"]').click(); // West door camera-only -> enhance
  await expect(hub).toHaveAttribute("data-room-id", "enhance");
  await expect(board.locator(".piece-layer .piece")).toHaveCount(0);
  await expect(board.locator(".square.has-ritual")).toHaveCount(3);

  await board.locator('[data-cell="27"]').click(); // West door camera-only -> sacrifice
  await expect(hub).toHaveAttribute("data-room-id", "sacrifice");
  await expect(board.locator(".piece-layer .piece")).toHaveCount(0);
  await expect(board.locator(".square.has-ritual")).toHaveCount(1);

  // Camera back to main -> east to inventory (where all 4 pawns physically live)
  await board.locator('[data-cell="27"]').click(); // sacrifice (6,3=27) -> enhance
  await board.locator('[data-cell="35"]').click(); // enhance (8,3=35) -> main
  await board.locator('[data-cell="65"]').click(); // main (10,5=65) -> inventory
  await expect(hub).toHaveAttribute("data-room-id", "inventory");
  await expect(board.locator(".piece-layer .piece")).toHaveCount(4);

  async function walkInventoryPawnToEnhance(startCell: number, endStepsInEnhance: number[]) {
    // Only click startCell if it is not already selected (clicking a selected piece deselects it).
    const startBtn = hub.locator(`[data-cell="${startCell}"]`);
    if ((await startBtn.getAttribute("aria-pressed")) !== "true") {
      await startBtn.click();
    }
    const col = startCell % 9;
    const toCol0: number[] = [];
    for (let c = col - 1; c >= 0; c--) toCol0.push(c);
    await clickCells(page, [...toCol0, 9, 18, 27, 36]);
    await expect(hub).toHaveAttribute("data-room-id", "main");
    // Main spawns at (9,5=64). Route via rank 4 (cells 53..44) around King(5,5=60) to West door (0,5=55)
    await clickCells(page, [53, 52, 51, 50, 49, 48, 47, 46, 45, 44, 55]);
    await expect(hub).toHaveAttribute("data-room-id", "enhance");
    await clickCells(page, endStepsInEnhance);
  }

  // First move Pawn #1 (1,0) through enhance -> sacrifice altar (3,2 -> cell 17)
  // Enhance spawns at (7,3=34); straight west to door (0,3=27) -> sacrifice spawns (5,3=26)
  await walkInventoryPawnToEnhance(1, [33, 32, 31, 30, 29, 28, 27]);
  await expect(hub).toHaveAttribute("data-room-id", "sacrifice");
  const cBeforeSac = await hub.getByLabel("메타 재화").innerText();
  // Move (5,3=26) -> (4,3=25) -> (3,3=24) -> (3,2=17 altar!)
  await clickCells(page, [25, 24, 17]);
  await expect(hub.locator('.square.ritual-sacrifice[data-ritual-ready="true"]')).toBeVisible();
  // Slam altar ONCE -> instant sacrifice, ZERO dialogs, ZERO double-confirm!
  await hub.locator('[data-cell="17"]').click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(hub.locator(".piece-layer .piece")).toHaveCount(0);
  await expect.poll(() => hub.getByLabel("메타 재화").innerText()).not.toBe(cBeforeSac);

  // Return camera to inventory to fetch Pawns #2, #3, #4 for Enhance (Anvil 4,1=13, Left 2,1=11, Right 6,1=15)
  const returnCameraToInventory = async () => {
    await hub.locator('[data-cell="35"]').click(); // enhance east door -> main (note: ensure no selected actor!)
    await hub.locator('[data-cell="65"]').click(); // main east door -> inventory
    await expect(hub).toHaveAttribute("data-room-id", "inventory");
  };
  await hub.locator('[data-cell="27"]').click(); // sacrifice (6,3=27) -> enhance
  await returnCameraToInventory();

  // Pawn #2 (cell 2) -> enhance right offering (6,1 -> 15): (7,3=34)->(6,3=33)->(6,2=24)->(6,1=15)
  await walkInventoryPawnToEnhance(2, [33, 24, 15]);
  await hub.locator('[data-cell="15"]').click(); // deselect
  await returnCameraToInventory();

  // Pawn #3 (cell 3) -> enhance anvil target (4,1 -> 13): (7,3=34)->(6,3=33)->(5,3=32)->(4,3=31)->(4,2=22)->(4,1=13)
  await walkInventoryPawnToEnhance(3, [33, 32, 31, 22, 13]);
  await hub.locator('[data-cell="13"]').click(); // deselect
  await returnCameraToInventory();

  // Pawn #4 (cell 4) -> enhance left offering (2,1 -> 11): (7,3=34)->...->(2,3=29)->(2,2=20)->(2,1=11)
  await walkInventoryPawnToEnhance(4, [33, 32, 31, 30, 29, 20, 11]);
  // All 3 ritual slots filled -> ready glow active!
  await expect(hub.locator('.square.ritual-anvil[data-ritual-ready="true"]')).toBeVisible();
  // Slam Anvil ONCE -> ZERO dialogs, ZERO double-confirm, 2 offerings consumed & target upgraded in place!
  await hub.locator('[data-cell="13"]').click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(hub.locator(".piece-layer .piece")).toHaveCount(1);
  await expect(hub.locator('.piece[data-actor-square="e6"]')).toBeVisible();
});

test("설정 즉시 열기·선택 해제·업기/우클릭 이동·킹/퀸 강화·제작대 검색·개발자 추가가 동작한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.setViewportSize({ width: 1440, height: 900 });
  await seedProfile(page, 2);

  const hub = page.getByRole("main", { name: "메인 허브" });
  const board = hub.locator(".board");

  // 1. Direct click on settings tile (8,2 -> cell 30) opens settings without moving King from (5,5 -> 60)
  await expect(board.locator('.piece[data-actor-id="owned:1"]')).toHaveAttribute("data-actor-square", "f6");
  await board.locator('[data-cell="30"]').click();
  const settingsRegion = hub.getByRole("region", { name: "설정" });
  await expect(settingsRegion).toBeVisible();
  await expect(board.locator('.piece[data-actor-id="owned:1"]')).toHaveAttribute("data-actor-square", "f6");
  await settingsRegion.getByRole("button", { name: "닫기" }).click();
  await expect(settingsRegion).toHaveCount(0);

  // 2. Deselect on illegal square (e.g. King at (5,5=60), click (1,1=12) which is not a legal King move)
  await expect(board.locator('[data-cell="60"]')).toHaveAttribute("aria-pressed", "true");
  await board.locator('[data-cell="12"]').click();
  await expect(board.locator('[data-cell="60"]')).toHaveAttribute("aria-pressed", "false");

  // Reselect King and deselect on empty viewport space
  await board.locator('[data-cell="60"]').click();
  await expect(board.locator('[data-cell="60"]')).toHaveAttribute("aria-pressed", "true");
  await hub.locator(".hub-room-viewport").click({ position: { x: 12, y: 12 } });
  await expect(board.locator('[data-cell="60"]')).toHaveAttribute("aria-pressed", "false");

  // 3A. No separate '기물 업기' button; capture-motion carry & double-click/button drop mode
  await expect(hub.getByRole("button", { name: "기물 업기" })).toHaveCount(0);
  await expect(board.locator('[data-cell="60"]')).toHaveAttribute("aria-pressed", "false");
  // Select King (60) -> Queen (70) is in King's movement range and marked as carry target
  await board.locator('[data-cell="60"]').click();
  await expect(board.locator('[data-cell="70"]')).toHaveAttribute("data-carry-target", "true");
  // Capture Queen -> King moves to (70 / e5) carrying Queen
  await board.locator('[data-cell="70"]').click();
  await expect(board.locator('.piece[data-actor-id="owned:1"]')).toHaveAttribute("data-actor-square", "e5");
  await expect(board.locator('.piece[data-actor-id="owned:2"]')).toHaveCount(0);
  await expect(hub.locator(".lobby-carried-mini")).toHaveCount(1);

  // Double-click carrying King enters drop mode with guidance & highlights; Escape cancels
  await board.locator('[data-cell="70"]').dblclick();
  await expect(hub.locator(".hub-room-toast.is-drop-guide")).toBeVisible();
  await expect(board.locator(".square.is-drop-target").first()).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(hub.locator(".hub-room-toast.is-drop-guide")).toHaveCount(0);
  await expect(hub.locator(".lobby-carried-mini")).toHaveCount(1);

  // Clicking non-drop square cancels drop mode without dropping
  await board.locator('[data-cell="70"]').dblclick();
  await expect(hub.locator(".hub-room-toast.is-drop-guide")).toBeVisible();
  await board.locator('[data-cell="70"]').click();
  await expect(hub.locator(".hub-room-toast.is-drop-guide")).toHaveCount(0);
  await expect(hub.locator(".lobby-carried-mini")).toHaveCount(1);

  // Q key toggles drop mode on/off without dropping
  await page.keyboard.press("q");
  await expect(hub.locator(".hub-room-toast.is-drop-guide")).toBeVisible();
  await expect(board.locator(".square.is-drop-target").first()).toBeVisible();
  await page.keyboard.press("q");
  await expect(hub.locator(".hub-room-toast.is-drop-guide")).toHaveCount(0);
  await expect(hub.locator(".lobby-carried-mini")).toHaveCount(1);

  // Enlarged '내려놓기' button also enters drop mode -> click highlighted square (60) to drop Queen there
  await hub.getByRole("button", { name: "내려놓기", exact: true }).click();
  await expect(hub.locator(".hub-room-toast.is-drop-guide")).toBeVisible();
  await expect(board.locator('[data-cell="60"]')).toHaveClass(/is-drop-target/);
  await board.locator('[data-cell="60"]').click();
  await expect(board.locator('.piece[data-actor-id="owned:2"]')).toHaveCount(1);
  await expect(board.locator('.piece[data-actor-id="owned:2"]')).toHaveAttribute("data-actor-square", "f6");
  await expect(board.locator('.piece[data-actor-id="owned:1"]')).toHaveAttribute("data-actor-square", "e5");

  // 3B. Right-click teleport Royal King to enhance room, and check I-key inspection on Queen
  await board.locator('[data-cell="70"]').click({ button: "right" });
  await hub.getByRole("menu").getByRole("menuitem", { name: "강화 방" }).click();
  await expect(board.locator('.piece[data-actor-id="owned:1"]')).toHaveCount(0);

  // I-key inspection still works without conflict!
  await board.locator('button[data-actor-id="owned:2"]').click();
  await page.keyboard.press("i");
  await expect(page.locator(".piece-inspection-overlay")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.locator(".piece-inspection-overlay")).toHaveCount(0);

  // 4. Go camera-only to inventory -> teleport 2 pawns to enhance -> enhance Royal King permanently!
  await board.locator('button[data-actor-id="owned:2"]').click(); // deselect queen
  await board.locator('[data-cell="65"]').click(); // east door -> inventory
  await expect(hub).toHaveAttribute("data-room-id", "inventory");
  await expect(board.locator(".piece-layer .piece")).toHaveCount(2);

  // Teleport both pawns to enhance
  await board.locator('[data-cell="1"]').click({ button: "right" });
  await hub.getByRole("menu").getByRole("menuitem", { name: "강화 방" }).click();
  await board.locator('[data-cell="2"]').click({ button: "right" });
  await hub.getByRole("menu").getByRole("menuitem", { name: "강화 방" }).click();
  await expect(board.locator(".piece-layer .piece")).toHaveCount(0);

  // 6. Use HUD gear button (works in any room) -> enable dev mode -> add a piece straight to inventory
  await hub.getByRole("button", { name: "설정", exact: true }).click();
  await expect(settingsRegion).toBeVisible();
  await settingsRegion.getByRole("button", { name: /개발자 모드/ }).click();
  await settingsRegion.locator(".hub-developer summary").click();
  const addForm = settingsRegion.locator(".hub-dev-add-form");
  await addForm.locator('input[type="search"]').fill("knight");
  await addForm.getByRole("button", { name: "인벤토리에 추가" }).click();
  await expect(board.locator('.piece[data-piece-key="knight"]')).toHaveCount(1);
  await settingsRegion.getByRole("button", { name: "닫기" }).click();

  // Check Sacrifice & Enhance rooms:
  await hub.locator('[data-cell="36"]').click(); // west door -> main
  await expect(hub).toHaveAttribute("data-room-id", "main");
  await board.locator('button[data-actor-id="owned:2"]').click(); // deselect queen so door is camera-only
  await hub.locator('[data-cell="55"]').click(); // west door -> enhance
  await expect(hub).toHaveAttribute("data-room-id", "enhance");
  await expect(board.locator('.piece[data-actor-id="owned:1"]')).toHaveCount(1);
  await expect(board.locator('.piece[data-piece-key="pawn"]')).toHaveCount(2);

  // Move the 2 pawns (spawned on e5=22 and e6=13) onto offering altars (2,1=11 and 6,1=15) using carry+drop!
  const pawnButtons = board.locator('button[data-actor-id^="owned:"]:not([data-actor-id="owned:1"])');
  await expect(pawnButtons).toHaveCount(2);
  const firstPawnCell = Number(await pawnButtons.nth(0).getAttribute("data-cell"));
  await board.locator(`[data-cell="${firstPawnCell}"]`).click({ button: "right" });
  await hub.getByRole("menu").getByRole("menuitem", { name: "업고 이동" }).click();
  // While already carrying one piece, no other actor can be marked as a carry target
  await expect(board.locator('.square[data-carry-target="true"]')).toHaveCount(0);
  await hub.getByRole("button", { name: "내려놓기", exact: true }).click();
  await expect(hub.locator(".hub-room-toast.is-drop-guide")).toBeVisible();
  await board.locator('[data-cell="11"]').click(); // drop pawn #1 on left offering altar
  await expect(board.locator('.square[data-cell="11"][data-actor-id^="owned:"]')).toHaveCount(1);

  const secondPawnCell = Number(
    await board.locator('button[data-actor-id^="owned:"]:not([data-actor-id="owned:1"]):not([data-cell="11"])').first().getAttribute("data-cell"),
  );
  await board.locator(`[data-cell="${secondPawnCell}"]`).click({ button: "right" });
  await hub.getByRole("menu").getByRole("menuitem", { name: "업고 이동" }).click();
  await hub.getByRole("button", { name: "내려놓기", exact: true }).click();
  await expect(hub.locator(".hub-room-toast.is-drop-guide")).toBeVisible();
  await board.locator('[data-cell="15"]').click(); // drop pawn #2 on right offering altar
  await expect(board.locator('.square[data-cell="15"][data-actor-id^="owned:"]')).toHaveCount(1);

  // Move Royal King straight up to Anvil (4,1=13) — King is at (4,3=31)
  const kingBtn = board.locator('button[data-actor-id="owned:1"]');
  if ((await kingBtn.getAttribute("aria-pressed")) !== "true") {
    await kingBtn.click();
  }
  await board.locator('[data-cell="22"]').click();
  await board.locator('[data-cell="13"]').click();
  await expect(board.locator('.piece[data-actor-id="owned:1"]')).toHaveAttribute("data-actor-square", "e6");
  // Check that Royal King shows multiple upgrade branch chips (킹 -> 레이싱 킹 등)
  await expect(hub.locator(".hub-room-footer").getByRole("button", { name: /^→ / }).first()).toBeVisible();

  // Enhance Ready! Click Enhance Slam once -> Royal King permanently upgrades (not "king" anymore!)
  await expect(hub.locator('.square.ritual-anvil[data-ritual-ready="true"]')).toBeVisible();
  await hub.getByRole("button", { name: "강화 타격", exact: true }).click();
  await expect(board.locator('.piece[data-piece-key="pawn"]')).toHaveCount(0);
  await expect(board.locator('.piece[data-actor-id="owned:1"]')).not.toHaveAttribute("data-piece-key", "king");

  // 5. Navigate to workshop & double-click workbench (3,3=24) to open quick search modal
  await board.locator('button[data-actor-id="owned:1"]').click(); // deselect
  await hub.locator('[data-cell="35"]').click(); // east door -> main
  await expect(hub).toHaveAttribute("data-room-id", "main");
  await hub.locator('[data-cell="115"]').click(); // south door -> draw
  await expect(hub).toHaveAttribute("data-room-id", "draw");
  await hub.locator('[data-cell="27"]').click(); // east door -> workshop
  await expect(hub).toHaveAttribute("data-room-id", "workshop");
  await board.locator('[data-cell="24"]').dblclick();
  const searchDialog = page.getByRole("dialog", { name: "제작 기물 검색" });
  await expect(searchDialog).toBeVisible();
  await searchDialog.getByRole("searchbox", { name: "제작 기물 이름 검색" }).fill("폰");
  await expect(searchDialog.locator(".hub-search-row").first()).toContainText("폰");
  await searchDialog.locator(".hub-search-row").first().click();
  await expect(searchDialog).toHaveCount(0);
});

test("Q 키 내려놓기 진입 시 원형 손으로 던져서 내려놓는 모션이 재생된다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.setViewportSize({ width: 1440, height: 900 });
  await seedProfile(page, 0);

  const hub = page.getByRole("main", { name: "메인 허브" });
  const board = hub.locator(".board");

  // King (60) capture-carries Queen (70)
  await board.locator('[data-cell="70"]').click();
  await expect(hub.locator(".lobby-carried-mini")).toHaveCount(1);

  // Press Q to enter drop mode, then drop Queen onto cell 60 (f6)
  await page.keyboard.press("q");
  await expect(hub.locator(".hub-room-toast.is-drop-guide")).toBeVisible();
  await expect(board.locator('[data-cell="60"]')).toHaveClass(/is-drop-target/);
  await board.locator('[data-cell="60"]').click();

  // Circle-hand throw animation appears immediately and finishes cleanly
  const throwFx = board.locator(".lobby-throw-fx");
  await expect(throwFx).toBeVisible();
  await expect(throwFx.locator(".lobby-throw-hand")).toBeVisible();
  await expect(throwFx.locator(".lobby-throw-arc")).toBeVisible();
  await expect(throwFx).toHaveCount(0);
  await expect(board.locator('.piece[data-actor-id="owned:2"]')).toHaveAttribute("data-actor-square", "f6");
  await expect(board.locator('.piece[data-actor-id="owned:2"]')).not.toHaveClass(/is-throw-hidden/);
});

async function dragCellToCell(page: Page, fromCell: number, toCell: number) {
  const from = await page.locator(`[data-cell="${fromCell}"]`).boundingBox();
  const to = await page.locator(`[data-cell="${toCell}"]`).boundingBox();
  if (!from || !to) throw new Error(`Missing cell bounds for ${fromCell} -> ${toCell}`);
  await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
  await page.mouse.down();
  await page.mouse.move(to.x + to.width / 2, to.y + to.height / 2, { steps: 6 });
  await page.mouse.up();
}

test("기물 드래그 앤 드롭 이동·막힌 칸 복귀·문 진입·원정 편성·우클릭 방 텔레포트가 동작한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.setViewportSize({ width: 1440, height: 900 });
  await seedProfile(page, 0);

  const hub = page.getByRole("main", { name: "메인 허브" });
  const board = hub.locator(".board");

  // 1. Drag King (5,5=60 -> f6) to walkable square (2,5=57 -> c6)
  await expect(board.locator('.piece[data-actor-id="owned:1"]')).toHaveAttribute("data-actor-square", "f6");
  await dragCellToCell(page, 60, 57);
  await expect(board.locator('.piece[data-actor-id="owned:1"]')).toHaveAttribute("data-actor-square", "c6");

  // 2. Drag King onto occupied square (Queen at 4,6=70) -> snaps back without moving
  await dragCellToCell(page, 57, 70);
  await expect(board.locator('.piece[data-actor-id="owned:1"]')).toHaveAttribute("data-actor-square", "c6");
  await expect(board.locator('.piece[data-actor-id="owned:2"]')).toHaveAttribute("data-actor-square", "e5");

  // 3. Drag King onto north door (5,0=5) -> enters expedition room with King
  await dragCellToCell(page, 57, 5);
  await expect(hub).toHaveAttribute("data-room-id", "expedition");
  await expect(board.locator('.piece[data-actor-id="owned:1"]')).toHaveCount(1);

  // 4. Drag King inside expedition room out of 8x2 zone (rank 3 -> cell 28) then back into 8x2 (4,5 -> cell 44)
  const startBtn = page.getByRole("button", { name: "원정 시작", exact: true });
  await expect(startBtn).toBeEnabled();
  await dragCellToCell(page, 44, 28);
  await expect(startBtn).toBeDisabled();
  await dragCellToCell(page, 28, 44);
  await expect(startBtn).toBeEnabled();
  await expect(board.locator('.piece[data-actor-id="owned:1"]')).toHaveAttribute("data-actor-square", "e2");

  // 5. Right-click King -> click outside closes menu -> right-click again & teleport to main
  await board.locator('[data-cell="44"]').click({ button: "right" });
  const menu = hub.getByRole("menu");
  await expect(menu).toBeVisible();
  await hub.locator(".hub-room-viewport").click({ position: { x: 12, y: 12 } });
  await expect(menu).toHaveCount(0);

  await board.locator('[data-cell="44"]').click({ button: "right" });
  await expect(menu).toBeVisible();
  await menu.getByRole("menuitem", { name: "중앙 메인 로비" }).click();
  await expect(board.locator('.piece[data-actor-id="owned:1"]')).toHaveCount(0);

  // Camera-only through south door (4,6=52) to main -> verify King arrived there!
  await board.locator('[data-cell="52"]').click();
  await expect(hub).toHaveAttribute("data-room-id", "main");
  await expect(board.locator('.piece[data-actor-id="owned:1"]')).toHaveCount(1);
});

test("귀속 표식 표시, 계승 방 로얄 이전, 기존 기본 기물 희생이 동작한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.setViewportSize({ width: 1440, height: 900 });
  await seedProfile(page, 1);

  const hub = page.getByRole("main", { name: "메인 허브" });
  const board = hub.locator(".board");

  // Both starter King and Queen display the 귀속 mark, and footer explains preservation.
  await expect(board.locator('.piece[data-actor-id="owned:1"] .bound-mark')).toHaveText("귀속");
  await expect(board.locator('.piece[data-actor-id="owned:2"] .bound-mark')).toHaveText("귀속");
  await expect(hub.locator(".hub-footer-pill.is-bound")).toContainText("귀속 기물");

  // Queen (bound, non-royal) can be sacrificed in sacrifice room!
  await board.locator('[data-cell="70"]').click({ button: "right" });
  await hub.getByRole("menu").getByRole("menuitem", { name: "제물 방" }).click();
  await board.locator('[data-cell="60"]').click(); // deselect king so door clicks are camera-only
  await board.locator('[data-cell="55"]').click(); // west -> enhance
  await expect(hub).toHaveAttribute("data-room-id", "enhance");
  await board.locator('[data-cell="27"]').click(); // west -> sacrifice
  await expect(hub).toHaveAttribute("data-room-id", "sacrifice");
  // Queen spawned at (3,3=24) -> auto-selected on camera-only entry, move up to altar (3,2=17)
  const queenSquare = board.locator('[data-cell="24"]');
  if ((await queenSquare.getAttribute("aria-pressed")) !== "true") {
    await queenSquare.click();
  }
  await board.locator('[data-cell="17"]').click();
  await expect(hub.locator('.square.ritual-sacrifice[data-ritual-ready="true"]')).toBeVisible();
  await hub.getByRole("button", { name: /희생 타격/ }).click();
  await expect(board.locator('.piece[data-actor-id="owned:2"]')).toHaveCount(0);

  // Navigate to succession room (south door of sacrifice room at 3,6=45)
  await board.locator('[data-cell="45"]').click();
  await expect(hub).toHaveAttribute("data-room-id", "succession");

  // Return to inventory camera-only to teleport pawn (owned:3) to succession room
  await board.locator('[data-cell="3"]').click(); // north -> sacrifice
  await board.locator('[data-cell="27"]').click(); // east -> enhance
  await board.locator('[data-cell="35"]').click(); // east -> main
  await board.locator('[data-cell="65"]').click(); // east -> inventory
  await expect(hub).toHaveAttribute("data-room-id", "inventory");

  // Teleport pawn (owned:3) to succession room
  await board.locator('[data-cell="1"]').click({ button: "right" });
  await hub.getByRole("menu").getByRole("menuitem", { name: "계승 방" }).click();
  await expect(board.locator(".piece-layer .piece")).toHaveCount(0);

  // Return camera to succession room
  await board.locator('[data-cell="36"]').click(); // west -> main
  await board.locator('[data-cell="55"]').click(); // west -> enhance
  await board.locator('[data-cell="27"]').click(); // west -> sacrifice
  await board.locator('[data-cell="45"]').click(); // south -> succession
  await expect(hub).toHaveAttribute("data-room-id", "succession");

  // Pawn lands on the crown altar (3,3=24) -> transfer royal!
  await expect(board.locator('.piece[data-actor-id="owned:3"]')).not.toHaveAttribute("data-royal", "true");
  await expect(hub.locator('.square.ritual-succession[data-ritual-ready="true"]')).toBeVisible();
  await hub.getByRole("button", { name: /로얄 계승/ }).click();
  await expect(board.locator('.piece[data-actor-id="owned:3"]')).toHaveAttribute("data-royal", "true");
  await expect(board.locator('.piece[data-actor-id="owned:3"] .royal-mark')).toHaveText("★");

  // Former royal King (owned:1) can now be sacrificed!
  await board.locator('[data-cell="3"]').click(); // north -> sacrifice
  await board.locator('[data-cell="27"]').click(); // east -> enhance
  await board.locator('[data-cell="35"]').click(); // east -> main
  await board.locator('[data-cell="60"]').click({ button: "right" });
  await hub.getByRole("menu").getByRole("menuitem", { name: "제물 방" }).click();
  await board.locator('[data-cell="55"]').click(); // west -> enhance
  await board.locator('[data-cell="27"]').click(); // west -> sacrifice
  await expect(hub).toHaveAttribute("data-room-id", "sacrifice");
  const kingSquare = board.locator('[data-cell="24"]');
  if ((await kingSquare.getAttribute("aria-pressed")) !== "true") {
    await kingSquare.click();
  }
  await board.locator('[data-cell="17"]').click(); // move king to altar
  await expect(hub.locator('.square.ritual-sacrifice[data-ritual-ready="true"]')).toBeVisible();
  await hub.getByRole("button", { name: /희생 타격/ }).click();
  await expect(board.locator('.piece[data-actor-id="owned:1"]')).toHaveCount(0);
});

test("원정 편성 방 오른쪽 승천 조건 패널은 선택 단계와 동기화되고 반응형으로 배치된다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/");
  await page.evaluate(async ({ profileKey }) => {
    const { default: init, WebProfile } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const profile = new WebProfile();
    try {
      const save = JSON.parse(profile.export_state());
      save.max_ascension_unlocked = 3;
      localStorage.setItem(profileKey, JSON.stringify(save));
    } finally {
      profile.free();
    }
  }, { profileKey });
  await page.reload();
  await enterMainHub(page);

  const hub = page.getByRole("main", { name: "메인 허브" });
  const board = hub.locator(".lobby-chess-board");

  // Walk into expedition room via north door (5,0 -> cell 5)
  await clickCells(page, [49, 38, 27, 16, 5]);
  await expect(hub).toHaveAttribute("data-room-id", "expedition");

  const panel = hub.getByRole("complementary", { name: "승천 단계 조건" });
  await expect(panel).toBeVisible();
  await expect(panel.getByRole("heading", { name: "승천 단계 조건" })).toBeVisible();
  await expect(panel).toContainText("제약 없음");

  const levelButtons = panel.locator(".hub-ascension-item");
  await expect(levelButtons).toHaveCount(4);
  await expect(levelButtons.nth(0)).toHaveAttribute("aria-pressed", "true");

  // Select level 1 via panel and confirm state syncs with footer pill and summary
  await levelButtons.nth(1).click();
  await expect(levelButtons.nth(1)).toHaveAttribute("aria-pressed", "true");
  await expect(levelButtons.nth(1)).toContainText("전투 제한 시간");
  await expect(levelButtons.nth(1)).toContainText("3분");
  await expect(panel).toContainText("누적 제약 1개");
  await expect(hub.locator(".hub-footer-pill-bar")).toContainText("승천 1");

  // Select level 2 -> level 1 becomes cumulative ("적용 중")
  await levelButtons.nth(2).click();
  await expect(levelButtons.nth(2)).toHaveAttribute("aria-pressed", "true");
  await expect(levelButtons.nth(1)).toContainText("적용 중");
  await expect(levelButtons.nth(2)).toContainText("+15%");
  await expect(levelButtons.nth(2)).toContainText("+20%");
  await levelButtons.nth(3).click();
  await expect(levelButtons.nth(3)).toContainText("자동 부활");
  await expect(levelButtons.nth(2)).toContainText("적용 중");

  // Desktop: panel sits cleanly to the right of the board without overlap
  const boardBox = await board.boundingBox();
  const panelBox = await panel.boundingBox();
  expect(boardBox).not.toBeNull();
  expect(panelBox).not.toBeNull();
  expect(panelBox!.x).toBeGreaterThanOrEqual(boardBox!.x + boardBox!.width - 1);

  // Mobile: panel stacks below the board with no horizontal overflow
  await page.setViewportSize({ width: 390, height: 844 });
  const mobileBoardBox = await board.boundingBox();
  const mobilePanelBox = await panel.boundingBox();
  expect(mobileBoardBox).not.toBeNull();
  expect(mobilePanelBox).not.toBeNull();
  expect(mobilePanelBox!.y).toBeGreaterThanOrEqual(mobileBoardBox!.y + mobileBoardBox!.height - 1);
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
});
