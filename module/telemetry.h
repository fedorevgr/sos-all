/* SPDX-License-Identifier: GPL-2.0 */
#ifndef _AJAZZ_TELEMETRY_H
#define _AJAZZ_TELEMETRY_H

#include "protocol.h"

/**
 * ajazz_telemetry_collect - harvest current system metrics into @telem
 * @telem: output structure to populate (zeroed before collection)
 *
 * Aggregates system uptime, process state counts (under RCU), cumulative CPU
 * time across possible CPUs, and physical memory statistics. Safe to call from
 * process context on every read().
 */
void ajazz_telemetry_collect(struct ajazz_telemetry *telem);

#endif /* _AJAZZ_TELEMETRY_H */
