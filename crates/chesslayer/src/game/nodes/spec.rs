use super::*;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BattleSpec {
    #[serde(default)]
    pub encounter: Option<usize>,
    #[serde(default)]
    pub rewards: Option<Vec<DebugReward>>,
    /// Evaluates mode opening policies as if this node were on the specified floor.
    pub rules_floor: Option<u8>,
    /// Overrides the mode's Arbiter setting for this node.
    #[serde(default)]
    pub arbiter: Option<bool>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum DebugReward {
    Card { kind: CardKind },
    Relic { relic: Relic },
    Item { id: String, quantity: u32 },
}

impl DebugReward {
    pub(in crate::game) fn resolve(&self, game: &Game) -> Result<Reward, String> {
        Ok(match self {
            Self::Card { kind } => {
                Game::validate_config(game.definition, &[*kind], &[])?;
                Reward::Card(*kind)
            }
            Self::Relic { relic } => {
                Game::validate_config(game.definition, &[], &[*relic])?;
                Reward::Relic(*relic)
            }
            Self::Item { id, quantity } => {
                let item = game
                    .item_definition(id)
                    .filter(|_| *quantity > 0)
                    .ok_or("유효한 아이템과 수량이 필요합니다.")?;
                Reward::Custom(CustomReward {
                    kind: "item",
                    name: item.name,
                    description: item.description,
                    image: Some(item.image),
                    data: serde_json::json!({ "item": item.id, "quantity": quantity }),
                })
            }
        })
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DebugShopOffer {
    pub product: DebugShopProduct,
    pub price: u32,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum DebugShopProduct {
    Card { kind: CardKind },
    Item { id: String, quantity: u32 },
    Relic { relic: Relic },
    Upgrade { id: PieceId, target: PieceType },
}

impl DebugShopOffer {
    pub(super) fn resolve(&self, game: &Game) -> Result<ShopOffer, String> {
        let product = match &self.product {
            DebugShopProduct::Card { kind } => {
                Game::validate_config(game.definition, &[*kind], &[])?;
                ShopProduct::Card { kind: *kind }
            }
            DebugShopProduct::Item { id, quantity } => {
                let item = game
                    .item_definition(id)
                    .filter(|_| *quantity > 0)
                    .ok_or("유효한 아이템과 수량이 필요합니다.")?;
                ShopProduct::Item {
                    id: item.id,
                    quantity: *quantity,
                }
            }
            DebugShopProduct::Relic { relic } => {
                Game::validate_config(game.definition, &[], &[*relic])?;
                ShopProduct::Relic { relic: *relic }
            }
            DebugShopProduct::Upgrade { id, target } => {
                game.definition
                    .piece_catalog()
                    .definition(*target)
                    .ok_or("등록되지 않은 강화 대상입니다.")?;
                ShopProduct::Upgrade {
                    id: *id,
                    target: *target,
                }
            }
        };
        Ok(ShopOffer {
            product,
            price: self.price,
        })
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum NodeSpec {
    Battle(BattleSpec),
    Rest,
    Shop { offers: Vec<DebugShopOffer> },
    Event { kind: EventKind },
    Treasure { relic: Relic },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CustomBossPolicy {
    #[default]
    Victory,
    FollowEdges,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CustomActMap {
    pub nodes: Vec<CustomMapNode>,
    #[serde(default)]
    pub boss_policy: CustomBossPolicy,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CustomMapNode {
    pub id: usize,
    pub row: usize,
    pub lane: usize,
    pub kind: NodeKind,
    pub next: Vec<usize>,
    #[serde(default)]
    pub spec: Option<NodeSpec>,
}

impl CustomActMap {
    pub(in crate::game) fn build(&self, game: &Game) -> Result<ActMap, String> {
        if !self.nodes.iter().any(|node| node.row == 0) {
            return Err("커스텀 지도에는 0행 시작 노드가 필요합니다.".into());
        }
        let mut incoming = vec![0usize; self.nodes.len()];
        let mut occupied = HashSet::new();
        for (index, node) in self.nodes.iter().enumerate() {
            if node.id != index
                || node.row >= u32::MAX as usize
                || node.lane >= MAP_LANES
                || !occupied.insert((node.row, node.lane))
            {
                return Err(format!(
                    "노드 {index}의 ID, 행 또는 레인이 올바르지 않습니다."
                ));
            }
            let mut edges = HashSet::new();
            for &target in &node.next {
                if target >= self.nodes.len() || !edges.insert(target) {
                    return Err(format!("노드 {index}의 연결 대상이 올바르지 않습니다."));
                }
                incoming[target] += 1;
            }
        }
        let mut roots: VecDeque<_> = (0..incoming.len())
            .filter(|&id| incoming[id] == 0)
            .collect();
        let mut visited = 0;
        while let Some(id) = roots.pop_front() {
            visited += 1;
            for &target in &self.nodes[id].next {
                incoming[target] -= 1;
                if incoming[target] == 0 {
                    roots.push_back(target);
                }
            }
        }
        if visited != self.nodes.len() {
            return Err("커스텀 지도에 순환 경로가 있습니다.".into());
        }
        let rows = self
            .nodes
            .iter()
            .map(|node| node.row + 1)
            .max()
            .unwrap_or(1);
        let mut reachable = vec![false; self.nodes.len()];
        let mut pending: Vec<_> = self
            .nodes
            .iter()
            .filter(|node| node.row == 0)
            .map(|n| n.id)
            .collect();
        while let Some(id) = pending.pop() {
            if !std::mem::replace(&mut reachable[id], true) {
                pending.extend(&self.nodes[id].next);
            }
        }
        if reachable.contains(&false) {
            return Err("시작 행에서 도달할 수 없는 노드가 있습니다.".into());
        }
        let mut rng = Rng::new(game.seed ^ 0x41c7_9e35);
        let nodes = self
            .nodes
            .iter()
            .map(|node| {
                let (encounter, relic) =
                    node_content(game, node.kind, node.spec.as_ref(), &mut rng)?;
                Ok(MapNode {
                    id: node.id,
                    row: node.row,
                    lane: node.lane,
                    kind: node.kind,
                    encounter,
                    relic,
                    next: node.next.clone(),
                })
            })
            .collect::<Result<_, String>>()?;
        Ok(ActMap { nodes, rows })
    }
}

pub(in crate::game) fn node_content(
    game: &Game,
    kind: NodeKind,
    spec: Option<&NodeSpec>,
    rng: &mut Rng,
) -> Result<(Option<usize>, Option<Relic>), String> {
    if !game.definition.nodes.supported().contains(&kind) {
        return Err(format!("이 부대에서 지원하지 않는 노드입니다: {kind:?}"));
    }
    Ok(match (kind, spec) {
        (
            NodeKind::Combat | NodeKind::Elite | NodeKind::Boss,
            spec @ (None | Some(NodeSpec::Battle(_))),
        ) => {
            let battle = match spec {
                Some(NodeSpec::Battle(battle)) => Some(battle),
                _ => None,
            };
            let encounter = if let Some(index) = battle.and_then(|battle| battle.encounter) {
                game.encounter_definition(index)
                    .filter(|encounter| NodeKind::from(encounter.tier) == kind)
                    .ok_or("노드 종류와 전투 상대 등급이 다르거나 조우가 등록되지 않았습니다.")?
            } else {
                let choices: Vec<_> = game
                    .definition
                    .campaign_encounters()
                    .filter(|encounter| {
                        NodeKind::from(encounter.tier) == kind
                            && u32::from(encounter.floor) == game.floor
                    })
                    .collect();
                if choices.is_empty() {
                    return Err("현재 층과 노드 종류에 맞는 전투 상대가 없습니다.".into());
                }
                choices[rng.index(choices.len())]
            };
            if battle
                .and_then(|battle| battle.rules_floor)
                .is_some_and(|floor| !(1..=game.campaign_last_floor()).contains(&floor))
            {
                return Err("전투 규칙의 층이 현재 부대의 캠페인 범위를 벗어났습니다.".into());
            }
            if let Some(rewards) = battle.and_then(|battle| battle.rewards.as_ref()) {
                for reward in rewards {
                    reward.resolve(game)?;
                }
            }
            (Some(encounter.index), None)
        }
        (NodeKind::Rest, None | Some(NodeSpec::Rest)) | (NodeKind::Event, None) => (None, None),
        (NodeKind::Event, Some(NodeSpec::Event { kind })) => {
            if game
                .definition
                .route
                .event
                .as_ref()
                .is_none_or(|events| !(events.kinds)().contains(kind))
            {
                return Err("이 부대에 등록되지 않은 이벤트입니다.".into());
            }
            (None, None)
        }
        (NodeKind::Shop, None) => (None, None),
        (NodeKind::Shop, Some(NodeSpec::Shop { offers })) => {
            for offer in offers {
                offer.resolve(game)?;
            }
            (None, None)
        }
        (NodeKind::Treasure, None) => {
            let pool = game.relic_pool();
            (
                None,
                (!pool.is_empty()).then(|| pool[rng.index(pool.len())]),
            )
        }
        (NodeKind::Treasure, Some(NodeSpec::Treasure { relic })) => {
            Game::validate_config(game.definition, &[], &[*relic])?;
            (None, Some(*relic))
        }
        _ => return Err("노드 종류와 spec의 type이 일치하지 않습니다.".into()),
    })
}

pub(crate) mod state;
