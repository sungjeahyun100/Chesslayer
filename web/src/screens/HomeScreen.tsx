import { PieceImage } from "../PieceImage";
import { version } from "../../package.json";
import type { DungeonCatalog } from "../types";

export function HomeScreen({
  ready,
  hasSave,
  resume,
  dungeonCatalog,
  selectedDungeon,
  onSelectDungeon,
  onStartDungeon,
  onStartChronicle,
  onNavigate,
  developerMode,
  toggleDeveloperMode,
}: {
  ready: boolean;
  hasSave: boolean;
  resume: () => void;
  dungeonCatalog: DungeonCatalog | null;
  selectedDungeon: string;
  onSelectDungeon: (dungeonId: string) => void;
  onStartDungeon: () => void;
  onStartChronicle: () => void;
  onNavigate: (screen: "compendium" | "sandbox") => void;
  developerMode: boolean;
  toggleDeveloperMode: () => void;
}) {
  const dungeons = dungeonCatalog?.dungeons ?? [];
  const activeDungeon = dungeons.find((dungeon) => dungeon.id === selectedDungeon) ?? dungeons[0];
  const chronicle = dungeonCatalog?.chronicle;
  return (
    <main className="home">
      <section className="home-copy">
        <p className="eyebrow">A CHESS ROGUELIKE</p>
        <h1>Chesslayer</h1>
        <p className="home-version">v{version}</p>
        <p className="intro">
          퀸과 킹으로 출발해 로얄을 포획하세요.
          <br />
          원하는 던전에 도전하거나 크로니클을 연속 돌파하세요.
        </p>
        <div className="expedition-modes">
          <section className="expedition-mode" aria-label="기본 던전">
            <h2>기본 던전</h2>
            <p>{activeDungeon ? activeDungeon.description : "선택한 던전의 보스를 처치하면 원정을 완수합니다."}</p>
            {dungeons.length > 0 && (
              <div className="dungeon-picker" role="group" aria-label="던전 선택">
                {dungeons.map((dungeon) => (
                  <button
                    key={dungeon.id}
                    type="button"
                    className={`dungeon-option ${selectedDungeon === dungeon.id ? "is-selected" : ""}`}
                    aria-pressed={selectedDungeon === dungeon.id}
                    onClick={() => onSelectDungeon(dungeon.id)}
                  >
                    {dungeon.name}
                  </button>
                ))}
              </div>
            )}
            <button className="primary large" disabled={!ready} onClick={onStartDungeon}>
              {ready ? "새 게임 시작" : "엔진 불러오는 중…"} <span>↗</span>
            </button>
            {ready && hasSave && <button className="resume-button" onClick={resume}>
              저장된 원정 이어하기 →
            </button>}
          </section>
          <section className="expedition-mode" aria-label="크로니클">
            <h2>{chronicle?.name ?? "크로니클"}</h2>
            <p>
              {chronicle?.description ?? "출시된 모든 기본 던전을 순서대로 돌파하는 연속 원정입니다."}
              {chronicle && chronicle.dungeon_names.length > 0 && <> ({chronicle.dungeon_names.join(" → ")})</>}
            </p>
            <button className="primary large" disabled={!ready} onClick={onStartChronicle}>
              크로니클 시작 <span>↗</span>
            </button>
          </section>
        </div>
        <button className="resume-button" disabled={!ready} onClick={() => onNavigate("compendium")}>도감 보기 →</button>
        <button className="resume-button" onClick={() => window.location.assign("./expedition-debugger.html")}>원정 테스트 →</button>
        <button className="resume-button" disabled={!ready} onClick={() => onNavigate("sandbox")}>기물 테스트 →</button>
        <button className="text-button" onClick={toggleDeveloperMode} aria-pressed={developerMode}>개발자 모드</button>
        <div className="home-facts">
          <span>갈라지는 경로</span>
          <span>선택하는 보상</span>
          <span>독립 던전 · 크로니클</span>
        </div>
      </section>
      <div className="hero-art" aria-hidden="true">
        <div className="hero-grid">
          {Array.from({ length: 64 }, (_, i) => (
            <i
              key={i}
              className={(i + Math.floor(i / 8)) % 2 ? "dark" : ""}
            />
          ))}
        </div>
        <span className="hero-king">
          <PieceImage pieceKey="king" />
        </span>
        <span className="hero-knight">
          <PieceImage pieceKey="knight" owner={1} />
        </span>
        <span className="hero-caption">EVERY POSITION TELLS A STORY.</span>
      </div>
      <div className="home-foot">
        CHESSLAYER v{version} <span>길을 선택하고, 왕관을 되찾으세요.</span>
      </div>
    </main>
  );
}
