#![cfg(feature = "champions")]
//! Abilities of a Pokemon that comes in.
//! Found by poke-ai/scripts/engine_parity/multi_turn.py (temy13/poke#138).

use poke_engine::choices::Choices;
use poke_engine::engine::abilities::Abilities;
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
fn a_pokemon_knocked_out_by_hazards_does_nothing() {
    let mut states = battle(
        [Choices::SPLASH, Choices::TACKLE],
        [Choices::SPLASH, Choices::TACKLE],
    );
    states[0].1.side_one.side_conditions.stealth_rock = 1;
    states[0].1.side_one.pokemon.pkmn[1].hp = 1;
    states[0].1.side_one.pokemon.pkmn[1].ability = Abilities::INTIMIDATE;
    states = play(states, OUT, M0);
    assert_eq!(states[0].1.side_one.get_active_immutable().hp, 0);
    assert_eq!(states[0].1.side_two.attack_boost, 0);
}

#[test]
fn two_replacements_meet_each_other() {
    let mut states = battle(
        [Choices::SPLASH, Choices::TACKLE],
        [Choices::SPLASH, Choices::TACKLE],
    );
    let state = &mut states[0].1;
    for side in [&mut state.side_one, &mut state.side_two] {
        side.get_active().hp = 0;
        side.pokemon.pkmn[1].ability = Abilities::INTIMIDATE;
    }
    states = play(states, OUT, OUT);
    let state = &states[0].1;
    assert_eq!(
        (state.side_one.attack_boost, state.side_two.attack_boost),
        (-1, -1)
    );
}
