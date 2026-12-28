// SPDX-License-Identifier: Apache-2.0
// Compare the host's and model's validation of syscall buffers.
#include <stdio.h>
#include <sys/syscall.h>
#include <sys/uio.h>
#include <unistd.h>
#include <errno.h>

int main(void) {
  long queued = syscall(SYS_rt_sigqueueinfo, getpid(), 0, NULL);
  printf("siginfo %ld\n", queued < 0 ? -errno : queued);
  int counts[] = {0, 1, UIO_MAXIOV, UIO_MAXIOV + 1, -1};
  for (size_t i = 0; i < sizeof counts / sizeof *counts; i++) {
    long result = syscall(SYS_writev, 1, NULL, counts[i]);
    printf("%d %ld\n", counts[i], result < 0 ? -errno : result);
  }
}
