//! Permanent piece upgrade paths and lineage queries.
use crate::{content::pieces::*, PieceType, PlayerPiece};
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpgradeEdge {
    pub from: PieceType,
    pub to: PieceType,
    pub key: &'static str,
    pub effect: &'static str,
    pub requirement: &'static str,
    pub required_owned: &'static [PieceType],
}

/// The expedition's permanent upgrade graph and any combat-only edges.
#[derive(Clone, Copy)]
pub struct UpgradeTree {
    permanent: &'static [UpgradeEdge],
    combat_only: &'static [UpgradeEdge],
}

impl UpgradeTree {
    pub const EMPTY: Self = Self::new(&[], &[]);

    pub(crate) const fn new(
        permanent: &'static [UpgradeEdge],
        combat_only: &'static [UpgradeEdge],
    ) -> Self {
        Self {
            permanent,
            combat_only,
        }
    }

    pub fn edges(self) -> impl Iterator<Item = &'static UpgradeEdge> {
        self.permanent.iter().chain(self.combat_only)
    }

    pub fn edges_from(self, from: PieceType) -> impl Iterator<Item = &'static UpgradeEdge> {
        self.edges().filter(move |edge| edge.from == from)
    }

    pub fn permanent_from(self, from: PieceType) -> impl Iterator<Item = &'static UpgradeEdge> {
        self.permanent.iter().filter(move |edge| edge.from == from)
    }

    pub fn has_permanent_path(self, kind: PieceType) -> bool {
        self.permanent
            .iter()
            .any(|edge| edge.from == kind || edge.to == kind)
    }

    /// Roster paths may contain the edge key or the destination's catalog key.
    pub(crate) fn recorded_edge(
        self,
        catalog: &PieceCatalog,
        to: PieceType,
        key: &str,
    ) -> Option<&'static UpgradeEdge> {
        let destination_key = catalog.definition(to).map(|piece| piece.key);
        self.edges()
            .find(|edge| edge.to == to && (edge.key == key || destination_key == Some(key)))
    }

    /// Follow the recorded branches from newest to oldest, stopping at an unknown edge.
    pub fn upgrade_lineage(
        self,
        catalog: &PieceCatalog,
        kind: PieceType,
        keys: &[String],
    ) -> Vec<PieceType> {
        let mut lineage = vec![kind];
        let mut current = kind;
        for key in keys.iter().rev() {
            let Some(edge) = self.recorded_edge(catalog, current, key) else {
                break;
            };
            current = edge.from;
            lineage.push(current);
        }
        lineage
    }

    pub fn previous_upgrade(self, kind: PieceType) -> Option<PieceType> {
        self.edges()
            .find(|edge| edge.to == kind && edge.from != kind)
            .map(|edge| edge.from)
    }

    pub(crate) fn previous_permanent_upgrade(self, kind: PieceType) -> Option<PieceType> {
        self.permanent
            .iter()
            .find(|edge| edge.to == kind && edge.from != kind)
            .map(|edge| edge.from)
    }

    pub fn owned_matches_kind(
        self,
        catalog: &PieceCatalog,
        piece: &PlayerPiece,
        kind: PieceType,
    ) -> bool {
        self.upgrade_lineage(catalog, piece.kind, &piece.upgrades)
            .contains(&kind)
    }

    pub(crate) fn has_requirements(
        self,
        catalog: &PieceCatalog,
        roster: &[PlayerPiece],
        edge: &UpgradeEdge,
    ) -> bool {
        edge.required_owned.iter().all(|&kind| {
            roster
                .iter()
                .any(|piece| self.owned_matches_kind(catalog, piece, kind))
        })
    }
}

pub const TECH_TREE: &[UpgradeEdge] = &[
    UpgradeEdge { from: PAWN, to: LOBSTER, key: "lobster", effect: lobster::DEFINITION.description, requirement: "살아 있는 폰", required_owned: &[] },
    UpgradeEdge { from: PAWN, to: VANGUARD_OFFICER, key: "vanguard_officer", effect: vanguard_officer::DEFINITION.description, requirement: "살아 있는 폰", required_owned: &[] },
    UpgradeEdge { from: VANGUARD_OFFICER, to: MOUNTED_OFFICER, key: "mounted_officer", effect: mounted_officer::DEFINITION.description, requirement: "살아 있는 선봉 부대장", required_owned: &[] },
    UpgradeEdge { from: LOBSTER, to: TEMPEST_PAWN, key: "tempest", effect: "앞·좌우 빈칸 이동, 앞 대각선 및 전방 두 칸 포획. 초기 두 칸 전진은 없어집니다. 최종 랭크에서 템페스트 4종으로 승격합니다.", requirement: "살아 있는 랍스타", required_owned: &[] },
    UpgradeEdge { from: PAWN, to: BOUNCING_PAWN, key: "bouncing", effect: "일반 폰 행마와 이동 이력을 유지하며 아군 바운싱 기물의 반사벽이 됩니다. 적군 바운싱 기물은 포획할 수 있습니다. 최종 랭크에서 바운싱 3종으로 승격합니다.", requirement: "살아 있는 일반 폰", required_owned: &[] },
    UpgradeEdge { from: PAWN, to: AXE_INFANTRY, key: "axe_infantry", effect: axe_infantry::DEFINITION.description, requirement: "살아 있는 폰", required_owned: &[] },
    UpgradeEdge { from: PAWN, to: PROCESSION_FOLLOWER, key: "procession_follower", effect: procession_follower::DEFINITION.description, requirement: "살아 있는 폰", required_owned: &[] },
    UpgradeEdge { from: KNIGHT, to: TEMPEST_KNIGHT, key: "tempest", effect: tempest_knight::DEFINITION.description, requirement: "살아 있는 일반 나이트", required_owned: &[] },
    UpgradeEdge { from: KNIGHT, to: KNIGHTRIDER, key: "knightrider", effect: knightrider::DEFINITION.description, requirement: "살아 있는 일반 나이트", required_owned: &[] },
    UpgradeEdge { from: KNIGHT, to: DRONE, key: "drone", effect: drone::DEFINITION.description, requirement: "살아 있는 나이트", required_owned: &[] },
    UpgradeEdge { from: KNIGHT, to: FRENZIED_DANCER, key: "frenzied_dancer", effect: frenzied_dancer::DEFINITION.description, requirement: "살아 있는 나이트", required_owned: &[] },
    UpgradeEdge { from: KNIGHT, to: SCOUT, key: "scout", effect: scout::DEFINITION.description, requirement: "살아 있는 나이트", required_owned: &[] },
    UpgradeEdge { from: SCOUT, to: PHANTOM_SCOUT, key: "phantom_scout", effect: phantom_scout::DEFINITION.description, requirement: "살아 있는 정찰병", required_owned: &[] },
    UpgradeEdge { from: PHANTOM_SCOUT, to: VANGUARD_COMMANDER, key: "vanguard_commander", effect: vanguard_commander::DEFINITION.description, requirement: "살아 있는 유령 정찰병", required_owned: &[] },
    UpgradeEdge { from: VANGUARD_COMMANDER, to: MOUNTED_COMMANDER, key: "mounted_commander", effect: mounted_commander::DEFINITION.description, requirement: "살아 있는 선봉대장", required_owned: &[] },
    UpgradeEdge { from: MOUNTED_COMMANDER, to: COMMANDO, key: "commando", effect: commando::DEFINITION.description, requirement: "살아 있는 말을 탄 선봉대장", required_owned: &[] },
    UpgradeEdge { from: BISHOP, to: TEMPEST_BISHOP, key: "tempest", effect: tempest_bishop::DEFINITION.description, requirement: "살아 있는 일반 비숍", required_owned: &[] },
    UpgradeEdge { from: BISHOP, to: BOUNCING_BISHOP, key: "bouncing", effect: bouncing_bishop::DEFINITION.description, requirement: "살아 있는 일반 비숍", required_owned: &[] },
    UpgradeEdge { from: BISHOP, to: STEALTH_BISHOP, key: "stealth_bishop", effect: monopiece::STEALTH_BISHOP_DEFINITION.description, requirement: "살아 있는 비숍", required_owned: &[] },
    UpgradeEdge { from: STEALTH_BISHOP, to: RIFLEMAN, key: "rifleman", effect: rifleman::DEFINITION.description, requirement: "살아 있는 은신비숍", required_owned: &[] },
    UpgradeEdge { from: BISHOP, to: INTOXICATED_PRIEST, key: "intoxicated_priest", effect: intoxicated_priest::DEFINITION.description, requirement: "살아 있는 비숍", required_owned: &[] },
    UpgradeEdge { from: ROOK, to: TEMPEST_ROOK, key: "tempest", effect: tempest_rook::DEFINITION.description, requirement: "살아 있는 일반 룩", required_owned: &[] },
    UpgradeEdge { from: ROOK, to: SLIME, key: "slime", effect: mono_normals::SLIME_DEFINITION.description, requirement: "살아 있는 룩", required_owned: &[] },
    UpgradeEdge { from: SLIME, to: BOUNCING_ROOK, key: "bouncing", effect: bouncing_rook::DEFINITION.description, requirement: "살아 있는 슬라임", required_owned: &[] },
    UpgradeEdge { from: ROOK, to: TANK, key: "tank", effect: tank::DEFINITION.description, requirement: "살아 있는 룩", required_owned: &[] },
    UpgradeEdge { from: ROOK, to: BUTCHER_CART, key: "butcher_cart", effect: butcher_cart::DEFINITION.description, requirement: "살아 있는 룩", required_owned: &[] },
    UpgradeEdge { from: QUEEN, to: AMAZON, key: "amazon", effect: amazon::DEFINITION.description, requirement: "살아 있는 퀸", required_owned: &[] },
    UpgradeEdge { from: AMAZON, to: TEMPEST_QUEEN, key: "tempest", effect: tempest_queen::DEFINITION.description, requirement: "살아 있는 아마존", required_owned: &[] },
    UpgradeEdge { from: AMAZON, to: BOUNCING_QUEEN, key: "bouncing", effect: bouncing_queen::DEFINITION.description, requirement: "살아 있는 아마존", required_owned: &[] },
    UpgradeEdge { from: BOUNCING_QUEEN, to: CULT_LEADER, key: "cult_leader", effect: cult_leader::DEFINITION.description, requirement: "살아 있는 바운싱 퀸", required_owned: &[] },
    UpgradeEdge { from: QUEEN, to: MASKED_LADY, key: "masked_lady", effect: masked_lady::DEFINITION.description, requirement: "살아 있는 퀸", required_owned: &[] },
    UpgradeEdge { from: QUEEN, to: SPECIAL_COMMANDER, key: "special_commander", effect: special_commander::DEFINITION.description, requirement: "살아 있는 퀸", required_owned: &[] },
    UpgradeEdge { from: KING, to: RACING_KING, key: "racing_king", effect: racing_king::DEFINITION.description, requirement: "살아 있는 킹", required_owned: &[] },
    UpgradeEdge { from: KING, to: ROYAL_KNIGHT, key: "royal_knight", effect: royal_knight::DEFINITION.description, requirement: "살아 있는 킹", required_owned: &[] },
    UpgradeEdge { from: KING, to: SMILING_KING, key: "smiling_king", effect: smiling_king::DEFINITION.description, requirement: "살아 있는 킹", required_owned: &[] },
    UpgradeEdge { from: KING, to: EMPEROR, key: "emperor", effect: emperor::DEFINITION.description, requirement: "살아 있는 킹", required_owned: &[] },
    UpgradeEdge { from: RACING_KING, to: GAMBLER, key: "gambler", effect: gambler::DEFINITION.description, requirement: "살아 있는 레이싱 킹", required_owned: &[] },
    UpgradeEdge { from: RACING_KING, to: HILL_KING, key: "hill_king", effect: hill_king::DEFINITION.description, requirement: "살아 있는 레이싱 킹", required_owned: &[] },
    UpgradeEdge { from: GAMBLER, to: JOCKEY, key: "jockey", effect: jockey::DEFINITION.description, requirement: "살아 있는 도박꾼", required_owned: &[] },
    UpgradeEdge { from: ROYAL_KNIGHT, to: TEMPEST_KING, key: "tempest_king", effect: tempest_king::DEFINITION.description, requirement: "살아 있는 로열나이트", required_owned: &[] },
    UpgradeEdge { from: ROYAL_KNIGHT, to: DOUBLE_KING, key: "double_king", effect: double_king::DEFINITION.description, requirement: "살아 있는 로열나이트", required_owned: &[] },
    UpgradeEdge { from: DOUBLE_KING, to: TRIPLE_KING, key: "triple_king", effect: triple_king::DEFINITION.description, requirement: "살아 있는 더블 킹", required_owned: &[] },
    UpgradeEdge { from: TEMPEST_PAWN, to: TYPHOON_PAWN, key: "typhoon_pawn", effect: typhoon_pawn::DEFINITION.description, requirement: "살아 있는 템페스트 폰", required_owned: &[] },
    UpgradeEdge { from: TEMPEST_ROOK, to: BOUNCING_TEMPEST_ROOK, key: "bouncing_tempest_rook", effect: bouncing_tempest_rook::DEFINITION.description, requirement: "템페스트 룩과 바운싱 룩을 영구 로스터에 동시 보유 · 살아 있는 템페스트 룩", required_owned: &[TEMPEST_ROOK, BOUNCING_ROOK] },
    UpgradeEdge { from: TEMPEST_ROOK, to: TYPHOON_ROOK, key: "typhoon_rook", effect: typhoon_rook::DEFINITION.description, requirement: "살아 있는 템페스트 룩", required_owned: &[] },
    UpgradeEdge { from: TEMPEST_BISHOP, to: BOUNCING_TEMPEST_BISHOP, key: "bouncing_tempest_bishop", effect: bouncing_tempest_bishop::DEFINITION.description, requirement: "템페스트 비숍과 바운싱 비숍을 영구 로스터에 동시 보유 · 살아 있는 템페스트 비숍", required_owned: &[TEMPEST_BISHOP, BOUNCING_BISHOP] },
    UpgradeEdge { from: TEMPEST_BISHOP, to: TYPHOON_BISHOP, key: "typhoon_bishop", effect: typhoon_bishop::DEFINITION.description, requirement: "살아 있는 템페스트 비숍", required_owned: &[] },
    UpgradeEdge { from: TYPHOON_KNIGHT, to: THE_HAND, key: "the_hand", effect: monopiece::THE_HAND_DEFINITION.description, requirement: "살아 있는 태풍 나이트", required_owned: &[] },
    UpgradeEdge { from: TEMPEST_KNIGHT, to: TYPHOON_KNIGHT, key: "typhoon_knight", effect: typhoon_knight::DEFINITION.description, requirement: "살아 있는 템페스트 나이트", required_owned: &[] },
    UpgradeEdge { from: TEMPEST_QUEEN, to: BOUNCING_TEMPEST_QUEEN, key: "bouncing_tempest_queen", effect: bouncing_tempest_queen::DEFINITION.description, requirement: "템페스트 퀸과 바운싱 퀸을 영구 로스터에 동시 보유 · 살아 있는 템페스트 퀸", required_owned: &[TEMPEST_QUEEN, BOUNCING_QUEEN] },
    UpgradeEdge { from: TEMPEST_QUEEN, to: TYPHOON_QUEEN, key: "typhoon_queen", effect: typhoon_queen::DEFINITION.description, requirement: "살아 있는 템페스트 퀸", required_owned: &[] },
    UpgradeEdge { from: BOUNCING_PAWN, to: ELASTIC_BODY, key: "elastic_body", effect: elastic_body::DEFINITION.description, requirement: "살아 있는 바운싱 폰", required_owned: &[] },
    UpgradeEdge { from: BOUNCING_ROOK, to: HOOK, key: "hook", effect: hook::DEFINITION.description, requirement: "살아 있는 바운싱 룩", required_owned: &[] },
    UpgradeEdge { from: BOUNCING_BISHOP, to: TENGU, key: "tengu", effect: tengu::DEFINITION.description, requirement: "살아 있는 바운싱 비숍", required_owned: &[] },
    UpgradeEdge { from: BOUNCING_BISHOP, to: TELEPORTER, key: "teleporter", effect: monopiece::TELEPORTER_DEFINITION.description, requirement: "살아 있는 바운싱 비숍", required_owned: &[] },
    UpgradeEdge { from: BOUNCING_BISHOP, to: CARDINAL, key: "cardinal", effect: cardinal::DEFINITION.description, requirement: "살아 있는 바운싱 비숍", required_owned: &[] },
    UpgradeEdge { from: BOUNCING_TEMPEST_QUEEN, to: MOVEMENT_GOD, key: "movement_god", effect: movement_god::DEFINITION.description, requirement: "구행과 텐쿠를 영구 로스터에 동시 보유 · 살아 있는 바운싱 템페스트 퀸", required_owned: &[HOOK, TENGU] },
    UpgradeEdge { from: KNIGHTRIDER, to: UNICORN, key: "unicorn", effect: unicorn::DEFINITION.description, requirement: "살아 있는 나이트라이더", required_owned: &[] },
    UpgradeEdge { from: UNICORN, to: DIMENSIONAL_GUERRILLA, key: "dimensional_guerrilla", effect: monopiece::DIMENSIONAL_GUERRILLA_DEFINITION.description, requirement: "살아 있는 유니콘", required_owned: &[] },
    UpgradeEdge { from: KNIGHTRIDER, to: BOUNCING_KNIGHTRIDER, key: "bouncing_knightrider", effect: bouncing_knightrider::DEFINITION.description, requirement: "살아 있는 나이트라이더", required_owned: &[] },
    UpgradeEdge { from: TEMPEST_KING, to: TYPHOON_KING, key: "typhoon_king", effect: typhoon_king::DEFINITION.description, requirement: "살아 있는 템페스트 킹", required_owned: &[] },
    UpgradeEdge { from: AXE_INFANTRY, to: SPEAR_INFANTRY, key: "spear_infantry", effect: "장창으로 무장된 보병(으)로 영구 강화합니다.", requirement: "살아 있는 기물", required_owned: &[] },
    UpgradeEdge { from: SPEAR_INFANTRY, to: SWORD_INFANTRY, key: "sword_infantry", effect: "검으로 무장한 보병(으)로 영구 강화합니다.", requirement: "살아 있는 기물", required_owned: &[] },
    UpgradeEdge { from: SWORD_INFANTRY, to: HALBERD_INFANTRY, key: "halberd_infantry", effect: "장창과 도끼로 무장된 보병(으)로 영구 강화합니다.", requirement: "살아 있는 기물", required_owned: &[] },
    UpgradeEdge { from: HALBERD_INFANTRY, to: PISTOL_INFANTRY, key: "pistol_infantry", effect: "권총과 냉병기로 무장된 보병(으)로 영구 강화합니다.", requirement: "살아 있는 기물", required_owned: &[] },
    UpgradeEdge { from: PISTOL_INFANTRY, to: MORTAR, key: "mortar", effect: mortar::DEFINITION.description, requirement: "살아 있는 권총과 냉병기로 무장된 보병", required_owned: &[] },
    UpgradeEdge { from: SMILING_KING, to: TOAST_LORD, key: "toast_lord", effect: "축배의 군주(으)로 영구 강화합니다.", requirement: "살아 있는 기물", required_owned: &[] },
    UpgradeEdge { from: TOAST_LORD, to: ECSTATIC_LORD, key: "ecstatic_lord", effect: "환희의 군주(으)로 영구 강화합니다.", requirement: "살아 있는 기물", required_owned: &[] },
    UpgradeEdge { from: ECSTATIC_LORD, to: ETERNAL_GUEST, key: "eternal_guest", effect: eternal_guest::DEFINITION.description, requirement: "살아 있는 환희의 군주", required_owned: &[] },
    UpgradeEdge { from: MASKED_LADY, to: RED_LADY, key: "red_lady", effect: "붉은 귀부인(으)로 영구 강화합니다.", requirement: "살아 있는 기물", required_owned: &[] },
    UpgradeEdge { from: RED_LADY, to: VAMPIRE, key: "vampire", effect: monopiece::VAMPIRE_DEFINITION.description, requirement: "살아 있는 붉은 귀부인", required_owned: &[] },
    UpgradeEdge { from: RED_LADY, to: PREGNANT_GHOST, key: "pregnant_ghost", effect: monopiece::PREGNANT_GHOST_DEFINITION.description, requirement: "살아 있는 붉은 귀부인", required_owned: &[] },
    UpgradeEdge { from: RED_LADY, to: BANQUET_LADY, key: "banquet_lady", effect: "만찬의 귀부인(으)로 영구 강화합니다.", requirement: "살아 있는 기물", required_owned: &[] },
    UpgradeEdge { from: RED_LADY, to: INVITING_LADY, key: "inviting_lady", effect: "초대의 귀부인(으)로 영구 강화합니다.", requirement: "살아 있는 기물", required_owned: &[] },
    UpgradeEdge { from: BANQUET_LADY, to: KILLER_QUEEN, key: "killer_queen", effect: killer_queen::DEFINITION.description, requirement: "살아 있는 만찬의 귀부인", required_owned: &[] },
    UpgradeEdge { from: INVITING_LADY, to: THE_WORLD, key: "the_world", effect: monopiece::THE_WORLD_DEFINITION.description, requirement: "살아 있는 초대의 귀부인", required_owned: &[] },
    UpgradeEdge { from: BUTCHER_CART, to: FUNERAL_CART, key: "funeral_cart", effect: "운구 수레(으)로 영구 강화합니다.", requirement: "살아 있는 기물", required_owned: &[] },
    UpgradeEdge { from: FUNERAL_CART, to: SLAUGHTER_CART, key: "slaughter_cart", effect: "살육의 수레(으)로 영구 강화합니다.", requirement: "살아 있는 기물", required_owned: &[] },
    UpgradeEdge { from: SLAUGHTER_CART, to: MONSTER, key: "monster", effect: mono_normals::MONSTER_DEFINITION.description, requirement: "살아 있는 살육의 수레", required_owned: &[] },
    UpgradeEdge { from: FUNERAL_CART, to: FEAST_CART, key: "feast_cart", effect: "연회의 수레(으)로 영구 강화합니다.", requirement: "살아 있는 기물", required_owned: &[] },
    UpgradeEdge { from: INTOXICATED_PRIEST, to: FEAST_PRIEST, key: "feast_priest", effect: "향연의 사제(으)로 영구 강화합니다.", requirement: "살아 있는 기물", required_owned: &[] },
    UpgradeEdge { from: FEAST_PRIEST, to: LOCUST_HIGH_PRIEST, key: "locust_high_priest", effect: "황충의 대사제(으)로 영구 강화합니다.", requirement: "살아 있는 기물", required_owned: &[] },
    UpgradeEdge { from: FEAST_PRIEST, to: HUNGER_PRIEST, key: "hunger_priest", effect: "허기의 사제(으)로 영구 강화합니다.", requirement: "살아 있는 기물", required_owned: &[] },
    UpgradeEdge { from: FRENZIED_DANCER, to: MASKED_DANCER, key: "masked_dancer", effect: "가면의 무희(으)로 영구 강화합니다.", requirement: "살아 있는 기물", required_owned: &[] },
    UpgradeEdge { from: MASKED_DANCER, to: ECSTATIC_DANCER, key: "ecstatic_dancer", effect: "환희의 무희(으)로 영구 강화합니다.", requirement: "살아 있는 기물", required_owned: &[] },
    UpgradeEdge { from: MASKED_DANCER, to: TEMPTING_DANCER, key: "tempting_dancer", effect: "유혹의 무희(으)로 영구 강화합니다.", requirement: "살아 있는 기물", required_owned: &[] },
    UpgradeEdge { from: PROCESSION_FOLLOWER, to: HUNGRY_FOLLOWER, key: "hungry_follower", effect: "굶주린 신도(으)로 영구 강화합니다.", requirement: "살아 있는 기물", required_owned: &[] },
    UpgradeEdge { from: HUNGRY_FOLLOWER, to: GLUTTON_FOLLOWER, key: "glutton_follower", effect: "탐식의 신도(으)로 영구 강화합니다.", requirement: "살아 있는 기물", required_owned: &[] },
    UpgradeEdge { from: HUNGRY_FOLLOWER, to: INVITING_FOLLOWER, key: "inviting_follower", effect: "초대의 신도(으)로 영구 강화합니다.", requirement: "살아 있는 기물", required_owned: &[] },
    UpgradeEdge { from: RIFLEMAN, to: SNIPER, key: "sniper", effect: sniper::DEFINITION.description, requirement: "살아 있는 소총수", required_owned: &[] },
    UpgradeEdge { from: DRONE, to: C4_DRONE, key: "c4_drone", effect: drone::C4_DEFINITION.description, requirement: "살아 있는 수류탄 드론", required_owned: &[] },
    UpgradeEdge { from: DRONE, to: MACHINE_GUN_DRONE, key: "machine_gun_drone", effect: drone::MACHINE_GUN_DEFINITION.description, requirement: "살아 있는 수류탄 드론", required_owned: &[] },
    UpgradeEdge { from: C4_DRONE, to: TACTICAL_NUKE_DRONE, key: "tactical_nuke_drone", effect: drone::TACTICAL_NUKE_DEFINITION.description, requirement: "살아 있는 C4 드론", required_owned: &[] },
    UpgradeEdge { from: MACHINE_GUN_DRONE, to: GRENADE_LAUNCHER_DRONE, key: "grenade_launcher_drone", effect: drone::GRENADE_LAUNCHER_DEFINITION.description, requirement: "살아 있는 기관총 드론", required_owned: &[] },
    UpgradeEdge { from: TANK, to: HE_TANK, key: "he_tank", effect: tank::HE_DEFINITION.description, requirement: "살아 있는 전차", required_owned: &[] },
    UpgradeEdge { from: TANK, to: AP_TANK, key: "ap_tank", effect: tank::AP_DEFINITION.description, requirement: "살아 있는 전차", required_owned: &[] },
    UpgradeEdge { from: HE_TANK, to: DOUBLE_BARREL, key: "double_barrel", effect: tank::DOUBLE_BARREL_DEFINITION.description, requirement: "살아 있는 고폭탄 전차", required_owned: &[] },
    UpgradeEdge { from: AP_TANK, to: FRAGMENT_TANK, key: "fragment_tank", effect: tank::FRAGMENT_DEFINITION.description, requirement: "살아 있는 철갑탄 전차", required_owned: &[] },
    UpgradeEdge { from: COMMANDO, to: GUARDSMAN, key: "guardsman", effect: mono_normals::GUARDSMAN_DEFINITION.description, requirement: "살아 있는 돌격 특전대원", required_owned: &[] },
    UpgradeEdge { from: COMMANDO, to: ELITE_COMMANDO, key: "elite_commando", effect: "정예 특전대원(으)로 영구 강화합니다.", requirement: "살아 있는 기물", required_owned: &[] },
    UpgradeEdge { from: SNIPER, to: MARKSMAN, key: "marksman", effect: "명사수(으)로 영구 강화합니다.", requirement: "살아 있는 기물", required_owned: &[] },
    UpgradeEdge { from: SPECIAL_COMMANDER, to: SHADOW_COMMANDER, key: "shadow_commander", effect: "그림자 지휘관(으)로 영구 강화합니다.", requirement: "살아 있는 기물", required_owned: &[] },
];

static TREE: LazyLock<UpgradeTree> = LazyLock::new(|| UpgradeTree::new(TECH_TREE, &[]));

pub fn upgrade_tree() -> UpgradeTree {
    *TREE
}
