#![cfg(feature = "champions")]

use poke_engine::choices::Choices;
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::MoveChoice;
use poke_engine::state::{PokemonMoveIndex, State};

const M0: MoveChoice = MoveChoice::Move(PokemonMoveIndex::M0);
const M1: MoveChoice = MoveChoice::Move(PokemonMoveIndex::M1);

/// Plays the likeliest outcome
fn play(state: &mut State, one: MoveChoice, two: MoveChoice) {
    let before = format!("{:?}", state);
    let branches = generate_instructions_from_move_pair(state, &one, &two, false);
    assert_eq!(before, format!("{:?}", state));
    let likeliest = branches
        .iter()
        .max_by(|a, b| a.percentage.total_cmp(&b.percentage))
        .unwrap();
    state.apply_instructions(&likeliest.instruction_list);
}

#[test]
fn test_water_absorb_heals_nothing_behind_protect() {
    let mut state = State::default();
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::WATERGUN);
    let absorber = state.side_two.get_active();
    absorber.ability = Abilities::WATERABSORB;
    absorber.hp = 10;
    absorber.replace_move(PokemonMoveIndex::M0, Choices::PROTECT);
    absorber.replace_move(PokemonMoveIndex::M1, Choices::SPLASH);
    play(&mut state, M0, M0);
    assert_eq!(state.side_two.get_active().hp, 10);
    play(&mut state, M0, M1);
    assert_eq!(state.side_two.get_active().hp, 35);
}
