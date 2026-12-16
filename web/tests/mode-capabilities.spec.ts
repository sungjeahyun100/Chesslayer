import { expect, test } from "@playwright/test";
import type { Command, Snapshot } from "../src/types";

test("카드 없는 마나 모드에서 행마 비용·소모품·보상을 공용 화면으로 조작한다", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/");
  await page.evaluate(async () => {
    const { default: init, WebGame } = await import("/src/wasm/chesslayer_web.js");
    await init();
    const battle = WebGame.start_simulator(JSON.stringify({
      squad: "avenger", encounter: 0, seed: 1, deck: [], relics: [], upgrades: [],
    }));
    const base: Snapshot = JSON.parse(battle.snapshot());
    battle.free();
    const king = base.pieces.find((piece) => piece.cell === 60)!;
    const testMode = "mana_test";
    let state: Snapshot = {
      ...base,
      game_mode: testMode,
      squad_id: testMode,
      character: "마나 테스트 부대",
      capabilities: {
        has_cards: false, can_end_turn: true, uses_mana_movement: true,
        uses_move_rights: false, has_inventory: true,
      },
      mode_state: undefined,
      mana: 0,
      resources: { mana: { amount: 6, pays_for_movement: true, policy: {
        initial: 6, turn_start: { kind: "add", amount: 4 },
      } } },
      pieces: [{ ...king, move_mana_cost: 3 }, ...base.pieces.filter((piece) => piece.royal && piece.owner === 1)],
      moves: [{ from: 60, to: 61, promotion: null, mana_cost: 3 }],
      inventory: [{
        id: "healing_tonic", name: "회복약", description: "선택한 기물을 회복합니다.",
        image: "pot_of_greed", quantity: 1, usable: true, targets: [{ type: "piece", id: king.id }],
      }],
    };
    const commands: Command[] = [];
    Reflect.set(window, "submittedCommands", commands);
    WebGame.start_game_mode = () => ({
      set_developer_mode() {},
      free() {},
      export_state: () => JSON.stringify(state),
      snapshot: () => JSON.stringify(state),
      dispatch(payload: string) {
        const command: Command = JSON.parse(payload);
        commands.push(command);
        switch (command.type) {
          case "use_item":
            state = { ...state, inventory: [] };
            break;
          case "end_turn":
            state = {
              ...state, phase: "reward", capabilities: { ...state.capabilities, can_end_turn: false },
              reward_continuation: "map", can_continue_reward: false, can_claim_upgrade: false,
              reward_offers: [{
                id: 42, claimed: false, can_claim: true,
                reward: { type: "custom", definition: {
                  kind: "item", name: "마나 물약", description: "마나를 회복합니다.", data: null,
                } },
              }],
            };
            break;
          case "claim_reward_offer":
            if (command.id === 42) {
              state = {
                ...state, can_continue_reward: true,
                reward_offers: state.reward_offers.map((offer) => ({ ...offer, claimed: true, can_claim: false })),
              };
            }
            break;
          default:
            throw new Error(`Unexpected command: ${payload}`);
        }
        return JSON.stringify(state);
      },
    }) as unknown as InstanceType<typeof WebGame>;
  });

  await page.getByRole("button", { name: "새 게임 시작" }).click();
  await page.locator("button.character").first().click();
  await page.getByRole("button", { name: "런 시작" }).click();
  await expect(page.locator('main[data-game-mode="mana_test"]')).toBeVisible();
  await expect(page.locator(".hand")).toHaveCount(0);
  await expect(page.getByTestId("mana-readout").locator("strong")).toHaveText("6");
  await page.locator('.board .square[data-square="e1"]').click();
  await expect(page.locator('.board .square[data-square="f1"]')).toHaveAttribute("data-mana-cost", "3");
  await expect(page.getByRole("region", { name: "아군 기물 정보" })).toContainText("행마 마나 3");

  const inventory = page.getByRole("region", { name: "소모품" });
  await inventory.getByRole("button", { name: /회복약/ }).click();
  await page.locator('.board .square[data-square="e1"][data-item-target="true"]').click();
  await expect(inventory).toHaveCount(0);

  await page.getByRole("button", { name: "턴 종료", exact: true }).click();
  const rewards = page.getByRole("dialog", { name: "전투 승리" });
  const offer = rewards.getByRole("button", { name: /마나 물약/ });
  const continueButton = rewards.getByRole("button", { name: /다음으로 진행/ });
  await expect(offer).toBeEnabled();
  await expect(continueButton).toBeDisabled();
  await expect(rewards.getByRole("button", { name: "기물 강화" })).toHaveCount(0);
  await offer.click();
  await expect(offer).toBeDisabled();
  await expect(offer).toContainText("획득 완료");
  await expect(continueButton).toBeEnabled();

  const commands = await page.evaluate(() => Reflect.get(window, "submittedCommands"));
  expect(commands).toEqual([
    { type: "use_item", id: "healing_tonic", target: { type: "piece", id: 5 } },
    { type: "end_turn" },
    { type: "claim_reward_offer", id: 42 },
  ]);
});
