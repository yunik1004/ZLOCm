target triple = "amdgcn-amd-amdhsa"

@scratch = external addrspace(3) global [0 x i32], align 16
@static_scratch = internal addrspace(3) global [32768 x i32] undef, align 16

; Each workgroup uses its own LDS and one wave signals the cluster barrier.
; With early_exit set, the odd workgroups may leave the cluster before either barrier.
define amdgpu_kernel void @cluster_split(ptr addrspace(1) %output, ptr addrspace(1) %seen, i32 %group_size, i32 %early_exit, i32 %lds_offset) #0 {
entry:
  %group = call i32 @llvm.amdgcn.workgroup.id.x()
  %item = call i32 @llvm.amdgcn.workitem.id.x()
  %base = mul i32 %group, %group_size
  %offset = add i32 %base, %item
  %lds_index = add i32 %lds_offset, %item
  %source = getelementptr [0 x i32], ptr addrspace(3) @scratch, i32 0, i32 %lds_index
  store volatile i32 %offset, ptr addrspace(3) %source, align 4
  call void asm sideeffect "s_barrier_signal -1\0As_barrier_wait -1", "~{memory}"()
  %swapped = xor i32 %lds_index, 1
  %neighbor = getelementptr [0 x i32], ptr addrspace(3) @scratch, i32 0, i32 %swapped
  %value = load volatile i32, ptr addrspace(3) %neighbor, align 4
  %dst = getelementptr i32, ptr addrspace(1) %output, i32 %offset
  store volatile i32 %value, ptr addrspace(1) %dst, align 4
  call void asm sideeffect "s_barrier_signal -1\0As_barrier_wait -1", "~{memory}"()
  %last_bit = and i32 %group, %early_exit
  %retire = icmp ne i32 %last_bit, 0
  br i1 %retire, label %exit, label %choose

choose:
  %wave = call i32 asm sideeffect "s_bfe_u32 $0, ttmp8, 0x50019", "=s"()
  %leader = icmp eq i32 %wave, 0
  br i1 %leader, label %signal, label %wait

signal:
  call void asm sideeffect "s_barrier_signal -3", "~{memory}"()
  br label %wait

wait:
  call void asm sideeffect "s_barrier_wait -3", "~{memory}"()
  %peer = xor i32 %group, 1
  %other = mul i32 %peer, %group_size
  %peer_offset = add i32 %other, %item
  %remote = getelementptr i32, ptr addrspace(1) %output, i32 %peer_offset
  %recv = load volatile i32, ptr addrspace(1) %remote, align 4
  %dest = getelementptr i32, ptr addrspace(1) %seen, i32 %offset
  store volatile i32 %recv, ptr addrspace(1) %dest, align 4
  call void asm sideeffect "s_barrier_signal -1\0As_barrier_wait -1", "~{memory}"()
  br i1 %leader, label %signal_again, label %wait_again

signal_again:
  call void asm sideeffect "s_barrier_signal -3", "~{memory}"()
  br label %wait_again

wait_again:
  call void asm sideeffect "s_barrier_wait -3", "~{memory}"()
  br label %exit

exit:
  ret void
}

; A kernel eligible for fused translation. A large block size forces the runtime to select the
; separate-block variant without changing the code object's cluster metadata.
define amdgpu_kernel void @cluster_indices(ptr addrspace(1) %output, i32 %group_size) #0 {
  %group = call i32 @llvm.amdgcn.workgroup.id.x()
  %item = call i32 @llvm.amdgcn.workitem.id.x()
  %base = mul i32 %group, %group_size
  %index = add i32 %base, %item
  %dst = getelementptr i32, ptr addrspace(1) %output, i32 %index
  store i32 %index, ptr addrspace(1) %dst, align 4
  ret void
}

; This cluster always needs the device LDS pool, even with zero dynamic shared bytes.
define amdgpu_kernel void @cluster_static_large(ptr addrspace(1) %output, i32 %group_size) #0 {
  %group = call i32 @llvm.amdgcn.workgroup.id.x()
  %item = call i32 @llvm.amdgcn.workitem.id.x()
  %base = mul i32 %group, %group_size
  %index = add i32 %base, %item
  %tail = add i32 %item, 31232
  %src = getelementptr [32768 x i32], ptr addrspace(3) @static_scratch, i32 0, i32 %tail
  store volatile i32 %index, ptr addrspace(3) %src, align 4
  call void asm sideeffect "s_barrier_signal -1\0As_barrier_wait -1", "~{memory}"()
  %neighbor = xor i32 %tail, 1
  %other = getelementptr [32768 x i32], ptr addrspace(3) @static_scratch, i32 0, i32 %neighbor
  %value = load volatile i32, ptr addrspace(3) %other, align 4
  %dst = getelementptr i32, ptr addrspace(1) %output, i32 %index
  store i32 %value, ptr addrspace(1) %dst, align 4
  ret void
}

attributes #0 = { nounwind "amdgpu-cluster-dims"="1024,1024,1024" }
declare i32 @llvm.amdgcn.workgroup.id.x()
declare i32 @llvm.amdgcn.workitem.id.x()
