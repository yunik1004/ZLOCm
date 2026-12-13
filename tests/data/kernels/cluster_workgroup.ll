target triple = "amdgcn-amd-amdhsa"

; Publish a per-lane flag between the split signal and wait. Neither the store nor the waits writes SCC.
define internal i32 @first_and_publish(ptr addrspace(1) %flag, i32 %ready) #1 {
  %first = call i32 asm sideeffect "s_barrier_signal_isfirst -1\0Aglobal_store_b32 $1, $2, off scope:SCOPE_SYS\0As_wait_storecnt 0\0As_barrier_wait -1\0As_wait_kmcnt 0\0As_cselect_b32 $0, 1, 0", "=s,v,v,~{scc},~{memory}"(ptr addrspace(1) %flag, i32 %ready)
  ret i32 %first
}

define internal i1 @await_flag(ptr addrspace(1) %flag, i32 %ready) #1 {
entry:
  br label %poll

poll:
  %count = phi i32 [0, %entry], [%next, %poll]
  %value = load volatile i32, ptr addrspace(1) %flag, align 4
  %arrived = icmp uge i32 %value, %ready
  %next = add i32 %count, 1
  %expired = icmp eq i32 %next, 32768
  %done = or i1 %arrived, %expired
  br i1 %done, label %end, label %poll

end:
  ret i1 %arrived
}

; A third wave exits after the first ordinary barrier. Thereafter wave 0 goes first for
; two generations. A first signal must return before wave 1 is permitted to signal.
define amdgpu_kernel void @cluster_workgroup_first(ptr addrspace(1) %output, ptr addrspace(1) %flags, i32 %group_size) #0 {
  call void @workgroup_first(ptr addrspace(1) %output, ptr addrspace(1) %flags, i32 %group_size)
  ret void
}

define amdgpu_kernel void @ordinary_workgroup_first(ptr addrspace(1) %output, ptr addrspace(1) %flags, i32 %group_size) {
  call void @workgroup_first(ptr addrspace(1) %output, ptr addrspace(1) %flags, i32 %group_size)
  ret void
}

define internal void @workgroup_first(ptr addrspace(1) %output, ptr addrspace(1) %flags, i32 %group_size) #2 {
entry:
  %group = call i32 @llvm.amdgcn.workgroup.id.x()
  %item = call i32 @llvm.amdgcn.workitem.id.x()
  %base = mul i32 %group, %group_size
  %index = add i32 %base, %item
  %dest = getelementptr i32, ptr addrspace(1) %output, i32 %index
  %lane = and i32 %item, 31
  %own_flag = add i32 %base, %lane
  %flag = getelementptr i32, ptr addrspace(1) %flags, i32 %own_flag
  call void asm sideeffect "s_barrier_signal -1\0As_barrier_wait -1", "~{memory}"()
  %wave = call i32 asm sideeffect "s_bfe_u32 $0, ttmp8, 0x50019", "=s,~{scc}"()
  switch i32 %wave, label %retire [i32 0, label %leader
                                   i32 1, label %follower]

retire:
  store i32 99, ptr addrspace(1) %dest, align 4
  ret void

leader:
  %first = call i32 @first_and_publish(ptr addrspace(1) %flag, i32 1)
  %state = call i32 asm sideeffect "s_barrier_signal -1\0As_get_barrier_state $0, -1\0As_wait_kmcnt 0", "=s,~{memory}"()
  store volatile i32 2, ptr addrspace(1) %flag, align 4
  call void asm sideeffect "s_barrier_wait -1", "~{memory}"()
  %first_bit = shl i32 %first, 31
  %report = or i32 %state, %first_bit
  store i32 %report, ptr addrspace(1) %dest, align 4
  ret void

follower:
  %leader_started = call i1 @await_flag(ptr addrspace(1) %flag, i32 1)
  br i1 %leader_started, label %wait_first, label %timeout

wait_first:
  call void asm sideeffect "s_barrier_signal -1\0As_barrier_wait -1", "~{memory}"()
  %leader_restarted = call i1 @await_flag(ptr addrspace(1) %flag, i32 2)
  br i1 %leader_restarted, label %wait_second, label %timeout

wait_second:
  %second = call i32 asm sideeffect "s_barrier_signal_isfirst -1\0As_barrier_wait -1\0As_wait_kmcnt 0\0As_cselect_b32 $0, 1, 0", "=s,~{scc},~{memory}"()
  store i32 %second, ptr addrspace(1) %dest, align 4
  ret void

timeout:
  store i32 -2, ptr addrspace(1) %dest, align 4
  ret void
}

define amdgpu_kernel void @cluster_single_wave_first(ptr addrspace(1) %output) #0 {
  %group = call i32 @llvm.amdgcn.workgroup.id.x()
  %item = call i32 @llvm.amdgcn.workitem.id.x()
  %base = mul i32 %group, 32
  %index = add i32 %base, %item
  %dest = getelementptr i32, ptr addrspace(1) %output, i32 %index
  %scc = call i32 asm sideeffect "s_cmp_lg_u32 0, 0\0As_barrier_signal_isfirst -1\0As_barrier_wait -1\0As_wait_kmcnt 0\0As_cselect_b32 $0, 1, 0", "=s,~{scc},~{memory}"()
  store i32 %scc, ptr addrspace(1) %dest, align 4
  ret void
}

define amdgpu_kernel void @cluster_workgroup_query(ptr addrspace(1) %output, i32 %group_size) #0 {
  %group = call i32 @llvm.amdgcn.workgroup.id.x()
  %item = call i32 @llvm.amdgcn.workitem.id.x()
  %base = mul i32 %group, %group_size
  %index = add i32 %base, %item
  %dest = getelementptr i32, ptr addrspace(1) %output, i32 %index
  %state = call i32 asm sideeffect "s_get_barrier_state $0, -1\0As_wait_kmcnt 0", "=s,~{memory}"()
  store i32 %state, ptr addrspace(1) %dest, align 4
  ret void
}

; The signal and wait cannot be coalesced: wave 1 needs the flag that wave 0 publishes after signaling.
define amdgpu_kernel void @cluster_ordinary_split(ptr addrspace(1) %output, ptr addrspace(1) %flags, i32 %group_size) #0 {
  call void @ordinary_split(ptr addrspace(1) %output, ptr addrspace(1) %flags, i32 %group_size)
  ret void
}

define amdgpu_kernel void @ordinary_workgroup_split(ptr addrspace(1) %output, ptr addrspace(1) %flags, i32 %group_size) {
  call void @ordinary_split(ptr addrspace(1) %output, ptr addrspace(1) %flags, i32 %group_size)
  ret void
}

define internal void @ordinary_split(ptr addrspace(1) %output, ptr addrspace(1) %flags, i32 %group_size) #2 {
entry:
  %group = call i32 @llvm.amdgcn.workgroup.id.x()
  %item = call i32 @llvm.amdgcn.workitem.id.x()
  %base = mul i32 %group, %group_size
  %index = add i32 %base, %item
  %dest = getelementptr i32, ptr addrspace(1) %output, i32 %index
  %lane = and i32 %item, 31
  %flag_index = add i32 %base, %lane
  %flag = getelementptr i32, ptr addrspace(1) %flags, i32 %flag_index
  call void asm sideeffect "s_barrier_signal -1\0As_barrier_wait -1", "~{memory}"()
  %wave = call i32 asm sideeffect "s_bfe_u32 $0, ttmp8, 0x50019", "=s,~{scc}"()
  switch i32 %wave, label %retire [i32 0, label %leader
                                   i32 1, label %follower]

retire:
  store i32 99, ptr addrspace(1) %dest, align 4
  ret void

leader:
  call void asm sideeffect "s_barrier_signal -1", "~{memory}"()
  store volatile i32 1, ptr addrspace(1) %flag, align 4
  call void asm sideeffect "s_barrier_wait -1", "~{memory}"()
  %other = getelementptr i32, ptr addrspace(1) %dest, i32 32
  %response = load volatile i32, ptr addrspace(1) %other, align 4
  %finished = add i32 %response, 1
  store i32 %finished, ptr addrspace(1) %dest, align 4
  ret void

follower:
  %leader_started = call i1 @await_flag(ptr addrspace(1) %flag, i32 1)
  br i1 %leader_started, label %signal, label %timeout

signal:
  store volatile i32 17, ptr addrspace(1) %dest, align 4
  call void asm sideeffect "s_barrier_signal -1\0As_barrier_wait -1", "~{memory}"()
  ret void

timeout:
  store volatile i32 -2, ptr addrspace(1) %dest, align 4
  ret void
}

attributes #0 = { nounwind "amdgpu-cluster-dims"="2,1,1" }
attributes #1 = { noinline nounwind }
attributes #2 = { alwaysinline nounwind }
declare i32 @llvm.amdgcn.workgroup.id.x()
declare i32 @llvm.amdgcn.workitem.id.x()
