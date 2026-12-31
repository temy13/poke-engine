#![cfg(feature = "champions")]

use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::generate_instructions::generate_instructions_for_bss_team_preview;
use poke_engine::engine::items::Items;
use poke_engine::state::{PokemonIndex, State};

#[test]
fn test_a_leads_white_herb_answers_the_other_leads_intimidate() {
    let mut state = State::default();
    state.team_preview = true;
    state.side_one.get_active().ability = Abilities::INTIMIDATE;
    state.side_two.get_active().item = Items::WHITEHERB;
    let three = (PokemonIndex::P0, PokemonIndex::P1, PokemonIndex::P2);
    let branches = generate_instructions_for_bss_team_preview(&mut state, three, three);
    state.apply_instructions(&branches[0].instruction_list);
    assert_eq!(state.side_two.attack_boost, 0);
    assert_eq!(state.side_two.get_active().item, Items::NONE);
}
