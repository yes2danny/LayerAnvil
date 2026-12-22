import { Viewer } from "./viewer.js";
import { autosave } from "./recovery.js";
import {
  adjacent,
  complete,
  action,
  extend,
  finish,
  motion,
  step,
  hint,
  editGrid,
  map,
  moveCount,
} from "./route.js";
const $ = (id) => document.getElementById(id);
const all = (q) => Array.from(document.querySelectorAll(q));
const icons = {
  folder: "M3 5h7l2 3h9v12H3z M3 11h18",
  download: "M12 3v12 M7 10l5 5 5-5 M4 16v5h16v-5",
  save: "M4 4h13l4 4v13H4z M8 4v6h8V4 M8 21v-7h9v7",
  parts: "m12 2 10 5-10 5L2 7z M2 12l10 5 10-5 M2 17l10 5 10-5",
  box: "m12 2 9 5v10l-9 5-9-5V7z M3 7l9 5 9-5 M12 12v10",
  game: "M6 6h12q3 0 4 12-1 4-6-2H8q-5 6-6 2Q3 6 6 6z M6 11h4 M8 9v4 M16 10v.1 M18 12v.1",
  path: "M7 18h10a3 3 0 0 0 0-6H7a3 3 0 0 1 0-6h12 M15 2l4 4-4 4 M3 18a2 2 0 1 0 4 0 2 2 0 1 0-4 0",
  fit: "M4 9V4h5 M15 4h5v5 M20 15v5h-5 M9 20H4v-5",
  layers: "M2 12q10-16 20 0-10 16-20 0 M9 12a3 3 0 1 0 6 0 3 3 0 1 0-6 0",
  pencil: "m16 4 4 4L8 20l-5 1 1-5z M13 7l4 4",
  shuffle:
    "M3 6h3c6 0 6 12 12 12h3 M17 14l4 4-4 4 M3 18h3q2 0 4-3 M14 9q2-3 4-3h3 M17 2l4 4-4 4",
  spark: "M9 2q1 9 8 10-7 1-8 10-1-9-7-10Q8 11 9 2 M19 2v6 M16 5h6",
};
for (const el of all("[data-icon]"))
  el.innerHTML = `<svg viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linejoin="round" stroke-linecap="round"><path d="${icons[el.dataset.icon]}"/></svg>`;

const viewer = new Viewer(document.querySelector("canvas"), all(".shadow"));
const rows = () => ({ mini: 4, classic: 5, expert: 7 })[$("level").value];
const pressed = (id, value) =>
  $(id).setAttribute("aria-pressed", String(value));
const dirs = { up: [0, 1], down: [0, -1], left: [-1, 0], right: [1, 0] };
let model,
  busy = false,
  mode = "parts",
  ghost = false,
  route = null,
  sketch;
let trail, guide, auto, frame, alertTimer;
const home = [0, 0];
const delay = matchMedia("(prefers-reduced-motion: reduce)").matches ? 0 : 210;
function alertUser(text) {
  if ($("downloads").open) $("downloads").close();
  $("alert").textContent = text;
  $("alert").hidden = false;
  clearTimeout(alertTimer);
  alertTimer = setTimeout(() => ($("alert").hidden = true), 5000);
}

function input() {
  return {
    seed: Number($("seed").value),
    level: $("level").value,
    gap: Number($("gap").value),
    diameter: Number($("diameter").value),
    finish: $("finish").value,
    initials: $("initials").value.toUpperCase(),
    route,
  };
}
function syncForm() {
  $("gapLabel").value =
    Number($("gap").value)
      .toFixed(3)
      .replace(/(\.\d\d)0$/, "$1") + " mm";
  $("level").disabled = !!route;
  $("custom").hidden = !route;
  $("routeInfo").textContent = route ? `Drawn · ${moveCount(route)} moves` : "";
  const p = input();
  const dirty =
    !model ||
    Object.keys(p).some(
      (k) => JSON.stringify(p[k]) !== JSON.stringify(model.project[k]),
    );
  $("notice").textContent = busy
    ? "Checking solid geometry…"
    : dirty
      ? "Generate to apply your changes."
      : matchMedia("(pointer: coarse)").matches
        ? "Drag to rotate. Pinch to zoom."
        : "Drag to rotate. Scroll to zoom.";
  all("[data-built]").forEach((el) => (el.disabled = dirty || busy));
  all("[data-mode]").forEach(
    (el) =>
      (el.disabled =
        busy ||
        !model ||
        (dirty && ["guide", "play"].includes(el.dataset.mode))),
  );
}
$("design").oninput = syncForm;
$("unpin").onclick = () => {
  route = null;
  syncForm();
};
$("shuffle").onclick = () => {
  $("seed").value = Math.floor(Math.random() * 1e9);
  syncForm();
  $("design").requestSubmit();
};
$("design").onsubmit = (e) => {
  e.preventDefault();
  generate(input());
};
$("open").onclick = () => $("file").click();
$("file").onchange = async () => {
  const file = $("file").files[0];
  $("file").value = "";
  if (!file) return;
  try {
    if (file.size > 8192) throw Error();
    await generate(JSON.parse(await file.text()));
  } catch {
    alertUser("Choose design.orbit.json from a print kit or saved project.");
  }
};

async function post(path, data) {
  const response = await fetch(path, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(data),
  });
  if (!response.ok)
    throw Error(
      response.status === 400
        ? (await response.text()).slice(0, 160)
        : "Could not build this model. Check the terminal.",
    );
  return response;
}
async function generate(project) {
  if (busy) return;
  busy = true;
  stop();
  cancelAnimationFrame(frame);
  $("alert").hidden = true;
  $("status").hidden = false;
  $("status").textContent = "Building solids and checking pin travel…";
  $("open").disabled = true;
  all("fieldset").forEach((f) => (f.disabled = true));
  $("build").disabled = true;
  syncForm();
  try {
    const response = await post("/build", project);
      const rebuilding = !!model;
    model = await response.json();
      if (rebuilding) autosave(model.project);
    const p = model.project,
      r = model.report;
    route = p.route;
    $("gap").step =
      Math.abs(p.gap * 20 - Math.round(p.gap * 20)) < 1e-8 ? "0.05" : "any";
    for (const key of [
      "level",
      "seed",
      "diameter",
      "finish",
      "initials",
      "gap",
    ])
      $(key).value = p[key];
    $("code").textContent = "#" + r.code;
    $("size").textContent = `Ø${r.diameter_mm} × ${r.height_mm} mm`;
    $("cavity").textContent =
      `Ø${r.cavity_diameter_mm} × ${r.cavity_depth_mm} mm`;
    $("moves").textContent = r.moves + " moves";
    $("ends").textContent = r.dead_ends;
    const checks = r.plates["02-orbit"];
    $("checks").textContent =
      `4 closed meshes  ·  ${checks.clear_sweeps} clear paths  ·  ${checks.blocked_probes} stops checked`;
    $("manifest").textContent =
      `#${r.code}  ·  Ø${r.diameter_mm} mm  ·  ${p.gap.toFixed(2)} mm clearance  ·  Seed ${p.seed}`;
    $("proof").textContent =
      "CAD checks passed. Test the physical fit with plate 01.";
    trail = [home];
    guide = [...model.path, [0, model.rows - 1, true]];
    $("step").max = guide.length - 1;
    resetGuide(false);
    $("reveal").checked = false;
    ghost = false;
    viewer.reset();
    $("status").hidden = true;
    changeMode("parts");
    if (!viewer.load(model)) {
      $("status").textContent =
        "WebGL unavailable. You can still edit and export.";
      $("status").hidden = false;
    }
  } catch (e) {
    $("status").hidden = !!model;
    $("status").textContent = "Adjust the design and generate again.";
    alertUser(e.message);
  } finally {
    busy = false;
    $("open").disabled = false;
    all("fieldset").forEach((f) => (f.disabled = false));
    $("build").disabled = false;
    syncForm();
  }
}

function save(blob, extension) {
  const a = document.createElement("a"),
    r = model.report;
  a.href = URL.createObjectURL(blob);
  a.download = `Orbit-${r.level}-${r.seed}-${r.code}${extension}`;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 30000);
}
$("save").onclick = () =>
  save(
    new Blob([JSON.stringify(model.project, null, 2)], {
      type: "application/json",
    }),
    ".orbit.json",
  );
$("export").onclick = () => $("downloads").showModal();
all("[data-close]").forEach(
  (b) => (b.onclick = () => b.closest("dialog").close()),
);
all("[data-export]").forEach(
  (b) =>
    (b.onclick = async () => {
      b.disabled = true;
      const key = b.dataset.export,
        source = model;
      try {
        const res = await post("/" + key, source.project);
        const blob = await res.blob();
        if (source === model)
          save(
            blob,
            {
              card: "-SPOILER.html",
              kit: ".zip",
              fit: "-01-fit.3mf",
              box: "-02-box.3mf",
            }[key],
          );
      } catch (e) {
        alertUser(e.message);
      } finally {
        b.disabled = false;
      }
    }),
);

// Each pose is [tick, level, optional lid removed].
function pose() {
  if (mode === "guide") return guide[Number($("step").value)];
  return mode === "play" ? trail.at(-1) : home;
}
function height(p) {
  return p[1] * 9 + (p[2] ? 19 : 0);
}
function position(p) {
  return p[2]
    ? "Lid removed"
    : `Tick ${p[0]}  ·  Gap ${(height(p) + 0.6).toFixed(1)} mm`;
}
function show(from) {
  cancelAnimationFrame(frame);
  const end = pose(),
    start = performance.now();
  const animate = from && delay && (from[2] || end[2] || adjacent(from, end));
  function render(time) {
    let t = animate ? Math.min(1, Math.max(0, (time - start) / delay)) : 1;
    t = t * t * (3 - 2 * t);
    const mix = (f) => (from ? f(from) * (1 - t) + f(end) * t : f(end));
    viewer.draw({
      tick: mix((p) => p[0]),
      lift: mix(height),
      split: mode === "parts",
      ghost,
    });
    if (t < 1) frame = requestAnimationFrame(render);
  }
  render(start);
}
function changeMode(next) {
  stop();
  if (next === "play" && mode !== "play") ghost = false;
  mode = next;
  const design = ["parts", "closed"].includes(mode);
  $("design").hidden = !design;
  $("play").hidden = mode !== "play";
  $("guide").hidden = mode !== "guide";
  document.body.classList.toggle("testing", !design);
  all("[data-mode]").forEach((b) =>
    b.setAttribute("aria-pressed", String(mode === b.dataset.mode)),
  );
  $("ghost").hidden = mode === "parts";
  pressed("ghost", ghost);
  if (mode === "guide") updateGuide();
  if (mode === "play") updatePlay();
  show();
}
all("[data-mode]").forEach(
  (b) => (b.onclick = () => changeMode(b.dataset.mode)),
);
$("ghost").onclick = () => {
  ghost = !ghost;
  pressed("ghost", ghost);
  if (ghost) viewer.reset();
  show();
};
$("reset").onclick = () => viewer.reset();
$("top").onclick = () => viewer.reset(true);
$("in").onclick = () => viewer.magnify(1.22);
$("out").onclick = () => viewer.magnify(0.82);

function steps() {
  return trail.length === 2 ? "1 step" : trail.length - 1 + " steps";
}
function updatePlay(message = "", blocked = false) {
  const p = trail.at(-1);
  $("position").textContent = position(p);
  $("feedback").classList.toggle("blocked", blocked);
  $("feedback").textContent = p[2]
    ? `Solved in ${steps()} · Best ${model.path.length}`
    : message || `${steps()} · Find the exit`;
  $("undo").disabled = trail.length === 1;
  $("hint").disabled = !!p[2];
  all("[data-dir]").forEach((b) => (b.disabled = !!p[2]));
  const revealed = $("reveal").checked;
  $("playMap").toggleAttribute("hidden", !revealed);
  if (revealed) map($("playMap"), model.rows, trail, model.edges, p);
}
function attempt(dir) {
  const p = pose();
  if (p[2] || busy) return;
  const off = p[0] === 0 && p[1] === model.rows - 1 && dir[1] === 1;
  const next = off ? [...p, true] : step(model.edges, p, dir);
  if (!next) {
    updatePlay("Blocked · Try another direction", true);
    return;
  }
  trail.push(next);
  updatePlay(`${action(dir)} · ${steps()}`);
  show(p);
}
all("[data-dir]").forEach(
  (b) => (b.onclick = () => attempt(dirs[b.dataset.dir])),
);
$("reveal").onchange = () => updatePlay();
$("hint").onclick = () =>
  updatePlay(
    complete(trail, model.rows)
      ? "Lift clear to open."
      : "Try " + action(hint(model, pose())),
  );
$("restart").onclick = () => {
  trail = [home];
  updatePlay();
  show();
};
$("undo").onclick = () => {
  const p = trail.pop();
  updatePlay();
  show(p);
};

function stop() {
  clearInterval(auto);
  auto = null;
  $("auto").textContent = "Play";
}
function resetGuide(reverse) {
  stop();
  guide = [...model.path, [0, model.rows - 1, true]];
  if (reverse) guide.reverse();
  pressed("opening", !reverse);
  pressed("closing", reverse);
  $("step").value = 0;
  if (mode === "guide") {
    updateGuide();
    show();
  }
}
function updateGuide() {
  const i = Number($("step").value),
    p = guide[i],
    last = i === guide.length - 1;
  $("instruction").textContent = last
    ? p[2]
      ? "Open · Lid removed"
      : "Locked · Marks aligned"
    : "Next · " + motion(p, guide[i + 1]);
  $("readout").textContent = `${i} / ${guide.length - 1}  ·  ${position(p)}`;
  map($("guideMap"), model.rows, model.path, model.edges, p);
  $("prev").disabled = !i;
  $("next").disabled = last;
  if (last) stop();
}
function advance(n) {
  const old = pose();
  $("step").value = Number($("step").value) + n;
  updateGuide();
  show(old);
}
$("opening").onclick = () => resetGuide(false);
$("closing").onclick = () => resetGuide(true);
$("prev").onclick = () => {
  stop();
  advance(-1);
};
$("next").onclick = () => {
  stop();
  advance(1);
};
$("step").oninput = () => {
  stop();
  updateGuide();
  show();
};
$("auto").onclick = () => {
  if (auto) return stop();
  if ($("next").disabled) {
    $("step").value = 0;
    updateGuide();
    show();
  }
  $("auto").textContent = "Pause";
  auto = setInterval(() => advance(1), 650);
};

function refreshSketch() {
  map($("grid"), rows(), sketch, [], sketch.at(-1), true);
  const ready = complete(sketch, rows());
  const completion = finish(sketch, rows());
  $("finishPath").disabled = ready || !completion;
  $("apply").disabled = !ready;
  $("back").disabled = sketch.length < 2;
  $("trace").disabled = !model || rows() !== model.rows;
  const count = `${sketch.length - 1} steps · ${moveCount(sketch)} moves`;
  $("drawHelp").textContent = ready
    ? count + " · Branches will fill the empty cells."
    : completion
      ? count + " · Leave S to the right. Approach E from its right."
      : "No way to reach E. Undo a step or backtrack to open a route.";
}
$("edit").onclick = () => {
  if (!$("design").reportValidity()) return;
  sketch = route ? route.slice() : [home];
  refreshSketch();
  $("editor").showModal();
};
$("finishPath").onclick = () => {
  sketch = finish(sketch, rows());
  refreshSketch();
};
$("clear").onclick = () => {
  sketch = [home];
  refreshSketch();
};
$("trace").onclick = () => {
  sketch = model.path.slice();
  refreshSketch();
};
$("back").onclick = () => {
  sketch.pop();
  refreshSketch();
};
$("apply").onclick = () => {
  route = sketch.slice();
  $("editor").close();
  syncForm();
  $("design").requestSubmit();
};
editGrid(
  $("grid"),
  (point) => {
    if (extend(sketch, point, rows())) refreshSketch();
  },
  rows,
);
document.addEventListener("keydown", (e) => {
  if (busy || $("downloads").open || e.altKey || e.ctrlKey || e.metaKey) return;
  const dir = dirs[e.key.replace("Arrow", "").toLowerCase()];
  if (
    !dir ||
    ($("editor").open === false &&
      document.activeElement.tagName === "INPUT" &&
      mode !== "play")
  )
    return;
  if ($("editor").open) {
    e.preventDefault();
    if (
      extend(
        sketch,
        sketch.at(-1).map((v, i) => v + dir[i]),
        rows(),
      )
    )
      refreshSketch();
  } else if (mode === "play") {
    e.preventDefault();
    attempt(dir);
  }
});

const pending = sessionStorage.getItem("orbit");
sessionStorage.removeItem("orbit");
generate(pending ? JSON.parse(pending) : input());
