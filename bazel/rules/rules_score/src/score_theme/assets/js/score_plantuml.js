/* *******************************************************************************
 * Copyright (c) 2026 Contributors to the Eclipse Foundation
 *
 * See the NOTICE file(s) distributed with this work for additional
 * information regarding copyright ownership.
 *
 * This program and the accompanying materials are made available under the
 * terms of the Apache License Version 2.0 which is available at
 * https://www.apache.org/licenses/LICENSE-2.0
 *
 * SPDX-License-Identifier: Apache-2.0
 * ******************************************************************************* */
// Zoom toolbar for PlantUML diagrams embedded as <object> (plantuml_output_format
// "svg_obj"). The <object> is scaled from outside, so the links of the SVG keep
// working and its document is never accessed, which file:// would forbid.
(() => {
  "use strict";

  const STEP = 1.25;
  const MIN_SCALE = 0.1;
  const MAX_SCALE = 8;

  const element = (tag, className) => {
    const node = document.createElement(tag);
    node.className = className;
    return node;
  };

  const control = (tag, label, icon, text) => {
    const node = element(tag, "score-uml__control");
    node.title = label;
    node.setAttribute("aria-label", label);
    if (icon) {
      const glyph = element("i", `fa-solid ${icon}`);
      glyph.setAttribute("aria-hidden", "true");
      node.append(glyph);
    } else {
      node.textContent = text;
    }
    return node;
  };

  const button = (label, onClick, icon, text) => {
    const node = control("button", label, icon, text);
    node.type = "button";
    node.addEventListener("click", onClick);
    return node;
  };

  const newTabLink = (object) => {
    const node = control("a", "Open in new tab", "fa-up-right-from-square");
    node.href = object.getAttribute("data");
    node.target = "_blank";
    node.rel = "noopener";
    return node;
  };

  // The size PlantUML wrote into the SVG, copied onto the <object> by sphinxcontrib-plantuml.
  const naturalSize = (object) => {
    const pixels = (value) => (value.endsWith("px") ? parseFloat(value) : 0);
    const width = pixels(object.style.width);
    const height = pixels(object.style.height);
    return width > 0 && height > 0 ? { width, height } : null;
  };

  const enhance = (object) => {
    const paragraph = object.parentElement;
    const size = naturalSize(object);
    const wrapper = element("div", "score-uml");
    const toolbar = element("div", "score-uml__toolbar");
    toolbar.setAttribute("role", "toolbar");
    toolbar.setAttribute("aria-label", "Diagram view");
    paragraph.before(wrapper);

    if (!size) {
      toolbar.append(newTabLink(object));
      wrapper.append(toolbar, paragraph);
      return;
    }

    const viewport = element("div", "score-uml__viewport");
    const canvas = element("div", "score-uml__canvas");
    const level = element("output", "score-uml__level");
    let scale = 1;
    let fitted = true;
    let fittedWidth = 0;

    const render = () => {
      canvas.style.width = `${size.width * scale}px`;
      canvas.style.height = `${size.height * scale}px`;
      object.style.transform = `scale(${scale})`;
      level.textContent = `${Math.round(scale * 100)}%`;
    };

    // Shrinks to the available width, never enlarges.
    const fit = () => {
      fitted = true;
      fittedWidth = viewport.clientWidth;
      // A hidden viewport, e.g. in a closed dropdown, has no width yet.
      if (fittedWidth > 0) {
        scale = Math.min(1, fittedWidth / size.width);
      }
      render();
    };

    const zoomTo = (value) => {
      fitted = false;
      scale = Math.min(MAX_SCALE, Math.max(MIN_SCALE, value));
      render();
    };
    // Fit may be below MIN_SCALE, zooming out must not enlarge such a diagram.
    const zoomIn = () => zoomTo(scale * STEP);
    const zoomOut = () => scale > MIN_SCALE && zoomTo(scale / STEP);

    toolbar.append(
      button("Zoom out", zoomOut, "fa-minus"),
      level,
      button("Zoom in", zoomIn, "fa-plus"),
      button("Fit to width", fit, "fa-arrows-left-right-to-line"),
      button("Original size", () => zoomTo(1), null, "1:1"),
    );
    if (document.fullscreenEnabled) {
      const toggle = () =>
        document.fullscreenElement === wrapper ? document.exitFullscreen() : wrapper.requestFullscreen();
      toolbar.append(button("Toggle fullscreen", toggle, "fa-expand"));
      wrapper.addEventListener("fullscreenchange", fit);
    }
    toolbar.append(newTabLink(object));

    wrapper.tabIndex = 0;
    wrapper.addEventListener("keydown", (event) => {
      const action = { "+": zoomIn, "=": zoomIn, "-": zoomOut, 0: fit }[event.key];
      if (action && !event.ctrlKey && !event.metaKey && !event.altKey) {
        event.preventDefault();
        action();
      }
    });

    canvas.append(object);
    paragraph.append(canvas);
    viewport.append(paragraph);
    wrapper.append(toolbar, viewport);

    fit();
    new ResizeObserver(() => {
      if (fitted && viewport.clientWidth !== fittedWidth) {
        fit();
      }
    }).observe(viewport);
  };

  const init = () => document.querySelectorAll('p.plantuml > object[type="image/svg+xml"]').forEach(enhance);

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", init);
  } else {
    init();
  }
})();
