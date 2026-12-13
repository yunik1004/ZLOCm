target triple = "amdgcn-amd-amdhsa"

@scratch = external addrspace(3) global [0 x i32], align 16

; Two calls to the same in-entry routine, each reading its logical workgroup's LDS and cluster state.
define amdgpu_kernel void @cluster_local_call(ptr addrspace(1) %output, i32 %group_size, i32 %lds_offset) #0 {
  %group = call i32 @llvm.amdgcn.workgroup.id.x()
  %item = call i32 @llvm.amdgcn.workitem.id.x()
  %group_base = mul i32 %group, %group_size
  %index = add i32 %group_base, %item
  %own_slot = add i32 %lds_offset, %item
  %own = getelementptr [0 x i32], ptr addrspace(3) @scratch, i32 0, i32 %own_slot
  store volatile i32 %index, ptr addrspace(3) %own, align 4
  call void asm sideeffect "s_barrier_signal -1\0As_barrier_wait -1", "~{memory}"()
  %neighbor_slot = xor i32 %own_slot, 1
  %neighbor = getelementptr [0 x i32], ptr addrspace(3) @scratch, i32 0, i32 %neighbor_slot
  %lds = ptrtoint ptr addrspace(3) %neighbor to i32
  %result = call i32 asm sideeffect "v_mov_b32_e32 $0, 0\0As_call_i64 s[20:21], 1f\0As_call_i64 s[20:21], 1f\0As_branch 2f\0A1:\0Ads_load_b32 v12, $1\0As_getreg_b32 s22, hwreg(HW_REG_IB_STS2, 21, 4)\0As_wait_dscnt 0\0Av_add_nc_u32_e32 $0, v12, $0\0Av_add_nc_u32_e32 $0, s22, $0\0As_set_pc_i64 s[20:21]\0A2:", "=&v,v,~{s20},~{s21},~{s22},~{v12},~{memory}"(i32 %lds)
  %out = getelementptr i32, ptr addrspace(1) %output, i32 %index
  store i32 %result, ptr addrspace(1) %out, align 4
  ret void
}

attributes #0 = { nounwind "amdgpu-cluster-dims"="2,1,1" }
declare i32 @llvm.amdgcn.workgroup.id.x()
declare i32 @llvm.amdgcn.workitem.id.x()
