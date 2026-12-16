/* SPDX-License-Identifier: GPL-2.0 */
#ifndef _AJAZZ_INPUT_DIAG_H
#define _AJAZZ_INPUT_DIAG_H

#include "protocol.h"

int ajazz_input_diag_init(void);
void ajazz_input_diag_exit(void);
void ajazz_input_diag_snapshot(struct ajazz_input_diag *diag);

#endif /* _AJAZZ_INPUT_DIAG_H */
