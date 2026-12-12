
/data/gfx1250/features.co:	file format elf64-amdgpu

Disassembly of section .text:

000000000000a100 <shfl_down_sum>:
	s_clause 0x1                                               // 00000000A100: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000000A104: F4000080 F800002C
	s_load_b32 s4, s[0:1], 0x18                                // 00000000A10C: F4000100 F8000018
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 00000000A114: 9303FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000000A11C: 8B058F72
	s_add_co_i32 s3, s3, 1                                     // 00000000A120: 81038103
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000A124: B886199C
	s_mul_i32 s3, ttmp9, s3                                    // 00000000A128: 96030375
	v_mov_b32_e32 v2, 0                                        // 00000000A12C: 7E040280
	s_add_co_i32 s5, s5, s3                                    // 00000000A130: 81050305
	s_wait_kmcnt 0x0                                           // 00000000A134: BFC70000
	s_and_b32 s7, s2, 0xffff                                   // 00000000A138: 8B07FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000000A140: BF068006
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000000A144: F4004000 F8000000
	s_cselect_b32 s5, ttmp9, s5                                // 00000000A14C: 98050575
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A150: BF870099
	v_mad_u32 v1, s5, s7, v0                                   // 00000000A154: D6350001 04000E05
	v_cmp_gt_i32_e32 vcc_lo, s4, v1                            // 00000000A15C: 7C880204
	s_and_saveexec_b32 s4, vcc_lo                              // 00000000A160: BE84206A
	s_cbranch_execz 4                                          // 00000000A164: BFA50004 <shfl_down_sum+0x78>
	s_wait_kmcnt 0x0                                           // 00000000A168: BFC70000
	global_load_b32 v2, v1, s[2:3] scale_offset                // 00000000A16C: EE050002 00010002 00000001
	s_wait_xcnt 0x0                                            // 00000000A178: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 00000000A17C: 8C7E047E
	v_mbcnt_lo_u32_b32 v3, -1, 0                               // 00000000A180: D71F0003 000100C1
	s_wait_kmcnt 0x0                                           // 00000000A188: BFC70000
	s_mov_b32 s2, exec_lo                                      // 00000000A18C: BE82007E
	v_and_b32_e32 v0, 31, v0                                   // 00000000A190: 3600009F
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000A194: BF870002
	v_lshl_or_b32 v4, v3, 2, 64                                // 00000000A198: D6560004 03010503
	v_cmp_gt_u32_e32 vcc_lo, 24, v3                            // 00000000A1A0: 7C980698
	s_wait_loadcnt 0x0                                         // 00000000A1A4: BFC00000
	ds_bpermute_b32 v4, v4, v2                                 // 00000000A1A8: DACC0000 04000204
	v_cndmask_b32_e64 v5, 0, 8, vcc_lo                         // 00000000A1B0: D5010005 01A91080
	v_cmp_gt_u32_e32 vcc_lo, 28, v3                            // 00000000A1B8: 7C98069C
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000A1BC: BF870002
	v_add_lshl_u32 v5, v5, v3, 2                               // 00000000A1C0: D6470005 020A0705
	s_wait_dscnt 0x0                                           // 00000000A1C8: BFC60000
	v_add_nc_u32_e32 v2, v4, v2                                // 00000000A1CC: 4A040504
	ds_bpermute_b32 v4, v5, v2                                 // 00000000A1D0: DACC0000 04000205
	v_cndmask_b32_e64 v5, 0, 4, vcc_lo                         // 00000000A1D8: D5010005 01A90880
	v_cmp_gt_u32_e32 vcc_lo, 30, v3                            // 00000000A1E0: 7C98069E
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000A1E4: BF870002
	v_add_lshl_u32 v5, v5, v3, 2                               // 00000000A1E8: D6470005 020A0705
	s_wait_dscnt 0x0                                           // 00000000A1F0: BFC60000
	v_add_nc_u32_e32 v2, v4, v2                                // 00000000A1F4: 4A040504
	ds_bpermute_b32 v4, v5, v2                                 // 00000000A1F8: DACC0000 04000205
	v_cndmask_b32_e64 v5, 0, 2, vcc_lo                         // 00000000A200: D5010005 01A90480
	v_cmp_ne_u32_e32 vcc_lo, 31, v3                            // 00000000A208: 7C9A069F
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 00000000A20C: BF8700B2
	v_add_lshl_u32 v5, v5, v3, 2                               // 00000000A210: D6470005 020A0705
	v_add_co_ci_u32_e64 v3, null, 0, v3, vcc_lo                // 00000000A218: D5207C03 01AA0680
	s_wait_dscnt 0x0                                           // 00000000A220: BFC60000
	v_dual_lshlrev_b32 v3, 2, v3 :: v_dual_add_nc_u32 v2, v4, v2// 00000000A224: CF450082 00030104 02000203
	ds_bpermute_b32 v4, v5, v2                                 // 00000000A230: DACC0000 04000205
	s_wait_dscnt 0x0                                           // 00000000A238: BFC60000
	v_add_nc_u32_e32 v2, v4, v2                                // 00000000A23C: 4A040504
	ds_bpermute_b32 v3, v3, v2                                 // 00000000A240: DACC0000 03000203
	v_cmpx_eq_u32_e32 0, v0                                    // 00000000A248: 7D940080
	s_cbranch_execz 12                                         // 00000000A24C: BFA5000C <shfl_down_sum+0x180>
	v_ashrrev_i32_e32 v0, 31, v1                               // 00000000A250: 3400029F
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000A254: BF8700A1
	v_lshrrev_b32_e32 v0, 27, v0                               // 00000000A258: 3200009B
	s_wait_dscnt 0x0                                           // 00000000A25C: BFC60000
	v_dual_add_nc_u32 v0, v1, v0 :: v_dual_add_nc_u32 v1, v3, v2// 00000000A260: CF410101 00000103 01000200
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A26C: BF870001
	v_ashrrev_i32_e32 v0, 5, v0                                // 00000000A270: 34000085
	global_store_b32 v0, v1, s[0:1] scale_offset               // 00000000A274: EE068000 00810000 00000000
	s_endpgm                                                   // 00000000A280: BFB00000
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
	s_clause 0x1                                               // 00000000A300: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000000A304: F4000080 F800002C
	s_load_b32 s8, s[0:1], 0x18                                // 00000000A30C: F4000200 F8000018
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 00000000A314: 9303FF72 0004000C
	s_and_b32 s4, ttmp6, 15                                    // 00000000A31C: 8B048F72
	s_add_co_i32 s3, s3, 1                                     // 00000000A320: 81038103
	s_getreg_b32 s5, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000A324: B885199C
	s_mul_i32 s3, ttmp9, s3                                    // 00000000A328: 96030375
	v_mov_b32_e32 v1, 0                                        // 00000000A32C: 7E020280
	s_add_co_i32 s3, s4, s3                                    // 00000000A330: 81030304
	s_wait_kmcnt 0x0                                           // 00000000A334: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000000A338: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s5, 0                                         // 00000000A340: BF068005
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000A344: F4004100 F8000000
	s_wait_xcnt 0x0                                            // 00000000A34C: BFC50000
	s_cselect_b32 s0, ttmp9, s3                                // 00000000A350: 98000375
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A354: BF870099
	v_mad_u32 v0, s0, s2, v0                                   // 00000000A358: D6350000 04000400
	v_cmp_gt_i32_e32 vcc_lo, s8, v0                            // 00000000A360: 7C880008
	s_and_saveexec_b32 s0, vcc_lo                              // 00000000A364: BE80206A
	s_cbranch_execz 4                                          // 00000000A368: BFA50004 <shfl_xor_sum+0x7c>
	s_wait_kmcnt 0x0                                           // 00000000A36C: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 00000000A370: EE050006 00010001 00000000
	s_wait_xcnt 0x0                                            // 00000000A37C: BFC50000
	s_or_b32 exec_lo, exec_lo, s0                              // 00000000A380: 8C7E007E
	v_mbcnt_lo_u32_b32 v2, -1, 0                               // 00000000A384: D71F0002 000100C1
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000A38C: BF8700A1
	v_xor_b32_e32 v4, 2, v2                                    // 00000000A390: 3A080482
	v_xor_b32_e32 v3, 1, v2                                    // 00000000A394: 3A060481
	v_cmp_gt_i32_e64 s0, 32, v3                                // 00000000A398: D4440000 000206A0
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000A3A0: BF870211
	v_cndmask_b32_e64 v3, v2, v3, s0                           // 00000000A3A4: D5010003 00020702
	v_cmp_gt_i32_e64 s0, 32, v4                                // 00000000A3AC: D4440000 000208A0
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A3B4: BF870091
	v_cndmask_b32_e64 v4, v2, v4, s0                           // 00000000A3B8: D5010004 00020902
	v_dual_lshlrev_b32 v4, 2, v4 :: v_dual_lshlrev_b32 v3, 2, v3// 00000000A3C0: CF451082 00040082 03000304
	s_wait_loadcnt 0x0                                         // 00000000A3CC: BFC00000
	ds_bpermute_b32 v3, v3, v1                                 // 00000000A3D0: DACC0000 03000103
	s_wait_dscnt 0x0                                           // 00000000A3D8: BFC60000
	v_add_nc_u32_e32 v1, v3, v1                                // 00000000A3DC: 4A020303
	ds_bpermute_b32 v3, v4, v1                                 // 00000000A3E0: DACC0000 03000104
	v_xor_b32_e32 v4, 4, v2                                    // 00000000A3E8: 3A080484
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000A3EC: BF8700A1
	v_cmp_gt_i32_e64 s0, 32, v4                                // 00000000A3F0: D4440000 000208A0
	s_wait_dscnt 0x0                                           // 00000000A3F8: BFC60000
	v_dual_cndmask_b32 v4, v2, v4, s0 :: v_dual_add_nc_u32 v1, v3, v1// 00000000A3FC: CF250102 00040103 01000104
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_3) | instid1(VALU_DEP_1)// 00000000A408: BF8700C1
	v_lshlrev_b32_e32 v4, 2, v4                                // 00000000A40C: 30080882
	ds_bpermute_b32 v3, v4, v1                                 // 00000000A410: DACC0000 03000104
	s_wait_dscnt 0x0                                           // 00000000A418: BFC60000
	v_dual_add_nc_u32 v1, v3, v1 :: v_dual_bitop2_b32 v4, 8, v2 bitop3:0x14// 00000000A41C: CF412103 00010088 04140201
	v_cmp_gt_i32_e64 s0, 32, v4                                // 00000000A428: D4440000 000208A0
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A430: BF870091
	v_cndmask_b32_e64 v4, v2, v4, s0                           // 00000000A434: D5010004 00020902
	v_lshlrev_b32_e32 v4, 2, v4                                // 00000000A43C: 30080882
	ds_bpermute_b32 v3, v4, v1                                 // 00000000A440: DACC0000 03000104
	v_xor_b32_e32 v4, 16, v2                                   // 00000000A448: 3A080490
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A44C: BF870091
	v_cmp_gt_i32_e64 s0, 32, v4                                // 00000000A450: D4440000 000208A0
	v_cndmask_b32_e64 v2, v2, v4, s0                           // 00000000A458: D5010002 00020902
	s_wait_dscnt 0x0                                           // 00000000A460: BFC60000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A464: BF870001
	v_dual_lshlrev_b32 v2, 2, v2 :: v_dual_add_nc_u32 v1, v3, v1// 00000000A468: CF450082 00020103 01000102
	ds_bpermute_b32 v2, v2, v1                                 // 00000000A474: DACC0000 02000102
	s_and_saveexec_b32 s0, vcc_lo                              // 00000000A47C: BE80206A
	s_cbranch_execz 6                                          // 00000000A480: BFA50006 <shfl_xor_sum+0x19c>
	s_wait_dscnt 0x0                                           // 00000000A484: BFC60000
	v_add_nc_u32_e32 v1, v2, v1                                // 00000000A488: 4A020302
	s_wait_kmcnt 0x0                                           // 00000000A48C: BFC70000
	global_store_b32 v0, v1, s[4:5] scale_offset               // 00000000A490: EE068004 00810000 00000000
	s_endpgm                                                   // 00000000A49C: BFB00000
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
	s_clause 0x1                                               // 00000000A500: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000000A504: F4000080 F800002C
	s_load_b32 s4, s[0:1], 0x18                                // 00000000A50C: F4000100 F8000018
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 00000000A514: 9303FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000000A51C: 8B058F72
	s_add_co_i32 s3, s3, 1                                     // 00000000A520: 81038103
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000A524: B886199C
	s_mul_i32 s3, ttmp9, s3                                    // 00000000A528: 96030375
	v_mov_b32_e32 v2, 0                                        // 00000000A52C: 7E040280
	s_add_co_i32 s5, s5, s3                                    // 00000000A530: 81050305
	s_wait_kmcnt 0x0                                           // 00000000A534: BFC70000
	s_and_b32 s7, s2, 0xffff                                   // 00000000A538: 8B07FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000000A540: BF068006
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000000A544: F4004000 F8000000
	s_cselect_b32 s5, ttmp9, s5                                // 00000000A54C: 98050575
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A550: BF870099
	v_mad_u32 v1, s5, s7, v0                                   // 00000000A554: D6350001 04000E05
	v_cmp_gt_i32_e32 vcc_lo, s4, v1                            // 00000000A55C: 7C880204
	s_and_saveexec_b32 s4, vcc_lo                              // 00000000A560: BE84206A
	s_cbranch_execz 4                                          // 00000000A564: BFA50004 <shfl_index+0x78>
	s_wait_kmcnt 0x0                                           // 00000000A568: BFC70000
	global_load_b32 v2, v1, s[2:3] scale_offset                // 00000000A56C: EE050002 00010002 00000001
	s_wait_xcnt 0x0                                            // 00000000A578: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 00000000A57C: 8C7E047E
	v_mad_u32_u24 v0, v0, 7, 3                                 // 00000000A580: D60B0000 020D0F00
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A588: BF870091
	v_and_b32_e32 v0, 31, v0                                   // 00000000A58C: 3600009F
	v_lshlrev_b32_e32 v0, 2, v0                                // 00000000A590: 30000082
	s_wait_loadcnt 0x0                                         // 00000000A594: BFC00000
	ds_bpermute_b32 v0, v0, v2                                 // 00000000A598: DACC0000 00000200
	s_wait_kmcnt 0x0                                           // 00000000A5A0: BFC70000
	s_and_saveexec_b32 s2, vcc_lo                              // 00000000A5A4: BE82206A
	s_cbranch_execz 4                                          // 00000000A5A8: BFA50004 <shfl_index+0xbc>
	s_wait_dscnt 0x0                                           // 00000000A5AC: BFC60000
	global_store_b32 v1, v0, s[0:1] scale_offset               // 00000000A5B0: EE068000 00010000 00000001
	s_endpgm                                                   // 00000000A5BC: BFB00000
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
	s_clause 0x2                                               // 00000000A600: BF850002
	s_load_b32 s2, s[0:1], 0x2c                                // 00000000A604: F4000080 F800002C
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000A60C: F4004100 F8000000
	s_load_b32 s3, s[0:1], 0x18                                // 00000000A614: F40000C0 F8000018
	s_wait_xcnt 0x0                                            // 00000000A61C: BFC50000
	s_bfe_u32 s0, ttmp6, 0x4000c                               // 00000000A620: 9300FF72 0004000C
	s_and_b32 s1, ttmp6, 15                                    // 00000000A628: 8B018F72
	s_add_co_i32 s0, s0, 1                                     // 00000000A62C: 81008100
	s_getreg_b32 s8, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000A630: B888199C
	s_mul_i32 s0, ttmp9, s0                                    // 00000000A634: 96000075
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000000A638: BF8704D9
	s_add_co_i32 s1, s1, s0                                    // 00000000A63C: 81010001
	s_wait_kmcnt 0x0                                           // 00000000A640: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000000A644: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s8, 0                                         // 00000000A64C: BF068008
	s_cselect_b32 s0, ttmp9, s1                                // 00000000A650: 98000175
	v_mad_u32 v1, s0, s2, v0                                   // 00000000A654: D6350001 04000400
	s_mov_b32 s0, 0                                            // 00000000A65C: BE800080
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A660: BF870001
	v_cmp_gt_i32_e32 vcc_lo, s3, v1                            // 00000000A664: 7C880203
	s_and_saveexec_b32 s1, vcc_lo                              // 00000000A668: BE81206A
	s_cbranch_execz 9                                          // 00000000A66C: BFA50009 <ballot_count+0x94>
	global_load_b32 v2, v1, s[6:7] scale_offset                // 00000000A670: EE050006 00010002 00000001
	s_wait_loadcnt 0x0                                         // 00000000A67C: BFC00000
	v_and_b32_e32 v2, 1, v2                                    // 00000000A680: 36040481
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A684: BF870001
	v_cmp_eq_u32_e64 s0, 1, v2                                 // 00000000A688: D44A0000 00020481
	s_and_b32 s0, s0, exec_lo                                  // 00000000A690: 8B007E00
	s_or_b32 exec_lo, exec_lo, s1                              // 00000000A694: 8C7E017E
	v_cndmask_b32_e64 v2, 0, 1, s0                             // 00000000A698: D5010002 00010280
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A6A0: BF870001
	v_cmp_ne_u32_e64 s0, 0, v2                                 // 00000000A6A4: D44D0000 00020480
	s_and_saveexec_b32 s1, vcc_lo                              // 00000000A6AC: BE81206A
	s_cbranch_execz 13                                         // 00000000A6B0: BFA5000D <ballot_count+0xe8>
	v_and_b32_e32 v0, 31, v0                                   // 00000000A6B4: 3600009F
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000A6B8: BF8700A1
	v_bfe_u32 v0, s0, 0, v0                                    // 00000000A6BC: D6100000 04010000
	s_bcnt1_i32_b32 s0, s0                                     // 00000000A6C4: BE801800
	v_bcnt_u32_b32 v0, v0, 0                                   // 00000000A6C8: D71E0000 00010100
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A6D0: BF870001
	v_lshl_or_b32 v0, s0, 16, v0                               // 00000000A6D4: D6560000 04012000
	global_store_b32 v1, v0, s[4:5] scale_offset               // 00000000A6DC: EE068004 00010000 00000001
	s_endpgm                                                   // 00000000A6E8: BFB00000
	s_nop 0                                                    // 00000000A6EC: BF800000
	s_nop 0                                                    // 00000000A6F0: BF800000
	s_nop 0                                                    // 00000000A6F4: BF800000
	s_nop 0                                                    // 00000000A6F8: BF800000
	s_nop 0                                                    // 00000000A6FC: BF800000

000000000000a700 <packed_f32>:
	s_clause 0x1                                               // 00000000A700: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000000A704: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000000A70C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000000A714: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000000A71C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000000A720: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000A724: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000000A728: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000000A72C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000000A730: 81050405
	s_wait_kmcnt 0x0                                           // 00000000A734: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000000A738: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000000A740: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000000A744: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000000A748: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000000A74C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 1                               // 00000000A750: D6470000 02060004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A758: BF870091
	v_or_b32_e32 v1, 1, v0                                     // 00000000A75C: 38020081
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000000A760: D4C4007E 00020203
	s_cbranch_execz 27                                         // 00000000A768: BFA5001B <packed_f32+0xd8>
	s_clause 0x1                                               // 00000000A76C: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000A770: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000A778: F4002080 F8000010
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000A780: 3402009F
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000A784: BF8700A1
	v_lshlrev_b64_e32 v[0:1], 2, v[0:1]                        // 00000000A788: 3E000082
	s_wait_kmcnt 0x0                                           // 00000000A78C: BFC70000
	v_add_nc_u64_e32 v[2:3], s[6:7], v[0:1]                    // 00000000A790: 50040006
	v_add_nc_u64_e32 v[4:5], s[2:3], v[0:1]                    // 00000000A794: 50080002
	v_add_nc_u64_e32 v[0:1], s[4:5], v[0:1]                    // 00000000A798: 50000004
	global_load_b64 v[6:7], v[2:3], off                        // 00000000A79C: EE05407C 00000006 00000002
	global_load_b64 v[8:9], v[4:5], off                        // 00000000A7A8: EE05407C 00000008 00000004
	s_wait_loadcnt 0x0                                         // 00000000A7B4: BFC00000
	v_pk_fma_f32 v[2:3], v[6:7], v[8:9], v[6:7]                // 00000000A7B8: CC1F4002 1C1A1106
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A7C0: BF870001
	v_pk_add_f32 v[2:3], v[8:9], v[2:3]                        // 00000000A7C4: CC294002 18020508
	global_store_b64 v[0:1], v[2:3], off                       // 00000000A7CC: EE06C07C 01000000 00000000
	s_endpgm                                                   // 00000000A7D8: BFB00000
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
	s_clause 0x1                                               // 00000000A800: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000000A804: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000000A80C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000000A814: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000000A81C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000000A820: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000A824: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000000A828: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000000A82C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000000A830: 81050405
	s_wait_kmcnt 0x0                                           // 00000000A834: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000000A838: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000000A840: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000000A844: 98040575
	v_mad_u32 v0, s4, s2, v0                                   // 00000000A848: D6350000 04000404
	s_mov_b32 s2, exec_lo                                      // 00000000A850: BE82007E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A854: BF870001
	v_cmpx_gt_i32_e64 s3, v0                                   // 00000000A858: D4C4007E 00020003
	s_cbranch_execz 80                                         // 00000000A860: BFA50050 <divide+0x1a4>
	s_clause 0x1                                               // 00000000A864: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000A868: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000A870: F4002080 F8000010
	s_wait_kmcnt 0x0                                           // 00000000A878: BFC70000
	s_clause 0x1                                               // 00000000A87C: BF850001
	global_load_b32 v2, v0, s[6:7] scale_offset                // 00000000A880: EE050006 00010002 00000000
	global_load_b32 v3, v0, s[2:3] scale_offset                // 00000000A88C: EE050002 00010003 00000000
	s_wait_loadcnt 0x1                                         // 00000000A898: BFC00001
	v_mul_f32_e64 v4, 0x4f800000, |v2|                         // 00000000A89C: D5080204 000204FF 4F800000
	s_wait_loadcnt 0x0                                         // 00000000A8A8: BFC00000
	v_div_scale_f32 v1, null, v3, v3, v2                       // 00000000A8AC: D6FC7C01 040A0703
	v_cmp_gt_f32_e64 s0, 0xf800000, |v2|                       // 00000000A8B4: D4140200 000204FF 0F800000
	v_div_scale_f32 v8, vcc_lo, v2, v3, v2                     // 00000000A8C0: D6FC6A08 040A0702
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000A8C8: BF870113
	v_rcp_f32_e32 v5, v1                                       // 00000000A8CC: 7E0A5501
	v_cndmask_b32_e64 v4, |v2|, v4, s0                         // 00000000A8D0: D5010104 00020902
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(TRANS32_DEP_2)// 00000000A8D8: BF870311
	v_sqrt_f32_e32 v6, v4                                      // 00000000A8DC: 7E0C6704
	v_fma_f32 v7, -v1, v5, 1.0                                 // 00000000A8E0: D6130007 23CA0B01
	s_delay_alu instid0(TRANS32_DEP_1) | instid1(VALU_DEP_1)   // 00000000A8E8: BF870085
	v_dual_fmac_f32 v5, v7, v5 :: v_dual_add_nc_u32 v7, -1, v6 // 00000000A8EC: CF010107 000500C1 07000605
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A8F8: BF870091
	v_dual_mul_f32 v10, v8, v5 :: v_dual_add_nc_u32 v9, 1, v6  // 00000000A8FC: C8E00B08 0A080C81
	v_dual_fma_f32 v11, -v7, v6, v4 :: v_dual_fma_f32 v12, -v9, v6, v4// 00000000A904: CF4D3107 04061309 0C04060B
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A910: BF870091
	v_cmp_ge_f32_e64 s1, 0, v11                                // 00000000A914: D4160001 00021680
	v_dual_fma_f32 v13, -v1, v10, v8 :: v_dual_cndmask_b32 v6, v6, v7, s1// 00000000A91C: CF4C9101 080A0306 0601070D
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000A928: BF870113
	v_cmp_lt_f32_e64 s1, 0, v12                                // 00000000A92C: D4110001 00021880
	v_dual_lshlrev_b32 v0, 1, v0 :: v_dual_fmac_f32 v10, v13, v5// 00000000A934: CF440081 0000010D 0A000500
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A940: BF870091
	v_dual_cndmask_b32 v6, v6, v9, s1 :: v_dual_fma_f32 v7, -v1, v10, v8// 00000000A944: CF253106 01091101 07080A06
	v_dual_mul_f32 v8, 0x37800000, v6 :: v_dual_ashrrev_i32 v1, 31, v0// 00000000A950: C8EC0CFF 0800009F 37800000
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_3)// 00000000A95C: BF8701A2
	v_div_fmas_f32 v5, v7, v5, v10                             // 00000000A960: D6370005 042A0B07
	v_cmp_class_f32_e64 vcc_lo, v4, 0x260                      // 00000000A968: D47E006A 0001FF04 00000260
	v_lshl_add_u64 v[0:1], v[0:1], 2, s[4:5]                   // 00000000A974: D6520000 00110500
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000A97C: BF870214
	v_cndmask_b32_e64 v6, v6, v8, s0                           // 00000000A980: D5010006 00021106
	v_div_fixup_f32 v2, v5, v3, v2                             // 00000000A988: D6270002 040A0705
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000A990: BF870002
	v_cndmask_b32_e32 v3, v6, v4, vcc_lo                       // 00000000A994: 02060906
	global_store_b64 v[0:1], v[2:3], off                       // 00000000A998: EE06C07C 01000000 00000000
	s_endpgm                                                   // 00000000A9A4: BFB00000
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
	s_clause 0x1                                               // 00000000AA00: BF850001
	s_load_b32 s4, s[0:1], 0x2c                                // 00000000AA04: F4000100 F800002C
	s_load_b32 s2, s[0:1], 0x18                                // 00000000AA0C: F4000080 F8000018
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 00000000AA14: 9303FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000000AA1C: 8B058F72
	s_add_co_i32 s3, s3, 1                                     // 00000000AA20: 81038103
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000AA24: B886199C
	s_mul_i32 s3, ttmp9, s3                                    // 00000000AA28: 96030375
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000000AA2C: BF8704D9
	s_add_co_i32 s5, s5, s3                                    // 00000000AA30: 81050305
	s_cmp_eq_u32 s6, 0                                         // 00000000AA34: BF068006
	s_cselect_b32 s3, ttmp9, s5                                // 00000000AA38: 98030575
	s_wait_kmcnt 0x0                                           // 00000000AA3C: BFC70000
	s_and_b32 s4, s4, 0xffff                                   // 00000000AA40: 8B04FF04 0000FFFF
	v_mad_u32 v0, s3, s4, v0                                   // 00000000AA48: D6350000 04000803
	s_mov_b32 s4, exec_lo                                      // 00000000AA50: BE84007E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000AA54: BF870001
	v_cmpx_gt_i32_e64 s2, v0                                   // 00000000AA58: D4C4007E 00020002
	s_cbranch_execz 20                                         // 00000000AA60: BFA50014 <count_zeros+0xb4>
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000AA64: F4004100 F8000000
	s_add_co_i32 s2, s2, s3                                    // 00000000AA6C: 81020302
	s_wait_xcnt 0x0                                            // 00000000AA70: BFC50000
	s_clz_i32_u32 s0, s2                                       // 00000000AA74: BE800A02
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(VALU_DEP_1)// 00000000AA78: BF8700D9
	s_min_u32 s0, s0, 32                                       // 00000000AA7C: 8980A000
	s_wait_kmcnt 0x0                                           // 00000000AA80: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 00000000AA84: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 00000000AA90: BFC00000
	v_clz_i32_u32_e32 v1, v1                                   // 00000000AA94: 7E027301
	v_min_u32_e32 v1, 32, v1                                   // 00000000AA98: 260202A0
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000AA9C: BF870001
	v_lshl_or_b32 v1, v1, 8, s0                                // 00000000AAA0: D6560001 00011101
	global_store_b32 v0, v1, s[4:5] scale_offset               // 00000000AAA8: EE068004 00810000 00000000
	s_endpgm                                                   // 00000000AAB4: BFB00000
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
	s_clause 0x1                                               // 00000000AB00: BF850001
	s_load_b32 s5, s[0:1], 0x2c                                // 00000000AB04: F4000140 F800002C
	s_load_b32 s6, s[0:1], 0x18                                // 00000000AB0C: F4000180 F8000018
	s_bfe_u32 s2, ttmp6, 0x4000c                               // 00000000AB14: 9302FF72 0004000C
	s_and_b32 s3, ttmp6, 15                                    // 00000000AB1C: 8B038F72
	s_add_co_i32 s2, s2, 1                                     // 00000000AB20: 81028102
	s_getreg_b32 s4, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000AB24: B884199C
	s_mul_i32 s2, ttmp9, s2                                    // 00000000AB28: 96020275
	v_mov_b32_e32 v1, 0                                        // 00000000AB2C: 7E020280
	s_add_co_i32 s7, s3, s2                                    // 00000000AB30: 81070203
	s_cmp_eq_u32 s4, 0                                         // 00000000AB34: BF068004
	s_wait_xcnt 0x0                                            // 00000000AB38: BFC50000
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000000AB3C: F4004000 F8000000
	s_cselect_b32 s4, ttmp9, s7                                // 00000000AB44: 98040775
	s_wait_kmcnt 0x0                                           // 00000000AB48: BFC70000
	s_and_b32 s5, s5, 0xffff                                   // 00000000AB4C: 8B05FF05 0000FFFF
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000AB54: BF870099
	v_mad_u32 v2, s4, s5, v0                                   // 00000000AB58: D6350002 04000A04
	v_cmp_gt_i32_e32 vcc_lo, s6, v2                            // 00000000AB60: 7C880406
	s_and_saveexec_b32 s6, vcc_lo                              // 00000000AB64: BE86206A
	s_cbranch_execz 3                                          // 00000000AB68: BFA50003 <block_sum+0x78>
	global_load_b32 v1, v2, s[2:3] scale_offset                // 00000000AB6C: EE050002 00010001 00000002
	s_wait_xcnt 0x0                                            // 00000000AB78: BFC50000
	s_or_b32 exec_lo, exec_lo, s6                              // 00000000AB7C: 8C7E067E
	v_mbcnt_lo_u32_b32 v2, -1, 0                               // 00000000AB80: D71F0002 000100C1
	s_mov_b32 s2, exec_lo                                      // 00000000AB88: BE82007E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000AB8C: BF870001
	v_lshl_or_b32 v3, v2, 2, 64                                // 00000000AB90: D6560003 03010502
	v_cmp_gt_u32_e32 vcc_lo, 24, v2                            // 00000000AB98: 7C980498
	s_wait_loadcnt 0x0                                         // 00000000AB9C: BFC00000
	ds_bpermute_b32 v3, v3, v1                                 // 00000000ABA0: DACC0000 03000103
	v_cndmask_b32_e64 v4, 0, 8, vcc_lo                         // 00000000ABA8: D5010004 01A91080
	v_cmp_gt_u32_e32 vcc_lo, 28, v2                            // 00000000ABB0: 7C98049C
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000ABB4: BF870002
	v_add_lshl_u32 v4, v4, v2, 2                               // 00000000ABB8: D6470004 020A0504
	s_wait_dscnt 0x0                                           // 00000000ABC0: BFC60000
	v_add_nc_u32_e32 v1, v3, v1                                // 00000000ABC4: 4A020303
	ds_bpermute_b32 v3, v4, v1                                 // 00000000ABC8: DACC0000 03000104
	v_cndmask_b32_e64 v4, 0, 4, vcc_lo                         // 00000000ABD0: D5010004 01A90880
	v_cmp_gt_u32_e32 vcc_lo, 30, v2                            // 00000000ABD8: 7C98049E
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000ABDC: BF870002
	v_add_lshl_u32 v4, v4, v2, 2                               // 00000000ABE0: D6470004 020A0504
	s_wait_dscnt 0x0                                           // 00000000ABE8: BFC60000
	v_add_nc_u32_e32 v1, v3, v1                                // 00000000ABEC: 4A020303
	ds_bpermute_b32 v3, v4, v1                                 // 00000000ABF0: DACC0000 03000104
	v_cndmask_b32_e64 v4, 0, 2, vcc_lo                         // 00000000ABF8: D5010004 01A90480
	v_cmp_ne_u32_e32 vcc_lo, 31, v2                            // 00000000AC00: 7C9A049F
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 00000000AC04: BF8700B2
	v_add_lshl_u32 v4, v4, v2, 2                               // 00000000AC08: D6470004 020A0504
	v_add_co_ci_u32_e64 v2, null, 0, v2, vcc_lo                // 00000000AC10: D5207C02 01AA0480
	s_wait_dscnt 0x0                                           // 00000000AC18: BFC60000
	v_dual_lshlrev_b32 v2, 2, v2 :: v_dual_add_nc_u32 v1, v3, v1// 00000000AC1C: CF450082 00020103 01000102
	ds_bpermute_b32 v3, v4, v1                                 // 00000000AC28: DACC0000 03000104
	s_wait_dscnt 0x0                                           // 00000000AC30: BFC60000
	v_dual_add_nc_u32 v1, v3, v1 :: v_dual_bitop2_b32 v3, 31, v0 bitop3:0x40// 00000000AC34: CF412103 0001009F 03400001
	ds_bpermute_b32 v2, v2, v1                                 // 00000000AC40: DACC0000 02000102
	v_cmpx_eq_u32_e32 0, v3                                    // 00000000AC48: 7D940680
	s_cbranch_execz 6                                          // 00000000AC4C: BFA50006 <block_sum+0x168>
	s_wait_dscnt 0x0                                           // 00000000AC50: BFC60000
	v_dual_add_nc_u32 v1, v2, v1 :: v_dual_lshrrev_b32 v2, 3, v0// 00000000AC54: CF415102 00010083 02000001
	ds_store_b32 v2, v1                                        // 00000000AC60: D8340000 00000102
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000AC68: 8C7E027E
	s_wait_dscnt 0x0                                           // 00000000AC6C: BFC60000
	s_barrier_signal -1                                        // 00000000AC70: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000AC74: BF94FFFF
	s_mov_b32 s2, exec_lo                                      // 00000000AC78: BE82007E
	v_cmpx_eq_u32_e32 0, v0                                    // 00000000AC7C: 7D940080
	s_cbranch_execz 166                                        // 00000000AC80: BFA500A6 <block_sum+0x41c>
	s_cmp_eq_u32 s5, 0                                         // 00000000AC84: BF068005
	s_cbranch_scc1 109                                         // 00000000AC88: BFA2006D <block_sum+0x340>
	s_add_co_i32 s2, s5, 31                                    // 00000000AC8C: 81029F05
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000AC90: BF870009
	s_lshr_b32 s2, s2, 5                                       // 00000000AC94: 85028502
	s_cmp_lt_u32 s5, 0x61                                      // 00000000AC98: BF0AFF05 00000061
	s_cbranch_scc1 105                                         // 00000000ACA0: BFA20069 <block_sum+0x348>
	s_add_co_i32 s5, s2, -4                                    // 00000000ACA4: 8105C402
	v_mov_b64_e32 v[0:1], 0                                    // 00000000ACA8: 7E003A80
	v_mov_b64_e32 v[2:3], 0                                    // 00000000ACAC: 7E043A80
	s_lshr_b32 s3, s5, 2                                       // 00000000ACB0: 85038205
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000ACB4: BF870009
	s_add_co_i32 s3, s3, 1                                     // 00000000ACB8: 81038103
	s_cmp_lt_u32 s5, 28                                        // 00000000ACBC: BF0A9C05
	s_cbranch_scc1 101                                         // 00000000ACC0: BFA20065 <block_sum+0x358>
	v_dual_mov_b32 v1, 0 :: v_dual_mov_b32 v0, 0               // 00000000ACC4: CA100080 01000080
	v_dual_mov_b32 v3, 0 :: v_dual_mov_b32 v2, 0               // 00000000ACCC: CA100080 03020080
	s_and_b32 s6, s3, 0x7ffffff8                               // 00000000ACD4: 8B06FF03 7FFFFFF8
	s_mov_b32 s7, 0                                            // 00000000ACDC: BE870080
	s_mov_b32 s5, 0                                            // 00000000ACE0: BE850080
	v_mov_b32_e32 v24, s7                                      // 00000000ACE4: 7E300207
	s_add_co_i32 s6, s6, -8                                    // 00000000ACE8: 8106C806
	s_add_co_i32 s5, s5, 32                                    // 00000000ACEC: 8105A005
	s_addk_co_i32 s7, 0x80                                     // 00000000ACF0: B7870080
	s_cmp_lg_u32 s6, 0                                         // 00000000ACF4: BF078006
	ds_load_b128 v[4:7], v24                                   // 00000000ACF8: DBFC0000 04000018
	ds_load_b128 v[8:11], v24 offset:16                        // 00000000AD00: DBFC0010 08000018
	ds_load_b128 v[12:15], v24 offset:32                       // 00000000AD08: DBFC0020 0C000018
	ds_load_b128 v[16:19], v24 offset:48                       // 00000000AD10: DBFC0030 10000018
	ds_load_b128 v[20:23], v24 offset:64                       // 00000000AD18: DBFC0040 14000018
	s_wait_dscnt 0x4                                           // 00000000AD20: BFC60004
	v_dual_add_nc_u32 v5, v5, v1 :: v_dual_add_nc_u32 v4, v4, v0// 00000000AD24: CF410105 00010104 04000005
	v_dual_add_nc_u32 v7, v7, v3 :: v_dual_add_nc_u32 v6, v6, v2// 00000000AD30: CF410107 00030106 06000207
	ds_load_b128 v[0:3], v24 offset:80                         // 00000000AD3C: DBFC0050 00000018
	s_wait_dscnt 0x4                                           // 00000000AD44: BFC60004
	v_dual_add_nc_u32 v9, v9, v5 :: v_dual_add_nc_u32 v8, v8, v4// 00000000AD48: CF410109 00050108 08000409
	v_dual_add_nc_u32 v11, v11, v7 :: v_dual_add_nc_u32 v10, v10, v6// 00000000AD54: CF41010B 0007010A 0A00060B
	ds_load_b128 v[4:7], v24 offset:96                         // 00000000AD60: DBFC0060 04000018
	s_wait_dscnt 0x4                                           // 00000000AD68: BFC60004
	v_dual_add_nc_u32 v13, v13, v9 :: v_dual_add_nc_u32 v12, v12, v8// 00000000AD6C: CF41010D 0009010C 0C00080D
	v_dual_add_nc_u32 v15, v15, v11 :: v_dual_add_nc_u32 v14, v14, v10// 00000000AD78: CF41010F 000B010E 0E000A0F
	ds_load_b128 v[8:11], v24 offset:112                       // 00000000AD84: DBFC0070 08000018
	s_wait_dscnt 0x4                                           // 00000000AD8C: BFC60004
	v_dual_add_nc_u32 v13, v17, v13 :: v_dual_add_nc_u32 v12, v16, v12// 00000000AD90: CF410111 000D0110 0C000C0D
	v_dual_add_nc_u32 v15, v19, v15 :: v_dual_add_nc_u32 v14, v18, v14// 00000000AD9C: CF410113 000F0112 0E000E0F
	s_wait_dscnt 0x3                                           // 00000000ADA8: BFC60003
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000ADAC: BF870112
	v_dual_add_nc_u32 v13, v21, v13 :: v_dual_add_nc_u32 v12, v20, v12// 00000000ADB0: CF410115 000D0114 0C000C0D
	v_dual_add_nc_u32 v15, v23, v15 :: v_dual_add_nc_u32 v14, v22, v14// 00000000ADBC: CF410117 000F0116 0E000E0F
	s_wait_dscnt 0x2                                           // 00000000ADC8: BFC60002
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000ADCC: BF870112
	v_dual_add_nc_u32 v1, v1, v13 :: v_dual_add_nc_u32 v0, v0, v12// 00000000ADD0: CF410101 000D0100 00000C01
	v_dual_add_nc_u32 v3, v3, v15 :: v_dual_add_nc_u32 v2, v2, v14// 00000000ADDC: CF410103 000F0102 02000E03
	s_wait_dscnt 0x1                                           // 00000000ADE8: BFC60001
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000ADEC: BF870112
	v_dual_add_nc_u32 v1, v5, v1 :: v_dual_add_nc_u32 v0, v4, v0// 00000000ADF0: CF410105 00010104 00000001
	v_dual_add_nc_u32 v3, v7, v3 :: v_dual_add_nc_u32 v2, v6, v2// 00000000ADFC: CF410107 00030106 02000203
	s_wait_dscnt 0x0                                           // 00000000AE08: BFC60000
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000AE0C: BF870112
	v_dual_add_nc_u32 v1, v9, v1 :: v_dual_add_nc_u32 v0, v8, v0// 00000000AE10: CF410109 00010108 00000001
	v_dual_add_nc_u32 v3, v11, v3 :: v_dual_add_nc_u32 v2, v10, v2// 00000000AE1C: CF41010B 0003010A 02000203
	s_cbranch_scc1 65454                                       // 00000000AE28: BFA2FFAE <block_sum+0x1e4>
	s_and_b32 s3, s3, 7                                        // 00000000AE2C: 8B038703
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000AE30: BF870009
	s_cmp_eq_u32 s3, 0                                         // 00000000AE34: BF068003
	s_cbranch_scc0 12                                          // 00000000AE38: BFA1000C <block_sum+0x36c>
	s_branch 27                                                // 00000000AE3C: BFA0001B <block_sum+0x3ac>
	v_mov_b32_e32 v0, 0                                        // 00000000AE40: 7E000280
	s_branch 49                                                // 00000000AE44: BFA00031 <block_sum+0x40c>
	v_mov_b32_e32 v0, 0                                        // 00000000AE48: 7E000280
	s_mov_b32 s3, 0                                            // 00000000AE4C: BE830080
	s_cbranch_execnz 34                                        // 00000000AE50: BFA60022 <block_sum+0x3dc>
	s_branch 45                                                // 00000000AE54: BFA0002D <block_sum+0x40c>
	s_mov_b32 s5, 0                                            // 00000000AE58: BE850080
	s_and_b32 s3, s3, 7                                        // 00000000AE5C: 8B038703
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000AE60: BF870009
	s_cmp_eq_u32 s3, 0                                         // 00000000AE64: BF068003
	s_cbranch_scc1 16                                          // 00000000AE68: BFA20010 <block_sum+0x3ac>
	s_lshl_b32 s5, s5, 2                                       // 00000000AE6C: 84058205
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000AE70: BF870009
	v_mov_b32_e32 v4, s5                                       // 00000000AE74: 7E080205
	s_add_co_i32 s3, s3, -1                                    // 00000000AE78: 8103C103
	s_add_co_i32 s5, s5, 16                                    // 00000000AE7C: 81059005
	s_cmp_lg_u32 s3, 0                                         // 00000000AE80: BF078003
	ds_load_b128 v[4:7], v4                                    // 00000000AE84: DBFC0000 04000004
	s_wait_dscnt 0x0                                           // 00000000AE8C: BFC60000
	v_dual_add_nc_u32 v1, v5, v1 :: v_dual_add_nc_u32 v0, v4, v0// 00000000AE90: CF410105 00010104 00000001
	v_dual_add_nc_u32 v3, v7, v3 :: v_dual_add_nc_u32 v2, v6, v2// 00000000AE9C: CF410107 00030106 02000203
	s_cbranch_scc1 65521                                       // 00000000AEA8: BFA2FFF1 <block_sum+0x370>
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 00000000AEAC: BF8704A1
	v_dual_add_nc_u32 v1, v3, v1 :: v_dual_add_nc_u32 v0, v2, v0// 00000000AEB0: CF410103 00010102 00000001
	s_and_b32 s3, s2, 0xffc                                    // 00000000AEBC: 8B03FF02 00000FFC
	s_cmp_lg_u32 s2, s3                                        // 00000000AEC4: BF070302
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 00000000AEC8: BF8704A1
	v_add_nc_u32_e32 v0, v0, v1                                // 00000000AECC: 4A000300
	s_cselect_b32 s5, -1, 0                                    // 00000000AED0: 980580C1
	s_and_b32 vcc_lo, exec_lo, s5                              // 00000000AED4: 8B6A057E
	s_cbranch_vccz 12                                          // 00000000AED8: BFA3000C <block_sum+0x40c>
	s_sub_co_i32 s2, s2, s3                                    // 00000000AEDC: 81820302
	s_lshl_b32 s3, s3, 2                                       // 00000000AEE0: 84038203
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000AEE4: BF870009
	v_mov_b32_e32 v1, s3                                       // 00000000AEE8: 7E020203
	s_add_co_i32 s2, s2, -1                                    // 00000000AEEC: 8102C102
	s_add_co_i32 s3, s3, 4                                     // 00000000AEF0: 81038403
	s_cmp_eq_u32 s2, 0                                         // 00000000AEF4: BF068002
	ds_load_b32 v1, v1                                         // 00000000AEF8: D8D80000 01000001
	s_wait_dscnt 0x0                                           // 00000000AF00: BFC60000
	v_add_nc_u32_e32 v0, v1, v0                                // 00000000AF04: 4A000101
	s_cbranch_scc0 65526                                       // 00000000AF08: BFA1FFF6 <block_sum+0x3e4>
	v_mov_b32_e32 v1, s4                                       // 00000000AF0C: 7E020204
	global_store_b32 v1, v0, s[0:1] scale_offset               // 00000000AF10: EE068000 00010000 00000001
	s_endpgm                                                   // 00000000AF1C: BFB00000
	s_nop 0                                                    // 00000000AF20: BF800000
	s_nop 0                                                    // 00000000AF24: BF800000
	s_nop 0                                                    // 00000000AF28: BF800000
	s_nop 0                                                    // 00000000AF2C: BF800000
	s_nop 0                                                    // 00000000AF30: BF800000
	s_nop 0                                                    // 00000000AF34: BF800000
	s_nop 0                                                    // 00000000AF38: BF800000
	s_nop 0                                                    // 00000000AF3C: BF800000
	s_nop 0                                                    // 00000000AF40: BF800000
	s_nop 0                                                    // 00000000AF44: BF800000
	s_nop 0                                                    // 00000000AF48: BF800000
	s_nop 0                                                    // 00000000AF4C: BF800000
	s_nop 0                                                    // 00000000AF50: BF800000
	s_nop 0                                                    // 00000000AF54: BF800000
	s_nop 0                                                    // 00000000AF58: BF800000
	s_nop 0                                                    // 00000000AF5C: BF800000
	s_nop 0                                                    // 00000000AF60: BF800000
	s_nop 0                                                    // 00000000AF64: BF800000
	s_nop 0                                                    // 00000000AF68: BF800000
	s_nop 0                                                    // 00000000AF6C: BF800000
	s_nop 0                                                    // 00000000AF70: BF800000
	s_nop 0                                                    // 00000000AF74: BF800000
	s_nop 0                                                    // 00000000AF78: BF800000
	s_nop 0                                                    // 00000000AF7C: BF800000
	s_nop 0                                                    // 00000000AF80: BF800000
	s_nop 0                                                    // 00000000AF84: BF800000
	s_nop 0                                                    // 00000000AF88: BF800000
	s_nop 0                                                    // 00000000AF8C: BF800000
	s_nop 0                                                    // 00000000AF90: BF800000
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

000000000000b000 <lds_histogram>:
	v_cmp_gt_u32_e32 vcc_lo, 16, v0                            // 00000000B000: 7C980090
	v_lshlrev_b32_e32 v1, 2, v0                                // 00000000B004: 30020082
	s_and_saveexec_b32 s2, vcc_lo                              // 00000000B008: BE82206A
	v_mov_b32_e32 v2, 0                                        // 00000000B00C: 7E040280
	ds_store_b32 v1, v2                                        // 00000000B010: D8340000 00000201
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000B018: 8C7E027E
	s_clause 0x1                                               // 00000000B01C: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000000B020: F4000080 F800002C
	s_load_b32 s8, s[0:1], 0x18                                // 00000000B028: F4000200 F8000018
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 00000000B030: 9303FF72 0004000C
	s_and_b32 s4, ttmp6, 15                                    // 00000000B038: 8B048F72
	s_add_co_i32 s3, s3, 1                                     // 00000000B03C: 81038103
	s_getreg_b32 s5, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000B040: B885199C
	s_mul_i32 s3, ttmp9, s3                                    // 00000000B044: 96030375
	s_wait_dscnt 0x0                                           // 00000000B048: BFC60000
	s_add_co_i32 s3, s4, s3                                    // 00000000B04C: 81030304
	s_cmp_eq_u32 s5, 0                                         // 00000000B050: BF068005
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000B054: F4004100 F8000000
	s_wait_xcnt 0x0                                            // 00000000B05C: BFC50000
	s_cselect_b32 s1, ttmp9, s3                                // 00000000B060: 98010375
	s_barrier_signal -1                                        // 00000000B064: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000B068: BF94FFFF
	s_wait_kmcnt 0x0                                           // 00000000B06C: BFC70000
	s_and_b32 s0, s2, 0xffff                                   // 00000000B070: 8B00FF02 0000FFFF
	s_mov_b32 s2, exec_lo                                      // 00000000B078: BE82007E
	v_mad_u32 v2, s1, s0, v0                                   // 00000000B07C: D6350002 04000001
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000B084: BF870001
	v_cmpx_gt_i32_e64 s8, v2                                   // 00000000B088: D4C4007E 00020408
	s_cbranch_execz 11                                         // 00000000B090: BFA5000B <lds_histogram+0xc0>
	global_load_b32 v2, v2, s[6:7] scale_offset                // 00000000B094: EE050006 00010002 00000002
	s_wait_loadcnt 0x0                                         // 00000000B0A0: BFC00000
	v_dual_mov_b32 v3, 1 :: v_dual_bitop2_b32 v2, 15, v2 bitop3:0x40// 00000000B0A4: CF212081 0000008F 02400203
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000B0B0: BF870001
	v_lshlrev_b32_e32 v2, 2, v2                                // 00000000B0B4: 30040482
	ds_add_u32 v2, v3                                          // 00000000B0B8: D8000000 00000302
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000B0C0: 8C7E027E
	s_wait_dscnt 0x0                                           // 00000000B0C4: BFC60000
	s_barrier_signal -1                                        // 00000000B0C8: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000B0CC: BF94FFFF
	s_and_saveexec_b32 s0, vcc_lo                              // 00000000B0D0: BE80206A
	s_cbranch_execz 8                                          // 00000000B0D4: BFA50008 <lds_histogram+0xf8>
	ds_load_b32 v1, v1                                         // 00000000B0D8: D8D80000 01000001
	v_lshl_or_b32 v0, s1, 4, v0                                // 00000000B0E0: D6560000 04010801
	s_wait_dscnt 0x0                                           // 00000000B0E8: BFC60000
	global_store_b32 v0, v1, s[4:5] scale_offset               // 00000000B0EC: EE068004 00810000 00000000
	s_endpgm                                                   // 00000000B0F8: BFB00000
	s_nop 0                                                    // 00000000B0FC: BF800000

000000000000b100 <welford>:
	s_clause 0x1                                               // 00000000B100: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000000B104: F4000080 F800002C
	s_load_b32 s9, s[0:1], 0x18                                // 00000000B10C: F4000240 F8000018
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 00000000B114: 9303FF72 0004000C
	s_and_b32 s4, ttmp6, 15                                    // 00000000B11C: 8B048F72
	s_add_co_i32 s3, s3, 1                                     // 00000000B120: 81038103
	s_getreg_b32 s5, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000B124: B885199C
	s_mul_i32 s3, ttmp9, s3                                    // 00000000B128: 96030375
	v_dual_mov_b32 v3, 0 :: v_dual_mov_b32 v2, 0               // 00000000B12C: CA100080 03020080
	s_add_co_i32 s3, s4, s3                                    // 00000000B134: 81030304
	s_cmp_eq_u32 s5, 0                                         // 00000000B138: BF068005
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000B13C: F4004100 F8000000
	s_cselect_b32 s8, ttmp9, s3                                // 00000000B144: 98080375
	s_wait_kmcnt 0x0                                           // 00000000B148: BFC70000
	s_and_b32 s3, s2, 0xffff                                   // 00000000B14C: 8B03FF02 0000FFFF
	s_mov_b32 s2, exec_lo                                      // 00000000B154: BE82007E
	v_mad_u32 v1, s8, s3, v0                                   // 00000000B158: D6350001 04000608
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000B160: BF870001
	v_cmpx_gt_i32_e64 s9, v1                                   // 00000000B164: D4C4007E 00020209
	s_cbranch_execz 4                                          // 00000000B16C: BFA50004 <welford+0x80>
	global_load_b32 v2, v1, s[6:7] scale_offset                // 00000000B170: EE050006 00010002 00000001
	v_mov_b32_e32 v3, 1.0                                      // 00000000B17C: 7E0602F2
	s_wait_xcnt 0x0                                            // 00000000B180: BFC50000
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000B184: 8C7E027E
	v_mbcnt_lo_u32_b32 v7, -1, 0                               // 00000000B188: D71F0007 000100C1
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000B190: BF870001
	v_lshl_or_b32 v6, v7, 2, 64                                // 00000000B194: D6560006 03010507
	v_cmp_gt_u32_e32 vcc_lo, 24, v7                            // 00000000B19C: 7C980E98
	v_cmp_gt_u32_e64 s2, 28, v7                                // 00000000B1A0: D44C0002 00020E9C
	ds_bpermute_b32 v5, v6, v3                                 // 00000000B1A8: DACC0000 05000306
	v_cndmask_b32_e64 v1, 0, 8, vcc_lo                         // 00000000B1B0: D5010001 01A91080
	s_wait_loadcnt 0x0                                         // 00000000B1B8: BFC00000
	ds_bpermute_b32 v17, v6, v2                                // 00000000B1BC: DACC0000 11000206
	v_add_lshl_u32 v1, v1, v7, 2                               // 00000000B1C4: D6470001 020A0F01
	s_wait_dscnt 0x1                                           // 00000000B1CC: BFC60001
	v_add_f32_e32 v8, v3, v5                                   // 00000000B1D0: 06100B03
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B1D4: BF870091
	v_div_scale_f32 v9, null, v8, v8, v5                       // 00000000B1D8: D6FC7C09 04161108
	v_rcp_f32_e32 v11, v9                                      // 00000000B1E0: 7E165509
	v_nop                                                      // 00000000B1E4: 7E000000
	s_delay_alu instid0(TRANS32_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B1E8: BF870095
	v_fma_f32 v4, -v9, v11, 1.0                                // 00000000B1EC: D6130004 23CA1709
	v_fmac_f32_e32 v11, v4, v11                                // 00000000B1F4: 56161704
	v_div_scale_f32 v12, vcc_lo, v5, v8, v5                    // 00000000B1F8: D6FC6A0C 04161105
	ds_bpermute_b32 v10, v1, v8                                // 00000000B200: DACC0000 0A000801
	v_cndmask_b32_e64 v4, 0, 4, s2                             // 00000000B208: D5010004 00090880
	v_cmp_neq_f32_e64 s2, 0, v8                                // 00000000B210: D41D0002 00021080
	v_mul_f32_e32 v14, v12, v11                                // 00000000B218: 101C170C
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000B21C: BF870113
	v_add_lshl_u32 v4, v4, v7, 2                               // 00000000B220: D6470004 020A0F04
	v_fma_f32 v16, -v9, v14, v12                               // 00000000B228: D6130010 24321D09
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B230: BF870091
	v_fmac_f32_e32 v14, v16, v11                               // 00000000B234: 561C1710
	v_fma_f32 v9, -v9, v14, v12                                // 00000000B238: D6130009 24321D09
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000B240: BF870121
	v_div_fmas_f32 v9, v9, v11, v14                            // 00000000B244: D6370009 043A1709
	v_cmp_gt_u32_e32 vcc_lo, 30, v7                            // 00000000B24C: 7C980E9E
	v_div_fixup_f32 v5, v9, v8, v5                             // 00000000B250: D6270005 04161109
	s_wait_dscnt 0x0                                           // 00000000B258: BFC60000
	v_add_f32_e32 v13, v8, v10                                 // 00000000B25C: 061A1508
	v_cndmask_b32_e64 v11, 0, 2, vcc_lo                        // 00000000B260: D501000B 01A90480
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000B268: BF870193
	v_dual_sub_f32 v9, v17, v2 :: v_dual_cndmask_b32 v16, 0, v5, s2// 00000000B26C: CF149111 00020080 10020509
	v_div_scale_f32 v15, null, v13, v13, v10                   // 00000000B278: D6FC7C0F 042A1B0D
	ds_bpermute_b32 v18, v4, v13                               // 00000000B280: DACC0000 12000D04
	v_div_scale_f32 v14, vcc_lo, v10, v13, v10                 // 00000000B288: D6FC6A0E 042A1B0A
	v_rcp_f32_e32 v19, v15                                     // 00000000B290: 7E26550F
	v_cmp_neq_f32_e64 s2, 0, v13                               // 00000000B294: D41D0002 00021A80
	v_dual_mul_f32 v5, v9, v9 :: v_dual_fmac_f32 v2, v9, v16   // 00000000B29C: C8C01309 05022109
	s_delay_alu instid0(TRANS32_DEP_1) | instskip(SKIP_3) | instid1(VALU_DEP_1)// 00000000B2A4: BF8700C5
	v_fma_f32 v12, -v15, v19, 1.0                              // 00000000B2A8: D613000C 23CA270F
	ds_bpermute_b32 v21, v1, v2                                // 00000000B2B0: DACC0000 15000201
	v_fmac_f32_e32 v19, v12, v19                               // 00000000B2B8: 5626270C
	s_wait_dscnt 0x1                                           // 00000000B2BC: BFC60001
	v_dual_mul_f32 v17, v14, v19 :: v_dual_add_f32 v12, v13, v18// 00000000B2C0: C8C8270E 110C250D
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000B2C8: BF870111
	v_fma_f32 v9, -v15, v17, v14                               // 00000000B2CC: D6130009 243A230F
	v_div_scale_f32 v20, null, v12, v12, v18                   // 00000000B2D4: D6FC7C14 044A190C
	v_mul_f32_e32 v3, v3, v5                                   // 00000000B2DC: 10060B03
	v_add_lshl_u32 v5, v11, v7, 2                              // 00000000B2E0: D6470005 020A0F0B
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000B2E8: BF870214
	v_fmac_f32_e32 v17, v9, v19                                // 00000000B2EC: 56222709
	v_rcp_f32_e32 v11, v20                                     // 00000000B2F0: 7E165514
	s_delay_alu instid0(VALU_DEP_3)                            // 00000000B2F4: BF870003
	v_fma_f32 v3, v3, v16, 0                                   // 00000000B2F8: D6130003 02022103
	ds_bpermute_b32 v9, v5, v12                                // 00000000B300: DACC0000 09000C05
	v_fma_f32 v14, -v15, v17, v14                              // 00000000B308: D613000E 243A230F
	ds_bpermute_b32 v15, v1, v3                                // 00000000B310: DACC0000 0F000301
	v_fma_f32 v16, -v20, v11, 1.0                              // 00000000B318: D6130010 23CA1714
	v_div_fmas_f32 v14, v14, v19, v17                          // 00000000B320: D637000E 0446270E
	v_div_scale_f32 v17, vcc_lo, v18, v12, v18                 // 00000000B328: D6FC6A11 044A1912
	s_wait_dscnt 0x2                                           // 00000000B330: BFC60002
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000B334: BF870193
	v_dual_fmac_f32 v11, v16, v11 :: v_dual_sub_f32 v16, v21, v2// 00000000B338: C80A1710 0B100515
	v_div_fixup_f32 v10, v14, v13, v10                         // 00000000B340: D627000A 042A1B0E
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000B348: BF870191
	v_dual_mul_f32 v14, v17, v11 :: v_dual_cndmask_b32 v10, 0, v10, s2// 00000000B34C: CF0C9111 000B0080 0A020A0E
	v_mul_f32_e32 v21, v16, v16                                // 00000000B358: 102A2110
	s_mov_b32 s2, exec_lo                                      // 00000000B35C: BE82007E
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 00000000B360: BF870132
	v_fma_f32 v19, -v20, v14, v17                              // 00000000B364: D6130013 24461D14
	s_wait_dscnt 0x0                                           // 00000000B36C: BFC60000
	v_dual_fmac_f32 v2, v16, v10 :: v_dual_add_f32 v3, v3, v15 // 00000000B370: C8081510 02021F03
	v_dual_fmac_f32 v14, v19, v11 :: v_dual_mul_f32 v15, v8, v21// 00000000B378: C8061713 0E0E2B08
	ds_bpermute_b32 v16, v4, v2                                // 00000000B380: DACC0000 10000204
	v_add_f32_e32 v8, v12, v9                                  // 00000000B388: 0610130C
	v_fma_f32 v17, -v20, v14, v17                              // 00000000B38C: D6130011 24461D14
	v_fmac_f32_e32 v3, v15, v10                                // 00000000B394: 5606150F
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000B398: BF870193
	v_div_scale_f32 v10, null, v8, v8, v9                      // 00000000B39C: D6FC7C0A 04261108
	v_div_fmas_f32 v11, v17, v11, v14                          // 00000000B3A4: D637000B 043A1711
	ds_bpermute_b32 v14, v4, v3                                // 00000000B3AC: DACC0000 0E000304
	v_cmp_neq_f32_e32 vcc_lo, 0, v12                           // 00000000B3B4: 7C3A1880
	v_rcp_f32_e32 v15, v10                                     // 00000000B3B8: 7E1E550A
	v_div_fixup_f32 v11, v11, v12, v18                         // 00000000B3BC: D627000B 044A190B
	s_delay_alu instid0(TRANS32_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000B3C4: BF870125
	v_fma_f32 v17, -v10, v15, 1.0                              // 00000000B3C8: D6130011 23CA1F0A
	s_wait_dscnt 0x1                                           // 00000000B3D0: BFC60001
	v_dual_cndmask_b32 v11, 0, v11 :: v_dual_sub_f32 v16, v16, v2// 00000000B3D4: CA4A1680 0B100510
	v_div_scale_f32 v18, vcc_lo, v9, v8, v9                    // 00000000B3DC: D6FC6A12 04261109
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000B3E4: BF870193
	v_fmac_f32_e32 v15, v17, v15                               // 00000000B3E8: 561E1F11
	v_dual_fmac_f32 v2, v16, v11 :: v_dual_mul_f32 v16, v16, v16// 00000000B3EC: CF003110 000B0110 10001002
	s_wait_dscnt 0x0                                           // 00000000B3F8: BFC60000
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 00000000B3FC: BF8700B2
	v_dual_mul_f32 v17, v18, v15 :: v_dual_add_f32 v3, v3, v14 // 00000000B400: CF0C4112 000F0103 03000E11
	ds_bpermute_b32 v14, v5, v2                                // 00000000B40C: DACC0000 0E000205
	v_dual_mul_f32 v13, v13, v16 :: v_dual_fma_f32 v16, -v10, v17, v18// 00000000B414: CF0D310D 0010110A 1012110D
	v_fmac_f32_e32 v17, v16, v15                               // 00000000B420: 56221F10
	s_wait_dscnt 0x0                                           // 00000000B424: BFC60000
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000B428: BF870112
	v_dual_fmac_f32 v3, v13, v11 :: v_dual_sub_f32 v13, v14, v2// 00000000B42C: CF00510D 000B010E 0D000203
	v_fma_f32 v10, -v10, v17, v18                              // 00000000B438: D613000A 244A230A
	ds_bpermute_b32 v11, v5, v3                                // 00000000B440: DACC0000 0B000305
	v_div_fmas_f32 v10, v10, v15, v17                          // 00000000B448: D637000A 04461F0A
	v_cmp_ne_u32_e32 vcc_lo, 31, v7                            // 00000000B450: 7C9A0E9F
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000B454: BF870002
	v_div_fixup_f32 v9, v10, v8, v9                            // 00000000B458: D6270009 0426110A
	v_mul_f32_e32 v10, v13, v13                                // 00000000B460: 10141B0D
	v_add_co_ci_u32_e64 v7, null, 0, v7, vcc_lo                // 00000000B464: D5207C07 01AA0E80
	v_cmp_neq_f32_e32 vcc_lo, 0, v8                            // 00000000B46C: 7C3A1080
	s_wait_dscnt 0x0                                           // 00000000B470: BFC60000
	v_dual_add_f32 v3, v3, v11 :: v_dual_cndmask_b32 v9, 0, v9, vcc_lo// 00000000B474: CF109103 000B0080 096A0903
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000B480: BF870113
	v_dual_mul_f32 v10, v12, v10 :: v_dual_lshlrev_b32 v7, 2, v7// 00000000B484: C8E2150C 0A060E82
	v_dual_fmac_f32 v2, v13, v9 :: v_dual_bitop2_b32 v12, 31, v0 bitop3:0x40// 00000000B48C: CF01210D 0009009F 0C400002
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000B498: BF870002
	v_fmac_f32_e32 v3, v10, v9                                 // 00000000B49C: 5606130A
	ds_bpermute_b32 v10, v7, v8                                // 00000000B4A0: DACC0000 0A000807
	ds_bpermute_b32 v11, v7, v2                                // 00000000B4A8: DACC0000 0B000207
	ds_bpermute_b32 v9, v7, v3                                 // 00000000B4B0: DACC0000 09000307
	v_cmpx_eq_u32_e32 0, v12                                   // 00000000B4B8: 7D941880
	s_cbranch_execz 42                                         // 00000000B4BC: BFA5002A <welford+0x468>
	s_wait_dscnt 0x0                                           // 00000000B4C0: BFC60000
	v_dual_add_f32 v14, v8, v10 :: v_dual_add_f32 v3, v3, v9   // 00000000B4C4: C9081508 0E021303
	v_lshrrev_b32_e32 v9, 5, v0                                // 00000000B4CC: 32120085
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000B4D0: BF870112
	v_div_scale_f32 v12, null, v14, v14, v10                   // 00000000B4D4: D6FC7C0C 042A1D0E
	v_mul_u32_u24_e32 v9, 12, v9                               // 00000000B4DC: 1612128C
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(TRANS32_DEP_1)// 00000000B4E0: BF8702A2
	v_rcp_f32_e32 v13, v12                                     // 00000000B4E4: 7E1A550C
	v_nop                                                      // 00000000B4E8: 7E000000
	v_fma_f32 v15, -v12, v13, 1.0                              // 00000000B4EC: D613000F 23CA1B0C
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000B4F4: BF8700A1
	v_fmac_f32_e32 v13, v15, v13                               // 00000000B4F8: 561A1B0F
	v_div_scale_f32 v16, vcc_lo, v10, v14, v10                 // 00000000B4FC: D6FC6A10 042A1D0A
	v_mul_f32_e32 v15, v16, v13                                // 00000000B504: 101E1B10
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B508: BF870091
	v_fma_f32 v17, -v12, v15, v16                              // 00000000B50C: D6130011 24421F0C
	v_fmac_f32_e32 v15, v17, v13                               // 00000000B514: 561E1B11
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B518: BF870091
	v_dual_fma_f32 v16, -v12, v15, v16 :: v_dual_sub_f32 v12, v11, v2// 00000000B51C: CF4C510C 100F030B 0C000210
	v_div_fmas_f32 v11, v16, v13, v15                          // 00000000B528: D637000B 043E1B10
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_3)// 00000000B530: BF8701A2
	v_mul_f32_e32 v13, v12, v12                                // 00000000B534: 101A190C
	v_cmp_neq_f32_e32 vcc_lo, 0, v14                           // 00000000B538: 7C3A1C80
	v_div_fixup_f32 v10, v11, v14, v10                         // 00000000B53C: D627000A 042A1D0B
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B544: BF870091
	v_dual_mul_f32 v13, v8, v13 :: v_dual_cndmask_b32 v8, 0, v10// 00000000B548: C8D21B08 0D081480
	v_pk_fma_f32 v[2:3], v[12:13], v[8:9], v[2:3] op_sel_hi:[1,0,1]// 00000000B550: CC1F4002 0C0A110C
	ds_store_2addr_b32 v9, v2, v3 offset1:1                    // 00000000B558: D8380100 00030209
	ds_store_b32 v9, v14 offset:8                              // 00000000B560: D8340008 00000E09
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000B568: 8C7E027E
	s_wait_dscnt 0x0                                           // 00000000B56C: BFC60000
	s_barrier_signal -1                                        // 00000000B570: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000B574: BF94FFFF
	s_mov_b32 s2, exec_lo                                      // 00000000B578: BE82007E
	v_cmpx_gt_u32_e32 32, v0                                   // 00000000B57C: 7D9800A0
	s_cbranch_execz 288                                        // 00000000B580: BFA50120 <welford+0x904>
	s_lshr_b32 s2, s3, 5                                       // 00000000B584: 85028503
	v_dual_mov_b32 v8, 0 :: v_dual_mov_b32 v2, 0               // 00000000B588: CF208080 00000080 02000008
	v_cmp_gt_u32_e32 vcc_lo, s2, v0                            // 00000000B594: 7C980002
	v_mov_b32_e32 v3, 0                                        // 00000000B598: 7E060280
	s_and_saveexec_b32 s2, vcc_lo                              // 00000000B59C: BE82206A
	s_cbranch_execz 5                                          // 00000000B5A0: BFA50005 <welford+0x4b8>
	v_mul_u32_u24_e32 v8, 12, v0                               // 00000000B5A4: 1610008C
	ds_load_2addr_b32 v[2:3], v8 offset1:1                     // 00000000B5A8: D8DC0100 02000008
	ds_load_b32 v8, v8 offset:8                                // 00000000B5B0: D8D80008 08000008
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000B5B8: 8C7E027E
	s_wait_dscnt 0x0                                           // 00000000B5BC: BFC60000
	ds_bpermute_b32 v9, v6, v8                                 // 00000000B5C0: DACC0000 09000806
	ds_bpermute_b32 v16, v6, v2                                // 00000000B5C8: DACC0000 10000206
	ds_bpermute_b32 v6, v6, v3                                 // 00000000B5D0: DACC0000 06000306
	s_mov_b32 s3, 0                                            // 00000000B5D8: BE830080
	s_wait_dscnt 0x0                                           // 00000000B5DC: BFC60000
	v_dual_add_f32 v10, v8, v9 :: v_dual_add_f32 v3, v3, v6    // 00000000B5E0: C9081308 0A020D03
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000B5E8: BF870121
	v_div_scale_f32 v11, null, v10, v10, v9                    // 00000000B5EC: D6FC7C0B 0426150A
	v_div_scale_f32 v15, vcc_lo, v9, v10, v9                   // 00000000B5F4: D6FC6A0F 04261509
	v_rcp_f32_e32 v13, v11                                     // 00000000B5FC: 7E1A550B
	v_nop                                                      // 00000000B600: 7E000000
	s_delay_alu instid0(TRANS32_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B604: BF870095
	v_fma_f32 v14, -v11, v13, 1.0                              // 00000000B608: D613000E 23CA1B0B
	v_fmac_f32_e32 v13, v14, v13                               // 00000000B610: 561A1B0E
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B614: BF870091
	v_mul_f32_e32 v14, v15, v13                                // 00000000B618: 101C1B0F
	v_fma_f32 v18, -v11, v14, v15                              // 00000000B61C: D6130012 243E1D0B
	ds_bpermute_b32 v12, v1, v10                               // 00000000B624: DACC0000 0C000A01
	v_cmp_neq_f32_e64 s2, 0, v10                               // 00000000B62C: D41D0002 00021480
	s_wait_dscnt 0x0                                           // 00000000B634: BFC60000
	v_add_f32_e32 v17, v10, v12                                // 00000000B638: 0622190A
	v_fmac_f32_e32 v14, v18, v13                               // 00000000B63C: 561C1B12
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_3) | instid1(VALU_DEP_1)// 00000000B640: BF8700C2
	v_div_scale_f32 v20, null, v17, v17, v12                   // 00000000B644: D6FC7C14 04322311
	ds_bpermute_b32 v19, v4, v17                               // 00000000B64C: DACC0000 13001104
	v_fma_f32 v11, -v11, v14, v15                              // 00000000B654: D613000B 243E1D0B
	v_rcp_f32_e32 v18, v20                                     // 00000000B65C: 7E245514
	v_div_fmas_f32 v11, v11, v13, v14                          // 00000000B660: D637000B 043A1B0B
	v_sub_f32_e32 v14, v16, v2                                 // 00000000B668: 081C0510
	v_div_scale_f32 v15, vcc_lo, v12, v17, v12                 // 00000000B66C: D6FC6A0F 0432230C
	s_delay_alu instid0(TRANS32_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000B674: BF870215
	v_fma_f32 v13, -v20, v18, 1.0                              // 00000000B678: D613000D 23CA2514
	v_div_fixup_f32 v9, v11, v10, v9                           // 00000000B680: D6270009 0426150B
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 00000000B688: BF870131
	v_dual_fmac_f32 v18, v13, v18 :: v_dual_cndmask_b32 v9, 0, v9, s2// 00000000B68C: CF00910D 00120080 09020912
	v_cmp_neq_f32_e64 s2, 0, v17                               // 00000000B698: D41D0002 00022280
	s_wait_dscnt 0x0                                           // 00000000B6A0: BFC60000
	v_dual_add_f32 v6, v17, v19 :: v_dual_mul_f32 v11, v15, v18// 00000000B6A4: C9062711 060A250F
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000B6AC: BF870113
	v_dual_fmac_f32 v2, v14, v9 :: v_dual_mul_f32 v13, v14, v14// 00000000B6B0: C806130E 020C1D0E
	v_div_scale_f32 v16, null, v6, v6, v19                     // 00000000B6B8: D6FC7C10 044E0D06
	ds_bpermute_b32 v21, v1, v2                                // 00000000B6C0: DACC0000 15000201
	v_fma_f32 v14, -v20, v11, v15                              // 00000000B6C8: D613000E 243E1714
	v_mul_f32_e32 v8, v8, v13                                  // 00000000B6D0: 10101B08
	v_rcp_f32_e32 v13, v16                                     // 00000000B6D4: 7E1A5510
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000B6D8: BF870112
	v_fmac_f32_e32 v11, v14, v18                               // 00000000B6DC: 5616250E
	v_fmac_f32_e32 v3, v8, v9                                  // 00000000B6E0: 56061308
	ds_bpermute_b32 v8, v5, v6                                 // 00000000B6E4: DACC0000 08000605
	v_fma_f32 v14, -v16, v13, 1.0                              // 00000000B6EC: D613000E 23CA1B10
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B6F4: BF870091
	v_dual_fma_f32 v9, -v20, v11, v15 :: v_dual_fmac_f32 v13, v14, v13// 00000000B6F8: CF4C0114 0F0B030E 0D000D09
	v_div_fmas_f32 v9, v9, v18, v11                            // 00000000B704: D6370009 042E2509
	v_div_scale_f32 v11, vcc_lo, v19, v6, v19                  // 00000000B70C: D6FC6A0B 044E0D13
	s_wait_dscnt 0x1                                           // 00000000B714: BFC60001
	v_sub_f32_e32 v14, v21, v2                                 // 00000000B718: 081C0515
	ds_bpermute_b32 v1, v1, v3                                 // 00000000B71C: DACC0000 01000301
	v_div_fixup_f32 v9, v9, v17, v12                           // 00000000B724: D6270009 04322309
	v_dual_mul_f32 v12, v11, v13 :: v_dual_mul_f32 v18, v14, v14// 00000000B72C: CF0C310B 000D010E 12000E0C
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B738: BF870091
	v_dual_cndmask_b32 v9, 0, v9, s2 :: v_dual_fma_f32 v15, -v16, v12, v11// 00000000B73C: CF253080 02091110 0F0B0C09
	v_dual_mul_f32 v10, v10, v18 :: v_dual_fmac_f32 v12, v15, v13// 00000000B748: CF0C010A 0012010F 0C000D0A
	s_wait_dscnt 0x0                                           // 00000000B754: BFC60000
	v_dual_add_f32 v3, v3, v1 :: v_dual_add_f32 v1, v6, v8     // 00000000B758: CF104103 00010106 01000803
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000B764: BF870112
	v_dual_fmac_f32 v2, v14, v9 :: v_dual_fma_f32 v11, -v16, v12, v11// 00000000B768: CF01310E 00091110 0B0B0C02
	v_fmac_f32_e32 v3, v10, v9                                 // 00000000B774: 5606130A
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_4) | instid1(VALU_DEP_2)// 00000000B778: BF870153
	v_div_scale_f32 v9, null, v1, v1, v8                       // 00000000B77C: D6FC7C09 04220301
	ds_bpermute_b32 v14, v4, v2                                // 00000000B784: DACC0000 0E000204
	v_div_fmas_f32 v10, v11, v13, v12                          // 00000000B78C: D637000A 04321B0B
	v_cmp_neq_f32_e32 vcc_lo, 0, v6                            // 00000000B794: 7C3A0C80
	v_rcp_f32_e32 v11, v9                                      // 00000000B798: 7E165509
	v_div_fixup_f32 v10, v10, v6, v19                          // 00000000B79C: D627000A 044E0D0A
	s_delay_alu instid0(TRANS32_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000B7A4: BF870115
	v_fma_f32 v12, -v9, v11, 1.0                               // 00000000B7A8: D613000C 23CA1709
	v_cndmask_b32_e32 v10, 0, v10, vcc_lo                      // 00000000B7B0: 02141480
	ds_bpermute_b32 v4, v4, v3                                 // 00000000B7B4: DACC0000 04000304
	s_wait_dscnt 0x1                                           // 00000000B7BC: BFC60001
	v_dual_fmac_f32 v11, v12, v11 :: v_dual_sub_f32 v13, v14, v2// 00000000B7C0: CF00510C 000B010E 0D00020B
	v_div_scale_f32 v14, vcc_lo, v8, v1, v8                    // 00000000B7CC: D6FC6A0E 04220308
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000B7D4: BF870122
	v_dual_mul_f32 v12, v13, v13 :: v_dual_fmac_f32 v2, v13, v10// 00000000B7D8: CF0C010D 000D010D 02000A0C
	s_wait_dscnt 0x0                                           // 00000000B7E4: BFC60000
	v_dual_mul_f32 v13, v14, v11 :: v_dual_add_f32 v3, v3, v4  // 00000000B7E8: CF0C410E 000B0103 0300040D
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000B7F4: BF870191
	v_fma_f32 v15, -v9, v13, v14                               // 00000000B7F8: D613000F 243A1B09
	v_mul_f32_e32 v4, v17, v12                                 // 00000000B800: 10081911
	ds_bpermute_b32 v12, v5, v2                                // 00000000B804: DACC0000 0C000205
	v_dual_fmac_f32 v13, v15, v11 :: v_dual_fmac_f32 v3, v4, v10// 00000000B80C: CF00010F 000B0104 03000A0D
	ds_bpermute_b32 v4, v5, v3                                 // 00000000B818: DACC0000 04000305
	s_wait_dscnt 0x1                                           // 00000000B820: BFC60001
	v_dual_fma_f32 v5, -v9, v13, v14 :: v_dual_sub_f32 v9, v12, v2// 00000000B824: CF4C5109 0E0D030C 09000205
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000B830: BF870121
	v_div_fmas_f32 v5, v5, v11, v13                            // 00000000B834: D6370005 04361705
	v_cmp_neq_f32_e32 vcc_lo, 0, v1                            // 00000000B83C: 7C3A0280
	v_div_fixup_f32 v5, v5, v1, v8                             // 00000000B840: D6270005 04220305
	s_wait_dscnt 0x0                                           // 00000000B848: BFC60000
	v_dual_mul_f32 v8, v9, v9 :: v_dual_add_f32 v3, v3, v4     // 00000000B84C: C8C81309 08020903
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000B854: BF870121
	v_dual_cndmask_b32 v5, 0, v5 :: v_dual_mul_f32 v4, v6, v8  // 00000000B858: CA460A80 05041106
	v_cmp_eq_u32_e32 vcc_lo, 0, v0                             // 00000000B860: 7C940080
	v_dual_fmac_f32 v2, v9, v5 :: v_dual_fmac_f32 v3, v4, v5   // 00000000B864: C8000B09 02020B04
	ds_bpermute_b32 v5, v7, v1                                 // 00000000B86C: DACC0000 05000107
	ds_bpermute_b32 v6, v7, v2                                 // 00000000B874: DACC0000 06000207
	ds_bpermute_b32 v4, v7, v3                                 // 00000000B87C: DACC0000 04000307
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 00000000B884: 8B7E6A7E
	s_cbranch_execz 94                                         // 00000000B888: BFA5005E <welford+0x904>
	s_wait_dscnt 0x2                                           // 00000000B88C: BFC60002
	v_add_f32_e32 v7, v1, v5                                   // 00000000B890: 060E0B01
	s_load_b32 s0, s[0:1], 0x20                                // 00000000B894: F4000000 F8000020
	s_lshl_b32 s2, s8, 1                                       // 00000000B89C: 84028108
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000B8A0: BF870121
	v_div_scale_f32 v0, null, v7, v7, v5                       // 00000000B8A4: D6FC7C00 04160F07
	v_div_scale_f32 v10, vcc_lo, v5, v7, v5                    // 00000000B8AC: D6FC6A0A 04160F05
	v_rcp_f32_e32 v8, v0                                       // 00000000B8B4: 7E105500
	v_nop                                                      // 00000000B8B8: 7E000000
	s_delay_alu instid0(TRANS32_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 00000000B8BC: BF8700B5
	v_fma_f32 v9, -v0, v8, 1.0                                 // 00000000B8C0: D6130009 23CA1100
	s_wait_kmcnt 0x0                                           // 00000000B8C8: BFC70000
	s_lshl_b32 s6, s0, 1                                       // 00000000B8CC: 84068100
	v_fmac_f32_e32 v8, v9, v8                                  // 00000000B8D0: 56101109
	s_lshl_b64 s[0:1], s[2:3], 2                               // 00000000B8D4: 84808202
	s_add_co_i32 s2, s6, s8                                    // 00000000B8D8: 81020806
	s_add_nc_u64 s[0:1], s[4:5], s[0:1]                        // 00000000B8DC: A9800004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B8E0: BF870091
	v_mul_f32_e32 v9, v10, v8                                  // 00000000B8E4: 1012110A
	v_fma_f32 v11, -v0, v9, v10                                // 00000000B8E8: D613000B 242A1300
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000B8F0: BF8700A1
	v_fmac_f32_e32 v9, v11, v8                                 // 00000000B8F4: 5612110B
	s_wait_dscnt 0x1                                           // 00000000B8F8: BFC60001
	v_dual_fma_f32 v10, -v0, v9, v10 :: v_dual_sub_f32 v0, v6, v2// 00000000B8FC: CF4C5100 0A090306 0000020A
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000B908: BF870111
	v_div_fmas_f32 v6, v10, v8, v9                             // 00000000B90C: D6370006 0426110A
	v_mul_f32_e32 v8, v0, v0                                   // 00000000B914: 10100100
	v_cmp_neq_f32_e32 vcc_lo, 0, v7                            // 00000000B918: 7C3A0E80
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 00000000B91C: BF870133
	v_div_fixup_f32 v5, v6, v7, v5                             // 00000000B920: D6270005 04160F06
	s_wait_dscnt 0x0                                           // 00000000B928: BFC60000
	v_add_f32_e32 v3, v3, v4                                   // 00000000B92C: 06060903
	v_dual_mul_f32 v1, v1, v8 :: v_dual_cndmask_b32 v4, 0, v5  // 00000000B930: C8D21101 01040A80
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B938: BF870091
	v_pk_fma_f32 v[0:1], v[0:1], v[4:5], v[2:3] op_sel_hi:[1,0,1]// 00000000B93C: CC1F4000 0C0A0900
	v_div_scale_f32 v2, null, v7, v7, v1                       // 00000000B944: D6FC7C02 04060F07
	v_div_scale_f32 v5, vcc_lo, v1, v7, v1                     // 00000000B94C: D6FC6A05 04060F01
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(TRANS32_DEP_1)// 00000000B954: BF8702A2
	v_rcp_f32_e32 v3, v2                                       // 00000000B958: 7E065502
	v_nop                                                      // 00000000B95C: 7E000000
	v_fma_f32 v4, -v2, v3, 1.0                                 // 00000000B960: D6130004 23CA0702
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B968: BF870091
	v_fmac_f32_e32 v3, v4, v3                                  // 00000000B96C: 56060704
	v_mul_f32_e32 v4, v5, v3                                   // 00000000B970: 10080705
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B974: BF870091
	v_fma_f32 v6, -v2, v4, v5                                  // 00000000B978: D6130006 24160902
	v_fmac_f32_e32 v4, v6, v3                                  // 00000000B980: 56080706
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B984: BF870091
	v_fma_f32 v2, -v2, v4, v5                                  // 00000000B988: D6130002 24160902
	v_div_fmas_f32 v2, v2, v3, v4                              // 00000000B990: D6370002 04120702
	v_mov_b32_e32 v4, 0                                        // 00000000B998: 7E080280
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B99C: BF870092
	v_div_fixup_f32 v2, v2, v7, v1                             // 00000000B9A0: D6270002 04060F02
	v_add_f32_e32 v2, 0x3727c5ac, v2                           // 00000000B9A8: 060404FF 3727C5AC
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000B9B0: BF870121
	v_mul_f32_e32 v3, 0x4b800000, v2                           // 00000000B9B4: 100604FF 4B800000
	v_cmp_gt_f32_e32 vcc_lo, 0x800000, v2                      // 00000000B9BC: 7C2804FF 00800000
	v_cndmask_b32_e32 v2, v2, v3, vcc_lo                       // 00000000B9C4: 02040702
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(TRANS32_DEP_1)// 00000000B9C8: BF8702A1
	v_rsq_f32_e32 v2, v2                                       // 00000000B9CC: 7E045D02
	v_nop                                                      // 00000000B9D0: 7E000000
	v_mul_f32_e32 v3, 0x45800000, v2                           // 00000000B9D4: 100604FF 45800000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000B9DC: BF870001
	v_dual_cndmask_b32 v2, v2, v3 :: v_dual_mov_b32 v3, s2     // 00000000B9E0: CA500702 02020002
	s_clause 0x1                                               // 00000000B9E8: BF850001
	global_store_b64 v4, v[0:1], s[0:1]                        // 00000000B9EC: EE06C000 00000000 00000004
	global_store_b32 v3, v2, s[4:5] scale_offset               // 00000000B9F8: EE068004 01010000 00000003
	s_endpgm                                                   // 00000000BA04: BFB00000
	s_nop 0                                                    // 00000000BA08: BF800000
	s_nop 0                                                    // 00000000BA0C: BF800000
	s_nop 0                                                    // 00000000BA10: BF800000
	s_nop 0                                                    // 00000000BA14: BF800000
	s_nop 0                                                    // 00000000BA18: BF800000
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

000000000000bb00 <packed_swap>:
	s_clause 0x1                                               // 00000000BB00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000000BB04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000000BB0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000000BB14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000000BB1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000000BB20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000BB24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000000BB28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000000BB2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000000BB30: 81050405
	s_wait_kmcnt 0x0                                           // 00000000BB34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000000BB38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000000BB40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000000BB44: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000000BB48: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000000BB4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 1                               // 00000000BB50: D6470000 02060004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000BB58: BF870091
	v_or_b32_e32 v1, 1, v0                                     // 00000000BB5C: 38020081
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000000BB60: D4C4007E 00020203
	s_cbranch_execz 24                                         // 00000000BB68: BFA50018 <packed_swap+0xcc>
	s_clause 0x1                                               // 00000000BB6C: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000BB70: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000BB78: F4002080 F8000010
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000BB80: 3402009F
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000BB84: BF8700A1
	v_lshlrev_b64_e32 v[0:1], 2, v[0:1]                        // 00000000BB88: 3E000082
	s_wait_kmcnt 0x0                                           // 00000000BB8C: BFC70000
	v_add_nc_u64_e32 v[2:3], s[6:7], v[0:1]                    // 00000000BB90: 50040006
	v_add_nc_u64_e32 v[4:5], s[2:3], v[0:1]                    // 00000000BB94: 50080002
	v_add_nc_u64_e32 v[0:1], s[4:5], v[0:1]                    // 00000000BB98: 50000004
	global_load_b64 v[6:7], v[2:3], off                        // 00000000BB9C: EE05407C 00000006 00000002
	global_load_b64 v[8:9], v[4:5], off                        // 00000000BBA8: EE05407C 00000008 00000004
	s_wait_loadcnt 0x0                                         // 00000000BBB4: BFC00000
	v_pk_fma_f32 v[2:3], v[8:9], v[8:9], v[6:7] op_sel:[0,0,1] op_sel_hi:[1,0,0]// 00000000BBB8: CC1F2002 0C1A1108
	global_store_b64 v[0:1], v[2:3], off                       // 00000000BBC0: EE06C07C 01000000 00000000
	s_endpgm                                                   // 00000000BBCC: BFB00000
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

000000000000bc00 <shfl_up_in_place>:
	s_clause 0x1                                               // 00000000BC00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000000BC04: F4000080 F800002C
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000BC0C: F4004100 F8000000
	s_wait_xcnt 0x0                                            // 00000000BC14: BFC50000
	s_bfe_u32 s0, ttmp6, 0x4000c                               // 00000000BC18: 9300FF72 0004000C
	s_and_b32 s1, ttmp6, 15                                    // 00000000BC20: 8B018F72
	s_add_co_i32 s0, s0, 1                                     // 00000000BC24: 81008100
	s_getreg_b32 s3, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000BC28: B883199C
	s_mul_i32 s0, ttmp9, s0                                    // 00000000BC2C: 96000075
	v_mbcnt_lo_u32_b32 v2, -1, 0                               // 00000000BC30: D71F0002 000100C1
	s_add_co_i32 s1, s1, s0                                    // 00000000BC38: 81010001
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000BC3C: BF870091
	v_add_nc_u32_e32 v3, -1, v2                                // 00000000BC40: 4A0604C1
	v_cmp_gt_i32_e32 vcc_lo, 0, v3                             // 00000000BC44: 7C880680
	s_wait_kmcnt 0x0                                           // 00000000BC48: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000000BC4C: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s3, 0                                         // 00000000BC54: BF068003
	v_cndmask_b32_e32 v2, v3, v2, vcc_lo                       // 00000000BC58: 02040503
	s_cselect_b32 s0, ttmp9, s1                                // 00000000BC5C: 98000175
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000BC60: BF870119
	v_mad_u32 v0, s0, s2, v0                                   // 00000000BC64: D6350000 04000400
	v_lshlrev_b32_e32 v2, 2, v2                                // 00000000BC6C: 30040482
	global_load_b32 v1, v0, s[6:7] scale_offset                // 00000000BC70: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 00000000BC7C: BFC00000
	ds_bpermute_b32 v1, v2, v1                                 // 00000000BC80: DACC0000 01000102
	s_wait_dscnt 0x0                                           // 00000000BC88: BFC60000
	global_store_b32 v0, v1, s[4:5] scale_offset               // 00000000BC8C: EE068004 00810000 00000000
	s_endpgm                                                   // 00000000BC98: BFB00000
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

000000000000bd00 <saturate>:
	s_clause 0x1                                               // 00000000BD00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000000BD04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000000BD0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000000BD14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000000BD1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000000BD20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000BD24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000000BD28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000000BD2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000000BD30: 81050405
	s_wait_kmcnt 0x0                                           // 00000000BD34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000000BD38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000000BD40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000000BD44: 98040575
	v_mad_u32 v0, s4, s2, v0                                   // 00000000BD48: D6350000 04000404
	s_mov_b32 s2, exec_lo                                      // 00000000BD50: BE82007E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000BD54: BF870001
	v_cmpx_gt_i32_e64 s3, v0                                   // 00000000BD58: D4C4007E 00020003
	s_cbranch_execz 31                                         // 00000000BD60: BFA5001F <saturate+0xe0>
	s_clause 0x1                                               // 00000000BD64: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000BD68: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000BD70: F4002080 F8000010
	s_wait_kmcnt 0x0                                           // 00000000BD78: BFC70000
	s_clause 0x1                                               // 00000000BD7C: BF850001
	global_load_b32 v3, v0, s[6:7] scale_offset                // 00000000BD80: EE050006 00010003 00000000
	global_load_b32 v6, v0, s[2:3] scale_offset                // 00000000BD8C: EE050002 00010006 00000000
	s_wait_xcnt 0x0                                            // 00000000BD98: BFC50000
	v_lshlrev_b32_e32 v0, 2, v0                                // 00000000BD9C: 30000082
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000BDA0: BF870091
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000BDA4: 3402009F
	v_lshl_add_u64 v[4:5], v[0:1], 2, s[4:5]                   // 00000000BDA8: D6520004 00110500
	s_wait_loadcnt 0x0                                         // 00000000BDB0: BFC00000
	v_add_nc_u32_e64 v0, v3, v6 clamp                          // 00000000BDB4: D5258000 00020D03
	v_sub_nc_u32_e64 v1, v3, v6 clamp                          // 00000000BDBC: D5268001 00020D03
	v_add_nc_i32 v2, v3, v6 clamp                              // 00000000BDC4: D7268002 00020D03
	v_sub_nc_i32 v3, v3, v6 clamp                              // 00000000BDCC: D7258003 00020D03
	global_store_b128 v[4:5], v[0:3], off                      // 00000000BDD4: EE07407C 00000000 00000004
	s_endpgm                                                   // 00000000BDE0: BFB00000

000000000000bde4 <_Z3mixjj>:
	s_wait_loadcnt_dscnt 0x0                                   // 00000000BDE4: BFC80000
	s_wait_kmcnt 0x0                                           // 00000000BDE8: BFC70000
	v_dual_add_nc_u32 v2, v0, v1 :: v_dual_bitop2_b32 v1, 7, v1 bitop3:0x40// 00000000BDEC: CF412100 00010087 01400102
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000BDF8: BF870111
	v_add_nc_u32_e32 v3, v2, v0                                // 00000000BDFC: 4A060102
	v_cmp_eq_u32_e32 vcc_lo, 1, v1                             // 00000000BE00: 7C940281
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000BE04: BF870122
	v_dual_add_nc_u32 v4, v3, v0 :: v_dual_cndmask_b32 v2, v2, v3, vcc_lo// 00000000BE08: CF409103 00000102 026A0304
	v_cmp_eq_u32_e32 vcc_lo, 2, v1                             // 00000000BE14: 7C940282
	v_add_nc_u32_e32 v3, v4, v0                                // 00000000BE18: 4A060104
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000BE1C: BF870123
	v_cndmask_b32_e32 v2, v2, v4, vcc_lo                       // 00000000BE20: 02040902
	v_cmp_eq_u32_e32 vcc_lo, 3, v1                             // 00000000BE24: 7C940283
	v_dual_add_nc_u32 v4, v3, v0 :: v_dual_cndmask_b32 v2, v2, v3, vcc_lo// 00000000BE28: CF409103 00000102 026A0304
	v_cmp_eq_u32_e32 vcc_lo, 4, v1                             // 00000000BE34: 7C940284
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000BE38: BF870192
	v_add_nc_u32_e32 v3, v4, v0                                // 00000000BE3C: 4A060104
	v_cndmask_b32_e32 v2, v2, v4, vcc_lo                       // 00000000BE40: 02040902
	v_cmp_eq_u32_e32 vcc_lo, 5, v1                             // 00000000BE44: 7C940285
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000BE48: BF870122
	v_dual_add_nc_u32 v4, v3, v0 :: v_dual_cndmask_b32 v2, v2, v3, vcc_lo// 00000000BE4C: CF409103 00000102 026A0304
	v_cmp_eq_u32_e32 vcc_lo, 6, v1                             // 00000000BE58: 7C940286
	v_dual_add_nc_u32 v3, v4, v0 :: v_dual_lshrrev_b32 v0, 3, v0// 00000000BE5C: CF415104 00000083 00000003
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000BE68: BF870123
	v_cndmask_b32_e32 v2, v2, v4, vcc_lo                       // 00000000BE6C: 02040902
	v_cmp_eq_u32_e32 vcc_lo, 7, v1                             // 00000000BE70: 7C940287
	v_cndmask_b32_e32 v1, v2, v3, vcc_lo                       // 00000000BE74: 02020702
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000BE78: BF870001
	v_xor_b32_e32 v0, v1, v0                                   // 00000000BE7C: 3A000101
	s_set_pc_i64 s[30:31]                                      // 00000000BE80: BE80481E

000000000000be84 <_Z5twicejj>:
	s_wait_loadcnt_dscnt 0x0                                   // 00000000BE84: BFC80000
	s_wait_kmcnt 0x0                                           // 00000000BE88: BFC70000
	s_mov_b32 s2, s33                                          // 00000000BE8C: BE820021
	s_mov_b32 s33, s32                                         // 00000000BE90: BEA10020
	s_xor_saveexec_b32 s0, -1                                  // 00000000BE94: BE8024C1
	scratch_store_b32 off, v8, s33                             // 00000000BE98: ED068021 04000000 00000000
	s_wait_xcnt 0x0                                            // 00000000BEA4: BFC50000
	s_mov_b32 exec_lo, s0                                      // 00000000BEA8: BEFE0000
	v_writelane_b32 v8, s30, 0                                 // 00000000BEAC: D7610008 0001001E
	s_add_co_i32 s32, s32, 16                                  // 00000000BEB4: 81209020
	v_writelane_b32 v8, s31, 1                                 // 00000000BEB8: D7610008 0001021F
	s_get_pc_i64 s[0:1]                                        // 00000000BEC0: BE804700
	s_add_nc_u64 s[0:1], s[0:1], lit64(0xffffffffffffff20)     // 00000000BEC4: A980FE00 FFFFFF20 FFFFFFFF
	v_dual_mov_b32 v5, v1 :: v_dual_mov_b32 v6, v0             // 00000000BED0: CA100101 05060100
	s_swap_pc_i64 s[30:31], s[0:1]                             // 00000000BED8: BE9E4900
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000BEDC: BF870111
	v_dual_mov_b32 v7, v0 :: v_dual_mov_b32 v0, v5             // 00000000BEE0: CA100100 07000105
	v_mov_b32_e32 v1, v6                                       // 00000000BEE8: 7E020306
	s_swap_pc_i64 s[30:31], s[0:1]                             // 00000000BEEC: BE9E4900
	v_readlane_b32 s30, v8, 0                                  // 00000000BEF0: D760001E 00010108
	s_delay_alu instid0(VALU_DEP_3)                            // 00000000BEF8: BF870003
	v_add_nc_u32_e32 v0, v0, v7                                // 00000000BEFC: 4A000F00
	v_readlane_b32 s31, v8, 1                                  // 00000000BF00: D760001F 00010308
	s_mov_b32 s32, s33                                         // 00000000BF08: BEA00021
	s_xor_saveexec_b32 s0, -1                                  // 00000000BF0C: BE8024C1
	scratch_load_b32 v8, off, s33                              // 00000000BF10: ED050021 00000008 00000000
	s_wait_xcnt 0x0                                            // 00000000BF1C: BFC50000
	s_mov_b32 exec_lo, s0                                      // 00000000BF20: BEFE0000
	s_mov_b32 s33, s2                                          // 00000000BF24: BEA10002
	s_wait_loadcnt 0x0                                         // 00000000BF28: BFC00000
	s_set_pc_i64 s[30:31]                                      // 00000000BF2C: BE80481E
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

000000000000c000 <calls>:
	s_clause 0x1                                               // 00000000C000: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000000C004: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000000C00C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000000C014: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000000C01C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000000C020: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000C024: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000000C028: 96040475
	s_mov_b32 s32, 0                                           // 00000000C02C: BEA00080
	s_add_co_i32 s5, s5, s4                                    // 00000000C030: 81050405
	s_wait_kmcnt 0x0                                           // 00000000C034: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000000C038: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000000C040: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000000C044: 98040575
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000C048: BF8700A9
	v_mad_u32 v10, s4, s2, v0                                  // 00000000C04C: D635000A 04000404
	s_mov_b32 s2, exec_lo                                      // 00000000C054: BE82007E
	v_cmpx_gt_i32_e64 s3, v10                                  // 00000000C058: D4C4007E 00021403
	s_cbranch_execz 45                                         // 00000000C060: BFA5002D <calls+0x118>
	s_clause 0x1                                               // 00000000C064: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000C068: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000C070: F4002080 F8000010
	s_wait_xcnt 0x0                                            // 00000000C078: BFC50000
	s_get_pc_i64 s[0:1]                                        // 00000000C07C: BE804700
	s_add_nc_u64 s[0:1], s[0:1], lit64(0xfffffffffffffe04)     // 00000000C080: A980FE00 FFFFFE04 FFFFFFFF
	s_wait_kmcnt 0x0                                           // 00000000C08C: BFC70000
	s_clause 0x1                                               // 00000000C090: BF850001
	global_load_b32 v9, v10, s[6:7] scale_offset               // 00000000C094: EE050006 00010009 0000000A
	global_load_b32 v1, v10, s[2:3] scale_offset               // 00000000C0A0: EE050002 00010001 0000000A
	s_wait_loadcnt 0x1                                         // 00000000C0AC: BFC00001
	v_dual_mov_b32 v0, v9 :: v_dual_ashrrev_i32 v11, 31, v10   // 00000000C0B0: CA2C0109 000A149F
	s_swap_pc_i64 s[30:31], s[0:1]                             // 00000000C0B8: BE9E4900
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000C0BC: BF8700A1
	v_dual_mov_b32 v5, v0 :: v_dual_bitop2_b32 v0, 1, v9 bitop3:0x40// 00000000C0C0: CF212100 00000081 00400905
	s_mov_b32 s0, exec_lo                                      // 00000000C0CC: BE80007E
	v_cmpx_eq_u32_e32 1, v0                                    // 00000000C0D0: 7D940081
	s_cbranch_execz 10                                         // 00000000C0D4: BFA5000A <calls+0x100>
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(SALU_CYCLE_1)// 00000000C0D8: BF8704B2
	v_dual_mov_b32 v0, v5 :: v_dual_mov_b32 v1, v9             // 00000000C0DC: CA100105 00000109
	s_get_pc_i64 s[2:3]                                        // 00000000C0E4: BE824700
	s_add_nc_u64 s[2:3], s[2:3], lit64(0xfffffffffffffcfc)     // 00000000C0E8: A982FE02 FFFFFCFC FFFFFFFF
	s_swap_pc_i64 s[30:31], s[2:3]                             // 00000000C0F4: BE9E4902
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000C0F8: BF870001
	v_add_nc_u32_e32 v5, v0, v5                                // 00000000C0FC: 4A0A0B00
	s_or_b32 exec_lo, exec_lo, s0                              // 00000000C100: 8C7E007E
	v_lshl_add_u64 v[0:1], v[10:11], 2, s[4:5]                 // 00000000C104: D6520000 0011050A
	global_store_b32 v[0:1], v5, off                           // 00000000C10C: EE06807C 02800000 00000000
	s_endpgm                                                   // 00000000C118: BFB00000

000000000000c11c <_Z3op1jj>:
	s_wait_loadcnt_dscnt 0x0                                   // 00000000C11C: BFC80000
	s_wait_kmcnt 0x0                                           // 00000000C120: BFC70000
	v_mad_u32 v0, v0, 3, v1                                    // 00000000C124: D6350000 04050700
	s_set_pc_i64 s[30:31]                                      // 00000000C12C: BE80481E

000000000000c130 <_Z3op2jj>:
	s_wait_loadcnt_dscnt 0x0                                   // 00000000C130: BFC80000
	s_wait_kmcnt 0x0                                           // 00000000C134: BFC70000
	v_lshlrev_b32_e32 v1, 1, v1                                // 00000000C138: 30020281
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000C13C: BF870001
	v_xor_b32_e32 v0, v1, v0                                   // 00000000C140: 3A000101
	s_set_pc_i64 s[30:31]                                      // 00000000C144: BE80481E
	s_nop 0                                                    // 00000000C148: BF800000
	s_nop 0                                                    // 00000000C14C: BF800000
	s_nop 0                                                    // 00000000C150: BF800000
	s_nop 0                                                    // 00000000C154: BF800000
	s_nop 0                                                    // 00000000C158: BF800000
	s_nop 0                                                    // 00000000C15C: BF800000
	s_nop 0                                                    // 00000000C160: BF800000
	s_nop 0                                                    // 00000000C164: BF800000
	s_nop 0                                                    // 00000000C168: BF800000
	s_nop 0                                                    // 00000000C16C: BF800000
	s_nop 0                                                    // 00000000C170: BF800000
	s_nop 0                                                    // 00000000C174: BF800000
	s_nop 0                                                    // 00000000C178: BF800000
	s_nop 0                                                    // 00000000C17C: BF800000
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

000000000000c200 <table_calls>:
	s_mov_b64 s[38:39], s[0:1]                                 // 00000000C200: BEA60100
	s_load_b32 s0, s[4:5], 0x2c                                // 00000000C204: F4000002 F800002C
	s_bfe_u32 s1, ttmp6, 0x4000c                               // 00000000C20C: 9301FF72 0004000C
	s_mov_b64 s[36:37], s[2:3]                                 // 00000000C214: BEA40102
	s_load_b32 s2, s[4:5], 0x18                                // 00000000C218: F4000082 F8000018
	s_add_co_i32 s1, s1, 1                                     // 00000000C220: 81018101
	s_and_b32 s3, ttmp6, 15                                    // 00000000C224: 8B038F72
	s_mul_i32 s1, ttmp9, s1                                    // 00000000C228: 96010175
	s_mov_b64 s[34:35], s[6:7]                                 // 00000000C22C: BEA20106
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000C230: B886199C
	s_add_co_i32 s3, s3, s1                                    // 00000000C234: 81030103
	v_and_b32_e32 v1, 0x3ff, v0                                // 00000000C238: 360200FF 000003FF
	s_mov_b32 s32, 0                                           // 00000000C240: BEA00080
	s_wait_kmcnt 0x0                                           // 00000000C244: BFC70000
	s_and_b32 s0, s0, 0xffff                                   // 00000000C248: 8B00FF00 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000000C250: BF068006
	s_cselect_b32 s1, ttmp9, s3                                // 00000000C254: 98010375
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000C258: BF8700A9
	v_mad_u32 v40, s1, s0, v1                                  // 00000000C25C: D6350028 04040001
	s_mov_b32 s0, exec_lo                                      // 00000000C264: BE80007E
	v_cmpx_gt_i32_e64 s2, v40                                  // 00000000C268: D4C4007E 00025002
	s_cbranch_execz 54                                         // 00000000C270: BFA50036 <table_calls+0x14c>
	s_clause 0x1                                               // 00000000C274: BF850001
	s_load_b64 s[0:1], s[4:5], 0x10                            // 00000000C278: F4002002 F8000010
	s_load_b128 s[52:55], s[4:5], 0x0                          // 00000000C280: F4004D02 F8000000
	s_add_nc_u64 s[48:49], s[4:5], 32                          // 00000000C288: A9B0A004
	s_mov_b32 s33, exec_lo                                     // 00000000C28C: BEA1007E
	s_wait_kmcnt 0x0                                           // 00000000C290: BFC70000
	s_clause 0x1                                               // 00000000C294: BF850001
	global_load_b32 v1, v40, s[0:1] scale_offset               // 00000000C298: EE050000 00010001 00000028
	global_load_b32 v2, v40, s[54:55] scale_offset             // 00000000C2A4: EE050036 00010002 00000028
	s_wait_xcnt 0x1                                            // 00000000C2B0: BFC50001
	s_get_pc_i64 s[0:1]                                        // 00000000C2B4: BE804700
	s_add_nc_u64 s[0:1], s[0:1], 0x9a78                        // 00000000C2B8: A980FE00 00009A78 00000000
	s_wait_loadcnt 0x1                                         // 00000000C2C4: BFC00001
	v_mul_hi_u32 v3, 0xaaaaaaab, v1                            // 00000000C2C8: D72D0003 000202FF AAAAAAAB
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C2D4: BF870091
	v_lshrrev_b32_e32 v3, 1, v3                                // 00000000C2D8: 32060681
	v_lshl_add_u32 v3, v3, 1, v3                               // 00000000C2DC: D6460003 040D0303
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000C2E4: BF870001
	v_sub_nc_u32_e32 v3, v1, v3                                // 00000000C2E8: 4C060701
	global_load_b64 v[4:5], v3, s[0:1] scale_offset            // 00000000C2EC: EE054000 00010004 00000003
	s_wait_loadcnt 0x0                                         // 00000000C2F8: BFC00000
	s_wait_xcnt 0x0                                            // 00000000C2FC: BFC50000
	v_readfirstlane_b32 s0, v4                                 // 00000000C300: 7E000504
	v_readfirstlane_b32 s1, v5                                 // 00000000C304: 7E020505
	s_mov_b32 s50, exec_lo                                     // 00000000C308: BEB2007E
	v_cmpx_eq_u64_e64 s[0:1], v[4:5]                           // 00000000C30C: D4DA007E 00020800
	v_dual_mov_b32 v31, v0 :: v_dual_mov_b32 v0, v2            // 00000000C314: CA100100 1F000102
	s_mov_b64 s[4:5], s[38:39]                                 // 00000000C31C: BE840126
	s_mov_b64 s[6:7], s[36:37]                                 // 00000000C320: BE860124
	s_mov_b64 s[8:9], s[48:49]                                 // 00000000C324: BE880130
	s_mov_b64 s[10:11], s[34:35]                               // 00000000C328: BE8A0122
	s_swap_pc_i64 s[30:31], s[0:1]                             // 00000000C32C: BE9E4900
	v_mov_b32_e32 v3, v0                                       // 00000000C330: 7E060300
	s_xor_b32 exec_lo, exec_lo, s50                            // 00000000C334: 8D7E327E
	s_cbranch_execnz 65519                                     // 00000000C338: BFA6FFEF <table_calls+0xf8>
	s_mov_b32 exec_lo, s33                                     // 00000000C33C: BEFE0021
	global_store_b32 v40, v3, s[52:53] scale_offset            // 00000000C340: EE068034 01810000 00000028
	s_endpgm                                                   // 00000000C34C: BFB00000
	s_nop 0                                                    // 00000000C350: BF800000
	s_nop 0                                                    // 00000000C354: BF800000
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

000000000000c400 <dpp_gfx12>:
	s_load_b32 s4, s[0:1], 0x2c                                // 00000000C400: F4000100 F800002C
	s_bfe_u32 s5, ttmp6, 0x4000c                               // 00000000C408: 9305FF72 0004000C
	s_wait_xcnt 0x0                                            // 00000000C410: BFC50000
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000000C414: F4004000 F8000000
	s_add_co_i32 s5, s5, 1                                     // 00000000C41C: 81058105
	s_and_b32 s6, ttmp6, 15                                    // 00000000C420: 8B068F72
	s_mul_i32 s5, ttmp9, s5                                    // 00000000C424: 96050575
	s_getreg_b32 s7, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000C428: B887199C
	s_add_co_i32 s6, s6, s5                                    // 00000000C42C: 81060506
	v_dual_mov_b32 v1, -1 :: v_dual_mov_b32 v3, -1             // 00000000C430: CF2080C1 000000C1 03000001
	s_wait_kmcnt 0x0                                           // 00000000C43C: BFC70000
	s_and_b32 s4, s4, 0xffff                                   // 00000000C440: 8B04FF04 0000FFFF
	s_cmp_eq_u32 s7, 0                                         // 00000000C448: BF068007
	s_cselect_b32 s5, ttmp9, s6                                // 00000000C44C: 98050675
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(VALU_DEP_2)// 00000000C450: BF870159
	v_mad_u32 v0, s5, s4, v0                                   // 00000000C454: D6350000 04000805
	global_load_b32 v5, v0, s[2:3] scale_offset                // 00000000C45C: EE050002 00010005 00000000
	v_mul_lo_u32 v6, v0, 6                                     // 00000000C468: D72C0006 00010D00
	s_wait_xcnt 0x0                                            // 00000000C470: BFC50000
	v_dual_mov_b32 v0, -1 :: v_dual_mov_b32 v2, -1             // 00000000C474: CF2080C1 000000C1 02000000
	v_ashrrev_i32_e32 v7, 31, v6                               // 00000000C480: 340E0C9F
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000C484: BF870001
	v_lshl_add_u64 v[6:7], v[6:7], 2, s[0:1]                   // 00000000C488: D6520006 00010506
	s_wait_loadcnt 0x0                                         // 00000000C490: BFC00000
	v_mov_b32_e32 v4, v5                                       // 00000000C494: 7E080305
	v_mov_b32_dpp v0, v5 row_share:3 row_mask:0xf bank_mask:0xf// 00000000C498: 7E0002FA FF015305
	v_mov_b32_dpp v1, v5 row_xmask:5 row_mask:0xf bank_mask:0xf// 00000000C4A0: 7E0202FA FF016505
	v_mov_b32_dpp v2, v5 quad_perm:[3,2,1,0] row_mask:0xf bank_mask:0xf// 00000000C4A8: 7E0402FA FF001B05
	v_mov_b32_dpp v3, v5 row_shr:1 row_mask:0xf bank_mask:0xf  // 00000000C4B0: 7E0602FA FF011105
	v_mov_b32_dpp v4, v4 dpp8:[0,1,2,3,4,5,6,7]                // 00000000C4B8: 7E0802E9 FAC68804
	v_mov_b32_dpp v5, v5 dpp8:[1,2,3,4,5,6,7,0]                // 00000000C4C0: 7E0A02E9 1F58D105
	s_clause 0x1                                               // 00000000C4C8: BF850001
	global_store_b128 v[6:7], v[0:3], off                      // 00000000C4CC: EE07407C 00000000 00000006
	global_store_b64 v[6:7], v[4:5], off offset:16             // 00000000C4D8: EE06C07C 02000000 00001006
	s_endpgm                                                   // 00000000C4E4: BFB00000
	s_nop 0                                                    // 00000000C4E8: BF800000
	s_nop 0                                                    // 00000000C4EC: BF800000
	s_nop 0                                                    // 00000000C4F0: BF800000
	s_nop 0                                                    // 00000000C4F4: BF800000
	s_nop 0                                                    // 00000000C4F8: BF800000
	s_nop 0                                                    // 00000000C4FC: BF800000

000000000000c500 <wide_math>:
	s_clause 0x1                                               // 00000000C500: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000000C504: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000000C50C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000000C514: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000000C51C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000000C520: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000C524: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000000C528: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000000C52C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000000C530: 81050405
	s_wait_kmcnt 0x0                                           // 00000000C534: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000000C538: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000000C540: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000000C544: 98040575
	v_mad_u32 v0, s4, s2, v0                                   // 00000000C548: D6350000 04000404
	s_mov_b32 s2, exec_lo                                      // 00000000C550: BE82007E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000C554: BF870001
	v_cmpx_gt_i32_e64 s3, v0                                   // 00000000C558: D4C4007E 00020003
	s_cbranch_execz 62                                         // 00000000C560: BFA5003E <wide_math+0x15c>
	s_clause 0x1                                               // 00000000C564: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000C568: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000C570: F4002080 F8000010
	s_wait_xcnt 0x0                                            // 00000000C578: BFC50000
	s_mov_b64 s[0:1], lit64(0x3fd7ae147ae147ae)                // 00000000C57C: BE8001FE 7AE147AE 3FD7AE14
	s_wait_kmcnt 0x0                                           // 00000000C588: BFC70000
	s_clause 0x1                                               // 00000000C58C: BF850001
	global_load_b32 v7, v0, s[6:7] scale_offset                // 00000000C590: EE050006 00010007 00000000
	global_load_b32 v10, v0, s[2:3] scale_offset               // 00000000C59C: EE050002 0001000A 00000000
	s_wait_xcnt 0x0                                            // 00000000C5A8: BFC50000
	v_lshl_add_u32 v0, v0, 1, v0                               // 00000000C5AC: D6460000 04010300
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C5B4: BF870091
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000C5B8: 3402009F
	v_lshl_add_u64 v[8:9], v[0:1], 3, s[4:5]                   // 00000000C5BC: D6520008 00110700
	s_wait_loadcnt 0x1                                         // 00000000C5C4: BFC00001
	v_cvt_f64_u32_e32 v[2:3], v7                               // 00000000C5C8: 7E042D07
	s_wait_loadcnt 0x0                                         // 00000000C5CC: BFC00000
	v_cvt_f64_u32_e32 v[4:5], v10                              // 00000000C5D0: 7E082D0A
	v_mad_u32 v6, v10, v7, 0x3039                              // 00000000C5D4: D6350006 03FE0F0A 00003039
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 00000000C5E0: BF8704A2
	v_fma_f64 v[4:5], v[2:3], s[0:1], -v[4:5]                  // 00000000C5E4: D6140004 84100102
	s_mov_b64 s[0:1], lit64(0x123456789abcdef)                 // 00000000C5EC: BE8001FE 89ABCDEF 01234567
	v_mad_nc_u64_u32 v[2:3], 0x7f4a7c15, v10, s[0:1]           // 00000000C5F8: D6FA0002 000214FF 7F4A7C15
	s_mov_b64 s[0:1], lit64(0x3ff000001ad7f29b)                // 00000000C604: BE8001FE 1AD7F29B 3FF00000
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000C610: BF870121
	v_mad_u32 v3, 0x7f4a7c15, v7, v3                           // 00000000C614: D6350003 040E0EFF 7F4A7C15
	v_alignbit_b32 v7, v7, v10, 17                             // 00000000C620: D6160007 02461507
	v_mad_u32 v3, 0x9e3779b9, v10, v3                          // 00000000C628: D6350003 040E14FF 9E3779B9
	v_fmaak_f64 v[4:5], s[0:1], v[4:5], lit64(0xc21e449a94000000)// 00000000C634: 48080800 94000000 C21E449A
	s_clause 0x1                                               // 00000000C640: BF850001
	global_store_b128 v[8:9], v[2:5], off                      // 00000000C644: EE07407C 01000000 00000008
	global_store_b64 v0, v[6:7], s[4:5] offset:16 scale_offset // 00000000C650: EE06C004 03010000 00001000
	s_endpgm                                                   // 00000000C65C: BFB00000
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

000000000000c700 <buffer_copy>:
	s_clause 0x2                                               // 00000000C700: BF850002
	s_load_b32 s2, s[0:1], 0x2c                                // 00000000C704: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000000C70C: F40000C0 F8000018
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000C714: F4004100 F8000000
	s_wait_xcnt 0x0                                            // 00000000C71C: BFC50000
	s_bfe_u32 s0, ttmp6, 0x4000c                               // 00000000C720: 9300FF72 0004000C
	s_and_b32 s1, ttmp6, 15                                    // 00000000C728: 8B018F72
	s_add_co_i32 s0, s0, 1                                     // 00000000C72C: 81008100
	s_getreg_b32 s8, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000C730: B888199C
	s_mul_i32 s0, ttmp9, s0                                    // 00000000C734: 96000075
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000C738: BF870009
	s_add_co_i32 s1, s1, s0                                    // 00000000C73C: 81010001
	s_wait_kmcnt 0x0                                           // 00000000C740: BFC70000
	s_and_b32 s0, s2, 0xffff                                   // 00000000C744: 8B00FF02 0000FFFF
	s_cmp_eq_u32 s8, 0                                         // 00000000C74C: BF068008
	s_mov_b32 s8, 0                                            // 00000000C750: BE880080
	s_cselect_b32 s1, ttmp9, s1                                // 00000000C754: 98010175
	s_lshl_b32 s2, s3, 2                                       // 00000000C758: 84028203
	s_mul_i32 s1, s1, s0                                       // 00000000C75C: 96010001
	s_lshl_b32 s9, s3, 27                                      // 00000000C760: 84099B03
	v_add_lshl_u32 v0, s1, v0, 2                               // 00000000C764: D6470000 020A0001
	s_ashr_i32 s3, s2, 31                                      // 00000000C76C: 86039F02
	s_or_b64 s[0:1], s[6:7], s[8:9]                            // 00000000C770: 8C800806
	s_lshr_b64 s[2:3], s[2:3], 7                               // 00000000C774: 85828702
	buffer_load_b32 v1, v0, s[0:3], null offen                 // 00000000C778: C405007C 40800001 00000000
	s_wait_xcnt 0x0                                            // 00000000C784: BFC50000
	s_or_b64 s[0:1], s[4:5], lit64(0xfe00000000000000)         // 00000000C788: 8C80FE04 00000000 FE000000
	s_mov_b32 s2, 0xffffff                                     // 00000000C794: BE8200FF 00FFFFFF
	s_mov_b32 s3, s8                                           // 00000000C79C: BE830008
	s_wait_loadcnt 0x0                                         // 00000000C7A0: BFC00000
	v_add_nc_u32_e32 v1, 1, v1                                 // 00000000C7A4: 4A020281
	buffer_store_b32 v1, v0, s[0:3], null offen                // 00000000C7A8: C406807C 40800001 00000000
	s_endpgm                                                   // 00000000C7B4: BFB00000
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

000000000000c800 <scalar_small>:
	s_clause 0x1                                               // 00000000C800: BF850001
	s_load_b96 s[4:6], s[0:1], 0x10                            // 00000000C804: F400A100 F8000010
	s_load_b32 s8, s[0:1], 0x2c                                // 00000000C80C: F4000200 F800002C
	s_wait_kmcnt 0x0                                           // 00000000C814: BFC70000
	s_ashr_i32 s3, s6, 31                                      // 00000000C818: 86039F06
	s_mov_b32 s2, s6                                           // 00000000C81C: BE820006
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000C820: BF870499
	s_add_nc_u64 s[4:5], s[4:5], s[2:3]                        // 00000000C824: A9840204
	s_add_nc_u64 s[2:3], s[4:5], s[2:3]                        // 00000000C828: A9820204
	s_clause 0x1                                               // 00000000C82C: BF850001
	s_load_i16 s9, s[2:3], 0x2                                 // 00000000C830: F4014241 F8000002
	s_load_u8 s10, s[4:5], 0x0                                 // 00000000C838: F4012282 F8000000
	s_load_b64 s[6:7], s[0:1], 0x0                             // 00000000C840: F4002180 F8000000
	s_wait_xcnt 0x0                                            // 00000000C848: BFC50000
	s_bfe_u32 s0, ttmp6, 0x4000c                               // 00000000C84C: 9300FF72 0004000C
	s_and_b32 s2, ttmp6, 15                                    // 00000000C854: 8B028F72
	s_add_co_i32 s0, s0, 1                                     // 00000000C858: 81008100
	s_getreg_b32 s3, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000C85C: B883199C
	s_mul_i32 s0, ttmp9, s0                                    // 00000000C860: 96000075
	s_and_b32 s1, s8, 0xffff                                   // 00000000C864: 8B01FF08 0000FFFF
	s_add_co_i32 s2, s2, s0                                    // 00000000C86C: 81020002
	s_cmp_eq_u32 s3, 0                                         // 00000000C870: BF068003
	s_cselect_b32 s0, ttmp9, s2                                // 00000000C874: 98000275
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_2) | instid1(SALU_CYCLE_1)// 00000000C878: BF8704B9
	v_mad_u32 v0, s0, s1, v0                                   // 00000000C87C: D6350000 04000200
	s_wait_kmcnt 0x0                                           // 00000000C884: BFC70000
	s_mul_i32 s0, s9, 3                                        // 00000000C888: 96008309
	s_add_co_i32 s0, s0, s10                                   // 00000000C88C: 81000A00
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000C890: BF870009
	v_mov_b32_e32 v1, s0                                       // 00000000C894: 7E020200
	global_store_b32 v0, v1, s[6:7] scale_offset               // 00000000C898: EE068006 00810000 00000000
	s_endpgm                                                   // 00000000C8A4: BFB00000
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

000000000000c900 <wmma12>:
	s_clause 0x1                                               // 00000000C900: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000C904: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000C90C: F4002080 F8000010
	v_and_b32_e32 v2, 0x3f0, v0                                // 00000000C914: 360400FF 000003F0
	v_and_b32_e32 v106, 15, v0                                 // 00000000C91C: 36D4008F
	s_wait_xcnt 0x0                                            // 00000000C920: BFC50000
	s_mov_b32 s0, 6                                            // 00000000C924: BE800086
	s_mov_b32 s1, 4                                            // 00000000C928: BE810084
	s_mov_b32 s8, 0                                            // 00000000C92C: BE880080
	s_mov_b32 s9, 0                                            // 00000000C930: BE890080
	v_dual_lshlrev_b32 v18, 5, v106 :: v_dual_lshrrev_b32 v51, 4, v0// 00000000C934: CF455085 006A0084 33000012
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000C940: BF870111
	v_dual_lshlrev_b32 v117, 7, v0 :: v_dual_add_nc_u32 v17, v2, v18// 00000000C944: CF450087 00000102 11001275
	v_dual_lshlrev_b32 v1, 2, v106 :: v_dual_lshlrev_b32 v50, 3, v51// 00000000C950: CF451082 006A0083 32003301
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000C95C: BF870112
	v_dual_lshlrev_b32 v116, 5, v51 :: v_dual_lshlrev_b32 v20, 2, v17// 00000000C960: CF451085 00330082 14001174
	v_lshl_or_b32 v21, v2, 6, v1                               // 00000000C96C: D6560015 04050D02
	s_wait_kmcnt 0x0                                           // 00000000C974: BFC70000
	global_load_b32 v2, v21, s[2:3]                            // 00000000C978: EE050002 00000002 00000015
	s_wait_loadcnt 0x0                                         // 00000000C984: BFC00000
	v_mul_hi_u32 v3, 0x4ec4ec4f, v2                            // 00000000C988: D72D0003 000204FF 4EC4EC4F
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C994: BF870091
	v_lshrrev_b32_e32 v3, 2, v3                                // 00000000C998: 32060682
	v_mul_lo_u32 v3, v3, 13                                    // 00000000C99C: D72C0003 00011B03
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C9A4: BF870091
	v_sub_nc_u32_e32 v2, v2, v3                                // 00000000C9A8: 4C040702
	v_add_nc_u32_e32 v2, -6, v2                                // 00000000C9AC: 4A0404C6
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C9B0: BF870091
	v_cvt_f32_i32_e32 v2, v2                                   // 00000000C9B4: 7E040B02
	v_cvt_f16_f32_e32 v2, v2                                   // 00000000C9B8: 7E041502
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000C9BC: BF870001
	v_mul_f16_e32 v16, 0.5, v2                                 // 00000000C9C0: 6A2004F0
	s_clause 0x4                                               // 00000000C9C4: BF850004
	global_load_b32 v19, v17, s[6:7] offset:56 scale_offset    // 00000000C9C8: EE050006 00010013 00003811
	global_load_b128 v[6:9], v20, s[6:7] offset:32             // 00000000C9D4: EE05C006 00000006 00002014
	global_load_b128 v[10:13], v20, s[6:7] offset:16           // 00000000C9E0: EE05C006 0000000A 00001014
	global_load_b128 v[2:5], v20, s[6:7]                       // 00000000C9EC: EE05C006 00000002 00000014
	global_load_b64 v[14:15], v20, s[6:7] offset:48            // 00000000C9F8: EE054006 0000000E 00003014
	s_wait_loadcnt 0x1                                         // 00000000CA04: BFC00001
	s_wait_xcnt 0x4                                            // 00000000CA08: BFC50004
	v_mul_hi_u32 v17, 0xf0f0f0f1, v2                           // 00000000CA0C: D72D0011 000204FF F0F0F0F1
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CA18: BF870091
	v_lshrrev_b32_e32 v17, 4, v17                              // 00000000CA1C: 32222284
	v_lshl_add_u32 v17, v17, 4, v17                            // 00000000CA20: D6460011 04450911
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000CA28: BF8700A1
	v_sub_nc_u32_e32 v2, v2, v17                               // 00000000CA2C: 4C042302
	v_mul_hi_u32 v17, 0xf0f0f0f1, v3                           // 00000000CA30: D72D0011 000206FF F0F0F0F1
	v_lshrrev_b32_e32 v17, 4, v17                              // 00000000CA3C: 32222284
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CA40: BF870091
	v_lshl_add_u32 v17, v17, 4, v17                            // 00000000CA44: D6460011 04450911
	v_dual_sub_nc_u32 v3, v3, v17 :: v_dual_add_nc_u32 v2, -8, v2// 00000000CA4C: CF510103 001100C8 02000203
	v_or_b32_e32 v17, 0x80, v21                                // 00000000CA58: 38222AFF 00000080
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000CA60: BF870192
	v_add_nc_u32_e32 v3, -8, v3                                // 00000000CA64: 4A0606C8
	v_cvt_f32_i32_e32 v2, v2                                   // 00000000CA68: 7E040B02
	global_load_b32 v17, v17, s[2:3]                           // 00000000CA6C: EE050002 00000011 00000011
	v_cvt_f32_i32_e32 v3, v3                                   // 00000000CA78: 7E060B03
	v_cvt_f16_f32_e32 v2, v2                                   // 00000000CA7C: 7E041502
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CA80: BF870092
	v_cvt_f16_f32_e32 v3, v3                                   // 00000000CA84: 7E061503
	v_pack_b32_f16 v2, v2, v3                                  // 00000000CA88: D7110002 00020702
	global_load_b32 v3, v21, s[2:3] offset:64                  // 00000000CA90: EE050002 00000003 00004015
	v_pk_mul_f16 v2, 0x3400, v2 op_sel_hi:[0,1]                // 00000000CA9C: CC104002 100204FF 00003400
	s_wait_loadcnt 0x0                                         // 00000000CAA8: BFC00000
	v_mul_hi_u32 v20, 0x4ec4ec4f, v3                           // 00000000CAAC: D72D0014 000206FF 4EC4EC4F
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CAB8: BF870091
	v_lshrrev_b32_e32 v20, 2, v20                              // 00000000CABC: 32282882
	v_mul_lo_u32 v20, v20, 13                                  // 00000000CAC0: D72C0014 00011B14
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000CAC8: BF8700A1
	v_sub_nc_u32_e32 v3, v3, v20                               // 00000000CACC: 4C062903
	v_mul_hi_u32 v20, 0x4ec4ec4f, v17                          // 00000000CAD0: D72D0014 000222FF 4EC4EC4F
	v_dual_lshrrev_b32 v20, 2, v20 :: v_dual_add_nc_u32 v3, -6, v3// 00000000CADC: CF550082 001400C6 03000314
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000CAE8: BF870111
	v_mul_lo_u32 v20, v20, 13                                  // 00000000CAEC: D72C0014 00011B14
	v_cvt_f32_i32_e32 v3, v3                                   // 00000000CAF4: 7E060B03
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000CAF8: BF870191
	v_cvt_f16_f32_e32 v3, v3                                   // 00000000CAFC: 7E061503
	v_sub_nc_u32_e32 v17, v17, v20                             // 00000000CB00: 4C222911
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CB04: BF870091
	v_add_nc_u32_e32 v17, -6, v17                              // 00000000CB08: 4A2222C6
	v_cvt_f32_i32_e32 v17, v17                                 // 00000000CB0C: 7E220B11
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CB10: BF870091
	v_cvt_f16_f32_e32 v17, v17                                 // 00000000CB14: 7E221511
	v_pack_b32_f16 v3, v3, v17                                 // 00000000CB18: D7110003 00022303
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000CB20: BF870121
	v_pk_mul_f16 v17, v3, 0.5 op_sel_hi:[1,0]                  // 00000000CB24: CC104011 0801E103
	v_mul_hi_u32 v3, 0xf0f0f0f1, v4                            // 00000000CB2C: D72D0003 000208FF F0F0F0F1
	v_pack_b32_f16 v16, v16, v17                               // 00000000CB38: D7110010 00022310
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CB40: BF870092
	v_lshrrev_b32_e32 v3, 4, v3                                // 00000000CB44: 32060684
	v_lshl_add_u32 v3, v3, 4, v3                               // 00000000CB48: D6460003 040D0903
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000CB50: BF8700A1
	v_sub_nc_u32_e32 v3, v4, v3                                // 00000000CB54: 4C060704
	v_mul_hi_u32 v4, 0xf0f0f0f1, v5                            // 00000000CB58: D72D0004 00020AFF F0F0F0F1
	v_lshrrev_b32_e32 v4, 4, v4                                // 00000000CB64: 32080884
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CB68: BF870091
	v_lshl_add_u32 v4, v4, 4, v4                               // 00000000CB6C: D6460004 04110904
	v_dual_sub_nc_u32 v4, v5, v4 :: v_dual_add_nc_u32 v3, -8, v3// 00000000CB74: CF510105 000400C8 03000304
	v_or_b32_e32 v5, 0x100, v21                                // 00000000CB80: 380A2AFF 00000100
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000CB88: BF870192
	v_add_nc_u32_e32 v4, -8, v4                                // 00000000CB8C: 4A0808C8
	v_cvt_f32_i32_e32 v3, v3                                   // 00000000CB90: 7E060B03
	global_load_b32 v5, v5, s[2:3]                             // 00000000CB94: EE050002 00000005 00000005
	v_cvt_f32_i32_e32 v4, v4                                   // 00000000CBA0: 7E080B04
	v_cvt_f16_f32_e32 v3, v3                                   // 00000000CBA4: 7E061503
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CBA8: BF870092
	v_cvt_f16_f32_e32 v4, v4                                   // 00000000CBAC: 7E081504
	v_pack_b32_f16 v3, v3, v4                                  // 00000000CBB0: D7110003 00020903
	global_load_b32 v4, v21, s[2:3] offset:192                 // 00000000CBB8: EE050002 00000004 0000C015
	v_pk_mul_f16 v3, 0x3400, v3 op_sel_hi:[0,1]                // 00000000CBC4: CC104003 100206FF 00003400
	s_wait_loadcnt 0x0                                         // 00000000CBD0: BFC00000
	v_mul_hi_u32 v20, 0x4ec4ec4f, v4                           // 00000000CBD4: D72D0014 000208FF 4EC4EC4F
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CBE0: BF870091
	v_lshrrev_b32_e32 v20, 2, v20                              // 00000000CBE4: 32282882
	v_mul_lo_u32 v20, v20, 13                                  // 00000000CBE8: D72C0014 00011B14
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000CBF0: BF8700A1
	v_sub_nc_u32_e32 v4, v4, v20                               // 00000000CBF4: 4C082904
	v_mul_hi_u32 v20, 0x4ec4ec4f, v5                           // 00000000CBF8: D72D0014 00020AFF 4EC4EC4F
	v_lshrrev_b32_e32 v20, 2, v20                              // 00000000CC04: 32282882
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000CC08: BF870113
	v_add_nc_u32_e32 v4, -6, v4                                // 00000000CC0C: 4A0808C6
	v_mul_lo_u32 v20, v20, 13                                  // 00000000CC10: D72C0014 00011B14
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CC18: BF870092
	v_cvt_f32_i32_e32 v4, v4                                   // 00000000CC1C: 7E080B04
	v_cvt_f16_f32_e32 v4, v4                                   // 00000000CC20: 7E081504
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CC24: BF870093
	v_sub_nc_u32_e32 v5, v5, v20                               // 00000000CC28: 4C0A2905
	v_add_nc_u32_e32 v5, -6, v5                                // 00000000CC2C: 4A0A0AC6
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CC30: BF870091
	v_cvt_f32_i32_e32 v5, v5                                   // 00000000CC34: 7E0A0B05
	v_cvt_f16_f32_e32 v5, v5                                   // 00000000CC38: 7E0A1505
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000CC3C: BF870121
	v_pack_b32_f16 v4, v4, v5                                  // 00000000CC40: D7110004 00020B04
	v_mul_hi_u32 v5, 0xf0f0f0f1, v11                           // 00000000CC48: D72D0005 000216FF F0F0F0F1
	v_pk_mul_f16 v20, v4, 0.5 op_sel_hi:[1,0]                  // 00000000CC54: CC104014 0801E104
	v_mul_hi_u32 v4, 0xf0f0f0f1, v10                           // 00000000CC5C: D72D0004 000214FF F0F0F0F1
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000CC68: BF870212
	v_alignbit_b32 v17, v20, v17, 16                           // 00000000CC6C: D6160011 02422314
	v_lshrrev_b32_e32 v5, 4, v5                                // 00000000CC74: 320A0A84
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CC78: BF870091
	v_lshl_add_u32 v5, v5, 4, v5                               // 00000000CC7C: D6460005 04150905
	v_dual_lshrrev_b32 v4, 4, v4 :: v_dual_sub_nc_u32 v5, v11, v5// 00000000CC84: CF554084 0004010B 05000504
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CC90: BF870091
	v_lshl_add_u32 v4, v4, 4, v4                               // 00000000CC94: D6460004 04110904
	v_dual_add_nc_u32 v5, -8, v5 :: v_dual_sub_nc_u32 v4, v10, v4// 00000000CC9C: CF4140C8 0005010A 04000405
	v_or_b32_e32 v10, 0x180, v21                               // 00000000CCA8: 38142AFF 00000180
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000CCB0: BF870192
	v_cvt_f32_i32_e32 v5, v5                                   // 00000000CCB4: 7E0A0B05
	v_add_nc_u32_e32 v4, -8, v4                                // 00000000CCB8: 4A0808C8
	global_load_b32 v10, v10, s[2:3]                           // 00000000CCBC: EE050002 0000000A 0000000A
	v_cvt_f16_f32_e32 v5, v5                                   // 00000000CCC8: 7E0A1505
	v_cvt_f32_i32_e32 v4, v4                                   // 00000000CCCC: 7E080B04
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CCD0: BF870091
	v_cvt_f16_f32_e32 v4, v4                                   // 00000000CCD4: 7E081504
	v_pack_b32_f16 v4, v4, v5                                  // 00000000CCD8: D7110004 00020B04
	global_load_b32 v5, v21, s[2:3] offset:320                 // 00000000CCE0: EE050002 00000005 00014015
	v_pk_mul_f16 v4, 0x3400, v4 op_sel_hi:[0,1]                // 00000000CCEC: CC104004 100208FF 00003400
	s_wait_loadcnt 0x0                                         // 00000000CCF8: BFC00000
	v_mul_hi_u32 v11, 0x4ec4ec4f, v5                           // 00000000CCFC: D72D000B 00020AFF 4EC4EC4F
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CD08: BF870091
	v_lshrrev_b32_e32 v11, 2, v11                              // 00000000CD0C: 32161682
	v_mul_lo_u32 v11, v11, 13                                  // 00000000CD10: D72C000B 00011B0B
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000CD18: BF870121
	v_sub_nc_u32_e32 v5, v5, v11                               // 00000000CD1C: 4C0A1705
	v_mul_hi_u32 v11, 0x4ec4ec4f, v10                          // 00000000CD20: D72D000B 000214FF 4EC4EC4F
	v_add_nc_u32_e32 v5, -6, v5                                // 00000000CD2C: 4A0A0AC6
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000CD30: BF870191
	v_cvt_f32_i32_e32 v5, v5                                   // 00000000CD34: 7E0A0B05
	v_lshrrev_b32_e32 v11, 2, v11                              // 00000000CD38: 32161682
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000CD3C: BF870112
	v_cvt_f16_f32_e32 v5, v5                                   // 00000000CD40: 7E0A1505
	v_mul_lo_u32 v11, v11, 13                                  // 00000000CD44: D72C000B 00011B0B
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000CD4C: BF870121
	v_sub_nc_u32_e32 v10, v10, v11                             // 00000000CD50: 4C14170A
	v_mul_hi_u32 v11, 0xf0f0f0f1, v13                          // 00000000CD54: D72D000B 00021AFF F0F0F0F1
	v_add_nc_u32_e32 v10, -6, v10                              // 00000000CD60: 4A1414C6
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000CD64: BF870191
	v_cvt_f32_i32_e32 v10, v10                                 // 00000000CD68: 7E140B0A
	v_lshrrev_b32_e32 v11, 4, v11                              // 00000000CD6C: 32161684
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000CD70: BF870112
	v_cvt_f16_f32_e32 v10, v10                                 // 00000000CD74: 7E14150A
	v_lshl_add_u32 v11, v11, 4, v11                            // 00000000CD78: D646000B 042D090B
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000CD80: BF870112
	v_pack_b32_f16 v5, v5, v10                                 // 00000000CD84: D7110005 00021505
	v_sub_nc_u32_e32 v11, v13, v11                             // 00000000CD8C: 4C16170D
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_3)// 00000000CD90: BF8701A2
	v_pk_mul_f16 v10, v5, 0.5 op_sel_hi:[1,0]                  // 00000000CD94: CC10400A 0801E105
	v_mul_hi_u32 v5, 0xf0f0f0f1, v12                           // 00000000CD9C: D72D0005 000218FF F0F0F0F1
	v_add_nc_u32_e32 v11, -8, v11                              // 00000000CDA8: 4A1616C8
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000CDAC: BF870191
	v_cvt_f32_i32_e32 v11, v11                                 // 00000000CDB0: 7E160B0B
	v_lshrrev_b32_e32 v5, 4, v5                                // 00000000CDB4: 320A0A84
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000CDB8: BF870112
	v_cvt_f16_f32_e32 v11, v11                                 // 00000000CDBC: 7E16150B
	v_lshl_add_u32 v5, v5, 4, v5                               // 00000000CDC0: D6460005 04150905
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000CDC8: BF870121
	v_sub_nc_u32_e32 v5, v12, v5                               // 00000000CDCC: 4C0A0B0C
	v_or_b32_e32 v12, 0x200, v21                               // 00000000CDD0: 38182AFF 00000200
	v_add_nc_u32_e32 v5, -8, v5                                // 00000000CDD8: 4A0A0AC8
	global_load_b32 v12, v12, s[2:3]                           // 00000000CDDC: EE050002 0000000C 0000000C
	v_cvt_f32_i32_e32 v5, v5                                   // 00000000CDE8: 7E0A0B05
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CDEC: BF870091
	v_cvt_f16_f32_e32 v5, v5                                   // 00000000CDF0: 7E0A1505
	v_pack_b32_f16 v5, v5, v11                                 // 00000000CDF4: D7110005 00021705
	global_load_b32 v11, v21, s[2:3] offset:448                // 00000000CDFC: EE050002 0000000B 0001C015
	v_pk_mul_f16 v5, 0x3400, v5 op_sel_hi:[0,1]                // 00000000CE08: CC104005 10020AFF 00003400
	s_wait_loadcnt 0x0                                         // 00000000CE14: BFC00000
	v_mul_hi_u32 v13, 0x4ec4ec4f, v11                          // 00000000CE18: D72D000D 000216FF 4EC4EC4F
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CE24: BF870091
	v_lshrrev_b32_e32 v13, 2, v13                              // 00000000CE28: 321A1A82
	v_mul_lo_u32 v13, v13, 13                                  // 00000000CE2C: D72C000D 00011B0D
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000CE34: BF8700A1
	v_sub_nc_u32_e32 v11, v11, v13                             // 00000000CE38: 4C161B0B
	v_mul_hi_u32 v13, 0x4ec4ec4f, v12                          // 00000000CE3C: D72D000D 000218FF 4EC4EC4F
	v_dual_lshrrev_b32 v13, 2, v13 :: v_dual_add_nc_u32 v11, -6, v11// 00000000CE48: CF550082 000D00C6 0B000B0D
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000CE54: BF870111
	v_mul_lo_u32 v13, v13, 13                                  // 00000000CE58: D72C000D 00011B0D
	v_cvt_f32_i32_e32 v11, v11                                 // 00000000CE60: 7E160B0B
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000CE64: BF870191
	v_cvt_f16_f32_e32 v11, v11                                 // 00000000CE68: 7E16150B
	v_sub_nc_u32_e32 v12, v12, v13                             // 00000000CE6C: 4C181B0C
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CE70: BF870091
	v_add_nc_u32_e32 v12, -6, v12                              // 00000000CE74: 4A1818C6
	v_cvt_f32_i32_e32 v12, v12                                 // 00000000CE78: 7E180B0C
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CE7C: BF870091
	v_cvt_f16_f32_e32 v12, v12                                 // 00000000CE80: 7E18150C
	v_pack_b32_f16 v11, v11, v12                               // 00000000CE84: D711000B 0002190B
	v_mul_hi_u32 v12, 0xf0f0f0f1, v6                           // 00000000CE8C: D72D000C 00020CFF F0F0F0F1
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000CE98: BF870112
	v_pk_mul_f16 v11, v11, 0.5 op_sel_hi:[1,0]                 // 00000000CE9C: CC10400B 0801E10B
	v_lshrrev_b32_e32 v12, 4, v12                              // 00000000CEA4: 32181884
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CEA8: BF870091
	v_lshl_add_u32 v12, v12, 4, v12                            // 00000000CEAC: D646000C 0431090C
	v_sub_nc_u32_e32 v6, v6, v12                               // 00000000CEB4: 4C0C1906
	v_mul_hi_u32 v12, 0xf0f0f0f1, v7                           // 00000000CEB8: D72D000C 00020EFF F0F0F0F1
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CEC4: BF870091
	v_dual_lshrrev_b32 v12, 4, v12 :: v_dual_add_nc_u32 v6, -8, v6// 00000000CEC8: CF550084 000C00C8 0600060C
	v_lshl_add_u32 v12, v12, 4, v12                            // 00000000CED4: D646000C 0431090C
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000CEDC: BF870112
	v_cvt_f32_i32_e32 v6, v6                                   // 00000000CEE0: 7E0C0B06
	v_sub_nc_u32_e32 v7, v7, v12                               // 00000000CEE4: 4C0E1907
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_3)// 00000000CEE8: BF8701A2
	v_cvt_f16_f32_e32 v6, v6                                   // 00000000CEEC: 7E0C1506
	v_or_b32_e32 v12, 0x280, v21                               // 00000000CEF0: 38182AFF 00000280
	v_add_nc_u32_e32 v7, -8, v7                                // 00000000CEF8: 4A0E0EC8
	global_load_b32 v12, v12, s[2:3]                           // 00000000CEFC: EE050002 0000000C 0000000C
	v_cvt_f32_i32_e32 v7, v7                                   // 00000000CF08: 7E0E0B07
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CF0C: BF870091
	v_cvt_f16_f32_e32 v7, v7                                   // 00000000CF10: 7E0E1507
	v_pack_b32_f16 v6, v6, v7                                  // 00000000CF14: D7110006 00020F06
	global_load_b32 v7, v21, s[2:3] offset:576                 // 00000000CF1C: EE050002 00000007 00024015
	v_pk_mul_f16 v6, 0x3400, v6 op_sel_hi:[0,1]                // 00000000CF28: CC104006 10020CFF 00003400
	s_wait_loadcnt 0x0                                         // 00000000CF34: BFC00000
	v_mul_hi_u32 v13, 0x4ec4ec4f, v7                           // 00000000CF38: D72D000D 00020EFF 4EC4EC4F
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CF44: BF870091
	v_lshrrev_b32_e32 v13, 2, v13                              // 00000000CF48: 321A1A82
	v_mul_lo_u32 v13, v13, 13                                  // 00000000CF4C: D72C000D 00011B0D
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000CF54: BF8700A1
	v_sub_nc_u32_e32 v7, v7, v13                               // 00000000CF58: 4C0E1B07
	v_mul_hi_u32 v13, 0x4ec4ec4f, v12                          // 00000000CF5C: D72D000D 000218FF 4EC4EC4F
	v_lshrrev_b32_e32 v13, 2, v13                              // 00000000CF68: 321A1A82
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CF6C: BF870091
	v_mul_lo_u32 v13, v13, 13                                  // 00000000CF70: D72C000D 00011B0D
	v_dual_sub_nc_u32 v12, v12, v13 :: v_dual_add_nc_u32 v7, -6, v7// 00000000CF78: CF51010C 000D00C6 0700070C
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000CF84: BF870111
	v_add_nc_u32_e32 v12, -6, v12                              // 00000000CF88: 4A1818C6
	v_cvt_f32_i32_e32 v7, v7                                   // 00000000CF8C: 7E0E0B07
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000CF90: BF870112
	v_cvt_f32_i32_e32 v12, v12                                 // 00000000CF94: 7E180B0C
	v_cvt_f16_f32_e32 v7, v7                                   // 00000000CF98: 7E0E1507
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CF9C: BF870092
	v_cvt_f16_f32_e32 v12, v12                                 // 00000000CFA0: 7E18150C
	v_pack_b32_f16 v7, v7, v12                                 // 00000000CFA4: D7110007 00021907
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000CFAC: BF8700A1
	v_pk_mul_f16 v12, v7, 0.5 op_sel_hi:[1,0]                  // 00000000CFB0: CC10400C 0801E107
	v_mul_hi_u32 v7, 0xf0f0f0f1, v8                            // 00000000CFB8: D72D0007 000210FF F0F0F0F1
	v_lshrrev_b32_e32 v7, 4, v7                                // 00000000CFC4: 320E0E84
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CFC8: BF870091
	v_lshl_add_u32 v7, v7, 4, v7                               // 00000000CFCC: D6460007 041D0907
	v_sub_nc_u32_e32 v7, v8, v7                                // 00000000CFD4: 4C0E0F08
	v_mul_hi_u32 v8, 0xf0f0f0f1, v9                            // 00000000CFD8: D72D0008 000212FF F0F0F0F1
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CFE4: BF870091
	v_lshrrev_b32_e32 v8, 4, v8                                // 00000000CFE8: 32101084
	v_lshl_add_u32 v8, v8, 4, v8                               // 00000000CFEC: D6460008 04210908
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000CFF4: BF870121
	v_dual_sub_nc_u32 v8, v9, v8 :: v_dual_add_nc_u32 v7, -8, v7// 00000000CFF8: CF510109 000800C8 07000708
	v_or_b32_e32 v9, 0x300, v21                                // 00000000D004: 38122AFF 00000300
	v_add_nc_u32_e32 v8, -8, v8                                // 00000000D00C: 4A1010C8
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_3) | instid1(VALU_DEP_2)// 00000000D010: BF870143
	v_cvt_f32_i32_e32 v7, v7                                   // 00000000D014: 7E0E0B07
	global_load_b32 v9, v9, s[2:3]                             // 00000000D018: EE050002 00000009 00000009
	v_cvt_f32_i32_e32 v8, v8                                   // 00000000D024: 7E100B08
	v_cvt_f16_f32_e32 v7, v7                                   // 00000000D028: 7E0E1507
	v_cvt_f16_f32_e32 v8, v8                                   // 00000000D02C: 7E101508
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_4) | instid1(VALU_DEP_1)// 00000000D030: BF8700D1
	v_pack_b32_f16 v7, v7, v8                                  // 00000000D034: D7110007 00021107
	global_load_b32 v8, v21, s[2:3] offset:704                 // 00000000D03C: EE050002 00000008 0002C015
	v_pk_mul_f16 v7, 0x3400, v7 op_sel_hi:[0,1]                // 00000000D048: CC104007 10020EFF 00003400
	s_wait_loadcnt 0x0                                         // 00000000D054: BFC00000
	v_mul_hi_u32 v13, 0x4ec4ec4f, v8                           // 00000000D058: D72D000D 000210FF 4EC4EC4F
	v_lshrrev_b32_e32 v13, 2, v13                              // 00000000D064: 321A1A82
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D068: BF870091
	v_mul_lo_u32 v13, v13, 13                                  // 00000000D06C: D72C000D 00011B0D
	v_sub_nc_u32_e32 v8, v8, v13                               // 00000000D074: 4C101B08
	v_mul_hi_u32 v13, 0x4ec4ec4f, v9                           // 00000000D078: D72D000D 000212FF 4EC4EC4F
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D084: BF870091
	v_dual_lshrrev_b32 v13, 2, v13 :: v_dual_add_nc_u32 v8, -6, v8// 00000000D088: CF550082 000D00C6 0800080D
	v_mul_lo_u32 v13, v13, 13                                  // 00000000D094: D72C000D 00011B0D
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D09C: BF870092
	v_cvt_f32_i32_e32 v8, v8                                   // 00000000D0A0: 7E100B08
	v_cvt_f16_f32_e32 v8, v8                                   // 00000000D0A4: 7E101508
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D0A8: BF870093
	v_sub_nc_u32_e32 v9, v9, v13                               // 00000000D0AC: 4C121B09
	v_add_nc_u32_e32 v9, -6, v9                                // 00000000D0B0: 4A1212C6
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D0B4: BF870091
	v_cvt_f32_i32_e32 v9, v9                                   // 00000000D0B8: 7E120B09
	v_cvt_f16_f32_e32 v9, v9                                   // 00000000D0BC: 7E121509
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000D0C0: BF870121
	v_pack_b32_f16 v8, v8, v9                                  // 00000000D0C4: D7110008 00021308
	v_mul_hi_u32 v9, 0xf0f0f0f1, v15                           // 00000000D0CC: D72D0009 00021EFF F0F0F0F1
	v_pk_mul_f16 v13, v8, 0.5 op_sel_hi:[1,0]                  // 00000000D0D8: CC10400D 0801E108
	v_mul_hi_u32 v8, 0xf0f0f0f1, v14                           // 00000000D0E0: D72D0008 00021CFF F0F0F0F1
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D0EC: BF870091
	v_lshrrev_b32_e32 v8, 4, v8                                // 00000000D0F0: 32101084
	v_lshl_add_u32 v8, v8, 4, v8                               // 00000000D0F4: D6460008 04210908
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000D0FC: BF870121
	v_dual_sub_nc_u32 v8, v14, v8 :: v_dual_lshrrev_b32 v9, 4, v9// 00000000D100: CF51510E 00080084 09000908
	v_or_b32_e32 v14, 0x380, v21                               // 00000000D10C: 381C2AFF 00000380
	v_add_nc_u32_e32 v8, -8, v8                                // 00000000D114: 4A1010C8
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_3) | instid1(VALU_DEP_2)// 00000000D118: BF870143
	v_lshl_add_u32 v9, v9, 4, v9                               // 00000000D11C: D6460009 04250909
	global_load_b32 v14, v14, s[2:3]                           // 00000000D124: EE050002 0000000E 0000000E
	v_cvt_f32_i32_e32 v8, v8                                   // 00000000D130: 7E100B08
	v_sub_nc_u32_e32 v9, v15, v9                               // 00000000D134: 4C12130F
	v_cvt_f16_f32_e32 v8, v8                                   // 00000000D138: 7E101508
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D13C: BF870092
	v_add_nc_u32_e32 v9, -8, v9                                // 00000000D140: 4A1212C8
	v_cvt_f32_i32_e32 v9, v9                                   // 00000000D144: 7E120B09
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D148: BF870091
	v_cvt_f16_f32_e32 v9, v9                                   // 00000000D14C: 7E121509
	v_pack_b32_f16 v8, v8, v9                                  // 00000000D150: D7110008 00021308
	global_load_b32 v9, v21, s[2:3] offset:832                 // 00000000D158: EE050002 00000009 00034015
	s_wait_xcnt 0x0                                            // 00000000D164: BFC50000
	v_or_b32_e32 v21, 1, v50                                   // 00000000D168: 382A6481
	v_pk_mul_f16 v8, 0x3400, v8 op_sel_hi:[0,1]                // 00000000D16C: CC104008 100210FF 00003400
	s_wait_loadcnt 0x0                                         // 00000000D178: BFC00000
	v_mul_hi_u32 v15, 0x4ec4ec4f, v9                           // 00000000D17C: D72D000F 000212FF 4EC4EC4F
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D188: BF870091
	v_lshrrev_b32_e32 v15, 2, v15                              // 00000000D18C: 321E1E82
	v_mul_lo_u32 v15, v15, 13                                  // 00000000D190: D72C000F 00011B0F
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000D198: BF8700A1
	v_sub_nc_u32_e32 v9, v9, v15                               // 00000000D19C: 4C121F09
	v_mul_hi_u32 v15, 0x4ec4ec4f, v14                          // 00000000D1A0: D72D000F 00021CFF 4EC4EC4F
	v_lshrrev_b32_e32 v15, 2, v15                              // 00000000D1AC: 321E1E82
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D1B0: BF870091
	v_mul_lo_u32 v15, v15, 13                                  // 00000000D1B4: D72C000F 00011B0F
	v_dual_sub_nc_u32 v14, v14, v15 :: v_dual_add_nc_u32 v9, -6, v9// 00000000D1BC: CF51010E 000F00C6 0900090E
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000D1C8: BF870111
	v_dual_add_nc_u32 v14, -6, v14 :: v_dual_bitop2_b32 v15, 15, v0 bitop3:0x54// 00000000D1CC: CF4120C6 000E008F 0F54000E
	v_cvt_f32_i32_e32 v9, v9                                   // 00000000D1D8: 7E120B09
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000D1DC: BF870112
	v_cvt_f32_i32_e32 v14, v14                                 // 00000000D1E0: 7E1C0B0E
	v_cvt_f16_f32_e32 v9, v9                                   // 00000000D1E4: 7E121509
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D1E8: BF870092
	v_cvt_f16_f32_e32 v14, v14                                 // 00000000D1EC: 7E1C150E
	v_pack_b32_f16 v9, v9, v14                                 // 00000000D1F0: D7110009 00021D09
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000D1F8: BF870001
	v_pk_mul_f16 v14, v9, 0.5 op_sel_hi:[1,0]                  // 00000000D1FC: CC10400E 0801E109
	v_add_nc_u32_e32 v9, v15, v18                              // 00000000D204: 4A12250F
	v_mul_hi_u32 v18, 0xf0f0f0f1, v19                          // 00000000D208: D72D0012 000226FF F0F0F0F1
	global_load_b32 v9, v9, s[6:7] scale_offset                // 00000000D214: EE050006 00010009 00000009
	v_lshrrev_b32_e32 v18, 4, v18                              // 00000000D220: 32242484
	v_lshl_or_b32 v15, v15, 6, v1                              // 00000000D224: D656000F 04050D0F
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_4) | instid1(VALU_DEP_1)// 00000000D22C: BF8700D2
	v_lshl_add_u32 v18, v18, 4, v18                            // 00000000D230: D6460012 04490912
	global_load_b32 v15, v15, s[2:3]                           // 00000000D238: EE050002 0000000F 0000000F
	v_sub_nc_u32_e32 v18, v19, v18                             // 00000000D244: 4C242513
	s_wait_loadcnt 0x1                                         // 00000000D248: BFC00001
	v_mul_hi_u32 v19, 0xf0f0f0f1, v9                           // 00000000D24C: D72D0013 000212FF F0F0F0F1
	v_lshrrev_b32_e32 v19, 4, v19                              // 00000000D258: 32262684
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D25C: BF870091
	v_lshl_add_u32 v19, v19, 4, v19                            // 00000000D260: D6460013 044D0913
	v_dual_sub_nc_u32 v9, v9, v19 :: v_dual_add_nc_u32 v18, -8, v18// 00000000D268: CF510109 001300C8 12001209
	v_add_nc_u32_e32 v19, v21, v106                            // 00000000D274: 4A26D515
	v_or_b32_e32 v49, 3, v50                                   // 00000000D278: 38626483
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000D27C: BF870213
	v_dual_add_nc_u32 v9, -8, v9 :: v_dual_bitop2_b32 v48, 2, v50 bitop3:0x54// 00000000D280: CF4120C8 00090082 30543209
	v_cvt_f32_i32_e32 v18, v18                                 // 00000000D28C: 7E240B12
	s_delay_alu instid0(VALU_DEP_4)                            // 00000000D290: BF870004
	v_cvt_f32_u32_e32 v19, v19                                 // 00000000D294: 7E260D13
	v_or_b32_e32 v73, 5, v50                                   // 00000000D298: 38926485
	v_or_b32_e32 v72, 4, v50                                   // 00000000D29C: 38906484
	v_cvt_f32_i32_e32 v9, v9                                   // 00000000D2A0: 7E120B09
	v_cvt_f16_f32_e32 v18, v18                                 // 00000000D2A4: 7E241512
	v_or_b32_e32 v75, 7, v50                                   // 00000000D2A8: 38966487
	v_or_b32_e32 v74, 6, v50                                   // 00000000D2AC: 38946486
	v_sub_nc_u32_e32 v23, v73, v106                            // 00000000D2B0: 4C2ED549
	v_cvt_f16_f32_e32 v9, v9                                   // 00000000D2B4: 7E121509
	v_dual_sub_nc_u32 v26, v50, v106 :: v_dual_sub_nc_u32 v22, v72, v106// 00000000D2B8: CF514132 006A0148 16006A1A
	s_delay_alu instid0(VALU_DEP_4) | instskip(SKIP_1) | instid1(VALU_DEP_4)// 00000000D2C4: BF870224
	v_dual_sub_nc_u32 v24, v74, v106 :: v_dual_sub_nc_u32 v25, v75, v106// 00000000D2C8: CF51414A 006A014B 19006A18
	v_sub_nc_u32_e32 v21, v21, v106                            // 00000000D2D4: 4C2AD515
	v_pack_b32_f16 v9, v18, v9                                 // 00000000D2D8: D7110009 00021312
	s_wait_loadcnt 0x0                                         // 00000000D2E0: BFC00000
	v_mul_hi_u32 v18, 0x4ec4ec4f, v15                          // 00000000D2E4: D72D0012 00021EFF 4EC4EC4F
	v_cvt_f32_i32_e32 v32, v24                                 // 00000000D2F0: 7E400B18
	v_cvt_f32_i32_e32 v33, v25                                 // 00000000D2F4: 7E420B19
	v_cvt_f32_i32_e32 v27, v21                                 // 00000000D2F8: 7E360B15
	v_pk_mul_f16 v9, 0x3400, v9 op_sel_hi:[0,1]                // 00000000D2FC: CC104009 100212FF 00003400
	v_cvt_f32_i32_e32 v31, v23                                 // 00000000D308: 7E3E0B17
	v_cvt_f32_i32_e32 v30, v22                                 // 00000000D30C: 7E3C0B16
	v_alignbit_b32 v21, v13, v12, 16                           // 00000000D310: D6160015 0242190D
	v_alignbit_b32 v22, v14, v13, 16                           // 00000000D318: D6160016 02421B0E
	v_lshrrev_b32_e32 v18, 2, v18                              // 00000000D320: 32242482
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D324: BF870091
	v_mul_lo_u32 v18, v18, 13                                  // 00000000D328: D72C0012 00011B12
	v_sub_nc_u32_e32 v15, v15, v18                             // 00000000D330: 4C1E250F
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D334: BF870091
	v_dual_add_nc_u32 v18, v50, v106 :: v_dual_add_nc_u32 v15, -6, v15// 00000000D338: CF410132 006A00C6 0F000F12
	v_cvt_f32_u32_e32 v18, v18                                 // 00000000D344: 7E240D12
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000D348: BF870112
	v_cvt_f32_i32_e32 v15, v15                                 // 00000000D34C: 7E1E0B0F
	v_pk_mul_f32 v[18:19], v[18:19], 0.5 op_sel_hi:[1,0]       // 00000000D350: CC284012 0801E112
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000D358: BF870112
	v_cvt_f16_f32_e32 v15, v15                                 // 00000000D35C: 7E1E150F
	v_cvt_pk_f16_f32 v52, v18, v19                             // 00000000D360: D76F0034 00022712
	v_dual_add_nc_u32 v18, v48, v106 :: v_dual_add_nc_u32 v19, v49, v106// 00000000D368: CF410130 006A0131 13006A12
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000D374: BF870113
	v_mul_f16_e32 v15, 0.5, v15                                // 00000000D378: 6A1E1EF0
	v_cvt_f32_u32_e32 v18, v18                                 // 00000000D37C: 7E240D12
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000D380: BF870193
	v_cvt_f32_u32_e32 v19, v19                                 // 00000000D384: 7E260D13
	v_alignbit_b32 v23, v15, v14, 16                           // 00000000D388: D6160017 02421D0F
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D390: BF870092
	v_pk_mul_f32 v[18:19], v[18:19], 0.5 op_sel_hi:[1,0]       // 00000000D394: CC284012 0801E112
	v_cvt_pk_f16_f32 v53, v18, v19                             // 00000000D39C: D76F0035 00022712
	v_dual_add_nc_u32 v18, v72, v106 :: v_dual_add_nc_u32 v19, v73, v106// 00000000D3A4: CF410148 006A0149 13006A12
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000D3B0: BF870111
	v_cvt_f32_u32_e32 v18, v18                                 // 00000000D3B4: 7E240D12
	v_cvt_f32_u32_e32 v19, v19                                 // 00000000D3B8: 7E260D13
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D3BC: BF870091
	v_pk_mul_f32 v[18:19], v[18:19], 0.5 op_sel_hi:[1,0]       // 00000000D3C0: CC284012 0801E112
	v_cvt_pk_f16_f32 v54, v18, v19                             // 00000000D3C8: D76F0036 00022712
	v_dual_sub_nc_u32 v18, v48, v106 :: v_dual_sub_nc_u32 v19, v49, v106// 00000000D3D0: CF514130 006A0131 13006A12
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000D3DC: BF870111
	v_cvt_f32_i32_e32 v28, v18                                 // 00000000D3E0: 7E380B12
	v_cvt_f32_i32_e32 v29, v19                                 // 00000000D3E4: 7E3A0B13
	v_dual_add_nc_u32 v18, v74, v106 :: v_dual_add_nc_u32 v19, v75, v106// 00000000D3E8: CF41014A 006A014B 13006A12
	v_cvt_f32_i32_e32 v26, v26                                 // 00000000D3F4: 7E340B1A
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000D3F8: BF870192
	v_cvt_f32_u32_e32 v18, v18                                 // 00000000D3FC: 7E240D12
	v_cvt_f32_u32_e32 v19, v19                                 // 00000000D400: 7E260D13
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D404: BF870091
	v_pk_mul_f32 v[18:19], v[18:19], 0.5 op_sel_hi:[1,0]       // 00000000D408: CC284012 0801E112
	v_cvt_pk_f16_f32 v55, v18, v19                             // 00000000D410: D76F0037 00022712
	v_alignbit_b32 v18, v10, v20, 16                           // 00000000D418: D6160012 0242290A
	v_alignbit_b32 v19, v11, v10, 16                           // 00000000D420: D6160013 0242150B
	v_alignbit_b32 v20, v12, v11, 16                           // 00000000D428: D6160014 0242170C
	v_lshl_or_b32 v11, v51, 11, v1                             // 00000000D430: D656000B 04051733
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000D438: BF870122
	v_wmma_f32_16x16x32_f16 v[26:33], v[2:9], v[16:23], v[26:33]// 00000000D43C: CC60001A 1C6A2102
	v_lshlrev_b32_e32 v10, 6, v106                             // 00000000D444: 3014D486
	v_or_b32_e32 v12, 0x200, v11                               // 00000000D448: 381816FF 00000200
	s_clause 0x1                                               // 00000000D450: BF850001
	scratch_store_b128 off, v[26:29], off                      // 00000000D454: ED07407C 0D000000 00000000
	scratch_store_b128 off, v[30:33], off offset:16            // 00000000D460: ED07407C 0F000000 00001000
	v_add_lshl_u32 v10, v116, v10, 2                           // 00000000D46C: D647000A 020A1574
	s_clause 0x6                                               // 00000000D474: BF850006
	global_load_b32 v110, v11, s[2:3]                          // 00000000D478: EE050002 0000006E 0000000B
	global_load_b32 v101, v11, s[2:3] offset:64                // 00000000D484: EE050002 00000065 0000400B
	global_load_b32 v102, v11, s[2:3] offset:128               // 00000000D490: EE050002 00000066 0000800B
	global_load_b32 v112, v11, s[2:3] offset:192               // 00000000D49C: EE050002 00000070 0000C00B
	global_load_b32 v114, v11, s[2:3] offset:256               // 00000000D4A8: EE050002 00000072 0001000B
	global_load_b32 v105, v11, s[2:3] offset:320               // 00000000D4B4: EE050002 00000069 0001400B
	global_load_b32 v113, v11, s[2:3] offset:384               // 00000000D4C0: EE050002 00000071 0001800B
	s_clause 0x3                                               // 00000000D4CC: BF850003
	global_load_b128 v[84:87], v10, s[6:7] offset:48           // 00000000D4D0: EE05C006 00000054 0000300A
	global_load_b128 v[76:79], v10, s[6:7] offset:32           // 00000000D4DC: EE05C006 0000004C 0000200A
	global_load_b128 v[96:99], v10, s[6:7] offset:16           // 00000000D4E8: EE05C006 00000060 0000100A
	global_load_b128 v[92:95], v10, s[6:7]                     // 00000000D4F4: EE05C006 0000005C 0000000A
	s_clause 0x8                                               // 00000000D500: BF850008
	global_load_b32 v115, v11, s[2:3] offset:448               // 00000000D504: EE050002 00000073 0001C00B
	global_load_b32 v104, v12, s[2:3]                          // 00000000D510: EE050002 00000068 0000000C
	global_load_b32 v103, v11, s[2:3] offset:576               // 00000000D51C: EE050002 00000067 0002400B
	global_load_b32 v111, v11, s[2:3] offset:640               // 00000000D528: EE050002 0000006F 0002800B
	global_load_b32 v109, v11, s[2:3] offset:704               // 00000000D534: EE050002 0000006D 0002C00B
	global_load_b32 v126, v11, s[2:3] offset:768               // 00000000D540: EE050002 0000007E 0003000B
	global_load_b32 v123, v11, s[2:3] offset:832               // 00000000D54C: EE050002 0000007B 0003400B
	global_load_b32 v100, v11, s[2:3] offset:896               // 00000000D558: EE050002 00000064 0003800B
	global_load_b32 v127, v11, s[2:3] offset:960               // 00000000D564: EE050002 0000007F 0003C00B
	s_wait_xcnt 0x7                                            // 00000000D570: BFC50007
	v_or_b32_e32 v12, 0x400, v11                               // 00000000D574: 381816FF 00000400
	s_clause 0x6                                               // 00000000D57C: BF850006
	global_load_b32 v120, v12, s[2:3]                          // 00000000D580: EE050002 00000078 0000000C
	global_load_b32 v119, v11, s[2:3] offset:1088              // 00000000D58C: EE050002 00000077 0004400B
	global_load_b32 v124, v11, s[2:3] offset:1152              // 00000000D598: EE050002 0000007C 0004800B
	global_load_b32 v121, v11, s[2:3] offset:1216              // 00000000D5A4: EE050002 00000079 0004C00B
	global_load_b32 v108, v11, s[2:3] offset:1280              // 00000000D5B0: EE050002 0000006C 0005000B
	global_load_b32 v107, v11, s[2:3] offset:1344              // 00000000D5BC: EE050002 0000006B 0005400B
	global_load_b32 v118, v11, s[2:3] offset:1408              // 00000000D5C8: EE050002 00000076 0005800B
	s_clause 0x3                                               // 00000000D5D4: BF850003
	global_load_b128 v[68:71], v10, s[6:7] offset:112          // 00000000D5D8: EE05C006 00000044 0000700A
	global_load_b128 v[64:67], v10, s[6:7] offset:96           // 00000000D5E4: EE05C006 00000040 0000600A
	global_load_b128 v[88:91], v10, s[6:7] offset:80           // 00000000D5F0: EE05C006 00000058 0000500A
	global_load_b128 v[80:83], v10, s[6:7] offset:64           // 00000000D5FC: EE05C006 00000050 0000400A
	global_load_b32 v125, v11, s[2:3] offset:1472              // 00000000D608: EE050002 0000007D 0005C00B
	s_wait_xcnt 0x1                                            // 00000000D614: BFC50001
	v_or_b32_e32 v10, 0x600, v11                               // 00000000D618: 381416FF 00000600
	s_clause 0x1                                               // 00000000D620: BF850001
	global_load_b32 v122, v10, s[2:3]                          // 00000000D624: EE050002 0000007A 0000000A
	global_load_b32 v10, v11, s[2:3] offset:1600               // 00000000D630: EE050002 0000000A 0006400B
	v_wmma_f16_16x16x32_f16 v[52:55], v[2:9], v[16:23], v[52:55] neg_lo:[1,0,0] neg_hi:[1,0,0]// 00000000D63C: CC610134 3CD22102
	v_dual_mov_b32 v33, 0 :: v_dual_lshlrev_b32 v2, 1, v51     // 00000000D644: CA220080 21026681
	v_nop                                                      // 00000000D64C: 7E000000
	v_nop                                                      // 00000000D650: 7E000000
	v_nop                                                      // 00000000D654: 7E000000
	s_delay_alu instid0(VALU_DEP_4)                            // 00000000D658: BF870004
	v_add_lshl_u32 v2, v1, v2, 2                               // 00000000D65C: D6470002 020A0501
	v_dual_mov_b32 v32, v33 :: v_dual_bitop2_b32 v1, v116, v106 bitop3:0x54// 00000000D664: CF212121 00000174 01546A20
	v_dual_mov_b32 v34, v33 :: v_dual_mov_b32 v35, v33         // 00000000D670: CA100121 22220121
	v_dual_mov_b32 v36, v33 :: v_dual_mov_b32 v37, v33         // 00000000D678: CA100121 24240121
	v_dual_mov_b32 v38, v33 :: v_dual_mov_b32 v39, v33         // 00000000D680: CA100121 26260121
	v_dual_mov_b32 v40, v33 :: v_dual_mov_b32 v41, v33         // 00000000D688: CA100121 28280121
	v_dual_mov_b32 v42, v33 :: v_dual_mov_b32 v43, v33         // 00000000D690: CA100121 2A2A0121
	v_dual_mov_b32 v44, v33 :: v_dual_mov_b32 v45, v33         // 00000000D698: CA100121 2C2C0121
	v_dual_mov_b32 v46, v33 :: v_dual_mov_b32 v47, v33         // 00000000D6A0: CA100121 2E2E0121
	v_dual_mov_b32 v16, v33 :: v_dual_mov_b32 v17, v33         // 00000000D6A8: CA100121 10100121
	v_dual_mov_b32 v18, v33 :: v_dual_mov_b32 v19, v33         // 00000000D6B0: CA100121 12120121
	v_dual_mov_b32 v20, v33 :: v_dual_mov_b32 v21, v33         // 00000000D6B8: CA100121 14140121
	v_dual_mov_b32 v22, v33 :: v_dual_mov_b32 v23, v33         // 00000000D6C0: CA100121 16160121
	v_dual_mov_b32 v24, v33 :: v_dual_mov_b32 v25, v33         // 00000000D6C8: CA100121 18180121
	v_dual_mov_b32 v26, v33 :: v_dual_mov_b32 v27, v33         // 00000000D6D0: CA100121 1A1A0121
	v_dual_mov_b32 v28, v33 :: v_dual_mov_b32 v29, v33         // 00000000D6D8: CA100121 1C1C0121
	v_dual_mov_b32 v30, v33 :: v_dual_mov_b32 v31, v33         // 00000000D6E0: CA100121 1E1E0121
	s_wait_loadcnt 0x0                                         // 00000000D6E8: BFC00000
	scratch_store_b32 off, v10, off offset:48                  // 00000000D6EC: ED06807C 05000000 00003000
	global_load_b32 v10, v11, s[2:3] offset:1664               // 00000000D6F8: EE050002 0000000A 0006800B
	s_wait_loadcnt 0x0                                         // 00000000D704: BFC00000
	scratch_store_b32 off, v10, off offset:56                  // 00000000D708: ED06807C 05000000 00003800
	global_load_b32 v10, v11, s[2:3] offset:1728               // 00000000D714: EE050002 0000000A 0006C00B
	s_wait_loadcnt 0x0                                         // 00000000D720: BFC00000
	scratch_store_b32 off, v10, off offset:52                  // 00000000D724: ED06807C 05000000 00003400
	global_load_b32 v10, v11, s[2:3] offset:1792               // 00000000D730: EE050002 0000000A 0007000B
	s_wait_loadcnt 0x0                                         // 00000000D73C: BFC00000
	scratch_store_b32 off, v10, off offset:36                  // 00000000D740: ED06807C 05000000 00002400
	global_load_b32 v10, v11, s[2:3] offset:1856               // 00000000D74C: EE050002 0000000A 0007400B
	s_wait_loadcnt 0x0                                         // 00000000D758: BFC00000
	scratch_store_b32 off, v10, off offset:32                  // 00000000D75C: ED06807C 05000000 00002000
	global_load_b32 v10, v11, s[2:3] offset:1920               // 00000000D768: EE050002 0000000A 0007800B
	s_wait_loadcnt 0x0                                         // 00000000D774: BFC00000
	scratch_store_b32 off, v10, off offset:44                  // 00000000D778: ED06807C 05000000 00002C00
	global_load_b32 v10, v11, s[2:3] offset:1984               // 00000000D784: EE050002 0000000A 0007C00B
	s_wait_loadcnt 0x0                                         // 00000000D790: BFC00000
	scratch_store_b32 off, v10, off offset:40                  // 00000000D794: ED06807C 05000000 00002800
	global_load_b32 v4, v1, s[2:3] scale_offset                // 00000000D7A0: EE050002 00010004 00000001
	global_load_b64 v[2:3], v2, s[6:7]                         // 00000000D7AC: EE054006 00000002 00000002
	s_wait_loadcnt 0x0                                         // 00000000D7B8: BFC00000
	v_mul_hi_u32 v5, 0x446f8657, v2                            // 00000000D7BC: D72D0005 000204FF 446F8657
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D7C8: BF870091
	v_sub_nc_u32_e32 v6, v2, v5                                // 00000000D7CC: 4C0C0B02
	v_lshrrev_b32_e32 v6, 1, v6                                // 00000000D7D0: 320C0C81
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D7D4: BF870091
	v_add_nc_u32_e32 v5, v6, v5                                // 00000000D7D8: 4A0A0B06
	v_lshrrev_b32_e32 v5, 6, v5                                // 00000000D7DC: 320A0A86
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000D7E0: BF8700A1
	v_mul_lo_u32 v5, 0x65, v5                                  // 00000000D7E4: D72C0005 00020AFF 00000065
	s_wait_xcnt 0x0                                            // 00000000D7F0: BFC50000
	v_sub_nc_u32_e32 v2, v2, v5                                // 00000000D7F4: 4C040B02
	v_mul_hi_u32 v5, 0x446f8657, v3                            // 00000000D7F8: D72D0005 000206FF 446F8657
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D804: BF870092
	v_subrev_nc_u32_e32 v2, 50, v2                             // 00000000D808: 4E0404B2
	v_cvt_f32_i32_e32 v2, v2                                   // 00000000D80C: 7E040B02
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D810: BF870093
	v_sub_nc_u32_e32 v6, v3, v5                                // 00000000D814: 4C0C0B03
	v_lshrrev_b32_e32 v6, 1, v6                                // 00000000D818: 320C0C81
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 00000000D81C: BF8700B1
	v_add_nc_u32_e32 v5, v6, v5                                // 00000000D820: 4A0A0B06
	global_load_b32 v1, v1, s[2:3] offset:64 scale_offset      // 00000000D824: EE050002 00010001 00004001
	v_lshrrev_b32_e32 v5, 6, v5                                // 00000000D830: 320A0A86
	v_mul_lo_u32 v5, 0x65, v5                                  // 00000000D834: D72C0005 00020AFF 00000065
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000D840: BF870121
	v_sub_nc_u32_e32 v3, v3, v5                                // 00000000D844: 4C060B03
	v_mul_hi_u32 v5, 0x24924925, v4                            // 00000000D848: D72D0005 000208FF 24924925
	v_subrev_nc_u32_e32 v3, 50, v3                             // 00000000D854: 4E0606B2
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000D858: BF870191
	v_cvt_f32_i32_e32 v3, v3                                   // 00000000D85C: 7E060B03
	v_sub_nc_u32_e32 v6, v4, v5                                // 00000000D860: 4C0C0B04
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D864: BF870091
	v_lshrrev_b32_e32 v6, 1, v6                                // 00000000D868: 320C0C81
	v_add_nc_u32_e32 v5, v6, v5                                // 00000000D86C: 4A0A0B06
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D870: BF870091
	v_lshrrev_b32_e32 v5, 2, v5                                // 00000000D874: 320A0A82
	v_mul_lo_u32 v5, v5, 7                                     // 00000000D878: D72C0005 00010F05
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D880: BF870091
	v_sub_nc_u32_e32 v4, v4, v5                                // 00000000D884: 4C080B04
	v_add_nc_u32_e32 v4, -3, v4                                // 00000000D888: 4A0808C3
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 00000000D88C: BF8700B1
	v_cvt_f32_i32_e32 v4, v4                                   // 00000000D890: 7E080B04
	s_wait_loadcnt 0x0                                         // 00000000D894: BFC00000
	v_mul_hi_u32 v5, 0x24924925, v1                            // 00000000D898: D72D0005 000202FF 24924925
	v_sub_nc_u32_e32 v6, v1, v5                                // 00000000D8A4: 4C0C0B01
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D8A8: BF870091
	v_lshrrev_b32_e32 v6, 1, v6                                // 00000000D8AC: 320C0C81
	v_add_nc_u32_e32 v5, v6, v5                                // 00000000D8B0: 4A0A0B06
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D8B4: BF870091
	v_lshrrev_b32_e32 v5, 2, v5                                // 00000000D8B8: 320A0A82
	v_mul_lo_u32 v5, v5, 7                                     // 00000000D8BC: D72C0005 00010F05
	s_wait_xcnt 0x0                                            // 00000000D8C4: BFC50000
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D8C8: BF870091
	v_sub_nc_u32_e32 v1, v1, v5                                // 00000000D8CC: 4C020B01
	v_add_nc_u32_e32 v1, -3, v1                                // 00000000D8D0: 4A0202C3
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D8D4: BF870091
	v_cvt_f32_i32_e32 v5, v1                                   // 00000000D8D8: 7E0A0B01
	v_wmma_f32_16x16x4_f32 v[56:63], v[2:3], v[4:5], 0         // 00000000D8DC: CC5D0038 1A020902
	v_mov_b64_e32 v[0:1], v[32:33]                             // 00000000D8E4: 7E003B20
	v_mov_b64_e32 v[2:3], v[34:35]                             // 00000000D8E8: 7E043B22
	v_mov_b64_e32 v[4:5], v[36:37]                             // 00000000D8EC: 7E083B24
	v_mov_b64_e32 v[6:7], v[38:39]                             // 00000000D8F0: 7E0C3B26
	v_mov_b64_e32 v[8:9], v[40:41]                             // 00000000D8F4: 7E103B28
	v_mov_b64_e32 v[10:11], v[42:43]                           // 00000000D8F8: 7E143B2A
	v_mov_b64_e32 v[12:13], v[44:45]                           // 00000000D8FC: 7E183B2C
	v_mov_b64_e32 v[14:15], v[46:47]                           // 00000000D900: 7E1C3B2E
	s_branch 30                                                // 00000000D904: BFA0001E <wmma12+0x1080>
	s_lshr_b32 m0, s9, 3                                       // 00000000D908: 857D8309
	s_wait_loadcnt 0x0                                         // 00000000D90C: BFC00000
	v_dual_lshlrev_b32 v35, 4, v36 :: v_dual_bitop2_b32 v32, 15, v37 bitop3:0x40// 00000000D910: CF452084 0024008F 20402523
	v_movrels_b32_e32 v34, v16                                 // 00000000D91C: 7E448710
	s_add_co_i32 s10, s1, -4                                   // 00000000D920: 810AC401
	s_add_co_i32 s9, s9, 2                                     // 00000000D924: 81098209
	s_and_b32 s10, s10, 24                                     // 00000000D928: 8B0A980A
	s_add_co_i32 s0, s0, 12                                    // 00000000D92C: 81008C00
	v_lshl_or_b32 v32, v32, s10, v34                           // 00000000D930: D6560020 04881520
	v_and_or_b32 v34, 0x3f0, v35, v106                         // 00000000D938: D6570022 05AA46FF 000003F0
	s_and_b32 s10, s1, 28                                      // 00000000D944: 8B0A9C01
	s_add_co_i32 s1, s1, 8                                     // 00000000D948: 81018801
	s_add_co_i32 s8, s8, 4                                     // 00000000D94C: 81088408
	v_movreld_b32_e32 v16, v32                                 // 00000000D950: 7E208520
	global_load_b32 v34, v34, s[2:3] scale_offset              // 00000000D954: EE050002 00010022 00000022
	s_cmp_eq_u32 s9, 64                                        // 00000000D960: BF06C009
	s_wait_loadcnt 0x0                                         // 00000000D964: BFC00000
	v_and_b32_e32 v34, 15, v34                                 // 00000000D968: 3644448F
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D96C: BF870091
	v_lshl_or_b32 v32, v34, s10, v32                           // 00000000D970: D6560020 04801522
	v_movreld_b32_e32 v16, v32                                 // 00000000D978: 7E208520
	s_cbranch_scc1 69                                          // 00000000D97C: BFA20045 <wmma12+0x1194>
	s_and_b32 s10, s8, 64                                      // 00000000D980: 8B0AC008
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 00000000D984: BF8704A9
	v_add_nc_u32_e32 v36, s10, v116                            // 00000000D988: 4A48E80A
	s_add_co_i32 s10, s0, -6                                   // 00000000D98C: 810AC600
	s_and_b32 s11, s10, 28                                     // 00000000D990: 8B0B9C0A
	s_lshr_b32 s10, s10, 5                                     // 00000000D994: 850A850A
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 00000000D998: BF8700B1
	v_and_or_b32 v37, s9, 30, v36                              // 00000000D99C: D6570025 04913C09
	s_mov_b32 m0, s10                                          // 00000000D9A4: BEFD000A
	s_cmp_lt_u32 s11, 27                                       // 00000000D9A8: BF0A9B0B
	v_add_nc_u32_e32 v32, v37, v117                            // 00000000D9AC: 4A40EB25
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_3) | instid1(VALU_DEP_1)// 00000000D9B0: BF8700C1
	v_and_b32_e32 v32, 0x3fe, v32                              // 00000000D9B4: 364040FF 000003FE
	global_load_b32 v32, v32, s[6:7] scale_offset              // 00000000D9BC: EE050006 00010020 00000020
	s_wait_loadcnt 0x0                                         // 00000000D9C8: BFC00000
	v_and_b32_e32 v32, 63, v32                                 // 00000000D9CC: 364040BF
	v_lshlrev_b64_e32 v[34:35], s11, v[32:33]                  // 00000000D9D0: 3E44400B
	v_movrels_b32_e32 v32, v0                                  // 00000000D9D4: 7E408700
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D9D8: BF870091
	v_or_b32_e32 v32, v32, v34                                 // 00000000D9DC: 38404520
	v_movreld_b32_e32 v0, v32                                  // 00000000D9E0: 7E008520
	s_cbranch_scc1 5                                           // 00000000D9E4: BFA20005 <wmma12+0x10fc>
	s_mov_b32 m0, s10                                          // 00000000D9E8: BEFD000A
	v_movrels_b32_e32 v32, v1                                  // 00000000D9EC: 7E408701
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D9F0: BF870091
	v_or_b32_e32 v32, v32, v35                                 // 00000000D9F4: 38404720
	v_movreld_b32_e32 v1, v32                                  // 00000000D9F8: 7E028520
	s_add_co_i32 s10, s9, 1                                    // 00000000D9FC: 810A8109
	s_and_b32 s11, s0, 30                                      // 00000000DA00: 8B0B9E00
	v_and_or_b32 v36, s10, 31, v36                             // 00000000DA04: D6570024 04913E0A
	s_lshr_b32 s10, s0, 5                                      // 00000000DA0C: 850A8500
	s_cmp_lt_u32 s11, 27                                       // 00000000DA10: BF0A9B0B
	s_mov_b32 m0, s10                                          // 00000000DA14: BEFD000A
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000DA18: BF870091
	v_add_nc_u32_e32 v32, v36, v117                            // 00000000DA1C: 4A40EB24
	v_and_b32_e32 v32, 0x3ff, v32                              // 00000000DA20: 364040FF 000003FF
	global_load_b32 v32, v32, s[6:7] scale_offset              // 00000000DA28: EE050006 00010020 00000020
	s_wait_loadcnt 0x0                                         // 00000000DA34: BFC00000
	v_dual_lshlrev_b32 v34, 4, v37 :: v_dual_bitop2_b32 v32, 63, v32 bitop3:0x40// 00000000DA38: CF452084 002500BF 20402022
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_4) | instid1(VALU_DEP_1)// 00000000DA44: BF8700D1
	v_and_or_b32 v34, 0x3e0, v34, v106                         // 00000000DA48: D6570022 05AA44FF 000003E0
	global_load_b32 v37, v34, s[2:3] scale_offset              // 00000000DA54: EE050002 00010025 00000022
	s_wait_xcnt 0x0                                            // 00000000DA60: BFC50000
	v_lshlrev_b64_e32 v[34:35], s11, v[32:33]                  // 00000000DA64: 3E44400B
	v_movrels_b32_e32 v32, v0                                  // 00000000DA68: 7E408700
	v_or_b32_e32 v32, v32, v34                                 // 00000000DA6C: 38404520
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000DA70: BF870001
	v_movreld_b32_e32 v0, v32                                  // 00000000DA74: 7E008520
	s_cbranch_scc1 65443                                       // 00000000DA78: BFA2FFA3 <wmma12+0x1008>
	s_mov_b32 m0, s10                                          // 00000000DA7C: BEFD000A
	v_movrels_b32_e32 v32, v1                                  // 00000000DA80: 7E408701
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000DA84: BF870091
	v_or_b32_e32 v32, v32, v35                                 // 00000000DA88: 38404720
	v_movreld_b32_e32 v1, v32                                  // 00000000DA8C: 7E028520
	s_branch 65437                                             // 00000000DA90: BFA0FF9D <wmma12+0x1008>
	v_and_b32_e32 v110, 0xff, v110                             // 00000000DA94: 36DCDCFF 000000FF
	v_and_b32_e32 v114, 0xff, v114                             // 00000000DA9C: 36E4E4FF 000000FF
	v_dual_lshlrev_b32 v112, 24, v112 :: v_dual_lshlrev_b32 v102, 16, v102// 00000000DAA4: CF451098 00700090 66006670
	v_dual_lshlrev_b32 v101, 8, v101 :: v_dual_lshlrev_b32 v115, 24, v115// 00000000DAB0: CF451088 00650098 73007365
	v_dual_lshlrev_b32 v113, 16, v113 :: v_dual_lshlrev_b32 v111, 16, v111// 00000000DABC: CF451090 00710090 6F006F71
	v_dual_lshlrev_b32 v105, 8, v105 :: v_dual_lshlrev_b32 v103, 8, v103// 00000000DAC8: CF451088 00690088 67006769
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000DAD4: BF870214
	v_and_b32_e32 v32, 0xff0000, v102                          // 00000000DAD8: 3640CCFF 00FF0000
	v_and_or_b32 v33, 0xff00, v101, v110                       // 00000000DAE0: D6570021 05BACAFF 0000FF00
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000DAEC: BF870214
	v_and_b32_e32 v34, 0xff0000, v113                          // 00000000DAF0: 3644E2FF 00FF0000
	v_and_or_b32 v35, 0xff00, v105, v114                       // 00000000DAF8: D6570023 05CAD2FF 0000FF00
	v_and_b32_e32 v104, 0xff, v104                             // 00000000DB04: 36D0D0FF 000000FF
	v_dual_lshlrev_b32 v109, 24, v109 :: v_dual_lshlrev_b32 v100, 16, v100// 00000000DB0C: CF451098 006D0090 6400646D
	v_or3_b32 v32, v32, v33, v112                              // 00000000DB18: D6580020 05C24320
	s_delay_alu instid0(VALU_DEP_4)                            // 00000000DB20: BF870004
	v_or3_b32 v33, v34, v35, v115                              // 00000000DB24: D6580021 05CE4722
	v_and_b32_e32 v34, 0xff0000, v111                          // 00000000DB2C: 3644DEFF 00FF0000
	v_and_or_b32 v35, 0xff00, v103, v104                       // 00000000DB34: D6570023 05A2CEFF 0000FF00
	v_and_b32_e32 v116, 0xff, v126                             // 00000000DB40: 36E8FCFF 000000FF
	v_dual_lshlrev_b32 v117, 8, v123 :: v_dual_lshlrev_b32 v124, 16, v124// 00000000DB48: CF451088 007B0090 7C007C75
	v_dual_lshlrev_b32 v123, 24, v127 :: v_dual_lshlrev_b32 v121, 24, v121// 00000000DB54: CF451098 007F0098 7900797B
	s_delay_alu instid0(VALU_DEP_4) | instskip(SKIP_1) | instid1(VALU_DEP_4)// 00000000DB60: BF870224
	v_or3_b32 v34, v34, v35, v109                              // 00000000DB64: D6580022 05B64722
	v_and_b32_e32 v35, 0xff0000, v100                          // 00000000DB6C: 3646C8FF 00FF0000
	v_and_or_b32 v36, 0xff00, v117, v116                       // 00000000DB74: D6570024 05D2EAFF 0000FF00
	v_and_b32_e32 v120, 0xff, v120                             // 00000000DB80: 36F0F0FF 000000FF
	v_dual_lshlrev_b32 v126, 8, v119 :: v_dual_lshlrev_b32 v118, 16, v118// 00000000DB88: CF451088 00770090 7600767E
	v_and_b32_e32 v127, 0xff, v108                             // 00000000DB94: 36FED8FF 000000FF
	s_delay_alu instid0(VALU_DEP_4) | instskip(SKIP_1) | instid1(VALU_DEP_4)// 00000000DB9C: BF870224
	v_or3_b32 v35, v35, v36, v123                              // 00000000DBA0: D6580023 05EE4923
	v_and_b32_e32 v36, 0xff0000, v124                          // 00000000DBA8: 3648F8FF 00FF0000
	v_and_or_b32 v37, 0xff00, v126, v120                       // 00000000DBB0: D6570025 05E2FCFF 0000FF00
	v_dual_lshlrev_b32 v119, 8, v107 :: v_dual_lshlrev_b32 v125, 24, v125// 00000000DBBC: CF451088 006B0098 7D007D77
	v_and_b32_e32 v122, 0xff, v122                             // 00000000DBC8: 36F4F4FF 000000FF
	v_mul_u32_u24_e32 v28, v72, v106                           // 00000000DBD0: 1638D548
	s_delay_alu instid0(VALU_DEP_4)                            // 00000000DBD4: BF870004
	v_or3_b32 v36, v36, v37, v121                              // 00000000DBD8: D6580024 05E64B24
	v_and_b32_e32 v37, 0xff0000, v118                          // 00000000DBE0: 364AECFF 00FF0000
	v_and_or_b32 v38, 0xff00, v119, v127                       // 00000000DBE8: D6570026 05FEEEFF 0000FF00
	v_mul_u32_u24_e32 v29, v73, v106                           // 00000000DBF4: 163AD549
	v_mul_u32_u24_e32 v30, v74, v106                           // 00000000DBF8: 163CD54A
	v_mul_u32_u24_e32 v31, v75, v106                           // 00000000DBFC: 163ED54B
	v_dual_lshlrev_b32 v14, 8, v97 :: v_dual_lshlrev_b32 v25, 24, v95// 00000000DC00: CF451088 00610098 19005F0E
	v_or3_b32 v37, v37, v38, v125                              // 00000000DC0C: D6580025 05F64D25
	scratch_load_b32 v38, off, off offset:56 th:TH_LOAD_LU     // 00000000DC14: ED05007C 00300026 00003800
	v_and_b32_e32 v15, 0xf7, v96                               // 00000000DC20: 361EC0FF 000000F7
	v_dual_lshlrev_b32 v12, 24, v99 :: v_dual_lshlrev_b32 v13, 16, v98// 00000000DC28: CF451098 00630090 0D00620C
	v_and_b32_e32 v24, 0xff, v96                               // 00000000DC34: 3630C0FF 000000FF
	v_dual_lshlrev_b32 v40, 16, v94 :: v_dual_lshlrev_b32 v41, 8, v93// 00000000DC3C: CF451090 005E0088 29005D28
	v_and_b32_e32 v42, 0xf7, v92                               // 00000000DC48: 3654B8FF 000000F7
	v_and_or_b32 v15, 0xf700, v14, v15                         // 00000000DC50: D657000F 043E1CFF 0000F700
	v_and_b32_e32 v14, 0xff00, v14                             // 00000000DC5C: 361C1CFF 0000FF00
	v_and_b32_e32 v43, 0xff, v92                               // 00000000DC64: 3656B8FF 000000FF
	v_dual_lshlrev_b32 v46, 8, v85 :: v_dual_lshlrev_b32 v79, 24, v79// 00000000DC6C: CF451088 00550098 4F004F2E
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000DC78: BF870214
	v_and_or_b32 v15, 0xf70000, v13, v15                       // 00000000DC7C: D657000F 043E1AFF 00F70000
	v_or_b32_e32 v14, v14, v24                                 // 00000000DC88: 381C310E
	v_and_or_b32 v24, 0xf700, v41, v42                         // 00000000DC8C: D6570018 04AA52FF 0000F700
	v_and_b32_e32 v41, 0xff00, v41                             // 00000000DC98: 365252FF 0000FF00
	v_and_b32_e32 v13, 0xff0000, v13                           // 00000000DCA0: 361A1AFF 00FF0000
	v_and_b32_e32 v47, 0xf7, v84                               // 00000000DCA8: 365EA8FF 000000F7
	v_dual_lshlrev_b32 v44, 24, v87 :: v_dual_lshlrev_b32 v45, 16, v86// 00000000DCB0: CF451098 00570090 2D00562C
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000DCBC: BF870214
	v_or_b32_e32 v41, v41, v43                                 // 00000000DCC0: 38525729
	v_or_b32_e32 v13, v13, v14                                 // 00000000DCC4: 381A1D0D
	v_and_or_b32 v14, 0xf70000, v40, v24                       // 00000000DCC8: D657000E 046250FF 00F70000
	v_and_b32_e32 v24, 0xff0000, v40                           // 00000000DCD4: 363050FF 00FF0000
	v_and_b32_e32 v84, 0xff, v84                               // 00000000DCDC: 36A8A8FF 000000FF
	v_dual_lshlrev_b32 v96, 16, v66 :: v_dual_lshlrev_b32 v97, 8, v65// 00000000DCE4: CF451090 00420088 61004160
	v_or_b32_e32 v65, v12, v13                                 // 00000000DCF0: 38821B0C
	s_delay_alu instid0(VALU_DEP_4)                            // 00000000DCF4: BF870004
	v_or_b32_e32 v24, v24, v41                                 // 00000000DCF8: 38305318
	v_and_or_b32 v41, 0xf7000000, v12, v15                     // 00000000DCFC: D6570029 043E18FF F7000000
	v_and_or_b32 v12, 0xf700, v46, v47                         // 00000000DD08: D657000C 04BE5CFF 0000F700
	v_and_b32_e32 v13, 0xff00, v46                             // 00000000DD14: 361A5CFF 0000FF00
	v_dual_lshlrev_b32 v78, 16, v78 :: v_dual_lshlrev_b32 v77, 8, v77// 00000000DD1C: CF451090 004E0088 4D004D4E
	v_and_b32_e32 v85, 0xf7, v76                               // 00000000DD28: 36AA98FF 000000F7
	v_and_or_b32 v40, 0xf7000000, v25, v14                     // 00000000DD30: D6570028 043A32FF F7000000
	s_delay_alu instid0(VALU_DEP_4) | instskip(SKIP_4) | instid1(VALU_DEP_4)// 00000000DD3C: BF870254
	v_or_b32_e32 v13, v13, v84                                 // 00000000DD40: 381AA90D
	v_and_or_b32 v12, 0xf70000, v45, v12                       // 00000000DD44: D657000C 04325AFF 00F70000
	v_and_b32_e32 v14, 0xff0000, v45                           // 00000000DD50: 361C5AFF 00FF0000
	v_and_b32_e32 v76, 0xff, v76                               // 00000000DD58: 369898FF 000000FF
	v_dual_lshlrev_b32 v86, 24, v91 :: v_dual_lshlrev_b32 v87, 16, v90// 00000000DD60: CF451098 005B0090 57005A56
	v_and_or_b32 v43, 0xf7000000, v44, v12                     // 00000000DD6C: D657002B 043258FF F7000000
	s_delay_alu instid0(VALU_DEP_4)                            // 00000000DD78: BF870004
	v_or_b32_e32 v13, v14, v13                                 // 00000000DD7C: 381A1B0E
	v_and_or_b32 v12, 0xf700, v77, v85                         // 00000000DD80: D657000C 05569AFF 0000F700
	v_dual_lshlrev_b32 v89, 8, v89 :: v_dual_lshlrev_b32 v83, 24, v83// 00000000DD8C: CF451088 00590098 53005359
	v_and_b32_e32 v90, 0xf7, v88                               // 00000000DD98: 36B4B0FF 000000F7
	v_dual_lshlrev_b32 v92, 8, v69 :: v_dual_lshlrev_b32 v95, 24, v67// 00000000DDA0: CF451088 00450098 5F00435C
	v_or_b32_e32 v67, v44, v13                                 // 00000000DDAC: 38861B2C
	v_and_b32_e32 v13, 0xff00, v77                             // 00000000DDB0: 361A9AFF 0000FF00
	v_and_or_b32 v12, 0xf70000, v78, v12                       // 00000000DDB8: D657000C 04329CFF 00F70000
	v_and_b32_e32 v14, 0xff0000, v78                           // 00000000DDC4: 361C9CFF 00FF0000
	v_dual_lshlrev_b32 v82, 16, v82 :: v_dual_lshlrev_b32 v81, 8, v81// 00000000DDCC: CF451090 00520088 51005152
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000DDD8: BF870214
	v_or_b32_e32 v13, v13, v76                                 // 00000000DDDC: 381A990D
	v_and_or_b32 v42, 0xf7000000, v79, v12                     // 00000000DDE0: D657002A 04329EFF F7000000
	v_and_or_b32 v12, 0xf700, v89, v90                         // 00000000DDEC: D657000C 056AB2FF 0000F700
	v_and_b32_e32 v91, 0xf7, v80                               // 00000000DDF8: 36B6A0FF 000000F7
	v_and_b32_e32 v88, 0xff, v88                               // 00000000DE00: 36B0B0FF 000000FF
	v_or_b32_e32 v13, v14, v13                                 // 00000000DE08: 381A1B0E
	v_and_b32_e32 v98, 0xf7, v64                               // 00000000DE0C: 36C480FF 000000F7
	v_and_or_b32 v12, 0xf70000, v87, v12                       // 00000000DE14: D657000C 0432AEFF 00F70000
	v_and_b32_e32 v14, 0xff0000, v87                           // 00000000DE20: 361CAEFF 00FF0000
	v_and_b32_e32 v80, 0xff, v80                               // 00000000DE28: 36A0A0FF 000000FF
	v_or_b32_e32 v66, v79, v13                                 // 00000000DE30: 38841B4F
	v_and_b32_e32 v13, 0xff00, v89                             // 00000000DE34: 361AB2FF 0000FF00
	v_and_or_b32 v45, 0xf7000000, v86, v12                     // 00000000DE3C: D657002D 0432ACFF F7000000
	v_and_or_b32 v12, 0xf700, v81, v91                         // 00000000DE48: D657000C 056EA2FF 0000F700
	v_and_b32_e32 v93, 0xf7, v68                               // 00000000DE54: 36BA88FF 000000F7
	v_dual_lshlrev_b32 v71, 24, v71 :: v_dual_lshlrev_b32 v70, 16, v70// 00000000DE5C: CF451098 00470090 46004647
	v_or_b32_e32 v13, v13, v88                                 // 00000000DE68: 381AB10D
	s_delay_alu instid0(VALU_DEP_4)                            // 00000000DE6C: BF870004
	v_and_or_b32 v12, 0xf70000, v82, v12                       // 00000000DE70: D657000C 0432A4FF 00F70000
	v_and_b32_e32 v94, 0xff, v68                               // 00000000DE7C: 36BC88FF 000000FF
	v_and_b32_e32 v99, 0xff, v64                               // 00000000DE84: 36C680FF 000000FF
	v_mul_u32_u24_e32 v26, v48, v106                           // 00000000DE8C: 1634D530
	v_or_b32_e32 v13, v14, v13                                 // 00000000DE90: 381A1B0E
	v_and_or_b32 v44, 0xf7000000, v83, v12                     // 00000000DE94: D657002C 0432A6FF F7000000
	v_and_or_b32 v12, 0xf700, v97, v98                         // 00000000DEA0: D657000C 058AC2FF 0000F700
	v_and_b32_e32 v14, 0xff0000, v82                           // 00000000DEAC: 361CA4FF 00FF0000
	v_mul_u32_u24_e32 v27, v49, v106                           // 00000000DEB4: 1636D531
	v_or_b32_e32 v69, v86, v13                                 // 00000000DEB8: 388A1B56
	v_and_b32_e32 v13, 0xff00, v81                             // 00000000DEBC: 361AA2FF 0000FF00
	v_and_or_b32 v12, 0xf70000, v96, v12                       // 00000000DEC4: D657000C 0432C0FF 00F70000
	v_and_b32_e32 v15, 0xff0000, v96                           // 00000000DED0: 361EC0FF 00FF0000
	v_or_b32_e32 v64, v25, v24                                 // 00000000DED8: 38803119
	v_mul_u32_u24_e32 v24, v50, v106                           // 00000000DEDC: 1630D532
	v_or_b32_e32 v13, v13, v80                                 // 00000000DEE0: 381AA10D
	v_and_or_b32 v46, 0xf7000000, v95, v12                     // 00000000DEE4: D657002E 0432BEFF F7000000
	v_and_or_b32 v12, 0xf700, v92, v93                         // 00000000DEF0: D657000C 0576B8FF 0000F700
	v_mad_u32_u24 v25, v50, v106, v106                         // 00000000DEFC: D60B0019 05AAD532
	v_bitop3_b32 v50, v117, 0xf7f7, v116 bitop3:0xc8           // 00000000DF04: D6340132 1DD1FF75 0000F7F7
	v_or_b32_e32 v13, v14, v13                                 // 00000000DF10: 381A1B0E
	v_and_b32_e32 v14, 0xff0000, v70                           // 00000000DF14: 361C8CFF 00FF0000
	v_and_or_b32 v12, 0xf70000, v70, v12                       // 00000000DF1C: D657000C 04328CFF 00F70000
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_3)// 00000000DF28: BF8701A3
	v_or_b32_e32 v68, v83, v13                                 // 00000000DF2C: 38881B53
	v_and_b32_e32 v13, 0xff00, v97                             // 00000000DF30: 361AC2FF 0000FF00
	v_and_or_b32 v47, 0xf7000000, v71, v12                     // 00000000DF38: D657002F 04328EFF F7000000
	v_and_b32_e32 v12, 0xff00, v92                             // 00000000DF44: 3618B8FF 0000FF00
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000DF4C: BF870113
	v_or_b32_e32 v13, v13, v99                                 // 00000000DF50: 381AC70D
	v_or_b32_e32 v12, v12, v94                                 // 00000000DF54: 3818BD0C
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_3)// 00000000DF58: BF8701A2
	v_or_b32_e32 v13, v15, v13                                 // 00000000DF5C: 381A1B0F
	v_bitop3_b32 v15, v105, 0xf7f7, v114 bitop3:0xc8           // 00000000DF60: D634010F 1DC9FF69 0000F7F7
	v_or_b32_e32 v12, v14, v12                                 // 00000000DF6C: 3818190E
	v_bitop3_b32 v14, v101, 0xf7f7, v110 bitop3:0xc8           // 00000000DF70: D634010E 1DB9FF65 0000F7F7
	s_delay_alu instid0(VALU_DEP_4) | instskip(SKIP_1) | instid1(VALU_DEP_4)// 00000000DF7C: BF870224
	v_or_b32_e32 v70, v95, v13                                 // 00000000DF80: 388C1B5F
	v_bitop3_b32 v13, v119, 0xf7f7, v127 bitop3:0xc8           // 00000000DF84: D634010D 1DFDFF77 0000F7F7
	v_or_b32_e32 v71, v71, v12                                 // 00000000DF90: 388E1947
	s_delay_alu instid0(VALU_DEP_4) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000DF94: BF870124
	v_and_or_b32 v12, 0xf70000, v102, v14                      // 00000000DF98: D657000C 043ACCFF 00F70000
	v_and_or_b32 v14, 0xf70000, v113, v15                      // 00000000DFA4: D657000E 043EE2FF 00F70000
	v_and_or_b32 v76, 0xf7000000, v112, v12                    // 00000000DFB0: D657004C 0432E0FF F7000000
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000DFBC: BF870002
	v_and_or_b32 v77, 0xf7000000, v115, v14                    // 00000000DFC0: D657004D 043AE6FF F7000000
	v_bitop3_b32 v12, v126, 0xf7f7, v120 bitop3:0xc8           // 00000000DFCC: D634010C 1DE1FF7E 0000F7F7
	s_wait_loadcnt 0x0                                         // 00000000DFD8: BFC00000
	v_lshlrev_b32_e32 v107, 16, v38                            // 00000000DFDC: 30D64C90
	scratch_load_b32 v38, off, off offset:48 th:TH_LOAD_LU     // 00000000DFE0: ED05007C 00300026 00003000
	s_wait_loadcnt 0x0                                         // 00000000DFEC: BFC00000
	v_lshlrev_b32_e32 v108, 8, v38                             // 00000000DFF0: 30D84C88
	scratch_load_b32 v38, off, off offset:52 th:TH_LOAD_LU     // 00000000DFF4: ED05007C 00300026 00003400
	v_and_or_b32 v39, 0xff00, v108, v122                       // 00000000E000: D6570027 05EAD8FF 0000FF00
	v_bitop3_b32 v14, v108, 0xf7f7, v122 bitop3:0xc8           // 00000000E00C: D634010E 1DE9FF6C 0000F7F7
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_3) | instid1(VALU_DEP_1)// 00000000E018: BF8700C1
	v_and_or_b32 v14, 0xf70000, v107, v14                      // 00000000E01C: D657000E 043AD6FF 00F70000
	s_wait_loadcnt 0x0                                         // 00000000E028: BFC00000
	v_lshlrev_b32_e32 v72, 24, v38                             // 00000000E02C: 30904C98
	v_and_b32_e32 v38, 0xff0000, v107                          // 00000000E030: 364CD6FF 00FF0000
	v_or3_b32 v38, v38, v39, v72                               // 00000000E038: D6580026 05224F26
	scratch_load_b32 v39, off, off offset:36 th:TH_LOAD_LU     // 00000000E040: ED05007C 00300027 00002400
	s_wait_loadcnt 0x0                                         // 00000000E04C: BFC00000
	v_and_b32_e32 v73, 0xff, v39                               // 00000000E050: 36924EFF 000000FF
	scratch_load_b32 v39, off, off offset:44 th:TH_LOAD_LU     // 00000000E058: ED05007C 00300027 00002C00
	s_wait_loadcnt 0x0                                         // 00000000E064: BFC00000
	v_lshlrev_b32_e32 v74, 16, v39                             // 00000000E068: 30944E90
	scratch_load_b32 v39, off, off offset:32 th:TH_LOAD_LU     // 00000000E06C: ED05007C 00300027 00002000
	v_and_or_b32 v82, 0xf7000000, v72, v14                     // 00000000E078: D6570052 043A90FF F7000000
	s_wait_loadcnt 0x0                                         // 00000000E084: BFC00000
	v_lshlrev_b32_e32 v75, 8, v39                              // 00000000E088: 30964E88
	scratch_load_b32 v39, off, off offset:40 th:TH_LOAD_LU     // 00000000E08C: ED05007C 00300027 00002800
	s_wait_loadcnt 0x0                                         // 00000000E098: BFC00000
	v_lshlrev_b32_e32 v48, 24, v39                             // 00000000E09C: 30604E98
	v_and_b32_e32 v39, 0xff0000, v74                           // 00000000E0A0: 364E94FF 00FF0000
	v_and_or_b32 v49, 0xff00, v75, v73                         // 00000000E0A8: D6570031 052696FF 0000FF00
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000E0B4: BF870121
	v_or3_b32 v39, v39, v49, v48                               // 00000000E0B8: D6580027 04C26327
	v_bitop3_b32 v49, v103, 0xf7f7, v104 bitop3:0xc8           // 00000000E0C0: D6340131 1DA1FF67 0000F7F7
	v_wmma_i32_16x16x64_iu8 v[24:31], v[64:71], v[32:39], v[24:31] neg_lo:[1,0,0]// 00000000E0CC: CC720018 3C624140
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000E0D4: BF870001
	v_and_or_b32 v15, 0xf70000, v111, v49                      // 00000000E0D8: D657000F 04C6DEFF 00F70000
	v_and_or_b32 v49, 0xf70000, v100, v50                      // 00000000E0E4: D6570031 04CAC8FF 00F70000
	v_nop                                                      // 00000000E0F0: 7E000000
	v_nop                                                      // 00000000E0F4: 7E000000
	v_nop                                                      // 00000000E0F8: 7E000000
	v_nop                                                      // 00000000E0FC: 7E000000
	v_nop                                                      // 00000000E100: 7E000000
	v_nop                                                      // 00000000E104: 7E000000
	v_and_or_b32 v32, 0xf70000, v124, v12                      // 00000000E108: D6570020 0432F8FF 00F70000
	v_and_or_b32 v33, 0xf70000, v118, v13                      // 00000000E114: D6570021 0436ECFF 00F70000
	v_mov_b32_e32 v13, 0                                       // 00000000E120: 7E1A0280
	v_and_or_b32 v78, 0xf7000000, v109, v15                    // 00000000E124: D657004E 043EDAFF F7000000
	v_and_or_b32 v79, 0xf7000000, v123, v49                    // 00000000E130: D657004F 04C6F6FF F7000000
	v_bitop3_b32 v15, v75, 0xf7f7, v73 bitop3:0xc8             // 00000000E13C: D634010F 1D25FF4B 0000F7F7
	v_lshl_or_b32 v49, v51, 7, v106                            // 00000000E148: D6560031 05A90F33
	v_and_or_b32 v80, 0xf7000000, v121, v32                    // 00000000E150: D6570050 0482F2FF F7000000
	v_and_or_b32 v81, 0xf7000000, v125, v33                    // 00000000E15C: D6570051 0486FAFF F7000000
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000E168: BF870214
	v_and_or_b32 v15, 0xf70000, v74, v15                       // 00000000E16C: D657000F 043E94FF 00F70000
	v_lshlrev_b32_e32 v12, 2, v49                              // 00000000E178: 30186282
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000E17C: BF870112
	v_and_or_b32 v83, 0xf7000000, v48, v15                     // 00000000E180: D6570053 043E60FF F7000000
	v_add_nc_u64_e32 v[14:15], s[4:5], v[12:13]                // 00000000E18C: 501C1804
	v_lshlrev_b32_e32 v12, 1, v49                              // 00000000E190: 30186281
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000E194: BF870093
	v_wmma_f32_16x16x64_fp8_fp8 v[32:39], v[40:47], v[76:83], 0// 00000000E198: CC6A0020 1A029928
	v_sub_nc_u64_e32 v[12:13], 0, v[12:13]                     // 00000000E1A0: 52181880
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000E1A4: BF870001
	v_add_nc_u64_e32 v[12:13], v[14:15], v[12:13]              // 00000000E1A8: 5018190E
	v_wmma_f32_16x16x128_f8f6f4 v[40:47], v[0:11], v[16:23], 0 matrix_a_fmt:MATRIX_FMT_FP6 matrix_b_fmt:MATRIX_FMT_FP4// 00000000E1AC: CC335028 02022100
	s_clause 0x2                                               // 00000000E1B4: BF850002
	global_store_b32 v49, v44, s[4:5] offset:4864 scale_offset // 00000000E1B8: EE068004 16010000 00130031
	global_store_b32 v49, v46, s[4:5] offset:4992 scale_offset // 00000000E1C4: EE068004 17010000 00138031
	global_store_b16 v[12:13], v52, off offset:1024            // 00000000E1D0: EE06407C 1A000000 0004000C
	s_clause 0x1                                               // 00000000E1DC: BF850001
	scratch_load_b128 v[0:3], off, off th:TH_LOAD_LU           // 00000000E1E0: ED05C07C 00300000 00000000
	scratch_load_b128 v[4:7], off, off offset:16 th:TH_LOAD_LU // 00000000E1EC: ED05C07C 00300004 00001000
	s_wait_loadcnt 0x1                                         // 00000000E1F8: BFC00001
	s_clause 0x3                                               // 00000000E1FC: BF850003
	global_store_b32 v49, v0, s[4:5] scale_offset              // 00000000E200: EE068004 00010000 00000031
	global_store_b32 v49, v1, s[4:5] offset:64 scale_offset    // 00000000E20C: EE068004 00810000 00004031
	global_store_b32 v49, v2, s[4:5] offset:128 scale_offset   // 00000000E218: EE068004 01010000 00008031
	global_store_b32 v49, v3, s[4:5] offset:192 scale_offset   // 00000000E224: EE068004 01810000 0000C031
	s_wait_loadcnt 0x0                                         // 00000000E230: BFC00000
	s_clause 0x28                                              // 00000000E234: BF850028
	global_store_b32 v49, v4, s[4:5] offset:256 scale_offset   // 00000000E238: EE068004 02010000 00010031
	global_store_b32 v49, v5, s[4:5] offset:320 scale_offset   // 00000000E244: EE068004 02810000 00014031
	global_store_b32 v49, v6, s[4:5] offset:384 scale_offset   // 00000000E250: EE068004 03010000 00018031
	global_store_b32 v49, v7, s[4:5] offset:448 scale_offset   // 00000000E25C: EE068004 03810000 0001C031
	global_store_d16_hi_b16 v49, v52, s[4:5] offset:1056 scale_offset// 00000000E268: EE094004 1A010000 00042031
	global_store_b16 v49, v53, s[4:5] offset:1088 scale_offset // 00000000E274: EE064004 1A810000 00044031
	global_store_d16_hi_b16 v49, v53, s[4:5] offset:1120 scale_offset// 00000000E280: EE094004 1A810000 00046031
	global_store_b16 v49, v54, s[4:5] offset:1152 scale_offset // 00000000E28C: EE064004 1B010000 00048031
	global_store_d16_hi_b16 v49, v54, s[4:5] offset:1184 scale_offset// 00000000E298: EE094004 1B010000 0004A031
	global_store_b16 v49, v55, s[4:5] offset:1216 scale_offset // 00000000E2A4: EE064004 1B810000 0004C031
	global_store_b32 v49, v24, s[4:5] offset:1536 scale_offset // 00000000E2B0: EE068004 0C010000 00060031
	global_store_d16_hi_b16 v49, v55, s[4:5] offset:1248 scale_offset// 00000000E2BC: EE094004 1B810000 0004E031
	global_store_b32 v49, v25, s[4:5] offset:1600 scale_offset // 00000000E2C8: EE068004 0C810000 00064031
	global_store_b32 v49, v26, s[4:5] offset:1664 scale_offset // 00000000E2D4: EE068004 0D010000 00068031
	global_store_b32 v49, v27, s[4:5] offset:1728 scale_offset // 00000000E2E0: EE068004 0D810000 0006C031
	global_store_b32 v49, v28, s[4:5] offset:1792 scale_offset // 00000000E2EC: EE068004 0E010000 00070031
	global_store_b32 v49, v29, s[4:5] offset:1856 scale_offset // 00000000E2F8: EE068004 0E810000 00074031
	global_store_b32 v49, v30, s[4:5] offset:1920 scale_offset // 00000000E304: EE068004 0F010000 00078031
	global_store_b32 v49, v56, s[4:5] offset:2560 scale_offset // 00000000E310: EE068004 1C010000 000A0031
	global_store_b32 v49, v31, s[4:5] offset:1984 scale_offset // 00000000E31C: EE068004 0F810000 0007C031
	global_store_b32 v49, v57, s[4:5] offset:2624 scale_offset // 00000000E328: EE068004 1C810000 000A4031
	global_store_b32 v49, v58, s[4:5] offset:2688 scale_offset // 00000000E334: EE068004 1D010000 000A8031
	global_store_b32 v49, v59, s[4:5] offset:2752 scale_offset // 00000000E340: EE068004 1D810000 000AC031
	global_store_b32 v49, v60, s[4:5] offset:2816 scale_offset // 00000000E34C: EE068004 1E010000 000B0031
	global_store_b32 v49, v61, s[4:5] offset:2880 scale_offset // 00000000E358: EE068004 1E810000 000B4031
	global_store_b32 v49, v62, s[4:5] offset:2944 scale_offset // 00000000E364: EE068004 1F010000 000B8031
	global_store_b32 v49, v32, s[4:5] offset:3584 scale_offset // 00000000E370: EE068004 10010000 000E0031
	global_store_b32 v49, v63, s[4:5] offset:3008 scale_offset // 00000000E37C: EE068004 1F810000 000BC031
	global_store_b32 v49, v33, s[4:5] offset:3648 scale_offset // 00000000E388: EE068004 10810000 000E4031
	global_store_b32 v49, v34, s[4:5] offset:3712 scale_offset // 00000000E394: EE068004 11010000 000E8031
	global_store_b32 v49, v35, s[4:5] offset:3776 scale_offset // 00000000E3A0: EE068004 11810000 000EC031
	global_store_b32 v49, v36, s[4:5] offset:3840 scale_offset // 00000000E3AC: EE068004 12010000 000F0031
	global_store_b32 v49, v37, s[4:5] offset:3904 scale_offset // 00000000E3B8: EE068004 12810000 000F4031
	global_store_b32 v49, v38, s[4:5] offset:3968 scale_offset // 00000000E3C4: EE068004 13010000 000F8031
	global_store_b32 v49, v40, s[4:5] offset:4608 scale_offset // 00000000E3D0: EE068004 14010000 00120031
	global_store_b32 v49, v39, s[4:5] offset:4032 scale_offset // 00000000E3DC: EE068004 13810000 000FC031
	global_store_b32 v49, v41, s[4:5] offset:4672 scale_offset // 00000000E3E8: EE068004 14810000 00124031
	global_store_b32 v49, v42, s[4:5] offset:4736 scale_offset // 00000000E3F4: EE068004 15010000 00128031
	global_store_b32 v49, v43, s[4:5] offset:4800 scale_offset // 00000000E400: EE068004 15810000 0012C031
	global_store_b32 v49, v45, s[4:5] offset:4928 scale_offset // 00000000E40C: EE068004 16810000 00134031
	global_store_b32 v49, v47, s[4:5] offset:5056 scale_offset // 00000000E418: EE068004 17810000 0013C031
	s_sendmsg sendmsg(MSG_DEALLOC_VGPRS)                       // 00000000E424: BFB60003
	s_endpgm                                                   // 00000000E428: BFB00000
	s_nop 0                                                    // 00000000E42C: BF800000
	s_nop 0                                                    // 00000000E430: BF800000
	s_nop 0                                                    // 00000000E434: BF800000
	s_nop 0                                                    // 00000000E438: BF800000
	s_nop 0                                                    // 00000000E43C: BF800000
	s_nop 0                                                    // 00000000E440: BF800000
	s_nop 0                                                    // 00000000E444: BF800000
	s_nop 0                                                    // 00000000E448: BF800000
	s_nop 0                                                    // 00000000E44C: BF800000
	s_nop 0                                                    // 00000000E450: BF800000
	s_nop 0                                                    // 00000000E454: BF800000
	s_nop 0                                                    // 00000000E458: BF800000
	s_nop 0                                                    // 00000000E45C: BF800000
	s_nop 0                                                    // 00000000E460: BF800000
	s_nop 0                                                    // 00000000E464: BF800000
	s_nop 0                                                    // 00000000E468: BF800000
	s_nop 0                                                    // 00000000E46C: BF800000
	s_nop 0                                                    // 00000000E470: BF800000
	s_nop 0                                                    // 00000000E474: BF800000
	s_nop 0                                                    // 00000000E478: BF800000
	s_nop 0                                                    // 00000000E47C: BF800000
	s_nop 0                                                    // 00000000E480: BF800000
	s_nop 0                                                    // 00000000E484: BF800000
	s_nop 0                                                    // 00000000E488: BF800000
	s_nop 0                                                    // 00000000E48C: BF800000
	s_nop 0                                                    // 00000000E490: BF800000
	s_nop 0                                                    // 00000000E494: BF800000
	s_nop 0                                                    // 00000000E498: BF800000
	s_nop 0                                                    // 00000000E49C: BF800000
	s_nop 0                                                    // 00000000E4A0: BF800000
	s_nop 0                                                    // 00000000E4A4: BF800000
	s_nop 0                                                    // 00000000E4A8: BF800000
	s_nop 0                                                    // 00000000E4AC: BF800000
	s_nop 0                                                    // 00000000E4B0: BF800000
	s_nop 0                                                    // 00000000E4B4: BF800000
	s_nop 0                                                    // 00000000E4B8: BF800000
	s_nop 0                                                    // 00000000E4BC: BF800000
	s_nop 0                                                    // 00000000E4C0: BF800000
	s_nop 0                                                    // 00000000E4C4: BF800000
	s_nop 0                                                    // 00000000E4C8: BF800000
	s_nop 0                                                    // 00000000E4CC: BF800000
	s_nop 0                                                    // 00000000E4D0: BF800000
	s_nop 0                                                    // 00000000E4D4: BF800000
	s_nop 0                                                    // 00000000E4D8: BF800000
	s_nop 0                                                    // 00000000E4DC: BF800000
	s_nop 0                                                    // 00000000E4E0: BF800000
	s_nop 0                                                    // 00000000E4E4: BF800000
	s_nop 0                                                    // 00000000E4E8: BF800000
	s_nop 0                                                    // 00000000E4EC: BF800000
	s_nop 0                                                    // 00000000E4F0: BF800000
	s_nop 0                                                    // 00000000E4F4: BF800000
	s_nop 0                                                    // 00000000E4F8: BF800000
	s_nop 0                                                    // 00000000E4FC: BF800000

000000000000e500 <wmma12_scaled>:
	s_clause 0x1                                               // 00000000E500: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000E504: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000E50C: F4002080 F8000010
	v_dual_mov_b32 v34, 0 :: v_dual_lshlrev_b32 v1, 7, v0      // 00000000E514: CA220080 22000087
	v_dual_mov_b32 v35, 0 :: v_dual_lshrrev_b32 v66, 4, v0     // 00000000E51C: CA2A0080 23420084
	v_dual_mov_b32 v36, 0 :: v_dual_mov_b32 v37, 0             // 00000000E524: CA100080 24240080
	s_delay_alu instid0(VALU_DEP_3)                            // 00000000E52C: BF870003
	v_or_b32_e32 v3, 2, v1                                     // 00000000E530: 38060282
	v_or_b32_e32 v2, 1, v1                                     // 00000000E534: 38040281
	v_dual_mov_b32 v38, 0 :: v_dual_bitop2_b32 v4, 3, v1 bitop3:0x54// 00000000E538: CF212080 00000083 04540126
	v_dual_mov_b32 v39, 0 :: v_dual_mov_b32 v40, 0             // 00000000E544: CA100080 27280080
	v_dual_mov_b32 v41, 0 :: v_dual_mov_b32 v42, 0             // 00000000E54C: CA100080 292A0080
	v_dual_mov_b32 v43, 0 :: v_dual_mov_b32 v44, 0             // 00000000E554: CA100080 2B2C0080
	v_dual_mov_b32 v45, 0 :: v_dual_mov_b32 v46, 0             // 00000000E55C: CA100080 2D2E0080
	v_dual_mov_b32 v47, 0 :: v_dual_mov_b32 v48, 0             // 00000000E564: CA100080 2F300080
	v_mov_b32_e32 v49, 0                                       // 00000000E56C: 7E620280
	s_wait_xcnt 0x0                                            // 00000000E570: BFC50000
	s_mov_b32 s0, 0                                            // 00000000E574: BE800080
	s_mov_b32 s1, 0                                            // 00000000E578: BE810080
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000E57C: BF870009
	s_lshr_b32 s8, s1, 3                                       // 00000000E580: 85088301
	s_and_b32 s9, s1, 12                                       // 00000000E584: 8B098C01
	s_and_b32 s8, s8, 6                                        // 00000000E588: 8B088608
	v_or_b32_e32 v7, s9, v2                                    // 00000000E58C: 380E0409
	v_add_lshl_u32 v6, s8, v66, 4                              // 00000000E590: D6470006 02128408
	v_or_b32_e32 v5, s9, v1                                    // 00000000E598: 380A0209
	s_mov_b32 m0, s0                                           // 00000000E59C: BEFD0000
	s_add_co_i32 s1, s1, 4                                     // 00000000E5A0: 81018401
	v_movrels_b32_e32 v8, v34                                  // 00000000E5A4: 7E108722
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 00000000E5A8: BF8700B2
	v_dual_add_nc_u32 v7, v7, v6 :: v_dual_add_nc_u32 v5, v5, v6// 00000000E5AC: CF410107 00060105 05000607
	s_add_co_i32 s0, s0, 1                                     // 00000000E5B8: 81008100
	s_cmp_eq_u32 s1, 64                                        // 00000000E5BC: BF06C001
	v_and_b32_e32 v7, 0x3fd, v7                                // 00000000E5C0: 360E0EFF 000003FD
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000E5C8: BF870002
	v_and_b32_e32 v5, 0x3fc, v5                                // 00000000E5CC: 360A0AFF 000003FC
	s_wait_kmcnt 0x0                                           // 00000000E5D4: BFC70000
	s_clause 0x1                                               // 00000000E5D8: BF850001
	global_load_b32 v7, v7, s[6:7] scale_offset                // 00000000E5DC: EE050006 00010007 00000007
	global_load_b32 v5, v5, s[6:7] scale_offset                // 00000000E5E8: EE050006 00010005 00000005
	s_wait_loadcnt 0x1                                         // 00000000E5F4: BFC00001
	s_wait_xcnt 0x1                                            // 00000000E5F8: BFC50001
	v_lshlrev_b32_e32 v7, 8, v7                                // 00000000E5FC: 300E0E88
	s_wait_loadcnt 0x0                                         // 00000000E600: BFC00000
	v_and_or_b32 v5, 0xf7, v5, v8                              // 00000000E604: D6570005 04220AFF 000000F7
	v_or_b32_e32 v8, s9, v3                                    // 00000000E610: 38100609
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000E614: BF870112
	v_movreld_b32_e32 v34, v5                                  // 00000000E618: 7E448505
	v_add_nc_u32_e32 v8, v8, v6                                // 00000000E61C: 4A100D08
	v_and_or_b32 v5, 0xf700, v7, v5                            // 00000000E620: D6570005 04160EFF 0000F700
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000E62C: BF870112
	v_and_b32_e32 v8, 0x3fe, v8                                // 00000000E630: 361010FF 000003FE
	v_movreld_b32_e32 v34, v5                                  // 00000000E638: 7E448505
	global_load_b32 v7, v8, s[6:7] scale_offset                // 00000000E63C: EE050006 00010007 00000008
	s_wait_loadcnt 0x0                                         // 00000000E648: BFC00000
	v_dual_lshlrev_b32 v7, 16, v7 :: v_dual_bitop2_b32 v8, s9, v4 bitop3:0x54// 00000000E64C: CF452090 00070009 08540407
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000E658: BF870111
	v_add_nc_u32_e32 v6, v8, v6                                // 00000000E65C: 4A0C0D08
	v_and_or_b32 v5, 0xf70000, v7, v5                          // 00000000E660: D6570005 04160EFF 00F70000
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000E66C: BF870112
	v_and_b32_e32 v6, 0x3ff, v6                                // 00000000E670: 360C0CFF 000003FF
	v_movreld_b32_e32 v34, v5                                  // 00000000E678: 7E448505
	global_load_b32 v6, v6, s[6:7] scale_offset                // 00000000E67C: EE050006 00010006 00000006
	s_wait_loadcnt 0x0                                         // 00000000E688: BFC00000
	v_lshlrev_b32_e32 v6, 24, v6                               // 00000000E68C: 300C0C98
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000E690: BF870091
	v_and_or_b32 v5, 0xf7000000, v6, v5                        // 00000000E694: D6570005 04160CFF F7000000
	v_movreld_b32_e32 v34, v5                                  // 00000000E6A0: 7E448505
	s_cbranch_scc0 65461                                       // 00000000E6A4: BFA1FFB5 <wmma12_scaled+0x7c>
	v_dual_mov_b32 v2, 0 :: v_dual_bitop2_b32 v67, 15, v0 bitop3:0x40// 00000000E6A8: CF212080 0000008F 43400002
	v_dual_mov_b32 v5, 0 :: v_dual_mov_b32 v3, 0               // 00000000E6B4: CF208080 00000080 03000005
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 00000000E6C0: BF8701B2
	v_dual_mov_b32 v4, 0 :: v_dual_lshlrev_b32 v1, 7, v67      // 00000000E6C4: CA220080 04008687
	v_dual_mov_b32 v6, 0 :: v_dual_mov_b32 v7, 0               // 00000000E6CC: CA100080 06060080
	v_dual_mov_b32 v8, 0 :: v_dual_mov_b32 v9, 0               // 00000000E6D4: CA100080 08080080
	v_or_b32_e32 v68, 0x803, v1                                // 00000000E6DC: 388802FF 00000803
	v_dual_mov_b32 v10, 0 :: v_dual_mov_b32 v11, 0             // 00000000E6E4: CA100080 0A0A0080
	v_dual_mov_b32 v12, 0 :: v_dual_mov_b32 v13, 0             // 00000000E6EC: CA100080 0C0C0080
	v_dual_mov_b32 v14, 0 :: v_dual_mov_b32 v15, 0             // 00000000E6F4: CA100080 0E0E0080
	v_dual_mov_b32 v16, 0 :: v_dual_mov_b32 v17, 0             // 00000000E6FC: CA100080 10100080
	v_dual_mov_b32 v18, 0 :: v_dual_mov_b32 v19, 0             // 00000000E704: CA100080 12120080
	v_dual_mov_b32 v20, 0 :: v_dual_mov_b32 v21, 0             // 00000000E70C: CA100080 14140080
	v_dual_mov_b32 v22, 0 :: v_dual_mov_b32 v23, 0             // 00000000E714: CA100080 16160080
	v_dual_mov_b32 v24, 0 :: v_dual_mov_b32 v25, 0             // 00000000E71C: CA100080 18180080
	v_dual_mov_b32 v26, 0 :: v_dual_mov_b32 v27, 0             // 00000000E724: CA100080 1A1A0080
	v_dual_mov_b32 v28, 0 :: v_dual_mov_b32 v29, 0             // 00000000E72C: CA100080 1C1C0080
	v_dual_mov_b32 v30, 0 :: v_dual_mov_b32 v31, 0             // 00000000E734: CA100080 1E1E0080
	v_dual_mov_b32 v32, 0 :: v_dual_mov_b32 v33, 0             // 00000000E73C: CA100080 20200080
	v_dual_mov_b32 v50, 0 :: v_dual_mov_b32 v51, 0             // 00000000E744: CA100080 32320080
	v_dual_mov_b32 v52, 0 :: v_dual_mov_b32 v53, 0             // 00000000E74C: CA100080 34340080
	v_dual_mov_b32 v54, 0 :: v_dual_mov_b32 v55, 0             // 00000000E754: CA100080 36360080
	v_dual_mov_b32 v56, 0 :: v_dual_mov_b32 v57, 0             // 00000000E75C: CA100080 38380080
	v_dual_mov_b32 v58, 0 :: v_dual_mov_b32 v59, 0             // 00000000E764: CA100080 3A3A0080
	v_dual_mov_b32 v60, 0 :: v_dual_mov_b32 v61, 0             // 00000000E76C: CA100080 3C3C0080
	v_dual_mov_b32 v62, 0 :: v_dual_mov_b32 v63, 0             // 00000000E774: CA100080 3E3E0080
	v_dual_mov_b32 v64, 0 :: v_dual_mov_b32 v65, 0             // 00000000E77C: CA100080 40400080
	s_mov_b32 s0, 0                                            // 00000000E784: BE800080
	s_mov_b32 s1, 0                                            // 00000000E788: BE810080
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000E78C: BF870009
	v_sub_co_u32 v69, s9, s1, 32                               // 00000000E790: D7010945 00014001
	s_lshr_b32 s8, s1, 4                                       // 00000000E798: 85088401
	s_lshr_b32 m0, s1, 3                                       // 00000000E79C: 857D8301
	s_and_b32 s8, s8, 2                                        // 00000000E7A0: 8B088208
	v_cndmask_b32_e64 v70, v69, s1, s9                         // 00000000E7A4: D5010046 00240345
	v_add_nc_u32_e32 v71, s8, v66                              // 00000000E7AC: 4A8E8408
	s_and_b32 s1, s0, 28                                       // 00000000E7B0: 8B019C00
	v_readfirstlane_b32 s8, v69                                // 00000000E7B4: 7E100545
	s_add_co_i32 s0, s0, 4                                     // 00000000E7B8: 81008400
	v_lshl_add_u32 v70, v71, 5, v70                            // 00000000E7BC: D6460046 05190B47
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000E7C4: BF870121
	v_dual_lshlrev_b32 v71, 4, v70 :: v_dual_add_nc_u32 v73, v70, v1// 00000000E7C8: CF450084 00460146 49000147
	v_bfe_i32 v72, v70, 27, 1                                  // 00000000E7D4: D6110048 02053746
	v_dual_add_nc_u32 v70, v68, v70 :: v_dual_bitop2_b32 v71, v71, v67 bitop3:0x54// 00000000E7DC: CF412144 00460147 47544346
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000E7E8: BF870092
	v_dual_add_nc_u32 v74, 7, v73 :: v_dual_lshrrev_b32 v72, 22, v72// 00000000E7EC: CF415087 00490096 4800484A
	v_dual_ashrrev_i32 v75, 31, v74 :: v_dual_add_nc_u32 v72, v71, v72// 00000000E7F8: CF59009F 004A0147 4800484B
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000E804: BF870111
	v_lshrrev_b32_e32 v75, 22, v75                             // 00000000E808: 32969696
	v_and_b32_e32 v72, 0xfffffc00, v72                         // 00000000E80C: 369090FF FFFFFC00
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_4) | instid1(VALU_DEP_1)// 00000000E814: BF8700D1
	v_dual_add_nc_u32 v75, v74, v75 :: v_dual_sub_nc_u32 v71, v71, v72// 00000000E818: CF41414A 004B0147 4700484B
	v_movrels_b32_e32 v72, v2                                  // 00000000E824: 7E908702
	global_load_b32 v71, v71, s[2:3] scale_offset              // 00000000E828: EE050002 00010047 00000047
	s_wait_loadcnt 0x0                                         // 00000000E834: BFC00000
	v_and_b32_e32 v71, 15, v71                                 // 00000000E838: 368E8E8F
	v_lshl_or_b32 v71, v71, s1, v72                            // 00000000E83C: D6560047 05200347
	v_add_nc_u32_e32 v72, 3, v73                               // 00000000E844: 4A909283
	v_and_b32_e32 v75, 0xfffffc00, v75                         // 00000000E848: 369696FF FFFFFC00
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000E850: BF870113
	v_movreld_b32_e32 v2, v71                                  // 00000000E854: 7E048547
	v_dual_ashrrev_i32 v73, 31, v72 :: v_dual_sub_nc_u32 v74, v74, v75// 00000000E858: CF59409F 0048014A 4A004B49
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000E864: BF870001
	v_lshrrev_b32_e32 v73, 22, v73                             // 00000000E868: 32929296
	global_load_b32 v71, v74, s[6:7] scale_offset              // 00000000E86C: EE050006 00010047 0000004A
	s_wait_xcnt 0x0                                            // 00000000E878: BFC50000
	v_movrels_b32_e32 v74, v18                                 // 00000000E87C: 7E948712
	s_wait_loadcnt 0x0                                         // 00000000E880: BFC00000
	v_dual_add_nc_u32 v73, v72, v73 :: v_dual_bitop2_b32 v71, 15, v71 bitop3:0x40// 00000000E884: CF412148 0049008F 47404749
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000E890: BF870111
	v_and_b32_e32 v73, 0xfffffc00, v73                         // 00000000E894: 369292FF FFFFFC00
	v_lshl_or_b32 v71, v71, s1, v74                            // 00000000E89C: D6560047 05280347
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_3)// 00000000E8A4: BF8701A2
	v_sub_nc_u32_e32 v72, v72, v73                             // 00000000E8A8: 4C909348
	v_movrels_b32_e32 v73, v50                                 // 00000000E8AC: 7E928732
	v_movreld_b32_e32 v18, v71                                 // 00000000E8B0: 7E248547
	global_load_b32 v71, v72, s[6:7] scale_offset              // 00000000E8B4: EE050006 00010047 00000048
	s_wait_xcnt 0x0                                            // 00000000E8C0: BFC50000
	v_ashrrev_i32_e32 v72, 31, v70                             // 00000000E8C4: 34908C9F
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000E8C8: BF870091
	v_lshrrev_b32_e32 v72, 22, v72                             // 00000000E8CC: 32909096
	v_add_nc_u32_e32 v72, v70, v72                             // 00000000E8D0: 4A909146
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000E8D4: BF870091
	v_and_b32_e32 v72, 0xfffffc00, v72                         // 00000000E8D8: 369090FF FFFFFC00
	v_sub_nc_u32_e32 v70, v70, v72                             // 00000000E8E0: 4C8C9146
	global_load_b32 v70, v70, s[6:7] scale_offset              // 00000000E8E4: EE050006 00010046 00000046
	s_wait_loadcnt 0x1                                         // 00000000E8F0: BFC00001
	v_and_b32_e32 v71, 15, v71                                 // 00000000E8F4: 368E8E8F
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000E8F8: BF870091
	v_lshl_or_b32 v71, v71, s1, v73                            // 00000000E8FC: D6560047 05240347
	v_movreld_b32_e32 v50, v71                                 // 00000000E904: 7E648547
	v_movrels_b32_e32 v71, v58                                 // 00000000E908: 7E8E873A
	s_wait_loadcnt 0x0                                         // 00000000E90C: BFC00000
	v_and_b32_e32 v70, 15, v70                                 // 00000000E910: 368C8C8F
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 00000000E914: BF8704A1
	v_lshl_or_b32 v69, v70, s1, v71                            // 00000000E918: D6560045 051C0346
	s_add_co_i32 s1, s8, 33                                    // 00000000E920: 8101A108
	s_cmp_eq_u32 s1, 64                                        // 00000000E924: BF06C001
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000E928: BF870001
	v_movreld_b32_e32 v58, v69                                 // 00000000E92C: 7E748545
	s_cbranch_scc0 65430                                       // 00000000E930: BFA1FF96 <wmma12_scaled+0x28c>
	v_mad_u32_u24 v1, v66, 3, v67                              // 00000000E934: D60B0001 050D0742
	s_movk_i32 s0, 0x300                                       // 00000000E93C: B0000300
	v_mul_u32_u24_e32 v17, 3, v0                               // 00000000E940: 16220083
	s_movk_i32 s2, 0xab                                        // 00000000E944: B00200AB
	s_movk_i32 s6, 0x2ac                                       // 00000000E948: B00602AC
	v_add_nc_u16 v10, v1, 1                                    // 00000000E94C: D703000A 00010301
	v_add_nc_u16 v12, v1, 2                                    // 00000000E954: D703000C 00010501
	v_and_b32_e32 v11, 0xff, v1                                // 00000000E95C: 361602FF 000000FF
	v_add_nc_u16 v13, v1, 3                                    // 00000000E964: D703000D 00010701
	v_add_nc_u32_e32 v28, v66, v67                             // 00000000E96C: 4A388742
	v_and_b32_e32 v14, 0xff, v10                               // 00000000E970: 361C14FF 000000FF
	v_and_b32_e32 v15, 0xff, v12                               // 00000000E978: 361E18FF 000000FF
	v_mul_lo_u16 v11, 0xcd, v11                                // 00000000E980: D705000B 000216FF 000000CD
	v_and_b32_e32 v16, 0xff, v13                               // 00000000E98C: 36201AFF 000000FF
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000E994: BF870214
	v_mul_lo_u16 v14, 0xcd, v14                                // 00000000E998: D705000E 00021CFF 000000CD
	v_mul_lo_u16 v15, 0xcd, v15                                // 00000000E9A4: D705000F 00021EFF 000000CD
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000E9B0: BF870214
	v_lshrrev_b16 v11, 10, v11                                 // 00000000E9B4: D739000B 0002168A
	v_mul_lo_u16 v16, 0xcd, v16                                // 00000000E9BC: D7050010 000220FF 000000CD
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000E9C8: BF870214
	v_lshrrev_b16 v14, 10, v14                                 // 00000000E9CC: D739000E 00021C8A
	v_lshrrev_b16 v15, 10, v15                                 // 00000000E9D4: D739000F 00021E8A
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000E9DC: BF870214
	v_mul_lo_u16 v11, v11, 5                                   // 00000000E9E0: D705000B 00010B0B
	v_lshrrev_b16 v16, 10, v16                                 // 00000000E9E8: D7390010 0002208A
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000E9F0: BF870214
	v_mul_lo_u16 v14, v14, 5                                   // 00000000E9F4: D705000E 00010B0E
	v_mul_lo_u16 v15, v15, 5                                   // 00000000E9FC: D705000F 00010B0F
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000EA04: BF870214
	v_sub_nc_u16 v1, v1, v11                                   // 00000000EA08: D7040001 00021701
	v_mul_lo_u16 v16, v16, 5                                   // 00000000EA10: D7050010 00010B10
	v_mul_u32_u24_e32 v11, 0x30000, v0                         // 00000000EA18: 161600FF 00030000
	v_sub_nc_u16 v10, v10, v14                                 // 00000000EA20: D704000A 00021D0A
	v_sub_nc_u16 v12, v12, v15                                 // 00000000EA28: D704000C 00021F0C
	v_lshlrev_b32_e32 v14, 24, v0                              // 00000000EA30: 301C0098
	v_mad_u32_u24 v0, v0, s0, 0x100                            // 00000000EA34: D60B0000 03FC0100 00000100
	v_sub_nc_u16 v13, v13, v16                                 // 00000000EA40: D704000D 0002210D
	v_mul_lo_u16 v15, 0x56, v67                                // 00000000EA48: D705000F 000286FF 00000056
	v_add_nc_u16 v1, 0x7d, v1                                  // 00000000EA54: D7030001 000202FF 0000007D
	v_and_b32_e32 v10, 0xff, v10                               // 00000000EA60: 361414FF 000000FF
	v_and_b32_e32 v12, 0xff, v12                               // 00000000EA68: 361818FF 000000FF
	v_sub_nc_u32_e32 v14, 0x3000000, v14                       // 00000000EA70: 4C1C1CFF 03000000
	v_and_b32_e32 v0, 0x300, v0                                // 00000000EA78: 360000FF 00000300
	v_lshrrev_b16 v15, 8, v15                                  // 00000000EA80: D739000F 00021E88
	v_lshlrev_b32_e32 v13, 24, v13                             // 00000000EA88: 301A1A98
	v_perm_b32 v1, v10, v1, 0x6050400                          // 00000000EA8C: D6440001 03FE030A 06050400
	v_lshlrev_b32_e32 v10, 16, v12                             // 00000000EA98: 30141890
	v_mul_lo_u16 v12, 0x56, v28                                // 00000000EA9C: D705000C 000238FF 00000056
	s_mov_b32 s0, 0x20000                                      // 00000000EAA8: BE8000FF 00020000
	v_and_or_b32 v0, v17, 3, v0                                // 00000000EAB0: D6570000 04010711
	v_mul_lo_u16 v15, v15, 3                                   // 00000000EAB8: D705000F 0001070F
	v_bitop3_b32 v11, v11, s0, 0x30000 bitop3:0x6c             // 00000000EAC0: D634050B 8BFC010B 00030000
	v_lshrrev_b16 v12, 8, v12                                  // 00000000EACC: D739000C 00021888
	v_mad_u16 v16, 0x56, v67, 0x56                             // 00000000EAD4: D6410010 03FE86FF 00000056
	v_or3_b32 v10, v1, v10, v13                                // 00000000EAE0: D658000A 04361501
	v_mov_b32_e32 v1, 0                                        // 00000000EAE8: 7E020280
	v_and_b32_e32 v14, 0x3000000, v14                          // 00000000EAEC: 361C1CFF 03000000
	v_sub_nc_u16 v15, v67, v15                                 // 00000000EAF4: D704000F 00021F43
	v_mul_lo_u16 v12, v12, 3                                   // 00000000EAFC: D705000C 0001070C
	v_lshrrev_b16 v13, 8, v16                                  // 00000000EB04: D739000D 00022088
	s_get_pc_i64 s[0:1]                                        // 00000000EB0C: BE804700
	s_add_nc_u64 s[0:1], s[0:1], lit64(0xffffffffffffa4f0)     // 00000000EB10: A980FE00 FFFFA4F0 FFFFFFFF
	v_or3_b32 v11, v0, v11, v14                                // 00000000EB1C: D658000B 043A1700
	v_and_b32_e32 v0, 0xff, v15                                // 00000000EB24: 36001EFF 000000FF
	v_sub_nc_u16 v12, v28, v12                                 // 00000000EB2C: D704000C 0002191C
	v_mul_lo_u16 v13, v13, 3                                   // 00000000EB34: D705000D 0001070D
	v_add_nc_u32_e32 v31, 0x7d7d7d00, v10                      // 00000000EB3C: 4A3E14FF 7D7D7D00
	v_add_nc_u32_e32 v30, 0x7e7e7e7e, v11                      // 00000000EB44: 4A3C16FF 7E7E7E7E
	v_mad_u16 v11, v28, s2, 0x156                              // 00000000EB4C: D641000B 03FC051C 00000156
	s_movk_i32 s2, 0xac                                        // 00000000EB58: B00200AC
	v_add_nc_u64_e32 v[26:27], s[0:1], v[0:1]                  // 00000000EB5C: 50340000
	v_and_b32_e32 v0, 0xff, v12                                // 00000000EB60: 360018FF 000000FF
	v_sub_nc_u16 v12, v67, v13                                 // 00000000EB68: D704000C 00021B43
	v_lshrrev_b16 v11, 9, v11                                  // 00000000EB70: D739000B 00021689
	v_mad_u16 v13, 0x56, v67, s2                               // 00000000EB78: D641000D 000A86FF 00000056
	s_get_pc_i64 s[2:3]                                        // 00000000EB84: BE824700
	s_add_nc_u64 s[2:3], s[2:3], lit64(0xffffffffffffa47b)     // 00000000EB88: A982FE02 FFFFA47B FFFFFFFF
	v_add_nc_u16 v29, v12, 1                                   // 00000000EB94: D703001D 0001030C
	v_mul_lo_u16 v32, v11, 3                                   // 00000000EB9C: D7050020 0001070B
	v_lshrrev_b16 v33, 8, v13                                  // 00000000EBA4: D7390021 00021A88
	v_wmma_scale_f32_16x16x128_f8f6f4 v[10:17], v[34:49], v[2:9], 0, v31, v30 matrix_b_fmt:MATRIX_FMT_FP4 matrix_a_scale:MATRIX_SCALE_ROW1// 00000000EBAC: CC350800 00023D1F CC33400A 02020522
	v_nop                                                      // 00000000EBBC: 7E000000
	v_nop                                                      // 00000000EBC0: 7E000000
	v_nop                                                      // 00000000EBC4: 7E000000
	v_nop                                                      // 00000000EBC8: 7E000000
	v_nop                                                      // 00000000EBCC: 7E000000
	v_nop                                                      // 00000000EBD0: 7E000000
	v_nop                                                      // 00000000EBD4: 7E000000
	v_nop                                                      // 00000000EBD8: 7E000000
	v_mad_u16 v34, 0xab, v28, s6                               // 00000000EBDC: D6410022 001A38FF 000000AB
	s_movk_i32 s6, 0x102                                       // 00000000EBE8: B0060102
	v_add_nc_u64_e32 v[30:31], s[2:3], v[0:1]                  // 00000000EBEC: 503C0002
	v_and_b32_e32 v0, 0xff, v29                                // 00000000EBF0: 36003AFF 000000FF
	v_sub_nc_u16 v29, v28, v32                                 // 00000000EBF8: D704001D 0002411C
	v_mul_lo_u16 v35, v33, 3                                   // 00000000EC00: D7050023 00010721
	v_lshrrev_b16 v34, 9, v34                                  // 00000000EC08: D7390022 00024489
	v_mad_u16 v36, 0x56, v67, s6                               // 00000000EC10: D6410024 001A86FF 00000056
	s_movk_i32 s6, 0x402                                       // 00000000EC1C: B0060402
	v_add_nc_u64_e32 v[32:33], s[0:1], v[0:1]                  // 00000000EC20: 50400000
	v_add_nc_u16 v0, v29, 2                                    // 00000000EC24: D7030000 0001051D
	v_sub_nc_u16 v29, v67, v35                                 // 00000000EC2C: D704001D 00024743
	v_mul_lo_u16 v34, v34, 3                                   // 00000000EC34: D7050022 00010722
	v_lshrrev_b16 v35, 8, v36                                  // 00000000EC3C: D7390023 00024888
	v_mad_u16 v36, 0xab, v28, s6                               // 00000000EC44: D6410024 001A38FF 000000AB
	v_and_b32_e32 v0, 0xff, v0                                 // 00000000EC50: 360000FF 000000FF
	v_add_nc_u16 v29, v29, 2                                   // 00000000EC58: D703001D 0001051D
	v_sub_nc_u16 v37, v28, v34                                 // 00000000EC60: D7040025 0002451C
	v_mul_lo_u16 v38, v35, 3                                   // 00000000EC68: D7050026 00010723
	v_lshrrev_b16 v36, 9, v36                                  // 00000000EC70: D7390024 00024889
	v_add_nc_u64_e32 v[34:35], s[2:3], v[0:1]                  // 00000000EC78: 50440002
	v_and_b32_e32 v0, 0xff, v29                                // 00000000EC7C: 36003AFF 000000FF
	v_add_nc_u16 v29, v37, 4                                   // 00000000EC84: D703001D 00010925
	v_sub_nc_u16 v38, v67, v38                                 // 00000000EC8C: D7040026 00024D43
	v_mul_lo_u16 v39, v36, 3                                   // 00000000EC94: D7050027 00010724
	s_movk_i32 s6, 0x158                                       // 00000000EC9C: B0060158
	v_add_nc_u64_e32 v[36:37], s[0:1], v[0:1]                  // 00000000ECA0: 50480000
	v_and_b32_e32 v0, 0xff, v29                                // 00000000ECA4: 36003AFF 000000FF
	v_add_nc_u16 v29, v38, 3                                   // 00000000ECAC: D703001D 00010726
	v_sub_nc_u16 v40, v28, v39                                 // 00000000ECB4: D7040028 00024F1C
	global_load_u8 v42, v[26:27], off                          // 00000000ECBC: EE04007C 0000002A 0000001A
	global_load_u8 v43, v[30:31], off                          // 00000000ECC8: EE04007C 0000002B 0000001E
	global_load_u8 v44, v[32:33], off                          // 00000000ECD4: EE04007C 0000002C 00000020
	global_load_u8 v45, v[34:35], off                          // 00000000ECE0: EE04007C 0000002D 00000022
	v_add_nc_u64_e32 v[38:39], s[2:3], v[0:1]                  // 00000000ECEC: 504C0002
	v_and_b32_e32 v0, 0xff, v29                                // 00000000ECF0: 36003AFF 000000FF
	v_add_nc_u16 v29, v40, 6                                   // 00000000ECF8: D703001D 00010D28
	global_load_u8 v46, v[36:37], off                          // 00000000ED00: EE04007C 0000002E 00000024
	global_load_u8 v47, v[38:39], off                          // 00000000ED0C: EE04007C 0000002F 00000026
	v_add_nc_u64_e32 v[40:41], s[0:1], v[0:1]                  // 00000000ED18: 50500000
	v_and_b32_e32 v0, 0xff, v29                                // 00000000ED1C: 36003AFF 000000FF
	v_mad_u16 v29, 0x56, v67, s6                               // 00000000ED24: D641001D 001A86FF 00000056
	s_movk_i32 s6, 0x558                                       // 00000000ED30: B0060558
	s_wait_xcnt 0x5                                            // 00000000ED34: BFC50005
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000ED38: BF870112
	v_add_nc_u64_e32 v[26:27], s[2:3], v[0:1]                  // 00000000ED3C: 50340002
	v_lshrrev_b16 v29, 8, v29                                  // 00000000ED40: D739001D 00023A88
	global_load_u8 v36, v[40:41], off                          // 00000000ED48: EE04007C 00000024 00000028
	global_load_u8 v37, v[26:27], off                          // 00000000ED54: EE04007C 00000025 0000001A
	v_mul_lo_u16 v29, v29, 3                                   // 00000000ED60: D705001D 0001071D
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000ED68: BF870091
	v_sub_nc_u16 v29, v67, v29                                 // 00000000ED6C: D704001D 00023B43
	v_add_nc_u16 v29, v29, 4                                   // 00000000ED74: D703001D 0001091D
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 00000000ED7C: BF870131
	v_and_b32_e32 v0, 0xff, v29                                // 00000000ED80: 36003AFF 000000FF
	v_mad_u16 v29, 0xab, v28, s6                               // 00000000ED88: D641001D 001A38FF 000000AB
	s_movk_i32 s6, 0x1ae                                       // 00000000ED94: B00601AE
	v_add_nc_u64_e32 v[30:31], s[0:1], v[0:1]                  // 00000000ED98: 503C0000
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000ED9C: BF870092
	v_lshrrev_b16 v29, 9, v29                                  // 00000000EDA0: D739001D 00023A89
	v_mul_lo_u16 v29, v29, 3                                   // 00000000EDA8: D705001D 0001071D
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000EDB0: BF870091
	v_sub_nc_u16 v29, v28, v29                                 // 00000000EDB4: D704001D 00023B1C
	v_add_nc_u16 v29, v29, 8                                   // 00000000EDBC: D703001D 0001111D
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 00000000EDC4: BF870131
	v_and_b32_e32 v0, 0xff, v29                                // 00000000EDC8: 36003AFF 000000FF
	v_mad_u16 v29, 0x56, v67, s6                               // 00000000EDD0: D641001D 001A86FF 00000056
	s_movk_i32 s6, 0x6ae                                       // 00000000EDDC: B00606AE
	v_add_nc_u64_e32 v[32:33], s[2:3], v[0:1]                  // 00000000EDE0: 50400002
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_3) | instid1(VALU_DEP_1)// 00000000EDE4: BF8700C2
	v_lshrrev_b16 v29, 8, v29                                  // 00000000EDE8: D739001D 00023A88
	global_load_u8 v48, v[30:31], off                          // 00000000EDF0: EE04007C 00000030 0000001E
	global_load_u8 v49, v[32:33], off                          // 00000000EDFC: EE04007C 00000031 00000020
	v_mul_lo_u16 v29, v29, 3                                   // 00000000EE08: D705001D 0001071D
	v_sub_nc_u16 v29, v67, v29                                 // 00000000EE10: D704001D 00023B43
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000EE18: BF870091
	v_add_nc_u16 v29, v29, 5                                   // 00000000EE1C: D703001D 00010B1D
	v_and_b32_e32 v0, 0xff, v29                                // 00000000EE24: 36003AFF 000000FF
	v_mad_u16 v29, 0xab, v28, s6                               // 00000000EE2C: D641001D 001A38FF 000000AB
	s_movk_i32 s6, 0x204                                       // 00000000EE38: B0060204
	s_wait_xcnt 0x2                                            // 00000000EE3C: BFC50002
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000EE40: BF870112
	v_add_nc_u64_e32 v[26:27], s[0:1], v[0:1]                  // 00000000EE44: 50340000
	v_lshrrev_b16 v29, 9, v29                                  // 00000000EE48: D739001D 00023A89
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000EE50: BF870091
	v_mul_lo_u16 v29, v29, 3                                   // 00000000EE54: D705001D 0001071D
	v_sub_nc_u16 v29, v28, v29                                 // 00000000EE5C: D704001D 00023B1C
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000EE64: BF870091
	v_add_nc_u16 v29, v29, 10                                  // 00000000EE68: D703001D 0001151D
	v_and_b32_e32 v0, 0xff, v29                                // 00000000EE70: 36003AFF 000000FF
	v_mad_u16 v29, 0x56, v67, s6                               // 00000000EE78: D641001D 001A86FF 00000056
	s_movk_i32 s6, 0x804                                       // 00000000EE84: B0060804
	s_wait_xcnt 0x1                                            // 00000000EE88: BFC50001
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000EE8C: BF870112
	v_add_nc_u64_e32 v[30:31], s[2:3], v[0:1]                  // 00000000EE90: 503C0002
	v_lshrrev_b16 v29, 8, v29                                  // 00000000EE94: D739001D 00023A88
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000EE9C: BF870091
	v_mul_lo_u16 v29, v29, 3                                   // 00000000EEA0: D705001D 0001071D
	v_sub_nc_u16 v29, v67, v29                                 // 00000000EEA8: D704001D 00023B43
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000EEB0: BF870091
	v_add_nc_u16 v29, v29, 6                                   // 00000000EEB4: D703001D 00010D1D
	v_and_b32_e32 v0, 0xff, v29                                // 00000000EEBC: 36003AFF 000000FF
	v_mad_u16 v29, 0xab, v28, s6                               // 00000000EEC4: D641001D 001A38FF 000000AB
	s_movk_i32 s6, 0x95a                                       // 00000000EED0: B006095A
	s_wait_xcnt 0x0                                            // 00000000EED4: BFC50000
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000EED8: BF870112
	v_add_nc_u64_e32 v[32:33], s[0:1], v[0:1]                  // 00000000EEDC: 50400000
	v_lshrrev_b16 v29, 9, v29                                  // 00000000EEE0: D739001D 00023A89
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000EEE8: BF870091
	v_mul_lo_u16 v29, v29, 3                                   // 00000000EEEC: D705001D 0001071D
	v_sub_nc_u16 v29, v28, v29                                 // 00000000EEF4: D704001D 00023B1C
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000EEFC: BF870091
	v_add_nc_u16 v29, v29, 12                                  // 00000000EF00: D703001D 0001191D
	v_and_b32_e32 v0, 0xff, v29                                // 00000000EF08: 36003AFF 000000FF
	v_mad_u16 v29, 0xab, v28, s6                               // 00000000EF10: D641001D 001A38FF 000000AB
	s_movk_i32 s6, 0x25a                                       // 00000000EF1C: B006025A
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000EF20: BF870091
	v_lshrrev_b16 v29, 9, v29                                  // 00000000EF24: D739001D 00023A89
	v_mul_lo_u16 v29, v29, 3                                   // 00000000EF2C: D705001D 0001071D
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000EF34: BF870121
	v_sub_nc_u16 v34, v28, v29                                 // 00000000EF38: D7040022 00023B1C
	v_mad_u16 v28, 0x56, v67, s6                               // 00000000EF40: D641001C 001A86FF 00000056
	v_add_nc_u16 v38, v34, 14                                  // 00000000EF4C: D7030026 00011D22
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000EF54: BF870092
	v_lshrrev_b16 v28, 8, v28                                  // 00000000EF58: D739001C 00023888
	v_mul_lo_u16 v28, v28, 3                                   // 00000000EF60: D705001C 0001071C
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000EF68: BF870091
	v_sub_nc_u16 v28, v67, v28                                 // 00000000EF6C: D704001C 00023943
	v_add_nc_u16 v35, v28, 7                                   // 00000000EF74: D7030023 00010F1C
	v_add_nc_u64_e32 v[28:29], s[2:3], v[0:1]                  // 00000000EF7C: 50380002
	global_load_u8 v68, v[26:27], off                          // 00000000EF80: EE04007C 00000044 0000001A
	global_load_u8 v69, v[30:31], off                          // 00000000EF8C: EE04007C 00000045 0000001E
	global_load_u8 v70, v[32:33], off                          // 00000000EF98: EE04007C 00000046 00000020
	global_load_u8 v71, v[28:29], off                          // 00000000EFA4: EE04007C 00000047 0000001C
	v_and_b32_e32 v0, 0xff, v35                                // 00000000EFB0: 360046FF 000000FF
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000EFB8: BF8700A1
	v_add_nc_u64_e32 v[34:35], s[0:1], v[0:1]                  // 00000000EFBC: 50440000
	v_and_b32_e32 v0, 0xff, v38                                // 00000000EFC0: 36004CFF 000000FF
	v_add_nc_u64_e32 v[0:1], s[2:3], v[0:1]                    // 00000000EFC8: 50000002
	global_load_u8 v72, v[34:35], off                          // 00000000EFCC: EE04007C 00000048 00000022
	global_load_u8 v73, v[0:1], off                            // 00000000EFD8: EE04007C 00000049 00000000
	s_wait_loadcnt 0xf                                         // 00000000EFE4: BFC0000F
	s_wait_xcnt 0x0                                            // 00000000EFE8: BFC50000
	v_and_b32_e32 v0, 0xffff, v42                              // 00000000EFEC: 360054FF 0000FFFF
	s_wait_loadcnt 0xe                                         // 00000000EFF4: BFC0000E
	v_and_b32_e32 v1, 0xffff, v43                              // 00000000EFF8: 360256FF 0000FFFF
	s_wait_loadcnt 0xc                                         // 00000000F000: BFC0000C
	v_dual_lshlrev_b32 v26, 8, v44 :: v_dual_lshlrev_b32 v27, 8, v45// 00000000F004: CF451088 002C0088 1B002D1A
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000F010: BF870121
	v_dual_lshlrev_b32 v42, 2, v67 :: v_dual_bitop2_b32 v0, v26, v0 bitop3:0x54// 00000000F014: CF452082 0043011A 0054002A
	s_wait_loadcnt 0xb                                         // 00000000F020: BFC0000B
	v_dual_lshlrev_b32 v43, 16, v46 :: v_dual_bitop2_b32 v1, v27, v1 bitop3:0x54// 00000000F024: CF452090 002E011B 0154012B
	s_wait_loadcnt 0xa                                         // 00000000F030: BFC0000A
	v_lshlrev_b32_e32 v44, 16, v47                             // 00000000F034: 30585E90
	v_lshl_or_b32 v47, v66, 9, v42                             // 00000000F038: D656002F 04A91342
	s_wait_loadcnt 0x8                                         // 00000000F040: BFC00008
	v_dual_lshlrev_b32 v45, 24, v36 :: v_dual_lshlrev_b32 v46, 24, v37// 00000000F044: CF451098 00240098 2E00252D
	v_wmma_f32_32x16x128_f4 v[26:41], v[50:65], v[2:9], 0      // 00000000F050: CC88401A 1A020532
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000F058: BF870001
	v_or3_b32 v0, v0, v43, v45                                 // 00000000F05C: D6580000 04B65700
	global_store_b32 v47, v26, s[4:5] offset:2048              // 00000000F064: EE068004 0D000000 0008002F
	v_or3_b32 v0, 0, v0, 0                                     // 00000000F070: D6580000 02020080
	s_clause 0x7                                               // 00000000F078: BF850007
	global_store_b32 v47, v10, s[4:5]                          // 00000000F07C: EE068004 05000000 0000002F
	global_store_b32 v47, v11, s[4:5] offset:64                // 00000000F088: EE068004 05800000 0000402F
	global_store_b32 v47, v12, s[4:5] offset:128               // 00000000F094: EE068004 06000000 0000802F
	global_store_b32 v47, v13, s[4:5] offset:192               // 00000000F0A0: EE068004 06800000 0000C02F
	global_store_b32 v47, v14, s[4:5] offset:256               // 00000000F0AC: EE068004 07000000 0001002F
	global_store_b32 v47, v15, s[4:5] offset:320               // 00000000F0B8: EE068004 07800000 0001402F
	global_store_b32 v47, v16, s[4:5] offset:384               // 00000000F0C4: EE068004 08000000 0001802F
	global_store_b32 v47, v17, s[4:5] offset:448               // 00000000F0D0: EE068004 08800000 0001C02F
	v_or3_b32 v0, 0, v0, 0                                     // 00000000F0DC: D6580000 02020080
	s_wait_loadcnt 0x5                                         // 00000000F0E4: BFC00005
	v_lshlrev_b32_e32 v42, 8, v68                              // 00000000F0E8: 30548888
	v_or3_b32 v1, v1, v44, v46                                 // 00000000F0EC: D6580001 04BA5901
	s_wait_loadcnt 0x3                                         // 00000000F0F4: BFC00003
	v_dual_lshlrev_b32 v43, 8, v69 :: v_dual_lshlrev_b32 v44, 16, v70// 00000000F0F8: CF451088 00450090 2C00462B
	s_wait_loadcnt 0x2                                         // 00000000F104: BFC00002
	v_lshlrev_b32_e32 v45, 16, v71                             // 00000000F108: 305A8E90
	s_wait_xcnt 0x8                                            // 00000000F10C: BFC50008
	v_or3_b32 v26, v48, 0, v42                                 // 00000000F110: D658001A 04A90130
	v_or3_b32 v1, 0, v1, 0                                     // 00000000F118: D6580001 02020280
	v_or3_b32 v43, v49, 0, v43                                 // 00000000F120: D658002B 04AD0131
	v_add_nc_u32_e32 v49, 0x800, v47                           // 00000000F128: 4A625EFF 00000800
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 00000000F130: BF8700B3
	v_or3_b32 v42, 0, v1, 0                                    // 00000000F134: D658002A 02020280
	s_wait_loadcnt 0x0                                         // 00000000F13C: BFC00000
	v_dual_lshlrev_b32 v46, 24, v72 :: v_dual_lshlrev_b32 v48, 24, v73// 00000000F140: CF451098 00480098 3000492E
	v_or3_b32 v1, v44, v26, v46                                // 00000000F14C: D6580001 04BA352C
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000F154: BF8700A2
	v_or3_b32 v43, v45, v43, v48                               // 00000000F158: D658002B 04C2572D
	s_wait_xcnt 0x0                                            // 00000000F160: BFC50000
	v_wmma_scale16_f32_16x16x128_f8f6f4 v[10:17], v[18:25], v[2:9], 0, v[0:1], v[42:43] matrix_a_fmt:MATRIX_FMT_FP4 matrix_b_fmt:MATRIX_FMT_FP4 matrix_b_scale:MATRIX_SCALE_ROW1 matrix_a_scale_fmt:MATRIX_SCALE_FMT_E4M3 matrix_b_scale_fmt:MATRIX_SCALE_FMT_E5M3// 00000000F164: CC3A0100 48025500 CC33600A 02020512
	s_clause 0x16                                              // 00000000F174: BF850016
	global_store_b32 v47, v10, s[4:5] offset:1024              // 00000000F178: EE068004 05000000 0004002F
	global_store_b32 v47, v11, s[4:5] offset:1088              // 00000000F184: EE068004 05800000 0004402F
	global_store_b32 v47, v12, s[4:5] offset:1152              // 00000000F190: EE068004 06000000 0004802F
	global_store_b32 v47, v13, s[4:5] offset:1216              // 00000000F19C: EE068004 06800000 0004C02F
	global_store_b32 v47, v14, s[4:5] offset:1280              // 00000000F1A8: EE068004 07000000 0005002F
	global_store_b32 v47, v15, s[4:5] offset:1344              // 00000000F1B4: EE068004 07800000 0005402F
	global_store_b32 v47, v16, s[4:5] offset:1408              // 00000000F1C0: EE068004 08000000 0005802F
	global_store_b32 v47, v17, s[4:5] offset:1472              // 00000000F1CC: EE068004 08800000 0005C02F
	global_store_b32 v49, v27, s[4:5] offset:64                // 00000000F1D8: EE068004 0D800000 00004031
	global_store_b32 v49, v28, s[4:5] offset:128               // 00000000F1E4: EE068004 0E000000 00008031
	global_store_b32 v49, v29, s[4:5] offset:192               // 00000000F1F0: EE068004 0E800000 0000C031
	global_store_b32 v49, v30, s[4:5] offset:256               // 00000000F1FC: EE068004 0F000000 00010031
	global_store_b32 v49, v31, s[4:5] offset:320               // 00000000F208: EE068004 0F800000 00014031
	global_store_b32 v49, v32, s[4:5] offset:384               // 00000000F214: EE068004 10000000 00018031
	global_store_b32 v49, v33, s[4:5] offset:448               // 00000000F220: EE068004 10800000 0001C031
	global_store_b32 v49, v34, s[4:5] offset:1024              // 00000000F22C: EE068004 11000000 00040031
	global_store_b32 v49, v35, s[4:5] offset:1088              // 00000000F238: EE068004 11800000 00044031
	global_store_b32 v49, v36, s[4:5] offset:1152              // 00000000F244: EE068004 12000000 00048031
	global_store_b32 v49, v37, s[4:5] offset:1216              // 00000000F250: EE068004 12800000 0004C031
	global_store_b32 v49, v38, s[4:5] offset:1280              // 00000000F25C: EE068004 13000000 00050031
	global_store_b32 v49, v39, s[4:5] offset:1344              // 00000000F268: EE068004 13800000 00054031
	global_store_b32 v49, v40, s[4:5] offset:1408              // 00000000F274: EE068004 14000000 00058031
	global_store_b32 v49, v41, s[4:5] offset:1472              // 00000000F280: EE068004 14800000 0005C031
	s_sendmsg sendmsg(MSG_DEALLOC_VGPRS)                       // 00000000F28C: BFB60003
	s_endpgm                                                   // 00000000F290: BFB00000
	s_nop 0                                                    // 00000000F294: BF800000
	s_nop 0                                                    // 00000000F298: BF800000
	s_nop 0                                                    // 00000000F29C: BF800000
	s_nop 0                                                    // 00000000F2A0: BF800000
	s_nop 0                                                    // 00000000F2A4: BF800000
	s_nop 0                                                    // 00000000F2A8: BF800000
	s_nop 0                                                    // 00000000F2AC: BF800000
	s_nop 0                                                    // 00000000F2B0: BF800000
	s_nop 0                                                    // 00000000F2B4: BF800000
	s_nop 0                                                    // 00000000F2B8: BF800000
	s_nop 0                                                    // 00000000F2BC: BF800000
	s_nop 0                                                    // 00000000F2C0: BF800000
	s_nop 0                                                    // 00000000F2C4: BF800000
	s_nop 0                                                    // 00000000F2C8: BF800000
	s_nop 0                                                    // 00000000F2CC: BF800000
	s_nop 0                                                    // 00000000F2D0: BF800000
	s_nop 0                                                    // 00000000F2D4: BF800000
	s_nop 0                                                    // 00000000F2D8: BF800000
	s_nop 0                                                    // 00000000F2DC: BF800000
	s_nop 0                                                    // 00000000F2E0: BF800000
	s_nop 0                                                    // 00000000F2E4: BF800000
	s_nop 0                                                    // 00000000F2E8: BF800000
	s_nop 0                                                    // 00000000F2EC: BF800000
	s_nop 0                                                    // 00000000F2F0: BF800000
	s_nop 0                                                    // 00000000F2F4: BF800000
	s_nop 0                                                    // 00000000F2F8: BF800000
	s_nop 0                                                    // 00000000F2FC: BF800000

000000000000f300 <many_vgprs>:
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000000F300: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 00000000F308: BFC70000
	s_clause 0x3e                                              // 00000000F30C: BF85003E
	global_load_b32 v2, v0, s[2:3] offset:16512 scale_offset   // 00000000F310: EE050002 00010002 00408000
	global_load_b32 v3, v0, s[2:3] offset:1280 scale_offset    // 00000000F31C: EE050002 00010003 00050000
	global_load_b32 v4, v0, s[2:3] offset:384 scale_offset     // 00000000F328: EE050002 00010004 00018000
	global_load_b32 v1, v0, s[2:3] offset:128 scale_offset     // 00000000F334: EE050002 00010001 00008000
	global_load_b32 v5, v0, s[2:3] offset:2176 scale_offset    // 00000000F340: EE050002 00010005 00088000
	global_load_b32 v6, v0, s[2:3] scale_offset                // 00000000F34C: EE050002 00010006 00000000
	global_load_b32 v7, v0, s[2:3] offset:256 scale_offset     // 00000000F358: EE050002 00010007 00010000
	global_load_b32 v8, v0, s[2:3] offset:3072 scale_offset    // 00000000F364: EE050002 00010008 000C0000
	global_load_b32 v9, v0, s[2:3] offset:512 scale_offset     // 00000000F370: EE050002 00010009 00020000
	global_load_b32 v10, v0, s[2:3] offset:3968 scale_offset   // 00000000F37C: EE050002 0001000A 000F8000
	global_load_b32 v11, v0, s[2:3] offset:640 scale_offset    // 00000000F388: EE050002 0001000B 00028000
	global_load_b32 v12, v0, s[2:3] offset:4864 scale_offset   // 00000000F394: EE050002 0001000C 00130000
	global_load_b32 v13, v0, s[2:3] offset:5760 scale_offset   // 00000000F3A0: EE050002 0001000D 00168000
	global_load_b32 v14, v0, s[2:3] offset:768 scale_offset    // 00000000F3AC: EE050002 0001000E 00030000
	global_load_b32 v15, v0, s[2:3] offset:6656 scale_offset   // 00000000F3B8: EE050002 0001000F 001A0000
	global_load_b32 v16, v0, s[2:3] offset:7552 scale_offset   // 00000000F3C4: EE050002 00010010 001D8000
	global_load_b32 v17, v0, s[2:3] offset:896 scale_offset    // 00000000F3D0: EE050002 00010011 00038000
	global_load_b32 v18, v0, s[2:3] offset:8448 scale_offset   // 00000000F3DC: EE050002 00010012 00210000
	global_load_b32 v19, v0, s[2:3] offset:1024 scale_offset   // 00000000F3E8: EE050002 00010013 00040000
	global_load_b32 v20, v0, s[2:3] offset:1152 scale_offset   // 00000000F3F4: EE050002 00010014 00048000
	global_load_b32 v21, v0, s[2:3] offset:9344 scale_offset   // 00000000F400: EE050002 00010015 00248000
	global_load_b32 v22, v0, s[2:3] offset:10240 scale_offset  // 00000000F40C: EE050002 00010016 00280000
	global_load_b32 v23, v0, s[2:3] offset:1408 scale_offset   // 00000000F418: EE050002 00010017 00058000
	global_load_b32 v24, v0, s[2:3] offset:1536 scale_offset   // 00000000F424: EE050002 00010018 00060000
	global_load_b32 v25, v0, s[2:3] offset:11136 scale_offset  // 00000000F430: EE050002 00010019 002B8000
	global_load_b32 v26, v0, s[2:3] offset:12032 scale_offset  // 00000000F43C: EE050002 0001001A 002F0000
	global_load_b32 v27, v0, s[2:3] offset:1664 scale_offset   // 00000000F448: EE050002 0001001B 00068000
	global_load_b32 v28, v0, s[2:3] offset:12928 scale_offset  // 00000000F454: EE050002 0001001C 00328000
	global_load_b32 v29, v0, s[2:3] offset:1792 scale_offset   // 00000000F460: EE050002 0001001D 00070000
	global_load_b32 v30, v0, s[2:3] offset:13824 scale_offset  // 00000000F46C: EE050002 0001001E 00360000
	global_load_b32 v31, v0, s[2:3] offset:14720 scale_offset  // 00000000F478: EE050002 0001001F 00398000
	global_load_b32 v32, v0, s[2:3] offset:1920 scale_offset   // 00000000F484: EE050002 00010020 00078000
	global_load_b32 v33, v0, s[2:3] offset:15616 scale_offset  // 00000000F490: EE050002 00010021 003D0000
	global_load_b32 v34, v0, s[2:3] offset:2048 scale_offset   // 00000000F49C: EE050002 00010022 00080000
	global_load_b32 v35, v0, s[2:3] offset:2304 scale_offset   // 00000000F4A8: EE050002 00010023 00090000
	global_load_b32 v36, v0, s[2:3] offset:17408 scale_offset  // 00000000F4B4: EE050002 00010024 00440000
	global_load_b32 v37, v0, s[2:3] offset:2432 scale_offset   // 00000000F4C0: EE050002 00010025 00098000
	global_load_b32 v38, v0, s[2:3] offset:2560 scale_offset   // 00000000F4CC: EE050002 00010026 000A0000
	global_load_b32 v39, v0, s[2:3] offset:18304 scale_offset  // 00000000F4D8: EE050002 00010027 00478000
	global_load_b32 v40, v0, s[2:3] offset:19200 scale_offset  // 00000000F4E4: EE050002 00010028 004B0000
	global_load_b32 v41, v0, s[2:3] offset:2688 scale_offset   // 00000000F4F0: EE050002 00010029 000A8000
	global_load_b32 v42, v0, s[2:3] offset:20096 scale_offset  // 00000000F4FC: EE050002 0001002A 004E8000
	global_load_b32 v43, v0, s[2:3] offset:2816 scale_offset   // 00000000F508: EE050002 0001002B 000B0000
	global_load_b32 v44, v0, s[2:3] offset:20992 scale_offset  // 00000000F514: EE050002 0001002C 00520000
	global_load_b32 v45, v0, s[2:3] offset:2944 scale_offset   // 00000000F520: EE050002 0001002D 000B8000
	global_load_b32 v46, v0, s[2:3] offset:21888 scale_offset  // 00000000F52C: EE050002 0001002E 00558000
	global_load_b32 v47, v0, s[2:3] offset:3200 scale_offset   // 00000000F538: EE050002 0001002F 000C8000
	global_load_b32 v48, v0, s[2:3] offset:23680 scale_offset  // 00000000F544: EE050002 00010030 005C8000
	global_load_b32 v49, v0, s[2:3] offset:22784 scale_offset  // 00000000F550: EE050002 00010031 00590000
	global_load_b32 v50, v0, s[2:3] offset:3328 scale_offset   // 00000000F55C: EE050002 00010032 000D0000
	global_load_b32 v51, v0, s[2:3] offset:24576 scale_offset  // 00000000F568: EE050002 00010033 00600000
	global_load_b32 v52, v0, s[2:3] offset:3456 scale_offset   // 00000000F574: EE050002 00010034 000D8000
	global_load_b32 v53, v0, s[2:3] offset:3584 scale_offset   // 00000000F580: EE050002 00010035 000E0000
	global_load_b32 v54, v0, s[2:3] offset:25472 scale_offset  // 00000000F58C: EE050002 00010036 00638000
	global_load_b32 v55, v0, s[2:3] offset:26368 scale_offset  // 00000000F598: EE050002 00010037 00670000
	global_load_b32 v56, v0, s[2:3] offset:3712 scale_offset   // 00000000F5A4: EE050002 00010038 000E8000
	global_load_b32 v57, v0, s[2:3] offset:3840 scale_offset   // 00000000F5B0: EE050002 00010039 000F0000
	global_load_b32 v58, v0, s[2:3] offset:27264 scale_offset  // 00000000F5BC: EE050002 0001003A 006A8000
	global_load_b32 v59, v0, s[2:3] offset:28160 scale_offset  // 00000000F5C8: EE050002 0001003B 006E0000
	global_load_b32 v60, v0, s[2:3] offset:29056 scale_offset  // 00000000F5D4: EE050002 0001003C 00718000
	global_load_b32 v61, v0, s[2:3] offset:29952 scale_offset  // 00000000F5E0: EE050002 0001003D 00750000
	global_load_b32 v62, v0, s[2:3] offset:4096 scale_offset   // 00000000F5EC: EE050002 0001003E 00100000
	global_load_b32 v63, v0, s[2:3] offset:4224 scale_offset   // 00000000F5F8: EE050002 0001003F 00108000
	s_clause 0x3e                                              // 00000000F604: BF85003E
	global_load_b32 v64, v0, s[2:3] offset:30848 scale_offset  // 00000000F608: EE050002 00010040 00788000
	global_load_b32 v65, v0, s[2:3] offset:4352 scale_offset   // 00000000F614: EE050002 00010041 00110000
	global_load_b32 v66, v0, s[2:3] offset:4480 scale_offset   // 00000000F620: EE050002 00010042 00118000
	global_load_b32 v67, v0, s[2:3] offset:31744 scale_offset  // 00000000F62C: EE050002 00010043 007C0000
	global_load_b32 v68, v0, s[2:3] offset:4608 scale_offset   // 00000000F638: EE050002 00010044 00120000
	global_load_b32 v69, v0, s[2:3] offset:32640 scale_offset  // 00000000F644: EE050002 00010045 007F8000
	global_load_b32 v70, v0, s[2:3] offset:4736 scale_offset   // 00000000F650: EE050002 00010046 00128000
	global_load_b32 v71, v0, s[2:3] offset:33536 scale_offset  // 00000000F65C: EE050002 00010047 00830000
	global_load_b32 v72, v0, s[2:3] offset:34432 scale_offset  // 00000000F668: EE050002 00010048 00868000
	global_load_b32 v73, v0, s[2:3] offset:5120 scale_offset   // 00000000F674: EE050002 00010049 00140000
	global_load_b32 v74, v0, s[2:3] offset:5248 scale_offset   // 00000000F680: EE050002 0001004A 00148000
	global_load_b32 v75, v0, s[2:3] offset:5376 scale_offset   // 00000000F68C: EE050002 0001004B 00150000
	global_load_b32 v76, v0, s[2:3] offset:5504 scale_offset   // 00000000F698: EE050002 0001004C 00158000
	global_load_b32 v77, v0, s[2:3] offset:5632 scale_offset   // 00000000F6A4: EE050002 0001004D 00160000
	global_load_b32 v78, v0, s[2:3] offset:35328 scale_offset  // 00000000F6B0: EE050002 0001004E 008A0000
	global_load_b32 v79, v0, s[2:3] offset:10368 scale_offset  // 00000000F6BC: EE050002 0001004F 00288000
	global_load_b32 v80, v0, s[2:3] offset:10496 scale_offset  // 00000000F6C8: EE050002 00010050 00290000
	global_load_b32 v81, v0, s[2:3] offset:10624 scale_offset  // 00000000F6D4: EE050002 00010051 00298000
	global_load_b32 v82, v0, s[2:3] offset:10752 scale_offset  // 00000000F6E0: EE050002 00010052 002A0000
	global_load_b32 v83, v0, s[2:3] offset:10880 scale_offset  // 00000000F6EC: EE050002 00010053 002A8000
	global_load_b32 v84, v0, s[2:3] offset:11008 scale_offset  // 00000000F6F8: EE050002 00010054 002B0000
	global_load_b32 v85, v0, s[2:3] offset:4992 scale_offset   // 00000000F704: EE050002 00010055 00138000
	global_load_b32 v86, v0, s[2:3] offset:36224 scale_offset  // 00000000F710: EE050002 00010056 008D8000
	global_load_b32 v87, v0, s[2:3] offset:37120 scale_offset  // 00000000F71C: EE050002 00010057 00910000
	global_load_b32 v88, v0, s[2:3] offset:17536 scale_offset  // 00000000F728: EE050002 00010058 00448000
	global_load_b32 v89, v0, s[2:3] offset:17664 scale_offset  // 00000000F734: EE050002 00010059 00450000
	global_load_b32 v90, v0, s[2:3] offset:17792 scale_offset  // 00000000F740: EE050002 0001005A 00458000
	global_load_b32 v91, v0, s[2:3] offset:17920 scale_offset  // 00000000F74C: EE050002 0001005B 00460000
	global_load_b32 v92, v0, s[2:3] offset:18048 scale_offset  // 00000000F758: EE050002 0001005C 00468000
	global_load_b32 v93, v0, s[2:3] offset:18176 scale_offset  // 00000000F764: EE050002 0001005D 00470000
	global_load_b32 v94, v0, s[2:3] offset:38016 scale_offset  // 00000000F770: EE050002 0001005E 00948000
	global_load_b32 v95, v0, s[2:3] offset:38912 scale_offset  // 00000000F77C: EE050002 0001005F 00980000
	global_load_b32 v96, v0, s[2:3] offset:24704 scale_offset  // 00000000F788: EE050002 00010060 00608000
	global_load_b32 v97, v0, s[2:3] offset:24832 scale_offset  // 00000000F794: EE050002 00010061 00610000
	global_load_b32 v98, v0, s[2:3] offset:24960 scale_offset  // 00000000F7A0: EE050002 00010062 00618000
	global_load_b32 v99, v0, s[2:3] offset:25088 scale_offset  // 00000000F7AC: EE050002 00010063 00620000
	global_load_b32 v100, v0, s[2:3] offset:25216 scale_offset // 00000000F7B8: EE050002 00010064 00628000
	global_load_b32 v101, v0, s[2:3] offset:25344 scale_offset // 00000000F7C4: EE050002 00010065 00630000
	global_load_b32 v102, v0, s[2:3] offset:39808 scale_offset // 00000000F7D0: EE050002 00010066 009B8000
	global_load_b32 v103, v0, s[2:3] offset:31872 scale_offset // 00000000F7DC: EE050002 00010067 007C8000
	global_load_b32 v104, v0, s[2:3] offset:32000 scale_offset // 00000000F7E8: EE050002 00010068 007D0000
	global_load_b32 v105, v0, s[2:3] offset:32128 scale_offset // 00000000F7F4: EE050002 00010069 007D8000
	global_load_b32 v106, v0, s[2:3] offset:32256 scale_offset // 00000000F800: EE050002 0001006A 007E0000
	global_load_b32 v107, v0, s[2:3] offset:32384 scale_offset // 00000000F80C: EE050002 0001006B 007E8000
	global_load_b32 v108, v0, s[2:3] offset:32512 scale_offset // 00000000F818: EE050002 0001006C 007F0000
	global_load_b32 v109, v0, s[2:3] offset:39040 scale_offset // 00000000F824: EE050002 0001006D 00988000
	global_load_b32 v110, v0, s[2:3] offset:39168 scale_offset // 00000000F830: EE050002 0001006E 00990000
	global_load_b32 v111, v0, s[2:3] offset:39296 scale_offset // 00000000F83C: EE050002 0001006F 00998000
	global_load_b32 v112, v0, s[2:3] offset:39424 scale_offset // 00000000F848: EE050002 00010070 009A0000
	global_load_b32 v113, v0, s[2:3] offset:39552 scale_offset // 00000000F854: EE050002 00010071 009A8000
	global_load_b32 v114, v0, s[2:3] offset:39680 scale_offset // 00000000F860: EE050002 00010072 009B0000
	global_load_b32 v115, v0, s[2:3] offset:5888 scale_offset  // 00000000F86C: EE050002 00010073 00170000
	global_load_b32 v116, v0, s[2:3] offset:6016 scale_offset  // 00000000F878: EE050002 00010074 00178000
	global_load_b32 v117, v0, s[2:3] offset:40704 scale_offset // 00000000F884: EE050002 00010075 009F0000
	global_load_b32 v118, v0, s[2:3] offset:41600 scale_offset // 00000000F890: EE050002 00010076 00A28000
	global_load_b32 v119, v0, s[2:3] offset:42496 scale_offset // 00000000F89C: EE050002 00010077 00A60000
	global_load_b32 v120, v0, s[2:3] offset:6144 scale_offset  // 00000000F8A8: EE050002 00010078 00180000
	global_load_b32 v121, v0, s[2:3] offset:6272 scale_offset  // 00000000F8B4: EE050002 00010079 00188000
	global_load_b32 v122, v0, s[2:3] offset:6400 scale_offset  // 00000000F8C0: EE050002 0001007A 00190000
	global_load_b32 v123, v0, s[2:3] offset:6528 scale_offset  // 00000000F8CC: EE050002 0001007B 00198000
	global_load_b32 v124, v0, s[2:3] offset:6784 scale_offset  // 00000000F8D8: EE050002 0001007C 001A8000
	global_load_b32 v125, v0, s[2:3] offset:6912 scale_offset  // 00000000F8E4: EE050002 0001007D 001B0000
	global_load_b32 v126, v0, s[2:3] offset:7040 scale_offset  // 00000000F8F0: EE050002 0001007E 001B8000
	s_clause 0x21                                              // 00000000F8FC: BF850021
	global_load_b32 v127, v0, s[2:3] offset:7168 scale_offset  // 00000000F900: EE050002 0001007F 001C0000
	global_load_b32 v128, v0, s[2:3] offset:7296 scale_offset  // 00000000F90C: EE050002 00010080 001C8000
	global_load_b32 v129, v0, s[2:3] offset:7424 scale_offset  // 00000000F918: EE050002 00010081 001D0000
	global_load_b32 v130, v0, s[2:3] offset:7680 scale_offset  // 00000000F924: EE050002 00010082 001E0000
	global_load_b32 v131, v0, s[2:3] offset:7808 scale_offset  // 00000000F930: EE050002 00010083 001E8000
	global_load_b32 v132, v0, s[2:3] offset:7936 scale_offset  // 00000000F93C: EE050002 00010084 001F0000
	global_load_b32 v133, v0, s[2:3] offset:8064 scale_offset  // 00000000F948: EE050002 00010085 001F8000
	global_load_b32 v134, v0, s[2:3] offset:43392 scale_offset // 00000000F954: EE050002 00010086 00A98000
	global_load_b32 v135, v0, s[2:3] offset:44288 scale_offset // 00000000F960: EE050002 00010087 00AD0000
	global_load_b32 v136, v0, s[2:3] offset:8192 scale_offset  // 00000000F96C: EE050002 00010088 00200000
	global_load_b32 v137, v0, s[2:3] offset:8320 scale_offset  // 00000000F978: EE050002 00010089 00208000
	global_load_b32 v138, v0, s[2:3] offset:8576 scale_offset  // 00000000F984: EE050002 0001008A 00218000
	global_load_b32 v139, v0, s[2:3] offset:8704 scale_offset  // 00000000F990: EE050002 0001008B 00220000
	global_load_b32 v140, v0, s[2:3] offset:8832 scale_offset  // 00000000F99C: EE050002 0001008C 00228000
	global_load_b32 v141, v0, s[2:3] offset:8960 scale_offset  // 00000000F9A8: EE050002 0001008D 00230000
	global_load_b32 v142, v0, s[2:3] offset:9088 scale_offset  // 00000000F9B4: EE050002 0001008E 00238000
	global_load_b32 v143, v0, s[2:3] offset:45184 scale_offset // 00000000F9C0: EE050002 0001008F 00B08000
	global_load_b32 v144, v0, s[2:3] offset:46080 scale_offset // 00000000F9CC: EE050002 00010090 00B40000
	global_load_b32 v145, v0, s[2:3] offset:46208 scale_offset // 00000000F9D8: EE050002 00010091 00B48000
	global_load_b32 v146, v0, s[2:3] offset:46336 scale_offset // 00000000F9E4: EE050002 00010092 00B50000
	global_load_b32 v147, v0, s[2:3] offset:46464 scale_offset // 00000000F9F0: EE050002 00010093 00B58000
	global_load_b32 v148, v0, s[2:3] offset:46592 scale_offset // 00000000F9FC: EE050002 00010094 00B60000
	global_load_b32 v149, v0, s[2:3] offset:46720 scale_offset // 00000000FA08: EE050002 00010095 00B68000
	global_load_b32 v150, v0, s[2:3] offset:46848 scale_offset // 00000000FA14: EE050002 00010096 00B70000
	global_load_b32 v151, v0, s[2:3] offset:46976 scale_offset // 00000000FA20: EE050002 00010097 00B78000
	global_load_b32 v152, v0, s[2:3] offset:47872 scale_offset // 00000000FA2C: EE050002 00010098 00BB0000
	global_load_b32 v153, v0, s[2:3] offset:48768 scale_offset // 00000000FA38: EE050002 00010099 00BE8000
	global_load_b32 v157, v0, s[2:3] offset:9216 scale_offset  // 00000000FA44: EE050002 0001009D 00240000
	global_load_b32 v158, v0, s[2:3] offset:9472 scale_offset  // 00000000FA50: EE050002 0001009E 00250000
	global_load_b32 v159, v0, s[2:3] offset:9600 scale_offset  // 00000000FA5C: EE050002 0001009F 00258000
	global_load_b32 v160, v0, s[2:3] offset:9728 scale_offset  // 00000000FA68: EE050002 000100A0 00260000
	global_load_b32 v161, v0, s[2:3] offset:9856 scale_offset  // 00000000FA74: EE050002 000100A1 00268000
	global_load_b32 v162, v0, s[2:3] offset:9984 scale_offset  // 00000000FA80: EE050002 000100A2 00270000
	global_load_b32 v163, v0, s[2:3] offset:10112 scale_offset // 00000000FA8C: EE050002 000100A3 00278000
	s_wait_loadcnt 0x3e                                        // 00000000FA98: BFC0003E
	v_mul_lo_u32 v2, 0x82, v2                                  // 00000000FA9C: D72C0002 000204FF 00000082
	v_mul_lo_u32 v3, v3, 11                                    // 00000000FAA8: D72C0003 00011703
	v_dual_lshlrev_b32 v4, 2, v4 :: v_dual_lshlrev_b32 v154, 1, v1// 00000000FAB0: CF451082 00040081 9A000104
	v_mul_lo_u32 v5, v5, 18                                    // 00000000FABC: D72C0005 00012505
	v_bfe_u32 v1, v1, 3, 28                                    // 00000000FAC4: D6100001 02710701
	v_lshl_add_u32 v7, v7, 1, v7                               // 00000000FACC: D6460007 041D0307
	v_mul_lo_u32 v8, v8, 25                                    // 00000000FAD4: D72C0008 00013308
	v_xor_b32_e32 v155, v4, v6                                 // 00000000FADC: 3B360D04
	v_lshl_add_u32 v9, v9, 2, v9                               // 00000000FAE0: D6460009 04250509
	v_mul_lo_u32 v11, v11, 6                                   // 00000000FAE8: D72C000B 00010D0B
	v_mul_lo_u32 v12, v12, 39                                  // 00000000FAF0: D72C000C 00014F0C
	v_lshrrev_b32_e32 v156, 1, v3                              // 00000000FAF8: 33380681
	v_mul_lo_u32 v13, v13, 46                                  // 00000000FAFC: D72C000D 00015D0D
	v_mul_lo_u32 v14, v14, 7                                   // 00000000FB04: D72C000E 00010F0E
	v_dual_lshrrev_b32 v164, 2, v5 :: v_dual_lshlrev_b32 v10, 5, v10// 00000000FB0C: CF551082 00050085 0A000AA4
	s_delay_alu instid0(VALU_DEP_4)                            // 00000000FB18: BF870004
	v_xad_u32 v154, v156, v154, v155                           // 00000000FB1C: D645009A 066F359C
	v_lshrrev_b32_e32 v170, 3, v8                              // 00000000FB24: 33541083
	s_clause 0x6                                               // 00000000FB28: BF850006
	global_load_b32 v155, v0, s[2:3] offset:11264 scale_offset // 00000000FB2C: EE050002 0001009B 002C0000
	global_load_b32 v156, v0, s[2:3] offset:11392 scale_offset // 00000000FB38: EE050002 0001009C 002C8000
	global_load_b32 v165, v0, s[2:3] offset:11520 scale_offset // 00000000FB44: EE050002 000100A5 002D0000
	global_load_b32 v166, v0, s[2:3] offset:11648 scale_offset // 00000000FB50: EE050002 000100A6 002D8000
	global_load_b32 v167, v0, s[2:3] offset:11776 scale_offset // 00000000FB5C: EE050002 000100A7 002E0000
	global_load_b32 v168, v0, s[2:3] offset:11904 scale_offset // 00000000FB68: EE050002 000100A8 002E8000
	global_load_b32 v169, v0, s[2:3] offset:12160 scale_offset // 00000000FB74: EE050002 000100A9 002F8000
	v_mul_lo_u32 v15, v15, 53                                  // 00000000FB80: D72C000F 00016B0F
	v_mul_lo_u32 v16, v16, 60                                  // 00000000FB88: D72C0010 00017910
	v_xad_u32 v154, v164, v7, v154                             // 00000000FB90: D645009A 066A0FA4
	v_lshrrev_b32_e32 v164, 4, v10                             // 00000000FB98: 33481484
	v_mul_lo_u32 v18, 0x43, v18                                // 00000000FB9C: D72C0012 000224FF 00000043
	v_lshlrev_b32_e32 v17, 3, v17                              // 00000000FBA8: 30222283
	v_mul_lo_u32 v20, v20, 10                                  // 00000000FBAC: D72C0014 00011514
	v_xad_u32 v4, v170, v4, v154                               // 00000000FBB4: D6450004 066A09AA
	s_clause 0x6                                               // 00000000FBBC: BF850006
	global_load_b32 v154, v0, s[2:3] offset:12288 scale_offset // 00000000FBC0: EE050002 0001009A 00300000
	global_load_b32 v170, v0, s[2:3] offset:12416 scale_offset // 00000000FBCC: EE050002 000100AA 00308000
	global_load_b32 v171, v0, s[2:3] offset:12544 scale_offset // 00000000FBD8: EE050002 000100AB 00310000
	global_load_b32 v172, v0, s[2:3] offset:12672 scale_offset // 00000000FBE4: EE050002 000100AC 00318000
	global_load_b32 v173, v0, s[2:3] offset:12800 scale_offset // 00000000FBF0: EE050002 000100AD 00320000
	global_load_b32 v174, v0, s[2:3] offset:13056 scale_offset // 00000000FBFC: EE050002 000100AE 00330000
	global_load_b32 v175, v0, s[2:3] offset:13184 scale_offset // 00000000FC08: EE050002 000100AF 00338000
	v_mul_lo_u32 v25, 0x58, v25                                // 00000000FC14: D72C0019 000232FF 00000058
	v_lshl_add_u32 v19, v19, 3, v19                            // 00000000FC20: D6460013 044D0713
	s_clause 0x6                                               // 00000000FC28: BF850006
	global_load_b32 v176, v0, s[2:3] offset:13312 scale_offset // 00000000FC2C: EE050002 000100B0 00340000
	global_load_b32 v177, v0, s[2:3] offset:13440 scale_offset // 00000000FC38: EE050002 000100B1 00348000
	global_load_b32 v178, v0, s[2:3] offset:13568 scale_offset // 00000000FC44: EE050002 000100B2 00350000
	global_load_b32 v179, v0, s[2:3] offset:13696 scale_offset // 00000000FC50: EE050002 000100B3 00358000
	global_load_b32 v180, v0, s[2:3] offset:13952 scale_offset // 00000000FC5C: EE050002 000100B4 00368000
	global_load_b32 v181, v0, s[2:3] offset:14080 scale_offset // 00000000FC68: EE050002 000100B5 00370000
	global_load_b32 v182, v0, s[2:3] offset:14208 scale_offset // 00000000FC74: EE050002 000100B6 00378000
	v_xad_u32 v4, v164, v9, v4                                 // 00000000FC80: D6450004 041213A4
	v_dual_lshrrev_b32 v164, 1, v13 :: v_dual_lshrrev_b32 v183, 2, v15// 00000000FC88: CF555081 000D0082 B7000FA4
	v_lshrrev_b32_e32 v187, 3, v16                             // 00000000FC94: 33762083
	v_mul_lo_u32 v21, 0x4a, v21                                // 00000000FC98: D72C0015 00022AFF 0000004A
	s_delay_alu instid0(VALU_DEP_4)                            // 00000000FCA4: BF870004
	v_xad_u32 v4, v12, v11, v4                                 // 00000000FCA8: D6450004 0412170C
	v_mul_lo_u32 v22, 0x51, v22                                // 00000000FCB0: D72C0016 00022CFF 00000051
	v_mul_lo_u32 v23, v23, 12                                  // 00000000FCBC: D72C0017 00011917
	v_mul_lo_u32 v28, 0x66, v28                                // 00000000FCC4: D72C001C 000238FF 00000066
	v_mul_lo_u32 v24, v24, 13                                  // 00000000FCD0: D72C0018 00011B18
	v_xad_u32 v4, v164, v14, v4                                // 00000000FCD8: D6450004 04121DA4
	s_clause 0x3                                               // 00000000FCE0: BF850003
	global_load_b32 v164, v0, s[2:3] offset:14848 scale_offset // 00000000FCE4: EE050002 000100A4 003A0000
	global_load_b32 v184, v0, s[2:3] offset:14976 scale_offset // 00000000FCF0: EE050002 000100B8 003A8000
	global_load_b32 v185, v0, s[2:3] offset:15104 scale_offset // 00000000FCFC: EE050002 000100B9 003B0000
	global_load_b32 v186, v0, s[2:3] offset:15232 scale_offset // 00000000FD08: EE050002 000100BA 003B8000
	v_mul_lo_u32 v26, 0x5f, v26                                // 00000000FD14: D72C001A 000234FF 0000005F
	v_mul_lo_u32 v27, v27, 14                                  // 00000000FD20: D72C001B 00011D1B
	v_mul_lo_u32 v29, v29, 15                                  // 00000000FD28: D72C001D 00011F1D
	v_xad_u32 v4, v183, v17, v4                                // 00000000FD30: D6450004 041223B7
	v_dual_lshrrev_b32 v183, 4, v18 :: v_dual_lshrrev_b32 v197, 2, v25// 00000000FD38: CF555084 00120082 C50019B7
	v_mul_lo_u32 v30, 0x6d, v30                                // 00000000FD44: D72C001E 00023CFF 0000006D
	v_mul_lo_u32 v31, 0x74, v31                                // 00000000FD50: D72C001F 00023EFF 00000074
	s_delay_alu instid0(VALU_DEP_4)                            // 00000000FD5C: BF870004
	v_xad_u32 v4, v187, v19, v4                                // 00000000FD60: D6450004 041227BB
	s_clause 0x4                                               // 00000000FD68: BF850004
	global_load_b32 v187, v0, s[2:3] offset:15744 scale_offset // 00000000FD6C: EE050002 000100BB 003D8000
	global_load_b32 v188, v0, s[2:3] offset:15872 scale_offset // 00000000FD78: EE050002 000100BC 003E0000
	global_load_b32 v189, v0, s[2:3] offset:16000 scale_offset // 00000000FD84: EE050002 000100BD 003E8000
	global_load_b32 v190, v0, s[2:3] offset:16128 scale_offset // 00000000FD90: EE050002 000100BE 003F0000
	global_load_b32 v191, v0, s[2:3] offset:16256 scale_offset // 00000000FD9C: EE050002 000100BF 003F8000
	v_dual_lshlrev_b32 v32, 4, v32 :: v_dual_lshrrev_b32 v199, 3, v26// 00000000FDA8: CF455084 00200083 C7001A20
	v_mul_lo_u32 v33, 0x7b, v33                                // 00000000FDB4: D72C0021 000242FF 0000007B
	v_xad_u32 v4, v183, v20, v4                                // 00000000FDC0: D6450004 041229B7
	v_dual_lshrrev_b32 v183, 1, v22 :: v_dual_lshrrev_b32 v201, 4, v28// 00000000FDC8: CF555081 00160084 C9001CB7
	v_lshl_add_u32 v34, v34, 4, v34                            // 00000000FDD4: D6460022 04890922
	v_mul_lo_u32 v35, v35, 19                                  // 00000000FDDC: D72C0023 00012723
	s_delay_alu instid0(VALU_DEP_4)                            // 00000000FDE4: BF870004
	v_xad_u32 v3, v21, v3, v4                                  // 00000000FDE8: D6450003 04120715
	s_clause 0x5                                               // 00000000FDF0: BF850005
	global_load_b32 v4, v0, s[2:3] offset:16640 scale_offset   // 00000000FDF4: EE050002 00010004 00410000
	global_load_b32 v192, v0, s[2:3] offset:16768 scale_offset // 00000000FE00: EE050002 000100C0 00418000
	global_load_b32 v193, v0, s[2:3] offset:16896 scale_offset // 00000000FE0C: EE050002 000100C1 00420000
	global_load_b32 v194, v0, s[2:3] offset:17024 scale_offset // 00000000FE18: EE050002 000100C2 00428000
	global_load_b32 v195, v0, s[2:3] offset:17152 scale_offset // 00000000FE24: EE050002 000100C3 00430000
	global_load_b32 v196, v0, s[2:3] offset:17280 scale_offset // 00000000FE30: EE050002 000100C4 00438000
	v_lshrrev_b32_e32 v207, 1, v31                             // 00000000FE3C: 339E3E81
	v_mul_lo_u32 v36, 0x89, v36                                // 00000000FE40: D72C0024 000248FF 00000089
	v_lshrrev_b32_e32 v213, 3, v2                              // 00000000FE4C: 33AA0483
	v_xad_u32 v3, v183, v23, v3                                // 00000000FE50: D6450003 040E2FB7
	s_clause 0x1                                               // 00000000FE58: BF850001
	global_load_b32 v183, v0, s[2:3] offset:18432 scale_offset // 00000000FE5C: EE050002 000100B7 00480000
	global_load_b32 v198, v0, s[2:3] offset:19328 scale_offset // 00000000FE68: EE050002 000100C6 004B8000
	v_lshrrev_b32_e32 v208, 2, v33                             // 00000000FE74: 33A04282
	v_mul_lo_u32 v37, v37, 20                                  // 00000000FE78: D72C0025 00012925
	v_mul_lo_u32 v41, v41, 22                                  // 00000000FE80: D72C0029 00012D29
	v_xad_u32 v3, v197, v24, v3                                // 00000000FE88: D6450003 040E31C5
	s_clause 0x1                                               // 00000000FE90: BF850001
	global_load_b32 v197, v0, s[2:3] offset:20224 scale_offset // 00000000FE94: EE050002 000100C5 004F0000
	global_load_b32 v200, v0, s[2:3] offset:20352 scale_offset // 00000000FEA0: EE050002 000100C8 004F8000
	v_mul_lo_u32 v42, 0x9e, v42                                // 00000000FEAC: D72C002A 000254FF 0000009E
	v_mul_lo_u32 v43, v43, 23                                  // 00000000FEB8: D72C002B 00012F2B
	v_mul_lo_u32 v44, 0xa5, v44                                // 00000000FEC0: D72C002C 000258FF 000000A5
	v_xad_u32 v3, v199, v27, v3                                // 00000000FECC: D6450003 040E37C7
	s_clause 0x2                                               // 00000000FED4: BF850002
	global_load_b32 v199, v0, s[2:3] offset:21120 scale_offset // 00000000FED8: EE050002 000100C7 00528000
	global_load_b32 v202, v0, s[2:3] offset:21248 scale_offset // 00000000FEE4: EE050002 000100CA 00530000
	global_load_b32 v203, v0, s[2:3] offset:21376 scale_offset // 00000000FEF0: EE050002 000100CB 00538000
	v_mul_lo_u32 v45, v45, 24                                  // 00000000FEFC: D72C002D 0001312D
	v_mul_lo_u32 v46, 0xac, v46                                // 00000000FF04: D72C002E 00025CFF 000000AC
	v_mul_lo_u32 v47, v47, 26                                  // 00000000FF10: D72C002F 0001352F
	v_xad_u32 v3, v201, v29, v3                                // 00000000FF18: D6450003 040E3BC9
	s_clause 0x3                                               // 00000000FF20: BF850003
	global_load_b32 v201, v0, s[2:3] offset:22016 scale_offset // 00000000FF24: EE050002 000100C9 00560000
	global_load_b32 v204, v0, s[2:3] offset:22144 scale_offset // 00000000FF30: EE050002 000100CC 00568000
	global_load_b32 v205, v0, s[2:3] offset:22272 scale_offset // 00000000FF3C: EE050002 000100CD 00570000
	global_load_b32 v206, v0, s[2:3] offset:22400 scale_offset // 00000000FF48: EE050002 000100CE 00578000
	v_mul_lo_u32 v48, 0xba, v48                                // 00000000FF54: D72C0030 000260FF 000000BA
	v_mul_lo_u32 v49, 0xb3, v49                                // 00000000FF60: D72C0031 000262FF 000000B3
	v_mul_lo_u32 v50, v50, 27                                  // 00000000FF6C: D72C0032 00013732
	v_xad_u32 v3, v30, v32, v3                                 // 00000000FF74: D6450003 040E411E
	v_lshrrev_b32_e32 v225, 3, v44                             // 00000000FF7C: 33C25883
	v_mul_lo_u32 v51, 0xc1, v51                                // 00000000FF80: D72C0033 000266FF 000000C1
	v_mul_lo_u32 v52, v52, 28                                  // 00000000FF8C: D72C0034 00013934
	v_lshrrev_b32_e32 v229, 4, v46                             // 00000000FF94: 33CA5C84
	v_xad_u32 v3, v207, v34, v3                                // 00000000FF98: D6450003 040E45CF
	s_clause 0x4                                               // 00000000FFA0: BF850004
	global_load_b32 v207, v0, s[2:3] offset:22912 scale_offset // 00000000FFA4: EE050002 000100CF 00598000
	global_load_b32 v209, v0, s[2:3] offset:23040 scale_offset // 00000000FFB0: EE050002 000100D1 005A0000
	global_load_b32 v210, v0, s[2:3] offset:23168 scale_offset // 00000000FFBC: EE050002 000100D2 005A8000
	global_load_b32 v211, v0, s[2:3] offset:23296 scale_offset // 00000000FFC8: EE050002 000100D3 005B0000
	global_load_b32 v212, v0, s[2:3] offset:23424 scale_offset // 00000000FFD4: EE050002 000100D4 005B8000
	v_mul_lo_u32 v54, 0xc8, v54                                // 00000000FFE0: D72C0036 00026CFF 000000C8
	v_lshrrev_b32_e32 v232, 1, v48                             // 00000000FFEC: 33D06081
	v_mul_lo_u32 v53, v53, 29                                  // 00000000FFF0: D72C0035 00013B35
	v_xad_u32 v3, v208, v5, v3                                 // 00000000FFF8: D6450003 040E0BD0
	v_mul_lo_u32 v5, v38, 21                                   // 000000010000: D72C0005 00012B26
	v_mul_lo_u32 v38, 0x90, v39                                // 000000010008: D72C0026 00024EFF 00000090
	v_mul_lo_u32 v39, 0x97, v40                                // 000000010014: D72C0027 000250FF 00000097
	v_lshrrev_b32_e32 v40, 4, v36                              // 000000010020: 32504884
	v_xad_u32 v3, v213, v35, v3                                // 000000010024: D6450003 040E47D5
	s_clause 0x5                                               // 00000001002C: BF850005
	global_load_b32 v208, v0, s[2:3] offset:23808 scale_offset // 000000010030: EE050002 000100D0 005D0000
	global_load_b32 v213, v0, s[2:3] offset:23936 scale_offset // 00000001003C: EE050002 000100D5 005D8000
	global_load_b32 v214, v0, s[2:3] offset:24064 scale_offset // 000000010048: EE050002 000100D6 005E0000
	global_load_b32 v215, v0, s[2:3] offset:24192 scale_offset // 000000010054: EE050002 000100D7 005E8000
	global_load_b32 v216, v0, s[2:3] offset:24320 scale_offset // 000000010060: EE050002 000100D8 005F0000
	global_load_b32 v217, v0, s[2:3] offset:24448 scale_offset // 00000001006C: EE050002 000100D9 005F8000
	v_mul_lo_u32 v55, 0xcf, v55                                // 000000010078: D72C0037 00026EFF 000000CF
	v_lshrrev_b32_e32 v233, 2, v51                             // 000000010084: 33D26682
	v_mul_lo_u32 v56, v56, 30                                  // 000000010088: D72C0038 00013D38
	v_xad_u32 v3, v40, v37, v3                                 // 000000010090: D6450003 040E4B28
	v_lshrrev_b32_e32 v222, 2, v42                             // 000000010098: 33BC5482
	s_clause 0x1                                               // 00000001009C: BF850001
	global_load_b32 v40, v0, s[2:3] offset:25600 scale_offset  // 0000000100A0: EE050002 00010028 00640000
	global_load_b32 v218, v0, s[2:3] offset:26496 scale_offset // 0000000100AC: EE050002 000100DA 00678000
	v_dual_lshrrev_b32 v239, 3, v54 :: v_dual_lshrrev_b32 v219, 1, v39// 0000000100B8: CF555083 00360081 DB0027EF
	v_xad_u32 v3, v38, v5, v3                                  // 0000000100C4: D6450003 040E0B26
	s_clause 0x1                                               // 0000000100CC: BF850001
	global_load_b32 v220, v0, s[2:3] offset:27392 scale_offset // 0000000100D0: EE050002 000100DC 006B0000
	global_load_b32 v221, v0, s[2:3] offset:27520 scale_offset // 0000000100DC: EE050002 000100DD 006B8000
	v_mul_lo_u32 v57, v57, 31                                  // 0000000100E8: D72C0039 00013F39
	v_mul_lo_u32 v58, 0xd6, v58                                // 0000000100F0: D72C003A 000274FF 000000D6
	v_mul_lo_u32 v59, 0xdd, v59                                // 0000000100FC: D72C003B 000276FF 000000DD
	v_xad_u32 v3, v219, v41, v3                                // 000000010108: D6450003 040E53DB
	s_clause 0x2                                               // 000000010110: BF850002
	global_load_b32 v219, v0, s[2:3] offset:28288 scale_offset // 000000010114: EE050002 000100DB 006E8000
	global_load_b32 v223, v0, s[2:3] offset:28416 scale_offset // 000000010120: EE050002 000100DF 006F0000
	global_load_b32 v224, v0, s[2:3] offset:28544 scale_offset // 00000001012C: EE050002 000100E0 006F8000
	v_mul_lo_u32 v60, 0xe4, v60                                // 000000010138: D72C003C 000278FF 000000E4
	v_mul_lo_u32 v61, 0xeb, v61                                // 000000010144: D72C003D 00027AFF 000000EB
	v_mul_lo_u32 v63, v63, 34                                  // 000000010150: D72C003F 0001453F
	v_xad_u32 v3, v222, v43, v3                                // 000000010158: D6450003 040E57DE
	s_clause 0x3                                               // 000000010160: BF850003
	global_load_b32 v222, v0, s[2:3] offset:29184 scale_offset // 000000010164: EE050002 000100DE 00720000
	global_load_b32 v226, v0, s[2:3] offset:29312 scale_offset // 000000010170: EE050002 000100E2 00728000
	global_load_b32 v227, v0, s[2:3] offset:29440 scale_offset // 00000001017C: EE050002 000100E3 00730000
	global_load_b32 v228, v0, s[2:3] offset:29568 scale_offset // 000000010188: EE050002 000100E4 00738000
	v_mul_lo_u32 v64, 0xf2, v64                                // 000000010194: D72C0040 000280FF 000000F2
	v_lshl_add_u32 v62, v62, 5, v62                            // 0000000101A0: D646003E 04F90B3E
	v_mul_lo_u32 v65, v65, 35                                  // 0000000101A8: D72C0041 00014741
	v_xad_u32 v3, v225, v45, v3                                // 0000000101B0: D6450003 040E5BE1
	v_lshrrev_b32_e32 v245, 1, v59                             // 0000000101B8: 33EA7681
	v_mul_lo_u32 v66, v66, 36                                  // 0000000101BC: D72C0042 00014942
	v_dual_lshrrev_b32 v246, 2, v60 :: v_dual_lshrrev_b32 v249, 3, v61// 0000000101C4: CF555082 003C0083 F9003DF6
	s_delay_alu instid0(VALU_DEP_4)                            // 0000000101D0: BF870004
	v_xad_u32 v3, v229, v8, v3                                 // 0000000101D4: D6450003 040E11E5
	s_clause 0x4                                               // 0000000101DC: BF850004
	global_load_b32 v8, v0, s[2:3] offset:30080 scale_offset   // 0000000101E0: EE050002 00010008 00758000
	global_load_b32 v225, v0, s[2:3] offset:30208 scale_offset // 0000000101EC: EE050002 000100E1 00760000
	global_load_b32 v229, v0, s[2:3] offset:30336 scale_offset // 0000000101F8: EE050002 000100E5 00768000
	global_load_b32 v230, v0, s[2:3] offset:30464 scale_offset // 000000010204: EE050002 000100E6 00770000
	global_load_b32 v231, v0, s[2:3] offset:30592 scale_offset // 000000010210: EE050002 000100E7 00778000
	v_mul_lo_u32 v67, 0xf9, v67                                // 00000001021C: D72C0043 000286FF 000000F9
	v_mul_lo_u32 v68, v68, 37                                  // 000000010228: D72C0044 00014B44
	v_mul_lo_u32 v71, 0x107, v71                               // 000000010230: D72C0047 00028EFF 00000107
	v_xad_u32 v3, v49, v47, v3                                 // 00000001023C: D6450003 040E5F31
	s_wait_loadcnt 0x3e                                        // 000000010244: BFC0003E
	v_mul_lo_u32 v119, 0x14d, v119                             // 000000010248: D72C0077 0002EEFF 0000014D
	v_lshlrev_b32_e32 v69, 8, v69                              // 000000010254: 308A8A88
	v_mul_lo_u32 v70, v70, 38                                  // 000000010258: D72C0046 00014D46
	v_mul_lo_u32 v72, 0x10e, v72                               // 000000010260: D72C0048 000290FF 0000010E
	v_xad_u32 v3, v232, v50, v3                                // 00000001026C: D6450003 040E65E8
	s_clause 0x5                                               // 000000010274: BF850005
	global_load_b32 v232, v0, s[2:3] offset:30976 scale_offset // 000000010278: EE050002 000100E8 00790000
	global_load_b32 v234, v0, s[2:3] offset:31104 scale_offset // 000000010284: EE050002 000100EA 00798000
	global_load_b32 v235, v0, s[2:3] offset:31232 scale_offset // 000000010290: EE050002 000100EB 007A0000
	global_load_b32 v236, v0, s[2:3] offset:31360 scale_offset // 00000001029C: EE050002 000100EC 007A8000
	global_load_b32 v237, v0, s[2:3] offset:31488 scale_offset // 0000000102A8: EE050002 000100ED 007B0000
	global_load_b32 v238, v0, s[2:3] offset:31616 scale_offset // 0000000102B4: EE050002 000100EE 007B8000
	v_mul_lo_u32 v78, 0x115, v78                               // 0000000102C0: D72C004E 00029CFF 00000115
	v_mul_lo_u32 v85, v85, 40                                  // 0000000102CC: D72C0055 00015155
	v_mul_lo_u32 v87, 0x123, v87                               // 0000000102D4: D72C0057 0002AEFF 00000123
	v_xad_u32 v3, v233, v52, v3                                // 0000000102E0: D6450003 040E69E9
	v_lshrrev_b32_e32 v233, 4, v55                             // 0000000102E8: 33D26E84
	s_set_vgpr_msb 64                                          // 0000000102EC: BF860040
	v_lshrrev_b32_e32 v5 /*v261*/, 2, v71                      // 0000000102F0: 320A8E82
	s_set_vgpr_msb 0                                           // 0000000102F4: BF860000
	v_mul_lo_u32 v73, v73, 41                                  // 0000000102F8: D72C0049 00015349
	v_mul_lo_u32 v86, 0x11c, v86                               // 000000010300: D72C0056 0002ACFF 0000011C
	v_xad_u32 v3, v239, v53, v3                                // 00000001030C: D6450003 040E6BEF
	s_clause 0x3                                               // 000000010314: BF850003
	global_load_b32 v239, v0, s[2:3] offset:32768 scale_offset // 000000010318: EE050002 000100EF 00800000
	global_load_b32 v240, v0, s[2:3] offset:33664 scale_offset // 000000010324: EE050002 000100F0 00838000
	global_load_b32 v241, v0, s[2:3] offset:34560 scale_offset // 000000010330: EE050002 000100F1 00870000
	global_load_b32 v242, v0, s[2:3] offset:34688 scale_offset // 00000001033C: EE050002 000100F2 00878000
	s_set_vgpr_msb 64                                          // 000000010348: BF860040
	v_lshrrev_b32_e32 v7 /*v263*/, 3, v72                      // 00000001034C: 320E9083
	s_set_vgpr_msb 0                                           // 000000010350: BF860000
	v_mul_lo_u32 v74, v74, 42                                  // 000000010354: D72C004A 0001554A
	v_mul_lo_u32 v94, 0x12a, v94                               // 00000001035C: D72C005E 0002BCFF 0000012A
	v_xad_u32 v3, v233, v56, v3                                // 000000010368: D6450003 040E71E9
	s_clause 0x2                                               // 000000010370: BF850002
	global_load_b32 v233, v0, s[2:3] offset:35456 scale_offset // 000000010374: EE050002 000100E9 008A8000
	global_load_b32 v243, v0, s[2:3] offset:35584 scale_offset // 000000010380: EE050002 000100F3 008B0000
	global_load_b32 v244, v0, s[2:3] offset:35712 scale_offset // 00000001038C: EE050002 000100F4 008B8000
	v_mul_lo_u32 v75, v75, 43                                  // 000000010398: D72C004B 0001574B
	v_mul_lo_u32 v95, 0x131, v95                               // 0000000103A0: D72C005F 0002BEFF 00000131
	v_mul_lo_u32 v102, 0x138, v102                             // 0000000103AC: D72C0066 0002CCFF 00000138
	v_xad_u32 v3, v58, v57, v3                                 // 0000000103B8: D6450003 040E733A
	v_mul_lo_u32 v76, v76, 44                                  // 0000000103C0: D72C004C 0001594C
	v_mul_lo_u32 v77, v77, 45                                  // 0000000103C8: D72C004D 00015B4D
	v_mul_lo_u32 v117, 0x13f, v117                             // 0000000103D0: D72C0075 0002EAFF 0000013F
	v_mul_lo_u32 v118, 0x146, v118                             // 0000000103DC: D72C0076 0002ECFF 00000146
	v_xad_u32 v3, v245, v10, v3                                // 0000000103E8: D6450003 040E15F5
	s_clause 0x3                                               // 0000000103F0: BF850003
	global_load_b32 v10, v0, s[2:3] offset:36352 scale_offset  // 0000000103F4: EE050002 0001000A 008E0000
	global_load_b32 v245, v0, s[2:3] offset:36480 scale_offset // 000000010400: EE050002 000100F5 008E8000
	global_load_b32 v247, v0, s[2:3] offset:36608 scale_offset // 00000001040C: EE050002 000100F7 008F0000
	global_load_b32 v248, v0, s[2:3] offset:36736 scale_offset // 000000010418: EE050002 000100F8 008F8000
	s_set_vgpr_msb 64                                          // 000000010424: BF860040
	v_lshrrev_b32_e32 v12 /*v268*/, 2, v94                     // 000000010428: 3218BC82
	s_set_vgpr_msb 0                                           // 00000001042C: BF860000
	v_mul_lo_u32 v115, v115, 47                                // 000000010430: D72C0073 00015F73
	s_set_vgpr_msb 64                                          // 000000010438: BF860040
	v_lshrrev_b32_e32 v13 /*v269*/, 3, v95                     // 00000001043C: 321ABE83
	s_set_vgpr_msb 0                                           // 000000010440: BF860000
	v_xad_u32 v3, v246, v62, v3                                // 000000010444: D6450003 040E7DF6
	v_lshrrev_b32_e32 v246, 4, v64                             // 00000001044C: 33EC8084
	s_set_vgpr_msb 64                                          // 000000010450: BF860040
	v_lshrrev_b32_e32 v18 /*v274*/, 4, v102                    // 000000010454: 3224CC84
	s_set_vgpr_msb 0                                           // 000000010458: BF860000
	v_mul_lo_u32 v116, v116, 48                                // 00000001045C: D72C0074 00016174
	v_mul_lo_u32 v120, v120, 49                                // 000000010464: D72C0078 00016378
	v_xad_u32 v3, v249, v63, v3                                // 00000001046C: D6450003 040E7FF9
	s_clause 0xc                                               // 000000010474: BF85000C
	global_load_b32 v249, v0, s[2:3] offset:37248 scale_offset // 000000010478: EE050002 000100F9 00918000
	global_load_b32 v250, v0, s[2:3] offset:37376 scale_offset // 000000010484: EE050002 000100FA 00920000
	global_load_b32 v251, v0, s[2:3] offset:37504 scale_offset // 000000010490: EE050002 000100FB 00928000
	global_load_b32 v252, v0, s[2:3] offset:37632 scale_offset // 00000001049C: EE050002 000100FC 00930000
	global_load_b32 v253, v0, s[2:3] offset:37760 scale_offset // 0000000104A8: EE050002 000100FD 00938000
	global_load_b32 v254, v0, s[2:3] offset:38144 scale_offset // 0000000104B4: EE050002 000100FE 00950000
	global_load_b32 v255, v0, s[2:3] offset:38272 scale_offset // 0000000104C0: EE050002 000100FF 00958000
	s_set_vgpr_msb 64                                          // 0000000104CC: BF860040
	global_load_b32 v0 /*v256*/, v0, s[2:3] offset:38400 scale_offset// 0000000104D0: EE050002 00010000 00960000
	global_load_b32 v1 /*v257*/, v0, s[2:3] offset:38528 scale_offset// 0000000104DC: EE050002 00010001 00968000
	global_load_b32 v2 /*v258*/, v0, s[2:3] offset:38656 scale_offset// 0000000104E8: EE050002 00010002 00970000
	global_load_b32 v3 /*v259*/, v0, s[2:3] offset:38784 scale_offset// 0000000104F4: EE050002 00010003 00978000
	global_load_b32 v4 /*v260*/, v0, s[2:3] offset:39936 scale_offset// 000000010500: EE050002 00010004 009C0000
	v_lshrrev_b32_e32 v22 /*v278*/, 1, v118                    // 00000001050C: 322CEC81
	s_set_vgpr_msb 0                                           // 000000010510: BF860000
	v_mul_lo_u32 v121, v121, 50                                // 000000010514: D72C0079 00016579
	v_xad_u32 v3, v246, v65, v3                                // 00000001051C: D6450003 040E83F6
	v_lshrrev_b32_e32 v246, 1, v69                             // 000000010524: 33EC8A81
	v_mul_lo_u32 v122, v122, 51                                // 000000010528: D72C007A 0001677A
	v_mul_lo_u32 v151, 0x170, v151                             // 000000010530: D72C0097 00032EFF 00000170
	v_mul_lo_u32 v123, v123, 52                                // 00000001053C: D72C007B 0001697B
	v_xad_u32 v3, v67, v66, v3                                 // 000000010544: D6450003 040E8543
	v_mul_lo_u32 v152, 0x177, v152                             // 00000001054C: D72C0098 000330FF 00000177
	v_mul_lo_u32 v124, v124, 54                                // 000000010558: D72C007C 00016D7C
	v_mul_lo_u32 v153, 0x17e, v153                             // 000000010560: D72C0099 000332FF 0000017E
	v_mul_lo_u32 v125, v125, 55                                // 00000001056C: D72C007D 00016F7D
	v_xad_u32 v3, v246, v68, v3                                // 000000010574: D6450003 040E89F6
	s_clause 0x2                                               // 00000001057C: BF850002
	global_load_b32 v246, v0, s[2:3] offset:40832 scale_offset // 000000010580: EE050002 000100F6 009F8000
	s_set_vgpr_msb 64                                          // 00000001058C: BF860040
	global_load_b32 v6 /*v262*/, v0, s[2:3] offset:41728 scale_offset// 000000010590: EE050002 00010006 00A30000
	s_set_vgpr_msb 0                                           // 00000001059C: BF860000
	v_mul_lo_u32 v127, v127, 57                                // 0000000105A0: D72C007F 0001737F
	v_dual_lshrrev_b32 v35, 2, v35 :: v_dual_lshrrev_b32 v62, 4, v62// 0000000105A8: CF555082 00230084 3E003E23
	s_set_vgpr_msb 1                                           // 0000000105B4: BF860001
	v_xad_u32 v3, v5 /*v261*/, v70, v3                         // 0000000105B8: D6450003 040E8D05
	s_set_vgpr_msb 64                                          // 0000000105C0: BF860040
	v_dual_lshrrev_b32 v5 /*v261*/, 4, v78 :: v_dual_lshrrev_b32 v8 /*v264*/, 1, v87// 0000000105C4: CF555084 004E0081 08005705
	v_lshrrev_b32_e32 v31 /*v287*/, 2, v151                    // 0000000105D0: 323F2E82
	s_set_vgpr_msb 1                                           // 0000000105D4: BF860001
	v_lshrrev_b32_e32 v47, 3, v47                              // 0000000105D8: 325E5E83
	v_xad_u32 v3, v7 /*v263*/, v12, v3                         // 0000000105DC: D6450003 040E1907
	s_set_vgpr_msb 0                                           // 0000000105E4: BF860000
	s_clause 0x2                                               // 0000000105E8: BF850002
	global_load_b32 v12, v0, s[2:3] offset:41856 scale_offset  // 0000000105EC: EE050002 0001000C 00A38000
	s_set_vgpr_msb 64                                          // 0000000105F8: BF860040
	global_load_b32 v7 /*v263*/, v0, s[2:3] offset:42624 scale_offset// 0000000105FC: EE050002 00010007 00A68000
	s_set_vgpr_msb 1                                           // 000000010608: BF860001
	v_mul_lo_u32 v79, 0x52, v79                                // 00000001060C: D72C004F 00029EFF 00000052
	v_mul_lo_u32 v142, 0x48, v142                              // 000000010618: D72C008E 00031CFF 00000048
	v_mul_lo_u32 v88, 0x8a, v88                                // 000000010624: D72C0058 0002B0FF 0000008A
	v_xad_u32 v3, v5 /*v261*/, v85, v3                         // 000000010630: D6450003 040EAB05
	s_set_vgpr_msb 64                                          // 000000010638: BF860040
	s_clause 0x3                                               // 00000001063C: BF850003
	global_load_b32 v5 /*v261*/, v0, s[2:3] offset:43520 scale_offset// 000000010640: EE050002 00010005 00AA0000
	global_load_b32 v9 /*v265*/, v0, s[2:3] offset:42752 scale_offset// 00000001064C: EE050002 00010009 00A70000
	global_load_b32 v10 /*v266*/, v0, s[2:3] offset:42880 scale_offset// 000000010658: EE050002 0001000A 00A78000
	global_load_b32 v11 /*v267*/, v0, s[2:3] offset:44416 scale_offset// 000000010664: EE050002 0001000B 00AD8000
	s_set_vgpr_msb 0                                           // 000000010670: BF860000
	v_mul_lo_u32 v160, 0x4d, v160                              // 000000010674: D72C00A0 000340FF 0000004D
	v_mul_lo_u32 v161, 0x4e, v161                              // 000000010680: D72C00A1 000342FF 0000004E
	v_xad_u32 v3, v86, v73, v3                                 // 00000001068C: D6450003 040E9356
	v_mul_lo_u32 v162, 0x4f, v162                              // 000000010694: D72C00A2 000344FF 0000004F
	v_mul_lo_u32 v163, 0x50, v163                              // 0000000106A0: D72C00A3 000346FF 00000050
	v_mul_lo_u32 v96, 0xc2, v96                                // 0000000106AC: D72C0060 0002C0FF 000000C2
	v_mul_lo_u32 v80, 0x53, v80                                // 0000000106B8: D72C0050 0002A0FF 00000053
	s_set_vgpr_msb 1                                           // 0000000106C4: BF860001
	v_xad_u32 v3, v8 /*v264*/, v74, v3                         // 0000000106C8: D6450003 040E9508
	s_set_vgpr_msb 64                                          // 0000000106D0: BF860040
	global_load_b32 v8 /*v264*/, v0, s[2:3] offset:45312 scale_offset// 0000000106D4: EE050002 00010008 00B10000
	s_set_vgpr_msb 1                                           // 0000000106E0: BF860001
	v_mul_lo_u32 v81, 0x54, v81                                // 0000000106E4: D72C0051 0002A2FF 00000054
	v_mul_lo_u32 v82, 0x55, v82                                // 0000000106F0: D72C0052 0002A4FF 00000055
	v_mul_lo_u32 v83, 0x56, v83                                // 0000000106FC: D72C0053 0002A6FF 00000056
	v_xad_u32 v3, v12 /*v268*/, v75, v3                        // 000000010708: D6450003 040E970C
	s_set_vgpr_msb 64                                          // 000000010710: BF860040
	s_clause 0x4                                               // 000000010714: BF850004
	global_load_b32 v12 /*v268*/, v0, s[2:3] offset:43648 scale_offset// 000000010718: EE050002 0001000C 00AA8000
	global_load_b32 v14 /*v270*/, v0, s[2:3] offset:43776 scale_offset// 000000010724: EE050002 0001000E 00AB0000
	global_load_b32 v15 /*v271*/, v0, s[2:3] offset:43904 scale_offset// 000000010730: EE050002 0001000F 00AB8000
	global_load_b32 v16 /*v272*/, v0, s[2:3] offset:47104 scale_offset// 00000001073C: EE050002 00010010 00B80000
	global_load_b32 v17 /*v273*/, v0, s[2:3] offset:48000 scale_offset// 000000010748: EE050002 00010011 00BB8000
	s_set_vgpr_msb 1                                           // 000000010754: BF860001
	v_mul_lo_u32 v84, 0x57, v84                                // 000000010758: D72C0054 0002A8FF 00000057
	v_mul_lo_u32 v103, 0xfa, v103                              // 000000010764: D72C0067 0002CEFF 000000FA
	v_mul_lo_u32 v109, 0x132, v109                             // 000000010770: D72C006D 0002DAFF 00000132
	v_xad_u32 v3, v13 /*v269*/, v76, v3                        // 00000001077C: D6450003 040E990D
	v_mul_lo_u32 v145, 0x16a, v145                             // 000000010784: D72C0091 000322FF 0000016A
	v_mul_lo_u32 v146, 0x16b, v146                             // 000000010790: D72C0092 000324FF 0000016B
	v_dual_lshrrev_b32 v37, 2, v37 :: v_dual_lshrrev_b32 v50, 3, v50// 00000001079C: CF555082 00250083 32003225
	s_delay_alu instid0(VALU_DEP_4)                            // 0000000107A8: BF870004
	v_xad_u32 v3, v18 /*v274*/, v77, v3                        // 0000000107AC: D6450003 040E9B12
	s_set_vgpr_msb 64                                          // 0000000107B4: BF860040
	s_clause 0x4                                               // 0000000107B8: BF850004
	global_load_b32 v13 /*v269*/, v0, s[2:3] offset:44544 scale_offset// 0000000107BC: EE050002 0001000D 00AE0000
	global_load_b32 v18 /*v274*/, v0, s[2:3] offset:44672 scale_offset// 0000000107C8: EE050002 00010012 00AE8000
	global_load_b32 v19 /*v275*/, v0, s[2:3] offset:44800 scale_offset// 0000000107D4: EE050002 00010013 00AF0000
	global_load_b32 v20 /*v276*/, v0, s[2:3] offset:44928 scale_offset// 0000000107E0: EE050002 00010014 00AF8000
	global_load_b32 v21 /*v277*/, v0, s[2:3] offset:48896 scale_offset// 0000000107EC: EE050002 00010015 00BF0000
	s_set_vgpr_msb 0                                           // 0000000107F8: BF860000
	v_lshrrev_b32_e32 v63, 4, v63                              // 0000000107FC: 327E7E84
	v_mul_lo_u32 v89, 0x8b, v89                                // 000000010800: D72C0059 0002B2FF 0000008B
	v_mul_lo_u32 v97, 0xc3, v97                                // 00000001080C: D72C0061 0002C2FF 000000C3
	v_xad_u32 v3, v117, v13, v3                                // 000000010818: D6450003 040E1B75
	v_mul_lo_u32 v13, 0x154, v134                              // 000000010820: D72C000D 00030CFF 00000154
	v_mul_lo_u32 v134, 0x15b, v135                             // 00000001082C: D72C0086 00030EFF 0000015B
	v_lshrrev_b32_e32 v135, 2, v119                            // 000000010838: 330EEE82
	s_set_vgpr_msb 64                                          // 00000001083C: BF860040
	v_lshrrev_b32_e32 v50 /*v306*/, 1, v145                    // 000000010840: 32652281
	s_set_vgpr_msb 1                                           // 000000010844: BF860001
	v_xad_u32 v3, v22 /*v278*/, v115, v3                       // 000000010848: D6450003 040EE716
	s_set_vgpr_msb 64                                          // 000000010850: BF860040
	s_clause 0x4                                               // 000000010854: BF850004
	global_load_b32 v22 /*v278*/, v0, s[2:3] offset:45440 scale_offset// 000000010858: EE050002 00010016 00B18000
	global_load_b32 v23 /*v279*/, v0, s[2:3] offset:45568 scale_offset// 000000010864: EE050002 00010017 00B20000
	global_load_b32 v24 /*v280*/, v0, s[2:3] offset:45696 scale_offset// 000000010870: EE050002 00010018 00B28000
	global_load_b32 v25 /*v281*/, v0, s[2:3] offset:45824 scale_offset// 00000001087C: EE050002 00010019 00B30000
	global_load_b32 v26 /*v282*/, v0, s[2:3] offset:45952 scale_offset// 000000010888: EE050002 0001001A 00B38000
	s_set_vgpr_msb 0                                           // 000000010894: BF860000
	v_mul_lo_u32 v90, 0x8c, v90                                // 000000010898: D72C005A 0002B4FF 0000008C
	v_mul_lo_u32 v92, 0x8e, v92                                // 0000000108A4: D72C005C 0002B8FF 0000008E
	v_mul_lo_u32 v93, 0x8f, v93                                // 0000000108B0: D72C005D 0002BAFF 0000008F
	v_xad_u32 v3, v135, v116, v3                               // 0000000108BC: D6450003 040EE987
	v_mul_lo_u32 v135, 0x162, v143                             // 0000000108C4: D72C0087 00031EFF 00000162
	s_set_vgpr_msb 64                                          // 0000000108D0: BF860040
	v_lshrrev_b32_e32 v27 /*v283*/, 3, v13                     // 0000000108D4: 32361A83
	s_set_vgpr_msb 1                                           // 0000000108D8: BF860001
	v_mul_lo_u32 v143, 0x169, v144                             // 0000000108DC: D72C008F 000320FF 00000169
	v_lshrrev_b32_e32 v144, 4, v134                            // 0000000108E8: 33210C84
	v_mul_lo_u32 v104, 0xfb, v104                              // 0000000108EC: D72C0068 0002D0FF 000000FB
	v_mul_lo_u32 v110, 0x133, v110                             // 0000000108F8: D72C006E 0002DCFF 00000133
	v_xad_u32 v3, v27 /*v283*/, v120, v3                       // 000000010904: D6450003 040EF11B
	s_set_vgpr_msb 64                                          // 00000001090C: BF860040
	global_load_b32 v27 /*v283*/, v0, s[2:3] offset:14336 scale_offset// 000000010910: EE050002 0001001B 00380000
	s_set_vgpr_msb 0                                           // 00000001091C: BF860000
	v_dual_lshrrev_b32 v27, 1, v27 :: v_dual_lshrrev_b32 v5, 2, v5// 000000010920: CF555081 001B0082 0500051B
	v_dual_lshrrev_b32 v52, 3, v52 :: v_dual_lshrrev_b32 v65, 4, v65// 00000001092C: CF555083 00340084 41004134
	v_xad_u32 v3, v144, v121, v3                               // 000000010938: D6450003 040EF390
	s_set_vgpr_msb 64                                          // 000000010940: BF860040
	v_lshrrev_b32_e32 v29 /*v285*/, 1, v143                    // 000000010944: 323B1E81
	s_set_vgpr_msb 0                                           // 000000010948: BF860000
	s_clause 0x3                                               // 00000001094C: BF850003
	global_load_b32 v144, v0, s[2:3] offset:14464 scale_offset // 000000010950: EE050002 00010090 00388000
	s_set_vgpr_msb 64                                          // 00000001095C: BF860040
	global_load_b32 v28 /*v284*/, v0, s[2:3] offset:14592 scale_offset// 000000010960: EE050002 0001001C 00390000
	global_load_b32 v30 /*v286*/, v0, s[2:3] offset:49024 scale_offset// 00000001096C: EE050002 0001001E 00BF8000
	s_set_vgpr_msb 0                                           // 000000010978: BF860000
	v_mul_lo_u32 v111, 0x134, v111                             // 00000001097C: D72C006F 0002DEFF 00000134
	v_xad_u32 v3, v135, v122, v3                               // 000000010988: D6450003 040EF587
	v_mul_lo_u32 v147, 0x16c, v147                             // 000000010990: D72C0093 000326FF 0000016C
	v_dual_lshrrev_b32 v23, 1, v23 :: v_dual_lshrrev_b32 v24, 1, v24// 00000001099C: CF555081 00170081 18001817
	s_set_vgpr_msb 64                                          // 0000000109A8: BF860040
	v_lshrrev_b32_e32 v46 /*v302*/, 3, v109                    // 0000000109AC: 325CDA83
	s_set_vgpr_msb 1                                           // 0000000109B0: BF860001
	v_xad_u32 v3, v29 /*v285*/, v123, v3                       // 0000000109B4: D6450003 040EF71D
	s_set_vgpr_msb 64                                          // 0000000109BC: BF860040
	v_lshrrev_b32_e32 v29 /*v285*/, 3, v152                    // 0000000109C0: 323B3083
	s_set_vgpr_msb 1                                           // 0000000109C4: BF860001
	v_dual_lshrrev_b32 v6, 4, v6 :: v_dual_lshrrev_b32 v7, 4, v7// 0000000109C8: CF555084 00060084 07000706
	v_xad_u32 v3, v31 /*v287*/, v15, v3                        // 0000000109D4: D6450003 040E1F1F
	s_set_vgpr_msb 0                                           // 0000000109DC: BF860000
	v_mul_lo_u32 v15, v126, 56                                 // 0000000109E0: D72C000F 0001717E
	v_lshrrev_b32_e32 v126, 4, v153                            // 0000000109E8: 32FD3284
	s_set_vgpr_msb 64                                          // 0000000109EC: BF860040
	v_lshrrev_b32_e32 v31 /*v287*/, 2, v96                     // 0000000109F0: 323EC082
	s_set_vgpr_msb 1                                           // 0000000109F4: BF860001
	v_xad_u32 v3, v29 /*v285*/, v124, v3                       // 0000000109F8: D6450003 040EF91D
	s_set_vgpr_msb 0                                           // 000000010A00: BF860000
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 000000010A04: BF8701B1
	v_xad_u32 v3, v126, v125, v3                               // 000000010A08: D6450003 040EFB7E
	v_mul_lo_u32 v126, v128, 58                                // 000000010A10: D72C007E 00017580
	v_mul_lo_u32 v128, v130, 61                                // 000000010A18: D72C0080 00017B82
	v_xad_u32 v3, v9, v15, v3                                  // 000000010A20: D6450003 040E1F09
	v_mul_lo_u32 v9, v129, 59                                  // 000000010A28: D72C0009 00017781
	v_mul_lo_u32 v129, 0x4b, v158                              // 000000010A30: D72C0081 00033CFF 0000004B
	v_lshrrev_b32_e32 v15, 2, v15                              // 000000010A3C: 321E1E82
	s_delay_alu instid0(VALU_DEP_4)                            // 000000010A40: BF870004
	v_xad_u32 v3, v23, v127, v3                                // 000000010A44: D6450003 040EFF17
	global_load_b32 v23, v0, s[2:3] offset:15360 scale_offset  // 000000010A4C: EE050002 00010017 003C0000
	v_xad_u32 v3, v35, v126, v3                                // 000000010A58: D6450003 040EFD23
	global_load_b32 v35, v0, s[2:3] offset:15488 scale_offset  // 000000010A60: EE050002 00010023 003C8000
	v_xad_u32 v3, v47, v9, v3                                  // 000000010A6C: D6450003 040E132F
	v_mul_lo_u32 v47, v131, 62                                 // 000000010A74: D72C002F 00017D83
	v_dual_lshrrev_b32 v131, 1, v79 :: v_dual_lshrrev_b32 v9, 2, v9// 000000010A7C: CF555081 004F0082 09000983
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_3) | instid1(VALU_DEP_4)// 000000010A88: BF870243
	v_xad_u32 v3, v62, v16, v3                                 // 000000010A8C: D6450003 040E213E
	v_mul_lo_u32 v16, v132, 63                                 // 000000010A94: D72C0010 00017F84
	v_dual_lshrrev_b32 v62, 1, v115 :: v_dual_lshrrev_b32 v115, 2, v124// 000000010A9C: CF555081 00730082 73007C3E
	v_lshl_add_u32 v124, v136, 6, v136                         // 000000010AA8: D646007C 06210D88
	v_xad_u32 v3, v85, v128, v3                                // 000000010AB0: D6450003 040F0155
	v_lshrrev_b32_e32 v128, 3, v128                            // 000000010AB8: 33010083
	v_mul_lo_u32 v85, 0x44, v138                               // 000000010ABC: D72C0055 000314FF 00000044
	v_mul_lo_u32 v138, 0x46, v140                              // 000000010AC8: D72C008A 000318FF 00000046
	global_load_b32 v132, v0, s[2:3] offset:16384 scale_offset // 000000010AD4: EE050002 00010084 00400000
	v_xad_u32 v3, v62, v47, v3                                 // 000000010AE0: D6450003 040E5F3E
	v_lshlrev_b32_e32 v62, 6, v133                             // 000000010AE8: 307D0A86
	v_mul_lo_u32 v133, 0x45, v139                              // 000000010AEC: D72C0085 000316FF 00000045
	v_lshrrev_b32_e32 v47, 3, v47                              // 000000010AF8: 325E5E83
	s_delay_alu instid0(VALU_DEP_4) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 000000010AFC: BF8701B4
	v_xad_u32 v3, v115, v16, v3                                // 000000010B00: D6450003 040E2173
	v_mul_lo_u32 v115, 0x42, v137                              // 000000010B08: D72C0073 000312FF 00000042
	v_lshrrev_b32_e32 v16, 3, v16                              // 000000010B14: 32202083
	v_xad_u32 v3, v128, v62, v3                                // 000000010B18: D6450003 040E7D80
	v_mul_lo_u32 v128, 0x59, v155                              // 000000010B20: D72C0080 000336FF 00000059
	v_lshrrev_b32_e32 v130, 4, v85                             // 000000010B2C: 3304AA84
	v_mul_lo_u32 v155, 0x49, v157                              // 000000010B30: D72C009B 00033AFF 00000049
	v_mul_lo_u32 v156, 0x5a, v156                              // 000000010B3C: D72C009C 000338FF 0000005A
	v_mul_lo_u32 v165, 0x5b, v165                              // 000000010B48: D72C00A5 00034AFF 0000005B
	v_mul_lo_u32 v166, 0x5c, v166                              // 000000010B54: D72C00A6 00034CFF 0000005C
	v_mul_lo_u32 v167, 0x5d, v167                              // 000000010B60: D72C00A7 00034EFF 0000005D
	v_mul_lo_u32 v168, 0x5e, v168                              // 000000010B6C: D72C00A8 000350FF 0000005E
	v_lshrrev_b32_e32 v137, 2, v128                            // 000000010B78: 33130082
	v_xad_u32 v3, v130, v124, v3                               // 000000010B7C: D6450003 040EF982
	v_mul_lo_u32 v130, 0x60, v169                              // 000000010B84: D72C0082 000352FF 00000060
	s_wait_loadcnt 0x3e                                        // 000000010B90: BFC0003E
	v_mul_lo_u32 v136, 0x67, v174                              // 000000010B94: D72C0088 00035CFF 00000067
	v_mul_lo_u32 v171, 0x63, v171                              // 000000010BA0: D72C00AB 000356FF 00000063
	v_mul_lo_u32 v172, 0x64, v172                              // 000000010BAC: D72C00AC 000358FF 00000064
	v_xad_u32 v3, v129, v115, v3                               // 000000010BB8: D6450003 040EE781
	v_mul_lo_u32 v173, 0x65, v173                              // 000000010BC0: D72C00AD 00035AFF 00000065
	v_mul_lo_u32 v175, 0x68, v175                              // 000000010BCC: D72C00AF 00035EFF 00000068
	v_mul_lo_u32 v178, 0x6b, v178                              // 000000010BD8: D72C00B2 000364FF 0000006B
	v_mul_lo_u32 v179, 0x6c, v179                              // 000000010BE4: D72C00B3 000366FF 0000006C
	v_xad_u32 v3, v131, v18, v3                                // 000000010BF0: D6450003 040E2583
	s_clause 0x1                                               // 000000010BF8: BF850001
	global_load_b32 v18, v0, s[2:3] offset:18560 scale_offset  // 000000010BFC: EE050002 00010012 00488000
	global_load_b32 v131, v0, s[2:3] offset:19456 scale_offset // 000000010C08: EE050002 00010083 004C0000
	v_lshrrev_b32_e32 v139, 3, v130                            // 000000010C14: 33170483
	v_mul_lo_u32 v181, 0x6f, v181                              // 000000010C18: D72C00B5 00036AFF 0000006F
	v_xad_u32 v3, v137, v85, v3                                // 000000010C24: D6450003 040EAB89
	v_mul_lo_u32 v85, 0x47, v141                               // 000000010C2C: D72C0055 00031AFF 00000047
	v_mul_lo_u32 v137, 0x6e, v180                              // 000000010C38: D72C0089 000368FF 0000006E
	v_mul_lo_u32 v140, 0x75, v164                              // 000000010C44: D72C008C 000348FF 00000075
	v_lshrrev_b32_e32 v141, 4, v136                            // 000000010C50: 331B1084
	v_xad_u32 v3, v139, v133, v3                               // 000000010C54: D6450003 040F0B8B
	v_mul_lo_u32 v139, 0x7c, v187                              // 000000010C5C: D72C008B 000376FF 0000007C
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000010C68: BF870122
	v_xad_u32 v3, v141, v138, v3                               // 000000010C6C: D6450003 040F158D
	v_lshrrev_b32_e32 v141, 1, v140                            // 000000010C74: 331B1881
	v_xad_u32 v3, v137, v85, v3                                // 000000010C78: D6450003 040EAB89
	v_mul_lo_u32 v4, 0x83, v4                                  // 000000010C80: D72C0004 000208FF 00000083
	v_lshrrev_b32_e32 v157, 2, v139                            // 000000010C8C: 333B1682
	s_delay_alu instid0(VALU_DEP_3)                            // 000000010C90: BF870003
	v_xad_u32 v3, v141, v142, v3                               // 000000010C94: D6450003 040F1D8D
	s_clause 0x4                                               // 000000010C9C: BF850004
	global_load_b32 v141, v0, s[2:3] offset:18688 scale_offset // 000000010CA0: EE050002 0001008D 00490000
	global_load_b32 v158, v0, s[2:3] offset:18816 scale_offset // 000000010CAC: EE050002 0001009E 00498000
	global_load_b32 v164, v0, s[2:3] offset:18944 scale_offset // 000000010CB8: EE050002 000100A4 004A0000
	global_load_b32 v169, v0, s[2:3] offset:19072 scale_offset // 000000010CC4: EE050002 000100A9 004A8000
	global_load_b32 v174, v0, s[2:3] offset:25728 scale_offset // 000000010CD0: EE050002 000100AE 00648000
	v_xad_u32 v3, v157, v155, v3                               // 000000010CDC: D6450003 040F379D
	v_mul_lo_u32 v157, 0x4c, v159                              // 000000010CE4: D72C009D 00033EFF 0000004C
	v_mul_lo_u32 v159, 0x91, v183                              // 000000010CF0: D72C009F 00036EFF 00000091
	v_mul_lo_u32 v183, 0x98, v198                              // 000000010CFC: D72C00B7 00038CFF 00000098
	v_lshrrev_b32_e32 v180, 3, v4                              // 000000010D08: 33680883
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_4) | instid1(VALU_DEP_4)// 000000010D0C: BF870251
	v_xad_u32 v3, v180, v21, v3                                // 000000010D10: D6450003 040E2BB4
	v_mul_lo_u32 v21, 0x9f, v197                               // 000000010D18: D72C0015 00038AFF 0000009F
	v_lshrrev_b32_e32 v187, 4, v88                             // 000000010D24: 3376B084
	v_mul_lo_u32 v180, 0xa6, v199                              // 000000010D28: D72C00B4 00038EFF 000000A6
	v_mul_lo_u32 v197, 0xad, v201                              // 000000010D34: D72C00C5 000392FF 000000AD
	v_lshrrev_b32_e32 v198, 2, v21                             // 000000010D40: 338C2A82
	s_delay_alu instid0(VALU_DEP_4) | instskip(SKIP_4) | instid1(VALU_DEP_1)// 000000010D44: BF8700D4
	v_xad_u32 v3, v187, v129, v3                               // 000000010D48: D6450003 040F03BB
	v_lshrrev_b32_e32 v187, 1, v183                            // 000000010D50: 33776E81
	v_mul_lo_u32 v199, 0xb4, v207                              // 000000010D54: D72C00C7 00039EFF 000000B4
	global_load_b32 v129, v0, s[2:3] offset:26624 scale_offset // 000000010D60: EE050002 00010081 00680000
	v_xad_u32 v3, v159, v157, v3                               // 000000010D6C: D6450003 040F3B9F
	v_xad_u32 v3, v187, v160, v3                               // 000000010D74: D6450003 040F41BB
	v_lshrrev_b32_e32 v187, 3, v180                            // 000000010D7C: 33776883
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000010D80: BF870122
	v_xad_u32 v3, v198, v161, v3                               // 000000010D84: D6450003 040F43C6
	v_lshrrev_b32_e32 v198, 4, v197                            // 000000010D8C: 338D8A84
	v_xad_u32 v3, v187, v162, v3                               // 000000010D90: D6450003 040F45BB
	v_mul_lo_u32 v187, 0xbb, v208                              // 000000010D98: D72C00BB 0003A0FF 000000BB
	v_mul_lo_u32 v40, 0xc9, v40                                // 000000010DA4: D72C0028 000250FF 000000C9
	v_mul_lo_u32 v218, 0xd0, v218                              // 000000010DB0: D72C00DA 0003B4FF 000000D0
	v_mul_lo_u32 v220, 0xd7, v220                              // 000000010DBC: D72C00DC 0003B8FF 000000D7
	v_xad_u32 v3, v198, v163, v3                               // 000000010DC8: D6450003 040F47C6
	s_clause 0x3                                               // 000000010DD0: BF850003
	global_load_b32 v198, v0, s[2:3] offset:25856 scale_offset // 000000010DD4: EE050002 000100C6 00650000
	global_load_b32 v201, v0, s[2:3] offset:25984 scale_offset // 000000010DE0: EE050002 000100C9 00658000
	global_load_b32 v207, v0, s[2:3] offset:26112 scale_offset // 000000010DEC: EE050002 000100CF 00660000
	global_load_b32 v208, v0, s[2:3] offset:26240 scale_offset // 000000010DF8: EE050002 000100D0 00668000
	v_mul_lo_u32 v219, 0xde, v219                              // 000000010E04: D72C00DB 0003B6FF 000000DE
	v_xad_u32 v3, v199, v22, v3                                // 000000010E10: D6450003 040E2DC7
	global_load_b32 v22, v0, s[2:3] offset:32896 scale_offset  // 000000010E18: EE050002 00010016 00808000
	s_set_vgpr_msb 64                                          // 000000010E24: BF860040
	v_lshrrev_b32_e32 v29 /*v285*/, 1, v187                    // 000000010E28: 323B7681
	s_set_vgpr_msb 1                                           // 000000010E2C: BF860001
	v_mul_lo_u32 v222, 0xe5, v222                              // 000000010E30: D72C00DE 0003BCFF 000000E5
	s_delay_alu instid0(VALU_DEP_2)                            // 000000010E3C: BF870002
	v_xad_u32 v3, v29 /*v285*/, v79, v3                        // 000000010E40: D6450003 040E9F1D
	s_set_vgpr_msb 0                                           // 000000010E48: BF860000
	global_load_b32 v79, v0, s[2:3] offset:33792 scale_offset  // 000000010E4C: EE050002 0001004F 00840000
	s_set_vgpr_msb 64                                          // 000000010E58: BF860040
	v_lshrrev_b32_e32 v29 /*v285*/, 3, v40                     // 000000010E5C: 323A5083
	s_set_vgpr_msb 1                                           // 000000010E60: BF860001
	v_mul_lo_u32 v8, 0xec, v8                                  // 000000010E64: D72C0008 000210FF 000000EC
	v_xad_u32 v3, v31 /*v287*/, v80, v3                        // 000000010E70: D6450003 040EA11F
	s_set_vgpr_msb 64                                          // 000000010E78: BF860040
	v_lshrrev_b32_e32 v31 /*v287*/, 4, v218                    // 000000010E7C: 323FB484
	s_set_vgpr_msb 1                                           // 000000010E80: BF860001
	s_delay_alu instid0(VALU_DEP_2)                            // 000000010E84: BF870002
	v_xad_u32 v3, v29 /*v285*/, v81, v3                        // 000000010E88: D6450003 040EA31D
	s_set_vgpr_msb 64                                          // 000000010E90: BF860040
	v_lshrrev_b32_e32 v29 /*v285*/, 1, v219                    // 000000010E94: 323BB681
	s_wait_loadcnt 0x3e                                        // 000000010E98: BFC0003E
	s_set_vgpr_msb 1                                           // 000000010E9C: BF860001
	v_mul_lo_u32 v232, 0xf3, v232                              // 000000010EA0: D72C00E8 0003D0FF 000000F3
	v_xad_u32 v3, v31 /*v287*/, v82, v3                        // 000000010EAC: D6450003 040EA51F
	s_set_vgpr_msb 64                                          // 000000010EB4: BF860040
	v_lshrrev_b32_e32 v31 /*v287*/, 2, v222                    // 000000010EB8: 323FBC82
	s_set_vgpr_msb 0                                           // 000000010EBC: BF860000
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000010EC0: BF8700A2
	v_xad_u32 v3, v220, v83, v3                                // 000000010EC4: D6450003 040EA7DC
	s_set_vgpr_msb 1                                           // 000000010ECC: BF860001
	v_xad_u32 v3, v29 /*v285*/, v84, v3                        // 000000010ED0: D6450003 040EA91D
	s_set_vgpr_msb 0                                           // 000000010ED8: BF860000
	v_lshl_add_u32 v239, v239, 8, v239                         // 000000010EDC: D64600EF 07BD11EF
	s_set_vgpr_msb 64                                          // 000000010EE4: BF860040
	v_lshrrev_b32_e32 v35 /*v291*/, 3, v8                      // 000000010EE8: 32461083
	s_set_vgpr_msb 1                                           // 000000010EEC: BF860001
	v_mul_lo_u32 v241, 0x10f, v241                             // 000000010EF0: D72C00F1 0003E2FF 0000010F
	v_mul_lo_u32 v240, 0x108, v240                             // 000000010EFC: D72C00F0 0003E0FF 00000108
	v_xad_u32 v3, v31 /*v287*/, v25, v3                        // 000000010F08: D6450003 040E331F
	s_set_vgpr_msb 64                                          // 000000010F10: BF860040
	v_dual_lshrrev_b32 v31 /*v287*/, 4, v232 :: v_dual_lshrrev_b32 v36 /*v292*/, 1, v239// 000000010F14: CF555084 00E80081 2400EF1F
	s_clause 0x5                                               // 000000010F20: BF850005
	global_load_b32 v29 /*v285*/, v0, s[2:3] offset:33024 scale_offset// 000000010F24: EE050002 0001001D 00810000
	global_load_b32 v32 /*v288*/, v0, s[2:3] offset:33152 scale_offset// 000000010F30: EE050002 00010020 00818000
	global_load_b32 v33 /*v289*/, v0, s[2:3] offset:33280 scale_offset// 000000010F3C: EE050002 00010021 00820000
	global_load_b32 v34 /*v290*/, v0, s[2:3] offset:33408 scale_offset// 000000010F48: EE050002 00010022 00828000
	s_set_vgpr_msb 0                                           // 000000010F54: BF860000
	global_load_b32 v25, v0, s[2:3] offset:19584 scale_offset  // 000000010F58: EE050002 00010019 004C8000
	s_set_vgpr_msb 1                                           // 000000010F64: BF860001
	v_xad_u32 v3, v35 /*v291*/, v128, v3                       // 000000010F68: D6450003 040F0123
	s_set_vgpr_msb 0                                           // 000000010F70: BF860000
	global_load_b32 v128, v0, s[2:3] offset:40064 scale_offset // 000000010F74: EE050002 00010080 009C8000
	v_mul_lo_u32 v233, 0x116, v233                             // 000000010F80: D72C00E9 0003D2FF 00000116
	s_set_vgpr_msb 1                                           // 000000010F8C: BF860001
	v_xad_u32 v3, v31 /*v287*/, v156, v3                       // 000000010F90: D6450003 040F391F
	s_set_vgpr_msb 64                                          // 000000010F98: BF860040
	s_clause 0x2                                               // 000000010F9C: BF850002
	global_load_b32 v31 /*v287*/, v0, s[2:3] offset:19712 scale_offset// 000000010FA0: EE050002 0001001F 004D0000
	global_load_b32 v35 /*v291*/, v0, s[2:3] offset:19840 scale_offset// 000000010FAC: EE050002 00010023 004D8000
	global_load_b32 v37 /*v293*/, v0, s[2:3] offset:40960 scale_offset// 000000010FB8: EE050002 00010025 00A00000
	v_lshrrev_b32_e32 v38 /*v294*/, 2, v240                    // 000000010FC4: 324DE082
	s_wait_loadcnt 0x3e                                        // 000000010FC8: BFC0003E
	s_set_vgpr_msb 0                                           // 000000010FCC: BF860000
	v_mul_lo_u32 v10, 0x11d, v10                               // 000000010FD0: D72C000A 000214FF 0000011D
	v_xad_u32 v3, v103, v165, v3                               // 000000010FDC: D6450003 040F4B67
	s_set_vgpr_msb 64                                          // 000000010FE4: BF860040
	v_lshrrev_b32_e32 v39 /*v295*/, 4, v233                    // 000000010FE8: 324FD284
	s_set_vgpr_msb 1                                           // 000000010FEC: BF860001
	v_mul_lo_u32 v249, 0x124, v249                             // 000000010FF0: D72C00F9 0003F2FF 00000124
	v_xad_u32 v3, v36 /*v292*/, v166, v3                       // 000000010FFC: D6450003 040F4D24
	s_set_vgpr_msb 64                                          // 000000011004: BF860040
	v_lshrrev_b32_e32 v36 /*v292*/, 3, v241                    // 000000011008: 3249E283
	s_wait_loadcnt 0x3c                                        // 00000001100C: BFC0003C
	s_set_vgpr_msb 0                                           // 000000011010: BF860000
	v_mul_lo_u32 v254, 0x12b, v254                             // 000000011014: D72C00FE 0003FCFF 0000012B
	s_wait_loadcnt 0x36                                        // 000000011020: BFC00036
	s_set_vgpr_msb 0x44                                        // 000000011024: BF860044
	v_mul_lo_u32 v4 /*v260*/, 0x139, v4 /*v260*/               // 000000011028: D72C0004 000208FF 00000139
	s_set_vgpr_msb 1                                           // 000000011034: BF860001
	v_xad_u32 v3, v38 /*v294*/, v167, v3                       // 000000011038: D6450003 040F4F26
	s_set_vgpr_msb 64                                          // 000000011040: BF860040
	global_load_b32 v38 /*v294*/, v0, s[2:3] offset:19968 scale_offset// 000000011044: EE050002 00010026 004E0000
	s_set_vgpr_msb 1                                           // 000000011050: BF860001
	v_xad_u32 v3, v36 /*v292*/, v168, v3                       // 000000011054: D6450003 040F5124
	s_set_vgpr_msb 64                                          // 00000001105C: BF860040
	s_clause 0x3                                               // 000000011060: BF850003
	global_load_b32 v36 /*v292*/, v0, s[2:3] offset:40192 scale_offset// 000000011064: EE050002 00010024 009D0000
	global_load_b32 v40 /*v296*/, v0, s[2:3] offset:40320 scale_offset// 000000011070: EE050002 00010028 009D8000
	global_load_b32 v41 /*v297*/, v0, s[2:3] offset:40448 scale_offset// 00000001107C: EE050002 00010029 009E0000
	global_load_b32 v42 /*v298*/, v0, s[2:3] offset:40576 scale_offset// 000000011088: EE050002 0001002A 009E8000
	v_lshrrev_b32_e32 v44 /*v300*/, 2, v254                    // 000000011094: 3259FC82
	s_set_vgpr_msb 1                                           // 000000011098: BF860001
	v_xad_u32 v3, v39 /*v295*/, v26, v3                        // 00000001109C: D6450003 040E3527
	v_mul_lo_u32 v26, 0x61, v154                               // 0000000110A4: D72C001A 000334FF 00000061
	v_mul_lo_u32 v154, 0x62, v170                              // 0000000110B0: D72C009A 000354FF 00000062
	v_lshrrev_b32_e32 v170, 1, v249                            // 0000000110BC: 3355F281
	s_wait_loadcnt 0x3a                                        // 0000000110C0: BFC0003A
	v_mul_lo_u32 v246, 0x140, v246                             // 0000000110C4: D72C00F6 0003ECFF 00000140
	s_set_vgpr_msb 0                                           // 0000000110D0: BF860000
	v_xad_u32 v3, v10, v130, v3                                // 0000000110D4: D6450003 040F050A
	s_clause 0x3                                               // 0000000110DC: BF850003
	global_load_b32 v130, v0, s[2:3] offset:20480 scale_offset // 0000000110E0: EE050002 00010082 00500000
	s_set_vgpr_msb 0x44                                        // 0000000110EC: BF860044
	global_load_b32 v39 /*v295*/, v0, s[2:3] offset:20608 scale_offset// 0000000110F0: EE050002 00010027 00508000
	global_load_b32 v43 /*v299*/, v0, s[2:3] offset:20736 scale_offset// 0000000110FC: EE050002 0001002B 00510000
	s_wait_loadcnt 0x3c                                        // 000000011108: BFC0003C
	v_mul_lo_u32 v6 /*v262*/, 0x147, v6 /*v262*/               // 00000001110C: D72C0006 00020CFF 00000147
	s_set_vgpr_msb 0                                           // 000000011118: BF860000
	v_xad_u32 v3, v170, v26, v3                                // 00000001111C: D6450003 040E35AA
	s_clause 0x2                                               // 000000011124: BF850002
	global_load_b32 v170, v0, s[2:3] offset:47232 scale_offset // 000000011128: EE050002 000100AA 00B88000
	s_set_vgpr_msb 0x44                                        // 000000011134: BF860044
	global_load_b32 v45 /*v301*/, v0, s[2:3] offset:48128 scale_offset// 000000011138: EE050002 0001002D 00BC0000
	s_wait_loadcnt 0x3c                                        // 000000011144: BFC0003C
	v_mul_lo_u32 v7 /*v263*/, 0x14e, v7 /*v263*/               // 000000011148: D72C0007 00020EFF 0000014E
	s_set_vgpr_msb 1                                           // 000000011154: BF860001
	v_lshrrev_b32_e32 v26, 3, v26                              // 000000011158: 32343483
	v_mul_lo_u32 v12, 0x148, v12                               // 00000001115C: D72C000C 000218FF 00000148
	v_xad_u32 v3, v44 /*v300*/, v154, v3                       // 000000011168: D6450003 040F352C
	s_set_vgpr_msb 0x44                                        // 000000011170: BF860044
	v_lshrrev_b32_e32 v44 /*v300*/, 4, v4 /*v260*/             // 000000011174: 32580884
	s_wait_loadcnt 0x3b                                        // 000000011178: BFC0003B
	v_mul_lo_u32 v5 /*v261*/, 0x155, v5 /*v261*/               // 00000001117C: D72C0005 00020AFF 00000155
	s_wait_loadcnt 0x38                                        // 000000011188: BFC00038
	v_mul_lo_u32 v11 /*v267*/, 0x15c, v11 /*v267*/             // 00000001118C: D72C000B 000216FF 0000015C
	s_set_vgpr_msb 1                                           // 000000011198: BF860001
	v_xad_u32 v3, v46 /*v302*/, v171, v3                       // 00000001119C: D6450003 040F572E
	s_set_vgpr_msb 0x44                                        // 0000000111A4: BF860044
	global_load_b32 v46 /*v302*/, v0, s[2:3] offset:20864 scale_offset// 0000000111A8: EE050002 0001002E 00518000
	v_lshrrev_b32_e32 v47 /*v303*/, 2, v7 /*v263*/             // 0000000111B4: 325E0E82
	s_set_vgpr_msb 1                                           // 0000000111B8: BF860001
	v_xad_u32 v3, v44 /*v300*/, v172, v3                       // 0000000111BC: D6450003 040F592C
	s_set_vgpr_msb 0x44                                        // 0000000111C4: BF860044
	v_lshrrev_b32_e32 v44 /*v300*/, 1, v6 /*v262*/             // 0000000111C8: 32580C81
	s_set_vgpr_msb 0                                           // 0000000111CC: BF860000
	s_delay_alu instid0(VALU_DEP_2)                            // 0000000111D0: BF870002
	v_xad_u32 v3, v246, v173, v3                               // 0000000111D4: D6450003 040F5BF6
	s_wait_loadcnt 0x34                                        // 0000000111DC: BFC00034
	s_set_vgpr_msb 0x44                                        // 0000000111E0: BF860044
	v_mul_lo_u32 v16 /*v272*/, 0x171, v16 /*v272*/             // 0000000111E4: D72C0010 000220FF 00000171
	s_wait_loadcnt 0x33                                        // 0000000111F0: BFC00033
	v_mul_lo_u32 v17 /*v273*/, 0x178, v17 /*v273*/             // 0000000111F4: D72C0011 000222FF 00000178
	s_set_vgpr_msb 1                                           // 000000011200: BF860001
	v_xad_u32 v3, v44 /*v300*/, v28, v3                        // 000000011204: D6450003 040E392C
	v_mul_lo_u32 v28, 0x69, v176                               // 00000001120C: D72C001C 000360FF 00000069
	s_set_vgpr_msb 4                                           // 000000011218: BF860004
	v_lshrrev_b32_e32 v176, 3, v5 /*v261*/                     // 00000001121C: 33600A83
	s_set_vgpr_msb 1                                           // 000000011220: BF860001
	v_xad_u32 v3, v47 /*v303*/, v136, v3                       // 000000011224: D6450003 040F112F
	v_mul_lo_u32 v136, 0x6a, v177                              // 00000001122C: D72C0088 000362FF 0000006A
	s_set_vgpr_msb 4                                           // 000000011238: BF860004
	v_mul_lo_u32 v177, 0x163, v8 /*v264*/                      // 00000001123C: D72C00B1 000210FF 00000163
	s_set_vgpr_msb 0x44                                        // 000000011248: BF860044
	v_lshrrev_b32_e32 v8 /*v264*/, 4, v11 /*v267*/             // 00000001124C: 32101684
	s_wait_loadcnt 0x2e                                        // 000000011250: BFC0002E
	v_mul_lo_u32 v21 /*v277*/, 0x17f, v21 /*v277*/             // 000000011254: D72C0015 00022AFF 0000017F
	s_set_vgpr_msb 0                                           // 000000011260: BF860000
	v_xad_u32 v3, v176, v175, v3                               // 000000011264: D6450003 040F5FB0
	s_clause 0x6                                               // 00000001126C: BF850006
	global_load_b32 v176, v0, s[2:3] offset:47360 scale_offset // 000000011270: EE050002 000100B0 00B90000
	s_set_vgpr_msb 0x44                                        // 00000001127C: BF860044
	global_load_b32 v44 /*v300*/, v0, s[2:3] offset:47488 scale_offset// 000000011280: EE050002 0001002C 00B98000
	global_load_b32 v47 /*v303*/, v0, s[2:3] offset:47616 scale_offset// 00000001128C: EE050002 0001002F 00BA0000
	global_load_b32 v48 /*v304*/, v0, s[2:3] offset:47744 scale_offset// 000000011298: EE050002 00010030 00BA8000
	global_load_b32 v49 /*v305*/, v0, s[2:3] offset:21504 scale_offset// 0000000112A4: EE050002 00010031 00540000
	global_load_b32 v51 /*v307*/, v0, s[2:3] offset:21760 scale_offset// 0000000112B0: EE050002 00010033 00550000
	v_lshrrev_b32_e32 v52 /*v308*/, 2, v16 /*v272*/            // 0000000112BC: 32682082
	s_set_vgpr_msb 1                                           // 0000000112C0: BF860001
	v_xad_u32 v3, v8 /*v264*/, v28, v3                         // 0000000112C4: D6450003 040E3908
	s_set_vgpr_msb 64                                          // 0000000112CC: BF860040
	global_load_b32 v8 /*v264*/, v0, s[2:3] offset:21632 scale_offset// 0000000112D0: EE050002 00010008 00548000
	s_set_vgpr_msb 0                                           // 0000000112DC: BF860000
	v_lshrrev_b32_e32 v28, 4, v28                              // 0000000112E0: 32383884
	v_xad_u32 v3, v177, v136, v3                               // 0000000112E4: D6450003 040F11B1
	s_set_vgpr_msb 1                                           // 0000000112EC: BF860001
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_3) | instid1(VALU_DEP_2)// 0000000112F0: BF870141
	v_xad_u32 v3, v50 /*v306*/, v178, v3                       // 0000000112F4: D6450003 040F6532
	s_set_vgpr_msb 0x44                                        // 0000000112FC: BF860044
	v_lshrrev_b32_e32 v50 /*v306*/, 3, v17 /*v273*/            // 000000011300: 32642283
	s_set_vgpr_msb 1                                           // 000000011304: BF860001
	v_xad_u32 v3, v52 /*v308*/, v179, v3                       // 000000011308: D6450003 040F6734
	s_set_vgpr_msb 0x44                                        // 000000011310: BF860044
	v_lshrrev_b32_e32 v52 /*v308*/, 4, v21 /*v277*/            // 000000011314: 32682A84
	s_set_vgpr_msb 1                                           // 000000011318: BF860001
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000001131C: BF870122
	v_xad_u32 v3, v50 /*v306*/, v30, v3                        // 000000011320: D6450003 040E3D32
	v_mul_lo_u32 v30, 0x70, v182                               // 000000011328: D72C001E 00036CFF 00000070
	v_xad_u32 v3, v52 /*v308*/, v137, v3                       // 000000011334: D6450003 040F1334
	s_wait_loadcnt 0x2f                                        // 00000001133C: BFC0002F
	s_set_vgpr_msb 4                                           // 000000011340: BF860004
	v_mul_lo_u32 v137, 0x71, v27 /*v283*/                      // 000000011344: D72C0089 000236FF 00000071
	s_wait_loadcnt 0x2c                                        // 000000011350: BFC0002C
	s_set_vgpr_msb 0x44                                        // 000000011354: BF860044
	v_mul_lo_u32 v27 /*v283*/, 0x180, v30 /*v286*/             // 000000011358: D72C001B 00023CFF 00000180
	s_set_vgpr_msb 0                                           // 000000011364: BF860000
	v_xad_u32 v3, v11, v181, v3                                // 000000011368: D6450003 040F6B0B
	v_mul_lo_u32 v11, 0x72, v144                               // 000000011370: D72C000B 000320FF 00000072
	s_set_vgpr_msb 4                                           // 00000001137C: BF860004
	v_mul_lo_u32 v144, 0x73, v28 /*v284*/                      // 000000011380: D72C0090 000238FF 00000073
	s_set_vgpr_msb 0                                           // 00000001138C: BF860000
	v_xad_u32 v3, v24, v30, v3                                 // 000000011390: D6450003 040E3D18
	global_load_b32 v24, v0, s[2:3] offset:22528 scale_offset  // 000000011398: EE050002 00010018 00580000
	v_xad_u32 v3, v37, v137, v3                                // 0000000113A4: D6450003 040F1325
	global_load_b32 v37, v0, s[2:3] offset:22656 scale_offset  // 0000000113AC: EE050002 00010025 00588000
	v_xad_u32 v3, v50, v11, v3                                 // 0000000113B8: D6450003 040E1732
	v_mul_lo_u32 v50, 0x76, v184                               // 0000000113C0: D72C0032 000370FF 00000076
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_3) | instid1(VALU_DEP_3)// 0000000113CC: BF8701C2
	v_xad_u32 v3, v63, v144, v3                                // 0000000113D0: D6450003 040F213F
	v_lshrrev_b32_e32 v63, 1, v116                             // 0000000113D8: 327EE881
	s_wait_loadcnt 0x2d                                        // 0000000113DC: BFC0002D
	v_mul_lo_u32 v23, 0x79, v23                                // 0000000113E0: D72C0017 00022EFF 00000079
	v_xad_u32 v3, v73, v31, v3                                 // 0000000113EC: D6450003 040E3F49
	v_mul_lo_u32 v31, 0x77, v185                               // 0000000113F4: D72C001F 000372FF 00000077
	v_lshrrev_b32_e32 v73, 2, v125                             // 000000011400: 3292FA82
	v_lshrrev_b32_e32 v185, 2, v97                             // 000000011404: 3372C282
	s_wait_loadcnt 0x2c                                        // 000000011408: BFC0002C
	v_mul_lo_u32 v35, 0x7a, v35                                // 00000001140C: D72C0023 000246FF 0000007A
	v_xad_u32 v3, v63, v140, v3                                // 000000011418: D6450003 040F193F
	v_mul_lo_u32 v63, 0x78, v186                               // 000000011420: D72C003F 000374FF 00000078
	v_mul_lo_u32 v140, 0xae, v204                              // 00000001142C: D72C008C 000398FF 000000AE
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000011438: BF870123
	v_xad_u32 v3, v73, v50, v3                                 // 00000001143C: D6450003 040E6549
	v_dual_lshrrev_b32 v73, 4, v133 :: v_dual_lshrrev_b32 v50, 1, v50// 000000011444: CF555084 00850081 32003249
	v_xad_u32 v3, v47, v31, v3                                 // 000000011450: D6450003 040E3F2F
	global_load_b32 v47, v0, s[2:3] offset:23552 scale_offset  // 000000011458: EE050002 0001002F 005C0000
	v_xad_u32 v3, v73, v63, v3                                 // 000000011464: D6450003 040E7F49
	v_lshrrev_b32_e32 v73, 1, v80                              // 00000001146C: 3292A081
	v_lshrrev_b32_e32 v80, 2, v156                             // 000000011470: 32A13882
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000011474: BF870123
	v_xad_u32 v3, v157, v23, v3                                // 000000011478: D6450003 040E2F9D
	v_mul_lo_u32 v157, 0xb5, v209                              // 000000011480: D72C009D 0003A2FF 000000B5
	v_xad_u32 v3, v73, v35, v3                                 // 00000001148C: D6450003 040E4749
	v_mul_lo_u32 v73, 0x7d, v188                               // 000000011494: D72C0049 000378FF 0000007D
	v_lshlrev_b32_e32 v116, 7, v191                            // 0000000114A0: 30E97E87
	s_delay_alu instid0(VALU_DEP_3)                            // 0000000114A4: BF870003
	v_xad_u32 v3, v80, v33, v3                                 // 0000000114A8: D6450003 040E4350
	v_mul_lo_u32 v33, 0x7e, v189                               // 0000000114B0: D72C0021 00037AFF 0000007E
	v_lshrrev_b32_e32 v80, 4, v175                             // 0000000114BC: 32A15E84
	v_mul_lo_u32 v175, 0xbc, v213                              // 0000000114C0: D72C00AF 0003AAFF 000000BC
	v_mul_lo_u32 v189, 0xf4, v234                              // 0000000114CC: D72C00BD 0003D4FF 000000F4
	v_xad_u32 v3, v26, v139, v3                                // 0000000114D8: D6450003 040F171A
	v_mul_lo_u32 v26, 0x7f, v190                               // 0000000114E0: D72C001A 00037CFF 0000007F
	v_mul_lo_u32 v139, 0x86, v194                              // 0000000114EC: D72C008B 000384FF 00000086
	v_lshrrev_b32_e32 v31, 1, v31                              // 0000000114F8: 323E3E81
	s_delay_alu instid0(VALU_DEP_4) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 0000000114FC: BF8701B4
	v_xad_u32 v3, v80, v73, v3                                 // 000000011500: D6450003 040E9350
	v_mul_lo_u32 v80, 0x84, v192                               // 000000011508: D72C0050 000380FF 00000084
	v_lshrrev_b32_e32 v73, 2, v73                              // 000000011514: 32929282
	v_xad_u32 v3, v181, v33, v3                                // 000000011518: D6450003 040E43B5
	v_dual_lshrrev_b32 v181, 4, v140 :: v_dual_lshrrev_b32 v33, 2, v33// 000000011520: CF555084 008C0082 210021B5
	s_delay_alu instid0(VALU_DEP_2)                            // 00000001152C: BF870002
	v_xad_u32 v3, v50, v26, v3                                 // 000000011530: D6450003 040E3532
	s_wait_loadcnt 0x2c                                        // 000000011538: BFC0002C
	v_lshl_add_u32 v50, v132, 7, v132                          // 00000001153C: D6460032 06110F84
	v_lshrrev_b32_e32 v125, 3, v80                             // 000000011544: 32FAA083
	s_wait_loadcnt 0x2b                                        // 000000011548: BFC0002B
	v_mul_lo_u32 v18, 0x92, v18                                // 00000001154C: D72C0012 000224FF 00000092
	v_mul_lo_u32 v132, 0xa0, v200                              // 000000011558: D72C0084 000390FF 000000A0
	v_xad_u32 v3, v73, v116, v3                                // 000000011564: D6450003 040EE949
	s_wait_loadcnt 0x2a                                        // 00000001156C: BFC0002A
	v_mul_lo_u32 v73, 0x99, v131                               // 000000011570: D72C0049 000306FF 00000099
	v_dual_lshrrev_b32 v131, 4, v89 :: v_dual_lshrrev_b32 v26, 2, v26// 00000001157C: CF555084 00590082 1A001A83
	s_delay_alu instid0(VALU_DEP_3)                            // 000000011588: BF870003
	v_xad_u32 v3, v125, v50, v3                                // 00000001158C: D6450003 040E657D
	global_load_b32 v125, v0, s[2:3] offset:26752 scale_offset // 000000011594: EE050002 0001007D 00688000
	v_xad_u32 v2, v131, v2, v3                                 // 0000000115A0: D6450002 040E0583
	v_mul_lo_u32 v3, 0x85, v193                                // 0000000115A8: D72C0003 000382FF 00000085
	v_mul_lo_u32 v131, 0xa7, v202                              // 0000000115B4: D72C0083 000394FF 000000A7
	v_dual_lshrrev_b32 v133, 1, v73 :: v_dual_lshrrev_b32 v156, 2, v132// 0000000115C0: CF555081 00490082 9C008485
	s_delay_alu instid0(VALU_DEP_4)                            // 0000000115CC: BF870004
	v_xad_u32 v2, v18, v4, v2                                  // 0000000115D0: D6450002 040A0912
	global_load_b32 v4, v0, s[2:3] offset:27648 scale_offset   // 0000000115D8: EE050002 00010004 006C0000
	v_xad_u32 v2, v133, v80, v2                                // 0000000115E4: D6450002 040AA185
	v_mul_lo_u32 v80, 0x87, v195                               // 0000000115EC: D72C0050 000386FF 00000087
	s_wait_loadcnt 0x2b                                        // 0000000115F8: BFC0002B
	v_mul_lo_u32 v141, 0x93, v141                              // 0000000115FC: D72C008D 00031AFF 00000093
	v_lshrrev_b32_e32 v133, 3, v131                            // 000000011608: 330B0683
	s_wait_loadcnt 0x2a                                        // 00000001160C: BFC0002A
	v_mul_lo_u32 v158, 0x94, v158                              // 000000011610: D72C009E 00033CFF 00000094
	v_xad_u32 v2, v156, v3, v2                                 // 00000001161C: D6450002 040A079C
	v_mul_lo_u32 v156, 0x88, v196                              // 000000011624: D72C009C 000388FF 00000088
	s_wait_loadcnt 0x28                                        // 000000011630: BFC00028
	v_mul_lo_u32 v169, 0x96, v169                              // 000000011634: D72C00A9 000352FF 00000096
	v_mul_lo_u32 v195, 0x125, v250                             // 000000011640: D72C00C3 0003F4FF 00000125
	v_lshrrev_b32_e32 v3, 3, v3                                // 00000001164C: 32060683
	v_xad_u32 v2, v133, v139, v2                               // 000000011650: D6450002 040B1785
	s_wait_loadcnt 0x27                                        // 000000011658: BFC00027
	v_mul_lo_u32 v133, 0xca, v174                              // 00000001165C: D72C0085 00035CFF 000000CA
	v_lshrrev_b32_e32 v174, 1, v175                            // 000000011668: 335D5E81
	s_delay_alu instid0(VALU_DEP_3)                            // 00000001166C: BF870003
	v_xad_u32 v2, v181, v80, v2                                // 000000011670: D6450002 040AA1B5
	s_clause 0x2                                               // 000000011678: BF850002
	global_load_b32 v181, v0, s[2:3] offset:26880 scale_offset // 00000001167C: EE050002 000100B5 00690000
	global_load_b32 v182, v0, s[2:3] offset:27008 scale_offset // 000000011688: EE050002 000100B6 00698000
	global_load_b32 v184, v0, s[2:3] offset:27136 scale_offset // 000000011694: EE050002 000100B8 006A0000
	v_xad_u32 v2, v157, v156, v2                               // 0000000116A0: D6450002 040B399D
	s_delay_alu instid0(VALU_DEP_1)                            // 0000000116A8: BF870001
	v_xad_u32 v2, v174, v36, v2                                // 0000000116AC: D6450002 040A49AE
	s_clause 0x1                                               // 0000000116B4: BF850001
	global_load_b32 v36, v0, s[2:3] offset:33920 scale_offset  // 0000000116B8: EE050002 00010024 00848000
	global_load_b32 v174, v0, s[2:3] offset:34816 scale_offset // 0000000116C4: EE050002 000100AE 00880000
	v_xad_u32 v2, v185, v88, v2                                // 0000000116D0: D6450002 040AB1B9
	v_mul_lo_u32 v88, 0x8d, v91                                // 0000000116D8: D72C0058 0002B6FF 0000008D
	v_mul_lo_u32 v91, 0xd8, v221                               // 0000000116E4: D72C005B 0003BAFF 000000D8
	v_mul_lo_u32 v185, 0xdf, v223                              // 0000000116F0: D72C00B9 0003BEFF 000000DF
	s_wait_loadcnt 0x2b                                        // 0000000116FC: BFC0002B
	v_mul_lo_u32 v129, 0xd1, v129                              // 000000011700: D72C0081 000302FF 000000D1
	s_wait_loadcnt 0x26                                        // 00000001170C: BFC00026
	v_mul_lo_u32 v22, 0x102, v22                               // 000000011710: D72C0016 00022CFF 00000102
	v_lshrrev_b32_e32 v186, 3, v133                            // 00000001171C: 33750A83
	s_wait_loadcnt 0x25                                        // 000000011720: BFC00025
	v_mul_lo_u32 v79, 0x109, v79                               // 000000011724: D72C004F 00029EFF 00000109
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_3)// 000000011730: BF870193
	v_dual_lshrrev_b32 v188, 4, v129 :: v_dual_lshrrev_b32 v193, 1, v22// 000000011734: CF555084 00810081 C10016BC
	v_xad_u32 v2, v186, v89, v2                                // 000000011740: D6450002 040AB3BA
	v_mul_lo_u32 v89, 0xe6, v226                               // 000000011748: D72C0059 0003C4FF 000000E6
	v_mul_lo_u32 v186, 0xed, v225                              // 000000011754: D72C00BA 0003C2FF 000000ED
	s_set_vgpr_msb 4                                           // 000000011760: BF860004
	v_mul_lo_u32 v225, 0x14f, v9 /*v265*/                      // 000000011764: D72C00E1 000212FF 0000014F
	s_set_vgpr_msb 0                                           // 000000011770: BF860000
	v_dual_lshrrev_b32 v234, 1, v12 :: v_dual_lshrrev_b32 v194, 2, v79// 000000011774: CF555081 000C0082 C2004FEA
	v_xad_u32 v2, v188, v90, v2                                // 000000011780: D6450002 040AB5BC
	v_lshrrev_b32_e32 v188, 1, v185                            // 000000011788: 33797281
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000001178C: BF870122
	v_xad_u32 v2, v91, v88, v2                                 // 000000011790: D6450002 040AB15B
	v_lshrrev_b32_e32 v190, 2, v89                             // 000000011798: 337CB282
	v_xad_u32 v2, v188, v92, v2                                // 00000001179C: D6450002 040AB9BC
	v_lshrrev_b32_e32 v188, 3, v186                            // 0000000117A4: 33797483
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 0000000117A8: BF870122
	v_xad_u32 v2, v190, v93, v2                                // 0000000117AC: D6450002 040ABBBE
	v_lshrrev_b32_e32 v190, 4, v189                            // 0000000117B4: 337D7A84
	v_xad_u32 v2, v188, v38, v2                                // 0000000117B8: D6450002 040A4DBC
	s_clause 0x3                                               // 0000000117C0: BF850003
	global_load_b32 v38, v0, s[2:3] offset:34048 scale_offset  // 0000000117C4: EE050002 00010026 00850000
	global_load_b32 v188, v0, s[2:3] offset:34176 scale_offset // 0000000117D0: EE050002 000100BC 00858000
	global_load_b32 v191, v0, s[2:3] offset:34304 scale_offset // 0000000117DC: EE050002 000100BF 00860000
	global_load_b32 v192, v0, s[2:3] offset:41088 scale_offset // 0000000117E8: EE050002 000100C0 00A08000
	s_wait_loadcnt 0x24                                        // 0000000117F4: BFC00024
	v_mul_lo_u32 v25, 0x9a, v25                                // 0000000117F8: D72C0019 000232FF 0000009A
	s_wait_loadcnt 0x23                                        // 000000011804: BFC00023
	v_mul_lo_u32 v128, 0x13a, v128                             // 000000011808: D72C0080 000300FF 0000013A
	v_lshrrev_b32_e32 v221, 3, v110                            // 000000011814: 33BADC83
	v_xad_u32 v2, v190, v159, v2                               // 000000011818: D6450002 040B3FBE
	v_mul_lo_u32 v190, 0x110, v242                             // 000000011820: D72C00BE 0003E4FF 00000110
	global_load_b32 v159, v0, s[2:3] offset:41984 scale_offset // 00000001182C: EE050002 0001009F 00A40000
	s_wait_loadcnt 0x23                                        // 000000011838: BFC00023
	s_set_vgpr_msb 4                                           // 00000001183C: BF860004
	v_mul_lo_u32 v213, 0x9b, v31 /*v287*/                      // 000000011840: D72C00D5 00023EFF 0000009B
	v_mul_lo_u32 v242, 0x15d, v13 /*v269*/                     // 00000001184C: D72C00F2 00021AFF 0000015D
	s_set_vgpr_msb 0                                           // 000000011858: BF860000
	v_xad_u32 v2, v104, v18, v2                                // 00000001185C: D6450002 040A2568
	v_mul_lo_u32 v18, 0x95, v164                               // 000000011864: D72C0012 000348FF 00000095
	v_mul_lo_u32 v164, 0x117, v243                             // 000000011870: D72C00A4 0003E6FF 00000117
	v_dual_lshrrev_b32 v243, 2, v225 :: v_dual_lshrrev_b32 v223, 4, v128// 00000001187C: CF555082 00E10084 DF0080F3
	s_delay_alu instid0(VALU_DEP_4)                            // 000000011888: BF870004
	v_xad_u32 v2, v193, v141, v2                               // 00000001188C: D6450002 040B1BC1
	s_set_vgpr_msb 64                                          // 000000011894: BF860040
	v_lshrrev_b32_e32 v13 /*v269*/, 1, v146                    // 000000011898: 321B2481
	s_set_vgpr_msb 0                                           // 00000001189C: BF860000
	v_lshrrev_b32_e32 v193, 3, v190                            // 0000000118A0: 33837C83
	v_xad_u32 v2, v194, v158, v2                               // 0000000118A4: D6450002 040B3DC2
	v_mul_lo_u32 v194, 0x11e, v245                             // 0000000118AC: D72C00C2 0003EAFF 0000011E
	v_lshrrev_b32_e32 v196, 4, v164                            // 0000000118B8: 33894884
	s_wait_loadcnt 0x20                                        // 0000000118BC: BFC00020
	s_set_vgpr_msb 4                                           // 0000000118C0: BF860004
	v_mul_lo_u32 v226, 0x9d, v38 /*v294*/                      // 0000000118C4: D72C00E2 00024CFF 0000009D
	s_set_vgpr_msb 0                                           // 0000000118D0: BF860000
	v_xad_u32 v2, v193, v18, v2                                // 0000000118D4: D6450002 040A25C1
	v_mul_lo_u32 v193, 0x12c, v255                             // 0000000118DC: D72C00C1 0003FEFF 0000012C
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 0000000118E8: BF870122
	v_xad_u32 v2, v196, v169, v2                               // 0000000118EC: D6450002 040B53C4
	v_lshrrev_b32_e32 v196, 1, v195                            // 0000000118F4: 33898681
	v_xad_u32 v2, v194, v39, v2                                // 0000000118F8: D6450002 040A4FC2
	s_clause 0x2                                               // 000000011900: BF850002
	global_load_b32 v39, v0, s[2:3] offset:41216 scale_offset  // 000000011904: EE050002 00010027 00A10000
	global_load_b32 v200, v0, s[2:3] offset:41344 scale_offset // 000000011910: EE050002 000100C8 00A18000
	global_load_b32 v202, v0, s[2:3] offset:41472 scale_offset // 00000001191C: EE050002 000100CA 00A20000
	v_lshrrev_b32_e32 v204, 2, v193                            // 000000011928: 33998282
	s_wait_loadcnt 0x1d                                        // 00000001192C: BFC0001D
	s_set_vgpr_msb 4                                           // 000000011930: BF860004
	v_mul_lo_u32 v250, 0xa2, v39 /*v295*/                      // 000000011934: D72C00FA 00024EFF 000000A2
	s_wait_loadcnt 0x1c                                        // 000000011940: BFC0001C
	s_set_vgpr_msb 0x44                                        // 000000011944: BF860044
	v_mul_lo_u32 v9 /*v265*/, 0xa3, v43 /*v299*/               // 000000011948: D72C0009 000256FF 000000A3
	s_set_vgpr_msb 0                                           // 000000011954: BF860000
	v_xad_u32 v2, v196, v183, v2                               // 000000011958: D6450002 040B6FC4
	s_clause 0x2                                               // 000000011960: BF850002
	global_load_b32 v183, v0, s[2:3] offset:27776 scale_offset // 000000011964: EE050002 000100B7 006C8000
	global_load_b32 v196, v0, s[2:3] offset:27904 scale_offset // 000000011970: EE050002 000100C4 006D0000
	global_load_b32 v209, v0, s[2:3] offset:48256 scale_offset // 00000001197C: EE050002 000100D1 00BC8000
	s_wait_loadcnt 0x1e                                        // 000000011988: BFC0001E
	v_mul_lo_u32 v170, 0x172, v170                             // 00000001198C: D72C00AA 000354FF 00000172
	v_xad_u32 v2, v204, v73, v2                                // 000000011998: D6450002 040A93CC
	s_set_vgpr_msb 4                                           // 0000000119A0: BF860004
	v_mul_lo_u32 v73, 0x9c, v35 /*v291*/                       // 0000000119A4: D72C0049 000246FF 0000009C
	v_mul_lo_u32 v204, 0x141, v37 /*v293*/                     // 0000000119B0: D72C00CC 00024AFF 00000141
	s_set_vgpr_msb 0                                           // 0000000119BC: BF860000
	v_xad_u32 v2, v221, v25, v2                                // 0000000119C0: D6450002 040A33DD
	global_load_b32 v221, v0, s[2:3] offset:28032 scale_offset // 0000000119C8: EE050002 000100DD 006D8000
	v_xad_u32 v2, v223, v213, v2                               // 0000000119D4: D6450002 040BABDF
	s_set_vgpr_msb 4                                           // 0000000119DC: BF860004
	v_mul_lo_u32 v223, 0x156, v12 /*v268*/                     // 0000000119E0: D72C00DF 000218FF 00000156
	s_wait_loadcnt 0x1e                                        // 0000000119EC: BFC0001E
	s_set_vgpr_msb 0x44                                        // 0000000119F0: BF860044
	v_mul_lo_u32 v12 /*v268*/, 0x179, v45 /*v301*/             // 0000000119F4: D72C000C 00025AFF 00000179
	s_set_vgpr_msb 64                                          // 000000011A00: BF860040
	v_lshrrev_b32_e32 v28 /*v284*/, 2, v170                    // 000000011A04: 32395482
	s_set_vgpr_msb 0                                           // 000000011A08: BF860000
	v_xad_u32 v2, v204, v73, v2                                // 000000011A0C: D6450002 040A93CC
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000011A14: BF870121
	v_xad_u32 v2, v234, v226, v2                               // 000000011A18: D6450002 040BC5EA
	v_lshrrev_b32_e32 v234, 3, v223                            // 000000011A20: 33D5BE83
	v_xad_u32 v2, v243, v42, v2                                // 000000011A24: D6450002 040A55F3
	v_mul_lo_u32 v42, 0xa1, v130                               // 000000011A2C: D72C002A 000304FF 000000A1
	s_set_vgpr_msb 4                                           // 000000011A38: BF860004
	v_mul_lo_u32 v130, 0x164, v22 /*v278*/                     // 000000011A3C: D72C0082 00022CFF 00000164
	s_set_vgpr_msb 0                                           // 000000011A48: BF860000
	v_lshrrev_b32_e32 v243, 4, v242                            // 000000011A4C: 33E7E484
	s_wait_loadcnt 0x1d                                        // 000000011A50: BFC0001D
	s_set_vgpr_msb 0x44                                        // 000000011A54: BF860044
	v_mul_lo_u32 v22 /*v278*/, 0xa4, v46 /*v302*/              // 000000011A58: D72C0016 00025CFF 000000A4
	s_set_vgpr_msb 0                                           // 000000011A64: BF860000
	v_xad_u32 v2, v234, v21, v2                                // 000000011A68: D6450002 040A2BEA
	s_clause 0x2                                               // 000000011A70: BF850002
	global_load_b32 v21, v0, s[2:3] offset:28672 scale_offset  // 000000011A74: EE050002 00010015 00700000
	global_load_b32 v234, v0, s[2:3] offset:28800 scale_offset // 000000011A80: EE050002 000100EA 00708000
	global_load_b32 v245, v0, s[2:3] offset:28928 scale_offset // 000000011A8C: EE050002 000100F5 00710000
	v_xad_u32 v2, v243, v132, v2                               // 000000011A98: D6450002 040B09F3
	s_clause 0x2                                               // 000000011AA0: BF850002
	global_load_b32 v132, v0, s[2:3] offset:48384 scale_offset // 000000011AA4: EE050002 00010084 00BD0000
	global_load_b32 v243, v0, s[2:3] offset:48512 scale_offset // 000000011AB0: EE050002 000100F3 00BD8000
	global_load_b32 v255, v0, s[2:3] offset:48640 scale_offset // 000000011ABC: EE050002 000100FF 00BE0000
	v_xad_u32 v2, v130, v42, v2                                // 000000011AC8: D6450002 040A5582
	s_set_vgpr_msb 1                                           // 000000011AD0: BF860001
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_3) | instid1(VALU_DEP_2)// 000000011AD4: BF870141
	v_xad_u32 v2, v13 /*v269*/, v250, v2                       // 000000011AD8: D6450002 040BF50D
	s_set_vgpr_msb 0x44                                        // 000000011AE0: BF860044
	v_lshrrev_b32_e32 v13 /*v269*/, 3, v12 /*v268*/            // 000000011AE4: 321A1883
	s_set_vgpr_msb 5                                           // 000000011AE8: BF860005
	v_xad_u32 v2, v28 /*v284*/, v9 /*v265*/, v2                // 000000011AEC: D6450002 040A131C
	s_set_vgpr_msb 0x44                                        // 000000011AF4: BF860044
	v_lshrrev_b32_e32 v28 /*v284*/, 4, v27 /*v283*/            // 000000011AF8: 32383684
	s_set_vgpr_msb 5                                           // 000000011AFC: BF860005
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000011B00: BF8700A2
	v_xad_u32 v2, v13 /*v269*/, v22 /*v278*/, v2               // 000000011B04: D6450002 040A2D0D
	s_set_vgpr_msb 1                                           // 000000011B0C: BF860001
	v_xad_u32 v2, v28 /*v284*/, v44, v2                        // 000000011B10: D6450002 040A591C
	v_mul_lo_u32 v44, 0xa8, v203                               // 000000011B18: D72C002C 000396FF 000000A8
	s_set_vgpr_msb 0                                           // 000000011B24: BF860000
	s_delay_alu instid0(VALU_DEP_2)                            // 000000011B28: BF870002
	v_xad_u32 v2, v14, v180, v2                                // 000000011B2C: D6450002 040B690E
	s_wait_loadcnt 0x1e                                        // 000000011B34: BFC0001E
	s_set_vgpr_msb 4                                           // 000000011B38: BF860004
	v_mul_lo_u32 v180, 0xa9, v49 /*v305*/                      // 000000011B3C: D72C00B4 000262FF 000000A9
	global_load_b32 v14, v0, s[2:3] offset:29696 scale_offset  // 000000011B48: EE050002 0001000E 00740000
	s_set_vgpr_msb 0                                           // 000000011B54: BF860000
	v_xad_u32 v2, v27, v131, v2                                // 000000011B58: D6450002 040B071B
	s_wait_loadcnt 0x1d                                        // 000000011B60: BFC0001D
	s_set_vgpr_msb 4                                           // 000000011B64: BF860004
	v_mul_lo_u32 v131, 0xaa, v8 /*v264*/                       // 000000011B68: D72C0083 000210FF 000000AA
	global_load_b32 v27, v0, s[2:3] offset:29824 scale_offset  // 000000011B74: EE050002 0001001B 00748000
	s_set_vgpr_msb 0                                           // 000000011B80: BF860000
	v_xad_u32 v2, v5, v44, v2                                  // 000000011B84: D6450002 040A5905
	s_set_vgpr_msb 4                                           // 000000011B8C: BF860004
	v_mul_lo_u32 v5, 0xab, v51 /*v307*/                        // 000000011B90: D72C0005 000266FF 000000AB
	s_wait_loadcnt 0x1d                                        // 000000011B9C: BFC0001D
	s_set_vgpr_msb 0                                           // 000000011BA0: BF860000
	v_mul_lo_u32 v24, 0xb1, v24                                // 000000011BA4: D72C0018 000230FF 000000B1
	v_xad_u32 v2, v52, v180, v2                                // 000000011BB0: D6450002 040B6934
	v_lshrrev_b32_e32 v52, 1, v120                             // 000000011BB8: 3268F081
	s_wait_loadcnt 0x1c                                        // 000000011BBC: BFC0001C
	v_mul_lo_u32 v37, 0xb2, v37                                // 000000011BC0: D72C0025 00024AFF 000000B2
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000011BCC: BF870123
	v_xad_u32 v2, v65, v131, v2                                // 000000011BD0: D6450002 040B0741
	v_lshrrev_b32_e32 v65, 2, v165                             // 000000011BD8: 32834A82
	v_xad_u32 v2, v74, v5, v2                                  // 000000011BDC: D6450002 040A0B4A
	v_mul_lo_u32 v74, 0xee, v229                               // 000000011BE4: D72C004A 0003CAFF 000000EE
	v_lshrrev_b32_e32 v5, 3, v5                                // 000000011BF0: 320A0A83
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 000000011BF4: BF8701B3
	v_xad_u32 v2, v52, v46, v2                                 // 000000011BF8: D6450002 040A5D34
	v_mul_lo_u32 v46, 0xaf, v205                               // 000000011C00: D72C002E 00039AFF 000000AF
	v_lshrrev_b32_e32 v52, 4, v138                             // 000000011C0C: 32691484
	v_xad_u32 v2, v15, v197, v2                                // 000000011C10: D6450002 040B8B0F
	v_mul_lo_u32 v15, 0xb0, v206                               // 000000011C18: D72C000F 00039CFF 000000B0
	s_delay_alu instid0(VALU_DEP_2)                            // 000000011C24: BF870002
	v_xad_u32 v2, v16, v140, v2                                // 000000011C28: D6450002 040B1910
	global_load_b32 v16, v0, s[2:3] offset:30720 scale_offset  // 000000011C30: EE050002 00010010 00780000
	s_set_vgpr_msb 4                                           // 000000011C3C: BF860004
	v_mul_lo_u32 v140, 0x13b, v36 /*v292*/                     // 000000011C40: D72C008C 000248FF 0000013B
	s_set_vgpr_msb 0                                           // 000000011C4C: BF860000
	v_xad_u32 v2, v52, v46, v2                                 // 000000011C50: D6450002 040A5D34
	v_lshrrev_b32_e32 v52, 1, v81                              // 000000011C58: 3268A281
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_4)// 000000011C5C: BF870212
	v_xad_u32 v2, v160, v15, v2                                // 000000011C60: D6450002 040A1FA0
	v_dual_lshrrev_b32 v15, 4, v15 :: v_dual_lshrrev_b32 v160, 4, v140// 000000011C68: CF555084 000F0084 A0008C0F
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000011C74: BF870122
	v_xad_u32 v2, v52, v24, v2                                 // 000000011C78: D6450002 040A3134
	v_dual_lshrrev_b32 v52, 3, v154 :: v_dual_lshrrev_b32 v154, 3, v111// 000000011C80: CF555083 009A0083 9A006F34
	v_xad_u32 v2, v65, v37, v2                                 // 000000011C8C: D6450002 040A4B41
	v_mul_lo_u32 v65, 0xc5, v99                                // 000000011C94: D72C0041 0002C6FF 000000C5
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000011CA0: BF870122
	v_xad_u32 v2, v52, v49, v2                                 // 000000011CA4: D6450002 040A6334
	v_mul_lo_u32 v49, 0xb6, v210                               // 000000011CAC: D72C0031 0003A4FF 000000B6
	v_xad_u32 v2, v28, v199, v2                                // 000000011CB8: D6450002 040B8F1C
	v_mul_lo_u32 v28, 0xb7, v211                               // 000000011CC0: D72C001C 0003A6FF 000000B7
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000011CCC: BF870122
	v_xad_u32 v2, v30, v157, v2                                // 000000011CD0: D6450002 040B3B1E
	v_mul_lo_u32 v30, 0xb8, v212                               // 000000011CD8: D72C001E 0003A8FF 000000B8
	v_xad_u32 v2, v31, v49, v2                                 // 000000011CE4: D6450002 040A631F
	s_wait_loadcnt 0x1c                                        // 000000011CEC: BFC0001C
	v_mul_lo_u32 v31, 0xb9, v47                                // 000000011CF0: D72C001F 00025EFF 000000B9
	global_load_b32 v47, v0, s[2:3] offset:34944 scale_offset  // 000000011CFC: EE050002 0001002F 00888000
	v_xad_u32 v2, v33, v28, v2                                 // 000000011D08: D6450002 040A3921
	v_lshrrev_b32_e32 v33, 4, v90                              // 000000011D10: 3242B484
	v_mul_lo_u32 v90, 0xf5, v235                               // 000000011D14: D72C005A 0003D6FF 000000F5
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 000000011D20: BF8701B3
	v_xad_u32 v2, v3, v30, v2                                  // 000000011D24: D6450002 040A3D03
	v_lshrrev_b32_e32 v3, 1, v25                               // 000000011D2C: 32063281
	v_mul_lo_u32 v25, 0xbd, v214                               // 000000011D30: D72C0019 0003ACFF 000000BD
	v_xad_u32 v2, v33, v31, v2                                 // 000000011D3C: D6450002 040A3F21
	v_dual_lshrrev_b32 v33, 2, v42 :: v_dual_lshrrev_b32 v42, 3, v44// 000000011D44: CF555082 002A0083 2A002C21
	v_lshrrev_b32_e32 v44, 4, v46                              // 000000011D50: 32585C84
	v_mul_lo_u32 v46, 0xc0, v217                               // 000000011D54: D72C002E 0003B2FF 000000C0
	s_delay_alu instid0(VALU_DEP_4) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 000000011D60: BF870134
	v_xad_u32 v2, v141, v48, v2                                // 000000011D64: D6450002 040A618D
	s_wait_loadcnt 0x1c                                        // 000000011D6C: BFC0001C
	v_mul_lo_u32 v48, 0xd2, v125                               // 000000011D70: D72C0030 0002FAFF 000000D2
	v_xad_u32 v2, v3, v187, v2                                 // 000000011D7C: D6450002 040B7703
	v_mul_lo_u32 v3, 0xbe, v215                                // 000000011D84: D72C0003 0003AEFF 000000BE
	s_wait_loadcnt 0x1b                                        // 000000011D90: BFC0001B
	v_mul_lo_u32 v4, 0xd9, v4                                  // 000000011D94: D72C0004 000208FF 000000D9
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000011DA0: BF870123
	v_xad_u32 v2, v33, v175, v2                                // 000000011DA4: D6450002 040B5F21
	v_mul_lo_u32 v33, 0xbf, v216                               // 000000011DAC: D72C0021 0003B0FF 000000BF
	v_xad_u32 v2, v42, v25, v2                                 // 000000011DB8: D6450002 040A332A
	v_mul_lo_u32 v42, 0xc4, v98                                // 000000011DC0: D72C002A 0002C4FF 000000C4
	v_dual_lshrrev_b32 v25, 1, v25 :: v_dual_lshrrev_b32 v98, 4, v90// 000000011DCC: CF555081 00190084 62005A19
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 000000011DD8: BF8701B3
	v_xad_u32 v2, v44, v3, v2                                  // 000000011DDC: D6450002 040A072C
	v_mul_lo_u32 v44, 0xcb, v198                               // 000000011DE4: D72C002C 00038CFF 000000CB
	v_lshrrev_b32_e32 v3, 1, v3                                // 000000011DF0: 32060681
	v_xad_u32 v2, v49, v33, v2                                 // 000000011DF4: D6450002 040A4331
	v_lshrrev_b32_e32 v49, 2, v42                              // 000000011DFC: 32625482
	s_delay_alu instid0(VALU_DEP_2)                            // 000000011E00: BF870002
	v_xad_u32 v2, v25, v46, v2                                 // 000000011E04: D6450002 040A5D19
	global_load_b32 v25, v0, s[2:3] offset:35840 scale_offset  // 000000011E0C: EE050002 00010019 008C0000
	s_wait_loadcnt 0x18                                        // 000000011E18: BFC00018
	v_mul_lo_u32 v36, 0x10a, v36                               // 000000011E1C: D72C0024 000248FF 0000010A
	v_xad_u32 v2, v49, v51, v2                                 // 000000011E28: D6450002 040A6731
	v_mul_lo_u32 v49, 0xe0, v224                               // 000000011E30: D72C0031 0003C0FF 000000E0
	v_lshrrev_b32_e32 v52, 3, v44                              // 000000011E3C: 32685883
	v_lshrrev_b32_e32 v51, 4, v48                              // 000000011E40: 32666084
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_3)// 000000011E44: BF870193
	v_dual_lshrrev_b32 v120, 2, v36 :: v_dual_lshrrev_b32 v81, 1, v49// 000000011E48: CF555082 00240081 51003178
	v_xad_u32 v2, v52, v96, v2                                 // 000000011E54: D6450002 040AC134
	v_mul_lo_u32 v52, 0xe7, v227                               // 000000011E5C: D72C0034 0003C6FF 000000E7
	s_delay_alu instid0(VALU_DEP_2)                            // 000000011E68: BF870002
	v_xad_u32 v2, v51, v97, v2                                 // 000000011E6C: D6450002 040AC333
	v_mul_lo_u32 v51, 0xc6, v100                               // 000000011E74: D72C0033 0002C8FF 000000C6
	s_set_vgpr_msb 4                                           // 000000011E80: BF860004
	v_mul_lo_u32 v97, 0x103, v29 /*v285*/                      // 000000011E84: D72C0061 00023AFF 00000103
	s_wait_loadcnt 0x17                                        // 000000011E90: BFC00017
	s_set_vgpr_msb 0                                           // 000000011E94: BF860000
	v_mul_lo_u32 v100, 0x111, v174                             // 000000011E98: D72C0064 00035CFF 00000111
	s_set_vgpr_msb 4                                           // 000000011EA4: BF860004
	v_mul_lo_u32 v174, 0x15e, v18 /*v274*/                     // 000000011EA8: D72C00AE 000224FF 0000015E
	s_set_vgpr_msb 0                                           // 000000011EB4: BF860000
	v_xad_u32 v2, v4, v42, v2                                  // 000000011EB8: D6450002 040A5504
	v_mul_lo_u32 v42, 0xc7, v101                               // 000000011EC0: D72C002A 0002CAFF 000000C7
	v_lshrrev_b32_e32 v96, 2, v52                              // 000000011ECC: 32C06882
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000011ED0: BF870123
	v_xad_u32 v2, v81, v65, v2                                 // 000000011ED4: D6450002 040A8351
	v_dual_lshrrev_b32 v81, 3, v74 :: v_dual_lshrrev_b32 v101, 1, v97// 000000011EDC: CF555083 004A0081 65006151
	v_xad_u32 v2, v96, v51, v2                                 // 000000011EE8: D6450002 040A6760
	v_mul_lo_u32 v96, 0xfc, v105                               // 000000011EF0: D72C0060 0002D2FF 000000FC
	v_mul_lo_u32 v105, 0x118, v244                             // 000000011EFC: D72C0069 0003E8FF 00000118
	v_lshrrev_b32_e32 v125, 3, v100                            // 000000011F08: 32FAC883
	s_delay_alu instid0(VALU_DEP_4)                            // 000000011F0C: BF870004
	v_xad_u32 v2, v81, v42, v2                                 // 000000011F10: D6450002 040A5551
	global_load_b32 v81, v0, s[2:3] offset:42112 scale_offset  // 000000011F18: EE050002 00010051 00A48000
	v_xad_u32 v2, v98, v54, v2                                 // 000000011F24: D6450002 040A6D62
	s_clause 0x2                                               // 000000011F2C: BF850002
	global_load_b32 v54, v0, s[2:3] offset:35072 scale_offset  // 000000011F30: EE050002 00010036 00890000
	global_load_b32 v98, v0, s[2:3] offset:35200 scale_offset  // 000000011F3C: EE050002 00010062 00898000
	global_load_b32 v99, v0, s[2:3] offset:43008 scale_offset  // 000000011F48: EE050002 00010063 00A80000
	v_lshrrev_b32_e32 v138, 4, v105                            // 000000011F54: 3314D284
	v_xad_u32 v2, v96, v40, v2                                 // 000000011F58: D6450002 040A5160
	v_mul_lo_u32 v40, 0xcc, v201                               // 000000011F60: D72C0028 000392FF 000000CC
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 000000011F6C: BF8701B2
	v_xad_u32 v2, v101, v133, v2                               // 000000011F70: D6450002 040B0B65
	v_mul_lo_u32 v101, 0xcd, v207                              // 000000011F78: D72C0065 00039EFF 000000CD
	v_mul_lo_u32 v133, 0x126, v251                             // 000000011F84: D72C0085 0003F6FF 00000126
	v_xad_u32 v2, v120, v44, v2                                // 000000011F90: D6450002 040A5978
	v_mul_lo_u32 v44, 0xce, v208                               // 000000011F98: D72C002C 0003A0FF 000000CE
	v_mul_lo_u32 v120, 0x11f, v247                             // 000000011FA4: D72C0078 0003EEFF 0000011F
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_3) | instid1(VALU_DEP_2)// 000000011FB0: BF870143
	v_xad_u32 v2, v125, v40, v2                                // 000000011FB4: D6450002 040A517D
	s_set_vgpr_msb 4                                           // 000000011FBC: BF860004
	v_mul_lo_u32 v125, 0x12d, v0 /*v256*/                      // 000000011FC0: D72C007D 000200FF 0000012D
	s_set_vgpr_msb 0                                           // 000000011FCC: BF860000
	v_xad_u32 v2, v138, v101, v2                               // 000000011FD0: D6450002 040ACB8A
	v_lshrrev_b32_e32 v138, 1, v133                            // 000000011FD8: 33150A81
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_4)// 000000011FDC: BF870212
	v_xad_u32 v2, v120, v44, v2                                // 000000011FE0: D6450002 040A5978
	v_lshrrev_b32_e32 v141, 2, v125                            // 000000011FE8: 331AFA82
	s_wait_loadcnt 0x17                                        // 000000011FEC: BFC00017
	v_mul_lo_u32 v157, 0x142, v192                             // 000000011FF0: D72C009D 000380FF 00000142
	s_delay_alu instid0(VALU_DEP_3)                            // 000000011FFC: BF870003
	v_xad_u32 v2, v138, v55, v2                                // 000000012000: D6450002 040A6F8A
	s_clause 0x1                                               // 000000012008: BF850001
	global_load_b32 v55, v0, s[2:3] offset:42240 scale_offset  // 00000001200C: EE050002 00010037 00A50000
	global_load_b32 v138, v0, s[2:3] offset:42368 scale_offset // 000000012018: EE050002 0001008A 00A58000
	s_wait_loadcnt 0x18                                        // 000000012024: BFC00018
	v_mul_lo_u32 v159, 0x149, v159                             // 000000012028: D72C009F 00033EFF 00000149
	v_xad_u32 v2, v141, v218, v2                               // 000000012034: D6450002 040BB58D
	v_mul_lo_u32 v141, 0xd3, v181                              // 00000001203C: D72C008D 00036AFF 000000D3
	v_lshrrev_b32_e32 v181, 4, v174                            // 000000012048: 336B5C84
	s_delay_alu instid0(VALU_DEP_3)                            // 00000001204C: BF870003
	v_xad_u32 v2, v154, v129, v2                               // 000000012050: D6450002 040B039A
	s_set_vgpr_msb 4                                           // 000000012058: BF860004
	v_mul_lo_u32 v129, 0x150, v10 /*v266*/                     // 00000001205C: D72C0081 000214FF 00000150
	s_set_vgpr_msb 0                                           // 000000012068: BF860000
	v_mul_lo_u32 v154, 0xd4, v182                              // 00000001206C: D72C009A 00036CFF 000000D4
	v_xad_u32 v2, v160, v48, v2                                // 000000012078: D6450002 040A61A0
	v_mul_lo_u32 v48, 0xd5, v184                               // 000000012080: D72C0030 000370FF 000000D5
	s_set_vgpr_msb 4                                           // 00000001208C: BF860004
	v_mul_lo_u32 v160, 0x157, v14 /*v270*/                     // 000000012090: D72C00A0 00021CFF 00000157
	s_set_vgpr_msb 0                                           // 00000001209C: BF860000
	v_lshrrev_b32_e32 v165, 1, v159                            // 0000000120A0: 334B3E81
	v_xad_u32 v2, v157, v141, v2                               // 0000000120A4: D6450002 040B1B9D
	v_lshrrev_b32_e32 v175, 2, v129                            // 0000000120AC: 335F0282
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 0000000120B0: BF870122
	v_xad_u32 v2, v165, v154, v2                               // 0000000120B4: D6450002 040B35A5
	v_lshrrev_b32_e32 v165, 3, v160                            // 0000000120BC: 334B4083
	v_xad_u32 v2, v175, v48, v2                                // 0000000120C0: D6450002 040A61AF
	s_set_vgpr_msb 4                                           // 0000000120C8: BF860004
	v_mul_lo_u32 v175, 0x165, v23 /*v279*/                     // 0000000120CC: D72C00AF 00022EFF 00000165
	s_wait_loadcnt 0x17                                        // 0000000120D8: BFC00017
	s_set_vgpr_msb 0                                           // 0000000120DC: BF860000
	v_mul_lo_u32 v39, 0x143, v39                               // 0000000120E0: D72C0027 00024EFF 00000143
	v_xad_u32 v2, v165, v58, v2                                // 0000000120EC: D6450002 040A75A5
	v_mul_lo_u32 v58, 0x173, v176                              // 0000000120F4: D72C003A 000360FF 00000173
	s_wait_loadcnt 0x14                                        // 000000012100: BFC00014
	v_mul_lo_u32 v176, 0xda, v183                              // 000000012104: D72C00B0 00036EFF 000000DA
	v_lshrrev_b32_e32 v182, 1, v147                            // 000000012110: 336D2681
	s_wait_loadcnt 0x13                                        // 000000012114: BFC00013
	v_mul_lo_u32 v183, 0xdb, v196                              // 000000012118: D72C00B7 000388FF 000000DB
	v_xad_u32 v2, v181, v220, v2                               // 000000012124: D6450002 040BB9B5
	s_wait_loadcnt 0x12                                        // 00000001212C: BFC00012
	v_mul_lo_u32 v181, 0x17a, v209                             // 000000012130: D72C00B5 0003A2FF 0000017A
	global_load_b32 v165, v0, s[2:3] offset:35968 scale_offset // 00000001213C: EE050002 000100A5 008C8000
	v_xad_u32 v2, v175, v91, v2                                // 000000012148: D6450002 040AB7AF
	global_load_b32 v91, v0, s[2:3] offset:36096 scale_offset  // 000000012150: EE050002 0001005B 008D0000
	v_lshrrev_b32_e32 v184, 2, v58                             // 00000001215C: 33707482
	v_xad_u32 v2, v182, v4, v2                                 // 000000012160: D6450002 040A09B6
	s_wait_loadcnt 0x13                                        // 000000012168: BFC00013
	v_mul_lo_u32 v4, 0xdc, v221                                // 00000001216C: D72C0004 0003BAFF 000000DC
	v_lshrrev_b32_e32 v182, 3, v181                            // 000000012178: 336D6A83
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000001217C: BF870093
	v_xad_u32 v2, v184, v176, v2                               // 000000012180: D6450002 040B61B8
	v_xad_u32 v2, v182, v183, v2                               // 000000012188: D6450002 040B6FB6
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 000000012190: BF8701B1
	v_xad_u32 v2, v6, v4, v2                                   // 000000012194: D6450002 040A0906
	v_lshrrev_b32_e32 v6, 1, v29                               // 00000001219C: 320C3A81
	v_dual_lshrrev_b32 v29, 3, v53 :: v_dual_lshrrev_b32 v53, 4, v66// 0000000121A0: CF555083 00350084 3500421D
	v_xad_u32 v2, v17, v59, v2                                 // 0000000121AC: D6450002 040A7711
	v_lshrrev_b32_e32 v17, 2, v41                              // 0000000121B4: 32225282
	s_wait_loadcnt 0x12                                        // 0000000121B8: BFC00012
	v_mul_lo_u32 v21, 0xe1, v21                                // 0000000121BC: D72C0015 00022AFF 000000E1
	s_wait_loadcnt 0x11                                        // 0000000121C8: BFC00011
	v_mul_lo_u32 v41, 0xe2, v234                               // 0000000121CC: D72C0029 0003D4FF 000000E2
	v_lshrrev_b32_e32 v59, 1, v82                              // 0000000121D8: 3276A481
	v_xad_u32 v2, v6, v219, v2                                 // 0000000121DC: D6450002 040BB706
	global_load_b32 v6, v0, s[2:3] offset:36864 scale_offset   // 0000000121E4: EE050002 00010006 00900000
	v_xad_u32 v2, v17, v185, v2                                // 0000000121F0: D6450002 040B7311
	global_load_b32 v17, v0, s[2:3] offset:36992 scale_offset  // 0000000121F8: EE050002 00010011 00908000
	v_xad_u32 v2, v29, v49, v2                                 // 000000012204: D6450002 040A631D
	s_wait_loadcnt 0x12                                        // 00000001220C: BFC00012
	v_mul_lo_u32 v29, 0xe3, v245                               // 000000012210: D72C001D 0003EAFF 000000E3
	v_lshrrev_b32_e32 v49, 1, v121                             // 00000001221C: 3262F281
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012220: BF870123
	v_xad_u32 v2, v53, v21, v2                                 // 000000012224: D6450002 040A2B35
	v_lshrrev_b32_e32 v53, 2, v127                             // 00000001222C: 326AFE82
	v_xad_u32 v2, v75, v41, v2                                 // 000000012230: D6450002 040A534B
	s_delay_alu instid0(VALU_DEP_1)                            // 000000012238: BF870001
	v_xad_u32 v2, v49, v29, v2                                 // 00000001223C: D6450002 040A3B31
	v_lshrrev_b32_e32 v49, 3, v62                              // 000000012244: 32627C83
	s_set_vgpr_msb 4                                           // 000000012248: BF860004
	v_mul_lo_u32 v62, 0x106, v34 /*v290*/                      // 00000001224C: D72C003E 000244FF 00000106
	s_set_vgpr_msb 0                                           // 000000012258: BF860000
	v_xad_u32 v2, v53, v60, v2                                 // 00000001225C: D6450002 040A7935
	v_lshrrev_b32_e32 v53, 4, v85                              // 000000012264: 326AAA84
	v_mul_lo_u32 v60, 0x127, v252                              // 000000012268: D72C003C 0003F8FF 00000127
	s_wait_loadcnt 0xe                                         // 000000012274: BFC0000E
	v_mul_lo_u32 v14, 0xe9, v14                                // 000000012278: D72C000E 00021CFF 000000E9
	v_xad_u32 v2, v49, v222, v2                                // 000000012284: D6450002 040BBD31
	v_mul_lo_u32 v49, 0xe8, v228                               // 00000001228C: D72C0031 0003C8FF 000000E8
	s_wait_loadcnt 0xd                                         // 000000012298: BFC0000D
	v_mul_lo_u32 v27, 0xea, v27                                // 00000001229C: D72C001B 000236FF 000000EA
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_3) | instid1(VALU_DEP_2)// 0000000122A8: BF870143
	v_xad_u32 v2, v53, v89, v2                                 // 0000000122AC: D6450002 040AB335
	global_load_b32 v53, v0, s[2:3] offset:37888 scale_offset  // 0000000122B4: EE050002 00010035 00940000
	v_xad_u32 v2, v161, v52, v2                                // 0000000122C0: D6450002 040A69A1
	v_lshrrev_b32_e32 v52, 2, v166                             // 0000000122C8: 32694C82
	v_xad_u32 v2, v59, v49, v2                                 // 0000000122CC: D6450002 040A633B
	v_lshrrev_b32_e32 v59, 3, v171                             // 0000000122D4: 32775683
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 0000000122D8: BF870122
	v_xad_u32 v2, v52, v14, v2                                 // 0000000122DC: D6450002 040A1D34
	v_dual_lshrrev_b32 v52, 4, v136 :: v_dual_lshrrev_b32 v14, 2, v14// 0000000122E4: CF555084 00880082 0E000E34
	v_xad_u32 v2, v59, v27, v2                                 // 0000000122F0: D6450002 040A373B
	v_lshrrev_b32_e32 v59, 3, v139                             // 0000000122F8: 32771683
	s_delay_alu instid0(VALU_DEP_2)                            // 0000000122FC: BF870002
	v_xad_u32 v2, v52, v61, v2                                 // 000000012300: D6450002 040A7B34
	v_lshrrev_b32_e32 v52, 1, v63                              // 000000012308: 32687E81
	s_set_vgpr_msb 4                                           // 00000001230C: BF860004
	v_mul_lo_u32 v63, 0x13c, v40 /*v296*/                      // 000000012310: D72C003F 000250FF 0000013C
	s_set_vgpr_msb 0                                           // 00000001231C: BF860000
	v_xad_u32 v2, v137, v8, v2                                 // 000000012320: D6450002 040A1189
	v_mul_lo_u32 v8, 0xef, v230                                // 000000012328: D72C0008 0003CCFF 000000EF
	v_lshrrev_b32_e32 v21, 1, v21                              // 000000012334: 322A2A81
	s_wait_loadcnt 0xd                                         // 000000012338: BFC0000D
	v_mul_lo_u32 v16, 0xf1, v16                                // 00000001233C: D72C0010 000220FF 000000F1
	v_xad_u32 v2, v52, v186, v2                                // 000000012348: D6450002 040B7534
	v_mul_lo_u32 v52, 0xf0, v231                               // 000000012350: D72C0034 0003CEFF 000000F0
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000001235C: BF870122
	v_xad_u32 v2, v26, v74, v2                                 // 000000012360: D6450002 040A951A
	v_lshrrev_b32_e32 v26, 4, v88                              // 000000012368: 3234B084
	v_xad_u32 v2, v59, v8, v2                                  // 00000001236C: D6450002 040A113B
	v_dual_lshrrev_b32 v59, 2, v250 :: v_dual_lshrrev_b32 v8, 3, v8// 000000012374: CF555082 00FA0083 0800083B
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012380: BF870122
	v_xad_u32 v2, v26, v52, v2                                 // 000000012384: D6450002 040A691A
	v_lshrrev_b32_e32 v26, 1, v213                             // 00000001238C: 3235AA81
	v_xad_u32 v2, v158, v16, v2                                // 000000012390: D6450002 040A219E
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012398: BF870121
	v_xad_u32 v2, v26, v64, v2                                 // 00000001239C: D6450002 040A811A
	v_lshrrev_b32_e32 v26, 3, v180                             // 0000000123A4: 32356883
	v_xad_u32 v2, v59, v232, v2                                // 0000000123A8: D6450002 040BD13B
	v_mul_lo_u32 v59, 0xf6, v236                               // 0000000123B0: D72C003B 0003D8FF 000000F6
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_3) | instid1(VALU_DEP_3)// 0000000123BC: BF8701C2
	v_xad_u32 v2, v26, v189, v2                                // 0000000123C0: D6450002 040B7B1A
	v_mul_lo_u32 v26, 0xf7, v237                               // 0000000123C8: D72C001A 0003DAFF 000000F7
	s_wait_loadcnt 0xc                                         // 0000000123D4: BFC0000C
	v_mul_lo_u32 v47, 0x112, v47                               // 0000000123D8: D72C002F 00025EFF 00000112
	v_xad_u32 v2, v15, v90, v2                                 // 0000000123E4: D6450002 040AB50F
	v_mul_lo_u32 v15, 0xf8, v238                               // 0000000123EC: D72C000F 0003DCFF 000000F8
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 0000000123F8: BF870122
	v_xad_u32 v2, v28, v59, v2                                 // 0000000123FC: D6450002 040A771C
	v_dual_lshrrev_b32 v28, 2, v65 :: v_dual_lshrrev_b32 v65, 4, v63// 000000012404: CF555082 00410084 41003F1C
	v_xad_u32 v2, v3, v26, v2                                  // 000000012410: D6450002 040A3503
	v_dual_lshrrev_b32 v3, 3, v40 :: v_dual_lshrrev_b32 v40, 2, v49// 000000012418: CF555083 00280082 28003103
	v_dual_lshrrev_b32 v49, 4, v59 :: v_dual_lshrrev_b32 v26, 4, v26// 000000012424: CF555084 003B0084 1A001A31
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012430: BF870123
	v_xad_u32 v2, v28, v15, v2                                 // 000000012434: D6450002 040A1F1C
	v_lshrrev_b32_e32 v28, 4, v141                             // 00000001243C: 32391A84
	v_xad_u32 v2, v3, v67, v2                                  // 000000012440: D6450002 040A8703
	v_mul_lo_u32 v3, 0xfd, v106                                // 000000012448: D72C0003 0002D4FF 000000FD
	s_set_vgpr_msb 4                                           // 000000012454: BF860004
	v_mul_lo_u32 v67, 0x158, v15 /*v271*/                      // 000000012458: D72C0043 00021EFF 00000158
	s_set_vgpr_msb 0                                           // 000000012464: BF860000
	v_xad_u32 v2, v28, v103, v2                                // 000000012468: D6450002 040ACF1C
	v_mul_lo_u32 v28, 0xfe, v107                               // 000000012470: D72C001C 0002D6FF 000000FE
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000001247C: BF870092
	v_xad_u32 v2, v176, v104, v2                               // 000000012480: D6450002 040AD1B0
	v_xad_u32 v2, v21, v96, v2                                 // 000000012488: D6450002 040AC115
	v_mul_lo_u32 v21, 0xff, v108                               // 000000012490: D72C0015 0002D8FF 000000FF
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_3) | instid1(VALU_DEP_2)// 00000001249C: BF870142
	v_xad_u32 v2, v40, v3, v2                                  // 0000000124A0: D6450002 040A0728
	s_set_vgpr_msb 4                                           // 0000000124A8: BF860004
	v_mul_lo_u32 v40, 0x104, v32 /*v288*/                      // 0000000124AC: D72C0028 000240FF 00000104
	s_set_vgpr_msb 0                                           // 0000000124B8: BF860000
	v_xad_u32 v2, v8, v28, v2                                  // 0000000124BC: D6450002 040A3908
	v_mul_lo_u32 v8, 0x10b, v38                                // 0000000124C4: D72C0008 00024CFF 0000010B
	global_load_b32 v38, v0, s[2:3] offset:43136 scale_offset  // 0000000124D0: EE050002 00010026 00A88000
	s_wait_loadcnt 0xc                                         // 0000000124DC: BFC0000C
	v_mul_lo_u32 v25, 0x119, v25                               // 0000000124E0: D72C0019 000232FF 00000119
	v_xad_u32 v2, v49, v21, v2                                 // 0000000124EC: D6450002 040A2B31
	v_lshrrev_b32_e32 v49, 1, v40                              // 0000000124F4: 32625081
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_4) | instid1(VALU_DEP_2)// 0000000124F8: BF870152
	v_xad_u32 v2, v3, v69, v2                                  // 0000000124FC: D6450002 040A8B03
	global_load_b32 v3, v0, s[2:3] offset:44032 scale_offset   // 000000012504: EE050002 00010003 00AC0000
	v_dual_lshrrev_b32 v59, 2, v8 :: v_dual_lshrrev_b32 v61, 4, v25// 000000012510: CF555082 00080084 3D00193B
	v_xad_u32 v2, v49, v239, v2                                // 00000001251C: D6450002 040BDF31
	v_lshrrev_b32_e32 v49, 3, v47                              // 000000012524: 32625E83
	v_xad_u32 v2, v59, v22, v2                                 // 000000012528: D6450002 040A2D3B
	s_set_vgpr_msb 4                                           // 000000012530: BF860004
	v_mul_lo_u32 v22, 0x105, v33 /*v289*/                      // 000000012534: D72C0016 000242FF 00000105
	s_set_vgpr_msb 0                                           // 000000012540: BF860000
	v_mul_lo_u32 v59, 0x120, v248                              // 000000012544: D72C003B 0003F0FF 00000120
	v_xad_u32 v2, v49, v97, v2                                 // 000000012550: D6450002 040AC331
	s_set_vgpr_msb 4                                           // 000000012558: BF860004
	v_mul_lo_u32 v49, 0x12e, v1 /*v257*/                       // 00000001255C: D72C0031 000202FF 0000012E
	s_set_vgpr_msb 0                                           // 000000012568: BF860000
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 00000001256C: BF8701B2
	v_xad_u32 v2, v61, v40, v2                                 // 000000012570: D6450002 040A513D
	v_mul_lo_u32 v40, 0x135, v112                              // 000000012578: D72C0028 0002E0FF 00000135
	v_lshrrev_b32_e32 v61, 1, v60                              // 000000012584: 327A7881
	v_xad_u32 v2, v59, v22, v2                                 // 000000012588: D6450002 040A2D3B
	v_lshrrev_b32_e32 v64, 2, v49                              // 000000012590: 32806282
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012594: BF870122
	v_xad_u32 v2, v61, v62, v2                                 // 000000012598: D6450002 040A7D3D
	v_lshrrev_b32_e32 v61, 3, v40                              // 0000000125A0: 327A5083
	v_xad_u32 v2, v64, v71, v2                                 // 0000000125A4: D6450002 040A8F40
	s_wait_loadcnt 0xc                                         // 0000000125AC: BFC0000C
	v_mul_lo_u32 v64, 0x14a, v81                               // 0000000125B0: D72C0040 0002A2FF 0000014A
	s_set_vgpr_msb 4                                           // 0000000125BC: BF860004
	v_mul_lo_u32 v71, 0x15f, v19 /*v275*/                      // 0000000125C0: D72C0047 000226FF 0000015F
	s_wait_loadcnt 0xb                                         // 0000000125CC: BFC0000B
	s_set_vgpr_msb 0                                           // 0000000125D0: BF860000
	v_mul_lo_u32 v54, 0x113, v54                               // 0000000125D4: D72C0036 00026CFF 00000113
	v_xad_u32 v2, v61, v240, v2                                // 0000000125E0: D6450002 040BE13D
	s_wait_loadcnt 0x9                                         // 0000000125E8: BFC00009
	v_mul_lo_u32 v66, 0x151, v99                               // 0000000125EC: D72C0042 0002C6FF 00000151
	global_load_b32 v61, v0, s[2:3] offset:43264 scale_offset  // 0000000125F8: EE050002 0001003D 00A90000
	v_xad_u32 v2, v65, v79, v2                                 // 000000012604: D6450002 040A9F41
	v_mul_lo_u32 v65, 0x10c, v188                              // 00000001260C: D72C0041 000378FF 0000010C
	v_dual_lshrrev_b32 v69, 1, v64 :: v_dual_lshrrev_b32 v22, 1, v22// 000000012618: CF555081 00400081 16001645
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 000000012624: BF8701B3
	v_xad_u32 v2, v39, v36, v2                                 // 000000012628: D6450002 040A4927
	v_mul_lo_u32 v36, 0x10d, v191                              // 000000012630: D72C0024 00037EFF 0000010D
	v_lshrrev_b32_e32 v74, 2, v66                              // 00000001263C: 32948482
	v_xad_u32 v2, v69, v8, v2                                  // 000000012640: D6450002 040A1145
	s_set_vgpr_msb 4                                           // 000000012648: BF860004
	v_mul_lo_u32 v69, 0x166, v24 /*v280*/                      // 00000001264C: D72C0045 000230FF 00000166
	s_set_vgpr_msb 0                                           // 000000012658: BF860000
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 00000001265C: BF8700B2
	v_xad_u32 v2, v74, v65, v2                                 // 000000012660: D6450002 040A834A
	v_mul_lo_u32 v74, 0x16d, v148                              // 000000012668: D72C004A 000328FF 0000016D
	v_lshrrev_b32_e32 v8, 3, v67                               // 000000012674: 32108683
	v_xad_u32 v2, v8, v36, v2                                  // 000000012678: D6450002 040A4908
	s_set_vgpr_msb 4                                           // 000000012680: BF860004
	v_mul_lo_u32 v8, 0x174, v44 /*v300*/                       // 000000012684: D72C0008 000258FF 00000174
	s_set_vgpr_msb 0                                           // 000000012690: BF860000
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000012694: BF870091
	v_dual_lshrrev_b32 v75, 4, v71 :: v_dual_lshrrev_b32 v79, 2, v8// 000000012698: CF555084 00470082 4F00084B
	v_xad_u32 v2, v75, v72, v2                                 // 0000000126A4: D6450002 040A914B
	v_mul_lo_u32 v72, 0x17b, v132                              // 0000000126AC: D72C0048 000308FF 0000017B
	v_lshrrev_b32_e32 v75, 1, v74                              // 0000000126B8: 32969481
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000126BC: BF870093
	v_xad_u32 v2, v69, v241, v2                                // 0000000126C0: D6450002 040BE345
	v_xad_u32 v2, v75, v190, v2                                // 0000000126C8: D6450002 040B7D4B
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_2)// 0000000126D0: BF870114
	v_lshrrev_b32_e32 v75, 3, v72                              // 0000000126D4: 32969083
	v_xad_u32 v2, v79, v100, v2                                // 0000000126D8: D6450002 040AC94F
	v_mul_lo_u32 v79, 0x114, v98                               // 0000000126E0: D72C004F 0002C4FF 00000114
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000126EC: BF870092
	v_xad_u32 v2, v75, v47, v2                                 // 0000000126F0: D6450002 040A5F4B
	v_xad_u32 v1, v1, v54, v2                                  // 0000000126F8: D6450001 040A6D01
	v_lshrrev_b32_e32 v2, 1, v32                               // 000000012700: 32044081
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012704: BF870122
	v_xad_u32 v1, v19, v79, v1                                 // 000000012708: D6450001 04069F13
	v_dual_lshrrev_b32 v19, 2, v43 :: v_dual_lshrrev_b32 v43, 1, v122// 000000012710: CF555082 002B0081 2B007A13
	v_xad_u32 v1, v2, v78, v1                                  // 00000001271C: D6450001 04069D02
	v_lshrrev_b32_e32 v2, 3, v56                               // 000000012724: 32047083
	s_wait_loadcnt 0x7                                         // 000000012728: BFC00007
	v_mul_lo_u32 v32, 0x11a, v165                              // 00000001272C: D72C0020 00034AFF 0000011A
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012738: BF870123
	v_xad_u32 v1, v19, v233, v1                                // 00000001273C: D6450001 0407D313
	v_lshrrev_b32_e32 v19, 4, v68                              // 000000012744: 32268884
	v_xad_u32 v1, v2, v164, v1                                 // 000000012748: D6450001 04074902
	global_load_b32 v2, v0, s[2:3] offset:44160 scale_offset   // 000000012750: EE050002 00010002 00AC8000
	v_xad_u32 v1, v19, v105, v1                                // 00000001275C: D6450001 0406D313
	s_wait_loadcnt 0x7                                         // 000000012764: BFC00007
	v_mul_lo_u32 v19, 0x11b, v91                               // 000000012768: D72C0013 0002B6FF 0000011B
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012774: BF870122
	v_xad_u32 v1, v76, v25, v1                                 // 000000012778: D6450001 0406334C
	v_lshrrev_b32_e32 v25, 2, v126                             // 000000012780: 3232FC82
	v_xad_u32 v1, v43, v32, v1                                 // 000000012784: D6450001 0406412B
	v_lshrrev_b32_e32 v43, 3, v124                             // 00000001278C: 3256F883
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012790: BF870122
	v_xad_u32 v1, v25, v19, v1                                 // 000000012794: D6450001 04062719
	v_lshrrev_b32_e32 v25, 4, v142                             // 00000001279C: 32331C84
	v_xad_u32 v1, v43, v86, v1                                 // 0000000127A0: D6450001 0406AD2B
	s_wait_loadcnt 0x6                                         // 0000000127A8: BFC00006
	v_mul_lo_u32 v6, 0x121, v6                                 // 0000000127AC: D72C0006 00020CFF 00000121
	v_lshrrev_b32_e32 v43, 2, v167                             // 0000000127B8: 32574E82
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_3) | instid1(VALU_DEP_1)// 0000000127BC: BF8700C3
	v_xad_u32 v1, v25, v10, v1                                 // 0000000127C0: D6450001 04061519
	v_lshrrev_b32_e32 v10, 1, v83                              // 0000000127C8: 3214A681
	global_load_b32 v25, v0, s[2:3] offset:45056 scale_offset  // 0000000127CC: EE050002 00010019 00B00000
	v_xad_u32 v1, v162, v194, v1                               // 0000000127D8: D6450001 040785A2
	v_xad_u32 v1, v10, v120, v1                                // 0000000127E0: D6450001 0406F10A
	s_wait_loadcnt 0x6                                         // 0000000127E8: BFC00006
	v_mul_lo_u32 v10, 0x122, v17                               // 0000000127EC: D72C000A 000222FF 00000122
	v_lshrrev_b32_e32 v17, 3, v172                             // 0000000127F8: 32235883
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 0000000127FC: BF870123
	v_xad_u32 v1, v43, v59, v1                                 // 000000012800: D6450001 0406772B
	v_lshrrev_b32_e32 v43, 4, v178                             // 000000012808: 32576484
	v_xad_u32 v1, v17, v6, v1                                  // 00000001280C: D6450001 04060D11
	v_dual_lshrrev_b32 v17, 1, v23 :: v_dual_lshrrev_b32 v23, 4, v92// 000000012814: CF555081 00170084 17005C11
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000012820: BF870092
	v_xad_u32 v1, v43, v10, v1                                 // 000000012824: D6450001 0406152B
	v_xad_u32 v1, v11, v87, v1                                 // 00000001282C: D6450001 0406AF0B
	v_lshrrev_b32_e32 v11, 2, v116                             // 000000012834: 3216E882
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012838: BF870122
	v_xad_u32 v1, v17, v249, v1                                // 00000001283C: D6450001 0407F311
	v_lshrrev_b32_e32 v17, 3, v80                              // 000000012844: 3222A083
	v_xad_u32 v1, v11, v195, v1                                // 000000012848: D6450001 0407870B
	v_mul_lo_u32 v11, 0x128, v253                              // 000000012850: D72C000B 0003FAFF 00000128
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 00000001285C: BF870132
	v_xad_u32 v1, v17, v133, v1                                // 000000012860: D6450001 04070B11
	s_wait_loadcnt 0x5                                         // 000000012868: BFC00005
	v_mul_lo_u32 v17, 0x129, v53                               // 00000001286C: D72C0011 00026AFF 00000129
	v_xad_u32 v1, v23, v60, v1                                 // 000000012878: D6450001 04067917
	v_lshrrev_b32_e32 v23, 1, v73                              // 000000012880: 322E9281
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_3) | instid1(VALU_DEP_2)// 000000012884: BF870142
	v_xad_u32 v1, v18, v11, v1                                 // 000000012888: D6450001 04061712
	s_set_vgpr_msb 4                                           // 000000012890: BF860004
	v_lshrrev_b32_e32 v18, 2, v9 /*v265*/                      // 000000012894: 32241282
	s_set_vgpr_msb 0                                           // 000000012898: BF860000
	v_xad_u32 v1, v23, v17, v1                                 // 00000001289C: D6450001 04062317
	v_lshrrev_b32_e32 v23, 3, v131                             // 0000000128A4: 322F0683
	s_delay_alu instid0(VALU_DEP_2)                            // 0000000128A8: BF870002
	v_xad_u32 v1, v18, v94, v1                                 // 0000000128AC: D6450001 0406BD12
	v_lshrrev_b32_e32 v18, 4, v24                              // 0000000128B4: 32243084
	s_set_vgpr_msb 4                                           // 0000000128B8: BF860004
	v_mul_lo_u32 v24, 0x130, v3 /*v259*/                       // 0000000128BC: D72C0018 000206FF 00000130
	s_set_vgpr_msb 0                                           // 0000000128C8: BF860000
	v_xad_u32 v1, v23, v254, v1                                // 0000000128CC: D6450001 0407FD17
	v_lshrrev_b32_e32 v23, 1, v33                              // 0000000128D4: 322E4281
	s_delay_alu instid0(VALU_DEP_2)                            // 0000000128D8: BF870002
	v_xad_u32 v1, v18, v193, v1                                // 0000000128DC: D6450001 04078312
	s_set_vgpr_msb 4                                           // 0000000128E4: BF860004
	v_mul_lo_u32 v18, 0x12f, v2 /*v258*/                       // 0000000128E8: D72C0012 000204FF 0000012F
	s_set_vgpr_msb 0                                           // 0000000128F4: BF860000
	v_lshrrev_b32_e32 v11, 1, v11                              // 0000000128F8: 32161681
	v_xad_u32 v1, v30, v125, v1                                // 0000000128FC: D6450001 0406FB1E
	v_lshrrev_b32_e32 v30, 2, v51                              // 000000012904: 323C6682
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012908: BF870122
	v_xad_u32 v1, v23, v49, v1                                 // 00000001290C: D6450001 04066317
	v_lshrrev_b32_e32 v23, 3, v101                             // 000000012914: 322ECA83
	v_xad_u32 v1, v30, v18, v1                                 // 000000012918: D6450001 0406251E
	v_lshrrev_b32_e32 v30, 4, v154                             // 000000012920: 323D3484
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012924: BF870122
	v_xad_u32 v1, v23, v24, v1                                 // 000000012928: D6450001 04063117
	v_lshrrev_b32_e32 v23, 1, v41                              // 000000012930: 322E5281
	v_xad_u32 v1, v30, v95, v1                                 // 000000012934: D6450001 0406BF1E
	v_lshrrev_b32_e32 v30, 3, v52                              // 00000001293C: 323C6883
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000012940: BF870092
	v_xad_u32 v1, v183, v109, v1                               // 000000012944: D6450001 0406DBB7
	v_xad_u32 v1, v23, v110, v1                                // 00000001294C: D6450001 0406DD17
	v_mul_lo_u32 v23, 0x136, v113                              // 000000012954: D72C0017 0002E2FF 00000136
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012960: BF870122
	v_xad_u32 v1, v14, v111, v1                                // 000000012964: D6450001 0406DF0E
	v_mul_lo_u32 v14, 0x137, v114                              // 00000001296C: D72C000E 0002E4FF 00000137
	v_xad_u32 v1, v30, v40, v1                                 // 000000012978: D6450001 0406511E
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012980: BF870121
	v_xad_u32 v1, v26, v23, v1                                 // 000000012984: D6450001 04062F1A
	v_lshrrev_b32_e32 v26, 2, v65                              // 00000001298C: 32348282
	v_xad_u32 v1, v28, v14, v1                                 // 000000012990: D6450001 04061D1C
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 000000012998: BF870131
	v_xad_u32 v1, v22, v102, v1                                // 00000001299C: D6450001 0406CD16
	v_lshrrev_b32_e32 v22, 3, v54                              // 0000000129A4: 322C6C83
	s_set_vgpr_msb 4                                           // 0000000129A8: BF860004
	v_xad_u32 v1, v26, v4 /*v260*/, v1                         // 0000000129AC: D6450001 0406091A
	s_set_vgpr_msb 0                                           // 0000000129B4: BF860000
	v_lshrrev_b32_e32 v26, 4, v32                              // 0000000129B8: 32344084
	v_mul_lo_u32 v32, 0x16e, v149                              // 0000000129BC: D72C0020 00032AFF 0000016E
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_3) | instid1(VALU_DEP_2)// 0000000129C8: BF870143
	v_xad_u32 v1, v22, v128, v1                                // 0000000129CC: D6450001 04070116
	s_set_vgpr_msb 4                                           // 0000000129D4: BF860004
	v_mul_lo_u32 v22, 0x13d, v41 /*v297*/                      // 0000000129D8: D72C0016 000252FF 0000013D
	s_set_vgpr_msb 0                                           // 0000000129E4: BF860000
	v_xad_u32 v1, v26, v140, v1                                // 0000000129E8: D6450001 0407191A
	s_set_vgpr_msb 4                                           // 0000000129F0: BF860004
	v_mul_lo_u32 v26, 0x13e, v42 /*v298*/                      // 0000000129F4: D72C001A 000254FF 0000013E
	s_set_vgpr_msb 0                                           // 000000012A00: BF860000
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 000000012A04: BF8701B2
	v_xad_u32 v1, v6, v63, v1                                  // 000000012A08: D6450001 04067F06
	v_lshrrev_b32_e32 v6, 2, v18                               // 000000012A10: 320C2482
	v_mul_lo_u32 v18, 0x14b, v55                               // 000000012A14: D72C0012 00026EFF 0000014B
	v_xad_u32 v1, v11, v22, v1                                 // 000000012A20: D6450001 04062D0B
	v_dual_lshrrev_b32 v11, 3, v23 :: v_dual_lshrrev_b32 v22, 4, v22// 000000012A28: CF555083 00170084 1600160B
	s_set_vgpr_msb 4                                           // 000000012A34: BF860004
	v_mul_lo_u32 v23, 0x160, v20 /*v276*/                      // 000000012A38: D72C0017 000228FF 00000160
	s_set_vgpr_msb 0                                           // 000000012A44: BF860000
	v_xad_u32 v1, v6, v26, v1                                  // 000000012A48: D6450001 04063506
	v_mul_lo_u32 v6, 0x144, v200                               // 000000012A50: D72C0006 000390FF 00000144
	s_wait_loadcnt 0x3                                         // 000000012A5C: BFC00003
	v_mul_lo_u32 v3, 0x159, v3                                 // 000000012A60: D72C0003 000206FF 00000159
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012A6C: BF870123
	v_xad_u32 v1, v11, v117, v1                                // 000000012A70: D6450001 0406EB0B
	v_mul_lo_u32 v11, 0x152, v38                               // 000000012A78: D72C000B 00024CFF 00000152
	v_xad_u32 v1, v22, v246, v1                                // 000000012A84: D6450001 0407ED16
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000012A8C: BF870114
	v_dual_lshrrev_b32 v22, 1, v18 :: v_dual_lshrrev_b32 v30, 3, v3// 000000012A90: CF555081 00120083 1E000316
	v_xad_u32 v1, v6, v204, v1                                 // 000000012A9C: D6450001 04079906
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000012AA4: BF870114
	v_lshrrev_b32_e32 v28, 2, v11                              // 000000012AA8: 32381682
	v_xad_u32 v1, v22, v157, v1                                // 000000012AAC: D6450001 04073B16
	v_mul_lo_u32 v22, 0x145, v202                              // 000000012AB4: D72C0016 000394FF 00000145
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_3) | instid1(VALU_DEP_2)// 000000012AC0: BF870142
	v_xad_u32 v1, v28, v39, v1                                 // 000000012AC4: D6450001 04064F1C
	s_set_vgpr_msb 4                                           // 000000012ACC: BF860004
	v_mul_lo_u32 v28, 0x167, v25 /*v281*/                      // 000000012AD0: D72C001C 000232FF 00000167
	s_set_vgpr_msb 0                                           // 000000012ADC: BF860000
	v_xad_u32 v1, v30, v6, v1                                  // 000000012AE0: D6450001 04060D1E
	s_set_vgpr_msb 4                                           // 000000012AE8: BF860004
	v_mul_lo_u32 v6, 0x175, v47 /*v303*/                       // 000000012AEC: D72C0006 00025EFF 00000175
	s_set_vgpr_msb 0                                           // 000000012AF8: BF860000
	v_lshrrev_b32_e32 v33, 4, v23                              // 000000012AFC: 32422E84
	v_mul_lo_u32 v30, 0x17c, v243                              // 000000012B00: D72C001E 0003E6FF 0000017C
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_3)// 000000012B0C: BF870193
	v_lshrrev_b32_e32 v38, 2, v6                               // 000000012B10: 324C0C82
	v_xad_u32 v1, v33, v22, v1                                 // 000000012B14: D6450001 04062D21
	v_lshrrev_b32_e32 v33, 1, v32                              // 000000012B1C: 32424081
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000012B20: BF8700A2
	v_xad_u32 v1, v28, v118, v1                                // 000000012B24: D6450001 0406ED1C
	s_set_vgpr_msb 4                                           // 000000012B2C: BF860004
	v_xad_u32 v1, v33, v6 /*v262*/, v1                         // 000000012B30: D6450001 04060D21
	s_set_vgpr_msb 0                                           // 000000012B38: BF860000
	v_lshrrev_b32_e32 v33, 3, v30                              // 000000012B3C: 32423C83
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012B40: BF870122
	v_xad_u32 v1, v38, v12, v1                                 // 000000012B44: D6450001 04061926
	v_mul_lo_u32 v12, 0x14c, v138                              // 000000012B4C: D72C000C 000314FF 0000014C
	v_xad_u32 v1, v33, v159, v1                                // 000000012B58: D6450001 04073F21
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012B60: BF870121
	v_xad_u32 v1, v7, v64, v1                                  // 000000012B64: D6450001 04068107
	v_lshrrev_b32_e32 v7, 1, v34                               // 000000012B6C: 320E4481
	v_xad_u32 v1, v20, v18, v1                                 // 000000012B70: D6450001 04062514
	v_lshrrev_b32_e32 v18, 2, v45                              // 000000012B78: 32245A82
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012B7C: BF870122
	v_xad_u32 v1, v7, v12, v1                                  // 000000012B80: D6450001 04061907
	v_lshrrev_b32_e32 v7, 3, v57                               // 000000012B88: 320E7283
	v_xad_u32 v1, v18, v119, v1                                // 000000012B8C: D6450001 0406EF12
	v_lshrrev_b32_e32 v18, 4, v70                              // 000000012B94: 32248C84
	s_set_vgpr_msb 4                                           // 000000012B98: BF860004
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 000000012B9C: BF870132
	v_xad_u32 v1, v7, v7 /*v263*/, v1                          // 000000012BA0: D6450001 04060F07
	s_set_vgpr_msb 0                                           // 000000012BA8: BF860000
	v_lshrrev_b32_e32 v7, 1, v123                              // 000000012BAC: 320EF681
	v_xad_u32 v1, v18, v225, v1                                // 000000012BB0: D6450001 0407C312
	s_wait_loadcnt 0x2                                         // 000000012BB8: BFC00002
	v_mul_lo_u32 v18, 0x153, v61                               // 000000012BBC: D72C0012 00027AFF 00000153
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000012BC8: BF870092
	v_xad_u32 v1, v77, v129, v1                                // 000000012BCC: D6450001 0407034D
	v_xad_u32 v1, v7, v66, v1                                  // 000000012BD4: D6450001 04068507
	v_lshrrev_b32_e32 v7, 3, v115                              // 000000012BDC: 320EE683
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012BE0: BF870122
	v_xad_u32 v1, v9, v11, v1                                  // 000000012BE4: D6450001 04061709
	v_lshrrev_b32_e32 v9, 4, v155                              // 000000012BEC: 32133684
	v_xad_u32 v1, v7, v18, v1                                  // 000000012BF0: D6450001 04062507
	v_lshrrev_b32_e32 v7, 1, v84                               // 000000012BF8: 320EA881
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 000000012BFC: BF870132
	v_xad_u32 v1, v9, v13, v1                                  // 000000012C00: D6450001 04061B09
	v_lshrrev_b32_e32 v9, 2, v168                              // 000000012C08: 32135082
	s_set_vgpr_msb 4                                           // 000000012C0C: BF860004
	v_xad_u32 v1, v163, v5 /*v261*/, v1                        // 000000012C10: D6450001 04060BA3
	s_wait_loadcnt 0x1                                         // 000000012C18: BFC00001
	s_set_vgpr_msb 0                                           // 000000012C1C: BF860000
	v_mul_lo_u32 v2, 0x15a, v2                                 // 000000012C20: D72C0002 000204FF 0000015A
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012C2C: BF870122
	v_xad_u32 v1, v7, v223, v1                                 // 000000012C30: D6450001 0407BF07
	v_lshrrev_b32_e32 v7, 3, v173                              // 000000012C38: 320F5A83
	v_xad_u32 v1, v9, v160, v1                                 // 000000012C3C: D6450001 04074109
	v_lshrrev_b32_e32 v9, 4, v179                              // 000000012C44: 32136684
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012C48: BF870122
	v_xad_u32 v1, v7, v67, v1                                  // 000000012C4C: D6450001 04068707
	v_lshrrev_b32_e32 v7, 2, v50                               // 000000012C54: 320E6482
	v_xad_u32 v1, v9, v3, v1                                   // 000000012C58: D6450001 04060709
	v_lshrrev_b32_e32 v3, 1, v35                               // 000000012C60: 32064681
	s_set_vgpr_msb 4                                           // 000000012C64: BF860004
	v_lshrrev_b32_e32 v9, 2, v22 /*v278*/                      // 000000012C68: 32122C82
	s_set_vgpr_msb 0                                           // 000000012C6C: BF860000
	v_xad_u32 v1, v144, v2, v1                                 // 000000012C70: D6450001 04060590
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 000000012C78: BF870131
	v_xad_u32 v1, v3, v134, v1                                 // 000000012C7C: D6450001 04070D03
	v_lshrrev_b32_e32 v3, 3, v156                              // 000000012C84: 32073883
	s_set_vgpr_msb 4                                           // 000000012C88: BF860004
	v_xad_u32 v1, v7, v11 /*v267*/, v1                         // 000000012C8C: D6450001 04061707
	s_set_vgpr_msb 0                                           // 000000012C94: BF860000
	v_lshrrev_b32_e32 v7, 4, v93                               // 000000012C98: 320EBA84
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 000000012C9C: BF870132
	v_xad_u32 v1, v3, v242, v1                                 // 000000012CA0: D6450001 0407E503
	s_wait_loadcnt 0x0                                         // 000000012CA8: BFC00000
	v_mul_lo_u32 v3, 0x161, v25                                // 000000012CAC: D72C0003 000232FF 00000161
	v_xad_u32 v1, v7, v174, v1                                 // 000000012CB8: D6450001 04075D07
	v_lshrrev_b32_e32 v7, 1, v226                              // 000000012CC0: 320FC481
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000012CC4: BF870092
	v_xad_u32 v1, v169, v71, v1                                // 000000012CC8: D6450001 04068FA9
	v_xad_u32 v1, v7, v23, v1                                  // 000000012CD0: D6450001 04062F07
	v_lshrrev_b32_e32 v7, 4, v37                               // 000000012CD8: 320E4A84
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012CDC: BF870122
	v_xad_u32 v1, v9, v3, v1                                   // 000000012CE0: D6450001 04060709
	v_dual_lshrrev_b32 v9, 3, v44 :: v_dual_lshrrev_b32 v3, 4, v3// 000000012CE8: CF555083 002C0084 03000309
	v_xad_u32 v1, v5, v135, v1                                 // 000000012CF4: D6450001 04070F05
	v_lshrrev_b32_e32 v5, 1, v46                               // 000000012CFC: 320A5C81
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012D00: BF870122
	v_xad_u32 v1, v7, v177, v1                                 // 000000012D04: D6450001 04076307
	v_lshrrev_b32_e32 v7, 2, v42                               // 000000012D0C: 320E5482
	v_xad_u32 v1, v31, v130, v1                                // 000000012D10: D6450001 0407051F
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_3) | instid1(VALU_DEP_2)// 000000012D18: BF870141
	v_xad_u32 v1, v5, v175, v1                                 // 000000012D1C: D6450001 04075F05
	s_set_vgpr_msb 4                                           // 000000012D24: BF860004
	v_mul_lo_u32 v5, 0x168, v26 /*v282*/                       // 000000012D28: D72C0005 000234FF 00000168
	s_set_vgpr_msb 0                                           // 000000012D34: BF860000
	v_xad_u32 v1, v7, v69, v1                                  // 000000012D38: D6450001 04068B07
	v_lshrrev_b32_e32 v7, 4, v48                               // 000000012D40: 320E6084
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012D44: BF870122
	v_xad_u32 v1, v9, v28, v1                                  // 000000012D48: D6450001 04063909
	v_lshrrev_b32_e32 v9, 2, v36                               // 000000012D50: 32124882
	v_xad_u32 v1, v7, v5, v1                                   // 000000012D54: D6450001 04060B07
	v_lshrrev_b32_e32 v7, 1, v29                               // 000000012D5C: 320E3A81
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012D60: BF870122
	v_xad_u32 v1, v4, v143, v1                                 // 000000012D64: D6450001 04071F04
	v_lshrrev_b32_e32 v4, 2, v27                               // 000000012D6C: 32083682
	v_xad_u32 v1, v7, v145, v1                                 // 000000012D70: D6450001 04072307
	v_lshrrev_b32_e32 v7, 3, v16                               // 000000012D78: 320E2083
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012D7C: BF870122
	v_xad_u32 v1, v4, v146, v1                                 // 000000012D80: D6450001 04072504
	v_lshrrev_b32_e32 v4, 4, v15                               // 000000012D88: 32081E84
	v_xad_u32 v1, v7, v147, v1                                 // 000000012D8C: D6450001 04072707
	v_mul_lo_u32 v7, 0x16f, v150                               // 000000012D94: D72C0007 00032CFF 0000016F
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012DA0: BF870122
	v_xad_u32 v1, v4, v74, v1                                  // 000000012DA4: D6450001 04069504
	v_lshrrev_b32_e32 v4, 1, v62                               // 000000012DAC: 32087C81
	v_xad_u32 v1, v21, v32, v1                                 // 000000012DB0: D6450001 04064115
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012DB8: BF870121
	v_xad_u32 v1, v4, v7, v1                                   // 000000012DBC: D6450001 04060F04
	v_lshrrev_b32_e32 v4, 3, v79                               // 000000012DC4: 32089E83
	v_xad_u32 v1, v9, v151, v1                                 // 000000012DC8: D6450001 04072F09
	v_lshrrev_b32_e32 v9, 4, v19                               // 000000012DD0: 32122684
	s_set_vgpr_msb 4                                           // 000000012DD4: BF860004
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 000000012DD8: BF870132
	v_xad_u32 v1, v4, v16 /*v272*/, v1                         // 000000012DDC: D6450001 04062104
	s_set_vgpr_msb 0                                           // 000000012DE4: BF860000
	v_lshrrev_b32_e32 v4, 1, v17                               // 000000012DE8: 32082281
	v_xad_u32 v1, v9, v170, v1                                 // 000000012DEC: D6450001 04075509
	s_set_vgpr_msb 4                                           // 000000012DF4: BF860004
	v_mul_lo_u32 v9, 0x176, v48 /*v304*/                       // 000000012DF8: D72C0009 000260FF 00000176
	s_set_vgpr_msb 0                                           // 000000012E04: BF860000
	v_lshrrev_b32_e32 v2, 3, v2                                // 000000012E08: 32040483
	v_xad_u32 v1, v10, v58, v1                                 // 000000012E0C: D6450001 0406750A
	v_lshrrev_b32_e32 v10, 2, v24                              // 000000012E14: 32143082
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012E18: BF870122
	v_xad_u32 v1, v4, v8, v1                                   // 000000012E1C: D6450001 04061104
	v_lshrrev_b32_e32 v4, 3, v14                               // 000000012E24: 32081C83
	v_xad_u32 v1, v10, v6, v1                                  // 000000012E28: D6450001 04060D0A
	v_lshrrev_b32_e32 v6, 4, v26                               // 000000012E30: 320C3484
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012E34: BF870122
	v_xad_u32 v1, v4, v9, v1                                   // 000000012E38: D6450001 04061304
	v_lshrrev_b32_e32 v4, 1, v12                               // 000000012E40: 32081881
	v_xad_u32 v1, v6, v152, v1                                 // 000000012E44: D6450001 04073106
	v_lshrrev_b32_e32 v6, 2, v18                               // 000000012E4C: 320C2482
	s_set_vgpr_msb 4                                           // 000000012E50: BF860004
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000012E54: BF870092
	v_xad_u32 v1, v22, v17 /*v273*/, v1                        // 000000012E58: D6450001 04062316
	v_xad_u32 v1, v4, v12 /*v268*/, v1                         // 000000012E60: D6450001 04061904
	s_set_vgpr_msb 0                                           // 000000012E68: BF860000
	v_mul_lo_u32 v4, 0x17d, v255                               // 000000012E6C: D72C0004 0003FEFF 0000017D
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000012E78: BF870092
	v_xad_u32 v1, v6, v181, v1                                 // 000000012E7C: D6450001 04076B06
	v_xad_u32 v1, v2, v72, v1                                  // 000000012E84: D6450001 04069102
	v_lshrrev_b32_e32 v2, 1, v7                                // 000000012E8C: 32040E81
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000012E90: BF870122
	v_xad_u32 v1, v3, v30, v1                                  // 000000012E94: D6450001 04063D03
	v_lshrrev_b32_e32 v3, 2, v9                                // 000000012E9C: 32061282
	v_xad_u32 v1, v5, v4, v1                                   // 000000012EA0: D6450001 04060905
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 000000012EA8: BF870131
	v_xad_u32 v1, v2, v153, v1                                 // 000000012EAC: D6450001 04073302
	v_lshrrev_b32_e32 v2, 3, v4                                // 000000012EB4: 32040883
	s_set_vgpr_msb 4                                           // 000000012EB8: BF860004
	v_xad_u32 v1, v3, v21 /*v277*/, v1                         // 000000012EBC: D6450001 04062B03
	s_delay_alu instid0(VALU_DEP_1)                            // 000000012EC4: BF870001
	v_xad_u32 v1, v2, v27 /*v283*/, v1                         // 000000012EC8: D6450001 04063702
	s_set_vgpr_msb 0                                           // 000000012ED0: BF860000
	global_store_b32 v0, v1, s[0:1] scale_offset               // 000000012ED4: EE068000 00810000 00000000
	s_sendmsg sendmsg(MSG_DEALLOC_VGPRS)                       // 000000012EE0: BFB60003
	s_endpgm                                                   // 000000012EE4: BFB00000
	s_nop 0                                                    // 000000012EE8: BF800000
	s_nop 0                                                    // 000000012EEC: BF800000
	s_nop 0                                                    // 000000012EF0: BF800000
	s_nop 0                                                    // 000000012EF4: BF800000
	s_nop 0                                                    // 000000012EF8: BF800000
	s_nop 0                                                    // 000000012EFC: BF800000

0000000000012f00 <lanes_gfx1250>:
	s_clause 0x1                                               // 000000012F00: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000012F04: F4004100 F8000000
	s_load_b96 s[8:10], s[0:1], 0x10                           // 000000012F0C: F400A200 F8000010
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v2, 2, v0       // 000000012F14: CA220080 03020082
	s_wait_xcnt 0x0                                            // 000000012F1C: BFC50000
	s_mov_b32 s0, 0x76543210                                   // 000000012F20: BE8000FF 76543210
	s_mov_b32 s1, 0x3fc00000                                   // 000000012F28: BE8100FF 3FC00000
	v_lshlrev_b32_e32 v6, 3, v0                                // 000000012F30: 300C0083
	s_wait_kmcnt 0x0                                           // 000000012F34: BFC70000
	s_clause 0x1                                               // 000000012F38: BF850001
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000012F3C: EE050006 00010001 00000000
	global_load_async_to_lds_b32 v2, v0, s[6:7] scale_offset   // 000000012F48: EE180006 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000012F54: BFC00000
	v_permlanex16_b32 v3, v1, s0, 0xfedcba98                   // 000000012F58: D65C0003 03FC0101 FEDCBA98
	v_mad_u32_u24 v1, v0, 12, v2                               // 000000012F64: D60B0001 04091900
	s_mov_b32 s0, 0x1234567                                    // 000000012F6C: BE8000FF 01234567
	s_clause 0x1                                               // 000000012F74: BF850001
	global_store_b32 v0, v3, s[4:5] scale_offset               // 000000012F78: EE068004 01810000 00000000
	global_load_b32 v3, v0, s[6:7] scale_offset                // 000000012F84: EE050006 00010003 00000000
	v_add_nc_u32_e32 v4, 0x200, v1                             // 000000012F90: 4A0802FF 00000200
	global_load_async_to_lds_b128 v4, v0, s[6:7] offset:16 scale_offset// 000000012F98: EE188006 00010004 00001000
	v_mov_b32_e32 v4, 0                                        // 000000012FA4: 7E080280
	s_wait_loadcnt 0x0                                         // 000000012FA8: BFC00000
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_3)// 000000012FAC: BF8705A1
	v_permlane16_b32 v4, v3, s0, 0x89abcdef                    // 000000012FB0: D65B0004 03FC0103 89ABCDEF
	s_cvt_f32_i32 s0, s10                                      // 000000012FBC: BE80640A
	s_fmaak_f32 s0, s0, s1, 0x3e800000                         // 000000012FC0: A2800100 3E800000
	global_store_b32 v0, v4, s[4:5] offset:128 scale_offset    // 000000012FC8: EE068004 02010000 00008000
	s_wait_asynccnt 0x0                                        // 000000012FD4: BFCA0000
	s_wait_storecnt 0x0                                        // 000000012FD8: BFC10000
	s_barrier_signal -1                                        // 000000012FDC: BE804EC1
	s_barrier_wait 0xffff                                      // 000000012FE0: BF94FFFF
	ds_load_2addr_b32 v[2:3], v2 offset1:132                   // 000000012FE4: D8DC8400 02000002
	s_cvt_i32_f32 s0, s0                                       // 000000012FEC: BE806600
	v_sub_nc_u32_e32 v6, v1, v6                                // 000000012FF0: 4C0C0D01
	s_wait_dscnt 0x0                                           // 000000012FF4: BFC60000
	s_clause 0x1                                               // 000000012FF8: BF850001
	global_store_b32 v0, v2, s[4:5] offset:256 scale_offset    // 000000012FFC: EE068004 01010000 00010000
	global_store_b32 v0, v3, s[4:5] offset:384 scale_offset    // 000000013008: EE068004 01810000 00018000
	s_wait_storecnt 0x0                                        // 000000013014: BFC10000
	s_barrier_signal -1                                        // 000000013018: BE804EC1
	s_barrier_wait 0xffff                                      // 00000001301C: BF94FFFF
	global_load_b128 v[2:5], v0, s[8:9] scale_offset           // 000000013020: EE05C008 00010002 00000000
	v_mov_b32_e32 v8, s0                                       // 00000001302C: 7E100200
	s_wait_loadcnt 0x0                                         // 000000013030: BFC00000
	ds_store_b128 v1, v[2:5]                                   // 000000013034: DB7C0000 00000201
	s_wait_dscnt 0x0                                           // 00000001303C: BFC60000
	s_barrier_signal -1                                        // 000000013040: BE804EC1
	s_barrier_wait 0xffff                                      // 000000013044: BF94FFFF
	ds_load_tr16_b128 v[2:5], v1                               // 000000013048: DBF00000 02000001
	ds_load_tr8_b64 v[6:7], v6                                 // 000000013050: DBF40000 06000006
	v_mov_b32_e32 v1, 0                                        // 000000013058: 7E020280
	s_wait_dscnt 0x1                                           // 00000001305C: BFC60001
	global_store_b128 v0, v[2:5], s[4:5] offset:512 scale_offset// 000000013060: EE074004 01010000 00020000
	s_wait_dscnt 0x0                                           // 00000001306C: BFC60000
	s_clause 0x1                                               // 000000013070: BF850001
	global_store_b64 v0, v[6:7], s[4:5] offset:1024 scale_offset// 000000013074: EE06C004 03010000 00040000
	global_store_b32 v1, v8, s[4:5] offset:1280                // 000000013080: EE068004 04000000 00050001
	s_endpgm                                                   // 00000001308C: BFB00000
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

0000000000013100 <swmmac_gfx1250>:
	s_clause 0x1                                               // 000000013100: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000013104: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000001310C: F4002080 F8000010
	v_dual_lshlrev_b32 v42, 5, v0 :: v_dual_lshlrev_b32 v1, 3, v0// 000000013114: CF451085 00000083 0100002A
	v_lshlrev_b32_e32 v34, 6, v0                               // 000000013120: 30440086
	s_wait_kmcnt 0x0                                           // 000000013124: BFC70000
	s_clause 0x3                                               // 000000013128: BF850003
	global_load_b128 v[22:25], v42, s[6:7] offset:16           // 00000001312C: EE05C006 00000016 0000102A
	global_load_b128 v[18:21], v42, s[6:7]                     // 000000013138: EE05C006 00000012 0000002A
	global_load_b128 v[30:33], v42, s[6:7] offset:1040         // 000000013144: EE05C006 0000001E 0004102A
	global_load_b128 v[26:29], v42, s[6:7] offset:1024         // 000000013150: EE05C006 0000001A 0004002A
	s_clause 0x4                                               // 00000001315C: BF850004
	global_load_b128 v[14:17], v34, s[2:3] offset:48           // 000000013160: EE05C002 0000000E 00003022
	global_load_b128 v[10:13], v34, s[2:3] offset:32           // 00000001316C: EE05C002 0000000A 00002022
	global_load_b128 v[6:9], v34, s[2:3] offset:16             // 000000013178: EE05C002 00000006 00001022
	global_load_b128 v[2:5], v34, s[2:3]                       // 000000013184: EE05C002 00000002 00000022
	global_load_b32 v43, v1, s[2:3] offset:2048                // 000000013190: EE050002 0000002B 00080001
	s_wait_loadcnt 0x5                                         // 00000001319C: BFC00005
	s_wait_xcnt 0x1                                            // 0000000131A0: BFC50001
	v_mov_b64_e32 v[40:41], v[32:33]                           // 0000000131A4: 7E503B20
	v_mov_b64_e32 v[38:39], v[30:31]                           // 0000000131A8: 7E4C3B1E
	v_mov_b64_e32 v[36:37], v[28:29]                           // 0000000131AC: 7E483B1C
	v_mov_b64_e32 v[34:35], v[26:27]                           // 0000000131B0: 7E443B1A
	s_wait_loadcnt 0x0                                         // 0000000131B4: BFC00000
	s_delay_alu instid0(VALU_DEP_1)                            // 0000000131B8: BF870001
	v_swmmac_f32_16x16x64_f16 v[34:41], v[18:25], v[2:17], v43 // 0000000131BC: CC650022 1CAE0512
	s_clause 0x1                                               // 0000000131C4: BF850001
	global_store_b128 v42, v[38:41], s[4:5] offset:16          // 0000000131C8: EE074004 13000000 0000102A
	global_store_b128 v42, v[34:37], s[4:5]                    // 0000000131D4: EE074004 11000000 0000002A
	global_load_b64 v[0:1], v0, s[2:3] offset:2048 scale_offset// 0000000131E0: EE054002 00010000 00080000
	s_wait_loadcnt 0x0                                         // 0000000131EC: BFC00000
	v_swmmac_f32_16x16x128_fp8_fp8 v[26:33], v[18:25], v[2:17], v[0:1]// 0000000131F0: CC73001A 1C020512
	s_clause 0x1                                               // 0000000131F8: BF850001
	global_store_b128 v42, v[30:33], s[4:5] offset:1040        // 0000000131FC: EE074004 0F000000 0004102A
	global_store_b128 v42, v[26:29], s[4:5] offset:1024        // 000000013208: EE074004 0D000000 0004002A
	s_endpgm                                                   // 000000013214: BFB00000
	s_nop 0                                                    // 000000013218: BF800000
	s_nop 0                                                    // 00000001321C: BF800000
	s_nop 0                                                    // 000000013220: BF800000
	s_nop 0                                                    // 000000013224: BF800000
	s_nop 0                                                    // 000000013228: BF800000
	s_nop 0                                                    // 00000001322C: BF800000
	s_nop 0                                                    // 000000013230: BF800000
	s_nop 0                                                    // 000000013234: BF800000
	s_nop 0                                                    // 000000013238: BF800000
	s_nop 0                                                    // 00000001323C: BF800000
	s_nop 0                                                    // 000000013240: BF800000
	s_nop 0                                                    // 000000013244: BF800000
	s_nop 0                                                    // 000000013248: BF800000
	s_nop 0                                                    // 00000001324C: BF800000
	s_nop 0                                                    // 000000013250: BF800000
	s_nop 0                                                    // 000000013254: BF800000
	s_nop 0                                                    // 000000013258: BF800000
	s_nop 0                                                    // 00000001325C: BF800000
	s_nop 0                                                    // 000000013260: BF800000
	s_nop 0                                                    // 000000013264: BF800000
	s_nop 0                                                    // 000000013268: BF800000
	s_nop 0                                                    // 00000001326C: BF800000
	s_nop 0                                                    // 000000013270: BF800000
	s_nop 0                                                    // 000000013274: BF800000
	s_nop 0                                                    // 000000013278: BF800000
	s_nop 0                                                    // 00000001327C: BF800000
	s_nop 0                                                    // 000000013280: BF800000
	s_nop 0                                                    // 000000013284: BF800000
	s_nop 0                                                    // 000000013288: BF800000
	s_nop 0                                                    // 00000001328C: BF800000
	s_nop 0                                                    // 000000013290: BF800000
	s_nop 0                                                    // 000000013294: BF800000
	s_nop 0                                                    // 000000013298: BF800000
	s_nop 0                                                    // 00000001329C: BF800000
	s_nop 0                                                    // 0000000132A0: BF800000
	s_nop 0                                                    // 0000000132A4: BF800000
	s_nop 0                                                    // 0000000132A8: BF800000
	s_nop 0                                                    // 0000000132AC: BF800000
	s_nop 0                                                    // 0000000132B0: BF800000
	s_nop 0                                                    // 0000000132B4: BF800000
	s_nop 0                                                    // 0000000132B8: BF800000
	s_nop 0                                                    // 0000000132BC: BF800000
	s_nop 0                                                    // 0000000132C0: BF800000
	s_nop 0                                                    // 0000000132C4: BF800000
	s_nop 0                                                    // 0000000132C8: BF800000
	s_nop 0                                                    // 0000000132CC: BF800000
	s_nop 0                                                    // 0000000132D0: BF800000
	s_nop 0                                                    // 0000000132D4: BF800000
	s_nop 0                                                    // 0000000132D8: BF800000
	s_nop 0                                                    // 0000000132DC: BF800000
	s_nop 0                                                    // 0000000132E0: BF800000
	s_nop 0                                                    // 0000000132E4: BF800000
	s_nop 0                                                    // 0000000132E8: BF800000
	s_nop 0                                                    // 0000000132EC: BF800000
	s_nop 0                                                    // 0000000132F0: BF800000
	s_nop 0                                                    // 0000000132F4: BF800000
	s_nop 0                                                    // 0000000132F8: BF800000
	s_nop 0                                                    // 0000000132FC: BF800000

0000000000013300 <named_barrier_gfx1250>:
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000013300: F4004000 F8000000
	v_lshlrev_b32_e32 v2, 2, v0                                // 000000013308: 30040082
	s_wait_kmcnt 0x0                                           // 00000001330C: BFC70000
	global_load_b32 v1, v0, s[2:3] scale_offset                // 000000013310: EE050002 00010001 00000000
	s_wait_xcnt 0x0                                            // 00000001331C: BFC50000
	s_mov_b32 s2, exec_lo                                      // 000000013320: BE82007E
	s_wait_loadcnt 0x0                                         // 000000013324: BFC00000
	v_mad_u32 v1, v1, 3, 1                                     // 000000013328: D6350001 02050701
	ds_store_b32 v2, v1                                        // 000000013330: D8340000 00000102
	v_cmpx_lt_u32_e32 63, v0                                   // 000000013338: 7D9200BF
	s_xor_b32 s2, exec_lo, s2                                  // 00000001333C: 8D02027E
	s_cbranch_execz 4                                          // 000000013340: BFA50004 <named_barrier_gfx1250+0x54>
	s_mov_b32 m0, 0x20002                                      // 000000013344: BEFD00FF 00020002
	s_barrier_signal m0                                        // 00000001334C: BE804E7D
	s_barrier_wait 1                                           // 000000013350: BF940001
	s_and_not1_saveexec_b32 s2, s2                             // 000000013354: BE823002
	s_cbranch_execz 4                                          // 000000013358: BFA50004 <named_barrier_gfx1250+0x6c>
	s_mov_b32 m0, 0x20001                                      // 00000001335C: BEFD00FF 00020001
	s_barrier_signal m0                                        // 000000013364: BE804E7D
	s_barrier_wait 1                                           // 000000013368: BF940001
	s_or_b32 exec_lo, exec_lo, s2                              // 00000001336C: 8C7E027E
	v_xor_b32_e32 v1, 32, v0                                   // 000000013370: 3A0200A0
	s_delay_alu instid0(VALU_DEP_1)                            // 000000013374: BF870001
	v_lshlrev_b32_e32 v1, 2, v1                                // 000000013378: 30020282
	ds_load_b32 v1, v1                                         // 00000001337C: D8D80000 01000001
	s_wait_dscnt 0x0                                           // 000000013384: BFC60000
	global_store_b32 v0, v1, s[0:1] scale_offset               // 000000013388: EE068000 00810000 00000000
	s_endpgm                                                   // 000000013394: BFB00000
	s_nop 0                                                    // 000000013398: BF800000
	s_nop 0                                                    // 00000001339C: BF800000
	s_nop 0                                                    // 0000000133A0: BF800000
	s_nop 0                                                    // 0000000133A4: BF800000
	s_nop 0                                                    // 0000000133A8: BF800000
	s_nop 0                                                    // 0000000133AC: BF800000
	s_nop 0                                                    // 0000000133B0: BF800000
	s_nop 0                                                    // 0000000133B4: BF800000
	s_nop 0                                                    // 0000000133B8: BF800000
	s_nop 0                                                    // 0000000133BC: BF800000
	s_nop 0                                                    // 0000000133C0: BF800000
	s_nop 0                                                    // 0000000133C4: BF800000
	s_nop 0                                                    // 0000000133C8: BF800000
	s_nop 0                                                    // 0000000133CC: BF800000
	s_nop 0                                                    // 0000000133D0: BF800000
	s_nop 0                                                    // 0000000133D4: BF800000
	s_nop 0                                                    // 0000000133D8: BF800000
	s_nop 0                                                    // 0000000133DC: BF800000
	s_nop 0                                                    // 0000000133E0: BF800000
	s_nop 0                                                    // 0000000133E4: BF800000
	s_nop 0                                                    // 0000000133E8: BF800000
	s_nop 0                                                    // 0000000133EC: BF800000
	s_nop 0                                                    // 0000000133F0: BF800000
	s_nop 0                                                    // 0000000133F4: BF800000
	s_nop 0                                                    // 0000000133F8: BF800000
	s_nop 0                                                    // 0000000133FC: BF800000

0000000000013400 <joined_barrier_gfx1250>:
	s_mov_b32 s2, exec_lo                                      // 000000013400: BE82007E
	v_cmpx_gt_u32_e32 32, v0                                   // 000000013404: 7D9800A0
	s_cbranch_execz 3                                          // 000000013408: BFA50003 <joined_barrier_gfx1250+0x18>
	s_mov_b32 m0, 0x30001                                      // 00000001340C: BEFD00FF 00030001
	s_barrier_init m0                                          // 000000013414: BE80517D
	s_or_b32 exec_lo, exec_lo, s2                              // 000000013418: 8C7E027E
	s_mov_b32 m0, 1                                            // 00000001341C: BEFD0081
	s_barrier_signal -1                                        // 000000013420: BE804EC1
	s_barrier_wait 0xffff                                      // 000000013424: BF94FFFF
	s_get_barrier_state s5, m0                                 // 000000013428: BE85507D
	s_get_barrier_state s6, -1                                 // 00000001342C: BE8650C1
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000013430: F4004000 F8000000
	s_mov_b32 s4, exec_lo                                      // 000000013438: BE84007E
	v_cmpx_eq_u32_e32 0, v0                                    // 00000001343C: 7D940080
	s_cbranch_execz 7                                          // 000000013440: BFA50007 <joined_barrier_gfx1250+0x60>
	s_wait_kmcnt 0x0                                           // 000000013444: BFC70000
	v_dual_mov_b32 v1, 0 :: v_dual_mov_b32 v2, s5              // 000000013448: CA100080 01020005
	v_mov_b32_e32 v3, s6                                       // 000000013450: 7E060206
	global_store_b64 v1, v[2:3], s[0:1] offset:528             // 000000013454: EE06C000 01000000 00021001
	s_wait_xcnt 0x0                                            // 000000013460: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 000000013464: 8C7E047E
	s_wait_kmcnt 0x0                                           // 000000013468: BFC70000
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000001346C: EE050002 00010001 00000000
	s_wait_xcnt 0x0                                            // 000000013478: BFC50000
	s_mov_b32 s2, exec_lo                                      // 00000001347C: BE82007E
	s_wait_loadcnt 0x0                                         // 000000013480: BFC00000
	v_dual_add_nc_u32 v2, 5, v1 :: v_dual_lshlrev_b32 v1, 2, v0// 000000013484: CF411085 00010082 01000002
	ds_store_b32 v1, v2                                        // 000000013490: D8340000 00000201
	v_cmpx_lt_u32_e32 0x5f, v0                                 // 000000013498: 7D9200FF 0000005F
	s_xor_b32 s2, exec_lo, s2                                  // 0000000134A0: 8D02027E
	s_cbranch_execz 4                                          // 0000000134A4: BFA50004 <joined_barrier_gfx1250+0xb8>
	v_mov_b32_e32 v1, 7                                        // 0000000134A8: 7E020287
	global_store_b32 v0, v1, s[0:1] scale_offset               // 0000000134AC: EE068000 00810000 00000000
	s_wait_xcnt 0x0                                            // 0000000134B8: BFC50000
	s_and_not1_saveexec_b32 s2, s2                             // 0000000134BC: BE823002
	s_cbranch_execz 17                                         // 0000000134C0: BFA50011 <joined_barrier_gfx1250+0x108>
	v_mov_b32_e32 v2, 0x80                                     // 0000000134C4: 7E0402FF 00000080
	v_cmp_gt_u32_e32 vcc_lo, 64, v0                            // 0000000134CC: 7C9800C0
	s_barrier_join m0                                          // 0000000134D0: BE80527D
	s_barrier_signal m0                                        // 0000000134D4: BE804E7D
	s_barrier_wait 1                                           // 0000000134D8: BF940001
	v_cndmask_b32_e32 v2, 0xffffff00, v2, vcc_lo               // 0000000134DC: 020404FF FFFFFF00
	s_delay_alu instid0(VALU_DEP_1)                            // 0000000134E4: BF870001
	v_add_nc_u32_e32 v1, v1, v2                                // 0000000134E8: 4A020501
	ds_load_b32 v1, v1                                         // 0000000134EC: D8D80000 01000001
	s_wait_dscnt 0x0                                           // 0000000134F4: BFC60000
	global_store_b32 v0, v1, s[0:1] scale_offset               // 0000000134F8: EE068000 00810000 00000000
	s_barrier_leave                                            // 000000013504: BF950000
	s_wait_kmcnt 0x0                                           // 000000013508: BFC70000
	s_or_b32 exec_lo, exec_lo, s2                              // 00000001350C: 8C7E027E
	s_cmp_eq_u32 0, 0                                          // 000000013510: BF068080
	v_and_b32_e32 v1, 31, v0                                   // 000000013514: 3602009F
	s_barrier_signal_isfirst -1                                // 000000013518: BE804FC1
	s_barrier_wait 0xffff                                      // 00000001351C: BF94FFFF
	s_mov_b32 s3, exec_lo                                      // 000000013520: BE83007E
	s_cselect_b32 s2, -1, 0                                    // 000000013524: 980280C1
	v_cmpx_eq_u32_e32 0, v1                                    // 000000013528: 7D940280
	s_cbranch_execz 9                                          // 00000001352C: BFA50009 <joined_barrier_gfx1250+0x154>
	v_lshrrev_b32_e32 v0, 3, v0                                // 000000013530: 32000083
	v_cndmask_b32_e64 v1, 0, 1, s2                             // 000000013534: D5010001 00090280
	s_delay_alu instid0(VALU_DEP_2)                            // 00000001353C: BF870002
	v_and_b32_e32 v0, 0x7c, v0                                 // 000000013540: 360000FF 0000007C
	global_store_b32 v0, v1, s[0:1] offset:512                 // 000000013548: EE068000 00800000 00020000
	s_endpgm                                                   // 000000013554: BFB00000
	s_nop 0                                                    // 000000013558: BF800000
	s_nop 0                                                    // 00000001355C: BF800000
	s_nop 0                                                    // 000000013560: BF800000
	s_nop 0                                                    // 000000013564: BF800000
	s_nop 0                                                    // 000000013568: BF800000
	s_nop 0                                                    // 00000001356C: BF800000
	s_nop 0                                                    // 000000013570: BF800000
	s_nop 0                                                    // 000000013574: BF800000
	s_nop 0                                                    // 000000013578: BF800000
	s_nop 0                                                    // 00000001357C: BF800000
	s_nop 0                                                    // 000000013580: BF800000
	s_nop 0                                                    // 000000013584: BF800000
	s_nop 0                                                    // 000000013588: BF800000
	s_nop 0                                                    // 00000001358C: BF800000
	s_nop 0                                                    // 000000013590: BF800000
	s_nop 0                                                    // 000000013594: BF800000
	s_nop 0                                                    // 000000013598: BF800000
	s_nop 0                                                    // 00000001359C: BF800000
	s_nop 0                                                    // 0000000135A0: BF800000
	s_nop 0                                                    // 0000000135A4: BF800000
	s_nop 0                                                    // 0000000135A8: BF800000
	s_nop 0                                                    // 0000000135AC: BF800000
	s_nop 0                                                    // 0000000135B0: BF800000
	s_nop 0                                                    // 0000000135B4: BF800000
	s_nop 0                                                    // 0000000135B8: BF800000
	s_nop 0                                                    // 0000000135BC: BF800000
	s_nop 0                                                    // 0000000135C0: BF800000
	s_nop 0                                                    // 0000000135C4: BF800000
	s_nop 0                                                    // 0000000135C8: BF800000
	s_nop 0                                                    // 0000000135CC: BF800000
	s_nop 0                                                    // 0000000135D0: BF800000
	s_nop 0                                                    // 0000000135D4: BF800000
	s_nop 0                                                    // 0000000135D8: BF800000
	s_nop 0                                                    // 0000000135DC: BF800000
	s_nop 0                                                    // 0000000135E0: BF800000
	s_nop 0                                                    // 0000000135E4: BF800000
	s_nop 0                                                    // 0000000135E8: BF800000
	s_nop 0                                                    // 0000000135EC: BF800000
	s_nop 0                                                    // 0000000135F0: BF800000
	s_nop 0                                                    // 0000000135F4: BF800000
	s_nop 0                                                    // 0000000135F8: BF800000
	s_nop 0                                                    // 0000000135FC: BF800000

0000000000013600 <wmma_bf16f32_gfx1250>:
	s_clause 0x1                                               // 000000013600: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000013604: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000001360C: F4002080 F8000010
	v_lshlrev_b32_e32 v1, 5, v0                                // 000000013614: 30020085
	s_wait_kmcnt 0x0                                           // 000000013618: BFC70000
	s_clause 0x5                                               // 00000001361C: BF850005
	global_load_b128 v[6:9], v1, s[6:7] offset:16              // 000000013620: EE05C006 00000006 00001001
	global_load_b128 v[2:5], v1, s[6:7]                        // 00000001362C: EE05C006 00000002 00000001
	global_load_b128 v[14:17], v1, s[2:3] offset:16            // 000000013638: EE05C002 0000000E 00001001
	global_load_b128 v[10:13], v1, s[2:3]                      // 000000013644: EE05C002 0000000A 00000001
	global_load_b128 v[22:25], v1, s[2:3] offset:1040          // 000000013650: EE05C002 00000016 00041001
	global_load_b128 v[18:21], v1, s[2:3] offset:1024          // 00000001365C: EE05C002 00000012 00040001
	s_wait_loadcnt 0x0                                         // 000000013668: BFC00000
	v_wmma_bf16f32_16x16x32_bf16 v[26:29], v[2:9], v[10:17], v[18:25]// 00000001366C: CC64001A 1C4A1502
	global_store_b128 v0, v[26:29], s[4:5] scale_offset        // 000000013674: EE074004 0D010000 00000000
	s_endpgm                                                   // 000000013680: BFB00000
	s_nop 0                                                    // 000000013684: BF800000
	s_nop 0                                                    // 000000013688: BF800000
	s_nop 0                                                    // 00000001368C: BF800000
	s_nop 0                                                    // 000000013690: BF800000
	s_nop 0                                                    // 000000013694: BF800000
	s_nop 0                                                    // 000000013698: BF800000
	s_nop 0                                                    // 00000001369C: BF800000
	s_nop 0                                                    // 0000000136A0: BF800000
	s_nop 0                                                    // 0000000136A4: BF800000
	s_nop 0                                                    // 0000000136A8: BF800000
	s_nop 0                                                    // 0000000136AC: BF800000
	s_nop 0                                                    // 0000000136B0: BF800000
	s_nop 0                                                    // 0000000136B4: BF800000
	s_nop 0                                                    // 0000000136B8: BF800000
	s_nop 0                                                    // 0000000136BC: BF800000
	s_nop 0                                                    // 0000000136C0: BF800000
	s_nop 0                                                    // 0000000136C4: BF800000
	s_nop 0                                                    // 0000000136C8: BF800000
	s_nop 0                                                    // 0000000136CC: BF800000
	s_nop 0                                                    // 0000000136D0: BF800000
	s_nop 0                                                    // 0000000136D4: BF800000
	s_nop 0                                                    // 0000000136D8: BF800000
	s_nop 0                                                    // 0000000136DC: BF800000
	s_nop 0                                                    // 0000000136E0: BF800000
	s_nop 0                                                    // 0000000136E4: BF800000
	s_nop 0                                                    // 0000000136E8: BF800000
	s_nop 0                                                    // 0000000136EC: BF800000
	s_nop 0                                                    // 0000000136F0: BF800000
	s_nop 0                                                    // 0000000136F4: BF800000
	s_nop 0                                                    // 0000000136F8: BF800000
	s_nop 0                                                    // 0000000136FC: BF800000

0000000000013700 <barrier16_gfx1250>:
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000013700: F4004000 F8000000
	v_dual_add_nc_u32 v2, 32, v0 :: v_dual_lshlrev_b32 v3, 2, v0// 000000013708: CF4110A0 00000082 03000002
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000013714: BF870091
	v_and_b32_e32 v2, 0x7f, v2                                 // 000000013718: 360404FF 0000007F
	v_lshlrev_b32_e32 v2, 2, v2                                // 000000013720: 30040482
	s_wait_kmcnt 0x0                                           // 000000013724: BFC70000
	global_load_b32 v1, v0, s[2:3] scale_offset                // 000000013728: EE050002 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000013734: BFC00000
	ds_store_b32 v3, v1                                        // 000000013738: D8340000 00000103
	s_mov_b32 m0, 0x40010                                      // 000000013740: BEFD00FF 00040010
	s_barrier_signal m0                                        // 000000013748: BE804E7D
	s_barrier_wait 1                                           // 00000001374C: BF940001
	ds_load_b32 v1, v2                                         // 000000013750: D8D80000 01000002
	s_mov_b32 m0, 0x40010                                      // 000000013758: BEFD00FF 00040010
	s_barrier_signal m0                                        // 000000013760: BE804E7D
	s_barrier_wait 1                                           // 000000013764: BF940001
	s_wait_dscnt 0x0                                           // 000000013768: BFC60000
	v_lshlrev_b32_e32 v1, 1, v1                                // 00000001376C: 30020281
	ds_store_b32 v3, v1                                        // 000000013770: D8340000 00000103
	s_mov_b32 m0, 0x40010                                      // 000000013778: BEFD00FF 00040010
	s_barrier_signal m0                                        // 000000013780: BE804E7D
	s_barrier_wait 1                                           // 000000013784: BF940001
	ds_load_b32 v1, v2                                         // 000000013788: D8D80000 01000002
	s_wait_dscnt 0x0                                           // 000000013790: BFC60000
	global_store_b32 v0, v1, s[0:1] scale_offset               // 000000013794: EE068000 00810000 00000000
	s_endpgm                                                   // 0000000137A0: BFB00000
	s_nop 0                                                    // 0000000137A4: BF800000
	s_nop 0                                                    // 0000000137A8: BF800000
	s_nop 0                                                    // 0000000137AC: BF800000
	s_nop 0                                                    // 0000000137B0: BF800000
	s_nop 0                                                    // 0000000137B4: BF800000
	s_nop 0                                                    // 0000000137B8: BF800000
	s_nop 0                                                    // 0000000137BC: BF800000
	s_nop 0                                                    // 0000000137C0: BF800000
	s_nop 0                                                    // 0000000137C4: BF800000
	s_nop 0                                                    // 0000000137C8: BF800000
	s_nop 0                                                    // 0000000137CC: BF800000
	s_nop 0                                                    // 0000000137D0: BF800000
	s_nop 0                                                    // 0000000137D4: BF800000
	s_nop 0                                                    // 0000000137D8: BF800000
	s_nop 0                                                    // 0000000137DC: BF800000
	s_nop 0                                                    // 0000000137E0: BF800000
	s_nop 0                                                    // 0000000137E4: BF800000
	s_nop 0                                                    // 0000000137E8: BF800000
	s_nop 0                                                    // 0000000137EC: BF800000
	s_nop 0                                                    // 0000000137F0: BF800000
	s_nop 0                                                    // 0000000137F4: BF800000
	s_nop 0                                                    // 0000000137F8: BF800000
	s_nop 0                                                    // 0000000137FC: BF800000

0000000000013800 <scale_cvt_gfx1250>:
	s_clause 0x1                                               // 000000013800: BF850001
	s_load_b64 s[2:3], s[0:1], 0x10                            // 000000013804: F4002080 F8000010
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000001380C: F4004100 F8000000
	v_mul_u32_u24_e32 v4, 3, v0                                // 000000013814: 16080083
	v_lshlrev_b32_e32 v29, 5, v0                               // 000000013818: 303A0085
	s_wait_kmcnt 0x0                                           // 00000001381C: BFC70000
	s_clause 0x1                                               // 000000013820: BF850001
	global_load_b32 v1, v0, s[2:3] scale_offset                // 000000013824: EE050002 00010001 00000000
	global_load_b64 v[2:3], v0, s[6:7] scale_offset            // 000000013830: EE054006 00010002 00000000
	v_lshlrev_b32_e32 v4, 2, v4                                // 00000001383C: 30080882
	s_clause 0x1                                               // 000000013840: BF850001
	global_load_b32 v5, v0, s[6:7] scale_offset                // 000000013844: EE050006 00010005 00000000
	global_load_b96 v[26:28], v4, s[6:7]                       // 000000013850: EE058006 0000001A 00000004
	s_wait_loadcnt 0x3                                         // 00000001385C: BFC00003
	v_and_b32_e32 v1, 0xf0f0f0f, v1                            // 000000013860: 360202FF 0F0F0F0F
	s_wait_loadcnt 0x2                                         // 000000013868: BFC00002
	v_and_b32_e32 v3, 0x77777777, v3                           // 00000001386C: 360606FF 77777777
	v_and_b32_e32 v2, 0x77777777, v2                           // 000000013874: 360404FF 77777777
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000001387C: BF870093
	v_add_nc_u32_e32 v1, 0x78787878, v1                        // 000000013880: 4A0202FF 78787878
	v_cvt_scale_pk8_bf16_fp8 v[18:21], v[2:3], v1 scale_sel:3  // 000000013888: D6A91812 00020302
	v_cvt_scale_pk8_bf16_fp8 v[22:25], v[2:3], v1 scale_sel:8  // 000000013890: D6A94016 00020302
	s_wait_loadcnt 0x1                                         // 000000013898: BFC00001
	s_wait_xcnt 0x0                                            // 00000001389C: BFC50000
	v_cvt_scale_pk8_f32_fp4 v[2:9], v5, v1 scale_sel:5         // 0000000138A0: D6A12802 00020305
	s_wait_loadcnt 0x0                                         // 0000000138A8: BFC00000
	v_cvt_scale_pk16_f16_fp6 v[10:17], v[26:28], v1 scale_sel:1// 0000000138AC: D6C7080A 0002031A
	s_clause 0x5                                               // 0000000138B4: BF850005
	global_store_b128 v0, v[18:21], s[4:5] scale_offset        // 0000000138B8: EE074004 09010000 00000000
	global_store_b128 v0, v[22:25], s[4:5] offset:512 scale_offset// 0000000138C4: EE074004 0B010000 00020000
	global_store_b128 v29, v[6:9], s[4:5] offset:1040          // 0000000138D0: EE074004 03000000 0004101D
	global_store_b128 v29, v[2:5], s[4:5] offset:1024          // 0000000138DC: EE074004 01000000 0004001D
	global_store_b128 v29, v[14:17], s[4:5] offset:2064        // 0000000138E8: EE074004 07000000 0008101D
	global_store_b128 v29, v[10:13], s[4:5] offset:2048        // 0000000138F4: EE074004 05000000 0008001D
	s_endpgm                                                   // 000000013900: BFB00000
	s_nop 0                                                    // 000000013904: BF800000
	s_nop 0                                                    // 000000013908: BF800000
	s_nop 0                                                    // 00000001390C: BF800000
	s_nop 0                                                    // 000000013910: BF800000
	s_nop 0                                                    // 000000013914: BF800000
	s_nop 0                                                    // 000000013918: BF800000
	s_nop 0                                                    // 00000001391C: BF800000
	s_nop 0                                                    // 000000013920: BF800000
	s_nop 0                                                    // 000000013924: BF800000
	s_nop 0                                                    // 000000013928: BF800000
	s_nop 0                                                    // 00000001392C: BF800000
	s_nop 0                                                    // 000000013930: BF800000
	s_nop 0                                                    // 000000013934: BF800000
	s_nop 0                                                    // 000000013938: BF800000
	s_nop 0                                                    // 00000001393C: BF800000
	s_nop 0                                                    // 000000013940: BF800000
	s_nop 0                                                    // 000000013944: BF800000
	s_nop 0                                                    // 000000013948: BF800000
	s_nop 0                                                    // 00000001394C: BF800000
	s_nop 0                                                    // 000000013950: BF800000
	s_nop 0                                                    // 000000013954: BF800000
	s_nop 0                                                    // 000000013958: BF800000
	s_nop 0                                                    // 00000001395C: BF800000
	s_nop 0                                                    // 000000013960: BF800000
	s_nop 0                                                    // 000000013964: BF800000
	s_nop 0                                                    // 000000013968: BF800000
	s_nop 0                                                    // 00000001396C: BF800000
	s_nop 0                                                    // 000000013970: BF800000
	s_nop 0                                                    // 000000013974: BF800000
	s_nop 0                                                    // 000000013978: BF800000
	s_nop 0                                                    // 00000001397C: BF800000
	s_nop 0                                                    // 000000013980: BF800000
	s_nop 0                                                    // 000000013984: BF800000
	s_nop 0                                                    // 000000013988: BF800000
	s_nop 0                                                    // 00000001398C: BF800000
	s_nop 0                                                    // 000000013990: BF800000
	s_nop 0                                                    // 000000013994: BF800000
	s_nop 0                                                    // 000000013998: BF800000
	s_nop 0                                                    // 00000001399C: BF800000
	s_nop 0                                                    // 0000000139A0: BF800000
	s_nop 0                                                    // 0000000139A4: BF800000
	s_nop 0                                                    // 0000000139A8: BF800000
	s_nop 0                                                    // 0000000139AC: BF800000
	s_nop 0                                                    // 0000000139B0: BF800000
	s_nop 0                                                    // 0000000139B4: BF800000
	s_nop 0                                                    // 0000000139B8: BF800000
	s_nop 0                                                    // 0000000139BC: BF800000
	s_nop 0                                                    // 0000000139C0: BF800000
	s_nop 0                                                    // 0000000139C4: BF800000
	s_nop 0                                                    // 0000000139C8: BF800000
	s_nop 0                                                    // 0000000139CC: BF800000
	s_nop 0                                                    // 0000000139D0: BF800000
	s_nop 0                                                    // 0000000139D4: BF800000
	s_nop 0                                                    // 0000000139D8: BF800000
	s_nop 0                                                    // 0000000139DC: BF800000
	s_nop 0                                                    // 0000000139E0: BF800000
	s_nop 0                                                    // 0000000139E4: BF800000
	s_nop 0                                                    // 0000000139E8: BF800000
	s_nop 0                                                    // 0000000139EC: BF800000
	s_nop 0                                                    // 0000000139F0: BF800000
	s_nop 0                                                    // 0000000139F4: BF800000
	s_nop 0                                                    // 0000000139F8: BF800000
	s_nop 0                                                    // 0000000139FC: BF800000

0000000000013a00 <swizzle>:
	s_clause 0x1                                               // 000000013A00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000013A04: F4000080 F800002C
	s_load_b32 s4, s[0:1], 0x18                                // 000000013A0C: F4000100 F8000018
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 000000013A14: 9303FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000013A1C: 8B058F72
	s_add_co_i32 s3, s3, 1                                     // 000000013A20: 81038103
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000013A24: B886199C
	s_mul_i32 s3, ttmp9, s3                                    // 000000013A28: 96030375
	v_mov_b32_e32 v2, 0                                        // 000000013A2C: 7E040280
	s_add_co_i32 s5, s5, s3                                    // 000000013A30: 81050305
	s_wait_kmcnt 0x0                                           // 000000013A34: BFC70000
	s_and_b32 s7, s2, 0xffff                                   // 000000013A38: 8B07FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000013A40: BF068006
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000013A44: F4004000 F8000000
	s_cselect_b32 s5, ttmp9, s5                                // 000000013A4C: 98050575
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000013A50: BF870099
	v_mad_u32 v3, s5, s7, v0                                   // 000000013A54: D6350003 04000E05
	v_cmp_gt_i32_e32 vcc_lo, s4, v3                            // 000000013A5C: 7C880604
	s_and_saveexec_b32 s4, vcc_lo                              // 000000013A60: BE84206A
	s_cbranch_execz 4                                          // 000000013A64: BFA50004 <swizzle+0x78>
	s_wait_kmcnt 0x0                                           // 000000013A68: BFC70000
	global_load_b32 v2, v3, s[2:3] scale_offset                // 000000013A6C: EE050002 00010002 00000003
	s_wait_xcnt 0x0                                            // 000000013A78: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 000000013A7C: 8C7E047E
	s_wait_loadcnt 0x0                                         // 000000013A80: BFC00000
	ds_swizzle_b32 v0, v2 offset:swizzle(BITMASK_PERM,"ppipi") // 000000013A84: D8D4141F 00000002
	ds_swizzle_b32 v1, v2 offset:swizzle(BROADCAST,8,3)        // 000000013A8C: D8D40078 01000002
	ds_swizzle_b32 v2, v2 offset:swizzle(QUAD_PERM,2,0,3,1)    // 000000013A94: D8D48072 02000002
	s_wait_kmcnt 0x0                                           // 000000013A9C: BFC70000
	s_and_saveexec_b32 s2, vcc_lo                              // 000000013AA0: BE82206A
	s_cbranch_execz 10                                         // 000000013AA4: BFA5000A <swizzle+0xd0>
	v_lshl_add_u32 v4, v3, 1, v3                               // 000000013AA8: D6460004 040D0303
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000013AB0: BF870091
	v_ashrrev_i32_e32 v5, 31, v4                               // 000000013AB4: 340A089F
	v_lshl_add_u64 v[4:5], v[4:5], 2, s[0:1]                   // 000000013AB8: D6520004 00010504
	s_wait_dscnt 0x0                                           // 000000013AC0: BFC60000
	global_store_b96 v[4:5], v[0:2], off                       // 000000013AC4: EE07007C 00000000 00000004
	s_endpgm                                                   // 000000013AD0: BFB00000
	s_code_end                                                 // 000000013AD4: BF9F0000
	s_code_end                                                 // 000000013AD8: BF9F0000
	s_code_end                                                 // 000000013ADC: BF9F0000
	s_code_end                                                 // 000000013AE0: BF9F0000
	s_code_end                                                 // 000000013AE4: BF9F0000
	s_code_end                                                 // 000000013AE8: BF9F0000
	s_code_end                                                 // 000000013AEC: BF9F0000
	s_code_end                                                 // 000000013AF0: BF9F0000
	s_code_end                                                 // 000000013AF4: BF9F0000
	s_code_end                                                 // 000000013AF8: BF9F0000
	s_code_end                                                 // 000000013AFC: BF9F0000
	s_code_end                                                 // 000000013B00: BF9F0000
	s_code_end                                                 // 000000013B04: BF9F0000
	s_code_end                                                 // 000000013B08: BF9F0000
	s_code_end                                                 // 000000013B0C: BF9F0000
	s_code_end                                                 // 000000013B10: BF9F0000
	s_code_end                                                 // 000000013B14: BF9F0000
	s_code_end                                                 // 000000013B18: BF9F0000
	s_code_end                                                 // 000000013B1C: BF9F0000
	s_code_end                                                 // 000000013B20: BF9F0000
	s_code_end                                                 // 000000013B24: BF9F0000
	s_code_end                                                 // 000000013B28: BF9F0000
	s_code_end                                                 // 000000013B2C: BF9F0000
	s_code_end                                                 // 000000013B30: BF9F0000
	s_code_end                                                 // 000000013B34: BF9F0000
	s_code_end                                                 // 000000013B38: BF9F0000
	s_code_end                                                 // 000000013B3C: BF9F0000
	s_code_end                                                 // 000000013B40: BF9F0000
	s_code_end                                                 // 000000013B44: BF9F0000
	s_code_end                                                 // 000000013B48: BF9F0000
	s_code_end                                                 // 000000013B4C: BF9F0000
	s_code_end                                                 // 000000013B50: BF9F0000
	s_code_end                                                 // 000000013B54: BF9F0000
	s_code_end                                                 // 000000013B58: BF9F0000
	s_code_end                                                 // 000000013B5C: BF9F0000
	s_code_end                                                 // 000000013B60: BF9F0000
	s_code_end                                                 // 000000013B64: BF9F0000
	s_code_end                                                 // 000000013B68: BF9F0000
	s_code_end                                                 // 000000013B6C: BF9F0000
	s_code_end                                                 // 000000013B70: BF9F0000
	s_code_end                                                 // 000000013B74: BF9F0000
	s_code_end                                                 // 000000013B78: BF9F0000
	s_code_end                                                 // 000000013B7C: BF9F0000
	s_code_end                                                 // 000000013B80: BF9F0000
	s_code_end                                                 // 000000013B84: BF9F0000
	s_code_end                                                 // 000000013B88: BF9F0000
	s_code_end                                                 // 000000013B8C: BF9F0000
	s_code_end                                                 // 000000013B90: BF9F0000
	s_code_end                                                 // 000000013B94: BF9F0000
	s_code_end                                                 // 000000013B98: BF9F0000
	s_code_end                                                 // 000000013B9C: BF9F0000
	s_code_end                                                 // 000000013BA0: BF9F0000
	s_code_end                                                 // 000000013BA4: BF9F0000
	s_code_end                                                 // 000000013BA8: BF9F0000
	s_code_end                                                 // 000000013BAC: BF9F0000
	s_code_end                                                 // 000000013BB0: BF9F0000
	s_code_end                                                 // 000000013BB4: BF9F0000
	s_code_end                                                 // 000000013BB8: BF9F0000
	s_code_end                                                 // 000000013BBC: BF9F0000
	s_code_end                                                 // 000000013BC0: BF9F0000
	s_code_end                                                 // 000000013BC4: BF9F0000
	s_code_end                                                 // 000000013BC8: BF9F0000
	s_code_end                                                 // 000000013BCC: BF9F0000
	s_code_end                                                 // 000000013BD0: BF9F0000
	s_code_end                                                 // 000000013BD4: BF9F0000
	s_code_end                                                 // 000000013BD8: BF9F0000
	s_code_end                                                 // 000000013BDC: BF9F0000
	s_code_end                                                 // 000000013BE0: BF9F0000
	s_code_end                                                 // 000000013BE4: BF9F0000
	s_code_end                                                 // 000000013BE8: BF9F0000
	s_code_end                                                 // 000000013BEC: BF9F0000
	s_code_end                                                 // 000000013BF0: BF9F0000
	s_code_end                                                 // 000000013BF4: BF9F0000
	s_code_end                                                 // 000000013BF8: BF9F0000
	s_code_end                                                 // 000000013BFC: BF9F0000
	s_code_end                                                 // 000000013C00: BF9F0000
	s_code_end                                                 // 000000013C04: BF9F0000
	s_code_end                                                 // 000000013C08: BF9F0000
	s_code_end                                                 // 000000013C0C: BF9F0000
	s_code_end                                                 // 000000013C10: BF9F0000
	s_code_end                                                 // 000000013C14: BF9F0000
	s_code_end                                                 // 000000013C18: BF9F0000
	s_code_end                                                 // 000000013C1C: BF9F0000
	s_code_end                                                 // 000000013C20: BF9F0000
	s_code_end                                                 // 000000013C24: BF9F0000
	s_code_end                                                 // 000000013C28: BF9F0000
	s_code_end                                                 // 000000013C2C: BF9F0000
	s_code_end                                                 // 000000013C30: BF9F0000
	s_code_end                                                 // 000000013C34: BF9F0000
	s_code_end                                                 // 000000013C38: BF9F0000
	s_code_end                                                 // 000000013C3C: BF9F0000
	s_code_end                                                 // 000000013C40: BF9F0000
	s_code_end                                                 // 000000013C44: BF9F0000
	s_code_end                                                 // 000000013C48: BF9F0000
	s_code_end                                                 // 000000013C4C: BF9F0000
	s_code_end                                                 // 000000013C50: BF9F0000
	s_code_end                                                 // 000000013C54: BF9F0000
	s_code_end                                                 // 000000013C58: BF9F0000
	s_code_end                                                 // 000000013C5C: BF9F0000
	s_code_end                                                 // 000000013C60: BF9F0000
	s_code_end                                                 // 000000013C64: BF9F0000
	s_code_end                                                 // 000000013C68: BF9F0000
	s_code_end                                                 // 000000013C6C: BF9F0000
	s_code_end                                                 // 000000013C70: BF9F0000
	s_code_end                                                 // 000000013C74: BF9F0000
	s_code_end                                                 // 000000013C78: BF9F0000
	s_code_end                                                 // 000000013C7C: BF9F0000
