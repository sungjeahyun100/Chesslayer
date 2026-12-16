import type { DungeonCatalog } from "../types";

export function DungeonSelectScreen({
  ready,
  hasSave,
  dungeonCatalog,
  startingPieceCount,
  onBack,
  onResume,
  onStartDungeon,
  onStartChronicle,
}: {
  ready: boolean;
  hasSave: boolean;
  dungeonCatalog: DungeonCatalog | null;
  startingPieceCount: number;
  onBack: () => void;
  onResume: () => void;
  onStartDungeon: (dungeonId: string) => void;
  onStartChronicle: () => void;
}) {
  const dungeons = dungeonCatalog?.dungeons ?? [];
  const chronicle = dungeonCatalog?.chronicle;
  const dungeonById = new Map(dungeons.map((entry) => [entry.id, entry]));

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
          <p>현재 시작 포지션({startingPieceCount}기)으로 도전하며, 선택한 던전의 보스를 처치하면 원정이 완료됩니다.</p>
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
                disabled={!ready}
                onClick={() => onStartDungeon(dungeon.id)}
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
            <p>기본 시작 진형으로 출시된 모든 기본 던전을 순서대로 돌파하는 연속 원정입니다.</p>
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

            <button
              type="button"
              className="primary large dungeon-enter-btn"
              disabled={!ready}
              onClick={onStartChronicle}
            >
              {chronicle.name} 입장 <span>↗</span>
            </button>
          </article>
        </section>
      )}
    </main>
  );
}
