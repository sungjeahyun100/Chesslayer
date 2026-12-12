import { useState } from "react";
import type { AvengerEventKind, HiddenSubtype } from "../types";
import { getEventMeta, type EventAssetKey } from "./eventCatalog";

const eventAssets = import.meta.glob<string>(
  "../assets/events/*.{webp,png,jpg,jpeg,svg}",
  {
    eager: true,
    query: "?url",
    import: "default",
  },
);

const EXT_PRIORITY = ["webp", "png", "jpg", "jpeg", "svg"] as const;

export function resolveEventAssetUrl(
  kind: AvengerEventKind,
  subtype: HiddenSubtype | null,
): string | undefined {
  const candidates: string[] = [];
  if (kind === "hidden" && subtype) {
    candidates.push(`hidden_${subtype}`, subtype);
  } else {
    candidates.push(kind);
  }
  for (const name of candidates) {
    for (const ext of EXT_PRIORITY) {
      const hit = eventAssets[`../assets/events/${name}.${ext}`];
      if (hit) return hit;
    }
  }
  return undefined;
}

const FALLBACK_SYMBOL: Record<EventAssetKey, string> = {
  ambush: "⚔",
  roulette: "◎",
  lucky_day: "✦",
  unlucky_day: "✕",
  hidden_warehouse: "◈",
  suspicious_contract: "✒",
  secret_weapon: "❖",
  twist_of_fate: "⧗",
  supplies: "▣",
  disposal: "♨",
  random_burn: "☄",
  double_burn: "✦",
  restaurant: "♨",
};

export function EventArtwork({
  kind,
  subtype,
  title,
  compact = false,
}: {
  kind: AvengerEventKind;
  subtype: HiddenSubtype | null;
  title: string;
  compact?: boolean;
}) {
  const meta = getEventMeta(kind, subtype);
  const src = resolveEventAssetUrl(kind, subtype);
  const [failedSrc, setFailedSrc] = useState<string | null>(null);
  const available = src && failedSrc !== src;

  return (
    <div
      className={`event-artwork${compact ? " is-compact" : ""}`}
      data-event-asset={meta.key}
    >
      {available ? (
        <img
          src={src}
          alt={`${title} — ${meta.artLabel}`}
          draggable={false}
          onError={() => setFailedSrc(src)}
        />
      ) : (
        <div
          className="event-artwork-fallback"
          role="img"
          aria-label={`${title} 기본 배경`}
        >
          <span className="event-artwork-crest" aria-hidden="true">
            {FALLBACK_SYMBOL[meta.key]}
          </span>
          <small>{meta.eyebrow}</small>
        </div>
      )}
      <div className="event-artwork-vignette" aria-hidden="true" />
    </div>
  );
}
