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
fn test_sticky_web_is_the_opponents_stat_drop() {
    for (ability, speed, special_attack) in [
        (Abilities::NONE, -1, 0),
        (Abilities::CLEARBODY, 0, 0),
        (Abilities::COMPETITIVE, -1, 2),
        (Abilities::CONTRARY, 1, 0),
    ] {
        let mut state = State::default();
        state.side_one.pokemon[PokemonIndex::P1].ability = ability;
        state.side_one.side_conditions.sticky_web = 1;
        play(&mut state, MoveChoice::Switch(PokemonIndex::P1), M1);
        assert_eq!(state.side_one.speed_boost, speed, "{ability:?}");
        assert_eq!(
            state.side_one.special_attack_boost, special_attack,
            "{ability:?}"
        );
    }
}
