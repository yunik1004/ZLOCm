//! Helpers for implementing HIP functions in zlocm-hip.

use crate::util::{die, re, read, root, write};
use std::collections::BTreeSet;

/// `cargo xtask sig NAME..`: prints the generated signature of each HIP function (crates/zlocm-hip-sys/src/hip.rs),
/// `MISSING` arguments when it has none.
pub fn sig(names: &[&str]) {
    let src = read(root().join("crates/zlocm-hip-sys/src/hip.rs"));
    let spaces = re(r"\s+");
    for n in names {
        let m = re(&format!(r"pub fn {}\(([^)]*)\)\s*(?:->\s*([^;]+))?;", regex::escape(n))).captures(&src);
        let args = match &m {
            Some(m) => {
                spaces.replace_all(&m[1], " ").replace("::std::os::raw::", "").trim_matches([' ', ',']).to_string()
            }
            None => "MISSING".to_string(),
        };
        let ret = m.as_ref().and_then(|m| m.get(2)).map_or("()", |r| r.as_str());
        println!("{n}({args}) -> {ret}");
    }
}

/// `cargo xtask implement NAME..`: adds the names to the implemented list (the first) of zlocm-hip's
/// `hip_entry_points!`, sorted; a name of its unsupported list (the second) is an error.
pub fn implement(names: &[&str]) {
    let path = root().join("crates/zlocm-hip/src/lib.rs");
    let s = read(&path);
    let Some(m) = re(r"hip_entry_points!\(\s*\[([\w\s,]*)\],\s*(?://[^\n]*\s*)*\[([\w\s,]*)\]").captures(&s) else {
        die(&format!("{}: no hip_entry_points!([implemented, ...], [unsupported, ...]) found", path.display()))
    };
    let listed = |g: usize| -> BTreeSet<String> {
        m[g].split(',').map(str::trim).filter(|x| !x.is_empty()).map(String::from).collect()
    };
    let new: BTreeSet<String> = names.iter().map(|n| n.to_string()).collect();
    let clash: Vec<String> = listed(2).intersection(&new).cloned().collect();
    if !clash.is_empty() {
        die(&format!("in the unsupported list already: {}", clash.join(", ")));
    }
    let all: BTreeSet<String> = listed(1).union(&new).cloned().collect();
    let list: String = all.iter().map(|n| format!("        {n},\n")).collect();
    let g = m.get(1).unwrap();
    write(&path, &format!("{}\n{list}    {}", &s[..g.start()], &s[g.end()..]));
}
