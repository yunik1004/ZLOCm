"""zlocm under torch in a ROCm image: device discovery, then host <-> device copies. Run by tools/test.sh --image."""
import torch

print("is_available", torch.cuda.is_available(), "count", torch.cuda.device_count())
p = torch.cuda.get_device_properties(0)
print(p.name, "|", p.gcnArchName, "| mem GiB", round(p.total_memory / 2**30, 1), "| CUs", p.multi_processor_count,
      "| warp", p.warp_size)
x = torch.tensor([1.0, 2.0, 3.0]).cuda()
print("device tensor", x.device)
print("back on host", x.cpu())
y = torch.empty(1 << 20, device="cuda")
y.copy_(torch.arange(1 << 20, dtype=torch.float32).cuda())
assert torch.equal(y.cpu(), torch.arange(1 << 20, dtype=torch.float32)), "1M-element round trip differs"
print("1M-element round trip ok")
