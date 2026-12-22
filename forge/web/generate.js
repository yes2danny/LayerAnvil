import { setupShelf, matchSource } from "./shelf.js";
import { Viewer } from "./viewer.js";
import { editColors } from "./precision.js";
import { autosave, colorDraft } from "./recovery.js";
const $ = (id) => document.getElementById(id);
const viewer = new Viewer(document.querySelector("canvas"), [
  document.querySelector(".shadow"),
]);
const products = {
  keychain: [
    "Keychain",
    "Print flat. Turn the loop angle to move the reinforced tab around the outline.",
  ],
  magnet: [
    "Magnet",
    "The rear pocket adds 0.35 mm to the diameter and 0.2 mm to the depth. Check bridging.",
  ],
  badge: ["Badge", "Print flat and attach a pin or adhesive to the back."],
  necklace: [
    "Necklace",
    "Two reinforced tabs for a chain. Check the placement before printing.",
  ],
  stamp: [
    "Stamp",
    "The contact face is mirrored so the impression reads correctly.",
  ],
  cutter: [
    "Clay cutter",
    "Print with the wide grip on the bed and the narrow cutting edge on top.",
  ],
  standee: [
    "Standee",
    "Upright relief on a foot. Check support under overhangs. Preview colors only.",
  ],
  figure: [
    "Figure",
    "Scaled 3D source. Check bed contact and supports. Preview colors only.",
  ],
};
const keys = Object.keys(products);
const downloads = ["ams", "bundle", "collection", "plate", "stl"];
let libraryData,
  faceMap,
  slots = 0;
let defaults,
  names,
  p,
  subject,
  revision = 0,
  timer,
  lastType,
  ready = false,
  busy = false;
function error(msg = "") {
  $("error").hidden = !msg;
  $("error").textContent = msg;
}
function status(msg = "") {
  $("progress").hidden = !msg;
  $("progress").textContent = msg;
}
function buttons() {
  for (const id of downloads) $(id).disabled = !ready || busy;
  $("openCuts").disabled = !ready || busy;
  for (const id of ["precision", "editDetails"]) {
    $(id).hidden = !faceMap?.regions.length;
    $(id).disabled = !ready || busy;
  }
  $("ams").disabled =
    !ready || busy || !slots || slots > (libraryData?.amsFive ? 5 : 4);
  $("save").disabled = !p?.source || busy;
  $("remember").disabled = !p?.source || busy;
}
async function post(endpoint, data) {
  const body = JSON.stringify(data);
  if (new Blob([body]).size > 12000000) throw Error("Project exceeds 12 MB.");
  const res = await fetch("/" + endpoint, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body,
  });
  if (!res.ok) throw Error((await res.text()).slice(0, 250));
  return res;
}
const project = () => ({
  kind: "product",
  version: 1,
  name: subject,
  settings: p,
});
const hint = $("hint").textContent;
const flat = () => p.source.kind === "art";
const inputs = Array.from(
  document.querySelectorAll("#fields input,#fields select"),
);
function refresh() {
  $("hint").textContent = hint;
  for (const input of inputs) {
    if (input.type === "checkbox") input.checked = p[input.id];
    else input.value = p[input.id];
  }
  const isArt = flat(),
    figure = p.product === "figure";
  for (const btn of $("types").children) {
    btn.setAttribute("aria-pressed", btn.dataset.kind === p.product);
  }
  for (const el of document.querySelectorAll(
    "[data-for],[data-3d],[data-art],[data-flat]",
  )) {
    el.hidden =
      (el.hasAttribute("data-3d") && isArt) ||
      (el.hasAttribute("data-art") && !isArt) ||
      (el.hasAttribute("data-flat") && figure) ||
      !!(el.dataset.for && !el.dataset.for.split(" ").includes(p.product));
  }
  const face =
    p.inlay && ["badge", "keychain", "necklace", "magnet"].includes(p.product);
  const vector = face && p.source.contours && p.useContours;
  $("useContours").closest("label").hidden = !face || !p.source.contours;
  $("softEdges").closest("label").hidden = !face || !!vector;
  $("undercoat").closest("label").hidden = !face || p.product === "magnet";
  $("coatNote").hidden = $("undercoat").closest("label").hidden || !p.undercoat;
  $("fineWalls").closest("label").hidden =
    !face || !(libraryData.ams || libraryData.amsFive);
  $("wallNote").hidden =
    !face || !(libraryData.ams || libraryData.amsFive) || !p.fineWalls;
  if (vector)
    for (const id of ["background", "tolerance", "colors", "smooth"])
      $(id).closest("label").hidden = true;
  $("surfaceChoice").hidden = !figure || !p.source.surface;
  const paired = figure && p.source.surface && p.useSurface;
  if (paired)
    for (const key of ["puff", "emboss", "resin", "background", "tolerance"])
      $(key).closest("label").hidden = true;
  if (paired) $("angle").closest("label").hidden = false;
  $("edit").hidden = isArt;
  $("guidance").textContent = paired
    ? "Paired 3D surface with a display base. Preview colors only. Check overhangs and supports."
    : isArt && figure
      ? "Inflated silhouette with a rounded back. Dark areas rise on the front. Check overhangs and supports."
      : products[p.product][1];
  $("sizeTitle").textContent = figure ? "Height · mm" : "Art size · mm";
  $("collection").textContent = "All " + keys.length + " products · ZIP ↓";
  $("source").querySelector("option[data-custom]")?.remove();
  if (!names.includes(subject)) {
    const option = new Option(subject, subject);
    option.dataset.custom = "true";
    $("source").add(option);
  }
  $("source").value = subject;
  $("store").hidden = true;
  $("title").textContent = subject + " · " + products[p.product][0];
}
function bands(steps, inlay) {
  const palette = [...new Set(steps.map((s) => s.color.toLowerCase()))];
  slots = palette.length;
  $("bandTitle").textContent = inlay
    ? "FLAT FACE · " + slots + " COLORS"
    : "FILAMENT BANDS";
  const hasProfile = slots === 5 ? libraryData.amsFive : libraryData.ams;
  $("bandNote").textContent = inlay
    ? "Each number is a filament in the project. Match it to a loaded spool in Studio."
    : "Set each color above its marked height in mm.";
  if (slots > 5)
    $("bandNote").textContent = "Reduce to five colors including the backing.";
  else if (slots === 5)
    $("bandNote").textContent = hasProfile
      ? "X2D · Match #1–4 to the main AMS and #5 to the auxiliary external spool. Check both nozzles in Studio."
      : "Five colors need an X2D ams-profile-5.json. To use one AMS alone, merge a color.";
  const narrow = inlay && faceMap?.regions.filter((r) => r.narrow).length;
  $("thinDetails").hidden = !narrow;
  if (narrow) {
    const ams = hasProfile && slots <= 5;
    const detail = narrow === 1 ? "1 thin detail" : narrow + " thin details";
    $("thinNote").textContent =
      detail +
      " may disappear with a 0.4 mm nozzle. " +
      (ams && p.fineWalls
        ? "Fine walls enabled for AMS. Check the slice."
        : ams
          ? "Check the slice before printing."
          : "Try variable-width walls and check the slice.");
    $("reviewWalls").hidden = !ams || p.fineWalls;
  }
  $("ams").hidden = !hasProfile || !steps.length;
  $("paintSection").hidden = !steps.length;
  $("bands").replaceChildren();
  const lining = steps.find((s) => s.internal);
  if (lining)
    $("bandNote").textContent +=
      " Undercoat uses #" +
      (1 + palette.indexOf(lining.color.toLowerCase())) +
      ".";
  steps.forEach(({ color, from_mm, inks, regionIds, backing, internal }, i) => {
    if (internal) return;
    if (
      inlay &&
      i === 0 &&
      steps.slice(1).some((x) => x.color.toLowerCase() === color.toLowerCase())
    )
      return;
    const row = document.createElement("label"),
      paint = document.createElement("input");
    paint.type = "color";
    paint.value = color;
    paint.title =
      (backing ? "Backing and outline" : i ? "Art " + i : "Backing") +
      " · " +
      color;
    paint.setAttribute("aria-label", paint.title);
    paint.onchange = () => {
      if (inlay) {
        for (const index of inks || []) p.paints[index] = paint.value;
        for (const id of regionIds || []) p.regionPaints[id] = paint.value;
        if (backing || i === 0) p.border = paint.value;
      } else if (i) p.paints[i - 1] = paint.value;
      else p.border = paint.value;
      preview();
    };
    row.append(
      paint,
      inlay
        ? "#" + (palette.indexOf(color.toLowerCase()) + 1)
        : from_mm.toFixed(1),
    );
    if (inlay && backing) $("bands").prepend(row);
    else $("bands").append(row);
  });
}
function invalidate() {
  clearTimeout(timer);
  ready = false;
  $("thinDetails").hidden = true;
  buttons();
  error();
  status("Generating…");
  $("dims").textContent = $("health").textContent = "";
  return ++revision;
}
function fail(e) {
  status(e.message);
  error(e.message);
}
function preview(delay = 0, changed = true) {
  const rev = invalidate();
  timer = setTimeout(async () => {
    try {
      const data = await (await post("preview", project())).json();
      if (rev !== revision) return;
      showModel(data);
      if (ready && changed) autosave(project());
    } catch (e) {
      if (rev === revision) fail(e);
    }
  }, delay);
}
function showModel(data) {
  faceMap = data.precision;
  const count = Object.keys(p.regionPaints || {}).length;
  $("editDetails").textContent = count
    ? "Edit individual details · " + count + " recolored"
    : "Edit individual details";
  const r = data.report;
  const shown = viewer.load(data);
  if (lastType !== p.product) viewer.reset();
  lastType = p.product;
  bands(r.steps, r.inlay);
  $("dims").textContent = r.dimensions.join(" × ") + " mm";
  $("health").textContent = r.issue
    ? "Check model"
    : r.contours
      ? "✓ Closed solid · vector"
      : "✓ Closed solid";
  if (r.issue) error(r.issue);
  status(r.issue || (shown ? "" : "WebGL unavailable. Downloads still work."));
  ready = !r.issue;
  buttons();
}
$("reviewWalls").onclick = () => {
  $("tuning").open = true;
  $("fineWalls").focus();
};
$("openCuts").onclick = async () => {
  const { openCuts } = await import("./cuts.js");
  openCuts(project(), $("title").textContent);
};
$("precision").onclick = $("editDetails").onclick = () => {
  const rev = revision;
  const draft = colorDraft(project());
  editColors(
    faceMap,
    $("title").textContent,
    async (regionPaints) => {
      const settings = { ...p, regionPaints };
      const data = await (
        await post("preview", { ...project(), settings })
      ).json();
      if (revision !== rev)
        throw Error("The design changed. Reopen the editor.");
      if (data.report.issue) throw Error(data.report.issue);
      p = settings;
      ++revision;
      viewer.draw({ mono: false });
      $("mono").setAttribute("aria-pressed", "false");
      showModel(data);
      autosave(project());
    },
    draft,
  );
};
async function shapeSource(data) {
  if (data.kind === "creature") {
    const { shapes } = await (await post("preview", data)).json();
    return { kind: "builder", version: 1, settings: { items: shapes } };
  }
  if (data.kind === "builder" && data.version === 1) return data;
  throw Error(
    "Choose a figure, shape project, saved generator project, artwork or closed STL.",
  );
}
async function use(name, source, patch = {}) {
  const rev = invalidate();
  const data = source || (await (await post("library", { name })).json());
  let next;
  if (data.kind === "product" && data.version === 1) {
    next = { ...defaults, ...data.settings };
    name = String(data.name || name).slice(0, 64);
  } else {
    const model = data.kind === "art" ? data : await shapeSource(data);
    next = {
      ...defaults,
      ...p,
      source: model,
      useSurface: true,
      useContours: true,
      balance: !!model.balance,
      undercoat: !!model.undercoat,
      fineWalls: !!model.fineWalls,
      inlay: !!model.inlay,
      softEdges: false,
      border: defaults.border,
      paints: [],
      regionPaints: {},
      angle: 0,
      tilt: 0,
      background: "auto",
      ...patch,
    };
  }
  if (rev !== revision) return;
  if (
    !keys.includes(next.product) ||
    !["art", "builder"].includes(next.source?.kind)
  )
    throw Error("Invalid saved product.");
  p = next;
  subject = name;
  $("prompt").value = "";
  $("prompt").placeholder =
    "Try " + subject + " magnet or type another library name";
  lastType = null;
  refresh();
  preview(0, Object.keys(patch).length > 0);
}
function resetForOutlineChange() {
  if (
    Object.keys(p.regionPaints || {}).length &&
    !confirm(
      "Rebuilding the outlines will clear individual color edits. Continue?",
    )
  )
    return false;
  delete p.regionPaints;
  return true;
}
async function request(text) {
  const label = text.match(/["“]([^"”]+)["”]/);
  let { line, name } = matchSource(
    text.replace(label?.[0] || "", " ").replaceAll("×", "x"),
    [...new Set([...(subject ? [subject] : []), ...names])],
    libraryData.items,
  );
  const patch = {};
  if (/\b(flat|ams|inlay)\b/.test(line)) {
    patch.inlay = true;
    line = line.replace(/\b(flat|ams|inlay)\b/g, " ");
  }
  if (label) patch.label = label[1];
  if (/\bbalanced\b/.test(line)) {
    patch.balance = true;
    line = line.replace(/\bbalanced\b/g, " ");
  }
  if (/\bundercoat\b/.test(line)) {
    patch.undercoat = true;
    patch.inlay = true;
    line = line.replace(/\bundercoat\b/g, " ");
  }
  const pocket = line.match(
    /(\d+(?:\.\d+)?)\s*(?:mm)?\s*x\s*(\d+(?:\.\d+)?)\s*mm\s*magnet\b/,
  );
  if (pocket) {
    patch.magnet = Number(pocket[1]);
    patch.depth = Number(pocket[2]);
    line = line.replace(pocket[0], "magnet");
  }
  const measures = [
    ["hole", /(\d+(?:\.\d+)?)\s*(?:mm\s*)?(?:diameter )?(?:hole|loop)\b/],
    ["colors", /(\d+)\s*(?:colors?|colours?)\b/],
    ["thickness", /(\d+(?:\.\d+)?)\s*mm\s*(?:thick|backing|base)\b/],
    ["size", /(\d+(?:\.\d+)?)\s*mm\b/],
  ];
  for (const [key, rx] of measures) {
    const match = line.match(rx);
    if (match) {
      patch[key] = Number(match[1]);
      line = line.replace(match[0], " ");
    }
  }
  line = line
    .replace(/key (?:chain|ring)|keyring|charm/g, "keychain")
    .replace(/figurine|statue|miniature|3d model/g, "figure")
    .replace(/pendant/g, "necklace")
    .replace(/clay cutter/g, "cutter");
  for (const kind of keys)
    if (new RegExp("\\b" + kind + "\\b").test(line)) {
      patch.product = kind;
      line = line.replace(kind, " ");
      break;
    }
  if (patch.colors !== undefined) patch.useContours = false;
  const unknown = line
    .replace(
      /\b(please|make|me|a|an|with|and|of|i|want|the|generate|create|print|my|as|wide|tall|high|named|label|name|saying|says|on|it|for|pokemon|3d)\b/g,
      " ",
    )
    .trim();
  if (unknown || (!name && !p && !patch.product && !label)) {
    throw Error(
      "No match for “" +
        (unknown || text) +
        "”. Choose a library design or import an image or model.",
    );
  }
  if (!name && !p && patch.product && !label) return use(names[0], null, patch);
  if (p && (!name || name === subject)) {
    const reprocess =
      "colors" in patch ||
      ("size" in patch &&
        patch.size !== p.size &&
        !(p.useContours && p.source.contours));
    if (reprocess && !resetForOutlineChange()) return;
    $("prompt").value = "";
    if ("colors" in patch || (patch.inlay && !p.inlay)) {
      p.paints = [];
      p.border = defaults.border;
    }
    Object.assign(p, patch);
    refresh();
    preview();
  } else await use(name || names[0], null, patch);
}
for (const [kind, [label]] of Object.entries(products)) {
  const btn = document.createElement("button");
  btn.textContent = label;
  btn.dataset.kind = kind;
  btn.onclick = () => {
    if (!p) return;
    p.product = kind;
    refresh();
    preview();
  };
  $("types").append(btn);
}
for (const input of inputs)
  input.oninput = () => {
    if (!p) return;
    const retrace = [
      "colors",
      "smooth",
      "softEdges",
      "background",
      "tolerance",
      "size",
      "angle",
      "tilt",
      "trimBase",
    ];
    if (
      ["inlay", "useContours"].includes(input.id) ||
      (retrace.includes(input.id) && !(p.useContours && p.source.contours))
    ) {
      if (!resetForOutlineChange()) {
        refresh();
        return;
      }
    }
    p[input.id] =
      input.type === "checkbox"
        ? input.checked
        : input.type === "number"
          ? input.valueAsNumber
          : input.value;
    if (["colors", "inlay", "softEdges", "useContours"].includes(input.id)) {
      p.paints = [];
      p.border = defaults.border;
      refresh();
    }
    if (["fineWalls", "undercoat"].includes(input.id)) refresh();
    preview(270);
  };
$("restore").onclick = () => {
  p.paints = [];
  delete p.regionPaints;
  p.border = defaults.border;
  preview();
};
$("source").onchange = () => use($("source").value).catch(fail);
$("reset").onclick = () => viewer.reset();
$("top").onclick = () => viewer.reset(true);
$("mono").onclick = () => {
  viewer.draw({ mono: !viewer.mono });
  $("mono").setAttribute("aria-pressed", !!viewer.mono);
};
$("plus").onclick = () => viewer.magnify(1.16);
$("minus").onclick = () => viewer.magnify(0.86);
$("request").onsubmit = (e) => {
  e.preventDefault();
  request($("prompt").value).catch(fail);
};
function b64(bytes) {
  let binary = "";
  for (let i = 0; i < bytes.length; i += 16384)
    binary += String.fromCharCode(...bytes.subarray(i, i + 16384));
  return btoa(binary);
}
async function loadFile(file) {
  if (!file) return;
  if (file.size > 12000000) throw Error("Choose a file up to 12 MB.");
  const name =
    file.name.replace(/(\.forge)?\.[^.]+$/i, "").slice(0, 64) || "Imported";
  if (/\.json$/i.test(file.name))
    return use(name, JSON.parse(await file.text()));
  if (/\.stl$/i.test(file.name)) {
    const data = b64(new Uint8Array(await file.arrayBuffer()));
    const dims = await (await post("inspect", { data })).json();
    const size = dims.map((v) => (v * 100) / Math.max(...dims));
    const items = [
      {
        name: "Mesh",
        shape: "stl",
        data,
        size,
        rotation: [0, 0, 0],
        pos: [0, 0, 0],
        cut: false,
        color: "#2eaa9c",
      },
    ];
    return use(
      name,
      { kind: "builder", version: 1, settings: { items } },
      { tilt: size[2] < size[1] * 0.3 ? 90 : 0 },
    );
  }
  if (!/^image\/(png|jpeg|webp)$/.test(file.type))
    throw Error("Choose PNG, JPG, WebP, STL or a project.");
  const bitmap = await createImageBitmap(file);
  const ratio = 256 / Math.max(bitmap.width, bitmap.height);
  const canvas = document.createElement("canvas");
  const cols = (canvas.width = Math.max(8, Math.round(bitmap.width * ratio))),
    rows = (canvas.height = Math.max(8, Math.round(bitmap.height * ratio)));
  const ctx = canvas.getContext("2d");
  // Preserve the source palette. Bilinear resampling invents intermediate
  // colors at hard edges, which can turn into tiny extra filament regions.
  ctx.imageSmoothingEnabled = false;
  ctx.drawImage(bitmap, 0, 0, cols, rows);
  bitmap.close();
  await use(name, {
    kind: "art",
    cols,
    rows,
    rgba: b64(ctx.getImageData(0, 0, cols, rows).data),
  });
}
$("import").onclick = () => $("file").click();
$("file").onchange = async () => {
  try {
    await loadFile($("file").files[0]);
  } catch (e) {
    fail(e);
  } finally {
    $("file").value = "";
  }
};
document.ondragover = (e) => {
  e.preventDefault();
  document.body.classList.add("drop");
};
document.ondragleave = () => document.body.classList.remove("drop");
document.ondrop = (e) => {
  e.preventDefault();
  document.ondragleave();
  if (document.querySelector("dialog[open]")) return;
  loadFile(e.dataTransfer.files[0]).catch(fail);
};
$("edit").onclick = async () => {
  const token = crypto.randomUUID();
  const cache = await caches.open("openforge-import");
  await cache.put(
    "/temporary/" + token,
    new Response(JSON.stringify(project())),
  );
  location.href = "/make#builder/" + token;
};
function download(blob, name) {
  const url = URL.createObjectURL(blob),
    link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 30000);
}
const filename = () =>
  subject.replace(/[^a-zA-Z0-9 -]/g, "_") + "-" + p.product;
$("save").onclick = () =>
  download(
    new Blob([JSON.stringify(project())], { type: "application/json" }),
    filename() + ".forge.json",
  );
for (const id of downloads)
  $(id).onclick = async () => {
    const rev = revision,
      stem = filename();
    busy = true;
    buttons();
    status(id === "collection" ? "Generating print kits…" : "Preparing file…");
    try {
      const response = await post(id, project());
      const blob = await response.blob();
      download(
        blob,
        stem +
          {
            bundle: ".zip",
            stl: ".stl",
            plate: ".3mf",
            ams: "-AMS.3mf",
            collection: "-collection.zip",
          }[id],
      );
      if (rev === revision) status();
    } catch (e) {
      if (rev === revision) fail(e);
    } finally {
      busy = false;
      buttons();
    }
  };
$("remember").onclick = () => {
  $("store").hidden = !$("store").hidden;
  $("nickname").value = names.includes(subject) ? "" : subject;
  if (!$("store").hidden) $("nickname").focus();
};
$("store").onsubmit = async (e) => {
  e.preventDefault();
  const rev = revision;
  try {
    const { name } = await (
      await post("remember", { name: $("nickname").value, source: p.source })
    ).json();
    names.unshift(name);
    $("source").add(new Option(name, name), 0);
    if (rev === revision) {
      subject = name;
      refresh();
      preview();
    }
  } catch (e) {
    error(e.message);
  }
};
async function start() {
  const library = await (await post("library", {})).json();
  libraryData = library;
  setupShelf(library, (name) => use(name).catch(fail));
  defaults = library.defaults;
  names = library.names;
  for (const name of names) $("source").add(new Option(name, name));
  $("prompt").placeholder = "65 mm " + names[0] + " keychain with a 5 mm hole";
  const params = new URLSearchParams(location.search);
  if (location.hash) {
    const key = "/temporary/" + location.hash.slice(1);
    const cache = await caches.open("openforge-import");
    const reply = await cache.match(key);
    if (!reply) throw Error("Open the saved file again from All tools.");
    await use("Project", await reply.json());
    await cache.delete(key);
    history.replaceState(null, "", "/generate");
  } else if (names.includes(params.get("source"))) {
    await use(params.get("source"));
  } else if (params.get("request")) {
    $("prompt").value = params.get("request");
    try {
      await request($("prompt").value);
    } catch (e) {
      await use(names[0]);
      $("prompt").value = params.get("request");
      $("hint").textContent =
        e.message + " Showing " + names[0] + " as an example.";
    }
  } else {
    await use(names[0]);
    if (params.has("upload")) {
      $("intro").textContent =
        "Choose Import above or drop an image, STL or project here to replace the example.";
      $("import").focus();
    }
  }
}
start().catch(fail);
