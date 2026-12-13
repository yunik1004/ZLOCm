target triple = "amdgcn-amd-amdhsa"

@scratch = external addrspace(3) global [0 x i8], align 16

; One wave in each requesting workgroup issues the same four global reads. The extra waves let
; the same binary test one CUDA block per workgroup without adding more multicast participants.
define amdgpu_kernel void @cluster_multicast(ptr addrspace(1) %source, ptr addrspace(1) %output,
                                            i32 %mask, i32 %requesters, i32 %lds_offset) #0 {
entry:
  %lane = call i32 @llvm.amdgcn.workitem.id.x()
  %first_wave = icmp ult i32 %lane, 32
  br i1 %first_wave, label %initialize, label %exit

initialize:
  %group = call i32 @llvm.amdgcn.workgroup.id.x()
  %local_group = and i32 %group, 1
  %bit = shl i32 1, %local_group
  %enabled = and i32 %requesters, %bit
  %issues = icmp ne i32 %enabled, 0
  %lane_base = shl i32 %lane, 5
  %lds_base = add i32 %lds_offset, %lane_base
  %tile = getelementptr [0 x i8], ptr addrspace(3) @scratch, i32 0, i32 %lds_base
  store volatile <8 x i32> <i32 -1515870811, i32 -1515870811, i32 -1515870811, i32 -1515870811,
                             i32 -1515870811, i32 -1515870811, i32 -1515870811, i32 -1515870811>,
                             ptr addrspace(3) %tile, align 16
  br i1 %issues, label %load, label %collect

load:
  %in0 = getelementptr i8, ptr addrspace(1) %source, i32 %lane_base
  %in4 = getelementptr i8, ptr addrspace(1) %in0, i32 4
  %in8 = getelementptr i8, ptr addrspace(1) %in0, i32 8
  %in16 = getelementptr i8, ptr addrspace(1) %in0, i32 16
  %dst0 = ptrtoint ptr addrspace(3) %tile to i32
  %dst4 = add i32 %dst0, 4
  %dst8 = add i32 %dst0, 8
  %dst16 = add i32 %dst0, 16
  %saved_m0 = call i32 asm sideeffect "s_wait_dscnt 0\0As_mov_b32 $0, m0\0As_mov_b32 m0, $9\0Acluster_load_async_to_lds_b8 $1, $2, off\0Acluster_load_async_to_lds_b32 $3, $4, off\0Acluster_load_async_to_lds_b64 $5, $6, off scope:SCOPE_DEV\0Acluster_load_async_to_lds_b128 $7, $8, off scope:SCOPE_SYS\0As_wait_asynccnt 0\0As_mov_b32 m0, $0", "=&s,v,v,v,v,v,v,v,v,s,~{memory}"(i32 %dst0, ptr addrspace(1) %in0, i32 %dst4, ptr addrspace(1) %in4, i32 %dst8, ptr addrspace(1) %in8, i32 %dst16, ptr addrspace(1) %in16, i32 %mask)
  br label %collect

collect:
  %values = load volatile <8 x i32>, ptr addrspace(3) %tile, align 16
  %group_base = shl i32 %group, 10
  %destination = add i32 %group_base, %lane_base
  %out = getelementptr i8, ptr addrspace(1) %output, i32 %destination
  store <8 x i32> %values, ptr addrspace(1) %out, align 16
  br label %exit

exit:
  ret void
}

attributes #0 = { nounwind "amdgpu-cluster-dims"="2,1,1" }

; In clustered launches a non-receiving requester retains its destination VGPRs. An
; unclustered dispatch of this code treats the same instructions as ordinary global loads.
define amdgpu_kernel void @cluster_multicast_registers(ptr addrspace(1) %source, ptr addrspace(1) %output,
                                                      i32 %mask, i32 %requesters, i32 %unused) {
entry:
  %lane = call i32 @llvm.amdgcn.workitem.id.x()
  %first_wave = icmp ult i32 %lane, 32
  br i1 %first_wave, label %request, label %exit

request:
  %group = call i32 @llvm.amdgcn.workgroup.id.x()
  %local_group = and i32 %group, 1
  %bit = shl i32 1, %local_group
  %enabled = and i32 %requesters, %bit
  %issues = icmp ne i32 %enabled, 0
  %lane_base = shl i32 %lane, 5
  br i1 %issues, label %load, label %collect

load:
  %in0 = getelementptr i8, ptr addrspace(1) %source, i32 %lane_base
  %in8 = getelementptr i8, ptr addrspace(1) %in0, i32 8
  %in16 = getelementptr i8, ptr addrspace(1) %in0, i32 16
  %reads = call { i32, <2 x i32>, <4 x i32>, i32 } asm sideeffect
    "s_mov_b32 $3, m0\0As_mov_b32 m0, $7\0Acluster_load_b32 $0, $4, off\0Acluster_load_b64 $1, $5, off scope:SCOPE_DEV\0Acluster_load_b128 $2, $6, off scope:SCOPE_SYS\0As_wait_loadcnt 0\0As_mov_b32 m0, $3",
    "=&v,=&v,=&v,=&s,v,v,v,s,0,1,2,~{memory}"(ptr addrspace(1) %in0, ptr addrspace(1) %in8,
    ptr addrspace(1) %in16, i32 %mask, i32 -1515870811, <2 x i32> splat (i32 -1515870811),
    <4 x i32> splat (i32 -1515870811))
  %read0 = extractvalue { i32, <2 x i32>, <4 x i32>, i32 } %reads, 0
  %read8 = extractvalue { i32, <2 x i32>, <4 x i32>, i32 } %reads, 1
  %read16 = extractvalue { i32, <2 x i32>, <4 x i32>, i32 } %reads, 2
  br label %collect

collect:
  %val0 = phi i32 [ %read0, %load ], [ -1515870811, %request ]
  %val8 = phi <2 x i32> [ %read8, %load ], [ splat (i32 -1515870811), %request ]
  %val16 = phi <4 x i32> [ %read16, %load ], [ splat (i32 -1515870811), %request ]
  %group_base = shl i32 %group, 10
  %destination = add i32 %group_base, %lane_base
  %out = getelementptr i8, ptr addrspace(1) %output, i32 %destination
  %out4 = getelementptr i8, ptr addrspace(1) %out, i32 4
  %out8 = getelementptr i8, ptr addrspace(1) %out, i32 8
  %out16 = getelementptr i8, ptr addrspace(1) %out, i32 16
  store i32 %val0, ptr addrspace(1) %out, align 4
  store i32 -1515870811, ptr addrspace(1) %out4, align 4
  store <2 x i32> %val8, ptr addrspace(1) %out8, align 8
  store <4 x i32> %val16, ptr addrspace(1) %out16, align 16
  br label %exit

exit:
  ret void
}

declare i32 @llvm.amdgcn.workgroup.id.x()
declare i32 @llvm.amdgcn.workitem.id.x()
