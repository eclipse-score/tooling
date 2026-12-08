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

"""The `rules_score` tag carried by every target of a rules_score macro."""

RULES_SCORE_TAG = "rules_score"

def rules_score_tags(tags):
    """Returns `tags` plus `rules_score`, e.g. for `--test_tag_filters=-rules_score`."""
    tags = list(tags or [])
    return tags if RULES_SCORE_TAG in tags else tags + [RULES_SCORE_TAG]
