
/data/gfx950/features.co:	file format elf64-amdgpu

Disassembly of section .text:

0000000000009a00 <shfl_down_sum>:
	s_load_dword s3, s[0:1], 0x2c                              // 000000009A00: C00200C0 0000002C
	s_load_dword s8, s[0:1], 0x18                              // 000000009A08: C0020200 00000018
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000009A10: C00A0100 00000000
	v_mov_b32_e32 v1, 0                                        // 000000009A18: 7E020280
	s_waitcnt lgkmcnt(0)                                       // 000000009A1C: BF8CC07F
	s_and_b32 s0, s3, 0xffff                                   // 000000009A20: 8600FF03 0000FFFF
	s_mul_i32 s2, s2, s0                                       // 000000009A28: 92020002
	v_add_u32_e32 v2, s2, v0                                   // 000000009A2C: 68040002
	v_cmp_gt_i32_e32 vcc, s8, v2                               // 000000009A30: 7D880408
	v_ashrrev_i32_e32 v3, 31, v2                               // 000000009A34: 2206049F
	s_and_saveexec_b64 s[0:1], vcc                             // 000000009A38: BE80206A
	s_cbranch_execz 6                                          // 000000009A3C: BF880006 <shfl_down_sum+0x58>
	v_mov_b32_e32 v4, s6                                       // 000000009A40: 7E080206
	v_mov_b32_e32 v5, s7                                       // 000000009A44: 7E0A0207
	v_lshl_add_u64 v[4:5], v[2:3], 2, v[4:5]                   // 000000009A48: D2080004 04110502
	global_load_dword v1, v[4:5], off                          // 000000009A50: DC508000 017F0004
	s_or_b64 exec, exec, s[0:1]                                // 000000009A58: 87FE007E
	v_mbcnt_lo_u32_b32 v4, -1, 0                               // 000000009A5C: D28C0004 000100C1
	v_mbcnt_hi_u32_b32 v4, -1, v4                              // 000000009A64: D28D0004 000208C1
	v_mov_b32_e32 v5, 0x80                                     // 000000009A6C: 7E0A02FF 00000080
	v_lshl_or_b32 v5, v4, 2, v5                                // 000000009A74: D2000005 04150504
	s_waitcnt vmcnt(0)                                         // 000000009A7C: BF8C0F70
	ds_bpermute_b32 v5, v5, v1                                 // 000000009A80: D87E0000 05000105
	v_and_b32_e32 v6, 63, v4                                   // 000000009A88: 260C08BF
	v_cmp_gt_u32_e32 vcc, 48, v6                               // 000000009A8C: 7D980CB0
	v_and_b32_e32 v0, 63, v0                                   // 000000009A90: 260000BF
	s_waitcnt lgkmcnt(0)                                       // 000000009A94: BF8CC07F
	v_add_u32_e32 v1, v5, v1                                   // 000000009A98: 68020305
	v_cndmask_b32_e64 v7, 0, 16, vcc                           // 000000009A9C: D1000007 01A92080
	v_add_lshl_u32 v5, v7, v4, 2                               // 000000009AA4: D1FE0005 020A0907
	ds_bpermute_b32 v5, v5, v1                                 // 000000009AAC: D87E0000 05000105
	v_cmp_gt_u32_e32 vcc, 56, v6                               // 000000009AB4: 7D980CB8
	s_waitcnt lgkmcnt(0)                                       // 000000009AB8: BF8CC07F
	v_add_u32_e32 v1, v5, v1                                   // 000000009ABC: 68020305
	v_cndmask_b32_e64 v7, 0, 8, vcc                            // 000000009AC0: D1000007 01A91080
	v_add_lshl_u32 v7, v7, v4, 2                               // 000000009AC8: D1FE0007 020A0907
	ds_bpermute_b32 v5, v7, v1                                 // 000000009AD0: D87E0000 05000107
	v_cmp_gt_u32_e32 vcc, 60, v6                               // 000000009AD8: 7D980CBC
	s_waitcnt lgkmcnt(0)                                       // 000000009ADC: BF8CC07F
	v_add_u32_e32 v1, v5, v1                                   // 000000009AE0: 68020305
	v_cndmask_b32_e64 v7, 0, 4, vcc                            // 000000009AE4: D1000007 01A90880
	v_add_lshl_u32 v7, v7, v4, 2                               // 000000009AEC: D1FE0007 020A0907
	ds_bpermute_b32 v5, v7, v1                                 // 000000009AF4: D87E0000 05000107
	v_cmp_gt_u32_e32 vcc, 62, v6                               // 000000009AFC: 7D980CBE
	s_waitcnt lgkmcnt(0)                                       // 000000009B00: BF8CC07F
	v_add_u32_e32 v1, v5, v1                                   // 000000009B04: 68020305
	v_cndmask_b32_e64 v7, 0, 2, vcc                            // 000000009B08: D1000007 01A90480
	v_add_lshl_u32 v7, v7, v4, 2                               // 000000009B10: D1FE0007 020A0907
	ds_bpermute_b32 v5, v7, v1                                 // 000000009B18: D87E0000 05000107
	v_cmp_ne_u32_e32 vcc, 63, v6                               // 000000009B20: 7D9A0CBF
	s_waitcnt lgkmcnt(0)                                       // 000000009B24: BF8CC07F
	v_add_u32_e32 v1, v5, v1                                   // 000000009B28: 68020305
	v_addc_co_u32_e32 v4, vcc, 0, v4, vcc                      // 000000009B2C: 38080880
	v_lshlrev_b32_e32 v4, 2, v4                                // 000000009B30: 24080882
	ds_bpermute_b32 v4, v4, v1                                 // 000000009B34: D87E0000 04000104
	v_cmp_eq_u32_e32 vcc, 0, v0                                // 000000009B3C: 7D940080
	s_and_saveexec_b64 s[0:1], vcc                             // 000000009B40: BE80206A
	s_cbranch_execz 12                                         // 000000009B44: BF88000C <shfl_down_sum+0x178>
	v_lshrrev_b32_e32 v0, 26, v3                               // 000000009B48: 2000069A
	v_add_u32_e32 v0, v2, v0                                   // 000000009B4C: 68000102
	v_ashrrev_i32_e32 v0, 6, v0                                // 000000009B50: 22000086
	v_mov_b32_e32 v6, s4                                       // 000000009B54: 7E0C0204
	v_mov_b32_e32 v7, s5                                       // 000000009B58: 7E0E0205
	s_waitcnt lgkmcnt(0)                                       // 000000009B5C: BF8CC07F
	v_add_u32_e32 v4, v4, v1                                   // 000000009B60: 68080304
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000009B64: 2202009F
	v_lshl_add_u64 v[0:1], v[0:1], 2, v[6:7]                   // 000000009B68: D2080000 04190500
	global_store_dword v[0:1], v4, off                         // 000000009B70: DC708000 007F0400
	s_endpgm                                                   // 000000009B78: BF810000
	s_nop 0                                                    // 000000009B7C: BF800000
	s_nop 0                                                    // 000000009B80: BF800000
	s_nop 0                                                    // 000000009B84: BF800000
	s_nop 0                                                    // 000000009B88: BF800000
	s_nop 0                                                    // 000000009B8C: BF800000
	s_nop 0                                                    // 000000009B90: BF800000
	s_nop 0                                                    // 000000009B94: BF800000
	s_nop 0                                                    // 000000009B98: BF800000
	s_nop 0                                                    // 000000009B9C: BF800000
	s_nop 0                                                    // 000000009BA0: BF800000
	s_nop 0                                                    // 000000009BA4: BF800000
	s_nop 0                                                    // 000000009BA8: BF800000
	s_nop 0                                                    // 000000009BAC: BF800000
	s_nop 0                                                    // 000000009BB0: BF800000
	s_nop 0                                                    // 000000009BB4: BF800000
	s_nop 0                                                    // 000000009BB8: BF800000
	s_nop 0                                                    // 000000009BBC: BF800000
	s_nop 0                                                    // 000000009BC0: BF800000
	s_nop 0                                                    // 000000009BC4: BF800000
	s_nop 0                                                    // 000000009BC8: BF800000
	s_nop 0                                                    // 000000009BCC: BF800000
	s_nop 0                                                    // 000000009BD0: BF800000
	s_nop 0                                                    // 000000009BD4: BF800000
	s_nop 0                                                    // 000000009BD8: BF800000
	s_nop 0                                                    // 000000009BDC: BF800000
	s_nop 0                                                    // 000000009BE0: BF800000
	s_nop 0                                                    // 000000009BE4: BF800000
	s_nop 0                                                    // 000000009BE8: BF800000
	s_nop 0                                                    // 000000009BEC: BF800000
	s_nop 0                                                    // 000000009BF0: BF800000
	s_nop 0                                                    // 000000009BF4: BF800000
	s_nop 0                                                    // 000000009BF8: BF800000
	s_nop 0                                                    // 000000009BFC: BF800000

0000000000009c00 <shfl_xor_sum>:
	s_load_dword s3, s[0:1], 0x2c                              // 000000009C00: C00200C0 0000002C
	s_load_dword s8, s[0:1], 0x18                              // 000000009C08: C0020200 00000018
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000009C10: C00A0100 00000000
	v_mov_b32_e32 v2, 0                                        // 000000009C18: 7E040280
	s_waitcnt lgkmcnt(0)                                       // 000000009C1C: BF8CC07F
	s_and_b32 s0, s3, 0xffff                                   // 000000009C20: 8600FF03 0000FFFF
	s_mul_i32 s2, s2, s0                                       // 000000009C28: 92020002
	v_add_u32_e32 v0, s2, v0                                   // 000000009C2C: 68000002
	v_cmp_gt_i32_e32 vcc, s8, v0                               // 000000009C30: 7D880008
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000009C34: 2202009F
	s_and_saveexec_b64 s[0:1], vcc                             // 000000009C38: BE80206A
	s_cbranch_execz 6                                          // 000000009C3C: BF880006 <shfl_xor_sum+0x58>
	v_mov_b32_e32 v2, s6                                       // 000000009C40: 7E040206
	v_mov_b32_e32 v3, s7                                       // 000000009C44: 7E060207
	v_lshl_add_u64 v[2:3], v[0:1], 2, v[2:3]                   // 000000009C48: D2080002 04090500
	global_load_dword v2, v[2:3], off                          // 000000009C50: DC508000 027F0002
	s_or_b64 exec, exec, s[0:1]                                // 000000009C58: 87FE007E
	v_mbcnt_lo_u32_b32 v3, -1, 0                               // 000000009C5C: D28C0003 000100C1
	v_mbcnt_hi_u32_b32 v3, -1, v3                              // 000000009C64: D28D0003 000206C1
	v_and_b32_e32 v4, 64, v3                                   // 000000009C6C: 260806C0
	v_add_u32_e32 v4, 64, v4                                   // 000000009C70: 680808C0
	v_xor_b32_e32 v5, 1, v3                                    // 000000009C74: 2A0A0681
	v_cmp_lt_i32_e64 s[0:1], v5, v4                            // 000000009C78: D0C10000 00020905
	v_xor_b32_e32 v6, 2, v3                                    // 000000009C80: 2A0C0682
	s_nop 0                                                    // 000000009C84: BF800000
	v_cndmask_b32_e64 v5, v3, v5, s[0:1]                       // 000000009C88: D1000005 00020B03
	v_lshlrev_b32_e32 v5, 2, v5                                // 000000009C90: 240A0A82
	s_waitcnt vmcnt(0)                                         // 000000009C94: BF8C0F70
	ds_bpermute_b32 v5, v5, v2                                 // 000000009C98: D87E0000 05000205
	v_cmp_lt_i32_e64 s[0:1], v6, v4                            // 000000009CA0: D0C10000 00020906
	s_waitcnt lgkmcnt(0)                                       // 000000009CA8: BF8CC07F
	v_add_u32_e32 v2, v5, v2                                   // 000000009CAC: 68040505
	v_cndmask_b32_e64 v5, v3, v6, s[0:1]                       // 000000009CB0: D1000005 00020D03
	v_lshlrev_b32_e32 v5, 2, v5                                // 000000009CB8: 240A0A82
	ds_bpermute_b32 v5, v5, v2                                 // 000000009CBC: D87E0000 05000205
	v_xor_b32_e32 v6, 4, v3                                    // 000000009CC4: 2A0C0684
	v_cmp_lt_i32_e64 s[0:1], v6, v4                            // 000000009CC8: D0C10000 00020906
	s_waitcnt lgkmcnt(0)                                       // 000000009CD0: BF8CC07F
	v_add_u32_e32 v2, v5, v2                                   // 000000009CD4: 68040505
	v_cndmask_b32_e64 v5, v3, v6, s[0:1]                       // 000000009CD8: D1000005 00020D03
	v_lshlrev_b32_e32 v5, 2, v5                                // 000000009CE0: 240A0A82
	ds_bpermute_b32 v5, v5, v2                                 // 000000009CE4: D87E0000 05000205
	v_xor_b32_e32 v6, 8, v3                                    // 000000009CEC: 2A0C0688
	v_cmp_lt_i32_e64 s[0:1], v6, v4                            // 000000009CF0: D0C10000 00020906
	s_waitcnt lgkmcnt(0)                                       // 000000009CF8: BF8CC07F
	v_add_u32_e32 v2, v5, v2                                   // 000000009CFC: 68040505
	v_cndmask_b32_e64 v5, v3, v6, s[0:1]                       // 000000009D00: D1000005 00020D03
	v_lshlrev_b32_e32 v5, 2, v5                                // 000000009D08: 240A0A82
	ds_bpermute_b32 v5, v5, v2                                 // 000000009D0C: D87E0000 05000205
	v_xor_b32_e32 v6, 16, v3                                   // 000000009D14: 2A0C0690
	v_cmp_lt_i32_e64 s[0:1], v6, v4                            // 000000009D18: D0C10000 00020906
	s_waitcnt lgkmcnt(0)                                       // 000000009D20: BF8CC07F
	v_add_u32_e32 v2, v5, v2                                   // 000000009D24: 68040505
	v_cndmask_b32_e64 v5, v3, v6, s[0:1]                       // 000000009D28: D1000005 00020D03
	v_lshlrev_b32_e32 v5, 2, v5                                // 000000009D30: 240A0A82
	ds_bpermute_b32 v5, v5, v2                                 // 000000009D34: D87E0000 05000205
	v_xor_b32_e32 v6, 32, v3                                   // 000000009D3C: 2A0C06A0
	v_cmp_lt_i32_e64 s[0:1], v6, v4                            // 000000009D40: D0C10000 00020906
	s_waitcnt lgkmcnt(0)                                       // 000000009D48: BF8CC07F
	v_add_u32_e32 v2, v5, v2                                   // 000000009D4C: 68040505
	v_cndmask_b32_e64 v3, v3, v6, s[0:1]                       // 000000009D50: D1000003 00020D03
	v_lshlrev_b32_e32 v3, 2, v3                                // 000000009D58: 24060682
	ds_bpermute_b32 v3, v3, v2                                 // 000000009D5C: D87E0000 03000203
	s_and_saveexec_b64 s[0:1], vcc                             // 000000009D64: BE80206A
	s_cbranch_execz 8                                          // 000000009D68: BF880008 <shfl_xor_sum+0x18c>
	v_mov_b32_e32 v4, s4                                       // 000000009D6C: 7E080204
	v_mov_b32_e32 v5, s5                                       // 000000009D70: 7E0A0205
	s_waitcnt lgkmcnt(0)                                       // 000000009D74: BF8CC07F
	v_add_u32_e32 v2, v3, v2                                   // 000000009D78: 68040503
	v_lshl_add_u64 v[0:1], v[0:1], 2, v[4:5]                   // 000000009D7C: D2080000 04110500
	global_store_dword v[0:1], v2, off                         // 000000009D84: DC708000 007F0200
	s_endpgm                                                   // 000000009D8C: BF810000
	s_nop 0                                                    // 000000009D90: BF800000
	s_nop 0                                                    // 000000009D94: BF800000
	s_nop 0                                                    // 000000009D98: BF800000
	s_nop 0                                                    // 000000009D9C: BF800000
	s_nop 0                                                    // 000000009DA0: BF800000
	s_nop 0                                                    // 000000009DA4: BF800000
	s_nop 0                                                    // 000000009DA8: BF800000
	s_nop 0                                                    // 000000009DAC: BF800000
	s_nop 0                                                    // 000000009DB0: BF800000
	s_nop 0                                                    // 000000009DB4: BF800000
	s_nop 0                                                    // 000000009DB8: BF800000
	s_nop 0                                                    // 000000009DBC: BF800000
	s_nop 0                                                    // 000000009DC0: BF800000
	s_nop 0                                                    // 000000009DC4: BF800000
	s_nop 0                                                    // 000000009DC8: BF800000
	s_nop 0                                                    // 000000009DCC: BF800000
	s_nop 0                                                    // 000000009DD0: BF800000
	s_nop 0                                                    // 000000009DD4: BF800000
	s_nop 0                                                    // 000000009DD8: BF800000
	s_nop 0                                                    // 000000009DDC: BF800000
	s_nop 0                                                    // 000000009DE0: BF800000
	s_nop 0                                                    // 000000009DE4: BF800000
	s_nop 0                                                    // 000000009DE8: BF800000
	s_nop 0                                                    // 000000009DEC: BF800000
	s_nop 0                                                    // 000000009DF0: BF800000
	s_nop 0                                                    // 000000009DF4: BF800000
	s_nop 0                                                    // 000000009DF8: BF800000
	s_nop 0                                                    // 000000009DFC: BF800000

0000000000009e00 <shfl_index>:
	s_load_dword s3, s[0:1], 0x2c                              // 000000009E00: C00200C0 0000002C
	s_load_dword s8, s[0:1], 0x18                              // 000000009E08: C0020200 00000018
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000009E10: C00A0100 00000000
	v_mov_b32_e32 v1, 0                                        // 000000009E18: 7E020280
	s_waitcnt lgkmcnt(0)                                       // 000000009E1C: BF8CC07F
	s_and_b32 s0, s3, 0xffff                                   // 000000009E20: 8600FF03 0000FFFF
	s_mul_i32 s2, s2, s0                                       // 000000009E28: 92020002
	v_add_u32_e32 v2, s2, v0                                   // 000000009E2C: 68040002
	v_cmp_gt_i32_e32 vcc, s8, v2                               // 000000009E30: 7D880408
	v_ashrrev_i32_e32 v3, 31, v2                               // 000000009E34: 2206049F
	s_and_saveexec_b64 s[0:1], vcc                             // 000000009E38: BE80206A
	s_cbranch_execz 6                                          // 000000009E3C: BF880006 <shfl_index+0x58>
	v_mov_b32_e32 v4, s6                                       // 000000009E40: 7E080206
	v_mov_b32_e32 v5, s7                                       // 000000009E44: 7E0A0207
	v_lshl_add_u64 v[4:5], v[2:3], 2, v[4:5]                   // 000000009E48: D2080004 04110502
	global_load_dword v1, v[4:5], off                          // 000000009E50: DC508000 017F0004
	s_or_b64 exec, exec, s[0:1]                                // 000000009E58: 87FE007E
	v_mad_u32_u24 v0, v0, 7, 3                                 // 000000009E5C: D1C30000 020D0F00
	v_mbcnt_lo_u32_b32 v4, -1, 0                               // 000000009E64: D28C0004 000100C1
	v_and_b32_e32 v0, 63, v0                                   // 000000009E6C: 260000BF
	v_mbcnt_hi_u32_b32 v4, -1, v4                              // 000000009E70: D28D0004 000208C1
	v_and_or_b32 v0, v4, 64, v0                                // 000000009E78: D2010000 04018104
	v_lshlrev_b32_e32 v0, 2, v0                                // 000000009E80: 24000082
	s_waitcnt vmcnt(0)                                         // 000000009E84: BF8C0F70
	ds_bpermute_b32 v0, v0, v1                                 // 000000009E88: D87E0000 00000100
	s_and_saveexec_b64 s[0:1], vcc                             // 000000009E90: BE80206A
	s_cbranch_execz 7                                          // 000000009E94: BF880007 <shfl_index+0xb4>
	v_mov_b32_e32 v4, s4                                       // 000000009E98: 7E080204
	v_mov_b32_e32 v5, s5                                       // 000000009E9C: 7E0A0205
	v_lshl_add_u64 v[2:3], v[2:3], 2, v[4:5]                   // 000000009EA0: D2080002 04110502
	s_waitcnt lgkmcnt(0)                                       // 000000009EA8: BF8CC07F
	global_store_dword v[2:3], v0, off                         // 000000009EAC: DC708000 007F0002
	s_endpgm                                                   // 000000009EB4: BF810000
	s_nop 0                                                    // 000000009EB8: BF800000
	s_nop 0                                                    // 000000009EBC: BF800000
	s_nop 0                                                    // 000000009EC0: BF800000
	s_nop 0                                                    // 000000009EC4: BF800000
	s_nop 0                                                    // 000000009EC8: BF800000
	s_nop 0                                                    // 000000009ECC: BF800000
	s_nop 0                                                    // 000000009ED0: BF800000
	s_nop 0                                                    // 000000009ED4: BF800000
	s_nop 0                                                    // 000000009ED8: BF800000
	s_nop 0                                                    // 000000009EDC: BF800000
	s_nop 0                                                    // 000000009EE0: BF800000
	s_nop 0                                                    // 000000009EE4: BF800000
	s_nop 0                                                    // 000000009EE8: BF800000
	s_nop 0                                                    // 000000009EEC: BF800000
	s_nop 0                                                    // 000000009EF0: BF800000
	s_nop 0                                                    // 000000009EF4: BF800000
	s_nop 0                                                    // 000000009EF8: BF800000
	s_nop 0                                                    // 000000009EFC: BF800000

0000000000009f00 <ballot_count>:
	s_load_dword s3, s[0:1], 0x2c                              // 000000009F00: C00200C0 0000002C
	s_load_dword s8, s[0:1], 0x18                              // 000000009F08: C0020200 00000018
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000009F10: C00A0100 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000009F18: BF8CC07F
	s_and_b32 s0, s3, 0xffff                                   // 000000009F1C: 8600FF03 0000FFFF
	s_mul_i32 s2, s2, s0                                       // 000000009F24: 92020002
	v_add_u32_e32 v2, s2, v0                                   // 000000009F28: 68040002
	v_cmp_gt_i32_e32 vcc, s8, v2                               // 000000009F2C: 7D880408
	s_mov_b64 s[0:1], 0                                        // 000000009F30: BE800180
	v_ashrrev_i32_e32 v3, 31, v2                               // 000000009F34: 2206049F
	s_and_saveexec_b64 s[2:3], vcc                             // 000000009F38: BE82206A
	s_cbranch_execz 11                                         // 000000009F3C: BF88000B <ballot_count+0x6c>
	v_mov_b32_e32 v4, s6                                       // 000000009F40: 7E080206
	v_mov_b32_e32 v5, s7                                       // 000000009F44: 7E0A0207
	v_lshl_add_u64 v[4:5], v[2:3], 2, v[4:5]                   // 000000009F48: D2080004 04110502
	global_load_dword v1, v[4:5], off                          // 000000009F50: DC508000 017F0004
	s_waitcnt vmcnt(0)                                         // 000000009F58: BF8C0F70
	v_and_b32_e32 v1, 1, v1                                    // 000000009F5C: 26020281
	v_cmp_eq_u32_e64 s[0:1], 1, v1                             // 000000009F60: D0CA0000 00020281
	s_and_b64 s[0:1], s[0:1], exec                             // 000000009F68: 86807E00
	s_or_b64 exec, exec, s[2:3]                                // 000000009F6C: 87FE027E
	v_cndmask_b32_e64 v1, 0, 1, s[0:1]                         // 000000009F70: D1000001 00010280
	v_cmp_ne_u32_e64 s[0:1], 0, v1                             // 000000009F78: D0CD0000 00020280
	s_and_saveexec_b64 s[2:3], vcc                             // 000000009F80: BE82206A
	s_cbranch_execz 19                                         // 000000009F84: BF880013 <ballot_count+0xd4>
	v_lshlrev_b64 v[0:1], v0, -1                               // 000000009F88: D28F0000 00018300
	v_bfi_b32 v0, v0, 0, s0                                    // 000000009F90: D1CA0000 00010100
	v_bfi_b32 v1, v1, 0, s1                                    // 000000009F98: D1CA0001 00050101
	v_bcnt_u32_b32 v0, v0, 0                                   // 000000009FA0: D28B0000 00010100
	v_mov_b32_e32 v4, s4                                       // 000000009FA8: 7E080204
	v_mov_b32_e32 v5, s5                                       // 000000009FAC: 7E0A0205
	s_bcnt1_i32_b64 s2, s[0:1]                                 // 000000009FB0: BE820D00
	v_bcnt_u32_b32 v0, v1, v0                                  // 000000009FB4: D28B0000 00020101
	v_lshl_add_u64 v[2:3], v[2:3], 2, v[4:5]                   // 000000009FBC: D2080002 04110502
	v_lshl_or_b32 v0, s2, 16, v0                               // 000000009FC4: D2000000 04012002
	global_store_dword v[2:3], v0, off                         // 000000009FCC: DC708000 007F0002
	s_endpgm                                                   // 000000009FD4: BF810000
	s_nop 0                                                    // 000000009FD8: BF800000
	s_nop 0                                                    // 000000009FDC: BF800000
	s_nop 0                                                    // 000000009FE0: BF800000
	s_nop 0                                                    // 000000009FE4: BF800000
	s_nop 0                                                    // 000000009FE8: BF800000
	s_nop 0                                                    // 000000009FEC: BF800000
	s_nop 0                                                    // 000000009FF0: BF800000
	s_nop 0                                                    // 000000009FF4: BF800000
	s_nop 0                                                    // 000000009FF8: BF800000
	s_nop 0                                                    // 000000009FFC: BF800000

000000000000a000 <packed_f32>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000A000: C00200C0 0000002C
	s_load_dword s4, s[0:1], 0x18                              // 00000000A008: C0020100 00000018
	s_waitcnt lgkmcnt(0)                                       // 00000000A010: BF8CC07F
	s_and_b32 s3, s3, 0xffff                                   // 00000000A014: 8603FF03 0000FFFF
	s_mul_i32 s2, s2, s3                                       // 00000000A01C: 92020302
	v_add_lshl_u32 v0, s2, v0, 1                               // 00000000A020: D1FE0000 02060002
	v_or_b32_e32 v1, 1, v0                                     // 00000000A028: 28020081
	v_cmp_gt_i32_e32 vcc, s4, v1                               // 00000000A02C: 7D880204
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000A030: BE82206A
	s_cbranch_execz 26                                         // 00000000A034: BF88001A <packed_f32+0xa0>
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000A038: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000A040: C0060080 00000010
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000A048: 2202009F
	v_lshlrev_b64 v[0:1], 2, v[0:1]                            // 00000000A04C: D28F0000 00020082
	s_waitcnt lgkmcnt(0)                                       // 00000000A054: BF8CC07F
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[0:1]                   // 00000000A058: D2080002 04010006
	v_lshl_add_u64 v[4:5], s[2:3], 0, v[0:1]                   // 00000000A060: D2080004 04010002
	global_load_dwordx2 v[6:7], v[2:3], off                    // 00000000A068: DC548000 067F0002
	global_load_dwordx2 v[8:9], v[4:5], off                    // 00000000A070: DC548000 087F0004
	v_lshl_add_u64 v[0:1], s[4:5], 0, v[0:1]                   // 00000000A078: D2080000 04010004
	s_waitcnt vmcnt(0)                                         // 00000000A080: BF8C0F70
	v_pk_fma_f32 v[2:3], v[6:7], v[8:9], v[6:7]                // 00000000A084: D3B04002 1C1A1106
	s_nop 0                                                    // 00000000A08C: BF800000
	v_pk_add_f32 v[2:3], v[8:9], v[2:3]                        // 00000000A090: D3B24002 18020508
	global_store_dwordx2 v[0:1], v[2:3], off                   // 00000000A098: DC748000 007F0200
	s_endpgm                                                   // 00000000A0A0: BF810000
	s_nop 0                                                    // 00000000A0A4: BF800000
	s_nop 0                                                    // 00000000A0A8: BF800000
	s_nop 0                                                    // 00000000A0AC: BF800000
	s_nop 0                                                    // 00000000A0B0: BF800000
	s_nop 0                                                    // 00000000A0B4: BF800000
	s_nop 0                                                    // 00000000A0B8: BF800000
	s_nop 0                                                    // 00000000A0BC: BF800000
	s_nop 0                                                    // 00000000A0C0: BF800000
	s_nop 0                                                    // 00000000A0C4: BF800000
	s_nop 0                                                    // 00000000A0C8: BF800000
	s_nop 0                                                    // 00000000A0CC: BF800000
	s_nop 0                                                    // 00000000A0D0: BF800000
	s_nop 0                                                    // 00000000A0D4: BF800000
	s_nop 0                                                    // 00000000A0D8: BF800000
	s_nop 0                                                    // 00000000A0DC: BF800000
	s_nop 0                                                    // 00000000A0E0: BF800000
	s_nop 0                                                    // 00000000A0E4: BF800000
	s_nop 0                                                    // 00000000A0E8: BF800000
	s_nop 0                                                    // 00000000A0EC: BF800000
	s_nop 0                                                    // 00000000A0F0: BF800000
	s_nop 0                                                    // 00000000A0F4: BF800000
	s_nop 0                                                    // 00000000A0F8: BF800000
	s_nop 0                                                    // 00000000A0FC: BF800000

000000000000a100 <divide>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000A100: C00200C0 0000002C
	s_load_dword s4, s[0:1], 0x18                              // 00000000A108: C0020100 00000018
	s_waitcnt lgkmcnt(0)                                       // 00000000A110: BF8CC07F
	s_and_b32 s3, s3, 0xffff                                   // 00000000A114: 8603FF03 0000FFFF
	s_mul_i32 s2, s2, s3                                       // 00000000A11C: 92020302
	v_add_u32_e32 v0, s2, v0                                   // 00000000A120: 68000002
	v_cmp_gt_i32_e32 vcc, s4, v0                               // 00000000A124: 7D880004
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000A128: BE82206A
	s_cbranch_execz 78                                         // 00000000A12C: BF88004E <divide+0x168>
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000A130: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000A138: C0060080 00000010
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000A140: 2202009F
	v_lshlrev_b64 v[2:3], 2, v[0:1]                            // 00000000A144: D28F0002 00020082
	v_lshlrev_b32_e32 v0, 1, v0                                // 00000000A14C: 24000081
	s_waitcnt lgkmcnt(0)                                       // 00000000A150: BF8CC07F
	v_lshl_add_u64 v[4:5], s[6:7], 0, v[2:3]                   // 00000000A154: D2080004 04090006
	v_lshl_add_u64 v[2:3], s[2:3], 0, v[2:3]                   // 00000000A15C: D2080002 04090002
	global_load_dword v6, v[4:5], off                          // 00000000A164: DC508000 067F0004
	global_load_dword v7, v[2:3], off                          // 00000000A16C: DC508000 077F0002
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000A174: 2202009F
	v_mov_b32_e32 v2, s4                                       // 00000000A178: 7E040204
	v_mov_b32_e32 v3, s5                                       // 00000000A17C: 7E060205
	s_mov_b32 s2, 0xf800000                                    // 00000000A180: BE8200FF 0F800000
	s_mov_b32 s3, 0x4f800000                                   // 00000000A188: BE8300FF 4F800000
	v_lshl_add_u64 v[0:1], v[0:1], 2, v[2:3]                   // 00000000A190: D2080000 04090500
	v_mov_b32_e32 v4, 0x260                                    // 00000000A198: 7E0802FF 00000260
	s_waitcnt vmcnt(1)                                         // 00000000A1A0: BF8C0F71
	v_mul_f32_e64 v3, |v6|, s3                                 // 00000000A1A4: D1050103 00000706
	s_waitcnt vmcnt(0)                                         // 00000000A1AC: BF8C0F70
	v_div_scale_f32 v2, s[0:1], v7, v7, v6                     // 00000000A1B0: D1E00002 041A0F07
	v_cmp_lt_f32_e64 s[0:1], |v6|, s2                          // 00000000A1B8: D0410100 00000506
	v_rcp_f32_e32 v5, v2                                       // 00000000A1C0: 7E0A4502
	v_div_scale_f32 v9, vcc, v6, v7, v6                        // 00000000A1C4: D1E06A09 041A0F06
	v_cndmask_b32_e64 v3, |v6|, v3, s[0:1]                     // 00000000A1CC: D1000103 00020706
	v_sqrt_f32_e32 v8, v3                                      // 00000000A1D4: 7E104F03
	v_fma_f32 v10, -v2, v5, 1.0                                // 00000000A1D8: D1CB000A 23CA0B02
	v_fmac_f32_e32 v5, v10, v5                                 // 00000000A1E0: 760A0B0A
	v_mul_f32_e32 v12, v9, v5                                  // 00000000A1E4: 0A180B09
	v_add_u32_e32 v10, -1, v8                                  // 00000000A1E8: 681410C1
	v_add_u32_e32 v11, 1, v8                                   // 00000000A1EC: 68161081
	v_fma_f32 v13, -v10, v8, v3                                // 00000000A1F0: D1CB000D 240E110A
	v_fma_f32 v14, -v11, v8, v3                                // 00000000A1F8: D1CB000E 240E110B
	v_cmp_ge_f32_e64 s[2:3], 0, v13                            // 00000000A200: D0460002 00021A80
	v_fma_f32 v15, -v2, v12, v9                                // 00000000A208: D1CB000F 24261902
	v_fmac_f32_e32 v12, v15, v5                                // 00000000A210: 76180B0F
	v_cndmask_b32_e64 v8, v8, v10, s[2:3]                      // 00000000A214: D1000008 000A1508
	v_cmp_lt_f32_e64 s[2:3], 0, v14                            // 00000000A21C: D0410002 00021C80
	v_fma_f32 v2, -v2, v12, v9                                 // 00000000A224: D1CB0002 24261902
	v_div_fmas_f32 v2, v2, v5, v12                             // 00000000A22C: D1E20002 04320B02
	v_cndmask_b32_e64 v8, v8, v11, s[2:3]                      // 00000000A234: D1000008 000A1708
	v_mul_f32_e32 v9, 0x37800000, v8                           // 00000000A23C: 0A1210FF 37800000
	v_cndmask_b32_e64 v5, v8, v9, s[0:1]                       // 00000000A244: D1000005 00021308
	v_cmp_class_f32_e32 vcc, v3, v4                            // 00000000A24C: 7C200903
	v_div_fixup_f32 v2, v2, v7, v6                             // 00000000A250: D1DE0002 041A0F02
	s_nop 0                                                    // 00000000A258: BF800000
	v_cndmask_b32_e32 v3, v5, v3, vcc                          // 00000000A25C: 00060705
	global_store_dwordx2 v[0:1], v[2:3], off                   // 00000000A260: DC748000 007F0200
	s_endpgm                                                   // 00000000A268: BF810000
	s_nop 0                                                    // 00000000A26C: BF800000
	s_nop 0                                                    // 00000000A270: BF800000
	s_nop 0                                                    // 00000000A274: BF800000
	s_nop 0                                                    // 00000000A278: BF800000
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

000000000000a300 <count_zeros>:
	s_load_dword s4, s[0:1], 0x2c                              // 00000000A300: C0020100 0000002C
	s_load_dword s3, s[0:1], 0x18                              // 00000000A308: C00200C0 00000018
	s_waitcnt lgkmcnt(0)                                       // 00000000A310: BF8CC07F
	s_and_b32 s4, s4, 0xffff                                   // 00000000A314: 8604FF04 0000FFFF
	s_mul_i32 s4, s2, s4                                       // 00000000A31C: 92040402
	v_add_u32_e32 v0, s4, v0                                   // 00000000A320: 68000004
	v_cmp_gt_i32_e32 vcc, s3, v0                               // 00000000A324: 7D880003
	s_and_saveexec_b64 s[4:5], vcc                             // 00000000A328: BE84206A
	s_cbranch_execz 22                                         // 00000000A32C: BF880016 <count_zeros+0x88>
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000A330: C00A0100 00000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000A338: 2202009F
	v_lshlrev_b64 v[0:1], 2, v[0:1]                            // 00000000A33C: D28F0000 00020082
	s_add_i32 s3, s3, s2                                       // 00000000A344: 81030203
	s_flbit_i32_b32 s0, s3                                     // 00000000A348: BE801203
	s_waitcnt lgkmcnt(0)                                       // 00000000A34C: BF8CC07F
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[0:1]                   // 00000000A350: D2080002 04010006
	global_load_dword v2, v[2:3], off                          // 00000000A358: DC508000 027F0002
	s_min_u32 s0, s0, 32                                       // 00000000A360: 8380A000
	v_lshl_add_u64 v[0:1], s[4:5], 0, v[0:1]                   // 00000000A364: D2080000 04010004
	s_waitcnt vmcnt(0)                                         // 00000000A36C: BF8C0F70
	v_ffbh_u32_e32 v2, v2                                      // 00000000A370: 7E045B02
	v_min_u32_e32 v2, 32, v2                                   // 00000000A374: 1C0404A0
	v_lshl_or_b32 v2, v2, 8, s0                                // 00000000A378: D2000002 00011102
	global_store_dword v[0:1], v2, off                         // 00000000A380: DC708000 007F0200
	s_endpgm                                                   // 00000000A388: BF810000
	s_nop 0                                                    // 00000000A38C: BF800000
	s_nop 0                                                    // 00000000A390: BF800000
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

000000000000a400 <block_sum>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000A400: C00200C0 0000002C
	s_load_dword s9, s[0:1], 0x18                              // 00000000A408: C0020240 00000018
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000A410: C00A0100 00000000
	v_mov_b32_e32 v1, 0                                        // 00000000A418: 7E020280
	s_waitcnt lgkmcnt(0)                                       // 00000000A41C: BF8CC07F
	s_and_b32 s8, s3, 0xffff                                   // 00000000A420: 8608FF03 0000FFFF
	s_mul_i32 s0, s2, s8                                       // 00000000A428: 92000802
	v_add_u32_e32 v2, s0, v0                                   // 00000000A42C: 68040000
	v_cmp_gt_i32_e32 vcc, s9, v2                               // 00000000A430: 7D880409
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000A434: BE80206A
	s_cbranch_execz 7                                          // 00000000A438: BF880007 <block_sum+0x58>
	v_mov_b32_e32 v4, s6                                       // 00000000A43C: 7E080206
	v_mov_b32_e32 v5, s7                                       // 00000000A440: 7E0A0207
	v_ashrrev_i32_e32 v3, 31, v2                               // 00000000A444: 2206049F
	v_lshl_add_u64 v[2:3], v[2:3], 2, v[4:5]                   // 00000000A448: D2080002 04110502
	global_load_dword v1, v[2:3], off                          // 00000000A450: DC508000 017F0002
	s_or_b64 exec, exec, s[0:1]                                // 00000000A458: 87FE007E
	v_mbcnt_lo_u32_b32 v2, -1, 0                               // 00000000A45C: D28C0002 000100C1
	v_mbcnt_hi_u32_b32 v2, -1, v2                              // 00000000A464: D28D0002 000204C1
	v_mov_b32_e32 v3, 0x80                                     // 00000000A46C: 7E0602FF 00000080
	v_lshl_or_b32 v3, v2, 2, v3                                // 00000000A474: D2000003 040D0502
	s_waitcnt vmcnt(0)                                         // 00000000A47C: BF8C0F70
	ds_bpermute_b32 v3, v3, v1                                 // 00000000A480: D87E0000 03000103
	v_and_b32_e32 v4, 63, v2                                   // 00000000A488: 260804BF
	v_cmp_gt_u32_e32 vcc, 48, v4                               // 00000000A48C: 7D9808B0
	s_waitcnt lgkmcnt(0)                                       // 00000000A490: BF8CC07F
	v_add_u32_e32 v1, v3, v1                                   // 00000000A494: 68020303
	v_cndmask_b32_e64 v5, 0, 16, vcc                           // 00000000A498: D1000005 01A92080
	v_add_lshl_u32 v3, v5, v2, 2                               // 00000000A4A0: D1FE0003 020A0505
	ds_bpermute_b32 v3, v3, v1                                 // 00000000A4A8: D87E0000 03000103
	v_cmp_gt_u32_e32 vcc, 56, v4                               // 00000000A4B0: 7D9808B8
	s_waitcnt lgkmcnt(0)                                       // 00000000A4B4: BF8CC07F
	v_add_u32_e32 v1, v3, v1                                   // 00000000A4B8: 68020303
	v_cndmask_b32_e64 v5, 0, 8, vcc                            // 00000000A4BC: D1000005 01A91080
	v_add_lshl_u32 v5, v5, v2, 2                               // 00000000A4C4: D1FE0005 020A0505
	ds_bpermute_b32 v3, v5, v1                                 // 00000000A4CC: D87E0000 03000105
	v_cmp_gt_u32_e32 vcc, 60, v4                               // 00000000A4D4: 7D9808BC
	s_waitcnt lgkmcnt(0)                                       // 00000000A4D8: BF8CC07F
	v_add_u32_e32 v1, v3, v1                                   // 00000000A4DC: 68020303
	v_cndmask_b32_e64 v5, 0, 4, vcc                            // 00000000A4E0: D1000005 01A90880
	v_add_lshl_u32 v5, v5, v2, 2                               // 00000000A4E8: D1FE0005 020A0505
	ds_bpermute_b32 v3, v5, v1                                 // 00000000A4F0: D87E0000 03000105
	v_cmp_gt_u32_e32 vcc, 62, v4                               // 00000000A4F8: 7D9808BE
	s_waitcnt lgkmcnt(0)                                       // 00000000A4FC: BF8CC07F
	v_add_u32_e32 v1, v3, v1                                   // 00000000A500: 68020303
	v_cndmask_b32_e64 v5, 0, 2, vcc                            // 00000000A504: D1000005 01A90480
	v_add_lshl_u32 v5, v5, v2, 2                               // 00000000A50C: D1FE0005 020A0505
	ds_bpermute_b32 v3, v5, v1                                 // 00000000A514: D87E0000 03000105
	v_cmp_ne_u32_e32 vcc, 63, v4                               // 00000000A51C: 7D9A08BF
	s_waitcnt lgkmcnt(0)                                       // 00000000A520: BF8CC07F
	v_add_u32_e32 v1, v3, v1                                   // 00000000A524: 68020303
	v_addc_co_u32_e32 v2, vcc, 0, v2, vcc                      // 00000000A528: 38040480
	v_lshlrev_b32_e32 v2, 2, v2                                // 00000000A52C: 24040482
	ds_bpermute_b32 v2, v2, v1                                 // 00000000A530: D87E0000 02000102
	v_and_b32_e32 v3, 63, v0                                   // 00000000A538: 260600BF
	v_cmp_eq_u32_e32 vcc, 0, v3                                // 00000000A53C: 7D940680
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000A540: BE80206A
	s_cbranch_execz 5                                          // 00000000A544: BF880005 <block_sum+0x15c>
	s_waitcnt lgkmcnt(0)                                       // 00000000A548: BF8CC07F
	v_add_u32_e32 v1, v2, v1                                   // 00000000A54C: 68020302
	v_lshrrev_b32_e32 v2, 4, v0                                // 00000000A550: 20040084
	ds_write_b32 v2, v1                                        // 00000000A554: D81A0000 00000102
	s_or_b64 exec, exec, s[0:1]                                // 00000000A55C: 87FE007E
	v_cmp_eq_u32_e32 vcc, 0, v0                                // 00000000A560: 7D940080
	s_waitcnt lgkmcnt(0)                                       // 00000000A564: BF8CC07F
	s_barrier                                                  // 00000000A568: BF8A0000
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000A56C: BE80206A
	s_cbranch_execz 136                                        // 00000000A570: BF880088 <block_sum+0x394>
	s_mov_b32 s3, 0                                            // 00000000A574: BE830080
	s_cmp_eq_u32 s8, 0                                         // 00000000A578: BF068008
	v_mov_b32_e32 v4, 0                                        // 00000000A57C: 7E080280
	v_mov_b32_e32 v0, 0                                        // 00000000A580: 7E000280
	s_cbranch_scc1 126                                         // 00000000A584: BF85007E <block_sum+0x380>
	s_add_i32 s0, s8, 63                                       // 00000000A588: 8100BF08
	s_lshr_b32 s6, s0, 6                                       // 00000000A58C: 8F068600
	s_cmpk_lt_u32 s8, 0xc1                                     // 00000000A590: B60800C1
	s_cbranch_scc1 79                                          // 00000000A594: BF85004F <block_sum+0x2d4>
	s_add_i32 s8, s6, -4                                       // 00000000A598: 8108C406
	s_lshr_b32 s7, s8, 2                                       // 00000000A59C: 8F078208
	s_add_i32 s7, s7, 1                                        // 00000000A5A0: 81078107
	s_mov_b32 s0, 0                                            // 00000000A5A4: BE800080
	s_cmp_lt_u32 s8, 28                                        // 00000000A5A8: BF0A9C08
	s_cbranch_scc1 77                                          // 00000000A5AC: BF85004D <block_sum+0x2e4>
	s_and_b32 s1, s7, 0x7ffffff8                               // 00000000A5B0: 8601FF07 7FFFFFF8
	s_mov_b32 s8, 0                                            // 00000000A5B8: BE880080
	v_mov_b32_e32 v3, 0                                        // 00000000A5BC: 7E060280
	v_mov_b32_e32 v2, 0                                        // 00000000A5C0: 7E040280
	v_mov_b32_e32 v1, 0                                        // 00000000A5C4: 7E020280
	v_mov_b32_e32 v0, 0                                        // 00000000A5C8: 7E000280
	v_mov_b32_e32 v5, s8                                       // 00000000A5CC: 7E0A0208
	ds_read_b128 v[6:9], v5                                    // 00000000A5D0: D9FE0000 06000005
	ds_read_b128 v[10:13], v5 offset:16                        // 00000000A5D8: D9FE0010 0A000005
	ds_read_b128 v[14:17], v5 offset:32                        // 00000000A5E0: D9FE0020 0E000005
	ds_read_b128 v[18:21], v5 offset:48                        // 00000000A5E8: D9FE0030 12000005
	ds_read_b128 v[22:25], v5 offset:64                        // 00000000A5F0: D9FE0040 16000005
	ds_read_b128 v[26:29], v5 offset:80                        // 00000000A5F8: D9FE0050 1A000005
	ds_read_b128 v[30:33], v5 offset:96                        // 00000000A600: D9FE0060 1E000005
	ds_read_b128 v[34:37], v5 offset:112                       // 00000000A608: D9FE0070 22000005
	s_waitcnt lgkmcnt(7)                                       // 00000000A610: BF8CC77F
	v_add_u32_e32 v2, v6, v2                                   // 00000000A614: 68040506
	v_add_u32_e32 v3, v7, v3                                   // 00000000A618: 68060707
	v_add_u32_e32 v0, v8, v0                                   // 00000000A61C: 68000108
	v_add_u32_e32 v1, v9, v1                                   // 00000000A620: 68020309
	s_waitcnt lgkmcnt(6)                                       // 00000000A624: BF8CC67F
	v_add_u32_e32 v3, v11, v3                                  // 00000000A628: 6806070B
	v_add_u32_e32 v2, v10, v2                                  // 00000000A62C: 6804050A
	v_add_u32_e32 v1, v13, v1                                  // 00000000A630: 6802030D
	v_add_u32_e32 v0, v12, v0                                  // 00000000A634: 6800010C
	s_waitcnt lgkmcnt(5)                                       // 00000000A638: BF8CC57F
	v_add_u32_e32 v2, v14, v2                                  // 00000000A63C: 6804050E
	v_add_u32_e32 v3, v15, v3                                  // 00000000A640: 6806070F
	v_add_u32_e32 v0, v16, v0                                  // 00000000A644: 68000110
	v_add_u32_e32 v1, v17, v1                                  // 00000000A648: 68020311
	s_waitcnt lgkmcnt(4)                                       // 00000000A64C: BF8CC47F
	v_add_u32_e32 v3, v19, v3                                  // 00000000A650: 68060713
	v_add_u32_e32 v2, v18, v2                                  // 00000000A654: 68040512
	v_add_u32_e32 v1, v21, v1                                  // 00000000A658: 68020315
	v_add_u32_e32 v0, v20, v0                                  // 00000000A65C: 68000114
	s_waitcnt lgkmcnt(3)                                       // 00000000A660: BF8CC37F
	v_add_u32_e32 v2, v22, v2                                  // 00000000A664: 68040516
	v_add_u32_e32 v3, v23, v3                                  // 00000000A668: 68060717
	v_add_u32_e32 v0, v24, v0                                  // 00000000A66C: 68000118
	v_add_u32_e32 v1, v25, v1                                  // 00000000A670: 68020319
	s_waitcnt lgkmcnt(2)                                       // 00000000A674: BF8CC27F
	v_add_u32_e32 v3, v27, v3                                  // 00000000A678: 6806071B
	v_add_u32_e32 v2, v26, v2                                  // 00000000A67C: 6804051A
	v_add_u32_e32 v1, v29, v1                                  // 00000000A680: 6802031D
	v_add_u32_e32 v0, v28, v0                                  // 00000000A684: 6800011C
	s_add_i32 s0, s0, 32                                       // 00000000A688: 8100A000
	s_addk_i32 s8, 0x80                                        // 00000000A68C: B7080080
	s_add_i32 s1, s1, -8                                       // 00000000A690: 8101C801
	s_waitcnt lgkmcnt(1)                                       // 00000000A694: BF8CC17F
	v_add_u32_e32 v2, v30, v2                                  // 00000000A698: 6804051E
	v_add_u32_e32 v3, v31, v3                                  // 00000000A69C: 6806071F
	v_add_u32_e32 v0, v32, v0                                  // 00000000A6A0: 68000120
	v_add_u32_e32 v1, v33, v1                                  // 00000000A6A4: 68020321
	s_cmp_lg_u32 s1, 0                                         // 00000000A6A8: BF078001
	s_waitcnt lgkmcnt(0)                                       // 00000000A6AC: BF8CC07F
	v_add_u32_e32 v3, v35, v3                                  // 00000000A6B0: 68060723
	v_add_u32_e32 v2, v34, v2                                  // 00000000A6B4: 68040522
	v_add_u32_e32 v1, v37, v1                                  // 00000000A6B8: 68020325
	v_add_u32_e32 v0, v36, v0                                  // 00000000A6BC: 68000124
	s_cbranch_scc1 65474                                       // 00000000A6C0: BF85FFC2 <block_sum+0x1cc>
	s_and_b32 s1, s7, 7                                        // 00000000A6C4: 86018707
	s_cmp_eq_u32 s1, 0                                         // 00000000A6C8: BF068001
	s_cbranch_scc0 11                                          // 00000000A6CC: BF84000B <block_sum+0x2fc>
	s_branch 23                                                // 00000000A6D0: BF820017 <block_sum+0x330>
	v_mov_b32_e32 v0, 0                                        // 00000000A6D4: 7E000280
	s_mov_b32 s7, 0                                            // 00000000A6D8: BE870080
	s_cbranch_execnz 29                                        // 00000000A6DC: BF89001D <block_sum+0x354>
	s_branch 39                                                // 00000000A6E0: BF820027 <block_sum+0x380>
	s_mov_b32 s1, s0                                           // 00000000A6E4: BE810000
	v_mov_b64_e32 v[0:1], s[0:1]                               // 00000000A6E8: 7E007000
	v_mov_b64_e32 v[2:3], s[0:1]                               // 00000000A6EC: 7E047000
	s_and_b32 s1, s7, 7                                        // 00000000A6F0: 86018707
	s_cmp_eq_u32 s1, 0                                         // 00000000A6F4: BF068001
	s_cbranch_scc1 13                                          // 00000000A6F8: BF85000D <block_sum+0x330>
	s_lshl_b32 s0, s0, 2                                       // 00000000A6FC: 8E008200
	v_mov_b32_e32 v5, s0                                       // 00000000A700: 7E0A0200
	ds_read_b128 v[6:9], v5                                    // 00000000A704: D9FE0000 06000005
	s_add_i32 s0, s0, 16                                       // 00000000A70C: 81009000
	s_add_i32 s1, s1, -1                                       // 00000000A710: 8101C101
	s_cmp_lg_u32 s1, 0                                         // 00000000A714: BF078001
	s_waitcnt lgkmcnt(0)                                       // 00000000A718: BF8CC07F
	v_add_u32_e32 v3, v7, v3                                   // 00000000A71C: 68060707
	v_add_u32_e32 v2, v6, v2                                   // 00000000A720: 68040506
	v_add_u32_e32 v1, v9, v1                                   // 00000000A724: 68020309
	v_add_u32_e32 v0, v8, v0                                   // 00000000A728: 68000108
	s_cbranch_scc1 65524                                       // 00000000A72C: BF85FFF4 <block_sum+0x300>
	s_and_b32 s7, s6, 0x7fc                                    // 00000000A730: 8607FF06 000007FC
	v_add_u32_e32 v1, v1, v3                                   // 00000000A738: 68020701
	v_add_u32_e32 v0, v0, v2                                   // 00000000A73C: 68000500
	s_cmp_lg_u32 s6, s7                                        // 00000000A740: BF070706
	v_add_u32_e32 v0, v0, v1                                   // 00000000A744: 68000300
	s_cselect_b64 s[0:1], -1, 0                                // 00000000A748: 858080C1
	s_and_b64 vcc, exec, s[0:1]                                // 00000000A74C: 86EA007E
	s_cbranch_vccz 11                                          // 00000000A750: BF86000B <block_sum+0x380>
	s_sub_i32 s0, s6, s7                                       // 00000000A754: 81800706
	s_lshl_b32 s1, s7, 2                                       // 00000000A758: 8E018207
	v_mov_b32_e32 v1, s1                                       // 00000000A75C: 7E020201
	ds_read_b32 v1, v1                                         // 00000000A760: D86C0000 01000001
	s_add_i32 s0, s0, -1                                       // 00000000A768: 8100C100
	s_add_i32 s1, s1, 4                                        // 00000000A76C: 81018401
	s_cmp_eq_u32 s0, 0                                         // 00000000A770: BF068000
	s_waitcnt lgkmcnt(0)                                       // 00000000A774: BF8CC07F
	v_add_u32_e32 v0, v1, v0                                   // 00000000A778: 68000101
	s_cbranch_scc0 65527                                       // 00000000A77C: BF84FFF7 <block_sum+0x35c>
	s_lshl_b64 s[0:1], s[2:3], 2                               // 00000000A780: 8E808202
	s_add_u32 s0, s4, s0                                       // 00000000A784: 80000004
	s_addc_u32 s1, s5, s1                                      // 00000000A788: 82010105
	global_store_dword v4, v0, s[0:1]                          // 00000000A78C: DC708000 00000004
	s_endpgm                                                   // 00000000A794: BF810000
	s_nop 0                                                    // 00000000A798: BF800000
	s_nop 0                                                    // 00000000A79C: BF800000
	s_nop 0                                                    // 00000000A7A0: BF800000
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

000000000000a800 <lds_histogram>:
	v_cmp_gt_u32_e32 vcc, 16, v0                               // 00000000A800: 7D980090
	v_lshlrev_b32_e32 v1, 2, v0                                // 00000000A804: 24020082
	s_and_saveexec_b64 s[4:5], vcc                             // 00000000A808: BE84206A
	v_mov_b32_e32 v2, 0                                        // 00000000A80C: 7E040280
	ds_write_b32 v1, v2                                        // 00000000A810: D81A0000 00000201
	s_or_b64 exec, exec, s[4:5]                                // 00000000A818: 87FE047E
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000A81C: C00A0100 00000000
	s_load_dword s3, s[0:1], 0x2c                              // 00000000A824: C00200C0 0000002C
	s_load_dword s8, s[0:1], 0x18                              // 00000000A82C: C0020200 00000018
	s_waitcnt lgkmcnt(0)                                       // 00000000A834: BF8CC07F
	s_barrier                                                  // 00000000A838: BF8A0000
	s_and_b32 s0, s3, 0xffff                                   // 00000000A83C: 8600FF03 0000FFFF
	s_mul_i32 s0, s2, s0                                       // 00000000A844: 92000002
	v_add_u32_e32 v2, s0, v0                                   // 00000000A848: 68040000
	v_cmp_gt_i32_e64 s[0:1], s8, v2                            // 00000000A84C: D0C40000 00020408
	s_and_saveexec_b64 s[8:9], s[0:1]                          // 00000000A854: BE882000
	s_cbranch_execz 13                                         // 00000000A858: BF88000D <lds_histogram+0x90>
	v_mov_b32_e32 v4, s6                                       // 00000000A85C: 7E080206
	v_mov_b32_e32 v5, s7                                       // 00000000A860: 7E0A0207
	v_ashrrev_i32_e32 v3, 31, v2                               // 00000000A864: 2206049F
	v_lshl_add_u64 v[2:3], v[2:3], 2, v[4:5]                   // 00000000A868: D2080002 04110502
	global_load_dword v2, v[2:3], off                          // 00000000A870: DC508000 027F0002
	v_mov_b32_e32 v3, 1                                        // 00000000A878: 7E060281
	s_waitcnt vmcnt(0)                                         // 00000000A87C: BF8C0F70
	v_and_b32_e32 v2, 15, v2                                   // 00000000A880: 2604048F
	v_lshlrev_b32_e32 v2, 2, v2                                // 00000000A884: 24040482
	ds_add_u32 v2, v3                                          // 00000000A888: D8000000 00000302
	s_or_b64 exec, exec, s[8:9]                                // 00000000A890: 87FE087E
	s_waitcnt lgkmcnt(0)                                       // 00000000A894: BF8CC07F
	s_barrier                                                  // 00000000A898: BF8A0000
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000A89C: BE80206A
	s_cbranch_execz 12                                         // 00000000A8A0: BF88000C <lds_histogram+0xd4>
	ds_read_b32 v4, v1                                         // 00000000A8A4: D86C0000 04000001
	v_mov_b32_e32 v2, s4                                       // 00000000A8AC: 7E040204
	v_mov_b32_e32 v3, s5                                       // 00000000A8B0: 7E060205
	v_lshl_or_b32 v0, s2, 4, v0                                // 00000000A8B4: D2000000 04010802
	v_mov_b32_e32 v1, 0                                        // 00000000A8BC: 7E020280
	v_lshl_add_u64 v[0:1], v[0:1], 2, v[2:3]                   // 00000000A8C0: D2080000 04090500
	s_waitcnt lgkmcnt(0)                                       // 00000000A8C8: BF8CC07F
	global_store_dword v[0:1], v4, off                         // 00000000A8CC: DC708000 007F0400
	s_endpgm                                                   // 00000000A8D4: BF810000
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

000000000000a900 <welford>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000A900: C00200C0 0000002C
	s_load_dword s8, s[0:1], 0x18                              // 00000000A908: C0020200 00000018
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000A910: C00A0100 00000000
	v_mov_b32_e32 v3, 0                                        // 00000000A918: 7E060280
	v_mov_b32_e32 v2, 0                                        // 00000000A91C: 7E040280
	s_waitcnt lgkmcnt(0)                                       // 00000000A920: BF8CC07F
	s_and_b32 s3, s3, 0xffff                                   // 00000000A924: 8603FF03 0000FFFF
	s_mul_i32 s9, s2, s3                                       // 00000000A92C: 92090302
	v_add_u32_e32 v4, s9, v0                                   // 00000000A930: 68080009
	v_cmp_gt_i32_e32 vcc, s8, v4                               // 00000000A934: 7D880808
	s_and_saveexec_b64 s[8:9], vcc                             // 00000000A938: BE88206A
	s_cbranch_execz 8                                          // 00000000A93C: BF880008 <welford+0x60>
	v_mov_b32_e32 v2, s6                                       // 00000000A940: 7E040206
	v_mov_b32_e32 v3, s7                                       // 00000000A944: 7E060207
	v_ashrrev_i32_e32 v5, 31, v4                               // 00000000A948: 220A089F
	v_lshl_add_u64 v[2:3], v[4:5], 2, v[2:3]                   // 00000000A94C: D2080002 04090504
	global_load_dword v2, v[2:3], off                          // 00000000A954: DC508000 027F0002
	v_mov_b32_e32 v3, 1.0                                      // 00000000A95C: 7E0602F2
	s_or_b64 exec, exec, s[8:9]                                // 00000000A960: 87FE087E
	v_mbcnt_lo_u32_b32 v1, -1, 0                               // 00000000A964: D28C0001 000100C1
	v_mbcnt_hi_u32_b32 v8, -1, v1                              // 00000000A96C: D28D0008 000202C1
	v_mov_b32_e32 v1, 0x80                                     // 00000000A974: 7E0202FF 00000080
	v_lshl_or_b32 v5, v8, 2, v1                                // 00000000A97C: D2000005 04050508
	ds_bpermute_b32 v1, v5, v3                                 // 00000000A984: D87E0000 01000305
	v_and_b32_e32 v10, 63, v8                                  // 00000000A98C: 261410BF
	s_waitcnt vmcnt(0)                                         // 00000000A990: BF8C0F70
	ds_bpermute_b32 v9, v5, v2                                 // 00000000A994: D87E0000 09000205
	s_waitcnt lgkmcnt(1)                                       // 00000000A99C: BF8CC17F
	v_add_f32_e32 v6, v3, v1                                   // 00000000A9A0: 020C0303
	v_div_scale_f32 v4, s[6:7], v6, v6, v1                     // 00000000A9A4: D1E00604 04060D06
	v_rcp_f32_e32 v7, v4                                       // 00000000A9AC: 7E0E4504
	v_div_scale_f32 v11, vcc, v1, v6, v1                       // 00000000A9B0: D1E06A0B 04060D01
	s_waitcnt lgkmcnt(0)                                       // 00000000A9B8: BF8CC07F
	v_sub_f32_e32 v9, v9, v2                                   // 00000000A9BC: 04120509
	v_fma_f32 v12, -v4, v7, 1.0                                // 00000000A9C0: D1CB000C 23CA0F04
	v_fmac_f32_e32 v7, v12, v7                                 // 00000000A9C8: 760E0F0C
	v_mul_f32_e32 v12, v11, v7                                 // 00000000A9CC: 0A180F0B
	v_fma_f32 v13, -v4, v12, v11                               // 00000000A9D0: D1CB000D 242E1904
	v_fmac_f32_e32 v12, v13, v7                                // 00000000A9D8: 76180F0D
	v_fma_f32 v4, -v4, v12, v11                                // 00000000A9DC: D1CB0004 242E1904
	v_div_fmas_f32 v4, v4, v7, v12                             // 00000000A9E4: D1E20004 04320F04
	v_div_fixup_f32 v1, v4, v6, v1                             // 00000000A9EC: D1DE0001 04060D04
	v_cmp_neq_f32_e32 vcc, 0, v6                               // 00000000A9F4: 7C9A0C80
	s_nop 1                                                    // 00000000A9F8: BF800001
	v_cndmask_b32_e32 v4, 0, v1, vcc                           // 00000000A9FC: 00080280
	v_cmp_gt_u32_e32 vcc, 48, v10                              // 00000000AA00: 7D9814B0
	v_fmac_f32_e32 v2, v9, v4                                  // 00000000AA04: 76040909
	v_mul_f32_e32 v9, v9, v9                                   // 00000000AA08: 0A121309
	v_cndmask_b32_e64 v1, 0, 16, vcc                           // 00000000AA0C: D1000001 01A92080
	v_add_lshl_u32 v1, v1, v8, 2                               // 00000000AA14: D1FE0001 020A1101
	ds_bpermute_b32 v7, v1, v6                                 // 00000000AA1C: D87E0000 07000601
	v_mul_f32_e32 v3, v3, v9                                   // 00000000AA24: 0A061303
	v_fma_f32 v3, v3, v4, 0                                    // 00000000AA28: D1CB0003 02020903
	ds_bpermute_b32 v4, v1, v2                                 // 00000000AA30: D87E0000 04000201
	ds_bpermute_b32 v13, v1, v3                                // 00000000AA38: D87E0000 0D000301
	s_waitcnt lgkmcnt(2)                                       // 00000000AA40: BF8CC27F
	v_add_f32_e32 v9, v6, v7                                   // 00000000AA44: 02120F06
	v_div_scale_f32 v11, s[6:7], v9, v9, v7                    // 00000000AA48: D1E0060B 041E1309
	v_rcp_f32_e32 v12, v11                                     // 00000000AA50: 7E18450B
	s_waitcnt lgkmcnt(0)                                       // 00000000AA54: BF8CC07F
	v_add_f32_e32 v3, v3, v13                                  // 00000000AA58: 02061B03
	v_fma_f32 v14, -v11, v12, 1.0                              // 00000000AA5C: D1CB000E 23CA190B
	v_fmac_f32_e32 v12, v14, v12                               // 00000000AA64: 7618190E
	v_div_scale_f32 v14, vcc, v7, v9, v7                       // 00000000AA68: D1E06A0E 041E1307
	v_mul_f32_e32 v15, v14, v12                                // 00000000AA70: 0A1E190E
	v_fma_f32 v16, -v11, v15, v14                              // 00000000AA74: D1CB0010 243A1F0B
	v_fmac_f32_e32 v15, v16, v12                               // 00000000AA7C: 761E1910
	v_fma_f32 v11, -v11, v15, v14                              // 00000000AA80: D1CB000B 243A1F0B
	v_div_fmas_f32 v11, v11, v12, v15                          // 00000000AA88: D1E2000B 043E190B
	v_div_fixup_f32 v7, v11, v9, v7                            // 00000000AA90: D1DE0007 041E130B
	v_cmp_neq_f32_e32 vcc, 0, v9                               // 00000000AA98: 7C9A1280
	v_sub_f32_e32 v11, v4, v2                                  // 00000000AA9C: 04160504
	s_nop 0                                                    // 00000000AAA0: BF800000
	v_cndmask_b32_e32 v7, 0, v7, vcc                           // 00000000AAA4: 000E0E80
	v_cmp_gt_u32_e32 vcc, 56, v10                              // 00000000AAA8: 7D9814B8
	v_fmac_f32_e32 v2, v11, v7                                 // 00000000AAAC: 76040F0B
	v_mul_f32_e32 v11, v11, v11                                // 00000000AAB0: 0A16170B
	v_cndmask_b32_e64 v4, 0, 8, vcc                            // 00000000AAB4: D1000004 01A91080
	v_add_lshl_u32 v4, v4, v8, 2                               // 00000000AABC: D1FE0004 020A1104
	ds_bpermute_b32 v12, v4, v9                                // 00000000AAC4: D87E0000 0C000904
	v_mul_f32_e32 v6, v6, v11                                  // 00000000AACC: 0A0C1706
	v_fmac_f32_e32 v3, v6, v7                                  // 00000000AAD0: 76060F06
	ds_bpermute_b32 v6, v4, v2                                 // 00000000AAD4: D87E0000 06000204
	ds_bpermute_b32 v7, v4, v3                                 // 00000000AADC: D87E0000 07000304
	s_waitcnt lgkmcnt(2)                                       // 00000000AAE4: BF8CC27F
	v_add_f32_e32 v11, v9, v12                                 // 00000000AAE8: 02161909
	v_div_scale_f32 v13, s[6:7], v11, v11, v12                 // 00000000AAEC: D1E0060D 0432170B
	v_rcp_f32_e32 v14, v13                                     // 00000000AAF4: 7E1C450D
	s_waitcnt lgkmcnt(0)                                       // 00000000AAF8: BF8CC07F
	v_add_f32_e32 v3, v3, v7                                   // 00000000AAFC: 02060F03
	v_fma_f32 v15, -v13, v14, 1.0                              // 00000000AB00: D1CB000F 23CA1D0D
	v_fmac_f32_e32 v14, v15, v14                               // 00000000AB08: 761C1D0F
	v_div_scale_f32 v15, vcc, v12, v11, v12                    // 00000000AB0C: D1E06A0F 0432170C
	v_mul_f32_e32 v16, v15, v14                                // 00000000AB14: 0A201D0F
	v_fma_f32 v17, -v13, v16, v15                              // 00000000AB18: D1CB0011 243E210D
	v_fmac_f32_e32 v16, v17, v14                               // 00000000AB20: 76201D11
	v_fma_f32 v13, -v13, v16, v15                              // 00000000AB24: D1CB000D 243E210D
	v_div_fmas_f32 v13, v13, v14, v16                          // 00000000AB2C: D1E2000D 04421D0D
	v_div_fixup_f32 v12, v13, v11, v12                         // 00000000AB34: D1DE000C 0432170D
	v_cmp_neq_f32_e32 vcc, 0, v11                              // 00000000AB3C: 7C9A1680
	v_sub_f32_e32 v13, v6, v2                                  // 00000000AB40: 041A0506
	v_mul_f32_e32 v7, v13, v13                                 // 00000000AB44: 0A0E1B0D
	v_cndmask_b32_e32 v12, 0, v12, vcc                         // 00000000AB48: 00181880
	v_cmp_gt_u32_e32 vcc, 60, v10                              // 00000000AB4C: 7D9814BC
	v_fmac_f32_e32 v2, v13, v12                                // 00000000AB50: 7604190D
	v_mul_f32_e32 v7, v9, v7                                   // 00000000AB54: 0A0E0F09
	v_cndmask_b32_e64 v6, 0, 4, vcc                            // 00000000AB58: D1000006 01A90880
	v_add_lshl_u32 v6, v6, v8, 2                               // 00000000AB60: D1FE0006 020A1106
	ds_bpermute_b32 v14, v6, v11                               // 00000000AB68: D87E0000 0E000B06
	v_fmac_f32_e32 v3, v7, v12                                 // 00000000AB70: 76061907
	ds_bpermute_b32 v7, v6, v2                                 // 00000000AB74: D87E0000 07000206
	ds_bpermute_b32 v12, v6, v3                                // 00000000AB7C: D87E0000 0C000306
	s_waitcnt lgkmcnt(2)                                       // 00000000AB84: BF8CC27F
	v_add_f32_e32 v13, v11, v14                                // 00000000AB88: 021A1D0B
	v_div_scale_f32 v9, s[6:7], v13, v13, v14                  // 00000000AB8C: D1E00609 043A1B0D
	v_rcp_f32_e32 v15, v9                                      // 00000000AB94: 7E1E4509
	s_waitcnt lgkmcnt(0)                                       // 00000000AB98: BF8CC07F
	v_add_f32_e32 v3, v3, v12                                  // 00000000AB9C: 02061903
	v_fma_f32 v16, -v9, v15, 1.0                               // 00000000ABA0: D1CB0010 23CA1F09
	v_fmac_f32_e32 v15, v16, v15                               // 00000000ABA8: 761E1F10
	v_div_scale_f32 v16, vcc, v14, v13, v14                    // 00000000ABAC: D1E06A10 043A1B0E
	v_mul_f32_e32 v17, v16, v15                                // 00000000ABB4: 0A221F10
	v_fma_f32 v18, -v9, v17, v16                               // 00000000ABB8: D1CB0012 24422309
	v_fmac_f32_e32 v17, v18, v15                               // 00000000ABC0: 76221F12
	v_fma_f32 v9, -v9, v17, v16                                // 00000000ABC4: D1CB0009 24422309
	v_div_fmas_f32 v9, v9, v15, v17                            // 00000000ABCC: D1E20009 04461F09
	v_div_fixup_f32 v9, v9, v13, v14                           // 00000000ABD4: D1DE0009 043A1B09
	v_cmp_neq_f32_e32 vcc, 0, v13                              // 00000000ABDC: 7C9A1A80
	s_nop 1                                                    // 00000000ABE0: BF800001
	v_cndmask_b32_e32 v14, 0, v9, vcc                          // 00000000ABE4: 001C1280
	v_cmp_gt_u32_e32 vcc, 62, v10                              // 00000000ABE8: 7D9814BE
	v_sub_f32_e32 v9, v7, v2                                   // 00000000ABEC: 04120507
	v_fmac_f32_e32 v2, v9, v14                                 // 00000000ABF0: 76041D09
	v_cndmask_b32_e64 v7, 0, 2, vcc                            // 00000000ABF4: D1000007 01A90480
	v_add_lshl_u32 v7, v7, v8, 2                               // 00000000ABFC: D1FE0007 020A1107
	ds_bpermute_b32 v15, v7, v13                               // 00000000AC04: D87E0000 0F000D07
	v_mul_f32_e32 v9, v9, v9                                   // 00000000AC0C: 0A121309
	v_mul_f32_e32 v11, v11, v9                                 // 00000000AC10: 0A16130B
	v_fmac_f32_e32 v3, v11, v14                                // 00000000AC14: 76061D0B
	ds_bpermute_b32 v11, v7, v2                                // 00000000AC18: D87E0000 0B000207
	s_waitcnt lgkmcnt(1)                                       // 00000000AC20: BF8CC17F
	v_add_f32_e32 v9, v13, v15                                 // 00000000AC24: 02121F0D
	v_div_scale_f32 v12, s[6:7], v9, v9, v15                   // 00000000AC28: D1E0060C 043E1309
	v_rcp_f32_e32 v16, v12                                     // 00000000AC30: 7E20450C
	ds_bpermute_b32 v14, v7, v3                                // 00000000AC34: D87E0000 0E000307
	s_waitcnt lgkmcnt(1)                                       // 00000000AC3C: BF8CC17F
	v_sub_f32_e32 v11, v11, v2                                 // 00000000AC40: 0416050B
	v_fma_f32 v17, -v12, v16, 1.0                              // 00000000AC44: D1CB0011 23CA210C
	v_fmac_f32_e32 v16, v17, v16                               // 00000000AC4C: 76202111
	v_div_scale_f32 v17, vcc, v15, v9, v15                     // 00000000AC50: D1E06A11 043E130F
	v_mul_f32_e32 v18, v17, v16                                // 00000000AC58: 0A242111
	v_fma_f32 v19, -v12, v18, v17                              // 00000000AC5C: D1CB0013 2446250C
	v_fmac_f32_e32 v18, v19, v16                               // 00000000AC64: 76242113
	v_fma_f32 v12, -v12, v18, v17                              // 00000000AC68: D1CB000C 2446250C
	v_div_fmas_f32 v12, v12, v16, v18                          // 00000000AC70: D1E2000C 044A210C
	v_div_fixup_f32 v12, v12, v9, v15                          // 00000000AC78: D1DE000C 043E130C
	v_cmp_neq_f32_e32 vcc, 0, v9                               // 00000000AC80: 7C9A1280
	s_waitcnt lgkmcnt(0)                                       // 00000000AC84: BF8CC07F
	v_add_f32_e32 v3, v3, v14                                  // 00000000AC88: 02061D03
	v_cndmask_b32_e32 v12, 0, v12, vcc                         // 00000000AC8C: 00181880
	v_fmac_f32_e32 v2, v11, v12                                // 00000000AC90: 7604190B
	v_mul_f32_e32 v11, v11, v11                                // 00000000AC94: 0A16170B
	v_cmp_ne_u32_e32 vcc, 63, v10                              // 00000000AC98: 7D9A14BF
	v_mul_f32_e32 v11, v13, v11                                // 00000000AC9C: 0A16170D
	v_fmac_f32_e32 v3, v11, v12                                // 00000000ACA0: 7606190B
	v_addc_co_u32_e32 v8, vcc, 0, v8, vcc                      // 00000000ACA4: 38101080
	v_lshlrev_b32_e32 v8, 2, v8                                // 00000000ACA8: 24101082
	ds_bpermute_b32 v11, v8, v2                                // 00000000ACAC: D87E0000 0B000208
	ds_bpermute_b32 v12, v8, v3                                // 00000000ACB4: D87E0000 0C000308
	ds_bpermute_b32 v10, v8, v9                                // 00000000ACBC: D87E0000 0A000908
	v_and_b32_e32 v13, 63, v0                                  // 00000000ACC4: 261A00BF
	v_cmp_eq_u32_e32 vcc, 0, v13                               // 00000000ACC8: 7D941A80
	s_and_saveexec_b64 s[6:7], vcc                             // 00000000ACCC: BE86206A
	s_cbranch_execz 35                                         // 00000000ACD0: BF880023 <welford+0x460>
	s_waitcnt lgkmcnt(0)                                       // 00000000ACD4: BF8CC07F
	v_add_f32_e32 v14, v9, v10                                 // 00000000ACD8: 021C1509
	v_div_scale_f32 v15, s[8:9], v14, v14, v10                 // 00000000ACDC: D1E0080F 042A1D0E
	v_rcp_f32_e32 v16, v15                                     // 00000000ACE4: 7E20450F
	v_add_f32_e32 v3, v3, v12                                  // 00000000ACE8: 02061903
	v_sub_f32_e32 v12, v11, v2                                 // 00000000ACEC: 0418050B
	v_mul_f32_e32 v11, v12, v12                                // 00000000ACF0: 0A16190C
	v_mul_f32_e32 v13, v9, v11                                 // 00000000ACF4: 0A1A1709
	v_fma_f32 v9, -v15, v16, 1.0                               // 00000000ACF8: D1CB0009 23CA210F
	v_fmac_f32_e32 v16, v9, v16                                // 00000000AD00: 76202109
	v_div_scale_f32 v9, vcc, v10, v14, v10                     // 00000000AD04: D1E06A09 042A1D0A
	v_mul_f32_e32 v11, v9, v16                                 // 00000000AD0C: 0A162109
	v_fma_f32 v17, -v15, v11, v9                               // 00000000AD10: D1CB0011 2426170F
	v_fmac_f32_e32 v11, v17, v16                               // 00000000AD18: 76162111
	v_fma_f32 v9, -v15, v11, v9                                // 00000000AD1C: D1CB0009 2426170F
	v_div_fmas_f32 v9, v9, v16, v11                            // 00000000AD24: D1E20009 042E2109
	v_div_fixup_f32 v9, v9, v14, v10                           // 00000000AD2C: D1DE0009 042A1D09
	v_cmp_neq_f32_e32 vcc, 0, v14                              // 00000000AD34: 7C9A1C80
	s_nop 1                                                    // 00000000AD38: BF800001
	v_cndmask_b32_e32 v10, 0, v9, vcc                          // 00000000AD3C: 00141280
	v_lshrrev_b32_e32 v9, 6, v0                                // 00000000AD40: 20120086
	v_mul_u32_u24_e32 v9, 12, v9                               // 00000000AD44: 1012128C
	v_pk_fma_f32 v[2:3], v[12:13], v[10:11], v[2:3] op_sel_hi:[1,0,1]// 00000000AD48: D3B04002 0C0A150C
	ds_write2_b32 v9, v2, v3 offset1:1                         // 00000000AD50: D81C0100 00030209
	ds_write_b32 v9, v14 offset:8                              // 00000000AD58: D81A0008 00000E09
	s_or_b64 exec, exec, s[6:7]                                // 00000000AD60: 87FE067E
	v_cmp_gt_u32_e32 vcc, 64, v0                               // 00000000AD64: 7D9800C0
	s_waitcnt lgkmcnt(0)                                       // 00000000AD68: BF8CC07F
	s_barrier                                                  // 00000000AD6C: BF8A0000
	s_and_saveexec_b64 s[6:7], vcc                             // 00000000AD70: BE86206A
	s_cbranch_execz 283                                        // 00000000AD74: BF88011B <welford+0x8e4>
	s_lshr_b32 s3, s3, 6                                       // 00000000AD78: 8F038603
	v_cmp_gt_u32_e32 vcc, s3, v0                               // 00000000AD7C: 7D980003
	v_mov_b32_e32 v9, 0                                        // 00000000AD80: 7E120280
	v_mov_b32_e32 v2, 0                                        // 00000000AD84: 7E040280
	v_mov_b32_e32 v3, 0                                        // 00000000AD88: 7E060280
	s_and_saveexec_b64 s[6:7], vcc                             // 00000000AD8C: BE86206A
	s_cbranch_execz 5                                          // 00000000AD90: BF880005 <welford+0x4a8>
	v_mul_u32_u24_e32 v9, 12, v0                               // 00000000AD94: 1012008C
	ds_read2_b32 v[2:3], v9 offset1:1                          // 00000000AD98: D86E0100 02000009
	ds_read_b32 v9, v9 offset:8                                // 00000000ADA0: D86C0008 09000009
	s_or_b64 exec, exec, s[6:7]                                // 00000000ADA8: 87FE067E
	s_waitcnt lgkmcnt(0)                                       // 00000000ADAC: BF8CC07F
	ds_bpermute_b32 v10, v5, v9                                // 00000000ADB0: D87E0000 0A000905
	ds_bpermute_b32 v11, v5, v2                                // 00000000ADB8: D87E0000 0B000205
	ds_bpermute_b32 v5, v5, v3                                 // 00000000ADC0: D87E0000 05000305
	s_waitcnt lgkmcnt(2)                                       // 00000000ADC8: BF8CC27F
	v_add_f32_e32 v12, v9, v10                                 // 00000000ADCC: 02181509
	v_div_scale_f32 v13, s[6:7], v12, v12, v10                 // 00000000ADD0: D1E0060D 042A190C
	v_rcp_f32_e32 v14, v13                                     // 00000000ADD8: 7E1C450D
	v_div_scale_f32 v15, vcc, v10, v12, v10                    // 00000000ADDC: D1E06A0F 042A190A
	s_waitcnt lgkmcnt(1)                                       // 00000000ADE4: BF8CC17F
	v_sub_f32_e32 v11, v11, v2                                 // 00000000ADE8: 0416050B
	v_fma_f32 v16, -v13, v14, 1.0                              // 00000000ADEC: D1CB0010 23CA1D0D
	v_fmac_f32_e32 v14, v16, v14                               // 00000000ADF4: 761C1D10
	v_mul_f32_e32 v16, v15, v14                                // 00000000ADF8: 0A201D0F
	v_fma_f32 v17, -v13, v16, v15                              // 00000000ADFC: D1CB0011 243E210D
	v_fmac_f32_e32 v16, v17, v14                               // 00000000AE04: 76201D11
	v_fma_f32 v13, -v13, v16, v15                              // 00000000AE08: D1CB000D 243E210D
	v_div_fmas_f32 v13, v13, v14, v16                          // 00000000AE10: D1E2000D 04421D0D
	v_div_fixup_f32 v10, v13, v12, v10                         // 00000000AE18: D1DE000A 042A190D
	ds_bpermute_b32 v13, v1, v12                               // 00000000AE20: D87E0000 0D000C01
	v_cmp_neq_f32_e32 vcc, 0, v12                              // 00000000AE28: 7C9A1880
	s_waitcnt lgkmcnt(1)                                       // 00000000AE2C: BF8CC17F
	v_add_f32_e32 v3, v3, v5                                   // 00000000AE30: 02060B03
	v_mul_f32_e32 v5, v11, v11                                 // 00000000AE34: 0A0A170B
	v_cndmask_b32_e32 v10, 0, v10, vcc                         // 00000000AE38: 00141480
	v_mul_f32_e32 v5, v9, v5                                   // 00000000AE3C: 0A0A0B09
	s_waitcnt lgkmcnt(0)                                       // 00000000AE40: BF8CC07F
	v_add_f32_e32 v9, v12, v13                                 // 00000000AE44: 02121B0C
	v_fmac_f32_e32 v2, v11, v10                                // 00000000AE48: 7604150B
	v_div_scale_f32 v11, s[6:7], v9, v9, v13                   // 00000000AE4C: D1E0060B 04361309
	v_rcp_f32_e32 v14, v11                                     // 00000000AE54: 7E1C450B
	v_fmac_f32_e32 v3, v5, v10                                 // 00000000AE58: 76061505
	ds_bpermute_b32 v5, v1, v2                                 // 00000000AE5C: D87E0000 05000201
	ds_bpermute_b32 v1, v1, v3                                 // 00000000AE64: D87E0000 01000301
	v_fma_f32 v10, -v11, v14, 1.0                              // 00000000AE6C: D1CB000A 23CA1D0B
	v_fmac_f32_e32 v14, v10, v14                               // 00000000AE74: 761C1D0A
	v_div_scale_f32 v10, vcc, v13, v9, v13                     // 00000000AE78: D1E06A0A 0436130D
	v_mul_f32_e32 v15, v10, v14                                // 00000000AE80: 0A1E1D0A
	v_fma_f32 v16, -v11, v15, v10                              // 00000000AE84: D1CB0010 242A1F0B
	v_fmac_f32_e32 v15, v16, v14                               // 00000000AE8C: 761E1D10
	v_fma_f32 v10, -v11, v15, v10                              // 00000000AE90: D1CB000A 242A1F0B
	ds_bpermute_b32 v11, v4, v9                                // 00000000AE98: D87E0000 0B000904
	v_div_fmas_f32 v10, v10, v14, v15                          // 00000000AEA0: D1E2000A 043E1D0A
	v_div_fixup_f32 v10, v10, v9, v13                          // 00000000AEA8: D1DE000A 0436130A
	v_cmp_neq_f32_e32 vcc, 0, v9                               // 00000000AEB0: 7C9A1280
	s_waitcnt lgkmcnt(2)                                       // 00000000AEB4: BF8CC27F
	v_sub_f32_e32 v5, v5, v2                                   // 00000000AEB8: 040A0505
	s_waitcnt lgkmcnt(1)                                       // 00000000AEBC: BF8CC17F
	v_add_f32_e32 v1, v3, v1                                   // 00000000AEC0: 02020303
	v_cndmask_b32_e32 v10, 0, v10, vcc                         // 00000000AEC4: 00141480
	v_fmac_f32_e32 v2, v5, v10                                 // 00000000AEC8: 76041505
	v_mul_f32_e32 v3, v5, v5                                   // 00000000AECC: 0A060B05
	s_waitcnt lgkmcnt(0)                                       // 00000000AED0: BF8CC07F
	v_add_f32_e32 v5, v9, v11                                  // 00000000AED4: 020A1709
	v_mul_f32_e32 v3, v12, v3                                  // 00000000AED8: 0A06070C
	v_div_scale_f32 v12, s[6:7], v5, v5, v11                   // 00000000AEDC: D1E0060C 042E0B05
	v_rcp_f32_e32 v13, v12                                     // 00000000AEE4: 7E1A450C
	v_fmac_f32_e32 v1, v3, v10                                 // 00000000AEE8: 76021503
	ds_bpermute_b32 v3, v4, v2                                 // 00000000AEEC: D87E0000 03000204
	ds_bpermute_b32 v4, v4, v1                                 // 00000000AEF4: D87E0000 04000104
	v_fma_f32 v10, -v12, v13, 1.0                              // 00000000AEFC: D1CB000A 23CA1B0C
	v_fmac_f32_e32 v13, v10, v13                               // 00000000AF04: 761A1B0A
	v_div_scale_f32 v10, vcc, v11, v5, v11                     // 00000000AF08: D1E06A0A 042E0B0B
	v_mul_f32_e32 v14, v10, v13                                // 00000000AF10: 0A1C1B0A
	v_fma_f32 v15, -v12, v14, v10                              // 00000000AF14: D1CB000F 242A1D0C
	v_fmac_f32_e32 v14, v15, v13                               // 00000000AF1C: 761C1B0F
	v_fma_f32 v10, -v12, v14, v10                              // 00000000AF20: D1CB000A 242A1D0C
	v_div_fmas_f32 v10, v10, v13, v14                          // 00000000AF28: D1E2000A 043A1B0A
	v_div_fixup_f32 v10, v10, v5, v11                          // 00000000AF30: D1DE000A 042E0B0A
	ds_bpermute_b32 v11, v6, v5                                // 00000000AF38: D87E0000 0B000506
	v_cmp_neq_f32_e32 vcc, 0, v5                               // 00000000AF40: 7C9A0A80
	s_waitcnt lgkmcnt(2)                                       // 00000000AF44: BF8CC27F
	v_sub_f32_e32 v3, v3, v2                                   // 00000000AF48: 04060503
	s_waitcnt lgkmcnt(1)                                       // 00000000AF4C: BF8CC17F
	v_add_f32_e32 v1, v1, v4                                   // 00000000AF50: 02020901
	v_cndmask_b32_e32 v10, 0, v10, vcc                         // 00000000AF54: 00141480
	v_fmac_f32_e32 v2, v3, v10                                 // 00000000AF58: 76041503
	v_mul_f32_e32 v3, v3, v3                                   // 00000000AF5C: 0A060703
	s_waitcnt lgkmcnt(0)                                       // 00000000AF60: BF8CC07F
	v_add_f32_e32 v4, v5, v11                                  // 00000000AF64: 02081705
	v_mul_f32_e32 v3, v9, v3                                   // 00000000AF68: 0A060709
	v_div_scale_f32 v9, s[6:7], v4, v4, v11                    // 00000000AF6C: D1E00609 042E0904
	v_rcp_f32_e32 v12, v9                                      // 00000000AF74: 7E184509
	v_fmac_f32_e32 v1, v3, v10                                 // 00000000AF78: 76021503
	ds_bpermute_b32 v3, v6, v2                                 // 00000000AF7C: D87E0000 03000206
	ds_bpermute_b32 v6, v6, v1                                 // 00000000AF84: D87E0000 06000106
	v_fma_f32 v10, -v9, v12, 1.0                               // 00000000AF8C: D1CB000A 23CA1909
	v_fmac_f32_e32 v12, v10, v12                               // 00000000AF94: 7618190A
	v_div_scale_f32 v10, vcc, v11, v4, v11                     // 00000000AF98: D1E06A0A 042E090B
	v_mul_f32_e32 v13, v10, v12                                // 00000000AFA0: 0A1A190A
	v_fma_f32 v14, -v9, v13, v10                               // 00000000AFA4: D1CB000E 242A1B09
	v_fmac_f32_e32 v13, v14, v12                               // 00000000AFAC: 761A190E
	v_fma_f32 v9, -v9, v13, v10                                // 00000000AFB0: D1CB0009 242A1B09
	ds_bpermute_b32 v10, v7, v4                                // 00000000AFB8: D87E0000 0A000407
	v_div_fmas_f32 v9, v9, v12, v13                            // 00000000AFC0: D1E20009 04361909
	v_div_fixup_f32 v9, v9, v4, v11                            // 00000000AFC8: D1DE0009 042E0909
	v_cmp_neq_f32_e32 vcc, 0, v4                               // 00000000AFD0: 7C9A0880
	s_waitcnt lgkmcnt(2)                                       // 00000000AFD4: BF8CC27F
	v_sub_f32_e32 v3, v3, v2                                   // 00000000AFD8: 04060503
	s_waitcnt lgkmcnt(1)                                       // 00000000AFDC: BF8CC17F
	v_add_f32_e32 v6, v1, v6                                   // 00000000AFE0: 020C0D01
	v_cndmask_b32_e32 v9, 0, v9, vcc                           // 00000000AFE4: 00121280
	v_mul_f32_e32 v1, v3, v3                                   // 00000000AFE8: 0A020703
	v_fmac_f32_e32 v2, v3, v9                                  // 00000000AFEC: 76041303
	v_mul_f32_e32 v3, v5, v1                                   // 00000000AFF0: 0A060305
	s_waitcnt lgkmcnt(0)                                       // 00000000AFF4: BF8CC07F
	v_add_f32_e32 v1, v4, v10                                  // 00000000AFF8: 02021504
	v_div_scale_f32 v5, s[6:7], v1, v1, v10                    // 00000000AFFC: D1E00605 042A0301
	v_rcp_f32_e32 v11, v5                                      // 00000000B004: 7E164505
	v_fmac_f32_e32 v6, v3, v9                                  // 00000000B008: 760C1303
	ds_bpermute_b32 v3, v7, v2                                 // 00000000B00C: D87E0000 03000207
	ds_bpermute_b32 v7, v7, v6                                 // 00000000B014: D87E0000 07000607
	v_fma_f32 v9, -v5, v11, 1.0                                // 00000000B01C: D1CB0009 23CA1705
	v_fmac_f32_e32 v11, v9, v11                                // 00000000B024: 76161709
	v_div_scale_f32 v9, vcc, v10, v1, v10                      // 00000000B028: D1E06A09 042A030A
	v_mul_f32_e32 v12, v9, v11                                 // 00000000B030: 0A181709
	v_fma_f32 v13, -v5, v12, v9                                // 00000000B034: D1CB000D 24261905
	v_fmac_f32_e32 v12, v13, v11                               // 00000000B03C: 7618170D
	v_fma_f32 v5, -v5, v12, v9                                 // 00000000B040: D1CB0005 24261905
	v_div_fmas_f32 v5, v5, v11, v12                            // 00000000B048: D1E20005 04321705
	s_waitcnt lgkmcnt(1)                                       // 00000000B050: BF8CC17F
	v_sub_f32_e32 v9, v3, v2                                   // 00000000B054: 04120503
	v_div_fixup_f32 v5, v5, v1, v10                            // 00000000B058: D1DE0005 042A0305
	v_cmp_neq_f32_e32 vcc, 0, v1                               // 00000000B060: 7C9A0280
	s_waitcnt lgkmcnt(0)                                       // 00000000B064: BF8CC07F
	v_add_f32_e32 v3, v6, v7                                   // 00000000B068: 02060F06
	v_mul_f32_e32 v6, v9, v9                                   // 00000000B06C: 0A0C1309
	v_cndmask_b32_e32 v5, 0, v5, vcc                           // 00000000B070: 000A0A80
	v_mul_f32_e32 v4, v4, v6                                   // 00000000B074: 0A080D04
	v_fmac_f32_e32 v2, v9, v5                                  // 00000000B078: 76040B09
	v_fmac_f32_e32 v3, v4, v5                                  // 00000000B07C: 76060B04
	ds_bpermute_b32 v5, v8, v2                                 // 00000000B080: D87E0000 05000208
	ds_bpermute_b32 v6, v8, v3                                 // 00000000B088: D87E0000 06000308
	ds_bpermute_b32 v4, v8, v1                                 // 00000000B090: D87E0000 04000108
	s_mov_b32 s7, 0                                            // 00000000B098: BE870080
	v_cmp_eq_u32_e32 vcc, 0, v0                                // 00000000B09C: 7D940080
	s_and_b64 exec, exec, vcc                                  // 00000000B0A0: 86FE6A7E
	s_cbranch_execz 79                                         // 00000000B0A4: BF88004F <welford+0x8e4>
	s_waitcnt lgkmcnt(1)                                       // 00000000B0A8: BF8CC17F
	v_add_f32_e32 v3, v3, v6                                   // 00000000B0AC: 02060D03
	s_waitcnt lgkmcnt(0)                                       // 00000000B0B0: BF8CC07F
	v_add_f32_e32 v6, v1, v4                                   // 00000000B0B4: 020C0901
	s_load_dword s3, s[0:1], 0x20                              // 00000000B0B8: C00200C0 00000020
	v_div_scale_f32 v7, s[0:1], v6, v6, v4                     // 00000000B0C0: D1E00007 04120D06
	v_rcp_f32_e32 v8, v7                                       // 00000000B0C8: 7E104507
	v_sub_f32_e32 v0, v5, v2                                   // 00000000B0CC: 04000505
	v_mul_f32_e32 v5, v0, v0                                   // 00000000B0D0: 0A0A0100
	v_mul_f32_e32 v1, v1, v5                                   // 00000000B0D4: 0A020B01
	v_fma_f32 v5, -v7, v8, 1.0                                 // 00000000B0D8: D1CB0005 23CA1107
	v_fmac_f32_e32 v8, v5, v8                                  // 00000000B0E0: 76101105
	v_div_scale_f32 v5, vcc, v4, v6, v4                        // 00000000B0E4: D1E06A05 04120D04
	v_mul_f32_e32 v9, v5, v8                                   // 00000000B0EC: 0A121105
	v_fma_f32 v10, -v7, v9, v5                                 // 00000000B0F0: D1CB000A 24161307
	v_fmac_f32_e32 v9, v10, v8                                 // 00000000B0F8: 7612110A
	v_fma_f32 v5, -v7, v9, v5                                  // 00000000B0FC: D1CB0005 24161307
	v_div_fmas_f32 v5, v5, v8, v9                              // 00000000B104: D1E20005 04261105
	v_div_fixup_f32 v4, v5, v6, v4                             // 00000000B10C: D1DE0004 04120D05
	v_cmp_neq_f32_e32 vcc, 0, v6                               // 00000000B114: 7C9A0C80
	s_lshl_b32 s6, s2, 1                                       // 00000000B118: 8E068102
	s_nop 0                                                    // 00000000B11C: BF800000
	v_cndmask_b32_e32 v4, 0, v4, vcc                           // 00000000B120: 00080880
	v_pk_fma_f32 v[0:1], v[0:1], v[4:5], v[2:3] op_sel_hi:[1,0,1]// 00000000B124: D3B04000 0C0A0900
	s_nop 0                                                    // 00000000B12C: BF800000
	v_div_scale_f32 v2, s[0:1], v6, v6, v1                     // 00000000B130: D1E00002 04060D06
	v_rcp_f32_e32 v3, v2                                       // 00000000B138: 7E064502
	s_lshl_b64 s[0:1], s[6:7], 2                               // 00000000B13C: 8E808206
	s_mov_b32 s6, 0x800000                                     // 00000000B140: BE8600FF 00800000
	s_add_u32 s0, s4, s0                                       // 00000000B148: 80000004
	v_fma_f32 v4, -v2, v3, 1.0                                 // 00000000B14C: D1CB0004 23CA0702
	v_fmac_f32_e32 v3, v4, v3                                  // 00000000B154: 76060704
	v_div_scale_f32 v4, vcc, v1, v6, v1                        // 00000000B158: D1E06A04 04060D01
	v_mul_f32_e32 v5, v4, v3                                   // 00000000B160: 0A0A0704
	v_fma_f32 v7, -v2, v5, v4                                  // 00000000B164: D1CB0007 24120B02
	v_fmac_f32_e32 v5, v7, v3                                  // 00000000B16C: 760A0707
	v_fma_f32 v2, -v2, v5, v4                                  // 00000000B170: D1CB0002 24120B02
	v_div_fmas_f32 v2, v2, v3, v5                              // 00000000B178: D1E20002 04160702
	v_div_fixup_f32 v2, v2, v6, v1                             // 00000000B180: D1DE0002 04060D02
	v_add_f32_e32 v2, 0x3727c5ac, v2                           // 00000000B188: 020404FF 3727C5AC
	v_mul_f32_e32 v3, 0x4b800000, v2                           // 00000000B190: 0A0604FF 4B800000
	v_cmp_gt_f32_e32 vcc, s6, v2                               // 00000000B198: 7C880406
	s_addc_u32 s1, s5, s1                                      // 00000000B19C: 82010105
	s_nop 0                                                    // 00000000B1A0: BF800000
	v_cndmask_b32_e32 v2, v2, v3, vcc                          // 00000000B1A4: 00040702
	v_rsq_f32_e32 v2, v2                                       // 00000000B1A8: 7E044902
	v_mov_b32_e32 v3, 0                                        // 00000000B1AC: 7E060280
	global_store_dwordx2 v3, v[0:1], s[0:1]                    // 00000000B1B0: DC748000 00000003
	s_waitcnt lgkmcnt(0)                                       // 00000000B1B8: BF8CC07F
	s_lshl_b32 s0, s3, 1                                       // 00000000B1BC: 8E008103
	s_add_i32 s6, s0, s2                                       // 00000000B1C0: 81060200
	s_lshl_b64 s[0:1], s[6:7], 2                               // 00000000B1C4: 8E808206
	v_mul_f32_e32 v0, 0x45800000, v2                           // 00000000B1C8: 0A0004FF 45800000
	s_add_u32 s0, s4, s0                                       // 00000000B1D0: 80000004
	v_cndmask_b32_e32 v0, v2, v0, vcc                          // 00000000B1D4: 00000102
	s_addc_u32 s1, s5, s1                                      // 00000000B1D8: 82010105
	global_store_dword v3, v0, s[0:1]                          // 00000000B1DC: DC708000 00000003
	s_endpgm                                                   // 00000000B1E4: BF810000
	s_nop 0                                                    // 00000000B1E8: BF800000
	s_nop 0                                                    // 00000000B1EC: BF800000
	s_nop 0                                                    // 00000000B1F0: BF800000
	s_nop 0                                                    // 00000000B1F4: BF800000
	s_nop 0                                                    // 00000000B1F8: BF800000
	s_nop 0                                                    // 00000000B1FC: BF800000

000000000000b200 <packed_swap>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000B200: C00200C0 0000002C
	s_load_dword s4, s[0:1], 0x18                              // 00000000B208: C0020100 00000018
	s_waitcnt lgkmcnt(0)                                       // 00000000B210: BF8CC07F
	s_and_b32 s3, s3, 0xffff                                   // 00000000B214: 8603FF03 0000FFFF
	s_mul_i32 s2, s2, s3                                       // 00000000B21C: 92020302
	v_add_lshl_u32 v0, s2, v0, 1                               // 00000000B220: D1FE0000 02060002
	v_or_b32_e32 v1, 1, v0                                     // 00000000B228: 28020081
	v_cmp_gt_i32_e32 vcc, s4, v1                               // 00000000B22C: 7D880204
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000B230: BE82206A
	s_cbranch_execz 23                                         // 00000000B234: BF880017 <packed_swap+0x94>
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000B238: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000B240: C0060080 00000010
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000B248: 2202009F
	v_lshlrev_b64 v[0:1], 2, v[0:1]                            // 00000000B24C: D28F0000 00020082
	s_waitcnt lgkmcnt(0)                                       // 00000000B254: BF8CC07F
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[0:1]                   // 00000000B258: D2080002 04010006
	v_lshl_add_u64 v[4:5], s[2:3], 0, v[0:1]                   // 00000000B260: D2080004 04010002
	global_load_dwordx2 v[6:7], v[2:3], off                    // 00000000B268: DC548000 067F0002
	global_load_dwordx2 v[8:9], v[4:5], off                    // 00000000B270: DC548000 087F0004
	v_lshl_add_u64 v[0:1], s[4:5], 0, v[0:1]                   // 00000000B278: D2080000 04010004
	s_waitcnt vmcnt(0)                                         // 00000000B280: BF8C0F70
	v_pk_fma_f32 v[2:3], v[8:9], v[8:9], v[6:7] op_sel:[0,0,1] op_sel_hi:[1,0,0]// 00000000B284: D3B02002 0C1A1108
	global_store_dwordx2 v[0:1], v[2:3], off                   // 00000000B28C: DC748000 007F0200
	s_endpgm                                                   // 00000000B294: BF810000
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

000000000000b300 <shfl_up_in_place>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000B300: C00200C0 0000002C
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000B308: C00A0100 00000000
	s_waitcnt lgkmcnt(0)                                       // 00000000B310: BF8CC07F
	s_and_b32 s0, s3, 0xffff                                   // 00000000B314: 8600FF03 0000FFFF
	s_mul_i32 s2, s2, s0                                       // 00000000B31C: 92020002
	v_add_u32_e32 v0, s2, v0                                   // 00000000B320: 68000002
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000B324: 2202009F
	v_lshlrev_b64 v[0:1], 2, v[0:1]                            // 00000000B328: D28F0000 00020082
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[0:1]                   // 00000000B330: D2080002 04010006
	global_load_dword v2, v[2:3], off                          // 00000000B338: DC508000 027F0002
	v_mbcnt_lo_u32_b32 v3, -1, 0                               // 00000000B340: D28C0003 000100C1
	v_mbcnt_hi_u32_b32 v3, -1, v3                              // 00000000B348: D28D0003 000206C1
	v_add_u32_e32 v4, -1, v3                                   // 00000000B350: 680806C1
	v_and_b32_e32 v5, 64, v3                                   // 00000000B354: 260A06C0
	v_cmp_lt_i32_e32 vcc, v4, v5                               // 00000000B358: 7D820B04
	v_lshl_add_u64 v[0:1], s[4:5], 0, v[0:1]                   // 00000000B35C: D2080000 04010004
	s_nop 0                                                    // 00000000B364: BF800000
	v_cndmask_b32_e32 v3, v4, v3, vcc                          // 00000000B368: 00060704
	v_lshlrev_b32_e32 v3, 2, v3                                // 00000000B36C: 24060682
	s_waitcnt vmcnt(0)                                         // 00000000B370: BF8C0F70
	ds_bpermute_b32 v2, v3, v2                                 // 00000000B374: D87E0000 02000203
	s_waitcnt lgkmcnt(0)                                       // 00000000B37C: BF8CC07F
	global_store_dword v[0:1], v2, off                         // 00000000B380: DC708000 007F0200
	s_endpgm                                                   // 00000000B388: BF810000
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

000000000000b400 <saturate>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000B400: C00200C0 0000002C
	s_load_dword s4, s[0:1], 0x18                              // 00000000B408: C0020100 00000018
	s_waitcnt lgkmcnt(0)                                       // 00000000B410: BF8CC07F
	s_and_b32 s3, s3, 0xffff                                   // 00000000B414: 8603FF03 0000FFFF
	s_mul_i32 s2, s2, s3                                       // 00000000B41C: 92020302
	v_add_u32_e32 v0, s2, v0                                   // 00000000B420: 68000002
	v_cmp_gt_i32_e32 vcc, s4, v0                               // 00000000B424: 7D880004
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000B428: BE82206A
	s_cbranch_execz 33                                         // 00000000B42C: BF880021 <saturate+0xb4>
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000B430: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000B438: C0060080 00000010
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000B440: 2202009F
	v_lshlrev_b64 v[2:3], 2, v[0:1]                            // 00000000B444: D28F0002 00020082
	v_lshlrev_b32_e32 v0, 2, v0                                // 00000000B44C: 24000082
	s_waitcnt lgkmcnt(0)                                       // 00000000B450: BF8CC07F
	v_lshl_add_u64 v[4:5], s[6:7], 0, v[2:3]                   // 00000000B454: D2080004 04090006
	v_lshl_add_u64 v[2:3], s[2:3], 0, v[2:3]                   // 00000000B45C: D2080002 04090002
	global_load_dword v6, v[4:5], off                          // 00000000B464: DC508000 067F0004
	global_load_dword v7, v[2:3], off                          // 00000000B46C: DC508000 077F0002
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000B474: 2202009F
	v_mov_b32_e32 v2, s4                                       // 00000000B478: 7E040204
	v_mov_b32_e32 v3, s5                                       // 00000000B47C: 7E060205
	v_lshl_add_u64 v[4:5], v[0:1], 2, v[2:3]                   // 00000000B480: D2080004 04090500
	s_waitcnt vmcnt(0)                                         // 00000000B488: BF8C0F70
	v_add_u32_e64 v0, v6, v7 clamp                             // 00000000B48C: D1348000 00020F06
	v_sub_u32_e64 v1, v6, v7 clamp                             // 00000000B494: D1358001 00020F06
	v_add_i32 v2, v6, v7 clamp                                 // 00000000B49C: D29C8002 00020F06
	v_sub_i32 v3, v6, v7 clamp                                 // 00000000B4A4: D29D8003 00020F06
	global_store_dwordx4 v[4:5], v[0:3], off                   // 00000000B4AC: DC7C8000 007F0004
	s_endpgm                                                   // 00000000B4B4: BF810000

000000000000b4b8 <_Z3mixjj>:
	s_waitcnt vmcnt(0) expcnt(0) lgkmcnt(0)                    // 00000000B4B8: BF8C0000
	v_add_u32_e32 v2, v0, v1                                   // 00000000B4BC: 68040300
	v_and_b32_e32 v1, 7, v1                                    // 00000000B4C0: 26020287
	v_add_u32_e32 v3, v2, v0                                   // 00000000B4C4: 68060102
	v_cmp_eq_u32_e32 vcc, 1, v1                                // 00000000B4C8: 7D940281
	v_add_u32_e32 v4, v3, v0                                   // 00000000B4CC: 68080103
	v_add_u32_e32 v5, v4, v0                                   // 00000000B4D0: 680A0104
	v_cndmask_b32_e32 v2, v2, v3, vcc                          // 00000000B4D4: 00040702
	v_cmp_eq_u32_e32 vcc, 2, v1                                // 00000000B4D8: 7D940282
	v_add_u32_e32 v6, v5, v0                                   // 00000000B4DC: 680C0105
	v_add_u32_e32 v7, v6, v0                                   // 00000000B4E0: 680E0106
	v_cndmask_b32_e32 v2, v2, v4, vcc                          // 00000000B4E4: 00040902
	v_cmp_eq_u32_e32 vcc, 3, v1                                // 00000000B4E8: 7D940283
	v_add_u32_e32 v8, v7, v0                                   // 00000000B4EC: 68100107
	v_add_u32_e32 v9, v8, v0                                   // 00000000B4F0: 68120108
	v_cndmask_b32_e32 v2, v2, v5, vcc                          // 00000000B4F4: 00040B02
	v_cmp_eq_u32_e32 vcc, 4, v1                                // 00000000B4F8: 7D940284
	v_lshrrev_b32_e32 v0, 3, v0                                // 00000000B4FC: 20000083
	s_nop 0                                                    // 00000000B500: BF800000
	v_cndmask_b32_e32 v2, v2, v6, vcc                          // 00000000B504: 00040D02
	v_cmp_eq_u32_e32 vcc, 5, v1                                // 00000000B508: 7D940285
	s_nop 1                                                    // 00000000B50C: BF800001
	v_cndmask_b32_e32 v2, v2, v7, vcc                          // 00000000B510: 00040F02
	v_cmp_eq_u32_e32 vcc, 6, v1                                // 00000000B514: 7D940286
	s_nop 1                                                    // 00000000B518: BF800001
	v_cndmask_b32_e32 v2, v2, v8, vcc                          // 00000000B51C: 00041102
	v_cmp_eq_u32_e32 vcc, 7, v1                                // 00000000B520: 7D940287
	s_nop 1                                                    // 00000000B524: BF800001
	v_cndmask_b32_e32 v1, v2, v9, vcc                          // 00000000B528: 00021302
	v_xor_b32_e32 v0, v1, v0                                   // 00000000B52C: 2A000101
	s_setpc_b64 s[30:31]                                       // 00000000B530: BE801D1E

000000000000b534 <_Z5twicejj>:
	s_waitcnt vmcnt(0) expcnt(0) lgkmcnt(0)                    // 00000000B534: BF8C0000
	s_mov_b32 s2, s33                                          // 00000000B538: BE820021
	s_mov_b32 s33, s32                                         // 00000000B53C: BEA10020
	s_xor_saveexec_b64 s[0:1], -1                              // 00000000B540: BE8022C1
	scratch_store_dword off, v13, s33                          // 00000000B544: DC704000 00210D00
	s_mov_b64 exec, s[0:1]                                     // 00000000B54C: BEFE0100
	v_writelane_b32 v13, s30, 0                                // 00000000B550: D28A000D 0001001E
	s_add_i32 s32, s32, 16                                     // 00000000B558: 81209020
	s_nop 0                                                    // 00000000B55C: BF800000
	v_writelane_b32 v13, s31, 1                                // 00000000B560: D28A000D 0001021F
	s_getpc_b64 s[0:1]                                         // 00000000B568: BE801C00
	s_add_u32 s0, s0, 0xffffff4c                               // 00000000B56C: 8000FF00 FFFFFF4C
	s_addc_u32 s1, s1, -1                                      // 00000000B574: 8201FF01 FFFFFFFF
	v_mov_b32_e32 v10, v1                                      // 00000000B57C: 7E140301
	v_mov_b32_e32 v11, v0                                      // 00000000B580: 7E160300
	s_swappc_b64 s[30:31], s[0:1]                              // 00000000B584: BE9E1E00
	v_mov_b32_e32 v12, v0                                      // 00000000B588: 7E180300
	v_mov_b32_e32 v0, v10                                      // 00000000B58C: 7E00030A
	v_mov_b32_e32 v1, v11                                      // 00000000B590: 7E02030B
	s_swappc_b64 s[30:31], s[0:1]                              // 00000000B594: BE9E1E00
	v_readlane_b32 s30, v13, 0                                 // 00000000B598: D289001E 0001010D
	v_add_u32_e32 v0, v0, v12                                  // 00000000B5A0: 68001900
	v_readlane_b32 s31, v13, 1                                 // 00000000B5A4: D289001F 0001030D
	s_mov_b32 s32, s33                                         // 00000000B5AC: BEA00021
	s_xor_saveexec_b64 s[0:1], -1                              // 00000000B5B0: BE8022C1
	scratch_load_dword v13, off, s33                           // 00000000B5B4: DC504000 0D210000
	s_mov_b64 exec, s[0:1]                                     // 00000000B5BC: BEFE0100
	s_mov_b32 s33, s2                                          // 00000000B5C0: BEA10002
	s_waitcnt vmcnt(0)                                         // 00000000B5C4: BF8C0F70
	s_setpc_b64 s[30:31]                                       // 00000000B5C8: BE801D1E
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

000000000000b600 <calls>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000B600: C00200C0 0000002C
	s_load_dword s4, s[0:1], 0x18                              // 00000000B608: C0020100 00000018
	s_mov_b32 s32, 0                                           // 00000000B610: BEA00080
	s_waitcnt lgkmcnt(0)                                       // 00000000B614: BF8CC07F
	s_and_b32 s3, s3, 0xffff                                   // 00000000B618: 8603FF03 0000FFFF
	s_mul_i32 s2, s2, s3                                       // 00000000B620: 92020302
	v_add_u32_e32 v16, s2, v0                                  // 00000000B624: 68200002
	v_cmp_gt_i32_e32 vcc, s4, v16                              // 00000000B628: 7D882004
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000B62C: BE82206A
	s_cbranch_execz 45                                         // 00000000B630: BF88002D <calls+0xe8>
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000B634: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 00000000B63C: C0060080 00000010
	v_ashrrev_i32_e32 v17, 31, v16                             // 00000000B644: 2222209F
	v_lshlrev_b64 v[0:1], 2, v[16:17]                          // 00000000B648: D28F0000 00022082
	s_getpc_b64 s[0:1]                                         // 00000000B650: BE801C00
	s_add_u32 s0, s0, 0xfffffee0                               // 00000000B654: 8000FF00 FFFFFEE0
	s_addc_u32 s1, s1, -1                                      // 00000000B65C: 8201FF01 FFFFFFFF
	s_waitcnt lgkmcnt(0)                                       // 00000000B664: BF8CC07F
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[0:1]                   // 00000000B668: D2080002 04010006
	v_lshl_add_u64 v[4:5], s[2:3], 0, v[0:1]                   // 00000000B670: D2080004 04010002
	global_load_dword v14, v[2:3], off                         // 00000000B678: DC508000 0E7F0002
	global_load_dword v1, v[4:5], off                          // 00000000B680: DC508000 017F0004
	s_waitcnt vmcnt(1)                                         // 00000000B688: BF8C0F71
	v_mov_b32_e32 v0, v14                                      // 00000000B68C: 7E00030E
	s_swappc_b64 s[30:31], s[0:1]                              // 00000000B690: BE9E1E00
	v_mov_b32_e32 v10, v0                                      // 00000000B694: 7E140300
	v_and_b32_e32 v0, 1, v14                                   // 00000000B698: 26001C81
	v_cmp_eq_u32_e32 vcc, 1, v0                                // 00000000B69C: 7D940081
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000B6A0: BE80206A
	s_cbranch_execz 9                                          // 00000000B6A4: BF880009 <calls+0xcc>
	s_getpc_b64 s[2:3]                                         // 00000000B6A8: BE821C00
	s_add_u32 s2, s2, 0xfffffe0c                               // 00000000B6AC: 8002FF02 FFFFFE0C
	s_addc_u32 s3, s3, -1                                      // 00000000B6B4: 8203FF03 FFFFFFFF
	v_mov_b32_e32 v0, v10                                      // 00000000B6BC: 7E00030A
	v_mov_b32_e32 v1, v14                                      // 00000000B6C0: 7E02030E
	s_swappc_b64 s[30:31], s[2:3]                              // 00000000B6C4: BE9E1E02
	v_add_u32_e32 v10, v0, v10                                 // 00000000B6C8: 68141500
	s_or_b64 exec, exec, s[0:1]                                // 00000000B6CC: 87FE007E
	v_mov_b32_e32 v0, s4                                       // 00000000B6D0: 7E000204
	v_mov_b32_e32 v1, s5                                       // 00000000B6D4: 7E020205
	v_lshl_add_u64 v[0:1], v[16:17], 2, v[0:1]                 // 00000000B6D8: D2080000 04010510
	global_store_dword v[0:1], v10, off                        // 00000000B6E0: DC708000 007F0A00
	s_endpgm                                                   // 00000000B6E8: BF810000
	s_nop 0                                                    // 00000000B6EC: BF800000
	s_nop 0                                                    // 00000000B6F0: BF800000
	s_nop 0                                                    // 00000000B6F4: BF800000
	s_nop 0                                                    // 00000000B6F8: BF800000
	s_nop 0                                                    // 00000000B6FC: BF800000

000000000000b700 <dpp_moves>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000B700: C00A0100 00000000
	s_load_dword s3, s[0:1], 0x2c                              // 00000000B708: C00200C0 0000002C
	v_mov_b32_e32 v4, -1                                       // 00000000B710: 7E0802C1
	v_mov_b32_e32 v5, -1                                       // 00000000B714: 7E0A02C1
	v_mov_b32_e32 v6, -1                                       // 00000000B718: 7E0C02C1
	s_waitcnt lgkmcnt(0)                                       // 00000000B71C: BF8CC07F
	v_mov_b32_e32 v2, s6                                       // 00000000B720: 7E040206
	s_and_b32 s0, s3, 0xffff                                   // 00000000B724: 8600FF03 0000FFFF
	s_mul_i32 s2, s2, s0                                       // 00000000B72C: 92020002
	v_add_u32_e32 v12, s2, v0                                  // 00000000B730: 68180002
	v_mov_b32_e32 v3, s7                                       // 00000000B734: 7E060207
	v_ashrrev_i32_e32 v13, 31, v12                             // 00000000B738: 221A189F
	v_lshl_add_u64 v[0:1], v[12:13], 2, v[2:3]                 // 00000000B73C: D2080000 0409050C
	global_load_dword v16, v[0:1], off                         // 00000000B744: DC508000 107F0000
	v_mul_lo_u32 v12, v12, 12                                  // 00000000B74C: D285000C 0001190C
	v_mov_b32_e32 v7, -1                                       // 00000000B754: 7E0E02C1
	v_mov_b32_e32 v14, s4                                      // 00000000B758: 7E1C0204
	v_mov_b32_e32 v15, s5                                      // 00000000B75C: 7E1E0205
	v_ashrrev_i32_e32 v13, 31, v12                             // 00000000B760: 221A189F
	v_mov_b32_e32 v3, -1                                       // 00000000B764: 7E0602C1
	v_mov_b32_e32 v8, -1                                       // 00000000B768: 7E1002C1
	v_mov_b32_e32 v9, -1                                       // 00000000B76C: 7E1202C1
	v_mov_b32_e32 v10, -1                                      // 00000000B770: 7E1402C1
	v_mov_b32_e32 v11, -1                                      // 00000000B774: 7E1602C1
	v_mov_b32_e32 v0, -1                                       // 00000000B778: 7E0002C1
	v_mov_b32_e32 v1, -1                                       // 00000000B77C: 7E0202C1
	v_mov_b32_e32 v2, -1                                       // 00000000B780: 7E0402C1
	v_lshl_add_u64 v[12:13], v[12:13], 2, v[14:15]             // 00000000B784: D208000C 0439050C
	s_waitcnt vmcnt(0)                                         // 00000000B78C: BF8C0F70
	v_mov_b32_dpp v4, v16 row_shr:1 row_mask:0xf bank_mask:0xf // 00000000B790: 7E0802FA FF011110
	v_mov_b32_dpp v5, v16 row_shr:2 row_mask:0xf bank_mask:0xf // 00000000B798: 7E0A02FA FF011210
	v_mov_b32_dpp v6, v16 row_shr:4 row_mask:0xf bank_mask:0xf // 00000000B7A0: 7E0C02FA FF011410
	v_mov_b32_dpp v7, v16 row_shr:8 row_mask:0xf bank_mask:0xf // 00000000B7A8: 7E0E02FA FF011810
	v_mov_b32_dpp v8, v16 row_shl:1 row_mask:0xf bank_mask:0xf // 00000000B7B0: 7E1002FA FF010110
	v_mov_b32_dpp v9, v16 row_ror:4 row_mask:0xf bank_mask:0xf // 00000000B7B8: 7E1202FA FF012410
	v_mov_b32_dpp v10, v16 row_ror:8 row_mask:0xf bank_mask:0xf// 00000000B7C0: 7E1402FA FF012810
	v_mov_b32_dpp v11, v16 quad_perm:[2,3,0,1] row_mask:0xf bank_mask:0xf// 00000000B7C8: 7E1602FA FF004E10
	v_mov_b32_dpp v0, v16 quad_perm:[1,0,3,2] row_mask:0xf bank_mask:0xf// 00000000B7D0: 7E0002FA FF00B110
	v_mov_b32_dpp v1, v16 row_bcast:15 row_mask:0xf bank_mask:0xf// 00000000B7D8: 7E0202FA FF014210
	v_mov_b32_dpp v2, v16 row_bcast:31 row_mask:0xf bank_mask:0xf// 00000000B7E0: 7E0402FA FF014310
	v_mov_b32_dpp v3, v16 row_mirror row_mask:0xf bank_mask:0xf// 00000000B7E8: 7E0602FA FF014010
	global_store_dwordx4 v[12:13], v[4:7], off                 // 00000000B7F0: DC7C8000 007F040C
	global_store_dwordx4 v[12:13], v[8:11], off offset:16      // 00000000B7F8: DC7C8010 007F080C
	global_store_dwordx4 v[12:13], v[0:3], off offset:32       // 00000000B800: DC7C8020 007F000C
	s_endpgm                                                   // 00000000B808: BF810000
	s_nop 0                                                    // 00000000B80C: BF800000
	s_nop 0                                                    // 00000000B810: BF800000
	s_nop 0                                                    // 00000000B814: BF800000
	s_nop 0                                                    // 00000000B818: BF800000
	s_nop 0                                                    // 00000000B81C: BF800000
	s_nop 0                                                    // 00000000B820: BF800000
	s_nop 0                                                    // 00000000B824: BF800000
	s_nop 0                                                    // 00000000B828: BF800000
	s_nop 0                                                    // 00000000B82C: BF800000
	s_nop 0                                                    // 00000000B830: BF800000
	s_nop 0                                                    // 00000000B834: BF800000
	s_nop 0                                                    // 00000000B838: BF800000
	s_nop 0                                                    // 00000000B83C: BF800000
	s_nop 0                                                    // 00000000B840: BF800000
	s_nop 0                                                    // 00000000B844: BF800000
	s_nop 0                                                    // 00000000B848: BF800000
	s_nop 0                                                    // 00000000B84C: BF800000
	s_nop 0                                                    // 00000000B850: BF800000
	s_nop 0                                                    // 00000000B854: BF800000
	s_nop 0                                                    // 00000000B858: BF800000
	s_nop 0                                                    // 00000000B85C: BF800000
	s_nop 0                                                    // 00000000B860: BF800000
	s_nop 0                                                    // 00000000B864: BF800000
	s_nop 0                                                    // 00000000B868: BF800000
	s_nop 0                                                    // 00000000B86C: BF800000
	s_nop 0                                                    // 00000000B870: BF800000
	s_nop 0                                                    // 00000000B874: BF800000
	s_nop 0                                                    // 00000000B878: BF800000
	s_nop 0                                                    // 00000000B87C: BF800000
	s_nop 0                                                    // 00000000B880: BF800000
	s_nop 0                                                    // 00000000B884: BF800000
	s_nop 0                                                    // 00000000B888: BF800000
	s_nop 0                                                    // 00000000B88C: BF800000
	s_nop 0                                                    // 00000000B890: BF800000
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

000000000000b900 <dpp_scan>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000B900: C00200C0 0000002C
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000B908: C00A0100 00000000
	s_waitcnt lgkmcnt(0)                                       // 00000000B910: BF8CC07F
	s_and_b32 s0, s3, 0xffff                                   // 00000000B914: 8600FF03 0000FFFF
	s_mul_i32 s2, s2, s0                                       // 00000000B91C: 92020002
	v_add_u32_e32 v0, s2, v0                                   // 00000000B920: 68000002
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000B924: 2202009F
	v_lshlrev_b64 v[0:1], 2, v[0:1]                            // 00000000B928: D28F0000 00020082
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[0:1]                   // 00000000B930: D2080002 04010006
	global_load_dword v2, v[2:3], off                          // 00000000B938: DC508000 027F0002
	v_lshl_add_u64 v[0:1], s[4:5], 0, v[0:1]                   // 00000000B940: D2080000 04010004
	s_waitcnt vmcnt(0)                                         // 00000000B948: BF8C0F70
	v_add_u32_dpp v2, v2, v2 row_shr:1 row_mask:0xf bank_mask:0xf bound_ctrl:1// 00000000B94C: 680404FA FF091102
	s_nop 1                                                    // 00000000B954: BF800001
	v_add_u32_dpp v2, v2, v2 row_shr:2 row_mask:0xf bank_mask:0xf bound_ctrl:1// 00000000B958: 680404FA FF091202
	s_nop 1                                                    // 00000000B960: BF800001
	v_add_u32_dpp v2, v2, v2 row_shr:4 row_mask:0xf bank_mask:0xf bound_ctrl:1// 00000000B964: 680404FA FF091402
	s_nop 1                                                    // 00000000B96C: BF800001
	v_add_u32_dpp v2, v2, v2 row_shr:8 row_mask:0xf bank_mask:0xf bound_ctrl:1// 00000000B970: 680404FA FF091802
	s_nop 1                                                    // 00000000B978: BF800001
	v_add_u32_dpp v2, v2, v2 row_bcast:15 row_mask:0xa bank_mask:0xf// 00000000B97C: 680404FA AF014202
	s_nop 1                                                    // 00000000B984: BF800001
	v_add_u32_dpp v2, v2, v2 row_bcast:31 row_mask:0xc bank_mask:0xf// 00000000B988: 680404FA CF014302
	global_store_dword v[0:1], v2, off                         // 00000000B990: DC708000 007F0200
	s_endpgm                                                   // 00000000B998: BF810000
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

000000000000ba00 <indexed_registers>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000BA00: C00A0100 00000000
	s_load_dword s3, s[0:1], 0x2c                              // 00000000BA08: C00200C0 0000002C
	s_load_dword s8, s[0:1], 0x18                              // 00000000BA10: C0020200 00000018
	s_waitcnt lgkmcnt(0)                                       // 00000000BA18: BF8CC07F
	v_mov_b32_e32 v2, s6                                       // 00000000BA1C: 7E040206
	s_and_b32 s0, s3, 0xffff                                   // 00000000BA20: 8600FF03 0000FFFF
	s_mul_i32 s2, s2, s0                                       // 00000000BA28: 92020002
	v_add_u32_e32 v0, s2, v0                                   // 00000000BA2C: 68000002
	v_mov_b32_e32 v3, s7                                       // 00000000BA30: 7E060207
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000BA34: 2202009F
	v_lshlrev_b32_e32 v6, 2, v0                                // 00000000BA38: 240C0082
	v_lshl_add_u64 v[2:3], v[0:1], 2, v[2:3]                   // 00000000BA3C: D2080002 04090500
	v_mov_b32_e32 v4, s4                                       // 00000000BA44: 7E080204
	v_mov_b32_e32 v5, s5                                       // 00000000BA48: 7E0A0205
	v_ashrrev_i32_e32 v7, 31, v6                               // 00000000BA4C: 220E0C9F
	global_load_dword v1, v[2:3], off                          // 00000000BA50: DC508000 017F0002
	v_lshl_add_u64 v[4:5], v[6:7], 2, v[4:5]                   // 00000000BA58: D2080004 04110506
	s_and_b32 s0, s8, 3                                        // 00000000BA60: 86008308
	s_waitcnt vmcnt(0)                                         // 00000000BA64: BF8C0F70
	v_mov_b32_e32 v40, 0                                       // 00000000BA68: 7E500280
	v_mov_b32_e32 v41, 0                                       // 00000000BA6C: 7E520280
	v_mov_b32_e32 v42, 0                                       // 00000000BA70: 7E540280
	v_mov_b32_e32 v43, 0                                       // 00000000BA74: 7E560280
	s_set_gpr_idx_on s0, gpr_idx(DST)                          // 00000000BA78: BF110800
	v_mov_b32_e32 v40, v1                                      // 00000000BA7C: 7E500301
	s_set_gpr_idx_off                                          // 00000000BA80: BF9C0000
	v_mov_b32_e32 v0, v40                                      // 00000000BA84: 7E000328
	v_mov_b32_e32 v1, v41                                      // 00000000BA88: 7E020329
	v_mov_b32_e32 v2, v42                                      // 00000000BA8C: 7E04032A
	v_mov_b32_e32 v3, v43                                      // 00000000BA90: 7E06032B
	global_store_dwordx4 v[4:5], v[0:3], off                   // 00000000BA94: DC7C8000 007F0004
	s_endpgm                                                   // 00000000BA9C: BF810000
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

000000000000bb00 <sdwa_borrow>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000BB00: C00200C0 0000002C
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000BB08: C00A0100 00000000
	s_load_dwordx2 s[8:9], s[0:1], 0x10                        // 00000000BB10: C0060200 00000010
	s_waitcnt lgkmcnt(0)                                       // 00000000BB18: BF8CC07F
	s_and_b32 s0, s3, 0xffff                                   // 00000000BB1C: 8600FF03 0000FFFF
	s_mul_i32 s2, s2, s0                                       // 00000000BB24: 92020002
	v_add_u32_e32 v0, s2, v0                                   // 00000000BB28: 68000002
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000BB2C: 2202009F
	v_lshlrev_b64 v[2:3], 2, v[0:1]                            // 00000000BB30: D28F0002 00020082
	v_lshl_add_u64 v[4:5], s[6:7], 0, v[2:3]                   // 00000000BB38: D2080004 04090006
	v_lshl_add_u64 v[2:3], s[8:9], 0, v[2:3]                   // 00000000BB40: D2080002 04090008
	v_lshlrev_b32_e32 v0, 1, v0                                // 00000000BB48: 24000081
	global_load_dword v4, v[4:5], off                          // 00000000BB4C: DC508000 047F0004
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000BB54: 2202009F
	global_load_dword v5, v[2:3], off                          // 00000000BB58: DC508000 057F0002
	v_mov_b32_e32 v2, s4                                       // 00000000BB60: 7E040204
	v_mov_b32_e32 v3, s5                                       // 00000000BB64: 7E060205
	v_lshl_add_u64 v[0:1], v[0:1], 2, v[2:3]                   // 00000000BB68: D2080000 04090500
	s_waitcnt vmcnt(0)                                         // 00000000BB70: BF8C0F70
	v_sub_co_u32_sdwa v4, vcc, v4, v5 dst_sel:DWORD dst_unused:UNUSED_PAD src0_sel:BYTE_0 src1_sel:DWORD// 00000000BB74: 34080AF9 06000604
	v_cndmask_b32_e64 v5, 0, 1, vcc                            // 00000000BB7C: D1000005 01A90280
	global_store_dwordx2 v[0:1], v[4:5], off                   // 00000000BB84: DC748000 007F0400
	s_endpgm                                                   // 00000000BB8C: BF810000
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

000000000000bc00 <clocks>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000BC00: C00A0100 00000000
	s_load_dword s8, s[0:1], 0x18                              // 00000000BC08: C0020200 00000018
	v_lshlrev_b32_e32 v1, 2, v0                                // 00000000BC10: 24020082
	s_memtime s[0:1]                                           // 00000000BC14: C0900000 00000000
	s_memrealtime s[2:3]                                       // 00000000BC1C: C0940080 00000000
	s_waitcnt lgkmcnt(0)                                       // 00000000BC24: BF8CC07F
	global_load_dword v2, v1, s[6:7]                           // 00000000BC28: DC508000 02060001
	s_cmp_lt_i32 s8, 1                                         // 00000000BC30: BF048108
	s_cbranch_scc1 10                                          // 00000000BC34: BF85000A <clocks+0x60>
	s_mov_b32 s1, 0x19660d                                     // 00000000BC38: BE8100FF 0019660D
	s_waitcnt vmcnt(0)                                         // 00000000BC40: BF8C0F70
	v_mul_lo_u32 v1, v2, s1                                    // 00000000BC44: D2850001 00000302
	s_add_i32 s8, s8, -1                                       // 00000000BC4C: 8108C108
	s_cmp_eq_u32 s8, 0                                         // 00000000BC50: BF068008
	v_add_u32_e32 v2, 0x3c6ef35f, v1                           // 00000000BC54: 680402FF 3C6EF35F
	s_cbranch_scc0 65528                                       // 00000000BC5C: BF84FFF8 <clocks+0x40>
	s_memtime s[6:7]                                           // 00000000BC60: C0900180 00000000
	s_memrealtime s[8:9]                                       // 00000000BC68: C0940200 00000000
	v_cmp_eq_u32_e32 vcc, 0, v0                                // 00000000BC70: 7D940080
	s_and_saveexec_b64 s[10:11], vcc                           // 00000000BC74: BE8A206A
	s_cbranch_execz 9                                          // 00000000BC78: BF880009 <clocks+0xa0>
	s_waitcnt lgkmcnt(0)                                       // 00000000BC7C: BF8CC07F
	s_sub_i32 s1, s8, s2                                       // 00000000BC80: 81810208
	s_sub_i32 s0, s6, s0                                       // 00000000BC84: 81800006
	v_mov_b32_e32 v3, 0                                        // 00000000BC88: 7E060280
	v_mov_b32_e32 v0, s0                                       // 00000000BC8C: 7E000200
	v_mov_b32_e32 v1, s1                                       // 00000000BC90: 7E020201
	s_waitcnt vmcnt(0)                                         // 00000000BC94: BF8C0F70
	global_store_dwordx3 v3, v[0:2], s[4:5]                    // 00000000BC98: DC788000 00040003
	s_endpgm                                                   // 00000000BCA0: BF810000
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

000000000000bd00 <indexed_register_reads>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000BD00: C00200C0 0000002C
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000BD08: C00A0100 00000000
	s_load_dword s8, s[0:1], 0x18                              // 00000000BD10: C0020200 00000018
	s_waitcnt lgkmcnt(0)                                       // 00000000BD18: BF8CC07F
	s_and_b32 s0, s3, 0xffff                                   // 00000000BD1C: 8600FF03 0000FFFF
	s_mul_i32 s2, s2, s0                                       // 00000000BD24: 92020002
	v_add_u32_e32 v0, s2, v0                                   // 00000000BD28: 68000002
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000BD2C: 2202009F
	v_lshlrev_b64 v[0:1], 2, v[0:1]                            // 00000000BD30: D28F0000 00020082
	v_lshl_add_u64 v[2:3], s[6:7], 0, v[0:1]                   // 00000000BD38: D2080002 04010006
	global_load_dword v2, v[2:3], off                          // 00000000BD40: DC508000 027F0002
	v_lshl_add_u64 v[0:1], s[4:5], 0, v[0:1]                   // 00000000BD48: D2080000 04010004
	s_and_b32 s0, s8, 3                                        // 00000000BD50: 86008308
	s_waitcnt vmcnt(0)                                         // 00000000BD54: BF8C0F70
	v_mov_b32_e32 v40, v2                                      // 00000000BD58: 7E500302
	v_add_u32_e32 v41, 1, v2                                   // 00000000BD5C: 68520481
	v_add_u32_e32 v42, 2, v2                                   // 00000000BD60: 68540482
	v_add_u32_e32 v43, 3, v2                                   // 00000000BD64: 68560483
	s_set_gpr_idx_on s0, gpr_idx(SRC0)                         // 00000000BD68: BF110100
	v_mov_b32_e32 v2, v40                                      // 00000000BD6C: 7E040328
	s_set_gpr_idx_off                                          // 00000000BD70: BF9C0000
	global_store_dword v[0:1], v2, off                         // 00000000BD74: DC708000 007F0200
	s_endpgm                                                   // 00000000BD7C: BF810000
	s_nop 0                                                    // 00000000BD80: BF800000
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

000000000000be00 <fp8_conversions>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000BE00: C00200C0 0000002C
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000BE08: C00A0100 00000000
	s_load_dwordx2 s[8:9], s[0:1], 0x10                        // 00000000BE10: C0060200 00000010
	v_mov_b32_e32 v14, 2.0                                     // 00000000BE18: 7E1C02F4
	v_mov_b32_e32 v15, 4.0                                     // 00000000BE1C: 7E1E02F6
	s_waitcnt lgkmcnt(0)                                       // 00000000BE20: BF8CC07F
	s_and_b32 s0, s3, 0xffff                                   // 00000000BE24: 8600FF03 0000FFFF
	s_mul_i32 s2, s2, s0                                       // 00000000BE2C: 92020002
	v_add_u32_e32 v0, s2, v0                                   // 00000000BE30: 68000002
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000BE34: 2202009F
	v_lshlrev_b64 v[2:3], 2, v[0:1]                            // 00000000BE38: D28F0002 00020082
	v_lshl_add_u64 v[4:5], s[6:7], 0, v[2:3]                   // 00000000BE40: D2080004 04090006
	global_load_dword v12, v[4:5], off                         // 00000000BE48: DC508000 0C7F0004
	v_lshl_add_u64 v[2:3], s[8:9], 0, v[2:3]                   // 00000000BE50: D2080002 04090008
	global_load_dword v13, v[2:3], off                         // 00000000BE58: DC508000 0D7F0002
	v_mul_lo_u32 v0, v0, 10                                    // 00000000BE60: D2850000 00011500
	v_mov_b32_e32 v2, s4                                       // 00000000BE68: 7E040204
	v_mov_b32_e32 v3, s5                                       // 00000000BE6C: 7E060205
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000BE70: 2202009F
	s_mov_b32 s0, 0xffff0000                                   // 00000000BE74: BE8000FF FFFF0000
	v_lshl_add_u64 v[8:9], v[0:1], 2, v[2:3]                   // 00000000BE7C: D2080008 04090500
	s_waitcnt vmcnt(1)                                         // 00000000BE84: BF8C0F71
	v_lshrrev_b32_e32 v0, 16, v12                              // 00000000BE88: 20001890
	s_waitcnt vmcnt(0)                                         // 00000000BE8C: BF8C0F70
	v_and_or_b32 v16, v13, s0, v0                              // 00000000BE90: D2010010 0400010D
	v_mov_b32_e32 v4, 0x5a5a5a5a                               // 00000000BE98: 7E0802FF 5A5A5A5A
	v_cvt_pk_fp8_f32 v4, v12, v13 op_sel:[0,0,1]               // 00000000BEA0: D2A24004 00021B0C
	v_mov_b32_e32 v5, 0xa5a5a5a5                               // 00000000BEA8: 7E0A02FF A5A5A5A5
	v_cvt_pk_bf8_f32 v5, v12, v13                              // 00000000BEB0: D2A30005 00021B0C
	v_cvt_f32_fp8_sdwa v6, v12 src0_sel:BYTE_2                 // 00000000BEB8: 7E0CA8F9 0002060C
	v_cvt_f32_bf8_sdwa v7, v12 src0_sel:BYTE_3                 // 00000000BEC0: 7E0EAAF9 0003060C
	v_cvt_pk_f32_bf8_sdwa v[0:1], v12 src0_sel:WORD_1          // 00000000BEC8: 7E00AEF9 0005060C
	v_cvt_scalef32_pk_f16_fp8 v2, v12, v14 op_sel:[1,0,0]      // 00000000BED0: D2480802 00021D0C
	v_xnor_b32_e32 v3, v12, v13                                // 00000000BED8: 7A061B0C
	v_mov_b32_e32 v10, 0x5a5a5a5a                              // 00000000BEDC: 7E1402FF 5A5A5A5A
	v_cvt_scalef32_pk_fp8_f16 v10, v16, v15 op_sel:[0,0,1]     // 00000000BEE4: D240400A 00021F10
	v_mov_b32_e32 v11, 0xa5a5a5a5                              // 00000000BEEC: 7E1602FF A5A5A5A5
	v_cvt_scalef32_pk_bf8_bf16 v11, v16, v15                   // 00000000BEF4: D245000B 00021F10
	global_store_dwordx4 v[8:9], v[4:7], off                   // 00000000BEFC: DC7C8000 007F0408
	global_store_dwordx4 v[8:9], v[0:3], off offset:16         // 00000000BF04: DC7C8010 007F0008
	global_store_dwordx2 v[8:9], v[10:11], off offset:32       // 00000000BF0C: DC748020 007F0A08
	s_endpgm                                                   // 00000000BF14: BF810000
	s_nop 0                                                    // 00000000BF18: BF800000
	s_nop 0                                                    // 00000000BF1C: BF800000
	s_nop 0                                                    // 00000000BF20: BF800000
	s_nop 0                                                    // 00000000BF24: BF800000
	s_nop 0                                                    // 00000000BF28: BF800000
	s_nop 0                                                    // 00000000BF2C: BF800000
	s_nop 0                                                    // 00000000BF30: BF800000
	s_nop 0                                                    // 00000000BF34: BF800000
	s_nop 0                                                    // 00000000BF38: BF800000
	s_nop 0                                                    // 00000000BF3C: BF800000
	s_nop 0                                                    // 00000000BF40: BF800000
	s_nop 0                                                    // 00000000BF44: BF800000
	s_nop 0                                                    // 00000000BF48: BF800000
	s_nop 0                                                    // 00000000BF4C: BF800000
	s_nop 0                                                    // 00000000BF50: BF800000
	s_nop 0                                                    // 00000000BF54: BF800000
	s_nop 0                                                    // 00000000BF58: BF800000
	s_nop 0                                                    // 00000000BF5C: BF800000
	s_nop 0                                                    // 00000000BF60: BF800000
	s_nop 0                                                    // 00000000BF64: BF800000
	s_nop 0                                                    // 00000000BF68: BF800000
	s_nop 0                                                    // 00000000BF6C: BF800000
	s_nop 0                                                    // 00000000BF70: BF800000
	s_nop 0                                                    // 00000000BF74: BF800000
	s_nop 0                                                    // 00000000BF78: BF800000
	s_nop 0                                                    // 00000000BF7C: BF800000
	s_nop 0                                                    // 00000000BF80: BF800000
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

000000000000c000 <scalar_store>:
	v_cmp_gt_u32_e32 vcc, 64, v0                               // 00000000C000: 7D9800C0
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000C004: BE82206A
	s_cbranch_execz 12                                         // 00000000C008: BF88000C <scalar_store+0x3c>
	s_load_dwordx2 s[2:3], s[0:1], 0x0                         // 00000000C00C: C0060080 00000000
	s_load_dword s4, s[0:1], 0x18                              // 00000000C014: C0020100 00000018
	s_waitcnt lgkmcnt(0)                                       // 00000000C01C: BF8CC07F
	s_mov_b32 s20, s4                                          // 00000000C020: BE940004
	s_add_u32 s21, s4, 1                                       // 00000000C024: 80158104
	s_store_dwordx2 s[20:21], s[2:3], 0x0                      // 00000000C028: C0460501 00000000
	s_dcache_wb                                                // 00000000C030: C0840000 00000000
	s_waitcnt lgkmcnt(0)                                       // 00000000C038: BF8CC07F
	s_endpgm                                                   // 00000000C03C: BF810000
	s_nop 0                                                    // 00000000C040: BF800000
	s_nop 0                                                    // 00000000C044: BF800000
	s_nop 0                                                    // 00000000C048: BF800000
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

000000000000c100 <scalar_atomics>:
	s_load_dwordx2 s[2:3], s[0:1], 0x0                         // 00000000C100: C0060080 00000000
	v_cmp_eq_u32_e32 vcc, 0, v0                                // 00000000C108: 7D940080
	s_and_saveexec_b64 s[4:5], vcc                             // 00000000C10C: BE84206A
	s_cbranch_execz 7                                          // 00000000C110: BF880007 <scalar_atomics+0x30>
	s_load_dword s0, s[0:1], 0x18                              // 00000000C114: C0020000 00000018
	v_mov_b32_e32 v3, 0                                        // 00000000C11C: 7E060280
	s_waitcnt lgkmcnt(0)                                       // 00000000C120: BF8CC07F
	v_mov_b32_e32 v2, s0                                       // 00000000C124: 7E040200
	global_store_dwordx2 v3, v[2:3], s[2:3]                    // 00000000C128: DC748000 00020203
	s_or_b64 exec, exec, s[4:5]                                // 00000000C130: 87FE047E
	s_waitcnt lgkmcnt(0)                                       // 00000000C134: BF8CC07F
	s_barrier                                                  // 00000000C138: BF8A0000
	s_mov_b32 s20, 5                                           // 00000000C13C: BE940085
	s_atomic_dec s20, s[2:3], 0x0 glc                          // 00000000C140: C2330501 00000000
	s_mov_b32 s21, 3                                           // 00000000C148: BE950083
	s_atomic_add s21, s[2:3], 0x4                              // 00000000C14C: C20A0541 00000004
	s_waitcnt lgkmcnt(0)                                       // 00000000C154: BF8CC07F
	s_mov_b32 s0, s20                                          // 00000000C158: BE800014
	v_and_b32_e32 v1, 63, v0                                   // 00000000C15C: 260200BF
	v_cmp_eq_u32_e32 vcc, 0, v1                                // 00000000C160: 7D940280
	s_and_saveexec_b64 s[4:5], vcc                             // 00000000C164: BE84206A
	s_cbranch_execz 4                                          // 00000000C168: BF880004 <scalar_atomics+0x7c>
	v_lshrrev_b32_e32 v0, 4, v0                                // 00000000C16C: 20000084
	v_mov_b32_e32 v1, s0                                       // 00000000C170: 7E020200
	global_store_dword v0, v1, s[2:3] offset:8                 // 00000000C174: DC708008 00020100
	s_endpgm                                                   // 00000000C17C: BF810000
	s_nop 0                                                    // 00000000C180: BF800000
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

000000000000c200 <lds_half_reads>:
	s_load_dwordx4 s[0:3], s[0:1], 0x0                         // 00000000C200: C00A0000 00000000
	v_lshlrev_b32_e32 v1, 2, v0                                // 00000000C208: 24020082
	v_lshlrev_b32_e32 v7, 1, v0                                // 00000000C20C: 240E0081
	v_mov_b32_e32 v2, 0x11112222                               // 00000000C210: 7E0402FF 11112222
	v_mov_b32_e32 v3, 0x33334444                               // 00000000C218: 7E0602FF 33334444
	s_waitcnt lgkmcnt(0)                                       // 00000000C220: BF8CC07F
	global_load_dword v6, v1, s[2:3]                           // 00000000C224: DC508000 06020001
	v_mov_b32_e32 v4, 0x55556666                               // 00000000C22C: 7E0802FF 55556666
	v_mov_b32_e32 v5, 0x77778888                               // 00000000C234: 7E0A02FF 77778888
	v_mad_u32_u24 v8, v0, 3, 1                                 // 00000000C23C: D1C30008 02050700
	v_add_u32_e32 v10, v7, v0                                  // 00000000C244: 68140107
	v_lshlrev_b32_e32 v0, 4, v0                                // 00000000C248: 24000084
	v_add_u32_e32 v9, 2, v7                                    // 00000000C24C: 68120E82
	s_waitcnt vmcnt(0)                                         // 00000000C250: BF8C0F70
	ds_write_b32 v1, v6                                        // 00000000C254: D81A0000 00000601
	s_waitcnt lgkmcnt(0)                                       // 00000000C25C: BF8CC07F
	s_barrier                                                  // 00000000C260: BF8A0000
	ds_read_u16_d16_hi v2, v9                                  // 00000000C264: D8B60000 02000009
	ds_read_u8_d16 v3, v10                                     // 00000000C26C: D8AC0000 0300000A
	ds_read_i8_d16_hi v4, v8                                   // 00000000C274: D8B20000 04000008
	ds_read_u16_d16 v5, v7                                     // 00000000C27C: D8B40000 05000007
	s_waitcnt lgkmcnt(0)                                       // 00000000C284: BF8CC07F
	global_store_dwordx4 v0, v[2:5], s[0:1]                    // 00000000C288: DC7C8000 00000200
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

000000000000c300 <atomic_f64_minmax>:
	s_load_dwordx4 s[0:3], s[0:1], 0x0                         // 00000000C300: C00A0000 00000000
	v_cmp_eq_u32_e32 vcc, 0, v0                                // 00000000C308: 7D940080
	s_and_saveexec_b64 s[4:5], vcc                             // 00000000C30C: BE84206A
	s_cbranch_execz 11                                         // 00000000C310: BF88000B <atomic_f64_minmax+0x40>
	v_mov_b32_e32 v2, 0                                        // 00000000C314: 7E040280
	v_mov_b32_e32 v3, 0xfff00000                               // 00000000C318: 7E0602FF FFF00000
	v_mov_b32_e32 v5, 0x7ff00000                               // 00000000C320: 7E0A02FF 7FF00000
	v_mov_b32_e32 v4, v2                                       // 00000000C328: 7E080302
	s_waitcnt lgkmcnt(0)                                       // 00000000C32C: BF8CC07F
	global_store_dwordx4 v2, v[2:5], s[0:1]                    // 00000000C330: DC7C8000 00000202
	global_store_dwordx2 v2, v[2:3], s[0:1] offset:24          // 00000000C338: DC748018 00000202
	s_or_b64 exec, exec, s[4:5]                                // 00000000C340: 87FE047E
	v_lshlrev_b32_e32 v0, 3, v0                                // 00000000C344: 24000083
	buffer_wbl2 sc1                                            // 00000000C348: E0A08000 00000000
	s_waitcnt vmcnt(0) lgkmcnt(0)                              // 00000000C350: BF8C0070
	buffer_inv sc1                                             // 00000000C354: E0A48000 00000000
	s_barrier                                                  // 00000000C35C: BF8A0000
	global_load_dwordx2 v[0:1], v0, s[2:3]                     // 00000000C360: DC548000 00020000
	s_add_u32 s2, s0, 8                                        // 00000000C368: 80028800
	s_addc_u32 s3, s1, 0                                       // 00000000C36C: 82038001
	v_mov_b64_e32 v[4:5], s[2:3]                               // 00000000C370: 7E087002
	s_add_u32 s2, s0, 24                                       // 00000000C374: 80029800
	v_mov_b64_e32 v[2:3], s[0:1]                               // 00000000C378: 7E047000
	s_addc_u32 s3, s1, 0                                       // 00000000C37C: 82038001
	s_waitcnt vmcnt(0)                                         // 00000000C380: BF8C0F70
	global_atomic_max_f64 v[2:3], v[0:1], off                  // 00000000C384: DD448000 007F0002
	global_atomic_min_f64 v[4:5], v[0:1], off                  // 00000000C38C: DD408000 007F0004
	s_waitcnt vmcnt(0)                                         // 00000000C394: BF8C0F70
	v_mov_b64_e32 v[2:3], s[2:3]                               // 00000000C398: 7E047002
	global_atomic_max_f64 v[0:1], v[2:3], v[0:1], off sc0      // 00000000C39C: DD458000 007F0002
	s_waitcnt vmcnt(0)                                         // 00000000C3A4: BF8C0F70
	s_barrier                                                  // 00000000C3A8: BF8A0000
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000C3AC: BE82206A
	s_cbranch_execz 3                                          // 00000000C3B0: BF880003 <atomic_f64_minmax+0xc0>
	v_mov_b32_e32 v2, 0                                        // 00000000C3B4: 7E040280
	global_store_dwordx2 v2, v[0:1], s[0:1] offset:16          // 00000000C3B8: DC748010 00000002
	s_endpgm                                                   // 00000000C3C0: BF810000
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

000000000000c400 <hardware_registers>:
	s_load_dwordx2 s[0:1], s[0:1], 0x0                         // 00000000C400: C0060000 00000000
	s_getreg_b32 s2, hwreg(HW_REG_XCC_ID)                      // 00000000C408: B882F814
	s_getreg_b32 s3, hwreg(HW_REG_HW_ID, 0, 6)                 // 00000000C40C: B8832804
	v_lshlrev_b32_e32 v2, 3, v0                                // 00000000C410: 24040083
	v_mov_b32_e32 v0, s2                                       // 00000000C414: 7E000202
	v_mov_b32_e32 v1, s3                                       // 00000000C418: 7E020203
	s_waitcnt lgkmcnt(0)                                       // 00000000C41C: BF8CC07F
	global_store_dwordx2 v2, v[0:1], s[0:1]                    // 00000000C420: DC748000 00000002
	s_endpgm                                                   // 00000000C428: BF810000
	s_nop 0                                                    // 00000000C42C: BF800000
	s_nop 0                                                    // 00000000C430: BF800000
	s_nop 0                                                    // 00000000C434: BF800000
	s_nop 0                                                    // 00000000C438: BF800000
	s_nop 0                                                    // 00000000C43C: BF800000
	s_nop 0                                                    // 00000000C440: BF800000
	s_nop 0                                                    // 00000000C444: BF800000
	s_nop 0                                                    // 00000000C448: BF800000
	s_nop 0                                                    // 00000000C44C: BF800000
	s_nop 0                                                    // 00000000C450: BF800000
	s_nop 0                                                    // 00000000C454: BF800000
	s_nop 0                                                    // 00000000C458: BF800000
	s_nop 0                                                    // 00000000C45C: BF800000
	s_nop 0                                                    // 00000000C460: BF800000
	s_nop 0                                                    // 00000000C464: BF800000
	s_nop 0                                                    // 00000000C468: BF800000
	s_nop 0                                                    // 00000000C46C: BF800000
	s_nop 0                                                    // 00000000C470: BF800000
	s_nop 0                                                    // 00000000C474: BF800000
	s_nop 0                                                    // 00000000C478: BF800000
	s_nop 0                                                    // 00000000C47C: BF800000
	s_nop 0                                                    // 00000000C480: BF800000
	s_nop 0                                                    // 00000000C484: BF800000
	s_nop 0                                                    // 00000000C488: BF800000
	s_nop 0                                                    // 00000000C48C: BF800000
	s_nop 0                                                    // 00000000C490: BF800000
	s_nop 0                                                    // 00000000C494: BF800000
	s_nop 0                                                    // 00000000C498: BF800000
	s_nop 0                                                    // 00000000C49C: BF800000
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

000000000000c500 <swizzle>:
	s_load_dword s3, s[0:1], 0x2c                              // 00000000C500: C00200C0 0000002C
	s_load_dword s8, s[0:1], 0x18                              // 00000000C508: C0020200 00000018
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 00000000C510: C00A0100 00000000
	v_mov_b32_e32 v2, 0                                        // 00000000C518: 7E040280
	s_waitcnt lgkmcnt(0)                                       // 00000000C51C: BF8CC07F
	s_and_b32 s0, s3, 0xffff                                   // 00000000C520: 8600FF03 0000FFFF
	s_mul_i32 s2, s2, s0                                       // 00000000C528: 92020002
	v_add_u32_e32 v4, s2, v0                                   // 00000000C52C: 68080002
	v_cmp_gt_i32_e32 vcc, s8, v4                               // 00000000C530: 7D880808
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000C534: BE80206A
	s_cbranch_execz 7                                          // 00000000C538: BF880007 <swizzle+0x58>
	v_mov_b32_e32 v0, s6                                       // 00000000C53C: 7E000206
	v_mov_b32_e32 v1, s7                                       // 00000000C540: 7E020207
	v_ashrrev_i32_e32 v5, 31, v4                               // 00000000C544: 220A089F
	v_lshl_add_u64 v[0:1], v[4:5], 2, v[0:1]                   // 00000000C548: D2080000 04010504
	global_load_dword v2, v[0:1], off                          // 00000000C550: DC508000 027F0000
	s_or_b64 exec, exec, s[0:1]                                // 00000000C558: 87FE007E
	s_waitcnt vmcnt(0)                                         // 00000000C55C: BF8C0F70
	ds_swizzle_b32 v0, v2 offset:swizzle(BITMASK_PERM,"ppipi") // 00000000C560: D87A141F 00000002
	ds_swizzle_b32 v1, v2 offset:swizzle(BROADCAST,8,3)        // 00000000C568: D87A0078 01000002
	ds_swizzle_b32 v2, v2 offset:swizzle(QUAD_PERM,2,0,3,1)    // 00000000C570: D87A8072 02000002
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000C578: BE80206A
	s_cbranch_execz 10                                         // 00000000C57C: BF88000A <swizzle+0xa8>
	v_lshl_add_u32 v4, v4, 1, v4                               // 00000000C580: D1FD0004 04110304
	v_mov_b32_e32 v6, s4                                       // 00000000C588: 7E0C0204
	v_mov_b32_e32 v7, s5                                       // 00000000C58C: 7E0E0205
	v_ashrrev_i32_e32 v5, 31, v4                               // 00000000C590: 220A089F
	v_lshl_add_u64 v[4:5], v[4:5], 2, v[6:7]                   // 00000000C594: D2080004 04190504
	s_waitcnt lgkmcnt(0)                                       // 00000000C59C: BF8CC07F
	global_store_dwordx3 v[4:5], v[0:2], off                   // 00000000C5A0: DC788000 007F0004
	s_endpgm                                                   // 00000000C5A8: BF810000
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
	s_nop 0                                                    // 00000000C600: BF800000
	s_nop 0                                                    // 00000000C604: BF800000
	s_nop 0                                                    // 00000000C608: BF800000
	s_nop 0                                                    // 00000000C60C: BF800000
	s_nop 0                                                    // 00000000C610: BF800000
	s_nop 0                                                    // 00000000C614: BF800000
	s_nop 0                                                    // 00000000C618: BF800000
	s_nop 0                                                    // 00000000C61C: BF800000
	s_nop 0                                                    // 00000000C620: BF800000
	s_nop 0                                                    // 00000000C624: BF800000
	s_nop 0                                                    // 00000000C628: BF800000
	s_nop 0                                                    // 00000000C62C: BF800000
	s_nop 0                                                    // 00000000C630: BF800000
	s_nop 0                                                    // 00000000C634: BF800000
	s_nop 0                                                    // 00000000C638: BF800000
	s_nop 0                                                    // 00000000C63C: BF800000
	s_nop 0                                                    // 00000000C640: BF800000
	s_nop 0                                                    // 00000000C644: BF800000
	s_nop 0                                                    // 00000000C648: BF800000
	s_nop 0                                                    // 00000000C64C: BF800000
	s_nop 0                                                    // 00000000C650: BF800000
	s_nop 0                                                    // 00000000C654: BF800000
	s_nop 0                                                    // 00000000C658: BF800000
	s_nop 0                                                    // 00000000C65C: BF800000
	s_nop 0                                                    // 00000000C660: BF800000
	s_nop 0                                                    // 00000000C664: BF800000
	s_nop 0                                                    // 00000000C668: BF800000
	s_nop 0                                                    // 00000000C66C: BF800000
	s_nop 0                                                    // 00000000C670: BF800000
	s_nop 0                                                    // 00000000C674: BF800000
	s_nop 0                                                    // 00000000C678: BF800000
	s_nop 0                                                    // 00000000C67C: BF800000
	s_nop 0                                                    // 00000000C680: BF800000
	s_nop 0                                                    // 00000000C684: BF800000
	s_nop 0                                                    // 00000000C688: BF800000
	s_nop 0                                                    // 00000000C68C: BF800000
	s_nop 0                                                    // 00000000C690: BF800000
	s_nop 0                                                    // 00000000C694: BF800000
	s_nop 0                                                    // 00000000C698: BF800000
	s_nop 0                                                    // 00000000C69C: BF800000
	s_nop 0                                                    // 00000000C6A0: BF800000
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
	s_nop 0                                                    // 00000000C700: BF800000
	s_nop 0                                                    // 00000000C704: BF800000
	s_nop 0                                                    // 00000000C708: BF800000
	s_nop 0                                                    // 00000000C70C: BF800000
	s_nop 0                                                    // 00000000C710: BF800000
	s_nop 0                                                    // 00000000C714: BF800000
	s_nop 0                                                    // 00000000C718: BF800000
	s_nop 0                                                    // 00000000C71C: BF800000
	s_nop 0                                                    // 00000000C720: BF800000
	s_nop 0                                                    // 00000000C724: BF800000
	s_nop 0                                                    // 00000000C728: BF800000
	s_nop 0                                                    // 00000000C72C: BF800000
	s_nop 0                                                    // 00000000C730: BF800000
	s_nop 0                                                    // 00000000C734: BF800000
	s_nop 0                                                    // 00000000C738: BF800000
	s_nop 0                                                    // 00000000C73C: BF800000
	s_nop 0                                                    // 00000000C740: BF800000
	s_nop 0                                                    // 00000000C744: BF800000
	s_nop 0                                                    // 00000000C748: BF800000
	s_nop 0                                                    // 00000000C74C: BF800000
	s_nop 0                                                    // 00000000C750: BF800000
	s_nop 0                                                    // 00000000C754: BF800000
	s_nop 0                                                    // 00000000C758: BF800000
	s_nop 0                                                    // 00000000C75C: BF800000
	s_nop 0                                                    // 00000000C760: BF800000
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
	s_nop 0                                                    // 00000000C800: BF800000
	s_nop 0                                                    // 00000000C804: BF800000
	s_nop 0                                                    // 00000000C808: BF800000
	s_nop 0                                                    // 00000000C80C: BF800000
	s_nop 0                                                    // 00000000C810: BF800000
	s_nop 0                                                    // 00000000C814: BF800000
	s_nop 0                                                    // 00000000C818: BF800000
	s_nop 0                                                    // 00000000C81C: BF800000
	s_nop 0                                                    // 00000000C820: BF800000
	s_nop 0                                                    // 00000000C824: BF800000
	s_nop 0                                                    // 00000000C828: BF800000
	s_nop 0                                                    // 00000000C82C: BF800000
	s_nop 0                                                    // 00000000C830: BF800000
	s_nop 0                                                    // 00000000C834: BF800000
	s_nop 0                                                    // 00000000C838: BF800000
	s_nop 0                                                    // 00000000C83C: BF800000
	s_nop 0                                                    // 00000000C840: BF800000
	s_nop 0                                                    // 00000000C844: BF800000
	s_nop 0                                                    // 00000000C848: BF800000
	s_nop 0                                                    // 00000000C84C: BF800000
	s_nop 0                                                    // 00000000C850: BF800000
	s_nop 0                                                    // 00000000C854: BF800000
	s_nop 0                                                    // 00000000C858: BF800000
	s_nop 0                                                    // 00000000C85C: BF800000
	s_nop 0                                                    // 00000000C860: BF800000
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
	s_nop 0                                                    // 00000000C900: BF800000
	s_nop 0                                                    // 00000000C904: BF800000
	s_nop 0                                                    // 00000000C908: BF800000
	s_nop 0                                                    // 00000000C90C: BF800000
	s_nop 0                                                    // 00000000C910: BF800000
	s_nop 0                                                    // 00000000C914: BF800000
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
