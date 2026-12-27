import type { ReactNode } from "react";
import { PieceImage } from "../PieceImage";
import { PlayGuide } from "../app/AppChrome";

export function HomeScreen({ signedIn, children }: { signedIn: boolean; children: ReactNode }) {
  return (
    <main className="login-gate" aria-label={signedIn ? "타이틀 화면" : "로그인"}>
      <div className="login-layout">
        <div className="login-copy">
          <p className="eyebrow">A CHESS ROGUELIKE</p>
          <h1>CHESSLAYER</h1>
          <p className="login-intro">체스 기물을 모아 진형을 짜고 던전에 도전하세요.</p>
          <div className="login-actions">
            {children}
            <p className="login-save-note">
              {signedIn ? "진행 상황은 Google 계정에 자동 저장됩니다." : "게스트 진행 상황은 이 브라우저에만 저장됩니다."}
            </p>
            <p className="login-legal">
              {!signedIn && "로그인 시 "}
              <a href="/terms.html" target="_blank" rel="noopener noreferrer">이용약관</a> 및{" "}
              <a href="/privacy.html" target="_blank" rel="noopener noreferrer">개인정보처리방침</a>
              {!signedIn && "에 동의합니다."}
            </p>
          </div>
          <PlayGuide />
        </div>
        <TitleBoardArt />
      </div>
    </main>
  );
}

function TitleBoardArt() {
  return (
    <div className="hero-art" aria-hidden="true">
      <div className="hero-grid">
        {Array.from({ length: 64 }, (_, i) => (
          <i key={i} className={(i + Math.floor(i / 8)) % 2 ? "dark" : ""} />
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
  );
}
