import init, { WebGame } from "./wasm/chesslayer_web";
import type { EnemyCommand } from "./types";

self.onmessage = async (event: MessageEvent<string>) => {
  try {
    await init();
    const game = WebGame.restore(event.data);
    try {
      const choice: EnemyCommand | null = JSON.parse(game.recommend_enemy_battle());
      self.postMessage({ choice });
    } finally {
      game.free();
    }
  } catch (error) {
    self.postMessage({ error: String(error) });
  }
};
