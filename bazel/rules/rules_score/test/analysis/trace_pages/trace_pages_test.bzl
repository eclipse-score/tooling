# *******************************************************************************
# Copyright (c) 2026 Contributors to the Eclipse Foundation
#
# See the NOTICE file(s) distributed with this work for additional
# information regarding copyright ownership.
#
# This program and the accompanying materials are made available under the
# terms of the Apache License Version 2.0 which is available at
# https://www.apache.org/licenses/LICENSE-2.0
#
# SPDX-License-Identifier: Apache-2.0
# *******************************************************************************
"""TL2 tests of the TRLC page rules and the traceability page rules."""

load("@rules_testing//lib:analysis_test.bzl", "analysis_test", "test_suite")
load("@rules_testing//lib:util.bzl", "util")
load("@score_tooling//bazel/rules/rules_score:providers.bzl", "FeatureRequirementsInfo", "SphinxSourcesInfo")
load("@score_tooling//bazel/rules/rules_score:test_trace_pages.bzl", "relationship_tags", "test_snapshots")
load("@score_tooling//bazel/rules/rules_score:trlc_pages.bzl", "requirements_with_pages", "trlc_page")
load("//lib:analysis.bzl", "doc_dests", "find_action")
load("//lib:fixtures.bzl", "fixture_asr", "fixture_feature_requirements")

_SPEC = Label("//lib:fixtures/trace/spec.lobster")
_CASE = Label("//lib:fixtures/trace/case.lobster")
_TESTS = Label("//lib:fixtures/trace/test_x.py")
_PAGE = Label("//lib:fixtures/trace/page.rst")

def _basenames(files):
    return [f.basename for f in files.to_list()]

def _names(paths):
    return [path.rpartition("/")[2] for path in paths]

def _argv_after(argv, flag):
    """Returns the arguments between `flag` and the next option."""
    values = []
    for arg in argv[argv.index(flag) + 1:]:
        if arg.startswith("--"):
            break
        values.append(arg)
    return values

def _relationship_tags_impl(env, target):
    action = find_action(env, target, "RelationshipTags")
    if action == None:
        return
    argv = action.argv
    env.expect.that_str(argv[1]).equals("tags")
    env.expect.that_collection(_names(_argv_after(argv, "--page"))).contains_exactly(["page.rst"])
    env.expect.that_collection(_names(argv[argv.index("--out") + 2:])).contains_exactly(["spec.lobster", "case.lobster"])
    env.expect.that_collection(_basenames(target[DefaultInfo].files)).contains_exactly([target.label.name + ".rst"])

def _relationship_tags_test(name):
    util.helper_target(relationship_tags, name = name + "_subject", page = _PAGE, traces = [_SPEC, _CASE])
    analysis_test(name = name, impl = _relationship_tags_impl, target = name + "_subject")

def _test_snapshots_impl(env, target):
    action = find_action(env, target, "TestSnapshots")
    if action == None:
        return
    argv = action.argv
    env.expect.that_str(argv[1]).equals("snapshot")
    env.expect.that_collection(_names(_argv_after(argv, "--traces"))).contains_exactly(["spec.lobster", "case.lobster"])
    env.expect.that_collection(_names(_argv_after(argv, "--sources"))).contains_exactly(["test_x.py"])

def _test_snapshots_test(name):
    util.helper_target(test_snapshots, name = name + "_subject", page = _PAGE, sources = [_TESTS], traces = [_SPEC, _CASE])
    analysis_test(name = name, impl = _test_snapshots_impl, target = name + "_subject")

def _trlc_page_impl(env, target):
    action = find_action(env, target, "TrlcPage")
    if action == None:
        return
    argv = action.argv
    env.expect.that_collection(_argv_after(argv, "--title")).contains_exactly(["Specifications"])
    env.expect.that_collection(_argv_after(argv, "--fields")).contains_exactly(["description", "priority"])

def _trlc_page_test(name):
    asr = fixture_asr(name + "_asr")
    feat = fixture_feature_requirements(name + "_feat", deps = [asr])
    util.helper_target(trlc_page, name = name + "_subject", testonly = True, fields = ["description", "priority"], reqs = [feat], title = "Specifications")
    analysis_test(name = name, impl = _trlc_page_impl, target = name + "_subject")

def _requirements_with_pages_impl(env, target):
    prefix = target.label.name.removesuffix("_subject")
    env.expect.that_collection(_basenames(target[FeatureRequirementsInfo].srcs)).contains_exactly([
        prefix + "_feat.lobster",
        prefix + "_extra.lobster",
    ])
    pages = [dest for dest in doc_dests(target[SphinxSourcesInfo]) if dest.endswith("/page.rst")]
    env.expect.that_collection(pages).contains_exactly([
        "feature_requirements/_main/{}/{}/page.rst".format(target.label.package, target.label.name),
    ])
    env.expect.that_bool(any([entry.endswith("/page") for entry in target[SphinxSourcesInfo].entries])).equals(True)

def _requirements_with_pages_test(name):
    asr = fixture_asr(name + "_asr")
    feat = fixture_feature_requirements(name + "_feat", deps = [asr])
    extra = fixture_feature_requirements(name + "_extra", deps = [asr])
    util.helper_target(requirements_with_pages, name = name + "_subject", testonly = True, pages = [_PAGE], requirement_traces = [extra], requirements = feat)
    analysis_test(name = name, impl = _requirements_with_pages_impl, target = name + "_subject")

def trace_pages_test_suite(name):
    """Registers the page rules' analysis tests as test suite `name`."""
    test_suite(
        name = name,
        tests = [
            _relationship_tags_test,
            _test_snapshots_test,
            _trlc_page_test,
            _requirements_with_pages_test,
        ],
    )
