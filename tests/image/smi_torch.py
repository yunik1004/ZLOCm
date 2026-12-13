"""torch.cuda's device queries that ROCm torch answers through AMD SMI (memory used, utilization, temperature,
power, clock) and the amdsmi Python package torch imports, with zlocm's libamd_smi, against what HIP reports."""
import torch

import amdsmi

n = torch.cuda.device_count()
assert n > 0
amdsmi.amdsmi_init()
handles = amdsmi.amdsmi_get_processor_handles()
assert len(handles) == n, (len(handles), n)
for i, h in enumerate(handles):
    free, total = torch.cuda.mem_get_info(i)
    used = torch.cuda.device_memory_used(i)
    vram = amdsmi.amdsmi_get_gpu_vram_usage(h)
    # AMD SMI counts in MiB; HIP's total is what CUDA can allocate, a little under the VRAM.
    assert 0.9 * vram["vram_total"] < total / 2**20 <= vram["vram_total"], (vram, total)
    assert 0 < used < total
    assert 0 <= torch.cuda.utilization(i) <= 100
    assert 0 <= torch.cuda.memory_usage(i) <= 100
    assert 10 < torch.cuda.temperature(i) < 110
    assert 0 < torch.cuda.power_draw(i) < 2000
    assert torch.cuda.clock_rate(i) > 0
    # torch matches CUDA_VISIBLE_DEVICES UUIDs against the ASIC serial: the first half of the GPU's UUID, as HIP's.
    asic = amdsmi.amdsmi_get_gpu_asic_info(h)
    uuid = str(torch.cuda.get_device_properties(i).uuid).replace("-", "")
    assert asic["asic_serial"][2:].lower() == uuid[:16], (asic["asic_serial"], uuid)
    assert asic["target_graphics_version"] == torch.cuda.get_device_properties(i).gcnArchName.split(":")[0]
    activity = amdsmi.amdsmi_get_gpu_activity(h)
    assert 0 <= activity["gfx_activity"] <= 100
    power = amdsmi.amdsmi_get_power_info(h)
    assert 0 < power["socket_power"] < 2000 and power["power_limit"] > 0
    print(i, torch.cuda.get_device_name(i), vram, activity, power["socket_power"], "W")
amdsmi.amdsmi_shut_down()
print("ok")
