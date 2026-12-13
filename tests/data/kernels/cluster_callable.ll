target triple = "amdgcn-amd-amdhsa"

@scratch = external addrspace(3) global [0 x i32], align 16

define internal i32 @read_lds(ptr addrspace(3) %peer) #1 {
  %value = load volatile i32, ptr addrspace(3) %peer, align 4
  %rank = call i32 asm sideeffect "s_getreg_b32 $0, hwreg(HW_REG_IB_STS2, 21, 4)", "=s"()
  %sum = add i32 %value, %rank
  ret i32 %sum
}

define amdgpu_kernel void @cluster_callable(ptr addrspace(1) %output, i32 %group_size, i32 %lds_offset) #0 {
  %group = call i32 @llvm.amdgcn.workgroup.id.x()
  %lane = call i32 @llvm.amdgcn.workitem.id.x()
  %base = mul i32 %group, %group_size
  %index = add i32 %base, %lane
  %slot = add i32 %lds_offset, %lane
  %address = getelementptr [0 x i32], ptr addrspace(3) @scratch, i32 0, i32 %slot
  store volatile i32 %index, ptr addrspace(3) %address, align 4
  call void asm sideeffect "s_barrier_signal -1\0As_barrier_wait -1", "~{memory}"()
  %other_slot = xor i32 %slot, 1
  %peer = getelementptr [0 x i32], ptr addrspace(3) @scratch, i32 0, i32 %other_slot
  %result = call i32 @read_lds(ptr addrspace(3) %peer)
  %out = getelementptr i32, ptr addrspace(1) %output, i32 %index
  store i32 %result, ptr addrspace(1) %out, align 4
  ret void
}

define internal i32 @wait_and_read(ptr addrspace(1) %peer) #1 {
  call void asm sideeffect "s_barrier_wait -3", "~{memory}"()
  %value = load volatile i32, ptr addrspace(1) %peer, align 4
  ret i32 %value
}

define internal i32 @nested_wait(ptr addrspace(1) %peer) #1 {
  %value = call i32 @wait_and_read(ptr addrspace(1) %peer)
  %result = xor i32 %value, 42
  ret i32 %result
}

; One wave per workgroup signals. The wait takes place two function calls deep, and the next
; generation must observe the state returned through both calls. Delay odd workgroups' second publication.
define amdgpu_kernel void @cluster_nested(ptr addrspace(1) %output, ptr addrspace(1) %seen, i32 %plane_size) #0 {
entry:
  %group = call i32 @llvm.amdgcn.workgroup.id.x()
  %lane = call i32 @llvm.amdgcn.workitem.id.x()
  %base = mul i32 %group, 64
  %index = add i32 %base, %lane
  %their_index = xor i32 %index, 64
  %ours = getelementptr i32, ptr addrspace(1) %output, i32 %index
  %theirs = getelementptr i32, ptr addrspace(1) %output, i32 %their_index
  %received = getelementptr i32, ptr addrspace(1) %seen, i32 %index
  %first = add i32 %index, 1000
  store volatile i32 %first, ptr addrspace(1) %ours, align 4
  call void asm sideeffect "s_barrier_signal -1\0As_barrier_wait -1", "~{memory}"()
  %wave = call i32 asm sideeffect "s_bfe_u32 $0, ttmp8, 0x50019", "=s"()
  %leader = icmp eq i32 %wave, 0
  br i1 %leader, label %first_signal, label %first_wait

first_signal:
  call void asm sideeffect "s_barrier_signal -3", "~{memory}"()
  br label %first_wait

first_wait:
  %first_recv = call i32 @nested_wait(ptr addrspace(1) %theirs)
  store volatile i32 %first_recv, ptr addrspace(1) %received, align 4
  %odd = and i32 %group, 1
  %delay = icmp ne i32 %odd, 0
  br i1 %delay, label %hold, label %publish

hold:
  %count = phi i32 [0, %first_wait], [%next, %hold]
  load volatile i32, ptr addrspace(1) %ours, align 4
  %next = add i32 %count, 1
  %enough = icmp eq i32 %next, 4096
  br i1 %enough, label %publish, label %hold

publish:
  %ours_next = getelementptr i32, ptr addrspace(1) %ours, i32 %plane_size
  %theirs_next = getelementptr i32, ptr addrspace(1) %theirs, i32 %plane_size
  %received_next = getelementptr i32, ptr addrspace(1) %received, i32 %plane_size
  %second = add i32 %index, 20000
  store volatile i32 %second, ptr addrspace(1) %ours_next, align 4
  call void asm sideeffect "s_barrier_signal -1\0As_barrier_wait -1", "~{memory}"()
  br i1 %leader, label %second_signal, label %second_wait

second_signal:
  call void asm sideeffect "s_barrier_signal -3", "~{memory}"()
  br label %second_wait

second_wait:
  %second_recv = call i32 @nested_wait(ptr addrspace(1) %theirs_next)
  store volatile i32 %second_recv, ptr addrspace(1) %received_next, align 4
  ret void
}

attributes #0 = { nounwind "amdgpu-cluster-dims"="2,1,1" }
attributes #1 = { noinline nounwind }
declare i32 @llvm.amdgcn.workgroup.id.x()
declare i32 @llvm.amdgcn.workitem.id.x()
