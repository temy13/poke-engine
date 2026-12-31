#![cfg(feature = "champions")]
//! How effects that last over turns are counted, against Showdown: partial traps, Taunt, Encore, Disable,
//! Outrage's lock, confusion, Throat Chop, Perish Song, Leech Seed.
//! Found by poke-ai/scripts/engine_parity/lockstep.py and multi_turn.py (temy13/poke#138).

use poke_engine::choices::Choices;
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus as Volatile, Terrain};
use poke_engine::pokemon::PokemonName;
use poke_engine::state::{
    LastUsedMove, PokemonIndex, PokemonMoveIndex, PokemonStatus, PokemonType, Side, State,
};

const M0: MoveChoice = MoveChoice::Move(PokemonMoveIndex::M0);
const M1: MoveChoice = MoveChoice::Move(PokemonMoveIndex::M1);
const OUT: MoveChoice = MoveChoice::Switch(PokemonIndex::P1);
const NONE: MoveChoice = MoveChoice::None;

type States = Vec<(f32, State)>;

/// Every state a turn can leave, with its chance in percent, from every state the turns before left
fn play(from: States, one: MoveChoice, two: MoveChoice) -> States {
    let mut after = Vec::new();
    for (chance, mut state) in from {
        let before = state.serialize();
        for branch in generate_instructions_from_move_pair(&mut state, &one, &two, false) {
            let mut next = state.clone();
            next.apply_instructions(&branch.instruction_list);
            after.push((chance * branch.percentage / 100.0, next.clone()));
            next.reverse_instructions(&branch.instruction_list);
            assert_eq!(before, next.serialize());
        }
        assert_eq!(before, state.serialize());
    }
    after
}

fn chance(states: &States, holds: impl Fn(&State) -> bool) -> f32 {
    let held = states.iter().filter(|(_, s)| holds(s)).map(|(c, _)| c);
    held.sum()
}

#[track_caller]
fn close(a: f32, b: f32) {
    assert!((a - b).abs() < 0.2, "{a} for {b}");
}

fn has(side: &Side, volatile: Volatile) -> bool {
    side.volatile_statuses.contains(&volatile)
}

/// Side one's active knows `one`, side two's `two`, on every Pokemon; everyone has 1000 HP and side one is faster
fn battle(one: [Choices; 2], two: [Choices; 2]) -> State {
    let mut state = State::default();
    for (side, moves) in [(&mut state.side_one, one), (&mut state.side_two, two)] {
        for pkmn in side.pokemon.pkmn.iter_mut() {
            pkmn.hp = 1000;
            pkmn.maxhp = 1000;
            pkmn.replace_move(PokemonMoveIndex::M0, moves[0]);
            pkmn.replace_move(PokemonMoveIndex::M1, moves[1]);
        }
        side.last_used_move = LastUsedMove::Switch(PokemonIndex::P0);
    }
    for pkmn in state.side_one.pokemon.pkmn.iter_mut() {
        pkmn.speed = 500;
    }
    state.set_conditional_mechanics();
    state
}

fn from(state: State) -> States {
    vec![(100.0, state)]
}

#[test]
fn a_partial_trap_hurts_four_or_five_times() {
    let mut states = from(battle(
        [Choices::INFESTATION, Choices::SPLASH],
        [Choices::SPLASH, Choices::SPLASH],
    ));
    let trapped = |s: &State| has(&s.side_two, Volatile::PARTIALLYTRAPPED);
    let lost = |s: &State| 1000 - s.side_two.get_active_immutable().hp;
    let hit = {
        states = play(states, M0, M0);
        lost(&states[0].1) - 125
    };
    for _ in 1..4 {
        states = play(states, M1, M0);
    }
    close(chance(&states, trapped), 100.0);
    // the fifth end of turn hurts half the time, and else ends the trap; the sixth ends it
    states = play(states, M1, M0);
    close(chance(&states, trapped), 50.0);
    for (_, s) in &states {
        assert_eq!(trapped(s), !s.root_get_all_options().1.contains(&OUT));
    }
    states = play(states, M1, M0);
    close(chance(&states, trapped), 0.0);
    for (_, s) in &states {
        assert_eq!(s.side_two.volatile_status_durations.partiallytrapped, 0);
    }
    let least = states.iter().map(|(_, s)| lost(s)).min().unwrap();
    assert!((least - hit - 4 * 125).abs() < 20);
}

#[test]
fn the_count_of_a_partial_trap_goes_with_the_trap() {
    let state = battle(
        [Choices::INFESTATION, Choices::SPLASH],
        [Choices::RAPIDSPIN, Choices::SUBSTITUTE],
    );
    let trapped = play(from(state), M0, M0);
    // it frees itself, or its trapper leaves
    for (one, two) in [(M1, M0), (M1, M1), (OUT, M0)] {
        for (_, s) in play(trapped.clone(), one, two) {
            assert!(!has(&s.side_two, Volatile::PARTIALLYTRAPPED));
            assert_eq!(s.side_two.volatile_status_durations.partiallytrapped, 0);
        }
    }
}

#[test]
fn baton_pass_hands_on_a_trap_and_a_confusion_with_their_counts() {
    let mut state = battle(
        [Choices::SPLASH, Choices::SPLASH],
        [Choices::BATONPASS, Choices::UTURN],
    );
    for (volatile, count) in [
        (Volatile::PARTIALLYTRAPPED, 2),
        (Volatile::CONFUSION, 1),
        (Volatile::THROATCHOP, 0),
    ] {
        state.side_two.volatile_statuses.insert(volatile);
        let durations = &mut state.side_two.volatile_status_durations;
        match volatile {
            Volatile::PARTIALLYTRAPPED => durations.partiallytrapped = count,
            Volatile::CONFUSION => durations.confusion = count,
            _ => {}
        }
    }
    let passing =
        |s: &(f32, State)| s.1.side_two.force_switch && has(&s.1.side_two, Volatile::CONFUSION);
    let mut passed = play(from(state.clone()), M0, M0);
    passed.retain(passing);
    passed = play(passed, NONE, OUT);
    assert!(!passed.is_empty());
    for (_, s) in &passed {
        assert!(has(&s.side_two, Volatile::PARTIALLYTRAPPED));
        assert!(has(&s.side_two, Volatile::CONFUSION));
        assert!(has(&s.side_two, Volatile::THROATCHOP));
        let durations = &s.side_two.volatile_status_durations;
        assert_eq!((durations.partiallytrapped, durations.confusion), (3, 2));
    }
    // and any other way out leaves them behind
    let mut left = play(from(state), M0, M1);
    left.retain(passing);
    left = play(left, NONE, OUT);
    assert!(!left.is_empty());
    for (_, s) in &left {
        assert!(s.side_two.volatile_statuses.is_empty());
        let durations = &s.side_two.volatile_status_durations;
        assert_eq!((durations.partiallytrapped, durations.confusion), (0, 0));
    }
}

#[test]
fn a_state_written_before_traps_were_counted_still_reads() {
    let mut state = State::default();
    state.side_one.volatile_status_durations.taunt = 1;
    state.side_one.volatile_status_durations.partiallytrapped = 3;
    state.side_one.volatile_status_durations.throatchop = 1;
    let text = state.serialize();
    let read = State::deserialize(&text);
    assert_eq!(text, read.serialize());
    assert_eq!(read.side_one.volatile_status_durations.partiallytrapped, 3);
    let old = text
        .replace("0;0;0;0;1;0;0;0;3;1;0", "0;0;0;0;1;0;0;0")
        .replace("=0;0;0;0;0;0;0;0;0;0;0=", "=0;0;0;0;0;0;0;0=");
    assert_ne!(old, text);
    let read = State::deserialize(&old);
    assert_eq!(read.side_one.volatile_status_durations.taunt, 1);
    assert_eq!(read.side_one.volatile_status_durations.partiallytrapped, 0);
}

fn taunted(s: &State) -> bool {
    has(&s.side_two, Volatile::TAUNT)
}

#[test]
fn taunt_is_counted_by_the_ends_of_turns() {
    // how many ends of turns it lasts: the target has yet to move, has moved, has just come in
    for (faster, comes_in, lasts) in [(true, false, 3), (false, false, 4), (true, true, 3)] {
        let mut state = battle(
            [Choices::TAUNT, Choices::SPLASH],
            [Choices::TACKLE, Choices::TACKLE],
        );
        if !faster {
            state.side_one.get_active().speed = 1;
        }
        let mut states = play(from(state), M0, if comes_in { OUT } else { M0 });
        for _ in 1..lasts {
            close(chance(&states, taunted), 100.0);
            states = play(states, M1, M0);
        }
        close(chance(&states, taunted), 0.0);
        for (_, s) in &states {
            assert_eq!(s.side_two.volatile_status_durations.taunt, 0);
        }
    }
}

#[test]
fn taunt_cannot_be_renewed_before_it_ends() {
    let mut state = battle(
        [Choices::TAUNT, Choices::SPLASH],
        [Choices::TACKLE, Choices::SPLASH],
    );
    state.side_one.get_active().speed = 1;
    state.side_two.volatile_statuses.insert(Volatile::TAUNT);
    state.side_two.volatile_status_durations.taunt = 2;
    close(chance(&play(from(state), M0, M0), taunted), 0.0);
}

#[test]
fn taunt_runs_on_a_turn_its_holder_recharges() {
    let mut state = battle(
        [Choices::SPLASH, Choices::SPLASH],
        [Choices::HYPERBEAM, Choices::SPLASH],
    );
    state.side_two.volatile_statuses.insert(Volatile::TAUNT);
    state.side_two.volatile_status_durations.taunt = 1;
    state
        .side_two
        .volatile_statuses
        .insert(Volatile::MUSTRECHARGE);
    for (_, s) in play(from(state), M0, NONE) {
        assert_eq!(s.side_two.volatile_status_durations.taunt, 2);
    }
}

#[test]
fn the_end_of_taunt_leaves_a_choice_lock() {
    let mut state = battle(
        [Choices::SPLASH, Choices::SPLASH],
        [Choices::TACKLE, Choices::EMBER],
    );
    state.side_two.get_active().item = Items::CHOICEBAND;
    state.side_two.volatile_statuses.insert(Volatile::TAUNT);
    state.side_two.volatile_status_durations.taunt = 2;
    let states = play(from(state), M0, M0);
    close(chance(&states, taunted), 0.0);
    for (_, s) in &states {
        assert!(!s.root_get_all_options().1.contains(&M1));
    }
}

#[test]
fn encore_cannot_be_renewed_before_it_ends() {
    let mut state = battle(
        [Choices::ENCORE, Choices::SPLASH],
        [Choices::TACKLE, Choices::SPLASH],
    );
    state.side_one.get_active().speed = 1;
    let encored = |s: &State| has(&s.side_two, Volatile::ENCORE);
    let mut states = play(from(state), M0, M0);
    for _ in 0..3 {
        close(chance(&states, encored), 100.0);
        states = play(states, M0, M0);
    }
    close(chance(&states, encored), 0.0);
    assert!(states[0].1.root_get_all_options().1.contains(&M1));
}

#[test]
fn a_taunted_move_is_not_the_last_one_used() {
    let mut state = battle(
        [Choices::TAUNT, Choices::ENCORE],
        [Choices::TACKLE, Choices::SPLASH],
    );
    state.side_two.last_used_move = LastUsedMove::Move(PokemonMoveIndex::M0);
    for (_, s) in play(from(state), M0, M1) {
        assert_eq!(
            s.side_two.last_used_move,
            LastUsedMove::Move(PokemonMoveIndex::M0)
        );
    }
}

#[test]
fn a_prankster_encore_stops_at_psychic_terrain() {
    let mut state = battle(
        [Choices::ENCORE, Choices::SPLASH],
        [Choices::TACKLE, Choices::SPLASH],
    );
    state.side_one.get_active().ability = Abilities::PRANKSTER;
    state.side_two.last_used_move = LastUsedMove::Move(PokemonMoveIndex::M0);
    for (terrain, expected) in [(Terrain::NONE, 100.0), (Terrain::PSYCHICTERRAIN, 0.0)] {
        state.terrain.terrain_type = terrain;
        state.terrain.turns_remaining = if terrain == Terrain::NONE { 0 } else { 5 };
        let states = play(from(state.clone()), M0, M0);
        close(
            chance(&states, |s| has(&s.side_two, Volatile::ENCORE)),
            expected,
        );
    }
}

#[test]
fn a_disable_sent_back_by_magic_bounce_lasts_a_turn_longer() {
    let mut state = battle(
        [Choices::DISABLE, Choices::SPLASH],
        [Choices::TACKLE, Choices::SPLASH],
    );
    state.side_two.get_active().ability = Abilities::MAGICBOUNCE;
    let states = play(from(state), M0, M0);
    for (_, s) in &states {
        assert!(has(&s.side_one, Volatile::DISABLE));
        // of five, the end of this turn is one
        assert_eq!(s.side_one.volatile_status_durations.disable, 4);
    }
}

fn locked(s: &State) -> bool {
    has(&s.side_one, Volatile::LOCKEDMOVE)
}
fn tired(s: &State) -> bool {
    has(&s.side_one, Volatile::CONFUSION)
}

/// After `turns` turns of Outrage that hit
fn raging(state: State, turns: usize) -> States {
    let mut states = from(state);
    for _ in 0..turns {
        states = play(states, M0, M0);
        states.retain(|(_, s)| locked(s));
    }
    let total: f32 = states.iter().map(|(c, _)| c).sum();
    states.iter_mut().for_each(|(c, _)| *c *= 100.0 / total);
    states
}

#[test]
fn outrage_stopped_by_protect_or_an_immune_target_ends() {
    let state = battle(
        [Choices::OUTRAGE, Choices::SPLASH],
        [Choices::SPLASH, Choices::PROTECT],
    );
    // on the second turn it was as likely to be the last, which tires its user, as not; the third is the last
    for (turns, tires) in [(1, 50.0), (2, 100.0)] {
        let states = play(raging(state.clone(), turns), M0, M1);
        close(chance(&states, locked), 0.0);
        close(chance(&states, tired), tires);
        for (_, s) in &states {
            assert_eq!(s.side_one.volatile_status_durations.lockedmove, 0);
            assert!(s.root_get_all_options().0.contains(&M1));
            assert!(s.root_get_all_options().0.contains(&OUT));
        }
        let mut faced = raging(state.clone(), turns);
        for (_, s) in &mut faced {
            let fairy = &mut s.side_two.pokemon[PokemonIndex::P1];
            fairy.types = (PokemonType::FAIRY, PokemonType::TYPELESS);
        }
        let states = play(faced, M0, OUT);
        close(chance(&states, locked), 0.0);
        close(chance(&states, tired), tires);
    }
}

#[test]
fn outrage_ends_when_its_user_cannot_move() {
    let state = battle(
        [Choices::OUTRAGE, Choices::SPLASH],
        [Choices::SPLASH, Choices::SPLASH],
    );
    for (turns, tires) in [(1, 50.0), (2, 100.0)] {
        let mut states = raging(state.clone(), turns);
        for (_, s) in &mut states {
            s.side_one.volatile_statuses.insert(Volatile::FLINCH);
        }
        let states = play(states, M0, M0);
        close(chance(&states, locked), 0.0);
        close(chance(&states, tired), tires);
        for (_, s) in &states {
            assert_eq!(s.side_one.volatile_status_durations.lockedmove, 0);
        }
    }
    // an eighth of the time it is fully paralyzed, and else goes on for a third turn half the time
    let mut states = raging(state, 1);
    for (_, s) in &mut states {
        s.side_one.get_active().status = PokemonStatus::PARALYZE;
    }
    let states = play(states, M0, M0);
    close(chance(&states, locked), 87.5 / 2.0);
    close(chance(&states, tired), 50.0);
}

#[test]
fn outrage_ends_without_confusion_as_its_user_falls_asleep() {
    let mut state = battle(
        [Choices::OUTRAGE, Choices::SPLASH],
        [Choices::SPORE, Choices::SPLASH],
    );
    state.side_one.get_active().hp = 1000;
    let states = play(from(state), M0, M0);
    close(chance(&states, locked), 0.0);
    close(chance(&states, tired), 0.0);
}

#[test]
fn outrage_is_the_only_choice_while_it_lasts() {
    let mut state = battle(
        [Choices::OUTRAGE, Choices::SPLASH],
        [Choices::SPLASH, Choices::DISABLE],
    );
    state.side_one.get_active().id = PokemonName::GARCHOMP;
    state.side_one.get_active().item = Items::GARCHOMPITE;
    let mega = MoveChoice::MoveMega(PokemonMoveIndex::M0);
    assert!(state.root_get_all_options().0.contains(&mega));
    for (_, s) in raging(state.clone(), 1) {
        assert_eq!(s.root_get_all_options().0, vec![M0]);
    }
    // Disable on it does not free its user either
    for (_, s) in play(from(state), M0, M1) {
        assert!(has(&s.side_one, Volatile::DISABLE) && locked(&s));
        assert_eq!(s.root_get_all_options().0, vec![M0]);
        close(chance(&play(from(s), M0, M0), locked), 0.0);
    }
}

#[test]
fn a_tired_user_is_not_confused_under_own_tempo_or_on_misty_terrain() {
    let state = battle(
        [Choices::OUTRAGE, Choices::SPLASH],
        [Choices::SPLASH, Choices::SPLASH],
    );
    let mut own_tempo = state.clone();
    own_tempo.side_one.get_active().ability = Abilities::OWNTEMPO;
    let mut misty = state;
    misty.terrain.terrain_type = Terrain::MISTYTERRAIN;
    misty.terrain.turns_remaining = 5;
    for state in [own_tempo, misty] {
        let states = play(raging(state, 2), M0, M0);
        close(chance(&states, locked), 0.0);
        close(chance(&states, tired), 0.0);
    }
}

#[test]
fn a_confusion_ends_before_the_move_it_no_longer_touches() {
    let mut state = battle(
        [Choices::TACKLE, Choices::SPLASH],
        [Choices::SPLASH, Choices::SPLASH],
    );
    state.side_one.volatile_statuses.insert(Volatile::CONFUSION);
    state.side_one.volatile_status_durations.confusion = 4;
    // it can touch no fifth move, so its holder never hits itself
    for (_, s) in play(from(state.clone()), M0, M0) {
        assert!(!tired(&s));
        assert_eq!(s.side_one.volatile_status_durations.confusion, 0);
        assert_eq!(s.side_one.get_active_immutable().hp, 1000);
    }
    // after one, a quarter of the confusions are over; a third of the rest hits its holder
    state.side_one.volatile_status_durations.confusion = 1;
    let states = play(from(state.clone()), M0, M0);
    close(chance(&states, tired), 75.0);
    let hurt = |s: &State| s.side_one.get_active_immutable().hp < 1000;
    close(chance(&states, hurt), 25.0);
    // one that sleeps through its turn does not come to it
    state.side_one.get_active().status = PokemonStatus::SLEEP;
    for (_, s) in play(from(state), M0, M0) {
        assert!(tired(&s));
        assert_eq!(s.side_one.volatile_status_durations.confusion, 1);
    }
}

#[test]
fn paralysis_stops_only_a_move_confusion_has_let_through() {
    let mut state = battle(
        [Choices::TACKLE, Choices::SPLASH],
        [Choices::SPLASH, Choices::SPLASH],
    );
    state.side_one.volatile_statuses.insert(Volatile::CONFUSION);
    state.side_one.get_active().status = PokemonStatus::PARALYZE;
    let states = play(from(state), M0, M0);
    let hurt = |s: &State| s.side_one.get_active_immutable().hp < 1000;
    let hit = |s: &State| s.side_two.get_active_immutable().hp < 1000;
    close(chance(&states, hurt), 100.0 / 3.0);
    close(chance(&states, hit), 200.0 / 3.0 * 0.875);
    for (_, s) in &states {
        assert_eq!(s.side_one.volatile_status_durations.confusion, 1);
    }
}

#[test]
fn a_first_turn_slept_or_flinched_through_uses_up_fake_out() {
    let state = battle(
        [Choices::SPLASH, Choices::SPLASH],
        [Choices::FAKEOUT, Choices::TACKLE],
    );
    assert!(state.root_get_all_options().1.contains(&M0));
    for stopped in 0..4 {
        let mut state = state.clone();
        match stopped {
            0 => state.side_two.get_active().status = PokemonStatus::SLEEP,
            1 => state.side_two.volatile_statuses.insert(Volatile::FLINCH),
            2 => state.side_two.get_active().status = PokemonStatus::PARALYZE,
            _ => {}
        };
        for (_, s) in play(from(state), M0, M1) {
            assert!(!s.root_get_all_options().1.contains(&M0));
        }
    }
}

#[test]
fn a_flinch_does_not_stop_the_count_of_sleep() {
    let mut state = battle(
        [Choices::SPLASH, Choices::SPLASH],
        [Choices::TACKLE, Choices::SPLASH],
    );
    state.side_two.get_active().status = PokemonStatus::SLEEP;
    state.side_two.volatile_statuses.insert(Volatile::FLINCH);
    for (_, s) in play(from(state.clone()), M0, M0) {
        assert_eq!(s.side_two.get_active_immutable().sleep_turns, 1);
    }
    // it wakes, and then flinches
    state.side_two.get_active().sleep_turns = 2;
    for (_, s) in play(from(state), M0, M0) {
        assert_eq!(
            s.side_two.get_active_immutable().status,
            PokemonStatus::NONE
        );
        assert_eq!(s.side_one.get_active_immutable().hp, 1000);
    }
}

#[test]
fn throat_chop_is_not_over_as_a_u_turn_asks_for_its_replacement() {
    let mut state = battle(
        [Choices::SPLASH, Choices::SPLASH],
        [Choices::UTURN, Choices::SPLASH],
    );
    state
        .side_one
        .volatile_statuses
        .insert(Volatile::THROATCHOP);
    state.side_one.volatile_status_durations.throatchop = 1;
    let chopped = |s: &State| has(&s.side_one, Volatile::THROATCHOP);
    let states = play(from(state), M0, M0);
    close(chance(&states, chopped), 100.0);
    let states = play(states, NONE, OUT);
    close(chance(&states, chopped), 0.0);
}

#[test]
fn perish_song_does_not_reach_good_as_gold_but_reaches_its_singer() {
    for (singer, listener, sung, heard) in [
        (Abilities::NONE, Abilities::NONE, true, true),
        (Abilities::NONE, Abilities::GOODASGOLD, true, false),
        (Abilities::NONE, Abilities::SOUNDPROOF, true, false),
        (Abilities::GOODASGOLD, Abilities::NONE, true, true),
        (Abilities::SOUNDPROOF, Abilities::NONE, true, true),
    ] {
        let mut state = battle(
            [Choices::PERISHSONG, Choices::SPLASH],
            [Choices::SPLASH, Choices::SPLASH],
        );
        state.side_one.get_active().ability = singer;
        state.side_two.get_active().ability = listener;
        for (_, s) in play(from(state), M0, M0) {
            assert_eq!(has(&s.side_one, Volatile::PERISH3), sung);
            assert_eq!(has(&s.side_two, Volatile::PERISH3), heard);
        }
    }
}

#[test]
fn leech_seed_takes_its_target_before_poison_heal() {
    let mut state = battle(
        [Choices::SPLASH, Choices::SPLASH],
        [Choices::SPLASH, Choices::SPLASH],
    );
    state.side_two.volatile_statuses.insert(Volatile::LEECHSEED);
    let gliscor = state.side_two.get_active();
    gliscor.ability = Abilities::POISONHEAL;
    gliscor.status = PokemonStatus::TOXIC;
    gliscor.hp = 100;
    for (_, s) in play(from(state), M0, M0) {
        assert_eq!(s.side_two.get_active_immutable().hp, 0);
    }
}

#[test]
fn a_move_charges_behind_protect() {
    let state = battle(
        [Choices::SPLASH, Choices::PROTECT],
        [Choices::SOLARBEAM, Choices::SPLASH],
    );
    for (_, s) in play(from(state), M1, M0) {
        assert!(has(&s.side_two, Volatile::SOLARBEAM));
    }
}

#[test]
fn encore_fails_on_a_move_with_no_pp_left() {
    let mut state = battle(
        [Choices::ENCORE, Choices::SPLASH],
        [Choices::TACKLE, Choices::SPLASH],
    );
    state.side_two.last_used_move = LastUsedMove::Move(PokemonMoveIndex::M0);
    state.side_two.get_active().moves.m0.pp = 0;
    for (_, s) in play(from(state), M0, M1) {
        assert!(!has(&s.side_two, Volatile::ENCORE));
        assert_eq!(
            s.side_two.last_used_move,
            LastUsedMove::Move(PokemonMoveIndex::M1)
        );
    }
}

#[test]
fn yawn_fails_on_a_burnt_pokemon_with_leaf_guard() {
    let mut state = battle(
        [Choices::YAWN, Choices::SPLASH],
        [Choices::SPLASH, Choices::SPLASH],
    );
    state.side_two.get_active().ability = Abilities::LEAFGUARD;
    state.side_two.get_active().status = PokemonStatus::BURN;
    for (_, s) in play(from(state), M0, M0) {
        assert!(!has(&s.side_two, Volatile::YAWN));
    }
}

#[test]
fn a_confused_pokemon_hits_itself_with_the_average_roll_burnt_or_not() {
    let mut state = battle(
        [Choices::SPLASH, Choices::SPLASH],
        [Choices::SPLASH, Choices::SPLASH],
    );
    state.side_one.volatile_statuses.insert(Volatile::CONFUSION);
    let hit_itself = |state: State| {
        let hp = |s: &State| s.side_one.get_active_immutable().hp;
        play(from(state), M0, M0)
            .iter()
            .map(|(_, s)| 1000 - hp(s))
            .max()
            .unwrap()
    };
    // level 100, attack and defense equal: 35 at the top roll
    assert_eq!(hit_itself(state.clone()), 32);
    state.side_one.get_active().status = PokemonStatus::BURN;
    // and a sixteenth of its HP for the burn
    assert_eq!(hit_itself(state), 32 + 62);
}

#[test]
fn what_lasts_until_its_user_moves_again_ends_with_a_move_that_is_stopped() {
    let mut state = battle(
        [Choices::SPLASH, Choices::MEMENTO],
        [Choices::TACKLE, Choices::SPLASH],
    );
    for volatile in [Volatile::GLAIVERUSH, Volatile::DESTINYBOND] {
        state.side_two.volatile_statuses.insert(volatile);
    }
    let left = |s: &State| {
        (
            has(&s.side_two, Volatile::GLAIVERUSH),
            has(&s.side_two, Volatile::DESTINYBOND),
        )
    };
    // its target has fainted
    for (_, s) in play(from(state.clone()), M1, M0) {
        assert_eq!(left(&s), (false, false));
    }
    // it flinched: Showdown's MoveAborted ends Destiny Bond too
    state.side_two.volatile_statuses.insert(Volatile::FLINCH);
    for (_, s) in play(from(state), M0, M0) {
        assert_eq!(left(&s), (false, false));
    }
}

#[test]
fn avalanche_is_not_doubled_against_the_replacement_of_what_hit_its_user() {
    let state = battle(
        [Choices::UTURN, Choices::SPLASH],
        [Choices::AVALANCHE, Choices::SPLASH],
    );
    let hit = |s: &State| 1000 - s.side_one.pokemon[PokemonIndex::P1].hp;
    let mut plain = state.clone();
    plain.side_one.active_index = PokemonIndex::P1;
    let plain = hit(&play(from(plain), M1, M0)[0].1);
    let states = play(play(from(state), M0, M0), OUT, M0);
    for (_, s) in &states {
        assert_eq!(hit(s), plain);
    }
}

#[test]
fn a_fainted_magic_bounce_sends_nothing_back() {
    let mut state = battle(
        [Choices::MEMENTO, Choices::SPLASH],
        [Choices::YAWN, Choices::TAUNT],
    );
    state.side_one.get_active().ability = Abilities::MAGICBOUNCE;
    for theirs in [M0, M1] {
        for (_, s) in play(from(state.clone()), M0, theirs) {
            assert_eq!(s.side_one.get_active_immutable().hp, 0);
            assert!(s.side_two.volatile_statuses.is_empty());
        }
    }
}

#[test]
fn magic_bounce_on_a_dark_type_sends_back_a_prankster_taunt() {
    let mut state = battle(
        [Choices::TAUNT, Choices::SPLASH],
        [Choices::TACKLE, Choices::SPLASH],
    );
    state.side_one.get_active().ability = Abilities::PRANKSTER;
    state.side_two.get_active().types = (PokemonType::DARK, PokemonType::TYPELESS);
    for (ability, sent_back) in [(Abilities::NONE, false), (Abilities::MAGICBOUNCE, true)] {
        state.side_two.get_active().ability = ability;
        for (_, s) in play(from(state.clone()), M0, M0) {
            assert!(!taunted(&s));
            assert_eq!(has(&s.side_one, Volatile::TAUNT), sent_back);
        }
    }
}

#[test]
fn a_move_encore_puts_in_place_of_the_chosen_one_still_comes_second() {
    let mut state = battle(
        [Choices::ENCORE, Choices::SPLASH],
        [Choices::TACKLE, Choices::TAUNT],
    );
    state.side_two.last_used_move = LastUsedMove::Move(PokemonMoveIndex::M1);
    for (_, s) in play(from(state), M0, M0) {
        assert!(has(&s.side_one, Volatile::TAUNT));
        // on one that has moved, this turn's end does not count
        assert_eq!(s.side_one.volatile_status_durations.taunt, 0);
    }
}

#[test]
fn heal_block_from_psychic_noise_lasts_two_ends_of_turns_and_takes_healing_moves_away() {
    let state = battle(
        [Choices::PSYCHICNOISE, Choices::SPLASH],
        [Choices::RECOVER, Choices::SPLASH],
    );
    let blocked = |s: &State| has(&s.side_two, Volatile::HEALBLOCK);
    let states = play(from(state), M0, M1);
    close(chance(&states, blocked), 100.0);
    for (_, s) in &states {
        assert!(!s.root_get_all_options().1.contains(&M0));
    }
    // hit again on its last turn, it is not renewed
    for (_, s) in play(states, M0, M1) {
        assert!(!blocked(&s));
        assert_eq!(s.side_two.volatile_status_durations.healblock, 0);
        assert!(s.root_get_all_options().1.contains(&M0));
    }
}

#[test]
fn torment_takes_away_the_last_move_used() {
    let state = battle(
        [Choices::TORMENT, Choices::SPLASH],
        [Choices::TACKLE, Choices::SPLASH],
    );
    let mut states = play(from(state), M0, M0);
    for (used, other) in [(M0, M1), (M1, M0)] {
        for (_, s) in &states {
            let options = s.root_get_all_options().1;
            assert!(!options.contains(&used) && options.contains(&other));
        }
        states = play(states, M1, other);
    }
}

#[test]
fn safeguard_and_mist_last_five_turns() {
    let mut state = battle(
        [Choices::SPLASH, Choices::SPLASH],
        [Choices::SAFEGUARD, Choices::SPLASH],
    );
    state.side_two.side_conditions.mist = 5;
    let mut states = play(from(state), M0, M0);
    for left in [4, 3, 2, 1, 0] {
        for (_, s) in &states {
            let conditions = &s.side_two.side_conditions;
            assert_eq!((conditions.safeguard, conditions.mist), (left, left));
        }
        states = play(states, M0, M1);
    }
}

#[test]
fn what_keeps_a_confusion_and_a_stat_drop_off() {
    let mut state = battle(
        [Choices::CONFUSERAY, Choices::GROWL],
        [Choices::SPLASH, Choices::SPLASH],
    );
    let confused = |s: &State| has(&s.side_two, Volatile::CONFUSION);
    close(chance(&play(from(state.clone()), M0, M0), confused), 100.0);
    let mut own_tempo = state.clone();
    own_tempo.side_two.get_active().ability = Abilities::OWNTEMPO;
    let mut misty = state.clone();
    misty.terrain.terrain_type = Terrain::MISTYTERRAIN;
    misty.terrain.turns_remaining = 5;
    let mut safe = state.clone();
    safe.side_two.side_conditions.safeguard = 5;
    for state in [own_tempo, misty, safe] {
        close(chance(&play(from(state), M0, M0), confused), 0.0);
    }
    state.side_two.side_conditions.mist = 5;
    for (_, s) in play(from(state), M1, M0) {
        assert_eq!(s.side_two.attack_boost, 0);
    }
}

#[test]
fn parting_shot_lowers_stats_through_a_substitute() {
    let mut state = battle(
        [Choices::PARTINGSHOT, Choices::CHARM],
        [Choices::SPLASH, Choices::SPLASH],
    );
    state
        .side_two
        .volatile_statuses
        .insert(Volatile::SUBSTITUTE);
    state.side_two.substitute_health = 250;
    for (choice, lowered) in [(M0, -1), (M1, 0)] {
        for (_, s) in play(from(state.clone()), choice, M0) {
            assert_eq!(s.side_two.attack_boost, lowered);
            assert!(has(&s.side_two, Volatile::SUBSTITUTE));
        }
    }
}

#[test]
fn toxic_takes_a_rounded_down_sixteenth_each_time_it_has_run() {
    let mut state = battle(
        [Choices::SPLASH, Choices::SPLASH],
        [Choices::SPLASH, Choices::SPLASH],
    );
    let pkmn = state.side_two.get_active();
    pkmn.status = PokemonStatus::TOXIC;
    pkmn.maxhp = 175;
    pkmn.hp = 175;
    state.side_two.side_conditions.toxic_count = 5;
    for (_, s) in play(from(state), M0, M0) {
        assert_eq!(s.side_two.get_active_immutable().hp, 175 - 10 * 6);
    }
}

#[test]
fn grassy_terrain_does_not_heal_one_out_of_reach() {
    let mut state = battle(
        [Choices::PHANTOMFORCE, Choices::SPLASH],
        [Choices::SPLASH, Choices::SPLASH],
    );
    state.terrain.terrain_type = Terrain::GRASSYTERRAIN;
    state.terrain.turns_remaining = 5;
    state.side_one.get_active().hp = 500;
    for (choice, hp) in [(M0, 500), (M1, 562)] {
        for (_, s) in play(from(state.clone()), choice, M0) {
            assert_eq!(s.side_one.get_active_immutable().hp, hp);
        }
    }
}

#[test]
fn a_stat_that_rose_as_the_leads_came_in_counts_for_alluring_voice_on_the_first_turn_only() {
    use poke_engine::engine::generate_instructions::generate_instructions_for_bss_team_preview;
    let mut state = battle(
        [Choices::ALLURINGVOICE, Choices::SPLASH],
        [Choices::SPLASH, Choices::SPLASH],
    );
    state.side_two.get_active().ability = Abilities::DOWNLOAD;
    let picked = (PokemonIndex::P0, PokemonIndex::P1, PokemonIndex::P2);
    state.team_preview = true;
    let before = state.serialize();
    let came_in = generate_instructions_for_bss_team_preview(&mut state, picked, picked);
    assert_eq!(before, state.serialize());
    state.apply_instructions(&came_in[0].instruction_list);
    let confused = |s: &State| has(&s.side_two, Volatile::CONFUSION);
    close(chance(&play(from(state.clone()), M0, M0), confused), 100.0);
    let states = play(from(state), M1, M0);
    close(chance(&play(states, M0, M0), confused), 0.0);
}
