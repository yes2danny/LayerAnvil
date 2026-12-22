const el = (id) => document.getElementById(id);
const companion = "http://127.0.0.1:18483/model-sources?tab=makerworld";
let ready = false;
let selected = null;
let revision = 0;
let upload = 0;

async function request(route, data) {
  const binary = data instanceof File;
  const response = await fetch("/discover/" + route, {
    method: "POST",
    headers: {
      "Content-Type": binary ? "application/octet-stream" : "application/json",
    },
    body: binary ? data : JSON.stringify(data),
  });
  if (!response.ok) {
    throw Error(
      response.status === 400
        ? await response.text()
        : "Restart the local studio and try again.",
    );
  }
  return response.json();
}

function updateLinks() {
  const button = el("send");
  el("choice").hidden = !selected;
  el("unavailable").hidden = ready;
  button.hidden = !ready || !selected;
  button.removeAttribute("href");
  el("source").removeAttribute("href");
  if (!selected) return;
  const { model, profile } = selected;
  el("chosen").textContent =
    "Model " + model + (profile ? " \u00b7 Profile " + profile : "");
  el("explain").textContent = profile
    ? "Bambuddy will check the selected profile when you choose Resolve."
    : "This link has no profile number. Choose the intended profile in Bambuddy after resolving.";
  el("source").href =
    "https://makerworld.com/en/models/" +
    model +
    (profile ? "#profileId-" + profile : "");
  if (ready)
    button.href =
      companion + "#layeranvil=" + model + (profile ? "." + profile : "");
}

async function refresh() {
  el("refresh").disabled = true;
  try {
    const state = await request("status", {});
    ready = state.ready;
    const names = state.presets.length
      ? state.presets
      : ["No standard X2D presets found at the default Windows location."];
    el("presets").replaceChildren(
      ...names.map((name) => {
        const li = document.createElement("li");
        li.textContent = name;
        return li;
      }),
    );
  } catch {
    ready = false;
    el("presets").textContent = "Could not check this PC.";
  }
  el("buddyStatus").textContent = ready
    ? "Bambuddy is ready"
    : "Bambuddy is offline";
  el("openCompanion").hidden = !ready;
  el("hint").textContent = ready
    ? "First visit? Open Bambuddy, finish local setup and sign in. Then return here and choose Review in Bambuddy."
    : "Start the LayerAnvil companion on this PC to review links. Local 3MF checks still work.";
  updateLinks();
  el("refresh").disabled = false;
}
el("refresh").onclick = refresh;
el("link").oninput = () => {
  revision++;
  selected = null;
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
    selected = result;
  } catch (error) {
    if (current !== revision) return;
    selected = null;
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
  tree_support_branch_diameter: "Branch diameter (mm)",
  support_interface_spacing: "Contact spacing (mm)",
  support_threshold_angle: "Threshold angle (degrees)",
};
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
    if (key === "enable_support" || key === "support_remove_small_overhang") {
      if (value === "1") value = "Yes";
      if (value === "0") value = "No";
    }
    desc.textContent = value || "Unspecified";
    table.append(term, desc);
  }
}
el("project").onchange = async () => {
  const current = ++upload;
  const file = el("project").files[0];
  el("report").hidden = true;
  el("fileError").textContent = "";
  if (!file) return;
  try {
    if (!file.size || file.size > 64 * 1024 * 1024)
      throw Error("Choose a 3MF up to 64 MiB.");
    const settings = await request("review", file);
    if (current !== upload) return;
    renderSettings(el("values"), settings);
    const overrides = el("overrides");
    overrides.replaceChildren();
    for (const row of settings.objects) {
      const title = document.createElement("h3");
      title.textContent = "Object " + row.object + " support overrides";
      const details = document.createElement("dl");
      renderSettings(details, row.values, true);
      overrides.append(title, details);
    }
    const match = settings.printer_settings_id === "Bambu Lab X2D 0.4 nozzle";
    el("reviewNote").textContent = match
      ? "The source names the X2D 0.4 mm preset. Verify the installed hardware before slicing."
      : "Different or unknown source printer. Re-slice with the correct X2D preset and review any changed settings.";
    el("fileName").textContent = file.name;
    el("report").hidden = false;
  } catch (error) {
    if (current === upload) el("fileError").textContent = error.message;
  }
};
refresh();
