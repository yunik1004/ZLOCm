//! zlocm-dnn (`find_ws_update`): `MIOPEN_FIND_CONV_INSUFFICIENT_WORKSPACE_ALLOW_FINDDB_UPDATE=1`: normal Find without
//! a workspace leaves out the solvers that need one and still writes the user find-db (without the variable the
//! record is not written, `find_db`'s `insufficient_workspace`). Fails without a CUDA device or cuDNN.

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
fn insufficient_workspace_stored() {
    let Some(h) = handle() else { return };
    let dir = user_db(&[("MIOPEN_FIND_CONV_INSUFFICIENT_WORKSPACE_ALLOW_FINDDB_UPDATE", "1")]);
    let conv = Conv::new(h, 4, 32, [28, 28], 32, [3, 3], 1);
    assert!(conv.ws_size > 0);
    conv.find_mode(miopenConvolutionFindMode_t::miopenConvolutionFindModeNormal);
    let found = conv.find_in(h, std::ptr::null_mut(), 0);
    assert!(found.iter().all(|f| f.2 == 0), "{found:?}");
    let rec = record(&find_db(dir), &conv_key(4, 32, [28, 28], 32, [3, 3], 1)).expect("the record");
    assert!(rec.iter().all(|(_, v)| v.split(',').nth(1) == Some("0")), "{rec:?}");
    drop(conv);
    ok(unsafe { miopenDestroy(h) });
}
