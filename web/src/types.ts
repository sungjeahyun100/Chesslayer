export type Phase =
  "map" | "combat" | "reward" | "treasure" | "rest" | "event" | "shop" | "victory" | "defeat";
export type RunMode = "campaign" | "endless";
export type GameModeId = string;
export interface Progress {
  // Kept to read earlier browser saves; ordinary floor progression ignores both.
  highest_floor: number;
  unlocked_squads: string[];
  final_unlocked: boolean;
  final_defeated: boolean;
}
export interface Character {
  id: GameModeId;
  name: string;
  title: string;
  description: string;
  relic?: string | null;
  unlock_floor: number;
  supports_endless?: boolean;
  campaign_floors?: number;
  tactics?: string;
}
export interface PieceStatus {
  id: string;
  stacks: number;
  label: string;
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
  effect_id: string;
  icon: string;
  name: string;
  description: string;
  condition?: string;
}
export interface PiecePresentation {
  movement_archetype?: string;
  movement_note?: string;
  movement_only?: boolean;
  quick_movement?: string;
  quick_special?: string;
  quick_special_from_description?: boolean;
  passive_abilities?: PassivePresentation[];
}
export interface Piece {
  stats?: { health: number; max_health: number; attack: number; move_rights: number; disarmed: boolean; name: string | null };
  class?: "pawn" | "minor" | "major" | "other";
  score?: number;
  id: number;
  kind: number;
  layer?: number;
  name: string;
  key: string;
  image_key?: string;
  movement?: string | null;
  presentation?: PiecePresentation;
  active_ability_info?: ActiveAbilityInfo[];
  movement_override?: { kind: number; name: string; summary: string; quick: string };
  rolled_movement?: { kind: number; name: string; additional: number | null; additional_name: string | null };
  can_act?: boolean;
  description: string;
  owner: number;
  cell: number;
  square: string;
  royal: boolean;
  ward: boolean;
  self_defense: boolean;
  temporary_upgrade: boolean;
  limiter: { active: boolean; moves_left: number } | null;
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
export interface BossActionPlan {
  name: string;
  from: number;
  to: number;
  area: number[];
  targets: { cell: number; chance: number; name: string }[];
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
  plan: BossActionPlan | null;
  plans: BossActionPlan[];
}
export type EnemyIntent =
  | { type: "move" }
  | { type: "ability"; ability: Ability["id"]; name: string }
  | { type: "wait" };
export type ImpactResult = "none" | "hit" | "miss" | "ward" | "corpse";
export type ActionTarget = { cell: number; piece_id: number | null };
export type EffectHit = { cell: number; piece_id: number; hp_before: number; hp_after: number };
export type PieceRelocation = { piece_id: number; from: number; to: number };
export type CorpseChange = { piece_id: number; cell: number; change: "created" | "consumed" };
export type PieceRemoval = { piece_id: number; cell: number };
export type CombatEvent =
  | { kind: "action_resolved"; action_id: string; effect_id: string; actor_id: number;
      from: number; targets: ActionTarget[]; destination: number | null;
      result: ImpactResult; path: number[]; area: number[]; hits?: EffectHit[];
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
export interface CardDefinition {
  rarity?: Rarity;
  kind: string;
  name: string;
  cost: number;
  description: string;
  targeted: boolean;
  selection_mode: "none" | "single" | "multiple" | "upgrade";
  cost_per_target: boolean;
  exhaust: boolean;
  retain: boolean;
  innate: boolean;
  ethereal: boolean;
  requires_name?: boolean;
  expedition_only?: string;
}
export interface Card {
  id: number;
  definition: CardDefinition;
  targets: number[];
  upgrade_options: { id: number; target: number }[];
  disabled_reason: string | null;
}
export interface PileCard {
  id: number;
  definition: CardDefinition;
}
export type RelicId = string;
export interface Relic {
  id: RelicId;
  rarity?: Rarity;
  name: string;
  description: string;
  status: string | null;
}
export type Reward =
  | { type: "card"; definition: CardDefinition }
  | { type: "relic"; definition: Relic };

export type RewardOffer = {
  id: number;
  claimed: boolean;
  can_claim: boolean;
  reward: Reward | {
    type: "custom";
    definition: { kind: string; name: string; description: string; image?: string; data: unknown };
  };
};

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

export type HeroEventKind = "hero_rescue" | "hero_enhancement" | "hero_prayer" | "hero_shop"
  | "hero_sacrifice" | "hero_blacksmith" | "hero_ambush" | "hero_minefield";
export type EventKind = AvengerEventKind | HeroEventKind;
export type AvengerEventKind = "ambush" | "roulette" | "lucky_day" | "unlucky_day" | "hidden"
  | "supplies" | "disposal" | "random_burn" | "double_burn" | "restaurant";
export type HiddenSubtype = "hidden_warehouse" | "suspicious_contract" | "secret_weapon" | "twist_of_fate";
export type EventStage = "choosing" | "resolved" | "completed";
export type RouletteOutcome = "success" | "failure";
export type EventEntryDraw =
  | { kind: "cards"; candidates: CardDefinition[]; selected: CardDefinition[] }
  | { kind: "hidden_subtype"; candidates: HiddenSubtype[]; selected: HiddenSubtype }
  | { kind: "card_burn"; candidates: PileCard[]; selected: PileCard | null };
export interface EventPieceKind {
  kind: number;
  key: string;
  name: string;
}
export interface EventPiece extends EventPieceKind {
  id: number;
  cell: number | null;
}
export interface EventBattleView {
  id: string;
  index: number;
  name: string;
  description: string;
  floor: number;
  tier: "normal" | "elite" | "boss";
  victory_gold: number;
  card_min_rarity: Rarity;
  max_card_offers: number;
}
export interface EventBurnProgress {
  selected: PileCard[];
  remaining: number;
}
export type EventOffer = { conditional: boolean } & (
  | { kind: "battle" }
  | { kind: "gold"; delta: number }
  | { kind: "card_gain"; cards: CardDefinition[] }
  | { kind: "card_burn"; cards: PileCard[] }
  | { kind: "relic_gain"; relics: Relic[] }
  | { kind: "piece_loss"; pieces: EventPiece[] }
  | { kind: "hunger_clear"; pieces: EventPiece[] }
  | { kind: "piece_upgrade"; pieces: { piece: EventPiece; upgrades: EventPieceKind[] }[] }
  | { kind: "piece_status"; status: "death_threshold"; pieces: EventPiece[]; stacks: number }
  | { kind: "next_battle_penalty"; mana_delta: number; hand_delta: number }
);
export type EventEffect =
  | { kind: "battle_started"; encounter_id: string }
  | { kind: "gold"; before: number; after: number; requested_delta: number }
  | { kind: "card_gain"; card: PileCard }
  | { kind: "card_burn"; card: PileCard }
  | { kind: "relic_gain"; relic: Relic }
  | { kind: "piece_loss"; before: EventPiece; after: EventPiece }
  | { kind: "piece_upgrade"; before: EventPiece; after: EventPiece }
  | { kind: "piece_status"; status: "death_threshold" | "hunger"; piece: EventPiece; before: number; after: number }
  | { kind: "next_battle_penalty"; before: boolean; after: boolean; mana_delta: number; hand_delta: number };
export interface EventChoiceView {
  id: string;
  label: string;
  disabled: boolean;
  card: CardDefinition | null;
  card_id: number | null;
  offers: EventOffer[];
}
export interface EventResult {
  choice_id: string | null;
  message: string;
  roulette: RouletteOutcome | null;
  offers: EventOffer[];
  effects: EventEffect[];
}
export type HeroEventView = { category: "positive" | "neutral" | "negative"; revision: number } & (
  | { service: "recruit"; offers: EventPieceKind[]; placements: { cell: number; replace_id: number | null }[]; recruited_id: number | null }
  | { service: "enhance"; stones_gained: number; targets: number[] }
  | { service: "revive"; remaining: number; cost: number; targets: number[]; revived: number[] }
  | { service: "shop" }
  | { service: "sacrifice"; stones_per_piece: number; targets: number[]; sacrificed: EventPiece[]; count: number; stones_gained: number }
  | { service: "duel"; participant: EventPiece; start_cell: number; enemy: EventPiece; won: boolean | null }
  | { service: "minefield"; target: EventPiece }
);
export type HeroGrowthAction =
  | { type: "evolve"; piece_id: number; target: number; stone: "imperfect" | "perfect"; count: number }
  | { type: "use_item"; id: string; target: ItemTarget };
export type HeroEventAction = HeroGrowthAction
  | { type: "recruit"; offer_index: number; cell: number; replace_id: number | null }
  | { type: "revive"; piece_id: number }
  | { type: "sacrifice"; piece_ids: number[] };
export type HeroEventCommand = ModeCommand<{
  type: "event"; instance_id: number; revision: number; action: HeroEventAction;
}>;

export type EventView = (
  | { kind: AvengerEventKind; hero?: never }
  | { kind: HeroEventKind; hero: HeroEventView }
) & {
  instance_id: number;
  subtype: HiddenSubtype | null;
  stage: EventStage;
  title: string;
  description: string;
  grade: "common" | "danger" | "rare";
  choices: EventChoiceView[];
  entry_draw: EventEntryDraw | null;
  burn: EventBurnProgress | null;
  battle: EventBattleView | null;
  result: EventResult | null;
}

export interface Snapshot {
  game_mode: GameModeId;
  capabilities: {
    has_cards: boolean;
    can_end_turn: boolean;
    uses_mana_movement: boolean;
    uses_move_rights: boolean;
    has_inventory: boolean;
  };
  mode_state?: { cards?: CardModeState; custom?: unknown };
  relic_exchange_available?: boolean;
  bosses_defeated?: number;
  endless_scaling?: { stage: number; extra_pieces: number; health: number; attack: number; modifiers: string[]; special: string } | null;
  event: EventView | null;
  boss: BossState | null;
  enemy_intents: EnemyIntent[];
  combat_events: CombatEvent[];
  subspace?: { actor_id: number; remaining: number; cells: { cell: number; file: number; rank: number }[] };
  time_stop?: { actor_id: number; remaining: number };
  concealed_enemies?: { id: number; kind: number; key: string; image_key?: string; name: string; description: string;
    royal: boolean; effect_id: "conceal_position" }[];
  phase: Phase;
  map: {
    rows: number;
    lanes: number;
    current: number | null;
    path: number[];
    nodes: MapNode[];
  };
  node_kind: NodeKind | null;
  node_reward: Relic | null;
  encounter: string;
  character: string;
  turn: number;
  round: number;
  actions_left: number;
  mana: number;
  mana_rule: string;
  resources: { mana: ManaResource | null };
  initiative_turns_left: number;
  enemy_initiative_turns_left: number;
  pieces: Piece[];
  moves: { from: number; to: number; promotion: Promotion | null; mana_cost: number | null }[];
  hand: Card[];
  draw_count: number;
  discard_count: number;
  exhausted_count: number;
  draw_pile: PileCard[];
  discard_pile: PileCard[];
  exhausted_pile: PileCard[];
  deck_count: number;
  deck: PileCard[];
  next_battle_pieces: Piece[];
  relics: Relic[];
  log: string[];
  reward_choice: number | null;
  upgrade_claimed: boolean;
  rewards: Reward[];
  reward_offers: RewardOffer[];
  can_continue_reward: boolean;
  reward_continuation: "map" | "next_floor" | "finale" | "victory" | null;
  can_claim_upgrade: boolean;
  reward_upgrades_claimed: number;
  inventory: InventoryItem[];
  rest_options: RestOption[];
  upgrade_paths: UpgradePath[];
  royal_name: string;
  royal_names: string[];
  seed: number;
  floor: number;
  mode: RunMode;
  cleared_stages: number;
  squad_id: string;
  progress: Progress;
  final_battle: boolean;
  gold: number;
  burn_cost: number;
  shop_offers: CardDefinition[];
  shop_bought: number[];
  shop_products?: ShopOffer[];
  shop_roster?: { has_free_slot: boolean; incineration: ShopIncineration[] };
  shop_reroll_cost?: number;
  reinforcement_options: RestOption[];
  hunger_protection_options: RestOption[];
  ppongtta_options: RestOption[];
  ammo: number | null;
  ammo_capacity: number | null;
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
    | { type: "card"; kind: CardDefinition["kind"] }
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
export type CardModeState = Pick<Snapshot,
  | "mana" | "mana_rule" | "hand" | "draw_count" | "discard_count" | "exhausted_count"
  | "draw_pile" | "discard_pile" | "exhausted_pile" | "deck_count" | "deck"
  | "burn_cost" | "shop_offers" | "shop_bought"
>;

export type AvengerCommand =
  | { type: "play_named_card"; id: number; target: number; name: string }
  | { type: "play_card"; id: number; target?: number }
  | { type: "play_card_selection"; id: number; targets?: number[]; upgrades?: { id: number; target: number }[] };

export type ModeCommand<Payload = unknown> = { type: "mode"; game_mode: GameModeId; command: Payload };

export type Command =
  | ModeCommand
  | AvengerCommand
  | { type: "rest_burn"; id: number }
  | { type: "rest_replace_relic"; relic: string }
  | { type: "select_node"; id: number }
  | { type: "move"; from: number; to: number; promotion?: number }
  | { type: "end_turn" | "enemy_step" | "claim_treasure" | "skip_treasure" | "rest_skip" }
  | { type: "enemy_step_selected"; from: number | null; index: number | null }
  | { type: "enemy_piece_step_selected"; piece_id: number; index: number }
  | { type: "enemy_ability_selected"; from: number; ability: Ability["id"]; targets: number[]; copied_kind?: number | null }
  | { type: "choose_reward"; index: number }
  | { type: "claim_reward"; index: number }
  | { type: "claim_reward_offer"; id: number }
  | { type: "use_item"; id: string; target: ItemTarget }
  | { type: "continue_reward" | "advance_floor" }
  | { type: "claim_upgrade"; id: number; target: number }
  | { type: "rest_upgrade"; id: number; target: number }
  | { type: "developer_set_upgrade"; id: number; target: number }
  | { type: "rest_revive" | "rest_confess" | "rest_supply" | "reinforce"; id: number }
  | { type: "event_choice"; instance_id: number; choice: string }
  | { type: "shop_buy"; index: number }
  | { type: "shop_burn"; id: number }
  | { type: "shop_incinerate"; id: number }
  | { type: "shop_reroll" }
  | { type: "shop_leave" }
  | { type: "use_ability"; from: number; ability: Ability["id"]; targets: number[] }
  | { type: "special_action"; from: number; to: number }
  | { type: "king_reposition"; from: number; targets: number[] }
  | { type: "protect_hunger"; id: number }
  | { type: "choose_ppongtta_piece"; id: number }
  | { type: "resolve_effect"; target: number };

export type EnemyCommand = Extract<Command, { type: "enemy_step_selected" | "enemy_piece_step_selected" | "enemy_ability_selected" }>;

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
  can_confess?: boolean;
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
