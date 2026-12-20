// Copyright 2024 sdk66 (@sdk66)
// Copyright 2026 R65 tri-mode port
// SPDX-License-Identifier: GPL-2.0-or-later

#include QMK_KEYBOARD_H
#include "rgb_record/rgb_record.h"

enum layers {
    _BL = 0,
    _FL,
    _MBL,
    _MFL,
    _DEFA,
};

// Knob press: 1 click = mute, 2 = next track, 3 = previous track, hold = play/pause.
enum { TD_KNOB };

static void knob_finished(tap_dance_state_t *state, void *user_data) {
    uint16_t kc = KC_NO;
    if (state->count == 1) {
        kc = state->pressed ? KC_MPLY : KC_MUTE;
    } else if (state->count == 2) {
        kc = KC_MNXT;
    } else if (state->count >= 3) {
        kc = KC_MPRV;
    }
    if (kc != KC_NO) tap_code_delay(kc, 10);
}

tap_dance_action_t tap_dance_actions[] = {
    [TD_KNOB] = ACTION_TAP_DANCE_FN_ADVANCED(NULL, knob_finished, NULL),
};

#ifdef CAPS_WORD_ENABLE
// Caps Word for a French AZERTY host layout (QMK's default assumes US QWERTY).
// Letters are shifted: KC_A..KC_Z except KC_M (',' on AZERTY), plus KC_SCLN ('m').
// Kept unshifted: the digit row (é è _ ç à … would turn into digits), backspace, delete.
bool caps_word_press_user(uint16_t keycode) {
    switch (keycode) {
        case KC_A ... KC_L:
        case KC_N ... KC_Z:
        case KC_SCLN:
            add_weak_mods(MOD_BIT(KC_LSFT));
            return true;
        case KC_1 ... KC_0:
        case KC_BSPC:
        case KC_DEL:
            return true;
        default:
            return false;
    }
}
#endif

// Knob on the base layer, by held modifier:
//   none: volume (encoder map) | Ctrl: screen brightness | Shift: horizontal scroll
//   Meta: previous/next virtual desktop (KDE Meta+Ctrl+Left/Right)
bool process_record_keymap(uint16_t keycode, keyrecord_t *record) { // called by r65_trimode.c
    if (IS_ENCODEREVENT(record->event) && record->event.pressed && (keycode == KC_VOLU || keycode == KC_VOLD)) {
        bool    cw   = keycode == KC_VOLU;
        uint8_t mods = get_mods();
        if (mods & MOD_MASK_CTRL) {
            del_mods(MOD_MASK_CTRL);
            tap_code_delay(cw ? KC_BRIU : KC_BRID, 10);
            set_mods(mods);
            return false;
        }
        if (mods & MOD_MASK_SHIFT) {
            del_mods(MOD_MASK_SHIFT);
            tap_code_delay(cw ? MS_WHLR : MS_WHLL, 10);
            set_mods(mods);
            return false;
        }
        if (mods & MOD_MASK_GUI) {
            tap_code16_delay(cw ? C(KC_RGHT) : C(KC_LEFT), 10);
            return false;
        }
    }
    return true;
}

// Mac layout disabled (Fn+S removed): if an older firmware left Mac as the saved default layer, go back to Windows.
void keyboard_post_init_user(void) {
    if (get_highest_layer(default_layer_state) == _MBL) set_single_persistent_default_layer(_BL);
}

// ANSI layers. Base layer = the stock RK firmware's layer 0, read from this keyboard over VIA.
// clang-format off
const uint16_t PROGMEM keymaps[][MATRIX_ROWS][MATRIX_COLS] = {
    [_BL] = LAYOUT_ansi( /* win base */
        KC_ESC,  KC_1,    KC_2,    KC_3,    KC_4,    KC_5,    KC_6,    KC_7,    KC_8,    KC_9,    KC_0,    KC_MINS, KC_EQL,  KC_BSPC, TD(TD_KNOB),
        KC_TAB,  KC_Q,    KC_W,    KC_E,    KC_R,    KC_T,    KC_Y,    KC_U,    KC_I,    KC_O,    KC_P,    KC_LBRC, KC_RBRC, KC_BSLS, KC_DEL,
        KC_CAPS, KC_A,    KC_S,    KC_D,    KC_F,    KC_G,    KC_H,    KC_J,    KC_K,    KC_L,    KC_SCLN, KC_QUOT, KC_ENT,  KC_PGUP,
        KC_LSFT, KC_Z,    KC_X,    KC_C,    KC_V,    KC_B,    KC_N,    KC_M,    KC_COMM, KC_DOT,  KC_SLSH, KC_RSFT, KC_UP,   KC_PGDN,
        KC_LCTL, KC_LALT, KC_LGUI, KC_SPC,  KC_RALT, MO(_FL), KC_LEFT, KC_DOWN, KC_RGHT
    ),
    [_FL] = LAYOUT_ansi( /* win fn */
        KC_GRV,  KC_F1,   KC_F2,   KC_F3,   KC_F4,   KC_F5,   KC_F6,   KC_F7,   KC_F8,   KC_F9,   KC_F10,  KC_F11,  KC_F12,  _______, _______,
        _______, KC_BT1,  KC_BT2,  KC_BT3,  _______, _______, _______, _______, _______, MO(_DEFA), KC_2G4, KC_HOME, KC_SCRL, HS_BATQ, KC_INS,
        _______, XXXXXXX, XXXXXXX, _______, _______, HS_GAME, _______, _______, _______, MO(_DEFA), _______, KC_PSCR, RM_NEXT, KC_PAUS,
        _______, _______, _______, _______, _______, NK_TOGG, _______, _______, RM_HUEU, _______, _______, MO(_DEFA), RM_VALU, KC_END,
        _______, _______, GU_TOGG, EE_CLR,  _______, _______, RM_SPDD, RM_VALD, RM_SPDU
    ),
    [_MBL] = LAYOUT_ansi( /* mac base */
        KC_ESC,  KC_1,    KC_2,    KC_3,    KC_4,    KC_5,    KC_6,    KC_7,    KC_8,    KC_9,    KC_0,    KC_MINS, KC_EQL,  KC_BSPC, TD(TD_KNOB),
        KC_TAB,  KC_Q,    KC_W,    KC_E,    KC_R,    KC_T,    KC_Y,    KC_U,    KC_I,    KC_O,    KC_P,    KC_LBRC, KC_RBRC, KC_BSLS, KC_DEL,
        KC_CAPS, KC_A,    KC_S,    KC_D,    KC_F,    KC_G,    KC_H,    KC_J,    KC_K,    KC_L,    KC_SCLN, KC_QUOT, KC_ENT,  KC_PGUP,
        KC_LSFT, KC_Z,    KC_X,    KC_C,    KC_V,    KC_B,    KC_N,    KC_M,    KC_COMM, KC_DOT,  KC_SLSH, KC_RSFT, KC_UP,   KC_PGDN,
        KC_LCTL, KC_LGUI, KC_LALT, KC_SPC,  KC_RGUI, MO(_MFL), KC_LEFT, KC_DOWN, KC_RGHT
    ),
    [_MFL] = LAYOUT_ansi( /* mac fn */
        KC_GRV,  KC_F1,   KC_F2,   KC_F3,   KC_F4,   KC_F5,   KC_F6,   KC_F7,   KC_F8,   KC_F9,   KC_F10,  KC_F11,  KC_F12,  _______, _______,
        _______, KC_BT1,  KC_BT2,  KC_BT3,  _______, _______, _______, _______, _______, MO(_DEFA), KC_2G4, KC_HOME, KC_SCRL, HS_BATQ, KC_INS,
        _______, TO(_BL), XXXXXXX, _______, _______, HS_GAME, _______, _______, _______, MO(_DEFA), _______, KC_PSCR, RM_NEXT, KC_PAUS,
        _______, _______, _______, _______, _______, NK_TOGG, _______, _______, RM_HUEU, _______, _______, MO(_DEFA), RM_VALU, KC_END,
        _______, _______, _______, EE_CLR,  _______, _______, RM_SPDD, RM_VALD, RM_SPDU
    ),
    [_DEFA] = LAYOUT_ansi( /* Fn + O/L/RShift: bootloader & factory tests */
        QK_BOOT, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______,
        _______, _______, BT_TEST, _______, _______, _______, _______, _______, _______, KC_TEST, _______, _______, _______, _______, _______,
        _______, _______, _______, _______, _______, _______, _______, _______, _______, KC_TEST, _______, _______, _______, _______,
        _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______, _______,
        _______, _______, _______, _______, _______, _______, _______, _______, _______
    ),
};

const uint16_t PROGMEM rgbrec_default_effects[RGBREC_CHANNEL_NUM][MATRIX_ROWS][MATRIX_COLS] = {
    [0] = LAYOUT_ansi(
        ________, ________, ________, ________, ________, ________, ________, ________, ________, ________, ________, ________, ________, ________, ________,
        ________, ________, ________, ________, ________, ________, ________, ________, ________, ________, ________, ________, ________, ________, ________,
        ________, ________, ________, ________, ________, ________, ________, ________, ________, ________, ________, ________, ________, ________,
        ________, ________, ________, ________, ________, ________, ________, ________, ________, ________, ________, ________, ________, ________,
        ________, ________, ________, ________, ________, ________, ________, ________, ________
    ),
};

#ifdef ENCODER_MAP_ENABLE
const uint16_t PROGMEM encoder_map[][NUM_ENCODERS][NUM_DIRECTIONS] = {
    [_BL]   = {ENCODER_CCW_CW(KC_VOLD, KC_VOLU)},
    [_FL]   = {ENCODER_CCW_CW(RM_VALD, RM_VALU)}, // Fn + knob: backlight brightness
    [_MBL]  = {ENCODER_CCW_CW(KC_VOLD, KC_VOLU)},
    [_MFL]  = {ENCODER_CCW_CW(_______, _______)},
    [_DEFA] = {ENCODER_CCW_CW(_______, _______)},
};
#endif
// clang-format on
