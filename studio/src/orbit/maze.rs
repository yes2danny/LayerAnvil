//! The two pins follow the same tree, repeated on opposite sides of the cylinder.
use std::collections::VecDeque;

use anyhow::{bail, ensure, Result};

use super::shuffle::Shuffle;

pub type Cell = [i32; 2];
pub type Edge = [Cell; 2];
pub(super) const COLS: i32 = 10;
pub(super) const ANGLE: i32 = 180 / COLS;
pub(super) const PITCH: i32 = 9;
const DIRECTIONS: [Cell; 4] = [[1, 0], [-1, 0], [0, 1], [0, -1]];

// Row count, min/max straight runs and minimum downward steps.
fn difficulty(level: &str) -> Result<(i32, usize, usize, usize)> {
    Ok(match level {
        "mini" => (4, 5, 9, 0),
        "classic" => (5, 11, 16, 1),
        "expert" => (7, 19, 27, 3),
        _ => bail!("Unknown level."),
    })
}

pub(super) fn runs(path: &[Cell]) -> Vec<(i32, i32, usize)> {
    let mut runs: Vec<(i32, i32, usize)> = Vec::new();
    for pair in path.windows(2) {
        let (x, y) = (pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]);
        match runs.last_mut() {
            Some((dx, dy, count)) if (*dx, *dy) == (x, y) => *count += 1,
            _ => runs.push((x, y, 1)),
        }
    }
    runs
}

pub fn move_count(path: &[Cell]) -> usize {
    runs(path).len()
}

pub fn action(dir: Cell) -> &'static str {
    match dir {
        [1, 0] => "Counterclockwise 18°",
        [-1, 0] => "Clockwise 18°",
        [0, 1] => "Lift 9 mm",
        [0, -1] => "Lower 9 mm",
        _ => "Choose a direction",
    }
}

fn validate(path: &[Cell], rows: i32) -> Result<()> {
    ensure!(
        (2..=(COLS * rows) as usize).contains(&path.len()),
        "Draw a complete route from the start to the exit."
    );
    for (i, &[x, y]) in path.iter().enumerate() {
        ensure!(
            (0..COLS).contains(&x) && (0..rows).contains(&y),
            "Route outside the maze."
        );
        ensure!(
            !path[..i].contains(&[x, y]),
            "A route cannot revisit a cell."
        );
        if i > 0 {
            let [u, v] = path[i - 1];
            ensure!(
                (x - u).abs() + (y - v).abs() == 1,
                "Move one cell horizontally or vertically."
            );
        }
    }
    ensure!(
        path.starts_with(&[[0, 0], [1, 0]]) && path.ends_with(&[[1, rows - 1], [0, rows - 1]]),
        "Leave the start to the right and enter the exit from the right."
    );
    Ok(())
}

/// Add one step in the editor, or undo by dragging back one cell.
pub fn extend(path: &mut Vec<Cell>, point: Cell, rows: i32) -> bool {
    let Some(&[x, y]) = path.last() else {
        return false;
    };
    let [u, v] = point;
    if !(0..COLS).contains(&u)
        || !(0..rows).contains(&v)
        || x.abs_diff(u).saturating_add(y.abs_diff(v)) != 1
    {
        return false;
    }
    if path.len() > 1 && path[path.len() - 2] == point {
        path.pop();
        return true;
    }
    let goal = [0, rows - 1];
    if [x, y] == goal
        || path.contains(&point)
        || (path.len() == 1 && u != 1)
        || (point == goal && x != 1)
    {
        return false;
    }
    path.push(point);
    true
}

/// Complete the user's route by breadth-first search, preserving every drawn step.
pub fn finish(path: &[Cell], rows: i32) -> Option<Vec<Cell>> {
    let mut seen = path.to_vec();
    let mut queue = VecDeque::from([path.to_vec()]);
    while let Some(prefix) = queue.pop_front() {
        let &[x, y] = prefix.last()?;
        if [x, y] == [0, rows - 1] {
            return Some(prefix);
        }
        for [dx, dy] in DIRECTIONS {
            let p = [x + dx, y + dy];
            if seen.contains(&p) {
                continue;
            }
            let mut candidate = prefix.clone();
            if extend(&mut candidate, p, rows) {
                queue.push_back(candidate);
                seen.push(p);
            }
        }
    }
    None
}

pub fn step(edges: &[Edge], point: Cell, [dx, dy]: Cell) -> Option<Cell> {
    let next = [point[0] + dx, point[1] + dy];
    edges
        .iter()
        .any(|&e| e == [point, next] || e == [next, point])
        .then_some(next)
}

fn index([x, y]: Cell) -> usize {
    (y * COLS + x) as usize
}

// The same search works from home and from blind alleys during play.
fn solution(edges: &[Edge], start: Cell, rows: i32) -> Option<Vec<Cell>> {
    if !(0..COLS).contains(&start[0]) || !(0..rows).contains(&start[1]) {
        return None;
    }
    let mut graph = vec![Vec::new(); (rows * COLS) as usize];
    for &[a, b] in edges {
        graph[index(a)].push(b);
        graph[index(b)].push(a);
    }
    let mut previous = vec![None; graph.len()];
    previous[index(start)] = Some(start);
    let mut queue = VecDeque::from([start]);
    while let Some(cell) = queue.pop_front() {
        if cell == [0, rows - 1] {
            let mut path = vec![cell];
            let mut at = cell;
            while at != start {
                at = previous[index(at)]?;
                path.push(at);
            }
            path.reverse();
            return Some(path);
        }
        for &next in &graph[index(cell)] {
            if previous[index(next)].is_none() {
                previous[index(next)] = Some(cell);
                queue.push_back(next);
            }
        }
    }
    None
}

pub fn hint(edges: &[Edge], point: Cell, rows: i32) -> Option<Cell> {
    let path = solution(edges, point, rows)?;
    Some(match path.get(1) {
        Some([x, y]) => [x - point[0], y - point[1]],
        None => [0, 1],
    })
}

pub(super) struct Maze {
    pub rows: i32,
    pub edges: Vec<Edge>,
    pub path: Vec<Cell>,
}

impl Maze {
    pub fn coupon() -> Self {
        Self {
            rows: 1,
            edges: vec![[[0, 0], [1, 0]]],
            path: vec![[1, 0], [0, 0]],
        }
    }

    pub fn dead_ends(&self) -> usize {
        let mut degree = vec![0; (self.rows * COLS) as usize];
        for &cell in self.edges.iter().flatten() {
            degree[index(cell)] += 1;
        }
        degree.iter().filter(|&&n| n == 1).count() - 2
    }

    pub fn generate(seed: u32, level: &str, route: Option<&[Cell]>) -> Result<Self> {
        let (rows, min, max, drops) = difficulty(level)?;
        if let Some(path) = route {
            validate(path, rows)?;
        }
        let forced = route.unwrap_or_default();
        let mut rng = Shuffle::new(seed);
        let mut candidates = Vec::new();
        for y in 0..rows {
            for x in 0..COLS {
                if x + 1 < COLS {
                    candidates.push([[x, y], [x + 1, y]]);
                }
                // Require side entry to both terminal cells for reliable stops.
                if y + 1 < rows && !(x == 0 && (y == 0 || y + 1 == rows - 1)) {
                    candidates.push([[x, y], [x, y + 1]]);
                }
            }
        }
        fn root(parent: &[usize], mut i: usize) -> usize {
            while parent[i] != i {
                i = parent[i];
            }
            i
        }
        for _ in 0..2000 {
            rng.apply(&mut candidates);
            let mut parent: Vec<_> = (0..(rows * COLS) as usize).collect();
            let mut edges = Vec::with_capacity(parent.len() - 1);
            // Contract the forced route before Kruskal to rule out any shortcut.
            for pair in forced.windows(2) {
                parent[index(pair[1])] = index(forced[0]);
                let mut edge = [pair[0], pair[1]];
                edge.sort_unstable();
                edges.push(edge);
            }
            for &[a, b] in &candidates {
                let u = root(&parent, index(a));
                let v = root(&parent, index(b));
                if u != v {
                    parent[u] = v;
                    edges.push([a, b]);
                }
            }
            let Some(path) = solution(&edges, [0, 0], rows) else {
                bail!("No path to the exit.")
            };
            if route.is_some() {
                ensure!(path == forced, "Generated tree failed the route check.");
            } else {
                let moves = runs(&path);
                if !(min..=max).contains(&moves.len())
                    || moves.iter().filter(|s| s.1 < 0).map(|s| s.2).sum::<usize>() < drops
                {
                    continue;
                }
            }
            edges.sort_unstable();
            return Ok(Self { rows, edges, path });
        }
        bail!("Could not meet difficulty target. Pick another seed.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    #[test]
    fn baseline_300_seeds_and_all_hints() -> Result<()> {
        // Hash of compact JSON for all paths AND branches in the desktop v1 test set.
        let mut cases = Vec::new();
        for level in ["mini", "classic", "expert"] {
            for seed in 0..100 {
                let m = Maze::generate(seed, level, None)?;
                assert_eq!(m.edges.len(), (m.rows * COLS - 1) as usize);
                for pair in m.path.windows(2) {
                    assert_eq!(
                        step(&m.edges, pair[0], hint(&m.edges, pair[0], m.rows).unwrap()),
                        Some(pair[1])
                    );
                }
                cases.push((m.path, m.edges));
            }
        }
        let digest = Sha256::digest(serde_json::to_vec(&cases)?);
        assert_eq!(
            format!("{digest:x}"),
            "8a92264e1e8e7dc3303449ef7f256088f9f89bdb687eaed94eca2a360711db37"
        );
        Ok(())
    }

    #[test]
    fn draw_finish_and_follow_a_custom_route() -> Result<()> {
        let mut path = vec![[0, 0]];
        assert!(!extend(&mut path, [0, 1], 4));
        assert!(extend(&mut path, [1, 0], 4));
        assert!(extend(&mut path, [2, 0], 4));
        assert!(extend(&mut path, [1, 0], 4));
        let path = finish(&path, 4).unwrap();
        let m = Maze::generate(0, "mini", Some(&path))?;
        assert_eq!(path, m.path);
        assert_eq!(move_count(&path), 3);
        assert_eq!(hint(&m.edges, [0, 3], 4), Some([0, 1]));
        assert!(Maze::generate(0, "mini", Some(&[[0, 0], [1, 0], [1, 3], [0, 3]])).is_err());
        Ok(())
    }
}
