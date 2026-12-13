// Copyright (c) Advanced Micro Devices, Inc. All rights reserved.
// SPDX-License-Identifier: MIT
// Host routines from rocSHMEM 3.5.0's ipc/backend_ipc.cpp, ipc_policy.cpp and team.cpp.

#include <dlfcn.h>

#include "envvar.hpp"
#include "ipc/backend_ipc.hpp"
#include "ipc/ipc_team.hpp"

namespace rocshmem {
namespace {

template <typename T>
void allocate_coherent(T** ptr, size_t count) {
  CHECK_HIP(hipExtMallocWithFlags(reinterpret_cast<void**>(ptr), count * sizeof(T),
                                 hipDeviceMallocFinegrained));
}

template <typename Function>
Function original(const char* name) {
  auto address = dlsym(RTLD_NEXT, name);
  if (!address) {
    fprintf(stderr, "rocSHMEM: could not resolve %s: %s\n", name, dlerror());
    abort();
  }
  return reinterpret_cast<Function>(address);
}

}  // namespace

// The patched vendor headers keep all class layouts and change the allocators for host-written objects.
template DeviceProxy<HIPAllocator, IPCContext>::DeviceProxy(size_t);
template DeviceProxy<HIPAllocator, FreeList<IPCContext*>>::DeviceProxy(size_t);
template FreeListProxy<IPCContext*>::FreeListProxy(const MemoryAllocator&, size_t);

void IPCBackend::setup_ctxs() {
  allocate_coherent(&ctx_array, envvar::max_num_contexts);
  for (size_t i = 0; i < envvar::max_num_contexts; i++) {
    new (&ctx_array[i]) IPCContext(this, i + 1);
    ctx_free_list.get()->push_back(ctx_array + i);
  }
}

void IPCBackend::setup_team_world() {
  TeamInfo parent(nullptr, 0, 1, num_pes);
  TeamInfo world(nullptr, 0, 1, num_pes);
  IPCTeam* team = nullptr;
  allocate_coherent(&team, 1);
  new (team) IPCTeam(this, parent, world, num_pes, my_pe, backend_comm, 0);
  team_tracker.set_team_world(team);
  host::ROCSHMEM_TEAM_WORLD = reinterpret_cast<rocshmem_team_t>(team);
  set_team_world_device(host::ROCSHMEM_TEAM_WORLD);
}

void IPCBackend::setup_team_shared() {
  TeamInfo parent(nullptr, 0, 1, num_pes);
  TeamInfo world(nullptr, 0, 1, num_pes);
  IPCTeam* team = nullptr;
  allocate_coherent(&team, 1);
  new (team) IPCTeam(this, parent, world, num_pes, my_pe, backend_comm, 1);
  team_tracker.set_team_shared(team);
  host::ROCSHMEM_TEAM_SHARED = reinterpret_cast<rocshmem_team_t>(team);
  set_team_shared_device(host::ROCSHMEM_TEAM_SHARED);
}

void IPCBackend::setup_wrk_sync_buffers() {
  if (num_pes != 1) {
    return original<void (*)(IPCBackend*)>("_ZN8rocshmem10IPCBackend22setup_wrk_sync_buffersEv")(this);
  }

  const auto teams = team_tracker.get_max_num_teams();
  wrk_sync_pool_size_ += sizeof(*barrier_sync) * ROCSHMEM_BARRIER_SYNC_SIZE;
  wrk_sync_pool_size_ += sizeof(long) * teams *
                        (ROCSHMEM_BARRIER_SYNC_SIZE + ROCSHMEM_REDUCE_SYNC_SIZE +
                         ROCSHMEM_BCAST_SYNC_SIZE + ROCSHMEM_ALLTOALL_SYNC_SIZE);
  wrk_sync_pool_size_ += sizeof(double) * teams * ROCSHMEM_REDUCE_MIN_WRKDATA_SIZE;
  wrk_sync_pool_size_ += sizeof(int) * num_pes;
  // The vendor's IPC buffer setup initializes this pointer after constructing the backend.
  auto pool = const_cast<char**>(&wrk_sync_pool_);
  psync_allocator_->allocate(reinterpret_cast<void**>(pool), wrk_sync_pool_size_);
  assert(wrk_sync_pool_);
  wrk_sync_pool_top_ = wrk_sync_pool_;
  psync_allocator_->allocate(reinterpret_cast<void**>(&wrk_sync_pool_bases_), sizeof(char*));
  assert(wrk_sync_pool_bases_);
  // A single PE already owns the local buffer, so its base address can be used directly.
  wrk_sync_pool_bases_[0] = wrk_sync_pool_;
}

void IpcOnImpl::ipcHostInit(int pe, const HEAP_BASES_T& heaps, TcpBootstrap* bootstrap) {
  if (bootstrap->getNranks() != 1) {
    using Function = void (*)(IpcOnImpl*, int, const HEAP_BASES_T&, TcpBootstrap*);
    return original<Function>(
        "_ZN8rocshmem9IpcOnImpl11ipcHostInitEiRKSt6vectorIPcNS_15StdAllocatorHIPIS2_EEEPNS_12TcpBootstrapE")(
        this, pe, heaps, bootstrap);
  }

  shm_size = 1;
  shm_rank = 0;
  allocate_coherent(&ipc_bases, 1);
  ipc_bases[0] = heaps[pe];
  if (!envvar::disable_mixed_ipc && !envvar::ro::disable_ipc && !envvar::disable_ipc) {
    allocate_coherent(&pes_with_ipc_avail, 1);
    pes_with_ipc_avail[0] = pe;
    ipcDetectPattern(&pe, 1);
  }
}

__host__ Team::Team(Backend* handle, const TeamInfo& parent, const TeamInfo& world, int pes,
                    int pe, MPI_Comm comm)
    : world_size(handle->getNumPEs()),
      my_pe_in_world(handle->getMyPE()),
      num_pes(pes),
      my_pe(pe) {
  allocate_coherent(&team_info_block_, 2);
  tinfo_wrt_parent = &team_info_block_[0];
  tinfo_wrt_world = &team_info_block_[1];
  new (tinfo_wrt_parent) TeamInfo(parent);
  new (tinfo_wrt_world) TeamInfo(world);
  if (comm != MPI_COMM_NULL) {
    mpilib_ftable_.Comm_dup(comm, &mpi_comm);
  }
}

}  // namespace rocshmem
