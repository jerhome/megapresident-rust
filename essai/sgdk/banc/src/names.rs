//! Values noted by the bench, in order, shared with the driver: name, and the value expected of both sides if known
//! (two sides that are wrong in the same way would otherwise pass).

pub const VALUES: [(&str, Option<u32>); 27] = [
    (
        "bench_draw : 5 VDP_loadTileSet et VDP_setTileMapEx",
        Some(0x3F),
    ),
    ("userTileMaxIndex", None),
    ("palette_black, somme de 64 couleurs", Some(0)),
    ("art_title.tilemap->w", Some(40)),
    ("art_title.tilemap->h", Some(16)),
    ("ts_ui_font.numTile", None),
    ("pal_ui_text.data, somme", None),
    ("sizeof(sfx_ok)", Some(3072)),
    ("PAL_isDoingFade au départ", Some(1)),
    ("images du fondu", None),
    ("PAL_isDoingFade à la fin", Some(0)),
    (
        "JOY_readJoypad(JOY_1), touches posées par le pilote",
        Some(JOYPAD as u32),
    ),
    ("getTick, écart sur 2 images", Some(12)),
    ("IS_PAL_SYSTEM", Some(1)),
    ("SRAM, octet 0x1234", Some(0xA5)),
    ("SRAM, octet 0x1235", Some(0x5A)),
    ("XGM2_playPCMEx, canal libre", Some(1)),
    ("XGM2_isPlayingPCM(SOUND_PCM_CH2_MSK)", Some(2)),
    ("XGM2_playPCMEx, priorité trop basse", Some(0)),
    ("pointeur rendu par le C, valeur pointée", Some(0x3003)),
    ("bool rendu par le C, 0 et bits hauts sales", Some(0)),
    ("bool rendu par le C, 1 et bits hauts sales", Some(1)),
    ("u16 rendu par le C, bits hauts sales", Some(0x1234)),
    ("rappel appelé par le C", Some(0x1985)),
    ("SYS_doVBlankProcess", None),
    ("palette de art_title, longueur", Some(16)),
    ("pointeur rendu au C, valeur pointée", Some(0x4004)),
];

/// Buttons written by the driver in the state of SGDK: more than 8 bits.
pub const JOYPAD: u16 = 0x08A5;
