#![cfg(feature = "champions")]

use poke_engine::choices::Choices;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::MoveChoice;
use poke_engine::state::{PokemonIndex, PokemonMoveIndex, State};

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

/// Side two has just taken damage from side one's Tackle; side two knows `answer`
fn hit_last_turn(answer: Choices) -> State {
    let mut state = State::default();
    for index in [PokemonIndex::P0, PokemonIndex::P1] {
        state.side_one.pokemon[index].replace_move(PokemonMoveIndex::M0, Choices::TACKLE);
        state.side_one.pokemon[index].maxhp = 1000;
        state.side_one.pokemon[index].hp = 1000;
    }
    let holder = state.side_two.get_active();
    holder.maxhp = 1000;
    holder.hp = 1000;
    holder.replace_move(PokemonMoveIndex::M0, answer);
    holder.replace_move(PokemonMoveIndex::M1, Choices::SPLASH);
    state.set_conditional_mechanics();
    play(&mut state, M0, M1);
    assert!(state.side_one.damage_dealt.damage > 0);
    state
}

#[test]
fn test_counter_and_avalanche_do_not_answer_the_last_turns_damage_after_a_switch() {
    let mut state = hit_last_turn(Choices::COUNTER);
    play(&mut state, MoveChoice::Switch(PokemonIndex::P1), M0);
    assert_eq!(state.side_one.get_active().hp, 1000);

    let mut state = hit_last_turn(Choices::AVALANCHE);
    let mut fresh = state.clone();
    fresh.side_one.damage_dealt.damage = 0;
    for state in [&mut state, &mut fresh] {
        play(state, MoveChoice::Switch(PokemonIndex::P1), M0);
    }
    assert!(state.side_one.get_active().hp < 1000);
    assert_eq!(
        state.side_one.get_active().hp,
        fresh.side_one.get_active().hp
    );
}
