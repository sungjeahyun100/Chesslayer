import { RelicIcon } from "../ContentArt";

function AbilityGlyph({ id }: { id: string }) {
  switch (id) {
    case "shoot":
      return (
        <>
          <circle cx="12" cy="12" r="7" />
          <circle cx="12" cy="12" r="2.2" fill="currentColor" stroke="none" />
          <path d="M12 2.5v3.5M12 18v3.5M2.5 12H6M18 12h3.5" />
        </>
      );
    case "self_destruct":
      return (
        <>
          <path d="M12 3l2.2 4.6 4.9-1.1-2.6 4.3 4 2.7-4.8 1.2.4 4.8-4.1-2.8-4.1 2.8.4-4.8-4.8-1.2 4-2.7-2.6-4.3 4.9 1.1z" />
          <circle cx="12" cy="12.5" r="2.2" fill="currentColor" stroke="none" />
        </>
      );
    case "corpse_throw":
      return (
        <>
          <path d="M4.5 17.5c2.2-6.5 7.2-10 13.5-9.5" />
          <path d="M14.5 5l3.5 3-3.5 3" />
          <circle cx="6.5" cy="17.5" r="2" />
        </>
      );
    case "feast":
      return (
        <>
          <path d="M6 3v7a2.5 2.5 0 0 0 5 0V3M8.5 3v18" />
          <path d="M17.5 21V3c-2.2 1.4-3.2 4.2-3 7.5h3" />
        </>
      );
    case "sacrifice":
      return (
        <>
          <path d="M12 20.5c-4.5-3.2-7-6.2-7-9.6A4.2 4.2 0 0 1 12 8a4.2 4.2 0 0 1 7 2.9c0 3.4-2.5 6.4-7 9.6z" />
          <path d="M12 4V2M9.5 11.5l5 5M14.5 11.5l-5 5" />
        </>
      );
    case "typhoon_shift":
      return (
        <>
          <path d="M4 9a8 8 0 0 1 13.5-3.5L20 8" />
          <path d="M20 4v4h-4" />
          <path d="M20 15a8 8 0 0 1-13.5 3.5L4 16" />
          <path d="M4 20v-4h4" />
        </>
      );
    case "king_reposition":
      return (
        <>
          <path d="M4 18h16l-1.5-8.5-4.5 3.5L12 6l-2 7-4.5-3.5z" />
          <path d="M6 21h12" />
        </>
      );
    case "boss_shot":
      return (
        <>
          <path d="M3 12h7l5-4v8l-5-4" />
          <path d="M17.5 7l3-2.5M18.5 12H22M17.5 17l3 2.5" />
        </>
      );
    case "boss_reload":
      return (
        <>
          <rect x="6" y="7" width="4" height="12" rx="1" />
          <rect x="14" y="7" width="4" height="12" rx="1" />
          <path d="M6 10h4M14 10h4M12 3v3M10 4.5h4" />
        </>
      );
    case "plant_explosive":
      return (
        <>
          <circle cx="11" cy="14" r="6" />
          <path d="M15 9.5l2.5-2.5" />
          <path d="M18.5 4.5l1-1.5M20.5 7h1.5M16 3.5l-.5-1.5" />
        </>
      );
    case "ignite_explosives":
      return (
        <>
          <path d="M12.5 3c1.5 3.2 5 5.2 5 9.6a5.5 5.5 0 0 1-11 0c0-2.5 1.2-4.6 2.8-6.2.1 1.6 1 2.7 2.2 3-.6-2.4.1-4.6 1-6.4z" />
          <path d="M12 18a2.5 2.5 0 0 0 2.5-2.5c0-1.4-1-2.4-2.5-3.5-1.5 1.1-2.5 2.1-2.5 3.5A2.5 2.5 0 0 0 12 18z" />
        </>
      );
    case "position_shift":
      return (
        <>
          <path d="M4 8h14l-3.5-3.5" />
          <path d="M20 16H6l3.5 3.5" />
        </>
      );
    case "unequal_exchange":
      return (
        <>
          <path d="M12 4v16M5 7h14" />
          <path d="M6 7l-2.5 5.5h5zM18 9.5l-2.5 5.5h5z" />
          <path d="M8.5 20h7" />
        </>
      );
    case "vampirism":
      return (
        <>
          <path d="M12 3.5c3.2 4.1 6 7.5 6 11a6 6 0 0 1-12 0c0-3.5 2.8-6.9 6-11z" />
          <path d="M10 15.2a2.5 2.5 0 0 0 3.2 1.2" />
        </>
      );
    case "space_expansion":
      return (
        <>
          <rect x="8.5" y="8.5" width="7" height="7" rx="1" />
          <path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5" />
        </>
      );
    case "time_stop":
      return (
        <>
          <circle cx="12" cy="13" r="7.5" />
          <path d="M9.5 3h5M12 3v2.5M12 9.5V13l2.5 2" />
        </>
      );
    case "space_erasure":
      return (
        <>
          <path d="M4 8V4h4M16 4h4v4M4 16v4h4M20 16v4h-4" />
          <path d="M8.5 8.5l7 7M15.5 8.5l-7 7" />
        </>
      );
    case "annihilation":
      return (
        <>
          <circle cx="12" cy="12" r="4" />
          <path d="M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3M5.3 5.3l2.2 2.2M16.5 16.5l2.2 2.2M18.7 5.3l-2.2 2.2M7.5 16.5l-2.2 2.2" />
        </>
      );
    case "build_barrier":
      return (
        <>
          <path d="M12 3l7.5 3.5v5.3c0 4.6-3.1 8-7.5 9.2-4.4-1.2-7.5-4.6-7.5-9.2V6.5z" />
          <path d="M8.5 11.5h7M12 8.5v7" />
        </>
      );
    default:
      return (
        <>
          <path d="M12 3l2.6 5.4L20.5 12l-5.9 3.6L12 21l-2.6-5.4L3.5 12l5.9-3.6z" />
          <circle cx="12" cy="12" r="1.8" fill="currentColor" stroke="none" />
        </>
      );
  }
}

export function AbilityIcon({
  id,
  name,
  isRelic = false,
  className = "",
}: {
  id: string;
  name: string;
  isRelic?: boolean;
  className?: string;
}) {
  if (isRelic || id === "alekhine_battery" || id === "frontline_leap") {
    return <RelicIcon id={id} name={name} className={className} />;
  }
  return (
    <svg
      className={className}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.9"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <AbilityGlyph id={id} />
    </svg>
  );
}
