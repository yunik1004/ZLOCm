target triple = "amdgcn-amd-amdhsa"

; First synchronize the logical workgroup and read its LDS, then synchronize
; the cluster and read the workgroup selected by the supplied lane mask.
@scratch = internal addrspace(3) global [64 x i32] undef, align 16

define amdgpu_kernel void @cluster_exchange(ptr addrspace(1) %output, ptr addrspace(1) %seen, i32 %peer_mask, i32 %width, i32 %height) #0 {
  %x = call i32 @llvm.amdgcn.workgroup.id.x()
  %y = call i32 @llvm.amdgcn.workgroup.id.y()
  %z = call i32 @llvm.amdgcn.workgroup.id.z()
  %slice = mul i32 %z, %height
  %row = add i32 %slice, %y
  %row_base = mul i32 %row, %width
  %group = add i32 %row_base, %x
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
  %peer = xor i32 %offset, %peer_mask
  %remote = getelementptr i32, ptr addrspace(1) %output, i32 %peer
  %recv = load volatile i32, ptr addrspace(1) %remote, align 4
  %dst = getelementptr i32, ptr addrspace(1) %seen, i32 %offset
  store volatile i32 %recv, ptr addrspace(1) %dst, align 4
  ret void
}

attributes #0 = { nounwind "amdgpu-cluster-dims"="2,1,1" }
declare i32 @llvm.amdgcn.workgroup.id.x()
declare i32 @llvm.amdgcn.workgroup.id.y()
declare i32 @llvm.amdgcn.workgroup.id.z()
declare i32 @llvm.amdgcn.workitem.id.x()
