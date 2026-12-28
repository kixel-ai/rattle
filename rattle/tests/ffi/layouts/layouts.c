// Copyright 2026 Open Rattle contributors
// SPDX-License-Identifier: Apache-2.0

#include <stddef.h>
#include <stdint.h>

struct __attribute__((packed)) message {
  uint8_t kind;
  uint32_t length;
  double weight;
  __int128 wide;
};

#pragma pack(push, 4)
struct entry {
  uint16_t events;
  uint64_t data;
};
#pragma pack(pop)

enum shape_tag { CIRCLE, RECTANGLE, NOTHING };

struct shape {
  enum shape_tag tag;
  union {
    float radius;
    struct {
      float width, height;
    } rectangle;
  };
};

enum signal { HANGUP = 1, LOST = -2 };

int agree(size_t message, size_t entry, size_t shape, size_t length_at, size_t data_at) {
  return message == sizeof(struct message) && entry == sizeof(struct entry) && shape == sizeof(struct shape) &&
         length_at == offsetof(struct message, length) && data_at == offsetof(struct entry, data);
}

void update(struct message *it) {
  it->length += it->kind;
  it->weight = -it->weight;
  it->wide <<= 64;
}

uint64_t sum(const struct entry *entries, size_t count) {
  uint64_t all = 0;
  for (size_t i = 0; i < count; i++) all += entries[i].data * entries[i].events;
  return all;
}

float grow(struct shape *it) {
  switch (it->tag) {
  case CIRCLE:
    it->tag = RECTANGLE;
    it->rectangle.height = it->radius;
    it->rectangle.width = 2 * it->radius;
    return 0;
  case RECTANGLE:
    return it->rectangle.width * it->rectangle.height;
  default:
    return -1;
  }
}

enum signal other(enum signal it) { return it == HANGUP ? LOST : HANGUP; }
