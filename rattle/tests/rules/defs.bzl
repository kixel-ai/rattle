# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

"""Tests of the steps and options in the action graph, without running the actions."""

load("@bazel_skylib//lib:unittest.bzl", "analysistest", "asserts")
load("//bazel:proofs.bzl", "ProofInfo")

_GraphInfo = provider(fields = {"actions": "A depset of a target's actions, and those of all the targets below it."})

def _graph_impl(target, ctx):
    below = []
    for name in dir(ctx.rule.attr):
        value = getattr(ctx.rule.attr, name)
        for it in value if type(value) == "list" else [value]:
            if type(it) == "Target" and _GraphInfo in it:
                below.append(it[_GraphInfo].actions)
    return [_GraphInfo(actions = depset(target.actions, transitive = below))]

_graph = aspect(implementation = _graph_impl, attr_aspects = ["*"])

def _needed_files(target):
    """Every file that Bazel needs to build the target."""
    makers = {file: action for action in target[_GraphInfo].actions.to_list() for file in action.outputs.to_list()}
    validations = getattr(target[OutputGroupInfo], "_validation", depset())
    pending = [target[DefaultInfo].files, target[DefaultInfo].default_runfiles.files, validations]

    needed = set()
    for _ in range(len(makers) + 1):
        found = set(depset(transitive = pending).to_list()) - needed
        needed |= found
        pending = [makers[file].inputs for file in found if file in makers]
    return needed

def _proves_test_impl(ctx):
    needed = _needed_files(ctx.attr.target)
    errors = ["doesn't prove %s" % crate.label for crate in ctx.attr.proves if crate[ProofInfo].theorem not in needed]

    # Every step of proving reads the checked logic.
    if not ctx.attr.proves and ctx.file._logic in needed:
        errors.append("runs a proof")

    script = ctx.actions.declare_file(ctx.label.name + ".sh")
    lines = ['echo "Building %s %s."\n' % (ctx.attr.target.label, error) for error in errors]
    ctx.actions.write(script, "#!/bin/sh\n%sexit %d\n" % ("".join(lines), 1 if errors else 0), is_executable = True)
    return [DefaultInfo(executable = script)]

_proves_test = rule(
    implementation = _proves_test_impl,
    # Bazel doesn't run a tool's validations.
    attrs = {
        "proves": attr.label_list(providers = [ProofInfo], cfg = "exec"),
        "target": attr.label(aspects = [_graph], cfg = "exec"),
        "_logic": attr.label(default = "//bazel:checked_logic", allow_single_file = True, cfg = "exec"),
    },
    test = True,
)

def proves_test(**kwargs):
    """Checks that building `target` proves the crates in `proves`, or with none, that it runs no proof."""
    _proves_test(**dict(kwargs, size = "small"))

def _notes_test_impl(ctx):
    env = analysistest.begin(ctx)
    found = set()
    for action in analysistest.target_actions(env):
        if action.mnemonic.startswith("Rattle"):
            # The baseline generator optimizes nothing, so it has no notes and refuses the option.
            expected = ctx.attr.enabled and action.mnemonic in ctx.attr.steps and "--baseline" not in action.argv
            asserts.equals(env, expected, "--notes" in action.argv, action.mnemonic)
            found.add(action.mnemonic)
    for step in ctx.attr.steps:
        asserts.true(env, step in found, "missing " + step)
    return analysistest.end(env)

def _notes_test(enabled):
    return analysistest.make(
        _notes_test_impl,
        attrs = {"enabled": attr.bool(default = enabled), "steps": attr.string_list()},
        config_settings = {str(Label("//bazel:notes")): enabled},
    )

with_notes_test = _notes_test(True)
without_notes_test = _notes_test(False)

def _option_test_impl(ctx):
    env = analysistest.begin(ctx)
    found = [ctx.attr.option in it.argv for it in analysistest.target_actions(env) if it.mnemonic == ctx.attr.step]
    asserts.equals(env, [True], found)
    return analysistest.end(env)

# Checks that the target's one action of this kind gets the option.
option_test = analysistest.make(
    _option_test_impl,
    attrs = {"option": attr.string(), "step": attr.string()},
)

def _runs_test_impl(ctx):
    env = analysistest.begin(ctx)
    found = [action.mnemonic for action in analysistest.target_actions(env)]
    for step in ctx.attr.steps:
        asserts.true(env, step in found, "missing " + step)
    return analysistest.end(env)

# Checks that the target itself runs these steps.
runs_test = analysistest.make(_runs_test_impl, attrs = {"steps": attr.string_list()})

def _refused_test_impl(ctx):
    env = analysistest.begin(ctx)
    asserts.expect_failure(env, ctx.attr.message)
    return analysistest.end(env)

# Checks that the target's analysis fails with this message.
refused_test = analysistest.make(_refused_test_impl, attrs = {"message": attr.string()}, expect_failure = True)
