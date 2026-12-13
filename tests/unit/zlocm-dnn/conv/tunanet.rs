//! `conv::tunanet`: MIOpen's gfx942 TunaNet model (`tests/data/miopen/`) evaluated as frugally-deep evaluates it,
//! checked against the test cases frugally-deep stored in the model file (and verifies at load), and the model's
//! ranking of a problem.

use super::*;

fn dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/miopen")
}

#[test]
fn json() {
    let v = parse_json(r#" {"a": [1, -2.5e1, "x\"A", true, null], "b": {}} "#).unwrap();
    assert_eq!(v.at("a").unwrap().array().unwrap()[1], Value::Float(-25.0));
    assert_eq!(v.at("a").unwrap().array().unwrap()[2], Value::str("x\"A"));
    assert!(parse_json("[1,]").is_err() && parse_json("{} x").is_err());
}

#[test]
fn network_matches_frugally_deep_tests() {
    let text = std::fs::read_to_string(dir().join("gfx942.tn.model")).unwrap();
    let model = parse_json(&text).unwrap();
    let net = Network::parse(&model).unwrap();
    let tests = model.at("tests").unwrap().array().unwrap();
    assert!(!tests.is_empty());
    for t in tests {
        let x = floats(t.at("inputs").unwrap().array().unwrap()[0].at("values").unwrap()).unwrap();
        let want = floats(t.at("outputs").unwrap().array().unwrap()[0].at("values").unwrap()).unwrap();
        let got = net.predict(&x).unwrap();
        assert_eq!(got.len(), want.len());
        for (g, w) in got.iter().zip(&want) {
            assert!((g - w).abs() <= 1e-4 * w.abs().max(1.0), "{got:?} against {want:?}");
        }
    }
}

/// KernelTuningNet's encoders and decoders (dense, LSTM and embedding layers, several inputs and outputs) and the
/// 3-dimensional CK solvers' candidate-selection encoders, against the test case frugally-deep stored in each.
#[test]
fn ck_models_match_frugally_deep_tests() {
    let mut names = Vec::new();
    for d in ["Fwd", "Bwd", "Wrw"] {
        for part in ["encoder", "decoder"] {
            names.push(format!("gfx942_ConvHipIgemmGroup{d}Xdlops_{part}.ktn.model"));
        }
        for part in ["input_encoder", "kernel_config_encoder"] {
            names.push(format!("gfx950_ConvHipImplicitGemm3DGroup{d}Xdlops_{part}.tn.model"));
        }
    }
    let tensor = |v: &Value| {
        let shape = v.at("shape").unwrap().array().unwrap();
        let width: usize = shape.last().unwrap().as_().unwrap();
        Tensor { v: floats(v.at("values").unwrap()).unwrap(), width }
    };
    for name in names {
        let model = parse_json(&std::fs::read_to_string(dir().join(&name)).unwrap()).unwrap();
        let net = Network::parse(&model).unwrap();
        let tests = model.at("tests").unwrap().array().unwrap();
        assert!(!tests.is_empty(), "{name}");
        for t in tests {
            let xs: Vec<Tensor> = t.at("inputs").unwrap().array().unwrap().iter().map(tensor).collect();
            let want: Vec<Tensor> = t.at("outputs").unwrap().array().unwrap().iter().map(tensor).collect();
            let got = net.predict_all(&xs).unwrap();
            assert_eq!(got.len(), want.len(), "{name}");
            for (g, w) in got.iter().zip(&want) {
                assert_eq!(g.v.len(), w.v.len(), "{name}");
                for (a, b) in g.v.iter().zip(&w.v) {
                    assert!((a - b).abs() <= 1e-4 * b.abs().max(1.0), "{name}: {:?} against {:?}", g.v, w.v);
                }
            }
        }
    }
}

#[test]
fn gfx950_ranks_with_gfx942_model() {
    let m = model(&dir(), "gfx950").expect("gfx942's model");
    assert_eq!(m.solver_names().count(), 23);
    let f = Features {
        spatial: 2,
        c: 64,
        ihw: [56, 56],
        k: 64,
        ohw: [56, 56],
        fil: [3, 3],
        pad: [1, 1],
        stride: [1, 1],
        dil: [1, 1],
        n: 32,
        layout: "NCHW".into(),
        dtype: miopenFloat,
        dir: "F",
        groups: 1,
    };
    assert!(m.takes(&f));
    let ranked = m.rank(&f).unwrap();
    // Every solver the metadata names is in MIOpen 7.2.4's registry.
    assert_eq!(ranked.len(), 23);
    let mut sorted = ranked.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), 23);
    assert!(!m.takes(&Features { stride: [1, 2], ..f }));
    // No model files: no model, as MIOpen's load failure.
    assert!(model(std::path::Path::new("/nonexistent"), "gfx950").is_none());
}
