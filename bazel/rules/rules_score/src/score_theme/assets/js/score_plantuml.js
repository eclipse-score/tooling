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
// Zoom and pan for PlantUML diagrams embedded as <object> (plantuml_output_format
// "svg_obj"). The <object> is scaled from outside, so the links of the SVG keep
// working. The toolbar never accesses the SVG document, which file:// forbids;
// the mouse gestures need it and are only added where it is accessible.
(() => {
  "use strict";

  const STEP = 1.25;
  const MIN_SCALE = 0.1;
  const MAX_SCALE = 8;
  // A mouse wheel notch of 100 pixels reaches STEP, pinching stays below it.
  const WHEEL_SPEED = 0.005;
  const LINE_HEIGHT = 40;
  const DRAG_THRESHOLD = 4;
  const GESTURE_HINT = "Ctrl+wheel to zoom, drag to pan";
  const SVG_CURSORS = `
    svg.score-pannable { cursor: grab; }
    svg.score-pannable text { cursor: text; }
    svg a, svg a text { cursor: pointer; }
    svg.score-panning, svg.score-panning * { cursor: grabbing !important; }`;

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

  // Scrolls the diagram frame first and hands what is left to the page.
  const scrollView = (viewport, dx, dy) => {
    const { scrollLeft, scrollTop } = viewport;
    // "instant", as the theme scrolls smoothly by default.
    viewport.scrollBy({ left: dx, top: dy, behavior: "instant" });
    if (!document.fullscreenElement) {
      const left = dx - (viewport.scrollLeft - scrollLeft);
      const top = dy - (viewport.scrollTop - scrollTop);
      window.scrollBy({ left, top, behavior: "instant" });
    }
  };

  const wheelFactor = (event) => {
    const pixels = event.deltaY * (event.deltaMode === WheelEvent.DOM_DELTA_LINE ? LINE_HEIGHT : 1);
    return Math.min(STEP, Math.max(1 / STEP, Math.exp(-pixels * WHEEL_SPEED)));
  };

  // Mouse gestures inside the SVG document. Its coordinates are those of the
  // unscaled diagram, which is what "view" takes as a point.
  const addGestures = (object, view) => {
    const attached = new WeakSet();
    let root = null;
    let framed = false;

    const refresh = () => root?.classList.toggle("score-pannable", view.canPan());

    const onWheel = (event, point) => {
      if (event.ctrlKey || event.metaKey) {
        event.preventDefault();
        view.zoomBy(wheelFactor(event), point);
      }
    };
    const inDiagram = (event) => ({ x: event.clientX, y: event.clientY });

    const listen = (svg) => {
      let grab = null;
      let dragging = false;
      let dragged = false;
      const onText = (event) => Boolean(event.target.closest?.("text"));
      const release = () => {
        grab = null;
        dragging = false;
        svg.classList.remove("score-panning");
      };

      svg.addEventListener("wheel", (event) => onWheel(event, inDiagram(event)), { passive: false });
      svg.addEventListener("keydown", view.onKey);
      svg.addEventListener("pointerdown", (event) => {
        dragged = false;
        const modified = event.ctrlKey || event.metaKey || event.shiftKey || event.altKey;
        // Touch stays with the browser, text stays selectable.
        if (event.button === 0 && event.pointerType !== "touch" && !modified && !onText(event) && view.canPan()) {
          grab = inDiagram(event);
        }
      });
      svg.addEventListener("mousedown", (event) => {
        // Keeps drags and double clicks from selecting text.
        if (grab || (event.detail > 1 && !onText(event))) {
          event.preventDefault();
          view.focus();
        }
      });
      svg.addEventListener("pointermove", (event) => {
        if (!grab) {
          return;
        }
        if (!(event.buttons & 1)) {
          release();
          return;
        }
        const dx = (grab.x - event.clientX) * view.scale();
        const dy = (grab.y - event.clientY) * view.scale();
        if (!dragging) {
          if (Math.hypot(dx, dy) < DRAG_THRESHOLD) {
            return;
          }
          dragging = dragged = true;
          svg.setPointerCapture(event.pointerId);
          svg.classList.add("score-panning");
        }
        view.pan(dx, dy);
      });
      svg.addEventListener("pointerup", release);
      svg.addEventListener("pointercancel", release);
      svg.addEventListener("dragstart", (event) => grab && event.preventDefault());
      // A drag must not follow the link it started on; keyboard clicks have no detail.
      svg.addEventListener(
        "click",
        (event) => {
          if (dragged && event.detail > 0) {
            event.preventDefault();
            event.stopPropagation();
          }
        },
        true,
      );
      svg.addEventListener("dblclick", (event) => {
        if (!event.target.closest?.("text, a")) {
          view.toggle(inDiagram(event));
        }
      });
    };

    const attach = () => {
      const svg = object.contentDocument?.documentElement;
      if (svg?.localName !== "svg" || attached.has(svg)) {
        return;
      }
      attached.add(svg);
      root = svg;
      const style = svg.ownerDocument.createElementNS("http://www.w3.org/2000/svg", "style");
      style.textContent = SVG_CURSORS;
      svg.append(style);
      listen(svg);
      // Only now, so that Ctrl+wheel behaves alike on the diagram and around it.
      if (!framed) {
        framed = true;
        const around = (event) => {
          const box = object.getBoundingClientRect();
          onWheel(event, { x: (event.clientX - box.left) / view.scale(), y: (event.clientY - box.top) / view.scale() });
        };
        view.viewport.addEventListener("wheel", around, { passive: false });
        view.hint(GESTURE_HINT);
      }
      refresh();
    };

    object.addEventListener("load", attach);
    attach();
    return refresh;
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
    let refreshGestures = () => {};

    const render = () => {
      canvas.style.width = `${size.width * scale}px`;
      canvas.style.height = `${size.height * scale}px`;
      object.style.transform = `scale(${scale})`;
      level.textContent = `${Math.round(scale * 100)}%`;
      wrapper.classList.toggle("score-uml--zoomed", !fitted);
      refreshGestures();
    };

    // Shrinks to the available width, never enlarges.
    const fit = () => {
      fitted = true;
      // Before measuring, as the height limit of a zoomed frame can add a scrollbar.
      wrapper.classList.remove("score-uml--zoomed");
      fittedWidth = viewport.clientWidth;
      // A hidden viewport, e.g. in a closed dropdown, has no width yet.
      if (fittedWidth > 0) {
        scale = Math.min(1, fittedWidth / size.width);
      }
      render();
    };

    // Where a point of the unscaled diagram is on the screen.
    const onScreen = ({ x, y }) => {
      const box = object.getBoundingClientRect();
      return { x: box.left + x * scale, y: box.top + y * scale };
    };

    // The anchor, if given, is a point of the diagram that stays where it is.
    const zoomTo = (value, anchor) => {
      const before = anchor && onScreen(anchor);
      fitted = false;
      // Fit may be below MIN_SCALE, zooming out must not enlarge such a diagram.
      scale = Math.min(MAX_SCALE, Math.max(Math.min(MIN_SCALE, scale), value));
      render();
      if (anchor) {
        const after = onScreen(anchor);
        scrollView(viewport, after.x - before.x, after.y - before.y);
      }
    };
    const zoomIn = () => zoomTo(scale * STEP);
    const zoomOut = () => zoomTo(scale / STEP);
    // Between fit and original size, or twice that for diagrams that fit as they are.
    const toggleFit = (anchor) => (fitted ? zoomTo(scale < 1 ? 1 : 2, anchor) : fit());

    const onKey = (event) => {
      const action = { "+": zoomIn, "=": zoomIn, "-": zoomOut, 0: fit }[event.key];
      if (action && !event.ctrlKey && !event.metaKey && !event.altKey) {
        event.preventDefault();
        action();
      }
    };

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
    wrapper.addEventListener("keydown", onKey);

    canvas.append(object);
    paragraph.append(canvas);
    viewport.append(paragraph);
    wrapper.append(toolbar, viewport);

    fit();
    refreshGestures = addGestures(object, {
      viewport,
      onKey,
      scale: () => scale,
      zoomBy: (factor, anchor) => zoomTo(scale * factor, anchor),
      toggle: toggleFit,
      pan: (dx, dy) => scrollView(viewport, dx, dy),
      canPan: () => viewport.scrollWidth > viewport.clientWidth || viewport.scrollHeight > viewport.clientHeight,
      focus: () => wrapper.focus({ preventScroll: true }),
      hint: (text) => (level.title = text),
    });
    refreshGestures();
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
