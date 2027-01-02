import type { GrowthView, RecruitPlacement, RestHubView } from "./expedition/expeditionView";

export type Phase =
  "map" | "combat" | "reward" | "treasure" | "rest" | "event" | "shop" | "victory" | "defeat";
export interface PieceStatus {
  id: string;
  stacks: number;
  label: string;
  description?: string;
}
export interface PassivePresentation {
  id: string;
  icon: string;
  name: string;
  description: string;
  condition?: string;
  allied_only?: boolean;
  show_in_compendium?: boolean;
}
export interface ActiveAbilityInfo {
  id: string;
  copied_kind?: number;
  effect_id: string;
  icon: string;
  name: string;
  description: string;
  condition?: string;
  mana_cost?: number;
  cooldown?: number;
}
export interface AbilityCooldownView {
  id: string;
  copied_kind?: number;
  name: string;
  cooldown: number;
  remaining: number;
}
export type RandomAbilityCategory = "max_mana" | "move_mana_cost" | "attack" | "health";

export interface RandomAbilityView {
  id: string;
  category: RandomAbilityCategory;
  key: string;
  icon: string;
  name: string;
  description: string;
}
export interface PiecePresentation {
  movement_archetype?: string;
  movement_note?: string;
  movement_only?: boolean;
  quick_movement?: string;
  quick_special?: string;
  quick_special_from_description?: boolean;
  public_codex?: boolean;
  passive_abilities?: PassivePresentation[];
}
export interface Piece {
  boss?: BossState;
  stats?: { health: number; max_health: number; attack: number; move_rights: number; disarmed: boolean; name: string | null };
  class?: "pawn" | "minor" | "major" | "other";
  score?: number;
  id: number;
  kind: number;
  move_mana_cost?: number;
  layer?: number;
  name: string;
  key: string;
  image_key?: string;
  movement?: string | null;
  presentation?: PiecePresentation;
  active_ability_info?: ActiveAbilityInfo[];
  random_abilities?: RandomAbilityView[];
  ability_cooldowns?: AbilityCooldownView[];
  rolled_movement?: { kind: number; name: string; additional: number | null; additional_name: string | null };
  can_act?: boolean;
  description: string;
  owner: number;
  cell: number;
  square: string;
  royal: boolean;
  ward: boolean;
  self_defense: boolean;
  absorbed_moves: string[];
  absorbed_move_kinds?: number[];
  statuses: PieceStatus[];
  hatch_turns_remaining?: number;
  dice_roll: number | null;
}
export interface Ability {
  piece_id: number;
  kind: string;
  id: string;
  name: string;
  description: string;
  effect_id?: string;
  icon?: string;
  condition?: string;
  cooldown?: number;
  copied_kind?: number | null;
  mana_cost?: number | null;
  min_targets: number;
  max_targets: number;
  ordered_targets?: number[][];
  targets: { cell: number; chance: number | null; blast: number[]; paths: number[][] }[];
}
export interface CellEffect {
  id: string;
  cell: number;
  source: { owner: number; piece_id: number | null };
  expires_at_round: number;
  remaining: number;
}
export interface EnemyInspection {
  piece_id: number;
  cell: number;
  moves: { to: number; captures: number[]; route: number[] | null }[];
  active_ability_info?: ActiveAbilityInfo[];
  effects?: {
    effect_id: string;
    ability_id?: string;
    min_targets?: number;
    max_targets?: number;
    targets: number[];
    area: number[];
    ordered_targets?: number[][];
    possible_hits?: number[];
  }[];
}
export interface BossState {
  actor_id?: number;
  hp: number;
  ammo: number;
  max_ammo: number;
  hook_target: number | null;
  hook_name: string | null;
  learned: string[];
  learned_abilities: { name: string; description: string }[];
}
export type ImpactResult = "none" | "hit" | "miss" | "ward" | "corpse";
export type ActionTarget = { cell: number; piece_id: number | null };
export type EffectHit = { cell: number; piece_id: number; hp_before: number; hp_after: number };
export type PieceRelocation = { piece_id: number; from: number; to: number };
export type CorpseChange = { piece_id: number; cell: number; change: "created" | "consumed" };
export type PieceRemoval = { piece_id: number; cell: number };
export type BounceSurface = "edge" | "bouncing_pawn" | "elastic_body";
export type BouncePoint = { cell: number; wall?: number; surface: BounceSurface };
export type PenetrationContact = {
  cell: number;
  piece_id: number;
  result: ImpactResult;
  removed: boolean;
};
export type PenetrationRay = {
  direction: [number, number];
  cells: number[];
  contacts: PenetrationContact[];
};
export type CombatEvent =
  | { kind: "action_resolved"; action_id: string; effect_id: string; actor_id: number;
      from: number; targets: ActionTarget[]; destination: number | null;
      result: ImpactResult; path: number[]; bounces?: BouncePoint[]; area: number[];
      penetration_rays?: PenetrationRay[]; hits?: EffectHit[];
      relocations?: PieceRelocation[]; corpse_changes?: CorpseChange[]; removals?: PieceRemoval[] }
  | { kind: "concealed_impact"; targets: ActionTarget[]; result: ImpactResult;
      hits?: EffectHit[]; removals?: PieceRemoval[] }
  | { kind: "space_expansion"; actor_id: number; remaining: number; phase: "started" | "ended";
      relocations?: PieceRelocation[] }
  | { kind: "time_stop"; actor_id: number; remaining: number; phase: "started" | "ended" }
  | { kind: "shotgun"; actor_id: number; from: number; toward: number; area: number[];
      rays: { direction: [number, number]; cells: number[] }[];
      hits: { cell: number; piece_id: number; result: "hit" | "miss" | "ward" | "corpse" }[] }
  | { kind: "chain_pull"; boss_id: number; boss_cell: number; piece_id: number; from: number; to: number }
  | { kind: "status_triggered"; piece_id: number; cell: number; status: "death_threshold" | "ward" };
export type Rarity = "common" | "rare" | "epic" | "legendary";
export type RelicId = string;
export type RelicVisualState = "active" | "inactive" | "passive";
export interface Relic {
  id: RelicId;
  rarity?: Rarity;
  visual_state?: RelicVisualState;
  name: string;
  description: string;
  status: string | null;
}
export type Reward =
  | { type: "relic"; definition: Relic }
  | { type: "item"; id: string; name: string; description: string; image: string; quantity: number }
  | { type: "recruit"; kind: number; name: string; description: string; image: string };

export type RewardOffer = { id: number; claimed: boolean; can_claim: boolean; reward: Reward };

export type ItemTarget =
  | { type: "none" }
  | { type: "piece"; id: number }
  | { type: "cell"; cell: number };

export interface InventoryItem {
  id: string;
  name: string;
  description: string;
  image: string;
  quantity: number;
  usable: boolean;
  targets: ItemTarget[];
}

export interface ManaResource {
  amount: number;
  pays_for_movement: boolean;
  policy: {
    initial: number;
    turn_start: { kind: "reset" | "add"; amount: number };
  };
}

export type EventKind = "rescue" | "enhancement" | "prayer" | "shop" | "sacrifice" | "blacksmith" | "ambush" | "minefield";
export type EventStage = "choosing" | "resolved" | "completed";
export interface EventPieceKind {
  kind: number;
  key: string;
  name: string;
}
export interface EventPiece extends EventPieceKind {
  id: number;
  cell: number | null;
}
export type EventEffect = { kind: "piece_loss"; before: EventPiece; after: EventPiece };
export interface EventChoiceView {
  id: string;
  label: string;
  disabled: boolean;
}
export interface EventResult {
  choice_id: string | null;
  message: string;
  effects: EventEffect[];
}
type EventService = (
  | { service: "recruit"; offers: EventPieceKind[]; placements: { cell: number; replace_id: number | null }[]; recruited_id: number | null }
  | { service: "enhance"; remaining: number; stones_gained: number; targets: number[] }
  | { service: "revive"; remaining: number; cost: number; targets: number[]; revived: number[] }
  | { service: "shop" }
  | { service: "sacrifice"; stones_per_piece: number; targets: number[]; sacrificed: EventPiece[]; count: number; stones_gained: number }
  | { service: "duel"; participant: EventPiece; start_cell: number; enemy: EventPiece; won: boolean | null }
  | { service: "minefield"; target: EventPiece }
);
export type GrowthAction =
  | { type: "evolve"; piece_id: number; target: number; stone: "imperfect" | "perfect"; count: number }
  | { type: "use_item"; id: string; target: ItemTarget };
export type EventAction = GrowthAction
  | { type: "recruit"; offer_index: number; cell: number; replace_id: number | null }
  | { type: "revive"; piece_id: number }
  | { type: "sacrifice"; piece_ids: number[] };
export type EventCommand = {
  type: "event_action"; instance_id: number; revision: number; action: EventAction;
};

export type EventView = EventService & {
  kind: EventKind;
  instance_id: number;
  revision: number;
  category: "positive" | "neutral" | "negative";
  stage: EventStage;
  title: string;
  description: string;
  grade: "common" | "danger" | "rare";
  choices: EventChoiceView[];
  result: EventResult | null;
};

export type ExpeditionOutcome = "victory" | "defeat";

export interface ExpeditionView {
  floor: number;
  total_floors: number;
  outcome: ExpeditionOutcome | null;
}

export interface MoveView {
  from: number;
  to: number;
  promotion: Promotion | null;
  mana_cost: number | null;
  ambush_target?: number;
  ambush_label?: string;
}

export interface Snapshot {
  ascension: number;
  battle_time_limit_ms: number | null;
  battle_time_remaining_ms: number | null;
  can_end_turn: boolean;
  can_undo: boolean;
  can_retry_battle: boolean;
  rest: RestHubView | null;
  growth: GrowthView | null;
  recruit_placements: RecruitPlacement[];
  bosses_defeated?: number;
  expedition: ExpeditionView;
  event: EventView | null;
  boss: BossState | null;
  combat_events: CombatEvent[];
  subspace?: { actor_id: number; remaining: number; cells: { cell: number; file: number; rank: number }[] };
  time_stop?: { actor_id: number; frozen_owner: number; remaining: number };
  concealed_enemies?: { id: number; kind: number; key: string; image_key?: string; name: string; description: string;
    royal: boolean; effect_id: "conceal_position" }[];
  phase: Phase;
  map: {
    rows: number;
    lanes: number;
    current: number | null;
    path: number[];
    nodes: MapNode[];
    boss_preview?: BossPreview | null;
  };
  node_kind: NodeKind | null;
  node_reward: Relic | null;
  encounter: string;
  turn: number;
  round: number;
  actions_left: number;
  mana: number;
  resources: { mana: ManaResource | null };
  initiative_turns_left: number;
  enemy_initiative_turns_left: number;
  pieces: Piece[];
  moves: MoveView[];
  next_battle_pieces: Piece[];
  relics: Relic[];
  log: string[];
  reward_offers: RewardOffer[];
  reward_recruit_claimed: boolean;
  can_continue_reward: boolean;
  reward_continuation: "map" | "next_floor" | "victory" | null;
  inventory: InventoryItem[];
  rest_options: RestOption[];
  upgrade_paths: UpgradePath[];
  royal_name: string;
  royal_names: string[];
  seed: number;
  floor: number;
  cleared_stages: number;
  gold: number;
  shop_products?: ShopOffer[];
  shop_roster?: { has_free_slot: boolean; piece_bought: boolean; incineration: ShopIncineration[] };
  shop_reroll_cost?: number;
  reinforcement_options: RestOption[];
  hunger_protection_options: RestOption[];
  abilities: Ability[];
  cell_effects: CellEffect[];
  effect_choice: { name: string; targets: number[]; can_finish: boolean } | null;
}
export interface ShopOffer {
  index: number;
  price: number;
  purchased: boolean;
  name: string;
  description: string;
  image: string | null;
  upgrade_level: number | null;
  product:
    | { type: "piece"; kind: number }
    | { type: "item"; id: string; quantity: number }
    | { type: "relic"; relic: RelicId }
    | { type: "upgrade"; id: number; target: number };
}
export interface ShopIncineration {
  id: number;
  name: string;
  image: string;
  alive: boolean;
  origin: number;
  refund: number;
}
export type Command =
  | { type: "sync_battle_timer"; remaining_ms: number }
  | EventCommand
  | GrowthAction
  | { type: "recruit"; offer_id: number; cell: number; replace_id: number | null }
  | { type: "rest_recruit"; offer_index: number; cell: number; replace_id: number | null }
  | { type: "rest_skip_recruit" }
  | { type: "rest_clear_slot"; piece_id: number }
  | { type: "select_node"; id: number }
  | { type: "move"; from: number; to: number; promotion?: number }
  | { type: "ambush"; from: number; to: number; victim: number }
  | { type: "undo_battle_action" }
  | { type: "retry_battle" }
  | { type: "end_turn" | "enemy_step" | "claim_treasure" | "skip_treasure" | "rest_skip" }
  | { type: "enemy_step_selected"; from: number | null; index: number | null }
  | { type: "enemy_piece_step_selected"; piece_id: number; index: number }
  | { type: "enemy_ability_selected"; from: number; ability: Ability["id"]; targets: number[]; copied_kind?: number | null }
  | { type: "claim_reward_offer"; id: number }
  | { type: "use_item"; id: string; target: ItemTarget }
  | { type: "continue_reward" }
  | { type: "developer_set_upgrade"; id: number; target: number }
  | { type: "rest_revive" | "reinforce"; id: number }
  | { type: "event_choice"; instance_id: number; choice: string }
  | { type: "shop_buy"; index: number }
  | { type: "shop_incinerate"; id: number }
  | { type: "shop_reroll" }
  | { type: "shop_leave" }
  | { type: "use_ability"; from: number; ability: Ability["id"]; targets: number[]; copied_kind?: number | null }
  | { type: "protect_hunger"; id: number }
  | { type: "resolve_effect"; target: number }
  | { type: "abandon_expedition" };

export type EnemyCommand = Extract<Command, { type: "enemy_step_selected" | "enemy_piece_step_selected" | "enemy_ability_selected" }>;

export interface BossPreview {
  kind: number;
  key: string;
  name: string;
  summary: string;
}

export type NodeKind = "combat" | "elite" | "rest" | "treasure" | "boss" | "event" | "shop";
export interface MapNode {
  id: number;
  row: number;
  lane: number;
  kind: NodeKind;
  name: string;
  description: string;
  next: number[];
  available: boolean;
  visited: boolean;
  current: boolean;
  reward_revisit: boolean;
  unclaimed_reward: boolean;
  skipped: boolean;
}

export interface RestOption {
  id: number;
  kind: number;
  key: string;
  name: string;
  description: string;
  cell: number | null;
  origin: number | null;
  square: string;
  upgrades: string[];
  ward: boolean;
  can_upgrade: boolean;
  can_revive: boolean;
  dead: boolean;
  statuses: PieceStatus[];
}
export interface UpgradePath {
  key: string;
  from: number;
  from_key: string;
  from_name: string;
  to: number;
  to_key: string;
  to_name: string;
  effect: string;
  requirement: string;
  required_pieces: { kind: number; name: string; owned: boolean }[];
  unlocked: boolean;
}

export interface Promotion {
  kind: number;
  key: string;
  name: string;
  description: string;
}

export interface PieceCombatPreview {
  stats: NonNullable<Piece["stats"]>;
  move_mana_cost: number;
}

export interface StartingSlotView {
  cell: number;
  key: string;
  name: string;
  royal: boolean;
  removable: boolean;
}

export interface AscensionEntry {
  enemy_budget_bonus_percent: number;
  shop_markup_percent: number;
  revive_on_floor_change: boolean;
  level: number;
  battle_time_limit_ms: number | null;
}

export interface CraftView {
  key: string;
  count: number;
  required: number | null;
  cost: number | null;
  unlocked: boolean;
}

export interface ProfileSnapshot {
  max_ascension_unlocked: number;
  ascension_entries: AscensionEntry[];
  meta_currency: number;
  starting_position: StartingSlotView[];
  workshop: CraftView[];
  next_draw_price: number;
  draw_count: number;
  lobby_inventory: LobbyPieceView[];
  enhancement_cost: number;
}

export interface DrawResult {
  id: number;
  key: string;
  name: string;
}

export interface LobbyPieceView extends DrawResult {
  royal: boolean;
  bound: boolean;
  cell: number | null;
  random_abilities: RandomAbilityView[];
  refund: number;
  can_enhance: boolean;
  can_sacrifice: boolean;
  can_delete: boolean;
  upgrades: string[];
}

export interface ExpeditionSummary {
  outcome: "victory" | "defeat" | null;
  earns_meta_rewards: boolean;
}

export interface ExpeditionSettlementResult {
  reward: {
    reached_floor: number;
    floor_reward: number;
    elites_defeated: number;
    elite_bonus: number;
    bosses_defeated: number;
    boss_bonus: number;
    growth_bonus: number;
    completion_bonus: number;
    abandoned: boolean;
    abandon_penalty: number;
    total: number;
  };
  discoveries: {
    key: string;
    gained: number;
    count: number;
    required: number | null;
    newly_unlocked: boolean;
  }[];
  ascension_unlocked: number | null;
}
