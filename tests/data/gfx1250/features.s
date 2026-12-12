
/data/gfx1250/features.co:	file format elf64-amdgpu

Disassembly of section .text:

0000000000009a00 <shfl_down_sum>:
	s_clause 0x1                                               // 000000009A00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000009A04: F4000080 F800002C
	s_load_b32 s4, s[0:1], 0x18                                // 000000009A0C: F4000100 F8000018
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 000000009A14: 9303FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000009A1C: 8B058F72
	s_add_co_i32 s3, s3, 1                                     // 000000009A20: 81038103
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000009A24: B886199C
	s_mul_i32 s3, ttmp9, s3                                    // 000000009A28: 96030375
	v_mov_b32_e32 v2, 0                                        // 000000009A2C: 7E040280
	s_add_co_i32 s5, s5, s3                                    // 000000009A30: 81050305
	s_wait_kmcnt 0x0                                           // 000000009A34: BFC70000
	s_and_b32 s7, s2, 0xffff                                   // 000000009A38: 8B07FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000009A40: BF068006
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000009A44: F4004000 F8000000
	s_cselect_b32 s5, ttmp9, s5                                // 000000009A4C: 98050575
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000009A50: BF870099
	v_mad_u32 v1, s5, s7, v0                                   // 000000009A54: D6350001 04000E05
	v_cmp_gt_i32_e32 vcc_lo, s4, v1                            // 000000009A5C: 7C880204
	s_and_saveexec_b32 s4, vcc_lo                              // 000000009A60: BE84206A
	s_cbranch_execz 4                                          // 000000009A64: BFA50004 <shfl_down_sum+0x78>
	s_wait_kmcnt 0x0                                           // 000000009A68: BFC70000
	global_load_b32 v2, v1, s[2:3] scale_offset                // 000000009A6C: EE050002 00010002 00000001
	s_wait_xcnt 0x0                                            // 000000009A78: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 000000009A7C: 8C7E047E
	v_mbcnt_lo_u32_b32 v3, -1, 0                               // 000000009A80: D71F0003 000100C1
	s_wait_kmcnt 0x0                                           // 000000009A88: BFC70000
	s_mov_b32 s2, exec_lo                                      // 000000009A8C: BE82007E
	v_and_b32_e32 v0, 31, v0                                   // 000000009A90: 3600009F
	s_delay_alu instid0(VALU_DEP_2)                            // 000000009A94: BF870002
	v_lshl_or_b32 v4, v3, 2, 64                                // 000000009A98: D6560004 03010503
	v_cmp_gt_u32_e32 vcc_lo, 24, v3                            // 000000009AA0: 7C980698
	s_wait_loadcnt 0x0                                         // 000000009AA4: BFC00000
	ds_bpermute_b32 v4, v4, v2                                 // 000000009AA8: DACC0000 04000204
	v_cndmask_b32_e64 v5, 0, 8, vcc_lo                         // 000000009AB0: D5010005 01A91080
	v_cmp_gt_u32_e32 vcc_lo, 28, v3                            // 000000009AB8: 7C98069C
	s_delay_alu instid0(VALU_DEP_2)                            // 000000009ABC: BF870002
	v_add_lshl_u32 v5, v5, v3, 2                               // 000000009AC0: D6470005 020A0705
	s_wait_dscnt 0x0                                           // 000000009AC8: BFC60000
	v_add_nc_u32_e32 v2, v4, v2                                // 000000009ACC: 4A040504
	ds_bpermute_b32 v4, v5, v2                                 // 000000009AD0: DACC0000 04000205
	v_cndmask_b32_e64 v5, 0, 4, vcc_lo                         // 000000009AD8: D5010005 01A90880
	v_cmp_gt_u32_e32 vcc_lo, 30, v3                            // 000000009AE0: 7C98069E
	s_delay_alu instid0(VALU_DEP_2)                            // 000000009AE4: BF870002
	v_add_lshl_u32 v5, v5, v3, 2                               // 000000009AE8: D6470005 020A0705
	s_wait_dscnt 0x0                                           // 000000009AF0: BFC60000
	v_add_nc_u32_e32 v2, v4, v2                                // 000000009AF4: 4A040504
	ds_bpermute_b32 v4, v5, v2                                 // 000000009AF8: DACC0000 04000205
	v_cndmask_b32_e64 v5, 0, 2, vcc_lo                         // 000000009B00: D5010005 01A90480
	v_cmp_ne_u32_e32 vcc_lo, 31, v3                            // 000000009B08: 7C9A069F
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 000000009B0C: BF8700B2
	v_add_lshl_u32 v5, v5, v3, 2                               // 000000009B10: D6470005 020A0705
	v_add_co_ci_u32_e64 v3, null, 0, v3, vcc_lo                // 000000009B18: D5207C03 01AA0680
	s_wait_dscnt 0x0                                           // 000000009B20: BFC60000
	v_dual_lshlrev_b32 v3, 2, v3 :: v_dual_add_nc_u32 v2, v4, v2// 000000009B24: CF450082 00030104 02000203
	ds_bpermute_b32 v4, v5, v2                                 // 000000009B30: DACC0000 04000205
	s_wait_dscnt 0x0                                           // 000000009B38: BFC60000
	v_add_nc_u32_e32 v2, v4, v2                                // 000000009B3C: 4A040504
	ds_bpermute_b32 v3, v3, v2                                 // 000000009B40: DACC0000 03000203
	v_cmpx_eq_u32_e32 0, v0                                    // 000000009B48: 7D940080
	s_cbranch_execz 12                                         // 000000009B4C: BFA5000C <shfl_down_sum+0x180>
	v_ashrrev_i32_e32 v0, 31, v1                               // 000000009B50: 3400029F
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000009B54: BF8700A1
	v_lshrrev_b32_e32 v0, 27, v0                               // 000000009B58: 3200009B
	s_wait_dscnt 0x0                                           // 000000009B5C: BFC60000
	v_dual_add_nc_u32 v0, v1, v0 :: v_dual_add_nc_u32 v1, v3, v2// 000000009B60: CF410101 00000103 01000200
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009B6C: BF870001
	v_ashrrev_i32_e32 v0, 5, v0                                // 000000009B70: 34000085
	global_store_b32 v0, v1, s[0:1] scale_offset               // 000000009B74: EE068000 00810000 00000000
	s_endpgm                                                   // 000000009B80: BFB00000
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
	s_clause 0x1                                               // 000000009C00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000009C04: F4000080 F800002C
	s_load_b32 s8, s[0:1], 0x18                                // 000000009C0C: F4000200 F8000018
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 000000009C14: 9303FF72 0004000C
	s_and_b32 s4, ttmp6, 15                                    // 000000009C1C: 8B048F72
	s_add_co_i32 s3, s3, 1                                     // 000000009C20: 81038103
	s_getreg_b32 s5, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000009C24: B885199C
	s_mul_i32 s3, ttmp9, s3                                    // 000000009C28: 96030375
	v_mov_b32_e32 v1, 0                                        // 000000009C2C: 7E020280
	s_add_co_i32 s3, s4, s3                                    // 000000009C30: 81030304
	s_wait_kmcnt 0x0                                           // 000000009C34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000009C38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s5, 0                                         // 000000009C40: BF068005
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009C44: F4004100 F8000000
	s_wait_xcnt 0x0                                            // 000000009C4C: BFC50000
	s_cselect_b32 s0, ttmp9, s3                                // 000000009C50: 98000375
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000009C54: BF870099
	v_mad_u32 v0, s0, s2, v0                                   // 000000009C58: D6350000 04000400
	v_cmp_gt_i32_e32 vcc_lo, s8, v0                            // 000000009C60: 7C880008
	s_and_saveexec_b32 s0, vcc_lo                              // 000000009C64: BE80206A
	s_cbranch_execz 4                                          // 000000009C68: BFA50004 <shfl_xor_sum+0x7c>
	s_wait_kmcnt 0x0                                           // 000000009C6C: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000009C70: EE050006 00010001 00000000
	s_wait_xcnt 0x0                                            // 000000009C7C: BFC50000
	s_or_b32 exec_lo, exec_lo, s0                              // 000000009C80: 8C7E007E
	v_mbcnt_lo_u32_b32 v2, -1, 0                               // 000000009C84: D71F0002 000100C1
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000009C8C: BF8700A1
	v_xor_b32_e32 v4, 2, v2                                    // 000000009C90: 3A080482
	v_xor_b32_e32 v3, 1, v2                                    // 000000009C94: 3A060481
	v_cmp_gt_i32_e64 s0, 32, v3                                // 000000009C98: D4440000 000206A0
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_4)// 000000009CA0: BF870211
	v_cndmask_b32_e64 v3, v2, v3, s0                           // 000000009CA4: D5010003 00020702
	v_cmp_gt_i32_e64 s0, 32, v4                                // 000000009CAC: D4440000 000208A0
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000009CB4: BF870091
	v_cndmask_b32_e64 v4, v2, v4, s0                           // 000000009CB8: D5010004 00020902
	v_dual_lshlrev_b32 v4, 2, v4 :: v_dual_lshlrev_b32 v3, 2, v3// 000000009CC0: CF451082 00040082 03000304
	s_wait_loadcnt 0x0                                         // 000000009CCC: BFC00000
	ds_bpermute_b32 v3, v3, v1                                 // 000000009CD0: DACC0000 03000103
	s_wait_dscnt 0x0                                           // 000000009CD8: BFC60000
	v_add_nc_u32_e32 v1, v3, v1                                // 000000009CDC: 4A020303
	ds_bpermute_b32 v3, v4, v1                                 // 000000009CE0: DACC0000 03000104
	v_xor_b32_e32 v4, 4, v2                                    // 000000009CE8: 3A080484
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000009CEC: BF8700A1
	v_cmp_gt_i32_e64 s0, 32, v4                                // 000000009CF0: D4440000 000208A0
	s_wait_dscnt 0x0                                           // 000000009CF8: BFC60000
	v_dual_cndmask_b32 v4, v2, v4, s0 :: v_dual_add_nc_u32 v1, v3, v1// 000000009CFC: CF250102 00040103 01000104
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_3) | instid1(VALU_DEP_1)// 000000009D08: BF8700C1
	v_lshlrev_b32_e32 v4, 2, v4                                // 000000009D0C: 30080882
	ds_bpermute_b32 v3, v4, v1                                 // 000000009D10: DACC0000 03000104
	s_wait_dscnt 0x0                                           // 000000009D18: BFC60000
	v_dual_add_nc_u32 v1, v3, v1 :: v_dual_bitop2_b32 v4, 8, v2 bitop3:0x14// 000000009D1C: CF412103 00010088 04140201
	v_cmp_gt_i32_e64 s0, 32, v4                                // 000000009D28: D4440000 000208A0
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000009D30: BF870091
	v_cndmask_b32_e64 v4, v2, v4, s0                           // 000000009D34: D5010004 00020902
	v_lshlrev_b32_e32 v4, 2, v4                                // 000000009D3C: 30080882
	ds_bpermute_b32 v3, v4, v1                                 // 000000009D40: DACC0000 03000104
	v_xor_b32_e32 v4, 16, v2                                   // 000000009D48: 3A080490
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000009D4C: BF870091
	v_cmp_gt_i32_e64 s0, 32, v4                                // 000000009D50: D4440000 000208A0
	v_cndmask_b32_e64 v2, v2, v4, s0                           // 000000009D58: D5010002 00020902
	s_wait_dscnt 0x0                                           // 000000009D60: BFC60000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009D64: BF870001
	v_dual_lshlrev_b32 v2, 2, v2 :: v_dual_add_nc_u32 v1, v3, v1// 000000009D68: CF450082 00020103 01000102
	ds_bpermute_b32 v2, v2, v1                                 // 000000009D74: DACC0000 02000102
	s_and_saveexec_b32 s0, vcc_lo                              // 000000009D7C: BE80206A
	s_cbranch_execz 6                                          // 000000009D80: BFA50006 <shfl_xor_sum+0x19c>
	s_wait_dscnt 0x0                                           // 000000009D84: BFC60000
	v_add_nc_u32_e32 v1, v2, v1                                // 000000009D88: 4A020302
	s_wait_kmcnt 0x0                                           // 000000009D8C: BFC70000
	global_store_b32 v0, v1, s[4:5] scale_offset               // 000000009D90: EE068004 00810000 00000000
	s_endpgm                                                   // 000000009D9C: BFB00000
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
	s_clause 0x1                                               // 000000009E00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000009E04: F4000080 F800002C
	s_load_b32 s4, s[0:1], 0x18                                // 000000009E0C: F4000100 F8000018
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 000000009E14: 9303FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000009E1C: 8B058F72
	s_add_co_i32 s3, s3, 1                                     // 000000009E20: 81038103
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000009E24: B886199C
	s_mul_i32 s3, ttmp9, s3                                    // 000000009E28: 96030375
	v_mov_b32_e32 v2, 0                                        // 000000009E2C: 7E040280
	s_add_co_i32 s5, s5, s3                                    // 000000009E30: 81050305
	s_wait_kmcnt 0x0                                           // 000000009E34: BFC70000
	s_and_b32 s7, s2, 0xffff                                   // 000000009E38: 8B07FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000009E40: BF068006
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000009E44: F4004000 F8000000
	s_cselect_b32 s5, ttmp9, s5                                // 000000009E4C: 98050575
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000009E50: BF870099
	v_mad_u32 v1, s5, s7, v0                                   // 000000009E54: D6350001 04000E05
	v_cmp_gt_i32_e32 vcc_lo, s4, v1                            // 000000009E5C: 7C880204
	s_and_saveexec_b32 s4, vcc_lo                              // 000000009E60: BE84206A
	s_cbranch_execz 4                                          // 000000009E64: BFA50004 <shfl_index+0x78>
	s_wait_kmcnt 0x0                                           // 000000009E68: BFC70000
	global_load_b32 v2, v1, s[2:3] scale_offset                // 000000009E6C: EE050002 00010002 00000001
	s_wait_xcnt 0x0                                            // 000000009E78: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 000000009E7C: 8C7E047E
	v_mad_u32_u24 v0, v0, 7, 3                                 // 000000009E80: D60B0000 020D0F00
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000009E88: BF870091
	v_and_b32_e32 v0, 31, v0                                   // 000000009E8C: 3600009F
	v_lshlrev_b32_e32 v0, 2, v0                                // 000000009E90: 30000082
	s_wait_loadcnt 0x0                                         // 000000009E94: BFC00000
	ds_bpermute_b32 v0, v0, v2                                 // 000000009E98: DACC0000 00000200
	s_wait_kmcnt 0x0                                           // 000000009EA0: BFC70000
	s_and_saveexec_b32 s2, vcc_lo                              // 000000009EA4: BE82206A
	s_cbranch_execz 4                                          // 000000009EA8: BFA50004 <shfl_index+0xbc>
	s_wait_dscnt 0x0                                           // 000000009EAC: BFC60000
	global_store_b32 v1, v0, s[0:1] scale_offset               // 000000009EB0: EE068000 00010000 00000001
	s_endpgm                                                   // 000000009EBC: BFB00000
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
	s_clause 0x2                                               // 000000009F00: BF850002
	s_load_b32 s2, s[0:1], 0x2c                                // 000000009F04: F4000080 F800002C
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009F0C: F4004100 F8000000
	s_load_b32 s3, s[0:1], 0x18                                // 000000009F14: F40000C0 F8000018
	s_wait_xcnt 0x0                                            // 000000009F1C: BFC50000
	s_bfe_u32 s0, ttmp6, 0x4000c                               // 000000009F20: 9300FF72 0004000C
	s_and_b32 s1, ttmp6, 15                                    // 000000009F28: 8B018F72
	s_add_co_i32 s0, s0, 1                                     // 000000009F2C: 81008100
	s_getreg_b32 s8, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000009F30: B888199C
	s_mul_i32 s0, ttmp9, s0                                    // 000000009F34: 96000075
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000009F38: BF8704D9
	s_add_co_i32 s1, s1, s0                                    // 000000009F3C: 81010001
	s_wait_kmcnt 0x0                                           // 000000009F40: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000009F44: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s8, 0                                         // 000000009F4C: BF068008
	s_cselect_b32 s0, ttmp9, s1                                // 000000009F50: 98000175
	v_mad_u32 v1, s0, s2, v0                                   // 000000009F54: D6350001 04000400
	s_mov_b32 s0, 0                                            // 000000009F5C: BE800080
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009F60: BF870001
	v_cmp_gt_i32_e32 vcc_lo, s3, v1                            // 000000009F64: 7C880203
	s_and_saveexec_b32 s1, vcc_lo                              // 000000009F68: BE81206A
	s_cbranch_execz 9                                          // 000000009F6C: BFA50009 <ballot_count+0x94>
	global_load_b32 v2, v1, s[6:7] scale_offset                // 000000009F70: EE050006 00010002 00000001
	s_wait_loadcnt 0x0                                         // 000000009F7C: BFC00000
	v_and_b32_e32 v2, 1, v2                                    // 000000009F80: 36040481
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009F84: BF870001
	v_cmp_eq_u32_e64 s0, 1, v2                                 // 000000009F88: D44A0000 00020481
	s_and_b32 s0, s0, exec_lo                                  // 000000009F90: 8B007E00
	s_or_b32 exec_lo, exec_lo, s1                              // 000000009F94: 8C7E017E
	v_cndmask_b32_e64 v2, 0, 1, s0                             // 000000009F98: D5010002 00010280
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009FA0: BF870001
	v_cmp_ne_u32_e64 s0, 0, v2                                 // 000000009FA4: D44D0000 00020480
	s_and_saveexec_b32 s1, vcc_lo                              // 000000009FAC: BE81206A
	s_cbranch_execz 13                                         // 000000009FB0: BFA5000D <ballot_count+0xe8>
	v_and_b32_e32 v0, 31, v0                                   // 000000009FB4: 3600009F
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000009FB8: BF8700A1
	v_bfe_u32 v0, s0, 0, v0                                    // 000000009FBC: D6100000 04010000
	s_bcnt1_i32_b32 s0, s0                                     // 000000009FC4: BE801800
	v_bcnt_u32_b32 v0, v0, 0                                   // 000000009FC8: D71E0000 00010100
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009FD0: BF870001
	v_lshl_or_b32 v0, s0, 16, v0                               // 000000009FD4: D6560000 04012000
	global_store_b32 v1, v0, s[4:5] scale_offset               // 000000009FDC: EE068004 00010000 00000001
	s_endpgm                                                   // 000000009FE8: BFB00000
	s_nop 0                                                    // 000000009FEC: BF800000
	s_nop 0                                                    // 000000009FF0: BF800000
	s_nop 0                                                    // 000000009FF4: BF800000
	s_nop 0                                                    // 000000009FF8: BF800000
	s_nop 0                                                    // 000000009FFC: BF800000

000000000000a000 <packed_f32>:
	s_clause 0x1                                               // 00000000A000: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000000A004: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000000A00C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000000A014: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000000A01C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000000A020: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000A024: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000000A028: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000000A02C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000000A030: 81050405
	s_wait_kmcnt 0x0                                           // 00000000A034: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000000A038: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000000A040: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000000A044: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000000A048: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000000A04C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 1                               // 00000000A050: D6470000 02060004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A058: BF870091
	v_or_b32_e32 v1, 1, v0                                     // 00000000A05C: 38020081
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000000A060: D4C4007E 00020203
	s_cbranch_execz 27                                         // 00000000A068: BFA5001B <packed_f32+0xd8>
	s_clause 0x1                                               // 00000000A06C: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000A070: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000A078: F4002080 F8000010
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000A080: 3402009F
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000A084: BF8700A1
	v_lshlrev_b64_e32 v[0:1], 2, v[0:1]                        // 00000000A088: 3E000082
	s_wait_kmcnt 0x0                                           // 00000000A08C: BFC70000
	v_add_nc_u64_e32 v[2:3], s[6:7], v[0:1]                    // 00000000A090: 50040006
	v_add_nc_u64_e32 v[4:5], s[2:3], v[0:1]                    // 00000000A094: 50080002
	v_add_nc_u64_e32 v[0:1], s[4:5], v[0:1]                    // 00000000A098: 50000004
	global_load_b64 v[6:7], v[2:3], off                        // 00000000A09C: EE05407C 00000006 00000002
	global_load_b64 v[8:9], v[4:5], off                        // 00000000A0A8: EE05407C 00000008 00000004
	s_wait_loadcnt 0x0                                         // 00000000A0B4: BFC00000
	v_pk_fma_f32 v[2:3], v[6:7], v[8:9], v[6:7]                // 00000000A0B8: CC1F4002 1C1A1106
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A0C0: BF870001
	v_pk_add_f32 v[2:3], v[8:9], v[2:3]                        // 00000000A0C4: CC294002 18020508
	global_store_b64 v[0:1], v[2:3], off                       // 00000000A0CC: EE06C07C 01000000 00000000
	s_endpgm                                                   // 00000000A0D8: BFB00000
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
	s_clause 0x1                                               // 00000000A100: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000000A104: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000000A10C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000000A114: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000000A11C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000000A120: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000A124: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000000A128: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000000A12C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000000A130: 81050405
	s_wait_kmcnt 0x0                                           // 00000000A134: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000000A138: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000000A140: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000000A144: 98040575
	v_mad_u32 v0, s4, s2, v0                                   // 00000000A148: D6350000 04000404
	s_mov_b32 s2, exec_lo                                      // 00000000A150: BE82007E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A154: BF870001
	v_cmpx_gt_i32_e64 s3, v0                                   // 00000000A158: D4C4007E 00020003
	s_cbranch_execz 80                                         // 00000000A160: BFA50050 <divide+0x1a4>
	s_clause 0x1                                               // 00000000A164: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000A168: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000A170: F4002080 F8000010
	s_wait_kmcnt 0x0                                           // 00000000A178: BFC70000
	s_clause 0x1                                               // 00000000A17C: BF850001
	global_load_b32 v2, v0, s[6:7] scale_offset                // 00000000A180: EE050006 00010002 00000000
	global_load_b32 v3, v0, s[2:3] scale_offset                // 00000000A18C: EE050002 00010003 00000000
	s_wait_loadcnt 0x1                                         // 00000000A198: BFC00001
	v_mul_f32_e64 v4, 0x4f800000, |v2|                         // 00000000A19C: D5080204 000204FF 4F800000
	s_wait_loadcnt 0x0                                         // 00000000A1A8: BFC00000
	v_div_scale_f32 v1, null, v3, v3, v2                       // 00000000A1AC: D6FC7C01 040A0703
	v_cmp_gt_f32_e64 s0, 0xf800000, |v2|                       // 00000000A1B4: D4140200 000204FF 0F800000
	v_div_scale_f32 v8, vcc_lo, v2, v3, v2                     // 00000000A1C0: D6FC6A08 040A0702
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000A1C8: BF870113
	v_rcp_f32_e32 v5, v1                                       // 00000000A1CC: 7E0A5501
	v_cndmask_b32_e64 v4, |v2|, v4, s0                         // 00000000A1D0: D5010104 00020902
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(TRANS32_DEP_2)// 00000000A1D8: BF870311
	v_sqrt_f32_e32 v6, v4                                      // 00000000A1DC: 7E0C6704
	v_fma_f32 v7, -v1, v5, 1.0                                 // 00000000A1E0: D6130007 23CA0B01
	s_delay_alu instid0(TRANS32_DEP_1) | instid1(VALU_DEP_1)   // 00000000A1E8: BF870085
	v_dual_fmac_f32 v5, v7, v5 :: v_dual_add_nc_u32 v7, -1, v6 // 00000000A1EC: CF010107 000500C1 07000605
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A1F8: BF870091
	v_dual_mul_f32 v10, v8, v5 :: v_dual_add_nc_u32 v9, 1, v6  // 00000000A1FC: C8E00B08 0A080C81
	v_dual_fma_f32 v11, -v7, v6, v4 :: v_dual_fma_f32 v12, -v9, v6, v4// 00000000A204: CF4D3107 04061309 0C04060B
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A210: BF870091
	v_cmp_ge_f32_e64 s1, 0, v11                                // 00000000A214: D4160001 00021680
	v_dual_fma_f32 v13, -v1, v10, v8 :: v_dual_cndmask_b32 v6, v6, v7, s1// 00000000A21C: CF4C9101 080A0306 0601070D
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000A228: BF870113
	v_cmp_lt_f32_e64 s1, 0, v12                                // 00000000A22C: D4110001 00021880
	v_dual_lshlrev_b32 v0, 1, v0 :: v_dual_fmac_f32 v10, v13, v5// 00000000A234: CF440081 0000010D 0A000500
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A240: BF870091
	v_dual_cndmask_b32 v6, v6, v9, s1 :: v_dual_fma_f32 v7, -v1, v10, v8// 00000000A244: CF253106 01091101 07080A06
	v_dual_mul_f32 v8, 0x37800000, v6 :: v_dual_ashrrev_i32 v1, 31, v0// 00000000A250: C8EC0CFF 0800009F 37800000
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_3)// 00000000A25C: BF8701A2
	v_div_fmas_f32 v5, v7, v5, v10                             // 00000000A260: D6370005 042A0B07
	v_cmp_class_f32_e64 vcc_lo, v4, 0x260                      // 00000000A268: D47E006A 0001FF04 00000260
	v_lshl_add_u64 v[0:1], v[0:1], 2, s[4:5]                   // 00000000A274: D6520000 00110500
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000A27C: BF870214
	v_cndmask_b32_e64 v6, v6, v8, s0                           // 00000000A280: D5010006 00021106
	v_div_fixup_f32 v2, v5, v3, v2                             // 00000000A288: D6270002 040A0705
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000A290: BF870002
	v_cndmask_b32_e32 v3, v6, v4, vcc_lo                       // 00000000A294: 02060906
	global_store_b64 v[0:1], v[2:3], off                       // 00000000A298: EE06C07C 01000000 00000000
	s_endpgm                                                   // 00000000A2A4: BFB00000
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
	s_clause 0x1                                               // 00000000A300: BF850001
	s_load_b32 s4, s[0:1], 0x2c                                // 00000000A304: F4000100 F800002C
	s_load_b32 s2, s[0:1], 0x18                                // 00000000A30C: F4000080 F8000018
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 00000000A314: 9303FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000000A31C: 8B058F72
	s_add_co_i32 s3, s3, 1                                     // 00000000A320: 81038103
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000A324: B886199C
	s_mul_i32 s3, ttmp9, s3                                    // 00000000A328: 96030375
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000000A32C: BF8704D9
	s_add_co_i32 s5, s5, s3                                    // 00000000A330: 81050305
	s_cmp_eq_u32 s6, 0                                         // 00000000A334: BF068006
	s_cselect_b32 s3, ttmp9, s5                                // 00000000A338: 98030575
	s_wait_kmcnt 0x0                                           // 00000000A33C: BFC70000
	s_and_b32 s4, s4, 0xffff                                   // 00000000A340: 8B04FF04 0000FFFF
	v_mad_u32 v0, s3, s4, v0                                   // 00000000A348: D6350000 04000803
	s_mov_b32 s4, exec_lo                                      // 00000000A350: BE84007E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A354: BF870001
	v_cmpx_gt_i32_e64 s2, v0                                   // 00000000A358: D4C4007E 00020002
	s_cbranch_execz 20                                         // 00000000A360: BFA50014 <count_zeros+0xb4>
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000A364: F4004100 F8000000
	s_add_co_i32 s2, s2, s3                                    // 00000000A36C: 81020302
	s_wait_xcnt 0x0                                            // 00000000A370: BFC50000
	s_clz_i32_u32 s0, s2                                       // 00000000A374: BE800A02
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(VALU_DEP_1)// 00000000A378: BF8700D9
	s_min_u32 s0, s0, 32                                       // 00000000A37C: 8980A000
	s_wait_kmcnt 0x0                                           // 00000000A380: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 00000000A384: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 00000000A390: BFC00000
	v_clz_i32_u32_e32 v1, v1                                   // 00000000A394: 7E027301
	v_min_u32_e32 v1, 32, v1                                   // 00000000A398: 260202A0
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A39C: BF870001
	v_lshl_or_b32 v1, v1, 8, s0                                // 00000000A3A0: D6560001 00011101
	global_store_b32 v0, v1, s[4:5] scale_offset               // 00000000A3A8: EE068004 00810000 00000000
	s_endpgm                                                   // 00000000A3B4: BFB00000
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
	s_clause 0x1                                               // 00000000A400: BF850001
	s_load_b32 s5, s[0:1], 0x2c                                // 00000000A404: F4000140 F800002C
	s_load_b32 s6, s[0:1], 0x18                                // 00000000A40C: F4000180 F8000018
	s_bfe_u32 s2, ttmp6, 0x4000c                               // 00000000A414: 9302FF72 0004000C
	s_and_b32 s3, ttmp6, 15                                    // 00000000A41C: 8B038F72
	s_add_co_i32 s2, s2, 1                                     // 00000000A420: 81028102
	s_getreg_b32 s4, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000A424: B884199C
	s_mul_i32 s2, ttmp9, s2                                    // 00000000A428: 96020275
	v_mov_b32_e32 v1, 0                                        // 00000000A42C: 7E020280
	s_add_co_i32 s7, s3, s2                                    // 00000000A430: 81070203
	s_cmp_eq_u32 s4, 0                                         // 00000000A434: BF068004
	s_wait_xcnt 0x0                                            // 00000000A438: BFC50000
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000000A43C: F4004000 F8000000
	s_cselect_b32 s4, ttmp9, s7                                // 00000000A444: 98040775
	s_wait_kmcnt 0x0                                           // 00000000A448: BFC70000
	s_and_b32 s5, s5, 0xffff                                   // 00000000A44C: 8B05FF05 0000FFFF
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A454: BF870099
	v_mad_u32 v2, s4, s5, v0                                   // 00000000A458: D6350002 04000A04
	v_cmp_gt_i32_e32 vcc_lo, s6, v2                            // 00000000A460: 7C880406
	s_and_saveexec_b32 s6, vcc_lo                              // 00000000A464: BE86206A
	s_cbranch_execz 3                                          // 00000000A468: BFA50003 <block_sum+0x78>
	global_load_b32 v1, v2, s[2:3] scale_offset                // 00000000A46C: EE050002 00010001 00000002
	s_wait_xcnt 0x0                                            // 00000000A478: BFC50000
	s_or_b32 exec_lo, exec_lo, s6                              // 00000000A47C: 8C7E067E
	v_mbcnt_lo_u32_b32 v2, -1, 0                               // 00000000A480: D71F0002 000100C1
	s_mov_b32 s2, exec_lo                                      // 00000000A488: BE82007E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A48C: BF870001
	v_lshl_or_b32 v3, v2, 2, 64                                // 00000000A490: D6560003 03010502
	v_cmp_gt_u32_e32 vcc_lo, 24, v2                            // 00000000A498: 7C980498
	s_wait_loadcnt 0x0                                         // 00000000A49C: BFC00000
	ds_bpermute_b32 v3, v3, v1                                 // 00000000A4A0: DACC0000 03000103
	v_cndmask_b32_e64 v4, 0, 8, vcc_lo                         // 00000000A4A8: D5010004 01A91080
	v_cmp_gt_u32_e32 vcc_lo, 28, v2                            // 00000000A4B0: 7C98049C
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000A4B4: BF870002
	v_add_lshl_u32 v4, v4, v2, 2                               // 00000000A4B8: D6470004 020A0504
	s_wait_dscnt 0x0                                           // 00000000A4C0: BFC60000
	v_add_nc_u32_e32 v1, v3, v1                                // 00000000A4C4: 4A020303
	ds_bpermute_b32 v3, v4, v1                                 // 00000000A4C8: DACC0000 03000104
	v_cndmask_b32_e64 v4, 0, 4, vcc_lo                         // 00000000A4D0: D5010004 01A90880
	v_cmp_gt_u32_e32 vcc_lo, 30, v2                            // 00000000A4D8: 7C98049E
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000A4DC: BF870002
	v_add_lshl_u32 v4, v4, v2, 2                               // 00000000A4E0: D6470004 020A0504
	s_wait_dscnt 0x0                                           // 00000000A4E8: BFC60000
	v_add_nc_u32_e32 v1, v3, v1                                // 00000000A4EC: 4A020303
	ds_bpermute_b32 v3, v4, v1                                 // 00000000A4F0: DACC0000 03000104
	v_cndmask_b32_e64 v4, 0, 2, vcc_lo                         // 00000000A4F8: D5010004 01A90480
	v_cmp_ne_u32_e32 vcc_lo, 31, v2                            // 00000000A500: 7C9A049F
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 00000000A504: BF8700B2
	v_add_lshl_u32 v4, v4, v2, 2                               // 00000000A508: D6470004 020A0504
	v_add_co_ci_u32_e64 v2, null, 0, v2, vcc_lo                // 00000000A510: D5207C02 01AA0480
	s_wait_dscnt 0x0                                           // 00000000A518: BFC60000
	v_dual_lshlrev_b32 v2, 2, v2 :: v_dual_add_nc_u32 v1, v3, v1// 00000000A51C: CF450082 00020103 01000102
	ds_bpermute_b32 v3, v4, v1                                 // 00000000A528: DACC0000 03000104
	s_wait_dscnt 0x0                                           // 00000000A530: BFC60000
	v_dual_add_nc_u32 v1, v3, v1 :: v_dual_bitop2_b32 v3, 31, v0 bitop3:0x40// 00000000A534: CF412103 0001009F 03400001
	ds_bpermute_b32 v2, v2, v1                                 // 00000000A540: DACC0000 02000102
	v_cmpx_eq_u32_e32 0, v3                                    // 00000000A548: 7D940680
	s_cbranch_execz 6                                          // 00000000A54C: BFA50006 <block_sum+0x168>
	s_wait_dscnt 0x0                                           // 00000000A550: BFC60000
	v_dual_add_nc_u32 v1, v2, v1 :: v_dual_lshrrev_b32 v2, 3, v0// 00000000A554: CF415102 00010083 02000001
	ds_store_b32 v2, v1                                        // 00000000A560: D8340000 00000102
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000A568: 8C7E027E
	s_wait_dscnt 0x0                                           // 00000000A56C: BFC60000
	s_barrier_signal -1                                        // 00000000A570: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000A574: BF94FFFF
	s_mov_b32 s2, exec_lo                                      // 00000000A578: BE82007E
	v_cmpx_eq_u32_e32 0, v0                                    // 00000000A57C: 7D940080
	s_cbranch_execz 166                                        // 00000000A580: BFA500A6 <block_sum+0x41c>
	s_cmp_eq_u32 s5, 0                                         // 00000000A584: BF068005
	s_cbranch_scc1 109                                         // 00000000A588: BFA2006D <block_sum+0x340>
	s_add_co_i32 s2, s5, 31                                    // 00000000A58C: 81029F05
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000A590: BF870009
	s_lshr_b32 s2, s2, 5                                       // 00000000A594: 85028502
	s_cmp_lt_u32 s5, 0x61                                      // 00000000A598: BF0AFF05 00000061
	s_cbranch_scc1 105                                         // 00000000A5A0: BFA20069 <block_sum+0x348>
	s_add_co_i32 s5, s2, -4                                    // 00000000A5A4: 8105C402
	v_mov_b64_e32 v[0:1], 0                                    // 00000000A5A8: 7E003A80
	v_mov_b64_e32 v[2:3], 0                                    // 00000000A5AC: 7E043A80
	s_lshr_b32 s3, s5, 2                                       // 00000000A5B0: 85038205
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000A5B4: BF870009
	s_add_co_i32 s3, s3, 1                                     // 00000000A5B8: 81038103
	s_cmp_lt_u32 s5, 28                                        // 00000000A5BC: BF0A9C05
	s_cbranch_scc1 101                                         // 00000000A5C0: BFA20065 <block_sum+0x358>
	v_dual_mov_b32 v1, 0 :: v_dual_mov_b32 v0, 0               // 00000000A5C4: CA100080 01000080
	v_dual_mov_b32 v3, 0 :: v_dual_mov_b32 v2, 0               // 00000000A5CC: CA100080 03020080
	s_and_b32 s6, s3, 0x7ffffff8                               // 00000000A5D4: 8B06FF03 7FFFFFF8
	s_mov_b32 s7, 0                                            // 00000000A5DC: BE870080
	s_mov_b32 s5, 0                                            // 00000000A5E0: BE850080
	v_mov_b32_e32 v24, s7                                      // 00000000A5E4: 7E300207
	s_add_co_i32 s6, s6, -8                                    // 00000000A5E8: 8106C806
	s_add_co_i32 s5, s5, 32                                    // 00000000A5EC: 8105A005
	s_addk_co_i32 s7, 0x80                                     // 00000000A5F0: B7870080
	s_cmp_lg_u32 s6, 0                                         // 00000000A5F4: BF078006
	ds_load_b128 v[4:7], v24                                   // 00000000A5F8: DBFC0000 04000018
	ds_load_b128 v[8:11], v24 offset:16                        // 00000000A600: DBFC0010 08000018
	ds_load_b128 v[12:15], v24 offset:32                       // 00000000A608: DBFC0020 0C000018
	ds_load_b128 v[16:19], v24 offset:48                       // 00000000A610: DBFC0030 10000018
	ds_load_b128 v[20:23], v24 offset:64                       // 00000000A618: DBFC0040 14000018
	s_wait_dscnt 0x4                                           // 00000000A620: BFC60004
	v_dual_add_nc_u32 v5, v5, v1 :: v_dual_add_nc_u32 v4, v4, v0// 00000000A624: CF410105 00010104 04000005
	v_dual_add_nc_u32 v7, v7, v3 :: v_dual_add_nc_u32 v6, v6, v2// 00000000A630: CF410107 00030106 06000207
	ds_load_b128 v[0:3], v24 offset:80                         // 00000000A63C: DBFC0050 00000018
	s_wait_dscnt 0x4                                           // 00000000A644: BFC60004
	v_dual_add_nc_u32 v9, v9, v5 :: v_dual_add_nc_u32 v8, v8, v4// 00000000A648: CF410109 00050108 08000409
	v_dual_add_nc_u32 v11, v11, v7 :: v_dual_add_nc_u32 v10, v10, v6// 00000000A654: CF41010B 0007010A 0A00060B
	ds_load_b128 v[4:7], v24 offset:96                         // 00000000A660: DBFC0060 04000018
	s_wait_dscnt 0x4                                           // 00000000A668: BFC60004
	v_dual_add_nc_u32 v13, v13, v9 :: v_dual_add_nc_u32 v12, v12, v8// 00000000A66C: CF41010D 0009010C 0C00080D
	v_dual_add_nc_u32 v15, v15, v11 :: v_dual_add_nc_u32 v14, v14, v10// 00000000A678: CF41010F 000B010E 0E000A0F
	ds_load_b128 v[8:11], v24 offset:112                       // 00000000A684: DBFC0070 08000018
	s_wait_dscnt 0x4                                           // 00000000A68C: BFC60004
	v_dual_add_nc_u32 v13, v17, v13 :: v_dual_add_nc_u32 v12, v16, v12// 00000000A690: CF410111 000D0110 0C000C0D
	v_dual_add_nc_u32 v15, v19, v15 :: v_dual_add_nc_u32 v14, v18, v14// 00000000A69C: CF410113 000F0112 0E000E0F
	s_wait_dscnt 0x3                                           // 00000000A6A8: BFC60003
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000A6AC: BF870112
	v_dual_add_nc_u32 v13, v21, v13 :: v_dual_add_nc_u32 v12, v20, v12// 00000000A6B0: CF410115 000D0114 0C000C0D
	v_dual_add_nc_u32 v15, v23, v15 :: v_dual_add_nc_u32 v14, v22, v14// 00000000A6BC: CF410117 000F0116 0E000E0F
	s_wait_dscnt 0x2                                           // 00000000A6C8: BFC60002
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000A6CC: BF870112
	v_dual_add_nc_u32 v1, v1, v13 :: v_dual_add_nc_u32 v0, v0, v12// 00000000A6D0: CF410101 000D0100 00000C01
	v_dual_add_nc_u32 v3, v3, v15 :: v_dual_add_nc_u32 v2, v2, v14// 00000000A6DC: CF410103 000F0102 02000E03
	s_wait_dscnt 0x1                                           // 00000000A6E8: BFC60001
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000A6EC: BF870112
	v_dual_add_nc_u32 v1, v5, v1 :: v_dual_add_nc_u32 v0, v4, v0// 00000000A6F0: CF410105 00010104 00000001
	v_dual_add_nc_u32 v3, v7, v3 :: v_dual_add_nc_u32 v2, v6, v2// 00000000A6FC: CF410107 00030106 02000203
	s_wait_dscnt 0x0                                           // 00000000A708: BFC60000
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000A70C: BF870112
	v_dual_add_nc_u32 v1, v9, v1 :: v_dual_add_nc_u32 v0, v8, v0// 00000000A710: CF410109 00010108 00000001
	v_dual_add_nc_u32 v3, v11, v3 :: v_dual_add_nc_u32 v2, v10, v2// 00000000A71C: CF41010B 0003010A 02000203
	s_cbranch_scc1 65454                                       // 00000000A728: BFA2FFAE <block_sum+0x1e4>
	s_and_b32 s3, s3, 7                                        // 00000000A72C: 8B038703
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000A730: BF870009
	s_cmp_eq_u32 s3, 0                                         // 00000000A734: BF068003
	s_cbranch_scc0 12                                          // 00000000A738: BFA1000C <block_sum+0x36c>
	s_branch 27                                                // 00000000A73C: BFA0001B <block_sum+0x3ac>
	v_mov_b32_e32 v0, 0                                        // 00000000A740: 7E000280
	s_branch 49                                                // 00000000A744: BFA00031 <block_sum+0x40c>
	v_mov_b32_e32 v0, 0                                        // 00000000A748: 7E000280
	s_mov_b32 s3, 0                                            // 00000000A74C: BE830080
	s_cbranch_execnz 34                                        // 00000000A750: BFA60022 <block_sum+0x3dc>
	s_branch 45                                                // 00000000A754: BFA0002D <block_sum+0x40c>
	s_mov_b32 s5, 0                                            // 00000000A758: BE850080
	s_and_b32 s3, s3, 7                                        // 00000000A75C: 8B038703
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000A760: BF870009
	s_cmp_eq_u32 s3, 0                                         // 00000000A764: BF068003
	s_cbranch_scc1 16                                          // 00000000A768: BFA20010 <block_sum+0x3ac>
	s_lshl_b32 s5, s5, 2                                       // 00000000A76C: 84058205
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000A770: BF870009
	v_mov_b32_e32 v4, s5                                       // 00000000A774: 7E080205
	s_add_co_i32 s3, s3, -1                                    // 00000000A778: 8103C103
	s_add_co_i32 s5, s5, 16                                    // 00000000A77C: 81059005
	s_cmp_lg_u32 s3, 0                                         // 00000000A780: BF078003
	ds_load_b128 v[4:7], v4                                    // 00000000A784: DBFC0000 04000004
	s_wait_dscnt 0x0                                           // 00000000A78C: BFC60000
	v_dual_add_nc_u32 v1, v5, v1 :: v_dual_add_nc_u32 v0, v4, v0// 00000000A790: CF410105 00010104 00000001
	v_dual_add_nc_u32 v3, v7, v3 :: v_dual_add_nc_u32 v2, v6, v2// 00000000A79C: CF410107 00030106 02000203
	s_cbranch_scc1 65521                                       // 00000000A7A8: BFA2FFF1 <block_sum+0x370>
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 00000000A7AC: BF8704A1
	v_dual_add_nc_u32 v1, v3, v1 :: v_dual_add_nc_u32 v0, v2, v0// 00000000A7B0: CF410103 00010102 00000001
	s_and_b32 s3, s2, 0xffc                                    // 00000000A7BC: 8B03FF02 00000FFC
	s_cmp_lg_u32 s2, s3                                        // 00000000A7C4: BF070302
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 00000000A7C8: BF8704A1
	v_add_nc_u32_e32 v0, v0, v1                                // 00000000A7CC: 4A000300
	s_cselect_b32 s5, -1, 0                                    // 00000000A7D0: 980580C1
	s_and_b32 vcc_lo, exec_lo, s5                              // 00000000A7D4: 8B6A057E
	s_cbranch_vccz 12                                          // 00000000A7D8: BFA3000C <block_sum+0x40c>
	s_sub_co_i32 s2, s2, s3                                    // 00000000A7DC: 81820302
	s_lshl_b32 s3, s3, 2                                       // 00000000A7E0: 84038203
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000A7E4: BF870009
	v_mov_b32_e32 v1, s3                                       // 00000000A7E8: 7E020203
	s_add_co_i32 s2, s2, -1                                    // 00000000A7EC: 8102C102
	s_add_co_i32 s3, s3, 4                                     // 00000000A7F0: 81038403
	s_cmp_eq_u32 s2, 0                                         // 00000000A7F4: BF068002
	ds_load_b32 v1, v1                                         // 00000000A7F8: D8D80000 01000001
	s_wait_dscnt 0x0                                           // 00000000A800: BFC60000
	v_add_nc_u32_e32 v0, v1, v0                                // 00000000A804: 4A000101
	s_cbranch_scc0 65526                                       // 00000000A808: BFA1FFF6 <block_sum+0x3e4>
	v_mov_b32_e32 v1, s4                                       // 00000000A80C: 7E020204
	global_store_b32 v1, v0, s[0:1] scale_offset               // 00000000A810: EE068000 00010000 00000001
	s_endpgm                                                   // 00000000A81C: BFB00000
	s_nop 0                                                    // 00000000A820: BF800000
	s_nop 0                                                    // 00000000A824: BF800000
	s_nop 0                                                    // 00000000A828: BF800000
	s_nop 0                                                    // 00000000A82C: BF800000
	s_nop 0                                                    // 00000000A830: BF800000
	s_nop 0                                                    // 00000000A834: BF800000
	s_nop 0                                                    // 00000000A838: BF800000
	s_nop 0                                                    // 00000000A83C: BF800000
	s_nop 0                                                    // 00000000A840: BF800000
	s_nop 0                                                    // 00000000A844: BF800000
	s_nop 0                                                    // 00000000A848: BF800000
	s_nop 0                                                    // 00000000A84C: BF800000
	s_nop 0                                                    // 00000000A850: BF800000
	s_nop 0                                                    // 00000000A854: BF800000
	s_nop 0                                                    // 00000000A858: BF800000
	s_nop 0                                                    // 00000000A85C: BF800000
	s_nop 0                                                    // 00000000A860: BF800000
	s_nop 0                                                    // 00000000A864: BF800000
	s_nop 0                                                    // 00000000A868: BF800000
	s_nop 0                                                    // 00000000A86C: BF800000
	s_nop 0                                                    // 00000000A870: BF800000
	s_nop 0                                                    // 00000000A874: BF800000
	s_nop 0                                                    // 00000000A878: BF800000
	s_nop 0                                                    // 00000000A87C: BF800000
	s_nop 0                                                    // 00000000A880: BF800000
	s_nop 0                                                    // 00000000A884: BF800000
	s_nop 0                                                    // 00000000A888: BF800000
	s_nop 0                                                    // 00000000A88C: BF800000
	s_nop 0                                                    // 00000000A890: BF800000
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

000000000000a900 <lds_histogram>:
	v_cmp_gt_u32_e32 vcc_lo, 16, v0                            // 00000000A900: 7C980090
	v_lshlrev_b32_e32 v1, 2, v0                                // 00000000A904: 30020082
	s_and_saveexec_b32 s2, vcc_lo                              // 00000000A908: BE82206A
	v_mov_b32_e32 v2, 0                                        // 00000000A90C: 7E040280
	ds_store_b32 v1, v2                                        // 00000000A910: D8340000 00000201
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000A918: 8C7E027E
	s_clause 0x1                                               // 00000000A91C: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000000A920: F4000080 F800002C
	s_load_b32 s8, s[0:1], 0x18                                // 00000000A928: F4000200 F8000018
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 00000000A930: 9303FF72 0004000C
	s_and_b32 s4, ttmp6, 15                                    // 00000000A938: 8B048F72
	s_add_co_i32 s3, s3, 1                                     // 00000000A93C: 81038103
	s_getreg_b32 s5, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000A940: B885199C
	s_mul_i32 s3, ttmp9, s3                                    // 00000000A944: 96030375
	s_wait_dscnt 0x0                                           // 00000000A948: BFC60000
	s_add_co_i32 s3, s4, s3                                    // 00000000A94C: 81030304
	s_cmp_eq_u32 s5, 0                                         // 00000000A950: BF068005
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000A954: F4004100 F8000000
	s_wait_xcnt 0x0                                            // 00000000A95C: BFC50000
	s_cselect_b32 s1, ttmp9, s3                                // 00000000A960: 98010375
	s_barrier_signal -1                                        // 00000000A964: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000A968: BF94FFFF
	s_wait_kmcnt 0x0                                           // 00000000A96C: BFC70000
	s_and_b32 s0, s2, 0xffff                                   // 00000000A970: 8B00FF02 0000FFFF
	s_mov_b32 s2, exec_lo                                      // 00000000A978: BE82007E
	v_mad_u32 v2, s1, s0, v0                                   // 00000000A97C: D6350002 04000001
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A984: BF870001
	v_cmpx_gt_i32_e64 s8, v2                                   // 00000000A988: D4C4007E 00020408
	s_cbranch_execz 11                                         // 00000000A990: BFA5000B <lds_histogram+0xc0>
	global_load_b32 v2, v2, s[6:7] scale_offset                // 00000000A994: EE050006 00010002 00000002
	s_wait_loadcnt 0x0                                         // 00000000A9A0: BFC00000
	v_dual_mov_b32 v3, 1 :: v_dual_bitop2_b32 v2, 15, v2 bitop3:0x40// 00000000A9A4: CF212081 0000008F 02400203
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A9B0: BF870001
	v_lshlrev_b32_e32 v2, 2, v2                                // 00000000A9B4: 30040482
	ds_add_u32 v2, v3                                          // 00000000A9B8: D8000000 00000302
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000A9C0: 8C7E027E
	s_wait_dscnt 0x0                                           // 00000000A9C4: BFC60000
	s_barrier_signal -1                                        // 00000000A9C8: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000A9CC: BF94FFFF
	s_and_saveexec_b32 s0, vcc_lo                              // 00000000A9D0: BE80206A
	s_cbranch_execz 8                                          // 00000000A9D4: BFA50008 <lds_histogram+0xf8>
	ds_load_b32 v1, v1                                         // 00000000A9D8: D8D80000 01000001
	v_lshl_or_b32 v0, s1, 4, v0                                // 00000000A9E0: D6560000 04010801
	s_wait_dscnt 0x0                                           // 00000000A9E8: BFC60000
	global_store_b32 v0, v1, s[4:5] scale_offset               // 00000000A9EC: EE068004 00810000 00000000
	s_endpgm                                                   // 00000000A9F8: BFB00000
	s_nop 0                                                    // 00000000A9FC: BF800000

000000000000aa00 <welford>:
	s_clause 0x1                                               // 00000000AA00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000000AA04: F4000080 F800002C
	s_load_b32 s9, s[0:1], 0x18                                // 00000000AA0C: F4000240 F8000018
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 00000000AA14: 9303FF72 0004000C
	s_and_b32 s4, ttmp6, 15                                    // 00000000AA1C: 8B048F72
	s_add_co_i32 s3, s3, 1                                     // 00000000AA20: 81038103
	s_getreg_b32 s5, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000AA24: B885199C
	s_mul_i32 s3, ttmp9, s3                                    // 00000000AA28: 96030375
	v_dual_mov_b32 v3, 0 :: v_dual_mov_b32 v2, 0               // 00000000AA2C: CA100080 03020080
	s_add_co_i32 s3, s4, s3                                    // 00000000AA34: 81030304
	s_cmp_eq_u32 s5, 0                                         // 00000000AA38: BF068005
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000AA3C: F4004100 F8000000
	s_cselect_b32 s8, ttmp9, s3                                // 00000000AA44: 98080375
	s_wait_kmcnt 0x0                                           // 00000000AA48: BFC70000
	s_and_b32 s3, s2, 0xffff                                   // 00000000AA4C: 8B03FF02 0000FFFF
	s_mov_b32 s2, exec_lo                                      // 00000000AA54: BE82007E
	v_mad_u32 v1, s8, s3, v0                                   // 00000000AA58: D6350001 04000608
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000AA60: BF870001
	v_cmpx_gt_i32_e64 s9, v1                                   // 00000000AA64: D4C4007E 00020209
	s_cbranch_execz 4                                          // 00000000AA6C: BFA50004 <welford+0x80>
	global_load_b32 v2, v1, s[6:7] scale_offset                // 00000000AA70: EE050006 00010002 00000001
	v_mov_b32_e32 v3, 1.0                                      // 00000000AA7C: 7E0602F2
	s_wait_xcnt 0x0                                            // 00000000AA80: BFC50000
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000AA84: 8C7E027E
	v_mbcnt_lo_u32_b32 v7, -1, 0                               // 00000000AA88: D71F0007 000100C1
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000AA90: BF870001
	v_lshl_or_b32 v6, v7, 2, 64                                // 00000000AA94: D6560006 03010507
	v_cmp_gt_u32_e32 vcc_lo, 24, v7                            // 00000000AA9C: 7C980E98
	v_cmp_gt_u32_e64 s2, 28, v7                                // 00000000AAA0: D44C0002 00020E9C
	ds_bpermute_b32 v5, v6, v3                                 // 00000000AAA8: DACC0000 05000306
	v_cndmask_b32_e64 v1, 0, 8, vcc_lo                         // 00000000AAB0: D5010001 01A91080
	s_wait_loadcnt 0x0                                         // 00000000AAB8: BFC00000
	ds_bpermute_b32 v17, v6, v2                                // 00000000AABC: DACC0000 11000206
	v_add_lshl_u32 v1, v1, v7, 2                               // 00000000AAC4: D6470001 020A0F01
	s_wait_dscnt 0x1                                           // 00000000AACC: BFC60001
	v_add_f32_e32 v8, v3, v5                                   // 00000000AAD0: 06100B03
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000AAD4: BF870091
	v_div_scale_f32 v9, null, v8, v8, v5                       // 00000000AAD8: D6FC7C09 04161108
	v_rcp_f32_e32 v11, v9                                      // 00000000AAE0: 7E165509
	v_nop                                                      // 00000000AAE4: 7E000000
	s_delay_alu instid0(TRANS32_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000AAE8: BF870095
	v_fma_f32 v4, -v9, v11, 1.0                                // 00000000AAEC: D6130004 23CA1709
	v_fmac_f32_e32 v11, v4, v11                                // 00000000AAF4: 56161704
	v_div_scale_f32 v12, vcc_lo, v5, v8, v5                    // 00000000AAF8: D6FC6A0C 04161105
	ds_bpermute_b32 v10, v1, v8                                // 00000000AB00: DACC0000 0A000801
	v_cndmask_b32_e64 v4, 0, 4, s2                             // 00000000AB08: D5010004 00090880
	v_cmp_neq_f32_e64 s2, 0, v8                                // 00000000AB10: D41D0002 00021080
	v_mul_f32_e32 v14, v12, v11                                // 00000000AB18: 101C170C
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000AB1C: BF870113
	v_add_lshl_u32 v4, v4, v7, 2                               // 00000000AB20: D6470004 020A0F04
	v_fma_f32 v16, -v9, v14, v12                               // 00000000AB28: D6130010 24321D09
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000AB30: BF870091
	v_fmac_f32_e32 v14, v16, v11                               // 00000000AB34: 561C1710
	v_fma_f32 v9, -v9, v14, v12                                // 00000000AB38: D6130009 24321D09
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000AB40: BF870121
	v_div_fmas_f32 v9, v9, v11, v14                            // 00000000AB44: D6370009 043A1709
	v_cmp_gt_u32_e32 vcc_lo, 30, v7                            // 00000000AB4C: 7C980E9E
	v_div_fixup_f32 v5, v9, v8, v5                             // 00000000AB50: D6270005 04161109
	s_wait_dscnt 0x0                                           // 00000000AB58: BFC60000
	v_add_f32_e32 v13, v8, v10                                 // 00000000AB5C: 061A1508
	v_cndmask_b32_e64 v11, 0, 2, vcc_lo                        // 00000000AB60: D501000B 01A90480
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000AB68: BF870193
	v_dual_sub_f32 v9, v17, v2 :: v_dual_cndmask_b32 v16, 0, v5, s2// 00000000AB6C: CF149111 00020080 10020509
	v_div_scale_f32 v15, null, v13, v13, v10                   // 00000000AB78: D6FC7C0F 042A1B0D
	ds_bpermute_b32 v18, v4, v13                               // 00000000AB80: DACC0000 12000D04
	v_div_scale_f32 v14, vcc_lo, v10, v13, v10                 // 00000000AB88: D6FC6A0E 042A1B0A
	v_rcp_f32_e32 v19, v15                                     // 00000000AB90: 7E26550F
	v_cmp_neq_f32_e64 s2, 0, v13                               // 00000000AB94: D41D0002 00021A80
	v_dual_mul_f32 v5, v9, v9 :: v_dual_fmac_f32 v2, v9, v16   // 00000000AB9C: C8C01309 05022109
	s_delay_alu instid0(TRANS32_DEP_1) | instskip(SKIP_3) | instid1(VALU_DEP_1)// 00000000ABA4: BF8700C5
	v_fma_f32 v12, -v15, v19, 1.0                              // 00000000ABA8: D613000C 23CA270F
	ds_bpermute_b32 v21, v1, v2                                // 00000000ABB0: DACC0000 15000201
	v_fmac_f32_e32 v19, v12, v19                               // 00000000ABB8: 5626270C
	s_wait_dscnt 0x1                                           // 00000000ABBC: BFC60001
	v_dual_mul_f32 v17, v14, v19 :: v_dual_add_f32 v12, v13, v18// 00000000ABC0: C8C8270E 110C250D
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000ABC8: BF870111
	v_fma_f32 v9, -v15, v17, v14                               // 00000000ABCC: D6130009 243A230F
	v_div_scale_f32 v20, null, v12, v12, v18                   // 00000000ABD4: D6FC7C14 044A190C
	v_mul_f32_e32 v3, v3, v5                                   // 00000000ABDC: 10060B03
	v_add_lshl_u32 v5, v11, v7, 2                              // 00000000ABE0: D6470005 020A0F0B
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000ABE8: BF870214
	v_fmac_f32_e32 v17, v9, v19                                // 00000000ABEC: 56222709
	v_rcp_f32_e32 v11, v20                                     // 00000000ABF0: 7E165514
	s_delay_alu instid0(VALU_DEP_3)                            // 00000000ABF4: BF870003
	v_fma_f32 v3, v3, v16, 0                                   // 00000000ABF8: D6130003 02022103
	ds_bpermute_b32 v9, v5, v12                                // 00000000AC00: DACC0000 09000C05
	v_fma_f32 v14, -v15, v17, v14                              // 00000000AC08: D613000E 243A230F
	ds_bpermute_b32 v15, v1, v3                                // 00000000AC10: DACC0000 0F000301
	v_fma_f32 v16, -v20, v11, 1.0                              // 00000000AC18: D6130010 23CA1714
	v_div_fmas_f32 v14, v14, v19, v17                          // 00000000AC20: D637000E 0446270E
	v_div_scale_f32 v17, vcc_lo, v18, v12, v18                 // 00000000AC28: D6FC6A11 044A1912
	s_wait_dscnt 0x2                                           // 00000000AC30: BFC60002
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000AC34: BF870193
	v_dual_fmac_f32 v11, v16, v11 :: v_dual_sub_f32 v16, v21, v2// 00000000AC38: C80A1710 0B100515
	v_div_fixup_f32 v10, v14, v13, v10                         // 00000000AC40: D627000A 042A1B0E
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000AC48: BF870191
	v_dual_mul_f32 v14, v17, v11 :: v_dual_cndmask_b32 v10, 0, v10, s2// 00000000AC4C: CF0C9111 000B0080 0A020A0E
	v_mul_f32_e32 v21, v16, v16                                // 00000000AC58: 102A2110
	s_mov_b32 s2, exec_lo                                      // 00000000AC5C: BE82007E
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 00000000AC60: BF870132
	v_fma_f32 v19, -v20, v14, v17                              // 00000000AC64: D6130013 24461D14
	s_wait_dscnt 0x0                                           // 00000000AC6C: BFC60000
	v_dual_fmac_f32 v2, v16, v10 :: v_dual_add_f32 v3, v3, v15 // 00000000AC70: C8081510 02021F03
	v_dual_fmac_f32 v14, v19, v11 :: v_dual_mul_f32 v15, v8, v21// 00000000AC78: C8061713 0E0E2B08
	ds_bpermute_b32 v16, v4, v2                                // 00000000AC80: DACC0000 10000204
	v_add_f32_e32 v8, v12, v9                                  // 00000000AC88: 0610130C
	v_fma_f32 v17, -v20, v14, v17                              // 00000000AC8C: D6130011 24461D14
	v_fmac_f32_e32 v3, v15, v10                                // 00000000AC94: 5606150F
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000AC98: BF870193
	v_div_scale_f32 v10, null, v8, v8, v9                      // 00000000AC9C: D6FC7C0A 04261108
	v_div_fmas_f32 v11, v17, v11, v14                          // 00000000ACA4: D637000B 043A1711
	ds_bpermute_b32 v14, v4, v3                                // 00000000ACAC: DACC0000 0E000304
	v_cmp_neq_f32_e32 vcc_lo, 0, v12                           // 00000000ACB4: 7C3A1880
	v_rcp_f32_e32 v15, v10                                     // 00000000ACB8: 7E1E550A
	v_div_fixup_f32 v11, v11, v12, v18                         // 00000000ACBC: D627000B 044A190B
	s_delay_alu instid0(TRANS32_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000ACC4: BF870125
	v_fma_f32 v17, -v10, v15, 1.0                              // 00000000ACC8: D6130011 23CA1F0A
	s_wait_dscnt 0x1                                           // 00000000ACD0: BFC60001
	v_dual_cndmask_b32 v11, 0, v11 :: v_dual_sub_f32 v16, v16, v2// 00000000ACD4: CA4A1680 0B100510
	v_div_scale_f32 v18, vcc_lo, v9, v8, v9                    // 00000000ACDC: D6FC6A12 04261109
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000ACE4: BF870193
	v_fmac_f32_e32 v15, v17, v15                               // 00000000ACE8: 561E1F11
	v_dual_fmac_f32 v2, v16, v11 :: v_dual_mul_f32 v16, v16, v16// 00000000ACEC: CF003110 000B0110 10001002
	s_wait_dscnt 0x0                                           // 00000000ACF8: BFC60000
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 00000000ACFC: BF8700B2
	v_dual_mul_f32 v17, v18, v15 :: v_dual_add_f32 v3, v3, v14 // 00000000AD00: CF0C4112 000F0103 03000E11
	ds_bpermute_b32 v14, v5, v2                                // 00000000AD0C: DACC0000 0E000205
	v_dual_mul_f32 v13, v13, v16 :: v_dual_fma_f32 v16, -v10, v17, v18// 00000000AD14: CF0D310D 0010110A 1012110D
	v_fmac_f32_e32 v17, v16, v15                               // 00000000AD20: 56221F10
	s_wait_dscnt 0x0                                           // 00000000AD24: BFC60000
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000AD28: BF870112
	v_dual_fmac_f32 v3, v13, v11 :: v_dual_sub_f32 v13, v14, v2// 00000000AD2C: CF00510D 000B010E 0D000203
	v_fma_f32 v10, -v10, v17, v18                              // 00000000AD38: D613000A 244A230A
	ds_bpermute_b32 v11, v5, v3                                // 00000000AD40: DACC0000 0B000305
	v_div_fmas_f32 v10, v10, v15, v17                          // 00000000AD48: D637000A 04461F0A
	v_cmp_ne_u32_e32 vcc_lo, 31, v7                            // 00000000AD50: 7C9A0E9F
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000AD54: BF870002
	v_div_fixup_f32 v9, v10, v8, v9                            // 00000000AD58: D6270009 0426110A
	v_mul_f32_e32 v10, v13, v13                                // 00000000AD60: 10141B0D
	v_add_co_ci_u32_e64 v7, null, 0, v7, vcc_lo                // 00000000AD64: D5207C07 01AA0E80
	v_cmp_neq_f32_e32 vcc_lo, 0, v8                            // 00000000AD6C: 7C3A1080
	s_wait_dscnt 0x0                                           // 00000000AD70: BFC60000
	v_dual_add_f32 v3, v3, v11 :: v_dual_cndmask_b32 v9, 0, v9, vcc_lo// 00000000AD74: CF109103 000B0080 096A0903
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000AD80: BF870113
	v_dual_mul_f32 v10, v12, v10 :: v_dual_lshlrev_b32 v7, 2, v7// 00000000AD84: C8E2150C 0A060E82
	v_dual_fmac_f32 v2, v13, v9 :: v_dual_bitop2_b32 v12, 31, v0 bitop3:0x40// 00000000AD8C: CF01210D 0009009F 0C400002
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000AD98: BF870002
	v_fmac_f32_e32 v3, v10, v9                                 // 00000000AD9C: 5606130A
	ds_bpermute_b32 v10, v7, v8                                // 00000000ADA0: DACC0000 0A000807
	ds_bpermute_b32 v11, v7, v2                                // 00000000ADA8: DACC0000 0B000207
	ds_bpermute_b32 v9, v7, v3                                 // 00000000ADB0: DACC0000 09000307
	v_cmpx_eq_u32_e32 0, v12                                   // 00000000ADB8: 7D941880
	s_cbranch_execz 42                                         // 00000000ADBC: BFA5002A <welford+0x468>
	s_wait_dscnt 0x0                                           // 00000000ADC0: BFC60000
	v_dual_add_f32 v14, v8, v10 :: v_dual_add_f32 v3, v3, v9   // 00000000ADC4: C9081508 0E021303
	v_lshrrev_b32_e32 v9, 5, v0                                // 00000000ADCC: 32120085
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000ADD0: BF870112
	v_div_scale_f32 v12, null, v14, v14, v10                   // 00000000ADD4: D6FC7C0C 042A1D0E
	v_mul_u32_u24_e32 v9, 12, v9                               // 00000000ADDC: 1612128C
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(TRANS32_DEP_1)// 00000000ADE0: BF8702A2
	v_rcp_f32_e32 v13, v12                                     // 00000000ADE4: 7E1A550C
	v_nop                                                      // 00000000ADE8: 7E000000
	v_fma_f32 v15, -v12, v13, 1.0                              // 00000000ADEC: D613000F 23CA1B0C
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000ADF4: BF8700A1
	v_fmac_f32_e32 v13, v15, v13                               // 00000000ADF8: 561A1B0F
	v_div_scale_f32 v16, vcc_lo, v10, v14, v10                 // 00000000ADFC: D6FC6A10 042A1D0A
	v_mul_f32_e32 v15, v16, v13                                // 00000000AE04: 101E1B10
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000AE08: BF870091
	v_fma_f32 v17, -v12, v15, v16                              // 00000000AE0C: D6130011 24421F0C
	v_fmac_f32_e32 v15, v17, v13                               // 00000000AE14: 561E1B11
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000AE18: BF870091
	v_dual_fma_f32 v16, -v12, v15, v16 :: v_dual_sub_f32 v12, v11, v2// 00000000AE1C: CF4C510C 100F030B 0C000210
	v_div_fmas_f32 v11, v16, v13, v15                          // 00000000AE28: D637000B 043E1B10
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_3)// 00000000AE30: BF8701A2
	v_mul_f32_e32 v13, v12, v12                                // 00000000AE34: 101A190C
	v_cmp_neq_f32_e32 vcc_lo, 0, v14                           // 00000000AE38: 7C3A1C80
	v_div_fixup_f32 v10, v11, v14, v10                         // 00000000AE3C: D627000A 042A1D0B
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000AE44: BF870091
	v_dual_mul_f32 v13, v8, v13 :: v_dual_cndmask_b32 v8, 0, v10// 00000000AE48: C8D21B08 0D081480
	v_pk_fma_f32 v[2:3], v[12:13], v[8:9], v[2:3] op_sel_hi:[1,0,1]// 00000000AE50: CC1F4002 0C0A110C
	ds_store_2addr_b32 v9, v2, v3 offset1:1                    // 00000000AE58: D8380100 00030209
	ds_store_b32 v9, v14 offset:8                              // 00000000AE60: D8340008 00000E09
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000AE68: 8C7E027E
	s_wait_dscnt 0x0                                           // 00000000AE6C: BFC60000
	s_barrier_signal -1                                        // 00000000AE70: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000AE74: BF94FFFF
	s_mov_b32 s2, exec_lo                                      // 00000000AE78: BE82007E
	v_cmpx_gt_u32_e32 32, v0                                   // 00000000AE7C: 7D9800A0
	s_cbranch_execz 288                                        // 00000000AE80: BFA50120 <welford+0x904>
	s_lshr_b32 s2, s3, 5                                       // 00000000AE84: 85028503
	v_dual_mov_b32 v8, 0 :: v_dual_mov_b32 v2, 0               // 00000000AE88: CF208080 00000080 02000008
	v_cmp_gt_u32_e32 vcc_lo, s2, v0                            // 00000000AE94: 7C980002
	v_mov_b32_e32 v3, 0                                        // 00000000AE98: 7E060280
	s_and_saveexec_b32 s2, vcc_lo                              // 00000000AE9C: BE82206A
	s_cbranch_execz 5                                          // 00000000AEA0: BFA50005 <welford+0x4b8>
	v_mul_u32_u24_e32 v8, 12, v0                               // 00000000AEA4: 1610008C
	ds_load_2addr_b32 v[2:3], v8 offset1:1                     // 00000000AEA8: D8DC0100 02000008
	ds_load_b32 v8, v8 offset:8                                // 00000000AEB0: D8D80008 08000008
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000AEB8: 8C7E027E
	s_wait_dscnt 0x0                                           // 00000000AEBC: BFC60000
	ds_bpermute_b32 v9, v6, v8                                 // 00000000AEC0: DACC0000 09000806
	ds_bpermute_b32 v16, v6, v2                                // 00000000AEC8: DACC0000 10000206
	ds_bpermute_b32 v6, v6, v3                                 // 00000000AED0: DACC0000 06000306
	s_mov_b32 s3, 0                                            // 00000000AED8: BE830080
	s_wait_dscnt 0x0                                           // 00000000AEDC: BFC60000
	v_dual_add_f32 v10, v8, v9 :: v_dual_add_f32 v3, v3, v6    // 00000000AEE0: C9081308 0A020D03
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000AEE8: BF870121
	v_div_scale_f32 v11, null, v10, v10, v9                    // 00000000AEEC: D6FC7C0B 0426150A
	v_div_scale_f32 v15, vcc_lo, v9, v10, v9                   // 00000000AEF4: D6FC6A0F 04261509
	v_rcp_f32_e32 v13, v11                                     // 00000000AEFC: 7E1A550B
	v_nop                                                      // 00000000AF00: 7E000000
	s_delay_alu instid0(TRANS32_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000AF04: BF870095
	v_fma_f32 v14, -v11, v13, 1.0                              // 00000000AF08: D613000E 23CA1B0B
	v_fmac_f32_e32 v13, v14, v13                               // 00000000AF10: 561A1B0E
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000AF14: BF870091
	v_mul_f32_e32 v14, v15, v13                                // 00000000AF18: 101C1B0F
	v_fma_f32 v18, -v11, v14, v15                              // 00000000AF1C: D6130012 243E1D0B
	ds_bpermute_b32 v12, v1, v10                               // 00000000AF24: DACC0000 0C000A01
	v_cmp_neq_f32_e64 s2, 0, v10                               // 00000000AF2C: D41D0002 00021480
	s_wait_dscnt 0x0                                           // 00000000AF34: BFC60000
	v_add_f32_e32 v17, v10, v12                                // 00000000AF38: 0622190A
	v_fmac_f32_e32 v14, v18, v13                               // 00000000AF3C: 561C1B12
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_3) | instid1(VALU_DEP_1)// 00000000AF40: BF8700C2
	v_div_scale_f32 v20, null, v17, v17, v12                   // 00000000AF44: D6FC7C14 04322311
	ds_bpermute_b32 v19, v4, v17                               // 00000000AF4C: DACC0000 13001104
	v_fma_f32 v11, -v11, v14, v15                              // 00000000AF54: D613000B 243E1D0B
	v_rcp_f32_e32 v18, v20                                     // 00000000AF5C: 7E245514
	v_div_fmas_f32 v11, v11, v13, v14                          // 00000000AF60: D637000B 043A1B0B
	v_sub_f32_e32 v14, v16, v2                                 // 00000000AF68: 081C0510
	v_div_scale_f32 v15, vcc_lo, v12, v17, v12                 // 00000000AF6C: D6FC6A0F 0432230C
	s_delay_alu instid0(TRANS32_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000AF74: BF870215
	v_fma_f32 v13, -v20, v18, 1.0                              // 00000000AF78: D613000D 23CA2514
	v_div_fixup_f32 v9, v11, v10, v9                           // 00000000AF80: D6270009 0426150B
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 00000000AF88: BF870131
	v_dual_fmac_f32 v18, v13, v18 :: v_dual_cndmask_b32 v9, 0, v9, s2// 00000000AF8C: CF00910D 00120080 09020912
	v_cmp_neq_f32_e64 s2, 0, v17                               // 00000000AF98: D41D0002 00022280
	s_wait_dscnt 0x0                                           // 00000000AFA0: BFC60000
	v_dual_add_f32 v6, v17, v19 :: v_dual_mul_f32 v11, v15, v18// 00000000AFA4: C9062711 060A250F
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000AFAC: BF870113
	v_dual_fmac_f32 v2, v14, v9 :: v_dual_mul_f32 v13, v14, v14// 00000000AFB0: C806130E 020C1D0E
	v_div_scale_f32 v16, null, v6, v6, v19                     // 00000000AFB8: D6FC7C10 044E0D06
	ds_bpermute_b32 v21, v1, v2                                // 00000000AFC0: DACC0000 15000201
	v_fma_f32 v14, -v20, v11, v15                              // 00000000AFC8: D613000E 243E1714
	v_mul_f32_e32 v8, v8, v13                                  // 00000000AFD0: 10101B08
	v_rcp_f32_e32 v13, v16                                     // 00000000AFD4: 7E1A5510
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000AFD8: BF870112
	v_fmac_f32_e32 v11, v14, v18                               // 00000000AFDC: 5616250E
	v_fmac_f32_e32 v3, v8, v9                                  // 00000000AFE0: 56061308
	ds_bpermute_b32 v8, v5, v6                                 // 00000000AFE4: DACC0000 08000605
	v_fma_f32 v14, -v16, v13, 1.0                              // 00000000AFEC: D613000E 23CA1B10
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000AFF4: BF870091
	v_dual_fma_f32 v9, -v20, v11, v15 :: v_dual_fmac_f32 v13, v14, v13// 00000000AFF8: CF4C0114 0F0B030E 0D000D09
	v_div_fmas_f32 v9, v9, v18, v11                            // 00000000B004: D6370009 042E2509
	v_div_scale_f32 v11, vcc_lo, v19, v6, v19                  // 00000000B00C: D6FC6A0B 044E0D13
	s_wait_dscnt 0x1                                           // 00000000B014: BFC60001
	v_sub_f32_e32 v14, v21, v2                                 // 00000000B018: 081C0515
	ds_bpermute_b32 v1, v1, v3                                 // 00000000B01C: DACC0000 01000301
	v_div_fixup_f32 v9, v9, v17, v12                           // 00000000B024: D6270009 04322309
	v_dual_mul_f32 v12, v11, v13 :: v_dual_mul_f32 v18, v14, v14// 00000000B02C: CF0C310B 000D010E 12000E0C
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B038: BF870091
	v_dual_cndmask_b32 v9, 0, v9, s2 :: v_dual_fma_f32 v15, -v16, v12, v11// 00000000B03C: CF253080 02091110 0F0B0C09
	v_dual_mul_f32 v10, v10, v18 :: v_dual_fmac_f32 v12, v15, v13// 00000000B048: CF0C010A 0012010F 0C000D0A
	s_wait_dscnt 0x0                                           // 00000000B054: BFC60000
	v_dual_add_f32 v3, v3, v1 :: v_dual_add_f32 v1, v6, v8     // 00000000B058: CF104103 00010106 01000803
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000B064: BF870112
	v_dual_fmac_f32 v2, v14, v9 :: v_dual_fma_f32 v11, -v16, v12, v11// 00000000B068: CF01310E 00091110 0B0B0C02
	v_fmac_f32_e32 v3, v10, v9                                 // 00000000B074: 5606130A
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_4) | instid1(VALU_DEP_2)// 00000000B078: BF870153
	v_div_scale_f32 v9, null, v1, v1, v8                       // 00000000B07C: D6FC7C09 04220301
	ds_bpermute_b32 v14, v4, v2                                // 00000000B084: DACC0000 0E000204
	v_div_fmas_f32 v10, v11, v13, v12                          // 00000000B08C: D637000A 04321B0B
	v_cmp_neq_f32_e32 vcc_lo, 0, v6                            // 00000000B094: 7C3A0C80
	v_rcp_f32_e32 v11, v9                                      // 00000000B098: 7E165509
	v_div_fixup_f32 v10, v10, v6, v19                          // 00000000B09C: D627000A 044E0D0A
	s_delay_alu instid0(TRANS32_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000B0A4: BF870115
	v_fma_f32 v12, -v9, v11, 1.0                               // 00000000B0A8: D613000C 23CA1709
	v_cndmask_b32_e32 v10, 0, v10, vcc_lo                      // 00000000B0B0: 02141480
	ds_bpermute_b32 v4, v4, v3                                 // 00000000B0B4: DACC0000 04000304
	s_wait_dscnt 0x1                                           // 00000000B0BC: BFC60001
	v_dual_fmac_f32 v11, v12, v11 :: v_dual_sub_f32 v13, v14, v2// 00000000B0C0: CF00510C 000B010E 0D00020B
	v_div_scale_f32 v14, vcc_lo, v8, v1, v8                    // 00000000B0CC: D6FC6A0E 04220308
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000B0D4: BF870122
	v_dual_mul_f32 v12, v13, v13 :: v_dual_fmac_f32 v2, v13, v10// 00000000B0D8: CF0C010D 000D010D 02000A0C
	s_wait_dscnt 0x0                                           // 00000000B0E4: BFC60000
	v_dual_mul_f32 v13, v14, v11 :: v_dual_add_f32 v3, v3, v4  // 00000000B0E8: CF0C410E 000B0103 0300040D
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000B0F4: BF870191
	v_fma_f32 v15, -v9, v13, v14                               // 00000000B0F8: D613000F 243A1B09
	v_mul_f32_e32 v4, v17, v12                                 // 00000000B100: 10081911
	ds_bpermute_b32 v12, v5, v2                                // 00000000B104: DACC0000 0C000205
	v_dual_fmac_f32 v13, v15, v11 :: v_dual_fmac_f32 v3, v4, v10// 00000000B10C: CF00010F 000B0104 03000A0D
	ds_bpermute_b32 v4, v5, v3                                 // 00000000B118: DACC0000 04000305
	s_wait_dscnt 0x1                                           // 00000000B120: BFC60001
	v_dual_fma_f32 v5, -v9, v13, v14 :: v_dual_sub_f32 v9, v12, v2// 00000000B124: CF4C5109 0E0D030C 09000205
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000B130: BF870121
	v_div_fmas_f32 v5, v5, v11, v13                            // 00000000B134: D6370005 04361705
	v_cmp_neq_f32_e32 vcc_lo, 0, v1                            // 00000000B13C: 7C3A0280
	v_div_fixup_f32 v5, v5, v1, v8                             // 00000000B140: D6270005 04220305
	s_wait_dscnt 0x0                                           // 00000000B148: BFC60000
	v_dual_mul_f32 v8, v9, v9 :: v_dual_add_f32 v3, v3, v4     // 00000000B14C: C8C81309 08020903
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000B154: BF870121
	v_dual_cndmask_b32 v5, 0, v5 :: v_dual_mul_f32 v4, v6, v8  // 00000000B158: CA460A80 05041106
	v_cmp_eq_u32_e32 vcc_lo, 0, v0                             // 00000000B160: 7C940080
	v_dual_fmac_f32 v2, v9, v5 :: v_dual_fmac_f32 v3, v4, v5   // 00000000B164: C8000B09 02020B04
	ds_bpermute_b32 v5, v7, v1                                 // 00000000B16C: DACC0000 05000107
	ds_bpermute_b32 v6, v7, v2                                 // 00000000B174: DACC0000 06000207
	ds_bpermute_b32 v4, v7, v3                                 // 00000000B17C: DACC0000 04000307
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 00000000B184: 8B7E6A7E
	s_cbranch_execz 94                                         // 00000000B188: BFA5005E <welford+0x904>
	s_wait_dscnt 0x2                                           // 00000000B18C: BFC60002
	v_add_f32_e32 v7, v1, v5                                   // 00000000B190: 060E0B01
	s_load_b32 s0, s[0:1], 0x20                                // 00000000B194: F4000000 F8000020
	s_lshl_b32 s2, s8, 1                                       // 00000000B19C: 84028108
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000B1A0: BF870121
	v_div_scale_f32 v0, null, v7, v7, v5                       // 00000000B1A4: D6FC7C00 04160F07
	v_div_scale_f32 v10, vcc_lo, v5, v7, v5                    // 00000000B1AC: D6FC6A0A 04160F05
	v_rcp_f32_e32 v8, v0                                       // 00000000B1B4: 7E105500
	v_nop                                                      // 00000000B1B8: 7E000000
	s_delay_alu instid0(TRANS32_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 00000000B1BC: BF8700B5
	v_fma_f32 v9, -v0, v8, 1.0                                 // 00000000B1C0: D6130009 23CA1100
	s_wait_kmcnt 0x0                                           // 00000000B1C8: BFC70000
	s_lshl_b32 s6, s0, 1                                       // 00000000B1CC: 84068100
	v_fmac_f32_e32 v8, v9, v8                                  // 00000000B1D0: 56101109
	s_lshl_b64 s[0:1], s[2:3], 2                               // 00000000B1D4: 84808202
	s_add_co_i32 s2, s6, s8                                    // 00000000B1D8: 81020806
	s_add_nc_u64 s[0:1], s[4:5], s[0:1]                        // 00000000B1DC: A9800004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B1E0: BF870091
	v_mul_f32_e32 v9, v10, v8                                  // 00000000B1E4: 1012110A
	v_fma_f32 v11, -v0, v9, v10                                // 00000000B1E8: D613000B 242A1300
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000B1F0: BF8700A1
	v_fmac_f32_e32 v9, v11, v8                                 // 00000000B1F4: 5612110B
	s_wait_dscnt 0x1                                           // 00000000B1F8: BFC60001
	v_dual_fma_f32 v10, -v0, v9, v10 :: v_dual_sub_f32 v0, v6, v2// 00000000B1FC: CF4C5100 0A090306 0000020A
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000B208: BF870111
	v_div_fmas_f32 v6, v10, v8, v9                             // 00000000B20C: D6370006 0426110A
	v_mul_f32_e32 v8, v0, v0                                   // 00000000B214: 10100100
	v_cmp_neq_f32_e32 vcc_lo, 0, v7                            // 00000000B218: 7C3A0E80
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 00000000B21C: BF870133
	v_div_fixup_f32 v5, v6, v7, v5                             // 00000000B220: D6270005 04160F06
	s_wait_dscnt 0x0                                           // 00000000B228: BFC60000
	v_add_f32_e32 v3, v3, v4                                   // 00000000B22C: 06060903
	v_dual_mul_f32 v1, v1, v8 :: v_dual_cndmask_b32 v4, 0, v5  // 00000000B230: C8D21101 01040A80
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B238: BF870091
	v_pk_fma_f32 v[0:1], v[0:1], v[4:5], v[2:3] op_sel_hi:[1,0,1]// 00000000B23C: CC1F4000 0C0A0900
	v_div_scale_f32 v2, null, v7, v7, v1                       // 00000000B244: D6FC7C02 04060F07
	v_div_scale_f32 v5, vcc_lo, v1, v7, v1                     // 00000000B24C: D6FC6A05 04060F01
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(TRANS32_DEP_1)// 00000000B254: BF8702A2
	v_rcp_f32_e32 v3, v2                                       // 00000000B258: 7E065502
	v_nop                                                      // 00000000B25C: 7E000000
	v_fma_f32 v4, -v2, v3, 1.0                                 // 00000000B260: D6130004 23CA0702
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B268: BF870091
	v_fmac_f32_e32 v3, v4, v3                                  // 00000000B26C: 56060704
	v_mul_f32_e32 v4, v5, v3                                   // 00000000B270: 10080705
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B274: BF870091
	v_fma_f32 v6, -v2, v4, v5                                  // 00000000B278: D6130006 24160902
	v_fmac_f32_e32 v4, v6, v3                                  // 00000000B280: 56080706
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B284: BF870091
	v_fma_f32 v2, -v2, v4, v5                                  // 00000000B288: D6130002 24160902
	v_div_fmas_f32 v2, v2, v3, v4                              // 00000000B290: D6370002 04120702
	v_mov_b32_e32 v4, 0                                        // 00000000B298: 7E080280
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B29C: BF870092
	v_div_fixup_f32 v2, v2, v7, v1                             // 00000000B2A0: D6270002 04060F02
	v_add_f32_e32 v2, 0x3727c5ac, v2                           // 00000000B2A8: 060404FF 3727C5AC
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000B2B0: BF870121
	v_mul_f32_e32 v3, 0x4b800000, v2                           // 00000000B2B4: 100604FF 4B800000
	v_cmp_gt_f32_e32 vcc_lo, 0x800000, v2                      // 00000000B2BC: 7C2804FF 00800000
	v_cndmask_b32_e32 v2, v2, v3, vcc_lo                       // 00000000B2C4: 02040702
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(TRANS32_DEP_1)// 00000000B2C8: BF8702A1
	v_rsq_f32_e32 v2, v2                                       // 00000000B2CC: 7E045D02
	v_nop                                                      // 00000000B2D0: 7E000000
	v_mul_f32_e32 v3, 0x45800000, v2                           // 00000000B2D4: 100604FF 45800000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000B2DC: BF870001
	v_dual_cndmask_b32 v2, v2, v3 :: v_dual_mov_b32 v3, s2     // 00000000B2E0: CA500702 02020002
	s_clause 0x1                                               // 00000000B2E8: BF850001
	global_store_b64 v4, v[0:1], s[0:1]                        // 00000000B2EC: EE06C000 00000000 00000004
	global_store_b32 v3, v2, s[4:5] scale_offset               // 00000000B2F8: EE068004 01010000 00000003
	s_endpgm                                                   // 00000000B304: BFB00000
	s_nop 0                                                    // 00000000B308: BF800000
	s_nop 0                                                    // 00000000B30C: BF800000
	s_nop 0                                                    // 00000000B310: BF800000
	s_nop 0                                                    // 00000000B314: BF800000
	s_nop 0                                                    // 00000000B318: BF800000
	s_nop 0                                                    // 00000000B31C: BF800000
	s_nop 0                                                    // 00000000B320: BF800000
	s_nop 0                                                    // 00000000B324: BF800000
	s_nop 0                                                    // 00000000B328: BF800000
	s_nop 0                                                    // 00000000B32C: BF800000
	s_nop 0                                                    // 00000000B330: BF800000
	s_nop 0                                                    // 00000000B334: BF800000
	s_nop 0                                                    // 00000000B338: BF800000
	s_nop 0                                                    // 00000000B33C: BF800000
	s_nop 0                                                    // 00000000B340: BF800000
	s_nop 0                                                    // 00000000B344: BF800000
	s_nop 0                                                    // 00000000B348: BF800000
	s_nop 0                                                    // 00000000B34C: BF800000
	s_nop 0                                                    // 00000000B350: BF800000
	s_nop 0                                                    // 00000000B354: BF800000
	s_nop 0                                                    // 00000000B358: BF800000
	s_nop 0                                                    // 00000000B35C: BF800000
	s_nop 0                                                    // 00000000B360: BF800000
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

000000000000b400 <packed_swap>:
	s_clause 0x1                                               // 00000000B400: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000000B404: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000000B40C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000000B414: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000000B41C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000000B420: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000B424: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000000B428: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000000B42C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000000B430: 81050405
	s_wait_kmcnt 0x0                                           // 00000000B434: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000000B438: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000000B440: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000000B444: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000000B448: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000000B44C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 1                               // 00000000B450: D6470000 02060004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B458: BF870091
	v_or_b32_e32 v1, 1, v0                                     // 00000000B45C: 38020081
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000000B460: D4C4007E 00020203
	s_cbranch_execz 24                                         // 00000000B468: BFA50018 <packed_swap+0xcc>
	s_clause 0x1                                               // 00000000B46C: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000B470: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000B478: F4002080 F8000010
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000B480: 3402009F
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000B484: BF8700A1
	v_lshlrev_b64_e32 v[0:1], 2, v[0:1]                        // 00000000B488: 3E000082
	s_wait_kmcnt 0x0                                           // 00000000B48C: BFC70000
	v_add_nc_u64_e32 v[2:3], s[6:7], v[0:1]                    // 00000000B490: 50040006
	v_add_nc_u64_e32 v[4:5], s[2:3], v[0:1]                    // 00000000B494: 50080002
	v_add_nc_u64_e32 v[0:1], s[4:5], v[0:1]                    // 00000000B498: 50000004
	global_load_b64 v[6:7], v[2:3], off                        // 00000000B49C: EE05407C 00000006 00000002
	global_load_b64 v[8:9], v[4:5], off                        // 00000000B4A8: EE05407C 00000008 00000004
	s_wait_loadcnt 0x0                                         // 00000000B4B4: BFC00000
	v_pk_fma_f32 v[2:3], v[8:9], v[8:9], v[6:7] op_sel:[0,0,1] op_sel_hi:[1,0,0]// 00000000B4B8: CC1F2002 0C1A1108
	global_store_b64 v[0:1], v[2:3], off                       // 00000000B4C0: EE06C07C 01000000 00000000
	s_endpgm                                                   // 00000000B4CC: BFB00000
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

000000000000b500 <shfl_up_in_place>:
	s_clause 0x1                                               // 00000000B500: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000000B504: F4000080 F800002C
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000B50C: F4004100 F8000000
	s_wait_xcnt 0x0                                            // 00000000B514: BFC50000
	s_bfe_u32 s0, ttmp6, 0x4000c                               // 00000000B518: 9300FF72 0004000C
	s_and_b32 s1, ttmp6, 15                                    // 00000000B520: 8B018F72
	s_add_co_i32 s0, s0, 1                                     // 00000000B524: 81008100
	s_getreg_b32 s3, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000B528: B883199C
	s_mul_i32 s0, ttmp9, s0                                    // 00000000B52C: 96000075
	v_mbcnt_lo_u32_b32 v2, -1, 0                               // 00000000B530: D71F0002 000100C1
	s_add_co_i32 s1, s1, s0                                    // 00000000B538: 81010001
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B53C: BF870091
	v_add_nc_u32_e32 v3, -1, v2                                // 00000000B540: 4A0604C1
	v_cmp_gt_i32_e32 vcc_lo, 0, v3                             // 00000000B544: 7C880680
	s_wait_kmcnt 0x0                                           // 00000000B548: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000000B54C: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s3, 0                                         // 00000000B554: BF068003
	v_cndmask_b32_e32 v2, v3, v2, vcc_lo                       // 00000000B558: 02040503
	s_cselect_b32 s0, ttmp9, s1                                // 00000000B55C: 98000175
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000B560: BF870119
	v_mad_u32 v0, s0, s2, v0                                   // 00000000B564: D6350000 04000400
	v_lshlrev_b32_e32 v2, 2, v2                                // 00000000B56C: 30040482
	global_load_b32 v1, v0, s[6:7] scale_offset                // 00000000B570: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 00000000B57C: BFC00000
	ds_bpermute_b32 v1, v2, v1                                 // 00000000B580: DACC0000 01000102
	s_wait_dscnt 0x0                                           // 00000000B588: BFC60000
	global_store_b32 v0, v1, s[4:5] scale_offset               // 00000000B58C: EE068004 00810000 00000000
	s_endpgm                                                   // 00000000B598: BFB00000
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

000000000000b600 <saturate>:
	s_clause 0x1                                               // 00000000B600: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000000B604: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000000B60C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000000B614: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000000B61C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000000B620: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000B624: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000000B628: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000000B62C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000000B630: 81050405
	s_wait_kmcnt 0x0                                           // 00000000B634: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000000B638: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000000B640: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000000B644: 98040575
	v_mad_u32 v0, s4, s2, v0                                   // 00000000B648: D6350000 04000404
	s_mov_b32 s2, exec_lo                                      // 00000000B650: BE82007E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000B654: BF870001
	v_cmpx_gt_i32_e64 s3, v0                                   // 00000000B658: D4C4007E 00020003
	s_cbranch_execz 31                                         // 00000000B660: BFA5001F <saturate+0xe0>
	s_clause 0x1                                               // 00000000B664: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000B668: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000B670: F4002080 F8000010
	s_wait_kmcnt 0x0                                           // 00000000B678: BFC70000
	s_clause 0x1                                               // 00000000B67C: BF850001
	global_load_b32 v3, v0, s[6:7] scale_offset                // 00000000B680: EE050006 00010003 00000000
	global_load_b32 v6, v0, s[2:3] scale_offset                // 00000000B68C: EE050002 00010006 00000000
	s_wait_xcnt 0x0                                            // 00000000B698: BFC50000
	v_lshlrev_b32_e32 v0, 2, v0                                // 00000000B69C: 30000082
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B6A0: BF870091
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000B6A4: 3402009F
	v_lshl_add_u64 v[4:5], v[0:1], 2, s[4:5]                   // 00000000B6A8: D6520004 00110500
	s_wait_loadcnt 0x0                                         // 00000000B6B0: BFC00000
	v_add_nc_u32_e64 v0, v3, v6 clamp                          // 00000000B6B4: D5258000 00020D03
	v_sub_nc_u32_e64 v1, v3, v6 clamp                          // 00000000B6BC: D5268001 00020D03
	v_add_nc_i32 v2, v3, v6 clamp                              // 00000000B6C4: D7268002 00020D03
	v_sub_nc_i32 v3, v3, v6 clamp                              // 00000000B6CC: D7258003 00020D03
	global_store_b128 v[4:5], v[0:3], off                      // 00000000B6D4: EE07407C 00000000 00000004
	s_endpgm                                                   // 00000000B6E0: BFB00000

000000000000b6e4 <_Z3mixjj>:
	s_wait_loadcnt_dscnt 0x0                                   // 00000000B6E4: BFC80000
	s_wait_kmcnt 0x0                                           // 00000000B6E8: BFC70000
	v_dual_add_nc_u32 v2, v0, v1 :: v_dual_bitop2_b32 v1, 7, v1 bitop3:0x40// 00000000B6EC: CF412100 00010087 01400102
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000B6F8: BF870111
	v_add_nc_u32_e32 v3, v2, v0                                // 00000000B6FC: 4A060102
	v_cmp_eq_u32_e32 vcc_lo, 1, v1                             // 00000000B700: 7C940281
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000B704: BF870122
	v_dual_add_nc_u32 v4, v3, v0 :: v_dual_cndmask_b32 v2, v2, v3, vcc_lo// 00000000B708: CF409103 00000102 026A0304
	v_cmp_eq_u32_e32 vcc_lo, 2, v1                             // 00000000B714: 7C940282
	v_add_nc_u32_e32 v3, v4, v0                                // 00000000B718: 4A060104
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000B71C: BF870123
	v_cndmask_b32_e32 v2, v2, v4, vcc_lo                       // 00000000B720: 02040902
	v_cmp_eq_u32_e32 vcc_lo, 3, v1                             // 00000000B724: 7C940283
	v_dual_add_nc_u32 v4, v3, v0 :: v_dual_cndmask_b32 v2, v2, v3, vcc_lo// 00000000B728: CF409103 00000102 026A0304
	v_cmp_eq_u32_e32 vcc_lo, 4, v1                             // 00000000B734: 7C940284
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000B738: BF870192
	v_add_nc_u32_e32 v3, v4, v0                                // 00000000B73C: 4A060104
	v_cndmask_b32_e32 v2, v2, v4, vcc_lo                       // 00000000B740: 02040902
	v_cmp_eq_u32_e32 vcc_lo, 5, v1                             // 00000000B744: 7C940285
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000B748: BF870122
	v_dual_add_nc_u32 v4, v3, v0 :: v_dual_cndmask_b32 v2, v2, v3, vcc_lo// 00000000B74C: CF409103 00000102 026A0304
	v_cmp_eq_u32_e32 vcc_lo, 6, v1                             // 00000000B758: 7C940286
	v_dual_add_nc_u32 v3, v4, v0 :: v_dual_lshrrev_b32 v0, 3, v0// 00000000B75C: CF415104 00000083 00000003
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000B768: BF870123
	v_cndmask_b32_e32 v2, v2, v4, vcc_lo                       // 00000000B76C: 02040902
	v_cmp_eq_u32_e32 vcc_lo, 7, v1                             // 00000000B770: 7C940287
	v_cndmask_b32_e32 v1, v2, v3, vcc_lo                       // 00000000B774: 02020702
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000B778: BF870001
	v_xor_b32_e32 v0, v1, v0                                   // 00000000B77C: 3A000101
	s_set_pc_i64 s[30:31]                                      // 00000000B780: BE80481E

000000000000b784 <_Z5twicejj>:
	s_wait_loadcnt_dscnt 0x0                                   // 00000000B784: BFC80000
	s_wait_kmcnt 0x0                                           // 00000000B788: BFC70000
	s_mov_b32 s2, s33                                          // 00000000B78C: BE820021
	s_mov_b32 s33, s32                                         // 00000000B790: BEA10020
	s_xor_saveexec_b32 s0, -1                                  // 00000000B794: BE8024C1
	scratch_store_b32 off, v8, s33                             // 00000000B798: ED068021 04000000 00000000
	s_wait_xcnt 0x0                                            // 00000000B7A4: BFC50000
	s_mov_b32 exec_lo, s0                                      // 00000000B7A8: BEFE0000
	v_writelane_b32 v8, s30, 0                                 // 00000000B7AC: D7610008 0001001E
	s_add_co_i32 s32, s32, 16                                  // 00000000B7B4: 81209020
	v_writelane_b32 v8, s31, 1                                 // 00000000B7B8: D7610008 0001021F
	s_get_pc_i64 s[0:1]                                        // 00000000B7C0: BE804700
	s_add_nc_u64 s[0:1], s[0:1], lit64(0xffffffffffffff20)     // 00000000B7C4: A980FE00 FFFFFF20 FFFFFFFF
	v_dual_mov_b32 v5, v1 :: v_dual_mov_b32 v6, v0             // 00000000B7D0: CA100101 05060100
	s_swap_pc_i64 s[30:31], s[0:1]                             // 00000000B7D8: BE9E4900
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000B7DC: BF870111
	v_dual_mov_b32 v7, v0 :: v_dual_mov_b32 v0, v5             // 00000000B7E0: CA100100 07000105
	v_mov_b32_e32 v1, v6                                       // 00000000B7E8: 7E020306
	s_swap_pc_i64 s[30:31], s[0:1]                             // 00000000B7EC: BE9E4900
	v_readlane_b32 s30, v8, 0                                  // 00000000B7F0: D760001E 00010108
	s_delay_alu instid0(VALU_DEP_3)                            // 00000000B7F8: BF870003
	v_add_nc_u32_e32 v0, v0, v7                                // 00000000B7FC: 4A000F00
	v_readlane_b32 s31, v8, 1                                  // 00000000B800: D760001F 00010308
	s_mov_b32 s32, s33                                         // 00000000B808: BEA00021
	s_xor_saveexec_b32 s0, -1                                  // 00000000B80C: BE8024C1
	scratch_load_b32 v8, off, s33                              // 00000000B810: ED050021 00000008 00000000
	s_wait_xcnt 0x0                                            // 00000000B81C: BFC50000
	s_mov_b32 exec_lo, s0                                      // 00000000B820: BEFE0000
	s_mov_b32 s33, s2                                          // 00000000B824: BEA10002
	s_wait_loadcnt 0x0                                         // 00000000B828: BFC00000
	s_set_pc_i64 s[30:31]                                      // 00000000B82C: BE80481E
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

000000000000b900 <calls>:
	s_clause 0x1                                               // 00000000B900: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000000B904: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000000B90C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000000B914: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000000B91C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000000B920: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000B924: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000000B928: 96040475
	s_mov_b32 s32, 0                                           // 00000000B92C: BEA00080
	s_add_co_i32 s5, s5, s4                                    // 00000000B930: 81050405
	s_wait_kmcnt 0x0                                           // 00000000B934: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000000B938: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000000B940: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000000B944: 98040575
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000B948: BF8700A9
	v_mad_u32 v10, s4, s2, v0                                  // 00000000B94C: D635000A 04000404
	s_mov_b32 s2, exec_lo                                      // 00000000B954: BE82007E
	v_cmpx_gt_i32_e64 s3, v10                                  // 00000000B958: D4C4007E 00021403
	s_cbranch_execz 45                                         // 00000000B960: BFA5002D <calls+0x118>
	s_clause 0x1                                               // 00000000B964: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000B968: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000B970: F4002080 F8000010
	s_wait_xcnt 0x0                                            // 00000000B978: BFC50000
	s_get_pc_i64 s[0:1]                                        // 00000000B97C: BE804700
	s_add_nc_u64 s[0:1], s[0:1], lit64(0xfffffffffffffe04)     // 00000000B980: A980FE00 FFFFFE04 FFFFFFFF
	s_wait_kmcnt 0x0                                           // 00000000B98C: BFC70000
	s_clause 0x1                                               // 00000000B990: BF850001
	global_load_b32 v9, v10, s[6:7] scale_offset               // 00000000B994: EE050006 00010009 0000000A
	global_load_b32 v1, v10, s[2:3] scale_offset               // 00000000B9A0: EE050002 00010001 0000000A
	s_wait_loadcnt 0x1                                         // 00000000B9AC: BFC00001
	v_dual_mov_b32 v0, v9 :: v_dual_ashrrev_i32 v11, 31, v10   // 00000000B9B0: CA2C0109 000A149F
	s_swap_pc_i64 s[30:31], s[0:1]                             // 00000000B9B8: BE9E4900
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000B9BC: BF8700A1
	v_dual_mov_b32 v5, v0 :: v_dual_bitop2_b32 v0, 1, v9 bitop3:0x40// 00000000B9C0: CF212100 00000081 00400905
	s_mov_b32 s0, exec_lo                                      // 00000000B9CC: BE80007E
	v_cmpx_eq_u32_e32 1, v0                                    // 00000000B9D0: 7D940081
	s_cbranch_execz 10                                         // 00000000B9D4: BFA5000A <calls+0x100>
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(SALU_CYCLE_1)// 00000000B9D8: BF8704B2
	v_dual_mov_b32 v0, v5 :: v_dual_mov_b32 v1, v9             // 00000000B9DC: CA100105 00000109
	s_get_pc_i64 s[2:3]                                        // 00000000B9E4: BE824700
	s_add_nc_u64 s[2:3], s[2:3], lit64(0xfffffffffffffcfc)     // 00000000B9E8: A982FE02 FFFFFCFC FFFFFFFF
	s_swap_pc_i64 s[30:31], s[2:3]                             // 00000000B9F4: BE9E4902
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000B9F8: BF870001
	v_add_nc_u32_e32 v5, v0, v5                                // 00000000B9FC: 4A0A0B00
	s_or_b32 exec_lo, exec_lo, s0                              // 00000000BA00: 8C7E007E
	v_lshl_add_u64 v[0:1], v[10:11], 2, s[4:5]                 // 00000000BA04: D6520000 0011050A
	global_store_b32 v[0:1], v5, off                           // 00000000BA0C: EE06807C 02800000 00000000
	s_endpgm                                                   // 00000000BA18: BFB00000
	s_nop 0                                                    // 00000000BA1C: BF800000
	s_nop 0                                                    // 00000000BA20: BF800000
	s_nop 0                                                    // 00000000BA24: BF800000
	s_nop 0                                                    // 00000000BA28: BF800000
	s_nop 0                                                    // 00000000BA2C: BF800000
	s_nop 0                                                    // 00000000BA30: BF800000
	s_nop 0                                                    // 00000000BA34: BF800000
	s_nop 0                                                    // 00000000BA38: BF800000
	s_nop 0                                                    // 00000000BA3C: BF800000
	s_nop 0                                                    // 00000000BA40: BF800000
	s_nop 0                                                    // 00000000BA44: BF800000
	s_nop 0                                                    // 00000000BA48: BF800000
	s_nop 0                                                    // 00000000BA4C: BF800000
	s_nop 0                                                    // 00000000BA50: BF800000
	s_nop 0                                                    // 00000000BA54: BF800000
	s_nop 0                                                    // 00000000BA58: BF800000
	s_nop 0                                                    // 00000000BA5C: BF800000
	s_nop 0                                                    // 00000000BA60: BF800000
	s_nop 0                                                    // 00000000BA64: BF800000
	s_nop 0                                                    // 00000000BA68: BF800000
	s_nop 0                                                    // 00000000BA6C: BF800000
	s_nop 0                                                    // 00000000BA70: BF800000
	s_nop 0                                                    // 00000000BA74: BF800000
	s_nop 0                                                    // 00000000BA78: BF800000
	s_nop 0                                                    // 00000000BA7C: BF800000
	s_nop 0                                                    // 00000000BA80: BF800000
	s_nop 0                                                    // 00000000BA84: BF800000
	s_nop 0                                                    // 00000000BA88: BF800000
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

000000000000bb00 <dpp_gfx12>:
	s_load_b32 s4, s[0:1], 0x2c                                // 00000000BB00: F4000100 F800002C
	s_bfe_u32 s5, ttmp6, 0x4000c                               // 00000000BB08: 9305FF72 0004000C
	s_wait_xcnt 0x0                                            // 00000000BB10: BFC50000
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000000BB14: F4004000 F8000000
	s_add_co_i32 s5, s5, 1                                     // 00000000BB1C: 81058105
	s_and_b32 s6, ttmp6, 15                                    // 00000000BB20: 8B068F72
	s_mul_i32 s5, ttmp9, s5                                    // 00000000BB24: 96050575
	s_getreg_b32 s7, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000BB28: B887199C
	s_add_co_i32 s6, s6, s5                                    // 00000000BB2C: 81060506
	v_dual_mov_b32 v1, -1 :: v_dual_mov_b32 v3, -1             // 00000000BB30: CF2080C1 000000C1 03000001
	s_wait_kmcnt 0x0                                           // 00000000BB3C: BFC70000
	s_and_b32 s4, s4, 0xffff                                   // 00000000BB40: 8B04FF04 0000FFFF
	s_cmp_eq_u32 s7, 0                                         // 00000000BB48: BF068007
	s_cselect_b32 s5, ttmp9, s6                                // 00000000BB4C: 98050675
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(VALU_DEP_2)// 00000000BB50: BF870159
	v_mad_u32 v0, s5, s4, v0                                   // 00000000BB54: D6350000 04000805
	global_load_b32 v5, v0, s[2:3] scale_offset                // 00000000BB5C: EE050002 00010005 00000000
	v_mul_lo_u32 v6, v0, 6                                     // 00000000BB68: D72C0006 00010D00
	s_wait_xcnt 0x0                                            // 00000000BB70: BFC50000
	v_dual_mov_b32 v0, -1 :: v_dual_mov_b32 v2, -1             // 00000000BB74: CF2080C1 000000C1 02000000
	v_ashrrev_i32_e32 v7, 31, v6                               // 00000000BB80: 340E0C9F
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000BB84: BF870001
	v_lshl_add_u64 v[6:7], v[6:7], 2, s[0:1]                   // 00000000BB88: D6520006 00010506
	s_wait_loadcnt 0x0                                         // 00000000BB90: BFC00000
	v_mov_b32_e32 v4, v5                                       // 00000000BB94: 7E080305
	v_mov_b32_dpp v0, v5 row_share:3 row_mask:0xf bank_mask:0xf// 00000000BB98: 7E0002FA FF015305
	v_mov_b32_dpp v1, v5 row_xmask:5 row_mask:0xf bank_mask:0xf// 00000000BBA0: 7E0202FA FF016505
	v_mov_b32_dpp v2, v5 quad_perm:[3,2,1,0] row_mask:0xf bank_mask:0xf// 00000000BBA8: 7E0402FA FF001B05
	v_mov_b32_dpp v3, v5 row_shr:1 row_mask:0xf bank_mask:0xf  // 00000000BBB0: 7E0602FA FF011105
	v_mov_b32_dpp v4, v4 dpp8:[0,1,2,3,4,5,6,7]                // 00000000BBB8: 7E0802E9 FAC68804
	v_mov_b32_dpp v5, v5 dpp8:[1,2,3,4,5,6,7,0]                // 00000000BBC0: 7E0A02E9 1F58D105
	s_clause 0x1                                               // 00000000BBC8: BF850001
	global_store_b128 v[6:7], v[0:3], off                      // 00000000BBCC: EE07407C 00000000 00000006
	global_store_b64 v[6:7], v[4:5], off offset:16             // 00000000BBD8: EE06C07C 02000000 00001006
	s_endpgm                                                   // 00000000BBE4: BFB00000
	s_nop 0                                                    // 00000000BBE8: BF800000
	s_nop 0                                                    // 00000000BBEC: BF800000
	s_nop 0                                                    // 00000000BBF0: BF800000
	s_nop 0                                                    // 00000000BBF4: BF800000
	s_nop 0                                                    // 00000000BBF8: BF800000
	s_nop 0                                                    // 00000000BBFC: BF800000

000000000000bc00 <wide_math>:
	s_clause 0x1                                               // 00000000BC00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000000BC04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000000BC0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000000BC14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000000BC1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000000BC20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000BC24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000000BC28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000000BC2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000000BC30: 81050405
	s_wait_kmcnt 0x0                                           // 00000000BC34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000000BC38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000000BC40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000000BC44: 98040575
	v_mad_u32 v0, s4, s2, v0                                   // 00000000BC48: D6350000 04000404
	s_mov_b32 s2, exec_lo                                      // 00000000BC50: BE82007E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000BC54: BF870001
	v_cmpx_gt_i32_e64 s3, v0                                   // 00000000BC58: D4C4007E 00020003
	s_cbranch_execz 62                                         // 00000000BC60: BFA5003E <wide_math+0x15c>
	s_clause 0x1                                               // 00000000BC64: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000BC68: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000BC70: F4002080 F8000010
	s_wait_xcnt 0x0                                            // 00000000BC78: BFC50000
	s_mov_b64 s[0:1], lit64(0x3fd7ae147ae147ae)                // 00000000BC7C: BE8001FE 7AE147AE 3FD7AE14
	s_wait_kmcnt 0x0                                           // 00000000BC88: BFC70000
	s_clause 0x1                                               // 00000000BC8C: BF850001
	global_load_b32 v7, v0, s[6:7] scale_offset                // 00000000BC90: EE050006 00010007 00000000
	global_load_b32 v10, v0, s[2:3] scale_offset               // 00000000BC9C: EE050002 0001000A 00000000
	s_wait_xcnt 0x0                                            // 00000000BCA8: BFC50000
	v_lshl_add_u32 v0, v0, 1, v0                               // 00000000BCAC: D6460000 04010300
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000BCB4: BF870091
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000BCB8: 3402009F
	v_lshl_add_u64 v[8:9], v[0:1], 3, s[4:5]                   // 00000000BCBC: D6520008 00110700
	s_wait_loadcnt 0x1                                         // 00000000BCC4: BFC00001
	v_cvt_f64_u32_e32 v[2:3], v7                               // 00000000BCC8: 7E042D07
	s_wait_loadcnt 0x0                                         // 00000000BCCC: BFC00000
	v_cvt_f64_u32_e32 v[4:5], v10                              // 00000000BCD0: 7E082D0A
	v_mad_u32 v6, v10, v7, 0x3039                              // 00000000BCD4: D6350006 03FE0F0A 00003039
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 00000000BCE0: BF8704A2
	v_fma_f64 v[4:5], v[2:3], s[0:1], -v[4:5]                  // 00000000BCE4: D6140004 84100102
	s_mov_b64 s[0:1], lit64(0x123456789abcdef)                 // 00000000BCEC: BE8001FE 89ABCDEF 01234567
	v_mad_nc_u64_u32 v[2:3], 0x7f4a7c15, v10, s[0:1]           // 00000000BCF8: D6FA0002 000214FF 7F4A7C15
	s_mov_b64 s[0:1], lit64(0x3ff000001ad7f29b)                // 00000000BD04: BE8001FE 1AD7F29B 3FF00000
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000BD10: BF870121
	v_mad_u32 v3, 0x7f4a7c15, v7, v3                           // 00000000BD14: D6350003 040E0EFF 7F4A7C15
	v_alignbit_b32 v7, v7, v10, 17                             // 00000000BD20: D6160007 02461507
	v_mad_u32 v3, 0x9e3779b9, v10, v3                          // 00000000BD28: D6350003 040E14FF 9E3779B9
	v_fmaak_f64 v[4:5], s[0:1], v[4:5], lit64(0xc21e449a94000000)// 00000000BD34: 48080800 94000000 C21E449A
	s_clause 0x1                                               // 00000000BD40: BF850001
	global_store_b128 v[8:9], v[2:5], off                      // 00000000BD44: EE07407C 01000000 00000008
	global_store_b64 v0, v[6:7], s[4:5] offset:16 scale_offset // 00000000BD50: EE06C004 03010000 00001000
	s_endpgm                                                   // 00000000BD5C: BFB00000
	s_nop 0                                                    // 00000000BD60: BF800000
	s_nop 0                                                    // 00000000BD64: BF800000
	s_nop 0                                                    // 00000000BD68: BF800000
	s_nop 0                                                    // 00000000BD6C: BF800000
	s_nop 0                                                    // 00000000BD70: BF800000
	s_nop 0                                                    // 00000000BD74: BF800000
	s_nop 0                                                    // 00000000BD78: BF800000
	s_nop 0                                                    // 00000000BD7C: BF800000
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

000000000000be00 <buffer_copy>:
	s_clause 0x2                                               // 00000000BE00: BF850002
	s_load_b32 s2, s[0:1], 0x2c                                // 00000000BE04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000000BE0C: F40000C0 F8000018
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000BE14: F4004100 F8000000
	s_wait_xcnt 0x0                                            // 00000000BE1C: BFC50000
	s_bfe_u32 s0, ttmp6, 0x4000c                               // 00000000BE20: 9300FF72 0004000C
	s_and_b32 s1, ttmp6, 15                                    // 00000000BE28: 8B018F72
	s_add_co_i32 s0, s0, 1                                     // 00000000BE2C: 81008100
	s_getreg_b32 s8, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000BE30: B888199C
	s_mul_i32 s0, ttmp9, s0                                    // 00000000BE34: 96000075
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000BE38: BF870009
	s_add_co_i32 s1, s1, s0                                    // 00000000BE3C: 81010001
	s_wait_kmcnt 0x0                                           // 00000000BE40: BFC70000
	s_and_b32 s0, s2, 0xffff                                   // 00000000BE44: 8B00FF02 0000FFFF
	s_cmp_eq_u32 s8, 0                                         // 00000000BE4C: BF068008
	s_mov_b32 s8, 0                                            // 00000000BE50: BE880080
	s_cselect_b32 s1, ttmp9, s1                                // 00000000BE54: 98010175
	s_lshl_b32 s2, s3, 2                                       // 00000000BE58: 84028203
	s_mul_i32 s1, s1, s0                                       // 00000000BE5C: 96010001
	s_lshl_b32 s9, s3, 27                                      // 00000000BE60: 84099B03
	v_add_lshl_u32 v0, s1, v0, 2                               // 00000000BE64: D6470000 020A0001
	s_ashr_i32 s3, s2, 31                                      // 00000000BE6C: 86039F02
	s_or_b64 s[0:1], s[6:7], s[8:9]                            // 00000000BE70: 8C800806
	s_lshr_b64 s[2:3], s[2:3], 7                               // 00000000BE74: 85828702
	buffer_load_b32 v1, v0, s[0:3], null offen                 // 00000000BE78: C405007C 40800001 00000000
	s_wait_xcnt 0x0                                            // 00000000BE84: BFC50000
	s_or_b64 s[0:1], s[4:5], lit64(0xfe00000000000000)         // 00000000BE88: 8C80FE04 00000000 FE000000
	s_mov_b32 s2, 0xffffff                                     // 00000000BE94: BE8200FF 00FFFFFF
	s_mov_b32 s3, s8                                           // 00000000BE9C: BE830008
	s_wait_loadcnt 0x0                                         // 00000000BEA0: BFC00000
	v_add_nc_u32_e32 v1, 1, v1                                 // 00000000BEA4: 4A020281
	buffer_store_b32 v1, v0, s[0:3], null offen                // 00000000BEA8: C406807C 40800001 00000000
	s_endpgm                                                   // 00000000BEB4: BFB00000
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

000000000000bf00 <scalar_small>:
	s_clause 0x1                                               // 00000000BF00: BF850001
	s_load_b96 s[4:6], s[0:1], 0x10                            // 00000000BF04: F400A100 F8000010
	s_load_b32 s8, s[0:1], 0x2c                                // 00000000BF0C: F4000200 F800002C
	s_wait_kmcnt 0x0                                           // 00000000BF14: BFC70000
	s_ashr_i32 s3, s6, 31                                      // 00000000BF18: 86039F06
	s_mov_b32 s2, s6                                           // 00000000BF1C: BE820006
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000BF20: BF870499
	s_add_nc_u64 s[4:5], s[4:5], s[2:3]                        // 00000000BF24: A9840204
	s_add_nc_u64 s[2:3], s[4:5], s[2:3]                        // 00000000BF28: A9820204
	s_clause 0x1                                               // 00000000BF2C: BF850001
	s_load_i16 s9, s[2:3], 0x2                                 // 00000000BF30: F4014241 F8000002
	s_load_u8 s10, s[4:5], 0x0                                 // 00000000BF38: F4012282 F8000000
	s_load_b64 s[6:7], s[0:1], 0x0                             // 00000000BF40: F4002180 F8000000
	s_wait_xcnt 0x0                                            // 00000000BF48: BFC50000
	s_bfe_u32 s0, ttmp6, 0x4000c                               // 00000000BF4C: 9300FF72 0004000C
	s_and_b32 s2, ttmp6, 15                                    // 00000000BF54: 8B028F72
	s_add_co_i32 s0, s0, 1                                     // 00000000BF58: 81008100
	s_getreg_b32 s3, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000BF5C: B883199C
	s_mul_i32 s0, ttmp9, s0                                    // 00000000BF60: 96000075
	s_and_b32 s1, s8, 0xffff                                   // 00000000BF64: 8B01FF08 0000FFFF
	s_add_co_i32 s2, s2, s0                                    // 00000000BF6C: 81020002
	s_cmp_eq_u32 s3, 0                                         // 00000000BF70: BF068003
	s_cselect_b32 s0, ttmp9, s2                                // 00000000BF74: 98000275
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_2) | instid1(SALU_CYCLE_1)// 00000000BF78: BF8704B9
	v_mad_u32 v0, s0, s1, v0                                   // 00000000BF7C: D6350000 04000200
	s_wait_kmcnt 0x0                                           // 00000000BF84: BFC70000
	s_mul_i32 s0, s9, 3                                        // 00000000BF88: 96008309
	s_add_co_i32 s0, s0, s10                                   // 00000000BF8C: 81000A00
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000BF90: BF870009
	v_mov_b32_e32 v1, s0                                       // 00000000BF94: 7E020200
	global_store_b32 v0, v1, s[6:7] scale_offset               // 00000000BF98: EE068006 00810000 00000000
	s_endpgm                                                   // 00000000BFA4: BFB00000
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

000000000000c000 <wmma12>:
	s_clause 0x1                                               // 00000000C000: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000C004: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000C00C: F4002080 F8000010
	v_and_b32_e32 v1, 0x3f0, v0                                // 00000000C014: 360200FF 000003F0
	v_and_b32_e32 v106, 15, v0                                 // 00000000C01C: 36D4008F
	s_wait_xcnt 0x0                                            // 00000000C020: BFC50000
	s_mov_b32 s0, 6                                            // 00000000C024: BE800086
	s_mov_b32 s1, 4                                            // 00000000C028: BE810084
	s_mov_b32 s8, 0                                            // 00000000C02C: BE880080
	v_lshl_add_u32 v117, v0, 7, v1                             // 00000000C030: D6460075 04050F00
	v_lshlrev_b32_e32 v19, 5, v106                             // 00000000C038: 3026D485
	s_mov_b32 s9, 0                                            // 00000000C03C: BE890080
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C040: BF870091
	v_dual_lshrrev_b32 v51, 4, v0 :: v_dual_add_nc_u32 v18, v1, v19// 00000000C044: CF550084 00000101 12001333
	v_dual_lshlrev_b32 v16, 2, v106 :: v_dual_lshlrev_b32 v50, 3, v51// 00000000C050: CF451082 006A0083 32003310
	v_lshlrev_b32_e32 v116, 5, v51                             // 00000000C05C: 30E86685
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_4) | instid1(VALU_DEP_1)// 00000000C060: BF8700D2
	v_lshl_or_b32 v22, v1, 6, v16                              // 00000000C064: D6560016 04410D01
	s_wait_kmcnt 0x0                                           // 00000000C06C: BFC70000
	global_load_b32 v2, v22, s[2:3]                            // 00000000C070: EE050002 00000002 00000016
	s_wait_loadcnt 0x0                                         // 00000000C07C: BFC00000
	v_mul_hi_u32 v3, 0x4ec4ec4f, v2                            // 00000000C080: D72D0003 000204FF 4EC4EC4F
	v_dual_lshlrev_b32 v21, 2, v18 :: v_dual_lshrrev_b32 v3, 2, v3// 00000000C08C: CF455082 00120082 03000315
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C098: BF870091
	v_mul_lo_u32 v3, v3, 13                                    // 00000000C09C: D72C0003 00011B03
	v_sub_nc_u32_e32 v2, v2, v3                                // 00000000C0A4: 4C040702
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C0A8: BF870091
	v_add_nc_u32_e32 v2, -6, v2                                // 00000000C0AC: 4A0404C6
	v_cvt_f32_i32_e32 v2, v2                                   // 00000000C0B0: 7E040B02
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C0B4: BF870091
	v_cvt_f16_f32_e32 v2, v2                                   // 00000000C0B8: 7E041502
	v_mul_f16_e32 v17, 0.5, v2                                 // 00000000C0BC: 6A2204F0
	s_clause 0x4                                               // 00000000C0C0: BF850004
	global_load_b32 v20, v18, s[6:7] offset:56 scale_offset    // 00000000C0C4: EE050006 00010014 00003812
	global_load_b128 v[6:9], v21, s[6:7] offset:32             // 00000000C0D0: EE05C006 00000006 00002015
	global_load_b128 v[10:13], v21, s[6:7] offset:16           // 00000000C0DC: EE05C006 0000000A 00001015
	global_load_b128 v[2:5], v21, s[6:7]                       // 00000000C0E8: EE05C006 00000002 00000015
	global_load_b64 v[14:15], v21, s[6:7] offset:48            // 00000000C0F4: EE054006 0000000E 00003015
	s_wait_loadcnt 0x1                                         // 00000000C100: BFC00001
	s_wait_xcnt 0x4                                            // 00000000C104: BFC50004
	v_mul_hi_u32 v18, 0xf0f0f0f1, v2                           // 00000000C108: D72D0012 000204FF F0F0F0F1
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C114: BF870091
	v_lshrrev_b32_e32 v18, 4, v18                              // 00000000C118: 32242484
	v_lshl_add_u32 v18, v18, 4, v18                            // 00000000C11C: D6460012 04490912
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000C124: BF8700A1
	v_sub_nc_u32_e32 v2, v2, v18                               // 00000000C128: 4C042502
	v_mul_hi_u32 v18, 0xf0f0f0f1, v3                           // 00000000C12C: D72D0012 000206FF F0F0F0F1
	v_lshrrev_b32_e32 v18, 4, v18                              // 00000000C138: 32242484
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000C13C: BF870113
	v_add_nc_u32_e32 v2, -8, v2                                // 00000000C140: 4A0404C8
	v_lshl_add_u32 v18, v18, 4, v18                            // 00000000C144: D6460012 04490912
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000C14C: BF870112
	v_cvt_f32_i32_e32 v2, v2                                   // 00000000C150: 7E040B02
	v_sub_nc_u32_e32 v3, v3, v18                               // 00000000C154: 4C062503
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_3)// 00000000C158: BF8701A2
	v_cvt_f16_f32_e32 v2, v2                                   // 00000000C15C: 7E041502
	v_or_b32_e32 v18, 0x80, v22                                // 00000000C160: 38242CFF 00000080
	v_add_nc_u32_e32 v3, -8, v3                                // 00000000C168: 4A0606C8
	global_load_b32 v18, v18, s[2:3]                           // 00000000C16C: EE050002 00000012 00000012
	v_cvt_f32_i32_e32 v3, v3                                   // 00000000C178: 7E060B03
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C17C: BF870091
	v_cvt_f16_f32_e32 v3, v3                                   // 00000000C180: 7E061503
	v_pack_b32_f16 v2, v2, v3                                  // 00000000C184: D7110002 00020702
	global_load_b32 v3, v22, s[2:3] offset:64                  // 00000000C18C: EE050002 00000003 00004016
	v_pk_mul_f16 v2, 0x3400, v2 op_sel_hi:[0,1]                // 00000000C198: CC104002 100204FF 00003400
	s_wait_loadcnt 0x0                                         // 00000000C1A4: BFC00000
	v_mul_hi_u32 v21, 0x4ec4ec4f, v3                           // 00000000C1A8: D72D0015 000206FF 4EC4EC4F
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C1B4: BF870091
	v_lshrrev_b32_e32 v21, 2, v21                              // 00000000C1B8: 322A2A82
	v_mul_lo_u32 v21, v21, 13                                  // 00000000C1BC: D72C0015 00011B15
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000C1C4: BF870121
	v_sub_nc_u32_e32 v3, v3, v21                               // 00000000C1C8: 4C062B03
	v_mul_hi_u32 v21, 0x4ec4ec4f, v18                          // 00000000C1CC: D72D0015 000224FF 4EC4EC4F
	v_add_nc_u32_e32 v3, -6, v3                                // 00000000C1D8: 4A0606C6
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000C1DC: BF870191
	v_cvt_f32_i32_e32 v3, v3                                   // 00000000C1E0: 7E060B03
	v_lshrrev_b32_e32 v21, 2, v21                              // 00000000C1E4: 322A2A82
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000C1E8: BF870112
	v_cvt_f16_f32_e32 v3, v3                                   // 00000000C1EC: 7E061503
	v_mul_lo_u32 v21, v21, 13                                  // 00000000C1F0: D72C0015 00011B15
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C1F8: BF870091
	v_sub_nc_u32_e32 v18, v18, v21                             // 00000000C1FC: 4C242B12
	v_add_nc_u32_e32 v18, -6, v18                              // 00000000C200: 4A2424C6
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C204: BF870091
	v_cvt_f32_i32_e32 v18, v18                                 // 00000000C208: 7E240B12
	v_cvt_f16_f32_e32 v18, v18                                 // 00000000C20C: 7E241512
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C210: BF870091
	v_pack_b32_f16 v3, v3, v18                                 // 00000000C214: D7110003 00022503
	v_pk_mul_f16 v18, v3, 0.5 op_sel_hi:[1,0]                  // 00000000C21C: CC104012 0801E103
	v_mul_hi_u32 v3, 0xf0f0f0f1, v4                            // 00000000C224: D72D0003 000208FF F0F0F0F1
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C230: BF870091
	v_lshrrev_b32_e32 v3, 4, v3                                // 00000000C234: 32060684
	v_lshl_add_u32 v3, v3, 4, v3                               // 00000000C238: D6460003 040D0903
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000C240: BF8700A1
	v_sub_nc_u32_e32 v3, v4, v3                                // 00000000C244: 4C060704
	v_mul_hi_u32 v4, 0xf0f0f0f1, v5                            // 00000000C248: D72D0004 00020AFF F0F0F0F1
	v_lshrrev_b32_e32 v4, 4, v4                                // 00000000C254: 32080884
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C258: BF870091
	v_lshl_add_u32 v4, v4, 4, v4                               // 00000000C25C: D6460004 04110904
	v_dual_sub_nc_u32 v4, v5, v4 :: v_dual_add_nc_u32 v3, -8, v3// 00000000C264: CF510105 000400C8 03000304
	v_or_b32_e32 v5, 0x100, v22                                // 00000000C270: 380A2CFF 00000100
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000C278: BF870192
	v_add_nc_u32_e32 v4, -8, v4                                // 00000000C27C: 4A0808C8
	v_cvt_f32_i32_e32 v3, v3                                   // 00000000C280: 7E060B03
	global_load_b32 v5, v5, s[2:3]                             // 00000000C284: EE050002 00000005 00000005
	v_cvt_f32_i32_e32 v4, v4                                   // 00000000C290: 7E080B04
	v_cvt_f16_f32_e32 v3, v3                                   // 00000000C294: 7E061503
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C298: BF870092
	v_cvt_f16_f32_e32 v4, v4                                   // 00000000C29C: 7E081504
	v_pack_b32_f16 v3, v3, v4                                  // 00000000C2A0: D7110003 00020903
	global_load_b32 v4, v22, s[2:3] offset:192                 // 00000000C2A8: EE050002 00000004 0000C016
	v_pk_mul_f16 v3, 0x3400, v3 op_sel_hi:[0,1]                // 00000000C2B4: CC104003 100206FF 00003400
	s_wait_loadcnt 0x0                                         // 00000000C2C0: BFC00000
	v_mul_hi_u32 v21, 0x4ec4ec4f, v4                           // 00000000C2C4: D72D0015 000208FF 4EC4EC4F
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C2D0: BF870091
	v_lshrrev_b32_e32 v21, 2, v21                              // 00000000C2D4: 322A2A82
	v_mul_lo_u32 v21, v21, 13                                  // 00000000C2D8: D72C0015 00011B15
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000C2E0: BF8700A1
	v_sub_nc_u32_e32 v4, v4, v21                               // 00000000C2E4: 4C082B04
	v_mul_hi_u32 v21, 0x4ec4ec4f, v5                           // 00000000C2E8: D72D0015 00020AFF 4EC4EC4F
	v_dual_lshrrev_b32 v21, 2, v21 :: v_dual_add_nc_u32 v4, -6, v4// 00000000C2F4: CF550082 001500C6 04000415
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000C300: BF870111
	v_mul_lo_u32 v21, v21, 13                                  // 00000000C304: D72C0015 00011B15
	v_cvt_f32_i32_e32 v4, v4                                   // 00000000C30C: 7E080B04
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000C310: BF870191
	v_cvt_f16_f32_e32 v4, v4                                   // 00000000C314: 7E081504
	v_sub_nc_u32_e32 v5, v5, v21                               // 00000000C318: 4C0A2B05
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C31C: BF870091
	v_add_nc_u32_e32 v5, -6, v5                                // 00000000C320: 4A0A0AC6
	v_cvt_f32_i32_e32 v5, v5                                   // 00000000C324: 7E0A0B05
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C328: BF870091
	v_cvt_f16_f32_e32 v5, v5                                   // 00000000C32C: 7E0A1505
	v_pack_b32_f16 v4, v4, v5                                  // 00000000C330: D7110004 00020B04
	v_mul_hi_u32 v5, 0xf0f0f0f1, v11                           // 00000000C338: D72D0005 000216FF F0F0F0F1
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000C344: BF8700A2
	v_pk_mul_f16 v21, v4, 0.5 op_sel_hi:[1,0]                  // 00000000C348: CC104015 0801E104
	v_mul_hi_u32 v4, 0xf0f0f0f1, v10                           // 00000000C350: D72D0004 000214FF F0F0F0F1
	v_lshrrev_b32_e32 v4, 4, v4                                // 00000000C35C: 32080884
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C360: BF870091
	v_lshl_add_u32 v4, v4, 4, v4                               // 00000000C364: D6460004 04110904
	v_dual_sub_nc_u32 v4, v10, v4 :: v_dual_lshrrev_b32 v5, 4, v5// 00000000C36C: CF51510A 00040084 05000504
	v_or_b32_e32 v10, 0x180, v22                               // 00000000C378: 38142CFF 00000180
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000C380: BF870192
	v_add_nc_u32_e32 v4, -8, v4                                // 00000000C384: 4A0808C8
	v_lshl_add_u32 v5, v5, 4, v5                               // 00000000C388: D6460005 04150905
	global_load_b32 v10, v10, s[2:3]                           // 00000000C390: EE050002 0000000A 0000000A
	v_cvt_f32_i32_e32 v4, v4                                   // 00000000C39C: 7E080B04
	v_sub_nc_u32_e32 v5, v11, v5                               // 00000000C3A0: 4C0A0B0B
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000C3A4: BF870112
	v_cvt_f16_f32_e32 v4, v4                                   // 00000000C3A8: 7E081504
	v_add_nc_u32_e32 v5, -8, v5                                // 00000000C3AC: 4A0A0AC8
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C3B0: BF870091
	v_cvt_f32_i32_e32 v5, v5                                   // 00000000C3B4: 7E0A0B05
	v_cvt_f16_f32_e32 v5, v5                                   // 00000000C3B8: 7E0A1505
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_4) | instid1(VALU_DEP_1)// 00000000C3BC: BF8700D1
	v_pack_b32_f16 v4, v4, v5                                  // 00000000C3C0: D7110004 00020B04
	global_load_b32 v5, v22, s[2:3] offset:320                 // 00000000C3C8: EE050002 00000005 00014016
	v_pk_mul_f16 v4, 0x3400, v4 op_sel_hi:[0,1]                // 00000000C3D4: CC104004 100208FF 00003400
	s_wait_loadcnt 0x0                                         // 00000000C3E0: BFC00000
	v_mul_hi_u32 v11, 0x4ec4ec4f, v5                           // 00000000C3E4: D72D000B 00020AFF 4EC4EC4F
	v_lshrrev_b32_e32 v11, 2, v11                              // 00000000C3F0: 32161682
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C3F4: BF870091
	v_mul_lo_u32 v11, v11, 13                                  // 00000000C3F8: D72C000B 00011B0B
	v_sub_nc_u32_e32 v5, v5, v11                               // 00000000C400: 4C0A1705
	v_mul_hi_u32 v11, 0x4ec4ec4f, v10                          // 00000000C404: D72D000B 000214FF 4EC4EC4F
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C410: BF870091
	v_lshrrev_b32_e32 v11, 2, v11                              // 00000000C414: 32161682
	v_mul_lo_u32 v11, v11, 13                                  // 00000000C418: D72C000B 00011B0B
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000C420: BF870121
	v_dual_sub_nc_u32 v10, v10, v11 :: v_dual_add_nc_u32 v5, -6, v5// 00000000C424: CF51010A 000B00C6 0500050A
	v_mul_hi_u32 v11, 0xf0f0f0f1, v13                          // 00000000C430: D72D000B 00021AFF F0F0F0F1
	v_add_nc_u32_e32 v10, -6, v10                              // 00000000C43C: 4A1414C6
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000C440: BF870113
	v_cvt_f32_i32_e32 v5, v5                                   // 00000000C444: 7E0A0B05
	v_cvt_f32_i32_e32 v10, v10                                 // 00000000C448: 7E140B0A
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_3)// 00000000C44C: BF8701A2
	v_cvt_f16_f32_e32 v5, v5                                   // 00000000C450: 7E0A1505
	v_lshrrev_b32_e32 v11, 4, v11                              // 00000000C454: 32161684
	v_cvt_f16_f32_e32 v10, v10                                 // 00000000C458: 7E14150A
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000C45C: BF870112
	v_lshl_add_u32 v11, v11, 4, v11                            // 00000000C460: D646000B 042D090B
	v_pack_b32_f16 v5, v5, v10                                 // 00000000C468: D7110005 00021505
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000C470: BF870112
	v_sub_nc_u32_e32 v11, v13, v11                             // 00000000C474: 4C16170D
	v_pk_mul_f16 v10, v5, 0.5 op_sel_hi:[1,0]                  // 00000000C478: CC10400A 0801E105
	v_mul_hi_u32 v5, 0xf0f0f0f1, v12                           // 00000000C480: D72D0005 000218FF F0F0F0F1
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C48C: BF870093
	v_add_nc_u32_e32 v11, -8, v11                              // 00000000C490: 4A1616C8
	v_cvt_f32_i32_e32 v11, v11                                 // 00000000C494: 7E160B0B
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000C498: BF870113
	v_lshrrev_b32_e32 v5, 4, v5                                // 00000000C49C: 320A0A84
	v_cvt_f16_f32_e32 v11, v11                                 // 00000000C4A0: 7E16150B
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C4A4: BF870092
	v_lshl_add_u32 v5, v5, 4, v5                               // 00000000C4A8: D6460005 04150905
	v_sub_nc_u32_e32 v5, v12, v5                               // 00000000C4B0: 4C0A0B0C
	v_or_b32_e32 v12, 0x200, v22                               // 00000000C4B4: 38182CFF 00000200
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 00000000C4BC: BF8700B2
	v_add_nc_u32_e32 v5, -8, v5                                // 00000000C4C0: 4A0A0AC8
	global_load_b32 v12, v12, s[2:3]                           // 00000000C4C4: EE050002 0000000C 0000000C
	v_cvt_f32_i32_e32 v5, v5                                   // 00000000C4D0: 7E0A0B05
	v_cvt_f16_f32_e32 v5, v5                                   // 00000000C4D4: 7E0A1505
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_4) | instid1(VALU_DEP_1)// 00000000C4D8: BF8700D1
	v_pack_b32_f16 v5, v5, v11                                 // 00000000C4DC: D7110005 00021705
	global_load_b32 v11, v22, s[2:3] offset:448                // 00000000C4E4: EE050002 0000000B 0001C016
	v_pk_mul_f16 v5, 0x3400, v5 op_sel_hi:[0,1]                // 00000000C4F0: CC104005 10020AFF 00003400
	s_wait_loadcnt 0x0                                         // 00000000C4FC: BFC00000
	v_mul_hi_u32 v13, 0x4ec4ec4f, v11                          // 00000000C500: D72D000D 000216FF 4EC4EC4F
	v_lshrrev_b32_e32 v13, 2, v13                              // 00000000C50C: 321A1A82
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C510: BF870091
	v_mul_lo_u32 v13, v13, 13                                  // 00000000C514: D72C000D 00011B0D
	v_sub_nc_u32_e32 v11, v11, v13                             // 00000000C51C: 4C161B0B
	v_mul_hi_u32 v13, 0x4ec4ec4f, v12                          // 00000000C520: D72D000D 000218FF 4EC4EC4F
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C52C: BF870091
	v_dual_lshrrev_b32 v13, 2, v13 :: v_dual_add_nc_u32 v11, -6, v11// 00000000C530: CF550082 000D00C6 0B000B0D
	v_mul_lo_u32 v13, v13, 13                                  // 00000000C53C: D72C000D 00011B0D
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C544: BF870092
	v_cvt_f32_i32_e32 v11, v11                                 // 00000000C548: 7E160B0B
	v_cvt_f16_f32_e32 v11, v11                                 // 00000000C54C: 7E16150B
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C550: BF870093
	v_sub_nc_u32_e32 v12, v12, v13                             // 00000000C554: 4C181B0C
	v_add_nc_u32_e32 v12, -6, v12                              // 00000000C558: 4A1818C6
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C55C: BF870091
	v_cvt_f32_i32_e32 v12, v12                                 // 00000000C560: 7E180B0C
	v_cvt_f16_f32_e32 v12, v12                                 // 00000000C564: 7E18150C
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000C568: BF870121
	v_pack_b32_f16 v11, v11, v12                               // 00000000C56C: D711000B 0002190B
	v_mul_hi_u32 v12, 0xf0f0f0f1, v6                           // 00000000C574: D72D000C 00020CFF F0F0F0F1
	v_pk_mul_f16 v11, v11, 0.5 op_sel_hi:[1,0]                 // 00000000C580: CC10400B 0801E10B
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C588: BF870092
	v_lshrrev_b32_e32 v12, 4, v12                              // 00000000C58C: 32181884
	v_lshl_add_u32 v12, v12, 4, v12                            // 00000000C590: D646000C 0431090C
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000C598: BF8700A1
	v_sub_nc_u32_e32 v6, v6, v12                               // 00000000C59C: 4C0C1906
	v_mul_hi_u32 v12, 0xf0f0f0f1, v7                           // 00000000C5A0: D72D000C 00020EFF F0F0F0F1
	v_dual_lshrrev_b32 v12, 4, v12 :: v_dual_add_nc_u32 v6, -8, v6// 00000000C5AC: CF550084 000C00C8 0600060C
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000C5B8: BF870111
	v_lshl_add_u32 v12, v12, 4, v12                            // 00000000C5BC: D646000C 0431090C
	v_cvt_f32_i32_e32 v6, v6                                   // 00000000C5C4: 7E0C0B06
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000C5C8: BF870112
	v_sub_nc_u32_e32 v7, v7, v12                               // 00000000C5CC: 4C0E1907
	v_cvt_f16_f32_e32 v6, v6                                   // 00000000C5D0: 7E0C1506
	v_or_b32_e32 v12, 0x280, v22                               // 00000000C5D4: 38182CFF 00000280
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 00000000C5DC: BF8700B3
	v_add_nc_u32_e32 v7, -8, v7                                // 00000000C5E0: 4A0E0EC8
	global_load_b32 v12, v12, s[2:3]                           // 00000000C5E4: EE050002 0000000C 0000000C
	v_cvt_f32_i32_e32 v7, v7                                   // 00000000C5F0: 7E0E0B07
	v_cvt_f16_f32_e32 v7, v7                                   // 00000000C5F4: 7E0E1507
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_4) | instid1(VALU_DEP_1)// 00000000C5F8: BF8700D1
	v_pack_b32_f16 v6, v6, v7                                  // 00000000C5FC: D7110006 00020F06
	global_load_b32 v7, v22, s[2:3] offset:576                 // 00000000C604: EE050002 00000007 00024016
	v_pk_mul_f16 v6, 0x3400, v6 op_sel_hi:[0,1]                // 00000000C610: CC104006 10020CFF 00003400
	s_wait_loadcnt 0x0                                         // 00000000C61C: BFC00000
	v_mul_hi_u32 v13, 0x4ec4ec4f, v7                           // 00000000C620: D72D000D 00020EFF 4EC4EC4F
	v_lshrrev_b32_e32 v13, 2, v13                              // 00000000C62C: 321A1A82
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C630: BF870091
	v_mul_lo_u32 v13, v13, 13                                  // 00000000C634: D72C000D 00011B0D
	v_sub_nc_u32_e32 v7, v7, v13                               // 00000000C63C: 4C0E1B07
	v_mul_hi_u32 v13, 0x4ec4ec4f, v12                          // 00000000C640: D72D000D 000218FF 4EC4EC4F
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C64C: BF870091
	v_lshrrev_b32_e32 v13, 2, v13                              // 00000000C650: 321A1A82
	v_mul_lo_u32 v13, v13, 13                                  // 00000000C654: D72C000D 00011B0D
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C65C: BF870091
	v_dual_sub_nc_u32 v12, v12, v13 :: v_dual_add_nc_u32 v7, -6, v7// 00000000C660: CF51010C 000D00C6 0700070C
	v_add_nc_u32_e32 v12, -6, v12                              // 00000000C66C: 4A1818C6
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000C670: BF870112
	v_cvt_f32_i32_e32 v7, v7                                   // 00000000C674: 7E0E0B07
	v_cvt_f32_i32_e32 v12, v12                                 // 00000000C678: 7E180B0C
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000C67C: BF870112
	v_cvt_f16_f32_e32 v7, v7                                   // 00000000C680: 7E0E1507
	v_cvt_f16_f32_e32 v12, v12                                 // 00000000C684: 7E18150C
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C688: BF870091
	v_pack_b32_f16 v7, v7, v12                                 // 00000000C68C: D7110007 00021907
	v_pk_mul_f16 v12, v7, 0.5 op_sel_hi:[1,0]                  // 00000000C694: CC10400C 0801E107
	v_mul_hi_u32 v7, 0xf0f0f0f1, v8                            // 00000000C69C: D72D0007 000210FF F0F0F0F1
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C6A8: BF870091
	v_lshrrev_b32_e32 v7, 4, v7                                // 00000000C6AC: 320E0E84
	v_lshl_add_u32 v7, v7, 4, v7                               // 00000000C6B0: D6460007 041D0907
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000C6B8: BF8700A1
	v_sub_nc_u32_e32 v7, v8, v7                                // 00000000C6BC: 4C0E0F08
	v_mul_hi_u32 v8, 0xf0f0f0f1, v9                            // 00000000C6C0: D72D0008 000212FF F0F0F0F1
	v_lshrrev_b32_e32 v8, 4, v8                                // 00000000C6CC: 32101084
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C6D0: BF870091
	v_lshl_add_u32 v8, v8, 4, v8                               // 00000000C6D4: D6460008 04210908
	v_dual_sub_nc_u32 v8, v9, v8 :: v_dual_add_nc_u32 v7, -8, v7// 00000000C6DC: CF510109 000800C8 07000708
	v_or_b32_e32 v9, 0x300, v22                                // 00000000C6E8: 38122CFF 00000300
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000C6F0: BF870192
	v_add_nc_u32_e32 v8, -8, v8                                // 00000000C6F4: 4A1010C8
	v_cvt_f32_i32_e32 v7, v7                                   // 00000000C6F8: 7E0E0B07
	global_load_b32 v9, v9, s[2:3]                             // 00000000C6FC: EE050002 00000009 00000009
	v_cvt_f32_i32_e32 v8, v8                                   // 00000000C708: 7E100B08
	v_cvt_f16_f32_e32 v7, v7                                   // 00000000C70C: 7E0E1507
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C710: BF870092
	v_cvt_f16_f32_e32 v8, v8                                   // 00000000C714: 7E101508
	v_pack_b32_f16 v7, v7, v8                                  // 00000000C718: D7110007 00021107
	global_load_b32 v8, v22, s[2:3] offset:704                 // 00000000C720: EE050002 00000008 0002C016
	v_pk_mul_f16 v7, 0x3400, v7 op_sel_hi:[0,1]                // 00000000C72C: CC104007 10020EFF 00003400
	s_wait_loadcnt 0x0                                         // 00000000C738: BFC00000
	v_mul_hi_u32 v13, 0x4ec4ec4f, v8                           // 00000000C73C: D72D000D 000210FF 4EC4EC4F
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C748: BF870091
	v_lshrrev_b32_e32 v13, 2, v13                              // 00000000C74C: 321A1A82
	v_mul_lo_u32 v13, v13, 13                                  // 00000000C750: D72C000D 00011B0D
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000C758: BF8700A1
	v_sub_nc_u32_e32 v8, v8, v13                               // 00000000C75C: 4C101B08
	v_mul_hi_u32 v13, 0x4ec4ec4f, v9                           // 00000000C760: D72D000D 000212FF 4EC4EC4F
	v_dual_lshrrev_b32 v13, 2, v13 :: v_dual_add_nc_u32 v8, -6, v8// 00000000C76C: CF550082 000D00C6 0800080D
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000C778: BF870111
	v_mul_lo_u32 v13, v13, 13                                  // 00000000C77C: D72C000D 00011B0D
	v_cvt_f32_i32_e32 v8, v8                                   // 00000000C784: 7E100B08
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000C788: BF870191
	v_cvt_f16_f32_e32 v8, v8                                   // 00000000C78C: 7E101508
	v_sub_nc_u32_e32 v9, v9, v13                               // 00000000C790: 4C121B09
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C794: BF870091
	v_add_nc_u32_e32 v9, -6, v9                                // 00000000C798: 4A1212C6
	v_cvt_f32_i32_e32 v9, v9                                   // 00000000C79C: 7E120B09
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C7A0: BF870091
	v_cvt_f16_f32_e32 v9, v9                                   // 00000000C7A4: 7E121509
	v_pack_b32_f16 v8, v8, v9                                  // 00000000C7A8: D7110008 00021308
	v_mul_hi_u32 v9, 0xf0f0f0f1, v15                           // 00000000C7B0: D72D0009 00021EFF F0F0F0F1
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000C7BC: BF8700A2
	v_pk_mul_f16 v13, v8, 0.5 op_sel_hi:[1,0]                  // 00000000C7C0: CC10400D 0801E108
	v_mul_hi_u32 v8, 0xf0f0f0f1, v14                           // 00000000C7C8: D72D0008 00021CFF F0F0F0F1
	v_lshrrev_b32_e32 v8, 4, v8                                // 00000000C7D4: 32101084
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C7D8: BF870091
	v_lshl_add_u32 v8, v8, 4, v8                               // 00000000C7DC: D6460008 04210908
	v_dual_sub_nc_u32 v8, v14, v8 :: v_dual_lshrrev_b32 v9, 4, v9// 00000000C7E4: CF51510E 00080084 09000908
	v_or_b32_e32 v14, 0x380, v22                               // 00000000C7F0: 381C2CFF 00000380
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000C7F8: BF870192
	v_add_nc_u32_e32 v8, -8, v8                                // 00000000C7FC: 4A1010C8
	v_lshl_add_u32 v9, v9, 4, v9                               // 00000000C800: D6460009 04250909
	global_load_b32 v14, v14, s[2:3]                           // 00000000C808: EE050002 0000000E 0000000E
	v_cvt_f32_i32_e32 v8, v8                                   // 00000000C814: 7E100B08
	v_sub_nc_u32_e32 v9, v15, v9                               // 00000000C818: 4C12130F
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000C81C: BF870112
	v_cvt_f16_f32_e32 v8, v8                                   // 00000000C820: 7E101508
	v_add_nc_u32_e32 v9, -8, v9                                // 00000000C824: 4A1212C8
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C828: BF870091
	v_cvt_f32_i32_e32 v9, v9                                   // 00000000C82C: 7E120B09
	v_cvt_f16_f32_e32 v9, v9                                   // 00000000C830: 7E121509
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_4) | instid1(VALU_DEP_1)// 00000000C834: BF8700D1
	v_pack_b32_f16 v8, v8, v9                                  // 00000000C838: D7110008 00021308
	global_load_b32 v9, v22, s[2:3] offset:832                 // 00000000C840: EE050002 00000009 00034016
	v_pk_mul_f16 v8, 0x3400, v8 op_sel_hi:[0,1]                // 00000000C84C: CC104008 100210FF 00003400
	s_wait_loadcnt 0x0                                         // 00000000C858: BFC00000
	v_mul_hi_u32 v15, 0x4ec4ec4f, v9                           // 00000000C85C: D72D000F 000212FF 4EC4EC4F
	v_lshrrev_b32_e32 v15, 2, v15                              // 00000000C868: 321E1E82
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C86C: BF870091
	v_mul_lo_u32 v15, v15, 13                                  // 00000000C870: D72C000F 00011B0F
	v_sub_nc_u32_e32 v9, v9, v15                               // 00000000C878: 4C121F09
	v_mul_hi_u32 v15, 0x4ec4ec4f, v14                          // 00000000C87C: D72D000F 00021CFF 4EC4EC4F
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C888: BF870091
	v_lshrrev_b32_e32 v15, 2, v15                              // 00000000C88C: 321E1E82
	v_mul_lo_u32 v15, v15, 13                                  // 00000000C890: D72C000F 00011B0F
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C898: BF870091
	v_dual_sub_nc_u32 v14, v14, v15 :: v_dual_add_nc_u32 v9, -6, v9// 00000000C89C: CF51010E 000F00C6 0900090E
	v_dual_add_nc_u32 v14, -6, v14 :: v_dual_bitop2_b32 v15, 15, v0 bitop3:0x54// 00000000C8A8: CF4120C6 000E008F 0F54000E
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000C8B4: BF870112
	v_cvt_f32_i32_e32 v9, v9                                   // 00000000C8B8: 7E120B09
	v_cvt_f32_i32_e32 v14, v14                                 // 00000000C8BC: 7E1C0B0E
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000C8C0: BF870112
	v_cvt_f16_f32_e32 v9, v9                                   // 00000000C8C4: 7E121509
	v_cvt_f16_f32_e32 v14, v14                                 // 00000000C8C8: 7E1C150E
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C8CC: BF870091
	v_pack_b32_f16 v9, v9, v14                                 // 00000000C8D0: D7110009 00021D09
	v_pk_mul_f16 v14, v9, 0.5 op_sel_hi:[1,0]                  // 00000000C8D8: CC10400E 0801E109
	v_add_nc_u32_e32 v9, v15, v19                              // 00000000C8E0: 4A12270F
	v_mul_hi_u32 v19, 0xf0f0f0f1, v20                          // 00000000C8E4: D72D0013 000228FF F0F0F0F1
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000C8F0: BF870113
	v_alignbit_b32 v28, v14, v13, 16                           // 00000000C8F4: D616001C 02421B0E
	v_lshrrev_b32_e32 v19, 4, v19                              // 00000000C8FC: 32262684
	v_lshl_or_b32 v15, v15, 6, v16                             // 00000000C900: D656000F 04410D0F
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_4) | instid1(VALU_DEP_1)// 00000000C908: BF8700D2
	v_lshl_add_u32 v19, v19, 4, v19                            // 00000000C90C: D6460013 044D0913
	global_load_b32 v15, v15, s[2:3]                           // 00000000C914: EE050002 0000000F 0000000F
	v_sub_nc_u32_e32 v19, v20, v19                             // 00000000C920: 4C262714
	global_load_b32 v9, v9, s[6:7] scale_offset                // 00000000C924: EE050006 00010009 00000009
	v_add_nc_u32_e32 v19, -8, v19                              // 00000000C930: 4A2626C8
	v_cvt_f32_i32_e32 v19, v19                                 // 00000000C934: 7E260B13
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 00000000C938: BF8700B1
	v_cvt_f16_f32_e32 v19, v19                                 // 00000000C93C: 7E261513
	s_wait_loadcnt 0x0                                         // 00000000C940: BFC00000
	v_mul_hi_u32 v20, 0xf0f0f0f1, v9                           // 00000000C944: D72D0014 000212FF F0F0F0F1
	v_lshrrev_b32_e32 v20, 4, v20                              // 00000000C950: 32282884
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C954: BF870091
	v_lshl_add_u32 v20, v20, 4, v20                            // 00000000C958: D6460014 04510914
	v_sub_nc_u32_e32 v9, v9, v20                               // 00000000C960: 4C122909
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C964: BF870091
	v_add_nc_u32_e32 v9, -8, v9                                // 00000000C968: 4A1212C8
	v_cvt_f32_i32_e32 v9, v9                                   // 00000000C96C: 7E120B09
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C970: BF870091
	v_cvt_f16_f32_e32 v9, v9                                   // 00000000C974: 7E121509
	v_pack_b32_f16 v9, v19, v9                                 // 00000000C978: D7110009 00021313
	v_mul_hi_u32 v19, 0x4ec4ec4f, v15                          // 00000000C980: D72D0013 00021EFF 4EC4EC4F
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000C98C: BF870112
	v_pk_mul_f16 v9, 0x3400, v9 op_sel_hi:[0,1]                // 00000000C990: CC104009 100212FF 00003400
	v_lshrrev_b32_e32 v19, 2, v19                              // 00000000C99C: 32262682
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C9A0: BF870091
	v_mul_lo_u32 v19, v19, 13                                  // 00000000C9A4: D72C0013 00011B13
	v_dual_sub_nc_u32 v15, v15, v19 :: v_dual_bitop2_b32 v19, 1, v50 bitop3:0x54// 00000000C9AC: CF51210F 00130081 1354320F
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000C9B8: BF870001
	v_dual_add_nc_u32 v15, -6, v15 :: v_dual_add_nc_u32 v20, v19, v106// 00000000C9BC: CF4100C6 000F0113 14006A0F
	v_or_b32_e32 v48, 2, v50                                   // 00000000C9C8: 38606482
	v_add_nc_u32_e32 v22, v50, v106                            // 00000000C9CC: 4A2CD532
	v_or_b32_e32 v49, 3, v50                                   // 00000000C9D0: 38626483
	v_or_b32_e32 v72, 4, v50                                   // 00000000C9D4: 38906484
	v_cvt_f32_u32_e32 v23, v20                                 // 00000000C9D8: 7E2E0D14
	v_add_nc_u32_e32 v20, v48, v106                            // 00000000C9DC: 4A28D530
	v_cvt_f32_u32_e32 v22, v22                                 // 00000000C9E0: 7E2C0D16
	v_or_b32_e32 v73, 5, v50                                   // 00000000C9E4: 38926485
	v_or_b32_e32 v74, 6, v50                                   // 00000000C9E8: 38946486
	v_or_b32_e32 v75, 7, v50                                   // 00000000C9EC: 38966487
	v_sub_nc_u32_e32 v19, v19, v106                            // 00000000C9F0: 4C26D513
	v_pk_mul_f32 v[22:23], v[22:23], 0.5 op_sel_hi:[1,0]       // 00000000C9F4: CC284016 0801E116
	s_delay_alu instid0(VALU_DEP_4) | instskip(SKIP_2) | instid1(VALU_DEP_4)// 00000000C9FC: BF870234
	v_dual_sub_nc_u32 v24, v73, v106 :: v_dual_sub_nc_u32 v25, v74, v106// 00000000CA00: CF514149 006A014A 19006A18
	v_cvt_f32_i32_e32 v15, v15                                 // 00000000CA0C: 7E1E0B0F
	v_dual_sub_nc_u32 v26, v75, v106 :: v_dual_sub_nc_u32 v27, v50, v106// 00000000CA10: CF51414B 006A0132 1B006A1A
	v_cvt_pk_f16_f32 v52, v22, v23                             // 00000000CA1C: D76F0034 00022F16
	v_add_nc_u32_e32 v22, v49, v106                            // 00000000CA24: 4A2CD531
	v_cvt_f32_i32_e32 v36, v25                                 // 00000000CA28: 7E480B19
	v_cvt_f32_i32_e32 v35, v24                                 // 00000000CA2C: 7E460B18
	v_alignbit_b32 v24, v10, v21, 16                           // 00000000CA30: D6160018 02422B0A
	v_alignbit_b32 v25, v11, v10, 16                           // 00000000CA38: D6160019 0242150B
	v_cvt_f32_u32_e32 v23, v22                                 // 00000000CA40: 7E2E0D16
	v_cvt_f32_u32_e32 v22, v20                                 // 00000000CA44: 7E2C0D14
	v_dual_add_nc_u32 v20, v72, v106 :: v_dual_lshlrev_b32 v10, 6, v106// 00000000CA48: CF411148 006A0086 0A006A14
	v_cvt_f32_i32_e32 v31, v19                                 // 00000000CA54: 7E3E0B13
	v_add_nc_u32_e32 v19, v74, v106                            // 00000000CA58: 4A26D54A
	s_delay_alu instid0(VALU_DEP_4)                            // 00000000CA5C: BF870004
	v_pk_mul_f32 v[22:23], v[22:23], 0.5 op_sel_hi:[1,0]       // 00000000CA60: CC284016 0801E116
	v_cvt_f16_f32_e32 v15, v15                                 // 00000000CA68: 7E1E150F
	v_cvt_f32_i32_e32 v30, v27                                 // 00000000CA6C: 7E3C0B1B
	v_cvt_f32_i32_e32 v37, v26                                 // 00000000CA70: 7E4A0B1A
	v_alignbit_b32 v26, v12, v11, 16                           // 00000000CA74: D616001A 0242170C
	v_cvt_pk_f16_f32 v53, v22, v23                             // 00000000CA7C: D76F0035 00022F16
	v_add_nc_u32_e32 v22, v73, v106                            // 00000000CA84: 4A2CD549
	v_mul_f16_e32 v15, 0.5, v15                                // 00000000CA88: 6A1E1EF0
	v_alignbit_b32 v27, v13, v12, 16                           // 00000000CA8C: D616001B 0242190D
	v_lshl_or_b32 v11, v51, 11, v16                            // 00000000CA94: D656000B 04411733
	v_add_lshl_u32 v10, v116, v10, 2                           // 00000000CA9C: D647000A 020A1574
	v_cvt_f32_u32_e32 v23, v22                                 // 00000000CAA4: 7E2E0D16
	v_cvt_f32_u32_e32 v22, v20                                 // 00000000CAA8: 7E2C0D14
	v_sub_nc_u32_e32 v20, v48, v106                            // 00000000CAAC: 4C28D530
	v_alignbit_b32 v29, v15, v14, 16                           // 00000000CAB0: D616001D 02421D0F
	v_or_b32_e32 v12, 0x200, v11                               // 00000000CAB8: 381816FF 00000200
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000CAC0: BF870214
	v_pk_mul_f32 v[22:23], v[22:23], 0.5 op_sel_hi:[1,0]       // 00000000CAC4: CC284016 0801E116
	v_cvt_f32_i32_e32 v32, v20                                 // 00000000CACC: 7E400B14
	v_add_nc_u32_e32 v20, v75, v106                            // 00000000CAD0: 4A28D54B
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000CAD4: BF8700A3
	v_cvt_pk_f16_f32 v54, v22, v23                             // 00000000CAD8: D76F0036 00022F16
	v_dual_sub_nc_u32 v22, v49, v106 :: v_dual_sub_nc_u32 v23, v72, v106// 00000000CAE0: CF514131 006A0148 17006A16
	v_cvt_f32_i32_e32 v33, v22                                 // 00000000CAEC: 7E420B16
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 00000000CAF0: BF8700B2
	v_cvt_f32_i32_e32 v34, v23                                 // 00000000CAF4: 7E440B17
	v_cvt_f32_u32_e32 v23, v20                                 // 00000000CAF8: 7E2E0D14
	v_cvt_f32_u32_e32 v22, v19                                 // 00000000CAFC: 7E2C0D13
	v_pk_mul_f32 v[22:23], v[22:23], 0.5 op_sel_hi:[1,0]       // 00000000CB00: CC284016 0801E116
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 00000000CB08: BF8700B1
	v_cvt_pk_f16_f32 v55, v22, v23                             // 00000000CB0C: D76F0037 00022F16
	v_pack_b32_f16 v22, v17, v18                               // 00000000CB14: D7110016 00022511
	v_alignbit_b32 v23, v21, v18, 16                           // 00000000CB1C: D6160017 02422515
	v_wmma_f32_16x16x32_f16 v[30:37], v[2:9], v[22:29], v[30:37]// 00000000CB24: CC60001E 1C7A2D02
	s_clause 0x1                                               // 00000000CB2C: BF850001
	scratch_store_b128 off, v[30:33], off                      // 00000000CB30: ED07407C 0F000000 00000000
	scratch_store_b128 off, v[34:37], off offset:16            // 00000000CB3C: ED07407C 11000000 00001000
	s_clause 0x6                                               // 00000000CB48: BF850006
	global_load_b32 v110, v11, s[2:3]                          // 00000000CB4C: EE050002 0000006E 0000000B
	global_load_b32 v101, v11, s[2:3] offset:64                // 00000000CB58: EE050002 00000065 0000400B
	global_load_b32 v102, v11, s[2:3] offset:128               // 00000000CB64: EE050002 00000066 0000800B
	global_load_b32 v112, v11, s[2:3] offset:192               // 00000000CB70: EE050002 00000070 0000C00B
	global_load_b32 v114, v11, s[2:3] offset:256               // 00000000CB7C: EE050002 00000072 0001000B
	global_load_b32 v105, v11, s[2:3] offset:320               // 00000000CB88: EE050002 00000069 0001400B
	global_load_b32 v113, v11, s[2:3] offset:384               // 00000000CB94: EE050002 00000071 0001800B
	s_clause 0x3                                               // 00000000CBA0: BF850003
	global_load_b128 v[84:87], v10, s[6:7] offset:48           // 00000000CBA4: EE05C006 00000054 0000300A
	global_load_b128 v[76:79], v10, s[6:7] offset:32           // 00000000CBB0: EE05C006 0000004C 0000200A
	global_load_b128 v[96:99], v10, s[6:7] offset:16           // 00000000CBBC: EE05C006 00000060 0000100A
	global_load_b128 v[92:95], v10, s[6:7]                     // 00000000CBC8: EE05C006 0000005C 0000000A
	s_clause 0x8                                               // 00000000CBD4: BF850008
	global_load_b32 v115, v11, s[2:3] offset:448               // 00000000CBD8: EE050002 00000073 0001C00B
	global_load_b32 v104, v12, s[2:3]                          // 00000000CBE4: EE050002 00000068 0000000C
	global_load_b32 v103, v11, s[2:3] offset:576               // 00000000CBF0: EE050002 00000067 0002400B
	global_load_b32 v111, v11, s[2:3] offset:640               // 00000000CBFC: EE050002 0000006F 0002800B
	global_load_b32 v109, v11, s[2:3] offset:704               // 00000000CC08: EE050002 0000006D 0002C00B
	global_load_b32 v126, v11, s[2:3] offset:768               // 00000000CC14: EE050002 0000007E 0003000B
	global_load_b32 v123, v11, s[2:3] offset:832               // 00000000CC20: EE050002 0000007B 0003400B
	global_load_b32 v100, v11, s[2:3] offset:896               // 00000000CC2C: EE050002 00000064 0003800B
	global_load_b32 v127, v11, s[2:3] offset:960               // 00000000CC38: EE050002 0000007F 0003C00B
	s_wait_xcnt 0x7                                            // 00000000CC44: BFC50007
	v_or_b32_e32 v12, 0x400, v11                               // 00000000CC48: 381816FF 00000400
	s_clause 0x6                                               // 00000000CC50: BF850006
	global_load_b32 v120, v12, s[2:3]                          // 00000000CC54: EE050002 00000078 0000000C
	global_load_b32 v119, v11, s[2:3] offset:1088              // 00000000CC60: EE050002 00000077 0004400B
	global_load_b32 v124, v11, s[2:3] offset:1152              // 00000000CC6C: EE050002 0000007C 0004800B
	global_load_b32 v121, v11, s[2:3] offset:1216              // 00000000CC78: EE050002 00000079 0004C00B
	global_load_b32 v108, v11, s[2:3] offset:1280              // 00000000CC84: EE050002 0000006C 0005000B
	global_load_b32 v107, v11, s[2:3] offset:1344              // 00000000CC90: EE050002 0000006B 0005400B
	global_load_b32 v118, v11, s[2:3] offset:1408              // 00000000CC9C: EE050002 00000076 0005800B
	s_clause 0x3                                               // 00000000CCA8: BF850003
	global_load_b128 v[68:71], v10, s[6:7] offset:112          // 00000000CCAC: EE05C006 00000044 0000700A
	global_load_b128 v[64:67], v10, s[6:7] offset:96           // 00000000CCB8: EE05C006 00000040 0000600A
	global_load_b128 v[88:91], v10, s[6:7] offset:80           // 00000000CCC4: EE05C006 00000058 0000500A
	global_load_b128 v[80:83], v10, s[6:7] offset:64           // 00000000CCD0: EE05C006 00000050 0000400A
	global_load_b32 v125, v11, s[2:3] offset:1472              // 00000000CCDC: EE050002 0000007D 0005C00B
	s_wait_xcnt 0x1                                            // 00000000CCE8: BFC50001
	v_or_b32_e32 v10, 0x600, v11                               // 00000000CCEC: 381416FF 00000600
	s_clause 0x1                                               // 00000000CCF4: BF850001
	global_load_b32 v122, v10, s[2:3]                          // 00000000CCF8: EE050002 0000007A 0000000A
	global_load_b32 v10, v11, s[2:3] offset:1600               // 00000000CD04: EE050002 0000000A 0006400B
	v_wmma_f16_16x16x32_f16 v[52:55], v[2:9], v[22:29], v[52:55] neg_lo:[1,0,0] neg_hi:[1,0,0]// 00000000CD10: CC610134 3CD22D02
	v_dual_lshlrev_b32 v2, 1, v51 :: v_dual_bitop2_b32 v4, v116, v106 bitop3:0x54// 00000000CD18: CF452081 00330174 04546A02
	v_mov_b32_e32 v33, 0                                       // 00000000CD24: 7E420280
	v_nop                                                      // 00000000CD28: 7E000000
	v_nop                                                      // 00000000CD2C: 7E000000
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000CD30: BF870214
	v_add_lshl_u32 v2, v16, v2, 2                              // 00000000CD34: D6470002 020A0510
	v_dual_mov_b32 v40, v33 :: v_dual_mov_b32 v41, v33         // 00000000CD3C: CA100121 28280121
	v_dual_mov_b32 v42, v33 :: v_dual_mov_b32 v43, v33         // 00000000CD44: CA100121 2A2A0121
	v_dual_mov_b32 v44, v33 :: v_dual_mov_b32 v45, v33         // 00000000CD4C: CA100121 2C2C0121
	v_dual_mov_b32 v46, v33 :: v_dual_mov_b32 v47, v33         // 00000000CD54: CA100121 2E2E0121
	v_dual_mov_b32 v16, v33 :: v_dual_mov_b32 v17, v33         // 00000000CD5C: CA100121 10100121
	v_dual_mov_b32 v18, v33 :: v_dual_mov_b32 v19, v33         // 00000000CD64: CA100121 12120121
	v_dual_mov_b32 v20, v33 :: v_dual_mov_b32 v21, v33         // 00000000CD6C: CA100121 14140121
	v_dual_mov_b32 v22, v33 :: v_dual_mov_b32 v23, v33         // 00000000CD74: CA100121 16160121
	v_dual_mov_b32 v24, v33 :: v_dual_mov_b32 v25, v33         // 00000000CD7C: CA100121 18180121
	v_dual_mov_b32 v26, v33 :: v_dual_mov_b32 v27, v33         // 00000000CD84: CA100121 1A1A0121
	v_dual_mov_b32 v28, v33 :: v_dual_mov_b32 v29, v33         // 00000000CD8C: CA100121 1C1C0121
	v_dual_mov_b32 v30, v33 :: v_dual_mov_b32 v31, v33         // 00000000CD94: CA100121 1E1E0121
	v_dual_mov_b32 v32, v33 :: v_dual_mov_b32 v34, v33         // 00000000CD9C: CF208121 00000121 22000020
	v_dual_mov_b32 v35, v33 :: v_dual_mov_b32 v36, v33         // 00000000CDA8: CA100121 23240121
	v_dual_mov_b32 v37, v33 :: v_dual_mov_b32 v38, v33         // 00000000CDB0: CA100121 25260121
	v_mov_b32_e32 v39, v33                                     // 00000000CDB8: 7E4E0321
	s_wait_loadcnt 0x0                                         // 00000000CDBC: BFC00000
	scratch_store_b32 off, v10, off offset:48                  // 00000000CDC0: ED06807C 05000000 00003000
	global_load_b32 v10, v11, s[2:3] offset:1664               // 00000000CDCC: EE050002 0000000A 0006800B
	s_wait_loadcnt 0x0                                         // 00000000CDD8: BFC00000
	scratch_store_b32 off, v10, off offset:56                  // 00000000CDDC: ED06807C 05000000 00003800
	global_load_b32 v10, v11, s[2:3] offset:1728               // 00000000CDE8: EE050002 0000000A 0006C00B
	s_wait_loadcnt 0x0                                         // 00000000CDF4: BFC00000
	scratch_store_b32 off, v10, off offset:52                  // 00000000CDF8: ED06807C 05000000 00003400
	global_load_b32 v10, v11, s[2:3] offset:1792               // 00000000CE04: EE050002 0000000A 0007000B
	s_wait_loadcnt 0x0                                         // 00000000CE10: BFC00000
	scratch_store_b32 off, v10, off offset:36                  // 00000000CE14: ED06807C 05000000 00002400
	global_load_b32 v10, v11, s[2:3] offset:1856               // 00000000CE20: EE050002 0000000A 0007400B
	s_wait_loadcnt 0x0                                         // 00000000CE2C: BFC00000
	scratch_store_b32 off, v10, off offset:32                  // 00000000CE30: ED06807C 05000000 00002000
	global_load_b32 v10, v11, s[2:3] offset:1920               // 00000000CE3C: EE050002 0000000A 0007800B
	s_wait_loadcnt 0x0                                         // 00000000CE48: BFC00000
	scratch_store_b32 off, v10, off offset:44                  // 00000000CE4C: ED06807C 05000000 00002C00
	global_load_b32 v10, v11, s[2:3] offset:1984               // 00000000CE58: EE050002 0000000A 0007C00B
	s_wait_loadcnt 0x0                                         // 00000000CE64: BFC00000
	scratch_store_b32 off, v10, off offset:40                  // 00000000CE68: ED06807C 05000000 00002800
	global_load_b32 v5, v4, s[2:3] scale_offset                // 00000000CE74: EE050002 00010005 00000004
	global_load_b64 v[2:3], v2, s[6:7]                         // 00000000CE80: EE054006 00000002 00000002
	global_load_b32 v4, v4, s[2:3] offset:64 scale_offset      // 00000000CE8C: EE050002 00010004 00004004
	s_wait_loadcnt 0x1                                         // 00000000CE98: BFC00001
	v_mul_hi_u32 v6, 0x446f8657, v2                            // 00000000CE9C: D72D0006 000204FF 446F8657
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CEA8: BF870091
	v_sub_nc_u32_e32 v7, v2, v6                                // 00000000CEAC: 4C0E0D02
	v_lshrrev_b32_e32 v7, 1, v7                                // 00000000CEB0: 320E0E81
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CEB4: BF870091
	v_add_nc_u32_e32 v6, v7, v6                                // 00000000CEB8: 4A0C0D07
	v_lshrrev_b32_e32 v6, 6, v6                                // 00000000CEBC: 320C0C86
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000CEC0: BF8700A1
	v_mul_lo_u32 v6, 0x65, v6                                  // 00000000CEC4: D72C0006 00020CFF 00000065
	s_wait_xcnt 0x1                                            // 00000000CED0: BFC50001
	v_sub_nc_u32_e32 v2, v2, v6                                // 00000000CED4: 4C040D02
	v_mul_hi_u32 v6, 0x446f8657, v3                            // 00000000CED8: D72D0006 000206FF 446F8657
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000CEE4: BF870191
	v_sub_nc_u32_e32 v7, v3, v6                                // 00000000CEE8: 4C0E0D03
	v_subrev_nc_u32_e32 v2, 50, v2                             // 00000000CEEC: 4E0404B2
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000CEF0: BF870112
	v_lshrrev_b32_e32 v7, 1, v7                                // 00000000CEF4: 320E0E81
	v_cvt_f32_i32_e32 v2, v2                                   // 00000000CEF8: 7E040B02
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CEFC: BF870092
	v_add_nc_u32_e32 v6, v7, v6                                // 00000000CF00: 4A0C0D07
	v_lshrrev_b32_e32 v6, 6, v6                                // 00000000CF04: 320C0C86
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CF08: BF870091
	v_mul_lo_u32 v6, 0x65, v6                                  // 00000000CF0C: D72C0006 00020CFF 00000065
	v_sub_nc_u32_e32 v3, v3, v6                                // 00000000CF18: 4C060D03
	v_mul_hi_u32 v6, 0x24924925, v5                            // 00000000CF1C: D72D0006 00020AFF 24924925
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000CF28: BF870191
	v_sub_nc_u32_e32 v7, v5, v6                                // 00000000CF2C: 4C0E0D05
	v_subrev_nc_u32_e32 v3, 50, v3                             // 00000000CF30: 4E0606B2
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000CF34: BF870112
	v_lshrrev_b32_e32 v7, 1, v7                                // 00000000CF38: 320E0E81
	v_cvt_f32_i32_e32 v3, v3                                   // 00000000CF3C: 7E060B03
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CF40: BF870092
	v_add_nc_u32_e32 v6, v7, v6                                // 00000000CF44: 4A0C0D07
	v_lshrrev_b32_e32 v6, 2, v6                                // 00000000CF48: 320C0C82
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CF4C: BF870091
	v_mul_lo_u32 v6, v6, 7                                     // 00000000CF50: D72C0006 00010F06
	v_sub_nc_u32_e32 v5, v5, v6                                // 00000000CF58: 4C0A0D05
	s_wait_loadcnt 0x0                                         // 00000000CF5C: BFC00000
	v_mul_hi_u32 v6, 0x24924925, v4                            // 00000000CF60: D72D0006 000208FF 24924925
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CF6C: BF870091
	v_sub_nc_u32_e32 v7, v4, v6                                // 00000000CF70: 4C0E0D04
	v_lshrrev_b32_e32 v7, 1, v7                                // 00000000CF74: 320E0E81
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CF78: BF870091
	v_add_nc_u32_e32 v6, v7, v6                                // 00000000CF7C: 4A0C0D07
	v_lshrrev_b32_e32 v6, 2, v6                                // 00000000CF80: 320C0C82
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000CF84: BF8700A1
	v_mul_lo_u32 v6, v6, 7                                     // 00000000CF88: D72C0006 00010F06
	s_wait_xcnt 0x0                                            // 00000000CF90: BFC50000
	v_dual_sub_nc_u32 v4, v4, v6 :: v_dual_add_nc_u32 v6, -3, v5// 00000000CF94: CF510104 000600C3 06000504
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CFA0: BF870091
	v_add_nc_u32_e32 v4, -3, v4                                // 00000000CFA4: 4A0808C3
	v_cvt_f32_i32_e32 v5, v4                                   // 00000000CFA8: 7E0A0B04
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CFAC: BF870093
	v_cvt_f32_i32_e32 v4, v6                                   // 00000000CFB0: 7E080B06
	v_wmma_f32_16x16x4_f32 v[56:63], v[2:3], v[4:5], 0         // 00000000CFB4: CC5D0038 1A020902
	v_mov_b64_e32 v[0:1], v[32:33]                             // 00000000CFBC: 7E003B20
	v_mov_b64_e32 v[2:3], v[34:35]                             // 00000000CFC0: 7E043B22
	v_mov_b64_e32 v[4:5], v[36:37]                             // 00000000CFC4: 7E083B24
	v_mov_b64_e32 v[6:7], v[38:39]                             // 00000000CFC8: 7E0C3B26
	v_mov_b64_e32 v[8:9], v[40:41]                             // 00000000CFCC: 7E103B28
	v_mov_b64_e32 v[10:11], v[42:43]                           // 00000000CFD0: 7E143B2A
	v_mov_b64_e32 v[12:13], v[44:45]                           // 00000000CFD4: 7E183B2C
	v_mov_b64_e32 v[14:15], v[46:47]                           // 00000000CFD8: 7E1C3B2E
	s_branch 31                                                // 00000000CFDC: BFA0001F <wmma12+0x105c>
	s_lshr_b32 m0, s9, 3                                       // 00000000CFE0: 857D8309
	v_and_b32_e32 v32, 15, v36                                 // 00000000CFE4: 3640488F
	v_movrels_b32_e32 v34, v16                                 // 00000000CFE8: 7E448710
	s_add_co_i32 s11, s1, -4                                   // 00000000CFEC: 810BC401
	s_add_co_i32 s9, s9, 2                                     // 00000000CFF0: 81098209
	s_and_b32 s11, s11, 24                                     // 00000000CFF4: 8B0B980B
	s_add_co_i32 s0, s0, 12                                    // 00000000CFF8: 81008C00
	v_lshl_or_b32 v32, v32, s11, v34                           // 00000000CFFC: D6560020 04881720
	v_and_or_b32 v34, s10, 31, v116                            // 00000000D004: D6570022 05D13E0A
	s_and_b32 s10, s1, 28                                      // 00000000D00C: 8B0A9C01
	s_add_co_i32 s1, s1, 8                                     // 00000000D010: 81018801
	s_add_co_i32 s8, s8, 4                                     // 00000000D014: 81088408
	v_movreld_b32_e32 v16, v32                                 // 00000000D018: 7E208520
	v_lshlrev_b32_e32 v34, 4, v34                              // 00000000D01C: 30444484
	s_cmp_eq_u32 s9, 64                                        // 00000000D020: BF06C009
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_3) | instid1(VALU_DEP_1)// 00000000D024: BF8700C1
	v_and_or_b32 v34, 0x3f0, v34, v106                         // 00000000D028: D6570022 05AA44FF 000003F0
	global_load_b32 v34, v34, s[2:3] scale_offset              // 00000000D034: EE050002 00010022 00000022
	s_wait_loadcnt 0x0                                         // 00000000D040: BFC00000
	v_and_b32_e32 v34, 15, v34                                 // 00000000D044: 3644448F
	v_lshl_or_b32 v32, v34, s10, v32                           // 00000000D048: D6560020 04801522
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000D050: BF870001
	v_movreld_b32_e32 v16, v32                                 // 00000000D054: 7E208520
	s_cbranch_scc1 69                                          // 00000000D058: BFA20045 <wmma12+0x1170>
	v_and_or_b32 v32, s9, 14, v117                             // 00000000D05C: D6570020 05D51C09
	s_and_b32 s11, s8, 0x60                                    // 00000000D064: 8B0BFF08 00000060
	s_add_co_i32 s10, s0, -6                                   // 00000000D06C: 810AC600
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D070: BF870099
	s_and_b32 s12, s10, 28                                     // 00000000D074: 8B0C9C0A
	v_add_nc_u32_e32 v32, s11, v32                             // 00000000D078: 4A40400B
	s_lshr_b32 s10, s10, 5                                     // 00000000D07C: 850A850A
	s_cmp_lt_u32 s12, 27                                       // 00000000D080: BF0A9B0C
	s_mov_b32 m0, s10                                          // 00000000D084: BEFD000A
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_3) | instid1(VALU_DEP_1)// 00000000D088: BF8700C1
	v_and_b32_e32 v32, 0x3fe, v32                              // 00000000D08C: 364040FF 000003FE
	global_load_b32 v32, v32, s[6:7] scale_offset              // 00000000D094: EE050006 00010020 00000020
	s_wait_loadcnt 0x0                                         // 00000000D0A0: BFC00000
	v_and_b32_e32 v32, 63, v32                                 // 00000000D0A4: 364040BF
	v_lshlrev_b64_e32 v[34:35], s12, v[32:33]                  // 00000000D0A8: 3E44400C
	v_movrels_b32_e32 v32, v0                                  // 00000000D0AC: 7E408700
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D0B0: BF870091
	v_or_b32_e32 v32, v32, v34                                 // 00000000D0B4: 38404520
	v_movreld_b32_e32 v0, v32                                  // 00000000D0B8: 7E008520
	s_cbranch_scc1 5                                           // 00000000D0BC: BFA20005 <wmma12+0x10d4>
	s_mov_b32 m0, s10                                          // 00000000D0C0: BEFD000A
	v_movrels_b32_e32 v32, v1                                  // 00000000D0C4: 7E408701
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D0C8: BF870091
	v_or_b32_e32 v32, v32, v35                                 // 00000000D0CC: 38404720
	v_movreld_b32_e32 v1, v32                                  // 00000000D0D0: 7E028520
	s_add_co_i32 s10, s9, 1                                    // 00000000D0D4: 810A8109
	v_and_or_b32 v34, s9, 30, v116                             // 00000000D0D8: D6570022 05D13C09
	v_and_or_b32 v32, s10, 15, v117                            // 00000000D0E0: D6570020 05D51E0A
	s_and_b32 s12, s0, 30                                      // 00000000D0E8: 8B0C9E00
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_3) | instid1(VALU_DEP_1)// 00000000D0EC: BF8700C1
	v_dual_lshlrev_b32 v34, 4, v34 :: v_dual_add_nc_u32 v32, s11, v32// 00000000D0F0: CF450084 0022000B 20002022
	s_lshr_b32 s11, s0, 5                                      // 00000000D0FC: 850B8500
	s_cmp_lt_u32 s12, 27                                       // 00000000D100: BF0A9B0C
	s_mov_b32 m0, s11                                          // 00000000D104: BEFD000B
	v_and_or_b32 v34, 0x3e0, v34, v106                         // 00000000D108: D6570022 05AA44FF 000003E0
	v_and_b32_e32 v32, 0x3ff, v32                              // 00000000D114: 364040FF 000003FF
	global_load_b32 v36, v34, s[2:3] scale_offset              // 00000000D11C: EE050002 00010024 00000022
	global_load_b32 v32, v32, s[6:7] scale_offset              // 00000000D128: EE050006 00010020 00000020
	s_wait_loadcnt 0x0                                         // 00000000D134: BFC00000
	v_and_b32_e32 v32, 63, v32                                 // 00000000D138: 364040BF
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000D13C: BF8700A1
	v_lshlrev_b64_e32 v[34:35], s12, v[32:33]                  // 00000000D140: 3E44400C
	v_movrels_b32_e32 v32, v0                                  // 00000000D144: 7E408700
	v_or_b32_e32 v32, v32, v34                                 // 00000000D148: 38404520
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000D14C: BF870001
	v_movreld_b32_e32 v0, v32                                  // 00000000D150: 7E008520
	s_cbranch_scc1 65442                                       // 00000000D154: BFA2FFA2 <wmma12+0xfe0>
	s_mov_b32 m0, s11                                          // 00000000D158: BEFD000B
	v_movrels_b32_e32 v32, v1                                  // 00000000D15C: 7E408701
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D160: BF870091
	v_or_b32_e32 v32, v32, v35                                 // 00000000D164: 38404720
	v_movreld_b32_e32 v1, v32                                  // 00000000D168: 7E028520
	s_branch 65436                                             // 00000000D16C: BFA0FF9C <wmma12+0xfe0>
	v_and_b32_e32 v110, 0xff, v110                             // 00000000D170: 36DCDCFF 000000FF
	v_and_b32_e32 v114, 0xff, v114                             // 00000000D178: 36E4E4FF 000000FF
	v_dual_lshlrev_b32 v112, 24, v112 :: v_dual_lshlrev_b32 v102, 16, v102// 00000000D180: CF451098 00700090 66006670
	v_dual_lshlrev_b32 v101, 8, v101 :: v_dual_lshlrev_b32 v115, 24, v115// 00000000D18C: CF451088 00650098 73007365
	v_dual_lshlrev_b32 v113, 16, v113 :: v_dual_lshlrev_b32 v111, 16, v111// 00000000D198: CF451090 00710090 6F006F71
	v_dual_lshlrev_b32 v105, 8, v105 :: v_dual_lshlrev_b32 v103, 8, v103// 00000000D1A4: CF451088 00690088 67006769
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000D1B0: BF870214
	v_and_b32_e32 v32, 0xff0000, v102                          // 00000000D1B4: 3640CCFF 00FF0000
	v_and_or_b32 v33, 0xff00, v101, v110                       // 00000000D1BC: D6570021 05BACAFF 0000FF00
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000D1C8: BF870214
	v_and_b32_e32 v34, 0xff0000, v113                          // 00000000D1CC: 3644E2FF 00FF0000
	v_and_or_b32 v35, 0xff00, v105, v114                       // 00000000D1D4: D6570023 05CAD2FF 0000FF00
	v_and_b32_e32 v104, 0xff, v104                             // 00000000D1E0: 36D0D0FF 000000FF
	v_dual_lshlrev_b32 v109, 24, v109 :: v_dual_lshlrev_b32 v100, 16, v100// 00000000D1E8: CF451098 006D0090 6400646D
	v_or3_b32 v32, v32, v33, v112                              // 00000000D1F4: D6580020 05C24320
	s_delay_alu instid0(VALU_DEP_4)                            // 00000000D1FC: BF870004
	v_or3_b32 v33, v34, v35, v115                              // 00000000D200: D6580021 05CE4722
	v_and_b32_e32 v34, 0xff0000, v111                          // 00000000D208: 3644DEFF 00FF0000
	v_and_or_b32 v35, 0xff00, v103, v104                       // 00000000D210: D6570023 05A2CEFF 0000FF00
	v_and_b32_e32 v116, 0xff, v126                             // 00000000D21C: 36E8FCFF 000000FF
	v_dual_lshlrev_b32 v117, 8, v123 :: v_dual_lshlrev_b32 v124, 16, v124// 00000000D224: CF451088 007B0090 7C007C75
	v_dual_lshlrev_b32 v123, 24, v127 :: v_dual_lshlrev_b32 v121, 24, v121// 00000000D230: CF451098 007F0098 7900797B
	s_delay_alu instid0(VALU_DEP_4) | instskip(SKIP_1) | instid1(VALU_DEP_4)// 00000000D23C: BF870224
	v_or3_b32 v34, v34, v35, v109                              // 00000000D240: D6580022 05B64722
	v_and_b32_e32 v35, 0xff0000, v100                          // 00000000D248: 3646C8FF 00FF0000
	v_and_or_b32 v36, 0xff00, v117, v116                       // 00000000D250: D6570024 05D2EAFF 0000FF00
	v_and_b32_e32 v120, 0xff, v120                             // 00000000D25C: 36F0F0FF 000000FF
	v_dual_lshlrev_b32 v126, 8, v119 :: v_dual_lshlrev_b32 v118, 16, v118// 00000000D264: CF451088 00770090 7600767E
	v_and_b32_e32 v127, 0xff, v108                             // 00000000D270: 36FED8FF 000000FF
	s_delay_alu instid0(VALU_DEP_4) | instskip(SKIP_1) | instid1(VALU_DEP_4)// 00000000D278: BF870224
	v_or3_b32 v35, v35, v36, v123                              // 00000000D27C: D6580023 05EE4923
	v_and_b32_e32 v36, 0xff0000, v124                          // 00000000D284: 3648F8FF 00FF0000
	v_and_or_b32 v37, 0xff00, v126, v120                       // 00000000D28C: D6570025 05E2FCFF 0000FF00
	v_dual_lshlrev_b32 v119, 8, v107 :: v_dual_lshlrev_b32 v125, 24, v125// 00000000D298: CF451088 006B0098 7D007D77
	v_and_b32_e32 v122, 0xff, v122                             // 00000000D2A4: 36F4F4FF 000000FF
	v_mul_u32_u24_e32 v28, v72, v106                           // 00000000D2AC: 1638D548
	s_delay_alu instid0(VALU_DEP_4)                            // 00000000D2B0: BF870004
	v_or3_b32 v36, v36, v37, v121                              // 00000000D2B4: D6580024 05E64B24
	v_and_b32_e32 v37, 0xff0000, v118                          // 00000000D2BC: 364AECFF 00FF0000
	v_and_or_b32 v38, 0xff00, v119, v127                       // 00000000D2C4: D6570026 05FEEEFF 0000FF00
	v_mul_u32_u24_e32 v29, v73, v106                           // 00000000D2D0: 163AD549
	v_mul_u32_u24_e32 v30, v74, v106                           // 00000000D2D4: 163CD54A
	v_mul_u32_u24_e32 v31, v75, v106                           // 00000000D2D8: 163ED54B
	v_dual_lshlrev_b32 v14, 8, v97 :: v_dual_lshlrev_b32 v25, 24, v95// 00000000D2DC: CF451088 00610098 19005F0E
	v_or3_b32 v37, v37, v38, v125                              // 00000000D2E8: D6580025 05F64D25
	scratch_load_b32 v38, off, off offset:56 th:TH_LOAD_LU     // 00000000D2F0: ED05007C 00300026 00003800
	v_and_b32_e32 v15, 0xf7, v96                               // 00000000D2FC: 361EC0FF 000000F7
	v_dual_lshlrev_b32 v12, 24, v99 :: v_dual_lshlrev_b32 v13, 16, v98// 00000000D304: CF451098 00630090 0D00620C
	v_and_b32_e32 v24, 0xff, v96                               // 00000000D310: 3630C0FF 000000FF
	v_dual_lshlrev_b32 v40, 16, v94 :: v_dual_lshlrev_b32 v41, 8, v93// 00000000D318: CF451090 005E0088 29005D28
	v_and_b32_e32 v42, 0xf7, v92                               // 00000000D324: 3654B8FF 000000F7
	v_and_or_b32 v15, 0xf700, v14, v15                         // 00000000D32C: D657000F 043E1CFF 0000F700
	v_and_b32_e32 v14, 0xff00, v14                             // 00000000D338: 361C1CFF 0000FF00
	v_and_b32_e32 v43, 0xff, v92                               // 00000000D340: 3656B8FF 000000FF
	v_dual_lshlrev_b32 v46, 8, v85 :: v_dual_lshlrev_b32 v79, 24, v79// 00000000D348: CF451088 00550098 4F004F2E
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000D354: BF870214
	v_and_or_b32 v15, 0xf70000, v13, v15                       // 00000000D358: D657000F 043E1AFF 00F70000
	v_or_b32_e32 v14, v14, v24                                 // 00000000D364: 381C310E
	v_and_or_b32 v24, 0xf700, v41, v42                         // 00000000D368: D6570018 04AA52FF 0000F700
	v_and_b32_e32 v41, 0xff00, v41                             // 00000000D374: 365252FF 0000FF00
	v_and_b32_e32 v13, 0xff0000, v13                           // 00000000D37C: 361A1AFF 00FF0000
	v_and_b32_e32 v47, 0xf7, v84                               // 00000000D384: 365EA8FF 000000F7
	v_dual_lshlrev_b32 v44, 24, v87 :: v_dual_lshlrev_b32 v45, 16, v86// 00000000D38C: CF451098 00570090 2D00562C
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000D398: BF870214
	v_or_b32_e32 v41, v41, v43                                 // 00000000D39C: 38525729
	v_or_b32_e32 v13, v13, v14                                 // 00000000D3A0: 381A1D0D
	v_and_or_b32 v14, 0xf70000, v40, v24                       // 00000000D3A4: D657000E 046250FF 00F70000
	v_and_b32_e32 v24, 0xff0000, v40                           // 00000000D3B0: 363050FF 00FF0000
	v_and_b32_e32 v84, 0xff, v84                               // 00000000D3B8: 36A8A8FF 000000FF
	v_dual_lshlrev_b32 v96, 16, v66 :: v_dual_lshlrev_b32 v97, 8, v65// 00000000D3C0: CF451090 00420088 61004160
	v_or_b32_e32 v65, v12, v13                                 // 00000000D3CC: 38821B0C
	s_delay_alu instid0(VALU_DEP_4)                            // 00000000D3D0: BF870004
	v_or_b32_e32 v24, v24, v41                                 // 00000000D3D4: 38305318
	v_and_or_b32 v41, 0xf7000000, v12, v15                     // 00000000D3D8: D6570029 043E18FF F7000000
	v_and_or_b32 v12, 0xf700, v46, v47                         // 00000000D3E4: D657000C 04BE5CFF 0000F700
	v_and_b32_e32 v13, 0xff00, v46                             // 00000000D3F0: 361A5CFF 0000FF00
	v_dual_lshlrev_b32 v78, 16, v78 :: v_dual_lshlrev_b32 v77, 8, v77// 00000000D3F8: CF451090 004E0088 4D004D4E
	v_and_b32_e32 v85, 0xf7, v76                               // 00000000D404: 36AA98FF 000000F7
	v_and_or_b32 v40, 0xf7000000, v25, v14                     // 00000000D40C: D6570028 043A32FF F7000000
	s_delay_alu instid0(VALU_DEP_4) | instskip(SKIP_4) | instid1(VALU_DEP_4)// 00000000D418: BF870254
	v_or_b32_e32 v13, v13, v84                                 // 00000000D41C: 381AA90D
	v_and_or_b32 v12, 0xf70000, v45, v12                       // 00000000D420: D657000C 04325AFF 00F70000
	v_and_b32_e32 v14, 0xff0000, v45                           // 00000000D42C: 361C5AFF 00FF0000
	v_and_b32_e32 v76, 0xff, v76                               // 00000000D434: 369898FF 000000FF
	v_dual_lshlrev_b32 v86, 24, v91 :: v_dual_lshlrev_b32 v87, 16, v90// 00000000D43C: CF451098 005B0090 57005A56
	v_and_or_b32 v43, 0xf7000000, v44, v12                     // 00000000D448: D657002B 043258FF F7000000
	s_delay_alu instid0(VALU_DEP_4)                            // 00000000D454: BF870004
	v_or_b32_e32 v13, v14, v13                                 // 00000000D458: 381A1B0E
	v_and_or_b32 v12, 0xf700, v77, v85                         // 00000000D45C: D657000C 05569AFF 0000F700
	v_dual_lshlrev_b32 v89, 8, v89 :: v_dual_lshlrev_b32 v83, 24, v83// 00000000D468: CF451088 00590098 53005359
	v_and_b32_e32 v90, 0xf7, v88                               // 00000000D474: 36B4B0FF 000000F7
	v_dual_lshlrev_b32 v92, 8, v69 :: v_dual_lshlrev_b32 v95, 24, v67// 00000000D47C: CF451088 00450098 5F00435C
	v_or_b32_e32 v67, v44, v13                                 // 00000000D488: 38861B2C
	v_and_b32_e32 v13, 0xff00, v77                             // 00000000D48C: 361A9AFF 0000FF00
	v_and_or_b32 v12, 0xf70000, v78, v12                       // 00000000D494: D657000C 04329CFF 00F70000
	v_and_b32_e32 v14, 0xff0000, v78                           // 00000000D4A0: 361C9CFF 00FF0000
	v_dual_lshlrev_b32 v82, 16, v82 :: v_dual_lshlrev_b32 v81, 8, v81// 00000000D4A8: CF451090 00520088 51005152
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000D4B4: BF870214
	v_or_b32_e32 v13, v13, v76                                 // 00000000D4B8: 381A990D
	v_and_or_b32 v42, 0xf7000000, v79, v12                     // 00000000D4BC: D657002A 04329EFF F7000000
	v_and_or_b32 v12, 0xf700, v89, v90                         // 00000000D4C8: D657000C 056AB2FF 0000F700
	v_and_b32_e32 v91, 0xf7, v80                               // 00000000D4D4: 36B6A0FF 000000F7
	v_and_b32_e32 v88, 0xff, v88                               // 00000000D4DC: 36B0B0FF 000000FF
	v_or_b32_e32 v13, v14, v13                                 // 00000000D4E4: 381A1B0E
	v_and_b32_e32 v98, 0xf7, v64                               // 00000000D4E8: 36C480FF 000000F7
	v_and_or_b32 v12, 0xf70000, v87, v12                       // 00000000D4F0: D657000C 0432AEFF 00F70000
	v_and_b32_e32 v14, 0xff0000, v87                           // 00000000D4FC: 361CAEFF 00FF0000
	v_and_b32_e32 v80, 0xff, v80                               // 00000000D504: 36A0A0FF 000000FF
	v_or_b32_e32 v66, v79, v13                                 // 00000000D50C: 38841B4F
	v_and_b32_e32 v13, 0xff00, v89                             // 00000000D510: 361AB2FF 0000FF00
	v_and_or_b32 v45, 0xf7000000, v86, v12                     // 00000000D518: D657002D 0432ACFF F7000000
	v_and_or_b32 v12, 0xf700, v81, v91                         // 00000000D524: D657000C 056EA2FF 0000F700
	v_and_b32_e32 v93, 0xf7, v68                               // 00000000D530: 36BA88FF 000000F7
	v_dual_lshlrev_b32 v71, 24, v71 :: v_dual_lshlrev_b32 v70, 16, v70// 00000000D538: CF451098 00470090 46004647
	v_or_b32_e32 v13, v13, v88                                 // 00000000D544: 381AB10D
	s_delay_alu instid0(VALU_DEP_4)                            // 00000000D548: BF870004
	v_and_or_b32 v12, 0xf70000, v82, v12                       // 00000000D54C: D657000C 0432A4FF 00F70000
	v_and_b32_e32 v94, 0xff, v68                               // 00000000D558: 36BC88FF 000000FF
	v_and_b32_e32 v99, 0xff, v64                               // 00000000D560: 36C680FF 000000FF
	v_mul_u32_u24_e32 v26, v48, v106                           // 00000000D568: 1634D530
	v_or_b32_e32 v13, v14, v13                                 // 00000000D56C: 381A1B0E
	v_and_or_b32 v44, 0xf7000000, v83, v12                     // 00000000D570: D657002C 0432A6FF F7000000
	v_and_or_b32 v12, 0xf700, v97, v98                         // 00000000D57C: D657000C 058AC2FF 0000F700
	v_and_b32_e32 v14, 0xff0000, v82                           // 00000000D588: 361CA4FF 00FF0000
	v_mul_u32_u24_e32 v27, v49, v106                           // 00000000D590: 1636D531
	v_or_b32_e32 v69, v86, v13                                 // 00000000D594: 388A1B56
	v_and_b32_e32 v13, 0xff00, v81                             // 00000000D598: 361AA2FF 0000FF00
	v_and_or_b32 v12, 0xf70000, v96, v12                       // 00000000D5A0: D657000C 0432C0FF 00F70000
	v_and_b32_e32 v15, 0xff0000, v96                           // 00000000D5AC: 361EC0FF 00FF0000
	v_or_b32_e32 v64, v25, v24                                 // 00000000D5B4: 38803119
	v_mul_u32_u24_e32 v24, v50, v106                           // 00000000D5B8: 1630D532
	v_or_b32_e32 v13, v13, v80                                 // 00000000D5BC: 381AA10D
	v_and_or_b32 v46, 0xf7000000, v95, v12                     // 00000000D5C0: D657002E 0432BEFF F7000000
	v_and_or_b32 v12, 0xf700, v92, v93                         // 00000000D5CC: D657000C 0576B8FF 0000F700
	v_mad_u32_u24 v25, v50, v106, v106                         // 00000000D5D8: D60B0019 05AAD532
	v_bitop3_b32 v50, v117, 0xf7f7, v116 bitop3:0xc8           // 00000000D5E0: D6340132 1DD1FF75 0000F7F7
	v_or_b32_e32 v13, v14, v13                                 // 00000000D5EC: 381A1B0E
	v_and_b32_e32 v14, 0xff0000, v70                           // 00000000D5F0: 361C8CFF 00FF0000
	v_and_or_b32 v12, 0xf70000, v70, v12                       // 00000000D5F8: D657000C 04328CFF 00F70000
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_3)// 00000000D604: BF8701A3
	v_or_b32_e32 v68, v83, v13                                 // 00000000D608: 38881B53
	v_and_b32_e32 v13, 0xff00, v97                             // 00000000D60C: 361AC2FF 0000FF00
	v_and_or_b32 v47, 0xf7000000, v71, v12                     // 00000000D614: D657002F 04328EFF F7000000
	v_and_b32_e32 v12, 0xff00, v92                             // 00000000D620: 3618B8FF 0000FF00
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000D628: BF870113
	v_or_b32_e32 v13, v13, v99                                 // 00000000D62C: 381AC70D
	v_or_b32_e32 v12, v12, v94                                 // 00000000D630: 3818BD0C
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_3)// 00000000D634: BF8701A2
	v_or_b32_e32 v13, v15, v13                                 // 00000000D638: 381A1B0F
	v_bitop3_b32 v15, v105, 0xf7f7, v114 bitop3:0xc8           // 00000000D63C: D634010F 1DC9FF69 0000F7F7
	v_or_b32_e32 v12, v14, v12                                 // 00000000D648: 3818190E
	v_bitop3_b32 v14, v101, 0xf7f7, v110 bitop3:0xc8           // 00000000D64C: D634010E 1DB9FF65 0000F7F7
	s_delay_alu instid0(VALU_DEP_4) | instskip(SKIP_1) | instid1(VALU_DEP_4)// 00000000D658: BF870224
	v_or_b32_e32 v70, v95, v13                                 // 00000000D65C: 388C1B5F
	v_bitop3_b32 v13, v119, 0xf7f7, v127 bitop3:0xc8           // 00000000D660: D634010D 1DFDFF77 0000F7F7
	v_or_b32_e32 v71, v71, v12                                 // 00000000D66C: 388E1947
	s_delay_alu instid0(VALU_DEP_4) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000D670: BF870124
	v_and_or_b32 v12, 0xf70000, v102, v14                      // 00000000D674: D657000C 043ACCFF 00F70000
	v_and_or_b32 v14, 0xf70000, v113, v15                      // 00000000D680: D657000E 043EE2FF 00F70000
	v_and_or_b32 v76, 0xf7000000, v112, v12                    // 00000000D68C: D657004C 0432E0FF F7000000
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000D698: BF870002
	v_and_or_b32 v77, 0xf7000000, v115, v14                    // 00000000D69C: D657004D 043AE6FF F7000000
	v_bitop3_b32 v12, v126, 0xf7f7, v120 bitop3:0xc8           // 00000000D6A8: D634010C 1DE1FF7E 0000F7F7
	s_wait_loadcnt 0x0                                         // 00000000D6B4: BFC00000
	v_lshlrev_b32_e32 v107, 16, v38                            // 00000000D6B8: 30D64C90
	scratch_load_b32 v38, off, off offset:48 th:TH_LOAD_LU     // 00000000D6BC: ED05007C 00300026 00003000
	s_wait_loadcnt 0x0                                         // 00000000D6C8: BFC00000
	v_lshlrev_b32_e32 v108, 8, v38                             // 00000000D6CC: 30D84C88
	scratch_load_b32 v38, off, off offset:52 th:TH_LOAD_LU     // 00000000D6D0: ED05007C 00300026 00003400
	v_and_or_b32 v39, 0xff00, v108, v122                       // 00000000D6DC: D6570027 05EAD8FF 0000FF00
	v_bitop3_b32 v14, v108, 0xf7f7, v122 bitop3:0xc8           // 00000000D6E8: D634010E 1DE9FF6C 0000F7F7
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_3) | instid1(VALU_DEP_1)// 00000000D6F4: BF8700C1
	v_and_or_b32 v14, 0xf70000, v107, v14                      // 00000000D6F8: D657000E 043AD6FF 00F70000
	s_wait_loadcnt 0x0                                         // 00000000D704: BFC00000
	v_lshlrev_b32_e32 v72, 24, v38                             // 00000000D708: 30904C98
	v_and_b32_e32 v38, 0xff0000, v107                          // 00000000D70C: 364CD6FF 00FF0000
	v_or3_b32 v38, v38, v39, v72                               // 00000000D714: D6580026 05224F26
	scratch_load_b32 v39, off, off offset:36 th:TH_LOAD_LU     // 00000000D71C: ED05007C 00300027 00002400
	s_wait_loadcnt 0x0                                         // 00000000D728: BFC00000
	v_and_b32_e32 v73, 0xff, v39                               // 00000000D72C: 36924EFF 000000FF
	scratch_load_b32 v39, off, off offset:44 th:TH_LOAD_LU     // 00000000D734: ED05007C 00300027 00002C00
	s_wait_loadcnt 0x0                                         // 00000000D740: BFC00000
	v_lshlrev_b32_e32 v74, 16, v39                             // 00000000D744: 30944E90
	scratch_load_b32 v39, off, off offset:32 th:TH_LOAD_LU     // 00000000D748: ED05007C 00300027 00002000
	v_and_or_b32 v82, 0xf7000000, v72, v14                     // 00000000D754: D6570052 043A90FF F7000000
	s_wait_loadcnt 0x0                                         // 00000000D760: BFC00000
	v_lshlrev_b32_e32 v75, 8, v39                              // 00000000D764: 30964E88
	scratch_load_b32 v39, off, off offset:40 th:TH_LOAD_LU     // 00000000D768: ED05007C 00300027 00002800
	s_wait_loadcnt 0x0                                         // 00000000D774: BFC00000
	v_lshlrev_b32_e32 v48, 24, v39                             // 00000000D778: 30604E98
	v_and_b32_e32 v39, 0xff0000, v74                           // 00000000D77C: 364E94FF 00FF0000
	v_and_or_b32 v49, 0xff00, v75, v73                         // 00000000D784: D6570031 052696FF 0000FF00
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000D790: BF870121
	v_or3_b32 v39, v39, v49, v48                               // 00000000D794: D6580027 04C26327
	v_bitop3_b32 v49, v103, 0xf7f7, v104 bitop3:0xc8           // 00000000D79C: D6340131 1DA1FF67 0000F7F7
	v_wmma_i32_16x16x64_iu8 v[24:31], v[64:71], v[32:39], v[24:31] neg_lo:[1,0,0]// 00000000D7A8: CC720018 3C624140
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000D7B0: BF870001
	v_and_or_b32 v15, 0xf70000, v111, v49                      // 00000000D7B4: D657000F 04C6DEFF 00F70000
	v_and_or_b32 v49, 0xf70000, v100, v50                      // 00000000D7C0: D6570031 04CAC8FF 00F70000
	v_nop                                                      // 00000000D7CC: 7E000000
	v_nop                                                      // 00000000D7D0: 7E000000
	v_nop                                                      // 00000000D7D4: 7E000000
	v_nop                                                      // 00000000D7D8: 7E000000
	v_nop                                                      // 00000000D7DC: 7E000000
	v_nop                                                      // 00000000D7E0: 7E000000
	v_and_or_b32 v32, 0xf70000, v124, v12                      // 00000000D7E4: D6570020 0432F8FF 00F70000
	v_and_or_b32 v33, 0xf70000, v118, v13                      // 00000000D7F0: D6570021 0436ECFF 00F70000
	v_mov_b32_e32 v13, 0                                       // 00000000D7FC: 7E1A0280
	v_and_or_b32 v78, 0xf7000000, v109, v15                    // 00000000D800: D657004E 043EDAFF F7000000
	v_and_or_b32 v79, 0xf7000000, v123, v49                    // 00000000D80C: D657004F 04C6F6FF F7000000
	v_bitop3_b32 v15, v75, 0xf7f7, v73 bitop3:0xc8             // 00000000D818: D634010F 1D25FF4B 0000F7F7
	v_lshl_or_b32 v49, v51, 7, v106                            // 00000000D824: D6560031 05A90F33
	v_and_or_b32 v80, 0xf7000000, v121, v32                    // 00000000D82C: D6570050 0482F2FF F7000000
	v_and_or_b32 v81, 0xf7000000, v125, v33                    // 00000000D838: D6570051 0486FAFF F7000000
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000D844: BF870214
	v_and_or_b32 v15, 0xf70000, v74, v15                       // 00000000D848: D657000F 043E94FF 00F70000
	v_lshlrev_b32_e32 v12, 2, v49                              // 00000000D854: 30186282
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000D858: BF870112
	v_and_or_b32 v83, 0xf7000000, v48, v15                     // 00000000D85C: D6570053 043E60FF F7000000
	v_add_nc_u64_e32 v[14:15], s[4:5], v[12:13]                // 00000000D868: 501C1804
	v_lshlrev_b32_e32 v12, 1, v49                              // 00000000D86C: 30186281
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D870: BF870093
	v_wmma_f32_16x16x64_fp8_fp8 v[32:39], v[40:47], v[76:83], 0// 00000000D874: CC6A0020 1A029928
	v_sub_nc_u64_e32 v[12:13], 0, v[12:13]                     // 00000000D87C: 52181880
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000D880: BF870001
	v_add_nc_u64_e32 v[12:13], v[14:15], v[12:13]              // 00000000D884: 5018190E
	v_wmma_f32_16x16x128_f8f6f4 v[40:47], v[0:11], v[16:23], 0 matrix_a_fmt:MATRIX_FMT_FP6 matrix_b_fmt:MATRIX_FMT_FP4// 00000000D888: CC335028 02022100
	s_clause 0x2                                               // 00000000D890: BF850002
	global_store_b32 v49, v44, s[4:5] offset:4864 scale_offset // 00000000D894: EE068004 16010000 00130031
	global_store_b32 v49, v46, s[4:5] offset:4992 scale_offset // 00000000D8A0: EE068004 17010000 00138031
	global_store_b16 v[12:13], v52, off offset:1024            // 00000000D8AC: EE06407C 1A000000 0004000C
	s_clause 0x1                                               // 00000000D8B8: BF850001
	scratch_load_b128 v[0:3], off, off th:TH_LOAD_LU           // 00000000D8BC: ED05C07C 00300000 00000000
	scratch_load_b128 v[4:7], off, off offset:16 th:TH_LOAD_LU // 00000000D8C8: ED05C07C 00300004 00001000
	s_wait_loadcnt 0x1                                         // 00000000D8D4: BFC00001
	s_clause 0x3                                               // 00000000D8D8: BF850003
	global_store_b32 v49, v0, s[4:5] scale_offset              // 00000000D8DC: EE068004 00010000 00000031
	global_store_b32 v49, v1, s[4:5] offset:64 scale_offset    // 00000000D8E8: EE068004 00810000 00004031
	global_store_b32 v49, v2, s[4:5] offset:128 scale_offset   // 00000000D8F4: EE068004 01010000 00008031
	global_store_b32 v49, v3, s[4:5] offset:192 scale_offset   // 00000000D900: EE068004 01810000 0000C031
	s_wait_loadcnt 0x0                                         // 00000000D90C: BFC00000
	s_clause 0x28                                              // 00000000D910: BF850028
	global_store_b32 v49, v4, s[4:5] offset:256 scale_offset   // 00000000D914: EE068004 02010000 00010031
	global_store_b32 v49, v5, s[4:5] offset:320 scale_offset   // 00000000D920: EE068004 02810000 00014031
	global_store_b32 v49, v6, s[4:5] offset:384 scale_offset   // 00000000D92C: EE068004 03010000 00018031
	global_store_b32 v49, v7, s[4:5] offset:448 scale_offset   // 00000000D938: EE068004 03810000 0001C031
	global_store_d16_hi_b16 v49, v52, s[4:5] offset:1056 scale_offset// 00000000D944: EE094004 1A010000 00042031
	global_store_b16 v49, v53, s[4:5] offset:1088 scale_offset // 00000000D950: EE064004 1A810000 00044031
	global_store_d16_hi_b16 v49, v53, s[4:5] offset:1120 scale_offset// 00000000D95C: EE094004 1A810000 00046031
	global_store_b16 v49, v54, s[4:5] offset:1152 scale_offset // 00000000D968: EE064004 1B010000 00048031
	global_store_d16_hi_b16 v49, v54, s[4:5] offset:1184 scale_offset// 00000000D974: EE094004 1B010000 0004A031
	global_store_b16 v49, v55, s[4:5] offset:1216 scale_offset // 00000000D980: EE064004 1B810000 0004C031
	global_store_b32 v49, v24, s[4:5] offset:1536 scale_offset // 00000000D98C: EE068004 0C010000 00060031
	global_store_d16_hi_b16 v49, v55, s[4:5] offset:1248 scale_offset// 00000000D998: EE094004 1B810000 0004E031
	global_store_b32 v49, v25, s[4:5] offset:1600 scale_offset // 00000000D9A4: EE068004 0C810000 00064031
	global_store_b32 v49, v26, s[4:5] offset:1664 scale_offset // 00000000D9B0: EE068004 0D010000 00068031
	global_store_b32 v49, v27, s[4:5] offset:1728 scale_offset // 00000000D9BC: EE068004 0D810000 0006C031
	global_store_b32 v49, v28, s[4:5] offset:1792 scale_offset // 00000000D9C8: EE068004 0E010000 00070031
	global_store_b32 v49, v29, s[4:5] offset:1856 scale_offset // 00000000D9D4: EE068004 0E810000 00074031
	global_store_b32 v49, v30, s[4:5] offset:1920 scale_offset // 00000000D9E0: EE068004 0F010000 00078031
	global_store_b32 v49, v56, s[4:5] offset:2560 scale_offset // 00000000D9EC: EE068004 1C010000 000A0031
	global_store_b32 v49, v31, s[4:5] offset:1984 scale_offset // 00000000D9F8: EE068004 0F810000 0007C031
	global_store_b32 v49, v57, s[4:5] offset:2624 scale_offset // 00000000DA04: EE068004 1C810000 000A4031
	global_store_b32 v49, v58, s[4:5] offset:2688 scale_offset // 00000000DA10: EE068004 1D010000 000A8031
	global_store_b32 v49, v59, s[4:5] offset:2752 scale_offset // 00000000DA1C: EE068004 1D810000 000AC031
	global_store_b32 v49, v60, s[4:5] offset:2816 scale_offset // 00000000DA28: EE068004 1E010000 000B0031
	global_store_b32 v49, v61, s[4:5] offset:2880 scale_offset // 00000000DA34: EE068004 1E810000 000B4031
	global_store_b32 v49, v62, s[4:5] offset:2944 scale_offset // 00000000DA40: EE068004 1F010000 000B8031
	global_store_b32 v49, v32, s[4:5] offset:3584 scale_offset // 00000000DA4C: EE068004 10010000 000E0031
	global_store_b32 v49, v63, s[4:5] offset:3008 scale_offset // 00000000DA58: EE068004 1F810000 000BC031
	global_store_b32 v49, v33, s[4:5] offset:3648 scale_offset // 00000000DA64: EE068004 10810000 000E4031
	global_store_b32 v49, v34, s[4:5] offset:3712 scale_offset // 00000000DA70: EE068004 11010000 000E8031
	global_store_b32 v49, v35, s[4:5] offset:3776 scale_offset // 00000000DA7C: EE068004 11810000 000EC031
	global_store_b32 v49, v36, s[4:5] offset:3840 scale_offset // 00000000DA88: EE068004 12010000 000F0031
	global_store_b32 v49, v37, s[4:5] offset:3904 scale_offset // 00000000DA94: EE068004 12810000 000F4031
	global_store_b32 v49, v38, s[4:5] offset:3968 scale_offset // 00000000DAA0: EE068004 13010000 000F8031
	global_store_b32 v49, v40, s[4:5] offset:4608 scale_offset // 00000000DAAC: EE068004 14010000 00120031
	global_store_b32 v49, v39, s[4:5] offset:4032 scale_offset // 00000000DAB8: EE068004 13810000 000FC031
	global_store_b32 v49, v41, s[4:5] offset:4672 scale_offset // 00000000DAC4: EE068004 14810000 00124031
	global_store_b32 v49, v42, s[4:5] offset:4736 scale_offset // 00000000DAD0: EE068004 15010000 00128031
	global_store_b32 v49, v43, s[4:5] offset:4800 scale_offset // 00000000DADC: EE068004 15810000 0012C031
	global_store_b32 v49, v45, s[4:5] offset:4928 scale_offset // 00000000DAE8: EE068004 16810000 00134031
	global_store_b32 v49, v47, s[4:5] offset:5056 scale_offset // 00000000DAF4: EE068004 17810000 0013C031
	s_sendmsg sendmsg(MSG_DEALLOC_VGPRS)                       // 00000000DB00: BFB60003
	s_endpgm                                                   // 00000000DB04: BFB00000
	s_nop 0                                                    // 00000000DB08: BF800000
	s_nop 0                                                    // 00000000DB0C: BF800000
	s_nop 0                                                    // 00000000DB10: BF800000
	s_nop 0                                                    // 00000000DB14: BF800000
	s_nop 0                                                    // 00000000DB18: BF800000
	s_nop 0                                                    // 00000000DB1C: BF800000
	s_nop 0                                                    // 00000000DB20: BF800000
	s_nop 0                                                    // 00000000DB24: BF800000
	s_nop 0                                                    // 00000000DB28: BF800000
	s_nop 0                                                    // 00000000DB2C: BF800000
	s_nop 0                                                    // 00000000DB30: BF800000
	s_nop 0                                                    // 00000000DB34: BF800000
	s_nop 0                                                    // 00000000DB38: BF800000
	s_nop 0                                                    // 00000000DB3C: BF800000
	s_nop 0                                                    // 00000000DB40: BF800000
	s_nop 0                                                    // 00000000DB44: BF800000
	s_nop 0                                                    // 00000000DB48: BF800000
	s_nop 0                                                    // 00000000DB4C: BF800000
	s_nop 0                                                    // 00000000DB50: BF800000
	s_nop 0                                                    // 00000000DB54: BF800000
	s_nop 0                                                    // 00000000DB58: BF800000
	s_nop 0                                                    // 00000000DB5C: BF800000
	s_nop 0                                                    // 00000000DB60: BF800000
	s_nop 0                                                    // 00000000DB64: BF800000
	s_nop 0                                                    // 00000000DB68: BF800000
	s_nop 0                                                    // 00000000DB6C: BF800000
	s_nop 0                                                    // 00000000DB70: BF800000
	s_nop 0                                                    // 00000000DB74: BF800000
	s_nop 0                                                    // 00000000DB78: BF800000
	s_nop 0                                                    // 00000000DB7C: BF800000
	s_nop 0                                                    // 00000000DB80: BF800000
	s_nop 0                                                    // 00000000DB84: BF800000
	s_nop 0                                                    // 00000000DB88: BF800000
	s_nop 0                                                    // 00000000DB8C: BF800000
	s_nop 0                                                    // 00000000DB90: BF800000
	s_nop 0                                                    // 00000000DB94: BF800000
	s_nop 0                                                    // 00000000DB98: BF800000
	s_nop 0                                                    // 00000000DB9C: BF800000
	s_nop 0                                                    // 00000000DBA0: BF800000
	s_nop 0                                                    // 00000000DBA4: BF800000
	s_nop 0                                                    // 00000000DBA8: BF800000
	s_nop 0                                                    // 00000000DBAC: BF800000
	s_nop 0                                                    // 00000000DBB0: BF800000
	s_nop 0                                                    // 00000000DBB4: BF800000
	s_nop 0                                                    // 00000000DBB8: BF800000
	s_nop 0                                                    // 00000000DBBC: BF800000
	s_nop 0                                                    // 00000000DBC0: BF800000
	s_nop 0                                                    // 00000000DBC4: BF800000
	s_nop 0                                                    // 00000000DBC8: BF800000
	s_nop 0                                                    // 00000000DBCC: BF800000
	s_nop 0                                                    // 00000000DBD0: BF800000
	s_nop 0                                                    // 00000000DBD4: BF800000
	s_nop 0                                                    // 00000000DBD8: BF800000
	s_nop 0                                                    // 00000000DBDC: BF800000
	s_nop 0                                                    // 00000000DBE0: BF800000
	s_nop 0                                                    // 00000000DBE4: BF800000
	s_nop 0                                                    // 00000000DBE8: BF800000
	s_nop 0                                                    // 00000000DBEC: BF800000
	s_nop 0                                                    // 00000000DBF0: BF800000
	s_nop 0                                                    // 00000000DBF4: BF800000
	s_nop 0                                                    // 00000000DBF8: BF800000
	s_nop 0                                                    // 00000000DBFC: BF800000

000000000000dc00 <wmma12_scaled>:
	s_clause 0x1                                               // 00000000DC00: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000DC04: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000DC0C: F4002080 F8000010
	v_dual_mov_b32 v34, 0 :: v_dual_lshlrev_b32 v1, 7, v0      // 00000000DC14: CA220080 22000087
	v_dual_mov_b32 v35, 0 :: v_dual_lshrrev_b32 v66, 4, v0     // 00000000DC1C: CA2A0080 23420084
	v_dual_mov_b32 v36, 0 :: v_dual_mov_b32 v37, 0             // 00000000DC24: CA100080 24240080
	s_delay_alu instid0(VALU_DEP_3)                            // 00000000DC2C: BF870003
	v_or_b32_e32 v3, 2, v1                                     // 00000000DC30: 38060282
	v_or_b32_e32 v2, 1, v1                                     // 00000000DC34: 38040281
	v_dual_mov_b32 v38, 0 :: v_dual_bitop2_b32 v4, 3, v1 bitop3:0x54// 00000000DC38: CF212080 00000083 04540126
	v_dual_mov_b32 v39, 0 :: v_dual_mov_b32 v40, 0             // 00000000DC44: CA100080 27280080
	v_dual_mov_b32 v41, 0 :: v_dual_mov_b32 v42, 0             // 00000000DC4C: CA100080 292A0080
	v_dual_mov_b32 v43, 0 :: v_dual_mov_b32 v44, 0             // 00000000DC54: CA100080 2B2C0080
	v_dual_mov_b32 v45, 0 :: v_dual_mov_b32 v46, 0             // 00000000DC5C: CA100080 2D2E0080
	v_dual_mov_b32 v47, 0 :: v_dual_mov_b32 v48, 0             // 00000000DC64: CA100080 2F300080
	v_mov_b32_e32 v49, 0                                       // 00000000DC6C: 7E620280
	s_wait_xcnt 0x0                                            // 00000000DC70: BFC50000
	s_mov_b32 s0, 0                                            // 00000000DC74: BE800080
	s_mov_b32 s1, 0                                            // 00000000DC78: BE810080
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000DC7C: BF870009
	s_lshr_b32 s8, s1, 3                                       // 00000000DC80: 85088301
	s_and_b32 s9, s1, 12                                       // 00000000DC84: 8B098C01
	s_and_b32 s8, s8, 6                                        // 00000000DC88: 8B088608
	v_or_b32_e32 v7, s9, v2                                    // 00000000DC8C: 380E0409
	v_add_lshl_u32 v6, s8, v66, 4                              // 00000000DC90: D6470006 02128408
	v_or_b32_e32 v5, s9, v1                                    // 00000000DC98: 380A0209
	s_mov_b32 m0, s0                                           // 00000000DC9C: BEFD0000
	s_add_co_i32 s1, s1, 4                                     // 00000000DCA0: 81018401
	v_movrels_b32_e32 v8, v34                                  // 00000000DCA4: 7E108722
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 00000000DCA8: BF8700B2
	v_dual_add_nc_u32 v7, v7, v6 :: v_dual_add_nc_u32 v5, v5, v6// 00000000DCAC: CF410107 00060105 05000607
	s_add_co_i32 s0, s0, 1                                     // 00000000DCB8: 81008100
	s_cmp_eq_u32 s1, 64                                        // 00000000DCBC: BF06C001
	v_and_b32_e32 v7, 0x3fd, v7                                // 00000000DCC0: 360E0EFF 000003FD
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000DCC8: BF870002
	v_and_b32_e32 v5, 0x3fc, v5                                // 00000000DCCC: 360A0AFF 000003FC
	s_wait_kmcnt 0x0                                           // 00000000DCD4: BFC70000
	s_clause 0x1                                               // 00000000DCD8: BF850001
	global_load_b32 v7, v7, s[6:7] scale_offset                // 00000000DCDC: EE050006 00010007 00000007
	global_load_b32 v5, v5, s[6:7] scale_offset                // 00000000DCE8: EE050006 00010005 00000005
	s_wait_loadcnt 0x1                                         // 00000000DCF4: BFC00001
	s_wait_xcnt 0x1                                            // 00000000DCF8: BFC50001
	v_lshlrev_b32_e32 v7, 8, v7                                // 00000000DCFC: 300E0E88
	s_wait_loadcnt 0x0                                         // 00000000DD00: BFC00000
	v_and_or_b32 v5, 0xf7, v5, v8                              // 00000000DD04: D6570005 04220AFF 000000F7
	v_or_b32_e32 v8, s9, v3                                    // 00000000DD10: 38100609
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000DD14: BF870112
	v_movreld_b32_e32 v34, v5                                  // 00000000DD18: 7E448505
	v_add_nc_u32_e32 v8, v8, v6                                // 00000000DD1C: 4A100D08
	v_and_or_b32 v5, 0xf700, v7, v5                            // 00000000DD20: D6570005 04160EFF 0000F700
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000DD2C: BF870112
	v_and_b32_e32 v8, 0x3fe, v8                                // 00000000DD30: 361010FF 000003FE
	v_movreld_b32_e32 v34, v5                                  // 00000000DD38: 7E448505
	global_load_b32 v7, v8, s[6:7] scale_offset                // 00000000DD3C: EE050006 00010007 00000008
	s_wait_loadcnt 0x0                                         // 00000000DD48: BFC00000
	v_dual_lshlrev_b32 v7, 16, v7 :: v_dual_bitop2_b32 v8, s9, v4 bitop3:0x54// 00000000DD4C: CF452090 00070009 08540407
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000DD58: BF870111
	v_add_nc_u32_e32 v6, v8, v6                                // 00000000DD5C: 4A0C0D08
	v_and_or_b32 v5, 0xf70000, v7, v5                          // 00000000DD60: D6570005 04160EFF 00F70000
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000DD6C: BF870112
	v_and_b32_e32 v6, 0x3ff, v6                                // 00000000DD70: 360C0CFF 000003FF
	v_movreld_b32_e32 v34, v5                                  // 00000000DD78: 7E448505
	global_load_b32 v6, v6, s[6:7] scale_offset                // 00000000DD7C: EE050006 00010006 00000006
	s_wait_loadcnt 0x0                                         // 00000000DD88: BFC00000
	v_lshlrev_b32_e32 v6, 24, v6                               // 00000000DD8C: 300C0C98
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000DD90: BF870091
	v_and_or_b32 v5, 0xf7000000, v6, v5                        // 00000000DD94: D6570005 04160CFF F7000000
	v_movreld_b32_e32 v34, v5                                  // 00000000DDA0: 7E448505
	s_cbranch_scc0 65461                                       // 00000000DDA4: BFA1FFB5 <wmma12_scaled+0x7c>
	v_dual_mov_b32 v2, 0 :: v_dual_bitop2_b32 v67, 15, v0 bitop3:0x40// 00000000DDA8: CF212080 0000008F 43400002
	v_dual_mov_b32 v5, 0 :: v_dual_mov_b32 v3, 0               // 00000000DDB4: CF208080 00000080 03000005
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 00000000DDC0: BF8701B2
	v_dual_mov_b32 v4, 0 :: v_dual_lshlrev_b32 v1, 7, v67      // 00000000DDC4: CA220080 04008687
	v_dual_mov_b32 v6, 0 :: v_dual_mov_b32 v7, 0               // 00000000DDCC: CA100080 06060080
	v_dual_mov_b32 v8, 0 :: v_dual_mov_b32 v9, 0               // 00000000DDD4: CA100080 08080080
	v_or_b32_e32 v68, 0x803, v1                                // 00000000DDDC: 388802FF 00000803
	v_dual_mov_b32 v10, 0 :: v_dual_mov_b32 v11, 0             // 00000000DDE4: CA100080 0A0A0080
	v_dual_mov_b32 v12, 0 :: v_dual_mov_b32 v13, 0             // 00000000DDEC: CA100080 0C0C0080
	v_dual_mov_b32 v14, 0 :: v_dual_mov_b32 v15, 0             // 00000000DDF4: CA100080 0E0E0080
	v_dual_mov_b32 v16, 0 :: v_dual_mov_b32 v17, 0             // 00000000DDFC: CA100080 10100080
	v_dual_mov_b32 v18, 0 :: v_dual_mov_b32 v19, 0             // 00000000DE04: CA100080 12120080
	v_dual_mov_b32 v20, 0 :: v_dual_mov_b32 v21, 0             // 00000000DE0C: CA100080 14140080
	v_dual_mov_b32 v22, 0 :: v_dual_mov_b32 v23, 0             // 00000000DE14: CA100080 16160080
	v_dual_mov_b32 v24, 0 :: v_dual_mov_b32 v25, 0             // 00000000DE1C: CA100080 18180080
	v_dual_mov_b32 v26, 0 :: v_dual_mov_b32 v27, 0             // 00000000DE24: CA100080 1A1A0080
	v_dual_mov_b32 v28, 0 :: v_dual_mov_b32 v29, 0             // 00000000DE2C: CA100080 1C1C0080
	v_dual_mov_b32 v30, 0 :: v_dual_mov_b32 v31, 0             // 00000000DE34: CA100080 1E1E0080
	v_dual_mov_b32 v32, 0 :: v_dual_mov_b32 v33, 0             // 00000000DE3C: CA100080 20200080
	v_dual_mov_b32 v50, 0 :: v_dual_mov_b32 v51, 0             // 00000000DE44: CA100080 32320080
	v_dual_mov_b32 v52, 0 :: v_dual_mov_b32 v53, 0             // 00000000DE4C: CA100080 34340080
	v_dual_mov_b32 v54, 0 :: v_dual_mov_b32 v55, 0             // 00000000DE54: CA100080 36360080
	v_dual_mov_b32 v56, 0 :: v_dual_mov_b32 v57, 0             // 00000000DE5C: CA100080 38380080
	v_dual_mov_b32 v58, 0 :: v_dual_mov_b32 v59, 0             // 00000000DE64: CA100080 3A3A0080
	v_dual_mov_b32 v60, 0 :: v_dual_mov_b32 v61, 0             // 00000000DE6C: CA100080 3C3C0080
	v_dual_mov_b32 v62, 0 :: v_dual_mov_b32 v63, 0             // 00000000DE74: CA100080 3E3E0080
	v_dual_mov_b32 v64, 0 :: v_dual_mov_b32 v65, 0             // 00000000DE7C: CA100080 40400080
	s_mov_b32 s0, 0                                            // 00000000DE84: BE800080
	s_mov_b32 s1, 0                                            // 00000000DE88: BE810080
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000DE8C: BF870009
	v_sub_co_u32 v69, s9, s1, 32                               // 00000000DE90: D7010945 00014001
	s_lshr_b32 s8, s1, 4                                       // 00000000DE98: 85088401
	s_lshr_b32 m0, s1, 3                                       // 00000000DE9C: 857D8301
	s_and_b32 s8, s8, 2                                        // 00000000DEA0: 8B088208
	v_cndmask_b32_e64 v70, v69, s1, s9                         // 00000000DEA4: D5010046 00240345
	v_add_nc_u32_e32 v71, s8, v66                              // 00000000DEAC: 4A8E8408
	s_and_b32 s1, s0, 28                                       // 00000000DEB0: 8B019C00
	v_readfirstlane_b32 s8, v69                                // 00000000DEB4: 7E100545
	s_add_co_i32 s0, s0, 4                                     // 00000000DEB8: 81008400
	v_lshl_add_u32 v70, v71, 5, v70                            // 00000000DEBC: D6460046 05190B47
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000DEC4: BF870121
	v_dual_lshlrev_b32 v71, 4, v70 :: v_dual_add_nc_u32 v73, v70, v1// 00000000DEC8: CF450084 00460146 49000147
	v_bfe_i32 v72, v70, 27, 1                                  // 00000000DED4: D6110048 02053746
	v_dual_add_nc_u32 v70, v68, v70 :: v_dual_bitop2_b32 v71, v71, v67 bitop3:0x54// 00000000DEDC: CF412144 00460147 47544346
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000DEE8: BF870092
	v_dual_add_nc_u32 v74, 7, v73 :: v_dual_lshrrev_b32 v72, 22, v72// 00000000DEEC: CF415087 00490096 4800484A
	v_dual_ashrrev_i32 v75, 31, v74 :: v_dual_add_nc_u32 v72, v71, v72// 00000000DEF8: CF59009F 004A0147 4800484B
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000DF04: BF870111
	v_lshrrev_b32_e32 v75, 22, v75                             // 00000000DF08: 32969696
	v_and_b32_e32 v72, 0xfffffc00, v72                         // 00000000DF0C: 369090FF FFFFFC00
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_4) | instid1(VALU_DEP_1)// 00000000DF14: BF8700D1
	v_dual_add_nc_u32 v75, v74, v75 :: v_dual_sub_nc_u32 v71, v71, v72// 00000000DF18: CF41414A 004B0147 4700484B
	v_movrels_b32_e32 v72, v2                                  // 00000000DF24: 7E908702
	global_load_b32 v71, v71, s[2:3] scale_offset              // 00000000DF28: EE050002 00010047 00000047
	s_wait_loadcnt 0x0                                         // 00000000DF34: BFC00000
	v_and_b32_e32 v71, 15, v71                                 // 00000000DF38: 368E8E8F
	v_lshl_or_b32 v71, v71, s1, v72                            // 00000000DF3C: D6560047 05200347
	v_add_nc_u32_e32 v72, 3, v73                               // 00000000DF44: 4A909283
	v_and_b32_e32 v75, 0xfffffc00, v75                         // 00000000DF48: 369696FF FFFFFC00
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000DF50: BF870113
	v_movreld_b32_e32 v2, v71                                  // 00000000DF54: 7E048547
	v_dual_ashrrev_i32 v73, 31, v72 :: v_dual_sub_nc_u32 v74, v74, v75// 00000000DF58: CF59409F 0048014A 4A004B49
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000DF64: BF870001
	v_lshrrev_b32_e32 v73, 22, v73                             // 00000000DF68: 32929296
	global_load_b32 v71, v74, s[6:7] scale_offset              // 00000000DF6C: EE050006 00010047 0000004A
	s_wait_xcnt 0x0                                            // 00000000DF78: BFC50000
	v_movrels_b32_e32 v74, v18                                 // 00000000DF7C: 7E948712
	s_wait_loadcnt 0x0                                         // 00000000DF80: BFC00000
	v_dual_add_nc_u32 v73, v72, v73 :: v_dual_bitop2_b32 v71, 15, v71 bitop3:0x40// 00000000DF84: CF412148 0049008F 47404749
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000DF90: BF870111
	v_and_b32_e32 v73, 0xfffffc00, v73                         // 00000000DF94: 369292FF FFFFFC00
	v_lshl_or_b32 v71, v71, s1, v74                            // 00000000DF9C: D6560047 05280347
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_3)// 00000000DFA4: BF8701A2
	v_sub_nc_u32_e32 v72, v72, v73                             // 00000000DFA8: 4C909348
	v_movrels_b32_e32 v73, v50                                 // 00000000DFAC: 7E928732
	v_movreld_b32_e32 v18, v71                                 // 00000000DFB0: 7E248547
	global_load_b32 v71, v72, s[6:7] scale_offset              // 00000000DFB4: EE050006 00010047 00000048
	s_wait_xcnt 0x0                                            // 00000000DFC0: BFC50000
	v_ashrrev_i32_e32 v72, 31, v70                             // 00000000DFC4: 34908C9F
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000DFC8: BF870091
	v_lshrrev_b32_e32 v72, 22, v72                             // 00000000DFCC: 32909096
	v_add_nc_u32_e32 v72, v70, v72                             // 00000000DFD0: 4A909146
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000DFD4: BF870091
	v_and_b32_e32 v72, 0xfffffc00, v72                         // 00000000DFD8: 369090FF FFFFFC00
	v_sub_nc_u32_e32 v70, v70, v72                             // 00000000DFE0: 4C8C9146
	global_load_b32 v70, v70, s[6:7] scale_offset              // 00000000DFE4: EE050006 00010046 00000046
	s_wait_loadcnt 0x1                                         // 00000000DFF0: BFC00001
	v_and_b32_e32 v71, 15, v71                                 // 00000000DFF4: 368E8E8F
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000DFF8: BF870091
	v_lshl_or_b32 v71, v71, s1, v73                            // 00000000DFFC: D6560047 05240347
	v_movreld_b32_e32 v50, v71                                 // 00000000E004: 7E648547
	v_movrels_b32_e32 v71, v58                                 // 00000000E008: 7E8E873A
	s_wait_loadcnt 0x0                                         // 00000000E00C: BFC00000
	v_and_b32_e32 v70, 15, v70                                 // 00000000E010: 368C8C8F
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 00000000E014: BF8704A1
	v_lshl_or_b32 v69, v70, s1, v71                            // 00000000E018: D6560045 051C0346
	s_add_co_i32 s1, s8, 33                                    // 00000000E020: 8101A108
	s_cmp_eq_u32 s1, 64                                        // 00000000E024: BF06C001
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000E028: BF870001
	v_movreld_b32_e32 v58, v69                                 // 00000000E02C: 7E748545
	s_cbranch_scc0 65430                                       // 00000000E030: BFA1FF96 <wmma12_scaled+0x28c>
	v_mad_u32_u24 v1, v66, 3, v67                              // 00000000E034: D60B0001 050D0742
	s_movk_i32 s0, 0x300                                       // 00000000E03C: B0000300
	v_mul_u32_u24_e32 v17, 3, v0                               // 00000000E040: 16220083
	s_movk_i32 s2, 0xab                                        // 00000000E044: B00200AB
	s_movk_i32 s6, 0x2ac                                       // 00000000E048: B00602AC
	v_add_nc_u16 v10, v1, 1                                    // 00000000E04C: D703000A 00010301
	v_add_nc_u16 v12, v1, 2                                    // 00000000E054: D703000C 00010501
	v_and_b32_e32 v11, 0xff, v1                                // 00000000E05C: 361602FF 000000FF
	v_add_nc_u16 v13, v1, 3                                    // 00000000E064: D703000D 00010701
	v_add_nc_u32_e32 v28, v66, v67                             // 00000000E06C: 4A388742
	v_and_b32_e32 v14, 0xff, v10                               // 00000000E070: 361C14FF 000000FF
	v_and_b32_e32 v15, 0xff, v12                               // 00000000E078: 361E18FF 000000FF
	v_mul_lo_u16 v11, 0xcd, v11                                // 00000000E080: D705000B 000216FF 000000CD
	v_and_b32_e32 v16, 0xff, v13                               // 00000000E08C: 36201AFF 000000FF
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000E094: BF870214
	v_mul_lo_u16 v14, 0xcd, v14                                // 00000000E098: D705000E 00021CFF 000000CD
	v_mul_lo_u16 v15, 0xcd, v15                                // 00000000E0A4: D705000F 00021EFF 000000CD
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000E0B0: BF870214
	v_lshrrev_b16 v11, 10, v11                                 // 00000000E0B4: D739000B 0002168A
	v_mul_lo_u16 v16, 0xcd, v16                                // 00000000E0BC: D7050010 000220FF 000000CD
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000E0C8: BF870214
	v_lshrrev_b16 v14, 10, v14                                 // 00000000E0CC: D739000E 00021C8A
	v_lshrrev_b16 v15, 10, v15                                 // 00000000E0D4: D739000F 00021E8A
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000E0DC: BF870214
	v_mul_lo_u16 v11, v11, 5                                   // 00000000E0E0: D705000B 00010B0B
	v_lshrrev_b16 v16, 10, v16                                 // 00000000E0E8: D7390010 0002208A
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000E0F0: BF870214
	v_mul_lo_u16 v14, v14, 5                                   // 00000000E0F4: D705000E 00010B0E
	v_mul_lo_u16 v15, v15, 5                                   // 00000000E0FC: D705000F 00010B0F
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000E104: BF870214
	v_sub_nc_u16 v1, v1, v11                                   // 00000000E108: D7040001 00021701
	v_mul_lo_u16 v16, v16, 5                                   // 00000000E110: D7050010 00010B10
	v_mul_u32_u24_e32 v11, 0x30000, v0                         // 00000000E118: 161600FF 00030000
	v_sub_nc_u16 v10, v10, v14                                 // 00000000E120: D704000A 00021D0A
	v_sub_nc_u16 v12, v12, v15                                 // 00000000E128: D704000C 00021F0C
	v_lshlrev_b32_e32 v14, 24, v0                              // 00000000E130: 301C0098
	v_mad_u32_u24 v0, v0, s0, 0x100                            // 00000000E134: D60B0000 03FC0100 00000100
	v_sub_nc_u16 v13, v13, v16                                 // 00000000E140: D704000D 0002210D
	v_mul_lo_u16 v15, 0x56, v67                                // 00000000E148: D705000F 000286FF 00000056
	v_add_nc_u16 v1, 0x7d, v1                                  // 00000000E154: D7030001 000202FF 0000007D
	v_and_b32_e32 v10, 0xff, v10                               // 00000000E160: 361414FF 000000FF
	v_and_b32_e32 v12, 0xff, v12                               // 00000000E168: 361818FF 000000FF
	v_sub_nc_u32_e32 v14, 0x3000000, v14                       // 00000000E170: 4C1C1CFF 03000000
	v_and_b32_e32 v0, 0x300, v0                                // 00000000E178: 360000FF 00000300
	v_lshrrev_b16 v15, 8, v15                                  // 00000000E180: D739000F 00021E88
	v_lshlrev_b32_e32 v13, 24, v13                             // 00000000E188: 301A1A98
	v_perm_b32 v1, v10, v1, 0x6050400                          // 00000000E18C: D6440001 03FE030A 06050400
	v_lshlrev_b32_e32 v10, 16, v12                             // 00000000E198: 30141890
	v_mul_lo_u16 v12, 0x56, v28                                // 00000000E19C: D705000C 000238FF 00000056
	s_mov_b32 s0, 0x20000                                      // 00000000E1A8: BE8000FF 00020000
	v_and_or_b32 v0, v17, 3, v0                                // 00000000E1B0: D6570000 04010711
	v_mul_lo_u16 v15, v15, 3                                   // 00000000E1B8: D705000F 0001070F
	v_bitop3_b32 v11, v11, s0, 0x30000 bitop3:0x6c             // 00000000E1C0: D634050B 8BFC010B 00030000
	v_lshrrev_b16 v12, 8, v12                                  // 00000000E1CC: D739000C 00021888
	v_mad_u16 v16, 0x56, v67, 0x56                             // 00000000E1D4: D6410010 03FE86FF 00000056
	v_or3_b32 v10, v1, v10, v13                                // 00000000E1E0: D658000A 04361501
	v_mov_b32_e32 v1, 0                                        // 00000000E1E8: 7E020280
	v_and_b32_e32 v14, 0x3000000, v14                          // 00000000E1EC: 361C1CFF 03000000
	v_sub_nc_u16 v15, v67, v15                                 // 00000000E1F4: D704000F 00021F43
	v_mul_lo_u16 v12, v12, 3                                   // 00000000E1FC: D705000C 0001070C
	v_lshrrev_b16 v13, 8, v16                                  // 00000000E204: D739000D 00022088
	s_get_pc_i64 s[0:1]                                        // 00000000E20C: BE804700
	s_add_nc_u64 s[0:1], s[0:1], lit64(0xffffffffffffa6f0)     // 00000000E210: A980FE00 FFFFA6F0 FFFFFFFF
	v_or3_b32 v11, v0, v11, v14                                // 00000000E21C: D658000B 043A1700
	v_and_b32_e32 v0, 0xff, v15                                // 00000000E224: 36001EFF 000000FF
	v_sub_nc_u16 v12, v28, v12                                 // 00000000E22C: D704000C 0002191C
	v_mul_lo_u16 v13, v13, 3                                   // 00000000E234: D705000D 0001070D
	v_add_nc_u32_e32 v31, 0x7d7d7d00, v10                      // 00000000E23C: 4A3E14FF 7D7D7D00
	v_add_nc_u32_e32 v30, 0x7e7e7e7e, v11                      // 00000000E244: 4A3C16FF 7E7E7E7E
	v_mad_u16 v11, v28, s2, 0x156                              // 00000000E24C: D641000B 03FC051C 00000156
	s_movk_i32 s2, 0xac                                        // 00000000E258: B00200AC
	v_add_nc_u64_e32 v[26:27], s[0:1], v[0:1]                  // 00000000E25C: 50340000
	v_and_b32_e32 v0, 0xff, v12                                // 00000000E260: 360018FF 000000FF
	v_sub_nc_u16 v12, v67, v13                                 // 00000000E268: D704000C 00021B43
	v_lshrrev_b16 v11, 9, v11                                  // 00000000E270: D739000B 00021689
	v_mad_u16 v13, 0x56, v67, s2                               // 00000000E278: D641000D 000A86FF 00000056
	s_get_pc_i64 s[2:3]                                        // 00000000E284: BE824700
	s_add_nc_u64 s[2:3], s[2:3], lit64(0xffffffffffffa67b)     // 00000000E288: A982FE02 FFFFA67B FFFFFFFF
	v_add_nc_u16 v29, v12, 1                                   // 00000000E294: D703001D 0001030C
	v_mul_lo_u16 v32, v11, 3                                   // 00000000E29C: D7050020 0001070B
	v_lshrrev_b16 v33, 8, v13                                  // 00000000E2A4: D7390021 00021A88
	v_wmma_scale_f32_16x16x128_f8f6f4 v[10:17], v[34:49], v[2:9], 0, v31, v30 matrix_b_fmt:MATRIX_FMT_FP4 matrix_a_scale:MATRIX_SCALE_ROW1// 00000000E2AC: CC350800 00023D1F CC33400A 02020522
	v_nop                                                      // 00000000E2BC: 7E000000
	v_nop                                                      // 00000000E2C0: 7E000000
	v_nop                                                      // 00000000E2C4: 7E000000
	v_nop                                                      // 00000000E2C8: 7E000000
	v_nop                                                      // 00000000E2CC: 7E000000
	v_nop                                                      // 00000000E2D0: 7E000000
	v_nop                                                      // 00000000E2D4: 7E000000
	v_nop                                                      // 00000000E2D8: 7E000000
	v_mad_u16 v34, 0xab, v28, s6                               // 00000000E2DC: D6410022 001A38FF 000000AB
	s_movk_i32 s6, 0x102                                       // 00000000E2E8: B0060102
	v_add_nc_u64_e32 v[30:31], s[2:3], v[0:1]                  // 00000000E2EC: 503C0002
	v_and_b32_e32 v0, 0xff, v29                                // 00000000E2F0: 36003AFF 000000FF
	v_sub_nc_u16 v29, v28, v32                                 // 00000000E2F8: D704001D 0002411C
	v_mul_lo_u16 v35, v33, 3                                   // 00000000E300: D7050023 00010721
	v_lshrrev_b16 v34, 9, v34                                  // 00000000E308: D7390022 00024489
	v_mad_u16 v36, 0x56, v67, s6                               // 00000000E310: D6410024 001A86FF 00000056
	s_movk_i32 s6, 0x402                                       // 00000000E31C: B0060402
	v_add_nc_u64_e32 v[32:33], s[0:1], v[0:1]                  // 00000000E320: 50400000
	v_add_nc_u16 v0, v29, 2                                    // 00000000E324: D7030000 0001051D
	v_sub_nc_u16 v29, v67, v35                                 // 00000000E32C: D704001D 00024743
	v_mul_lo_u16 v34, v34, 3                                   // 00000000E334: D7050022 00010722
	v_lshrrev_b16 v35, 8, v36                                  // 00000000E33C: D7390023 00024888
	v_mad_u16 v36, 0xab, v28, s6                               // 00000000E344: D6410024 001A38FF 000000AB
	v_and_b32_e32 v0, 0xff, v0                                 // 00000000E350: 360000FF 000000FF
	v_add_nc_u16 v29, v29, 2                                   // 00000000E358: D703001D 0001051D
	v_sub_nc_u16 v37, v28, v34                                 // 00000000E360: D7040025 0002451C
	v_mul_lo_u16 v38, v35, 3                                   // 00000000E368: D7050026 00010723
	v_lshrrev_b16 v36, 9, v36                                  // 00000000E370: D7390024 00024889
	v_add_nc_u64_e32 v[34:35], s[2:3], v[0:1]                  // 00000000E378: 50440002
	v_and_b32_e32 v0, 0xff, v29                                // 00000000E37C: 36003AFF 000000FF
	v_add_nc_u16 v29, v37, 4                                   // 00000000E384: D703001D 00010925
	v_sub_nc_u16 v38, v67, v38                                 // 00000000E38C: D7040026 00024D43
	v_mul_lo_u16 v39, v36, 3                                   // 00000000E394: D7050027 00010724
	s_movk_i32 s6, 0x158                                       // 00000000E39C: B0060158
	v_add_nc_u64_e32 v[36:37], s[0:1], v[0:1]                  // 00000000E3A0: 50480000
	v_and_b32_e32 v0, 0xff, v29                                // 00000000E3A4: 36003AFF 000000FF
	v_add_nc_u16 v29, v38, 3                                   // 00000000E3AC: D703001D 00010726
	v_sub_nc_u16 v40, v28, v39                                 // 00000000E3B4: D7040028 00024F1C
	global_load_u8 v42, v[26:27], off                          // 00000000E3BC: EE04007C 0000002A 0000001A
	global_load_u8 v43, v[30:31], off                          // 00000000E3C8: EE04007C 0000002B 0000001E
	global_load_u8 v44, v[32:33], off                          // 00000000E3D4: EE04007C 0000002C 00000020
	global_load_u8 v45, v[34:35], off                          // 00000000E3E0: EE04007C 0000002D 00000022
	v_add_nc_u64_e32 v[38:39], s[2:3], v[0:1]                  // 00000000E3EC: 504C0002
	v_and_b32_e32 v0, 0xff, v29                                // 00000000E3F0: 36003AFF 000000FF
	v_add_nc_u16 v29, v40, 6                                   // 00000000E3F8: D703001D 00010D28
	global_load_u8 v46, v[36:37], off                          // 00000000E400: EE04007C 0000002E 00000024
	global_load_u8 v47, v[38:39], off                          // 00000000E40C: EE04007C 0000002F 00000026
	v_add_nc_u64_e32 v[40:41], s[0:1], v[0:1]                  // 00000000E418: 50500000
	v_and_b32_e32 v0, 0xff, v29                                // 00000000E41C: 36003AFF 000000FF
	v_mad_u16 v29, 0x56, v67, s6                               // 00000000E424: D641001D 001A86FF 00000056
	s_movk_i32 s6, 0x558                                       // 00000000E430: B0060558
	s_wait_xcnt 0x5                                            // 00000000E434: BFC50005
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000E438: BF870112
	v_add_nc_u64_e32 v[26:27], s[2:3], v[0:1]                  // 00000000E43C: 50340002
	v_lshrrev_b16 v29, 8, v29                                  // 00000000E440: D739001D 00023A88
	global_load_u8 v36, v[40:41], off                          // 00000000E448: EE04007C 00000024 00000028
	global_load_u8 v37, v[26:27], off                          // 00000000E454: EE04007C 00000025 0000001A
	v_mul_lo_u16 v29, v29, 3                                   // 00000000E460: D705001D 0001071D
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000E468: BF870091
	v_sub_nc_u16 v29, v67, v29                                 // 00000000E46C: D704001D 00023B43
	v_add_nc_u16 v29, v29, 4                                   // 00000000E474: D703001D 0001091D
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 00000000E47C: BF870131
	v_and_b32_e32 v0, 0xff, v29                                // 00000000E480: 36003AFF 000000FF
	v_mad_u16 v29, 0xab, v28, s6                               // 00000000E488: D641001D 001A38FF 000000AB
	s_movk_i32 s6, 0x1ae                                       // 00000000E494: B00601AE
	v_add_nc_u64_e32 v[30:31], s[0:1], v[0:1]                  // 00000000E498: 503C0000
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000E49C: BF870092
	v_lshrrev_b16 v29, 9, v29                                  // 00000000E4A0: D739001D 00023A89
	v_mul_lo_u16 v29, v29, 3                                   // 00000000E4A8: D705001D 0001071D
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000E4B0: BF870091
	v_sub_nc_u16 v29, v28, v29                                 // 00000000E4B4: D704001D 00023B1C
	v_add_nc_u16 v29, v29, 8                                   // 00000000E4BC: D703001D 0001111D
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 00000000E4C4: BF870131
	v_and_b32_e32 v0, 0xff, v29                                // 00000000E4C8: 36003AFF 000000FF
	v_mad_u16 v29, 0x56, v67, s6                               // 00000000E4D0: D641001D 001A86FF 00000056
	s_movk_i32 s6, 0x6ae                                       // 00000000E4DC: B00606AE
	v_add_nc_u64_e32 v[32:33], s[2:3], v[0:1]                  // 00000000E4E0: 50400002
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_3) | instid1(VALU_DEP_1)// 00000000E4E4: BF8700C2
	v_lshrrev_b16 v29, 8, v29                                  // 00000000E4E8: D739001D 00023A88
	global_load_u8 v48, v[30:31], off                          // 00000000E4F0: EE04007C 00000030 0000001E
	global_load_u8 v49, v[32:33], off                          // 00000000E4FC: EE04007C 00000031 00000020
	v_mul_lo_u16 v29, v29, 3                                   // 00000000E508: D705001D 0001071D
	v_sub_nc_u16 v29, v67, v29                                 // 00000000E510: D704001D 00023B43
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000E518: BF870091
	v_add_nc_u16 v29, v29, 5                                   // 00000000E51C: D703001D 00010B1D
	v_and_b32_e32 v0, 0xff, v29                                // 00000000E524: 36003AFF 000000FF
	v_mad_u16 v29, 0xab, v28, s6                               // 00000000E52C: D641001D 001A38FF 000000AB
	s_movk_i32 s6, 0x204                                       // 00000000E538: B0060204
	s_wait_xcnt 0x2                                            // 00000000E53C: BFC50002
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000E540: BF870112
	v_add_nc_u64_e32 v[26:27], s[0:1], v[0:1]                  // 00000000E544: 50340000
	v_lshrrev_b16 v29, 9, v29                                  // 00000000E548: D739001D 00023A89
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000E550: BF870091
	v_mul_lo_u16 v29, v29, 3                                   // 00000000E554: D705001D 0001071D
	v_sub_nc_u16 v29, v28, v29                                 // 00000000E55C: D704001D 00023B1C
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000E564: BF870091
	v_add_nc_u16 v29, v29, 10                                  // 00000000E568: D703001D 0001151D
	v_and_b32_e32 v0, 0xff, v29                                // 00000000E570: 36003AFF 000000FF
	v_mad_u16 v29, 0x56, v67, s6                               // 00000000E578: D641001D 001A86FF 00000056
	s_movk_i32 s6, 0x804                                       // 00000000E584: B0060804
	s_wait_xcnt 0x1                                            // 00000000E588: BFC50001
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000E58C: BF870112
	v_add_nc_u64_e32 v[30:31], s[2:3], v[0:1]                  // 00000000E590: 503C0002
	v_lshrrev_b16 v29, 8, v29                                  // 00000000E594: D739001D 00023A88
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000E59C: BF870091
	v_mul_lo_u16 v29, v29, 3                                   // 00000000E5A0: D705001D 0001071D
	v_sub_nc_u16 v29, v67, v29                                 // 00000000E5A8: D704001D 00023B43
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000E5B0: BF870091
	v_add_nc_u16 v29, v29, 6                                   // 00000000E5B4: D703001D 00010D1D
	v_and_b32_e32 v0, 0xff, v29                                // 00000000E5BC: 36003AFF 000000FF
	v_mad_u16 v29, 0xab, v28, s6                               // 00000000E5C4: D641001D 001A38FF 000000AB
	s_movk_i32 s6, 0x95a                                       // 00000000E5D0: B006095A
	s_wait_xcnt 0x0                                            // 00000000E5D4: BFC50000
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000E5D8: BF870112
	v_add_nc_u64_e32 v[32:33], s[0:1], v[0:1]                  // 00000000E5DC: 50400000
	v_lshrrev_b16 v29, 9, v29                                  // 00000000E5E0: D739001D 00023A89
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000E5E8: BF870091
	v_mul_lo_u16 v29, v29, 3                                   // 00000000E5EC: D705001D 0001071D
	v_sub_nc_u16 v29, v28, v29                                 // 00000000E5F4: D704001D 00023B1C
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000E5FC: BF870091
	v_add_nc_u16 v29, v29, 12                                  // 00000000E600: D703001D 0001191D
	v_and_b32_e32 v0, 0xff, v29                                // 00000000E608: 36003AFF 000000FF
	v_mad_u16 v29, 0xab, v28, s6                               // 00000000E610: D641001D 001A38FF 000000AB
	s_movk_i32 s6, 0x25a                                       // 00000000E61C: B006025A
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000E620: BF870091
	v_lshrrev_b16 v29, 9, v29                                  // 00000000E624: D739001D 00023A89
	v_mul_lo_u16 v29, v29, 3                                   // 00000000E62C: D705001D 0001071D
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000E634: BF870121
	v_sub_nc_u16 v34, v28, v29                                 // 00000000E638: D7040022 00023B1C
	v_mad_u16 v28, 0x56, v67, s6                               // 00000000E640: D641001C 001A86FF 00000056
	v_add_nc_u16 v38, v34, 14                                  // 00000000E64C: D7030026 00011D22
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000E654: BF870092
	v_lshrrev_b16 v28, 8, v28                                  // 00000000E658: D739001C 00023888
	v_mul_lo_u16 v28, v28, 3                                   // 00000000E660: D705001C 0001071C
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000E668: BF870091
	v_sub_nc_u16 v28, v67, v28                                 // 00000000E66C: D704001C 00023943
	v_add_nc_u16 v35, v28, 7                                   // 00000000E674: D7030023 00010F1C
	v_add_nc_u64_e32 v[28:29], s[2:3], v[0:1]                  // 00000000E67C: 50380002
	global_load_u8 v68, v[26:27], off                          // 00000000E680: EE04007C 00000044 0000001A
	global_load_u8 v69, v[30:31], off                          // 00000000E68C: EE04007C 00000045 0000001E
	global_load_u8 v70, v[32:33], off                          // 00000000E698: EE04007C 00000046 00000020
	global_load_u8 v71, v[28:29], off                          // 00000000E6A4: EE04007C 00000047 0000001C
	v_and_b32_e32 v0, 0xff, v35                                // 00000000E6B0: 360046FF 000000FF
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000E6B8: BF8700A1
	v_add_nc_u64_e32 v[34:35], s[0:1], v[0:1]                  // 00000000E6BC: 50440000
	v_and_b32_e32 v0, 0xff, v38                                // 00000000E6C0: 36004CFF 000000FF
	v_add_nc_u64_e32 v[0:1], s[2:3], v[0:1]                    // 00000000E6C8: 50000002
	global_load_u8 v72, v[34:35], off                          // 00000000E6CC: EE04007C 00000048 00000022
	global_load_u8 v73, v[0:1], off                            // 00000000E6D8: EE04007C 00000049 00000000
	s_wait_loadcnt 0xf                                         // 00000000E6E4: BFC0000F
	s_wait_xcnt 0x0                                            // 00000000E6E8: BFC50000
	v_and_b32_e32 v0, 0xffff, v42                              // 00000000E6EC: 360054FF 0000FFFF
	s_wait_loadcnt 0xe                                         // 00000000E6F4: BFC0000E
	v_and_b32_e32 v1, 0xffff, v43                              // 00000000E6F8: 360256FF 0000FFFF
	s_wait_loadcnt 0xc                                         // 00000000E700: BFC0000C
	v_dual_lshlrev_b32 v26, 8, v44 :: v_dual_lshlrev_b32 v27, 8, v45// 00000000E704: CF451088 002C0088 1B002D1A
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000E710: BF870121
	v_dual_lshlrev_b32 v42, 2, v67 :: v_dual_bitop2_b32 v0, v26, v0 bitop3:0x54// 00000000E714: CF452082 0043011A 0054002A
	s_wait_loadcnt 0xb                                         // 00000000E720: BFC0000B
	v_dual_lshlrev_b32 v43, 16, v46 :: v_dual_bitop2_b32 v1, v27, v1 bitop3:0x54// 00000000E724: CF452090 002E011B 0154012B
	s_wait_loadcnt 0xa                                         // 00000000E730: BFC0000A
	v_lshlrev_b32_e32 v44, 16, v47                             // 00000000E734: 30585E90
	v_lshl_or_b32 v47, v66, 9, v42                             // 00000000E738: D656002F 04A91342
	s_wait_loadcnt 0x8                                         // 00000000E740: BFC00008
	v_dual_lshlrev_b32 v45, 24, v36 :: v_dual_lshlrev_b32 v46, 24, v37// 00000000E744: CF451098 00240098 2E00252D
	v_wmma_f32_32x16x128_f4 v[26:41], v[50:65], v[2:9], 0      // 00000000E750: CC88401A 1A020532
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000E758: BF870001
	v_or3_b32 v0, v0, v43, v45                                 // 00000000E75C: D6580000 04B65700
	global_store_b32 v47, v26, s[4:5] offset:2048              // 00000000E764: EE068004 0D000000 0008002F
	v_or3_b32 v0, 0, v0, 0                                     // 00000000E770: D6580000 02020080
	s_clause 0x7                                               // 00000000E778: BF850007
	global_store_b32 v47, v10, s[4:5]                          // 00000000E77C: EE068004 05000000 0000002F
	global_store_b32 v47, v11, s[4:5] offset:64                // 00000000E788: EE068004 05800000 0000402F
	global_store_b32 v47, v12, s[4:5] offset:128               // 00000000E794: EE068004 06000000 0000802F
	global_store_b32 v47, v13, s[4:5] offset:192               // 00000000E7A0: EE068004 06800000 0000C02F
	global_store_b32 v47, v14, s[4:5] offset:256               // 00000000E7AC: EE068004 07000000 0001002F
	global_store_b32 v47, v15, s[4:5] offset:320               // 00000000E7B8: EE068004 07800000 0001402F
	global_store_b32 v47, v16, s[4:5] offset:384               // 00000000E7C4: EE068004 08000000 0001802F
	global_store_b32 v47, v17, s[4:5] offset:448               // 00000000E7D0: EE068004 08800000 0001C02F
	v_or3_b32 v0, 0, v0, 0                                     // 00000000E7DC: D6580000 02020080
	s_wait_loadcnt 0x5                                         // 00000000E7E4: BFC00005
	v_lshlrev_b32_e32 v42, 8, v68                              // 00000000E7E8: 30548888
	v_or3_b32 v1, v1, v44, v46                                 // 00000000E7EC: D6580001 04BA5901
	s_wait_loadcnt 0x3                                         // 00000000E7F4: BFC00003
	v_dual_lshlrev_b32 v43, 8, v69 :: v_dual_lshlrev_b32 v44, 16, v70// 00000000E7F8: CF451088 00450090 2C00462B
	s_wait_loadcnt 0x2                                         // 00000000E804: BFC00002
	v_lshlrev_b32_e32 v45, 16, v71                             // 00000000E808: 305A8E90
	s_wait_xcnt 0x8                                            // 00000000E80C: BFC50008
	v_or3_b32 v26, v48, 0, v42                                 // 00000000E810: D658001A 04A90130
	v_or3_b32 v1, 0, v1, 0                                     // 00000000E818: D6580001 02020280
	v_or3_b32 v43, v49, 0, v43                                 // 00000000E820: D658002B 04AD0131
	v_add_nc_u32_e32 v49, 0x800, v47                           // 00000000E828: 4A625EFF 00000800
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 00000000E830: BF8700B3
	v_or3_b32 v42, 0, v1, 0                                    // 00000000E834: D658002A 02020280
	s_wait_loadcnt 0x0                                         // 00000000E83C: BFC00000
	v_dual_lshlrev_b32 v46, 24, v72 :: v_dual_lshlrev_b32 v48, 24, v73// 00000000E840: CF451098 00480098 3000492E
	v_or3_b32 v1, v44, v26, v46                                // 00000000E84C: D6580001 04BA352C
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000E854: BF8700A2
	v_or3_b32 v43, v45, v43, v48                               // 00000000E858: D658002B 04C2572D
	s_wait_xcnt 0x0                                            // 00000000E860: BFC50000
	v_wmma_scale16_f32_16x16x128_f8f6f4 v[10:17], v[18:25], v[2:9], 0, v[0:1], v[42:43] matrix_a_fmt:MATRIX_FMT_FP4 matrix_b_fmt:MATRIX_FMT_FP4 matrix_b_scale:MATRIX_SCALE_ROW1 matrix_a_scale_fmt:MATRIX_SCALE_FMT_E4M3 matrix_b_scale_fmt:MATRIX_SCALE_FMT_E5M3// 00000000E864: CC3A0100 48025500 CC33600A 02020512
	s_clause 0x16                                              // 00000000E874: BF850016
	global_store_b32 v47, v10, s[4:5] offset:1024              // 00000000E878: EE068004 05000000 0004002F
	global_store_b32 v47, v11, s[4:5] offset:1088              // 00000000E884: EE068004 05800000 0004402F
	global_store_b32 v47, v12, s[4:5] offset:1152              // 00000000E890: EE068004 06000000 0004802F
	global_store_b32 v47, v13, s[4:5] offset:1216              // 00000000E89C: EE068004 06800000 0004C02F
	global_store_b32 v47, v14, s[4:5] offset:1280              // 00000000E8A8: EE068004 07000000 0005002F
	global_store_b32 v47, v15, s[4:5] offset:1344              // 00000000E8B4: EE068004 07800000 0005402F
	global_store_b32 v47, v16, s[4:5] offset:1408              // 00000000E8C0: EE068004 08000000 0005802F
	global_store_b32 v47, v17, s[4:5] offset:1472              // 00000000E8CC: EE068004 08800000 0005C02F
	global_store_b32 v49, v27, s[4:5] offset:64                // 00000000E8D8: EE068004 0D800000 00004031
	global_store_b32 v49, v28, s[4:5] offset:128               // 00000000E8E4: EE068004 0E000000 00008031
	global_store_b32 v49, v29, s[4:5] offset:192               // 00000000E8F0: EE068004 0E800000 0000C031
	global_store_b32 v49, v30, s[4:5] offset:256               // 00000000E8FC: EE068004 0F000000 00010031
	global_store_b32 v49, v31, s[4:5] offset:320               // 00000000E908: EE068004 0F800000 00014031
	global_store_b32 v49, v32, s[4:5] offset:384               // 00000000E914: EE068004 10000000 00018031
	global_store_b32 v49, v33, s[4:5] offset:448               // 00000000E920: EE068004 10800000 0001C031
	global_store_b32 v49, v34, s[4:5] offset:1024              // 00000000E92C: EE068004 11000000 00040031
	global_store_b32 v49, v35, s[4:5] offset:1088              // 00000000E938: EE068004 11800000 00044031
	global_store_b32 v49, v36, s[4:5] offset:1152              // 00000000E944: EE068004 12000000 00048031
	global_store_b32 v49, v37, s[4:5] offset:1216              // 00000000E950: EE068004 12800000 0004C031
	global_store_b32 v49, v38, s[4:5] offset:1280              // 00000000E95C: EE068004 13000000 00050031
	global_store_b32 v49, v39, s[4:5] offset:1344              // 00000000E968: EE068004 13800000 00054031
	global_store_b32 v49, v40, s[4:5] offset:1408              // 00000000E974: EE068004 14000000 00058031
	global_store_b32 v49, v41, s[4:5] offset:1472              // 00000000E980: EE068004 14800000 0005C031
	s_sendmsg sendmsg(MSG_DEALLOC_VGPRS)                       // 00000000E98C: BFB60003
	s_endpgm                                                   // 00000000E990: BFB00000
	s_nop 0                                                    // 00000000E994: BF800000
	s_nop 0                                                    // 00000000E998: BF800000
	s_nop 0                                                    // 00000000E99C: BF800000
	s_nop 0                                                    // 00000000E9A0: BF800000
	s_nop 0                                                    // 00000000E9A4: BF800000
	s_nop 0                                                    // 00000000E9A8: BF800000
	s_nop 0                                                    // 00000000E9AC: BF800000
	s_nop 0                                                    // 00000000E9B0: BF800000
	s_nop 0                                                    // 00000000E9B4: BF800000
	s_nop 0                                                    // 00000000E9B8: BF800000
	s_nop 0                                                    // 00000000E9BC: BF800000
	s_nop 0                                                    // 00000000E9C0: BF800000
	s_nop 0                                                    // 00000000E9C4: BF800000
	s_nop 0                                                    // 00000000E9C8: BF800000
	s_nop 0                                                    // 00000000E9CC: BF800000
	s_nop 0                                                    // 00000000E9D0: BF800000
	s_nop 0                                                    // 00000000E9D4: BF800000
	s_nop 0                                                    // 00000000E9D8: BF800000
	s_nop 0                                                    // 00000000E9DC: BF800000
	s_nop 0                                                    // 00000000E9E0: BF800000
	s_nop 0                                                    // 00000000E9E4: BF800000
	s_nop 0                                                    // 00000000E9E8: BF800000
	s_nop 0                                                    // 00000000E9EC: BF800000
	s_nop 0                                                    // 00000000E9F0: BF800000
	s_nop 0                                                    // 00000000E9F4: BF800000
	s_nop 0                                                    // 00000000E9F8: BF800000
	s_nop 0                                                    // 00000000E9FC: BF800000

000000000000ea00 <many_vgprs>:
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000000EA00: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 00000000EA08: BFC70000
	s_clause 0x3e                                              // 00000000EA0C: BF85003E
	global_load_b32 v2, v0, s[2:3] offset:16512 scale_offset   // 00000000EA10: EE050002 00010002 00408000
	global_load_b32 v3, v0, s[2:3] offset:1280 scale_offset    // 00000000EA1C: EE050002 00010003 00050000
	global_load_b32 v4, v0, s[2:3] offset:384 scale_offset     // 00000000EA28: EE050002 00010004 00018000
	global_load_b32 v1, v0, s[2:3] offset:128 scale_offset     // 00000000EA34: EE050002 00010001 00008000
	global_load_b32 v5, v0, s[2:3] offset:2176 scale_offset    // 00000000EA40: EE050002 00010005 00088000
	global_load_b32 v6, v0, s[2:3] scale_offset                // 00000000EA4C: EE050002 00010006 00000000
	global_load_b32 v7, v0, s[2:3] offset:256 scale_offset     // 00000000EA58: EE050002 00010007 00010000
	global_load_b32 v8, v0, s[2:3] offset:3072 scale_offset    // 00000000EA64: EE050002 00010008 000C0000
	global_load_b32 v9, v0, s[2:3] offset:512 scale_offset     // 00000000EA70: EE050002 00010009 00020000
	global_load_b32 v10, v0, s[2:3] offset:3968 scale_offset   // 00000000EA7C: EE050002 0001000A 000F8000
	global_load_b32 v11, v0, s[2:3] offset:640 scale_offset    // 00000000EA88: EE050002 0001000B 00028000
	global_load_b32 v12, v0, s[2:3] offset:4864 scale_offset   // 00000000EA94: EE050002 0001000C 00130000
	global_load_b32 v13, v0, s[2:3] offset:5760 scale_offset   // 00000000EAA0: EE050002 0001000D 00168000
	global_load_b32 v14, v0, s[2:3] offset:768 scale_offset    // 00000000EAAC: EE050002 0001000E 00030000
	global_load_b32 v15, v0, s[2:3] offset:6656 scale_offset   // 00000000EAB8: EE050002 0001000F 001A0000
	global_load_b32 v16, v0, s[2:3] offset:7552 scale_offset   // 00000000EAC4: EE050002 00010010 001D8000
	global_load_b32 v17, v0, s[2:3] offset:896 scale_offset    // 00000000EAD0: EE050002 00010011 00038000
	global_load_b32 v18, v0, s[2:3] offset:8448 scale_offset   // 00000000EADC: EE050002 00010012 00210000
	global_load_b32 v19, v0, s[2:3] offset:1024 scale_offset   // 00000000EAE8: EE050002 00010013 00040000
	global_load_b32 v20, v0, s[2:3] offset:1152 scale_offset   // 00000000EAF4: EE050002 00010014 00048000
	global_load_b32 v21, v0, s[2:3] offset:9344 scale_offset   // 00000000EB00: EE050002 00010015 00248000
	global_load_b32 v22, v0, s[2:3] offset:10240 scale_offset  // 00000000EB0C: EE050002 00010016 00280000
	global_load_b32 v23, v0, s[2:3] offset:1408 scale_offset   // 00000000EB18: EE050002 00010017 00058000
	global_load_b32 v24, v0, s[2:3] offset:1536 scale_offset   // 00000000EB24: EE050002 00010018 00060000
	global_load_b32 v25, v0, s[2:3] offset:11136 scale_offset  // 00000000EB30: EE050002 00010019 002B8000
	global_load_b32 v26, v0, s[2:3] offset:12032 scale_offset  // 00000000EB3C: EE050002 0001001A 002F0000
	global_load_b32 v27, v0, s[2:3] offset:1664 scale_offset   // 00000000EB48: EE050002 0001001B 00068000
	global_load_b32 v28, v0, s[2:3] offset:12928 scale_offset  // 00000000EB54: EE050002 0001001C 00328000
	global_load_b32 v29, v0, s[2:3] offset:1792 scale_offset   // 00000000EB60: EE050002 0001001D 00070000
	global_load_b32 v30, v0, s[2:3] offset:13824 scale_offset  // 00000000EB6C: EE050002 0001001E 00360000
	global_load_b32 v31, v0, s[2:3] offset:14720 scale_offset  // 00000000EB78: EE050002 0001001F 00398000
	global_load_b32 v32, v0, s[2:3] offset:1920 scale_offset   // 00000000EB84: EE050002 00010020 00078000
	global_load_b32 v33, v0, s[2:3] offset:15616 scale_offset  // 00000000EB90: EE050002 00010021 003D0000
	global_load_b32 v34, v0, s[2:3] offset:2048 scale_offset   // 00000000EB9C: EE050002 00010022 00080000
	global_load_b32 v35, v0, s[2:3] offset:2304 scale_offset   // 00000000EBA8: EE050002 00010023 00090000
	global_load_b32 v36, v0, s[2:3] offset:17408 scale_offset  // 00000000EBB4: EE050002 00010024 00440000
	global_load_b32 v37, v0, s[2:3] offset:2432 scale_offset   // 00000000EBC0: EE050002 00010025 00098000
	global_load_b32 v38, v0, s[2:3] offset:2560 scale_offset   // 00000000EBCC: EE050002 00010026 000A0000
	global_load_b32 v39, v0, s[2:3] offset:18304 scale_offset  // 00000000EBD8: EE050002 00010027 00478000
	global_load_b32 v40, v0, s[2:3] offset:19200 scale_offset  // 00000000EBE4: EE050002 00010028 004B0000
	global_load_b32 v41, v0, s[2:3] offset:2688 scale_offset   // 00000000EBF0: EE050002 00010029 000A8000
	global_load_b32 v42, v0, s[2:3] offset:20096 scale_offset  // 00000000EBFC: EE050002 0001002A 004E8000
	global_load_b32 v43, v0, s[2:3] offset:2816 scale_offset   // 00000000EC08: EE050002 0001002B 000B0000
	global_load_b32 v44, v0, s[2:3] offset:20992 scale_offset  // 00000000EC14: EE050002 0001002C 00520000
	global_load_b32 v45, v0, s[2:3] offset:2944 scale_offset   // 00000000EC20: EE050002 0001002D 000B8000
	global_load_b32 v46, v0, s[2:3] offset:21888 scale_offset  // 00000000EC2C: EE050002 0001002E 00558000
	global_load_b32 v47, v0, s[2:3] offset:3200 scale_offset   // 00000000EC38: EE050002 0001002F 000C8000
	global_load_b32 v48, v0, s[2:3] offset:23680 scale_offset  // 00000000EC44: EE050002 00010030 005C8000
	global_load_b32 v49, v0, s[2:3] offset:22784 scale_offset  // 00000000EC50: EE050002 00010031 00590000
	global_load_b32 v50, v0, s[2:3] offset:3328 scale_offset   // 00000000EC5C: EE050002 00010032 000D0000
	global_load_b32 v51, v0, s[2:3] offset:24576 scale_offset  // 00000000EC68: EE050002 00010033 00600000
	global_load_b32 v52, v0, s[2:3] offset:3456 scale_offset   // 00000000EC74: EE050002 00010034 000D8000
	global_load_b32 v53, v0, s[2:3] offset:3584 scale_offset   // 00000000EC80: EE050002 00010035 000E0000
	global_load_b32 v54, v0, s[2:3] offset:25472 scale_offset  // 00000000EC8C: EE050002 00010036 00638000
	global_load_b32 v55, v0, s[2:3] offset:26368 scale_offset  // 00000000EC98: EE050002 00010037 00670000
	global_load_b32 v56, v0, s[2:3] offset:3712 scale_offset   // 00000000ECA4: EE050002 00010038 000E8000
	global_load_b32 v57, v0, s[2:3] offset:3840 scale_offset   // 00000000ECB0: EE050002 00010039 000F0000
	global_load_b32 v58, v0, s[2:3] offset:27264 scale_offset  // 00000000ECBC: EE050002 0001003A 006A8000
	global_load_b32 v59, v0, s[2:3] offset:28160 scale_offset  // 00000000ECC8: EE050002 0001003B 006E0000
	global_load_b32 v60, v0, s[2:3] offset:29056 scale_offset  // 00000000ECD4: EE050002 0001003C 00718000
	global_load_b32 v61, v0, s[2:3] offset:29952 scale_offset  // 00000000ECE0: EE050002 0001003D 00750000
	global_load_b32 v62, v0, s[2:3] offset:4096 scale_offset   // 00000000ECEC: EE050002 0001003E 00100000
	global_load_b32 v63, v0, s[2:3] offset:4224 scale_offset   // 00000000ECF8: EE050002 0001003F 00108000
	s_clause 0x3e                                              // 00000000ED04: BF85003E
	global_load_b32 v64, v0, s[2:3] offset:30848 scale_offset  // 00000000ED08: EE050002 00010040 00788000
	global_load_b32 v65, v0, s[2:3] offset:4352 scale_offset   // 00000000ED14: EE050002 00010041 00110000
	global_load_b32 v66, v0, s[2:3] offset:4480 scale_offset   // 00000000ED20: EE050002 00010042 00118000
	global_load_b32 v67, v0, s[2:3] offset:31744 scale_offset  // 00000000ED2C: EE050002 00010043 007C0000
	global_load_b32 v68, v0, s[2:3] offset:4608 scale_offset   // 00000000ED38: EE050002 00010044 00120000
	global_load_b32 v69, v0, s[2:3] offset:32640 scale_offset  // 00000000ED44: EE050002 00010045 007F8000
	global_load_b32 v70, v0, s[2:3] offset:4736 scale_offset   // 00000000ED50: EE050002 00010046 00128000
	global_load_b32 v71, v0, s[2:3] offset:33536 scale_offset  // 00000000ED5C: EE050002 00010047 00830000
	global_load_b32 v72, v0, s[2:3] offset:34432 scale_offset  // 00000000ED68: EE050002 00010048 00868000
	global_load_b32 v73, v0, s[2:3] offset:5120 scale_offset   // 00000000ED74: EE050002 00010049 00140000
	global_load_b32 v74, v0, s[2:3] offset:5248 scale_offset   // 00000000ED80: EE050002 0001004A 00148000
	global_load_b32 v75, v0, s[2:3] offset:5376 scale_offset   // 00000000ED8C: EE050002 0001004B 00150000
	global_load_b32 v76, v0, s[2:3] offset:5504 scale_offset   // 00000000ED98: EE050002 0001004C 00158000
	global_load_b32 v77, v0, s[2:3] offset:5632 scale_offset   // 00000000EDA4: EE050002 0001004D 00160000
	global_load_b32 v78, v0, s[2:3] offset:35328 scale_offset  // 00000000EDB0: EE050002 0001004E 008A0000
	global_load_b32 v79, v0, s[2:3] offset:10368 scale_offset  // 00000000EDBC: EE050002 0001004F 00288000
	global_load_b32 v80, v0, s[2:3] offset:10496 scale_offset  // 00000000EDC8: EE050002 00010050 00290000
	global_load_b32 v81, v0, s[2:3] offset:10624 scale_offset  // 00000000EDD4: EE050002 00010051 00298000
	global_load_b32 v82, v0, s[2:3] offset:10752 scale_offset  // 00000000EDE0: EE050002 00010052 002A0000
	global_load_b32 v83, v0, s[2:3] offset:10880 scale_offset  // 00000000EDEC: EE050002 00010053 002A8000
	global_load_b32 v84, v0, s[2:3] offset:11008 scale_offset  // 00000000EDF8: EE050002 00010054 002B0000
	global_load_b32 v85, v0, s[2:3] offset:4992 scale_offset   // 00000000EE04: EE050002 00010055 00138000
	global_load_b32 v86, v0, s[2:3] offset:36224 scale_offset  // 00000000EE10: EE050002 00010056 008D8000
	global_load_b32 v87, v0, s[2:3] offset:37120 scale_offset  // 00000000EE1C: EE050002 00010057 00910000
	global_load_b32 v88, v0, s[2:3] offset:17536 scale_offset  // 00000000EE28: EE050002 00010058 00448000
	global_load_b32 v89, v0, s[2:3] offset:17664 scale_offset  // 00000000EE34: EE050002 00010059 00450000
	global_load_b32 v90, v0, s[2:3] offset:17792 scale_offset  // 00000000EE40: EE050002 0001005A 00458000
	global_load_b32 v91, v0, s[2:3] offset:17920 scale_offset  // 00000000EE4C: EE050002 0001005B 00460000
	global_load_b32 v92, v0, s[2:3] offset:18048 scale_offset  // 00000000EE58: EE050002 0001005C 00468000
	global_load_b32 v93, v0, s[2:3] offset:18176 scale_offset  // 00000000EE64: EE050002 0001005D 00470000
	global_load_b32 v94, v0, s[2:3] offset:38016 scale_offset  // 00000000EE70: EE050002 0001005E 00948000
	global_load_b32 v95, v0, s[2:3] offset:38912 scale_offset  // 00000000EE7C: EE050002 0001005F 00980000
	global_load_b32 v96, v0, s[2:3] offset:24704 scale_offset  // 00000000EE88: EE050002 00010060 00608000
	global_load_b32 v97, v0, s[2:3] offset:24832 scale_offset  // 00000000EE94: EE050002 00010061 00610000
	global_load_b32 v98, v0, s[2:3] offset:24960 scale_offset  // 00000000EEA0: EE050002 00010062 00618000
	global_load_b32 v99, v0, s[2:3] offset:25088 scale_offset  // 00000000EEAC: EE050002 00010063 00620000
	global_load_b32 v100, v0, s[2:3] offset:25216 scale_offset // 00000000EEB8: EE050002 00010064 00628000
	global_load_b32 v101, v0, s[2:3] offset:25344 scale_offset // 00000000EEC4: EE050002 00010065 00630000
	global_load_b32 v102, v0, s[2:3] offset:39808 scale_offset // 00000000EED0: EE050002 00010066 009B8000
	global_load_b32 v103, v0, s[2:3] offset:31872 scale_offset // 00000000EEDC: EE050002 00010067 007C8000
	global_load_b32 v104, v0, s[2:3] offset:32000 scale_offset // 00000000EEE8: EE050002 00010068 007D0000
	global_load_b32 v105, v0, s[2:3] offset:32128 scale_offset // 00000000EEF4: EE050002 00010069 007D8000
	global_load_b32 v106, v0, s[2:3] offset:32256 scale_offset // 00000000EF00: EE050002 0001006A 007E0000
	global_load_b32 v107, v0, s[2:3] offset:32384 scale_offset // 00000000EF0C: EE050002 0001006B 007E8000
	global_load_b32 v108, v0, s[2:3] offset:32512 scale_offset // 00000000EF18: EE050002 0001006C 007F0000
	global_load_b32 v109, v0, s[2:3] offset:39040 scale_offset // 00000000EF24: EE050002 0001006D 00988000
	global_load_b32 v110, v0, s[2:3] offset:39168 scale_offset // 00000000EF30: EE050002 0001006E 00990000
	global_load_b32 v111, v0, s[2:3] offset:39296 scale_offset // 00000000EF3C: EE050002 0001006F 00998000
	global_load_b32 v112, v0, s[2:3] offset:39424 scale_offset // 00000000EF48: EE050002 00010070 009A0000
	global_load_b32 v113, v0, s[2:3] offset:39552 scale_offset // 00000000EF54: EE050002 00010071 009A8000
	global_load_b32 v114, v0, s[2:3] offset:39680 scale_offset // 00000000EF60: EE050002 00010072 009B0000
	global_load_b32 v115, v0, s[2:3] offset:5888 scale_offset  // 00000000EF6C: EE050002 00010073 00170000
	global_load_b32 v116, v0, s[2:3] offset:6016 scale_offset  // 00000000EF78: EE050002 00010074 00178000
	global_load_b32 v117, v0, s[2:3] offset:40704 scale_offset // 00000000EF84: EE050002 00010075 009F0000
	global_load_b32 v118, v0, s[2:3] offset:41600 scale_offset // 00000000EF90: EE050002 00010076 00A28000
	global_load_b32 v119, v0, s[2:3] offset:42496 scale_offset // 00000000EF9C: EE050002 00010077 00A60000
	global_load_b32 v120, v0, s[2:3] offset:6144 scale_offset  // 00000000EFA8: EE050002 00010078 00180000
	global_load_b32 v121, v0, s[2:3] offset:6272 scale_offset  // 00000000EFB4: EE050002 00010079 00188000
	global_load_b32 v122, v0, s[2:3] offset:6400 scale_offset  // 00000000EFC0: EE050002 0001007A 00190000
	global_load_b32 v123, v0, s[2:3] offset:6528 scale_offset  // 00000000EFCC: EE050002 0001007B 00198000
	global_load_b32 v124, v0, s[2:3] offset:6784 scale_offset  // 00000000EFD8: EE050002 0001007C 001A8000
	global_load_b32 v125, v0, s[2:3] offset:6912 scale_offset  // 00000000EFE4: EE050002 0001007D 001B0000
	global_load_b32 v126, v0, s[2:3] offset:7040 scale_offset  // 00000000EFF0: EE050002 0001007E 001B8000
	s_clause 0x21                                              // 00000000EFFC: BF850021
	global_load_b32 v127, v0, s[2:3] offset:7168 scale_offset  // 00000000F000: EE050002 0001007F 001C0000
	global_load_b32 v128, v0, s[2:3] offset:7296 scale_offset  // 00000000F00C: EE050002 00010080 001C8000
	global_load_b32 v129, v0, s[2:3] offset:7424 scale_offset  // 00000000F018: EE050002 00010081 001D0000
	global_load_b32 v130, v0, s[2:3] offset:7680 scale_offset  // 00000000F024: EE050002 00010082 001E0000
	global_load_b32 v131, v0, s[2:3] offset:7808 scale_offset  // 00000000F030: EE050002 00010083 001E8000
	global_load_b32 v132, v0, s[2:3] offset:7936 scale_offset  // 00000000F03C: EE050002 00010084 001F0000
	global_load_b32 v133, v0, s[2:3] offset:8064 scale_offset  // 00000000F048: EE050002 00010085 001F8000
	global_load_b32 v134, v0, s[2:3] offset:43392 scale_offset // 00000000F054: EE050002 00010086 00A98000
	global_load_b32 v135, v0, s[2:3] offset:44288 scale_offset // 00000000F060: EE050002 00010087 00AD0000
	global_load_b32 v136, v0, s[2:3] offset:8192 scale_offset  // 00000000F06C: EE050002 00010088 00200000
	global_load_b32 v137, v0, s[2:3] offset:8320 scale_offset  // 00000000F078: EE050002 00010089 00208000
	global_load_b32 v138, v0, s[2:3] offset:8576 scale_offset  // 00000000F084: EE050002 0001008A 00218000
	global_load_b32 v139, v0, s[2:3] offset:8704 scale_offset  // 00000000F090: EE050002 0001008B 00220000
	global_load_b32 v140, v0, s[2:3] offset:8832 scale_offset  // 00000000F09C: EE050002 0001008C 00228000
	global_load_b32 v141, v0, s[2:3] offset:8960 scale_offset  // 00000000F0A8: EE050002 0001008D 00230000
	global_load_b32 v142, v0, s[2:3] offset:9088 scale_offset  // 00000000F0B4: EE050002 0001008E 00238000
	global_load_b32 v143, v0, s[2:3] offset:45184 scale_offset // 00000000F0C0: EE050002 0001008F 00B08000
	global_load_b32 v144, v0, s[2:3] offset:46080 scale_offset // 00000000F0CC: EE050002 00010090 00B40000
	global_load_b32 v145, v0, s[2:3] offset:46208 scale_offset // 00000000F0D8: EE050002 00010091 00B48000
	global_load_b32 v146, v0, s[2:3] offset:46336 scale_offset // 00000000F0E4: EE050002 00010092 00B50000
	global_load_b32 v147, v0, s[2:3] offset:46464 scale_offset // 00000000F0F0: EE050002 00010093 00B58000
	global_load_b32 v148, v0, s[2:3] offset:46592 scale_offset // 00000000F0FC: EE050002 00010094 00B60000
	global_load_b32 v149, v0, s[2:3] offset:46720 scale_offset // 00000000F108: EE050002 00010095 00B68000
	global_load_b32 v150, v0, s[2:3] offset:46848 scale_offset // 00000000F114: EE050002 00010096 00B70000
	global_load_b32 v151, v0, s[2:3] offset:46976 scale_offset // 00000000F120: EE050002 00010097 00B78000
	global_load_b32 v152, v0, s[2:3] offset:47872 scale_offset // 00000000F12C: EE050002 00010098 00BB0000
	global_load_b32 v153, v0, s[2:3] offset:48768 scale_offset // 00000000F138: EE050002 00010099 00BE8000
	global_load_b32 v157, v0, s[2:3] offset:9216 scale_offset  // 00000000F144: EE050002 0001009D 00240000
	global_load_b32 v158, v0, s[2:3] offset:9472 scale_offset  // 00000000F150: EE050002 0001009E 00250000
	global_load_b32 v159, v0, s[2:3] offset:9600 scale_offset  // 00000000F15C: EE050002 0001009F 00258000
	global_load_b32 v160, v0, s[2:3] offset:9728 scale_offset  // 00000000F168: EE050002 000100A0 00260000
	global_load_b32 v161, v0, s[2:3] offset:9856 scale_offset  // 00000000F174: EE050002 000100A1 00268000
	global_load_b32 v162, v0, s[2:3] offset:9984 scale_offset  // 00000000F180: EE050002 000100A2 00270000
	global_load_b32 v163, v0, s[2:3] offset:10112 scale_offset // 00000000F18C: EE050002 000100A3 00278000
	s_wait_loadcnt 0x3e                                        // 00000000F198: BFC0003E
	v_mul_lo_u32 v2, 0x82, v2                                  // 00000000F19C: D72C0002 000204FF 00000082
	v_mul_lo_u32 v3, v3, 11                                    // 00000000F1A8: D72C0003 00011703
	v_dual_lshlrev_b32 v4, 2, v4 :: v_dual_lshlrev_b32 v154, 1, v1// 00000000F1B0: CF451082 00040081 9A000104
	v_mul_lo_u32 v5, v5, 18                                    // 00000000F1BC: D72C0005 00012505
	v_bfe_u32 v1, v1, 3, 28                                    // 00000000F1C4: D6100001 02710701
	v_lshl_add_u32 v7, v7, 1, v7                               // 00000000F1CC: D6460007 041D0307
	v_mul_lo_u32 v8, v8, 25                                    // 00000000F1D4: D72C0008 00013308
	v_xor_b32_e32 v155, v4, v6                                 // 00000000F1DC: 3B360D04
	v_lshl_add_u32 v9, v9, 2, v9                               // 00000000F1E0: D6460009 04250509
	v_mul_lo_u32 v11, v11, 6                                   // 00000000F1E8: D72C000B 00010D0B
	v_mul_lo_u32 v12, v12, 39                                  // 00000000F1F0: D72C000C 00014F0C
	v_lshrrev_b32_e32 v156, 1, v3                              // 00000000F1F8: 33380681
	v_mul_lo_u32 v13, v13, 46                                  // 00000000F1FC: D72C000D 00015D0D
	v_mul_lo_u32 v14, v14, 7                                   // 00000000F204: D72C000E 00010F0E
	v_dual_lshrrev_b32 v164, 2, v5 :: v_dual_lshlrev_b32 v10, 5, v10// 00000000F20C: CF551082 00050085 0A000AA4
	s_delay_alu instid0(VALU_DEP_4)                            // 00000000F218: BF870004
	v_xad_u32 v154, v156, v154, v155                           // 00000000F21C: D645009A 066F359C
	v_lshrrev_b32_e32 v170, 3, v8                              // 00000000F224: 33541083
	s_clause 0x6                                               // 00000000F228: BF850006
	global_load_b32 v155, v0, s[2:3] offset:11264 scale_offset // 00000000F22C: EE050002 0001009B 002C0000
	global_load_b32 v156, v0, s[2:3] offset:11392 scale_offset // 00000000F238: EE050002 0001009C 002C8000
	global_load_b32 v165, v0, s[2:3] offset:11520 scale_offset // 00000000F244: EE050002 000100A5 002D0000
	global_load_b32 v166, v0, s[2:3] offset:11648 scale_offset // 00000000F250: EE050002 000100A6 002D8000
	global_load_b32 v167, v0, s[2:3] offset:11776 scale_offset // 00000000F25C: EE050002 000100A7 002E0000
	global_load_b32 v168, v0, s[2:3] offset:11904 scale_offset // 00000000F268: EE050002 000100A8 002E8000
	global_load_b32 v169, v0, s[2:3] offset:12160 scale_offset // 00000000F274: EE050002 000100A9 002F8000
	v_mul_lo_u32 v15, v15, 53                                  // 00000000F280: D72C000F 00016B0F
	v_mul_lo_u32 v16, v16, 60                                  // 00000000F288: D72C0010 00017910
	v_xad_u32 v154, v164, v7, v154                             // 00000000F290: D645009A 066A0FA4
	v_lshrrev_b32_e32 v164, 4, v10                             // 00000000F298: 33481484
	v_mul_lo_u32 v18, 0x43, v18                                // 00000000F29C: D72C0012 000224FF 00000043
	v_lshlrev_b32_e32 v17, 3, v17                              // 00000000F2A8: 30222283
	v_mul_lo_u32 v20, v20, 10                                  // 00000000F2AC: D72C0014 00011514
	v_xad_u32 v4, v170, v4, v154                               // 00000000F2B4: D6450004 066A09AA
	s_clause 0x6                                               // 00000000F2BC: BF850006
	global_load_b32 v154, v0, s[2:3] offset:12288 scale_offset // 00000000F2C0: EE050002 0001009A 00300000
	global_load_b32 v170, v0, s[2:3] offset:12416 scale_offset // 00000000F2CC: EE050002 000100AA 00308000
	global_load_b32 v171, v0, s[2:3] offset:12544 scale_offset // 00000000F2D8: EE050002 000100AB 00310000
	global_load_b32 v172, v0, s[2:3] offset:12672 scale_offset // 00000000F2E4: EE050002 000100AC 00318000
	global_load_b32 v173, v0, s[2:3] offset:12800 scale_offset // 00000000F2F0: EE050002 000100AD 00320000
	global_load_b32 v174, v0, s[2:3] offset:13056 scale_offset // 00000000F2FC: EE050002 000100AE 00330000
	global_load_b32 v175, v0, s[2:3] offset:13184 scale_offset // 00000000F308: EE050002 000100AF 00338000
	v_mul_lo_u32 v25, 0x58, v25                                // 00000000F314: D72C0019 000232FF 00000058
	v_lshl_add_u32 v19, v19, 3, v19                            // 00000000F320: D6460013 044D0713
	s_clause 0x6                                               // 00000000F328: BF850006
	global_load_b32 v176, v0, s[2:3] offset:13312 scale_offset // 00000000F32C: EE050002 000100B0 00340000
	global_load_b32 v177, v0, s[2:3] offset:13440 scale_offset // 00000000F338: EE050002 000100B1 00348000
	global_load_b32 v178, v0, s[2:3] offset:13568 scale_offset // 00000000F344: EE050002 000100B2 00350000
	global_load_b32 v179, v0, s[2:3] offset:13696 scale_offset // 00000000F350: EE050002 000100B3 00358000
	global_load_b32 v180, v0, s[2:3] offset:13952 scale_offset // 00000000F35C: EE050002 000100B4 00368000
	global_load_b32 v181, v0, s[2:3] offset:14080 scale_offset // 00000000F368: EE050002 000100B5 00370000
	global_load_b32 v182, v0, s[2:3] offset:14208 scale_offset // 00000000F374: EE050002 000100B6 00378000
	v_xad_u32 v4, v164, v9, v4                                 // 00000000F380: D6450004 041213A4
	v_dual_lshrrev_b32 v164, 1, v13 :: v_dual_lshrrev_b32 v183, 2, v15// 00000000F388: CF555081 000D0082 B7000FA4
	v_lshrrev_b32_e32 v187, 3, v16                             // 00000000F394: 33762083
	v_mul_lo_u32 v21, 0x4a, v21                                // 00000000F398: D72C0015 00022AFF 0000004A
	s_delay_alu instid0(VALU_DEP_4)                            // 00000000F3A4: BF870004
	v_xad_u32 v4, v12, v11, v4                                 // 00000000F3A8: D6450004 0412170C
	v_mul_lo_u32 v22, 0x51, v22                                // 00000000F3B0: D72C0016 00022CFF 00000051
	v_mul_lo_u32 v23, v23, 12                                  // 00000000F3BC: D72C0017 00011917
	v_mul_lo_u32 v28, 0x66, v28                                // 00000000F3C4: D72C001C 000238FF 00000066
	v_mul_lo_u32 v24, v24, 13                                  // 00000000F3D0: D72C0018 00011B18
	v_xad_u32 v4, v164, v14, v4                                // 00000000F3D8: D6450004 04121DA4
	s_clause 0x3                                               // 00000000F3E0: BF850003
	global_load_b32 v164, v0, s[2:3] offset:14848 scale_offset // 00000000F3E4: EE050002 000100A4 003A0000
	global_load_b32 v184, v0, s[2:3] offset:14976 scale_offset // 00000000F3F0: EE050002 000100B8 003A8000
	global_load_b32 v185, v0, s[2:3] offset:15104 scale_offset // 00000000F3FC: EE050002 000100B9 003B0000
	global_load_b32 v186, v0, s[2:3] offset:15232 scale_offset // 00000000F408: EE050002 000100BA 003B8000
	v_mul_lo_u32 v26, 0x5f, v26                                // 00000000F414: D72C001A 000234FF 0000005F
	v_mul_lo_u32 v27, v27, 14                                  // 00000000F420: D72C001B 00011D1B
	v_mul_lo_u32 v29, v29, 15                                  // 00000000F428: D72C001D 00011F1D
	v_xad_u32 v4, v183, v17, v4                                // 00000000F430: D6450004 041223B7
	v_dual_lshrrev_b32 v183, 4, v18 :: v_dual_lshrrev_b32 v197, 2, v25// 00000000F438: CF555084 00120082 C50019B7
	v_mul_lo_u32 v30, 0x6d, v30                                // 00000000F444: D72C001E 00023CFF 0000006D
	v_mul_lo_u32 v31, 0x74, v31                                // 00000000F450: D72C001F 00023EFF 00000074
	s_delay_alu instid0(VALU_DEP_4)                            // 00000000F45C: BF870004
	v_xad_u32 v4, v187, v19, v4                                // 00000000F460: D6450004 041227BB
	s_clause 0x4                                               // 00000000F468: BF850004
	global_load_b32 v187, v0, s[2:3] offset:15744 scale_offset // 00000000F46C: EE050002 000100BB 003D8000
	global_load_b32 v188, v0, s[2:3] offset:15872 scale_offset // 00000000F478: EE050002 000100BC 003E0000
	global_load_b32 v189, v0, s[2:3] offset:16000 scale_offset // 00000000F484: EE050002 000100BD 003E8000
	global_load_b32 v190, v0, s[2:3] offset:16128 scale_offset // 00000000F490: EE050002 000100BE 003F0000
	global_load_b32 v191, v0, s[2:3] offset:16256 scale_offset // 00000000F49C: EE050002 000100BF 003F8000
	v_dual_lshlrev_b32 v32, 4, v32 :: v_dual_lshrrev_b32 v199, 3, v26// 00000000F4A8: CF455084 00200083 C7001A20
	v_mul_lo_u32 v33, 0x7b, v33                                // 00000000F4B4: D72C0021 000242FF 0000007B
	v_xad_u32 v4, v183, v20, v4                                // 00000000F4C0: D6450004 041229B7
	v_dual_lshrrev_b32 v183, 1, v22 :: v_dual_lshrrev_b32 v201, 4, v28// 00000000F4C8: CF555081 00160084 C9001CB7
	v_lshl_add_u32 v34, v34, 4, v34                            // 00000000F4D4: D6460022 04890922
	v_mul_lo_u32 v35, v35, 19                                  // 00000000F4DC: D72C0023 00012723
	s_delay_alu instid0(VALU_DEP_4)                            // 00000000F4E4: BF870004
	v_xad_u32 v3, v21, v3, v4                                  // 00000000F4E8: D6450003 04120715
	s_clause 0x5                                               // 00000000F4F0: BF850005
	global_load_b32 v4, v0, s[2:3] offset:16640 scale_offset   // 00000000F4F4: EE050002 00010004 00410000
	global_load_b32 v192, v0, s[2:3] offset:16768 scale_offset // 00000000F500: EE050002 000100C0 00418000
	global_load_b32 v193, v0, s[2:3] offset:16896 scale_offset // 00000000F50C: EE050002 000100C1 00420000
	global_load_b32 v194, v0, s[2:3] offset:17024 scale_offset // 00000000F518: EE050002 000100C2 00428000
	global_load_b32 v195, v0, s[2:3] offset:17152 scale_offset // 00000000F524: EE050002 000100C3 00430000
	global_load_b32 v196, v0, s[2:3] offset:17280 scale_offset // 00000000F530: EE050002 000100C4 00438000
	v_lshrrev_b32_e32 v207, 1, v31                             // 00000000F53C: 339E3E81
	v_mul_lo_u32 v36, 0x89, v36                                // 00000000F540: D72C0024 000248FF 00000089
	v_lshrrev_b32_e32 v213, 3, v2                              // 00000000F54C: 33AA0483
	v_xad_u32 v3, v183, v23, v3                                // 00000000F550: D6450003 040E2FB7
	s_clause 0x1                                               // 00000000F558: BF850001
	global_load_b32 v183, v0, s[2:3] offset:18432 scale_offset // 00000000F55C: EE050002 000100B7 00480000
	global_load_b32 v198, v0, s[2:3] offset:19328 scale_offset // 00000000F568: EE050002 000100C6 004B8000
	v_lshrrev_b32_e32 v208, 2, v33                             // 00000000F574: 33A04282
	v_mul_lo_u32 v37, v37, 20                                  // 00000000F578: D72C0025 00012925
	v_mul_lo_u32 v41, v41, 22                                  // 00000000F580: D72C0029 00012D29
	v_xad_u32 v3, v197, v24, v3                                // 00000000F588: D6450003 040E31C5
	s_clause 0x1                                               // 00000000F590: BF850001
	global_load_b32 v197, v0, s[2:3] offset:20224 scale_offset // 00000000F594: EE050002 000100C5 004F0000
	global_load_b32 v200, v0, s[2:3] offset:20352 scale_offset // 00000000F5A0: EE050002 000100C8 004F8000
	v_mul_lo_u32 v42, 0x9e, v42                                // 00000000F5AC: D72C002A 000254FF 0000009E
	v_mul_lo_u32 v43, v43, 23                                  // 00000000F5B8: D72C002B 00012F2B
	v_mul_lo_u32 v44, 0xa5, v44                                // 00000000F5C0: D72C002C 000258FF 000000A5
	v_xad_u32 v3, v199, v27, v3                                // 00000000F5CC: D6450003 040E37C7
	s_clause 0x2                                               // 00000000F5D4: BF850002
	global_load_b32 v199, v0, s[2:3] offset:21120 scale_offset // 00000000F5D8: EE050002 000100C7 00528000
	global_load_b32 v202, v0, s[2:3] offset:21248 scale_offset // 00000000F5E4: EE050002 000100CA 00530000
	global_load_b32 v203, v0, s[2:3] offset:21376 scale_offset // 00000000F5F0: EE050002 000100CB 00538000
	v_mul_lo_u32 v45, v45, 24                                  // 00000000F5FC: D72C002D 0001312D
	v_mul_lo_u32 v46, 0xac, v46                                // 00000000F604: D72C002E 00025CFF 000000AC
	v_mul_lo_u32 v47, v47, 26                                  // 00000000F610: D72C002F 0001352F
	v_xad_u32 v3, v201, v29, v3                                // 00000000F618: D6450003 040E3BC9
	s_clause 0x3                                               // 00000000F620: BF850003
	global_load_b32 v201, v0, s[2:3] offset:22016 scale_offset // 00000000F624: EE050002 000100C9 00560000
	global_load_b32 v204, v0, s[2:3] offset:22144 scale_offset // 00000000F630: EE050002 000100CC 00568000
	global_load_b32 v205, v0, s[2:3] offset:22272 scale_offset // 00000000F63C: EE050002 000100CD 00570000
	global_load_b32 v206, v0, s[2:3] offset:22400 scale_offset // 00000000F648: EE050002 000100CE 00578000
	v_mul_lo_u32 v48, 0xba, v48                                // 00000000F654: D72C0030 000260FF 000000BA
	v_mul_lo_u32 v49, 0xb3, v49                                // 00000000F660: D72C0031 000262FF 000000B3
	v_mul_lo_u32 v50, v50, 27                                  // 00000000F66C: D72C0032 00013732
	v_xad_u32 v3, v30, v32, v3                                 // 00000000F674: D6450003 040E411E
	v_lshrrev_b32_e32 v225, 3, v44                             // 00000000F67C: 33C25883
	v_mul_lo_u32 v51, 0xc1, v51                                // 00000000F680: D72C0033 000266FF 000000C1
	v_mul_lo_u32 v52, v52, 28                                  // 00000000F68C: D72C0034 00013934
	v_lshrrev_b32_e32 v229, 4, v46                             // 00000000F694: 33CA5C84
	v_xad_u32 v3, v207, v34, v3                                // 00000000F698: D6450003 040E45CF
	s_clause 0x4                                               // 00000000F6A0: BF850004
	global_load_b32 v207, v0, s[2:3] offset:22912 scale_offset // 00000000F6A4: EE050002 000100CF 00598000
	global_load_b32 v209, v0, s[2:3] offset:23040 scale_offset // 00000000F6B0: EE050002 000100D1 005A0000
	global_load_b32 v210, v0, s[2:3] offset:23168 scale_offset // 00000000F6BC: EE050002 000100D2 005A8000
	global_load_b32 v211, v0, s[2:3] offset:23296 scale_offset // 00000000F6C8: EE050002 000100D3 005B0000
	global_load_b32 v212, v0, s[2:3] offset:23424 scale_offset // 00000000F6D4: EE050002 000100D4 005B8000
	v_mul_lo_u32 v54, 0xc8, v54                                // 00000000F6E0: D72C0036 00026CFF 000000C8
	v_lshrrev_b32_e32 v232, 1, v48                             // 00000000F6EC: 33D06081
	v_mul_lo_u32 v53, v53, 29                                  // 00000000F6F0: D72C0035 00013B35
	v_xad_u32 v3, v208, v5, v3                                 // 00000000F6F8: D6450003 040E0BD0
	v_mul_lo_u32 v5, v38, 21                                   // 00000000F700: D72C0005 00012B26
	v_mul_lo_u32 v38, 0x90, v39                                // 00000000F708: D72C0026 00024EFF 00000090
	v_mul_lo_u32 v39, 0x97, v40                                // 00000000F714: D72C0027 000250FF 00000097
	v_lshrrev_b32_e32 v40, 4, v36                              // 00000000F720: 32504884
	v_xad_u32 v3, v213, v35, v3                                // 00000000F724: D6450003 040E47D5
	s_clause 0x5                                               // 00000000F72C: BF850005
	global_load_b32 v208, v0, s[2:3] offset:23808 scale_offset // 00000000F730: EE050002 000100D0 005D0000
	global_load_b32 v213, v0, s[2:3] offset:23936 scale_offset // 00000000F73C: EE050002 000100D5 005D8000
	global_load_b32 v214, v0, s[2:3] offset:24064 scale_offset // 00000000F748: EE050002 000100D6 005E0000
	global_load_b32 v215, v0, s[2:3] offset:24192 scale_offset // 00000000F754: EE050002 000100D7 005E8000
	global_load_b32 v216, v0, s[2:3] offset:24320 scale_offset // 00000000F760: EE050002 000100D8 005F0000
	global_load_b32 v217, v0, s[2:3] offset:24448 scale_offset // 00000000F76C: EE050002 000100D9 005F8000
	v_mul_lo_u32 v55, 0xcf, v55                                // 00000000F778: D72C0037 00026EFF 000000CF
	v_lshrrev_b32_e32 v233, 2, v51                             // 00000000F784: 33D26682
	v_mul_lo_u32 v56, v56, 30                                  // 00000000F788: D72C0038 00013D38
	v_xad_u32 v3, v40, v37, v3                                 // 00000000F790: D6450003 040E4B28
	v_lshrrev_b32_e32 v222, 2, v42                             // 00000000F798: 33BC5482
	s_clause 0x1                                               // 00000000F79C: BF850001
	global_load_b32 v40, v0, s[2:3] offset:25600 scale_offset  // 00000000F7A0: EE050002 00010028 00640000
	global_load_b32 v218, v0, s[2:3] offset:26496 scale_offset // 00000000F7AC: EE050002 000100DA 00678000
	v_dual_lshrrev_b32 v239, 3, v54 :: v_dual_lshrrev_b32 v219, 1, v39// 00000000F7B8: CF555083 00360081 DB0027EF
	v_xad_u32 v3, v38, v5, v3                                  // 00000000F7C4: D6450003 040E0B26
	s_clause 0x1                                               // 00000000F7CC: BF850001
	global_load_b32 v220, v0, s[2:3] offset:27392 scale_offset // 00000000F7D0: EE050002 000100DC 006B0000
	global_load_b32 v221, v0, s[2:3] offset:27520 scale_offset // 00000000F7DC: EE050002 000100DD 006B8000
	v_mul_lo_u32 v57, v57, 31                                  // 00000000F7E8: D72C0039 00013F39
	v_mul_lo_u32 v58, 0xd6, v58                                // 00000000F7F0: D72C003A 000274FF 000000D6
	v_mul_lo_u32 v59, 0xdd, v59                                // 00000000F7FC: D72C003B 000276FF 000000DD
	v_xad_u32 v3, v219, v41, v3                                // 00000000F808: D6450003 040E53DB
	s_clause 0x2                                               // 00000000F810: BF850002
	global_load_b32 v219, v0, s[2:3] offset:28288 scale_offset // 00000000F814: EE050002 000100DB 006E8000
	global_load_b32 v223, v0, s[2:3] offset:28416 scale_offset // 00000000F820: EE050002 000100DF 006F0000
	global_load_b32 v224, v0, s[2:3] offset:28544 scale_offset // 00000000F82C: EE050002 000100E0 006F8000
	v_mul_lo_u32 v60, 0xe4, v60                                // 00000000F838: D72C003C 000278FF 000000E4
	v_mul_lo_u32 v61, 0xeb, v61                                // 00000000F844: D72C003D 00027AFF 000000EB
	v_mul_lo_u32 v63, v63, 34                                  // 00000000F850: D72C003F 0001453F
	v_xad_u32 v3, v222, v43, v3                                // 00000000F858: D6450003 040E57DE
	s_clause 0x3                                               // 00000000F860: BF850003
	global_load_b32 v222, v0, s[2:3] offset:29184 scale_offset // 00000000F864: EE050002 000100DE 00720000
	global_load_b32 v226, v0, s[2:3] offset:29312 scale_offset // 00000000F870: EE050002 000100E2 00728000
	global_load_b32 v227, v0, s[2:3] offset:29440 scale_offset // 00000000F87C: EE050002 000100E3 00730000
	global_load_b32 v228, v0, s[2:3] offset:29568 scale_offset // 00000000F888: EE050002 000100E4 00738000
	v_mul_lo_u32 v64, 0xf2, v64                                // 00000000F894: D72C0040 000280FF 000000F2
	v_lshl_add_u32 v62, v62, 5, v62                            // 00000000F8A0: D646003E 04F90B3E
	v_mul_lo_u32 v65, v65, 35                                  // 00000000F8A8: D72C0041 00014741
	v_xad_u32 v3, v225, v45, v3                                // 00000000F8B0: D6450003 040E5BE1
	v_lshrrev_b32_e32 v245, 1, v59                             // 00000000F8B8: 33EA7681
	v_mul_lo_u32 v66, v66, 36                                  // 00000000F8BC: D72C0042 00014942
	v_dual_lshrrev_b32 v246, 2, v60 :: v_dual_lshrrev_b32 v249, 3, v61// 00000000F8C4: CF555082 003C0083 F9003DF6
	s_delay_alu instid0(VALU_DEP_4)                            // 00000000F8D0: BF870004
	v_xad_u32 v3, v229, v8, v3                                 // 00000000F8D4: D6450003 040E11E5
	s_clause 0x4                                               // 00000000F8DC: BF850004
	global_load_b32 v8, v0, s[2:3] offset:30080 scale_offset   // 00000000F8E0: EE050002 00010008 00758000
	global_load_b32 v225, v0, s[2:3] offset:30208 scale_offset // 00000000F8EC: EE050002 000100E1 00760000
	global_load_b32 v229, v0, s[2:3] offset:30336 scale_offset // 00000000F8F8: EE050002 000100E5 00768000
	global_load_b32 v230, v0, s[2:3] offset:30464 scale_offset // 00000000F904: EE050002 000100E6 00770000
	global_load_b32 v231, v0, s[2:3] offset:30592 scale_offset // 00000000F910: EE050002 000100E7 00778000
	v_mul_lo_u32 v67, 0xf9, v67                                // 00000000F91C: D72C0043 000286FF 000000F9
	v_mul_lo_u32 v68, v68, 37                                  // 00000000F928: D72C0044 00014B44
	v_mul_lo_u32 v71, 0x107, v71                               // 00000000F930: D72C0047 00028EFF 00000107
	v_xad_u32 v3, v49, v47, v3                                 // 00000000F93C: D6450003 040E5F31
	s_wait_loadcnt 0x3e                                        // 00000000F944: BFC0003E
	v_mul_lo_u32 v119, 0x14d, v119                             // 00000000F948: D72C0077 0002EEFF 0000014D
	v_lshlrev_b32_e32 v69, 8, v69                              // 00000000F954: 308A8A88
	v_mul_lo_u32 v70, v70, 38                                  // 00000000F958: D72C0046 00014D46
	v_mul_lo_u32 v72, 0x10e, v72                               // 00000000F960: D72C0048 000290FF 0000010E
	v_xad_u32 v3, v232, v50, v3                                // 00000000F96C: D6450003 040E65E8
	s_clause 0x5                                               // 00000000F974: BF850005
	global_load_b32 v232, v0, s[2:3] offset:30976 scale_offset // 00000000F978: EE050002 000100E8 00790000
	global_load_b32 v234, v0, s[2:3] offset:31104 scale_offset // 00000000F984: EE050002 000100EA 00798000
	global_load_b32 v235, v0, s[2:3] offset:31232 scale_offset // 00000000F990: EE050002 000100EB 007A0000
	global_load_b32 v236, v0, s[2:3] offset:31360 scale_offset // 00000000F99C: EE050002 000100EC 007A8000
	global_load_b32 v237, v0, s[2:3] offset:31488 scale_offset // 00000000F9A8: EE050002 000100ED 007B0000
	global_load_b32 v238, v0, s[2:3] offset:31616 scale_offset // 00000000F9B4: EE050002 000100EE 007B8000
	v_mul_lo_u32 v78, 0x115, v78                               // 00000000F9C0: D72C004E 00029CFF 00000115
	v_mul_lo_u32 v85, v85, 40                                  // 00000000F9CC: D72C0055 00015155
	v_mul_lo_u32 v87, 0x123, v87                               // 00000000F9D4: D72C0057 0002AEFF 00000123
	v_xad_u32 v3, v233, v52, v3                                // 00000000F9E0: D6450003 040E69E9
	v_lshrrev_b32_e32 v233, 4, v55                             // 00000000F9E8: 33D26E84
	s_set_vgpr_msb 64                                          // 00000000F9EC: BF860040
	v_lshrrev_b32_e32 v5 /*v261*/, 2, v71                      // 00000000F9F0: 320A8E82
	s_set_vgpr_msb 0                                           // 00000000F9F4: BF860000
	v_mul_lo_u32 v73, v73, 41                                  // 00000000F9F8: D72C0049 00015349
	v_mul_lo_u32 v86, 0x11c, v86                               // 00000000FA00: D72C0056 0002ACFF 0000011C
	v_xad_u32 v3, v239, v53, v3                                // 00000000FA0C: D6450003 040E6BEF
	s_clause 0x3                                               // 00000000FA14: BF850003
	global_load_b32 v239, v0, s[2:3] offset:32768 scale_offset // 00000000FA18: EE050002 000100EF 00800000
	global_load_b32 v240, v0, s[2:3] offset:33664 scale_offset // 00000000FA24: EE050002 000100F0 00838000
	global_load_b32 v241, v0, s[2:3] offset:34560 scale_offset // 00000000FA30: EE050002 000100F1 00870000
	global_load_b32 v242, v0, s[2:3] offset:34688 scale_offset // 00000000FA3C: EE050002 000100F2 00878000
	s_set_vgpr_msb 64                                          // 00000000FA48: BF860040
	v_lshrrev_b32_e32 v7 /*v263*/, 3, v72                      // 00000000FA4C: 320E9083
	s_set_vgpr_msb 0                                           // 00000000FA50: BF860000
	v_mul_lo_u32 v74, v74, 42                                  // 00000000FA54: D72C004A 0001554A
	v_mul_lo_u32 v94, 0x12a, v94                               // 00000000FA5C: D72C005E 0002BCFF 0000012A
	v_xad_u32 v3, v233, v56, v3                                // 00000000FA68: D6450003 040E71E9
	s_clause 0x2                                               // 00000000FA70: BF850002
	global_load_b32 v233, v0, s[2:3] offset:35456 scale_offset // 00000000FA74: EE050002 000100E9 008A8000
	global_load_b32 v243, v0, s[2:3] offset:35584 scale_offset // 00000000FA80: EE050002 000100F3 008B0000
	global_load_b32 v244, v0, s[2:3] offset:35712 scale_offset // 00000000FA8C: EE050002 000100F4 008B8000
	v_mul_lo_u32 v75, v75, 43                                  // 00000000FA98: D72C004B 0001574B
	v_mul_lo_u32 v95, 0x131, v95                               // 00000000FAA0: D72C005F 0002BEFF 00000131
	v_mul_lo_u32 v102, 0x138, v102                             // 00000000FAAC: D72C0066 0002CCFF 00000138
	v_xad_u32 v3, v58, v57, v3                                 // 00000000FAB8: D6450003 040E733A
	v_mul_lo_u32 v76, v76, 44                                  // 00000000FAC0: D72C004C 0001594C
	v_mul_lo_u32 v77, v77, 45                                  // 00000000FAC8: D72C004D 00015B4D
	v_mul_lo_u32 v117, 0x13f, v117                             // 00000000FAD0: D72C0075 0002EAFF 0000013F
	v_mul_lo_u32 v118, 0x146, v118                             // 00000000FADC: D72C0076 0002ECFF 00000146
	v_xad_u32 v3, v245, v10, v3                                // 00000000FAE8: D6450003 040E15F5
	s_clause 0x3                                               // 00000000FAF0: BF850003
	global_load_b32 v10, v0, s[2:3] offset:36352 scale_offset  // 00000000FAF4: EE050002 0001000A 008E0000
	global_load_b32 v245, v0, s[2:3] offset:36480 scale_offset // 00000000FB00: EE050002 000100F5 008E8000
	global_load_b32 v247, v0, s[2:3] offset:36608 scale_offset // 00000000FB0C: EE050002 000100F7 008F0000
	global_load_b32 v248, v0, s[2:3] offset:36736 scale_offset // 00000000FB18: EE050002 000100F8 008F8000
	s_set_vgpr_msb 64                                          // 00000000FB24: BF860040
	v_lshrrev_b32_e32 v12 /*v268*/, 2, v94                     // 00000000FB28: 3218BC82
	s_set_vgpr_msb 0                                           // 00000000FB2C: BF860000
	v_mul_lo_u32 v115, v115, 47                                // 00000000FB30: D72C0073 00015F73
	s_set_vgpr_msb 64                                          // 00000000FB38: BF860040
	v_lshrrev_b32_e32 v13 /*v269*/, 3, v95                     // 00000000FB3C: 321ABE83
	s_set_vgpr_msb 0                                           // 00000000FB40: BF860000
	v_xad_u32 v3, v246, v62, v3                                // 00000000FB44: D6450003 040E7DF6
	v_lshrrev_b32_e32 v246, 4, v64                             // 00000000FB4C: 33EC8084
	s_set_vgpr_msb 64                                          // 00000000FB50: BF860040
	v_lshrrev_b32_e32 v18 /*v274*/, 4, v102                    // 00000000FB54: 3224CC84
	s_set_vgpr_msb 0                                           // 00000000FB58: BF860000
	v_mul_lo_u32 v116, v116, 48                                // 00000000FB5C: D72C0074 00016174
	v_mul_lo_u32 v120, v120, 49                                // 00000000FB64: D72C0078 00016378
	v_xad_u32 v3, v249, v63, v3                                // 00000000FB6C: D6450003 040E7FF9
	s_clause 0xc                                               // 00000000FB74: BF85000C
	global_load_b32 v249, v0, s[2:3] offset:37248 scale_offset // 00000000FB78: EE050002 000100F9 00918000
	global_load_b32 v250, v0, s[2:3] offset:37376 scale_offset // 00000000FB84: EE050002 000100FA 00920000
	global_load_b32 v251, v0, s[2:3] offset:37504 scale_offset // 00000000FB90: EE050002 000100FB 00928000
	global_load_b32 v252, v0, s[2:3] offset:37632 scale_offset // 00000000FB9C: EE050002 000100FC 00930000
	global_load_b32 v253, v0, s[2:3] offset:37760 scale_offset // 00000000FBA8: EE050002 000100FD 00938000
	global_load_b32 v254, v0, s[2:3] offset:38144 scale_offset // 00000000FBB4: EE050002 000100FE 00950000
	global_load_b32 v255, v0, s[2:3] offset:38272 scale_offset // 00000000FBC0: EE050002 000100FF 00958000
	s_set_vgpr_msb 64                                          // 00000000FBCC: BF860040
	global_load_b32 v0 /*v256*/, v0, s[2:3] offset:38400 scale_offset// 00000000FBD0: EE050002 00010000 00960000
	global_load_b32 v1 /*v257*/, v0, s[2:3] offset:38528 scale_offset// 00000000FBDC: EE050002 00010001 00968000
	global_load_b32 v2 /*v258*/, v0, s[2:3] offset:38656 scale_offset// 00000000FBE8: EE050002 00010002 00970000
	global_load_b32 v3 /*v259*/, v0, s[2:3] offset:38784 scale_offset// 00000000FBF4: EE050002 00010003 00978000
	global_load_b32 v4 /*v260*/, v0, s[2:3] offset:39936 scale_offset// 00000000FC00: EE050002 00010004 009C0000
	v_lshrrev_b32_e32 v22 /*v278*/, 1, v118                    // 00000000FC0C: 322CEC81
	s_set_vgpr_msb 0                                           // 00000000FC10: BF860000
	v_mul_lo_u32 v121, v121, 50                                // 00000000FC14: D72C0079 00016579
	v_xad_u32 v3, v246, v65, v3                                // 00000000FC1C: D6450003 040E83F6
	v_lshrrev_b32_e32 v246, 1, v69                             // 00000000FC24: 33EC8A81
	v_mul_lo_u32 v122, v122, 51                                // 00000000FC28: D72C007A 0001677A
	v_mul_lo_u32 v151, 0x170, v151                             // 00000000FC30: D72C0097 00032EFF 00000170
	v_mul_lo_u32 v123, v123, 52                                // 00000000FC3C: D72C007B 0001697B
	v_xad_u32 v3, v67, v66, v3                                 // 00000000FC44: D6450003 040E8543
	v_mul_lo_u32 v152, 0x177, v152                             // 00000000FC4C: D72C0098 000330FF 00000177
	v_mul_lo_u32 v124, v124, 54                                // 00000000FC58: D72C007C 00016D7C
	v_mul_lo_u32 v153, 0x17e, v153                             // 00000000FC60: D72C0099 000332FF 0000017E
	v_mul_lo_u32 v125, v125, 55                                // 00000000FC6C: D72C007D 00016F7D
	v_xad_u32 v3, v246, v68, v3                                // 00000000FC74: D6450003 040E89F6
	s_clause 0x2                                               // 00000000FC7C: BF850002
	global_load_b32 v246, v0, s[2:3] offset:40832 scale_offset // 00000000FC80: EE050002 000100F6 009F8000
	s_set_vgpr_msb 64                                          // 00000000FC8C: BF860040
	global_load_b32 v6 /*v262*/, v0, s[2:3] offset:41728 scale_offset// 00000000FC90: EE050002 00010006 00A30000
	s_set_vgpr_msb 0                                           // 00000000FC9C: BF860000
	v_mul_lo_u32 v127, v127, 57                                // 00000000FCA0: D72C007F 0001737F
	v_dual_lshrrev_b32 v35, 2, v35 :: v_dual_lshrrev_b32 v62, 4, v62// 00000000FCA8: CF555082 00230084 3E003E23
	s_set_vgpr_msb 1                                           // 00000000FCB4: BF860001
	v_xad_u32 v3, v5 /*v261*/, v70, v3                         // 00000000FCB8: D6450003 040E8D05
	s_set_vgpr_msb 64                                          // 00000000FCC0: BF860040
	v_dual_lshrrev_b32 v5 /*v261*/, 4, v78 :: v_dual_lshrrev_b32 v8 /*v264*/, 1, v87// 00000000FCC4: CF555084 004E0081 08005705
	v_lshrrev_b32_e32 v31 /*v287*/, 2, v151                    // 00000000FCD0: 323F2E82
	s_set_vgpr_msb 1                                           // 00000000FCD4: BF860001
	v_lshrrev_b32_e32 v47, 3, v47                              // 00000000FCD8: 325E5E83
	v_xad_u32 v3, v7 /*v263*/, v12, v3                         // 00000000FCDC: D6450003 040E1907
	s_set_vgpr_msb 0                                           // 00000000FCE4: BF860000
	s_clause 0x2                                               // 00000000FCE8: BF850002
	global_load_b32 v12, v0, s[2:3] offset:41856 scale_offset  // 00000000FCEC: EE050002 0001000C 00A38000
	s_set_vgpr_msb 64                                          // 00000000FCF8: BF860040
	global_load_b32 v7 /*v263*/, v0, s[2:3] offset:42624 scale_offset// 00000000FCFC: EE050002 00010007 00A68000
	s_set_vgpr_msb 1                                           // 00000000FD08: BF860001
	v_mul_lo_u32 v79, 0x52, v79                                // 00000000FD0C: D72C004F 00029EFF 00000052
	v_mul_lo_u32 v142, 0x48, v142                              // 00000000FD18: D72C008E 00031CFF 00000048
	v_mul_lo_u32 v88, 0x8a, v88                                // 00000000FD24: D72C0058 0002B0FF 0000008A
	v_xad_u32 v3, v5 /*v261*/, v85, v3                         // 00000000FD30: D6450003 040EAB05
	s_set_vgpr_msb 64                                          // 00000000FD38: BF860040
	s_clause 0x3                                               // 00000000FD3C: BF850003
	global_load_b32 v5 /*v261*/, v0, s[2:3] offset:43520 scale_offset// 00000000FD40: EE050002 00010005 00AA0000
	global_load_b32 v9 /*v265*/, v0, s[2:3] offset:42752 scale_offset// 00000000FD4C: EE050002 00010009 00A70000
	global_load_b32 v10 /*v266*/, v0, s[2:3] offset:42880 scale_offset// 00000000FD58: EE050002 0001000A 00A78000
	global_load_b32 v11 /*v267*/, v0, s[2:3] offset:44416 scale_offset// 00000000FD64: EE050002 0001000B 00AD8000
	s_set_vgpr_msb 0                                           // 00000000FD70: BF860000
	v_mul_lo_u32 v160, 0x4d, v160                              // 00000000FD74: D72C00A0 000340FF 0000004D
	v_mul_lo_u32 v161, 0x4e, v161                              // 00000000FD80: D72C00A1 000342FF 0000004E
	v_xad_u32 v3, v86, v73, v3                                 // 00000000FD8C: D6450003 040E9356
	v_mul_lo_u32 v162, 0x4f, v162                              // 00000000FD94: D72C00A2 000344FF 0000004F
	v_mul_lo_u32 v163, 0x50, v163                              // 00000000FDA0: D72C00A3 000346FF 00000050
	v_mul_lo_u32 v96, 0xc2, v96                                // 00000000FDAC: D72C0060 0002C0FF 000000C2
	v_mul_lo_u32 v80, 0x53, v80                                // 00000000FDB8: D72C0050 0002A0FF 00000053
	s_set_vgpr_msb 1                                           // 00000000FDC4: BF860001
	v_xad_u32 v3, v8 /*v264*/, v74, v3                         // 00000000FDC8: D6450003 040E9508
	s_set_vgpr_msb 64                                          // 00000000FDD0: BF860040
	global_load_b32 v8 /*v264*/, v0, s[2:3] offset:45312 scale_offset// 00000000FDD4: EE050002 00010008 00B10000
	s_set_vgpr_msb 1                                           // 00000000FDE0: BF860001
	v_mul_lo_u32 v81, 0x54, v81                                // 00000000FDE4: D72C0051 0002A2FF 00000054
	v_mul_lo_u32 v82, 0x55, v82                                // 00000000FDF0: D72C0052 0002A4FF 00000055
	v_mul_lo_u32 v83, 0x56, v83                                // 00000000FDFC: D72C0053 0002A6FF 00000056
	v_xad_u32 v3, v12 /*v268*/, v75, v3                        // 00000000FE08: D6450003 040E970C
	s_set_vgpr_msb 64                                          // 00000000FE10: BF860040
	s_clause 0x4                                               // 00000000FE14: BF850004
	global_load_b32 v12 /*v268*/, v0, s[2:3] offset:43648 scale_offset// 00000000FE18: EE050002 0001000C 00AA8000
	global_load_b32 v14 /*v270*/, v0, s[2:3] offset:43776 scale_offset// 00000000FE24: EE050002 0001000E 00AB0000
	global_load_b32 v15 /*v271*/, v0, s[2:3] offset:43904 scale_offset// 00000000FE30: EE050002 0001000F 00AB8000
	global_load_b32 v16 /*v272*/, v0, s[2:3] offset:47104 scale_offset// 00000000FE3C: EE050002 00010010 00B80000
	global_load_b32 v17 /*v273*/, v0, s[2:3] offset:48000 scale_offset// 00000000FE48: EE050002 00010011 00BB8000
	s_set_vgpr_msb 1                                           // 00000000FE54: BF860001
	v_mul_lo_u32 v84, 0x57, v84                                // 00000000FE58: D72C0054 0002A8FF 00000057
	v_mul_lo_u32 v103, 0xfa, v103                              // 00000000FE64: D72C0067 0002CEFF 000000FA
	v_mul_lo_u32 v109, 0x132, v109                             // 00000000FE70: D72C006D 0002DAFF 00000132
	v_xad_u32 v3, v13 /*v269*/, v76, v3                        // 00000000FE7C: D6450003 040E990D
	v_mul_lo_u32 v145, 0x16a, v145                             // 00000000FE84: D72C0091 000322FF 0000016A
	v_mul_lo_u32 v146, 0x16b, v146                             // 00000000FE90: D72C0092 000324FF 0000016B
	v_dual_lshrrev_b32 v37, 2, v37 :: v_dual_lshrrev_b32 v50, 3, v50// 00000000FE9C: CF555082 00250083 32003225
	s_delay_alu instid0(VALU_DEP_4)                            // 00000000FEA8: BF870004
	v_xad_u32 v3, v18 /*v274*/, v77, v3                        // 00000000FEAC: D6450003 040E9B12
	s_set_vgpr_msb 64                                          // 00000000FEB4: BF860040
	s_clause 0x4                                               // 00000000FEB8: BF850004
	global_load_b32 v13 /*v269*/, v0, s[2:3] offset:44544 scale_offset// 00000000FEBC: EE050002 0001000D 00AE0000
	global_load_b32 v18 /*v274*/, v0, s[2:3] offset:44672 scale_offset// 00000000FEC8: EE050002 00010012 00AE8000
	global_load_b32 v19 /*v275*/, v0, s[2:3] offset:44800 scale_offset// 00000000FED4: EE050002 00010013 00AF0000
	global_load_b32 v20 /*v276*/, v0, s[2:3] offset:44928 scale_offset// 00000000FEE0: EE050002 00010014 00AF8000
	global_load_b32 v21 /*v277*/, v0, s[2:3] offset:48896 scale_offset// 00000000FEEC: EE050002 00010015 00BF0000
	s_set_vgpr_msb 0                                           // 00000000FEF8: BF860000
	v_lshrrev_b32_e32 v63, 4, v63                              // 00000000FEFC: 327E7E84
	v_mul_lo_u32 v89, 0x8b, v89                                // 00000000FF00: D72C0059 0002B2FF 0000008B
	v_mul_lo_u32 v97, 0xc3, v97                                // 00000000FF0C: D72C0061 0002C2FF 000000C3
	v_xad_u32 v3, v117, v13, v3                                // 00000000FF18: D6450003 040E1B75
	v_mul_lo_u32 v13, 0x154, v134                              // 00000000FF20: D72C000D 00030CFF 00000154
	v_mul_lo_u32 v134, 0x15b, v135                             // 00000000FF2C: D72C0086 00030EFF 0000015B
	v_lshrrev_b32_e32 v135, 2, v119                            // 00000000FF38: 330EEE82
	s_set_vgpr_msb 64                                          // 00000000FF3C: BF860040
	v_lshrrev_b32_e32 v50 /*v306*/, 1, v145                    // 00000000FF40: 32652281
	s_set_vgpr_msb 1                                           // 00000000FF44: BF860001
	v_xad_u32 v3, v22 /*v278*/, v115, v3                       // 00000000FF48: D6450003 040EE716
	s_set_vgpr_msb 64                                          // 00000000FF50: BF860040
	s_clause 0x4                                               // 00000000FF54: BF850004
	global_load_b32 v22 /*v278*/, v0, s[2:3] offset:45440 scale_offset// 00000000FF58: EE050002 00010016 00B18000
	global_load_b32 v23 /*v279*/, v0, s[2:3] offset:45568 scale_offset// 00000000FF64: EE050002 00010017 00B20000
	global_load_b32 v24 /*v280*/, v0, s[2:3] offset:45696 scale_offset// 00000000FF70: EE050002 00010018 00B28000
	global_load_b32 v25 /*v281*/, v0, s[2:3] offset:45824 scale_offset// 00000000FF7C: EE050002 00010019 00B30000
	global_load_b32 v26 /*v282*/, v0, s[2:3] offset:45952 scale_offset// 00000000FF88: EE050002 0001001A 00B38000
	s_set_vgpr_msb 0                                           // 00000000FF94: BF860000
	v_mul_lo_u32 v90, 0x8c, v90                                // 00000000FF98: D72C005A 0002B4FF 0000008C
	v_mul_lo_u32 v92, 0x8e, v92                                // 00000000FFA4: D72C005C 0002B8FF 0000008E
	v_mul_lo_u32 v93, 0x8f, v93                                // 00000000FFB0: D72C005D 0002BAFF 0000008F
	v_xad_u32 v3, v135, v116, v3                               // 00000000FFBC: D6450003 040EE987
	v_mul_lo_u32 v135, 0x162, v143                             // 00000000FFC4: D72C0087 00031EFF 00000162
	s_set_vgpr_msb 64                                          // 00000000FFD0: BF860040
	v_lshrrev_b32_e32 v27 /*v283*/, 3, v13                     // 00000000FFD4: 32361A83
	s_set_vgpr_msb 1                                           // 00000000FFD8: BF860001
	v_mul_lo_u32 v143, 0x169, v144                             // 00000000FFDC: D72C008F 000320FF 00000169
	v_lshrrev_b32_e32 v144, 4, v134                            // 00000000FFE8: 33210C84
	v_mul_lo_u32 v104, 0xfb, v104                              // 00000000FFEC: D72C0068 0002D0FF 000000FB
	v_mul_lo_u32 v110, 0x133, v110                             // 00000000FFF8: D72C006E 0002DCFF 00000133
	v_xad_u32 v3, v27 /*v283*/, v120, v3                       // 000000010004: D6450003 040EF11B
	s_set_vgpr_msb 64                                          // 00000001000C: BF860040
	global_load_b32 v27 /*v283*/, v0, s[2:3] offset:14336 scale_offset// 000000010010: EE050002 0001001B 00380000
	s_set_vgpr_msb 0                                           // 00000001001C: BF860000
	v_dual_lshrrev_b32 v27, 1, v27 :: v_dual_lshrrev_b32 v5, 2, v5// 000000010020: CF555081 001B0082 0500051B
	v_dual_lshrrev_b32 v52, 3, v52 :: v_dual_lshrrev_b32 v65, 4, v65// 00000001002C: CF555083 00340084 41004134
	v_xad_u32 v3, v144, v121, v3                               // 000000010038: D6450003 040EF390
	s_set_vgpr_msb 64                                          // 000000010040: BF860040
	v_lshrrev_b32_e32 v29 /*v285*/, 1, v143                    // 000000010044: 323B1E81
	s_set_vgpr_msb 0                                           // 000000010048: BF860000
	s_clause 0x3                                               // 00000001004C: BF850003
	global_load_b32 v144, v0, s[2:3] offset:14464 scale_offset // 000000010050: EE050002 00010090 00388000
	s_set_vgpr_msb 64                                          // 00000001005C: BF860040
	global_load_b32 v28 /*v284*/, v0, s[2:3] offset:14592 scale_offset// 000000010060: EE050002 0001001C 00390000
	global_load_b32 v30 /*v286*/, v0, s[2:3] offset:49024 scale_offset// 00000001006C: EE050002 0001001E 00BF8000
	s_set_vgpr_msb 0                                           // 000000010078: BF860000
	v_mul_lo_u32 v111, 0x134, v111                             // 00000001007C: D72C006F 0002DEFF 00000134
	v_xad_u32 v3, v135, v122, v3                               // 000000010088: D6450003 040EF587
	v_mul_lo_u32 v147, 0x16c, v147                             // 000000010090: D72C0093 000326FF 0000016C
	v_dual_lshrrev_b32 v23, 1, v23 :: v_dual_lshrrev_b32 v24, 1, v24// 00000001009C: CF555081 00170081 18001817
	s_set_vgpr_msb 64                                          // 0000000100A8: BF860040
	v_lshrrev_b32_e32 v46 /*v302*/, 3, v109                    // 0000000100AC: 325CDA83
	s_set_vgpr_msb 1                                           // 0000000100B0: BF860001
	v_xad_u32 v3, v29 /*v285*/, v123, v3                       // 0000000100B4: D6450003 040EF71D
	s_set_vgpr_msb 64                                          // 0000000100BC: BF860040
	v_lshrrev_b32_e32 v29 /*v285*/, 3, v152                    // 0000000100C0: 323B3083
	s_set_vgpr_msb 1                                           // 0000000100C4: BF860001
	v_dual_lshrrev_b32 v6, 4, v6 :: v_dual_lshrrev_b32 v7, 4, v7// 0000000100C8: CF555084 00060084 07000706
	v_xad_u32 v3, v31 /*v287*/, v15, v3                        // 0000000100D4: D6450003 040E1F1F
	s_set_vgpr_msb 0                                           // 0000000100DC: BF860000
	v_mul_lo_u32 v15, v126, 56                                 // 0000000100E0: D72C000F 0001717E
	v_lshrrev_b32_e32 v126, 4, v153                            // 0000000100E8: 32FD3284
	s_set_vgpr_msb 64                                          // 0000000100EC: BF860040
	v_lshrrev_b32_e32 v31 /*v287*/, 2, v96                     // 0000000100F0: 323EC082
	s_set_vgpr_msb 1                                           // 0000000100F4: BF860001
	v_xad_u32 v3, v29 /*v285*/, v124, v3                       // 0000000100F8: D6450003 040EF91D
	s_set_vgpr_msb 0                                           // 000000010100: BF860000
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 000000010104: BF8701B1
	v_xad_u32 v3, v126, v125, v3                               // 000000010108: D6450003 040EFB7E
	v_mul_lo_u32 v126, v128, 58                                // 000000010110: D72C007E 00017580
	v_mul_lo_u32 v128, v130, 61                                // 000000010118: D72C0080 00017B82
	v_xad_u32 v3, v9, v15, v3                                  // 000000010120: D6450003 040E1F09
	v_mul_lo_u32 v9, v129, 59                                  // 000000010128: D72C0009 00017781
	v_mul_lo_u32 v129, 0x4b, v158                              // 000000010130: D72C0081 00033CFF 0000004B
	v_lshrrev_b32_e32 v15, 2, v15                              // 00000001013C: 321E1E82
	s_delay_alu instid0(VALU_DEP_4)                            // 000000010140: BF870004
	v_xad_u32 v3, v23, v127, v3                                // 000000010144: D6450003 040EFF17
	global_load_b32 v23, v0, s[2:3] offset:15360 scale_offset  // 00000001014C: EE050002 00010017 003C0000
	v_xad_u32 v3, v35, v126, v3                                // 000000010158: D6450003 040EFD23
	global_load_b32 v35, v0, s[2:3] offset:15488 scale_offset  // 000000010160: EE050002 00010023 003C8000
	v_xad_u32 v3, v47, v9, v3                                  // 00000001016C: D6450003 040E132F
	v_mul_lo_u32 v47, v131, 62                                 // 000000010174: D72C002F 00017D83
	v_dual_lshrrev_b32 v131, 1, v79 :: v_dual_lshrrev_b32 v9, 2, v9// 00000001017C: CF555081 004F0082 09000983
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_3) | instid1(VALU_DEP_4)// 000000010188: BF870243
	v_xad_u32 v3, v62, v16, v3                                 // 00000001018C: D6450003 040E213E
	v_mul_lo_u32 v16, v132, 63                                 // 000000010194: D72C0010 00017F84
	v_dual_lshrrev_b32 v62, 1, v115 :: v_dual_lshrrev_b32 v115, 2, v124// 00000001019C: CF555081 00730082 73007C3E
	v_lshl_add_u32 v124, v136, 6, v136                         // 0000000101A8: D646007C 06210D88
	v_xad_u32 v3, v85, v128, v3                                // 0000000101B0: D6450003 040F0155
	v_lshrrev_b32_e32 v128, 3, v128                            // 0000000101B8: 33010083
	v_mul_lo_u32 v85, 0x44, v138                               // 0000000101BC: D72C0055 000314FF 00000044
	v_mul_lo_u32 v138, 0x46, v140                              // 0000000101C8: D72C008A 000318FF 00000046
	global_load_b32 v132, v0, s[2:3] offset:16384 scale_offset // 0000000101D4: EE050002 00010084 00400000
	v_xad_u32 v3, v62, v47, v3                                 // 0000000101E0: D6450003 040E5F3E
	v_lshlrev_b32_e32 v62, 6, v133                             // 0000000101E8: 307D0A86
	v_mul_lo_u32 v133, 0x45, v139                              // 0000000101EC: D72C0085 000316FF 00000045
	v_lshrrev_b32_e32 v47, 3, v47                              // 0000000101F8: 325E5E83
	s_delay_alu instid0(VALU_DEP_4) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 0000000101FC: BF8701B4
	v_xad_u32 v3, v115, v16, v3                                // 000000010200: D6450003 040E2173
	v_mul_lo_u32 v115, 0x42, v137                              // 000000010208: D72C0073 000312FF 00000042
	v_lshrrev_b32_e32 v16, 3, v16                              // 000000010214: 32202083
	v_xad_u32 v3, v128, v62, v3                                // 000000010218: D6450003 040E7D80
	v_mul_lo_u32 v128, 0x59, v155                              // 000000010220: D72C0080 000336FF 00000059
	v_lshrrev_b32_e32 v130, 4, v85                             // 00000001022C: 3304AA84
	v_mul_lo_u32 v155, 0x49, v157                              // 000000010230: D72C009B 00033AFF 00000049
	v_mul_lo_u32 v156, 0x5a, v156                              // 00000001023C: D72C009C 000338FF 0000005A
	v_mul_lo_u32 v165, 0x5b, v165                              // 000000010248: D72C00A5 00034AFF 0000005B
	v_mul_lo_u32 v166, 0x5c, v166                              // 000000010254: D72C00A6 00034CFF 0000005C
	v_mul_lo_u32 v167, 0x5d, v167                              // 000000010260: D72C00A7 00034EFF 0000005D
	v_mul_lo_u32 v168, 0x5e, v168                              // 00000001026C: D72C00A8 000350FF 0000005E
	v_lshrrev_b32_e32 v137, 2, v128                            // 000000010278: 33130082
	v_xad_u32 v3, v130, v124, v3                               // 00000001027C: D6450003 040EF982
	v_mul_lo_u32 v130, 0x60, v169                              // 000000010284: D72C0082 000352FF 00000060
	s_wait_loadcnt 0x3e                                        // 000000010290: BFC0003E
	v_mul_lo_u32 v136, 0x67, v174                              // 000000010294: D72C0088 00035CFF 00000067
	v_mul_lo_u32 v171, 0x63, v171                              // 0000000102A0: D72C00AB 000356FF 00000063
	v_mul_lo_u32 v172, 0x64, v172                              // 0000000102AC: D72C00AC 000358FF 00000064
	v_xad_u32 v3, v129, v115, v3                               // 0000000102B8: D6450003 040EE781
	v_mul_lo_u32 v173, 0x65, v173                              // 0000000102C0: D72C00AD 00035AFF 00000065
	v_mul_lo_u32 v175, 0x68, v175                              // 0000000102CC: D72C00AF 00035EFF 00000068
	v_mul_lo_u32 v178, 0x6b, v178                              // 0000000102D8: D72C00B2 000364FF 0000006B
	v_mul_lo_u32 v179, 0x6c, v179                              // 0000000102E4: D72C00B3 000366FF 0000006C
	v_xad_u32 v3, v131, v18, v3                                // 0000000102F0: D6450003 040E2583
	s_clause 0x1                                               // 0000000102F8: BF850001
	global_load_b32 v18, v0, s[2:3] offset:18560 scale_offset  // 0000000102FC: EE050002 00010012 00488000
	global_load_b32 v131, v0, s[2:3] offset:19456 scale_offset // 000000010308: EE050002 00010083 004C0000
	v_lshrrev_b32_e32 v139, 3, v130                            // 000000010314: 33170483
	v_mul_lo_u32 v181, 0x6f, v181                              // 000000010318: D72C00B5 00036AFF 0000006F
	v_xad_u32 v3, v137, v85, v3                                // 000000010324: D6450003 040EAB89
	v_mul_lo_u32 v85, 0x47, v141                               // 00000001032C: D72C0055 00031AFF 00000047
	v_mul_lo_u32 v137, 0x6e, v180                              // 000000010338: D72C0089 000368FF 0000006E
	v_mul_lo_u32 v140, 0x75, v164                              // 000000010344: D72C008C 000348FF 00000075
	v_lshrrev_b32_e32 v141, 4, v136                            // 000000010350: 331B1084
	v_xad_u32 v3, v139, v133, v3                               // 000000010354: D6450003 040F0B8B
	v_mul_lo_u32 v139, 0x7c, v187                              // 00000001035C: D72C008B 000376FF 0000007C
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000010368: BF870122
	v_xad_u32 v3, v141, v138, v3                               // 00000001036C: D6450003 040F158D
	v_lshrrev_b32_e32 v141, 1, v140                            // 000000010374: 331B1881
	v_xad_u32 v3, v137, v85, v3                                // 000000010378: D6450003 040EAB89
	v_mul_lo_u32 v4, 0x83, v4                                  // 000000010380: D72C0004 000208FF 00000083
	v_lshrrev_b32_e32 v157, 2, v139                            // 00000001038C: 333B1682
	s_delay_alu instid0(VALU_DEP_3)                            // 000000010390: BF870003
	v_xad_u32 v3, v141, v142, v3                               // 000000010394: D6450003 040F1D8D
	s_clause 0x4                                               // 00000001039C: BF850004
	global_load_b32 v141, v0, s[2:3] offset:18688 scale_offset // 0000000103A0: EE050002 0001008D 00490000
	global_load_b32 v158, v0, s[2:3] offset:18816 scale_offset // 0000000103AC: EE050002 0001009E 00498000
	global_load_b32 v164, v0, s[2:3] offset:18944 scale_offset // 0000000103B8: EE050002 000100A4 004A0000
	global_load_b32 v169, v0, s[2:3] offset:19072 scale_offset // 0000000103C4: EE050002 000100A9 004A8000
	global_load_b32 v174, v0, s[2:3] offset:25728 scale_offset // 0000000103D0: EE050002 000100AE 00648000
	v_xad_u32 v3, v157, v155, v3                               // 0000000103DC: D6450003 040F379D
	v_mul_lo_u32 v157, 0x4c, v159                              // 0000000103E4: D72C009D 00033EFF 0000004C
	v_mul_lo_u32 v159, 0x91, v183                              // 0000000103F0: D72C009F 00036EFF 00000091
	v_mul_lo_u32 v183, 0x98, v198                              // 0000000103FC: D72C00B7 00038CFF 00000098
	v_lshrrev_b32_e32 v180, 3, v4                              // 000000010408: 33680883
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_4) | instid1(VALU_DEP_4)// 00000001040C: BF870251
	v_xad_u32 v3, v180, v21, v3                                // 000000010410: D6450003 040E2BB4
	v_mul_lo_u32 v21, 0x9f, v197                               // 000000010418: D72C0015 00038AFF 0000009F
	v_lshrrev_b32_e32 v187, 4, v88                             // 000000010424: 3376B084
	v_mul_lo_u32 v180, 0xa6, v199                              // 000000010428: D72C00B4 00038EFF 000000A6
	v_mul_lo_u32 v197, 0xad, v201                              // 000000010434: D72C00C5 000392FF 000000AD
	v_lshrrev_b32_e32 v198, 2, v21                             // 000000010440: 338C2A82
	s_delay_alu instid0(VALU_DEP_4) | instskip(SKIP_4) | instid1(VALU_DEP_1)// 000000010444: BF8700D4
	v_xad_u32 v3, v187, v129, v3                               // 000000010448: D6450003 040F03BB
	v_lshrrev_b32_e32 v187, 1, v183                            // 000000010450: 33776E81
	v_mul_lo_u32 v199, 0xb4, v207                              // 000000010454: D72C00C7 00039EFF 000000B4
	global_load_b32 v129, v0, s[2:3] offset:26624 scale_offset // 000000010460: EE050002 00010081 00680000
	v_xad_u32 v3, v159, v157, v3                               // 00000001046C: D6450003 040F3B9F
	v_xad_u32 v3, v187, v160, v3                               // 000000010474: D6450003 040F41BB
	v_lshrrev_b32_e32 v187, 3, v180                            // 00000001047C: 33776883
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000010480: BF870122
	v_xad_u32 v3, v198, v161, v3                               // 000000010484: D6450003 040F43C6
	v_lshrrev_b32_e32 v198, 4, v197                            // 00000001048C: 338D8A84
	v_xad_u32 v3, v187, v162, v3                               // 000000010490: D6450003 040F45BB
	v_mul_lo_u32 v187, 0xbb, v208                              // 000000010498: D72C00BB 0003A0FF 000000BB
	v_mul_lo_u32 v40, 0xc9, v40                                // 0000000104A4: D72C0028 000250FF 000000C9
	v_mul_lo_u32 v218, 0xd0, v218                              // 0000000104B0: D72C00DA 0003B4FF 000000D0
	v_mul_lo_u32 v220, 0xd7, v220                              // 0000000104BC: D72C00DC 0003B8FF 000000D7
	v_xad_u32 v3, v198, v163, v3                               // 0000000104C8: D6450003 040F47C6
	s_clause 0x3                                               // 0000000104D0: BF850003
	global_load_b32 v198, v0, s[2:3] offset:25856 scale_offset // 0000000104D4: EE050002 000100C6 00650000
	global_load_b32 v201, v0, s[2:3] offset:25984 scale_offset // 0000000104E0: EE050002 000100C9 00658000
	global_load_b32 v207, v0, s[2:3] offset:26112 scale_offset // 0000000104EC: EE050002 000100CF 00660000
	global_load_b32 v208, v0, s[2:3] offset:26240 scale_offset // 0000000104F8: EE050002 000100D0 00668000
	v_mul_lo_u32 v219, 0xde, v219                              // 000000010504: D72C00DB 0003B6FF 000000DE
	v_xad_u32 v3, v199, v22, v3                                // 000000010510: D6450003 040E2DC7
	global_load_b32 v22, v0, s[2:3] offset:32896 scale_offset  // 000000010518: EE050002 00010016 00808000
	s_set_vgpr_msb 64                                          // 000000010524: BF860040
	v_lshrrev_b32_e32 v29 /*v285*/, 1, v187                    // 000000010528: 323B7681
	s_set_vgpr_msb 1                                           // 00000001052C: BF860001
	v_mul_lo_u32 v222, 0xe5, v222                              // 000000010530: D72C00DE 0003BCFF 000000E5
	s_delay_alu instid0(VALU_DEP_2)                            // 00000001053C: BF870002
	v_xad_u32 v3, v29 /*v285*/, v79, v3                        // 000000010540: D6450003 040E9F1D
	s_set_vgpr_msb 0                                           // 000000010548: BF860000
	global_load_b32 v79, v0, s[2:3] offset:33792 scale_offset  // 00000001054C: EE050002 0001004F 00840000
	s_set_vgpr_msb 64                                          // 000000010558: BF860040
	v_lshrrev_b32_e32 v29 /*v285*/, 3, v40                     // 00000001055C: 323A5083
	s_set_vgpr_msb 1                                           // 000000010560: BF860001
	v_mul_lo_u32 v8, 0xec, v8                                  // 000000010564: D72C0008 000210FF 000000EC
	v_xad_u32 v3, v31 /*v287*/, v80, v3                        // 000000010570: D6450003 040EA11F
	s_set_vgpr_msb 64                                          // 000000010578: BF860040
	v_lshrrev_b32_e32 v31 /*v287*/, 4, v218                    // 00000001057C: 323FB484
	s_set_vgpr_msb 1                                           // 000000010580: BF860001
	s_delay_alu instid0(VALU_DEP_2)                            // 000000010584: BF870002
	v_xad_u32 v3, v29 /*v285*/, v81, v3                        // 000000010588: D6450003 040EA31D
	s_set_vgpr_msb 64                                          // 000000010590: BF860040
	v_lshrrev_b32_e32 v29 /*v285*/, 1, v219                    // 000000010594: 323BB681
	s_wait_loadcnt 0x3e                                        // 000000010598: BFC0003E
	s_set_vgpr_msb 1                                           // 00000001059C: BF860001
	v_mul_lo_u32 v232, 0xf3, v232                              // 0000000105A0: D72C00E8 0003D0FF 000000F3
	v_xad_u32 v3, v31 /*v287*/, v82, v3                        // 0000000105AC: D6450003 040EA51F
	s_set_vgpr_msb 64                                          // 0000000105B4: BF860040
	v_lshrrev_b32_e32 v31 /*v287*/, 2, v222                    // 0000000105B8: 323FBC82
	s_set_vgpr_msb 0                                           // 0000000105BC: BF860000
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 0000000105C0: BF8700A2
	v_xad_u32 v3, v220, v83, v3                                // 0000000105C4: D6450003 040EA7DC
	s_set_vgpr_msb 1                                           // 0000000105CC: BF860001
	v_xad_u32 v3, v29 /*v285*/, v84, v3                        // 0000000105D0: D6450003 040EA91D
	s_set_vgpr_msb 0                                           // 0000000105D8: BF860000
	v_lshl_add_u32 v239, v239, 8, v239                         // 0000000105DC: D64600EF 07BD11EF
	s_set_vgpr_msb 64                                          // 0000000105E4: BF860040
	v_lshrrev_b32_e32 v35 /*v291*/, 3, v8                      // 0000000105E8: 32461083
	s_set_vgpr_msb 1                                           // 0000000105EC: BF860001
	v_mul_lo_u32 v241, 0x10f, v241                             // 0000000105F0: D72C00F1 0003E2FF 0000010F
	v_mul_lo_u32 v240, 0x108, v240                             // 0000000105FC: D72C00F0 0003E0FF 00000108
	v_xad_u32 v3, v31 /*v287*/, v25, v3                        // 000000010608: D6450003 040E331F
	s_set_vgpr_msb 64                                          // 000000010610: BF860040
	v_dual_lshrrev_b32 v31 /*v287*/, 4, v232 :: v_dual_lshrrev_b32 v36 /*v292*/, 1, v239// 000000010614: CF555084 00E80081 2400EF1F
	s_clause 0x5                                               // 000000010620: BF850005
	global_load_b32 v29 /*v285*/, v0, s[2:3] offset:33024 scale_offset// 000000010624: EE050002 0001001D 00810000
	global_load_b32 v32 /*v288*/, v0, s[2:3] offset:33152 scale_offset// 000000010630: EE050002 00010020 00818000
	global_load_b32 v33 /*v289*/, v0, s[2:3] offset:33280 scale_offset// 00000001063C: EE050002 00010021 00820000
	global_load_b32 v34 /*v290*/, v0, s[2:3] offset:33408 scale_offset// 000000010648: EE050002 00010022 00828000
	s_set_vgpr_msb 0                                           // 000000010654: BF860000
	global_load_b32 v25, v0, s[2:3] offset:19584 scale_offset  // 000000010658: EE050002 00010019 004C8000
	s_set_vgpr_msb 1                                           // 000000010664: BF860001
	v_xad_u32 v3, v35 /*v291*/, v128, v3                       // 000000010668: D6450003 040F0123
	s_set_vgpr_msb 0                                           // 000000010670: BF860000
	global_load_b32 v128, v0, s[2:3] offset:40064 scale_offset // 000000010674: EE050002 00010080 009C8000
	v_mul_lo_u32 v233, 0x116, v233                             // 000000010680: D72C00E9 0003D2FF 00000116
	s_set_vgpr_msb 1                                           // 00000001068C: BF860001
	v_xad_u32 v3, v31 /*v287*/, v156, v3                       // 000000010690: D6450003 040F391F
	s_set_vgpr_msb 64                                          // 000000010698: BF860040
	s_clause 0x2                                               // 00000001069C: BF850002
	global_load_b32 v31 /*v287*/, v0, s[2:3] offset:19712 scale_offset// 0000000106A0: EE050002 0001001F 004D0000
	global_load_b32 v35 /*v291*/, v0, s[2:3] offset:19840 scale_offset// 0000000106AC: EE050002 00010023 004D8000
	global_load_b32 v37 /*v293*/, v0, s[2:3] offset:40960 scale_offset// 0000000106B8: EE050002 00010025 00A00000
	v_lshrrev_b32_e32 v38 /*v294*/, 2, v240                    // 0000000106C4: 324DE082
	s_wait_loadcnt 0x3e                                        // 0000000106C8: BFC0003E
	s_set_vgpr_msb 0                                           // 0000000106CC: BF860000
	v_mul_lo_u32 v10, 0x11d, v10                               // 0000000106D0: D72C000A 000214FF 0000011D
	v_xad_u32 v3, v103, v165, v3                               // 0000000106DC: D6450003 040F4B67
	s_set_vgpr_msb 64                                          // 0000000106E4: BF860040
	v_lshrrev_b32_e32 v39 /*v295*/, 4, v233                    // 0000000106E8: 324FD284
	s_set_vgpr_msb 1                                           // 0000000106EC: BF860001
	v_mul_lo_u32 v249, 0x124, v249                             // 0000000106F0: D72C00F9 0003F2FF 00000124
	v_xad_u32 v3, v36 /*v292*/, v166, v3                       // 0000000106FC: D6450003 040F4D24
	s_set_vgpr_msb 64                                          // 000000010704: BF860040
	v_lshrrev_b32_e32 v36 /*v292*/, 3, v241                    // 000000010708: 3249E283
	s_wait_loadcnt 0x3c                                        // 00000001070C: BFC0003C
	s_set_vgpr_msb 0                                           // 000000010710: BF860000
	v_mul_lo_u32 v254, 0x12b, v254                             // 000000010714: D72C00FE 0003FCFF 0000012B
	s_wait_loadcnt 0x36                                        // 000000010720: BFC00036
	s_set_vgpr_msb 0x44                                        // 000000010724: BF860044
	v_mul_lo_u32 v4 /*v260*/, 0x139, v4 /*v260*/               // 000000010728: D72C0004 000208FF 00000139
	s_set_vgpr_msb 1                                           // 000000010734: BF860001
	v_xad_u32 v3, v38 /*v294*/, v167, v3                       // 000000010738: D6450003 040F4F26
	s_set_vgpr_msb 64                                          // 000000010740: BF860040
	global_load_b32 v38 /*v294*/, v0, s[2:3] offset:19968 scale_offset// 000000010744: EE050002 00010026 004E0000
	s_set_vgpr_msb 1                                           // 000000010750: BF860001
	v_xad_u32 v3, v36 /*v292*/, v168, v3                       // 000000010754: D6450003 040F5124
	s_set_vgpr_msb 64                                          // 00000001075C: BF860040
	s_clause 0x3                                               // 000000010760: BF850003
	global_load_b32 v36 /*v292*/, v0, s[2:3] offset:40192 scale_offset// 000000010764: EE050002 00010024 009D0000
	global_load_b32 v40 /*v296*/, v0, s[2:3] offset:40320 scale_offset// 000000010770: EE050002 00010028 009D8000
	global_load_b32 v41 /*v297*/, v0, s[2:3] offset:40448 scale_offset// 00000001077C: EE050002 00010029 009E0000
	global_load_b32 v42 /*v298*/, v0, s[2:3] offset:40576 scale_offset// 000000010788: EE050002 0001002A 009E8000
	v_lshrrev_b32_e32 v44 /*v300*/, 2, v254                    // 000000010794: 3259FC82
	s_set_vgpr_msb 1                                           // 000000010798: BF860001
	v_xad_u32 v3, v39 /*v295*/, v26, v3                        // 00000001079C: D6450003 040E3527
	v_mul_lo_u32 v26, 0x61, v154                               // 0000000107A4: D72C001A 000334FF 00000061
	v_mul_lo_u32 v154, 0x62, v170                              // 0000000107B0: D72C009A 000354FF 00000062
	v_lshrrev_b32_e32 v170, 1, v249                            // 0000000107BC: 3355F281
	s_wait_loadcnt 0x3a                                        // 0000000107C0: BFC0003A
	v_mul_lo_u32 v246, 0x140, v246                             // 0000000107C4: D72C00F6 0003ECFF 00000140
	s_set_vgpr_msb 0                                           // 0000000107D0: BF860000
	v_xad_u32 v3, v10, v130, v3                                // 0000000107D4: D6450003 040F050A
	s_clause 0x3                                               // 0000000107DC: BF850003
	global_load_b32 v130, v0, s[2:3] offset:20480 scale_offset // 0000000107E0: EE050002 00010082 00500000
	s_set_vgpr_msb 0x44                                        // 0000000107EC: BF860044
	global_load_b32 v39 /*v295*/, v0, s[2:3] offset:20608 scale_offset// 0000000107F0: EE050002 00010027 00508000
	global_load_b32 v43 /*v299*/, v0, s[2:3] offset:20736 scale_offset// 0000000107FC: EE050002 0001002B 00510000
	s_wait_loadcnt 0x3c                                        // 000000010808: BFC0003C
	v_mul_lo_u32 v6 /*v262*/, 0x147, v6 /*v262*/               // 00000001080C: D72C0006 00020CFF 00000147
	s_set_vgpr_msb 0                                           // 000000010818: BF860000
	v_xad_u32 v3, v170, v26, v3                                // 00000001081C: D6450003 040E35AA
	s_clause 0x2                                               // 000000010824: BF850002
	global_load_b32 v170, v0, s[2:3] offset:47232 scale_offset // 000000010828: EE050002 000100AA 00B88000
	s_set_vgpr_msb 0x44                                        // 000000010834: BF860044
	global_load_b32 v45 /*v301*/, v0, s[2:3] offset:48128 scale_offset// 000000010838: EE050002 0001002D 00BC0000
	s_wait_loadcnt 0x3c                                        // 000000010844: BFC0003C
	v_mul_lo_u32 v7 /*v263*/, 0x14e, v7 /*v263*/               // 000000010848: D72C0007 00020EFF 0000014E
	s_set_vgpr_msb 1                                           // 000000010854: BF860001
	v_lshrrev_b32_e32 v26, 3, v26                              // 000000010858: 32343483
	v_mul_lo_u32 v12, 0x148, v12                               // 00000001085C: D72C000C 000218FF 00000148
	v_xad_u32 v3, v44 /*v300*/, v154, v3                       // 000000010868: D6450003 040F352C
	s_set_vgpr_msb 0x44                                        // 000000010870: BF860044
	v_lshrrev_b32_e32 v44 /*v300*/, 4, v4 /*v260*/             // 000000010874: 32580884
	s_wait_loadcnt 0x3b                                        // 000000010878: BFC0003B
	v_mul_lo_u32 v5 /*v261*/, 0x155, v5 /*v261*/               // 00000001087C: D72C0005 00020AFF 00000155
	s_wait_loadcnt 0x38                                        // 000000010888: BFC00038
	v_mul_lo_u32 v11 /*v267*/, 0x15c, v11 /*v267*/             // 00000001088C: D72C000B 000216FF 0000015C
	s_set_vgpr_msb 1                                           // 000000010898: BF860001
	v_xad_u32 v3, v46 /*v302*/, v171, v3                       // 00000001089C: D6450003 040F572E
	s_set_vgpr_msb 0x44                                        // 0000000108A4: BF860044
	global_load_b32 v46 /*v302*/, v0, s[2:3] offset:20864 scale_offset// 0000000108A8: EE050002 0001002E 00518000
	v_lshrrev_b32_e32 v47 /*v303*/, 2, v7 /*v263*/             // 0000000108B4: 325E0E82
	s_set_vgpr_msb 1                                           // 0000000108B8: BF860001
	v_xad_u32 v3, v44 /*v300*/, v172, v3                       // 0000000108BC: D6450003 040F592C
	s_set_vgpr_msb 0x44                                        // 0000000108C4: BF860044
	v_lshrrev_b32_e32 v44 /*v300*/, 1, v6 /*v262*/             // 0000000108C8: 32580C81
	s_set_vgpr_msb 0                                           // 0000000108CC: BF860000
	s_delay_alu instid0(VALU_DEP_2)                            // 0000000108D0: BF870002
	v_xad_u32 v3, v246, v173, v3                               // 0000000108D4: D6450003 040F5BF6
	s_wait_loadcnt 0x34                                        // 0000000108DC: BFC00034
	s_set_vgpr_msb 0x44                                        // 0000000108E0: BF860044
	v_mul_lo_u32 v16 /*v272*/, 0x171, v16 /*v272*/             // 0000000108E4: D72C0010 000220FF 00000171
	s_wait_loadcnt 0x33                                        // 0000000108F0: BFC00033
	v_mul_lo_u32 v17 /*v273*/, 0x178, v17 /*v273*/             // 0000000108F4: D72C0011 000222FF 00000178
	s_set_vgpr_msb 1                                           // 000000010900: BF860001
	v_xad_u32 v3, v44 /*v300*/, v28, v3                        // 000000010904: D6450003 040E392C
	v_mul_lo_u32 v28, 0x69, v176                               // 00000001090C: D72C001C 000360FF 00000069
	s_set_vgpr_msb 4                                           // 000000010918: BF860004
	v_lshrrev_b32_e32 v176, 3, v5 /*v261*/                     // 00000001091C: 33600A83
	s_set_vgpr_msb 1                                           // 000000010920: BF860001
	v_xad_u32 v3, v47 /*v303*/, v136, v3                       // 000000010924: D6450003 040F112F
	v_mul_lo_u32 v136, 0x6a, v177                              // 00000001092C: D72C0088 000362FF 0000006A
	s_set_vgpr_msb 4                                           // 000000010938: BF860004
	v_mul_lo_u32 v177, 0x163, v8 /*v264*/                      // 00000001093C: D72C00B1 000210FF 00000163
	s_set_vgpr_msb 0x44                                        // 000000010948: BF860044
	v_lshrrev_b32_e32 v8 /*v264*/, 4, v11 /*v267*/             // 00000001094C: 32101684
	s_wait_loadcnt 0x2e                                        // 000000010950: BFC0002E
	v_mul_lo_u32 v21 /*v277*/, 0x17f, v21 /*v277*/             // 000000010954: D72C0015 00022AFF 0000017F
	s_set_vgpr_msb 0                                           // 000000010960: BF860000
	v_xad_u32 v3, v176, v175, v3                               // 000000010964: D6450003 040F5FB0
	s_clause 0x6                                               // 00000001096C: BF850006
	global_load_b32 v176, v0, s[2:3] offset:47360 scale_offset // 000000010970: EE050002 000100B0 00B90000
	s_set_vgpr_msb 0x44                                        // 00000001097C: BF860044
	global_load_b32 v44 /*v300*/, v0, s[2:3] offset:47488 scale_offset// 000000010980: EE050002 0001002C 00B98000
	global_load_b32 v47 /*v303*/, v0, s[2:3] offset:47616 scale_offset// 00000001098C: EE050002 0001002F 00BA0000
	global_load_b32 v48 /*v304*/, v0, s[2:3] offset:47744 scale_offset// 000000010998: EE050002 00010030 00BA8000
	global_load_b32 v49 /*v305*/, v0, s[2:3] offset:21504 scale_offset// 0000000109A4: EE050002 00010031 00540000
	global_load_b32 v51 /*v307*/, v0, s[2:3] offset:21760 scale_offset// 0000000109B0: EE050002 00010033 00550000
	v_lshrrev_b32_e32 v52 /*v308*/, 2, v16 /*v272*/            // 0000000109BC: 32682082
	s_set_vgpr_msb 1                                           // 0000000109C0: BF860001
	v_xad_u32 v3, v8 /*v264*/, v28, v3                         // 0000000109C4: D6450003 040E3908
	s_set_vgpr_msb 64                                          // 0000000109CC: BF860040
	global_load_b32 v8 /*v264*/, v0, s[2:3] offset:21632 scale_offset// 0000000109D0: EE050002 00010008 00548000
	s_set_vgpr_msb 0                                           // 0000000109DC: BF860000
	v_lshrrev_b32_e32 v28, 4, v28                              // 0000000109E0: 32383884
	v_xad_u32 v3, v177, v136, v3                               // 0000000109E4: D6450003 040F11B1
	s_set_vgpr_msb 1                                           // 0000000109EC: BF860001
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_3) | instid1(VALU_DEP_2)// 0000000109F0: BF870141
	v_xad_u32 v3, v50 /*v306*/, v178, v3                       // 0000000109F4: D6450003 040F6532
	s_set_vgpr_msb 0x44                                        // 0000000109FC: BF860044
	v_lshrrev_b32_e32 v50 /*v306*/, 3, v17 /*v273*/            // 000000010A00: 32642283
	s_set_vgpr_msb 1                                           // 000000010A04: BF860001
	v_xad_u32 v3, v52 /*v308*/, v179, v3                       // 000000010A08: D6450003 040F6734
	s_set_vgpr_msb 0x44                                        // 000000010A10: BF860044
	v_lshrrev_b32_e32 v52 /*v308*/, 4, v21 /*v277*/            // 000000010A14: 32682A84
	s_set_vgpr_msb 1                                           // 000000010A18: BF860001
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000010A1C: BF870122
	v_xad_u32 v3, v50 /*v306*/, v30, v3                        // 000000010A20: D6450003 040E3D32
	v_mul_lo_u32 v30, 0x70, v182                               // 000000010A28: D72C001E 00036CFF 00000070
	v_xad_u32 v3, v52 /*v308*/, v137, v3                       // 000000010A34: D6450003 040F1334
	s_wait_loadcnt 0x2f                                        // 000000010A3C: BFC0002F
	s_set_vgpr_msb 4                                           // 000000010A40: BF860004
	v_mul_lo_u32 v137, 0x71, v27 /*v283*/                      // 000000010A44: D72C0089 000236FF 00000071
	s_wait_loadcnt 0x2c                                        // 000000010A50: BFC0002C
	s_set_vgpr_msb 0x44                                        // 000000010A54: BF860044
	v_mul_lo_u32 v27 /*v283*/, 0x180, v30 /*v286*/             // 000000010A58: D72C001B 00023CFF 00000180
	s_set_vgpr_msb 0                                           // 000000010A64: BF860000
	v_xad_u32 v3, v11, v181, v3                                // 000000010A68: D6450003 040F6B0B
	v_mul_lo_u32 v11, 0x72, v144                               // 000000010A70: D72C000B 000320FF 00000072
	s_set_vgpr_msb 4                                           // 000000010A7C: BF860004
	v_mul_lo_u32 v144, 0x73, v28 /*v284*/                      // 000000010A80: D72C0090 000238FF 00000073
	s_set_vgpr_msb 0                                           // 000000010A8C: BF860000
	v_xad_u32 v3, v24, v30, v3                                 // 000000010A90: D6450003 040E3D18
	global_load_b32 v24, v0, s[2:3] offset:22528 scale_offset  // 000000010A98: EE050002 00010018 00580000
	v_xad_u32 v3, v37, v137, v3                                // 000000010AA4: D6450003 040F1325
	global_load_b32 v37, v0, s[2:3] offset:22656 scale_offset  // 000000010AAC: EE050002 00010025 00588000
	v_xad_u32 v3, v50, v11, v3                                 // 000000010AB8: D6450003 040E1732
	v_mul_lo_u32 v50, 0x76, v184                               // 000000010AC0: D72C0032 000370FF 00000076
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_3) | instid1(VALU_DEP_3)// 000000010ACC: BF8701C2
	v_xad_u32 v3, v63, v144, v3                                // 000000010AD0: D6450003 040F213F
	v_lshrrev_b32_e32 v63, 1, v116                             // 000000010AD8: 327EE881
	s_wait_loadcnt 0x2d                                        // 000000010ADC: BFC0002D
	v_mul_lo_u32 v23, 0x79, v23                                // 000000010AE0: D72C0017 00022EFF 00000079
	v_xad_u32 v3, v73, v31, v3                                 // 000000010AEC: D6450003 040E3F49
	v_mul_lo_u32 v31, 0x77, v185                               // 000000010AF4: D72C001F 000372FF 00000077
	v_lshrrev_b32_e32 v73, 2, v125                             // 000000010B00: 3292FA82
	v_lshrrev_b32_e32 v185, 2, v97                             // 000000010B04: 3372C282
	s_wait_loadcnt 0x2c                                        // 000000010B08: BFC0002C
	v_mul_lo_u32 v35, 0x7a, v35                                // 000000010B0C: D72C0023 000246FF 0000007A
	v_xad_u32 v3, v63, v140, v3                                // 000000010B18: D6450003 040F193F
	v_mul_lo_u32 v63, 0x78, v186                               // 000000010B20: D72C003F 000374FF 00000078
	v_mul_lo_u32 v140, 0xae, v204                              // 000000010B2C: D72C008C 000398FF 000000AE
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000010B38: BF870123
	v_xad_u32 v3, v73, v50, v3                                 // 000000010B3C: D6450003 040E6549
	v_dual_lshrrev_b32 v73, 4, v133 :: v_dual_lshrrev_b32 v50, 1, v50// 000000010B44: CF555084 00850081 32003249
	v_xad_u32 v3, v47, v31, v3                                 // 000000010B50: D6450003 040E3F2F
	global_load_b32 v47, v0, s[2:3] offset:23552 scale_offset  // 000000010B58: EE050002 0001002F 005C0000
	v_xad_u32 v3, v73, v63, v3                                 // 000000010B64: D6450003 040E7F49
	v_lshrrev_b32_e32 v73, 1, v80                              // 000000010B6C: 3292A081
	v_lshrrev_b32_e32 v80, 2, v156                             // 000000010B70: 32A13882
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000010B74: BF870123
	v_xad_u32 v3, v157, v23, v3                                // 000000010B78: D6450003 040E2F9D
	v_mul_lo_u32 v157, 0xb5, v209                              // 000000010B80: D72C009D 0003A2FF 000000B5
	v_xad_u32 v3, v73, v35, v3                                 // 000000010B8C: D6450003 040E4749
	v_mul_lo_u32 v73, 0x7d, v188                               // 000000010B94: D72C0049 000378FF 0000007D
	v_lshlrev_b32_e32 v116, 7, v191                            // 000000010BA0: 30E97E87
	s_delay_alu instid0(VALU_DEP_3)                            // 000000010BA4: BF870003
	v_xad_u32 v3, v80, v33, v3                                 // 000000010BA8: D6450003 040E4350
	v_mul_lo_u32 v33, 0x7e, v189                               // 000000010BB0: D72C0021 00037AFF 0000007E
	v_lshrrev_b32_e32 v80, 4, v175                             // 000000010BBC: 32A15E84
	v_mul_lo_u32 v175, 0xbc, v213                              // 000000010BC0: D72C00AF 0003AAFF 000000BC
	v_mul_lo_u32 v189, 0xf4, v234                              // 000000010BCC: D72C00BD 0003D4FF 000000F4
	v_xad_u32 v3, v26, v139, v3                                // 000000010BD8: D6450003 040F171A
	v_mul_lo_u32 v26, 0x7f, v190                               // 000000010BE0: D72C001A 00037CFF 0000007F
	v_mul_lo_u32 v139, 0x86, v194                              // 000000010BEC: D72C008B 000384FF 00000086
	v_lshrrev_b32_e32 v31, 1, v31                              // 000000010BF8: 323E3E81
	s_delay_alu instid0(VALU_DEP_4) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 000000010BFC: BF8701B4
	v_xad_u32 v3, v80, v73, v3                                 // 000000010C00: D6450003 040E9350
	v_mul_lo_u32 v80, 0x84, v192                               // 000000010C08: D72C0050 000380FF 00000084
	v_lshrrev_b32_e32 v73, 2, v73                              // 000000010C14: 32929282
	v_xad_u32 v3, v181, v33, v3                                // 000000010C18: D6450003 040E43B5
	v_dual_lshrrev_b32 v181, 4, v140 :: v_dual_lshrrev_b32 v33, 2, v33// 000000010C20: CF555084 008C0082 210021B5
	s_delay_alu instid0(VALU_DEP_2)                            // 000000010C2C: BF870002
	v_xad_u32 v3, v50, v26, v3                                 // 000000010C30: D6450003 040E3532
	s_wait_loadcnt 0x2c                                        // 000000010C38: BFC0002C
	v_lshl_add_u32 v50, v132, 7, v132                          // 000000010C3C: D6460032 06110F84
	v_lshrrev_b32_e32 v125, 3, v80                             // 000000010C44: 32FAA083
	s_wait_loadcnt 0x2b                                        // 000000010C48: BFC0002B
	v_mul_lo_u32 v18, 0x92, v18                                // 000000010C4C: D72C0012 000224FF 00000092
	v_mul_lo_u32 v132, 0xa0, v200                              // 000000010C58: D72C0084 000390FF 000000A0
	v_xad_u32 v3, v73, v116, v3                                // 000000010C64: D6450003 040EE949
	s_wait_loadcnt 0x2a                                        // 000000010C6C: BFC0002A
	v_mul_lo_u32 v73, 0x99, v131                               // 000000010C70: D72C0049 000306FF 00000099
	v_dual_lshrrev_b32 v131, 4, v89 :: v_dual_lshrrev_b32 v26, 2, v26// 000000010C7C: CF555084 00590082 1A001A83
	s_delay_alu instid0(VALU_DEP_3)                            // 000000010C88: BF870003
	v_xad_u32 v3, v125, v50, v3                                // 000000010C8C: D6450003 040E657D
	global_load_b32 v125, v0, s[2:3] offset:26752 scale_offset // 000000010C94: EE050002 0001007D 00688000
	v_xad_u32 v2, v131, v2, v3                                 // 000000010CA0: D6450002 040E0583
	v_mul_lo_u32 v3, 0x85, v193                                // 000000010CA8: D72C0003 000382FF 00000085
	v_mul_lo_u32 v131, 0xa7, v202                              // 000000010CB4: D72C0083 000394FF 000000A7
	v_dual_lshrrev_b32 v133, 1, v73 :: v_dual_lshrrev_b32 v156, 2, v132// 000000010CC0: CF555081 00490082 9C008485
	s_delay_alu instid0(VALU_DEP_4)                            // 000000010CCC: BF870004
	v_xad_u32 v2, v18, v4, v2                                  // 000000010CD0: D6450002 040A0912
	global_load_b32 v4, v0, s[2:3] offset:27648 scale_offset   // 000000010CD8: EE050002 00010004 006C0000
	v_xad_u32 v2, v133, v80, v2                                // 000000010CE4: D6450002 040AA185
	v_mul_lo_u32 v80, 0x87, v195                               // 000000010CEC: D72C0050 000386FF 00000087
	s_wait_loadcnt 0x2b                                        // 000000010CF8: BFC0002B
	v_mul_lo_u32 v141, 0x93, v141                              // 000000010CFC: D72C008D 00031AFF 00000093
	v_lshrrev_b32_e32 v133, 3, v131                            // 000000010D08: 330B0683
	s_wait_loadcnt 0x2a                                        // 000000010D0C: BFC0002A
	v_mul_lo_u32 v158, 0x94, v158                              // 000000010D10: D72C009E 00033CFF 00000094
	v_xad_u32 v2, v156, v3, v2                                 // 000000010D1C: D6450002 040A079C
	v_mul_lo_u32 v156, 0x88, v196                              // 000000010D24: D72C009C 000388FF 00000088
	s_wait_loadcnt 0x28                                        // 000000010D30: BFC00028
	v_mul_lo_u32 v169, 0x96, v169                              // 000000010D34: D72C00A9 000352FF 00000096
	v_mul_lo_u32 v195, 0x125, v250                             // 000000010D40: D72C00C3 0003F4FF 00000125
	v_lshrrev_b32_e32 v3, 3, v3                                // 000000010D4C: 32060683
	v_xad_u32 v2, v133, v139, v2                               // 000000010D50: D6450002 040B1785
	s_wait_loadcnt 0x27                                        // 000000010D58: BFC00027
	v_mul_lo_u32 v133, 0xca, v174                              // 000000010D5C: D72C0085 00035CFF 000000CA
	v_lshrrev_b32_e32 v174, 1, v175                            // 000000010D68: 335D5E81
	s_delay_alu instid0(VALU_DEP_3)                            // 000000010D6C: BF870003
	v_xad_u32 v2, v181, v80, v2                                // 000000010D70: D6450002 040AA1B5
	s_clause 0x2                                               // 000000010D78: BF850002
	global_load_b32 v181, v0, s[2:3] offset:26880 scale_offset // 000000010D7C: EE050002 000100B5 00690000
	global_load_b32 v182, v0, s[2:3] offset:27008 scale_offset // 000000010D88: EE050002 000100B6 00698000
	global_load_b32 v184, v0, s[2:3] offset:27136 scale_offset // 000000010D94: EE050002 000100B8 006A0000
	v_xad_u32 v2, v157, v156, v2                               // 000000010DA0: D6450002 040B399D
	s_delay_alu instid0(VALU_DEP_1)                            // 000000010DA8: BF870001
	v_xad_u32 v2, v174, v36, v2                                // 000000010DAC: D6450002 040A49AE
	s_clause 0x1                                               // 000000010DB4: BF850001
	global_load_b32 v36, v0, s[2:3] offset:33920 scale_offset  // 000000010DB8: EE050002 00010024 00848000
	global_load_b32 v174, v0, s[2:3] offset:34816 scale_offset // 000000010DC4: EE050002 000100AE 00880000
	v_xad_u32 v2, v185, v88, v2                                // 000000010DD0: D6450002 040AB1B9
	v_mul_lo_u32 v88, 0x8d, v91                                // 000000010DD8: D72C0058 0002B6FF 0000008D
	v_mul_lo_u32 v91, 0xd8, v221                               // 000000010DE4: D72C005B 0003BAFF 000000D8
	v_mul_lo_u32 v185, 0xdf, v223                              // 000000010DF0: D72C00B9 0003BEFF 000000DF
	s_wait_loadcnt 0x2b                                        // 000000010DFC: BFC0002B
	v_mul_lo_u32 v129, 0xd1, v129                              // 000000010E00: D72C0081 000302FF 000000D1
	s_wait_loadcnt 0x26                                        // 000000010E0C: BFC00026
	v_mul_lo_u32 v22, 0x102, v22                               // 000000010E10: D72C0016 00022CFF 00000102
	v_lshrrev_b32_e32 v186, 3, v133                            // 000000010E1C: 33750A83
	s_wait_loadcnt 0x25                                        // 000000010E20: BFC00025
	v_mul_lo_u32 v79, 0x109, v79                               // 000000010E24: D72C004F 00029EFF 00000109
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_3)// 000000010E30: BF870193
	v_dual_lshrrev_b32 v188, 4, v129 :: v_dual_lshrrev_b32 v193, 1, v22// 000000010E34: CF555084 00810081 C10016BC
	v_xad_u32 v2, v186, v89, v2                                // 000000010E40: D6450002 040AB3BA
	v_mul_lo_u32 v89, 0xe6, v226                               // 000000010E48: D72C0059 0003C4FF 000000E6
	v_mul_lo_u32 v186, 0xed, v225                              // 000000010E54: D72C00BA 0003C2FF 000000ED
	s_set_vgpr_msb 4                                           // 000000010E60: BF860004
	v_mul_lo_u32 v225, 0x14f, v9 /*v265*/                      // 000000010E64: D72C00E1 000212FF 0000014F
	s_set_vgpr_msb 0                                           // 000000010E70: BF860000
	v_dual_lshrrev_b32 v234, 1, v12 :: v_dual_lshrrev_b32 v194, 2, v79// 000000010E74: CF555081 000C0082 C2004FEA
	v_xad_u32 v2, v188, v90, v2                                // 000000010E80: D6450002 040AB5BC
	v_lshrrev_b32_e32 v188, 1, v185                            // 000000010E88: 33797281
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000010E8C: BF870122
	v_xad_u32 v2, v91, v88, v2                                 // 000000010E90: D6450002 040AB15B
	v_lshrrev_b32_e32 v190, 2, v89                             // 000000010E98: 337CB282
	v_xad_u32 v2, v188, v92, v2                                // 000000010E9C: D6450002 040AB9BC
	v_lshrrev_b32_e32 v188, 3, v186                            // 000000010EA4: 33797483
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000010EA8: BF870122
	v_xad_u32 v2, v190, v93, v2                                // 000000010EAC: D6450002 040ABBBE
	v_lshrrev_b32_e32 v190, 4, v189                            // 000000010EB4: 337D7A84
	v_xad_u32 v2, v188, v38, v2                                // 000000010EB8: D6450002 040A4DBC
	s_clause 0x3                                               // 000000010EC0: BF850003
	global_load_b32 v38, v0, s[2:3] offset:34048 scale_offset  // 000000010EC4: EE050002 00010026 00850000
	global_load_b32 v188, v0, s[2:3] offset:34176 scale_offset // 000000010ED0: EE050002 000100BC 00858000
	global_load_b32 v191, v0, s[2:3] offset:34304 scale_offset // 000000010EDC: EE050002 000100BF 00860000
	global_load_b32 v192, v0, s[2:3] offset:41088 scale_offset // 000000010EE8: EE050002 000100C0 00A08000
	s_wait_loadcnt 0x24                                        // 000000010EF4: BFC00024
	v_mul_lo_u32 v25, 0x9a, v25                                // 000000010EF8: D72C0019 000232FF 0000009A
	s_wait_loadcnt 0x23                                        // 000000010F04: BFC00023
	v_mul_lo_u32 v128, 0x13a, v128                             // 000000010F08: D72C0080 000300FF 0000013A
	v_lshrrev_b32_e32 v221, 3, v110                            // 000000010F14: 33BADC83
	v_xad_u32 v2, v190, v159, v2                               // 000000010F18: D6450002 040B3FBE
	v_mul_lo_u32 v190, 0x110, v242                             // 000000010F20: D72C00BE 0003E4FF 00000110
	global_load_b32 v159, v0, s[2:3] offset:41984 scale_offset // 000000010F2C: EE050002 0001009F 00A40000
	s_wait_loadcnt 0x23                                        // 000000010F38: BFC00023
	s_set_vgpr_msb 4                                           // 000000010F3C: BF860004
	v_mul_lo_u32 v213, 0x9b, v31 /*v287*/                      // 000000010F40: D72C00D5 00023EFF 0000009B
	v_mul_lo_u32 v242, 0x15d, v13 /*v269*/                     // 000000010F4C: D72C00F2 00021AFF 0000015D
	s_set_vgpr_msb 0                                           // 000000010F58: BF860000
	v_xad_u32 v2, v104, v18, v2                                // 000000010F5C: D6450002 040A2568
	v_mul_lo_u32 v18, 0x95, v164                               // 000000010F64: D72C0012 000348FF 00000095
	v_mul_lo_u32 v164, 0x117, v243                             // 000000010F70: D72C00A4 0003E6FF 00000117
	v_dual_lshrrev_b32 v243, 2, v225 :: v_dual_lshrrev_b32 v223, 4, v128// 000000010F7C: CF555082 00E10084 DF0080F3
	s_delay_alu instid0(VALU_DEP_4)                            // 000000010F88: BF870004
	v_xad_u32 v2, v193, v141, v2                               // 000000010F8C: D6450002 040B1BC1
	s_set_vgpr_msb 64                                          // 000000010F94: BF860040
	v_lshrrev_b32_e32 v13 /*v269*/, 1, v146                    // 000000010F98: 321B2481
	s_set_vgpr_msb 0                                           // 000000010F9C: BF860000
	v_lshrrev_b32_e32 v193, 3, v190                            // 000000010FA0: 33837C83
	v_xad_u32 v2, v194, v158, v2                               // 000000010FA4: D6450002 040B3DC2
	v_mul_lo_u32 v194, 0x11e, v245                             // 000000010FAC: D72C00C2 0003EAFF 0000011E
	v_lshrrev_b32_e32 v196, 4, v164                            // 000000010FB8: 33894884
	s_wait_loadcnt 0x20                                        // 000000010FBC: BFC00020
	s_set_vgpr_msb 4                                           // 000000010FC0: BF860004
	v_mul_lo_u32 v226, 0x9d, v38 /*v294*/                      // 000000010FC4: D72C00E2 00024CFF 0000009D
	s_set_vgpr_msb 0                                           // 000000010FD0: BF860000
	v_xad_u32 v2, v193, v18, v2                                // 000000010FD4: D6450002 040A25C1
	v_mul_lo_u32 v193, 0x12c, v255                             // 000000010FDC: D72C00C1 0003FEFF 0000012C
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000010FE8: BF870122
	v_xad_u32 v2, v196, v169, v2                               // 000000010FEC: D6450002 040B53C4
	v_lshrrev_b32_e32 v196, 1, v195                            // 000000010FF4: 33898681
	v_xad_u32 v2, v194, v39, v2                                // 000000010FF8: D6450002 040A4FC2
	s_clause 0x2                                               // 000000011000: BF850002
	global_load_b32 v39, v0, s[2:3] offset:41216 scale_offset  // 000000011004: EE050002 00010027 00A10000
	global_load_b32 v200, v0, s[2:3] offset:41344 scale_offset // 000000011010: EE050002 000100C8 00A18000
	global_load_b32 v202, v0, s[2:3] offset:41472 scale_offset // 00000001101C: EE050002 000100CA 00A20000
	v_lshrrev_b32_e32 v204, 2, v193                            // 000000011028: 33998282
	s_wait_loadcnt 0x1d                                        // 00000001102C: BFC0001D
	s_set_vgpr_msb 4                                           // 000000011030: BF860004
	v_mul_lo_u32 v250, 0xa2, v39 /*v295*/                      // 000000011034: D72C00FA 00024EFF 000000A2
	s_wait_loadcnt 0x1c                                        // 000000011040: BFC0001C
	s_set_vgpr_msb 0x44                                        // 000000011044: BF860044
	v_mul_lo_u32 v9 /*v265*/, 0xa3, v43 /*v299*/               // 000000011048: D72C0009 000256FF 000000A3
	s_set_vgpr_msb 0                                           // 000000011054: BF860000
	v_xad_u32 v2, v196, v183, v2                               // 000000011058: D6450002 040B6FC4
	s_clause 0x2                                               // 000000011060: BF850002
	global_load_b32 v183, v0, s[2:3] offset:27776 scale_offset // 000000011064: EE050002 000100B7 006C8000
	global_load_b32 v196, v0, s[2:3] offset:27904 scale_offset // 000000011070: EE050002 000100C4 006D0000
	global_load_b32 v209, v0, s[2:3] offset:48256 scale_offset // 00000001107C: EE050002 000100D1 00BC8000
	s_wait_loadcnt 0x1e                                        // 000000011088: BFC0001E
	v_mul_lo_u32 v170, 0x172, v170                             // 00000001108C: D72C00AA 000354FF 00000172
	v_xad_u32 v2, v204, v73, v2                                // 000000011098: D6450002 040A93CC
	s_set_vgpr_msb 4                                           // 0000000110A0: BF860004
	v_mul_lo_u32 v73, 0x9c, v35 /*v291*/                       // 0000000110A4: D72C0049 000246FF 0000009C
	v_mul_lo_u32 v204, 0x141, v37 /*v293*/                     // 0000000110B0: D72C00CC 00024AFF 00000141
	s_set_vgpr_msb 0                                           // 0000000110BC: BF860000
	v_xad_u32 v2, v221, v25, v2                                // 0000000110C0: D6450002 040A33DD
	global_load_b32 v221, v0, s[2:3] offset:28032 scale_offset // 0000000110C8: EE050002 000100DD 006D8000
	v_xad_u32 v2, v223, v213, v2                               // 0000000110D4: D6450002 040BABDF
	s_set_vgpr_msb 4                                           // 0000000110DC: BF860004
	v_mul_lo_u32 v223, 0x156, v12 /*v268*/                     // 0000000110E0: D72C00DF 000218FF 00000156
	s_wait_loadcnt 0x1e                                        // 0000000110EC: BFC0001E
	s_set_vgpr_msb 0x44                                        // 0000000110F0: BF860044
	v_mul_lo_u32 v12 /*v268*/, 0x179, v45 /*v301*/             // 0000000110F4: D72C000C 00025AFF 00000179
	s_set_vgpr_msb 64                                          // 000000011100: BF860040
	v_lshrrev_b32_e32 v28 /*v284*/, 2, v170                    // 000000011104: 32395482
	s_set_vgpr_msb 0                                           // 000000011108: BF860000
	v_xad_u32 v2, v204, v73, v2                                // 00000001110C: D6450002 040A93CC
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000011114: BF870121
	v_xad_u32 v2, v234, v226, v2                               // 000000011118: D6450002 040BC5EA
	v_lshrrev_b32_e32 v234, 3, v223                            // 000000011120: 33D5BE83
	v_xad_u32 v2, v243, v42, v2                                // 000000011124: D6450002 040A55F3
	v_mul_lo_u32 v42, 0xa1, v130                               // 00000001112C: D72C002A 000304FF 000000A1
	s_set_vgpr_msb 4                                           // 000000011138: BF860004
	v_mul_lo_u32 v130, 0x164, v22 /*v278*/                     // 00000001113C: D72C0082 00022CFF 00000164
	s_set_vgpr_msb 0                                           // 000000011148: BF860000
	v_lshrrev_b32_e32 v243, 4, v242                            // 00000001114C: 33E7E484
	s_wait_loadcnt 0x1d                                        // 000000011150: BFC0001D
	s_set_vgpr_msb 0x44                                        // 000000011154: BF860044
	v_mul_lo_u32 v22 /*v278*/, 0xa4, v46 /*v302*/              // 000000011158: D72C0016 00025CFF 000000A4
	s_set_vgpr_msb 0                                           // 000000011164: BF860000
	v_xad_u32 v2, v234, v21, v2                                // 000000011168: D6450002 040A2BEA
	s_clause 0x2                                               // 000000011170: BF850002
	global_load_b32 v21, v0, s[2:3] offset:28672 scale_offset  // 000000011174: EE050002 00010015 00700000
	global_load_b32 v234, v0, s[2:3] offset:28800 scale_offset // 000000011180: EE050002 000100EA 00708000
	global_load_b32 v245, v0, s[2:3] offset:28928 scale_offset // 00000001118C: EE050002 000100F5 00710000
	v_xad_u32 v2, v243, v132, v2                               // 000000011198: D6450002 040B09F3
	s_clause 0x2                                               // 0000000111A0: BF850002
	global_load_b32 v132, v0, s[2:3] offset:48384 scale_offset // 0000000111A4: EE050002 00010084 00BD0000
	global_load_b32 v243, v0, s[2:3] offset:48512 scale_offset // 0000000111B0: EE050002 000100F3 00BD8000
	global_load_b32 v255, v0, s[2:3] offset:48640 scale_offset // 0000000111BC: EE050002 000100FF 00BE0000
	v_xad_u32 v2, v130, v42, v2                                // 0000000111C8: D6450002 040A5582
	s_set_vgpr_msb 1                                           // 0000000111D0: BF860001
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_3) | instid1(VALU_DEP_2)// 0000000111D4: BF870141
	v_xad_u32 v2, v13 /*v269*/, v250, v2                       // 0000000111D8: D6450002 040BF50D
	s_set_vgpr_msb 0x44                                        // 0000000111E0: BF860044
	v_lshrrev_b32_e32 v13 /*v269*/, 3, v12 /*v268*/            // 0000000111E4: 321A1883
	s_set_vgpr_msb 5                                           // 0000000111E8: BF860005
	v_xad_u32 v2, v28 /*v284*/, v9 /*v265*/, v2                // 0000000111EC: D6450002 040A131C
	s_set_vgpr_msb 0x44                                        // 0000000111F4: BF860044
	v_lshrrev_b32_e32 v28 /*v284*/, 4, v27 /*v283*/            // 0000000111F8: 32383684
	s_set_vgpr_msb 5                                           // 0000000111FC: BF860005
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000011200: BF8700A2
	v_xad_u32 v2, v13 /*v269*/, v22 /*v278*/, v2               // 000000011204: D6450002 040A2D0D
	s_set_vgpr_msb 1                                           // 00000001120C: BF860001
	v_xad_u32 v2, v28 /*v284*/, v44, v2                        // 000000011210: D6450002 040A591C
	v_mul_lo_u32 v44, 0xa8, v203                               // 000000011218: D72C002C 000396FF 000000A8
	s_set_vgpr_msb 0                                           // 000000011224: BF860000
	s_delay_alu instid0(VALU_DEP_2)                            // 000000011228: BF870002
	v_xad_u32 v2, v14, v180, v2                                // 00000001122C: D6450002 040B690E
	s_wait_loadcnt 0x1e                                        // 000000011234: BFC0001E
	s_set_vgpr_msb 4                                           // 000000011238: BF860004
	v_mul_lo_u32 v180, 0xa9, v49 /*v305*/                      // 00000001123C: D72C00B4 000262FF 000000A9
	global_load_b32 v14, v0, s[2:3] offset:29696 scale_offset  // 000000011248: EE050002 0001000E 00740000
	s_set_vgpr_msb 0                                           // 000000011254: BF860000
	v_xad_u32 v2, v27, v131, v2                                // 000000011258: D6450002 040B071B
	s_wait_loadcnt 0x1d                                        // 000000011260: BFC0001D
	s_set_vgpr_msb 4                                           // 000000011264: BF860004
	v_mul_lo_u32 v131, 0xaa, v8 /*v264*/                       // 000000011268: D72C0083 000210FF 000000AA
	global_load_b32 v27, v0, s[2:3] offset:29824 scale_offset  // 000000011274: EE050002 0001001B 00748000
	s_set_vgpr_msb 0                                           // 000000011280: BF860000
	v_xad_u32 v2, v5, v44, v2                                  // 000000011284: D6450002 040A5905
	s_set_vgpr_msb 4                                           // 00000001128C: BF860004
	v_mul_lo_u32 v5, 0xab, v51 /*v307*/                        // 000000011290: D72C0005 000266FF 000000AB
	s_wait_loadcnt 0x1d                                        // 00000001129C: BFC0001D
	s_set_vgpr_msb 0                                           // 0000000112A0: BF860000
	v_mul_lo_u32 v24, 0xb1, v24                                // 0000000112A4: D72C0018 000230FF 000000B1
	v_xad_u32 v2, v52, v180, v2                                // 0000000112B0: D6450002 040B6934
	v_lshrrev_b32_e32 v52, 1, v120                             // 0000000112B8: 3268F081
	s_wait_loadcnt 0x1c                                        // 0000000112BC: BFC0001C
	v_mul_lo_u32 v37, 0xb2, v37                                // 0000000112C0: D72C0025 00024AFF 000000B2
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 0000000112CC: BF870123
	v_xad_u32 v2, v65, v131, v2                                // 0000000112D0: D6450002 040B0741
	v_lshrrev_b32_e32 v65, 2, v165                             // 0000000112D8: 32834A82
	v_xad_u32 v2, v74, v5, v2                                  // 0000000112DC: D6450002 040A0B4A
	v_mul_lo_u32 v74, 0xee, v229                               // 0000000112E4: D72C004A 0003CAFF 000000EE
	v_lshrrev_b32_e32 v5, 3, v5                                // 0000000112F0: 320A0A83
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 0000000112F4: BF8701B3
	v_xad_u32 v2, v52, v46, v2                                 // 0000000112F8: D6450002 040A5D34
	v_mul_lo_u32 v46, 0xaf, v205                               // 000000011300: D72C002E 00039AFF 000000AF
	v_lshrrev_b32_e32 v52, 4, v138                             // 00000001130C: 32691484
	v_xad_u32 v2, v15, v197, v2                                // 000000011310: D6450002 040B8B0F
	v_mul_lo_u32 v15, 0xb0, v206                               // 000000011318: D72C000F 00039CFF 000000B0
	s_delay_alu instid0(VALU_DEP_2)                            // 000000011324: BF870002
	v_xad_u32 v2, v16, v140, v2                                // 000000011328: D6450002 040B1910
	global_load_b32 v16, v0, s[2:3] offset:30720 scale_offset  // 000000011330: EE050002 00010010 00780000
	s_set_vgpr_msb 4                                           // 00000001133C: BF860004
	v_mul_lo_u32 v140, 0x13b, v36 /*v292*/                     // 000000011340: D72C008C 000248FF 0000013B
	s_set_vgpr_msb 0                                           // 00000001134C: BF860000
	v_xad_u32 v2, v52, v46, v2                                 // 000000011350: D6450002 040A5D34
	v_lshrrev_b32_e32 v52, 1, v81                              // 000000011358: 3268A281
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000001135C: BF870212
	v_xad_u32 v2, v160, v15, v2                                // 000000011360: D6450002 040A1FA0
	v_dual_lshrrev_b32 v15, 4, v15 :: v_dual_lshrrev_b32 v160, 4, v140// 000000011368: CF555084 000F0084 A0008C0F
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000011374: BF870122
	v_xad_u32 v2, v52, v24, v2                                 // 000000011378: D6450002 040A3134
	v_dual_lshrrev_b32 v52, 3, v154 :: v_dual_lshrrev_b32 v154, 3, v111// 000000011380: CF555083 009A0083 9A006F34
	v_xad_u32 v2, v65, v37, v2                                 // 00000001138C: D6450002 040A4B41
	v_mul_lo_u32 v65, 0xc5, v99                                // 000000011394: D72C0041 0002C6FF 000000C5
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 0000000113A0: BF870122
	v_xad_u32 v2, v52, v49, v2                                 // 0000000113A4: D6450002 040A6334
	v_mul_lo_u32 v49, 0xb6, v210                               // 0000000113AC: D72C0031 0003A4FF 000000B6
	v_xad_u32 v2, v28, v199, v2                                // 0000000113B8: D6450002 040B8F1C
	v_mul_lo_u32 v28, 0xb7, v211                               // 0000000113C0: D72C001C 0003A6FF 000000B7
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 0000000113CC: BF870122
	v_xad_u32 v2, v30, v157, v2                                // 0000000113D0: D6450002 040B3B1E
	v_mul_lo_u32 v30, 0xb8, v212                               // 0000000113D8: D72C001E 0003A8FF 000000B8
	v_xad_u32 v2, v31, v49, v2                                 // 0000000113E4: D6450002 040A631F
	s_wait_loadcnt 0x1c                                        // 0000000113EC: BFC0001C
	v_mul_lo_u32 v31, 0xb9, v47                                // 0000000113F0: D72C001F 00025EFF 000000B9
	global_load_b32 v47, v0, s[2:3] offset:34944 scale_offset  // 0000000113FC: EE050002 0001002F 00888000
	v_xad_u32 v2, v33, v28, v2                                 // 000000011408: D6450002 040A3921
	v_lshrrev_b32_e32 v33, 4, v90                              // 000000011410: 3242B484
	v_mul_lo_u32 v90, 0xf5, v235                               // 000000011414: D72C005A 0003D6FF 000000F5
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 000000011420: BF8701B3
	v_xad_u32 v2, v3, v30, v2                                  // 000000011424: D6450002 040A3D03
	v_lshrrev_b32_e32 v3, 1, v25                               // 00000001142C: 32063281
	v_mul_lo_u32 v25, 0xbd, v214                               // 000000011430: D72C0019 0003ACFF 000000BD
	v_xad_u32 v2, v33, v31, v2                                 // 00000001143C: D6450002 040A3F21
	v_dual_lshrrev_b32 v33, 2, v42 :: v_dual_lshrrev_b32 v42, 3, v44// 000000011444: CF555082 002A0083 2A002C21
	v_lshrrev_b32_e32 v44, 4, v46                              // 000000011450: 32585C84
	v_mul_lo_u32 v46, 0xc0, v217                               // 000000011454: D72C002E 0003B2FF 000000C0
	s_delay_alu instid0(VALU_DEP_4) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 000000011460: BF870134
	v_xad_u32 v2, v141, v48, v2                                // 000000011464: D6450002 040A618D
	s_wait_loadcnt 0x1c                                        // 00000001146C: BFC0001C
	v_mul_lo_u32 v48, 0xd2, v125                               // 000000011470: D72C0030 0002FAFF 000000D2
	v_xad_u32 v2, v3, v187, v2                                 // 00000001147C: D6450002 040B7703
	v_mul_lo_u32 v3, 0xbe, v215                                // 000000011484: D72C0003 0003AEFF 000000BE
	s_wait_loadcnt 0x1b                                        // 000000011490: BFC0001B
	v_mul_lo_u32 v4, 0xd9, v4                                  // 000000011494: D72C0004 000208FF 000000D9
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 0000000114A0: BF870123
	v_xad_u32 v2, v33, v175, v2                                // 0000000114A4: D6450002 040B5F21
	v_mul_lo_u32 v33, 0xbf, v216                               // 0000000114AC: D72C0021 0003B0FF 000000BF
	v_xad_u32 v2, v42, v25, v2                                 // 0000000114B8: D6450002 040A332A
	v_mul_lo_u32 v42, 0xc4, v98                                // 0000000114C0: D72C002A 0002C4FF 000000C4
	v_dual_lshrrev_b32 v25, 1, v25 :: v_dual_lshrrev_b32 v98, 4, v90// 0000000114CC: CF555081 00190084 62005A19
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 0000000114D8: BF8701B3
	v_xad_u32 v2, v44, v3, v2                                  // 0000000114DC: D6450002 040A072C
	v_mul_lo_u32 v44, 0xcb, v198                               // 0000000114E4: D72C002C 00038CFF 000000CB
	v_lshrrev_b32_e32 v3, 1, v3                                // 0000000114F0: 32060681
	v_xad_u32 v2, v49, v33, v2                                 // 0000000114F4: D6450002 040A4331
	v_lshrrev_b32_e32 v49, 2, v42                              // 0000000114FC: 32625482
	s_delay_alu instid0(VALU_DEP_2)                            // 000000011500: BF870002
	v_xad_u32 v2, v25, v46, v2                                 // 000000011504: D6450002 040A5D19
	global_load_b32 v25, v0, s[2:3] offset:35840 scale_offset  // 00000001150C: EE050002 00010019 008C0000
	s_wait_loadcnt 0x18                                        // 000000011518: BFC00018
	v_mul_lo_u32 v36, 0x10a, v36                               // 00000001151C: D72C0024 000248FF 0000010A
	v_xad_u32 v2, v49, v51, v2                                 // 000000011528: D6450002 040A6731
	v_mul_lo_u32 v49, 0xe0, v224                               // 000000011530: D72C0031 0003C0FF 000000E0
	v_lshrrev_b32_e32 v52, 3, v44                              // 00000001153C: 32685883
	v_lshrrev_b32_e32 v51, 4, v48                              // 000000011540: 32666084
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_3)// 000000011544: BF870193
	v_dual_lshrrev_b32 v120, 2, v36 :: v_dual_lshrrev_b32 v81, 1, v49// 000000011548: CF555082 00240081 51003178
	v_xad_u32 v2, v52, v96, v2                                 // 000000011554: D6450002 040AC134
	v_mul_lo_u32 v52, 0xe7, v227                               // 00000001155C: D72C0034 0003C6FF 000000E7
	s_delay_alu instid0(VALU_DEP_2)                            // 000000011568: BF870002
	v_xad_u32 v2, v51, v97, v2                                 // 00000001156C: D6450002 040AC333
	v_mul_lo_u32 v51, 0xc6, v100                               // 000000011574: D72C0033 0002C8FF 000000C6
	s_set_vgpr_msb 4                                           // 000000011580: BF860004
	v_mul_lo_u32 v97, 0x103, v29 /*v285*/                      // 000000011584: D72C0061 00023AFF 00000103
	s_wait_loadcnt 0x17                                        // 000000011590: BFC00017
	s_set_vgpr_msb 0                                           // 000000011594: BF860000
	v_mul_lo_u32 v100, 0x111, v174                             // 000000011598: D72C0064 00035CFF 00000111
	s_set_vgpr_msb 4                                           // 0000000115A4: BF860004
	v_mul_lo_u32 v174, 0x15e, v18 /*v274*/                     // 0000000115A8: D72C00AE 000224FF 0000015E
	s_set_vgpr_msb 0                                           // 0000000115B4: BF860000
	v_xad_u32 v2, v4, v42, v2                                  // 0000000115B8: D6450002 040A5504
	v_mul_lo_u32 v42, 0xc7, v101                               // 0000000115C0: D72C002A 0002CAFF 000000C7
	v_lshrrev_b32_e32 v96, 2, v52                              // 0000000115CC: 32C06882
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 0000000115D0: BF870123
	v_xad_u32 v2, v81, v65, v2                                 // 0000000115D4: D6450002 040A8351
	v_dual_lshrrev_b32 v81, 3, v74 :: v_dual_lshrrev_b32 v101, 1, v97// 0000000115DC: CF555083 004A0081 65006151
	v_xad_u32 v2, v96, v51, v2                                 // 0000000115E8: D6450002 040A6760
	v_mul_lo_u32 v96, 0xfc, v105                               // 0000000115F0: D72C0060 0002D2FF 000000FC
	v_mul_lo_u32 v105, 0x118, v244                             // 0000000115FC: D72C0069 0003E8FF 00000118
	v_lshrrev_b32_e32 v125, 3, v100                            // 000000011608: 32FAC883
	s_delay_alu instid0(VALU_DEP_4)                            // 00000001160C: BF870004
	v_xad_u32 v2, v81, v42, v2                                 // 000000011610: D6450002 040A5551
	global_load_b32 v81, v0, s[2:3] offset:42112 scale_offset  // 000000011618: EE050002 00010051 00A48000
	v_xad_u32 v2, v98, v54, v2                                 // 000000011624: D6450002 040A6D62
	s_clause 0x2                                               // 00000001162C: BF850002
	global_load_b32 v54, v0, s[2:3] offset:35072 scale_offset  // 000000011630: EE050002 00010036 00890000
	global_load_b32 v98, v0, s[2:3] offset:35200 scale_offset  // 00000001163C: EE050002 00010062 00898000
	global_load_b32 v99, v0, s[2:3] offset:43008 scale_offset  // 000000011648: EE050002 00010063 00A80000
	v_lshrrev_b32_e32 v138, 4, v105                            // 000000011654: 3314D284
	v_xad_u32 v2, v96, v40, v2                                 // 000000011658: D6450002 040A5160
	v_mul_lo_u32 v40, 0xcc, v201                               // 000000011660: D72C0028 000392FF 000000CC
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 00000001166C: BF8701B2
	v_xad_u32 v2, v101, v133, v2                               // 000000011670: D6450002 040B0B65
	v_mul_lo_u32 v101, 0xcd, v207                              // 000000011678: D72C0065 00039EFF 000000CD
	v_mul_lo_u32 v133, 0x126, v251                             // 000000011684: D72C0085 0003F6FF 00000126
	v_xad_u32 v2, v120, v44, v2                                // 000000011690: D6450002 040A5978
	v_mul_lo_u32 v44, 0xce, v208                               // 000000011698: D72C002C 0003A0FF 000000CE
	v_mul_lo_u32 v120, 0x11f, v247                             // 0000000116A4: D72C0078 0003EEFF 0000011F
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_3) | instid1(VALU_DEP_2)// 0000000116B0: BF870143
	v_xad_u32 v2, v125, v40, v2                                // 0000000116B4: D6450002 040A517D
	s_set_vgpr_msb 4                                           // 0000000116BC: BF860004
	v_mul_lo_u32 v125, 0x12d, v0 /*v256*/                      // 0000000116C0: D72C007D 000200FF 0000012D
	s_set_vgpr_msb 0                                           // 0000000116CC: BF860000
	v_xad_u32 v2, v138, v101, v2                               // 0000000116D0: D6450002 040ACB8A
	v_lshrrev_b32_e32 v138, 1, v133                            // 0000000116D8: 33150A81
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_4)// 0000000116DC: BF870212
	v_xad_u32 v2, v120, v44, v2                                // 0000000116E0: D6450002 040A5978
	v_lshrrev_b32_e32 v141, 2, v125                            // 0000000116E8: 331AFA82
	s_wait_loadcnt 0x17                                        // 0000000116EC: BFC00017
	v_mul_lo_u32 v157, 0x142, v192                             // 0000000116F0: D72C009D 000380FF 00000142
	s_delay_alu instid0(VALU_DEP_3)                            // 0000000116FC: BF870003
	v_xad_u32 v2, v138, v55, v2                                // 000000011700: D6450002 040A6F8A
	s_clause 0x1                                               // 000000011708: BF850001
	global_load_b32 v55, v0, s[2:3] offset:42240 scale_offset  // 00000001170C: EE050002 00010037 00A50000
	global_load_b32 v138, v0, s[2:3] offset:42368 scale_offset // 000000011718: EE050002 0001008A 00A58000
	s_wait_loadcnt 0x18                                        // 000000011724: BFC00018
	v_mul_lo_u32 v159, 0x149, v159                             // 000000011728: D72C009F 00033EFF 00000149
	v_xad_u32 v2, v141, v218, v2                               // 000000011734: D6450002 040BB58D
	v_mul_lo_u32 v141, 0xd3, v181                              // 00000001173C: D72C008D 00036AFF 000000D3
	v_lshrrev_b32_e32 v181, 4, v174                            // 000000011748: 336B5C84
	s_delay_alu instid0(VALU_DEP_3)                            // 00000001174C: BF870003
	v_xad_u32 v2, v154, v129, v2                               // 000000011750: D6450002 040B039A
	s_set_vgpr_msb 4                                           // 000000011758: BF860004
	v_mul_lo_u32 v129, 0x150, v10 /*v266*/                     // 00000001175C: D72C0081 000214FF 00000150
	s_set_vgpr_msb 0                                           // 000000011768: BF860000
	v_mul_lo_u32 v154, 0xd4, v182                              // 00000001176C: D72C009A 00036CFF 000000D4
	v_xad_u32 v2, v160, v48, v2                                // 000000011778: D6450002 040A61A0
	v_mul_lo_u32 v48, 0xd5, v184                               // 000000011780: D72C0030 000370FF 000000D5
	s_set_vgpr_msb 4                                           // 00000001178C: BF860004
	v_mul_lo_u32 v160, 0x157, v14 /*v270*/                     // 000000011790: D72C00A0 00021CFF 00000157
	s_set_vgpr_msb 0                                           // 00000001179C: BF860000
	v_lshrrev_b32_e32 v165, 1, v159                            // 0000000117A0: 334B3E81
	v_xad_u32 v2, v157, v141, v2                               // 0000000117A4: D6450002 040B1B9D
	v_lshrrev_b32_e32 v175, 2, v129                            // 0000000117AC: 335F0282
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 0000000117B0: BF870122
	v_xad_u32 v2, v165, v154, v2                               // 0000000117B4: D6450002 040B35A5
	v_lshrrev_b32_e32 v165, 3, v160                            // 0000000117BC: 334B4083
	v_xad_u32 v2, v175, v48, v2                                // 0000000117C0: D6450002 040A61AF
	s_set_vgpr_msb 4                                           // 0000000117C8: BF860004
	v_mul_lo_u32 v175, 0x165, v23 /*v279*/                     // 0000000117CC: D72C00AF 00022EFF 00000165
	s_wait_loadcnt 0x17                                        // 0000000117D8: BFC00017
	s_set_vgpr_msb 0                                           // 0000000117DC: BF860000
	v_mul_lo_u32 v39, 0x143, v39                               // 0000000117E0: D72C0027 00024EFF 00000143
	v_xad_u32 v2, v165, v58, v2                                // 0000000117EC: D6450002 040A75A5
	v_mul_lo_u32 v58, 0x173, v176                              // 0000000117F4: D72C003A 000360FF 00000173
	s_wait_loadcnt 0x14                                        // 000000011800: BFC00014
	v_mul_lo_u32 v176, 0xda, v183                              // 000000011804: D72C00B0 00036EFF 000000DA
	v_lshrrev_b32_e32 v182, 1, v147                            // 000000011810: 336D2681
	s_wait_loadcnt 0x13                                        // 000000011814: BFC00013
	v_mul_lo_u32 v183, 0xdb, v196                              // 000000011818: D72C00B7 000388FF 000000DB
	v_xad_u32 v2, v181, v220, v2                               // 000000011824: D6450002 040BB9B5
	s_wait_loadcnt 0x12                                        // 00000001182C: BFC00012
	v_mul_lo_u32 v181, 0x17a, v209                             // 000000011830: D72C00B5 0003A2FF 0000017A
	global_load_b32 v165, v0, s[2:3] offset:35968 scale_offset // 00000001183C: EE050002 000100A5 008C8000
	v_xad_u32 v2, v175, v91, v2                                // 000000011848: D6450002 040AB7AF
	global_load_b32 v91, v0, s[2:3] offset:36096 scale_offset  // 000000011850: EE050002 0001005B 008D0000
	v_lshrrev_b32_e32 v184, 2, v58                             // 00000001185C: 33707482
	v_xad_u32 v2, v182, v4, v2                                 // 000000011860: D6450002 040A09B6
	s_wait_loadcnt 0x13                                        // 000000011868: BFC00013
	v_mul_lo_u32 v4, 0xdc, v221                                // 00000001186C: D72C0004 0003BAFF 000000DC
	v_lshrrev_b32_e32 v182, 3, v181                            // 000000011878: 336D6A83
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000001187C: BF870093
	v_xad_u32 v2, v184, v176, v2                               // 000000011880: D6450002 040B61B8
	v_xad_u32 v2, v182, v183, v2                               // 000000011888: D6450002 040B6FB6
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 000000011890: BF8701B1
	v_xad_u32 v2, v6, v4, v2                                   // 000000011894: D6450002 040A0906
	v_lshrrev_b32_e32 v6, 1, v29                               // 00000001189C: 320C3A81
	v_dual_lshrrev_b32 v29, 3, v53 :: v_dual_lshrrev_b32 v53, 4, v66// 0000000118A0: CF555083 00350084 3500421D
	v_xad_u32 v2, v17, v59, v2                                 // 0000000118AC: D6450002 040A7711
	v_lshrrev_b32_e32 v17, 2, v41                              // 0000000118B4: 32225282
	s_wait_loadcnt 0x12                                        // 0000000118B8: BFC00012
	v_mul_lo_u32 v21, 0xe1, v21                                // 0000000118BC: D72C0015 00022AFF 000000E1
	s_wait_loadcnt 0x11                                        // 0000000118C8: BFC00011
	v_mul_lo_u32 v41, 0xe2, v234                               // 0000000118CC: D72C0029 0003D4FF 000000E2
	v_lshrrev_b32_e32 v59, 1, v82                              // 0000000118D8: 3276A481
	v_xad_u32 v2, v6, v219, v2                                 // 0000000118DC: D6450002 040BB706
	global_load_b32 v6, v0, s[2:3] offset:36864 scale_offset   // 0000000118E4: EE050002 00010006 00900000
	v_xad_u32 v2, v17, v185, v2                                // 0000000118F0: D6450002 040B7311
	global_load_b32 v17, v0, s[2:3] offset:36992 scale_offset  // 0000000118F8: EE050002 00010011 00908000
	v_xad_u32 v2, v29, v49, v2                                 // 000000011904: D6450002 040A631D
	s_wait_loadcnt 0x12                                        // 00000001190C: BFC00012
	v_mul_lo_u32 v29, 0xe3, v245                               // 000000011910: D72C001D 0003EAFF 000000E3
	v_lshrrev_b32_e32 v49, 1, v121                             // 00000001191C: 3262F281
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000011920: BF870123
	v_xad_u32 v2, v53, v21, v2                                 // 000000011924: D6450002 040A2B35
	v_lshrrev_b32_e32 v53, 2, v127                             // 00000001192C: 326AFE82
	v_xad_u32 v2, v75, v41, v2                                 // 000000011930: D6450002 040A534B
	s_delay_alu instid0(VALU_DEP_1)                            // 000000011938: BF870001
	v_xad_u32 v2, v49, v29, v2                                 // 00000001193C: D6450002 040A3B31
	v_lshrrev_b32_e32 v49, 3, v62                              // 000000011944: 32627C83
	s_set_vgpr_msb 4                                           // 000000011948: BF860004
	v_mul_lo_u32 v62, 0x106, v34 /*v290*/                      // 00000001194C: D72C003E 000244FF 00000106
	s_set_vgpr_msb 0                                           // 000000011958: BF860000
	v_xad_u32 v2, v53, v60, v2                                 // 00000001195C: D6450002 040A7935
	v_lshrrev_b32_e32 v53, 4, v85                              // 000000011964: 326AAA84
	v_mul_lo_u32 v60, 0x127, v252                              // 000000011968: D72C003C 0003F8FF 00000127
	s_wait_loadcnt 0xe                                         // 000000011974: BFC0000E
	v_mul_lo_u32 v14, 0xe9, v14                                // 000000011978: D72C000E 00021CFF 000000E9
	v_xad_u32 v2, v49, v222, v2                                // 000000011984: D6450002 040BBD31
	v_mul_lo_u32 v49, 0xe8, v228                               // 00000001198C: D72C0031 0003C8FF 000000E8
	s_wait_loadcnt 0xd                                         // 000000011998: BFC0000D
	v_mul_lo_u32 v27, 0xea, v27                                // 00000001199C: D72C001B 000236FF 000000EA
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_3) | instid1(VALU_DEP_2)// 0000000119A8: BF870143
	v_xad_u32 v2, v53, v89, v2                                 // 0000000119AC: D6450002 040AB335
	global_load_b32 v53, v0, s[2:3] offset:37888 scale_offset  // 0000000119B4: EE050002 00010035 00940000
	v_xad_u32 v2, v161, v52, v2                                // 0000000119C0: D6450002 040A69A1
	v_lshrrev_b32_e32 v52, 2, v166                             // 0000000119C8: 32694C82
	v_xad_u32 v2, v59, v49, v2                                 // 0000000119CC: D6450002 040A633B
	v_lshrrev_b32_e32 v59, 3, v171                             // 0000000119D4: 32775683
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 0000000119D8: BF870122
	v_xad_u32 v2, v52, v14, v2                                 // 0000000119DC: D6450002 040A1D34
	v_dual_lshrrev_b32 v52, 4, v136 :: v_dual_lshrrev_b32 v14, 2, v14// 0000000119E4: CF555084 00880082 0E000E34
	v_xad_u32 v2, v59, v27, v2                                 // 0000000119F0: D6450002 040A373B
	v_lshrrev_b32_e32 v59, 3, v139                             // 0000000119F8: 32771683
	s_delay_alu instid0(VALU_DEP_2)                            // 0000000119FC: BF870002
	v_xad_u32 v2, v52, v61, v2                                 // 000000011A00: D6450002 040A7B34
	v_lshrrev_b32_e32 v52, 1, v63                              // 000000011A08: 32687E81
	s_set_vgpr_msb 4                                           // 000000011A0C: BF860004
	v_mul_lo_u32 v63, 0x13c, v40 /*v296*/                      // 000000011A10: D72C003F 000250FF 0000013C
	s_set_vgpr_msb 0                                           // 000000011A1C: BF860000
	v_xad_u32 v2, v137, v8, v2                                 // 000000011A20: D6450002 040A1189
	v_mul_lo_u32 v8, 0xef, v230                                // 000000011A28: D72C0008 0003CCFF 000000EF
	v_lshrrev_b32_e32 v21, 1, v21                              // 000000011A34: 322A2A81
	s_wait_loadcnt 0xd                                         // 000000011A38: BFC0000D
	v_mul_lo_u32 v16, 0xf1, v16                                // 000000011A3C: D72C0010 000220FF 000000F1
	v_xad_u32 v2, v52, v186, v2                                // 000000011A48: D6450002 040B7534
	v_mul_lo_u32 v52, 0xf0, v231                               // 000000011A50: D72C0034 0003CEFF 000000F0
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000011A5C: BF870122
	v_xad_u32 v2, v26, v74, v2                                 // 000000011A60: D6450002 040A951A
	v_lshrrev_b32_e32 v26, 4, v88                              // 000000011A68: 3234B084
	v_xad_u32 v2, v59, v8, v2                                  // 000000011A6C: D6450002 040A113B
	v_dual_lshrrev_b32 v59, 2, v250 :: v_dual_lshrrev_b32 v8, 3, v8// 000000011A74: CF555082 00FA0083 0800083B
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000011A80: BF870122
	v_xad_u32 v2, v26, v52, v2                                 // 000000011A84: D6450002 040A691A
	v_lshrrev_b32_e32 v26, 1, v213                             // 000000011A8C: 3235AA81
	v_xad_u32 v2, v158, v16, v2                                // 000000011A90: D6450002 040A219E
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000011A98: BF870121
	v_xad_u32 v2, v26, v64, v2                                 // 000000011A9C: D6450002 040A811A
	v_lshrrev_b32_e32 v26, 3, v180                             // 000000011AA4: 32356883
	v_xad_u32 v2, v59, v232, v2                                // 000000011AA8: D6450002 040BD13B
	v_mul_lo_u32 v59, 0xf6, v236                               // 000000011AB0: D72C003B 0003D8FF 000000F6
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_3) | instid1(VALU_DEP_3)// 000000011ABC: BF8701C2
	v_xad_u32 v2, v26, v189, v2                                // 000000011AC0: D6450002 040B7B1A
	v_mul_lo_u32 v26, 0xf7, v237                               // 000000011AC8: D72C001A 0003DAFF 000000F7
	s_wait_loadcnt 0xc                                         // 000000011AD4: BFC0000C
	v_mul_lo_u32 v47, 0x112, v47                               // 000000011AD8: D72C002F 00025EFF 00000112
	v_xad_u32 v2, v15, v90, v2                                 // 000000011AE4: D6450002 040AB50F
	v_mul_lo_u32 v15, 0xf8, v238                               // 000000011AEC: D72C000F 0003DCFF 000000F8
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000011AF8: BF870122
	v_xad_u32 v2, v28, v59, v2                                 // 000000011AFC: D6450002 040A771C
	v_dual_lshrrev_b32 v28, 2, v65 :: v_dual_lshrrev_b32 v65, 4, v63// 000000011B04: CF555082 00410084 41003F1C
	v_xad_u32 v2, v3, v26, v2                                  // 000000011B10: D6450002 040A3503
	v_dual_lshrrev_b32 v3, 3, v40 :: v_dual_lshrrev_b32 v40, 2, v49// 000000011B18: CF555083 00280082 28003103
	v_dual_lshrrev_b32 v49, 4, v59 :: v_dual_lshrrev_b32 v26, 4, v26// 000000011B24: CF555084 003B0084 1A001A31
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000011B30: BF870123
	v_xad_u32 v2, v28, v15, v2                                 // 000000011B34: D6450002 040A1F1C
	v_lshrrev_b32_e32 v28, 4, v141                             // 000000011B3C: 32391A84
	v_xad_u32 v2, v3, v67, v2                                  // 000000011B40: D6450002 040A8703
	v_mul_lo_u32 v3, 0xfd, v106                                // 000000011B48: D72C0003 0002D4FF 000000FD
	s_set_vgpr_msb 4                                           // 000000011B54: BF860004
	v_mul_lo_u32 v67, 0x158, v15 /*v271*/                      // 000000011B58: D72C0043 00021EFF 00000158
	s_set_vgpr_msb 0                                           // 000000011B64: BF860000
	v_xad_u32 v2, v28, v103, v2                                // 000000011B68: D6450002 040ACF1C
	v_mul_lo_u32 v28, 0xfe, v107                               // 000000011B70: D72C001C 0002D6FF 000000FE
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000011B7C: BF870092
	v_xad_u32 v2, v176, v104, v2                               // 000000011B80: D6450002 040AD1B0
	v_xad_u32 v2, v21, v96, v2                                 // 000000011B88: D6450002 040AC115
	v_mul_lo_u32 v21, 0xff, v108                               // 000000011B90: D72C0015 0002D8FF 000000FF
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_3) | instid1(VALU_DEP_2)// 000000011B9C: BF870142
	v_xad_u32 v2, v40, v3, v2                                  // 000000011BA0: D6450002 040A0728
	s_set_vgpr_msb 4                                           // 000000011BA8: BF860004
	v_mul_lo_u32 v40, 0x104, v32 /*v288*/                      // 000000011BAC: D72C0028 000240FF 00000104
	s_set_vgpr_msb 0                                           // 000000011BB8: BF860000
	v_xad_u32 v2, v8, v28, v2                                  // 000000011BBC: D6450002 040A3908
	v_mul_lo_u32 v8, 0x10b, v38                                // 000000011BC4: D72C0008 00024CFF 0000010B
	global_load_b32 v38, v0, s[2:3] offset:43136 scale_offset  // 000000011BD0: EE050002 00010026 00A88000
	s_wait_loadcnt 0xc                                         // 000000011BDC: BFC0000C
	v_mul_lo_u32 v25, 0x119, v25                               // 000000011BE0: D72C0019 000232FF 00000119
	v_xad_u32 v2, v49, v21, v2                                 // 000000011BEC: D6450002 040A2B31
	v_lshrrev_b32_e32 v49, 1, v40                              // 000000011BF4: 32625081
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_4) | instid1(VALU_DEP_2)// 000000011BF8: BF870152
	v_xad_u32 v2, v3, v69, v2                                  // 000000011BFC: D6450002 040A8B03
	global_load_b32 v3, v0, s[2:3] offset:44032 scale_offset   // 000000011C04: EE050002 00010003 00AC0000
	v_dual_lshrrev_b32 v59, 2, v8 :: v_dual_lshrrev_b32 v61, 4, v25// 000000011C10: CF555082 00080084 3D00193B
	v_xad_u32 v2, v49, v239, v2                                // 000000011C1C: D6450002 040BDF31
	v_lshrrev_b32_e32 v49, 3, v47                              // 000000011C24: 32625E83
	v_xad_u32 v2, v59, v22, v2                                 // 000000011C28: D6450002 040A2D3B
	s_set_vgpr_msb 4                                           // 000000011C30: BF860004
	v_mul_lo_u32 v22, 0x105, v33 /*v289*/                      // 000000011C34: D72C0016 000242FF 00000105
	s_set_vgpr_msb 0                                           // 000000011C40: BF860000
	v_mul_lo_u32 v59, 0x120, v248                              // 000000011C44: D72C003B 0003F0FF 00000120
	v_xad_u32 v2, v49, v97, v2                                 // 000000011C50: D6450002 040AC331
	s_set_vgpr_msb 4                                           // 000000011C58: BF860004
	v_mul_lo_u32 v49, 0x12e, v1 /*v257*/                       // 000000011C5C: D72C0031 000202FF 0000012E
	s_set_vgpr_msb 0                                           // 000000011C68: BF860000
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 000000011C6C: BF8701B2
	v_xad_u32 v2, v61, v40, v2                                 // 000000011C70: D6450002 040A513D
	v_mul_lo_u32 v40, 0x135, v112                              // 000000011C78: D72C0028 0002E0FF 00000135
	v_lshrrev_b32_e32 v61, 1, v60                              // 000000011C84: 327A7881
	v_xad_u32 v2, v59, v22, v2                                 // 000000011C88: D6450002 040A2D3B
	v_lshrrev_b32_e32 v64, 2, v49                              // 000000011C90: 32806282
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000011C94: BF870122
	v_xad_u32 v2, v61, v62, v2                                 // 000000011C98: D6450002 040A7D3D
	v_lshrrev_b32_e32 v61, 3, v40                              // 000000011CA0: 327A5083
	v_xad_u32 v2, v64, v71, v2                                 // 000000011CA4: D6450002 040A8F40
	s_wait_loadcnt 0xc                                         // 000000011CAC: BFC0000C
	v_mul_lo_u32 v64, 0x14a, v81                               // 000000011CB0: D72C0040 0002A2FF 0000014A
	s_set_vgpr_msb 4                                           // 000000011CBC: BF860004
	v_mul_lo_u32 v71, 0x15f, v19 /*v275*/                      // 000000011CC0: D72C0047 000226FF 0000015F
	s_wait_loadcnt 0xb                                         // 000000011CCC: BFC0000B
	s_set_vgpr_msb 0                                           // 000000011CD0: BF860000
	v_mul_lo_u32 v54, 0x113, v54                               // 000000011CD4: D72C0036 00026CFF 00000113
	v_xad_u32 v2, v61, v240, v2                                // 000000011CE0: D6450002 040BE13D
	s_wait_loadcnt 0x9                                         // 000000011CE8: BFC00009
	v_mul_lo_u32 v66, 0x151, v99                               // 000000011CEC: D72C0042 0002C6FF 00000151
	global_load_b32 v61, v0, s[2:3] offset:43264 scale_offset  // 000000011CF8: EE050002 0001003D 00A90000
	v_xad_u32 v2, v65, v79, v2                                 // 000000011D04: D6450002 040A9F41
	v_mul_lo_u32 v65, 0x10c, v188                              // 000000011D0C: D72C0041 000378FF 0000010C
	v_dual_lshrrev_b32 v69, 1, v64 :: v_dual_lshrrev_b32 v22, 1, v22// 000000011D18: CF555081 00400081 16001645
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 000000011D24: BF8701B3
	v_xad_u32 v2, v39, v36, v2                                 // 000000011D28: D6450002 040A4927
	v_mul_lo_u32 v36, 0x10d, v191                              // 000000011D30: D72C0024 00037EFF 0000010D
	v_lshrrev_b32_e32 v74, 2, v66                              // 000000011D3C: 32948482
	v_xad_u32 v2, v69, v8, v2                                  // 000000011D40: D6450002 040A1145
	s_set_vgpr_msb 4                                           // 000000011D48: BF860004
	v_mul_lo_u32 v69, 0x166, v24 /*v280*/                      // 000000011D4C: D72C0045 000230FF 00000166
	s_set_vgpr_msb 0                                           // 000000011D58: BF860000
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 000000011D5C: BF8700B2
	v_xad_u32 v2, v74, v65, v2                                 // 000000011D60: D6450002 040A834A
	v_mul_lo_u32 v74, 0x16d, v148                              // 000000011D68: D72C004A 000328FF 0000016D
	v_lshrrev_b32_e32 v8, 3, v67                               // 000000011D74: 32108683
	v_xad_u32 v2, v8, v36, v2                                  // 000000011D78: D6450002 040A4908
	s_set_vgpr_msb 4                                           // 000000011D80: BF860004
	v_mul_lo_u32 v8, 0x174, v44 /*v300*/                       // 000000011D84: D72C0008 000258FF 00000174
	s_set_vgpr_msb 0                                           // 000000011D90: BF860000
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000011D94: BF870091
	v_dual_lshrrev_b32 v75, 4, v71 :: v_dual_lshrrev_b32 v79, 2, v8// 000000011D98: CF555084 00470082 4F00084B
	v_xad_u32 v2, v75, v72, v2                                 // 000000011DA4: D6450002 040A914B
	v_mul_lo_u32 v72, 0x17b, v132                              // 000000011DAC: D72C0048 000308FF 0000017B
	v_lshrrev_b32_e32 v75, 1, v74                              // 000000011DB8: 32969481
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000011DBC: BF870093
	v_xad_u32 v2, v69, v241, v2                                // 000000011DC0: D6450002 040BE345
	v_xad_u32 v2, v75, v190, v2                                // 000000011DC8: D6450002 040B7D4B
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000011DD0: BF870114
	v_lshrrev_b32_e32 v75, 3, v72                              // 000000011DD4: 32969083
	v_xad_u32 v2, v79, v100, v2                                // 000000011DD8: D6450002 040AC94F
	v_mul_lo_u32 v79, 0x114, v98                               // 000000011DE0: D72C004F 0002C4FF 00000114
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000011DEC: BF870092
	v_xad_u32 v2, v75, v47, v2                                 // 000000011DF0: D6450002 040A5F4B
	v_xad_u32 v1, v1, v54, v2                                  // 000000011DF8: D6450001 040A6D01
	v_lshrrev_b32_e32 v2, 1, v32                               // 000000011E00: 32044081
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000011E04: BF870122
	v_xad_u32 v1, v19, v79, v1                                 // 000000011E08: D6450001 04069F13
	v_dual_lshrrev_b32 v19, 2, v43 :: v_dual_lshrrev_b32 v43, 1, v122// 000000011E10: CF555082 002B0081 2B007A13
	v_xad_u32 v1, v2, v78, v1                                  // 000000011E1C: D6450001 04069D02
	v_lshrrev_b32_e32 v2, 3, v56                               // 000000011E24: 32047083
	s_wait_loadcnt 0x7                                         // 000000011E28: BFC00007
	v_mul_lo_u32 v32, 0x11a, v165                              // 000000011E2C: D72C0020 00034AFF 0000011A
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000011E38: BF870123
	v_xad_u32 v1, v19, v233, v1                                // 000000011E3C: D6450001 0407D313
	v_lshrrev_b32_e32 v19, 4, v68                              // 000000011E44: 32268884
	v_xad_u32 v1, v2, v164, v1                                 // 000000011E48: D6450001 04074902
	global_load_b32 v2, v0, s[2:3] offset:44160 scale_offset   // 000000011E50: EE050002 00010002 00AC8000
	v_xad_u32 v1, v19, v105, v1                                // 000000011E5C: D6450001 0406D313
	s_wait_loadcnt 0x7                                         // 000000011E64: BFC00007
	v_mul_lo_u32 v19, 0x11b, v91                               // 000000011E68: D72C0013 0002B6FF 0000011B
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000011E74: BF870122
	v_xad_u32 v1, v76, v25, v1                                 // 000000011E78: D6450001 0406334C
	v_lshrrev_b32_e32 v25, 2, v126                             // 000000011E80: 3232FC82
	v_xad_u32 v1, v43, v32, v1                                 // 000000011E84: D6450001 0406412B
	v_lshrrev_b32_e32 v43, 3, v124                             // 000000011E8C: 3256F883
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000011E90: BF870122
	v_xad_u32 v1, v25, v19, v1                                 // 000000011E94: D6450001 04062719
	v_lshrrev_b32_e32 v25, 4, v142                             // 000000011E9C: 32331C84
	v_xad_u32 v1, v43, v86, v1                                 // 000000011EA0: D6450001 0406AD2B
	s_wait_loadcnt 0x6                                         // 000000011EA8: BFC00006
	v_mul_lo_u32 v6, 0x121, v6                                 // 000000011EAC: D72C0006 00020CFF 00000121
	v_lshrrev_b32_e32 v43, 2, v167                             // 000000011EB8: 32574E82
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_3) | instid1(VALU_DEP_1)// 000000011EBC: BF8700C3
	v_xad_u32 v1, v25, v10, v1                                 // 000000011EC0: D6450001 04061519
	v_lshrrev_b32_e32 v10, 1, v83                              // 000000011EC8: 3214A681
	global_load_b32 v25, v0, s[2:3] offset:45056 scale_offset  // 000000011ECC: EE050002 00010019 00B00000
	v_xad_u32 v1, v162, v194, v1                               // 000000011ED8: D6450001 040785A2
	v_xad_u32 v1, v10, v120, v1                                // 000000011EE0: D6450001 0406F10A
	s_wait_loadcnt 0x6                                         // 000000011EE8: BFC00006
	v_mul_lo_u32 v10, 0x122, v17                               // 000000011EEC: D72C000A 000222FF 00000122
	v_lshrrev_b32_e32 v17, 3, v172                             // 000000011EF8: 32235883
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000011EFC: BF870123
	v_xad_u32 v1, v43, v59, v1                                 // 000000011F00: D6450001 0406772B
	v_lshrrev_b32_e32 v43, 4, v178                             // 000000011F08: 32576484
	v_xad_u32 v1, v17, v6, v1                                  // 000000011F0C: D6450001 04060D11
	v_dual_lshrrev_b32 v17, 1, v23 :: v_dual_lshrrev_b32 v23, 4, v92// 000000011F14: CF555081 00170084 17005C11
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000011F20: BF870092
	v_xad_u32 v1, v43, v10, v1                                 // 000000011F24: D6450001 0406152B
	v_xad_u32 v1, v11, v87, v1                                 // 000000011F2C: D6450001 0406AF0B
	v_lshrrev_b32_e32 v11, 2, v116                             // 000000011F34: 3216E882
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000011F38: BF870122
	v_xad_u32 v1, v17, v249, v1                                // 000000011F3C: D6450001 0407F311
	v_lshrrev_b32_e32 v17, 3, v80                              // 000000011F44: 3222A083
	v_xad_u32 v1, v11, v195, v1                                // 000000011F48: D6450001 0407870B
	v_mul_lo_u32 v11, 0x128, v253                              // 000000011F50: D72C000B 0003FAFF 00000128
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 000000011F5C: BF870132
	v_xad_u32 v1, v17, v133, v1                                // 000000011F60: D6450001 04070B11
	s_wait_loadcnt 0x5                                         // 000000011F68: BFC00005
	v_mul_lo_u32 v17, 0x129, v53                               // 000000011F6C: D72C0011 00026AFF 00000129
	v_xad_u32 v1, v23, v60, v1                                 // 000000011F78: D6450001 04067917
	v_lshrrev_b32_e32 v23, 1, v73                              // 000000011F80: 322E9281
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_3) | instid1(VALU_DEP_2)// 000000011F84: BF870142
	v_xad_u32 v1, v18, v11, v1                                 // 000000011F88: D6450001 04061712
	s_set_vgpr_msb 4                                           // 000000011F90: BF860004
	v_lshrrev_b32_e32 v18, 2, v9 /*v265*/                      // 000000011F94: 32241282
	s_set_vgpr_msb 0                                           // 000000011F98: BF860000
	v_xad_u32 v1, v23, v17, v1                                 // 000000011F9C: D6450001 04062317
	v_lshrrev_b32_e32 v23, 3, v131                             // 000000011FA4: 322F0683
	s_delay_alu instid0(VALU_DEP_2)                            // 000000011FA8: BF870002
	v_xad_u32 v1, v18, v94, v1                                 // 000000011FAC: D6450001 0406BD12
	v_lshrrev_b32_e32 v18, 4, v24                              // 000000011FB4: 32243084
	s_set_vgpr_msb 4                                           // 000000011FB8: BF860004
	v_mul_lo_u32 v24, 0x130, v3 /*v259*/                       // 000000011FBC: D72C0018 000206FF 00000130
	s_set_vgpr_msb 0                                           // 000000011FC8: BF860000
	v_xad_u32 v1, v23, v254, v1                                // 000000011FCC: D6450001 0407FD17
	v_lshrrev_b32_e32 v23, 1, v33                              // 000000011FD4: 322E4281
	s_delay_alu instid0(VALU_DEP_2)                            // 000000011FD8: BF870002
	v_xad_u32 v1, v18, v193, v1                                // 000000011FDC: D6450001 04078312
	s_set_vgpr_msb 4                                           // 000000011FE4: BF860004
	v_mul_lo_u32 v18, 0x12f, v2 /*v258*/                       // 000000011FE8: D72C0012 000204FF 0000012F
	s_set_vgpr_msb 0                                           // 000000011FF4: BF860000
	v_lshrrev_b32_e32 v11, 1, v11                              // 000000011FF8: 32161681
	v_xad_u32 v1, v30, v125, v1                                // 000000011FFC: D6450001 0406FB1E
	v_lshrrev_b32_e32 v30, 2, v51                              // 000000012004: 323C6682
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012008: BF870122
	v_xad_u32 v1, v23, v49, v1                                 // 00000001200C: D6450001 04066317
	v_lshrrev_b32_e32 v23, 3, v101                             // 000000012014: 322ECA83
	v_xad_u32 v1, v30, v18, v1                                 // 000000012018: D6450001 0406251E
	v_lshrrev_b32_e32 v30, 4, v154                             // 000000012020: 323D3484
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012024: BF870122
	v_xad_u32 v1, v23, v24, v1                                 // 000000012028: D6450001 04063117
	v_lshrrev_b32_e32 v23, 1, v41                              // 000000012030: 322E5281
	v_xad_u32 v1, v30, v95, v1                                 // 000000012034: D6450001 0406BF1E
	v_lshrrev_b32_e32 v30, 3, v52                              // 00000001203C: 323C6883
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000012040: BF870092
	v_xad_u32 v1, v183, v109, v1                               // 000000012044: D6450001 0406DBB7
	v_xad_u32 v1, v23, v110, v1                                // 00000001204C: D6450001 0406DD17
	v_mul_lo_u32 v23, 0x136, v113                              // 000000012054: D72C0017 0002E2FF 00000136
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012060: BF870122
	v_xad_u32 v1, v14, v111, v1                                // 000000012064: D6450001 0406DF0E
	v_mul_lo_u32 v14, 0x137, v114                              // 00000001206C: D72C000E 0002E4FF 00000137
	v_xad_u32 v1, v30, v40, v1                                 // 000000012078: D6450001 0406511E
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012080: BF870121
	v_xad_u32 v1, v26, v23, v1                                 // 000000012084: D6450001 04062F1A
	v_lshrrev_b32_e32 v26, 2, v65                              // 00000001208C: 32348282
	v_xad_u32 v1, v28, v14, v1                                 // 000000012090: D6450001 04061D1C
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 000000012098: BF870131
	v_xad_u32 v1, v22, v102, v1                                // 00000001209C: D6450001 0406CD16
	v_lshrrev_b32_e32 v22, 3, v54                              // 0000000120A4: 322C6C83
	s_set_vgpr_msb 4                                           // 0000000120A8: BF860004
	v_xad_u32 v1, v26, v4 /*v260*/, v1                         // 0000000120AC: D6450001 0406091A
	s_set_vgpr_msb 0                                           // 0000000120B4: BF860000
	v_lshrrev_b32_e32 v26, 4, v32                              // 0000000120B8: 32344084
	v_mul_lo_u32 v32, 0x16e, v149                              // 0000000120BC: D72C0020 00032AFF 0000016E
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_3) | instid1(VALU_DEP_2)// 0000000120C8: BF870143
	v_xad_u32 v1, v22, v128, v1                                // 0000000120CC: D6450001 04070116
	s_set_vgpr_msb 4                                           // 0000000120D4: BF860004
	v_mul_lo_u32 v22, 0x13d, v41 /*v297*/                      // 0000000120D8: D72C0016 000252FF 0000013D
	s_set_vgpr_msb 0                                           // 0000000120E4: BF860000
	v_xad_u32 v1, v26, v140, v1                                // 0000000120E8: D6450001 0407191A
	s_set_vgpr_msb 4                                           // 0000000120F0: BF860004
	v_mul_lo_u32 v26, 0x13e, v42 /*v298*/                      // 0000000120F4: D72C001A 000254FF 0000013E
	s_set_vgpr_msb 0                                           // 000000012100: BF860000
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 000000012104: BF8701B2
	v_xad_u32 v1, v6, v63, v1                                  // 000000012108: D6450001 04067F06
	v_lshrrev_b32_e32 v6, 2, v18                               // 000000012110: 320C2482
	v_mul_lo_u32 v18, 0x14b, v55                               // 000000012114: D72C0012 00026EFF 0000014B
	v_xad_u32 v1, v11, v22, v1                                 // 000000012120: D6450001 04062D0B
	v_dual_lshrrev_b32 v11, 3, v23 :: v_dual_lshrrev_b32 v22, 4, v22// 000000012128: CF555083 00170084 1600160B
	s_set_vgpr_msb 4                                           // 000000012134: BF860004
	v_mul_lo_u32 v23, 0x160, v20 /*v276*/                      // 000000012138: D72C0017 000228FF 00000160
	s_set_vgpr_msb 0                                           // 000000012144: BF860000
	v_xad_u32 v1, v6, v26, v1                                  // 000000012148: D6450001 04063506
	v_mul_lo_u32 v6, 0x144, v200                               // 000000012150: D72C0006 000390FF 00000144
	s_wait_loadcnt 0x3                                         // 00000001215C: BFC00003
	v_mul_lo_u32 v3, 0x159, v3                                 // 000000012160: D72C0003 000206FF 00000159
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000001216C: BF870123
	v_xad_u32 v1, v11, v117, v1                                // 000000012170: D6450001 0406EB0B
	v_mul_lo_u32 v11, 0x152, v38                               // 000000012178: D72C000B 00024CFF 00000152
	v_xad_u32 v1, v22, v246, v1                                // 000000012184: D6450001 0407ED16
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000001218C: BF870114
	v_dual_lshrrev_b32 v22, 1, v18 :: v_dual_lshrrev_b32 v30, 3, v3// 000000012190: CF555081 00120083 1E000316
	v_xad_u32 v1, v6, v204, v1                                 // 00000001219C: D6450001 04079906
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_2)// 0000000121A4: BF870114
	v_lshrrev_b32_e32 v28, 2, v11                              // 0000000121A8: 32381682
	v_xad_u32 v1, v22, v157, v1                                // 0000000121AC: D6450001 04073B16
	v_mul_lo_u32 v22, 0x145, v202                              // 0000000121B4: D72C0016 000394FF 00000145
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_3) | instid1(VALU_DEP_2)// 0000000121C0: BF870142
	v_xad_u32 v1, v28, v39, v1                                 // 0000000121C4: D6450001 04064F1C
	s_set_vgpr_msb 4                                           // 0000000121CC: BF860004
	v_mul_lo_u32 v28, 0x167, v25 /*v281*/                      // 0000000121D0: D72C001C 000232FF 00000167
	s_set_vgpr_msb 0                                           // 0000000121DC: BF860000
	v_xad_u32 v1, v30, v6, v1                                  // 0000000121E0: D6450001 04060D1E
	s_set_vgpr_msb 4                                           // 0000000121E8: BF860004
	v_mul_lo_u32 v6, 0x175, v47 /*v303*/                       // 0000000121EC: D72C0006 00025EFF 00000175
	s_set_vgpr_msb 0                                           // 0000000121F8: BF860000
	v_lshrrev_b32_e32 v33, 4, v23                              // 0000000121FC: 32422E84
	v_mul_lo_u32 v30, 0x17c, v243                              // 000000012200: D72C001E 0003E6FF 0000017C
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000001220C: BF870193
	v_lshrrev_b32_e32 v38, 2, v6                               // 000000012210: 324C0C82
	v_xad_u32 v1, v33, v22, v1                                 // 000000012214: D6450001 04062D21
	v_lshrrev_b32_e32 v33, 1, v32                              // 00000001221C: 32424081
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000012220: BF8700A2
	v_xad_u32 v1, v28, v118, v1                                // 000000012224: D6450001 0406ED1C
	s_set_vgpr_msb 4                                           // 00000001222C: BF860004
	v_xad_u32 v1, v33, v6 /*v262*/, v1                         // 000000012230: D6450001 04060D21
	s_set_vgpr_msb 0                                           // 000000012238: BF860000
	v_lshrrev_b32_e32 v33, 3, v30                              // 00000001223C: 32423C83
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012240: BF870122
	v_xad_u32 v1, v38, v12, v1                                 // 000000012244: D6450001 04061926
	v_mul_lo_u32 v12, 0x14c, v138                              // 00000001224C: D72C000C 000314FF 0000014C
	v_xad_u32 v1, v33, v159, v1                                // 000000012258: D6450001 04073F21
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012260: BF870121
	v_xad_u32 v1, v7, v64, v1                                  // 000000012264: D6450001 04068107
	v_lshrrev_b32_e32 v7, 1, v34                               // 00000001226C: 320E4481
	v_xad_u32 v1, v20, v18, v1                                 // 000000012270: D6450001 04062514
	v_lshrrev_b32_e32 v18, 2, v45                              // 000000012278: 32245A82
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000001227C: BF870122
	v_xad_u32 v1, v7, v12, v1                                  // 000000012280: D6450001 04061907
	v_lshrrev_b32_e32 v7, 3, v57                               // 000000012288: 320E7283
	v_xad_u32 v1, v18, v119, v1                                // 00000001228C: D6450001 0406EF12
	v_lshrrev_b32_e32 v18, 4, v70                              // 000000012294: 32248C84
	s_set_vgpr_msb 4                                           // 000000012298: BF860004
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 00000001229C: BF870132
	v_xad_u32 v1, v7, v7 /*v263*/, v1                          // 0000000122A0: D6450001 04060F07
	s_set_vgpr_msb 0                                           // 0000000122A8: BF860000
	v_lshrrev_b32_e32 v7, 1, v123                              // 0000000122AC: 320EF681
	v_xad_u32 v1, v18, v225, v1                                // 0000000122B0: D6450001 0407C312
	s_wait_loadcnt 0x2                                         // 0000000122B8: BFC00002
	v_mul_lo_u32 v18, 0x153, v61                               // 0000000122BC: D72C0012 00027AFF 00000153
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000122C8: BF870092
	v_xad_u32 v1, v77, v129, v1                                // 0000000122CC: D6450001 0407034D
	v_xad_u32 v1, v7, v66, v1                                  // 0000000122D4: D6450001 04068507
	v_lshrrev_b32_e32 v7, 3, v115                              // 0000000122DC: 320EE683
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 0000000122E0: BF870122
	v_xad_u32 v1, v9, v11, v1                                  // 0000000122E4: D6450001 04061709
	v_lshrrev_b32_e32 v9, 4, v155                              // 0000000122EC: 32133684
	v_xad_u32 v1, v7, v18, v1                                  // 0000000122F0: D6450001 04062507
	v_lshrrev_b32_e32 v7, 1, v84                               // 0000000122F8: 320EA881
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 0000000122FC: BF870132
	v_xad_u32 v1, v9, v13, v1                                  // 000000012300: D6450001 04061B09
	v_lshrrev_b32_e32 v9, 2, v168                              // 000000012308: 32135082
	s_set_vgpr_msb 4                                           // 00000001230C: BF860004
	v_xad_u32 v1, v163, v5 /*v261*/, v1                        // 000000012310: D6450001 04060BA3
	s_wait_loadcnt 0x1                                         // 000000012318: BFC00001
	s_set_vgpr_msb 0                                           // 00000001231C: BF860000
	v_mul_lo_u32 v2, 0x15a, v2                                 // 000000012320: D72C0002 000204FF 0000015A
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000001232C: BF870122
	v_xad_u32 v1, v7, v223, v1                                 // 000000012330: D6450001 0407BF07
	v_lshrrev_b32_e32 v7, 3, v173                              // 000000012338: 320F5A83
	v_xad_u32 v1, v9, v160, v1                                 // 00000001233C: D6450001 04074109
	v_lshrrev_b32_e32 v9, 4, v179                              // 000000012344: 32136684
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012348: BF870122
	v_xad_u32 v1, v7, v67, v1                                  // 00000001234C: D6450001 04068707
	v_lshrrev_b32_e32 v7, 2, v50                               // 000000012354: 320E6482
	v_xad_u32 v1, v9, v3, v1                                   // 000000012358: D6450001 04060709
	v_lshrrev_b32_e32 v3, 1, v35                               // 000000012360: 32064681
	s_set_vgpr_msb 4                                           // 000000012364: BF860004
	v_lshrrev_b32_e32 v9, 2, v22 /*v278*/                      // 000000012368: 32122C82
	s_set_vgpr_msb 0                                           // 00000001236C: BF860000
	v_xad_u32 v1, v144, v2, v1                                 // 000000012370: D6450001 04060590
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 000000012378: BF870131
	v_xad_u32 v1, v3, v134, v1                                 // 00000001237C: D6450001 04070D03
	v_lshrrev_b32_e32 v3, 3, v156                              // 000000012384: 32073883
	s_set_vgpr_msb 4                                           // 000000012388: BF860004
	v_xad_u32 v1, v7, v11 /*v267*/, v1                         // 00000001238C: D6450001 04061707
	s_set_vgpr_msb 0                                           // 000000012394: BF860000
	v_lshrrev_b32_e32 v7, 4, v93                               // 000000012398: 320EBA84
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 00000001239C: BF870132
	v_xad_u32 v1, v3, v242, v1                                 // 0000000123A0: D6450001 0407E503
	s_wait_loadcnt 0x0                                         // 0000000123A8: BFC00000
	v_mul_lo_u32 v3, 0x161, v25                                // 0000000123AC: D72C0003 000232FF 00000161
	v_xad_u32 v1, v7, v174, v1                                 // 0000000123B8: D6450001 04075D07
	v_lshrrev_b32_e32 v7, 1, v226                              // 0000000123C0: 320FC481
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000123C4: BF870092
	v_xad_u32 v1, v169, v71, v1                                // 0000000123C8: D6450001 04068FA9
	v_xad_u32 v1, v7, v23, v1                                  // 0000000123D0: D6450001 04062F07
	v_lshrrev_b32_e32 v7, 4, v37                               // 0000000123D8: 320E4A84
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 0000000123DC: BF870122
	v_xad_u32 v1, v9, v3, v1                                   // 0000000123E0: D6450001 04060709
	v_dual_lshrrev_b32 v9, 3, v44 :: v_dual_lshrrev_b32 v3, 4, v3// 0000000123E8: CF555083 002C0084 03000309
	v_xad_u32 v1, v5, v135, v1                                 // 0000000123F4: D6450001 04070F05
	v_lshrrev_b32_e32 v5, 1, v46                               // 0000000123FC: 320A5C81
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012400: BF870122
	v_xad_u32 v1, v7, v177, v1                                 // 000000012404: D6450001 04076307
	v_lshrrev_b32_e32 v7, 2, v42                               // 00000001240C: 320E5482
	v_xad_u32 v1, v31, v130, v1                                // 000000012410: D6450001 0407051F
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_3) | instid1(VALU_DEP_2)// 000000012418: BF870141
	v_xad_u32 v1, v5, v175, v1                                 // 00000001241C: D6450001 04075F05
	s_set_vgpr_msb 4                                           // 000000012424: BF860004
	v_mul_lo_u32 v5, 0x168, v26 /*v282*/                       // 000000012428: D72C0005 000234FF 00000168
	s_set_vgpr_msb 0                                           // 000000012434: BF860000
	v_xad_u32 v1, v7, v69, v1                                  // 000000012438: D6450001 04068B07
	v_lshrrev_b32_e32 v7, 4, v48                               // 000000012440: 320E6084
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012444: BF870122
	v_xad_u32 v1, v9, v28, v1                                  // 000000012448: D6450001 04063909
	v_lshrrev_b32_e32 v9, 2, v36                               // 000000012450: 32124882
	v_xad_u32 v1, v7, v5, v1                                   // 000000012454: D6450001 04060B07
	v_lshrrev_b32_e32 v7, 1, v29                               // 00000001245C: 320E3A81
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012460: BF870122
	v_xad_u32 v1, v4, v143, v1                                 // 000000012464: D6450001 04071F04
	v_lshrrev_b32_e32 v4, 2, v27                               // 00000001246C: 32083682
	v_xad_u32 v1, v7, v145, v1                                 // 000000012470: D6450001 04072307
	v_lshrrev_b32_e32 v7, 3, v16                               // 000000012478: 320E2083
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000001247C: BF870122
	v_xad_u32 v1, v4, v146, v1                                 // 000000012480: D6450001 04072504
	v_lshrrev_b32_e32 v4, 4, v15                               // 000000012488: 32081E84
	v_xad_u32 v1, v7, v147, v1                                 // 00000001248C: D6450001 04072707
	v_mul_lo_u32 v7, 0x16f, v150                               // 000000012494: D72C0007 00032CFF 0000016F
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 0000000124A0: BF870122
	v_xad_u32 v1, v4, v74, v1                                  // 0000000124A4: D6450001 04069504
	v_lshrrev_b32_e32 v4, 1, v62                               // 0000000124AC: 32087C81
	v_xad_u32 v1, v21, v32, v1                                 // 0000000124B0: D6450001 04064115
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 0000000124B8: BF870121
	v_xad_u32 v1, v4, v7, v1                                   // 0000000124BC: D6450001 04060F04
	v_lshrrev_b32_e32 v4, 3, v79                               // 0000000124C4: 32089E83
	v_xad_u32 v1, v9, v151, v1                                 // 0000000124C8: D6450001 04072F09
	v_lshrrev_b32_e32 v9, 4, v19                               // 0000000124D0: 32122684
	s_set_vgpr_msb 4                                           // 0000000124D4: BF860004
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 0000000124D8: BF870132
	v_xad_u32 v1, v4, v16 /*v272*/, v1                         // 0000000124DC: D6450001 04062104
	s_set_vgpr_msb 0                                           // 0000000124E4: BF860000
	v_lshrrev_b32_e32 v4, 1, v17                               // 0000000124E8: 32082281
	v_xad_u32 v1, v9, v170, v1                                 // 0000000124EC: D6450001 04075509
	s_set_vgpr_msb 4                                           // 0000000124F4: BF860004
	v_mul_lo_u32 v9, 0x176, v48 /*v304*/                       // 0000000124F8: D72C0009 000260FF 00000176
	s_set_vgpr_msb 0                                           // 000000012504: BF860000
	v_lshrrev_b32_e32 v2, 3, v2                                // 000000012508: 32040483
	v_xad_u32 v1, v10, v58, v1                                 // 00000001250C: D6450001 0406750A
	v_lshrrev_b32_e32 v10, 2, v24                              // 000000012514: 32143082
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012518: BF870122
	v_xad_u32 v1, v4, v8, v1                                   // 00000001251C: D6450001 04061104
	v_lshrrev_b32_e32 v4, 3, v14                               // 000000012524: 32081C83
	v_xad_u32 v1, v10, v6, v1                                  // 000000012528: D6450001 04060D0A
	v_lshrrev_b32_e32 v6, 4, v26                               // 000000012530: 320C3484
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012534: BF870122
	v_xad_u32 v1, v4, v9, v1                                   // 000000012538: D6450001 04061304
	v_lshrrev_b32_e32 v4, 1, v12                               // 000000012540: 32081881
	v_xad_u32 v1, v6, v152, v1                                 // 000000012544: D6450001 04073106
	v_lshrrev_b32_e32 v6, 2, v18                               // 00000001254C: 320C2482
	s_set_vgpr_msb 4                                           // 000000012550: BF860004
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000012554: BF870092
	v_xad_u32 v1, v22, v17 /*v273*/, v1                        // 000000012558: D6450001 04062316
	v_xad_u32 v1, v4, v12 /*v268*/, v1                         // 000000012560: D6450001 04061904
	s_set_vgpr_msb 0                                           // 000000012568: BF860000
	v_mul_lo_u32 v4, 0x17d, v255                               // 00000001256C: D72C0004 0003FEFF 0000017D
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000012578: BF870092
	v_xad_u32 v1, v6, v181, v1                                 // 00000001257C: D6450001 04076B06
	v_xad_u32 v1, v2, v72, v1                                  // 000000012584: D6450001 04069102
	v_lshrrev_b32_e32 v2, 1, v7                                // 00000001258C: 32040E81
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012590: BF870122
	v_xad_u32 v1, v3, v30, v1                                  // 000000012594: D6450001 04063D03
	v_lshrrev_b32_e32 v3, 2, v9                                // 00000001259C: 32061282
	v_xad_u32 v1, v5, v4, v1                                   // 0000000125A0: D6450001 04060905
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 0000000125A8: BF870131
	v_xad_u32 v1, v2, v153, v1                                 // 0000000125AC: D6450001 04073302
	v_lshrrev_b32_e32 v2, 3, v4                                // 0000000125B4: 32040883
	s_set_vgpr_msb 4                                           // 0000000125B8: BF860004
	v_xad_u32 v1, v3, v21 /*v277*/, v1                         // 0000000125BC: D6450001 04062B03
	s_delay_alu instid0(VALU_DEP_1)                            // 0000000125C4: BF870001
	v_xad_u32 v1, v2, v27 /*v283*/, v1                         // 0000000125C8: D6450001 04063702
	s_set_vgpr_msb 0                                           // 0000000125D0: BF860000
	global_store_b32 v0, v1, s[0:1] scale_offset               // 0000000125D4: EE068000 00810000 00000000
	s_sendmsg sendmsg(MSG_DEALLOC_VGPRS)                       // 0000000125E0: BFB60003
	s_endpgm                                                   // 0000000125E4: BFB00000
	s_nop 0                                                    // 0000000125E8: BF800000
	s_nop 0                                                    // 0000000125EC: BF800000
	s_nop 0                                                    // 0000000125F0: BF800000
	s_nop 0                                                    // 0000000125F4: BF800000
	s_nop 0                                                    // 0000000125F8: BF800000
	s_nop 0                                                    // 0000000125FC: BF800000

0000000000012600 <lanes_gfx1250>:
	s_clause 0x1                                               // 000000012600: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000012604: F4004100 F8000000
	s_load_b96 s[8:10], s[0:1], 0x10                           // 00000001260C: F400A200 F8000010
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v2, 2, v0       // 000000012614: CA220080 03020082
	s_wait_xcnt 0x0                                            // 00000001261C: BFC50000
	s_mov_b32 s0, 0x76543210                                   // 000000012620: BE8000FF 76543210
	s_mov_b32 s1, 0x3fc00000                                   // 000000012628: BE8100FF 3FC00000
	v_lshlrev_b32_e32 v6, 3, v0                                // 000000012630: 300C0083
	s_wait_kmcnt 0x0                                           // 000000012634: BFC70000
	s_clause 0x1                                               // 000000012638: BF850001
	global_load_b32 v1, v0, s[6:7] scale_offset                // 00000001263C: EE050006 00010001 00000000
	global_load_async_to_lds_b32 v2, v0, s[6:7] scale_offset   // 000000012648: EE180006 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000012654: BFC00000
	v_permlanex16_b32 v3, v1, s0, 0xfedcba98                   // 000000012658: D65C0003 03FC0101 FEDCBA98
	v_mad_u32_u24 v1, v0, 12, v2                               // 000000012664: D60B0001 04091900
	s_mov_b32 s0, 0x1234567                                    // 00000001266C: BE8000FF 01234567
	s_clause 0x1                                               // 000000012674: BF850001
	global_store_b32 v0, v3, s[4:5] scale_offset               // 000000012678: EE068004 01810000 00000000
	global_load_b32 v3, v0, s[6:7] scale_offset                // 000000012684: EE050006 00010003 00000000
	v_add_nc_u32_e32 v4, 0x200, v1                             // 000000012690: 4A0802FF 00000200
	global_load_async_to_lds_b128 v4, v0, s[6:7] offset:16 scale_offset// 000000012698: EE188006 00010004 00001000
	v_mov_b32_e32 v4, 0                                        // 0000000126A4: 7E080280
	s_wait_loadcnt 0x0                                         // 0000000126A8: BFC00000
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_3)// 0000000126AC: BF8705A1
	v_permlane16_b32 v4, v3, s0, 0x89abcdef                    // 0000000126B0: D65B0004 03FC0103 89ABCDEF
	s_cvt_f32_i32 s0, s10                                      // 0000000126BC: BE80640A
	s_fmaak_f32 s0, s0, s1, 0x3e800000                         // 0000000126C0: A2800100 3E800000
	global_store_b32 v0, v4, s[4:5] offset:128 scale_offset    // 0000000126C8: EE068004 02010000 00008000
	s_wait_asynccnt 0x0                                        // 0000000126D4: BFCA0000
	s_wait_storecnt 0x0                                        // 0000000126D8: BFC10000
	s_barrier_signal -1                                        // 0000000126DC: BE804EC1
	s_barrier_wait 0xffff                                      // 0000000126E0: BF94FFFF
	ds_load_2addr_b32 v[2:3], v2 offset1:132                   // 0000000126E4: D8DC8400 02000002
	s_cvt_i32_f32 s0, s0                                       // 0000000126EC: BE806600
	v_sub_nc_u32_e32 v6, v1, v6                                // 0000000126F0: 4C0C0D01
	s_wait_dscnt 0x0                                           // 0000000126F4: BFC60000
	s_clause 0x1                                               // 0000000126F8: BF850001
	global_store_b32 v0, v2, s[4:5] offset:256 scale_offset    // 0000000126FC: EE068004 01010000 00010000
	global_store_b32 v0, v3, s[4:5] offset:384 scale_offset    // 000000012708: EE068004 01810000 00018000
	s_wait_storecnt 0x0                                        // 000000012714: BFC10000
	s_barrier_signal -1                                        // 000000012718: BE804EC1
	s_barrier_wait 0xffff                                      // 00000001271C: BF94FFFF
	global_load_b128 v[2:5], v0, s[8:9] scale_offset           // 000000012720: EE05C008 00010002 00000000
	v_mov_b32_e32 v8, s0                                       // 00000001272C: 7E100200
	s_wait_loadcnt 0x0                                         // 000000012730: BFC00000
	ds_store_b128 v1, v[2:5]                                   // 000000012734: DB7C0000 00000201
	s_wait_dscnt 0x0                                           // 00000001273C: BFC60000
	s_barrier_signal -1                                        // 000000012740: BE804EC1
	s_barrier_wait 0xffff                                      // 000000012744: BF94FFFF
	ds_load_tr16_b128 v[2:5], v1                               // 000000012748: DBF00000 02000001
	ds_load_tr8_b64 v[6:7], v6                                 // 000000012750: DBF40000 06000006
	v_mov_b32_e32 v1, 0                                        // 000000012758: 7E020280
	s_wait_dscnt 0x1                                           // 00000001275C: BFC60001
	global_store_b128 v0, v[2:5], s[4:5] offset:512 scale_offset// 000000012760: EE074004 01010000 00020000
	s_wait_dscnt 0x0                                           // 00000001276C: BFC60000
	s_clause 0x1                                               // 000000012770: BF850001
	global_store_b64 v0, v[6:7], s[4:5] offset:1024 scale_offset// 000000012774: EE06C004 03010000 00040000
	global_store_b32 v1, v8, s[4:5] offset:1280                // 000000012780: EE068004 04000000 00050001
	s_endpgm                                                   // 00000001278C: BFB00000
	s_nop 0                                                    // 000000012790: BF800000
	s_nop 0                                                    // 000000012794: BF800000
	s_nop 0                                                    // 000000012798: BF800000
	s_nop 0                                                    // 00000001279C: BF800000
	s_nop 0                                                    // 0000000127A0: BF800000
	s_nop 0                                                    // 0000000127A4: BF800000
	s_nop 0                                                    // 0000000127A8: BF800000
	s_nop 0                                                    // 0000000127AC: BF800000
	s_nop 0                                                    // 0000000127B0: BF800000
	s_nop 0                                                    // 0000000127B4: BF800000
	s_nop 0                                                    // 0000000127B8: BF800000
	s_nop 0                                                    // 0000000127BC: BF800000
	s_nop 0                                                    // 0000000127C0: BF800000
	s_nop 0                                                    // 0000000127C4: BF800000
	s_nop 0                                                    // 0000000127C8: BF800000
	s_nop 0                                                    // 0000000127CC: BF800000
	s_nop 0                                                    // 0000000127D0: BF800000
	s_nop 0                                                    // 0000000127D4: BF800000
	s_nop 0                                                    // 0000000127D8: BF800000
	s_nop 0                                                    // 0000000127DC: BF800000
	s_nop 0                                                    // 0000000127E0: BF800000
	s_nop 0                                                    // 0000000127E4: BF800000
	s_nop 0                                                    // 0000000127E8: BF800000
	s_nop 0                                                    // 0000000127EC: BF800000
	s_nop 0                                                    // 0000000127F0: BF800000
	s_nop 0                                                    // 0000000127F4: BF800000
	s_nop 0                                                    // 0000000127F8: BF800000
	s_nop 0                                                    // 0000000127FC: BF800000

0000000000012800 <swmmac_gfx1250>:
	s_clause 0x1                                               // 000000012800: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000012804: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000001280C: F4002080 F8000010
	v_dual_lshlrev_b32 v42, 5, v0 :: v_dual_lshlrev_b32 v1, 3, v0// 000000012814: CF451085 00000083 0100002A
	v_lshlrev_b32_e32 v34, 6, v0                               // 000000012820: 30440086
	s_wait_kmcnt 0x0                                           // 000000012824: BFC70000
	s_clause 0x3                                               // 000000012828: BF850003
	global_load_b128 v[22:25], v42, s[6:7] offset:16           // 00000001282C: EE05C006 00000016 0000102A
	global_load_b128 v[18:21], v42, s[6:7]                     // 000000012838: EE05C006 00000012 0000002A
	global_load_b128 v[30:33], v42, s[6:7] offset:1040         // 000000012844: EE05C006 0000001E 0004102A
	global_load_b128 v[26:29], v42, s[6:7] offset:1024         // 000000012850: EE05C006 0000001A 0004002A
	s_clause 0x4                                               // 00000001285C: BF850004
	global_load_b128 v[14:17], v34, s[2:3] offset:48           // 000000012860: EE05C002 0000000E 00003022
	global_load_b128 v[10:13], v34, s[2:3] offset:32           // 00000001286C: EE05C002 0000000A 00002022
	global_load_b128 v[6:9], v34, s[2:3] offset:16             // 000000012878: EE05C002 00000006 00001022
	global_load_b128 v[2:5], v34, s[2:3]                       // 000000012884: EE05C002 00000002 00000022
	global_load_b32 v43, v1, s[2:3] offset:2048                // 000000012890: EE050002 0000002B 00080001
	s_wait_loadcnt 0x5                                         // 00000001289C: BFC00005
	s_wait_xcnt 0x1                                            // 0000000128A0: BFC50001
	v_mov_b64_e32 v[40:41], v[32:33]                           // 0000000128A4: 7E503B20
	v_mov_b64_e32 v[38:39], v[30:31]                           // 0000000128A8: 7E4C3B1E
	v_mov_b64_e32 v[36:37], v[28:29]                           // 0000000128AC: 7E483B1C
	v_mov_b64_e32 v[34:35], v[26:27]                           // 0000000128B0: 7E443B1A
	s_wait_loadcnt 0x0                                         // 0000000128B4: BFC00000
	s_delay_alu instid0(VALU_DEP_1)                            // 0000000128B8: BF870001
	v_swmmac_f32_16x16x64_f16 v[34:41], v[18:25], v[2:17], v43 // 0000000128BC: CC650022 1CAE0512
	s_clause 0x1                                               // 0000000128C4: BF850001
	global_store_b128 v42, v[38:41], s[4:5] offset:16          // 0000000128C8: EE074004 13000000 0000102A
	global_store_b128 v42, v[34:37], s[4:5]                    // 0000000128D4: EE074004 11000000 0000002A
	global_load_b64 v[0:1], v0, s[2:3] offset:2048 scale_offset// 0000000128E0: EE054002 00010000 00080000
	s_wait_loadcnt 0x0                                         // 0000000128EC: BFC00000
	v_swmmac_f32_16x16x128_fp8_fp8 v[26:33], v[18:25], v[2:17], v[0:1]// 0000000128F0: CC73001A 1C020512
	s_clause 0x1                                               // 0000000128F8: BF850001
	global_store_b128 v42, v[30:33], s[4:5] offset:1040        // 0000000128FC: EE074004 0F000000 0004102A
	global_store_b128 v42, v[26:29], s[4:5] offset:1024        // 000000012908: EE074004 0D000000 0004002A
	s_endpgm                                                   // 000000012914: BFB00000
	s_nop 0                                                    // 000000012918: BF800000
	s_nop 0                                                    // 00000001291C: BF800000
	s_nop 0                                                    // 000000012920: BF800000
	s_nop 0                                                    // 000000012924: BF800000
	s_nop 0                                                    // 000000012928: BF800000
	s_nop 0                                                    // 00000001292C: BF800000
	s_nop 0                                                    // 000000012930: BF800000
	s_nop 0                                                    // 000000012934: BF800000
	s_nop 0                                                    // 000000012938: BF800000
	s_nop 0                                                    // 00000001293C: BF800000
	s_nop 0                                                    // 000000012940: BF800000
	s_nop 0                                                    // 000000012944: BF800000
	s_nop 0                                                    // 000000012948: BF800000
	s_nop 0                                                    // 00000001294C: BF800000
	s_nop 0                                                    // 000000012950: BF800000
	s_nop 0                                                    // 000000012954: BF800000
	s_nop 0                                                    // 000000012958: BF800000
	s_nop 0                                                    // 00000001295C: BF800000
	s_nop 0                                                    // 000000012960: BF800000
	s_nop 0                                                    // 000000012964: BF800000
	s_nop 0                                                    // 000000012968: BF800000
	s_nop 0                                                    // 00000001296C: BF800000
	s_nop 0                                                    // 000000012970: BF800000
	s_nop 0                                                    // 000000012974: BF800000
	s_nop 0                                                    // 000000012978: BF800000
	s_nop 0                                                    // 00000001297C: BF800000
	s_nop 0                                                    // 000000012980: BF800000
	s_nop 0                                                    // 000000012984: BF800000
	s_nop 0                                                    // 000000012988: BF800000
	s_nop 0                                                    // 00000001298C: BF800000
	s_nop 0                                                    // 000000012990: BF800000
	s_nop 0                                                    // 000000012994: BF800000
	s_nop 0                                                    // 000000012998: BF800000
	s_nop 0                                                    // 00000001299C: BF800000
	s_nop 0                                                    // 0000000129A0: BF800000
	s_nop 0                                                    // 0000000129A4: BF800000
	s_nop 0                                                    // 0000000129A8: BF800000
	s_nop 0                                                    // 0000000129AC: BF800000
	s_nop 0                                                    // 0000000129B0: BF800000
	s_nop 0                                                    // 0000000129B4: BF800000
	s_nop 0                                                    // 0000000129B8: BF800000
	s_nop 0                                                    // 0000000129BC: BF800000
	s_nop 0                                                    // 0000000129C0: BF800000
	s_nop 0                                                    // 0000000129C4: BF800000
	s_nop 0                                                    // 0000000129C8: BF800000
	s_nop 0                                                    // 0000000129CC: BF800000
	s_nop 0                                                    // 0000000129D0: BF800000
	s_nop 0                                                    // 0000000129D4: BF800000
	s_nop 0                                                    // 0000000129D8: BF800000
	s_nop 0                                                    // 0000000129DC: BF800000
	s_nop 0                                                    // 0000000129E0: BF800000
	s_nop 0                                                    // 0000000129E4: BF800000
	s_nop 0                                                    // 0000000129E8: BF800000
	s_nop 0                                                    // 0000000129EC: BF800000
	s_nop 0                                                    // 0000000129F0: BF800000
	s_nop 0                                                    // 0000000129F4: BF800000
	s_nop 0                                                    // 0000000129F8: BF800000
	s_nop 0                                                    // 0000000129FC: BF800000

0000000000012a00 <named_barrier_gfx1250>:
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000012A00: F4004000 F8000000
	v_lshlrev_b32_e32 v2, 2, v0                                // 000000012A08: 30040082
	s_wait_kmcnt 0x0                                           // 000000012A0C: BFC70000
	global_load_b32 v1, v0, s[2:3] scale_offset                // 000000012A10: EE050002 00010001 00000000
	s_wait_xcnt 0x0                                            // 000000012A1C: BFC50000
	s_mov_b32 s2, exec_lo                                      // 000000012A20: BE82007E
	s_wait_loadcnt 0x0                                         // 000000012A24: BFC00000
	v_mad_u32 v1, v1, 3, 1                                     // 000000012A28: D6350001 02050701
	ds_store_b32 v2, v1                                        // 000000012A30: D8340000 00000102
	v_cmpx_lt_u32_e32 63, v0                                   // 000000012A38: 7D9200BF
	s_xor_b32 s2, exec_lo, s2                                  // 000000012A3C: 8D02027E
	s_cbranch_execz 4                                          // 000000012A40: BFA50004 <named_barrier_gfx1250+0x54>
	s_mov_b32 m0, 0x20002                                      // 000000012A44: BEFD00FF 00020002
	s_barrier_signal m0                                        // 000000012A4C: BE804E7D
	s_barrier_wait 1                                           // 000000012A50: BF940001
	s_and_not1_saveexec_b32 s2, s2                             // 000000012A54: BE823002
	s_cbranch_execz 4                                          // 000000012A58: BFA50004 <named_barrier_gfx1250+0x6c>
	s_mov_b32 m0, 0x20001                                      // 000000012A5C: BEFD00FF 00020001
	s_barrier_signal m0                                        // 000000012A64: BE804E7D
	s_barrier_wait 1                                           // 000000012A68: BF940001
	s_or_b32 exec_lo, exec_lo, s2                              // 000000012A6C: 8C7E027E
	v_xor_b32_e32 v1, 32, v0                                   // 000000012A70: 3A0200A0
	s_delay_alu instid0(VALU_DEP_1)                            // 000000012A74: BF870001
	v_lshlrev_b32_e32 v1, 2, v1                                // 000000012A78: 30020282
	ds_load_b32 v1, v1                                         // 000000012A7C: D8D80000 01000001
	s_wait_dscnt 0x0                                           // 000000012A84: BFC60000
	global_store_b32 v0, v1, s[0:1] scale_offset               // 000000012A88: EE068000 00810000 00000000
	s_endpgm                                                   // 000000012A94: BFB00000
	s_nop 0                                                    // 000000012A98: BF800000
	s_nop 0                                                    // 000000012A9C: BF800000
	s_nop 0                                                    // 000000012AA0: BF800000
	s_nop 0                                                    // 000000012AA4: BF800000
	s_nop 0                                                    // 000000012AA8: BF800000
	s_nop 0                                                    // 000000012AAC: BF800000
	s_nop 0                                                    // 000000012AB0: BF800000
	s_nop 0                                                    // 000000012AB4: BF800000
	s_nop 0                                                    // 000000012AB8: BF800000
	s_nop 0                                                    // 000000012ABC: BF800000
	s_nop 0                                                    // 000000012AC0: BF800000
	s_nop 0                                                    // 000000012AC4: BF800000
	s_nop 0                                                    // 000000012AC8: BF800000
	s_nop 0                                                    // 000000012ACC: BF800000
	s_nop 0                                                    // 000000012AD0: BF800000
	s_nop 0                                                    // 000000012AD4: BF800000
	s_nop 0                                                    // 000000012AD8: BF800000
	s_nop 0                                                    // 000000012ADC: BF800000
	s_nop 0                                                    // 000000012AE0: BF800000
	s_nop 0                                                    // 000000012AE4: BF800000
	s_nop 0                                                    // 000000012AE8: BF800000
	s_nop 0                                                    // 000000012AEC: BF800000
	s_nop 0                                                    // 000000012AF0: BF800000
	s_nop 0                                                    // 000000012AF4: BF800000
	s_nop 0                                                    // 000000012AF8: BF800000
	s_nop 0                                                    // 000000012AFC: BF800000

0000000000012b00 <joined_barrier_gfx1250>:
	s_mov_b32 s2, exec_lo                                      // 000000012B00: BE82007E
	v_cmpx_gt_u32_e32 32, v0                                   // 000000012B04: 7D9800A0
	s_cbranch_execz 3                                          // 000000012B08: BFA50003 <joined_barrier_gfx1250+0x18>
	s_mov_b32 m0, 0x30001                                      // 000000012B0C: BEFD00FF 00030001
	s_barrier_init m0                                          // 000000012B14: BE80517D
	s_or_b32 exec_lo, exec_lo, s2                              // 000000012B18: 8C7E027E
	s_mov_b32 m0, 1                                            // 000000012B1C: BEFD0081
	s_barrier_signal -1                                        // 000000012B20: BE804EC1
	s_barrier_wait 0xffff                                      // 000000012B24: BF94FFFF
	s_get_barrier_state s5, m0                                 // 000000012B28: BE85507D
	s_get_barrier_state s6, -1                                 // 000000012B2C: BE8650C1
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000012B30: F4004000 F8000000
	s_mov_b32 s4, exec_lo                                      // 000000012B38: BE84007E
	v_cmpx_eq_u32_e32 0, v0                                    // 000000012B3C: 7D940080
	s_cbranch_execz 7                                          // 000000012B40: BFA50007 <joined_barrier_gfx1250+0x60>
	s_wait_kmcnt 0x0                                           // 000000012B44: BFC70000
	v_dual_mov_b32 v1, 0 :: v_dual_mov_b32 v2, s5              // 000000012B48: CA100080 01020005
	v_mov_b32_e32 v3, s6                                       // 000000012B50: 7E060206
	global_store_b64 v1, v[2:3], s[0:1] offset:528             // 000000012B54: EE06C000 01000000 00021001
	s_wait_xcnt 0x0                                            // 000000012B60: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 000000012B64: 8C7E047E
	s_wait_kmcnt 0x0                                           // 000000012B68: BFC70000
	global_load_b32 v1, v0, s[2:3] scale_offset                // 000000012B6C: EE050002 00010001 00000000
	s_wait_xcnt 0x0                                            // 000000012B78: BFC50000
	s_mov_b32 s2, exec_lo                                      // 000000012B7C: BE82007E
	s_wait_loadcnt 0x0                                         // 000000012B80: BFC00000
	v_dual_add_nc_u32 v2, 5, v1 :: v_dual_lshlrev_b32 v1, 2, v0// 000000012B84: CF411085 00010082 01000002
	ds_store_b32 v1, v2                                        // 000000012B90: D8340000 00000201
	v_cmpx_lt_u32_e32 0x5f, v0                                 // 000000012B98: 7D9200FF 0000005F
	s_xor_b32 s2, exec_lo, s2                                  // 000000012BA0: 8D02027E
	s_cbranch_execz 4                                          // 000000012BA4: BFA50004 <joined_barrier_gfx1250+0xb8>
	v_mov_b32_e32 v1, 7                                        // 000000012BA8: 7E020287
	global_store_b32 v0, v1, s[0:1] scale_offset               // 000000012BAC: EE068000 00810000 00000000
	s_wait_xcnt 0x0                                            // 000000012BB8: BFC50000
	s_and_not1_saveexec_b32 s2, s2                             // 000000012BBC: BE823002
	s_cbranch_execz 17                                         // 000000012BC0: BFA50011 <joined_barrier_gfx1250+0x108>
	v_mov_b32_e32 v2, 0x80                                     // 000000012BC4: 7E0402FF 00000080
	v_cmp_gt_u32_e32 vcc_lo, 64, v0                            // 000000012BCC: 7C9800C0
	s_barrier_join m0                                          // 000000012BD0: BE80527D
	s_barrier_signal m0                                        // 000000012BD4: BE804E7D
	s_barrier_wait 1                                           // 000000012BD8: BF940001
	v_cndmask_b32_e32 v2, 0xffffff00, v2, vcc_lo               // 000000012BDC: 020404FF FFFFFF00
	s_delay_alu instid0(VALU_DEP_1)                            // 000000012BE4: BF870001
	v_add_nc_u32_e32 v1, v1, v2                                // 000000012BE8: 4A020501
	ds_load_b32 v1, v1                                         // 000000012BEC: D8D80000 01000001
	s_wait_dscnt 0x0                                           // 000000012BF4: BFC60000
	global_store_b32 v0, v1, s[0:1] scale_offset               // 000000012BF8: EE068000 00810000 00000000
	s_barrier_leave                                            // 000000012C04: BF950000
	s_wait_kmcnt 0x0                                           // 000000012C08: BFC70000
	s_or_b32 exec_lo, exec_lo, s2                              // 000000012C0C: 8C7E027E
	s_cmp_eq_u32 0, 0                                          // 000000012C10: BF068080
	v_and_b32_e32 v1, 31, v0                                   // 000000012C14: 3602009F
	s_barrier_signal_isfirst -1                                // 000000012C18: BE804FC1
	s_barrier_wait 0xffff                                      // 000000012C1C: BF94FFFF
	s_mov_b32 s3, exec_lo                                      // 000000012C20: BE83007E
	s_cselect_b32 s2, -1, 0                                    // 000000012C24: 980280C1
	v_cmpx_eq_u32_e32 0, v1                                    // 000000012C28: 7D940280
	s_cbranch_execz 9                                          // 000000012C2C: BFA50009 <joined_barrier_gfx1250+0x154>
	v_lshrrev_b32_e32 v0, 3, v0                                // 000000012C30: 32000083
	v_cndmask_b32_e64 v1, 0, 1, s2                             // 000000012C34: D5010001 00090280
	s_delay_alu instid0(VALU_DEP_2)                            // 000000012C3C: BF870002
	v_and_b32_e32 v0, 0x7c, v0                                 // 000000012C40: 360000FF 0000007C
	global_store_b32 v0, v1, s[0:1] offset:512                 // 000000012C48: EE068000 00800000 00020000
	s_endpgm                                                   // 000000012C54: BFB00000
	s_nop 0                                                    // 000000012C58: BF800000
	s_nop 0                                                    // 000000012C5C: BF800000
	s_nop 0                                                    // 000000012C60: BF800000
	s_nop 0                                                    // 000000012C64: BF800000
	s_nop 0                                                    // 000000012C68: BF800000
	s_nop 0                                                    // 000000012C6C: BF800000
	s_nop 0                                                    // 000000012C70: BF800000
	s_nop 0                                                    // 000000012C74: BF800000
	s_nop 0                                                    // 000000012C78: BF800000
	s_nop 0                                                    // 000000012C7C: BF800000
	s_nop 0                                                    // 000000012C80: BF800000
	s_nop 0                                                    // 000000012C84: BF800000
	s_nop 0                                                    // 000000012C88: BF800000
	s_nop 0                                                    // 000000012C8C: BF800000
	s_nop 0                                                    // 000000012C90: BF800000
	s_nop 0                                                    // 000000012C94: BF800000
	s_nop 0                                                    // 000000012C98: BF800000
	s_nop 0                                                    // 000000012C9C: BF800000
	s_nop 0                                                    // 000000012CA0: BF800000
	s_nop 0                                                    // 000000012CA4: BF800000
	s_nop 0                                                    // 000000012CA8: BF800000
	s_nop 0                                                    // 000000012CAC: BF800000
	s_nop 0                                                    // 000000012CB0: BF800000
	s_nop 0                                                    // 000000012CB4: BF800000
	s_nop 0                                                    // 000000012CB8: BF800000
	s_nop 0                                                    // 000000012CBC: BF800000
	s_nop 0                                                    // 000000012CC0: BF800000
	s_nop 0                                                    // 000000012CC4: BF800000
	s_nop 0                                                    // 000000012CC8: BF800000
	s_nop 0                                                    // 000000012CCC: BF800000
	s_nop 0                                                    // 000000012CD0: BF800000
	s_nop 0                                                    // 000000012CD4: BF800000
	s_nop 0                                                    // 000000012CD8: BF800000
	s_nop 0                                                    // 000000012CDC: BF800000
	s_nop 0                                                    // 000000012CE0: BF800000
	s_nop 0                                                    // 000000012CE4: BF800000
	s_nop 0                                                    // 000000012CE8: BF800000
	s_nop 0                                                    // 000000012CEC: BF800000
	s_nop 0                                                    // 000000012CF0: BF800000
	s_nop 0                                                    // 000000012CF4: BF800000
	s_nop 0                                                    // 000000012CF8: BF800000
	s_nop 0                                                    // 000000012CFC: BF800000

0000000000012d00 <wmma_bf16f32_gfx1250>:
	s_clause 0x1                                               // 000000012D00: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000012D04: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 000000012D0C: F4002080 F8000010
	v_lshlrev_b32_e32 v1, 5, v0                                // 000000012D14: 30020085
	s_wait_kmcnt 0x0                                           // 000000012D18: BFC70000
	s_clause 0x5                                               // 000000012D1C: BF850005
	global_load_b128 v[6:9], v1, s[6:7] offset:16              // 000000012D20: EE05C006 00000006 00001001
	global_load_b128 v[2:5], v1, s[6:7]                        // 000000012D2C: EE05C006 00000002 00000001
	global_load_b128 v[14:17], v1, s[2:3] offset:16            // 000000012D38: EE05C002 0000000E 00001001
	global_load_b128 v[10:13], v1, s[2:3]                      // 000000012D44: EE05C002 0000000A 00000001
	global_load_b128 v[22:25], v1, s[2:3] offset:1040          // 000000012D50: EE05C002 00000016 00041001
	global_load_b128 v[18:21], v1, s[2:3] offset:1024          // 000000012D5C: EE05C002 00000012 00040001
	s_wait_loadcnt 0x0                                         // 000000012D68: BFC00000
	v_wmma_bf16f32_16x16x32_bf16 v[26:29], v[2:9], v[10:17], v[18:25]// 000000012D6C: CC64001A 1C4A1502
	global_store_b128 v0, v[26:29], s[4:5] scale_offset        // 000000012D74: EE074004 0D010000 00000000
	s_endpgm                                                   // 000000012D80: BFB00000
	s_nop 0                                                    // 000000012D84: BF800000
	s_nop 0                                                    // 000000012D88: BF800000
	s_nop 0                                                    // 000000012D8C: BF800000
	s_nop 0                                                    // 000000012D90: BF800000
	s_nop 0                                                    // 000000012D94: BF800000
	s_nop 0                                                    // 000000012D98: BF800000
	s_nop 0                                                    // 000000012D9C: BF800000
	s_nop 0                                                    // 000000012DA0: BF800000
	s_nop 0                                                    // 000000012DA4: BF800000
	s_nop 0                                                    // 000000012DA8: BF800000
	s_nop 0                                                    // 000000012DAC: BF800000
	s_nop 0                                                    // 000000012DB0: BF800000
	s_nop 0                                                    // 000000012DB4: BF800000
	s_nop 0                                                    // 000000012DB8: BF800000
	s_nop 0                                                    // 000000012DBC: BF800000
	s_nop 0                                                    // 000000012DC0: BF800000
	s_nop 0                                                    // 000000012DC4: BF800000
	s_nop 0                                                    // 000000012DC8: BF800000
	s_nop 0                                                    // 000000012DCC: BF800000
	s_nop 0                                                    // 000000012DD0: BF800000
	s_nop 0                                                    // 000000012DD4: BF800000
	s_nop 0                                                    // 000000012DD8: BF800000
	s_nop 0                                                    // 000000012DDC: BF800000
	s_nop 0                                                    // 000000012DE0: BF800000
	s_nop 0                                                    // 000000012DE4: BF800000
	s_nop 0                                                    // 000000012DE8: BF800000
	s_nop 0                                                    // 000000012DEC: BF800000
	s_nop 0                                                    // 000000012DF0: BF800000
	s_nop 0                                                    // 000000012DF4: BF800000
	s_nop 0                                                    // 000000012DF8: BF800000
	s_nop 0                                                    // 000000012DFC: BF800000

0000000000012e00 <barrier16_gfx1250>:
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000012E00: F4004000 F8000000
	v_dual_add_nc_u32 v2, 32, v0 :: v_dual_lshlrev_b32 v3, 2, v0// 000000012E08: CF4110A0 00000082 03000002
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000012E14: BF870091
	v_and_b32_e32 v2, 0x7f, v2                                 // 000000012E18: 360404FF 0000007F
	v_lshlrev_b32_e32 v2, 2, v2                                // 000000012E20: 30040482
	s_wait_kmcnt 0x0                                           // 000000012E24: BFC70000
	global_load_b32 v1, v0, s[2:3] scale_offset                // 000000012E28: EE050002 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000012E34: BFC00000
	ds_store_b32 v3, v1                                        // 000000012E38: D8340000 00000103
	s_mov_b32 m0, 0x40010                                      // 000000012E40: BEFD00FF 00040010
	s_barrier_signal m0                                        // 000000012E48: BE804E7D
	s_barrier_wait 1                                           // 000000012E4C: BF940001
	ds_load_b32 v1, v2                                         // 000000012E50: D8D80000 01000002
	s_mov_b32 m0, 0x40010                                      // 000000012E58: BEFD00FF 00040010
	s_barrier_signal m0                                        // 000000012E60: BE804E7D
	s_barrier_wait 1                                           // 000000012E64: BF940001
	s_wait_dscnt 0x0                                           // 000000012E68: BFC60000
	v_lshlrev_b32_e32 v1, 1, v1                                // 000000012E6C: 30020281
	ds_store_b32 v3, v1                                        // 000000012E70: D8340000 00000103
	s_mov_b32 m0, 0x40010                                      // 000000012E78: BEFD00FF 00040010
	s_barrier_signal m0                                        // 000000012E80: BE804E7D
	s_barrier_wait 1                                           // 000000012E84: BF940001
	ds_load_b32 v1, v2                                         // 000000012E88: D8D80000 01000002
	s_wait_dscnt 0x0                                           // 000000012E90: BFC60000
	global_store_b32 v0, v1, s[0:1] scale_offset               // 000000012E94: EE068000 00810000 00000000
	s_endpgm                                                   // 000000012EA0: BFB00000
	s_nop 0                                                    // 000000012EA4: BF800000
	s_nop 0                                                    // 000000012EA8: BF800000
	s_nop 0                                                    // 000000012EAC: BF800000
	s_nop 0                                                    // 000000012EB0: BF800000
	s_nop 0                                                    // 000000012EB4: BF800000
	s_nop 0                                                    // 000000012EB8: BF800000
	s_nop 0                                                    // 000000012EBC: BF800000
	s_nop 0                                                    // 000000012EC0: BF800000
	s_nop 0                                                    // 000000012EC4: BF800000
	s_nop 0                                                    // 000000012EC8: BF800000
	s_nop 0                                                    // 000000012ECC: BF800000
	s_nop 0                                                    // 000000012ED0: BF800000
	s_nop 0                                                    // 000000012ED4: BF800000
	s_nop 0                                                    // 000000012ED8: BF800000
	s_nop 0                                                    // 000000012EDC: BF800000
	s_nop 0                                                    // 000000012EE0: BF800000
	s_nop 0                                                    // 000000012EE4: BF800000
	s_nop 0                                                    // 000000012EE8: BF800000
	s_nop 0                                                    // 000000012EEC: BF800000
	s_nop 0                                                    // 000000012EF0: BF800000
	s_nop 0                                                    // 000000012EF4: BF800000
	s_nop 0                                                    // 000000012EF8: BF800000
	s_nop 0                                                    // 000000012EFC: BF800000

0000000000012f00 <scale_cvt_gfx1250>:
	s_clause 0x1                                               // 000000012F00: BF850001
	s_load_b64 s[2:3], s[0:1], 0x10                            // 000000012F04: F4002080 F8000010
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000012F0C: F4004100 F8000000
	v_mul_u32_u24_e32 v4, 3, v0                                // 000000012F14: 16080083
	v_lshlrev_b32_e32 v29, 5, v0                               // 000000012F18: 303A0085
	s_wait_kmcnt 0x0                                           // 000000012F1C: BFC70000
	s_clause 0x1                                               // 000000012F20: BF850001
	global_load_b32 v1, v0, s[2:3] scale_offset                // 000000012F24: EE050002 00010001 00000000
	global_load_b64 v[2:3], v0, s[6:7] scale_offset            // 000000012F30: EE054006 00010002 00000000
	v_lshlrev_b32_e32 v4, 2, v4                                // 000000012F3C: 30080882
	s_clause 0x1                                               // 000000012F40: BF850001
	global_load_b32 v5, v0, s[6:7] scale_offset                // 000000012F44: EE050006 00010005 00000000
	global_load_b96 v[26:28], v4, s[6:7]                       // 000000012F50: EE058006 0000001A 00000004
	s_wait_loadcnt 0x3                                         // 000000012F5C: BFC00003
	v_and_b32_e32 v1, 0xf0f0f0f, v1                            // 000000012F60: 360202FF 0F0F0F0F
	s_wait_loadcnt 0x2                                         // 000000012F68: BFC00002
	v_and_b32_e32 v3, 0x77777777, v3                           // 000000012F6C: 360606FF 77777777
	v_and_b32_e32 v2, 0x77777777, v2                           // 000000012F74: 360404FF 77777777
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000012F7C: BF870093
	v_add_nc_u32_e32 v1, 0x78787878, v1                        // 000000012F80: 4A0202FF 78787878
	v_cvt_scale_pk8_bf16_fp8 v[18:21], v[2:3], v1 scale_sel:3  // 000000012F88: D6A91812 00020302
	v_cvt_scale_pk8_bf16_fp8 v[22:25], v[2:3], v1 scale_sel:8  // 000000012F90: D6A94016 00020302
	s_wait_loadcnt 0x1                                         // 000000012F98: BFC00001
	s_wait_xcnt 0x0                                            // 000000012F9C: BFC50000
	v_cvt_scale_pk8_f32_fp4 v[2:9], v5, v1 scale_sel:5         // 000000012FA0: D6A12802 00020305
	s_wait_loadcnt 0x0                                         // 000000012FA8: BFC00000
	v_cvt_scale_pk16_f16_fp6 v[10:17], v[26:28], v1 scale_sel:1// 000000012FAC: D6C7080A 0002031A
	s_clause 0x5                                               // 000000012FB4: BF850005
	global_store_b128 v0, v[18:21], s[4:5] scale_offset        // 000000012FB8: EE074004 09010000 00000000
	global_store_b128 v0, v[22:25], s[4:5] offset:512 scale_offset// 000000012FC4: EE074004 0B010000 00020000
	global_store_b128 v29, v[6:9], s[4:5] offset:1040          // 000000012FD0: EE074004 03000000 0004101D
	global_store_b128 v29, v[2:5], s[4:5] offset:1024          // 000000012FDC: EE074004 01000000 0004001D
	global_store_b128 v29, v[14:17], s[4:5] offset:2064        // 000000012FE8: EE074004 07000000 0008101D
	global_store_b128 v29, v[10:13], s[4:5] offset:2048        // 000000012FF4: EE074004 05000000 0008001D
	s_endpgm                                                   // 000000013000: BFB00000
	s_nop 0                                                    // 000000013004: BF800000
	s_nop 0                                                    // 000000013008: BF800000
	s_nop 0                                                    // 00000001300C: BF800000
	s_nop 0                                                    // 000000013010: BF800000
	s_nop 0                                                    // 000000013014: BF800000
	s_nop 0                                                    // 000000013018: BF800000
	s_nop 0                                                    // 00000001301C: BF800000
	s_nop 0                                                    // 000000013020: BF800000
	s_nop 0                                                    // 000000013024: BF800000
	s_nop 0                                                    // 000000013028: BF800000
	s_nop 0                                                    // 00000001302C: BF800000
	s_nop 0                                                    // 000000013030: BF800000
	s_nop 0                                                    // 000000013034: BF800000
	s_nop 0                                                    // 000000013038: BF800000
	s_nop 0                                                    // 00000001303C: BF800000
	s_nop 0                                                    // 000000013040: BF800000
	s_nop 0                                                    // 000000013044: BF800000
	s_nop 0                                                    // 000000013048: BF800000
	s_nop 0                                                    // 00000001304C: BF800000
	s_nop 0                                                    // 000000013050: BF800000
	s_nop 0                                                    // 000000013054: BF800000
	s_nop 0                                                    // 000000013058: BF800000
	s_nop 0                                                    // 00000001305C: BF800000
	s_nop 0                                                    // 000000013060: BF800000
	s_nop 0                                                    // 000000013064: BF800000
	s_nop 0                                                    // 000000013068: BF800000
	s_nop 0                                                    // 00000001306C: BF800000
	s_nop 0                                                    // 000000013070: BF800000
	s_nop 0                                                    // 000000013074: BF800000
	s_nop 0                                                    // 000000013078: BF800000
	s_nop 0                                                    // 00000001307C: BF800000
	s_nop 0                                                    // 000000013080: BF800000
	s_nop 0                                                    // 000000013084: BF800000
	s_nop 0                                                    // 000000013088: BF800000
	s_nop 0                                                    // 00000001308C: BF800000
	s_nop 0                                                    // 000000013090: BF800000
	s_nop 0                                                    // 000000013094: BF800000
	s_nop 0                                                    // 000000013098: BF800000
	s_nop 0                                                    // 00000001309C: BF800000
	s_nop 0                                                    // 0000000130A0: BF800000
	s_nop 0                                                    // 0000000130A4: BF800000
	s_nop 0                                                    // 0000000130A8: BF800000
	s_nop 0                                                    // 0000000130AC: BF800000
	s_nop 0                                                    // 0000000130B0: BF800000
	s_nop 0                                                    // 0000000130B4: BF800000
	s_nop 0                                                    // 0000000130B8: BF800000
	s_nop 0                                                    // 0000000130BC: BF800000
	s_nop 0                                                    // 0000000130C0: BF800000
	s_nop 0                                                    // 0000000130C4: BF800000
	s_nop 0                                                    // 0000000130C8: BF800000
	s_nop 0                                                    // 0000000130CC: BF800000
	s_nop 0                                                    // 0000000130D0: BF800000
	s_nop 0                                                    // 0000000130D4: BF800000
	s_nop 0                                                    // 0000000130D8: BF800000
	s_nop 0                                                    // 0000000130DC: BF800000
	s_nop 0                                                    // 0000000130E0: BF800000
	s_nop 0                                                    // 0000000130E4: BF800000
	s_nop 0                                                    // 0000000130E8: BF800000
	s_nop 0                                                    // 0000000130EC: BF800000
	s_nop 0                                                    // 0000000130F0: BF800000
	s_nop 0                                                    // 0000000130F4: BF800000
	s_nop 0                                                    // 0000000130F8: BF800000
	s_nop 0                                                    // 0000000130FC: BF800000

0000000000013100 <swizzle>:
	s_clause 0x1                                               // 000000013100: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000013104: F4000080 F800002C
	s_load_b32 s4, s[0:1], 0x18                                // 00000001310C: F4000100 F8000018
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 000000013114: 9303FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000001311C: 8B058F72
	s_add_co_i32 s3, s3, 1                                     // 000000013120: 81038103
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000013124: B886199C
	s_mul_i32 s3, ttmp9, s3                                    // 000000013128: 96030375
	v_mov_b32_e32 v2, 0                                        // 00000001312C: 7E040280
	s_add_co_i32 s5, s5, s3                                    // 000000013130: 81050305
	s_wait_kmcnt 0x0                                           // 000000013134: BFC70000
	s_and_b32 s7, s2, 0xffff                                   // 000000013138: 8B07FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000013140: BF068006
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000013144: F4004000 F8000000
	s_cselect_b32 s5, ttmp9, s5                                // 00000001314C: 98050575
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000013150: BF870099
	v_mad_u32 v3, s5, s7, v0                                   // 000000013154: D6350003 04000E05
	v_cmp_gt_i32_e32 vcc_lo, s4, v3                            // 00000001315C: 7C880604
	s_and_saveexec_b32 s4, vcc_lo                              // 000000013160: BE84206A
	s_cbranch_execz 4                                          // 000000013164: BFA50004 <swizzle+0x78>
	s_wait_kmcnt 0x0                                           // 000000013168: BFC70000
	global_load_b32 v2, v3, s[2:3] scale_offset                // 00000001316C: EE050002 00010002 00000003
	s_wait_xcnt 0x0                                            // 000000013178: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 00000001317C: 8C7E047E
	s_wait_loadcnt 0x0                                         // 000000013180: BFC00000
	ds_swizzle_b32 v0, v2 offset:swizzle(BITMASK_PERM,"ppipi") // 000000013184: D8D4141F 00000002
	ds_swizzle_b32 v1, v2 offset:swizzle(BROADCAST,8,3)        // 00000001318C: D8D40078 01000002
	ds_swizzle_b32 v2, v2 offset:swizzle(QUAD_PERM,2,0,3,1)    // 000000013194: D8D48072 02000002
	s_wait_kmcnt 0x0                                           // 00000001319C: BFC70000
	s_and_saveexec_b32 s2, vcc_lo                              // 0000000131A0: BE82206A
	s_cbranch_execz 10                                         // 0000000131A4: BFA5000A <swizzle+0xd0>
	v_lshl_add_u32 v4, v3, 1, v3                               // 0000000131A8: D6460004 040D0303
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000131B0: BF870091
	v_ashrrev_i32_e32 v5, 31, v4                               // 0000000131B4: 340A089F
	v_lshl_add_u64 v[4:5], v[4:5], 2, s[0:1]                   // 0000000131B8: D6520004 00010504
	s_wait_dscnt 0x0                                           // 0000000131C0: BFC60000
	global_store_b96 v[4:5], v[0:2], off                       // 0000000131C4: EE07007C 00000000 00000004
	s_endpgm                                                   // 0000000131D0: BFB00000
	s_code_end                                                 // 0000000131D4: BF9F0000
	s_code_end                                                 // 0000000131D8: BF9F0000
	s_code_end                                                 // 0000000131DC: BF9F0000
	s_code_end                                                 // 0000000131E0: BF9F0000
	s_code_end                                                 // 0000000131E4: BF9F0000
	s_code_end                                                 // 0000000131E8: BF9F0000
	s_code_end                                                 // 0000000131EC: BF9F0000
	s_code_end                                                 // 0000000131F0: BF9F0000
	s_code_end                                                 // 0000000131F4: BF9F0000
	s_code_end                                                 // 0000000131F8: BF9F0000
	s_code_end                                                 // 0000000131FC: BF9F0000
	s_code_end                                                 // 000000013200: BF9F0000
	s_code_end                                                 // 000000013204: BF9F0000
	s_code_end                                                 // 000000013208: BF9F0000
	s_code_end                                                 // 00000001320C: BF9F0000
	s_code_end                                                 // 000000013210: BF9F0000
	s_code_end                                                 // 000000013214: BF9F0000
	s_code_end                                                 // 000000013218: BF9F0000
	s_code_end                                                 // 00000001321C: BF9F0000
	s_code_end                                                 // 000000013220: BF9F0000
	s_code_end                                                 // 000000013224: BF9F0000
	s_code_end                                                 // 000000013228: BF9F0000
	s_code_end                                                 // 00000001322C: BF9F0000
	s_code_end                                                 // 000000013230: BF9F0000
	s_code_end                                                 // 000000013234: BF9F0000
	s_code_end                                                 // 000000013238: BF9F0000
	s_code_end                                                 // 00000001323C: BF9F0000
	s_code_end                                                 // 000000013240: BF9F0000
	s_code_end                                                 // 000000013244: BF9F0000
	s_code_end                                                 // 000000013248: BF9F0000
	s_code_end                                                 // 00000001324C: BF9F0000
	s_code_end                                                 // 000000013250: BF9F0000
	s_code_end                                                 // 000000013254: BF9F0000
	s_code_end                                                 // 000000013258: BF9F0000
	s_code_end                                                 // 00000001325C: BF9F0000
	s_code_end                                                 // 000000013260: BF9F0000
	s_code_end                                                 // 000000013264: BF9F0000
	s_code_end                                                 // 000000013268: BF9F0000
	s_code_end                                                 // 00000001326C: BF9F0000
	s_code_end                                                 // 000000013270: BF9F0000
	s_code_end                                                 // 000000013274: BF9F0000
	s_code_end                                                 // 000000013278: BF9F0000
	s_code_end                                                 // 00000001327C: BF9F0000
	s_code_end                                                 // 000000013280: BF9F0000
	s_code_end                                                 // 000000013284: BF9F0000
	s_code_end                                                 // 000000013288: BF9F0000
	s_code_end                                                 // 00000001328C: BF9F0000
	s_code_end                                                 // 000000013290: BF9F0000
	s_code_end                                                 // 000000013294: BF9F0000
	s_code_end                                                 // 000000013298: BF9F0000
	s_code_end                                                 // 00000001329C: BF9F0000
	s_code_end                                                 // 0000000132A0: BF9F0000
	s_code_end                                                 // 0000000132A4: BF9F0000
	s_code_end                                                 // 0000000132A8: BF9F0000
	s_code_end                                                 // 0000000132AC: BF9F0000
	s_code_end                                                 // 0000000132B0: BF9F0000
	s_code_end                                                 // 0000000132B4: BF9F0000
	s_code_end                                                 // 0000000132B8: BF9F0000
	s_code_end                                                 // 0000000132BC: BF9F0000
	s_code_end                                                 // 0000000132C0: BF9F0000
	s_code_end                                                 // 0000000132C4: BF9F0000
	s_code_end                                                 // 0000000132C8: BF9F0000
	s_code_end                                                 // 0000000132CC: BF9F0000
	s_code_end                                                 // 0000000132D0: BF9F0000
	s_code_end                                                 // 0000000132D4: BF9F0000
	s_code_end                                                 // 0000000132D8: BF9F0000
	s_code_end                                                 // 0000000132DC: BF9F0000
	s_code_end                                                 // 0000000132E0: BF9F0000
	s_code_end                                                 // 0000000132E4: BF9F0000
	s_code_end                                                 // 0000000132E8: BF9F0000
	s_code_end                                                 // 0000000132EC: BF9F0000
	s_code_end                                                 // 0000000132F0: BF9F0000
	s_code_end                                                 // 0000000132F4: BF9F0000
	s_code_end                                                 // 0000000132F8: BF9F0000
	s_code_end                                                 // 0000000132FC: BF9F0000
	s_code_end                                                 // 000000013300: BF9F0000
	s_code_end                                                 // 000000013304: BF9F0000
	s_code_end                                                 // 000000013308: BF9F0000
	s_code_end                                                 // 00000001330C: BF9F0000
	s_code_end                                                 // 000000013310: BF9F0000
	s_code_end                                                 // 000000013314: BF9F0000
	s_code_end                                                 // 000000013318: BF9F0000
	s_code_end                                                 // 00000001331C: BF9F0000
	s_code_end                                                 // 000000013320: BF9F0000
	s_code_end                                                 // 000000013324: BF9F0000
	s_code_end                                                 // 000000013328: BF9F0000
	s_code_end                                                 // 00000001332C: BF9F0000
	s_code_end                                                 // 000000013330: BF9F0000
	s_code_end                                                 // 000000013334: BF9F0000
	s_code_end                                                 // 000000013338: BF9F0000
	s_code_end                                                 // 00000001333C: BF9F0000
	s_code_end                                                 // 000000013340: BF9F0000
	s_code_end                                                 // 000000013344: BF9F0000
	s_code_end                                                 // 000000013348: BF9F0000
	s_code_end                                                 // 00000001334C: BF9F0000
	s_code_end                                                 // 000000013350: BF9F0000
	s_code_end                                                 // 000000013354: BF9F0000
	s_code_end                                                 // 000000013358: BF9F0000
	s_code_end                                                 // 00000001335C: BF9F0000
	s_code_end                                                 // 000000013360: BF9F0000
	s_code_end                                                 // 000000013364: BF9F0000
	s_code_end                                                 // 000000013368: BF9F0000
	s_code_end                                                 // 00000001336C: BF9F0000
	s_code_end                                                 // 000000013370: BF9F0000
	s_code_end                                                 // 000000013374: BF9F0000
	s_code_end                                                 // 000000013378: BF9F0000
	s_code_end                                                 // 00000001337C: BF9F0000
