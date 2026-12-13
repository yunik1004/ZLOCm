//! zlocm-dnn (`find_trust_verify`): `MIOPEN_FIND_MODE=TRUST_VERIFY` on gfx950 with a system find-db of the test's
//! own (`MIOPEN_SYSTEM_DB_PATH`): Find times the system record's best solution; within 15% of its recorded time
//! (here: faster) the user find-db gets the record's solutions as they are, else normal Find runs and writes its own
//! results. Fails without a CUDA device or cuDNN.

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
use zlocm_dnn::*;

const NAIVE: &str = "ConvDirectNaiveConvFwd";
const DIRECT: &str = "miopenConvolutionFwdAlgoDirect";

#[test]
fn system_records_verified() {
    let Some(h) = handle() else { return };
    let sys = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("system-db-{}", std::process::id()));
    let fdb = sys.join("gfx950100.HIP.fdb.txt");
    let (good, bad) = (conv_key(2, 4, [9, 9], 4, [3, 3], 0), conv_key(2, 4, [9, 9], 4, [3, 3], 1));
    put_quietly(&fdb, &good, &format!("{NAIVE}:100000,0,{DIRECT}"));
    put_quietly(&fdb, &bad, &format!("{NAIVE}:1e-07,0,{DIRECT}"));
    let s = sys.to_string_lossy().into_owned();
    let dir = user_db(&[("MIOPEN_SYSTEM_DB_PATH", &s), ("ZLOCM_ARCH", "gfx950"), ("MIOPEN_FIND_MODE", "trust_verify")]);
    let conv = Conv::new(h, 2, 4, [9, 9], 4, [3, 3], 0);
    let found = conv.find(h);
    assert_eq!(found, vec![(miopenConvFwdAlgorithm_t::miopenConvolutionFwdAlgoDirect, 100000.0, 0)]);
    let user = find_db(dir);
    assert_eq!(record(&user, &good).unwrap(), vec![(NAIVE.to_owned(), format!("100000,0,{DIRECT}"))]);
    let conv = Conv::new(h, 2, 4, [9, 9], 4, [3, 3], 1);
    let found = conv.find(h);
    assert!(found.iter().all(|f| f.1 > 1e-6), "{found:?}");
    let rec = record(&user, &bad).expect("normal Find's record");
    assert!(rec.iter().any(|(id, v)| id == NAIVE && !v.starts_with("1e-07")), "{rec:?}");
    drop(conv);
    ok(unsafe { miopenDestroy(h) });
    std::fs::remove_dir_all(&sys).unwrap();
}
