//! The signal operations of every memory order (each acts sequentially consistent), generated as ROCr's
//! `hsa.cpp` lists them.

use crate::signal::{load, modify, silent_store, store};
use std::sync::atomic::Ordering::SeqCst;
use zlocm_hsa_sys::*;

pub fn hsa_signal_add_relaxed(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_add(value, SeqCst));
}

pub fn hsa_signal_subtract_relaxed(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_sub(value, SeqCst));
}

pub fn hsa_signal_and_relaxed(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_and(value, SeqCst));
}

pub fn hsa_signal_or_relaxed(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_or(value, SeqCst));
}

pub fn hsa_signal_xor_relaxed(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_xor(value, SeqCst));
}

pub fn hsa_signal_exchange_relaxed(signal: hsa_signal_t, value: hsa_signal_value_t) -> hsa_signal_value_t {
    modify(signal, |v| v.swap(value, SeqCst))
}

pub fn hsa_signal_cas_relaxed(
    signal: hsa_signal_t,
    expected: hsa_signal_value_t,
    value: hsa_signal_value_t,
) -> hsa_signal_value_t {
    modify(signal, |v| v.compare_exchange(expected, value, SeqCst, SeqCst).unwrap_or_else(|x| x))
}

pub fn hsa_signal_load_relaxed(signal: hsa_signal_t) -> hsa_signal_value_t {
    load(signal)
}

pub fn hsa_signal_store_relaxed(signal: hsa_signal_t, value: hsa_signal_value_t) {
    store(signal, value)
}

pub fn hsa_signal_silent_store_relaxed(signal: hsa_signal_t, value: hsa_signal_value_t) {
    silent_store(signal, value)
}

pub fn hsa_signal_add_acquire(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_add(value, SeqCst));
}

pub fn hsa_signal_subtract_acquire(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_sub(value, SeqCst));
}

pub fn hsa_signal_and_acquire(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_and(value, SeqCst));
}

pub fn hsa_signal_or_acquire(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_or(value, SeqCst));
}

pub fn hsa_signal_xor_acquire(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_xor(value, SeqCst));
}

pub fn hsa_signal_exchange_acquire(signal: hsa_signal_t, value: hsa_signal_value_t) -> hsa_signal_value_t {
    modify(signal, |v| v.swap(value, SeqCst))
}

pub fn hsa_signal_cas_acquire(
    signal: hsa_signal_t,
    expected: hsa_signal_value_t,
    value: hsa_signal_value_t,
) -> hsa_signal_value_t {
    modify(signal, |v| v.compare_exchange(expected, value, SeqCst, SeqCst).unwrap_or_else(|x| x))
}

pub fn hsa_signal_load_acquire(signal: hsa_signal_t) -> hsa_signal_value_t {
    load(signal)
}

pub fn hsa_signal_add_release(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_add(value, SeqCst));
}

pub fn hsa_signal_subtract_release(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_sub(value, SeqCst));
}

pub fn hsa_signal_and_release(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_and(value, SeqCst));
}

pub fn hsa_signal_or_release(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_or(value, SeqCst));
}

pub fn hsa_signal_xor_release(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_xor(value, SeqCst));
}

pub fn hsa_signal_exchange_release(signal: hsa_signal_t, value: hsa_signal_value_t) -> hsa_signal_value_t {
    modify(signal, |v| v.swap(value, SeqCst))
}

pub fn hsa_signal_cas_release(
    signal: hsa_signal_t,
    expected: hsa_signal_value_t,
    value: hsa_signal_value_t,
) -> hsa_signal_value_t {
    modify(signal, |v| v.compare_exchange(expected, value, SeqCst, SeqCst).unwrap_or_else(|x| x))
}

pub fn hsa_signal_store_release(signal: hsa_signal_t, value: hsa_signal_value_t) {
    store(signal, value)
}

pub fn hsa_signal_add_acq_rel(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_add(value, SeqCst));
}

pub fn hsa_signal_subtract_acq_rel(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_sub(value, SeqCst));
}

pub fn hsa_signal_and_acq_rel(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_and(value, SeqCst));
}

pub fn hsa_signal_or_acq_rel(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_or(value, SeqCst));
}

pub fn hsa_signal_xor_acq_rel(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_xor(value, SeqCst));
}

pub fn hsa_signal_exchange_acq_rel(signal: hsa_signal_t, value: hsa_signal_value_t) -> hsa_signal_value_t {
    modify(signal, |v| v.swap(value, SeqCst))
}

pub fn hsa_signal_cas_acq_rel(
    signal: hsa_signal_t,
    expected: hsa_signal_value_t,
    value: hsa_signal_value_t,
) -> hsa_signal_value_t {
    modify(signal, |v| v.compare_exchange(expected, value, SeqCst, SeqCst).unwrap_or_else(|x| x))
}

pub fn hsa_signal_add_scacquire(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_add(value, SeqCst));
}

pub fn hsa_signal_subtract_scacquire(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_sub(value, SeqCst));
}

pub fn hsa_signal_and_scacquire(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_and(value, SeqCst));
}

pub fn hsa_signal_or_scacquire(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_or(value, SeqCst));
}

pub fn hsa_signal_xor_scacquire(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_xor(value, SeqCst));
}

pub fn hsa_signal_exchange_scacquire(signal: hsa_signal_t, value: hsa_signal_value_t) -> hsa_signal_value_t {
    modify(signal, |v| v.swap(value, SeqCst))
}

pub fn hsa_signal_cas_scacquire(
    signal: hsa_signal_t,
    expected: hsa_signal_value_t,
    value: hsa_signal_value_t,
) -> hsa_signal_value_t {
    modify(signal, |v| v.compare_exchange(expected, value, SeqCst, SeqCst).unwrap_or_else(|x| x))
}

pub fn hsa_signal_load_scacquire(signal: hsa_signal_t) -> hsa_signal_value_t {
    load(signal)
}

pub fn hsa_signal_add_screlease(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_add(value, SeqCst));
}

pub fn hsa_signal_subtract_screlease(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_sub(value, SeqCst));
}

pub fn hsa_signal_and_screlease(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_and(value, SeqCst));
}

pub fn hsa_signal_or_screlease(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_or(value, SeqCst));
}

pub fn hsa_signal_xor_screlease(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_xor(value, SeqCst));
}

pub fn hsa_signal_exchange_screlease(signal: hsa_signal_t, value: hsa_signal_value_t) -> hsa_signal_value_t {
    modify(signal, |v| v.swap(value, SeqCst))
}

pub fn hsa_signal_cas_screlease(
    signal: hsa_signal_t,
    expected: hsa_signal_value_t,
    value: hsa_signal_value_t,
) -> hsa_signal_value_t {
    modify(signal, |v| v.compare_exchange(expected, value, SeqCst, SeqCst).unwrap_or_else(|x| x))
}

pub fn hsa_signal_store_screlease(signal: hsa_signal_t, value: hsa_signal_value_t) {
    store(signal, value)
}

pub fn hsa_signal_silent_store_screlease(signal: hsa_signal_t, value: hsa_signal_value_t) {
    silent_store(signal, value)
}

pub fn hsa_signal_add_scacq_screl(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_add(value, SeqCst));
}

pub fn hsa_signal_subtract_scacq_screl(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_sub(value, SeqCst));
}

pub fn hsa_signal_and_scacq_screl(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_and(value, SeqCst));
}

pub fn hsa_signal_or_scacq_screl(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_or(value, SeqCst));
}

pub fn hsa_signal_xor_scacq_screl(signal: hsa_signal_t, value: hsa_signal_value_t) {
    modify(signal, |v| v.fetch_xor(value, SeqCst));
}

pub fn hsa_signal_exchange_scacq_screl(signal: hsa_signal_t, value: hsa_signal_value_t) -> hsa_signal_value_t {
    modify(signal, |v| v.swap(value, SeqCst))
}

pub fn hsa_signal_cas_scacq_screl(
    signal: hsa_signal_t,
    expected: hsa_signal_value_t,
    value: hsa_signal_value_t,
) -> hsa_signal_value_t {
    modify(signal, |v| v.compare_exchange(expected, value, SeqCst, SeqCst).unwrap_or_else(|x| x))
}
