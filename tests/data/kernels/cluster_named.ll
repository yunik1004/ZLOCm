target triple = "amdgcn-amd-amdhsa"

@scratch = external addrspace(3) global [0 x i32], align 16

define internal void @join_named() #1 {
  call void asm sideeffect "s_barrier_join 1", "~{memory}"()
  ret void
}

define internal i32 @signal_and_wait_named() #1 {
  %won = call i32 asm sideeffect "s_barrier_signal_isfirst 1\0As_barrier_wait 1\0As_cselect_b32 $0, 1, 0", "=s,~{scc},~{memory}"()
  ret i32 %won
}

; Assemble this kernel with .amdhsa_named_barrier_count 1 (four named barriers).
; Wave 0 must be able to signal before wave 1 is allowed to signal. Both waves
; then wait on barrier 1, joined in a function call, using a different immediate, 2.
define amdgpu_kernel void @cluster_named(ptr addrspace(1) %output, ptr addrspace(1) %first, i32 %lds_offset) #0 {
  %group = call i32 @llvm.amdgcn.workgroup.id.x()
  %item = call i32 @llvm.amdgcn.workitem.id.x()
  %base = shl i32 %group, 6
  %index = add i32 %base, %item
  %lds_index = add i32 %lds_offset, %item
  %own = getelementptr [0 x i32], ptr addrspace(3) @scratch, i32 0, i32 %lds_index
  store volatile i32 %index, ptr addrspace(3) %own, align 4
  %saved = call i32 asm sideeffect "s_mov_b32 $0, m0\0As_wait_dscnt 0\0As_bfe_u32 s20, ttmp8, 0x50019\0As_cmp_lg_u32 s20, 0\0As_cbranch_scc1 1f\0As_mov_b32 m0, 0x20001\0As_barrier_init m0\0A1:\0As_barrier_signal -1\0As_barrier_wait -1\0As_mov_b32 m0, $0", "=&s,~{s20},~{scc},~{memory}"()
  call void @join_named()
  call void asm sideeffect "s_barrier_signal -1\0As_barrier_wait -1\0As_bfe_u32 s20, ttmp8, 0x50019\0As_cmp_lg_u32 s20, 0\0As_cbranch_scc1 2f\0As_barrier_signal 1\0A2:\0As_barrier_signal -1\0As_barrier_wait -1\0As_cmp_eq_u32 s20, 0\0As_cbranch_scc1 3f\0As_barrier_signal 1\0A3:\0As_barrier_wait 2", "~{s20},~{scc},~{memory}"()
  %peer_index = xor i32 %lds_index, 32
  %peer = getelementptr [0 x i32], ptr addrspace(3) @scratch, i32 0, i32 %peer_index
  %value = load volatile i32, ptr addrspace(3) %peer, align 4
  %dst = getelementptr i32, ptr addrspace(1) %output, i32 %index
  store i32 %value, ptr addrspace(1) %dst, align 4
  %won = call i32 @signal_and_wait_named()
  %first_dst = getelementptr i32, ptr addrspace(1) %first, i32 %index
  store i32 %won, ptr addrspace(1) %first_dst, align 4
  ret void
}

; Wave 0 signals and waits. Wave 1 leaves, completing that generation without a second signal.
define amdgpu_kernel void @cluster_named_leave(ptr addrspace(1) %output, i32 %group_size, i32 %plane_size) #0 {
entry:
  %group = call i32 @llvm.amdgcn.workgroup.id.x()
  %item = call i32 @llvm.amdgcn.workitem.id.x()
  %base = mul i32 %group, %group_size
  %index = add i32 %base, %item
  %some_data = getelementptr i32, ptr addrspace(1) %output, i32 %index
  %wave = call i32 asm sideeffect "s_bfe_u32 $0, ttmp8, 0x50019", "=s,~{scc}"()
  %leader = icmp eq i32 %wave, 0
  br i1 %leader, label %initialize, label %join

initialize:
  call void asm sideeffect "s_mov_b32 s20, m0\0As_mov_b32 m0, 0x20001\0As_barrier_init m0\0As_wait_kmcnt 0\0As_mov_b32 m0, s20", "~{s20},~{memory}"()
  br label %join

join:
  call void asm sideeffect "s_barrier_signal -1\0As_barrier_wait -1\0As_barrier_join 1\0As_barrier_signal -1\0As_barrier_wait -1", "~{memory}"()
  br i1 %leader, label %signal, label %before_leave

signal:
  call void asm sideeffect "s_barrier_signal 1\0As_wait_kmcnt 0", "~{memory}"()
  br label %before_leave

before_leave:
  call void asm sideeffect "s_barrier_signal -1\0As_barrier_wait -1", "~{memory}"()
  %first_state = call i32 asm sideeffect "s_mov_b32 s20, m0\0As_mov_b32 m0, 0x20001\0As_get_barrier_state $0, m0\0As_wait_kmcnt 0\0As_mov_b32 m0, s20", "=&s,~{s20},~{memory}"()
  store i32 %first_state, ptr addrspace(1) %some_data, align 4
  call void asm sideeffect "s_barrier_signal -1\0As_barrier_wait -1", "~{memory}"()
  br i1 %leader, label %wait, label %leave

wait:
  call void asm sideeffect "s_barrier_wait 2", "~{memory}"()
  br label %completed

leave:
  %last = call i32 asm sideeffect "s_barrier_leave\0As_wait_kmcnt 0\0As_cselect_b32 $0, 1, 0", "=s,~{scc},~{memory}"()
  br label %completed

completed:
  %first_leave = phi i32 [-1, %wait], [%last, %leave]
  %first_leave_at = getelementptr i32, ptr addrspace(1) %some_data, i32 %plane_size
  store i32 %first_leave, ptr addrspace(1) %first_leave_at, align 4
  call void asm sideeffect "s_barrier_signal -1\0As_barrier_wait -1", "~{memory}"()
  %next_state = call i32 asm sideeffect "s_get_barrier_state $0, 1\0As_wait_kmcnt 0", "=s,~{memory}"()
  %next_state_at = getelementptr i32, ptr addrspace(1) %first_leave_at, i32 %plane_size
  store i32 %next_state, ptr addrspace(1) %next_state_at, align 4
  call void asm sideeffect "s_barrier_signal -1\0As_barrier_wait -1", "~{memory}"()
  %last_leave = call i32 asm sideeffect "s_barrier_leave\0As_wait_kmcnt 0\0As_cselect_b32 $0, 1, 0", "=s,~{scc},~{memory}"()
  %last_leave_at = getelementptr i32, ptr addrspace(1) %next_state_at, i32 %plane_size
  store i32 %last_leave, ptr addrspace(1) %last_leave_at, align 4
  call void asm sideeffect "s_barrier_signal -1\0As_barrier_wait -1", "~{memory}"()
  %final_state = call i32 asm sideeffect "s_get_barrier_state $0, 1\0As_wait_kmcnt 0", "=s,~{memory}"()
  %final_state_at = getelementptr i32, ptr addrspace(1) %last_leave_at, i32 %plane_size
  store i32 %final_state, ptr addrspace(1) %final_state_at, align 4
  %invalid = call i32 asm sideeffect "s_get_barrier_state $0, 5\0As_wait_kmcnt 0", "=s,~{memory}"()
  %invalid_at = getelementptr i32, ptr addrspace(1) %final_state_at, i32 %plane_size
  store i32 %invalid, ptr addrspace(1) %invalid_at, align 4
  ret void
}

attributes #0 = { nounwind "amdgpu-cluster-dims"="2,1,1" }
attributes #1 = { noinline nounwind }
declare i32 @llvm.amdgcn.workgroup.id.x()
declare i32 @llvm.amdgcn.workitem.id.x()
