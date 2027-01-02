# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

"""What a test that reads a proof sets."""

# With `target_compatible_with = NEEDS_PROOF`, `bazel test //...` skips the target if --//bazel:prove=false, and naming
# it then is an error. Without this, the target fails, since each step that proves something does.
NEEDS_PROOF = select({
    Label("//bazel:unproving"): ["@platforms//:incompatible"],
    "//conditions:default": [],
})
