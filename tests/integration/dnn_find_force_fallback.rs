//! zlocm-dnn (`find_force_fallback`): `MIOPEN_DEBUG_FORCE_IMMED_MODE_FALLBACK=1`: hybrid Find takes the immediate
//! fallback's best solution (without a find-db record) rather than run normal Find, and writes nothing. Fails
//! without a CUDA device or cuDNN.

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
fn hybrid_find_takes_fallback() {
    let Some(h) = handle() else { return };
    let dir = user_db(&[("MIOPEN_DEBUG_FORCE_IMMED_MODE_FALLBACK", "1")]);
    let conv = Conv::new(h, 2, 4, [9, 9], 4, [3, 3], 0);
    let best = conv.solutions(h, 1);
    for mode in [
        miopenConvolutionFindMode_t::miopenConvolutionFindModeHybrid,
        miopenConvolutionFindMode_t::miopenConvolutionFindModeDynamicHybrid,
    ] {
        conv.find_mode(mode);
        let found = conv.find(h);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].1, best[0].1);
    }
    assert!(db_file(dir, &format!("{SUFFIX}.ufdb.txt")).is_none_or(|f| lines(&f).is_empty()));
    drop(conv);
    ok(unsafe { miopenDestroy(h) });
}
