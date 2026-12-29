# SPDX-License-Identifier: Apache-2.0

"""Read the same interfaces and contracts as a crate using std."""

load("//bazel:proofs.bzl", "ProofInfo", "contracts_below")
load("//bazel:rules.bzl", "CrateInfo")

def _inputs_impl(ctx):
    interfaces = [dep[CrateInfo].interface for dep in ctx.attr.deps]
    below = contracts_below(ctx)
    return [DefaultInfo(files = depset(interfaces + below.keys() + below.values()))]

inputs = rule(
    implementation = _inputs_impl,
    attrs = {"deps": attr.label_list(providers = [CrateInfo, ProofInfo])},
)
