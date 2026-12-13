target triple = "amdgcn-amd-amdhsa"

@scratch = external addrspace(3) global [0 x i32], align 16

; TDM copies a 4x2 source tile with an 8-word row stride and stores a dense 4x2
; output tile. The last two words expose the LDS completion barrier.
define amdgpu_kernel void @cluster_tensor(ptr addrspace(1) %source, ptr addrspace(1) %output,
                                         i32 %mask, i32 %requesters, i32 %lds_offset) #0 {
entry:
  %lane = call i32 @llvm.amdgcn.workitem.id.x()
  %first_wave = icmp ult i32 %lane, 32
  br i1 %first_wave, label %initialize, label %exit

initialize:
  %base = getelementptr [0 x i32], ptr addrspace(3) @scratch, i32 0, i32 %lds_offset
  %slot = getelementptr i32, ptr addrspace(3) %base, i32 %lane
  store volatile i32 -1515870811, ptr addrspace(3) %slot, align 4
  %flag = getelementptr i32, ptr addrspace(3) %base, i32 40
  %leader = icmp eq i32 %lane, 0
  br i1 %leader, label %initialize_barrier, label %choose

initialize_barrier:
  store volatile i64 21474836485, ptr addrspace(3) %flag, align 8
  br label %choose

choose:
  %group = call i32 @llvm.amdgcn.workgroup.id.x()
  %local_group = and i32 %group, 1
  %bit = shl i32 1, %local_group
  %enabled = and i32 %requesters, %bit
  %issues = icmp ne i32 %enabled, 0
  %lds = ptrtoint ptr addrspace(3) %base to i32
  br i1 %issues, label %load, label %store

load:
  %src_addr = ptrtoint ptr addrspace(1) %source to i64
  %src_low = trunc i64 %src_addr to i32
  %src_upper = lshr i64 %src_addr, 32
  %src_high = trunc i64 %src_upper to i32
  %src_kind = or i32 %src_high, -2147483648
  %src0 = insertelement <4 x i32> <i32 1, i32 0, i32 0, i32 0>, i32 %lds, i32 1
  %src1 = insertelement <4 x i32> %src0, i32 %src_low, i32 2
  %src = insertelement <4 x i32> %src1, i32 %src_kind, i32 3
  %source_control = or i32 %mask, 2490368
  %flag_addr = ptrtoint ptr addrspace(3) %flag to i32
  %flag_index = lshr i32 %flag_addr, 3
  %shape = or i32 %flag_index, 262144
  %src_desc0 = insertelement <8 x i32> <i32 0, i32 0, i32 131072, i32 262144, i32 2, i32 8, i32 0, i32 0>, i32 %shape, i32 1
  %src_desc = insertelement <8 x i32> %src_desc0, i32 %source_control, i32 0
  call void asm sideeffect "s_wait_dscnt 0\0Atensor_load_to_lds $0, $1, $2, $2\0As_wait_tensorcnt 0", "s,s,s,~{memory}"(<4 x i32> %src, <8 x i32> %src_desc, <4 x i32> zeroinitializer)
  br label %store

store:
  %group_base = mul i32 %group, 10
  %out = getelementptr i32, ptr addrspace(1) %output, i32 %group_base
  %out_addr = ptrtoint ptr addrspace(1) %out to i64
  %out_low = trunc i64 %out_addr to i32
  %out_upper = lshr i64 %out_addr, 32
  %out_high = trunc i64 %out_upper to i32
  %out_kind = or i32 %out_high, -2147483648
  %dst0 = insertelement <4 x i32> <i32 1, i32 0, i32 0, i32 0>, i32 %lds, i32 1
  %dst1 = insertelement <4 x i32> %dst0, i32 %out_low, i32 2
  %dst = insertelement <4 x i32> %dst1, i32 %out_kind, i32 3
  %store_control = or i32 %mask, 131072
  %dst_desc = insertelement <8 x i32> <i32 0, i32 262144, i32 131072, i32 262144, i32 2, i32 4, i32 0, i32 0>, i32 %store_control, i32 0
  call void asm sideeffect "s_wait_dscnt 0\0Atensor_store_from_lds $0, $1, $2, $2\0As_wait_tensorcnt 0", "s,s,s,~{memory}"(<4 x i32> %dst, <8 x i32> %dst_desc, <4 x i32> zeroinitializer)
  br i1 %leader, label %report, label %exit

report:
  %state = load volatile <2 x i32>, ptr addrspace(3) %flag, align 8
  %state_out = getelementptr i32, ptr addrspace(1) %out, i32 8
  store <2 x i32> %state, ptr addrspace(1) %state_out, align 8
  br label %exit

exit:
  ret void
}

attributes #0 = { nounwind "amdgpu-cluster-dims"="2,1,1" }
declare i32 @llvm.amdgcn.workgroup.id.x()
declare i32 @llvm.amdgcn.workitem.id.x()
