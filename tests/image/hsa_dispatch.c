// An HSA program: loads a gfx950 code object, dispatches a kernel through an AQL queue, waits on its completion
// signal; then a barrier-AND packet, an async copy with a dependency, a fill, and the system timestamp. Prints "ok"
// when every result is right. Usage: hsa_dispatch CODE_OBJECT (hsa_add.hip compiled for gfx950)
#include <hsa/hsa.h>
#include <hsa/hsa_ext_amd.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <fcntl.h>
#include <unistd.h>

#define CHECK(x) do { hsa_status_t s_ = (x); if (s_ != HSA_STATUS_SUCCESS) { const char* m_ = ""; \
  hsa_status_string(s_, &m_); fprintf(stderr, "%s:%d: %s: %#x %s\n", __FILE__, __LINE__, #x, s_, m_); exit(1); } } while (0)

static hsa_agent_t gpu, cpu;
static hsa_amd_memory_pool_t kernarg_pool, system_pool, vram_pool;

static hsa_status_t find_agents(hsa_agent_t a, void* data) {
  hsa_device_type_t t;
  CHECK(hsa_agent_get_info(a, HSA_AGENT_INFO_DEVICE, &t));
  if (t == HSA_DEVICE_TYPE_GPU && !gpu.handle) gpu = a;
  if (t == HSA_DEVICE_TYPE_CPU && !cpu.handle) cpu = a;
  return HSA_STATUS_SUCCESS;
}

static hsa_status_t find_pools(hsa_amd_memory_pool_t p, void* data) {
  uint32_t flags = 0;
  hsa_amd_segment_t seg;
  CHECK(hsa_amd_memory_pool_get_info(p, HSA_AMD_MEMORY_POOL_INFO_SEGMENT, &seg));
  if (seg != HSA_AMD_SEGMENT_GLOBAL) return HSA_STATUS_SUCCESS;
  CHECK(hsa_amd_memory_pool_get_info(p, HSA_AMD_MEMORY_POOL_INFO_GLOBAL_FLAGS, &flags));
  if (data == &cpu) {
    if (flags & HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_KERNARG_INIT) kernarg_pool = p;
    else if ((flags & HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_FINE_GRAINED) && !system_pool.handle) system_pool = p;
  } else if ((flags & HSA_AMD_MEMORY_POOL_GLOBAL_FLAG_COARSE_GRAINED) && !vram_pool.handle) {
    vram_pool = p;
  }
  return HSA_STATUS_SUCCESS;
}

static uint16_t header(hsa_packet_type_t type) {
  return type << HSA_PACKET_HEADER_TYPE | 1 << HSA_PACKET_HEADER_BARRIER |
         HSA_FENCE_SCOPE_SYSTEM << HSA_PACKET_HEADER_ACQUIRE_FENCE_SCOPE |
         HSA_FENCE_SCOPE_SYSTEM << HSA_PACKET_HEADER_RELEASE_FENCE_SCOPE;
}

int main(int argc, char** argv) {
  if (argc != 2) { fprintf(stderr, "usage: dispatch CODE_OBJECT\n"); return 2; }
  CHECK(hsa_init());
  CHECK(hsa_iterate_agents(find_agents, NULL));
  if (!gpu.handle || !cpu.handle) { fprintf(stderr, "no GPU agent\n"); return 1; }
  CHECK(hsa_amd_agent_iterate_memory_pools(cpu, find_pools, &cpu));
  CHECK(hsa_amd_agent_iterate_memory_pools(gpu, find_pools, &gpu));

  uint64_t t0, freq;
  CHECK(hsa_system_get_info(HSA_SYSTEM_INFO_TIMESTAMP, &t0));
  CHECK(hsa_system_get_info(HSA_SYSTEM_INFO_TIMESTAMP_FREQUENCY, &freq));

  int fd = open(argv[1], O_RDONLY);
  if (fd < 0) { perror(argv[1]); return 1; }
  hsa_code_object_reader_t reader;
  CHECK(hsa_code_object_reader_create_from_file(fd, &reader));
  hsa_executable_t exe;
  CHECK(hsa_executable_create_alt(HSA_PROFILE_FULL, HSA_DEFAULT_FLOAT_ROUNDING_MODE_DEFAULT, NULL, &exe));
  CHECK(hsa_executable_load_agent_code_object(exe, gpu, reader, NULL, NULL));
  CHECK(hsa_executable_freeze(exe, NULL));
  hsa_executable_symbol_t sym;
  CHECK(hsa_executable_get_symbol_by_name(exe, "add.kd", &gpu, &sym));
  uint64_t kernel_object;
  uint32_t kernarg_size, group_size, private_size;
  CHECK(hsa_executable_symbol_get_info(sym, HSA_EXECUTABLE_SYMBOL_INFO_KERNEL_OBJECT, &kernel_object));
  CHECK(hsa_executable_symbol_get_info(sym, HSA_EXECUTABLE_SYMBOL_INFO_KERNEL_KERNARG_SEGMENT_SIZE, &kernarg_size));
  CHECK(hsa_executable_symbol_get_info(sym, HSA_EXECUTABLE_SYMBOL_INFO_KERNEL_GROUP_SEGMENT_SIZE, &group_size));
  CHECK(hsa_executable_symbol_get_info(sym, HSA_EXECUTABLE_SYMBOL_INFO_KERNEL_PRIVATE_SEGMENT_SIZE, &private_size));

  enum { N = 1000 };
  int *a, *b, *c, *dev;
  CHECK(hsa_amd_memory_pool_allocate(system_pool, N * 4, 0, (void**)&a));
  CHECK(hsa_amd_memory_pool_allocate(system_pool, N * 4, 0, (void**)&b));
  CHECK(hsa_amd_memory_pool_allocate(system_pool, N * 4, 0, (void**)&c));
  CHECK(hsa_amd_memory_pool_allocate(vram_pool, N * 4, 0, (void**)&dev));
  hsa_agent_t both[2] = {gpu, cpu};
  CHECK(hsa_amd_agents_allow_access(2, both, NULL, a));
  for (int i = 0; i < N; i++) { a[i] = i; b[i] = 2 * i; c[i] = -1; }

  void* kernarg;
  CHECK(hsa_amd_memory_pool_allocate(kernarg_pool, kernarg_size, 0, &kernarg));
  memset(kernarg, 0, kernarg_size);
  struct { int* c; const int* a; const int* b; int scale; int n; } args = {c, a, b, 3, N};
  memcpy(kernarg, &args, sizeof args);

  hsa_queue_t* queue;
  CHECK(hsa_queue_create(gpu, 128, HSA_QUEUE_TYPE_SINGLE, NULL, NULL, UINT32_MAX, UINT32_MAX, &queue));
  CHECK(hsa_amd_profiling_set_profiler_enabled(queue, 1));
  hsa_signal_t done;
  CHECK(hsa_signal_create(1, 0, NULL, &done));

  uint64_t index = hsa_queue_add_write_index_relaxed(queue, 1);
  hsa_kernel_dispatch_packet_t* p = (hsa_kernel_dispatch_packet_t*)queue->base_address + index % queue->size;
  memset((char*)p + 4, 0, sizeof *p - 4);
  p->workgroup_size_x = 256; p->workgroup_size_y = 1; p->workgroup_size_z = 1;
  p->grid_size_x = N; p->grid_size_y = 1; p->grid_size_z = 1;
  p->kernel_object = kernel_object;
  p->kernarg_address = kernarg;
  p->private_segment_size = private_size;
  p->group_segment_size = group_size;
  p->completion_signal = done;
  uint32_t word = header(HSA_PACKET_TYPE_KERNEL_DISPATCH) | (1 << HSA_KERNEL_DISPATCH_PACKET_SETUP_DIMENSIONS) << 16;
  __atomic_store_n((uint32_t*)p, word, __ATOMIC_RELEASE);
  hsa_signal_store_screlease(queue->doorbell_signal, index);
  if (hsa_signal_wait_scacquire(done, HSA_SIGNAL_CONDITION_EQ, 0, 10 * freq, HSA_WAIT_STATE_BLOCKED) != 0) {
    fprintf(stderr, "dispatch: timed out\n"); return 1;
  }
  for (int i = 0; i < N; i++)
    if (c[i] != i + 6 * i) { fprintf(stderr, "dispatch: c[%d] = %d\n", i, c[i]); return 1; }
  hsa_amd_profiling_dispatch_time_t time;
  CHECK(hsa_amd_profiling_get_dispatch_time(gpu, done, &time));
  if (time.end < time.start || time.start < t0) {
    fprintf(stderr, "dispatch: times %lu..%lu before %lu\n", time.start, time.end, t0); return 1;
  }

  // A barrier-AND packet waiting on a signal the host sets later; then its completion.
  hsa_signal_t gate, barrier_done;
  CHECK(hsa_signal_create(1, 0, NULL, &gate));
  CHECK(hsa_signal_create(1, 0, NULL, &barrier_done));
  index = hsa_queue_add_write_index_relaxed(queue, 1);
  hsa_barrier_and_packet_t* bp = (hsa_barrier_and_packet_t*)queue->base_address + index % queue->size;
  memset((char*)bp + 4, 0, sizeof *bp - 4);
  bp->dep_signal[0] = gate;
  bp->completion_signal = barrier_done;
  __atomic_store_n((uint16_t*)bp, header(HSA_PACKET_TYPE_BARRIER_AND), __ATOMIC_RELEASE);
  hsa_signal_store_screlease(queue->doorbell_signal, index);
  if (hsa_signal_wait_scacquire(barrier_done, HSA_SIGNAL_CONDITION_EQ, 0, freq / 20, HSA_WAIT_STATE_BLOCKED) == 0) {
    fprintf(stderr, "barrier: completed before its dependency\n"); return 1;
  }
  hsa_signal_store_screlease(gate, 0);
  if (hsa_signal_wait_scacquire(barrier_done, HSA_SIGNAL_CONDITION_EQ, 0, 10 * freq, HSA_WAIT_STATE_BLOCKED) != 0) {
    fprintf(stderr, "barrier: timed out\n"); return 1;
  }
  if (hsa_queue_load_read_index_scacquire(queue) != index + 1) { fprintf(stderr, "barrier: read index\n"); return 1; }

  // An async copy host -> device -> host after a dependency, and a fill.
  hsa_signal_t dep, copied, back;
  CHECK(hsa_signal_create(1, 0, NULL, &dep));
  CHECK(hsa_signal_create(1, 0, NULL, &copied));
  CHECK(hsa_signal_create(1, 0, NULL, &back));
  CHECK(hsa_amd_memory_async_copy(dev, gpu, c, cpu, N * 4, 1, &dep, copied));
  if (hsa_signal_wait_scacquire(copied, HSA_SIGNAL_CONDITION_EQ, 0, freq / 20, HSA_WAIT_STATE_BLOCKED) == 0) {
    fprintf(stderr, "copy: completed before its dependency\n"); return 1;
  }
  hsa_signal_store_screlease(dep, 0);
  hsa_signal_wait_scacquire(copied, HSA_SIGNAL_CONDITION_EQ, 0, UINT64_MAX, HSA_WAIT_STATE_BLOCKED);
  CHECK(hsa_amd_memory_fill(c, 0x7, N));
  CHECK(hsa_amd_memory_async_copy(b, cpu, dev, gpu, N * 4, 0, NULL, back));
  hsa_signal_wait_scacquire(back, HSA_SIGNAL_CONDITION_EQ, 0, UINT64_MAX, HSA_WAIT_STATE_BLOCKED);
  for (int i = 0; i < N; i++)
    if (b[i] != 7 * i || c[i] != 7) { fprintf(stderr, "copy: b[%d] = %d, c = %d\n", i, b[i], c[i]); return 1; }

  uint64_t t1;
  CHECK(hsa_system_get_info(HSA_SYSTEM_INFO_TIMESTAMP, &t1));
  if (t1 <= t0) { fprintf(stderr, "timestamp did not advance\n"); return 1; }

  CHECK(hsa_queue_destroy(queue));
  CHECK(hsa_executable_destroy(exe));
  CHECK(hsa_code_object_reader_destroy(reader));
  CHECK(hsa_amd_memory_pool_free(dev));
  CHECK(hsa_shut_down());
  printf("ok\n");
  return 0;
}
