//! zlocm-dnn (`find_db_enforce`): `MIOPEN_FIND_ENFORCE=DB_CLEAN` with `MIOPEN_FIND_MODE=FAST`, as MIOpen reads them,
//! on the gfx950 profile (`ZLOCM_ARCH`: 256 compute units, databases named `gfx950100`): the enforcement makes Find
//! normal (it runs and writes the user find-db rather than taking the fallback) and removes the found solvers'
//! entries from the user perf-db. Fails without a CUDA device or cuDNN.

#[path = "common/cuda.rs"]
mod cuda;
#[path = "common/dnn.rs"]
mod dnn;
#[path = "common/find_db.rs"]
mod find_db;
#[path = "common/num.rs"]
mod num;

use dnn::*;
use find_db::*;

#[test]
fn db_clean_enforced() {
    let Some(h) = handle() else { return };
    let vars = [("MIOPEN_FIND_ENFORCE", "db_clean"), ("MIOPEN_FIND_MODE", "fast"), ("ZLOCM_ARCH", "gfx950")];
    let dir = user_db(&vars);
    // The perf-db before the process reads it: entries of every forward solver zlocm reports, and another.
    let perf = dir.join(format!("gfx950100.{SUFFIX}.udb.txt"));
    let key = "2x5x6x6x1x1x1x1x3x2x0x0x0x1x1x0x1x1x0x0x1xNCHWxFP32xF";
    let solvers = [
        "ConvOclDirectFwd",
        "fft",
        "ConvBinWinogradRxSf3x2",
        "ConvBinWinogradRxSf2x3",
        "ConvBinWinogradRxSf2x3g1",
        "ConvDirectNaiveConvFwd",
        "GemmFwd1x1_0_1",
        "GemmFwdRest",
        "ConvAsmImplicitGemmGTCDynamicFwdXdlopsNHWC",
        "ConvHipImplicitGemmFwdXdlops",
        "ConvHipImplicitGemmGroupFwdXdlops",
    ];
    let entries: Vec<String> = solvers.iter().map(|id| format!("{id}:1")).collect();
    put(&perf, key, &(entries.join(";") + ";Kept:2"));
    let conv = Conv::new(h, 2, 5, [6, 6], 3, [1, 1], 0);
    let found = conv.find(h);
    assert_eq!(basename(dir), "gfx950100");
    let rec = record(&find_db(dir), "5-6-6-1x1-3-6-6-2-0x0-1x1-1x1-0-NCHW-FP32-F").expect("normal Find's record");
    assert!(!found.is_empty() && rec.len() >= found.len());
    let left = record(&perf, key).unwrap();
    assert!(left.iter().any(|(id, v)| id == "Kept" && v == "2"));
    for (id, _) in &rec {
        assert!(left.iter().all(|(k, _)| k != id), "{id} left in {left:?}");
    }
    assert_eq!(left.len(), solvers.len() + 1 - rec.len());
    drop(conv);
    ok(unsafe { zlocm_dnn::miopenDestroy(h) });
}
