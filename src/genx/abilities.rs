#![allow(unused_variables)]
use super::choice_effects::{
    counter_damage, release_choice_lock, strength_sap_heal, substitute_stops,
};
use super::damage_calc::effectiveness_of_hit;
use super::damage_calc::{type_effectiveness_modifier, THIRTY_PERCENT_MORE};
use super::generate_instructions::{add_remove_status_instructions, apply_boost_instruction};
use super::generate_instructions::{
    end_volatile, generate_instructions_from_increment_side_condition,
};
use super::items::{get_choice_move_disable_instructions, terrain_turns, weather_turns, Items};
use super::state::{PokemonVolatileStatus, Terrain, Weather};
use super::transform::transform_into;
use crate::choices::{
    Boost, Choice, Choices, Effect, Heal, MoveCategory, MoveTarget, MultiHitMove, Secondary,
    SideCondition, StatBoosts, VolatileStatus, MOVES,
};
use crate::define_enum_with_from_str;
use crate::instruction::{
    ApplyVolatileStatusInstruction, BoostInstruction, ChangeAbilityInstruction,
    ChangeItemInstruction, ChangeSideConditionInstruction, ChangeTerrain, ChangeType,
    ChangeVolatileStatusDurationInstruction, ChangeWeather, ChangeWeightInstruction,
    DamageInstruction, FormeChangeInstruction, HealInstruction, Instruction,
    RemoveVolatileStatusInstruction, StateInstructions,
};
use crate::pokemon::PokemonName;
use crate::state::{
    Gender, LastUsedMove, Pokemon, PokemonBoostableStat, PokemonSideCondition, PokemonStatus,
    PokemonType, Side, SideReference, State,
};
use std::cmp;

#[cfg(any(feature = "gen4", feature = "gen5"))]
pub const WEATHER_ABILITY_TURNS: i8 = -1;

#[cfg(any(
    feature = "gen6",
    feature = "gen7",
    feature = "gen8",
    feature = "gen9",
    feature = "champions"
))]
pub const WEATHER_ABILITY_TURNS: i8 = 5;

#[cfg(feature = "gen6")]
pub const PARENTAL_BOND_MULTIPLIER: f32 = 1.5;

#[cfg(not(feature = "gen6"))]
pub const PARENTAL_BOND_MULTIPLIER: f32 = 1.25;

#[cfg(not(feature = "champions"))]
const TOXIC_BOOST_MULTIPLIER: f32 = 1.5;

#[cfg(feature = "champions")]
const TOXIC_BOOST_MULTIPLIER: f32 = 2.0;

const PALAFIN_HERO_WEIGHT_HG: i16 = 974;

define_enum_with_from_str! {
    #[repr(i16)]
    #[derive(PartialEq, Debug, Clone, Copy)]
    Abilities {
        NONE,
        ARMORTAIL,
        RIPEN,
        TANGLEDFEET,
        DRAGONSMAW,
        CLEARBODY,
        GALVANIZE,
        VITALSPIRIT,
        AERILATE,
        DEFIANT,
        CUTECHARM,
        NEUROFORCE,
        SOUNDPROOF,
        RKSSYSTEM,
        POISONPOINT,
        STAKEOUT,
        UNNERVE,
        ROCKHEAD,
        AURABREAK,
        MIMICRY,
        BULLETPROOF,
        POWEROFALCHEMY,
        TECHNICIAN,
        MULTISCALE,
        ARENATRAP,
        BATTLEBOND,
        DISGUISE,
        EARLYBIRD,
        LIGHTNINGROD,
        MAGICIAN,
        REFRIGERATE,
        FRIENDGUARD,
        NOABILITY,
        GULPMISSILE,
        POWERCONSTRUCT,
        FORECAST,
        PRANKSTER,
        PROTEAN,
        ASONEGLASTRIER,
        SHADOWTAG,
        SHARPNESS,
        WINDRIDER,
        SKILLLINK,
        INTREPIDSWORD,
        SOULHEART,
        SWIFTSWIM,
        EARTHEATER,
        SUPERLUCK,
        SUPREMEOVERLORD,
        INSOMNIA,
        DANCER,
        STEAMENGINE,
        ANGERPOINT,
        CONTRARY,
        MAGMAARMOR,
        HUNGERSWITCH,
        RECEIVER,
        ZENMODE,
        EMERGENCYEXIT,
        ILLUSION,
        WEAKARMOR,
        DROUGHT,
        INNARDSOUT,
        SHIELDSDOWN,
        ADAPTABILITY,
        CORROSION,
        LONGREACH,
        PUREPOWER,
        TINTEDLENS,
        QUEENLYMAJESTY,
        DESOLATELAND,
        MOXIE,
        SAPSIPPER,
        SLUSHRUSH,
        BIGPECKS,
        STALL,
        WHITESMOKE,
        FLAREBOOST,
        SHADOWSHIELD,
        LIQUIDVOICE,
        MISTYSURGE,
        MULTITYPE,
        NOGUARD,
        TORRENT,
        DELTASTREAM,
        KLUTZ,
        LIBERO,
        SERENEGRACE,
        CURSEDBODY,
        UNAWARE,
        LIGHTMETAL,
        MARVELSCALE,
        TELEPATHY,
        QUICKDRAW,
        HYPERCUTTER,
        SYMBIOSIS,
        PLUS,
        MIRRORARMOR,
        PASTELVEIL,
        TOUGHCLAWS,
        EFFECTSPORE,
        MUMMY,
        BADDREAMS,
        MAGICGUARD,
        SANDSTREAM,
        POWERSPOT,
        FLAMEBODY,
        RECKLESS,
        PRESSURE,
        GOOEY,
        IMMUNITY,
        LEAFGUARD,
        HUGEPOWER,
        SOLARPOWER,
        SCHOOLING,
        MOTORDRIVE,
        ANTICIPATION,
        MERCILESS,
        TRACE,
        NATURALCURE,
        HARVEST,
        SUCTIONCUPS,
        ICEFACE,
        ROUGHSKIN,
        WONDERGUARD,
        WATERVEIL,
        FAIRYAURA,
        SANDSPIT,
        SEEDSOWER,
        TOXICDEBRIS,
        INTIMIDATE,
        DAUNTLESSSHIELD,
        AROMAVEIL,
        AIRLOCK,
        NORMALIZE,
        DARKAURA,
        VICTORYSTAR,
        GRASSYSURGE,
        STURDY,
        PICKPOCKET,
        ELECTRICSURGE,
        HADRONENGINE,
        ORICHALCUMPULSE,
        RUNAWAY,
        OBLIVIOUS,
        SURGESURFER,
        LEVITATE,
        ASONESPECTRIER,
        PICKUP,
        ICEBODY,
        CURIOUSMEDICINE,
        FLOWERVEIL,
        STATIC,
        WONDERSKIN,
        OVERGROW,
        PROPELLERTAIL,
        THICKFAT,
        GLUTTONY,
        KEENEYE,
        MOUNTAINEER,
        FLASHFIRE,
        COMPOUNDEYES,
        STEELWORKER,
        COMATOSE,
        BALLFETCH,
        DAZZLING,
        DOWNLOAD,
        TRANSISTOR,
        MOLDBREAKER,
        MYCELIUMMIGHT,
        LIQUIDOOZE,
        POISONHEAL,
        PRISMARMOR,
        SNIPER,
        STENCH,
        COMPETITIVE,
        SWARM,
        STALWART,
        ILLUMINATE,
        TURBOBLAZE,
        GORILLATACTICS,
        SPEEDBOOST,
        GUARDDOG,
        HEATPROOF,
        SNOWCLOAK,
        TERAVOLT,
        CHILLINGNEIGH,
        SHIELDDUST,
        RIVALRY,
        PRIMORDIALSEA,
        SCREENCLEANER,
        MAGNETPULL,
        HONEYGATHER,
        COTTONDOWN,
        GRASSPELT,
        BATTLEARMOR,
        BEASTBOOST,
        BERSERK,
        MINUS,
        RAINDISH,
        SYNCHRONIZE,
        FILTER,
        TRUANT,
        FURCOAT,
        FULLMETALBODY,
        REGENERATOR,
        FOREWARN,
        IRONBARBS,
        STAMINA,
        SANDRUSH,
        COLORCHANGE,
        BLAZE,
        ANALYTIC,
        TANGLINGHAIR,
        CLOUDNINE,
        STEELYSPIRIT,
        QUICKFEET,
        MAGICBOUNCE,
        MEGALAUNCHER,
        HEAVYMETAL,
        STORMDRAIN,
        PIXILATE,
        WATERCOMPACTION,
        JUSTIFIED,
        SLOWSTART,
        SNOWWARNING,
        FLOWERGIFT,
        SHEDSKIN,
        WIMPOUT,
        ICESCALES,
        INFILTRATOR,
        LIMBER,
        PSYCHICSURGE,
        DEFEATIST,
        WATERABSORB,
        IMPOSTER,
        DRYSKIN,
        FLUFFY,
        UNBURDEN,
        CHEEKPOUCH,
        STANCECHANGE,
        MOODY,
        ROCKYPAYLOAD,
        PUNKROCK,
        SANDVEIL,
        PARENTALBOND,
        STRONGJAW,
        BATTERY,
        HEALER,
        STEADFAST,
        DAMP,
        PERISHBODY,
        TRIAGE,
        SHEERFORCE,
        OWNTEMPO,
        FRISK,
        VOLTABSORB,
        GALEWINGS,
        AFTERMATH,
        STICKYHOLD,
        GRIMNEIGH,
        IRONFIST,
        REBOUND,
        UNSEENFIST,
        SOLIDROCK,
        HUSTLE,
        HYDRATION,
        SCRAPPY,
        MINDSEYE,
        OVERCOAT,
        NEUTRALIZINGGAS,
        SWEETVEIL,
        DRIZZLE,
        INNERFOCUS,
        POISONTOUCH,
        WANDERINGSPIRIT,
        GUTS,
        SHELLARMOR,
        RATTLED,
        WATERBUBBLE,
        SANDFORCE,
        TOXICBOOST,
        PERSISTENT,
        CHLOROPHYLL,
        SIMPLE,
        PURIFYINGSALT,
        EMBODYASPECTWELLSPRING,
        EMBODYASPECTCORNERSTONE,
        EMBODYASPECTHEARTHFLAME,
        EMBODYASPECTTEAL,
        ANGERSHELL,
        BEADSOFRUIN,
        COMMANDER,
        COSTAR,
        CUDCHEW,
        ELECTROMORPHOSIS,
        EMBODYASPECT,
        GOODASGOLD,
        HOSPITALITY,
        LINGERINGAROMA,
        OPPORTUNIST,
        POISONPUPPETEER,
        PROTOSYNTHESIS,
        QUARKDRIVE,
        SUPERSWEETSYRUP,
        SWORDOFRUIN,
        TABLETSOFRUIN,
        TERASHELL,
        TERASHIFT,
        TERAFORMZERO,
        THERMALEXCHANGE,
        TOXICCHAIN,
        VESSELOFRUIN,
        WELLBAKEDBODY,
        WINDPOWER,
        ZEROTOHERO,
        MEGASOL,
        DRAGONIZE,
        SPICYSPRAY,
        PIERCINGDRILL,
        EELEVATE,
        FIREMANE,
        AURAGUARD,
        SPECIALORDER,
    },
    default = NONE
}

/// Abilities Skill Swap and Wandering Spirit can neither take nor give
pub const CANNOT_SKILL_SWAP: [Abilities; 30] = [
    Abilities::NOABILITY, // a Battle Bond that has been used
    Abilities::ASONEGLASTRIER,
    Abilities::ASONESPECTRIER,
    Abilities::BATTLEBOND,
    Abilities::COMATOSE,
    Abilities::COMMANDER,
    Abilities::DISGUISE,
    Abilities::EMBODYASPECTCORNERSTONE,
    Abilities::EMBODYASPECTHEARTHFLAME,
    Abilities::EMBODYASPECTTEAL,
    Abilities::EMBODYASPECTWELLSPRING,
    Abilities::HUNGERSWITCH,
    Abilities::ICEFACE,
    Abilities::ILLUSION,
    Abilities::MULTITYPE,
    Abilities::NEUTRALIZINGGAS,
    Abilities::POISONPUPPETEER,
    Abilities::POWERCONSTRUCT,
    Abilities::PROTOSYNTHESIS,
    Abilities::QUARKDRIVE,
    Abilities::RKSSYSTEM,
    Abilities::SCHOOLING,
    Abilities::SHIELDSDOWN,
    Abilities::STANCECHANGE,
    Abilities::TERAFORMZERO,
    Abilities::TERASHELL,
    Abilities::TERASHIFT,
    Abilities::WONDERGUARD,
    Abilities::ZENMODE,
    Abilities::ZEROTOHERO,
];

/// Abilities Trace does not copy (Showdown's `notrace`)
const CANNOT_TRACE: [Abilities; 35] = [
    Abilities::NONE,
    Abilities::NOABILITY, // a Battle Bond that has been used
    Abilities::ASONEGLASTRIER,
    Abilities::ASONESPECTRIER,
    Abilities::BATTLEBOND,
    Abilities::COMATOSE,
    Abilities::COMMANDER,
    Abilities::DISGUISE,
    Abilities::EMBODYASPECTCORNERSTONE,
    Abilities::EMBODYASPECTHEARTHFLAME,
    Abilities::EMBODYASPECTTEAL,
    Abilities::EMBODYASPECTWELLSPRING,
    Abilities::FLOWERGIFT,
    Abilities::FORECAST,
    Abilities::HUNGERSWITCH,
    Abilities::ICEFACE,
    Abilities::ILLUSION,
    Abilities::IMPOSTER,
    Abilities::MULTITYPE,
    Abilities::NEUTRALIZINGGAS,
    Abilities::POISONPUPPETEER,
    Abilities::POWERCONSTRUCT,
    Abilities::PROTOSYNTHESIS,
    Abilities::QUARKDRIVE,
    Abilities::RECEIVER,
    Abilities::RKSSYSTEM,
    Abilities::SCHOOLING,
    Abilities::SHIELDSDOWN,
    Abilities::STANCECHANGE,
    Abilities::TERAFORMZERO,
    Abilities::TERASHELL,
    Abilities::TERASHIFT,
    Abilities::TRACE,
    Abilities::ZENMODE,
    Abilities::ZEROTOHERO,
];

/// Abilities nothing takes away (Showdown's `cantsuppress`): Mummy leaves them
pub const CANNOT_LOSE: [Abilities; 17] = [
    Abilities::ASONEGLASTRIER,
    Abilities::ASONESPECTRIER,
    Abilities::BATTLEBOND,
    Abilities::COMATOSE,
    Abilities::DISGUISE,
    Abilities::GULPMISSILE,
    Abilities::ICEFACE,
    Abilities::MULTITYPE,
    Abilities::NOABILITY, // a Battle Bond that has been used
    Abilities::POWERCONSTRUCT,
    Abilities::RKSSYSTEM,
    Abilities::SCHOOLING,
    Abilities::SHIELDSDOWN,
    Abilities::STANCECHANGE,
    Abilities::TERASHIFT,
    Abilities::ZENMODE,
    Abilities::ZEROTOHERO,
];

/// Whether the target's Disguise would take this damaging hit in its place
pub fn disguise_takes_hit(
    state: &State,
    choice: &Choice,
    attacking_side_ref: &SideReference,
) -> bool {
    let (attacking_side, defending_side) = state.get_both_sides_immutable(attacking_side_ref);
    let attacker = attacking_side.get_active_immutable();
    let defending_pkmn = defending_side.get_active_immutable();
    // Scrappy hits the Ghost
    let hits_ghosts = matches!(attacker.ability, Abilities::SCRAPPY | Abilities::MINDSEYE)
        && matches!(
            choice.move_type,
            PokemonType::NORMAL | PokemonType::FIGHTING
        );
    defending_pkmn.ability == Abilities::DISGUISE
        && matches!(
            defending_pkmn.id,
            PokemonName::MIMIKYU | PokemonName::MIMIKYUTOTEM
        )
        && matches!(
            choice.category,
            MoveCategory::Physical | MoveCategory::Special
        )
        && !substitute_stops(choice, attacker, defending_side)
        && (hits_ghosts || type_effectiveness_modifier(&choice.move_type, defending_pkmn) != 0.0)
        && !ignores_target_ability(
            attacking_side.get_active_immutable(),
            choice,
            &defending_pkmn.ability,
        )
}

/// Disguise takes a damaging hit that lands on Mimikyu in its place: the disguise breaks and, from
/// gen 8, Mimikyu loses 1/8 of its HP. The move's other effects still apply. Returns whether it did.
pub fn disguise_absorbs_hit(
    state: &mut State,
    choice: &Choice,
    attacking_side_ref: &SideReference,
    instructions: &mut StateInstructions,
) -> bool {
    if !disguise_takes_hit(state, choice, attacking_side_ref) {
        return false;
    }
    let defending_side_ref = attacking_side_ref.get_other_side();
    let defending_pkmn = state.get_side(&defending_side_ref).get_active();
    instructions
        .instruction_list
        .push(Instruction::FormeChange(FormeChangeInstruction {
            side_ref: defending_side_ref,
            name_change: PokemonName::MIMIKYUBUSTED as i16 - defending_pkmn.id as i16,
        }));
    defending_pkmn.id = PokemonName::MIMIKYUBUSTED;
    types_of_new_forme(defending_pkmn, defending_side_ref, instructions);
    #[cfg(any(feature = "gen8", feature = "gen9", feature = "champions"))]
    {
        let dmg = cmp::min(defending_pkmn.hp, defending_pkmn.maxhp / 8);
        instructions
            .instruction_list
            .push(Instruction::Damage(DamageInstruction {
                side_ref: defending_side_ref,
                damage_amount: dmg,
            }));
        defending_pkmn.hp -= dmg;
    }
    true
}

/// A Pokemon that changes forme has its own types again, whatever Soak had made of them
fn types_of_new_forme(
    pkmn: &mut Pokemon,
    side_ref: SideReference,
    instructions: &mut StateInstructions,
) {
    if pkmn.types != pkmn.base_types && !pkmn.mega_evolved {
        instructions
            .instruction_list
            .push(Instruction::ChangeType(ChangeType {
                side_ref,
                new_types: pkmn.base_types,
                old_types: pkmn.types,
            }));
        pkmn.types = pkmn.base_types;
    }
}

pub fn ignores_target_ability(
    attacking_pkmn: &Pokemon,
    choice: &Choice,
    target_ability: &Abilities,
) -> bool {
    (attacking_pkmn.ability == Abilities::MOLDBREAKER
        || choice.move_id == Choices::MOONGEISTBEAM
        || choice.move_id == Choices::PHOTONGEYSER
        || choice.move_id == Choices::SUNSTEELSTRIKE
        || (attacking_pkmn.ability == Abilities::MYCELIUMMIGHT
            && choice.category == MoveCategory::Status)
        || attacking_pkmn.ability == Abilities::TERAVOLT
        || attacking_pkmn.ability == Abilities::TURBOBLAZE)
        && mold_breaker_ignores(target_ability)
}

// https://bulbapedia.bulbagarden.net/wiki/Ignoring_Abilities#Ignorable_Abilities
fn mold_breaker_ignores(ability: &Abilities) -> bool {
    match ability {
        Abilities::BATTLEARMOR
        | Abilities::CLEARBODY
        | Abilities::ARMORTAIL
        | Abilities::EARTHEATER
        | Abilities::GUARDDOG
        | Abilities::GOODASGOLD
        | Abilities::ILLUMINATE
        | Abilities::MINDSEYE
        | Abilities::PURIFYINGSALT
        | Abilities::TERASHELL
        | Abilities::THERMALEXCHANGE
        | Abilities::WELLBAKEDBODY
        | Abilities::DAMP
        | Abilities::DRYSKIN
        | Abilities::FILTER
        | Abilities::FLASHFIRE
        | Abilities::FLOWERGIFT
        | Abilities::HEATPROOF
        | Abilities::HYPERCUTTER
        | Abilities::IMMUNITY
        | Abilities::INNERFOCUS
        | Abilities::INSOMNIA
        | Abilities::KEENEYE
        | Abilities::LEAFGUARD
        | Abilities::LEVITATE
        | Abilities::EELEVATE
        | Abilities::LIGHTNINGROD
        | Abilities::LIMBER
        | Abilities::MAGMAARMOR
        | Abilities::MARVELSCALE
        | Abilities::MOTORDRIVE
        | Abilities::WINDRIDER
        | Abilities::OBLIVIOUS
        | Abilities::OWNTEMPO
        | Abilities::SANDVEIL
        | Abilities::SHELLARMOR
        | Abilities::SHIELDDUST
        | Abilities::SIMPLE
        | Abilities::SNOWCLOAK
        | Abilities::SOLIDROCK
        | Abilities::SOUNDPROOF
        | Abilities::STICKYHOLD
        | Abilities::STORMDRAIN
        | Abilities::STURDY
        | Abilities::SUCTIONCUPS
        | Abilities::TANGLEDFEET
        | Abilities::THICKFAT
        | Abilities::UNAWARE
        | Abilities::VITALSPIRIT
        | Abilities::VOLTABSORB
        | Abilities::WATERABSORB
        | Abilities::WATERVEIL
        | Abilities::WHITESMOKE
        | Abilities::WONDERGUARD
        | Abilities::BIGPECKS
        | Abilities::CONTRARY
        | Abilities::FRIENDGUARD
        | Abilities::HEAVYMETAL
        | Abilities::LIGHTMETAL
        | Abilities::MAGICBOUNCE
        | Abilities::MULTISCALE
        | Abilities::SAPSIPPER
        | Abilities::TELEPATHY
        | Abilities::WONDERSKIN
        | Abilities::AURABREAK
        | Abilities::AROMAVEIL
        | Abilities::BULLETPROOF
        | Abilities::FLOWERVEIL
        | Abilities::FURCOAT
        | Abilities::OVERCOAT
        | Abilities::SWEETVEIL
        | Abilities::DAZZLING
        | Abilities::DISGUISE
        | Abilities::FLUFFY
        | Abilities::AURAGUARD
        | Abilities::QUEENLYMAJESTY
        | Abilities::WATERBUBBLE
        | Abilities::ICESCALES
        | Abilities::ICEFACE
        | Abilities::MIRRORARMOR
        | Abilities::PASTELVEIL
        | Abilities::PUNKROCK
        | Abilities::GRASSPELT => true,
        // the auras could only be ignored before gen8
        #[cfg(any(feature = "gen6", feature = "gen7"))]
        Abilities::DARKAURA | Abilities::FAIRYAURA => true,
        _ => false,
    }
}

fn protosynthesus_or_quarkdrive_on_switch_in(
    thing_is_active: bool,
    volatile: PokemonVolatileStatus,
    instructions: &mut StateInstructions,
    attacking_side: &mut Side,
    side_ref: &SideReference,
) {
    let active_pkmn = attacking_side.get_active();
    if thing_is_active {
        instructions
            .instruction_list
            .push(Instruction::ApplyVolatileStatus(
                ApplyVolatileStatusInstruction {
                    side_ref: *side_ref,
                    volatile_status: volatile,
                },
            ));
        attacking_side.volatile_statuses.insert(volatile);
    } else if active_pkmn.item == Items::BOOSTERENERGY {
        instructions
            .instruction_list
            .push(Instruction::ChangeItem(ChangeItemInstruction {
                side_ref: *side_ref,
                item_change: Items::NONE as i16 - Items::BOOSTERENERGY as i16,
            }));
        instructions
            .instruction_list
            .push(Instruction::ApplyVolatileStatus(
                ApplyVolatileStatusInstruction {
                    side_ref: *side_ref,
                    volatile_status: volatile,
                },
            ));
        active_pkmn.item = Items::NONE;
        attacking_side.volatile_statuses.insert(volatile);
    }
}

fn protosynthesis_volatile_from_side(side: &Side) -> PokemonVolatileStatus {
    match side.calculate_highest_stat() {
        PokemonBoostableStat::Attack => PokemonVolatileStatus::PROTOSYNTHESISATK,
        PokemonBoostableStat::Defense => PokemonVolatileStatus::PROTOSYNTHESISDEF,
        PokemonBoostableStat::SpecialAttack => PokemonVolatileStatus::PROTOSYNTHESISSPA,
        PokemonBoostableStat::SpecialDefense => PokemonVolatileStatus::PROTOSYNTHESISSPD,
        PokemonBoostableStat::Speed => PokemonVolatileStatus::PROTOSYNTHESISSPE,
        _ => panic!("Invalid stat for protosynthesis"),
    }
}

fn quarkdrive_volatile_from_side(side: &Side) -> PokemonVolatileStatus {
    match side.calculate_highest_stat() {
        PokemonBoostableStat::Attack => PokemonVolatileStatus::QUARKDRIVEATK,
        PokemonBoostableStat::Defense => PokemonVolatileStatus::QUARKDRIVEDEF,
        PokemonBoostableStat::SpecialAttack => PokemonVolatileStatus::QUARKDRIVESPA,
        PokemonBoostableStat::SpecialDefense => PokemonVolatileStatus::QUARKDRIVESPD,
        PokemonBoostableStat::Speed => PokemonVolatileStatus::QUARKDRIVESPE,
        _ => panic!("Invalid stat for quarkdrive"),
    }
}

pub fn ability_before_move(
    state: &mut State,
    choice: &mut Choice,
    defender_choice: &Choice,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let remembers_last_move = state.use_last_used_move;
    let (attacking_side, defending_side) = state.get_both_sides(side_ref);
    let transformed = attacking_side
        .volatile_statuses
        .contains(&PokemonVolatileStatus::TRANSFORM);
    let active_pkmn = attacking_side.get_active();
    let defending_pkmn = defending_side.get_active();

    match defending_pkmn.ability {
        Abilities::NEUTRALIZINGGAS => {
            return;
        }
        // Incomplete: IceFace should not stop secondaries, but setting base_power to 0 makes
        // secondaries not apply in this engine
        Abilities::ICEFACE => {
            if defending_pkmn.id == PokemonName::EISCUE
                && choice.category == MoveCategory::Physical
                && !ignores_target_ability(active_pkmn, choice, &defending_pkmn.ability)
            {
                // hacky - changing the move to a status move makes it do no
                // damage but preserve secondary effects
                // due to some bad choices I made I cannot just set base_power to 0
                choice.category = MoveCategory::Status;
                instructions.instruction_list.push(Instruction::FormeChange(
                    FormeChangeInstruction {
                        side_ref: side_ref.get_other_side(),
                        name_change: PokemonName::EISCUENOICE as i16 - defending_pkmn.id as i16,
                    },
                ));
                defending_pkmn.id = PokemonName::EISCUENOICE;
                defending_pkmn.recalculate_stats(&side_ref.get_other_side(), instructions);
            }
        }
        _ => {}
    }
    match active_pkmn.ability {
        // Aegislash attacks in Blade Forme and goes back to Shield Forme for King's Shield; a
        // Pokemon transformed into it does not
        Abilities::STANCECHANGE if !transformed => {
            let new_forme = match active_pkmn.id {
                PokemonName::AEGISLASH if choice.category != MoveCategory::Status => {
                    PokemonName::AEGISLASHBLADE
                }
                PokemonName::AEGISLASHBLADE if choice.move_id == Choices::KINGSSHIELD => {
                    PokemonName::AEGISLASH
                }
                _ => active_pkmn.id,
            };
            if new_forme != active_pkmn.id {
                instructions.instruction_list.push(Instruction::FormeChange(
                    FormeChangeInstruction {
                        side_ref: *side_ref,
                        name_change: new_forme as i16 - active_pkmn.id as i16,
                    },
                ));
                active_pkmn.id = new_forme;
                active_pkmn.recalculate_stats(side_ref, instructions);
                types_of_new_forme(active_pkmn, *side_ref, instructions);
            }
        }
        Abilities::GULPMISSILE => {
            if active_pkmn.id == PokemonName::CRAMORANT
                && (choice.move_id == Choices::SURF || choice.move_id == Choices::DIVE)
            {
                let new_forme = if active_pkmn.hp > active_pkmn.maxhp / 2 {
                    PokemonName::CRAMORANTGULPING
                } else {
                    PokemonName::CRAMORANTGORGING
                };
                instructions.instruction_list.push(Instruction::FormeChange(
                    FormeChangeInstruction {
                        side_ref: *side_ref,
                        name_change: new_forme as i16 - active_pkmn.id as i16,
                    },
                ));
                active_pkmn.id = new_forme;
            }
        }
        #[cfg(any(feature = "gen9", feature = "champions"))]
        Abilities::PROTEAN | Abilities::LIBERO => {
            // a move that fails as it is tried, or that only charges, does not change the type
            let user = attacking_side.get_active_immutable();
            let power_herb = user.item == Items::POWERHERB;
            if !fails_as_tried(
                choice,
                defender_choice,
                attacking_side,
                defending_side,
                remembers_last_move,
            ) && (!choice.flags.charge || power_herb)
                && choice.move_type != PokemonType::TYPELESS
                && !attacking_side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::TYPECHANGE)
            {
                let active_pkmn = attacking_side.get_active();
                if !is_only_type(active_pkmn, choice.move_type) && !active_pkmn.terastallized {
                    instructions
                        .instruction_list
                        .push(Instruction::ChangeType(ChangeType {
                            side_ref: *side_ref,
                            new_types: (choice.move_type, PokemonType::TYPELESS),
                            old_types: active_pkmn.types,
                        }));
                    active_pkmn.types = (choice.move_type, PokemonType::TYPELESS);

                    instructions
                        .instruction_list
                        .push(Instruction::ApplyVolatileStatus(
                            ApplyVolatileStatusInstruction {
                                side_ref: *side_ref,
                                volatile_status: PokemonVolatileStatus::TYPECHANGE,
                            },
                        ));
                    attacking_side
                        .volatile_statuses
                        .insert(PokemonVolatileStatus::TYPECHANGE);
                }
            }
        }
        #[cfg(any(feature = "gen6", feature = "gen7", feature = "gen8"))]
        Abilities::PROTEAN | Abilities::LIBERO => {
            if !fails_before_type_change(choice, defender_choice)
                && !is_only_type(active_pkmn, choice.move_type)
                && !active_pkmn.terastallized
            {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeType(ChangeType {
                        side_ref: *side_ref,
                        new_types: (choice.move_type, PokemonType::TYPELESS),
                        old_types: active_pkmn.types,
                    }));
                active_pkmn.types = (choice.move_type, PokemonType::TYPELESS);
                if !attacking_side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::TYPECHANGE)
                {
                    instructions
                        .instruction_list
                        .push(Instruction::ApplyVolatileStatus(
                            ApplyVolatileStatusInstruction {
                                side_ref: *side_ref,
                                volatile_status: PokemonVolatileStatus::TYPECHANGE,
                            },
                        ));
                    attacking_side
                        .volatile_statuses
                        .insert(PokemonVolatileStatus::TYPECHANGE);
                }
            }
        }
        Abilities::GORILLATACTICS => {
            let ins = get_choice_move_disable_instructions(active_pkmn, side_ref, &choice.move_id);
            for i in ins {
                state.apply_one_instruction(&i);
                instructions.instruction_list.push(i);
            }
        }
        _ => {}
    }
}

pub fn ability_after_damage_hit(
    state: &mut State,
    choice: &mut Choice,
    side_ref: &SideReference,
    damage_dealt: i16,
    instructions: &mut StateInstructions,
) {
    let (attacking_side, defending_side) = state.get_both_sides(side_ref);
    let active_pkmn = attacking_side.get_active();
    if defending_side.get_active_immutable().ability == Abilities::NEUTRALIZINGGAS
        || active_pkmn.ability == Abilities::NEUTRALIZINGGAS
    {
        return;
    }
    // the touch costs it its ability before a knock-out can raise anything
    let lost_on_touch = choice.flags.contact
        && !CANNOT_LOSE.contains(&active_pkmn.ability)
        && matches!(
            defending_side.get_active_immutable().ability,
            Abilities::MUMMY | Abilities::LINGERINGAROMA | Abilities::WANDERINGSPIRIT
        );
    match active_pkmn.ability {
        // once in a battle, and not for the last knock-out
        Abilities::BATTLEBOND => {
            if damage_dealt > 0
                && defending_side.get_active_immutable().hp == 0
                && defending_side.pokemon.into_iter().any(|p| p.hp > 0)
            {
                let user = attacking_side.get_active();
                let ability_change = Abilities::NOABILITY as i16 - Abilities::BATTLEBOND as i16;
                let used_up = ChangeAbilityInstruction {
                    side_ref: *side_ref,
                    ability_change,
                };
                instructions
                    .instruction_list
                    .push(Instruction::ChangeAbility(used_up.clone()));
                user.ability = Abilities::NOABILITY;
                if user.base_ability == Abilities::BATTLEBOND {
                    instructions
                        .instruction_list
                        .push(Instruction::ChangeBaseAbility(used_up));
                    user.base_ability = Abilities::NOABILITY;
                }
                apply_boost_instruction(
                    attacking_side,
                    &PokemonBoostableStat::Attack,
                    &1,
                    side_ref,
                    side_ref,
                    instructions,
                );
                apply_boost_instruction(
                    attacking_side,
                    &PokemonBoostableStat::SpecialAttack,
                    &1,
                    side_ref,
                    side_ref,
                    instructions,
                );
                apply_boost_instruction(
                    attacking_side,
                    &PokemonBoostableStat::Speed,
                    &1,
                    side_ref,
                    side_ref,
                    instructions,
                );
            }
        }
        Abilities::MAGICIAN => {
            let defending_pkmn = defending_side.get_active();
            if damage_dealt > 0
                && defending_pkmn.item_can_be_removed()
                && active_pkmn.item == Items::NONE
            {
                instructions.instruction_list.push(Instruction::ChangeItem(
                    ChangeItemInstruction {
                        side_ref: *side_ref,
                        item_change: defending_pkmn.item as i16 - active_pkmn.item as i16,
                    },
                ));
                active_pkmn.item = defending_pkmn.item;
                let stolen = defending_pkmn.item;
                instructions.instruction_list.push(Instruction::ChangeItem(
                    ChangeItemInstruction {
                        side_ref: side_ref.get_other_side(),
                        item_change: Items::NONE as i16 - stolen as i16,
                    },
                ));
                defending_pkmn.item = Items::NONE;
                release_choice_lock(
                    defending_side,
                    side_ref.get_other_side(),
                    stolen,
                    instructions,
                );
            }
        }
        Abilities::MOXIE | Abilities::CHILLINGNEIGH | Abilities::ASONEGLASTRIER => {
            if damage_dealt > 0 && !lost_on_touch && defending_side.get_active_immutable().hp == 0 {
                apply_boost_instruction(
                    attacking_side,
                    &PokemonBoostableStat::Attack,
                    &1,
                    side_ref,
                    side_ref,
                    instructions,
                );
            }
        }
        Abilities::GRIMNEIGH | Abilities::ASONESPECTRIER => {
            if damage_dealt > 0 && !lost_on_touch && defending_side.get_active_immutable().hp == 0 {
                apply_boost_instruction(
                    attacking_side,
                    &PokemonBoostableStat::SpecialAttack,
                    &1,
                    side_ref,
                    side_ref,
                    instructions,
                );
            }
        }
        Abilities::BEASTBOOST | Abilities::EELEVATE => {
            if damage_dealt > 0 && !lost_on_touch && defending_side.get_active_immutable().hp == 0 {
                // Eelevate goes by the stats without their stages
                let highest_stat = &if active_pkmn.ability == Abilities::EELEVATE {
                    attacking_side.get_active_immutable().highest_stat()
                } else {
                    attacking_side.calculate_highest_stat()
                };
                apply_boost_instruction(
                    attacking_side,
                    highest_stat,
                    &1,
                    side_ref,
                    side_ref,
                    instructions,
                );
            }
        }
        _ => {}
    }
    let (attacking_side, defending_side) = state.get_both_sides(side_ref);
    let attacking_pkmn = attacking_side.get_active();
    let defending_pkmn = defending_side.get_active();
    // the ability Wandering Spirit gives its holder starts, as an Intimidate does on switching in
    let mut holder_gained_ability = false;
    match defending_pkmn.ability {
        // the hit breaks it
        Abilities::ILLUSION => {
            if defending_side
                .volatile_statuses
                .remove_with_check(&PokemonVolatileStatus::ILLUSION)
            {
                instructions
                    .instruction_list
                    .push(Instruction::RemoveVolatileStatus(
                        RemoveVolatileStatusInstruction {
                            side_ref: side_ref.get_other_side(),
                            volatile_status: PokemonVolatileStatus::ILLUSION,
                        },
                    ));
            }
        }
        // Mummy: generate_instructions::spread_mummy
        // the drop is the holder's doing: Clear Body stops it, Defiant answers it
        // and a Substitute of the attacker's does not keep it off
        Abilities::GOOEY if choice.flags.contact => {
            let sheltered = attacking_side
                .volatile_statuses
                .remove_with_check(&PokemonVolatileStatus::SUBSTITUTE);
            apply_boost_instruction(
                attacking_side,
                &PokemonBoostableStat::Speed,
                &-1,
                &side_ref.get_other_side(),
                side_ref,
                instructions,
            );
            if sheltered {
                attacking_side
                    .volatile_statuses
                    .insert(PokemonVolatileStatus::SUBSTITUTE);
            }
        }
        // swaps abilities with a Pokemon that makes contact
        Abilities::WANDERINGSPIRIT
            if choice.flags.contact
                && attacking_pkmn.ability != Abilities::WANDERINGSPIRIT
                && !CANNOT_SKILL_SWAP.contains(&attacking_pkmn.ability) =>
        {
            holder_gained_ability = true;
            let attacker_ability = attacking_pkmn.ability;
            instructions
                .instruction_list
                .push(Instruction::ChangeAbility(ChangeAbilityInstruction {
                    side_ref: *side_ref,
                    ability_change: Abilities::WANDERINGSPIRIT as i16 - attacker_ability as i16,
                }));
            attacking_pkmn.ability = Abilities::WANDERINGSPIRIT;
            instructions
                .instruction_list
                .push(Instruction::ChangeAbility(ChangeAbilityInstruction {
                    side_ref: side_ref.get_other_side(),
                    ability_change: attacker_ability as i16 - Abilities::WANDERINGSPIRIT as i16,
                }));
            defending_pkmn.ability = attacker_ability;
        }
        Abilities::GULPMISSILE => {
            if damage_dealt > 0
                && [PokemonName::CRAMORANTGORGING, PokemonName::CRAMORANTGULPING]
                    .contains(&defending_pkmn.id)
            {
                instructions.instruction_list.push(Instruction::FormeChange(
                    FormeChangeInstruction {
                        side_ref: side_ref.get_other_side(),
                        name_change: PokemonName::CRAMORANT as i16 - defending_pkmn.id as i16,
                    },
                ));

                let damage_dealt = cmp::min(attacking_pkmn.maxhp / 4, attacking_pkmn.hp);
                instructions
                    .instruction_list
                    .push(Instruction::Damage(DamageInstruction {
                        side_ref: *side_ref,
                        damage_amount: damage_dealt,
                    }));
                attacking_pkmn.hp -= damage_dealt;

                if defending_pkmn.id == PokemonName::CRAMORANTGULPING {
                    defending_pkmn.id = PokemonName::CRAMORANT;
                    apply_boost_instruction(
                        attacking_side,
                        &PokemonBoostableStat::Defense,
                        &-1,
                        &side_ref.get_other_side(),
                        side_ref,
                        instructions,
                    );
                } else if defending_pkmn.id == PokemonName::CRAMORANTGORGING {
                    defending_pkmn.id = PokemonName::CRAMORANT;
                    choice.add_or_create_secondaries(Secondary {
                        chance: 100.0,
                        target: MoveTarget::User,
                        effect: Effect::Status(PokemonStatus::PARALYZE),
                    })
                }
            }
        }
        Abilities::COLORCHANGE => {
            if damage_dealt > 0
                && defending_pkmn.hp != 0
                && !defending_pkmn.has_type(&choice.move_type)
            {
                let change_type_instruction = Instruction::ChangeType(ChangeType {
                    side_ref: side_ref.get_other_side(),
                    new_types: (choice.move_type, PokemonType::TYPELESS),
                    old_types: defending_pkmn.types,
                });
                defending_pkmn.types = (choice.move_type, PokemonType::TYPELESS);
                instructions.instruction_list.push(change_type_instruction);
            }
        }
        Abilities::STAMINA => {
            if damage_dealt > 0 && defending_pkmn.hp != 0 {
                apply_boost_instruction(
                    defending_side,
                    &PokemonBoostableStat::Defense,
                    &1,
                    side_ref,
                    &side_ref.get_other_side(),
                    instructions,
                );
            }
        }
        Abilities::COTTONDOWN => {
            if damage_dealt > 0 {
                apply_boost_instruction(
                    attacking_side,
                    &PokemonBoostableStat::Speed,
                    &-1,
                    &side_ref.get_other_side(),
                    side_ref,
                    instructions,
                );
            }
        }
        Abilities::SANDSPIT => {
            let holder = state.get_side_immutable(side_ref).get_active_immutable();
            let turns = weather_turns(holder.item, Weather::SAND, WEATHER_ABILITY_TURNS);
            if damage_dealt > 0
                && state.weather.weather_type != Weather::SAND
                && !state.weather.strong_winds_block_weather()
            {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeWeather(ChangeWeather {
                        new_weather: Weather::SAND,
                        new_weather_turns_remaining: turns,
                        previous_weather: state.weather.weather_type,
                        previous_weather_turns_remaining: state.weather.turns_remaining,
                    }));
                state.weather.weather_type = Weather::SAND;
                state.weather.turns_remaining = turns;
            }
        }
        Abilities::ELECTROMORPHOSIS => {
            if damage_dealt > 0
                && defending_pkmn.hp != 0
                && !defending_side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::CHARGE)
            {
                defending_side
                    .volatile_statuses
                    .insert(PokemonVolatileStatus::CHARGE);
                instructions
                    .instruction_list
                    .push(Instruction::ApplyVolatileStatus(
                        ApplyVolatileStatusInstruction {
                            side_ref: side_ref.get_other_side(),
                            volatile_status: PokemonVolatileStatus::CHARGE,
                        },
                    ));
            }
        }
        Abilities::SEEDSOWER => {
            let turns = terrain_turns(
                state
                    .get_side_immutable(side_ref)
                    .get_active_immutable()
                    .item,
            );
            if damage_dealt > 0 && state.terrain.terrain_type != Terrain::GRASSYTERRAIN {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeTerrain(ChangeTerrain {
                        new_terrain: Terrain::GRASSYTERRAIN,
                        new_terrain_turns_remaining: turns,
                        previous_terrain: state.terrain.terrain_type,
                        previous_terrain_turns_remaining: state.terrain.turns_remaining,
                    }));
                state.terrain.terrain_type = Terrain::GRASSYTERRAIN;
                state.terrain.turns_remaining = turns;
                types_by_mimicry(state, instructions);
            }
        }
        Abilities::TOXICDEBRIS => {
            // Not complete: Toxic Spikes are not applied if a substitute is hit
            if damage_dealt > 0 && choice.category == MoveCategory::Physical {
                generate_instructions_from_increment_side_condition(
                    state,
                    &SideCondition {
                        target: MoveTarget::Opponent,
                        condition: PokemonSideCondition::ToxicSpikes,
                    },
                    &side_ref.get_other_side(),
                    instructions,
                );
            }
        }
        Abilities::BERSERK => {
            if damage_dealt > 0
                && defending_pkmn.hp <= defending_pkmn.maxhp / 2
                && defending_pkmn.hp + damage_dealt > defending_pkmn.maxhp / 2
            {
                apply_boost_instruction(
                    defending_side,
                    &PokemonBoostableStat::SpecialAttack,
                    &1,
                    &side_ref.get_other_side(),
                    &side_ref.get_other_side(),
                    instructions,
                );
            }
        }
        Abilities::ROUGHSKIN | Abilities::IRONBARBS => {
            if damage_dealt > 0 && choice.flags.contact {
                let damage_dealt = cmp::min(attacking_pkmn.maxhp / 8, attacking_pkmn.hp);

                instructions
                    .instruction_list
                    .push(Instruction::Damage(DamageInstruction {
                        side_ref: *side_ref,
                        damage_amount: damage_dealt,
                    }));
                attacking_pkmn.hp -= damage_dealt;
            }
        }
        Abilities::AFTERMATH => {
            if damage_dealt > 0
                && defending_side.get_active_immutable().hp == 0
                && choice.flags.contact
            {
                let damage_dealt = cmp::min(attacking_pkmn.maxhp / 4, attacking_pkmn.hp);
                instructions
                    .instruction_list
                    .push(Instruction::Damage(DamageInstruction {
                        side_ref: *side_ref,
                        damage_amount: damage_dealt,
                    }));
                attacking_pkmn.hp -= damage_dealt;
            }
        }
        Abilities::PERISHBODY => {
            if damage_dealt > 0 && choice.flags.contact {
                for side_ref in [SideReference::SideOne, SideReference::SideTwo] {
                    let side = state.get_side(&side_ref);
                    let pkmn = side.get_active();
                    if pkmn.hp != 0
                        && pkmn.ability != Abilities::SOUNDPROOF
                        && !(side
                            .volatile_statuses
                            .contains(&PokemonVolatileStatus::PERISH4)
                            || side
                                .volatile_statuses
                                .contains(&PokemonVolatileStatus::PERISH3)
                            || side
                                .volatile_statuses
                                .contains(&PokemonVolatileStatus::PERISH2)
                            || side
                                .volatile_statuses
                                .contains(&PokemonVolatileStatus::PERISH1))
                    {
                        instructions
                            .instruction_list
                            .push(Instruction::ApplyVolatileStatus(
                                ApplyVolatileStatusInstruction {
                                    side_ref: side_ref,
                                    volatile_status: PokemonVolatileStatus::PERISH4,
                                },
                            ));
                        side.volatile_statuses
                            .insert(PokemonVolatileStatus::PERISH4);
                    }
                }
            }
        }
        _ => {}
    }
    if holder_gained_ability {
        ability_on_switch_in(state, &side_ref.get_other_side(), instructions);
    }
}

pub fn ability_on_switch_out(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let (attacking_side, defending_side) = state.get_both_sides(side_ref);
    let active_pkmn = attacking_side.get_active();
    if defending_side.get_active_immutable().ability == Abilities::NEUTRALIZINGGAS {
        return;
    }
    match active_pkmn.ability {
        Abilities::GULPMISSILE if active_pkmn.base_ability == Abilities::GULPMISSILE => {
            if active_pkmn.id != PokemonName::CRAMORANT {
                instructions.instruction_list.push(Instruction::FormeChange(
                    FormeChangeInstruction {
                        side_ref: *side_ref,
                        name_change: PokemonName::CRAMORANT as i16 - active_pkmn.id as i16,
                    },
                ));
                active_pkmn.id = PokemonName::CRAMORANT;
            }
        }
        Abilities::STANCECHANGE => {
            if active_pkmn.id == PokemonName::AEGISLASHBLADE {
                instructions.instruction_list.push(Instruction::FormeChange(
                    FormeChangeInstruction {
                        side_ref: *side_ref,
                        name_change: PokemonName::AEGISLASH as i16 - active_pkmn.id as i16,
                    },
                ));
                active_pkmn.id = PokemonName::AEGISLASH;
                active_pkmn.recalculate_stats(side_ref, instructions);
            }
        }
        Abilities::ZEROTOHERO => {
            // one that has fainted is replaced, and stays what it was
            if active_pkmn.id == PokemonName::PALAFIN && active_pkmn.hp > 0 {
                instructions.instruction_list.push(Instruction::FormeChange(
                    FormeChangeInstruction {
                        side_ref: *side_ref,
                        name_change: PokemonName::PALAFINHERO as i16 - active_pkmn.id as i16,
                    },
                ));
                active_pkmn.id = PokemonName::PALAFINHERO;
                active_pkmn.recalculate_stats(side_ref, instructions);
                let change_hg =
                    PALAFIN_HERO_WEIGHT_HG - (active_pkmn.weight_kg * 10.0).round() as i16;
                if change_hg != 0 {
                    instructions
                        .instruction_list
                        .push(Instruction::ChangeWeight(ChangeWeightInstruction {
                            side_ref: *side_ref,
                            change_hg,
                        }));
                    active_pkmn.weight_kg = PALAFIN_HERO_WEIGHT_HG as f32 / 10.0;
                }
            }
        }
        Abilities::HUNGERSWITCH => {
            if active_pkmn.id == PokemonName::MORPEKOHANGRY && !active_pkmn.terastallized {
                instructions.instruction_list.push(Instruction::FormeChange(
                    FormeChangeInstruction {
                        side_ref: *side_ref,
                        name_change: PokemonName::MORPEKO as i16 - active_pkmn.id as i16,
                    },
                ));
                active_pkmn.id = PokemonName::MORPEKO;
            }
        }
        Abilities::NATURALCURE => {
            if active_pkmn.status != PokemonStatus::NONE {
                // with the turns slept: the next sleep starts from none
                let cured_index = attacking_side.active_index;
                add_remove_status_instructions(
                    instructions,
                    cured_index,
                    *side_ref,
                    attacking_side,
                );
            }
        }
        Abilities::REGENERATOR => {
            let hp_recovered = cmp::min(active_pkmn.maxhp / 3, active_pkmn.maxhp - active_pkmn.hp);

            if hp_recovered > 0 && active_pkmn.hp > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::Heal(HealInstruction {
                        side_ref: *side_ref,
                        heal_amount: hp_recovered,
                    }));
                active_pkmn.hp += hp_recovered;
            }
        }
        Abilities::PRIMORDIALSEA => {
            if state.weather.weather_type == Weather::HEAVYRAIN {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeWeather(ChangeWeather {
                        new_weather: Weather::NONE,
                        new_weather_turns_remaining: -1,
                        previous_weather: state.weather.weather_type,
                        previous_weather_turns_remaining: state.weather.turns_remaining,
                    }));
                state.weather.weather_type = Weather::NONE;
                state.weather.turns_remaining = -1;
            }
        }
        Abilities::DESOLATELAND => {
            if state.weather.weather_type == Weather::HARSHSUN {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeWeather(ChangeWeather {
                        new_weather: Weather::NONE,
                        new_weather_turns_remaining: -1,
                        previous_weather: state.weather.weather_type,
                        previous_weather_turns_remaining: state.weather.turns_remaining,
                    }));
                state.weather.weather_type = Weather::NONE;
                state.weather.turns_remaining = -1;
            }
        }
        Abilities::DELTASTREAM => {
            if state.weather.weather_type == Weather::DELTASTREAM {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeWeather(ChangeWeather {
                        new_weather: Weather::NONE,
                        new_weather_turns_remaining: -1,
                        previous_weather: state.weather.weather_type,
                        previous_weather_turns_remaining: state.weather.turns_remaining,
                    }));
                state.weather.weather_type = Weather::NONE;
                state.weather.turns_remaining = -1;
            }
        }
        _ => {}
    }

    // revert ability on switch-out to base_ability if they are not the same
    let active_pkmn = state.get_side(side_ref).get_active();
    if active_pkmn.ability != active_pkmn.base_ability {
        instructions
            .instruction_list
            .push(Instruction::ChangeAbility(ChangeAbilityInstruction {
                side_ref: *side_ref,
                ability_change: active_pkmn.base_ability as i16 - active_pkmn.ability as i16,
            }));
        active_pkmn.ability = active_pkmn.base_ability;
    }
}

pub fn ability_end_of_turn(
    state: &mut State,
    side_ref: &SideReference,
    shed_skin_cures: bool,
    instructions: &mut StateInstructions,
) {
    let (attacking_side, defending_side) = state.get_both_sides(side_ref);
    let active_pkmn = attacking_side.get_active();
    if defending_side.get_active_immutable().ability == Abilities::NEUTRALIZINGGAS {
        return;
    }
    // a Heal Block stops what would heal
    let heals = matches!(
        active_pkmn.ability,
        Abilities::ICEBODY | Abilities::RAINDISH
    );
    if heals
        && attacking_side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::HEALBLOCK)
    {
        return;
    }
    let active_pkmn = attacking_side.get_active();
    match active_pkmn.ability {
        Abilities::SOLARPOWER => {
            if state.weather_is_active(&Weather::HARSHSUN) || state.weather_is_active(&Weather::SUN)
            {
                let active_pkmn = state.get_side(side_ref).get_active();
                let damage_dealt = cmp::min(active_pkmn.maxhp / 8, active_pkmn.hp);
                if damage_dealt > 0 {
                    instructions
                        .instruction_list
                        .push(Instruction::Damage(DamageInstruction {
                            side_ref: *side_ref,
                            damage_amount: damage_dealt,
                        }));
                    active_pkmn.hp -= damage_dealt;
                }
            }
        }
        Abilities::ICEBODY => {
            if state.weather_is_active(&Weather::HAIL) || state.weather_is_active(&Weather::SNOW) {
                let active_pkmn = state.get_side(side_ref).get_active();
                let health_recovered =
                    cmp::min(active_pkmn.maxhp / 16, active_pkmn.maxhp - active_pkmn.hp);
                if health_recovered > 0 {
                    instructions
                        .instruction_list
                        .push(Instruction::Heal(HealInstruction {
                            side_ref: *side_ref,
                            heal_amount: health_recovered,
                        }));
                    active_pkmn.hp += health_recovered;
                }
            }
        }
        Abilities::RAINDISH => {
            if state.weather_is_active(&Weather::RAIN)
                || state.weather_is_active(&Weather::HEAVYRAIN)
            {
                let active_pkmn = state.get_side(side_ref).get_active();
                let health_recovered =
                    cmp::min(active_pkmn.maxhp / 16, active_pkmn.maxhp - active_pkmn.hp);
                if health_recovered > 0 {
                    instructions
                        .instruction_list
                        .push(Instruction::Heal(HealInstruction {
                            side_ref: *side_ref,
                            heal_amount: health_recovered,
                        }));
                    active_pkmn.hp += health_recovered;
                }
            }
        }
        Abilities::DRYSKIN => {
            if state.weather_is_active(&Weather::SUN) || state.weather_is_active(&Weather::HARSHSUN)
            {
                let active_pkmn = state.get_side(side_ref).get_active();
                let damage_dealt = cmp::min(active_pkmn.maxhp / 8, active_pkmn.hp);
                instructions
                    .instruction_list
                    .push(Instruction::Damage(DamageInstruction {
                        side_ref: *side_ref,
                        damage_amount: damage_dealt,
                    }));
                active_pkmn.hp -= damage_dealt;
            } else if state.weather_is_active(&Weather::RAIN)
                || state.weather_is_active(&Weather::HEAVYRAIN)
            {
                let active_pkmn = state.get_side(side_ref).get_active();
                if active_pkmn.hp < active_pkmn.maxhp {
                    let heal_amount =
                        cmp::min(active_pkmn.maxhp / 8, active_pkmn.maxhp - active_pkmn.hp);
                    let ins = Instruction::Heal(HealInstruction {
                        side_ref: side_ref.clone(),
                        heal_amount: heal_amount,
                    });
                    active_pkmn.hp += heal_amount;
                    instructions.instruction_list.push(ins);
                }
            }
        }
        Abilities::HYDRATION => {
            if active_pkmn.status != PokemonStatus::NONE
                && (state.weather_is_active(&Weather::RAIN)
                    || state.weather_is_active(&Weather::HEAVYRAIN))
            {
                let attacking_side = state.get_side(side_ref);
                let active_index = attacking_side.active_index;
                let active_pkmn = attacking_side.get_active();

                add_remove_status_instructions(
                    instructions,
                    active_index,
                    *side_ref,
                    attacking_side,
                );
            }
        }
        // whether it cures this turn is a branch of the end of the turn
        Abilities::SHEDSKIN => {
            if shed_skin_cures && active_pkmn.status != PokemonStatus::NONE {
                let attacking_side = state.get_side(side_ref);
                let active_index = attacking_side.active_index;
                let active_pkmn = attacking_side.get_active();

                add_remove_status_instructions(
                    instructions,
                    active_index,
                    *side_ref,
                    attacking_side,
                );
            }
        }
        _ => {}
    }
}

pub fn ability_late_end_of_turn(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let (attacking_side, defending_side) = state.get_both_sides(side_ref);
    let active_pkmn = attacking_side.get_active();
    if defending_side.get_active_immutable().ability == Abilities::NEUTRALIZINGGAS {
        return;
    }
    match active_pkmn.ability {
        Abilities::HUNGERSWITCH => {
            if active_pkmn.id == PokemonName::MORPEKO && !active_pkmn.terastallized {
                instructions.instruction_list.push(Instruction::FormeChange(
                    FormeChangeInstruction {
                        side_ref: *side_ref,
                        name_change: PokemonName::MORPEKOHANGRY as i16 - active_pkmn.id as i16,
                    },
                ));
                active_pkmn.id = PokemonName::MORPEKOHANGRY;
            } else if active_pkmn.id == PokemonName::MORPEKOHANGRY && !active_pkmn.terastallized {
                instructions.instruction_list.push(Instruction::FormeChange(
                    FormeChangeInstruction {
                        side_ref: *side_ref,
                        name_change: PokemonName::MORPEKO as i16 - active_pkmn.id as i16,
                    },
                ));
                active_pkmn.id = PokemonName::MORPEKO;
            }
        }
        Abilities::SHIELDSDOWN => {
            if active_pkmn.hp <= active_pkmn.maxhp / 2
                && active_pkmn.id == PokemonName::MINIORMETEOR
            {
                instructions.instruction_list.push(Instruction::FormeChange(
                    FormeChangeInstruction {
                        side_ref: *side_ref,
                        name_change: PokemonName::MINIOR as i16 - active_pkmn.id as i16,
                    },
                ));
                active_pkmn.id = PokemonName::MINIOR;
                active_pkmn.recalculate_stats(side_ref, instructions);
            }
            if active_pkmn.hp > active_pkmn.maxhp / 2 && active_pkmn.id != PokemonName::MINIORMETEOR
            {
                instructions.instruction_list.push(Instruction::FormeChange(
                    FormeChangeInstruction {
                        side_ref: *side_ref,
                        name_change: PokemonName::MINIORMETEOR as i16 - active_pkmn.id as i16,
                    },
                ));
                active_pkmn.id = PokemonName::MINIORMETEOR;
                active_pkmn.recalculate_stats(side_ref, instructions);
            }
        }
        Abilities::SCHOOLING => {
            if active_pkmn.hp <= active_pkmn.maxhp / 4
                && active_pkmn.id == PokemonName::WISHIWASHISCHOOL
            {
                instructions.instruction_list.push(Instruction::FormeChange(
                    FormeChangeInstruction {
                        side_ref: *side_ref,
                        name_change: PokemonName::WISHIWASHI as i16 - active_pkmn.id as i16,
                    },
                ));
                active_pkmn.id = PokemonName::WISHIWASHI;
                active_pkmn.recalculate_stats(side_ref, instructions);
            }
            if active_pkmn.hp > active_pkmn.maxhp / 4 && active_pkmn.id == PokemonName::WISHIWASHI {
                instructions.instruction_list.push(Instruction::FormeChange(
                    FormeChangeInstruction {
                        side_ref: *side_ref,
                        name_change: PokemonName::WISHIWASHISCHOOL as i16 - active_pkmn.id as i16,
                    },
                ));
                active_pkmn.id = PokemonName::WISHIWASHISCHOOL;
                active_pkmn.recalculate_stats(side_ref, instructions);
            }
        }
        Abilities::BADDREAMS => {
            let defender = defending_side.get_active();
            if defender.status == PokemonStatus::SLEEP {
                let damage_dealt = cmp::min(defender.maxhp / 8, defender.hp);
                instructions
                    .instruction_list
                    .push(Instruction::Damage(DamageInstruction {
                        side_ref: side_ref.get_other_side(),
                        damage_amount: damage_dealt,
                    }));
                defender.hp -= damage_dealt;
            }
        }
        Abilities::SPEEDBOOST => {
            // not on the turn it came in
            if attacking_side.speed_boost < 6
                && !matches!(attacking_side.last_used_move, LastUsedMove::Switch(_))
            {
                let ins = Instruction::Boost(BoostInstruction {
                    side_ref: side_ref.clone(),
                    stat: PokemonBoostableStat::Speed,
                    amount: 1,
                });
                attacking_side.speed_boost += 1;
                instructions.instruction_list.push(ins);
            }
        }
        _ => {}
    }
}

/// Forecast turns Castform into the forme, and so the type, of the weather. Call it wherever the
/// weather or an active Pokemon can have changed.
pub fn forecast(state: &mut State, instructions: &mut StateInstructions) {
    let sun = state.weather_is_active(&Weather::SUN) || state.weather_is_active(&Weather::HARSHSUN);
    let rain =
        state.weather_is_active(&Weather::RAIN) || state.weather_is_active(&Weather::HEAVYRAIN);
    let snow = state.weather_is_active(&Weather::SNOW) || state.weather_is_active(&Weather::HAIL);
    for side_ref in [SideReference::SideOne, SideReference::SideTwo] {
        let pkmn = state.get_side(&side_ref).get_active();
        let is_castform = matches!(
            pkmn.id,
            PokemonName::CASTFORM
                | PokemonName::CASTFORMSUNNY
                | PokemonName::CASTFORMRAINY
                | PokemonName::CASTFORMSNOWY
        );
        if pkmn.ability != Abilities::FORECAST || pkmn.hp == 0 || !is_castform {
            continue;
        }
        let (forme, forme_type) = if sun {
            (PokemonName::CASTFORMSUNNY, PokemonType::FIRE)
        } else if rain {
            (PokemonName::CASTFORMRAINY, PokemonType::WATER)
        } else if snow {
            (PokemonName::CASTFORMSNOWY, PokemonType::ICE)
        } else {
            (PokemonName::CASTFORM, PokemonType::NORMAL)
        };
        if forme == pkmn.id {
            continue;
        }
        instructions
            .instruction_list
            .push(Instruction::FormeChange(FormeChangeInstruction {
                side_ref,
                name_change: forme as i16 - pkmn.id as i16,
            }));
        pkmn.id = forme;
        let new_types = (forme_type, PokemonType::TYPELESS);
        if !pkmn.terastallized && pkmn.types != new_types {
            instructions
                .instruction_list
                .push(Instruction::ChangeType(ChangeType {
                    side_ref,
                    new_types,
                    old_types: pkmn.types,
                }));
            pkmn.types = new_types;
        }
    }
}

/// A status its holder cannot have is gone as the ability starts: of a Baxcalibur burnt before its Mega
/// Evolution gave it Thermal Exchange, or one that comes back in so
pub fn cure_what_the_ability_forbids(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let side = state.get_side(side_ref);
    let pkmn = side.get_active_immutable();
    let forbidden = match pkmn.status {
        PokemonStatus::NONE => false,
        PokemonStatus::BURN => matches!(
            pkmn.ability,
            Abilities::WATERVEIL | Abilities::WATERBUBBLE | Abilities::THERMALEXCHANGE
        ),
        PokemonStatus::PARALYZE => pkmn.ability == Abilities::LIMBER,
        PokemonStatus::POISON | PokemonStatus::TOXIC => {
            matches!(pkmn.ability, Abilities::IMMUNITY | Abilities::PASTELVEIL)
        }
        PokemonStatus::SLEEP => matches!(
            pkmn.ability,
            Abilities::INSOMNIA | Abilities::VITALSPIRIT | Abilities::SWEETVEIL
        ),
        PokemonStatus::FREEZE => pkmn.ability == Abilities::MAGMAARMOR,
    };
    if forbidden {
        let index = side.active_index;
        add_remove_status_instructions(instructions, index, *side_ref, side);
    }
    let forbidden: &[PokemonVolatileStatus] = match side.get_active_immutable().ability {
        Abilities::OBLIVIOUS => &[PokemonVolatileStatus::ATTRACT, PokemonVolatileStatus::TAUNT],
        Abilities::OWNTEMPO => &[PokemonVolatileStatus::CONFUSION],
        _ => &[],
    };
    for volatile_status in forbidden {
        if side.volatile_statuses.contains(volatile_status) {
            end_volatile(
                side,
                side_ref,
                *volatile_status,
                &mut instructions.instruction_list,
            );
        }
    }
}

/// Mimicry gives its holder the type of the terrain, and its own types back without one
pub fn types_by_mimicry(state: &mut State, instructions: &mut StateInstructions) {
    let of_terrain = match state.terrain.terrain_type {
        Terrain::ELECTRICTERRAIN => Some(PokemonType::ELECTRIC),
        Terrain::GRASSYTERRAIN => Some(PokemonType::GRASS),
        Terrain::MISTYTERRAIN => Some(PokemonType::FAIRY),
        Terrain::PSYCHICTERRAIN => Some(PokemonType::PSYCHIC),
        _ => None,
    };
    for side_ref in [SideReference::SideOne, SideReference::SideTwo] {
        let side = state.get_side(&side_ref);
        let active = side.get_active();
        if active.ability != Abilities::MIMICRY || active.hp == 0 || active.terastallized {
            continue;
        }
        let new_types = of_terrain.map_or(active.base_types, |t| (t, PokemonType::TYPELESS));
        if active.types == new_types {
            continue;
        }
        instructions
            .instruction_list
            .push(Instruction::ChangeType(ChangeType {
                side_ref,
                new_types,
                old_types: active.types,
            }));
        active.types = new_types;
        // a switch-out undoes it
        if !side
            .volatile_statuses
            .contains(&PokemonVolatileStatus::TYPECHANGE)
        {
            instructions
                .instruction_list
                .push(Instruction::ApplyVolatileStatus(
                    ApplyVolatileStatusInstruction {
                        side_ref,
                        volatile_status: PokemonVolatileStatus::TYPECHANGE,
                    },
                ));
            side.volatile_statuses
                .insert(PokemonVolatileStatus::TYPECHANGE);
        }
    }
}

pub fn ability_on_switch_in(
    state: &mut State,
    side_ref: &SideReference,
    instructions: &mut StateInstructions,
) {
    let (attacking_side, defending_side) = state.get_both_sides_immutable(side_ref);
    // knocked out by the hazards as it came in: no Intimidate, no weather
    if attacking_side.get_active_immutable().hp == 0 {
        return;
    }
    if defending_side.get_active_immutable().ability == Abilities::NEUTRALIZINGGAS {
        return;
    }
    cure_what_the_ability_forbids(state, side_ref, instructions);
    let attacking_side = state.get_side_immutable(side_ref);
    // Imposter transforms before the copied ability's own switch-in effect, which then runs
    if attacking_side.get_active_immutable().ability == Abilities::IMPOSTER {
        transform_into(state, side_ref, instructions);
    }

    let (attacking_side, defending_side) = state.get_both_sides(side_ref);
    let active_pkmn = attacking_side.get_active();
    let defending_pkmn = defending_side.get_active_immutable();

    // trace copying an ability needs to happen before the ability check to activate on switch-in
    // e.g. tracing intimidate will activate intimidate
    // it waits for an opponent whose ability it can copy
    if active_pkmn.ability == Abilities::ILLUSION {
        let others = attacking_side
            .pokemon
            .into_iter()
            .filter(|p| p.hp > 0)
            .count();
        if others > 1 {
            attacking_side
                .volatile_statuses
                .insert(PokemonVolatileStatus::ILLUSION);
            instructions
                .instruction_list
                .push(Instruction::ApplyVolatileStatus(
                    ApplyVolatileStatusInstruction {
                        side_ref: *side_ref,
                        volatile_status: PokemonVolatileStatus::ILLUSION,
                    },
                ));
        }
        return;
    }
    if active_pkmn.ability == Abilities::TRACE
        && defending_pkmn.hp > 0
        && !CANNOT_TRACE.contains(&defending_pkmn.ability)
    {
        instructions
            .instruction_list
            .push(Instruction::ChangeAbility(ChangeAbilityInstruction {
                side_ref: *side_ref,
                ability_change: defending_pkmn.ability as i16 - active_pkmn.ability as i16,
            }));
        active_pkmn.ability = defending_pkmn.ability;
    }

    match active_pkmn.ability {
        Abilities::ICEFACE => {
            if active_pkmn.id == PokemonName::EISCUENOICE
                && (state.weather_is_active(&Weather::HAIL)
                    || state.weather_is_active(&Weather::SNOW))
            {
                let active_pkmn = state.get_side(side_ref).get_active();
                instructions.instruction_list.push(Instruction::FormeChange(
                    FormeChangeInstruction {
                        side_ref: *side_ref,
                        name_change: PokemonName::EISCUE as i16 - active_pkmn.id as i16,
                    },
                ));
                active_pkmn.id = PokemonName::EISCUE;
                active_pkmn.recalculate_stats(side_ref, instructions);
            }
        }
        Abilities::PROTOSYNTHESIS => {
            let sun_is_active = state.weather_is_active(&Weather::SUN);
            let attacking_side = state.get_side(side_ref);
            let volatile = protosynthesis_volatile_from_side(&attacking_side);
            protosynthesus_or_quarkdrive_on_switch_in(
                sun_is_active,
                volatile,
                instructions,
                attacking_side,
                side_ref,
            );
        }
        Abilities::QUARKDRIVE => {
            let electric_terrain_is_active = state.terrain_is_active(&Terrain::ELECTRICTERRAIN);
            let attacking_side = state.get_side(side_ref);
            let volatile = quarkdrive_volatile_from_side(&attacking_side);
            protosynthesus_or_quarkdrive_on_switch_in(
                electric_terrain_is_active,
                volatile,
                instructions,
                attacking_side,
                side_ref,
            );
        }
        Abilities::EMBODYASPECTTEAL => {
            apply_boost_instruction(
                attacking_side,
                &PokemonBoostableStat::Speed,
                &1,
                side_ref,
                side_ref,
                instructions,
            );
        }
        Abilities::EMBODYASPECTWELLSPRING => {
            apply_boost_instruction(
                attacking_side,
                &PokemonBoostableStat::SpecialDefense,
                &1,
                side_ref,
                side_ref,
                instructions,
            );
        }
        Abilities::EMBODYASPECTCORNERSTONE => {
            apply_boost_instruction(
                attacking_side,
                &PokemonBoostableStat::Defense,
                &1,
                side_ref,
                side_ref,
                instructions,
            );
        }
        Abilities::EMBODYASPECTHEARTHFLAME => {
            apply_boost_instruction(
                attacking_side,
                &PokemonBoostableStat::Attack,
                &1,
                side_ref,
                side_ref,
                instructions,
            );
        }
        Abilities::SPECIALORDER => {
            // a Pokemon that Mega Evolves into it may already be at +6
            if attacking_side.special_attack_boost < 6 {
                attacking_side.special_attack_boost += 1;
                instructions
                    .instruction_list
                    .push(Instruction::Boost(BoostInstruction {
                        side_ref: *side_ref,
                        stat: PokemonBoostableStat::SpecialAttack,
                        amount: 1,
                    }));
            }
        }
        Abilities::INTREPIDSWORD => {
            // no need to check for boost at +6 because we are switching in
            attacking_side.attack_boost += 1;
            instructions
                .instruction_list
                .push(Instruction::Boost(BoostInstruction {
                    side_ref: *side_ref,
                    stat: PokemonBoostableStat::Attack,
                    amount: 1,
                }));
        }
        Abilities::SLOWSTART => {
            instructions
                .instruction_list
                .push(Instruction::ApplyVolatileStatus(
                    ApplyVolatileStatusInstruction {
                        side_ref: *side_ref,
                        volatile_status: PokemonVolatileStatus::SLOWSTART,
                    },
                ));
            instructions
                .instruction_list
                .push(Instruction::ChangeVolatileStatusDuration(
                    ChangeVolatileStatusDurationInstruction {
                        side_ref: *side_ref,
                        volatile_status: PokemonVolatileStatus::SLOWSTART,
                        amount: 6 - attacking_side.volatile_status_durations.slowstart,
                    },
                ));
            attacking_side
                .volatile_statuses
                .insert(PokemonVolatileStatus::SLOWSTART);
            attacking_side.volatile_status_durations.slowstart = 6;
        }
        Abilities::DROUGHT | Abilities::ORICHALCUMPULSE => {
            let turns = weather_turns(active_pkmn.item, Weather::SUN, WEATHER_ABILITY_TURNS);
            if state.weather.weather_type != Weather::SUN
                && !state.weather.strong_winds_block_weather()
            {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeWeather(ChangeWeather {
                        new_weather: Weather::SUN,
                        new_weather_turns_remaining: turns,
                        previous_weather: state.weather.weather_type,
                        previous_weather_turns_remaining: state.weather.turns_remaining,
                    }));
                state.weather.weather_type = Weather::SUN;
                state.weather.turns_remaining = turns;
            }
        }
        Abilities::DELTASTREAM => {
            if state.weather.weather_type != Weather::DELTASTREAM {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeWeather(ChangeWeather {
                        new_weather: Weather::DELTASTREAM,
                        new_weather_turns_remaining: -1,
                        previous_weather: state.weather.weather_type,
                        previous_weather_turns_remaining: state.weather.turns_remaining,
                    }));
                state.weather.weather_type = Weather::DELTASTREAM;
                state.weather.turns_remaining = -1;
            }
        }
        Abilities::DESOLATELAND => {
            if state.weather.weather_type != Weather::HARSHSUN {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeWeather(ChangeWeather {
                        new_weather: Weather::HARSHSUN,
                        new_weather_turns_remaining: -1,
                        previous_weather: state.weather.weather_type,
                        previous_weather_turns_remaining: state.weather.turns_remaining,
                    }));
                state.weather.weather_type = Weather::HARSHSUN;
                state.weather.turns_remaining = -1;
            }
        }
        Abilities::MIMICRY => types_by_mimicry(state, instructions),
        Abilities::MISTYSURGE => {
            let turns = terrain_turns(active_pkmn.item);
            if state.terrain.terrain_type != Terrain::MISTYTERRAIN {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeTerrain(ChangeTerrain {
                        new_terrain: Terrain::MISTYTERRAIN,
                        new_terrain_turns_remaining: turns,
                        previous_terrain: state.terrain.terrain_type,
                        previous_terrain_turns_remaining: state.terrain.turns_remaining,
                    }));
                state.terrain.terrain_type = Terrain::MISTYTERRAIN;
                state.terrain.turns_remaining = turns;
                types_by_mimicry(state, instructions);
            }
        }
        Abilities::SANDSTREAM => {
            let turns = weather_turns(active_pkmn.item, Weather::SAND, WEATHER_ABILITY_TURNS);
            if state.weather.weather_type != Weather::SAND
                && !state.weather.strong_winds_block_weather()
            {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeWeather(ChangeWeather {
                        new_weather: Weather::SAND,
                        new_weather_turns_remaining: turns,
                        previous_weather: state.weather.weather_type,
                        previous_weather_turns_remaining: state.weather.turns_remaining,
                    }));
                state.weather.weather_type = Weather::SAND;
                state.weather.turns_remaining = turns;
            }
        }
        Abilities::INTIMIDATE => {
            let defender = defending_side.get_active_immutable();
            if !(defender.ability == Abilities::OWNTEMPO
                || defender.ability == Abilities::OBLIVIOUS
                || defender.ability == Abilities::INNERFOCUS
                || defender.ability == Abilities::SCRAPPY
                || defending_side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::SUBSTITUTE))
            {
                if apply_boost_instruction(
                    defending_side,
                    &PokemonBoostableStat::Attack,
                    &-1,
                    side_ref,
                    &side_ref.get_other_side(),
                    instructions,
                ) {
                    let defender = defending_side.get_active_immutable();
                    if defender.item == Items::ADRENALINEORB {
                        if apply_boost_instruction(
                            defending_side,
                            &PokemonBoostableStat::Speed,
                            &1,
                            &side_ref.get_other_side(),
                            &side_ref.get_other_side(),
                            instructions,
                        ) {
                            let adrenaline_orb_item_instruction =
                                Instruction::ChangeItem(ChangeItemInstruction {
                                    side_ref: side_ref.get_other_side(),
                                    item_change: Items::NONE as i16 - Items::ADRENALINEORB as i16,
                                });
                            state.apply_one_instruction(&adrenaline_orb_item_instruction);
                            instructions
                                .instruction_list
                                .push(adrenaline_orb_item_instruction)
                        }
                    }
                }
            }
        }
        Abilities::DAUNTLESSSHIELD => {
            // no need to check for boost at +6 because we are switching in
            attacking_side.defense_boost += 1;
            instructions
                .instruction_list
                .push(Instruction::Boost(BoostInstruction {
                    side_ref: *side_ref,
                    stat: PokemonBoostableStat::Defense,
                    amount: 1,
                }));
        }
        Abilities::GRASSYSURGE => {
            let turns = terrain_turns(active_pkmn.item);
            if state.terrain.terrain_type != Terrain::GRASSYTERRAIN {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeTerrain(ChangeTerrain {
                        new_terrain: Terrain::GRASSYTERRAIN,
                        new_terrain_turns_remaining: turns,
                        previous_terrain: state.terrain.terrain_type,
                        previous_terrain_turns_remaining: state.terrain.turns_remaining,
                    }));
                state.terrain.terrain_type = Terrain::GRASSYTERRAIN;
                state.terrain.turns_remaining = turns;
                types_by_mimicry(state, instructions);
            }
        }
        Abilities::ELECTRICSURGE | Abilities::HADRONENGINE => {
            let turns = terrain_turns(active_pkmn.item);
            if state.terrain.terrain_type != Terrain::ELECTRICTERRAIN {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeTerrain(ChangeTerrain {
                        new_terrain: Terrain::ELECTRICTERRAIN,
                        new_terrain_turns_remaining: turns,
                        previous_terrain: state.terrain.terrain_type,
                        previous_terrain_turns_remaining: state.terrain.turns_remaining,
                    }));
                state.terrain.terrain_type = Terrain::ELECTRICTERRAIN;
                state.terrain.turns_remaining = turns;
                types_by_mimicry(state, instructions);
            }
        }
        // nobody to download from while the opponent has fainted
        Abilities::DOWNLOAD if defending_pkmn.hp == 0 => {}
        Abilities::DOWNLOAD => {
            if defending_side.calculate_boosted_stat(PokemonBoostableStat::Defense)
                < defending_side.calculate_boosted_stat(PokemonBoostableStat::SpecialDefense)
            {
                apply_boost_instruction(
                    attacking_side,
                    &PokemonBoostableStat::Attack,
                    &1,
                    side_ref,
                    side_ref,
                    instructions,
                );
            } else {
                apply_boost_instruction(
                    attacking_side,
                    &PokemonBoostableStat::SpecialAttack,
                    &1,
                    side_ref,
                    side_ref,
                    instructions,
                );
            }
        }
        Abilities::PRIMORDIALSEA => {
            if state.weather.weather_type != Weather::HEAVYRAIN {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeWeather(ChangeWeather {
                        new_weather: Weather::HEAVYRAIN,
                        new_weather_turns_remaining: -1,
                        previous_weather: state.weather.weather_type,
                        previous_weather_turns_remaining: state.weather.turns_remaining,
                    }));
                state.weather.weather_type = Weather::HEAVYRAIN;
                state.weather.turns_remaining = -1;
            }
        }
        Abilities::SCREENCLEANER => {
            if state.side_one.side_conditions.reflect > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: SideReference::SideOne,
                            side_condition: PokemonSideCondition::Reflect,
                            amount: -1 * state.side_one.side_conditions.reflect,
                        },
                    ));
                state.side_one.side_conditions.reflect = 0;
            }
            if state.side_two.side_conditions.reflect > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: SideReference::SideTwo,
                            side_condition: PokemonSideCondition::Reflect,
                            amount: -1 * state.side_two.side_conditions.reflect,
                        },
                    ));
                state.side_two.side_conditions.reflect = 0;
            }
            if state.side_one.side_conditions.light_screen > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: SideReference::SideOne,
                            side_condition: PokemonSideCondition::LightScreen,
                            amount: -1 * state.side_one.side_conditions.light_screen,
                        },
                    ));
                state.side_one.side_conditions.light_screen = 0;
            }
            if state.side_two.side_conditions.light_screen > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: SideReference::SideTwo,
                            side_condition: PokemonSideCondition::LightScreen,
                            amount: -1 * state.side_two.side_conditions.light_screen,
                        },
                    ));
                state.side_two.side_conditions.light_screen = 0;
            }
            if state.side_one.side_conditions.aurora_veil > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: SideReference::SideOne,
                            side_condition: PokemonSideCondition::AuroraVeil,
                            amount: -1 * state.side_one.side_conditions.aurora_veil,
                        },
                    ));
                state.side_one.side_conditions.aurora_veil = 0;
            }
            if state.side_two.side_conditions.aurora_veil > 0 {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeSideCondition(
                        ChangeSideConditionInstruction {
                            side_ref: SideReference::SideTwo,
                            side_condition: PokemonSideCondition::AuroraVeil,
                            amount: -1 * state.side_two.side_conditions.aurora_veil,
                        },
                    ));
                state.side_two.side_conditions.aurora_veil = 0;
            }
        }
        Abilities::SNOWWARNING => {
            #[cfg(any(feature = "gen9", feature = "champions"))]
            let weather_type = Weather::SNOW;
            #[cfg(not(any(feature = "gen9", feature = "champions")))]
            let weather_type = Weather::HAIL;

            let turns = weather_turns(active_pkmn.item, weather_type, WEATHER_ABILITY_TURNS);
            if state.weather.weather_type != weather_type
                && !state.weather.strong_winds_block_weather()
            {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeWeather(ChangeWeather {
                        new_weather: weather_type,
                        new_weather_turns_remaining: turns,
                        previous_weather: state.weather.weather_type,
                        previous_weather_turns_remaining: state.weather.turns_remaining,
                    }));
                state.weather.weather_type = weather_type;
                state.weather.turns_remaining = turns;
            }
        }
        Abilities::PSYCHICSURGE => {
            let turns = terrain_turns(active_pkmn.item);
            if state.terrain.terrain_type != Terrain::PSYCHICTERRAIN {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeTerrain(ChangeTerrain {
                        new_terrain: Terrain::PSYCHICTERRAIN,
                        new_terrain_turns_remaining: turns,
                        previous_terrain: state.terrain.terrain_type,
                        previous_terrain_turns_remaining: state.terrain.turns_remaining,
                    }));
                state.terrain.terrain_type = Terrain::PSYCHICTERRAIN;
                state.terrain.turns_remaining = turns;
                types_by_mimicry(state, instructions);
            }
        }
        Abilities::DRIZZLE => {
            let turns = weather_turns(active_pkmn.item, Weather::RAIN, WEATHER_ABILITY_TURNS);
            if state.weather.weather_type != Weather::RAIN
                && !state.weather.strong_winds_block_weather()
            {
                instructions
                    .instruction_list
                    .push(Instruction::ChangeWeather(ChangeWeather {
                        new_weather: Weather::RAIN,
                        new_weather_turns_remaining: turns,
                        previous_weather: state.weather.weather_type,
                        previous_weather_turns_remaining: state.weather.turns_remaining,
                    }));
                state.weather.weather_type = Weather::RAIN;
                state.weather.turns_remaining = turns;
            }
        }
        _ => {}
    }
}

/// Protean and Libero change the user's type unless it is already that type alone: a
/// Water/Dark Pokemon using a Water move becomes pure Water
#[cfg(not(any(feature = "gen4", feature = "gen5")))]
fn is_only_type(pkmn: &Pokemon, pkmn_type: PokemonType) -> bool {
    pkmn.types.0 == pkmn_type
        && (pkmn.types.1 == PokemonType::TYPELESS || pkmn.types.1 == pkmn_type)
}

/// A Sucker Punch that fails does so before Protean and Libero change its user's type
#[cfg(any(feature = "gen6", feature = "gen7", feature = "gen8"))]
fn fails_before_type_change(choice: &Choice, defender_choice: &Choice) -> bool {
    matches!(choice.move_id, Choices::SUCKERPUNCH | Choices::THUNDERCLAP)
        && (!choice.first_move || defender_choice.category == MoveCategory::Status)
}

/// Whether Sheer Force strips this move's added effects (and powers it up)
pub fn sheer_force_applies(choice: &Choice) -> bool {
    let volatile_effect = choice.volatile_status.as_ref().is_some_and(|v| {
        !matches!(
            v.volatile_status,
            PokemonVolatileStatus::PARTIALLYTRAPPED
                | PokemonVolatileStatus::LOCKEDMOVE
                | PokemonVolatileStatus::SMACKDOWN
        )
    });
    choice.secondaries.is_some() || volatile_effect
}

/// Parental Bond makes this move hit twice
pub fn parental_bond_applies(choice: &Choice) -> bool {
    choice.category != MoveCategory::Status
        && choice.multi_hit() == MultiHitMove::None
        && !choice.flags.charge
        && !matches!(
            choice.move_id,
            Choices::ENDEAVOR
                | Choices::EXPLOSION
                | Choices::FINALGAMBIT
                | Choices::FLING
                | Choices::SELFDESTRUCT
                | Choices::DRAGONDARTS
        )
}

/// Whether a move fails as it is tried (Showdown's `onTry`), before Protean changes its user's type or
/// a King's Shield can answer it: Sucker Punch against a target that does not attack or has already
/// moved, Counter and its kin with nothing to return, Fake Out after the first turn out, Protect with
/// nobody left to act
pub fn fails_as_tried(
    choice: &Choice,
    defender_choice: &Choice,
    attacking_side: &Side,
    defending_side: &Side,
    remembers_last_move: bool,
) -> bool {
    match choice.move_id {
        Choices::SUCKERPUNCH | Choices::THUNDERCLAP => {
            !choice.first_move || defender_choice.category == MoveCategory::Status
        }
        Choices::FAKEOUT | Choices::FIRSTIMPRESSION => match attacking_side.last_used_move {
            LastUsedMove::Move(_) => true,
            // it could not move in its first turn out
            LastUsedMove::None => remembers_last_move,
            LastUsedMove::Switch(_) => false,
        },
        // nobody is left to act this turn: the opponent switched, or has moved already
        Choices::PROTECT
        | Choices::DETECT
        | Choices::KINGSSHIELD
        | Choices::SPIKYSHIELD
        | Choices::BANEFULBUNKER
        | Choices::BURNINGBULWARK
        | Choices::SILKTRAP
        | Choices::ENDURE => !choice.first_move || defender_choice.category == MoveCategory::Switch,
        Choices::BURNUP => !attacking_side
            .get_active_immutable()
            .has_type(&PokemonType::FIRE),
        Choices::DOUBLESHOCK => !attacking_side
            .get_active_immutable()
            .has_type(&PokemonType::ELECTRIC),
        _ => counter_damage(choice, defending_side) == Some(0),
    }
}

/// Whether a move aims at the opposing Pokemon itself, as Prankster's Dark immunity and a
/// semi-invulnerable target care about. Moves on a side or the whole field are not, though several
/// of them carry `MoveTarget::Opponent` in the move data.
/// Attract and Cute Charm work between the two genders
pub fn attracts(source: &Pokemon, target: &Pokemon) -> bool {
    matches!(
        (source.gender, target.gender),
        (Gender::M, Gender::F) | (Gender::F, Gender::M)
    )
}

pub fn targets_the_opposing_pokemon(choice: &Choice) -> bool {
    choice.target == MoveTarget::Opponent
        && !matches!(
            choice.move_id,
            Choices::PROTECT
                | Choices::DETECT
                | Choices::KINGSSHIELD
                | Choices::SPIKYSHIELD
                | Choices::BANEFULBUNKER
                | Choices::ENDURE
                | Choices::REST
                | Choices::FOLLOWME
                | Choices::RAGEPOWDER
                | Choices::ALLYSWITCH
                | Choices::HELPINGHAND
                | Choices::DRAGONCHEER
                | Choices::QUICKGUARD
                | Choices::WIDEGUARD
                | Choices::SPIKES
                | Choices::STEALTHROCK
                | Choices::STICKYWEB
                | Choices::TOXICSPIKES
                | Choices::SANDSTORM
                | Choices::SNOWSCAPE
                | Choices::RAINDANCE
                | Choices::SUNNYDAY
                | Choices::CHILLYRECEPTION
                | Choices::ELECTRICTERRAIN
                | Choices::GRASSYTERRAIN
                | Choices::MISTYTERRAIN
                | Choices::PSYCHICTERRAIN
                | Choices::TRICKROOM
                | Choices::MAGICROOM
                | Choices::WONDERROOM
                | Choices::GRAVITY
                | Choices::HAZE
                | Choices::PERISHSONG
                | Choices::FAIRYLOCK
                | Choices::COURTCHANGE
                | Choices::TEATIME
        )
}

pub fn ability_modify_attack_being_used(
    state: &State,
    attacker_choice: &mut Choice,
    defender_choice: &Choice,
    attacking_side_ref: &SideReference,
) {
    let (attacking_side, defending_side) = state.get_both_sides_immutable(attacking_side_ref);
    let attacking_pkmn = attacking_side.get_active_immutable();
    if defending_side.get_active_immutable().ability == Abilities::NEUTRALIZINGGAS {
        return;
    }
    match attacking_pkmn.ability {
        #[cfg(any(
            feature = "champions",
            feature = "gen9",
            feature = "gen8",
            feature = "gen7"
        ))]
        Abilities::PRANKSTER => {
            // Magic Bounce sends the move back before the Dark type can be immune to it
            let target = defending_side.get_active_immutable();
            let bounced =
                target.ability == Abilities::MAGICBOUNCE && attacker_choice.flags.reflectable;
            if attacker_choice.category == MoveCategory::Status
                && !bounced
                && targets_the_opposing_pokemon(attacker_choice)
                && defending_side
                    .get_active_immutable()
                    .has_type(&PokemonType::DARK)
                // Magic Bounce answers before the immunity does
                && !(attacker_choice.flags.reflectable
                    && defending_side.get_active_immutable().ability == Abilities::MAGICBOUNCE)
            {
                attacker_choice.fail();
            }
        }
        Abilities::BEADSOFRUIN => {
            if attacker_choice.category == MoveCategory::Special
                && defending_side.get_active_immutable().ability != Abilities::BEADSOFRUIN
            {
                attacker_choice.base_power *= 1.33;
            }
        }
        Abilities::SWORDOFRUIN => {
            if attacker_choice.category == MoveCategory::Physical
                && defending_side.get_active_immutable().ability != Abilities::SWORDOFRUIN
            {
                attacker_choice.base_power *= 1.33;
            }
        }
        Abilities::SHARPNESS => {
            if attacker_choice.flags.slicing {
                attacker_choice.base_power *= 1.5;
            }
        }
        Abilities::WATERBUBBLE => {
            if attacker_choice.move_type == PokemonType::WATER {
                attacker_choice.scale_attack(2.0);
            }
        }
        Abilities::DRAGONSMAW => {
            if attacker_choice.move_type == PokemonType::DRAGON {
                attacker_choice.scale_attack(1.5);
            }
        }
        Abilities::HADRONENGINE => {
            if attacker_choice.category == MoveCategory::Special
                && state.terrain.terrain_type == Terrain::ELECTRICTERRAIN
            {
                attacker_choice.base_power *= 1.33;
            }
        }
        Abilities::ORICHALCUMPULSE => {
            // the boost needs the sun to be active, so cloud nine and air lock suppress it
            if attacker_choice.category == MoveCategory::Physical
                && (state.weather_is_active(&Weather::SUN)
                    || state.weather_is_active(&Weather::HARSHSUN))
            {
                attacker_choice.base_power *= 1.33;
            }
        }
        Abilities::GALVANIZE => {
            if attacker_choice.move_type == PokemonType::NORMAL {
                attacker_choice.move_type = PokemonType::ELECTRIC;
                attacker_choice.base_power *= 1.2;
            }
        }
        #[cfg(any(
            feature = "champions",
            feature = "gen9",
            feature = "gen8",
            feature = "gen7"
        ))]
        Abilities::AERILATE => {
            if attacker_choice.move_type == PokemonType::NORMAL {
                attacker_choice.move_type = PokemonType::FLYING;
                attacker_choice.base_power *= 1.2;
            }
        }
        #[cfg(any(feature = "gen6", feature = "gen5", feature = "gen4"))]
        Abilities::AERILATE => {
            if attacker_choice.move_type == PokemonType::NORMAL {
                attacker_choice.move_type = PokemonType::FLYING;
                attacker_choice.base_power *= THIRTY_PERCENT_MORE;
            }
        }
        Abilities::NEUROFORCE => {
            if effectiveness_of_hit(
                defending_side,
                defending_side.get_active_immutable(),
                attacking_side.get_active_immutable(),
                attacker_choice,
            ) > 1.0
            {
                attacker_choice.scale_damage(1.25);
            }
        }
        Abilities::STAKEOUT => {
            if defender_choice.category == MoveCategory::Switch {
                attacker_choice.scale_attack(2.0);
            }
        }
        // The two hits (the second at a quarter of the first, half in gen 6) are calculated as two
        // equal halves of their total (see calculate_damage); run_move splits them back into the
        // first and second hit.
        Abilities::PARENTALBOND if parental_bond_applies(attacker_choice) => {
            attacker_choice.hits_twice = true;
        }
        Abilities::TECHNICIAN => {
            if attacker_choice.base_power <= 60.0 {
                attacker_choice.base_power *= 1.5;
            }
        }
        #[cfg(any(
            feature = "champions",
            feature = "gen9",
            feature = "gen8",
            feature = "gen7"
        ))]
        Abilities::REFRIGERATE => {
            if attacker_choice.move_type == PokemonType::NORMAL {
                attacker_choice.move_type = PokemonType::ICE;
                attacker_choice.base_power *= 1.2;
            }
        }
        #[cfg(any(feature = "gen6", feature = "gen5", feature = "gen4"))]
        Abilities::REFRIGERATE => {
            if attacker_choice.move_type == PokemonType::NORMAL {
                attacker_choice.move_type = PokemonType::ICE;
                attacker_choice.base_power *= THIRTY_PERCENT_MORE;
            }
        }
        Abilities::SUPREMEOVERLORD => {
            let mut boost_amount = 1.0;
            boost_amount += 0.1 * attacking_side.times_fainted().min(5) as f32;
            attacker_choice.base_power *= boost_amount;
        }
        // in Champions it is part of the STAB (stab_modifier)
        Abilities::ADAPTABILITY if cfg!(not(feature = "champions")) => {
            if attacking_pkmn.has_type(&attacker_choice.move_type) {
                if attacking_pkmn.terastallized
                    && attacker_choice.move_type == attacking_pkmn.tera_type
                    && (attacking_pkmn.types.0 == attacker_choice.move_type
                        || attacking_pkmn.types.1 == attacker_choice.move_type)
                {
                    attacker_choice.base_power *= 2.25 / 2.0;
                } else {
                    attacker_choice.base_power *= 2.0 / 1.5;
                }
            }
        }
        Abilities::LONGREACH => {
            attacker_choice.flags.contact = false;
        }
        Abilities::PUREPOWER => {
            if attacker_choice.category == MoveCategory::Physical {
                attacker_choice.scale_attack(2.0);
            }
        }
        Abilities::TINTEDLENS => {
            if effectiveness_of_hit(
                defending_side,
                defending_side.get_active_immutable(),
                attacking_side.get_active_immutable(),
                attacker_choice,
            ) < 1.0
            {
                attacker_choice.scale_damage(2.0);
            }
        }
        Abilities::FLAREBOOST => {
            if attacking_pkmn.status == PokemonStatus::BURN
                && attacker_choice.category == MoveCategory::Special
            {
                attacker_choice.base_power *= 1.5;
            }
        }
        Abilities::LIQUIDVOICE => {
            if attacker_choice.flags.sound {
                attacker_choice.move_type = PokemonType::WATER;
            }
        }
        Abilities::NOGUARD => attacker_choice.set_always_hits(),
        Abilities::TORRENT => {
            if attacker_choice.move_type == PokemonType::WATER
                && attacking_pkmn.hp <= attacking_pkmn.maxhp / 3
            {
                attacker_choice.scale_attack(1.5);
            }
        }
        Abilities::SERENEGRACE => {
            if let Some(secondaries) = &mut attacker_choice.secondaries {
                for secondary in secondaries.iter_mut() {
                    secondary.chance *= 2.0;
                }
            }
        }
        Abilities::TOUGHCLAWS => {
            if attacker_choice.flags.contact {
                attacker_choice.base_power *= THIRTY_PERCENT_MORE;
            }
        }
        Abilities::RECKLESS => {
            if attacker_choice.crash.is_some() || attacker_choice.recoil.is_some() {
                attacker_choice.base_power *= 1.2;
            }
        }
        Abilities::HUGEPOWER => {
            if attacker_choice.category == MoveCategory::Physical {
                attacker_choice.scale_attack(2.0);
            }
        }
        Abilities::SOLARPOWER => {
            if attacker_choice.category == MoveCategory::Special
                && (state.weather_is_active(&Weather::SUN)
                    || state.weather_is_active(&Weather::HARSHSUN))
            {
                attacker_choice.scale_attack(1.5);
            }
        }
        Abilities::FAIRYAURA => {
            if attacker_choice.move_type == PokemonType::FAIRY
                && defending_side.get_active_immutable().ability != Abilities::AURABREAK
            {
                attacker_choice.base_power *= 1.33;
            }
        }
        Abilities::NORMALIZE => {
            attacker_choice.move_type = PokemonType::NORMAL;
        }
        Abilities::DARKAURA => {
            if attacker_choice.move_type == PokemonType::DARK
                && defending_side.get_active_immutable().ability != Abilities::AURABREAK
            {
                attacker_choice.base_power *= 1.33;
            }
        }
        Abilities::VICTORYSTAR => {
            attacker_choice.accuracy *= 1.1;
        }
        Abilities::COMPOUNDEYES => {
            attacker_choice.accuracy *= 1.3;
        }
        Abilities::STEELWORKER | Abilities::STEELYSPIRIT => {
            if attacker_choice.move_type == PokemonType::STEEL {
                attacker_choice.scale_attack(1.5);
            }
        }
        #[cfg(any(feature = "gen9", feature = "champions"))]
        Abilities::TRANSISTOR => {
            if attacker_choice.move_type == PokemonType::ELECTRIC {
                attacker_choice.scale_attack(THIRTY_PERCENT_MORE);
            }
        }
        #[cfg(any(
            feature = "gen8",
            feature = "gen7",
            feature = "gen6",
            feature = "gen5",
            feature = "gen4"
        ))]
        Abilities::TRANSISTOR => {
            if attacker_choice.move_type == PokemonType::ELECTRIC {
                attacker_choice.scale_attack(1.5);
            }
        }
        Abilities::FIREMANE => {
            if attacker_choice.move_type == PokemonType::FIRE {
                attacker_choice.base_power *= 1.5;
            }
        }
        Abilities::STENCH if attacker_choice.category != MoveCategory::Status => {
            let mut already_flinches = false;
            if let Some(secondaries) = &mut attacker_choice.secondaries {
                for secondary in secondaries.iter() {
                    if secondary.effect == Effect::VolatileStatus(PokemonVolatileStatus::FLINCH) {
                        already_flinches = true;
                    }
                }
            }
            if !already_flinches {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 10.0,
                    target: MoveTarget::Opponent,
                    effect: Effect::VolatileStatus(PokemonVolatileStatus::FLINCH),
                })
            }
        }
        Abilities::SWARM => {
            if attacker_choice.move_type == PokemonType::BUG
                && attacking_pkmn.hp <= attacking_pkmn.maxhp / 3
            {
                attacker_choice.scale_attack(1.5);
            }
        }
        Abilities::GORILLATACTICS => {
            if attacker_choice.category == MoveCategory::Physical {
                attacker_choice.scale_attack(1.5);
            }
        }
        Abilities::BLAZE => {
            if attacker_choice.move_type == PokemonType::FIRE
                && attacking_pkmn.hp <= attacking_pkmn.maxhp / 3
            {
                attacker_choice.scale_attack(1.5);
            }
        }
        Abilities::OVERGROW => {
            if attacker_choice.move_type == PokemonType::GRASS
                && attacking_pkmn.hp <= attacking_pkmn.maxhp / 3
            {
                attacker_choice.scale_attack(1.5);
            }
        }
        Abilities::ANALYTIC => {
            if !attacker_choice.first_move {
                attacker_choice.base_power *= THIRTY_PERCENT_MORE;
            }
        }
        Abilities::MEGALAUNCHER => {
            if attacker_choice.flags.pulse {
                attacker_choice.base_power *= 1.5;
            };
        }
        #[cfg(any(
            feature = "champions",
            feature = "gen9",
            feature = "gen8",
            feature = "gen7"
        ))]
        Abilities::PIXILATE => {
            if attacker_choice.move_type == PokemonType::NORMAL {
                attacker_choice.move_type = PokemonType::FAIRY;
                attacker_choice.base_power *= 1.2;
            }
        }
        #[cfg(any(feature = "gen6", feature = "gen5", feature = "gen4"))]
        Abilities::PIXILATE => {
            if attacker_choice.move_type == PokemonType::NORMAL {
                attacker_choice.move_type = PokemonType::FAIRY;
                attacker_choice.base_power *= THIRTY_PERCENT_MORE;
            }
        }
        Abilities::DRAGONIZE => {
            if attacker_choice.move_type == PokemonType::NORMAL {
                attacker_choice.move_type = PokemonType::DRAGON;
                attacker_choice.base_power *= 1.2;
            }
        }
        Abilities::DEFEATIST => {
            if attacking_pkmn.hp <= attacking_pkmn.maxhp / 2 {
                attacker_choice.scale_attack(0.5);
            }
        }
        Abilities::ROCKYPAYLOAD => {
            if attacker_choice.move_type == PokemonType::ROCK {
                attacker_choice.scale_attack(1.5);
            }
        }
        Abilities::PUNKROCK => {
            if attacker_choice.flags.sound {
                attacker_choice.base_power *= THIRTY_PERCENT_MORE;
            }
        }
        Abilities::STRONGJAW => {
            if attacker_choice.flags.bite {
                attacker_choice.base_power *= 1.5;
            }
        }
        Abilities::BATTERY => {
            if attacker_choice.category == MoveCategory::Special {
                attacker_choice.base_power *= THIRTY_PERCENT_MORE;
            }
        }
        Abilities::SHEERFORCE => {
            if sheer_force_applies(attacker_choice) {
                attacker_choice.base_power *= THIRTY_PERCENT_MORE;
                attacker_choice.secondaries = None;
                attacker_choice.volatile_status = None
            }
        }
        Abilities::IRONFIST => {
            if attacker_choice.flags.punch {
                attacker_choice.base_power *= 1.2;
            }
        }
        // a contact move goes through a protecting move, at a quarter of its damage
        #[cfg(feature = "champions")]
        Abilities::UNSEENFIST | Abilities::PIERCINGDRILL => {
            let protected = [
                PokemonVolatileStatus::PROTECT,
                PokemonVolatileStatus::KINGSSHIELD,
                PokemonVolatileStatus::SPIKYSHIELD,
                PokemonVolatileStatus::BANEFULBUNKER,
                PokemonVolatileStatus::BURNINGBULWARK,
                PokemonVolatileStatus::SILKTRAP,
            ]
            .iter()
            .any(|vs| defending_side.volatile_statuses.contains(vs));
            if attacker_choice.flags.contact && protected {
                attacker_choice.flags.protect = false;
                attacker_choice.base_power *= 0.25;
            }
        }
        #[cfg(not(feature = "champions"))]
        Abilities::UNSEENFIST => {
            if attacker_choice.flags.contact {
                attacker_choice.flags.protect = false
            }
        }
        Abilities::HUSTLE => {
            if attacker_choice.category == MoveCategory::Physical {
                attacker_choice.scale_attack(1.5);
                attacker_choice.accuracy *= 0.80
            }
        }
        Abilities::POISONTOUCH => {
            if attacker_choice.flags.contact {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 30.0,
                    target: MoveTarget::Opponent,
                    effect: Effect::Status(PokemonStatus::POISON),
                })
            }
        }
        Abilities::TOXICCHAIN => {
            if attacker_choice.target == MoveTarget::Opponent {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 30.0,
                    target: MoveTarget::Opponent,
                    effect: Effect::Status(PokemonStatus::TOXIC),
                })
            }
        }
        // guts ignoring the burn's damage reduction is in damage_calc's burn_modifier
        Abilities::GUTS => {
            // a Pokemon that moves has thawed or woken up by then, unless it talks in its sleep
            let gone_by_then = match attacking_pkmn.status {
                PokemonStatus::FREEZE => true,
                PokemonStatus::SLEEP => !attacker_choice.sleep_talk_move,
                _ => false,
            };
            if attacker_choice.category == MoveCategory::Physical
                && attacking_pkmn.status != PokemonStatus::NONE
                && !gone_by_then
            {
                attacker_choice.scale_attack(1.5);
            }
        }
        Abilities::SANDFORCE => {
            if state.weather_is_active(&Weather::SAND)
                && (attacker_choice.move_type == PokemonType::ROCK
                    || attacker_choice.move_type == PokemonType::GROUND
                    || attacker_choice.move_type == PokemonType::STEEL)
            {
                attacker_choice.base_power *= THIRTY_PERCENT_MORE;
            }
        }
        Abilities::TOXICBOOST => {
            if (attacking_pkmn.status == PokemonStatus::POISON
                || attacking_pkmn.status == PokemonStatus::TOXIC)
                && attacker_choice.category == MoveCategory::Physical
            {
                attacker_choice.base_power *= TOXIC_BOOST_MULTIPLIER;
            }
        }
        _ => {}
    }
}

/// A status move that Magic Bounce sends back meets its first user's own ability and types: true when that
/// is all that comes of it
fn user_answers_its_own_move(choice: &mut Choice, user: &Pokemon) -> bool {
    let powder_immune = user.has_type(&PokemonType::GRASS) || user.ability == Abilities::OVERCOAT;
    if user.ability == Abilities::GOODASGOLD || (choice.flags.powder && powder_immune) {
        choice.fail();
        return true;
    }
    let boost = |stat: fn(&mut StatBoosts)| {
        let mut boosts = StatBoosts {
            attack: 0,
            defense: 0,
            special_attack: 0,
            special_defense: 0,
            speed: 0,
            accuracy: 0,
            evasion: 0,
        };
        stat(&mut boosts);
        Boost {
            target: MoveTarget::User,
            boosts,
        }
    };
    let (mut boosts, mut heals, mut flash_fire) = (None, false, false);
    match (user.ability, choice.move_type) {
        (Abilities::FLASHFIRE, PokemonType::FIRE) => flash_fire = true,
        (Abilities::WATERABSORB | Abilities::DRYSKIN, PokemonType::WATER)
        | (Abilities::VOLTABSORB, PokemonType::ELECTRIC) => heals = true,
        (Abilities::STORMDRAIN, PokemonType::WATER)
        | (Abilities::LIGHTNINGROD, PokemonType::ELECTRIC) => {
            boosts = Some(boost(|b| b.special_attack = 1))
        }
        (Abilities::SAPSIPPER, PokemonType::GRASS) => boosts = Some(boost(|b| b.attack = 1)),
        (Abilities::MOTORDRIVE, PokemonType::ELECTRIC) => boosts = Some(boost(|b| b.speed = 1)),
        (Abilities::WELLBAKEDBODY, PokemonType::FIRE) => boosts = Some(boost(|b| b.defense = 2)),
        _ => return false,
    }
    choice.fail();
    choice.set_always_hits();
    choice.target = MoveTarget::User;
    choice.boost = boosts;
    if heals {
        choice.heal = Some(Heal {
            target: MoveTarget::User,
            amount: 0.25,
        });
    }
    if flash_fire {
        choice.volatile_status = Some(VolatileStatus {
            target: MoveTarget::User,
            volatile_status: PokemonVolatileStatus::FLASHFIRE,
        });
    }
    true
}

pub fn ability_modify_attack_against(
    state: &State,
    attacker_choice: &mut Choice,
    defender_choice: &Choice,
    attacking_side_ref: &SideReference,
) {
    let (attacking_side, defending_side) = state.get_both_sides_immutable(attacking_side_ref);
    let attacking_pkmn = attacking_side.get_active_immutable();
    let target_pkmn = defending_side.get_active_immutable();
    if target_pkmn.ability == Abilities::NEUTRALIZINGGAS
        || attacker_choice.target == MoveTarget::User
        || target_pkmn.hp == 0
    {
        return;
    }
    if ignores_target_ability(attacking_pkmn, attacker_choice, &target_pkmn.ability) {
        return;
    }
    // a Rain Dance or an Electric Terrain is aimed at nobody who could absorb it
    if attacker_choice.category == MoveCategory::Status
        && matches!(
            target_pkmn.ability,
            Abilities::WATERABSORB
                | Abilities::STORMDRAIN
                | Abilities::DRYSKIN
                | Abilities::VOLTABSORB
                | Abilities::LIGHTNINGROD
                | Abilities::MOTORDRIVE
                | Abilities::SAPSIPPER
                | Abilities::EARTHEATER
                | Abilities::FLASHFIRE
                | Abilities::WELLBAKEDBODY
                | Abilities::WINDRIDER
        )
        && !targets_the_opposing_pokemon(attacker_choice)
    {
        return;
    }

    match target_pkmn.ability {
        Abilities::TABLETSOFRUIN => {
            if attacker_choice.category == MoveCategory::Physical
                && attacking_pkmn.ability != Abilities::TABLETSOFRUIN
            {
                attacker_choice.base_power *= 0.75;
            }
        }
        Abilities::VESSELOFRUIN => {
            if attacker_choice.category == MoveCategory::Special
                && attacking_pkmn.ability != Abilities::VESSELOFRUIN
            {
                attacker_choice.base_power *= 0.75;
            }
        }
        Abilities::ARMORTAIL => {
            if attacker_choice.priority > 0 && attacker_choice.category != MoveCategory::Status {
                attacker_choice.remove_all_effects();
            }
        }
        Abilities::SOUNDPROOF => {
            if attacker_choice.flags.sound {
                attacker_choice.remove_all_effects();
                attacker_choice.accuracy = 0.0;
            }
        }
        Abilities::POISONPOINT => {
            if attacker_choice.flags.contact {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 33.0,
                    target: MoveTarget::User,
                    effect: Effect::Status(PokemonStatus::POISON),
                })
            }
        }
        Abilities::BULLETPROOF => {
            if attacker_choice.flags.bullet {
                attacker_choice.remove_all_effects();
                attacker_choice.accuracy = 0.0;
            }
        }
        Abilities::LIGHTNINGROD => {
            if attacker_choice.move_type == PokemonType::ELECTRIC {
                attacker_choice.remove_all_effects();
                attacker_choice.set_always_hits();
                attacker_choice.target = MoveTarget::Opponent;
                attacker_choice.boost = Some(Boost {
                    boosts: StatBoosts {
                        attack: 0,
                        defense: 0,
                        special_attack: 1,
                        special_defense: 0,
                        speed: 0,
                        accuracy: 0,
                        evasion: 0,
                    },
                    target: MoveTarget::Opponent,
                });
                attacker_choice.category = MoveCategory::Status;
            }
        }
        Abilities::EARTHEATER => {
            if attacker_choice.move_type == PokemonType::GROUND {
                attacker_choice.remove_all_effects();
                attacker_choice.base_power = 0.0;
                attacker_choice.heal = Some(Heal {
                    target: MoveTarget::Opponent,
                    amount: 0.25,
                });
                attacker_choice.category = MoveCategory::Status;
            }
        }
        Abilities::STEAMENGINE => {
            if attacker_choice.category != MoveCategory::Status
                && (attacker_choice.move_type == PokemonType::WATER
                    || attacker_choice.move_type == PokemonType::FIRE)
            {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    target: MoveTarget::Opponent,
                    effect: Effect::Boost(StatBoosts {
                        attack: 0,
                        defense: 0,
                        special_attack: 0,
                        special_defense: 0,
                        speed: 6,
                        accuracy: 0,
                        evasion: 0,
                    }),
                });
            }
        }
        Abilities::THERMALEXCHANGE => {
            if attacker_choice.category != MoveCategory::Status
                && attacker_choice.move_type == PokemonType::FIRE
            {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    target: MoveTarget::Opponent,
                    effect: Effect::Boost(StatBoosts {
                        attack: 1,
                        defense: 0,
                        special_attack: 0,
                        special_defense: 0,
                        speed: 0,
                        accuracy: 0,
                        evasion: 0,
                    }),
                });
            }
        }
        #[cfg(any(
            feature = "champions",
            feature = "gen9",
            feature = "gen8",
            feature = "gen7"
        ))]
        Abilities::WEAKARMOR => {
            if attacker_choice.category == MoveCategory::Physical {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    target: MoveTarget::Opponent,
                    effect: Effect::Boost(StatBoosts {
                        attack: 0,
                        defense: -1,
                        special_attack: 0,
                        special_defense: 0,
                        speed: 2,
                        accuracy: 0,
                        evasion: 0,
                    }),
                });
            }
        }
        #[cfg(any(feature = "gen6", feature = "gen5", feature = "gen4"))]
        Abilities::WEAKARMOR => {
            if attacker_choice.category == MoveCategory::Physical {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    target: MoveTarget::Opponent,
                    effect: Effect::Boost(StatBoosts {
                        attack: 0,
                        defense: -1,
                        special_attack: 0,
                        special_defense: 0,
                        speed: 1,
                        accuracy: 0,
                        evasion: 0,
                    }),
                });
            }
        }
        Abilities::QUEENLYMAJESTY => {
            if attacker_choice.priority > 0 {
                attacker_choice.remove_all_effects();
                attacker_choice.accuracy = 0.0;
            }
        }
        Abilities::SAPSIPPER => {
            if attacker_choice.move_type == PokemonType::GRASS {
                attacker_choice.remove_all_effects();
                attacker_choice.set_always_hits();
                attacker_choice.target = MoveTarget::Opponent;
                attacker_choice.boost = Some(Boost {
                    boosts: StatBoosts {
                        attack: 1,
                        defense: 0,
                        special_attack: 0,
                        special_defense: 0,
                        speed: 0,
                        accuracy: 0,
                        evasion: 0,
                    },
                    target: MoveTarget::Opponent,
                });
                attacker_choice.category = MoveCategory::Status;
            }
        }
        Abilities::NOGUARD => {
            attacker_choice.set_always_hits();
        }
        Abilities::MARVELSCALE => {
            // on the hits taken with Defense: Psyshock and the like are Special but count
            let takes_with_defense = !attacker_choice.targets_special_defense();
            if target_pkmn.status != PokemonStatus::NONE && takes_with_defense {
                attacker_choice.scale_defense(1.5);
            }
        }
        Abilities::EFFECTSPORE => {
            // spores do not reach a Pokemon immune to powder
            let powder_immune = cfg!(not(any(feature = "gen4", feature = "gen5")))
                && (attacking_pkmn.has_type(&PokemonType::GRASS)
                    || attacking_pkmn.ability == Abilities::OVERCOAT);
            if attacker_choice.flags.contact && !powder_immune {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 9.0,
                    target: MoveTarget::User,
                    effect: Effect::Status(PokemonStatus::POISON),
                });
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 10.0,
                    target: MoveTarget::User,
                    effect: Effect::Status(PokemonStatus::PARALYZE),
                });
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 11.0,
                    target: MoveTarget::User,
                    effect: Effect::Status(PokemonStatus::SLEEP),
                });
            }
        }
        Abilities::FLAMEBODY => {
            if attacker_choice.flags.contact {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 30.0,
                    target: MoveTarget::User,
                    effect: Effect::Status(PokemonStatus::BURN),
                });
            }
        }
        Abilities::SPICYSPRAY if attacker_choice.category != MoveCategory::Status => {
            attacker_choice.add_or_create_secondaries(Secondary {
                chance: 100.0,
                target: MoveTarget::User,
                effect: Effect::Status(PokemonStatus::BURN),
            });
        }
        Abilities::MOTORDRIVE => {
            if attacker_choice.move_type == PokemonType::ELECTRIC {
                attacker_choice.remove_all_effects();
                attacker_choice.set_always_hits();
                attacker_choice.target = MoveTarget::Opponent;
                attacker_choice.boost = Some(Boost {
                    boosts: StatBoosts {
                        attack: 0,
                        defense: 0,
                        special_attack: 0,
                        special_defense: 0,
                        speed: 1,
                        accuracy: 0,
                        evasion: 0,
                    },
                    target: MoveTarget::Opponent,
                });
                attacker_choice.category = MoveCategory::Status;
            }
        }
        Abilities::WINDRIDER => {
            if attacker_choice.flags.wind {
                attacker_choice.remove_all_effects();
                attacker_choice.set_always_hits();
                attacker_choice.target = MoveTarget::Opponent;
                attacker_choice.boost = Some(Boost {
                    boosts: StatBoosts {
                        attack: 1,
                        defense: 0,
                        special_attack: 0,
                        special_defense: 0,
                        speed: 0,
                        accuracy: 0,
                        evasion: 0,
                    },
                    target: MoveTarget::Opponent,
                });
                attacker_choice.category = MoveCategory::Status;
            }
        }
        Abilities::SUCTIONCUPS => {
            attacker_choice.flags.drag = false;
        }
        Abilities::WONDERGUARD => {
            if attacker_choice.category != MoveCategory::Status
                && type_effectiveness_modifier(&attacker_choice.move_type, &target_pkmn) <= 1.0
            {
                attacker_choice.remove_all_effects();
                attacker_choice.base_power = 0.0;
            }
        }
        // two Fairy Auras on the field boost only once
        Abilities::FAIRYAURA => {
            if attacker_choice.move_type == PokemonType::FAIRY
                && attacking_pkmn.ability != Abilities::FAIRYAURA
            {
                attacker_choice.base_power *= 1.33;
            }
        }
        Abilities::LEVITATE | Abilities::EELEVATE => {
            if attacker_choice.move_type == PokemonType::GROUND
                && attacker_choice.target == MoveTarget::Opponent
                && attacker_choice.move_id != Choices::THOUSANDARROWS
                && !defending_side
                    .volatile_statuses
                    .contains(&PokemonVolatileStatus::SMACKDOWN)
            {
                attacker_choice.base_power = 0.0;
            }
        }
        Abilities::STATIC => {
            if attacker_choice.flags.contact {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 30.0,
                    target: MoveTarget::User,
                    effect: Effect::Status(PokemonStatus::PARALYZE),
                })
            }
        }
        Abilities::CUTECHARM => {
            if attacker_choice.flags.contact && attracts(target_pkmn, attacking_pkmn) {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 30.0,
                    target: MoveTarget::User,
                    effect: Effect::VolatileStatus(PokemonVolatileStatus::ATTRACT),
                })
            }
        }
        Abilities::CURSEDBODY => {
            if attacker_choice.category != MoveCategory::Status
                && !matches!(
                    attacker_choice.move_id,
                    Choices::STRUGGLE | Choices::FUTURESIGHT | Choices::DOOMDESIRE
                )
            {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 30.0,
                    target: MoveTarget::User,
                    effect: Effect::VolatileStatus(PokemonVolatileStatus::DISABLE),
                })
            }
        }
        Abilities::WONDERSKIN => {
            if attacker_choice.category == MoveCategory::Status && attacker_choice.accuracy > 50.0 {
                attacker_choice.accuracy = 50.0;
            }
        }
        Abilities::THICKFAT => {
            if attacker_choice.move_type == PokemonType::FIRE
                || attacker_choice.move_type == PokemonType::ICE
            {
                attacker_choice.scale_attack(0.5);
            }
        }
        Abilities::FLASHFIRE => {
            if attacker_choice.move_type == PokemonType::FIRE {
                attacker_choice.remove_all_effects();
                attacker_choice.volatile_status = Some(VolatileStatus {
                    target: MoveTarget::Opponent,
                    volatile_status: PokemonVolatileStatus::FLASHFIRE,
                });
            }
        }
        Abilities::WELLBAKEDBODY => {
            if attacker_choice.move_type == PokemonType::FIRE {
                attacker_choice.remove_all_effects();
                attacker_choice.boost = Some(Boost {
                    boosts: StatBoosts {
                        attack: 0,
                        defense: 2,
                        special_attack: 0,
                        special_defense: 0,
                        speed: 0,
                        accuracy: 0,
                        evasion: 0,
                    },
                    target: MoveTarget::Opponent,
                });
            }
        }
        Abilities::DAZZLING => {
            if attacker_choice.priority > 0 {
                attacker_choice.accuracy = 0.0;
            }
        }
        Abilities::LIQUIDOOZE => {
            if let Some(drain) = attacker_choice.drain {
                attacker_choice.drain = Some(-1.0 * drain);
            }
        }
        Abilities::HEATPROOF => {
            if attacker_choice.move_type == PokemonType::FIRE {
                attacker_choice.scale_attack(0.5);
            }
        }
        Abilities::SHIELDDUST => {
            if let Some(secondaries) = &mut attacker_choice.secondaries {
                for secondary in secondaries.iter_mut() {
                    if secondary.target == MoveTarget::Opponent {
                        secondary.chance = 0.0;
                    }
                }
            }
        }
        Abilities::GRASSPELT => {
            if state.terrain_is_active(&Terrain::GRASSYTERRAIN)
                && !attacker_choice.targets_special_defense()
            {
                attacker_choice.scale_defense(1.5);
            }
        }
        Abilities::FURCOAT => {
            if !attacker_choice.targets_special_defense() {
                attacker_choice.scale_defense(2.0);
            }
        }
        Abilities::TANGLINGHAIR => {
            if attacker_choice.flags.contact {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    target: MoveTarget::User,
                    effect: Effect::Boost(StatBoosts {
                        attack: 0,
                        defense: 0,
                        special_attack: 0,
                        special_defense: 0,
                        speed: -1,
                        accuracy: 0,
                        evasion: 0,
                    }),
                })
            }
        }
        // Psychic Terrain stops a move of higher priority before it could be sent back
        Abilities::MAGICBOUNCE
            if attacker_choice.priority > 0
                && attacker_choice.side_condition.is_none()
                && state.terrain_is_active(&Terrain::PSYCHICTERRAIN)
                && defending_side.active_is_grounded() => {}
        Abilities::MAGICBOUNCE => {
            // a bounced Encore fails: its user's last move is the Encore itself
            if attacker_choice.move_id == Choices::ENCORE {
                attacker_choice.remove_all_effects();
                return;
            }
            if attacker_choice.flags.reflectable {
                // the move sent back keeps its priority, and Psychic Terrain guards its user too
                if attacker_choice.priority > 0
                    && attacker_choice.side_condition.is_none()
                    && state.terrain_is_active(&Terrain::PSYCHICTERRAIN)
                    && attacking_side.active_is_grounded()
                {
                    attacker_choice.fail();
                    return;
                }
                let user_is_behind_substitute =
                    substitute_stops(attacker_choice, target_pkmn, attacking_side);
                if user_is_behind_substitute {
                    attacker_choice.status = None;
                    attacker_choice.boost = None;
                    if attacker_choice.volatile_status.as_ref().is_some_and(|v| {
                        matches!(
                            v.volatile_status,
                            PokemonVolatileStatus::LEECHSEED
                                | PokemonVolatileStatus::CONFUSION
                                | PokemonVolatileStatus::YAWN
                        )
                    }) {
                        attacker_choice.volatile_status = None;
                    }
                }
                if user_answers_its_own_move(attacker_choice, attacking_pkmn) {
                    return;
                }
                // the bounced move is the holder's: its first user's accuracy boosts do not apply
                if let Some(base) = MOVES.get(&attacker_choice.move_id) {
                    attacker_choice.accuracy = base.accuracy;
                }
                attacker_choice.target = MoveTarget::User;
                // the holder saps the user's Attack
                if attacker_choice.move_id == Choices::STRENGTHSAP {
                    attacker_choice.heal =
                        strength_sap_heal(target_pkmn, attacking_side, MoveTarget::Opponent);
                }
                if let Some(side_condition) = &mut attacker_choice.side_condition {
                    if side_condition.target == MoveTarget::Opponent {
                        side_condition.target = MoveTarget::User;
                    }
                }
                if let Some(status) = &mut attacker_choice.status {
                    if status.target == MoveTarget::Opponent {
                        status.target = MoveTarget::User;
                    }
                }
                if let Some(volatile_status) = &mut attacker_choice.volatile_status {
                    if volatile_status.target == MoveTarget::Opponent {
                        volatile_status.target = MoveTarget::User;
                    }
                }
                if let Some(boost) = &mut attacker_choice.boost {
                    if boost.target == MoveTarget::Opponent {
                        boost.target = MoveTarget::User;
                    }
                }
            }
        }
        Abilities::STORMDRAIN => {
            if attacker_choice.move_type == PokemonType::WATER {
                attacker_choice.remove_all_effects();
                attacker_choice.set_always_hits();
                attacker_choice.target = MoveTarget::Opponent;
                attacker_choice.boost = Some(Boost {
                    boosts: StatBoosts {
                        attack: 0,
                        defense: 0,
                        special_attack: 1,
                        special_defense: 0,
                        speed: 0,
                        accuracy: 0,
                        evasion: 0,
                    },
                    target: MoveTarget::Opponent,
                });
                attacker_choice.category = MoveCategory::Status;
            }
        }
        Abilities::WATERCOMPACTION => {
            if attacker_choice.category != MoveCategory::Status
                && attacker_choice.move_type == PokemonType::WATER
            {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    target: MoveTarget::Opponent,
                    effect: Effect::Boost(StatBoosts {
                        attack: 0,
                        defense: 2,
                        special_attack: 0,
                        special_defense: 0,
                        speed: 0,
                        accuracy: 0,
                        evasion: 0,
                    }),
                });
            }
        }
        Abilities::JUSTIFIED => {
            if attacker_choice.category != MoveCategory::Status
                && attacker_choice.move_type == PokemonType::DARK
            {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    target: MoveTarget::Opponent,
                    effect: Effect::Boost(StatBoosts {
                        attack: 1,
                        defense: 0,
                        special_attack: 0,
                        special_defense: 0,
                        speed: 0,
                        accuracy: 0,
                        evasion: 0,
                    }),
                })
            }
        }
        Abilities::WATERABSORB => {
            if attacker_choice.move_type == PokemonType::WATER {
                attacker_choice.remove_all_effects();
                attacker_choice.base_power = 0.0;
                attacker_choice.heal = Some(Heal {
                    target: MoveTarget::Opponent,
                    amount: 0.25,
                });
                attacker_choice.category = MoveCategory::Status;
            }
        }
        Abilities::DRYSKIN => {
            if attacker_choice.move_type == PokemonType::WATER {
                attacker_choice.remove_all_effects();
                attacker_choice.base_power = 0.0;
                attacker_choice.heal = Some(Heal {
                    target: MoveTarget::Opponent,
                    amount: 0.25,
                });
                attacker_choice.category = MoveCategory::Status;
            } else if attacker_choice.move_type == PokemonType::FIRE {
                attacker_choice.base_power *= 1.25;
            }
        }
        Abilities::DAMP => {
            if [
                Choices::SELFDESTRUCT,
                Choices::EXPLOSION,
                Choices::MINDBLOWN,
                Choices::MISTYEXPLOSION,
            ]
            .contains(&attacker_choice.move_id)
            {
                attacker_choice.accuracy = 0.0;
                attacker_choice.heal = None;
            }
        }
        Abilities::VOLTABSORB => {
            if attacker_choice.move_type == PokemonType::ELECTRIC {
                attacker_choice.remove_all_effects();
                attacker_choice.set_always_hits();
                attacker_choice.base_power = 0.0;
                attacker_choice.heal = Some(Heal {
                    target: MoveTarget::Opponent,
                    amount: 0.25,
                });
                attacker_choice.category = MoveCategory::Status;
            }
        }
        Abilities::OVERCOAT => {
            if attacker_choice.flags.powder {
                attacker_choice.remove_all_effects();
                attacker_choice.accuracy = 0.0
            }
        }
        Abilities::GOODASGOLD => {
            if attacker_choice.category == MoveCategory::Status
                && targets_the_opposing_pokemon(attacker_choice)
            {
                attacker_choice.fail();
            }
        }
        Abilities::RATTLED => {
            if attacker_choice.category != MoveCategory::Status
                && (attacker_choice.move_type == PokemonType::BUG
                    || attacker_choice.move_type == PokemonType::DARK
                    || attacker_choice.move_type == PokemonType::GHOST)
            {
                attacker_choice.add_or_create_secondaries(Secondary {
                    chance: 100.0,
                    target: MoveTarget::Opponent,
                    effect: Effect::Boost(StatBoosts {
                        attack: 0,
                        defense: 0,
                        special_attack: 0,
                        special_defense: 0,
                        speed: 1,
                        accuracy: 0,
                        evasion: 0,
                    }),
                });
            }
        }
        Abilities::WATERBUBBLE => {
            if attacker_choice.move_type == PokemonType::FIRE {
                attacker_choice.scale_attack(0.5);
            }
        }
        Abilities::PURIFYINGSALT => {
            if attacker_choice.move_type == PokemonType::GHOST {
                attacker_choice.scale_attack(0.5);
            }
        }
        _ => {}
    }
}
