import { Viewer } from "./viewer.js";

// Reuse one WebGL context, even if a designer opens many different models.
let editor;
export function openCuts(project, title) {
  editor ??= setupCuts();
  editor(structuredClone(project), title);
}

function setupCuts() {
  const dialog = document.createElement("dialog");
  dialog.id = "cutDialog";
  dialog.setAttribute("aria-labelledby", "cutTitle");
  dialog.innerHTML = `
    <div class="cut-head row">
      <div><h2 id="cutTitle">Split &amp; flatten</h2><div id="cutName"></div></div>
      <button id="cutClose" aria-label="Close cutting tool" autofocus>×</button>
    </div>
    <div class="cut-grid">
      <div class="cut-display">
        <div class="cut-stage">
          <div class="shadow" hidden></div>
          <canvas aria-label="Cut preview. Drag to rotate and scroll to zoom."></canvas>
          <span id="cutStatus" role="status" hidden></span>
        </div>
        <div class="row cut-tools">
          <div role="group" aria-label="Preview orientation">
            <button data-view="cut">Cut view</button>
            <button data-view="bed">Bed view</button>
          </div>
          <button id="cutFit">Fit view</button>
        </div>
      </div>
      <div class="cut-controls">
        <div class="cut-switch" role="group" aria-label="Operation">
          <button data-mode="split">Split in two</button>
          <button data-mode="base">Flat base</button>
        </div>
        <p id="cutHelp"></p>
        <div class="cut-switch" role="group" aria-label="Cut across">
          <button data-axis="x">X</button>
          <button data-axis="y">Y</button>
          <button data-axis="z">Z</button>
        </div>
        <div class="row cut-input">
          <label for="cutMM" id="cutMeasure"></label>
          <input type="number" id="cutMM" step="0.01" required />
        </div>
        <input type="range" id="cutRange" step="0.01" aria-labelledby="cutMeasure" />
        <div class="row cut-ends"><span id="cutStart"></span>
          <button class="link" id="cutCenter">Center</button><span id="cutEnd"></span>
        </div>
        <div id="cutParts" aria-live="polite"></div>
        <div id="cutIssue" role="alert" hidden></div>
        <button class="wide primary" id="cutDownload" disabled>Download STLs · ZIP ↓</button>
        <p class="cut-note">Each STL sits cut face down. Import separately in your slicer.
          Colors are for preview only. Your design stays unchanged.</p>
      </div>
    </div>`;
  document.body.append(dialog);
  // Keep underlying shape-editor shortcuts and file drops out of the dialog.
  dialog.onkeydown = (event) => event.stopPropagation();
  dialog.ondragover = dialog.ondrop = (event) => {
    event.preventDefault();
    event.stopPropagation();
  };
  const get = (id) => dialog.querySelector("#" + id);
  const canvas = dialog.querySelector("canvas");
  const viewer = new Viewer(canvas, [dialog.querySelector(".shadow")]);
  const range = get("cutRange"),
    mm = get("cutMM"),
    save = get("cutDownload");
  const keys = ["mode", "axis", "view"];
  let request, controller, timer, span, fit, ready;

  function message(id, text = "") {
    get(id).hidden = !text;
    get(id).textContent = text;
  }

  function frame() {
    if (!viewer.model) return;
    const [x, y, z] = viewer.model.report.dimensions;
    const w = canvas.clientWidth,
      h = canvas.clientHeight;
    const side = request.axis === "y" && request.view === "cut";
    const az = side ? -0.32 : -1.23;
    const tilt = z < Math.max(x, y) * 0.24 ? 0.84 : 0.36;
    const width = y * Math.cos(az) - x * Math.sin(az);
    const height =
      z * Math.cos(tilt) +
      (x * Math.cos(az) - y * Math.sin(az)) * Math.sin(tilt);
    const scale = Math.min(
      w / (Math.max(x, y) * 1.34),
      h / (Math.hypot(z, y) * 1.37),
    );
    const zoom = Math.min(3, (0.88 * Math.min(w / width, h / height)) / scale);
    viewer.draw({ az, tilt, zoom });
  }

  function cancel() {
    clearTimeout(timer);
    controller?.abort();
    ready = false;
    save.disabled = true;
  }

  function options() {
    const split = request.mode === "split";
    const from = { x: "left", y: "front", z: "bottom" }[request.axis];
    for (const key of keys)
      for (const b of dialog.querySelectorAll("[data-" + key + "]"))
        b.setAttribute("aria-pressed", request[key] === b.dataset[key]);
    get("cutMeasure").textContent = from
      ? "From " + from + " · mm"
      : "Choosing axis…";
    get("cutHelp").textContent =
      request.view === "bed"
        ? "Preview the print orientation. Each file is centered on its own bed."
        : split
          ? "Cut into two closed parts. The gap in the preview shows the seam."
          : "Trim away the gray side. The new flat face becomes the base.";
    save.textContent = split
      ? "Download two STLs · ZIP ↓"
      : "Download STL · ZIP ↓";
  }

  function show(data) {
    span = data.span;
    request.axis = data.axis;
    request.distance = data.distance;
    options();
    for (const field of [range, mm]) {
      field.min = data.minimum;
      field.max = data.maximum;
      field.value = data.distance;
      field.disabled = false;
    }
    get("cutCenter").disabled = false;
    get("cutStart").textContent = data.minimum;
    get("cutEnd").textContent = data.maximum;
    const visible = viewer.load(data.scene);
    if (visible && fit) frame();
    fit = false;
    message(
      "cutStatus",
      visible ? "" : "WebGL unavailable. Check dimensions below.",
    );
    for (const [i, part] of data.parts.entries()) {
      const block = document.createElement("div");
      const label = document.createElement("strong");
      label.textContent = request.mode === "base" ? "Keep" : i ? "B" : "A";
      const detail = document.createElement("span");
      detail.textContent = part.dimensions.join(" × ") + " mm";
      const note = document.createElement("small");
      note.textContent =
        part.contact_mm2.toLocaleString(undefined, {
          maximumFractionDigits: 2,
        }) + " mm² bed contact";
      detail.append(note);
      block.append(label, detail);
      get("cutParts").append(block);
    }
    message("cutIssue", data.issue);
    ready = !data.issue;
    save.disabled = !ready;
    dialog.removeAttribute("aria-busy");
  }

  async function send(exporting) {
    const token = new AbortController();
    controller = token;
    try {
      const body = JSON.stringify(request);
      if (new Blob([body]).size > 12000000)
        throw Error("Cut project exceeds 12 MB.");
      const response = await fetch(exporting ? "/cut-export" : "/cut-preview", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body,
        signal: token.signal,
      });
      if (!response.ok) throw Error((await response.text()).slice(0, 250));
      const result = exporting ? await response.blob() : await response.json();
      if (token.signal.aborted) return;
      if (!exporting) return show(result);
      const link = document.createElement("a");
      link.href = URL.createObjectURL(result);
      link.download = "LayerAnvil-" + request.mode + "-" + request.axis + ".zip";
      link.click();
      setTimeout(() => URL.revokeObjectURL(link.href), 30000);
      message("cutStatus");
    } catch (error) {
      if (token.signal.aborted) return;
      message("cutStatus");
      message("cutIssue", error.message);
      dialog.removeAttribute("aria-busy");
      if (!exporting) canvas.hidden = true;
    } finally {
      if (exporting && !token.signal.aborted) save.disabled = !ready;
    }
  }

  function preview(delay = 0) {
    cancel();
    canvas.hidden = false;
    get("cutParts").replaceChildren();
    message("cutIssue");
    dialog.setAttribute("aria-busy", "true");
    message("cutStatus", "Checking cut…");
    timer = setTimeout(() => send(false), delay);
  }

  function newPlane() {
    fit = true;
    delete request.distance;
    range.disabled = mm.disabled = get("cutCenter").disabled = true;
    get("cutStart").textContent = get("cutEnd").textContent = mm.value = "";
    options();
    preview();
  }

  for (const key of keys)
    for (const b of dialog.querySelectorAll("[data-" + key + "]")) {
      b.onclick = () => {
        if (request[key] === b.dataset[key]) return;
        request[key] = b.dataset[key];
        if (key === "view") {
          fit = true;
          options();
          preview();
        } else {
          if (key === "mode")
            request.axis = request.mode === "base" ? "z" : "auto";
          newPlane();
        }
      };
    }
  get("cutCenter").onclick = () => {
    range.value = (span / 2).toFixed(2);
    range.oninput();
  };
  range.oninput = () => {
    mm.value = range.value;
    mm.oninput();
  };
  mm.oninput = () => {
    if (!mm.validity.valid) {
      cancel();
      message("cutStatus");
      message(
        "cutIssue",
        "Enter " + mm.min + "–" + mm.max + " mm in 0.01 mm steps.",
      );
      dialog.removeAttribute("aria-busy");
      return;
    }
    range.value = mm.value;
    request.distance = mm.valueAsNumber;
    preview(220);
  };
  save.onclick = () => {
    if (!ready || save.disabled) return;
    save.disabled = true;
    message("cutIssue");
    message("cutStatus", "Preparing ZIP…");
    send(true);
  };
  get("cutFit").onclick = frame;
  get("cutClose").onclick = () => dialog.close();
  dialog.onclose = () => {
    cancel();
    request = null;
    viewer.model = null;
    viewer.parts?.forEach((p) => viewer.gl.deleteBuffer(p.buffer));
    viewer.parts = null;
  };
  return (project, title) => {
    request = { project, mode: "split", axis: "auto", view: "cut" };
    get("cutName").textContent = title || "Current model";
    dialog.showModal();
    dialog.scrollTop = 0;
    newPlane();
  };
}
