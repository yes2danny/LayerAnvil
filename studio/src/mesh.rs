use crate::{stl, Mesh};
use anyhow::{anyhow, bail, ensure, Result};
use serde_json::{json, Value};

impl Mesh {
    pub fn bounds(&self) -> [[f64; 3]; 2] {
        let mut b = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
        for p in &self.vertices {
            for i in 0..3 {
                b[0][i] = b[0][i].min(p[i]);
                b[1][i] = b[1][i].max(p[i]);
            }
        }
        b
    }
    pub fn size(&self) -> [f64; 3] {
        let b = self.bounds();
        std::array::from_fn(|i| b[1][i] - b[0][i])
    }
    pub fn packed(&self) -> (Vec<u8>, Vec<u8>) {
        let mut v = Vec::with_capacity(24 * self.vertices.len());
        let mut f = Vec::with_capacity(24 * self.faces.len());
        for c in self.vertices.iter().flatten() {
            v.extend_from_slice(&c.to_le_bytes())
        }
        for i in self.faces.iter().flatten() {
            f.extend_from_slice(&u64::from(*i).to_le_bytes())
        }
        (v, f)
    }
}
pub fn write(m: &Mesh) -> Result<Vec<u8>> {
    let (v, f) = m.packed();
    stl::Mesh::new(&v, &f)
        .and_then(|s| s.write(None))
        .map_err(|e| anyhow!(e))
}
pub fn check(m: &Mesh) -> Result<(bool, bool, f64, bool)> {
    let (v, f) = m.packed();
    stl::Mesh::new(&v, &f)
        .and_then(|s| s.check())
        .map_err(|e| anyhow!(e))
}
pub fn read(data: &[u8]) -> Result<Mesh> {
    let (v, f) = match stl::read(data) {
        Ok(parts) => parts,
        Err(_) => return ascii(data),
    };
    let vertices = v
        .chunks_exact(24)
        .map(|r| std::array::from_fn(|i| f64::from_le_bytes(r[i * 8..][..8].try_into().unwrap())))
        .collect();
    let faces = f
        .chunks_exact(24)
        .map(|r| {
            std::array::from_fn(|i| u64::from_le_bytes(r[i * 8..][..8].try_into().unwrap()) as u32)
        })
        .collect();
    Ok(Mesh { vertices, faces })
}
fn ascii(data: &[u8]) -> Result<Mesh> {
    let text = std::str::from_utf8(data)?.trim();
    ensure!(
        text.starts_with("solid") && text.contains("endsolid"),
        "Invalid STL"
    );
    let mut mesh = Mesh::default();
    let mut seen = std::collections::HashMap::new();
    let mut face = [0; 3];
    let mut count = 0;
    let mut facet = false;
    for line in text.lines() {
        let mut words = line.split_whitespace();
        match words.next() {
            Some("facet") => {
                ensure!(!facet, "Missing endfacet");
                facet = true;
            }
            Some("vertex") if facet && count < 3 => {
                let mut p = [0.; 3];
                for v in &mut p {
                    *v = words
                        .next()
                        .ok_or_else(|| anyhow!("Missing XYZ"))?
                        .parse::<f64>()?;
                    ensure!(v.is_finite() && v.abs() < 9e10, "Invalid coordinate");
                }
                ensure!(words.next().is_none(), "Invalid vertex");
                let key = p.map(|x| (x * 1e8).round_ties_even() as i64);
                face[count] = *seen.entry(key).or_insert_with(|| {
                    mesh.vertices.push(p);
                    (mesh.vertices.len() - 1) as u32
                });
                count += 1;
            }
            Some("endfacet") if facet && count == 3 => {
                mesh.faces.push(face);
                count = 0;
                facet = false;
            }
            Some("vertex" | "endfacet") => bail!("Malformed triangle"),
            _ => (),
        }
    }
    ensure!(!facet && !mesh.faces.is_empty(), "Incomplete STL");
    Ok(mesh)
}
pub fn inspect(data: &[u8]) -> Result<Value> {
    ensure!(
        (84..=8388608).contains(&data.len()),
        "Choose a closed STL up to 8 MB"
    );
    let m = read(data)?;
    ensure!(
        m.faces.len() <= 160000 && m.size().iter().all(|s| *s > 0.) && check(&m)?.3,
        "Choose a closed STL with up to 160,000 faces"
    );
    Ok(json!(m.size()))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ascii_and_binary() {
        let mut s = String::from("solid a\n");
        for f in [[0, 2, 1], [0, 1, 3], [1, 2, 3], [2, 0, 3]] {
            s += "facet normal 0 0 0\nouter loop\n";
            for i in f {
                s += &format!("vertex {}\n", ["0 0 0", "1 0 0", "0 1 0", "0 0 1"][i]);
            }
            s += "endloop\nendfacet\n";
        }
        assert!(inspect(s.as_bytes()).is_err());
        s += "endsolid a\n";
        let m = read(s.as_bytes()).unwrap();
        let b = write(&m).unwrap();
        assert_eq!(inspect(&b).unwrap(), inspect(s.as_bytes()).unwrap());
        assert!(inspect(&b[0..b.len() - 1]).is_err());
        assert!((check(&m).unwrap().2 - 1. / 6.).abs() < 1e-8);
    }
}
