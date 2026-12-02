// SPDX-License-Identifier: GPL-2.0
#include <linux/cpumask.h>
#include <linux/kernel.h>
#include <linux/kernel_stat.h>
#include <linux/mm.h>
#include <linux/mmzone.h>
#include <linux/percpu.h>
#include <linux/rcupdate.h>
#include <linux/sched.h>
#include <linux/sched/signal.h>
#include <linux/string.h>
#include <linux/timekeeping.h>
#include <linux/vm_event_item.h>
#include <linux/vmstat.h>
#include "protocol.h"
#include "telemetry.h"

static u64 pages_to_kb(unsigned long pages, unsigned int mem_unit)
{
	return ((u64)pages * mem_unit) >> 10;
}

static void collect_uptime(struct ajazz_telemetry *telem)
{
	telem->uptime_secs = (u64)ktime_get_boottime_seconds();
}

static void collect_tasks(struct ajazz_telemetry *telem)
{
	struct task_struct *p;
	struct task_struct *t;

	rcu_read_lock();
	for_each_process(p) {
		unsigned int state = READ_ONCE(p->__state);
		unsigned int exit_state = READ_ONCE(p->exit_state);

		telem->procs_total++;
		if (state == TASK_RUNNING)
			telem->procs_running++;
		else if (state & TASK_UNINTERRUPTIBLE)
			telem->procs_blocked++;
		else if (state & TASK_INTERRUPTIBLE)
			telem->procs_sleeping++;

		if (exit_state == EXIT_ZOMBIE)
			telem->procs_zombie++;

		for_each_thread(p, t) {
			telem->threads_total++;
			telem->ctx_voluntary += READ_ONCE(t->nvcsw);
			telem->ctx_involuntary += READ_ONCE(t->nivcsw);
		}
	}
	rcu_read_unlock();
}

static void collect_cpu(struct ajazz_telemetry *telem)
{
	int cpu;

	for_each_possible_cpu(cpu) {
		struct kernel_cpustat *kcs = &kcpustat_cpu(cpu);

		telem->cpu_user += kcs->cpustat[CPUTIME_USER] +
				   kcs->cpustat[CPUTIME_NICE];
		telem->cpu_system += kcs->cpustat[CPUTIME_SYSTEM] +
				     kcs->cpustat[CPUTIME_IRQ] +
				     kcs->cpustat[CPUTIME_SOFTIRQ];
		telem->cpu_idle += kcs->cpustat[CPUTIME_IDLE];
		telem->cpu_iowait += kcs->cpustat[CPUTIME_IOWAIT];
	}
}

static void collect_memory(struct ajazz_telemetry *telem)
{
	struct sysinfo si;
	long avail;
	unsigned long file_pages;

	si_meminfo(&si);
	avail = si_mem_available();
	if (avail < 0)
		avail = 0;

	file_pages = global_node_page_state(NR_FILE_PAGES);

	telem->mem_total_kb = pages_to_kb(si.totalram, si.mem_unit);
	telem->mem_free_kb = pages_to_kb(si.freeram, si.mem_unit);
	telem->mem_available_kb = pages_to_kb((unsigned long)avail, si.mem_unit);
	telem->mem_buffers_kb = pages_to_kb(si.bufferram, si.mem_unit);
	telem->mem_cached_kb = pages_to_kb(file_pages, PAGE_SIZE);
	if (telem->mem_cached_kb > telem->mem_buffers_kb)
		telem->mem_cached_kb -= telem->mem_buffers_kb;
}

static void collect_vm_events(struct ajazz_telemetry *telem)
{
#ifdef CONFIG_VM_EVENT_COUNTERS
	int cpu;
	u64 total_faults = 0;
	u64 major_faults = 0;

	for_each_possible_cpu(cpu) {
		struct vm_event_state *ves = &per_cpu(vm_event_states, cpu);

		total_faults += READ_ONCE(ves->event[PGFAULT]);
		major_faults += READ_ONCE(ves->event[PGMAJFAULT]);
	}

	telem->pgfault_major = major_faults;
	telem->pgfault_minor = total_faults >= major_faults ?
			       total_faults - major_faults : 0;
#endif
}

void ajazz_telemetry_collect(struct ajazz_telemetry *telem)
{
	memset(telem, 0, sizeof(*telem));

	collect_uptime(telem);
	collect_tasks(telem);
	collect_cpu(telem);
	collect_memory(telem);
	collect_vm_events(telem);
}
