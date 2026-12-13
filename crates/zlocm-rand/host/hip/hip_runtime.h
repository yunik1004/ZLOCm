// What rocRAND's sources (rng/, ../cu/rocrand/, rocrand/) take from HIP, for zlocm-rand's host generators: compiled
// by the host C++ compiler as rocRAND's host code is (no device pass, so `__HIP_DEVICE_COMPILE__` is undefined and
// every `#if` takes its host path), with CUDA's vector and half types in place of HIP's (the same layouts and
// conversions; rocRAND's non-AMD paths read vector components through `.x`). The few HIP runtime calls rocRAND's host
// system makes go to zlocm-rand (`zlocm_rand_*`, defined in Rust over the CUDA driver).
#ifndef ZLOCM_RAND_HOST_HIP_RUNTIME_H_
#define ZLOCM_RAND_HOST_HIP_RUNTIME_H_

#include "hip_runtime_api.h"

#endif // ZLOCM_RAND_HOST_HIP_RUNTIME_H_
