#![cfg(feature = "champions")]
//! What Baton Pass hands over.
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
fn baton_pass_hands_over_confusion_focus_energy_curse_and_perish_song() {
    let passed = [
        PokemonVolatileStatus::CONFUSION,
        PokemonVolatileStatus::FOCUSENERGY,
        PokemonVolatileStatus::CURSE,
        PokemonVolatileStatus::PERISH3,
    ];
    for volatile_status in passed {
        for baton_passing in [true, false] {
            let mut states = battle(
                [Choices::BATONPASS, Choices::SPLASH],
                [Choices::SPLASH, Choices::TACKLE],
            );
            let side = &mut states[0].1.side_one;
            side.volatile_statuses.insert(volatile_status);
            side.force_switch = baton_passing;
            side.baton_passing = baton_passing;
            states = play(states, OUT, if baton_passing { NONE } else { M0 });
            let kept = |s: &State| {
                s.side_one.volatile_statuses.contains(&volatile_status)
                    // Perish Song counts down at the end of the turn
                    || s.side_one.volatile_statuses.contains(&PokemonVolatileStatus::PERISH2)
            };
            assert_eq!(
                chance(&states, kept) > 90.0,
                baton_passing,
                "{volatile_status:?}"
            );
        }
    }
}
