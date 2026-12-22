"""A self-contained printable route card. No JavaScript or online resources."""

from itertools import pairwise

from .maze import ANGLE, PITCH, runs


def card(project, maze):
    def point(cell):
        x, y = cell
        return f"{54 + 62 * x},{46 + 52 * (maze.rows - y - 1)}"

    def lines(edges):
        return " ".join(f"M{point(a)} L{point(b)}" for a, b in edges)

    h = maze.rows * 52 + 50
    labels = "".join(f'<text x="{54 + 62 * x}" y="19">{x}</text>' for x in range(10))
    for y in range(maze.rows):
        labels += f'<text x="660" y="{50 + 52 * (maze.rows - 1 - y)}">{y * PITCH + 0.6:.1f}</text>'
    svg = f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 700 {h}" role="img" aria-label="Maze unwrapped from the home mark">
    <g fill="#53616a" font-size="14" text-anchor="middle">{labels}</g>
    <g fill="none" stroke-linecap="round" stroke-linejoin="round">
    <path d="{lines(maze.edges)}" stroke="#cbd2d5" stroke-width="13"/>
    <path d="{lines(pairwise(maze.path))}" stroke="#06736b" stroke-width="6"/></g>
    <circle cx="54" cy="46" r="10" fill="#06736b"/>
    <rect x="45" y="{37 + 52 * (maze.rows - 1)}" width="18" height="18" rx="2" fill="#bf5118"/>
    </svg>"""

    def table(cells, heading):
        rows = []
        pos = 0
        for i, (dx, dy, n) in enumerate(runs(cells), 1):
            pos += n
            x, y = cells[pos]
            action = (
                ("CCW" if dx > 0 else "CW") + f" {ANGLE * n}°"
                if dx
                else ("Lift" if dy > 0 else "Lower") + f" {n * PITCH} mm"
            )
            rows.append(
                f"<tr><td>{i}</td><td>{action}</td><td>{x}</td><td>{y * PITCH + 0.6:.1f}</td></tr>"
            )
        return f"<section><h2>{heading}</h2><table><tr><th>#</th><th>Lid motion</th><th>Tick</th><th>Gap</th></tr>{''.join(rows)}</table></section>"

    return f"""<!doctype html><html lang="en"><meta charset="utf-8"><title>Orbit • {project.code} • Spoiler</title>
    <style>
    @page{{margin:10mm}}body{{color:#15272a;font:15px/1.4 system-ui;margin:2em auto;padding:0 10px;max-width:760px}}
    h1,h2,p{{margin:.4em 0}}h1{{font-size:1.65em}}h2{{font-size:1.25em;color:#06736b}}svg{{width:100%;max-height:330px}}
    main{{display:grid;grid-template-columns:repeat(2,1fr);gap:5%}}table{{border-collapse:collapse;width:100%;font-variant-numeric:tabular-nums}}
    td,th{{text-align:left;padding:.18em;border-bottom:1px solid #ccd4d4}}tr{{break-inside:avoid}}
    @media screen and (max-width:540px){{main{{display:block}}}}
    @media print{{body{{margin:0;font-size:9pt}}svg{{max-height:62mm}}td,th{{padding:.08em}}}}
    </style>
    <h1>Orbit &nbsp; / &nbsp; {project.code} &nbsp; · &nbsp; Spoiler</h1>
    <p>Seed {project.seed} · {project.level} · Ø{project.diameter} mm · {project.gap:g} mm clearance · {len(runs(maze.path))} moves</p>
    <p>Hold the base still and look down on the lid. Right on this map means counterclockwise (CCW). Left means clockwise (CW). Tick 0 is the wide groove. The gap above the foot is in mm.</p>
    {svg}
    <p>To lock, align the marks and lower to the first stop (green circle). To open, start at the orange square and lift clear after the last turn.</p>
    <main>{table(maze.path[::-1], "Lock ↓")}{table(maze.path, "Open ↑")}</main>
    <p>LayerAnvil by yes2danny · github.com/yes2danny/LayerAnvil · CC BY-NC-SA 4.0</p></html>"""
