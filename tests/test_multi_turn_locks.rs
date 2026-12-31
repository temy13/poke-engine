#![cfg(feature = "champions")]
//! What locks a Pokemon into a move, and what frees it.
//! Found by poke-ai/scripts/engine_parity/multi_turn.py (temy13/poke#138).

use poke_engine::choices::Choices;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::items::Items;
use poke_engine::engine::state::MoveChoice;
use poke_engine::engine::state::PokemonVolatileStatus;
use poke_engine::state::PokemonStatus;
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

fn may_use(state: &State, choice: &MoveChoice) -> bool {
    state.root_get_all_options().0.contains(choice)
}

#[test]
fn the_end_of_outrage_gives_the_other_moves_back() {
    let mut states = battle(
        [Choices::OUTRAGE, Choices::SPLASH],
        [Choices::SPLASH, Choices::TACKLE],
    );
    states = play(states, M0, M0);
    assert!(states.iter().all(|(_, s)| !may_use(s, &M1)));
    states = play(states, M0, M0);
    states.retain(|(_, s)| {
        s.side_one
            .volatile_statuses
            .contains(&PokemonVolatileStatus::LOCKEDMOVE)
    });
    states = play(states, M0, M0);
    assert!(!states.is_empty() && states.iter().all(|(_, s)| may_use(s, &M1)));
}

#[test]
fn a_protected_outrage_does_not_lock() {
    let mut states = battle(
        [Choices::OUTRAGE, Choices::SPLASH],
        [Choices::PROTECT, Choices::TACKLE],
    );
    states = play(states, M0, M0);
    assert!(states.iter().all(|(_, s)| may_use(s, &M1)));
}

#[test]
fn a_choice_item_locks_only_into_a_move_that_is_made() {
    let mut states = battle(
        [Choices::TACKLE, Choices::SPLASH],
        [Choices::SPLASH, Choices::TACKLE],
    );
    states[0].1.side_one.get_active().item = Items::CHOICEBAND;
    let awake = play(states.clone(), M0, M0);
    assert!(awake.iter().all(|(_, s)| !may_use(s, &M1)));
    states[0].1.side_one.get_active().status = PokemonStatus::SLEEP;
    let asleep = play(states.clone(), M0, M0);
    assert!(asleep.iter().all(|(_, s)| may_use(s, &M1)));
    states[0].1.side_one.get_active().status = PokemonStatus::PARALYZE;
    let paralyzed = play(states, M0, M0);
    assert!(close(chance(&paralyzed, |s| may_use(s, &M1)), 12.5));
}

#[test]
fn the_end_of_taunt_leaves_a_disabled_move_disabled() {
    let mut states = battle(
        [Choices::TACKLE, Choices::SPLASH],
        [Choices::SPLASH, Choices::TACKLE],
    );
    let side = &mut states[0].1.side_one;
    side.volatile_statuses.insert(PokemonVolatileStatus::TAUNT);
    side.volatile_status_durations.taunt = 2;
    side.volatile_statuses
        .insert(PokemonVolatileStatus::DISABLE);
    side.volatile_status_durations.disable = 4;
    side.get_active().moves.m1.disabled = true;
    states = play(states, M0, M0);
    assert!(states.iter().all(|(_, s)| !may_use(s, &M1)));
    let taunted = |s: &State| {
        s.side_one
            .volatile_statuses
            .contains(&PokemonVolatileStatus::TAUNT)
    };
    assert!(close(chance(&states, taunted), 0.0));
}
