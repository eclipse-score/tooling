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

"""Package-local license header for rules_python's dependency lock generator."""

load("@rules_python//python:defs.bzl", "py_binary", "py_test")
load("@rules_python//python:pip.bzl", "compile_pip_requirements")

def _licensed_args(kwargs):
    return dict(kwargs, srcs = kwargs["srcs"] + ["requirements_compile.py"], main = "requirements_compile.py")

def _licensed_binary(**kwargs):
    py_binary(**_licensed_args(kwargs))

def _licensed_test(**kwargs):
    py_test(**_licensed_args(kwargs))

def licensed_requirements(**kwargs):
    """Keep the standard .update/.test interfaces and resolution behavior."""
    compile_pip_requirements(py_binary = _licensed_binary, py_test = _licensed_test, **kwargs)
