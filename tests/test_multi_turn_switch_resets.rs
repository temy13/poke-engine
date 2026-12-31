#![cfg(feature = "champions")]
//! What a Pokemon leaves behind when it is replaced.
//! Found by poke-ai/scripts/engine_parity/multi_turn.py (temy13/poke#138).

use poke_engine::choices::Choices;
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::MoveChoice;
use poke_engine::engine::state::PokemonVolatileStatus;
use poke_engine::state::{PokemonIndex, PokemonMoveIndex, State};
use poke_engine::state::{PokemonStatus, PokemonType};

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
fn a_fainted_protect_user_leaves_no_count() {
    let mut states = battle(
        [Choices::PROTECT, Choices::SPLASH],
        [Choices::SEISMICTOSS, Choices::SPLASH],
    );
    states[0].1.side_one.get_active().hp = 10;
    states[0].1.side_one.pokemon.pkmn[1].replace_move(PokemonMoveIndex::M0, Choices::PROTECT);
    states = play(states, M0, M1);
    states = play(states, M1, M0);
    assert!(close(
        chance(&states, |s| s.side_one.get_active_immutable().hp == 0),
        100.0
    ));
    states = play(states, OUT, NONE);
    states = play(states, M0, M0);
    assert!(close(
        chance(&states, |s| s.side_one.get_active_immutable().hp == 1000),
        100.0
    ));
}

#[test]
fn a_second_encore_starts_from_its_first_turn() {
    let mut states = battle(
        [Choices::ENCORE, Choices::SPLASH],
        [Choices::SPLASH, Choices::TAILWHIP],
    );
    states[0].1.side_one.get_active().speed = 500;
    for pkmn in states[0].1.side_two.pokemon.pkmn.iter_mut() {
        pkmn.replace_move(PokemonMoveIndex::M0, Choices::SPLASH);
    }
    states = play(states, M1, M0);
    states = play(states, M0, M0);
    states = play(states, M1, OUT);
    assert_eq!(states[0].1.side_two.volatile_status_durations.encore, 0);
    states = play(states, M1, M0);
    let encored = |s: &State| {
        s.side_two
            .volatile_statuses
            .contains(&PokemonVolatileStatus::ENCORE)
    };
    states = play(states, M0, M0);
    states = play(states, M1, M0);
    assert!(close(chance(&states, encored), 100.0));
    states = play(states, M1, M0);
    assert!(close(chance(&states, encored), 0.0));
}

#[test]
fn natural_cure_forgets_the_turns_slept() {
    let mut states = battle(
        [Choices::SPORE, Choices::SPLASH],
        [Choices::SPLASH, Choices::TAILWHIP],
    );
    states[0].1.side_two.get_active().ability = Abilities::NATURALCURE;
    states[0].1.side_two.get_active().base_ability = Abilities::NATURALCURE;
    states[0].1.side_two.get_active().status = PokemonStatus::SLEEP;
    states[0].1.side_two.get_active().sleep_turns = 2;
    states = play(states, M1, OUT);
    let cured = &states[0].1.side_two.pokemon.pkmn[0];
    assert_eq!((cured.status, cured.sleep_turns), (PokemonStatus::NONE, 0));
}

#[test]
fn soak_wears_off_on_switching_out() {
    let mut states = battle(
        [Choices::SOAK, Choices::SPLASH],
        [Choices::SPLASH, Choices::TAILWHIP],
    );
    let types = states[0].1.side_two.get_active_immutable().types;
    states = play(states, M0, M0);
    assert_eq!(
        states[0].1.side_two.get_active_immutable().types.0,
        PokemonType::WATER
    );
    states = play(states, M1, OUT);
    assert_eq!(states[0].1.side_two.pokemon.pkmn[0].types, types);
}
