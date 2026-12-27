import type { Ability, Snapshot } from "../types";

type EnemyIntent =
  | { type: "move" }
  | { type: "ability"; ability: Ability["id"]; name: string }
  | { type: "wait" };

function intentLabel(intent: EnemyIntent): string {
  switch (intent.type) {
    case "move":
      return "행마";
    case "ability":
      return intent.name;
    case "wait":
      return "대기";
  }
}

function IntentIcon({ type }: { type: EnemyIntent["type"] }) {
  switch (type) {
    case "move":
      return (
        <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <path d="M3 8h10" />
          <path d="m9 4 4 4-4 4" />
        </svg>
      );
    case "ability":
      return (
        <svg viewBox="0 0 16 16" width="14" height="14" fill="currentColor" aria-hidden="true">
          <path d="M8 1.5 9.7 6.3 14.5 8 9.7 9.7 8 14.5 6.3 9.7 1.5 8 6.3 6.3Z" />
        </svg>
      );
    case "wait":
      return (
        <svg viewBox="0 0 16 16" width="14" height="14" fill="currentColor" aria-hidden="true">
          <rect x="4" y="3.5" width="2.5" height="9" rx="0.8" />
          <rect x="9.5" y="3.5" width="2.5" height="9" rx="0.8" />
        </svg>
      );
  }
}

/**
 * Displays announced monster action types for the upcoming enemy turn.
 */
export function EnemyIntentPanel({ state }: { state: Snapshot & { enemy_intents?: EnemyIntent[] } }) {
  const intents = state.enemy_intents;
  if (state.phase !== "combat" || !Array.isArray(intents) || intents.length === 0) {
    return null;
  }

  return (
    <aside className="enemy-intent-rail" aria-label="몬스터 행동 예고">
      <section
        className="enemy-intent-panel"
        role="status"
        aria-live="polite"
        data-testid="enemy-intent"
      >
        <h2 className="enemy-intent-heading">다음 행동</h2>
        <ol className="enemy-intent-list">
          {intents.map((intent, index) => (
            <li
              key={index}
              className={`enemy-intent-item intent-${intent.type}`}
              data-intent-type={intent.type}
            >
              {intents.length > 1 && (
                <span className="enemy-intent-order" aria-hidden="true">
                  {index + 1}
                </span>
              )}
              <span className="enemy-intent-icon" aria-hidden="true">
                <IntentIcon type={intent.type} />
              </span>
              <span className="enemy-intent-name">{intentLabel(intent)}</span>
            </li>
          ))}
        </ol>
      </section>
    </aside>
  );
}
