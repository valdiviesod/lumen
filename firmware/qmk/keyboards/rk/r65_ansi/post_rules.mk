RGB_MATRIX_CUSTOM_USER = yes
RGBLIGHT_DRIVER = custom

include keyboards/rk/r65_ansi/rgb_record/rgb_record.mk
include keyboards/rk/r65_ansi/wls/wls.mk
include keyboards/linker/wireless/wireless.mk

# Standard HID battery report over USB, enabled automatically when QMK core carries
# patches/qmk-hid-battery.patch (from github.com/nnoally/rk-r65-trimode-qmk).
# HID_BATTERY_ENABLE = no in a keymap's rules.mk turns it off.
ifeq ($(shell grep -q HID_BATTERY_ENABLE $(TOP_DIR)/tmk_core/protocol/report.h 2>/dev/null && echo yes),yes)
    HID_BATTERY_ENABLE ?= yes
endif
SRC += lumen_host.c
