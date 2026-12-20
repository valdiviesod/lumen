// Copyright 2024 sdk66 (@sdk66)
// SPDX-License-Identifier: GPL-2.0-or-later

#ifdef ENABLE_RGB_MATRIX_RGBR_PLAY
RGB_MATRIX_EFFECT(RGBR_PLAY)
#    ifdef RGB_MATRIX_CUSTOM_EFFECT_IMPLS

bool RGBR_PLAY(effect_params_t *params) {
    RGB_MATRIX_USE_LIMITS(led_min, led_max);

    extern void rgbrec_play(uint8_t led_min, uint8_t led_max);
    rgbrec_play(led_min, led_max);

    return rgb_matrix_check_finished_leds(led_max);
}

#    endif // RGB_MATRIX_CUSTOM_EFFECT_IMPLS
#endif

// Lumen: colours streamed from the PC (screen sync), scaled by the keyboard's brightness.
RGB_MATRIX_EFFECT(LUMEN_HOST)
#ifdef RGB_MATRIX_CUSTOM_EFFECT_IMPLS
#    include "lumen_host.h"
bool LUMEN_HOST(effect_params_t *params) {
    RGB_MATRIX_USE_LIMITS(led_min, led_max);
    uint16_t v = rgb_matrix_get_val();
    for (uint8_t i = led_min; i < led_max; i++) {
        rgb_t c = lumen_host_color(i);
        rgb_matrix_set_color(i, c.r * v / 255, c.g * v / 255, c.b * v / 255);
    }
    return rgb_matrix_check_finished_leds(led_max);
}
#endif
