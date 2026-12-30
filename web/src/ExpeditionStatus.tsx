import { useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { PieceImage } from "./PieceImage";
import { PieceStatuses } from "./PieceStatuses";
import { ItemIcon, RelicIcon } from "./ContentArt";
import { UpgradeTree } from "./UpgradeTree";
import { expeditionLabel, expeditionStageLabel } from "./progress";
import { rarityNames } from "./rarity";
import type { RestOption, Snapshot } from "./types";

export function AbandonConfirmDialog({ clearedStages, onCancel, onConfirm }: {
  clearedStages: number;
  onCancel: () => void;
  onConfirm: () => void;
}) {
  const cancelRef = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    const previousFocus = document.activeElement as HTMLElement | null;
    const previousOverflow = document.body.style.overflow;
    document.body.style.overflow = "hidden";
    cancelRef.current?.focus();
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.stopPropagation();
        onCancel();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => {
      document.body.style.overflow = previousOverflow;
      window.removeEventListener("keydown", onKeyDown);
      if (previousFocus?.isConnected) previousFocus.focus();
    };
  }, [onCancel]);

  return createPortal(
    <div
      className="expedition-abandon-overlay"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onCancel();
      }}
    >
      <div
        className="expedition-abandon-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="expedition-abandon-title"
      >
        <h3 id="expedition-abandon-title">원정 포기 확인</h3>
        <p>현재 진행 중인 원정을 포기하시겠습니까? 포기하면 현재 원정은 패배로 종료되며 이어할 수 없습니다.</p>
        <p className="expedition-abandon-notice">
          {clearedStages === 0
            ? "전투 승리 기록이 없어 포기 시 보상을 받을 수 없습니다."
            : "원정을 포기하면 패배 보상의 80%만 정산됩니다."}
        </p>
        <div className="expedition-abandon-actions">
          <button
            type="button"
            ref={cancelRef}
            className="expedition-abandon-cancel"
            onClick={onCancel}
          >
            취소
          </button>
          <button
            type="button"
            className="expedition-abandon-confirm"
            onClick={onConfirm}
          >
            원정 포기 확정
          </button>
        </div>
      </div>
    </div>,
    document.body,
  );
}

export function ExpeditionStatus({ state, onClose, developerMode = false, onUpgrade, onDeveloperSetResources, onRequestFactoryReset }: {
  state: Snapshot;
  onClose: () => void;
  developerMode?: boolean;
  onUpgrade?: (id: number, target: number) => void;
  onDeveloperSetResources?: (resources: { gold?: number; mana?: number; inventory?: Record<string, number> }) => boolean;
  onRequestFactoryReset?: () => void;
}) {
  const closeRef = useRef<HTMLButtonElement>(null);
  const dialogRef = useRef<HTMLDivElement>(null);
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const [selectedRelicId, setSelectedRelicId] = useState<string | null>(null);
  const groups = useMemo(() => {
    const byKind = new Map<number, RestOption[]>();
    for (const piece of state.rest_options) {
      const list = byKind.get(piece.kind) ?? [];
      list.push(piece);
      byKind.set(piece.kind, list);
    }
    return [...byKind.values()];
  }, [state.rest_options]);
  const selectedPiece = state.rest_options.find((piece) => piece.id === selectedId);
  const selectedGroup = selectedPiece && groups.find((group) => group[0].kind === selectedPiece.kind);
  const selectedRelic = state.relics.find((relic) => relic.id === selectedRelicId);
  const positions = new Map(state.next_battle_pieces.map((piece) => [piece.cell, piece]));
  // Upgrade keys such as "tempest" are shared by several piece families.
  // Walk backward from the permanent current kind to resolve the exact path.
  const upgradeSteps = selectedPiece?.upgrades.map((key) => ({ key, path: undefined as typeof state.upgrade_paths[number] | undefined })) ?? [];
  let upgradeKind = selectedPiece?.kind;
  for (let index = upgradeSteps.length - 1; index >= 0; index--) {
    const path = state.upgrade_paths.find((candidate) => candidate.to === upgradeKind &&
      (candidate.key === upgradeSteps[index].key || candidate.to_key === upgradeSteps[index].key));
    upgradeSteps[index].path = path;
    if (path) upgradeKind = path.from;
  }
  const family = new Set<number>(upgradeKind === undefined ? [] : [upgradeKind]);
  for (let pass = 0; pass < state.upgrade_paths.length; pass++) {
    for (const path of state.upgrade_paths) if (family.has(path.from)) family.add(path.to);
  }
  const familyPaths = state.upgrade_paths.filter((path) => family.has(path.from) && family.has(path.to));
  const acquired = upgradeSteps.map(({ path }) => path?.to).filter((kind): kind is number => kind !== undefined);

  useEffect(() => {
    const previousFocus = document.activeElement as HTMLElement | null;
    const previousOverflow = document.body.style.overflow;
    document.body.style.overflow = "hidden";
    closeRef.current?.focus();
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !event.defaultPrevented) onClose();
      if (event.key !== "Tab" || !dialogRef.current) return;
      const focusable = [...dialogRef.current.querySelectorAll<HTMLButtonElement>("button:not(:disabled)")];
      if (!focusable.length) return;
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => {
      document.body.style.overflow = previousOverflow;
      window.removeEventListener("keydown", onKeyDown);
      if (previousFocus?.isConnected) previousFocus.focus();
    };
  }, [onClose]);

  return createPortal(
    <div className="expedition-status-overlay" onMouseDown={(event) => { if (event.target === event.currentTarget) onClose(); }}>
      <div className="expedition-status-dialog" ref={dialogRef} role="dialog" aria-modal="true" aria-labelledby="expedition-status-title">
        <header className="expedition-status-heading">
          <div>
            <p className="eyebrow">
              CHESSLAYER · {expeditionStageLabel(state)} · {expeditionLabel(state)}
            </p>
            <h2 id="expedition-status-title">원정 현황</h2>
          </div>
          <button className="expedition-status-close" ref={closeRef} onClick={onClose} aria-label="원정 현황 닫기">닫기 ×</button>
        </header>
        <div className="expedition-status-content">
            <section className="status-section status-inventory" aria-labelledby="status-inventory-title">
              <h3 id="status-inventory-title">보유 소모품 <span>{state.inventory.reduce((sum, item) => sum + item.quantity, 0)}</span></h3>
              <div className="status-relic-list">
                {state.inventory.map((item) => (
                  <div key={item.id} className="status-relic" title={item.description}>
                    <ItemIcon image={item.image} />
                    <span>{item.name}</span>
                    <small>{item.quantity}개</small>
                  </div>
                ))}
                {state.inventory.length === 0 && <p className="muted">보유한 소모품이 없습니다.</p>}
              </div>
            </section>
          <section className="status-section status-formation" aria-labelledby="status-formation-title">
            <h3 id="status-formation-title">전투 진입 포지션 <span>{state.next_battle_pieces.length}</span></h3>
            <div className="status-board" role="group" aria-label="다음 전투 시작 아군 배치">
              {Array.from({ length: 64 }, (_, cell) => {
                const piece = positions.get(cell);
                const square = `${"abcdefgh"[cell % 8]}${8 - Math.floor(cell / 8)}`;
                return <button key={cell} className={`status-square ${(cell + Math.floor(cell / 8)) % 2 ? "dark" : "light"} ${piece?.id === selectedId ? "is-selected" : ""}`}
                  data-cell={cell} aria-label={`${square}${piece ? ` 아군 ${piece.name}` : " 빈 칸"}`} disabled={!piece}
                  onClick={() => piece && setSelectedId(piece.id)}>
                  {piece && <PieceImage pieceKey={piece.image_key ?? piece.key} owner={0} name={piece.name} />}
                </button>;
              })}
            </div>
            {(state.phase === "victory" || state.phase === "defeat") && <p className="status-formation-note">다음 전투가 없습니다.</p>}
            {developerMode && <div className="status-instance-list status-roster-list" aria-label="아군 기물 선택">
              {state.rest_options.map((piece) => <button key={piece.id} className={piece.id === selectedId ? "is-selected" : ""}
                onClick={() => setSelectedId(piece.id)} aria-pressed={piece.id === selectedId}>
                {piece.name} #{piece.id}{piece.dead ? " · 전투 불가" : ""}
              </button>)}
            </div>}
            {selectedPiece && selectedGroup && <div className="status-piece-detail">
              <div className="status-instance-list" aria-label={`${selectedPiece.name} 개별 기물`}>
                {selectedGroup.map((piece, index) => <button key={piece.id} className={piece.id === selectedPiece.id ? "is-selected" : ""}
                  onClick={() => setSelectedId(piece.id)} aria-pressed={piece.id === selectedPiece.id}>
                  {selectedPiece.name} {index + 1}{piece.dead ? " · 전투 불가" : ""}{piece.upgrades.length ? ` · 강화 ${piece.upgrades.length}` : ""}
                </button>)}
              </div>
              <strong>{selectedPiece.name}</strong>
              <p>{selectedPiece.description}</p>
              <PieceStatuses statuses={selectedPiece.statuses} />
              <small>{selectedPiece.dead ? "전투 불가" : "다음 전투 참가"} · 강화 {selectedPiece.upgrades.length}회</small>
              {selectedPiece.upgrades.length > 0 && <ol className="status-upgrade-history">
                {upgradeSteps.map(({ key, path }, index) => {
                  return <li key={`${key}-${index}`}>{path ? <><strong>{path.from_name} → {path.to_name}</strong><span>{path.effect}</span></> : <span>{key}</span>}</li>;
                })}
              </ol>}
            </div>}
          </section>
          {developerMode && selectedPiece && onUpgrade && <section className="status-section status-upgrade-tree" aria-label={`${selectedPiece.name} 개발자 강화`}>
            <UpgradeTree key={selectedPiece.id} piece={selectedPiece} paths={familyPaths} acquired={acquired}
              onSelect={() => {}} onConfirm={(target) => onUpgrade(selectedPiece.id, target)} completed={false}
              instant selectedKind={selectedPiece.kind} />
          </section>}
          <section className="status-section status-relics" aria-labelledby="status-relics-title">
            <h3 id="status-relics-title">보유 유물 <span>{state.relics.length}</span></h3>
            <div className="status-relic-list">
              {state.relics.map((relic) => <button key={relic.id} className={`status-relic ${selectedRelicId === relic.id ? "is-selected" : ""}`} data-rarity={relic.rarity ?? "common"}
                title={relic.description} aria-pressed={selectedRelicId === relic.id}
                onMouseEnter={() => setSelectedRelicId(relic.id)} onFocus={() => setSelectedRelicId(relic.id)} onClick={() => setSelectedRelicId(relic.id)}>
                <RelicIcon id={relic.id} name={relic.name} /><span>{relic.name}</span><small>{rarityNames[relic.rarity ?? "common"]}</small>
              </button>)}
              </div>
              {selectedRelic && <div className="status-relic-detail"><strong>{selectedRelic.name}</strong><p>{selectedRelic.description}</p>{selectedRelic.status && <small>{selectedRelic.status}</small>}</div>}
            </section>
            {developerMode && onDeveloperSetResources && (
              <section className="status-section status-dev-resources" aria-label="개발자 자원 조절">
                <h3>개발자 자원 조절 <span>DEV</span></h3>
                <div className="status-dev-grid">
                  <div className="status-dev-row">
                    <span>골드</span>
                    <div className="status-dev-controls">
                      <button type="button" aria-label="골드 0으로 초기화" onClick={() => onDeveloperSetResources({ gold: 0 })}>0</button>
                      <button type="button" onClick={() => onDeveloperSetResources({ gold: Math.max(0, state.gold - 10) })}>-10</button>
                      <button type="button" onClick={() => onDeveloperSetResources({ gold: Math.max(0, state.gold - 1) })}>-1</button>
                      <input
                        type="number"
                        min={0}
                        max={9999}
                        aria-label="골드 수량 직접 입력"
                        value={state.gold}
                        onChange={(event) => {
                          const parsed = Number(event.target.value);
                          if (!Number.isNaN(parsed)) {
                            onDeveloperSetResources({ gold: Math.max(0, Math.min(9999, Math.floor(parsed))) });
                          }
                        }}
                      />
                      <button type="button" onClick={() => onDeveloperSetResources({ gold: Math.min(9999, state.gold + 1) })}>+1</button>
                      <button type="button" onClick={() => onDeveloperSetResources({ gold: Math.min(9999, state.gold + 10) })}>+10</button>
                    </div>
                  </div>
                  {state.phase === "combat" && (
                    <div className="status-dev-row">
                      <span>마나</span>
                      <div className="status-dev-controls">
                        <button type="button" onClick={() => onDeveloperSetResources({ mana: Math.max(0, state.mana - 10) })}>-10</button>
                        <button type="button" onClick={() => onDeveloperSetResources({ mana: Math.max(0, state.mana - 1) })}>-1</button>
                        <input
                          type="number"
                          min={0}
                          max={999}
                          aria-label="마나 수량 직접 입력"
                          value={state.mana}
                          onChange={(event) => {
                            const parsed = Number(event.target.value);
                            if (!Number.isNaN(parsed)) {
                              onDeveloperSetResources({ mana: Math.max(0, Math.min(999, Math.floor(parsed))) });
                            }
                          }}
                        />
                        <button type="button" onClick={() => onDeveloperSetResources({ mana: Math.min(999, state.mana + 1) })}>+1</button>
                        <button type="button" onClick={() => onDeveloperSetResources({ mana: Math.min(999, state.mana + 10) })}>+10</button>
                      </div>
                    </div>
                  )}
                  {state.inventory.map((item) => (
                    <div key={item.id} className="status-dev-row">
                      <span>{item.name}</span>
                      <div className="status-dev-controls">
                        <button type="button" onClick={() => onDeveloperSetResources({ inventory: { [item.id]: Math.max(0, item.quantity - 1) } })}>-1</button>
                        <input
                          type="number"
                          min={0}
                          max={99}
                          aria-label={`${item.name} 수량 직접 입력`}
                          value={item.quantity}
                          onChange={(event) => {
                            const parsed = Number(event.target.value);
                            if (!Number.isNaN(parsed)) {
                              onDeveloperSetResources({ inventory: { [item.id]: Math.max(0, Math.min(99, Math.floor(parsed))) } });
                            }
                          }}
                        />
                        <button type="button" onClick={() => onDeveloperSetResources({ inventory: { [item.id]: Math.min(99, item.quantity + 1) } })}>+1</button>
                      </div>
                    </div>
                  ))}
                </div>
                {onRequestFactoryReset && (
                  <div className="status-dev-danger">
                    <button
                      type="button"
                      className="status-dev-reset-button"
                      onClick={onRequestFactoryReset}
                    >
                      공장 초기화 (신규 유저 상태)
                    </button>
                  </div>
                )}
              </section>
            )}
        </div>
      </div>
    </div>, document.body
  );
}
