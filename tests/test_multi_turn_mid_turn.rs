#![cfg(feature = "champions")]
//! Counters across a switch in the middle of a turn, or between turns.
//! Found by poke-ai/scripts/engine_parity/multi_turn.py (temy13/poke#138).

use poke_engine::choices::Choices;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::MoveChoice;
use poke_engine::engine::state::PokemonVolatileStatus;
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
fn a_pivot_counts_taunt_and_encore_once() {
    let mut states = battle(
        [Choices::UTURN, Choices::SPLASH],
        [Choices::TACKLE, Choices::SPLASH],
    );
    let side = &mut states[0].1.side_one;
    side.get_active().speed = 500;
    let side = &mut states[0].1.side_two;
    side.volatile_statuses.insert(PokemonVolatileStatus::TAUNT);
    side.volatile_statuses.insert(PokemonVolatileStatus::ENCORE);
    side.last_used_move = poke_engine::state::LastUsedMove::Move(PokemonMoveIndex::M0);
    states = play(states, M0, M0);
    states = play(states, OUT, M0);
    for (_, state) in &states {
        let counts = &state.side_two.volatile_status_durations;
        assert_eq!((counts.taunt, counts.encore), (1, 1));
    }
}

#[test]
fn a_knock_out_does_not_save_the_recharge() {
    let mut states = battle(
        [Choices::HYPERBEAM, Choices::SPLASH],
        [Choices::SPLASH, Choices::TACKLE],
    );
    states[0].1.side_two.get_active().hp = 1;
    states = play(states, M0, M0);
    states.retain(|(_, s)| s.side_two.get_active_immutable().hp == 0);
    states = play(states, NONE, OUT);
    assert!(!states.is_empty());
    for (_, state) in &states {
        assert_eq!(state.root_get_all_options().0, vec![NONE]);
    }
    states = play(states, NONE, M0);
    assert!(states[0].1.root_get_all_options().0.len() > 1);
}
