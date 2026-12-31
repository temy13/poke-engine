#![cfg(feature = "champions")]
//! Rules that went wrong only in whole battles, found by poke-ai/scripts/engine_parity/lockstep.py
//! (temy13/poke#138). Each follows Showdown's Champions rules.

use poke_engine::choices::{Choices, MOVES};
use poke_engine::engine::abilities::Abilities;
use poke_engine::engine::damage_calc::{calculate_damage, DamageRolls};
use poke_engine::engine::generate_instructions::{
    expected_damage, generate_instructions_for_bss_team_preview,
    generate_instructions_from_move_pair,
};
use poke_engine::engine::items::Items;
use poke_engine::engine::state::{MoveChoice, PokemonVolatileStatus, Terrain, Weather};
use poke_engine::instruction::Instruction;
use poke_engine::pokemon::PokemonName;
use poke_engine::state::{
    Gender, LastUsedMove, Pokemon, PokemonIndex, PokemonMoveIndex, PokemonStatus, PokemonType,
    Side, SideReference, State,
};

const M0: MoveChoice = MoveChoice::Move(PokemonMoveIndex::M0);
const M1: MoveChoice = MoveChoice::Move(PokemonMoveIndex::M1);
const M2: MoveChoice = MoveChoice::Move(PokemonMoveIndex::M2);
const OUT: MoveChoice = MoveChoice::Switch(PokemonIndex::P1);
const WAIT: MoveChoice = MoveChoice::None;
const SLOTS: [PokemonMoveIndex; 4] = [
    PokemonMoveIndex::M0,
    PokemonMoveIndex::M1,
    PokemonMoveIndex::M2,
    PokemonMoveIndex::M3,
];

/// Everyone has 1000 HP; the actives know these moves and nothing else, side one's is the faster
fn battle(one: &[Choices], two: &[Choices]) -> State {
    let mut state = State::default();
    for (side, moves) in [(&mut state.side_one, one), (&mut state.side_two, two)] {
        for pokemon in side.pokemon.pkmn.iter_mut() {
            pokemon.hp = 1000;
            pokemon.maxhp = 1000;
            pokemon.replace_move(PokemonMoveIndex::M0, Choices::TACKLE);
        }
        let active = side.get_active();
        for (i, slot) in SLOTS.iter().enumerate() {
            active.replace_move(*slot, moves.get(i).copied().unwrap_or(Choices::NONE));
            active.moves[slot].disabled = i >= moves.len();
            active.moves[slot].pp = 16;
        }
    }
    state.side_one.get_active().speed = 200;
    state.set_conditional_mechanics();
    state
}

/// The outcomes as near the root of a search, where a hit's rolls are told apart
fn outcomes_by_roll(state: &mut State, one: MoveChoice, two: MoveChoice) -> Vec<(f32, State)> {
    generate_instructions_from_move_pair(state, &one, &two, true)
        .iter()
        .map(|b| {
            let mut after = state.clone();
            after.apply_instructions(&b.instruction_list);
            (b.percentage, after)
        })
        .collect()
}

/// The outcomes, checking that generating them leaves the state as it was
fn outcomes(state: &mut State, one: MoveChoice, two: MoveChoice) -> Vec<(f32, State)> {
    let before = format!("{:?}", state);
    let branches = generate_instructions_from_move_pair(state, &one, &two, false);
    assert_eq!(before, format!("{:?}", state));
    let all: f32 = branches.iter().map(|b| b.percentage).sum();
    assert!((all - 100.0).abs() < 0.1, "{}", all);
    branches
        .iter()
        .map(|b| {
            let mut after = state.clone();
            after.apply_instructions(&b.instruction_list);
            (b.percentage, after)
        })
        .collect()
}

/// Plays the likeliest outcome
fn play(state: &mut State, one: MoveChoice, two: MoveChoice) {
    let after = outcomes(state, one, two);
    *state = after
        .into_iter()
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap()
        .1;
}

fn chance(outcomes: &[(f32, State)], holds: impl Fn(&State) -> bool) -> f32 {
    outcomes.iter().filter(|o| holds(&o.1)).map(|o| o.0).sum()
}

fn has(side: &Side, volatile_status: PokemonVolatileStatus) -> bool {
    side.volatile_statuses.contains(&volatile_status)
}

fn alone(side: &mut Side) {
    for pokemon in &mut side.pokemon.pkmn[1..] {
        pokemon.hp = 0;
    }
}

fn pp(pokemon: &Pokemon, slot: PokemonMoveIndex) -> i8 {
    pokemon.moves[&slot].pp
}

fn hp(side: &Side) -> i16 {
    side.get_active_immutable().hp
}

// ---- Struggle

#[test]
fn test_struggle_is_offered_when_no_move_can_be_chosen() {
    let mut state = battle(&[Choices::TACKLE], &[Choices::TACKLE]);
    state.side_one.get_active().moves[&PokemonMoveIndex::M0].pp = 0;
    let (one, two) = state.root_get_all_options();
    assert_eq!(one[0], MoveChoice::Struggle);
    assert_eq!(one.len(), 6); // and the five switches
    assert!(!two.contains(&MoveChoice::Struggle));
    state.side_one.force_trapped = true;
    assert_eq!(state.root_get_all_options().0, vec![MoveChoice::Struggle]);
    // Taunt on status moves only
    let mut state = battle(&[Choices::SPLASH], &[Choices::TACKLE]);
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::TAUNT);
    assert_eq!(state.root_get_all_options().0[0], MoveChoice::Struggle);
}

#[test]
fn test_struggle_costs_a_quarter_of_max_hp_and_hits_a_ghost() {
    for ability in [Abilities::NONE, Abilities::MAGICGUARD, Abilities::ROCKHEAD] {
        let mut state = battle(&[Choices::TACKLE], &[Choices::SPLASH]);
        state.side_one.get_active().ability = ability;
        state.side_one.get_active().maxhp = 998; // 249.5 is rounded up
        state.side_one.get_active().hp = 998;
        state.side_two.get_active().types = (PokemonType::GHOST, PokemonType::TYPELESS);
        play(&mut state, MoveChoice::Struggle, M0);
        assert_eq!(hp(&state.side_one), 998 - 250);
        assert!(hp(&state.side_two) < 1000);
        assert_eq!(pp(state.side_one.get_active(), PokemonMoveIndex::M0), 16);
    }
}

#[test]
fn test_struggle_locks_nothing_and_can_be_named() {
    let mut state = battle(&[Choices::TACKLE, Choices::SPLASH], &[Choices::SPLASH]);
    state.side_one.get_active().item = Items::CHOICEBAND;
    assert_eq!(
        MoveChoice::from_string("struggle", &state.side_one),
        Some(MoveChoice::Struggle)
    );
    assert_eq!(MoveChoice::Struggle.to_string(&state.side_one), "struggle");
    play(&mut state, MoveChoice::Struggle, M0);
    assert!(!state.side_one.get_active().moves[&PokemonMoveIndex::M0].disabled);
    assert!(!state.side_one.get_active().moves[&PokemonMoveIndex::M1].disabled);
}

#[test]
fn test_encore_and_disable_do_not_take_struggle() {
    for (binds, taken) in [
        (Choices::ENCORE, PokemonVolatileStatus::ENCORE),
        (Choices::DISABLE, PokemonVolatileStatus::DISABLE),
    ] {
        let mut state = battle(
            &[Choices::TACKLE, Choices::TACKLE],
            &[binds, Choices::SPLASH],
        );
        play(&mut state, M0, M1);
        play(&mut state, MoveChoice::Struggle, M0);
        assert!(!has(&state.side_one, taken), "{:?}", binds);
        play(&mut state, M0, M0);
        assert!(has(&state.side_one, taken), "{:?}", binds);
    }
}

#[test]
fn test_struggle_can_be_the_move_still_to_come_after_a_u_turn() {
    let mut state = battle(&[Choices::UTURN], &[Choices::TACKLE]);
    play(&mut state, M0, MoveChoice::Struggle);
    let (one, two) = state.root_get_all_options();
    assert!(one.contains(&OUT));
    assert_eq!(two, vec![MoveChoice::Struggle]);
    play(&mut state, OUT, MoveChoice::Struggle);
    assert!(hp(&state.side_one) < 1000);
}

// ---- PP

#[test]
fn test_every_move_used_costs_its_pp() {
    let mut state = battle(
        &[Choices::TACKLE],
        &[Choices::STEALTHROCK, Choices::STICKYWEB],
    );
    state.side_one.get_active().ability = Abilities::PRESSURE;
    play(&mut state, M0, M0);
    assert_eq!(pp(state.side_one.get_active(), PokemonMoveIndex::M0), 15);
    // Pressure takes a second one from Stealth Rock but not from Sticky Web
    assert_eq!(pp(state.side_two.get_active(), PokemonMoveIndex::M0), 14);
    play(&mut state, M0, M1);
    assert_eq!(pp(state.side_two.get_active(), PokemonMoveIndex::M1), 15);
}

#[test]
fn test_the_second_turn_of_a_move_costs_no_pp() {
    let mut state = battle(&[Choices::SOLARBEAM], &[Choices::SPLASH]);
    play(&mut state, M0, M0);
    play(&mut state, M0, M0);
    assert!(hp(&state.side_two) < 1000);
    assert_eq!(pp(state.side_one.get_active(), PokemonMoveIndex::M0), 15);
    let mut state = battle(&[Choices::OUTRAGE], &[Choices::SPLASH]);
    play(&mut state, M0, M0);
    play(&mut state, M0, M0);
    assert_eq!(pp(state.side_one.get_active(), PokemonMoveIndex::M0), 15);
}

#[test]
fn test_encore_ends_when_its_move_runs_out() {
    let mut state = battle(
        &[Choices::TACKLE, Choices::TACKLE],
        &[Choices::ENCORE, Choices::SPLASH],
    );
    state.side_one.get_active().moves[&PokemonMoveIndex::M0].pp = 2;
    play(&mut state, M0, M0);
    assert!(has(&state.side_one, PokemonVolatileStatus::ENCORE));
    play(&mut state, M0, M1);
    assert!(!has(&state.side_one, PokemonVolatileStatus::ENCORE));
}

// ---- a move without a target

#[test]
fn test_a_move_that_finds_nobody_is_still_made() {
    // side one's Explosion takes itself before the other side moves
    let mut state = battle(&[Choices::EXPLOSION], &[Choices::TACKLE, Choices::SPLASH]);
    state.side_two.get_active().item = Items::CHOICEBAND;
    play(&mut state, M0, M0);
    assert_eq!(hp(&state.side_one), 0);
    let user = state.side_two.get_active();
    assert_eq!(pp(user, PokemonMoveIndex::M0), 15);
    assert!(user.moves[&PokemonMoveIndex::M1].disabled);
}

#[test]
fn test_a_solar_beam_charges_with_nobody_there_and_through_protect() {
    let mut state = battle(&[Choices::EXPLOSION], &[Choices::SOLARBEAM]);
    play(&mut state, M0, M0);
    assert!(has(&state.side_two, PokemonVolatileStatus::SOLARBEAM));
    let mut state = battle(&[Choices::PROTECT], &[Choices::SOLARBEAM]);
    play(&mut state, M0, M0);
    assert!(has(&state.side_two, PokemonVolatileStatus::SOLARBEAM));
}

#[test]
fn test_strength_sap_does_not_heal_from_a_fainted_target() {
    let mut state = battle(&[Choices::EXPLOSION], &[Choices::STRENGTHSAP]);
    state.side_two.get_active().hp = 500;
    state.side_two.get_active().types = (PokemonType::GHOST, PokemonType::TYPELESS);
    play(&mut state, M0, M0);
    assert_eq!(hp(&state.side_two), 500);
}

// ---- pivots

#[test]
fn test_a_u_turn_user_that_faints_does_not_switch() {
    for item in [Items::ROCKYHELMET, Items::NONE] {
        let mut state = battle(&[Choices::UTURN], &[Choices::TACKLE]);
        state.side_two.get_active().item = item;
        if item == Items::NONE {
            state.side_one.get_active().item = Items::LIFEORB;
        }
        state.side_one.get_active().hp = 1;
        play(&mut state, M0, M0);
        assert_eq!(hp(&state.side_one), 0);
        assert!(!state.side_one.force_switch);
        // the Tackle found nobody, and does not hit the replacement
        play(&mut state, OUT, WAIT);
        assert_eq!(hp(&state.side_one), 1000);
    }
}

#[test]
fn test_u_turn_into_an_eject_button_switches_both() {
    let mut state = battle(&[Choices::UTURN], &[Choices::TACKLE]);
    state.side_two.get_active().item = Items::EJECTBUTTON;
    play(&mut state, M0, M0);
    let (one, two) = state.root_get_all_options();
    assert!(one
        .iter()
        .chain(&two)
        .all(|o| matches!(o, MoveChoice::Switch(_))));
    play(&mut state, OUT, OUT);
    assert_eq!(state.side_one.active_index, PokemonIndex::P1);
    assert_eq!(state.side_two.active_index, PokemonIndex::P1);
    assert_eq!(hp(&state.side_one), 1000);
}

#[test]
fn test_a_bounced_parting_shot_switches_the_bouncer() {
    // Prankster into a Dark type: Magic Bounce answers before the immunity does
    let mut state = battle(&[Choices::PARTINGSHOT], &[Choices::TACKLE]);
    state.side_one.get_active().ability = Abilities::PRANKSTER;
    state.side_two.get_active().ability = Abilities::MAGICBOUNCE;
    state.side_two.get_active().types = (PokemonType::DARK, PokemonType::TYPELESS);
    play(&mut state, M0, M0);
    assert!(state.side_two.force_switch && !state.side_one.force_switch);
    assert_eq!(state.side_one.attack_boost, -1);
    assert_eq!(hp(&state.side_one), 1000);
}

#[test]
fn test_emergency_exit_answers_the_damage_at_the_end_of_the_turn() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    state.side_one.get_active().ability = Abilities::EMERGENCYEXIT;
    state.side_one.get_active().status = PokemonStatus::POISON;
    state.side_one.get_active().hp = 600;
    state.side_two.get_active().status = PokemonStatus::POISON;
    play(&mut state, M0, M0);
    assert!(state.side_one.force_switch);
    assert_eq!(state.root_get_all_options().1, vec![WAIT]);
    assert_eq!(hp(&state.side_two), 875);
    play(&mut state, OUT, WAIT);
    // the turn does not end a second time
    assert_eq!(hp(&state.side_two), 875);
    assert_eq!(state.side_one.active_index, PokemonIndex::P1);
}

// ---- Substitute

#[test]
fn test_what_goes_past_a_substitute() {
    let behind = |ability, attack| {
        let mut state = battle(&[attack], &[Choices::SPLASH]);
        state.side_one.get_active().ability = ability;
        state
            .side_two
            .volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);
        state.side_two.substitute_health = 250;
        play(&mut state, M0, M0);
        assert!(has(&state.side_two, PokemonVolatileStatus::SUBSTITUTE));
        state
    };
    let state = behind(Abilities::NONE, Choices::PARTINGSHOT);
    assert_eq!(
        (
            state.side_two.attack_boost,
            state.side_two.special_attack_boost
        ),
        (-1, -1)
    );
    for ability in [Abilities::INFILTRATOR, Abilities::STALWART] {
        assert!(hp(&behind(ability, Choices::TACKLE).side_two) < 1000);
        let poisoned = behind(ability, Choices::POISONPOWDER).side_two;
        assert_eq!(
            poisoned.get_active_immutable().status,
            PokemonStatus::POISON
        );
    }
    let state = behind(Abilities::NONE, Choices::POISONGAS);
    assert_eq!(
        state.side_two.get_active_immutable().status,
        PokemonStatus::NONE
    );
}

#[test]
fn test_strength_sap_fails_against_a_substitute() {
    let mut state = battle(&[Choices::STRENGTHSAP], &[Choices::SPLASH]);
    state.side_one.get_active().hp = 500;
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    state.side_two.substitute_health = 250;
    play(&mut state, M0, M0);
    assert_eq!((hp(&state.side_one), state.side_two.attack_boost), (500, 0));
}

#[test]
fn test_a_hit_on_a_substitute_pops_the_air_balloon() {
    let mut state = battle(&[Choices::TACKLE], &[Choices::SPLASH]);
    state.side_two.get_active().item = Items::AIRBALLOON;
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    state.side_two.substitute_health = 250;
    play(&mut state, M0, M0);
    assert_eq!(state.side_two.get_active().item, Items::NONE);
}

// ---- Protect

#[test]
fn test_protect_fails_with_nobody_left_to_act() {
    // the opponent switched
    let mut state = battle(&[Choices::PROTECT], &[Choices::SPLASH]);
    play(&mut state, M0, OUT);
    assert_eq!(state.side_one.side_conditions.protect, 0);
    // both protect: the slower one fails
    let mut state = battle(&[Choices::PROTECT], &[Choices::PROTECT]);
    play(&mut state, M0, M0);
    assert_eq!(state.side_one.side_conditions.protect, 1);
    assert_eq!(state.side_two.side_conditions.protect, 0);
}

#[test]
fn test_a_protect_that_was_broken_does_not_count() {
    let mut state = battle(
        &[Choices::PHANTOMFORCE],
        &[Choices::SPLASH, Choices::PROTECT],
    );
    state.side_two.get_active().types = (PokemonType::WATER, PokemonType::TYPELESS);
    play(&mut state, M0, M0);
    play(&mut state, M0, M1);
    assert!(hp(&state.side_two) < 1000);
    assert_eq!(state.side_two.side_conditions.protect, 0);
}

#[test]
fn test_kings_shield_lowers_attack_as_an_opponent_does() {
    let into_shield = |ability, attack| {
        let mut state = battle(&[Choices::KINGSSHIELD], &[attack]);
        state.side_two.get_active().ability = ability;
        play(&mut state, M0, M0);
        state.side_two.attack_boost
    };
    assert_eq!(into_shield(Abilities::NONE, Choices::TACKLE), -1);
    assert_eq!(into_shield(Abilities::CLEARBODY, Choices::TACKLE), 0);
    assert_eq!(into_shield(Abilities::DEFIANT, Choices::TACKLE), 1);
    // a Sucker Punch fails before it meets the shield
    assert_eq!(into_shield(Abilities::NONE, Choices::SUCKERPUNCH), 0);
}

// ---- stopped before the move

#[test]
fn test_a_flinch_does_not_stop_the_count_of_sleep() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    state.side_two.get_active().status = PokemonStatus::SLEEP;
    state.side_two.get_active().sleep_turns = 2; // wakes this turn
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::FLINCH);
    play(&mut state, M0, M0);
    assert_eq!(state.side_two.get_active().status, PokemonStatus::NONE);
    assert_eq!(pp(state.side_two.get_active(), PokemonMoveIndex::M0), 16);
}

#[test]
fn test_destiny_bond_ends_with_a_flinch() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    for volatile_status in [
        PokemonVolatileStatus::DESTINYBOND,
        PokemonVolatileStatus::FLINCH,
    ] {
        state.side_two.volatile_statuses.insert(volatile_status);
    }
    play(&mut state, M0, M0);
    assert!(!has(&state.side_two, PokemonVolatileStatus::DESTINYBOND));
}

#[test]
fn test_draining_does_not_save_from_destiny_bond() {
    let mut state = battle(&[Choices::DESTINYBOND], &[Choices::GIGADRAIN]);
    state.side_one.get_active().hp = 1;
    play(&mut state, M0, M0);
    assert_eq!((hp(&state.side_one), hp(&state.side_two)), (0, 0));
}

#[test]
fn test_temper_flare_doubles_after_a_failed_move() {
    let damage = |first: Choices, foe: Choices| {
        let mut state = battle(&[first, Choices::TEMPERFLARE], &[foe, Choices::SPLASH]);
        state.side_two.get_active().types = (PokemonType::GHOST, PokemonType::TYPELESS);
        play(&mut state, M0, M0);
        let before = hp(&state.side_two);
        play(&mut state, M1, M1);
        before - hp(&state.side_two)
    };
    let plain = damage(Choices::SWORDSDANCE, Choices::SPLASH);
    let after_a_hit = damage(Choices::FLAMEWHEEL, Choices::SPLASH);
    let after_a_failure = damage(Choices::TACKLE, Choices::SPLASH);
    assert!(plain > after_a_hit); // Swords Dance raised it
    assert!((after_a_failure - 2 * after_a_hit).abs() <= 2);
    // a Protect that stops it is no failure
    let mut state = battle(
        &[Choices::TACKLE, Choices::TEMPERFLARE],
        &[Choices::PROTECT],
    );
    play(&mut state, M0, M0);
    assert!(!has(&state.side_one, PokemonVolatileStatus::MOVEFAILED));
}

// ---- Choice items

#[test]
fn test_trick_ends_a_lock_even_with_disable_on() {
    let mut state = battle(&[Choices::TRICK], &[Choices::TACKLE, Choices::SPLASH]);
    state.side_one.get_active().item = Items::CHOICESPECS;
    let holder = state.side_two.get_active();
    holder.item = Items::CHOICESCARF;
    holder.moves[&PokemonMoveIndex::M0].disabled = true; // Disable's
    holder.moves[&PokemonMoveIndex::M1].disabled = true; // the lock's
    state.side_two.last_used_move = LastUsedMove::Move(PokemonMoveIndex::M0);
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::DISABLE);
    state.side_two.volatile_status_durations.disable = 4;
    play(&mut state, M0, MoveChoice::Struggle);
    let holder = state.side_two.get_active();
    assert_eq!(holder.item, Items::CHOICESPECS);
    assert!(holder.moves[&PokemonMoveIndex::M0].disabled);
    assert!(!holder.moves[&PokemonMoveIndex::M1].disabled);
}

#[test]
fn test_pickpocket_frees_the_lock_and_pays_no_life_orb() {
    let steal = |item| {
        let mut state = battle(&[Choices::TACKLE, Choices::SPLASH], &[Choices::SPLASH]);
        state.side_one.get_active().item = item;
        state.side_two.get_active().ability = Abilities::PICKPOCKET;
        play(&mut state, M0, M0);
        assert_eq!(state.side_two.get_active().item, item);
        state
    };
    let mut state = steal(Items::CHOICEBAND);
    assert!(!state.side_one.get_active().moves[&PokemonMoveIndex::M1].disabled);
    assert_eq!(hp(&steal(Items::LIFEORB).side_one), 1000);
}

#[test]
fn test_an_empty_slot_is_never_a_move() {
    let mut state = battle(&[Choices::TACKLE], &[Choices::SPLASH]);
    play(&mut state, OUT, M0);
    play(&mut state, MoveChoice::Switch(PokemonIndex::P0), M0);
    let moves = state.root_get_all_options().0;
    assert_eq!(
        moves
            .iter()
            .filter(|m| matches!(m, MoveChoice::Move(_)))
            .count(),
        1
    );
}

// ---- abilities

#[test]
fn test_protean_changes_type_anew_after_mega_evolution() {
    let mut state = battle(&[Choices::DARKPULSE, Choices::ICEBEAM], &[Choices::SPLASH]);
    let greninja = state.side_one.get_active();
    greninja.id = PokemonName::GRENINJA;
    greninja.item = Items::GRENINJITE;
    greninja.ability = Abilities::PROTEAN;
    greninja.base_ability = Abilities::PROTEAN;
    greninja.types = (PokemonType::WATER, PokemonType::DARK);
    greninja.base_types = greninja.types;
    play(&mut state, M0, M0);
    assert_eq!(state.side_one.get_active().types.0, PokemonType::DARK);
    play(&mut state, MoveChoice::MoveMega(PokemonMoveIndex::M1), M0);
    assert_eq!(state.side_one.get_active().types.0, PokemonType::ICE);
}

#[test]
fn test_protean_after_soak_and_not_for_a_failed_counter() {
    let mut state = battle(&[Choices::SOAK], &[Choices::TACKLE, Choices::COUNTER]);
    state.side_two.get_active().ability = Abilities::PROTEAN;
    state.side_two.get_active().types = (PokemonType::DARK, PokemonType::TYPELESS);
    play(&mut state, M0, M0);
    assert_eq!(state.side_two.get_active().types.0, PokemonType::NORMAL);
    let mut state = battle(&[Choices::SPLASH], &[Choices::COUNTER]);
    state.side_two.get_active().ability = Abilities::PROTEAN;
    state.side_two.get_active().types = (PokemonType::DARK, PokemonType::TYPELESS);
    play(&mut state, M0, M0);
    assert_eq!(state.side_two.get_active().types.0, PokemonType::DARK);
}

#[test]
fn test_trace_waits_for_an_ability_it_can_copy() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::TRACE;
    state.side_two.get_active().ability = Abilities::STANCECHANGE;
    state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::INTIMIDATE;
    play(&mut state, OUT, M0);
    assert_eq!(state.side_one.get_active().ability, Abilities::TRACE);
    play(&mut state, M0, OUT);
    assert_eq!(state.side_one.get_active().ability, Abilities::INTIMIDATE);
    assert_eq!(state.side_two.attack_boost, -1);
}

#[test]
fn test_mummy_leaves_disguise_and_the_like() {
    for (ability, after) in [
        (Abilities::DISGUISE, Abilities::DISGUISE),
        (Abilities::ZEROTOHERO, Abilities::ZEROTOHERO),
        (Abilities::GUTS, Abilities::MUMMY),
    ] {
        let mut state = battle(&[Choices::TACKLE], &[Choices::SPLASH]);
        state.side_one.get_active().ability = ability;
        state.side_two.get_active().ability = Abilities::MUMMY;
        play(&mut state, M0, M0);
        assert_eq!(state.side_one.get_active().ability, after);
    }
}

#[test]
fn test_battle_bond_works_once_and_not_for_the_last_knock_out() {
    let mut state = battle(&[Choices::TACKLE], &[Choices::SPLASH]);
    state.side_one.get_active().ability = Abilities::BATTLEBOND;
    state.side_one.get_active().base_ability = Abilities::BATTLEBOND;
    state.side_two.get_active().hp = 1;
    state.side_two.pokemon[PokemonIndex::P1].hp = 1;
    let mut last = state.clone();
    play(&mut state, M0, M0);
    assert_eq!(state.side_one.speed_boost, 1);
    play(&mut state, WAIT, OUT);
    play(&mut state, M0, M0);
    assert_eq!(hp(&state.side_two), 0);
    assert_eq!(state.side_one.speed_boost, 1);
    alone(&mut last.side_two);
    play(&mut last, M0, M0);
    assert_eq!(last.side_one.speed_boost, 0);
}

#[test]
fn test_marvel_scale_against_psyshock() {
    let damage = |attack, status| {
        let mut state = battle(&[attack], &[Choices::SPLASH]);
        state.side_two.get_active().ability = Abilities::MARVELSCALE;
        state.side_two.get_active().status = status;
        play(&mut state, M0, M0);
        1000 - hp(&state.side_two)
    };
    let (none, paralyzed) = (PokemonStatus::NONE, PokemonStatus::PARALYZE);
    assert!(damage(Choices::PSYSHOCK, paralyzed) < damage(Choices::PSYSHOCK, none));
    assert_eq!(
        damage(Choices::PSYCHIC, paralyzed),
        damage(Choices::PSYCHIC, none)
    );
}

#[test]
fn test_shadow_tag_does_not_trap_its_like() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    state.side_two.get_active().ability = Abilities::SHADOWTAG;
    assert!(!state.root_get_all_options().0.contains(&OUT));
    state.side_one.get_active().ability = Abilities::SHADOWTAG;
    assert!(state.root_get_all_options().0.contains(&OUT));
}

#[test]
fn test_strength_sap_bounced_heals_the_bouncer() {
    let mut state = battle(&[Choices::STRENGTHSAP], &[Choices::SPLASH]);
    state.side_two.get_active().ability = Abilities::MAGICBOUNCE;
    state.side_one.get_active().hp = 500;
    state.side_two.get_active().hp = 500;
    let attack = state.side_one.get_active().attack;
    play(&mut state, M0, M0);
    assert_eq!(hp(&state.side_one), 500);
    assert_eq!(hp(&state.side_two), 500 + attack);
    assert_eq!(state.side_one.attack_boost, -1);
}

#[test]
fn test_good_as_gold_stops_trick_but_not_haze() {
    let mut state = battle(&[Choices::TRICK, Choices::HAZE], &[Choices::SPLASH]);
    state.side_one.get_active().item = Items::LEFTOVERS;
    state.side_two.get_active().ability = Abilities::GOODASGOLD;
    state.side_two.attack_boost = -2;
    play(&mut state, M0, M0);
    assert_eq!(state.side_two.get_active().item, Items::NONE);
    play(&mut state, M1, M0);
    assert_eq!(state.side_two.attack_boost, 0);
}

#[test]
fn test_mold_breaker_and_clear_body() {
    let speed_after = |mine, theirs| {
        let mut state = battle(&[Choices::ICYWIND], &[Choices::SPLASH]);
        state.side_one.get_active().ability = mine;
        state.side_two.get_active().ability = theirs;
        play(&mut state, M0, M0);
        (
            state.side_two.speed_boost,
            state.side_two.get_active().ability,
        )
    };
    let clear_body = Abilities::CLEARBODY;
    assert_eq!(speed_after(Abilities::NONE, clear_body), (0, clear_body));
    assert_eq!(
        speed_after(Abilities::MOLDBREAKER, clear_body),
        (-1, clear_body)
    );
}

#[test]
fn test_gooey_meets_clear_body() {
    for (ability, stage) in [(Abilities::NONE, -1), (Abilities::CLEARBODY, 0)] {
        let mut state = battle(&[Choices::TACKLE], &[Choices::SPLASH]);
        state.side_one.get_active().ability = ability;
        state.side_two.get_active().ability = Abilities::GOOEY;
        play(&mut state, M0, M0);
        assert_eq!(state.side_one.speed_boost, stage);
    }
}

#[test]
fn test_download_has_nobody_to_read_after_a_knock_out() {
    let mut state = battle(&[Choices::UTURN], &[Choices::SPLASH]);
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::DOWNLOAD;
    state.side_two.get_active().hp = 1;
    play(&mut state, M0, M0);
    play(&mut state, OUT, WAIT);
    let boosts = (
        state.side_one.attack_boost,
        state.side_one.special_attack_boost,
    );
    assert_eq!(boosts, (0, 0));
}

#[test]
fn test_eelevate_goes_by_the_stats_without_stages() {
    let mut state = battle(&[Choices::TACKLE], &[Choices::SPLASH]);
    let user = state.side_one.get_active();
    user.ability = Abilities::EELEVATE;
    user.attack = 250;
    state.side_one.special_defense_boost = 6;
    state.side_two.get_active().hp = 1;
    play(&mut state, M0, M0);
    assert_eq!(state.side_one.attack_boost, 1);
}

#[test]
fn test_moody_raises_one_stat_and_lowers_another() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    state.side_one.get_active().ability = Abilities::MOODY;
    for near_the_root in [true, false] {
        let branches = generate_instructions_from_move_pair(&mut state, &M0, &M0, near_the_root);
        assert_eq!(branches.len(), 20);
        let after: Vec<(f32, State)> = branches
            .iter()
            .map(|b| {
                let mut after = state.clone();
                after.apply_instructions(&b.instruction_list);
                (b.percentage, after)
            })
            .collect();
        for stage in [
            (|s: &Side| s.attack_boost) as fn(&Side) -> i8,
            |s| s.special_defense_boost,
            |s| s.speed_boost,
        ] {
            assert!((chance(&after, |s| stage(&s.side_one) == 2) - 20.0).abs() < 0.1);
            assert!((chance(&after, |s| stage(&s.side_one) == -1) - 20.0).abs() < 0.1);
        }
    }
    // at the top nothing rises, and it still loses a stage
    for stage in [
        &mut state.side_one.attack_boost,
        &mut state.side_one.defense_boost,
        &mut state.side_one.special_attack_boost,
        &mut state.side_one.special_defense_boost,
        &mut state.side_one.speed_boost,
    ] {
        *stage = 6;
    }
    let after = outcomes(&mut state, M0, M0);
    assert!(
        (chance(&after, |s| s.side_one.attack_boost == 5) - 100.0).abs() < 0.1 || after.len() == 5
    );
    assert!(after.iter().all(|o| o.1.side_one.attack_boost >= 5));
}

#[test]
fn test_water_absorb_heals_once_from_a_move_of_many_hits() {
    let mut state = battle(&[Choices::WATERSHURIKEN], &[Choices::SPLASH]);
    state.side_two.get_active().ability = Abilities::WATERABSORB;
    state.side_two.get_active().hp = 100;
    for (_, after) in outcomes(&mut state, M0, M0) {
        assert_eq!(hp(&after.side_two), 350);
    }
}

#[test]
fn test_scrappy_breaks_disguise() {
    let mut state = battle(&[Choices::DRAINPUNCH], &[Choices::SPLASH]);
    state.side_one.get_active().ability = Abilities::SCRAPPY;
    let mimikyu = state.side_two.get_active();
    mimikyu.id = PokemonName::MIMIKYU;
    mimikyu.ability = Abilities::DISGUISE;
    mimikyu.types = (PokemonType::GHOST, PokemonType::FAIRY);
    mimikyu.base_types = mimikyu.types;
    play(&mut state, M0, M0);
    assert_eq!(state.side_two.get_active().id, PokemonName::MIMIKYUBUSTED);
    assert_eq!(hp(&state.side_two), 875);
}

#[test]
fn test_perish_song_and_good_as_gold() {
    let mut state = battle(&[Choices::PERISHSONG], &[Choices::SPLASH]);
    state.side_two.get_active().ability = Abilities::GOODASGOLD;
    play(&mut state, M0, M0);
    assert!(has(&state.side_one, PokemonVolatileStatus::PERISH3));
    assert!(!has(&state.side_two, PokemonVolatileStatus::PERISH3));
}

// ---- status, items and the end of the turn

#[test]
fn test_yawn_meets_a_berry_and_the_terrain() {
    for (item, terrain) in [
        (Items::CHESTOBERRY, Terrain::NONE),
        (Items::LUMBERRY, Terrain::NONE),
        (Items::LEFTOVERS, Terrain::ELECTRICTERRAIN),
    ] {
        let mut state = battle(&[Choices::YAWN, Choices::SPLASH], &[Choices::SPLASH]);
        state.side_two.get_active().item = item;
        play(&mut state, M0, M0);
        state.terrain.terrain_type = terrain;
        state.terrain.turns_remaining = 4;
        play(&mut state, M1, M0);
        let sleeper = state.side_two.get_active();
        assert_eq!(sleeper.status, PokemonStatus::NONE);
        assert_eq!(sleeper.item == Items::NONE, terrain == Terrain::NONE);
    }
}

#[test]
fn test_bad_poison_is_rounded_down_at_every_stage_and_counts_under_magic_guard() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    let hurt = state.side_two.get_active();
    hurt.status = PokemonStatus::TOXIC;
    hurt.maxhp = 175; // 10.9 a stage
    hurt.hp = 175;
    state.side_two.side_conditions.toxic_count = 5;
    play(&mut state, M0, M0);
    assert_eq!(hp(&state.side_two), 175 - 60);
    state.side_two.get_active().ability = Abilities::MAGICGUARD;
    play(&mut state, M0, M0);
    assert_eq!(hp(&state.side_two), 175 - 60);
    assert_eq!(state.side_two.side_conditions.toxic_count, 7);
}

#[test]
fn test_rest_leaves_no_count_of_bad_poison() {
    let mut state = battle(&[Choices::REST], &[Choices::SPLASH]);
    state.side_one.get_active().status = PokemonStatus::TOXIC;
    state.side_one.get_active().hp = 500;
    state.side_one.side_conditions.toxic_count = 3;
    play(&mut state, M0, M0);
    assert_eq!(state.side_one.side_conditions.toxic_count, 0);
}

#[test]
fn test_smack_down_brings_a_flier_to_the_ground() {
    for (types, ability) in [
        (
            (PokemonType::FLYING, PokemonType::TYPELESS),
            Abilities::NONE,
        ),
        (
            (PokemonType::NORMAL, PokemonType::TYPELESS),
            Abilities::LEVITATE,
        ),
    ] {
        let mut state = battle(
            &[Choices::SMACKDOWN, Choices::EARTHQUAKE],
            &[Choices::SPLASH],
        );
        state.side_two.get_active().types = types;
        state.side_two.get_active().ability = ability;
        play(&mut state, M1, M0);
        assert_eq!(hp(&state.side_two), 1000);
        play(&mut state, M0, M0);
        let before = hp(&state.side_two);
        play(&mut state, M1, M0);
        assert!(hp(&state.side_two) < before);
    }
}

#[test]
fn test_psychic_noise_lasts_to_the_end_of_the_next_turn() {
    let mut state = battle(
        &[Choices::PSYCHICNOISE, Choices::SPLASH],
        &[Choices::RECOVER, Choices::SPLASH],
    );
    state.side_two.get_active().ability = Abilities::POISONHEAL;
    state.side_two.get_active().status = PokemonStatus::POISON;
    play(&mut state, M0, M1);
    let hurt = hp(&state.side_two);
    assert!(!state.root_get_all_options().1.contains(&M0));
    play(&mut state, M1, M1);
    // no Poison Heal either
    assert_eq!(hp(&state.side_two), hurt);
    assert!(state.root_get_all_options().1.contains(&M0));
}

#[test]
fn test_a_mental_herb_throws_off_an_encore() {
    let mut state = battle(&[Choices::ENCORE, Choices::SPLASH], &[Choices::TACKLE]);
    state.side_two.get_active().item = Items::MENTALHERB;
    play(&mut state, M1, M0);
    play(&mut state, M0, M0);
    assert!(!has(&state.side_two, PokemonVolatileStatus::ENCORE));
    assert_eq!(state.side_two.get_active().item, Items::NONE);
}

#[test]
fn test_encore_and_the_psychic_terrain() {
    let mut state = battle(&[Choices::ENCORE, Choices::SPLASH], &[Choices::TACKLE]);
    state.side_one.get_active().ability = Abilities::PRANKSTER;
    play(&mut state, M1, M0);
    state.terrain.terrain_type = Terrain::PSYCHICTERRAIN;
    state.terrain.turns_remaining = 5;
    play(&mut state, M0, M0);
    assert!(!has(&state.side_two, PokemonVolatileStatus::ENCORE));
}

#[test]
fn test_soak_can_miss_and_a_mega_dries_again() {
    let mut state = battle(&[Choices::SOAK], &[Choices::SPLASH]);
    state.side_two.evasion_boost = 2;
    let soaked = |s: &State| s.side_two.get_active_immutable().types.0 == PokemonType::WATER;
    let after = outcomes(&mut state, M0, M0);
    assert!((chance(&after, soaked) - 60.0).abs() < 1.0);

    let mut state = battle(&[Choices::SOAK], &[Choices::SPLASH]);
    let mega = state.side_two.get_active();
    mega.id = PokemonName::AGGRONMEGA;
    mega.item = Items::AGGRONITE;
    mega.mega_evolved = true;
    mega.base_types = (PokemonType::STEEL, PokemonType::ROCK);
    mega.types = (PokemonType::STEEL, PokemonType::TYPELESS);
    play(&mut state, M0, M0);
    assert!(soaked(&state));
    play(&mut state, M0, OUT);
    assert_eq!(
        state.side_two.pokemon[PokemonIndex::P0].types,
        (PokemonType::STEEL, PokemonType::TYPELESS)
    );
}

#[test]
fn test_a_poison_type_absorbs_toxic_spikes_against_corrosion() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    state.side_one.get_active().ability = Abilities::CORROSION;
    state.side_two.pokemon[PokemonIndex::P1].types = (PokemonType::POISON, PokemonType::TYPELESS);
    state.side_two.side_conditions.toxic_spikes = 1;
    play(&mut state, M0, OUT);
    assert_eq!(state.side_two.side_conditions.toxic_spikes, 0);
    assert_eq!(state.side_two.get_active().status, PokemonStatus::NONE);
}

#[test]
fn test_the_faster_side_s_effects_come_first_at_the_end_of_the_turn() {
    // side two protects, and so moves first; side one is the faster and burns out first
    let mut state = battle(&[Choices::SPLASH], &[Choices::PROTECT]);
    for side in [&mut state.side_one, &mut state.side_two] {
        alone(side);
        side.get_active().hp = 1;
        side.get_active().status = PokemonStatus::POISON;
    }
    let branches = generate_instructions_from_move_pair(&mut state, &M0, &M0, false);
    let turn = &branches[0].instruction_list;
    state.apply_instructions(turn);
    assert_eq!((hp(&state.side_one), hp(&state.side_two)), (0, 0));
    assert_eq!(state.outcome_after(turn), -1.0);
}

#[test]
fn test_who_wins_when_both_last_pokemon_fall() {
    // the recoil comes after the knock-out: the attacker's side wins, whichever it is
    for one_attacks in [true, false] {
        let (attack, wait) = (vec![Choices::FLAREBLITZ], vec![Choices::SPLASH]);
        let mut state = if one_attacks {
            battle(&attack, &wait)
        } else {
            battle(&wait, &attack)
        };
        for side in [&mut state.side_one, &mut state.side_two] {
            alone(side);
            side.get_active().hp = 1;
        }
        let branches = generate_instructions_from_move_pair(&mut state, &M0, &M0, false);
        let turn = &branches[0].instruction_list;
        state.apply_instructions(turn);
        let after = format!("{:?}", state);
        assert_eq!(
            state.outcome_after(turn),
            if one_attacks { 1.0 } else { -1.0 }
        );
        assert_eq!(after, format!("{:?}", state));
    }
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    assert_eq!(state.outcome_after(&[]), 0.0);
}

#[test]
fn test_no_mega_evolution_in_the_middle_of_an_outrage() {
    let mut state = battle(&[Choices::OUTRAGE], &[Choices::SPLASH]);
    let user = state.side_one.get_active();
    user.id = PokemonName::GARCHOMP;
    user.item = Items::GARCHOMPITE;
    assert!(state
        .root_get_all_options()
        .0
        .contains(&MoveChoice::MoveMega(PokemonMoveIndex::M0)));
    play(&mut state, M0, M0);
    assert_eq!(state.root_get_all_options().0, vec![M0]);
}

#[test]
fn test_ditto_copies_moves_into_its_empty_slots_and_empties_them_again() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::TACKLE, Choices::SPLASH]);
    let ditto = &mut state.side_one.pokemon[PokemonIndex::P1];
    ditto.id = PokemonName::DITTO;
    ditto.ability = Abilities::IMPOSTER;
    ditto.base_ability = Abilities::IMPOSTER;
    ditto.replace_move(PokemonMoveIndex::M0, Choices::TRANSFORM);
    for slot in &SLOTS[1..] {
        ditto.replace_move(*slot, Choices::NONE);
        ditto.moves[slot].disabled = true;
    }
    play(&mut state, OUT, M1);
    let moves = |state: &State| {
        let options = state.root_get_all_options().0;
        options
            .iter()
            .filter(|m| matches!(m, MoveChoice::Move(_)))
            .count()
    };
    assert_eq!(moves(&state), 2);
    play(&mut state, MoveChoice::Switch(PokemonIndex::P0), M1);
    assert!(SLOTS[1..]
        .iter()
        .all(|s| state.side_one.pokemon[PokemonIndex::P1].moves[s].disabled));
}

#[test]
fn test_leads_come_in_by_their_speed_in_battle() {
    // a Choice Scarf counts: the slower-looking side two is first, and side one's Drizzle stays
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    state.side_one.get_active().ability = Abilities::DRIZZLE;
    state.side_two.get_active().ability = Abilities::DROUGHT;
    state.side_two.get_active().speed = 150;
    state.side_two.get_active().item = Items::CHOICESCARF;
    state.team_preview = true;
    let picks = (PokemonIndex::P0, PokemonIndex::P1, PokemonIndex::P2);
    let turn = generate_instructions_for_bss_team_preview(&mut state, picks, picks);
    let list: &Vec<Instruction> = &turn[0].instruction_list;
    state.apply_instructions(list);
    assert_eq!(state.weather.weather_type, Weather::RAIN);
}

#[test]
fn test_guts_ends_with_the_sleep_or_freeze_it_wakes_from() {
    let damage = |status, sleep_turns| {
        let mut state = battle(&[Choices::TACKLE], &[Choices::SPLASH]);
        let user = state.side_one.get_active();
        user.ability = Abilities::GUTS;
        user.status = status;
        user.sleep_turns = sleep_turns;
        play(&mut state, M0, M0);
        1000 - hp(&state.side_two)
    };
    let healthy = damage(PokemonStatus::NONE, 0);
    assert!(healthy > 0);
    assert_eq!(damage(PokemonStatus::SLEEP, 2), healthy);
    assert_eq!(damage(PokemonStatus::FREEZE, 2), healthy);
    assert!(damage(PokemonStatus::BURN, 0) > healthy);
}

#[test]
fn test_poison_heal_comes_after_a_leech_seed() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    let seeded = state.side_one.get_active();
    seeded.ability = Abilities::POISONHEAL;
    seeded.status = PokemonStatus::TOXIC;
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::LEECHSEED);
    play(&mut state, M0, M0);
    assert_eq!(hp(&state.side_one), 1000);
}

#[test]
fn test_a_rapid_spin_stopped_by_protect_clears_nothing() {
    for (answer, rocks) in [(Choices::PROTECT, 1), (Choices::SPLASH, 0)] {
        let mut state = battle(&[answer], &[Choices::RAPIDSPIN]);
        state.side_two.side_conditions.stealth_rock = 1;
        play(&mut state, M0, M0);
        assert_eq!(state.side_two.side_conditions.stealth_rock, rocks);
    }
}

#[test]
fn test_the_recoil_of_both_parental_bond_hits_comes_after_the_second() {
    let mut state = battle(&[Choices::DOUBLEEDGE], &[Choices::SPLASH]);
    state.side_one.get_active().ability = Abilities::PARENTALBOND;
    state.side_one.get_active().hp = 1;
    let mut healthy = state.clone();
    healthy.side_one.get_active().hp = 1000;
    play(&mut state, M0, M0);
    play(&mut healthy, M0, M0);
    assert_eq!(hp(&state.side_one), 0);
    // the user's recoil after the first would have kept the second back
    assert_eq!(hp(&state.side_two), hp(&healthy.side_two));
    let dealt = 1000 - hp(&healthy.side_two);
    assert_eq!(
        1000 - hp(&healthy.side_one),
        (dealt as f32 * 0.33).round() as i16
    );
}

#[test]
fn test_magic_bounce_soaks_the_one_who_soaked() {
    let mut state = battle(&[Choices::SOAK], &[Choices::SPLASH]);
    state.side_two.get_active().ability = Abilities::MAGICBOUNCE;
    play(&mut state, M0, M0);
    assert_eq!(state.side_one.get_active().types.0, PokemonType::WATER);
    assert_eq!(state.side_two.get_active().types.0, PokemonType::NORMAL);
}

#[test]
fn test_memento_into_a_substitute_costs_nothing() {
    let mut state = battle(&[Choices::MEMENTO], &[Choices::SPLASH]);
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    state.side_two.substitute_health = 250;
    play(&mut state, M0, M0);
    assert_eq!(
        (hp(&state.side_one), state.side_two.attack_boost),
        (1000, 0)
    );
}

#[test]
fn test_palafin_grows_heavier_as_a_hero() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    let palafin = state.side_one.get_active();
    palafin.id = PokemonName::PALAFIN;
    palafin.ability = Abilities::ZEROTOHERO;
    palafin.weight_kg = 60.2;
    play(&mut state, OUT, M0);
    let hero = &state.side_one.pokemon[PokemonIndex::P0];
    assert_eq!((hero.id, hero.weight_kg), (PokemonName::PALAFINHERO, 97.4));
}

#[test]
fn test_avalanche_is_not_doubled_into_a_replacement() {
    let mut state = battle(&[Choices::UTURN], &[Choices::AVALANCHE]);
    play(&mut state, M0, M0);
    play(&mut state, OUT, M0);
    let after_the_u_turn = 1000 - hp(&state.side_one);
    let mut state = battle(&[Choices::TACKLE], &[Choices::AVALANCHE]);
    play(&mut state, M0, M0);
    let answered = 1000 - hp(&state.side_one);
    assert!(after_the_u_turn > 0);
    assert!((answered - 2 * after_the_u_turn).abs() <= 2);
}

#[test]
fn test_a_poison_types_toxic_reaches_a_phantom_force() {
    for (types, status) in [
        (PokemonType::POISON, PokemonStatus::TOXIC),
        (PokemonType::FIRE, PokemonStatus::NONE),
    ] {
        let mut state = battle(&[Choices::TOXIC], &[Choices::PHANTOMFORCE]);
        state.side_two.get_active().speed = 300;
        state.side_one.get_active().types = (types, PokemonType::TYPELESS);
        play(&mut state, M0, M0);
        assert!(has(&state.side_two, PokemonVolatileStatus::PHANTOMFORCE));
        assert_eq!(state.side_two.get_active().status, status);
    }
}

#[test]
fn test_synchronize_reaches_behind_a_substitute() {
    let mut state = battle(&[Choices::WILLOWISP], &[Choices::SPLASH]);
    state.side_two.get_active().ability = Abilities::SYNCHRONIZE;
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    state.side_one.substitute_health = 250;
    play(&mut state, M0, M0);
    assert_eq!(state.side_one.get_active().status, PokemonStatus::BURN);
    assert!(has(&state.side_one, PokemonVolatileStatus::SUBSTITUTE));
}

#[test]
fn test_poison_comes_before_burn_whoever_is_faster() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    for side in [&mut state.side_one, &mut state.side_two] {
        alone(side);
        side.get_active().hp = 1;
    }
    state.side_one.get_active().status = PokemonStatus::BURN;
    state.side_two.get_active().status = PokemonStatus::POISON;
    let branches = generate_instructions_from_move_pair(&mut state, &M0, &M0, false);
    let turn = &branches[0].instruction_list;
    state.apply_instructions(turn);
    assert_eq!(state.outcome_after(turn), 1.0);
}

#[test]
fn test_weather_and_terrain_moves_are_not_absorbed() {
    for (absorbs, field_move) in [
        (Abilities::WATERABSORB, Choices::RAINDANCE),
        (Abilities::DRYSKIN, Choices::RAINDANCE),
        (Abilities::VOLTABSORB, Choices::ELECTRICTERRAIN),
        (Abilities::FLASHFIRE, Choices::SUNNYDAY),
        (Abilities::SAPSIPPER, Choices::GRASSYTERRAIN),
    ] {
        let mut state = battle(&[field_move], &[Choices::SPLASH]);
        state.side_two.get_active().ability = absorbs;
        state.side_two.get_active().hp = 100;
        state.side_two.get_active().types = (PokemonType::FLYING, PokemonType::TYPELESS);
        play(&mut state, M0, M0);
        assert!(
            state.weather.weather_type != Weather::NONE
                || state.terrain.terrain_type != Terrain::NONE
        );
        assert_eq!(state.side_two.attack_boost, 0);
        assert!(!has(&state.side_two, PokemonVolatileStatus::FLASHFIRE));
        // Dry Skin still drinks the rain
        assert_eq!(
            hp(&state.side_two),
            if absorbs == Abilities::DRYSKIN {
                225
            } else {
                100
            }
        );
    }
}

#[test]
fn test_mold_breaker_crits_through_shell_armor() {
    let most = |ability| {
        let mut state = battle(&[Choices::FLOWERTRICK], &[Choices::SPLASH]);
        state.side_one.get_active().ability = ability;
        state.side_two.get_active().ability = Abilities::SHELLARMOR;
        play(&mut state, M0, M0);
        1000 - hp(&state.side_two)
    };
    assert!(most(Abilities::MOLDBREAKER) > most(Abilities::NONE));
}

#[test]
fn test_counter_does_not_return_what_a_substitute_took() {
    let mut state = battle(&[Choices::TACKLE], &[Choices::COUNTER]);
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    state.side_two.substitute_health = 1;
    play(&mut state, M0, M0);
    assert_eq!((hp(&state.side_one), hp(&state.side_two)), (1000, 1000));
}

#[test]
fn test_mummy_takes_rock_head_before_the_recoil() {
    for (ability, recoil) in [(Abilities::MUMMY, true), (Abilities::NONE, false)] {
        let mut state = battle(&[Choices::FLAREBLITZ], &[Choices::SPLASH]);
        state.side_one.get_active().ability = Abilities::ROCKHEAD;
        state.side_two.get_active().ability = ability;
        play(&mut state, M0, M0);
        assert_eq!(hp(&state.side_one) < 1000, recoil);
    }
}

#[test]
fn test_aegislash_is_steel_again_once_it_changes_forme() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::KINGSSHIELD]);
    let aegislash = state.side_two.get_active();
    aegislash.id = PokemonName::AEGISLASHBLADE;
    aegislash.ability = Abilities::STANCECHANGE;
    aegislash.base_types = (PokemonType::STEEL, PokemonType::GHOST);
    aegislash.types = (PokemonType::WATER, PokemonType::TYPELESS);
    play(&mut state, M0, M0);
    let aegislash = state.side_two.get_active();
    assert_eq!(aegislash.id, PokemonName::AEGISLASH);
    assert_eq!(aegislash.types, aegislash.base_types);
}

#[test]
fn test_charge_doubles_the_power_not_the_damage() {
    let damage = |charged| {
        let mut state = battle(&[Choices::THUNDERSHOCK], &[Choices::SPLASH]);
        if charged {
            state
                .side_one
                .volatile_statuses
                .insert(PokemonVolatileStatus::CHARGE);
        }
        play(&mut state, M0, M0);
        1000 - hp(&state.side_two)
    };
    // the 2 the formula adds is not doubled
    assert!(damage(true) < 2 * damage(false));
    assert!(damage(true) + 3 >= 2 * damage(false));
}

#[test]
fn test_a_burn_does_not_weaken_the_hit_of_confusion() {
    let lost = |status| {
        let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
        state.side_one.get_active().ability = Abilities::MAGICGUARD;
        state.side_one.get_active().status = status;
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::CONFUSION);
        let after = outcomes(&mut state, M0, M0);
        after
            .iter()
            .map(|o| 1000 - hp(&o.1.side_one))
            .max()
            .unwrap()
    };
    assert!(lost(PokemonStatus::NONE) > 0);
    assert_eq!(lost(PokemonStatus::BURN), lost(PokemonStatus::NONE));
}

#[test]
fn test_leaf_guard_without_sun_is_like_any_other_ability() {
    let mut state = battle(&[Choices::YAWN, Choices::WILLOWISP], &[Choices::SPLASH]);
    state.side_two.get_active().ability = Abilities::LEAFGUARD;
    state.side_two.get_active().status = PokemonStatus::PARALYZE;
    play(&mut state, M0, M0);
    assert!(!has(&state.side_two, PokemonVolatileStatus::YAWN));
    play(&mut state, M1, M0);
    assert_eq!(state.side_two.get_active().status, PokemonStatus::PARALYZE);
}

#[test]
fn test_grassy_terrain_does_not_reach_a_phantom_force() {
    let mut state = battle(&[Choices::PHANTOMFORCE], &[Choices::SPLASH]);
    for side in [&mut state.side_one, &mut state.side_two] {
        side.get_active().hp = 500;
    }
    state.terrain.terrain_type = Terrain::GRASSYTERRAIN;
    state.terrain.turns_remaining = 5;
    play(&mut state, M0, M0);
    assert_eq!((hp(&state.side_one), hp(&state.side_two)), (500, 562));
}

#[test]
fn test_magic_guard_takes_nothing_from_a_trap() {
    let mut state = battle(&[Choices::INFESTATION, Choices::SPLASH], &[Choices::SPLASH]);
    state.side_two.get_active().ability = Abilities::MAGICGUARD;
    play(&mut state, M0, M0);
    let after_the_hit = hp(&state.side_two);
    play(&mut state, M1, M0);
    assert_eq!(hp(&state.side_two), after_the_hit);
}

#[test]
fn test_a_move_taunt_stopped_is_not_the_last_used() {
    let mut state = battle(
        &[Choices::SPLASH, Choices::TAUNT, Choices::ENCORE],
        &[Choices::TACKLE, Choices::RECOVER],
    );
    play(&mut state, M0, M0);
    play(&mut state, M1, M1);
    assert_eq!(
        state.side_two.last_used_move,
        LastUsedMove::Move(PokemonMoveIndex::M0)
    );
}

#[test]
fn test_stealth_rock_can_set_off_an_emergency_exit() {
    let ready = |leaves: bool| {
        let mut state = battle(&[Choices::SPLASH], &[Choices::TACKLE]);
        state.side_one.side_conditions.stealth_rock = 1;
        let bench = &mut state.side_one.pokemon[PokemonIndex::P1];
        bench.ability = Abilities::EMERGENCYEXIT;
        bench.hp = if leaves { 600 } else { 1000 };
        state
    };
    let mut state = ready(false);
    play(&mut state, OUT, M0);
    assert!(!state.side_one.force_switch);
    // at once, before the opponent's move
    let mut state = ready(true);
    play(&mut state, OUT, M0);
    assert_eq!(hp(&state.side_one), 475);
    assert!(state.side_one.force_switch);
    assert_eq!(state.root_get_all_options().1, vec![M0]);
    let third = MoveChoice::Switch(PokemonIndex::P2);
    play(&mut state, third, M0);
    assert!(hp(&state.side_one) < 875);
    // after a faint the turn is over: no poison a second time
    let mut state = ready(true);
    state.side_one.get_active().hp = 0;
    state.side_two.get_active().status = PokemonStatus::POISON;
    play(&mut state, OUT, WAIT);
    assert!(state.side_one.force_switch);
    play(&mut state, third, WAIT);
    assert_eq!((hp(&state.side_one), hp(&state.side_two)), (875, 1000));
}

#[test]
fn test_a_fainted_magic_bouncer_bounces_nothing() {
    let mut state = battle(&[Choices::STEALTHROCK], &[Choices::MISTYEXPLOSION]);
    state.side_two.get_active().speed = 300;
    state.side_two.get_active().ability = Abilities::MAGICBOUNCE;
    play(&mut state, M0, M0);
    assert_eq!(hp(&state.side_two), 0);
    assert_eq!(state.side_one.side_conditions.stealth_rock, 0);
    assert_eq!(state.side_two.side_conditions.stealth_rock, 1);
}

#[test]
fn test_only_a_second_fire_hit_can_burn_the_target_the_first_thawed() {
    for (ability, burns) in [(Abilities::NONE, false), (Abilities::PARENTALBOND, true)] {
        let mut state = battle(&[Choices::FIREPUNCH], &[Choices::SPLASH]);
        state.side_one.get_active().ability = ability;
        state.side_two.get_active().status = PokemonStatus::FREEZE;
        let after = outcomes(&mut state, M0, M0);
        let with = |status| {
            chance(&after, |s| {
                s.side_two.get_active_immutable().status == status
            })
        };
        assert_eq!(with(PokemonStatus::FREEZE), 0.0);
        assert_eq!(
            with(PokemonStatus::BURN) > 0.0,
            burns,
            "{:?}",
            with(PokemonStatus::BURN)
        );
    }
}

#[test]
fn test_recoil_and_drain_are_rounded_to_the_nearest() {
    let mut state = battle(&[Choices::FLAREBLITZ], &[Choices::SPLASH]);
    let mut drains = battle(&[Choices::GIGADRAIN], &[Choices::SPLASH]);
    for power in 60..75 {
        state.side_one.get_active().attack = power;
        drains.side_one.get_active().special_attack = power;
        drains.side_one.get_active().hp = 500;
        let (mut hit, mut drained) = (state.clone(), drains.clone());
        play(&mut hit, M0, M0);
        play(&mut drained, M0, M0);
        let dealt = (1000 - hp(&hit.side_two)) as f32;
        assert_eq!(1000 - hp(&hit.side_one), (dealt * 0.33).round() as i16);
        let dealt = (1000 - hp(&drained.side_two)) as f32;
        assert_eq!(hp(&drained.side_one) - 500, (dealt * 0.5).round() as i16);
    }
}

#[test]
fn test_magician_frees_the_choice_lock_of_the_one_it_robs() {
    let mut state = battle(&[Choices::TACKLE], &[Choices::TACKLE, Choices::SPLASH]);
    state.side_one.get_active().ability = Abilities::MAGICIAN;
    let holder = state.side_two.get_active();
    holder.item = Items::CHOICEBAND;
    holder.moves[&PokemonMoveIndex::M1].disabled = true;
    state.side_two.last_used_move = LastUsedMove::Move(PokemonMoveIndex::M0);
    play(&mut state, M0, M0);
    assert_eq!(state.side_one.get_active().item, Items::CHOICEBAND);
    assert!(!state.side_two.get_active().moves[&PokemonMoveIndex::M1].disabled);
}

#[test]
fn test_skill_swap_and_trick_leave_what_cannot_be_given() {
    let mut state = battle(&[Choices::SKILLSWAP], &[Choices::SPLASH]);
    state.side_one.get_active().ability = Abilities::GUTS;
    state.side_two.get_active().ability = Abilities::STANCECHANGE;
    play(&mut state, M0, M0);
    assert_eq!(state.side_one.get_active().ability, Abilities::GUTS);
    assert_eq!(state.side_two.get_active().ability, Abilities::STANCECHANGE);
    // a Mega Stone, its own user's
    let mut state = battle(&[Choices::TRICK], &[Choices::SPLASH]);
    state.side_one.get_active().id = PokemonName::GARCHOMP;
    state.side_one.get_active().item = Items::GARCHOMPITE;
    state.side_two.get_active().item = Items::LEFTOVERS;
    play(&mut state, M0, M0);
    assert_eq!(state.side_one.get_active().item, Items::GARCHOMPITE);
    assert_eq!(state.side_two.get_active().item, Items::LEFTOVERS);
}

#[test]
fn test_a_heal_block_and_a_throat_chop_go_with_a_baton_pass() {
    let mut state = battle(
        &[Choices::PSYCHICNOISE, Choices::THROATCHOP],
        &[Choices::BATONPASS],
    );
    state.side_two.get_active().types = (PokemonType::WATER, PokemonType::TYPELESS);
    for (attack, passed) in [
        (M0, PokemonVolatileStatus::HEALBLOCK),
        (M1, PokemonVolatileStatus::THROATCHOP),
    ] {
        let mut state = state.clone();
        play(&mut state, attack, M0);
        assert!(has(&state.side_two, passed));
        assert!(state.side_two.force_switch);
        let branches = generate_instructions_from_move_pair(&mut state, &WAIT, &OUT, false);
        // up to the switch: the end of the turn may already end it
        let list = &branches[0].instruction_list;
        let switched = list
            .iter()
            .position(|i| matches!(i, Instruction::Switch(_)))
            .unwrap();
        state.apply_instructions(&list[..=switched].to_vec());
        assert!(has(&state.side_two, passed));
    }
}

#[test]
fn test_replacements_come_in_slower_first_in_trick_room() {
    // the later weather stays: the slower one's comes first in Trick Room
    for (trick_room, weather) in [(false, Weather::SUN), (true, Weather::RAIN)] {
        let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
        for side in [&mut state.side_one, &mut state.side_two] {
            side.get_active().hp = 0;
        }
        state.trick_room.active = trick_room;
        state.trick_room.turns_remaining = 3;
        state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::DRIZZLE;
        state.side_one.pokemon[PokemonIndex::P1].speed = 200;
        state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::DROUGHT;
        play(&mut state, OUT, OUT);
        assert_eq!(state.weather.weather_type, weather);
    }
}

#[test]
fn test_mold_breaker_meets_contrary_as_none() {
    let mut state = battle(&[Choices::ICYWIND], &[Choices::SPLASH]);
    state.side_one.get_active().ability = Abilities::MOLDBREAKER;
    state.side_two.get_active().ability = Abilities::CONTRARY;
    play(&mut state, M0, M0);
    assert_eq!(state.side_two.speed_boost, -1);
}

// ---- what was left as rare

#[test]
fn test_revival_blessing_brings_back_the_one_chosen() {
    let mut state = battle(&[Choices::REVIVALBLESSING], &[Choices::TACKLE]);
    let fallen = &mut state.side_one.pokemon[PokemonIndex::P2];
    (fallen.hp, fallen.id) = (0, PokemonName::GARCHOMP);
    fallen.status = PokemonStatus::BURN;
    let third = MoveChoice::Switch(PokemonIndex::P2);
    play(&mut state, M0, M0);
    // the opponent's move waits, as in a U-turn
    assert_eq!(state.root_get_all_options(), (vec![third], vec![M0]));
    play(&mut state, third, M0);
    let back = &state.side_one.pokemon[PokemonIndex::P2];
    assert_eq!((back.hp, back.status), (500, PokemonStatus::NONE));
    assert_eq!(state.side_one.active_index, PokemonIndex::P0);
    assert!(hp(&state.side_one) < 1000 && !state.side_one.force_switch);
    assert!(!has(&state.side_one, PokemonVolatileStatus::REVIVING));
    // with nobody to bring back it fails
    let mut state = battle(&[Choices::REVIVALBLESSING], &[Choices::SPLASH]);
    play(&mut state, M0, M0);
    assert!(!state.side_one.force_switch);
}

#[test]
fn test_the_last_one_standing_can_revive() {
    let mut state = battle(&[Choices::REVIVALBLESSING], &[Choices::SPLASH]);
    alone(&mut state.side_one);
    for pokemon in &mut state.side_one.pokemon.pkmn[1..3] {
        pokemon.id = PokemonName::GARCHOMP;
    }
    play(&mut state, M0, M0);
    // not the empty places of a party of three
    assert_eq!(state.root_get_all_options().0.len(), 2);
}

#[test]
fn test_cute_charm_takes_half_the_moves_of_the_other_gender() {
    let mut state = battle(&[Choices::TACKLE], &[Choices::SPLASH]);
    state.side_one.get_active().gender = Gender::M;
    state.side_two.get_active().gender = Gender::F;
    state.side_two.get_active().ability = Abilities::CUTECHARM;
    let love = |s: &State| has(&s.side_one, PokemonVolatileStatus::ATTRACT);
    let after = outcomes(&mut state, M0, M0);
    assert!((chance(&after, love) - 30.0).abs() < 0.1);
    let mut in_love = after.into_iter().find(|o| love(&o.1)).unwrap().1;
    let before = hp(&in_love.side_two);
    let after = outcomes(&mut in_love, M0, M0);
    assert!((chance(&after, |s| hp(&s.side_two) == before) - 50.0).abs() < 0.1);
    // over once the one it loves leaves
    play(&mut in_love, M0, OUT);
    assert!(!love(&in_love));
    state.side_two.get_active().gender = Gender::M;
    assert_eq!(chance(&outcomes(&mut state, M0, M0), love), 0.0);
}

#[test]
fn test_an_imposter_cannot_copy_an_illusion_until_a_hit_breaks_it() {
    let mut state = battle(&[Choices::TACKLE], &[Choices::SPLASH]);
    let ditto = &mut state.side_one.pokemon[PokemonIndex::P1];
    ditto.id = PokemonName::DITTO;
    ditto.ability = Abilities::IMPOSTER;
    state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::ILLUSION;
    play(&mut state, M0, OUT);
    let copied = |s: &State| has(&s.side_one, PokemonVolatileStatus::TRANSFORM);
    // broken by the Tackle that met it
    let mut hit = state.clone();
    play(&mut hit, OUT, M0);
    assert!(copied(&hit));
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    state.side_one.pokemon[PokemonIndex::P1] = hit.side_one.pokemon[PokemonIndex::P2].clone();
    let ditto = &mut state.side_one.pokemon[PokemonIndex::P1];
    ditto.id = PokemonName::DITTO;
    ditto.ability = Abilities::IMPOSTER;
    state.side_two.pokemon[PokemonIndex::P1].ability = Abilities::ILLUSION;
    play(&mut state, M0, OUT);
    play(&mut state, OUT, M0);
    assert!(!copied(&state));
}

#[test]
fn test_hazards_are_met_in_the_order_they_were_laid() {
    for (first, second, left) in [
        (Choices::STEALTHROCK, Choices::TOXICSPIKES, 1),
        (Choices::TOXICSPIKES, Choices::STEALTHROCK, 0),
        (Choices::SPIKES, Choices::TOXICSPIKES, 1),
    ] {
        let mut state = battle(&[first, second, Choices::SPLASH], &[Choices::SPLASH]);
        let newcomer = &mut state.side_two.pokemon[PokemonIndex::P1];
        newcomer.types = (PokemonType::POISON, PokemonType::TYPELESS);
        newcomer.hp = 1;
        play(&mut state, M0, M0);
        play(&mut state, M1, M0);
        state = State::deserialize(&state.serialize());
        state.set_conditional_mechanics();
        play(&mut state, MoveChoice::Move(PokemonMoveIndex::M2), OUT);
        assert_eq!(hp(&state.side_two), 0);
        assert_eq!(
            state.side_two.side_conditions.toxic_spikes, left,
            "{:?}",
            first
        );
    }
}

#[test]
fn test_steel_beam_is_paid_after_the_knock_out() {
    let mut state = battle(&[Choices::STEELBEAM], &[Choices::SPLASH]);
    for side in [&mut state.side_one, &mut state.side_two] {
        alone(side);
        side.get_active().hp = 1;
    }
    let mut hits = 0;
    for branch in generate_instructions_from_move_pair(&mut state, &M0, &M0, false) {
        let mut after = state.clone();
        after.apply_instructions(&branch.instruction_list);
        // a miss is paid for too
        assert_eq!(hp(&after.side_one), 0);
        if hp(&after.side_two) == 0 {
            hits += 1;
            assert_eq!(after.outcome_after(&branch.instruction_list), 1.0);
        }
    }
    assert!(hits > 0);
}

#[test]
fn test_a_crash_into_kings_shield_meets_the_shield_too() {
    let mut state = battle(&[Choices::HIGHJUMPKICK], &[Choices::KINGSSHIELD]);
    play(&mut state, M0, M0);
    assert_eq!(
        (hp(&state.side_one), state.side_one.attack_boost),
        (500, -1)
    );
}

#[test]
fn test_a_bounced_status_move_meets_its_users_own_ability() {
    let mut state = battle(&[Choices::WILLOWISP], &[Choices::SPLASH]);
    state.side_two.get_active().ability = Abilities::MAGICBOUNCE;
    state.side_one.get_active().ability = Abilities::FLASHFIRE;
    play(&mut state, M0, M0);
    assert!(has(&state.side_one, PokemonVolatileStatus::FLASHFIRE));
    assert_eq!(state.side_one.get_active().status, PokemonStatus::NONE);
}

#[test]
fn test_a_bounced_whirlwind_leaves_the_bouncers_move() {
    let mut state = battle(&[Choices::WHIRLWIND], &[Choices::TRICKROOM]);
    state.side_two.get_active().ability = Abilities::MAGICBOUNCE;
    play(&mut state, M0, M0);
    assert!(state.side_one.active_index != PokemonIndex::P0);
    assert!(state.trick_room.active);
}

#[test]
fn test_soak_is_drunk_by_storm_drain() {
    let mut state = battle(&[Choices::SOAK], &[Choices::SPLASH]);
    state.side_two.get_active().ability = Abilities::STORMDRAIN;
    play(&mut state, M0, M0);
    assert_eq!(state.side_two.special_attack_boost, 1);
    assert_eq!(state.side_two.get_active().types.0, PokemonType::NORMAL);
}

#[test]
fn test_mega_sol_needs_no_charge_with_nobody_there() {
    let mut state = battle(&[Choices::EXPLOSION], &[Choices::SOLARBEAM]);
    state.side_two.get_active().ability = Abilities::MEGASOL;
    play(&mut state, M0, M0);
    assert!(!has(&state.side_two, PokemonVolatileStatus::SOLARBEAM));
}

#[test]
fn test_contrary_rises_before_mummy_takes_it() {
    let mut state = battle(&[Choices::CLOSECOMBAT], &[Choices::SPLASH]);
    state.side_one.get_active().ability = Abilities::CONTRARY;
    state.side_two.get_active().ability = Abilities::MUMMY;
    play(&mut state, M0, M0);
    assert_eq!(state.side_one.defense_boost, 1);
    assert_eq!(state.side_one.get_active().ability, Abilities::MUMMY);
}

#[test]
fn test_beak_blast_burns_through_the_attackers_own_substitute() {
    let mut state = battle(&[Choices::TACKLE], &[Choices::BEAKBLAST]);
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    state.side_one.substitute_health = 250;
    play(&mut state, M0, M0);
    assert_eq!(state.side_one.get_active().status, PokemonStatus::BURN);
}

#[test]
fn test_a_resist_berry_halves_a_move_that_goes_by_weight() {
    for attack in [Choices::LOWKICK, Choices::HEAVYSLAM, Choices::BRICKBREAK] {
        let dealt = |item| {
            let mut state = battle(&[attack], &[Choices::SPLASH]);
            state.side_one.get_active().weight_kg = 460.0;
            state.side_two.get_active().item = match (attack, item) {
                (Choices::HEAVYSLAM, Items::CHOPLEBERRY) => Items::BABIRIBERRY,
                _ => item,
            };
            if attack == Choices::HEAVYSLAM {
                state.side_two.get_active().types = (PokemonType::ICE, PokemonType::TYPELESS);
            } else {
                state.side_two.get_active().weight_kg = 460.0;
            }
            play(&mut state, M0, M0);
            (1000 - hp(&state.side_two), state.side_two.get_active().item)
        };
        let (halved, item) = dealt(Items::CHOPLEBERRY);
        assert_eq!(item, Items::NONE, "{:?}", attack);
        assert!(
            (dealt(Items::NONE).0 - 2 * halved).abs() <= 5,
            "{:?} {} {}",
            attack,
            dealt(Items::NONE).0,
            halved
        );
    }
}

#[test]
fn test_parental_bond_struggles_for_one_recoil() {
    let mut state = battle(&[Choices::TACKLE], &[Choices::SPLASH]);
    state.side_one.get_active().ability = Abilities::PARENTALBOND;
    play(&mut state, MoveChoice::Struggle, M0);
    assert_eq!(hp(&state.side_one), 750);
}

#[test]
fn test_what_a_substitute_took_is_paid_for_before_the_second_hit() {
    let mut state = battle(&[Choices::DOUBLEEDGE], &[Choices::SPLASH]);
    state.side_one.get_active().ability = Abilities::PARENTALBOND;
    state.side_one.get_active().hp = 1;
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    state.side_two.substitute_health = 1;
    play(&mut state, M0, M0);
    assert_eq!((hp(&state.side_one), hp(&state.side_two)), (0, 1000));
}

#[test]
fn test_sticky_web_wakes_competitive_behind_a_passed_substitute() {
    let mut state = battle(&[Choices::SHEDTAIL], &[Choices::SPLASH]);
    state.side_one.side_conditions.sticky_web = 1;
    state.side_one.pokemon[PokemonIndex::P1].ability = Abilities::COMPETITIVE;
    play(&mut state, M0, M0);
    play(&mut state, OUT, M0);
    assert!(has(&state.side_one, PokemonVolatileStatus::SUBSTITUTE));
    assert_eq!(
        (
            state.side_one.speed_boost,
            state.side_one.special_attack_boost
        ),
        (-1, 2)
    );
}

#[test]
fn test_an_ability_cures_what_it_forbids_as_its_holder_comes_in() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    let bench = &mut state.side_one.pokemon[PokemonIndex::P1];
    bench.ability = Abilities::THERMALEXCHANGE;
    bench.status = PokemonStatus::BURN;
    play(&mut state, OUT, M0);
    assert_eq!(state.side_one.get_active().status, PokemonStatus::NONE);
}

#[test]
fn test_a_whirlwind_with_nobody_to_drag_in_stops_nothing() {
    let mut state = battle(&[Choices::WHIRLWIND], &[Choices::TRICKROOM]);
    alone(&mut state.side_two);
    play(&mut state, M0, M0);
    assert!(state.trick_room.active);
}

#[test]
fn test_a_disabled_move_stays_so_through_an_outrage() {
    let mut state = battle(
        &[Choices::TACKLE, Choices::SPLASH, Choices::OUTRAGE],
        &[Choices::DISABLE, Choices::SPLASH],
    );
    for side in [&mut state.side_one, &mut state.side_two] {
        side.get_active().maxhp = 10000;
        side.get_active().hp = 10000;
    }
    play(&mut state, M1, M1);
    play(&mut state, M1, M0);
    let locked = MoveChoice::Move(PokemonMoveIndex::M2);
    play(&mut state, locked, M1);
    assert_eq!(state.root_get_all_options().0, vec![locked]);
    while has(&state.side_one, PokemonVolatileStatus::LOCKEDMOVE) {
        play(&mut state, locked, M1);
    }
    assert!(has(&state.side_one, PokemonVolatileStatus::DISABLE));
    let options = state.root_get_all_options().0;
    assert!(options.contains(&M0) && !options.contains(&M1));
}

#[test]
fn test_corrosion_poisons_before_mummy_takes_it() {
    let mut state = battle(&[Choices::MORTALSPIN], &[Choices::SPLASH]);
    state.side_one.get_active().ability = Abilities::CORROSION;
    state.side_two.get_active().ability = Abilities::MUMMY;
    state.side_two.get_active().types = (PokemonType::POISON, PokemonType::TYPELESS);
    play(&mut state, M0, M0);
    assert_eq!(state.side_two.get_active().status, PokemonStatus::POISON);
    assert_eq!(state.side_one.get_active().ability, Abilities::MUMMY);
}

#[test]
fn test_struggle_into_protect_costs_nothing() {
    let mut state = battle(&[Choices::PROTECT], &[Choices::TACKLE]);
    play(&mut state, M0, MoveChoice::Struggle);
    assert_eq!(hp(&state.side_two), 1000);
}

#[test]
fn test_a_bounced_glare_stops_at_its_users_substitute() {
    let mut state = battle(&[Choices::GLARE], &[Choices::SPLASH]);
    state.side_two.get_active().ability = Abilities::MAGICBOUNCE;
    state
        .side_one
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    state.side_one.substitute_health = 250;
    play(&mut state, M0, M0);
    assert_eq!(state.side_one.get_active().status, PokemonStatus::NONE);
}

#[test]
fn test_a_normal_gem_waits_for_a_move_that_does_damage() {
    let mut state = battle(&[Choices::PAINSPLIT, Choices::TACKLE], &[Choices::SPLASH]);
    state.side_one.get_active().item = Items::NORMALGEM;
    play(&mut state, M0, M0);
    assert_eq!(state.side_one.get_active().item, Items::NORMALGEM);
    play(&mut state, M1, M0);
    assert_eq!(state.side_one.get_active().item, Items::NONE);
}

#[test]
fn test_an_air_balloon_pops_with_its_holder() {
    // Revival Blessing would bring it back otherwise
    let mut state = battle(&[Choices::TACKLE], &[Choices::SPLASH]);
    state.side_two.get_active().item = Items::AIRBALLOON;
    state.side_two.get_active().hp = 1;
    play(&mut state, M0, M0);
    assert_eq!(state.side_two.get_active().item, Items::NONE);
}

#[test]
fn test_a_spiky_shield_does_not_set_off_an_emergency_exit() {
    let mut state = battle(&[Choices::TACKLE], &[Choices::SPIKYSHIELD]);
    state.side_one.get_active().ability = Abilities::EMERGENCYEXIT;
    state.side_one.get_active().hp = 510;
    play(&mut state, M0, M0);
    assert_eq!(hp(&state.side_one), 385);
    assert!(!state.side_one.force_switch);
}

#[test]
fn test_technician_does_not_see_what_a_resist_berry_leaves() {
    let dealt = |ability| {
        let mut state = battle(&[Choices::CLOSECOMBAT], &[Choices::SPLASH]);
        state.side_one.get_active().ability = ability;
        state.side_two.get_active().item = Items::CHOPLEBERRY;
        play(&mut state, M0, M0);
        1000 - hp(&state.side_two)
    };
    assert_eq!(dealt(Abilities::TECHNICIAN), dealt(Abilities::NONE));
}

#[test]
fn test_what_a_substitute_does_not_keep_off_its_holder() {
    for (answer, ability, lowered) in [
        (Choices::KINGSSHIELD, Abilities::NONE, (-1, 0)),
        (Choices::SPLASH, Abilities::GOOEY, (0, -1)),
    ] {
        let mut state = battle(&[Choices::TACKLE], &[answer]);
        state.side_two.get_active().ability = ability;
        state
            .side_one
            .volatile_statuses
            .insert(PokemonVolatileStatus::SUBSTITUTE);
        state.side_one.substitute_health = 250;
        play(&mut state, M0, M0);
        assert_eq!(
            (state.side_one.attack_boost, state.side_one.speed_boost),
            lowered
        );
    }
}

#[test]
fn test_a_resist_berry_is_kept_behind_a_substitute() {
    let mut state = battle(&[Choices::BRICKBREAK], &[Choices::SPLASH]);
    state.side_two.get_active().item = Items::CHOPLEBERRY;
    state
        .side_two
        .volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    state.side_two.substitute_health = 250;
    play(&mut state, M0, M0);
    assert_eq!(state.side_two.get_active().item, Items::CHOPLEBERRY);
}

#[test]
fn test_magic_guard_takes_nothing_from_innards_out() {
    let mut state = battle(&[Choices::TACKLE], &[Choices::SPLASH]);
    state.side_one.get_active().ability = Abilities::MAGICGUARD;
    state.side_two.get_active().ability = Abilities::INNARDSOUT;
    state.side_two.get_active().hp = 1;
    play(&mut state, M0, M0);
    assert_eq!((hp(&state.side_one), hp(&state.side_two)), (1000, 0));
}

#[test]
fn test_mega_floette_is_a_fairy_again_after_soak() {
    let mut state = battle(&[Choices::SOAK], &[Choices::SPLASH]);
    let mega = state.side_two.get_active();
    mega.id = PokemonName::FLOETTEMEGA;
    mega.item = Items::FLOETTITE;
    mega.mega_evolved = true;
    mega.types = (PokemonType::FAIRY, PokemonType::TYPELESS);
    mega.base_types = mega.types;
    play(&mut state, M0, M0);
    play(&mut state, M0, OUT);
    assert_eq!(
        state.side_two.pokemon[PokemonIndex::P0].types.0,
        PokemonType::FAIRY
    );
}

#[test]
fn test_steadfast_speeds_up_a_flinching_pokemon() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    state.side_two.get_active().ability = Abilities::STEADFAST;
    let volatiles = &mut state.side_two.volatile_statuses;
    volatiles.insert(PokemonVolatileStatus::FLINCH);
    play(&mut state, M0, M0);
    assert_eq!(state.side_two.speed_boost, 1);
}

#[test]
fn test_mimicry_follows_the_terrain() {
    let own = (PokemonType::GROUND, PokemonType::STEEL);
    let mut state = battle(
        &[Choices::MISTYTERRAIN, Choices::SPLASH],
        &[Choices::SPLASH],
    );
    let holder = state.side_two.get_active();
    holder.ability = Abilities::MIMICRY;
    holder.base_ability = Abilities::MIMICRY;
    holder.types = own;
    holder.base_types = own;
    play(&mut state, M0, M0);
    let fairy = (PokemonType::FAIRY, PokemonType::TYPELESS);
    assert_eq!(state.side_two.get_active().types, fairy);
    let mut left = state.clone();
    play(&mut left, M1, OUT);
    assert_eq!(left.side_two.pokemon.pkmn[0].types, own);
    // it comes in to the terrain as well
    play(&mut left, M1, MoveChoice::Switch(PokemonIndex::P0));
    assert_eq!(left.side_two.get_active().types, fairy);
    for _ in 0..4 {
        play(&mut state, M1, M0);
    }
    assert_eq!(state.terrain.terrain_type, Terrain::NONE);
    assert_eq!(state.side_two.get_active().types, own);
}

#[test]
fn test_pickup_takes_what_the_foe_used_up() {
    let after = |item: Items, holds: Items| {
        let mut state = battle(&[Choices::NIGHTSHADE], &[Choices::SPLASH]);
        state.side_one.get_active().ability = Abilities::PICKUP;
        state.side_one.get_active().item = holds;
        let foe = state.side_two.get_active();
        foe.types = (PokemonType::WATER, PokemonType::TYPELESS);
        foe.item = item;
        foe.hp = 510;
        play(&mut state, M0, M0);
        (
            state.side_one.get_active().item,
            state.side_two.get_active().item,
            state.side_two.get_active().eaten_berry,
        )
    };
    assert_eq!(
        after(Items::SITRUSBERRY, Items::NONE),
        (Items::SITRUSBERRY, Items::NONE, Items::NONE)
    );
    assert_eq!(
        after(Items::SITRUSBERRY, Items::LEFTOVERS).0,
        Items::LEFTOVERS
    );
    assert_eq!(after(Items::AIRBALLOON, Items::NONE).0, Items::NONE);
    assert_eq!(after(Items::LEFTOVERS, Items::NONE).0, Items::NONE);
}

#[test]
fn test_attract_ends_when_the_loved_one_faints() {
    let mut state = battle(&[Choices::EXPLOSION], &[Choices::SPLASH]);
    let volatiles = &mut state.side_two.volatile_statuses;
    volatiles.insert(PokemonVolatileStatus::ATTRACT);
    state.side_two.get_active().types = (PokemonType::GHOST, PokemonType::TYPELESS);
    // nobody left to be in love with: one outcome, not two
    let after = outcomes(&mut state, M0, M0);
    assert_eq!(after.len(), 1);
    assert!(!has(&after[0].1.side_two, PokemonVolatileStatus::ATTRACT));
}

#[test]
fn test_guts_and_solar_power_raise_one_kind_of_move() {
    let damage = |ability: Abilities, used: Choices| {
        let mut state = battle(&[used], &[Choices::SPLASH]);
        state.weather.weather_type = Weather::SUN;
        state.weather.turns_remaining = 5;
        state.side_one.get_active().status = PokemonStatus::POISON;
        state.side_one.get_active().ability = ability;
        play(&mut state, M0, M0);
        1000 - hp(&state.side_two)
    };
    let raises = |ability, used| damage(ability, used) > damage(Abilities::NONE, used);
    assert!(raises(Abilities::GUTS, Choices::TACKLE));
    assert!(!raises(Abilities::GUTS, Choices::SWIFT));
    assert!(raises(Abilities::SOLARPOWER, Choices::SWIFT));
    assert!(!raises(Abilities::SOLARPOWER, Choices::TACKLE));
}

#[test]
fn test_fur_coat_halves_what_hits_defense() {
    let damage = |ability: Abilities, used: Choices| {
        let mut state = battle(&[used], &[Choices::SPLASH]);
        state.side_two.get_active().ability = ability;
        play(&mut state, M0, M0);
        1000 - hp(&state.side_two)
    };
    let halves = |used| damage(Abilities::FURCOAT, used) < damage(Abilities::NONE, used);
    assert!(halves(Choices::TACKLE));
    assert!(halves(Choices::PSYSHOCK));
    assert!(!halves(Choices::SWIFT));
}

#[test]
fn test_a_move_charges_while_the_foe_is_out_of_reach() {
    let mut state = battle(&[Choices::PHANTOMFORCE], &[Choices::PHANTOMFORCE]);
    play(&mut state, M0, M0);
    assert!(has(&state.side_one, PokemonVolatileStatus::PHANTOMFORCE));
    assert!(has(&state.side_two, PokemonVolatileStatus::PHANTOMFORCE));
}

#[test]
fn test_perish_song_misses_a_pokemon_out_of_reach() {
    let mut state = battle(&[Choices::PHANTOMFORCE], &[Choices::PERISHSONG]);
    play(&mut state, M0, M0);
    assert!(!has(&state.side_one, PokemonVolatileStatus::PERISH3));
    assert!(has(&state.side_two, PokemonVolatileStatus::PERISH3));
}

#[test]
fn test_weakness_policy_does_not_answer_counter() {
    let mut state = battle(&[Choices::TACKLE], &[Choices::COUNTER]);
    state.side_one.get_active().item = Items::WEAKNESSPOLICY;
    state.side_one.get_active().types = (PokemonType::ROCK, PokemonType::TYPELESS);
    let hurt = outcomes(&mut state, M0, M0)
        .into_iter()
        .filter(|(_, after)| hp(&after.side_one) < 1000);
    let boosts: Vec<_> = hurt.map(|(_, after)| after.side_one.attack_boost).collect();
    assert!(!boosts.is_empty() && boosts.iter().all(|boost| *boost == 0));
}

#[test]
fn test_a_new_copy_may_use_every_move() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::TRANSFORM]);
    state.side_two.get_active().id = PokemonName::DITTO;
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M0, Choices::GIGATONHAMMER);
    state
        .side_one
        .get_active()
        .replace_move(PokemonMoveIndex::M1, Choices::SPLASH);
    state.side_one.get_active().moves[&PokemonMoveIndex::M1].disabled = false;
    play(&mut state, M1, M0);
    assert!(has(&state.side_two, PokemonVolatileStatus::TRANSFORM));
    assert!(state.get_all_options().1.contains(&M0));
}

#[test]
fn test_trace_copies_the_newcomer_before_its_ability_acts() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    state.side_two.get_active().ability = Abilities::TRACE;
    let newcomer = &mut state.side_one.pokemon.pkmn[1];
    newcomer.ability = Abilities::DRIZZLE;
    newcomer.item = Items::DAMPROCK;
    play(&mut state, OUT, M0);
    // the tracer's own rain, which lasts five turns, was first
    assert_eq!(state.weather.weather_type, Weather::RAIN);
    assert_eq!(state.weather.turns_remaining, 4);
}

#[test]
fn test_a_white_herb_is_used_before_a_red_card_drags_its_holder_out() {
    let mut state = battle(&[Choices::OVERHEAT], &[Choices::SPLASH]);
    state.side_one.get_active().item = Items::WHITEHERB;
    state.side_two.get_active().item = Items::REDCARD;
    for (_, after) in outcomes(&mut state, M0, M0) {
        if after.side_two.get_active_immutable().item == Items::NONE {
            assert_eq!(after.side_one.pokemon.pkmn[0].item, Items::NONE);
        }
    }
}

#[test]
fn test_the_order_of_two_tied_switches_is_a_toss_up() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    state.side_two.get_active().speed = 200;
    state.side_two.pokemon.pkmn[1].ability = Abilities::INTIMIDATE;
    // it lowers the newcomer only if that one came first
    let lowered: f32 = outcomes(&mut state, OUT, OUT)
        .iter()
        .filter(|(_, after)| after.side_one.attack_boost == -1)
        .map(|(chance, _)| chance)
        .sum();
    assert_eq!(lowered, 50.0);
}

#[test]
fn test_each_replacement_meets_the_hazards_just_before_its_ability_acts() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    for side in [&mut state.side_one, &mut state.side_two] {
        side.get_active().hp = 0;
        side.side_conditions.sticky_web = 1;
    }
    let ditto = &mut state.side_one.pokemon.pkmn[1];
    ditto.id = PokemonName::DITTO;
    ditto.ability = Abilities::IMPOSTER;
    ditto.speed = 300;
    play(&mut state, OUT, OUT);
    // it copied a Pokemon the web had not reached yet
    assert_eq!(state.side_one.speed_boost, 0);
    assert_eq!(state.side_two.speed_boost, -1);
}

#[test]
fn test_aegislash_hits_itself_in_shield_forme() {
    let mut state = battle(&[Choices::TACKLE], &[Choices::SPLASH]);
    let aegislash = state.side_one.get_active();
    aegislash.id = PokemonName::AEGISLASH;
    aegislash.ability = Abilities::STANCECHANGE;
    aegislash.level = 50;
    aegislash.attack = 70;
    aegislash.defense = 160;
    let volatiles = &mut state.side_one.volatile_statuses;
    volatiles.insert(PokemonVolatileStatus::CONFUSION);
    let hits: Vec<_> = outcomes(&mut state, M0, M0)
        .iter()
        .map(|(_, after)| 1000 - hp(&after.side_one))
        .filter(|damage| *damage > 0)
        .collect();
    assert_eq!(hits, vec![8]);
}

/// What the first side's move does to the other's HP, averaged over the outcomes
fn average_damage(state: &mut State) -> f32 {
    let after = outcomes(state, M0, M0);
    let dealt = |(chance, after): &(f32, State)| chance * (1000 - hp(&after.side_two)) as f32;
    after.iter().map(dealt).sum::<f32>() / 100.0
}

#[test]
fn test_expert_belt_and_resist_berries_see_that_a_roost_has_landed() {
    let damage = |mine: Items, theirs: Items| {
        let mut state = battle(&[Choices::EARTHPOWER], &[Choices::SPLASH]);
        state.side_one.get_active().item = mine;
        let foe = state.side_two.get_active();
        foe.item = theirs;
        foe.types = (PokemonType::STEEL, PokemonType::FLYING);
        let volatiles = &mut state.side_two.volatile_statuses;
        volatiles.insert(PokemonVolatileStatus::ROOST);
        average_damage(&mut state)
    };
    let plain = damage(Items::NONE, Items::NONE);
    assert!(plain > 0.0);
    assert!(damage(Items::EXPERTBELT, Items::NONE) > plain * 1.1);
    assert!(damage(Items::NONE, Items::SHUCABERRY) < plain * 0.6);
}

#[test]
fn test_avalanche_is_not_doubled_by_a_hit_on_the_substitute() {
    let damage = |substitute: bool| {
        let mut state = battle(&[Choices::AVALANCHE], &[Choices::TACKLE]);
        if substitute {
            let volatiles = &mut state.side_one.volatile_statuses;
            volatiles.insert(PokemonVolatileStatus::SUBSTITUTE);
            state.side_one.substitute_health = 250;
        }
        average_damage(&mut state)
    };
    assert!(damage(false) > damage(true) * 1.8);
}

#[test]
fn test_grassy_terrain_heals_what_has_been_smacked_down() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    state.terrain.terrain_type = Terrain::GRASSYTERRAIN;
    state.terrain.turns_remaining = 5;
    state.side_one.get_active().ability = Abilities::LEVITATE;
    state.side_one.get_active().hp = 500;
    let mut smacked = state.clone();
    let volatiles = &mut smacked.side_one.volatile_statuses;
    volatiles.insert(PokemonVolatileStatus::SMACKDOWN);
    play(&mut state, M0, M0);
    play(&mut smacked, M0, M0);
    assert_eq!((hp(&state.side_one), hp(&smacked.side_one)), (500, 562));
}

#[test]
fn test_psychic_terrain_stops_a_move_before_magic_bounce() {
    let mut state = battle(&[Choices::DISABLE], &[Choices::SPLASH]);
    state.terrain.terrain_type = Terrain::PSYCHICTERRAIN;
    state.terrain.turns_remaining = 5;
    state.side_one.get_active().ability = Abilities::PRANKSTER;
    state.side_two.get_active().ability = Abilities::MAGICBOUNCE;
    play(&mut state, M0, M0);
    assert!(!has(&state.side_one, PokemonVolatileStatus::DISABLE));
}

#[test]
fn test_oblivious_cures_the_taunt_mold_breaker_brings() {
    let mut state = battle(&[Choices::TAUNT], &[Choices::SPLASH]);
    state.side_one.get_active().ability = Abilities::MOLDBREAKER;
    state.side_two.get_active().ability = Abilities::OBLIVIOUS;
    play(&mut state, M0, M0);
    assert!(!has(&state.side_two, PokemonVolatileStatus::TAUNT));
    assert_eq!(pp(state.side_two.get_active(), PokemonMoveIndex::M0), 15);
}

#[test]
fn test_mummy_takes_the_speed_of_unburden_too() {
    let mut state = battle(&[Choices::TACKLE], &[Choices::SPLASH]);
    state.side_one.get_active().ability = Abilities::UNBURDEN;
    let volatiles = &mut state.side_one.volatile_statuses;
    volatiles.insert(PokemonVolatileStatus::UNBURDEN);
    state.side_two.get_active().ability = Abilities::MUMMY;
    play(&mut state, M0, M0);
    assert!(!has(&state.side_one, PokemonVolatileStatus::UNBURDEN));
}

#[test]
fn test_protean_acts_again_once_skill_swap_brings_it_back() {
    let mut state = battle(&[Choices::SKILLSWAP, Choices::WATERGUN], &[Choices::SPLASH]);
    state.side_two.get_active().ability = Abilities::PROTEAN;
    let user = state.side_one.get_active();
    user.ability = Abilities::PRESSURE;
    user.types = (PokemonType::FIRE, PokemonType::TYPELESS);
    let volatiles = &mut state.side_one.volatile_statuses;
    volatiles.insert(PokemonVolatileStatus::TYPECHANGE);
    play(&mut state, M0, M0);
    play(&mut state, M1, M0);
    let water = (PokemonType::WATER, PokemonType::TYPELESS);
    assert_eq!(state.side_one.get_active().types, water);
    let own = state.side_one.get_active().base_types;
    play(&mut state, OUT, M0);
    assert_eq!(state.side_one.pokemon.pkmn[0].types, own);
}

#[test]
fn test_a_white_herb_is_used_before_its_holder_leaves() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    state.side_one.pokemon.pkmn[1].ability = Abilities::INTIMIDATE;
    state.side_two.get_active().item = Items::WHITEHERB;
    play(&mut state, OUT, OUT);
    assert_eq!(state.side_two.pokemon.pkmn[0].item, Items::NONE);
}

#[test]
fn test_both_replace_theirs_when_an_emergency_exit_ends_the_turn() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    let holder = state.side_one.get_active();
    holder.ability = Abilities::EMERGENCYEXIT;
    holder.status = PokemonStatus::POISON;
    holder.hp = 510;
    state.side_two.get_active().status = PokemonStatus::POISON;
    state.side_two.get_active().hp = 1;
    play(&mut state, M0, M0);
    let (one, two) = state.get_all_options();
    assert!(one.contains(&OUT) && two.contains(&OUT));
    play(&mut state, OUT, OUT);
    assert_eq!(state.side_one.active_index, PokemonIndex::P1);
    assert_eq!(state.side_two.active_index, PokemonIndex::P1);
    assert!(!state.side_one.force_switch);
}

#[test]
fn test_a_stat_raised_after_a_pivot_is_forgotten_with_the_turn() {
    let mut state = battle(&[Choices::UTURN], &[Choices::SWORDSDANCE]);
    let next = &mut state.side_one.pokemon.pkmn[1];
    next.replace_move(PokemonMoveIndex::M0, Choices::ALLURINGVOICE);
    play(&mut state, M0, M0);
    play(&mut state, OUT, M0);
    assert_eq!(state.side_two.attack_boost, 2);
    assert!(!has(&state.side_two, PokemonVolatileStatus::STATSROSE));
}

#[test]
fn test_a_protect_that_fails_counts_as_a_failed_move() {
    let mut state = battle(
        &[Choices::PROTECT, Choices::STOMPINGTANTRUM],
        &[Choices::PROTECT],
    );
    state.side_one.side_conditions.protect = 1;
    let failed: f32 = outcomes(&mut state, M0, M0)
        .iter()
        .filter(|(_, after)| has(&after.side_one, PokemonVolatileStatus::MOVEFAILED))
        .map(|(chance, _)| chance)
        .sum();
    assert!((failed - 66.7).abs() < 0.5, "{}", failed);
}

#[test]
fn test_palafin_comes_back_as_it_fell() {
    for id in [PokemonName::PALAFINHERO, PokemonName::PALAFIN] {
        let mut state = battle(&[Choices::REVIVALBLESSING], &[Choices::SPLASH]);
        let palafin = &mut state.side_one.pokemon.pkmn[1];
        palafin.id = id;
        palafin.ability = Abilities::ZEROTOHERO;
        palafin.hp = 0;
        play(&mut state, M0, M0);
        play(&mut state, OUT, M0);
        let palafin = &state.side_one.pokemon.pkmn[1];
        assert_eq!((palafin.id, palafin.hp), (id, 500));
    }
    // and one that falls before it ever left does not become a hero as it is replaced
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    let palafin = state.side_one.get_active();
    palafin.id = PokemonName::PALAFIN;
    palafin.ability = Abilities::ZEROTOHERO;
    palafin.hp = 0;
    play(&mut state, OUT, WAIT);
    assert_eq!(state.side_one.pokemon.pkmn[0].id, PokemonName::PALAFIN);
}

#[test]
fn test_one_revived_asleep_starts_its_next_sleep_anew() {
    let mut state = battle(&[Choices::REVIVALBLESSING], &[Choices::SPLASH]);
    let fallen = &mut state.side_one.pokemon.pkmn[1];
    fallen.id = PokemonName::PIKACHU;
    fallen.hp = 0;
    fallen.status = PokemonStatus::SLEEP;
    fallen.sleep_turns = 2;
    play(&mut state, M0, M0);
    play(&mut state, OUT, M0);
    let revived = &state.side_one.pokemon.pkmn[1];
    assert_eq!((revived.hp, revived.sleep_turns), (500, 0));
}

#[test]
fn test_a_life_orb_costs_its_holder_for_knocking_out_a_red_card() {
    let mut state = battle(&[Choices::TACKLE], &[Choices::SPLASH]);
    state.side_one.get_active().item = Items::LIFEORB;
    state.side_two.get_active().item = Items::REDCARD;
    let hit = 1000 - hp(&outcomes(&mut state, M0, M0)[0].1.side_two);
    state.side_two.get_active().hp = hit;
    let full = hp(&state.side_one);
    let all = outcomes_by_roll(&mut state, M0, M0);
    let fell = |after: &State| hp(&after.side_two) == 0;
    assert!(all.iter().any(|o| fell(&o.1)) && all.iter().any(|o| !fell(&o.1)));
    for (_, after) in all.iter().filter(|o| fell(&o.1)) {
        assert!(hp(&after.side_one) < full);
    }
}

#[test]
fn test_a_leech_seed_that_fails_beside_an_endure_has_failed() {
    for guard in [Choices::ENDURE, Choices::KINGSSHIELD] {
        let mut state = battle(&[Choices::LEECHSEED, Choices::STOMPINGTANTRUM], &[guard]);
        state
            .side_two
            .volatile_statuses
            .insert(PokemonVolatileStatus::LEECHSEED);
        for (_, after) in outcomes(&mut state, M0, M0) {
            assert!(has(&after.side_one, PokemonVolatileStatus::MOVEFAILED));
        }
    }
}

#[test]
fn test_a_paralysed_users_move_has_failed_whatever_would_have_stopped_it() {
    for (moves, guard) in [
        (Choices::LEECHSEED, Choices::SPLASH),
        (Choices::TACKLE, Choices::PROTECT),
    ] {
        let mut state = battle(&[moves, Choices::STOMPINGTANTRUM], &[guard]);
        state.side_one.get_active().status = PokemonStatus::PARALYZE;
        if guard == Choices::SPLASH {
            state
                .side_two
                .volatile_statuses
                .insert(PokemonVolatileStatus::SUBSTITUTE);
            state.side_two.substitute_health = 250;
        }
        let all = outcomes(&mut state, M0, M0);
        let failed = chance(&all, |s| {
            has(&s.side_one, PokemonVolatileStatus::MOVEFAILED)
        });
        let missed = if moves == Choices::LEECHSEED {
            8.75
        } else {
            0.0
        };
        assert!((failed - 12.5 - missed).abs() < 0.1, "{}", failed);
    }
}

#[test]
fn test_the_roll_comes_before_stab_and_the_type() {
    // 4 damage before the roll: only the highest of the 16 keeps it, the others leave 3
    let mut state = battle(&[Choices::PINMISSILE], &[Choices::SPLASH]);
    let user = state.side_one.get_active();
    (user.level, user.attack) = (50, 260);
    user.types = (PokemonType::BUG, PokemonType::FIGHTING);
    let target = state.side_two.get_active();
    target.defense = 1020;
    target.types = (PokemonType::WATER, PokemonType::PSYCHIC);
    let pin_missile = MOVES.get(&Choices::PINMISSILE).unwrap();
    let hit = |rolls| {
        calculate_damage(&state, &SideReference::SideOne, pin_missile, rolls)
            .unwrap()
            .0
    };
    assert_eq!(
        (
            hit(DamageRolls::Min),
            hit(DamageRolls::Average),
            hit(DamageRolls::Max)
        ),
        (8, 8, 12)
    );
}

#[test]
fn test_burn_up_without_a_fire_type_does_nothing() {
    let mut state = battle(&[Choices::BURNUP], &[Choices::SPLASH]);
    state.side_one.get_active().types = (PokemonType::GHOST, PokemonType::TYPELESS);
    state.side_two.get_active().ability = Abilities::FLASHFIRE;
    play(&mut state, M0, M0);
    assert!(!has(&state.side_two, PokemonVolatileStatus::FLASHFIRE));
    // nor does it thaw its user, who may only thaw by itself
    state.side_one.get_active().status = PokemonStatus::FREEZE;
    let after = outcomes(&mut state, M0, M0);
    assert!(after
        .iter()
        .any(|(_, after)| after.side_one.get_active_immutable().status == PokemonStatus::FREEZE));
}

#[test]
fn test_trace_acts_once_when_both_come_in_together() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    state.side_one.get_active().hp = 0;
    state.side_two.get_active().hp = 0;
    state.side_one.pokemon.pkmn[1].ability = Abilities::TRACE;
    state.side_two.pokemon.pkmn[1].ability = Abilities::INTIMIDATE;
    state.side_two.pokemon.pkmn[1].speed = 300;
    play(&mut state, OUT, OUT);
    let boosts = (state.side_one.attack_boost, state.side_two.attack_boost);
    assert_eq!(boosts, (-1, -1));
}

#[test]
fn test_a_partial_trap_ends_for_a_magic_guard_too() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    state.side_one.get_active().ability = Abilities::MAGICGUARD;
    let volatiles = &mut state.side_one.volatile_statuses;
    volatiles.insert(PokemonVolatileStatus::PARTIALLYTRAPPED);
    state.side_one.volatile_status_durations.partiallytrapped = 5;
    play(&mut state, M0, M0);
    assert_eq!(hp(&state.side_one), 1000);
    assert!(!has(
        &state.side_one,
        PokemonVolatileStatus::PARTIALLYTRAPPED
    ));
}

#[test]
fn test_toxic_debris_lies_on_top_of_what_was_laid_before() {
    let mut state = battle(&[Choices::TACKLE], &[Choices::SPLASH]);
    state.side_one.side_conditions.stealth_rock = 1;
    state.side_two.get_active().ability = Abilities::TOXICDEBRIS;
    let newcomer = &mut state.side_one.pokemon.pkmn[1];
    newcomer.types = (PokemonType::POISON, PokemonType::TYPELESS);
    newcomer.hp = 1;
    play(&mut state, M0, M0);
    play(&mut state, OUT, M0);
    // the rocks knocked it out before it came to the spikes
    assert_eq!(hp(&state.side_one), 0);
    assert_eq!(state.side_one.side_conditions.toxic_spikes, 1);
}

#[test]
fn test_double_shock_without_an_electric_type_charges_nobody() {
    let mut state = battle(&[Choices::DOUBLESHOCK], &[Choices::SPLASH]);
    state.side_one.get_active().types = (PokemonType::FIGHTING, PokemonType::TYPELESS);
    state.side_two.get_active().ability = Abilities::LIGHTNINGROD;
    play(&mut state, M0, M0);
    assert_eq!(state.side_two.special_attack_boost, 0);
}

#[test]
fn test_expected_damage_sees_what_the_hit_sees() {
    let check = |used: Choices, mine: Items, theirs: Items, types, roosting: bool| {
        let mut state = battle(&[used], &[Choices::SPLASH]);
        state.side_one.get_active().item = mine;
        let foe = state.side_two.get_active();
        foe.item = theirs;
        foe.types = types;
        foe.weight_kg = 250.0;
        if roosting {
            let volatiles = &mut state.side_two.volatile_statuses;
            volatiles.insert(PokemonVolatileStatus::ROOST);
        }
        let choice = &state.side_one.get_active_immutable().moves[&PokemonMoveIndex::M0].choice;
        let expected = expected_damage(&state, &SideReference::SideOne, choice, true);
        let dealt: Vec<_> = outcomes(&mut state, M0, M0)
            .iter()
            .map(|(_, after)| 1000 - hp(&after.side_two))
            .collect();
        assert!(expected > 0.0);
        assert!(
            dealt.iter().any(|d| (*d as f32 - expected).abs() < 1.5),
            "{:?}: {} is none of {:?}",
            used,
            expected,
            dealt
        );
    };
    let none = Items::NONE;
    let water = (PokemonType::WATER, PokemonType::TYPELESS);
    let skarmory = (PokemonType::STEEL, PokemonType::FLYING);
    let steel = (PokemonType::STEEL, PokemonType::TYPELESS);
    check(Choices::TACKLE, Items::NORMALGEM, none, water, false);
    check(Choices::LOWKICK, none, Items::CHOPLEBERRY, steel, false);
    check(Choices::EARTHPOWER, Items::EXPERTBELT, none, skarmory, true);
    check(Choices::EARTHPOWER, none, Items::SHUCABERRY, skarmory, true);
}

#[test]
fn test_mummy_answers_before_a_knock_out_raises_a_stat() {
    for (holder, rises) in [(Abilities::MUMMY, 0), (Abilities::PRESSURE, 1)] {
        let mut state = battle(&[Choices::TACKLE], &[Choices::SPLASH]);
        state.side_one.get_active().ability = Abilities::MOXIE;
        state.side_two.get_active().ability = holder;
        state.side_two.get_active().hp = 1;
        play(&mut state, M0, M0);
        assert_eq!(state.side_one.attack_boost, rises);
    }
}

#[test]
fn test_shell_side_arm_is_a_toss_up_at_equal_strength() {
    let mut state = battle(&[Choices::SHELLSIDEARM], &[Choices::SPLASH]);
    let user = state.side_one.get_active();
    user.special_attack = user.attack;
    let foe = state.side_two.get_active();
    foe.special_defense = foe.defense;
    state.side_two.side_conditions.light_screen = 5;
    let screened: f32 = {
        let after = outcomes(&mut state, M0, M0);
        let most = after.iter().map(|(_, a)| hp(&a.side_two)).max().unwrap();
        after
            .iter()
            .filter(|(_, a)| hp(&a.side_two) == most)
            .map(|(chance, _)| chance)
            .sum()
    };
    assert!((40.0..50.1).contains(&screened), "{}", screened);
}

#[test]
fn test_every_mega_has_its_own_types_again_after_soak() {
    // the ones whose mega is not named after the forme that evolves
    for (id, item) in [
        (PokemonName::FLOETTEMEGA, Items::FLOETTITE),
        (PokemonName::MEOWSTICMMEGA, Items::MEOWSTICITE),
        (PokemonName::TATSUGIRICURLYMEGA, Items::TATSUGIRINITE),
        (PokemonName::ZYGARDEMEGA, Items::ZYGARDITE),
    ] {
        assert!(id.types_of_mega(item).is_some(), "{:?}", id);
    }
}

#[test]
fn test_pickup_takes_what_was_used_before_it_came_in() {
    for (item, stays) in [
        (Items::SITRUSBERRY, Items::NONE),
        (Items::WEAKNESSPOLICY, Items::NONE),
        (Items::LEFTOVERS, Items::LEFTOVERS),
    ] {
        let mut state = battle(&[Choices::UTURN], &[Choices::SPLASH]);
        let foe = state.side_two.get_active();
        foe.types = (PokemonType::PSYCHIC, PokemonType::TYPELESS);
        foe.item = item;
        foe.hp = 510;
        state.side_one.pokemon.pkmn[1].ability = Abilities::PICKUP;
        play(&mut state, M0, M0);
        play(&mut state, OUT, M0);
        let picked = if stays == Items::NONE {
            item
        } else {
            Items::NONE
        };
        assert_eq!(state.side_one.get_active().item, picked);
        let foe = state.side_two.get_active_immutable();
        assert_eq!((foe.item, foe.eaten_berry), (stays, Items::NONE));
        assert!(!has(&state.side_two, PokemonVolatileStatus::USEDITEM));
        // nor is there anything to pick up the turn after
        state.side_one.get_active().item = Items::NONE;
        play(&mut state, M0, M0);
        assert_eq!(state.side_one.get_active().item, Items::NONE);
    }
}

#[test]
fn test_an_emergency_exit_on_the_rocks_comes_before_the_other_sides_switch() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    state.side_one.side_conditions.stealth_rock = 1;
    state.side_one.pokemon.pkmn[1].ability = Abilities::EMERGENCYEXIT;
    state.side_one.pokemon.pkmn[1].hp = 510;
    state.side_two.get_active().status = PokemonStatus::POISON;
    state.side_two.pokemon.pkmn[2].status = PokemonStatus::POISON;
    let to_third = MoveChoice::Switch(PokemonIndex::P2);
    play(&mut state, OUT, to_third);
    // it chooses before it sees whom the other side sends in
    assert_eq!(state.side_two.active_index, PokemonIndex::P0);
    let (one, two) = state.get_all_options();
    assert!(one.contains(&to_third));
    assert_eq!(two, vec![to_third]);
    // and the position can be written down and read back
    let mut state = State::deserialize(&state.serialize());
    state.set_conditional_mechanics();
    play(&mut state, to_third, to_third);
    assert_eq!(state.side_one.active_index, PokemonIndex::P2);
    assert_eq!(state.side_two.active_index, PokemonIndex::P2);
    assert!(!state.side_one.force_switch && !state.side_two.force_switch);
    // the turn has ended once
    assert_eq!(hp(&state.side_two), 875);
    assert_eq!(state.side_two.pokemon.pkmn[0].hp, 1000);
}

#[test]
fn test_struggle_into_a_disguise_costs_its_user() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    state.side_two.get_active().id = PokemonName::MIMIKYU;
    state.side_two.get_active().ability = Abilities::DISGUISE;
    play(&mut state, MoveChoice::Struggle, M0);
    let mimikyu = state.side_two.get_active_immutable();
    assert_eq!((mimikyu.id, mimikyu.hp), (PokemonName::MIMIKYUBUSTED, 875));
    assert_eq!(hp(&state.side_one), 750);
}

#[test]
fn test_one_revived_counts_the_hits_that_felled_it() {
    // the second hit of the two is what fells it, or the only one
    for (attack, hp_left, felled) in [(Choices::TACKLE, 1, 1), (Choices::DOUBLEHIT, 30, 2)] {
        let mut state = battle(&[Choices::RAGEFIST], &[Choices::SPLASH, attack]);
        let first = state.side_one.get_active();
        first.id = PokemonName::ANNIHILAPE;
        first.types = (PokemonType::FIGHTING, PokemonType::TYPELESS);
        first.hp = hp_left;
        // it had been hit before, which is forgotten
        state.side_one.volatile_status_durations.times_attacked = 3;
        let rescuer = &mut state.side_one.pokemon.pkmn[1];
        rescuer.replace_move(PokemonMoveIndex::M0, Choices::REVIVALBLESSING);
        let back = MoveChoice::Switch(PokemonIndex::P0);
        play(&mut state, M0, M1);
        assert_eq!(hp(&state.side_one), 0);
        let durations = &state.side_one.volatile_status_durations;
        assert_eq!(durations.felled_by_hits, felled);
        play(&mut state, OUT, WAIT);
        play(&mut state, M0, M0);
        play(&mut state, back, M0);
        let mut state = State::deserialize(&state.serialize());
        state.set_conditional_mechanics();
        play(&mut state, back, M0);
        let durations = &state.side_one.volatile_status_durations;
        assert_eq!(
            (durations.times_attacked, durations.felled_by_hits),
            (felled, 0)
        );
    }
}

#[test]
fn test_the_rolls_that_break_a_substitute_are_told_apart() {
    let mut state = battle(&[Choices::TACKLE], &[Choices::SPLASH]);
    let average = average_damage(&mut state) as i16;
    let volatiles = &mut state.side_two.volatile_statuses;
    volatiles.insert(PokemonVolatileStatus::SUBSTITUTE);
    state.side_two.substitute_health = average + 1;
    let broken: f32 = outcomes_by_roll(&mut state, M0, M0)
        .iter()
        .filter(|(_, after)| !has(&after.side_two, PokemonVolatileStatus::SUBSTITUTE))
        .map(|(chance, _)| chance)
        .sum();
    assert!((20.0..80.0).contains(&broken), "{}", broken);
}

#[test]
fn test_the_rolls_that_leave_too_little_for_the_poison_are_told_apart() {
    let mut state = battle(&[Choices::TACKLE], &[Choices::SPLASH]);
    let average = average_damage(&mut state) as i16;
    state.side_two.get_active().status = PokemonStatus::POISON;
    // the average hit just leaves enough
    state.side_two.get_active().hp = average + 125 + 1;
    let fallen: f32 = outcomes_by_roll(&mut state, M0, M0)
        .iter()
        .filter(|(_, after)| hp(&after.side_two) == 0)
        .map(|(chance, _)| chance)
        .sum();
    assert!((20.0..80.0).contains(&fallen), "{}", fallen);
}

#[test]
fn test_a_transformed_ditto_takes_the_hits_rage_fist_counts() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::RAGEFIST]);
    let ditto = &mut state.side_one.pokemon.pkmn[1];
    ditto.id = PokemonName::DITTO;
    ditto.ability = Abilities::IMPOSTER;
    ditto.base_ability = Abilities::IMPOSTER;
    state.side_two.volatile_status_durations.times_attacked = 3;
    play(&mut state, MoveChoice::Switch(PokemonIndex::P1), WAIT);
    let copied = |state: &State| state.side_one.volatile_status_durations.times_attacked;
    assert_eq!(copied(&state), 3);
    play(&mut state, MoveChoice::Switch(PokemonIndex::P0), WAIT);
    assert_eq!(copied(&state), 0);
}

#[test]
fn test_pain_split_sets_off_an_emergency_exit_only_on_one_hurt_this_turn() {
    // (what the holder does first, whether it has a cost, whether it leaves)
    for (first_move, helmet, leaves) in [
        (Choices::SPLASH, false, false),
        (Choices::TACKLE, false, false),
        (Choices::TACKLE, true, true),
    ] {
        let mut state = battle(&[Choices::PAINSPLIT], &[first_move]);
        let holder = state.side_two.get_active();
        holder.ability = Abilities::EMERGENCYEXIT;
        holder.speed = 500;
        holder.hp = holder.maxhp * 3 / 4;
        let splitter = state.side_one.get_active();
        splitter.hp = splitter.maxhp / 10;
        splitter.defense = 2000;
        if helmet {
            splitter.item = Items::ROCKYHELMET;
        }
        play(&mut state, M0, M0);
        let holder = state.side_two.get_active_immutable();
        assert!(holder.hp > 0 && holder.hp <= holder.maxhp / 2);
        assert_eq!(
            state.side_two.force_switch, leaves,
            "{first_move:?} {helmet}"
        );
    }
}

#[test]
fn test_facade_is_not_doubled_by_the_sleep_its_user_wakes_from() {
    let dealt = |status: PokemonStatus| {
        let mut state = battle(&[Choices::FACADE], &[Choices::SPLASH]);
        state.side_one.get_active().status = status;
        // the last turn of the sleep: it wakes up and moves
        state.side_one.get_active().sleep_turns = 2;
        average_damage(&mut state)
    };
    let plain = dealt(PokemonStatus::NONE);
    assert!(plain > 0.0);
    assert_eq!(dealt(PokemonStatus::SLEEP), plain);
    assert!(dealt(PokemonStatus::POISON) > plain * 1.5);
}

#[test]
fn test_psychic_terrain_stops_a_prankster_move_sent_back() {
    for (user_floats, dropped) in [(false, 0), (true, -1)] {
        let mut state = battle(&[Choices::CHARM], &[Choices::SPLASH]);
        state.terrain.terrain_type = Terrain::PSYCHICTERRAIN;
        state.terrain.turns_remaining = 5;
        let user = state.side_one.get_active();
        user.ability = Abilities::PRANKSTER;
        if user_floats {
            user.types.1 = PokemonType::FLYING;
        }
        let bouncer = state.side_two.get_active();
        bouncer.ability = Abilities::MAGICBOUNCE;
        bouncer.types.1 = PokemonType::FLYING;
        play(&mut state, M0, M0);
        assert_eq!(state.side_one.attack_boost.min(0).max(-1), dropped);
        assert_eq!(state.side_two.attack_boost, 0);
    }
}

#[test]
fn test_corrosion_does_not_help_toxic_spikes_poison_a_steel_type() {
    for (kind, status) in [
        (PokemonType::STEEL, PokemonStatus::NONE),
        (PokemonType::NORMAL, PokemonStatus::TOXIC),
    ] {
        let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
        state.side_one.side_conditions.toxic_spikes = 2;
        state.side_one.pokemon.pkmn[1].types = (kind, PokemonType::TYPELESS);
        state.side_two.get_active().ability = Abilities::CORROSION;
        play(&mut state, MoveChoice::Switch(PokemonIndex::P1), M0);
        assert_eq!(state.side_one.get_active_immutable().status, status);
        assert_eq!(state.side_one.side_conditions.toxic_spikes, 2);
    }
}

#[test]
fn test_pickpocket_takes_an_item_once_its_holder_has_eaten_for_the_hit() {
    for (left, taken) in [(500, true), (501, false)] {
        let mut state = battle(&[Choices::TACKLE], &[Choices::SPLASH]);
        let average = average_damage(&mut state) as i16;
        state.side_one.get_active().item = Items::LIFEORB;
        let with_orb = average_damage(&mut state) as i16;
        assert!(with_orb > average);
        let holder = state.side_two.get_active();
        holder.ability = Abilities::PICKPOCKET;
        holder.item = Items::SITRUSBERRY;
        holder.hp = left + with_orb;
        play(&mut state, M0, M0);
        let (attacker, holder) = (
            state.side_one.get_active_immutable(),
            state.side_two.get_active_immutable(),
        );
        if taken {
            assert_eq!((attacker.item, holder.item), (Items::NONE, Items::LIFEORB));
            assert_eq!((attacker.hp, holder.hp), (1000, left + 250));
        } else {
            assert_eq!(
                (attacker.item, holder.item),
                (Items::LIFEORB, Items::SITRUSBERRY)
            );
            assert_eq!((attacker.hp, holder.hp), (900, left));
        }
    }
}

#[test]
fn test_a_struggle_its_user_sleeps_through_is_not_its_last_move() {
    let mut state = battle(&[Choices::ENCORE, Choices::SPLASH], &[Choices::TACKLE]);
    state.side_two.last_used_move = LastUsedMove::Move(PokemonMoveIndex::M0);
    let sleeper = state.side_two.get_active();
    sleeper.status = PokemonStatus::SLEEP;
    sleeper.moves[&PokemonMoveIndex::M0].disabled = true;
    play(&mut state, M1, MoveChoice::Struggle);
    assert!(!has(&state.side_two, PokemonVolatileStatus::STRUGGLED));
    play(&mut state, M0, MoveChoice::Struggle);
    assert!(has(&state.side_two, PokemonVolatileStatus::ENCORE));
}

#[test]
fn test_rage_fist_does_not_count_what_a_substitute_takes() {
    for (substitute, count) in [(None, 1), (Some(1), 0), (Some(999), 0)] {
        let mut state = battle(&[Choices::TACKLE], &[Choices::RAGEFIST]);
        state.side_one.get_active().speed = 500;
        if let Some(health) = substitute {
            let volatiles = &mut state.side_two.volatile_statuses;
            volatiles.insert(PokemonVolatileStatus::SUBSTITUTE);
            state.side_two.substitute_health = health;
        }
        play(&mut state, M0, M0);
        let durations = &state.side_two.volatile_status_durations;
        assert_eq!(durations.times_attacked, count, "{substitute:?}");
    }
}

#[test]
fn test_rage_fist_counts_every_hit_of_a_move_that_gets_through_a_substitute() {
    let mut state = battle(&[Choices::DOUBLEHIT], &[Choices::RAGEFIST]);
    state.side_one.get_active().speed = 500;
    let volatiles = &mut state.side_two.volatile_statuses;
    volatiles.insert(PokemonVolatileStatus::SUBSTITUTE);
    state.side_two.substitute_health = 1;
    play(&mut state, M0, M0);
    assert_eq!(state.side_two.volatile_status_durations.times_attacked, 2);
}

#[test]
fn test_a_terrain_helps_only_a_user_on_the_ground() {
    for (attack, terrain, times) in [
        // the terrain's 1.3 on top of what the move itself gains
        (Choices::EXPANDINGFORCE, Terrain::PSYCHICTERRAIN, 1.95),
        (Choices::TERRAINPULSE, Terrain::PSYCHICTERRAIN, 2.6),
    ] {
        let damage = |item, terrain| {
            let mut state = battle(&[attack], &[Choices::SPLASH]);
            state.side_one.get_active().item = item;
            state.terrain.terrain_type = terrain;
            state.terrain.turns_remaining = 5;
            average_damage(&mut state)
        };
        let plain = damage(Items::NONE, Terrain::NONE);
        assert_eq!(damage(Items::AIRBALLOON, terrain), plain, "{attack:?}");
        let ratio = damage(Items::NONE, terrain) / plain;
        assert!(
            (ratio - times).abs() < 0.2 || (ratio - times / 1.5).abs() < 0.2,
            "{attack:?} {ratio}"
        );
    }
}

#[test]
fn test_grassy_glide_goes_first_only_from_the_ground() {
    for (item, first) in [(Items::NONE, true), (Items::AIRBALLOON, false)] {
        let mut state = battle(&[Choices::GRASSYGLIDE], &[Choices::TACKLE]);
        state.side_one.get_active().speed = 1;
        state.side_one.get_active().item = item;
        state.terrain.terrain_type = Terrain::GRASSYTERRAIN;
        state.terrain.turns_remaining = 5;
        state.side_two.get_active().hp = 1;
        state.side_one.get_active().hp = 1;
        state.side_two.get_active().hp = 1;
        play(&mut state, M0, M0);
        assert_eq!(hp(&state.side_one) > 0, first, "{item:?}");
    }
}

#[test]
fn test_grassy_terrain_halves_bulldoze_too() {
    let damage = |terrain| {
        let mut state = battle(&[Choices::BULLDOZE], &[Choices::SPLASH]);
        state.terrain.terrain_type = terrain;
        state.terrain.turns_remaining = 1;
        let after = outcomes(&mut state, M0, M0);
        after
            .iter()
            .map(|o| 1000 - hp(&o.1.side_two))
            .min()
            .unwrap()
    };
    // Grassy Terrain also heals a sixteenth at the turn's end
    let (plain, halved) = (damage(Terrain::NONE), damage(Terrain::GRASSYTERRAIN));
    assert!(halved <= plain / 2, "{plain} {halved}");
}

#[test]
fn test_a_fake_out_that_comes_too_late_keeps_the_gem() {
    let mut state = battle(&[Choices::FAKEOUT], &[Choices::SPLASH]);
    state.side_one.get_active().item = Items::NORMALGEM;
    state.side_one.last_used_move = LastUsedMove::Move(PokemonMoveIndex::M0);
    play(&mut state, M0, M0);
    assert_eq!(state.side_one.get_active().item, Items::NORMALGEM);
}

#[test]
fn test_a_fake_out_after_a_first_turn_lost_does_not_change_proteans_type() {
    let mut state = battle(&[Choices::FAKEOUT], &[Choices::SPLASH]);
    let user = state.side_one.get_active();
    user.ability = Abilities::PROTEAN;
    user.types = (PokemonType::WATER, PokemonType::TYPELESS);
    state.side_one.last_used_move = LastUsedMove::None;
    play(&mut state, M0, M0);
    let types = state.side_one.get_active_immutable().types;
    assert_eq!(types.0, PokemonType::WATER);
}

#[test]
fn test_a_mental_herb_frees_one_that_is_bound_already() {
    // handed on by Baton Pass
    let mut state = battle(&[Choices::BATONPASS], &[Choices::SPLASH]);
    state.side_one.pokemon.pkmn[1].item = Items::MENTALHERB;
    let volatiles = &mut state.side_one.volatile_statuses;
    volatiles.insert(PokemonVolatileStatus::HEALBLOCK);
    play(&mut state, M0, M0);
    play(
        &mut state,
        MoveChoice::Switch(PokemonIndex::P1),
        MoveChoice::None,
    );
    assert!(!has(&state.side_one, PokemonVolatileStatus::HEALBLOCK));
    assert_eq!(state.side_one.get_active().item, Items::NONE);

    // come by with a Trick
    let mut state = battle(&[Choices::TRICK], &[Choices::SPLASH]);
    state.side_one.get_active().item = Items::MENTALHERB;
    state.side_two.last_used_move = LastUsedMove::Move(PokemonMoveIndex::M0);
    for bond in [PokemonVolatileStatus::TAUNT, PokemonVolatileStatus::ENCORE] {
        state.side_two.volatile_statuses.insert(bond);
    }
    play(&mut state, M0, M0);
    assert!(!has(&state.side_two, PokemonVolatileStatus::TAUNT));
    assert!(!has(&state.side_two, PokemonVolatileStatus::ENCORE));
    assert_eq!(state.side_two.get_active().item, Items::NONE);
}

#[test]
fn test_a_roost_brings_its_user_to_the_grassy_terrain() {
    let damage = |terrain| {
        let mut state = battle(&[Choices::EARTHQUAKE], &[Choices::ROOST]);
        let user = state.side_two.get_active();
        user.types = (PokemonType::FIRE, PokemonType::FLYING);
        user.speed = 500;
        user.hp = 999;
        state.terrain.terrain_type = terrain;
        state.terrain.turns_remaining = 5;
        let after = outcomes(&mut state, M0, M0);
        after
            .iter()
            .map(|o| 1000 - hp(&o.1.side_two))
            .min()
            .unwrap()
    };
    // Grassy Terrain halves the hit, and heals a sixteenth at the turn's end
    let (plain, halved) = (damage(Terrain::NONE), damage(Terrain::GRASSYTERRAIN));
    assert!(halved <= plain / 2, "{plain} {halved}");
}

#[test]
fn test_thermal_exchange_cures_before_the_toxic_spikes_poison() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    state.side_one.side_conditions.toxic_spikes = 2;
    let newcomer = &mut state.side_one.pokemon.pkmn[1];
    newcomer.ability = Abilities::THERMALEXCHANGE;
    newcomer.status = PokemonStatus::BURN;
    play(&mut state, MoveChoice::Switch(PokemonIndex::P1), M0);
    let status = state.side_one.get_active_immutable().status;
    assert_eq!(status, PokemonStatus::TOXIC);
}

#[test]
fn test_a_sitrus_berry_eaten_for_innards_out_pays_the_recoil() {
    let mut state = battle(&[Choices::DOUBLEEDGE], &[Choices::SPLASH]);
    let attacker = state.side_one.get_active();
    attacker.item = Items::SITRUSBERRY;
    attacker.hp = 121;
    attacker.maxhp = 400;
    attacker.attack = 2000;
    let target = state.side_two.get_active();
    target.ability = Abilities::INNARDSOUT;
    target.hp = 120;
    play(&mut state, M0, M0);
    // 121 - 120, 100 from the berry, 40 for the recoil
    assert_eq!(hp(&state.side_one), 61);
}

#[test]
fn test_unburden_come_by_with_skill_swap_answers_the_next_item_lost() {
    let mut state = battle(&[Choices::SKILLSWAP], &[Choices::KNOCKOFF]);
    state.side_one.get_active().speed = 500;
    state.side_one.get_active().item = Items::LEFTOVERS;
    state.side_two.get_active().ability = Abilities::UNBURDEN;
    play(&mut state, M0, M0);
    assert_eq!(state.side_one.get_active().item, Items::NONE);
    assert!(has(&state.side_one, PokemonVolatileStatus::UNBURDEN));
}

#[test]
fn test_a_choice_item_taken_away_leaves_the_move_disable_took() {
    let moves = [Choices::ENCORE, Choices::SPLASH, Choices::RECOVER];
    let mut state = battle(&moves, &[Choices::DISABLE, Choices::SPLASH, Choices::TRICK]);
    play(&mut state, M2, M0);
    assert_eq!(state.side_one.volatile_status_durations.disabled_move, 3);
    // locked into Splash, then freed
    state.side_one.get_active().item = Items::CHOICEBAND;
    play(&mut state, M1, M2);
    let moves = &state.side_one.get_active_immutable().moves;
    assert!(!moves[&PokemonMoveIndex::M0].disabled);
    assert!(!moves[&PokemonMoveIndex::M1].disabled);
    assert!(moves[&PokemonMoveIndex::M2].disabled);
}

#[test]
fn test_two_last_pokemon_at_one_speed_fall_to_perish_song_in_either_order() {
    for (speed, chances) in [
        (200, [50.0, 50.0]),
        (100, [100.0, 0.0]),
        (300, [0.0, 100.0]),
    ] {
        let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
        state.side_two.get_active().speed = 200;
        state.side_one.get_active().speed = speed;
        for side in [&mut state.side_one, &mut state.side_two] {
            alone(side);
            side.volatile_statuses
                .insert(PokemonVolatileStatus::PERISH1);
        }
        let mut won = [0.0, 0.0];
        for branch in generate_instructions_from_move_pair(&mut state, &M0, &M0, false) {
            let list = branch.instruction_list;
            state.apply_instructions(&list);
            let outcome = state.outcome_after(&list);
            state.reverse_instructions(&list);
            won[(outcome < 0.0) as usize] += branch.percentage;
        }
        assert_eq!(won, chances, "{speed}");
    }
}

#[test]
fn test_disable_does_not_give_back_a_move_the_choice_item_holds() {
    for (item, free) in [(Items::CHOICEBAND, false), (Items::NONE, true)] {
        let moves = [Choices::ENCORE, Choices::SPLASH, Choices::RECOVER];
        let mut state = battle(&moves, &[Choices::DISABLE, Choices::SPLASH]);
        play(&mut state, M2, M0);
        state.side_one.get_active().item = item;
        state.side_one.volatile_status_durations.disable = 1;
        play(&mut state, M1, M1);
        assert!(!has(&state.side_one, PokemonVolatileStatus::DISABLE));
        let moves = &state.side_one.get_active_immutable().moves;
        assert_eq!(!moves[&PokemonMoveIndex::M2].disabled, free, "{item:?}");
        assert_eq!(!moves[&PokemonMoveIndex::M0].disabled, free, "{item:?}");
    }
}

#[test]
fn test_what_counts_as_a_failed_status_move() {
    let failed = |first: Choices, ability: Abilities, substitute: bool| {
        let mut state = battle(&[first, Choices::TEMPERFLARE], &[Choices::SPLASH]);
        let target = &mut state.side_two;
        target.get_active().ability = ability;
        if substitute {
            target
                .volatile_statuses
                .insert(PokemonVolatileStatus::SUBSTITUTE);
            target.substitute_health = 50;
        }
        let all = outcomes(&mut state, M0, M0);
        let chance: f32 = all.iter().map(|o| o.0).sum();
        assert!((chance - 100.0).abs() < 0.1);
        all.iter()
            .filter(|o| has(&o.1.side_one, PokemonVolatileStatus::MOVEFAILED))
            .map(|o| o.0)
            .sum::<f32>()
            .round()
    };
    assert_eq!(failed(Choices::LEECHSEED, Abilities::NONE, false), 10.0);
    assert_eq!(
        failed(Choices::LEECHSEED, Abilities::SAPSIPPER, false),
        100.0
    );
    assert_eq!(failed(Choices::TAUNT, Abilities::NONE, false), 0.0);
    assert_eq!(failed(Choices::TAUNT, Abilities::MAGICBOUNCE, false), 100.0);
    // a Substitute stops it: that is no failure, a miss is
    assert_eq!(failed(Choices::LEECHSEED, Abilities::NONE, true), 10.0);
    assert_eq!(failed(Choices::TOXIC, Abilities::GOODASGOLD, true), 100.0);
}

#[test]
fn test_what_an_ability_or_a_substitute_keeps_up_is_hit_as_it_stands() {
    // Mold Breaker brings a Levitate holder down to the Grassy Terrain
    let damage = |terrain| {
        let mut state = battle(&[Choices::EARTHQUAKE], &[Choices::SPLASH]);
        state.side_one.get_active().ability = Abilities::MOLDBREAKER;
        state.side_two.get_active().ability = Abilities::LEVITATE;
        state.side_two.get_active().hp = 999;
        state.terrain.terrain_type = terrain;
        state.terrain.turns_remaining = 5;
        let after = outcomes(&mut state, M0, M0);
        after.iter().map(|o| 999 - hp(&o.1.side_two)).min().unwrap()
    };
    let (plain, halved) = (damage(Terrain::NONE), damage(Terrain::GRASSYTERRAIN));
    assert!(plain > 0 && halved <= plain / 2 + 1, "{plain} {halved}");

    // Mirror Coat breaks a Substitute that has more HP than the one behind it
    let mut state = battle(&[Choices::MIRRORCOAT], &[Choices::SURF]);
    let foe = &mut state.side_two;
    foe.get_active().hp = 5;
    foe.substitute_health = 25;
    foe.volatile_statuses
        .insert(PokemonVolatileStatus::SUBSTITUTE);
    foe.get_active().speed = 500;
    for (_, after) in outcomes(&mut state, M0, M0) {
        assert!(!has(&after.side_two, PokemonVolatileStatus::SUBSTITUTE));
        assert_eq!(hp(&after.side_two), 5);
    }
}

#[test]
fn test_moody_acts_before_emergency_exit_leaves_at_the_turns_end() {
    let mut state = battle(&[Choices::SPLASH], &[Choices::SPLASH]);
    let exits = state.side_one.get_active();
    exits.ability = Abilities::EMERGENCYEXIT;
    exits.hp = exits.maxhp / 2 + 1;
    exits.status = PokemonStatus::BURN;
    state.side_two.get_active().ability = Abilities::MOODY;
    let all = outcomes(&mut state, M0, M0);
    assert_eq!(all.len(), 20);
    assert!(all.iter().all(|o| o.1.side_one.force_switch));
}

#[test]
fn test_a_struggle_stopped_by_protect_has_not_failed_and_a_move_missed_after_waking_has() {
    let mut state = battle(&[Choices::STOMPINGTANTRUM], &[Choices::PROTECT]);
    state.side_one.get_active().moves.m0.pp = 0;
    let struggle = MoveChoice::Struggle;
    for (_, after) in outcomes(&mut state, struggle, M0) {
        assert!(!has(&after.side_one, PokemonVolatileStatus::MOVEFAILED));
    }
    let mut state = battle(
        &[Choices::LEECHSEED, Choices::STOMPINGTANTRUM],
        &[Choices::SPLASH],
    );
    state.side_one.get_active().status = PokemonStatus::SLEEP;
    state.side_one.get_active().sleep_turns = 2;
    for (_, after) in outcomes(&mut state, M0, M0) {
        let seeded = has(&after.side_two, PokemonVolatileStatus::LEECHSEED);
        let failed = has(&after.side_one, PokemonVolatileStatus::MOVEFAILED);
        assert_eq!(failed, !seeded);
    }
}

#[test]
fn test_a_facade_made_on_thawing_is_not_doubled() {
    let mut state = battle(&[Choices::FACADE], &[Choices::SPLASH]);
    let plain = 1000 - hp(&outcomes(&mut state, M0, M0)[0].1.side_two);
    state.side_one.get_active().status = PokemonStatus::FREEZE;
    for (_, after) in outcomes(&mut state, M0, M0) {
        assert!([0, plain].contains(&(1000 - hp(&after.side_two))));
    }
}

#[test]
fn test_berserk_answers_the_hit_that_leaves_exactly_half() {
    let mut state = battle(&[Choices::SUPERFANG], &[Choices::SPLASH]);
    state.side_two.get_active().ability = Abilities::BERSERK;
    play(&mut state, M0, M0);
    assert_eq!(
        (hp(&state.side_two), state.side_two.special_attack_boost),
        (500, 1)
    );
    play(&mut state, M0, M0);
    assert_eq!(state.side_two.special_attack_boost, 1);
}

#[test]
fn test_last_respects_counts_one_that_came_back() {
    let mut state = battle(
        &[Choices::REVIVALBLESSING, Choices::LASTRESPECTS],
        &[Choices::SPLASH],
    );
    state.side_two.get_active().types = (PokemonType::WATER, PokemonType::TYPELESS);
    let fallen = &mut state.side_one.pokemon.pkmn[1];
    fallen.id = PokemonName::PIKACHU;
    fallen.hp = 0;
    let power = |state: &State| {
        let respects = MOVES.get(&Choices::LASTRESPECTS).unwrap();
        expected_damage(state, &SideReference::SideOne, respects, true)
    };
    let before = power(&state);
    play(&mut state, M0, M0);
    play(&mut state, OUT, M0);
    assert_eq!(state.side_one.pokemon.pkmn[1].hp, 500);
    assert_eq!(power(&state), before);
    let again = State::deserialize(&state.serialize());
    assert_eq!(again.side_one.side_conditions.revived, 1);
}
