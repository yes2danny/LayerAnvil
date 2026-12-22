// Cell x grows counterclockwise when viewed from above. y is one 9 mm lift.
export const equal = ([x, y], [u, v]) => x === u && y === v;
export const adjacent = ([x, y], [u, v]) =>
  Math.abs(x - u) + Math.abs(y - v) === 1;
export const destination = (rows) => [0, rows - 1];
export const complete = (path, rows) => equal(path.at(-1), destination(rows));
export const directions = [
  [1, 0],
  [-1, 0],
  [0, 1],
  [0, -1],
];

export function extend(path, point, rows) {
  const [x, y] = point;
  if (!adjacent(path.at(-1), point) || x < 0 || x > 9 || y < 0 || y >= rows)
    return false;
  if (path.length > 1 && equal(path.at(-2), point)) {
    path.pop();
    return true;
  }
  if (complete(path, rows) || path.some((p) => equal(point, p))) return false;
  if (path.length === 1 && x !== 1) return false;
  if (equal(point, destination(rows)) && path.at(-1)[0] !== 1) return false;
  path.push(point);
  return true;
}

export function step(edges, point, [dx, dy]) {
  const target = [point[0] + dx, point[1] + dy];
  return edges.some(
    ([a, b]) =>
      (equal(a, point) && equal(b, target)) ||
      (equal(b, point) && equal(a, target)),
  )
    ? target
    : null;
}

// Search from the current pose, so hints work even down a blind alley.
export function hint(model, pose) {
  const seen = new Set([pose.join()]);
  const queue = [[pose, null]];
  while (queue.length) {
    const [p, first] = queue.shift();
    if (equal(p, destination(model.rows))) return first || [0, 1];
    for (const dir of directions) {
      const next = step(model.edges, p, dir);
      if (!next || seen.has(next.join())) continue;
      seen.add(next.join());
      queue.push([next, first || dir]);
    }
  }
}
export function action([dx, dy]) {
  if (dx) return dx > 0 ? "Counterclockwise 18°" : "Clockwise 18°";
  return dy > 0 ? "Lift 9 mm" : "Lower 9 mm";
}
export function moveCount(path) {
  let runs = 0,
    last = "";
  path.slice(1).forEach(([x, y], i) => {
    const dir = [x - path[i][0], y - path[i][1]].join();
    if (dir !== last) runs++;
    last = dir;
  });
  return runs;
}
export function motion(from, to) {
  if (from[2]) return "Lower to the entry stop";
  if (to[2]) return "Lift the lid clear";
  return action([to[0] - from[0], to[1] - from[1]]);
}

// Both the guide and the editable blueprint use the same unwrapped projection.
export function map(
  svg,
  rows,
  path,
  edges = [],
  cursor = path.at(-1),
  edit = false,
) {
  const xy = ([x, y]) => [30 + 48 * x, 30 + 48 * (rows - 1 - y)];
  const coords = (p) => xy(p).join(",");
  const line = edges
    .map(([a, b]) => "M" + coords(a) + "L" + coords(b))
    .join("");
  const points = path.map(coords).join(" ");
  const end = destination(rows);
  const dots = [];
  for (let y = rows - 1; y >= 0; y--)
    for (let x = 0; x < 10; x++) {
      const p = [x, y],
        [a, b] = xy(p);
      const start = x === 0 && y === 0,
        exit = equal(end, p);
      let allowed = false;
      if (edit) allowed = extend(path.slice(), p, rows);
      const r = start || exit ? 11 : allowed ? 8 : edit ? 4 : 2.7;
      dots.push(
        `<circle cx="${a}" cy="${b}" r="${r}" class="${start ? "start" : exit ? "exit" : allowed ? "choice" : "peg"}"/>`,
      );
      if (start || exit)
        dots.push(`<text x="${a}" y="${b + 4}">${start ? "S" : "E"}</text>`);
    }
  const [x, y] = xy(cursor);
  svg.setAttribute("viewBox", `0 0 492 ${12 + 48 * rows}`);
  svg.innerHTML = `<path class="tracks" d="${line}"/><polyline class="trail" points="${points}"/>${dots.join("")}<circle class="cursor" cx="${x}" cy="${y}" r="15"/>`;
}

// Find the shortest legal completion without touching the user's prefix.
export function finish(path, rows) {
  const visited = new Set(path.map((p) => p.join()));
  const queue = [path];
  while (queue.length) {
    const prefix = queue.shift();
    if (complete(prefix, rows)) return prefix;
    const [x, y] = prefix.at(-1);
    for (const [dx, dy] of directions) {
      const point = [x + dx, y + dy];
      if (visited.has(point.join())) continue;
      const candidate = prefix.slice();
      if (!extend(candidate, point, rows)) continue;
      visited.add(point.join());
      queue.push(candidate);
    }
  }
  return null;
}

export function editGrid(svg, pick, rows) {
  let last = null;
  // Interpolate between events to avoid skipped dots on fast swipes.
  function visit(e) {
    const pt = new DOMPoint(e.clientX, e.clientY).matrixTransform(
      svg.getScreenCTM().inverse(),
    );
    const start = last || pt;
    const count = Math.max(
      1,
      Math.ceil(Math.hypot(start.x - pt.x, start.y - pt.y) / 8),
    );
    for (let i = 1; i <= count; i++) {
      const x = (start.x + ((pt.x - start.x) * i) / count - 30) / 48;
      const y =
        rows() - 1 - (start.y + ((pt.y - start.y) * i) / count - 30) / 48;
      if (Math.hypot(x - Math.round(x), y - Math.round(y)) < 0.44)
        pick([Math.round(x), Math.round(y)]);
    }
    last = pt;
  }
  svg.onpointerdown = (e) => {
    svg.setPointerCapture(e.pointerId);
    last = null;
    visit(e);
  };
  svg.onpointermove = (e) => {
    if (last) visit(e);
  };
  svg.onlostpointercapture = () => (last = null);
}
