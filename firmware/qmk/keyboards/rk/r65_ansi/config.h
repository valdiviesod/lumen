// Copyright 2024 sdk66 (@sdk66)
// SPDX-License-Identifier: GPL-2.0-or-later

#pragma once

#define USB_POWER_EN_PIN                    B1 // USB ENABLE pin
#define LED_POWER_EN_PIN                    A5 // LED ENABLE pin
#define HS_BAT_CABLE_PIN                    A7 // USB insertion detection pin
#define HS_LED_BOOSTING_PIN                 D2 // LED BOOSTING
// #define HS_LED_EN_PIN                       D2 // LED POWER ENABLE
#define VIA_FIRMWARE_VERSION                DEVICE_VER 

#define BAT_FULL_PIN                        A15
#define BAT_FULL_STATE                      1

#define MM_BT_DEF_PIN                       C15 // R65: swapped vs R75Pro (BT and 2.4G switch positions were inverted)
#define MM_2G4_DEF_PIN                      C14
#define MD_BT1_NAME                         "R65"
#define MD_BT2_NAME                         "R65"
#define MD_BT3_NAME                         "R65"
#define MD_DONGLE_PRODUCT                   "RK2.4G  Dongle"

/* Device Connection RGB Indicator Light Index And Color */
#define HS_RGB_BLINK_INDEX_BT1              50  // R65: Q
#define HS_RGB_BLINK_INDEX_BT2              49  // R65: W
#define HS_RGB_BLINK_INDEX_BT3              48  // R65: E
#define HS_RGB_BLINK_INDEX_2G4              41  // R65: P
#define HS_RGB_BLINK_INDEX_USB              52  // R65: Esc

#define WIITE_B                             0X10

#define HS_LBACK_COLOR_BT1                  RGB_RED
#define HS_LBACK_COLOR_BT2                  RGB_BLUE
#define HS_LBACK_COLOR_BT3                  RGB_GREEN
#define HS_LBACK_COLOR_2G4                  RGB_WHITE
#define HS_LBACK_COLOR_USB                  RGB_WHITE

#define HS_PAIR_COLOR_BT1                   RGB_RED
#define HS_PAIR_COLOR_BT2                   RGB_BLUE
#define HS_PAIR_COLOR_BT3                   RGB_GREEN
#define HS_PAIR_COLOR_2G4                   RGB_WHITE
#define HS_PAIR_COLOR_USB                   RGB_WHITE

#define HS_SUCCEED_TIME                    (2 * 1000)

/* Battery */
#define BATTERY_CAPACITY_LOW                15
#define BATTERY_CAPACITY_STOP               0
#define RGB_MATRIX_BAT_INDEX_MAP            {53, 54, 55, 56, 57, 58, 59, 60, 61, 62} // R65: keys 1..0

#define HS_DEBOUNCE
#define USB_POWER_DOWN_DELAY 7000

/* Idle on battery (2.4G/BT, cable unplugged): dim the backlight, then cut LED power, then deep sleep.
 * Any key or knob turn restores everything. 0 disables a stage. */
#define HS_IDLE_DIM_TIMEOUT                 (60 * 1000)
#define HS_IDLE_OFF_TIMEOUT                 (3 * 60 * 1000)
#define HS_IDLE_DIM_DIVISOR                 4
#define LPWR_TIMEOUT                        (10 * 60 * 1000) // deep sleep (MCU stop)
#define RGB_MATRIX_SLEEP                    // lets rgb_matrix_set_suspend_state() blank the matrix
// #define GPIO_UART_ENABLE

/* Status Indicator Lamp */
#define RGB_MATRIX_BLINK_INDEX_ALL          0xFF 
#define RGB_MATRIX_BLINK_INDEX_BAT          250
#define RGB_MATRIX_BLINK_INDEX_IND          251
#define RGB_MATRIX_BLINK_COUNT              5

#define HS_MATRIX_BLINK_INDEX_BAT           1
#define HS_RGB_BLINK_INDEX_SYS_WIN          24  // R65: A
#define HS_RGB_BLINK_INDEX_SYS_MAC          25  // R65: S
// #define HS_RGB_INDEX_CAPS                   7
// #define HS_RGB_INDEX_NUM                    0 
// #define HS_RGB_INDEX_SCR                    1
// #define HS_RGB_INDEX_WIN_LOCK               8
// #define HS_RGB_BLINK_INDEX_REC              24
// #define HS_RGB_BLINK_INDEX_VAI              95
// #define HS_RGB_BLINK_INDEX_VAD              103
// #define HS_RGB_BLINK_INDEX_SPI              102
// #define HS_RGB_BLINK_INDEX_SPD              104
// #define HS_RGB_BLINK_INDEX_DEB              80
// #define HS_RGB_BLINK_INDEX_SYS_TEM          90
// #define HS_RGB_BLINK_INDEX_FREQ             114
// #define HS_RGB_BLINK_INDEX_MUSIC            35 // 

/*LED*/
#define LED_PIN_ON_STATE 0
#define LED_CAPS_PIN C5   // R65 tri-mode: C4 is a matrix column; stock fw inits C5/A8/B0 high (off)
#define LED_WIN_PIN A8   // stock fw: output, init high
// R65: B8 is the knob's common return, not the charging LED as on the R75Pro (that one is B0). Driving it
// high (LED "off") on battery left the knob dead over 2.4G/BT; keep it low.
#define HS_ENCODER_COMMON_PIN B8
#define LED_CHARING_PIN B0 // R65: the third indicator LED (bottom, between Fn and Left), active low

/*  ENCODER */
#define HS_ENCODERS_PAD_A B6
#define HS_ENCODERS_PAD_B B7
#define ENCODER_MAP_KEY_DELAY 10
#define LP_PAL_EVENT_MODE PAL_EVENT_MODE_FALLING_EDGE
#define ENCODER_DEFAULT_POS 0x3  
#define ENCODER_RESOLUTION  4
#define ENCODER_DIRECTION_FLIP // R65 knob: A/B wired opposite to the R75Pro

/*  IIC INIT */
#define I2C_DRIVER        I2CD1
#define I2C1_OPMODE       OPMODE_I2C
#define I2C1_CLOCK_SPEED  100000

/* UART */
#define UART_DRIVER                         SD3
#define UART_TX_PIN                         C10
#define UART_TX_PAL_MODE                    7
#define UART_RX_PIN                         C11
#define UART_RX_PAL_MODE                    7

/* SPI */
#define SPI_DRIVER                          SPIDQ
#define SPI_SCK_PIN                         B3
#define SPI_MOSI_PIN                        B5
#define SPI_MISO_PIN                        B4

/* Flash */
#define EXTERNAL_FLASH_SPI_SLAVE_SELECT_PIN C12
#define WEAR_LEVELING_LOGICAL_SIZE          (WEAR_LEVELING_BACKING_SIZE / 2)
#define VIA_EEPROM_ALLOW_RESET 

/* RGB Matrix */
#define WS2812_BYTE_ORDER WS2812_BYTE_ORDER_GRB
#define RGB_MATRIX_FRAMEBUFFER_EFFECTS // typing heatmap + digital rain
#define RGB_MATRIX_KEYPRESSES
// #define RGB_TRIGGER_ON_KEYDOWN

/* RGB Light */
#define RGBLED_NUM 10
#define RGBLIGHT_CUSTOM_DRIVER
#define RGBLIGHT_DISABLE_KEYCODES
#define BREATHING_VAL           30
#define RAINBOW_MOOD            30
#define LED_TYPE                RGB
#define RGBLIGHT_LIMIT_VAL      20
#define RGBLIGHT_LED_MAP {0, 1, 2, 3, 4, 5, 6, 7}

#define WS2812_SPI_DRIVER       SPIDM2
#define WS2812_SPI_DIVISOR      32


/* rgb_record */
#define ENABLE_RGB_MATRIX_RGBR_PLAY
#define RGBREC_CHANNEL_NUM         4
#define EECONFIG_CONFINFO_USE_SIZE (4 + 16)
#define EECONFIG_RGBREC_USE_SIZE   (RGBREC_CHANNEL_NUM * MATRIX_ROWS * MATRIX_COLS * 2)
#define EECONFIG_USER_DATA_SIZE    (EECONFIG_RGBREC_USE_SIZE + EECONFIG_CONFINFO_USE_SIZE)
#define RGBREC_EECONFIG_ADDR       (uint8_t *)(EECONFIG_USER_DATABLOCK)
#define CONFINFO_EECONFIG_ADDR     (uint32_t *)((uint32_t)RGBREC_EECONFIG_ADDR + (uint32_t)EECONFIG_RGBREC_USE_SIZE)