import { RelicIcon } from "./ContentArt";
import type { EncounterEntry } from "./encounters";
import { floorLabel } from "./progress";
import type { Character, GameModeId, Progress, RunMode } from "./types";

export function SquadSelection({ choices, encountersByMode, character, onCharacter, floor, onFloor, progress, mode, developerMode, onBack, onStart, onToggleDeveloperMode, ready }: {
  choices: Character[]; encountersByMode: Record<GameModeId, EncounterEntry[]>; character: GameModeId | null; onCharacter: (id: GameModeId) => void;
  floor: number; onFloor: (floor: number) => void; progress: Progress;
  mode: RunMode; developerMode: boolean; onBack: () => void; onStart: () => void;
  onToggleDeveloperMode: () => void; ready: boolean;
}) {
  const available = choices.filter((choice) => mode === "campaign" || choice.supports_endless);
  const selected = available.find((choice) => choice.id === character);
  const preview = selected ?? available[0];
  const encounters = preview ? encountersByMode[preview.id] : undefined;
  const finale = encounters?.find((encounter) => encounter.final);
  return <main className="selection-page" data-mode={mode}>
    <button className="text-button" onClick={onBack}>← 처음으로</button>
    <p className="eyebrow">CHOOSE YOUR EXPEDITION</p>
    <h1>원정에 나설 부대</h1>
    <p className="muted">{mode === "endless"
      ? "무한 모드 · 패배할 때까지 원정이 이어집니다."
      : `${available.length === 1 ? available[0].name : "부대"}를 선택하고 원정을 시작하세요.`}</p>
    {ready && available.length === 0 && <p>이 원정 형식에 등록된 부대가 없습니다.</p>}
    <div className="characters">
      {available.map((choice) => <button key={choice.id}
        type="button" className={`character ${character === choice.id ? "chosen" : ""}`}
        data-squad-id={choice.id} aria-pressed={character === choice.id} onClick={() => onCharacter(choice.id)}>
        {choice.relic && <RelicIcon id={choice.relic} name={choice.name} className="character-icon" />}
        <span className="eyebrow">{choice.title}</span><h2>{choice.name}</h2>
        <p>{choice.description}</p>{choice.tactics && <small className="squad-tactics">{choice.tactics}</small>}
        <span className="character-radio">{character === choice.id ? "● 선택됨" : "○ 선택하기"}</span>
      </button>)}
    </div>
    <div className="developer-access">
      <button className={`developer-unlock ${developerMode ? "active" : ""}`} onClick={onToggleDeveloperMode}
        disabled={!ready} aria-pressed={developerMode}>개발자 모드 {developerMode ? "끄기" : "켜기"}</button>
    </div>
    {developerMode && mode === "campaign" && preview && <div className="floor-selection" role="group" aria-label="개발자 출발 층 선택">
      {Array.from({ length: preview.campaign_floors ?? 1 }, (_, index) => index + 1).map((value) => {
        const bossName = encounters?.find((e) => !e.final && e.floor === value && e.tier === "boss")?.name;
        return <button key={value} type="button" className={floor === value ? "selected" : ""}
          aria-pressed={floor === value} onClick={() => onFloor(value)}>
          <strong>{floorLabel(value)}</strong>{bossName && <span>보스 {bossName}</span>}
        </button>;
      })}
      {progress.final_unlocked && finale && <button type="button" className={`final-destination ${floor === 0 ? "selected" : ""}`}
        aria-pressed={floor === 0} onClick={() => onFloor(0)}><strong>최종 결전 · {finale.name}</strong></button>}
    </div>}
    <div className="launch"><span className="muted">{selected?.name ?? "부대를 선택하세요"} · {mode === "endless" ? "무한 원정 · 1층 출발" : floorLabel(floor)}</span>
      <button className="primary large" onClick={onStart} disabled={!ready || !selected}>런 시작 <span>→</span></button>
    </div>
  </main>;
}
