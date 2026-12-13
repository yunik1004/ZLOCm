target triple = "amdgcn-amd-amdhsa"

@scratch = external addrspace(3) global [0 x i32], align 16

define amdgpu_kernel void @cluster_sample(ptr addrspace(1) %out, i32 %lds_offset) #0 {
entry:
  %x = call i32 @llvm.amdgcn.workgroup.id.x()
  %y = call i32 @llvm.amdgcn.workgroup.id.y()
  %item = call i32 @llvm.amdgcn.workitem.id.x()
  %row = shl i32 %y, 2
  %group = add i32 %row, %x
  %base = shl i32 %group, 6
  %index = add i32 %base, %item
  %value = add i32 %index, 1
  %offset = add i32 %lds_offset, %item
  %slot = getelementptr [0 x i32], ptr addrspace(3) @scratch, i32 0, i32 %offset
  store volatile i32 %value, ptr addrspace(3) %slot, align 4
  call void asm sideeffect "s_barrier_signal -3\0As_barrier_wait -3", "~{memory}"()
  %leader = icmp eq i32 %index, 0
  %pc_out = getelementptr i64, ptr addrspace(1) %out, i32 256
  %read = call i32 @sample_lds(ptr addrspace(3) %slot, ptr addrspace(1) %pc_out, i1 %leader)
  %result = getelementptr i32, ptr addrspace(1) %out, i32 %index
  store i32 %read, ptr addrspace(1) %result, align 4
  ret void
}

define internal i32 @sample_lds(ptr addrspace(3) %slot, ptr addrspace(1) %pc_out, i1 %leader) #1 {
entry:
  %pc = call i64 asm sideeffect "s_getpc_b64 $0", "=s"()
  br i1 %leader, label %record, label %start

record:
  store volatile i64 %pc, ptr addrspace(1) %pc_out, align 8
  br label %start

start:
  br label %sample

sample:
  %step = phi i32 [ 0, %start ], [ %next, %sample ]
  %read = load volatile i32, ptr addrspace(3) %slot, align 4
  %next = add i32 %step, 1
  %done = icmp eq i32 %next, 1024
  br i1 %done, label %finish, label %sample

finish:
  ret i32 %read
}

attributes #0 = { nounwind "amdgpu-cluster-dims"="2,2,1" }
attributes #1 = { noinline nounwind }
declare i32 @llvm.amdgcn.workgroup.id.x()
declare i32 @llvm.amdgcn.workgroup.id.y()
declare i32 @llvm.amdgcn.workitem.id.x()
