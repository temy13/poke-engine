#![cfg(feature = "champions")]

use poke_engine::choices::Choices;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::MoveChoice;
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
fn test_healing_wish_and_shed_tail_fail_for_the_last_pokemon() {
    for choice in [Choices::HEALINGWISH, Choices::SHEDTAIL] {
        let mut state = State::default();
        let user = state.side_one.get_active();
        user.replace_move(PokemonMoveIndex::M0, choice);
        let mut alone = state.clone();
        for pokemon in &mut alone.side_one.pokemon.pkmn[1..] {
            pokemon.hp = 0;
        }
        play(&mut state, M0, M1);
        assert!(state.side_one.get_active().hp < 100, "{choice:?}");
        play(&mut alone, M0, M1);
        assert_eq!(alone.side_one.get_active().hp, 100, "{choice:?}");
        assert!(alone.side_one.volatile_statuses.is_empty(), "{choice:?}");
    }
}
