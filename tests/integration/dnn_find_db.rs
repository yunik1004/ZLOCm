//! zlocm-dnn (`find_db`): MIOpen's user find-db as convolution Find and immediate mode use it, in a user database
//! directory of the test's own (`MIOPEN_USER_DB_PATH`): Find writes the problem's record under MIOpen's key; hybrid
//! modes take its best solution on any handle, normal mode uses it on the handle that prepared its solvers and
//! regenerates it otherwise; immediate mode counts and returns the record's solutions; fast mode uses the record or
//! the fallback without writing; the handle's `DbClean` tuning policy removes the found solvers' perf-db entries. Fails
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
use miopenConvFwdAlgorithm_t::*;
use miopenConvolutionFindMode_t::*;
use zlocm_dnn::*;

/// The forward algorithm a find-db algorithm name stands for.
fn algo(name: &str) -> u32 {
    match name {
        "miopenConvolutionFwdAlgoGEMM" => miopenConvolutionFwdAlgoGEMM,
        "miopenConvolutionFwdAlgoDirect" => miopenConvolutionFwdAlgoDirect,
        "miopenConvolutionFwdAlgoFFT" => miopenConvolutionFwdAlgoFFT,
        "miopenConvolutionFwdAlgoWinograd" => miopenConvolutionFwdAlgoWinograd,
        "miopenConvolutionFwdAlgoImplicitGEMM" => miopenConvolutionFwdAlgoImplicitGEMM,
        n => panic!("{n}"),
    }
}

/// Each result of Find is the best entry of its algorithm in the record, in the order of their times.
fn from_record(found: &[(u32, f32, usize)], rec: &[(String, String)]) {
    assert!(!found.is_empty());
    assert!(found.windows(2).all(|w| w[0].1 <= w[1].1), "{found:?}");
    for &(a, time, ws) in found {
        let mut best: Option<(f32, usize, &str)> = None;
        for (_, v) in rec {
            let f: Vec<&str> = v.split(',').collect();
            let t: f32 = f[0].parse().unwrap();
            if algo(f[2]) == a && best.is_none_or(|b| t < b.0) {
                best = Some((t, f[1].parse().unwrap(), f[0]));
            }
        }
        let (_, w, s) = best.expect("an entry of the algorithm");
        assert!(same_time(time, s) && ws == w, "{time} {ws} against {s} {w}");
    }
}

#[test]
fn find_writes_and_reuses_records() {
    let Some(h) = handle() else { return };
    let dir = user_db(&[]);
    // The problem of a record MIOpen 7.2.4 wrote on gfx950, and its key.
    let key = "16-32-32-3x3-32-32-32-8-1x1-1x1-1x1-0-NCHW-FP32-F";
    let conv = Conv::new(h, 8, 16, [32, 32], 32, [3, 3], 1);
    let found = conv.find(h);
    let db = find_db(dir);
    let rec = record(&db, key).expect("the problem's record");
    for (id, v) in &rec {
        let f: Vec<&str> = v.split(',').collect();
        assert_eq!(f.len(), 3, "{id}:{v}");
        algo(f[2]);
        assert!(f[0].parse::<f32>().unwrap() >= 0.0 && f[1].parse::<usize>().is_ok());
    }
    assert!(rec.iter().any(|(id, _)| id == "ConvDirectNaiveConvFwd"));
    from_record(&found, &rec);

    // Hybrid modes take a record's best solution, on any handle.
    let mut h2 = std::ptr::null_mut();
    ok(unsafe { miopenCreate(&mut h2) });
    let naive = rec.iter().position(|(id, _)| id == "ConvDirectNaiveConvFwd").unwrap();
    let mut fixed: Vec<String> =
        rec.iter().map(|(id, v)| format!("{id}:7.5,{}", v.split_once(',').unwrap().1)).collect();
    fixed[naive] = "ConvDirectNaiveConvFwd:1.25,0,miopenConvolutionFwdAlgoDirect".into();
    // The process keeps the file as it read it until `<file>.time` records a later write.
    let time = std::path::PathBuf::from(format!("{}.time", db.display()));
    assert!(std::fs::read_to_string(&time).unwrap().parse::<u64>().unwrap() <= steady_now());
    put_quietly(&db, key, &fixed.join(";"));
    assert_ne!(conv.find(h2), [(miopenConvolutionFwdAlgoDirect, 1.25, 0)]);
    put(&db, key, &fixed.join(";"));
    assert_eq!(conv.find(h2), [(miopenConvolutionFwdAlgoDirect, 1.25, 0)]);

    // Immediate mode: the record's entries, by time.
    assert_eq!(conv.count(h), rec.len());
    let sols = conv.solutions(h, 16);
    assert_eq!(sols.len(), rec.len());
    assert_eq!((sols[0].0, sols[0].1), (85, 1.25));
    assert!(sols[1..].iter().all(|s| s.1 == 7.5));
    assert_eq!(conv.solutions(h, 1).len(), 1);

    // Normal mode uses a record when the handle has prepared each of its solvers (Find prepared the best of each
    // algorithm), and runs and writes the record again otherwise.
    conv.find_mode(miopenConvolutionFindModeNormal);
    // The entry of each result's algorithm and time, when only one has them (of equal times, Find prepared one).
    let best: Vec<String> = found
        .iter()
        .filter_map(|r| {
            let mut m = rec.iter().filter(|(_, v)| {
                let f: Vec<&str> = v.split(',').collect();
                r.0 == algo(f[2]) && same_time(r.1, f[0])
            });
            let first = m.next();
            if m.next().is_some() { None } else { first }
        })
        .map(|(id, v)| format!("{id}:7.5,{}", v.split_once(',').unwrap().1))
        .collect();
    assert!(!best.is_empty(), "{rec:?} {found:?}");
    put(&db, key, &best.join(";"));
    let again = conv.find(h);
    assert!(again.len() == best.len() && again.iter().all(|f| f.1 == 7.5), "{again:?}");
    // With an entry of a solver the handle has not prepared (ConvOclDirectFwd, which never applies on gfx950), normal
    // Find runs again.
    let unprepared = format!("{};ConvOclDirectFwd:7.5,0,miopenConvolutionFwdAlgoDirect", fixed.join(";"));
    put(&db, key, &unprepared);
    let found = conv.find(h);
    let rec = record(&db, key).unwrap();
    assert!(rec.iter().all(|(_, v)| !v.starts_with("7.5,")) && !found.is_empty());
    from_record(&found, &rec);
    put(&db, key, &best.join(";"));
    let found = conv.find(h2);
    let rec = record(&db, key).unwrap();
    assert!(rec.iter().all(|(_, v)| !v.starts_with("7.5,")) && !found.is_empty());
    from_record(&found, &rec);
    assert_eq!(lines(&db).iter().filter(|l| l.starts_with(&format!("{key}="))).count(), 1);
    ok(unsafe { miopenDestroy(h2) });
    drop(conv);
    ok(unsafe { miopenDestroy(h) });
}

#[test]
fn immediate_mode_and_find_modes() {
    let Some(h) = handle() else { return };
    let dir = user_db(&[]);
    // Hybrid mode without a record: Find runs and writes one.
    let other = Conv::new(h, 2, 3, [10, 9], 4, [3, 3], 0);
    other.find_mode(miopenConvolutionFindModeHybrid);
    assert!(!other.find(h).is_empty());
    let db = find_db(dir);
    assert!(record(&db, "3-10-9-3x3-4-8-7-2-0x0-1x1-1x1-0-NCHW-FP32-F").is_some());
    // Fast mode without a record: the fallback's best solution, nothing written.
    let conv = Conv::new(h, 2, 3, [9, 9], 4, [3, 3], 0);
    let key = "3-9-9-3x3-4-7-7-2-0x0-1x1-1x1-0-NCHW-FP32-F";
    conv.find_mode(miopenConvolutionFindModeFast);
    assert_eq!(conv.find(h).len(), 1);
    assert!(record(&db, key).is_none());
    // A record: an unknown solver, a solver of another direction, and two of this one. Immediate mode counts every
    // entry and returns the valid, applicable ones by time; fast mode returns the best.
    put(
        &db,
        key,
        "NoSuchSolver:0.5,0,miopenConvolutionFwdAlgoGEMM;\
         ConvDirectNaiveConvBwd:0.6,0,miopenConvolutionFwdAlgoDirect;\
         GemmFwdRest:3,4096,miopenConvolutionFwdAlgoGEMM;\
         ConvDirectNaiveConvFwd:2,0,miopenConvolutionFwdAlgoDirect",
    );
    assert_eq!(conv.count(h), 4);
    assert_eq!(conv.solutions(h, 8), [(85, 2.0, 0), (91, 3.0, 4096)]);
    assert_eq!(conv.solutions(h, 1), [(85, 2.0, 0)]);
    assert_eq!(conv.find(h), [(miopenConvolutionFwdAlgoDirect, 2.0, 0)]);
    drop((conv, other));
    ok(unsafe { miopenDestroy(h) });
}

#[test]
fn db_clean_policy() {
    let Some(h) = handle() else { return };
    let dir = user_db(&[]);
    let conv = Conv::new(h, 2, 5, [6, 6], 3, [1, 1], 0);
    let found = conv.find(h);
    assert!(!found.is_empty());
    let base = basename(dir);
    let rec = record(&find_db(dir), "5-6-6-1x1-3-6-6-2-0x0-1x1-1x1-0-NCHW-FP32-F").unwrap();
    // A perf-db with entries of the found solvers and others, under the problem's key and another.
    let perf = dir.join(format!("{base}.{SUFFIX}.udb.txt"));
    let key = "2x5x6x6x1x1x1x1x3x2x0x0x0x1x1x0x1x1x0x0x1xNCHWxFP32xF";
    let mut entries: Vec<String> = rec.iter().map(|(id, _)| format!("{id}:1,2,3")).collect();
    entries.push("ConvAsm1x1U:16,16,4,64".into());
    put(&perf, "other", "ConvDirectNaiveConvFwd:1");
    put(&perf, key, &entries.join(";"));
    // DbClean on a handle that prepared nothing: normal Find runs and removes its solvers' entries of the problem.
    let mut h2 = std::ptr::null_mut();
    ok(unsafe { miopenCreate(&mut h2) });
    ok(unsafe { miopenSetTuningPolicy(h2, miopenTuningPolicy_t::miopenTuningPolicyDbClean) });
    conv.find_mode(miopenConvolutionFindModeNormal);
    conv.find(h2);
    assert_eq!(record(&perf, key).unwrap(), [("ConvAsm1x1U".to_owned(), "16,16,4,64".to_owned())]);
    assert!(record(&perf, "other").is_some());
    ok(unsafe { miopenDestroy(h2) });
    drop(conv);
    ok(unsafe { miopenDestroy(h) });
}

#[test]
fn insufficient_workspace_not_stored() {
    let Some(h) = handle() else { return };
    let dir = user_db(&[]);
    let conv = Conv::new(h, 4, 32, [28, 28], 32, [3, 3], 1);
    assert!(conv.ws_size > 0);
    conv.find_mode(miopenConvolutionFindModeNormal);
    let found = conv.find_in(h, std::ptr::null_mut(), 0);
    assert!(!found.is_empty() && found.iter().all(|f| f.2 == 0), "{found:?}");
    let key = conv_key(4, 32, [28, 28], 32, [3, 3], 1);
    assert!(db_file(dir, &format!("{SUFFIX}.ufdb.txt")).is_none_or(|f| record(&f, &key).is_none()));
    // With the workspace, the record.
    assert!(!conv.find(h).is_empty());
    assert!(record(&find_db(dir), &key).is_some());
    drop(conv);
    ok(unsafe { miopenDestroy(h) });
}

#[test]
fn fusion_fast_mode() {
    let Some(h) = handle() else { return };
    let dir = user_db(&[]);
    // Fast fusion find mode (the default): the immediate fallback, nothing written.
    let plan = BnPlan::new();
    ok(plan.compile(h));
    let conv = Conv::new(h, 1, 2, [5, 5], 2, [1, 1], 0);
    conv.find(h);
    drop(conv);
    let db = fusion_db(dir, &basename(dir));
    assert!(record(&db, BnPlan::KEY).is_none());
    // A record decides on a handle that has not compiled the plan: here one naming a solver that does not take it.
    put(&db, BnPlan::KEY, "ConvCKIgemmFwdBiasActivFused:1,0,miopenConvolutionFwdAlgoImplicitGEMM");
    let h2 = handle().unwrap();
    assert_eq!(plan.compile(h2), miopenStatus_t::miopenStatusUnsupportedOp);
    put(&db, BnPlan::KEY, "BnFwdInferActivationFused:1,0,miopenConvolutionFwdAlgoDirect");
    let h3 = handle().unwrap();
    ok(plan.compile(h3));
    drop(plan);
    for h in [h, h2, h3] {
        ok(unsafe { miopenDestroy(h) });
    }
}
