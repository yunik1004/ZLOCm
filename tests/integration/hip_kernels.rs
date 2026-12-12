//! gfx950 (or, with ZLOCM_ARCH=gfx1250, gfx1250) kernels compiled by ROCm's hipcc (tests/data/kernels), loaded with
//! hipModuleLoadData and run on this machine's NVIDIA GPU through zlocm's PTX translation; results are checked against
//! the same computation on the CPU. Each test returns early, passing, when no CUDA device is present.

#![allow(clippy::macro_metavars_in_unsafe)]

mod common;

use amdhip64::*;
use common::*;
use std::ffi::c_void;
use std::ptr::null_mut;
use zlocm_hip_sys::{hipDeviceProp_tR0600, hipErrorInvalidConfiguration, hipErrorInvalidValue, hipSuccess};

#[test]
fn add_one_with_a_partial_last_wave() {
    if !have_device() {
        return;
    }
    // 1000 elements in blocks of 256: the last block has active lanes in its first wave only partly.
    let n = 1000i32;
    let input: Vec<f32> = (0..n).map(|i| i as f32 * 0.5 - 7.0).collect();
    let (mut out, mut inp, mut n_) = (upload(&vec![-1f32; n as usize + 24]), upload(&input), n);
    run(function("add_one"), [4, 1, 1], [256, 1, 1], &mut [arg(&mut out), arg(&mut inp), arg(&mut n_)]);
    let got: Vec<f32> = download(out, n as usize + 24);
    for i in 0..n as usize {
        assert_eq!(got[i], input[i] + 1.0, "element {i}");
    }
    assert!(got[n as usize..].iter().all(|&x| x == -1.0), "past n untouched");
    ok!(hipFree(inp));
}

#[test]
fn saxpy_grid_stride_loop() {
    if !have_device() {
        return;
    }
    // Fewer threads than elements: every thread loops, and lanes leave the loop at different trips.
    let n = 10_000i32;
    let x: Vec<f32> = (0..n).map(|i| (i % 97) as f32).collect();
    let y: Vec<f32> = (0..n).map(|i| (i % 13) as f32 - 6.0).collect();
    let (mut a, mut xp, mut yp, mut n_) = (2.5f32, upload(&x), upload(&y), n);
    run(function("saxpy"), [3, 1, 1], [192, 1, 1], &mut [arg(&mut a), arg(&mut xp), arg(&mut yp), arg(&mut n_)]);
    let got: Vec<f32> = download(yp, n as usize);
    for i in 0..n as usize {
        assert_eq!(got[i], 2.5f32.mul_add(x[i], y[i]), "element {i}");
    }
    ok!(hipFree(xp));
}

#[test]
fn two_dimensional_indices() {
    if !have_device() {
        return;
    }
    // 16x8 blocks (two waves each), 4x3 of them: work-item y comes from the packed v0.
    let (w, h) = (64usize, 24usize);
    let (mut out, mut width) = (upload(&vec![0i32; w * h]), w as i32);
    run(function("index_2d"), [4, 3, 1], [16, 8, 1], &mut [arg(&mut out), arg(&mut width)]);
    let got: Vec<i32> = download(out, w * h);
    for y in 0..h {
        for x in 0..w {
            assert_eq!(got[y * w + x], (x * 1000 + y) as i32, "({x}, {y})");
        }
    }
}

#[test]
fn nested_divergence() {
    if !have_device() {
        return;
    }
    let data: Vec<i32> = (0..777).map(|i| (i * 37 % 301) - 150).collect();
    let (mut p, mut n) = (upload(&data), data.len() as i32);
    run(function("clamp_diverge"), [2, 1, 1], [512, 1, 1], &mut [arg(&mut p), arg(&mut n)]);
    let got: Vec<i32> = download(p, data.len());
    let want = |v: i32| {
        if v < 0 {
            -v * 2
        } else if v > 100 {
            100
        } else {
            v + 7
        }
    };
    for (i, (&g, &d)) in got.iter().zip(&data).enumerate() {
        assert_eq!(g, want(d), "element {i} ({d})");
    }
}

#[test]
fn occupancy() {
    if !have_device() {
        return;
    }
    let f = function("add_one");
    let (mut grid, mut block, mut n) = (0, 0, 0);
    ok!(hipModuleOccupancyMaxPotentialBlockSize(&mut grid, &mut block, f, 0, 0));
    assert!((lanes() as i32..=1024).contains(&block) && block % lanes() as i32 == 0, "block {block}");
    assert!(grid > 0);
    ok!(hipModuleOccupancyMaxPotentialBlockSize(&mut grid, &mut block, f, 0, 128));
    assert!(block <= 128, "block {block}");
    ok!(hipModuleOccupancyMaxActiveBlocksPerMultiprocessor(&mut n, f, 256, 0));
    assert!(n > 0);
}

/// Launches zlocm refuses itself, before CUDA sees them: a grid of more than 2^32 work-items in a dimension (the
/// dispatch packet's size), a workgroup over 1024, no arguments for a kernel that has some, more LDS than the
/// architecture has. All the architecture's LDS is fine, though more than a block can have on the GPU (it is in
/// global memory then).
#[test]
fn bad_launches_are_refused() {
    if !have_device() {
        return;
    }
    let f = function("add_one");
    let (mut out, mut inp, mut n) = (upload(&[0f32; 4]), upload(&[0f32; 4]), 4i32);
    let mut args = [arg(&mut out), arg(&mut inp), arg(&mut n)];
    let launch = |grid: u32, block: u32, lds: u32, args: *mut *mut c_void| unsafe {
        hipModuleLaunchKernel(f, grid, 1, 1, block, 1, 1, lds, null_mut(), args, null_mut())
    };
    assert_eq!(launch(u32::MAX / 64, 256, 0, args.as_mut_ptr()), hipErrorInvalidConfiguration);
    assert_eq!(launch(1, 2048, 0, args.as_mut_ptr()), hipErrorInvalidConfiguration);
    assert_eq!(launch(1, 256, 0, null_mut()), hipErrorInvalidValue);
    assert_eq!(launch(1, 256, 1 << 30, args.as_mut_ptr()), hipErrorInvalidValue);
    // Nothing was left broken: a good launch runs, with 64 KiB of LDS (above CUDA's 48 KiB default), and with all
    // of the architecture's.
    assert_eq!(launch(1, 256, 64 << 10, args.as_mut_ptr()), hipSuccess);
    let mut props = hipDeviceProp_tR0600::default();
    ok!(hipGetDevicePropertiesR0600(&mut props, 0));
    assert_eq!(launch(1, 256, props.sharedMemPerBlock as u32 + 4, args.as_mut_ptr()), hipErrorInvalidValue);
    assert_eq!(launch(1, 256, props.sharedMemPerBlock as u32, args.as_mut_ptr()), hipSuccess);
    ok!(hipDeviceSynchronize());
    ok!(hipFree(out));
    ok!(hipFree(inp));
}
