//! Printable, offline solution card plus the companion plain-text guide.
use std::fmt::Write;

use super::maze::{runs, Cell, Edge, Maze, ANGLE, PITCH};
use super::Project;

struct Motion {
    index: usize,
    description: String,
    short: String,
    tick: i32,
    gap: f64,
}

fn gap(row: i32) -> f64 {
    (row * PITCH) as f64 + 0.6
}

fn motions(cells: &[Cell]) -> impl Iterator<Item = Motion> + '_ {
    let mut pos = 0;
    runs(cells)
        .into_iter()
        .enumerate()
        .map(move |(i, (dx, dy, n))| {
            pos += n;
            let [tick, y] = cells[pos];
            let (description, short) = if dx == 0 {
                let verb = if dy > 0 { "Lift" } else { "Lower" };
                let text = format!("{verb} {} mm", n as i32 * PITCH);
                (text.clone(), text)
            } else {
                let (verb, abbr) = if dx > 0 {
                    ("Counterclockwise", "CCW")
                } else {
                    ("Clockwise", "CW")
                };
                let degrees = ANGLE * n as i32;
                let plural = if n == 1 { "" } else { "s" };
                (
                    format!("{verb} {degrees} degrees ({n} tick{plural})"),
                    format!("{abbr} {degrees}°"),
                )
            };
            Motion {
                index: i + 1,
                description,
                short,
                tick,
                gap: gap(y),
            }
        })
}

fn reverse(maze: &Maze) -> Vec<Cell> {
    maze.path.iter().rev().copied().collect()
}

pub(super) fn guide(project: &Project, maze: &Maze, code: &str) -> String {
    fn section(cells: &[Cell]) -> String {
        motions(cells)
            .map(|m| {
                format!(
                    "{:2}. {:36} {:2}           {:4.1} mm",
                    m.index, m.description, m.tick, m.gap
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
    let label = format!(
        "Orbit {} {} / {:.2} mm / {} mm / {code}",
        project.level, project.seed, project.gap, project.diameter
    );
    let start = gap(maze.rows - 1);
    let lock = section(&reverse(maze));
    let open = section(&maze.path);
    format!(
        "LAYERANVIL   /   {label}   /   SPOILERS
Hold the base fixed. Look DOWN onto the decorated top. Move the LID.
Count base ticks counterclockwise from the wide groove (tick 0).
Gap = distance from top of base flange to bottom of lid, approximately.
Use light pressure. Clearance gives a little play at each stop.
A turn can end at a junction before a hard stop. Aim for the tick.

ASSEMBLE AND LOCK
Line up the two wide grooves. Lower straight to the first stop
(about {start:.1} mm gap). Then follow the list.

    Motion                               End tick     Gap
{lock}

OPEN
Start with the lid seated, marks aligned.

    Motion                               End tick     Gap
{open}
    Lift straight off.
"
    )
}

fn drawing(maze: &Maze) -> String {
    let point = |[x, y]: Cell| format!("{},{}", 54 + 62 * x, 46 + 52 * (maze.rows - y - 1));
    let lines = |edges: &[Edge]| {
        edges
            .iter()
            .map(|&[a, b]| format!("M{} L{}", point(a), point(b)))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let h = maze.rows * 52 + 50;
    let mut labels = String::new();
    for x in 0..10 {
        write!(labels, r#"<text x="{}" y="19">{x}</text>"#, 54 + 62 * x).unwrap();
    }
    for y in 0..maze.rows {
        write!(
            labels,
            r#"<text x="660" y="{}">{:.1}</text>"#,
            50 + 52 * (maze.rows - 1 - y),
            gap(y)
        )
        .unwrap();
    }
    let tracks = lines(&maze.edges);
    let solution = lines(
        &maze
            .path
            .windows(2)
            .map(|p| [p[0], p[1]])
            .collect::<Vec<_>>(),
    );
    let start = 37 + 52 * (maze.rows - 1);
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 700 {h}" role="img" aria-label="Maze unwrapped from the home mark">
    <g fill="#53616a" font-size="14" text-anchor="middle">{labels}</g>
    <g fill="none" stroke-linecap="round" stroke-linejoin="round">
    <path d="{tracks}" stroke="#cbd2d5" stroke-width="13"/>
    <path d="{solution}" stroke="#06736b" stroke-width="6"/></g>
    <circle cx="54" cy="46" r="10" fill="#06736b"/>
    <rect x="45" y="{start}" width="18" height="18" rx="2" fill="#bf5118"/>
    </svg>"##
    )
}

fn table(cells: &[Cell], heading: &str) -> String {
    let mut html=format!("<section><h2>{heading}</h2><table><tr><th>#</th><th>Lid motion</th><th>Tick</th><th>Gap</th></tr>");
    for m in motions(cells) {
        write!(
            html,
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{:.1}</td></tr>",
            m.index, m.short, m.tick, m.gap
        )
        .unwrap();
    }
    html.push_str("</table></section>");
    html
}

pub(super) fn card(project: &Project, maze: &Maze, code: &str) -> String {
    let (seed, level, diameter) = (project.seed, &project.level, project.diameter);
    let gap = format!("{:.6}", project.gap);
    let gap = gap.trim_end_matches('0');
    let moves = runs(&maze.path).len();
    let svg = drawing(maze);
    let lock = table(&reverse(maze), "Lock ↓");
    let open = table(&maze.path, "Open ↑");
    format!(
        r#"<!doctype html><html lang="en"><meta charset="utf-8"><title>Orbit • {code} • Spoiler</title>
    <style>
    @page{{margin:10mm}}body{{color:#15272a;font:15px/1.4 system-ui;margin:2em auto;padding:0 10px;max-width:760px}}
    h1,h2,p{{margin:.4em 0}}h1{{font-size:1.65em}}h2{{font-size:1.25em;color:#06736b}}svg{{width:100%;max-height:330px}}
    main{{display:grid;grid-template-columns:repeat(2,1fr);gap:5%}}table{{border-collapse:collapse;width:100%;font-variant-numeric:tabular-nums}}
    td,th{{text-align:left;padding:.18em;border-bottom:1px solid #ccd4d4}}tr{{break-inside:avoid}}
    @media screen and (max-width:540px){{main{{display:block}}}}
    @media print{{body{{margin:0;font-size:9pt}}svg{{max-height:62mm}}td,th{{padding:.08em}}}}
    </style>
    <h1>Orbit &nbsp; / &nbsp; {code} &nbsp; · &nbsp; Spoiler</h1>
    <p>Seed {seed} · {level} · Ø{diameter} mm · {gap} mm clearance · {moves} moves</p>
    <p>Hold the base still and look down on the lid. Right on this map means counterclockwise (CCW). Left means clockwise (CW). Tick 0 is the wide groove. The gap above the foot is in mm.</p>
    {svg}
    <p>To lock, align the marks and lower to the first stop (green circle). To open, start at the orange square and lift clear after the last turn.</p>
    <main>{lock}{open}</main>
    <p>LayerAnvil by yes2danny · github.com/yes2danny/LayerAnvil · CC BY-NC-SA 4.0</p></html>"#
    )
}
