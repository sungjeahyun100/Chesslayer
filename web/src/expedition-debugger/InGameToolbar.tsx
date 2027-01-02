import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { ItemIcon } from "../ContentArt";
import type { PlaytestControls, PlaytestPreset } from "./PlaytestPresetBoard";
import type { Snapshot } from "../types";
import type { DebugCatalog } from "./types";

export function InGameToolbar({
  playtest,
  snapshot,
  debugCatalog,
  isDarkPhase,
  canRestartNode,
  statusEditMode,
  onToggleStatusEdit,
  onRestartNode,
  onFinishBattle,
  onSetGold,
  onSetMana,
  onSetItem,
  onReturnToSetup,
}: {
  playtest: (PlaytestControls & { entry: PlaytestPreset; enemy: boolean }) | null;
  snapshot: Snapshot;
  debugCatalog: DebugCatalog | null;
  isDarkPhase: boolean;
  canRestartNode: boolean;
  statusEditMode: boolean;
  onToggleStatusEdit: () => void;
  onRestartNode: () => void;
  onFinishBattle: (victory: boolean) => void;
  onSetGold: (gold: number) => void;
  onSetMana: (mana: number) => void;
  onSetItem: (id: string, quantity: number) => void;
  onReturnToSetup: () => void;
}) {
  const [open, setOpen] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);
  const inCombat = snapshot.phase === "combat";
  const hasMana = inCombat && snapshot.resources.mana !== null;
  const items = debugCatalog?.items ?? [];

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (event: PointerEvent) => {
      if (rootRef.current && !rootRef.current.contains(event.target as Node)) {
        setOpen(false);
      }
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(false);
    };
    window.addEventListener("pointerdown", onPointerDown);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("pointerdown", onPointerDown);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [open]);

  function step(delta: number) {
    if (!playtest) return;
    const { catalog, entry, enemy, start } = playtest;
    const target = catalog[(catalog.indexOf(entry) + delta + catalog.length) % catalog.length];
    start(target, enemy && target.supports_mirror);
  }

  return createPortal(
    <div ref={rootRef} className="ed-floating-toolbar" data-tone={isDarkPhase ? "dark" : "light"}>
      {playtest && (
        <section className="ed-playtest-bar" aria-label="프리셋 제어">
          <details>
            <summary>{playtest.entry.title} · {playtest.enemy ? "적군" : "아군"}</summary>
            <ul>{playtest.entry.checklist.map(item => <li key={item}>{item}</li>)}</ul>
          </details>
          <div>
            <button onClick={() => step(0)}>다시 시작</button>
            <button disabled={!playtest.entry.supports_mirror}
              onClick={() => playtest.start(playtest.entry, !playtest.enemy)}>진영 반전</button>
            <button onClick={() => step(-1)}>이전 프리셋</button>
            <button onClick={() => step(1)}>다음 프리셋</button>
          </div>
        </section>
      )}
      <div className="ed-floating-bar">
        <button
          type="button"
          className={`ed-floating-trigger${open ? " is-open" : ""}`}
          aria-expanded={open}
          aria-haspopup="true"
          onClick={() => setOpen((current) => !current)}
        >
          <span aria-hidden="true">✦</span>
          <span className="ed-trigger-label-full">샌드박스 도구</span>
          <span className="ed-trigger-label-short">도구</span>
          <span aria-hidden="true">{open ? "▴" : "▾"}</span>
        </button>

        {inCombat && statusEditMode && (
          <div className="ed-edit-mode-pill" role="status">
            <span>상태 편집 ON · 기물 클릭</span>
            <button type="button" onClick={onToggleStatusEdit}>끄기</button>
          </div>
        )}
      </div>

      {open && (
        <div className="ed-floating-menu" role="dialog" aria-label="원정 샌드박스 메뉴">
          <div className="ed-menu-group">
            <span className="ed-menu-label">전투 기물 편집</span>
            <button
              type="button"
              className={`ed-menu-toggle${statusEditMode ? " is-on" : ""}`}
              disabled={!inCombat}
              aria-pressed={statusEditMode}
              onClick={() => {
                onToggleStatusEdit();
                if (!statusEditMode) setOpen(false);
              }}
            >
              <span>기물 상태이상 편집 모드</span>
              <strong>{!inCombat ? "전투 중 가능" : statusEditMode ? "켜짐" : "꺼짐"}</strong>
            </button>
          </div>

          <div className="ed-menu-group">
            <span className="ed-menu-label">빠른 흐름 제어</span>
            <div className="ed-menu-actions">
              <button
                type="button"
                disabled={!canRestartNode}
                onClick={() => {
                  onRestartNode();
                  setOpen(false);
                }}
              >
                현재 노드 다시 시작
              </button>
              <div className="ed-menu-split">
                <button
                  type="button"
                  className="is-victory"
                  disabled={!inCombat}
                  onClick={() => {
                    onFinishBattle(true);
                    setOpen(false);
                  }}
                >
                  전투 즉시 승리
                </button>
                <button
                  type="button"
                  className="is-defeat"
                  disabled={!inCombat}
                  onClick={() => {
                    onFinishBattle(false);
                    setOpen(false);
                  }}
                >
                  전투 즉시 패배
                </button>
              </div>
            </div>
          </div>

          <div className="ed-menu-group">
            <span className="ed-menu-label">자원 즉시 조정</span>
            <div className="ed-menu-resource">
              <span>🪙 금화 <strong>{snapshot.gold}</strong></span>
              <div className="ed-mini-steppers">
                <button type="button" disabled={snapshot.gold <= 0} onClick={() => onSetGold(Math.max(0, snapshot.gold - 50))}>−50</button>
                <button type="button" disabled={snapshot.gold <= 0} onClick={() => onSetGold(Math.max(0, snapshot.gold - 10))}>−10</button>
                <button type="button" onClick={() => onSetGold(snapshot.gold + 10)}>+10</button>
                <button type="button" onClick={() => onSetGold(snapshot.gold + 50)}>+50</button>
              </div>
            </div>

            {hasMana && (
              <div className="ed-menu-resource">
                <span>✦ 마나 <strong>{snapshot.mana}</strong></span>
                <div className="ed-mini-steppers">
                  <button type="button" disabled={snapshot.mana <= 0} onClick={() => onSetMana(Math.max(0, snapshot.mana - 1))}>−1</button>
                  <button type="button" onClick={() => onSetMana(snapshot.mana + 1)}>+1</button>
                  <button type="button" onClick={() => onSetMana(snapshot.mana + 3)}>+3</button>
                </div>
              </div>
            )}

            {items.length > 0 && (
              <div className="ed-menu-items">
                {items.map((item) => {
                  const qty = snapshot.inventory.find((entry) => entry.id === item.id)?.quantity ?? 0;
                  return (
                    <div key={item.id} className="ed-menu-resource">
                      <span className="ed-menu-item-name">
                        <ItemIcon image={item.image} />
                        {item.name} <strong>{qty}</strong>
                      </span>
                      <div className="ed-mini-steppers">
                        <button type="button" disabled={qty <= 0} onClick={() => onSetItem(item.id, Math.max(0, qty - 1))}>−1</button>
                        <button type="button" onClick={() => onSetItem(item.id, qty + 1)}>+1</button>
                        <button type="button" onClick={() => onSetItem(item.id, qty + 5)}>+5</button>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </div>

          <div className="ed-menu-footer">
            <button type="button" className="ed-return-btn" onClick={onReturnToSetup}>
              ← 편성 화면으로 돌아가기
            </button>
          </div>
        </div>
      )}
    </div>,
    document.body,
  );
}
