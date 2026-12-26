//! The names of every address the mod uses: VISE's names for the script
//! natives (`vise::PLAYER::PLAYER_PED_ID`), ours for what VISE has no name
//! for (`internal::ROOM_CHECK`). Written from crates\modsig\src\table.rs,
//! where the numbers are; the test `names_match_the_table` in
//! crates\modsig\tests\names.rs fails when the two differ. A name that is
//! not in the table does not compile.

/// Script natives by VISE's names (its native map for build 1.0.2.1).
#[allow(non_snake_case, dead_code)]
pub mod vise {
    pub mod ANIMSCENE {
        use crate::modaddr::Addr;
        pub const _IS_CUTSCENE_PLAYING: Addr = Addr::named("ANIMSCENE::_IS_CUTSCENE_PLAYING");
    }
    pub mod AUDIO {
        use crate::modaddr::Addr;
        pub const SET_SIREN_WITH_NO_DRIVER: Addr = Addr::named("AUDIO::SET_SIREN_WITH_NO_DRIVER");
    }
    pub mod CAMERA {
        use crate::modaddr::Addr;
        pub const ATTACH_CAM_TO_ENTITY: Addr = Addr::named("CAMERA::ATTACH_CAM_TO_ENTITY");
        pub const CREATE_CAMERA: Addr = Addr::named("CAMERA::CREATE_CAMERA");
        pub const DESTROY_CAM: Addr = Addr::named("CAMERA::DESTROY_CAM");
        pub const GET_FINAL_RENDERED_CAM_COORD: Addr = Addr::named("CAMERA::GET_FINAL_RENDERED_CAM_COORD");
        pub const GET_GAMEPLAY_CAM_COORD: Addr = Addr::named("CAMERA::GET_GAMEPLAY_CAM_COORD");
        pub const GET_GAMEPLAY_CAM_RELATIVE_HEADING: Addr = Addr::named("CAMERA::GET_GAMEPLAY_CAM_RELATIVE_HEADING");
        pub const GET_GAMEPLAY_CAM_ROT: Addr = Addr::named("CAMERA::GET_GAMEPLAY_CAM_ROT");
        pub const IS_CAM_RENDERING: Addr = Addr::named("CAMERA::IS_CAM_RENDERING");
        pub const IS_GAMEPLAY_CAM_RENDERING: Addr = Addr::named("CAMERA::IS_GAMEPLAY_CAM_RENDERING");
        pub const IS_SCREEN_FADED_OUT: Addr = Addr::named("CAMERA::IS_SCREEN_FADED_OUT");
        pub const POINT_CAM_AT_COORD: Addr = Addr::named("CAMERA::POINT_CAM_AT_COORD");
        pub const POINT_CAM_AT_ENTITY: Addr = Addr::named("CAMERA::POINT_CAM_AT_ENTITY");
        pub const RENDER_SCRIPT_CAMS: Addr = Addr::named("CAMERA::RENDER_SCRIPT_CAMS");
        pub const SET_CAM_ACTIVE: Addr = Addr::named("CAMERA::SET_CAM_ACTIVE");
        pub const SET_CAM_COORD: Addr = Addr::named("CAMERA::SET_CAM_COORD");
        pub const SET_CAM_FOV: Addr = Addr::named("CAMERA::SET_CAM_FOV");
        pub const _CUT_GAMEPLAY_CAM_TO_RELATIVE_HEADING_AND_PITCH: Addr = Addr::named("CAMERA::_CUT_GAMEPLAY_CAM_TO_RELATIVE_HEADING_AND_PITCH");
        pub const _INITIATE_SCREEN_FADE_OUT: Addr = Addr::named("CAMERA::_INITIATE_SCREEN_FADE_OUT");
        pub const _REVOKE_SCREEN_FADE_OUT: Addr = Addr::named("CAMERA::_REVOKE_SCREEN_FADE_OUT");
    }
    pub mod CLOCK {
        use crate::modaddr::Addr;
        pub const ADD_TO_CLOCK_TIME: Addr = Addr::named("CLOCK::ADD_TO_CLOCK_TIME");
        pub const GET_CLOCK_DAY_OF_MONTH: Addr = Addr::named("CLOCK::GET_CLOCK_DAY_OF_MONTH");
        pub const GET_CLOCK_HOURS: Addr = Addr::named("CLOCK::GET_CLOCK_HOURS");
        pub const GET_CLOCK_MINUTES: Addr = Addr::named("CLOCK::GET_CLOCK_MINUTES");
        pub const GET_MILLISECONDS_PER_GAME_MINUTE: Addr = Addr::named("CLOCK::GET_MILLISECONDS_PER_GAME_MINUTE");
        pub const PAUSE_CLOCK: Addr = Addr::named("CLOCK::PAUSE_CLOCK");
        pub const SET_CLOCK_TIME: Addr = Addr::named("CLOCK::SET_CLOCK_TIME");
        pub const _GET_SECONDS_SINCE_BASE_YEAR: Addr = Addr::named("CLOCK::_GET_SECONDS_SINCE_BASE_YEAR");
    }
    pub mod DATABINDING {
        use crate::modaddr::Addr;
        pub const _DATABINDING_UNREGISTER_OBJECT: Addr = Addr::named("DATABINDING::_DATABINDING_UNREGISTER_OBJECT");
        pub const _REGISTER_OBJECT: Addr = Addr::named("DATABINDING::_REGISTER_OBJECT");
    }
    pub mod ENTITY {
        use crate::modaddr::Addr;
        pub const ATTACH_ENTITY_TO_ENTITY: Addr = Addr::named("ENTITY::ATTACH_ENTITY_TO_ENTITY");
        pub const CREATE_MODEL_HIDE: Addr = Addr::named("ENTITY::CREATE_MODEL_HIDE");
        pub const DETACH_ENTITY: Addr = Addr::named("ENTITY::DETACH_ENTITY");
        pub const DOES_ENTITY_EXIST: Addr = Addr::named("ENTITY::DOES_ENTITY_EXIST");
        pub const FREEZE_ENTITY_POSITION: Addr = Addr::named("ENTITY::FREEZE_ENTITY_POSITION");
        pub const GET_CARRIABLE_ENTITY_STATE: Addr = Addr::named("ENTITY::GET_CARRIABLE_ENTITY_STATE");
        pub const GET_ENTITY_BONE_INDEX_BY_NAME: Addr = Addr::named("ENTITY::GET_ENTITY_BONE_INDEX_BY_NAME");
        pub const GET_ENTITY_COLLISION_DISABLED: Addr = Addr::named("ENTITY::GET_ENTITY_COLLISION_DISABLED");
        pub const GET_ENTITY_COORDS: Addr = Addr::named("ENTITY::GET_ENTITY_COORDS");
        pub const GET_ENTITY_FORWARD_VECTOR: Addr = Addr::named("ENTITY::GET_ENTITY_FORWARD_VECTOR");
        pub const GET_ENTITY_HEADING: Addr = Addr::named("ENTITY::GET_ENTITY_HEADING");
        pub const GET_ENTITY_HEALTH: Addr = Addr::named("ENTITY::GET_ENTITY_HEALTH");
        pub const GET_ENTITY_MAX_HEALTH: Addr = Addr::named("ENTITY::GET_ENTITY_MAX_HEALTH");
        pub const GET_ENTITY_MODEL: Addr = Addr::named("ENTITY::GET_ENTITY_MODEL");
        pub const GET_ENTITY_POPULATION_TYPE: Addr = Addr::named("ENTITY::GET_ENTITY_POPULATION_TYPE");
        pub const GET_ENTITY_ROTATION: Addr = Addr::named("ENTITY::GET_ENTITY_ROTATION");
        pub const GET_ENTITY_SCRIPT: Addr = Addr::named("ENTITY::GET_ENTITY_SCRIPT");
        pub const GET_ENTITY_SPEED: Addr = Addr::named("ENTITY::GET_ENTITY_SPEED");
        pub const GET_ENTITY_SPEED_VECTOR: Addr = Addr::named("ENTITY::GET_ENTITY_SPEED_VECTOR");
        pub const GET_ENTITY_TYPE: Addr = Addr::named("ENTITY::GET_ENTITY_TYPE");
        pub const GET_ENTITY_UPRIGHT_VALUE: Addr = Addr::named("ENTITY::GET_ENTITY_UPRIGHT_VALUE");
        pub const GET_WORLD_POSITION_OF_ENTITY_BONE: Addr = Addr::named("ENTITY::GET_WORLD_POSITION_OF_ENTITY_BONE");
        pub const HAS_ENTITY_COLLIDED_WITH_ANYTHING: Addr = Addr::named("ENTITY::HAS_ENTITY_COLLIDED_WITH_ANYTHING");
        pub const IS_ENTITY_ATTACHED: Addr = Addr::named("ENTITY::IS_ENTITY_ATTACHED");
        pub const IS_ENTITY_A_MISSION_ENTITY: Addr = Addr::named("ENTITY::IS_ENTITY_A_MISSION_ENTITY");
        pub const IS_ENTITY_DEAD: Addr = Addr::named("ENTITY::IS_ENTITY_DEAD");
        pub const IS_ENTITY_IN_AIR: Addr = Addr::named("ENTITY::IS_ENTITY_IN_AIR");
        pub const IS_ENTITY_IN_WATER: Addr = Addr::named("ENTITY::IS_ENTITY_IN_WATER");
        pub const IS_MAP_ENTITY_PINNED: Addr = Addr::named("ENTITY::IS_MAP_ENTITY_PINNED");
        pub const PIN_CLOSEST_MAP_ENTITY: Addr = Addr::named("ENTITY::PIN_CLOSEST_MAP_ENTITY");
        pub const REMOVE_MODEL_HIDE: Addr = Addr::named("ENTITY::REMOVE_MODEL_HIDE");
        pub const SET_ENTITY_AS_MISSION_ENTITY: Addr = Addr::named("ENTITY::SET_ENTITY_AS_MISSION_ENTITY");
        pub const SET_ENTITY_COLLISION: Addr = Addr::named("ENTITY::SET_ENTITY_COLLISION");
        pub const SET_ENTITY_COORDS: Addr = Addr::named("ENTITY::SET_ENTITY_COORDS");
        pub const SET_ENTITY_COORDS_NO_OFFSET: Addr = Addr::named("ENTITY::SET_ENTITY_COORDS_NO_OFFSET");
        pub const SET_ENTITY_HEADING: Addr = Addr::named("ENTITY::SET_ENTITY_HEADING");
        pub const SET_ENTITY_HEALTH: Addr = Addr::named("ENTITY::SET_ENTITY_HEALTH");
        pub const SET_ENTITY_INVINCIBLE: Addr = Addr::named("ENTITY::SET_ENTITY_INVINCIBLE");
        pub const SET_ENTITY_MAX_HEALTH: Addr = Addr::named("ENTITY::SET_ENTITY_MAX_HEALTH");
        pub const SET_ENTITY_MAX_SPEED: Addr = Addr::named("ENTITY::SET_ENTITY_MAX_SPEED");
        pub const SET_ENTITY_ROTATION: Addr = Addr::named("ENTITY::SET_ENTITY_ROTATION");
        pub const SET_ENTITY_VELOCITY: Addr = Addr::named("ENTITY::SET_ENTITY_VELOCITY");
        pub const SET_ENTITY_VISIBLE: Addr = Addr::named("ENTITY::SET_ENTITY_VISIBLE");
        pub const SET_PED_AS_NO_LONGER_NEEDED: Addr = Addr::named("ENTITY::SET_PED_AS_NO_LONGER_NEEDED");
        pub const SET_VEHICLE_AS_NO_LONGER_NEEDED: Addr = Addr::named("ENTITY::SET_VEHICLE_AS_NO_LONGER_NEEDED");
        pub const _GET_PINNED_MAP_ENTITY: Addr = Addr::named("ENTITY::_GET_PINNED_MAP_ENTITY");
        pub const _IS_ENTITY_FULLY_LOOTED: Addr = Addr::named("ENTITY::_IS_ENTITY_FULLY_LOOTED");
        pub const _SET_ENTITY_FULLY_LOOTED: Addr = Addr::named("ENTITY::_SET_ENTITY_FULLY_LOOTED");
    }
    pub mod GRAPHICS {
        use crate::modaddr::Addr;
        pub const ADD_VEG_MODIFIER_SPHERE: Addr = Addr::named("GRAPHICS::ADD_VEG_MODIFIER_SPHERE");
        pub const DRAW_LIGHT_WITH_RANGE: Addr = Addr::named("GRAPHICS::DRAW_LIGHT_WITH_RANGE");
        pub const REMOVE_VEG_MODIFIER_SPHERE: Addr = Addr::named("GRAPHICS::REMOVE_VEG_MODIFIER_SPHERE");
        pub const _SET_LIGHTS_INTENSITY_FOR_ENTITY: Addr = Addr::named("GRAPHICS::_SET_LIGHTS_INTENSITY_FOR_ENTITY");
    }
    pub mod HUD {
        use crate::modaddr::Addr;
        pub const _CREATE_LOCALIZED_TEXT: Addr = Addr::named("HUD::_CREATE_LOCALIZED_TEXT");
        pub const _SET_MISSION_HUD_ITEM_TEXT_STRING: Addr = Addr::named("HUD::_SET_MISSION_HUD_ITEM_TEXT_STRING");
        pub const _SET_NEW_WAYPOINT_AT_COORD: Addr = Addr::named("HUD::_SET_NEW_WAYPOINT_AT_COORD");
        pub const _SET_PAUSEMAP_MESSAGE: Addr = Addr::named("HUD::_SET_PAUSEMAP_MESSAGE");
    }
    pub mod INTERIOR {
        use crate::modaddr::Addr;
        pub const ACTIVATE_INTERIOR_ENTITY_SET: Addr = Addr::named("INTERIOR::ACTIVATE_INTERIOR_ENTITY_SET");
        pub const DEACTIVATE_INTERIOR_ENTITY_SET: Addr = Addr::named("INTERIOR::DEACTIVATE_INTERIOR_ENTITY_SET");
        pub const GET_INTERIOR_AT_COORDS: Addr = Addr::named("INTERIOR::GET_INTERIOR_AT_COORDS");
        pub const GET_INTERIOR_FROM_COLLISION: Addr = Addr::named("INTERIOR::GET_INTERIOR_FROM_COLLISION");
        pub const GET_INTERIOR_FROM_ENTITY: Addr = Addr::named("INTERIOR::GET_INTERIOR_FROM_ENTITY");
        pub const GET_INTERIOR_LOCATION_AND_NAMEHASH: Addr = Addr::named("INTERIOR::GET_INTERIOR_LOCATION_AND_NAMEHASH");
        pub const IS_COLLISION_MARKED_OUTSIDE: Addr = Addr::named("INTERIOR::IS_COLLISION_MARKED_OUTSIDE");
        pub const IS_INTERIOR_ENTITY_SET_ACTIVE: Addr = Addr::named("INTERIOR::IS_INTERIOR_ENTITY_SET_ACTIVE");
        pub const IS_INTERIOR_READY: Addr = Addr::named("INTERIOR::IS_INTERIOR_READY");
        pub const IS_VALID_INTERIOR: Addr = Addr::named("INTERIOR::IS_VALID_INTERIOR");
        pub const PIN_INTERIOR_IN_MEMORY: Addr = Addr::named("INTERIOR::PIN_INTERIOR_IN_MEMORY");
        pub const UNPIN_INTERIOR: Addr = Addr::named("INTERIOR::UNPIN_INTERIOR");
    }
    pub mod INVENTORY {
        use crate::modaddr::Addr;
        pub const INVENTORY_GET_GUID_FROM_ITEMID: Addr = Addr::named("INVENTORY::INVENTORY_GET_GUID_FROM_ITEMID");
        pub const INVENTORY_GET_INVENTORY_ITEM: Addr = Addr::named("INVENTORY::INVENTORY_GET_INVENTORY_ITEM");
        pub const _INVENTORY_COMMIT_ITEM_CHANGE: Addr = Addr::named("INVENTORY::_INVENTORY_COMMIT_ITEM_CHANGE");
        pub const _INVENTORY_EQUIP_ITEM_WITH_GUID: Addr = Addr::named("INVENTORY::_INVENTORY_EQUIP_ITEM_WITH_GUID");
        pub const _INVENTORY_GET_ALL_KIT_INFO: Addr = Addr::named("INVENTORY::_INVENTORY_GET_ALL_KIT_INFO");
        pub const _INVENTORY_GET_INVENTORY_ID_FROM_PED: Addr = Addr::named("INVENTORY::_INVENTORY_GET_INVENTORY_ID_FROM_PED");
        pub const _INVENTORY_GET_INVENTORY_ITEM_CHILD: Addr = Addr::named("INVENTORY::_INVENTORY_GET_INVENTORY_ITEM_CHILD");
        pub const _INVENTORY_GET_ITEM_DATA_WITH_GUID: Addr = Addr::named("INVENTORY::_INVENTORY_GET_ITEM_DATA_WITH_GUID");
        pub const _INVENTORY_GET_ITEM_IS_NEW: Addr = Addr::named("INVENTORY::_INVENTORY_GET_ITEM_IS_NEW");
        pub const _INVENTORY_GET_ITEM_QUANTITY_WITH_ITEMID: Addr = Addr::named("INVENTORY::_INVENTORY_GET_ITEM_QUANTITY_WITH_ITEMID");
        pub const _INVENTORY_MOVE_INVENTORY_ITEM: Addr = Addr::named("INVENTORY::_INVENTORY_MOVE_INVENTORY_ITEM");
        pub const _INVENTORY_UNEQUIP_ITEM: Addr = Addr::named("INVENTORY::_INVENTORY_UNEQUIP_ITEM");
        pub const _INVENTORY_USE_STACKABLE_ITEM: Addr = Addr::named("INVENTORY::_INVENTORY_USE_STACKABLE_ITEM");
        pub const _SET_ITEM_FOR_ENTITY: Addr = Addr::named("INVENTORY::_SET_ITEM_FOR_ENTITY");
    }
    pub mod ITEMDATABASE {
        use crate::modaddr::Addr;
        pub const ITEMDATABASE_FILLOUT_ITEM_INFO: Addr = Addr::named("ITEMDATABASE::ITEMDATABASE_FILLOUT_ITEM_INFO");
        pub const _ITEMDATABASE_GET_ACQUIRE_COSTS_COUNT: Addr = Addr::named("ITEMDATABASE::_ITEMDATABASE_GET_ACQUIRE_COSTS_COUNT");
        pub const _ITEMDATABASE_GET_ACQUIRE_COST_BY_INDEX: Addr = Addr::named("ITEMDATABASE::_ITEMDATABASE_GET_ACQUIRE_COST_BY_INDEX");
        pub const _ITEMDATABASE_GET_DEFAULT_ITEM_SLOT: Addr = Addr::named("ITEMDATABASE::_ITEMDATABASE_GET_DEFAULT_ITEM_SLOT");
        pub const _ITEMDATABASE_GET_FITS_SLOT_COUNT: Addr = Addr::named("ITEMDATABASE::_ITEMDATABASE_GET_FITS_SLOT_COUNT");
        pub const _ITEMDATABASE_GET_FITS_SLOT_INFO: Addr = Addr::named("ITEMDATABASE::_ITEMDATABASE_GET_FITS_SLOT_INFO");
        pub const _ITEMDATABASE_GET_HAS_SLOT_COUNT: Addr = Addr::named("ITEMDATABASE::_ITEMDATABASE_GET_HAS_SLOT_COUNT");
        pub const _ITEMDATABASE_GET_HAS_SLOT_INFO: Addr = Addr::named("ITEMDATABASE::_ITEMDATABASE_GET_HAS_SLOT_INFO");
        pub const _ITEMDATABASE_GET_ITEM_MAX_COUNT_IN_SLOT: Addr = Addr::named("ITEMDATABASE::_ITEMDATABASE_GET_ITEM_MAX_COUNT_IN_SLOT");
        pub const _ITEMDATABASE_LOCALIZATION_GET_NUM_LABEL_TYPES: Addr = Addr::named("ITEMDATABASE::_ITEMDATABASE_LOCALIZATION_GET_NUM_LABEL_TYPES");
        pub const _ITEMDATABASE_LOCALIZATION_GET_NUM_VALUES: Addr = Addr::named("ITEMDATABASE::_ITEMDATABASE_LOCALIZATION_GET_NUM_VALUES");
        pub const _ITEMDATABASE_LOCALIZATION_GET_TYPE: Addr = Addr::named("ITEMDATABASE::_ITEMDATABASE_LOCALIZATION_GET_TYPE");
        pub const _ITEMDATABASE_LOCALIZATION_GET_VALUE: Addr = Addr::named("ITEMDATABASE::_ITEMDATABASE_LOCALIZATION_GET_VALUE");
    }
    pub mod LAW {
        use crate::modaddr::Addr;
        pub const GET_WANTED_SCORE: Addr = Addr::named("LAW::GET_WANTED_SCORE");
        pub const _ABSOLVE_PED_CRIMES: Addr = Addr::named("LAW::_ABSOLVE_PED_CRIMES");
        pub const _ABSOLVE_PED_FROM_WITNESSES: Addr = Addr::named("LAW::_ABSOLVE_PED_FROM_WITNESSES");
        pub const _ABSOLVE_PED_RECOGNITION: Addr = Addr::named("LAW::_ABSOLVE_PED_RECOGNITION");
        pub const _CLEAR_CRIME_RECORD_FOR_PED: Addr = Addr::named("LAW::_CLEAR_CRIME_RECORD_FOR_PED");
        pub const _DISCARD_CRIMES_OF_PED: Addr = Addr::named("LAW::_DISCARD_CRIMES_OF_PED");
        pub const _END_LAW_RESPONSE_FOR_PED: Addr = Addr::named("LAW::_END_LAW_RESPONSE_FOR_PED");
        pub const _GET_CRIME_DISPATCH_TYPE_FOR_PLAYER: Addr = Addr::named("LAW::_GET_CRIME_DISPATCH_TYPE_FOR_PLAYER");
        pub const _GET_WANTED_INCIDENT_FOR_PED: Addr = Addr::named("LAW::_GET_WANTED_INCIDENT_FOR_PED");
        pub const _IS_TRESPASSING_IN_ANY_AREA: Addr = Addr::named("LAW::_IS_TRESPASSING_IN_ANY_AREA");
        pub const _SET_ALL_PEDS_IGNORE_PED_CRIMES: Addr = Addr::named("LAW::_SET_ALL_PEDS_IGNORE_PED_CRIMES");
        pub const _SET_CAN_LAW_ARREST_PED: Addr = Addr::named("LAW::_SET_CAN_LAW_ARREST_PED");
        pub const _SET_WANTED_ACTION_IGNORED_FOR_PED: Addr = Addr::named("LAW::_SET_WANTED_ACTION_IGNORED_FOR_PED");
        pub const _SUPPRESS_WITNESSES_FOR_PED: Addr = Addr::named("LAW::_SUPPRESS_WITNESSES_FOR_PED");
        pub const _SUPPRESS_WITNESS_REPORTS_FOR_PED: Addr = Addr::named("LAW::_SUPPRESS_WITNESS_REPORTS_FOR_PED");
    }
    pub mod MAP {
        use crate::modaddr::Addr;
        pub const BLIP_ADD_FOR_COORDS: Addr = Addr::named("MAP::BLIP_ADD_FOR_COORDS");
        pub const BLIP_ADD_MODIFIER: Addr = Addr::named("MAP::BLIP_ADD_MODIFIER");
        pub const BLIP_REMOVE_MODIFIER: Addr = Addr::named("MAP::BLIP_REMOVE_MODIFIER");
        pub const GET_BLIP_FROM_ENTITY: Addr = Addr::named("MAP::GET_BLIP_FROM_ENTITY");
        pub const IS_WAYPOINT_ACTIVE: Addr = Addr::named("MAP::IS_WAYPOINT_ACTIVE");
        pub const REMOVE_BLIP: Addr = Addr::named("MAP::REMOVE_BLIP");
        pub const SET_BLIP_COORDS: Addr = Addr::named("MAP::SET_BLIP_COORDS");
        pub const SET_BLIP_SPRITE: Addr = Addr::named("MAP::SET_BLIP_SPRITE");
        pub const _BLIP_SET_TEXT: Addr = Addr::named("MAP::_BLIP_SET_TEXT");
        pub const _BLIP_SET_TEXT_BY_HASH: Addr = Addr::named("MAP::_BLIP_SET_TEXT_BY_HASH");
        pub const _GET_WAYPOINT_COORDS: Addr = Addr::named("MAP::_GET_WAYPOINT_COORDS");
    }
    pub mod MISC {
        use crate::modaddr::Addr;
        pub const CLEAR_AREA: Addr = Addr::named("MISC::CLEAR_AREA");
        pub const GET_FRAME_COUNT: Addr = Addr::named("MISC::GET_FRAME_COUNT");
        pub const GET_FRAME_TIME: Addr = Addr::named("MISC::GET_FRAME_TIME");
        pub const GET_GAME_TIMER: Addr = Addr::named("MISC::GET_GAME_TIMER");
        pub const GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD: Addr = Addr::named("MISC::GET_GROUND_Z_AND_NORMAL_FOR_3D_COORD");
        pub const GET_MODEL_DIMENSIONS: Addr = Addr::named("MISC::GET_MODEL_DIMENSIONS");
        pub const SET_WEATHER_TYPE: Addr = Addr::named("MISC::SET_WEATHER_TYPE");
        pub const _GET_STATUS_OF_SAVEGAME_OPERATION: Addr = Addr::named("MISC::_GET_STATUS_OF_SAVEGAME_OPERATION");
        pub const _PLM_QUEUE_SAVEGAME_OPERATION: Addr = Addr::named("MISC::_PLM_QUEUE_SAVEGAME_OPERATION");
        pub const _REMOVE_OUTFIT_COLLECTION_ITEM: Addr = Addr::named("MISC::_REMOVE_OUTFIT_COLLECTION_ITEM");
    }
    pub mod OBJECT {
        use crate::modaddr::Addr;
        pub const CREATE_OBJECT: Addr = Addr::named("OBJECT::CREATE_OBJECT");
        pub const CREATE_OBJECT_NO_OFFSET: Addr = Addr::named("OBJECT::CREATE_OBJECT_NO_OFFSET");
        pub const DELETE_OBJECT: Addr = Addr::named("OBJECT::DELETE_OBJECT");
        pub const PLACE_OBJECT_ON_GROUND_PROPERLY: Addr = Addr::named("OBJECT::PLACE_OBJECT_ON_GROUND_PROPERLY");
        pub const _REQUEST_SET_DOOR_FLAGS: Addr = Addr::named("OBJECT::_REQUEST_SET_DOOR_FLAGS");
        pub const _SET_DOOR_OPEN_RATIO: Addr = Addr::named("OBJECT::_SET_DOOR_OPEN_RATIO");
        pub const _SET_OBJECT_SCALE: Addr = Addr::named("OBJECT::_SET_OBJECT_SCALE");
    }
    pub mod PAD {
        use crate::modaddr::Addr;
        pub const GET_CONTROL_NORMAL: Addr = Addr::named("PAD::GET_CONTROL_NORMAL");
        pub const IS_CONTROL_PRESSED: Addr = Addr::named("PAD::IS_CONTROL_PRESSED");
    }
    pub mod PATH {
        use crate::modaddr::Addr;
        pub const ADD_NAVMESH_REQUIRED_REGION: Addr = Addr::named("PATH::ADD_NAVMESH_REQUIRED_REGION");
        pub const ARE_ALL_NAVMESH_REGIONS_LOADED: Addr = Addr::named("PATH::ARE_ALL_NAVMESH_REGIONS_LOADED");
        pub const GET_CLOSEST_VEHICLE_NODE_WITH_HEADING: Addr = Addr::named("PATH::GET_CLOSEST_VEHICLE_NODE_WITH_HEADING");
        pub const GET_SAFE_COORD_FOR_PED: Addr = Addr::named("PATH::GET_SAFE_COORD_FOR_PED");
        pub const GET_VEHICLE_NODE_PROPERTIES: Addr = Addr::named("PATH::GET_VEHICLE_NODE_PROPERTIES");
        pub const IS_NAVMESH_LOADED_IN_AREA: Addr = Addr::named("PATH::IS_NAVMESH_LOADED_IN_AREA");
        pub const IS_POINT_ON_ROAD: Addr = Addr::named("PATH::IS_POINT_ON_ROAD");
        pub const _GET_POINTS_COUNT_OF_ROUTE_IN_GPS_SLOT: Addr = Addr::named("PATH::_GET_POINTS_COUNT_OF_ROUTE_IN_GPS_SLOT");
        pub const _GET_POINT_OF_ROUTE_IN_GPS_SLOT: Addr = Addr::named("PATH::_GET_POINT_OF_ROUTE_IN_GPS_SLOT");
    }
    pub mod PED {
        use crate::modaddr::Addr;
        pub const CLEAR_PED_BLOOD_DAMAGE: Addr = Addr::named("PED::CLEAR_PED_BLOOD_DAMAGE");
        pub const CLEAR_PED_ENV_DIRT: Addr = Addr::named("PED::CLEAR_PED_ENV_DIRT");
        pub const CLEAR_PED_WETNESS: Addr = Addr::named("PED::CLEAR_PED_WETNESS");
        pub const CREATE_GROUP: Addr = Addr::named("PED::CREATE_GROUP");
        pub const DELETE_PED: Addr = Addr::named("PED::DELETE_PED");
        pub const DOES_GROUP_EXIST: Addr = Addr::named("PED::DOES_GROUP_EXIST");
        pub const GET_GROUP_SIZE: Addr = Addr::named("PED::GET_GROUP_SIZE");
        pub const GET_PED_AS_GROUP_MEMBER: Addr = Addr::named("PED::GET_PED_AS_GROUP_MEMBER");
        pub const GET_PED_GROUP_INDEX: Addr = Addr::named("PED::GET_PED_GROUP_INDEX");
        pub const GET_PED_MAX_HEALTH: Addr = Addr::named("PED::GET_PED_MAX_HEALTH");
        pub const GET_PED_MONEY: Addr = Addr::named("PED::GET_PED_MONEY");
        pub const GET_PED_RELATIONSHIP_GROUP_DEFAULT_HASH: Addr = Addr::named("PED::GET_PED_RELATIONSHIP_GROUP_DEFAULT_HASH");
        pub const GET_PED_RELATIONSHIP_GROUP_HASH: Addr = Addr::named("PED::GET_PED_RELATIONSHIP_GROUP_HASH");
        pub const GET_VEHICLE_PED_IS_USING: Addr = Addr::named("PED::GET_VEHICLE_PED_IS_USING");
        pub const IS_META_PED_USING_COMPONENT: Addr = Addr::named("PED::IS_META_PED_USING_COMPONENT");
        pub const IS_PED_A_PLAYER: Addr = Addr::named("PED::IS_PED_A_PLAYER");
        pub const IS_PED_DEAD_OR_DYING: Addr = Addr::named("PED::IS_PED_DEAD_OR_DYING");
        pub const IS_PED_GETTING_INTO_A_VEHICLE: Addr = Addr::named("PED::IS_PED_GETTING_INTO_A_VEHICLE");
        pub const IS_PED_GROUP_MEMBER: Addr = Addr::named("PED::IS_PED_GROUP_MEMBER");
        pub const IS_PED_IN_ANY_VEHICLE: Addr = Addr::named("PED::IS_PED_IN_ANY_VEHICLE");
        pub const IS_PED_IN_COMBAT: Addr = Addr::named("PED::IS_PED_IN_COMBAT");
        pub const IS_PED_IN_VEHICLE: Addr = Addr::named("PED::IS_PED_IN_VEHICLE");
        pub const IS_PED_JUMPING: Addr = Addr::named("PED::IS_PED_JUMPING");
        pub const IS_PED_ON_FOOT: Addr = Addr::named("PED::IS_PED_ON_FOOT");
        pub const IS_PED_USING_ANY_SCENARIO: Addr = Addr::named("PED::IS_PED_USING_ANY_SCENARIO");
        pub const REMOVE_PED_FROM_GROUP: Addr = Addr::named("PED::REMOVE_PED_FROM_GROUP");
        pub const SET_BLOCKING_OF_NON_TEMPORARY_EVENTS: Addr = Addr::named("PED::SET_BLOCKING_OF_NON_TEMPORARY_EVENTS");
        pub const SET_GROUP_SEPARATION_RANGE: Addr = Addr::named("PED::SET_GROUP_SEPARATION_RANGE");
        pub const SET_PED_ACCURACY: Addr = Addr::named("PED::SET_PED_ACCURACY");
        pub const SET_PED_AS_GROUP_LEADER: Addr = Addr::named("PED::SET_PED_AS_GROUP_LEADER");
        pub const SET_PED_AS_GROUP_MEMBER: Addr = Addr::named("PED::SET_PED_AS_GROUP_MEMBER");
        pub const SET_PED_CAN_TELEPORT_TO_GROUP_LEADER: Addr = Addr::named("PED::SET_PED_CAN_TELEPORT_TO_GROUP_LEADER");
        pub const SET_PED_COMBAT_ABILITY: Addr = Addr::named("PED::SET_PED_COMBAT_ABILITY");
        pub const SET_PED_COMBAT_ATTRIBUTES: Addr = Addr::named("PED::SET_PED_COMBAT_ATTRIBUTES");
        pub const SET_PED_CONFIG_FLAG: Addr = Addr::named("PED::SET_PED_CONFIG_FLAG");
        pub const SET_PED_DENSITY_MULTIPLIER_THIS_FRAME: Addr = Addr::named("PED::SET_PED_DENSITY_MULTIPLIER_THIS_FRAME");
        pub const SET_PED_DESIRED_HEADING: Addr = Addr::named("PED::SET_PED_DESIRED_HEADING");
        pub const SET_PED_FLEE_ATTRIBUTES: Addr = Addr::named("PED::SET_PED_FLEE_ATTRIBUTES");
        pub const SET_PED_INTO_VEHICLE: Addr = Addr::named("PED::SET_PED_INTO_VEHICLE");
        pub const SET_PED_KEEP_TASK: Addr = Addr::named("PED::SET_PED_KEEP_TASK");
        pub const SET_PED_RELATIONSHIP_GROUP_HASH: Addr = Addr::named("PED::SET_PED_RELATIONSHIP_GROUP_HASH");
        pub const SET_PED_SHOULD_PLAY_NORMAL_SCENARIO_EXIT: Addr = Addr::named("PED::SET_PED_SHOULD_PLAY_NORMAL_SCENARIO_EXIT");
        pub const SET_PED_SWEAT: Addr = Addr::named("PED::SET_PED_SWEAT");
        pub const SET_RELATIONSHIP_BETWEEN_GROUPS: Addr = Addr::named("PED::SET_RELATIONSHIP_BETWEEN_GROUPS");
        pub const SET_SCENARIO_PED_DENSITY_MULTIPLIER_THIS_FRAME: Addr = Addr::named("PED::SET_SCENARIO_PED_DENSITY_MULTIPLIER_THIS_FRAME");
        pub const _BUDDY_ADD_PED: Addr = Addr::named("PED::_BUDDY_ADD_PED");
        pub const _CREATE_PED_OUTFIT: Addr = Addr::named("PED::_CREATE_PED_OUTFIT");
        pub const _FORCE_SET_PED_ARMOUR_ON_BODY_PART: Addr = Addr::named("PED::_FORCE_SET_PED_ARMOUR_ON_BODY_PART");
        pub const _GET_BLOCKING_OF_NON_TEMPORARY_EVENTS: Addr = Addr::named("PED::_GET_BLOCKING_OF_NON_TEMPORARY_EVENTS");
        pub const _GET_EQUIPPED_OUTFIT_FOR_PED: Addr = Addr::named("PED::_GET_EQUIPPED_OUTFIT_FOR_PED");
        pub const _GET_LAST_VEHICLE_PED_WAS_USING: Addr = Addr::named("PED::_GET_LAST_VEHICLE_PED_WAS_USING");
        pub const _GET_PED_ARMOUR_ON_BODY_PART: Addr = Addr::named("PED::_GET_PED_ARMOUR_ON_BODY_PART");
        pub const _GET_PED_MAX_STAMINA: Addr = Addr::named("PED::_GET_PED_MAX_STAMINA");
        pub const _GET_PED_STAMINA: Addr = Addr::named("PED::_GET_PED_STAMINA");
        pub const _IS_PED_A_COP: Addr = Addr::named("PED::_IS_PED_A_COP");
        pub const _IS_PED_WEARING_ITEM_IN_CATEGORY: Addr = Addr::named("PED::_IS_PED_WEARING_ITEM_IN_CATEGORY");
        pub const _LOAD_PED_ITEM_INTERACTION: Addr = Addr::named("PED::_LOAD_PED_ITEM_INTERACTION");
        pub const _PUSH_MOOD_ON_PED: Addr = Addr::named("PED::_PUSH_MOOD_ON_PED");
        pub const _REMOVE_FOLLOWER_FROM_PED: Addr = Addr::named("PED::_REMOVE_FOLLOWER_FROM_PED");
        pub const _RESTORE_PED_STAMINA: Addr = Addr::named("PED::_RESTORE_PED_STAMINA");
        pub const _SET_BLOCK_EVENTS_FOR_BUDDY_PEDS: Addr = Addr::named("PED::_SET_BLOCK_EVENTS_FOR_BUDDY_PEDS");
        pub const _SET_ENABLE_BUDDY_MODE: Addr = Addr::named("PED::_SET_ENABLE_BUDDY_MODE");
        pub const _SET_ENABLE_GROUP_FOLLOW: Addr = Addr::named("PED::_SET_ENABLE_GROUP_FOLLOW");
        pub const _SET_PED_ACCURACY_PROFILE: Addr = Addr::named("PED::_SET_PED_ACCURACY_PROFILE");
        pub const _SET_WANDERING_PED_DENSITY_MULTIPLIER_THIS_FRAME: Addr = Addr::named("PED::_SET_WANDERING_PED_DENSITY_MULTIPLIER_THIS_FRAME");
    }
    pub mod PERSCHAR {
        use crate::modaddr::Addr;
        pub const _GET_PERSCHAR_OUTFIT: Addr = Addr::named("PERSCHAR::_GET_PERSCHAR_OUTFIT");
    }
    pub mod PHYSICS {
        use crate::modaddr::Addr;
        pub const ACTIVATE_PHYSICS: Addr = Addr::named("PHYSICS::ACTIVATE_PHYSICS");
    }
    pub mod PLAYER {
        use crate::modaddr::Addr;
        pub const CLEAR_PLAYER_WANTED_LEVEL: Addr = Addr::named("PLAYER::CLEAR_PLAYER_WANTED_LEVEL");
        pub const GET_MAX_WANTED_LEVEL: Addr = Addr::named("PLAYER::GET_MAX_WANTED_LEVEL");
        pub const GET_PLAYERS_LAST_VEHICLE: Addr = Addr::named("PLAYER::GET_PLAYERS_LAST_VEHICLE");
        pub const GET_PLAYER_INTERACTION_TARGET_ENTITY: Addr = Addr::named("PLAYER::GET_PLAYER_INTERACTION_TARGET_ENTITY");
        pub const GET_PLAYER_WANTED_LEVEL: Addr = Addr::named("PLAYER::GET_PLAYER_WANTED_LEVEL");
        pub const IS_PLAYER_BEING_ARRESTED: Addr = Addr::named("PLAYER::IS_PLAYER_BEING_ARRESTED");
        pub const PLAYER_PED_ID: Addr = Addr::named("PLAYER::PLAYER_PED_ID");
        pub const SET_MAX_WANTED_LEVEL: Addr = Addr::named("PLAYER::SET_MAX_WANTED_LEVEL");
        pub const SET_PLAYER_WANTED_LEVEL: Addr = Addr::named("PLAYER::SET_PLAYER_WANTED_LEVEL");
        pub const SET_POLICE_IGNORE_PLAYER: Addr = Addr::named("PLAYER::SET_POLICE_IGNORE_PLAYER");
        pub const _ADD_INTERACTION_GROUP_FLAG: Addr = Addr::named("PLAYER::_ADD_INTERACTION_GROUP_FLAG");
        pub const _ADD_INTERACTION_OPTION: Addr = Addr::named("PLAYER::_ADD_INTERACTION_OPTION");
        pub const _ADD_INTERACTION_OPTION_FLAG: Addr = Addr::named("PLAYER::_ADD_INTERACTION_OPTION_FLAG");
        pub const _GET_CHARACTER_STAT_VALUE: Addr = Addr::named("PLAYER::_GET_CHARACTER_STAT_VALUE");
        pub const _GET_LOCAL_PLAYER_TARGET_OF_ITEM_INTERACTION: Addr = Addr::named("PLAYER::_GET_LOCAL_PLAYER_TARGET_OF_ITEM_INTERACTION");
        pub const _GET_PLAYER_CHARACTER_HASH: Addr = Addr::named("PLAYER::_GET_PLAYER_CHARACTER_HASH");
        pub const _GET_PLAYER_GROUP_OPTION_BY_NAME: Addr = Addr::named("PLAYER::_GET_PLAYER_GROUP_OPTION_BY_NAME");
        pub const _GET_PLAYER_HOLD_PROGRESS: Addr = Addr::named("PLAYER::_GET_PLAYER_HOLD_PROGRESS");
        pub const _REGISTER_INTERACTION_GROUP: Addr = Addr::named("PLAYER::_REGISTER_INTERACTION_GROUP");
        pub const _REGISTER_INTERACTION_GROUP_FROM_STRUCT: Addr = Addr::named("PLAYER::_REGISTER_INTERACTION_GROUP_FROM_STRUCT");
        pub const _REGISTER_INTERACTION_ON_TRIGGERED: Addr = Addr::named("PLAYER::_REGISTER_INTERACTION_ON_TRIGGERED");
        pub const _SET_CHARACTER_STAT_VALUE: Addr = Addr::named("PLAYER::_SET_CHARACTER_STAT_VALUE");
        pub const _SET_PLAYER_ACTION_POINT_APPEARANCE: Addr = Addr::named("PLAYER::_SET_PLAYER_ACTION_POINT_APPEARANCE");
        pub const _SET_PLAYER_ACTION_PROMPT_LABEL: Addr = Addr::named("PLAYER::_SET_PLAYER_ACTION_PROMPT_LABEL");
        pub const _SET_PLAYER_ACTION_PROMPT_LABEL_TEXT: Addr = Addr::named("PLAYER::_SET_PLAYER_ACTION_PROMPT_LABEL_TEXT");
        pub const _UNREGISTER_INTERACTION_GROUP: Addr = Addr::named("PLAYER::_UNREGISTER_INTERACTION_GROUP");
    }
    pub mod SCRIPT {
        use crate::modaddr::Addr;
        pub const GET_HASH_OF_THIS_SCRIPT_NAME: Addr = Addr::named("SCRIPT::GET_HASH_OF_THIS_SCRIPT_NAME");
        pub const GET_ID_OF_THIS_THREAD: Addr = Addr::named("SCRIPT::GET_ID_OF_THIS_THREAD");
        pub const IS_THREAD_ACTIVE: Addr = Addr::named("SCRIPT::IS_THREAD_ACTIVE");
        pub const _HAS_FORCED_EVENT_PED: Addr = Addr::named("SCRIPT::_HAS_FORCED_EVENT_PED");
    }
    pub mod SHAPETEST {
        use crate::modaddr::Addr;
        pub const GET_SHAPE_TEST_RESULT: Addr = Addr::named("SHAPETEST::GET_SHAPE_TEST_RESULT");
        pub const START_EXPENSIVE_SYNCHRONOUS_SHAPE_TEST_LOS_PROBE: Addr = Addr::named("SHAPETEST::START_EXPENSIVE_SYNCHRONOUS_SHAPE_TEST_LOS_PROBE");
    }
    pub mod STATS {
        use crate::modaddr::Addr;
        pub const STAT_ID_GET_INT: Addr = Addr::named("STATS::STAT_ID_GET_INT");
        pub const STAT_ID_SET_INT: Addr = Addr::named("STATS::STAT_ID_SET_INT");
    }
    pub mod STREAMING {
        use crate::modaddr::Addr;
        pub const CLEAR_FOCUS: Addr = Addr::named("STREAMING::CLEAR_FOCUS");
        pub const HAS_MODEL_LOADED: Addr = Addr::named("STREAMING::HAS_MODEL_LOADED");
        pub const IS_IPL_ACTIVE_HASH: Addr = Addr::named("STREAMING::IS_IPL_ACTIVE_HASH");
        pub const IS_LOAD_SCENE_LOADED: Addr = Addr::named("STREAMING::IS_LOAD_SCENE_LOADED");
        pub const IS_MODEL_A_PED: Addr = Addr::named("STREAMING::IS_MODEL_A_PED");
        pub const IS_MODEL_IN_CDIMAGE: Addr = Addr::named("STREAMING::IS_MODEL_IN_CDIMAGE");
        pub const IS_PLAYER_SWITCH_IN_PROGRESS: Addr = Addr::named("STREAMING::IS_PLAYER_SWITCH_IN_PROGRESS");
        pub const LOAD_SCENE_START_SPHERE: Addr = Addr::named("STREAMING::LOAD_SCENE_START_SPHERE");
        pub const LOAD_SCENE_STOP: Addr = Addr::named("STREAMING::LOAD_SCENE_STOP");
        pub const REMOVE_IPL_HASH: Addr = Addr::named("STREAMING::REMOVE_IPL_HASH");
        pub const REQUEST_COLLISION_AT_COORD: Addr = Addr::named("STREAMING::REQUEST_COLLISION_AT_COORD");
        pub const REQUEST_IPL_HASH: Addr = Addr::named("STREAMING::REQUEST_IPL_HASH");
        pub const REQUEST_MODEL: Addr = Addr::named("STREAMING::REQUEST_MODEL");
        pub const SET_FOCUS_POS_AND_VEL: Addr = Addr::named("STREAMING::SET_FOCUS_POS_AND_VEL");
        pub const SET_MODEL_AS_NO_LONGER_NEEDED: Addr = Addr::named("STREAMING::SET_MODEL_AS_NO_LONGER_NEEDED");
        pub const _IS_THIS_MODEL_AN_OBJECT: Addr = Addr::named("STREAMING::_IS_THIS_MODEL_AN_OBJECT");
        pub const _REQUEST_COMPOSITE_CLIP_SET: Addr = Addr::named("STREAMING::_REQUEST_COMPOSITE_CLIP_SET");
        pub const _REQUEST_MODEL_ASYNC: Addr = Addr::named("STREAMING::_REQUEST_MODEL_ASYNC");
    }
    pub mod TASK {
        use crate::modaddr::Addr;
        pub const CAN_START_ITEM_INTERACTION: Addr = Addr::named("TASK::CAN_START_ITEM_INTERACTION");
        pub const CLEAR_PED_TASKS: Addr = Addr::named("TASK::CLEAR_PED_TASKS");
        pub const CLEAR_PED_TASKS_IMMEDIATELY: Addr = Addr::named("TASK::CLEAR_PED_TASKS_IMMEDIATELY");
        pub const CREATE_SCENARIO_POINT_HASH: Addr = Addr::named("TASK::CREATE_SCENARIO_POINT_HASH");
        pub const CREATE_SCENARIO_POINT_HASH_ATTACHED_TO_ENTITY: Addr = Addr::named("TASK::CREATE_SCENARIO_POINT_HASH_ATTACHED_TO_ENTITY");
        pub const DOES_SCENARIO_POINT_EXIST: Addr = Addr::named("TASK::DOES_SCENARIO_POINT_EXIST");
        pub const GET_IS_CARRIABLE_ENTITY: Addr = Addr::named("TASK::GET_IS_CARRIABLE_ENTITY");
        pub const GET_ITEM_INTERACTION_STATE: Addr = Addr::named("TASK::GET_ITEM_INTERACTION_STATE");
        pub const GET_SCENARIO_POINTS_IN_AREA: Addr = Addr::named("TASK::GET_SCENARIO_POINTS_IN_AREA");
        pub const IS_PED_ACTIVE_IN_SCENARIO: Addr = Addr::named("TASK::IS_PED_ACTIVE_IN_SCENARIO");
        pub const IS_PED_BEING_ARRESTED: Addr = Addr::named("TASK::IS_PED_BEING_ARRESTED");
        pub const IS_PED_CUFFED: Addr = Addr::named("TASK::IS_PED_CUFFED");
        pub const IS_PED_RUNNING: Addr = Addr::named("TASK::IS_PED_RUNNING");
        pub const IS_PED_RUNNING_TASK_ITEM_INTERACTION: Addr = Addr::named("TASK::IS_PED_RUNNING_TASK_ITEM_INTERACTION");
        pub const IS_PED_SPRINTING: Addr = Addr::named("TASK::IS_PED_SPRINTING");
        pub const IS_PED_WALKING: Addr = Addr::named("TASK::IS_PED_WALKING");
        pub const MAKE_OBJECT_NOT_CARRIABLE: Addr = Addr::named("TASK::MAKE_OBJECT_NOT_CARRIABLE");
        pub const START_TASK_ITEM_INTERACTION: Addr = Addr::named("TASK::START_TASK_ITEM_INTERACTION");
        pub const TASK_COMBAT_PED: Addr = Addr::named("TASK::TASK_COMBAT_PED");
        pub const TASK_ENTER_VEHICLE: Addr = Addr::named("TASK::TASK_ENTER_VEHICLE");
        pub const TASK_FOLLOW_TO_OFFSET_OF_ENTITY: Addr = Addr::named("TASK::TASK_FOLLOW_TO_OFFSET_OF_ENTITY");
        pub const TASK_GO_STRAIGHT_TO_COORD: Addr = Addr::named("TASK::TASK_GO_STRAIGHT_TO_COORD");
        pub const TASK_GO_TO_COORD_ANY_MEANS: Addr = Addr::named("TASK::TASK_GO_TO_COORD_ANY_MEANS");
        pub const TASK_HANDS_UP: Addr = Addr::named("TASK::TASK_HANDS_UP");
        pub const TASK_HELI_MISSION: Addr = Addr::named("TASK::TASK_HELI_MISSION");
        pub const TASK_LEAVE_ANY_VEHICLE: Addr = Addr::named("TASK::TASK_LEAVE_ANY_VEHICLE");
        pub const TASK_STAND_STILL: Addr = Addr::named("TASK::TASK_STAND_STILL");
        pub const TASK_START_SCENARIO_AT_POSITION: Addr = Addr::named("TASK::TASK_START_SCENARIO_AT_POSITION");
        pub const TASK_START_SCENARIO_IN_PLACE_HASH: Addr = Addr::named("TASK::TASK_START_SCENARIO_IN_PLACE_HASH");
        pub const TASK_TURN_PED_TO_FACE_COORD: Addr = Addr::named("TASK::TASK_TURN_PED_TO_FACE_COORD");
        pub const TASK_USE_NEAREST_SCENARIO_TO_COORD: Addr = Addr::named("TASK::TASK_USE_NEAREST_SCENARIO_TO_COORD");
        pub const TASK_USE_SCENARIO_POINT: Addr = Addr::named("TASK::TASK_USE_SCENARIO_POINT");
        pub const TASK_VEHICLE_DRIVE_TO_COORD: Addr = Addr::named("TASK::TASK_VEHICLE_DRIVE_TO_COORD");
        pub const TASK_WANDER_STANDARD: Addr = Addr::named("TASK::TASK_WANDER_STANDARD");
        pub const _CUFF_PED: Addr = Addr::named("TASK::_CUFF_PED");
        pub const _DELETE_SCENARIO_POINT: Addr = Addr::named("TASK::_DELETE_SCENARIO_POINT");
        pub const _GET_AVAILABLE_ITEM_INTERACTION: Addr = Addr::named("TASK::_GET_AVAILABLE_ITEM_INTERACTION");
        pub const _GET_ITEM_INTERACTION_PROP_ENTITY: Addr = Addr::named("TASK::_GET_ITEM_INTERACTION_PROP_ENTITY");
        pub const _GET_SCENARIO_POINT_ARRAY_FROM_ENTITY: Addr = Addr::named("TASK::_GET_SCENARIO_POINT_ARRAY_FROM_ENTITY");
        pub const _GET_SCENARIO_POINT_DIRECTION: Addr = Addr::named("TASK::_GET_SCENARIO_POINT_DIRECTION");
        pub const _GET_SCENARIO_POINT_ENTITY: Addr = Addr::named("TASK::_GET_SCENARIO_POINT_ENTITY");
        pub const _GET_SCENARIO_POINT_PED_IS_USING: Addr = Addr::named("TASK::_GET_SCENARIO_POINT_PED_IS_USING");
        pub const _GET_SCENARIO_TYPE_OF_POINT: Addr = Addr::named("TASK::_GET_SCENARIO_TYPE_OF_POINT");
        pub const _GET_SCENARIO_TYPE_OF_POINT_PED_IS_USING: Addr = Addr::named("TASK::_GET_SCENARIO_TYPE_OF_POINT_PED_IS_USING");
        pub const _SCENARIO_POINT_GET_COORDS: Addr = Addr::named("TASK::_SCENARIO_POINT_GET_COORDS");
        pub const _START_ITEM_INTERACTION: Addr = Addr::named("TASK::_START_ITEM_INTERACTION");
        pub const _TASK_VEHICLE_DRIVE_TO_COORD_2: Addr = Addr::named("TASK::_TASK_VEHICLE_DRIVE_TO_COORD_2");
    }
    pub mod UIEVENTS {
        use crate::modaddr::Addr;
        pub const EVENTS_UI_PEEK_MESSAGE: Addr = Addr::named("UIEVENTS::EVENTS_UI_PEEK_MESSAGE");
        pub const _EVENTS_UI_NOTIFY_ARRAY_CLEARED: Addr = Addr::named("UIEVENTS::_EVENTS_UI_NOTIFY_ARRAY_CLEARED");
    }
    pub mod UILOG {
        use crate::modaddr::Addr;
        pub const UILOG_SET_CACHED_OBJECTIVE: Addr = Addr::named("UILOG::UILOG_SET_CACHED_OBJECTIVE");
        pub const _CLEAR_CACHED_OBJECTIVE: Addr = Addr::named("UILOG::_CLEAR_CACHED_OBJECTIVE");
        pub const _UILOG_PRINT_CACHED_OBJECTIVE: Addr = Addr::named("UILOG::_UILOG_PRINT_CACHED_OBJECTIVE");
    }
    pub mod UNLOCK {
        use crate::modaddr::Addr;
        pub const UNLOCK_IS_UNLOCKED: Addr = Addr::named("UNLOCK::UNLOCK_IS_UNLOCKED");
        pub const UNLOCK_IS_UNLOCK_FLAG_SET: Addr = Addr::named("UNLOCK::UNLOCK_IS_UNLOCK_FLAG_SET");
        pub const UNLOCK_IS_VISIBLE: Addr = Addr::named("UNLOCK::UNLOCK_IS_VISIBLE");
        pub const _UNLOCK_IS_LOOTABLE: Addr = Addr::named("UNLOCK::_UNLOCK_IS_LOOTABLE");
        pub const _UNLOCK_IS_NEW: Addr = Addr::named("UNLOCK::_UNLOCK_IS_NEW");
        pub const _UNLOCK_IS_VALID: Addr = Addr::named("UNLOCK::_UNLOCK_IS_VALID");
    }
    pub mod VEHICLE {
        use crate::modaddr::Addr;
        pub const BRING_VEHICLE_TO_HALT: Addr = Addr::named("VEHICLE::BRING_VEHICLE_TO_HALT");
        pub const DELETE_VEHICLE: Addr = Addr::named("VEHICLE::DELETE_VEHICLE");
        pub const EXPLODE_VEHICLE: Addr = Addr::named("VEHICLE::EXPLODE_VEHICLE");
        pub const GET_CLOSEST_VEHICLE: Addr = Addr::named("VEHICLE::GET_CLOSEST_VEHICLE");
        pub const GET_CONVERTIBLE_ROOF_STATE: Addr = Addr::named("VEHICLE::GET_CONVERTIBLE_ROOF_STATE");
        pub const GET_PED_IN_VEHICLE_SEAT: Addr = Addr::named("VEHICLE::GET_PED_IN_VEHICLE_SEAT");
        pub const GET_VEHICLE_BODY_HEALTH: Addr = Addr::named("VEHICLE::GET_VEHICLE_BODY_HEALTH");
        pub const GET_VEHICLE_CLASS_FROM_NAME: Addr = Addr::named("VEHICLE::GET_VEHICLE_CLASS_FROM_NAME");
        pub const GET_VEHICLE_DIRT_LEVEL: Addr = Addr::named("VEHICLE::GET_VEHICLE_DIRT_LEVEL");
        pub const GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS: Addr = Addr::named("VEHICLE::GET_VEHICLE_MAX_NUMBER_OF_PASSENGERS");
        pub const GET_VEHICLE_PLATE_TYPE: Addr = Addr::named("VEHICLE::GET_VEHICLE_PLATE_TYPE");
        pub const IS_THIS_MODEL_A_BOAT: Addr = Addr::named("VEHICLE::IS_THIS_MODEL_A_BOAT");
        pub const IS_THIS_MODEL_A_HELI: Addr = Addr::named("VEHICLE::IS_THIS_MODEL_A_HELI");
        pub const IS_VEHICLE_A_CONVERTIBLE: Addr = Addr::named("VEHICLE::IS_VEHICLE_A_CONVERTIBLE");
        pub const IS_VEHICLE_EXTRA_TURNED_ON: Addr = Addr::named("VEHICLE::IS_VEHICLE_EXTRA_TURNED_ON");
        pub const IS_VEHICLE_SEAT_FREE: Addr = Addr::named("VEHICLE::IS_VEHICLE_SEAT_FREE");
        pub const IS_VEHICLE_SIREN_ON: Addr = Addr::named("VEHICLE::IS_VEHICLE_SIREN_ON");
        pub const IS_VEHICLE_STOLEN: Addr = Addr::named("VEHICLE::IS_VEHICLE_STOLEN");
        pub const IS_VEHICLE_STOPPED_AT_TRAFFIC_LIGHTS: Addr = Addr::named("VEHICLE::IS_VEHICLE_STOPPED_AT_TRAFFIC_LIGHTS");
        pub const IS_VEHICLE_TYRE_BURST: Addr = Addr::named("VEHICLE::IS_VEHICLE_TYRE_BURST");
        pub const SET_BOAT_ANCHOR: Addr = Addr::named("VEHICLE::SET_BOAT_ANCHOR");
        pub const SET_BOAT_LOW_LOD_ANCHOR_DISTANCE: Addr = Addr::named("VEHICLE::SET_BOAT_LOW_LOD_ANCHOR_DISTANCE");
        pub const SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME: Addr = Addr::named("VEHICLE::SET_PARKED_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME");
        pub const SET_RANDOM_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME: Addr = Addr::named("VEHICLE::SET_RANDOM_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME");
        pub const SET_VEHICLE_BODY_HEALTH: Addr = Addr::named("VEHICLE::SET_VEHICLE_BODY_HEALTH");
        pub const SET_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME: Addr = Addr::named("VEHICLE::SET_VEHICLE_DENSITY_MULTIPLIER_THIS_FRAME");
        pub const SET_VEHICLE_DIRT_LEVEL: Addr = Addr::named("VEHICLE::SET_VEHICLE_DIRT_LEVEL");
        pub const SET_VEHICLE_DOORS_LOCKED: Addr = Addr::named("VEHICLE::SET_VEHICLE_DOORS_LOCKED");
        pub const SET_VEHICLE_DOOR_BROKEN: Addr = Addr::named("VEHICLE::SET_VEHICLE_DOOR_BROKEN");
        pub const SET_VEHICLE_ENGINE_ON: Addr = Addr::named("VEHICLE::SET_VEHICLE_ENGINE_ON");
        pub const SET_VEHICLE_FORWARD_SPEED: Addr = Addr::named("VEHICLE::SET_VEHICLE_FORWARD_SPEED");
        pub const SET_VEHICLE_HANDBRAKE: Addr = Addr::named("VEHICLE::SET_VEHICLE_HANDBRAKE");
        pub const SET_VEHICLE_HAS_BEEN_OWNED_BY_PLAYER: Addr = Addr::named("VEHICLE::SET_VEHICLE_HAS_BEEN_OWNED_BY_PLAYER");
        pub const SET_VEHICLE_HAS_MUTED_SIRENS: Addr = Addr::named("VEHICLE::SET_VEHICLE_HAS_MUTED_SIRENS");
        pub const SET_VEHICLE_IS_STOLEN: Addr = Addr::named("VEHICLE::SET_VEHICLE_IS_STOLEN");
        pub const SET_VEHICLE_LOD_MULTIPLIER: Addr = Addr::named("VEHICLE::SET_VEHICLE_LOD_MULTIPLIER");
        pub const SET_VEHICLE_MAX_SPEED: Addr = Addr::named("VEHICLE::SET_VEHICLE_MAX_SPEED");
        pub const SET_VEHICLE_ON_GROUND_PROPERLY: Addr = Addr::named("VEHICLE::SET_VEHICLE_ON_GROUND_PROPERLY");
        pub const SET_VEHICLE_SIREN: Addr = Addr::named("VEHICLE::SET_VEHICLE_SIREN");
        pub const SET_VEHICLE_STRONG: Addr = Addr::named("VEHICLE::SET_VEHICLE_STRONG");
        pub const SET_VEHICLE_TYRES_CAN_BURST: Addr = Addr::named("VEHICLE::SET_VEHICLE_TYRES_CAN_BURST");
        pub const SET_VEHICLE_TYRE_BURST: Addr = Addr::named("VEHICLE::SET_VEHICLE_TYRE_BURST");
        pub const SMASH_VEHICLE_WINDOW: Addr = Addr::named("VEHICLE::SMASH_VEHICLE_WINDOW");
        pub const STOP_BRINGING_VEHICLE_TO_HALT: Addr = Addr::named("VEHICLE::STOP_BRINGING_VEHICLE_TO_HALT");
        pub const _ADD_MOD_ITEM_TO_VEHICLE: Addr = Addr::named("VEHICLE::_ADD_MOD_ITEM_TO_VEHICLE");
        pub const _ADD_VEHICLE_TO_STORED_STATES: Addr = Addr::named("VEHICLE::_ADD_VEHICLE_TO_STORED_STATES");
        pub const _APPLY_VEHICLE_PRESET_BY_HASH: Addr = Addr::named("VEHICLE::_APPLY_VEHICLE_PRESET_BY_HASH");
        pub const _CREATE_VEHICLE_FROM_SETUP_ASYNC: Addr = Addr::named("VEHICLE::_CREATE_VEHICLE_FROM_SETUP_ASYNC");
        pub const _GET_ALL_VEHICLE_TAGS: Addr = Addr::named("VEHICLE::_GET_ALL_VEHICLE_TAGS");
        pub const _GET_CURRENT_MOD_ITEM_IN_SLOT_ON_VEHICLE: Addr = Addr::named("VEHICLE::_GET_CURRENT_MOD_ITEM_IN_SLOT_ON_VEHICLE");
        pub const _GET_INTERIOR_DIRT_LEVEL: Addr = Addr::named("VEHICLE::_GET_INTERIOR_DIRT_LEVEL");
        pub const _GET_LIGHTS_STATE: Addr = Addr::named("VEHICLE::_GET_LIGHTS_STATE");
        pub const _GET_MOD_ITEMS_FOR_SLOT: Addr = Addr::named("VEHICLE::_GET_MOD_ITEMS_FOR_SLOT");
        pub const _GET_MOD_ITEMS_IN_SLOT_ON_VEHICLE: Addr = Addr::named("VEHICLE::_GET_MOD_ITEMS_IN_SLOT_ON_VEHICLE");
        pub const _GET_MOD_ITEMS_ON_VEHICLE: Addr = Addr::named("VEHICLE::_GET_MOD_ITEMS_ON_VEHICLE");
        pub const _GET_MOD_ITEM_LINKED_ITEMS: Addr = Addr::named("VEHICLE::_GET_MOD_ITEM_LINKED_ITEMS");
        pub const _GET_MOD_KIT_ITEMS: Addr = Addr::named("VEHICLE::_GET_MOD_KIT_ITEMS");
        pub const _GET_MOD_SLOTS_FOR_VEHICLE: Addr = Addr::named("VEHICLE::_GET_MOD_SLOTS_FOR_VEHICLE");
        pub const _GET_MUD_LEVEL: Addr = Addr::named("VEHICLE::_GET_MUD_LEVEL");
        pub const _GET_POSSIBLE_PRESETS_FOR_VEHICLE: Addr = Addr::named("VEHICLE::_GET_POSSIBLE_PRESETS_FOR_VEHICLE");
        pub const _GET_PREDEFINED_VEHICLE_HASH: Addr = Addr::named("VEHICLE::_GET_PREDEFINED_VEHICLE_HASH");
        pub const _GET_VEHICLE_CHILD_MOD_ITEMS: Addr = Addr::named("VEHICLE::_GET_VEHICLE_CHILD_MOD_ITEMS");
        pub const _GET_VEHICLE_MAKE_TEXT_FROM_MODEL: Addr = Addr::named("VEHICLE::_GET_VEHICLE_MAKE_TEXT_FROM_MODEL");
        pub const _GET_VEHICLE_MOD_ITEM_SLOT: Addr = Addr::named("VEHICLE::_GET_VEHICLE_MOD_ITEM_SLOT");
        pub const _GET_VEHICLE_PETROL_CAPACITY_AND_LEVEL: Addr = Addr::named("VEHICLE::_GET_VEHICLE_PETROL_CAPACITY_AND_LEVEL");
        pub const _GET_VEHICLE_WINDOW_TINT: Addr = Addr::named("VEHICLE::_GET_VEHICLE_WINDOW_TINT");
        pub const _IS_LAW_ENFORCEMENT_VEHICLE: Addr = Addr::named("VEHICLE::_IS_LAW_ENFORCEMENT_VEHICLE");
        pub const _IS_THIS_MODEL_A_JETSKI: Addr = Addr::named("VEHICLE::_IS_THIS_MODEL_A_JETSKI");
        pub const _REMOVE_MOD_ITEM_FROM_VEHICLE: Addr = Addr::named("VEHICLE::_REMOVE_MOD_ITEM_FROM_VEHICLE");
        pub const _SET_EMERGENCY_VEHICLE_SIREN_STATE: Addr = Addr::named("VEHICLE::_SET_EMERGENCY_VEHICLE_SIREN_STATE");
        pub const _SET_INTERIOR_DIRT_LEVEL: Addr = Addr::named("VEHICLE::_SET_INTERIOR_DIRT_LEVEL");
        pub const _SET_LIGHTS_STATE: Addr = Addr::named("VEHICLE::_SET_LIGHTS_STATE");
        pub const _SET_MUD_LEVEL_FOR_VEHICLE: Addr = Addr::named("VEHICLE::_SET_MUD_LEVEL_FOR_VEHICLE");
        pub const _SET_PETROL_LEVEL_FRACTION: Addr = Addr::named("VEHICLE::_SET_PETROL_LEVEL_FRACTION");
        pub const _SET_VEHICLE_SPECIAL_LIGHTS: Addr = Addr::named("VEHICLE::_SET_VEHICLE_SPECIAL_LIGHTS");
    }
    pub mod WATER {
        use crate::modaddr::Addr;
        pub const GET_WATER_HEIGHT: Addr = Addr::named("WATER::GET_WATER_HEIGHT");
    }
    pub mod WEAPON {
        use crate::modaddr::Addr;
        pub const GET_BEST_PED_WEAPON: Addr = Addr::named("WEAPON::GET_BEST_PED_WEAPON");
        pub const GET_MAX_AMMO: Addr = Addr::named("WEAPON::GET_MAX_AMMO");
        pub const GET_PED_AMMO_BY_TYPE: Addr = Addr::named("WEAPON::GET_PED_AMMO_BY_TYPE");
        pub const GET_PED_AMMO_TYPE_FROM_WEAPON: Addr = Addr::named("WEAPON::GET_PED_AMMO_TYPE_FROM_WEAPON");
        pub const GET_SELECTED_PED_WEAPON: Addr = Addr::named("WEAPON::GET_SELECTED_PED_WEAPON");
        pub const HAS_PED_GOT_WEAPON: Addr = Addr::named("WEAPON::HAS_PED_GOT_WEAPON");
        pub const IS_PED_ARMED: Addr = Addr::named("WEAPON::IS_PED_ARMED");
        pub const IS_PED_CARRYING_WEAPON: Addr = Addr::named("WEAPON::IS_PED_CARRYING_WEAPON");
        pub const IS_WEAPON_PISTOL: Addr = Addr::named("WEAPON::IS_WEAPON_PISTOL");
        pub const IS_WEAPON_RIFLE: Addr = Addr::named("WEAPON::IS_WEAPON_RIFLE");
        pub const IS_WEAPON_SHOTGUN: Addr = Addr::named("WEAPON::IS_WEAPON_SHOTGUN");
        pub const IS_WEAPON_VALID: Addr = Addr::named("WEAPON::IS_WEAPON_VALID");
        pub const SET_CURRENT_PED_WEAPON: Addr = Addr::named("WEAPON::SET_CURRENT_PED_WEAPON");
        pub const SET_PED_AMMO_BY_TYPE: Addr = Addr::named("WEAPON::SET_PED_AMMO_BY_TYPE");
        pub const _GIVE_WEAPON_COLLECTION_TO_PED: Addr = Addr::named("WEAPON::_GIVE_WEAPON_COLLECTION_TO_PED");
        pub const _GIVE_WEAPON_TO_PED_WITH_OPTIONS: Addr = Addr::named("WEAPON::_GIVE_WEAPON_TO_PED_WITH_OPTIONS");
    }
}

/// Functions, globals and vtables of the title that VISE has no name for.
#[allow(dead_code)]
pub mod internal {
    use crate::modaddr::Addr;
    pub const APPENDED_NOTIFY: Addr = Addr::named("APPENDED_NOTIFY");
    pub const ARCHETYPE_KEYS: Addr = Addr::named("ARCHETYPE_KEYS");
    pub const ARCHETYPE_STORE: Addr = Addr::named("ARCHETYPE_STORE");
    pub const ARRAY_STORE: Addr = Addr::named("ARRAY_STORE");
    pub const BANK_FIGURE: Addr = Addr::named("BANK_FIGURE");
    pub const BLIP_POOL: Addr = Addr::named("BLIP_POOL");
    pub const BOX_ASK: Addr = Addr::named("BOX_ASK");
    pub const BOX_OF: Addr = Addr::named("BOX_OF");
    pub const BUCKET_COUNT: Addr = Addr::named("BUCKET_COUNT");
    pub const CLASS_SIGNATURES: Addr = Addr::named("CLASS_SIGNATURES");
    pub const COMMAND_LOCK: Addr = Addr::named("COMMAND_LOCK");
    pub const DOOR_TABLE: Addr = Addr::named("DOOR_TABLE");
    pub const DRAWABLE_STORE: Addr = Addr::named("DRAWABLE_STORE");
    pub const DRAWABLE_VTABLE: Addr = Addr::named("DRAWABLE_VTABLE");
    pub const EFFECTS_BY_NAME: Addr = Addr::named("EFFECTS_BY_NAME");
    pub const EFFECT_BASE: Addr = Addr::named("EFFECT_BASE");
    pub const ENTITY_HANDLE: Addr = Addr::named("ENTITY_HANDLE");
    pub const ENTITY_OF: Addr = Addr::named("ENTITY_OF");
    pub const FIELD_NOTIFY: Addr = Addr::named("FIELD_NOTIFY");
    pub const FIND_INVENTORY: Addr = Addr::named("FIND_INVENTORY");
    pub const FIND_ITEM: Addr = Addr::named("FIND_ITEM");
    pub const FIND_REQUEST: Addr = Addr::named("FIND_REQUEST");
    pub const FOCUS_GAINED: Addr = Addr::named("FOCUS_GAINED");
    pub const FOCUS_LOST: Addr = Addr::named("FOCUS_LOST");
    pub const FRAGMENT_STORE: Addr = Addr::named("FRAGMENT_STORE");
    pub const GARAGE_COUNT: Addr = Addr::named("GARAGE_COUNT");
    pub const GARAGE_LIST: Addr = Addr::named("GARAGE_LIST");
    pub const GARAGE_SAFEHOUSES: Addr = Addr::named("GARAGE_SAFEHOUSES");
    pub const GARAGE_STORED: Addr = Addr::named("GARAGE_STORED");
    pub const GLOBAL_TYPES: Addr = Addr::named("GLOBAL_TYPES");
    pub const HANDLE_POOL: Addr = Addr::named("HANDLE_POOL");
    pub const HUD_LOG: Addr = Addr::named("HUD_LOG");
    pub const HUD_TABLE: Addr = Addr::named("HUD_TABLE");
    pub const INTERIOR_POOL: Addr = Addr::named("INTERIOR_POOL");
    pub const INVENTORIES: Addr = Addr::named("INVENTORIES");
    pub const ITEM_DB: Addr = Addr::named("ITEM_DB");
    pub const KEY_TABLES: Addr = Addr::named("KEY_TABLES");
    pub const KEY_TABLE_SHOWN: Addr = Addr::named("KEY_TABLE_SHOWN");
    pub const KIND_CHECK: Addr = Addr::named("KIND_CHECK");
    pub const LABEL_VTABLE: Addr = Addr::named("LABEL_VTABLE");
    pub const LOCK: Addr = Addr::named("LOCK");
    pub const LOOK_ATTACH_PED: Addr = Addr::named("LOOK_ATTACH_PED");
    pub const LOOK_COLLECTIONS: Addr = Addr::named("LOOK_COLLECTIONS");
    pub const LOOK_COPY20: Addr = Addr::named("LOOK_COPY20");
    pub const LOOK_COPY4: Addr = Addr::named("LOOK_COPY4");
    pub const LOOK_DESTROY_NOP: Addr = Addr::named("LOOK_DESTROY_NOP");
    pub const LOOK_FILL_ITEM: Addr = Addr::named("LOOK_FILL_ITEM");
    pub const LOOK_NEW_INV: Addr = Addr::named("LOOK_NEW_INV");
    pub const LOOK_ON_BUILT: Addr = Addr::named("LOOK_ON_BUILT");
    pub const LOOK_ON_FAILED_FREE: Addr = Addr::named("LOOK_ON_FAILED_FREE");
    pub const MOD_COMPONENT: Addr = Addr::named("MOD_COMPONENT");
    pub const OBJECT_POOL: Addr = Addr::named("OBJECT_POOL");
    pub const OUTFIT_COLLECTION_REQUEST: Addr = Addr::named("OUTFIT_COLLECTION_REQUEST");
    pub const PAD_AT_REST: Addr = Addr::named("PAD_AT_REST");
    pub const PAD_RIGHT_STICK: Addr = Addr::named("PAD_RIGHT_STICK");
    pub const PED_POOL: Addr = Addr::named("PED_POOL");
    pub const PED_RESOLVE: Addr = Addr::named("PED_RESOLVE");
    pub const PHONE_SCRIPT_EVENTS: Addr = Addr::named("PHONE_SCRIPT_EVENTS");
    pub const PLATE_APPLY: Addr = Addr::named("PLATE_APPLY");
    pub const PLATE_DATA: Addr = Addr::named("PLATE_DATA");
    pub const PLATE_GET: Addr = Addr::named("PLATE_GET");
    pub const PLATE_SET: Addr = Addr::named("PLATE_SET");
    pub const PLAYER_INFO: Addr = Addr::named("PLAYER_INFO");
    pub const PROMPT_TYPES: Addr = Addr::named("PROMPT_TYPES");
    pub const RAY_FRAME_RECORDS: Addr = Addr::named("RAY_FRAME_RECORDS");
    pub const ROOM_CHECK: Addr = Addr::named("ROOM_CHECK");
    pub const SAVE_RING: Addr = Addr::named("SAVE_RING");
    pub const SAVE_RING_COUNT: Addr = Addr::named("SAVE_RING_COUNT");
    pub const SAVE_RING_INDEX: Addr = Addr::named("SAVE_RING_INDEX");
    pub const SAVE_SLOT0: Addr = Addr::named("SAVE_SLOT0");
    pub const SAVE_SLOT1: Addr = Addr::named("SAVE_SLOT1");
    pub const SAVE_SLOT2: Addr = Addr::named("SAVE_SLOT2");
    pub const SAVE_SLOT3: Addr = Addr::named("SAVE_SLOT3");
    pub const SAVE_SLOT_POINTER0: Addr = Addr::named("SAVE_SLOT_POINTER0");
    pub const SAVE_SLOT_POINTER1: Addr = Addr::named("SAVE_SLOT_POINTER1");
    pub const SAVE_STATE: Addr = Addr::named("SAVE_STATE");
    pub const SCRIPT_ENTITIES: Addr = Addr::named("SCRIPT_ENTITIES");
    pub const SCRIPT_NEW: Addr = Addr::named("SCRIPT_NEW");
    pub const SCRIPT_OWNER: Addr = Addr::named("SCRIPT_OWNER");
    pub const SHADER_COMPONENT: Addr = Addr::named("SHADER_COMPONENT");
    pub const STATES: Addr = Addr::named("STATES");
    pub const STREAMING_TASKS: Addr = Addr::named("STREAMING_TASKS");
    pub const STREAMING_TASKS_START: Addr = Addr::named("STREAMING_TASKS_START");
    pub const TASK_PIN: Addr = Addr::named("TASK_PIN");
    pub const TASK_UNPIN: Addr = Addr::named("TASK_UNPIN");
    pub const TEXT_GET: Addr = Addr::named("TEXT_GET");
    pub const TEXT_MAKE: Addr = Addr::named("TEXT_MAKE");
    pub const TEXT_RELEASE: Addr = Addr::named("TEXT_RELEASE");
    pub const THREAD_VTABLE_BASE: Addr = Addr::named("THREAD_VTABLE_BASE");
    pub const THREAD_VTABLE_POOLED: Addr = Addr::named("THREAD_VTABLE_POOLED");
    pub const THREAD_VTABLE_STORY: Addr = Addr::named("THREAD_VTABLE_STORY");
    pub const TYPE_FILE_STORE: Addr = Addr::named("TYPE_FILE_STORE");
    pub const UNLOCK: Addr = Addr::named("UNLOCK");
    pub const UNLOCK_GATE: Addr = Addr::named("UNLOCK_GATE");
    pub const UPDATE_TASKS: Addr = Addr::named("UPDATE_TASKS");
    pub const VEG_MODIFIERS: Addr = Addr::named("VEG_MODIFIERS");
    pub const VEHICLE_EXTENSION: Addr = Addr::named("VEHICLE_EXTENSION");
    pub const VEHICLE_OF_HANDLE: Addr = Addr::named("VEHICLE_OF_HANDLE");
    pub const VEHICLE_POOL_OWNER: Addr = Addr::named("VEHICLE_POOL_OWNER");
    pub const WIDGET_SEND: Addr = Addr::named("WIDGET_SEND");
}
