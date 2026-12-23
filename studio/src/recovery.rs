//! Two checksummed generations per tool, shared with prior installations.
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

const LIMIT: usize = 12_000_000;
const SLOTS: [&str; 7] = [
    "product", "color", "builder", "creature", "orbit", "relief", "keychain",
];
static LOCK: Mutex<()> = Mutex::new(());
static SESSION: OnceLock<Uuid> = OnceLock::new();

fn folder() -> Result<PathBuf> {
    let env = |s| {
        std::env::var_os(s)
            .filter(|p| !p.is_empty())
            .map(PathBuf::from)
    };
    for name in ["LAYERANVIL_RECOVERY_DIR", "OPENFORGE_RECOVERY_DIR"] {
        if let Some(p) = env(name) {
            return Ok(p);
        }
    }
    let state = if cfg!(windows) {
        env("LOCALAPPDATA").or_else(|| env("USERPROFILE").map(|p| p.join("AppData/Local")))
    } else {
        env("XDG_STATE_HOME").or_else(|| env("HOME").map(|p| p.join(".local/state")))
    };
    let state = state.context("Unable to locate recovery storage")?;
    let current = state.join("LayerAnvil/Recovery");
    let old = state.join("OpenForge/Recovery");
    Ok(if !current.exists() && old.is_dir() {
        old
    } else {
        current
    })
}
fn safe(dir: &Path) -> Result<()> {
    if let Ok(m) = dir.symlink_metadata() {
        ensure!(m.is_dir() && !m.is_symlink(), "Unsafe recovery folder");
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            ensure!(
                m.file_attributes() & 0x400 == 0,
                "Recovery folder is a reparse point"
            );
        }
    }
    Ok(())
}
fn slot(p: &Value) -> Result<&str> {
    if p.get("kind").is_none() && p["seed"].is_number() && p["version"] == 1 {
        return Ok("orbit");
    }
    let name = p["kind"].as_str().context("Missing project kind")?;
    ensure!(
        SLOTS.contains(&name)
            && name != "color"
            && name != "orbit"
            && p["version"] == 1
            && p["settings"].is_object(),
        "Invalid draft"
    );
    Ok(if name == "product" && p["settings"]["inlay"] == true {
        "color"
    } else {
        name
    })
}
fn read(path: &Path, name: &str) -> Option<Value> {
    let m = path.symlink_metadata().ok()?;
    if !m.is_file() || m.len() > LIMIT as u64 + 65 || m.len() < 66 {
        return None;
    }
    let data = fs::read(path).ok()?;
    let body = data.get(65..)?;
    if format!("{:x}\n", Sha256::digest(body)).as_bytes() != &data[..65] {
        return None;
    }
    let d: Value = serde_json::from_slice(body).ok()?;
    Uuid::parse_str(d["session"].as_str()?).ok()?;
    d["updated"].as_u64()?;
    let tool = slot(&d["project"]).ok()?;
    if d["slot"] != name
        || (tool != name
            && !(matches!(name, "color" | "product") && d["project"]["kind"] == "product"))
    {
        return None;
    }
    Some(d)
}
fn copies(dir: &Path, name: &str) -> [(PathBuf, Value); 2] {
    let mut pair = [0, 1].map(|n| {
        let file = dir.join(format!("{name}.{n}.draft"));
        let draft = read(&file, name).unwrap_or_default();
        (file, draft)
    });
    pair.sort_by_key(|x| x.1["updated"].as_u64());
    pair
}
pub fn list() -> Result<Vec<Value>> {
    let _lock = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = folder()?;
    safe(&dir)?;
    let mut items = vec![];
    for name in SLOTS {
        let [_, (_, draft)] = copies(&dir, name);
        if !draft.is_null() {
            items.push(draft);
        }
    }
    items.sort_by_key(|d| std::cmp::Reverse(d["updated"].as_u64()));
    Ok(items.into_iter().map(|mut d| d["project"].take()).collect())
}
fn store(dir: &Path, p: &Value) -> Result<()> {
    safe(dir)?;
    let name = slot(p)?;
    let [(path, _), (_, latest)] = copies(dir, name);
    ensure!(!path.is_symlink(), "Unsafe draft");
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as u64;
    let updated = now.max(latest["updated"].as_u64().unwrap_or(0).saturating_add(1));
    let session = SESSION.get_or_init(Uuid::new_v4).to_string();
    let data =
        serde_json::to_vec(&json!({"slot":name,"updated":updated,"project":p,"session":session}))?;
    ensure!(data.len() <= LIMIT, "Draft exceeds 12 MB");
    fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    writeln!(file, "{:x}", Sha256::digest(&data))?;
    file.write_all(&data)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}
pub fn save(p: &Value) -> Result<()> {
    let _lock = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    store(&folder()?, p)
}
pub fn remove(p: &Value) -> Result<()> {
    let _lock = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = folder()?;
    safe(&dir)?;
    for name in SLOTS {
        let pair = copies(&dir, name);
        if &pair[1].1["project"] == p {
            for (path, d) in pair {
                if !d.is_null() && !path.is_symlink() {
                    fs::remove_file(path)?;
                }
            }
        }
    }
    Ok(())
}
#[test]
fn damaged_latest_keeps_previous() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path();
    let mut p = json!({"version":1,"kind":"builder","settings":{}});
    store(dir, &p).unwrap();
    p["settings"]["detail"] = json!("changed");
    store(dir, &p).unwrap();
    let pair = copies(dir, "builder");
    assert_eq!(pair[1].1["project"], p);
    fs::write(&pair[1].0, b"incomplete").unwrap();
    assert_eq!(
        copies(dir, "builder")[1].1["project"]["settings"],
        json!({})
    );
}
