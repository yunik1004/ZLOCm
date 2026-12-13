target triple = "amdgcn-amd-amdhsa"

; Check the native packet layout alongside a cross-workgroup exchange. A dynamic cluster shape comes from AQL.
define amdgpu_kernel void @cluster_aql(ptr addrspace(1) %output, ptr addrspace(1) %seen, ptr addrspace(1) %words, i32 %width, i32 %peer_mask) #0 {
  %packet = call ptr addrspace(4) @llvm.amdgcn.dispatch.ptr()
  %header = load i32, ptr addrspace(4) %packet, align 4
  %shape_address = getelementptr i8, ptr addrspace(4) %packet, i32 20
  %shape = load i32, ptr addrspace(4) %shape_address, align 4
  %x = call i32 @llvm.amdgcn.workgroup.id.x()
  %y = call i32 @llvm.amdgcn.workgroup.id.y()
  %row = mul i32 %y, %width
  %group = add i32 %row, %x
  %item = call i32 @llvm.amdgcn.workitem.id.x()
  %base = shl i32 %group, 5
  %index = add i32 %base, %item
  %dest = getelementptr i32, ptr addrspace(1) %output, i32 %index
  store volatile i32 %index, ptr addrspace(1) %dest, align 4
  call void asm sideeffect "s_barrier_signal -3\0As_barrier_wait -3", "~{memory}"()
  %peer = xor i32 %index, %peer_mask
  %other = getelementptr i32, ptr addrspace(1) %output, i32 %peer
  %value = load volatile i32, ptr addrspace(1) %other, align 4
  %result = getelementptr i32, ptr addrspace(1) %seen, i32 %index
  store i32 %value, ptr addrspace(1) %result, align 4
  %word = shl i32 %index, 1
  %words_at = getelementptr i32, ptr addrspace(1) %words, i32 %word
  %next = getelementptr i32, ptr addrspace(1) %words_at, i32 1
  store i32 %header, ptr addrspace(1) %words_at, align 4
  store i32 %shape, ptr addrspace(1) %next, align 4
  ret void
}

attributes #0 = { nounwind "amdgpu-cluster-dims"="1024,1024,1024" }
declare ptr addrspace(4) @llvm.amdgcn.dispatch.ptr()
declare i32 @llvm.amdgcn.workgroup.id.x()
declare i32 @llvm.amdgcn.workgroup.id.y()
declare i32 @llvm.amdgcn.workitem.id.x()
