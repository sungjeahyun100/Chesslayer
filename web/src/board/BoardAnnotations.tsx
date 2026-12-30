import { useId } from "react";
import type { BoardAnnotation } from "./useBoardAnnotations";

export function BoardAnnotations({ boardAnnotations, annotationPreview, ranks = 8 }: {
  boardAnnotations: BoardAnnotation[];
  annotationPreview: BoardAnnotation | null;
  ranks?: 2 | 8;
}) {
  const markerId = useId();
  if (!boardAnnotations.length && !annotationPreview) return null;
  return (
    <svg className="board-annotations" viewBox={`0 ${8 - ranks} 8 ${ranks}`} preserveAspectRatio="none" aria-hidden="true">
      <defs><marker id={markerId} markerWidth=".42" markerHeight=".42" refX=".36" refY=".21" viewBox="0 0 .42 .42" orient="auto" markerUnits="userSpaceOnUse"><path d="M 0 0 L .42 .21 L 0 .42 Z" /></marker></defs>
      {[...boardAnnotations, ...(annotationPreview ? [annotationPreview] : [])].map(({ from, to }, index) =>
        from === to
          ? <circle key={`${from}-${to}-${index}`} className={`board-annotation-mark ${index === boardAnnotations.length ? "preview" : ""}`} data-cell={from} cx={from % 8 + .5} cy={Math.floor(from / 8) + .5} r=".38" />
          : <line key={`${from}-${to}-${index}`} className={`board-annotation-arrow ${index === boardAnnotations.length ? "preview" : ""}`} data-from={from} data-to={to}
              x1={from % 8 + .5} y1={Math.floor(from / 8) + .5} x2={to % 8 + .5} y2={Math.floor(to / 8) + .5} markerEnd={`url(#${markerId})`} />)}
    </svg>
  );
}
