use super::*;
use content::cards::CardSelection;

impl Game {
    pub(super) fn card_resource_view(&self) -> CardResourceView {
        CardResourceView {
            expedition: true,
            gold: Some(self.gold),
            ammo: self.ammo,
        }
    }

    pub(super) fn play_card(&mut self, id: u32, selection: CardSelection) -> Result<(), String> {
        self.require_player()?;

        // Battle aftermath can fail while rebuilding the expedition roster.
        // Commit the card, its resources, and the aftermath together.
        let mut next = self.clone();
        next.battle.combat_events.clear();
        let state = next.card_state.as_mut().ok_or("이 게임 모드는 카드를 사용하지 않습니다.")?;
        let resolved = resolve_selection(
            &mut next.battle,
            &mut state.combat,
            &mut CardResources {
                rng: &mut next.rng,
                gold: Some(&mut next.gold),
                ammo: next.ammo.as_mut(),
                legacy_content: next.legacy_content,
                legacy_expansion_content: next.legacy_expansion_content,
            },
            id,
            &selection,
        )?;
        next.debug_event(
            "card_resolved",
            Some(resolved.name.into()),
            selection.target.map(|id| format!("기물 #{id}")),
            "부대 카드 효과 적용 완료",
        );
        next.log(format!("{} 사용 · 마나 −{}", resolved.name, resolved.cost));
        resolved.finish_turn(&mut next.battle, &mut next.card_state.as_mut().expect("validated card state").combat)?;
        next.events();
        next.check_finish()?;
        *self = next;
        Ok(())
    }
}
