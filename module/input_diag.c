// SPDX-License-Identifier: GPL-2.0
#include <linux/kernel.h>
#include <linux/kprobes.h>
#include <linux/ktime.h>
#include <linux/math64.h>
#include <linux/sched.h>
#include <linux/spinlock.h>
#include <linux/string.h>
#include <linux/tracepoint.h>
#include "input_diag.h"

#define AJAZZ_WAITER_SLOTS		256
#define AJAZZ_KBD_PROBE_MAXACTIVE	256
#define AJAZZ_LAT_RING_SIZE		32

#define AJAZZ_READ_KIND_TTY		1
#define AJAZZ_READ_KIND_EVDEV		2

struct waiter_slot {
	bool used;
	u8 kind;
	pid_t tid;
	pid_t tgid;
	u64 wake_ns;
};

struct kbd_probe_ctx {
	pid_t tid;
	u8 kind;
	bool tracked;
};

/*
 * raw_spinlock_t is mandatory here because probe_sched_wakeup runs inside the
 * scheduler's sched_wakeup tracepoint with rq->lock held and IRQs disabled.
 */
static DEFINE_RAW_SPINLOCK(diag_lock);

static struct waiter_slot waiter_table[AJAZZ_WAITER_SLOTS];
static u32 active_waiters;

static u64 lat_ring[AJAZZ_LAT_RING_SIZE];
static u32 lat_head;
static u32 lat_count;
static u64 lat_last_us;
static u64 lat_total_samples;

/* wake -> back-to-sleep-without-data intervals (herd losers) */
static u64 retry_ring[AJAZZ_LAT_RING_SIZE];
static u32 retry_head;
static u32 retry_count;
static u64 retry_last_us;
static u64 retry_total_samples;

static struct tracepoint *sched_wakeup_tp;
static struct tracepoint *sched_switch_tp;
static bool sched_wakeup_registered;
static bool sched_switch_registered;
static bool tty_rp_registered;
static bool evdev_rp_registered;

static int waiter_track_enter(struct kretprobe_instance *ri, u8 kind)
{
	struct kbd_probe_ctx *ctx = (struct kbd_probe_ctx *)ri->data;
	unsigned long flags;
	pid_t tid;
	pid_t tgid;
	int free_idx = -1;
	int i;

	ctx->tracked = false;

	if (current->flags & PF_KTHREAD)
		return 1;

	tid = current->pid;
	tgid = current->tgid;

	raw_spin_lock_irqsave(&diag_lock, flags);
	for (i = 0; i < AJAZZ_WAITER_SLOTS; i++) {
		if (waiter_table[i].used && waiter_table[i].tid == tid) {
			raw_spin_unlock_irqrestore(&diag_lock, flags);
			return 1;
		}
		if (!waiter_table[i].used && free_idx < 0)
			free_idx = i;
	}

	if (free_idx >= 0) {
		waiter_table[free_idx].used = true;
		waiter_table[free_idx].kind = kind;
		waiter_table[free_idx].tid = tid;
		waiter_table[free_idx].tgid = tgid;
		waiter_table[free_idx].wake_ns = 0;
		active_waiters++;
		ctx->tid = tid;
		ctx->kind = kind;
		ctx->tracked = true;
	}
	raw_spin_unlock_irqrestore(&diag_lock, flags);

	return ctx->tracked ? 0 : 1;
}

static int tty_read_entry(struct kretprobe_instance *ri, struct pt_regs *regs)
{
	return waiter_track_enter(ri, AJAZZ_READ_KIND_TTY);
}

static int evdev_read_entry(struct kretprobe_instance *ri, struct pt_regs *regs)
{
	return waiter_track_enter(ri, AJAZZ_READ_KIND_EVDEV);
}

static int waiter_track_ret(struct kretprobe_instance *ri, struct pt_regs *regs)
{
	struct kbd_probe_ctx *ctx = (struct kbd_probe_ctx *)ri->data;
	unsigned long flags;
	u64 wake_ns = 0;
	u64 now_ns;
	int i;

	if (!ctx->tracked)
		return 0;

	now_ns = ktime_get_ns();

	raw_spin_lock_irqsave(&diag_lock, flags);
	for (i = 0; i < AJAZZ_WAITER_SLOTS; i++) {
		if (waiter_table[i].used && waiter_table[i].tid == ctx->tid) {
			wake_ns = waiter_table[i].wake_ns;
			waiter_table[i].used = false;
			if (active_waiters > 0)
				active_waiters--;
			break;
		}
	}

	/* Record latency only when the reader genuinely slept and was woken. */
	if (wake_ns != 0 && now_ns > wake_ns) {
		u64 lat_us = (now_ns - wake_ns) / NSEC_PER_USEC;

		lat_ring[lat_head] = lat_us;
		lat_head = (lat_head + 1) % AJAZZ_LAT_RING_SIZE;
		if (lat_count < AJAZZ_LAT_RING_SIZE)
			lat_count++;
		lat_last_us = lat_us;
		lat_total_samples++;
	}
	raw_spin_unlock_irqrestore(&diag_lock, flags);

	return 0;
}

static void notrace probe_sched_wakeup(void *data, struct task_struct *p)
{
	unsigned long flags;
	pid_t tid;
	int i;

	if (!READ_ONCE(active_waiters))
		return;

	tid = p->pid;

	raw_spin_lock_irqsave(&diag_lock, flags);
	for (i = 0; i < AJAZZ_WAITER_SLOTS; i++) {
		if (waiter_table[i].used && waiter_table[i].tid == tid) {
			waiter_table[i].wake_ns = ktime_get_ns();
			break;
		}
	}
	raw_spin_unlock_irqrestore(&diag_lock, flags);
}

/*
 * Fires on every context switch while waiters exist: a tracked reader that
 * goes back to TASK_INTERRUPTIBLE sleep with a pending wake timestamp woke
 * up, found no data and lost the herd race. Record that interval separately
 * so starved readers are visible in the stats too.
 */
static void notrace probe_sched_switch(void *data, bool preempt,
		struct task_struct *prev, struct task_struct *next,
		unsigned int prev_state)
{
	unsigned long flags;
	u64 now_ns;
	pid_t tid;
	int i;

	if (!READ_ONCE(active_waiters))
		return;
	if (!(prev_state & TASK_INTERRUPTIBLE))
		return;

	tid = prev->pid;
	now_ns = ktime_get_ns();

	raw_spin_lock_irqsave(&diag_lock, flags);
	for (i = 0; i < AJAZZ_WAITER_SLOTS; i++) {
		if (waiter_table[i].used && waiter_table[i].tid == tid &&
		    waiter_table[i].wake_ns != 0) {
			u64 lat_us = (now_ns - waiter_table[i].wake_ns) / NSEC_PER_USEC;

			retry_ring[retry_head] = lat_us;
			retry_head = (retry_head + 1) % AJAZZ_LAT_RING_SIZE;
			if (retry_count < AJAZZ_LAT_RING_SIZE)
				retry_count++;
			retry_last_us = lat_us;
			retry_total_samples++;
			waiter_table[i].wake_ns = 0;
			break;
		}
	}
	raw_spin_unlock_irqrestore(&diag_lock, flags);
}

static void lookup_sched_wakeup_tp(struct tracepoint *tp, void *priv)
{
	if (!strcmp(tp->name, "sched_wakeup"))
		sched_wakeup_tp = tp;
	else if (!strcmp(tp->name, "sched_switch"))
		sched_switch_tp = tp;
}

static struct kretprobe tty_rp = {
	.kp.symbol_name = "n_tty_read",
	.entry_handler = tty_read_entry,
	.handler = waiter_track_ret,
	.data_size = sizeof(struct kbd_probe_ctx),
	.maxactive = AJAZZ_KBD_PROBE_MAXACTIVE,
};

static struct kretprobe evdev_rp = {
	.kp.symbol_name = "evdev_read",
	.entry_handler = evdev_read_entry,
	.handler = waiter_track_ret,
	.data_size = sizeof(struct kbd_probe_ctx),
	.maxactive = AJAZZ_KBD_PROBE_MAXACTIVE,
};

int ajazz_input_diag_init(void)
{
	int ret;

	sched_wakeup_tp = NULL;
	sched_switch_tp = NULL;
	for_each_kernel_tracepoint(lookup_sched_wakeup_tp, NULL);
	if (sched_wakeup_tp) {
		ret = tracepoint_probe_register(sched_wakeup_tp,
						(void *)probe_sched_wakeup,
						NULL);
		if (ret) {
			pr_warn("ajazz_display: sched_wakeup tracepoint failed: %d\n",
				ret);
		} else {
			sched_wakeup_registered = true;
		}
	} else {
		pr_warn("ajazz_display: sched_wakeup tracepoint not found\n");
	}

	if (sched_switch_tp) {
		ret = tracepoint_probe_register(sched_switch_tp,
						(void *)probe_sched_switch,
						NULL);
		if (ret) {
			pr_warn("ajazz_display: sched_switch tracepoint failed: %d\n",
				ret);
		} else {
			sched_switch_registered = true;
		}
	} else {
		pr_warn("ajazz_display: sched_switch tracepoint not found\n");
	}

	ret = register_kretprobe(&tty_rp);
	if (ret) {
		pr_warn("ajazz_display: kretprobe n_tty_read failed: %d\n", ret);
	} else {
		tty_rp_registered = true;
	}

	ret = register_kretprobe(&evdev_rp);
	if (ret) {
		pr_warn("ajazz_display: kretprobe evdev_read failed: %d\n", ret);
	} else {
		evdev_rp_registered = true;
	}

	pr_info("ajazz_display: input_diag ready (tty=%d, evdev=%d, wakeup_tp=%d, switch_tp=%d)\n",
		tty_rp_registered, evdev_rp_registered, sched_wakeup_registered,
		sched_switch_registered);
	return 0;
}

void ajazz_input_diag_exit(void)
{
	if (evdev_rp_registered) {
		unregister_kretprobe(&evdev_rp);
		evdev_rp_registered = false;
	}
	if (tty_rp_registered) {
		unregister_kretprobe(&tty_rp);
		tty_rp_registered = false;
	}
	if (sched_switch_registered && sched_switch_tp) {
		tracepoint_probe_unregister(sched_switch_tp,
					    (void *)probe_sched_switch,
					    NULL);
		sched_switch_registered = false;
	}
	if (sched_wakeup_registered && sched_wakeup_tp) {
		tracepoint_probe_unregister(sched_wakeup_tp,
					    (void *)probe_sched_wakeup,
					    NULL);
		tracepoint_synchronize_unregister();
		sched_wakeup_registered = false;
	}
}

static void sort_pids_asc(u32 *pids, u32 count)
{
	u32 i;

	for (i = 1; i < count; i++) {
		u32 key = pids[i];
		u32 j = i;

		while (j > 0 && pids[j - 1] > key) {
			pids[j] = pids[j - 1];
			j--;
		}
		pids[j] = key;
	}
}

void ajazz_input_diag_snapshot(struct ajazz_input_diag *diag)
{
	unsigned long flags;
	u32 unique_pids[AJAZZ_MAX_WAITER_PIDS];
	u32 unique_count = 0;
	u32 waiters = 0;
	u32 evdev_cnt = 0;
	u32 tty_cnt = 0;
	u64 sum_us = 0;
	u64 max_us = 0;
	u64 retry_sum_us = 0;
	u64 retry_max_us = 0;
	u32 samples_in_ring;
	u32 retry_in_ring;
	u32 i;
	u32 j;

	memset(diag, 0, sizeof(*diag));

	raw_spin_lock_irqsave(&diag_lock, flags);
	for (i = 0; i < AJAZZ_WAITER_SLOTS; i++) {
		u32 tgid;
		bool seen = false;

		if (!waiter_table[i].used)
			continue;

		waiters++;
		if (waiter_table[i].kind == AJAZZ_READ_KIND_EVDEV)
			evdev_cnt++;
		else
			tty_cnt++;

		tgid = (u32)waiter_table[i].tgid;
		for (j = 0; j < unique_count; j++) {
			if (unique_pids[j] == tgid) {
				seen = true;
				break;
			}
		}
		if (!seen && unique_count < AJAZZ_MAX_WAITER_PIDS)
			unique_pids[unique_count++] = tgid;
	}

	samples_in_ring = lat_count;
	for (i = 0; i < samples_in_ring; i++) {
		u64 v = lat_ring[i];

		sum_us += v;
		if (v > max_us)
			max_us = v;
	}

	diag->wake_lat_last_us = lat_last_us;
	diag->wake_samples = lat_total_samples;

	retry_in_ring = retry_count;
	for (i = 0; i < retry_in_ring; i++) {
		u64 v = retry_ring[i];

		retry_sum_us += v;
		if (v > retry_max_us)
			retry_max_us = v;
	}

	diag->retry_lat_last_us = retry_last_us;
	diag->retry_samples = retry_total_samples;
	raw_spin_unlock_irqrestore(&diag_lock, flags);

	sort_pids_asc(unique_pids, unique_count);

	diag->waiters_count = waiters;
	diag->evdev_waiters = evdev_cnt;
	diag->tty_waiters = tty_cnt;
	diag->probe_missed = (u32)(tty_rp.nmissed + evdev_rp.nmissed);
	for (i = 0; i < unique_count; i++)
		diag->waiter_pids[i] = unique_pids[i];
	if (samples_in_ring > 0)
		diag->wake_lat_avg_us = div64_u64(sum_us, samples_in_ring);
	diag->wake_lat_max_us = max_us;
	if (retry_in_ring > 0)
		diag->retry_lat_avg_us = div64_u64(retry_sum_us, retry_in_ring);
	diag->retry_lat_max_us = retry_max_us;
}
