# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

"""What a build picks for all of its crates, as in `--//bazel:max_type_depth=256`."""

_LimitInfo = provider(doc = "A limit's words for the command line.", fields = ["words"])

def _limit_impl(ctx):
    value = ctx.build_setting_value
    if value and not value.isdigit():
        fail("%s has to be a number" % ctx.label)
    return _LimitInfo(words = ["--" + ctx.label.name.replace("_", "-"), value] if value else [])

limit = rule(
    doc = "An empty value means the compiler's default. It is a string, since an int flag has only 31 bits.",
    implementation = _limit_impl,
    build_setting = config.string(flag = True),
)

# Each is the compiler's option of that name.
LIMITS = [
    "max_constant_steps",
    "max_copied_static_bytes",
    "max_expanded_bytes",
    "max_foreign_types",
    "max_guarded_alternatives",
    "max_implied_bounds",
    "max_interpreted_block_bytes",
    "max_interpreted_call_depth",
    "max_interpreted_elements",
    "max_interpreted_steps",
    "max_macro_depth",
    "max_macro_steps",
    "max_nested_screenings",
    "max_nested_solvers",
    "max_type_depth",
    "search_depth",
]

# Only the steps that run antt take these, the logic's own among them, so another one compiles nothing again.
PROOF_LIMITS = ["max_proof_steps"]

PROOF_LIMIT_ATTRIBUTES = {
    "_proof_limits": attr.label_list(default = ["//bazel:" + name for name in PROOF_LIMITS]),
}

LIMIT_ATTRIBUTES = PROOF_LIMIT_ATTRIBUTES | {
    "_limits": attr.label_list(default = ["//bazel:" + name for name in LIMITS]),
}

def proof_limit_words(ctx):
    return [word for it in ctx.attr._proof_limits for word in it[_LimitInfo].words]

def limit_words(ctx, step, max_type_depth = -1):
    """Forward only the limits consumed by this step."""
    words = []
    for it in ctx.attr._limits:
        name = it.label.name
        if name == "max_type_depth":
            if max_type_depth >= 0:
                words += ["--max-type-depth", str(max_type_depth)]
                continue
        elif step in ("object", "link", "imports", "export", "typing", "verdict"):
            continue
        elif step == "interpret":
            if not name.startswith("max_interpreted_"):
                continue
        elif name == "max_interpreted_steps":
            continue
        words += it[_LimitInfo].words
    return words
