#![cfg(feature = "champions")]

use poke_engine::choices::Choices;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus};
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
fn test_the_other_moves_come_back_after_outrage() {
    let mut state = State::default();
    let user = state.side_one.get_active();
    user.replace_move(PokemonMoveIndex::M0, Choices::OUTRAGE);
    user.replace_move(PokemonMoveIndex::M1, Choices::TACKLE);
    let target = state.side_two.get_active();
    target.maxhp = 3000;
    target.hp = 3000;
    play(&mut state, M0, M0);
    assert_eq!(state.root_get_all_options().0, vec![M0]);
    play(&mut state, M0, M0);
    play(&mut state, M0, M0);
    assert!(state
        .side_one
        .volatile_statuses
        .contains(&PokemonVolatileStatus::CONFUSION));
    let options = state.root_get_all_options().0;
    assert!(options.contains(&M0) && options.contains(&M1));
}
