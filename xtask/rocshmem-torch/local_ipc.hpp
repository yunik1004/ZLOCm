// SPDX-License-Identifier: Apache-2.0
// Same-node rocSHMEM memory backed by a shareable CUDA host-NUMA allocation.

#ifndef ZLOCM_ROCSHMEM_LOCAL_IPC_HPP
#define ZLOCM_ROCSHMEM_LOCAL_IPC_HPP

#include <cstdio>
#include <cstdlib>
#include <map>
#include <mutex>
#include <sched.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <unistd.h>

#include "bootstrap/bootstrap.hpp"
#include "envvar.hpp"
#include "util.hpp"

namespace rocshmem::local_ipc {

[[noreturn]] inline void fail(const char* operation) {
  perror(operation);
  abort();
}

class File {
 public:
  explicit File(int descriptor) : fd(descriptor) {
    if (fd < 0) fail("rocSHMEM IPC file descriptor");
  }
  ~File() { close(fd); }
  File(const File&) = delete;
  File& operator=(const File&) = delete;
  const int fd;
};

// This registry can still be used by destructors in the vendor dependency during process exit.
struct Mappings {
  std::mutex mutex;
  std::map<void*, size_t> sizes;
};

inline Mappings& mappings() {
  static auto* registry = new Mappings;
  return *registry;
}

inline size_t mapped_size(void* address) {
  auto& registry = mappings();
  std::lock_guard lock(registry.mutex);
  auto entry = registry.sizes.find(address);
  return entry == registry.sizes.end() ? 0 : entry->second;
}

inline void free(void* address) {
  size_t bytes;
  {
    auto& registry = mappings();
    std::lock_guard lock(registry.mutex);
    auto entry = registry.sizes.find(address);
    if (entry == registry.sizes.end()) abort();
    bytes = entry->second;
    registry.sizes.erase(entry);
  }
  CHECK_HIP(hipMemUnmap(address, bytes));
  CHECK_HIP(hipMemAddressFree(address, bytes));
}

inline void* map(hipMemGenericAllocationHandle_t allocation, size_t bytes) {
  int device;
  CHECK_HIP(hipGetDevice(&device));
  hipMemAccessDesc access[2] = {
      {{hipMemLocationTypeHostNuma, 0}, hipMemAccessFlagsProtReadWrite},
      {{hipMemLocationTypeDevice, device}, hipMemAccessFlagsProtReadWrite},
  };
  void* address = nullptr;
  CHECK_HIP(hipMemAddressReserve(&address, bytes, 0, nullptr, 0));
  CHECK_HIP(hipMemMap(address, bytes, 0, allocation, 0));
  CHECK_HIP(hipMemSetAccess(address, bytes, access, 2));
  {
    auto& registry = mappings();
    std::lock_guard lock(registry.mutex);
    registry.sizes.emplace(address, bytes);
  }
  return address;
}

inline void* allocate(size_t bytes) {
  unsigned node = 0;
  getcpu(nullptr, &node);
  hipMemAllocationProp prop{};
  prop.type = hipMemAllocationTypePinned;
  prop.requestedHandleTypes = hipMemHandleTypePosixFileDescriptor;
  prop.location = {hipMemLocationTypeHostNuma, static_cast<int>(node)};
  size_t alignment;
  CHECK_HIP(hipMemGetAllocationGranularity(&alignment, &prop, hipMemAllocationGranularityMinimum));
  if (!alignment || bytes > SIZE_MAX - (alignment - 1)) abort();
  const auto rounded = ((bytes + alignment - 1) / alignment) * alignment;
  hipMemGenericAllocationHandle_t allocation;
  CHECK_HIP(hipMemCreate(&allocation, rounded, &prop, 0));
  auto* address = map(allocation, rounded);
  CHECK_HIP(hipMemRelease(allocation));
  return address;
}

inline int export_descriptor(void* address) {
  hipMemGenericAllocationHandle_t allocation;
  int fd = -1;
  CHECK_HIP(hipMemRetainAllocationHandle(&allocation, address));
  CHECK_HIP(hipMemExportToShareableHandle(&fd, allocation, hipMemHandleTypePosixFileDescriptor, 0));
  CHECK_HIP(hipMemRelease(allocation));
  return fd;
}

inline void send_descriptor(int socket, int fd, size_t bytes) {
  iovec data{&bytes, sizeof(bytes)};
  alignas(cmsghdr) char control[CMSG_SPACE(sizeof(fd))]{};
  msghdr message{};
  message.msg_iov = &data;
  message.msg_iovlen = 1;
  message.msg_control = control;
  message.msg_controllen = sizeof(control);
  auto* header = CMSG_FIRSTHDR(&message);
  header->cmsg_level = SOL_SOCKET;
  header->cmsg_type = SCM_RIGHTS;
  header->cmsg_len = CMSG_LEN(sizeof(fd));
  memcpy(CMSG_DATA(header), &fd, sizeof(fd));
  if (sendmsg(socket, &message, MSG_NOSIGNAL) != sizeof(bytes)) fail("rocSHMEM sendmsg");
}

inline char* receive_mapping(int socket) {
  size_t bytes = 0;
  iovec data{&bytes, sizeof(bytes)};
  alignas(cmsghdr) char control[CMSG_SPACE(sizeof(int))]{};
  msghdr message{};
  message.msg_iov = &data;
  message.msg_iovlen = 1;
  message.msg_control = control;
  message.msg_controllen = sizeof(control);
  if (recvmsg(socket, &message, MSG_CMSG_CLOEXEC) != sizeof(bytes)) fail("rocSHMEM recvmsg");
  auto* header = CMSG_FIRSTHDR(&message);
  if (!bytes || (message.msg_flags & (MSG_TRUNC | MSG_CTRUNC)) || !header ||
      header->cmsg_level != SOL_SOCKET || header->cmsg_type != SCM_RIGHTS ||
      header->cmsg_len != CMSG_LEN(sizeof(int))) {
    abort();
  }
  int fd;
  memcpy(&fd, CMSG_DATA(header), sizeof(fd));
  File descriptor(fd);
  hipMemGenericAllocationHandle_t allocation;
  CHECK_HIP(hipMemImportFromShareableHandle(&allocation, reinterpret_cast<void*>(static_cast<intptr_t>(fd)),
                                           hipMemHandleTypePosixFileDescriptor));
  auto* address = map(allocation, bytes);
  CHECK_HIP(hipMemRelease(allocation));
  return static_cast<char*>(address);
}

struct Endpoint {
  sockaddr_un address{};
  socklen_t length = sizeof(address);
  pid_t pid = 0;
};

inline void check_peer(int socket, pid_t pid) {
  ucred credentials{};
  socklen_t length = sizeof(credentials);
  if (getsockopt(socket, SOL_SOCKET, SO_PEERCRED, &credentials, &length)) fail("rocSHMEM SO_PEERCRED");
  if (credentials.pid != pid || credentials.uid != geteuid()) abort();
}

inline void bootstrap_timeout(int socket) {
  const timeval wait{envvar::bootstrap::timeout.get_value(), 0};
  if (setsockopt(socket, SOL_SOCKET, SO_RCVTIMEO, &wait, sizeof(wait)) ||
      setsockopt(socket, SOL_SOCKET, SO_SNDTIMEO, &wait, sizeof(wait))) {
    fail("rocSHMEM socket timeout");
  }
}

inline void exchange(TcpBootstrap* bootstrap, int rank, char* local, char** bases) {
  const auto count = bootstrap->getNranks();
  File listener(socket(AF_UNIX, SOCK_SEQPACKET | SOCK_CLOEXEC, 0));
  bootstrap_timeout(listener.fd);
  sockaddr_un address{};
  address.sun_family = AF_UNIX;
  // Binding only the family asks Linux for an unused abstract socket address.
  if (bind(listener.fd, reinterpret_cast<sockaddr*>(&address), sizeof(address.sun_family))) fail("rocSHMEM bind");
  if (listen(listener.fd, count - 1)) fail("rocSHMEM listen");
  std::vector<Endpoint> endpoints(count);
  auto& self = endpoints[rank];
  self.pid = getpid();
  if (getsockname(listener.fd, reinterpret_cast<sockaddr*>(&self.address), &self.length)) {
    fail("rocSHMEM getsockname");
  }
  bootstrap->allGather(endpoints.data(), sizeof(Endpoint));

  File descriptor(export_descriptor(local));
  const auto bytes = mapped_size(local);
  bases[rank] = local;
  // Visit pairs in the same order at every PE so peers can exchange both descriptors without a broker.
  for (int lower = 0; lower < count; lower++) {
    for (int upper = lower + 1; upper < count; upper++) {
      if (rank == lower) {
        const auto& peer = endpoints[upper];
        File channel(socket(AF_UNIX, SOCK_SEQPACKET | SOCK_CLOEXEC, 0));
        bootstrap_timeout(channel.fd);
        if (peer.length <= sizeof(peer.address.sun_family) || peer.length > sizeof(peer.address)) abort();
        if (connect(channel.fd, reinterpret_cast<const sockaddr*>(&peer.address), peer.length)) {
          fail("rocSHMEM connect");
        }
        check_peer(channel.fd, peer.pid);
        send_descriptor(channel.fd, descriptor.fd, bytes);
        bases[upper] = receive_mapping(channel.fd);
      } else if (rank == upper) {
        File channel(accept4(listener.fd, nullptr, nullptr, SOCK_CLOEXEC));
        bootstrap_timeout(channel.fd);
        check_peer(channel.fd, endpoints[lower].pid);
        bases[lower] = receive_mapping(channel.fd);
        send_descriptor(channel.fd, descriptor.fd, bytes);
      }
    }
  }
}

}  // namespace rocshmem::local_ipc

#endif  // ZLOCM_ROCSHMEM_LOCAL_IPC_HPP
