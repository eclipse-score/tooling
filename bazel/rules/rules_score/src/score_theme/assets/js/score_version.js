// *******************************************************************************
// Copyright (c) 2026 Contributors to the Eclipse Foundation
//
// See the NOTICE file(s) distributed with this work for additional
// information regarding copyright ownership.
//
// This program and the accompanying materials are made available under the
// terms of the Apache License Version 2.0 which is available at
// https://www.apache.org/licenses/LICENSE-2.0
//
// SPDX-License-Identifier: Apache-2.0
// *******************************************************************************

(() => {
  // Sites are published as /<version>/ or /<repository>/<version>/, where the
  // version is latest, stable, v<number>... or preview/<branch>.
  const parts = window.location.pathname.split("/").filter(Boolean);
  const isVersion = (part) => part === "latest" || part === "stable" || /^v\d/.test(part);
  const index = parts.findIndex((part, i) => i < 2 && (isVersion(part) || (part === "preview" && parts[i + 1])));
  let version = parts[index];
  if (version === "preview") version += "/" + parts[index + 1];

  if (index < 0) {
    delete DOCUMENTATION_OPTIONS.theme_switcher_json_url;
    document.querySelectorAll(".version-switcher__container").forEach((element) => element.remove());
    return;
  }

  const base = parts.slice(0, index).map((part) => `/${part}`).join("");
  DOCUMENTATION_OPTIONS.theme_switcher_json_url = `${window.location.origin}${base}/switcher.json`;
  DOCUMENTATION_OPTIONS.theme_switcher_version_match = version;
  document.querySelectorAll(".version-switcher__button").forEach((button) => {
    button.textContent = version;
  });
})();
