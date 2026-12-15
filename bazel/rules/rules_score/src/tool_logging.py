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
"""The ``--log-level`` option shared by the rules_score command-line tools."""

import argparse
import logging

_LEVELS = {
    "error": logging.ERROR,
    "warn": logging.WARNING,
    "info": logging.INFO,
    "debug": logging.DEBUG,
}


def add_log_level_argument(parser: argparse.ArgumentParser) -> None:
    """Add ``--log-level`` (stored as ``log_level``) to ``parser``."""
    parser.add_argument(
        "--log-level",
        choices=list(_LEVELS),
        default="warn",
        dest="log_level",
        help="Log level for tool output (default: warn).",
    )


def configure_logging(level: str) -> None:
    """Send log records of the named ``--log-level`` to stderr."""
    logging.basicConfig(level=_LEVELS[level], format="%(levelname)s: %(message)s")
