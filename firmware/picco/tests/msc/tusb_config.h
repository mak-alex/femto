#pragma once
#include "../../components/folioink_msc/tusb_config.h"
#undef CFG_TUSB_OS
#undef CFG_TUSB_MCU
#define CFG_TUSB_OS OPT_OS_NONE
#define CFG_TUSB_MCU OPT_MCU_NONE
#define TUP_DCD_ENDPOINT_MAX 7
