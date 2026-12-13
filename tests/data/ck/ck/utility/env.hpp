// composable_kernel's environment variables (ck/utility/env.hpp) for the device operations' host code run on the
// device (zlocm_ck.hpp): as MIOpen runs CK, none of them set, each reading as unset.
#pragma once
#include <cstdint>
#include <string>
#include <type_traits>

#define CK_DECLARE_ENV_VAR(name, type, default_val) \
    namespace ck::env {                               \
    struct name                                       \
    {                                                 \
        using value_type = type;                      \
    };                                                \
    }
#define CK_DECLARE_ENV_VAR_BOOL(name) CK_DECLARE_ENV_VAR(name, bool, false)
#define CK_DECLARE_ENV_VAR_UINT64(name) CK_DECLARE_ENV_VAR(name, uint64_t, 0)
#define CK_DECLARE_ENV_VAR_STR(name) CK_DECLARE_ENV_VAR(name, std::string, "")
#define CK_ENV(name) \
    ck::env::name {}

namespace ck {
template <class E>
__host__ __device__ constexpr bool EnvIsEnabled(E)
{
    return false;
}
template <class E>
__host__ __device__ constexpr bool EnvIsDisabled(E)
{
    return false;
}
template <class E>
__host__ __device__ constexpr uint64_t EnvValue(E)
{
    return 0;
}
template <class E>
__host__ __device__ constexpr bool EnvIsUnset(E)
{
    return true;
}
} // namespace ck

CK_DECLARE_ENV_VAR_BOOL(CK_LOGGING)
