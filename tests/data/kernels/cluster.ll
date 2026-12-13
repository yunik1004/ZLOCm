target triple = "amdgcn-amd-amdhsa"

; Each CUDA block represents two AMD workgroups. First synchronize the logical
; workgroup and read its LDS, then synchronize the cluster and read its peer.
@scratch = internal addrspace(3) global [64 x i32] undef, align 16

define amdgpu_kernel void @cluster_exchange(ptr addrspace(1) %output, ptr addrspace(1) %seen) #0 {
  %group = call i32 @llvm.amdgcn.workgroup.id.x()
  %item = call i32 @llvm.amdgcn.workitem.id.x()
  %base = shl i32 %group, 6
  %offset = add i32 %base, %item
  %source = getelementptr [64 x i32], ptr addrspace(3) @scratch, i32 0, i32 %item
  store volatile i32 %offset, ptr addrspace(3) %source, align 4
  call void asm sideeffect "s_barrier_signal -1\0As_barrier_wait -1", "~{memory}"()
  %swapped = xor i32 %item, 1
  %neighbor = getelementptr [64 x i32], ptr addrspace(3) @scratch, i32 0, i32 %swapped
  %value = load volatile i32, ptr addrspace(3) %neighbor, align 4
  %dest = getelementptr i32, ptr addrspace(1) %output, i32 %offset
  store volatile i32 %value, ptr addrspace(1) %dest, align 4
  call void asm sideeffect "s_barrier_signal -3\0As_barrier_wait -3", "~{memory}"()
  %peer = xor i32 %offset, 64
  %remote = getelementptr i32, ptr addrspace(1) %output, i32 %peer
  %recv = load volatile i32, ptr addrspace(1) %remote, align 4
  %dst = getelementptr i32, ptr addrspace(1) %seen, i32 %offset
  store volatile i32 %recv, ptr addrspace(1) %dst, align 4
  ret void
}

attributes #0 = { nounwind "amdgpu-cluster-dims"="2,1,1" }
declare i32 @llvm.amdgcn.workgroup.id.x()
declare i32 @llvm.amdgcn.workitem.id.x()
