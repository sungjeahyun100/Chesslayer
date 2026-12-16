import { PieceImage } from "../PieceImage";
import { version } from "../../package.json";

export function HomeScreen({ ready, hasSave, resume, onStart, onNavigate, developerMode, toggleDeveloperMode, startFloor, onFloor, floors }: {
  ready: boolean; hasSave: boolean; resume: () => void; onStart: () => void;
  onNavigate: (screen: "compendium" | "sandbox") => void;
  developerMode: boolean; toggleDeveloperMode: () => void; startFloor: number;
  onFloor: (floor: number) => void; floors: number;
}) {
  return (
    <main className="home">
      <section className="home-copy">
        <p className="eyebrow">A CHESS ROGUELIKE</p>
        <h1>Chesslayer</h1>
        <p className="home-version">v{version}</p>
        <p className="intro">
          퀸과 킹으로 출발해 로얄을 포획하세요.
          <br />
          포획한 기물을 영입하고 강화하며 세 층을 탐험하세요.
        </p>
        <div className="expedition-modes">
          <section className="expedition-mode" aria-label="일반 원정">
            <h2>일반 원정</h2>
            <p>세 층을 지나 마지막 왕관까지.</p>
            <button className="primary large" disabled={!ready} onClick={onStart}>
              {ready ? "새 게임 시작" : "엔진 불러오는 중…"} <span>↗</span>
            </button>
            {ready && hasSave && <button className="resume-button" onClick={resume}>
              저장된 원정 이어하기 →
            </button>}
          </section>
        </div>
        <button className="resume-button" disabled={!ready} onClick={() => onNavigate("compendium")}>도감 보기 →</button>
        <button className="resume-button" onClick={() => window.location.assign("./expedition-debugger.html")}>원정 테스트 →</button>
        <button className="resume-button" disabled={!ready} onClick={() => onNavigate("sandbox")}>기물 테스트 →</button>
        <button className="text-button" onClick={toggleDeveloperMode} aria-pressed={developerMode}>개발자 모드</button>
        {developerMode && <label>시작 층 <select value={startFloor} onChange={(event) => onFloor(Number(event.target.value))}>
          {Array.from({ length: floors }, (_, index) => index + 1).map((floor) =>
            <option key={floor} value={floor}>{floor}층</option>)}
        </select></label>}
        <div className="home-facts">
          <span>갈라지는 경로</span>
          <span>선택하는 보상</span>
          <span>마지막 로얄</span>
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
