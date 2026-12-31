#![cfg(feature = "champions")]

use poke_engine::choices::Choices;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus};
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
fn test_encore_starts_from_nothing_on_the_next_pokemon() {
    let mut state = State::default();
    for index in [PokemonIndex::P0, PokemonIndex::P1] {
        state.side_one.pokemon[index].replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
        state.side_one.pokemon[index].replace_move(PokemonMoveIndex::M1, Choices::CALMMIND);
    }
    let side_two = state.side_two.get_active();
    side_two.replace_move(PokemonMoveIndex::M0, Choices::ENCORE);
    side_two.replace_move(PokemonMoveIndex::M1, Choices::SPLASH);
    side_two.speed = 50;
    state.set_conditional_mechanics();
    let encored = |state: &State| {
        state
            .side_one
            .volatile_statuses
            .contains(&PokemonVolatileStatus::ENCORE)
    };

    play(&mut state, M0, M0);
    play(&mut state, M0, M1);
    play(&mut state, M0, M1);
    assert!(encored(&state));
    play(&mut state, MoveChoice::Switch(PokemonIndex::P1), M1);
    assert_eq!(state.side_one.volatile_status_durations.encore, 0);

    play(&mut state, M0, M0);
    play(&mut state, M0, M1);
    play(&mut state, M0, M1);
    assert!(encored(&state), "two of its three turns have passed");
    play(&mut state, M0, M1);
    assert!(!encored(&state));
}
