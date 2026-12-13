"""Compare both SMI tools' JSON device and sensor output with read-only NVML queries."""

import concurrent.futures
import ctypes as c
import json
import re
import subprocess
import sys
from pathlib import Path


MIB = 1024 * 1024
CLI = Path(__file__).with_name("smi_cli.py")


class PciInfo(c.Structure):
    _fields_ = [
        ("legacy_id", c.c_char * 16),
        ("domain", c.c_uint),
        ("bus", c.c_uint),
        ("device", c.c_uint),
        ("device_id", c.c_uint),
        ("subsystem_id", c.c_uint),
        ("bus_id", c.c_char * 32),
    ]


class Memory(c.Structure):
    _fields_ = [("total", c.c_uint64), ("free", c.c_uint64), ("used", c.c_uint64)]


def bus_id(text):
    return tuple(int(field, 16) for field in re.split(r"[:.]", text))


def query(lib, name, args, output):
    status = getattr(lib, name)(*args, c.byref(output))
    if status == 3:  # NVML_ERROR_NOT_SUPPORTED
        return None
    assert status == 0, (name, status)
    return output


def devices(lib):
    count = query(lib, "nvmlDeviceGetCount_v2", (), c.c_uint()).value
    result = {}
    for i in range(count):
        handle = query(lib, "nvmlDeviceGetHandleByIndex_v2", (i,), c.c_void_p())
        pci = query(lib, "nvmlDeviceGetPciInfo_v3", (handle,), PciInfo())
        result[bus_id(pci.bus_id.decode())] = handle
    assert result, "NVML found no GPU"
    return result


def sample(lib, handle):
    def scalar(name, *args):
        result = query(lib, name, (handle, *args), c.c_uint())
        return None if result is None else result.value

    memory = query(lib, "nvmlDeviceGetMemoryInfo", (handle,), Memory())
    power = scalar("nvmlDeviceGetPowerUsage")
    return {
        "total": memory.total,
        "used": memory.used,
        "temperature": scalar("nvmlDeviceGetTemperature", 0),
        "power": None if power is None else power / 1000,
        "graphics": scalar("nvmlDeviceGetClockInfo", 0),
        "memory": scalar("nvmlDeviceGetClockInfo", 2),
    }


def smi(*args):
    output = subprocess.check_output([sys.executable, CLI, *args, "--json"], text=True, timeout=30)
    return json.loads(output)


def measured_smi(lib, cards, *args):
    # Loading a SMI tool can create a GPU context and change its clocks and allocation usage. Sample while it runs.
    readings = {bdf: [sample(lib, handle)] for bdf, handle in cards.items()}
    with concurrent.futures.ThreadPoolExecutor(max_workers=1) as executor:
        output = executor.submit(smi, *args)
        while True:
            for bdf, handle in cards.items():
                readings[bdf].append(sample(lib, handle))
            try:
                return output.result(timeout=0.02), readings
            except concurrent.futures.TimeoutError:
                pass


def value(field):
    if field is None or field == "N/A":
        return None
    if isinstance(field, dict):
        field = field["value"]
    if isinstance(field, str) and field.startswith("("):
        field = re.fullmatch(r"\(([0-9]+)Mhz\)", field, re.IGNORECASE)[1]
    return float(field)


def check(tool, bdf, readings, fields):
    # The tools round at display precision. Sensor values may also change between NVML reads.
    margin = {"total": 0, "used": MIB, "temperature": 2, "power": 10, "graphics": 30, "memory": 30}
    for key, result in fields.items():
        expected = [sample[key] for sample in readings if sample[key] is not None]
        if expected:
            lo, hi = min(expected) - margin[key], max(expected) + margin[key]
            assert result is not None and lo <= result <= hi, (tool, bdf, key, result, lo, hi)
        else:
            assert result is None, (tool, bdf, key, result, "sensor unavailable")


def main():
    lib = c.CDLL("libnvidia-ml.so.1")
    assert lib.nvmlInit_v2() == 0
    try:
        cards = devices(lib)
        listing = smi("amd-smi", "list")
        indices = {gpu["gpu"]: bus_id(gpu["bdf"]) for gpu in listing}
        assert set(indices.values()) == set(cards) and len(listing) == len(cards), (listing, cards)
        metrics, readings = measured_smi(lib, cards, "amd-smi", "metric")
        amd = metrics["gpu_data"]
        assert {gpu["gpu"] for gpu in amd} == set(indices) and len(amd) == len(indices)
        for gpu in amd:
            bdf = indices[gpu["gpu"]]
            memory = gpu["mem_usage"]
            clocks = gpu["clock"]
            temperatures = gpu["temperature"]
            assert temperatures["edge"] == "N/A", (gpu["gpu"], temperatures)
            check("amd-smi", bdf, readings[bdf], {
                "total": value(memory["total_vram"]) * MIB,
                "used": value(memory["used_vram"]) * MIB,
                "temperature": value(temperatures["hotspot"]),
                "power": value(gpu["power"]["socket_power"]),
                "graphics": value(clocks["gfx_0"]["clk"]),
                "memory": value(clocks["mem_0"]["clk"]),
            })
        rsmi, readings = measured_smi(
            lib, cards, "rocm-smi", "--showbus", "--showmeminfo", "vram", "--showtemp", "--showpower", "--showclocks"
        )
        assert {bus_id(gpu["PCI Bus"]) for gpu in rsmi.values()} == set(cards) and len(rsmi) == len(cards)
        for gpu in rsmi.values():
            bdf = bus_id(gpu["PCI Bus"])
            assert "Temperature (Sensor edge) (C)" not in gpu, gpu
            check("rocm-smi", bdf, readings[bdf], {
                "total": value(gpu["VRAM Total Memory (B)"]),
                "used": value(gpu["VRAM Total Used Memory (B)"]),
                "temperature": value(gpu.get("Temperature (Sensor junction) (C)")),
                "power": value(gpu.get("Current Socket Graphics Package Power (W)")),
                "graphics": value(gpu.get("sclk clock speed:")),
                "memory": value(gpu.get("mclk clock speed:")),
            })
    finally:
        assert lib.nvmlShutdown() == 0


if __name__ == "__main__":
    main()
