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
"""Shared helpers for TL2 analysis-contract tests (rules_testing)."""

load("@rules_testing//lib:truth.bzl", "matching")

# buildifier: disable=bzl-visibility
load("@score_tooling//bazel/rules/rules_score/private:docs_tree.bzl", "fileset_dests")

def doc_dests(info):
    """Returns the sorted doc tree paths of all files of a `SphinxSourcesInfo`."""
    return sorted([dest for fileset in info.files.to_list() for dest, _ in fileset_dests(fileset)])

# Verdict test tool (basename) -> flag that is passed only for maturity = "development".
VERDICT_MATURITY_FLAGS = {
    "trlc_check_runner": "--warn-only",
    "validation_cli": "--warn-on-errors",
}

def find_action(env, target, mnemonic, output_basename = None):
    """Returns the single action of `target` matching mnemonic and output.

    `output_basename` is a file name or a trailing path of an output, for example `static/index.rst`.
    Fails the test if zero or several actions match.

    Args:
        env: rules_testing analysis-test environment.
        target: Target whose actions are inspected.
        mnemonic: Action mnemonic to match.
        output_basename: Optional output basename or trailing path to match.

    Returns:
        The matching action, or None after reporting a failed expectation.
    """
    matches = [
        action
        for action in target.actions
        if action.mnemonic == mnemonic and
           (output_basename == None or
            any([
                out.short_path == output_basename or out.short_path.endswith("/" + output_basename)
                for out in action.outputs.to_list()
            ]))
    ]
    if len(matches) != 1:
        env.fail("expected exactly 1 {} action{}, found {}: {}".format(
            mnemonic,
            "" if output_basename == None else " writing " + output_basename,
            len(matches),
            sorted([
                "{}({})".format(a.mnemonic, ",".join([o.basename for o in a.outputs.to_list()]))
                for a in target.actions
            ]),
        ))
        return None
    return matches[0]

def file_write_json(env, target, output_basename):
    """Returns the decoded JSON content of the FileWrite action producing `output_basename`.

    Args:
        env: rules_testing analysis-test environment.
        target: Target whose action is inspected.
        output_basename: Output basename to match.

    Returns:
        Decoded JSON value, or None if the action is missing.
    """
    action = find_action(env, target, "FileWrite", output_basename)
    if action == None:
        return None
    return json.decode(action.content)

def lobster_levels(env, target, output_basename):
    """Returns {level name: level} of the LOBSTER config `output_basename`.

    Args:
        env: rules_testing analysis-test environment.
        target: Target whose action is inspected.
        output_basename: Output basename to match.

    Returns:
        Levels in config order, or an empty dictionary if the action is missing.
    """
    config = file_write_json(env, target, output_basename)
    if config == None:
        return {}
    return {level["name"]: level for level in config["levels"]}

def lobster_sources(level):
    """Returns the source paths of a LOBSTER level, one per line."""
    return "\n".join(level.get("source", []))

def output_path(env, target, mnemonic, output_basename):
    """Returns the exec-root relative path of an action output.

    Args:
        env: rules_testing analysis-test environment.
        target: Target whose action is inspected.
        mnemonic: Action mnemonic to match.
        output_basename: Output basename to return.

    Returns:
        Output path, or None if no matching action exists.
    """
    action = find_action(env, target, mnemonic, output_basename)
    if action == None:
        return None
    return [o for o in action.outputs.to_list() if o.basename == output_basename][0].path

def argv_of(env, target, mnemonic, output_basename = None):
    """Returns the argv list of the single matching action, or [] if it is missing."""
    action = find_action(env, target, mnemonic, output_basename)
    return [] if action == None else action.argv

def inputs_of(env, target, mnemonic, output_basename = None):
    """Returns the input files of the single matching action, or [] if it is missing."""
    action = find_action(env, target, mnemonic, output_basename)
    return [] if action == None else action.inputs.to_list()

def outputs_of(env, target, mnemonic, output_basename = None):
    """Returns the output files of the single matching action, or [] if it is missing."""
    action = find_action(env, target, mnemonic, output_basename)
    return [] if action == None else action.outputs.to_list()

def file_content(env, target, output_basename):
    """Returns the content of the FileWrite action producing `output_basename`, or "" if it is missing."""
    action = find_action(env, target, "FileWrite", output_basename)
    return "" if action == None else action.content

def flag_value(argv, flag):
    """Returns the argument following `flag` in `argv`, or None if absent.

    Args:
        argv: Argument list to search.
        flag: Flag whose following value is requested.

    Returns:
        Value following `flag`, or None if the flag or value is absent.
    """
    if flag not in argv:
        return None
    index = argv.index(flag) + 1
    return argv[index] if index < len(argv) else None

def expect_lock_findings_severity(env, target, maturity):
    """Asserts the coverage lock findings step of a component verdict is an error iff maturity is release.

    Args:
        env: rules_testing analysis-test environment.
        target: Component whose generated verdict script is inspected.
        maturity: Maturity value being tested.
    """
    env.expect.that_dict(verdict_findings_steps(env, target, "_lobster_ci_test_executable")).contains_exactly({
        "test_case_coverage.findings.txt": "WARNING" if maturity == "development" else "ERROR",
    })

def verdict_steps(env, target):
    """Returns {tool basename: argv} of the steps in the `<name>_verdict_test` script of `target`.

    Args:
        env: rules_testing analysis-test environment.
        target: Target whose generated verdict script is inspected.

    Returns:
        Mapping from tool basename to argument list.
    """
    script = file_content(env, target, target.label.name + "_verdict_test")
    steps = {}
    for line in script.split("\n"):
        for prefix in ("run_step ", "warn_step "):
            if not line.startswith(prefix):
                continue

            if line.endswith(' "$@"'):
                line = line[:-len(' "$@"')]

            # Steps are single-quoted tokens; test arguments contain no quotes.
            tokens = line[len(prefix) + 1:-1].split("' '")
            if prefix == "warn_step ":
                tokens = tokens[1:]
            steps[tokens[0].split("/")[-1]] = tokens[1:]
    return steps

def verdict_argv(env, target, tool):
    """Returns the argv of the verdict step running `tool`, or [] if it is missing.

    Args:
        env: rules_testing analysis-test environment.
        target: Target whose generated verdict script is inspected.
        tool: Tool basename to find.

    Returns:
        Tool argument list, or an empty list if no step matches.
    """
    steps = verdict_steps(env, target)
    if tool not in steps:
        env.fail("expected verdict step {}, found {}".format(tool, sorted(steps.keys())))
        return []
    return steps[tool]

def verdict_findings_steps(env, target, script_suffix = "_verdict_test"):
    """Returns {findings file basename: severity} of the findings steps in the `<name><script_suffix>` script of `target`.

    Args:
        env: rules_testing analysis-test environment.
        target: Target whose generated verdict script is inspected.
        script_suffix: Suffix of the generated verdict script name.

    Returns:
        Mapping from findings file basename to `ERROR` or `WARNING`.
    """
    script = file_content(env, target, target.label.name + script_suffix)
    steps = {}
    for line in script.split("\n"):
        if line.startswith("report_findings ") and not line.startswith("report_findings()"):
            path, severity = line[len("report_findings "):].rsplit(" ", 1)
            steps[path.strip("'").split("/")[-1]] = severity
    return steps

def expect_findings_severity(env, target, maturity):
    """Asserts the structural findings step is an error iff maturity is release.

    Args:
        env: rules_testing analysis-test environment.
        target: Target whose generated verdict script is inspected.
        maturity: Maturity value being tested.
    """
    env.expect.that_dict(verdict_findings_steps(env, target)).contains_exactly({
        "structural_findings.txt": "WARNING" if maturity == "development" else "ERROR",
    })

def expect_verdict_maturity_flags(env, target, maturity):
    """Asserts each verdict step carries its lenient flag iff maturity is development.

    Args:
        env: rules_testing analysis-test environment.
        target: Target whose generated verdict script is inspected.
        maturity: Maturity value being tested.
    """
    for tool in sorted(VERDICT_MATURITY_FLAGS.keys()):
        flag = VERDICT_MATURITY_FLAGS[tool]
        argv = verdict_argv(env, target, tool)
        if maturity == "development":
            env.expect.that_collection(argv).contains(flag)
        else:
            env.expect.that_collection(argv).contains_none_of([flag])

def expect_failure_message(env, target, message):
    """Asserts the analysis of `target` failed with a message containing `message`."""
    env.expect.that_target(target).failures().contains_predicate(matching.contains(message))
