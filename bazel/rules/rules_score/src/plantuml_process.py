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
"""One long-running `plantuml -pipe` process."""

import os
import re
import select
import subprocess
import tempfile
import time
from collections.abc import Sequence
from typing import IO

_DELIMITER = b"@@score-plantuml-end@@"
_TIMEOUT_SECONDS = 600  # only catches a hang
_TAIL = len(_DELIMITER) + 8  # the delimiter and the line break after it
# PlantUML also writes `!log` and JVM notes to stderr.
_REJECTED = re.compile(r"^ERROR\s*$", re.MULTILINE)
_CRASHED = re.compile(r"^Exception in thread |^[\w$]+(?:\.[\w$]+)+(?:Exception|Error)\b", re.MULTILINE)
# Both depend on the `-filename` of a run of its own.
_NEEDS_OWN_RUN = re.compile(r"%filename|%dirpath")
_READS_FILES = re.compile(r"!include|!import|!theme|%load_json|%file_exists")
_START = re.compile(r"^[ \t]*@start(\w+)", re.MULTILINE)


def pipe_input(uml: str) -> str | None:
    """Return *uml* as exactly one `@start…`/`@end…` block, or None if it cannot be one.

    The pipe answers once per block: more or less than one would shift every following answer.
    """
    starts = _START.findall(uml)
    if len(starts) > 1 or _NEEDS_OWN_RUN.search(uml):
        return None
    if not starts:
        uml = f"@startuml\n{uml}\n@enduml"
        starts = ["uml"]
    end = re.search(rf"^[ \t]*@end{starts[0]}\b.*$", uml, re.MULTILINE)
    if end is None:
        return None
    return uml[: end.end()] + "\n"


_REJECTION_BLOCK = re.compile(r"^ERROR\s*\n\d+\n(?:.*\n)*?Error line \d+ in [^\n]*(?:\n|\Z)", re.MULTILINE)


def _parse_rejection(messages: str, start_line: int) -> tuple[int | None, str]:
    """Parse PlantUML's ERROR block into a source line and message.

    PlantUML counts the line of the error from its `@start` line, which is line *start_line* of the
    source, or 0 where the source was wrapped in one.
    """
    lines = messages.splitlines()
    for index, line in enumerate(lines):
        if not _REJECTED.fullmatch(line):
            continue
        try:
            plantuml_line = int(lines[index + 1])
        except (IndexError, ValueError):
            return None, messages
        trailer = next(
            (i for i in range(index + 2, len(lines)) if lines[i].startswith("Error line ")),
            len(lines),
        )
        message = "\n".join(lines[index + 2 : trailer]).strip()
        if not message:
            return None, messages
        return start_line + plantuml_line, message
    return None, messages


def without_rejection(messages: str) -> str:
    """Return *messages* without PlantUML's ERROR block."""
    return _REJECTION_BLOCK.sub("", messages).strip()


class PlantumlPipe:
    """Draws one diagram after the other with one JVM, restarted where `!include` needs another directory."""

    def __init__(self, command: Sequence[str]) -> None:
        self._command = [*command, "-tsvg", "-pipe", "-pipedelimitor", _DELIMITER.decode()]
        self._process: subprocess.Popen[bytes] | None = None
        self._stderr: IO[bytes] | None = None
        self._cwd = ""
        self.messages = ""
        """What PlantUML wrote to stderr for the last diagram."""

    def render(self, uml: str, cwd: str) -> tuple[bytes, tuple[int | None, str] | None] | None:
        """Return the SVG and optional rejection for *uml*, or None if PlantUML crashed."""
        start = _START.search(uml)
        start_line = uml.count("\n", 0, start.start()) + 1 if start else 0
        data = pipe_input(uml)
        assert data is not None
        if self._process is not None and _READS_FILES.search(uml) and cwd != self._cwd:
            self.close()
        try:
            if self._process is None:
                self._start(cwd)
            self._process.stdin.write(data.encode("utf-8"))
            svg = self._read_answer()
        except OSError as error:
            self.messages = f"{error}\n{self._take_stderr()}".strip()
            self.close()
            return None
        self.messages = self._take_stderr()
        if _CRASHED.search(self.messages):
            return None
        rejection = _parse_rejection(self.messages, start_line) if _REJECTED.search(self.messages) else None
        return svg, rejection

    def close(self) -> None:
        if self._process is None:
            return
        self._process.kill()
        self._process.communicate()
        self._stderr.close()
        self._process = None

    def _start(self, cwd: str) -> None:
        self._stderr = tempfile.TemporaryFile()
        self._cwd = cwd
        self._process = subprocess.Popen(
            self._command,
            cwd=cwd,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=self._stderr,
            bufsize=0,
        )

    def _take_stderr(self) -> str:
        if self._process is None:
            return ""
        self._stderr.seek(0)
        text = self._stderr.read().decode(errors="replace").strip()
        self._stderr.seek(0)
        self._stderr.truncate()
        return text

    def _read_answer(self) -> bytes:
        stdout = self._process.stdout.fileno()
        answer = bytearray()
        deadline = time.monotonic() + _TIMEOUT_SECONDS
        while not bytes(answer[-_TAIL:]).rstrip().endswith(_DELIMITER):
            if not select.select([stdout], [], [], max(0, deadline - time.monotonic()))[0]:
                raise TimeoutError(f"no answer within {_TIMEOUT_SECONDS} s")
            chunk = os.read(stdout, 65536)
            if not chunk:
                raise BrokenPipeError("plantuml ended")
            answer += chunk
        # The line break after the previous delimiter may only arrive now.
        return bytes(answer.rstrip()[: -len(_DELIMITER)].lstrip())
