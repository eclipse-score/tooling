"""Add traceability tags and test code snapshots to generated TRLC requirement pages.

The ``tags`` and ``snapshot`` subcommands read an RST page rendered from TRLC records and write
an enriched copy. Records are located by their ``.. requirement:definition::`` directive. The
``report`` subcommand does the same for the pages of a lobster-rst-report directory, whose items
are located by their ``.. dropdown::`` title. Links come from
lobster-trlc ``.lobster`` files, and tests are located by their
``@pytest.mark.trlc_spec("<package>.<record>@<version>")`` marker, so no TRLC parsing
and no test name matching happens here.
"""

import argparse
import ast
import json
import re
import shutil
import textwrap
from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path

_DEFINITION = re.compile(r"^\.\. requirement:definition:: (\S+)\s*$")
_REPORT_LABEL = re.compile(r"^\.\. _lobster-item-[0-9a-f]+:\s*$")
_TEST_FUNCTION = re.compile(r"^test_function: (\S.*)$", re.MULTILINE)
_MARKER = "trlc_spec"
_BODY = "   "

type Item = dict[str, object]
type Record = tuple[str | None, list[str]]


@dataclass(frozen=True)
class Snapshot:
    """Source of one test function, as it appears in its file."""

    path: str
    name: str
    qualified_name: str
    first_line: int
    code: str


def read_items(paths: Sequence[Path]) -> list[Item]:
    """Return the items of all given lobster files."""
    items: list[Item] = []
    for path in paths:
        items.extend(json.loads(path.read_text(encoding="utf-8")).get("data", []))
    return items


def versioned_name(tag: str) -> str:
    """Return the versioned record name of a lobster tag, e.g. ``pkg.rec@1`` for ``req pkg.rec@1``."""
    return tag.split(" ", 1)[-1]


def record_name(tag: str) -> str:
    """Return the record name of a lobster tag, e.g. ``pkg.rec`` for ``req pkg.rec@1``."""
    return versioned_name(tag).rsplit("@", 1)[0]


def split_records(page: str) -> list[Record]:
    """Split a page into its header and one block of lines per record definition."""
    records: list[Record] = [(None, [])]
    for line in page.splitlines():
        match = _DEFINITION.match(line)
        if match:
            records.append((match.group(1), []))
        records[-1][1].append(line)
    return records


def join_records(records: Sequence[Record]) -> str:
    """Join the blocks of :func:`split_records` back into a page."""
    return "\n".join(line for _, lines in records for line in lines) + "\n"


def append_to_record(lines: list[str], extra: Sequence[str]) -> None:
    """Append body lines to a record block, keeping a blank line around them."""
    while lines and not lines[-1].strip():
        lines.pop()
    lines.extend(["", *extra, ""])


def _reference(role: str, name: str) -> str:
    return f":requirement:{role}:`{name.rsplit('.', 1)[-1]} <{name}>`"


def _tag_line(label: str, role: str, names: Sequence[str]) -> list[str]:
    references = ", ".join(_reference(role, name) for name in dict.fromkeys(names))
    return [f"{_BODY}**{label}:** {references}", ""]


def add_relationship_tags(page: str, items: Sequence[Item]) -> str:
    """Add "Derived from" and "Verified by" tags to every record of the page.

    A record is derived from the records its item refers to and verified by the
    items that refer to it.
    """
    derived_from: dict[str, list[str]] = {}
    verified_by: dict[str, list[str]] = {}
    for item in items:
        name = str(item["name"])
        for ref in item.get("refs", []):
            target = record_name(str(ref))
            derived_from.setdefault(name, []).append(target)
            verified_by.setdefault(target, []).append(name)

    records = split_records(page)
    for name, lines in records[1:]:
        extra: list[str] = []
        if name in derived_from:
            extra += _tag_line("Derived from", "upstream-ref", derived_from[name])
        if name in verified_by:
            extra += _tag_line("Verified by", "downstream-ref", verified_by[name])
        if extra:
            append_to_record(lines, extra[:-1])
    return join_records(records)


def _is_marker(decorator: ast.expr) -> bool:
    if not isinstance(decorator, ast.Call):
        return False
    match decorator.func:
        case ast.Attribute(attr=name) | ast.Name(id=name):
            return name == _MARKER
    return False


def _marked_specifications(function: ast.FunctionDef | ast.AsyncFunctionDef) -> list[str]:
    specifications: list[str] = []
    for decorator in function.decorator_list:
        if isinstance(decorator, ast.Call) and _is_marker(decorator):
            specifications += [
                argument.value
                for argument in decorator.args
                if isinstance(argument, ast.Constant) and isinstance(argument.value, str)
            ]
    return specifications


def _marked_tests(path: str) -> list[tuple[str, Snapshot]]:
    """Return the test functions of a file that carry the trlc_spec marker, per marked specification."""
    text = Path(path).read_text(encoding="utf-8")
    lines = text.splitlines()
    found: list[tuple[str, Snapshot]] = []

    def visit(node: ast.AST, scope: list[str]) -> None:
        for child in ast.iter_child_nodes(node):
            if isinstance(child, ast.ClassDef):
                visit(child, [*scope, child.name])
            elif isinstance(child, ast.FunctionDef | ast.AsyncFunctionDef):
                first = min([child.lineno, *(decorator.lineno for decorator in child.decorator_list)])
                code = textwrap.dedent("\n".join(lines[first - 1 : child.end_lineno]))
                snapshot = Snapshot(path, child.name, ".".join([*scope, child.name]), first, code)
                found.extend((specification, snapshot) for specification in _marked_specifications(child))

    visit(ast.parse(text, filename=path), [])
    return found


def index_marked_tests(sources: Sequence[str]) -> dict[str, list[Snapshot]]:
    """Return the tests of the sources by the versioned specification they are marked with."""
    index: dict[str, list[Snapshot]] = {}
    for source in sources:
        for specification, snapshot in _marked_tests(source):
            index.setdefault(specification, []).append(snapshot)
    for snapshots in index.values():
        snapshots.sort(key=lambda snapshot: (snapshot.path, snapshot.first_line))
    return index


def _render_snapshots(snapshots: Sequence[Snapshot]) -> list[str]:
    inner = _BODY * 2
    lines: list[str] = []
    for snapshot in snapshots:
        code = [f"{inner}{line}" if line.strip() else "" for line in snapshot.code.splitlines()]
        lines += [
            f"{_BODY}**Test source:** ``{snapshot.path}::{snapshot.qualified_name}``",
            "",
            f"{_BODY}.. code-block:: python",
            f"{inner}:linenos:",
            f"{inner}:lineno-start: {snapshot.first_line}",
            "",
            *code,
            "",
        ]
    return lines[:-1]


def _tests_of_record(item: Item, marked: dict[str, list[Snapshot]]) -> list[Snapshot]:
    """Return the tests to show for a record.

    A test case record shows its own test function out of the tests marked with the
    specification it implements; any other record shows all tests marked with it.
    """
    function = _TEST_FUNCTION.search(str(item.get("text", "")))
    if function is None:
        return marked.get(versioned_name(str(item["tag"])), [])
    specifications = [versioned_name(str(ref)) for ref in item.get("refs", [])]
    tests = [test for spec in specifications for test in marked.get(spec, []) if test.name == function.group(1)]
    if len(tests) != 1:
        raise SystemExit(
            f"{item['name']}: expected exactly one test {function.group(1)} marked "
            f"{_MARKER}({', '.join(specifications)}), found {len(tests)}"
        )
    return tests


def add_test_snapshots(page: str, items: Sequence[Item], sources: Sequence[str]) -> str:
    """Append the source of the marked tests to the records of the page.

    Fails if a test is marked with a specification that is not among the items, which
    covers both unknown specifications and outdated versions.
    """
    marked = index_marked_tests(sources)
    known = {versioned_name(str(item["tag"])) for item in items}
    unknown = sorted(set(marked) - known)
    if unknown:
        raise SystemExit(f"tests marked {_MARKER} with unknown specifications: {', '.join(unknown)}")

    by_name = {str(item["name"]): item for item in items}
    records = split_records(page)
    for name, lines in records[1:]:
        if name in by_name:
            tests = _tests_of_record(by_name[name], marked)
            if tests:
                append_to_record(lines, _render_snapshots(tests))
    return join_records(records)


def _split_report_items(page: str, names: set[str]) -> list[Record]:
    """Split a lobster-rst-report page into its header and one block of lines per item.

    An item is a ``.. dropdown::`` whose title holds the name of one of ``names``. Its block
    starts at the ``.. _lobster-item-<hash>:`` label above it, if the item has one, so a
    block never ends between a label and the dropdown it names.
    """
    lines = page.splitlines()
    starts = [index for index, line in enumerate(lines) if line.startswith(".. dropdown::")]
    for position, start in enumerate(starts):
        above = start - 1
        while above >= 0 and not lines[above].strip():
            above -= 1
        if above >= 0 and _REPORT_LABEL.match(lines[above]):
            starts[position] = above
    records: list[Record] = [(None, lines[: starts[0]] if starts else lines)]
    for position, start in enumerate(starts):
        end = starts[position + 1] if position + 1 < len(starts) else len(lines)
        title = next(line for line in lines[start:end] if line.startswith(".. dropdown::"))
        words = re.sub(r"\\(.)", r"\1", title).split()
        records.append((next((name for name in names if name in words), None), lines[start:end]))
    return records


def add_report_snapshots(page: str, items: Sequence[Item], sources: Sequence[str]) -> str:
    """Append the source of its test function to every test case item of a lobster report page.

    Only items that name a ``test_function`` get a snapshot. The function must be one of the
    tests marked with a specification the item refers to, so a renamed function or an outdated
    marker version fails here instead of leaving the page without code.
    """
    marked = index_marked_tests(sources)
    known = {versioned_name(str(item["tag"])) for item in items}
    unknown = sorted(set(marked) - known)
    if unknown:
        raise SystemExit(f"tests marked {_MARKER} with unknown specifications: {', '.join(unknown)}")

    test_cases = {str(item["name"]): item for item in items if _TEST_FUNCTION.search(str(item.get("text", "")))}
    records = _split_report_items(page, set(test_cases))
    for name, lines in records[1:]:
        if name in test_cases:
            append_to_record(lines, _render_snapshots(_tests_of_record(test_cases[name], marked)))
    return join_records(records)


def snapshot_report(report_dir: Path, out_dir: Path, items: Sequence[Item], sources: Sequence[str]) -> None:
    """Copy a lobster-rst-report directory and add test snapshots to its test case items."""
    if out_dir.exists():
        shutil.rmtree(out_dir)
    # Bazel inputs are read-only. Copy the content, not the modes, so the pages can be rewritten.
    shutil.copytree(report_dir, out_dir, copy_function=shutil.copyfile)
    for page in sorted(out_dir.rglob("*.rst")):
        text = page.read_text(encoding="utf-8")
        enriched = add_report_snapshots(text, items, sources)
        if enriched != text.rstrip("\n") + "\n":
            page.write_text(enriched, encoding="utf-8")


def main(argv: Sequence[str] | None = None) -> int:
    """Run the command line interface."""
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)

    tags = commands.add_parser("tags", help="Add Derived from and Verified by tags.")
    tags.add_argument("--page", type=Path, required=True, help="RST page to enrich.")
    tags.add_argument("--out", type=Path, required=True, help="Enriched RST page.")
    tags.add_argument("traces", nargs="+", type=Path, help="lobster files with the links.")

    snapshot = commands.add_parser("snapshot", help="Add the source of the tests marked with a specification.")
    snapshot.add_argument("--page", type=Path, required=True, help="RST page to enrich.")
    snapshot.add_argument("--out", type=Path, required=True, help="Enriched RST page.")
    snapshot.add_argument("--traces", nargs="+", type=Path, required=True, help="lobster files of the records.")
    snapshot.add_argument("--sources", nargs="+", required=True, help="Python test sources.")

    report = commands.add_parser("report", help="Add test snapshots to the test cases of a lobster report.")
    report.add_argument("--report-dir", type=Path, required=True, help="Directory of lobster-rst-report pages.")
    report.add_argument("--out-dir", type=Path, required=True, help="Directory of the enriched pages.")
    report.add_argument("--traces", nargs="+", type=Path, required=True, help="lobster files of the records.")
    report.add_argument("--sources", nargs="+", required=True, help="Python test sources.")

    args = parser.parse_args(argv)
    if args.command == "report":
        snapshot_report(args.report_dir, args.out_dir, read_items(args.traces), args.sources)
        return 0
    page = args.page.read_text(encoding="utf-8")
    if args.command == "tags":
        result = add_relationship_tags(page, read_items(args.traces))
    else:
        result = add_test_snapshots(page, read_items(args.traces), args.sources)
    args.out.write_text(result, encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
