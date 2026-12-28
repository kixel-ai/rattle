// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0
// Keeps the guest's timers as timers of the runner.
#define _GNU_SOURCE
#include "timers.h"
#include "confine.h"
#include <errno.h>
#include <stdlib.h>
#include <sys/syscall.h>
#include <time.h>
#include <unistd.h>

// Linux may keep assigning new numbers even after deletion. Store only live timers.
static struct timer {
  unsigned id;
  int signal, thread, overrun;
  struct timer *next;
} *timers;
static int withdrawn = -1;

static struct timer **find_timer(unsigned id) {
  struct timer **slot = &timers;
  while (*slot && (*slot)->id != id) slot = &(*slot)->next;
  return slot;
}

static void remove_timer(struct timer **slot) {
  struct timer *old = *slot;
  *slot = old->next;
  free(old);
}

void forget_timers(void) {
  while (timers) remove_timer(&timers);
  withdrawn = -1;
}

// Every timer sends the runner a signal that is harmless to it.
static long create(int clock, const struct sigevent *given, int *answer) {
  struct timer asked = {.signal = SIGALRM, .next = timers};
  struct sigevent event = given ? *given : (struct sigevent){0};
  unsigned id;
  if (answer == NULL) return -EFAULT;
  if (clock == CLOCK_REALTIME_ALARM || clock == CLOCK_BOOTTIME_ALARM) return -EPERM;
  if (event.sigev_signo > 0 && event.sigev_signo <= 64) {
    asked.signal = event.sigev_signo;
    if (event.sigev_notify == SIGEV_THREAD_ID) asked.thread = event._sigev_un._tid;
    if (asked.thread > 0) event.sigev_notify = SIGEV_SIGNAL;
    event.sigev_signo = SIGSTKFLT;
  }
  if (clock < 0) clock |= ~7;  // it names a process or thread, taken to be the caller
  if (syscall(SYS_timer_create, clock, given ? &event : NULL, &id) != 0) return -errno;
  timers = malloc(sizeof *timers);
  must(timers != NULL, "malloc");
  asked.id = *answer = id;
  *timers = asked;
  return 0;
}

int keep_time(long number, const long *a, long *result) {
  switch (number) {
  case BECOME:
    for (struct timer *t = timers; t; t = t->next) syscall(SYS_timer_delete, t->id);
    forget_timers();
    return 0;
  case SYS_timer_create:
    *result = create(a[0], (struct sigevent *)a[1], (int *)a[2]);
    return 1;
  case SYS_timer_getoverrun:
  case SYS_timer_settime:
  case SYS_timer_delete:
  case SYS_timer_gettime: {
    struct timer **slot = find_timer(a[0]);
    if (!*slot) *result = -EINVAL;
    else if (number == SYS_timer_getoverrun) *result = (*slot)->overrun;
    else if ((*result = perform(number, a)) == 0 && number != SYS_timer_gettime) {
      withdrawn = (*slot)->id;
      if (number == SYS_timer_delete) remove_timer(slot);
      else (*slot)->overrun = 0;
    }
    return 1;
  }
  case SYS_alarm:
  case SYS_getitimer:
  case SYS_setitimer:
    *result = perform(number, a);
    return 1;
  default: return 0;
  }
}

int describe_timer(siginfo_t *found) {
  const struct timer *t = *find_timer(found->si_timerid);
  if (!t) return 0;
  found->si_signo = t->signal;
  ((long *)found)[15] = t->thread;
  return 1;
}

int withdrawn_timer(siginfo_t *found) {
  if (withdrawn < 0) return 0;
  *found = (siginfo_t){.si_code = SI_TIMER};
  found->si_timerid = withdrawn;
  withdrawn = -1;
  return 1;
}

void note_overrun(unsigned timer, int overrun) {
  struct timer *t = *find_timer(timer);
  if (t) t->overrun = overrun;
}
