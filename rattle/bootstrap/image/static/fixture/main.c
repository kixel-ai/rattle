// Copyright 2026 Anthropic PBC
// SPDX-License-Identifier: Apache-2.0

// Calls antt through the shims beside this, as compiled Rattle does. It prints the paths that a module names.

#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <string.h>

typedef struct Names Names;
typedef struct {
  const uint8_t *start;
  size_t length;
} Slice;

Names *rattle_shim_antt_3a_3afacade_3a_3anamed_5fpaths_01d644a3045a0239(const char *text, size_t length);
size_t rattle_shim_antt_3a_3afacade_3a_3aname_5fcount_b078f443523affee(Names *const *names);
Slice rattle_shim_antt_3a_3afacade_3a_3aname_5fat_3ef39e8539b47ef4(Names *const *names, size_t index);
void rattle_shim_antt_3a_3afacade_3a_3aimpl_2dDrop_2dfor_2dNames_3a_3adrop_911881d634ae4fa8(Names *const *names);

typedef struct {
  const uint8_t *start;
  size_t length;
} ByteSlice;

ByteSlice rattle_antt_kernel_build(void);
bool rattle_antt_check(const uint8_t *cache, size_t cache_length);

int main(int argc, char **argv) {
  if (argc != 2) return 2;
  ByteSlice build = rattle_antt_kernel_build();
  printf("Build %.*s\n", (int)build.length, (const char *)build.start);
  if (!rattle_antt_check((const uint8_t *)argv[1], strlen(argv[1]))) return 3;
  const char *text = "from Host.Numbers use one\n\nabbrev two : Host.Types.T\ntwo = one\n";
  Names *names = rattle_shim_antt_3a_3afacade_3a_3anamed_5fpaths_01d644a3045a0239(text, strlen(text));
  size_t count = rattle_shim_antt_3a_3afacade_3a_3aname_5fcount_b078f443523affee(&names);
  for (size_t index = 0; index < count; index++) {
    Slice name = rattle_shim_antt_3a_3afacade_3a_3aname_5fat_3ef39e8539b47ef4(&names, index);
    printf("%.*s\n", (int)name.length, (const char *)name.start);
  }
  rattle_shim_antt_3a_3afacade_3a_3aimpl_2dDrop_2dfor_2dNames_3a_3adrop_911881d634ae4fa8(&names);
  return 0;
}
