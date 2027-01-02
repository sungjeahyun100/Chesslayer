import { useState } from "react";
import { PieceImage } from "../PieceImage";

export type PlaytestPreset = {
  id: string;
  category: string;
  title: string;
  summary: string;
  checklist: string[];
  covered_pieces: { key: string; name: string }[];
  supports_mirror: boolean;
};

export type PlaytestControls = {
  catalog: PlaytestPreset[];
  start: (entry: PlaytestPreset, enemy: boolean) => void;
};

export function PlaytestPresetBoard({ catalog, start }: PlaytestControls) {
  const [query, setQuery] = useState("");
  const [category, setCategory] = useState("");
  const normalize = (s: string) => s.toLowerCase().replace(/\s/g, "");
  const results = catalog.filter((p) =>
    (!category || category === p.category) &&
    [p.title, p.summary, p.id, p.category, ...p.checklist, ...p.covered_pieces.flatMap(piece => [piece.name, piece.key])]
      .some(text => normalize(text).includes(normalize(query))),
  );

  return (
    <section aria-label="전투 프리셋 보드">
      <div className="ed-playtest-filters">
        <input type="search" aria-label="기물명 또는 키워드" placeholder="기물명 또는 키워드 검색"
          value={query} onChange={event => setQuery(event.target.value)} />
        <select aria-label="프리셋 분류" value={category} onChange={event => setCategory(event.target.value)}>
          <option value="">전체 분류</option>
          {[...new Set(catalog.map(p => p.category))].map(name => <option key={name}>{name}</option>)}
        </select>
        <strong role="status">{results.length} / {catalog.length}개 보드</strong>
        <small>프리셋 전투는 진행 중인 원정을 덮어쓰지 않습니다.</small>
      </div>
      {!results.length && <button className="ed-btn-soft" onClick={() => { setCategory(""); setQuery(""); }}>
        검색 결과가 없습니다 · 필터 초기화
      </button>}
      <div className="ed-playtest-grid">
        {results.map(p => (
          <article key={p.id} className="ed-panel ed-playtest-card">
            <small>{p.category}</small>
            <h3>{p.title}</h3>
            <p>{p.summary}</p>
            <div className="ed-playtest-chips">
              {p.covered_pieces.map(piece => (
                <span key={piece.key} title={piece.key}>
                  <PieceImage pieceKey={piece.key} name="" />{piece.name}
                </span>
              ))}
            </div>
            <ul>{p.checklist.map(item => <li key={item}>{item}</li>)}</ul>
            <div className="ed-playtest-actions">
              <button className="primary" onClick={() => start(p, false)}>아군으로 바로 시작</button>
              {p.supports_mirror
                ? <button className="ed-btn-soft" onClick={() => start(p, true)}>적군으로 바로 시작</button>
                : <small>아군 원정 효과 전용</small>}
            </div>
          </article>
        ))}
      </div>
    </section>
  );
}
