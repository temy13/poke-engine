#![cfg(feature = "champions")]

use poke_engine::choices::Choices;
use poke_engine::engine::generate_instructions::generate_instructions_from_move_pair;
use poke_engine::engine::state::MoveChoice;
use poke_engine::state::{PokemonMoveIndex, State};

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

#[test]
fn test_psychic_fangs_and_brick_break_shatter_screens_before_they_hit() {
    for choice in [Choices::PSYCHICFANGS, Choices::BRICKBREAK] {
        let mut open = State::default();
        open.side_one
            .get_active()
            .replace_move(PokemonMoveIndex::M0, choice);
        open.side_two.get_active().maxhp = 1000;
        open.side_two.get_active().hp = 1000;
        let mut screened = open.clone();
        screened.side_two.side_conditions.reflect = 5;
        screened.side_two.side_conditions.light_screen = 5;
        play(&mut open, M0, M1);
        play(&mut screened, M0, M1);
        assert_eq!(screened.side_two.side_conditions.reflect, 0, "{choice:?}");
        assert_eq!(screened.side_two.side_conditions.light_screen, 0);
        let (one, two) = (
            open.side_two.get_active().hp,
            screened.side_two.get_active().hp,
        );
        assert!(one < 1000 && one == two, "{:?} {} {}", choice, one, two);
    }
}
