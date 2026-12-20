// Copyright 2024 sdk66 (@sdk66)
// SPDX-License-Identifier: GPL-2.0-or-later

#include QMK_KEYBOARD_H
#include "nvm_eeprom_eeconfig_internal.h" // EECONFIG_USER_DATABLOCK (moved in QMK 0.28+)
#include "wls/wls.h"
#include "rgb_record/rgb_record.h"
#include "rgb_record/rgb_rgblight.h"

#ifdef WIRELESS_ENABLE
#    include "wireless.h"
#    include "usb_main.h"
#    include "lowpower.h"
#    include "rgb_matrix_blink.h"
#endif

#ifdef GPIO_UART_ENABLE
#include "iprint.h"
#include <stdarg.h>
#define DEBUG(...) iprintf(__VA_ARGS__)
#else
#define DEBUG(...)
#endif

enum layers {
    _BL = 0,
    _FL,
    _MBL,
    _MFL,
    _DEFA, 
};

typedef union {
    uint32_t raw;
    struct {
        uint8_t devs : 3;
        uint8_t last_btdevs : 3;
        uint8_t DEB_flag: 1;
        uint8_t light_level: 1; 

        uint8_t sleep_timeout : 3;
        uint8_t record_channel : 2;

        uint8_t record_last_mode;
        uint8_t now_brightness;
    };
} confinfo_t;
confinfo_t confinfo;

typedef struct {
    bool active;
    uint32_t timer;
    uint32_t interval;
    uint32_t times;
    uint8_t index;
    RGB rgb;
    void (*blink_cb)(uint8_t);
} hs_rgb_indicator_t;

void hs_reset_settings(void);
void matrix_init_user(void);
bool hs_side_light_switch(void);
void set_pin_status(uint32_t pin, uint8_t status);
void all_led_off(void);
void hs_usb_charing_switch(void);
void hs_rgb_blink_hook_user(void);

#define keymap_is_mac_system() ((get_highest_layer(default_layer_state) == _MBL))

uint32_t post_init_timer      = 0x00;
bool charging_state           = false;
bool bat_full_flag            = false;
static uint32_t ee_clr_timer  = 0;
bool test_white_light_flag    = false;
bool hs_rgb_blink_flag        = false;
bool lower_sleep = false;
/* Game mode (Fn+G, HS_GAME): see process_record_kb. Not saved: the keyboard always starts with it
 * off, as SOCD is banned in some games (CS2). */
static bool hs_game_mode = false;
bool no_record_fg;
bool hs_frequency_test        = false;
bool im_test_rate_flag        = false;
static bool linker_ok         = false;

HSV start_hsv;
HSV once_hsv;
RGB rgb_test_open;

void bat_indicators_hook(uint8_t index);
void ind_indicators_hook(uint8_t index);
void nkr_indicators_hook(uint8_t index);
blink_rgb_t blink_rgbs[RGB_MATRIX_BLINK_COUNT] = {
    {.index = HS_RGB_BLINK_INDEX_SYS_WIN, .interval = 250, .times = 1, .color = {.r = 0xFF, .g = 0xFF, .b = 0xFF}, .blink_cb = NULL},
    {.index = HS_RGB_BLINK_INDEX_SYS_MAC, .interval = 250, .times = 1, .color = {.r = 0xFF, .g = 0xFF, .b = 0xFF}, .blink_cb = NULL},
    {.index = RGB_MATRIX_BLINK_INDEX_BAT, .interval = 250, .times = 3, .color = {.r = 0x00, .g = 0x00, .b = 0x00}, .blink_cb = bat_indicators_hook},
    {.index = RGB_MATRIX_BLINK_INDEX_IND, .interval = 250, .times = 3, .color = {.r = 0x00, .g = 0x00, .b = 0x00}, .blink_cb = ind_indicators_hook},
    {.index = RGB_MATRIX_BLINK_INDEX_ALL, .interval = 250, .times = 3, .color = {.r = WIITE_B, .g = 0x00, .b = 0x00}, .blink_cb = nkr_indicators_hook},
};

void nkr_indicators_hook(uint8_t index) {
    if (index == RGB_MATRIX_BLINK_INDEX_ALL) {
        if ((blink_rgbs[RGB_MATRIX_BLINK_COUNT - 1].color.r == WIITE_B) && (blink_rgbs[RGB_MATRIX_BLINK_COUNT - 1].color.g == 0x00) && (blink_rgbs[RGB_MATRIX_BLINK_COUNT - 1].color.b == 0x00)) {
            if (rgb_matrix_blink_set_color(index, 0x00, 0x00, WIITE_B) != true) {
                dprintf("RGB_BLUE again\n");
            }
            rgb_matrix_blink_set_times(index, 1);
            rgb_matrix_blink_set(index);
            dprintf("GREEM\r\n");
        } else if ((blink_rgbs[RGB_MATRIX_BLINK_COUNT - 1].color.r == 0x00) && (blink_rgbs[RGB_MATRIX_BLINK_COUNT - 1].color.g == 0x00) && (blink_rgbs[RGB_MATRIX_BLINK_COUNT - 1].color.b == WIITE_B)) {
            if (rgb_matrix_blink_set_color(index, 0x00, WIITE_B, 0x00) != true) {
                dprintf("RGB_GREEN again\n");
            }
            rgb_matrix_blink_set_times(index, 1);
            rgb_matrix_blink_set(index);
            dprintf("BLUE\r\n");
        }
    }
}

uint32_t battery_process_time = 0;
void bat_indicators_hook(uint8_t index) {
    
    static bool bat_flip = true;

    // charging_state = 0;
    // bat_full_flag = 0;
    // *md_getp_bat() = BATTERY_CAPACITY_LOW;

    if (charging_state && ( (bat_full_flag))) { // power full
        hs_rgb_blink_flag = false;
        battery_process_time = 0;
        bat_flip = true;
        rgb_matrix_blink_set_color(index, 0x00, 0x00, 0x00);
        rgb_matrix_blink_set_interval_times(index, 10, 0xFF); // led off
    } else if (charging_state) { // charing...
        hs_rgb_blink_flag = false;
        battery_process_time = 0;
        bat_flip = true;
        rgb_matrix_blink_set_color(index, 0xFF, 0x00, 0x00);
        rgb_matrix_blink_set_interval_times(index, 10, 0xFF); 
    } else if (*md_getp_bat() <= BATTERY_CAPACITY_LOW) { // low power
        hs_rgb_blink_flag = false;
        if (bat_flip) {
            rgb_matrix_blink_set_color(index, 0xFF, 0x00, 0x00);
            rgb_matrix_blink_set_interval_times(index, 500, 1);
        } else {
            rgb_matrix_blink_set_color(index, 0x00, 0x00, 0x00);
            rgb_matrix_blink_set_interval_times(index, 500, 0xFF); 
        }
        // bat_flip = !bat_flip;

        if (*md_getp_bat() <= BATTERY_CAPACITY_STOP) {
            if (!battery_process_time) {
                battery_process_time = timer_read32();
            }

            if (battery_process_time && timer_elapsed32(battery_process_time) > 19000) { 
                clear_keyboard();
                DEBUG("Enter low power mode\r\n");
                if (battery_process_time && timer_elapsed32(battery_process_time) > 20000) {
                    clear_keyboard();
                    battery_process_time = 0;
                    lower_sleep          = true;
                    md_send_devctrl(MD_SND_CMD_DEVCTRL_USB);
                    lpwr_set_timeout_manual(true);
                } 
            }
        }
    } else {
        hs_rgb_blink_flag = true;
        battery_process_time = 0;
        bat_flip = true;
        rgb_matrix_blink_set_color(index, 0x00, 0x00, 0x00);
        rgb_matrix_blink_set_interval_times(index, 300, 0xFF); // led off
    }

    rgb_matrix_blink_set(index);
}

typedef enum {
    ind_state_none = 0,
    ind_state_exec,
    ind_state_blink3,
    ind_state_blinkon,
    ind_state_blinkoff,
} ind_status_t;

ind_status_t ind_status = ind_state_none;

void ind_indicators_hook(uint8_t index) {

    switch(ind_status) {
        case ind_state_none: {
            rgb_matrix_blink_set_color(index, host_keyboard_led_state().caps_lock, !keymap_is_mac_system() ? keymap_config.no_gui : 0 , (charging_state && (*md_getp_bat() < 100)));
            rgb_matrix_blink_set_interval_times(index, 50, 0xFF);
        } break;
        case ind_state_blink3: {
            rgb_matrix_blink_set_color(index, 0xFF, 0xFF, 0xFF);
            rgb_matrix_blink_set_interval_times(index, 200, 3);
            ind_status = ind_state_exec;
        } break;
        case ind_state_blinkon: {
            rgb_matrix_blink_set_color(index, 0xFF, 0xFF, 0xFF);
            rgb_matrix_blink_set_interval_times(index, 200, 1);
        } break;
        case ind_state_blinkoff: {
            ind_status = ind_state_none;
            ind_indicators_hook(index);
        } break;
        case ind_state_exec: {
            ind_status = ind_state_none;
            ind_indicators_hook(index);
        } break;
        default: break;
    }

    rgb_matrix_blink_set(index);
}

void ind_set_blink(ind_status_t status) {
    ind_status = status;
    rgb_matrix_blink_set_remain_time(RGB_MATRIX_BLINK_INDEX_IND, 0x00);
    ind_indicators_hook(RGB_MATRIX_BLINK_INDEX_IND);
}

bool rgb_matrix_blink_user(blink_rgb_t *blink_rgb) {

    switch (blink_rgb->index) {
        case RGB_MATRIX_BLINK_INDEX_BAT: {
            if (ind_status != ind_state_none) {
                return false;
            }
            if(test_white_light_flag == true){
                return false;
            }

            // Low battery is shown by the charge LED only (hs_charge_led_task), not by blinking the Win key red.
            return false;
        } break;

        case RGB_MATRIX_BLINK_INDEX_IND: {
            if (blink_rgb->flip) {
                set_pin_status(LED_CAPS_PIN, blink_rgb->color.r ? LED_PIN_ON_STATE : !LED_PIN_ON_STATE);
                set_pin_status(LED_WIN_PIN, blink_rgb->color.g ? LED_PIN_ON_STATE : !LED_PIN_ON_STATE);
                if(ind_status != ind_state_none)
                    set_pin_status(LED_CHARING_PIN, blink_rgb->color.b ? LED_PIN_ON_STATE : !LED_PIN_ON_STATE);
            } else {
                set_pin_status(LED_CAPS_PIN, !LED_PIN_ON_STATE);
                set_pin_status(LED_WIN_PIN, !LED_PIN_ON_STATE);
                if(ind_status != ind_state_none)
                    set_pin_status(LED_CHARING_PIN, !LED_PIN_ON_STATE);
            }
            return false;
        } break;
#undef IM_MM_RGB_BLINK_INDEX_REC
#ifdef IM_MM_RGB_BLINK_INDEX_REC
        case IM_MM_RGB_BLINK_INDEX_REC: {
        } break;
#endif
        default: { 

            if (test_white_light_flag) {
                return false;
            }

            if (rgbrec_is_started()) {
                return false;
            }
        } break;
    }

    return true;
}

void eeconfig_confinfo_update(void) {

    eeconfig_update_kb(confinfo.raw);
}

uint32_t eeconfig_confinfo_read(void) {

    return eeconfig_read_kb();
}

uint8_t hs_get_sleep_timeout(void){
    return confinfo.sleep_timeout;
}

void hs_set_sleep_timeout(uint8_t sleep_timeout){
    confinfo.sleep_timeout = sleep_timeout;
}

void eeconfig_confinfo_default(void) {

    confinfo.record_channel    = 0;
    confinfo.record_last_mode  = 0xff;
    confinfo.last_btdevs       = 1;
    confinfo.sleep_timeout     = 7;
    confinfo.DEB_flag          = false;
    confinfo.now_brightness    = 0;
    confinfo.light_level       = false;

    confinfo.devs = wireless_get_current_devs();
    eeconfig_init_user_datablock();
    eeconfig_confinfo_update();

#if defined(NKRO_ENABLE) && defined(FORCE_NKRO)
    keymap_config.nkro = 1;
    eeconfig_update_keymap(&keymap_config);
#endif

}

void eeconfig_confinfo_init(void) {

    confinfo.raw = eeconfig_confinfo_read();
    if (!confinfo.raw) {
        eeconfig_confinfo_default();
    }
}

void keyboard_pre_init_user(void) {
#ifdef GPIO_UART_ENABLE 
    wait_ms(3000);
    iprint_init();
#endif
}

void set_pin_status(uint32_t pin, uint8_t status) {   
    if (pin == NO_PIN) return;
    if (status) {
        gpio_write_pin_high(pin);
    } else {
        gpio_write_pin_low(pin);
    }
}

// off all led 
void all_led_off(void) {
    set_pin_status(LED_CHARING_PIN, !LED_PIN_ON_STATE);
    set_pin_status(LED_WIN_PIN, !LED_PIN_ON_STATE);
    set_pin_status(LED_CAPS_PIN, !LED_PIN_ON_STATE);
}

void keyboard_post_init_kb(void) {

#ifdef CONSOLE_ENABLE
    debug_enable = true;
#endif
    // keymap_config.no_gui = 0;
    eeconfig_confinfo_init();

    // An effect saved by a build that compiled more animations may no longer exist: nothing would render.
    if (rgb_matrix_get_mode() >= RGB_MATRIX_EFFECT_MAX) {
        rgb_matrix_mode(RGB_MATRIX_DEFAULT_MODE);
    }

#ifdef LED_POWER_EN_PIN
    gpio_set_pin_output(LED_POWER_EN_PIN);
    gpio_write_pin_high(LED_POWER_EN_PIN);
#endif

#ifdef HS_LED_EN_PIN
    gpio_set_pin_output(HS_LED_EN_PIN);
    gpio_write_pin_high(HS_LED_EN_PIN);
#endif

#ifdef MM_BT_DEF_PIN
    gpio_set_pin_input_high(MM_BT_DEF_PIN);
#endif

#ifdef MM_2G4_DEF_PIN
    gpio_set_pin_input_high(MM_2G4_DEF_PIN);
#endif

#ifdef USB_POWER_EN_PIN
    gpio_write_pin_low(USB_POWER_EN_PIN);
    gpio_set_pin_output(USB_POWER_EN_PIN);
#endif

#ifdef HS_BAT_CABLE_PIN
    gpio_set_pin_input(HS_BAT_CABLE_PIN);
#endif

#ifdef BAT_FULL_PIN
    gpio_set_pin_input_high(BAT_FULL_PIN);
#endif

#ifdef HS_ENCODERS_PAD_A
    gpio_set_pin_input_high(HS_ENCODERS_PAD_A);
#endif

#ifdef HS_ENCODERS_PAD_B
    gpio_set_pin_input_high(HS_ENCODERS_PAD_B);
#endif

#ifdef HS_LED_BOOSTING_PIN
    gpio_set_pin_output(HS_LED_BOOSTING_PIN);
    gpio_write_pin_high(HS_LED_BOOSTING_PIN);
#endif

#ifdef LED_CAPS_PIN
    gpio_set_pin_output(LED_CAPS_PIN);
    gpio_write_pin_high(LED_CAPS_PIN);
#endif

#ifdef LED_WIN_PIN
    gpio_set_pin_output(LED_WIN_PIN);
    gpio_write_pin_high(LED_WIN_PIN);
#endif

#ifdef HS_ENCODER_COMMON_PIN
    gpio_set_pin_output(HS_ENCODER_COMMON_PIN);
    gpio_write_pin_low(HS_ENCODER_COMMON_PIN);
#endif

#ifdef LED_CHARING_PIN
    gpio_set_pin_output(LED_CHARING_PIN);
    gpio_write_pin_high(LED_CHARING_PIN);
#endif

#ifdef WIRELESS_ENABLE
    wireless_init();
#if !(defined(MM_BT_DEF_PIN) && defined(MM_2G4_DEF_PIN))
    wireless_devs_change(!DEVS_USB, confinfo.devs, false);
#endif
    post_init_timer = timer_read32();
#endif

#ifdef RGB_MATRIX_BLINK_INDEX_BAT
    rgb_matrix_blink_set_interval_times(RGB_MATRIX_BLINK_INDEX_BAT, 200, 0xFF);
    rgb_matrix_blink_set(RGB_MATRIX_BLINK_INDEX_BAT);
#endif

#ifdef RGB_MATRIX_BLINK_INDEX_IND
    rgb_matrix_blink_set_interval_times(RGB_MATRIX_BLINK_INDEX_IND, 200, 0xFF);
    rgb_matrix_blink_set(RGB_MATRIX_BLINK_INDEX_IND);
#endif

#ifdef HS_RGB_BLINK_INDEX_REC
    rgb_matrix_blink_set_interval_times(HS_RGB_BLINK_INDEX_REC, 200, 0xFF);
    rgb_matrix_blink_set(HS_RGB_BLINK_INDEX_REC);
#endif

    if (wireless_get_current_devs() == DEVS_2G4) {
        md_send_devctrl(0xFF); 
    } else {
        md_send_devctrl(0x80+HS_WIRESS_SLEEP_TIME); 
    }

    keyboard_post_init_user();
    rgbrec_init(confinfo.record_channel);

}

#ifdef WIRELESS_ENABLE

void usb_power_connect(void) {

#    ifdef USB_POWER_EN_PIN
    gpio_write_pin_low(USB_POWER_EN_PIN);
#    endif
}

void usb_power_disconnect(void) {

#    ifdef USB_POWER_EN_PIN
    gpio_write_pin_high(USB_POWER_EN_PIN);
#    endif
}

void suspend_power_down_kb(void) {

#    ifdef LED_POWER_EN_PIN
    gpio_write_pin_low(LED_POWER_EN_PIN);
#    endif

#    ifdef HS_LED_EN_PIN
    gpio_write_pin_low(HS_LED_EN_PIN);
#    endif
    all_led_off();
    suspend_power_down_user();
}

void suspend_wakeup_init_kb(void) {

#    ifdef LED_POWER_EN_PIN
    gpio_write_pin_high(LED_POWER_EN_PIN);
#    endif

#    ifdef HS_LED_EN_PIN
    gpio_write_pin_high(HS_LED_EN_PIN);
#    endif

    wireless_devs_change(wireless_get_current_devs(), wireless_get_current_devs(), false);
    suspend_wakeup_init_user();
    hs_rgb_blink_set_timer(timer_read32());
    DEBUG("suspend_wakeup_init_kb\r\n");
}

bool lpwr_is_allow_timeout_hook(void) {

    // if (wireless_get_current_devs() == DEVS_USB) {
    //     return false;
    // }

    // game mode: no deep sleep on idle (long stretches on the mouse alone), but still on a flat battery
    return !hs_game_mode || lower_sleep;
}

void wireless_post_task(void) {

    // auto switching devs
    if (post_init_timer && timer_elapsed32(post_init_timer) >= 100) {

        md_send_devctrl(MD_SND_CMD_DEVCTRL_FW_VERSION);   // get the module fw version.
        md_send_devctrl(MD_SND_CMD_DEVCTRL_SLEEP_BT_EN);  // timeout 30min to sleep in bt mode, enable
        md_send_devctrl(MD_SND_CMD_DEVCTRL_SLEEP_2G4_EN); // timeout 30min to sleep in 2.4g mode, enable
        wireless_devs_change(!confinfo.devs, confinfo.devs, false);
        post_init_timer = 0x00;
    }

    hs_mode_scan(false, confinfo.devs, confinfo.last_btdevs);
}

bool state = false;
uint32_t wls_process_long_press(uint32_t trigger_time, void *cb_arg) {
    uint16_t keycode = *((uint16_t *)cb_arg);

    switch (keycode) {
        case KC_BT1: {
            uint8_t mode = confinfo.devs;
            hs_modeio_detection(true, &mode, confinfo.last_btdevs);
            if ((mode == hs_bt) || (mode == hs_wireless) || (mode == hs_none)) {
                wireless_devs_change(wireless_get_current_devs(), DEVS_BT1, true);
                state = true;
                hs_rgb_blink_set_timer(timer_read32());
            }

        } break;
        case KC_BT2: {
            uint8_t mode = confinfo.devs;
            hs_modeio_detection(true, &mode, confinfo.last_btdevs);
            if ((mode == hs_bt) || (mode == hs_wireless) || (mode == hs_none)) {
                wireless_devs_change(wireless_get_current_devs(), DEVS_BT2, true);
                state = true;
                hs_rgb_blink_set_timer(timer_read32());
            }
        } break;
        case KC_BT3: {
            uint8_t mode = confinfo.devs;
            hs_modeio_detection(true, &mode, confinfo.last_btdevs);
            if ((mode == hs_bt) || (mode == hs_wireless) || (mode == hs_none)) {
                wireless_devs_change(wireless_get_current_devs(), DEVS_BT3, true);
                state = true;
                hs_rgb_blink_set_timer(timer_read32());
            }
        } break;
        case KC_2G4: {
            uint8_t mode = confinfo.devs;
            hs_modeio_detection(true, &mode, confinfo.last_btdevs);
            if ((mode == hs_2g4) || (mode == hs_wireless) || (mode == hs_none)) {
                wireless_devs_change(wireless_get_current_devs(), DEVS_2G4, true);
                state = true;
                hs_rgb_blink_set_timer(timer_read32());
            }
        } break;
        default:
            break;
    }

    return 0;
}

bool process_record_wls(uint16_t keycode, keyrecord_t *record) {
    static uint16_t keycode_shadow                     = 0x00;
    static deferred_token wls_process_long_press_token = INVALID_DEFERRED_TOKEN;

    keycode_shadow = keycode;

#    ifndef WLS_KEYCODE_PAIR_TIME
#        define WLS_KEYCODE_PAIR_TIME 3000
#    endif

#    define WLS_KEYCODE_EXEC(wls_dev)                                                                                          \
        do {                                                                                                                   \
            if (record->event.pressed) {                                                                                       \
                if (wireless_get_current_devs() != wls_dev)                                                                    \
                    wireless_devs_change(wireless_get_current_devs(), wls_dev, false);                                         \
                if (wls_process_long_press_token == INVALID_DEFERRED_TOKEN) {                                                  \
                    wls_process_long_press_token = defer_exec(WLS_KEYCODE_PAIR_TIME, wls_process_long_press, &keycode_shadow); \
                }                                                                                                              \
            } else {                                                                                                           \
                cancel_deferred_exec(wls_process_long_press_token);                                                            \
                wls_process_long_press_token = INVALID_DEFERRED_TOKEN;                                                         \
            }                                                                                                                  \
        } while (false)

    switch (keycode) {

        case KC_BT1: {
            uint8_t mode = confinfo.devs;
            hs_modeio_detection(true, &mode, confinfo.last_btdevs);
            if ((mode == hs_bt) || (mode == hs_wireless) || (mode == hs_none)) {
                WLS_KEYCODE_EXEC(DEVS_BT1);
                
                if (record->event.pressed) {suspend_wakeup_init();state = false;
                hs_rgb_blink_set_timer(timer_read32());}
            }
            md_send_devctrl(0x80+HS_WIRESS_SLEEP_TIME);
        } break;
        case KC_BT2: {
            uint8_t mode = confinfo.devs;
            hs_modeio_detection(true, &mode, confinfo.last_btdevs);
            if ((mode == hs_bt) || (mode == hs_wireless) || (mode == hs_none)) {
                WLS_KEYCODE_EXEC(DEVS_BT2);
     
                if (record->event.pressed) {suspend_wakeup_init();state = false;
                hs_rgb_blink_set_timer(timer_read32());}
            }
            md_send_devctrl(0x80+HS_WIRESS_SLEEP_TIME);
        } break;
        case KC_BT3: {
            uint8_t mode = confinfo.devs;
            hs_modeio_detection(true, &mode, confinfo.last_btdevs);
            if ((mode == hs_bt) || (mode == hs_wireless) || (mode == hs_none)) {
                WLS_KEYCODE_EXEC(DEVS_BT3);
              
                if (record->event.pressed) {suspend_wakeup_init();state = false;
                hs_rgb_blink_set_timer(timer_read32());}
            }
            md_send_devctrl(0x80+HS_WIRESS_SLEEP_TIME);
        } break;
        case KC_2G4: {
            uint8_t mode = confinfo.devs;
            hs_modeio_detection(true, &mode, confinfo.last_btdevs);
            if ((mode == hs_2g4) || (mode == hs_wireless) || (mode == hs_none)) {
                WLS_KEYCODE_EXEC(DEVS_2G4);
           
                if (record->event.pressed) {suspend_wakeup_init();state = false;
                hs_rgb_blink_set_timer(timer_read32());}
            }
            md_send_devctrl(0xFF);
        } break;

        case KC_USB: {
            uint8_t mode = confinfo.devs;
            hs_modeio_detection(true, &mode, confinfo.last_btdevs);
            if ((mode == hs_2g4) || (mode == hs_wireless) || (mode == hs_none)) {
                WLS_KEYCODE_EXEC(DEVS_USB);
                state = false;
                hs_rgb_blink_set_timer(timer_read32());
            }
        } break;
        default:
            return true;
    }

    return false;
}
#endif

__attribute__((weak)) bool process_record_keymap(uint16_t keycode, keyrecord_t *record) {
    return true;
}

bool process_record_user(uint16_t keycode, keyrecord_t *record) {

    if (*md_getp_state() == MD_STATE_CONNECTED) {
        hs_rgb_blink_set_timer(timer_read32());
    }

    if (process_record_keymap(keycode, record) != true) { // keymap hook (process_record_user is taken here)
        return false;
    }

    switch (keycode) {
        case MO(_FL):
        case MO(_MFL): {
            if (!record->event.pressed && rgbrec_is_started()) {
                if (no_record_fg == true) {
                    no_record_fg = false;
                    rgbrec_register_record(keycode, record);
                }
                no_record_fg = true;
            }
            break;
        }
        case RP_END:
        case RP_P0:
        case RP_P1:
        case RP_P2:
        case RM_NEXT:
            break;
        default: {
            if (rgbrec_is_started()) {
                if (!IS_QK_MOMENTARY(keycode) && record->event.pressed) {
                    rgbrec_register_record(keycode, record);

                    return false;
                }
            }
        } break;
    }

    if (rgbrec_is_started() && (!(keycode == RP_P0 || keycode == RP_P1 || keycode == RP_P2 || keycode == RP_END || keycode == RM_NEXT || keycode == MO(_FL) || keycode == MO(_MFL)))) {

        return false;
    }

    return true;
}

static void hs_idle_restore(void);

/* Game mode: SOCD on the movement keys, faster matrix scan, Win key and Caps Lock blocked, NKRO
 * forced, no idle stage or deep sleep on battery, game keys lit red and the others dim white. */
static bool    hs_game_saved_nkro;
static uint8_t hs_socd_held; // SOCD keys held, bit per key: 0 A, 1 D, 2 W, 3 S

static void hs_game_mode_set(bool on) {
    if (on == hs_game_mode) return;
    if (on) hs_game_saved_nkro = keymap_config.nkro;
    bool nkro = on ? true : hs_game_saved_nkro;
    if (nkro != keymap_config.nkro) {
        clear_keyboard(); // as NK_TOGG does: the report format changes
        keymap_config.nkro = nkro; // RAM only, the saved setting is untouched
    }
    hs_socd_held = 0;
    hs_game_mode = on;
}

/* Matrix scan: QMK waits MATRIX_IO_DELAY (30 us) after each of the 16 columns. 10 us in game mode. */
#ifndef MATRIX_IO_DELAY
#    define MATRIX_IO_DELAY 30
#endif
#define HS_GAME_MATRIX_IO_DELAY 10
void matrix_output_unselect_delay(uint8_t line, bool key_pressed) {
    wait_us(hs_game_mode ? HS_GAME_MATRIX_IO_DELAY : MATRIX_IO_DELAY);
}

/* SOCD, last input wins: with both keys of a pair held, only the last one pressed counts; releasing
 * it gives the other back. Pairs by position: Q/D and Z/S on AZERTY (A/D and W/S on QWERTY). */
static bool hs_socd_process(uint16_t keycode, keyrecord_t *record) {
    static const uint16_t keys[4] = {KC_A, KC_D, KC_W, KC_S};
    uint8_t               bit;
    for (bit = 0; bit < 4 && keys[bit] != keycode; bit++) {}
    if (bit == 4) return true;

    uint8_t  opp   = bit ^ 1;
    uint16_t other = keys[opp];
    if (record->event.pressed) {
        hs_socd_held |= 1 << bit;
        if (hs_socd_held & (1 << opp)) unregister_code(other);
        register_code(keycode);
    } else {
        hs_socd_held &= ~(1 << bit);
        unregister_code(keycode);
        if (hs_socd_held & (1 << opp)) register_code(other);
    }
    return false;
}

bool process_record_kb(uint16_t keycode, keyrecord_t *record) {

    hs_idle_restore(); // before any keycode can read or save the RGB config

    if (process_record_user(keycode, record) != true) {
        return false;
    }

#ifdef WIRELESS_ENABLE
    if (process_record_wls(keycode, record) != true) {
        return false;
    }
#endif


    if (test_white_light_flag && record->event.pressed) {
        test_white_light_flag = false;
        rgb_matrix_set_color_all(0x00, 0x00, 0x00);
    }

    if ((confinfo.devs != DEVS_USB && *md_getp_state() == MD_STATE_DISCONNECTED)){
        if(IS_BASIC_KEYCODE(keycode) || IS_MODIFIER_KEYCODE(keycode)){
            return false;
        }
    }

    if (hs_game_mode) {
        // Win key (not on the Mac layout, where it is Cmd) and Caps Lock: presses dropped, releases kept
        if (record->event.pressed && (keycode == KC_CAPS || ((keycode == KC_LGUI || keycode == KC_RGUI) && !keymap_is_mac_system()))) {
            return false;
        }
        if (!hs_socd_process(keycode, record)) return false;
    }

    switch (keycode) {
        case HS_GAME: {
            if (record->event.pressed) hs_game_mode_set(!hs_game_mode);
            return false;
        }
        case NK_TOGG: {
            if (record->event.pressed) {
                rgb_matrix_blink_set_color(RGB_MATRIX_BLINK_INDEX_ALL, WIITE_B, 0x00, 0x00);
                rgb_matrix_blink_set_times(RGB_MATRIX_BLINK_INDEX_ALL, 1);
                rgb_matrix_blink_set(RGB_MATRIX_BLINK_INDEX_ALL);
            }
        } break;
        case KC_CUT: { 
            if(record->event.pressed){
                register_code16(KC_LCTL);
                register_code16(KC_X);
            } else{
                unregister_code16(KC_LCTL);
                unregister_code16(KC_X);
            }
            return false;
        } break;
        case KC_COPY: {
            if(record->event.pressed){
                register_code16(KC_LCTL);
                register_code16(KC_C);
            } else{
                unregister_code16(KC_LCTL);
                unregister_code16(KC_C);
            }
            return false;
        } break;
        case KC_PASTE: { 
            if(record->event.pressed){
                register_code16(KC_LCTL);
                register_code16(KC_V);
            } else{
                unregister_code16(KC_LCTL);
                unregister_code16(KC_V);
            }
            return false;
        } break;
        case KC_FIND: { 
            if(record->event.pressed){
                register_code16(KC_LCTL);
                register_code16(KC_F);
            } else{
                unregister_code16(KC_LCTL);
                unregister_code16(KC_F);
            }
            return false;
        } break;
        case QK_BOOT: {
            if (record->event.pressed) {
                dprintf("into boot!!!\r\n");
                eeconfig_disable();
                bootloader_jump();
            }
        } break;
        case KC_TEST: {
            if (record->event.pressed) {
                test_white_light_flag = true;
            }
            return false;
        } break;
        case HS_RWCK: { 
            if (record->event.pressed && !rgbrec_is_started()) {
                register_code(KC_LALT);
                register_code(KC_TAB);
            } else {
                unregister_code(KC_LALT);
                unregister_code(KC_TAB);
            }
            return true;
        } break;
        case HS_YYIN: { 
            if (record->event.pressed && !rgbrec_is_started()) {
                register_code(KC_LCMD);
                register_code(KC_H);
            } else {
                unregister_code(KC_LCMD);
                unregister_code(KC_H);
            }
            return true;
        } break;
        case HS_DESK: { 
            if (record->event.pressed && !rgbrec_is_started()) {
                register_code(KC_LCMD);
                register_code(KC_D);
            } else {
                unregister_code(KC_LCMD);
                unregister_code(KC_D);
            }
            return true;
        } break;
        case KC_MCTL: { 
            if(record->event.pressed){
                register_code16(KC_LCTL);
                register_code16(KC_UP);
            } else{
                unregister_code16(KC_LCTL);
                unregister_code16(KC_UP);
            }
            return false;
        } break;
        case RM_TOGG: { 
            if (record->event.pressed) {
                confinfo.light_level = !confinfo.light_level;
                if(confinfo.light_level){ 
                    if (start_hsv.v == 0) {
                        once_hsv = rgb_matrix_get_hsv();   
                        once_hsv.v = 0;   
                    } else {
                        once_hsv = rgb_matrix_get_hsv();  
                    }
                    
                    confinfo.now_brightness =  once_hsv.v;
                    rgb_matrix_sethsv(once_hsv.h,once_hsv.s,0);
                } else {  
                   once_hsv.v = confinfo.now_brightness;
                   rgb_matrix_sethsv(once_hsv.h,once_hsv.s,once_hsv.v);
                }
                eeconfig_confinfo_update();
            }
            return false;
        } break;
        case RM_SPDU: { 
            if (record->event.pressed) {
                if (rgb_matrix_get_speed() >= (RGB_MATRIX_SPD_STEP * 4)) {
                    if (rgbrec_is_started()) {
                        return false;
                    }else{
                        ind_set_blink(ind_state_blink3);
                    }
                }
            }
        } break;
        case RM_SPDD: {
            if (record->event.pressed) {
                if (rgb_matrix_get_speed() <= RGB_MATRIX_SPD_STEP) {
                    rgb_matrix_set_speed(RGB_MATRIX_SPD_STEP);
                    if (rgbrec_is_started()) {
                        return false;
                    }else{
                        ind_set_blink(ind_state_blink3);
                    }
                    return false;
                }
            }
        } break;
        case RM_VALU: {
            if (record->event.pressed) {
                if(confinfo.light_level){
                    confinfo.light_level = false;
                    once_hsv.v = confinfo.now_brightness;
                    start_hsv.v = once_hsv.v;
                    rgb_matrix_sethsv(once_hsv.h,once_hsv.s,once_hsv.v);
                    eeconfig_confinfo_update();
                    return false;
                } else {
                    if (rgb_matrix_get_val() >= (RGB_MATRIX_MAXIMUM_BRIGHTNESS - RGB_MATRIX_VAL_STEP)) {
                        start_hsv.v = RGB_MATRIX_MAXIMUM_BRIGHTNESS;
                        if (rgbrec_is_started()) {
                            return false;
                        } else {
                            ind_set_blink(ind_state_blink3);
                        }
                    }else{
                        start_hsv.v = rgb_matrix_get_val() + RGB_MATRIX_VAL_STEP;
                    }
                }
            }
        } break;
        case RM_VALD: {
            if (record->event.pressed) {
                if(confinfo.light_level){
                        confinfo.light_level = false;
                        once_hsv.v = confinfo.now_brightness;
                        if(once_hsv.v < RGB_MATRIX_VAL_STEP) once_hsv.v = 0;
                        start_hsv.v = once_hsv.v;
                        rgb_matrix_sethsv(once_hsv.h,once_hsv.s,once_hsv.v);
                        eeconfig_confinfo_update();
                        return false;
                } else {
                    if (rgb_matrix_get_val() <= RGB_MATRIX_VAL_STEP) {
                        for(uint8_t i = 0;i<RGB_MATRIX_LED_COUNT - RGBLED_NUM;i++){
                            rgb_matrix_set_color(i,0,0,0);
                        }
                        start_hsv.v = 0;
                        if (rgbrec_is_started()) {
                            return false;
                        } else {
                            ind_set_blink(ind_state_blink3);
                        }
                    }else{
                        start_hsv.v = rgb_matrix_get_val() - RGB_MATRIX_VAL_STEP;
                    }
                }              
            }
        } break;
        case HS_BATQ: {
            extern bool rk_bat_req_flag;
            rk_bat_req_flag = (confinfo.devs != DEVS_USB) && record->event.pressed;
            return false;
        } break;
        case EE_CLR: {
            if (record->event.pressed) {
                ee_clr_timer = timer_read32();
            } else {
                ee_clr_timer = 0;
            }

            return false;
        } break;
        case TO(_BL): {
            if (record->event.pressed) {
                if (keymap_is_mac_system()) {
                    set_single_persistent_default_layer(_BL);
                    layer_move(0);
                }
            }

            return false;
        } break;
        case TO(_MBL): {
            if (record->event.pressed) {
                if (!keymap_is_mac_system()) {
                    set_single_persistent_default_layer(_MBL);
                    layer_move(0);
                }
            }

            return false;
        } break;       
        case RP_P0: {
            if (record->event.pressed) {
                rgbrec_end(confinfo.record_channel,false);
                confinfo.record_channel = 0;
                rgbrec_read_current_channel(confinfo.record_channel);
                eeconfig_confinfo_update();
                rgbrec_show(confinfo.record_channel);
                ind_set_blink(ind_state_none);
                dprintf("confinfo.record_last_mode = %d\r\n", confinfo.record_last_mode);
            }

            return false;
        } break;
        case RP_P1: {
            if (record->event.pressed) {
                rgbrec_end(confinfo.record_channel,false);
                confinfo.record_channel = 1;
                rgbrec_read_current_channel(confinfo.record_channel);
                eeconfig_confinfo_update();
                rgbrec_show(confinfo.record_channel);
                ind_set_blink(ind_state_none);
            }

            return false;
        } break;
        case RP_P2: {
            if (record->event.pressed) {
                rgbrec_end(confinfo.record_channel,false);
                confinfo.record_channel = 2;
                rgbrec_read_current_channel(confinfo.record_channel);
                eeconfig_confinfo_update();
                rgbrec_show(confinfo.record_channel);
                ind_set_blink(ind_state_none);
            }

            return false;
        } break;
        case RP_END: {
            if (record->event.pressed) {
                if (rgb_matrix_get_mode() != RGB_MATRIX_CUSTOM_RGBR_PLAY) {

                    return false;
                }
                if (!rgbrec_is_started()) {
                    rgbrec_start(confinfo.record_channel);
                    no_record_fg = false;
                    rgbrec_set_close_all(HSV_BLACK);
                    ind_set_blink(ind_state_blinkon);
                } else {
                    rgbrec_end(confinfo.record_channel,true);
                    ind_set_blink(ind_state_none);
                }
                eeconfig_confinfo_update();
                dprintf("confinfo.record_last_mode = %d\r\n", confinfo.record_last_mode);
            }

            return false;
        } break;
        case RM_NEXT: {
            if (record->event.pressed) {
                if (rgb_matrix_get_mode() == RGB_MATRIX_CUSTOM_RGBR_PLAY) {
                    if (rgbrec_is_started()) {
                        rgbrec_read_current_channel(confinfo.record_channel);
                        rgbrec_end(confinfo.record_channel,false);
                        no_record_fg = false;
                    }
                    if (confinfo.record_last_mode != 0xFF)
                        rgb_matrix_mode(confinfo.record_last_mode);
                    else
                        rgb_matrix_mode(RGB_MATRIX_DEFAULT_MODE);
                    eeconfig_confinfo_update();
                    dprintf("confinfo.record_last_mode = %d\r\n", confinfo.record_last_mode);
                    start_hsv = rgb_matrix_get_hsv();
                    return false;
                }
                record_rgbmatrix_increase(&(confinfo.record_last_mode));
                eeconfig_confinfo_update();
                start_hsv = rgb_matrix_get_hsv();
            }

            return false;
        } break;
        case RM_HUEU: {
            if (record->event.pressed) {
                record_color_hsv(true);
                start_hsv = rgb_matrix_get_hsv();
                eeconfig_confinfo_update();
            }
            return false;
        } break;
        case KC_LCMD: {
            if (keymap_is_mac_system()) {
                if (keymap_config.no_gui && !rgbrec_is_started()) {
                    if (record->event.pressed) {
                        register_code16(KC_LCMD);
                    } else {
                        unregister_code16(KC_LCMD);
                    }
                }
            }

            return true;
        } break;
        case KC_RCMD: {
            if (keymap_is_mac_system()) {
                if (keymap_config.no_gui && !rgbrec_is_started()) {
                    if (record->event.pressed) {
                        register_code16(KC_RCMD);
                    } else {
                        unregister_code16(KC_RCMD);
                    }
                }
            }

            return true;
        } break;
        default:
            break;
    }

    return true;
}

#ifdef RGB_MATRIX_ENABLE

#    ifdef WIRELESS_ENABLE
bool wls_rgb_indicator_reset        = false;
uint32_t wls_rgb_indicator_timer    = 0x00;
uint32_t wls_rgb_indicator_interval = 0;
uint32_t wls_rgb_indicator_times    = 0;
uint32_t wls_rgb_indicator_index    = 0;
RGB wls_rgb_indicator_rgb           = {0};

void rgb_matrix_wls_indicator_set(uint8_t index, RGB rgb, uint32_t interval, uint8_t times) {

    wls_rgb_indicator_timer = timer_read32();

    wls_rgb_indicator_index    = index;
    wls_rgb_indicator_interval = interval;
    wls_rgb_indicator_times    = times * 2;
    wls_rgb_indicator_rgb      = rgb;
}

void wireless_devs_change_kb(uint8_t old_devs, uint8_t new_devs, bool reset) {

    wls_rgb_indicator_reset = reset;

    if (confinfo.devs != wireless_get_current_devs()) {
        confinfo.devs = wireless_get_current_devs();
        if (confinfo.devs > 0 && confinfo.devs < 4) confinfo.last_btdevs = confinfo.devs;
        eeconfig_confinfo_update();
    }

    switch (new_devs) {
        case DEVS_BT1: {
            if (reset) {
                rgb_matrix_wls_indicator_set(HS_RGB_BLINK_INDEX_BT1, (RGB){HS_LBACK_COLOR_BT1}, 200, 1);
            } else {
                rgb_matrix_wls_indicator_set(HS_RGB_BLINK_INDEX_BT1, (RGB){HS_PAIR_COLOR_BT1}, 500, 1);
            }
        } break;
        case DEVS_BT2: {
            if (reset) {
                rgb_matrix_wls_indicator_set(HS_RGB_BLINK_INDEX_BT2, (RGB){HS_LBACK_COLOR_BT2}, 200, 1);
            } else {
                rgb_matrix_wls_indicator_set(HS_RGB_BLINK_INDEX_BT2, (RGB){HS_PAIR_COLOR_BT2}, 500, 1);
            }
        } break;
        case DEVS_BT3: {
            if (reset) {
                rgb_matrix_wls_indicator_set(HS_RGB_BLINK_INDEX_BT3, (RGB){HS_LBACK_COLOR_BT3}, 200, 1);
            } else {
                rgb_matrix_wls_indicator_set(HS_RGB_BLINK_INDEX_BT3, (RGB){HS_PAIR_COLOR_BT3}, 500, 1);
            }
        } break;
        case DEVS_2G4: {
            if (reset) {
                rgb_matrix_wls_indicator_set(HS_RGB_BLINK_INDEX_2G4, (RGB){HS_LBACK_COLOR_2G4}, 200, 1);
            } else {
                rgb_matrix_wls_indicator_set(HS_RGB_BLINK_INDEX_2G4, (RGB){HS_PAIR_COLOR_2G4}, 500, 1);
            }
        } break;
        case DEVS_USB: {
            if (reset) {
                rgb_matrix_wls_indicator_set(HS_RGB_BLINK_INDEX_USB, (RGB){HS_LBACK_COLOR_USB}, 200, 1);
            } else {
                rgb_matrix_wls_indicator_set(HS_RGB_BLINK_INDEX_USB, (RGB){HS_PAIR_COLOR_USB}, 500, 1);
            }
        } break;
        default:
            break;
    }
}

bool rgb_matrix_wls_indicator_cb(void) {

    if (*md_getp_state() != MD_STATE_CONNECTED || (wireless_get_current_devs() == DEVS_USB && USB_DRIVER.state != USB_ACTIVE)) {
        if (!(wireless_get_current_devs() == DEVS_USB && USB_DRIVER.state == USB_ACTIVE)) {
            wireless_devs_change_kb(wireless_get_current_devs(), wireless_get_current_devs(), wls_rgb_indicator_reset);
        } 
        return true;
    } 

    // refresh led
    led_wakeup();

    return false;
}

void rgb_matrix_wls_indicator(void) {

    if (wls_rgb_indicator_timer) {

        if (timer_elapsed32(wls_rgb_indicator_timer) >= wls_rgb_indicator_interval) {
            wls_rgb_indicator_timer = timer_read32();

            if (wls_rgb_indicator_times) {
                wls_rgb_indicator_times--;
            }

            if (wls_rgb_indicator_times <= 0) {
                wls_rgb_indicator_timer = 0x00;
                if (rgb_matrix_wls_indicator_cb() != true) {
                    return;
                }
            }
        }

        if (wls_rgb_indicator_times % 2) {
            rgb_matrix_set_color(wls_rgb_indicator_index, wls_rgb_indicator_rgb.g, wls_rgb_indicator_rgb.r, wls_rgb_indicator_rgb.b);
        } else {
            rgb_matrix_set_color(wls_rgb_indicator_index, 0x00, 0x00, 0x00);
        }
    }
}

#    endif

#endif

bool hs_reset_settings_user(void) {
    rgb_test_open = hsv_to_rgb((HSV){.h = 4, .s = 80, .v = RGB_MATRIX_VAL_STEP * 5});
    rgb_matrix_blink_set_color(RGB_MATRIX_BLINK_INDEX_ALL, rgb_test_open.r, rgb_test_open.g, rgb_test_open.b);
    rgb_matrix_blink_set_interval_times(RGB_MATRIX_BLINK_INDEX_ALL, 250, 3);
    rgb_matrix_blink_set(RGB_MATRIX_BLINK_INDEX_ALL);

    return true;
}

void hs_blink_rgb_matrix(uint8_t r, uint8_t g, uint8_t b) {
    int i;
    for(i = 0;i < RGB_MATRIX_LED_COUNT;i++){
        rgb_matrix_set_color(i, r,g,b);
    }
}

#ifdef HID_BATTERY_ENABLE
#    include "usb_util.h"
/* Standard HID battery report over USB (needs patches/qmk-hid-battery.patch on QMK core).
 * Linux turns it into a power_supply: UPower / KDE show the level and the charging state
 * natively when the keyboard is on the cable. Over 2.4G the dongle has a fixed descriptor,
 * see tools/r65-battery-uhid; over BLE the radio module exposes the Battery Service. */
static void hs_usb_battery_task(void) {
    static uint8_t  sent_level = 0xFF;
    static bool     sent_chg, was_active, resent;
    static uint32_t active_since, sent_at;

    if (get_transport() != TRANSPORT_USB || !usb_connected_state() || !md_bat_valid()) {
        was_active = false;
        return;
    }
    if (!was_active) {
        was_active   = true;
        resent       = false;
        active_since = timer_read32();
        sent_level   = 0xFF;
    }
    uint8_t level = *md_getp_bat();
    bool    chg   = charging_state && !bat_full_flag;
    if (level > 100) level = 100;
    // first report doubles as the GET_REPORT answer at probe time; send it again once
    // the host is surely listening, then on change or at least every minute
    if (!resent && sent_level != 0xFF && timer_elapsed32(active_since) > 1000) {
        resent     = true;
        sent_level = 0xFE;
    }
    if (level == sent_level && chg == sent_chg && timer_elapsed32(sent_at) < 60000) return;

    report_battery_t report = {.report_id = REPORT_ID_BATTERY, .level = level, .charging = chg};
    send_report(USB_ENDPOINT_IN_SHARED, &report, sizeof(report));
    sent_level = level;
    sent_chg   = chg;
    sent_at    = timer_read32();
}
#endif

/* Charge LED (B0), driven from the main loop so it works with the backlight off.
 *  cable, charging : 2 s cycle, lit for a share equal to the battery level (a gauge filling up)
 *  cable, full     : steady on
 *  battery <= 15 % : short flash every 3 s (every 1 s at <= 5 %)
 *  otherwise       : off
 * The indicator blinks (ind_status, e.g. factory reset) keep control of it while they run. */
#define HS_CHARGE_LED_PERIOD   2000
#define HS_LOW_BAT_FLASH       80
#define HS_LOW_BAT_PERIOD      3000
#define HS_CRIT_BAT_PERIOD     1000
#define HS_CRIT_BAT_LEVEL      5

static void hs_charge_led_task(void) {
    if (ind_status != ind_state_none) return;

    uint8_t  pct = *md_getp_bat();
    uint32_t now = timer_read32();
    bool     on  = false;

    if (charging_state) {
        if (bat_full_flag || pct >= 100) {
            on = true;
        } else {
            uint32_t lit = (uint32_t)HS_CHARGE_LED_PERIOD * pct / 100;
            if (lit < 150) lit = 150;
            if (lit > HS_CHARGE_LED_PERIOD - 250) lit = HS_CHARGE_LED_PERIOD - 250;
            on = (now % HS_CHARGE_LED_PERIOD) < lit;
        }
    } else if (md_bat_valid() && pct <= BATTERY_CAPACITY_LOW) {
        uint32_t period = pct <= HS_CRIT_BAT_LEVEL ? HS_CRIT_BAT_PERIOD : HS_LOW_BAT_PERIOD;
        on = (now % period) < HS_LOW_BAT_FLASH;
    }
    set_pin_status(LED_CHARING_PIN, on ? LED_PIN_ON_STATE : !LED_PIN_ON_STATE);
}

/* Idle stages on battery: see HS_IDLE_* in config.h. Only the volatile (noeeprom) brightness is touched,
 * and it is put back before any keycode runs, so a dimmed value never reaches EEPROM. */
typedef enum { HS_IDLE_ACTIVE = 0, HS_IDLE_DIM, HS_IDLE_OFF } hs_idle_state_t;
static hs_idle_state_t hs_idle_state = HS_IDLE_ACTIVE;
static uint8_t         hs_idle_val;

static void hs_idle_set_led_power(bool on) {
#ifdef LED_POWER_EN_PIN
    gpio_write_pin(LED_POWER_EN_PIN, on);
#endif
#ifdef HS_LED_BOOSTING_PIN
    gpio_write_pin(HS_LED_BOOSTING_PIN, on);
#endif
}

static void hs_idle_restore(void) {
    if (hs_idle_state == HS_IDLE_ACTIVE) return;
    if (hs_idle_state == HS_IDLE_OFF) {
        hs_idle_set_led_power(true);
        rgb_matrix_set_suspend_state(false);
    }
    rgb_matrix_sethsv_noeeprom(rgb_matrix_get_hue(), rgb_matrix_get_sat(), hs_idle_val);
    hs_idle_state = HS_IDLE_ACTIVE;
}

static void hs_idle_task(void) {
    if (lpwr_get_state() != LPWR_NORMAL) return; // deep sleep in progress: lowpower.c owns the LEDs

    bool on_battery = wireless_get_current_devs() != DEVS_USB && !charging_state;
    uint32_t idle   = last_input_activity_elapsed();

    if (!on_battery || hs_game_mode || idle < HS_IDLE_DIM_TIMEOUT || HS_IDLE_DIM_TIMEOUT == 0) {
        hs_idle_restore();
        return;
    }
    if (hs_idle_state == HS_IDLE_ACTIVE) {
        hs_idle_val = rgb_matrix_get_val();
        rgb_matrix_sethsv_noeeprom(rgb_matrix_get_hue(), rgb_matrix_get_sat(), hs_idle_val / HS_IDLE_DIM_DIVISOR);
        hs_idle_state = HS_IDLE_DIM;
    }
    if (hs_idle_state == HS_IDLE_DIM && HS_IDLE_OFF_TIMEOUT && idle >= HS_IDLE_OFF_TIMEOUT) {
        rgb_matrix_set_suspend_state(true); // renders and flushes black once
        hs_idle_set_led_power(false);
        hs_idle_state = HS_IDLE_OFF;
    }
}

#ifndef HS_DEVCTRL_REFRESH
#    define HS_DEVCTRL_REFRESH (10 * 1000) // ms
#endif

#include "lumen_host.h"
void housekeeping_task_user(void) { // loop
    lumen_host_task();
    uint8_t hs_now_mode;
    static uint32_t hs_current_time;
    
    charging_state = gpio_read_pin(HS_BAT_CABLE_PIN);
    bat_full_flag  = gpio_read_pin(BAT_FULL_PIN);
    hs_idle_task();
    hs_charge_led_task();
#ifdef HID_BATTERY_ENABLE
    hs_usb_battery_task();
#endif

    if (charging_state && (bat_full_flag)) {
        hs_now_mode = MD_SND_CMD_DEVCTRL_CHARGING_DONE;
    } else if (charging_state) {
        hs_now_mode = MD_SND_CMD_DEVCTRL_CHARGING;
    } else {
        hs_now_mode = MD_SND_CMD_DEVCTRL_CHARGING_STOP;
    }

    /* Each UART packet waits for the module's ack, and a key report queues behind them. Send the
     * charge state when it changes (at most once a second, in case the charger pins flicker) and
     * every HS_DEVCTRL_REFRESH; ask for the battery level every HS_DEVCTRL_REFRESH, not every second. */
    static uint8_t hs_sent_mode = 0xFF;
    uint32_t hs_since = timer_elapsed32(hs_current_time);
    if (!hs_current_time || (hs_now_mode != hs_sent_mode && hs_since > 1000) || hs_since > HS_DEVCTRL_REFRESH) {
        hs_current_time = timer_read32();
        hs_sent_mode    = hs_now_mode;
        md_send_devctrl(hs_now_mode);
        md_send_devctrl(MD_SND_CMD_DEVCTRL_INQVOL);
    }

    static uint8_t bat_once_flag = false;
    if (!bat_once_flag) { 
        if (keymap_is_mac_system()) {
            md_send_devctrl_bat(0x80); 
        } else {
            md_send_devctrl_bat(0x81); 
        }
        bat_once_flag = true;
    }

    /* Set the sleep state of wireless mode */
    static uint8_t last_devs_mode = 0xFF; 
    if (wireless_get_current_devs() != last_devs_mode) {
        last_devs_mode = wireless_get_current_devs(); 
        if (wireless_get_current_devs() == DEVS_2G4) {
            md_send_devctrl(0xFF); 
        } else {
            md_send_devctrl(0x80 + HS_WIRESS_SLEEP_TIME); 
        }
    }

    hs_rgb_blink_hook_user();
}

/* Game mode lighting: these keys red at the current brightness, every other key white at a quarter.
 * {row, col} in the matrix; names for an AZERTY host (QWERTY in brackets). */
#define HS_GAME_DIM_DIVISOR 4
static const uint8_t hs_game_keys[][2] = {
    {0, 0},                                 // Esc
    {0, 1}, {0, 2}, {0, 3}, {0, 4}, {0, 5}, // 1..5
    {1, 0}, {1, 1}, {1, 2}, {1, 3}, {1, 4}, // Tab A Z E R (Tab Q W E R)
    {2, 1}, {2, 2}, {2, 3}, {2, 4},         // Q S D F (A S D F)
    {3, 0}, {3, 1}, {3, 2}, {3, 3},         // LShift Z X C
    {4, 0}, {4, 1}, {4, 5},                 // LCtrl LAlt Space (ANSI: Alt is column 1)
};

bool rgb_matrix_indicators_advanced_kb(uint8_t led_min, uint8_t led_max) {

    if (ee_clr_timer && timer_elapsed32(ee_clr_timer) > 3000) {
        hs_reset_settings();
        ee_clr_timer = 0;
    }

    if (hs_game_mode && rgb_matrix_is_enabled()) { // game mode: game keys red, the others dim white
        uint8_t val   = rgb_matrix_get_val();
        RGB     red   = hsv_to_rgb((HSV){0, 255, val});
        RGB     white = hsv_to_rgb((HSV){0, 0, val / HS_GAME_DIM_DIVISOR});
        for (uint8_t i = led_min; i < led_max; i++) {
            rgb_matrix_set_color(i, white.r, white.g, white.b);
        }
        for (uint8_t k = 0; k < ARRAY_SIZE(hs_game_keys); k++) {
            uint8_t i = g_led_config.matrix_co[hs_game_keys[k][0]][hs_game_keys[k][1]];
            if (i != NO_LED) RGB_MATRIX_INDICATOR_SET_COLOR(i, red.r, red.g, red.b);
        }
        uint8_t caps = g_led_config.matrix_co[2][0]; // blocked: dark (lit white below if Caps Lock is on)
        if (caps != NO_LED) RGB_MATRIX_INDICATOR_SET_COLOR(caps, 0, 0, 0);
    }

    if (test_white_light_flag) {
        rgb_test_open = hsv_to_rgb((HSV){.h = 4, .s = 80, .v = RGB_MATRIX_VAL_STEP*5});  
        rgb_matrix_set_color_all(rgb_test_open.r, rgb_test_open.g, rgb_test_open.b);
    }

    hs_usb_charing_switch();

#ifdef WIRELESS_ENABLE 
        if (!linker_ok) {
            rgb_matrix_wls_indicator();
        }
#endif
    
    rgb_matrix_blink_task(led_min, led_max);

    bool caps = host_keyboard_led_state().caps_lock;
#ifdef CAPS_WORD_ENABLE
    caps = caps || is_caps_word_on();
#endif
    if (caps) { // Caps Lock / Caps Word: Caps Lock key lit white, at the current brightness
        uint8_t i = g_led_config.matrix_co[2][0];
        if (i != NO_LED) {
            RGB w = hsv_to_rgb((HSV){0, 0, rgb_matrix_get_val()});
            RGB_MATRIX_INDICATOR_SET_COLOR(i, w.r, w.g, w.b);
        }
    }

    if ((keymap_config.no_gui || hs_game_mode) && !keymap_is_mac_system()) { // Win lock (Fn+Win): Win key dark while locked
        uint8_t i = g_led_config.matrix_co[4][2]; // ANSI: Win key is column 2
        if (i != NO_LED) RGB_MATRIX_INDICATOR_SET_COLOR(i, 0, 0, 0);
    }

    query();
    return true;
}

void hs_reset_settings(void) {
    eeconfig_init();
    
#ifdef RGBLIGHT_ENABLE
    extern void rgblight_init(void);
    is_rgblight_initialized = false;
    rgblight_init();
    eeconfig_update_rgblight_default();
    rgblight_enable();
#endif

    eeconfig_update_rgb_matrix_default();
    eeconfig_read_keymap(&keymap_config);

    if (hs_reset_settings_user() != true) {
        return;
    }

    keyboard_post_init_kb();
}


void lpwr_wakeup_hook(void) { // awake

    if (wireless_get_current_devs() == DEVS_USB && USB_DRIVER.state == USB_STOP) {
        usb_power_connect();
        restart_usb_driver(&USBD1);
        wireless_devs_change(!DEVS_USB, DEVS_USB, false);
    }

    battery_process_time = 0;
    
    hs_mode_scan(false, confinfo.devs, confinfo.last_btdevs);
#ifdef LED_POWER_EN_PIN
    gpio_write_pin_high(LED_POWER_EN_PIN);
#endif

#ifdef HS_LED_EN_PIN
    gpio_write_pin_high(HS_LED_EN_PIN);
#endif

#ifdef HS_LED_BOOSTING_PIN
    gpio_write_pin_high(HS_LED_BOOSTING_PIN);
#endif

#ifdef HS_ENCODERS_PAD_A
    gpio_set_pin_input_high(HS_ENCODERS_PAD_A);
#endif

#ifdef HS_ENCODERS_PAD_B
    gpio_set_pin_input_high(HS_ENCODERS_PAD_B);
#endif

}

void hs_usb_charing_switch(void) {
    static bool usb_connect_ok_flag = false;
    if (charging_state){
         if(!usb_connect_ok_flag){
            start_hsv = rgb_matrix_get_hsv(); 
            rgb_matrix_sethsv_noeeprom(start_hsv.h,start_hsv.s,RGB_MATRIX_MAXIMUM_BRIGHTNESS);
         }
         usb_connect_ok_flag = true;
    }else{
        if(usb_connect_ok_flag){
            // restore only the brightness: hue/saturation may have been changed while plugged in
            rgb_matrix_sethsv(rgb_matrix_get_hue(),rgb_matrix_get_sat(),start_hsv.v);
         }
        usb_connect_ok_flag = false;
    }
}

void hs_rgb_blink_hook_user(void) { 
    static uint32_t connect_ok_time = 0;

    if (wireless_get_current_devs() == DEVS_USB) { 
        if (USB_DRIVER.state == USB_ACTIVE) {
            if(linker_ok == false) {

                if (timer_elapsed32(connect_ok_time) < HS_SUCCEED_TIME) {
                    rgb_matrix_set_color(HS_RGB_BLINK_INDEX_USB,HS_LBACK_COLOR_USB);
                } else {
                    linker_ok = true;
                    connect_ok_time = timer_read32();
                }
            }
        } else {
            linker_ok              = false;
            connect_ok_time = timer_read32();
        }
    } else {
        switch (*md_getp_state()) {
            case MD_STATE_DISCONNECTED: {
                linker_ok                = false;
                connect_ok_time = timer_read32();
            } break;
            case MD_STATE_PAIRING: { // 8003 必须返回处理值，不然没有配对信息
                linker_ok                = false;
                connect_ok_time = timer_read32();
            } break;
            case MD_STATE_CONNECTED: {
                if(linker_ok == false){
                    if (timer_elapsed32(connect_ok_time) < HS_SUCCEED_TIME) {
                        switch(wireless_get_current_devs()) {
                            case DEVS_2G4: rgb_matrix_set_color(HS_RGB_BLINK_INDEX_2G4,HS_LBACK_COLOR_2G4); break;
                            case DEVS_BT1: rgb_matrix_set_color(HS_RGB_BLINK_INDEX_BT1,HS_LBACK_COLOR_BT1); break;
                            case DEVS_BT2: rgb_matrix_set_color(HS_RGB_BLINK_INDEX_BT2,HS_LBACK_COLOR_BT2); break;
                            case DEVS_BT3: rgb_matrix_set_color(HS_RGB_BLINK_INDEX_BT3,HS_LBACK_COLOR_BT3); break;
                        }
                    } else {
                        linker_ok = true;
                        connect_ok_time = timer_read32();
                    }
                }
            } break;
            default:
                break;
        }
    }
}
