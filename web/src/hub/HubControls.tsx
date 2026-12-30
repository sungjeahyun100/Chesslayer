import { useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import type { CompendiumPiece } from "../Compendium";
import type { ProfileSnapshot } from "../types";
import { HubIcon } from "./HubIcon";

export function HubDialog({ title, wide = false, onClose, children }: {
  title: string;
  wide?: boolean;
  onClose: () => void;
  children: ReactNode;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  useLayoutEffect(() => {
    const dialog = ref.current!;
    dialog.showModal();
    return () => dialog.close();
  }, []);
  return (
    <dialog className={wide ? "hub-dialog hub-dialog-wide" : "hub-dialog"} ref={ref} aria-label={title}
      onCancel={(event) => { event.preventDefault(); onClose(); }}
      onClick={(event) => { if (event.target === event.currentTarget) onClose(); }}>
      <div>
        <button className="hub-close" type="button" aria-label="닫기" onClick={onClose}><HubIcon name="close" /></button>
        <h2>{title}</h2>
        {children}
      </div>
    </dialog>
  );
}

export function HubSettingsPanel({
  developerMode, canUseDeveloperMode, pieces, locked, onOpenSandbox, onOpenTitle, onToggleDeveloperMode,
  onSetCurrency, onAddDiscoveries, onAddLobbyPiece, onRequestFactoryReset, onClose,
}: {
  developerMode: boolean;
  canUseDeveloperMode: boolean;
  pieces: CompendiumPiece[];
  locked: boolean;
  onOpenSandbox: () => void;
  onOpenTitle: () => void;
  onToggleDeveloperMode: () => void;
  onSetCurrency: (amount: number) => void;
  onAddDiscoveries: (key: string, count: number) => void;
  onAddLobbyPiece?: (key: string) => void;
  onRequestFactoryReset?: () => void;
  onClose?: () => void;
}) {
  const [devPieceQuery, setDevPieceQuery] = useState("");
  const addablePieces = useMemo(
    () => pieces.filter((piece) => !piece.monster_only && piece.key !== "corpse"),
    [pieces],
  );
  const filteredAddablePieces = useMemo(() => {
    const q = devPieceQuery.trim().toLowerCase();
    if (!q) return addablePieces;
    return addablePieces.filter(
      (piece) => piece.name.toLowerCase().includes(q) || piece.key.toLowerCase().includes(q),
    );
  }, [addablePieces, devPieceQuery]);
  const [selectedAddKey, setSelectedAddKey] = useState<string>("");
  const effectiveAddKey = filteredAddablePieces.some((p) => p.key === selectedAddKey)
    ? selectedAddKey
    : filteredAddablePieces[0]?.key ?? "";

  return (
    <div className="hub-settings-panel">
      <button type="button" onClick={() => { onClose?.(); onOpenSandbox(); }}>기물 테스트장</button>
      <a href="expedition-debugger.html">원정 레코드<span>디버거</span></a>
      <a href="battle-simulator.html">전투 레코드<span>시뮬레이터</span></a>
      {canUseDeveloperMode && <button type="button" aria-pressed={developerMode} onClick={onToggleDeveloperMode}>
        개발자 모드 <span>{developerMode ? "켜짐" : "꺼짐"}</span>
      </button>}
      {developerMode && (
        <>
          <details className="hub-developer">
            <summary>개발자 프로필 도구</summary>
            <form onSubmit={(event) => {
              event.preventDefault();
              onSetCurrency(Number(new FormData(event.currentTarget).get("amount")));
            }}>
              <label>C 잔액 <input type="number" name="amount" min="0" max="4294967295" required /></label>
              <button type="submit" disabled={locked}>잔액 설정</button>
              <button type="button" disabled={locked} onClick={() => onSetCurrency(0)}>
                잔액 비우기 (0 C)
              </button>
            </form>
            <form onSubmit={(event) => {
              event.preventDefault();
              const data = new FormData(event.currentTarget);
              onAddDiscoveries(String(data.get("piece")), Number(data.get("count")));
            }}>
              <label>기물 <select name="piece">{pieces.map((piece) => (
                <option key={piece.key} value={piece.key}>{piece.name}</option>
              ))}</select></label>
              <label>추가 횟수 <input type="number" name="count" min="1" max="4294967295" required /></label>
              <button type="submit" disabled={locked}>획득 기록 추가</button>
            </form>
            {onAddLobbyPiece && (
              <form
                className="hub-dev-add-form"
                onSubmit={(event) => {
                  event.preventDefault();
                  if (effectiveAddKey) onAddLobbyPiece(effectiveAddKey);
                }}
              >
                <label>
                  인벤토리 기물 즉시 추가
                  <input
                    type="search"
                    placeholder="기물 이름 검색..."
                    value={devPieceQuery}
                    onChange={(event) => setDevPieceQuery(event.target.value)}
                  />
                </label>
                <select
                  aria-label="추가할 기물"
                  value={effectiveAddKey}
                  onChange={(event) => setSelectedAddKey(event.target.value)}
                >
                  {filteredAddablePieces.map((piece) => (
                    <option key={piece.key} value={piece.key}>
                      {piece.name} ({piece.key})
                    </option>
                  ))}
                </select>
                <button type="submit" disabled={locked || !effectiveAddKey}>
                  인벤토리에 추가
                </button>
              </form>
            )}
          </details>
          {onRequestFactoryReset && (
            <button
              type="button"
              className="hub-danger-button"
              disabled={locked}
              onClick={() => {
                onClose?.();
                onRequestFactoryReset();
              }}
            >
              공장 초기화 (신규 유저 상태)
            </button>
          )}
        </>
      )}
      <button type="button" onClick={() => { onClose?.(); onOpenTitle(); }}>타이틀 화면으로 돌아가기</button>
    </div>
  );
}

export function HubSettings(props: Omit<Parameters<typeof HubSettingsPanel>[0], "onClose">) {
  return <>
    <button type="button" aria-label="설정" title="설정" className="hub-tool-button" popoverTarget="hub-settings">
      <HubIcon name="gear" size={23} />
    </button>
    <div id="hub-settings" className="hub-settings" popover="auto">
      <HubSettingsPanel
        {...props}
        onClose={() => {
          document.getElementById("hub-settings")?.hidePopover?.();
        }}
      />
    </div>
  </>;
}

export function AscensionControl({ snapshot, developerMode, level, onChange }: {
  snapshot: ProfileSnapshot | null;
  developerMode: boolean;
  level: number;
  onChange: (level: number) => void;
}) {
  const rules = snapshot?.ascension_entries.find((entry) => entry.level === level);
  return (
    <details className="hub-ascension"
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget)) event.currentTarget.open = false;
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.stopPropagation();
          event.currentTarget.open = false;
          event.currentTarget.querySelector("summary")?.focus();
        }
      }}>
      <summary><HubIcon name="ascent" />승천 {level}단계<HubIcon name="chevron" size={14} /></summary>
      <div>
        <label htmlFor="hub-ascension-level">승천 단계</label>
        <select id="hub-ascension-level" value={level} onChange={(event) => onChange(Number(event.target.value))}>
          {snapshot?.ascension_entries.map(({ level }) => (
            <option key={level} value={level} disabled={!developerMode && level > snapshot.max_ascension_unlocked}>
              승천 {level}단계{!developerMode && level > snapshot.max_ascension_unlocked && " · 이전 단계 완수 시 해금"}
            </option>
          ))}
        </select>
        {rules?.battle_time_limit_ms && <p>전투 제한 시간 {rules.battle_time_limit_ms / 60000}분</p>}
      </div>
    </details>
  );
}
