// Orthographic view of the STL triangles. The printable lid is flipped back
// around X, then translated and rotated about the cup axis in millimetres.
const vertex = `
attribute vec3 point, normal;
uniform vec2 scale;
uniform vec3 view, shift;
uniform float flip;
varying vec3 n, p;
vec3 rotate(vec3 v) {
  float a=view.x-view.z, t=view.y;
  float h=cos(a)*v.x+sin(a)*v.y;
  return vec3(cos(a)*v.y-sin(a)*v.x, v.z*cos(t)-h*sin(t),v.z*sin(t)+h*cos(t));
}
void main(){
  p=point;
  vec3 signvec=vec3(1.,flip,flip);
  vec3 pos=rotate(point*signvec+vec3(0.,0.,shift.z));
  gl_Position=vec4((pos.xy+shift.xy)*scale,-pos.z/300.,1.);
  n=rotate(normal*signvec);
}`;
const fragment = `
precision highp float;
varying vec3 n, p;
uniform float flip, radius, ghost, height, bore;
uniform vec3 tint;
void main(){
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
  if(cap){
    if(p.z<1.)ao-=.45*smoothstep(.02,.58,p.z);
    else ao-=.21*smoothstep(0.,.86,radius-radial);
  } else {
    float d=radius-3.5-radial;
    if (radial<bore+.15 && p.z>1.)ao-=.54*smoothstep(3.,27.,height-p.z);
    else if (p.z>7.22)ao-=.40*smoothstep(0.,3.,d)*smoothstep(bore+.15,bore+1.,radial);
    else ao-=.22*smoothstep(.1,1.,radius-radial);
  }
  vec3 col=tint*(.43+.53*key+.23*fill+.08*N.y)*ao;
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

function upload(gl, data) {
  const src = new DataView(
    Uint8Array.from(atob(data), (c) => c.charCodeAt(0)).buffer,
  );
  const count = src.getUint32(80, true) * 3;
  const values = new Float32Array(count * 6);
  for (let j = 0; j < count; j++) {
    const start = 84 + Math.floor(j / 3) * 50;
    for (let k = 0; k < 3; k++) {
      values[j * 6 + k] = src.getFloat32(
        start + 12 + (j % 3) * 12 + k * 4,
        true,
      );
      values[j * 6 + k + 3] = src.getFloat32(start + k * 4, true);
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
    let drag;
    canvas.onpointerdown = (e) => {
      canvas.setPointerCapture(e.pointerId);
      drag = [e.clientX, e.clientY];
    };
    canvas.onlostpointercapture = () => (drag = null);
    canvas.onpointermove = (e) => {
      if (!drag) return;
      this.az -= (e.clientX - drag[0]) * 0.009;
      this.tilt = clamp(this.tilt + (e.clientY - drag[1]) * 0.009, -1.57, 1.57);
      drag = [e.clientX, e.clientY];
      this.draw();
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
    this.parts = [upload(gl, data.core), upload(gl, data.lid)];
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
}
