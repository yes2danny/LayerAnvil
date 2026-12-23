//! Classic ZIP, fixed timestamp, UTF-8 filenames. Preserve the shared,
//! parallel raw DEFLATE stream without recompressing through a ZIP writer.
use crate::deflate;
use anyhow::{anyhow, ensure, Result};
use std::collections::BTreeMap;

fn word(out: &mut Vec<u8>, value: u16) {
    out.extend(value.to_le_bytes());
}
fn dword(out: &mut Vec<u8>, value: u32) {
    out.extend(value.to_le_bytes());
}

pub fn zip_files(files: &BTreeMap<String, Vec<u8>>) -> Result<Vec<u8>> {
    ensure!(files.len() < 65535, "Too many files in kit");
    let mut out = vec![];
    let mut directory = vec![];
    for (name, bytes) in files {
        ensure!(
            name.split('/')
                .all(|p| !p.is_empty() && p != "." && p != ".." && !p.contains(['\\', ':', '\0'])),
            "Invalid kit path"
        );
        let start = u32::try_from(out.len())?;
        let stored = name.ends_with(".3mf");
        let packed;
        let data = if stored {
            bytes
        } else {
            packed = deflate::compress(bytes, 5).map_err(|e| anyhow!(e))?;
            &packed
        };
        let mut fields = vec![];
        for v in [20, 0x800, if stored { 0 } else { 8 }, 0, 33] {
            word(&mut fields, v);
        }
        dword(&mut fields, crc32fast::hash(bytes));
        dword(&mut fields, data.len().try_into()?);
        dword(&mut fields, bytes.len().try_into()?);
        word(&mut fields, name.len().try_into()?);
        word(&mut fields, 0);
        dword(&mut out, 0x04034b50);
        out.extend(&fields);
        out.extend(name.as_bytes());
        out.extend(data);
        dword(&mut directory, 0x02014b50);
        word(&mut directory, 20);
        directory.extend(&fields);
        directory.extend([0; 10]);
        dword(&mut directory, start);
        directory.extend(name.as_bytes());
    }
    let offset = u32::try_from(out.len())?;
    let size = u32::try_from(directory.len())?;
    ensure!(offset.checked_add(size).is_some(), "Kit exceeds 4 GB");
    out.append(&mut directory);
    dword(&mut out, 0x06054b50);
    dword(&mut out, 0);
    word(&mut out, files.len() as u16);
    word(&mut out, files.len() as u16);
    dword(&mut out, size);
    dword(&mut out, offset);
    word(&mut out, 0);
    Ok(out)
}
#[test]
fn round_trip() {
    use std::io::{Cursor, Read};
    let files = BTreeMap::from([
        ("é/mesh.stl".to_owned(), vec![27; 450000]),
        ("kit.3mf".to_owned(), vec![1, 2, 3]),
    ]);
    let b = zip_files(&files).unwrap();
    let mut z = zip::ZipArchive::new(Cursor::new(b)).unwrap();
    for (name, bytes) in files {
        let mut buf = vec![];
        z.by_name(&name).unwrap().read_to_end(&mut buf).unwrap();
        assert_eq!(buf, bytes)
    }
}
