import { useEffect, useState } from "react";
import type { DungeonCatalog, ProfileSnapshot } from "../types";

export function DungeonSelectScreen({
  ready,
  hasSave,
  dungeonCatalog,
  profile,
  developerMode,
  startError,
  onFormationError,
  onBack,
  onResume,
  onStartDungeon,
  onStartChronicle,
}: {
  ready: boolean;
  hasSave: boolean;
  dungeonCatalog: DungeonCatalog | null;
  profile: ProfileSnapshot | null;
  developerMode: boolean;
  startError: string;
  onFormationError: (message: string) => void;
  onBack: () => void;
  onResume: () => void;
  onStartDungeon: (dungeonId: string) => void;
  onStartChronicle: (ascension: number) => void;
}) {
  const [ascension, setAscension] = useState(0);
  const [starting, setStarting] = useState(false);
  const maxUnlocked = profile?.max_ascension_unlocked ?? 0;
  const entries = profile?.ascension_entries ?? [];
  const rules = entries.find((entry) => entry.level === ascension);
  const chronicleLocked = !developerMode && ascension > maxUnlocked;
  const dungeons = dungeonCatalog?.dungeons ?? [];
  const chronicle = dungeonCatalog?.chronicle;
  const dungeonById = new Map(dungeons.map((entry) => [entry.id, entry]));

  // WebGame performs the final validation. A failed resume is unrelated to the formation.
  useEffect(() => {
    if (starting && startError) onFormationError(startError);
  }, [starting, startError, onFormationError]);

  function depart(level: number, start: () => void) {
    if (!ready || starting) return;
    if (!profile?.starting_position.length) {
      onFormationError("시작 진형이 비어 있습니다. 기물을 배치한 뒤 다시 출발해 주세요.");
      return;
    }
    const problem = entries.find((entry) => entry.level === level)?.formation_error;
    if (problem) {
      onFormationError(problem);
      return;
    }
    setStarting(true);
    start();
  }

  return (
    <main className="dungeon-select-screen" aria-label="던전 선택">
      <header className="dungeon-select-header">
        <div>
          <button type="button" className="text-button" onClick={onBack}>
            ← 메인 허브로
          </button>
          <p className="eyebrow">CHESSLAYER · EXPEDITION</p>
          <h1>던전 선택</h1>
          <p className="dungeon-select-subtitle">
            도전할 기본 던전 또는 크로니클을 선택하세요.
          </p>
        </div>
        {ready && hasSave && (
          <div className="dungeon-resume-card">
            <span>진행 중인 원정이 있습니다.</span>
            <button type="button" className="resume-button" onClick={onResume}>
              저장된 원정 이어하기 →
            </button>
          </div>
        )}
      </header>

      <section className="dungeon-section" aria-label="기본 던전">
        <div className="dungeon-section-head">
          <h2>기본 던전</h2>
          <p>현재 시작 포지션({profile?.starting_position.length ?? 0}기)으로 도전하며, 선택한 던전의 보스를 처치하면 원정이 완료됩니다.</p>
        </div>
        <div className="dungeon-card-grid">
          {dungeons.map((dungeon) => (
            <article
              key={dungeon.id}
              className="dungeon-card"
              data-dungeon-id={dungeon.id}
            >
              <div className="dungeon-card-top">
                <span className="dungeon-card-badge">기본 던전</span>
                {dungeon.arbiter && <span className="dungeon-card-tag">아비터 규칙</span>}
              </div>
              <h3>{dungeon.name}</h3>
              <p className="dungeon-card-desc">{dungeon.description}</p>
              <dl className="dungeon-card-meta">
                {dungeon.theme && (
                  <div>
                    <dt>테마</dt>
                    <dd>{dungeon.theme}</dd>
                  </div>
                )}
                <div>
                  <dt>경로</dt>
                  <dd>{dungeon.rows}단계 지도</dd>
                </div>
                <div>
                  <dt>조우 구성</dt>
                  <dd>
                    일반 {dungeon.normal_count} · 엘리트 {dungeon.elite_count} · 보스 {dungeon.boss_count}
                  </dd>
                </div>
                {dungeon.boss_names.length > 0 && (
                  <div>
                    <dt>보스</dt>
                    <dd>{dungeon.boss_names.join(", ")}</dd>
                  </div>
                )}
                {dungeon.rewards && dungeon.rewards.length > 0 && (
                  <div>
                    <dt>보상</dt>
                    <dd>
                      {dungeon.rewards
                        .map((reward) =>
                          reward.amount != null ? `${reward.label} ${reward.amount}` : reward.label,
                        )
                        .join(" · ")}
                    </dd>
                  </div>
                )}
              </dl>
              <button
                type="button"
                className="primary large dungeon-enter-btn"
                disabled={!ready || starting}
                onClick={() => depart(0, () => onStartDungeon(dungeon.id))}
              >
                {dungeon.name} 입장 <span>↗</span>
              </button>
            </article>
          ))}
        </div>
      </section>

      {chronicle && (
        <section className="dungeon-section" aria-label="도전형 던전">
          <div className="dungeon-section-head">
            <h2>도전형 던전</h2>
            <p>현재 시작 포지션으로 모든 기본 던전을 순서대로 돌파하는 연속 원정입니다.</p>
          </div>
          <article className="dungeon-card is-chronicle" data-dungeon-id={chronicle.id}>
            <div className="dungeon-card-top">
              <span className="dungeon-card-badge is-challenge">도전형 던전</span>
              <span className="dungeon-card-tag">{chronicle.dungeon_ids.length}개 층 연속</span>
            </div>
            <h3>{chronicle.name}</h3>
            <p className="dungeon-card-desc">{chronicle.description}</p>

            <ol className="chronicle-sequence" aria-label="크로니클 던전 순서">
              {chronicle.dungeon_ids.map((id, index) => {
                const entry = dungeonById.get(id);
                const label = entry?.name ?? chronicle.dungeon_names[index] ?? id;
                return (
                  <li key={`${id}-${index}`} className="chronicle-step">
                    <span className="chronicle-step-floor">{index + 1}층</span>
                    <strong>{label}</strong>
                    {entry?.boss_names.length ? (
                      <small>보스: {entry.boss_names.join(", ")}</small>
                    ) : null}
                    {entry?.arbiter ? <span className="dungeon-card-tag">아비터</span> : null}
                  </li>
                );
              })}
            </ol>

            {chronicle.theme && (
              <p className="dungeon-card-desc">테마: {chronicle.theme}</p>
            )}
            {chronicle.rewards && chronicle.rewards.length > 0 && (
              <dl className="dungeon-card-meta">
                <div>
                  <dt>보상</dt>
                  <dd>
                    {chronicle.rewards
                      .map((reward) =>
                        reward.amount != null ? `${reward.label} ${reward.amount}` : reward.label,
                      )
                      .join(" · ")}
                  </dd>
                </div>
              </dl>
            )}

            {entries.length > 0 && (
              <section className="dungeon-ascension" aria-labelledby="ascension-title">
                <h4 id="ascension-title">승천 (크로니클 전용)</h4>
                <fieldset className="dungeon-ascension-levels">
                  <legend>승천 단계 선택</legend>
                  {entries.map(({ level }) => {
                    const locked = !developerMode && level > maxUnlocked;
                    return (
                      <label key={level}>
                        <input
                          type="radio"
                          name="ascension"
                          aria-labelledby={`ascension-level-${level}`}
                          aria-describedby={locked ? `ascension-unlock-${level}` : undefined}
                          checked={ascension === level}
                          disabled={locked}
                          onChange={() => setAscension(level)}
                        />
                        <span id={`ascension-level-${level}`}>승천 {level}단계{locked ? " · 잠김" : ""}</span>
                        {locked && <small id={`ascension-unlock-${level}`}>승천 {level - 1}단계 크로니클 클리어 시 해금</small>}
                      </label>
                    );
                  })}
                </fieldset>
                {rules?.level === 0 ? <p>일반 모드 · 승천 제약 없음</p> : rules && (
                  <ul aria-label="적용되는 승천 제약">
                    {rules.battle_time_limit_ms !== null && (
                      <li>전투마다 플레이어 턴에만 {rules.battle_time_limit_ms / 60_000}분 제한</li>
                    )}
                    {rules.max_starting_pieces !== null && <li>시작 편성은 로얄 포함 최대 {rules.max_starting_pieces}기</li>}
                    {rules.require_unenhanced_starting_pieces && <li>미강화 기물만 시작 편성 가능 · 랜덤 특수능력 허용</li>}
                  </ul>
                )}
                {rules?.formation_error && <p role="status" className="dungeon-ascension-error">{rules.formation_error}</p>}
              </section>
            )}

            <button
              type="button"
              className="primary large dungeon-enter-btn"
              disabled={!ready || starting || chronicleLocked}
              onClick={() => depart(ascension, () => onStartChronicle(ascension))}
            >
              {chronicle.name} 입장 <span>↗</span>
            </button>
          </article>
        </section>
      )}
    </main>
  );
}
