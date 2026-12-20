#include QMK_KEYBOARD_H
#include "raw_hid.h"
#include "lumen_host.h"

static rgb_t    host_buf[RGB_MATRIX_LED_COUNT];
static bool     host_active = false;
static uint32_t host_time   = 0;

rgb_t lumen_host_color(uint8_t i) {
    return i < RGB_MATRIX_LED_COUNT ? host_buf[i] : (rgb_t){0, 0, 0};
}

static void host_stop(void) {
    if (host_active) {
        host_active = false;
        rgb_matrix_reload_from_eeprom(); // restores the user's saved effect without writing anything
    }
}

void lumen_host_task(void) {
    if (host_active && timer_elapsed32(host_time) > LUMEN_TIMEOUT) host_stop();
}

bool lumen_host_command(uint8_t *d, uint8_t length) {
    if (length < 32) return false;
    switch (d[0]) {
        case LUMEN_CMD_FRAME: {
            uint8_t start = d[1], n = d[2] > 9 ? 9 : d[2];
            for (uint8_t i = 0; i < n; i++) {
                uint8_t k = start + i;
                if (k < RGB_MATRIX_LED_COUNT) host_buf[k] = (rgb_t){d[3 + i * 3], d[4 + i * 3], d[5 + i * 3]};
            }
            host_time = timer_read32();
            if (!host_active) {
                host_active = true;
                rgb_matrix_mode_noeeprom(RGB_MATRIX_CUSTOM_LUMEN_HOST);
            }
            return true; // no reply: keeps the HID pipe free at 30+ fps
        }
        case LUMEN_CMD_STOP:
            host_stop();
            raw_hid_send(d, length);
            return true;
        case LUMEN_CMD_INFO:
            d[1] = 'L'; d[2] = 'M'; d[3] = LUMEN_PROTO; d[4] = RGB_MATRIX_LED_COUNT; d[5] = host_active;
            raw_hid_send(d, length);
            return true;
        case LUMEN_CMD_LEDS: {
            uint8_t start = d[1], n = d[2] > 9 ? 9 : d[2];
            for (uint8_t i = 0; i < n; i++) {
                uint8_t k = start + i;
                bool    ok = k < RGB_MATRIX_LED_COUNT;
                d[3 + i * 3] = ok ? g_led_config.point[k].x : 0xFF;
                d[4 + i * 3] = ok ? g_led_config.point[k].y : 0xFF;
                d[5 + i * 3] = ok ? g_led_config.flags[k] : 0;
            }
            raw_hid_send(d, length);
            return true;
        }
    }
    return false;
}
