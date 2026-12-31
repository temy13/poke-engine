#![cfg(feature = "champions")]

use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::MoveChoice;
use poke_engine::state::{PokemonIndex, PokemonMoveIndex, State};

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
fn test_a_pokemon_knocked_out_by_hazards_does_not_intimidate() {
    let mut state = State::default();
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::INTIMIDATE;
    state.side_one.side_conditions.stealth_rock = 1;
    let mut standing = state.clone();
    state.side_one.pokemon[PokemonIndex::P1].hp = 1;

    play(&mut standing, MoveChoice::Switch(PokemonIndex::P1), M1);
    assert_eq!(standing.side_two.attack_boost, -1);
    play(&mut state, MoveChoice::Switch(PokemonIndex::P1), M1);
    assert_eq!(state.side_one.get_active().hp, 0);
    assert_eq!(state.side_two.attack_boost, 0);
}
