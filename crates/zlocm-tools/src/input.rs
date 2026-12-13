//! File inputs to the kernel tools, including GNU thin archives whose members live on disk.

use object::archive::{AIX_BIG_MAGIC, Header, MAGIC, TERMINATOR, THIN_MAGIC};
use object::read::archive::{ArchiveFile, ArchiveOffset};
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use zlocm_loader::CodeObject;

/// The objects in a file and its archive members, optionally filtered to one architecture.
pub fn read_objects(path: &Path, mach: Option<u8>) -> Result<Vec<CodeObject>, String> {
    let mut input = Input { mach, objects: Vec::new(), archives: Vec::new() };
    input.read_file(path)?;
    Ok(input.objects)
}

struct Input {
    mach: Option<u8>,
    objects: Vec<CodeObject>,
    archives: Vec<(PathBuf, Option<u64>)>,
}

impl Input {
    fn read_file(&mut self, path: &Path) -> Result<(), String> {
        let label = |err| format!("{}: {err}", path.display());
        let data = fs::read(path).map_err(|e| label(e.to_string()))?;
        let dir = path.parent().unwrap_or(Path::new("."));
        if !is_archive(&data) {
            return self.read_data(&data, dir).map_err(label);
        }

        self.with_archive(path, None, |input| input.read_data(&data, dir)).map_err(label)
    }

    fn with_archive(
        &mut self,
        path: &Path,
        member: Option<u64>,
        read: impl FnOnce(&mut Self) -> Result<(), String>,
    ) -> Result<(), String> {
        let identity = (path.canonicalize().map_err(|e| e.to_string())?, member);
        if self.archives.contains(&identity) {
            return Err("recursive archive reference".into());
        }
        self.archives.push(identity);
        let result = read(self);
        self.archives.pop();
        result
    }

    fn read_data(&mut self, data: &[u8], dir: &Path) -> Result<(), String> {
        if let Some(headers) = data.strip_prefix(&THIN_MAGIC) {
            return self.read_thin(headers, dir);
        }
        if !is_archive(data) {
            let found = match self.mach {
                Some(mach) => zlocm_loader::extract_for(data, mach),
                None => zlocm_loader::extract(data),
            };
            self.objects.extend(found.map_err(|e| e.to_string())?);
            return Ok(());
        }

        let archive = ArchiveFile::parse(data).map_err(|e| format!("archive: {e}"))?;
        for member in archive.members() {
            let member = member.map_err(|e| format!("archive member: {e}"))?;
            let name = Path::new(OsStr::from_bytes(member.name()));
            let bytes = member.data(data).map_err(|e| format!("{}: {e}", name.display()))?;
            self.read_data(bytes, dir).map_err(|e| format!("{}: {e}", name.display()))?;
        }
        Ok(())
    }

    fn read_thin(&mut self, mut headers: &[u8], dir: &Path) -> Result<(), String> {
        let mut names = &[][..];
        let mut backing: Option<(PathBuf, Vec<u8>)> = None;
        while !headers.is_empty() {
            let (header, rest) =
                object::pod::from_bytes::<Header>(headers).map_err(|_| "truncated thin archive header")?;
            if header.terminator != TERMINATOR {
                return Err("invalid thin archive header terminator".into());
            }
            headers = rest;
            let raw_name = header.name.trim_ascii_end();
            if matches!(raw_name, b"/" | b"/SYM64/" | b"//") {
                let size = number(header.size.trim_ascii_end())?;
                let padded = size.checked_add(size % 2).ok_or("thin archive table size overflow")?;
                let (table, tail) = headers.split_at_checked(padded).ok_or("truncated thin archive table")?;
                headers = tail;
                if raw_name == b"//" {
                    names = &table[..size];
                }
                continue;
            }

            let (name, offset) = thin_name(raw_name, names)?;
            let path = dir.join(OsStr::from_bytes(name));
            if let Some(offset) = offset {
                // GNU ar can reference individual members of a regular archive as /name-offset:member-offset.
                if backing.as_ref().is_none_or(|(previous, _)| previous != &path) {
                    let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                    backing = Some((path.clone(), bytes));
                }
                let (_, bytes) = backing.as_ref().unwrap();
                let label = |e| format!("{} at archive offset {offset}: {e}", path.display());
                self.with_archive(&path, Some(offset), |input| {
                    let archive = ArchiveFile::parse(bytes.as_slice()).map_err(|e| e.to_string())?;
                    if archive.is_thin() {
                        return Err("expected a regular archive for a member offset".into());
                    }
                    let member = archive.member(ArchiveOffset(offset)).map_err(|e| e.to_string())?;
                    let data = member.data(bytes.as_slice()).map_err(|e| e.to_string())?;
                    input.read_data(data, path.parent().unwrap_or(Path::new(".")))
                })
                .map_err(label)?;
            } else {
                self.read_file(&path)?;
            }
        }
        Ok(())
    }
}

fn number(bytes: &[u8]) -> Result<usize, String> {
    std::str::from_utf8(bytes)
        .ok()
        .and_then(|digits| digits.parse().ok())
        .ok_or_else(|| "invalid thin archive decimal field".into())
}

fn thin_name<'a>(raw: &'a [u8], names: &'a [u8]) -> Result<(&'a [u8], Option<u64>), String> {
    let Some(reference) = raw.strip_prefix(b"/") else {
        return Ok((raw.strip_suffix(b"/").unwrap_or(raw), None));
    };
    let reference = reference.strip_suffix(b"/").unwrap_or(reference).trim_ascii_end();
    let mut fields = reference.splitn(2, |&byte| byte == b':');
    let name_offset = number(fields.next().unwrap_or_default())?;
    let member_offset = fields.next().map(number).transpose()?.map(|offset| offset as u64);
    let name = names
        .get(name_offset..)
        .and_then(|remaining| {
            let end = remaining.iter().position(|&byte| byte == b'\n' || byte == 0)?;
            let name = &remaining[..end];
            if remaining[end] == b'\n' { name.strip_suffix(b"/") } else { Some(name) }
        })
        .filter(|name| !name.is_empty())
        .ok_or("invalid thin archive file name")?;
    Ok((name, member_offset))
}

fn is_archive(data: &[u8]) -> bool {
    [MAGIC, THIN_MAGIC, AIX_BIG_MAGIC].iter().any(|magic| data.starts_with(magic))
}
