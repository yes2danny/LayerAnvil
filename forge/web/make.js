import { Viewer } from "./viewer.js";
import { autosave } from "./recovery.js";
const $ = (id) => document.getElementById(id);
const panel = $("settings");
const viewer = new Viewer(
  document.querySelector("canvas"),
  document.querySelectorAll(".shadow"),
);
const names = {
  keychain: "Keychain",
  creature: "Creature studio",
  relief: "Image relief",
  builder: "Shape editor",
};
const tips = {
  keychain:
    "Printed flat, lettering up. For raised text, try changing filament just above the base.",
  creature:
    "Print upright on the plinth. Check the sliced preview under the paws, cheeks and ears.",
  relief:
    "Darker pixels rise higher. Images stay local. Your project saves a sampled grayscale copy, up to 160 pixels on the long side.",
  builder:
    "Click part of the model to select it. Operations run from top to bottom. Sizes and positions use millimetres. A cut affects earlier solids. Overlap the solids to make one printable object.",
};
const palette = ["#228d93", "#fa9753", "#535884", "#9ec85c", "#d57566"];
function part(name, shape, size, pos, cut = false, color = palette[0]) {
  return { name, shape, size, pos, cut, color, rotation: [0, 0, 0] };
}
function organizer() {
  const items = [
    part("Foot", "cylinder", [75, 68, 5], [0, 0, 2.5], false, "#303f59"),
  ];
  for (const [i, [x, y, h]] of [
    [0, 13, 55],
    [-15, -12, 36],
    [15, -12, 25],
  ].entries()) {
    items.push(
      part(
        "Cup " + (i + 1),
        "cylinder",
        [30.8, 30.8, h],
        [x, y, h / 2 + 3],
        false,
        palette[i],
      ),
    );
    items.push(
      part(
        "Pocket " + (i + 1),
        "cylinder",
        [25, 25, h],
        [x, y, h / 2 + 6],
        true,
        palette[i],
      ),
    );
  }
  return items;
}
function base64(array) {
  let str = "";
  for (let i = 0; i < array.length; i += 32768)
    str += String.fromCharCode(...array.subarray(i, i + 32768));
  return btoa(str);
}
function pixels(img) {
  const canvas = document.createElement("canvas");
  const { width: w, height: h } = img;
  if (!w || !h || Math.min(w, h) / Math.max(w, h) < 0.05)
    throw Error("Choose a less elongated image.");
  const scale = 160 / Math.max(w, h);
  canvas.width = Math.round(w * scale);
  canvas.height = Math.round(h * scale);
  const ctx = canvas.getContext("2d");
  ctx.fillStyle = "#fff";
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  ctx.imageSmoothingQuality = "high";
  ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
  const rgba = ctx.getImageData(0, 0, canvas.width, canvas.height).data;
  const tones = new Uint8Array(canvas.width * canvas.height);
  for (let i = 0; i < tones.length; i++)
    tones[i] = Math.round(
      0.2126 * rgba[i * 4] +
        0.7152 * rgba[i * 4 + 1] +
        0.0722 * rgba[i * 4 + 2],
    );
  return { pixels: base64(tones), cols: canvas.width, rows: canvas.height };
}
function sample() {
  const canvas = document.createElement("canvas");
  canvas.width = 400;
  canvas.height = 286;
  const ctx = canvas.getContext("2d");
  ctx.fillStyle = "white";
  ctx.fillRect(0, 0, 400, 286);
  ctx.fillStyle = "#999";
  ctx.beginPath();
  ctx.arc(284, 90, 58, 0, Math.PI * 2);
  ctx.fill();
  for (const [fill, points] of [
    [
      "#888",
      [
        [12, 183],
        [95, 93],
        [144, 137],
        [207, 50],
        [331, 182],
        [388, 138],
        [388, 274],
        [12, 274],
      ],
    ],
    [
      "#555",
      [
        [12, 148],
        [88, 197],
        [187, 134],
        [288, 170],
        [388, 120],
        [388, 274],
        [12, 274],
      ],
    ],
    [
      "#111",
      [
        [12, 236],
        [90, 195],
        [170, 228],
        [310, 173],
        [388, 232],
        [388, 274],
        [12, 274],
      ],
    ],
  ]) {
    ctx.fillStyle = fill;
    ctx.beginPath();
    points.forEach(([x, y]) => ctx.lineTo(x, y));
    ctx.closePath();
    ctx.fill();
  }
  return pixels(canvas);
}
const defaults = {
  keychain: {
    text: "NOVA",
    style: "label",
    letter: 11,
    hole: 5,
    thickness: 3,
    detail: "raised",
    color: "#227a80",
  },
  creature: {
    ears: "leaf",
    accessory: "sprout",
    face: "bright",
    color: "#2d9b91",
    height: 65,
  },
  relief: {
    ...sample(),
    height: 4,
    thickness: 2.4,
    span: 76,
    tone: "smooth",
    threshold: 50,
    invert: false,
    color: "#375d89",
  },
  builder: { items: organizer() },
};
const [kind, token] = location.hash.slice(1).split("/");
const remix = kind === "import";
let project,
  selection = 0,
  model,
  revision = 0,
  tid,
  built = false,
  queued = false,
  working = false,
  fit = true;
let undo = [],
  redo = [];
viewer.onSelect = (index) => {
  if (!built || project.kind !== "builder" || !settings().items[index]) return;
  selection = index;
  controls();
  $("list").focus({ preventScroll: true });
};
const state = () => ({ project: structuredClone(project), selection });
const settings = () => project.settings;
function remember() {
  undo.push(state());
  if (undo.length > 36) undo.shift();
  redo = [];
}
function buttons() {
  $("undo").disabled = !undo.length;
  $("redo").disabled = !redo.length;
  $("export").disabled = !built || !!model?.report.issue;
  $("openCuts").disabled = $("export").disabled;
}
$("openCuts").onclick = async () => {
  const { openCuts } = await import("./cuts.js");
  openCuts(project, $("name").textContent);
};
function restore(stack, other) {
  if (!stack.length) return;
  other.push(state());
  const prev = stack.pop();
  fit = project.kind !== prev.project.kind;
  project = prev.project;
  selection = prev.selection;
  controls();
  update();
}
$("undo").onclick = () => restore(undo, redo);
$("redo").onclick = () => restore(redo, undo);
document.addEventListener("keydown", (e) => {
  if (
    document.querySelector("dialog[open]") ||
    !(e.ctrlKey || e.metaKey) ||
    e.key.toLowerCase() !== "z" ||
    e.target.tagName === "INPUT"
  )
    return;
  e.preventDefault();
  $(e.shiftKey ? "redo" : "undo").click();
});
function edit(fn, rebuild = false) {
  remember();
  fn();
  if (rebuild) controls();
  update();
}
function warn(message) {
  if ($("download").open) $("download").close();
  $("error").textContent = message;
  $("error").hidden = !message;
}
function node(tag, parent, text, cls) {
  const el = document.createElement(tag);
  if (text !== undefined) el.textContent = text;
  if (cls) el.className = cls;
  parent.append(el);
  return el;
}
function button(parent, label, fn, cls = "wide spacer") {
  const b = node("button", parent, label, cls);
  b.onclick = fn;
  return b;
}
function control(
  parent,
  label,
  target,
  key,
  options,
  id = key,
  refresh = false,
) {
  const box = node("div", parent);
  const lab = node("label", box, label);
  const select = Array.isArray(options) && typeof options[0] !== "number";
  const el = node(select ? "select" : "input", box);
  el.id = "field-" + id;
  lab.htmlFor = el.id;
  if (select) {
    for (const pair of options) {
      const [value, caption] =
        typeof pair === "string"
          ? [pair, pair[0].toUpperCase() + pair.slice(1)]
          : pair;
      node("option", el, caption).value = value;
    }
  } else if (Array.isArray(options)) {
    el.type = "number";
    [el.min, el.max, el.step] = options;
  } else {
    el.type = options;
    if (options === "checkbox") el.checked = target[key];
    if (options === "text")
      el.maxLength = key === "text" || key === "data" ? 14 : 48;
  }
  if (options !== "checkbox") el.value = target[key];
  const apply = () => {
    if (el.type === "number" && !el.value) {
      clearTimeout(tid);
      queued = false;
      built = false;
      revision++;
      buttons();
      warn("Enter a value for " + label + ".");
      return;
    }
    const v =
      el.type === "number"
        ? Number(el.value)
        : options === "checkbox"
          ? el.checked
          : key === "text" || key === "data"
            ? el.value.toUpperCase()
            : el.value;
    if (target[key] === v) {
      if (!built) update();
      return;
    }
    if (
      String(id).startsWith("size") &&
      $("proportions")?.checked &&
      target[key] > 0 &&
      v > 0
    ) {
      const ratio = v / target[key];
      edit(() => {
        target.forEach((old, i) => {
          target[i] = i === key ? v : Number((old * ratio).toFixed(5));
          if (i !== key) $("field-size" + i).value = target[i];
        });
      });
      return;
    }
    edit(() => (target[key] = v), refresh);
  };
  if (select || options === "color" || options === "checkbox")
    el.onchange = apply;
  else el.oninput = apply;
  return el;
}
function group(parent = panel) {
  return node("div", parent, undefined, "group");
}
function supportsEnabled() {
  if (project.kind === "creature") return settings().treeSupports !== false;
  return project.kind === "builder" && settings().adaptiveSupports === true;
}
function supportToggle(key) {
  const target = settings();
  const label = node("label", panel, "Adaptive tree supports · 3MF", "lock");
  const toggle = node("input", label);
  toggle.type = "checkbox";
  toggle.id = "field-" + key;
  toggle.checked = supportsEnabled();
  toggle.onchange = () => edit(() => (target[key] = toggle.checked));
}
function controls() {
  panel.replaceChildren();
  const k = project.kind,
    p = settings();
  $("name").textContent = names[k];
  document.title = "LayerAnvil · " + names[k];
  $("hint").textContent = tips[k];
  if (k === "keychain") {
    control(panel, "Name or message", p, "text", "text");
    control(panel, "Outline", p, "style", [
      ["label", "Framed"],
      ["capsule", "Capsule"],
      ["outline", "Follow letters"],
    ]);
    control(panel, "Lettering", p, "detail", ["raised", "recessed"]);
    const a = group();
    control(a, "Letter height · mm", p, "letter", [7, 14, 0.5]);
    control(a, "Ring hole · mm", p, "hole", [3, 7, 0.5]);
    const b = group();
    control(b, "Base · mm", p, "thickness", [2, 6, 0.2]);
    control(b, "Preview color", p, "color", "color");
  } else if (k === "creature") {
    control(panel, "Ears", p, "ears", [
      ["leaf", "Long"],
      ["round", "Round"],
      ["point", "Pointed"],
      ["flop", "Floppy"],
    ]);
    control(panel, "Crown", p, "accessory", ["sprout", "horn", "tuft", "none"]);
    control(panel, "Expression", p, "face", ["bright", "resting", "curious"]);
    const a = group();
    control(a, "Height · mm", p, "height", [35, 135, 1]);
    control(a, "Coat color", p, "color", "color");
    supportToggle("treeSupports");
    button(
      panel,
      "Edit individual shapes →",
      () => {
        if (!built || !model.shapes) return;
        edit(() => {
          project = {
            version: 1,
            kind: "builder",
            settings: {
              items: structuredClone(model.shapes),
              adaptiveSupports: p.treeSupports !== false,
              classicWalls: p.accessory === "horn",
            },
          };
          selection = 0;
        }, true);
      },
      "primary wide spacer",
    ).id = "expand";
  } else if (k === "relief") {
    button(panel, "Choose image…", () => $("image").click(), "primary wide");
    node(
      "p",
      panel,
      p.cols + " × " + p.rows + " samples · PNG, JPEG or WebP",
      "note",
    );
    control(
      panel,
      "Surface",
      p,
      "tone",
      [
        ["smooth", "Continuous height"],
        ["steps", "Five heights"],
        ["stamp", "Two-tone stamp"],
      ],
      "tone",
      true,
    );
    if (p.tone === "stamp")
      control(panel, "Ink threshold · %", p, "threshold", [1, 99, 1]);
    const a = group();
    control(a, "Long side · mm", p, "span", [30, 160, 1]);
    control(a, "Relief · mm", p, "height", [0.6, 8, 0.2]);
    const b = group();
    control(b, "Base · mm", p, "thickness", [1.6, 6, 0.2]);
    control(b, "Color", p, "color", "color");
    control(panel, "Raise light areas", p, "invert", "checkbox");
  } else {
    editor(p.items);
    supportToggle("adaptiveSupports");
  }
}
function editor(items) {
  const insert = (block) => {
    if (
      items.length >= 64 ||
      JSON.stringify(project).length + JSON.stringify(block).length > 11990000
    )
      return warn("Use up to 64 shapes and 12 MB per project.");
    edit(() => {
      items.push(block);
      selection = items.length - 1;
      fit = true;
    }, true);
  };
  const bar = group();
  button(
    bar,
    "New blank",
    () =>
      edit(() => {
        items.splice(0);
        selection = 0;
        fit = true;
      }, true),
    "mini",
  );
  button(bar, "Import STL…", () => $("stl").click(), "mini");
  const tools = node("div", panel, undefined, "row spacer");
  const choose = node("select", tools);
  choose.id = "primitive";
  choose.setAttribute("aria-label", "Shape type");
  for (const s of [
    "box",
    "sphere",
    "cylinder",
    "cone",
    "ring",
    "star",
    "wedge",
    "text",
  ])
    node("option", choose, s[0].toUpperCase() + s.slice(1)).value = s;
  button(
    tools,
    "+ Add",
    () => {
      const block = part(
        choose.value,
        choose.value,
        [22, 22, 20],
        [0, 0, 10],
        false,
        palette[items.length % 5],
      );
      if (choose.value === "text") {
        block.data = "NOVA";
        block.size = [34, 10, 2];
        block.pos = [0, 0, 1];
      }
      insert(block);
    },
    "primary",
  );
  if (!items.length) return;
  const list = node("select", panel, undefined, "spacer");
  list.id = "list";
  list.setAttribute("aria-label", "Active shape");
  items.forEach(
    (item, i) =>
      (node(
        "option",
        list,
        i + 1 + (item.cut ? "  −  " : "  +  ") + item.name,
      ).value = i),
  );
  list.value = selection;
  list.onchange = () => {
    selection = Number(list.value);
    controls();
  };
  const s = items[selection];
  const actions = node("div", panel, undefined, "row equal spacer");
  const move = (d) =>
    edit(() => {
      items.splice(selection, 1);
      selection += d;
      items.splice(selection, 0, s);
    }, true);
  button(actions, "↑", () => move(-1), "mini").disabled = !selection;
  button(actions, "↓", () => move(1), "mini").disabled =
    selection === items.length - 1;
  button(actions, "Copy", () => insert(structuredClone(s)), "mini");
  button(
    actions,
    "Delete",
    () =>
      edit(() => {
        items.splice(selection, 1);
        selection = Math.max(0, selection - 1);
      }, true),
    "mini danger",
  );
  if (s.shape === "text") control(panel, "Lettering", s, "data", "text");
  const op = group();
  button(
    op,
    "Solid",
    () => edit(() => (s.cut = false), true),
    "spacer",
  ).setAttribute("aria-pressed", !s.cut);
  button(
    op,
    "Cut",
    () => edit(() => (s.cut = true), true),
    "spacer",
  ).setAttribute("aria-pressed", s.cut);
  for (const [key, label, range] of [
    ["size", "Size · mm", [0.2, 220, 0.1]],
    ["pos", "Center · mm", [-220, 220, 0.1]],
    ["rotation", "Rotation · degrees", [-360, 360, 1]],
  ]) {
    const heading = node("label", panel, label);
    if (key === "size") {
      const lock = node("input", heading);
      lock.type = "checkbox";
      lock.id = "proportions";
      lock.checked = s.shape === "stl";
      heading.className = "lock";
      heading.append("Link axes");
    }
    const row = node("div", panel, undefined, "triple");
    for (let j = 0; j < 3; j++)
      control(row, "XYZ"[j], s[key], j, range, key + j);
  }
  const captions = group();
  control(captions, "Shape name", s, "name", "text").onchange = () =>
    controls();
  control(captions, "Preview color", s, "color", "color");
}
async function request(path, input) {
  const response = await fetch(path, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(input),
  });
  if (!response.ok)
    throw Error(
      response.status === 400
        ? (await response.text()).slice(0, 180)
        : "Unable to generate this model.",
    );
  return response;
}
let modified = false;
function update(changed = true) {
  modified = changed;
  $("products").hidden = !["builder", "creature"].includes(project.kind);
  $("products").disabled = true;
  revision++;
  built = false;
  $("supportPlan").hidden = true;
  $("mono").disabled = false;
  $("undersides").setAttribute("aria-pressed", "false");
  $("mapKey").hidden = true;
  buttons();
  warn("");
  $("checks").textContent = "Updating geometry…";
  $("viewport").dataset.error = "false";
  if ($("expand")) $("expand").disabled = true;
  clearTimeout(tid);
  if (project.kind === "builder" && !settings().items.length) {
    document.querySelector("canvas").hidden = true;
    document.querySelector(".shadow").hidden = true;
    $("status").hidden = false;
    $("status").textContent = "Choose a shape or import an STL.";
    $("checks").textContent = "Empty workspace";
    $("viewport").dataset.error = "true";
    $("save").disabled = true;
    ["width", "depth", "height", "volume"].forEach(
      (k) => ($(k).textContent = "—"),
    );
    return;
  }
  $("save").disabled = true;
  tid = setTimeout(render, 160);
}
async function render() {
  if (working) {
    queued = true;
    return;
  }
  working = true;
  queued = false;
  const rev = revision;
  try {
    const endpoint = supportsEnabled() ? "/support-preview" : "/preview";
    const data = await (await request(endpoint, project)).json();
    if (rev !== revision) return;
    model = data;
    if (modified && !data.report.issue) autosave(project);
    $("save").disabled = false;
    $("products").disabled = false;
    model.base = settings().thickness;
    const r = data.report;
    $("checks").textContent = r.issue
      ? "Check model before export"
      : r.triangles.toLocaleString() +
        " triangles  ·  Closed solid  ·  #" +
        r.code;
    ["width", "depth", "height"].forEach(
      (key, i) => ($(key).textContent = r.dimensions[i] + " mm"),
    );
    $("volume").textContent = r.solid_cm3 + " cm³";
    document.querySelector("canvas").hidden = false;
    $("status").hidden = viewer.load(model);
    if (!$("status").hidden)
      $("status").textContent = "WebGL unavailable. You can still export.";
    if (model.supports) {
      $("supportPlan").hidden = false;
      $("supportDetail").textContent = model.supports.description;
      $("undersides").hidden = !viewer.gl || !model.supports.faces;
    }
    if (fit) {
      viewer.reset();
      fit = false;
    }
    built = true;
    warn(r.issue);
    if ($("expand")) $("expand").disabled = false;
  } catch (e) {
    if (rev !== revision) return;
    $("viewport").dataset.error = "true";
    $("checks").textContent = "Preview needs a change";
    $("status").hidden = !!model;
    $("status").textContent = "Change the settings to preview.";
    warn(e.message);
  } finally {
    working = false;
    buttons();
    if (queued && (project.kind !== "builder" || settings().items.length))
      render();
  }
}
function download(blob, suffix) {
  const a = document.createElement("a");
  a.href = URL.createObjectURL(blob);
  a.download =
    "LayerAnvil-" +
    project.kind +
    "-" +
    (built ? model.report.code : "draft") +
    suffix;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 30000);
}
$("save").onclick = () =>
  download(
    new Blob([JSON.stringify(project)], { type: "application/json" }),
    ".forge.json",
  );
$("export").onclick = () => {
  $("description").textContent =
    model.report.dimensions.join(" × ") +
    " mm · " +
    model.report.triangles.toLocaleString() +
    " triangles · #" +
    model.report.code;
  const creature = project.kind === "creature";
  const showPlan = creature || supportsEnabled();
  $("creatureNote").hidden = !showPlan;
  $("standardNote").hidden = showPlan;
  if (showPlan) {
    const p = settings();
    $("creatureNote").textContent =
      !supportsEnabled()
        ? "Geometry only. Enable supports in your slicer before printing the creature."
        : "The 3MF requests automatic tree supports in Bambu Studio. " +
          model.supports.description + " " +
          (p.accessory === "horn" || p.classicWalls
            ? "Classic walls protect the horn tip. "
            : "") +
          "For STL or other slicers, enable supports manually.";
  }
  $("download").showModal();
};
$("close").onclick = () => $("download").close();
document.querySelectorAll("[data-format]").forEach(
  (btn) =>
    (btn.onclick = async () => {
      const key = btn.dataset.format;
      btn.disabled = true;
      try {
        download(
          await (await request("/" + key, project)).blob(),
          { bundle: ".zip", plate: ".3mf", stl: ".stl" }[key],
        );
      } catch (e) {
        warn(e.message);
      } finally {
        btn.disabled = false;
      }
    }),
);
function view(id) {
  for (const b of ["above", "front", "perspective"])
    $(b).setAttribute("aria-pressed", id === b);
  viewer.reset(id === "above");
  if (id === "front") viewer.draw({ az: -Math.PI / 2, tilt: 0 });
}
$("above").onclick = () => view("above");
$("front").onclick = () => view("front");
$("perspective").onclick = $("reset").onclick = () => view("perspective");
$("undersides").onclick = () => {
  if (!built || !model.supports?.faces) return;
  const show = $("mapKey").hidden;
  $("mapKey").hidden = !show;
  $("undersides").setAttribute("aria-pressed", show);
  $("mono").disabled = show;
  viewer.load(show ? { ...model, highlight: model.supports.mask } : model);
  if (show) {
    viewer.draw({ tilt: -0.42 });
    for (const b of ["above", "front", "perspective"])
      $(b).setAttribute("aria-pressed", "false");
  } else view("perspective");
};
$("mono").onclick = () => {
  viewer.draw({ mono: !viewer.mono });
  $("mono").setAttribute("aria-pressed", !!viewer.mono);
};
$("out").onclick = () => viewer.magnify(0.8);
$("in").onclick = () => viewer.magnify(1.25);
$("image").onchange = async () => {
  let image;
  try {
    const file = $("image").files[0];
    if (!file) return;
    image = await createImageBitmap(file);
    const grid = pixels(image);
    edit(() => {
      Object.assign(settings(), grid);
      fit = true;
    }, true);
  } catch (e) {
    warn("Could not read that image. Choose a PNG, JPEG or WebP.");
  } finally {
    image?.close();
    $("image").value = "";
  }
};
$("stl").onchange = async () => {
  try {
    const file = $("stl").files[0];
    if (!file) return;
    if (file.size > 8388608) throw Error("Use an STL up to 8 MB.");
    const data = base64(new Uint8Array(await file.arrayBuffer()));
    if (
      settings().items.length >= 64 ||
      JSON.stringify(project).length + data.length > 11990000
    )
      throw Error("Use up to 64 shapes and 12 MB per project.");
    const obj = part(file.name.slice(0, 48), "stl", [20, 20, 20], [0, 0, 10]);
    obj.data = data;
    const size = await (await request("/inspect", { data })).json();
    const factor = Math.min(1, 200 / Math.max(...size));
    obj.size = size.map((v) => Math.max(0.2, Number((v * factor).toFixed(4))));
    obj.pos[2] = obj.size[2] / 2;
    edit(() => {
      settings().items.push(obj);
      selection = settings().items.length - 1;
      fit = true;
    }, true);
    if (factor < 1)
      alert(
        "The imported model was scaled uniformly to 200 mm on its longest side.",
      );
  } catch (e) {
    warn(e.message);
  } finally {
    $("stl").value = "";
  }
};
let returning;
$("products").onclick = async () => {
  const id = crypto.randomUUID();
  const data = returning
    ? { ...returning, settings: { ...returning.settings, source: project } }
    : project;
  if (returning && modified) delete data.settings.regionPaints;
  const cache = await caches.open("openforge-import");
  await cache.put("/temporary/" + id, new Response(JSON.stringify(data)));
  location.href = "/generate#" + id;
};
async function start() {
  if (token) {
    const cache = await caches.open("openforge-import");
    const file = await cache.match("/temporary/" + token);
    if (!file) throw Error("Reopen your saved project from All tools.");
    project = await file.json();
    await cache.delete("/temporary/" + token);
    if (project.kind === "product") {
      returning = project;
      project = returning.settings.source;
      $("products").textContent = "Back to generator ↗";
    }
    await request("/preview", project);
    history.replaceState(null, "", "/make#" + project.kind);
  } else {
    const type = Object.hasOwn(names, kind) ? kind : "builder";
    project = {
      kind: type,
      version: 1,
      settings: remix ? { items: [] } : defaults[type],
    };
  }
  controls();
  update(false);
}
start().catch((e) => {
  $("status").textContent = e.message;
  $("save").disabled = true;
});
window.addEventListener("hashchange", () => location.reload());
