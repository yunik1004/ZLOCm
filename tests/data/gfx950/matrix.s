
/data/gfx950/matrix.co:	file format elf64-amdgpu

Disassembly of section .text:

000000000000a200 <mfma_f32_32x32x1_2b_f32>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000A200: C00A0100 00000000
	v_lshlrev_b32_e32 v34, 2, v0                               // 00000000A208: 24440082
	v_mov_b32_e32 v35, 0                                       // 00000000A20C: 7E460280
	s_movk_i32 s2, 0x7c                                        // 00000000A210: B002007C
	s_load_dwordx2 s[0:1], s[0:1], 0x10                        // 00000000A214: C0060000 00000010
	s_waitcnt lgkmcnt(0)                                       // 00000000A21C: BF8CC07F
	global_load_dword v1, v34, s[6:7]                          // 00000000A220: DC508000 01060022
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[34:35]                 // 00000000A228: D2080002 04890006
	v_mad_u64_u32 v[36:37], s[2:3], v0, s2, v[2:3]             // 00000000A230: D1E80224 04080500
	global_load_dwordx4 v[30:33], v[36:37], off offset:368     // 00000000A238: DC5C8170 1E7F0024
	global_load_dwordx4 v[26:29], v[36:37], off offset:352     // 00000000A240: DC5C8160 1A7F0024
	global_load_dwordx4 v[22:25], v[36:37], off offset:336     // 00000000A248: DC5C8150 167F0024
	global_load_dwordx4 v[18:21], v[36:37], off offset:320     // 00000000A250: DC5C8140 127F0024
	global_load_dwordx4 v[14:17], v[36:37], off offset:304     // 00000000A258: DC5C8130 0E7F0024
	global_load_dwordx4 v[10:13], v[36:37], off offset:288     // 00000000A260: DC5C8120 0A7F0024
	global_load_dword v35, v34, s[0:1]                         // 00000000A268: DC508000 23000022
	global_load_dwordx4 v[6:9], v[36:37], off offset:272       // 00000000A270: DC5C8110 067F0024
	global_load_dwordx4 v[2:5], v[36:37], off offset:256       // 00000000A278: DC5C8100 027F0024
	v_lshlrev_b32_e32 v0, 7, v0                                // 00000000A280: 24000087
	s_waitcnt vmcnt(0)                                         // 00000000A284: BF8C0F70
	v_mfma_f32_32x32x1_2b_f32 v[2:33], v1, v35, v[2:33]        // 00000000A288: D3C00002 040A4701
	s_nop 15                                                   // 00000000A290: BF80000F
	s_nop 1                                                    // 00000000A294: BF800001
	global_store_dwordx4 v0, v[26:29], s[4:5] offset:96        // 00000000A298: DC7C8060 00041A00
	global_store_dwordx4 v0, v[30:33], s[4:5] offset:112       // 00000000A2A0: DC7C8070 00041E00
	global_store_dwordx4 v0, v[18:21], s[4:5] offset:64        // 00000000A2A8: DC7C8040 00041200
	global_store_dwordx4 v0, v[22:25], s[4:5] offset:80        // 00000000A2B0: DC7C8050 00041600
	global_store_dwordx4 v0, v[10:13], s[4:5] offset:32        // 00000000A2B8: DC7C8020 00040A00
	global_store_dwordx4 v0, v[14:17], s[4:5] offset:48        // 00000000A2C0: DC7C8030 00040E00
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 00000000A2C8: DC7C8000 00040200
	global_store_dwordx4 v0, v[6:9], s[4:5] offset:16          // 00000000A2D0: DC7C8010 00040600
	s_endpgm                                                   // 00000000A2D8: BF810000
	s_nop 0                                                    // 00000000A2DC: BF800000
	s_nop 0                                                    // 00000000A2E0: BF800000
	s_nop 0                                                    // 00000000A2E4: BF800000
	s_nop 0                                                    // 00000000A2E8: BF800000
	s_nop 0                                                    // 00000000A2EC: BF800000
	s_nop 0                                                    // 00000000A2F0: BF800000
	s_nop 0                                                    // 00000000A2F4: BF800000
	s_nop 0                                                    // 00000000A2F8: BF800000
	s_nop 0                                                    // 00000000A2FC: BF800000

000000000000a300 <mfma_f32_16x16x1_4b_f32>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000A300: C00A0100 00000000
	v_lshlrev_b32_e32 v18, 2, v0                               // 00000000A308: 24240082
	v_mov_b32_e32 v19, 0                                       // 00000000A30C: 7E260280
	s_load_dwordx2 s[0:1], s[0:1], 0x10                        // 00000000A310: C0060000 00000010
	s_waitcnt lgkmcnt(0)                                       // 00000000A318: BF8CC07F
	global_load_dword v1, v18, s[6:7]                          // 00000000A31C: DC508000 01060012
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[18:19]                 // 00000000A324: D2080002 04490006
	v_mad_u64_u32 v[20:21], s[2:3], v0, 60, v[2:3]             // 00000000A32C: D1E80214 04097900
	global_load_dwordx4 v[14:17], v[20:21], off offset:304     // 00000000A334: DC5C8130 0E7F0014
	global_load_dwordx4 v[10:13], v[20:21], off offset:288     // 00000000A33C: DC5C8120 0A7F0014
	global_load_dword v19, v18, s[0:1]                         // 00000000A344: DC508000 13000012
	global_load_dwordx4 v[6:9], v[20:21], off offset:272       // 00000000A34C: DC5C8110 067F0014
	global_load_dwordx4 v[2:5], v[20:21], off offset:256       // 00000000A354: DC5C8100 027F0014
	v_lshlrev_b32_e32 v0, 6, v0                                // 00000000A35C: 24000086
	s_waitcnt vmcnt(0)                                         // 00000000A360: BF8C0F70
	v_mfma_f32_16x16x1_4b_f32 v[2:17], v1, v19, v[2:17]        // 00000000A364: D3C10002 040A2701
	s_nop 9                                                    // 00000000A36C: BF800009
	global_store_dwordx4 v0, v[10:13], s[4:5] offset:32        // 00000000A370: DC7C8020 00040A00
	global_store_dwordx4 v0, v[14:17], s[4:5] offset:48        // 00000000A378: DC7C8030 00040E00
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 00000000A380: DC7C8000 00040200
	global_store_dwordx4 v0, v[6:9], s[4:5] offset:16          // 00000000A388: DC7C8010 00040600
	s_endpgm                                                   // 00000000A390: BF810000
	s_nop 0                                                    // 00000000A394: BF800000
	s_nop 0                                                    // 00000000A398: BF800000
	s_nop 0                                                    // 00000000A39C: BF800000
	s_nop 0                                                    // 00000000A3A0: BF800000
	s_nop 0                                                    // 00000000A3A4: BF800000
	s_nop 0                                                    // 00000000A3A8: BF800000
	s_nop 0                                                    // 00000000A3AC: BF800000
	s_nop 0                                                    // 00000000A3B0: BF800000
	s_nop 0                                                    // 00000000A3B4: BF800000
	s_nop 0                                                    // 00000000A3B8: BF800000
	s_nop 0                                                    // 00000000A3BC: BF800000
	s_nop 0                                                    // 00000000A3C0: BF800000
	s_nop 0                                                    // 00000000A3C4: BF800000
	s_nop 0                                                    // 00000000A3C8: BF800000
	s_nop 0                                                    // 00000000A3CC: BF800000
	s_nop 0                                                    // 00000000A3D0: BF800000
	s_nop 0                                                    // 00000000A3D4: BF800000
	s_nop 0                                                    // 00000000A3D8: BF800000
	s_nop 0                                                    // 00000000A3DC: BF800000
	s_nop 0                                                    // 00000000A3E0: BF800000
	s_nop 0                                                    // 00000000A3E4: BF800000
	s_nop 0                                                    // 00000000A3E8: BF800000
	s_nop 0                                                    // 00000000A3EC: BF800000
	s_nop 0                                                    // 00000000A3F0: BF800000
	s_nop 0                                                    // 00000000A3F4: BF800000
	s_nop 0                                                    // 00000000A3F8: BF800000
	s_nop 0                                                    // 00000000A3FC: BF800000

000000000000a400 <mfma_f32_4x4x1_16b_f32>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000A400: C00A0100 00000000
	v_lshlrev_b32_e32 v6, 2, v0                                // 00000000A408: 240C0082
	s_load_dwordx2 s[0:1], s[0:1], 0x10                        // 00000000A40C: C0060000 00000010
	v_mov_b32_e32 v7, 0                                        // 00000000A414: 7E0E0280
	s_waitcnt lgkmcnt(0)                                       // 00000000A418: BF8CC07F
	global_load_dword v1, v6, s[6:7]                           // 00000000A41C: DC508000 01060006
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[6:7]                   // 00000000A424: D2080002 04190006
	v_mad_u64_u32 v[8:9], s[2:3], v0, 12, v[2:3]               // 00000000A42C: D1E80208 04091900
	global_load_dword v7, v6, s[0:1]                           // 00000000A434: DC508000 07000006
	global_load_dwordx4 v[2:5], v[8:9], off offset:256         // 00000000A43C: DC5C8100 027F0008
	v_lshlrev_b32_e32 v0, 4, v0                                // 00000000A444: 24000084
	s_waitcnt vmcnt(0)                                         // 00000000A448: BF8C0F70
	v_mfma_f32_4x4x1_16b_f32 v[2:5], v1, v7, v[2:5]            // 00000000A44C: D3C20002 040A0F01
	s_nop 3                                                    // 00000000A454: BF800003
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 00000000A458: DC7C8000 00040200
	s_endpgm                                                   // 00000000A460: BF810000
	s_nop 0                                                    // 00000000A464: BF800000
	s_nop 0                                                    // 00000000A468: BF800000
	s_nop 0                                                    // 00000000A46C: BF800000
	s_nop 0                                                    // 00000000A470: BF800000
	s_nop 0                                                    // 00000000A474: BF800000
	s_nop 0                                                    // 00000000A478: BF800000
	s_nop 0                                                    // 00000000A47C: BF800000
	s_nop 0                                                    // 00000000A480: BF800000
	s_nop 0                                                    // 00000000A484: BF800000
	s_nop 0                                                    // 00000000A488: BF800000
	s_nop 0                                                    // 00000000A48C: BF800000
	s_nop 0                                                    // 00000000A490: BF800000
	s_nop 0                                                    // 00000000A494: BF800000
	s_nop 0                                                    // 00000000A498: BF800000
	s_nop 0                                                    // 00000000A49C: BF800000
	s_nop 0                                                    // 00000000A4A0: BF800000
	s_nop 0                                                    // 00000000A4A4: BF800000
	s_nop 0                                                    // 00000000A4A8: BF800000
	s_nop 0                                                    // 00000000A4AC: BF800000
	s_nop 0                                                    // 00000000A4B0: BF800000
	s_nop 0                                                    // 00000000A4B4: BF800000
	s_nop 0                                                    // 00000000A4B8: BF800000
	s_nop 0                                                    // 00000000A4BC: BF800000
	s_nop 0                                                    // 00000000A4C0: BF800000
	s_nop 0                                                    // 00000000A4C4: BF800000
	s_nop 0                                                    // 00000000A4C8: BF800000
	s_nop 0                                                    // 00000000A4CC: BF800000
	s_nop 0                                                    // 00000000A4D0: BF800000
	s_nop 0                                                    // 00000000A4D4: BF800000
	s_nop 0                                                    // 00000000A4D8: BF800000
	s_nop 0                                                    // 00000000A4DC: BF800000
	s_nop 0                                                    // 00000000A4E0: BF800000
	s_nop 0                                                    // 00000000A4E4: BF800000
	s_nop 0                                                    // 00000000A4E8: BF800000
	s_nop 0                                                    // 00000000A4EC: BF800000
	s_nop 0                                                    // 00000000A4F0: BF800000
	s_nop 0                                                    // 00000000A4F4: BF800000
	s_nop 0                                                    // 00000000A4F8: BF800000
	s_nop 0                                                    // 00000000A4FC: BF800000

000000000000a500 <mfma_f32_32x32x2_f32>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000A500: C00A0100 00000000
	v_lshlrev_b32_e32 v18, 2, v0                               // 00000000A508: 24240082
	v_mov_b32_e32 v19, 0                                       // 00000000A50C: 7E260280
	s_load_dwordx2 s[0:1], s[0:1], 0x10                        // 00000000A510: C0060000 00000010
	s_waitcnt lgkmcnt(0)                                       // 00000000A518: BF8CC07F
	global_load_dword v1, v18, s[6:7]                          // 00000000A51C: DC508000 01060012
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[18:19]                 // 00000000A524: D2080002 04490006
	v_mad_u64_u32 v[20:21], s[2:3], v0, 60, v[2:3]             // 00000000A52C: D1E80214 04097900
	global_load_dwordx4 v[14:17], v[20:21], off offset:304     // 00000000A534: DC5C8130 0E7F0014
	global_load_dwordx4 v[10:13], v[20:21], off offset:288     // 00000000A53C: DC5C8120 0A7F0014
	global_load_dword v19, v18, s[0:1]                         // 00000000A544: DC508000 13000012
	global_load_dwordx4 v[6:9], v[20:21], off offset:272       // 00000000A54C: DC5C8110 067F0014
	global_load_dwordx4 v[2:5], v[20:21], off offset:256       // 00000000A554: DC5C8100 027F0014
	v_lshlrev_b32_e32 v0, 6, v0                                // 00000000A55C: 24000086
	s_waitcnt vmcnt(0)                                         // 00000000A560: BF8C0F70
	v_mfma_f32_32x32x2_f32 v[2:17], v1, v19, v[2:17]           // 00000000A564: D3C40002 040A2701
	s_nop 15                                                   // 00000000A56C: BF80000F
	s_nop 1                                                    // 00000000A570: BF800001
	global_store_dwordx4 v0, v[10:13], s[4:5] offset:32        // 00000000A574: DC7C8020 00040A00
	global_store_dwordx4 v0, v[14:17], s[4:5] offset:48        // 00000000A57C: DC7C8030 00040E00
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 00000000A584: DC7C8000 00040200
	global_store_dwordx4 v0, v[6:9], s[4:5] offset:16          // 00000000A58C: DC7C8010 00040600
	s_endpgm                                                   // 00000000A594: BF810000
	s_nop 0                                                    // 00000000A598: BF800000
	s_nop 0                                                    // 00000000A59C: BF800000
	s_nop 0                                                    // 00000000A5A0: BF800000
	s_nop 0                                                    // 00000000A5A4: BF800000
	s_nop 0                                                    // 00000000A5A8: BF800000
	s_nop 0                                                    // 00000000A5AC: BF800000
	s_nop 0                                                    // 00000000A5B0: BF800000
	s_nop 0                                                    // 00000000A5B4: BF800000
	s_nop 0                                                    // 00000000A5B8: BF800000
	s_nop 0                                                    // 00000000A5BC: BF800000
	s_nop 0                                                    // 00000000A5C0: BF800000
	s_nop 0                                                    // 00000000A5C4: BF800000
	s_nop 0                                                    // 00000000A5C8: BF800000
	s_nop 0                                                    // 00000000A5CC: BF800000
	s_nop 0                                                    // 00000000A5D0: BF800000
	s_nop 0                                                    // 00000000A5D4: BF800000
	s_nop 0                                                    // 00000000A5D8: BF800000
	s_nop 0                                                    // 00000000A5DC: BF800000
	s_nop 0                                                    // 00000000A5E0: BF800000
	s_nop 0                                                    // 00000000A5E4: BF800000
	s_nop 0                                                    // 00000000A5E8: BF800000
	s_nop 0                                                    // 00000000A5EC: BF800000
	s_nop 0                                                    // 00000000A5F0: BF800000
	s_nop 0                                                    // 00000000A5F4: BF800000
	s_nop 0                                                    // 00000000A5F8: BF800000
	s_nop 0                                                    // 00000000A5FC: BF800000

000000000000a600 <mfma_f32_16x16x4_f32>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000A600: C00A0100 00000000
	v_lshlrev_b32_e32 v6, 2, v0                                // 00000000A608: 240C0082
	s_load_dwordx2 s[0:1], s[0:1], 0x10                        // 00000000A60C: C0060000 00000010
	v_mov_b32_e32 v7, 0                                        // 00000000A614: 7E0E0280
	s_waitcnt lgkmcnt(0)                                       // 00000000A618: BF8CC07F
	global_load_dword v1, v6, s[6:7]                           // 00000000A61C: DC508000 01060006
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[6:7]                   // 00000000A624: D2080002 04190006
	v_mad_u64_u32 v[8:9], s[2:3], v0, 12, v[2:3]               // 00000000A62C: D1E80208 04091900
	global_load_dword v7, v6, s[0:1]                           // 00000000A634: DC508000 07000006
	global_load_dwordx4 v[2:5], v[8:9], off offset:256         // 00000000A63C: DC5C8100 027F0008
	v_lshlrev_b32_e32 v0, 4, v0                                // 00000000A644: 24000084
	s_waitcnt vmcnt(0)                                         // 00000000A648: BF8C0F70
	v_mfma_f32_16x16x4_f32 v[2:5], v1, v7, v[2:5]              // 00000000A64C: D3C50002 040A0F01
	s_nop 9                                                    // 00000000A654: BF800009
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 00000000A658: DC7C8000 00040200
	s_endpgm                                                   // 00000000A660: BF810000
	s_nop 0                                                    // 00000000A664: BF800000
	s_nop 0                                                    // 00000000A668: BF800000
	s_nop 0                                                    // 00000000A66C: BF800000
	s_nop 0                                                    // 00000000A670: BF800000
	s_nop 0                                                    // 00000000A674: BF800000
	s_nop 0                                                    // 00000000A678: BF800000
	s_nop 0                                                    // 00000000A67C: BF800000
	s_nop 0                                                    // 00000000A680: BF800000
	s_nop 0                                                    // 00000000A684: BF800000
	s_nop 0                                                    // 00000000A688: BF800000
	s_nop 0                                                    // 00000000A68C: BF800000
	s_nop 0                                                    // 00000000A690: BF800000
	s_nop 0                                                    // 00000000A694: BF800000
	s_nop 0                                                    // 00000000A698: BF800000
	s_nop 0                                                    // 00000000A69C: BF800000
	s_nop 0                                                    // 00000000A6A0: BF800000
	s_nop 0                                                    // 00000000A6A4: BF800000
	s_nop 0                                                    // 00000000A6A8: BF800000
	s_nop 0                                                    // 00000000A6AC: BF800000
	s_nop 0                                                    // 00000000A6B0: BF800000
	s_nop 0                                                    // 00000000A6B4: BF800000
	s_nop 0                                                    // 00000000A6B8: BF800000
	s_nop 0                                                    // 00000000A6BC: BF800000
	s_nop 0                                                    // 00000000A6C0: BF800000
	s_nop 0                                                    // 00000000A6C4: BF800000
	s_nop 0                                                    // 00000000A6C8: BF800000
	s_nop 0                                                    // 00000000A6CC: BF800000
	s_nop 0                                                    // 00000000A6D0: BF800000
	s_nop 0                                                    // 00000000A6D4: BF800000
	s_nop 0                                                    // 00000000A6D8: BF800000
	s_nop 0                                                    // 00000000A6DC: BF800000
	s_nop 0                                                    // 00000000A6E0: BF800000
	s_nop 0                                                    // 00000000A6E4: BF800000
	s_nop 0                                                    // 00000000A6E8: BF800000
	s_nop 0                                                    // 00000000A6EC: BF800000
	s_nop 0                                                    // 00000000A6F0: BF800000
	s_nop 0                                                    // 00000000A6F4: BF800000
	s_nop 0                                                    // 00000000A6F8: BF800000
	s_nop 0                                                    // 00000000A6FC: BF800000

000000000000a700 <mfma_f32_32x32x4_2b_f16>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000A700: C00A0100 00000000
	v_lshlrev_b32_e32 v34, 3, v0                               // 00000000A708: 24440083
	v_mov_b32_e32 v35, 0                                       // 00000000A70C: 7E460280
	s_movk_i32 s2, 0x78                                        // 00000000A710: B0020078
	s_load_dwordx2 s[0:1], s[0:1], 0x10                        // 00000000A714: C0060000 00000010
	s_waitcnt lgkmcnt(0)                                       // 00000000A71C: BF8CC07F
	global_load_dwordx2 v[36:37], v34, s[6:7]                  // 00000000A720: DC548000 24060022
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[34:35]                 // 00000000A728: D2080002 04890006
	v_mad_u64_u32 v[38:39], s[2:3], v0, s2, v[2:3]             // 00000000A730: D1E80226 04080500
	global_load_dwordx4 v[30:33], v[38:39], off offset:624     // 00000000A738: DC5C8270 1E7F0026
	global_load_dwordx4 v[26:29], v[38:39], off offset:608     // 00000000A740: DC5C8260 1A7F0026
	global_load_dwordx4 v[22:25], v[38:39], off offset:592     // 00000000A748: DC5C8250 167F0026
	global_load_dwordx4 v[18:21], v[38:39], off offset:576     // 00000000A750: DC5C8240 127F0026
	global_load_dwordx4 v[14:17], v[38:39], off offset:560     // 00000000A758: DC5C8230 0E7F0026
	global_load_dwordx4 v[10:13], v[38:39], off offset:544     // 00000000A760: DC5C8220 0A7F0026
	global_load_dwordx2 v[40:41], v34, s[0:1]                  // 00000000A768: DC548000 28000022
	global_load_dwordx4 v[6:9], v[38:39], off offset:528       // 00000000A770: DC5C8210 067F0026
	global_load_dwordx4 v[2:5], v[38:39], off offset:512       // 00000000A778: DC5C8200 027F0026
	v_lshlrev_b32_e32 v0, 7, v0                                // 00000000A780: 24000087
	s_waitcnt vmcnt(0)                                         // 00000000A784: BF8C0F70
	v_mfma_f32_32x32x4_2b_f16 v[2:33], v[36:37], v[40:41], v[2:33]// 00000000A788: D3C80002 040A5124
	s_nop 15                                                   // 00000000A790: BF80000F
	s_nop 3                                                    // 00000000A794: BF800003
	global_store_dwordx4 v0, v[26:29], s[4:5] offset:96        // 00000000A798: DC7C8060 00041A00
	global_store_dwordx4 v0, v[30:33], s[4:5] offset:112       // 00000000A7A0: DC7C8070 00041E00
	global_store_dwordx4 v0, v[18:21], s[4:5] offset:64        // 00000000A7A8: DC7C8040 00041200
	global_store_dwordx4 v0, v[22:25], s[4:5] offset:80        // 00000000A7B0: DC7C8050 00041600
	global_store_dwordx4 v0, v[10:13], s[4:5] offset:32        // 00000000A7B8: DC7C8020 00040A00
	global_store_dwordx4 v0, v[14:17], s[4:5] offset:48        // 00000000A7C0: DC7C8030 00040E00
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 00000000A7C8: DC7C8000 00040200
	global_store_dwordx4 v0, v[6:9], s[4:5] offset:16          // 00000000A7D0: DC7C8010 00040600
	s_endpgm                                                   // 00000000A7D8: BF810000
	s_nop 0                                                    // 00000000A7DC: BF800000
	s_nop 0                                                    // 00000000A7E0: BF800000
	s_nop 0                                                    // 00000000A7E4: BF800000
	s_nop 0                                                    // 00000000A7E8: BF800000
	s_nop 0                                                    // 00000000A7EC: BF800000
	s_nop 0                                                    // 00000000A7F0: BF800000
	s_nop 0                                                    // 00000000A7F4: BF800000
	s_nop 0                                                    // 00000000A7F8: BF800000
	s_nop 0                                                    // 00000000A7FC: BF800000

000000000000a800 <mfma_f32_16x16x4_4b_f16>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000A800: C00A0100 00000000
	v_lshlrev_b32_e32 v18, 3, v0                               // 00000000A808: 24240083
	v_mov_b32_e32 v19, 0                                       // 00000000A80C: 7E260280
	s_load_dwordx2 s[0:1], s[0:1], 0x10                        // 00000000A810: C0060000 00000010
	s_waitcnt lgkmcnt(0)                                       // 00000000A818: BF8CC07F
	global_load_dwordx2 v[20:21], v18, s[6:7]                  // 00000000A81C: DC548000 14060012
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[18:19]                 // 00000000A824: D2080002 04490006
	v_mad_u64_u32 v[22:23], s[2:3], v0, 56, v[2:3]             // 00000000A82C: D1E80216 04097100
	global_load_dwordx4 v[14:17], v[22:23], off offset:560     // 00000000A834: DC5C8230 0E7F0016
	global_load_dwordx4 v[10:13], v[22:23], off offset:544     // 00000000A83C: DC5C8220 0A7F0016
	global_load_dwordx2 v[24:25], v18, s[0:1]                  // 00000000A844: DC548000 18000012
	global_load_dwordx4 v[6:9], v[22:23], off offset:528       // 00000000A84C: DC5C8210 067F0016
	global_load_dwordx4 v[2:5], v[22:23], off offset:512       // 00000000A854: DC5C8200 027F0016
	v_lshlrev_b32_e32 v0, 6, v0                                // 00000000A85C: 24000086
	s_waitcnt vmcnt(0)                                         // 00000000A860: BF8C0F70
	v_mfma_f32_16x16x4_4b_f16 v[2:17], v[20:21], v[24:25], v[2:17]// 00000000A864: D3C90002 040A3114
	s_nop 11                                                   // 00000000A86C: BF80000B
	global_store_dwordx4 v0, v[10:13], s[4:5] offset:32        // 00000000A870: DC7C8020 00040A00
	global_store_dwordx4 v0, v[14:17], s[4:5] offset:48        // 00000000A878: DC7C8030 00040E00
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 00000000A880: DC7C8000 00040200
	global_store_dwordx4 v0, v[6:9], s[4:5] offset:16          // 00000000A888: DC7C8010 00040600
	s_endpgm                                                   // 00000000A890: BF810000
	s_nop 0                                                    // 00000000A894: BF800000
	s_nop 0                                                    // 00000000A898: BF800000
	s_nop 0                                                    // 00000000A89C: BF800000
	s_nop 0                                                    // 00000000A8A0: BF800000
	s_nop 0                                                    // 00000000A8A4: BF800000
	s_nop 0                                                    // 00000000A8A8: BF800000
	s_nop 0                                                    // 00000000A8AC: BF800000
	s_nop 0                                                    // 00000000A8B0: BF800000
	s_nop 0                                                    // 00000000A8B4: BF800000
	s_nop 0                                                    // 00000000A8B8: BF800000
	s_nop 0                                                    // 00000000A8BC: BF800000
	s_nop 0                                                    // 00000000A8C0: BF800000
	s_nop 0                                                    // 00000000A8C4: BF800000
	s_nop 0                                                    // 00000000A8C8: BF800000
	s_nop 0                                                    // 00000000A8CC: BF800000
	s_nop 0                                                    // 00000000A8D0: BF800000
	s_nop 0                                                    // 00000000A8D4: BF800000
	s_nop 0                                                    // 00000000A8D8: BF800000
	s_nop 0                                                    // 00000000A8DC: BF800000
	s_nop 0                                                    // 00000000A8E0: BF800000
	s_nop 0                                                    // 00000000A8E4: BF800000
	s_nop 0                                                    // 00000000A8E8: BF800000
	s_nop 0                                                    // 00000000A8EC: BF800000
	s_nop 0                                                    // 00000000A8F0: BF800000
	s_nop 0                                                    // 00000000A8F4: BF800000
	s_nop 0                                                    // 00000000A8F8: BF800000
	s_nop 0                                                    // 00000000A8FC: BF800000

000000000000a900 <mfma_f32_4x4x4_16b_f16>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000A900: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000A908: C0060080 00000010
	v_lshlrev_b32_e32 v6, 3, v0                                // 00000000A910: 240C0083
	v_mov_b32_e32 v7, 0                                        // 00000000A914: 7E0E0280
	v_lshlrev_b32_e32 v0, 4, v0                                // 00000000A918: 24000084
	s_waitcnt lgkmcnt(0)                                       // 00000000A91C: BF8CC07F
	global_load_dwordx2 v[8:9], v6, s[6:7]                     // 00000000A920: DC548000 08060006
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[6:7]                   // 00000000A928: D2080002 04190006
	v_lshl_add_u64 v[10:11], v[2:3], 0, v[6:7]                 // 00000000A930: D208000A 04190102
	global_load_dwordx4 v[2:5], v[10:11], off offset:512       // 00000000A938: DC5C8200 027F000A
	global_load_dwordx2 v[12:13], v6, s[2:3]                   // 00000000A940: DC548000 0C020006
	s_waitcnt vmcnt(0)                                         // 00000000A948: BF8C0F70
	v_mfma_f32_4x4x4_16b_f16 v[2:5], v[8:9], v[12:13], v[2:5]  // 00000000A94C: D3CA0002 040A1908
	s_nop 4                                                    // 00000000A954: BF800004
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 00000000A958: DC7C8000 00040200
	s_endpgm                                                   // 00000000A960: BF810000
	s_nop 0                                                    // 00000000A964: BF800000
	s_nop 0                                                    // 00000000A968: BF800000
	s_nop 0                                                    // 00000000A96C: BF800000
	s_nop 0                                                    // 00000000A970: BF800000
	s_nop 0                                                    // 00000000A974: BF800000
	s_nop 0                                                    // 00000000A978: BF800000
	s_nop 0                                                    // 00000000A97C: BF800000
	s_nop 0                                                    // 00000000A980: BF800000
	s_nop 0                                                    // 00000000A984: BF800000
	s_nop 0                                                    // 00000000A988: BF800000
	s_nop 0                                                    // 00000000A98C: BF800000
	s_nop 0                                                    // 00000000A990: BF800000
	s_nop 0                                                    // 00000000A994: BF800000
	s_nop 0                                                    // 00000000A998: BF800000
	s_nop 0                                                    // 00000000A99C: BF800000
	s_nop 0                                                    // 00000000A9A0: BF800000
	s_nop 0                                                    // 00000000A9A4: BF800000
	s_nop 0                                                    // 00000000A9A8: BF800000
	s_nop 0                                                    // 00000000A9AC: BF800000
	s_nop 0                                                    // 00000000A9B0: BF800000
	s_nop 0                                                    // 00000000A9B4: BF800000
	s_nop 0                                                    // 00000000A9B8: BF800000
	s_nop 0                                                    // 00000000A9BC: BF800000
	s_nop 0                                                    // 00000000A9C0: BF800000
	s_nop 0                                                    // 00000000A9C4: BF800000
	s_nop 0                                                    // 00000000A9C8: BF800000
	s_nop 0                                                    // 00000000A9CC: BF800000
	s_nop 0                                                    // 00000000A9D0: BF800000
	s_nop 0                                                    // 00000000A9D4: BF800000
	s_nop 0                                                    // 00000000A9D8: BF800000
	s_nop 0                                                    // 00000000A9DC: BF800000
	s_nop 0                                                    // 00000000A9E0: BF800000
	s_nop 0                                                    // 00000000A9E4: BF800000
	s_nop 0                                                    // 00000000A9E8: BF800000
	s_nop 0                                                    // 00000000A9EC: BF800000
	s_nop 0                                                    // 00000000A9F0: BF800000
	s_nop 0                                                    // 00000000A9F4: BF800000
	s_nop 0                                                    // 00000000A9F8: BF800000
	s_nop 0                                                    // 00000000A9FC: BF800000

000000000000aa00 <mfma_f32_32x32x8_f16>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000AA00: C00A0100 00000000
	v_lshlrev_b32_e32 v18, 3, v0                               // 00000000AA08: 24240083
	v_mov_b32_e32 v19, 0                                       // 00000000AA0C: 7E260280
	s_load_dwordx2 s[0:1], s[0:1], 0x10                        // 00000000AA10: C0060000 00000010
	s_waitcnt lgkmcnt(0)                                       // 00000000AA18: BF8CC07F
	global_load_dwordx2 v[20:21], v18, s[6:7]                  // 00000000AA1C: DC548000 14060012
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[18:19]                 // 00000000AA24: D2080002 04490006
	v_mad_u64_u32 v[22:23], s[2:3], v0, 56, v[2:3]             // 00000000AA2C: D1E80216 04097100
	global_load_dwordx4 v[14:17], v[22:23], off offset:560     // 00000000AA34: DC5C8230 0E7F0016
	global_load_dwordx4 v[10:13], v[22:23], off offset:544     // 00000000AA3C: DC5C8220 0A7F0016
	global_load_dwordx2 v[24:25], v18, s[0:1]                  // 00000000AA44: DC548000 18000012
	global_load_dwordx4 v[6:9], v[22:23], off offset:528       // 00000000AA4C: DC5C8210 067F0016
	global_load_dwordx4 v[2:5], v[22:23], off offset:512       // 00000000AA54: DC5C8200 027F0016
	v_lshlrev_b32_e32 v0, 6, v0                                // 00000000AA5C: 24000086
	s_waitcnt vmcnt(0)                                         // 00000000AA60: BF8C0F70
	v_mfma_f32_32x32x8_f16 v[2:17], v[20:21], v[24:25], v[2:17]// 00000000AA64: D3CC0002 040A3114
	s_nop 11                                                   // 00000000AA6C: BF80000B
	global_store_dwordx4 v0, v[10:13], s[4:5] offset:32        // 00000000AA70: DC7C8020 00040A00
	global_store_dwordx4 v0, v[14:17], s[4:5] offset:48        // 00000000AA78: DC7C8030 00040E00
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 00000000AA80: DC7C8000 00040200
	global_store_dwordx4 v0, v[6:9], s[4:5] offset:16          // 00000000AA88: DC7C8010 00040600
	s_endpgm                                                   // 00000000AA90: BF810000
	s_nop 0                                                    // 00000000AA94: BF800000
	s_nop 0                                                    // 00000000AA98: BF800000
	s_nop 0                                                    // 00000000AA9C: BF800000
	s_nop 0                                                    // 00000000AAA0: BF800000
	s_nop 0                                                    // 00000000AAA4: BF800000
	s_nop 0                                                    // 00000000AAA8: BF800000
	s_nop 0                                                    // 00000000AAAC: BF800000
	s_nop 0                                                    // 00000000AAB0: BF800000
	s_nop 0                                                    // 00000000AAB4: BF800000
	s_nop 0                                                    // 00000000AAB8: BF800000
	s_nop 0                                                    // 00000000AABC: BF800000
	s_nop 0                                                    // 00000000AAC0: BF800000
	s_nop 0                                                    // 00000000AAC4: BF800000
	s_nop 0                                                    // 00000000AAC8: BF800000
	s_nop 0                                                    // 00000000AACC: BF800000
	s_nop 0                                                    // 00000000AAD0: BF800000
	s_nop 0                                                    // 00000000AAD4: BF800000
	s_nop 0                                                    // 00000000AAD8: BF800000
	s_nop 0                                                    // 00000000AADC: BF800000
	s_nop 0                                                    // 00000000AAE0: BF800000
	s_nop 0                                                    // 00000000AAE4: BF800000
	s_nop 0                                                    // 00000000AAE8: BF800000
	s_nop 0                                                    // 00000000AAEC: BF800000
	s_nop 0                                                    // 00000000AAF0: BF800000
	s_nop 0                                                    // 00000000AAF4: BF800000
	s_nop 0                                                    // 00000000AAF8: BF800000
	s_nop 0                                                    // 00000000AAFC: BF800000

000000000000ab00 <mfma_f32_16x16x16_f16>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000AB00: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000AB08: C0060080 00000010
	v_lshlrev_b32_e32 v6, 3, v0                                // 00000000AB10: 240C0083
	v_mov_b32_e32 v7, 0                                        // 00000000AB14: 7E0E0280
	v_lshlrev_b32_e32 v0, 4, v0                                // 00000000AB18: 24000084
	s_waitcnt lgkmcnt(0)                                       // 00000000AB1C: BF8CC07F
	global_load_dwordx2 v[8:9], v6, s[6:7]                     // 00000000AB20: DC548000 08060006
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[6:7]                   // 00000000AB28: D2080002 04190006
	v_lshl_add_u64 v[10:11], v[2:3], 0, v[6:7]                 // 00000000AB30: D208000A 04190102
	global_load_dwordx4 v[2:5], v[10:11], off offset:512       // 00000000AB38: DC5C8200 027F000A
	global_load_dwordx2 v[12:13], v6, s[2:3]                   // 00000000AB40: DC548000 0C020006
	s_waitcnt vmcnt(0)                                         // 00000000AB48: BF8C0F70
	v_mfma_f32_16x16x16_f16 v[2:5], v[8:9], v[12:13], v[2:5]   // 00000000AB4C: D3CD0002 040A1908
	s_nop 7                                                    // 00000000AB54: BF800007
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 00000000AB58: DC7C8000 00040200
	s_endpgm                                                   // 00000000AB60: BF810000
	s_nop 0                                                    // 00000000AB64: BF800000
	s_nop 0                                                    // 00000000AB68: BF800000
	s_nop 0                                                    // 00000000AB6C: BF800000
	s_nop 0                                                    // 00000000AB70: BF800000
	s_nop 0                                                    // 00000000AB74: BF800000
	s_nop 0                                                    // 00000000AB78: BF800000
	s_nop 0                                                    // 00000000AB7C: BF800000
	s_nop 0                                                    // 00000000AB80: BF800000
	s_nop 0                                                    // 00000000AB84: BF800000
	s_nop 0                                                    // 00000000AB88: BF800000
	s_nop 0                                                    // 00000000AB8C: BF800000
	s_nop 0                                                    // 00000000AB90: BF800000
	s_nop 0                                                    // 00000000AB94: BF800000
	s_nop 0                                                    // 00000000AB98: BF800000
	s_nop 0                                                    // 00000000AB9C: BF800000
	s_nop 0                                                    // 00000000ABA0: BF800000
	s_nop 0                                                    // 00000000ABA4: BF800000
	s_nop 0                                                    // 00000000ABA8: BF800000
	s_nop 0                                                    // 00000000ABAC: BF800000
	s_nop 0                                                    // 00000000ABB0: BF800000
	s_nop 0                                                    // 00000000ABB4: BF800000
	s_nop 0                                                    // 00000000ABB8: BF800000
	s_nop 0                                                    // 00000000ABBC: BF800000
	s_nop 0                                                    // 00000000ABC0: BF800000
	s_nop 0                                                    // 00000000ABC4: BF800000
	s_nop 0                                                    // 00000000ABC8: BF800000
	s_nop 0                                                    // 00000000ABCC: BF800000
	s_nop 0                                                    // 00000000ABD0: BF800000
	s_nop 0                                                    // 00000000ABD4: BF800000
	s_nop 0                                                    // 00000000ABD8: BF800000
	s_nop 0                                                    // 00000000ABDC: BF800000
	s_nop 0                                                    // 00000000ABE0: BF800000
	s_nop 0                                                    // 00000000ABE4: BF800000
	s_nop 0                                                    // 00000000ABE8: BF800000
	s_nop 0                                                    // 00000000ABEC: BF800000
	s_nop 0                                                    // 00000000ABF0: BF800000
	s_nop 0                                                    // 00000000ABF4: BF800000
	s_nop 0                                                    // 00000000ABF8: BF800000
	s_nop 0                                                    // 00000000ABFC: BF800000

000000000000ac00 <mfma_f32_32x32x8_bf16>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000AC00: C00A0100 00000000
	v_lshlrev_b32_e32 v18, 3, v0                               // 00000000AC08: 24240083
	v_mov_b32_e32 v19, 0                                       // 00000000AC0C: 7E260280
	s_load_dwordx2 s[0:1], s[0:1], 0x10                        // 00000000AC10: C0060000 00000010
	s_waitcnt lgkmcnt(0)                                       // 00000000AC18: BF8CC07F
	global_load_dwordx2 v[20:21], v18, s[6:7]                  // 00000000AC1C: DC548000 14060012
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[18:19]                 // 00000000AC24: D2080002 04490006
	v_mad_u64_u32 v[22:23], s[2:3], v0, 56, v[2:3]             // 00000000AC2C: D1E80216 04097100
	global_load_dwordx4 v[14:17], v[22:23], off offset:560     // 00000000AC34: DC5C8230 0E7F0016
	global_load_dwordx4 v[10:13], v[22:23], off offset:544     // 00000000AC3C: DC5C8220 0A7F0016
	global_load_dwordx2 v[24:25], v18, s[0:1]                  // 00000000AC44: DC548000 18000012
	global_load_dwordx4 v[6:9], v[22:23], off offset:528       // 00000000AC4C: DC5C8210 067F0016
	global_load_dwordx4 v[2:5], v[22:23], off offset:512       // 00000000AC54: DC5C8200 027F0016
	v_lshlrev_b32_e32 v0, 6, v0                                // 00000000AC5C: 24000086
	s_waitcnt vmcnt(0)                                         // 00000000AC60: BF8C0F70
	v_mfma_f32_32x32x8_bf16 v[2:17], v[20:21], v[24:25], v[2:17]// 00000000AC64: D3E00002 040A3114
	s_nop 11                                                   // 00000000AC6C: BF80000B
	global_store_dwordx4 v0, v[10:13], s[4:5] offset:32        // 00000000AC70: DC7C8020 00040A00
	global_store_dwordx4 v0, v[14:17], s[4:5] offset:48        // 00000000AC78: DC7C8030 00040E00
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 00000000AC80: DC7C8000 00040200
	global_store_dwordx4 v0, v[6:9], s[4:5] offset:16          // 00000000AC88: DC7C8010 00040600
	s_endpgm                                                   // 00000000AC90: BF810000
	s_nop 0                                                    // 00000000AC94: BF800000
	s_nop 0                                                    // 00000000AC98: BF800000
	s_nop 0                                                    // 00000000AC9C: BF800000
	s_nop 0                                                    // 00000000ACA0: BF800000
	s_nop 0                                                    // 00000000ACA4: BF800000
	s_nop 0                                                    // 00000000ACA8: BF800000
	s_nop 0                                                    // 00000000ACAC: BF800000
	s_nop 0                                                    // 00000000ACB0: BF800000
	s_nop 0                                                    // 00000000ACB4: BF800000
	s_nop 0                                                    // 00000000ACB8: BF800000
	s_nop 0                                                    // 00000000ACBC: BF800000
	s_nop 0                                                    // 00000000ACC0: BF800000
	s_nop 0                                                    // 00000000ACC4: BF800000
	s_nop 0                                                    // 00000000ACC8: BF800000
	s_nop 0                                                    // 00000000ACCC: BF800000
	s_nop 0                                                    // 00000000ACD0: BF800000
	s_nop 0                                                    // 00000000ACD4: BF800000
	s_nop 0                                                    // 00000000ACD8: BF800000
	s_nop 0                                                    // 00000000ACDC: BF800000
	s_nop 0                                                    // 00000000ACE0: BF800000
	s_nop 0                                                    // 00000000ACE4: BF800000
	s_nop 0                                                    // 00000000ACE8: BF800000
	s_nop 0                                                    // 00000000ACEC: BF800000
	s_nop 0                                                    // 00000000ACF0: BF800000
	s_nop 0                                                    // 00000000ACF4: BF800000
	s_nop 0                                                    // 00000000ACF8: BF800000
	s_nop 0                                                    // 00000000ACFC: BF800000

000000000000ad00 <mfma_f32_16x16x16_bf16>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000AD00: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000AD08: C0060080 00000010
	v_lshlrev_b32_e32 v6, 3, v0                                // 00000000AD10: 240C0083
	v_mov_b32_e32 v7, 0                                        // 00000000AD14: 7E0E0280
	v_lshlrev_b32_e32 v0, 4, v0                                // 00000000AD18: 24000084
	s_waitcnt lgkmcnt(0)                                       // 00000000AD1C: BF8CC07F
	global_load_dwordx2 v[8:9], v6, s[6:7]                     // 00000000AD20: DC548000 08060006
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[6:7]                   // 00000000AD28: D2080002 04190006
	v_lshl_add_u64 v[10:11], v[2:3], 0, v[6:7]                 // 00000000AD30: D208000A 04190102
	global_load_dwordx4 v[2:5], v[10:11], off offset:512       // 00000000AD38: DC5C8200 027F000A
	global_load_dwordx2 v[12:13], v6, s[2:3]                   // 00000000AD40: DC548000 0C020006
	s_waitcnt vmcnt(0)                                         // 00000000AD48: BF8C0F70
	v_mfma_f32_16x16x16_bf16 v[2:5], v[8:9], v[12:13], v[2:5]  // 00000000AD4C: D3E10002 040A1908
	s_nop 7                                                    // 00000000AD54: BF800007
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 00000000AD58: DC7C8000 00040200
	s_endpgm                                                   // 00000000AD60: BF810000
	s_nop 0                                                    // 00000000AD64: BF800000
	s_nop 0                                                    // 00000000AD68: BF800000
	s_nop 0                                                    // 00000000AD6C: BF800000
	s_nop 0                                                    // 00000000AD70: BF800000
	s_nop 0                                                    // 00000000AD74: BF800000
	s_nop 0                                                    // 00000000AD78: BF800000
	s_nop 0                                                    // 00000000AD7C: BF800000
	s_nop 0                                                    // 00000000AD80: BF800000
	s_nop 0                                                    // 00000000AD84: BF800000
	s_nop 0                                                    // 00000000AD88: BF800000
	s_nop 0                                                    // 00000000AD8C: BF800000
	s_nop 0                                                    // 00000000AD90: BF800000
	s_nop 0                                                    // 00000000AD94: BF800000
	s_nop 0                                                    // 00000000AD98: BF800000
	s_nop 0                                                    // 00000000AD9C: BF800000
	s_nop 0                                                    // 00000000ADA0: BF800000
	s_nop 0                                                    // 00000000ADA4: BF800000
	s_nop 0                                                    // 00000000ADA8: BF800000
	s_nop 0                                                    // 00000000ADAC: BF800000
	s_nop 0                                                    // 00000000ADB0: BF800000
	s_nop 0                                                    // 00000000ADB4: BF800000
	s_nop 0                                                    // 00000000ADB8: BF800000
	s_nop 0                                                    // 00000000ADBC: BF800000
	s_nop 0                                                    // 00000000ADC0: BF800000
	s_nop 0                                                    // 00000000ADC4: BF800000
	s_nop 0                                                    // 00000000ADC8: BF800000
	s_nop 0                                                    // 00000000ADCC: BF800000
	s_nop 0                                                    // 00000000ADD0: BF800000
	s_nop 0                                                    // 00000000ADD4: BF800000
	s_nop 0                                                    // 00000000ADD8: BF800000
	s_nop 0                                                    // 00000000ADDC: BF800000
	s_nop 0                                                    // 00000000ADE0: BF800000
	s_nop 0                                                    // 00000000ADE4: BF800000
	s_nop 0                                                    // 00000000ADE8: BF800000
	s_nop 0                                                    // 00000000ADEC: BF800000
	s_nop 0                                                    // 00000000ADF0: BF800000
	s_nop 0                                                    // 00000000ADF4: BF800000
	s_nop 0                                                    // 00000000ADF8: BF800000
	s_nop 0                                                    // 00000000ADFC: BF800000

000000000000ae00 <mfma_f32_16x16x32_f16>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000AE00: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000AE08: C0060080 00000010
	v_lshlrev_b32_e32 v12, 4, v0                               // 00000000AE10: 24180084
	s_waitcnt lgkmcnt(0)                                       // 00000000AE14: BF8CC07F
	global_load_dwordx4 v[0:3], v12, s[6:7]                    // 00000000AE18: DC5C8000 0006000C
	global_load_dwordx4 v[4:7], v12, s[6:7] offset:1024        // 00000000AE20: DC5C8400 0406000C
	global_load_dwordx4 v[8:11], v12, s[2:3]                   // 00000000AE28: DC5C8000 0802000C
	s_waitcnt vmcnt(0)                                         // 00000000AE30: BF8C0F70
	v_mfma_f32_16x16x32_f16 v[0:3], v[0:3], v[8:11], v[4:7]    // 00000000AE34: D3D40000 04121100
	s_nop 7                                                    // 00000000AE3C: BF800007
	global_store_dwordx4 v12, v[0:3], s[4:5]                   // 00000000AE40: DC7C8000 0004000C
	s_endpgm                                                   // 00000000AE48: BF810000
	s_nop 0                                                    // 00000000AE4C: BF800000
	s_nop 0                                                    // 00000000AE50: BF800000
	s_nop 0                                                    // 00000000AE54: BF800000
	s_nop 0                                                    // 00000000AE58: BF800000
	s_nop 0                                                    // 00000000AE5C: BF800000
	s_nop 0                                                    // 00000000AE60: BF800000
	s_nop 0                                                    // 00000000AE64: BF800000
	s_nop 0                                                    // 00000000AE68: BF800000
	s_nop 0                                                    // 00000000AE6C: BF800000
	s_nop 0                                                    // 00000000AE70: BF800000
	s_nop 0                                                    // 00000000AE74: BF800000
	s_nop 0                                                    // 00000000AE78: BF800000
	s_nop 0                                                    // 00000000AE7C: BF800000
	s_nop 0                                                    // 00000000AE80: BF800000
	s_nop 0                                                    // 00000000AE84: BF800000
	s_nop 0                                                    // 00000000AE88: BF800000
	s_nop 0                                                    // 00000000AE8C: BF800000
	s_nop 0                                                    // 00000000AE90: BF800000
	s_nop 0                                                    // 00000000AE94: BF800000
	s_nop 0                                                    // 00000000AE98: BF800000
	s_nop 0                                                    // 00000000AE9C: BF800000
	s_nop 0                                                    // 00000000AEA0: BF800000
	s_nop 0                                                    // 00000000AEA4: BF800000
	s_nop 0                                                    // 00000000AEA8: BF800000
	s_nop 0                                                    // 00000000AEAC: BF800000
	s_nop 0                                                    // 00000000AEB0: BF800000
	s_nop 0                                                    // 00000000AEB4: BF800000
	s_nop 0                                                    // 00000000AEB8: BF800000
	s_nop 0                                                    // 00000000AEBC: BF800000
	s_nop 0                                                    // 00000000AEC0: BF800000
	s_nop 0                                                    // 00000000AEC4: BF800000
	s_nop 0                                                    // 00000000AEC8: BF800000
	s_nop 0                                                    // 00000000AECC: BF800000
	s_nop 0                                                    // 00000000AED0: BF800000
	s_nop 0                                                    // 00000000AED4: BF800000
	s_nop 0                                                    // 00000000AED8: BF800000
	s_nop 0                                                    // 00000000AEDC: BF800000
	s_nop 0                                                    // 00000000AEE0: BF800000
	s_nop 0                                                    // 00000000AEE4: BF800000
	s_nop 0                                                    // 00000000AEE8: BF800000
	s_nop 0                                                    // 00000000AEEC: BF800000
	s_nop 0                                                    // 00000000AEF0: BF800000
	s_nop 0                                                    // 00000000AEF4: BF800000
	s_nop 0                                                    // 00000000AEF8: BF800000
	s_nop 0                                                    // 00000000AEFC: BF800000

000000000000af00 <mfma_f32_32x32x16_f16>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000AF00: C00A0100 00000000
	v_lshlrev_b32_e32 v26, 4, v0                               // 00000000AF08: 24340084
	v_mov_b32_e32 v27, 0                                       // 00000000AF0C: 7E360280
	s_load_dwordx2 s[0:1], s[0:1], 0x10                        // 00000000AF10: C0060000 00000010
	s_waitcnt lgkmcnt(0)                                       // 00000000AF18: BF8CC07F
	global_load_dwordx4 v[18:21], v26, s[6:7]                  // 00000000AF1C: DC5C8000 1206001A
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[26:27]                 // 00000000AF24: D2080002 04690006
	v_mad_u64_u32 v[28:29], s[2:3], v0, 48, v[2:3]             // 00000000AF2C: D1E8021C 04096100
	global_load_dwordx4 v[14:17], v[28:29], off offset:1072    // 00000000AF34: DC5C8430 0E7F001C
	global_load_dwordx4 v[10:13], v[28:29], off offset:1056    // 00000000AF3C: DC5C8420 0A7F001C
	global_load_dwordx4 v[22:25], v26, s[0:1]                  // 00000000AF44: DC5C8000 1600001A
	global_load_dwordx4 v[6:9], v[28:29], off offset:1040      // 00000000AF4C: DC5C8410 067F001C
	global_load_dwordx4 v[2:5], v[28:29], off offset:1024      // 00000000AF54: DC5C8400 027F001C
	v_lshlrev_b32_e32 v0, 6, v0                                // 00000000AF5C: 24000086
	s_waitcnt vmcnt(0)                                         // 00000000AF60: BF8C0F70
	v_mfma_f32_32x32x16_f16 v[2:17], v[18:21], v[22:25], v[2:17]// 00000000AF64: D3D50002 040A2D12
	s_nop 11                                                   // 00000000AF6C: BF80000B
	global_store_dwordx4 v0, v[10:13], s[4:5] offset:32        // 00000000AF70: DC7C8020 00040A00
	global_store_dwordx4 v0, v[14:17], s[4:5] offset:48        // 00000000AF78: DC7C8030 00040E00
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 00000000AF80: DC7C8000 00040200
	global_store_dwordx4 v0, v[6:9], s[4:5] offset:16          // 00000000AF88: DC7C8010 00040600
	s_endpgm                                                   // 00000000AF90: BF810000
	s_nop 0                                                    // 00000000AF94: BF800000
	s_nop 0                                                    // 00000000AF98: BF800000
	s_nop 0                                                    // 00000000AF9C: BF800000
	s_nop 0                                                    // 00000000AFA0: BF800000
	s_nop 0                                                    // 00000000AFA4: BF800000
	s_nop 0                                                    // 00000000AFA8: BF800000
	s_nop 0                                                    // 00000000AFAC: BF800000
	s_nop 0                                                    // 00000000AFB0: BF800000
	s_nop 0                                                    // 00000000AFB4: BF800000
	s_nop 0                                                    // 00000000AFB8: BF800000
	s_nop 0                                                    // 00000000AFBC: BF800000
	s_nop 0                                                    // 00000000AFC0: BF800000
	s_nop 0                                                    // 00000000AFC4: BF800000
	s_nop 0                                                    // 00000000AFC8: BF800000
	s_nop 0                                                    // 00000000AFCC: BF800000
	s_nop 0                                                    // 00000000AFD0: BF800000
	s_nop 0                                                    // 00000000AFD4: BF800000
	s_nop 0                                                    // 00000000AFD8: BF800000
	s_nop 0                                                    // 00000000AFDC: BF800000
	s_nop 0                                                    // 00000000AFE0: BF800000
	s_nop 0                                                    // 00000000AFE4: BF800000
	s_nop 0                                                    // 00000000AFE8: BF800000
	s_nop 0                                                    // 00000000AFEC: BF800000
	s_nop 0                                                    // 00000000AFF0: BF800000
	s_nop 0                                                    // 00000000AFF4: BF800000
	s_nop 0                                                    // 00000000AFF8: BF800000
	s_nop 0                                                    // 00000000AFFC: BF800000

000000000000b000 <mfma_f32_16x16x32_bf16>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000B000: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000B008: C0060080 00000010
	v_lshlrev_b32_e32 v12, 4, v0                               // 00000000B010: 24180084
	s_waitcnt lgkmcnt(0)                                       // 00000000B014: BF8CC07F
	global_load_dwordx4 v[0:3], v12, s[6:7]                    // 00000000B018: DC5C8000 0006000C
	global_load_dwordx4 v[4:7], v12, s[6:7] offset:1024        // 00000000B020: DC5C8400 0406000C
	global_load_dwordx4 v[8:11], v12, s[2:3]                   // 00000000B028: DC5C8000 0802000C
	s_waitcnt vmcnt(0)                                         // 00000000B030: BF8C0F70
	v_mfma_f32_16x16x32_bf16 v[0:3], v[0:3], v[8:11], v[4:7]   // 00000000B034: D3B50000 04121100
	s_nop 7                                                    // 00000000B03C: BF800007
	global_store_dwordx4 v12, v[0:3], s[4:5]                   // 00000000B040: DC7C8000 0004000C
	s_endpgm                                                   // 00000000B048: BF810000
	s_nop 0                                                    // 00000000B04C: BF800000
	s_nop 0                                                    // 00000000B050: BF800000
	s_nop 0                                                    // 00000000B054: BF800000
	s_nop 0                                                    // 00000000B058: BF800000
	s_nop 0                                                    // 00000000B05C: BF800000
	s_nop 0                                                    // 00000000B060: BF800000
	s_nop 0                                                    // 00000000B064: BF800000
	s_nop 0                                                    // 00000000B068: BF800000
	s_nop 0                                                    // 00000000B06C: BF800000
	s_nop 0                                                    // 00000000B070: BF800000
	s_nop 0                                                    // 00000000B074: BF800000
	s_nop 0                                                    // 00000000B078: BF800000
	s_nop 0                                                    // 00000000B07C: BF800000
	s_nop 0                                                    // 00000000B080: BF800000
	s_nop 0                                                    // 00000000B084: BF800000
	s_nop 0                                                    // 00000000B088: BF800000
	s_nop 0                                                    // 00000000B08C: BF800000
	s_nop 0                                                    // 00000000B090: BF800000
	s_nop 0                                                    // 00000000B094: BF800000
	s_nop 0                                                    // 00000000B098: BF800000
	s_nop 0                                                    // 00000000B09C: BF800000
	s_nop 0                                                    // 00000000B0A0: BF800000
	s_nop 0                                                    // 00000000B0A4: BF800000
	s_nop 0                                                    // 00000000B0A8: BF800000
	s_nop 0                                                    // 00000000B0AC: BF800000
	s_nop 0                                                    // 00000000B0B0: BF800000
	s_nop 0                                                    // 00000000B0B4: BF800000
	s_nop 0                                                    // 00000000B0B8: BF800000
	s_nop 0                                                    // 00000000B0BC: BF800000
	s_nop 0                                                    // 00000000B0C0: BF800000
	s_nop 0                                                    // 00000000B0C4: BF800000
	s_nop 0                                                    // 00000000B0C8: BF800000
	s_nop 0                                                    // 00000000B0CC: BF800000
	s_nop 0                                                    // 00000000B0D0: BF800000
	s_nop 0                                                    // 00000000B0D4: BF800000
	s_nop 0                                                    // 00000000B0D8: BF800000
	s_nop 0                                                    // 00000000B0DC: BF800000
	s_nop 0                                                    // 00000000B0E0: BF800000
	s_nop 0                                                    // 00000000B0E4: BF800000
	s_nop 0                                                    // 00000000B0E8: BF800000
	s_nop 0                                                    // 00000000B0EC: BF800000
	s_nop 0                                                    // 00000000B0F0: BF800000
	s_nop 0                                                    // 00000000B0F4: BF800000
	s_nop 0                                                    // 00000000B0F8: BF800000
	s_nop 0                                                    // 00000000B0FC: BF800000

000000000000b100 <mfma_f32_32x32x16_bf16>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000B100: C00A0100 00000000
	v_lshlrev_b32_e32 v26, 4, v0                               // 00000000B108: 24340084
	v_mov_b32_e32 v27, 0                                       // 00000000B10C: 7E360280
	s_load_dwordx2 s[0:1], s[0:1], 0x10                        // 00000000B110: C0060000 00000010
	s_waitcnt lgkmcnt(0)                                       // 00000000B118: BF8CC07F
	global_load_dwordx4 v[18:21], v26, s[6:7]                  // 00000000B11C: DC5C8000 1206001A
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[26:27]                 // 00000000B124: D2080002 04690006
	v_mad_u64_u32 v[28:29], s[2:3], v0, 48, v[2:3]             // 00000000B12C: D1E8021C 04096100
	global_load_dwordx4 v[14:17], v[28:29], off offset:1072    // 00000000B134: DC5C8430 0E7F001C
	global_load_dwordx4 v[10:13], v[28:29], off offset:1056    // 00000000B13C: DC5C8420 0A7F001C
	global_load_dwordx4 v[22:25], v26, s[0:1]                  // 00000000B144: DC5C8000 1600001A
	global_load_dwordx4 v[6:9], v[28:29], off offset:1040      // 00000000B14C: DC5C8410 067F001C
	global_load_dwordx4 v[2:5], v[28:29], off offset:1024      // 00000000B154: DC5C8400 027F001C
	v_lshlrev_b32_e32 v0, 6, v0                                // 00000000B15C: 24000086
	s_waitcnt vmcnt(0)                                         // 00000000B160: BF8C0F70
	v_mfma_f32_32x32x16_bf16 v[2:17], v[18:21], v[22:25], v[2:17]// 00000000B164: D3B70002 040A2D12
	s_nop 11                                                   // 00000000B16C: BF80000B
	global_store_dwordx4 v0, v[10:13], s[4:5] offset:32        // 00000000B170: DC7C8020 00040A00
	global_store_dwordx4 v0, v[14:17], s[4:5] offset:48        // 00000000B178: DC7C8030 00040E00
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 00000000B180: DC7C8000 00040200
	global_store_dwordx4 v0, v[6:9], s[4:5] offset:16          // 00000000B188: DC7C8010 00040600
	s_endpgm                                                   // 00000000B190: BF810000
	s_nop 0                                                    // 00000000B194: BF800000
	s_nop 0                                                    // 00000000B198: BF800000
	s_nop 0                                                    // 00000000B19C: BF800000
	s_nop 0                                                    // 00000000B1A0: BF800000
	s_nop 0                                                    // 00000000B1A4: BF800000
	s_nop 0                                                    // 00000000B1A8: BF800000
	s_nop 0                                                    // 00000000B1AC: BF800000
	s_nop 0                                                    // 00000000B1B0: BF800000
	s_nop 0                                                    // 00000000B1B4: BF800000
	s_nop 0                                                    // 00000000B1B8: BF800000
	s_nop 0                                                    // 00000000B1BC: BF800000
	s_nop 0                                                    // 00000000B1C0: BF800000
	s_nop 0                                                    // 00000000B1C4: BF800000
	s_nop 0                                                    // 00000000B1C8: BF800000
	s_nop 0                                                    // 00000000B1CC: BF800000
	s_nop 0                                                    // 00000000B1D0: BF800000
	s_nop 0                                                    // 00000000B1D4: BF800000
	s_nop 0                                                    // 00000000B1D8: BF800000
	s_nop 0                                                    // 00000000B1DC: BF800000
	s_nop 0                                                    // 00000000B1E0: BF800000
	s_nop 0                                                    // 00000000B1E4: BF800000
	s_nop 0                                                    // 00000000B1E8: BF800000
	s_nop 0                                                    // 00000000B1EC: BF800000
	s_nop 0                                                    // 00000000B1F0: BF800000
	s_nop 0                                                    // 00000000B1F4: BF800000
	s_nop 0                                                    // 00000000B1F8: BF800000
	s_nop 0                                                    // 00000000B1FC: BF800000

000000000000b200 <mfma_i32_32x32x16_i8>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000B200: C00A0100 00000000
	v_lshlrev_b32_e32 v18, 3, v0                               // 00000000B208: 24240083
	v_mov_b32_e32 v19, 0                                       // 00000000B20C: 7E260280
	s_load_dwordx2 s[0:1], s[0:1], 0x10                        // 00000000B210: C0060000 00000010
	s_waitcnt lgkmcnt(0)                                       // 00000000B218: BF8CC07F
	global_load_dwordx2 v[20:21], v18, s[6:7]                  // 00000000B21C: DC548000 14060012
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[18:19]                 // 00000000B224: D2080002 04490006
	v_mad_u64_u32 v[22:23], s[2:3], v0, 56, v[2:3]             // 00000000B22C: D1E80216 04097100
	global_load_dwordx4 v[14:17], v[22:23], off offset:560     // 00000000B234: DC5C8230 0E7F0016
	global_load_dwordx4 v[10:13], v[22:23], off offset:544     // 00000000B23C: DC5C8220 0A7F0016
	global_load_dwordx2 v[24:25], v18, s[0:1]                  // 00000000B244: DC548000 18000012
	global_load_dwordx4 v[6:9], v[22:23], off offset:528       // 00000000B24C: DC5C8210 067F0016
	global_load_dwordx4 v[2:5], v[22:23], off offset:512       // 00000000B254: DC5C8200 027F0016
	v_lshlrev_b32_e32 v0, 6, v0                                // 00000000B25C: 24000086
	s_waitcnt vmcnt(0)                                         // 00000000B260: BF8C0F70
	v_mfma_i32_32x32x16_i8 v[2:17], v[20:21], v[24:25], v[2:17]// 00000000B264: D3D60002 040A3114
	s_nop 11                                                   // 00000000B26C: BF80000B
	global_store_dwordx4 v0, v[10:13], s[4:5] offset:32        // 00000000B270: DC7C8020 00040A00
	global_store_dwordx4 v0, v[14:17], s[4:5] offset:48        // 00000000B278: DC7C8030 00040E00
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 00000000B280: DC7C8000 00040200
	global_store_dwordx4 v0, v[6:9], s[4:5] offset:16          // 00000000B288: DC7C8010 00040600
	s_endpgm                                                   // 00000000B290: BF810000
	s_nop 0                                                    // 00000000B294: BF800000
	s_nop 0                                                    // 00000000B298: BF800000
	s_nop 0                                                    // 00000000B29C: BF800000
	s_nop 0                                                    // 00000000B2A0: BF800000
	s_nop 0                                                    // 00000000B2A4: BF800000
	s_nop 0                                                    // 00000000B2A8: BF800000
	s_nop 0                                                    // 00000000B2AC: BF800000
	s_nop 0                                                    // 00000000B2B0: BF800000
	s_nop 0                                                    // 00000000B2B4: BF800000
	s_nop 0                                                    // 00000000B2B8: BF800000
	s_nop 0                                                    // 00000000B2BC: BF800000
	s_nop 0                                                    // 00000000B2C0: BF800000
	s_nop 0                                                    // 00000000B2C4: BF800000
	s_nop 0                                                    // 00000000B2C8: BF800000
	s_nop 0                                                    // 00000000B2CC: BF800000
	s_nop 0                                                    // 00000000B2D0: BF800000
	s_nop 0                                                    // 00000000B2D4: BF800000
	s_nop 0                                                    // 00000000B2D8: BF800000
	s_nop 0                                                    // 00000000B2DC: BF800000
	s_nop 0                                                    // 00000000B2E0: BF800000
	s_nop 0                                                    // 00000000B2E4: BF800000
	s_nop 0                                                    // 00000000B2E8: BF800000
	s_nop 0                                                    // 00000000B2EC: BF800000
	s_nop 0                                                    // 00000000B2F0: BF800000
	s_nop 0                                                    // 00000000B2F4: BF800000
	s_nop 0                                                    // 00000000B2F8: BF800000
	s_nop 0                                                    // 00000000B2FC: BF800000

000000000000b300 <mfma_i32_16x16x32_i8>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000B300: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000B308: C0060080 00000010
	v_lshlrev_b32_e32 v6, 3, v0                                // 00000000B310: 240C0083
	v_mov_b32_e32 v7, 0                                        // 00000000B314: 7E0E0280
	v_lshlrev_b32_e32 v0, 4, v0                                // 00000000B318: 24000084
	s_waitcnt lgkmcnt(0)                                       // 00000000B31C: BF8CC07F
	global_load_dwordx2 v[8:9], v6, s[6:7]                     // 00000000B320: DC548000 08060006
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[6:7]                   // 00000000B328: D2080002 04190006
	v_lshl_add_u64 v[10:11], v[2:3], 0, v[6:7]                 // 00000000B330: D208000A 04190102
	global_load_dwordx4 v[2:5], v[10:11], off offset:512       // 00000000B338: DC5C8200 027F000A
	global_load_dwordx2 v[12:13], v6, s[2:3]                   // 00000000B340: DC548000 0C020006
	s_waitcnt vmcnt(0)                                         // 00000000B348: BF8C0F70
	v_mfma_i32_16x16x32_i8 v[2:5], v[8:9], v[12:13], v[2:5]    // 00000000B34C: D3D70002 040A1908
	s_nop 7                                                    // 00000000B354: BF800007
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 00000000B358: DC7C8000 00040200
	s_endpgm                                                   // 00000000B360: BF810000
	s_nop 0                                                    // 00000000B364: BF800000
	s_nop 0                                                    // 00000000B368: BF800000
	s_nop 0                                                    // 00000000B36C: BF800000
	s_nop 0                                                    // 00000000B370: BF800000
	s_nop 0                                                    // 00000000B374: BF800000
	s_nop 0                                                    // 00000000B378: BF800000
	s_nop 0                                                    // 00000000B37C: BF800000
	s_nop 0                                                    // 00000000B380: BF800000
	s_nop 0                                                    // 00000000B384: BF800000
	s_nop 0                                                    // 00000000B388: BF800000
	s_nop 0                                                    // 00000000B38C: BF800000
	s_nop 0                                                    // 00000000B390: BF800000
	s_nop 0                                                    // 00000000B394: BF800000
	s_nop 0                                                    // 00000000B398: BF800000
	s_nop 0                                                    // 00000000B39C: BF800000
	s_nop 0                                                    // 00000000B3A0: BF800000
	s_nop 0                                                    // 00000000B3A4: BF800000
	s_nop 0                                                    // 00000000B3A8: BF800000
	s_nop 0                                                    // 00000000B3AC: BF800000
	s_nop 0                                                    // 00000000B3B0: BF800000
	s_nop 0                                                    // 00000000B3B4: BF800000
	s_nop 0                                                    // 00000000B3B8: BF800000
	s_nop 0                                                    // 00000000B3BC: BF800000
	s_nop 0                                                    // 00000000B3C0: BF800000
	s_nop 0                                                    // 00000000B3C4: BF800000
	s_nop 0                                                    // 00000000B3C8: BF800000
	s_nop 0                                                    // 00000000B3CC: BF800000
	s_nop 0                                                    // 00000000B3D0: BF800000
	s_nop 0                                                    // 00000000B3D4: BF800000
	s_nop 0                                                    // 00000000B3D8: BF800000
	s_nop 0                                                    // 00000000B3DC: BF800000
	s_nop 0                                                    // 00000000B3E0: BF800000
	s_nop 0                                                    // 00000000B3E4: BF800000
	s_nop 0                                                    // 00000000B3E8: BF800000
	s_nop 0                                                    // 00000000B3EC: BF800000
	s_nop 0                                                    // 00000000B3F0: BF800000
	s_nop 0                                                    // 00000000B3F4: BF800000
	s_nop 0                                                    // 00000000B3F8: BF800000
	s_nop 0                                                    // 00000000B3FC: BF800000

000000000000b400 <mfma_i32_16x16x64_i8>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000B400: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000B408: C0060080 00000010
	v_lshlrev_b32_e32 v12, 4, v0                               // 00000000B410: 24180084
	s_waitcnt lgkmcnt(0)                                       // 00000000B414: BF8CC07F
	global_load_dwordx4 v[0:3], v12, s[6:7]                    // 00000000B418: DC5C8000 0006000C
	global_load_dwordx4 v[4:7], v12, s[6:7] offset:1024        // 00000000B420: DC5C8400 0406000C
	global_load_dwordx4 v[8:11], v12, s[2:3]                   // 00000000B428: DC5C8000 0802000C
	s_waitcnt vmcnt(0)                                         // 00000000B430: BF8C0F70
	v_mfma_i32_16x16x64_i8 v[0:3], v[0:3], v[8:11], v[4:7]     // 00000000B434: D3B60000 04121100
	s_nop 7                                                    // 00000000B43C: BF800007
	global_store_dwordx4 v12, v[0:3], s[4:5]                   // 00000000B440: DC7C8000 0004000C
	s_endpgm                                                   // 00000000B448: BF810000
	s_nop 0                                                    // 00000000B44C: BF800000
	s_nop 0                                                    // 00000000B450: BF800000
	s_nop 0                                                    // 00000000B454: BF800000
	s_nop 0                                                    // 00000000B458: BF800000
	s_nop 0                                                    // 00000000B45C: BF800000
	s_nop 0                                                    // 00000000B460: BF800000
	s_nop 0                                                    // 00000000B464: BF800000
	s_nop 0                                                    // 00000000B468: BF800000
	s_nop 0                                                    // 00000000B46C: BF800000
	s_nop 0                                                    // 00000000B470: BF800000
	s_nop 0                                                    // 00000000B474: BF800000
	s_nop 0                                                    // 00000000B478: BF800000
	s_nop 0                                                    // 00000000B47C: BF800000
	s_nop 0                                                    // 00000000B480: BF800000
	s_nop 0                                                    // 00000000B484: BF800000
	s_nop 0                                                    // 00000000B488: BF800000
	s_nop 0                                                    // 00000000B48C: BF800000
	s_nop 0                                                    // 00000000B490: BF800000
	s_nop 0                                                    // 00000000B494: BF800000
	s_nop 0                                                    // 00000000B498: BF800000
	s_nop 0                                                    // 00000000B49C: BF800000
	s_nop 0                                                    // 00000000B4A0: BF800000
	s_nop 0                                                    // 00000000B4A4: BF800000
	s_nop 0                                                    // 00000000B4A8: BF800000
	s_nop 0                                                    // 00000000B4AC: BF800000
	s_nop 0                                                    // 00000000B4B0: BF800000
	s_nop 0                                                    // 00000000B4B4: BF800000
	s_nop 0                                                    // 00000000B4B8: BF800000
	s_nop 0                                                    // 00000000B4BC: BF800000
	s_nop 0                                                    // 00000000B4C0: BF800000
	s_nop 0                                                    // 00000000B4C4: BF800000
	s_nop 0                                                    // 00000000B4C8: BF800000
	s_nop 0                                                    // 00000000B4CC: BF800000
	s_nop 0                                                    // 00000000B4D0: BF800000
	s_nop 0                                                    // 00000000B4D4: BF800000
	s_nop 0                                                    // 00000000B4D8: BF800000
	s_nop 0                                                    // 00000000B4DC: BF800000
	s_nop 0                                                    // 00000000B4E0: BF800000
	s_nop 0                                                    // 00000000B4E4: BF800000
	s_nop 0                                                    // 00000000B4E8: BF800000
	s_nop 0                                                    // 00000000B4EC: BF800000
	s_nop 0                                                    // 00000000B4F0: BF800000
	s_nop 0                                                    // 00000000B4F4: BF800000
	s_nop 0                                                    // 00000000B4F8: BF800000
	s_nop 0                                                    // 00000000B4FC: BF800000

000000000000b500 <mfma_f64_16x16x4_f64>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000B500: C00A0100 00000000
	v_lshlrev_b32_e32 v10, 3, v0                               // 00000000B508: 24140083
	s_load_dwordx2 s[0:1], s[0:1], 0x10                        // 00000000B50C: C0060000 00000010
	v_mov_b32_e32 v11, 0                                       // 00000000B514: 7E160280
	s_waitcnt lgkmcnt(0)                                       // 00000000B518: BF8CC07F
	global_load_dwordx2 v[12:13], v10, s[6:7]                  // 00000000B51C: DC548000 0C06000A
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[10:11]                 // 00000000B524: D2080002 04290006
	v_mad_u64_u32 v[14:15], s[2:3], v0, 24, v[2:3]             // 00000000B52C: D1E8020E 04093100
	global_load_dwordx2 v[16:17], v10, s[0:1]                  // 00000000B534: DC548000 1000000A
	global_load_dwordx4 v[6:9], v[14:15], off offset:528       // 00000000B53C: DC5C8210 067F000E
	global_load_dwordx4 v[2:5], v[14:15], off offset:512       // 00000000B544: DC5C8200 027F000E
	v_lshlrev_b32_e32 v0, 5, v0                                // 00000000B54C: 24000085
	s_waitcnt vmcnt(0)                                         // 00000000B550: BF8C0F70
	v_mfma_f64_16x16x4_f64 v[2:9], v[12:13], v[16:17], v[2:9]  // 00000000B554: D3EE0002 040A210C
	s_nop 15                                                   // 00000000B55C: BF80000F
	s_nop 1                                                    // 00000000B560: BF800001
	global_store_dwordx4 v0, v[6:9], s[4:5] offset:16          // 00000000B564: DC7C8010 00040600
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 00000000B56C: DC7C8000 00040200
	s_endpgm                                                   // 00000000B574: BF810000
	s_nop 0                                                    // 00000000B578: BF800000
	s_nop 0                                                    // 00000000B57C: BF800000
	s_nop 0                                                    // 00000000B580: BF800000
	s_nop 0                                                    // 00000000B584: BF800000
	s_nop 0                                                    // 00000000B588: BF800000
	s_nop 0                                                    // 00000000B58C: BF800000
	s_nop 0                                                    // 00000000B590: BF800000
	s_nop 0                                                    // 00000000B594: BF800000
	s_nop 0                                                    // 00000000B598: BF800000
	s_nop 0                                                    // 00000000B59C: BF800000
	s_nop 0                                                    // 00000000B5A0: BF800000
	s_nop 0                                                    // 00000000B5A4: BF800000
	s_nop 0                                                    // 00000000B5A8: BF800000
	s_nop 0                                                    // 00000000B5AC: BF800000
	s_nop 0                                                    // 00000000B5B0: BF800000
	s_nop 0                                                    // 00000000B5B4: BF800000
	s_nop 0                                                    // 00000000B5B8: BF800000
	s_nop 0                                                    // 00000000B5BC: BF800000
	s_nop 0                                                    // 00000000B5C0: BF800000
	s_nop 0                                                    // 00000000B5C4: BF800000
	s_nop 0                                                    // 00000000B5C8: BF800000
	s_nop 0                                                    // 00000000B5CC: BF800000
	s_nop 0                                                    // 00000000B5D0: BF800000
	s_nop 0                                                    // 00000000B5D4: BF800000
	s_nop 0                                                    // 00000000B5D8: BF800000
	s_nop 0                                                    // 00000000B5DC: BF800000
	s_nop 0                                                    // 00000000B5E0: BF800000
	s_nop 0                                                    // 00000000B5E4: BF800000
	s_nop 0                                                    // 00000000B5E8: BF800000
	s_nop 0                                                    // 00000000B5EC: BF800000
	s_nop 0                                                    // 00000000B5F0: BF800000
	s_nop 0                                                    // 00000000B5F4: BF800000
	s_nop 0                                                    // 00000000B5F8: BF800000
	s_nop 0                                                    // 00000000B5FC: BF800000

000000000000b600 <mfma_f64_4x4x4_4b_f64>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000B600: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000B608: C0060080 00000010
	v_lshlrev_b32_e32 v6, 3, v0                                // 00000000B610: 240C0083
	s_waitcnt lgkmcnt(0)                                       // 00000000B614: BF8CC07F
	global_load_dwordx2 v[0:1], v6, s[6:7]                     // 00000000B618: DC548000 00060006
	global_load_dwordx2 v[2:3], v6, s[6:7] offset:512          // 00000000B620: DC548200 02060006
	global_load_dwordx2 v[4:5], v6, s[2:3]                     // 00000000B628: DC548000 04020006
	s_waitcnt vmcnt(0)                                         // 00000000B630: BF8C0F70
	v_mfma_f64_4x4x4_4b_f64 v[0:1], v[0:1], v[4:5], v[2:3]     // 00000000B634: D3EF0000 040A0900
	s_nop 8                                                    // 00000000B63C: BF800008
	global_store_dwordx2 v6, v[0:1], s[4:5]                    // 00000000B640: DC748000 00040006
	s_endpgm                                                   // 00000000B648: BF810000
	s_nop 0                                                    // 00000000B64C: BF800000
	s_nop 0                                                    // 00000000B650: BF800000
	s_nop 0                                                    // 00000000B654: BF800000
	s_nop 0                                                    // 00000000B658: BF800000
	s_nop 0                                                    // 00000000B65C: BF800000
	s_nop 0                                                    // 00000000B660: BF800000
	s_nop 0                                                    // 00000000B664: BF800000
	s_nop 0                                                    // 00000000B668: BF800000
	s_nop 0                                                    // 00000000B66C: BF800000
	s_nop 0                                                    // 00000000B670: BF800000
	s_nop 0                                                    // 00000000B674: BF800000
	s_nop 0                                                    // 00000000B678: BF800000
	s_nop 0                                                    // 00000000B67C: BF800000
	s_nop 0                                                    // 00000000B680: BF800000
	s_nop 0                                                    // 00000000B684: BF800000
	s_nop 0                                                    // 00000000B688: BF800000
	s_nop 0                                                    // 00000000B68C: BF800000
	s_nop 0                                                    // 00000000B690: BF800000
	s_nop 0                                                    // 00000000B694: BF800000
	s_nop 0                                                    // 00000000B698: BF800000
	s_nop 0                                                    // 00000000B69C: BF800000
	s_nop 0                                                    // 00000000B6A0: BF800000
	s_nop 0                                                    // 00000000B6A4: BF800000
	s_nop 0                                                    // 00000000B6A8: BF800000
	s_nop 0                                                    // 00000000B6AC: BF800000
	s_nop 0                                                    // 00000000B6B0: BF800000
	s_nop 0                                                    // 00000000B6B4: BF800000
	s_nop 0                                                    // 00000000B6B8: BF800000
	s_nop 0                                                    // 00000000B6BC: BF800000
	s_nop 0                                                    // 00000000B6C0: BF800000
	s_nop 0                                                    // 00000000B6C4: BF800000
	s_nop 0                                                    // 00000000B6C8: BF800000
	s_nop 0                                                    // 00000000B6CC: BF800000
	s_nop 0                                                    // 00000000B6D0: BF800000
	s_nop 0                                                    // 00000000B6D4: BF800000
	s_nop 0                                                    // 00000000B6D8: BF800000
	s_nop 0                                                    // 00000000B6DC: BF800000
	s_nop 0                                                    // 00000000B6E0: BF800000
	s_nop 0                                                    // 00000000B6E4: BF800000
	s_nop 0                                                    // 00000000B6E8: BF800000
	s_nop 0                                                    // 00000000B6EC: BF800000
	s_nop 0                                                    // 00000000B6F0: BF800000
	s_nop 0                                                    // 00000000B6F4: BF800000
	s_nop 0                                                    // 00000000B6F8: BF800000
	s_nop 0                                                    // 00000000B6FC: BF800000

000000000000b700 <mfma_f32_16x16x32_fp8_fp8>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000B700: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000B708: C0060080 00000010
	v_lshlrev_b32_e32 v6, 3, v0                                // 00000000B710: 240C0083
	v_mov_b32_e32 v7, 0                                        // 00000000B714: 7E0E0280
	v_lshlrev_b32_e32 v0, 4, v0                                // 00000000B718: 24000084
	s_waitcnt lgkmcnt(0)                                       // 00000000B71C: BF8CC07F
	global_load_dwordx2 v[8:9], v6, s[6:7]                     // 00000000B720: DC548000 08060006
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[6:7]                   // 00000000B728: D2080002 04190006
	v_lshl_add_u64 v[10:11], v[2:3], 0, v[6:7]                 // 00000000B730: D208000A 04190102
	global_load_dwordx4 v[2:5], v[10:11], off offset:512       // 00000000B738: DC5C8200 027F000A
	global_load_dwordx2 v[12:13], v6, s[2:3]                   // 00000000B740: DC548000 0C020006
	s_waitcnt vmcnt(0)                                         // 00000000B748: BF8C0F70
	v_mfma_f32_16x16x32_fp8_fp8 v[2:5], v[8:9], v[12:13], v[2:5]// 00000000B74C: D3F30002 040A1908
	s_nop 7                                                    // 00000000B754: BF800007
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 00000000B758: DC7C8000 00040200
	s_endpgm                                                   // 00000000B760: BF810000
	s_nop 0                                                    // 00000000B764: BF800000
	s_nop 0                                                    // 00000000B768: BF800000
	s_nop 0                                                    // 00000000B76C: BF800000
	s_nop 0                                                    // 00000000B770: BF800000
	s_nop 0                                                    // 00000000B774: BF800000
	s_nop 0                                                    // 00000000B778: BF800000
	s_nop 0                                                    // 00000000B77C: BF800000
	s_nop 0                                                    // 00000000B780: BF800000
	s_nop 0                                                    // 00000000B784: BF800000
	s_nop 0                                                    // 00000000B788: BF800000
	s_nop 0                                                    // 00000000B78C: BF800000
	s_nop 0                                                    // 00000000B790: BF800000
	s_nop 0                                                    // 00000000B794: BF800000
	s_nop 0                                                    // 00000000B798: BF800000
	s_nop 0                                                    // 00000000B79C: BF800000
	s_nop 0                                                    // 00000000B7A0: BF800000
	s_nop 0                                                    // 00000000B7A4: BF800000
	s_nop 0                                                    // 00000000B7A8: BF800000
	s_nop 0                                                    // 00000000B7AC: BF800000
	s_nop 0                                                    // 00000000B7B0: BF800000
	s_nop 0                                                    // 00000000B7B4: BF800000
	s_nop 0                                                    // 00000000B7B8: BF800000
	s_nop 0                                                    // 00000000B7BC: BF800000
	s_nop 0                                                    // 00000000B7C0: BF800000
	s_nop 0                                                    // 00000000B7C4: BF800000
	s_nop 0                                                    // 00000000B7C8: BF800000
	s_nop 0                                                    // 00000000B7CC: BF800000
	s_nop 0                                                    // 00000000B7D0: BF800000
	s_nop 0                                                    // 00000000B7D4: BF800000
	s_nop 0                                                    // 00000000B7D8: BF800000
	s_nop 0                                                    // 00000000B7DC: BF800000
	s_nop 0                                                    // 00000000B7E0: BF800000
	s_nop 0                                                    // 00000000B7E4: BF800000
	s_nop 0                                                    // 00000000B7E8: BF800000
	s_nop 0                                                    // 00000000B7EC: BF800000
	s_nop 0                                                    // 00000000B7F0: BF800000
	s_nop 0                                                    // 00000000B7F4: BF800000
	s_nop 0                                                    // 00000000B7F8: BF800000
	s_nop 0                                                    // 00000000B7FC: BF800000

000000000000b800 <mfma_f32_32x32x16_bf8_fp8>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000B800: C00A0100 00000000
	v_lshlrev_b32_e32 v18, 3, v0                               // 00000000B808: 24240083
	v_mov_b32_e32 v19, 0                                       // 00000000B80C: 7E260280
	s_load_dwordx2 s[0:1], s[0:1], 0x10                        // 00000000B810: C0060000 00000010
	s_waitcnt lgkmcnt(0)                                       // 00000000B818: BF8CC07F
	global_load_dwordx2 v[20:21], v18, s[6:7]                  // 00000000B81C: DC548000 14060012
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[18:19]                 // 00000000B824: D2080002 04490006
	v_mad_u64_u32 v[22:23], s[2:3], v0, 56, v[2:3]             // 00000000B82C: D1E80216 04097100
	global_load_dwordx4 v[14:17], v[22:23], off offset:560     // 00000000B834: DC5C8230 0E7F0016
	global_load_dwordx4 v[10:13], v[22:23], off offset:544     // 00000000B83C: DC5C8220 0A7F0016
	global_load_dwordx2 v[24:25], v18, s[0:1]                  // 00000000B844: DC548000 18000012
	global_load_dwordx4 v[6:9], v[22:23], off offset:528       // 00000000B84C: DC5C8210 067F0016
	global_load_dwordx4 v[2:5], v[22:23], off offset:512       // 00000000B854: DC5C8200 027F0016
	v_lshlrev_b32_e32 v0, 6, v0                                // 00000000B85C: 24000086
	s_waitcnt vmcnt(0)                                         // 00000000B860: BF8C0F70
	v_mfma_f32_32x32x16_bf8_fp8 v[2:17], v[20:21], v[24:25], v[2:17]// 00000000B864: D3F50002 040A3114
	s_nop 11                                                   // 00000000B86C: BF80000B
	global_store_dwordx4 v0, v[10:13], s[4:5] offset:32        // 00000000B870: DC7C8020 00040A00
	global_store_dwordx4 v0, v[14:17], s[4:5] offset:48        // 00000000B878: DC7C8030 00040E00
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 00000000B880: DC7C8000 00040200
	global_store_dwordx4 v0, v[6:9], s[4:5] offset:16          // 00000000B888: DC7C8010 00040600
	s_endpgm                                                   // 00000000B890: BF810000
	s_nop 0                                                    // 00000000B894: BF800000
	s_nop 0                                                    // 00000000B898: BF800000
	s_nop 0                                                    // 00000000B89C: BF800000
	s_nop 0                                                    // 00000000B8A0: BF800000
	s_nop 0                                                    // 00000000B8A4: BF800000
	s_nop 0                                                    // 00000000B8A8: BF800000
	s_nop 0                                                    // 00000000B8AC: BF800000
	s_nop 0                                                    // 00000000B8B0: BF800000
	s_nop 0                                                    // 00000000B8B4: BF800000
	s_nop 0                                                    // 00000000B8B8: BF800000
	s_nop 0                                                    // 00000000B8BC: BF800000
	s_nop 0                                                    // 00000000B8C0: BF800000
	s_nop 0                                                    // 00000000B8C4: BF800000
	s_nop 0                                                    // 00000000B8C8: BF800000
	s_nop 0                                                    // 00000000B8CC: BF800000
	s_nop 0                                                    // 00000000B8D0: BF800000
	s_nop 0                                                    // 00000000B8D4: BF800000
	s_nop 0                                                    // 00000000B8D8: BF800000
	s_nop 0                                                    // 00000000B8DC: BF800000
	s_nop 0                                                    // 00000000B8E0: BF800000
	s_nop 0                                                    // 00000000B8E4: BF800000
	s_nop 0                                                    // 00000000B8E8: BF800000
	s_nop 0                                                    // 00000000B8EC: BF800000
	s_nop 0                                                    // 00000000B8F0: BF800000
	s_nop 0                                                    // 00000000B8F4: BF800000
	s_nop 0                                                    // 00000000B8F8: BF800000
	s_nop 0                                                    // 00000000B8FC: BF800000

000000000000b900 <mfma_f32_16x16x128_fp8_fp8>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000B900: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000B908: C0060080 00000010
	v_lshlrev_b32_e32 v1, 5, v0                                // 00000000B910: 24020085
	v_lshlrev_b32_e32 v0, 4, v0                                // 00000000B914: 24000084
	s_waitcnt lgkmcnt(0)                                       // 00000000B918: BF8CC07F
	global_load_dwordx4 v[6:9], v1, s[6:7] offset:16           // 00000000B91C: DC5C8010 06060001
	global_load_dwordx4 v[2:5], v1, s[6:7]                     // 00000000B924: DC5C8000 02060001
	global_load_dwordx4 v[14:17], v1, s[2:3] offset:16         // 00000000B92C: DC5C8010 0E020001
	global_load_dwordx4 v[10:13], v1, s[2:3]                   // 00000000B934: DC5C8000 0A020001
	global_load_dwordx4 v[18:21], v0, s[6:7] offset:2048       // 00000000B93C: DC5C8800 12060000
	s_waitcnt vmcnt(0)                                         // 00000000B944: BF8C0F70
	v_mfma_f32_16x16x128_f8f6f4 v[18:21], v[2:9], v[10:17], v[18:21]// 00000000B948: D3AD0012 044A1502
	global_store_dwordx4 v0, v[18:21], s[4:5]                  // 00000000B950: DC7C8000 00041200
	s_endpgm                                                   // 00000000B958: BF810000
	s_nop 0                                                    // 00000000B95C: BF800000
	s_nop 0                                                    // 00000000B960: BF800000
	s_nop 0                                                    // 00000000B964: BF800000
	s_nop 0                                                    // 00000000B968: BF800000
	s_nop 0                                                    // 00000000B96C: BF800000
	s_nop 0                                                    // 00000000B970: BF800000
	s_nop 0                                                    // 00000000B974: BF800000
	s_nop 0                                                    // 00000000B978: BF800000
	s_nop 0                                                    // 00000000B97C: BF800000
	s_nop 0                                                    // 00000000B980: BF800000
	s_nop 0                                                    // 00000000B984: BF800000
	s_nop 0                                                    // 00000000B988: BF800000
	s_nop 0                                                    // 00000000B98C: BF800000
	s_nop 0                                                    // 00000000B990: BF800000
	s_nop 0                                                    // 00000000B994: BF800000
	s_nop 0                                                    // 00000000B998: BF800000
	s_nop 0                                                    // 00000000B99C: BF800000
	s_nop 0                                                    // 00000000B9A0: BF800000
	s_nop 0                                                    // 00000000B9A4: BF800000
	s_nop 0                                                    // 00000000B9A8: BF800000
	s_nop 0                                                    // 00000000B9AC: BF800000
	s_nop 0                                                    // 00000000B9B0: BF800000
	s_nop 0                                                    // 00000000B9B4: BF800000
	s_nop 0                                                    // 00000000B9B8: BF800000
	s_nop 0                                                    // 00000000B9BC: BF800000
	s_nop 0                                                    // 00000000B9C0: BF800000
	s_nop 0                                                    // 00000000B9C4: BF800000
	s_nop 0                                                    // 00000000B9C8: BF800000
	s_nop 0                                                    // 00000000B9CC: BF800000
	s_nop 0                                                    // 00000000B9D0: BF800000
	s_nop 0                                                    // 00000000B9D4: BF800000
	s_nop 0                                                    // 00000000B9D8: BF800000
	s_nop 0                                                    // 00000000B9DC: BF800000
	s_nop 0                                                    // 00000000B9E0: BF800000
	s_nop 0                                                    // 00000000B9E4: BF800000
	s_nop 0                                                    // 00000000B9E8: BF800000
	s_nop 0                                                    // 00000000B9EC: BF800000
	s_nop 0                                                    // 00000000B9F0: BF800000
	s_nop 0                                                    // 00000000B9F4: BF800000
	s_nop 0                                                    // 00000000B9F8: BF800000
	s_nop 0                                                    // 00000000B9FC: BF800000

000000000000ba00 <mfma_f32_32x32x64_bf8_fp6>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000BA00: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000BA08: C0060080 00000010
	v_lshlrev_b32_e32 v1, 5, v0                                // 00000000BA10: 24020085
	v_lshlrev_b32_e32 v30, 6, v0                               // 00000000BA14: 243C0086
	v_mul_u32_u24_e32 v0, 6, v0                                // 00000000BA18: 10000086
	v_lshlrev_b32_e32 v31, 2, v0                               // 00000000BA1C: 243E0082
	s_waitcnt lgkmcnt(0)                                       // 00000000BA20: BF8CC07F
	global_load_dwordx4 v[20:23], v1, s[6:7] offset:16         // 00000000BA24: DC5C8010 14060001
	global_load_dwordx4 v[16:19], v1, s[6:7]                   // 00000000BA2C: DC5C8000 10060001
	global_load_dwordx2 v[28:29], v31, s[2:3] offset:16        // 00000000BA34: DC548010 1C02001F
	global_load_dwordx4 v[24:27], v31, s[2:3]                  // 00000000BA3C: DC5C8000 1802001F
	global_load_dwordx4 v[12:15], v30, s[6:7] offset:2096      // 00000000BA44: DC5C8830 0C06001E
	global_load_dwordx4 v[8:11], v30, s[6:7] offset:2080       // 00000000BA4C: DC5C8820 0806001E
	global_load_dwordx4 v[4:7], v30, s[6:7] offset:2064        // 00000000BA54: DC5C8810 0406001E
	global_load_dwordx4 v[0:3], v30, s[6:7] offset:2048        // 00000000BA5C: DC5C8800 0006001E
	s_waitcnt vmcnt(0)                                         // 00000000BA64: BF8C0F70
	v_mfma_f32_32x32x64_f8f6f4 v[0:15], v[16:23], v[24:29], v[0:15] cbsz:1 blgp:2// 00000000BA68: D3AE0100 44023110
	global_store_dwordx4 v30, v[12:15], s[4:5] offset:48       // 00000000BA70: DC7C8030 00040C1E
	global_store_dwordx4 v30, v[8:11], s[4:5] offset:32        // 00000000BA78: DC7C8020 0004081E
	global_store_dwordx4 v30, v[4:7], s[4:5] offset:16         // 00000000BA80: DC7C8010 0004041E
	global_store_dwordx4 v30, v[0:3], s[4:5]                   // 00000000BA88: DC7C8000 0004001E
	s_endpgm                                                   // 00000000BA90: BF810000
	s_nop 0                                                    // 00000000BA94: BF800000
	s_nop 0                                                    // 00000000BA98: BF800000
	s_nop 0                                                    // 00000000BA9C: BF800000
	s_nop 0                                                    // 00000000BAA0: BF800000
	s_nop 0                                                    // 00000000BAA4: BF800000
	s_nop 0                                                    // 00000000BAA8: BF800000
	s_nop 0                                                    // 00000000BAAC: BF800000
	s_nop 0                                                    // 00000000BAB0: BF800000
	s_nop 0                                                    // 00000000BAB4: BF800000
	s_nop 0                                                    // 00000000BAB8: BF800000
	s_nop 0                                                    // 00000000BABC: BF800000
	s_nop 0                                                    // 00000000BAC0: BF800000
	s_nop 0                                                    // 00000000BAC4: BF800000
	s_nop 0                                                    // 00000000BAC8: BF800000
	s_nop 0                                                    // 00000000BACC: BF800000
	s_nop 0                                                    // 00000000BAD0: BF800000
	s_nop 0                                                    // 00000000BAD4: BF800000
	s_nop 0                                                    // 00000000BAD8: BF800000
	s_nop 0                                                    // 00000000BADC: BF800000
	s_nop 0                                                    // 00000000BAE0: BF800000
	s_nop 0                                                    // 00000000BAE4: BF800000
	s_nop 0                                                    // 00000000BAE8: BF800000
	s_nop 0                                                    // 00000000BAEC: BF800000
	s_nop 0                                                    // 00000000BAF0: BF800000
	s_nop 0                                                    // 00000000BAF4: BF800000
	s_nop 0                                                    // 00000000BAF8: BF800000
	s_nop 0                                                    // 00000000BAFC: BF800000

000000000000bb00 <mfma_f32_16x16x128_bf6_fp4>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000BB00: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000BB08: C0060080 00000010
	v_mul_u32_u24_e32 v1, 6, v0                                // 00000000BB10: 10020086
	v_lshlrev_b32_e32 v1, 2, v1                                // 00000000BB14: 24020282
	v_lshlrev_b32_e32 v0, 4, v0                                // 00000000BB18: 24000084
	s_waitcnt lgkmcnt(0)                                       // 00000000BB1C: BF8CC07F
	global_load_dwordx2 v[6:7], v1, s[6:7] offset:16           // 00000000BB20: DC548010 06060001
	global_load_dwordx4 v[2:5], v1, s[6:7]                     // 00000000BB28: DC5C8000 02060001
	global_load_dwordx4 v[8:11], v0, s[2:3]                    // 00000000BB30: DC5C8000 08020000
	global_load_dwordx4 v[12:15], v0, s[6:7] offset:1536       // 00000000BB38: DC5C8600 0C060000
	s_waitcnt vmcnt(0)                                         // 00000000BB40: BF8C0F70
	v_mfma_f32_16x16x128_f8f6f4 v[12:15], v[2:7], v[8:11], v[12:15] cbsz:3 blgp:4// 00000000BB44: D3AD030C 84321102
	global_store_dwordx4 v0, v[12:15], s[4:5]                  // 00000000BB4C: DC7C8000 00040C00
	s_endpgm                                                   // 00000000BB54: BF810000
	s_nop 0                                                    // 00000000BB58: BF800000
	s_nop 0                                                    // 00000000BB5C: BF800000
	s_nop 0                                                    // 00000000BB60: BF800000
	s_nop 0                                                    // 00000000BB64: BF800000
	s_nop 0                                                    // 00000000BB68: BF800000
	s_nop 0                                                    // 00000000BB6C: BF800000
	s_nop 0                                                    // 00000000BB70: BF800000
	s_nop 0                                                    // 00000000BB74: BF800000
	s_nop 0                                                    // 00000000BB78: BF800000
	s_nop 0                                                    // 00000000BB7C: BF800000
	s_nop 0                                                    // 00000000BB80: BF800000
	s_nop 0                                                    // 00000000BB84: BF800000
	s_nop 0                                                    // 00000000BB88: BF800000
	s_nop 0                                                    // 00000000BB8C: BF800000
	s_nop 0                                                    // 00000000BB90: BF800000
	s_nop 0                                                    // 00000000BB94: BF800000
	s_nop 0                                                    // 00000000BB98: BF800000
	s_nop 0                                                    // 00000000BB9C: BF800000
	s_nop 0                                                    // 00000000BBA0: BF800000
	s_nop 0                                                    // 00000000BBA4: BF800000
	s_nop 0                                                    // 00000000BBA8: BF800000
	s_nop 0                                                    // 00000000BBAC: BF800000
	s_nop 0                                                    // 00000000BBB0: BF800000
	s_nop 0                                                    // 00000000BBB4: BF800000
	s_nop 0                                                    // 00000000BBB8: BF800000
	s_nop 0                                                    // 00000000BBBC: BF800000
	s_nop 0                                                    // 00000000BBC0: BF800000
	s_nop 0                                                    // 00000000BBC4: BF800000
	s_nop 0                                                    // 00000000BBC8: BF800000
	s_nop 0                                                    // 00000000BBCC: BF800000
	s_nop 0                                                    // 00000000BBD0: BF800000
	s_nop 0                                                    // 00000000BBD4: BF800000
	s_nop 0                                                    // 00000000BBD8: BF800000
	s_nop 0                                                    // 00000000BBDC: BF800000
	s_nop 0                                                    // 00000000BBE0: BF800000
	s_nop 0                                                    // 00000000BBE4: BF800000
	s_nop 0                                                    // 00000000BBE8: BF800000
	s_nop 0                                                    // 00000000BBEC: BF800000
	s_nop 0                                                    // 00000000BBF0: BF800000
	s_nop 0                                                    // 00000000BBF4: BF800000
	s_nop 0                                                    // 00000000BBF8: BF800000
	s_nop 0                                                    // 00000000BBFC: BF800000

000000000000bc00 <mfma_f32_32x32x64_fp4_fp4>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000BC00: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000BC08: C0060080 00000010
	v_lshlrev_b32_e32 v24, 4, v0                               // 00000000BC10: 24300084
	v_lshlrev_b32_e32 v25, 6, v0                               // 00000000BC14: 24320086
	s_waitcnt lgkmcnt(0)                                       // 00000000BC18: BF8CC07F
	global_load_dwordx4 v[16:19], v24, s[6:7]                  // 00000000BC1C: DC5C8000 10060018
	global_load_dwordx4 v[20:23], v24, s[2:3]                  // 00000000BC24: DC5C8000 14020018
	global_load_dwordx4 v[12:15], v25, s[6:7] offset:1072      // 00000000BC2C: DC5C8430 0C060019
	global_load_dwordx4 v[8:11], v25, s[6:7] offset:1056       // 00000000BC34: DC5C8420 08060019
	global_load_dwordx4 v[4:7], v25, s[6:7] offset:1040        // 00000000BC3C: DC5C8410 04060019
	global_load_dwordx4 v[0:3], v25, s[6:7] offset:1024        // 00000000BC44: DC5C8400 00060019
	s_waitcnt vmcnt(0)                                         // 00000000BC4C: BF8C0F70
	v_mfma_f32_32x32x64_f8f6f4 v[0:15], v[16:19], v[20:23], v[0:15] cbsz:4 blgp:4// 00000000BC50: D3AE0400 84022910
	global_store_dwordx4 v25, v[12:15], s[4:5] offset:48       // 00000000BC58: DC7C8030 00040C19
	global_store_dwordx4 v25, v[8:11], s[4:5] offset:32        // 00000000BC60: DC7C8020 00040819
	global_store_dwordx4 v25, v[4:7], s[4:5] offset:16         // 00000000BC68: DC7C8010 00040419
	global_store_dwordx4 v25, v[0:3], s[4:5]                   // 00000000BC70: DC7C8000 00040019
	s_endpgm                                                   // 00000000BC78: BF810000
	s_nop 0                                                    // 00000000BC7C: BF800000
	s_nop 0                                                    // 00000000BC80: BF800000
	s_nop 0                                                    // 00000000BC84: BF800000
	s_nop 0                                                    // 00000000BC88: BF800000
	s_nop 0                                                    // 00000000BC8C: BF800000
	s_nop 0                                                    // 00000000BC90: BF800000
	s_nop 0                                                    // 00000000BC94: BF800000
	s_nop 0                                                    // 00000000BC98: BF800000
	s_nop 0                                                    // 00000000BC9C: BF800000
	s_nop 0                                                    // 00000000BCA0: BF800000
	s_nop 0                                                    // 00000000BCA4: BF800000
	s_nop 0                                                    // 00000000BCA8: BF800000
	s_nop 0                                                    // 00000000BCAC: BF800000
	s_nop 0                                                    // 00000000BCB0: BF800000
	s_nop 0                                                    // 00000000BCB4: BF800000
	s_nop 0                                                    // 00000000BCB8: BF800000
	s_nop 0                                                    // 00000000BCBC: BF800000
	s_nop 0                                                    // 00000000BCC0: BF800000
	s_nop 0                                                    // 00000000BCC4: BF800000
	s_nop 0                                                    // 00000000BCC8: BF800000
	s_nop 0                                                    // 00000000BCCC: BF800000
	s_nop 0                                                    // 00000000BCD0: BF800000
	s_nop 0                                                    // 00000000BCD4: BF800000
	s_nop 0                                                    // 00000000BCD8: BF800000
	s_nop 0                                                    // 00000000BCDC: BF800000
	s_nop 0                                                    // 00000000BCE0: BF800000
	s_nop 0                                                    // 00000000BCE4: BF800000
	s_nop 0                                                    // 00000000BCE8: BF800000
	s_nop 0                                                    // 00000000BCEC: BF800000
	s_nop 0                                                    // 00000000BCF0: BF800000
	s_nop 0                                                    // 00000000BCF4: BF800000
	s_nop 0                                                    // 00000000BCF8: BF800000
	s_nop 0                                                    // 00000000BCFC: BF800000

000000000000bd00 <smfmac_f32_16x16x32_f16>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000BD00: C00A0100 00000000
	v_lshlrev_b32_e32 v10, 3, v0                               // 00000000BD08: 24140083
	s_load_dwordx2 s[0:1], s[0:1], 0x10                        // 00000000BD0C: C0060000 00000010
	v_mov_b32_e32 v11, 0                                       // 00000000BD14: 7E160280
	v_mul_hi_i32_i24_e32 v1, -12, v0                           // 00000000BD18: 0E0200CC
	s_waitcnt lgkmcnt(0)                                       // 00000000BD1C: BF8CC07F
	global_load_dwordx2 v[12:13], v10, s[6:7]                  // 00000000BD20: DC548000 0C06000A
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[10:11]                 // 00000000BD28: D2080002 04290006
	v_lshl_add_u64 v[2:3], v[2:3], 0, v[10:11]                 // 00000000BD30: D2080002 04290102
	v_lshlrev_b32_e32 v10, 4, v0                               // 00000000BD38: 24140084
	v_lshl_add_u64 v[6:7], s[0:1], 0, v[10:11]                 // 00000000BD3C: D2080006 04290000
	v_mul_i32_i24_e32 v0, -12, v0                              // 00000000BD44: 0C0000CC
	global_load_dwordx4 v[2:5], v[2:3], off offset:512         // 00000000BD48: DC5C8200 027F0002
	v_lshl_add_u64 v[0:1], v[6:7], 0, v[0:1]                   // 00000000BD50: D2080000 04010106
	global_load_dwordx4 v[6:9], v10, s[0:1]                    // 00000000BD58: DC5C8000 0600000A
	global_load_dword v11, v[0:1], off offset:1024             // 00000000BD60: DC508400 0B7F0000
	s_waitcnt vmcnt(0)                                         // 00000000BD68: BF8C0F70
	v_smfmac_f32_16x16x32_f16 v[2:5], v[12:13], v[6:9], v11 abid:1// 00000000BD6C: D3E20802 042E0D0C
	s_nop 7                                                    // 00000000BD74: BF800007
	global_store_dwordx4 v10, v[2:5], s[4:5]                   // 00000000BD78: DC7C8000 0004020A
	s_endpgm                                                   // 00000000BD80: BF810000
	s_nop 0                                                    // 00000000BD84: BF800000
	s_nop 0                                                    // 00000000BD88: BF800000
	s_nop 0                                                    // 00000000BD8C: BF800000
	s_nop 0                                                    // 00000000BD90: BF800000
	s_nop 0                                                    // 00000000BD94: BF800000
	s_nop 0                                                    // 00000000BD98: BF800000
	s_nop 0                                                    // 00000000BD9C: BF800000
	s_nop 0                                                    // 00000000BDA0: BF800000
	s_nop 0                                                    // 00000000BDA4: BF800000
	s_nop 0                                                    // 00000000BDA8: BF800000
	s_nop 0                                                    // 00000000BDAC: BF800000
	s_nop 0                                                    // 00000000BDB0: BF800000
	s_nop 0                                                    // 00000000BDB4: BF800000
	s_nop 0                                                    // 00000000BDB8: BF800000
	s_nop 0                                                    // 00000000BDBC: BF800000
	s_nop 0                                                    // 00000000BDC0: BF800000
	s_nop 0                                                    // 00000000BDC4: BF800000
	s_nop 0                                                    // 00000000BDC8: BF800000
	s_nop 0                                                    // 00000000BDCC: BF800000
	s_nop 0                                                    // 00000000BDD0: BF800000
	s_nop 0                                                    // 00000000BDD4: BF800000
	s_nop 0                                                    // 00000000BDD8: BF800000
	s_nop 0                                                    // 00000000BDDC: BF800000
	s_nop 0                                                    // 00000000BDE0: BF800000
	s_nop 0                                                    // 00000000BDE4: BF800000
	s_nop 0                                                    // 00000000BDE8: BF800000
	s_nop 0                                                    // 00000000BDEC: BF800000
	s_nop 0                                                    // 00000000BDF0: BF800000
	s_nop 0                                                    // 00000000BDF4: BF800000
	s_nop 0                                                    // 00000000BDF8: BF800000
	s_nop 0                                                    // 00000000BDFC: BF800000

000000000000be00 <smfmac_f32_32x32x16_bf16>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000BE00: C00A0100 00000000
	v_lshlrev_b32_e32 v22, 3, v0                               // 00000000BE08: 242C0083
	s_load_dwordx2 s[0:1], s[0:1], 0x10                        // 00000000BE0C: C0060000 00000010
	v_mov_b32_e32 v23, 0                                       // 00000000BE14: 7E2E0280
	v_mul_hi_i32_i24_e32 v21, -12, v0                          // 00000000BE18: 0E2A00CC
	s_waitcnt lgkmcnt(0)                                       // 00000000BE1C: BF8CC07F
	global_load_dwordx2 v[24:25], v22, s[6:7]                  // 00000000BE20: DC548000 18060016
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[22:23]                 // 00000000BE28: D2080002 04590006
	v_lshlrev_b32_e32 v22, 4, v0                               // 00000000BE30: 242C0084
	v_mad_u64_u32 v[18:19], s[2:3], v0, 56, v[2:3]             // 00000000BE34: D1E80212 04097100
	global_load_dwordx4 v[14:17], v[18:19], off offset:560     // 00000000BE3C: DC5C8230 0E7F0012
	global_load_dwordx4 v[10:13], v[18:19], off offset:544     // 00000000BE44: DC5C8220 0A7F0012
	global_load_dwordx4 v[6:9], v[18:19], off offset:528       // 00000000BE4C: DC5C8210 067F0012
	global_load_dwordx4 v[2:5], v[18:19], off offset:512       // 00000000BE54: DC5C8200 027F0012
	v_lshl_add_u64 v[18:19], s[0:1], 0, v[22:23]               // 00000000BE5C: D2080012 04590000
	v_mul_i32_i24_e32 v20, -12, v0                             // 00000000BE64: 0C2800CC
	v_lshl_add_u64 v[26:27], v[18:19], 0, v[20:21]             // 00000000BE68: D208001A 04510112
	global_load_dwordx4 v[18:21], v22, s[0:1]                  // 00000000BE70: DC5C8000 12000016
	global_load_dword v1, v[26:27], off offset:1024            // 00000000BE78: DC508400 017F001A
	v_lshlrev_b32_e32 v0, 6, v0                                // 00000000BE80: 24000086
	s_waitcnt vmcnt(0)                                         // 00000000BE84: BF8C0F70
	v_smfmac_f32_32x32x16_bf16 v[2:17], v[24:25], v[18:21], v1 // 00000000BE88: D3E80002 04062518
	s_nop 11                                                   // 00000000BE90: BF80000B
	global_store_dwordx4 v0, v[10:13], s[4:5] offset:32        // 00000000BE94: DC7C8020 00040A00
	global_store_dwordx4 v0, v[14:17], s[4:5] offset:48        // 00000000BE9C: DC7C8030 00040E00
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 00000000BEA4: DC7C8000 00040200
	global_store_dwordx4 v0, v[6:9], s[4:5] offset:16          // 00000000BEAC: DC7C8010 00040600
	s_endpgm                                                   // 00000000BEB4: BF810000
	s_nop 0                                                    // 00000000BEB8: BF800000
	s_nop 0                                                    // 00000000BEBC: BF800000
	s_nop 0                                                    // 00000000BEC0: BF800000
	s_nop 0                                                    // 00000000BEC4: BF800000
	s_nop 0                                                    // 00000000BEC8: BF800000
	s_nop 0                                                    // 00000000BECC: BF800000
	s_nop 0                                                    // 00000000BED0: BF800000
	s_nop 0                                                    // 00000000BED4: BF800000
	s_nop 0                                                    // 00000000BED8: BF800000
	s_nop 0                                                    // 00000000BEDC: BF800000
	s_nop 0                                                    // 00000000BEE0: BF800000
	s_nop 0                                                    // 00000000BEE4: BF800000
	s_nop 0                                                    // 00000000BEE8: BF800000
	s_nop 0                                                    // 00000000BEEC: BF800000
	s_nop 0                                                    // 00000000BEF0: BF800000
	s_nop 0                                                    // 00000000BEF4: BF800000
	s_nop 0                                                    // 00000000BEF8: BF800000
	s_nop 0                                                    // 00000000BEFC: BF800000

000000000000bf00 <smfmac_i32_16x16x64_i8>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000BF00: C00A0100 00000000
	v_lshlrev_b32_e32 v10, 3, v0                               // 00000000BF08: 24140083
	s_load_dwordx2 s[0:1], s[0:1], 0x10                        // 00000000BF0C: C0060000 00000010
	v_mov_b32_e32 v11, 0                                       // 00000000BF14: 7E160280
	v_mul_hi_i32_i24_e32 v1, -12, v0                           // 00000000BF18: 0E0200CC
	s_waitcnt lgkmcnt(0)                                       // 00000000BF1C: BF8CC07F
	global_load_dwordx2 v[12:13], v10, s[6:7]                  // 00000000BF20: DC548000 0C06000A
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[10:11]                 // 00000000BF28: D2080002 04290006
	v_lshl_add_u64 v[2:3], v[2:3], 0, v[10:11]                 // 00000000BF30: D2080002 04290102
	v_lshlrev_b32_e32 v10, 4, v0                               // 00000000BF38: 24140084
	v_lshl_add_u64 v[6:7], s[0:1], 0, v[10:11]                 // 00000000BF3C: D2080006 04290000
	v_mul_i32_i24_e32 v0, -12, v0                              // 00000000BF44: 0C0000CC
	global_load_dwordx4 v[2:5], v[2:3], off offset:512         // 00000000BF48: DC5C8200 027F0002
	v_lshl_add_u64 v[0:1], v[6:7], 0, v[0:1]                   // 00000000BF50: D2080000 04010106
	global_load_dwordx4 v[6:9], v10, s[0:1]                    // 00000000BF58: DC5C8000 0600000A
	global_load_dword v11, v[0:1], off offset:1024             // 00000000BF60: DC508400 0B7F0000
	s_waitcnt vmcnt(0)                                         // 00000000BF68: BF8C0F70
	v_smfmac_i32_16x16x64_i8 v[2:5], v[12:13], v[6:9], v11 abid:1// 00000000BF6C: D3EA0802 042E0D0C
	s_nop 7                                                    // 00000000BF74: BF800007
	global_store_dwordx4 v10, v[2:5], s[4:5]                   // 00000000BF78: DC7C8000 0004020A
	s_endpgm                                                   // 00000000BF80: BF810000
	s_nop 0                                                    // 00000000BF84: BF800000
	s_nop 0                                                    // 00000000BF88: BF800000
	s_nop 0                                                    // 00000000BF8C: BF800000
	s_nop 0                                                    // 00000000BF90: BF800000
	s_nop 0                                                    // 00000000BF94: BF800000
	s_nop 0                                                    // 00000000BF98: BF800000
	s_nop 0                                                    // 00000000BF9C: BF800000
	s_nop 0                                                    // 00000000BFA0: BF800000
	s_nop 0                                                    // 00000000BFA4: BF800000
	s_nop 0                                                    // 00000000BFA8: BF800000
	s_nop 0                                                    // 00000000BFAC: BF800000
	s_nop 0                                                    // 00000000BFB0: BF800000
	s_nop 0                                                    // 00000000BFB4: BF800000
	s_nop 0                                                    // 00000000BFB8: BF800000
	s_nop 0                                                    // 00000000BFBC: BF800000
	s_nop 0                                                    // 00000000BFC0: BF800000
	s_nop 0                                                    // 00000000BFC4: BF800000
	s_nop 0                                                    // 00000000BFC8: BF800000
	s_nop 0                                                    // 00000000BFCC: BF800000
	s_nop 0                                                    // 00000000BFD0: BF800000
	s_nop 0                                                    // 00000000BFD4: BF800000
	s_nop 0                                                    // 00000000BFD8: BF800000
	s_nop 0                                                    // 00000000BFDC: BF800000
	s_nop 0                                                    // 00000000BFE0: BF800000
	s_nop 0                                                    // 00000000BFE4: BF800000
	s_nop 0                                                    // 00000000BFE8: BF800000
	s_nop 0                                                    // 00000000BFEC: BF800000
	s_nop 0                                                    // 00000000BFF0: BF800000
	s_nop 0                                                    // 00000000BFF4: BF800000
	s_nop 0                                                    // 00000000BFF8: BF800000
	s_nop 0                                                    // 00000000BFFC: BF800000

000000000000c000 <smfmac_f32_16x16x64_f16>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000C000: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000C008: C0060080 00000010
	v_lshlrev_b32_e32 v16, 5, v0                               // 00000000C010: 24200085
	v_mov_b32_e32 v17, 0                                       // 00000000C014: 7E220280
	v_lshlrev_b32_e32 v20, 4, v0                               // 00000000C018: 24280084
	v_mul_hi_i32_i24_e32 v1, 0xffffffe4, v0                    // 00000000C01C: 0E0200FF FFFFFFE4
	s_waitcnt lgkmcnt(0)                                       // 00000000C024: BF8CC07F
	v_lshl_add_u64 v[2:3], s[2:3], 0, v[16:17]                 // 00000000C028: D2080002 04410002
	v_mul_i32_i24_e32 v0, 0xffffffe4, v0                       // 00000000C030: 0C0000FF FFFFFFE4
	global_load_dwordx4 v[8:11], v20, s[6:7]                   // 00000000C038: DC5C8000 08060014
	global_load_dwordx4 v[12:15], v20, s[6:7] offset:1024      // 00000000C040: DC5C8400 0C060014
	global_load_dwordx4 v[4:7], v16, s[2:3] offset:16          // 00000000C048: DC5C8010 04020010
	v_lshl_add_u64 v[18:19], v[2:3], 0, v[0:1]                 // 00000000C050: D2080012 04010102
	global_load_dwordx4 v[0:3], v16, s[2:3]                    // 00000000C058: DC5C8000 00020010
	global_load_dword v17, v[18:19], off offset:2048           // 00000000C060: DC508800 117F0012
	s_waitcnt vmcnt(0)                                         // 00000000C068: BF8C0F70
	v_smfmac_f32_16x16x64_f16 v[12:15], v[8:11], v[0:7], v17   // 00000000C06C: D3DA000C 04460108
	s_nop 7                                                    // 00000000C074: BF800007
	global_store_dwordx4 v20, v[12:15], s[4:5]                 // 00000000C078: DC7C8000 00040C14
	s_endpgm                                                   // 00000000C080: BF810000
	s_nop 0                                                    // 00000000C084: BF800000
	s_nop 0                                                    // 00000000C088: BF800000
	s_nop 0                                                    // 00000000C08C: BF800000
	s_nop 0                                                    // 00000000C090: BF800000
	s_nop 0                                                    // 00000000C094: BF800000
	s_nop 0                                                    // 00000000C098: BF800000
	s_nop 0                                                    // 00000000C09C: BF800000
	s_nop 0                                                    // 00000000C0A0: BF800000
	s_nop 0                                                    // 00000000C0A4: BF800000
	s_nop 0                                                    // 00000000C0A8: BF800000
	s_nop 0                                                    // 00000000C0AC: BF800000
	s_nop 0                                                    // 00000000C0B0: BF800000
	s_nop 0                                                    // 00000000C0B4: BF800000
	s_nop 0                                                    // 00000000C0B8: BF800000
	s_nop 0                                                    // 00000000C0BC: BF800000
	s_nop 0                                                    // 00000000C0C0: BF800000
	s_nop 0                                                    // 00000000C0C4: BF800000
	s_nop 0                                                    // 00000000C0C8: BF800000
	s_nop 0                                                    // 00000000C0CC: BF800000
	s_nop 0                                                    // 00000000C0D0: BF800000
	s_nop 0                                                    // 00000000C0D4: BF800000
	s_nop 0                                                    // 00000000C0D8: BF800000
	s_nop 0                                                    // 00000000C0DC: BF800000
	s_nop 0                                                    // 00000000C0E0: BF800000
	s_nop 0                                                    // 00000000C0E4: BF800000
	s_nop 0                                                    // 00000000C0E8: BF800000
	s_nop 0                                                    // 00000000C0EC: BF800000
	s_nop 0                                                    // 00000000C0F0: BF800000
	s_nop 0                                                    // 00000000C0F4: BF800000
	s_nop 0                                                    // 00000000C0F8: BF800000
	s_nop 0                                                    // 00000000C0FC: BF800000

000000000000c100 <smfmac_f32_16x16x128_fp8_fp8>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000C100: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000C108: C0060080 00000010
	v_lshlrev_b32_e32 v16, 5, v0                               // 00000000C110: 24200085
	v_mov_b32_e32 v17, 0                                       // 00000000C114: 7E220280
	v_lshlrev_b32_e32 v20, 4, v0                               // 00000000C118: 24280084
	v_mul_hi_i32_i24_e32 v1, 0xffffffe4, v0                    // 00000000C11C: 0E0200FF FFFFFFE4
	s_waitcnt lgkmcnt(0)                                       // 00000000C124: BF8CC07F
	v_lshl_add_u64 v[2:3], s[2:3], 0, v[16:17]                 // 00000000C128: D2080002 04410002
	v_mul_i32_i24_e32 v0, 0xffffffe4, v0                       // 00000000C130: 0C0000FF FFFFFFE4
	global_load_dwordx4 v[8:11], v20, s[6:7]                   // 00000000C138: DC5C8000 08060014
	global_load_dwordx4 v[12:15], v20, s[6:7] offset:1024      // 00000000C140: DC5C8400 0C060014
	global_load_dwordx4 v[4:7], v16, s[2:3] offset:16          // 00000000C148: DC5C8010 04020010
	v_lshl_add_u64 v[18:19], v[2:3], 0, v[0:1]                 // 00000000C150: D2080012 04010102
	global_load_dwordx4 v[0:3], v16, s[2:3]                    // 00000000C158: DC5C8000 00020010
	global_load_dword v17, v[18:19], off offset:2048           // 00000000C160: DC508800 117F0012
	s_waitcnt vmcnt(0)                                         // 00000000C168: BF8C0F70
	v_smfmac_f32_16x16x128_fp8_fp8 v[12:15], v[8:11], v[0:7], v17// 00000000C16C: D3C3000C 04460108
	s_nop 7                                                    // 00000000C174: BF800007
	global_store_dwordx4 v20, v[12:15], s[4:5]                 // 00000000C178: DC7C8000 00040C14
	s_endpgm                                                   // 00000000C180: BF810000
	s_nop 0                                                    // 00000000C184: BF800000
	s_nop 0                                                    // 00000000C188: BF800000
	s_nop 0                                                    // 00000000C18C: BF800000
	s_nop 0                                                    // 00000000C190: BF800000
	s_nop 0                                                    // 00000000C194: BF800000
	s_nop 0                                                    // 00000000C198: BF800000
	s_nop 0                                                    // 00000000C19C: BF800000
	s_nop 0                                                    // 00000000C1A0: BF800000
	s_nop 0                                                    // 00000000C1A4: BF800000
	s_nop 0                                                    // 00000000C1A8: BF800000
	s_nop 0                                                    // 00000000C1AC: BF800000
	s_nop 0                                                    // 00000000C1B0: BF800000
	s_nop 0                                                    // 00000000C1B4: BF800000
	s_nop 0                                                    // 00000000C1B8: BF800000
	s_nop 0                                                    // 00000000C1BC: BF800000
	s_nop 0                                                    // 00000000C1C0: BF800000
	s_nop 0                                                    // 00000000C1C4: BF800000
	s_nop 0                                                    // 00000000C1C8: BF800000
	s_nop 0                                                    // 00000000C1CC: BF800000
	s_nop 0                                                    // 00000000C1D0: BF800000
	s_nop 0                                                    // 00000000C1D4: BF800000
	s_nop 0                                                    // 00000000C1D8: BF800000
	s_nop 0                                                    // 00000000C1DC: BF800000
	s_nop 0                                                    // 00000000C1E0: BF800000
	s_nop 0                                                    // 00000000C1E4: BF800000
	s_nop 0                                                    // 00000000C1E8: BF800000
	s_nop 0                                                    // 00000000C1EC: BF800000
	s_nop 0                                                    // 00000000C1F0: BF800000
	s_nop 0                                                    // 00000000C1F4: BF800000
	s_nop 0                                                    // 00000000C1F8: BF800000
	s_nop 0                                                    // 00000000C1FC: BF800000

000000000000c200 <mfma_f32_16x16x4_4b_f16_mods>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000C200: C00A0100 00000000
	v_lshlrev_b32_e32 v18, 3, v0                               // 00000000C208: 24240083
	v_mov_b32_e32 v19, 0                                       // 00000000C20C: 7E260280
	s_load_dwordx2 s[0:1], s[0:1], 0x10                        // 00000000C210: C0060000 00000010
	s_waitcnt lgkmcnt(0)                                       // 00000000C218: BF8CC07F
	global_load_dwordx2 v[20:21], v18, s[6:7]                  // 00000000C21C: DC548000 14060012
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[18:19]                 // 00000000C224: D2080002 04490006
	v_mad_u64_u32 v[22:23], s[2:3], v0, 56, v[2:3]             // 00000000C22C: D1E80216 04097100
	global_load_dwordx4 v[14:17], v[22:23], off offset:560     // 00000000C234: DC5C8230 0E7F0016
	global_load_dwordx4 v[10:13], v[22:23], off offset:544     // 00000000C23C: DC5C8220 0A7F0016
	global_load_dwordx2 v[24:25], v18, s[0:1]                  // 00000000C244: DC548000 18000012
	global_load_dwordx4 v[6:9], v[22:23], off offset:528       // 00000000C24C: DC5C8210 067F0016
	global_load_dwordx4 v[2:5], v[22:23], off offset:512       // 00000000C254: DC5C8200 027F0016
	v_lshlrev_b32_e32 v0, 6, v0                                // 00000000C25C: 24000086
	s_waitcnt vmcnt(0)                                         // 00000000C260: BF8C0F70
	v_mfma_f32_16x16x4_4b_f16 v[2:17], v[20:21], v[24:25], v[2:17] cbsz:1 abid:1 blgp:3// 00000000C264: D3C90902 640A3114
	s_nop 11                                                   // 00000000C26C: BF80000B
	global_store_dwordx4 v0, v[10:13], s[4:5] offset:32        // 00000000C270: DC7C8020 00040A00
	global_store_dwordx4 v0, v[14:17], s[4:5] offset:48        // 00000000C278: DC7C8030 00040E00
	global_store_dwordx4 v0, v[2:5], s[4:5]                    // 00000000C280: DC7C8000 00040200
	global_store_dwordx4 v0, v[6:9], s[4:5] offset:16          // 00000000C288: DC7C8010 00040600
	s_endpgm                                                   // 00000000C290: BF810000
	s_nop 0                                                    // 00000000C294: BF800000
	s_nop 0                                                    // 00000000C298: BF800000
	s_nop 0                                                    // 00000000C29C: BF800000
	s_nop 0                                                    // 00000000C2A0: BF800000
	s_nop 0                                                    // 00000000C2A4: BF800000
	s_nop 0                                                    // 00000000C2A8: BF800000
	s_nop 0                                                    // 00000000C2AC: BF800000
	s_nop 0                                                    // 00000000C2B0: BF800000
	s_nop 0                                                    // 00000000C2B4: BF800000
	s_nop 0                                                    // 00000000C2B8: BF800000
	s_nop 0                                                    // 00000000C2BC: BF800000
	s_nop 0                                                    // 00000000C2C0: BF800000
	s_nop 0                                                    // 00000000C2C4: BF800000
	s_nop 0                                                    // 00000000C2C8: BF800000
	s_nop 0                                                    // 00000000C2CC: BF800000
	s_nop 0                                                    // 00000000C2D0: BF800000
	s_nop 0                                                    // 00000000C2D4: BF800000
	s_nop 0                                                    // 00000000C2D8: BF800000
	s_nop 0                                                    // 00000000C2DC: BF800000
	s_nop 0                                                    // 00000000C2E0: BF800000
	s_nop 0                                                    // 00000000C2E4: BF800000
	s_nop 0                                                    // 00000000C2E8: BF800000
	s_nop 0                                                    // 00000000C2EC: BF800000
	s_nop 0                                                    // 00000000C2F0: BF800000
	s_nop 0                                                    // 00000000C2F4: BF800000
	s_nop 0                                                    // 00000000C2F8: BF800000
	s_nop 0                                                    // 00000000C2FC: BF800000

000000000000c300 <mfma_chain>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000C300: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000C308: C0060080 00000010
	v_lshlrev_b32_e32 v8, 3, v0                                // 00000000C310: 24100083
	v_lshlrev_b32_e32 v9, 4, v0                                // 00000000C314: 24120084
	s_waitcnt lgkmcnt(0)                                       // 00000000C318: BF8CC07F
	global_load_dwordx2 v[4:5], v8, s[6:7]                     // 00000000C31C: DC548000 04060008
	global_load_dwordx4 v[0:3], v9, s[6:7] offset:512          // 00000000C324: DC5C8200 00060009
	global_load_dwordx2 v[6:7], v8, s[2:3]                     // 00000000C32C: DC548000 06020008
	s_waitcnt vmcnt(0)                                         // 00000000C334: BF8C0F70
	v_mfma_f32_16x16x16_f16 v[0:3], v[4:5], v[6:7], v[0:3]     // 00000000C338: D3CD0000 04020D04
	v_mfma_f32_16x16x16_f16 v[0:3], v[4:5], v[6:7], v[0:3]     // 00000000C340: D3CD0000 04020D04
	s_nop 7                                                    // 00000000C348: BF800007
	global_store_dwordx4 v9, v[0:3], s[4:5]                    // 00000000C34C: DC7C8000 00040009
	s_endpgm                                                   // 00000000C354: BF810000
	s_nop 0                                                    // 00000000C358: BF800000
	s_nop 0                                                    // 00000000C35C: BF800000
	s_nop 0                                                    // 00000000C360: BF800000
	s_nop 0                                                    // 00000000C364: BF800000
	s_nop 0                                                    // 00000000C368: BF800000
	s_nop 0                                                    // 00000000C36C: BF800000
	s_nop 0                                                    // 00000000C370: BF800000
	s_nop 0                                                    // 00000000C374: BF800000
	s_nop 0                                                    // 00000000C378: BF800000
	s_nop 0                                                    // 00000000C37C: BF800000
	s_nop 0                                                    // 00000000C380: BF800000
	s_nop 0                                                    // 00000000C384: BF800000
	s_nop 0                                                    // 00000000C388: BF800000
	s_nop 0                                                    // 00000000C38C: BF800000
	s_nop 0                                                    // 00000000C390: BF800000
	s_nop 0                                                    // 00000000C394: BF800000
	s_nop 0                                                    // 00000000C398: BF800000
	s_nop 0                                                    // 00000000C39C: BF800000
	s_nop 0                                                    // 00000000C3A0: BF800000
	s_nop 0                                                    // 00000000C3A4: BF800000
	s_nop 0                                                    // 00000000C3A8: BF800000
	s_nop 0                                                    // 00000000C3AC: BF800000
	s_nop 0                                                    // 00000000C3B0: BF800000
	s_nop 0                                                    // 00000000C3B4: BF800000
	s_nop 0                                                    // 00000000C3B8: BF800000
	s_nop 0                                                    // 00000000C3BC: BF800000
	s_nop 0                                                    // 00000000C3C0: BF800000
	s_nop 0                                                    // 00000000C3C4: BF800000
	s_nop 0                                                    // 00000000C3C8: BF800000
	s_nop 0                                                    // 00000000C3CC: BF800000
	s_nop 0                                                    // 00000000C3D0: BF800000
	s_nop 0                                                    // 00000000C3D4: BF800000
	s_nop 0                                                    // 00000000C3D8: BF800000
	s_nop 0                                                    // 00000000C3DC: BF800000
	s_nop 0                                                    // 00000000C3E0: BF800000
	s_nop 0                                                    // 00000000C3E4: BF800000
	s_nop 0                                                    // 00000000C3E8: BF800000
	s_nop 0                                                    // 00000000C3EC: BF800000
	s_nop 0                                                    // 00000000C3F0: BF800000
	s_nop 0                                                    // 00000000C3F4: BF800000
	s_nop 0                                                    // 00000000C3F8: BF800000
	s_nop 0                                                    // 00000000C3FC: BF800000

000000000000c400 <buffer_loads>:
	s_load_dword s2, s[0:1], 0x18                              // 00000000C400: C0020080 00000018
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000C408: C00A0100 00000000
	s_mov_b32 s3, 0x27000                                      // 00000000C410: BE8300FF 00027000
	v_lshlrev_b32_e32 v1, 2, v0                                // 00000000C418: 24020082
	v_lshlrev_b32_e32 v4, 3, v0                                // 00000000C41C: 24080083
	s_waitcnt lgkmcnt(0)                                       // 00000000C420: BF8CC07F
	s_lshl_b32 s2, s2, 2                                       // 00000000C424: 8E028202
	s_and_b32 s1, s7, 0xffff                                   // 00000000C428: 8601FF07 0000FFFF
	s_mov_b32 s0, s6                                           // 00000000C430: BE800006
	buffer_load_dword v2, v1, s[0:3], 0 offen                  // 00000000C434: E0501000 80000201
	s_and_b32 s5, s5, 0xffff                                   // 00000000C43C: 8605FF05 0000FFFF
	s_movk_i32 s6, 0x1000                                      // 00000000C444: B0061000
	s_mov_b32 s7, s3                                           // 00000000C448: BE870003
	v_lshlrev_b32_e32 v6, 4, v0                                // 00000000C44C: 240C0084
	v_lshlrev_b32_e32 v7, 1, v0                                // 00000000C450: 240E0081
	v_and_b32_e32 v8, 1, v0                                    // 00000000C454: 26100081
	v_add_u32_e32 v9, 0xac0, v1                                // 00000000C458: 681202FF 00000AC0
	v_cmp_eq_u32_e32 vcc, 0, v8                                // 00000000C460: 7D941080
	s_waitcnt vmcnt(0)                                         // 00000000C464: BF8C0F70
	buffer_store_dword v2, v1, s[4:7], 0 offen                 // 00000000C468: E0701000 80010201
	buffer_load_dwordx2 v[2:3], v4, s[0:3], 4 offen            // 00000000C470: E0541000 84000204
	s_waitcnt vmcnt(0)                                         // 00000000C478: BF8C0F70
	buffer_store_dwordx2 v[2:3], v4, s[4:7], 0 offen offset:256// 00000000C47C: E0741100 80010204
	buffer_load_dwordx4 v[2:5], v6, s[0:3], 0 offen            // 00000000C484: E05C1000 80000206
	s_waitcnt vmcnt(0)                                         // 00000000C48C: BF8C0F70
	buffer_store_dwordx4 v[2:5], v6, s[4:7], 0 offen offset:768// 00000000C490: E07C1300 80010206
	buffer_load_ushort v2, v7, s[0:3], 0 offen offset:1        // 00000000C498: E0481001 80000207
	s_nop 0                                                    // 00000000C4A0: BF800000
	v_mul_u32_u24_e32 v3, 3, v0                                // 00000000C4A4: 10060083
	v_mov_b32_e32 v4, 0x100000                                 // 00000000C4A8: 7E0802FF 00100000
	v_mov_b32_e32 v5, 0x77                                     // 00000000C4B0: 7E0A02FF 00000077
	v_add_u16_e32 v6, 1, v0                                    // 00000000C4B8: 4C0C0081
	v_cndmask_b32_e32 v4, v4, v9, vcc                          // 00000000C4BC: 00081304
	s_waitcnt vmcnt(0)                                         // 00000000C4C0: BF8C0F70
	buffer_store_dword v2, v1, s[4:7], 0 offen offset:1792     // 00000000C4C4: E0701700 80010201
	buffer_load_ubyte v2, v3, s[0:3], 0 offen                  // 00000000C4CC: E0401000 80000203
	s_waitcnt vmcnt(0)                                         // 00000000C4D4: BF8C0F70
	buffer_store_dword v2, v1, s[4:7], 0 offen offset:2048     // 00000000C4D8: E0701800 80010201
	buffer_store_byte v6, v0, s[4:7], 0 offen offset:2560      // 00000000C4E0: E0601A00 80010600
	buffer_store_short v3, v7, s[4:7], 0 offen offset:2624     // 00000000C4E8: E0681A40 80010307
	buffer_store_dword v5, v4, s[4:7], 0 offen                 // 00000000C4F0: E0701000 80010504
	s_endpgm                                                   // 00000000C4F8: BF810000
	s_nop 0                                                    // 00000000C4FC: BF800000

000000000000c500 <buffer_atomics>:
	s_load_dwordx4 s[0:3], s[0:1], 0x0                         // 00000000C500: C00A0000 00000000
	v_lshlrev_b32_e32 v0, 2, v0                                // 00000000C508: 24000082
	s_waitcnt lgkmcnt(0)                                       // 00000000C50C: BF8CC07F
	global_load_dword v1, v0, s[2:3]                           // 00000000C510: DC508000 01020000
	s_mov_b32 s3, 0x27000                                      // 00000000C518: BE8300FF 00027000
	s_mov_b32 s2, 64                                           // 00000000C520: BE8200C0
	v_and_b32_e32 v0, 12, v0                                   // 00000000C524: 2600008C
	s_and_b32 s1, s1, 0xffff                                   // 00000000C528: 8601FF01 0000FFFF
	s_waitcnt vmcnt(0)                                         // 00000000C530: BF8C0F70
	buffer_atomic_add_f32 v1, v0, s[0:3], 0 offen              // 00000000C534: E1341000 80000100
	v_mov_b32_e32 v1, 1                                        // 00000000C53C: 7E020281
	buffer_atomic_add v1, v0, s[0:3], 0 offen offset:16        // 00000000C540: E1081010 80000100
	s_endpgm                                                   // 00000000C548: BF810000
	s_nop 0                                                    // 00000000C54C: BF800000
	s_nop 0                                                    // 00000000C550: BF800000
	s_nop 0                                                    // 00000000C554: BF800000
	s_nop 0                                                    // 00000000C558: BF800000
	s_nop 0                                                    // 00000000C55C: BF800000
	s_nop 0                                                    // 00000000C560: BF800000
	s_nop 0                                                    // 00000000C564: BF800000
	s_nop 0                                                    // 00000000C568: BF800000
	s_nop 0                                                    // 00000000C56C: BF800000
	s_nop 0                                                    // 00000000C570: BF800000
	s_nop 0                                                    // 00000000C574: BF800000
	s_nop 0                                                    // 00000000C578: BF800000
	s_nop 0                                                    // 00000000C57C: BF800000
	s_nop 0                                                    // 00000000C580: BF800000
	s_nop 0                                                    // 00000000C584: BF800000
	s_nop 0                                                    // 00000000C588: BF800000
	s_nop 0                                                    // 00000000C58C: BF800000
	s_nop 0                                                    // 00000000C590: BF800000
	s_nop 0                                                    // 00000000C594: BF800000
	s_nop 0                                                    // 00000000C598: BF800000
	s_nop 0                                                    // 00000000C59C: BF800000
	s_nop 0                                                    // 00000000C5A0: BF800000
	s_nop 0                                                    // 00000000C5A4: BF800000
	s_nop 0                                                    // 00000000C5A8: BF800000
	s_nop 0                                                    // 00000000C5AC: BF800000
	s_nop 0                                                    // 00000000C5B0: BF800000
	s_nop 0                                                    // 00000000C5B4: BF800000
	s_nop 0                                                    // 00000000C5B8: BF800000
	s_nop 0                                                    // 00000000C5BC: BF800000
	s_nop 0                                                    // 00000000C5C0: BF800000
	s_nop 0                                                    // 00000000C5C4: BF800000
	s_nop 0                                                    // 00000000C5C8: BF800000
	s_nop 0                                                    // 00000000C5CC: BF800000
	s_nop 0                                                    // 00000000C5D0: BF800000
	s_nop 0                                                    // 00000000C5D4: BF800000
	s_nop 0                                                    // 00000000C5D8: BF800000
	s_nop 0                                                    // 00000000C5DC: BF800000
	s_nop 0                                                    // 00000000C5E0: BF800000
	s_nop 0                                                    // 00000000C5E4: BF800000
	s_nop 0                                                    // 00000000C5E8: BF800000
	s_nop 0                                                    // 00000000C5EC: BF800000
	s_nop 0                                                    // 00000000C5F0: BF800000
	s_nop 0                                                    // 00000000C5F4: BF800000
	s_nop 0                                                    // 00000000C5F8: BF800000
	s_nop 0                                                    // 00000000C5FC: BF800000

000000000000c600 <dots>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000C600: C00200C0 0000002C
	s_load_dword s4, s[0:1], 0x18                              // 00000000C608: C0020100 00000018
	s_waitcnt lgkmcnt(0)                                       // 00000000C610: BF8CC07F
	s_and_b32 s3, s3, 0xffff                                   // 00000000C614: 8603FF03 0000FFFF
	s_mul_i32 s2, s2, s3                                       // 00000000C61C: 92020302
	v_add_u32_e32 v0, s2, v0                                   // 00000000C620: 68000002
	v_cmp_gt_i32_e32 vcc, s4, v0                               // 00000000C624: 7D880004
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000C628: BE82206A
	s_cbranch_execz 36                                         // 00000000C62C: BF880024 <dots+0xc0>
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000C630: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000C638: C0060080 00000010
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000C640: 2202009F
	v_lshlrev_b64 v[2:3], 2, v[0:1]                            // 00000000C644: D28F0002 00020082
	v_sub_u32_e32 v9, 0, v0                                    // 00000000C64C: 6A120080
	s_waitcnt lgkmcnt(0)                                       // 00000000C650: BF8CC07F
	v_lshl_add_u64 v[4:5], s[6:7], 0, v[2:3]                   // 00000000C654: D2080004 04090006
	v_lshl_add_u64 v[2:3], s[2:3], 0, v[2:3]                   // 00000000C65C: D2080002 04090002
	global_load_dword v1, v[4:5], off                          // 00000000C664: DC508000 017F0004
	global_load_dword v8, v[2:3], off                          // 00000000C66C: DC508000 087F0002
	v_lshlrev_b32_e32 v4, 2, v0                                // 00000000C674: 24080082
	v_mov_b32_e32 v2, v0                                       // 00000000C678: 7E040300
	v_ashrrev_i32_e32 v5, 31, v4                               // 00000000C67C: 220A089F
	v_mov_b32_e32 v6, s4                                       // 00000000C680: 7E0C0204
	v_mov_b32_e32 v7, s5                                       // 00000000C684: 7E0E0205
	v_lshl_add_u64 v[6:7], v[4:5], 2, v[6:7]                   // 00000000C688: D2080006 04190504
	s_waitcnt vmcnt(0)                                         // 00000000C690: BF8C0F70
	v_dot4c_i32_i8_e32 v2, v1, v8                              // 00000000C694: 72041101
	v_dot4_u32_u8 v3, v1, v8, 7                                // 00000000C698: D3A94003 1A1E1101
	v_dot4_i32_i8 v4, v1, v8, v9 clamp                         // 00000000C6A0: D3A8C004 1C261101
	s_nop 2                                                    // 00000000C6A8: BF800002
	global_store_dwordx3 v[6:7], v[2:4], off                   // 00000000C6AC: DC788000 007F0206
	v_dot4c_i32_i8_e32 v0, v1, v8                              // 00000000C6B4: 72001101
	global_store_dword v[6:7], v0, off offset:12               // 00000000C6B8: DC70800C 007F0006
	s_endpgm                                                   // 00000000C6C0: BF810000
	s_nop 0                                                    // 00000000C6C4: BF800000
	s_nop 0                                                    // 00000000C6C8: BF800000
	s_nop 0                                                    // 00000000C6CC: BF800000
	s_nop 0                                                    // 00000000C6D0: BF800000
	s_nop 0                                                    // 00000000C6D4: BF800000
	s_nop 0                                                    // 00000000C6D8: BF800000
	s_nop 0                                                    // 00000000C6DC: BF800000
	s_nop 0                                                    // 00000000C6E0: BF800000
	s_nop 0                                                    // 00000000C6E4: BF800000
	s_nop 0                                                    // 00000000C6E8: BF800000
	s_nop 0                                                    // 00000000C6EC: BF800000
	s_nop 0                                                    // 00000000C6F0: BF800000
	s_nop 0                                                    // 00000000C6F4: BF800000
	s_nop 0                                                    // 00000000C6F8: BF800000
	s_nop 0                                                    // 00000000C6FC: BF800000

000000000000c700 <lane_swaps>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000C700: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000C708: C0060080 00000010
	v_lshlrev_b32_e32 v0, 2, v0                                // 00000000C710: 24000082
	s_waitcnt lgkmcnt(0)                                       // 00000000C714: BF8CC07F
	global_load_dword v1, v0, s[6:7]                           // 00000000C718: DC508000 01060000
	global_load_dword v2, v0, s[2:3]                           // 00000000C720: DC508000 02020000
	s_waitcnt vmcnt(1)                                         // 00000000C728: BF8C0F71
	v_mov_b32_e32 v3, v1                                       // 00000000C72C: 7E060301
	s_waitcnt vmcnt(0)                                         // 00000000C730: BF8C0F70
	v_mov_b32_e32 v4, v2                                       // 00000000C734: 7E080302
	v_permlane32_swap_b32_e32 v3, v4                           // 00000000C738: 7E06B504
	v_permlane16_swap_b32_e32 v1, v2                           // 00000000C73C: 7E02B302
	global_store_dword v0, v3, s[4:5]                          // 00000000C740: DC708000 00040300
	global_store_dword v0, v4, s[4:5] offset:256               // 00000000C748: DC708100 00040400
	global_store_dword v0, v1, s[4:5] offset:512               // 00000000C750: DC708200 00040100
	global_store_dword v0, v2, s[4:5] offset:768               // 00000000C758: DC708300 00040200
	s_endpgm                                                   // 00000000C760: BF810000
	s_nop 0                                                    // 00000000C764: BF800000
	s_nop 0                                                    // 00000000C768: BF800000
	s_nop 0                                                    // 00000000C76C: BF800000
	s_nop 0                                                    // 00000000C770: BF800000
	s_nop 0                                                    // 00000000C774: BF800000
	s_nop 0                                                    // 00000000C778: BF800000
	s_nop 0                                                    // 00000000C77C: BF800000
	s_nop 0                                                    // 00000000C780: BF800000
	s_nop 0                                                    // 00000000C784: BF800000
	s_nop 0                                                    // 00000000C788: BF800000
	s_nop 0                                                    // 00000000C78C: BF800000
	s_nop 0                                                    // 00000000C790: BF800000
	s_nop 0                                                    // 00000000C794: BF800000
	s_nop 0                                                    // 00000000C798: BF800000
	s_nop 0                                                    // 00000000C79C: BF800000
	s_nop 0                                                    // 00000000C7A0: BF800000
	s_nop 0                                                    // 00000000C7A4: BF800000
	s_nop 0                                                    // 00000000C7A8: BF800000
	s_nop 0                                                    // 00000000C7AC: BF800000
	s_nop 0                                                    // 00000000C7B0: BF800000
	s_nop 0                                                    // 00000000C7B4: BF800000
	s_nop 0                                                    // 00000000C7B8: BF800000
	s_nop 0                                                    // 00000000C7BC: BF800000
	s_nop 0                                                    // 00000000C7C0: BF800000
	s_nop 0                                                    // 00000000C7C4: BF800000
	s_nop 0                                                    // 00000000C7C8: BF800000
	s_nop 0                                                    // 00000000C7CC: BF800000
	s_nop 0                                                    // 00000000C7D0: BF800000
	s_nop 0                                                    // 00000000C7D4: BF800000
	s_nop 0                                                    // 00000000C7D8: BF800000
	s_nop 0                                                    // 00000000C7DC: BF800000
	s_nop 0                                                    // 00000000C7E0: BF800000
	s_nop 0                                                    // 00000000C7E4: BF800000
	s_nop 0                                                    // 00000000C7E8: BF800000
	s_nop 0                                                    // 00000000C7EC: BF800000
	s_nop 0                                                    // 00000000C7F0: BF800000
	s_nop 0                                                    // 00000000C7F4: BF800000
	s_nop 0                                                    // 00000000C7F8: BF800000
	s_nop 0                                                    // 00000000C7FC: BF800000

000000000000c800 <transpose_reads>:
	s_load_dwordx4 s[0:3], s[0:1], 0x0                         // 00000000C800: C00A0000 00000000
	v_lshlrev_b32_e32 v1, 2, v0                                // 00000000C808: 24020082
	v_lshlrev_b32_e32 v4, 3, v0                                // 00000000C80C: 24080083
	s_waitcnt lgkmcnt(0)                                       // 00000000C810: BF8CC07F
	global_load_dword v2, v1, s[2:3]                           // 00000000C814: DC508000 02020001
	global_load_dword v3, v1, s[2:3] offset:256                // 00000000C81C: DC508100 03020001
	s_waitcnt vmcnt(0)                                         // 00000000C824: BF8C0F70
	ds_write2st64_b32 v1, v2, v3 offset1:1                     // 00000000C828: D81E0100 00030201
	s_waitcnt lgkmcnt(0)                                       // 00000000C830: BF8CC07F
	s_barrier                                                  // 00000000C834: BF8A0000
	ds_read_b64_tr_b16 v[0:1], v4                              // 00000000C838: D9C60000 00000004
	s_waitcnt lgkmcnt(0)                                       // 00000000C840: BF8CC07F
	ds_read_b64_tr_b8 v[2:3], v4                               // 00000000C844: D9C40000 02000004
	s_waitcnt lgkmcnt(0)                                       // 00000000C84C: BF8CC07F
	global_store_dwordx2 v4, v[0:1], s[0:1]                    // 00000000C850: DC748000 00000004
	global_store_dwordx2 v4, v[2:3], s[0:1] offset:512         // 00000000C858: DC748200 00000204
	s_endpgm                                                   // 00000000C860: BF810000
	s_nop 0                                                    // 00000000C864: BF800000
	s_nop 0                                                    // 00000000C868: BF800000
	s_nop 0                                                    // 00000000C86C: BF800000
	s_nop 0                                                    // 00000000C870: BF800000
	s_nop 0                                                    // 00000000C874: BF800000
	s_nop 0                                                    // 00000000C878: BF800000
	s_nop 0                                                    // 00000000C87C: BF800000
	s_nop 0                                                    // 00000000C880: BF800000
	s_nop 0                                                    // 00000000C884: BF800000
	s_nop 0                                                    // 00000000C888: BF800000
	s_nop 0                                                    // 00000000C88C: BF800000
	s_nop 0                                                    // 00000000C890: BF800000
	s_nop 0                                                    // 00000000C894: BF800000
	s_nop 0                                                    // 00000000C898: BF800000
	s_nop 0                                                    // 00000000C89C: BF800000
	s_nop 0                                                    // 00000000C8A0: BF800000
	s_nop 0                                                    // 00000000C8A4: BF800000
	s_nop 0                                                    // 00000000C8A8: BF800000
	s_nop 0                                                    // 00000000C8AC: BF800000
	s_nop 0                                                    // 00000000C8B0: BF800000
	s_nop 0                                                    // 00000000C8B4: BF800000
	s_nop 0                                                    // 00000000C8B8: BF800000
	s_nop 0                                                    // 00000000C8BC: BF800000
	s_nop 0                                                    // 00000000C8C0: BF800000
	s_nop 0                                                    // 00000000C8C4: BF800000
	s_nop 0                                                    // 00000000C8C8: BF800000
	s_nop 0                                                    // 00000000C8CC: BF800000
	s_nop 0                                                    // 00000000C8D0: BF800000
	s_nop 0                                                    // 00000000C8D4: BF800000
	s_nop 0                                                    // 00000000C8D8: BF800000
	s_nop 0                                                    // 00000000C8DC: BF800000
	s_nop 0                                                    // 00000000C8E0: BF800000
	s_nop 0                                                    // 00000000C8E4: BF800000
	s_nop 0                                                    // 00000000C8E8: BF800000
	s_nop 0                                                    // 00000000C8EC: BF800000
	s_nop 0                                                    // 00000000C8F0: BF800000
	s_nop 0                                                    // 00000000C8F4: BF800000
	s_nop 0                                                    // 00000000C8F8: BF800000
	s_nop 0                                                    // 00000000C8FC: BF800000

000000000000c900 <bf16_pairs>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000C900: C00200C0 0000002C
	s_load_dword s4, s[0:1], 0x18                              // 00000000C908: C0020100 00000018
	s_waitcnt lgkmcnt(0)                                       // 00000000C910: BF8CC07F
	s_and_b32 s3, s3, 0xffff                                   // 00000000C914: 8603FF03 0000FFFF
	s_mul_i32 s2, s2, s3                                       // 00000000C91C: 92020302
	v_add_u32_e32 v0, s2, v0                                   // 00000000C920: 68000002
	v_cmp_gt_i32_e32 vcc, s4, v0                               // 00000000C924: 7D880004
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000C928: BE82206A
	s_cbranch_execz 23                                         // 00000000C92C: BF880017 <bf16_pairs+0x8c>
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000C930: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000C938: C0060080 00000010
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000C940: 2202009F
	v_lshlrev_b64 v[0:1], 2, v[0:1]                            // 00000000C944: D28F0000 00020082
	s_waitcnt lgkmcnt(0)                                       // 00000000C94C: BF8CC07F
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[0:1]                   // 00000000C950: D2080002 04010006
	v_lshl_add_u64 v[4:5], s[2:3], 0, v[0:1]                   // 00000000C958: D2080004 04010002
	global_load_dword v6, v[2:3], off                          // 00000000C960: DC508000 067F0002
	global_load_dword v7, v[4:5], off                          // 00000000C968: DC508000 077F0004
	v_lshl_add_u64 v[0:1], s[4:5], 0, v[0:1]                   // 00000000C970: D2080000 04010004
	s_waitcnt vmcnt(0)                                         // 00000000C978: BF8C0F70
	v_cvt_pk_bf16_f32 v2, v6, v7                               // 00000000C97C: D2680002 00020F06
	global_store_dword v[0:1], v2, off                         // 00000000C984: DC708000 007F0200
	s_endpgm                                                   // 00000000C98C: BF810000
	s_nop 0                                                    // 00000000C990: BF800000
	s_nop 0                                                    // 00000000C994: BF800000
	s_nop 0                                                    // 00000000C998: BF800000
	s_nop 0                                                    // 00000000C99C: BF800000
	s_nop 0                                                    // 00000000C9A0: BF800000
	s_nop 0                                                    // 00000000C9A4: BF800000
	s_nop 0                                                    // 00000000C9A8: BF800000
	s_nop 0                                                    // 00000000C9AC: BF800000
	s_nop 0                                                    // 00000000C9B0: BF800000
	s_nop 0                                                    // 00000000C9B4: BF800000
	s_nop 0                                                    // 00000000C9B8: BF800000
	s_nop 0                                                    // 00000000C9BC: BF800000
	s_nop 0                                                    // 00000000C9C0: BF800000
	s_nop 0                                                    // 00000000C9C4: BF800000
	s_nop 0                                                    // 00000000C9C8: BF800000
	s_nop 0                                                    // 00000000C9CC: BF800000
	s_nop 0                                                    // 00000000C9D0: BF800000
	s_nop 0                                                    // 00000000C9D4: BF800000
	s_nop 0                                                    // 00000000C9D8: BF800000
	s_nop 0                                                    // 00000000C9DC: BF800000
	s_nop 0                                                    // 00000000C9E0: BF800000
	s_nop 0                                                    // 00000000C9E4: BF800000
	s_nop 0                                                    // 00000000C9E8: BF800000
	s_nop 0                                                    // 00000000C9EC: BF800000
	s_nop 0                                                    // 00000000C9F0: BF800000
	s_nop 0                                                    // 00000000C9F4: BF800000
	s_nop 0                                                    // 00000000C9F8: BF800000
	s_nop 0                                                    // 00000000C9FC: BF800000

000000000000ca00 <lds_bounds>:
	s_load_dwordx4 s[0:3], s[0:1], 0x0                         // 00000000CA00: C00A0000 00000000
	v_lshlrev_b32_e32 v1, 2, v0                                // 00000000CA08: 24020082
	v_and_b32_e32 v0, 1, v0                                    // 00000000CA0C: 26000081
	v_or_b32_e32 v3, 0x10000, v1                               // 00000000CA10: 280602FF 00010000
	v_cmp_eq_u32_e32 vcc, 0, v0                                // 00000000CA18: 7D940080
	s_waitcnt lgkmcnt(0)                                       // 00000000CA1C: BF8CC07F
	global_load_dword v2, v1, s[2:3]                           // 00000000CA20: DC508000 02020001
	v_cndmask_b32_e32 v0, v3, v1, vcc                          // 00000000CA28: 00000303
	s_waitcnt vmcnt(0)                                         // 00000000CA2C: BF8C0F70
	ds_write_b32 v0, v2                                        // 00000000CA30: D81A0000 00000200
	s_waitcnt lgkmcnt(0)                                       // 00000000CA38: BF8CC07F
	ds_read_b32 v0, v0                                         // 00000000CA3C: D86C0000 00000000
	s_waitcnt lgkmcnt(0)                                       // 00000000CA44: BF8CC07F
	global_store_dword v1, v0, s[0:1]                          // 00000000CA48: DC708000 00000001
	s_endpgm                                                   // 00000000CA50: BF810000
	s_nop 0                                                    // 00000000CA54: BF800000
	s_nop 0                                                    // 00000000CA58: BF800000
	s_nop 0                                                    // 00000000CA5C: BF800000
	s_nop 0                                                    // 00000000CA60: BF800000
	s_nop 0                                                    // 00000000CA64: BF800000
	s_nop 0                                                    // 00000000CA68: BF800000
	s_nop 0                                                    // 00000000CA6C: BF800000
	s_nop 0                                                    // 00000000CA70: BF800000
	s_nop 0                                                    // 00000000CA74: BF800000
	s_nop 0                                                    // 00000000CA78: BF800000
	s_nop 0                                                    // 00000000CA7C: BF800000
	s_nop 0                                                    // 00000000CA80: BF800000
	s_nop 0                                                    // 00000000CA84: BF800000
	s_nop 0                                                    // 00000000CA88: BF800000
	s_nop 0                                                    // 00000000CA8C: BF800000
	s_nop 0                                                    // 00000000CA90: BF800000
	s_nop 0                                                    // 00000000CA94: BF800000
	s_nop 0                                                    // 00000000CA98: BF800000
	s_nop 0                                                    // 00000000CA9C: BF800000
	s_nop 0                                                    // 00000000CAA0: BF800000
	s_nop 0                                                    // 00000000CAA4: BF800000
	s_nop 0                                                    // 00000000CAA8: BF800000
	s_nop 0                                                    // 00000000CAAC: BF800000
	s_nop 0                                                    // 00000000CAB0: BF800000
	s_nop 0                                                    // 00000000CAB4: BF800000
	s_nop 0                                                    // 00000000CAB8: BF800000
	s_nop 0                                                    // 00000000CABC: BF800000
	s_nop 0                                                    // 00000000CAC0: BF800000
	s_nop 0                                                    // 00000000CAC4: BF800000
	s_nop 0                                                    // 00000000CAC8: BF800000
	s_nop 0                                                    // 00000000CACC: BF800000
	s_nop 0                                                    // 00000000CAD0: BF800000
	s_nop 0                                                    // 00000000CAD4: BF800000
	s_nop 0                                                    // 00000000CAD8: BF800000
	s_nop 0                                                    // 00000000CADC: BF800000
	s_nop 0                                                    // 00000000CAE0: BF800000
	s_nop 0                                                    // 00000000CAE4: BF800000
	s_nop 0                                                    // 00000000CAE8: BF800000
	s_nop 0                                                    // 00000000CAEC: BF800000
	s_nop 0                                                    // 00000000CAF0: BF800000
	s_nop 0                                                    // 00000000CAF4: BF800000
	s_nop 0                                                    // 00000000CAF8: BF800000
	s_nop 0                                                    // 00000000CAFC: BF800000

000000000000cb00 <subroutine_calls>:
	s_load_dwordx4 s[0:3], s[0:1], 0x0                         // 00000000CB00: C00A0000 00000000
	v_lshlrev_b32_e32 v0, 2, v0                                // 00000000CB08: 24000082
	s_waitcnt lgkmcnt(0)                                       // 00000000CB0C: BF8CC07F
	global_load_dword v1, v0, s[2:3]                           // 00000000CB10: DC508000 01020000
	s_waitcnt vmcnt(0)                                         // 00000000CB18: BF8C0F70
	s_call_b64 s[40:41], 2                                     // 00000000CB1C: BAA80002
	s_call_b64 s[40:41], 1                                     // 00000000CB20: BAA80001
	s_branch 3                                                 // 00000000CB24: BF820003 <subroutine_calls+0x34>
	v_add_u32_e64 v1, v1, 5                                    // 00000000CB28: D1340001 00010B01
	s_setpc_b64 s[40:41]                                       // 00000000CB30: BE801D28
	global_store_dword v0, v1, s[0:1]                          // 00000000CB34: DC708000 00000100
	s_endpgm                                                   // 00000000CB3C: BF810000
	s_nop 0                                                    // 00000000CB40: BF800000
	s_nop 0                                                    // 00000000CB44: BF800000
	s_nop 0                                                    // 00000000CB48: BF800000
	s_nop 0                                                    // 00000000CB4C: BF800000
	s_nop 0                                                    // 00000000CB50: BF800000
	s_nop 0                                                    // 00000000CB54: BF800000
	s_nop 0                                                    // 00000000CB58: BF800000
	s_nop 0                                                    // 00000000CB5C: BF800000
	s_nop 0                                                    // 00000000CB60: BF800000
	s_nop 0                                                    // 00000000CB64: BF800000
	s_nop 0                                                    // 00000000CB68: BF800000
	s_nop 0                                                    // 00000000CB6C: BF800000
	s_nop 0                                                    // 00000000CB70: BF800000
	s_nop 0                                                    // 00000000CB74: BF800000
	s_nop 0                                                    // 00000000CB78: BF800000
	s_nop 0                                                    // 00000000CB7C: BF800000
	s_nop 0                                                    // 00000000CB80: BF800000
	s_nop 0                                                    // 00000000CB84: BF800000
	s_nop 0                                                    // 00000000CB88: BF800000
	s_nop 0                                                    // 00000000CB8C: BF800000
	s_nop 0                                                    // 00000000CB90: BF800000
	s_nop 0                                                    // 00000000CB94: BF800000
	s_nop 0                                                    // 00000000CB98: BF800000
	s_nop 0                                                    // 00000000CB9C: BF800000
	s_nop 0                                                    // 00000000CBA0: BF800000
	s_nop 0                                                    // 00000000CBA4: BF800000
	s_nop 0                                                    // 00000000CBA8: BF800000
	s_nop 0                                                    // 00000000CBAC: BF800000
	s_nop 0                                                    // 00000000CBB0: BF800000
	s_nop 0                                                    // 00000000CBB4: BF800000
	s_nop 0                                                    // 00000000CBB8: BF800000
	s_nop 0                                                    // 00000000CBBC: BF800000
	s_nop 0                                                    // 00000000CBC0: BF800000
	s_nop 0                                                    // 00000000CBC4: BF800000
	s_nop 0                                                    // 00000000CBC8: BF800000
	s_nop 0                                                    // 00000000CBCC: BF800000
	s_nop 0                                                    // 00000000CBD0: BF800000
	s_nop 0                                                    // 00000000CBD4: BF800000
	s_nop 0                                                    // 00000000CBD8: BF800000
	s_nop 0                                                    // 00000000CBDC: BF800000
	s_nop 0                                                    // 00000000CBE0: BF800000
	s_nop 0                                                    // 00000000CBE4: BF800000
	s_nop 0                                                    // 00000000CBE8: BF800000
	s_nop 0                                                    // 00000000CBEC: BF800000
	s_nop 0                                                    // 00000000CBF0: BF800000
	s_nop 0                                                    // 00000000CBF4: BF800000
	s_nop 0                                                    // 00000000CBF8: BF800000
	s_nop 0                                                    // 00000000CBFC: BF800000

000000000000cc00 <buffer_disabled>:
	s_load_dword s2, s[0:1], 0x18                              // 00000000CC00: C0020080 00000018
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000CC08: C00A0100 00000000
	s_mov_b32 s3, 0                                            // 00000000CC10: BE830080
	v_lshlrev_b32_e32 v0, 2, v0                                // 00000000CC14: 24000082
	v_mov_b32_e32 v2, 1                                        // 00000000CC18: 7E040281
	s_waitcnt lgkmcnt(0)                                       // 00000000CC1C: BF8CC07F
	s_lshl_b32 s2, s2, 2                                       // 00000000CC20: 8E028202
	s_and_b32 s1, s7, 0xffff                                   // 00000000CC24: 8601FF07 0000FFFF
	s_mov_b32 s0, s6                                           // 00000000CC2C: BE800006
	buffer_load_dword v1, v0, s[0:3], 0 offen                  // 00000000CC30: E0501000 80000100
	s_add_u32 s0, s4, 0x100                                    // 00000000CC38: 8000FF04 00000100
	s_addc_u32 s1, s5, 0                                       // 00000000CC40: 82018005
	s_movk_i32 s2, 0x100                                       // 00000000CC44: B0020100
	s_and_b32 s1, s1, 0xffff                                   // 00000000CC48: 8601FF01 0000FFFF
	s_waitcnt vmcnt(0)                                         // 00000000CC50: BF8C0F70
	global_store_dword v0, v1, s[4:5]                          // 00000000CC54: DC708000 00040100
	buffer_store_dword v2, v0, s[0:3], 0 offen                 // 00000000CC5C: E0701000 80000200
	s_endpgm                                                   // 00000000CC64: BF810000
	s_nop 0                                                    // 00000000CC68: BF800000
	s_nop 0                                                    // 00000000CC6C: BF800000
	s_nop 0                                                    // 00000000CC70: BF800000
	s_nop 0                                                    // 00000000CC74: BF800000
	s_nop 0                                                    // 00000000CC78: BF800000
	s_nop 0                                                    // 00000000CC7C: BF800000
	s_nop 0                                                    // 00000000CC80: BF800000
	s_nop 0                                                    // 00000000CC84: BF800000
	s_nop 0                                                    // 00000000CC88: BF800000
	s_nop 0                                                    // 00000000CC8C: BF800000
	s_nop 0                                                    // 00000000CC90: BF800000
	s_nop 0                                                    // 00000000CC94: BF800000
	s_nop 0                                                    // 00000000CC98: BF800000
	s_nop 0                                                    // 00000000CC9C: BF800000
	s_nop 0                                                    // 00000000CCA0: BF800000
	s_nop 0                                                    // 00000000CCA4: BF800000
	s_nop 0                                                    // 00000000CCA8: BF800000
	s_nop 0                                                    // 00000000CCAC: BF800000
	s_nop 0                                                    // 00000000CCB0: BF800000
	s_nop 0                                                    // 00000000CCB4: BF800000
	s_nop 0                                                    // 00000000CCB8: BF800000
	s_nop 0                                                    // 00000000CCBC: BF800000
	s_nop 0                                                    // 00000000CCC0: BF800000
	s_nop 0                                                    // 00000000CCC4: BF800000
	s_nop 0                                                    // 00000000CCC8: BF800000
	s_nop 0                                                    // 00000000CCCC: BF800000
	s_nop 0                                                    // 00000000CCD0: BF800000
	s_nop 0                                                    // 00000000CCD4: BF800000
	s_nop 0                                                    // 00000000CCD8: BF800000
	s_nop 0                                                    // 00000000CCDC: BF800000
	s_nop 0                                                    // 00000000CCE0: BF800000
	s_nop 0                                                    // 00000000CCE4: BF800000
	s_nop 0                                                    // 00000000CCE8: BF800000
	s_nop 0                                                    // 00000000CCEC: BF800000
	s_nop 0                                                    // 00000000CCF0: BF800000
	s_nop 0                                                    // 00000000CCF4: BF800000
	s_nop 0                                                    // 00000000CCF8: BF800000
	s_nop 0                                                    // 00000000CCFC: BF800000

000000000000cd00 <large_arguments>:
	v_mul_u32_u24_e32 v1, 17, v0                               // 00000000CD00: 10020091
	v_lshlrev_b32_e32 v1, 2, v1                                // 00000000CD04: 24020282
	global_load_dword v1, v1, s[0:1] offset:8                  // 00000000CD08: DC508008 01000001
	s_load_dwordx2 s[0:1], s[0:1], 0x0                         // 00000000CD10: C0060000 00000000
	v_lshlrev_b32_e32 v0, 2, v0                                // 00000000CD18: 24000082
	s_waitcnt vmcnt(0) lgkmcnt(0)                              // 00000000CD1C: BF8C0070
	global_store_dword v0, v1, s[0:1]                          // 00000000CD20: DC708000 00000100
	s_endpgm                                                   // 00000000CD28: BF810000
	s_nop 0                                                    // 00000000CD2C: BF800000
	s_nop 0                                                    // 00000000CD30: BF800000
	s_nop 0                                                    // 00000000CD34: BF800000
	s_nop 0                                                    // 00000000CD38: BF800000
	s_nop 0                                                    // 00000000CD3C: BF800000
	s_nop 0                                                    // 00000000CD40: BF800000
	s_nop 0                                                    // 00000000CD44: BF800000
	s_nop 0                                                    // 00000000CD48: BF800000
	s_nop 0                                                    // 00000000CD4C: BF800000
	s_nop 0                                                    // 00000000CD50: BF800000
	s_nop 0                                                    // 00000000CD54: BF800000
	s_nop 0                                                    // 00000000CD58: BF800000
	s_nop 0                                                    // 00000000CD5C: BF800000
	s_nop 0                                                    // 00000000CD60: BF800000
	s_nop 0                                                    // 00000000CD64: BF800000
	s_nop 0                                                    // 00000000CD68: BF800000
	s_nop 0                                                    // 00000000CD6C: BF800000
	s_nop 0                                                    // 00000000CD70: BF800000
	s_nop 0                                                    // 00000000CD74: BF800000
	s_nop 0                                                    // 00000000CD78: BF800000
	s_nop 0                                                    // 00000000CD7C: BF800000
	s_nop 0                                                    // 00000000CD80: BF800000
	s_nop 0                                                    // 00000000CD84: BF800000
	s_nop 0                                                    // 00000000CD88: BF800000
	s_nop 0                                                    // 00000000CD8C: BF800000
	s_nop 0                                                    // 00000000CD90: BF800000
	s_nop 0                                                    // 00000000CD94: BF800000
	s_nop 0                                                    // 00000000CD98: BF800000
	s_nop 0                                                    // 00000000CD9C: BF800000
	s_nop 0                                                    // 00000000CDA0: BF800000
	s_nop 0                                                    // 00000000CDA4: BF800000
	s_nop 0                                                    // 00000000CDA8: BF800000
	s_nop 0                                                    // 00000000CDAC: BF800000
	s_nop 0                                                    // 00000000CDB0: BF800000
	s_nop 0                                                    // 00000000CDB4: BF800000
	s_nop 0                                                    // 00000000CDB8: BF800000
	s_nop 0                                                    // 00000000CDBC: BF800000
	s_nop 0                                                    // 00000000CDC0: BF800000
	s_nop 0                                                    // 00000000CDC4: BF800000
	s_nop 0                                                    // 00000000CDC8: BF800000
	s_nop 0                                                    // 00000000CDCC: BF800000
	s_nop 0                                                    // 00000000CDD0: BF800000
	s_nop 0                                                    // 00000000CDD4: BF800000
	s_nop 0                                                    // 00000000CDD8: BF800000
	s_nop 0                                                    // 00000000CDDC: BF800000
	s_nop 0                                                    // 00000000CDE0: BF800000
	s_nop 0                                                    // 00000000CDE4: BF800000
	s_nop 0                                                    // 00000000CDE8: BF800000
	s_nop 0                                                    // 00000000CDEC: BF800000
	s_nop 0                                                    // 00000000CDF0: BF800000
	s_nop 0                                                    // 00000000CDF4: BF800000
	s_nop 0                                                    // 00000000CDF8: BF800000
	s_nop 0                                                    // 00000000CDFC: BF800000
	s_nop 0                                                    // 00000000CE00: BF800000
	s_nop 0                                                    // 00000000CE04: BF800000
	s_nop 0                                                    // 00000000CE08: BF800000
	s_nop 0                                                    // 00000000CE0C: BF800000
	s_nop 0                                                    // 00000000CE10: BF800000
	s_nop 0                                                    // 00000000CE14: BF800000
	s_nop 0                                                    // 00000000CE18: BF800000
	s_nop 0                                                    // 00000000CE1C: BF800000
	s_nop 0                                                    // 00000000CE20: BF800000
	s_nop 0                                                    // 00000000CE24: BF800000
	s_nop 0                                                    // 00000000CE28: BF800000
	s_nop 0                                                    // 00000000CE2C: BF800000
	s_nop 0                                                    // 00000000CE30: BF800000
	s_nop 0                                                    // 00000000CE34: BF800000
	s_nop 0                                                    // 00000000CE38: BF800000
	s_nop 0                                                    // 00000000CE3C: BF800000
	s_nop 0                                                    // 00000000CE40: BF800000
	s_nop 0                                                    // 00000000CE44: BF800000
	s_nop 0                                                    // 00000000CE48: BF800000
	s_nop 0                                                    // 00000000CE4C: BF800000
	s_nop 0                                                    // 00000000CE50: BF800000
	s_nop 0                                                    // 00000000CE54: BF800000
	s_nop 0                                                    // 00000000CE58: BF800000
	s_nop 0                                                    // 00000000CE5C: BF800000
	s_nop 0                                                    // 00000000CE60: BF800000
	s_nop 0                                                    // 00000000CE64: BF800000
	s_nop 0                                                    // 00000000CE68: BF800000
	s_nop 0                                                    // 00000000CE6C: BF800000
	s_nop 0                                                    // 00000000CE70: BF800000
	s_nop 0                                                    // 00000000CE74: BF800000
	s_nop 0                                                    // 00000000CE78: BF800000
	s_nop 0                                                    // 00000000CE7C: BF800000
	s_nop 0                                                    // 00000000CE80: BF800000
	s_nop 0                                                    // 00000000CE84: BF800000
	s_nop 0                                                    // 00000000CE88: BF800000
	s_nop 0                                                    // 00000000CE8C: BF800000
	s_nop 0                                                    // 00000000CE90: BF800000
	s_nop 0                                                    // 00000000CE94: BF800000
	s_nop 0                                                    // 00000000CE98: BF800000
	s_nop 0                                                    // 00000000CE9C: BF800000
	s_nop 0                                                    // 00000000CEA0: BF800000
	s_nop 0                                                    // 00000000CEA4: BF800000
	s_nop 0                                                    // 00000000CEA8: BF800000
	s_nop 0                                                    // 00000000CEAC: BF800000
	s_nop 0                                                    // 00000000CEB0: BF800000
	s_nop 0                                                    // 00000000CEB4: BF800000
	s_nop 0                                                    // 00000000CEB8: BF800000
	s_nop 0                                                    // 00000000CEBC: BF800000
	s_nop 0                                                    // 00000000CEC0: BF800000
	s_nop 0                                                    // 00000000CEC4: BF800000
	s_nop 0                                                    // 00000000CEC8: BF800000
	s_nop 0                                                    // 00000000CECC: BF800000
	s_nop 0                                                    // 00000000CED0: BF800000
	s_nop 0                                                    // 00000000CED4: BF800000
	s_nop 0                                                    // 00000000CED8: BF800000
	s_nop 0                                                    // 00000000CEDC: BF800000
	s_nop 0                                                    // 00000000CEE0: BF800000
	s_nop 0                                                    // 00000000CEE4: BF800000
	s_nop 0                                                    // 00000000CEE8: BF800000
	s_nop 0                                                    // 00000000CEEC: BF800000
	s_nop 0                                                    // 00000000CEF0: BF800000
	s_nop 0                                                    // 00000000CEF4: BF800000
	s_nop 0                                                    // 00000000CEF8: BF800000
	s_nop 0                                                    // 00000000CEFC: BF800000
	s_nop 0                                                    // 00000000CF00: BF800000
	s_nop 0                                                    // 00000000CF04: BF800000
	s_nop 0                                                    // 00000000CF08: BF800000
	s_nop 0                                                    // 00000000CF0C: BF800000
	s_nop 0                                                    // 00000000CF10: BF800000
	s_nop 0                                                    // 00000000CF14: BF800000
	s_nop 0                                                    // 00000000CF18: BF800000
	s_nop 0                                                    // 00000000CF1C: BF800000
	s_nop 0                                                    // 00000000CF20: BF800000
	s_nop 0                                                    // 00000000CF24: BF800000
	s_nop 0                                                    // 00000000CF28: BF800000
	s_nop 0                                                    // 00000000CF2C: BF800000
	s_nop 0                                                    // 00000000CF30: BF800000
	s_nop 0                                                    // 00000000CF34: BF800000
	s_nop 0                                                    // 00000000CF38: BF800000
	s_nop 0                                                    // 00000000CF3C: BF800000
	s_nop 0                                                    // 00000000CF40: BF800000
	s_nop 0                                                    // 00000000CF44: BF800000
	s_nop 0                                                    // 00000000CF48: BF800000
	s_nop 0                                                    // 00000000CF4C: BF800000
	s_nop 0                                                    // 00000000CF50: BF800000
	s_nop 0                                                    // 00000000CF54: BF800000
	s_nop 0                                                    // 00000000CF58: BF800000
	s_nop 0                                                    // 00000000CF5C: BF800000
	s_nop 0                                                    // 00000000CF60: BF800000
	s_nop 0                                                    // 00000000CF64: BF800000
	s_nop 0                                                    // 00000000CF68: BF800000
	s_nop 0                                                    // 00000000CF6C: BF800000
	s_nop 0                                                    // 00000000CF70: BF800000
	s_nop 0                                                    // 00000000CF74: BF800000
	s_nop 0                                                    // 00000000CF78: BF800000
	s_nop 0                                                    // 00000000CF7C: BF800000
	s_nop 0                                                    // 00000000CF80: BF800000
	s_nop 0                                                    // 00000000CF84: BF800000
	s_nop 0                                                    // 00000000CF88: BF800000
	s_nop 0                                                    // 00000000CF8C: BF800000
	s_nop 0                                                    // 00000000CF90: BF800000
	s_nop 0                                                    // 00000000CF94: BF800000
	s_nop 0                                                    // 00000000CF98: BF800000
	s_nop 0                                                    // 00000000CF9C: BF800000
	s_nop 0                                                    // 00000000CFA0: BF800000
	s_nop 0                                                    // 00000000CFA4: BF800000
	s_nop 0                                                    // 00000000CFA8: BF800000
	s_nop 0                                                    // 00000000CFAC: BF800000
	s_nop 0                                                    // 00000000CFB0: BF800000
	s_nop 0                                                    // 00000000CFB4: BF800000
	s_nop 0                                                    // 00000000CFB8: BF800000
	s_nop 0                                                    // 00000000CFBC: BF800000
	s_nop 0                                                    // 00000000CFC0: BF800000
	s_nop 0                                                    // 00000000CFC4: BF800000
	s_nop 0                                                    // 00000000CFC8: BF800000
	s_nop 0                                                    // 00000000CFCC: BF800000
	s_nop 0                                                    // 00000000CFD0: BF800000
	s_nop 0                                                    // 00000000CFD4: BF800000
	s_nop 0                                                    // 00000000CFD8: BF800000
	s_nop 0                                                    // 00000000CFDC: BF800000
	s_nop 0                                                    // 00000000CFE0: BF800000
	s_nop 0                                                    // 00000000CFE4: BF800000
	s_nop 0                                                    // 00000000CFE8: BF800000
	s_nop 0                                                    // 00000000CFEC: BF800000
	s_nop 0                                                    // 00000000CFF0: BF800000
	s_nop 0                                                    // 00000000CFF4: BF800000
	s_nop 0                                                    // 00000000CFF8: BF800000
	s_nop 0                                                    // 00000000CFFC: BF800000
	s_nop 0                                                    // 00000000D000: BF800000
	s_nop 0                                                    // 00000000D004: BF800000
	s_nop 0                                                    // 00000000D008: BF800000
	s_nop 0                                                    // 00000000D00C: BF800000
	s_nop 0                                                    // 00000000D010: BF800000
	s_nop 0                                                    // 00000000D014: BF800000
	s_nop 0                                                    // 00000000D018: BF800000
	s_nop 0                                                    // 00000000D01C: BF800000
	s_nop 0                                                    // 00000000D020: BF800000
	s_nop 0                                                    // 00000000D024: BF800000
	s_nop 0                                                    // 00000000D028: BF800000
	s_nop 0                                                    // 00000000D02C: BF800000
	s_nop 0                                                    // 00000000D030: BF800000
	s_nop 0                                                    // 00000000D034: BF800000
	s_nop 0                                                    // 00000000D038: BF800000
	s_nop 0                                                    // 00000000D03C: BF800000
	s_nop 0                                                    // 00000000D040: BF800000
	s_nop 0                                                    // 00000000D044: BF800000
	s_nop 0                                                    // 00000000D048: BF800000
	s_nop 0                                                    // 00000000D04C: BF800000
	s_nop 0                                                    // 00000000D050: BF800000
	s_nop 0                                                    // 00000000D054: BF800000
	s_nop 0                                                    // 00000000D058: BF800000
	s_nop 0                                                    // 00000000D05C: BF800000
	s_nop 0                                                    // 00000000D060: BF800000
	s_nop 0                                                    // 00000000D064: BF800000
	s_nop 0                                                    // 00000000D068: BF800000
	s_nop 0                                                    // 00000000D06C: BF800000
	s_nop 0                                                    // 00000000D070: BF800000
	s_nop 0                                                    // 00000000D074: BF800000
	s_nop 0                                                    // 00000000D078: BF800000
	s_nop 0                                                    // 00000000D07C: BF800000
	s_nop 0                                                    // 00000000D080: BF800000
	s_nop 0                                                    // 00000000D084: BF800000
	s_nop 0                                                    // 00000000D088: BF800000
	s_nop 0                                                    // 00000000D08C: BF800000
	s_nop 0                                                    // 00000000D090: BF800000
	s_nop 0                                                    // 00000000D094: BF800000
	s_nop 0                                                    // 00000000D098: BF800000
	s_nop 0                                                    // 00000000D09C: BF800000
	s_nop 0                                                    // 00000000D0A0: BF800000
	s_nop 0                                                    // 00000000D0A4: BF800000
	s_nop 0                                                    // 00000000D0A8: BF800000
	s_nop 0                                                    // 00000000D0AC: BF800000
	s_nop 0                                                    // 00000000D0B0: BF800000
	s_nop 0                                                    // 00000000D0B4: BF800000
	s_nop 0                                                    // 00000000D0B8: BF800000
	s_nop 0                                                    // 00000000D0BC: BF800000
	s_nop 0                                                    // 00000000D0C0: BF800000
	s_nop 0                                                    // 00000000D0C4: BF800000
	s_nop 0                                                    // 00000000D0C8: BF800000
	s_nop 0                                                    // 00000000D0CC: BF800000
	s_nop 0                                                    // 00000000D0D0: BF800000
	s_nop 0                                                    // 00000000D0D4: BF800000
	s_nop 0                                                    // 00000000D0D8: BF800000
	s_nop 0                                                    // 00000000D0DC: BF800000
	s_nop 0                                                    // 00000000D0E0: BF800000
	s_nop 0                                                    // 00000000D0E4: BF800000
	s_nop 0                                                    // 00000000D0E8: BF800000
	s_nop 0                                                    // 00000000D0EC: BF800000
	s_nop 0                                                    // 00000000D0F0: BF800000
	s_nop 0                                                    // 00000000D0F4: BF800000
	s_nop 0                                                    // 00000000D0F8: BF800000
	s_nop 0                                                    // 00000000D0FC: BF800000
	s_nop 0                                                    // 00000000D100: BF800000
	s_nop 0                                                    // 00000000D104: BF800000
	s_nop 0                                                    // 00000000D108: BF800000
	s_nop 0                                                    // 00000000D10C: BF800000
	s_nop 0                                                    // 00000000D110: BF800000
	s_nop 0                                                    // 00000000D114: BF800000
	s_nop 0                                                    // 00000000D118: BF800000
	s_nop 0                                                    // 00000000D11C: BF800000
	s_nop 0                                                    // 00000000D120: BF800000
	s_nop 0                                                    // 00000000D124: BF800000
	s_nop 0                                                    // 00000000D128: BF800000
	s_nop 0                                                    // 00000000D12C: BF800000
	s_nop 0                                                    // 00000000D130: BF800000
	s_nop 0                                                    // 00000000D134: BF800000
	s_nop 0                                                    // 00000000D138: BF800000
	s_nop 0                                                    // 00000000D13C: BF800000
