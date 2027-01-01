import pytest


@pytest.mark.trlc_spec("pkg.spec_a@1")
def test_one():
    assert True
