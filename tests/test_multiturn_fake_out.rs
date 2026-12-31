#![cfg(feature = "champions")]

use poke_engine::choices::Choices;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::MoveChoice;
use poke_engine::state::{LastUsedMove, PokemonIndex, PokemonMoveIndex, PokemonStatus, State};

const M0: MoveChoice = MoveChoice::Move(PokemonMoveIndex::M0);

/// Whether any outcome of side one's Fake Out hurts the opponent
fn hits(state: &mut State) -> bool {
    let full = state.side_two.get_active().hp;
    let branches = generate_instructions_from_move_pair(state, &M0, &MoveChoice::None, false);
    branches.iter().any(|b| {
        state.apply_instructions(&b.instruction_list);
        let hurt = state.side_two.get_active().hp < full;
        state.reverse_instructions(&b.instruction_list);
        hurt
    })
}

#[test]
fn test_fake_out_fails_after_a_first_turn_it_could_not_move_in() {
    let mut state = State::default();
    state.use_last_used_move = true;
    state.side_one.last_used_move = LastUsedMove::Switch(PokemonIndex::P0);
    let user = state.side_one.get_active();
    user.replace_move(PokemonMoveIndex::M0, Choices::FAKEOUT);
    assert!(hits(&mut state));

    // asleep on its first turn out, awake on the second
    state.side_one.get_active().status = PokemonStatus::SLEEP;
    let branches =
        generate_instructions_from_move_pair(&mut state, &M0, &MoveChoice::None, false);
    let asleep = branches
        .iter()
        .max_by(|a, b| a.percentage.total_cmp(&b.percentage))
        .unwrap();
    state.apply_instructions(&asleep.instruction_list);
    state.side_one.get_active().status = PokemonStatus::NONE;
    assert!(!hits(&mut state));
}
