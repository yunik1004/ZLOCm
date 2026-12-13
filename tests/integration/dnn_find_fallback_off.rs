//! zlocm-dnn (`find_fallback_off`): `MIOPEN_DEBUG_CONV_IMMED_FALLBACK=0`: with no find-db record immediate mode has
//! no solutions (`miopenConvolutionForwardGetSolutionCount` is `miopenStatusNotImplemented`); once Find wrote the
//! record, its solutions. Fails without a CUDA device or cuDNN.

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
fn immediate_fallback_disabled() {
    let Some(h) = handle() else { return };
    user_db(&[("MIOPEN_DEBUG_CONV_IMMED_FALLBACK", "0")]);
    let conv = Conv::new(h, 2, 4, [9, 9], 4, [3, 3], 0);
    assert_eq!(conv.try_count(h), Err(miopenStatus_t::miopenStatusNotImplemented));
    conv.find_mode(miopenConvolutionFindMode_t::miopenConvolutionFindModeNormal);
    assert!(!conv.find(h).is_empty());
    assert!(conv.count(h) > 0);
    drop(conv);
    ok(unsafe { miopenDestroy(h) });
}
