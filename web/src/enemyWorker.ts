import init, { recommend_battle_search } from "./wasm/chesslayer_web";
import type { EnemyCommand } from "./types";

export interface SearchTicket {
  session_id: string;
  revision: string;
  request_id: string;
}

export type EnemyWorkerReply =
  | { ticket: SearchTicket; recommendation: EnemyCommand | null }
  | { error: string };

// The request is serialized by WASM and includes the enemy search mode.
export type BattleSearchRequestJson = string;

self.onmessage = async (event: MessageEvent<BattleSearchRequestJson>) => {
  try {
    await init();
    const response: EnemyWorkerReply = JSON.parse(recommend_battle_search(event.data));
    self.postMessage(response);
  } catch (error) {
    self.postMessage({ error: String(error) } satisfies EnemyWorkerReply);
  }
};
