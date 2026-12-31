#![cfg(feature = "champions")]

use poke_engine::choices::Choices;
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::items::Items;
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
fn test_unburden_doubles_speed_from_the_turn_after_the_item_is_lost_until_switching_out() {
    let mut state = State::default();
    let holder = state.side_one.get_active();
    holder.ability = Abilities::UNBURDEN;
    holder.item = Items::NORMALGEM;
    holder.speed = 60;
    holder.replace_move(PokemonMoveIndex::M0, Choices::TACKLE);
    holder.replace_move(PokemonMoveIndex::M1, Choices::TAUNT);
    let other = state.side_two.get_active();
    other.maxhp = 1000;
    other.hp = 1000;
    other.replace_move(PokemonMoveIndex::M0, Choices::CALMMIND);

    // Taunt from the faster side stops Calm Mind
    let mut slow = state.clone();
    play(&mut slow, M1, M0);
    assert_eq!(slow.side_two.special_attack_boost, 1);

    play(&mut state, M0, M0);
    assert_eq!(state.side_one.get_active().item, Items::NONE);
    assert!(state
        .side_one
        .volatile_statuses
        .contains(&PokemonVolatileStatus::UNBURDEN));
    play(&mut state, M1, M0);
    assert_eq!(state.side_two.special_attack_boost, 1);

    play(&mut state, MoveChoice::Switch(PokemonIndex::P1), M0);
    assert!(state.side_one.volatile_statuses.is_empty());
    play(&mut state, MoveChoice::Switch(PokemonIndex::P0), M0);
    assert!(state.side_one.volatile_statuses.is_empty());
}
