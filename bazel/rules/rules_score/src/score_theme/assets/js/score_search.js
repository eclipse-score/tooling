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

// Loads the Pagefind component UI from <site root>/_pagefind/ and adds one search modal.
// data-merge-indexes: comma separated site-root relative paths of further Pagefind sites.
(() => {
  const script = document.currentScript;
  if (!script) return;
  const root = new URL("../../", script.src);
  const bundle = new URL("_pagefind/", root);
  const merges = (script.dataset.mergeIndexes || "")
    .split(",")
    .map((path) => path.trim())
    .filter(Boolean)
    .map((path) => new URL(`${path.replace(/\/+$/, "")}/_pagefind/`, root));

  // Missing sites would make the whole search fail.
  const isAvailable = (url) =>
    fetch(new URL("pagefind-entry.json", url), { method: "HEAD" })
      .then((response) => response.ok)
      .catch(() => false);
  const available = Promise.all(merges.map(isAvailable));

  const css = document.createElement("link");
  css.rel = "stylesheet";
  css.href = new URL("pagefind-component-ui.css", bundle).href;
  document.head.append(css);

  const start = async () => {
    document.body.append(document.createElement("pagefind-modal"));
    // The component ignores options once it has loaded Pagefind, so configure before the UI starts.
    const found = await available;
    const ui = document.createElement("script");
    ui.type = "module";
    ui.src = new URL("pagefind-component-ui.js", bundle).href;
    ui.addEventListener("load", () => {
      window.PagefindComponents?.configureInstance("default", {
        bundlePath: bundle.pathname,
        mergeIndex: merges.filter((_, index) => found[index]).map((url) => ({ bundlePath: url.pathname })),
      });
    });
    document.head.append(ui);
  };

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", start);
  } else {
    start();
  }
})();
