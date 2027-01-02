import type { AscensionEntry } from "../types";
import { HubIcon } from "./HubIcon";

type AscensionCondition = {
  label: string;
  value: string;
};

export type HubAscensionPanelProps = {
  entries: AscensionEntry[];
  selectedLevel: number;
  maxUnlocked: number;
  developerMode: boolean;
  locked: boolean;
  formationCount: number;
  formationCapacity: number;
  royalInFormation: boolean;
  onSelectLevel: (level: number) => void;
};

function formatDuration(ms: number): string {
  if (ms % 60_000 === 0) {
    return `${ms / 60_000}분`;
  }
  return `${Math.ceil(ms / 1000)}초`;
}

function getNewConditions(
  entry: AscensionEntry,
  prev: AscensionEntry | undefined,
): AscensionCondition[] {
  if (entry.level === 0) return [];
  const added: AscensionCondition[] = [];
  if (
    entry.battle_time_limit_ms != null &&
    entry.battle_time_limit_ms !== prev?.battle_time_limit_ms
  ) {
    added.push({
      label: "전투 제한 시간(아군 턴 누적)",
      value: formatDuration(entry.battle_time_limit_ms),
    });
  }
  if (entry.enemy_budget_bonus_percent && entry.enemy_budget_bonus_percent !== prev?.enemy_budget_bonus_percent) {
    added.push({ label: "일반·정예 적 편성 예산", value: `+${entry.enemy_budget_bonus_percent}%` });
  }
  if (entry.shop_markup_percent && entry.shop_markup_percent !== prev?.shop_markup_percent) {
    added.push({ label: "상점 가격·새로고침", value: `+${entry.shop_markup_percent}%` });
  }
  if (!entry.revive_on_floor_change && prev?.revive_on_floor_change !== false) {
    added.push({ label: "층 이동 시 자동 부활", value: "없음" });
  }
  return added;
}

function countActiveConditions(entry: AscensionEntry | undefined): number {
  if (!entry) return 0;
  return getNewConditions(entry, undefined).length;
}

export function HubAscensionPanel({
  entries,
  selectedLevel,
  maxUnlocked,
  developerMode,
  locked,
  formationCount,
  formationCapacity,
  royalInFormation,
  onSelectLevel,
}: HubAscensionPanelProps) {
  const sortedEntries = [...entries].sort((a, b) => a.level - b.level);
  const selectedEntry = sortedEntries.find((entry) => entry.level === selectedLevel);
  const activeCount = countActiveConditions(selectedEntry);

  return (
    <aside className="hub-ascension-panel" aria-label="승천 단계 조건">
      <header className="hub-ascension-head">
        <div className="hub-ascension-title-row">
          <HubIcon name="ascent" size={16} />
          <h2>승천 단계 조건</h2>
        </div>
        <div className="hub-ascension-summary">
          <span className="hub-ascension-level-pill">승천 {selectedLevel}단계</span>
          <span className="hub-ascension-count">
            {activeCount > 0 ? `누적 제약 ${activeCount}개` : "제약 없음"}
          </span>
        </div>
      </header>

      <ol className="hub-ascension-list">
        {sortedEntries.map((entry, index) => {
          const prev = index > 0 ? sortedEntries[index - 1] : undefined;
          const newConditions = getNewConditions(entry, prev);
          const entryActiveCount = countActiveConditions(entry);
          const isUnlocked = developerMode || entry.level <= maxUnlocked;
          const isSelected = entry.level === selectedLevel;
          const isCumulative = entry.level < selectedLevel;

          let stateClass = "is-upcoming";
          let badgeText = "해금됨";
          if (isSelected) {
            stateClass = "is-selected";
            badgeText = newConditions.length > 0 ? "신규 적용" : "현재 선택";
          } else if (isCumulative) {
            stateClass = "is-cumulative";
            badgeText = entry.level === 0 ? "기본" : "적용 중";
          } else if (!isUnlocked) {
            stateClass = "is-locked";
            badgeText = "미해금";
          }

          return (
            <li key={entry.level} className="hub-ascension-row">
              <button
                type="button"
                className={`hub-ascension-item ${stateClass}`}
                disabled={locked || !isUnlocked}
                aria-pressed={isSelected}
                onClick={() => onSelectLevel(entry.level)}
              >
                <div className="hub-ascension-item-top">
                  <strong>{entry.level}단계</strong>
                  <span className={`hub-ascension-badge ${stateClass}`}>{badgeText}</span>
                </div>

                <div className="hub-ascension-item-body">
                  {entry.level === 0 ? (
                    <span className="hub-ascension-note">일반 모드 (추가 제약 없음)</span>
                  ) : newConditions.length > 0 ? (
                    <ul className="hub-ascension-cond-list">
                      {newConditions.map((cond) => (
                        <li key={cond.label} className="hub-ascension-cond">
                          <span>{cond.label}</span>
                          <b className="hub-ascension-cond-value">{cond.value}</b>
                        </li>
                      ))}
                    </ul>
                  ) : (
                    <div className="hub-ascension-empty">
                      <span className="hub-ascension-note">추가 제약 없음</span>
                      {entryActiveCount > 0 && (
                        <span className="hub-ascension-sub">이전 단계 조건 유지</span>
                      )}
                    </div>
                  )}

                  {!isUnlocked && (
                    <span className="hub-ascension-unlock">
                      승천 {entry.level - 1}단계 원정 완수 시 해금
                    </span>
                  )}
                </div>
              </button>
            </li>
          );
        })}
      </ol>

      <footer className="hub-ascension-foot">
        <span className="hub-ascension-formation">
          출정 편성 <b>{formationCount}/{formationCapacity}</b>
        </span>
        {!royalInFormation && (
          <span className="hub-ascension-warn" role="status">
            로얄 기물 미배치
          </span>
        )}
      </footer>
    </aside>
  );
}
