export const encounterTierNames = { normal: "일반", elite: "정예", boss: "보스" } as const;

export interface FormationPiece {
  id: number;
  kind: number;
  key: string;
  name: string;
  cell: number;
}

export interface EncounterSummary {
  index: number;
  id: string;
  name: string;
  description: string;
  floor: number;
  dungeon_id?: string | null;
  dungeon_name?: string | null;
  final: boolean;
  tier: keyof typeof encounterTierNames;
  random_royal: boolean;
  warehouse_objective: boolean;
  authored_formation: boolean;
  battle_statuses: string[];
}

export interface EncounterFormation {
  pieces: FormationPiece[];
  royal_id: number;
  additional_royal_ids: number[];
}

export interface EncounterEntry extends EncounterSummary {
  formations: EncounterFormation[];
}
