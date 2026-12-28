// SPDX-License-Identifier: Apache-2.0
// Compare the host's and model's order of validating the count and the address.
#include <stdio.h>
#include <sys/syscall.h>
#include <sys/uio.h>
#include <unistd.h>
#include <errno.h>

int main(void) {
  int counts[] = {0, 1, UIO_MAXIOV, UIO_MAXIOV + 1, -1};
  for (size_t i = 0; i < sizeof counts / sizeof *counts; i++) {
    long result = syscall(SYS_writev, 1, NULL, counts[i]);
    printf("%d %ld\n", counts[i], result < 0 ? -errno : result);
  }
}
