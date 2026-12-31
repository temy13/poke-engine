#![cfg(feature = "champions")]
//! Damage dealt last turn is not this turn's.
//! Found by poke-ai/scripts/engine_parity/multi_turn.py (temy13/poke#138).

use poke_engine::choices::Choices;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::MoveChoice;
use poke_engine::state::{PokemonIndex, PokemonMoveIndex, State};

const M0: MoveChoice = MoveChoice::Move(PokemonMoveIndex::M0);
const M1: MoveChoice = MoveChoice::Move(PokemonMoveIndex::M1);
#[allow(dead_code)]
const OUT: MoveChoice = MoveChoice::Switch(PokemonIndex::P1);
#[allow(dead_code)]
const NONE: MoveChoice = MoveChoice::None;

/// Every state a turn can leave, with its chance in percent, from every state the turns before left
fn play(from: Vec<(f32, State)>, one: MoveChoice, two: MoveChoice) -> Vec<(f32, State)> {
    let mut after = Vec::new();
    for (chance, mut state) in from {
        for branch in generate_instructions_from_move_pair(&mut state, &one, &two, false) {
            let mut next = state.clone();
            next.apply_instructions(&branch.instruction_list);
            after.push((chance * branch.percentage / 100.0, next));
        }
    }
    after
}

fn chance(states: &[(f32, State)], holds: impl Fn(&State) -> bool) -> f32 {
    states
        .iter()
        .filter(|(_, s)| holds(s))
        .map(|(c, _)| c)
        .sum()
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.2
}

/// Side one's active knows `one`, side two's `two`; everyone has 1000 HP
fn battle(one: [Choices; 2], two: [Choices; 2]) -> Vec<(f32, State)> {
    let mut state = State::default();
    for (side, moves) in [(&mut state.side_one, one), (&mut state.side_two, two)] {
        for pkmn in side.pokemon.pkmn.iter_mut() {
            pkmn.hp = 1000;
            pkmn.maxhp = 1000;
        }
        side.get_active()
            .replace_move(PokemonMoveIndex::M0, moves[0]);
        side.get_active()
            .replace_move(PokemonMoveIndex::M1, moves[1]);
    }
    state.set_conditional_mechanics();
    vec![(100.0, state)]
}

#[test]
fn a_switch_does_not_answer_for_last_turns_damage() {
    for (answer, works) in [
        (Choices::FOCUSPUNCH, true),
        (Choices::COUNTER, false),
        (Choices::METALBURST, false),
    ] {
        let mut states = battle(
            [Choices::TACKLE, Choices::SPLASH],
            [answer, Choices::SPLASH],
        );
        states = play(states, M0, M1);
        states = play(states, OUT, M0);
        let hurt = chance(&states, |s| s.side_one.get_active_immutable().hp < 1000);
        assert_eq!(hurt > 90.0, works, "{answer:?}");
    }
}

#[test]
fn a_pivot_still_answers_for_its_own_damage() {
    let mut states = battle(
        [Choices::UTURN, Choices::SPLASH],
        [Choices::COUNTER, Choices::SPLASH],
    );
    states = play(states, M0, M0);
    states = play(states, OUT, M0);
    assert!(close(
        chance(&states, |s| s.side_one.get_active_immutable().hp < 1000),
        100.0
    ));
}
