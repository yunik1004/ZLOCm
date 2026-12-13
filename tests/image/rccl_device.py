"""Exercise RCCL device windows and the host team ABI on CUDA."""

import argparse
import ctypes as ct
import os
from concurrent.futures import ThreadPoolExecutor


class Requirements(ct.Structure):
    # ncclDevCommRequirements_t from RCCL 2.30.4's nccl_device/core.h.
    _fields_ = [
        ("size", ct.c_size_t),
        ("magic", ct.c_uint),
        ("version", ct.c_uint),
        ("resources", ct.c_void_p),
        ("teams", ct.c_void_p),
        ("lsa_multimem", ct.c_bool),
        ("barriers", ct.c_int),
        ("lsa_barriers", ct.c_int),
        ("rail_gin_barriers", ct.c_int),
        ("lsa_lla2a_blocks", ct.c_int),
        ("lsa_lla2a_slots", ct.c_int),
        ("gin_force_enable", ct.c_bool),
        ("gin_context_count", ct.c_int),
        ("gin_signal_count", ct.c_int),
        ("gin_counter_count", ct.c_int),
        ("gin_connection_type", ct.c_int),
        ("gin_exclusive_contexts", ct.c_bool),
        ("gin_queue_depth", ct.c_int),
        ("gin_traffic_class", ct.c_int),
        ("world_gin_barriers", ct.c_int),
    ]


class UniqueId(ct.Structure):
    _fields_ = [("bytes", ct.c_byte * 128)]


class Team(ct.Structure):
    _fields_ = [("ranks", ct.c_int), ("rank", ct.c_int), ("stride", ct.c_int)]


class MultimemHandle(ct.Structure):
    _fields_ = [("base", ct.c_void_p)]


class Resource(ct.Structure):
    _fields_ = [
        ("next", ct.c_void_p), ("size", ct.c_size_t), ("align", ct.c_size_t),
        ("handle", ct.c_void_p), ("signals", ct.c_int), ("counters", ct.c_int),
        ("signal_start", ct.c_void_p), ("counter_start", ct.c_void_p),
    ]


class Properties(ct.Structure):
    _fields_ = [
        ("size", ct.c_size_t), ("magic", ct.c_uint), ("version", ct.c_uint),
        ("rank", ct.c_int), ("ranks", ct.c_int), ("device", ct.c_int), ("nvml_device", ct.c_int),
        ("device_api", ct.c_bool), ("multimem", ct.c_bool), ("gin_type", ct.c_int), ("lsa_teams", ct.c_int),
        ("host_rma", ct.c_bool), ("railed_gin_type", ct.c_int),
    ]


def call(library, name, types, *args, expected=0):
    function = getattr(library, name)
    function.argtypes = types
    function.restype = ct.c_int
    result = function(*args)
    assert result == expected, (name, result, expected)


def init_communicators(rccl, ranks, grouped):
    ptr, integer = ct.c_void_p, ct.c_int
    communicators = (ptr * ranks)()
    if not grouped:
        devices = (integer * ranks)(*[0] * ranks)
        call(rccl, "ncclCommInitAll", [ct.POINTER(ptr), integer, ct.POINTER(integer)], communicators, ranks, devices)
        return communicators
    unique_id = UniqueId()
    call(rccl, "ncclGetUniqueId", [ct.POINTER(UniqueId)], ct.byref(unique_id))
    call(rccl, "ncclGroupStart", [])
    for rank in range(ranks):
        output = ct.cast(ct.byref(communicators, rank * ct.sizeof(ptr)), ct.POINTER(ptr))
        call(rccl, "ncclCommInitRank", [ct.POINTER(ptr), integer, UniqueId, integer], output, ranks, unique_id, rank)
    call(rccl, "ncclGroupEnd", [])
    return communicators


def query_team(rccl, communicator, name):
    query = getattr(rccl, "ncclTeam" + name)
    query.argtypes = [ct.c_void_p]
    query.restype = Team
    return query(communicator)


def rank_conversion(rccl, name):
    convert = getattr(rccl, name)
    convert.argtypes = [ct.c_void_p, Team, ct.c_int]
    convert.restype = ct.c_int
    return convert


def check_teams(rccl, communicator, ranks, rank):
    teams = {}
    for name, expected in [("World", (ranks, rank, 1)), ("Lsa", (ranks, rank, 1)), ("Rail", (1, 0, ranks))]:
        team = query_team(rccl, communicator, name)
        actual = (team.ranks, team.rank, team.stride)
        assert actual == expected, (name, actual, expected)
        teams[name] = team
    for name in ["ncclTeamRankToWorld", "ncclTeamRankToLsa"]:
        convert = rank_conversion(rccl, name)
        for peer in range(ranks):
            assert convert(communicator, teams["Lsa"], peer) == peer, (name, peer)
        assert convert(communicator, teams["Rail"], 0) == rank, name


def requirement(rccl, name, types, args, words):
    handle, descriptor = (ct.c_uint32 * words)(*[0xFFFFFFFF] * words), Resource()
    ptr = ct.c_void_p
    call(rccl, name, [*types, ptr, ptr], *args, handle, ct.byref(descriptor))
    return handle, descriptor


def check_requirements(rccl):
    integer, ptr = ct.c_int, ct.c_void_p
    team = Team(4, 1, 1)
    h, r = requirement(rccl, "ncclLsaBarrierCreateRequirement", [Team, integer], [team, 5], 2)
    assert (r.size, r.align, r.handle, h[1]) == (140, 4, ct.addressof(h), 5)
    h, r = requirement(rccl, "ncclLLA2ACreateRequirement", [integer, integer], [2, 7], 2)
    assert (r.size, r.align, r.handle, h[1]) == (480, 16, ct.addressof(h), 7)
    h, r = requirement(rccl, "ncclGinBarrierCreateRequirement", [ptr, Team, integer], [None, team, 5], 2)
    assert (r.size, r.signals, r.signal_start) == (0, 20, ct.addressof(h))
    h, r = requirement(rccl, "ncclGinOutboxCreateRequirement", [integer, integer], [3, 5], 3)
    assert (r.size, r.align, r.handle, r.counters, r.counter_start, h[2]) == (
        768, 128, ct.addressof(h), 1536, ct.addressof(h) + 4, 7,
    )
    h, r = requirement(rccl, "ncclGinInboxA2ACreateRequirement", [Team, integer, integer], [team, 3, 6], 4)
    assert (r.size, r.align, r.handle, r.signals, r.signal_start, h[2], h[3]) == (
        768, 128, ct.addressof(h), 6180, ct.addressof(h) + 4, 6, 0x55555555,
    )


def check_vendor_selection(rccl, communicator, allocation):
    ptr, integer, size = ct.c_void_p, ct.c_int, ct.c_size_t
    # DDA private entry points report unavailable transport on this communicator. The ordinary collective still works.
    for stem, mangled_size, reduction in [
        ("AllGather", 19, False), ("AllToAll", 18, False),
        ("AllReduce", 19, True), ("ReduceScatter", 23, True),
    ]:
        operation = "nccl" + stem + "DdaIpc"
        reduction_suffix = "11ncclRedOp_t" if reduction else ""
        options = [0] if reduction else []
        eligible = getattr(rccl, f"_Z{mangled_size + 8}{operation}EligibleP8ncclCommPKvPvm14ncclDataType_t{reduction_suffix}")
        eligible.argtypes = [ptr, ptr, ptr, size, integer, *([integer] if reduction else [])]
        eligible.restype = ct.c_bool
        assert not eligible(communicator, allocation, allocation, 1, 7, *options)
        name = f"_Z{mangled_size}{operation}PKvPvm14ncclDataType_t{reduction_suffix}P8ncclCommP12ihipStream_t"
        call(rccl, name, [ptr, ptr, size, integer, *([integer] if reduction else []), ptr, ptr],
             allocation, allocation, 1, 7, *options, communicator, None, expected=5)


def check_legacy_host_teams(hip, rccl):
    provider = ct.CDLL(os.environ["ZLOCM_NCCL"])
    for name in ["ncclTeamWorld", "ncclTeamRankToWorld", "ncclLLA2ACalcSlots"]:
        assert not hasattr(provider, name), name
    communicator, = init_communicators(rccl, 1, False)
    team = query_team(rccl, communicator, "World")
    assert (team.ranks, team.rank, team.stride) == (1, 0, 1)
    convert = rank_conversion(rccl, "ncclTeamRankToWorld")
    assert convert(communicator, team, 0) == 0
    offset_team = Team(2, 1, 2)
    assert convert(communicator, offset_team, 0) == -2
    ptr, size, integer = ct.c_void_p, ct.c_size_t, ct.c_int
    copy = [ptr, ptr, size, integer]
    send, receive = ptr(), ptr()
    value, result = ct.c_int32(314159), ct.c_int32()
    for allocation in [send, receive]:
        call(hip, "hipMalloc", [ct.POINTER(ptr), size], ct.byref(allocation), ct.sizeof(value))
    call(hip, "hipMemcpy", copy, send, ct.byref(value), ct.sizeof(value), 1)
    # ncclInt32 = 2, ncclSum = 0.
    call(rccl, "ncclAllReduce", [ptr, ptr, size, integer, integer, ptr, ptr],
         send, receive, 1, 2, 0, communicator, None)
    call(hip, "hipDeviceSynchronize", [])
    call(hip, "hipMemcpy", copy, ct.byref(result), receive, ct.sizeof(result), 2)
    assert result.value == value.value
    for allocation in [send, receive]:
        call(hip, "hipFree", [ptr], allocation)
    call(rccl, "ncclCommDestroy", [ptr], communicator)
    print("RCCL host team and slot functions passed with the older NCCL provider")


def check_unavailable_multimem(rccl, window, offset, sentinel, *, legacy=False):
    ptr, size = ct.c_void_p, ct.c_size_t
    address = ptr(sentinel)
    call(rccl, "ncclGetLsaMultimemDevicePointer", [ptr, size, ct.POINTER(ptr)],
         window, offset, ct.byref(address), expected=5 if legacy else 0)
    assert address.value == (sentinel if legacy else None)
    address.value = sentinel
    call(rccl, "ncclGetMultimemDevicePointer", [ptr, size, MultimemHandle, ct.POINTER(ptr)],
         window, offset, MultimemHandle(), ct.byref(address), expected=5 if legacy else 4)
    assert address.value == sentinel


def check_nccl_window(hip, rccl, mode):
    ptr, size, integer = ct.c_void_p, ct.c_size_t, ct.c_int
    communicator, = init_communicators(rccl, 1, False)
    allocation, window = ptr(), ptr()
    allocation_size, offset = 4096, 64
    call(rccl, "ncclMemAlloc", [ct.POINTER(ptr), size], ct.byref(allocation), allocation_size)
    call(rccl, "ncclCommWindowRegister", [ptr, ptr, size, ct.POINTER(ptr), integer],
         communicator, allocation, allocation_size, ct.byref(window), 1)
    assert bool(window) == (mode != "disabled"), window
    if window:
        check_unavailable_multimem(rccl, window, offset, allocation.value, legacy=mode == "legacy")
    if mode == "enabled":
        user, lsa, peer = ptr(), ptr(), ptr()
        call(rccl, "ncclWinGetUserPtr", [ptr, ptr, ct.POINTER(ptr)], communicator, window, ct.byref(user))
        assert user.value == allocation.value
        for name, address in [("ncclGetLsaDevicePointer", lsa), ("ncclGetPeerDevicePointer", peer)]:
            call(rccl, name, [ptr, size, integer, ct.POINTER(ptr)], window, offset, 0, ct.byref(address))
        assert lsa.value and lsa.value == peer.value
        data, observed = ct.c_uint32(0x1267BA45), ct.c_uint32()
        copy = [ptr, ptr, size, integer]
        call(hip, "hipMemcpy", copy, peer, ct.byref(data), ct.sizeof(data), 1)
        call(hip, "hipMemcpy", copy, ct.byref(observed), allocation.value + offset, ct.sizeof(observed), 2)
        assert observed.value == data.value
    call(rccl, "ncclCommWindowDeregister", [ptr, ptr], communicator, window)
    call(rccl, "ncclMemFree", [ptr], allocation)
    call(rccl, "ncclCommDestroy", [ptr], communicator)
    print(f"RCCL host window check passed for NCCL mode {mode}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ranks", type=int, choices=(1, 2), default=1)
    parser.add_argument("--grouped-init", action="store_true", help="Initialize ranks with grouped ncclCommInitRank")
    parser.add_argument("--legacy-host-teams", action="store_true", help="Check host teams with an older NCCL provider")
    parser.add_argument("--nccl-windows", choices=("enabled", "disabled", "legacy"), help="Check NCCL-backed host windows")
    parser.add_argument("--requirements-only", action="store_true", help="Check host descriptors without a GPU")
    options = parser.parse_args()
    if options.nccl_windows in ("enabled", "legacy"):
        os.environ["NCCL_NVLS_ENABLE"] = "0"
    ranks = options.ranks
    if options.requirements_only:
        check_requirements(ct.CDLL("librccl.so.1"))
        print("RCCL host resource descriptors passed")
        return
    hip = ct.CDLL("libamdhip64.so.7", mode=ct.RTLD_GLOBAL)
    rccl = ct.CDLL("librccl.so.1")
    ptr, size, integer = ct.c_void_p, ct.c_size_t, ct.c_int
    version = integer()
    call(hip, "hipSetDevice", [integer], 0)
    for elements, width, slots in [(0, 9, 0), (3, 0, 0), (3, 1, 3), (3, 8, 3), (3, 9, 6), (3, 17, 9)]:
        call(rccl, "ncclLLA2ACalcSlots", [integer, integer], elements, width, expected=slots)
    if options.legacy_host_teams:
        check_legacy_host_teams(hip, rccl)
        return
    if options.nccl_windows:
        check_nccl_window(hip, rccl, options.nccl_windows)
        return
    call(rccl, "ncclGetVersion", [ct.POINTER(integer)], ct.byref(version))
    assert version.value == 23004, version.value
    check_requirements(rccl)
    communicators = init_communicators(rccl, ranks, options.grouped_init)

    allocation_size = 2 * 1024 * 1024

    def register(communicator):
        call(hip, "hipSetDevice", [integer], 0)
        requirements = Requirements(
            size=ct.sizeof(Requirements),
            magic=0xCAFEBEEF,
            version=version.value,
            lsa_barriers=2,
            gin_context_count=4,
            gin_traffic_class=-(1 << 31),
        )
        # Opaque output storage for the 2.30.4 device communicator.
        device_comm = (ct.c_uint64 * 512)()
        allocation, window = ptr(), ptr()
        lla_handle, lla = requirement(rccl, "ncclLLA2ACreateRequirement", [integer, integer], [2, 7], 2)
        requirements.resources = ct.addressof(lla)
        call(rccl, "ncclDevCommCreate", [ptr, ct.POINTER(Requirements), ptr],
             communicator, ct.byref(requirements), device_comm)
        assert lla_handle[0] != 0xFFFFFFFF
        props = Properties(size=ct.sizeof(Properties), magic=requirements.magic, version=version.value)
        call(rccl, "ncclCommQueryProperties", [ptr, ct.POINTER(Properties)], communicator, ct.byref(props))
        assert props.ranks == ranks and props.device_api, (props.ranks, props.device_api, props.lsa_teams)
        assert not props.multimem and props.gin_type == 0 and props.railed_gin_type == 0, (
            props.multimem, props.gin_type, props.railed_gin_type,
        )
        if ranks == 1:
            gin = Requirements.from_buffer_copy(requirements)
            gin.resources = None
            gin.gin_connection_type = 1
            rejected = (ct.c_uint64 * 512)()
            call(rccl, "ncclDevCommCreate", [ptr, ct.POINTER(Requirements), ptr],
                 communicator, ct.byref(gin), rejected, expected=4)

            # The provider's selector can only choose a real symmetric kernel for the reported topology.
            select = rccl.rcclSymKGetInfo
            select.argtypes = [ptr, integer, ct.c_uint64, integer, integer, *([ct.POINTER(integer)] * 3)]
            select.restype = integer
            algorithm, protocol, channels = integer(), integer(), integer()
            status = select(communicator, 4, 1024, 7, 0,
                            ct.byref(algorithm), ct.byref(protocol), ct.byref(channels))
            assert status in (0, 4), status
            if status == 0:
                assert algorithm.value >= 7 and protocol.value in (0, 2) and channels.value > 0
            print(f"RCCL symmetric scheduler status {status}, GIN unavailable without a supporting peer")
        call(rccl, "ncclMemAlloc", [ct.POINTER(ptr), size], ct.byref(allocation), allocation_size)
        call(rccl, "ncclCommWindowRegister", [ptr, ptr, size, ct.POINTER(ptr), integer],
             communicator, allocation, allocation_size, ct.byref(window), 1)
        assert window.value, "RCCL did not register a symmetric window"
        return communicator, device_comm, allocation, window

    def destroy(resource):
        call(hip, "hipSetDevice", [integer], 0)
        communicator, device_comm, allocation, window = resource
        call(rccl, "ncclCommWindowDeregister", [ptr, ptr], communicator, window)
        call(rccl, "ncclMemFree", [ptr], allocation)
        call(rccl, "ncclDevCommDestroy", [ptr, ptr], communicator, device_comm)
        call(rccl, "ncclCommDestroy", [ptr], communicator)

    def peer_of(rank):
        return (rank + 1) % ranks

    offset = 256
    marker = 0x1267_BA45_19E2_DF38
    copy = [ptr, ptr, size, integer]
    with ThreadPoolExecutor(max_workers=ranks) as executor:
        resources = list(executor.map(register, communicators))
        for rank, (communicator, _, allocation, window) in enumerate(resources):
            check_teams(rccl, communicator, ranks, rank)
            check_vendor_selection(rccl, communicator, allocation)
            check_unavailable_multimem(rccl, window, offset, allocation.value)
            lsa, peer = ptr(), ptr()
            for name, address in [("ncclGetLsaDevicePointer", lsa), ("ncclGetPeerDevicePointer", peer)]:
                call(rccl, name, [ptr, size, integer, ct.POINTER(ptr)],
                     window, offset, peer_of(rank), ct.byref(address))
            assert lsa.value and lsa.value == peer.value
            request = ct.c_uint64(marker + rank)
            call(hip, "hipMemcpy", copy, peer, ct.byref(request), ct.sizeof(request), 1)
        for rank, (_, _, allocation, _) in enumerate(resources):
            response = ct.c_uint64()
            call(hip, "hipMemcpy", copy, ct.byref(response), allocation.value + offset, ct.sizeof(response), 2)
            assert response.value == marker + peer_of(rank)
        list(executor.map(destroy, resources))
    print(f"RCCL host teams, device communicators and symmetric GPU windows passed for {ranks} rank(s)")


if __name__ == "__main__":
    main()
