import { useMemo, useState } from "react";
import { PieceImage } from "../PieceImage";
import { floorLabel } from "../progress";
import type { Character } from "../types";
import type { DebugPieceEntry, ScenarioPreset, ScenarioState } from "./types";

export function PresetDrawer({
  presets,
  currentState,
  characters,
  pieceCatalog,
  onSavePreset,
  onLoadPreset,
  onDuplicatePreset,
  onDeletePreset,
  onClose,
}: {
  presets: ScenarioPreset[];
  currentState: ScenarioState;
  characters: Character[];
  pieceCatalog: DebugPieceEntry[];
  onSavePreset: (name: string) => void;
  onLoadPreset: (preset: ScenarioPreset) => void;
  onDuplicatePreset: (preset: ScenarioPreset) => void;
  onDeletePreset: (id: string) => void;
  onClose: () => void;
}) {
  const [name, setName] = useState("");
  const charMap = useMemo(
    () => new Map(characters.map((character) => [character.id, character.name])),
    [characters],
  );
  const pieceMap = useMemo(
    () => new Map(pieceCatalog.map((piece) => [piece.kind, piece])),
    [pieceCatalog],
  );

  function handleSave() {
    const trimmed = name.trim() || `${charMap.get(currentState.squadId) ?? "원정"} · ${floorLabel(currentState.floor)}`;
    onSavePreset(trimmed);
    setName("");
  }

  return (
    <div className="ed-modal-backdrop" onClick={onClose}>
      <div className="ed-modal-dialog ed-preset-dialog" role="dialog" aria-modal="true" aria-label="시나리오 프리셋" onClick={(event) => event.stopPropagation()}>
        <div className="ed-modal-head">
          <div>
            <h3>시나리오 프리셋</h3>
            <p>편성한 부대와 원정 경로를 이름으로 저장해 두고 언제든 다시 불러올 수 있습니다.</p>
          </div>
          <button type="button" className="ed-close-btn" aria-label="프리셋 창 닫기" onClick={onClose}>✕</button>
        </div>

        <div className="ed-preset-save-row">
          <input
            type="text"
            className="ed-search-input"
            placeholder="새 프리셋 이름 입력 (예: 2층 아비터 보스 테스트)"
            aria-label="프리셋 이름"
            value={name}
            onChange={(event) => setName(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") handleSave();
            }}
          />
          <button type="button" className="primary" onClick={handleSave}>
            현재 편성 저장
          </button>
        </div>

        <div className="ed-preset-list">
          {presets.length === 0 ? (
            <div className="ed-empty-presets">
              <p>저장된 시나리오가 아직 없습니다.</p>
              <small>위 입력창에 이름을 적고 현재 편성을 저장해 보세요.</small>
            </div>
          ) : (
            presets.map((preset) => {
              const { state } = preset;
              const squadName = charMap.get(state.squadId) ?? state.squadId;
              const previewPieces = state.roster.slice(0, 5);
              return (
                <article key={preset.id} className="ed-preset-card">
                  <div className="ed-preset-meta">
                    <strong>{preset.name}</strong>
                    <div className="ed-preset-tags">
                      <span>{squadName}</span>
                      <span>{floorLabel(state.floor)}</span>
                      <span>금화 {state.gold}</span>
                      <span>{state.useCustomMap ? `커스텀 경로 ${state.mapNodes.length}지점` : "자동 지도"}</span>
                    </div>
                    <div className="ed-preset-pieces">
                      {previewPieces.map((unit) => {
                        const meta = pieceMap.get(unit.kind);
                        return (
                          <PieceImage
                            key={unit.id}
                            pieceKey={meta?.key ?? "pawn"}
                            owner={0}
                            name={meta?.name ?? ""}
                            className={unit.alive ? "" : "is-dead-preview"}
                          />
                        );
                      })}
                      {state.roster.length > 5 && <small>+{state.roster.length - 5}</small>}
                    </div>
                  </div>
                  <div className="ed-preset-actions">
                    <button type="button" className="primary" onClick={() => onLoadPreset(preset)}>불러오기</button>
                    <button type="button" className="ed-btn-soft" onClick={() => onDuplicatePreset(preset)}>복제</button>
                    <button type="button" className="ed-btn-ghost is-danger" onClick={() => onDeletePreset(preset.id)}>삭제</button>
                  </div>
                </article>
              );
            })
          )}
        </div>
      </div>
    </div>
  );
}
