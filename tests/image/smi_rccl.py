"""The ROCm SMI calls of RCCL's topology detection (rocm_smi_wrap.cc) on zlocm's librocm_smi64, then a one-rank
communicator's initialization (no collective runs) on the librccl.so.1 in place (zlocm's under zlocm-run)."""
import ctypes as C
import sys

r = C.CDLL("/opt/rocm/lib/librocm_smi64.so.1")


class Version(C.Structure):
    _fields_ = [("major", C.c_uint32), ("minor", C.c_uint32), ("patch", C.c_uint32), ("build", C.c_char_p)]


assert r.rsmi_init(C.c_uint64(0)) == 0
v = Version()
assert r.rsmi_version_get(C.byref(v)) == 0 and (v.major, v.minor) == (7, 8)
n = C.c_uint32()
assert r.rsmi_num_monitor_devices(C.byref(n)) == 0 and n.value > 0
fw = C.c_uint64()
assert r.rsmi_dev_firmware_version_get(0, 18, C.byref(fw)) == 2  # XGMI firmware: not supported
for i in range(n.value):
    bdf = C.c_uint64()
    assert r.rsmi_dev_pci_id_get(i, C.byref(bdf)) == 0
    for j in range(n.value):
        hops, kind, weight = C.c_uint64(), C.c_uint32(), C.c_uint64()
        assert r.rsmi_topo_get_link_type(i, j, C.byref(hops), C.byref(kind)) == 0
        assert r.rsmi_topo_get_link_weight(i, j, C.byref(weight)) == 0
        lo, hi = C.c_uint64(), C.c_uint64()
        if i != j:
            assert r.rsmi_minmax_bandwidth_get(i, j, C.byref(lo), C.byref(hi)) in (0, 2)
assert r.rsmi_shut_down() == 0

rccl = C.CDLL("/opt/rocm/lib/librccl.so.1")


class UniqueId(C.Structure):
    _fields_ = [("internal", C.c_char * 128)]


uid = UniqueId()
assert rccl.ncclGetUniqueId(C.byref(uid)) == 0
comm = C.c_void_p()
status = rccl.ncclCommInitRank(C.byref(comm), 1, uid, 0)
if status != 0:
    err = rccl.ncclGetErrorString
    err.restype = C.c_char_p
    print("ncclCommInitRank:", err(status).decode())
    sys.exit(1)
count = C.c_int()
assert rccl.ncclCommCount(comm, C.byref(count)) == 0 and count.value == 1
assert rccl.ncclCommDestroy(comm) == 0
print("ok")
