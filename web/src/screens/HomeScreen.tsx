import { PieceImage } from "../PieceImage";
import { version } from "../../package.json";
import type { RunMode } from "../types";
import { formatEndlessRecord, type EndlessRecord } from "../endless";
import { isExperimentalBuild } from "../buildEnv";

export function HomeScreen({ ready, hasSave, hasEndlessSave, hasBetaSave = false, experimental = isExperimentalBuild, endlessBest, resume, onStart, onNavigate }: {
  ready: boolean; hasSave: boolean; hasEndlessSave: boolean; hasBetaSave?: boolean; experimental?: boolean; endlessBest: EndlessRecord;
  resume: (mode: RunMode) => void; onStart: (mode: RunMode) => void;
  onNavigate: (screen: "compendium" | "sandbox") => void;
}) {
  return (
    <main className="home">
      <section className="home-copy">
        <p className="eyebrow">A CHESS ROGUELIKE</p>
        <h1>Chesslayer</h1>
        <p className="home-version">v{version}</p>
        <p className="intro">
          길을 선택하고, 카드로 판을 바꾸세요.
          <br />
          복수귀 부대가 펼치는 네 층의 원정.
        </p>
        <div className="expedition-modes">
          <section className="expedition-mode" aria-label="일반 원정">
            <h2>일반 원정</h2>
            <p>네 층을 지나 마지막 왕관까지.</p>
            <button className="primary large" disabled={!ready} onClick={() => onStart("campaign")}>
              {ready ? "새 게임 시작" : "엔진 불러오는 중…"} <span>↗</span>
            </button>
            {ready && hasSave && <button className="resume-button" onClick={() => resume("campaign")}>
              저장된 원정 이어하기 →
            </button>}
          </section>
          <section className="expedition-mode" aria-label="무한 모드">
            <h2>무한 모드</h2>
            <p>최고기록: {formatEndlessRecord(endlessBest)}</p>
            <button className="primary large" disabled={!ready} onClick={() => onStart("endless")}>무한 원정 시작 <span>↗</span></button>
            {ready && hasEndlessSave && <button className="resume-button" onClick={() => resume("endless")}>무한 원정 이어하기 →</button>}
          </section>
          {experimental && <section className="expedition-mode expedition-mode-beta" aria-label="1층 리워크 베타">
            <h2>1층 리워크 베타 <span className="beta-tag">실험</span></h2>
            <p>일반 전투와 엘리트, 보물·휴식·상점·이벤트를 거쳐 신성 불사조에게 도전합니다.</p>
            <button className="primary large" disabled={!ready} onClick={() => onStart("floor_one_beta")}>1층 리워크 베타 시작 <span>↗</span></button>
            {ready && hasBetaSave && <button className="resume-button" onClick={() => resume("floor_one_beta")}>1층 리워크 베타 이어하기 →</button>}
          </section>}
        </div>
        <button className="resume-button" disabled={!ready} onClick={() => onNavigate("compendium")}>도감 보기 →</button>
        <button className="resume-button" disabled={!ready} onClick={() => onNavigate("sandbox")}>기물 테스트장 →</button>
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
