//! zlocm-dnn (`find_db_disabled`): `MIOPEN_DEBUG_DISABLE_FIND_DB=1`: Find runs every time and neither reads nor
//! writes a find-db; immediate mode answers from the fallback. Fails without a CUDA device or cuDNN.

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
fn find_db_disabled() {
    let Some(h) = handle() else { return };
    let dir = user_db(&[("MIOPEN_DEBUG_DISABLE_FIND_DB", "1")]);
    let conv = Conv::new(h, 2, 5, [6, 6], 3, [1, 1], 0);
    assert!(!conv.find(h).is_empty());
    assert!(db_file(dir, ".ufdb.txt").is_none());
    let n = conv.count(h);
    assert!(n > 0 && conv.solutions(h, n).len() == n);
    drop(conv);
    ok(unsafe { zlocm_dnn::miopenDestroy(h) });
}
