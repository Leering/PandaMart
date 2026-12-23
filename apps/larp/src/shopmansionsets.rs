//! The furniture of every kind of room in every style, small and full. Metres
//! and degrees.
//!
//! The origin is the middle of the room. The first axis runs across, the second
//! from the door to the feature wall. A position is a share of half the room
//! plus an offset. `rooms` gives the rest of the rules.
use super::super::mansionplan::RoomKind;
use super::choice::Style;
use super::rooms::{GLASS, LAMP, Lamp, Model, Part, Pose::*, Set, Wall::*, l, m, p};
use super::salon::Kind;

/// Small and full, by style in the order of `Style::ALL`.
pub(super) fn set(kind: RoomKind, style: Style, full: bool) -> &'static Set {
    let sets = match kind {
        RoomKind::Living => &LIVING,
        RoomKind::Dining => &DINING,
        RoomKind::Kitchen => &KITCHEN,
        RoomKind::Bedroom => &BEDROOM,
        RoomKind::Bathroom => &BATHROOM,
        RoomKind::Dressing => &DRESSING,
        RoomKind::Study => &STUDY,
        RoomKind::Library => &LIBRARY,
        RoomKind::Cinema => &CINEMA,
        RoomKind::Gym => &GYM,
        RoomKind::Bar => &BAR,
        RoomKind::Vault => &VAULT,
        RoomKind::Empty => &EMPTY,
        RoomKind::Aquarium => &AQUARIUM,
    };
    &sets[style as usize][full as usize]
}

/// The same in its second look, if it has one: the long dining table is
/// dark, and the kitchen is black with a marble sink.
pub(super) fn set_with(
    kind: RoomKind,
    style: Style,
    full: bool,
    second: bool,
) -> &'static Set {
    match (kind, style, full, second) {
        (RoomKind::Dining, Style::WarmModern, true, true) => &DARK_TABLE,
        (RoomKind::Kitchen, _, _, true) => &BLACK_KITCHEN[style as usize][usize::from(full)],
        _ => set(kind, style, full),
    }
}

/// The same furniture along one wall. Whichever has more of it in a room is
/// built.
pub(super) fn in_a_row(kind: RoomKind, style: Style, full: bool) -> Option<&'static Set> {
    (kind == RoomKind::Bathroom && full).then(|| &BATH_ROW[style as usize])
}

/// The same for an aquarium which stands on its table.
pub(super) fn before_table(style: Style, full: bool) -> &'static Set {
    &AQUARIUM_TABLE[style as usize][full as usize]
}

/// A group for a hall. The origin is its middle, or the foot of the wall for
/// one which stands against a wall.
pub(super) fn hall(kind: Kind, style: Style) -> &'static Set {
    let sets = match kind {
        Kind::Entry => &GROUP_ENTRY,
        Kind::Grand => &GROUP_GRAND,
        Kind::Ends => &GROUP_ENDS,
        Kind::Lounge => &GROUP_LOUNGE,
        Kind::Chairs => &GROUP_CHAIRS,
        Kind::Console => &GROUP_CONSOLE,
        Kind::Art => &GROUP_ART,
        Kind::Statue => &GROUP_STATUE,
        Kind::Figure => &GROUP_FIGURE,
        Kind::Piano => &GROUP_PIANO,
        Kind::Light => &GROUP_LIGHT,
        Kind::Plant => &GROUP_PLANT,
    };
    &sets[style as usize]
}

/// For a passage which is too narrow or too low for the lamps of its style.
pub(super) fn spot(style: Style) -> &'static Set {
    &GROUP_SPOT[style as usize]
}

/// Boxes of what is seen, as the game gives them for the model on its own
/// (survey, HomeScout 20261222-015655-269 and later). The shop's records come
/// from the same call and are larger for 62 of these: up to 8 cm lower, and 1.4
/// times as wide for round tables. The rest is as the shop has it. The last 57
/// are not on sale.
pub(super) static MODELS: [&Model; 162] = [
    &ACCENT_TABLE,
    &ARCHITECTURE_BOOKS,
    &ARTISAN_RUG,
    &ART_BOOKS,
    &ART_SCULPTURE,
    &BANKER_LAMP,
    &BAR_CART,
    &BAR_FRIDGE,
    &BAY_ARMCHAIR,
    &BAY_COFFEE_TABLE,
    &BEDSIDE_STAND,
    &BIRD_STATUE,
    &BOARDROOM_TABLE,
    &BONSAI_TREE,
    &BOOK_STACK,
    &BOUILLOTTE_LAMP,
    &BOX_SHADE_LAMP,
    &BRASS_CLOTHES_RAIL,
    &BROADCAST_DESK,
    &BUD_VASE,
    &CANDELABRA,
    &CANDLE_SET,
    &CARVED_CHAIR,
    &CARVED_TABLE,
    &CAR_BOOK_SET,
    &CEO_DESK,
    &CHAMPIONSHIP_TROPHY,
    &CINEMA_SOFA,
    &CONFERENCE_CHAIR,
    &CONVECTION_OVEN,
    &CORDLESS_DRUM_LAMP,
    &COURTSIDE_ARMCHAIR,
    &CRAFT_SHELVES,
    &CYLINDER_LAMP,
    &DEN_ARMCHAIR,
    &DRESSING_CHAIR,
    &DRESSING_TABLE,
    &EXECUTIVE_CHAIR,
    &EXERCISE_BIKE,
    &FOLDED_TOWEL_SET,
    &FOUR_SEAT_SOFA,
    &FRUIT_BOWL,
    &GILDED_CONSOLE,
    &GLOBE_BAR,
    &HALL_BENCH,
    &HARBOR_ARMCHAIR,
    &HOTEL_CABINET,
    &HOTEL_DOUBLE_BED,
    &BATH,
    &JEWELRY_COUNTER,
    &KING_BED,
    &LAGOON_ARMCHAIR,
    &LIBRARY_ARMCHAIR,
    &LION_STATUE,
    &LOFT_COFFEE_TABLE,
    &LOUNGE_RUG,
    &LOUNGE_SIDEBOARD,
    &MARBLE_SIDE_TABLE,
    &MERMAID_STATUE,
    &MODERN_CHAIR,
    &MODERN_SOFA,
    &MODERN_TABLE,
    &MUSEUM_BENCH,
    &NAUTICAL_BOOKS,
    &NECKLACE_BUST,
    &OVERTIME_CHAIR,
    &PARLOR_BENCH,
    &PARLOR_PIANO,
    &PETAL_OTTOMAN,
    &PHILODENDRON,
    &PIANO_BENCH,
    &PLAZA_SEAT,
    &POTTED_ORCHID,
    &POTTED_YUCCA,
    &POWER_RACK,
    &QUEEN_BED,
    &ROUND_SIDE_TABLE,
    &RUBBER_MAT,
    &SEWING_DESK,
    &SNAKE_PLANT,
    &SQUARE_TABLE,
    &STARTER_SOFA,
    &STUDIO_STOOL,
    &SUITE_ARMCHAIR,
    &SUITE_WARDROBE,
    &TABLE_LAMP,
    &TASK_CHAIR,
    &TERMINAL_COFFEE_TABLE,
    &TOILET,
    &TOWER_SPEAKER,
    &TROPHY_CONSOLE,
    &TUFTED_LISTENING_CHAIR,
    &TWO_SEAT_DINING_TABLE,
    &URN_LAMP,
    &VANITY_STOOL,
    &VIP_LOUNGE_TABLE,
    &WATCH_STAND,
    &WEEKEND_QUEEN_BED,
    &WHITE_WARDROBE,
    &WINE_BOTTLE_SET,
    &WINE_RACK,
    &WOODEN_ARMOIRE,
    &YACHT_DINING_TABLE,
    &YACHT_SOFA,
    &YOGA_MAT,
    &ZZ_PLANT,
    &SCREEN,
    &MARBLE_TABLE,
    &TREADMILL,
    &WEIGHT_RACK,
    &WEIGHT_BENCH,
    &SOFA_CURVED_BK04_01A,
    &LIGHT_PENDANT_DOME_01A,
    &KITCHEN_01A,
    &FRIDGE_NB15B_HOT1B_01A,
    &COOKER_02A,
    &COOKER_HOB_01A,
    &WALL_ART_L_01A,
    &WALL_ART_L_01B,
    &WALL_ART_L_02A,
    &BED_BK04_APT_1_01A,
    &RUG_FUR_02A,
    &SINK_UNIT_03A,
    &RUG_06A,
    &LIGHT_CHANDELIER_SEMIFLUSH_06A,
    &TABLE_COFFEE_20A,
    &METAL_ROUND_SCULPTURE_01,
    &STATUE_CLASSICAL_01A,
    &STATUE_HORSE_01A,
    &STATUE_CLASSICAL_02A,
    &ART_CANVAS_01A,
    &LIGHT_CHANDELIER_SEMIFLUSH_14A,
    &LIGHT_CHANDELIER_SEMIFLUSH_07A,
    &LIGHT_CHANDELIER_01A,
    &ART_CANVAS_04A,
    &DOOR_INT_VI08_CLOSET,
    &GATE_RES_18A,
    &LE_TUBE_LED_26MM,
    &BK04_STONEPANEL_08A_1_186X3M,
    &BK04_WOOD_01A,
    &BK04_STONEPANEL_02A_1_3X3_2M,
    &RUG_04A,
    &RUG_16A,
    &CHAIR_ARM_05A,
    &RUG_RUNNER_02A,
    &VEG_POT_TOPIARY_LONG_SML_01,
    &RUG_08A,
    &CHAIR_ARM_04B,
    &VEG_POT_LAUREL_LRG_04,
    &SOFA_41A_2S,
    &SIDEBOARD_WOOD_02A,
    &SIDEBOARD_WOOD_03A,
    &PREFAB_AM_WALL_PILLAR_01,
    &CLUB_NINE1NINE_STATUE_01A,
    &RUG_08C,
    &RUG_07A,
    &BAR_SHELVING,
    &SIDEBOARD_01A,
    &DISPLAY_CABINET,
    &YACHT_DINING_TABLE_DARK,
    &SINK_UNIT_08A,
    &CEILING_SPOT,
];
static ACCENT_TABLE: Model = m("prop_am_table_side_small_04a", [-0.3522374, -0.3634691, 0.], [0.353027, 0.36377, 0.450195]);
static ARCHITECTURE_BOOKS: Model = m("prop_am_book_architecture_stack_01a", [-0.120605, -0.15005188, 0.], [0.1696281, 0.193848, 0.06369627]);
static ARTISAN_RUG: Model = m("mint_rug_artisan_01a", [-1.49999, -2.00001, 0.], [1.49999, 2.00001, 0.009666854]);
static ART_BOOKS: Model = m("prop_am_books_artisan_01a", [-0.13303147, -0.15841973, -3.036e-07], [0.13480146, 0.17264172, 0.083008]);
static ART_SCULPTURE: Model = m("prop_am_art_sculpture_01a", [-0.3735, -0.1899, 0.], [0.2397, 0.1899, 1.8896]);
static BANKER_LAMP: Model = m("prop_am_light_table_task_banker_01a", [-0.14860623, -0.160645, -0.0007298961], [0.14765023, 0.09915648, 0.4129371]);
static BAR_CART: Model = m("prop_am_drinks_trolley_01a", [-0.44043, -0.25625774, -0.021709174], [0.42725116, 0.26114774, 1.1294221]);
static BAR_FRIDGE: Model = m("prop_am_bar_fridge_01a", [-0.6182, -0.3882, 0.], [0.6182, -0.0034, 0.8501]);
static BAY_ARMCHAIR: Model = m("prop_am_chair_arm_18a", [-0.3423, -0.3008, 0.], [0.3423, 0.2998, 0.8398]);
static BAY_COFFEE_TABLE: Model = m("prop_am_table_coffee_12a", [-0.502, -0.502, 0.], [0.502, 0.502, 0.4502]);
static BEDSIDE_STAND: Model = m("mint_table_side_01a", [-0.32684126, -0.32655853, -0.0009779036], [0.32770455, 0.32792825, 0.57373]);
static BIRD_STATUE: Model = m("prop_am_statue_bird_01a", [-0.9771911, -0.13976872, -0.0009038448], [0.7748083, 0.14598578, 1.6044735]);
static BOARDROOM_TABLE: Model = m("prop_am_table_conference_01a", [-1.8203, -0.6494, 0.], [1.8198, 0.6509, 0.751]);
static BONSAI_TREE: Model = m("veg_pot_bonsai_int_01", [-0.1836, -0.1011, 0.], [0.1846, 0.0815, 0.4697]);
static BOOK_STACK: Model = m("prop_am_book_art_stack_01a", [-0.13, -0.161, 0.], [0.131, 0.161, 0.104]);
static BOUILLOTTE_LAMP: Model = m("prop_am_light_table_bouillotte_01a", [-0.15557705, -0.1896898, -0.000977], [0.19650377, 0.17841852, 0.5815161]);
static BOX_SHADE_LAMP: Model = m("prop_am_light_table_box_02a", [-0.18469633, -0.10791, -0.00933129], [0.18568142, 0.10840989, 0.8658308]);
static BRASS_CLOTHES_RAIL: Model = m("gmt_rail_stand_high_01a_brass", [-0.732422, -0.229004, 0.012207], [0.73149866, 0.229004, 1.7174501]);
static BROADCAST_DESK: Model = m("prop_am_bk04_apt1b_desk_01a", [-1.1641, -0.4355, 0.], [1.1641, 0.437, 0.75]);
static BUD_VASE: Model = m("prop_am_vase_06a", [-0.23, -0.23, 0.], [0.23, 0.23, 1.0107]);
static CANDELABRA: Model = m("prop_am_candelabra_01a", [-0.20139138, -0.16429403, 0.], [0.202148, 0.16429403, 0.512207]);
static CANDLE_SET: Model = m("prop_am_candles_01a", [-0.0757, -0.2002, -0.0005], [0.2344, 0.1167, 0.207]);
static CARVED_CHAIR: Model = m("prop_am_chair_ornate_01a", [-0.3657, -0.3315, 0.], [0.3657, 0.3506, 1.1499]);
static CARVED_TABLE: Model = m("prop_am_table_ornate_01a", [-0.6499, -0.6499, 0.], [0.6499, 0.6499, 0.7485]);
static CAR_BOOK_SET: Model = m("prop_am_books_cars_01a", [-0.40473908, -0.157227, -0.0009972155], [0.41206443, 0.15442756, 0.3074116]);
static CEO_DESK: Model = m("mint_dn10_desk_ornate_01a", [-1.1724, -0.498, 0.], [1.1724, 0.498, 0.7568]);
static CHAMPIONSHIP_TROPHY: Model = m("prop_am_trophy_generic_03a", [-0.08438467, -0.078045644, -3.986e-07], [0.08438467, 0.078045644, 0.536133]);
static CINEMA_SOFA: Model = m("prop_am_sofa_33a_3s", [-1.2065, -0.4189, 0.], [1.2002, 0.4038, 0.8535]);
static CONFERENCE_CHAIR: Model = m("prop_am_chair_office_10a", [-0.3335, -0.3335, 0.], [0.3335, 0.3921, 1.1143]);
static CONVECTION_OVEN: Model = m("prop_am_oven_convection_01a", [-0.302246, -0.368652, 0.], [0.300293, 0.309082, 0.44000143]);
static CORDLESS_DRUM_LAMP: Model = m("prop_am_light_table_cordless_drum_01a", [-0.0601, -0.0601, 0.], [0.0601, 0.0601, 0.2682]);
static COURTSIDE_ARMCHAIR: Model = m("prop_am_chair_arm_06a", [-0.4067, -0.7383, 0.], [0.4067, 0.0283, 1.0098]);
static CRAFT_SHELVES: Model = m("mint_shelves_wooden_01a", [-0.9999113, -0.33720016, -0.517031], [0.999883, 8.39233e-05, 0.517031]);
static CYLINDER_LAMP: Model = m("prop_am_light_table_cylinder_02a", [-0.1011, -0.1011, 0.], [0.1011, 0.1011, 0.646]);
static DEN_ARMCHAIR: Model = m("prop_am_sofa_20a_1s", [-0.4214, -0.4268, 0.], [0.4209, 0.4331, 0.8574]);
static DRESSING_CHAIR: Model = m("prop_am_chair_modern_09a", [-0.4136, -0.3394, 0.], [0.4136, 0.5366, 0.9907]);
static DRESSING_TABLE: Model = m("prop_am_table_makeup_01a", [-0.4292, -0.2783, 0.0005], [0.4292, 0.2866, 1.4424]);
static EXECUTIVE_CHAIR: Model = m("prop_am_chair_manager_01a", [-0.422, -0.379, 0.], [0.422, 0.355, 1.142]);
static EXERCISE_BIKE: Model = m("prop_am_exercise_bike_01a", [-0.2798, -0.5059, 0.], [0.2754, 0.6196, 1.0552]);
static FOLDED_TOWEL_SET: Model = m("prop_am_towel_pile_3h_01a", [-0.25076082, -0.17869584, -9.61423e-05], [0.2569948, 0.19855839, 0.170898]);
static FOUR_SEAT_SOFA: Model = m("prop_am_sofa_39a_4s", [-1.6642247, -0.472168, -0.0064485893], [1.6673295, 0.63022196, 0.7699054]);
static FRUIT_BOWL: Model = m("prop_am_con_bowl_fruit_01a", [-0.21, -0.21, 0.], [0.21, 0.21, 0.186]);
static GILDED_CONSOLE: Model = m("prop_am_table_console_louisxv_01a", [-1.076, -0.423, 0.], [1.076, 0.423, 0.956]);
static GLOBE_BAR: Model = m("prop_am_drinks_globe_01a", [-0.3799, -0.3799, 0.], [0.3799, 0.3799, 0.98]);
static HALL_BENCH: Model = m("prop_am_bench_int_01a", [-0.6, -0.225, 0.], [0.601, 0.226, 0.451]);
static HARBOR_ARMCHAIR: Model = m("prop_am_chair_arm_04a", [-0.7148, -0.7344, 0.], [0.7148, 0.1733, 0.7646]);
static HOTEL_CABINET: Model = m("mint_hotel_cabinet_01a", [-1.00146, -0.351074, -0.000488], [1.00098, 0.350586, 0.907715]);
static HOTEL_DOUBLE_BED: Model = m("prop_am_bed_double_nb15b_hotel_01a", [-0.927246, -2.48291, 0.], [0.912598, 0., 0.898438]);
/// Three closed sides, the fourth belongs against a wall.
static BATH: Model = m("mint_bath_01a", [-0.8677, -0.8584, -0.0005], [0.8667, 0.0063, 0.5]);
static JEWELRY_COUNTER: Model = m("prop_am_jewel_counter_w_01a", [-0.600586, -0.33082375, -0.0078109503], [0.6006259, 0.33107576, 0.902415]);
static KING_BED: Model = m("prop_am_bed_king_02a", [-1.3174, -2.4399, 0.], [1.2314, 0., 1.1587]);
static LAGOON_ARMCHAIR: Model = m("prop_am_chair_arm_11a", [-0.2593, -0.3257, 0.], [0.2593, 0.2109, 1.042]);
static LIBRARY_ARMCHAIR: Model = m("prop_am_chair_arm_12a", [-0.3838, -0.5303, 0.], [0.3877, 0.4111, 1.0107]);
static LION_STATUE: Model = m("prop_am_statue_lion_01a", [-0.3652, -0.7129, 0.], [0.354, 0.6655, 1.332]);
static LOFT_COFFEE_TABLE: Model = m("prop_am_table_coffee_31a", [-0.4888, -0.3501, 0.], [0.4888, 0.3501, 0.5]);
static LOUNGE_RUG: Model = m("prop_am_rug_ky35_01a", [-1.2485, -1.5254, -0.0059], [1.25, 1.5171, 0.0112]);
static LOUNGE_SIDEBOARD: Model = m("mint_sideboard_wood_01a", [-0.9053, -0.2524, -0.001], [0.9048, 0.25, 0.8999]);
static MARBLE_SIDE_TABLE: Model = m("mint_table_side_marble_01a", [-0.2432, -0.2432, 0.], [0.2432, 0.2432, 0.6001]);
static MERMAID_STATUE: Model = m("prop_am_statue_mermaid_02a", [-0.333984, -0.24682572, -2.1979e-06], [0.22325973, 0.24680972, 0.860472]);
static MODERN_CHAIR: Model = m("prop_am_chair_modern_14a", [-0.3848, -0.3838, 0.], [0.3848, 0.3843, 0.75]);
static MODERN_SOFA: Model = m("prop_am_sofa_modern_01a", [-1.65, -0.534, 0.], [1.65, 0.552, 0.859]);
static MODERN_TABLE: Model = m("prop_am_table_modern_03a", [-1.2251, -0.5, 0.], [1.2251, 0.5, 0.75]);
static MUSEUM_BENCH: Model = m("prop_am_bench_int_11a", [-1.2637, -0.2578, 0.], [1.0371, 0.2593, 0.4976]);
static NAUTICAL_BOOKS: Model = m("prop_am_books_nautical_01a", [-0.206543, -0.139648, 0.], [0.206543, 0.13665032, 0.026273001]);
static NECKLACE_BUST: Model = m("prop_am_jewel_bust_01a", [-0.1211, -0.0983, 0.], [0.1214, 0.0967, 0.3934]);
static OVERTIME_CHAIR: Model = m("prop_am_chair_office_08a", [-0.3057, -0.3096, 0.], [0.3057, 0.3545, 0.9126]);
static PARLOR_BENCH: Model = m("prop_am_bench_int_08a", [-0.962402, -0.268555, 0.], [0.962402, 0.270508, 0.460938]);
static PARLOR_PIANO: Model = m("prop_am_piano_01a", [-0.856, -1.127, 0.], [0.833, 1.127, 1.9053]);
static PETAL_OTTOMAN: Model = m("mint_footstool_01a", [-0.521, -0.521, 0.], [0.521, 0.521, 0.4702]);
static PHILODENDRON: Model = m("veg_pot_philodendron_int_01", [-0.3745, -0.4644, 0.], [0.3926, 0.4526, 1.7232]);
static PIANO_BENCH: Model = m("prop_am_piano_bench_01a", [-0.427734, -0.18814524, 0.], [0.427734, 0.188477, 0.455078]);
static PLAZA_SEAT: Model = m("prop_am_sofa_11a_1s", [-0.5356, -0.4722, 0.], [0.5312, 0.4497, 0.8628]);
static POTTED_ORCHID: Model = m("veg_pot_orchid_int_01", [-0.14892037, -0.12664483, 0.], [0.187988, 0.121845454, 0.59251857]);
static POTTED_YUCCA: Model = m("veg_pot_yucca_int_02", [-0.6924, -0.4688, 0.], [0.6084, 0.5605, 2.2368]);
static POWER_RACK: Model = m("prop_am_gym_rack_power_01a", [-0.852051, -1.16162, -2.09808e-05], [0.852539, 1.16211, 2.3000178]);
static QUEEN_BED: Model = m("prop_am_bed_queen_02a", [-1.0059, -2.4199, -0.0005], [0.9575, 0., 1.1587]);
static ROUND_SIDE_TABLE: Model = m("prop_am_table_side_small_07a", [-0.3501, -0.3501, 0.], [0.3501, 0.3501, 0.5498]);
static RUBBER_MAT: Model = m("mint_mat_rubber_01a", [-0.899971, -0.51123, 0.], [0.90244293, 0.60369617, 0.017578]);
static SEWING_DESK: Model = m("mint_desk_wood_01a", [-0.860352, -0.40541828, -0.000977], [0.858887, 0.40332, 0.750977]);
static SNAKE_PLANT: Model = m("veg_pot_snakeplant_int_02", [-0.2754, -0.3457, 0.], [0.27, 0.3262, 1.3276]);
static SQUARE_TABLE: Model = m("mint_yacht_coffee_table_01c", [-0.6016, -0.6021, 0.], [0.6016, 0.6021, 0.4028]);
static STARTER_SOFA: Model = m("prop_am_sofa_13a_2s", [-1.7441, -0.5269, 0.], [1.7441, 0.438, 0.8706]);
static STUDIO_STOOL: Model = m("prop_am_chair_stool_26a", [-0.2026, -0.2446, 0.], [0.2061, 0.228, 1.]);
static SUITE_ARMCHAIR: Model = m("prop_am_chair_arm_15a", [-0.395, -0.3623, 0.], [0.395, 0.437, 0.9902]);
static SUITE_WARDROBE: Model = m("prop_am_furnset02_wardrobe_01a", [-0.8374, -1.4062, 0.], [0.7764, 0.0073, 2.294]);
static TABLE_LAMP: Model = m("prop_am_light_table_02a", [-0.332, -0.334, 0.], [0.332, 0.331, 0.629]);
static TASK_CHAIR: Model = m("prop_am_chair_office_06a", [-0.3867, -0.3408, 0.], [0.3882, 0.3984, 1.]);
static TERMINAL_COFFEE_TABLE: Model = m("prop_am_table_coffee_27a", [-0.5, -0.5, 0.], [0.5, 0.5, 0.46]);
static TOILET: Model = m("mint_toilet_01a", [-0.189, -0.6426, -0.0039], [0.1938, -0.001, 0.8716]);
static TOWER_SPEAKER: Model = m("prop_am_speaker_03a", [-0.18771684, -0.237305, 0.], [0.18771684, 0.23261316, 2.15869]);
static TROPHY_CONSOLE: Model = m("prop_am_table_console_05a", [-0.7998, -0.2749, 0.], [0.7998, 0.2749, 0.7998]);
static TUFTED_LISTENING_CHAIR: Model = m("prop_am_chair_leather_02a", [-0.4756, -0.4272, 0.], [0.4756, 0.3906, 1.1509]);
static TWO_SEAT_DINING_TABLE: Model = m("prop_am_table_dining_02b", [-0.6499, -0.6499, 0.], [0.6499, 0.6499, 0.75]);
static URN_LAMP: Model = m("prop_am_light_table_urn_01a", [-0.26041728, -0.26245147, -0.0001032725], [0.26041815, 0.26066205, 0.875]);
static VANITY_STOOL: Model = m("prop_am_table_makeup_stool_01a", [-0.2251, -0.2251, -0.0005], [0.2251, 0.2251, 0.4561]);
static VIP_LOUNGE_TABLE: Model = m("mint_vip_lounge_table_sb01_clb1b_01a", [-0.30131888, -0.3000002, -0.000977], [0.29999924, 0.3000002, 1.05132]);
static WATCH_STAND: Model = m("gmt_acc_watch_display_stand_01", [-0.10112036, -0.06469835, -0.0001611486], [0.099121, 0.042850155, 0.16405341]);
static WEEKEND_QUEEN_BED: Model = m("prop_am_bed_queen_nb13b_01a", [-0.9141, -2.3086, 0.], [0.8999, 0., 1.0938]);
static WHITE_WARDROBE: Model = m("prop_am_wardrobe_01a", [-0.7266, -0.6836, 0.], [0.7266, 0., 2.1968]);
static WINE_BOTTLE_SET: Model = m("prop_am_wine_row_01a", [-0.4414, -0.147, 0.], [0.4448, 0.144, 0.3364]);
static WINE_RACK: Model = m("prop_am_wine_displayrack_01a", [-0.3555, -0.4219, 0.], [0.3628, 0.0044, 1.3447]);
static WOODEN_ARMOIRE: Model = m("mint_wardrobe_wooden_01a", [-0.825195, -0.29612473, -0.001465], [0.82525826, 0.2960709, 2.00146]);
pub(super) static YACHT_DINING_TABLE: Model = m("mint_yacht_dining_table_01a", [-1.800956, -0.6031509, 0.], [1.8010108, 0.60316926, 0.751328]);
/// Its front looks along +Y, unlike that of every other seat (HomeScout
/// 20261222-202246-616).
static YACHT_SOFA: Model = m("mint_yacht_seat_01a", [-1.8511, -0.7759, 0.], [1.8511, 0.7749, 0.8804]);
static YOGA_MAT: Model = m("prop_am_yogamat_01a", [-0.089110926, -0.3047466, -0.023376912], [0.10195872, 0.3047466, 0.1499229]);
static ZZ_PLANT: Model = m("veg_pot_zamioculous_int_01", [-0.3628, -0.4277, 0.], [0.4644, 0.5376, 1.7817]);
static SCREEN: Model = m("mint_projector_screen_01a", [-1.3590012, -0.3408249, -1.65479], [1.44629, 0.003906, 0.21392499]);
static MARBLE_TABLE: Model = m("mint_table_marble_01a", [-1.0059, -1.0059, 0.], [1.0059, 1.0059, 0.7515]);
static TREADMILL: Model = m("prop_am_gym_treadmill_01a", [-0.4362044, -1.0434545, -2.60025e-05], [0.4360624, 1.0710183, 1.43994]);
static WEIGHT_RACK: Model = m("prop_am_weight_rack_01a", [-0.78327805, -0.30934322, -0.023347855], [0.78309256, 0.3471312, 1.1363479]);
static WEIGHT_BENCH: Model = m("prop_am_weight_bench_01b", [-0.26373097, -0.6191498, -6.0014e-06], [0.252269, 0.6506866, 0.45647025]);
static SOFA_CURVED_BK04_01A: Model = m("prop_am_sofa_curved_bk04_01a", [-3.5147, -0.7935, 0.], [3.1655, 1.7041, 0.8423]);
static LIGHT_PENDANT_DOME_01A: Model = m("mint_light_pendant_dome_01a", [-0.6064, -0.6064, -1.2026], [0.6064, 0.6064, 0.]);
static KITCHEN_01A: Model = m("mint_kitchen_01a", [-1.5054, -0.6567, -0.0029], [1.5034, 0.0005, 2.3398]);
static FRIDGE_NB15B_HOT1B_01A: Model = m("prop_am_fridge_nb15b_hot1b_01a", [-0.4512, -0.9702, 0.], [0.4487, 0., 2.4199]);
static COOKER_02A: Model = m("prop_am_cooker_02a", [-0.3057, -0.7788, 0.], [0.5303, -0.0083, 0.958]);
static COOKER_HOB_01A: Model = m("mint_cooker_hob_01a", [-0.2695, -0.3062, -0.0205], [0.2695, 0.3062, 0.0205]);
static WALL_ART_L_01A: Model = m("mint_wall_art_l_01a", [-1.0449, -0.0522, 0.0015], [1.0449, 0., 2.0884]);
static WALL_ART_L_01B: Model = m("mint_wall_art_l_01b", [-1.0454, -0.0542, 0.0015], [1.0444, 0., 2.0884]);
static WALL_ART_L_02A: Model = m("mint_wall_art_l_02a", [-0.9346, -0.0571, -0.002], [0.9346, -0.002, 1.8711]);
static BED_BK04_APT_1_01A: Model = m("prop_am_bed_bk04_apt_1_01a", [-1.2686, -2.3682, 0.], [1.2686, 0., 0.9814]);
static RUG_FUR_02A: Model = m("mint_rug_fur_02a", [-1.7363, -1.2871, -0.0146], [1.7798, 1.2598, 0.0229]);
static SINK_UNIT_03A: Model = m("mint_sink_unit_03a", [-0.7925, -0.5952, 0.], [0.7954, -0.0073, 0.9971]);
static RUG_06A: Model = m("mint_rug_06a", [-1.8872, -3.3667, -0.001], [1.8779, 3.3179, 0.0205]);
static LIGHT_CHANDELIER_SEMIFLUSH_06A: Model = m("prop_am_light_chandelier_semiflush_06a", [-1.0144, -1.0159, -0.9512], [1.0183, 1.0169, 0.001]);
static TABLE_COFFEE_20A: Model = m("prop_am_table_coffee_20a", [-0.8501, -0.8506, 0.], [0.8501, 0.8506, 0.4503]);
static METAL_ROUND_SCULPTURE_01: Model = m("mint_metal_round_sculpture_01", [-0.896, -0.8906, -0.9053], [0.896, 0.8906, 0.9053]);
static STATUE_CLASSICAL_01A: Model = m("prop_am_statue_classical_01a", [-0.4214, -0.3783, 0.], [0.3811, 0.3833, 2.8628]);
static STATUE_HORSE_01A: Model = m("prop_am_statue_horse_01a", [-0.3913, -1.3309, -0.0022], [0.3912, 1.3131, 2.5605]);
static STATUE_CLASSICAL_02A: Model = m("prop_am_statue_classical_02a", [-0.3502, -0.4812, -0.001], [0.3282, 0.3008, 2.792]);
static ART_CANVAS_01A: Model = m("mint_art_canvas_01a", [-0.5127, -0.0098, -1.0249], [0.5127, 0.0098, 1.0249]);
static LIGHT_CHANDELIER_SEMIFLUSH_14A: Model = m("prop_am_light_chandelier_semiflush_14a", [-0.5984, -0.5984, -0.9955], [0.5984, 0.5984, 0.0388]);
static LIGHT_CHANDELIER_SEMIFLUSH_07A: Model = m("prop_am_light_chandelier_semiflush_07a", [-1.3765, -1.3765, -1.8804], [1.3765, 1.3765, 0.0005]);
pub(super) const SPOT: &str = "le_led_light_ceiling_recessed_01a";
/// It shines by itself, a bright disc of 0.15 m in the ceiling.
static CEILING_SPOT: Model = m(SPOT, [-0.0742, -0.0742, -0.0015], [0.0742, 0.0742, 0.0195]);
static LIGHT_CHANDELIER_01A: Model = m("prop_am_light_chandelier_01a", [-0.7503, -0.7522, -1.2197], [0.7515, 0.7496, 0.0015]);
static ART_CANVAS_04A: Model = m("mint_art_canvas_04a", [-1.165, -0.02, -0.6577], [1.1689, 0., 0.6577]);
static DOOR_INT_VI08_CLOSET: Model = m("prop_am_door_int_vi08_closet", [-1.3, -0.0117, -0.01], [0.01, 0.0117, 2.9951]);
static GATE_RES_18A: Model = m("prop_am_gate_res_18a", [-0.01, -0.0664, -0.01], [5., 0.0669, 1.8]);
static LE_TUBE_LED_26MM: Model = m("le_tube_led_26mm", [-0.0137, -0.0132, -0.5], [0.0132, 0.0132, 0.5]);
static BK04_STONEPANEL_08A_1_186X3M: Model = m("prop_am_bk04_stonepanel_08a_1_186x3m", [-0.001, -0.6953, -1.7378], [0.0161, 0.4897, 1.2124]);
static BK04_WOOD_01A: Model = m("prop_am_bk04_wood_01a", [-1.25, -0.0063, 0.], [0., 0.02, 2.9502]);
static BK04_STONEPANEL_02A_1_3X3_2M: Model = m("prop_am_bk04_stonepanel_02a_1_3x3_2m", [-0.625, -0.02, -1.5752], [0.625, 0.0024, 1.5752]);
static RUG_04A: Model = m("mint_rug_04a", [-1.8892, -2.8135, 0.0078], [1.9521, 2.8174, 0.0366]);
static RUG_16A: Model = m("mint_rug_16a", [-1.4927, -2.1543, 0.], [1.478, 2.1484, 0.0381]);
static CHAIR_ARM_05A: Model = m("prop_am_chair_arm_05a", [-0.4541, -0.8921, 0.], [0.4541, -0.0049, 0.915]);
static RUG_RUNNER_02A: Model = m("mint_rug_runner_02a", [-1.167, -2.1982, 0.], [1.1616, 2.1807, 0.0361]);
static VEG_POT_TOPIARY_LONG_SML_01: Model = m("veg_pot_topiary_long_sml_01", [-0.3164, -0.3398, 0.], [0.3101, 0.3184, 2.2876]);
static RUG_08A: Model = m("mint_rug_08a", [-3.3447, -2.0068, 0.], [3.3623, 2.0073, 0.0049]);
static CHAIR_ARM_04B: Model = m("prop_am_chair_arm_04b", [-1.1807, -0.4478, 0.], [1.165, 0.46, 0.7646]);
static VEG_POT_LAUREL_LRG_04: Model = m("veg_pot_laurel_lrg_04", [-0.5078, -0.4365, 0.], [0.5024, 0.5435, 1.8525]);
static SOFA_41A_2S: Model = m("prop_am_sofa_41a_2s", [-1.2681, -0.5308, 0.], [1.2681, 0.4365, 0.9927]);
pub(super) static SIDEBOARD_WOOD_02A: Model = m("mint_sideboard_wood_02a", [-1.5034, -0.5571, 0.], [1.5024, 0.0146, 0.8999]);
static SIDEBOARD_WOOD_03A: Model = m("mint_sideboard_wood_03a", [-1.4058, -0.3374, 0.], [1.3999, 0.3008, 0.9072]);
static PREFAB_AM_WALL_PILLAR_01: Model = m("prefab_am_wall_pillar_01", [-0.2417, -0.2417, 0.], [0.2417, 0.2417, 3.0635]);
static CLUB_NINE1NINE_STATUE_01A: Model = m("prop_am_club_nine1nine_statue_01a", [-0.55, -0.55, 0.], [0.55, 0.55, 2.4314]);
static RUG_08C: Model = m("mint_rug_08c", [-1.8355, -1.0127, 0.], [1.834, 1.0112, 0.0312]);
static RUG_07A: Model = m("mint_rug_07a", [-1.3428, -1.9311, -0.0044], [1.3418, 1.9287, 0.0044]);
static BAR_SHELVING: Model = m("mint_bar_shelving_01a", [-1.501, -0.6758, -0.0005], [1.5088, 0.002, 2.7251]);
static SIDEBOARD_01A: Model = m("mint_sideboard_01a", [-1.0791, -0.3423, -0.0068], [1.0762, 0.3218, 0.7998]);
static DISPLAY_CABINET: Model = m("mint_cabinet_display_01a", [-0.7573, -0.6128, 0.], [0.7573, 0.0371, 2.7881]);
static YACHT_DINING_TABLE_DARK: Model = m("mint_yacht_dining_table_01b", [-1.7998, -0.6021, 0.], [1.7998, 0.6021, 0.7661]);
static SINK_UNIT_08A: Model = m("mint_sink_unit_08a", [-1.248, -0.651, 0.453], [1.248, 0.001, 1.129]);

static LIVING: [[Set; 2]; 4] = [
    // warm_modern
    [
        Set { least: [5., 5.], parts: &[
            p(&STARTER_SOFA, [0, 1], [0., -0.755], 0.),
            p(&TERMINAL_COFFEE_TABLE, [0, 1], [-0.001, -2.372], 0.).round().drop(9),
            p(&LOUNGE_RUG, [0, 1], [-0.004, -2.231], 90.).rug(1.).drop(7),
            p(&COURTSIDE_ARMCHAIR, [0, 1], [-2.069, -2.372], 90.).drop(8),
            p(&COURTSIDE_ARMCHAIR, [0, 1], [2.069, -2.373], -90.).drop(8),
            p(&GATE_RES_18A, [0, 1], [0., -0.125], 0.).hung(Panel, Feature, 0.933, 0.27).over().drop(5).twin(6),
            p(&GATE_RES_18A, [0, 1], [0., -0.128], 0.).hung(Panel, Feature, 0.933, 1.8).drop(5).inside(5).twin(5),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, 1], [0., -2.37], 0.).ceiling().drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 12000.).of(7),
        ] },
        Set { least: [6., 6.], parts: &[
            p(&STARTER_SOFA, [0, 1], [0., -0.755], 0.),
            p(&TERMINAL_COFFEE_TABLE, [0, 1], [-0.001, -2.372], 0.).round().drop(9),
            p(&LOUNGE_RUG, [0, 1], [-0.005, -2.606], 90.).rug(1.3).drop(7),
            p(&COURTSIDE_ARMCHAIR, [0, 1], [-2.069, -2.372], 90.).drop(8),
            p(&COURTSIDE_ARMCHAIR, [0, 1], [2.069, -2.373], -90.).drop(8),
            p(&GATE_RES_18A, [0, 1], [0., -0.122], 0.).hung(Panel, Feature, 1.0095, 0.004).over().drop(5).twin(6),
            p(&GATE_RES_18A, [0, 1], [0., -0.125], 0.).hung(Panel, Feature, 1.0095, 1.66).drop(5).inside(5).twin(5),
            p(&LE_TUBE_LED_26MM, [0, 1], [0., -0.202], 0.).hung(Slab, Feature, 4.3, 3.43).drop(3).inside(6),
            p(&BEDSIDE_STAND, [0, 1], [-2.153, -0.648], 0.).round().drop(4).with(0),
            p(&BOX_SHADE_LAMP, [0, 1], [-2.153, -0.647], 0.).up(0.5747).drop(4).with(8),
            p(&BEDSIDE_STAND, [0, 1], [2.152, -0.648], 0.).round().drop(4).with(0),
            p(&BOX_SHADE_LAMP, [0, 1], [2.152, -0.647], 0.).up(0.5747).drop(4).with(10),
            p(&ZZ_PLANT, [-1, -1], [0.788, 1.743], 90.).drop(3),
            p(&PARLOR_PIANO, [1, -1], [-1.857, 2.889], 180.).drop(1).twin(14).least([8., 9.]),
            p(&PIANO_BENCH, [1, -1], [-1.857, 4.262], 0.).drop(1).with(13).twin(13).least([8., 9.]),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, 1], [0., -2.37], 0.).ceiling().drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 12000.).of(15),
            l([0, 0], [0., -0.4], 1.305, [255, 213, 164], 2.4, 1500.).of(9),
            l([0, 0], [0., -0.4], 1.305, [255, 213, 164], 2.4, 1500.).of(11),
            l([0, 0], [0., 0.], 2.05, [255, 213, 164], 10., 8000.).of(16).second(),
        ] },
    ],
    // light_marble
    [
        Set { least: [5., 5.], parts: &[
            p(&CINEMA_SOFA, [0, 1], [0.001, -0.765], 0.),
            p(&BAY_COFFEE_TABLE, [0, 1], [-0.001, -2.305], 0.).round().drop(9),
            p(&ARTISAN_RUG, [0, 1], [0., -2.093], 90.).rug(0.8).drop(7),
            p(&PLAZA_SEAT, [0, 1], [-1.834, -2.305], 90.).drop(8),
            p(&PLAZA_SEAT, [0, 1], [1.834, -2.305], -90.).drop(8),
            p(&BK04_STONEPANEL_08A_1_186X3M, [0, 1], [0., -0.17], 0.).hung(Slab, Feature, 1.477, 0.).drop(5).twin(6),
            p(&BK04_STONEPANEL_08A_1_186X3M, [0, 1], [0., -0.17], 0.).hung(Slab, Feature, 1.477, 1.75).drop(5).twin(5),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, 1], [0., -2.37], 0.).ceiling().sized(0.62).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 12000.).of(7),
        ] },
        Set { least: [6., 6.], parts: &[
            p(&YACHT_SOFA, [0, 1], [0., -1.081], 180.),
            p(&BAY_COFFEE_TABLE, [0, 1], [-0.001, -2.972], 0.).round().drop(9),
            p(&ARTISAN_RUG, [0, 1], [0., -3.06], 90.).rug(1.).drop(7),
            p(&PLAZA_SEAT, [0, 1], [-1.834, -2.972], 90.).drop(8),
            p(&PLAZA_SEAT, [0, 1], [1.834, -2.972], -90.).drop(8),
            p(&BK04_STONEPANEL_08A_1_186X3M, [0, 1], [0., -0.17], 0.).hung(Slab, Feature, 1.477, 0.).drop(5).twin(6),
            p(&BK04_STONEPANEL_08A_1_186X3M, [0, 1], [0., -0.17], 0.).hung(Slab, Feature, 1.477, 1.75).drop(5).twin(5),
            p(&LE_TUBE_LED_26MM, [0, 1], [0., -0.202], 0.).hung(Slab, Feature, 4.3, 3.43).drop(3).inside(6),
            p(&BEDSIDE_STAND, [0, 1], [-2.265, -0.648], 0.).round().drop(4).with(0),
            p(&TABLE_LAMP, [0, 1], [-2.264, -0.646], 0.).sized(0.8).up(0.5747).round().drop(4).with(8),
            p(&BEDSIDE_STAND, [0, 1], [2.264, -0.648], 0.).round().drop(4).with(0),
            p(&TABLE_LAMP, [0, 1], [2.264, -0.646], 0.).sized(0.8).up(0.5747).round().drop(4).with(10),
            p(&PHILODENDRON, [-1, -1], [0.703, 1.725], 90.).drop(3),
            p(&PARLOR_PIANO, [1, -1], [-1.857, 2.889], 180.).drop(1).twin(14).least([8., 9.]),
            p(&PIANO_BENCH, [1, -1], [-1.857, 4.262], 0.).drop(1).with(13).twin(13).least([8., 9.]),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, 1], [0., -2.37], 0.).ceiling().sized(0.62).drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 12000.).of(15),
            l([0, 0], [0., -0.4], 0.97, [255, 232, 205], 2.4, 1500.).of(9),
            l([0, 0], [0., -0.4], 0.97, [255, 232, 205], 2.4, 1500.).of(11),
            l([0, 0], [0., 0.], 2.05, [255, 232, 205], 10., 8000.).of(16).second(),
        ] },
    ],
    // dark_club
    [
        Set { least: [5., 5.], parts: &[
            p(&MODERN_SOFA, [0, 1], [0., -0.852], 0.),
            p(&SQUARE_TABLE, [0, 1], [0., -2.396], 0.).drop(9),
            p(&RUG_04A, [0, 1], [0.002, -2.512], 90.).rug(0.8).drop(7),
            p(&HARBOR_ARMCHAIR, [0, 1], [-2.004, -2.397], 90.).drop(8),
            p(&HARBOR_ARMCHAIR, [0, 1], [2.004, -2.395], -90.).drop(8),
            p(&BK04_WOOD_01A, [0, 1], [0., -0.175], 0.).hung(Slab, Feature, 1.4, 0.).drop(5).twin(6),
            p(&BK04_WOOD_01A, [0, 1], [0., -0.175], 0.).hung(Slab, Feature, 1.4, 1.75).drop(5).twin(5),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, 1], [-0.002, -2.37], 0.).ceiling().sized(0.8).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 12000.).of(7),
        ] },
        Set { least: [6., 6.], parts: &[
            p(&MODERN_SOFA, [0, 1], [0., -0.852], 0.),
            p(&SQUARE_TABLE, [0, 1], [0., -2.396], 0.).drop(9),
            p(&RUG_04A, [0, 1], [0.002, -2.49], 90.).rug(0.83).drop(7),
            p(&HARBOR_ARMCHAIR, [0, 1], [-2.004, -2.397], 90.).drop(8),
            p(&HARBOR_ARMCHAIR, [0, 1], [2.004, -2.395], -90.).drop(8),
            p(&BK04_WOOD_01A, [0, 1], [0., -0.175], 0.).hung(Slab, Feature, 1.4, 0.).drop(5).twin(6),
            p(&BK04_WOOD_01A, [0, 1], [0., -0.175], 0.).hung(Slab, Feature, 1.4, 1.75).drop(5).twin(5),
            p(&MARBLE_SIDE_TABLE, [0, 1], [-1.971, -0.571], 0.).round().drop(4).with(0),
            p(&CYLINDER_LAMP, [0, 1], [-1.971, -0.571], 0.).up(0.6003).drop(4).with(7),
            p(&MARBLE_SIDE_TABLE, [0, 1], [1.971, -0.571], 0.).round().drop(4).with(0),
            p(&CYLINDER_LAMP, [0, 1], [1.971, -0.571], 0.).up(0.6003).drop(4).with(9),
            p(&SNAKE_PLANT, [-1, -1], [0.595, 1.656], 90.).drop(3),
            p(&PARLOR_PIANO, [1, -1], [-1.857, 2.889], 180.).drop(1).twin(13).least([8., 9.]),
            p(&PIANO_BENCH, [1, -1], [-1.857, 4.262], 0.).drop(1).with(12).twin(12).least([8., 9.]),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, 1], [-0.002, -2.37], 0.).ceiling().sized(0.8).drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 12000.).of(14),
            l([0, 0], [0., -0.4], 1.144, [255, 207, 154], 2.4, 1500.).of(8),
            l([0, 0], [0., -0.4], 1.144, [255, 207, 154], 2.4, 1500.).of(10),
            l([0, 0], [0., 0.], 2.05, [255, 207, 154], 10., 8000.).of(15).second(),
        ] },
    ],
    // classic
    [
        Set { least: [5., 5.], parts: &[
            p(&FOUR_SEAT_SOFA, [0, 1], [-0.002, -0.93], 0.),
            p(&LOFT_COFFEE_TABLE, [0, 1], [-0.002, -2.197], 0.).sized(1.1).drop(9),
            p(&RUG_16A, [0, 1], [-0.003, -2.498], 90.).rug(0.98).drop(7),
            p(&TUFTED_LISTENING_CHAIR, [0, 1], [-1.634, -2.195], 90.).drop(8),
            p(&TUFTED_LISTENING_CHAIR, [0, 1], [1.634, -2.205], -90.).drop(8),
            p(&BK04_STONEPANEL_02A_1_3X3_2M, [0, 1], [0., -0.173], 0.).hung(Slab, Feature, 1.4, 0.).drop(5).twin(6),
            p(&BK04_STONEPANEL_02A_1_3X3_2M, [0, 1], [0., -0.173], 0.).hung(Slab, Feature, 1.4, 1.75).drop(5).twin(5),
            p(&LIGHT_CHANDELIER_01A, [0, 1], [-0.001, -2.369], 0.).ceiling().sized(0.9).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 12000.).of(7),
        ] },
        Set { least: [6., 6.], parts: &[
            p(&FOUR_SEAT_SOFA, [0, 1], [-0.002, -0.93], 0.),
            p(&LOFT_COFFEE_TABLE, [0, 1], [-0.002, -2.197], 0.).sized(1.1).drop(9),
            p(&RUG_16A, [0, 1], [-0.003, -2.588], 90.).rug(0.98).drop(7),
            p(&TUFTED_LISTENING_CHAIR, [0, 1], [-1.634, -2.195], 90.).drop(8),
            p(&TUFTED_LISTENING_CHAIR, [0, 1], [1.634, -2.205], -90.).drop(8),
            p(&BK04_STONEPANEL_02A_1_3X3_2M, [0, 1], [0., -0.173], 0.).hung(Slab, Feature, 1.4, 0.).drop(5).twin(6),
            p(&BK04_STONEPANEL_02A_1_3X3_2M, [0, 1], [0., -0.173], 0.).hung(Slab, Feature, 1.4, 1.75).drop(5).twin(5),
            p(&ROUND_SIDE_TABLE, [0, 1], [-2.141, -0.726], 0.).round().drop(4).with(0),
            p(&URN_LAMP, [0, 1], [-2.141, -0.725], 0.).up(0.55).round().drop(4).with(7),
            p(&ROUND_SIDE_TABLE, [0, 1], [2.141, -0.726], 0.).round().drop(4).with(0),
            p(&URN_LAMP, [0, 1], [2.141, -0.725], 0.).up(0.55).round().drop(4).with(9),
            p(&VEG_POT_TOPIARY_LONG_SML_01, [-1, -1], [0.556, 1.979], 0.).drop(3),
            p(&PARLOR_PIANO, [1, -1], [-1.857, 2.889], 180.).drop(1).twin(13).least([8., 9.]),
            p(&PIANO_BENCH, [1, -1], [-1.857, 4.262], 0.).drop(1).with(12).twin(12).least([8., 9.]),
            p(&LIGHT_CHANDELIER_01A, [0, 1], [-0.001, -2.369], 0.).ceiling().sized(0.9).drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 12000.).of(14),
            l([0, 0], [0., -0.4], 1.294, [255, 222, 189], 2.4, 1500.).of(8),
            l([0, 0], [0., -0.4], 1.294, [255, 222, 189], 2.4, 1500.).of(10),
            l([0, 0], [0., 0.], 2.05, [255, 222, 189], 10., 8000.).of(15).second(),
        ] },
    ],
];

/// The full warm dining set.
const LONG_TABLE: [Part; 16] = [
    p(&LOUNGE_SIDEBOARD, [0, 1], [0., -0.497], 0.).drop(6),
    p(&YACHT_DINING_TABLE, [0, 1], [0., -2.65], 0.),
    p(&BAY_ARMCHAIR, [0, 1], [-1.049, -1.684], 0.).with(1).twin(3),
    p(&BAY_ARMCHAIR, [0, 1], [-1.051, -3.616], 180.).with(1).twin(2),
    p(&BAY_ARMCHAIR, [0, 1], [0.001, -1.684], 0.).drop(8).with(1).twin(5),
    p(&BAY_ARMCHAIR, [0, 1], [-0.001, -3.616], 180.).drop(8).with(1).twin(4),
    p(&BAY_ARMCHAIR, [0, 1], [1.051, -1.684], 0.).with(1).twin(7),
    p(&BAY_ARMCHAIR, [0, 1], [1.049, -3.616], 180.).with(1).twin(6),
    p(&WALL_ART_L_01A, [0, 1], [0., -0.217], 0.).hung(Panel, Feature, 0.78, 1.036).drop(6).inside(13).gallery(),
    p(&BONSAI_TREE, [0, 1], [-0.035, -2.627], 0.).up(0.7513).drop(3).with(1),
    p(&ZZ_PLANT, [-1, 1], [0.788, -0.726], 90.).drop(1).least([6., 6.]),
    p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, 1], [0., -2.65], 0.).ceiling().drop(LAMP),
    p(&GATE_RES_18A, [0, 1], [0., -0.122], 0.).hung(Panel, Feature, 1.0095, 0.004).over().drop(6).twin(13),
    p(&GATE_RES_18A, [0, 1], [0., -0.125], 0.).hung(Panel, Feature, 1.0095, 1.66).drop(6).inside(12).twin(12),
    p(&LE_TUBE_LED_26MM, [0, 1], [0., -0.202], 0.).hung(Slab, Feature, 4.3, 3.43).drop(3).inside(13),
    p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
];

/// The same with the dark table, which is 15 mm higher and otherwise as large.
static DARK_TABLE: Set = Set {
    parts: &{
        let mut parts = LONG_TABLE;
        parts[TABLE].model = &YACHT_DINING_TABLE_DARK;
        parts[BONSAI].z = 0.7663;
        parts
    },
    ..DINING[Style::WarmModern as usize][1]
};
const TABLE: usize = 1;
const BONSAI: usize = 9;

static DINING: [[Set; 2]; 4] = [
    // warm_modern
    [
        Set { least: [5., 5.], parts: &[
            p(&TWO_SEAT_DINING_TABLE, [0, 0], [0.001, 0.528], 0.).round(),
            p(&BAY_ARMCHAIR, [0, 0], [0., 1.551], 0.).drop(7).with(0).twin(3),
            p(&BAY_ARMCHAIR, [0, 0], [-1.021, 0.53], 90.).drop(7).with(0).twin(4),
            p(&BAY_ARMCHAIR, [0, 0], [0., -0.491], 180.).drop(7).with(0).twin(1),
            p(&BAY_ARMCHAIR, [0, 0], [1.021, 0.53], -90.).drop(7).with(0).twin(2),
            p(&WALL_ART_L_01A, [0, 1], [0., -0.217], 0.).hung(Panel, Feature, 0.78, 1.036).drop(6).inside(8).gallery(),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, 0], [0., 0.53], 0.).ceiling().drop(LAMP),
            p(&GATE_RES_18A, [0, 1], [0., -0.125], 0.).hung(Panel, Feature, 0.933, 0.27).over().drop(6).twin(8),
            p(&GATE_RES_18A, [0, 1], [0., -0.128], 0.).hung(Panel, Feature, 0.933, 1.8).drop(6).inside(7).twin(7),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 12000.).of(6),
        ] },
        Set { least: [6., 6.], parts: &LONG_TABLE, lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 12000.).of(11),
            l([0, 0], [0., 0.], 2.05, [255, 213, 164], 10., 9000.).of(15).second(),
        ] },
    ],
    // light_marble
    [
        Set { least: [5., 5.], parts: &[
            p(&CARVED_TABLE, [0, 0], [-0.002, 0.53], 0.).round(),
            p(&LAGOON_ARMCHAIR, [0, 0], [0., 1.576], 0.).drop(7).with(0).twin(3),
            p(&LAGOON_ARMCHAIR, [0, 0], [-1.046, 0.53], 90.).drop(7).with(0).twin(4),
            p(&LAGOON_ARMCHAIR, [0, 0], [0., -0.516], 180.).drop(7).with(0).twin(1),
            p(&LAGOON_ARMCHAIR, [0, 0], [1.046, 0.53], -90.).drop(7).with(0).twin(2),
            p(&WALL_ART_L_01B, [0, 1], [0., -0.207], 0.).hung(Panel, Feature, 0.78, 1.036).drop(6).inside(8).gallery(),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, 0], [0., 0.53], 0.).ceiling().sized(0.62).drop(LAMP),
            p(&BK04_STONEPANEL_08A_1_186X3M, [0, 1], [0., -0.17], 0.).hung(Slab, Feature, 1.477, 0.).drop(6).twin(8),
            p(&BK04_STONEPANEL_08A_1_186X3M, [0, 1], [0., -0.17], 0.).hung(Slab, Feature, 1.477, 1.75).drop(6).twin(7),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 12000.).of(6),
        ] },
        Set { least: [6., 6.], parts: &[
            p(&MARBLE_TABLE, [0, 0], [0., 0.32], 0.).round(),
            p(&LAGOON_ARMCHAIR, [0, 0], [0., 1.721], 0.).with(0).twin(5),
            p(&LAGOON_ARMCHAIR, [0, 0], [-0.991, 1.311], 45.).drop(7).with(0).twin(4),
            p(&LAGOON_ARMCHAIR, [0, 0], [-1.401, 0.32], 90.).with(0).twin(7),
            p(&LAGOON_ARMCHAIR, [0, 0], [-0.991, -0.671], 135.).drop(7).with(0).twin(2),
            p(&LAGOON_ARMCHAIR, [0, 0], [0., -1.081], 180.).with(0).twin(1),
            p(&LAGOON_ARMCHAIR, [0, 0], [0.991, -0.671], -135.).drop(7).with(0).twin(8),
            p(&LAGOON_ARMCHAIR, [0, 0], [1.401, 0.32], -90.).with(0).twin(3),
            p(&LAGOON_ARMCHAIR, [0, 0], [0.991, 1.311], -45.).drop(7).with(0).twin(6),
            p(&SIDEBOARD_01A, [0, 1], [0.001, -0.561], 0.).drop(4).least([6., 7.]),
            p(&CANDLE_SET, [0, 0], [-0.082, 0.359], 0.).up(0.7517).round().drop(3).with(0),
            p(&WALL_ART_L_01B, [0, 1], [0., -0.207], 0.).hung(Panel, Feature, 0.78, 1.036).drop(6).inside(14).gallery(),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, 0], [0., 0.32], 0.).ceiling().sized(0.62).drop(LAMP),
            p(&BK04_STONEPANEL_08A_1_186X3M, [0, 1], [0., -0.17], 0.).hung(Slab, Feature, 1.477, 0.).drop(6).twin(14),
            p(&BK04_STONEPANEL_08A_1_186X3M, [0, 1], [0., -0.17], 0.).hung(Slab, Feature, 1.477, 1.75).drop(6).twin(13),
            p(&LE_TUBE_LED_26MM, [0, 1], [0., -0.202], 0.).hung(Slab, Feature, 4.3, 3.43).drop(3).inside(14),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 12000.).of(12),
            l([0, 0], [0., 0.], 2.05, [255, 232, 205], 10., 9000.).of(16).second(),
        ] },
    ],
    // dark_club
    [
        Set { least: [5., 5.], parts: &[
            p(&TWO_SEAT_DINING_TABLE, [0, 0], [0.001, 0.528], 0.).round(),
            p(&LAGOON_ARMCHAIR, [0, 0], [0., 1.576], 0.).drop(7).with(0).twin(3),
            p(&LAGOON_ARMCHAIR, [0, 0], [-1.046, 0.53], 90.).drop(7).with(0).twin(4),
            p(&LAGOON_ARMCHAIR, [0, 0], [0., -0.516], 180.).drop(7).with(0).twin(1),
            p(&LAGOON_ARMCHAIR, [0, 0], [1.046, 0.53], -90.).drop(7).with(0).twin(2),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, 0], [-0.001, 0.529], 0.).ceiling().sized(0.8).drop(LAMP),
            p(&ART_CANVAS_04A, [0, 1], [0., -0.207], 0.).hung(Panel, Feature, 0.95, 1.225).drop(6).inside(8),
            p(&BK04_WOOD_01A, [0, 1], [0., -0.175], 0.).hung(Slab, Feature, 1.4, 0.).drop(6).twin(8),
            p(&BK04_WOOD_01A, [0, 1], [0., -0.175], 0.).hung(Slab, Feature, 1.4, 1.75).drop(6).twin(7),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 12000.).of(5),
        ] },
        Set { least: [6., 6.], parts: &[
            p(&HOTEL_CABINET, [0, 1], [0., -0.591], 0.).drop(6),
            p(&BOARDROOM_TABLE, [0, 1], [0., -2.824], 0.),
            p(&LAGOON_ARMCHAIR, [0, 1], [-1.05, -1.758], 0.).with(1).twin(3),
            p(&LAGOON_ARMCHAIR, [0, 1], [-1.05, -3.887], 180.).with(1).twin(2),
            p(&LAGOON_ARMCHAIR, [0, 1], [0., -1.758], 0.).drop(8).with(1).twin(5),
            p(&LAGOON_ARMCHAIR, [0, 1], [0., -3.887], 180.).drop(8).with(1).twin(4),
            p(&LAGOON_ARMCHAIR, [0, 1], [1.05, -1.758], 0.).with(1).twin(7),
            p(&LAGOON_ARMCHAIR, [0, 1], [1.05, -3.887], 180.).with(1).twin(6),
            p(&CANDLE_SET, [0, 1], [-0.082, -2.784], 0.).up(0.7512).round().drop(3).with(1),
            p(&SNAKE_PLANT, [-1, 1], [0.595, -0.531], 90.).drop(1).least([6., 6.]),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, 1], [-0.002, -2.824], 0.).ceiling().sized(0.8).drop(LAMP),
            p(&ART_CANVAS_04A, [0, 1], [0., -0.207], 0.).hung(Panel, Feature, 0.95, 1.225).drop(6).inside(13),
            p(&BK04_WOOD_01A, [0, 1], [0., -0.175], 0.).hung(Slab, Feature, 1.4, 0.).drop(6).twin(13),
            p(&BK04_WOOD_01A, [0, 1], [0., -0.175], 0.).hung(Slab, Feature, 1.4, 1.75).drop(6).twin(12),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 12000.).of(10),
            l([0, 0], [0., 0.], 2.05, [255, 207, 154], 10., 9000.).of(14).second(),
        ] },
    ],
    // classic
    [
        Set { least: [5., 5.], parts: &[
            p(&CARVED_TABLE, [0, 0], [-0.002, 0.53], 0.).round(),
            p(&CARVED_CHAIR, [0, 0], [0., 1.581], 0.).drop(7).with(0).twin(3),
            p(&CARVED_CHAIR, [0, 0], [-1.051, 0.53], 90.).drop(7).with(0).twin(4),
            p(&CARVED_CHAIR, [0, 0], [0., -0.521], 180.).drop(7).with(0).twin(1),
            p(&CARVED_CHAIR, [0, 0], [1.051, 0.53], -90.).drop(7).with(0).twin(2),
            p(&WALL_ART_L_01A, [0, 1], [0., -0.213], 0.).hung(Panel, Feature, 0.78, 1.036).drop(6).inside(8).gallery(),
            p(&LIGHT_CHANDELIER_01A, [0, 0], [-0.001, 0.532], 0.).ceiling().sized(0.9).drop(LAMP),
            p(&BK04_STONEPANEL_02A_1_3X3_2M, [0, 1], [0., -0.173], 0.).hung(Slab, Feature, 1.4, 0.).drop(6).twin(8),
            p(&BK04_STONEPANEL_02A_1_3X3_2M, [0, 1], [0., -0.173], 0.).hung(Slab, Feature, 1.4, 1.75).drop(6).twin(7),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 12000.).of(6),
        ] },
        Set { least: [6., 6.], parts: &[
            p(&GILDED_CONSOLE, [0, 1], [0., -0.663], 0.).drop(6),
            p(&BOARDROOM_TABLE, [0, 1], [0., -3.127], 0.),
            p(&CARVED_CHAIR, [0, 1], [-1.052, -2.063], 0.).with(1).twin(3),
            p(&CARVED_CHAIR, [0, 1], [-1.048, -4.189], 180.).with(1).twin(2),
            p(&CARVED_CHAIR, [0, 1], [-0.002, -2.063], 0.).drop(8).with(1).twin(5),
            p(&CARVED_CHAIR, [0, 1], [0.002, -4.189], 180.).drop(8).with(1).twin(4),
            p(&CARVED_CHAIR, [0, 1], [1.048, -2.063], 0.).with(1).twin(7),
            p(&CARVED_CHAIR, [0, 1], [1.052, -4.189], 180.).with(1).twin(6),
            p(&WALL_ART_L_01A, [0, 1], [0., -0.213], 0.).hung(Panel, Feature, 0.78, 1.036).drop(6).inside(13).gallery(),
            p(&CANDELABRA, [0, 1], [0., -3.126], 0.).up(0.7512).drop(3).with(1),
            p(&ZZ_PLANT, [-1, 1], [0.788, -0.726], 90.).drop(1).least([6., 6.]),
            p(&LIGHT_CHANDELIER_01A, [0, 1], [-0.001, -3.125], 0.).ceiling().sized(0.9).drop(LAMP),
            p(&BK04_STONEPANEL_02A_1_3X3_2M, [0, 1], [0., -0.173], 0.).hung(Slab, Feature, 1.4, 0.).drop(6).twin(13),
            p(&BK04_STONEPANEL_02A_1_3X3_2M, [0, 1], [0., -0.173], 0.).hung(Slab, Feature, 1.4, 1.75).drop(6).twin(12),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 12000.).of(11),
            l([0, 0], [0., 0.], 2.05, [255, 222, 189], 10., 9000.).of(14).second(),
        ] },
    ],
];

static KITCHEN: [[Set; 2]; 4] = [
    // warm_modern
    [
        Set { least: [4., 5.], parts: &[
            p(&HOTEL_CABINET, [0, 1], [0.47, -0.551], 0.),
            p(&FRIDGE_NB15B_HOT1B_01A, [0, 1], [-1.022, -0.2], 0.).drop(8),
            p(&HOTEL_CABINET, [0, 1], [0.15, -2.251], 0.).drop(9),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [0.15, -2.251], 0.).ceiling().drop(LAMP).with(2),
            p(&CONVECTION_OVEN, [0, 1], [1.101, -0.521], 0.).up(0.9082).drop(5).with(0),
            p(&FRUIT_BOWL, [0, 1], [0.7, -2.251], 0.).up(0.9077).round().drop(4).with(2),
            p(&STUDIO_STOOL, [0, 1], [-0.297, -2.89], 180.).drop(4).with(2),
            p(&STUDIO_STOOL, [0, 1], [0.603, -2.89], 180.).drop(4).with(2),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 12000.).of(3),
        ] },
        Set { least: [4.5, 5.], parts: &[
            p(&KITCHEN_01A, [0, 1], [0.471, -0.2], 0.),
            p(&FRIDGE_NB15B_HOT1B_01A, [0, 1], [-1.523, -0.2], 0.).drop(8),
            p(&SIDEBOARD_WOOD_02A, [0, 1], [0.001, -2.015], 0.).drop(9),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [0., -2.286], 0.).ceiling().drop(LAMP).with(2),
            p(&FRUIT_BOWL, [0, 1], [0.9, -2.286], 0.).up(0.8999).round().drop(4).with(2),
            p(&STUDIO_STOOL, [0, 1], [-0.897, -2.86], 180.).drop(6).with(2),
            p(&STUDIO_STOOL, [0, 1], [0.003, -2.86], 180.).drop(6).with(2),
            p(&STUDIO_STOOL, [0, 1], [0.903, -2.86], 180.).drop(6).with(2),
            p(&COOKER_02A, [0, 1], [2.32, -0.192], 0.).drop(5).least([6.2, 5.]),
            p(&COOKER_HOB_01A, [0, 1], [0.77, -0.54], 0.).up(0.836).drop(7).inside(0),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
            p(&GATE_RES_18A, [0, 1], [0.471, -0.66], 0.).hung(Panel, Feature, 0.6, 1.345).drop(6).inside(0),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 12000.).of(3),
            l([0, 0], [0., 0.], 2.05, [255, 213, 164], 10., 9000.).of(10).second(),
        ] },
    ],
    // light_marble
    [
        Set { least: [4., 5.], parts: &[
            p(&HOTEL_CABINET, [0, 1], [0.47, -0.551], 0.),
            p(&FRIDGE_NB15B_HOT1B_01A, [0, 1], [-1.022, -0.2], 0.).drop(8),
            p(&HOTEL_CABINET, [0, 1], [0.15, -2.251], 0.).drop(9),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [0.15, -2.251], 0.).ceiling().drop(LAMP).with(2),
            p(&CONVECTION_OVEN, [0, 1], [1.101, -0.521], 0.).up(0.9082).drop(5).with(0),
            p(&FRUIT_BOWL, [0, 1], [0.7, -2.251], 0.).up(0.9077).round().drop(4).with(2),
            p(&STUDIO_STOOL, [0, 1], [-0.297, -2.89], 180.).drop(4).with(2),
            p(&STUDIO_STOOL, [0, 1], [0.603, -2.89], 180.).drop(4).with(2),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 12000.).of(3),
        ] },
        Set { least: [4.5, 5.], parts: &[
            p(&KITCHEN_01A, [0, 1], [0.471, -0.2], 0.),
            p(&FRIDGE_NB15B_HOT1B_01A, [0, 1], [-1.519, -0.2], 0.).drop(8),
            p(&SIDEBOARD_WOOD_02A, [0, 1], [0.001, -2.015], 0.).drop(9),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [0., -2.286], 0.).ceiling().drop(LAMP).with(2),
            p(&FRUIT_BOWL, [0, 1], [0.9, -2.286], 0.).up(0.8999).round().drop(4).with(2),
            p(&STUDIO_STOOL, [0, 1], [-0.897, -2.86], 180.).drop(6).with(2),
            p(&STUDIO_STOOL, [0, 1], [0.003, -2.86], 180.).drop(6).with(2),
            p(&STUDIO_STOOL, [0, 1], [0.903, -2.86], 180.).drop(6).with(2),
            p(&COOKER_02A, [0, 1], [2.32, -0.192], 0.).drop(5).least([6.2, 5.]),
            p(&COOKER_HOB_01A, [0, 1], [0.77, -0.54], 0.).up(0.836).drop(7).inside(0),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
            p(&GATE_RES_18A, [0, 1], [0.471, -0.66], 0.).hung(Panel, Feature, 0.6, 1.345).drop(6).inside(0),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 12000.).of(3),
            l([0, 0], [0., 0.], 2.05, [255, 232, 205], 10., 9000.).of(10).second(),
        ] },
    ],
    // dark_club
    [
        Set { least: [4., 5.], parts: &[
            p(&HOTEL_CABINET, [0, 1], [0.47, -0.551], 0.),
            p(&FRIDGE_NB15B_HOT1B_01A, [0, 1], [-1.022, -0.2], 0.).drop(8),
            p(&HOTEL_CABINET, [0, 1], [0.15, -2.251], 0.).drop(9),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [0.15, -2.251], 0.).ceiling().drop(LAMP).with(2),
            p(&CONVECTION_OVEN, [0, 1], [1.101, -0.521], 0.).up(0.9082).drop(5).with(0),
            p(&FRUIT_BOWL, [0, 1], [0.7, -2.251], 0.).up(0.9077).round().drop(4).with(2),
            p(&STUDIO_STOOL, [0, 1], [-0.297, -2.89], 180.).drop(4).with(2),
            p(&STUDIO_STOOL, [0, 1], [0.603, -2.89], 180.).drop(4).with(2),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 12000.).of(3),
        ] },
        Set { least: [4.5, 5.], parts: &[
            p(&KITCHEN_01A, [0, 1], [0.471, -0.2], 0.),
            p(&FRIDGE_NB15B_HOT1B_01A, [0, 1], [-1.523, -0.2], 0.).drop(8),
            p(&SIDEBOARD_WOOD_02A, [0, 1], [0.001, -2.015], 0.).drop(9),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [0., -2.286], 0.).ceiling().drop(LAMP).with(2),
            p(&FRUIT_BOWL, [0, 1], [0.9, -2.286], 0.).up(0.8999).round().drop(4).with(2),
            p(&STUDIO_STOOL, [0, 1], [-0.897, -2.86], 180.).drop(6).with(2),
            p(&STUDIO_STOOL, [0, 1], [0.003, -2.86], 180.).drop(6).with(2),
            p(&STUDIO_STOOL, [0, 1], [0.903, -2.86], 180.).drop(6).with(2),
            p(&COOKER_02A, [0, 1], [2.32, -0.192], 0.).drop(5).least([6.2, 5.]),
            p(&COOKER_HOB_01A, [0, 1], [0.77, -0.54], 0.).up(0.836).drop(7).inside(0),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
            p(&GATE_RES_18A, [0, 1], [0.471, -0.66], 0.).hung(Panel, Feature, 0.6, 1.345).drop(6).inside(0),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 12000.).of(3),
            l([0, 0], [0., 0.], 2.05, [255, 207, 154], 10., 9000.).of(10).second(),
        ] },
    ],
    // classic
    [
        Set { least: [4., 5.], parts: &[
            p(&HOTEL_CABINET, [0, 1], [0.47, -0.551], 0.),
            p(&FRIDGE_NB15B_HOT1B_01A, [0, 1], [-1.022, -0.2], 0.).drop(8),
            p(&HOTEL_CABINET, [0, 1], [0.15, -2.251], 0.).drop(9),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [0.15, -2.251], 0.).ceiling().drop(LAMP).with(2),
            p(&CONVECTION_OVEN, [0, 1], [1.101, -0.521], 0.).up(0.9082).drop(5).with(0),
            p(&FRUIT_BOWL, [0, 1], [0.7, -2.251], 0.).up(0.9077).round().drop(4).with(2),
            p(&STUDIO_STOOL, [0, 1], [-0.297, -2.89], 180.).drop(4).with(2),
            p(&STUDIO_STOOL, [0, 1], [0.603, -2.89], 180.).drop(4).with(2),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 12000.).of(3),
        ] },
        Set { least: [4.5, 5.], parts: &[
            p(&KITCHEN_01A, [0, 1], [0.471, -0.2], 0.),
            p(&FRIDGE_NB15B_HOT1B_01A, [0, 1], [-1.519, -0.2], 0.).drop(8),
            p(&SIDEBOARD_WOOD_02A, [0, 1], [0.001, -2.015], 0.).drop(9),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [0., -2.286], 0.).ceiling().drop(LAMP).with(2),
            p(&FRUIT_BOWL, [0, 1], [0.9, -2.286], 0.).up(0.8999).round().drop(4).with(2),
            p(&STUDIO_STOOL, [0, 1], [-0.897, -2.86], 180.).drop(6).with(2),
            p(&STUDIO_STOOL, [0, 1], [0.003, -2.86], 180.).drop(6).with(2),
            p(&STUDIO_STOOL, [0, 1], [0.903, -2.86], 180.).drop(6).with(2),
            p(&COOKER_02A, [0, 1], [2.32, -0.192], 0.).drop(5).least([6.2, 5.]),
            p(&COOKER_HOB_01A, [0, 1], [0.77, -0.54], 0.).up(0.836).drop(7).inside(0),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
            p(&GATE_RES_18A, [0, 1], [0.471, -0.66], 0.).hung(Panel, Feature, 0.6, 1.345).drop(6).inside(0),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 12000.).of(3),
            l([0, 0], [0., 0.], 2.05, [255, 222, 189], 10., 9000.).of(10).second(),
        ] },
    ],
];

static BEDROOM: [[Set; 2]; 4] = [
    // warm_modern
    [
        Set { least: [5., 5.], parts: &[
            p(&GATE_RES_18A, [0, 1], [0., -0.125], 0.).hung(Panel, Feature, 0.933, 0.27).over().drop(6).twin(1),
            p(&GATE_RES_18A, [0, 1], [0., -0.128], 0.).hung(Panel, Feature, 0.933, 1.8).drop(6).inside(0).twin(0),
            p(&WEEKEND_QUEEN_BED, [0, 1], [0.003, -0.3], 0.),
            p(&BEDSIDE_STAND, [0, 1], [-1.329, -0.628], 0.).round().drop(9).with(2),
            p(&BOX_SHADE_LAMP, [0, 1], [-1.329, -0.627], 0.).up(0.5747).drop(6).with(3),
            p(&BEDSIDE_STAND, [0, 1], [1.328, -0.628], 0.).round().drop(9).with(2),
            p(&BOX_SHADE_LAMP, [0, 1], [1.328, -0.627], 0.).up(0.5747).drop(6).with(5),
            p(&LOUNGE_RUG, [0, 1], [-0.004, -2.297], 90.).rug(1.05).drop(6),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, 1], [0., -2.75], 0.).ceiling().drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 12000.).of(8),
            l([0, 0], [0., -0.4], 1.305, [255, 213, 164], 2.4, 1500.).of(4),
            l([0, 0], [0., -0.4], 1.305, [255, 213, 164], 2.4, 1500.).of(6),
        ] },
        Set { least: [5., 5.], parts: &[
            p(&BED_BK04_APT_1_01A, [0, 1], [0., -0.2], 0.),
            p(&GATE_RES_18A, [0, 1], [0., -0.125], 0.).hung(Panel, Feature, 0.933, 0.27).over().drop(6).twin(2),
            p(&GATE_RES_18A, [0, 1], [0., -0.128], 0.).hung(Panel, Feature, 0.933, 1.8).drop(6).inside(1).twin(1),
            p(&LE_TUBE_LED_26MM, [0, 1], [0., -0.202], 0.).hung(Slab, Feature, 4.3, 3.43).drop(3).inside(2),
            p(&RUG_FUR_02A, [0, 1], [-0.022, -2.136], 0.).rug(1.).drop(8),
            p(&PARLOR_BENCH, [0, 1], [0., -2.981], 0.).drop(7),
            p(&BOX_SHADE_LAMP, [0, 1], [-1., -0.47], 0.).up(0.57).drop(7).inside(0),
            p(&BOX_SHADE_LAMP, [0, 1], [1., -0.47], 0.).up(0.57).drop(7).inside(0),
            p(&DEN_ARMCHAIR, [1, -1], [-0.693, 1.781], -90.).drop(5),
            p(&MARBLE_SIDE_TABLE, [1, -1], [-0.531, 2.523], 0.).round().drop(3),
            p(&ZZ_PLANT, [-1, -1], [0.788, 1.743], 90.).drop(3),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, 1], [0., -3.], 0.).ceiling().drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 12000.).of(11),
            l([0, 0], [0., -0.4], 1.301, [255, 213, 164], 2.4, 1500.).of(6),
            l([0, 0], [0., -0.4], 1.301, [255, 213, 164], 2.4, 1500.).of(7),
            l([0, 0], [0., 0.], 2.05, [255, 213, 164], 10., 8000.).of(12).second(),
        ] },
    ],
    // light_marble
    [
        Set { least: [5., 5.], parts: &[
            p(&BK04_STONEPANEL_08A_1_186X3M, [0, 1], [0., -0.17], 0.).hung(Slab, Feature, 1.477, 0.).drop(6).twin(1),
            p(&BK04_STONEPANEL_08A_1_186X3M, [0, 1], [0., -0.17], 0.).hung(Slab, Feature, 1.477, 1.75).drop(6).twin(0),
            p(&HOTEL_DOUBLE_BED, [0, 1], [0.007, -0.3], 0.),
            p(&BEDSIDE_STAND, [0, 1], [-1.338, -0.628], 0.).round().drop(9).with(2),
            p(&TABLE_LAMP, [0, 1], [-1.337, -0.626], 0.).sized(0.7).up(0.5747).round().drop(6).with(3),
            p(&BEDSIDE_STAND, [0, 1], [1.337, -0.628], 0.).round().drop(9).with(2),
            p(&TABLE_LAMP, [0, 1], [1.337, -0.626], 0.).sized(0.7).up(0.5747).round().drop(6).with(5),
            p(&ARTISAN_RUG, [0, 1], [0., -2.184], 90.).rug(0.8).drop(6),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, 1], [0., -2.75], 0.).ceiling().sized(0.62).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 12000.).of(8),
            l([0, 0], [0., -0.4], 0.913, [255, 232, 205], 2.4, 1500.).of(4),
            l([0, 0], [0., -0.4], 0.913, [255, 232, 205], 2.4, 1500.).of(6),
        ] },
        Set { least: [5., 5.], parts: &[
            p(&BK04_STONEPANEL_08A_1_186X3M, [0, 1], [0., -0.17], 0.).hung(Slab, Feature, 1.477, 0.).drop(6).twin(1),
            p(&BK04_STONEPANEL_08A_1_186X3M, [0, 1], [0., -0.17], 0.).hung(Slab, Feature, 1.477, 1.75).drop(6).twin(0),
            p(&LE_TUBE_LED_26MM, [0, 1], [0., -0.202], 0.).hung(Slab, Feature, 4.3, 3.43).drop(3).inside(1),
            p(&HOTEL_DOUBLE_BED, [0, 1], [0.007, -0.3], 0.),
            p(&BEDSIDE_STAND, [0, 1], [-1.338, -0.628], 0.).round().drop(9).with(3),
            p(&TABLE_LAMP, [0, 1], [-1.337, -0.626], 0.).sized(0.7).up(0.5747).round().drop(6).with(4),
            p(&BEDSIDE_STAND, [0, 1], [1.337, -0.628], 0.).round().drop(9).with(3),
            p(&TABLE_LAMP, [0, 1], [1.337, -0.626], 0.).sized(0.7).up(0.5747).round().drop(6).with(6),
            p(&ARTISAN_RUG, [0, 1], [0., -2.184], 90.).rug(0.8).drop(6),
            p(&HALL_BENCH, [0, 1], [-0.001, -3.109], 0.).drop(5),
            p(&DRESSING_CHAIR, [1, -1], [-0.798, 1.79], -90.).drop(5),
            p(&MARBLE_SIDE_TABLE, [1, -1], [-0.531, 2.517], 0.).round().drop(3),
            p(&PHILODENDRON, [-1, -1], [0.703, 1.725], 90.).drop(3),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, 1], [0., -3.], 0.).ceiling().sized(0.62).drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 12000.).of(13),
            l([0, 0], [0., -0.4], 0.913, [255, 232, 205], 2.4, 1500.).of(5),
            l([0, 0], [0., -0.4], 0.913, [255, 232, 205], 2.4, 1500.).of(7),
            l([0, 0], [0., 0.], 2.05, [255, 232, 205], 10., 8000.).of(14).second(),
        ] },
    ],
    // dark_club
    [
        Set { least: [5., 5.], parts: &[
            p(&BK04_WOOD_01A, [0, 1], [0., -0.175], 0.).hung(Slab, Feature, 1.4, 0.).drop(6).twin(1),
            p(&BK04_WOOD_01A, [0, 1], [0., -0.175], 0.).hung(Slab, Feature, 1.4, 1.75).drop(6).twin(0),
            p(&QUEEN_BED, [0, 1], [0.024, -0.46], 0.),
            p(&MARBLE_SIDE_TABLE, [0, 1], [-1.376, -0.711], 0.).round().drop(9).with(2),
            p(&CYLINDER_LAMP, [0, 1], [-1.376, -0.711], 0.).up(0.6003).drop(6).with(3),
            p(&MARBLE_SIDE_TABLE, [0, 1], [1.376, -0.711], 0.).round().drop(9).with(2),
            p(&CYLINDER_LAMP, [0, 1], [1.376, -0.711], 0.).up(0.6003).drop(6).with(5),
            p(&RUG_04A, [0, 1], [0.001, -2.456], 90.).rug(0.72).drop(6),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, 1], [-0.002, -2.75], 0.).ceiling().sized(0.8).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 12000.).of(8),
            l([0, 0], [0., -0.4], 1.144, [255, 207, 154], 2.4, 1500.).of(4),
            l([0, 0], [0., -0.4], 1.144, [255, 207, 154], 2.4, 1500.).of(6),
        ] },
        Set { least: [5., 5.], parts: &[
            p(&BED_BK04_APT_1_01A, [0, 1], [0., -0.2], 0.),
            p(&BK04_WOOD_01A, [0, 1], [0., -0.175], 0.).hung(Slab, Feature, 1.4, 0.).drop(6).twin(2),
            p(&BK04_WOOD_01A, [0, 1], [0., -0.175], 0.).hung(Slab, Feature, 1.4, 1.75).drop(6).twin(1),
            p(&RUG_FUR_02A, [0, 1], [-0.022, -2.136], 0.).rug(1.).drop(8),
            p(&PARLOR_BENCH, [0, 1], [0., -2.981], 0.).drop(7),
            p(&CYLINDER_LAMP, [0, 1], [-1., -0.47], 0.).up(0.57).drop(7).inside(0),
            p(&CYLINDER_LAMP, [0, 1], [1., -0.47], 0.).up(0.57).drop(7).inside(0),
            p(&SUITE_ARMCHAIR, [1, -1], [-0.697, 1.784], -90.).drop(5),
            p(&MARBLE_SIDE_TABLE, [1, -1], [-0.531, 2.511], 0.).round().drop(3),
            p(&SNAKE_PLANT, [-1, -1], [0.595, 1.656], 90.).drop(3),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, 1], [-0.002, -3.], 0.).ceiling().sized(0.8).drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 12000.).of(10),
            l([0, 0], [0., -0.4], 1.11, [255, 207, 154], 2.4, 1500.).of(5),
            l([0, 0], [0., -0.4], 1.11, [255, 207, 154], 2.4, 1500.).of(6),
            l([0, 0], [0., 0.], 2.05, [255, 207, 154], 10., 8000.).of(11).second(),
        ] },
    ],
    // classic
    [
        Set { least: [5., 5.], parts: &[
            p(&BK04_STONEPANEL_02A_1_3X3_2M, [0, 1], [0., -0.173], 0.).hung(Slab, Feature, 1.4, 0.).drop(6).twin(1),
            p(&BK04_STONEPANEL_02A_1_3X3_2M, [0, 1], [0., -0.173], 0.).hung(Slab, Feature, 1.4, 1.75).drop(6).twin(0),
            p(&QUEEN_BED, [0, 1], [0.013, -0.3], 0.),
            p(&ROUND_SIDE_TABLE, [0, 1], [-1.504, -0.706], 0.).round().drop(9).with(2),
            p(&URN_LAMP, [0, 1], [-1.504, -0.705], 0.).up(0.55).round().drop(6).with(3),
            p(&ROUND_SIDE_TABLE, [0, 1], [1.504, -0.706], 0.).round().drop(9).with(2),
            p(&URN_LAMP, [0, 1], [1.504, -0.705], 0.).up(0.55).round().drop(6).with(5),
            p(&RUG_16A, [0, 1], [-0.002, -2.322], 90.).rug(0.8).drop(6),
            p(&LIGHT_CHANDELIER_01A, [0, 1], [-0.001, -2.749], 0.).ceiling().sized(0.9).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 12000.).of(8),
            l([0, 0], [0., -0.4], 1.294, [255, 222, 189], 2.4, 1500.).of(4),
            l([0, 0], [0., -0.4], 1.294, [255, 222, 189], 2.4, 1500.).of(6),
        ] },
        Set { least: [5., 5.], parts: &[
            p(&BK04_STONEPANEL_02A_1_3X3_2M, [0, 1], [0., -0.173], 0.).hung(Slab, Feature, 1.4, 0.).drop(6).twin(1),
            p(&BK04_STONEPANEL_02A_1_3X3_2M, [0, 1], [0., -0.173], 0.).hung(Slab, Feature, 1.4, 1.75).drop(6).twin(0),
            p(&QUEEN_BED, [0, 1], [0.013, -0.3], 0.),
            p(&ROUND_SIDE_TABLE, [0, 1], [-1.504, -0.706], 0.).round().drop(9).with(2),
            p(&URN_LAMP, [0, 1], [-1.504, -0.705], 0.).up(0.55).round().drop(6).with(3),
            p(&ROUND_SIDE_TABLE, [0, 1], [1.504, -0.706], 0.).round().drop(9).with(2),
            p(&URN_LAMP, [0, 1], [1.504, -0.705], 0.).up(0.55).round().drop(6).with(5),
            p(&RUG_16A, [0, 1], [-0.002, -2.322], 90.).rug(0.8).drop(6),
            p(&HALL_BENCH, [0, 1], [-0.001, -3.046], 0.).drop(5),
            p(&LIBRARY_ARMCHAIR, [1, -1], [-0.678, 1.769], -90.).drop(5),
            p(&ROUND_SIDE_TABLE, [1, -1], [-0.559, 2.52], 0.).sized(0.8).round().drop(3),
            p(&ZZ_PLANT, [-1, -1], [0.788, 1.743], 90.).drop(3),
            p(&BUD_VASE, [-1, -1], [0.547, 2.817], 0.).round().drop(1).least([5., 6.]),
            p(&LIGHT_CHANDELIER_01A, [0, 1], [-0.001, -2.999], 0.).ceiling().sized(0.9).drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 12000.).of(13),
            l([0, 0], [0., -0.4], 1.294, [255, 222, 189], 2.4, 1500.).of(4),
            l([0, 0], [0., -0.4], 1.294, [255, 222, 189], 2.4, 1500.).of(6),
            l([0, 0], [0., 0.], 2.05, [255, 222, 189], 10., 8000.).of(14).second(),
        ] },
    ],
];

/// Black tall units beside a sink of white marble, which hangs with its top at
/// 0.90 m, before dark wood. The island stands with its drawers to the room.
/// The wood is 4.31 m wide, as the furniture before it, and its two rows lap
/// by 16 cm, the upper one 3 mm in front.
static BLACK_FULL: [Part; 13] = [
    p(&SINK_UNIT_08A, [0, 1], [0., -0.525], 0.).hung(Panel, Feature, 1., 0.453),
    p(&FRIDGE_NB15B_HOT1B_01A, [0, 1], [-1.701, -0.2], 0.).drop(8),
    p(&FRIDGE_NB15B_HOT1B_01A, [0, 1], [1.703, -0.2], 0.).drop(8),
    p(&SIDEBOARD_01A, [0, 1], [0., -2.354], 0.).sized(1.1).drop(9),
    p(&BK04_WOOD_01A, [0, 1], [0., -0.175], 0.).hung(Slab, Feature, 1.46, 0.).drop(7).twin(5),
    p(&BK04_WOOD_01A, [0, 1], [0., -0.178], 0.).hung(Slab, Feature, 1.46, 1.662).drop(7).twin(4).inside(4),
    p(&LIGHT_PENDANT_DOME_01A, [0, 1], [0., -2.365], 0.).ceiling().drop(LAMP).with(3),
    p(&FRUIT_BOWL, [0, 1], [0.7, -2.365], 0.).up(0.8875).round().drop(4).with(3),
    p(&STUDIO_STOOL, [0, 1], [-0.75, -3.02], 180.).drop(6).with(3),
    p(&STUDIO_STOOL, [0, 1], [0., -3.02], 180.).drop(6).with(3),
    p(&STUDIO_STOOL, [0, 1], [0.75, -3.02], 180.).drop(6).with(3),
    p(&LE_TUBE_LED_26MM, [0, 1], [0., -0.215], 0.).hung(Slab, Feature, 2.45, 2.39).drop(3).inside(5),
    p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
];

/// The same on 3.4 m of wall, with the wood from the sink to the top of the unit.
static BLACK_SMALL: [Part; 8] = [
    p(&SINK_UNIT_08A, [0, 1], [0.45, -0.525], 0.).hung(Panel, Feature, 1., 0.453),
    p(&FRIDGE_NB15B_HOT1B_01A, [0, 1], [-1.251, -0.2], 0.).drop(8),
    p(&SIDEBOARD_01A, [0, 1], [0.31, -2.354], 0.).sized(1.1).drop(9),
    p(&BK04_WOOD_01A, [0, 1], [0., -0.175], 0.).hung(Slab, Feature, 1.17, 0.957).drop(7),
    p(&LIGHT_PENDANT_DOME_01A, [0, 1], [0.31, -2.365], 0.).ceiling().drop(LAMP).with(2),
    p(&FRUIT_BOWL, [0, 1], [0.9, -2.365], 0.).up(0.8875).round().drop(4).with(2),
    p(&STUDIO_STOOL, [0, 1], [-0.14, -3.02], 180.).drop(6).with(2),
    p(&STUDIO_STOOL, [0, 1], [0.76, -3.02], 180.).drop(6).with(2),
];

const fn black_kitchen(small: &'static [Lamp], full: &'static [Lamp]) -> [Set; 2] {
    [
        Set { least: [4., 5.], parts: &BLACK_SMALL, lamps: small },
        Set { least: [5., 5.], parts: &BLACK_FULL, lamps: full },
    ]
}

static BLACK_KITCHEN: [[Set; 2]; 4] = [
    // warm_modern
    black_kitchen(
        &[
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 12000.).of(4),
        ],
        &[
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 12000.).of(6),
            l([0, 0], [0., 0.], 2.05, [255, 213, 164], 10., 9000.).of(12).second(),
        ],
    ),
    // light_marble
    black_kitchen(
        &[
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 12000.).of(4),
        ],
        &[
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 12000.).of(6),
            l([0, 0], [0., 0.], 2.05, [255, 232, 205], 10., 9000.).of(12).second(),
        ],
    ),
    // dark_club
    black_kitchen(
        &[
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 12000.).of(4),
        ],
        &[
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 12000.).of(6),
            l([0, 0], [0., 0.], 2.05, [255, 207, 154], 10., 9000.).of(12).second(),
        ],
    ),
    // classic
    black_kitchen(
        &[
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 12000.).of(4),
        ],
        &[
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 12000.).of(6),
            l([0, 0], [0., 0.], 2.05, [255, 222, 189], 10., 9000.).of(12).second(),
        ],
    ),
];

static BATHROOM: [[Set; 2]; 4] = [
    // warm_modern
    [
        Set { least: [3., 3.], parts: &[
            p(&SINK_UNIT_03A, [0, 1], [-0.46, -0.22], 0.),
            p(&DOOR_INT_VI08_CLOSET, [0, 1], [-0.455, -0.163], 0.).hung(Panel, Feature, 0.55, 1.024).drop(5),
            p(&TOILET, [0, 1], [0.857, -0.236], 0.),
            p(&RUG_08C, [0, 1], [-0.455, -1.225], 0.).rug(0.42).drop(4),
            p(&VANITY_STOOL, [1, 1], [-0.534, -0.555], 0.).round().drop(2).least([4., 3.]),
            p(&FOLDED_TOWEL_SET, [1, 1], [-0.538, -0.564], 0.).up(0.4565).drop(1).with(4).least([4., 3.]),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, 1], [0., -1.4], 0.).ceiling().sized(0.7).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 9000.).of(6),
        ] },
        Set { least: [5., 4.], parts: &[
            p(&BATH, [0, 1], [0.001, -0.202], 0.).whole_wall(),
            p(&SINK_UNIT_03A, [-1, 1], [0.22, -1.651], 90.),
            p(&DOOR_INT_VI08_CLOSET, [-1, 1], [0.163, -1.645], 90.).hung(Panel, Left, 0.55, 1.024).drop(7),
            p(&RUG_08C, [-1, 1], [1.16, -1.645], 90.).rug(0.32).drop(5),
            p(&TOILET, [1, 1], [-0.236, -1.719], -90.),
            p(&VANITY_STOOL, [0, 1], [1.2, -0.45], 0.).round().drop(3),
            p(&FOLDED_TOWEL_SET, [0, 1], [1.196, -0.459], 0.).up(0.4565).drop(3).with(5),
            p(&SNAKE_PLANT, [1, 1], [-0.511, -0.605], 0.).drop(2),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, 1], [0., -1.9], 0.).ceiling().sized(0.8).drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 12000.).of(8),
            l([0, 0], [0., 0.], 2.05, [255, 213, 164], 10., 9000.).of(9).second(),
        ] },
    ],
    // light_marble
    [
        Set { least: [3., 3.], parts: &[
            p(&SINK_UNIT_03A, [0, 1], [-0.46, -0.22], 0.),
            p(&DOOR_INT_VI08_CLOSET, [0, 1], [-0.455, -0.163], 0.).hung(Panel, Feature, 0.55, 1.024).drop(5),
            p(&TOILET, [0, 1], [0.857, -0.236], 0.),
            p(&RUG_FUR_02A, [0, 1], [-0.464, -1.329], 0.).rug(0.42).drop(4),
            p(&VANITY_STOOL, [1, 1], [-0.534, -0.555], 0.).round().drop(2).least([4., 3.]),
            p(&FOLDED_TOWEL_SET, [1, 1], [-0.538, -0.564], 0.).up(0.4565).drop(1).with(4).least([4., 3.]),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, 1], [0., -1.4], 0.).ceiling().sized(0.434).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 9000.).of(6),
        ] },
        Set { least: [5., 4.], parts: &[
            p(&BATH, [0, 1], [0.001, -0.202], 0.).whole_wall(),
            p(&SINK_UNIT_03A, [-1, 1], [0.22, -1.651], 90.),
            p(&DOOR_INT_VI08_CLOSET, [-1, 1], [0.163, -1.645], 90.).hung(Panel, Left, 0.55, 1.024).drop(7),
            p(&RUG_FUR_02A, [-1, 1], [1.157, -1.65], 90.).rug(0.25).drop(5),
            p(&TOILET, [1, 1], [-0.236, -1.719], -90.),
            p(&VANITY_STOOL, [0, 1], [1.2, -0.45], 0.).round().drop(3),
            p(&FOLDED_TOWEL_SET, [0, 1], [1.196, -0.459], 0.).up(0.4565).drop(3).with(5),
            p(&SNAKE_PLANT, [1, 1], [-0.511, -0.605], 0.).drop(2),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, 1], [0., -1.9], 0.).ceiling().sized(0.496).drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 12000.).of(8),
            l([0, 0], [0., 0.], 2.05, [255, 232, 205], 10., 9000.).of(9).second(),
        ] },
    ],
    // dark_club
    [
        Set { least: [3., 3.], parts: &[
            p(&SINK_UNIT_03A, [0, 1], [-0.46, -0.22], 0.),
            p(&DOOR_INT_VI08_CLOSET, [0, 1], [-0.455, -0.163], 0.).hung(Panel, Feature, 0.55, 1.024).drop(5),
            p(&TOILET, [0, 1], [0.857, -0.236], 0.),
            p(&RUG_04A, [0, 1], [-0.454, -1.327], 90.).rug(0.27).drop(4),
            p(&VANITY_STOOL, [1, 1], [-0.534, -0.555], 0.).round().drop(2).least([4., 3.]),
            p(&FOLDED_TOWEL_SET, [1, 1], [-0.538, -0.564], 0.).up(0.4565).drop(1).with(4).least([4., 3.]),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, 1], [-0.001, -1.4], 0.).ceiling().sized(0.56).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 9000.).of(6),
        ] },
        Set { least: [5., 4.], parts: &[
            p(&BATH, [0, 1], [0.001, -0.202], 0.).whole_wall(),
            p(&SINK_UNIT_03A, [-1, 1], [0.22, -1.651], 90.),
            p(&DOOR_INT_VI08_CLOSET, [-1, 1], [0.163, -1.645], 90.).hung(Panel, Left, 0.55, 1.024).drop(7),
            p(&RUG_04A, [-1, 1], [1.155, -1.645], 0.).rug(0.17).drop(5),
            p(&TOILET, [1, 1], [-0.236, -1.719], -90.),
            p(&VANITY_STOOL, [0, 1], [1.2, -0.45], 0.).round().drop(3),
            p(&FOLDED_TOWEL_SET, [0, 1], [1.196, -0.459], 0.).up(0.4565).drop(3).with(5),
            p(&SNAKE_PLANT, [1, 1], [-0.511, -0.605], 0.).drop(2),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, 1], [-0.001, -1.9], 0.).ceiling().sized(0.64).drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 12000.).of(8),
            l([0, 0], [0., 0.], 2.05, [255, 207, 154], 10., 9000.).of(9).second(),
        ] },
    ],
    // classic
    [
        Set { least: [3., 3.], parts: &[
            p(&SINK_UNIT_03A, [0, 1], [-0.46, -0.22], 0.),
            p(&DOOR_INT_VI08_CLOSET, [0, 1], [-0.455, -0.163], 0.).hung(Panel, Feature, 0.55, 1.024).drop(5),
            p(&TOILET, [0, 1], [0.857, -0.236], 0.),
            p(&RUG_RUNNER_02A, [0, 1], [-0.458, -1.183], 90.).rug(0.33).drop(4),
            p(&VANITY_STOOL, [1, 1], [-0.534, -0.555], 0.).round().drop(2).least([4., 3.]),
            p(&FOLDED_TOWEL_SET, [1, 1], [-0.538, -0.564], 0.).up(0.4565).drop(1).with(4).least([4., 3.]),
            p(&LIGHT_CHANDELIER_01A, [0, 1], [0., -1.399], 0.).ceiling().sized(0.63).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 9000.).of(6),
        ] },
        Set { least: [5., 4.], parts: &[
            p(&BATH, [0, 1], [0.001, -0.202], 0.).whole_wall(),
            p(&SINK_UNIT_03A, [-1, 1], [0.22, -1.651], 90.),
            p(&DOOR_INT_VI08_CLOSET, [-1, 1], [0.163, -1.645], 90.).hung(Panel, Left, 0.55, 1.024).drop(7),
            p(&RUG_RUNNER_02A, [-1, 1], [1.161, -1.643], 0.).rug(0.27).drop(5),
            p(&TOILET, [1, 1], [-0.236, -1.719], -90.),
            p(&VANITY_STOOL, [0, 1], [1.2, -0.45], 0.).round().drop(3),
            p(&FOLDED_TOWEL_SET, [0, 1], [1.196, -0.459], 0.).up(0.4565).drop(3).with(5),
            p(&SNAKE_PLANT, [1, 1], [-0.511, -0.605], 0.).drop(2),
            p(&LIGHT_CHANDELIER_01A, [0, 1], [0., -1.899], 0.).ceiling().sized(0.72).drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 12000.).of(8),
            l([0, 0], [0., 0.], 2.05, [255, 222, 189], 10., 9000.).of(9).second(),
        ] },
    ],
];

/// The full bathroom with everything on one wall, for a room whose other walls
/// are glass or have a door.
static BATH_ROW: [Set; 4] = [
    // warm_modern
    Set { least: [5., 4.], parts: &[
        p(&BATH, [0, 1], [1.291, -0.202], 0.).whole_wall(),
        p(&SINK_UNIT_03A, [0, 1], [-0.848, -0.22], 0.),
        p(&DOOR_INT_VI08_CLOSET, [0, 1], [-0.843, -0.163], 0.).hung(Panel, Feature, 0.55, 1.024).drop(7),
        p(&RUG_08C, [0, 1], [-0.843, -1.225], 0.).rug(0.42).drop(5),
        p(&TOILET, [0, 1], [-2.09, -0.236], 0.),
        p(&VANITY_STOOL, [0, 1], [2.6, -0.45], 0.).round().drop(3).least([6.1, 4.]),
        p(&FOLDED_TOWEL_SET, [0, 1], [2.596, -0.459], 0.).up(0.4565).drop(3).with(5).least([6.1, 4.]),
        p(&SNAKE_PLANT, [-1, 1], [0.511, -0.605], 0.).drop(2).least([6.3, 4.]),
        p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, 1], [0., -1.9], 0.).ceiling().sized(0.8).drop(LAMP),
        p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
    ], lamps: &[
        l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 12000.).of(8),
        l([0, 0], [0., 0.], 2.05, [255, 213, 164], 10., 9000.).of(9).second(),
    ] },
    // light_marble
    Set { least: [5., 4.], parts: &[
        p(&BATH, [0, 1], [1.291, -0.202], 0.).whole_wall(),
        p(&SINK_UNIT_03A, [0, 1], [-0.848, -0.22], 0.),
        p(&DOOR_INT_VI08_CLOSET, [0, 1], [-0.843, -0.163], 0.).hung(Panel, Feature, 0.55, 1.024).drop(7),
        p(&RUG_FUR_02A, [0, 1], [-0.852, -1.329], 0.).rug(0.42).drop(5),
        p(&TOILET, [0, 1], [-2.09, -0.236], 0.),
        p(&VANITY_STOOL, [0, 1], [2.6, -0.45], 0.).round().drop(3).least([6.1, 4.]),
        p(&FOLDED_TOWEL_SET, [0, 1], [2.596, -0.459], 0.).up(0.4565).drop(3).with(5).least([6.1, 4.]),
        p(&SNAKE_PLANT, [-1, 1], [0.511, -0.605], 0.).drop(2).least([6.3, 4.]),
        p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, 1], [0., -1.9], 0.).ceiling().sized(0.496).drop(LAMP),
        p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
    ], lamps: &[
        l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 12000.).of(8),
        l([0, 0], [0., 0.], 2.05, [255, 232, 205], 10., 9000.).of(9).second(),
    ] },
    // dark_club
    Set { least: [5., 4.], parts: &[
        p(&BATH, [0, 1], [1.291, -0.202], 0.).whole_wall(),
        p(&SINK_UNIT_03A, [0, 1], [-0.848, -0.22], 0.),
        p(&DOOR_INT_VI08_CLOSET, [0, 1], [-0.843, -0.163], 0.).hung(Panel, Feature, 0.55, 1.024).drop(7),
        p(&RUG_04A, [0, 1], [-0.842, -1.327], 90.).rug(0.27).drop(5),
        p(&TOILET, [0, 1], [-2.09, -0.236], 0.),
        p(&VANITY_STOOL, [0, 1], [2.6, -0.45], 0.).round().drop(3).least([6.1, 4.]),
        p(&FOLDED_TOWEL_SET, [0, 1], [2.596, -0.459], 0.).up(0.4565).drop(3).with(5).least([6.1, 4.]),
        p(&SNAKE_PLANT, [-1, 1], [0.511, -0.605], 0.).drop(2).least([6.3, 4.]),
        p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, 1], [-0.001, -1.9], 0.).ceiling().sized(0.64).drop(LAMP),
        p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
    ], lamps: &[
        l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 12000.).of(8),
        l([0, 0], [0., 0.], 2.05, [255, 207, 154], 10., 9000.).of(9).second(),
    ] },
    // classic
    Set { least: [5., 4.], parts: &[
        p(&BATH, [0, 1], [1.291, -0.202], 0.).whole_wall(),
        p(&SINK_UNIT_03A, [0, 1], [-0.848, -0.22], 0.),
        p(&DOOR_INT_VI08_CLOSET, [0, 1], [-0.843, -0.163], 0.).hung(Panel, Feature, 0.55, 1.024).drop(7),
        p(&RUG_RUNNER_02A, [0, 1], [-0.846, -1.183], 90.).rug(0.33).drop(5),
        p(&TOILET, [0, 1], [-2.09, -0.236], 0.),
        p(&VANITY_STOOL, [0, 1], [2.6, -0.45], 0.).round().drop(3).least([6.1, 4.]),
        p(&FOLDED_TOWEL_SET, [0, 1], [2.596, -0.459], 0.).up(0.4565).drop(3).with(5).least([6.1, 4.]),
        p(&SNAKE_PLANT, [-1, 1], [0.511, -0.605], 0.).drop(2).least([6.3, 4.]),
        p(&LIGHT_CHANDELIER_01A, [0, 1], [0., -1.899], 0.).ceiling().sized(0.72).drop(LAMP),
        p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
    ], lamps: &[
        l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 12000.).of(8),
        l([0, 0], [0., 0.], 2.05, [255, 222, 189], 10., 9000.).of(9).second(),
    ] },
];

static DRESSING: [[Set; 2]; 4] = [
    // warm_modern
    [
        Set { least: [4., 3.], parts: &[
            p(&SUITE_WARDROBE, [-1, 1], [1.051, -0.219], 0.),
            p(&DRESSING_TABLE, [-1, 1], [2.352, -0.546], 0.).drop(4),
            p(&VANITY_STOOL, [-1, 1], [2.352, -1.215], 0.).round().drop(4).with(1),
            p(&BRASS_CLOTHES_RAIL, [1, 1], [-0.469, -0.972], -90.).drop(6),
            p(&RUG_08C, [-1, 1], [2.352, -1.285], 0.).rug(0.48).drop(2),
            p(&DOOR_INT_VI08_CLOSET, [-1, 1], [0.163, -2.24], 90.).hung(Panel, Left, 0.8, 0.097).drop(5),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, 1], [0., -1.6], 0.).ceiling().sized(0.8).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 12000.).of(6),
        ] },
        Set { least: [5., 5.], parts: &[
            p(&DRESSING_TABLE, [0, 1], [0., -0.546], 0.).drop(9),
            p(&SUITE_WARDROBE, [0, 1], [-1.318, -0.219], 0.),
            p(&SUITE_WARDROBE, [0, 1], [1.371, -0.219], 0.).drop(8),
            p(&VANITY_STOOL, [0, 1], [0., -1.218], 0.).round().drop(8).with(0),
            p(&JEWELRY_COUNTER, [0, 1], [0., -2.543], 0.).drop(7),
            p(&NECKLACE_BUST, [0, 1], [-0.3, -2.549], 0.).up(0.9102).drop(4).with(4),
            p(&WATCH_STAND, [0, 1], [0.281, -2.532], 0.).up(0.9102).drop(3).with(4),
            p(&RUG_08C, [0, 1], [0.001, -2.541], 0.).rug(0.95).drop(5),
            p(&BRASS_CLOTHES_RAIL, [1, 0], [-0.469, -0.1], -90.).drop(6),
            p(&HALL_BENCH, [-1, 0], [0.466, -0.251], 90.).drop(5),
            p(&DOOR_INT_VI08_CLOSET, [-1, 1], [0.163, -2.75], 90.).hung(Panel, Left, 0.95, 0.097).drop(5),
            p(&SNAKE_PLANT, [-1, -1], [0.595, 1.626], 90.).drop(1).least([5., 6.]),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, 1], [0., -2.55], 0.).ceiling().drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 12000.).of(12),
            l([0, 0], [0., 0.], 2.05, [255, 213, 164], 10., 9000.).of(13).second(),
        ] },
    ],
    // light_marble
    [
        Set { least: [4., 3.], parts: &[
            p(&WHITE_WARDROBE, [-1, 1], [1.02, -0.212], 0.),
            p(&DRESSING_TABLE, [-1, 1], [2.352, -0.546], 0.).drop(4),
            p(&VANITY_STOOL, [-1, 1], [2.352, -1.215], 0.).round().drop(4).with(1),
            p(&BRASS_CLOTHES_RAIL, [1, 1], [-0.469, -0.972], -90.).drop(6),
            p(&RUG_07A, [-1, 1], [2.352, -1.404], 90.).rug(0.45).drop(2),
            p(&DOOR_INT_VI08_CLOSET, [-1, 1], [0.163, -2.24], 90.).hung(Panel, Left, 0.8, 0.097).drop(5),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, 1], [0., -1.6], 0.).ceiling().sized(0.496).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 12000.).of(6),
        ] },
        Set { least: [5., 5.], parts: &[
            p(&DRESSING_TABLE, [0, 1], [0., -0.546], 0.).drop(9),
            p(&WHITE_WARDROBE, [0, 1], [-1.349, -0.212], 0.),
            p(&WHITE_WARDROBE, [0, 1], [1.341, -0.212], 0.).drop(8),
            p(&VANITY_STOOL, [0, 1], [0., -1.218], 0.).round().drop(8).with(0),
            p(&JEWELRY_COUNTER, [0, 1], [0., -2.543], 0.).drop(7),
            p(&NECKLACE_BUST, [0, 1], [-0.3, -2.549], 0.).up(0.9102).drop(4).with(4),
            p(&WATCH_STAND, [0, 1], [0.281, -2.532], 0.).up(0.9102).drop(3).with(4),
            p(&RUG_07A, [0, 1], [-0.001, -2.587], 90.).rug(0.78).drop(5),
            p(&BRASS_CLOTHES_RAIL, [1, 0], [-0.469, -0.1], -90.).drop(6),
            p(&HALL_BENCH, [-1, 0], [0.466, -0.251], 90.).drop(5),
            p(&DOOR_INT_VI08_CLOSET, [-1, 1], [0.163, -2.75], 90.).hung(Panel, Left, 0.95, 0.097).drop(5),
            p(&SNAKE_PLANT, [-1, -1], [0.595, 1.626], 90.).drop(1).least([5., 6.]),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, 1], [0., -2.55], 0.).ceiling().sized(0.62).drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 12000.).of(12),
            l([0, 0], [0., 0.], 2.05, [255, 232, 205], 10., 9000.).of(13).second(),
        ] },
    ],
    // dark_club
    [
        Set { least: [4., 3.], parts: &[
            p(&WOODEN_ARMOIRE, [-1, 1], [1.065, -0.526], 0.),
            p(&DRESSING_TABLE, [-1, 1], [2.413, -0.546], 0.).drop(4),
            p(&VANITY_STOOL, [-1, 1], [2.414, -1.218], 0.).round().drop(4).with(1),
            p(&BRASS_CLOTHES_RAIL, [1, 1], [-0.469, -0.972], -90.).drop(6),
            p(&RUG_04A, [-1, 1], [2.414, -1.386], 90.).rug(0.3).drop(2),
            p(&DOOR_INT_VI08_CLOSET, [-1, 1], [0.163, -2.24], 90.).hung(Panel, Left, 0.8, 0.097).drop(5),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, 1], [-0.001, -1.6], 0.).ceiling().sized(0.64).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 12000.).of(6),
        ] },
        Set { least: [5., 5.], parts: &[
            p(&DRESSING_TABLE, [0, 1], [0., -0.546], 0.),
            p(&WOODEN_ARMOIRE, [0, 1], [-1.358, -0.526], 0.),
            p(&WOODEN_ARMOIRE, [0, 1], [1.358, -0.526], 0.).drop(8),
            p(&VANITY_STOOL, [0, 1], [0., -1.218], 0.).round().drop(9).with(0),
            p(&JEWELRY_COUNTER, [0, 1], [0., -2.543], 0.).drop(7),
            p(&NECKLACE_BUST, [0, 1], [-0.3, -2.549], 0.).up(0.9102).drop(4).with(4),
            p(&WATCH_STAND, [0, 1], [0.281, -2.532], 0.).up(0.9102).drop(3).with(4),
            p(&RUG_04A, [0, 1], [0.001, -2.619], 90.).rug(0.55).drop(5),
            p(&BRASS_CLOTHES_RAIL, [1, 0], [-0.469, -0.1], -90.).drop(6),
            p(&HALL_BENCH, [-1, 0], [0.466, -0.251], 90.).drop(5),
            p(&DOOR_INT_VI08_CLOSET, [-1, 1], [0.163, -2.75], 90.).hung(Panel, Left, 0.95, 0.097).drop(5),
            p(&SNAKE_PLANT, [-1, -1], [0.595, 1.626], 90.).drop(1).least([5., 6.]),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, 1], [-0.002, -2.55], 0.).ceiling().sized(0.8).drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 12000.).of(12),
            l([0, 0], [0., 0.], 2.05, [255, 207, 154], 10., 9000.).of(13).second(),
        ] },
    ],
    // classic
    [
        Set { least: [4., 3.], parts: &[
            p(&SUITE_WARDROBE, [-1, 1], [1.051, -0.219], 0.),
            p(&DRESSING_TABLE, [-1, 1], [2.352, -0.546], 0.).drop(4),
            p(&VANITY_STOOL, [-1, 1], [2.352, -1.215], 0.).round().drop(4).with(1),
            p(&BRASS_CLOTHES_RAIL, [1, 1], [-0.469, -0.972], -90.).drop(6),
            p(&RUG_16A, [-1, 1], [2.352, -1.421], 90.).rug(0.42).drop(2),
            p(&DOOR_INT_VI08_CLOSET, [-1, 1], [0.163, -2.24], 90.).hung(Panel, Left, 0.8, 0.097).drop(5),
            p(&LIGHT_CHANDELIER_01A, [0, 1], [0., -1.599], 0.).ceiling().sized(0.72).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 12000.).of(6),
        ] },
        Set { least: [5., 5.], parts: &[
            p(&DRESSING_TABLE, [0, 1], [0., -0.546], 0.).drop(9),
            p(&SUITE_WARDROBE, [0, 1], [-1.318, -0.219], 0.),
            p(&SUITE_WARDROBE, [0, 1], [1.371, -0.219], 0.).drop(8),
            p(&VANITY_STOOL, [0, 1], [0., -1.218], 0.).round().drop(8).with(0),
            p(&JEWELRY_COUNTER, [0, 1], [0., -2.543], 0.).drop(7),
            p(&NECKLACE_BUST, [0, 1], [-0.3, -2.549], 0.).up(0.9102).drop(4).with(4),
            p(&WATCH_STAND, [0, 1], [0.281, -2.532], 0.).up(0.9102).drop(3).with(4),
            p(&RUG_16A, [0, 1], [-0.002, -2.599], 90.).rug(0.72).drop(5),
            p(&BRASS_CLOTHES_RAIL, [1, 0], [-0.469, -0.1], -90.).drop(6),
            p(&HALL_BENCH, [-1, 0], [0.466, -0.251], 90.).drop(5),
            p(&DOOR_INT_VI08_CLOSET, [-1, 1], [0.163, -2.75], 90.).hung(Panel, Left, 0.95, 0.097).drop(5),
            p(&SNAKE_PLANT, [-1, -1], [0.595, 1.626], 90.).drop(1).least([5., 6.]),
            p(&LIGHT_CHANDELIER_01A, [0, 1], [-0.001, -2.549], 0.).ceiling().sized(0.9).drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 12000.).of(12),
            l([0, 0], [0., 0.], 2.05, [255, 222, 189], 10., 9000.).of(13).second(),
        ] },
    ],
];

static STUDY: [[Set; 2]; 4] = [
    // warm_modern
    [
        Set { least: [4., 4.], parts: &[
            p(&LOUNGE_SIDEBOARD, [0, 1], [0., -0.477], 0.).drop(7),
            p(&MODERN_TABLE, [0, 1], [-0.002, -2.117], 0.),
            p(&OVERTIME_CHAIR, [0, 1], [0., -1.195], 0.).with(1),
            p(&CORDLESS_DRUM_LAMP, [0, 1], [-0.85, -2.118], 0.).sized(1.4).up(0.7502).round().drop(5).with(1),
            p(&WALL_ART_L_01A, [0, 1], [0., -0.177], 0.).hung(Panel, Feature, 0.78, 1.036).drop(6).gallery(),
            p(&SNAKE_PLANT, [0, 1], [1.261, -0.585], 0.).drop(4),
            p(&ARCHITECTURE_BOOKS, [0, 1], [0.775, -2.14], 0.).up(0.7502).drop(1).with(1).least([5., 4.]),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, 1], [0., -2.2], 0.).ceiling().drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 12000.).of(7),
            l([0, 0], [0., -0.4], 1.021, [255, 213, 164], 2.4, 1500.).of(3),
        ] },
        Set { least: [5., 5.], parts: &[
            p(&LOUNGE_SIDEBOARD, [0, 1], [0., -0.477], 0.).drop(7),
            p(&MODERN_TABLE, [0, 1], [-0.002, -2.117], 0.),
            p(&OVERTIME_CHAIR, [0, 1], [0., -1.195], 0.).with(1),
            p(&CORDLESS_DRUM_LAMP, [0, 1], [-0.85, -2.118], 0.).sized(1.4).up(0.7502).round().drop(5).with(1),
            p(&GATE_RES_18A, [0, 1], [0., -0.125], 0.).hung(Panel, Feature, 0.933, 0.27).over().drop(6).twin(5),
            p(&GATE_RES_18A, [0, 1], [0., -0.128], 0.).hung(Panel, Feature, 0.933, 1.8).drop(6).inside(4).twin(4),
            p(&LE_TUBE_LED_26MM, [0, 1], [0., -0.202], 0.).hung(Slab, Feature, 4.3, 3.43).drop(3).inside(5),
            p(&SNAKE_PLANT, [0, 1], [1.261, -0.585], 0.).drop(4),
            p(&RUG_08C, [0, 1], [0.001, -2.083], 0.).rug(1.15).drop(5),
            p(&ARCHITECTURE_BOOKS, [0, 1], [0.775, -2.14], 0.).up(0.7502).drop(1).with(1),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, 1], [0., -2.75], 0.).ceiling().drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 12000.).of(10),
            l([0, 0], [0., -0.4], 1.021, [255, 213, 164], 2.4, 1500.).of(3),
            l([0, 0], [0., 0.], 2.05, [255, 213, 164], 10., 8000.).of(11).second(),
        ] },
    ],
    // light_marble
    [
        Set { least: [4., 4.], parts: &[
            p(&SIDEBOARD_01A, [0, 1], [0.001, -0.522], 0.).drop(7),
            p(&SEWING_DESK, [0, 1], [-0.001, -2.142], 180.),
            p(&CONFERENCE_CHAIR, [0, 1], [0., -1.34], 0.).with(1),
            p(&TABLE_LAMP, [0, 1], [-0.62, -2.14], 0.).sized(0.6).up(0.752).round().drop(5).with(1),
            p(&WALL_ART_L_01B, [0, 1], [0., -0.178], 0.).hung(Panel, Feature, 0.78, 1.036).drop(6).gallery(),
            p(&ART_BOOKS, [0, 1], [0.549, -2.148], 0.).up(0.752).drop(1).with(1).least([5., 4.]),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, 1], [0., -2.2], 0.).ceiling().sized(0.62).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 12000.).of(6),
            l([0, 0], [0., -0.4], 1.016, [255, 232, 205], 2.4, 1500.).of(3),
        ] },
        Set { least: [5., 5.], parts: &[
            p(&SIDEBOARD_01A, [0, 1], [0.001, -0.522], 0.).drop(7),
            p(&SEWING_DESK, [0, 1], [-0.001, -2.142], 180.),
            p(&CONFERENCE_CHAIR, [0, 1], [0., -1.34], 0.).with(1),
            p(&TABLE_LAMP, [0, 1], [-0.62, -2.14], 0.).sized(0.6).up(0.752).round().drop(5).with(1),
            p(&BK04_STONEPANEL_08A_1_186X3M, [0, 1], [0., -0.17], 0.).hung(Slab, Feature, 1.477, 0.).drop(6).twin(5),
            p(&BK04_STONEPANEL_08A_1_186X3M, [0, 1], [0., -0.17], 0.).hung(Slab, Feature, 1.477, 1.75).drop(6).twin(4),
            p(&LE_TUBE_LED_26MM, [0, 1], [0., -0.202], 0.).hung(Slab, Feature, 4.3, 3.43).drop(3).inside(5),
            p(&RUG_07A, [0, 1], [-0.001, -2.292], 90.).rug(1.).drop(5),
            p(&ART_BOOKS, [0, 1], [0.549, -2.148], 0.).up(0.752).drop(1).with(1),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, 1], [0., -2.75], 0.).ceiling().sized(0.62).drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 12000.).of(9),
            l([0, 0], [0., -0.4], 1.016, [255, 232, 205], 2.4, 1500.).of(3),
            l([0, 0], [0., 0.], 2.05, [255, 232, 205], 10., 8000.).of(10).second(),
        ] },
    ],
    // dark_club
    [
        Set { least: [4., 4.], parts: &[
            p(&LOUNGE_SIDEBOARD, [0, 1], [0., -0.477], 0.).drop(7),
            p(&BROADCAST_DESK, [0, 1], [0.001, -2.057], 180.),
            p(&TASK_CHAIR, [0, 1], [0.001, -1.202], 0.).with(1),
            p(&BANKER_LAMP, [0, 1], [-0.85, -2.087], 180.).up(0.7502).drop(5).with(1),
            p(&WALL_ART_L_02A, [0, 1], [0., -0.178], 0.).hung(Panel, Feature, 0.78, 1.119).drop(6).gallery(),
            p(&SNAKE_PLANT, [0, 1], [1.261, -0.585], 0.).drop(4),
            p(&NAUTICAL_BOOKS, [0, 1], [0.8, -2.054], 0.).up(0.7502).drop(1).with(1).least([5., 4.]),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, 1], [-0.002, -2.2], 0.).ceiling().sized(0.8).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 12000.).of(7),
            l([0, 0], [0., 0.4], 1.058, [255, 207, 154], 2.4, 1500.).of(3),
        ] },
        Set { least: [5., 5.], parts: &[
            p(&LOUNGE_SIDEBOARD, [0, 1], [0., -0.477], 0.).drop(7),
            p(&BROADCAST_DESK, [0, 1], [0.001, -2.057], 180.),
            p(&TASK_CHAIR, [0, 1], [0.001, -1.202], 0.).with(1),
            p(&BANKER_LAMP, [0, 1], [-0.85, -2.087], 180.).up(0.7502).drop(5).with(1),
            p(&BK04_WOOD_01A, [0, 1], [0., -0.175], 0.).hung(Slab, Feature, 1.4, 0.).drop(6).twin(5),
            p(&BK04_WOOD_01A, [0, 1], [0., -0.175], 0.).hung(Slab, Feature, 1.4, 1.75).drop(6).twin(4),
            p(&SNAKE_PLANT, [0, 1], [1.261, -0.585], 0.).drop(4),
            p(&RUG_04A, [0, 1], [0.001, -1.934], 90.).rug(0.55).drop(5),
            p(&NAUTICAL_BOOKS, [0, 1], [0.8, -2.054], 0.).up(0.7502).drop(1).with(1),
            p(&GLOBE_BAR, [-1, 1], [0.681, -0.681], 0.).round().drop(3),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, 1], [-0.002, -2.75], 0.).ceiling().sized(0.8).drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 12000.).of(10),
            l([0, 0], [0., 0.4], 1.058, [255, 207, 154], 2.4, 1500.).of(3),
            l([0, 0], [0., 0.], 2.05, [255, 207, 154], 10., 8000.).of(11).second(),
        ] },
    ],
    // classic
    [
        Set { least: [4., 4.], parts: &[
            p(&TROPHY_CONSOLE, [0, 1], [0., -0.503], 0.).drop(7),
            p(&CEO_DESK, [0, 1], [0., -2.169], 0.),
            p(&EXECUTIVE_CHAIR, [0, 1], [0., -1.214], 0.).with(1),
            p(&BOUILLOTTE_LAMP, [0, 1], [-0.87, -2.161], 0.).up(0.757).drop(5).with(1),
            p(&WALL_ART_L_01A, [0, 1], [0., -0.177], 0.).hung(Panel, Feature, 0.78, 1.036).drop(6).gallery(),
            p(&BOOK_STACK, [0, 1], [0.8, -2.166], 0.).up(0.757).drop(1).with(1).least([5., 4.]),
            p(&LIGHT_CHANDELIER_01A, [0, 1], [-0.001, -2.199], 0.).ceiling().sized(0.9).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 12000.).of(6),
            l([0, 0], [0., -0.4], 1.207, [255, 222, 189], 2.4, 1500.).of(3),
        ] },
        Set { least: [5., 5.], parts: &[
            p(&TROPHY_CONSOLE, [0, 1], [0., -0.503], 0.).drop(7),
            p(&CEO_DESK, [0, 1], [0., -2.169], 0.),
            p(&EXECUTIVE_CHAIR, [0, 1], [0., -1.214], 0.).with(1),
            p(&BOUILLOTTE_LAMP, [0, 1], [-0.87, -2.161], 0.).up(0.757).drop(5).with(1),
            p(&BK04_STONEPANEL_02A_1_3X3_2M, [0, 1], [0., -0.173], 0.).hung(Slab, Feature, 1.4, 0.).drop(6).twin(5),
            p(&BK04_STONEPANEL_02A_1_3X3_2M, [0, 1], [0., -0.173], 0.).hung(Slab, Feature, 1.4, 1.75).drop(6).twin(4),
            p(&RUG_16A, [0, 1], [-0.002, -1.988], 90.).rug(0.75).drop(5),
            p(&BOOK_STACK, [0, 1], [0.8, -2.166], 0.).up(0.757).drop(1).with(1),
            p(&GLOBE_BAR, [-1, 1], [0.681, -0.681], 0.).round().drop(3),
            p(&LIGHT_CHANDELIER_01A, [0, 1], [-0.001, -2.749], 0.).ceiling().sized(0.9).drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 12000.).of(9),
            l([0, 0], [0., -0.4], 1.207, [255, 222, 189], 2.4, 1500.).of(3),
            l([0, 0], [0., 0.], 2.05, [255, 222, 189], 10., 8000.).of(10).second(),
        ] },
    ],
];

static LIBRARY: [[Set; 2]; 4] = [
    // warm_modern
    [
        Set { least: [5., 4.], parts: &[
            p(&ACCENT_TABLE, [0, 1], [0., -1.894], 0.).drop(6),
            p(&COURTSIDE_ARMCHAIR, [0, 1], [-1.311, -1.893], 90.),
            p(&COURTSIDE_ARMCHAIR, [0, 1], [1.311, -1.893], -90.).drop(7),
            p(&RUG_08C, [0, 1], [0.001, -1.951], 0.).rug(0.95).drop(5),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, 1], [0., -2.07], 0.).ceiling().drop(LAMP),
            p(&BAR_SHELVING, [0, 1], [-0.004, -0.202], 0.).drop(8).unit(),
            p(&CAR_BOOK_SET, [0, 1], [-0.994, -0.706], 0.).up(0.9).drop(4).inside(5).unit(),
            p(&CAR_BOOK_SET, [0, 1], [0.986, -0.706], 0.).up(0.9).drop(4).inside(5).unit(),
            p(&CRAFT_SHELVES, [0, 1], [0., -0.22], 0.).sized(1.7).instead(),
            p(&CAR_BOOK_SET, [0, 1], [-0.855, -0.505], 0.).sized(1.5).up(0.85).drop(4).inside(8).instead(),
            p(&CAR_BOOK_SET, [0, 1], [0.845, -0.505], 0.).sized(1.5).up(0.85).drop(3).inside(8).instead(),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 12000.).of(4),
        ] },
        Set { least: [6., 5.], parts: &[
            p(&ACCENT_TABLE, [0, 1], [0., -2.024], 0.).drop(6),
            p(&COURTSIDE_ARMCHAIR, [0, 1], [-1.311, -2.023], 90.),
            p(&COURTSIDE_ARMCHAIR, [0, 1], [1.311, -2.023], -90.).drop(7),
            p(&RUG_08C, [0, 1], [0.001, -2.141], 0.).rug(1.).drop(5),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, 1], [0., -2.2], 0.).ceiling().drop(LAMP),
            p(&BAR_SHELVING, [0, 1], [-1.409, -0.202], 0.).sized(0.93).drop(8).twin(6).unit(),
            p(&BAR_SHELVING, [0, 1], [1.401, -0.202], 0.).sized(0.93).drop(8).twin(5).unit(),
            p(&CAR_BOOK_SET, [0, 1], [-1.409, -0.67], 0.).up(0.837).drop(4).inside(5).unit(),
            p(&CAR_BOOK_SET, [0, 1], [1.401, -0.67], 0.).up(0.837).drop(4).inside(6).unit(),
            p(&CAR_BOOK_SET, [0, 1], [-2.328, -0.37], 0.).sized(0.66).up(1.7019).drop(3).inside(5).unit(),
            p(&CAR_BOOK_SET, [0, 1], [2.323, -0.37], 0.).sized(0.66).up(1.7019).drop(3).inside(6).unit(),
            p(&CRAFT_SHELVES, [0, 1], [0., -0.22], 0.).sized(1.7).instead(),
            p(&CAR_BOOK_SET, [0, 1], [-0.855, -0.505], 0.).sized(1.5).up(0.85).drop(4).inside(11).instead(),
            p(&CAR_BOOK_SET, [0, 1], [0.845, -0.505], 0.).sized(1.5).up(0.85).drop(3).inside(11).instead(),
            p(&LOUNGE_SIDEBOARD, [-1, -1], [0.497, 2.235], 90.).drop(4).instead(),
            p(&CORDLESS_DRUM_LAMP, [0, 1], [0., -2.023], 0.).sized(1.6).up(0.4502).round().drop(2).with(0).instead(),
            p(&GLOBE_BAR, [-1, 1], [0.681, -0.681], 0.).round().drop(3).instead(),
            p(&GLOBE_BAR, [-1, 0], [0.69, -0.5], 90.).round().drop(2).unit(),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 12000.).of(4),
            l([0, 0], [0., -0.4], 0.796, [255, 213, 164], 2.4, 1500.).of(15),
            l([0, 0], [0., 0.], 2.05, [255, 213, 164], 10., 8000.).of(18).second(),
        ] },
    ],
    // light_marble
    [
        Set { least: [5., 4.], parts: &[
            p(&ACCENT_TABLE, [0, 1], [0., -1.894], 0.).drop(6),
            p(&DRESSING_CHAIR, [0, 1], [-0.952, -1.906], 90.),
            p(&DRESSING_CHAIR, [0, 1], [0.952, -1.88], -90.).drop(7),
            p(&RUG_07A, [0, 1], [-0.001, -1.996], 90.).rug(0.75).drop(5),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, 1], [0., -2.07], 0.).ceiling().sized(0.62).drop(LAMP),
            p(&BAR_SHELVING, [0, 1], [-0.004, -0.202], 0.).drop(8).unit(),
            p(&CAR_BOOK_SET, [0, 1], [-0.994, -0.706], 0.).up(0.9).drop(4).inside(5).unit(),
            p(&CAR_BOOK_SET, [0, 1], [0.986, -0.706], 0.).up(0.9).drop(4).inside(5).unit(),
            p(&CRAFT_SHELVES, [0, 1], [0., -0.22], 0.).sized(1.7).instead(),
            p(&CAR_BOOK_SET, [0, 1], [-0.855, -0.505], 0.).sized(1.5).up(0.85).drop(4).inside(8).instead(),
            p(&CAR_BOOK_SET, [0, 1], [0.845, -0.505], 0.).sized(1.5).up(0.85).drop(3).inside(8).instead(),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 12000.).of(4),
        ] },
        Set { least: [6., 5.], parts: &[
            p(&ACCENT_TABLE, [0, 1], [0., -2.024], 0.).drop(6),
            p(&DRESSING_CHAIR, [0, 1], [-0.952, -2.036], 90.),
            p(&DRESSING_CHAIR, [0, 1], [0.952, -2.01], -90.).drop(7),
            p(&RUG_07A, [0, 1], [-0.001, -2.328], 90.).rug(0.9).drop(5),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, 1], [0., -2.2], 0.).ceiling().sized(0.62).drop(LAMP),
            p(&BAR_SHELVING, [0, 1], [-1.409, -0.202], 0.).sized(0.93).drop(8).twin(6).unit(),
            p(&BAR_SHELVING, [0, 1], [1.401, -0.202], 0.).sized(0.93).drop(8).twin(5).unit(),
            p(&CAR_BOOK_SET, [0, 1], [-1.409, -0.67], 0.).up(0.837).drop(4).inside(5).unit(),
            p(&CAR_BOOK_SET, [0, 1], [1.401, -0.67], 0.).up(0.837).drop(4).inside(6).unit(),
            p(&CAR_BOOK_SET, [0, 1], [-2.328, -0.37], 0.).sized(0.66).up(1.7019).drop(3).inside(5).unit(),
            p(&CAR_BOOK_SET, [0, 1], [2.323, -0.37], 0.).sized(0.66).up(1.7019).drop(3).inside(6).unit(),
            p(&CRAFT_SHELVES, [0, 1], [0., -0.22], 0.).sized(1.7).instead(),
            p(&CAR_BOOK_SET, [0, 1], [-0.855, -0.505], 0.).sized(1.5).up(0.85).drop(4).inside(11).instead(),
            p(&CAR_BOOK_SET, [0, 1], [0.845, -0.505], 0.).sized(1.5).up(0.85).drop(3).inside(11).instead(),
            p(&SIDEBOARD_01A, [-1, -1], [0.537, 2.289], 90.).drop(4).instead(),
            p(&CORDLESS_DRUM_LAMP, [0, 1], [0., -2.023], 0.).sized(1.6).up(0.4502).round().drop(2).with(0).instead(),
            p(&GLOBE_BAR, [-1, 1], [0.681, -0.681], 0.).round().drop(3).instead(),
            p(&GLOBE_BAR, [-1, 0], [0.69, -0.5], 90.).round().drop(2).unit(),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 12000.).of(4),
            l([0, 0], [0., -0.4], 0.796, [255, 232, 205], 2.4, 1500.).of(15),
            l([0, 0], [0., 0.], 2.05, [255, 232, 205], 10., 8000.).of(18).second(),
        ] },
    ],
    // dark_club
    [
        Set { least: [5., 4.], parts: &[
            p(&MARBLE_SIDE_TABLE, [0, 1], [0., -1.893], 0.).round().drop(6),
            p(&SUITE_ARMCHAIR, [0, 1], [-0.839, -1.903], 90.),
            p(&SUITE_ARMCHAIR, [0, 1], [0.839, -1.884], -90.).drop(7),
            p(&RUG_04A, [0, 1], [0.001, -2.064], 90.).rug(0.55).drop(5),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, 1], [-0.002, -2.07], 0.).ceiling().sized(0.8).drop(LAMP),
            p(&BAR_SHELVING, [0, 1], [-0.004, -0.202], 0.).drop(8).unit(),
            p(&CAR_BOOK_SET, [0, 1], [-0.994, -0.706], 0.).up(0.9).drop(4).inside(5).unit(),
            p(&CAR_BOOK_SET, [0, 1], [0.986, -0.706], 0.).up(0.9).drop(4).inside(5).unit(),
            p(&CRAFT_SHELVES, [0, 1], [0., -0.22], 0.).sized(1.7).instead(),
            p(&CAR_BOOK_SET, [0, 1], [-0.855, -0.505], 0.).sized(1.5).up(0.85).drop(4).inside(8).instead(),
            p(&CAR_BOOK_SET, [0, 1], [0.845, -0.505], 0.).sized(1.5).up(0.85).drop(3).inside(8).instead(),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 12000.).of(4),
        ] },
        Set { least: [6., 5.], parts: &[
            p(&MARBLE_SIDE_TABLE, [0, 1], [0., -2.023], 0.).round().drop(6),
            p(&SUITE_ARMCHAIR, [0, 1], [-0.839, -2.033], 90.),
            p(&SUITE_ARMCHAIR, [0, 1], [0.839, -2.014], -90.).drop(7),
            p(&RUG_04A, [0, 1], [0.001, -2.389], 90.).rug(0.65).drop(5),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, 1], [-0.002, -2.2], 0.).ceiling().sized(0.8).drop(LAMP),
            p(&BAR_SHELVING, [0, 1], [-1.409, -0.202], 0.).sized(0.93).drop(8).twin(6).unit(),
            p(&BAR_SHELVING, [0, 1], [1.401, -0.202], 0.).sized(0.93).drop(8).twin(5).unit(),
            p(&CAR_BOOK_SET, [0, 1], [-1.409, -0.67], 0.).up(0.837).drop(4).inside(5).unit(),
            p(&CAR_BOOK_SET, [0, 1], [1.401, -0.67], 0.).up(0.837).drop(4).inside(6).unit(),
            p(&CAR_BOOK_SET, [0, 1], [-2.328, -0.37], 0.).sized(0.66).up(1.7019).drop(3).inside(5).unit(),
            p(&CAR_BOOK_SET, [0, 1], [2.323, -0.37], 0.).sized(0.66).up(1.7019).drop(3).inside(6).unit(),
            p(&CRAFT_SHELVES, [0, 1], [0., -0.22], 0.).sized(1.7).instead(),
            p(&CAR_BOOK_SET, [0, 1], [-0.855, -0.505], 0.).sized(1.5).up(0.85).drop(4).inside(11).instead(),
            p(&CAR_BOOK_SET, [0, 1], [0.845, -0.505], 0.).sized(1.5).up(0.85).drop(3).inside(11).instead(),
            p(&LOUNGE_SIDEBOARD, [-1, -1], [0.497, 2.235], 90.).drop(4).instead(),
            p(&CYLINDER_LAMP, [0, 1], [0., -2.023], 0.).sized(0.8).up(0.6003).drop(2).with(0).instead(),
            p(&GLOBE_BAR, [-1, 1], [0.681, -0.681], 0.).round().drop(3).instead(),
            p(&GLOBE_BAR, [-1, 0], [0.69, -0.5], 90.).round().drop(2).unit(),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 12000.).of(4),
            l([0, 0], [0., -0.4], 1.024, [255, 207, 154], 2.4, 1500.).of(15),
            l([0, 0], [0., 0.], 2.05, [255, 207, 154], 10., 8000.).of(18).second(),
        ] },
    ],
    // classic
    [
        Set { least: [5., 4.], parts: &[
            p(&LOFT_COFFEE_TABLE, [0, 1], [-0.002, -1.891], 0.).drop(6),
            p(&TUFTED_LISTENING_CHAIR, [0, 1], [-1.164, -1.888], 90.),
            p(&TUFTED_LISTENING_CHAIR, [0, 1], [1.164, -1.898], -90.).drop(7),
            p(&RUG_16A, [0, 1], [-0.002, -2.098], 90.).rug(0.75).drop(5),
            p(&LIGHT_CHANDELIER_01A, [0, 1], [-0.001, -2.069], 0.).ceiling().sized(0.9).drop(LAMP),
            p(&BAR_SHELVING, [0, 1], [-0.004, -0.202], 0.).drop(8).unit(),
            p(&CAR_BOOK_SET, [0, 1], [-0.994, -0.706], 0.).up(0.9).drop(4).inside(5).unit(),
            p(&CAR_BOOK_SET, [0, 1], [0.986, -0.706], 0.).up(0.9).drop(4).inside(5).unit(),
            p(&CRAFT_SHELVES, [0, 1], [0., -0.22], 0.).sized(1.7).instead(),
            p(&CAR_BOOK_SET, [0, 1], [-0.855, -0.505], 0.).sized(1.5).up(0.85).drop(4).inside(8).instead(),
            p(&CAR_BOOK_SET, [0, 1], [0.845, -0.505], 0.).sized(1.5).up(0.85).drop(3).inside(8).instead(),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 12000.).of(4),
        ] },
        Set { least: [6., 5.], parts: &[
            p(&LOFT_COFFEE_TABLE, [0, 1], [-0.002, -2.021], 0.).drop(6),
            p(&TUFTED_LISTENING_CHAIR, [0, 1], [-1.164, -2.018], 90.),
            p(&TUFTED_LISTENING_CHAIR, [0, 1], [1.164, -2.028], -90.).drop(7),
            p(&RUG_16A, [0, 1], [-0.003, -2.45], 90.).rug(0.9).drop(5),
            p(&LIGHT_CHANDELIER_01A, [0, 1], [-0.001, -2.199], 0.).ceiling().sized(0.9).drop(LAMP),
            p(&BAR_SHELVING, [0, 1], [-1.409, -0.202], 0.).sized(0.93).drop(8).twin(6).unit(),
            p(&BAR_SHELVING, [0, 1], [1.401, -0.202], 0.).sized(0.93).drop(8).twin(5).unit(),
            p(&CAR_BOOK_SET, [0, 1], [-1.409, -0.67], 0.).up(0.837).drop(4).inside(5).unit(),
            p(&CAR_BOOK_SET, [0, 1], [1.401, -0.67], 0.).up(0.837).drop(4).inside(6).unit(),
            p(&CAR_BOOK_SET, [0, 1], [-2.328, -0.37], 0.).sized(0.66).up(1.7019).drop(3).inside(5).unit(),
            p(&CAR_BOOK_SET, [0, 1], [2.323, -0.37], 0.).sized(0.66).up(1.7019).drop(3).inside(6).unit(),
            p(&CRAFT_SHELVES, [0, 1], [0., -0.22], 0.).sized(1.7).instead(),
            p(&CAR_BOOK_SET, [0, 1], [-0.855, -0.505], 0.).sized(1.5).up(0.85).drop(4).inside(11).instead(),
            p(&CAR_BOOK_SET, [0, 1], [0.845, -0.505], 0.).sized(1.5).up(0.85).drop(3).inside(11).instead(),
            p(&DISPLAY_CABINET, [-1, -1], [0.252, 2.25], 90.).drop(4),
            p(&DISPLAY_CABINET, [1, -1], [-0.252, 2.25], -90.).drop(4),
            p(&BOUILLOTTE_LAMP, [0, 1], [-0.016, -2.019], 0.).sized(0.8).up(0.5002).drop(2).with(0).instead(),
            p(&GLOBE_BAR, [-1, 1], [0.681, -0.681], 0.).round().drop(3).instead(),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 12000.).of(4),
            l([0, 0], [0., -0.4], 0.888, [255, 222, 189], 2.4, 1500.).of(16),
            l([0, 0], [0., 0.], 2.05, [255, 222, 189], 10., 8000.).of(18).second(),
        ] },
    ],
];

static CINEMA: [[Set; 2]; 4] = [
    // warm_modern
    [
        Set { least: [5., 6.], parts: &[
            p(&SCREEN, [0, 1], [-0.044, -0.234], 0.).screen(),
            p(&TOWER_SPEAKER, [0, 1], [-1.82, -0.593], 0.).drop(6).with(0).twin(2),
            p(&TOWER_SPEAKER, [0, 1], [1.82, -0.593], 0.).drop(6).with(0).twin(1),
            p(&STARTER_SOFA, [0, 1], [0., -2.486], 180.),
            p(&STARTER_SOFA, [0, 1], [0., -4.086], 180.).drop(8).with(3),
            p(&RUG_08C, [0, 1], [0.001, -1.54], 0.).rug(0.87).drop(5),
            p(&CEILING_SPOT, [0, 1], [0., -3.3], 0.).ceiling().drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.05, [255, 213, 164], 10., 7000.).of(6),
            l([0, 1], [0., -1.6], 1.85, [191, 219, 255], 1.98, 450.),
        ] },
        Set { least: [6., 6.], parts: &[
            p(&SCREEN, [0, 1], [-0.044, -0.234], 0.).screen(),
            p(&TOWER_SPEAKER, [0, 1], [-1.82, -0.593], 0.).drop(6).with(0).twin(2),
            p(&TOWER_SPEAKER, [0, 1], [1.82, -0.593], 0.).drop(6).with(0).twin(1),
            p(&STARTER_SOFA, [0, 1], [0., -2.486], 180.),
            p(&STARTER_SOFA, [0, 1], [0., -4.086], 180.).drop(8).with(3),
            p(&RUG_08C, [0, 1], [0.001, -1.54], 0.).rug(0.87).drop(5),
            p(&BEDSIDE_STAND, [0, 1], [-2.061, -2.451], 0.).sized(0.75).round().drop(4),
            p(&BEDSIDE_STAND, [0, 1], [2.061, -2.451], 0.).sized(0.75).round().drop(4),
            p(&BAR_CART, [1, -1], [-0.511, 1.777], -90.).drop(2),
            p(&PETAL_OTTOMAN, [0, 1], [0., -1.213], 0.).sized(0.85).round().drop(3),
            p(&CEILING_SPOT, [0, 1], [0., -3.3], 0.).ceiling().drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.05, [255, 213, 164], 10., 7000.).of(10),
            l([0, 1], [0., -1.6], 1.85, [191, 219, 255], 1.98, 450.),
        ] },
    ],
    // light_marble
    [
        Set { least: [5., 6.], parts: &[
            p(&SCREEN, [0, 1], [-0.044, -0.234], 0.).screen(),
            p(&TOWER_SPEAKER, [0, 1], [-1.82, -0.593], 0.).drop(6).with(0).twin(2),
            p(&TOWER_SPEAKER, [0, 1], [1.82, -0.593], 0.).drop(6).with(0).twin(1),
            p(&CINEMA_SOFA, [0, 1], [-0.001, -2.432], 180.),
            p(&CINEMA_SOFA, [0, 1], [-0.001, -4.032], 180.).drop(8).with(3),
            p(&RUG_07A, [0, 1], [-0.001, -1.579], 90.).rug(0.64).drop(5),
            p(&CEILING_SPOT, [0, 1], [0., -3.3], 0.).ceiling().drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.05, [255, 232, 205], 10., 7000.).of(6),
            l([0, 1], [0., -1.6], 1.85, [191, 219, 255], 1.98, 450.),
        ] },
        Set { least: [6., 6.], parts: &[
            p(&SCREEN, [0, 1], [-0.044, -0.234], 0.).screen(),
            p(&TOWER_SPEAKER, [0, 1], [-1.82, -0.593], 0.).drop(6).with(0).twin(2),
            p(&TOWER_SPEAKER, [0, 1], [1.82, -0.593], 0.).drop(6).with(0).twin(1),
            p(&CINEMA_SOFA, [0, 1], [-0.001, -2.432], 180.),
            p(&CINEMA_SOFA, [0, 1], [-0.001, -4.032], 180.).drop(8).with(3),
            p(&RUG_07A, [0, 1], [-0.001, -1.579], 90.).rug(0.64).drop(5),
            p(&BEDSIDE_STAND, [0, 1], [-1.513, -2.451], 0.).sized(0.75).round().drop(4),
            p(&BEDSIDE_STAND, [0, 1], [1.512, -2.451], 0.).sized(0.75).round().drop(4),
            p(&BAR_CART, [1, -1], [-0.511, 1.777], -90.).drop(2),
            p(&PARLOR_BENCH, [0, 1], [0., -1.489], 0.).sized(0.8).drop(3),
            p(&CEILING_SPOT, [0, 1], [0., -3.3], 0.).ceiling().drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.05, [255, 232, 205], 10., 7000.).of(10),
            l([0, 1], [0., -1.6], 1.85, [191, 219, 255], 1.98, 450.),
        ] },
    ],
    // dark_club
    [
        Set { least: [5., 6.], parts: &[
            p(&SCREEN, [0, 1], [-0.044, -0.234], 0.).screen(),
            p(&TOWER_SPEAKER, [0, 1], [-1.82, -0.593], 0.).drop(6).with(0).twin(2),
            p(&TOWER_SPEAKER, [0, 1], [1.82, -0.593], 0.).drop(6).with(0).twin(1),
            p(&MODERN_SOFA, [0, 1], [0., -2.441], 180.),
            p(&MODERN_SOFA, [0, 1], [0., -4.041], 180.).drop(8).with(3),
            p(&RUG_04A, [0, 1], [0.001, -1.524], 90.).rug(0.55).drop(5),
            p(&CEILING_SPOT, [0, 1], [0., -3.3], 0.).ceiling().drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.05, [255, 207, 154], 10., 7000.).of(6),
            l([0, 1], [0., -1.6], 1.85, [191, 219, 255], 1.98, 450.),
        ] },
        Set { least: [6., 6.], parts: &[
            p(&SCREEN, [0, 1], [-0.044, -0.234], 0.).screen(),
            p(&TOWER_SPEAKER, [0, 1], [-1.82, -0.593], 0.).drop(6).with(0).twin(2),
            p(&TOWER_SPEAKER, [0, 1], [1.82, -0.593], 0.).drop(6).with(0).twin(1),
            p(&MODERN_SOFA, [0, 1], [0., -2.441], 180.),
            p(&MODERN_SOFA, [0, 1], [0., -4.041], 180.).drop(8).with(3),
            p(&RUG_04A, [0, 1], [0.001, -1.524], 90.).rug(0.55).drop(5),
            p(&MARBLE_SIDE_TABLE, [0, 1], [-1.961, -2.449], 0.).round().drop(4),
            p(&MARBLE_SIDE_TABLE, [0, 1], [1.961, -2.449], 0.).round().drop(4),
            p(&BAR_CART, [1, -1], [-0.511, 1.777], -90.).drop(2),
            p(&PETAL_OTTOMAN, [0, 1], [0., -1.161], 0.).sized(0.85).round().drop(3),
            p(&CEILING_SPOT, [0, 1], [0., -3.3], 0.).ceiling().drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.05, [255, 207, 154], 10., 7000.).of(10),
            l([0, 1], [0., -1.6], 1.85, [191, 219, 255], 1.98, 450.),
        ] },
    ],
    // classic
    [
        Set { least: [5., 6.], parts: &[
            p(&SCREEN, [0, 1], [-0.044, -0.234], 0.).screen(),
            p(&TOWER_SPEAKER, [0, 1], [-1.82, -0.593], 0.).drop(6).with(0).twin(2),
            p(&TOWER_SPEAKER, [0, 1], [1.82, -0.593], 0.).drop(6).with(0).twin(1),
            p(&FOUR_SEAT_SOFA, [0, 1], [0.002, -2.371], 180.),
            p(&FOUR_SEAT_SOFA, [0, 1], [0.002, -4.021], 180.).drop(8).with(3),
            p(&RUG_16A, [0, 1], [-0.002, -1.499], 90.).rug(0.73).drop(5),
            p(&CEILING_SPOT, [0, 1], [0., -3.3], 0.).ceiling().drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.05, [255, 222, 189], 10., 7000.).of(6),
            l([0, 1], [0., -1.6], 1.85, [191, 219, 255], 1.98, 450.),
        ] },
        Set { least: [6., 6.], parts: &[
            p(&SCREEN, [0, 1], [-0.044, -0.234], 0.).screen(),
            p(&TOWER_SPEAKER, [0, 1], [-1.82, -0.593], 0.).drop(6).with(0).twin(2),
            p(&TOWER_SPEAKER, [0, 1], [1.82, -0.593], 0.).drop(6).with(0).twin(1),
            p(&FOUR_SEAT_SOFA, [0, 1], [0.002, -2.371], 180.),
            p(&FOUR_SEAT_SOFA, [0, 1], [0.002, -4.021], 180.).drop(8).with(3),
            p(&RUG_16A, [0, 1], [-0.002, -1.499], 90.).rug(0.73).drop(5),
            p(&ROUND_SIDE_TABLE, [0, 1], [-2.03, -2.45], 0.).sized(0.85).round().drop(4),
            p(&ROUND_SIDE_TABLE, [0, 1], [2.03, -2.45], 0.).sized(0.85).round().drop(4),
            p(&BAR_CART, [1, -1], [-0.511, 1.777], -90.).drop(2),
            p(&PARLOR_BENCH, [0, 1], [0., -1.384], 0.).sized(0.8).drop(3),
            p(&CEILING_SPOT, [0, 1], [0., -3.3], 0.).ceiling().drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.05, [255, 222, 189], 10., 7000.).of(10),
            l([0, 1], [0., -1.6], 1.85, [191, 219, 255], 1.98, 450.),
        ] },
    ],
];

static GYM: [[Set; 2]; 4] = [
    // warm_modern
    [
        Set { least: [5., 4.], parts: &[
            p(&DOOR_INT_VI08_CLOSET, [0, 1], [0., -0.169], 0.).hung(Panel, Feature, 1., 0.097).drop(6),
            p(&TREADMILL, [-1, 1], [0.886, -1.471], 0.),
            p(&EXERCISE_BIKE, [-1, 1], [1.905, -1.178], 0.).drop(4),
            p(&RUBBER_MAT, [0, 1], [0.666, -1.351], 90.).rug(1.).drop(3),
            p(&WEIGHT_BENCH, [0, 1], [0.626, -1.366], 0.).drop(5),
            p(&WEIGHT_RACK, [1, 1], [-0.587, -1.533], -90.).drop(5),
            p(&ZZ_PLANT, [-1, 1], [0.788, -3.066], 90.).drop(1).least([5., 6.]),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, 1], [0., -2.], 0.).ceiling().drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 12000.).of(7),
        ] },
        Set { least: [6., 6.], parts: &[
            p(&DOOR_INT_VI08_CLOSET, [0, 1], [-1.36, -0.169], 0.).hung(Panel, Feature, 1., 0.097).drop(7),
            p(&DOOR_INT_VI08_CLOSET, [0, 1], [1.36, -0.169], 0.).hung(Panel, Feature, 1., 0.097).drop(3),
            p(&TREADMILL, [0, 1], [-2.1, -1.521], 0.),
            p(&EXERCISE_BIKE, [0, 1], [-1.046, -1.228], 0.).drop(5),
            p(&RUBBER_MAT, [0, 1], [1.609, -1.622], 90.).rug(1.28).drop(2).with(5),
            p(&POWER_RACK, [0, 1], [1.55, -1.65], 0.).drop(6),
            p(&WEIGHT_RACK, [1, -1], [-0.587, 2.103], -90.).drop(5),
            p(&RUBBER_MAT, [0, -1], [0.596, 2.249], 90.).rug(1.).drop(2).with(8),
            p(&WEIGHT_BENCH, [0, -1], [0.556, 2.234], 0.).drop(5),
            p(&ZZ_PLANT, [-1, -1], [0.788, 3.013], 90.).drop(1).least([6., 7.]),
            p(&YOGA_MAT, [-1, -1], [1.139, 1.705], 0.).drop(1),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, 1], [0., -2.6], 0.).ceiling().drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 12000.).of(11),
            l([0, 0], [0., 0.], 2.05, [255, 213, 164], 10., 9000.).of(12).second(),
        ] },
    ],
    // light_marble
    [
        Set { least: [5., 4.], parts: &[
            p(&DOOR_INT_VI08_CLOSET, [0, 1], [0., -0.169], 0.).hung(Panel, Feature, 1., 0.097).drop(6),
            p(&TREADMILL, [-1, 1], [0.886, -1.471], 0.),
            p(&EXERCISE_BIKE, [-1, 1], [1.905, -1.178], 0.).drop(4),
            p(&RUBBER_MAT, [0, 1], [0.666, -1.351], 90.).rug(1.).drop(3),
            p(&WEIGHT_BENCH, [0, 1], [0.626, -1.366], 0.).drop(5),
            p(&WEIGHT_RACK, [1, 1], [-0.587, -1.533], -90.).drop(5),
            p(&PHILODENDRON, [-1, 1], [0.703, -2.993], 90.).drop(1).least([5., 6.]),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, 1], [0., -2.], 0.).ceiling().sized(0.62).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 12000.).of(7),
        ] },
        Set { least: [6., 6.], parts: &[
            p(&DOOR_INT_VI08_CLOSET, [0, 1], [-1.36, -0.169], 0.).hung(Panel, Feature, 1., 0.097).drop(7),
            p(&DOOR_INT_VI08_CLOSET, [0, 1], [1.36, -0.169], 0.).hung(Panel, Feature, 1., 0.097).drop(3),
            p(&TREADMILL, [0, 1], [-2.1, -1.521], 0.),
            p(&EXERCISE_BIKE, [0, 1], [-1.046, -1.228], 0.).drop(5),
            p(&RUBBER_MAT, [0, 1], [1.609, -1.622], 90.).rug(1.28).drop(2).with(5),
            p(&POWER_RACK, [0, 1], [1.55, -1.65], 0.).drop(6),
            p(&WEIGHT_RACK, [1, -1], [-0.587, 2.103], -90.).drop(5),
            p(&RUBBER_MAT, [0, -1], [0.596, 2.249], 90.).rug(1.).drop(2).with(8),
            p(&WEIGHT_BENCH, [0, -1], [0.556, 2.234], 0.).drop(5),
            p(&PHILODENDRON, [-1, -1], [0.703, 2.995], 90.).drop(1).least([6., 7.]),
            p(&YOGA_MAT, [-1, -1], [1.139, 1.705], 0.).drop(1),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, 1], [0., -2.6], 0.).ceiling().sized(0.62).drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 12000.).of(11),
            l([0, 0], [0., 0.], 2.05, [255, 232, 205], 10., 9000.).of(12).second(),
        ] },
    ],
    // dark_club
    [
        Set { least: [5., 4.], parts: &[
            p(&DOOR_INT_VI08_CLOSET, [0, 1], [0., -0.169], 0.).hung(Panel, Feature, 1., 0.097).drop(6),
            p(&TREADMILL, [-1, 1], [0.886, -1.471], 0.),
            p(&EXERCISE_BIKE, [-1, 1], [1.905, -1.178], 0.).drop(4),
            p(&RUBBER_MAT, [0, 1], [0.666, -1.351], 90.).rug(1.).drop(3),
            p(&WEIGHT_BENCH, [0, 1], [0.626, -1.366], 0.).drop(5),
            p(&WEIGHT_RACK, [1, 1], [-0.587, -1.533], -90.).drop(5),
            p(&SNAKE_PLANT, [-1, 1], [0.595, -2.871], 90.).drop(1).least([5., 6.]),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, 1], [-0.002, -2.], 0.).ceiling().sized(0.8).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 12000.).of(7),
        ] },
        Set { least: [6., 6.], parts: &[
            p(&DOOR_INT_VI08_CLOSET, [0, 1], [-1.36, -0.169], 0.).hung(Panel, Feature, 1., 0.097).drop(7),
            p(&DOOR_INT_VI08_CLOSET, [0, 1], [1.36, -0.169], 0.).hung(Panel, Feature, 1., 0.097).drop(3),
            p(&TREADMILL, [0, 1], [-2.1, -1.521], 0.),
            p(&EXERCISE_BIKE, [0, 1], [-1.046, -1.228], 0.).drop(5),
            p(&RUBBER_MAT, [0, 1], [1.609, -1.622], 90.).rug(1.28).drop(2).with(5),
            p(&POWER_RACK, [0, 1], [1.55, -1.65], 0.).drop(6),
            p(&WEIGHT_RACK, [1, -1], [-0.587, 2.103], -90.).drop(5),
            p(&RUBBER_MAT, [0, -1], [0.596, 2.249], 90.).rug(1.).drop(2).with(8),
            p(&WEIGHT_BENCH, [0, -1], [0.556, 2.234], 0.).drop(5),
            p(&SNAKE_PLANT, [-1, -1], [0.595, 3.256], 90.).drop(1).least([6., 7.]),
            p(&YOGA_MAT, [-1, -1], [1.139, 1.705], 0.).drop(1),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, 1], [-0.002, -2.6], 0.).ceiling().sized(0.8).drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 12000.).of(11),
            l([0, 0], [0., 0.], 2.05, [255, 207, 154], 10., 9000.).of(12).second(),
        ] },
    ],
    // classic
    [
        Set { least: [5., 4.], parts: &[
            p(&DOOR_INT_VI08_CLOSET, [0, 1], [0., -0.169], 0.).hung(Panel, Feature, 1., 0.097).drop(6),
            p(&TREADMILL, [-1, 1], [0.886, -1.471], 0.),
            p(&EXERCISE_BIKE, [-1, 1], [1.905, -1.178], 0.).drop(4),
            p(&RUBBER_MAT, [0, 1], [0.666, -1.351], 90.).rug(1.).drop(3),
            p(&WEIGHT_BENCH, [0, 1], [0.626, -1.366], 0.).drop(5),
            p(&WEIGHT_RACK, [1, 1], [-0.587, -1.533], -90.).drop(5),
            p(&ZZ_PLANT, [-1, 1], [0.788, -3.066], 90.).drop(1).least([5., 6.]),
            p(&LIGHT_CHANDELIER_01A, [0, 1], [-0.001, -1.999], 0.).ceiling().sized(0.9).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 12000.).of(7),
        ] },
        Set { least: [6., 6.], parts: &[
            p(&DOOR_INT_VI08_CLOSET, [0, 1], [-1.36, -0.169], 0.).hung(Panel, Feature, 1., 0.097).drop(7),
            p(&DOOR_INT_VI08_CLOSET, [0, 1], [1.36, -0.169], 0.).hung(Panel, Feature, 1., 0.097).drop(3),
            p(&TREADMILL, [0, 1], [-2.1, -1.521], 0.),
            p(&EXERCISE_BIKE, [0, 1], [-1.046, -1.228], 0.).drop(5),
            p(&RUBBER_MAT, [0, 1], [1.609, -1.622], 90.).rug(1.28).drop(2).with(5),
            p(&POWER_RACK, [0, 1], [1.55, -1.65], 0.).drop(6),
            p(&WEIGHT_RACK, [1, -1], [-0.587, 2.103], -90.).drop(5),
            p(&RUBBER_MAT, [0, -1], [0.596, 2.249], 90.).rug(1.).drop(2).with(8),
            p(&WEIGHT_BENCH, [0, -1], [0.556, 2.234], 0.).drop(5),
            p(&ZZ_PLANT, [-1, -1], [0.788, 3.013], 90.).drop(1).least([6., 7.]),
            p(&YOGA_MAT, [-1, -1], [1.139, 1.705], 0.).drop(1),
            p(&LIGHT_CHANDELIER_01A, [0, 1], [-0.001, -2.599], 0.).ceiling().sized(0.9).drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 12000.).of(11),
            l([0, 0], [0., 0.], 2.05, [255, 222, 189], 10., 9000.).of(12).second(),
        ] },
    ],
];

static BAR: [[Set; 2]; 4] = [
    // warm_modern
    [
        Set { least: [5., 4.], parts: &[
            p(&BAR_SHELVING, [0, 1], [-0.004, -0.202], 0.).drop(8).unit(),
            p(&SIDEBOARD_WOOD_02A, [0, 1], [0.001, -1.615], 0.).unit(),
            p(&STUDIO_STOOL, [0, 1], [-0.897, -2.46], 180.).drop(6).with(1).unit(),
            p(&STUDIO_STOOL, [0, 1], [0.003, -2.46], 180.).with(1).unit(),
            p(&STUDIO_STOOL, [0, 1], [0.903, -2.46], 180.).drop(6).with(1).unit(),
            p(&WINE_BOTTLE_SET, [0, 1], [-0.001, -0.359], 0.).sized(0.8).up(1.363).drop(5).inside(0).unit(),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [0., -1.886], 0.).ceiling().sized(0.8).drop(LAMP).with(1).unit(),
            p(&BAR_FRIDGE, [0, 1], [0., -0.222], 0.).drop(8).instead(),
            p(&HOTEL_CABINET, [0, 1], [0., -1.671], 0.).instead(),
            p(&STUDIO_STOOL, [0, 1], [-0.657, -2.31], 180.).drop(6).with(8).instead(),
            p(&STUDIO_STOOL, [0, 1], [0.003, -2.31], 180.).with(8).instead(),
            p(&STUDIO_STOOL, [0, 1], [0.663, -2.31], 180.).drop(6).with(8).instead(),
            p(&WINE_BOTTLE_SET, [0, 1], [-0.002, -0.419], 0.).up(0.8501).drop(5).with(7).instead(),
            p(&WINE_RACK, [0, 1], [-1.04, -0.227], 0.).drop(3).least([6., 4.]).instead(),
            p(&WINE_RACK, [0, 1], [1.04, -0.227], 0.).drop(3).least([6., 4.]).instead(),
            p(&DOOR_INT_VI08_CLOSET, [0, 1], [0., -0.164], 0.).hung(Panel, Feature, 0.6, 1.348).drop(2).instead(),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [0., -1.671], 0.).ceiling().sized(0.8).drop(LAMP).with(8).instead(),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 12000.).of(6),
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 12000.).of(16),
        ] },
        Set { least: [6., 5.], parts: &[
            p(&BAR_SHELVING, [0, 1], [-0.004, -0.202], 0.).drop(8).unit(),
            p(&SIDEBOARD_WOOD_02A, [0, 1], [0.001, -1.845], 0.).unit(),
            p(&STUDIO_STOOL, [0, 1], [-0.897, -2.69], 180.).drop(6).with(1).unit(),
            p(&STUDIO_STOOL, [0, 1], [0.003, -2.69], 180.).with(1).unit(),
            p(&STUDIO_STOOL, [0, 1], [0.903, -2.69], 180.).drop(6).with(1).unit(),
            p(&WINE_BOTTLE_SET, [0, 1], [-0.991, -0.359], 0.).sized(0.8).up(1.37).drop(5).inside(0).unit(),
            p(&WINE_BOTTLE_SET, [0, 1], [0.989, -0.359], 0.).sized(0.8).up(1.37).drop(5).inside(0).unit(),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [-0.75, -2.116], 0.).ceiling().sized(0.8).drop(LAMP).with(1).twin(8).unit(),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [0.75, -2.116], 0.).ceiling().sized(0.8).drop(LAMP).with(1).twin(7).unit(),
            p(&BAR_FRIDGE, [0, 1], [0., -0.222], 0.).drop(8).instead(),
            p(&HOTEL_CABINET, [0, 1], [0., -1.851], 0.).instead(),
            p(&STUDIO_STOOL, [0, 1], [-0.657, -2.49], 180.).drop(6).with(10).instead(),
            p(&STUDIO_STOOL, [0, 1], [0.003, -2.49], 180.).with(10).instead(),
            p(&STUDIO_STOOL, [0, 1], [0.663, -2.49], 180.).drop(6).with(10).instead(),
            p(&WINE_BOTTLE_SET, [0, 1], [-0.002, -0.419], 0.).up(0.8501).drop(5).with(9).instead(),
            p(&WINE_RACK, [0, 1], [-1.04, -0.227], 0.).drop(4).instead(),
            p(&WINE_RACK, [0, 1], [1.04, -0.227], 0.).drop(4).instead(),
            p(&DOOR_INT_VI08_CLOSET, [0, 1], [0., -0.164], 0.).hung(Panel, Feature, 0.6, 1.348).drop(3).instead(),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [-0.72, -1.851], 0.).ceiling().sized(0.8).drop(LAMP).with(10).twin(19).instead(),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [0.72, -1.851], 0.).ceiling().sized(0.8).drop(LAMP).with(10).twin(18).instead(),
            p(&GLOBE_BAR, [-1, 0], [0.69, -0.2], 90.).round().drop(2),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 6000.).of(7),
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 6000.).of(8),
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 6000.).of(18),
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 6000.).of(19),
        ] },
    ],
    // light_marble
    [
        Set { least: [5., 4.], parts: &[
            p(&BAR_SHELVING, [0, 1], [-0.004, -0.202], 0.).drop(8).unit(),
            p(&SIDEBOARD_WOOD_02A, [0, 1], [0.001, -1.615], 0.).unit(),
            p(&STUDIO_STOOL, [0, 1], [-0.897, -2.46], 180.).drop(6).with(1).unit(),
            p(&STUDIO_STOOL, [0, 1], [0.003, -2.46], 180.).with(1).unit(),
            p(&STUDIO_STOOL, [0, 1], [0.903, -2.46], 180.).drop(6).with(1).unit(),
            p(&WINE_BOTTLE_SET, [0, 1], [-0.001, -0.359], 0.).sized(0.8).up(1.363).drop(5).inside(0).unit(),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [0., -1.886], 0.).ceiling().sized(0.8).drop(LAMP).with(1).unit(),
            p(&BAR_FRIDGE, [0, 1], [0., -0.222], 0.).drop(8).instead(),
            p(&HOTEL_CABINET, [0, 1], [0., -1.671], 0.).instead(),
            p(&STUDIO_STOOL, [0, 1], [-0.657, -2.31], 180.).drop(6).with(8).instead(),
            p(&STUDIO_STOOL, [0, 1], [0.003, -2.31], 180.).with(8).instead(),
            p(&STUDIO_STOOL, [0, 1], [0.663, -2.31], 180.).drop(6).with(8).instead(),
            p(&WINE_BOTTLE_SET, [0, 1], [-0.002, -0.419], 0.).up(0.8501).drop(5).with(7).instead(),
            p(&WINE_RACK, [0, 1], [-1.04, -0.227], 0.).drop(3).least([6., 4.]).instead(),
            p(&WINE_RACK, [0, 1], [1.04, -0.227], 0.).drop(3).least([6., 4.]).instead(),
            p(&DOOR_INT_VI08_CLOSET, [0, 1], [0., -0.164], 0.).hung(Panel, Feature, 0.6, 1.348).drop(2).instead(),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [0., -1.671], 0.).ceiling().sized(0.8).drop(LAMP).with(8).instead(),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 12000.).of(6),
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 12000.).of(16),
        ] },
        Set { least: [6., 5.], parts: &[
            p(&BAR_SHELVING, [0, 1], [-0.004, -0.202], 0.).drop(8).unit(),
            p(&SIDEBOARD_WOOD_02A, [0, 1], [0.001, -1.845], 0.).unit(),
            p(&STUDIO_STOOL, [0, 1], [-0.897, -2.69], 180.).drop(6).with(1).unit(),
            p(&STUDIO_STOOL, [0, 1], [0.003, -2.69], 180.).with(1).unit(),
            p(&STUDIO_STOOL, [0, 1], [0.903, -2.69], 180.).drop(6).with(1).unit(),
            p(&WINE_BOTTLE_SET, [0, 1], [-0.991, -0.359], 0.).sized(0.8).up(1.37).drop(5).inside(0).unit(),
            p(&WINE_BOTTLE_SET, [0, 1], [0.989, -0.359], 0.).sized(0.8).up(1.37).drop(5).inside(0).unit(),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [-0.75, -2.116], 0.).ceiling().sized(0.8).drop(LAMP).with(1).twin(8).unit(),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [0.75, -2.116], 0.).ceiling().sized(0.8).drop(LAMP).with(1).twin(7).unit(),
            p(&BAR_FRIDGE, [0, 1], [0., -0.222], 0.).drop(8).instead(),
            p(&HOTEL_CABINET, [0, 1], [0., -1.851], 0.).instead(),
            p(&STUDIO_STOOL, [0, 1], [-0.657, -2.49], 180.).drop(6).with(10).instead(),
            p(&STUDIO_STOOL, [0, 1], [0.003, -2.49], 180.).with(10).instead(),
            p(&STUDIO_STOOL, [0, 1], [0.663, -2.49], 180.).drop(6).with(10).instead(),
            p(&WINE_BOTTLE_SET, [0, 1], [-0.002, -0.419], 0.).up(0.8501).drop(5).with(9).instead(),
            p(&WINE_RACK, [0, 1], [-1.04, -0.227], 0.).drop(4).instead(),
            p(&WINE_RACK, [0, 1], [1.04, -0.227], 0.).drop(4).instead(),
            p(&DOOR_INT_VI08_CLOSET, [0, 1], [0., -0.164], 0.).hung(Panel, Feature, 0.6, 1.348).drop(3).instead(),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [-0.72, -1.851], 0.).ceiling().sized(0.8).drop(LAMP).with(10).twin(19).instead(),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [0.72, -1.851], 0.).ceiling().sized(0.8).drop(LAMP).with(10).twin(18).instead(),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 6000.).of(7),
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 6000.).of(8),
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 6000.).of(18),
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 6000.).of(19),
        ] },
    ],
    // dark_club
    [
        Set { least: [5., 4.], parts: &[
            p(&BAR_SHELVING, [0, 1], [-0.004, -0.202], 0.).drop(8).unit(),
            p(&SIDEBOARD_WOOD_02A, [0, 1], [0.001, -1.615], 0.).unit(),
            p(&STUDIO_STOOL, [0, 1], [-0.897, -2.46], 180.).drop(6).with(1).unit(),
            p(&STUDIO_STOOL, [0, 1], [0.003, -2.46], 180.).with(1).unit(),
            p(&STUDIO_STOOL, [0, 1], [0.903, -2.46], 180.).drop(6).with(1).unit(),
            p(&WINE_BOTTLE_SET, [0, 1], [-0.001, -0.359], 0.).sized(0.8).up(1.363).drop(5).inside(0).unit(),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [0., -1.886], 0.).ceiling().sized(0.8).drop(LAMP).with(1).unit(),
            p(&BAR_FRIDGE, [0, 1], [0., -0.222], 0.).drop(8).instead(),
            p(&HOTEL_CABINET, [0, 1], [0., -1.671], 0.).instead(),
            p(&STUDIO_STOOL, [0, 1], [-0.657, -2.31], 180.).drop(6).with(8).instead(),
            p(&STUDIO_STOOL, [0, 1], [0.003, -2.31], 180.).with(8).instead(),
            p(&STUDIO_STOOL, [0, 1], [0.663, -2.31], 180.).drop(6).with(8).instead(),
            p(&WINE_BOTTLE_SET, [0, 1], [-0.002, -0.419], 0.).up(0.8501).drop(5).with(7).instead(),
            p(&WINE_RACK, [0, 1], [-1.04, -0.227], 0.).drop(3).least([6., 4.]).instead(),
            p(&WINE_RACK, [0, 1], [1.04, -0.227], 0.).drop(3).least([6., 4.]).instead(),
            p(&DOOR_INT_VI08_CLOSET, [0, 1], [0., -0.164], 0.).hung(Panel, Feature, 0.6, 1.348).drop(2).instead(),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [0., -1.671], 0.).ceiling().sized(0.8).drop(LAMP).with(8).instead(),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 12000.).of(6),
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 12000.).of(16),
        ] },
        Set { least: [6., 5.], parts: &[
            p(&BAR_SHELVING, [0, 1], [-0.004, -0.202], 0.).drop(8).unit(),
            p(&SIDEBOARD_WOOD_02A, [0, 1], [0.001, -1.845], 0.).unit(),
            p(&STUDIO_STOOL, [0, 1], [-0.897, -2.69], 180.).drop(6).with(1).unit(),
            p(&STUDIO_STOOL, [0, 1], [0.003, -2.69], 180.).with(1).unit(),
            p(&STUDIO_STOOL, [0, 1], [0.903, -2.69], 180.).drop(6).with(1).unit(),
            p(&WINE_BOTTLE_SET, [0, 1], [-0.991, -0.359], 0.).sized(0.8).up(1.37).drop(5).inside(0).unit(),
            p(&WINE_BOTTLE_SET, [0, 1], [0.989, -0.359], 0.).sized(0.8).up(1.37).drop(5).inside(0).unit(),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [-0.75, -2.116], 0.).ceiling().sized(0.8).drop(LAMP).with(1).twin(8).unit(),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [0.75, -2.116], 0.).ceiling().sized(0.8).drop(LAMP).with(1).twin(7).unit(),
            p(&BAR_FRIDGE, [0, 1], [0., -0.222], 0.).drop(8).instead(),
            p(&HOTEL_CABINET, [0, 1], [0., -1.851], 0.).instead(),
            p(&STUDIO_STOOL, [0, 1], [-0.657, -2.49], 180.).drop(6).with(10).instead(),
            p(&STUDIO_STOOL, [0, 1], [0.003, -2.49], 180.).with(10).instead(),
            p(&STUDIO_STOOL, [0, 1], [0.663, -2.49], 180.).drop(6).with(10).instead(),
            p(&WINE_BOTTLE_SET, [0, 1], [-0.002, -0.419], 0.).up(0.8501).drop(5).with(9).instead(),
            p(&WINE_RACK, [0, 1], [-1.04, -0.227], 0.).drop(4).instead(),
            p(&WINE_RACK, [0, 1], [1.04, -0.227], 0.).drop(4).instead(),
            p(&DOOR_INT_VI08_CLOSET, [0, 1], [0., -0.164], 0.).hung(Panel, Feature, 0.6, 1.348).drop(3).instead(),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [-0.72, -1.851], 0.).ceiling().sized(0.8).drop(LAMP).with(10).twin(19).instead(),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [0.72, -1.851], 0.).ceiling().sized(0.8).drop(LAMP).with(10).twin(18).instead(),
            p(&GLOBE_BAR, [-1, 0], [0.69, -0.2], 90.).round().drop(2),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 6000.).of(7),
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 6000.).of(8),
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 6000.).of(18),
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 6000.).of(19),
        ] },
    ],
    // classic
    [
        Set { least: [5., 4.], parts: &[
            p(&BAR_SHELVING, [0, 1], [-0.004, -0.202], 0.).drop(8).unit(),
            p(&SIDEBOARD_WOOD_02A, [0, 1], [0.001, -1.615], 0.).unit(),
            p(&STUDIO_STOOL, [0, 1], [-0.897, -2.46], 180.).drop(6).with(1).unit(),
            p(&STUDIO_STOOL, [0, 1], [0.003, -2.46], 180.).with(1).unit(),
            p(&STUDIO_STOOL, [0, 1], [0.903, -2.46], 180.).drop(6).with(1).unit(),
            p(&WINE_BOTTLE_SET, [0, 1], [-0.001, -0.359], 0.).sized(0.8).up(1.363).drop(5).inside(0).unit(),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [0., -1.886], 0.).ceiling().sized(0.8).drop(LAMP).with(1).unit(),
            p(&BAR_FRIDGE, [0, 1], [0., -0.222], 0.).drop(8).instead(),
            p(&GILDED_CONSOLE, [0, 1], [0., -1.743], 0.).instead(),
            p(&STUDIO_STOOL, [0, 1], [-0.657, -2.455], 180.).drop(6).with(8).instead(),
            p(&STUDIO_STOOL, [0, 1], [0.003, -2.455], 180.).with(8).instead(),
            p(&STUDIO_STOOL, [0, 1], [0.663, -2.455], 180.).drop(6).with(8).instead(),
            p(&WINE_BOTTLE_SET, [0, 1], [-0.002, -0.419], 0.).up(0.8501).drop(5).with(7).instead(),
            p(&WINE_RACK, [0, 1], [-1.04, -0.227], 0.).drop(3).least([6., 4.]).instead(),
            p(&WINE_RACK, [0, 1], [1.04, -0.227], 0.).drop(3).least([6., 4.]).instead(),
            p(&DOOR_INT_VI08_CLOSET, [0, 1], [0., -0.164], 0.).hung(Panel, Feature, 0.6, 1.348).drop(2).instead(),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [0., -1.743], 0.).ceiling().sized(0.8).drop(LAMP).with(8).instead(),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 12000.).of(6),
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 12000.).of(16),
        ] },
        Set { least: [6., 5.], parts: &[
            p(&BAR_SHELVING, [0, 1], [-0.004, -0.202], 0.).drop(8).unit(),
            p(&SIDEBOARD_WOOD_02A, [0, 1], [0.001, -1.845], 0.).unit(),
            p(&STUDIO_STOOL, [0, 1], [-0.897, -2.69], 180.).drop(6).with(1).unit(),
            p(&STUDIO_STOOL, [0, 1], [0.003, -2.69], 180.).with(1).unit(),
            p(&STUDIO_STOOL, [0, 1], [0.903, -2.69], 180.).drop(6).with(1).unit(),
            p(&WINE_BOTTLE_SET, [0, 1], [-0.991, -0.359], 0.).sized(0.8).up(1.37).drop(5).inside(0).unit(),
            p(&WINE_BOTTLE_SET, [0, 1], [0.989, -0.359], 0.).sized(0.8).up(1.37).drop(5).inside(0).unit(),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [-0.75, -2.116], 0.).ceiling().sized(0.8).drop(LAMP).with(1).twin(8).unit(),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [0.75, -2.116], 0.).ceiling().sized(0.8).drop(LAMP).with(1).twin(7).unit(),
            p(&BAR_FRIDGE, [0, 1], [0., -0.222], 0.).drop(8).instead(),
            p(&GILDED_CONSOLE, [0, 1], [0., -1.923], 0.).instead(),
            p(&STUDIO_STOOL, [0, 1], [-0.657, -2.635], 180.).drop(6).with(10).instead(),
            p(&STUDIO_STOOL, [0, 1], [0.003, -2.635], 180.).with(10).instead(),
            p(&STUDIO_STOOL, [0, 1], [0.663, -2.635], 180.).drop(6).with(10).instead(),
            p(&WINE_BOTTLE_SET, [0, 1], [-0.002, -0.419], 0.).up(0.8501).drop(5).with(9).instead(),
            p(&WINE_RACK, [0, 1], [-1.04, -0.227], 0.).drop(4).instead(),
            p(&WINE_RACK, [0, 1], [1.04, -0.227], 0.).drop(4).instead(),
            p(&DOOR_INT_VI08_CLOSET, [0, 1], [0., -0.164], 0.).hung(Panel, Feature, 0.6, 1.348).drop(3).instead(),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [-0.72, -1.923], 0.).ceiling().sized(0.8).drop(LAMP).with(10).twin(19).instead(),
            p(&LIGHT_PENDANT_DOME_01A, [0, 1], [0.72, -1.923], 0.).ceiling().sized(0.8).drop(LAMP).with(10).twin(18).instead(),
            p(&GLOBE_BAR, [-1, 0], [0.69, -0.2], 90.).round().drop(2),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 6000.).of(7),
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 6000.).of(8),
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 6000.).of(18),
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 6000.).of(19),
        ] },
    ],
];

static VAULT: [[Set; 2]; 4] = [
    // warm_modern
    [
        Set { least: [4., 4.], parts: &[
            p(&BAR_SHELVING, [0, 1], [-0.004, -0.202], 0.).drop(8).unit(),
            p(&WATCH_STAND, [0, 1], [0., -0.38], 0.).sized(1.5).up(1.37).drop(7).inside(0).unit(),
            p(&CHAMPIONSHIP_TROPHY, [0, 1], [-0.99, -0.38], 0.).sized(0.58).up(1.37).drop(5).inside(0).unit(),
            p(&CHAMPIONSHIP_TROPHY, [0, 1], [0.99, -0.38], 0.).sized(0.58).up(1.37).drop(5).inside(0).unit(),
            p(&NECKLACE_BUST, [0, 1], [0., -0.626], 0.).up(0.9).drop(4).inside(0).unit(),
            p(&SIDEBOARD_01A, [0, 1], [0.001, -0.542], 0.).instead(),
            p(&DISPLAY_CABINET, [-1, 1], [0.252, -1.8], 90.).instead(),
            p(&DISPLAY_CABINET, [1, 1], [-0.252, -1.8], -90.).drop(7).instead(),
            p(&NECKLACE_BUST, [0, 1], [0., -0.552], 0.).sized(1.3).up(0.8).drop(7).with(5).instead(),
            p(&CHAMPIONSHIP_TROPHY, [0, 1], [-0.65, -0.552], 0.).sized(0.58).up(0.8).drop(5).with(5).instead(),
            p(&CHAMPIONSHIP_TROPHY, [0, 1], [0.65, -0.552], 0.).sized(0.58).up(0.8).drop(5).with(5).instead(),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, 1], [0., -2.], 0.).ceiling().sized(0.8).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 12000.).of(11),
        ] },
        Set { least: [5., 5.], parts: &[
            p(&BAR_SHELVING, [0, 1], [-0.004, -0.202], 0.).drop(8).unit(),
            p(&WATCH_STAND, [0, 1], [0., -0.38], 0.).sized(1.5).up(1.37).drop(7).inside(0).unit(),
            p(&CHAMPIONSHIP_TROPHY, [0, 1], [-0.99, -0.38], 0.).sized(0.58).up(1.37).drop(5).inside(0).unit(),
            p(&CHAMPIONSHIP_TROPHY, [0, 1], [0.99, -0.38], 0.).sized(0.58).up(1.37).drop(5).inside(0).unit(),
            p(&SIDEBOARD_01A, [-1, 1], [0.517, -2.549], 90.).drop(4).unit(),
            p(&CHAMPIONSHIP_TROPHY, [-1, 1], [0.527, -2.55], 90.).up(0.8).drop(3).with(4).unit(),
            p(&SIDEBOARD_01A, [0, 1], [0.001, -0.542], 0.).instead(),
            p(&DISPLAY_CABINET, [-1, 1], [0.252, -1.8], 90.).instead(),
            p(&DISPLAY_CABINET, [1, 1], [-0.252, -1.8], -90.).drop(7).instead(),
            p(&WATCH_STAND, [0, 1], [0., -0.552], 0.).sized(1.5).up(0.8).drop(7).with(6).instead(),
            p(&CHAMPIONSHIP_TROPHY, [0, 1], [-0.65, -0.552], 0.).sized(0.58).up(0.8).drop(5).with(6).instead(),
            p(&CHAMPIONSHIP_TROPHY, [0, 1], [0.65, -0.552], 0.).sized(0.58).up(0.8).drop(5).with(6).instead(),
            p(&JEWELRY_COUNTER, [0, 1], [0., -2.25], 0.).drop(6),
            p(&NECKLACE_BUST, [0, 1], [0., -2.256], 0.).up(0.9102).drop(5).with(12),
            p(&RUG_08C, [0, 1], [0.001, -2.252], 0.).rug(0.85).drop(1),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, 1], [0., -2.25], 0.).ceiling().sized(0.8).drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 12000.).of(15),
            l([0, 0], [0., 0.], 2.05, [255, 213, 164], 10., 9000.).of(16).second(),
        ] },
    ],
    // light_marble
    [
        Set { least: [4., 4.], parts: &[
            p(&BAR_SHELVING, [0, 1], [-0.004, -0.202], 0.).drop(8).unit(),
            p(&WATCH_STAND, [0, 1], [0., -0.38], 0.).sized(1.5).up(1.37).drop(7).inside(0).unit(),
            p(&CHAMPIONSHIP_TROPHY, [0, 1], [-0.99, -0.38], 0.).sized(0.58).up(1.37).drop(5).inside(0).unit(),
            p(&CHAMPIONSHIP_TROPHY, [0, 1], [0.99, -0.38], 0.).sized(0.58).up(1.37).drop(5).inside(0).unit(),
            p(&NECKLACE_BUST, [0, 1], [0., -0.626], 0.).up(0.9).drop(4).inside(0).unit(),
            p(&SIDEBOARD_01A, [0, 1], [0.001, -0.542], 0.).instead(),
            p(&DISPLAY_CABINET, [-1, 1], [0.252, -1.8], 90.).instead(),
            p(&DISPLAY_CABINET, [1, 1], [-0.252, -1.8], -90.).drop(7).instead(),
            p(&NECKLACE_BUST, [0, 1], [0., -0.552], 0.).sized(1.3).up(0.8).drop(7).with(5).instead(),
            p(&CHAMPIONSHIP_TROPHY, [0, 1], [-0.65, -0.552], 0.).sized(0.58).up(0.8).drop(5).with(5).instead(),
            p(&CHAMPIONSHIP_TROPHY, [0, 1], [0.65, -0.552], 0.).sized(0.58).up(0.8).drop(5).with(5).instead(),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, 1], [0., -2.], 0.).ceiling().sized(0.496).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 12000.).of(11),
        ] },
        Set { least: [5., 5.], parts: &[
            p(&BAR_SHELVING, [0, 1], [-0.004, -0.202], 0.).drop(8).unit(),
            p(&WATCH_STAND, [0, 1], [0., -0.38], 0.).sized(1.5).up(1.37).drop(7).inside(0).unit(),
            p(&CHAMPIONSHIP_TROPHY, [0, 1], [-0.99, -0.38], 0.).sized(0.58).up(1.37).drop(5).inside(0).unit(),
            p(&CHAMPIONSHIP_TROPHY, [0, 1], [0.99, -0.38], 0.).sized(0.58).up(1.37).drop(5).inside(0).unit(),
            p(&SIDEBOARD_01A, [-1, 1], [0.517, -2.549], 90.).drop(4).unit(),
            p(&CHAMPIONSHIP_TROPHY, [-1, 1], [0.527, -2.55], 90.).up(0.8).drop(3).with(4).unit(),
            p(&SIDEBOARD_01A, [0, 1], [0.001, -0.542], 0.).instead(),
            p(&DISPLAY_CABINET, [-1, 1], [0.252, -1.8], 90.).instead(),
            p(&DISPLAY_CABINET, [1, 1], [-0.252, -1.8], -90.).drop(7).instead(),
            p(&WATCH_STAND, [0, 1], [0., -0.552], 0.).sized(1.5).up(0.8).drop(7).with(6).instead(),
            p(&CHAMPIONSHIP_TROPHY, [0, 1], [-0.65, -0.552], 0.).sized(0.58).up(0.8).drop(5).with(6).instead(),
            p(&CHAMPIONSHIP_TROPHY, [0, 1], [0.65, -0.552], 0.).sized(0.58).up(0.8).drop(5).with(6).instead(),
            p(&JEWELRY_COUNTER, [0, 1], [0., -2.25], 0.).drop(6),
            p(&NECKLACE_BUST, [0, 1], [0., -2.256], 0.).up(0.9102).drop(5).with(12),
            p(&RUG_07A, [0, 1], [-0.001, -2.255], 90.).rug(0.8).drop(1),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, 1], [0., -2.25], 0.).ceiling().sized(0.496).drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 12000.).of(15),
            l([0, 0], [0., 0.], 2.05, [255, 232, 205], 10., 9000.).of(16).second(),
        ] },
    ],
    // dark_club
    [
        Set { least: [4., 4.], parts: &[
            p(&BAR_SHELVING, [0, 1], [-0.004, -0.202], 0.).drop(8).unit(),
            p(&WATCH_STAND, [0, 1], [0., -0.38], 0.).sized(1.5).up(1.37).drop(7).inside(0).unit(),
            p(&CHAMPIONSHIP_TROPHY, [0, 1], [-0.99, -0.38], 0.).sized(0.58).up(1.37).drop(5).inside(0).unit(),
            p(&CHAMPIONSHIP_TROPHY, [0, 1], [0.99, -0.38], 0.).sized(0.58).up(1.37).drop(5).inside(0).unit(),
            p(&NECKLACE_BUST, [0, 1], [0., -0.626], 0.).up(0.9).drop(4).inside(0).unit(),
            p(&SIDEBOARD_01A, [0, 1], [0.001, -0.542], 0.).instead(),
            p(&DISPLAY_CABINET, [-1, 1], [0.252, -1.8], 90.).instead(),
            p(&DISPLAY_CABINET, [1, 1], [-0.252, -1.8], -90.).drop(7).instead(),
            p(&NECKLACE_BUST, [0, 1], [0., -0.552], 0.).sized(1.3).up(0.8).drop(7).with(5).instead(),
            p(&CHAMPIONSHIP_TROPHY, [0, 1], [-0.65, -0.552], 0.).sized(0.58).up(0.8).drop(5).with(5).instead(),
            p(&CHAMPIONSHIP_TROPHY, [0, 1], [0.65, -0.552], 0.).sized(0.58).up(0.8).drop(5).with(5).instead(),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, 1], [-0.001, -2.], 0.).ceiling().sized(0.64).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 12000.).of(11),
        ] },
        Set { least: [5., 5.], parts: &[
            p(&BAR_SHELVING, [0, 1], [-0.004, -0.202], 0.).drop(8).unit(),
            p(&WATCH_STAND, [0, 1], [0., -0.38], 0.).sized(1.5).up(1.37).drop(7).inside(0).unit(),
            p(&CHAMPIONSHIP_TROPHY, [0, 1], [-0.99, -0.38], 0.).sized(0.58).up(1.37).drop(5).inside(0).unit(),
            p(&CHAMPIONSHIP_TROPHY, [0, 1], [0.99, -0.38], 0.).sized(0.58).up(1.37).drop(5).inside(0).unit(),
            p(&SIDEBOARD_01A, [-1, 1], [0.517, -2.549], 90.).drop(4).unit(),
            p(&CHAMPIONSHIP_TROPHY, [-1, 1], [0.527, -2.55], 90.).up(0.8).drop(3).with(4).unit(),
            p(&SIDEBOARD_01A, [0, 1], [0.001, -0.542], 0.).instead(),
            p(&DISPLAY_CABINET, [-1, 1], [0.252, -1.8], 90.).instead(),
            p(&DISPLAY_CABINET, [1, 1], [-0.252, -1.8], -90.).drop(7).instead(),
            p(&WATCH_STAND, [0, 1], [0., -0.552], 0.).sized(1.5).up(0.8).drop(7).with(6).instead(),
            p(&CHAMPIONSHIP_TROPHY, [0, 1], [-0.65, -0.552], 0.).sized(0.58).up(0.8).drop(5).with(6).instead(),
            p(&CHAMPIONSHIP_TROPHY, [0, 1], [0.65, -0.552], 0.).sized(0.58).up(0.8).drop(5).with(6).instead(),
            p(&JEWELRY_COUNTER, [0, 1], [0., -2.25], 0.).drop(6),
            p(&NECKLACE_BUST, [0, 1], [0., -2.256], 0.).up(0.9102).drop(5).with(12),
            p(&RUG_04A, [0, 1], [0.001, -2.266], 90.).rug(0.55).drop(1),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, 1], [-0.001, -2.25], 0.).ceiling().sized(0.64).drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 12000.).of(15),
            l([0, 0], [0., 0.], 2.05, [255, 207, 154], 10., 9000.).of(16).second(),
        ] },
    ],
    // classic
    [
        Set { least: [4., 4.], parts: &[
            p(&GILDED_CONSOLE, [0, 1], [0., -0.643], 0.),
            p(&DISPLAY_CABINET, [-1, 1], [0.252, -1.8], 90.),
            p(&DISPLAY_CABINET, [1, 1], [-0.252, -1.8], -90.).drop(7),
            p(&NECKLACE_BUST, [0, 1], [0., -0.643], 0.).sized(1.3).up(0.956).drop(7).with(0),
            p(&CHAMPIONSHIP_TROPHY, [0, 1], [-0.65, -0.643], 0.).sized(0.58).up(0.956).drop(5).with(0),
            p(&CHAMPIONSHIP_TROPHY, [0, 1], [0.65, -0.643], 0.).sized(0.58).up(0.956).drop(5).with(0),
            p(&LIGHT_CHANDELIER_01A, [0, 1], [0., -1.999], 0.).ceiling().sized(0.72).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 12000.).of(6),
        ] },
        Set { least: [5., 5.], parts: &[
            p(&GILDED_CONSOLE, [0, 1], [0., -0.643], 0.),
            p(&DISPLAY_CABINET, [-1, 1], [0.252, -1.8], 90.),
            p(&DISPLAY_CABINET, [1, 1], [-0.252, -1.8], -90.).drop(7),
            p(&WATCH_STAND, [0, 1], [0., -0.643], 0.).sized(1.5).up(0.956).drop(7).with(0),
            p(&CHAMPIONSHIP_TROPHY, [0, 1], [-0.65, -0.643], 0.).sized(0.58).up(0.956).drop(5).with(0),
            p(&CHAMPIONSHIP_TROPHY, [0, 1], [0.65, -0.643], 0.).sized(0.58).up(0.956).drop(5).with(0),
            p(&JEWELRY_COUNTER, [0, 1], [0., -2.25], 0.).drop(6),
            p(&NECKLACE_BUST, [0, 1], [0., -2.256], 0.).up(0.9102).drop(5).with(6),
            p(&RUG_16A, [0, 1], [-0.002, -2.246], 90.).rug(0.72).drop(1),
            p(&LIGHT_CHANDELIER_01A, [0, 1], [0., -2.249], 0.).ceiling().sized(0.72).drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 12000.).of(9),
            l([0, 0], [0., 0.], 2.05, [255, 222, 189], 10., 9000.).of(10).second(),
        ] },
    ],
];

static EMPTY: [[Set; 2]; 4] = [
    // warm_modern
    [
        Set { least: [4., 4.], parts: &[
            p(&WALL_ART_L_01A, [0, 1], [0., -0.179], 0.).hung(Panel, Feature, 0.85, 0.963).gallery(),
            p(&MUSEUM_BENCH, [0, 1], [-0.101, -2.268], 180.).sized(0.9).drop(6),
            p(&ART_SCULPTURE, [-1, 1], [0.66, -0.49], 0.).drop(5),
            p(&VIP_LOUNGE_TABLE, [1, 1], [-0.58, -0.6], 0.).round().drop(4).twin(4),
            p(&BONSAI_TREE, [1, 1], [-0.616, -0.577], 0.).up(1.0523).drop(4).with(3).twin(3),
            p(&ZZ_PLANT, [1, 1], [-0.788, -1.373], -90.).drop(2),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, 1], [0., -2.27], 0.).ceiling().drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 12000.).of(6),
        ] },
        Set { least: [5., 5.], parts: &[
            p(&WALL_ART_L_01A, [0, 1], [0., -0.179], 0.).hung(Panel, Feature, 0.85, 0.963).gallery(),
            p(&MUSEUM_BENCH, [0, 1], [-0.101, -2.268], 180.).sized(0.9).drop(6),
            p(&ART_SCULPTURE, [-1, 1], [0.66, -0.49], 0.).drop(5),
            p(&VIP_LOUNGE_TABLE, [1, 1], [-0.58, -0.6], 0.).round().drop(4).twin(4),
            p(&BONSAI_TREE, [1, 1], [-0.616, -0.577], 0.).up(1.0523).drop(4).with(3).twin(3),
            p(&ZZ_PLANT, [1, 1], [-0.788, -1.373], -90.).drop(2),
            p(&LOUNGE_RUG, [0, 1], [-0.004, -2.27], 90.).rug(0.95).drop(3),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, 1], [0., -2.27], 0.).ceiling().drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 213, 164], 10., 12000.).of(7),
            l([0, 0], [0., 0.], 2.05, [255, 213, 164], 10., 9000.).of(8).second(),
        ] },
    ],
    // light_marble
    [
        Set { least: [4., 4.], parts: &[
            p(&WALL_ART_L_01B, [0, 1], [0., -0.18], 0.).hung(Panel, Feature, 0.85, 0.963).gallery(),
            p(&PARLOR_BENCH, [0, 1], [0., -2.269], 180.).sized(0.9).drop(6),
            p(&BIRD_STATUE, [-1, 1], [1.257, -0.446], 0.).drop(5),
            p(&VIP_LOUNGE_TABLE, [1, 1], [-0.58, -0.6], 0.).round().drop(4).twin(4),
            p(&POTTED_ORCHID, [1, 1], [-0.6, -0.598], 0.).up(1.0523).drop(4).with(3).twin(3),
            p(&PHILODENDRON, [1, 1], [-0.703, -1.355], -90.).drop(2),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, 1], [0., -2.27], 0.).ceiling().sized(0.62).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 12000.).of(6),
        ] },
        Set { least: [5., 5.], parts: &[
            p(&WALL_ART_L_01B, [0, 1], [0., -0.18], 0.).hung(Panel, Feature, 0.85, 0.963).gallery(),
            p(&PARLOR_BENCH, [0, 1], [0., -2.269], 180.).sized(0.9).drop(6),
            p(&BIRD_STATUE, [-1, 1], [1.257, -0.446], 0.).drop(5),
            p(&VIP_LOUNGE_TABLE, [1, 1], [-0.58, -0.6], 0.).round().drop(4).twin(4),
            p(&POTTED_ORCHID, [1, 1], [-0.6, -0.598], 0.).up(1.0523).drop(4).with(3).twin(3),
            p(&PHILODENDRON, [1, 1], [-0.703, -1.355], -90.).drop(2),
            p(&ARTISAN_RUG, [0, 1], [0., -2.27], 90.).rug(0.75).drop(3),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, 1], [0., -2.27], 0.).ceiling().sized(0.62).drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 232, 205], 10., 12000.).of(7),
            l([0, 0], [0., 0.], 2.05, [255, 232, 205], 10., 9000.).of(8).second(),
        ] },
    ],
    // dark_club
    [
        Set { least: [4., 4.], parts: &[
            p(&WALL_ART_L_02A, [0, 1], [0., -0.18], 0.).hung(Panel, Feature, 0.85, 1.054).gallery(),
            p(&MUSEUM_BENCH, [0, 1], [-0.101, -2.268], 180.).sized(0.9).drop(6),
            p(&ART_SCULPTURE, [-1, 1], [0.66, -0.49], 0.).drop(5),
            p(&VIP_LOUNGE_TABLE, [1, 1], [-0.58, -0.6], 0.).round().drop(4).twin(4),
            p(&MERMAID_STATUE, [1, 1], [-0.542, -0.6], 0.).sized(0.7).up(1.0523).drop(4).with(3).twin(3),
            p(&SNAKE_PLANT, [1, 1], [-0.595, -1.286], -90.).drop(2),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, 1], [-0.002, -2.27], 0.).ceiling().sized(0.8).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 12000.).of(6),
        ] },
        Set { least: [5., 5.], parts: &[
            p(&WALL_ART_L_02A, [0, 1], [0., -0.18], 0.).hung(Panel, Feature, 0.85, 1.054).gallery(),
            p(&MUSEUM_BENCH, [0, 1], [-0.101, -2.268], 180.).sized(0.9).drop(6),
            p(&ART_SCULPTURE, [-1, 1], [0.66, -0.49], 0.).drop(5),
            p(&VIP_LOUNGE_TABLE, [1, 1], [-0.58, -0.6], 0.).round().drop(4).twin(4),
            p(&MERMAID_STATUE, [1, 1], [-0.542, -0.6], 0.).sized(0.7).up(1.0523).drop(4).with(3).twin(3),
            p(&SNAKE_PLANT, [1, 1], [-0.595, -1.286], -90.).drop(2),
            p(&RUG_04A, [0, 1], [0.001, -2.294], 90.).rug(0.55).drop(3),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, 1], [-0.002, -2.27], 0.).ceiling().sized(0.8).drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 207, 154], 10., 12000.).of(7),
            l([0, 0], [0., 0.], 2.05, [255, 207, 154], 10., 9000.).of(8).second(),
        ] },
    ],
    // classic
    [
        Set { least: [4., 4.], parts: &[
            p(&WALL_ART_L_01A, [0, 1], [0., -0.179], 0.).hung(Panel, Feature, 0.85, 0.963).gallery(),
            p(&PARLOR_BENCH, [0, 1], [0., -2.269], 180.).sized(0.9).drop(6),
            p(&LION_STATUE, [-1, 1], [0.975, -1.12], 90.).drop(5),
            p(&VIP_LOUNGE_TABLE, [1, 1], [-0.58, -0.6], 0.).round().drop(4).twin(4),
            p(&BUD_VASE, [1, 1], [-0.581, -0.6], 0.).sized(0.7).up(1.0523).round().drop(4).with(3).twin(3),
            p(&ZZ_PLANT, [1, 1], [-0.788, -1.373], -90.).drop(2),
            p(&LIGHT_CHANDELIER_01A, [0, 1], [-0.001, -2.269], 0.).ceiling().sized(0.9).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 12000.).of(6),
        ] },
        Set { least: [5., 5.], parts: &[
            p(&WALL_ART_L_01A, [0, 1], [0., -0.179], 0.).hung(Panel, Feature, 0.85, 0.963).gallery(),
            p(&PARLOR_BENCH, [0, 1], [0., -2.269], 180.).sized(0.9).drop(6),
            p(&LION_STATUE, [-1, 1], [0.975, -1.12], 90.).drop(5),
            p(&VIP_LOUNGE_TABLE, [1, 1], [-0.58, -0.6], 0.).round().drop(4).twin(4),
            p(&BUD_VASE, [1, 1], [-0.581, -0.6], 0.).sized(0.7).up(1.0523).round().drop(4).with(3).twin(3),
            p(&ZZ_PLANT, [1, 1], [-0.788, -1.373], -90.).drop(2),
            p(&RUG_16A, [0, 1], [-0.002, -2.265], 90.).rug(0.7).drop(3),
            p(&LIGHT_CHANDELIER_01A, [0, 1], [-0.001, -2.269], 0.).ceiling().sized(0.9).drop(LAMP),
            p(&CEILING_SPOT, [0, -1], [0., 1.6], 0.).ceiling().drop(1).least([5.5, 5.5]),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.1, [255, 222, 189], 10., 12000.).of(7),
            l([0, 0], [0., 0.], 2.05, [255, 222, 189], 10., 9000.).of(8).second(),
        ] },
    ],
];

static AQUARIUM: [[Set; 2]; 4] = [
    // warm_modern
    [
        Set { least: [5., 6.], parts: &[
            p(&MODERN_CHAIR, [0, GLASS], [-1.407, -0.947], 125.),
            p(&MODERN_CHAIR, [0, GLASS], [1.407, -0.947], -125.).drop(7),
            p(&RUG_06A, [0, GLASS], [-0.014, -1.077], 90.).rug(0.56).drop(7),
            p(&TERMINAL_COFFEE_TABLE, [0, GLASS], [-0.001, -0.941], 0.).sized(0.93).drop(6),
            p(&CEILING_SPOT, [-1, -1], [1.3, 1.1], 0.).ceiling().drop(LAMP),
            p(&CEILING_SPOT, [1, -1], [-1.3, 1.1], 0.).ceiling().drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.05, [255, 213, 164], 8., 5000.).of(4),
            l([0, 0], [0., 0.], 2.05, [255, 213, 164], 8., 5000.).of(5),
        ] },
        Set { least: [6., 6.], parts: &[
            p(&MODERN_CHAIR, [0, GLASS], [-1.407, -0.947], 125.),
            p(&MODERN_CHAIR, [0, GLASS], [1.407, -0.947], -125.).drop(7),
            p(&RUG_06A, [0, GLASS], [-0.014, -1.077], 90.).rug(0.56).drop(7),
            p(&TERMINAL_COFFEE_TABLE, [0, GLASS], [-0.001, -0.941], 0.).sized(0.93).drop(6),
            p(&ZZ_PLANT, [-1, -1], [0.613, 0.691], 0.).drop(4),
            p(&CEILING_SPOT, [-1, -1], [1.3, 1.1], 0.).ceiling().drop(LAMP),
            p(&CEILING_SPOT, [1, -1], [-1.3, 1.1], 0.).ceiling().drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.05, [255, 213, 164], 8., 5000.).of(5),
            l([0, 0], [0., 0.], 2.05, [255, 213, 164], 8., 5000.).of(6),
        ] },
    ],
    // light_marble
    [
        Set { least: [5., 6.], parts: &[
            p(&PLAZA_SEAT, [0, GLASS], [-1.41, -0.788], 125.),
            p(&PLAZA_SEAT, [0, GLASS], [1.41, -0.788], -125.).drop(7),
            p(&RUG_04A, [0, GLASS], [0.001, -1.099], 90.).rug(0.62).drop(7),
            p(&BAY_COFFEE_TABLE, [0, GLASS], [-0.001, -0.781], 0.).sized(0.93).drop(6),
            p(&CEILING_SPOT, [-1, -1], [1.3, 1.1], 0.).ceiling().drop(LAMP),
            p(&CEILING_SPOT, [1, -1], [-1.3, 1.1], 0.).ceiling().drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.05, [255, 232, 205], 8., 5000.).of(4),
            l([0, 0], [0., 0.], 2.05, [255, 232, 205], 8., 5000.).of(5),
        ] },
        Set { least: [6., 6.], parts: &[
            p(&PLAZA_SEAT, [0, GLASS], [-1.41, -0.788], 125.),
            p(&PLAZA_SEAT, [0, GLASS], [1.41, -0.788], -125.).drop(7),
            p(&RUG_04A, [0, GLASS], [0.001, -1.099], 90.).rug(0.62).drop(7),
            p(&BAY_COFFEE_TABLE, [0, GLASS], [-0.001, -0.781], 0.).sized(0.93).drop(6),
            p(&PHILODENDRON, [-1, -1], [0.595, 0.704], 0.).drop(4),
            p(&CEILING_SPOT, [-1, -1], [1.3, 1.1], 0.).ceiling().drop(LAMP),
            p(&CEILING_SPOT, [1, -1], [-1.3, 1.1], 0.).ceiling().drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.05, [255, 232, 205], 8., 5000.).of(5),
            l([0, 0], [0., 0.], 2.05, [255, 232, 205], 8., 5000.).of(6),
        ] },
    ],
    // dark_club
    [
        Set { least: [5., 6.], parts: &[
            p(&CHAIR_ARM_05A, [0, GLASS], [-1.767, -1.121], 125.),
            p(&CHAIR_ARM_05A, [0, GLASS], [1.767, -1.121], -125.).drop(7),
            p(&RUG_16A, [0, GLASS], [-0.002, -1.074], 90.).rug(0.8).drop(7),
            p(&SQUARE_TABLE, [0, GLASS], [0., -0.864], 0.).sized(0.765).drop(6),
            p(&CEILING_SPOT, [-1, -1], [1.3, 1.1], 0.).ceiling().drop(LAMP),
            p(&CEILING_SPOT, [1, -1], [-1.3, 1.1], 0.).ceiling().drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.05, [255, 207, 154], 8., 5000.).of(4),
            l([0, 0], [0., 0.], 2.05, [255, 207, 154], 8., 5000.).of(5),
        ] },
        Set { least: [6., 6.], parts: &[
            p(&CHAIR_ARM_05A, [0, GLASS], [-1.767, -1.121], 125.),
            p(&CHAIR_ARM_05A, [0, GLASS], [1.767, -1.121], -125.).drop(7),
            p(&RUG_16A, [0, GLASS], [-0.002, -1.074], 90.).rug(0.8).drop(7),
            p(&SQUARE_TABLE, [0, GLASS], [0., -0.864], 0.).sized(0.765).drop(6),
            p(&SNAKE_PLANT, [-1, -1], [0.526, 0.586], 0.).drop(4),
            p(&CEILING_SPOT, [-1, -1], [1.3, 1.1], 0.).ceiling().drop(LAMP),
            p(&CEILING_SPOT, [1, -1], [-1.3, 1.1], 0.).ceiling().drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.05, [255, 207, 154], 8., 5000.).of(5),
            l([0, 0], [0., 0.], 2.05, [255, 207, 154], 8., 5000.).of(6),
        ] },
    ],
    // classic
    [
        Set { least: [5., 6.], parts: &[
            p(&DEN_ARMCHAIR, [0, GLASS], [-1.393, -0.883], 125.),
            p(&DEN_ARMCHAIR, [0, GLASS], [1.393, -0.883], -125.).drop(7),
            p(&RUG_RUNNER_02A, [0, GLASS], [-0.008, -1.078], 90.).rug(0.9).drop(7),
            p(&LOFT_COFFEE_TABLE, [0, GLASS], [-0.002, -0.886], 0.).sized(0.9).drop(6),
            p(&CEILING_SPOT, [-1, -1], [1.3, 1.1], 0.).ceiling().drop(LAMP),
            p(&CEILING_SPOT, [1, -1], [-1.3, 1.1], 0.).ceiling().drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.05, [255, 222, 189], 8., 5000.).of(4),
            l([0, 0], [0., 0.], 2.05, [255, 222, 189], 8., 5000.).of(5),
        ] },
        Set { least: [6., 6.], parts: &[
            p(&DEN_ARMCHAIR, [0, GLASS], [-1.393, -0.883], 125.),
            p(&DEN_ARMCHAIR, [0, GLASS], [1.393, -0.883], -125.).drop(7),
            p(&RUG_RUNNER_02A, [0, GLASS], [-0.008, -1.078], 90.).rug(0.9).drop(7),
            p(&LOFT_COFFEE_TABLE, [0, GLASS], [-0.002, -0.886], 0.).sized(0.9).drop(6),
            p(&PHILODENDRON, [-1, -1], [0.595, 0.704], 0.).drop(4),
            p(&CEILING_SPOT, [-1, -1], [1.3, 1.1], 0.).ceiling().drop(LAMP),
            p(&CEILING_SPOT, [1, -1], [-1.3, 1.1], 0.).ceiling().drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.05, [255, 222, 189], 8., 5000.).of(5),
            l([0, 0], [0., 0.], 2.05, [255, 222, 189], 8., 5000.).of(6),
        ] },
    ],
];

/// Before the case on its table. It is 3.2 m wide, so the small set has place in
/// a room of 4 m. The lamps hang 0.65 m behind the seats and at 2.35 m, where
/// nobody in these seats sees them in the glass. Two of them light the side
/// walls of a wide room and less of the glass than one in the middle.
static AQUARIUM_TABLE: [[Set; 2]; 4] = [
    // warm_modern
    [
        Set { least: [4., 5.], parts: &[
            p(&MODERN_CHAIR, [0, GLASS], [-1.207, -0.952], 125.),
            p(&MODERN_CHAIR, [0, GLASS], [1.207, -0.952], -125.).drop(7),
            p(&RUG_06A, [0, GLASS], [-0.013, -1.088], 90.).rug(0.53).drop(7),
            p(&TERMINAL_COFFEE_TABLE, [0, GLASS], [-0.001, -0.939], 0.).sized(0.93).drop(6),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, GLASS], [0., -1.59], 0.).ceiling().drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.4, [255, 213, 164], 10., 8000.).of(4),
            l([0, GLASS], [0., -1.75], 1.9, [255, 213, 164], 2.2, 1500.).spare(),
        ] },
        Set { least: [5.5, 6.], parts: &[
            p(&MODERN_CHAIR, [0, GLASS], [-1.407, -0.947], 125.),
            p(&MODERN_CHAIR, [0, GLASS], [1.407, -0.947], -125.).drop(7),
            p(&RUG_06A, [0, GLASS], [-0.014, -1.077], 90.).rug(0.56).drop(7),
            p(&TERMINAL_COFFEE_TABLE, [0, GLASS], [-0.001, -0.941], 0.).sized(0.93).drop(6),
            p(&ZZ_PLANT, [-1, -1], [0.613, 0.691], 0.).drop(4),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, GLASS], [-1.8, -1.59], 0.).ceiling().drop(LAMP).twin(6),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, GLASS], [1.8, -1.59], 0.).ceiling().drop(LAMP).twin(5),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.4, [255, 213, 164], 10., 8000.).of(5),
            l([0, 0], [0., 0.], 2.4, [255, 213, 164], 10., 8000.).of(6),
            l([0, GLASS], [0., -1.75], 1.9, [255, 213, 164], 2.2, 1500.).spare(),
        ] },
    ],
    // light_marble
    [
        Set { least: [4., 5.], parts: &[
            p(&PLAZA_SEAT, [0, GLASS], [-1.11, -0.797], 125.),
            p(&PLAZA_SEAT, [0, GLASS], [1.11, -0.797], -125.).drop(7),
            p(&RUG_04A, [0, GLASS], [0.001, -1.109], 90.).rug(0.62).drop(7),
            p(&BAY_COFFEE_TABLE, [0, GLASS], [0., -0.78], 0.).sized(0.7).drop(6),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, GLASS], [0., -1.59], 0.).ceiling().sized(0.55).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.4, [255, 232, 205], 10., 8000.).of(4),
            l([0, GLASS], [0., -1.75], 1.9, [255, 232, 205], 2.2, 1500.).spare(),
        ] },
        Set { least: [5.5, 6.], parts: &[
            p(&PLAZA_SEAT, [0, GLASS], [-1.41, -0.788], 125.),
            p(&PLAZA_SEAT, [0, GLASS], [1.41, -0.788], -125.).drop(7),
            p(&RUG_04A, [0, GLASS], [0.001, -1.099], 90.).rug(0.62).drop(7),
            p(&BAY_COFFEE_TABLE, [0, GLASS], [-0.001, -0.781], 0.).sized(0.93).drop(6),
            p(&PHILODENDRON, [-1, -1], [0.595, 0.704], 0.).drop(4),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, GLASS], [-1.8, -1.59], 0.).ceiling().sized(0.55).drop(LAMP).twin(6),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, GLASS], [1.8, -1.59], 0.).ceiling().sized(0.55).drop(LAMP).twin(5),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.4, [255, 232, 205], 10., 8000.).of(5),
            l([0, 0], [0., 0.], 2.4, [255, 232, 205], 10., 8000.).of(6),
            l([0, GLASS], [0., -1.75], 1.9, [255, 232, 205], 2.2, 1500.).spare(),
        ] },
    ],
    // dark_club
    [
        Set { least: [4., 5.], parts: &[
            p(&CHAIR_ARM_05A, [0, GLASS], [-1.537, -1.121], 125.),
            p(&CHAIR_ARM_05A, [0, GLASS], [1.537, -1.121], -125.).drop(7),
            p(&RUG_16A, [0, GLASS], [-0.002, -1.084], 90.).rug(0.8).drop(7),
            p(&SQUARE_TABLE, [0, GLASS], [0., -0.864], 0.).sized(0.765).drop(6),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, GLASS], [-0.002, -1.59], 0.).ceiling().sized(0.8).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.4, [255, 207, 154], 10., 8000.).of(4),
            l([0, GLASS], [0., -1.75], 1.9, [255, 207, 154], 2.2, 1500.).spare(),
        ] },
        Set { least: [5.5, 6.], parts: &[
            p(&CHAIR_ARM_05A, [0, GLASS], [-1.537, -1.121], 125.),
            p(&CHAIR_ARM_05A, [0, GLASS], [1.537, -1.121], -125.).drop(7),
            p(&RUG_16A, [0, GLASS], [-0.002, -1.074], 90.).rug(0.8).drop(7),
            p(&SQUARE_TABLE, [0, GLASS], [0., -0.864], 0.).sized(0.765).drop(6),
            p(&SNAKE_PLANT, [-1, -1], [0.526, 0.586], 0.).drop(4),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, GLASS], [-1.802, -1.59], 0.).ceiling().sized(0.7).drop(LAMP).twin(6),
            p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, GLASS], [1.798, -1.59], 0.).ceiling().sized(0.7).drop(LAMP).twin(5),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.4, [255, 207, 154], 10., 8000.).of(5),
            l([0, 0], [0., 0.], 2.4, [255, 207, 154], 10., 8000.).of(6),
            l([0, GLASS], [0., -1.75], 1.9, [255, 207, 154], 2.2, 1500.).spare(),
        ] },
    ],
    // classic
    [
        Set { least: [4., 5.], parts: &[
            p(&DEN_ARMCHAIR, [0, GLASS], [-1.183, -0.875], 125.),
            p(&DEN_ARMCHAIR, [0, GLASS], [1.183, -0.875], -125.).drop(7),
            p(&RUG_RUNNER_02A, [0, GLASS], [-0.007, -1.088], 90.).rug(0.8).drop(7),
            p(&LOFT_COFFEE_TABLE, [0, GLASS], [-0.002, -0.882], 0.).sized(0.9).drop(6),
            p(&LIGHT_CHANDELIER_01A, [0, GLASS], [0., -1.59], 0.).ceiling().sized(0.8).drop(LAMP),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.4, [255, 222, 189], 10., 8000.).of(4),
            l([0, GLASS], [0., -1.75], 1.9, [255, 222, 189], 2.2, 1500.).spare(),
        ] },
        Set { least: [5.5, 6.], parts: &[
            p(&DEN_ARMCHAIR, [0, GLASS], [-1.393, -0.883], 125.),
            p(&DEN_ARMCHAIR, [0, GLASS], [1.393, -0.883], -125.).drop(7),
            p(&RUG_RUNNER_02A, [0, GLASS], [-0.008, -1.078], 90.).rug(0.9).drop(7),
            p(&LOFT_COFFEE_TABLE, [0, GLASS], [-0.002, -0.886], 0.).sized(0.9).drop(6),
            p(&PHILODENDRON, [-1, -1], [0.595, 0.704], 0.).drop(4),
            p(&LIGHT_CHANDELIER_01A, [0, GLASS], [-1.8, -1.59], 0.).ceiling().sized(0.8).drop(LAMP).twin(6),
            p(&LIGHT_CHANDELIER_01A, [0, GLASS], [1.8, -1.59], 0.).ceiling().sized(0.8).drop(LAMP).twin(5),
        ], lamps: &[
            l([0, 0], [0., 0.], 2.4, [255, 222, 189], 10., 8000.).of(5),
            l([0, 0], [0., 0.], 2.4, [255, 222, 189], 10., 8000.).of(6),
            l([0, GLASS], [0., -1.75], 1.9, [255, 222, 189], 2.2, 1500.).spare(),
        ] },
    ],
];

static GROUP_ENTRY: [Set; 4] = [
    // warm_modern
    Set { least: [0., 0.], parts: &[
        p(&RUG_06A, [0, 0], [0.003, 0.015], 0.).rug(0.62),
    ], lamps: &[
    ] },
    // light_marble
    Set { least: [0., 0.], parts: &[
        p(&RUG_04A, [0, 0], [-0.022, -0.001], 0.).rug(0.7),
    ], lamps: &[
    ] },
    // dark_club
    Set { least: [0., 0.], parts: &[
        p(&RUG_16A, [0, 0], [0.007, 0.003], 0.).rug(0.9),
    ], lamps: &[
    ] },
    // classic
    Set { least: [0., 0.], parts: &[
        p(&RUG_RUNNER_02A, [0, 0], [0.002, 0.008], 0.).rug(0.9),
    ], lamps: &[
    ] },
];

static GROUP_GRAND: [Set; 4] = [
    // warm_modern
    Set { least: [0., 0.], parts: &[
        p(&SOFA_CURVED_BK04_01A, [0, 0], [0.173, 0.499], 0.),
        p(&TERMINAL_COFFEE_TABLE, [0, 0], [-0.001, 0.151], 0.).sized(1.1),
        p(&RUG_08A, [0, 0], [-0.011, 0.1], 0.).rug(1.2),
        p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, 0], [0., 0.15], 0.).ceiling().sized(1.2),
    ], lamps: &[
        l([0, 0], [0., 0.], 2.2, [255, 213, 164], 5.5, 11000.).of(3),
    ] },
    // light_marble
    Set { least: [0., 0.], parts: &[
        p(&SOFA_CURVED_BK04_01A, [0, 0], [0.173, 0.499], 0.),
        p(&BAY_COFFEE_TABLE, [0, 0], [-0.001, 0.15], 0.),
        p(&RUG_04A, [0, 0], [0.003, 0.059], 90.).rug(1.3),
        p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, 0], [0., 0.15], 0.).ceiling().sized(0.66),
    ], lamps: &[
        l([0, 0], [0., 0.], 2.2, [255, 232, 205], 5.5, 11000.).of(3),
    ] },
    // dark_club
    Set { least: [0., 0.], parts: &[
        p(&MODERN_SOFA, [0, 0], [-1.705, 0.], 90.),
        p(&MODERN_SOFA, [0, 0], [1.705, 0.], -90.),
        p(&SQUARE_TABLE, [0, 0], [0., 0.], 0.).sized(1.1),
        p(&RUG_08A, [0, 0], [-0.01, 0.4], 0.).rug(1.1),
        p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, 0], [-0.002, 0.15], 0.).ceiling(),
    ], lamps: &[
        l([0, 0], [0., 0.], 2.2, [255, 207, 154], 5.5, 11000.).of(4),
    ] },
    // classic
    Set { least: [0., 0.], parts: &[
        p(&CHAIR_ARM_04B, [0, 0], [-1.449, 0.009], 90.).sized(1.15),
        p(&CHAIR_ARM_04B, [0, 0], [1.449, -0.009], -90.).sized(1.15),
        p(&LOFT_COFFEE_TABLE, [0, 0], [-0.003, -0.002], 90.).sized(1.2),
        p(&RUG_16A, [0, 0], [-0.004, 0.49], 90.).rug(1.3),
        p(&LIGHT_CHANDELIER_01A, [0, 0], [-0.001, 0.151], 0.).ceiling(),
    ], lamps: &[
        l([0, 0], [0., 0.], 2.2, [255, 222, 189], 5.5, 11000.).of(4),
    ] },
];

static GROUP_ENDS: [Set; 4] = [
    // warm_modern
    Set { least: [0., 0.], parts: &[
        p(&POTTED_YUCCA, [0, 0], [-3.227, 1.734], 0.),
        p(&POTTED_YUCCA, [0, 0], [3.273, 1.734], 0.),
    ], lamps: &[
    ] },
    // light_marble
    Set { least: [0., 0.], parts: &[
        p(&ZZ_PLANT, [0, 0], [-3.187, 1.737], 0.),
        p(&ZZ_PLANT, [0, 0], [3.113, 1.737], 0.),
    ], lamps: &[
    ] },
    // dark_club
    Set { least: [0., 0.], parts: &[
        p(&CHAIR_ARM_05A, [0, 0], [-0.742, 2.548], 8.),
        p(&CHAIR_ARM_05A, [0, 0], [0.742, 2.548], -8.),
        p(&VEG_POT_LAUREL_LRG_04, [0, 0], [-2.747, 1.81], 0.),
        p(&VEG_POT_LAUREL_LRG_04, [0, 0], [2.753, 1.81], 0.),
    ], lamps: &[
    ] },
    // classic
    Set { least: [0., 0.], parts: &[
        p(&TUFTED_LISTENING_CHAIR, [0, 0], [-0.677, 1.913], 8.),
        p(&TUFTED_LISTENING_CHAIR, [0, 0], [0.687, 1.912], -8.),
        p(&VEG_POT_TOPIARY_LONG_SML_01, [0, 0], [-2.447, 1.562], 0.),
        p(&VEG_POT_TOPIARY_LONG_SML_01, [0, 0], [2.453, 1.562], 0.),
    ], lamps: &[
    ] },
];

static GROUP_LOUNGE: [Set; 4] = [
    // warm_modern
    Set { least: [0., 0.], parts: &[
        p(&STARTER_SOFA, [0, 0], [-1.797, 0.], 90.),
        p(&STARTER_SOFA, [0, 0], [1.797, 0.], -90.),
        p(&TABLE_COFFEE_20A, [0, 0], [0., 0.], 0.),
        p(&RUG_08A, [0, 0], [-0.007, 0.], 0.).rug(0.85),
        p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, 0], [0., 0.], 0.).ceiling().sized(1.2),
        p(&POTTED_YUCCA, [0, 0], [0.023, 1.674], 0.),
    ], lamps: &[
        l([0, 0], [0., 0.], 2.2, [255, 213, 164], 5.5, 11000.).of(4),
    ] },
    // light_marble
    Set { least: [0., 0.], parts: &[
        p(&CINEMA_SOFA, [0, 0], [-1.56, 0.001], 90.),
        p(&CINEMA_SOFA, [0, 0], [1.56, -0.001], -90.),
        p(&BAY_COFFEE_TABLE, [0, 0], [-0.001, 0.], 0.),
        p(&RUG_04A, [0, 0], [0.002, -0.032], 90.).rug(1.02),
        p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, 0], [0., 0.], 0.).ceiling().sized(0.66),
        p(&ZZ_PLANT, [0, 0], [-0.037, 1.677], 0.),
    ], lamps: &[
        l([0, 0], [0., 0.], 2.2, [255, 232, 205], 5.5, 11000.).of(4),
    ] },
    // dark_club
    Set { least: [0., 0.], parts: &[
        p(&HARBOR_ARMCHAIR, [0, 0], [-1.784, -0.001], 90.),
        p(&HARBOR_ARMCHAIR, [0, 0], [1.784, 0.001], -90.),
        p(&SQUARE_TABLE, [0, 0], [0., 0.], 0.),
        p(&RUG_08A, [0, 0], [-0.007, 0.], 0.).rug(0.85),
        p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, 0], [-0.002, 0.], 0.).ceiling(),
        p(&VEG_POT_LAUREL_LRG_04, [0, 0], [0.003, 1.667], 0.),
    ], lamps: &[
        l([0, 0], [0., 0.], 2.2, [255, 207, 154], 5.5, 11000.).of(4),
    ] },
    // classic
    Set { least: [0., 0.], parts: &[
        p(&SOFA_41A_2S, [0, 0], [-1.385, 0.], 90.),
        p(&SOFA_41A_2S, [0, 0], [1.385, 0.], -90.),
        p(&LOFT_COFFEE_TABLE, [0, 0], [-0.003, -0.002], 90.).sized(1.2),
        p(&RUG_16A, [0, 0], [-0.004, 0.01], 90.).rug(1.3),
        p(&LIGHT_CHANDELIER_01A, [0, 0], [-0.001, 0.001], 0.).ceiling(),
        p(&VEG_POT_TOPIARY_LONG_SML_01, [0, 0], [0.003, 1.731], 0.),
    ], lamps: &[
        l([0, 0], [0., 0.], 2.2, [255, 222, 189], 5.5, 11000.).of(4),
    ] },
];

static GROUP_CHAIRS: [Set; 4] = [
    // warm_modern
    Set { least: [0., 0.], parts: &[
        p(&MODERN_CHAIR, [0, 0], [-1.358, 0.], 90.),
        p(&MODERN_CHAIR, [0, 0], [1.358, 0.], -90.),
        p(&TERMINAL_COFFEE_TABLE, [0, 0], [-0.001, 0.001], 0.),
        p(&RUG_08A, [0, 0], [-0.006, 0.], 0.).rug(0.637),
        p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, 0], [0., 0.], 0.).ceiling().sized(1.2),
    ], lamps: &[
        l([0, 0], [0., 0.], 2.2, [255, 213, 164], 5.5, 11000.).of(4),
    ] },
    // light_marble
    Set { least: [0., 0.], parts: &[
        p(&PLAZA_SEAT, [0, 0], [-1.362, 0.], 90.),
        p(&PLAZA_SEAT, [0, 0], [1.362, 0.], -90.),
        p(&BAY_COFFEE_TABLE, [0, 0], [-0.001, 0.], 0.),
        p(&RUG_04A, [0, 0], [0.001, -0.024], 90.).rug(0.75),
        p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, 0], [0., 0.], 0.).ceiling().sized(0.66),
    ], lamps: &[
        l([0, 0], [0., 0.], 2.2, [255, 232, 205], 5.5, 11000.).of(4),
    ] },
    // dark_club
    Set { least: [0., 0.], parts: &[
        p(&CHAIR_ARM_05A, [0, 0], [-1.799, 0.], 90.),
        p(&CHAIR_ARM_05A, [0, 0], [1.799, 0.], -90.),
        p(&SQUARE_TABLE, [0, 0], [0., 0.], 0.).sized(0.85),
        p(&RUG_08A, [0, 0], [-0.006, 0.], 0.).rug(0.637),
        p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, 0], [-0.002, 0.], 0.).ceiling(),
    ], lamps: &[
        l([0, 0], [0., 0.], 2.2, [255, 207, 154], 5.5, 11000.).of(4),
    ] },
    // classic
    Set { least: [0., 0.], parts: &[
        p(&TUFTED_LISTENING_CHAIR, [0, 0], [-1.361, 0.005], 90.),
        p(&TUFTED_LISTENING_CHAIR, [0, 0], [1.361, -0.005], -90.),
        p(&LOFT_COFFEE_TABLE, [0, 0], [-0.002, 0.002], 0.),
        p(&RUG_16A, [0, 0], [-0.003, 0.007], 90.).rug(0.99),
        p(&LIGHT_CHANDELIER_01A, [0, 0], [-0.001, 0.001], 0.).ceiling(),
    ], lamps: &[
        l([0, 0], [0., 0.], 2.2, [255, 222, 189], 5.5, 11000.).of(4),
    ] },
];

static GROUP_CONSOLE: [Set; 4] = [
    // warm_modern
    Set { least: [0., 0.], parts: &[
        p(&SIDEBOARD_WOOD_02A, [0, 0], [0.001, -0.215], 0.),
        p(&BOX_SHADE_LAMP, [0, 0], [-1.183, -0.486], 0.).up(0.8999).with(0),
        p(&WALL_ART_L_01A, [0, 0], [0., -0.178], 0.).hung(Panel, Feature, 0.8, 1.145).gallery(),
    ], lamps: &[
        l([0, 0], [0., -0.4], 1.598, [255, 213, 164], 2.4, 1800.).of(1),
    ] },
    // light_marble
    Set { least: [0., 0.], parts: &[
        p(&SIDEBOARD_01A, [0, 0], [0.001, -0.521], 0.),
        p(&TABLE_LAMP, [0, 0], [-0.638, -0.517], 0.).up(0.8).with(0),
        p(&WALL_ART_L_01B, [0, 0], [0., -0.179], 0.).hung(Panel, Feature, 0.8, 1.145).gallery(),
    ], lamps: &[
        l([0, 0], [0., -0.4], 1.286, [255, 232, 205], 2.4, 1800.).of(1),
    ] },
    // dark_club
    Set { least: [0., 0.], parts: &[
        p(&SIDEBOARD_WOOD_03A, [0, 0], [0.003, -0.501], 0.),
        p(&CYLINDER_LAMP, [0, 0], [-1.083, -0.519], 0.).up(0.9072).with(0),
        p(&WALL_ART_L_02A, [0, 0], [0., -0.179], 0.).hung(Panel, Feature, 0.8, 1.231).gallery(),
    ], lamps: &[
        l([0, 0], [0., -0.4], 1.413, [255, 207, 154], 2.4, 1800.).of(1),
    ] },
    // classic
    Set { least: [0., 0.], parts: &[
        p(&GILDED_CONSOLE, [0, 0], [0., -0.623], 0.),
        p(&URN_LAMP, [0, 0], [-0.756, -0.622], 0.).up(0.956).with(0),
        p(&WALL_ART_L_01A, [0, 0], [0., -0.178], 0.).hung(Panel, Feature, 0.8, 1.145).gallery(),
        p(&PREFAB_AM_WALL_PILLAR_01, [0, 0], [-1.45, -0.474], 0.).sized(1.135).twin(4),
        p(&PREFAB_AM_WALL_PILLAR_01, [0, 0], [1.45, -0.474], 0.).sized(1.135).twin(3),
    ], lamps: &[
        l([0, 0], [0., -0.4], 1.648, [255, 222, 189], 2.4, 1800.).of(1),
    ] },
];

static GROUP_ART: [Set; 4] = [
    // warm_modern
    Set { least: [0., 0.], parts: &[
        p(&WALL_ART_L_01A, [0, 0], [0., -0.181], 0.).hung(Panel, Feature, 0.92, 0.76).gallery(),
    ], lamps: &[
    ] },
    // light_marble
    Set { least: [0., 0.], parts: &[
        p(&WALL_ART_L_01B, [0, 0], [0., -0.182], 0.).hung(Panel, Feature, 0.92, 0.76).gallery(),
    ], lamps: &[
    ] },
    // dark_club
    Set { least: [0., 0.], parts: &[
        p(&WALL_ART_L_02A, [0, 0], [0., -0.182], 0.).hung(Panel, Feature, 0.92, 0.858).gallery(),
    ], lamps: &[
    ] },
    // classic
    Set { least: [0., 0.], parts: &[
        p(&WALL_ART_L_01A, [0, 0], [0., -0.181], 0.).hung(Panel, Feature, 0.92, 0.76).gallery(),
    ], lamps: &[
    ] },
];

static GROUP_STATUE: [Set; 4] = [
    // warm_modern
    Set { least: [0., 0.], parts: &[
        p(&METAL_ROUND_SCULPTURE_01, [0, 0], [0., 0.], 0.),
        p(&RUG_08A, [0, 0], [-0.006, 0.], 0.).rug(0.637),
    ], lamps: &[
    ] },
    // light_marble
    Set { least: [0., 0.], parts: &[
        p(&STATUE_CLASSICAL_01A, [0, 0], [0.02, -0.002], 0.),
        p(&RUG_04A, [0, 0], [0.001, -0.024], 90.).rug(0.765),
    ], lamps: &[
    ] },
    // dark_club
    Set { least: [0., 0.], parts: &[
        p(&CLUB_NINE1NINE_STATUE_01A, [0, 0], [0., 0.], 0.),
        p(&RUG_08A, [0, 0], [-0.006, 0.], 0.).rug(0.637),
    ], lamps: &[
    ] },
    // classic
    Set { least: [0., 0.], parts: &[
        p(&STATUE_HORSE_01A, [0, 0], [0., 0.009], 0.),
        p(&RUG_16A, [0, 0], [-0.003, 0.007], 90.).rug(0.99),
    ], lamps: &[
    ] },
];

static GROUP_FIGURE: [Set; 4] = [
    // warm_modern
    Set { least: [0., 0.], parts: &[
        p(&ART_SCULPTURE, [0, 0], [0.06, 0.], 0.),
    ], lamps: &[
    ] },
    // light_marble
    Set { least: [0., 0.], parts: &[
        p(&ART_SCULPTURE, [0, 0], [0.06, 0.], 0.),
    ], lamps: &[
    ] },
    // dark_club
    Set { least: [0., 0.], parts: &[
        p(&ART_SCULPTURE, [0, 0], [0.06, 0.], 0.),
    ], lamps: &[
    ] },
    // classic
    Set { least: [0., 0.], parts: &[
        p(&STATUE_CLASSICAL_02A, [0, 0], [0.011, 0.09], 0.),
    ], lamps: &[
    ] },
];

static GROUP_PIANO: [Set; 4] = [
    // warm_modern
    Set { least: [0., 0.], parts: &[
        p(&PARLOR_PIANO, [0, 0], [1.15, -0.248], 180.).twin(1),
        p(&PIANO_BENCH, [0, 0], [1.15, 1.125], 0.).with(0).twin(0),
        p(&MODERN_CHAIR, [0, 0], [-1.758, -0.75], 90.),
        p(&MODERN_CHAIR, [0, 0], [-1.758, 0.75], 90.),
        p(&RUG_08A, [0, 0], [-0.007, 0.], 0.).rug(0.85),
        p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, 0], [-0.65, 0.], 0.).ceiling().sized(1.2),
        p(&POTTED_YUCCA, [0, 0], [2.443, 1.404], 0.),
    ], lamps: &[
        l([0, 0], [0., 0.], 2.2, [255, 213, 164], 5.5, 11000.).of(5),
    ] },
    // light_marble
    Set { least: [0., 0.], parts: &[
        p(&PARLOR_PIANO, [0, 0], [1.15, -0.248], 180.).twin(1),
        p(&PIANO_BENCH, [0, 0], [1.15, 1.125], 0.).with(0).twin(0),
        p(&PLAZA_SEAT, [0, 0], [-1.762, -0.75], 90.),
        p(&PLAZA_SEAT, [0, 0], [-1.762, 0.75], 90.),
        p(&RUG_04A, [0, 0], [0.002, -0.032], 90.).rug(1.02),
        p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, 0], [-0.65, 0.], 0.).ceiling().sized(0.66),
        p(&ZZ_PLANT, [0, 0], [2.383, 1.407], 0.),
    ], lamps: &[
        l([0, 0], [0., 0.], 2.2, [255, 232, 205], 5.5, 11000.).of(5),
    ] },
    // dark_club
    Set { least: [0., 0.], parts: &[
        p(&PARLOR_PIANO, [0, 0], [1.15, -0.248], 180.).twin(1),
        p(&PIANO_BENCH, [0, 0], [1.15, 1.125], 0.).with(0).twin(0),
        p(&CHAIR_ARM_05A, [0, 0], [-2.199, -0.75], 90.),
        p(&CHAIR_ARM_05A, [0, 0], [-2.199, 0.75], 90.),
        p(&RUG_08A, [0, 0], [-0.007, 0.], 0.).rug(0.85),
        p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, 0], [-0.652, 0.], 0.).ceiling(),
        p(&VEG_POT_LAUREL_LRG_04, [0, 0], [2.423, 1.397], 0.),
    ], lamps: &[
        l([0, 0], [0., 0.], 2.2, [255, 207, 154], 5.5, 11000.).of(5),
    ] },
    // classic
    Set { least: [0., 0.], parts: &[
        p(&PARLOR_PIANO, [0, 0], [1.15, -0.248], 180.).twin(1),
        p(&PIANO_BENCH, [0, 0], [1.15, 1.125], 0.).with(0).twin(0),
        p(&TUFTED_LISTENING_CHAIR, [0, 0], [-1.761, -0.745], 90.),
        p(&TUFTED_LISTENING_CHAIR, [0, 0], [-1.761, 0.755], 90.),
        p(&RUG_16A, [0, 0], [-0.004, 0.01], 90.).rug(1.3),
        p(&LIGHT_CHANDELIER_01A, [0, 0], [-0.651, 0.001], 0.).ceiling(),
        p(&VEG_POT_TOPIARY_LONG_SML_01, [0, 0], [2.423, 1.461], 0.),
    ], lamps: &[
        l([0, 0], [0., 0.], 2.2, [255, 222, 189], 5.5, 11000.).of(5),
    ] },
];

static GROUP_LIGHT: [Set; 4] = [
    // warm_modern
    Set { least: [0., 0.], parts: &[
        p(&LIGHT_CHANDELIER_SEMIFLUSH_14A, [0, 0], [0., 0.], 0.).ceiling().sized(1.2),
    ], lamps: &[
        l([0, 0], [0., 0.], 2.2, [255, 213, 164], 5.5, 11000.).of(0),
    ] },
    // light_marble
    Set { least: [0., 0.], parts: &[
        p(&LIGHT_CHANDELIER_SEMIFLUSH_07A, [0, 0], [0., 0.], 0.).ceiling().sized(0.66),
    ], lamps: &[
        l([0, 0], [0., 0.], 2.2, [255, 232, 205], 5.5, 11000.).of(0),
    ] },
    // dark_club
    Set { least: [0., 0.], parts: &[
        p(&LIGHT_CHANDELIER_SEMIFLUSH_06A, [0, 0], [-0.002, 0.], 0.).ceiling(),
    ], lamps: &[
        l([0, 0], [0., 0.], 2.2, [255, 207, 154], 5.5, 11000.).of(0),
    ] },
    // classic
    Set { least: [0., 0.], parts: &[
        p(&LIGHT_CHANDELIER_01A, [0, 0], [-0.001, 0.001], 0.).ceiling(),
    ], lamps: &[
        l([0, 0], [0., 0.], 2.2, [255, 222, 189], 5.5, 11000.).of(0),
    ] },
];

static GROUP_SPOT: [Set; 4] = [
    // warm_modern
    Set { least: [0., 0.], parts: &[
        p(&CEILING_SPOT, [0, 0], [0., 0.], 0.).ceiling(),
    ], lamps: &[
        l([0, 0], [0., 0.], 2.2, [255, 213, 164], 5.5, 11000.).of(0),
    ] },
    // light_marble
    Set { least: [0., 0.], parts: &[
        p(&CEILING_SPOT, [0, 0], [0., 0.], 0.).ceiling(),
    ], lamps: &[
        l([0, 0], [0., 0.], 2.2, [255, 232, 205], 5.5, 11000.).of(0),
    ] },
    // dark_club
    Set { least: [0., 0.], parts: &[
        p(&CEILING_SPOT, [0, 0], [0., 0.], 0.).ceiling(),
    ], lamps: &[
        l([0, 0], [0., 0.], 2.2, [255, 207, 154], 5.5, 11000.).of(0),
    ] },
    // classic
    Set { least: [0., 0.], parts: &[
        p(&CEILING_SPOT, [0, 0], [0., 0.], 0.).ceiling(),
    ], lamps: &[
        l([0, 0], [0., 0.], 2.2, [255, 222, 189], 5.5, 11000.).of(0),
    ] },
];

static GROUP_PLANT: [Set; 4] = [
    // warm_modern
    Set { least: [0., 0.], parts: &[
        p(&POTTED_YUCCA, [0, 0], [0.023, -0.046], 0.),
    ], lamps: &[
    ] },
    // light_marble
    Set { least: [0., 0.], parts: &[
        p(&ZZ_PLANT, [0, 0], [-0.037, -0.043], 0.),
    ], lamps: &[
    ] },
    // dark_club
    Set { least: [0., 0.], parts: &[
        p(&VEG_POT_LAUREL_LRG_04, [0, 0], [0.003, -0.053], 0.),
    ], lamps: &[
    ] },
    // classic
    Set { least: [0., 0.], parts: &[
        p(&VEG_POT_TOPIARY_LONG_SML_01, [0, 0], [0.003, 0.011], 0.),
    ], lamps: &[
    ] },
];

/// What may hang in place of the art of a set, which is up elsewhere in the
/// house already.
pub(super) static GALLERY: [Part; 4] = [
    p(&WALL_ART_L_01A, [0, 1], [0., -0.178], 0.).hung(Panel, Feature, 0.8, 1.015).drop(5),
    p(&WALL_ART_L_01B, [0, 1], [0., -0.179], 0.).hung(Panel, Feature, 0.8, 1.015).drop(5),
    p(&WALL_ART_L_02A, [0, 1], [0., -0.179], 0.).hung(Panel, Feature, 0.8, 1.101).drop(5),
    p(&ART_CANVAS_01A, [0, 1], [0., -0.165], 0.).hung(Panel, Feature, 0.8, 1.03).drop(5),
];
