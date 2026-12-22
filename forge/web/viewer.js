// Orthographic view of the STL triangles. The printable lid is flipped back
// around X, then translated and rotated about the cup axis in millimetres.
const vertex = `
attribute vec3 point, normal, pigment;
uniform vec2 scale;
uniform vec3 view, shift;
uniform float flip;
varying vec3 n, p, paint;
vec3 rotate(vec3 v) {
  float a=view.x-view.z, t=view.y;
  float h=cos(a)*v.x+sin(a)*v.y;
  return vec3(cos(a)*v.y-sin(a)*v.x, v.z*cos(t)-h*sin(t),v.z*sin(t)+h*cos(t));
}
void main(){
  p=point;
  paint=pigment;
  vec3 signvec=vec3(1.,flip,flip);
  vec3 pos=rotate(point*signvec+vec3(0.,0.,shift.z));
  gl_Position=vec4((pos.xy+shift.xy)*scale,-pos.z/300.,1.);
  n=rotate(normal*signvec);
}`;
const fragment = `
precision highp float;
varying vec3 n, p, paint;
uniform float flip, radius, ghost, height, bore, style;
uniform vec3 tint;
void main(){
  if(style==3.){gl_FragColor=vec4(tint,1.);return;}
  float radial=length(p.xy);
  bool cap=flip<0.;
  bool pin=cap && radial<radius-3.5 && p.z>height-16.;
  if(ghost==1. && !pin)discard;
  if(ghost==2. && pin)discard;
  vec3 N=normalize(n);
  vec3 light=normalize(vec3(-.50,.86,.46));
  float key=max(0.,dot(N,light));
  float fill=max(0.,dot(N,normalize(vec3(.55,.22,.8))));
  float edge=pow(1.-max(0.,N.z),4.);
  float spec=pow(max(0.,dot(N,normalize(light+vec3(0.,0.,1.)))),28.);
  float ao=1.;
  if(style>0.){
    ao=.85+.15*smoothstep(0.,height*.32,p.z);
  } else if(cap){
    if(p.z<1.)ao-=.45*smoothstep(.02,.58,p.z);
    else ao-=.21*smoothstep(0.,.86,radius-radial);
  } else {
    float d=radius-3.5-radial;
    if (radial<bore+.15 && p.z>1.)ao-=.54*smoothstep(3.,27.,height-p.z);
    else if (p.z>7.22)ao-=.40*smoothstep(0.,3.,d)*smoothstep(bore+.15,bore+1.,radial);
    else ao-=.22*smoothstep(.1,1.,radius-radial);
  }
  vec3 albedo=style==4.?paint:tint;
  if(style==2.)albedo=mix(tint,vec3(.98,.83,.54),smoothstep(bore,height,p.z));
  vec3 col=albedo*(.43+.53*key+.23*fill+.08*N.y)*ao;
  col+=vec3(.107*spec+.08*edge+.03*key);
  if(ghost==1.)col=vec3(.95,.09,.02)*(.85+.24*key);
  float grain=fract(sin(dot(gl_FragCoord.xy,vec2(12.9898,78.233)))*43758.545);
  gl_FragColor=vec4(col+(grain-.5)*.019,ghost==2.? .16 : 1.);
}`;

function program(gl) {
  const result = gl.createProgram();
  for (const [type, code] of [
    [gl.VERTEX_SHADER, vertex],
    [gl.FRAGMENT_SHADER, fragment],
  ]) {
    const s = gl.createShader(type);
    gl.shaderSource(s, code);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS))
      throw Error(gl.getShaderInfoLog(s));
    gl.attachShader(result, s);
  }
  gl.linkProgram(result);
  if (!gl.getProgramParameter(result, gl.LINK_STATUS))
    throw Error(gl.getProgramInfoLog(result));
  gl.useProgram(result);
  return result;
}

function upload(gl, data, surface, highlight) {
  const src = new DataView(
    Uint8Array.from(atob(data), (c) => c.charCodeAt(0)).buffer,
  );
  const count = src.getUint32(80, true) * 3;
  const attrs = surface
    ? Uint8Array.from(atob(surface), (c) => c.charCodeAt(0))
    : null;
  const mask = highlight ? atob(highlight) : null;
  const stride = attrs || mask ? 9 : 6;
  const values = new Float32Array(count * stride);
  for (let j = 0; j < count; j++) {
    const face = Math.floor(j / 3);
    const start = 84 + face * 50;
    for (let k = 0; k < 3; k++) {
      values[j * stride + k] = src.getFloat32(
        start + 12 + (j % 3) * 12 + k * 4,
        true,
      );
      values[j * stride + k + 3] = attrs
        ? (attrs[j * 6 + k] - 128) / 127
        : src.getFloat32(start + k * 4, true);
      if (attrs) values[j * stride + k + 6] = attrs[j * 6 + k + 3] / 255;
    }
    if (mask) {
      const marked = mask.charCodeAt(face >> 3) & (1 << (face & 7));
      values.set(marked ? [1, 0.44, 0.08] : [0.65, 0.79, 0.83], j * stride + 6);
    }
  }
  const buffer = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
  gl.bufferData(gl.ARRAY_BUFFER, values, gl.STATIC_DRAW);
  return { buffer, count };
}

const clamp = (x, low, high) => Math.max(low, Math.min(high, x));
export class Viewer {
  constructor(canvas, shadows) {
    this.canvas = canvas;
    this.shadows = shadows;
    this.gl = canvas.getContext("webgl", { antialias: true, alpha: true });
    this.reset();
    const points = new Map();
    const distance = ([a, b]) => Math.hypot(a.x - b.x, a.y - b.y);
    let tap, frame;
    const redraw = () => {
      if (frame !== undefined) return;
      frame = requestAnimationFrame(() => {
        frame = undefined;
        this.draw();
      });
    };
    const release = (e) => {
      if (!points.delete(e.pointerId)) return;
      tap = null;
    };
    canvas.onpointerdown = (e) => {
      canvas.setPointerCapture(e.pointerId);
      points.set(e.pointerId, { x: e.clientX, y: e.clientY });
      tap = points.size === 1 ? points.get(e.pointerId) : null;
    };
    canvas.onpointermove = (e) => {
      const prev = points.get(e.pointerId);
      if (!prev) return;
      const current = { x: e.clientX, y: e.clientY };
      if (points.size === 1) {
        if (tap && distance([tap, current]) > 4) tap = null;
        points.set(e.pointerId, current);
        this.az -= (current.x - prev.x) * 0.009;
        this.tilt = clamp(this.tilt + (current.y - prev.y) * 0.009, -1.57, 1.57);
      } else {
        // A pinch changes only the camera. Track all fingers so a lift
        // can resume rotation without jumping or picking a shape.
        const before = distance(points.values());
        points.set(e.pointerId, current);
        const after = distance(points.values());
        if (before < 1 || after < 1 || before === after) return;
        this.zoom = clamp(this.zoom * (after / before), 0.45, 3);
      }
      redraw();
    };
    canvas.onpointercancel = canvas.onlostpointercapture = release;
    canvas.onpointerup = (e) => {
      const start = tap;
      release(e);
      if (
        !start ||
        !this.gl ||
        !this.onSelect ||
        this.model?.report.kind !== "builder" ||
        Math.hypot(e.clientX - start.x, e.clientY - start.y) > 4
      )
        return;
      const gl = this.gl,
        r = canvas.getBoundingClientRect(),
        pixel = new Uint8Array(4);
      // Render a temporary layer-index buffer using the exact current camera.
      this.draw({ picking: true });
      gl.readPixels(
        Math.floor(((e.clientX - r.left) * canvas.width) / r.width),
        Math.floor(((r.bottom - e.clientY) * canvas.height) / r.height),
        1,
        1,
        gl.RGBA,
        gl.UNSIGNED_BYTE,
        pixel,
      );
      this.draw({ picking: false });
      if (pixel[0] && pixel[3] === 255) this.onSelect(pixel[0] - 1);
    };
    canvas.onwheel = (e) => {
      e.preventDefault();
      this.magnify(Math.exp(-e.deltaY * 0.001));
    };
    new ResizeObserver(() => this.draw()).observe(canvas);
    canvas.onwebglcontextlost = (e) => e.preventDefault();
    canvas.onwebglcontextrestored = () => {
      this.parts = null;
      this.locations = null;
      if (this.model) this.load(this.model);
    };
  }
  magnify(factor) {
    this.zoom = clamp(this.zoom * factor, 0.45, 3);
    this.draw();
  }
  reset(top = false) {
    this.zoom = 1;
    if (this.model?.model) {
      const kind = this.model.report.kind;
      const flat =
        ["keychain", "relief"].includes(kind) ||
        (kind === "product" &&
          !["figure", "standee"].includes(this.model.report.product));
      this.az = -Math.PI / 2 + (top ? 0 : flat ? 0.16 : 0.42);
      this.tilt = top
        ? Math.PI / 2
        : flat
          ? 1.0
          : this.model.surface
            ? 0.18
            : 0.32;
      if (this.model.surface && !top) {
        this.zoom = 1.16;
        this.az = -Math.PI / 2 + 0.3;
      }
      this.draw();
      return;
    }
    this.az = top ? 0 : -0.51;
    this.tilt = top ? 1.57 : 0.53;
    this.draw();
  }
  load(data) {
    const gl = this.gl;
    if (!gl) return false;
    if (!this.locations) {
      const prog = program(gl);
      this.locations = Object.fromEntries(
        [
          "style",
          "tint",
          "scale",
          "shift",
          "view",
          "flip",
          "ghost",
          "height",
          "radius",
          "bore",
        ].map((name) => [name, gl.getUniformLocation(prog, name)]),
      );
      this.pigment = gl.getAttribLocation(prog, "pigment");
      this.attrs = ["point", "normal"].map((n) =>
        gl.getAttribLocation(prog, n),
      );
      gl.enable(gl.DEPTH_TEST);
      gl.enable(gl.CULL_FACE);
      gl.blendFuncSeparate(
        gl.SRC_ALPHA,
        gl.ONE_MINUS_SRC_ALPHA,
        gl.ONE,
        gl.ONE_MINUS_SRC_ALPHA,
      );
    }
    this.parts?.forEach((p) => gl.deleteBuffer(p.buffer));
    this.parts = data.model
      ? [upload(gl, data.model, data.surface, data.highlight)]
      : [upload(gl, data.core), upload(gl, data.lid)];
    this.model = data;
    this.draw();
    return true;
  }
  draw(options = {}) {
    Object.assign(this, options);
    if (!this.parts) return;
    const {
      gl,
      canvas,
      model,
      locations: u,
      az,
      tilt,
      zoom,
      split = true,
      ghost = false,
      tick = 0,
      lift = 0,
    } = this;
    const { height_mm: H, diameter_mm: D } = model.report;
    const dpi = Math.min(devicePixelRatio, 2),
      w = Math.round(canvas.clientWidth * dpi),
      h = Math.round(canvas.clientHeight * dpi);
    if (!w || !h) return;
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }
    gl.viewport(0, 0, w, h);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    if (model.model) return this.drawSingle(w, h, dpi);
    gl.disableVertexAttribArray(this.pigment);
    gl.uniform1f(u.style, 0);
    const offset = split ? D * 0.61 : 0;
    const extent = H + (split ? 0 : lift);
    const px =
      Math.min(
        w / ((D + offset * 2) * 1.22),
        h / (Math.hypot(extent, D) * 1.32),
      ) * zoom;
    gl.uniform2f(u.scale, (2 * px) / w, (2 * px) / h);
    gl.uniform1f(u.radius, D / 2);
    gl.uniform1f(u.bore, D / 2 - 9);
    gl.uniform1f(u.height, H);
    for (let i = 0; i < 2; i++) {
      const { buffer, count } = this.parts[i];
      gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
      this.attrs.forEach((idx, k) => {
        gl.enableVertexAttribArray(idx);
        gl.vertexAttribPointer(idx, 3, gl.FLOAT, false, 24, k * 12);
      });
      const sign = i ? 1 : -1;
      gl.uniform1f(u.flip, -sign);
      // In X-ray, orbit with the pin. The red leading pin stays in view.
      const spin = split ? 0 : (tick * Math.PI) / 10;
      gl.uniform3f(u.view, az + (ghost ? spin : 0), tilt, i ? spin : 0);
      gl.uniform3f(u.shift, sign * offset, 0, (sign * extent) / 2);
      gl.uniform3fv(u.tint, i ? [0.094, 0.462, 0.474] : [1.0, 0.532, 0.18]);
      gl.uniform1f(u.ghost, 0);
      if (i && ghost && !split) {
        gl.uniform1f(u.ghost, 1);
        gl.drawArrays(gl.TRIANGLES, 0, count);
        gl.enable(gl.BLEND);
        gl.uniform1f(u.ghost, 2);
      }
      gl.drawArrays(gl.TRIANGLES, 0, count);
      gl.disable(gl.BLEND);
      const shadow = this.shadows[i];
      shadow.hidden = !!(i && !split) || tilt < 0.08;
      const unit = px / dpi;
      const z = extent / 2 - (i ? 7.8 : 0);
      Object.assign(shadow.style, {
        left: `calc(50% + ${sign * offset * unit}px)`,
        top: `calc(50% + ${z * Math.cos(tilt) * unit}px)`,
        width: D * unit * 1.13 + "px",
        height: D * unit * Math.max(0.19, Math.sin(tilt)) + "px",
      });
    }
  }

  drawSingle(w, h, dpi) {
    const { gl, model, zoom, az, tilt, locations: u } = this;
    const [x, y, z] = model.report.dimensions;
    const px =
      zoom *
      Math.min(w / (Math.max(x, y) * 1.34), h / (Math.hypot(z, y) * 1.37));
    gl.uniform2f(u.scale, (2 * px) / w, (2 * px) / h);
    gl.uniform1f(
      u.style,
      this.picking
        ? 3
        : model.highlight || (model.surface && !this.mono)
          ? 4
          : model.report.kind === "relief" && !this.mono
            ? 2
            : 1,
    );
    gl.uniform1f(u.bore, model.base || 0);
    gl.uniform1f(u.height, z);
    gl.uniform1f(u.radius, 0);
    gl.uniform1f(u.flip, 1);
    gl.uniform1f(u.ghost, 0);
    gl.uniform3f(u.view, az, tilt, 0);
    gl.uniform3f(u.shift, 0, 0, -z / 2);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.parts[0].buffer);
    if (model.surface || model.highlight) {
      gl.enableVertexAttribArray(this.pigment);
      gl.vertexAttribPointer(this.pigment, 3, gl.FLOAT, false, 36, 24);
    } else gl.disableVertexAttribArray(this.pigment);
    this.attrs.forEach((idx, k) => {
      gl.enableVertexAttribArray(idx);
      gl.vertexAttribPointer(
        idx,
        3,
        gl.FLOAT,
        false,
        model.surface || model.highlight ? 36 : 24,
        k * 12,
      );
    });
    let first = 0;
    for (const [end, value, layer] of model.colors) {
      const tint = this.mono ? "#ccd6db" : value;
      if (this.picking) gl.uniform3f(u.tint, (layer + 1) / 255, 0, 0);
      else
        gl.uniform3fv(
          u.tint,
          [1, 3, 5].map((i) => parseInt(tint.slice(i, i + 2), 16) / 255),
        );
      gl.drawArrays(gl.TRIANGLES, first * 3, (end - first) * 3);
      first = end;
    }
    const shadow = this.shadows[0],
      unit = px / dpi;
    shadow.hidden =
      tilt < 0.08 ||
      (model.report.kind === "product" &&
        !["standee", "figure"].includes(model.report.product)) ||
      model.report.kind === "keychain" ||
      model.report.kind === "relief";
    Object.assign(shadow.style, {
      left: "50%",
      top: "calc(50% + " + (z / 2) * Math.cos(tilt) * unit + "px)",
      width: x * unit * 1.1 + "px",
      height: y * unit * Math.max(0.22, Math.sin(tilt)) + "px",
    });
  }
}
