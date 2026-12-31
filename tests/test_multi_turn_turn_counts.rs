#![cfg(feature = "champions")]
//! How long confusion and Outrage last.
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
fn confusion_touches_two_to_five_moves() {
    let mut states = battle(
        [Choices::SPLASH, Choices::TACKLE],
        [Choices::SPLASH, Choices::TACKLE],
    );
    states[0]
        .1
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::CONFUSION);
    // the chance that it is still confused after each move: it ends as its holder comes to make one, never the first
    for left in [100.0, 75.0, 50.0, 25.0, 0.0] {
        states = play(states, M0, M0);
        let confused = chance(&states, |s| {
            s.side_two
                .volatile_statuses
                .contains(&PokemonVolatileStatus::CONFUSION)
        });
        assert!(close(confused, left), "{confused} for {left}");
    }
    assert!(states
        .iter()
        .all(|(_, s)| s.side_two.volatile_status_durations.confusion == 0));
}

#[test]
fn outrage_lasts_two_or_three_turns() {
    let mut states = battle(
        [Choices::OUTRAGE, Choices::SPLASH],
        [Choices::SPLASH, Choices::TACKLE],
    );
    for left in [100.0, 50.0] {
        states = play(states, M0, M0);
        let locked = |s: &State| {
            s.side_one
                .volatile_statuses
                .contains(&PokemonVolatileStatus::LOCKEDMOVE)
        };
        assert!(close(chance(&states, locked), left));
        let free = |s: &State| s.root_get_all_options().0.contains(&M1);
        assert!(close(chance(&states, free), 100.0 - left));
        let confused = |s: &State| {
            s.side_one
                .volatile_statuses
                .contains(&PokemonVolatileStatus::CONFUSION)
        };
        assert!(close(chance(&states, confused), 100.0 - left));
    }
}
