#include <assert.h>
#include <errno.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>
#include <hsa/hsa.h>
#include <hsa/hsa_ext_amd.h>
#include <hip/hip_runtime_api.h>

static void check(int status, const char *call) {
    if (status != 0) {
        fprintf(stderr, "%s: %d\n", call, status);
        abort();
    }
}
#define OK(call) check((call), #call)

static hsa_agent_t gpu;
static hsa_amd_memory_pool_t pool;

static hsa_status_t take_pool(hsa_amd_memory_pool_t p, void *arg) {
    (void)arg;
    if (!pool.handle) pool = p;
    return HSA_STATUS_SUCCESS;
}
static hsa_status_t take_gpu(hsa_agent_t a, void *arg) {
    (void)arg;
    hsa_device_type_t kind;
    OK(hsa_agent_get_info(a, HSA_AGENT_INFO_DEVICE, &kind));
    if (kind == HSA_DEVICE_TYPE_GPU && !gpu.handle) {
        gpu = a;
        OK(hsa_amd_agent_iterate_memory_pools(a, take_pool, NULL));
    }
    return HSA_STATUS_SUCCESS;
}

static void token_hex(char out[33], hsa_fabric_handle_t fabric) {
    for (size_t i = 0; i < sizeof(fabric.handle); ++i) {
        snprintf(out + 2 * i, 3, "%02x", (unsigned int)fabric.handle[i]);
    }
}

int main(int argc, char **argv) {
    OK(hsa_init());
    OK(hsa_iterate_agents(take_gpu, NULL));
    assert(gpu.handle && pool.handle);
    const size_t bytes = 2 * 1024 * 1024;
    hsa_fabric_handle_t fabric;
    assert(sizeof(fabric) == 16);
    hsa_amd_vmem_alloc_handle_t memory;
    char ticket[PATH_MAX] = {0};
    if (argc == 2) {
        assert(strlen(argv[1]) == 32);
        for (size_t i = 0; i < sizeof(fabric.handle); ++i) {
            unsigned byte;
            assert(sscanf(argv[1] + i * 2, "%2x", &byte) == 1);
            fabric.handle[i] = (uint8_t)byte;
        }
        OK(hsa_amd_vmem_import_fabric_handle(fabric, &memory));
        hsa_amd_memory_pool_t source_pool = {.handle = UINT64_MAX};
        hsa_amd_memory_type_t source_type = MEMORY_TYPE_PINNED;
        OK(hsa_amd_vmem_get_alloc_properties_from_handle(memory, &source_pool, &source_type));
        assert(source_pool.handle == 0 && source_type == MEMORY_TYPE_NONE);
        hsa_fabric_handle_t duplicate;
        assert(hsa_amd_vmem_export_fabric_handle(&duplicate, memory, 0) == HSA_STATUS_ERROR_INCOMPATIBLE_ARGUMENTS);
        int fd = 123;
        assert(hsa_amd_vmem_export_shareable_handle(&fd, memory, 0) == HSA_STATUS_ERROR_INCOMPATIBLE_ARGUMENTS);
        assert(fd == -1);
    } else {
        OK(hsa_amd_vmem_handle_create(pool, bytes, MEMORY_TYPE_NONE, 0, &memory));
        OK(hsa_amd_vmem_export_fabric_handle(&fabric, memory, 0));
        hsa_fabric_handle_t again;
        OK(hsa_amd_vmem_export_fabric_handle(&again, memory, 0));
        assert(memcmp(&again, &fabric, sizeof(fabric)) == 0);
        int fd;
        OK(hsa_amd_vmem_export_shareable_handle(&fd, memory, 0));
        assert(close(fd) == 0);
    }
    void *va;
    size_t reserved = argc == 2 ? bytes : 2 * bytes;
    OK(hsa_amd_vmem_address_reserve(&va, reserved, 0, 0));
    OK(hsa_amd_vmem_map(va, bytes, 0, memory, 0));
    void *alias = (char *)va + bytes;
    if (argc != 2) {
        OK(hsa_amd_vmem_map(alias, bytes, 0, memory, 0));
    }
    hsa_amd_memory_access_desc_t permissions = {.agent_handle = gpu, .permissions = HSA_ACCESS_PERMISSION_RW};
    OK(hsa_amd_vmem_set_access(va, bytes, &permissions, 1));
    uint64_t word;
    if (argc == 2) {
        OK(hipMemcpy(&word, va, sizeof(word), hipMemcpyDeviceToHost));
        assert(word == 0x1234abcdef);
        word = 0x8765feedcc;
        OK(hipMemcpy(va, &word, sizeof(word), hipMemcpyHostToDevice));
        OK(hipDeviceSynchronize());
    } else {
        OK(hsa_amd_vmem_set_access(alias, bytes, &permissions, 1));
        word = 0x1234abcdef;
        OK(hipMemcpy(va, &word, sizeof(word), hipMemcpyHostToDevice));
        OK(hipDeviceSynchronize());
        OK(hsa_amd_vmem_handle_release(memory));
        assert(hsa_amd_vmem_handle_release(memory) == HSA_STATUS_ERROR_INVALID_ALLOCATION);
        hsa_fabric_handle_t again;
        OK(hsa_amd_vmem_export_fabric_handle(&again, memory, 0));
        assert(memcmp(&again, &fabric, sizeof(fabric)) == 0);
        int fd;
        OK(hsa_amd_vmem_export_shareable_handle(&fd, memory, 0));
        assert(close(fd) == 0);
        char token[33];
        token_hex(token, fabric);
        const char *directory = getenv("ZLOCM_HSA_FABRIC_DIR");
        if (directory && *directory) {
            int length = snprintf(ticket, sizeof(ticket), "%s/%s", directory, token);
            assert(length > 0 && (size_t)length < sizeof(ticket));
            struct stat metadata;
            assert(stat(ticket, &metadata) == 0 && S_ISREG(metadata.st_mode));
            assert((metadata.st_mode & 0777) == 0600 && metadata.st_size == 64);
        }
        pid_t child = fork();
        assert(child >= 0);
        if (!child) {
            execl(argv[0], argv[0], token, NULL);
            _exit(127);
        }
        int status;
        assert(waitpid(child, &status, 0) == child && status == 0);
        permissions.permissions = HSA_ACCESS_PERMISSION_WO;
        assert(hsa_amd_vmem_set_access(alias, bytes, &permissions, 1) == HSA_STATUS_ERROR_INCOMPATIBLE_ARGUMENTS);
        permissions.permissions = HSA_ACCESS_PERMISSION_RO;
        OK(hsa_amd_vmem_set_access(alias, bytes, &permissions, 1));
        hsa_access_permission_t access;
        OK(hsa_amd_vmem_get_access(alias, &access, gpu));
        assert(access == HSA_ACCESS_PERMISSION_RO);
        int device;
        OK(hipGetDevice(&device));
        hipMemLocation location = {.type = hipMemLocationTypeDevice, .id = device};
        unsigned long long flags;
        OK(hipMemGetAccess(&flags, &location, alias));
        assert(flags == hipMemAccessFlagsProtRead);
        OK(hipMemcpy(&word, alias, sizeof(word), hipMemcpyDeviceToHost));
        assert(word == 0x8765feedcc);
        hsa_amd_vmem_alloc_handle_t retained;
        assert(hsa_amd_vmem_retain_alloc_handle(&retained, (char *)va + 8) == HSA_STATUS_ERROR_INVALID_ALLOCATION);
        OK(hsa_amd_vmem_retain_alloc_handle(&retained, alias));
        assert(retained.handle == memory.handle);
        OK(hsa_amd_vmem_handle_release(retained));
        assert(hsa_amd_vmem_unmap(va, reserved - 4096) == HSA_STATUS_ERROR_INVALID_ALLOCATION);
        puts("HSA fabric VMM: child imported after explicit handle release and wrote back through the shared GPU allocation");
    }
    OK(hsa_amd_vmem_unmap(va, reserved));
    OK(hsa_amd_vmem_address_free(va, reserved));
    if (argc == 2) {
        OK(hsa_amd_vmem_handle_release(memory));
    } else {
        assert(hsa_amd_vmem_export_fabric_handle(&fabric, memory, 0) == HSA_STATUS_ERROR_INVALID_ALLOCATION);
    }
    if (ticket[0]) {
        assert(access(ticket, F_OK) == -1 && errno == ENOENT);
    }
    OK(hsa_shut_down());
}
