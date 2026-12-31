#![cfg(feature = "champions")]

use poke_engine::choices::Choices;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::MoveChoice;
use poke_engine::state::{PokemonIndex, PokemonMoveIndex, PokemonType, State};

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
fn test_soak_ends_when_its_target_switches_out() {
    let mut state = State::default();
    let user = state.side_one.get_active();
    user.replace_move(PokemonMoveIndex::M0, Choices::SOAK);
    play(&mut state, M0, M1);
    let water = (PokemonType::WATER, PokemonType::TYPELESS);
    assert_eq!(state.side_two.get_active().types, water);
    play(&mut state, M1, MoveChoice::Switch(PokemonIndex::P1));
    let left = &state.side_two.pokemon[PokemonIndex::P0];
    assert_eq!(left.types, left.base_types);
}

#[test]
fn test_a_mega_keeps_its_types_on_switching_out() {
    let mut state = State::default();
    let mega = state.side_two.get_active();
    mega.mega_evolved = true;
    mega.types = (PokemonType::WATER, PokemonType::DARK);
    mega.base_types = (PokemonType::WATER, PokemonType::FLYING);
    play(&mut state, M1, MoveChoice::Switch(PokemonIndex::P1));
    let left = &state.side_two.pokemon[PokemonIndex::P0];
    assert_eq!(left.types, (PokemonType::WATER, PokemonType::DARK));
}
