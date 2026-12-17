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

"""Add license information to both generated and drift-checked dependency locks."""

from pathlib import Path

from piptools.writer import OutputWriter
from python.private.pypi.dependency_resolver.dependency_resolver import main

_write_header = OutputWriter.write_header


def licensed_header(writer):
    """Carry the input recipe's license header into update and validation output."""
    for line in Path(__file__).with_name("requirements.in").read_text(encoding="utf-8").splitlines():
        if not line.startswith("#"):
            break
        yield line
    yield from _write_header(writer)


if __name__ == "__main__":
    OutputWriter.write_header = licensed_header
    main()
