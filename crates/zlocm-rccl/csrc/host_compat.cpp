// Topology consensus follows RCCL's graph/rome_topo_consensus.cc.
// Copyright (c) 2025 Advanced Micro Devices, Inc. All rights reserved.
// The parameter ABI follows RCCL's param/common.h and param/param_registry.h.
// SPDX-FileCopyrightText: Copyright (c) 2026 NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

#include <cstdint>
#include <cstdio>
#include <functional>
#include <ios>
#include <mutex>
#include <string>
#include <unordered_map>
#include <unordered_set>
#include <vector>

extern "C" int zlocm_rccl_host_call(const char*, int (*)(void*), void*);
extern "C" void zlocm_rccl_host_warning(const char*);

namespace {
constexpr int success = 0;
constexpr int internal_error = 3;
constexpr int invalid_argument = 4;
constexpr int invalid_usage = 5;

template <class F> int host_call(const char* name, F fn) {
    return zlocm_rccl_host_call(name, [](void* arg) noexcept {
        try {
            return (*static_cast<F*>(arg))();
        } catch (...) {
            return internal_error;
        }
    }, &fn);
}
} // namespace

int rcclCheckRomeTopoModelIdxConsensus(
    int nranks,
    std::function<int(int)> model,
    std::function<const char*(int)> hostname,
    std::function<uint64_t(int)> host_hash
) {
    return host_call("rcclCheckRomeTopoModelIdxConsensus", [&] {
        if (nranks <= 0) return success;

        struct Vote {
            int count;
            int first_rank;
        };
        std::unordered_map<int, Vote> votes;
        for (int rank = 0; rank < nranks; ++rank) {
            auto [entry, inserted] = votes.try_emplace(model(rank), Vote{0, rank});
            ++entry->second.count;
        }
        const int first_model = model(0);
        if (votes.size() == 1) return success;

        int winner = first_model;
        Vote best{0, nranks};
        for (const auto& [candidate, vote] : votes) {
            if (vote.count > best.count || (vote.count == best.count && vote.first_rank < best.first_rank)) {
                winner = candidate;
                best = vote;
            }
        }
        char message[384];
        std::snprintf(message, sizeof(message),
                      "RCCL: Rome preset models differ across ranks (model %d received %d of %d votes)",
                      winner, best.count, nranks);
        zlocm_rccl_host_warning(message);
        std::unordered_set<uint64_t> hosts;
        for (int rank = 0; rank < nranks; ++rank) {
            const int value = model(rank);
            if (value == winner || !hosts.insert(host_hash(rank)).second) continue;
            const char* name = hostname(rank);
            std::snprintf(message, sizeof(message), "RCCL: rank %d on %s selected model %d", rank,
                          name ? name : "(unknown)", value);
            zlocm_rccl_host_warning(message);
        }
        return invalid_usage;
    });
}

extern "C" void zlocm_rccl_ios_init() asm("_ZSt21ios_base_library_initv");
extern "C" void zlocm_rccl_ios_init() {
    host_call("std::ios_base_library_init", [] {
        static std::ios_base::Init streams;
        return success;
    });
}

enum ncclParamTypeId_t : int {
    param_i8 = 1, param_i16, param_i32, param_i64, param_u8, param_u16, param_u32, param_u64,
    param_bool, param_string, param_raw,
};

struct ncclParamInfo_t {
    ncclParamTypeId_t typeId;
    uint64_t flags;
    const char* typeStr;
    const char* key;
    const char* desc;
};

struct ncclParamInterface {
    virtual ~ncclParamInterface() = default;
    virtual int getRawData(void* out, int capacity, int* len) = 0;
    virtual std::string toString() = 0;
    virtual std::string dump() = 0;
};

class ncclParamRegistry {
public:
    struct mapEntry {
        ncclParamInfo_t info;
        ncclParamInterface* param;
    };
    struct registryState {
        std::unordered_map<std::string, mapEntry> map;
        std::mutex mtx;
    };
};

namespace {
constexpr uint64_t published = 1;
constexpr int absent = -1;

ncclParamRegistry::registryState& registry() {
    // Plugin constructors and destructors may access the registry throughout process lifetime.
    static auto* state = new ncclParamRegistry::registryState;
    return *state;
}

using Entry = ncclParamRegistry::mapEntry;

template <class F> int registry_call(F fn) noexcept {
    try {
        return fn();
    } catch (...) {
        return internal_error;
    }
}

ncclParamInterface* find_handle(const void* handle, int type, int& status) {
    auto& state = registry();
    std::lock_guard<std::mutex> lock(state.mtx);
    for (auto& [key, entry] : state.map) {
        if (&entry != handle) continue;
        if (type != 0 && type != entry.info.typeId) {
            status = invalid_argument;
            return nullptr;
        }
        return entry.param;
    }
    status = absent;
    return nullptr;
}
} // namespace

extern "C" void* zlocm_rccl_registry() noexcept {
    try {
        return &registry();
    } catch (...) {
        return nullptr;
    }
}

extern "C" int zlocm_rccl_param_bind(void** out, const char* key) noexcept {
    return registry_call([&] {
        if (!out || !key) return invalid_argument;
        auto& state = registry();
        std::lock_guard<std::mutex> lock(state.mtx);
        auto entry = state.map.find(key);
        if (entry == state.map.end()) return absent;
        *out = &entry->second;
        return success;
    });
}

extern "C" int zlocm_rccl_param_raw(const void* handle, int type, void* out, int size, int* len) noexcept {
    return registry_call([&] {
        if (!handle || !out) return invalid_argument;
        int status = success;
        auto* entry = find_handle(handle, type, status);
        if (!entry) return status;
        return entry->getRawData(out, size, len);
    });
}

extern "C" int zlocm_rccl_param_text(const void* handle, const char** out, int* len) noexcept {
    return registry_call([&] {
        if (!handle || !out) return invalid_argument;
        int status = success;
        auto* entry = find_handle(handle, len ? 0 : param_string, status);
        if (!entry) return status;
        static thread_local std::string buffer;
        buffer = entry->toString();
        *out = buffer.c_str();
        if (len) *len = static_cast<int>(buffer.size());
        return success;
    });
}

extern "C" int zlocm_rccl_param_keys(
    const char*** out, int* len, const char* const* native, int native_size, bool all
) noexcept {
    return registry_call([&] {
        static thread_local std::vector<std::string> keys;
        static thread_local std::vector<const char*> table;
        keys.clear();
        table.clear();
        std::unordered_set<std::string> seen;
        for (int i = 0; i < native_size; ++i) {
            if (native[i] && seen.emplace(native[i]).second) keys.emplace_back(native[i]);
        }
        auto& state = registry();
        {
            std::lock_guard<std::mutex> lock(state.mtx);
            for (const auto& [key, entry] : state.map) {
                if ((all || (entry.info.flags & published)) && seen.emplace(key).second) keys.push_back(key);
            }
        }
        for (const auto& key : keys) table.push_back(key.c_str());
        *out = table.data();
        *len = static_cast<int>(table.size());
        return success;
    });
}

extern "C" void zlocm_rccl_param_dump(bool all) noexcept {
    registry_call([&] {
        auto& state = registry();
        std::lock_guard<std::mutex> lock(state.mtx);
        for (const auto& [key, entry] : state.map) {
            if ((all || (entry.info.flags & published)) && entry.param) std::puts(entry.param->dump().c_str());
        }
        return success;
    });
}
