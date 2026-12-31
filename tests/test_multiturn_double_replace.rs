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
fn test_intimidate_meets_the_other_replacement_whichever_is_faster() {
    for speed in [50, 200] {
        let mut state = State::default();
        for side in [&mut state.side_one, &mut state.side_two] {
            side.get_active().hp = 0;
        }
        let intimidator = &mut state.side_one.pokemon[PokemonIndex::P1];
        intimidator.ability = Abilities::INTIMIDATE;
        intimidator.speed = speed;
        play(
            &mut state,
            MoveChoice::Switch(PokemonIndex::P1),
            MoveChoice::Switch(PokemonIndex::P1),
        );
        assert_eq!(state.side_two.attack_boost, -1, "speed {speed}");
    }
}
