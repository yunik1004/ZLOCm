// libstdc++'s base of std::allocator (bits/c++allocator.h) for composable_kernel's host code run on the device
// (hip/hip_runtime.h): std::__new_allocator with allocation and deallocation on both sides (on the device, the
// operator new and delete of hip/hip_runtime.h), so that the host code's containers work there.
#ifndef _GLIBCXX_CXX_ALLOCATOR_H
#define _GLIBCXX_CXX_ALLOCATOR_H 1

#include <bits/new_allocator.h>

namespace std {
template <typename _Tp>
struct __zlocm_allocator : __new_allocator<_Tp>
{
    using __new_allocator<_Tp>::__new_allocator;
    __host__ __device__ _Tp* allocate(size_t __n, const void* = nullptr)
    {
        return static_cast<_Tp*>(::operator new(__n * sizeof(_Tp)));
    }
    __host__ __device__ void deallocate(_Tp* __p, size_t) { ::operator delete(__p); }
};

template <typename _Tp>
using __allocator_base = __zlocm_allocator<_Tp>;
} // namespace std

#endif
