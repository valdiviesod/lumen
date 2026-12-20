// Lumen host lighting: the PC streams per-key colours over raw HID; nothing is written to flash.
#pragma once
#include <stdbool.h>
#include <stdint.h>
#include "color.h"

#define LUMEN_CMD_FRAME 0xF0 // [F0, start, count<=9, r,g,b * count]   no reply
#define LUMEN_CMD_STOP  0xF1 // back to the saved effect                 echoed
#define LUMEN_CMD_INFO  0xF2 // -> [F2, 'L', 'M', proto, led_count, active]
#define LUMEN_CMD_LEDS  0xF3 // [F3, start, count<=9] -> x,y,flags * count
#define LUMEN_PROTO     1
#define LUMEN_TIMEOUT   3000 // ms without frames -> saved effect

bool lumen_host_command(uint8_t *data, uint8_t length);
void lumen_host_task(void);
rgb_t lumen_host_color(uint8_t index);
