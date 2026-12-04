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
"""sphinx-needs card layouts of the S-CORE theme."""

from typing import Any, Dict

DEFAULT_LAYOUT = "score"

NEEDS_LAYOUTS: Dict[str, Dict[str, Any]] = {
    DEFAULT_LAYOUT: {
        "grid": "complex",
        "layout": {
            "head_left": ['<<meta("title")>>'],
            "head": [
                '<<meta("status",prefix="status: ")>>',
                '<<meta("security",prefix="security: ")>>',
                '<<meta("safety",prefix="safety: ")>>',
            ],
            "head_right": [
                '<<collapse_button("meta",collapsed="icon:arrow-down-circle",'
                'visible="icon:arrow-right-circle",initial=False)>>',
            ],
            "meta_left": [
                '<<meta_all(no_links=True, exclude=["layout","style", '
                '"fully_verified_by", "status", "security", "safety"])>>',
                '<<meta_links_all(exclude=["fully_verified_by", "fully_verifies_back", '
                '"partially_verified_by", "partially_verifies_back"])>>',
            ],
            "meta_right": [],
            "footer_left": ["<<meta_id()>>"],
            "footer": ['<<meta("type_name")>>'],
            "footer_right": [],
        },
    },
    # Content only, without title
    "focus": {"grid": "content", "layout": {}},
}
