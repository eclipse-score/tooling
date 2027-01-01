import os
import tempfile
import unittest
from pathlib import Path

import traceability_pages as pages

PAGE = """Records
=======
.. requirement:definition:: pkg.spec_a

   Spec A.

.. requirement:definition:: pkg.spec_b

   Spec B without tests.

.. requirement:definition:: pkg.case_a

   Case A.
"""

TEST_SOURCE = '''import pytest


class SuiteTest:
    @pytest.mark.nightly
    @pytest.mark.trlc_spec("pkg.spec_a@1")
    def test_one(self):
        assert True

    @pytest.mark.trlc_spec("pkg.spec_a@1")
    def test_two(self):
        assert True

    def test_unmarked(self):
        assert True
'''


def _items() -> list[pages.Item]:
    return [
        {"tag": "req pkg.spec_a@1", "name": "pkg.spec_a", "refs": ["req reqs.req_a@1", "req reqs.req_b@2"]},
        {"tag": "req pkg.spec_b@1", "name": "pkg.spec_b", "refs": []},
        {
            "tag": "req pkg.case_a@1",
            "name": "pkg.case_a",
            "refs": ["req pkg.spec_a@1"],
            "text": "description: Case.\n\ntest_target: //suite:main\n\ntest_function: test_two",
        },
    ]


class RelationshipTagsTest(unittest.TestCase):
    def test_tags_link_up_and_down(self) -> None:
        result = pages.add_relationship_tags(PAGE, _items())
        derived = (
            "   **Derived from:** :requirement:upstream-ref:`req_a <reqs.req_a>`, "
            ":requirement:upstream-ref:`req_b <reqs.req_b>`"
        )
        self.assertIn(derived, result)
        self.assertIn("   **Verified by:** :requirement:downstream-ref:`case_a <pkg.case_a>`", result)
        self.assertIn("   **Derived from:** :requirement:upstream-ref:`spec_a <pkg.spec_a>`", result)

    def test_unlinked_record_is_unchanged(self) -> None:
        result = pages.add_relationship_tags(PAGE, _items())
        self.assertIn(".. requirement:definition:: pkg.spec_b\n\n   Spec B without tests.\n\n.. requirement", result)


class TestSnapshotsTest(unittest.TestCase):
    def setUp(self) -> None:
        self._previous = os.getcwd()
        self._tmp = tempfile.TemporaryDirectory()
        os.chdir(self._tmp.name)
        Path("test_x.py").write_text(TEST_SOURCE, encoding="utf-8")

    def tearDown(self) -> None:
        os.chdir(self._previous)
        self._tmp.cleanup()

    def test_specification_shows_all_marked_tests(self) -> None:
        result = pages.add_test_snapshots(PAGE, _items(), ["test_x.py"])
        spec_a = result.split(".. requirement:definition:: pkg.spec_b")[0]
        self.assertIn("``test_x.py::SuiteTest.test_one``", spec_a)
        self.assertIn("``test_x.py::SuiteTest.test_two``", spec_a)
        self.assertNotIn("test_unmarked", result)
        self.assertIn("      @pytest.mark.trlc_spec(\"pkg.spec_a@1\")\n      def test_one(self):", spec_a)
        self.assertIn(":lineno-start: 5", spec_a)

    def test_test_case_shows_only_its_test_function(self) -> None:
        result = pages.add_test_snapshots(PAGE, _items(), ["test_x.py"])
        case_a = result.split(".. requirement:definition:: pkg.case_a")[1]
        self.assertIn("``test_x.py::SuiteTest.test_two``", case_a)
        self.assertNotIn("test_one", case_a)

    def test_specification_without_tests_is_unchanged(self) -> None:
        result = pages.add_test_snapshots(PAGE, _items(), ["test_x.py"])
        spec_b = result.split(".. requirement:definition:: pkg.spec_b")[1].split(".. requirement")[0]
        self.assertEqual(spec_b, "\n\n   Spec B without tests.\n\n")

    def test_outdated_marker_version_fails(self) -> None:
        items = _items()
        items[0]["tag"] = "req pkg.spec_a@2"
        with self.assertRaises(SystemExit):
            pages.add_test_snapshots(PAGE, items, ["test_x.py"])

    def test_test_case_without_marked_function_fails(self) -> None:
        items = _items()
        items[2]["text"] = "test_function: test_unmarked"
        with self.assertRaises(SystemExit):
            pages.add_test_snapshots(PAGE, items, ["test_x.py"])


class ReportSnapshotsTest(unittest.TestCase):
    REPORT_PAGE = """Test Cases
==========

.. _lobster-item-0123abcd:

.. dropdown:: [OK] TRLC Testcase pkg.case\\_a
   :class-title: sd-bg-success sd-text-white

   .. pull-quote::

      test_function: test_two

   **Source:** `file.trlc:1:1 <file.trlc#L1>`__

.. _lobster-item-4567ef01:

.. dropdown:: [OK] TRLC Testspec pkg.spec\\_a
   :class-title: sd-bg-success sd-text-white

   .. pull-quote::

      description: Spec.
"""

    def setUp(self) -> None:
        self._previous = os.getcwd()
        self._tmp = tempfile.TemporaryDirectory()
        os.chdir(self._tmp.name)
        Path("test_x.py").write_text(TEST_SOURCE, encoding="utf-8")

    def tearDown(self) -> None:
        os.chdir(self._previous)
        self._tmp.cleanup()

    def test_only_the_test_case_item_gets_its_function(self) -> None:
        result = pages.add_report_snapshots(self.REPORT_PAGE, _items(), ["test_x.py"])
        case_item, spec_item = result.split(".. _lobster-item-4567ef01:")
        self.assertIn("   **Test source:** ``test_x.py::SuiteTest.test_two``", case_item)
        self.assertIn("      def test_two(self):", case_item)
        self.assertNotIn("test_one", result)
        self.assertNotIn("Test source", spec_item)

    def test_status_badges_and_unlabeled_items(self) -> None:
        page = (
            "Test Cases\n==========\n\n"
            ".. dropdown:: :bdg-success-line:`OK` pkg.case\\_a :bdg-muted-line:`TRLC Testcase`\n"
            "   :class-container: lobster-item\n\n"
            "   .. pull-quote::\n\n      test_function: test_two\n\n"
            "   :Source: ``case.trlc:1:1``\n\n"
            ".. _lobster-item-89abcdef:\n\n"
            ".. dropdown:: :bdg-success-line:`OK` pkg.spec\\_a :bdg-muted-line:`TRLC Testspec`\n"
            "   :class-container: lobster-item\n\n"
            "   Spec.\n"
        )
        result = pages.add_report_snapshots(page, _items(), ["test_x.py"])
        case_item, label_and_spec = result.split(".. _lobster-item-89abcdef:")
        self.assertIn("   **Test source:** ``test_x.py::SuiteTest.test_two``", case_item)
        self.assertTrue(label_and_spec.lstrip().startswith(".. dropdown::"))
        self.assertNotIn("Test source", label_and_spec)

    def test_report_directory_is_copied_and_enriched(self) -> None:
        source = Path("generated")
        source.mkdir()
        (source / "test_cases.rst").write_text(self.REPORT_PAGE, encoding="utf-8")
        (source / "index.rst").write_text("Index\n=====\n", encoding="utf-8")
        for page in source.iterdir():
            page.chmod(0o444)
        pages.snapshot_report(source, Path("published"), _items(), ["test_x.py"])
        self.assertIn("Test source", (Path("published") / "test_cases.rst").read_text(encoding="utf-8"))
        self.assertEqual((Path("published") / "index.rst").read_text(encoding="utf-8"), "Index\n=====\n")
        self.assertNotIn("Test source", (source / "test_cases.rst").read_text(encoding="utf-8"))

    def test_missing_test_function_fails(self) -> None:
        items = _items()
        items[2]["text"] = "test_function: test_unmarked"
        with self.assertRaises(SystemExit):
            pages.add_report_snapshots(self.REPORT_PAGE, items, ["test_x.py"])


if __name__ == "__main__":
    unittest.main()
