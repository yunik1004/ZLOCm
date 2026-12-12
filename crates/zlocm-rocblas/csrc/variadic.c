// rocBLAS's two variadic functions, which pass their size_t arguments on to zlocm-rocblas (memory.rs) as an array.
// They are C because defining a C-variadic function needs a newer Rust than zlocm's minimum.

#include <stdarg.h>
#include <stddef.h>
#include <stdlib.h>

typedef unsigned rocblas_status;
#define ROCBLAS_STATUS_MEMORY_ERROR 5u

rocblas_status zlocm_rocblas_set_optimal_device_memory_size(void* handle, size_t count, const size_t* sizes);
rocblas_status zlocm_rocblas_device_malloc_alloc(void* handle, void** res, size_t count, const size_t* sizes);

// Up to this many sizes on the stack, more on the heap.
#define SMALL 16

rocblas_status rocblas_set_optimal_device_memory_size_impl(void* handle, size_t count, ...) {
    size_t small[SMALL];
    size_t* sizes = count <= SMALL ? small : malloc(count * sizeof(size_t));
    if (!sizes) return ROCBLAS_STATUS_MEMORY_ERROR;
    va_list ap;
    va_start(ap, count);
    for (size_t i = 0; i < count; i++) sizes[i] = va_arg(ap, size_t);
    va_end(ap);
    rocblas_status s = zlocm_rocblas_set_optimal_device_memory_size(handle, count, sizes);
    if (sizes != small) free(sizes);
    return s;
}

rocblas_status rocblas_device_malloc_alloc(void* handle, void** res, size_t count, ...) {
    size_t small[SMALL];
    size_t* sizes = count <= SMALL ? small : malloc(count * sizeof(size_t));
    if (!sizes) return ROCBLAS_STATUS_MEMORY_ERROR;
    va_list ap;
    va_start(ap, count);
    for (size_t i = 0; i < count; i++) sizes[i] = va_arg(ap, size_t);
    va_end(ap);
    rocblas_status s = zlocm_rocblas_device_malloc_alloc(handle, res, count, sizes);
    if (sizes != small) free(sizes);
    return s;
}
