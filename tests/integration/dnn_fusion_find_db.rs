//! zlocm-dnn (`fusion_find_db`): `MIOPEN_FIND_MODE_FUSION=NORMAL` on gfx950 (`ZLOCM_ARCH`): compiling a fusion plan
//! runs normal Find, which writes the plan's record (each applicable solver's time) to the user's fusion find-db
//! (`<base>.HIP.3_5_1_dabb6df2b9.fusion.ufdb.txt`) under MIOpen's key; another handle uses the record once its solvers
//! are prepared, and the handle that compiled reuses its fusion invoker. Fails without a CUDA device or cuDNN.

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

#[test]
fn normal_find_writes_fusion_record() {
    let Some(h) = handle() else { return };
    let dir = user_db(&[("MIOPEN_FIND_MODE_FUSION", "normal"), ("ZLOCM_ARCH", "gfx950")]);
    let plan = BnPlan::new();
    ok(plan.compile(h));
    let db = fusion_db(dir, "gfx950100");
    let rec = record(&db, BnPlan::KEY).expect("the plan's record");
    assert_eq!(rec.len(), 1, "{rec:?}");
    assert_eq!(rec[0].0, "BnFwdInferActivationFused");
    let v: Vec<&str> = rec[0].1.split(',').collect();
    assert!(v[0].parse::<f32>().unwrap() > 0.0 && v[1] == "0" && v[2] == "miopenConvolutionFwdAlgoDirect", "{v:?}");
    // Compiling again on the handle, or another plan of the same configuration, finds nothing new.
    let before = lines(&db);
    ok(plan.compile(h));
    let again = BnPlan::new();
    ok(again.compile(h));
    assert_eq!(lines(&db), before);
    drop((plan, again));
    ok(unsafe { miopenDestroy(h) });
}
