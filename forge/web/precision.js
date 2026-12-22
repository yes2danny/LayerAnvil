// The editor uses the same Y-up faces as the model. Screen coordinates are Y-down.
// Keep selection independent of material so two touching colors can be separated again.
const $ = (id) => document.getElementById(id);
const dialog = $("colorStudio");
const svg = $("pcArt");
const group = $("pcDrawing");

function draw(rings, color) {
  const path = document.createElementNS(svg.namespaceURI, "path");
  path.setAttribute(
    "d",
    rings
      .map((ring) => "M" + ring.map(([x, y]) => x + "," + -y).join(" ") + "Z")
      .join(""),
  );
  path.setAttribute("fill", color);
  group.append(path);
  return path;
}

function setupView(select, signal) {
  const bounds = group.getBBox();
  const cx = bounds.x + bounds.width / 2,
    cy = bounds.y + bounds.height / 2;
  const span = Math.max(bounds.width, bounds.height);
  let x = cx,
    y = cy,
    zoom = 1,
    selection,
    drag;
  const limit = (n, min, max) => Math.max(min, Math.min(max, n));
  function frame() {
    const ratio = svg.clientWidth / Math.max(1, svg.clientHeight);
    if (!ratio) return;
    const height =
      (Math.max(bounds.height, bounds.width / ratio) * 1.14) / zoom;
    const width = height * ratio;
    x = limit(x, bounds.x, bounds.x + bounds.width);
    y = limit(y, bounds.y, bounds.y + bounds.height);
    svg.setAttribute(
      "viewBox",
      [x - width / 2, y - height / 2, width, height].join(" "),
    );
    $("pcMinus").disabled = zoom <= 1;
    $("pcPlus").disabled = zoom >= 64;
    if (!selection) return;
    const b = selection.getBBox(),
      target = $("pcTarget");
    const unit = height / svg.clientHeight;
    target.setAttribute("cx", b.x + b.width / 2);
    target.setAttribute("cy", b.y + b.height / 2);
    target.setAttribute("r", Math.max(b.width, b.height) * 0.72 + 10 * unit);
    target.setAttribute(
      "visibility",
      Math.max(b.width, b.height) < 36 * unit ? "visible" : "hidden",
    );
  }
  const center = () => {
    const b = selection.getBBox();
    x = b.x + b.width / 2;
    y = b.y + b.height / 2;
  };
  function magnify(factor, point) {
    const next = limit(zoom * factor, 1, 64);
    if (point) {
      x += (point.x - x) * (1 - zoom / next);
      y += (point.y - y) * (1 - zoom / next);
    }
    zoom = next;
    if (zoom === 1) {
      x = cx;
      y = cy;
    }
    frame();
  }
  $("pcPlus").onclick = () => {
    center();
    magnify(1.6);
  };
  $("pcMinus").onclick = () => magnify(1 / 1.6);
  $("pcFit").onclick = () => magnify(1 / zoom);
  $("pcFocus").onclick = () => {
    const b = selection.getBBox();
    center();
    magnify(((span / Math.max(b.width, b.height, 0.001)) * 0.32) / zoom);
  };
  const observer = new ResizeObserver(frame);
  observer.observe(svg);
  signal.addEventListener("abort", () => observer.disconnect());
  svg.onwheel = (event) => {
    event.preventDefault();
    const point = new DOMPoint(event.clientX, event.clientY).matrixTransform(
      svg.getScreenCTM().inverse(),
    );
    magnify(event.deltaY < 0 ? 1.25 : 0.8, point);
  };
  svg.onpointerdown = (event) => {
    if (event.button !== 0 || !event.isPrimary) return;
    drag = {
      x,
      y,
      left: event.clientX,
      top: event.clientY,
      unit: 1 / svg.getScreenCTM().a,
    };
    svg.setPointerCapture(event.pointerId);
  };
  svg.onpointermove = (event) => {
    if (!drag || !event.isPrimary) return;
    const dx = event.clientX - drag.left,
      dy = event.clientY - drag.top;
    if (!drag.moved && Math.hypot(dx, dy) < 4) return;
    drag.moved = true;
    x = drag.x - dx * drag.unit;
    y = drag.y - dy * drag.unit;
    frame();
  };
  svg.onpointercancel = () => {
    drag = null;
  };
  svg.onpointerup = (event) => {
    if (!drag || !event.isPrimary) return;
    const tap = !drag.moved;
    drag = null;
    if (!tap) return;
    // Prefer a direct hit. Around a narrow outline, try nearby pixels in distance order.
    for (const radius of [0, 2, 4, 6]) {
      for (let i = 0; i < (radius ? 12 : 1); i++) {
        const angle = (i * Math.PI) / 6;
        const hit = document.elementFromPoint(
          event.clientX + radius * Math.cos(angle),
          event.clientY + radius * Math.sin(angle),
        );
        if (hit?.parentNode === group && hit.dataset.id)
          return select(hit.dataset.id);
      }
    }
    select(null);
  };
  return (path, follow) => {
    selection = path;
    for (const node of $("pcMark").querySelectorAll("path"))
      node.setAttribute("d", path.getAttribute("d"));
    if (follow && zoom > 1) center();
    frame();
  };
}

export function editColors(face, title, commit, draft) {
  const session = new AbortController();
  const history = [],
    future = [];
  let selected,
    pending = false;
  group.replaceChildren();
  draw(face.base, face.backing);
  for (const fixed of face.fixed || []) draw(fixed.rings, fixed.color);
  const regions = face.regions.map(
    ({ id, color, original, area, rings, flagged, narrow }) => {
      const path = draw(rings, color);
      path.dataset.id = id;
      return {
        id,
        path,
        area,
        flagged,
        narrow,
        color: color.toLowerCase(),
        start: color.toLowerCase(),
        original: original.toLowerCase(),
      };
    },
  );
  const sorted = [...regions].sort((a, b) => a.area - b.area);
  const flagged = sorted.filter((r) => r.flagged);
  let pool = sorted;
  const edits = () =>
    Object.fromEntries(
      regions.filter((r) => r.color !== r.original).map((r) => [r.id, r.color]),
    );
  $("pcReview").disabled = !flagged.length;
  $("pcReview").onclick = () => {
    pool = pool === sorted ? flagged : sorted;
    choose(pool.includes(selected) ? selected : pool[0], true);
  };
  $("pcSubject").textContent = title;
  $("pcPicker").value = "#ffab2e";
  $("pcHex").value = "#FFAB2E";
  $("pcMessage").hidden = true;
  dialog.showModal();
  dialog.querySelector(".pc-inspector").scrollTop = 0;
  const focus = setupView((id) => {
    const region = regions.find((item) => item.id === id);
    if (region) choose(region);
    else
      message(
        "Pick an enclosed detail. Use the main swatches to change the rim or label.",
      );
  }, session.signal);
  function message(text = "") {
    $("pcMessage").textContent = text;
    $("pcMessage").hidden = !text;
  }
  function palette(replacement) {
    const colors = regions.map((r) =>
      r === selected && replacement ? replacement : r.color,
    );
    const active = new Set(
      [face.backing, ...(face.fixed || []).map((f) => f.color), ...colors].map(
        (c) => c.toLowerCase(),
      ),
    );
    return [
      ...new Set(
        [face.backing, ...face.order, ...active].map((c) => c.toLowerCase()),
      ),
    ].filter((c) => active.has(c));
  }
  function refresh() {
    message();
    const colors = palette();
    const changed = regions.filter((r) => r.start !== r.color).length;
    $("pcApply").disabled = !changed || colors.length > 5;
    $("pcChanged").textContent = changed
      ? changed + (changed === 1 ? " change" : " changes")
      : "No changes";
    $("pcUndo").disabled = !history.length;
    $("pcRedo").disabled = !future.length;
    $("pcReview").setAttribute("aria-pressed", pool === flagged);
    $("pcReview").textContent =
      pool === flagged
        ? "Show all " + sorted.length + " details"
        : flagged.length
          ? "Review " +
            flagged.length +
            " small or thin " +
            (flagged.length === 1 ? "detail" : "details")
          : "No small or thin details";
    $("pcRisk").textContent = selected.narrow
      ? "Too narrow to fit a 0.4 mm circle. Check the slice."
      : selected.flagged
        ? "Under 1 mm². Check whether this detail belongs."
        : "";
    $("pcDetail").textContent =
      (pool === flagged ? "Review " : "Detail ") +
      (pool.indexOf(selected) + 1) +
      " of " +
      pool.length;
    $("pcArea").textContent =
      (selected.area < 0.01 ? "<0.01" : selected.area.toFixed(2)) + " mm²";
    $("pcRestore").disabled = selected.color === selected.original;
    $("pcCount").textContent = colors.length + " / 5";
    const panel = $("pcPalette");
    const hadFocus = panel.contains(document.activeElement);
    panel.replaceChildren();
    colors.forEach((color, i) => {
      const button = document.createElement("button");
      button.dataset.color = color;
      button.setAttribute("aria-pressed", color === selected.color);
      button.title =
        color.toUpperCase() + (i === 0 ? " · Backing and rim" : "");
      button.setAttribute(
        "aria-label",
        "Filament " + (i + 1) + " " + button.title,
      );
      const chip = document.createElement("span");
      chip.style.backgroundColor = color;
      button.append(chip, "#" + (i + 1));
      button.onclick = () => setColor(color);
      panel.append(button);
      if (hadFocus && color === selected.color)
        button.focus({ preventScroll: true });
    });
    const canAdd = palette("new").length <= 5;
    $("pcUse").disabled = !canAdd;
    $("pcPicker").disabled = $("pcHex").disabled = !canAdd;
    $("pcLimit").textContent =
      colors.length > 5
        ? "Merge colors to reach five filaments before applying."
        : !canAdd
          ? "All five slots are in use. Choose a swatch above or merge colors first."
          : "Choose a swatch or enter a custom color. The backing counts as filament #1.";
  }
  function choose(region, follow = false) {
    if (!pool.includes(region)) pool = sorted;
    selected = region;
    focus(region.path, follow);
    refresh();
  }
  function step(delta) {
    choose(
      pool[(pool.indexOf(selected) + delta + pool.length) % pool.length],
      true,
    );
  }
  function replace(region, color) {
    region.color = color;
    region.path.setAttribute("fill", color);
    choose(region, region !== selected);
    draft.update($("pcApply").disabled ? null : edits());
  }
  function setColor(color) {
    if (pending || color === selected.color) return;
    if (palette(color).length > 5 && !palette().includes(color))
      return message(
        "This edit would need more than five filaments. Merge another color first.",
      );
    history.push({ region: selected, before: selected.color, after: color });
    future.length = 0;
    replace(selected, color);
  }
  function undo(redo = false) {
    const change = (redo ? future : history).pop();
    if (!change) return;
    (redo ? history : future).push(change);
    replace(change.region, redo ? change.after : change.before);
  }
  $("pcUndo").onclick = () => undo();
  $("pcRedo").onclick = () => undo(true);
  $("pcNext").onclick = () => step(1);
  $("pcPrev").onclick = () => step(-1);
  $("pcRestore").onclick = () => setColor(selected.original);
  $("pcPicker").oninput = () => {
    $("pcHex").value = $("pcPicker").value.toUpperCase();
  };
  const hex = () => "#" + $("pcHex").value.replace(/^#/, "").toLowerCase();
  $("pcHex").oninput = () => {
    if ($("pcHex").validity.valid) $("pcPicker").value = hex();
  };
  $("pcCustom").onsubmit = (e) => {
    e.preventDefault();
    if (!$("pcUse").disabled) setColor(hex());
  };
  dialog.onkeydown = (e) => {
    if (pending || e.target.tagName === "INPUT") return;
    if ((e.ctrlKey || e.metaKey) && ["z", "y"].includes(e.key.toLowerCase())) {
      e.preventDefault();
      undo(e.shiftKey || e.key.toLowerCase() === "y");
    } else if (["ArrowLeft", "ArrowRight"].includes(e.key)) {
      e.preventDefault();
      step(e.key === "ArrowRight" ? 1 : -1);
    }
  };
  dialog.oncancel = (e) => {
    if (pending) e.preventDefault();
  };
  dialog.onclose = () => {
    session.abort();
    draft.close();
  };
  $("pcCancel").onclick = () => dialog.close();
  $("pcApply").onclick = async () => {
    pending = dialog.inert = true;
    $("pcChanged").textContent = "Checking…";
    try {
      await commit(edits());
      dialog.close();
    } catch (e) {
      refresh();
      message(e.message);
      $("pcMessage").scrollIntoView({ block: "nearest" });
    } finally {
      pending = dialog.inert = false;
    }
  };
  choose(sorted[0]);
  $("pcFit").click();
  $("pcNext").focus({ preventScroll: true });
}
