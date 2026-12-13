// Bridges HIP's measured GPU activity into the native ROCProfiler SDK trace buffers.
#include <cuda.h>
#include <hip/amd_detail/hip_profiler_ext.h>
#include <rocprofiler-sdk/rocprofiler.h>

#include <dlfcn.h>
#include <time.h>
#include <array>
#include <atomic>
#include <cstdio>
#include <cstring>
#include <map>
#include <mutex>
#include <string>
#include <vector>

namespace {

template <typename F> F lookup(const char *name, void *scope = RTLD_NEXT) {
    return reinterpret_cast<F>(dlsym(scope, name));
}

#define NEXT(name) static auto native = lookup<decltype(&name)>(#name)
#define EXPORT extern "C" __attribute__((visibility("default")))

constexpr uint64_t host_id = 1;
constexpr rocprofiler_agent_id_t gpu_id(uint64_t index) { return {host_id + index + 1}; }
std::atomic<bool> native_agents{false};

struct Agents {
    std::vector<rocprofiler_agent_t> values;
    std::vector<std::array<char, 256>> names;
    std::vector<const void *> pointers;

    Agents() {
        // Keep CUDA's driver mapped while the process and SDK refer to its devices.
        void *driver = dlopen("libcuda.so.1", RTLD_NOW | RTLD_LOCAL);
        if (!driver) return;
        auto init = lookup<decltype(&cuInit)>("cuInit", driver);
        auto count = lookup<decltype(&cuDeviceGetCount)>("cuDeviceGetCount", driver);
        auto name = lookup<decltype(&cuDeviceGetName)>("cuDeviceGetName", driver);
        auto mem = lookup<decltype(&cuDeviceTotalMem)>("cuDeviceTotalMem_v2", driver);
        auto attr = lookup<decltype(&cuDeviceGetAttribute)>("cuDeviceGetAttribute", driver);
        auto uuid = lookup<decltype(&cuDeviceGetUuid)>("cuDeviceGetUuid_v2", driver);
        int devices = 0;
        if (!init || !count || !name || !mem || !attr || !uuid || init(0) != CUDA_SUCCESS ||
            count(&devices) != CUDA_SUCCESS || devices < 1)
            return;
        values.resize(static_cast<size_t>(devices) + 1);
        names.resize(values.size());
        auto &host = values[0];
        host.size = sizeof(host);
        host.id = {host_id};
        host.type = ROCPROFILER_AGENT_TYPE_CPU;
        host.name = host.product_name = host.model_name = "Host CPU";
        host.vendor_name = "";
        pointers.push_back(&host);
        for (int i = 0; i < devices; ++i) {
            auto &agent = values[i + 1];
            auto &agent_name = names[i + 1];
            if (name(agent_name.data(), agent_name.size(), i) != CUDA_SUCCESS) continue;
            auto attribute = [=](CUdevice_attribute property) -> uint32_t {
                int n = 0;
                return attr(&n, property, i) == CUDA_SUCCESS ? static_cast<uint32_t>(n) : 0;
            };
            agent.size = sizeof(agent);
            agent.id = gpu_id(i);
            agent.type = ROCPROFILER_AGENT_TYPE_GPU;
            agent.vendor_id = 0x10de;
            agent.vendor_name = "NVIDIA";
            agent.name = agent.product_name = agent.model_name = agent_name.data();
            agent.node_id = agent.logical_node_id = i + 1;
            agent.logical_node_type_id = i;
            agent.domain = attribute(CU_DEVICE_ATTRIBUTE_PCI_DOMAIN_ID);
            agent.location_id = (attribute(CU_DEVICE_ATTRIBUTE_PCI_BUS_ID) << 8) |
                                (attribute(CU_DEVICE_ATTRIBUTE_PCI_DEVICE_ID) << 3);
            agent.cu_count = attribute(CU_DEVICE_ATTRIBUTE_MULTIPROCESSOR_COUNT);
            agent.wave_front_size = attribute(CU_DEVICE_ATTRIBUTE_WARP_SIZE);
            agent.workgroup_max_size = attribute(CU_DEVICE_ATTRIBUTE_MAX_THREADS_PER_BLOCK);
            size_t bytes = 0;
            if (mem(&bytes, i) == CUDA_SUCCESS) agent.local_mem_size = bytes;
            CUuuid device_uuid{};
            if (uuid(&device_uuid, i) == CUDA_SUCCESS) {
                static_assert(sizeof(agent.uuid) == sizeof(device_uuid));
                std::memcpy(&agent.uuid, &device_uuid, sizeof(device_uuid));
            }
            pointers.push_back(&agent);
        }
    }
};

const Agents &agents() {
    static auto &value = *new Agents;
    return value;
}

using Visitor = void (*)(const hipApiRecordExt *, void *);
using Visit = hipError_t (*)(uint64_t, Visitor, void *, uint64_t *);

Visit visit_records() {
    static const bool matching_sdk = [] {
        static auto version = lookup<decltype(&rocprofiler_get_version)>("rocprofiler_get_version");
        uint32_t major = 0, minor = 0, patch = 0;
        return version && version(&major, &minor, &patch) == ROCPROFILER_STATUS_SUCCESS &&
               major == 1 && minor == 3 && patch == 2;
    }();
    if (!matching_sdk) return nullptr;
    return lookup<Visit>("zlocmProfilerVisitGpuRecordsV1", RTLD_DEFAULT);
}

struct Buffer {
    rocprofiler_context_id_t context;
    rocprofiler_buffer_tracing_cb_t callback;
    void *data;
    uint64_t next = 0;
    bool kernel = false;
    bool copy = false;
};

struct Context {
    bool active = false;
    bool profiling = false;
    bool collected = false;
    uint64_t start = 0;
    uint64_t end = UINT64_MAX;
    rocprofiler_callback_tracing_cb_t code_callback = nullptr;
    void *code_data = nullptr;
};

struct State {
    std::mutex mutex;
    std::map<uint64_t, Buffer> buffers;
    std::map<uint64_t, Context> contexts;
    std::map<std::string, uint64_t> kernels;
    uint64_t next_dispatch = 1;
};

State &state() {
    // The native SDK can flush during process teardown.
    static auto &value = *new State;
    return value;
}

struct Activity {
    hipGpuActivityExt data;
    uint64_t thread_id;
    std::string name;
};

struct Batch {
    std::vector<Activity> activities;
    uint64_t end;
};

void collect(const hipApiRecordExt *row, void *data) noexcept {
    auto &batch = *static_cast<Batch *>(data);
    if (row->chunk_id >= batch.end) return;
    const auto *gpu = &row->gpu;
    for (uint32_t i = 0; i < row->gpu.gpu_op_count && gpu; ++i, gpu = gpu->next) {
        if (!gpu->begin_ns || gpu->end_ns < gpu->begin_ns) continue;
        bool kernel = gpu->op == HIP_OP_DISPATCH_EXT && gpu->kernel_name;
        // HIP's chunk ABI does not expose both device ordinals for peer copies.
        bool copy = gpu->op == HIP_OP_COPY_EXT && gpu->copy_kind >= 1 && gpu->copy_kind <= 11 &&
                    !(gpu->copy_kind == HIP_COPY_KIND_D2D_EXT && std::strstr(row->api_name, "Peer"));
        if (kernel || copy)
            batch.activities.push_back({*gpu, row->thread_id, kernel ? gpu->kernel_name : ""});
    }
}

template <typename T>
void deliver(const Buffer &buffer, rocprofiler_buffer_id_t id, T &record) {
    rocprofiler_record_header_t header{};
    header.category = ROCPROFILER_BUFFER_CATEGORY_TRACING;
    header.kind = record.kind;
    header.payload = &record;
    auto *pointer = &header;
    buffer.callback(buffer.context, id, &pointer, 1, buffer.data, 0);
}

uint64_t clock_ns(clockid_t clock) {
    timespec stamp{};
    if (clock_gettime(clock, &stamp) != 0) return 0;
    return uint64_t(stamp.tv_sec) * 1000000000 + stamp.tv_nsec;
}

struct ClockOffset {
    uint64_t realtime, monotonic;

    ClockOffset() {
        auto before = clock_ns(CLOCK_REALTIME);
        monotonic = clock_ns(CLOCK_MONOTONIC);
        auto after = clock_ns(CLOCK_REALTIME);
        realtime = before + (after - before) / 2;
    }

    uint64_t timestamp(uint64_t time) const {
        if (time >= realtime) return monotonic + (time - realtime);
        auto elapsed = realtime - time;
        return elapsed <= monotonic ? monotonic - elapsed : 0;
    }
};

uint64_t symbol(const Activity &activity, const std::vector<std::pair<uint64_t, Context>> &callbacks) {
    auto &s = state();
    uint64_t id;
    {
        std::lock_guard lock(s.mutex);
        auto [it, is_new] = s.kernels.try_emplace(activity.name, 1 + s.kernels.size());
        id = it->second;
        if (!is_new) return id;
    }
    rocprofiler_callback_tracing_code_object_kernel_symbol_register_data_t info{};
    info.size = sizeof(info);
    info.kernel_id = id;
    info.kernel_name = activity.name.c_str();
    for (const auto &[context, config] : callbacks) {
        rocprofiler_callback_tracing_record_t record{};
        record.context_id = {context};
        record.thread_id = activity.thread_id;
        record.kind = ROCPROFILER_CALLBACK_TRACING_CODE_OBJECT;
        record.operation = ROCPROFILER_CODE_OBJECT_DEVICE_KERNEL_SYMBOL_REGISTER;
        record.phase = ROCPROFILER_CALLBACK_PHASE_LOAD;
        record.payload = &info;
        rocprofiler_user_data_t data{};
        config.code_callback(record, &data, config.code_data);
    }
    return id;
}

void send_activities(const Buffer &buffer, rocprofiler_buffer_id_t id,
                     const std::vector<Activity> &activities,
                     const std::vector<std::pair<uint64_t, Context>> &callbacks) {
    const ClockOffset clocks;
    for (const auto &activity : activities) {
        const auto &gpu = activity.data;
        if (gpu.op == HIP_OP_DISPATCH_EXT && buffer.kernel && !callbacks.empty()) {
            rocprofiler_buffer_tracing_kernel_dispatch_record_t record{};
            record.size = sizeof(record);
            record.kind = ROCPROFILER_BUFFER_TRACING_KERNEL_DISPATCH;
            record.operation = ROCPROFILER_KERNEL_DISPATCH_COMPLETE;
            record.thread_id = activity.thread_id;
            record.start_timestamp = clocks.timestamp(gpu.begin_ns);
            record.end_timestamp = clocks.timestamp(gpu.end_ns);
            auto &dispatch = record.dispatch_info;
            dispatch.size = offsetof(rocprofiler_kernel_dispatch_info_t, reserved_padding);
            dispatch.agent_id = gpu_id(gpu.device_id);
            dispatch.queue_id = {gpu.queue_id};
            dispatch.kernel_id = symbol(activity, callbacks);
            {
                auto &s = state();
                std::lock_guard lock(s.mutex);
                dispatch.dispatch_id = s.next_dispatch++;
            }
            dispatch.workgroup_size = {gpu.block_x, gpu.block_y, gpu.block_z};
            dispatch.grid_size = {gpu.grid_x * gpu.block_x, gpu.grid_y * gpu.block_y, gpu.grid_z * gpu.block_z};
            deliver(buffer, id, record);
        } else if (gpu.op == HIP_OP_COPY_EXT && buffer.copy) {
            rocprofiler_buffer_tracing_memory_copy_record_t record{};
            record.size = sizeof(record);
            record.kind = ROCPROFILER_BUFFER_TRACING_MEMORY_COPY;
            const bool h2d = gpu.copy_kind <= HIP_COPY_KIND_H2D_IMAGE_EXT;
            const bool d2h = gpu.copy_kind > HIP_COPY_KIND_H2D_IMAGE_EXT &&
                             gpu.copy_kind <= HIP_COPY_KIND_D2H_IMAGE_EXT;
            record.operation = h2d ? ROCPROFILER_MEMORY_COPY_HOST_TO_DEVICE :
                               d2h ? ROCPROFILER_MEMORY_COPY_DEVICE_TO_HOST :
                                     ROCPROFILER_MEMORY_COPY_DEVICE_TO_DEVICE;
            record.thread_id = activity.thread_id;
            record.start_timestamp = clocks.timestamp(gpu.begin_ns);
            record.end_timestamp = clocks.timestamp(gpu.end_ns);
            record.src_agent_id = h2d ? rocprofiler_agent_id_t{host_id} : gpu_id(gpu.device_id);
            record.dst_agent_id = d2h ? rocprofiler_agent_id_t{host_id} : gpu_id(gpu.device_id);
            record.bytes = gpu.bytes;
            record.src_address = {reinterpret_cast<uint64_t>(gpu.src)};
            record.dst_address = {reinterpret_cast<uint64_t>(gpu.dst)};
            deliver(buffer, id, record);
        }
    }
}

} // namespace

EXPORT rocprofiler_status_t rocprofiler_query_available_agents(
    rocprofiler_agent_version_t version, rocprofiler_query_available_agents_cb_t callback,
    size_t size, void *data) {
    NEXT(rocprofiler_query_available_agents);
    if (!native) return ROCPROFILER_STATUS_ERROR;
    if (!visit_records() || version != ROCPROFILER_AGENT_INFO_VERSION_0 || size > sizeof(rocprofiler_agent_t))
        return native(version, callback, size, data);
    struct Query {
        rocprofiler_query_available_agents_cb_t callback;
        void *data;
    } query{callback, data};
    return native(version,
                  [](rocprofiler_agent_version_t ver, const void **available, size_t count,
                     void *opaque) -> rocprofiler_status_t {
                      auto &q = *static_cast<Query *>(opaque);
                      if (count) {
                          native_agents = true;
                          return q.callback(ver, available, count, q.data);
                      }
                      const auto &gpu_agents = agents().pointers;
                      auto copy = gpu_agents;
                      return q.callback(ver, copy.data(), copy.size(), q.data);
                  },
                  size, &query);
}

EXPORT rocprofiler_status_t rocprofiler_create_buffer(
    rocprofiler_context_id_t context, size_t size, size_t watermark, rocprofiler_buffer_policy_t policy,
    rocprofiler_buffer_tracing_cb_t callback, void *data, rocprofiler_buffer_id_t *id) {
    NEXT(rocprofiler_create_buffer);
    if (!native) return ROCPROFILER_STATUS_ERROR;
    auto result = native(context, size, watermark, policy, callback, data, id);
    if (result == ROCPROFILER_STATUS_SUCCESS) {
        auto &s = state();
        std::lock_guard lock(s.mutex);
        s.buffers.insert_or_assign(id->handle, Buffer{context, callback, data});
    }
    return result;
}

EXPORT rocprofiler_status_t rocprofiler_destroy_buffer(rocprofiler_buffer_id_t id) {
    NEXT(rocprofiler_destroy_buffer);
    if (!native) return ROCPROFILER_STATUS_ERROR;
    auto result = native(id);
    if (result == ROCPROFILER_STATUS_SUCCESS) {
        auto &s = state();
        std::lock_guard lock(s.mutex);
        s.buffers.erase(id.handle);
    }
    return result;
}

EXPORT rocprofiler_status_t rocprofiler_configure_buffer_tracing_service(
    rocprofiler_context_id_t context, rocprofiler_buffer_tracing_kind_t kind,
    const rocprofiler_tracing_operation_t *operations, size_t count, rocprofiler_buffer_id_t id) {
    NEXT(rocprofiler_configure_buffer_tracing_service);
    if (!native) return ROCPROFILER_STATUS_ERROR;
    auto result = native(context, kind, operations, count, id);
    if (result == ROCPROFILER_STATUS_SUCCESS) {
        auto &s = state();
        std::lock_guard lock(s.mutex);
        auto it = s.buffers.find(id.handle);
        if (it != s.buffers.end()) {
            if (kind == ROCPROFILER_BUFFER_TRACING_KERNEL_DISPATCH) it->second.kernel = true;
            if (kind == ROCPROFILER_BUFFER_TRACING_MEMORY_COPY) it->second.copy = true;
        }
    }
    return result;
}

EXPORT rocprofiler_status_t rocprofiler_configure_callback_tracing_service(
    rocprofiler_context_id_t context, rocprofiler_callback_tracing_kind_t kind,
    const rocprofiler_tracing_operation_t *operations, size_t count,
    rocprofiler_callback_tracing_cb_t callback, void *data) {
    NEXT(rocprofiler_configure_callback_tracing_service);
    if (!native) return ROCPROFILER_STATUS_ERROR;
    auto result = native(context, kind, operations, count, callback, data);
    if (result == ROCPROFILER_STATUS_SUCCESS && kind == ROCPROFILER_CALLBACK_TRACING_CODE_OBJECT) {
        auto &s = state();
        std::lock_guard lock(s.mutex);
        auto &ctx = s.contexts[context.handle];
        ctx.code_callback = callback;
        ctx.code_data = data;
    }
    return result;
}

EXPORT rocprofiler_status_t rocprofiler_start_context(rocprofiler_context_id_t context) {
    NEXT(rocprofiler_start_context);
    if (!native) return ROCPROFILER_STATUS_ERROR;
    auto result = native(context);
    if (result != ROCPROFILER_STATUS_SUCCESS || !visit_records() || native_agents ||
        agents().pointers.empty()) return result;
    auto &s = state();
    std::lock_guard lock(s.mutex);
    auto &ctx = s.contexts[context.handle];
    if (ctx.active) return result;
    ctx.active = true;
    for (const auto &[_, buffer] : s.buffers) {
        if (buffer.context.handle != context.handle || (!buffer.kernel && !buffer.copy)) continue;
        auto enable = lookup<decltype(&hipProfilerEnableExt)>("hipProfilerEnableExt", RTLD_DEFAULT);
        if (!enable || enable(&ctx.start, 0) != hipSuccess) {
            std::fputs("[zlocm] ROCProfiler could not start CUPTI GPU tracing\n", stderr);
            return result;
        }
        ctx.profiling = true;
        ctx.collected = true;
        ctx.end = UINT64_MAX;
        for (auto &[_, candidate] : s.buffers)
            if (candidate.context.handle == context.handle) candidate.next = ctx.start;
        break;
    }
    return result;
}

EXPORT rocprofiler_status_t rocprofiler_stop_context(rocprofiler_context_id_t context) {
    NEXT(rocprofiler_stop_context);
    if (!native) return ROCPROFILER_STATUS_ERROR;
    auto result = native(context);
    if (result != ROCPROFILER_STATUS_SUCCESS) return result;
    auto &s = state();
    std::lock_guard lock(s.mutex);
    auto it = s.contexts.find(context.handle);
    if (it != s.contexts.end()) {
        auto &ctx = it->second;
        ctx.active = false;
        if (ctx.profiling) {
            auto disable = lookup<decltype(&hipProfilerDisableExt)>("hipProfilerDisableExt", RTLD_DEFAULT);
            if (disable && disable(&ctx.end) != hipSuccess)
                std::fputs("[zlocm] ROCProfiler could not stop CUPTI GPU tracing\n", stderr);
            ctx.profiling = false;
        }
    }
    return result;
}

EXPORT rocprofiler_status_t rocprofiler_flush_buffer(rocprofiler_buffer_id_t id) {
    NEXT(rocprofiler_flush_buffer);
    if (!native) return ROCPROFILER_STATUS_ERROR;
    auto result = native(id);
    auto visit = visit_records();
    if (!visit || result != ROCPROFILER_STATUS_SUCCESS) return result;
    Buffer buffer{};
    std::vector<std::pair<uint64_t, Context>> callbacks;
    Batch batch{};
    {
        auto &s = state();
        std::lock_guard lock(s.mutex);
        auto it = s.buffers.find(id.handle);
        if (it == s.buffers.end() || (!it->second.kernel && !it->second.copy)) return result;
        auto &context = s.contexts[it->second.context.handle];
        if (!context.profiling && !context.collected) return result;
        buffer = it->second;
        batch.end = context.end;
        uint64_t next = buffer.next;
        if (buffer.next >= batch.end) return result;
        auto status = visit(buffer.next, collect, &batch, &next);
        if (status == hipErrorIllegalState) return result; // A native HIP callback can request a nested flush.
        if (status != hipSuccess) return ROCPROFILER_STATUS_ERROR;
        it->second.next = next;
        for (const auto &ctx : s.contexts)
            if (ctx.second.active && ctx.second.code_callback) callbacks.push_back(ctx);
    }
    send_activities(buffer, id, batch.activities, callbacks);
    return result;
}
