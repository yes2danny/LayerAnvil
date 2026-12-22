const $ = (id) => document.getElementById(id);
const canvas = document.querySelector("canvas");
const form = document.querySelector("form");
const gl = canvas.getContext("webgl", { antialias: true, alpha: true });
let mode = "parts",
  model,
  parts,
  zoom = 1,
  az = -1.26,
  tilt = 0.55,
  drag;
let program,
  kit,
  busy = false;
function bytes(encoded) {
  return Uint8Array.from(atob(encoded), (c) => c.charCodeAt(0));
}
function init() {
  program = gl.createProgram();
  function shader(type, source) {
    const s = gl.createShader(type);
    gl.shaderSource(s, source);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS))
      throw Error(gl.getShaderInfoLog(s));
    gl.attachShader(program, s);
  }
  shader(
    gl.VERTEX_SHADER,
    `
    attribute vec3 point, normal;
    uniform vec2 scale;
    uniform vec3 view, shift, tint;
    uniform float flip;
    varying vec3 color;
    vec3 rotate(vec3 p) {
      p.yz *= flip;
      float a=view.x-view.z, t=view.y;
      float h=cos(a)*p.x+sin(a)*p.y;
      return vec3(cos(a)*p.y-sin(a)*p.x, p.z*cos(t)-h*sin(t),p.z*sin(t)+h*cos(t));
    }
    void main(){
      vec3 p=rotate(point)+rotate(vec3(0.,0.,shift.z*flip));
      gl_Position=vec4((p.xy+shift.xy)*scale,-p.z/240.,1.);
      vec3 n=normalize(rotate(normal));
      vec3 light=normalize(vec3(-.62,.83,.5));
      float diffuse=max(0.,dot(n,light));
      float spec=pow(max(0.,dot(n,normalize(light+vec3(0.,0.,1.)))),25.);
      float rim=pow(1.-abs(n.z),3.);
      color=tint*(.46+.67*diffuse+.13*n.y)+vec3(.22*spec+.085*rim);
    }`,
  );
  shader(
    gl.FRAGMENT_SHADER,
    `
    precision mediump float;
    varying vec3 color;
    void main(){gl_FragColor=vec4(color,1.);}`,
  );
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS))
    throw Error(gl.getProgramInfoLog(program));
  gl.useProgram(program);
  gl.enable(gl.DEPTH_TEST);
  gl.enable(gl.CULL_FACE);
}
// STL stores one normal followed by three vertices per face.
function upload(data) {
  const src = new DataView(bytes(data).buffer),
    n = src.getUint32(80, true);
  const values = new Float32Array(n * 18);
  for (let i = 0; i < n; i++) {
    const start = 84 + i * 50;
    for (let v = 0; v < 3; v++)
      for (let k = 0; k < 3; k++) {
        const j = i * 18 + v * 6 + k;
        values[j] = src.getFloat32(start + 12 + v * 12 + k * 4, true);
        values[j + 3] = src.getFloat32(start + k * 4, true);
      }
  }
  const buffer = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
  gl.bufferData(gl.ARRAY_BUFFER, values, gl.STATIC_DRAW);
  return { buffer, count: 3 * n };
}
function draw() {
  if (!model) return;
  const path = model.path,
    at = Number($("step").value);
  const off = at === path.length;
  const [x, y] = path[Math.min(at, path.length - 1)];
  $("pose").textContent = off
    ? "Lift clear · open"
    : `Step ${at} / ${path.length}  ·  Tick ${x}  ·  Gap ${(y * 9 + 0.6).toFixed(1)} mm`;
  if (!gl || !parts) return;
  const dpi = Math.min(devicePixelRatio, 2);
  canvas.width = canvas.clientWidth * dpi;
  canvas.height = canvas.clientHeight * dpi;
  const w = canvas.width,
    h = canvas.height;
  gl.viewport(0, 0, w, h);
  gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
  const loc = (s) => gl.getUniformLocation(program, s);
  const split = mode === "parts",
    solve = mode === "solve";
  const height = model.report.height_mm;
  const lift = solve ? y * 9 + (off ? 19 : 0) : 0;
  const scale =
    Math.min(w / (split ? 178 : 115), h / (solve ? 220 : 147)) * 2 * zoom;
  gl.uniform2f(loc("scale"), scale / w, scale / h);
  for (let i = 0; i < 2; i++) {
    const { buffer, count } = parts[i];
    gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
    ["point", "normal"].forEach((name, k) => {
      const index = gl.getAttribLocation(program, name);
      gl.enableVertexAttribArray(index);
      gl.vertexAttribPointer(index, 3, gl.FLOAT, false, 24, k * 12);
    });
    gl.uniform1f(loc("flip"), i ? -1 : 1);
    gl.uniform3f(loc("view"), az, tilt, i && solve ? (x * Math.PI) / 10 : 0);
    gl.uniform3f(
      loc("shift"),
      split ? (i ? 39 : -39) : 0,
      solve ? 10 : 0,
      ((i ? 1 : -1) * (height + lift)) / 2,
    );
    gl.uniform3fv(loc("tint"), i ? [0.17, 0.79, 0.77] : [1, 0.65, 0.26]);
    gl.drawArrays(gl.TRIANGLES, 0, count);
  }
}
canvas.onpointerdown = (e) => {
  canvas.setPointerCapture(e.pointerId);
  drag = [e.clientX, e.clientY];
};
canvas.onlostpointercapture = () => (drag = null);
canvas.onpointermove = (e) => {
  if (!drag) return;
  az -= (e.clientX - drag[0]) * 0.009;
  tilt = Math.max(-1.56, Math.min(1.56, tilt + (e.clientY - drag[1]) * 0.009));
  drag = [e.clientX, e.clientY];
  draw();
};
canvas.onwheel = (e) => {
  e.preventDefault();
  zoom = Math.max(0.55, Math.min(3, zoom * Math.exp(-e.deltaY * 0.001)));
  draw();
};
$("reset").onclick = () => {
  zoom = 1;
  az = -1.26;
  tilt = 0.55;
  draw();
};
new ResizeObserver(draw).observe(canvas);
document.querySelectorAll("[data-mode]").forEach(
  (b) =>
    (b.onclick = () => {
      mode = b.dataset.mode;
      document
        .querySelectorAll("[data-mode]")
        .forEach((a) => a.setAttribute("aria-pressed", a === b));
      $("walk").hidden = mode !== "solve";
      draw();
    }),
);
$("prev").onclick = () => {
  $("step").stepDown();
  draw();
};
$("next").onclick = () => {
  $("step").stepUp();
  draw();
};
$("step").oninput = draw;

form.oninput = () => {
  $("gapLabel").value = Number($("gap").value).toFixed(2) + " mm";
  $("save").hidden = true;
  $("stats").textContent = "Generate to apply changes";
};
$("shuffle").onclick = () => {
  $("seed").value = Math.floor(Math.random() * 1e6);
  form.oninput();
  form.requestSubmit();
};
form.onsubmit = async (event) => {
  event.preventDefault();
  if (busy) return;
  busy = true;
  const input = {
    seed: Number($("seed").value),
    level: $("level").value,
    gap: Number($("gap").value),
  };
  for (const el of form.elements) el.disabled = true;
  $("save").hidden = true;
  $("status").hidden = false;
  $("status").textContent = "Building and checking pin travel…";
  try {
    const response = await fetch("/build", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(input),
    });
    if (!response.ok)
      throw Error("Generation failed. Check the terminal and try a new seed.");
    model = await response.json();
    $("step").value = 0;
    $("step").max = model.path.length;
    if (kit) URL.revokeObjectURL(kit);
    kit = URL.createObjectURL(
      new Blob([bytes(model.kit)], { type: "application/zip" }),
    );
    $("save").href = kit;
    $("save").download = `Orbit-${input.level}-${input.seed}-${input.gap}.zip`;
    $("save").hidden = false;
    $("stats").textContent =
      `Ø 66 × ${model.report.height_mm} mm  ·  ${model.report.moves} moves`;
    if (!gl) throw Error("WebGL unavailable. Your print kit is ready below.");
    if (!program) init();
    if (parts) parts.forEach((p) => gl.deleteBuffer(p.buffer));
    parts = [upload(model.core), upload(model.lid)];
    $("status").hidden = true;
    draw();
  } catch (error) {
    $("status").textContent = error.message;
  } finally {
    busy = false;
    for (const el of form.elements) el.disabled = false;
  }
};
form.requestSubmit();
