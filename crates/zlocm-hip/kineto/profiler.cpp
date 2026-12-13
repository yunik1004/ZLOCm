#include <hip/amd_detail/hip_profiler_ext.h>
#include <kineto/libkineto.h>
#include <kineto/output_base.h>
#include <link.h>
#include <algorithm>
#include <cstring>
#include <limits>
#include <set>
#include <string_view>

using namespace libkineto;

struct Hip {
    decltype(&hipProfilerEnableExt) enable;
    decltype(&hipProfilerDisableExt) disable;
    decltype(&hipProfilerGetRecordsExt) records;
};

class Session final : public IActivityProfilerSession {
  public:
    Session(Hip hip, bool kernels, bool copies, bool fills)
        : hip_(hip), kernels_(kernels), copies_(copies), fills_(fills) {}

    ~Session() override {
        if (status_ == TraceStatus::RECORDING) (void)hip_.disable(nullptr);
    }

    void start() override {
        auto rc = hip_.enable(&first_, 0);
        status_ = rc == hipSuccess ? TraceStatus::RECORDING : TraceStatus::ERROR;
        if (rc != hipSuccess) errors_.emplace_back("ZLOCm could not enable the CUDA CUPTI activity collector");
    }

    void stop() override {
        if (status_ != TraceStatus::RECORDING) return;
        auto rc = hip_.disable(&end_);
        status_ = rc == hipSuccess ? TraceStatus::PROCESSING : TraceStatus::ERROR;
        if (rc != hipSuccess) errors_.emplace_back("ZLOCm could not drain the CUDA CUPTI activity collector");
    }

    std::vector<std::string> errors() override { return errors_; }

    void processTrace(ActivityLogger& logger) override {
        processTrace(logger, {}, 0, std::numeric_limits<int64_t>::max());
    }

    void processTrace(
        ActivityLogger& logger, getLinkedActivityCallback, int64_t start, int64_t end) override {
        if (status_ != TraceStatus::PROCESSING || !trace_) return;
        const hipApiRecordExt* const* chunks = nullptr;
        size_t slabs = 0, capacity = 0, total = 0;
        if (hip_.records(&chunks, &slabs, &capacity, &total) != hipSuccess || capacity == 0) {
            errors_.emplace_back("ZLOCm could not read CUPTI activities");
            return;
        }
        for (size_t id = first_; id < std::min<uint64_t>(end_, total); ++id) {
            if (id / capacity >= slabs || !chunks[id / capacity]) {
                errors_.emplace_back("ZLOCm activities are owned by another chunk profiler");
                return;
            }
            const auto& row = chunks[id / capacity][id % capacity];
            if (!row.has_gpu_activity) continue;
            const auto* gpu = &row.gpu;
            for (uint32_t i = 0; i < row.gpu.gpu_op_count && gpu; ++i, gpu = gpu->next) {
                const bool kernel = gpu->op == HIP_OP_DISPATCH_EXT;
                const bool fill = gpu->op == HIP_OP_COPY_EXT && gpu->copy_kind == HIP_COPY_KIND_FILL_EXT;
                const bool copy = gpu->op == HIP_OP_COPY_EXT && !fill;
                if (!((kernel && kernels_) || (copy && copies_) || (fill && fills_))) continue;
                if (!gpu->begin_ns || gpu->end_ns < gpu->begin_ns ||
                    gpu->end_ns <= static_cast<uint64_t>(std::max<int64_t>(0, start)) ||
                    (end > 0 && gpu->begin_ns >= static_cast<uint64_t>(end))) continue;
                static const char* copy_names[] = {"Memcpy", "Memcpy HtoD", "Memcpy HtoD Rect",
                    "Memcpy HtoD Image", "Memcpy DtoH", "Memcpy DtoH Rect", "Memcpy DtoH Image",
                    "Memcpy DtoD", "Memcpy DtoD Rect", "Memcpy DtoD Image", "Memcpy Buffer to Image",
                    "Memcpy Image to Buffer", "Memset", "Memcpy Batch"};
                auto* name = kernel ? gpu->kernel_name
                    : copy_names[gpu->copy_kind < std::size(copy_names) ? gpu->copy_kind : 0];
                auto activity = std::make_unique<GenericTraceActivity>(
                    trace_->span, kernel ? ActivityType::CONCURRENT_KERNEL
                                         : fill ? ActivityType::GPU_MEMSET : ActivityType::GPU_MEMCPY,
                    name ? name : "<unknown GPU kernel>");
                activity->device = gpu->device_id;
                activity->resource = gpu->queue_id;
                resources_.emplace(gpu->device_id, gpu->queue_id);
                activity->threadId = 0;
                activity->startTime = gpu->begin_ns;
                activity->endTime = gpu->end_ns;
                if (kernel) {
                    activity->addTypedMetadata("grid", std::vector<int64_t>{gpu->grid_x, gpu->grid_y, gpu->grid_z});
                    activity->addTypedMetadata("block", std::vector<int64_t>{gpu->block_x, gpu->block_y, gpu->block_z});
                } else {
                    activity->addTypedMetadata("bytes", static_cast<int64_t>(gpu->bytes));
                }
                auto& span = trace_->span;
                span.startTime = span.opCount == 0 ? activity->startTime : std::min(span.startTime, activity->startTime);
                span.endTime = std::max(span.endTime, activity->endTime);
                ++span.opCount;
                trace_->gpuOpCount = span.opCount;
                logger.handleGenericActivity(*activity);
                trace_->activities.emplace_back(std::move(activity));
            }
        }
    }

    std::unique_ptr<DeviceInfo> getDeviceInfo() override { return nullptr; }
    std::vector<ResourceInfo> getResourceInfos() override {
        std::vector<ResourceInfo> out;
        for (const auto& resource : resources_) {
            out.push_back({resource.second, resource.second, resource.first,
                           "stream " + std::to_string(resource.second)});
        }
        return out;
    }
    std::unique_ptr<CpuTraceBuffer> getTraceBuffer() override { return std::move(trace_); }

  private:
    Hip hip_;
    bool kernels_, copies_, fills_;
    uint64_t first_{}, end_{};
    std::vector<std::string> errors_;
    std::set<std::pair<int32_t, int64_t>> resources_;
    std::unique_ptr<CpuTraceBuffer> trace_ = std::make_unique<CpuTraceBuffer>();
};

class Profiler final : public IActivityProfiler {
  public:
    explicit Profiler(Hip hip) : hip_(hip) {}
    const std::string& name() const override {
        static const std::string name = "ZLOCm CUDA";
        return name;
    }
    const std::set<ActivityType>& availableActivities() const override {
        static const std::set<ActivityType> kinds = {ActivityType::CONCURRENT_KERNEL, ActivityType::GPU_MEMCPY,
            ActivityType::GPU_MEMSET};
        return kinds;
    }
    std::unique_ptr<IActivityProfilerSession> configure(
        const std::set<ActivityType>& kinds, const Config&) override {
        const bool kernels = kinds.contains(ActivityType::CONCURRENT_KERNEL);
        const bool copies = kinds.contains(ActivityType::GPU_MEMCPY);
        const bool fills = kinds.contains(ActivityType::GPU_MEMSET);
        return kernels || copies || fills ? std::make_unique<Session>(hip_, kernels, copies, fills) : nullptr;
    }
    std::unique_ptr<IActivityProfilerSession> configure(
        int64_t, int64_t, const std::set<ActivityType>& kinds, const Config& config) override {
        return configure(kinds, config);
    }
  private:
    Hip hip_;
};

namespace {

bool matching_consumer() {
    struct Lookup {
        uintptr_t address;
        bool matches = false;
    };
    Lookup lookup{reinterpret_cast<uintptr_t>(&libkineto::api)};
    dl_iterate_phdr(
        [](dl_phdr_info* info, size_t, void* data) {
            auto& lookup = *static_cast<Lookup*>(data);
            bool owns_address = false;
            for (size_t i = 0; i < info->dlpi_phnum; ++i) {
                const auto& ph = info->dlpi_phdr[i];
                const uintptr_t begin = info->dlpi_addr + ph.p_vaddr;
                if (ph.p_type == PT_LOAD && lookup.address >= begin && lookup.address - begin < ph.p_memsz) {
                    owns_address = true;
                    break;
                }
            }
            if (!owns_address) return 0;
            for (size_t i = 0; i < info->dlpi_phnum; ++i) {
                const auto& ph = info->dlpi_phdr[i];
                if (ph.p_type != PT_NOTE) continue;
                auto* it = reinterpret_cast<const unsigned char*>(info->dlpi_addr + ph.p_vaddr);
                const auto* end = it + ph.p_filesz;
                const auto padded = [](size_t n) { return (n + 3) & ~size_t(3); };
                while (size_t(end - it) >= sizeof(ElfW(Nhdr))) {
                    ElfW(Nhdr) note;
                    std::memcpy(&note, it, sizeof(note));
                    it += sizeof(note);
                    const size_t namesz = padded(note.n_namesz);
                    const size_t descsz = padded(note.n_descsz);
                    if (namesz > size_t(end - it) || descsz > size_t(end - it) - namesz) break;
                    if (note.n_type == NT_GNU_BUILD_ID && note.n_namesz == 4 && std::memcmp(it, "GNU", 4) == 0) {
                        constexpr std::string_view expected = ZLOCM_TORCH_BUILD_ID;
                        constexpr char hex[] = "0123456789abcdef";
                        if (expected.size() != size_t(note.n_descsz) * 2) return 1;
                        const auto* digest = it + namesz;
                        for (size_t n = 0; n < note.n_descsz; ++n) {
                            if (expected[2 * n] != hex[digest[n] >> 4] ||
                                expected[2 * n + 1] != hex[digest[n] & 15]) return 1;
                        }
                        lookup.matches = true;
                        return 1;
                    }
                    it += namesz + descsz;
                }
            }
            return 1;
        },
        &lookup);
    return lookup.matches;
}

} // namespace

extern "C" __attribute__((visibility("default"))) int zlocm_register_kineto_profiler(const Hip* hip) noexcept {
    if (!hip || !hip->enable || !hip->disable || !hip->records || !matching_consumer()) return 1;
    try {
        api().registerProfilerFactory([functions = *hip] { return std::make_unique<Profiler>(functions); });
        return 0;
    } catch (...) {
        return 1;
    }
}
