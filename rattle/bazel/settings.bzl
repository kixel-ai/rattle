# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

"""Small typed build settings shared by the proof rules."""

BuildIntInfo = provider(
    doc = "The value of an integer build setting.",
    fields = ["value"],
)

def _build_int_impl(ctx):
    return BuildIntInfo(value = ctx.build_setting_value)

build_int = rule(
    doc = "An integer build setting exposed to Starlark rules.",
    implementation = _build_int_impl,
    build_setting = config.int(flag = True),
)
