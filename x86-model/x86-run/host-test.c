// SPDX-License-Identifier: Apache-2.0
// The stand-in's policy on private descriptors, and the runner's POSIX timer bookkeeping.
#define _GNU_SOURCE
#include "confine.h"
#include "timers.h"
#include <asm/ioctls.h>
#include <assert.h>
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdlib.h>
#include <sys/socket.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

static void terminal_and_signals(void) {
  int terminal = posix_openpt(O_RDWR | O_NOCTTY);
  assert(terminal >= 0 && isatty(terminal));
  assert(answer(SYS_ioctl, (long[6]){terminal, TIOCSTI, 0}) == -EPERM);
  close(terminal);

  assert(answer(SYS_rt_sigqueueinfo, (long[6]){getpid(), 0, 0}) == -EFAULT);
  siginfo_t reserved = {.si_code = AIMED};
  assert(answer(SYS_rt_sigqueueinfo, (long[6]){getpid(), 0, (long)&reserved}) == -EPERM);
  assert(answer(SYS_rt_tgsigqueueinfo, (long[6]){getpid(), 1, 0, (long)&reserved}) == -EPERM);
}

static void offline_messages(void) {
  int pair[2];
  assert(socketpair(AF_UNIX, SOCK_DGRAM, 0, pair) == 0);
  struct sockaddr name = {.sa_family = AF_UNIX};
  struct iovec data = {(void *)"x", 1};
  struct msghdr msg = {.msg_name = &name, .msg_iov = &data, .msg_iovlen = 1};
  long to[6] = {pair[0], (long)data.iov_base, 1, 0, (long)&name, 0};
  long send[6] = {pair[0], (long)&msg};
  assert(answer(SYS_sendto, to) == 1);
  assert(answer(SYS_sendmsg, send) == 1);
  to[5] = msg.msg_namelen = sizeof name;
  assert(answer(SYS_sendto, to) == -EACCES);
  assert(answer(SYS_sendmsg, send) == -EACCES);
  msg.msg_namelen = 0;
  struct cmsghdr headers[2] = {{sizeof *headers, SOL_SOCKET, 0}, {sizeof *headers, 0, 0}};
  msg.msg_control = headers;
  msg.msg_controllen = sizeof headers;
  assert(answer(SYS_sendmsg, send) == -EACCES);
  headers[1].cmsg_level = SOL_SOCKET;
  send[0] = -1;
  assert(answer(SYS_sendmsg, send) == -EBADF);
  for (size_t i = 0; i < 2; i++) {
    headers[i].cmsg_len = sizeof *headers - 1;
    assert(answer(SYS_sendmsg, send) == -EACCES);
    headers[i].cmsg_len = SIZE_MAX;
    assert(answer(SYS_sendmsg, send) == -EACCES);
    headers[i].cmsg_len = sizeof *headers;
  }
  close(pair[0]);
  close(pair[1]);
}

static int make_timer(void) {
  int id;
  long result;
  long args[6] = {CLOCK_MONOTONIC, 0, (long)&id};
  assert(keep_time(SYS_timer_create, args, &result) && !result);
  return id;
}

static void live_timers(void) {
  int first = make_timer(), second = make_timer();
  siginfo_t found = {.si_timerid = first};
  long result;
  assert(describe_timer(&found) && found.si_signo == SIGALRM);
  assert(keep_time(SYS_timer_delete, (long[6]){first}, &result) && !result);
  assert(!describe_timer(&found));
  found.si_timerid = second;
  note_overrun(second, 3);
  assert(keep_time(SYS_timer_getoverrun, (long[6]){second}, &result) && result == 3);
  pid_t child = fork();
  assert(child >= 0);
  if (!child) {
    forget_timers();
    assert(!withdrawn_timer(&found) && !describe_timer(&found));
    _exit(0);
  }
  int status;
  assert(waitpid(child, &status, 0) == child && status == 0);
  assert(withdrawn_timer(&found) && found.si_timerid == first && !withdrawn_timer(&found));
  found.si_timerid = second;
  assert(describe_timer(&found));
  assert(!keep_time(BECOME, NULL, &result));
  assert(!describe_timer(&found) && !withdrawn_timer(&found));
}

int main(void) {
  terminal_and_signals();
  offline_messages();
  live_timers();
}
