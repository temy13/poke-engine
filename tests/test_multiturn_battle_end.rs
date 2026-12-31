#![cfg(feature = "champions")]

use poke_engine::choices::Choices;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::MoveChoice;
use poke_engine::state::{PokemonMoveIndex, PokemonStatus, State};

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
fn test_the_winner_takes_no_end_of_turn_damage() {
    let mut state = State::default();
    for side in [&mut state.side_one, &mut state.side_two] {
        for pokemon in &mut side.pokemon.pkmn[1..] {
            pokemon.hp = 0;
        }
        side.get_active().hp = 1;
        side.get_active()
            .replace_move(PokemonMoveIndex::M0, Choices::TACKLE);
    }
    state.side_one.get_active().status = PokemonStatus::BURN;
    state.side_one.get_active().speed = 200;
    play(&mut state, M0, M0);
    assert_eq!(state.side_one.get_active().hp, 1);
    assert_eq!(state.battle_is_over(), 1.0);
}
