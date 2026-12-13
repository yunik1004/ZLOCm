//! `db`: MIOpen's text database records, floats and file names (expected values printed by libstdc++ and taken from
//! the find-db files MIOpen 7.2.4 installs).

use super::*;

#[test]
fn floats_as_ostream_writes_them() {
    let cases = [
        (0.771373f32, "0.771373"),
        (3.19093, "3.19093"),
        (1e-5, "1e-05"),
        (123456.7, "123457"),
        (1234567.0, "1.23457e+06"),
        (0.0001, "0.0001"),
        (2.5, "2.5"),
        (100.0, "100"),
        (0.1, "0.1"),
        (1e10, "1e+10"),
        (0.0, "0"),
    ];
    for (v, s) in cases {
        assert_eq!(fmt_float(v), s, "{v}");
    }
}

#[test]
fn records() {
    // An installed find-db line, parsed and written back in the map's order.
    let line = "ConvDirectNaiveConvBwd:0.771373,0,miopenConvolutionBwdDataAlgoDirect;\
                GemmBwdRest:3.19093,32768,miopenConvolutionBwdDataAlgoGEMM";
    let mut r = Record::new("1-1-1-1-1x4x4-512-1-4-4-128-0x0x0-1x1x1-1x1x1-0-NCDHW-FP32-B");
    assert!(r.parse(line));
    let e: Vec<_> = r.entries().collect();
    assert_eq!(e.len(), 2);
    let d = FindDbData::parse(r.map["GemmBwdRest"].as_str()).unwrap();
    assert_eq!(d, FindDbData { time: 3.19093, workspace: 32768, algorithm: "miopenConvolutionBwdDataAlgoGEMM".into() });
    assert_eq!(d.serialize(), "3.19093,32768,miopenConvolutionBwdDataAlgoGEMM");
    // Insertion and erasure keep libstdc++'s order.
    let mut r = Record::new("k");
    for k in ["ConvDirectNaiveConvFwd", "GemmFwdRest", "ConvBinWinogradRxSf2x3g1", "fft"] {
        r.set(k, "v".into());
    }
    r.erase("GemmFwdRest");
    r.set("ConvOclDirectFwd", "w".into());
    assert_eq!(r.line(), "k=fft:v;ConvBinWinogradRxSf2x3g1:v;ConvOclDirectFwd:w;ConvDirectNaiveConvFwd:v\n");
    // Find-db 1.0 items: the algorithm as id, the solver first among the values.
    let mut r = Record::new("k");
    r.parse("miopenConvolutionFwdAlgoDirect:ConvOclDirectFwd,0.5,0,key,more;bad;fft:1, 2,x ;fft:dup");
    assert_eq!(r.map["ConvOclDirectFwd"], "0.5,0,miopenConvolutionFwdAlgoDirect");
    assert_eq!(r.map["fft"], "1, 2,x");
    assert_eq!(r.map.len(), 2);
    assert_eq!(Record::new("k").line(), "");
}

#[test]
fn basenames() {
    assert_eq!(basename("gfx950:sramecc+:xnack-", 256), "gfx950100");
    assert_eq!(basename("gfx950:sramecc+:xnack-", 32), "gfx950_32");
    assert_eq!(basename("gfx90a:sramecc+:xnack+", 104), "gfx90a_xnack68");
    assert_eq!(basename("gfx1250", 64), "gfx1250_64");
}

#[test]
fn record_as_miopen_wrote_it() {
    // A line MIOpen 7.2.4 wrote to a user find-db on gfx950, and an order of `SetValues` that gives it (std::hash
    // buckets 2, 4, 0, 10, 6, 0 of 13).
    let line = "16-32-32-3x3-32-32-32-8-1x1-1x1-1x1-0-NCHW-FP32-F=\
        ConvBinWinogradRxSf2x3g1:2.13751,0,miopenConvolutionFwdAlgoWinograd;\
        ConvBinWinogradRxSf3x2:3.94985,0,miopenConvolutionFwdAlgoWinograd;\
        ConvHipImplicitGemmGroupFwdXdlops:1.71395,1591296,miopenConvolutionFwdAlgoImplicitGEMM;\
        ConvAsmImplicitGemmGTCDynamicFwdXdlopsNHWC:0.481408,1591296,miopenConvolutionFwdAlgoImplicitGEMM;\
        GemmFwdRest:9.68742,589824,miopenConvolutionFwdAlgoGEMM;\
        ConvDirectNaiveConvFwd:0.519291,0,miopenConvolutionFwdAlgoDirect\n";
    let (key, contents) = line.trim_end().split_once('=').unwrap();
    let mut read = Record::new(key);
    read.parse(contents);
    let mut r = Record::new(key);
    let order = [
        "ConvDirectNaiveConvFwd",
        "GemmFwdRest",
        "ConvAsmImplicitGemmGTCDynamicFwdXdlopsNHWC",
        "ConvBinWinogradRxSf3x2",
        "ConvBinWinogradRxSf2x3g1",
        "ConvHipImplicitGemmGroupFwdXdlops",
    ];
    for id in order {
        let d = FindDbData::parse(&read.map[id]).unwrap();
        r.set(id, d.serialize());
    }
    assert_eq!(r.line(), line);
}
