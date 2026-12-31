#![cfg(feature = "champions")]

use poke_engine::choices::Choices;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::items::Items;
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
fn test_a_sleeping_choice_item_holder_is_not_locked_and_keeps_its_pp() {
    let mut state = State::default();
    let sleeper = state.side_one.get_active();
    sleeper.item = Items::CHOICEBAND;
    sleeper.status = PokemonStatus::SLEEP;
    sleeper.replace_move(PokemonMoveIndex::M0, Choices::TACKLE);
    sleeper.replace_move(PokemonMoveIndex::M1, Choices::HEADBUTT);
    sleeper.moves.m0.pp = 8;
    play(&mut state, M0, M1);
    assert_eq!(state.side_one.get_active().status, PokemonStatus::SLEEP);
    assert_eq!(state.side_one.get_active().moves.m0.pp, 8);
    let options = state.root_get_all_options().0;
    assert!(options.contains(&M0) && options.contains(&M1));

    // the same for the sleep Rest brings
    let mut resting = state.clone();
    resting.side_one.get_active().rest_turns = 3;
    play(&mut resting, M0, M1);
    assert_eq!(resting.side_one.get_active().moves.m0.pp, 8);
    assert!(resting.root_get_all_options().0.contains(&M1));

    // awake, the item locks it and the move costs PP
    state.side_one.get_active().status = PokemonStatus::NONE;
    play(&mut state, M0, M1);
    assert_eq!(state.side_one.get_active().moves.m0.pp, 7);
    let options = state.root_get_all_options().0;
    assert!(options.contains(&M0) && !options.contains(&M1));
}
