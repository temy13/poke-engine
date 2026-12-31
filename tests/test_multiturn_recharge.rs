#![cfg(feature = "champions")]

use poke_engine::choices::Choices;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus};
use poke_engine::state::{PokemonIndex, PokemonMoveIndex, State};

fn play(state: &mut State, one: MoveChoice, two: MoveChoice) {
    let branches = generate_instructions_from_move_pair(state, &one, &two, false);
    state.apply_instructions(&branches[0].instruction_list);
}

#[test]
fn test_recharge_turn_comes_after_the_knocked_out_target_is_replaced() {
    let mut state = State::default();
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::METEORASSAULT);
    state.side_two.get_active().hp = 1;
    let recharging = |state: &State| {
        state
            .side_one
            .volatile_statuses
            .contains(&PokemonVolatileStatus::MUSTRECHARGE)
    };

    play(
        &mut state,
        MoveChoice::Move(PokemonMoveIndex::M0),
        MoveChoice::Move(PokemonMoveIndex::M1),
    );
    assert_eq!(state.side_two.get_active().hp, 0);
    assert!(recharging(&state));

    play(
        &mut state,
        MoveChoice::None,
        MoveChoice::Switch(PokemonIndex::P1),
    );
    assert!(recharging(&state));
    assert_eq!(state.root_get_all_options().0, vec![MoveChoice::None]);

    play(
        &mut state,
        MoveChoice::None,
        MoveChoice::Move(PokemonMoveIndex::M0),
    );
    assert!(!recharging(&state));
}
