export type RangedVfxProfile =
  | { kind: "Tracer"; count: number; intervalMs: number }
  | { kind: "ExplosiveDirect"; recoil: "standard" | "heavy" }
  | { kind: "ExplosivePenetrate"; recoil: "standard" | "heavy" }
  | { kind: "ExplosiveArc"; shells: 1 | 2; recoil: "standard" | "heavy" };

export const PIECE_RANGED_VFX_PROFILES: Record<string, RangedVfxProfile> = {
  // 총기/예광탄 계열 (기존 기본 예광탄 이펙트 유지)
  pistol_infantry: { kind: "Tracer", count: 1, intervalMs: 115 },
  tribal_dictator: { kind: "Tracer", count: 1, intervalMs: 115 },
  rifleman: { kind: "Tracer", count: 3, intervalMs: 115 },
  sniper: { kind: "Tracer", count: 3, intervalMs: 115 },
  marksman: { kind: "Tracer", count: 3, intervalMs: 115 },
  commando: { kind: "Tracer", count: 3, intervalMs: 115 },
  elite_commando: { kind: "Tracer", count: 3, intervalMs: 115 },
  special_commander: { kind: "Tracer", count: 3, intervalMs: 115 },
  machine_gun_drone: { kind: "Tracer", count: 10, intervalMs: 40 },

  // 직사 관통 (ExplosivePenetrate)
  ap_tank: { kind: "ExplosivePenetrate", recoil: "standard" },
  fragment_tank: { kind: "ExplosivePenetrate", recoil: "standard" },

  // 직사 폭발 (ExplosiveDirect)
  tank: { kind: "ExplosiveDirect", recoil: "standard" },
  he_tank: { kind: "ExplosiveDirect", recoil: "standard" },

  // 곡사 폭발 (ExplosiveArc)
  double_barrel: { kind: "ExplosiveArc", shells: 2, recoil: "heavy" },
  grenade_launcher_drone: { kind: "ExplosiveArc", shells: 1, recoil: "standard" },
  mortar: { kind: "ExplosiveArc", shells: 1, recoil: "standard" },
};

const DEFAULT_TRACER_PROFILE: RangedVfxProfile = {
  kind: "Tracer",
  count: 3,
  intervalMs: 115,
};

export function resolveRangedVfxProfile(
  actorKey: string,
  effectId: string,
  isDiagonal: boolean,
): RangedVfxProfile {
  if (effectId === "penetrating_shot") {
    return { kind: "ExplosivePenetrate", recoil: "standard" };
  }
  if (effectId === "blast_shot") {
    const mapped = PIECE_RANGED_VFX_PROFILES[actorKey];
    if (mapped && (mapped.kind === "ExplosiveDirect" || mapped.kind === "ExplosiveArc")) {
      return mapped;
    }
    return isDiagonal
      ? { kind: "ExplosiveArc", shells: 2, recoil: "heavy" }
      : { kind: "ExplosiveDirect", recoil: "standard" };
  }
  return PIECE_RANGED_VFX_PROFILES[actorKey] ?? DEFAULT_TRACER_PROFILE;
}
