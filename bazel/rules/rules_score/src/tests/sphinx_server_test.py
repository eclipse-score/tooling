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

"""Checks that `<name>.serve` serves the HTML site from its rlocation path."""

import os
import re
import subprocess
import sys
import time
import urllib.request
from http import HTTPStatus

from python.runfiles import runfiles


def test_serves_site_from_rlocation_path() -> None:
    """Given the site rlocation path / When the server starts / Then index.html is served."""
    resolver = runfiles.Create()
    assert resolver is not None
    server = resolver.Rlocation(os.environ["SPHINX_SERVER"])
    assert server is not None
    env = dict(os.environ)
    env.update({k: v for k, v in resolver.EnvVars().items() if v is not None})
    proc = subprocess.Popen(
        [sys.executable, "-u", server, os.environ["RULES_SCORE_SITE"]],
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        env=env,
    )
    try:
        assert proc.stdout is not None
        address = None
        deadline = time.monotonic() + 30
        while address is None and time.monotonic() < deadline:
            line = proc.stdout.readline()
            if not line:
                break
            match = re.search(r"Address: http://[^:]+:(\d+)", line)
            if match:
                address = f"http://127.0.0.1:{match.group(1)}"
        assert address, "server did not report its address"
        with urllib.request.urlopen(f"{address}/index.html", timeout=10) as response:
            assert response.status == HTTPStatus.OK
    finally:
        proc.terminate()
        proc.wait(timeout=10)
