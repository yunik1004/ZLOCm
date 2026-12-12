
/data/gfx950/features.co:	file format elf64-amdgpu

Disassembly of section .text:

000000000000a100 <shfl_down_sum>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000A100: C00200C0 0000002C
	s_load_dword s8, s[0:1], 0x18                              // 00000000A108: C0020200 00000018
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000A110: C00A0100 00000000
	v_mov_b32_e32 v1, 0                                        // 00000000A118: 7E020280
	s_waitcnt lgkmcnt(0)                                       // 00000000A11C: BF8CC07F
	s_and_b32 s0, s3, 0xffff                                   // 00000000A120: 8600FF03 0000FFFF
	s_mul_i32 s2, s2, s0                                       // 00000000A128: 92020002
	v_add_u32_e32 v2, s2, v0                                   // 00000000A12C: 68040002
	v_cmp_gt_i32_e32 vcc, s8, v2                               // 00000000A130: 7D880408
	v_ashrrev_i32_e32 v3, 31, v2                               // 00000000A134: 2206049F
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000A138: BE80206A
	s_cbranch_execz 6                                          // 00000000A13C: BF880006 <shfl_down_sum+0x58>
	v_mov_b32_e32 v4, s6                                       // 00000000A140: 7E080206
	v_mov_b32_e32 v5, s7                                       // 00000000A144: 7E0A0207
	v_lshl_add_u64 v[4:5], v[2:3], 2, v[4:5]                   // 00000000A148: D2080004 04110502
	global_load_dword v1, v[4:5], off                          // 00000000A150: DC508000 017F0004
	s_or_b64 exec, exec, s[0:1]                                // 00000000A158: 87FE007E
	v_mbcnt_lo_u32_b32 v4, -1, 0                               // 00000000A15C: D28C0004 000100C1
	v_mbcnt_hi_u32_b32 v4, -1, v4                              // 00000000A164: D28D0004 000208C1
	v_mov_b32_e32 v5, 0x80                                     // 00000000A16C: 7E0A02FF 00000080
	v_lshl_or_b32 v5, v4, 2, v5                                // 00000000A174: D2000005 04150504
	s_waitcnt vmcnt(0)                                         // 00000000A17C: BF8C0F70
	ds_bpermute_b32 v5, v5, v1                                 // 00000000A180: D87E0000 05000105
	v_and_b32_e32 v6, 63, v4                                   // 00000000A188: 260C08BF
	v_cmp_gt_u32_e32 vcc, 48, v6                               // 00000000A18C: 7D980CB0
	v_and_b32_e32 v0, 63, v0                                   // 00000000A190: 260000BF
	s_waitcnt lgkmcnt(0)                                       // 00000000A194: BF8CC07F
	v_add_u32_e32 v1, v5, v1                                   // 00000000A198: 68020305
	v_cndmask_b32_e64 v7, 0, 16, vcc                           // 00000000A19C: D1000007 01A92080
	v_add_lshl_u32 v5, v7, v4, 2                               // 00000000A1A4: D1FE0005 020A0907
	ds_bpermute_b32 v5, v5, v1                                 // 00000000A1AC: D87E0000 05000105
	v_cmp_gt_u32_e32 vcc, 56, v6                               // 00000000A1B4: 7D980CB8
	s_waitcnt lgkmcnt(0)                                       // 00000000A1B8: BF8CC07F
	v_add_u32_e32 v1, v5, v1                                   // 00000000A1BC: 68020305
	v_cndmask_b32_e64 v7, 0, 8, vcc                            // 00000000A1C0: D1000007 01A91080
	v_add_lshl_u32 v7, v7, v4, 2                               // 00000000A1C8: D1FE0007 020A0907
	ds_bpermute_b32 v5, v7, v1                                 // 00000000A1D0: D87E0000 05000107
	v_cmp_gt_u32_e32 vcc, 60, v6                               // 00000000A1D8: 7D980CBC
	s_waitcnt lgkmcnt(0)                                       // 00000000A1DC: BF8CC07F
	v_add_u32_e32 v1, v5, v1                                   // 00000000A1E0: 68020305
	v_cndmask_b32_e64 v7, 0, 4, vcc                            // 00000000A1E4: D1000007 01A90880
	v_add_lshl_u32 v7, v7, v4, 2                               // 00000000A1EC: D1FE0007 020A0907
	ds_bpermute_b32 v5, v7, v1                                 // 00000000A1F4: D87E0000 05000107
	v_cmp_gt_u32_e32 vcc, 62, v6                               // 00000000A1FC: 7D980CBE
	s_waitcnt lgkmcnt(0)                                       // 00000000A200: BF8CC07F
	v_add_u32_e32 v1, v5, v1                                   // 00000000A204: 68020305
	v_cndmask_b32_e64 v7, 0, 2, vcc                            // 00000000A208: D1000007 01A90480
	v_add_lshl_u32 v7, v7, v4, 2                               // 00000000A210: D1FE0007 020A0907
	ds_bpermute_b32 v5, v7, v1                                 // 00000000A218: D87E0000 05000107
	v_cmp_ne_u32_e32 vcc, 63, v6                               // 00000000A220: 7D9A0CBF
	s_waitcnt lgkmcnt(0)                                       // 00000000A224: BF8CC07F
	v_add_u32_e32 v1, v5, v1                                   // 00000000A228: 68020305
	v_addc_co_u32_e32 v4, vcc, 0, v4, vcc                      // 00000000A22C: 38080880
	v_lshlrev_b32_e32 v4, 2, v4                                // 00000000A230: 24080882
	ds_bpermute_b32 v4, v4, v1                                 // 00000000A234: D87E0000 04000104
	v_cmp_eq_u32_e32 vcc, 0, v0                                // 00000000A23C: 7D940080
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000A240: BE80206A
	s_cbranch_execz 12                                         // 00000000A244: BF88000C <shfl_down_sum+0x178>
	v_lshrrev_b32_e32 v0, 26, v3                               // 00000000A248: 2000069A
	v_add_u32_e32 v0, v2, v0                                   // 00000000A24C: 68000102
	v_ashrrev_i32_e32 v0, 6, v0                                // 00000000A250: 22000086
	v_mov_b32_e32 v6, s4                                       // 00000000A254: 7E0C0204
	v_mov_b32_e32 v7, s5                                       // 00000000A258: 7E0E0205
	s_waitcnt lgkmcnt(0)                                       // 00000000A25C: BF8CC07F
	v_add_u32_e32 v4, v4, v1                                   // 00000000A260: 68080304
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000A264: 2202009F
	v_lshl_add_u64 v[0:1], v[0:1], 2, v[6:7]                   // 00000000A268: D2080000 04190500
	global_store_dword v[0:1], v4, off                         // 00000000A270: DC708000 007F0400
	s_endpgm                                                   // 00000000A278: BF810000
	s_nop 0                                                    // 00000000A27C: BF800000
	s_nop 0                                                    // 00000000A280: BF800000
	s_nop 0                                                    // 00000000A284: BF800000
	s_nop 0                                                    // 00000000A288: BF800000
	s_nop 0                                                    // 00000000A28C: BF800000
	s_nop 0                                                    // 00000000A290: BF800000
	s_nop 0                                                    // 00000000A294: BF800000
	s_nop 0                                                    // 00000000A298: BF800000
	s_nop 0                                                    // 00000000A29C: BF800000
	s_nop 0                                                    // 00000000A2A0: BF800000
	s_nop 0                                                    // 00000000A2A4: BF800000
	s_nop 0                                                    // 00000000A2A8: BF800000
	s_nop 0                                                    // 00000000A2AC: BF800000
	s_nop 0                                                    // 00000000A2B0: BF800000
	s_nop 0                                                    // 00000000A2B4: BF800000
	s_nop 0                                                    // 00000000A2B8: BF800000
	s_nop 0                                                    // 00000000A2BC: BF800000
	s_nop 0                                                    // 00000000A2C0: BF800000
	s_nop 0                                                    // 00000000A2C4: BF800000
	s_nop 0                                                    // 00000000A2C8: BF800000
	s_nop 0                                                    // 00000000A2CC: BF800000
	s_nop 0                                                    // 00000000A2D0: BF800000
	s_nop 0                                                    // 00000000A2D4: BF800000
	s_nop 0                                                    // 00000000A2D8: BF800000
	s_nop 0                                                    // 00000000A2DC: BF800000
	s_nop 0                                                    // 00000000A2E0: BF800000
	s_nop 0                                                    // 00000000A2E4: BF800000
	s_nop 0                                                    // 00000000A2E8: BF800000
	s_nop 0                                                    // 00000000A2EC: BF800000
	s_nop 0                                                    // 00000000A2F0: BF800000
	s_nop 0                                                    // 00000000A2F4: BF800000
	s_nop 0                                                    // 00000000A2F8: BF800000
	s_nop 0                                                    // 00000000A2FC: BF800000

000000000000a300 <shfl_xor_sum>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000A300: C00200C0 0000002C
	s_load_dword s8, s[0:1], 0x18                              // 00000000A308: C0020200 00000018
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000A310: C00A0100 00000000
	v_mov_b32_e32 v2, 0                                        // 00000000A318: 7E040280
	s_waitcnt lgkmcnt(0)                                       // 00000000A31C: BF8CC07F
	s_and_b32 s0, s3, 0xffff                                   // 00000000A320: 8600FF03 0000FFFF
	s_mul_i32 s2, s2, s0                                       // 00000000A328: 92020002
	v_add_u32_e32 v0, s2, v0                                   // 00000000A32C: 68000002
	v_cmp_gt_i32_e32 vcc, s8, v0                               // 00000000A330: 7D880008
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000A334: 2202009F
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000A338: BE80206A
	s_cbranch_execz 6                                          // 00000000A33C: BF880006 <shfl_xor_sum+0x58>
	v_mov_b32_e32 v2, s6                                       // 00000000A340: 7E040206
	v_mov_b32_e32 v3, s7                                       // 00000000A344: 7E060207
	v_lshl_add_u64 v[2:3], v[0:1], 2, v[2:3]                   // 00000000A348: D2080002 04090500
	global_load_dword v2, v[2:3], off                          // 00000000A350: DC508000 027F0002
	s_or_b64 exec, exec, s[0:1]                                // 00000000A358: 87FE007E
	v_mbcnt_lo_u32_b32 v3, -1, 0                               // 00000000A35C: D28C0003 000100C1
	v_mbcnt_hi_u32_b32 v3, -1, v3                              // 00000000A364: D28D0003 000206C1
	v_and_b32_e32 v4, 64, v3                                   // 00000000A36C: 260806C0
	v_add_u32_e32 v4, 64, v4                                   // 00000000A370: 680808C0
	v_xor_b32_e32 v5, 1, v3                                    // 00000000A374: 2A0A0681
	v_cmp_lt_i32_e64 s[0:1], v5, v4                            // 00000000A378: D0C10000 00020905
	v_xor_b32_e32 v6, 2, v3                                    // 00000000A380: 2A0C0682
	s_nop 0                                                    // 00000000A384: BF800000
	v_cndmask_b32_e64 v5, v3, v5, s[0:1]                       // 00000000A388: D1000005 00020B03
	v_lshlrev_b32_e32 v5, 2, v5                                // 00000000A390: 240A0A82
	s_waitcnt vmcnt(0)                                         // 00000000A394: BF8C0F70
	ds_bpermute_b32 v5, v5, v2                                 // 00000000A398: D87E0000 05000205
	v_cmp_lt_i32_e64 s[0:1], v6, v4                            // 00000000A3A0: D0C10000 00020906
	s_waitcnt lgkmcnt(0)                                       // 00000000A3A8: BF8CC07F
	v_add_u32_e32 v2, v5, v2                                   // 00000000A3AC: 68040505
	v_cndmask_b32_e64 v5, v3, v6, s[0:1]                       // 00000000A3B0: D1000005 00020D03
	v_lshlrev_b32_e32 v5, 2, v5                                // 00000000A3B8: 240A0A82
	ds_bpermute_b32 v5, v5, v2                                 // 00000000A3BC: D87E0000 05000205
	v_xor_b32_e32 v6, 4, v3                                    // 00000000A3C4: 2A0C0684
	v_cmp_lt_i32_e64 s[0:1], v6, v4                            // 00000000A3C8: D0C10000 00020906
	s_waitcnt lgkmcnt(0)                                       // 00000000A3D0: BF8CC07F
	v_add_u32_e32 v2, v5, v2                                   // 00000000A3D4: 68040505
	v_cndmask_b32_e64 v5, v3, v6, s[0:1]                       // 00000000A3D8: D1000005 00020D03
	v_lshlrev_b32_e32 v5, 2, v5                                // 00000000A3E0: 240A0A82
	ds_bpermute_b32 v5, v5, v2                                 // 00000000A3E4: D87E0000 05000205
	v_xor_b32_e32 v6, 8, v3                                    // 00000000A3EC: 2A0C0688
	v_cmp_lt_i32_e64 s[0:1], v6, v4                            // 00000000A3F0: D0C10000 00020906
	s_waitcnt lgkmcnt(0)                                       // 00000000A3F8: BF8CC07F
	v_add_u32_e32 v2, v5, v2                                   // 00000000A3FC: 68040505
	v_cndmask_b32_e64 v5, v3, v6, s[0:1]                       // 00000000A400: D1000005 00020D03
	v_lshlrev_b32_e32 v5, 2, v5                                // 00000000A408: 240A0A82
	ds_bpermute_b32 v5, v5, v2                                 // 00000000A40C: D87E0000 05000205
	v_xor_b32_e32 v6, 16, v3                                   // 00000000A414: 2A0C0690
	v_cmp_lt_i32_e64 s[0:1], v6, v4                            // 00000000A418: D0C10000 00020906
	s_waitcnt lgkmcnt(0)                                       // 00000000A420: BF8CC07F
	v_add_u32_e32 v2, v5, v2                                   // 00000000A424: 68040505
	v_cndmask_b32_e64 v5, v3, v6, s[0:1]                       // 00000000A428: D1000005 00020D03
	v_lshlrev_b32_e32 v5, 2, v5                                // 00000000A430: 240A0A82
	ds_bpermute_b32 v5, v5, v2                                 // 00000000A434: D87E0000 05000205
	v_xor_b32_e32 v6, 32, v3                                   // 00000000A43C: 2A0C06A0
	v_cmp_lt_i32_e64 s[0:1], v6, v4                            // 00000000A440: D0C10000 00020906
	s_waitcnt lgkmcnt(0)                                       // 00000000A448: BF8CC07F
	v_add_u32_e32 v2, v5, v2                                   // 00000000A44C: 68040505
	v_cndmask_b32_e64 v3, v3, v6, s[0:1]                       // 00000000A450: D1000003 00020D03
	v_lshlrev_b32_e32 v3, 2, v3                                // 00000000A458: 24060682
	ds_bpermute_b32 v3, v3, v2                                 // 00000000A45C: D87E0000 03000203
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000A464: BE80206A
	s_cbranch_execz 8                                          // 00000000A468: BF880008 <shfl_xor_sum+0x18c>
	v_mov_b32_e32 v4, s4                                       // 00000000A46C: 7E080204
	v_mov_b32_e32 v5, s5                                       // 00000000A470: 7E0A0205
	s_waitcnt lgkmcnt(0)                                       // 00000000A474: BF8CC07F
	v_add_u32_e32 v2, v3, v2                                   // 00000000A478: 68040503
	v_lshl_add_u64 v[0:1], v[0:1], 2, v[4:5]                   // 00000000A47C: D2080000 04110500
	global_store_dword v[0:1], v2, off                         // 00000000A484: DC708000 007F0200
	s_endpgm                                                   // 00000000A48C: BF810000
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

000000000000a500 <shfl_index>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000A500: C00200C0 0000002C
	s_load_dword s8, s[0:1], 0x18                              // 00000000A508: C0020200 00000018
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000A510: C00A0100 00000000
	v_mov_b32_e32 v1, 0                                        // 00000000A518: 7E020280
	s_waitcnt lgkmcnt(0)                                       // 00000000A51C: BF8CC07F
	s_and_b32 s0, s3, 0xffff                                   // 00000000A520: 8600FF03 0000FFFF
	s_mul_i32 s2, s2, s0                                       // 00000000A528: 92020002
	v_add_u32_e32 v2, s2, v0                                   // 00000000A52C: 68040002
	v_cmp_gt_i32_e32 vcc, s8, v2                               // 00000000A530: 7D880408
	v_ashrrev_i32_e32 v3, 31, v2                               // 00000000A534: 2206049F
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000A538: BE80206A
	s_cbranch_execz 6                                          // 00000000A53C: BF880006 <shfl_index+0x58>
	v_mov_b32_e32 v4, s6                                       // 00000000A540: 7E080206
	v_mov_b32_e32 v5, s7                                       // 00000000A544: 7E0A0207
	v_lshl_add_u64 v[4:5], v[2:3], 2, v[4:5]                   // 00000000A548: D2080004 04110502
	global_load_dword v1, v[4:5], off                          // 00000000A550: DC508000 017F0004
	s_or_b64 exec, exec, s[0:1]                                // 00000000A558: 87FE007E
	v_mad_u32_u24 v0, v0, 7, 3                                 // 00000000A55C: D1C30000 020D0F00
	v_mbcnt_lo_u32_b32 v4, -1, 0                               // 00000000A564: D28C0004 000100C1
	v_and_b32_e32 v0, 63, v0                                   // 00000000A56C: 260000BF
	v_mbcnt_hi_u32_b32 v4, -1, v4                              // 00000000A570: D28D0004 000208C1
	v_and_or_b32 v0, v4, 64, v0                                // 00000000A578: D2010000 04018104
	v_lshlrev_b32_e32 v0, 2, v0                                // 00000000A580: 24000082
	s_waitcnt vmcnt(0)                                         // 00000000A584: BF8C0F70
	ds_bpermute_b32 v0, v0, v1                                 // 00000000A588: D87E0000 00000100
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000A590: BE80206A
	s_cbranch_execz 7                                          // 00000000A594: BF880007 <shfl_index+0xb4>
	v_mov_b32_e32 v4, s4                                       // 00000000A598: 7E080204
	v_mov_b32_e32 v5, s5                                       // 00000000A59C: 7E0A0205
	v_lshl_add_u64 v[2:3], v[2:3], 2, v[4:5]                   // 00000000A5A0: D2080002 04110502
	s_waitcnt lgkmcnt(0)                                       // 00000000A5A8: BF8CC07F
	global_store_dword v[2:3], v0, off                         // 00000000A5AC: DC708000 007F0002
	s_endpgm                                                   // 00000000A5B4: BF810000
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

000000000000a600 <ballot_count>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000A600: C00200C0 0000002C
	s_load_dword s8, s[0:1], 0x18                              // 00000000A608: C0020200 00000018
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000A610: C00A0100 00000000
	s_waitcnt lgkmcnt(0)                                       // 00000000A618: BF8CC07F
	s_and_b32 s0, s3, 0xffff                                   // 00000000A61C: 8600FF03 0000FFFF
	s_mul_i32 s2, s2, s0                                       // 00000000A624: 92020002
	v_add_u32_e32 v2, s2, v0                                   // 00000000A628: 68040002
	v_cmp_gt_i32_e32 vcc, s8, v2                               // 00000000A62C: 7D880408
	s_mov_b64 s[0:1], 0                                        // 00000000A630: BE800180
	v_ashrrev_i32_e32 v3, 31, v2                               // 00000000A634: 2206049F
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000A638: BE82206A
	s_cbranch_execz 11                                         // 00000000A63C: BF88000B <ballot_count+0x6c>
	v_mov_b32_e32 v4, s6                                       // 00000000A640: 7E080206
	v_mov_b32_e32 v5, s7                                       // 00000000A644: 7E0A0207
	v_lshl_add_u64 v[4:5], v[2:3], 2, v[4:5]                   // 00000000A648: D2080004 04110502
	global_load_dword v1, v[4:5], off                          // 00000000A650: DC508000 017F0004
	s_waitcnt vmcnt(0)                                         // 00000000A658: BF8C0F70
	v_and_b32_e32 v1, 1, v1                                    // 00000000A65C: 26020281
	v_cmp_eq_u32_e64 s[0:1], 1, v1                             // 00000000A660: D0CA0000 00020281
	s_and_b64 s[0:1], s[0:1], exec                             // 00000000A668: 86807E00
	s_or_b64 exec, exec, s[2:3]                                // 00000000A66C: 87FE027E
	v_cndmask_b32_e64 v1, 0, 1, s[0:1]                         // 00000000A670: D1000001 00010280
	v_cmp_ne_u32_e64 s[0:1], 0, v1                             // 00000000A678: D0CD0000 00020280
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000A680: BE82206A
	s_cbranch_execz 19                                         // 00000000A684: BF880013 <ballot_count+0xd4>
	v_lshlrev_b64 v[0:1], v0, -1                               // 00000000A688: D28F0000 00018300
	v_bfi_b32 v0, v0, 0, s0                                    // 00000000A690: D1CA0000 00010100
	v_bfi_b32 v1, v1, 0, s1                                    // 00000000A698: D1CA0001 00050101
	v_bcnt_u32_b32 v0, v0, 0                                   // 00000000A6A0: D28B0000 00010100
	v_mov_b32_e32 v4, s4                                       // 00000000A6A8: 7E080204
	v_mov_b32_e32 v5, s5                                       // 00000000A6AC: 7E0A0205
	s_bcnt1_i32_b64 s2, s[0:1]                                 // 00000000A6B0: BE820D00
	v_bcnt_u32_b32 v0, v1, v0                                  // 00000000A6B4: D28B0000 00020101
	v_lshl_add_u64 v[2:3], v[2:3], 2, v[4:5]                   // 00000000A6BC: D2080002 04110502
	v_lshl_or_b32 v0, s2, 16, v0                               // 00000000A6C4: D2000000 04012002
	global_store_dword v[2:3], v0, off                         // 00000000A6CC: DC708000 007F0002
	s_endpgm                                                   // 00000000A6D4: BF810000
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

000000000000a700 <packed_f32>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000A700: C00200C0 0000002C
	s_load_dword s4, s[0:1], 0x18                              // 00000000A708: C0020100 00000018
	s_waitcnt lgkmcnt(0)                                       // 00000000A710: BF8CC07F
	s_and_b32 s3, s3, 0xffff                                   // 00000000A714: 8603FF03 0000FFFF
	s_mul_i32 s2, s2, s3                                       // 00000000A71C: 92020302
	v_add_lshl_u32 v0, s2, v0, 1                               // 00000000A720: D1FE0000 02060002
	v_or_b32_e32 v1, 1, v0                                     // 00000000A728: 28020081
	v_cmp_gt_i32_e32 vcc, s4, v1                               // 00000000A72C: 7D880204
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000A730: BE82206A
	s_cbranch_execz 26                                         // 00000000A734: BF88001A <packed_f32+0xa0>
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000A738: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000A740: C0060080 00000010
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000A748: 2202009F
	v_lshlrev_b64 v[0:1], 2, v[0:1]                            // 00000000A74C: D28F0000 00020082
	s_waitcnt lgkmcnt(0)                                       // 00000000A754: BF8CC07F
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[0:1]                   // 00000000A758: D2080002 04010006
	v_lshl_add_u64 v[4:5], s[2:3], 0, v[0:1]                   // 00000000A760: D2080004 04010002
	global_load_dwordx2 v[6:7], v[2:3], off                    // 00000000A768: DC548000 067F0002
	global_load_dwordx2 v[8:9], v[4:5], off                    // 00000000A770: DC548000 087F0004
	v_lshl_add_u64 v[0:1], s[4:5], 0, v[0:1]                   // 00000000A778: D2080000 04010004
	s_waitcnt vmcnt(0)                                         // 00000000A780: BF8C0F70
	v_pk_fma_f32 v[2:3], v[6:7], v[8:9], v[6:7]                // 00000000A784: D3B04002 1C1A1106
	s_nop 0                                                    // 00000000A78C: BF800000
	v_pk_add_f32 v[2:3], v[8:9], v[2:3]                        // 00000000A790: D3B24002 18020508
	global_store_dwordx2 v[0:1], v[2:3], off                   // 00000000A798: DC748000 007F0200
	s_endpgm                                                   // 00000000A7A0: BF810000
	s_nop 0                                                    // 00000000A7A4: BF800000
	s_nop 0                                                    // 00000000A7A8: BF800000
	s_nop 0                                                    // 00000000A7AC: BF800000
	s_nop 0                                                    // 00000000A7B0: BF800000
	s_nop 0                                                    // 00000000A7B4: BF800000
	s_nop 0                                                    // 00000000A7B8: BF800000
	s_nop 0                                                    // 00000000A7BC: BF800000
	s_nop 0                                                    // 00000000A7C0: BF800000
	s_nop 0                                                    // 00000000A7C4: BF800000
	s_nop 0                                                    // 00000000A7C8: BF800000
	s_nop 0                                                    // 00000000A7CC: BF800000
	s_nop 0                                                    // 00000000A7D0: BF800000
	s_nop 0                                                    // 00000000A7D4: BF800000
	s_nop 0                                                    // 00000000A7D8: BF800000
	s_nop 0                                                    // 00000000A7DC: BF800000
	s_nop 0                                                    // 00000000A7E0: BF800000
	s_nop 0                                                    // 00000000A7E4: BF800000
	s_nop 0                                                    // 00000000A7E8: BF800000
	s_nop 0                                                    // 00000000A7EC: BF800000
	s_nop 0                                                    // 00000000A7F0: BF800000
	s_nop 0                                                    // 00000000A7F4: BF800000
	s_nop 0                                                    // 00000000A7F8: BF800000
	s_nop 0                                                    // 00000000A7FC: BF800000

000000000000a800 <divide>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000A800: C00200C0 0000002C
	s_load_dword s4, s[0:1], 0x18                              // 00000000A808: C0020100 00000018
	s_waitcnt lgkmcnt(0)                                       // 00000000A810: BF8CC07F
	s_and_b32 s3, s3, 0xffff                                   // 00000000A814: 8603FF03 0000FFFF
	s_mul_i32 s2, s2, s3                                       // 00000000A81C: 92020302
	v_add_u32_e32 v0, s2, v0                                   // 00000000A820: 68000002
	v_cmp_gt_i32_e32 vcc, s4, v0                               // 00000000A824: 7D880004
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000A828: BE82206A
	s_cbranch_execz 78                                         // 00000000A82C: BF88004E <divide+0x168>
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000A830: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000A838: C0060080 00000010
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000A840: 2202009F
	v_lshlrev_b64 v[2:3], 2, v[0:1]                            // 00000000A844: D28F0002 00020082
	v_lshlrev_b32_e32 v0, 1, v0                                // 00000000A84C: 24000081
	s_waitcnt lgkmcnt(0)                                       // 00000000A850: BF8CC07F
	v_lshl_add_u64 v[4:5], s[6:7], 0, v[2:3]                   // 00000000A854: D2080004 04090006
	v_lshl_add_u64 v[2:3], s[2:3], 0, v[2:3]                   // 00000000A85C: D2080002 04090002
	global_load_dword v6, v[4:5], off                          // 00000000A864: DC508000 067F0004
	global_load_dword v7, v[2:3], off                          // 00000000A86C: DC508000 077F0002
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000A874: 2202009F
	v_mov_b32_e32 v2, s4                                       // 00000000A878: 7E040204
	v_mov_b32_e32 v3, s5                                       // 00000000A87C: 7E060205
	s_mov_b32 s2, 0xf800000                                    // 00000000A880: BE8200FF 0F800000
	s_mov_b32 s3, 0x4f800000                                   // 00000000A888: BE8300FF 4F800000
	v_lshl_add_u64 v[0:1], v[0:1], 2, v[2:3]                   // 00000000A890: D2080000 04090500
	v_mov_b32_e32 v4, 0x260                                    // 00000000A898: 7E0802FF 00000260
	s_waitcnt vmcnt(1)                                         // 00000000A8A0: BF8C0F71
	v_mul_f32_e64 v3, |v6|, s3                                 // 00000000A8A4: D1050103 00000706
	s_waitcnt vmcnt(0)                                         // 00000000A8AC: BF8C0F70
	v_div_scale_f32 v2, s[0:1], v7, v7, v6                     // 00000000A8B0: D1E00002 041A0F07
	v_cmp_lt_f32_e64 s[0:1], |v6|, s2                          // 00000000A8B8: D0410100 00000506
	v_rcp_f32_e32 v5, v2                                       // 00000000A8C0: 7E0A4502
	v_div_scale_f32 v9, vcc, v6, v7, v6                        // 00000000A8C4: D1E06A09 041A0F06
	v_cndmask_b32_e64 v3, |v6|, v3, s[0:1]                     // 00000000A8CC: D1000103 00020706
	v_sqrt_f32_e32 v8, v3                                      // 00000000A8D4: 7E104F03
	v_fma_f32 v10, -v2, v5, 1.0                                // 00000000A8D8: D1CB000A 23CA0B02
	v_fmac_f32_e32 v5, v10, v5                                 // 00000000A8E0: 760A0B0A
	v_mul_f32_e32 v12, v9, v5                                  // 00000000A8E4: 0A180B09
	v_add_u32_e32 v10, -1, v8                                  // 00000000A8E8: 681410C1
	v_add_u32_e32 v11, 1, v8                                   // 00000000A8EC: 68161081
	v_fma_f32 v13, -v10, v8, v3                                // 00000000A8F0: D1CB000D 240E110A
	v_fma_f32 v14, -v11, v8, v3                                // 00000000A8F8: D1CB000E 240E110B
	v_cmp_ge_f32_e64 s[2:3], 0, v13                            // 00000000A900: D0460002 00021A80
	v_fma_f32 v15, -v2, v12, v9                                // 00000000A908: D1CB000F 24261902
	v_fmac_f32_e32 v12, v15, v5                                // 00000000A910: 76180B0F
	v_cndmask_b32_e64 v8, v8, v10, s[2:3]                      // 00000000A914: D1000008 000A1508
	v_cmp_lt_f32_e64 s[2:3], 0, v14                            // 00000000A91C: D0410002 00021C80
	v_fma_f32 v2, -v2, v12, v9                                 // 00000000A924: D1CB0002 24261902
	v_div_fmas_f32 v2, v2, v5, v12                             // 00000000A92C: D1E20002 04320B02
	v_cndmask_b32_e64 v8, v8, v11, s[2:3]                      // 00000000A934: D1000008 000A1708
	v_mul_f32_e32 v9, 0x37800000, v8                           // 00000000A93C: 0A1210FF 37800000
	v_cndmask_b32_e64 v5, v8, v9, s[0:1]                       // 00000000A944: D1000005 00021308
	v_cmp_class_f32_e32 vcc, v3, v4                            // 00000000A94C: 7C200903
	v_div_fixup_f32 v2, v2, v7, v6                             // 00000000A950: D1DE0002 041A0F02
	s_nop 0                                                    // 00000000A958: BF800000
	v_cndmask_b32_e32 v3, v5, v3, vcc                          // 00000000A95C: 00060705
	global_store_dwordx2 v[0:1], v[2:3], off                   // 00000000A960: DC748000 007F0200
	s_endpgm                                                   // 00000000A968: BF810000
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

000000000000aa00 <count_zeros>:
	s_load_dword s4, s[0:1], 0x2c                              // 00000000AA00: C0020100 0000002C
	s_load_dword s3, s[0:1], 0x18                              // 00000000AA08: C00200C0 00000018
	s_waitcnt lgkmcnt(0)                                       // 00000000AA10: BF8CC07F
	s_and_b32 s4, s4, 0xffff                                   // 00000000AA14: 8604FF04 0000FFFF
	s_mul_i32 s4, s2, s4                                       // 00000000AA1C: 92040402
	v_add_u32_e32 v0, s4, v0                                   // 00000000AA20: 68000004
	v_cmp_gt_i32_e32 vcc, s3, v0                               // 00000000AA24: 7D880003
	s_and_saveexec_b64 s[4:5], vcc                             // 00000000AA28: BE84206A
	s_cbranch_execz 22                                         // 00000000AA2C: BF880016 <count_zeros+0x88>
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000AA30: C00A0100 00000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000AA38: 2202009F
	v_lshlrev_b64 v[0:1], 2, v[0:1]                            // 00000000AA3C: D28F0000 00020082
	s_add_i32 s3, s3, s2                                       // 00000000AA44: 81030203
	s_flbit_i32_b32 s0, s3                                     // 00000000AA48: BE801203
	s_waitcnt lgkmcnt(0)                                       // 00000000AA4C: BF8CC07F
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[0:1]                   // 00000000AA50: D2080002 04010006
	global_load_dword v2, v[2:3], off                          // 00000000AA58: DC508000 027F0002
	s_min_u32 s0, s0, 32                                       // 00000000AA60: 8380A000
	v_lshl_add_u64 v[0:1], s[4:5], 0, v[0:1]                   // 00000000AA64: D2080000 04010004
	s_waitcnt vmcnt(0)                                         // 00000000AA6C: BF8C0F70
	v_ffbh_u32_e32 v2, v2                                      // 00000000AA70: 7E045B02
	v_min_u32_e32 v2, 32, v2                                   // 00000000AA74: 1C0404A0
	v_lshl_or_b32 v2, v2, 8, s0                                // 00000000AA78: D2000002 00011102
	global_store_dword v[0:1], v2, off                         // 00000000AA80: DC708000 007F0200
	s_endpgm                                                   // 00000000AA88: BF810000
	s_nop 0                                                    // 00000000AA8C: BF800000
	s_nop 0                                                    // 00000000AA90: BF800000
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

000000000000ab00 <block_sum>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000AB00: C00200C0 0000002C
	s_load_dword s9, s[0:1], 0x18                              // 00000000AB08: C0020240 00000018
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000AB10: C00A0100 00000000
	v_mov_b32_e32 v1, 0                                        // 00000000AB18: 7E020280
	s_waitcnt lgkmcnt(0)                                       // 00000000AB1C: BF8CC07F
	s_and_b32 s8, s3, 0xffff                                   // 00000000AB20: 8608FF03 0000FFFF
	s_mul_i32 s0, s2, s8                                       // 00000000AB28: 92000802
	v_add_u32_e32 v2, s0, v0                                   // 00000000AB2C: 68040000
	v_cmp_gt_i32_e32 vcc, s9, v2                               // 00000000AB30: 7D880409
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000AB34: BE80206A
	s_cbranch_execz 7                                          // 00000000AB38: BF880007 <block_sum+0x58>
	v_mov_b32_e32 v4, s6                                       // 00000000AB3C: 7E080206
	v_mov_b32_e32 v5, s7                                       // 00000000AB40: 7E0A0207
	v_ashrrev_i32_e32 v3, 31, v2                               // 00000000AB44: 2206049F
	v_lshl_add_u64 v[2:3], v[2:3], 2, v[4:5]                   // 00000000AB48: D2080002 04110502
	global_load_dword v1, v[2:3], off                          // 00000000AB50: DC508000 017F0002
	s_or_b64 exec, exec, s[0:1]                                // 00000000AB58: 87FE007E
	v_mbcnt_lo_u32_b32 v2, -1, 0                               // 00000000AB5C: D28C0002 000100C1
	v_mbcnt_hi_u32_b32 v2, -1, v2                              // 00000000AB64: D28D0002 000204C1
	v_mov_b32_e32 v3, 0x80                                     // 00000000AB6C: 7E0602FF 00000080
	v_lshl_or_b32 v3, v2, 2, v3                                // 00000000AB74: D2000003 040D0502
	s_waitcnt vmcnt(0)                                         // 00000000AB7C: BF8C0F70
	ds_bpermute_b32 v3, v3, v1                                 // 00000000AB80: D87E0000 03000103
	v_and_b32_e32 v4, 63, v2                                   // 00000000AB88: 260804BF
	v_cmp_gt_u32_e32 vcc, 48, v4                               // 00000000AB8C: 7D9808B0
	s_waitcnt lgkmcnt(0)                                       // 00000000AB90: BF8CC07F
	v_add_u32_e32 v1, v3, v1                                   // 00000000AB94: 68020303
	v_cndmask_b32_e64 v5, 0, 16, vcc                           // 00000000AB98: D1000005 01A92080
	v_add_lshl_u32 v3, v5, v2, 2                               // 00000000ABA0: D1FE0003 020A0505
	ds_bpermute_b32 v3, v3, v1                                 // 00000000ABA8: D87E0000 03000103
	v_cmp_gt_u32_e32 vcc, 56, v4                               // 00000000ABB0: 7D9808B8
	s_waitcnt lgkmcnt(0)                                       // 00000000ABB4: BF8CC07F
	v_add_u32_e32 v1, v3, v1                                   // 00000000ABB8: 68020303
	v_cndmask_b32_e64 v5, 0, 8, vcc                            // 00000000ABBC: D1000005 01A91080
	v_add_lshl_u32 v5, v5, v2, 2                               // 00000000ABC4: D1FE0005 020A0505
	ds_bpermute_b32 v3, v5, v1                                 // 00000000ABCC: D87E0000 03000105
	v_cmp_gt_u32_e32 vcc, 60, v4                               // 00000000ABD4: 7D9808BC
	s_waitcnt lgkmcnt(0)                                       // 00000000ABD8: BF8CC07F
	v_add_u32_e32 v1, v3, v1                                   // 00000000ABDC: 68020303
	v_cndmask_b32_e64 v5, 0, 4, vcc                            // 00000000ABE0: D1000005 01A90880
	v_add_lshl_u32 v5, v5, v2, 2                               // 00000000ABE8: D1FE0005 020A0505
	ds_bpermute_b32 v3, v5, v1                                 // 00000000ABF0: D87E0000 03000105
	v_cmp_gt_u32_e32 vcc, 62, v4                               // 00000000ABF8: 7D9808BE
	s_waitcnt lgkmcnt(0)                                       // 00000000ABFC: BF8CC07F
	v_add_u32_e32 v1, v3, v1                                   // 00000000AC00: 68020303
	v_cndmask_b32_e64 v5, 0, 2, vcc                            // 00000000AC04: D1000005 01A90480
	v_add_lshl_u32 v5, v5, v2, 2                               // 00000000AC0C: D1FE0005 020A0505
	ds_bpermute_b32 v3, v5, v1                                 // 00000000AC14: D87E0000 03000105
	v_cmp_ne_u32_e32 vcc, 63, v4                               // 00000000AC1C: 7D9A08BF
	s_waitcnt lgkmcnt(0)                                       // 00000000AC20: BF8CC07F
	v_add_u32_e32 v1, v3, v1                                   // 00000000AC24: 68020303
	v_addc_co_u32_e32 v2, vcc, 0, v2, vcc                      // 00000000AC28: 38040480
	v_lshlrev_b32_e32 v2, 2, v2                                // 00000000AC2C: 24040482
	ds_bpermute_b32 v2, v2, v1                                 // 00000000AC30: D87E0000 02000102
	v_and_b32_e32 v3, 63, v0                                   // 00000000AC38: 260600BF
	v_cmp_eq_u32_e32 vcc, 0, v3                                // 00000000AC3C: 7D940680
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000AC40: BE80206A
	s_cbranch_execz 5                                          // 00000000AC44: BF880005 <block_sum+0x15c>
	s_waitcnt lgkmcnt(0)                                       // 00000000AC48: BF8CC07F
	v_add_u32_e32 v1, v2, v1                                   // 00000000AC4C: 68020302
	v_lshrrev_b32_e32 v2, 4, v0                                // 00000000AC50: 20040084
	ds_write_b32 v2, v1                                        // 00000000AC54: D81A0000 00000102
	s_or_b64 exec, exec, s[0:1]                                // 00000000AC5C: 87FE007E
	v_cmp_eq_u32_e32 vcc, 0, v0                                // 00000000AC60: 7D940080
	s_waitcnt lgkmcnt(0)                                       // 00000000AC64: BF8CC07F
	s_barrier                                                  // 00000000AC68: BF8A0000
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000AC6C: BE80206A
	s_cbranch_execz 136                                        // 00000000AC70: BF880088 <block_sum+0x394>
	s_mov_b32 s3, 0                                            // 00000000AC74: BE830080
	s_cmp_eq_u32 s8, 0                                         // 00000000AC78: BF068008
	v_mov_b32_e32 v4, 0                                        // 00000000AC7C: 7E080280
	v_mov_b32_e32 v0, 0                                        // 00000000AC80: 7E000280
	s_cbranch_scc1 126                                         // 00000000AC84: BF85007E <block_sum+0x380>
	s_add_i32 s0, s8, 63                                       // 00000000AC88: 8100BF08
	s_lshr_b32 s6, s0, 6                                       // 00000000AC8C: 8F068600
	s_cmpk_lt_u32 s8, 0xc1                                     // 00000000AC90: B60800C1
	s_cbranch_scc1 79                                          // 00000000AC94: BF85004F <block_sum+0x2d4>
	s_add_i32 s8, s6, -4                                       // 00000000AC98: 8108C406
	s_lshr_b32 s7, s8, 2                                       // 00000000AC9C: 8F078208
	s_add_i32 s7, s7, 1                                        // 00000000ACA0: 81078107
	s_mov_b32 s0, 0                                            // 00000000ACA4: BE800080
	s_cmp_lt_u32 s8, 28                                        // 00000000ACA8: BF0A9C08
	s_cbranch_scc1 77                                          // 00000000ACAC: BF85004D <block_sum+0x2e4>
	s_and_b32 s1, s7, 0x7ffffff8                               // 00000000ACB0: 8601FF07 7FFFFFF8
	s_mov_b32 s8, 0                                            // 00000000ACB8: BE880080
	v_mov_b32_e32 v3, 0                                        // 00000000ACBC: 7E060280
	v_mov_b32_e32 v2, 0                                        // 00000000ACC0: 7E040280
	v_mov_b32_e32 v1, 0                                        // 00000000ACC4: 7E020280
	v_mov_b32_e32 v0, 0                                        // 00000000ACC8: 7E000280
	v_mov_b32_e32 v5, s8                                       // 00000000ACCC: 7E0A0208
	ds_read_b128 v[6:9], v5                                    // 00000000ACD0: D9FE0000 06000005
	ds_read_b128 v[10:13], v5 offset:16                        // 00000000ACD8: D9FE0010 0A000005
	ds_read_b128 v[14:17], v5 offset:32                        // 00000000ACE0: D9FE0020 0E000005
	ds_read_b128 v[18:21], v5 offset:48                        // 00000000ACE8: D9FE0030 12000005
	ds_read_b128 v[22:25], v5 offset:64                        // 00000000ACF0: D9FE0040 16000005
	ds_read_b128 v[26:29], v5 offset:80                        // 00000000ACF8: D9FE0050 1A000005
	ds_read_b128 v[30:33], v5 offset:96                        // 00000000AD00: D9FE0060 1E000005
	ds_read_b128 v[34:37], v5 offset:112                       // 00000000AD08: D9FE0070 22000005
	s_waitcnt lgkmcnt(7)                                       // 00000000AD10: BF8CC77F
	v_add_u32_e32 v2, v6, v2                                   // 00000000AD14: 68040506
	v_add_u32_e32 v3, v7, v3                                   // 00000000AD18: 68060707
	v_add_u32_e32 v0, v8, v0                                   // 00000000AD1C: 68000108
	v_add_u32_e32 v1, v9, v1                                   // 00000000AD20: 68020309
	s_waitcnt lgkmcnt(6)                                       // 00000000AD24: BF8CC67F
	v_add_u32_e32 v3, v11, v3                                  // 00000000AD28: 6806070B
	v_add_u32_e32 v2, v10, v2                                  // 00000000AD2C: 6804050A
	v_add_u32_e32 v1, v13, v1                                  // 00000000AD30: 6802030D
	v_add_u32_e32 v0, v12, v0                                  // 00000000AD34: 6800010C
	s_waitcnt lgkmcnt(5)                                       // 00000000AD38: BF8CC57F
	v_add_u32_e32 v2, v14, v2                                  // 00000000AD3C: 6804050E
	v_add_u32_e32 v3, v15, v3                                  // 00000000AD40: 6806070F
	v_add_u32_e32 v0, v16, v0                                  // 00000000AD44: 68000110
	v_add_u32_e32 v1, v17, v1                                  // 00000000AD48: 68020311
	s_waitcnt lgkmcnt(4)                                       // 00000000AD4C: BF8CC47F
	v_add_u32_e32 v3, v19, v3                                  // 00000000AD50: 68060713
	v_add_u32_e32 v2, v18, v2                                  // 00000000AD54: 68040512
	v_add_u32_e32 v1, v21, v1                                  // 00000000AD58: 68020315
	v_add_u32_e32 v0, v20, v0                                  // 00000000AD5C: 68000114
	s_waitcnt lgkmcnt(3)                                       // 00000000AD60: BF8CC37F
	v_add_u32_e32 v2, v22, v2                                  // 00000000AD64: 68040516
	v_add_u32_e32 v3, v23, v3                                  // 00000000AD68: 68060717
	v_add_u32_e32 v0, v24, v0                                  // 00000000AD6C: 68000118
	v_add_u32_e32 v1, v25, v1                                  // 00000000AD70: 68020319
	s_waitcnt lgkmcnt(2)                                       // 00000000AD74: BF8CC27F
	v_add_u32_e32 v3, v27, v3                                  // 00000000AD78: 6806071B
	v_add_u32_e32 v2, v26, v2                                  // 00000000AD7C: 6804051A
	v_add_u32_e32 v1, v29, v1                                  // 00000000AD80: 6802031D
	v_add_u32_e32 v0, v28, v0                                  // 00000000AD84: 6800011C
	s_add_i32 s0, s0, 32                                       // 00000000AD88: 8100A000
	s_addk_i32 s8, 0x80                                        // 00000000AD8C: B7080080
	s_add_i32 s1, s1, -8                                       // 00000000AD90: 8101C801
	s_waitcnt lgkmcnt(1)                                       // 00000000AD94: BF8CC17F
	v_add_u32_e32 v2, v30, v2                                  // 00000000AD98: 6804051E
	v_add_u32_e32 v3, v31, v3                                  // 00000000AD9C: 6806071F
	v_add_u32_e32 v0, v32, v0                                  // 00000000ADA0: 68000120
	v_add_u32_e32 v1, v33, v1                                  // 00000000ADA4: 68020321
	s_cmp_lg_u32 s1, 0                                         // 00000000ADA8: BF078001
	s_waitcnt lgkmcnt(0)                                       // 00000000ADAC: BF8CC07F
	v_add_u32_e32 v3, v35, v3                                  // 00000000ADB0: 68060723
	v_add_u32_e32 v2, v34, v2                                  // 00000000ADB4: 68040522
	v_add_u32_e32 v1, v37, v1                                  // 00000000ADB8: 68020325
	v_add_u32_e32 v0, v36, v0                                  // 00000000ADBC: 68000124
	s_cbranch_scc1 65474                                       // 00000000ADC0: BF85FFC2 <block_sum+0x1cc>
	s_and_b32 s1, s7, 7                                        // 00000000ADC4: 86018707
	s_cmp_eq_u32 s1, 0                                         // 00000000ADC8: BF068001
	s_cbranch_scc0 11                                          // 00000000ADCC: BF84000B <block_sum+0x2fc>
	s_branch 23                                                // 00000000ADD0: BF820017 <block_sum+0x330>
	v_mov_b32_e32 v0, 0                                        // 00000000ADD4: 7E000280
	s_mov_b32 s7, 0                                            // 00000000ADD8: BE870080
	s_cbranch_execnz 29                                        // 00000000ADDC: BF89001D <block_sum+0x354>
	s_branch 39                                                // 00000000ADE0: BF820027 <block_sum+0x380>
	s_mov_b32 s1, s0                                           // 00000000ADE4: BE810000
	v_mov_b64_e32 v[0:1], s[0:1]                               // 00000000ADE8: 7E007000
	v_mov_b64_e32 v[2:3], s[0:1]                               // 00000000ADEC: 7E047000
	s_and_b32 s1, s7, 7                                        // 00000000ADF0: 86018707
	s_cmp_eq_u32 s1, 0                                         // 00000000ADF4: BF068001
	s_cbranch_scc1 13                                          // 00000000ADF8: BF85000D <block_sum+0x330>
	s_lshl_b32 s0, s0, 2                                       // 00000000ADFC: 8E008200
	v_mov_b32_e32 v5, s0                                       // 00000000AE00: 7E0A0200
	ds_read_b128 v[6:9], v5                                    // 00000000AE04: D9FE0000 06000005
	s_add_i32 s0, s0, 16                                       // 00000000AE0C: 81009000
	s_add_i32 s1, s1, -1                                       // 00000000AE10: 8101C101
	s_cmp_lg_u32 s1, 0                                         // 00000000AE14: BF078001
	s_waitcnt lgkmcnt(0)                                       // 00000000AE18: BF8CC07F
	v_add_u32_e32 v3, v7, v3                                   // 00000000AE1C: 68060707
	v_add_u32_e32 v2, v6, v2                                   // 00000000AE20: 68040506
	v_add_u32_e32 v1, v9, v1                                   // 00000000AE24: 68020309
	v_add_u32_e32 v0, v8, v0                                   // 00000000AE28: 68000108
	s_cbranch_scc1 65524                                       // 00000000AE2C: BF85FFF4 <block_sum+0x300>
	s_and_b32 s7, s6, 0x7fc                                    // 00000000AE30: 8607FF06 000007FC
	v_add_u32_e32 v1, v1, v3                                   // 00000000AE38: 68020701
	v_add_u32_e32 v0, v0, v2                                   // 00000000AE3C: 68000500
	s_cmp_lg_u32 s6, s7                                        // 00000000AE40: BF070706
	v_add_u32_e32 v0, v0, v1                                   // 00000000AE44: 68000300
	s_cselect_b64 s[0:1], -1, 0                                // 00000000AE48: 858080C1
	s_and_b64 vcc, exec, s[0:1]                                // 00000000AE4C: 86EA007E
	s_cbranch_vccz 11                                          // 00000000AE50: BF86000B <block_sum+0x380>
	s_sub_i32 s0, s6, s7                                       // 00000000AE54: 81800706
	s_lshl_b32 s1, s7, 2                                       // 00000000AE58: 8E018207
	v_mov_b32_e32 v1, s1                                       // 00000000AE5C: 7E020201
	ds_read_b32 v1, v1                                         // 00000000AE60: D86C0000 01000001
	s_add_i32 s0, s0, -1                                       // 00000000AE68: 8100C100
	s_add_i32 s1, s1, 4                                        // 00000000AE6C: 81018401
	s_cmp_eq_u32 s0, 0                                         // 00000000AE70: BF068000
	s_waitcnt lgkmcnt(0)                                       // 00000000AE74: BF8CC07F
	v_add_u32_e32 v0, v1, v0                                   // 00000000AE78: 68000101
	s_cbranch_scc0 65527                                       // 00000000AE7C: BF84FFF7 <block_sum+0x35c>
	s_lshl_b64 s[0:1], s[2:3], 2                               // 00000000AE80: 8E808202
	s_add_u32 s0, s4, s0                                       // 00000000AE84: 80000004
	s_addc_u32 s1, s5, s1                                      // 00000000AE88: 82010105
	global_store_dword v4, v0, s[0:1]                          // 00000000AE8C: DC708000 00000004
	s_endpgm                                                   // 00000000AE94: BF810000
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

000000000000af00 <lds_histogram>:
	v_cmp_gt_u32_e32 vcc, 16, v0                               // 00000000AF00: 7D980090
	v_lshlrev_b32_e32 v1, 2, v0                                // 00000000AF04: 24020082
	s_and_saveexec_b64 s[4:5], vcc                             // 00000000AF08: BE84206A
	v_mov_b32_e32 v2, 0                                        // 00000000AF0C: 7E040280
	ds_write_b32 v1, v2                                        // 00000000AF10: D81A0000 00000201
	s_or_b64 exec, exec, s[4:5]                                // 00000000AF18: 87FE047E
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000AF1C: C00A0100 00000000
	s_load_dword s3, s[0:1], 0x2c                              // 00000000AF24: C00200C0 0000002C
	s_load_dword s8, s[0:1], 0x18                              // 00000000AF2C: C0020200 00000018
	s_waitcnt lgkmcnt(0)                                       // 00000000AF34: BF8CC07F
	s_barrier                                                  // 00000000AF38: BF8A0000
	s_and_b32 s0, s3, 0xffff                                   // 00000000AF3C: 8600FF03 0000FFFF
	s_mul_i32 s0, s2, s0                                       // 00000000AF44: 92000002
	v_add_u32_e32 v2, s0, v0                                   // 00000000AF48: 68040000
	v_cmp_gt_i32_e64 s[0:1], s8, v2                            // 00000000AF4C: D0C40000 00020408
	s_and_saveexec_b64 s[8:9], s[0:1]                          // 00000000AF54: BE882000
	s_cbranch_execz 13                                         // 00000000AF58: BF88000D <lds_histogram+0x90>
	v_mov_b32_e32 v4, s6                                       // 00000000AF5C: 7E080206
	v_mov_b32_e32 v5, s7                                       // 00000000AF60: 7E0A0207
	v_ashrrev_i32_e32 v3, 31, v2                               // 00000000AF64: 2206049F
	v_lshl_add_u64 v[2:3], v[2:3], 2, v[4:5]                   // 00000000AF68: D2080002 04110502
	global_load_dword v2, v[2:3], off                          // 00000000AF70: DC508000 027F0002
	v_mov_b32_e32 v3, 1                                        // 00000000AF78: 7E060281
	s_waitcnt vmcnt(0)                                         // 00000000AF7C: BF8C0F70
	v_and_b32_e32 v2, 15, v2                                   // 00000000AF80: 2604048F
	v_lshlrev_b32_e32 v2, 2, v2                                // 00000000AF84: 24040482
	ds_add_u32 v2, v3                                          // 00000000AF88: D8000000 00000302
	s_or_b64 exec, exec, s[8:9]                                // 00000000AF90: 87FE087E
	s_waitcnt lgkmcnt(0)                                       // 00000000AF94: BF8CC07F
	s_barrier                                                  // 00000000AF98: BF8A0000
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000AF9C: BE80206A
	s_cbranch_execz 12                                         // 00000000AFA0: BF88000C <lds_histogram+0xd4>
	ds_read_b32 v4, v1                                         // 00000000AFA4: D86C0000 04000001
	v_mov_b32_e32 v2, s4                                       // 00000000AFAC: 7E040204
	v_mov_b32_e32 v3, s5                                       // 00000000AFB0: 7E060205
	v_lshl_or_b32 v0, s2, 4, v0                                // 00000000AFB4: D2000000 04010802
	v_mov_b32_e32 v1, 0                                        // 00000000AFBC: 7E020280
	v_lshl_add_u64 v[0:1], v[0:1], 2, v[2:3]                   // 00000000AFC0: D2080000 04090500
	s_waitcnt lgkmcnt(0)                                       // 00000000AFC8: BF8CC07F
	global_store_dword v[0:1], v4, off                         // 00000000AFCC: DC708000 007F0400
	s_endpgm                                                   // 00000000AFD4: BF810000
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

000000000000b000 <welford>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000B000: C00200C0 0000002C
	s_load_dword s8, s[0:1], 0x18                              // 00000000B008: C0020200 00000018
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000B010: C00A0100 00000000
	v_mov_b32_e32 v3, 0                                        // 00000000B018: 7E060280
	v_mov_b32_e32 v2, 0                                        // 00000000B01C: 7E040280
	s_waitcnt lgkmcnt(0)                                       // 00000000B020: BF8CC07F
	s_and_b32 s3, s3, 0xffff                                   // 00000000B024: 8603FF03 0000FFFF
	s_mul_i32 s9, s2, s3                                       // 00000000B02C: 92090302
	v_add_u32_e32 v4, s9, v0                                   // 00000000B030: 68080009
	v_cmp_gt_i32_e32 vcc, s8, v4                               // 00000000B034: 7D880808
	s_and_saveexec_b64 s[8:9], vcc                             // 00000000B038: BE88206A
	s_cbranch_execz 8                                          // 00000000B03C: BF880008 <welford+0x60>
	v_mov_b32_e32 v2, s6                                       // 00000000B040: 7E040206
	v_mov_b32_e32 v3, s7                                       // 00000000B044: 7E060207
	v_ashrrev_i32_e32 v5, 31, v4                               // 00000000B048: 220A089F
	v_lshl_add_u64 v[2:3], v[4:5], 2, v[2:3]                   // 00000000B04C: D2080002 04090504
	global_load_dword v2, v[2:3], off                          // 00000000B054: DC508000 027F0002
	v_mov_b32_e32 v3, 1.0                                      // 00000000B05C: 7E0602F2
	s_or_b64 exec, exec, s[8:9]                                // 00000000B060: 87FE087E
	v_mbcnt_lo_u32_b32 v1, -1, 0                               // 00000000B064: D28C0001 000100C1
	v_mbcnt_hi_u32_b32 v8, -1, v1                              // 00000000B06C: D28D0008 000202C1
	v_mov_b32_e32 v1, 0x80                                     // 00000000B074: 7E0202FF 00000080
	v_lshl_or_b32 v5, v8, 2, v1                                // 00000000B07C: D2000005 04050508
	ds_bpermute_b32 v1, v5, v3                                 // 00000000B084: D87E0000 01000305
	v_and_b32_e32 v10, 63, v8                                  // 00000000B08C: 261410BF
	s_waitcnt vmcnt(0)                                         // 00000000B090: BF8C0F70
	ds_bpermute_b32 v9, v5, v2                                 // 00000000B094: D87E0000 09000205
	s_waitcnt lgkmcnt(1)                                       // 00000000B09C: BF8CC17F
	v_add_f32_e32 v6, v3, v1                                   // 00000000B0A0: 020C0303
	v_div_scale_f32 v4, s[6:7], v6, v6, v1                     // 00000000B0A4: D1E00604 04060D06
	v_rcp_f32_e32 v7, v4                                       // 00000000B0AC: 7E0E4504
	v_div_scale_f32 v11, vcc, v1, v6, v1                       // 00000000B0B0: D1E06A0B 04060D01
	s_waitcnt lgkmcnt(0)                                       // 00000000B0B8: BF8CC07F
	v_sub_f32_e32 v9, v9, v2                                   // 00000000B0BC: 04120509
	v_fma_f32 v12, -v4, v7, 1.0                                // 00000000B0C0: D1CB000C 23CA0F04
	v_fmac_f32_e32 v7, v12, v7                                 // 00000000B0C8: 760E0F0C
	v_mul_f32_e32 v12, v11, v7                                 // 00000000B0CC: 0A180F0B
	v_fma_f32 v13, -v4, v12, v11                               // 00000000B0D0: D1CB000D 242E1904
	v_fmac_f32_e32 v12, v13, v7                                // 00000000B0D8: 76180F0D
	v_fma_f32 v4, -v4, v12, v11                                // 00000000B0DC: D1CB0004 242E1904
	v_div_fmas_f32 v4, v4, v7, v12                             // 00000000B0E4: D1E20004 04320F04
	v_div_fixup_f32 v1, v4, v6, v1                             // 00000000B0EC: D1DE0001 04060D04
	v_cmp_neq_f32_e32 vcc, 0, v6                               // 00000000B0F4: 7C9A0C80
	s_nop 1                                                    // 00000000B0F8: BF800001
	v_cndmask_b32_e32 v4, 0, v1, vcc                           // 00000000B0FC: 00080280
	v_cmp_gt_u32_e32 vcc, 48, v10                              // 00000000B100: 7D9814B0
	v_fmac_f32_e32 v2, v9, v4                                  // 00000000B104: 76040909
	v_mul_f32_e32 v9, v9, v9                                   // 00000000B108: 0A121309
	v_cndmask_b32_e64 v1, 0, 16, vcc                           // 00000000B10C: D1000001 01A92080
	v_add_lshl_u32 v1, v1, v8, 2                               // 00000000B114: D1FE0001 020A1101
	ds_bpermute_b32 v7, v1, v6                                 // 00000000B11C: D87E0000 07000601
	v_mul_f32_e32 v3, v3, v9                                   // 00000000B124: 0A061303
	v_fma_f32 v3, v3, v4, 0                                    // 00000000B128: D1CB0003 02020903
	ds_bpermute_b32 v4, v1, v2                                 // 00000000B130: D87E0000 04000201
	ds_bpermute_b32 v13, v1, v3                                // 00000000B138: D87E0000 0D000301
	s_waitcnt lgkmcnt(2)                                       // 00000000B140: BF8CC27F
	v_add_f32_e32 v9, v6, v7                                   // 00000000B144: 02120F06
	v_div_scale_f32 v11, s[6:7], v9, v9, v7                    // 00000000B148: D1E0060B 041E1309
	v_rcp_f32_e32 v12, v11                                     // 00000000B150: 7E18450B
	s_waitcnt lgkmcnt(0)                                       // 00000000B154: BF8CC07F
	v_add_f32_e32 v3, v3, v13                                  // 00000000B158: 02061B03
	v_fma_f32 v14, -v11, v12, 1.0                              // 00000000B15C: D1CB000E 23CA190B
	v_fmac_f32_e32 v12, v14, v12                               // 00000000B164: 7618190E
	v_div_scale_f32 v14, vcc, v7, v9, v7                       // 00000000B168: D1E06A0E 041E1307
	v_mul_f32_e32 v15, v14, v12                                // 00000000B170: 0A1E190E
	v_fma_f32 v16, -v11, v15, v14                              // 00000000B174: D1CB0010 243A1F0B
	v_fmac_f32_e32 v15, v16, v12                               // 00000000B17C: 761E1910
	v_fma_f32 v11, -v11, v15, v14                              // 00000000B180: D1CB000B 243A1F0B
	v_div_fmas_f32 v11, v11, v12, v15                          // 00000000B188: D1E2000B 043E190B
	v_div_fixup_f32 v7, v11, v9, v7                            // 00000000B190: D1DE0007 041E130B
	v_cmp_neq_f32_e32 vcc, 0, v9                               // 00000000B198: 7C9A1280
	v_sub_f32_e32 v11, v4, v2                                  // 00000000B19C: 04160504
	s_nop 0                                                    // 00000000B1A0: BF800000
	v_cndmask_b32_e32 v7, 0, v7, vcc                           // 00000000B1A4: 000E0E80
	v_cmp_gt_u32_e32 vcc, 56, v10                              // 00000000B1A8: 7D9814B8
	v_fmac_f32_e32 v2, v11, v7                                 // 00000000B1AC: 76040F0B
	v_mul_f32_e32 v11, v11, v11                                // 00000000B1B0: 0A16170B
	v_cndmask_b32_e64 v4, 0, 8, vcc                            // 00000000B1B4: D1000004 01A91080
	v_add_lshl_u32 v4, v4, v8, 2                               // 00000000B1BC: D1FE0004 020A1104
	ds_bpermute_b32 v12, v4, v9                                // 00000000B1C4: D87E0000 0C000904
	v_mul_f32_e32 v6, v6, v11                                  // 00000000B1CC: 0A0C1706
	v_fmac_f32_e32 v3, v6, v7                                  // 00000000B1D0: 76060F06
	ds_bpermute_b32 v6, v4, v2                                 // 00000000B1D4: D87E0000 06000204
	ds_bpermute_b32 v7, v4, v3                                 // 00000000B1DC: D87E0000 07000304
	s_waitcnt lgkmcnt(2)                                       // 00000000B1E4: BF8CC27F
	v_add_f32_e32 v11, v9, v12                                 // 00000000B1E8: 02161909
	v_div_scale_f32 v13, s[6:7], v11, v11, v12                 // 00000000B1EC: D1E0060D 0432170B
	v_rcp_f32_e32 v14, v13                                     // 00000000B1F4: 7E1C450D
	s_waitcnt lgkmcnt(0)                                       // 00000000B1F8: BF8CC07F
	v_add_f32_e32 v3, v3, v7                                   // 00000000B1FC: 02060F03
	v_fma_f32 v15, -v13, v14, 1.0                              // 00000000B200: D1CB000F 23CA1D0D
	v_fmac_f32_e32 v14, v15, v14                               // 00000000B208: 761C1D0F
	v_div_scale_f32 v15, vcc, v12, v11, v12                    // 00000000B20C: D1E06A0F 0432170C
	v_mul_f32_e32 v16, v15, v14                                // 00000000B214: 0A201D0F
	v_fma_f32 v17, -v13, v16, v15                              // 00000000B218: D1CB0011 243E210D
	v_fmac_f32_e32 v16, v17, v14                               // 00000000B220: 76201D11
	v_fma_f32 v13, -v13, v16, v15                              // 00000000B224: D1CB000D 243E210D
	v_div_fmas_f32 v13, v13, v14, v16                          // 00000000B22C: D1E2000D 04421D0D
	v_div_fixup_f32 v12, v13, v11, v12                         // 00000000B234: D1DE000C 0432170D
	v_cmp_neq_f32_e32 vcc, 0, v11                              // 00000000B23C: 7C9A1680
	v_sub_f32_e32 v13, v6, v2                                  // 00000000B240: 041A0506
	v_mul_f32_e32 v7, v13, v13                                 // 00000000B244: 0A0E1B0D
	v_cndmask_b32_e32 v12, 0, v12, vcc                         // 00000000B248: 00181880
	v_cmp_gt_u32_e32 vcc, 60, v10                              // 00000000B24C: 7D9814BC
	v_fmac_f32_e32 v2, v13, v12                                // 00000000B250: 7604190D
	v_mul_f32_e32 v7, v9, v7                                   // 00000000B254: 0A0E0F09
	v_cndmask_b32_e64 v6, 0, 4, vcc                            // 00000000B258: D1000006 01A90880
	v_add_lshl_u32 v6, v6, v8, 2                               // 00000000B260: D1FE0006 020A1106
	ds_bpermute_b32 v14, v6, v11                               // 00000000B268: D87E0000 0E000B06
	v_fmac_f32_e32 v3, v7, v12                                 // 00000000B270: 76061907
	ds_bpermute_b32 v7, v6, v2                                 // 00000000B274: D87E0000 07000206
	ds_bpermute_b32 v12, v6, v3                                // 00000000B27C: D87E0000 0C000306
	s_waitcnt lgkmcnt(2)                                       // 00000000B284: BF8CC27F
	v_add_f32_e32 v13, v11, v14                                // 00000000B288: 021A1D0B
	v_div_scale_f32 v9, s[6:7], v13, v13, v14                  // 00000000B28C: D1E00609 043A1B0D
	v_rcp_f32_e32 v15, v9                                      // 00000000B294: 7E1E4509
	s_waitcnt lgkmcnt(0)                                       // 00000000B298: BF8CC07F
	v_add_f32_e32 v3, v3, v12                                  // 00000000B29C: 02061903
	v_fma_f32 v16, -v9, v15, 1.0                               // 00000000B2A0: D1CB0010 23CA1F09
	v_fmac_f32_e32 v15, v16, v15                               // 00000000B2A8: 761E1F10
	v_div_scale_f32 v16, vcc, v14, v13, v14                    // 00000000B2AC: D1E06A10 043A1B0E
	v_mul_f32_e32 v17, v16, v15                                // 00000000B2B4: 0A221F10
	v_fma_f32 v18, -v9, v17, v16                               // 00000000B2B8: D1CB0012 24422309
	v_fmac_f32_e32 v17, v18, v15                               // 00000000B2C0: 76221F12
	v_fma_f32 v9, -v9, v17, v16                                // 00000000B2C4: D1CB0009 24422309
	v_div_fmas_f32 v9, v9, v15, v17                            // 00000000B2CC: D1E20009 04461F09
	v_div_fixup_f32 v9, v9, v13, v14                           // 00000000B2D4: D1DE0009 043A1B09
	v_cmp_neq_f32_e32 vcc, 0, v13                              // 00000000B2DC: 7C9A1A80
	s_nop 1                                                    // 00000000B2E0: BF800001
	v_cndmask_b32_e32 v14, 0, v9, vcc                          // 00000000B2E4: 001C1280
	v_cmp_gt_u32_e32 vcc, 62, v10                              // 00000000B2E8: 7D9814BE
	v_sub_f32_e32 v9, v7, v2                                   // 00000000B2EC: 04120507
	v_fmac_f32_e32 v2, v9, v14                                 // 00000000B2F0: 76041D09
	v_cndmask_b32_e64 v7, 0, 2, vcc                            // 00000000B2F4: D1000007 01A90480
	v_add_lshl_u32 v7, v7, v8, 2                               // 00000000B2FC: D1FE0007 020A1107
	ds_bpermute_b32 v15, v7, v13                               // 00000000B304: D87E0000 0F000D07
	v_mul_f32_e32 v9, v9, v9                                   // 00000000B30C: 0A121309
	v_mul_f32_e32 v11, v11, v9                                 // 00000000B310: 0A16130B
	v_fmac_f32_e32 v3, v11, v14                                // 00000000B314: 76061D0B
	ds_bpermute_b32 v11, v7, v2                                // 00000000B318: D87E0000 0B000207
	s_waitcnt lgkmcnt(1)                                       // 00000000B320: BF8CC17F
	v_add_f32_e32 v9, v13, v15                                 // 00000000B324: 02121F0D
	v_div_scale_f32 v12, s[6:7], v9, v9, v15                   // 00000000B328: D1E0060C 043E1309
	v_rcp_f32_e32 v16, v12                                     // 00000000B330: 7E20450C
	ds_bpermute_b32 v14, v7, v3                                // 00000000B334: D87E0000 0E000307
	s_waitcnt lgkmcnt(1)                                       // 00000000B33C: BF8CC17F
	v_sub_f32_e32 v11, v11, v2                                 // 00000000B340: 0416050B
	v_fma_f32 v17, -v12, v16, 1.0                              // 00000000B344: D1CB0011 23CA210C
	v_fmac_f32_e32 v16, v17, v16                               // 00000000B34C: 76202111
	v_div_scale_f32 v17, vcc, v15, v9, v15                     // 00000000B350: D1E06A11 043E130F
	v_mul_f32_e32 v18, v17, v16                                // 00000000B358: 0A242111
	v_fma_f32 v19, -v12, v18, v17                              // 00000000B35C: D1CB0013 2446250C
	v_fmac_f32_e32 v18, v19, v16                               // 00000000B364: 76242113
	v_fma_f32 v12, -v12, v18, v17                              // 00000000B368: D1CB000C 2446250C
	v_div_fmas_f32 v12, v12, v16, v18                          // 00000000B370: D1E2000C 044A210C
	v_div_fixup_f32 v12, v12, v9, v15                          // 00000000B378: D1DE000C 043E130C
	v_cmp_neq_f32_e32 vcc, 0, v9                               // 00000000B380: 7C9A1280
	s_waitcnt lgkmcnt(0)                                       // 00000000B384: BF8CC07F
	v_add_f32_e32 v3, v3, v14                                  // 00000000B388: 02061D03
	v_cndmask_b32_e32 v12, 0, v12, vcc                         // 00000000B38C: 00181880
	v_fmac_f32_e32 v2, v11, v12                                // 00000000B390: 7604190B
	v_mul_f32_e32 v11, v11, v11                                // 00000000B394: 0A16170B
	v_cmp_ne_u32_e32 vcc, 63, v10                              // 00000000B398: 7D9A14BF
	v_mul_f32_e32 v11, v13, v11                                // 00000000B39C: 0A16170D
	v_fmac_f32_e32 v3, v11, v12                                // 00000000B3A0: 7606190B
	v_addc_co_u32_e32 v8, vcc, 0, v8, vcc                      // 00000000B3A4: 38101080
	v_lshlrev_b32_e32 v8, 2, v8                                // 00000000B3A8: 24101082
	ds_bpermute_b32 v11, v8, v2                                // 00000000B3AC: D87E0000 0B000208
	ds_bpermute_b32 v12, v8, v3                                // 00000000B3B4: D87E0000 0C000308
	ds_bpermute_b32 v10, v8, v9                                // 00000000B3BC: D87E0000 0A000908
	v_and_b32_e32 v13, 63, v0                                  // 00000000B3C4: 261A00BF
	v_cmp_eq_u32_e32 vcc, 0, v13                               // 00000000B3C8: 7D941A80
	s_and_saveexec_b64 s[6:7], vcc                             // 00000000B3CC: BE86206A
	s_cbranch_execz 35                                         // 00000000B3D0: BF880023 <welford+0x460>
	s_waitcnt lgkmcnt(0)                                       // 00000000B3D4: BF8CC07F
	v_add_f32_e32 v14, v9, v10                                 // 00000000B3D8: 021C1509
	v_div_scale_f32 v15, s[8:9], v14, v14, v10                 // 00000000B3DC: D1E0080F 042A1D0E
	v_rcp_f32_e32 v16, v15                                     // 00000000B3E4: 7E20450F
	v_add_f32_e32 v3, v3, v12                                  // 00000000B3E8: 02061903
	v_sub_f32_e32 v12, v11, v2                                 // 00000000B3EC: 0418050B
	v_mul_f32_e32 v11, v12, v12                                // 00000000B3F0: 0A16190C
	v_mul_f32_e32 v13, v9, v11                                 // 00000000B3F4: 0A1A1709
	v_fma_f32 v9, -v15, v16, 1.0                               // 00000000B3F8: D1CB0009 23CA210F
	v_fmac_f32_e32 v16, v9, v16                                // 00000000B400: 76202109
	v_div_scale_f32 v9, vcc, v10, v14, v10                     // 00000000B404: D1E06A09 042A1D0A
	v_mul_f32_e32 v11, v9, v16                                 // 00000000B40C: 0A162109
	v_fma_f32 v17, -v15, v11, v9                               // 00000000B410: D1CB0011 2426170F
	v_fmac_f32_e32 v11, v17, v16                               // 00000000B418: 76162111
	v_fma_f32 v9, -v15, v11, v9                                // 00000000B41C: D1CB0009 2426170F
	v_div_fmas_f32 v9, v9, v16, v11                            // 00000000B424: D1E20009 042E2109
	v_div_fixup_f32 v9, v9, v14, v10                           // 00000000B42C: D1DE0009 042A1D09
	v_cmp_neq_f32_e32 vcc, 0, v14                              // 00000000B434: 7C9A1C80
	s_nop 1                                                    // 00000000B438: BF800001
	v_cndmask_b32_e32 v10, 0, v9, vcc                          // 00000000B43C: 00141280
	v_lshrrev_b32_e32 v9, 6, v0                                // 00000000B440: 20120086
	v_mul_u32_u24_e32 v9, 12, v9                               // 00000000B444: 1012128C
	v_pk_fma_f32 v[2:3], v[12:13], v[10:11], v[2:3] op_sel_hi:[1,0,1]// 00000000B448: D3B04002 0C0A150C
	ds_write2_b32 v9, v2, v3 offset1:1                         // 00000000B450: D81C0100 00030209
	ds_write_b32 v9, v14 offset:8                              // 00000000B458: D81A0008 00000E09
	s_or_b64 exec, exec, s[6:7]                                // 00000000B460: 87FE067E
	v_cmp_gt_u32_e32 vcc, 64, v0                               // 00000000B464: 7D9800C0
	s_waitcnt lgkmcnt(0)                                       // 00000000B468: BF8CC07F
	s_barrier                                                  // 00000000B46C: BF8A0000
	s_and_saveexec_b64 s[6:7], vcc                             // 00000000B470: BE86206A
	s_cbranch_execz 283                                        // 00000000B474: BF88011B <welford+0x8e4>
	s_lshr_b32 s3, s3, 6                                       // 00000000B478: 8F038603
	v_cmp_gt_u32_e32 vcc, s3, v0                               // 00000000B47C: 7D980003
	v_mov_b32_e32 v9, 0                                        // 00000000B480: 7E120280
	v_mov_b32_e32 v2, 0                                        // 00000000B484: 7E040280
	v_mov_b32_e32 v3, 0                                        // 00000000B488: 7E060280
	s_and_saveexec_b64 s[6:7], vcc                             // 00000000B48C: BE86206A
	s_cbranch_execz 5                                          // 00000000B490: BF880005 <welford+0x4a8>
	v_mul_u32_u24_e32 v9, 12, v0                               // 00000000B494: 1012008C
	ds_read2_b32 v[2:3], v9 offset1:1                          // 00000000B498: D86E0100 02000009
	ds_read_b32 v9, v9 offset:8                                // 00000000B4A0: D86C0008 09000009
	s_or_b64 exec, exec, s[6:7]                                // 00000000B4A8: 87FE067E
	s_waitcnt lgkmcnt(0)                                       // 00000000B4AC: BF8CC07F
	ds_bpermute_b32 v10, v5, v9                                // 00000000B4B0: D87E0000 0A000905
	ds_bpermute_b32 v11, v5, v2                                // 00000000B4B8: D87E0000 0B000205
	ds_bpermute_b32 v5, v5, v3                                 // 00000000B4C0: D87E0000 05000305
	s_waitcnt lgkmcnt(2)                                       // 00000000B4C8: BF8CC27F
	v_add_f32_e32 v12, v9, v10                                 // 00000000B4CC: 02181509
	v_div_scale_f32 v13, s[6:7], v12, v12, v10                 // 00000000B4D0: D1E0060D 042A190C
	v_rcp_f32_e32 v14, v13                                     // 00000000B4D8: 7E1C450D
	v_div_scale_f32 v15, vcc, v10, v12, v10                    // 00000000B4DC: D1E06A0F 042A190A
	s_waitcnt lgkmcnt(1)                                       // 00000000B4E4: BF8CC17F
	v_sub_f32_e32 v11, v11, v2                                 // 00000000B4E8: 0416050B
	v_fma_f32 v16, -v13, v14, 1.0                              // 00000000B4EC: D1CB0010 23CA1D0D
	v_fmac_f32_e32 v14, v16, v14                               // 00000000B4F4: 761C1D10
	v_mul_f32_e32 v16, v15, v14                                // 00000000B4F8: 0A201D0F
	v_fma_f32 v17, -v13, v16, v15                              // 00000000B4FC: D1CB0011 243E210D
	v_fmac_f32_e32 v16, v17, v14                               // 00000000B504: 76201D11
	v_fma_f32 v13, -v13, v16, v15                              // 00000000B508: D1CB000D 243E210D
	v_div_fmas_f32 v13, v13, v14, v16                          // 00000000B510: D1E2000D 04421D0D
	v_div_fixup_f32 v10, v13, v12, v10                         // 00000000B518: D1DE000A 042A190D
	ds_bpermute_b32 v13, v1, v12                               // 00000000B520: D87E0000 0D000C01
	v_cmp_neq_f32_e32 vcc, 0, v12                              // 00000000B528: 7C9A1880
	s_waitcnt lgkmcnt(1)                                       // 00000000B52C: BF8CC17F
	v_add_f32_e32 v3, v3, v5                                   // 00000000B530: 02060B03
	v_mul_f32_e32 v5, v11, v11                                 // 00000000B534: 0A0A170B
	v_cndmask_b32_e32 v10, 0, v10, vcc                         // 00000000B538: 00141480
	v_mul_f32_e32 v5, v9, v5                                   // 00000000B53C: 0A0A0B09
	s_waitcnt lgkmcnt(0)                                       // 00000000B540: BF8CC07F
	v_add_f32_e32 v9, v12, v13                                 // 00000000B544: 02121B0C
	v_fmac_f32_e32 v2, v11, v10                                // 00000000B548: 7604150B
	v_div_scale_f32 v11, s[6:7], v9, v9, v13                   // 00000000B54C: D1E0060B 04361309
	v_rcp_f32_e32 v14, v11                                     // 00000000B554: 7E1C450B
	v_fmac_f32_e32 v3, v5, v10                                 // 00000000B558: 76061505
	ds_bpermute_b32 v5, v1, v2                                 // 00000000B55C: D87E0000 05000201
	ds_bpermute_b32 v1, v1, v3                                 // 00000000B564: D87E0000 01000301
	v_fma_f32 v10, -v11, v14, 1.0                              // 00000000B56C: D1CB000A 23CA1D0B
	v_fmac_f32_e32 v14, v10, v14                               // 00000000B574: 761C1D0A
	v_div_scale_f32 v10, vcc, v13, v9, v13                     // 00000000B578: D1E06A0A 0436130D
	v_mul_f32_e32 v15, v10, v14                                // 00000000B580: 0A1E1D0A
	v_fma_f32 v16, -v11, v15, v10                              // 00000000B584: D1CB0010 242A1F0B
	v_fmac_f32_e32 v15, v16, v14                               // 00000000B58C: 761E1D10
	v_fma_f32 v10, -v11, v15, v10                              // 00000000B590: D1CB000A 242A1F0B
	ds_bpermute_b32 v11, v4, v9                                // 00000000B598: D87E0000 0B000904
	v_div_fmas_f32 v10, v10, v14, v15                          // 00000000B5A0: D1E2000A 043E1D0A
	v_div_fixup_f32 v10, v10, v9, v13                          // 00000000B5A8: D1DE000A 0436130A
	v_cmp_neq_f32_e32 vcc, 0, v9                               // 00000000B5B0: 7C9A1280
	s_waitcnt lgkmcnt(2)                                       // 00000000B5B4: BF8CC27F
	v_sub_f32_e32 v5, v5, v2                                   // 00000000B5B8: 040A0505
	s_waitcnt lgkmcnt(1)                                       // 00000000B5BC: BF8CC17F
	v_add_f32_e32 v1, v3, v1                                   // 00000000B5C0: 02020303
	v_cndmask_b32_e32 v10, 0, v10, vcc                         // 00000000B5C4: 00141480
	v_fmac_f32_e32 v2, v5, v10                                 // 00000000B5C8: 76041505
	v_mul_f32_e32 v3, v5, v5                                   // 00000000B5CC: 0A060B05
	s_waitcnt lgkmcnt(0)                                       // 00000000B5D0: BF8CC07F
	v_add_f32_e32 v5, v9, v11                                  // 00000000B5D4: 020A1709
	v_mul_f32_e32 v3, v12, v3                                  // 00000000B5D8: 0A06070C
	v_div_scale_f32 v12, s[6:7], v5, v5, v11                   // 00000000B5DC: D1E0060C 042E0B05
	v_rcp_f32_e32 v13, v12                                     // 00000000B5E4: 7E1A450C
	v_fmac_f32_e32 v1, v3, v10                                 // 00000000B5E8: 76021503
	ds_bpermute_b32 v3, v4, v2                                 // 00000000B5EC: D87E0000 03000204
	ds_bpermute_b32 v4, v4, v1                                 // 00000000B5F4: D87E0000 04000104
	v_fma_f32 v10, -v12, v13, 1.0                              // 00000000B5FC: D1CB000A 23CA1B0C
	v_fmac_f32_e32 v13, v10, v13                               // 00000000B604: 761A1B0A
	v_div_scale_f32 v10, vcc, v11, v5, v11                     // 00000000B608: D1E06A0A 042E0B0B
	v_mul_f32_e32 v14, v10, v13                                // 00000000B610: 0A1C1B0A
	v_fma_f32 v15, -v12, v14, v10                              // 00000000B614: D1CB000F 242A1D0C
	v_fmac_f32_e32 v14, v15, v13                               // 00000000B61C: 761C1B0F
	v_fma_f32 v10, -v12, v14, v10                              // 00000000B620: D1CB000A 242A1D0C
	v_div_fmas_f32 v10, v10, v13, v14                          // 00000000B628: D1E2000A 043A1B0A
	v_div_fixup_f32 v10, v10, v5, v11                          // 00000000B630: D1DE000A 042E0B0A
	ds_bpermute_b32 v11, v6, v5                                // 00000000B638: D87E0000 0B000506
	v_cmp_neq_f32_e32 vcc, 0, v5                               // 00000000B640: 7C9A0A80
	s_waitcnt lgkmcnt(2)                                       // 00000000B644: BF8CC27F
	v_sub_f32_e32 v3, v3, v2                                   // 00000000B648: 04060503
	s_waitcnt lgkmcnt(1)                                       // 00000000B64C: BF8CC17F
	v_add_f32_e32 v1, v1, v4                                   // 00000000B650: 02020901
	v_cndmask_b32_e32 v10, 0, v10, vcc                         // 00000000B654: 00141480
	v_fmac_f32_e32 v2, v3, v10                                 // 00000000B658: 76041503
	v_mul_f32_e32 v3, v3, v3                                   // 00000000B65C: 0A060703
	s_waitcnt lgkmcnt(0)                                       // 00000000B660: BF8CC07F
	v_add_f32_e32 v4, v5, v11                                  // 00000000B664: 02081705
	v_mul_f32_e32 v3, v9, v3                                   // 00000000B668: 0A060709
	v_div_scale_f32 v9, s[6:7], v4, v4, v11                    // 00000000B66C: D1E00609 042E0904
	v_rcp_f32_e32 v12, v9                                      // 00000000B674: 7E184509
	v_fmac_f32_e32 v1, v3, v10                                 // 00000000B678: 76021503
	ds_bpermute_b32 v3, v6, v2                                 // 00000000B67C: D87E0000 03000206
	ds_bpermute_b32 v6, v6, v1                                 // 00000000B684: D87E0000 06000106
	v_fma_f32 v10, -v9, v12, 1.0                               // 00000000B68C: D1CB000A 23CA1909
	v_fmac_f32_e32 v12, v10, v12                               // 00000000B694: 7618190A
	v_div_scale_f32 v10, vcc, v11, v4, v11                     // 00000000B698: D1E06A0A 042E090B
	v_mul_f32_e32 v13, v10, v12                                // 00000000B6A0: 0A1A190A
	v_fma_f32 v14, -v9, v13, v10                               // 00000000B6A4: D1CB000E 242A1B09
	v_fmac_f32_e32 v13, v14, v12                               // 00000000B6AC: 761A190E
	v_fma_f32 v9, -v9, v13, v10                                // 00000000B6B0: D1CB0009 242A1B09
	ds_bpermute_b32 v10, v7, v4                                // 00000000B6B8: D87E0000 0A000407
	v_div_fmas_f32 v9, v9, v12, v13                            // 00000000B6C0: D1E20009 04361909
	v_div_fixup_f32 v9, v9, v4, v11                            // 00000000B6C8: D1DE0009 042E0909
	v_cmp_neq_f32_e32 vcc, 0, v4                               // 00000000B6D0: 7C9A0880
	s_waitcnt lgkmcnt(2)                                       // 00000000B6D4: BF8CC27F
	v_sub_f32_e32 v3, v3, v2                                   // 00000000B6D8: 04060503
	s_waitcnt lgkmcnt(1)                                       // 00000000B6DC: BF8CC17F
	v_add_f32_e32 v6, v1, v6                                   // 00000000B6E0: 020C0D01
	v_cndmask_b32_e32 v9, 0, v9, vcc                           // 00000000B6E4: 00121280
	v_mul_f32_e32 v1, v3, v3                                   // 00000000B6E8: 0A020703
	v_fmac_f32_e32 v2, v3, v9                                  // 00000000B6EC: 76041303
	v_mul_f32_e32 v3, v5, v1                                   // 00000000B6F0: 0A060305
	s_waitcnt lgkmcnt(0)                                       // 00000000B6F4: BF8CC07F
	v_add_f32_e32 v1, v4, v10                                  // 00000000B6F8: 02021504
	v_div_scale_f32 v5, s[6:7], v1, v1, v10                    // 00000000B6FC: D1E00605 042A0301
	v_rcp_f32_e32 v11, v5                                      // 00000000B704: 7E164505
	v_fmac_f32_e32 v6, v3, v9                                  // 00000000B708: 760C1303
	ds_bpermute_b32 v3, v7, v2                                 // 00000000B70C: D87E0000 03000207
	ds_bpermute_b32 v7, v7, v6                                 // 00000000B714: D87E0000 07000607
	v_fma_f32 v9, -v5, v11, 1.0                                // 00000000B71C: D1CB0009 23CA1705
	v_fmac_f32_e32 v11, v9, v11                                // 00000000B724: 76161709
	v_div_scale_f32 v9, vcc, v10, v1, v10                      // 00000000B728: D1E06A09 042A030A
	v_mul_f32_e32 v12, v9, v11                                 // 00000000B730: 0A181709
	v_fma_f32 v13, -v5, v12, v9                                // 00000000B734: D1CB000D 24261905
	v_fmac_f32_e32 v12, v13, v11                               // 00000000B73C: 7618170D
	v_fma_f32 v5, -v5, v12, v9                                 // 00000000B740: D1CB0005 24261905
	v_div_fmas_f32 v5, v5, v11, v12                            // 00000000B748: D1E20005 04321705
	s_waitcnt lgkmcnt(1)                                       // 00000000B750: BF8CC17F
	v_sub_f32_e32 v9, v3, v2                                   // 00000000B754: 04120503
	v_div_fixup_f32 v5, v5, v1, v10                            // 00000000B758: D1DE0005 042A0305
	v_cmp_neq_f32_e32 vcc, 0, v1                               // 00000000B760: 7C9A0280
	s_waitcnt lgkmcnt(0)                                       // 00000000B764: BF8CC07F
	v_add_f32_e32 v3, v6, v7                                   // 00000000B768: 02060F06
	v_mul_f32_e32 v6, v9, v9                                   // 00000000B76C: 0A0C1309
	v_cndmask_b32_e32 v5, 0, v5, vcc                           // 00000000B770: 000A0A80
	v_mul_f32_e32 v4, v4, v6                                   // 00000000B774: 0A080D04
	v_fmac_f32_e32 v2, v9, v5                                  // 00000000B778: 76040B09
	v_fmac_f32_e32 v3, v4, v5                                  // 00000000B77C: 76060B04
	ds_bpermute_b32 v5, v8, v2                                 // 00000000B780: D87E0000 05000208
	ds_bpermute_b32 v6, v8, v3                                 // 00000000B788: D87E0000 06000308
	ds_bpermute_b32 v4, v8, v1                                 // 00000000B790: D87E0000 04000108
	s_mov_b32 s7, 0                                            // 00000000B798: BE870080
	v_cmp_eq_u32_e32 vcc, 0, v0                                // 00000000B79C: 7D940080
	s_and_b64 exec, exec, vcc                                  // 00000000B7A0: 86FE6A7E
	s_cbranch_execz 79                                         // 00000000B7A4: BF88004F <welford+0x8e4>
	s_waitcnt lgkmcnt(1)                                       // 00000000B7A8: BF8CC17F
	v_add_f32_e32 v3, v3, v6                                   // 00000000B7AC: 02060D03
	s_waitcnt lgkmcnt(0)                                       // 00000000B7B0: BF8CC07F
	v_add_f32_e32 v6, v1, v4                                   // 00000000B7B4: 020C0901
	s_load_dword s3, s[0:1], 0x20                              // 00000000B7B8: C00200C0 00000020
	v_div_scale_f32 v7, s[0:1], v6, v6, v4                     // 00000000B7C0: D1E00007 04120D06
	v_rcp_f32_e32 v8, v7                                       // 00000000B7C8: 7E104507
	v_sub_f32_e32 v0, v5, v2                                   // 00000000B7CC: 04000505
	v_mul_f32_e32 v5, v0, v0                                   // 00000000B7D0: 0A0A0100
	v_mul_f32_e32 v1, v1, v5                                   // 00000000B7D4: 0A020B01
	v_fma_f32 v5, -v7, v8, 1.0                                 // 00000000B7D8: D1CB0005 23CA1107
	v_fmac_f32_e32 v8, v5, v8                                  // 00000000B7E0: 76101105
	v_div_scale_f32 v5, vcc, v4, v6, v4                        // 00000000B7E4: D1E06A05 04120D04
	v_mul_f32_e32 v9, v5, v8                                   // 00000000B7EC: 0A121105
	v_fma_f32 v10, -v7, v9, v5                                 // 00000000B7F0: D1CB000A 24161307
	v_fmac_f32_e32 v9, v10, v8                                 // 00000000B7F8: 7612110A
	v_fma_f32 v5, -v7, v9, v5                                  // 00000000B7FC: D1CB0005 24161307
	v_div_fmas_f32 v5, v5, v8, v9                              // 00000000B804: D1E20005 04261105
	v_div_fixup_f32 v4, v5, v6, v4                             // 00000000B80C: D1DE0004 04120D05
	v_cmp_neq_f32_e32 vcc, 0, v6                               // 00000000B814: 7C9A0C80
	s_lshl_b32 s6, s2, 1                                       // 00000000B818: 8E068102
	s_nop 0                                                    // 00000000B81C: BF800000
	v_cndmask_b32_e32 v4, 0, v4, vcc                           // 00000000B820: 00080880
	v_pk_fma_f32 v[0:1], v[0:1], v[4:5], v[2:3] op_sel_hi:[1,0,1]// 00000000B824: D3B04000 0C0A0900
	s_nop 0                                                    // 00000000B82C: BF800000
	v_div_scale_f32 v2, s[0:1], v6, v6, v1                     // 00000000B830: D1E00002 04060D06
	v_rcp_f32_e32 v3, v2                                       // 00000000B838: 7E064502
	s_lshl_b64 s[0:1], s[6:7], 2                               // 00000000B83C: 8E808206
	s_mov_b32 s6, 0x800000                                     // 00000000B840: BE8600FF 00800000
	s_add_u32 s0, s4, s0                                       // 00000000B848: 80000004
	v_fma_f32 v4, -v2, v3, 1.0                                 // 00000000B84C: D1CB0004 23CA0702
	v_fmac_f32_e32 v3, v4, v3                                  // 00000000B854: 76060704
	v_div_scale_f32 v4, vcc, v1, v6, v1                        // 00000000B858: D1E06A04 04060D01
	v_mul_f32_e32 v5, v4, v3                                   // 00000000B860: 0A0A0704
	v_fma_f32 v7, -v2, v5, v4                                  // 00000000B864: D1CB0007 24120B02
	v_fmac_f32_e32 v5, v7, v3                                  // 00000000B86C: 760A0707
	v_fma_f32 v2, -v2, v5, v4                                  // 00000000B870: D1CB0002 24120B02
	v_div_fmas_f32 v2, v2, v3, v5                              // 00000000B878: D1E20002 04160702
	v_div_fixup_f32 v2, v2, v6, v1                             // 00000000B880: D1DE0002 04060D02
	v_add_f32_e32 v2, 0x3727c5ac, v2                           // 00000000B888: 020404FF 3727C5AC
	v_mul_f32_e32 v3, 0x4b800000, v2                           // 00000000B890: 0A0604FF 4B800000
	v_cmp_gt_f32_e32 vcc, s6, v2                               // 00000000B898: 7C880406
	s_addc_u32 s1, s5, s1                                      // 00000000B89C: 82010105
	s_nop 0                                                    // 00000000B8A0: BF800000
	v_cndmask_b32_e32 v2, v2, v3, vcc                          // 00000000B8A4: 00040702
	v_rsq_f32_e32 v2, v2                                       // 00000000B8A8: 7E044902
	v_mov_b32_e32 v3, 0                                        // 00000000B8AC: 7E060280
	global_store_dwordx2 v3, v[0:1], s[0:1]                    // 00000000B8B0: DC748000 00000003
	s_waitcnt lgkmcnt(0)                                       // 00000000B8B8: BF8CC07F
	s_lshl_b32 s0, s3, 1                                       // 00000000B8BC: 8E008103
	s_add_i32 s6, s0, s2                                       // 00000000B8C0: 81060200
	s_lshl_b64 s[0:1], s[6:7], 2                               // 00000000B8C4: 8E808206
	v_mul_f32_e32 v0, 0x45800000, v2                           // 00000000B8C8: 0A0004FF 45800000
	s_add_u32 s0, s4, s0                                       // 00000000B8D0: 80000004
	v_cndmask_b32_e32 v0, v2, v0, vcc                          // 00000000B8D4: 00000102
	s_addc_u32 s1, s5, s1                                      // 00000000B8D8: 82010105
	global_store_dword v3, v0, s[0:1]                          // 00000000B8DC: DC708000 00000003
	s_endpgm                                                   // 00000000B8E4: BF810000
	s_nop 0                                                    // 00000000B8E8: BF800000
	s_nop 0                                                    // 00000000B8EC: BF800000
	s_nop 0                                                    // 00000000B8F0: BF800000
	s_nop 0                                                    // 00000000B8F4: BF800000
	s_nop 0                                                    // 00000000B8F8: BF800000
	s_nop 0                                                    // 00000000B8FC: BF800000

000000000000b900 <packed_swap>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000B900: C00200C0 0000002C
	s_load_dword s4, s[0:1], 0x18                              // 00000000B908: C0020100 00000018
	s_waitcnt lgkmcnt(0)                                       // 00000000B910: BF8CC07F
	s_and_b32 s3, s3, 0xffff                                   // 00000000B914: 8603FF03 0000FFFF
	s_mul_i32 s2, s2, s3                                       // 00000000B91C: 92020302
	v_add_lshl_u32 v0, s2, v0, 1                               // 00000000B920: D1FE0000 02060002
	v_or_b32_e32 v1, 1, v0                                     // 00000000B928: 28020081
	v_cmp_gt_i32_e32 vcc, s4, v1                               // 00000000B92C: 7D880204
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000B930: BE82206A
	s_cbranch_execz 23                                         // 00000000B934: BF880017 <packed_swap+0x94>
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000B938: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000B940: C0060080 00000010
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000B948: 2202009F
	v_lshlrev_b64 v[0:1], 2, v[0:1]                            // 00000000B94C: D28F0000 00020082
	s_waitcnt lgkmcnt(0)                                       // 00000000B954: BF8CC07F
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[0:1]                   // 00000000B958: D2080002 04010006
	v_lshl_add_u64 v[4:5], s[2:3], 0, v[0:1]                   // 00000000B960: D2080004 04010002
	global_load_dwordx2 v[6:7], v[2:3], off                    // 00000000B968: DC548000 067F0002
	global_load_dwordx2 v[8:9], v[4:5], off                    // 00000000B970: DC548000 087F0004
	v_lshl_add_u64 v[0:1], s[4:5], 0, v[0:1]                   // 00000000B978: D2080000 04010004
	s_waitcnt vmcnt(0)                                         // 00000000B980: BF8C0F70
	v_pk_fma_f32 v[2:3], v[8:9], v[8:9], v[6:7] op_sel:[0,0,1] op_sel_hi:[1,0,0]// 00000000B984: D3B02002 0C1A1108
	global_store_dwordx2 v[0:1], v[2:3], off                   // 00000000B98C: DC748000 007F0200
	s_endpgm                                                   // 00000000B994: BF810000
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

000000000000ba00 <shfl_up_in_place>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000BA00: C00200C0 0000002C
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000BA08: C00A0100 00000000
	s_waitcnt lgkmcnt(0)                                       // 00000000BA10: BF8CC07F
	s_and_b32 s0, s3, 0xffff                                   // 00000000BA14: 8600FF03 0000FFFF
	s_mul_i32 s2, s2, s0                                       // 00000000BA1C: 92020002
	v_add_u32_e32 v0, s2, v0                                   // 00000000BA20: 68000002
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000BA24: 2202009F
	v_lshlrev_b64 v[0:1], 2, v[0:1]                            // 00000000BA28: D28F0000 00020082
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[0:1]                   // 00000000BA30: D2080002 04010006
	global_load_dword v2, v[2:3], off                          // 00000000BA38: DC508000 027F0002
	v_mbcnt_lo_u32_b32 v3, -1, 0                               // 00000000BA40: D28C0003 000100C1
	v_mbcnt_hi_u32_b32 v3, -1, v3                              // 00000000BA48: D28D0003 000206C1
	v_add_u32_e32 v4, -1, v3                                   // 00000000BA50: 680806C1
	v_and_b32_e32 v5, 64, v3                                   // 00000000BA54: 260A06C0
	v_cmp_lt_i32_e32 vcc, v4, v5                               // 00000000BA58: 7D820B04
	v_lshl_add_u64 v[0:1], s[4:5], 0, v[0:1]                   // 00000000BA5C: D2080000 04010004
	s_nop 0                                                    // 00000000BA64: BF800000
	v_cndmask_b32_e32 v3, v4, v3, vcc                          // 00000000BA68: 00060704
	v_lshlrev_b32_e32 v3, 2, v3                                // 00000000BA6C: 24060682
	s_waitcnt vmcnt(0)                                         // 00000000BA70: BF8C0F70
	ds_bpermute_b32 v2, v3, v2                                 // 00000000BA74: D87E0000 02000203
	s_waitcnt lgkmcnt(0)                                       // 00000000BA7C: BF8CC07F
	global_store_dword v[0:1], v2, off                         // 00000000BA80: DC708000 007F0200
	s_endpgm                                                   // 00000000BA88: BF810000
	s_nop 0                                                    // 00000000BA8C: BF800000
	s_nop 0                                                    // 00000000BA90: BF800000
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

000000000000bb00 <saturate>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000BB00: C00200C0 0000002C
	s_load_dword s4, s[0:1], 0x18                              // 00000000BB08: C0020100 00000018
	s_waitcnt lgkmcnt(0)                                       // 00000000BB10: BF8CC07F
	s_and_b32 s3, s3, 0xffff                                   // 00000000BB14: 8603FF03 0000FFFF
	s_mul_i32 s2, s2, s3                                       // 00000000BB1C: 92020302
	v_add_u32_e32 v0, s2, v0                                   // 00000000BB20: 68000002
	v_cmp_gt_i32_e32 vcc, s4, v0                               // 00000000BB24: 7D880004
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000BB28: BE82206A
	s_cbranch_execz 33                                         // 00000000BB2C: BF880021 <saturate+0xb4>
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000BB30: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000BB38: C0060080 00000010
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000BB40: 2202009F
	v_lshlrev_b64 v[2:3], 2, v[0:1]                            // 00000000BB44: D28F0002 00020082
	v_lshlrev_b32_e32 v0, 2, v0                                // 00000000BB4C: 24000082
	s_waitcnt lgkmcnt(0)                                       // 00000000BB50: BF8CC07F
	v_lshl_add_u64 v[4:5], s[6:7], 0, v[2:3]                   // 00000000BB54: D2080004 04090006
	v_lshl_add_u64 v[2:3], s[2:3], 0, v[2:3]                   // 00000000BB5C: D2080002 04090002
	global_load_dword v6, v[4:5], off                          // 00000000BB64: DC508000 067F0004
	global_load_dword v7, v[2:3], off                          // 00000000BB6C: DC508000 077F0002
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000BB74: 2202009F
	v_mov_b32_e32 v2, s4                                       // 00000000BB78: 7E040204
	v_mov_b32_e32 v3, s5                                       // 00000000BB7C: 7E060205
	v_lshl_add_u64 v[4:5], v[0:1], 2, v[2:3]                   // 00000000BB80: D2080004 04090500
	s_waitcnt vmcnt(0)                                         // 00000000BB88: BF8C0F70
	v_add_u32_e64 v0, v6, v7 clamp                             // 00000000BB8C: D1348000 00020F06
	v_sub_u32_e64 v1, v6, v7 clamp                             // 00000000BB94: D1358001 00020F06
	v_add_i32 v2, v6, v7 clamp                                 // 00000000BB9C: D29C8002 00020F06
	v_sub_i32 v3, v6, v7 clamp                                 // 00000000BBA4: D29D8003 00020F06
	global_store_dwordx4 v[4:5], v[0:3], off                   // 00000000BBAC: DC7C8000 007F0004
	s_endpgm                                                   // 00000000BBB4: BF810000

000000000000bbb8 <_Z3mixjj>:
	s_waitcnt vmcnt(0) expcnt(0) lgkmcnt(0)                    // 00000000BBB8: BF8C0000
	v_add_u32_e32 v2, v0, v1                                   // 00000000BBBC: 68040300
	v_and_b32_e32 v1, 7, v1                                    // 00000000BBC0: 26020287
	v_add_u32_e32 v3, v2, v0                                   // 00000000BBC4: 68060102
	v_cmp_eq_u32_e32 vcc, 1, v1                                // 00000000BBC8: 7D940281
	v_add_u32_e32 v4, v3, v0                                   // 00000000BBCC: 68080103
	v_add_u32_e32 v5, v4, v0                                   // 00000000BBD0: 680A0104
	v_cndmask_b32_e32 v2, v2, v3, vcc                          // 00000000BBD4: 00040702
	v_cmp_eq_u32_e32 vcc, 2, v1                                // 00000000BBD8: 7D940282
	v_add_u32_e32 v6, v5, v0                                   // 00000000BBDC: 680C0105
	v_add_u32_e32 v7, v6, v0                                   // 00000000BBE0: 680E0106
	v_cndmask_b32_e32 v2, v2, v4, vcc                          // 00000000BBE4: 00040902
	v_cmp_eq_u32_e32 vcc, 3, v1                                // 00000000BBE8: 7D940283
	v_add_u32_e32 v8, v7, v0                                   // 00000000BBEC: 68100107
	v_add_u32_e32 v9, v8, v0                                   // 00000000BBF0: 68120108
	v_cndmask_b32_e32 v2, v2, v5, vcc                          // 00000000BBF4: 00040B02
	v_cmp_eq_u32_e32 vcc, 4, v1                                // 00000000BBF8: 7D940284
	v_lshrrev_b32_e32 v0, 3, v0                                // 00000000BBFC: 20000083
	s_nop 0                                                    // 00000000BC00: BF800000
	v_cndmask_b32_e32 v2, v2, v6, vcc                          // 00000000BC04: 00040D02
	v_cmp_eq_u32_e32 vcc, 5, v1                                // 00000000BC08: 7D940285
	s_nop 1                                                    // 00000000BC0C: BF800001
	v_cndmask_b32_e32 v2, v2, v7, vcc                          // 00000000BC10: 00040F02
	v_cmp_eq_u32_e32 vcc, 6, v1                                // 00000000BC14: 7D940286
	s_nop 1                                                    // 00000000BC18: BF800001
	v_cndmask_b32_e32 v2, v2, v8, vcc                          // 00000000BC1C: 00041102
	v_cmp_eq_u32_e32 vcc, 7, v1                                // 00000000BC20: 7D940287
	s_nop 1                                                    // 00000000BC24: BF800001
	v_cndmask_b32_e32 v1, v2, v9, vcc                          // 00000000BC28: 00021302
	v_xor_b32_e32 v0, v1, v0                                   // 00000000BC2C: 2A000101
	s_setpc_b64 s[30:31]                                       // 00000000BC30: BE801D1E

000000000000bc34 <_Z5twicejj>:
	s_waitcnt vmcnt(0) expcnt(0) lgkmcnt(0)                    // 00000000BC34: BF8C0000
	s_mov_b32 s2, s33                                          // 00000000BC38: BE820021
	s_mov_b32 s33, s32                                         // 00000000BC3C: BEA10020
	s_xor_saveexec_b64 s[0:1], -1                              // 00000000BC40: BE8022C1
	scratch_store_dword off, v13, s33                          // 00000000BC44: DC704000 00210D00
	s_mov_b64 exec, s[0:1]                                     // 00000000BC4C: BEFE0100
	v_writelane_b32 v13, s30, 0                                // 00000000BC50: D28A000D 0001001E
	s_add_i32 s32, s32, 16                                     // 00000000BC58: 81209020
	s_nop 0                                                    // 00000000BC5C: BF800000
	v_writelane_b32 v13, s31, 1                                // 00000000BC60: D28A000D 0001021F
	s_getpc_b64 s[0:1]                                         // 00000000BC68: BE801C00
	s_add_u32 s0, s0, 0xffffff4c                               // 00000000BC6C: 8000FF00 FFFFFF4C
	s_addc_u32 s1, s1, -1                                      // 00000000BC74: 8201FF01 FFFFFFFF
	v_mov_b32_e32 v10, v1                                      // 00000000BC7C: 7E140301
	v_mov_b32_e32 v11, v0                                      // 00000000BC80: 7E160300
	s_swappc_b64 s[30:31], s[0:1]                              // 00000000BC84: BE9E1E00
	v_mov_b32_e32 v12, v0                                      // 00000000BC88: 7E180300
	v_mov_b32_e32 v0, v10                                      // 00000000BC8C: 7E00030A
	v_mov_b32_e32 v1, v11                                      // 00000000BC90: 7E02030B
	s_swappc_b64 s[30:31], s[0:1]                              // 00000000BC94: BE9E1E00
	v_readlane_b32 s30, v13, 0                                 // 00000000BC98: D289001E 0001010D
	v_add_u32_e32 v0, v0, v12                                  // 00000000BCA0: 68001900
	v_readlane_b32 s31, v13, 1                                 // 00000000BCA4: D289001F 0001030D
	s_mov_b32 s32, s33                                         // 00000000BCAC: BEA00021
	s_xor_saveexec_b64 s[0:1], -1                              // 00000000BCB0: BE8022C1
	scratch_load_dword v13, off, s33                           // 00000000BCB4: DC504000 0D210000
	s_mov_b64 exec, s[0:1]                                     // 00000000BCBC: BEFE0100
	s_mov_b32 s33, s2                                          // 00000000BCC0: BEA10002
	s_waitcnt vmcnt(0)                                         // 00000000BCC4: BF8C0F70
	s_setpc_b64 s[30:31]                                       // 00000000BCC8: BE801D1E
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

000000000000bd00 <calls>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000BD00: C00200C0 0000002C
	s_load_dword s4, s[0:1], 0x18                              // 00000000BD08: C0020100 00000018
	s_mov_b32 s32, 0                                           // 00000000BD10: BEA00080
	s_waitcnt lgkmcnt(0)                                       // 00000000BD14: BF8CC07F
	s_and_b32 s3, s3, 0xffff                                   // 00000000BD18: 8603FF03 0000FFFF
	s_mul_i32 s2, s2, s3                                       // 00000000BD20: 92020302
	v_add_u32_e32 v16, s2, v0                                  // 00000000BD24: 68200002
	v_cmp_gt_i32_e32 vcc, s4, v16                              // 00000000BD28: 7D882004
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000BD2C: BE82206A
	s_cbranch_execz 45                                         // 00000000BD30: BF88002D <calls+0xe8>
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000BD34: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000BD3C: C0060080 00000010
	v_ashrrev_i32_e32 v17, 31, v16                             // 00000000BD44: 2222209F
	v_lshlrev_b64 v[0:1], 2, v[16:17]                          // 00000000BD48: D28F0000 00022082
	s_getpc_b64 s[0:1]                                         // 00000000BD50: BE801C00
	s_add_u32 s0, s0, 0xfffffee0                               // 00000000BD54: 8000FF00 FFFFFEE0
	s_addc_u32 s1, s1, -1                                      // 00000000BD5C: 8201FF01 FFFFFFFF
	s_waitcnt lgkmcnt(0)                                       // 00000000BD64: BF8CC07F
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[0:1]                   // 00000000BD68: D2080002 04010006
	v_lshl_add_u64 v[4:5], s[2:3], 0, v[0:1]                   // 00000000BD70: D2080004 04010002
	global_load_dword v14, v[2:3], off                         // 00000000BD78: DC508000 0E7F0002
	global_load_dword v1, v[4:5], off                          // 00000000BD80: DC508000 017F0004
	s_waitcnt vmcnt(1)                                         // 00000000BD88: BF8C0F71
	v_mov_b32_e32 v0, v14                                      // 00000000BD8C: 7E00030E
	s_swappc_b64 s[30:31], s[0:1]                              // 00000000BD90: BE9E1E00
	v_mov_b32_e32 v10, v0                                      // 00000000BD94: 7E140300
	v_and_b32_e32 v0, 1, v14                                   // 00000000BD98: 26001C81
	v_cmp_eq_u32_e32 vcc, 1, v0                                // 00000000BD9C: 7D940081
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000BDA0: BE80206A
	s_cbranch_execz 9                                          // 00000000BDA4: BF880009 <calls+0xcc>
	s_getpc_b64 s[2:3]                                         // 00000000BDA8: BE821C00
	s_add_u32 s2, s2, 0xfffffe0c                               // 00000000BDAC: 8002FF02 FFFFFE0C
	s_addc_u32 s3, s3, -1                                      // 00000000BDB4: 8203FF03 FFFFFFFF
	v_mov_b32_e32 v0, v10                                      // 00000000BDBC: 7E00030A
	v_mov_b32_e32 v1, v14                                      // 00000000BDC0: 7E02030E
	s_swappc_b64 s[30:31], s[2:3]                              // 00000000BDC4: BE9E1E02
	v_add_u32_e32 v10, v0, v10                                 // 00000000BDC8: 68141500
	s_or_b64 exec, exec, s[0:1]                                // 00000000BDCC: 87FE007E
	v_mov_b32_e32 v0, s4                                       // 00000000BDD0: 7E000204
	v_mov_b32_e32 v1, s5                                       // 00000000BDD4: 7E020205
	v_lshl_add_u64 v[0:1], v[16:17], 2, v[0:1]                 // 00000000BDD8: D2080000 04010510
	global_store_dword v[0:1], v10, off                        // 00000000BDE0: DC708000 007F0A00
	s_endpgm                                                   // 00000000BDE8: BF810000

000000000000bdec <_Z3op1jj>:
	s_waitcnt vmcnt(0) expcnt(0) lgkmcnt(0)                    // 00000000BDEC: BF8C0000
	v_mov_b32_e32 v2, v1                                       // 00000000BDF0: 7E040301
	v_mad_u64_u32 v[0:1], s[0:1], v0, 3, v[2:3]                // 00000000BDF4: D1E80000 04090700
	s_setpc_b64 s[30:31]                                       // 00000000BDFC: BE801D1E

000000000000be00 <_Z3op2jj>:
	s_waitcnt vmcnt(0) expcnt(0) lgkmcnt(0)                    // 00000000BE00: BF8C0000
	v_lshlrev_b32_e32 v1, 1, v1                                // 00000000BE04: 24020281
	v_xor_b32_e32 v0, v1, v0                                   // 00000000BE08: 2A000101
	s_setpc_b64 s[30:31]                                       // 00000000BE0C: BE801D1E
	s_nop 0                                                    // 00000000BE10: BF800000
	s_nop 0                                                    // 00000000BE14: BF800000
	s_nop 0                                                    // 00000000BE18: BF800000
	s_nop 0                                                    // 00000000BE1C: BF800000
	s_nop 0                                                    // 00000000BE20: BF800000
	s_nop 0                                                    // 00000000BE24: BF800000
	s_nop 0                                                    // 00000000BE28: BF800000
	s_nop 0                                                    // 00000000BE2C: BF800000
	s_nop 0                                                    // 00000000BE30: BF800000
	s_nop 0                                                    // 00000000BE34: BF800000
	s_nop 0                                                    // 00000000BE38: BF800000
	s_nop 0                                                    // 00000000BE3C: BF800000
	s_nop 0                                                    // 00000000BE40: BF800000
	s_nop 0                                                    // 00000000BE44: BF800000
	s_nop 0                                                    // 00000000BE48: BF800000
	s_nop 0                                                    // 00000000BE4C: BF800000
	s_nop 0                                                    // 00000000BE50: BF800000
	s_nop 0                                                    // 00000000BE54: BF800000
	s_nop 0                                                    // 00000000BE58: BF800000
	s_nop 0                                                    // 00000000BE5C: BF800000
	s_nop 0                                                    // 00000000BE60: BF800000
	s_nop 0                                                    // 00000000BE64: BF800000
	s_nop 0                                                    // 00000000BE68: BF800000
	s_nop 0                                                    // 00000000BE6C: BF800000
	s_nop 0                                                    // 00000000BE70: BF800000
	s_nop 0                                                    // 00000000BE74: BF800000
	s_nop 0                                                    // 00000000BE78: BF800000
	s_nop 0                                                    // 00000000BE7C: BF800000
	s_nop 0                                                    // 00000000BE80: BF800000
	s_nop 0                                                    // 00000000BE84: BF800000
	s_nop 0                                                    // 00000000BE88: BF800000
	s_nop 0                                                    // 00000000BE8C: BF800000
	s_nop 0                                                    // 00000000BE90: BF800000
	s_nop 0                                                    // 00000000BE94: BF800000
	s_nop 0                                                    // 00000000BE98: BF800000
	s_nop 0                                                    // 00000000BE9C: BF800000
	s_nop 0                                                    // 00000000BEA0: BF800000
	s_nop 0                                                    // 00000000BEA4: BF800000
	s_nop 0                                                    // 00000000BEA8: BF800000
	s_nop 0                                                    // 00000000BEAC: BF800000
	s_nop 0                                                    // 00000000BEB0: BF800000
	s_nop 0                                                    // 00000000BEB4: BF800000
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

000000000000bf00 <table_calls>:
	s_mov_b64 s[38:39], s[0:1]                                 // 00000000BF00: BEA60100
	s_load_dword s0, s[4:5], 0x2c                              // 00000000BF04: C0020002 0000002C
	s_load_dword s1, s[4:5], 0x18                              // 00000000BF0C: C0020042 00000018
	v_and_b32_e32 v1, 0x3ff, v0                                // 00000000BF14: 260200FF 000003FF
	s_mov_b32 s32, 0                                           // 00000000BF1C: BEA00080
	s_waitcnt lgkmcnt(0)                                       // 00000000BF20: BF8CC07F
	s_and_b32 s0, s0, 0xffff                                   // 00000000BF24: 8600FF00 0000FFFF
	s_mul_i32 s0, s8, s0                                       // 00000000BF2C: 92000008
	v_add_u32_e32 v2, s0, v1                                   // 00000000BF30: 68040200
	v_cmp_gt_i32_e32 vcc, s1, v2                               // 00000000BF34: 7D880401
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000BF38: BE80206A
	s_cbranch_execz 66                                         // 00000000BF3C: BF880042 <table_calls+0x148>
	s_load_dwordx2 s[0:1], s[4:5], 0x10                        // 00000000BF40: C0060002 00000010
	s_load_dwordx4 s[52:55], s[4:5], 0x0                       // 00000000BF48: C00A0D02 00000000
	v_ashrrev_i32_e32 v3, 31, v2                               // 00000000BF50: 2206049F
	v_lshlrev_b64 v[40:41], 2, v[2:3]                          // 00000000BF54: D28F0028 00020482
	s_mov_b64 s[36:37], s[2:3]                                 // 00000000BF5C: BEA40102
	s_waitcnt lgkmcnt(0)                                       // 00000000BF60: BF8CC07F
	v_lshl_add_u64 v[2:3], s[0:1], 0, v[40:41]                 // 00000000BF64: D2080002 04A10000
	global_load_dword v1, v[2:3], off                          // 00000000BF6C: DC508000 017F0002
	s_mov_b32 s2, 0xaaaaaaab                                   // 00000000BF74: BE8200FF AAAAAAAB
	s_getpc_b64 s[0:1]                                         // 00000000BF7C: BE801C00
	s_add_u32 s0, s0, 0x34f0                                   // 00000000BF80: 8000FF00 000034F0
	s_addc_u32 s1, s1, 0                                       // 00000000BF88: 8201FF01 00000000
	v_lshl_add_u64 v[6:7], s[54:55], 0, v[40:41]               // 00000000BF90: D2080006 04A10036
	s_add_u32 s48, s4, 32                                      // 00000000BF98: 8030A004
	s_mov_b32 s33, s10                                         // 00000000BF9C: BEA1000A
	s_mov_b32 s50, s9                                          // 00000000BFA0: BEB20009
	s_mov_b32 s51, s8                                          // 00000000BFA4: BEB30008
	s_mov_b64 s[34:35], s[6:7]                                 // 00000000BFA8: BEA20106
	s_addc_u32 s49, s5, 0                                      // 00000000BFAC: 82318005
	s_mov_b64 s[54:55], exec                                   // 00000000BFB0: BEB6017E
	s_waitcnt vmcnt(0)                                         // 00000000BFB4: BF8C0F70
	v_mul_hi_u32 v2, v1, s2                                    // 00000000BFB8: D2860002 00000501
	v_lshrrev_b32_e32 v2, 1, v2                                // 00000000BFC0: 20040481
	v_lshl_add_u32 v2, v2, 1, v2                               // 00000000BFC4: D1FD0002 04090302
	v_sub_u32_e32 v2, v1, v2                                   // 00000000BFCC: 6A040501
	v_lshlrev_b32_e32 v2, 3, v2                                // 00000000BFD0: 24040483
	global_load_dwordx2 v[4:5], v2, s[0:1]                     // 00000000BFD4: DC548000 04000002
	global_load_dword v3, v[6:7], off                          // 00000000BFDC: DC508000 037F0006
	s_waitcnt vmcnt(1)                                         // 00000000BFE4: BF8C0F71
	v_readfirstlane_b32 s0, v4                                 // 00000000BFE8: 7E000504
	v_readfirstlane_b32 s1, v5                                 // 00000000BFEC: 7E020505
	s_nop 1                                                    // 00000000BFF0: BF800001
	v_cmp_eq_u64_e32 vcc, s[0:1], v[4:5]                       // 00000000BFF4: 7DD40800
	s_and_saveexec_b64 s[64:65], vcc                           // 00000000BFF8: BEC0206A
	s_mov_b64 s[4:5], s[38:39]                                 // 00000000BFFC: BE840126
	s_mov_b64 s[6:7], s[36:37]                                 // 00000000C000: BE860124
	s_mov_b64 s[8:9], s[48:49]                                 // 00000000C004: BE880130
	s_mov_b64 s[10:11], s[34:35]                               // 00000000C008: BE8A0122
	s_mov_b32 s12, s51                                         // 00000000C00C: BE8C0033
	s_mov_b32 s13, s50                                         // 00000000C010: BE8D0032
	s_mov_b32 s14, s33                                         // 00000000C014: BE8E0021
	v_mov_b32_e32 v31, v0                                      // 00000000C018: 7E3E0300
	s_waitcnt vmcnt(0)                                         // 00000000C01C: BF8C0F70
	v_mov_b32_e32 v0, v3                                       // 00000000C020: 7E000303
	s_swappc_b64 s[30:31], s[0:1]                              // 00000000C024: BE9E1E00
	v_mov_b32_e32 v2, v0                                       // 00000000C028: 7E040300
	s_xor_b64 exec, exec, s[64:65]                             // 00000000C02C: 88FE407E
	s_cbranch_execnz 65516                                     // 00000000C030: BF89FFEC <table_calls+0xe4>
	s_mov_b64 exec, s[54:55]                                   // 00000000C034: BEFE0136
	v_lshl_add_u64 v[0:1], s[52:53], 0, v[40:41]               // 00000000C038: D2080000 04A10034
	global_store_dword v[0:1], v2, off                         // 00000000C040: DC708000 007F0200
	s_endpgm                                                   // 00000000C048: BF810000
	s_nop 0                                                    // 00000000C04C: BF800000
	s_nop 0                                                    // 00000000C050: BF800000
	s_nop 0                                                    // 00000000C054: BF800000
	s_nop 0                                                    // 00000000C058: BF800000
	s_nop 0                                                    // 00000000C05C: BF800000
	s_nop 0                                                    // 00000000C060: BF800000
	s_nop 0                                                    // 00000000C064: BF800000
	s_nop 0                                                    // 00000000C068: BF800000
	s_nop 0                                                    // 00000000C06C: BF800000
	s_nop 0                                                    // 00000000C070: BF800000
	s_nop 0                                                    // 00000000C074: BF800000
	s_nop 0                                                    // 00000000C078: BF800000
	s_nop 0                                                    // 00000000C07C: BF800000
	s_nop 0                                                    // 00000000C080: BF800000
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

000000000000c100 <dpp_moves>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000C100: C00A0100 00000000
	s_load_dword s3, s[0:1], 0x2c                              // 00000000C108: C00200C0 0000002C
	v_mov_b32_e32 v4, -1                                       // 00000000C110: 7E0802C1
	v_mov_b32_e32 v5, -1                                       // 00000000C114: 7E0A02C1
	v_mov_b32_e32 v6, -1                                       // 00000000C118: 7E0C02C1
	s_waitcnt lgkmcnt(0)                                       // 00000000C11C: BF8CC07F
	v_mov_b32_e32 v2, s6                                       // 00000000C120: 7E040206
	s_and_b32 s0, s3, 0xffff                                   // 00000000C124: 8600FF03 0000FFFF
	s_mul_i32 s2, s2, s0                                       // 00000000C12C: 92020002
	v_add_u32_e32 v12, s2, v0                                  // 00000000C130: 68180002
	v_mov_b32_e32 v3, s7                                       // 00000000C134: 7E060207
	v_ashrrev_i32_e32 v13, 31, v12                             // 00000000C138: 221A189F
	v_lshl_add_u64 v[0:1], v[12:13], 2, v[2:3]                 // 00000000C13C: D2080000 0409050C
	global_load_dword v16, v[0:1], off                         // 00000000C144: DC508000 107F0000
	v_mul_lo_u32 v12, v12, 12                                  // 00000000C14C: D285000C 0001190C
	v_mov_b32_e32 v7, -1                                       // 00000000C154: 7E0E02C1
	v_mov_b32_e32 v14, s4                                      // 00000000C158: 7E1C0204
	v_mov_b32_e32 v15, s5                                      // 00000000C15C: 7E1E0205
	v_ashrrev_i32_e32 v13, 31, v12                             // 00000000C160: 221A189F
	v_mov_b32_e32 v3, -1                                       // 00000000C164: 7E0602C1
	v_mov_b32_e32 v8, -1                                       // 00000000C168: 7E1002C1
	v_mov_b32_e32 v9, -1                                       // 00000000C16C: 7E1202C1
	v_mov_b32_e32 v10, -1                                      // 00000000C170: 7E1402C1
	v_mov_b32_e32 v11, -1                                      // 00000000C174: 7E1602C1
	v_mov_b32_e32 v0, -1                                       // 00000000C178: 7E0002C1
	v_mov_b32_e32 v1, -1                                       // 00000000C17C: 7E0202C1
	v_mov_b32_e32 v2, -1                                       // 00000000C180: 7E0402C1
	v_lshl_add_u64 v[12:13], v[12:13], 2, v[14:15]             // 00000000C184: D208000C 0439050C
	s_waitcnt vmcnt(0)                                         // 00000000C18C: BF8C0F70
	v_mov_b32_dpp v4, v16 row_shr:1 row_mask:0xf bank_mask:0xf // 00000000C190: 7E0802FA FF011110
	v_mov_b32_dpp v5, v16 row_shr:2 row_mask:0xf bank_mask:0xf // 00000000C198: 7E0A02FA FF011210
	v_mov_b32_dpp v6, v16 row_shr:4 row_mask:0xf bank_mask:0xf // 00000000C1A0: 7E0C02FA FF011410
	v_mov_b32_dpp v7, v16 row_shr:8 row_mask:0xf bank_mask:0xf // 00000000C1A8: 7E0E02FA FF011810
	v_mov_b32_dpp v8, v16 row_shl:1 row_mask:0xf bank_mask:0xf // 00000000C1B0: 7E1002FA FF010110
	v_mov_b32_dpp v9, v16 row_ror:4 row_mask:0xf bank_mask:0xf // 00000000C1B8: 7E1202FA FF012410
	v_mov_b32_dpp v10, v16 row_ror:8 row_mask:0xf bank_mask:0xf// 00000000C1C0: 7E1402FA FF012810
	v_mov_b32_dpp v11, v16 quad_perm:[2,3,0,1] row_mask:0xf bank_mask:0xf// 00000000C1C8: 7E1602FA FF004E10
	v_mov_b32_dpp v0, v16 quad_perm:[1,0,3,2] row_mask:0xf bank_mask:0xf// 00000000C1D0: 7E0002FA FF00B110
	v_mov_b32_dpp v1, v16 row_bcast:15 row_mask:0xf bank_mask:0xf// 00000000C1D8: 7E0202FA FF014210
	v_mov_b32_dpp v2, v16 row_bcast:31 row_mask:0xf bank_mask:0xf// 00000000C1E0: 7E0402FA FF014310
	v_mov_b32_dpp v3, v16 row_mirror row_mask:0xf bank_mask:0xf// 00000000C1E8: 7E0602FA FF014010
	global_store_dwordx4 v[12:13], v[4:7], off                 // 00000000C1F0: DC7C8000 007F040C
	global_store_dwordx4 v[12:13], v[8:11], off offset:16      // 00000000C1F8: DC7C8010 007F080C
	global_store_dwordx4 v[12:13], v[0:3], off offset:32       // 00000000C200: DC7C8020 007F000C
	s_endpgm                                                   // 00000000C208: BF810000
	s_nop 0                                                    // 00000000C20C: BF800000
	s_nop 0                                                    // 00000000C210: BF800000
	s_nop 0                                                    // 00000000C214: BF800000
	s_nop 0                                                    // 00000000C218: BF800000
	s_nop 0                                                    // 00000000C21C: BF800000
	s_nop 0                                                    // 00000000C220: BF800000
	s_nop 0                                                    // 00000000C224: BF800000
	s_nop 0                                                    // 00000000C228: BF800000
	s_nop 0                                                    // 00000000C22C: BF800000
	s_nop 0                                                    // 00000000C230: BF800000
	s_nop 0                                                    // 00000000C234: BF800000
	s_nop 0                                                    // 00000000C238: BF800000
	s_nop 0                                                    // 00000000C23C: BF800000
	s_nop 0                                                    // 00000000C240: BF800000
	s_nop 0                                                    // 00000000C244: BF800000
	s_nop 0                                                    // 00000000C248: BF800000
	s_nop 0                                                    // 00000000C24C: BF800000
	s_nop 0                                                    // 00000000C250: BF800000
	s_nop 0                                                    // 00000000C254: BF800000
	s_nop 0                                                    // 00000000C258: BF800000
	s_nop 0                                                    // 00000000C25C: BF800000
	s_nop 0                                                    // 00000000C260: BF800000
	s_nop 0                                                    // 00000000C264: BF800000
	s_nop 0                                                    // 00000000C268: BF800000
	s_nop 0                                                    // 00000000C26C: BF800000
	s_nop 0                                                    // 00000000C270: BF800000
	s_nop 0                                                    // 00000000C274: BF800000
	s_nop 0                                                    // 00000000C278: BF800000
	s_nop 0                                                    // 00000000C27C: BF800000
	s_nop 0                                                    // 00000000C280: BF800000
	s_nop 0                                                    // 00000000C284: BF800000
	s_nop 0                                                    // 00000000C288: BF800000
	s_nop 0                                                    // 00000000C28C: BF800000
	s_nop 0                                                    // 00000000C290: BF800000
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

000000000000c300 <dpp_scan>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000C300: C00200C0 0000002C
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000C308: C00A0100 00000000
	s_waitcnt lgkmcnt(0)                                       // 00000000C310: BF8CC07F
	s_and_b32 s0, s3, 0xffff                                   // 00000000C314: 8600FF03 0000FFFF
	s_mul_i32 s2, s2, s0                                       // 00000000C31C: 92020002
	v_add_u32_e32 v0, s2, v0                                   // 00000000C320: 68000002
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000C324: 2202009F
	v_lshlrev_b64 v[0:1], 2, v[0:1]                            // 00000000C328: D28F0000 00020082
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[0:1]                   // 00000000C330: D2080002 04010006
	global_load_dword v2, v[2:3], off                          // 00000000C338: DC508000 027F0002
	v_lshl_add_u64 v[0:1], s[4:5], 0, v[0:1]                   // 00000000C340: D2080000 04010004
	s_waitcnt vmcnt(0)                                         // 00000000C348: BF8C0F70
	v_add_u32_dpp v2, v2, v2 row_shr:1 row_mask:0xf bank_mask:0xf bound_ctrl:1// 00000000C34C: 680404FA FF091102
	s_nop 1                                                    // 00000000C354: BF800001
	v_add_u32_dpp v2, v2, v2 row_shr:2 row_mask:0xf bank_mask:0xf bound_ctrl:1// 00000000C358: 680404FA FF091202
	s_nop 1                                                    // 00000000C360: BF800001
	v_add_u32_dpp v2, v2, v2 row_shr:4 row_mask:0xf bank_mask:0xf bound_ctrl:1// 00000000C364: 680404FA FF091402
	s_nop 1                                                    // 00000000C36C: BF800001
	v_add_u32_dpp v2, v2, v2 row_shr:8 row_mask:0xf bank_mask:0xf bound_ctrl:1// 00000000C370: 680404FA FF091802
	s_nop 1                                                    // 00000000C378: BF800001
	v_add_u32_dpp v2, v2, v2 row_bcast:15 row_mask:0xa bank_mask:0xf// 00000000C37C: 680404FA AF014202
	s_nop 1                                                    // 00000000C384: BF800001
	v_add_u32_dpp v2, v2, v2 row_bcast:31 row_mask:0xc bank_mask:0xf// 00000000C388: 680404FA CF014302
	global_store_dword v[0:1], v2, off                         // 00000000C390: DC708000 007F0200
	s_endpgm                                                   // 00000000C398: BF810000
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

000000000000c400 <indexed_registers>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000C400: C00A0100 00000000
	s_load_dword s3, s[0:1], 0x2c                              // 00000000C408: C00200C0 0000002C
	s_load_dword s8, s[0:1], 0x18                              // 00000000C410: C0020200 00000018
	s_waitcnt lgkmcnt(0)                                       // 00000000C418: BF8CC07F
	v_mov_b32_e32 v2, s6                                       // 00000000C41C: 7E040206
	s_and_b32 s0, s3, 0xffff                                   // 00000000C420: 8600FF03 0000FFFF
	s_mul_i32 s2, s2, s0                                       // 00000000C428: 92020002
	v_add_u32_e32 v0, s2, v0                                   // 00000000C42C: 68000002
	v_mov_b32_e32 v3, s7                                       // 00000000C430: 7E060207
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000C434: 2202009F
	v_lshlrev_b32_e32 v6, 2, v0                                // 00000000C438: 240C0082
	v_lshl_add_u64 v[2:3], v[0:1], 2, v[2:3]                   // 00000000C43C: D2080002 04090500
	v_mov_b32_e32 v4, s4                                       // 00000000C444: 7E080204
	v_mov_b32_e32 v5, s5                                       // 00000000C448: 7E0A0205
	v_ashrrev_i32_e32 v7, 31, v6                               // 00000000C44C: 220E0C9F
	global_load_dword v1, v[2:3], off                          // 00000000C450: DC508000 017F0002
	v_lshl_add_u64 v[4:5], v[6:7], 2, v[4:5]                   // 00000000C458: D2080004 04110506
	s_and_b32 s0, s8, 3                                        // 00000000C460: 86008308
	s_waitcnt vmcnt(0)                                         // 00000000C464: BF8C0F70
	v_mov_b32_e32 v40, 0                                       // 00000000C468: 7E500280
	v_mov_b32_e32 v41, 0                                       // 00000000C46C: 7E520280
	v_mov_b32_e32 v42, 0                                       // 00000000C470: 7E540280
	v_mov_b32_e32 v43, 0                                       // 00000000C474: 7E560280
	s_set_gpr_idx_on s0, gpr_idx(DST)                          // 00000000C478: BF110800
	v_mov_b32_e32 v40, v1                                      // 00000000C47C: 7E500301
	s_set_gpr_idx_off                                          // 00000000C480: BF9C0000
	v_mov_b32_e32 v0, v40                                      // 00000000C484: 7E000328
	v_mov_b32_e32 v1, v41                                      // 00000000C488: 7E020329
	v_mov_b32_e32 v2, v42                                      // 00000000C48C: 7E04032A
	v_mov_b32_e32 v3, v43                                      // 00000000C490: 7E06032B
	global_store_dwordx4 v[4:5], v[0:3], off                   // 00000000C494: DC7C8000 007F0004
	s_endpgm                                                   // 00000000C49C: BF810000
	s_nop 0                                                    // 00000000C4A0: BF800000
	s_nop 0                                                    // 00000000C4A4: BF800000
	s_nop 0                                                    // 00000000C4A8: BF800000
	s_nop 0                                                    // 00000000C4AC: BF800000
	s_nop 0                                                    // 00000000C4B0: BF800000
	s_nop 0                                                    // 00000000C4B4: BF800000
	s_nop 0                                                    // 00000000C4B8: BF800000
	s_nop 0                                                    // 00000000C4BC: BF800000
	s_nop 0                                                    // 00000000C4C0: BF800000
	s_nop 0                                                    // 00000000C4C4: BF800000
	s_nop 0                                                    // 00000000C4C8: BF800000
	s_nop 0                                                    // 00000000C4CC: BF800000
	s_nop 0                                                    // 00000000C4D0: BF800000
	s_nop 0                                                    // 00000000C4D4: BF800000
	s_nop 0                                                    // 00000000C4D8: BF800000
	s_nop 0                                                    // 00000000C4DC: BF800000
	s_nop 0                                                    // 00000000C4E0: BF800000
	s_nop 0                                                    // 00000000C4E4: BF800000
	s_nop 0                                                    // 00000000C4E8: BF800000
	s_nop 0                                                    // 00000000C4EC: BF800000
	s_nop 0                                                    // 00000000C4F0: BF800000
	s_nop 0                                                    // 00000000C4F4: BF800000
	s_nop 0                                                    // 00000000C4F8: BF800000
	s_nop 0                                                    // 00000000C4FC: BF800000

000000000000c500 <sdwa_borrow>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000C500: C00200C0 0000002C
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000C508: C00A0100 00000000
	s_load_dwordx2 s[8:9], s[0:1], 0x10                        // 00000000C510: C0060200 00000010
	s_waitcnt lgkmcnt(0)                                       // 00000000C518: BF8CC07F
	s_and_b32 s0, s3, 0xffff                                   // 00000000C51C: 8600FF03 0000FFFF
	s_mul_i32 s2, s2, s0                                       // 00000000C524: 92020002
	v_add_u32_e32 v0, s2, v0                                   // 00000000C528: 68000002
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000C52C: 2202009F
	v_lshlrev_b64 v[2:3], 2, v[0:1]                            // 00000000C530: D28F0002 00020082
	v_lshl_add_u64 v[4:5], s[6:7], 0, v[2:3]                   // 00000000C538: D2080004 04090006
	v_lshl_add_u64 v[2:3], s[8:9], 0, v[2:3]                   // 00000000C540: D2080002 04090008
	v_lshlrev_b32_e32 v0, 1, v0                                // 00000000C548: 24000081
	global_load_dword v4, v[4:5], off                          // 00000000C54C: DC508000 047F0004
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000C554: 2202009F
	global_load_dword v5, v[2:3], off                          // 00000000C558: DC508000 057F0002
	v_mov_b32_e32 v2, s4                                       // 00000000C560: 7E040204
	v_mov_b32_e32 v3, s5                                       // 00000000C564: 7E060205
	v_lshl_add_u64 v[0:1], v[0:1], 2, v[2:3]                   // 00000000C568: D2080000 04090500
	s_waitcnt vmcnt(0)                                         // 00000000C570: BF8C0F70
	v_sub_co_u32_sdwa v4, vcc, v4, v5 dst_sel:DWORD dst_unused:UNUSED_PAD src0_sel:BYTE_0 src1_sel:DWORD// 00000000C574: 34080AF9 06000604
	v_cndmask_b32_e64 v5, 0, 1, vcc                            // 00000000C57C: D1000005 01A90280
	global_store_dwordx2 v[0:1], v[4:5], off                   // 00000000C584: DC748000 007F0400
	s_endpgm                                                   // 00000000C58C: BF810000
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

000000000000c600 <clocks>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000C600: C00A0100 00000000
	s_load_dword s8, s[0:1], 0x18                              // 00000000C608: C0020200 00000018
	v_lshlrev_b32_e32 v1, 2, v0                                // 00000000C610: 24020082
	s_memtime s[0:1]                                           // 00000000C614: C0900000 00000000
	s_memrealtime s[2:3]                                       // 00000000C61C: C0940080 00000000
	s_waitcnt lgkmcnt(0)                                       // 00000000C624: BF8CC07F
	global_load_dword v2, v1, s[6:7]                           // 00000000C628: DC508000 02060001
	s_cmp_lt_i32 s8, 1                                         // 00000000C630: BF048108
	s_cbranch_scc1 10                                          // 00000000C634: BF85000A <clocks+0x60>
	s_mov_b32 s1, 0x19660d                                     // 00000000C638: BE8100FF 0019660D
	s_waitcnt vmcnt(0)                                         // 00000000C640: BF8C0F70
	v_mul_lo_u32 v1, v2, s1                                    // 00000000C644: D2850001 00000302
	s_add_i32 s8, s8, -1                                       // 00000000C64C: 8108C108
	s_cmp_eq_u32 s8, 0                                         // 00000000C650: BF068008
	v_add_u32_e32 v2, 0x3c6ef35f, v1                           // 00000000C654: 680402FF 3C6EF35F
	s_cbranch_scc0 65528                                       // 00000000C65C: BF84FFF8 <clocks+0x40>
	s_memtime s[6:7]                                           // 00000000C660: C0900180 00000000
	s_memrealtime s[8:9]                                       // 00000000C668: C0940200 00000000
	v_cmp_eq_u32_e32 vcc, 0, v0                                // 00000000C670: 7D940080
	s_and_saveexec_b64 s[10:11], vcc                           // 00000000C674: BE8A206A
	s_cbranch_execz 9                                          // 00000000C678: BF880009 <clocks+0xa0>
	s_waitcnt lgkmcnt(0)                                       // 00000000C67C: BF8CC07F
	s_sub_i32 s1, s8, s2                                       // 00000000C680: 81810208
	s_sub_i32 s0, s6, s0                                       // 00000000C684: 81800006
	v_mov_b32_e32 v3, 0                                        // 00000000C688: 7E060280
	v_mov_b32_e32 v0, s0                                       // 00000000C68C: 7E000200
	v_mov_b32_e32 v1, s1                                       // 00000000C690: 7E020201
	s_waitcnt vmcnt(0)                                         // 00000000C694: BF8C0F70
	global_store_dwordx3 v3, v[0:2], s[4:5]                    // 00000000C698: DC788000 00040003
	s_endpgm                                                   // 00000000C6A0: BF810000
	s_nop 0                                                    // 00000000C6A4: BF800000
	s_nop 0                                                    // 00000000C6A8: BF800000
	s_nop 0                                                    // 00000000C6AC: BF800000
	s_nop 0                                                    // 00000000C6B0: BF800000
	s_nop 0                                                    // 00000000C6B4: BF800000
	s_nop 0                                                    // 00000000C6B8: BF800000
	s_nop 0                                                    // 00000000C6BC: BF800000
	s_nop 0                                                    // 00000000C6C0: BF800000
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

000000000000c700 <indexed_register_reads>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000C700: C00200C0 0000002C
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000C708: C00A0100 00000000
	s_load_dword s8, s[0:1], 0x18                              // 00000000C710: C0020200 00000018
	s_waitcnt lgkmcnt(0)                                       // 00000000C718: BF8CC07F
	s_and_b32 s0, s3, 0xffff                                   // 00000000C71C: 8600FF03 0000FFFF
	s_mul_i32 s2, s2, s0                                       // 00000000C724: 92020002
	v_add_u32_e32 v0, s2, v0                                   // 00000000C728: 68000002
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000C72C: 2202009F
	v_lshlrev_b64 v[0:1], 2, v[0:1]                            // 00000000C730: D28F0000 00020082
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[0:1]                   // 00000000C738: D2080002 04010006
	global_load_dword v2, v[2:3], off                          // 00000000C740: DC508000 027F0002
	v_lshl_add_u64 v[0:1], s[4:5], 0, v[0:1]                   // 00000000C748: D2080000 04010004
	s_and_b32 s0, s8, 3                                        // 00000000C750: 86008308
	s_waitcnt vmcnt(0)                                         // 00000000C754: BF8C0F70
	v_mov_b32_e32 v40, v2                                      // 00000000C758: 7E500302
	v_add_u32_e32 v41, 1, v2                                   // 00000000C75C: 68520481
	v_add_u32_e32 v42, 2, v2                                   // 00000000C760: 68540482
	v_add_u32_e32 v43, 3, v2                                   // 00000000C764: 68560483
	s_set_gpr_idx_on s0, gpr_idx(SRC0)                         // 00000000C768: BF110100
	v_mov_b32_e32 v2, v40                                      // 00000000C76C: 7E040328
	s_set_gpr_idx_off                                          // 00000000C770: BF9C0000
	global_store_dword v[0:1], v2, off                         // 00000000C774: DC708000 007F0200
	s_endpgm                                                   // 00000000C77C: BF810000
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

000000000000c800 <fp8_conversions>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000C800: C00200C0 0000002C
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000C808: C00A0100 00000000
	s_load_dwordx2 s[8:9], s[0:1], 0x10                        // 00000000C810: C0060200 00000010
	v_mov_b32_e32 v14, 2.0                                     // 00000000C818: 7E1C02F4
	v_mov_b32_e32 v15, 4.0                                     // 00000000C81C: 7E1E02F6
	s_waitcnt lgkmcnt(0)                                       // 00000000C820: BF8CC07F
	s_and_b32 s0, s3, 0xffff                                   // 00000000C824: 8600FF03 0000FFFF
	s_mul_i32 s2, s2, s0                                       // 00000000C82C: 92020002
	v_add_u32_e32 v0, s2, v0                                   // 00000000C830: 68000002
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000C834: 2202009F
	v_lshlrev_b64 v[2:3], 2, v[0:1]                            // 00000000C838: D28F0002 00020082
	v_lshl_add_u64 v[4:5], s[6:7], 0, v[2:3]                   // 00000000C840: D2080004 04090006
	global_load_dword v12, v[4:5], off                         // 00000000C848: DC508000 0C7F0004
	v_lshl_add_u64 v[2:3], s[8:9], 0, v[2:3]                   // 00000000C850: D2080002 04090008
	global_load_dword v13, v[2:3], off                         // 00000000C858: DC508000 0D7F0002
	v_mul_lo_u32 v0, v0, 10                                    // 00000000C860: D2850000 00011500
	v_mov_b32_e32 v2, s4                                       // 00000000C868: 7E040204
	v_mov_b32_e32 v3, s5                                       // 00000000C86C: 7E060205
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000C870: 2202009F
	s_mov_b32 s0, 0xffff0000                                   // 00000000C874: BE8000FF FFFF0000
	v_lshl_add_u64 v[8:9], v[0:1], 2, v[2:3]                   // 00000000C87C: D2080008 04090500
	s_waitcnt vmcnt(1)                                         // 00000000C884: BF8C0F71
	v_lshrrev_b32_e32 v0, 16, v12                              // 00000000C888: 20001890
	s_waitcnt vmcnt(0)                                         // 00000000C88C: BF8C0F70
	v_and_or_b32 v16, v13, s0, v0                              // 00000000C890: D2010010 0400010D
	v_mov_b32_e32 v4, 0x5a5a5a5a                               // 00000000C898: 7E0802FF 5A5A5A5A
	v_cvt_pk_fp8_f32 v4, v12, v13 op_sel:[0,0,1]               // 00000000C8A0: D2A24004 00021B0C
	v_mov_b32_e32 v5, 0xa5a5a5a5                               // 00000000C8A8: 7E0A02FF A5A5A5A5
	v_cvt_pk_bf8_f32 v5, v12, v13                              // 00000000C8B0: D2A30005 00021B0C
	v_cvt_f32_fp8_sdwa v6, v12 src0_sel:BYTE_2                 // 00000000C8B8: 7E0CA8F9 0002060C
	v_cvt_f32_bf8_sdwa v7, v12 src0_sel:BYTE_3                 // 00000000C8C0: 7E0EAAF9 0003060C
	v_cvt_pk_f32_bf8_sdwa v[0:1], v12 src0_sel:WORD_1          // 00000000C8C8: 7E00AEF9 0005060C
	v_cvt_scalef32_pk_f16_fp8 v2, v12, v14 op_sel:[1,0,0]      // 00000000C8D0: D2480802 00021D0C
	v_xnor_b32_e32 v3, v12, v13                                // 00000000C8D8: 7A061B0C
	v_mov_b32_e32 v10, 0x5a5a5a5a                              // 00000000C8DC: 7E1402FF 5A5A5A5A
	v_cvt_scalef32_pk_fp8_f16 v10, v16, v15 op_sel:[0,0,1]     // 00000000C8E4: D240400A 00021F10
	v_mov_b32_e32 v11, 0xa5a5a5a5                              // 00000000C8EC: 7E1602FF A5A5A5A5
	v_cvt_scalef32_pk_bf8_bf16 v11, v16, v15                   // 00000000C8F4: D245000B 00021F10
	global_store_dwordx4 v[8:9], v[4:7], off                   // 00000000C8FC: DC7C8000 007F0408
	global_store_dwordx4 v[8:9], v[0:3], off offset:16         // 00000000C904: DC7C8010 007F0008
	global_store_dwordx2 v[8:9], v[10:11], off offset:32       // 00000000C90C: DC748020 007F0A08
	s_endpgm                                                   // 00000000C914: BF810000
	s_nop 0                                                    // 00000000C918: BF800000
	s_nop 0                                                    // 00000000C91C: BF800000
	s_nop 0                                                    // 00000000C920: BF800000
	s_nop 0                                                    // 00000000C924: BF800000
	s_nop 0                                                    // 00000000C928: BF800000
	s_nop 0                                                    // 00000000C92C: BF800000
	s_nop 0                                                    // 00000000C930: BF800000
	s_nop 0                                                    // 00000000C934: BF800000
	s_nop 0                                                    // 00000000C938: BF800000
	s_nop 0                                                    // 00000000C93C: BF800000
	s_nop 0                                                    // 00000000C940: BF800000
	s_nop 0                                                    // 00000000C944: BF800000
	s_nop 0                                                    // 00000000C948: BF800000
	s_nop 0                                                    // 00000000C94C: BF800000
	s_nop 0                                                    // 00000000C950: BF800000
	s_nop 0                                                    // 00000000C954: BF800000
	s_nop 0                                                    // 00000000C958: BF800000
	s_nop 0                                                    // 00000000C95C: BF800000
	s_nop 0                                                    // 00000000C960: BF800000
	s_nop 0                                                    // 00000000C964: BF800000
	s_nop 0                                                    // 00000000C968: BF800000
	s_nop 0                                                    // 00000000C96C: BF800000
	s_nop 0                                                    // 00000000C970: BF800000
	s_nop 0                                                    // 00000000C974: BF800000
	s_nop 0                                                    // 00000000C978: BF800000
	s_nop 0                                                    // 00000000C97C: BF800000
	s_nop 0                                                    // 00000000C980: BF800000
	s_nop 0                                                    // 00000000C984: BF800000
	s_nop 0                                                    // 00000000C988: BF800000
	s_nop 0                                                    // 00000000C98C: BF800000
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

000000000000ca00 <scalar_store>:
	v_cmp_gt_u32_e32 vcc, 64, v0                               // 00000000CA00: 7D9800C0
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000CA04: BE82206A
	s_cbranch_execz 12                                         // 00000000CA08: BF88000C <scalar_store+0x3c>
	s_load_dwordx2 s[2:3], s[0:1], 0x0                         // 00000000CA0C: C0060080 00000000
	s_load_dword s4, s[0:1], 0x18                              // 00000000CA14: C0020100 00000018
	s_waitcnt lgkmcnt(0)                                       // 00000000CA1C: BF8CC07F
	s_mov_b32 s20, s4                                          // 00000000CA20: BE940004
	s_add_u32 s21, s4, 1                                       // 00000000CA24: 80158104
	s_store_dwordx2 s[20:21], s[2:3], 0x0                      // 00000000CA28: C0460501 00000000
	s_dcache_wb                                                // 00000000CA30: C0840000 00000000
	s_waitcnt lgkmcnt(0)                                       // 00000000CA38: BF8CC07F
	s_endpgm                                                   // 00000000CA3C: BF810000
	s_nop 0                                                    // 00000000CA40: BF800000
	s_nop 0                                                    // 00000000CA44: BF800000
	s_nop 0                                                    // 00000000CA48: BF800000
	s_nop 0                                                    // 00000000CA4C: BF800000
	s_nop 0                                                    // 00000000CA50: BF800000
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

000000000000cb00 <scalar_atomics>:
	s_load_dwordx2 s[2:3], s[0:1], 0x0                         // 00000000CB00: C0060080 00000000
	v_cmp_eq_u32_e32 vcc, 0, v0                                // 00000000CB08: 7D940080
	s_and_saveexec_b64 s[4:5], vcc                             // 00000000CB0C: BE84206A
	s_cbranch_execz 7                                          // 00000000CB10: BF880007 <scalar_atomics+0x30>
	s_load_dword s0, s[0:1], 0x18                              // 00000000CB14: C0020000 00000018
	v_mov_b32_e32 v3, 0                                        // 00000000CB1C: 7E060280
	s_waitcnt lgkmcnt(0)                                       // 00000000CB20: BF8CC07F
	v_mov_b32_e32 v2, s0                                       // 00000000CB24: 7E040200
	global_store_dwordx2 v3, v[2:3], s[2:3]                    // 00000000CB28: DC748000 00020203
	s_or_b64 exec, exec, s[4:5]                                // 00000000CB30: 87FE047E
	s_waitcnt lgkmcnt(0)                                       // 00000000CB34: BF8CC07F
	s_barrier                                                  // 00000000CB38: BF8A0000
	s_mov_b32 s20, 5                                           // 00000000CB3C: BE940085
	s_atomic_dec s20, s[2:3], 0x0 glc                          // 00000000CB40: C2330501 00000000
	s_mov_b32 s21, 3                                           // 00000000CB48: BE950083
	s_atomic_add s21, s[2:3], 0x4                              // 00000000CB4C: C20A0541 00000004
	s_waitcnt lgkmcnt(0)                                       // 00000000CB54: BF8CC07F
	s_mov_b32 s0, s20                                          // 00000000CB58: BE800014
	v_and_b32_e32 v1, 63, v0                                   // 00000000CB5C: 260200BF
	v_cmp_eq_u32_e32 vcc, 0, v1                                // 00000000CB60: 7D940280
	s_and_saveexec_b64 s[4:5], vcc                             // 00000000CB64: BE84206A
	s_cbranch_execz 4                                          // 00000000CB68: BF880004 <scalar_atomics+0x7c>
	v_lshrrev_b32_e32 v0, 4, v0                                // 00000000CB6C: 20000084
	v_mov_b32_e32 v1, s0                                       // 00000000CB70: 7E020200
	global_store_dword v0, v1, s[2:3] offset:8                 // 00000000CB74: DC708008 00020100
	s_endpgm                                                   // 00000000CB7C: BF810000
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

000000000000cc00 <lds_half_reads>:
	s_load_dwordx4 s[0:3], s[0:1], 0x0                         // 00000000CC00: C00A0000 00000000
	v_lshlrev_b32_e32 v1, 2, v0                                // 00000000CC08: 24020082
	v_lshlrev_b32_e32 v7, 1, v0                                // 00000000CC0C: 240E0081
	v_mov_b32_e32 v2, 0x11112222                               // 00000000CC10: 7E0402FF 11112222
	v_mov_b32_e32 v3, 0x33334444                               // 00000000CC18: 7E0602FF 33334444
	s_waitcnt lgkmcnt(0)                                       // 00000000CC20: BF8CC07F
	global_load_dword v6, v1, s[2:3]                           // 00000000CC24: DC508000 06020001
	v_mov_b32_e32 v4, 0x55556666                               // 00000000CC2C: 7E0802FF 55556666
	v_mov_b32_e32 v5, 0x77778888                               // 00000000CC34: 7E0A02FF 77778888
	v_mad_u32_u24 v8, v0, 3, 1                                 // 00000000CC3C: D1C30008 02050700
	v_add_u32_e32 v10, v7, v0                                  // 00000000CC44: 68140107
	v_lshlrev_b32_e32 v0, 4, v0                                // 00000000CC48: 24000084
	v_add_u32_e32 v9, 2, v7                                    // 00000000CC4C: 68120E82
	s_waitcnt vmcnt(0)                                         // 00000000CC50: BF8C0F70
	ds_write_b32 v1, v6                                        // 00000000CC54: D81A0000 00000601
	s_waitcnt lgkmcnt(0)                                       // 00000000CC5C: BF8CC07F
	s_barrier                                                  // 00000000CC60: BF8A0000
	ds_read_u16_d16_hi v2, v9                                  // 00000000CC64: D8B60000 02000009
	ds_read_u8_d16 v3, v10                                     // 00000000CC6C: D8AC0000 0300000A
	ds_read_i8_d16_hi v4, v8                                   // 00000000CC74: D8B20000 04000008
	ds_read_u16_d16 v5, v7                                     // 00000000CC7C: D8B40000 05000007
	s_waitcnt lgkmcnt(0)                                       // 00000000CC84: BF8CC07F
	global_store_dwordx4 v0, v[2:5], s[0:1]                    // 00000000CC88: DC7C8000 00000200
	s_endpgm                                                   // 00000000CC90: BF810000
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

000000000000cd00 <atomic_f64_minmax>:
	s_load_dwordx4 s[0:3], s[0:1], 0x0                         // 00000000CD00: C00A0000 00000000
	v_cmp_eq_u32_e32 vcc, 0, v0                                // 00000000CD08: 7D940080
	s_and_saveexec_b64 s[4:5], vcc                             // 00000000CD0C: BE84206A
	s_cbranch_execz 11                                         // 00000000CD10: BF88000B <atomic_f64_minmax+0x40>
	v_mov_b32_e32 v2, 0                                        // 00000000CD14: 7E040280
	v_mov_b32_e32 v3, 0xfff00000                               // 00000000CD18: 7E0602FF FFF00000
	v_mov_b32_e32 v5, 0x7ff00000                               // 00000000CD20: 7E0A02FF 7FF00000
	v_mov_b32_e32 v4, v2                                       // 00000000CD28: 7E080302
	s_waitcnt lgkmcnt(0)                                       // 00000000CD2C: BF8CC07F
	global_store_dwordx4 v2, v[2:5], s[0:1]                    // 00000000CD30: DC7C8000 00000202
	global_store_dwordx2 v2, v[2:3], s[0:1] offset:24          // 00000000CD38: DC748018 00000202
	s_or_b64 exec, exec, s[4:5]                                // 00000000CD40: 87FE047E
	v_lshlrev_b32_e32 v0, 3, v0                                // 00000000CD44: 24000083
	buffer_wbl2 sc1                                            // 00000000CD48: E0A08000 00000000
	s_waitcnt vmcnt(0) lgkmcnt(0)                              // 00000000CD50: BF8C0070
	buffer_inv sc1                                             // 00000000CD54: E0A48000 00000000
	s_barrier                                                  // 00000000CD5C: BF8A0000
	global_load_dwordx2 v[0:1], v0, s[2:3]                     // 00000000CD60: DC548000 00020000
	s_add_u32 s2, s0, 8                                        // 00000000CD68: 80028800
	s_addc_u32 s3, s1, 0                                       // 00000000CD6C: 82038001
	v_mov_b64_e32 v[4:5], s[2:3]                               // 00000000CD70: 7E087002
	s_add_u32 s2, s0, 24                                       // 00000000CD74: 80029800
	v_mov_b64_e32 v[2:3], s[0:1]                               // 00000000CD78: 7E047000
	s_addc_u32 s3, s1, 0                                       // 00000000CD7C: 82038001
	s_waitcnt vmcnt(0)                                         // 00000000CD80: BF8C0F70
	global_atomic_max_f64 v[2:3], v[0:1], off                  // 00000000CD84: DD448000 007F0002
	global_atomic_min_f64 v[4:5], v[0:1], off                  // 00000000CD8C: DD408000 007F0004
	s_waitcnt vmcnt(0)                                         // 00000000CD94: BF8C0F70
	v_mov_b64_e32 v[2:3], s[2:3]                               // 00000000CD98: 7E047002
	global_atomic_max_f64 v[0:1], v[2:3], v[0:1], off sc0      // 00000000CD9C: DD458000 007F0002
	s_waitcnt vmcnt(0)                                         // 00000000CDA4: BF8C0F70
	s_barrier                                                  // 00000000CDA8: BF8A0000
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000CDAC: BE82206A
	s_cbranch_execz 3                                          // 00000000CDB0: BF880003 <atomic_f64_minmax+0xc0>
	v_mov_b32_e32 v2, 0                                        // 00000000CDB4: 7E040280
	global_store_dwordx2 v2, v[0:1], s[0:1] offset:16          // 00000000CDB8: DC748010 00000002
	s_endpgm                                                   // 00000000CDC0: BF810000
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

000000000000ce00 <hardware_registers>:
	s_load_dwordx2 s[0:1], s[0:1], 0x0                         // 00000000CE00: C0060000 00000000
	s_getreg_b32 s2, hwreg(HW_REG_XCC_ID)                      // 00000000CE08: B882F814
	s_getreg_b32 s3, hwreg(HW_REG_HW_ID, 0, 6)                 // 00000000CE0C: B8832804
	v_lshlrev_b32_e32 v2, 3, v0                                // 00000000CE10: 24040083
	v_mov_b32_e32 v0, s2                                       // 00000000CE14: 7E000202
	v_mov_b32_e32 v1, s3                                       // 00000000CE18: 7E020203
	s_waitcnt lgkmcnt(0)                                       // 00000000CE1C: BF8CC07F
	global_store_dwordx2 v2, v[0:1], s[0:1]                    // 00000000CE20: DC748000 00000002
	s_endpgm                                                   // 00000000CE28: BF810000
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

000000000000cf00 <swizzle>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000CF00: C00200C0 0000002C
	s_load_dword s8, s[0:1], 0x18                              // 00000000CF08: C0020200 00000018
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000CF10: C00A0100 00000000
	v_mov_b32_e32 v2, 0                                        // 00000000CF18: 7E040280
	s_waitcnt lgkmcnt(0)                                       // 00000000CF1C: BF8CC07F
	s_and_b32 s0, s3, 0xffff                                   // 00000000CF20: 8600FF03 0000FFFF
	s_mul_i32 s2, s2, s0                                       // 00000000CF28: 92020002
	v_add_u32_e32 v4, s2, v0                                   // 00000000CF2C: 68080002
	v_cmp_gt_i32_e32 vcc, s8, v4                               // 00000000CF30: 7D880808
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000CF34: BE80206A
	s_cbranch_execz 7                                          // 00000000CF38: BF880007 <swizzle+0x58>
	v_mov_b32_e32 v0, s6                                       // 00000000CF3C: 7E000206
	v_mov_b32_e32 v1, s7                                       // 00000000CF40: 7E020207
	v_ashrrev_i32_e32 v5, 31, v4                               // 00000000CF44: 220A089F
	v_lshl_add_u64 v[0:1], v[4:5], 2, v[0:1]                   // 00000000CF48: D2080000 04010504
	global_load_dword v2, v[0:1], off                          // 00000000CF50: DC508000 027F0000
	s_or_b64 exec, exec, s[0:1]                                // 00000000CF58: 87FE007E
	s_waitcnt vmcnt(0)                                         // 00000000CF5C: BF8C0F70
	ds_swizzle_b32 v0, v2 offset:swizzle(BITMASK_PERM,"ppipi") // 00000000CF60: D87A141F 00000002
	ds_swizzle_b32 v1, v2 offset:swizzle(BROADCAST,8,3)        // 00000000CF68: D87A0078 01000002
	ds_swizzle_b32 v2, v2 offset:swizzle(QUAD_PERM,2,0,3,1)    // 00000000CF70: D87A8072 02000002
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000CF78: BE80206A
	s_cbranch_execz 10                                         // 00000000CF7C: BF88000A <swizzle+0xa8>
	v_lshl_add_u32 v4, v4, 1, v4                               // 00000000CF80: D1FD0004 04110304
	v_mov_b32_e32 v6, s4                                       // 00000000CF88: 7E0C0204
	v_mov_b32_e32 v7, s5                                       // 00000000CF8C: 7E0E0205
	v_ashrrev_i32_e32 v5, 31, v4                               // 00000000CF90: 220A089F
	v_lshl_add_u64 v[4:5], v[4:5], 2, v[6:7]                   // 00000000CF94: D2080004 04190504
	s_waitcnt lgkmcnt(0)                                       // 00000000CF9C: BF8CC07F
	global_store_dwordx3 v[4:5], v[0:2], off                   // 00000000CFA0: DC788000 007F0004
	s_endpgm                                                   // 00000000CFA8: BF810000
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
	s_nop 0                                                    // 00000000D140: BF800000
	s_nop 0                                                    // 00000000D144: BF800000
	s_nop 0                                                    // 00000000D148: BF800000
	s_nop 0                                                    // 00000000D14C: BF800000
	s_nop 0                                                    // 00000000D150: BF800000
	s_nop 0                                                    // 00000000D154: BF800000
	s_nop 0                                                    // 00000000D158: BF800000
	s_nop 0                                                    // 00000000D15C: BF800000
	s_nop 0                                                    // 00000000D160: BF800000
	s_nop 0                                                    // 00000000D164: BF800000
	s_nop 0                                                    // 00000000D168: BF800000
	s_nop 0                                                    // 00000000D16C: BF800000
	s_nop 0                                                    // 00000000D170: BF800000
	s_nop 0                                                    // 00000000D174: BF800000
	s_nop 0                                                    // 00000000D178: BF800000
	s_nop 0                                                    // 00000000D17C: BF800000
	s_nop 0                                                    // 00000000D180: BF800000
	s_nop 0                                                    // 00000000D184: BF800000
	s_nop 0                                                    // 00000000D188: BF800000
	s_nop 0                                                    // 00000000D18C: BF800000
	s_nop 0                                                    // 00000000D190: BF800000
	s_nop 0                                                    // 00000000D194: BF800000
	s_nop 0                                                    // 00000000D198: BF800000
	s_nop 0                                                    // 00000000D19C: BF800000
	s_nop 0                                                    // 00000000D1A0: BF800000
	s_nop 0                                                    // 00000000D1A4: BF800000
	s_nop 0                                                    // 00000000D1A8: BF800000
	s_nop 0                                                    // 00000000D1AC: BF800000
	s_nop 0                                                    // 00000000D1B0: BF800000
	s_nop 0                                                    // 00000000D1B4: BF800000
	s_nop 0                                                    // 00000000D1B8: BF800000
	s_nop 0                                                    // 00000000D1BC: BF800000
	s_nop 0                                                    // 00000000D1C0: BF800000
	s_nop 0                                                    // 00000000D1C4: BF800000
	s_nop 0                                                    // 00000000D1C8: BF800000
	s_nop 0                                                    // 00000000D1CC: BF800000
	s_nop 0                                                    // 00000000D1D0: BF800000
	s_nop 0                                                    // 00000000D1D4: BF800000
	s_nop 0                                                    // 00000000D1D8: BF800000
	s_nop 0                                                    // 00000000D1DC: BF800000
	s_nop 0                                                    // 00000000D1E0: BF800000
	s_nop 0                                                    // 00000000D1E4: BF800000
	s_nop 0                                                    // 00000000D1E8: BF800000
	s_nop 0                                                    // 00000000D1EC: BF800000
	s_nop 0                                                    // 00000000D1F0: BF800000
	s_nop 0                                                    // 00000000D1F4: BF800000
	s_nop 0                                                    // 00000000D1F8: BF800000
	s_nop 0                                                    // 00000000D1FC: BF800000
	s_nop 0                                                    // 00000000D200: BF800000
	s_nop 0                                                    // 00000000D204: BF800000
	s_nop 0                                                    // 00000000D208: BF800000
	s_nop 0                                                    // 00000000D20C: BF800000
	s_nop 0                                                    // 00000000D210: BF800000
	s_nop 0                                                    // 00000000D214: BF800000
	s_nop 0                                                    // 00000000D218: BF800000
	s_nop 0                                                    // 00000000D21C: BF800000
	s_nop 0                                                    // 00000000D220: BF800000
	s_nop 0                                                    // 00000000D224: BF800000
	s_nop 0                                                    // 00000000D228: BF800000
	s_nop 0                                                    // 00000000D22C: BF800000
	s_nop 0                                                    // 00000000D230: BF800000
	s_nop 0                                                    // 00000000D234: BF800000
	s_nop 0                                                    // 00000000D238: BF800000
	s_nop 0                                                    // 00000000D23C: BF800000
	s_nop 0                                                    // 00000000D240: BF800000
	s_nop 0                                                    // 00000000D244: BF800000
	s_nop 0                                                    // 00000000D248: BF800000
	s_nop 0                                                    // 00000000D24C: BF800000
	s_nop 0                                                    // 00000000D250: BF800000
	s_nop 0                                                    // 00000000D254: BF800000
	s_nop 0                                                    // 00000000D258: BF800000
	s_nop 0                                                    // 00000000D25C: BF800000
	s_nop 0                                                    // 00000000D260: BF800000
	s_nop 0                                                    // 00000000D264: BF800000
	s_nop 0                                                    // 00000000D268: BF800000
	s_nop 0                                                    // 00000000D26C: BF800000
	s_nop 0                                                    // 00000000D270: BF800000
	s_nop 0                                                    // 00000000D274: BF800000
	s_nop 0                                                    // 00000000D278: BF800000
	s_nop 0                                                    // 00000000D27C: BF800000
	s_nop 0                                                    // 00000000D280: BF800000
	s_nop 0                                                    // 00000000D284: BF800000
	s_nop 0                                                    // 00000000D288: BF800000
	s_nop 0                                                    // 00000000D28C: BF800000
	s_nop 0                                                    // 00000000D290: BF800000
	s_nop 0                                                    // 00000000D294: BF800000
	s_nop 0                                                    // 00000000D298: BF800000
	s_nop 0                                                    // 00000000D29C: BF800000
	s_nop 0                                                    // 00000000D2A0: BF800000
	s_nop 0                                                    // 00000000D2A4: BF800000
	s_nop 0                                                    // 00000000D2A8: BF800000
	s_nop 0                                                    // 00000000D2AC: BF800000
	s_nop 0                                                    // 00000000D2B0: BF800000
	s_nop 0                                                    // 00000000D2B4: BF800000
	s_nop 0                                                    // 00000000D2B8: BF800000
	s_nop 0                                                    // 00000000D2BC: BF800000
	s_nop 0                                                    // 00000000D2C0: BF800000
	s_nop 0                                                    // 00000000D2C4: BF800000
	s_nop 0                                                    // 00000000D2C8: BF800000
	s_nop 0                                                    // 00000000D2CC: BF800000
	s_nop 0                                                    // 00000000D2D0: BF800000
	s_nop 0                                                    // 00000000D2D4: BF800000
	s_nop 0                                                    // 00000000D2D8: BF800000
	s_nop 0                                                    // 00000000D2DC: BF800000
	s_nop 0                                                    // 00000000D2E0: BF800000
	s_nop 0                                                    // 00000000D2E4: BF800000
	s_nop 0                                                    // 00000000D2E8: BF800000
	s_nop 0                                                    // 00000000D2EC: BF800000
	s_nop 0                                                    // 00000000D2F0: BF800000
	s_nop 0                                                    // 00000000D2F4: BF800000
	s_nop 0                                                    // 00000000D2F8: BF800000
	s_nop 0                                                    // 00000000D2FC: BF800000
	s_nop 0                                                    // 00000000D300: BF800000
	s_nop 0                                                    // 00000000D304: BF800000
	s_nop 0                                                    // 00000000D308: BF800000
	s_nop 0                                                    // 00000000D30C: BF800000
	s_nop 0                                                    // 00000000D310: BF800000
	s_nop 0                                                    // 00000000D314: BF800000
	s_nop 0                                                    // 00000000D318: BF800000
	s_nop 0                                                    // 00000000D31C: BF800000
	s_nop 0                                                    // 00000000D320: BF800000
	s_nop 0                                                    // 00000000D324: BF800000
	s_nop 0                                                    // 00000000D328: BF800000
	s_nop 0                                                    // 00000000D32C: BF800000
	s_nop 0                                                    // 00000000D330: BF800000
	s_nop 0                                                    // 00000000D334: BF800000
	s_nop 0                                                    // 00000000D338: BF800000
	s_nop 0                                                    // 00000000D33C: BF800000
	s_nop 0                                                    // 00000000D340: BF800000
	s_nop 0                                                    // 00000000D344: BF800000
	s_nop 0                                                    // 00000000D348: BF800000
	s_nop 0                                                    // 00000000D34C: BF800000
	s_nop 0                                                    // 00000000D350: BF800000
	s_nop 0                                                    // 00000000D354: BF800000
	s_nop 0                                                    // 00000000D358: BF800000
	s_nop 0                                                    // 00000000D35C: BF800000
	s_nop 0                                                    // 00000000D360: BF800000
	s_nop 0                                                    // 00000000D364: BF800000
	s_nop 0                                                    // 00000000D368: BF800000
	s_nop 0                                                    // 00000000D36C: BF800000
	s_nop 0                                                    // 00000000D370: BF800000
	s_nop 0                                                    // 00000000D374: BF800000
	s_nop 0                                                    // 00000000D378: BF800000
	s_nop 0                                                    // 00000000D37C: BF800000
	s_nop 0                                                    // 00000000D380: BF800000
	s_nop 0                                                    // 00000000D384: BF800000
	s_nop 0                                                    // 00000000D388: BF800000
	s_nop 0                                                    // 00000000D38C: BF800000
	s_nop 0                                                    // 00000000D390: BF800000
	s_nop 0                                                    // 00000000D394: BF800000
	s_nop 0                                                    // 00000000D398: BF800000
	s_nop 0                                                    // 00000000D39C: BF800000
	s_nop 0                                                    // 00000000D3A0: BF800000
	s_nop 0                                                    // 00000000D3A4: BF800000
	s_nop 0                                                    // 00000000D3A8: BF800000
	s_nop 0                                                    // 00000000D3AC: BF800000
	s_nop 0                                                    // 00000000D3B0: BF800000
	s_nop 0                                                    // 00000000D3B4: BF800000
	s_nop 0                                                    // 00000000D3B8: BF800000
	s_nop 0                                                    // 00000000D3BC: BF800000
