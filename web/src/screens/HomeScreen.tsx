import { PieceImage } from "../PieceImage";
import { version } from "../../package.json";

export function HomeScreen({
  ready,
  hasSave,
  resume,
  onEnterHub,
}: {
  ready: boolean;
  hasSave: boolean;
  resume: () => void;
  onEnterHub: () => void;
}) {
  return (
    <main className="home" aria-label="타이틀 화면">
      <section className="home-copy">
        <p className="eyebrow">A CHESS ROGUELIKE</p>
        <h1>Chesslayer</h1>
        <p className="home-version">v{version}</p>
        <p className="intro">
          체스 보드 위 한 수의 선택으로 길을 개척하세요.
          <br />
          메인 허브에서 시작 진형을 정비하고 던전에 도전할 수 있습니다.
        </p>
        <div className="title-actions">
          <button
            type="button"
            className="primary large"
            disabled={!ready}
            onClick={onEnterHub}
          >
            {ready ? "메인 허브 입장" : "엔진 불러오는 중…"} <span>↗</span>
          </button>
          {ready && hasSave && (
            <button type="button" className="resume-button" onClick={resume}>
              저장된 원정 이어하기 →
            </button>
          )}
        </div>
        <div className="home-facts">
          <span>시작 진형 편성</span>
          <span>독립 던전 · 크로니클</span>
          <span>갈라지는 원정 경로</span>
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
