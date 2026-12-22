const el = (id) => document.getElementById(id);
const companion = "http://127.0.0.1:18483/model-sources?tab=makerworld";
let ready = false;
let selected = null;
let revision = 0;
let upload;
let setup = false;

async function request(route, data, signal) {
  const binary = data instanceof File;
  const response = await fetch("/discover/" + route, {
    method: "POST",
    signal,
    headers: {
      "Content-Type": binary ? "application/octet-stream" : "application/json",
    },
    body: binary ? data : JSON.stringify(data),
  });
  if (!response.ok) {
    if (
      response.status === 400 &&
      response.headers.get("content-type")?.startsWith("text/plain")
    )
      throw Error(await response.text());
    const message = {
      400: "Check the file size or link and try again.",
      408: "The upload timed out. Choose the file again.",
      500: "Check available temporary storage and try again.",
      503: "Other projects are loading. Try again in a moment.",
    };
    throw Error(
      message[response.status] || "Restart the local studio and try again.",
    );
  }
  return response.json();
}

function updateLinks() {
  const button = el("send");
  el("choice").hidden = !selected;
  el("unavailable").hidden = ready;
  button.hidden = !ready || !selected;
  button.textContent = setup
    ? "Set up and review \u2197"
    : "Review in Bambuddy \u2197";
  button.removeAttribute("href");
  el("source").removeAttribute("href");
  if (!selected) {
    el("linkStatus").textContent = "";
    return;
  }
  const { model, profile } = selected;
  el("chosen").textContent =
    "Model " + model + (profile ? " \u00b7 Profile " + profile : "");
  el("linkStatus").textContent = el("chosen").textContent;
  el("explain").textContent =
    (profile
      ? "Choose Resolve in Bambuddy to verify this profile on MakerWorld."
      : "This link has no profile number. Choose Resolve in Bambuddy, then select a profile on the listing.") +
    " Downloads require a Bambu sign-in.";
  el("source").href =
    "https://makerworld.com/en/models/" +
    model +
    (profile ? "#profileId-" + profile : "");
  if (ready)
    button.href =
      companion + "#layeranvil=" + model + (profile ? "." + profile : "");
}

async function refresh() {
  if (el("refresh").disabled) return;
  el("refresh").disabled = true;
  let state;
  try {
    state = await request("status", {});
    ready = state.ready;
    const names = state.presets.length
      ? state.presets
      : ["No standard X2D presets found at the default Windows location."];
    el("presets").replaceChildren(
      ...names.map((name) => {
        const li = document.createElement("li");
        if (state.presets.length) li.className = "installed";
        li.textContent = name;
        return li;
      }),
    );
  } catch {
    ready = false;
    el("presets").textContent = "Could not check this PC.";
  }
  setup = ready && state.companion === "setup";
  const status = ready ? state.companion : "offline";
  el("buddyStatus").dataset.state = status;
  el("buddyStatus").textContent =
    {
      offline: "Offline",
      setup: "Setup needed",
      configured: "Ready",
      unknown: "Running",
    }[status] || "Running";
  el("openCompanion").hidden = !ready;
  el("hint").textContent = !ready
    ? "Run Start LayerAnvil Discover.cmd to review links in Bambuddy. You can inspect files offline."
    : setup
      ? "Create a local login in Bambuddy. If you start with a link, your selection follows you through setup."
      : "Check a link here, then open it in Bambuddy. Sign in locally if prompted.";
  updateLinks();
  el("refresh").disabled = false;
}
el("refresh").onclick = refresh;
let refreshTimer;
function onReturn() {
  clearTimeout(refreshTimer);
  if (!document.hidden) refreshTimer = setTimeout(refresh, 150);
}
window.addEventListener("focus", onReturn);
document.addEventListener("visibilitychange", onReturn);
el("link").oninput = () => {
  revision++;
  selected = null;
  el("link").removeAttribute("aria-invalid");
  el("linkError").textContent = "";
  updateLinks();
};
el("linkForm").onsubmit = async (event) => {
  event.preventDefault();
  const current = ++revision;
  el("linkError").textContent = "";
  try {
    const result = await request("selection", { url: el("link").value });
    if (current !== revision) return;
    el("link").removeAttribute("aria-invalid");
    selected = result;
  } catch (error) {
    if (current !== revision) return;
    selected = null;
    el("link").setAttribute("aria-invalid", "true");
    el("linkError").textContent = error.message;
  }
  updateLinks();
};
const fields = {
  printer_settings_id: "Source printer",
  nozzle_diameter: "Nozzle (mm)",
  curr_bed_type: "Build plate",
  filament_type: "Filaments",
  layer_height: "Layer height (mm)",
  wall_loops: "Walls",
  sparse_infill_density: "Infill",
  enable_support: "Supports",
  support_type: "Support style",
  support_remove_small_overhang: "Skip small overhangs",
  support_critical_regions_only: "Critical regions only",
  support_on_build_plate_only: "Build plate only",
  bridge_no_support: "Skip bridges",
  tree_support_branch_diameter: "Branch diameter (mm)",
  support_interface_spacing: "Contact spacing (mm)",
  support_threshold_angle: "Threshold angle (degrees)",
};
const restrictions = [
  "support_remove_small_overhang",
  "support_critical_regions_only",
  "support_on_build_plate_only",
  "bridge_no_support",
];
function renderSettings(table, settings, partial = false) {
  table.replaceChildren();
  for (const [key, label] of Object.entries(fields)) {
    const term = document.createElement("dt");
    const desc = document.createElement("dd");
    term.textContent = label;
    let value = settings[key];
    if (
      value == null &&
      (partial ||
        key === "tree_support_branch_diameter" ||
        key === "support_interface_spacing" ||
        key === "support_threshold_angle")
    )
      continue;
    if (key === "enable_support" || restrictions.includes(key)) {
      if (value === (key === "enable_support" ? "0" : "1")) {
        term.className = desc.className = "warning";
      }
      if (value === "1") value = "Yes";
      if (value === "0") value = "No";
    }
    desc.textContent = value || "Unspecified";
    table.append(term, desc);
  }
}
const project = el("project");
const zone = el("dropzone");
project.onchange = () => reviewFiles(project.files);
zone.ondragover = (event) => {
  event.preventDefault();
  event.dataTransfer.dropEffect = "copy";
  zone.classList.add("dragging");
};
zone.ondragleave = (event) => {
  if (!zone.contains(event.relatedTarget)) zone.classList.remove("dragging");
};
zone.ondrop = (event) => {
  event.preventDefault();
  zone.classList.remove("dragging");
  reviewFiles(event.dataTransfer.files);
};

async function reviewFiles(files) {
  upload?.abort();
  upload = new AbortController();
  const { signal } = upload;
  const count = files.length;
  const file = files[0];
  // Allow choosing the same local file again after editing it in the slicer.
  project.value = "";
  project.removeAttribute("aria-invalid");
  el("report").hidden = true;
  el("fileError").textContent = "";
  el("fileStatus").textContent = file ? "Checking saved settings\u2026" : "";
  el("fileStatus").className = "small";
  if (!file) return;
  try {
    if (count !== 1) throw Error("Choose one 3MF file at a time.");
    if (!/\.3mf$/i.test(file.name)) throw Error("Choose a 3MF project file.");
    if (!file.size || file.size > 64 * 1024 * 1024)
      throw Error("Choose a 3MF up to 64 MiB.");
    const settings = await request("review", file, signal);
    if (signal.aborted) return;
    renderSettings(el("values"), settings);
    const overrides = el("overrides");
    overrides.replaceChildren();
    for (const row of settings.objects) {
      const title = document.createElement("h3");
      title.textContent =
        "Object " +
        row.object +
        (row.part != null ? " \u00b7 Part " + row.part : "") +
        " support overrides";
      const details = document.createElement("dl");
      renderSettings(details, row.values, true);
      overrides.append(title, details);
    }
    const match = settings.printer_settings_id === "Bambu Lab X2D 0.4 nozzle";
    const nozzle = settings.nozzle_diameter;
    const consistent =
      nozzle && nozzle.split(", ").every((value) => /^0\.40*$/.test(value));
    el("reviewNote").classList.toggle("warning", !match || !consistent);
    el("reviewNote").textContent = !match
      ? "Different or unknown source printer. Re-slice with the correct X2D preset and review any changed settings."
      : !consistent
        ? "The preset names the X2D 0.4 mm nozzle, but the saved diameters differ or are missing. Check both nozzles in the slicer."
        : "The source names the X2D 0.4 mm preset. Verify the installed hardware before slicing.";
    const defaults = !!el("values").querySelector("dt.warning");
    const scoped = !!overrides.querySelector("dt.warning");
    const note = el("supportNote");
    note.hidden = !defaults && !scoped;
    note.textContent = scoped
      ? "Highlighted object or part settings can limit support. Check the affected overhangs in the sliced preview."
      : "The project defaults can limit support. Check the sliced preview for any areas without overrides.";
    el("skip").hidden = settings.objects.length === 0;
    el("fileName").textContent = file.name;
    el("fileStatus").className = "sr";
    el("fileStatus").textContent =
      "Settings loaded for " +
      file.name +
      ". " +
      el("reviewNote").textContent +
      (note.hidden ? "" : " " + note.textContent);
    el("report").hidden = false;
  } catch (error) {
    if (signal.aborted) return;
    project.setAttribute("aria-invalid", "true");
    el("fileError").textContent = error.message;
    el("fileStatus").textContent = "";
  }
}
refresh();
