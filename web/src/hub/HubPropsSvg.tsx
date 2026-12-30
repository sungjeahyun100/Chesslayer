export type PropArtKind =
  | "lectern"
  | "admin"
  | "gacha"
  | "workbench"
  | "anvil"
  | "altar"
  | "crown_altar"
  | "ascension"
  | "resume"
  | "banner"
  | "brazier"
  | "pillar"
  | "shelf"
  | "crate"
  | "capsule_rack"
  | "candle"
  | "forge_fire"
  | "weapon_rack"
  | "balustrade";

export function HubPropSvg({ kind, className = "" }: { kind: PropArtKind; className?: string }) {
  return (
    <svg
      className={`hub-prop-svg hub-prop-${kind} ${className}`.trim()}
      viewBox="0 0 64 64"
      fill="none"
      aria-hidden="true"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      {kind === "lectern" && (
        <>
          {/* Shadow */}
          <ellipse cx="32" cy="56" rx="16" ry="5" fill="#25362f26" />
          {/* Wooden stand pedestal */}
          <path d="M22 54h20l-4-6H26l-4 6Z" fill="#7c5331" stroke="#4a311c" strokeWidth="2" />
          <rect x="28" y="30" width="8" height="20" rx="2" fill="#94653d" stroke="#4a311c" strokeWidth="2" />
          {/* Slanted desk */}
          <path d="M12 18h40l-4 18H16l-4-18Z" fill="#6d4729" stroke="#3f2816" strokeWidth="2" />
          {/* Open book resting on lectern */}
          <g className="lectern-book">
            <path d="M14 15c7-3 14-2 18 2v17c-4-3-11-4-18-1V15Z" fill="#fffdf3" stroke="#3f2816" strokeWidth="2" />
            <path d="M50 15c-7-3-14-2-18 2v17c4-3 11-4 18-1V15Z" fill="#f7f1de" stroke="#3f2816" strokeWidth="2" />
            <path d="M32 17v17" stroke="#b88a36" strokeWidth="2.5" />
            {/* Text lines */}
            <path d="M18 20h9M18 24h9M18 28h7" stroke="#8a9684" strokeWidth="1.8" />
            <path d="M37 20h9M37 24h9M37 28h7" stroke="#8a9684" strokeWidth="1.8" />
            {/* Ribbon bookmark */}
            <path d="M35 33v6l2.5-2 2.5 2v-6" fill="#b44936" stroke="#7d2f21" strokeWidth="1" />
          </g>
        </>
      )}

      {kind === "admin" && (
        <>
          <ellipse cx="32" cy="56" rx="19" ry="5" fill="#25362f24" />
          <rect x="12" y="14" width="40" height="36" rx="5" fill="#f6f1df" stroke="#385743" strokeWidth="2.5" />
          <rect x="16" y="18" width="32" height="28" rx="2" fill="#e6ecde" stroke="#8da087" strokeWidth="1.5" />
          {/* Brass gear */}
          <g transform="translate(32 32)" fill="#d8a84a" stroke="#6d4e1b" strokeWidth="1.8">
            <path d="M-3-13h6l1 3.5 3 1.2 3-2 4.2 4.2-2 3 1.2 3 3.6 1v6l-3.6 1-1.2 3 2 3-4.2 4.2-3-2-3 1.2-1 3.5h-6l-1-3.5-3-1.2-3 2-4.2-4.2 2-3-1.2-3-3.6-1v-6l3.6-1 1.2-3-2-3 4.2-4.2 3 2 3-1.2Z" />
            <circle r="5" fill="#385743" />
          </g>
          {/* Brass pin corners */}
          <circle cx="17" cy="19" r="2" fill="#b88a36" />
          <circle cx="47" cy="19" r="2" fill="#b88a36" />
          <circle cx="17" cy="45" r="2" fill="#b88a36" />
          <circle cx="47" cy="45" r="2" fill="#b88a36" />
        </>
      )}

      {kind === "gacha" && (
        <>
          <ellipse cx="32" cy="57" rx="18" ry="5" fill="#25362f26" />
          {/* Base cabinet */}
          <path d="M16 36h32l4 20H12l4-20Z" fill="#245c50" stroke="#16352e" strokeWidth="2" />
          <rect x="25" y="45" width="14" height="10" rx="2" fill="#152f28" stroke="#e4be6d" strokeWidth="1.6" />
          {/* Dial */}
          <circle cx="32" cy="40" r="4.5" fill="#efd082" stroke="#7c561e" strokeWidth="1.6" />
          <rect x="28.5" y="39" width="7" height="2" rx="1" fill="#244e40" />
          {/* Glass dome */}
          <circle cx="32" cy="24" r="15" fill="#e6f3ec" stroke="#467262" strokeWidth="2" />
          {/* Capsules */}
          <circle cx="26" cy="27" r="5" fill="#d97857" stroke="#5b3324" strokeWidth="1.4" />
          <circle cx="37" cy="28" r="5" fill="#efbf58" stroke="#6d511c" strokeWidth="1.4" />
          <circle cx="31" cy="20" r="4.8" fill="#639a86" stroke="#224438" strokeWidth="1.4" />
          {/* Brass rim & cap */}
          <rect x="16" y="34" width="32" height="4" rx="2" fill="#d9a648" stroke="#6d4f1c" strokeWidth="1.6" />
          <path d="M22 12q10-8 20 0Z" fill="#245c50" stroke="#16352e" strokeWidth="2" />
          <circle cx="32" cy="7" r="3" fill="#efd082" stroke="#6d4f1c" strokeWidth="1.5" />
          <path d="M22 19q2-4 6-6" stroke="#ffffffcc" strokeWidth="2.5" />
        </>
      )}

      {kind === "workbench" && (
        <>
          <ellipse cx="32" cy="56" rx="22" ry="5" fill="#25362f26" />
          {/* Table legs */}
          <rect x="13" y="34" width="6" height="21" rx="1" fill="#6e4728" stroke="#3c2614" strokeWidth="2" />
          <rect x="45" y="34" width="6" height="21" rx="1" fill="#6e4728" stroke="#3c2614" strokeWidth="2" />
          {/* Table top */}
          <path d="M8 22h48l3 13H5l3-13Z" fill="#a77446" stroke="#3c2614" strokeWidth="2.2" />
          <rect x="8" y="31" width="48" height="5" fill="#825631" stroke="#3c2614" strokeWidth="1.8" />
          {/* Blueprint paper */}
          <path d="M16 25h17l2 6H15l1-6Z" fill="#e6f2fa" stroke="#355d75" strokeWidth="1.5" />
          <path d="M19 28h11" stroke="#5b90b0" strokeWidth="1.4" />
          {/* Hammer */}
          <path d="M39 30l7-11" stroke="#5f3b1e" strokeWidth="3" />
          <rect x="41" y="13" width="11" height="7" rx="1.5" transform="rotate(30 46 16)" fill="#96a3a6" stroke="#384346" strokeWidth="1.8" />
        </>
      )}

      {kind === "anvil" && (
        <>
          <ellipse cx="32" cy="56" rx="20" ry="5" fill="#25362f28" />
          {/* Wooden stump */}
          <rect x="18" y="39" width="28" height="16" rx="3" fill="#7d5432" stroke="#452b16" strokeWidth="2" />
          {/* Anvil body */}
          <path d="M11 26h42l-4 9h-8l4 6H19l4-6h-6l-6-9Z" fill="#5e6e6e" stroke="#2c3737" strokeWidth="2.2" />
          <path d="M8 26l8-3h28l8 3-6 4H14l-6-4Z" fill="#8a9d9d" stroke="#2c3737" strokeWidth="2" />
          {/* Forge glint */}
          <path d="M22 25h18" stroke="#e4f2f2" strokeWidth="2" />
          {/* Hammer resting */}
          <path d="M25 18l16-6" stroke="#85532c" strokeWidth="3" />
          <rect x="38" y="7" width="8" height="12" rx="1.5" transform="rotate(-20 42 13)" fill="#d49e46" stroke="#644517" strokeWidth="1.8" />
        </>
      )}

      {kind === "altar" && (
        <>
          <ellipse cx="32" cy="56" rx="22" ry="5" fill="#46281426" />
          <rect x="12" y="45" width="40" height="10" rx="2" fill="#d9ceb8" stroke="#6c5138" strokeWidth="2" />
          <rect x="18" y="29" width="28" height="17" fill="#ebe2cf" stroke="#6c5138" strokeWidth="2" />
          <rect x="10" y="23" width="44" height="7" rx="2" fill="#f8f2e4" stroke="#6c5138" strokeWidth="2" />
          {/* Golden basin & flame */}
          <path d="M22 23q10 7 20 0Z" fill="#d49f42" stroke="#6e4b15" strokeWidth="1.6" />
          <path d="M32 9c5 5 7 9 4 13-2 2-6 2-8 0-3-4-1-8 4-13Z" fill="#e97f3b" stroke="#8a3813" strokeWidth="1.6" />
          <path d="M32 14c2.2 2.5 3 4.5 1.8 6.4-1 1-2.6 1-3.6 0-1.2-1.9-.4-3.9 1.8-6.4Z" fill="#ffe694" />
          {/* Gold emblem */}
          <path d="M32 33l4 4-4 4-4-4Z" fill="#d49f42" stroke="#6e4b15" strokeWidth="1.3" />
        </>
      )}

      {kind === "crown_altar" && (
        <>
          <ellipse cx="32" cy="56" rx="22" ry="5" fill="#3b2b1026" />
          <rect x="11" y="46" width="42" height="9" rx="2" fill="#d9cfba" stroke="#6c5425" strokeWidth="2" />
          <rect x="17" y="30" width="30" height="17" fill="#efe6cf" stroke="#6c5425" strokeWidth="2" />
          <rect x="10" y="25" width="44" height="6" rx="2" fill="#fbf3dc" stroke="#6c5425" strokeWidth="2" />
          {/* Velvet cushion */}
          <rect x="20" y="21" width="24" height="5" rx="2" fill="#7a2f35" stroke="#47181c" strokeWidth="1.4" />
          {/* Golden crown */}
          <path d="M21 21l2-10 6 5 3-7 3 7 6-5 2 10H21Z" fill="#f0c24d" stroke="#7c5415" strokeWidth="1.8" />
          <circle cx="23" cy="10" r="1.6" fill="#fff3b8" />
          <circle cx="32" cy="8" r="1.9" fill="#fff3b8" />
          <circle cx="41" cy="10" r="1.6" fill="#fff3b8" />
          {/* Emblem */}
          <path d="M32 34l4.5 4.5-4.5 4.5-4.5-4.5Z" fill="#e6b850" stroke="#7c5415" strokeWidth="1.3" />
        </>
      )}

      {kind === "ascension" && (
        <>
          <ellipse cx="32" cy="56" rx="14" ry="4" fill="#25362f26" />
          <rect x="19" y="48" width="26" height="8" rx="2" fill="#6f8072" stroke="#304437" strokeWidth="2" />
          <path d="M23 48l4-32 5-7 5 7 4 32Z" fill="#dfe8dd" stroke="#304437" strokeWidth="2.2" />
          <path d="M32 14v28" stroke="#c39234" strokeWidth="2.5" />
          <path d="M27 25l5-4 5 4M26 34l6-5 6 5" stroke="#2f6650" strokeWidth="2" />
        </>
      )}

      {kind === "resume" && (
        <>
          <ellipse cx="32" cy="56" rx="16" ry="4.5" fill="#25362f26" />
          <circle cx="32" cy="30" r="18" fill="#fdf3d3" stroke="#996e20" strokeWidth="2.5" />
          <circle cx="32" cy="30" r="12" fill="#245242" stroke="#e4bd67" strokeWidth="2" />
          <path d="M27 24l12 6-12 6Z" fill="#fff2be" stroke="#b07c24" strokeWidth="1.5" />
          <rect x="20" y="48" width="24" height="7" rx="2" fill="#8b9789" stroke="#3a4c3e" strokeWidth="2" />
        </>
      )}

      {kind === "banner" && (
        <>
          <rect x="29" y="8" width="6" height="48" rx="2" fill="#7c5432" stroke="#3f2916" strokeWidth="2" />
          <path d="M16 14h32v28l-16 8-16-8V14Z" fill="#245443" stroke="#18382c" strokeWidth="2" />
          <path d="M21 19h22v19l-11 6-11-6V19Z" stroke="#e5bf69" strokeWidth="1.8" />
          <path d="M32 23l4 7-4 7-4-7Z" fill="#f3d485" />
        </>
      )}

      {kind === "brazier" && (
        <>
          <ellipse cx="32" cy="55" rx="14" ry="4" fill="#25362f24" />
          <path d="M22 54l4-16h12l4 16H22Z" fill="#5d6963" stroke="#2d3832" strokeWidth="2" />
          <path d="M16 28h32l-4 11H20l-4-11Z" fill="#727f78" stroke="#2d3832" strokeWidth="2" />
          <path d="M32 10c6 6 9 11 5 17-3 3-7 3-10 0-4-6-1-11 5-17Z" fill="#e57a34" stroke="#8f3812" strokeWidth="1.8" />
          <path d="M32 16c2.5 3 3.5 5.5 2 8-1.2 1.2-2.8 1.2-4 0-1.5-2.5-.5-5 2-8Z" fill="#ffe799" />
        </>
      )}

      {kind === "pillar" && (
        <>
          <ellipse cx="32" cy="56" rx="16" ry="4.5" fill="#25362f22" />
          <rect x="17" y="47" width="30" height="9" rx="2" fill="#d9dfd0" stroke="#536655" strokeWidth="2" />
          <rect x="21" y="16" width="22" height="31" fill="#edf0e4" stroke="#536655" strokeWidth="2" />
          <path d="M27 18v27M37 18v27" stroke="#bcc7b3" strokeWidth="2" />
          <rect x="15" y="10" width="34" height="8" rx="2" fill="#dce3d4" stroke="#536655" strokeWidth="2" />
        </>
      )}

      {kind === "shelf" && (
        <>
          <ellipse cx="32" cy="56" rx="20" ry="4" fill="#25362f22" />
          <rect x="12" y="10" width="40" height="45" rx="3" fill="#8b5e39" stroke="#462d18" strokeWidth="2.2" />
          <rect x="16" y="15" width="32" height="10" fill="#593a20" />
          <rect x="16" y="28" width="32" height="10" fill="#593a20" />
          <rect x="16" y="41" width="32" height="10" fill="#593a20" />
          {/* Books & jars */}
          <rect x="18" y="16" width="6" height="9" rx="1" fill="#c96b4d" />
          <rect x="25" y="17" width="6" height="8" rx="1" fill="#4f8872" />
          <rect x="33" y="16" width="7" height="9" rx="1" fill="#e0b254" />
          <rect x="20" y="29" width="12" height="9" rx="1" fill="#e6dcc3" />
          <rect x="36" y="30" width="8" height="8" rx="1" fill="#6f9bb0" />
          <rect x="19" y="42" width="9" height="9" rx="1" fill="#d9a148" />
          <rect x="31" y="42" width="13" height="9" rx="1" fill="#4d7a64" />
        </>
      )}

      {kind === "crate" && (
        <>
          <ellipse cx="32" cy="56" rx="18" ry="4.5" fill="#25362f22" />
          <rect x="14" y="20" width="36" height="34" rx="3" fill="#ba8a54" stroke="#53371b" strokeWidth="2.2" />
          <path d="M14 31h36M14 43h36M16 22l32 30" stroke="#7c5229" strokeWidth="2" />
          <rect x="14" y="20" width="36" height="34" rx="3" stroke="#53371b" strokeWidth="2.2" />
        </>
      )}

      {kind === "capsule_rack" && (
        <>
          <ellipse cx="32" cy="56" rx="18" ry="4" fill="#25362f22" />
          <rect x="14" y="28" width="36" height="26" rx="3" fill="#e7e1cc" stroke="#6d562d" strokeWidth="2" />
          <circle cx="24" cy="24" r="7" fill="#d97857" stroke="#5b3324" strokeWidth="1.6" />
          <circle cx="39" cy="24" r="7" fill="#efbf58" stroke="#6d511c" strokeWidth="1.6" />
          <circle cx="32" cy="15" r="7" fill="#5d9480" stroke="#224438" strokeWidth="1.6" />
          <path d="M17 24h30" stroke="#ffffffaa" strokeWidth="2" />
        </>
      )}

      {kind === "candle" && (
        <>
          <ellipse cx="32" cy="55" rx="12" ry="3.5" fill="#46281422" />
          <path d="M22 54h20l-4-6H26l-4 6Z" fill="#c79541" stroke="#654516" strokeWidth="1.8" />
          <rect x="27" y="28" width="10" height="20" rx="2" fill="#fbf3dd" stroke="#857154" strokeWidth="1.8" />
          <path d="M32 13c3.5 4 5 7 3 11-1.5 2-4.5 2-6 0-2-4-.5-7 3-11Z" fill="#ea843c" stroke="#923b13" strokeWidth="1.5" />
          <path d="M32 18c1.5 2 2 3.5 1.2 5-.7.7-1.7.7-2.4 0-.8-1.5-.3-3 1.2-5Z" fill="#fff0ab" />
        </>
      )}

      {kind === "forge_fire" && (
        <>
          <ellipse cx="32" cy="56" rx="18" ry="4.5" fill="#3a231526" />
          <rect x="14" y="34" width="36" height="21" rx="3" fill="#6b645c" stroke="#302b26" strokeWidth="2.2" />
          <rect x="19" y="26" width="26" height="10" rx="2" fill="#3a2d27" stroke="#241c18" strokeWidth="2" />
          <path d="M32 10c7 6 10 12 6 19-3 3-9 3-12 0-4-7-1-13 6-19Z" fill="#e5662b" stroke="#882d11" strokeWidth="1.8" />
          <path d="M32 17c3 3.5 4 6.5 2.5 9.5-1.5 1.5-3.5 1.5-5 0-1.5-3-.5-6 2.5-9.5Z" fill="#ffe794" />
        </>
      )}

      {kind === "weapon_rack" && (
        <>
          <ellipse cx="32" cy="56" rx="19" ry="4" fill="#25362f22" />
          <path d="M16 53V16h32v37" stroke="#6f4828" strokeWidth="4" />
          <path d="M14 53h36M16 32h32" stroke="#472d18" strokeWidth="2.5" />
          {/* Spears / blades */}
          <path d="M24 49V14" stroke="#8fa0a3" strokeWidth="2.8" />
          <path d="M24 9l3.5 6h-7Z" fill="#c3d2d4" stroke="#3a4a4d" strokeWidth="1.2" />
          <path d="M32 49V18" stroke="#8fa0a3" strokeWidth="2.8" />
          <path d="M32 12l3.5 6h-7Z" fill="#c3d2d4" stroke="#3a4a4d" strokeWidth="1.2" />
          <path d="M40 49V15" stroke="#c99c4c" strokeWidth="2.8" />
          <path d="M40 10l3.5 6h-7Z" fill="#efd083" stroke="#6e4f1c" strokeWidth="1.2" />
        </>
      )}

      {kind === "balustrade" && (
        <>
          <rect x="6" y="26" width="52" height="8" rx="3" fill="#dce2d2" stroke="#536655" strokeWidth="2" />
          <rect x="10" y="34" width="8" height="16" fill="#edf0e4" stroke="#536655" strokeWidth="1.8" />
          <rect x="28" y="34" width="8" height="16" fill="#edf0e4" stroke="#536655" strokeWidth="1.8" />
          <rect x="46" y="34" width="8" height="16" fill="#edf0e4" stroke="#536655" strokeWidth="1.8" />
          <rect x="6" y="48" width="52" height="7" rx="2" fill="#cdd6c2" stroke="#536655" strokeWidth="2" />
        </>
      )}
    </svg>
  );
}
