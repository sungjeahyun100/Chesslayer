import type { RelicId } from "./types";

const relics = import.meta.glob<string>("./assets/relics/*.svg", {
  eager: true,
  query: "?url",
  import: "default",
});
const items = import.meta.glob<string>("./assets/items/*.{svg,webp,png}", {
  eager: true,
  query: "?url",
  import: "default",
});

export function ItemIcon({ image }: { image: string }) {
  const src = items[`./assets/items/${image}.svg`]
    ?? items[`./assets/items/${image}.webp`]
    ?? items[`./assets/items/${image}.png`];
  return src ? <img className="item-icon" src={src} alt="" draggable={false} />
    : <span className="item-icon item-icon-fallback" aria-hidden="true">◆</span>;
}

export function RelicIcon({ id, name, className = "" }: { id: RelicId; name: string; className?: string }) {
  const src = relics[`./assets/relics/${id}.svg`];
  return src ? <img className={`relic-icon ${className}`} src={src} alt={`${name} 아이콘`} draggable={false} /> : <TacticalIcon id={id} name={name} className={`relic-icon ${className}`} />;
}

const glyphs: Record<string, string> = {
  generic: "M20 15H60V65H20ZM28 27H52M28 39H52M28 51H46",
  reinforcement: "M22 58V44H58V58M40 18V49M28 30L40 18L52 30M17 64H63",
  carnival_flare: "M29 61L44 33L52 38L39 65ZM48 14V26M61 20L55 29M33 18L40 28M48 34L38 32L42 22L49 27L56 26L58 35Z",
  empty_goblet: "M24 15H56V32Q56 47 40 47Q24 47 24 32ZM40 47V64M28 65H52",
  torn_menu: "M20 14H61L56 27L63 39L55 53L61 66H20ZM28 25H47M28 36H46M28 47H44M28 58H46",
  last_plate: "M40 14A26 26 0 1 0 40 66A26 26 0 1 0 40 14M40 24A16 16 0 1 0 40 56A16 16 0 1 0 40 24M36 39H44",
  golden_tray: "M15 40H65L59 48H21ZM23 37Q24 19 40 19Q56 19 57 37M36 14H44M12 54H68M21 61H59",
  smiling_mask: "M19 19Q40 11 61 19L57 45Q40 70 23 45ZM27 28L33 32M47 32L53 28M29 43Q40 57 51 43",
  eternal_feast_bell: "M19 53L24 45V30Q24 17 40 17Q56 17 56 30V45L61 53ZM34 59Q40 68 46 59M36 13H44",
  fire_control: "M22 58L41 26L52 33L36 60ZM38 25L44 15L58 23L53 34M15 64H65M18 34L10 26M26 22L24 10",
  ballistic_computer: "M16 18H64V52H16ZM25 60H55M40 52V60M23 42L33 32L43 36L56 25",
  recon_scope: "M12 44L21 25L34 28L32 50ZM46 28L59 25L68 44L48 50ZM34 34H46M22 18V25M58 18V25",
  silencer: "M16 48L47 22L56 31L25 57ZM47 22L58 13L67 22L56 31M24 50L29 55M32 43L37 48M40 36L45 41",
  alekhine_battery: "M22 17H55L49 11M55 17L49 23M58 63H25L31 57M25 63L31 69M14 29V38L18 42L16 52H34L32 42L36 38V29H30V34H21V29ZM46 47L43 30L51 36L55 26L59 36L67 30L64 47ZM46 52H64",
  frontline_leap: "M40 62V16M29 27L40 16L51 27M21 30A6 6 0 1 1 21 42A6 6 0 1 1 21 30M18 42L13 55H29L24 42M59 30A6 6 0 1 1 59 42A6 6 0 1 1 59 30M56 42L51 55H67L62 42",
  irregular_ambush: "M15 54L40 29V43M40 29H26M40 13V19M40 39V44M33 51L47 65M47 51L33 65M58 29H66M62 25V33",
  desperation_banner: "M22 66V15Q33 9 42 15T63 15L57 27L63 39Q53 45 43 39T22 39M34 54L41 55L44 48L48 55L56 54L50 60L52 67L44 63L38 67L39 60Z",
  cell_division: "M40 29C32 14 12 21 12 40S32 66 40 51C48 66 68 59 68 40S48 14 40 29ZM26 34A6 6 0 1 1 26 46A6 6 0 1 1 26 34M54 34A6 6 0 1 1 54 46A6 6 0 1 1 54 34M40 13V20M40 60V67",
  vanguard_frenzy: "M21 40L14 30M25 28L21 18M51 27L57 15M36 34A10 10 0 1 1 47 34L52 44M34 39L26 58H52M23 64H51M60 31L47 47H57L51 60L67 42H57Z",
  phantom_reinforcements: "M18 19H27V26H35V19H45V26H53V19H62V32L57 38V63L48 55L40 63L32 55L23 63V38L18 32ZM23 38H57M34 45V49M46 45V49M12 47V54M68 41V48",
  dress_code: "M30 16L18 21L11 35L22 41L26 34V63H54V34L58 41L69 35L62 21L50 16L40 29ZM30 16L33 34L40 29L47 34L50 16M40 36L36 42L44 46L37 52L42 57",
};

function TacticalIcon({ id, name, className }: { id: string; name: string; className: string }) {
  const path = glyphs[id] ?? glyphs.generic;
  return <svg className={className} data-art-placeholder={path === glyphs.generic || undefined}
    viewBox="0 0 80 80" role="img" aria-label={`${name} 아이콘`}>
    <circle cx="40" cy="40" r="37" fill="#F7F6F5" stroke="#D9D7D5" strokeWidth="2" />
    <path d={path} fill="none" stroke="#3C3C3C" strokeWidth="3" strokeLinecap="round" strokeLinejoin="round" />
  </svg>;
}
