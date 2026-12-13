target triple = "amdgcn-amd-amdhsa"

define amdgpu_kernel void @check_prefetch(ptr addrspace(1) %a, ptr addrspace(1) %b, ptr addrspace(1) %output, i32 %stride) {
  %item = call i32 @llvm.amdgcn.workitem.id.x()
  %offset = mul i32 %item, %stride
  %a_at = getelementptr i32, ptr addrspace(1) %a, i32 %offset
  %b_at = getelementptr i32, ptr addrspace(1) %b, i32 %offset
  %x = load volatile i32, ptr addrspace(1) %a_at, align 4
  %y = load volatile i32, ptr addrspace(1) %b_at, align 4
  %sum = add i32 %x, %y
  %at = getelementptr i32, ptr addrspace(1) %output, i32 %item
  store i32 %sum, ptr addrspace(1) %at, align 4
  %first = icmp eq i32 %item, 0
  br i1 %first, label %check_packet, label %exit

check_packet:
  %packet = call ptr addrspace(4) @llvm.amdgcn.dispatch.ptr()
  %header = load i32, ptr addrspace(4) %packet, align 4
  %result = getelementptr i32, ptr addrspace(1) %output, i32 64
  store i32 %header, ptr addrspace(1) %result, align 4
  br label %exit

exit:
  ret void
}

declare ptr addrspace(4) @llvm.amdgcn.dispatch.ptr()
declare i32 @llvm.amdgcn.workitem.id.x()
