
/data/gfx1250/valu12.co:	file format elf64-amdgpu

Disassembly of section .text:

0000000000034000 <dpp_shr>:
	s_clause 0x1                                               // 000000034000: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000034004: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003400C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000034014: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003401C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000034020: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000034024: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000034028: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003402C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000034030: 81050405
	s_wait_kmcnt 0x0                                           // 000000034034: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000034038: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000034040: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000034044: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000034048: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003404C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000034050: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000034058: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003405C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000034060: D4C4007E 00020203
	s_cbranch_execz 25                                         // 000000034068: BFA50019 <dpp_shr+0xd0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003406C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000034074: 3402009F
	s_wait_kmcnt 0x0                                           // 000000034078: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003407C: BF870001
	v_lshl_add_u64 v[6:7], v[0:1], 2, s[2:3]                   // 000000034080: D6520006 00090500
	s_clause 0x1                                               // 000000034088: BF850001
	global_load_b32 v1, v0, s[2:3] offset:16 scale_offset      // 00000003408C: EE050002 00010001 00001000
	global_load_b128 v[2:5], v[6:7], off                       // 000000034098: EE05C07C 00000002 00000006
	s_wait_loadcnt 0x1                                         // 0000000340A4: BFC00001
	v_and_b32_e32 v1, 1, v1                                    // 0000000340A8: 36020281
	s_wait_loadcnt 0x0                                         // 0000000340AC: BFC00000
	v_cmp_ne_u32_e32 vcc_lo, 0, v1                             // 0000000340B0: 7C9A0280
	s_and_saveexec_b32 s20, vcc_lo                             // 0000000340B4: BE94206A
	v_mov_b32_dpp v5, v2 row_shr:1 row_mask:0xf bank_mask:0xf  // 0000000340B8: 7E0A02FA FF011102
	s_mov_b32 exec_lo, s20                                     // 0000000340C0: BEFE0014
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000340C4: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000340D0: BFB00000
	s_nop 0                                                    // 0000000340D4: BF800000
	s_nop 0                                                    // 0000000340D8: BF800000
	s_nop 0                                                    // 0000000340DC: BF800000
	s_nop 0                                                    // 0000000340E0: BF800000
	s_nop 0                                                    // 0000000340E4: BF800000
	s_nop 0                                                    // 0000000340E8: BF800000
	s_nop 0                                                    // 0000000340EC: BF800000
	s_nop 0                                                    // 0000000340F0: BF800000
	s_nop 0                                                    // 0000000340F4: BF800000
	s_nop 0                                                    // 0000000340F8: BF800000
	s_nop 0                                                    // 0000000340FC: BF800000

0000000000034100 <dpp_shr_bc>:
	s_clause 0x1                                               // 000000034100: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000034104: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003410C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000034114: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003411C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000034120: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000034124: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000034128: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003412C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000034130: 81050405
	s_wait_kmcnt 0x0                                           // 000000034134: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000034138: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000034140: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000034144: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000034148: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003414C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000034150: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000034158: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003415C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000034160: D4C4007E 00020203
	s_cbranch_execz 25                                         // 000000034168: BFA50019 <dpp_shr_bc+0xd0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003416C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000034174: 3402009F
	s_wait_kmcnt 0x0                                           // 000000034178: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003417C: BF870001
	v_lshl_add_u64 v[6:7], v[0:1], 2, s[2:3]                   // 000000034180: D6520006 00090500
	s_clause 0x1                                               // 000000034188: BF850001
	global_load_b32 v1, v0, s[2:3] offset:16 scale_offset      // 00000003418C: EE050002 00010001 00001000
	global_load_b128 v[2:5], v[6:7], off                       // 000000034198: EE05C07C 00000002 00000006
	s_wait_loadcnt 0x1                                         // 0000000341A4: BFC00001
	v_and_b32_e32 v1, 1, v1                                    // 0000000341A8: 36020281
	s_wait_loadcnt 0x0                                         // 0000000341AC: BFC00000
	v_cmp_ne_u32_e32 vcc_lo, 0, v1                             // 0000000341B0: 7C9A0280
	s_and_saveexec_b32 s20, vcc_lo                             // 0000000341B4: BE94206A
	v_mov_b32_dpp v5, v2 row_shr:1 row_mask:0xf bank_mask:0xf bound_ctrl:1// 0000000341B8: 7E0A02FA FF091102
	s_mov_b32 exec_lo, s20                                     // 0000000341C0: BEFE0014
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000341C4: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000341D0: BFB00000
	s_nop 0                                                    // 0000000341D4: BF800000
	s_nop 0                                                    // 0000000341D8: BF800000
	s_nop 0                                                    // 0000000341DC: BF800000
	s_nop 0                                                    // 0000000341E0: BF800000
	s_nop 0                                                    // 0000000341E4: BF800000
	s_nop 0                                                    // 0000000341E8: BF800000
	s_nop 0                                                    // 0000000341EC: BF800000
	s_nop 0                                                    // 0000000341F0: BF800000
	s_nop 0                                                    // 0000000341F4: BF800000
	s_nop 0                                                    // 0000000341F8: BF800000
	s_nop 0                                                    // 0000000341FC: BF800000

0000000000034200 <dpp_shr_fi>:
	s_clause 0x1                                               // 000000034200: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000034204: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003420C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000034214: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003421C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000034220: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000034224: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000034228: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003422C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000034230: 81050405
	s_wait_kmcnt 0x0                                           // 000000034234: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000034238: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000034240: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000034244: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000034248: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003424C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000034250: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000034258: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003425C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000034260: D4C4007E 00020203
	s_cbranch_execz 25                                         // 000000034268: BFA50019 <dpp_shr_fi+0xd0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003426C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000034274: 3402009F
	s_wait_kmcnt 0x0                                           // 000000034278: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003427C: BF870001
	v_lshl_add_u64 v[6:7], v[0:1], 2, s[2:3]                   // 000000034280: D6520006 00090500
	s_clause 0x1                                               // 000000034288: BF850001
	global_load_b32 v1, v0, s[2:3] offset:16 scale_offset      // 00000003428C: EE050002 00010001 00001000
	global_load_b128 v[2:5], v[6:7], off                       // 000000034298: EE05C07C 00000002 00000006
	s_wait_loadcnt 0x1                                         // 0000000342A4: BFC00001
	v_and_b32_e32 v1, 1, v1                                    // 0000000342A8: 36020281
	s_wait_loadcnt 0x0                                         // 0000000342AC: BFC00000
	v_cmp_ne_u32_e32 vcc_lo, 0, v1                             // 0000000342B0: 7C9A0280
	s_and_saveexec_b32 s20, vcc_lo                             // 0000000342B4: BE94206A
	v_mov_b32_dpp v5, v2 row_shr:1 row_mask:0xf bank_mask:0xf fi:1// 0000000342B8: 7E0A02FA FF051102
	s_mov_b32 exec_lo, s20                                     // 0000000342C0: BEFE0014
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000342C4: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000342D0: BFB00000
	s_nop 0                                                    // 0000000342D4: BF800000
	s_nop 0                                                    // 0000000342D8: BF800000
	s_nop 0                                                    // 0000000342DC: BF800000
	s_nop 0                                                    // 0000000342E0: BF800000
	s_nop 0                                                    // 0000000342E4: BF800000
	s_nop 0                                                    // 0000000342E8: BF800000
	s_nop 0                                                    // 0000000342EC: BF800000
	s_nop 0                                                    // 0000000342F0: BF800000
	s_nop 0                                                    // 0000000342F4: BF800000
	s_nop 0                                                    // 0000000342F8: BF800000
	s_nop 0                                                    // 0000000342FC: BF800000

0000000000034300 <dpp8_partial>:
	s_clause 0x1                                               // 000000034300: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000034304: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003430C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000034314: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003431C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000034320: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000034324: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000034328: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003432C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000034330: 81050405
	s_wait_kmcnt 0x0                                           // 000000034334: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000034338: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000034340: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000034344: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000034348: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003434C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000034350: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000034358: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003435C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000034360: D4C4007E 00020203
	s_cbranch_execz 25                                         // 000000034368: BFA50019 <dpp8_partial+0xd0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003436C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000034374: 3402009F
	s_wait_kmcnt 0x0                                           // 000000034378: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003437C: BF870001
	v_lshl_add_u64 v[6:7], v[0:1], 2, s[2:3]                   // 000000034380: D6520006 00090500
	s_clause 0x1                                               // 000000034388: BF850001
	global_load_b32 v1, v0, s[2:3] offset:16 scale_offset      // 00000003438C: EE050002 00010001 00001000
	global_load_b128 v[2:5], v[6:7], off                       // 000000034398: EE05C07C 00000002 00000006
	s_wait_loadcnt 0x1                                         // 0000000343A4: BFC00001
	v_and_b32_e32 v1, 1, v1                                    // 0000000343A8: 36020281
	s_wait_loadcnt 0x0                                         // 0000000343AC: BFC00000
	v_cmp_ne_u32_e32 vcc_lo, 0, v1                             // 0000000343B0: 7C9A0280
	s_and_saveexec_b32 s20, vcc_lo                             // 0000000343B4: BE94206A
	v_mov_b32_dpp v5, v2 dpp8:[7,6,5,4,3,2,1,0]                // 0000000343B8: 7E0A02E9 05397702
	s_mov_b32 exec_lo, s20                                     // 0000000343C0: BEFE0014
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000343C4: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000343D0: BFB00000
	s_nop 0                                                    // 0000000343D4: BF800000
	s_nop 0                                                    // 0000000343D8: BF800000
	s_nop 0                                                    // 0000000343DC: BF800000
	s_nop 0                                                    // 0000000343E0: BF800000
	s_nop 0                                                    // 0000000343E4: BF800000
	s_nop 0                                                    // 0000000343E8: BF800000
	s_nop 0                                                    // 0000000343EC: BF800000
	s_nop 0                                                    // 0000000343F0: BF800000
	s_nop 0                                                    // 0000000343F4: BF800000
	s_nop 0                                                    // 0000000343F8: BF800000
	s_nop 0                                                    // 0000000343FC: BF800000

0000000000034400 <dpp8_fi_partial>:
	s_clause 0x1                                               // 000000034400: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000034404: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003440C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000034414: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003441C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000034420: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000034424: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000034428: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003442C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000034430: 81050405
	s_wait_kmcnt 0x0                                           // 000000034434: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000034438: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000034440: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000034444: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000034448: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003444C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000034450: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000034458: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003445C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000034460: D4C4007E 00020203
	s_cbranch_execz 25                                         // 000000034468: BFA50019 <dpp8_fi_partial+0xd0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003446C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000034474: 3402009F
	s_wait_kmcnt 0x0                                           // 000000034478: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003447C: BF870001
	v_lshl_add_u64 v[6:7], v[0:1], 2, s[2:3]                   // 000000034480: D6520006 00090500
	s_clause 0x1                                               // 000000034488: BF850001
	global_load_b32 v1, v0, s[2:3] offset:16 scale_offset      // 00000003448C: EE050002 00010001 00001000
	global_load_b128 v[2:5], v[6:7], off                       // 000000034498: EE05C07C 00000002 00000006
	s_wait_loadcnt 0x1                                         // 0000000344A4: BFC00001
	v_and_b32_e32 v1, 1, v1                                    // 0000000344A8: 36020281
	s_wait_loadcnt 0x0                                         // 0000000344AC: BFC00000
	v_cmp_ne_u32_e32 vcc_lo, 0, v1                             // 0000000344B0: 7C9A0280
	s_and_saveexec_b32 s20, vcc_lo                             // 0000000344B4: BE94206A
	v_mov_b32_dpp v5, v2 dpp8:[7,6,5,4,3,2,1,0] fi:1           // 0000000344B8: 7E0A02EA 05397702
	s_mov_b32 exec_lo, s20                                     // 0000000344C0: BEFE0014
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000344C4: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000344D0: BFB00000
	s_nop 0                                                    // 0000000344D4: BF800000
	s_nop 0                                                    // 0000000344D8: BF800000
	s_nop 0                                                    // 0000000344DC: BF800000
	s_nop 0                                                    // 0000000344E0: BF800000
	s_nop 0                                                    // 0000000344E4: BF800000
	s_nop 0                                                    // 0000000344E8: BF800000
	s_nop 0                                                    // 0000000344EC: BF800000
	s_nop 0                                                    // 0000000344F0: BF800000
	s_nop 0                                                    // 0000000344F4: BF800000
	s_nop 0                                                    // 0000000344F8: BF800000
	s_nop 0                                                    // 0000000344FC: BF800000

0000000000034500 <perm_dpp_shr_fi>:
	s_clause 0x1                                               // 000000034500: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000034504: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003450C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000034514: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003451C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000034520: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000034524: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000034528: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003452C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000034530: 81050405
	s_wait_kmcnt 0x0                                           // 000000034534: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000034538: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000034540: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000034544: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000034548: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003454C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000034550: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000034558: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003455C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000034560: D4C4007E 00020203
	s_cbranch_execz 26                                         // 000000034568: BFA5001A <perm_dpp_shr_fi+0xd4>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003456C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000034574: 3402009F
	s_wait_kmcnt 0x0                                           // 000000034578: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003457C: BF870001
	v_lshl_add_u64 v[6:7], v[0:1], 2, s[2:3]                   // 000000034580: D6520006 00090500
	s_clause 0x1                                               // 000000034588: BF850001
	global_load_b32 v1, v0, s[2:3] offset:16 scale_offset      // 00000003458C: EE050002 00010001 00001000
	global_load_b128 v[2:5], v[6:7], off                       // 000000034598: EE05C07C 00000002 00000006
	s_wait_loadcnt 0x1                                         // 0000000345A4: BFC00001
	v_and_b32_e32 v1, 1, v1                                    // 0000000345A8: 36020281
	s_wait_loadcnt 0x0                                         // 0000000345AC: BFC00000
	v_cmp_ne_u32_e32 vcc_lo, 0, v1                             // 0000000345B0: 7C9A0280
	s_and_saveexec_b32 s20, vcc_lo                             // 0000000345B4: BE94206A
	v_perm_b32_e64_dpp v5, v2, v3, v4 row_shr:1 row_mask:0xf bank_mask:0xf fi:1// 0000000345B8: D6440005 041206FA FF051102
	s_mov_b32 exec_lo, s20                                     // 0000000345C4: BEFE0014
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000345C8: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000345D4: BFB00000
	s_nop 0                                                    // 0000000345D8: BF800000
	s_nop 0                                                    // 0000000345DC: BF800000
	s_nop 0                                                    // 0000000345E0: BF800000
	s_nop 0                                                    // 0000000345E4: BF800000
	s_nop 0                                                    // 0000000345E8: BF800000
	s_nop 0                                                    // 0000000345EC: BF800000
	s_nop 0                                                    // 0000000345F0: BF800000
	s_nop 0                                                    // 0000000345F4: BF800000
	s_nop 0                                                    // 0000000345F8: BF800000
	s_nop 0                                                    // 0000000345FC: BF800000

0000000000034600 <fma_mix_dpp_mods>:
	s_clause 0x1                                               // 000000034600: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000034604: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003460C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000034614: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003461C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000034620: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000034624: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000034628: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003462C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000034630: 81050405
	s_wait_kmcnt 0x0                                           // 000000034634: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000034638: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000034640: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000034644: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000034648: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003464C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000034650: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000034658: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003465C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000034660: D4C4007E 00020203
	s_cbranch_execz 21                                         // 000000034668: BFA50015 <fma_mix_dpp_mods+0xc0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003466C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000034674: 3402009F
	s_wait_kmcnt 0x0                                           // 000000034678: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003467C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000034680: D6520002 00090500
	global_load_b96 v[6:8], v[2:3], off                        // 000000034688: EE05807C 00000006 00000002
	s_wait_loadcnt 0x0                                         // 000000034694: BFC00000
	v_mov_b32_e32 v3, v6                                       // 000000034698: 7E060306
	v_mov_b32_e32 v2, v7                                       // 00000003469C: 7E040307
	v_mov_b32_e32 v5, v8                                       // 0000000346A0: 7E0A0308
	v_fma_mix_f32_e64_dpp v4, v3, v2, v5 quad_perm:[1,0,3,2] row_mask:0xf bank_mask:0xf// 0000000346A4: CC200004 041604FA FFF0B103
	v_mov_b32_e32 v1, v4                                       // 0000000346B0: 7E020304
	global_store_b32 v0, v1, s[0:1] scale_offset               // 0000000346B4: EE068000 00810000 00000000
	s_endpgm                                                   // 0000000346C0: BFB00000
	s_nop 0                                                    // 0000000346C4: BF800000
	s_nop 0                                                    // 0000000346C8: BF800000
	s_nop 0                                                    // 0000000346CC: BF800000
	s_nop 0                                                    // 0000000346D0: BF800000
	s_nop 0                                                    // 0000000346D4: BF800000
	s_nop 0                                                    // 0000000346D8: BF800000
	s_nop 0                                                    // 0000000346DC: BF800000
	s_nop 0                                                    // 0000000346E0: BF800000
	s_nop 0                                                    // 0000000346E4: BF800000
	s_nop 0                                                    // 0000000346E8: BF800000
	s_nop 0                                                    // 0000000346EC: BF800000
	s_nop 0                                                    // 0000000346F0: BF800000
	s_nop 0                                                    // 0000000346F4: BF800000
	s_nop 0                                                    // 0000000346F8: BF800000
	s_nop 0                                                    // 0000000346FC: BF800000

0000000000034700 <minimum3_f32>:
	s_clause 0x1                                               // 000000034700: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000034704: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003470C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000034714: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003471C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000034720: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000034724: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000034728: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003472C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000034730: 81050405
	s_wait_kmcnt 0x0                                           // 000000034734: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000034738: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000034740: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000034744: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000034748: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003474C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000034750: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000034758: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003475C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000034760: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000034768: BFA50010 <minimum3_f32+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003476C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000034774: 3402009F
	s_wait_kmcnt 0x0                                           // 000000034778: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003477C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000034780: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000034788: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000034794: BFC00000
	v_minimum3_f32 v5, v2, v3, v4                              // 000000034798: D62D0005 04120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000347A0: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000347AC: BFB00000
	s_nop 0                                                    // 0000000347B0: BF800000
	s_nop 0                                                    // 0000000347B4: BF800000
	s_nop 0                                                    // 0000000347B8: BF800000
	s_nop 0                                                    // 0000000347BC: BF800000
	s_nop 0                                                    // 0000000347C0: BF800000
	s_nop 0                                                    // 0000000347C4: BF800000
	s_nop 0                                                    // 0000000347C8: BF800000
	s_nop 0                                                    // 0000000347CC: BF800000
	s_nop 0                                                    // 0000000347D0: BF800000
	s_nop 0                                                    // 0000000347D4: BF800000
	s_nop 0                                                    // 0000000347D8: BF800000
	s_nop 0                                                    // 0000000347DC: BF800000
	s_nop 0                                                    // 0000000347E0: BF800000
	s_nop 0                                                    // 0000000347E4: BF800000
	s_nop 0                                                    // 0000000347E8: BF800000
	s_nop 0                                                    // 0000000347EC: BF800000
	s_nop 0                                                    // 0000000347F0: BF800000
	s_nop 0                                                    // 0000000347F4: BF800000
	s_nop 0                                                    // 0000000347F8: BF800000
	s_nop 0                                                    // 0000000347FC: BF800000

0000000000034800 <maximum3_f32>:
	s_clause 0x1                                               // 000000034800: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000034804: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003480C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000034814: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003481C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000034820: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000034824: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000034828: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003482C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000034830: 81050405
	s_wait_kmcnt 0x0                                           // 000000034834: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000034838: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000034840: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000034844: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000034848: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003484C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000034850: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000034858: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003485C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000034860: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000034868: BFA50010 <maximum3_f32+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003486C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000034874: 3402009F
	s_wait_kmcnt 0x0                                           // 000000034878: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003487C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000034880: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000034888: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000034894: BFC00000
	v_maximum3_f32 v5, v2, v3, v4                              // 000000034898: D62E0005 04120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000348A0: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000348AC: BFB00000
	s_nop 0                                                    // 0000000348B0: BF800000
	s_nop 0                                                    // 0000000348B4: BF800000
	s_nop 0                                                    // 0000000348B8: BF800000
	s_nop 0                                                    // 0000000348BC: BF800000
	s_nop 0                                                    // 0000000348C0: BF800000
	s_nop 0                                                    // 0000000348C4: BF800000
	s_nop 0                                                    // 0000000348C8: BF800000
	s_nop 0                                                    // 0000000348CC: BF800000
	s_nop 0                                                    // 0000000348D0: BF800000
	s_nop 0                                                    // 0000000348D4: BF800000
	s_nop 0                                                    // 0000000348D8: BF800000
	s_nop 0                                                    // 0000000348DC: BF800000
	s_nop 0                                                    // 0000000348E0: BF800000
	s_nop 0                                                    // 0000000348E4: BF800000
	s_nop 0                                                    // 0000000348E8: BF800000
	s_nop 0                                                    // 0000000348EC: BF800000
	s_nop 0                                                    // 0000000348F0: BF800000
	s_nop 0                                                    // 0000000348F4: BF800000
	s_nop 0                                                    // 0000000348F8: BF800000
	s_nop 0                                                    // 0000000348FC: BF800000

0000000000034900 <maximum3_f32_mods>:
	s_clause 0x1                                               // 000000034900: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000034904: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003490C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000034914: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003491C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000034920: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000034924: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000034928: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003492C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000034930: 81050405
	s_wait_kmcnt 0x0                                           // 000000034934: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000034938: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000034940: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000034944: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000034948: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003494C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000034950: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000034958: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003495C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000034960: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000034968: BFA50010 <maximum3_f32_mods+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003496C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000034974: 3402009F
	s_wait_kmcnt 0x0                                           // 000000034978: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003497C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000034980: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000034988: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000034994: BFC00000
	v_maximum3_f32 v5, -v2, |v3|, v4 clamp                     // 000000034998: D62E8205 24120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000349A0: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000349AC: BFB00000
	s_nop 0                                                    // 0000000349B0: BF800000
	s_nop 0                                                    // 0000000349B4: BF800000
	s_nop 0                                                    // 0000000349B8: BF800000
	s_nop 0                                                    // 0000000349BC: BF800000
	s_nop 0                                                    // 0000000349C0: BF800000
	s_nop 0                                                    // 0000000349C4: BF800000
	s_nop 0                                                    // 0000000349C8: BF800000
	s_nop 0                                                    // 0000000349CC: BF800000
	s_nop 0                                                    // 0000000349D0: BF800000
	s_nop 0                                                    // 0000000349D4: BF800000
	s_nop 0                                                    // 0000000349D8: BF800000
	s_nop 0                                                    // 0000000349DC: BF800000
	s_nop 0                                                    // 0000000349E0: BF800000
	s_nop 0                                                    // 0000000349E4: BF800000
	s_nop 0                                                    // 0000000349E8: BF800000
	s_nop 0                                                    // 0000000349EC: BF800000
	s_nop 0                                                    // 0000000349F0: BF800000
	s_nop 0                                                    // 0000000349F4: BF800000
	s_nop 0                                                    // 0000000349F8: BF800000
	s_nop 0                                                    // 0000000349FC: BF800000

0000000000034a00 <pk_minimum3_f16>:
	s_clause 0x1                                               // 000000034A00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000034A04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000034A0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000034A14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000034A1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000034A20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000034A24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000034A28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000034A2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000034A30: 81050405
	s_wait_kmcnt 0x0                                           // 000000034A34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000034A38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000034A40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000034A44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000034A48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000034A4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000034A50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000034A58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000034A5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000034A60: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000034A68: BFA50010 <pk_minimum3_f16+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000034A6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000034A74: 3402009F
	s_wait_kmcnt 0x0                                           // 000000034A78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000034A7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000034A80: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000034A88: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000034A94: BFC00000
	v_pk_minimum3_f16 v5, v2, v3, v4                           // 000000034A98: CC364005 1C120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 000000034AA0: EE068000 02810000 00000000
	s_endpgm                                                   // 000000034AAC: BFB00000
	s_nop 0                                                    // 000000034AB0: BF800000
	s_nop 0                                                    // 000000034AB4: BF800000
	s_nop 0                                                    // 000000034AB8: BF800000
	s_nop 0                                                    // 000000034ABC: BF800000
	s_nop 0                                                    // 000000034AC0: BF800000
	s_nop 0                                                    // 000000034AC4: BF800000
	s_nop 0                                                    // 000000034AC8: BF800000
	s_nop 0                                                    // 000000034ACC: BF800000
	s_nop 0                                                    // 000000034AD0: BF800000
	s_nop 0                                                    // 000000034AD4: BF800000
	s_nop 0                                                    // 000000034AD8: BF800000
	s_nop 0                                                    // 000000034ADC: BF800000
	s_nop 0                                                    // 000000034AE0: BF800000
	s_nop 0                                                    // 000000034AE4: BF800000
	s_nop 0                                                    // 000000034AE8: BF800000
	s_nop 0                                                    // 000000034AEC: BF800000
	s_nop 0                                                    // 000000034AF0: BF800000
	s_nop 0                                                    // 000000034AF4: BF800000
	s_nop 0                                                    // 000000034AF8: BF800000
	s_nop 0                                                    // 000000034AFC: BF800000

0000000000034b00 <pk_maximum3_f16>:
	s_clause 0x1                                               // 000000034B00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000034B04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000034B0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000034B14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000034B1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000034B20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000034B24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000034B28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000034B2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000034B30: 81050405
	s_wait_kmcnt 0x0                                           // 000000034B34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000034B38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000034B40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000034B44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000034B48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000034B4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000034B50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000034B58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000034B5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000034B60: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000034B68: BFA50010 <pk_maximum3_f16+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000034B6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000034B74: 3402009F
	s_wait_kmcnt 0x0                                           // 000000034B78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000034B7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000034B80: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000034B88: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000034B94: BFC00000
	v_pk_maximum3_f16 v5, v2, v3, v4                           // 000000034B98: CC374005 1C120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 000000034BA0: EE068000 02810000 00000000
	s_endpgm                                                   // 000000034BAC: BFB00000
	s_nop 0                                                    // 000000034BB0: BF800000
	s_nop 0                                                    // 000000034BB4: BF800000
	s_nop 0                                                    // 000000034BB8: BF800000
	s_nop 0                                                    // 000000034BBC: BF800000
	s_nop 0                                                    // 000000034BC0: BF800000
	s_nop 0                                                    // 000000034BC4: BF800000
	s_nop 0                                                    // 000000034BC8: BF800000
	s_nop 0                                                    // 000000034BCC: BF800000
	s_nop 0                                                    // 000000034BD0: BF800000
	s_nop 0                                                    // 000000034BD4: BF800000
	s_nop 0                                                    // 000000034BD8: BF800000
	s_nop 0                                                    // 000000034BDC: BF800000
	s_nop 0                                                    // 000000034BE0: BF800000
	s_nop 0                                                    // 000000034BE4: BF800000
	s_nop 0                                                    // 000000034BE8: BF800000
	s_nop 0                                                    // 000000034BEC: BF800000
	s_nop 0                                                    // 000000034BF0: BF800000
	s_nop 0                                                    // 000000034BF4: BF800000
	s_nop 0                                                    // 000000034BF8: BF800000
	s_nop 0                                                    // 000000034BFC: BF800000

0000000000034c00 <pk_maximum3_f16_sel>:
	s_clause 0x1                                               // 000000034C00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000034C04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000034C0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000034C14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000034C1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000034C20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000034C24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000034C28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000034C2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000034C30: 81050405
	s_wait_kmcnt 0x0                                           // 000000034C34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000034C38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000034C40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000034C44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000034C48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000034C4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000034C50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000034C58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000034C5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000034C60: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000034C68: BFA50010 <pk_maximum3_f16_sel+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000034C6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000034C74: 3402009F
	s_wait_kmcnt 0x0                                           // 000000034C78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000034C7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000034C80: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000034C88: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000034C94: BFC00000
	v_pk_maximum3_f16 v5, v2, v3, v4 op_sel:[1,0,0] op_sel_hi:[0,1,0] neg_lo:[0,1,0]// 000000034C98: CC370805 54120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 000000034CA0: EE068000 02810000 00000000
	s_endpgm                                                   // 000000034CAC: BFB00000
	s_nop 0                                                    // 000000034CB0: BF800000
	s_nop 0                                                    // 000000034CB4: BF800000
	s_nop 0                                                    // 000000034CB8: BF800000
	s_nop 0                                                    // 000000034CBC: BF800000
	s_nop 0                                                    // 000000034CC0: BF800000
	s_nop 0                                                    // 000000034CC4: BF800000
	s_nop 0                                                    // 000000034CC8: BF800000
	s_nop 0                                                    // 000000034CCC: BF800000
	s_nop 0                                                    // 000000034CD0: BF800000
	s_nop 0                                                    // 000000034CD4: BF800000
	s_nop 0                                                    // 000000034CD8: BF800000
	s_nop 0                                                    // 000000034CDC: BF800000
	s_nop 0                                                    // 000000034CE0: BF800000
	s_nop 0                                                    // 000000034CE4: BF800000
	s_nop 0                                                    // 000000034CE8: BF800000
	s_nop 0                                                    // 000000034CEC: BF800000
	s_nop 0                                                    // 000000034CF0: BF800000
	s_nop 0                                                    // 000000034CF4: BF800000
	s_nop 0                                                    // 000000034CF8: BF800000
	s_nop 0                                                    // 000000034CFC: BF800000

0000000000034d00 <pk_fmac_f16>:
	s_clause 0x1                                               // 000000034D00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000034D04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000034D0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000034D14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000034D1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000034D20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000034D24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000034D28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000034D2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000034D30: 81050405
	s_wait_kmcnt 0x0                                           // 000000034D34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000034D38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000034D40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000034D44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000034D48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000034D4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000034D50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000034D58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000034D5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000034D60: D4C4007E 00020203
	s_cbranch_execz 19                                         // 000000034D68: BFA50013 <pk_fmac_f16+0xb8>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000034D6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000034D74: 3402009F
	s_wait_kmcnt 0x0                                           // 000000034D78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000034D7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000034D80: D6520002 00090500
	s_clause 0x1                                               // 000000034D88: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 000000034D8C: EE050002 00010001 00000C00
	global_load_b64 v[4:5], v[2:3], off                        // 000000034D98: EE05407C 00000004 00000002
	s_wait_loadcnt 0x0                                         // 000000034DA4: BFC00000
	v_pk_fmac_f16 v1, v4, v5                                   // 000000034DA8: 78020B04
	global_store_b32 v0, v1, s[0:1] scale_offset               // 000000034DAC: EE068000 00810000 00000000
	s_endpgm                                                   // 000000034DB8: BFB00000
	s_nop 0                                                    // 000000034DBC: BF800000
	s_nop 0                                                    // 000000034DC0: BF800000
	s_nop 0                                                    // 000000034DC4: BF800000
	s_nop 0                                                    // 000000034DC8: BF800000
	s_nop 0                                                    // 000000034DCC: BF800000
	s_nop 0                                                    // 000000034DD0: BF800000
	s_nop 0                                                    // 000000034DD4: BF800000
	s_nop 0                                                    // 000000034DD8: BF800000
	s_nop 0                                                    // 000000034DDC: BF800000
	s_nop 0                                                    // 000000034DE0: BF800000
	s_nop 0                                                    // 000000034DE4: BF800000
	s_nop 0                                                    // 000000034DE8: BF800000
	s_nop 0                                                    // 000000034DEC: BF800000
	s_nop 0                                                    // 000000034DF0: BF800000
	s_nop 0                                                    // 000000034DF4: BF800000
	s_nop 0                                                    // 000000034DF8: BF800000
	s_nop 0                                                    // 000000034DFC: BF800000

0000000000034e00 <tanh_f32>:
	s_clause 0x1                                               // 000000034E00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000034E04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000034E0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000034E14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000034E1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000034E20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000034E24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000034E28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000034E2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000034E30: 81050405
	s_wait_kmcnt 0x0                                           // 000000034E34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000034E38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000034E40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000034E44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000034E48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000034E4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000034E50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000034E58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000034E5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000034E60: D4C4007E 00020203
	s_cbranch_execz 15                                         // 000000034E68: BFA5000F <tanh_f32+0xa8>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000034E6C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 000000034E74: BFC70000
	s_clause 0x1                                               // 000000034E78: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 000000034E7C: EE050002 00010001 00000C00
	global_load_b32 v2, v0, s[2:3] scale_offset                // 000000034E88: EE050002 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000034E94: BFC00000
	v_tanh_f32_e32 v1, v2                                      // 000000034E98: 7E023D02
	global_store_b32 v0, v1, s[0:1] scale_offset               // 000000034E9C: EE068000 00810000 00000000
	s_endpgm                                                   // 000000034EA8: BFB00000
	s_nop 0                                                    // 000000034EAC: BF800000
	s_nop 0                                                    // 000000034EB0: BF800000
	s_nop 0                                                    // 000000034EB4: BF800000
	s_nop 0                                                    // 000000034EB8: BF800000
	s_nop 0                                                    // 000000034EBC: BF800000
	s_nop 0                                                    // 000000034EC0: BF800000
	s_nop 0                                                    // 000000034EC4: BF800000
	s_nop 0                                                    // 000000034EC8: BF800000
	s_nop 0                                                    // 000000034ECC: BF800000
	s_nop 0                                                    // 000000034ED0: BF800000
	s_nop 0                                                    // 000000034ED4: BF800000
	s_nop 0                                                    // 000000034ED8: BF800000
	s_nop 0                                                    // 000000034EDC: BF800000
	s_nop 0                                                    // 000000034EE0: BF800000
	s_nop 0                                                    // 000000034EE4: BF800000
	s_nop 0                                                    // 000000034EE8: BF800000
	s_nop 0                                                    // 000000034EEC: BF800000
	s_nop 0                                                    // 000000034EF0: BF800000
	s_nop 0                                                    // 000000034EF4: BF800000
	s_nop 0                                                    // 000000034EF8: BF800000
	s_nop 0                                                    // 000000034EFC: BF800000

0000000000034f00 <tanh_f16>:
	s_clause 0x1                                               // 000000034F00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000034F04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000034F0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000034F14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000034F1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000034F20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000034F24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000034F28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000034F2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000034F30: 81050405
	s_wait_kmcnt 0x0                                           // 000000034F34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000034F38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000034F40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000034F44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000034F48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000034F4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000034F50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000034F58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000034F5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000034F60: D4C4007E 00020203
	s_cbranch_execz 15                                         // 000000034F68: BFA5000F <tanh_f16+0xa8>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000034F6C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 000000034F74: BFC70000
	s_clause 0x1                                               // 000000034F78: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 000000034F7C: EE050002 00010001 00000C00
	global_load_b32 v2, v0, s[2:3] scale_offset                // 000000034F88: EE050002 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000034F94: BFC00000
	v_tanh_f16_e32 v1, v2                                      // 000000034F98: 7E023F02
	global_store_b32 v0, v1, s[0:1] scale_offset               // 000000034F9C: EE068000 00810000 00000000
	s_endpgm                                                   // 000000034FA8: BFB00000
	s_nop 0                                                    // 000000034FAC: BF800000
	s_nop 0                                                    // 000000034FB0: BF800000
	s_nop 0                                                    // 000000034FB4: BF800000
	s_nop 0                                                    // 000000034FB8: BF800000
	s_nop 0                                                    // 000000034FBC: BF800000
	s_nop 0                                                    // 000000034FC0: BF800000
	s_nop 0                                                    // 000000034FC4: BF800000
	s_nop 0                                                    // 000000034FC8: BF800000
	s_nop 0                                                    // 000000034FCC: BF800000
	s_nop 0                                                    // 000000034FD0: BF800000
	s_nop 0                                                    // 000000034FD4: BF800000
	s_nop 0                                                    // 000000034FD8: BF800000
	s_nop 0                                                    // 000000034FDC: BF800000
	s_nop 0                                                    // 000000034FE0: BF800000
	s_nop 0                                                    // 000000034FE4: BF800000
	s_nop 0                                                    // 000000034FE8: BF800000
	s_nop 0                                                    // 000000034FEC: BF800000
	s_nop 0                                                    // 000000034FF0: BF800000
	s_nop 0                                                    // 000000034FF4: BF800000
	s_nop 0                                                    // 000000034FF8: BF800000
	s_nop 0                                                    // 000000034FFC: BF800000

0000000000035000 <tanh_bf16>:
	s_clause 0x1                                               // 000000035000: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000035004: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003500C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000035014: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003501C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000035020: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000035024: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000035028: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003502C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000035030: 81050405
	s_wait_kmcnt 0x0                                           // 000000035034: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000035038: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000035040: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000035044: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000035048: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003504C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000035050: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000035058: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003505C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000035060: D4C4007E 00020203
	s_cbranch_execz 15                                         // 000000035068: BFA5000F <tanh_bf16+0xa8>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003506C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 000000035074: BFC70000
	s_clause 0x1                                               // 000000035078: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 00000003507C: EE050002 00010001 00000C00
	global_load_b32 v2, v0, s[2:3] scale_offset                // 000000035088: EE050002 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000035094: BFC00000
	v_tanh_bf16_e32 v1, v2                                     // 000000035098: 7E029502
	global_store_b32 v0, v1, s[0:1] scale_offset               // 00000003509C: EE068000 00810000 00000000
	s_endpgm                                                   // 0000000350A8: BFB00000
	s_nop 0                                                    // 0000000350AC: BF800000
	s_nop 0                                                    // 0000000350B0: BF800000
	s_nop 0                                                    // 0000000350B4: BF800000
	s_nop 0                                                    // 0000000350B8: BF800000
	s_nop 0                                                    // 0000000350BC: BF800000
	s_nop 0                                                    // 0000000350C0: BF800000
	s_nop 0                                                    // 0000000350C4: BF800000
	s_nop 0                                                    // 0000000350C8: BF800000
	s_nop 0                                                    // 0000000350CC: BF800000
	s_nop 0                                                    // 0000000350D0: BF800000
	s_nop 0                                                    // 0000000350D4: BF800000
	s_nop 0                                                    // 0000000350D8: BF800000
	s_nop 0                                                    // 0000000350DC: BF800000
	s_nop 0                                                    // 0000000350E0: BF800000
	s_nop 0                                                    // 0000000350E4: BF800000
	s_nop 0                                                    // 0000000350E8: BF800000
	s_nop 0                                                    // 0000000350EC: BF800000
	s_nop 0                                                    // 0000000350F0: BF800000
	s_nop 0                                                    // 0000000350F4: BF800000
	s_nop 0                                                    // 0000000350F8: BF800000
	s_nop 0                                                    // 0000000350FC: BF800000

0000000000035100 <rcp_bf16>:
	s_clause 0x1                                               // 000000035100: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000035104: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003510C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000035114: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003511C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000035120: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000035124: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000035128: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003512C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000035130: 81050405
	s_wait_kmcnt 0x0                                           // 000000035134: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000035138: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000035140: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000035144: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000035148: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003514C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000035150: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000035158: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003515C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000035160: D4C4007E 00020203
	s_cbranch_execz 15                                         // 000000035168: BFA5000F <rcp_bf16+0xa8>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003516C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 000000035174: BFC70000
	s_clause 0x1                                               // 000000035178: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 00000003517C: EE050002 00010001 00000C00
	global_load_b32 v2, v0, s[2:3] scale_offset                // 000000035188: EE050002 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000035194: BFC00000
	v_rcp_bf16_e32 v1, v2                                      // 000000035198: 7E02F302
	global_store_b32 v0, v1, s[0:1] scale_offset               // 00000003519C: EE068000 00810000 00000000
	s_endpgm                                                   // 0000000351A8: BFB00000
	s_nop 0                                                    // 0000000351AC: BF800000
	s_nop 0                                                    // 0000000351B0: BF800000
	s_nop 0                                                    // 0000000351B4: BF800000
	s_nop 0                                                    // 0000000351B8: BF800000
	s_nop 0                                                    // 0000000351BC: BF800000
	s_nop 0                                                    // 0000000351C0: BF800000
	s_nop 0                                                    // 0000000351C4: BF800000
	s_nop 0                                                    // 0000000351C8: BF800000
	s_nop 0                                                    // 0000000351CC: BF800000
	s_nop 0                                                    // 0000000351D0: BF800000
	s_nop 0                                                    // 0000000351D4: BF800000
	s_nop 0                                                    // 0000000351D8: BF800000
	s_nop 0                                                    // 0000000351DC: BF800000
	s_nop 0                                                    // 0000000351E0: BF800000
	s_nop 0                                                    // 0000000351E4: BF800000
	s_nop 0                                                    // 0000000351E8: BF800000
	s_nop 0                                                    // 0000000351EC: BF800000
	s_nop 0                                                    // 0000000351F0: BF800000
	s_nop 0                                                    // 0000000351F4: BF800000
	s_nop 0                                                    // 0000000351F8: BF800000
	s_nop 0                                                    // 0000000351FC: BF800000

0000000000035200 <sqrt_bf16>:
	s_clause 0x1                                               // 000000035200: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000035204: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003520C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000035214: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003521C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000035220: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000035224: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000035228: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003522C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000035230: 81050405
	s_wait_kmcnt 0x0                                           // 000000035234: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000035238: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000035240: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000035244: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000035248: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003524C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000035250: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000035258: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003525C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000035260: D4C4007E 00020203
	s_cbranch_execz 15                                         // 000000035268: BFA5000F <sqrt_bf16+0xa8>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003526C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 000000035274: BFC70000
	s_clause 0x1                                               // 000000035278: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 00000003527C: EE050002 00010001 00000C00
	global_load_b32 v2, v0, s[2:3] scale_offset                // 000000035288: EE050002 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000035294: BFC00000
	v_sqrt_bf16_e32 v1, v2                                     // 000000035298: 7E02F502
	global_store_b32 v0, v1, s[0:1] scale_offset               // 00000003529C: EE068000 00810000 00000000
	s_endpgm                                                   // 0000000352A8: BFB00000
	s_nop 0                                                    // 0000000352AC: BF800000
	s_nop 0                                                    // 0000000352B0: BF800000
	s_nop 0                                                    // 0000000352B4: BF800000
	s_nop 0                                                    // 0000000352B8: BF800000
	s_nop 0                                                    // 0000000352BC: BF800000
	s_nop 0                                                    // 0000000352C0: BF800000
	s_nop 0                                                    // 0000000352C4: BF800000
	s_nop 0                                                    // 0000000352C8: BF800000
	s_nop 0                                                    // 0000000352CC: BF800000
	s_nop 0                                                    // 0000000352D0: BF800000
	s_nop 0                                                    // 0000000352D4: BF800000
	s_nop 0                                                    // 0000000352D8: BF800000
	s_nop 0                                                    // 0000000352DC: BF800000
	s_nop 0                                                    // 0000000352E0: BF800000
	s_nop 0                                                    // 0000000352E4: BF800000
	s_nop 0                                                    // 0000000352E8: BF800000
	s_nop 0                                                    // 0000000352EC: BF800000
	s_nop 0                                                    // 0000000352F0: BF800000
	s_nop 0                                                    // 0000000352F4: BF800000
	s_nop 0                                                    // 0000000352F8: BF800000
	s_nop 0                                                    // 0000000352FC: BF800000

0000000000035300 <rsq_bf16>:
	s_clause 0x1                                               // 000000035300: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000035304: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003530C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000035314: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003531C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000035320: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000035324: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000035328: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003532C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000035330: 81050405
	s_wait_kmcnt 0x0                                           // 000000035334: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000035338: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000035340: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000035344: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000035348: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003534C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000035350: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000035358: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003535C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000035360: D4C4007E 00020203
	s_cbranch_execz 15                                         // 000000035368: BFA5000F <rsq_bf16+0xa8>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003536C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 000000035374: BFC70000
	s_clause 0x1                                               // 000000035378: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 00000003537C: EE050002 00010001 00000C00
	global_load_b32 v2, v0, s[2:3] scale_offset                // 000000035388: EE050002 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000035394: BFC00000
	v_rsq_bf16_e32 v1, v2                                      // 000000035398: 7E02F702
	global_store_b32 v0, v1, s[0:1] scale_offset               // 00000003539C: EE068000 00810000 00000000
	s_endpgm                                                   // 0000000353A8: BFB00000
	s_nop 0                                                    // 0000000353AC: BF800000
	s_nop 0                                                    // 0000000353B0: BF800000
	s_nop 0                                                    // 0000000353B4: BF800000
	s_nop 0                                                    // 0000000353B8: BF800000
	s_nop 0                                                    // 0000000353BC: BF800000
	s_nop 0                                                    // 0000000353C0: BF800000
	s_nop 0                                                    // 0000000353C4: BF800000
	s_nop 0                                                    // 0000000353C8: BF800000
	s_nop 0                                                    // 0000000353CC: BF800000
	s_nop 0                                                    // 0000000353D0: BF800000
	s_nop 0                                                    // 0000000353D4: BF800000
	s_nop 0                                                    // 0000000353D8: BF800000
	s_nop 0                                                    // 0000000353DC: BF800000
	s_nop 0                                                    // 0000000353E0: BF800000
	s_nop 0                                                    // 0000000353E4: BF800000
	s_nop 0                                                    // 0000000353E8: BF800000
	s_nop 0                                                    // 0000000353EC: BF800000
	s_nop 0                                                    // 0000000353F0: BF800000
	s_nop 0                                                    // 0000000353F4: BF800000
	s_nop 0                                                    // 0000000353F8: BF800000
	s_nop 0                                                    // 0000000353FC: BF800000

0000000000035400 <log_bf16>:
	s_clause 0x1                                               // 000000035400: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000035404: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003540C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000035414: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003541C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000035420: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000035424: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000035428: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003542C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000035430: 81050405
	s_wait_kmcnt 0x0                                           // 000000035434: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000035438: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000035440: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000035444: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000035448: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003544C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000035450: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000035458: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003545C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000035460: D4C4007E 00020203
	s_cbranch_execz 15                                         // 000000035468: BFA5000F <log_bf16+0xa8>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003546C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 000000035474: BFC70000
	s_clause 0x1                                               // 000000035478: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 00000003547C: EE050002 00010001 00000C00
	global_load_b32 v2, v0, s[2:3] scale_offset                // 000000035488: EE050002 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000035494: BFC00000
	v_log_bf16_e32 v1, v2                                      // 000000035498: 7E02F902
	global_store_b32 v0, v1, s[0:1] scale_offset               // 00000003549C: EE068000 00810000 00000000
	s_endpgm                                                   // 0000000354A8: BFB00000
	s_nop 0                                                    // 0000000354AC: BF800000
	s_nop 0                                                    // 0000000354B0: BF800000
	s_nop 0                                                    // 0000000354B4: BF800000
	s_nop 0                                                    // 0000000354B8: BF800000
	s_nop 0                                                    // 0000000354BC: BF800000
	s_nop 0                                                    // 0000000354C0: BF800000
	s_nop 0                                                    // 0000000354C4: BF800000
	s_nop 0                                                    // 0000000354C8: BF800000
	s_nop 0                                                    // 0000000354CC: BF800000
	s_nop 0                                                    // 0000000354D0: BF800000
	s_nop 0                                                    // 0000000354D4: BF800000
	s_nop 0                                                    // 0000000354D8: BF800000
	s_nop 0                                                    // 0000000354DC: BF800000
	s_nop 0                                                    // 0000000354E0: BF800000
	s_nop 0                                                    // 0000000354E4: BF800000
	s_nop 0                                                    // 0000000354E8: BF800000
	s_nop 0                                                    // 0000000354EC: BF800000
	s_nop 0                                                    // 0000000354F0: BF800000
	s_nop 0                                                    // 0000000354F4: BF800000
	s_nop 0                                                    // 0000000354F8: BF800000
	s_nop 0                                                    // 0000000354FC: BF800000

0000000000035500 <exp_bf16>:
	s_clause 0x1                                               // 000000035500: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000035504: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003550C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000035514: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003551C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000035520: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000035524: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000035528: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003552C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000035530: 81050405
	s_wait_kmcnt 0x0                                           // 000000035534: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000035538: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000035540: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000035544: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000035548: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003554C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000035550: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000035558: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003555C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000035560: D4C4007E 00020203
	s_cbranch_execz 15                                         // 000000035568: BFA5000F <exp_bf16+0xa8>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003556C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 000000035574: BFC70000
	s_clause 0x1                                               // 000000035578: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 00000003557C: EE050002 00010001 00000C00
	global_load_b32 v2, v0, s[2:3] scale_offset                // 000000035588: EE050002 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000035594: BFC00000
	v_exp_bf16_e32 v1, v2                                      // 000000035598: 7E02FB02
	global_store_b32 v0, v1, s[0:1] scale_offset               // 00000003559C: EE068000 00810000 00000000
	s_endpgm                                                   // 0000000355A8: BFB00000
	s_nop 0                                                    // 0000000355AC: BF800000
	s_nop 0                                                    // 0000000355B0: BF800000
	s_nop 0                                                    // 0000000355B4: BF800000
	s_nop 0                                                    // 0000000355B8: BF800000
	s_nop 0                                                    // 0000000355BC: BF800000
	s_nop 0                                                    // 0000000355C0: BF800000
	s_nop 0                                                    // 0000000355C4: BF800000
	s_nop 0                                                    // 0000000355C8: BF800000
	s_nop 0                                                    // 0000000355CC: BF800000
	s_nop 0                                                    // 0000000355D0: BF800000
	s_nop 0                                                    // 0000000355D4: BF800000
	s_nop 0                                                    // 0000000355D8: BF800000
	s_nop 0                                                    // 0000000355DC: BF800000
	s_nop 0                                                    // 0000000355E0: BF800000
	s_nop 0                                                    // 0000000355E4: BF800000
	s_nop 0                                                    // 0000000355E8: BF800000
	s_nop 0                                                    // 0000000355EC: BF800000
	s_nop 0                                                    // 0000000355F0: BF800000
	s_nop 0                                                    // 0000000355F4: BF800000
	s_nop 0                                                    // 0000000355F8: BF800000
	s_nop 0                                                    // 0000000355FC: BF800000

0000000000035600 <sin_bf16>:
	s_clause 0x1                                               // 000000035600: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000035604: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003560C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000035614: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003561C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000035620: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000035624: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000035628: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003562C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000035630: 81050405
	s_wait_kmcnt 0x0                                           // 000000035634: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000035638: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000035640: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000035644: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000035648: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003564C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000035650: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000035658: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003565C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000035660: D4C4007E 00020203
	s_cbranch_execz 15                                         // 000000035668: BFA5000F <sin_bf16+0xa8>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003566C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 000000035674: BFC70000
	s_clause 0x1                                               // 000000035678: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 00000003567C: EE050002 00010001 00000C00
	global_load_b32 v2, v0, s[2:3] scale_offset                // 000000035688: EE050002 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000035694: BFC00000
	v_sin_bf16_e32 v1, v2                                      // 000000035698: 7E02FD02
	global_store_b32 v0, v1, s[0:1] scale_offset               // 00000003569C: EE068000 00810000 00000000
	s_endpgm                                                   // 0000000356A8: BFB00000
	s_nop 0                                                    // 0000000356AC: BF800000
	s_nop 0                                                    // 0000000356B0: BF800000
	s_nop 0                                                    // 0000000356B4: BF800000
	s_nop 0                                                    // 0000000356B8: BF800000
	s_nop 0                                                    // 0000000356BC: BF800000
	s_nop 0                                                    // 0000000356C0: BF800000
	s_nop 0                                                    // 0000000356C4: BF800000
	s_nop 0                                                    // 0000000356C8: BF800000
	s_nop 0                                                    // 0000000356CC: BF800000
	s_nop 0                                                    // 0000000356D0: BF800000
	s_nop 0                                                    // 0000000356D4: BF800000
	s_nop 0                                                    // 0000000356D8: BF800000
	s_nop 0                                                    // 0000000356DC: BF800000
	s_nop 0                                                    // 0000000356E0: BF800000
	s_nop 0                                                    // 0000000356E4: BF800000
	s_nop 0                                                    // 0000000356E8: BF800000
	s_nop 0                                                    // 0000000356EC: BF800000
	s_nop 0                                                    // 0000000356F0: BF800000
	s_nop 0                                                    // 0000000356F4: BF800000
	s_nop 0                                                    // 0000000356F8: BF800000
	s_nop 0                                                    // 0000000356FC: BF800000

0000000000035700 <cos_bf16>:
	s_clause 0x1                                               // 000000035700: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000035704: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003570C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000035714: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003571C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000035720: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000035724: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000035728: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003572C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000035730: 81050405
	s_wait_kmcnt 0x0                                           // 000000035734: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000035738: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000035740: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000035744: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000035748: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003574C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000035750: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000035758: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003575C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000035760: D4C4007E 00020203
	s_cbranch_execz 15                                         // 000000035768: BFA5000F <cos_bf16+0xa8>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003576C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 000000035774: BFC70000
	s_clause 0x1                                               // 000000035778: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 00000003577C: EE050002 00010001 00000C00
	global_load_b32 v2, v0, s[2:3] scale_offset                // 000000035788: EE050002 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000035794: BFC00000
	v_cos_bf16_e32 v1, v2                                      // 000000035798: 7E02FF02
	global_store_b32 v0, v1, s[0:1] scale_offset               // 00000003579C: EE068000 00810000 00000000
	s_endpgm                                                   // 0000000357A8: BFB00000
	s_nop 0                                                    // 0000000357AC: BF800000
	s_nop 0                                                    // 0000000357B0: BF800000
	s_nop 0                                                    // 0000000357B4: BF800000
	s_nop 0                                                    // 0000000357B8: BF800000
	s_nop 0                                                    // 0000000357BC: BF800000
	s_nop 0                                                    // 0000000357C0: BF800000
	s_nop 0                                                    // 0000000357C4: BF800000
	s_nop 0                                                    // 0000000357C8: BF800000
	s_nop 0                                                    // 0000000357CC: BF800000
	s_nop 0                                                    // 0000000357D0: BF800000
	s_nop 0                                                    // 0000000357D4: BF800000
	s_nop 0                                                    // 0000000357D8: BF800000
	s_nop 0                                                    // 0000000357DC: BF800000
	s_nop 0                                                    // 0000000357E0: BF800000
	s_nop 0                                                    // 0000000357E4: BF800000
	s_nop 0                                                    // 0000000357E8: BF800000
	s_nop 0                                                    // 0000000357EC: BF800000
	s_nop 0                                                    // 0000000357F0: BF800000
	s_nop 0                                                    // 0000000357F4: BF800000
	s_nop 0                                                    // 0000000357F8: BF800000
	s_nop 0                                                    // 0000000357FC: BF800000

0000000000035800 <not_b16>:
	s_clause 0x1                                               // 000000035800: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000035804: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003580C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000035814: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003581C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000035820: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000035824: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000035828: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003582C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000035830: 81050405
	s_wait_kmcnt 0x0                                           // 000000035834: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000035838: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000035840: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000035844: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000035848: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003584C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000035850: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000035858: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003585C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000035860: D4C4007E 00020203
	s_cbranch_execz 15                                         // 000000035868: BFA5000F <not_b16+0xa8>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003586C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 000000035874: BFC70000
	s_clause 0x1                                               // 000000035878: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 00000003587C: EE050002 00010001 00000C00
	global_load_b32 v2, v0, s[2:3] scale_offset                // 000000035888: EE050002 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000035894: BFC00000
	v_not_b16_e32 v1, v2                                       // 000000035898: 7E02D302
	global_store_b32 v0, v1, s[0:1] scale_offset               // 00000003589C: EE068000 00810000 00000000
	s_endpgm                                                   // 0000000358A8: BFB00000
	s_nop 0                                                    // 0000000358AC: BF800000
	s_nop 0                                                    // 0000000358B0: BF800000
	s_nop 0                                                    // 0000000358B4: BF800000
	s_nop 0                                                    // 0000000358B8: BF800000
	s_nop 0                                                    // 0000000358BC: BF800000
	s_nop 0                                                    // 0000000358C0: BF800000
	s_nop 0                                                    // 0000000358C4: BF800000
	s_nop 0                                                    // 0000000358C8: BF800000
	s_nop 0                                                    // 0000000358CC: BF800000
	s_nop 0                                                    // 0000000358D0: BF800000
	s_nop 0                                                    // 0000000358D4: BF800000
	s_nop 0                                                    // 0000000358D8: BF800000
	s_nop 0                                                    // 0000000358DC: BF800000
	s_nop 0                                                    // 0000000358E0: BF800000
	s_nop 0                                                    // 0000000358E4: BF800000
	s_nop 0                                                    // 0000000358E8: BF800000
	s_nop 0                                                    // 0000000358EC: BF800000
	s_nop 0                                                    // 0000000358F0: BF800000
	s_nop 0                                                    // 0000000358F4: BF800000
	s_nop 0                                                    // 0000000358F8: BF800000
	s_nop 0                                                    // 0000000358FC: BF800000

0000000000035900 <cvt_i32_i16>:
	s_clause 0x1                                               // 000000035900: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000035904: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003590C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000035914: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003591C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000035920: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000035924: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000035928: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003592C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000035930: 81050405
	s_wait_kmcnt 0x0                                           // 000000035934: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000035938: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000035940: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000035944: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000035948: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003594C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000035950: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000035958: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003595C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000035960: D4C4007E 00020203
	s_cbranch_execz 15                                         // 000000035968: BFA5000F <cvt_i32_i16+0xa8>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003596C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 000000035974: BFC70000
	s_clause 0x1                                               // 000000035978: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 00000003597C: EE050002 00010001 00000C00
	global_load_b32 v2, v0, s[2:3] scale_offset                // 000000035988: EE050002 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000035994: BFC00000
	v_cvt_i32_i16_e32 v1, v2                                   // 000000035998: 7E02D502
	global_store_b32 v0, v1, s[0:1] scale_offset               // 00000003599C: EE068000 00810000 00000000
	s_endpgm                                                   // 0000000359A8: BFB00000
	s_nop 0                                                    // 0000000359AC: BF800000
	s_nop 0                                                    // 0000000359B0: BF800000
	s_nop 0                                                    // 0000000359B4: BF800000
	s_nop 0                                                    // 0000000359B8: BF800000
	s_nop 0                                                    // 0000000359BC: BF800000
	s_nop 0                                                    // 0000000359C0: BF800000
	s_nop 0                                                    // 0000000359C4: BF800000
	s_nop 0                                                    // 0000000359C8: BF800000
	s_nop 0                                                    // 0000000359CC: BF800000
	s_nop 0                                                    // 0000000359D0: BF800000
	s_nop 0                                                    // 0000000359D4: BF800000
	s_nop 0                                                    // 0000000359D8: BF800000
	s_nop 0                                                    // 0000000359DC: BF800000
	s_nop 0                                                    // 0000000359E0: BF800000
	s_nop 0                                                    // 0000000359E4: BF800000
	s_nop 0                                                    // 0000000359E8: BF800000
	s_nop 0                                                    // 0000000359EC: BF800000
	s_nop 0                                                    // 0000000359F0: BF800000
	s_nop 0                                                    // 0000000359F4: BF800000
	s_nop 0                                                    // 0000000359F8: BF800000
	s_nop 0                                                    // 0000000359FC: BF800000

0000000000035a00 <cvt_u32_u16>:
	s_clause 0x1                                               // 000000035A00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000035A04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000035A0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000035A14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000035A1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000035A20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000035A24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000035A28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000035A2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000035A30: 81050405
	s_wait_kmcnt 0x0                                           // 000000035A34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000035A38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000035A40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000035A44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000035A48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000035A4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000035A50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000035A58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000035A5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000035A60: D4C4007E 00020203
	s_cbranch_execz 15                                         // 000000035A68: BFA5000F <cvt_u32_u16+0xa8>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000035A6C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 000000035A74: BFC70000
	s_clause 0x1                                               // 000000035A78: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 000000035A7C: EE050002 00010001 00000C00
	global_load_b32 v2, v0, s[2:3] scale_offset                // 000000035A88: EE050002 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000035A94: BFC00000
	v_cvt_u32_u16_e32 v1, v2                                   // 000000035A98: 7E02D702
	global_store_b32 v0, v1, s[0:1] scale_offset               // 000000035A9C: EE068000 00810000 00000000
	s_endpgm                                                   // 000000035AA8: BFB00000
	s_nop 0                                                    // 000000035AAC: BF800000
	s_nop 0                                                    // 000000035AB0: BF800000
	s_nop 0                                                    // 000000035AB4: BF800000
	s_nop 0                                                    // 000000035AB8: BF800000
	s_nop 0                                                    // 000000035ABC: BF800000
	s_nop 0                                                    // 000000035AC0: BF800000
	s_nop 0                                                    // 000000035AC4: BF800000
	s_nop 0                                                    // 000000035AC8: BF800000
	s_nop 0                                                    // 000000035ACC: BF800000
	s_nop 0                                                    // 000000035AD0: BF800000
	s_nop 0                                                    // 000000035AD4: BF800000
	s_nop 0                                                    // 000000035AD8: BF800000
	s_nop 0                                                    // 000000035ADC: BF800000
	s_nop 0                                                    // 000000035AE0: BF800000
	s_nop 0                                                    // 000000035AE4: BF800000
	s_nop 0                                                    // 000000035AE8: BF800000
	s_nop 0                                                    // 000000035AEC: BF800000
	s_nop 0                                                    // 000000035AF0: BF800000
	s_nop 0                                                    // 000000035AF4: BF800000
	s_nop 0                                                    // 000000035AF8: BF800000
	s_nop 0                                                    // 000000035AFC: BF800000

0000000000035b00 <sat_pk4_i4_i8>:
	s_clause 0x1                                               // 000000035B00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000035B04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000035B0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000035B14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000035B1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000035B20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000035B24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000035B28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000035B2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000035B30: 81050405
	s_wait_kmcnt 0x0                                           // 000000035B34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000035B38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000035B40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000035B44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000035B48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000035B4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000035B50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000035B58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000035B5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000035B60: D4C4007E 00020203
	s_cbranch_execz 15                                         // 000000035B68: BFA5000F <sat_pk4_i4_i8+0xa8>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000035B6C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 000000035B74: BFC70000
	s_clause 0x1                                               // 000000035B78: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 000000035B7C: EE050002 00010001 00000C00
	global_load_b32 v2, v0, s[2:3] scale_offset                // 000000035B88: EE050002 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000035B94: BFC00000
	v_sat_pk4_i4_i8_e32 v1, v2                                 // 000000035B98: 7E02E702
	global_store_b32 v0, v1, s[0:1] scale_offset               // 000000035B9C: EE068000 00810000 00000000
	s_endpgm                                                   // 000000035BA8: BFB00000
	s_nop 0                                                    // 000000035BAC: BF800000
	s_nop 0                                                    // 000000035BB0: BF800000
	s_nop 0                                                    // 000000035BB4: BF800000
	s_nop 0                                                    // 000000035BB8: BF800000
	s_nop 0                                                    // 000000035BBC: BF800000
	s_nop 0                                                    // 000000035BC0: BF800000
	s_nop 0                                                    // 000000035BC4: BF800000
	s_nop 0                                                    // 000000035BC8: BF800000
	s_nop 0                                                    // 000000035BCC: BF800000
	s_nop 0                                                    // 000000035BD0: BF800000
	s_nop 0                                                    // 000000035BD4: BF800000
	s_nop 0                                                    // 000000035BD8: BF800000
	s_nop 0                                                    // 000000035BDC: BF800000
	s_nop 0                                                    // 000000035BE0: BF800000
	s_nop 0                                                    // 000000035BE4: BF800000
	s_nop 0                                                    // 000000035BE8: BF800000
	s_nop 0                                                    // 000000035BEC: BF800000
	s_nop 0                                                    // 000000035BF0: BF800000
	s_nop 0                                                    // 000000035BF4: BF800000
	s_nop 0                                                    // 000000035BF8: BF800000
	s_nop 0                                                    // 000000035BFC: BF800000

0000000000035c00 <sat_pk4_u4_u8>:
	s_clause 0x1                                               // 000000035C00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000035C04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000035C0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000035C14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000035C1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000035C20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000035C24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000035C28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000035C2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000035C30: 81050405
	s_wait_kmcnt 0x0                                           // 000000035C34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000035C38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000035C40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000035C44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000035C48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000035C4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000035C50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000035C58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000035C5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000035C60: D4C4007E 00020203
	s_cbranch_execz 15                                         // 000000035C68: BFA5000F <sat_pk4_u4_u8+0xa8>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000035C6C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 000000035C74: BFC70000
	s_clause 0x1                                               // 000000035C78: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 000000035C7C: EE050002 00010001 00000C00
	global_load_b32 v2, v0, s[2:3] scale_offset                // 000000035C88: EE050002 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000035C94: BFC00000
	v_sat_pk4_u4_u8_e32 v1, v2                                 // 000000035C98: 7E02E902
	global_store_b32 v0, v1, s[0:1] scale_offset               // 000000035C9C: EE068000 00810000 00000000
	s_endpgm                                                   // 000000035CA8: BFB00000
	s_nop 0                                                    // 000000035CAC: BF800000
	s_nop 0                                                    // 000000035CB0: BF800000
	s_nop 0                                                    // 000000035CB4: BF800000
	s_nop 0                                                    // 000000035CB8: BF800000
	s_nop 0                                                    // 000000035CBC: BF800000
	s_nop 0                                                    // 000000035CC0: BF800000
	s_nop 0                                                    // 000000035CC4: BF800000
	s_nop 0                                                    // 000000035CC8: BF800000
	s_nop 0                                                    // 000000035CCC: BF800000
	s_nop 0                                                    // 000000035CD0: BF800000
	s_nop 0                                                    // 000000035CD4: BF800000
	s_nop 0                                                    // 000000035CD8: BF800000
	s_nop 0                                                    // 000000035CDC: BF800000
	s_nop 0                                                    // 000000035CE0: BF800000
	s_nop 0                                                    // 000000035CE4: BF800000
	s_nop 0                                                    // 000000035CE8: BF800000
	s_nop 0                                                    // 000000035CEC: BF800000
	s_nop 0                                                    // 000000035CF0: BF800000
	s_nop 0                                                    // 000000035CF4: BF800000
	s_nop 0                                                    // 000000035CF8: BF800000
	s_nop 0                                                    // 000000035CFC: BF800000

0000000000035d00 <permlane64>:
	s_clause 0x1                                               // 000000035D00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000035D04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000035D0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000035D14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000035D1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000035D20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000035D24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000035D28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000035D2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000035D30: 81050405
	s_wait_kmcnt 0x0                                           // 000000035D34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000035D38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000035D40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000035D44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000035D48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000035D4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000035D50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000035D58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000035D5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000035D60: D4C4007E 00020203
	s_cbranch_execz 15                                         // 000000035D68: BFA5000F <permlane64+0xa8>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000035D6C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 000000035D74: BFC70000
	s_clause 0x1                                               // 000000035D78: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 000000035D7C: EE050002 00010001 00000C00
	global_load_b32 v2, v0, s[2:3] scale_offset                // 000000035D88: EE050002 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000035D94: BFC00000
	v_permlane64_b32 v1, v2                                    // 000000035D98: 7E02CF02
	global_store_b32 v0, v1, s[0:1] scale_offset               // 000000035D9C: EE068000 00810000 00000000
	s_endpgm                                                   // 000000035DA8: BFB00000
	s_nop 0                                                    // 000000035DAC: BF800000
	s_nop 0                                                    // 000000035DB0: BF800000
	s_nop 0                                                    // 000000035DB4: BF800000
	s_nop 0                                                    // 000000035DB8: BF800000
	s_nop 0                                                    // 000000035DBC: BF800000
	s_nop 0                                                    // 000000035DC0: BF800000
	s_nop 0                                                    // 000000035DC4: BF800000
	s_nop 0                                                    // 000000035DC8: BF800000
	s_nop 0                                                    // 000000035DCC: BF800000
	s_nop 0                                                    // 000000035DD0: BF800000
	s_nop 0                                                    // 000000035DD4: BF800000
	s_nop 0                                                    // 000000035DD8: BF800000
	s_nop 0                                                    // 000000035DDC: BF800000
	s_nop 0                                                    // 000000035DE0: BF800000
	s_nop 0                                                    // 000000035DE4: BF800000
	s_nop 0                                                    // 000000035DE8: BF800000
	s_nop 0                                                    // 000000035DEC: BF800000
	s_nop 0                                                    // 000000035DF0: BF800000
	s_nop 0                                                    // 000000035DF4: BF800000
	s_nop 0                                                    // 000000035DF8: BF800000
	s_nop 0                                                    // 000000035DFC: BF800000

0000000000035e00 <fma_dx9_zero_f32>:
	s_clause 0x1                                               // 000000035E00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000035E04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000035E0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000035E14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000035E1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000035E20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000035E24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000035E28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000035E2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000035E30: 81050405
	s_wait_kmcnt 0x0                                           // 000000035E34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000035E38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000035E40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000035E44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000035E48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000035E4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000035E50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000035E58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000035E5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000035E60: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000035E68: BFA50010 <fma_dx9_zero_f32+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000035E6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000035E74: 3402009F
	s_wait_kmcnt 0x0                                           // 000000035E78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000035E7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000035E80: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000035E88: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000035E94: BFC00000
	v_fma_dx9_zero_f32 v5, v2, v3, v4                          // 000000035E98: D6090005 04120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 000000035EA0: EE068000 02810000 00000000
	s_endpgm                                                   // 000000035EAC: BFB00000
	s_nop 0                                                    // 000000035EB0: BF800000
	s_nop 0                                                    // 000000035EB4: BF800000
	s_nop 0                                                    // 000000035EB8: BF800000
	s_nop 0                                                    // 000000035EBC: BF800000
	s_nop 0                                                    // 000000035EC0: BF800000
	s_nop 0                                                    // 000000035EC4: BF800000
	s_nop 0                                                    // 000000035EC8: BF800000
	s_nop 0                                                    // 000000035ECC: BF800000
	s_nop 0                                                    // 000000035ED0: BF800000
	s_nop 0                                                    // 000000035ED4: BF800000
	s_nop 0                                                    // 000000035ED8: BF800000
	s_nop 0                                                    // 000000035EDC: BF800000
	s_nop 0                                                    // 000000035EE0: BF800000
	s_nop 0                                                    // 000000035EE4: BF800000
	s_nop 0                                                    // 000000035EE8: BF800000
	s_nop 0                                                    // 000000035EEC: BF800000
	s_nop 0                                                    // 000000035EF0: BF800000
	s_nop 0                                                    // 000000035EF4: BF800000
	s_nop 0                                                    // 000000035EF8: BF800000
	s_nop 0                                                    // 000000035EFC: BF800000

0000000000035f00 <mullit_f32>:
	s_clause 0x1                                               // 000000035F00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000035F04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000035F0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000035F14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000035F1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000035F20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000035F24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000035F28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000035F2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000035F30: 81050405
	s_wait_kmcnt 0x0                                           // 000000035F34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000035F38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000035F40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000035F44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000035F48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000035F4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000035F50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000035F58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000035F5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000035F60: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000035F68: BFA50010 <mullit_f32+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000035F6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000035F74: 3402009F
	s_wait_kmcnt 0x0                                           // 000000035F78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000035F7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000035F80: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000035F88: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000035F94: BFC00000
	v_mullit_f32 v5, v2, v3, v4                                // 000000035F98: D6180005 04120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 000000035FA0: EE068000 02810000 00000000
	s_endpgm                                                   // 000000035FAC: BFB00000
	s_nop 0                                                    // 000000035FB0: BF800000
	s_nop 0                                                    // 000000035FB4: BF800000
	s_nop 0                                                    // 000000035FB8: BF800000
	s_nop 0                                                    // 000000035FBC: BF800000
	s_nop 0                                                    // 000000035FC0: BF800000
	s_nop 0                                                    // 000000035FC4: BF800000
	s_nop 0                                                    // 000000035FC8: BF800000
	s_nop 0                                                    // 000000035FCC: BF800000
	s_nop 0                                                    // 000000035FD0: BF800000
	s_nop 0                                                    // 000000035FD4: BF800000
	s_nop 0                                                    // 000000035FD8: BF800000
	s_nop 0                                                    // 000000035FDC: BF800000
	s_nop 0                                                    // 000000035FE0: BF800000
	s_nop 0                                                    // 000000035FE4: BF800000
	s_nop 0                                                    // 000000035FE8: BF800000
	s_nop 0                                                    // 000000035FEC: BF800000
	s_nop 0                                                    // 000000035FF0: BF800000
	s_nop 0                                                    // 000000035FF4: BF800000
	s_nop 0                                                    // 000000035FF8: BF800000
	s_nop 0                                                    // 000000035FFC: BF800000

0000000000036000 <minimum3_f16>:
	s_clause 0x1                                               // 000000036000: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000036004: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003600C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000036014: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003601C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000036020: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000036024: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000036028: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003602C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000036030: 81050405
	s_wait_kmcnt 0x0                                           // 000000036034: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000036038: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000036040: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000036044: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000036048: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003604C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000036050: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000036058: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003605C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000036060: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000036068: BFA50010 <minimum3_f16+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003606C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000036074: 3402009F
	s_wait_kmcnt 0x0                                           // 000000036078: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003607C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000036080: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000036088: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000036094: BFC00000
	v_minimum3_f16 v5, v2, v3, v4                              // 000000036098: D62F0005 04120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000360A0: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000360AC: BFB00000
	s_nop 0                                                    // 0000000360B0: BF800000
	s_nop 0                                                    // 0000000360B4: BF800000
	s_nop 0                                                    // 0000000360B8: BF800000
	s_nop 0                                                    // 0000000360BC: BF800000
	s_nop 0                                                    // 0000000360C0: BF800000
	s_nop 0                                                    // 0000000360C4: BF800000
	s_nop 0                                                    // 0000000360C8: BF800000
	s_nop 0                                                    // 0000000360CC: BF800000
	s_nop 0                                                    // 0000000360D0: BF800000
	s_nop 0                                                    // 0000000360D4: BF800000
	s_nop 0                                                    // 0000000360D8: BF800000
	s_nop 0                                                    // 0000000360DC: BF800000
	s_nop 0                                                    // 0000000360E0: BF800000
	s_nop 0                                                    // 0000000360E4: BF800000
	s_nop 0                                                    // 0000000360E8: BF800000
	s_nop 0                                                    // 0000000360EC: BF800000
	s_nop 0                                                    // 0000000360F0: BF800000
	s_nop 0                                                    // 0000000360F4: BF800000
	s_nop 0                                                    // 0000000360F8: BF800000
	s_nop 0                                                    // 0000000360FC: BF800000

0000000000036100 <maximum3_f16>:
	s_clause 0x1                                               // 000000036100: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000036104: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003610C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000036114: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003611C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000036120: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000036124: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000036128: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003612C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000036130: 81050405
	s_wait_kmcnt 0x0                                           // 000000036134: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000036138: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000036140: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000036144: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000036148: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003614C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000036150: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000036158: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003615C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000036160: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000036168: BFA50010 <maximum3_f16+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003616C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000036174: 3402009F
	s_wait_kmcnt 0x0                                           // 000000036178: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003617C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000036180: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000036188: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000036194: BFC00000
	v_maximum3_f16 v5, v2, v3, v4                              // 000000036198: D6300005 04120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000361A0: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000361AC: BFB00000
	s_nop 0                                                    // 0000000361B0: BF800000
	s_nop 0                                                    // 0000000361B4: BF800000
	s_nop 0                                                    // 0000000361B8: BF800000
	s_nop 0                                                    // 0000000361BC: BF800000
	s_nop 0                                                    // 0000000361C0: BF800000
	s_nop 0                                                    // 0000000361C4: BF800000
	s_nop 0                                                    // 0000000361C8: BF800000
	s_nop 0                                                    // 0000000361CC: BF800000
	s_nop 0                                                    // 0000000361D0: BF800000
	s_nop 0                                                    // 0000000361D4: BF800000
	s_nop 0                                                    // 0000000361D8: BF800000
	s_nop 0                                                    // 0000000361DC: BF800000
	s_nop 0                                                    // 0000000361E0: BF800000
	s_nop 0                                                    // 0000000361E4: BF800000
	s_nop 0                                                    // 0000000361E8: BF800000
	s_nop 0                                                    // 0000000361EC: BF800000
	s_nop 0                                                    // 0000000361F0: BF800000
	s_nop 0                                                    // 0000000361F4: BF800000
	s_nop 0                                                    // 0000000361F8: BF800000
	s_nop 0                                                    // 0000000361FC: BF800000

0000000000036200 <xor3_b32>:
	s_clause 0x1                                               // 000000036200: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000036204: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003620C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000036214: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003621C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000036220: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000036224: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000036228: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003622C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000036230: 81050405
	s_wait_kmcnt 0x0                                           // 000000036234: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000036238: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000036240: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000036244: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000036248: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003624C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000036250: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000036258: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003625C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000036260: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000036268: BFA50010 <xor3_b32+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003626C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000036274: 3402009F
	s_wait_kmcnt 0x0                                           // 000000036278: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003627C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000036280: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000036288: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000036294: BFC00000
	v_xor3_b32 v5, v2, v3, v4                                  // 000000036298: D6400005 04120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000362A0: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000362AC: BFB00000
	s_nop 0                                                    // 0000000362B0: BF800000
	s_nop 0                                                    // 0000000362B4: BF800000
	s_nop 0                                                    // 0000000362B8: BF800000
	s_nop 0                                                    // 0000000362BC: BF800000
	s_nop 0                                                    // 0000000362C0: BF800000
	s_nop 0                                                    // 0000000362C4: BF800000
	s_nop 0                                                    // 0000000362C8: BF800000
	s_nop 0                                                    // 0000000362CC: BF800000
	s_nop 0                                                    // 0000000362D0: BF800000
	s_nop 0                                                    // 0000000362D4: BF800000
	s_nop 0                                                    // 0000000362D8: BF800000
	s_nop 0                                                    // 0000000362DC: BF800000
	s_nop 0                                                    // 0000000362E0: BF800000
	s_nop 0                                                    // 0000000362E4: BF800000
	s_nop 0                                                    // 0000000362E8: BF800000
	s_nop 0                                                    // 0000000362EC: BF800000
	s_nop 0                                                    // 0000000362F0: BF800000
	s_nop 0                                                    // 0000000362F4: BF800000
	s_nop 0                                                    // 0000000362F8: BF800000
	s_nop 0                                                    // 0000000362FC: BF800000

0000000000036300 <add_max_i32>:
	s_clause 0x1                                               // 000000036300: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000036304: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003630C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000036314: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003631C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000036320: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000036324: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000036328: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003632C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000036330: 81050405
	s_wait_kmcnt 0x0                                           // 000000036334: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000036338: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000036340: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000036344: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000036348: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003634C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000036350: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000036358: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003635C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000036360: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000036368: BFA50010 <add_max_i32+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003636C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000036374: 3402009F
	s_wait_kmcnt 0x0                                           // 000000036378: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003637C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000036380: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000036388: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000036394: BFC00000
	v_add_max_i32_e64 v5, v2, v3, v4                           // 000000036398: D65E0005 04120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000363A0: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000363AC: BFB00000
	s_nop 0                                                    // 0000000363B0: BF800000
	s_nop 0                                                    // 0000000363B4: BF800000
	s_nop 0                                                    // 0000000363B8: BF800000
	s_nop 0                                                    // 0000000363BC: BF800000
	s_nop 0                                                    // 0000000363C0: BF800000
	s_nop 0                                                    // 0000000363C4: BF800000
	s_nop 0                                                    // 0000000363C8: BF800000
	s_nop 0                                                    // 0000000363CC: BF800000
	s_nop 0                                                    // 0000000363D0: BF800000
	s_nop 0                                                    // 0000000363D4: BF800000
	s_nop 0                                                    // 0000000363D8: BF800000
	s_nop 0                                                    // 0000000363DC: BF800000
	s_nop 0                                                    // 0000000363E0: BF800000
	s_nop 0                                                    // 0000000363E4: BF800000
	s_nop 0                                                    // 0000000363E8: BF800000
	s_nop 0                                                    // 0000000363EC: BF800000
	s_nop 0                                                    // 0000000363F0: BF800000
	s_nop 0                                                    // 0000000363F4: BF800000
	s_nop 0                                                    // 0000000363F8: BF800000
	s_nop 0                                                    // 0000000363FC: BF800000

0000000000036400 <add_max_u32>:
	s_clause 0x1                                               // 000000036400: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000036404: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003640C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000036414: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003641C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000036420: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000036424: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000036428: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003642C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000036430: 81050405
	s_wait_kmcnt 0x0                                           // 000000036434: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000036438: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000036440: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000036444: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000036448: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003644C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000036450: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000036458: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003645C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000036460: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000036468: BFA50010 <add_max_u32+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003646C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000036474: 3402009F
	s_wait_kmcnt 0x0                                           // 000000036478: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003647C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000036480: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000036488: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000036494: BFC00000
	v_add_max_u32_e64 v5, v2, v3, v4                           // 000000036498: D65F0005 04120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000364A0: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000364AC: BFB00000
	s_nop 0                                                    // 0000000364B0: BF800000
	s_nop 0                                                    // 0000000364B4: BF800000
	s_nop 0                                                    // 0000000364B8: BF800000
	s_nop 0                                                    // 0000000364BC: BF800000
	s_nop 0                                                    // 0000000364C0: BF800000
	s_nop 0                                                    // 0000000364C4: BF800000
	s_nop 0                                                    // 0000000364C8: BF800000
	s_nop 0                                                    // 0000000364CC: BF800000
	s_nop 0                                                    // 0000000364D0: BF800000
	s_nop 0                                                    // 0000000364D4: BF800000
	s_nop 0                                                    // 0000000364D8: BF800000
	s_nop 0                                                    // 0000000364DC: BF800000
	s_nop 0                                                    // 0000000364E0: BF800000
	s_nop 0                                                    // 0000000364E4: BF800000
	s_nop 0                                                    // 0000000364E8: BF800000
	s_nop 0                                                    // 0000000364EC: BF800000
	s_nop 0                                                    // 0000000364F0: BF800000
	s_nop 0                                                    // 0000000364F4: BF800000
	s_nop 0                                                    // 0000000364F8: BF800000
	s_nop 0                                                    // 0000000364FC: BF800000

0000000000036500 <add_min_i32>:
	s_clause 0x1                                               // 000000036500: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000036504: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003650C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000036514: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003651C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000036520: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000036524: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000036528: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003652C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000036530: 81050405
	s_wait_kmcnt 0x0                                           // 000000036534: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000036538: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000036540: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000036544: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000036548: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003654C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000036550: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000036558: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003655C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000036560: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000036568: BFA50010 <add_min_i32+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003656C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000036574: 3402009F
	s_wait_kmcnt 0x0                                           // 000000036578: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003657C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000036580: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000036588: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000036594: BFC00000
	v_add_min_i32_e64 v5, v2, v3, v4                           // 000000036598: D6600005 04120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000365A0: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000365AC: BFB00000
	s_nop 0                                                    // 0000000365B0: BF800000
	s_nop 0                                                    // 0000000365B4: BF800000
	s_nop 0                                                    // 0000000365B8: BF800000
	s_nop 0                                                    // 0000000365BC: BF800000
	s_nop 0                                                    // 0000000365C0: BF800000
	s_nop 0                                                    // 0000000365C4: BF800000
	s_nop 0                                                    // 0000000365C8: BF800000
	s_nop 0                                                    // 0000000365CC: BF800000
	s_nop 0                                                    // 0000000365D0: BF800000
	s_nop 0                                                    // 0000000365D4: BF800000
	s_nop 0                                                    // 0000000365D8: BF800000
	s_nop 0                                                    // 0000000365DC: BF800000
	s_nop 0                                                    // 0000000365E0: BF800000
	s_nop 0                                                    // 0000000365E4: BF800000
	s_nop 0                                                    // 0000000365E8: BF800000
	s_nop 0                                                    // 0000000365EC: BF800000
	s_nop 0                                                    // 0000000365F0: BF800000
	s_nop 0                                                    // 0000000365F4: BF800000
	s_nop 0                                                    // 0000000365F8: BF800000
	s_nop 0                                                    // 0000000365FC: BF800000

0000000000036600 <add_min_u32>:
	s_clause 0x1                                               // 000000036600: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000036604: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003660C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000036614: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003661C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000036620: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000036624: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000036628: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003662C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000036630: 81050405
	s_wait_kmcnt 0x0                                           // 000000036634: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000036638: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000036640: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000036644: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000036648: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003664C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000036650: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000036658: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003665C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000036660: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000036668: BFA50010 <add_min_u32+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003666C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000036674: 3402009F
	s_wait_kmcnt 0x0                                           // 000000036678: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003667C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000036680: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000036688: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000036694: BFC00000
	v_add_min_u32_e64 v5, v2, v3, v4                           // 000000036698: D6610005 04120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000366A0: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000366AC: BFB00000
	s_nop 0                                                    // 0000000366B0: BF800000
	s_nop 0                                                    // 0000000366B4: BF800000
	s_nop 0                                                    // 0000000366B8: BF800000
	s_nop 0                                                    // 0000000366BC: BF800000
	s_nop 0                                                    // 0000000366C0: BF800000
	s_nop 0                                                    // 0000000366C4: BF800000
	s_nop 0                                                    // 0000000366C8: BF800000
	s_nop 0                                                    // 0000000366CC: BF800000
	s_nop 0                                                    // 0000000366D0: BF800000
	s_nop 0                                                    // 0000000366D4: BF800000
	s_nop 0                                                    // 0000000366D8: BF800000
	s_nop 0                                                    // 0000000366DC: BF800000
	s_nop 0                                                    // 0000000366E0: BF800000
	s_nop 0                                                    // 0000000366E4: BF800000
	s_nop 0                                                    // 0000000366E8: BF800000
	s_nop 0                                                    // 0000000366EC: BF800000
	s_nop 0                                                    // 0000000366F0: BF800000
	s_nop 0                                                    // 0000000366F4: BF800000
	s_nop 0                                                    // 0000000366F8: BF800000
	s_nop 0                                                    // 0000000366FC: BF800000

0000000000036700 <maxmin_u32>:
	s_clause 0x1                                               // 000000036700: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000036704: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003670C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000036714: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003671C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000036720: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000036724: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000036728: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003672C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000036730: 81050405
	s_wait_kmcnt 0x0                                           // 000000036734: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000036738: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000036740: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000036744: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000036748: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003674C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000036750: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000036758: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003675C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000036760: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000036768: BFA50010 <maxmin_u32+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003676C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000036774: 3402009F
	s_wait_kmcnt 0x0                                           // 000000036778: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003677C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000036780: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000036788: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000036794: BFC00000
	v_maxmin_u32 v5, v2, v3, v4                                // 000000036798: D6620005 04120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000367A0: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000367AC: BFB00000
	s_nop 0                                                    // 0000000367B0: BF800000
	s_nop 0                                                    // 0000000367B4: BF800000
	s_nop 0                                                    // 0000000367B8: BF800000
	s_nop 0                                                    // 0000000367BC: BF800000
	s_nop 0                                                    // 0000000367C0: BF800000
	s_nop 0                                                    // 0000000367C4: BF800000
	s_nop 0                                                    // 0000000367C8: BF800000
	s_nop 0                                                    // 0000000367CC: BF800000
	s_nop 0                                                    // 0000000367D0: BF800000
	s_nop 0                                                    // 0000000367D4: BF800000
	s_nop 0                                                    // 0000000367D8: BF800000
	s_nop 0                                                    // 0000000367DC: BF800000
	s_nop 0                                                    // 0000000367E0: BF800000
	s_nop 0                                                    // 0000000367E4: BF800000
	s_nop 0                                                    // 0000000367E8: BF800000
	s_nop 0                                                    // 0000000367EC: BF800000
	s_nop 0                                                    // 0000000367F0: BF800000
	s_nop 0                                                    // 0000000367F4: BF800000
	s_nop 0                                                    // 0000000367F8: BF800000
	s_nop 0                                                    // 0000000367FC: BF800000

0000000000036800 <minmax_u32>:
	s_clause 0x1                                               // 000000036800: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000036804: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003680C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000036814: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003681C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000036820: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000036824: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000036828: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003682C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000036830: 81050405
	s_wait_kmcnt 0x0                                           // 000000036834: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000036838: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000036840: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000036844: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000036848: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003684C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000036850: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000036858: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003685C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000036860: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000036868: BFA50010 <minmax_u32+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003686C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000036874: 3402009F
	s_wait_kmcnt 0x0                                           // 000000036878: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003687C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000036880: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000036888: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000036894: BFC00000
	v_minmax_u32 v5, v2, v3, v4                                // 000000036898: D6630005 04120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000368A0: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000368AC: BFB00000
	s_nop 0                                                    // 0000000368B0: BF800000
	s_nop 0                                                    // 0000000368B4: BF800000
	s_nop 0                                                    // 0000000368B8: BF800000
	s_nop 0                                                    // 0000000368BC: BF800000
	s_nop 0                                                    // 0000000368C0: BF800000
	s_nop 0                                                    // 0000000368C4: BF800000
	s_nop 0                                                    // 0000000368C8: BF800000
	s_nop 0                                                    // 0000000368CC: BF800000
	s_nop 0                                                    // 0000000368D0: BF800000
	s_nop 0                                                    // 0000000368D4: BF800000
	s_nop 0                                                    // 0000000368D8: BF800000
	s_nop 0                                                    // 0000000368DC: BF800000
	s_nop 0                                                    // 0000000368E0: BF800000
	s_nop 0                                                    // 0000000368E4: BF800000
	s_nop 0                                                    // 0000000368E8: BF800000
	s_nop 0                                                    // 0000000368EC: BF800000
	s_nop 0                                                    // 0000000368F0: BF800000
	s_nop 0                                                    // 0000000368F4: BF800000
	s_nop 0                                                    // 0000000368F8: BF800000
	s_nop 0                                                    // 0000000368FC: BF800000

0000000000036900 <maxmin_i32>:
	s_clause 0x1                                               // 000000036900: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000036904: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003690C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000036914: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003691C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000036920: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000036924: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000036928: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003692C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000036930: 81050405
	s_wait_kmcnt 0x0                                           // 000000036934: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000036938: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000036940: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000036944: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000036948: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003694C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000036950: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000036958: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003695C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000036960: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000036968: BFA50010 <maxmin_i32+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003696C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000036974: 3402009F
	s_wait_kmcnt 0x0                                           // 000000036978: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003697C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000036980: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000036988: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000036994: BFC00000
	v_maxmin_i32 v5, v2, v3, v4                                // 000000036998: D6640005 04120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000369A0: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000369AC: BFB00000
	s_nop 0                                                    // 0000000369B0: BF800000
	s_nop 0                                                    // 0000000369B4: BF800000
	s_nop 0                                                    // 0000000369B8: BF800000
	s_nop 0                                                    // 0000000369BC: BF800000
	s_nop 0                                                    // 0000000369C0: BF800000
	s_nop 0                                                    // 0000000369C4: BF800000
	s_nop 0                                                    // 0000000369C8: BF800000
	s_nop 0                                                    // 0000000369CC: BF800000
	s_nop 0                                                    // 0000000369D0: BF800000
	s_nop 0                                                    // 0000000369D4: BF800000
	s_nop 0                                                    // 0000000369D8: BF800000
	s_nop 0                                                    // 0000000369DC: BF800000
	s_nop 0                                                    // 0000000369E0: BF800000
	s_nop 0                                                    // 0000000369E4: BF800000
	s_nop 0                                                    // 0000000369E8: BF800000
	s_nop 0                                                    // 0000000369EC: BF800000
	s_nop 0                                                    // 0000000369F0: BF800000
	s_nop 0                                                    // 0000000369F4: BF800000
	s_nop 0                                                    // 0000000369F8: BF800000
	s_nop 0                                                    // 0000000369FC: BF800000

0000000000036a00 <minmax_i32>:
	s_clause 0x1                                               // 000000036A00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000036A04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000036A0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000036A14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000036A1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000036A20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000036A24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000036A28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000036A2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000036A30: 81050405
	s_wait_kmcnt 0x0                                           // 000000036A34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000036A38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000036A40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000036A44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000036A48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000036A4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000036A50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000036A58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000036A5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000036A60: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000036A68: BFA50010 <minmax_i32+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000036A6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000036A74: 3402009F
	s_wait_kmcnt 0x0                                           // 000000036A78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000036A7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000036A80: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000036A88: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000036A94: BFC00000
	v_minmax_i32 v5, v2, v3, v4                                // 000000036A98: D6650005 04120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 000000036AA0: EE068000 02810000 00000000
	s_endpgm                                                   // 000000036AAC: BFB00000
	s_nop 0                                                    // 000000036AB0: BF800000
	s_nop 0                                                    // 000000036AB4: BF800000
	s_nop 0                                                    // 000000036AB8: BF800000
	s_nop 0                                                    // 000000036ABC: BF800000
	s_nop 0                                                    // 000000036AC0: BF800000
	s_nop 0                                                    // 000000036AC4: BF800000
	s_nop 0                                                    // 000000036AC8: BF800000
	s_nop 0                                                    // 000000036ACC: BF800000
	s_nop 0                                                    // 000000036AD0: BF800000
	s_nop 0                                                    // 000000036AD4: BF800000
	s_nop 0                                                    // 000000036AD8: BF800000
	s_nop 0                                                    // 000000036ADC: BF800000
	s_nop 0                                                    // 000000036AE0: BF800000
	s_nop 0                                                    // 000000036AE4: BF800000
	s_nop 0                                                    // 000000036AE8: BF800000
	s_nop 0                                                    // 000000036AEC: BF800000
	s_nop 0                                                    // 000000036AF0: BF800000
	s_nop 0                                                    // 000000036AF4: BF800000
	s_nop 0                                                    // 000000036AF8: BF800000
	s_nop 0                                                    // 000000036AFC: BF800000

0000000000036b00 <minmax_num_f32>:
	s_clause 0x1                                               // 000000036B00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000036B04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000036B0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000036B14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000036B1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000036B20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000036B24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000036B28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000036B2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000036B30: 81050405
	s_wait_kmcnt 0x0                                           // 000000036B34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000036B38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000036B40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000036B44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000036B48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000036B4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000036B50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000036B58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000036B5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000036B60: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000036B68: BFA50010 <minmax_num_f32+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000036B6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000036B74: 3402009F
	s_wait_kmcnt 0x0                                           // 000000036B78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000036B7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000036B80: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000036B88: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000036B94: BFC00000
	v_minmax_num_f32 v5, v2, v3, v4                            // 000000036B98: D6680005 04120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 000000036BA0: EE068000 02810000 00000000
	s_endpgm                                                   // 000000036BAC: BFB00000
	s_nop 0                                                    // 000000036BB0: BF800000
	s_nop 0                                                    // 000000036BB4: BF800000
	s_nop 0                                                    // 000000036BB8: BF800000
	s_nop 0                                                    // 000000036BBC: BF800000
	s_nop 0                                                    // 000000036BC0: BF800000
	s_nop 0                                                    // 000000036BC4: BF800000
	s_nop 0                                                    // 000000036BC8: BF800000
	s_nop 0                                                    // 000000036BCC: BF800000
	s_nop 0                                                    // 000000036BD0: BF800000
	s_nop 0                                                    // 000000036BD4: BF800000
	s_nop 0                                                    // 000000036BD8: BF800000
	s_nop 0                                                    // 000000036BDC: BF800000
	s_nop 0                                                    // 000000036BE0: BF800000
	s_nop 0                                                    // 000000036BE4: BF800000
	s_nop 0                                                    // 000000036BE8: BF800000
	s_nop 0                                                    // 000000036BEC: BF800000
	s_nop 0                                                    // 000000036BF0: BF800000
	s_nop 0                                                    // 000000036BF4: BF800000
	s_nop 0                                                    // 000000036BF8: BF800000
	s_nop 0                                                    // 000000036BFC: BF800000

0000000000036c00 <maxmin_num_f32>:
	s_clause 0x1                                               // 000000036C00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000036C04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000036C0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000036C14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000036C1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000036C20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000036C24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000036C28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000036C2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000036C30: 81050405
	s_wait_kmcnt 0x0                                           // 000000036C34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000036C38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000036C40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000036C44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000036C48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000036C4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000036C50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000036C58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000036C5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000036C60: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000036C68: BFA50010 <maxmin_num_f32+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000036C6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000036C74: 3402009F
	s_wait_kmcnt 0x0                                           // 000000036C78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000036C7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000036C80: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000036C88: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000036C94: BFC00000
	v_maxmin_num_f32 v5, v2, v3, v4                            // 000000036C98: D6690005 04120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 000000036CA0: EE068000 02810000 00000000
	s_endpgm                                                   // 000000036CAC: BFB00000
	s_nop 0                                                    // 000000036CB0: BF800000
	s_nop 0                                                    // 000000036CB4: BF800000
	s_nop 0                                                    // 000000036CB8: BF800000
	s_nop 0                                                    // 000000036CBC: BF800000
	s_nop 0                                                    // 000000036CC0: BF800000
	s_nop 0                                                    // 000000036CC4: BF800000
	s_nop 0                                                    // 000000036CC8: BF800000
	s_nop 0                                                    // 000000036CCC: BF800000
	s_nop 0                                                    // 000000036CD0: BF800000
	s_nop 0                                                    // 000000036CD4: BF800000
	s_nop 0                                                    // 000000036CD8: BF800000
	s_nop 0                                                    // 000000036CDC: BF800000
	s_nop 0                                                    // 000000036CE0: BF800000
	s_nop 0                                                    // 000000036CE4: BF800000
	s_nop 0                                                    // 000000036CE8: BF800000
	s_nop 0                                                    // 000000036CEC: BF800000
	s_nop 0                                                    // 000000036CF0: BF800000
	s_nop 0                                                    // 000000036CF4: BF800000
	s_nop 0                                                    // 000000036CF8: BF800000
	s_nop 0                                                    // 000000036CFC: BF800000

0000000000036d00 <minmax_num_f16>:
	s_clause 0x1                                               // 000000036D00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000036D04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000036D0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000036D14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000036D1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000036D20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000036D24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000036D28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000036D2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000036D30: 81050405
	s_wait_kmcnt 0x0                                           // 000000036D34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000036D38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000036D40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000036D44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000036D48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000036D4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000036D50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000036D58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000036D5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000036D60: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000036D68: BFA50010 <minmax_num_f16+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000036D6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000036D74: 3402009F
	s_wait_kmcnt 0x0                                           // 000000036D78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000036D7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000036D80: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000036D88: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000036D94: BFC00000
	v_minmax_num_f16 v5, v2, v3, v4                            // 000000036D98: D66A0005 04120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 000000036DA0: EE068000 02810000 00000000
	s_endpgm                                                   // 000000036DAC: BFB00000
	s_nop 0                                                    // 000000036DB0: BF800000
	s_nop 0                                                    // 000000036DB4: BF800000
	s_nop 0                                                    // 000000036DB8: BF800000
	s_nop 0                                                    // 000000036DBC: BF800000
	s_nop 0                                                    // 000000036DC0: BF800000
	s_nop 0                                                    // 000000036DC4: BF800000
	s_nop 0                                                    // 000000036DC8: BF800000
	s_nop 0                                                    // 000000036DCC: BF800000
	s_nop 0                                                    // 000000036DD0: BF800000
	s_nop 0                                                    // 000000036DD4: BF800000
	s_nop 0                                                    // 000000036DD8: BF800000
	s_nop 0                                                    // 000000036DDC: BF800000
	s_nop 0                                                    // 000000036DE0: BF800000
	s_nop 0                                                    // 000000036DE4: BF800000
	s_nop 0                                                    // 000000036DE8: BF800000
	s_nop 0                                                    // 000000036DEC: BF800000
	s_nop 0                                                    // 000000036DF0: BF800000
	s_nop 0                                                    // 000000036DF4: BF800000
	s_nop 0                                                    // 000000036DF8: BF800000
	s_nop 0                                                    // 000000036DFC: BF800000

0000000000036e00 <maxmin_num_f16>:
	s_clause 0x1                                               // 000000036E00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000036E04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000036E0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000036E14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000036E1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000036E20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000036E24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000036E28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000036E2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000036E30: 81050405
	s_wait_kmcnt 0x0                                           // 000000036E34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000036E38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000036E40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000036E44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000036E48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000036E4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000036E50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000036E58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000036E5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000036E60: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000036E68: BFA50010 <maxmin_num_f16+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000036E6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000036E74: 3402009F
	s_wait_kmcnt 0x0                                           // 000000036E78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000036E7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000036E80: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000036E88: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000036E94: BFC00000
	v_maxmin_num_f16 v5, v2, v3, v4                            // 000000036E98: D66B0005 04120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 000000036EA0: EE068000 02810000 00000000
	s_endpgm                                                   // 000000036EAC: BFB00000
	s_nop 0                                                    // 000000036EB0: BF800000
	s_nop 0                                                    // 000000036EB4: BF800000
	s_nop 0                                                    // 000000036EB8: BF800000
	s_nop 0                                                    // 000000036EBC: BF800000
	s_nop 0                                                    // 000000036EC0: BF800000
	s_nop 0                                                    // 000000036EC4: BF800000
	s_nop 0                                                    // 000000036EC8: BF800000
	s_nop 0                                                    // 000000036ECC: BF800000
	s_nop 0                                                    // 000000036ED0: BF800000
	s_nop 0                                                    // 000000036ED4: BF800000
	s_nop 0                                                    // 000000036ED8: BF800000
	s_nop 0                                                    // 000000036EDC: BF800000
	s_nop 0                                                    // 000000036EE0: BF800000
	s_nop 0                                                    // 000000036EE4: BF800000
	s_nop 0                                                    // 000000036EE8: BF800000
	s_nop 0                                                    // 000000036EEC: BF800000
	s_nop 0                                                    // 000000036EF0: BF800000
	s_nop 0                                                    // 000000036EF4: BF800000
	s_nop 0                                                    // 000000036EF8: BF800000
	s_nop 0                                                    // 000000036EFC: BF800000

0000000000036f00 <minimummaximum_f32>:
	s_clause 0x1                                               // 000000036F00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000036F04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000036F0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000036F14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000036F1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000036F20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000036F24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000036F28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000036F2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000036F30: 81050405
	s_wait_kmcnt 0x0                                           // 000000036F34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000036F38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000036F40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000036F44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000036F48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000036F4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000036F50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000036F58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000036F5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000036F60: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000036F68: BFA50010 <minimummaximum_f32+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000036F6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000036F74: 3402009F
	s_wait_kmcnt 0x0                                           // 000000036F78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000036F7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000036F80: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000036F88: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000036F94: BFC00000
	v_minimummaximum_f32 v5, v2, v3, v4                        // 000000036F98: D66C0005 04120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 000000036FA0: EE068000 02810000 00000000
	s_endpgm                                                   // 000000036FAC: BFB00000
	s_nop 0                                                    // 000000036FB0: BF800000
	s_nop 0                                                    // 000000036FB4: BF800000
	s_nop 0                                                    // 000000036FB8: BF800000
	s_nop 0                                                    // 000000036FBC: BF800000
	s_nop 0                                                    // 000000036FC0: BF800000
	s_nop 0                                                    // 000000036FC4: BF800000
	s_nop 0                                                    // 000000036FC8: BF800000
	s_nop 0                                                    // 000000036FCC: BF800000
	s_nop 0                                                    // 000000036FD0: BF800000
	s_nop 0                                                    // 000000036FD4: BF800000
	s_nop 0                                                    // 000000036FD8: BF800000
	s_nop 0                                                    // 000000036FDC: BF800000
	s_nop 0                                                    // 000000036FE0: BF800000
	s_nop 0                                                    // 000000036FE4: BF800000
	s_nop 0                                                    // 000000036FE8: BF800000
	s_nop 0                                                    // 000000036FEC: BF800000
	s_nop 0                                                    // 000000036FF0: BF800000
	s_nop 0                                                    // 000000036FF4: BF800000
	s_nop 0                                                    // 000000036FF8: BF800000
	s_nop 0                                                    // 000000036FFC: BF800000

0000000000037000 <maximumminimum_f32>:
	s_clause 0x1                                               // 000000037000: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000037004: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003700C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000037014: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003701C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000037020: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000037024: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000037028: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003702C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000037030: 81050405
	s_wait_kmcnt 0x0                                           // 000000037034: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000037038: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000037040: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000037044: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000037048: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003704C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000037050: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000037058: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003705C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000037060: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000037068: BFA50010 <maximumminimum_f32+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003706C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000037074: 3402009F
	s_wait_kmcnt 0x0                                           // 000000037078: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003707C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000037080: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000037088: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000037094: BFC00000
	v_maximumminimum_f32 v5, v2, v3, v4                        // 000000037098: D66D0005 04120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000370A0: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000370AC: BFB00000
	s_nop 0                                                    // 0000000370B0: BF800000
	s_nop 0                                                    // 0000000370B4: BF800000
	s_nop 0                                                    // 0000000370B8: BF800000
	s_nop 0                                                    // 0000000370BC: BF800000
	s_nop 0                                                    // 0000000370C0: BF800000
	s_nop 0                                                    // 0000000370C4: BF800000
	s_nop 0                                                    // 0000000370C8: BF800000
	s_nop 0                                                    // 0000000370CC: BF800000
	s_nop 0                                                    // 0000000370D0: BF800000
	s_nop 0                                                    // 0000000370D4: BF800000
	s_nop 0                                                    // 0000000370D8: BF800000
	s_nop 0                                                    // 0000000370DC: BF800000
	s_nop 0                                                    // 0000000370E0: BF800000
	s_nop 0                                                    // 0000000370E4: BF800000
	s_nop 0                                                    // 0000000370E8: BF800000
	s_nop 0                                                    // 0000000370EC: BF800000
	s_nop 0                                                    // 0000000370F0: BF800000
	s_nop 0                                                    // 0000000370F4: BF800000
	s_nop 0                                                    // 0000000370F8: BF800000
	s_nop 0                                                    // 0000000370FC: BF800000

0000000000037100 <minimummaximum_f16>:
	s_clause 0x1                                               // 000000037100: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000037104: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003710C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000037114: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003711C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000037120: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000037124: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000037128: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003712C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000037130: 81050405
	s_wait_kmcnt 0x0                                           // 000000037134: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000037138: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000037140: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000037144: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000037148: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003714C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000037150: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000037158: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003715C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000037160: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000037168: BFA50010 <minimummaximum_f16+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003716C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000037174: 3402009F
	s_wait_kmcnt 0x0                                           // 000000037178: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003717C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000037180: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000037188: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000037194: BFC00000
	v_minimummaximum_f16 v5, v2, v3, v4                        // 000000037198: D66E0005 04120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000371A0: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000371AC: BFB00000
	s_nop 0                                                    // 0000000371B0: BF800000
	s_nop 0                                                    // 0000000371B4: BF800000
	s_nop 0                                                    // 0000000371B8: BF800000
	s_nop 0                                                    // 0000000371BC: BF800000
	s_nop 0                                                    // 0000000371C0: BF800000
	s_nop 0                                                    // 0000000371C4: BF800000
	s_nop 0                                                    // 0000000371C8: BF800000
	s_nop 0                                                    // 0000000371CC: BF800000
	s_nop 0                                                    // 0000000371D0: BF800000
	s_nop 0                                                    // 0000000371D4: BF800000
	s_nop 0                                                    // 0000000371D8: BF800000
	s_nop 0                                                    // 0000000371DC: BF800000
	s_nop 0                                                    // 0000000371E0: BF800000
	s_nop 0                                                    // 0000000371E4: BF800000
	s_nop 0                                                    // 0000000371E8: BF800000
	s_nop 0                                                    // 0000000371EC: BF800000
	s_nop 0                                                    // 0000000371F0: BF800000
	s_nop 0                                                    // 0000000371F4: BF800000
	s_nop 0                                                    // 0000000371F8: BF800000
	s_nop 0                                                    // 0000000371FC: BF800000

0000000000037200 <maximumminimum_f16>:
	s_clause 0x1                                               // 000000037200: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000037204: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003720C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000037214: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003721C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000037220: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000037224: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000037228: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003722C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000037230: 81050405
	s_wait_kmcnt 0x0                                           // 000000037234: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000037238: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000037240: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000037244: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000037248: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003724C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000037250: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000037258: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003725C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000037260: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000037268: BFA50010 <maximumminimum_f16+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003726C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000037274: 3402009F
	s_wait_kmcnt 0x0                                           // 000000037278: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003727C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000037280: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000037288: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000037294: BFC00000
	v_maximumminimum_f16 v5, v2, v3, v4                        // 000000037298: D66F0005 04120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000372A0: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000372AC: BFB00000
	s_nop 0                                                    // 0000000372B0: BF800000
	s_nop 0                                                    // 0000000372B4: BF800000
	s_nop 0                                                    // 0000000372B8: BF800000
	s_nop 0                                                    // 0000000372BC: BF800000
	s_nop 0                                                    // 0000000372C0: BF800000
	s_nop 0                                                    // 0000000372C4: BF800000
	s_nop 0                                                    // 0000000372C8: BF800000
	s_nop 0                                                    // 0000000372CC: BF800000
	s_nop 0                                                    // 0000000372D0: BF800000
	s_nop 0                                                    // 0000000372D4: BF800000
	s_nop 0                                                    // 0000000372D8: BF800000
	s_nop 0                                                    // 0000000372DC: BF800000
	s_nop 0                                                    // 0000000372E0: BF800000
	s_nop 0                                                    // 0000000372E4: BF800000
	s_nop 0                                                    // 0000000372E8: BF800000
	s_nop 0                                                    // 0000000372EC: BF800000
	s_nop 0                                                    // 0000000372F0: BF800000
	s_nop 0                                                    // 0000000372F4: BF800000
	s_nop 0                                                    // 0000000372F8: BF800000
	s_nop 0                                                    // 0000000372FC: BF800000

0000000000037300 <and_b16>:
	s_clause 0x1                                               // 000000037300: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000037304: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003730C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000037314: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003731C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000037320: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000037324: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000037328: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003732C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000037330: 81050405
	s_wait_kmcnt 0x0                                           // 000000037334: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000037338: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000037340: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000037344: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000037348: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003734C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000037350: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000037358: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003735C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000037360: D4C4007E 00020203
	s_cbranch_execz 20                                         // 000000037368: BFA50014 <and_b16+0xbc>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003736C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000037374: 3402009F
	s_wait_kmcnt 0x0                                           // 000000037378: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003737C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000037380: D6520002 00090500
	s_clause 0x1                                               // 000000037388: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 00000003738C: EE050002 00010001 00000C00
	global_load_b64 v[4:5], v[2:3], off                        // 000000037398: EE05407C 00000004 00000002
	s_wait_loadcnt 0x0                                         // 0000000373A4: BFC00000
	v_and_b16 v1, v4, v5                                       // 0000000373A8: D7620001 00020B04
	global_store_b32 v0, v1, s[0:1] scale_offset               // 0000000373B0: EE068000 00810000 00000000
	s_endpgm                                                   // 0000000373BC: BFB00000
	s_nop 0                                                    // 0000000373C0: BF800000
	s_nop 0                                                    // 0000000373C4: BF800000
	s_nop 0                                                    // 0000000373C8: BF800000
	s_nop 0                                                    // 0000000373CC: BF800000
	s_nop 0                                                    // 0000000373D0: BF800000
	s_nop 0                                                    // 0000000373D4: BF800000
	s_nop 0                                                    // 0000000373D8: BF800000
	s_nop 0                                                    // 0000000373DC: BF800000
	s_nop 0                                                    // 0000000373E0: BF800000
	s_nop 0                                                    // 0000000373E4: BF800000
	s_nop 0                                                    // 0000000373E8: BF800000
	s_nop 0                                                    // 0000000373EC: BF800000
	s_nop 0                                                    // 0000000373F0: BF800000
	s_nop 0                                                    // 0000000373F4: BF800000
	s_nop 0                                                    // 0000000373F8: BF800000
	s_nop 0                                                    // 0000000373FC: BF800000

0000000000037400 <or_b16>:
	s_clause 0x1                                               // 000000037400: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000037404: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003740C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000037414: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003741C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000037420: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000037424: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000037428: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003742C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000037430: 81050405
	s_wait_kmcnt 0x0                                           // 000000037434: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000037438: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000037440: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000037444: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000037448: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003744C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000037450: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000037458: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003745C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000037460: D4C4007E 00020203
	s_cbranch_execz 20                                         // 000000037468: BFA50014 <or_b16+0xbc>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003746C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000037474: 3402009F
	s_wait_kmcnt 0x0                                           // 000000037478: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003747C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000037480: D6520002 00090500
	s_clause 0x1                                               // 000000037488: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 00000003748C: EE050002 00010001 00000C00
	global_load_b64 v[4:5], v[2:3], off                        // 000000037498: EE05407C 00000004 00000002
	s_wait_loadcnt 0x0                                         // 0000000374A4: BFC00000
	v_or_b16 v1, v4, v5                                        // 0000000374A8: D7630001 00020B04
	global_store_b32 v0, v1, s[0:1] scale_offset               // 0000000374B0: EE068000 00810000 00000000
	s_endpgm                                                   // 0000000374BC: BFB00000
	s_nop 0                                                    // 0000000374C0: BF800000
	s_nop 0                                                    // 0000000374C4: BF800000
	s_nop 0                                                    // 0000000374C8: BF800000
	s_nop 0                                                    // 0000000374CC: BF800000
	s_nop 0                                                    // 0000000374D0: BF800000
	s_nop 0                                                    // 0000000374D4: BF800000
	s_nop 0                                                    // 0000000374D8: BF800000
	s_nop 0                                                    // 0000000374DC: BF800000
	s_nop 0                                                    // 0000000374E0: BF800000
	s_nop 0                                                    // 0000000374E4: BF800000
	s_nop 0                                                    // 0000000374E8: BF800000
	s_nop 0                                                    // 0000000374EC: BF800000
	s_nop 0                                                    // 0000000374F0: BF800000
	s_nop 0                                                    // 0000000374F4: BF800000
	s_nop 0                                                    // 0000000374F8: BF800000
	s_nop 0                                                    // 0000000374FC: BF800000

0000000000037500 <xor_b16>:
	s_clause 0x1                                               // 000000037500: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000037504: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003750C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000037514: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003751C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000037520: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000037524: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000037528: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003752C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000037530: 81050405
	s_wait_kmcnt 0x0                                           // 000000037534: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000037538: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000037540: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000037544: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000037548: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003754C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000037550: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000037558: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003755C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000037560: D4C4007E 00020203
	s_cbranch_execz 20                                         // 000000037568: BFA50014 <xor_b16+0xbc>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003756C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000037574: 3402009F
	s_wait_kmcnt 0x0                                           // 000000037578: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003757C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000037580: D6520002 00090500
	s_clause 0x1                                               // 000000037588: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 00000003758C: EE050002 00010001 00000C00
	global_load_b64 v[4:5], v[2:3], off                        // 000000037598: EE05407C 00000004 00000002
	s_wait_loadcnt 0x0                                         // 0000000375A4: BFC00000
	v_xor_b16 v1, v4, v5                                       // 0000000375A8: D7640001 00020B04
	global_store_b32 v0, v1, s[0:1] scale_offset               // 0000000375B0: EE068000 00810000 00000000
	s_endpgm                                                   // 0000000375BC: BFB00000
	s_nop 0                                                    // 0000000375C0: BF800000
	s_nop 0                                                    // 0000000375C4: BF800000
	s_nop 0                                                    // 0000000375C8: BF800000
	s_nop 0                                                    // 0000000375CC: BF800000
	s_nop 0                                                    // 0000000375D0: BF800000
	s_nop 0                                                    // 0000000375D4: BF800000
	s_nop 0                                                    // 0000000375D8: BF800000
	s_nop 0                                                    // 0000000375DC: BF800000
	s_nop 0                                                    // 0000000375E0: BF800000
	s_nop 0                                                    // 0000000375E4: BF800000
	s_nop 0                                                    // 0000000375E8: BF800000
	s_nop 0                                                    // 0000000375EC: BF800000
	s_nop 0                                                    // 0000000375F0: BF800000
	s_nop 0                                                    // 0000000375F4: BF800000
	s_nop 0                                                    // 0000000375F8: BF800000
	s_nop 0                                                    // 0000000375FC: BF800000

0000000000037600 <minimum_f32>:
	s_clause 0x1                                               // 000000037600: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000037604: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003760C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000037614: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003761C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000037620: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000037624: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000037628: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003762C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000037630: 81050405
	s_wait_kmcnt 0x0                                           // 000000037634: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000037638: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000037640: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000037644: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000037648: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003764C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000037650: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000037658: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003765C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000037660: D4C4007E 00020203
	s_cbranch_execz 20                                         // 000000037668: BFA50014 <minimum_f32+0xbc>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003766C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000037674: 3402009F
	s_wait_kmcnt 0x0                                           // 000000037678: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003767C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000037680: D6520002 00090500
	s_clause 0x1                                               // 000000037688: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 00000003768C: EE050002 00010001 00000C00
	global_load_b64 v[4:5], v[2:3], off                        // 000000037698: EE05407C 00000004 00000002
	s_wait_loadcnt 0x0                                         // 0000000376A4: BFC00000
	v_minimum_f32 v1, v4, v5                                   // 0000000376A8: D7650001 00020B04
	global_store_b32 v0, v1, s[0:1] scale_offset               // 0000000376B0: EE068000 00810000 00000000
	s_endpgm                                                   // 0000000376BC: BFB00000
	s_nop 0                                                    // 0000000376C0: BF800000
	s_nop 0                                                    // 0000000376C4: BF800000
	s_nop 0                                                    // 0000000376C8: BF800000
	s_nop 0                                                    // 0000000376CC: BF800000
	s_nop 0                                                    // 0000000376D0: BF800000
	s_nop 0                                                    // 0000000376D4: BF800000
	s_nop 0                                                    // 0000000376D8: BF800000
	s_nop 0                                                    // 0000000376DC: BF800000
	s_nop 0                                                    // 0000000376E0: BF800000
	s_nop 0                                                    // 0000000376E4: BF800000
	s_nop 0                                                    // 0000000376E8: BF800000
	s_nop 0                                                    // 0000000376EC: BF800000
	s_nop 0                                                    // 0000000376F0: BF800000
	s_nop 0                                                    // 0000000376F4: BF800000
	s_nop 0                                                    // 0000000376F8: BF800000
	s_nop 0                                                    // 0000000376FC: BF800000

0000000000037700 <maximum_f32>:
	s_clause 0x1                                               // 000000037700: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000037704: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003770C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000037714: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003771C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000037720: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000037724: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000037728: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003772C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000037730: 81050405
	s_wait_kmcnt 0x0                                           // 000000037734: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000037738: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000037740: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000037744: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000037748: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003774C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000037750: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000037758: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003775C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000037760: D4C4007E 00020203
	s_cbranch_execz 20                                         // 000000037768: BFA50014 <maximum_f32+0xbc>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003776C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000037774: 3402009F
	s_wait_kmcnt 0x0                                           // 000000037778: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003777C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000037780: D6520002 00090500
	s_clause 0x1                                               // 000000037788: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 00000003778C: EE050002 00010001 00000C00
	global_load_b64 v[4:5], v[2:3], off                        // 000000037798: EE05407C 00000004 00000002
	s_wait_loadcnt 0x0                                         // 0000000377A4: BFC00000
	v_maximum_f32 v1, v4, v5                                   // 0000000377A8: D7660001 00020B04
	global_store_b32 v0, v1, s[0:1] scale_offset               // 0000000377B0: EE068000 00810000 00000000
	s_endpgm                                                   // 0000000377BC: BFB00000
	s_nop 0                                                    // 0000000377C0: BF800000
	s_nop 0                                                    // 0000000377C4: BF800000
	s_nop 0                                                    // 0000000377C8: BF800000
	s_nop 0                                                    // 0000000377CC: BF800000
	s_nop 0                                                    // 0000000377D0: BF800000
	s_nop 0                                                    // 0000000377D4: BF800000
	s_nop 0                                                    // 0000000377D8: BF800000
	s_nop 0                                                    // 0000000377DC: BF800000
	s_nop 0                                                    // 0000000377E0: BF800000
	s_nop 0                                                    // 0000000377E4: BF800000
	s_nop 0                                                    // 0000000377E8: BF800000
	s_nop 0                                                    // 0000000377EC: BF800000
	s_nop 0                                                    // 0000000377F0: BF800000
	s_nop 0                                                    // 0000000377F4: BF800000
	s_nop 0                                                    // 0000000377F8: BF800000
	s_nop 0                                                    // 0000000377FC: BF800000

0000000000037800 <minimum_f16>:
	s_clause 0x1                                               // 000000037800: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000037804: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003780C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000037814: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003781C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000037820: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000037824: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000037828: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003782C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000037830: 81050405
	s_wait_kmcnt 0x0                                           // 000000037834: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000037838: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000037840: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000037844: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000037848: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003784C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000037850: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000037858: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003785C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000037860: D4C4007E 00020203
	s_cbranch_execz 20                                         // 000000037868: BFA50014 <minimum_f16+0xbc>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003786C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000037874: 3402009F
	s_wait_kmcnt 0x0                                           // 000000037878: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003787C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000037880: D6520002 00090500
	s_clause 0x1                                               // 000000037888: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 00000003788C: EE050002 00010001 00000C00
	global_load_b64 v[4:5], v[2:3], off                        // 000000037898: EE05407C 00000004 00000002
	s_wait_loadcnt 0x0                                         // 0000000378A4: BFC00000
	v_minimum_f16 v1, v4, v5                                   // 0000000378A8: D7670001 00020B04
	global_store_b32 v0, v1, s[0:1] scale_offset               // 0000000378B0: EE068000 00810000 00000000
	s_endpgm                                                   // 0000000378BC: BFB00000
	s_nop 0                                                    // 0000000378C0: BF800000
	s_nop 0                                                    // 0000000378C4: BF800000
	s_nop 0                                                    // 0000000378C8: BF800000
	s_nop 0                                                    // 0000000378CC: BF800000
	s_nop 0                                                    // 0000000378D0: BF800000
	s_nop 0                                                    // 0000000378D4: BF800000
	s_nop 0                                                    // 0000000378D8: BF800000
	s_nop 0                                                    // 0000000378DC: BF800000
	s_nop 0                                                    // 0000000378E0: BF800000
	s_nop 0                                                    // 0000000378E4: BF800000
	s_nop 0                                                    // 0000000378E8: BF800000
	s_nop 0                                                    // 0000000378EC: BF800000
	s_nop 0                                                    // 0000000378F0: BF800000
	s_nop 0                                                    // 0000000378F4: BF800000
	s_nop 0                                                    // 0000000378F8: BF800000
	s_nop 0                                                    // 0000000378FC: BF800000

0000000000037900 <maximum_f16>:
	s_clause 0x1                                               // 000000037900: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000037904: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003790C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000037914: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003791C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000037920: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000037924: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000037928: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003792C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000037930: 81050405
	s_wait_kmcnt 0x0                                           // 000000037934: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000037938: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000037940: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000037944: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000037948: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003794C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000037950: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000037958: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003795C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000037960: D4C4007E 00020203
	s_cbranch_execz 20                                         // 000000037968: BFA50014 <maximum_f16+0xbc>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003796C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000037974: 3402009F
	s_wait_kmcnt 0x0                                           // 000000037978: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003797C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000037980: D6520002 00090500
	s_clause 0x1                                               // 000000037988: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 00000003798C: EE050002 00010001 00000C00
	global_load_b64 v[4:5], v[2:3], off                        // 000000037998: EE05407C 00000004 00000002
	s_wait_loadcnt 0x0                                         // 0000000379A4: BFC00000
	v_maximum_f16 v1, v4, v5                                   // 0000000379A8: D7680001 00020B04
	global_store_b32 v0, v1, s[0:1] scale_offset               // 0000000379B0: EE068000 00810000 00000000
	s_endpgm                                                   // 0000000379BC: BFB00000
	s_nop 0                                                    // 0000000379C0: BF800000
	s_nop 0                                                    // 0000000379C4: BF800000
	s_nop 0                                                    // 0000000379C8: BF800000
	s_nop 0                                                    // 0000000379CC: BF800000
	s_nop 0                                                    // 0000000379D0: BF800000
	s_nop 0                                                    // 0000000379D4: BF800000
	s_nop 0                                                    // 0000000379D8: BF800000
	s_nop 0                                                    // 0000000379DC: BF800000
	s_nop 0                                                    // 0000000379E0: BF800000
	s_nop 0                                                    // 0000000379E4: BF800000
	s_nop 0                                                    // 0000000379E8: BF800000
	s_nop 0                                                    // 0000000379EC: BF800000
	s_nop 0                                                    // 0000000379F0: BF800000
	s_nop 0                                                    // 0000000379F4: BF800000
	s_nop 0                                                    // 0000000379F8: BF800000
	s_nop 0                                                    // 0000000379FC: BF800000

0000000000037a00 <minimum_f16_sel>:
	s_clause 0x1                                               // 000000037A00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000037A04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000037A0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000037A14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000037A1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000037A20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000037A24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000037A28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000037A2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000037A30: 81050405
	s_wait_kmcnt 0x0                                           // 000000037A34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000037A38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000037A40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000037A44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000037A48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000037A4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000037A50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000037A58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000037A5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000037A60: D4C4007E 00020203
	s_cbranch_execz 20                                         // 000000037A68: BFA50014 <minimum_f16_sel+0xbc>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000037A6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000037A74: 3402009F
	s_wait_kmcnt 0x0                                           // 000000037A78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000037A7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000037A80: D6520002 00090500
	s_clause 0x1                                               // 000000037A88: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 000000037A8C: EE050002 00010001 00000C00
	global_load_b64 v[4:5], v[2:3], off                        // 000000037A98: EE05407C 00000004 00000002
	s_wait_loadcnt 0x0                                         // 000000037AA4: BFC00000
	v_minimum_f16 v1, v4, -v5 op_sel:[0,1,1]                   // 000000037AA8: D7675001 40020B04
	global_store_b32 v0, v1, s[0:1] scale_offset               // 000000037AB0: EE068000 00810000 00000000
	s_endpgm                                                   // 000000037ABC: BFB00000
	s_nop 0                                                    // 000000037AC0: BF800000
	s_nop 0                                                    // 000000037AC4: BF800000
	s_nop 0                                                    // 000000037AC8: BF800000
	s_nop 0                                                    // 000000037ACC: BF800000
	s_nop 0                                                    // 000000037AD0: BF800000
	s_nop 0                                                    // 000000037AD4: BF800000
	s_nop 0                                                    // 000000037AD8: BF800000
	s_nop 0                                                    // 000000037ADC: BF800000
	s_nop 0                                                    // 000000037AE0: BF800000
	s_nop 0                                                    // 000000037AE4: BF800000
	s_nop 0                                                    // 000000037AE8: BF800000
	s_nop 0                                                    // 000000037AEC: BF800000
	s_nop 0                                                    // 000000037AF0: BF800000
	s_nop 0                                                    // 000000037AF4: BF800000
	s_nop 0                                                    // 000000037AF8: BF800000
	s_nop 0                                                    // 000000037AFC: BF800000

0000000000037b00 <min_u64>:
	s_clause 0x1                                               // 000000037B00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000037B04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000037B0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000037B14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000037B1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000037B20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000037B24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000037B28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000037B2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000037B30: 81050405
	s_wait_kmcnt 0x0                                           // 000000037B34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000037B38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000037B40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000037B44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000037B48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000037B4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000037B50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000037B58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000037B5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000037B60: D4C4007E 00020203
	s_cbranch_execz 17                                         // 000000037B68: BFA50011 <min_u64+0xb0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000037B6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000037B74: 3402009F
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000037B78: BF8700A1
	v_lshlrev_b64_e32 v[4:5], 2, v[0:1]                        // 000000037B7C: 3E080082
	s_wait_kmcnt 0x0                                           // 000000037B80: BFC70000
	v_add_nc_u64_e32 v[0:1], s[2:3], v[4:5]                    // 000000037B84: 50000802
	v_add_nc_u64_e32 v[4:5], s[0:1], v[4:5]                    // 000000037B88: 50080800
	global_load_b128 v[0:3], v[0:1], off                       // 000000037B8C: EE05C07C 00000000 00000000
	s_wait_loadcnt 0x0                                         // 000000037B98: BFC00000
	v_min_u64 v[0:1], v[0:1], v[2:3]                           // 000000037B9C: D7180000 00020500
	global_store_b64 v[4:5], v[0:1], off                       // 000000037BA4: EE06C07C 00000000 00000004
	s_endpgm                                                   // 000000037BB0: BFB00000
	s_nop 0                                                    // 000000037BB4: BF800000
	s_nop 0                                                    // 000000037BB8: BF800000
	s_nop 0                                                    // 000000037BBC: BF800000
	s_nop 0                                                    // 000000037BC0: BF800000
	s_nop 0                                                    // 000000037BC4: BF800000
	s_nop 0                                                    // 000000037BC8: BF800000
	s_nop 0                                                    // 000000037BCC: BF800000
	s_nop 0                                                    // 000000037BD0: BF800000
	s_nop 0                                                    // 000000037BD4: BF800000
	s_nop 0                                                    // 000000037BD8: BF800000
	s_nop 0                                                    // 000000037BDC: BF800000
	s_nop 0                                                    // 000000037BE0: BF800000
	s_nop 0                                                    // 000000037BE4: BF800000
	s_nop 0                                                    // 000000037BE8: BF800000
	s_nop 0                                                    // 000000037BEC: BF800000
	s_nop 0                                                    // 000000037BF0: BF800000
	s_nop 0                                                    // 000000037BF4: BF800000
	s_nop 0                                                    // 000000037BF8: BF800000
	s_nop 0                                                    // 000000037BFC: BF800000

0000000000037c00 <max_u64>:
	s_clause 0x1                                               // 000000037C00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000037C04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000037C0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000037C14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000037C1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000037C20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000037C24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000037C28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000037C2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000037C30: 81050405
	s_wait_kmcnt 0x0                                           // 000000037C34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000037C38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000037C40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000037C44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000037C48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000037C4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000037C50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000037C58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000037C5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000037C60: D4C4007E 00020203
	s_cbranch_execz 17                                         // 000000037C68: BFA50011 <max_u64+0xb0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000037C6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000037C74: 3402009F
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000037C78: BF8700A1
	v_lshlrev_b64_e32 v[4:5], 2, v[0:1]                        // 000000037C7C: 3E080082
	s_wait_kmcnt 0x0                                           // 000000037C80: BFC70000
	v_add_nc_u64_e32 v[0:1], s[2:3], v[4:5]                    // 000000037C84: 50000802
	v_add_nc_u64_e32 v[4:5], s[0:1], v[4:5]                    // 000000037C88: 50080800
	global_load_b128 v[0:3], v[0:1], off                       // 000000037C8C: EE05C07C 00000000 00000000
	s_wait_loadcnt 0x0                                         // 000000037C98: BFC00000
	v_max_u64 v[0:1], v[0:1], v[2:3]                           // 000000037C9C: D7190000 00020500
	global_store_b64 v[4:5], v[0:1], off                       // 000000037CA4: EE06C07C 00000000 00000004
	s_endpgm                                                   // 000000037CB0: BFB00000
	s_nop 0                                                    // 000000037CB4: BF800000
	s_nop 0                                                    // 000000037CB8: BF800000
	s_nop 0                                                    // 000000037CBC: BF800000
	s_nop 0                                                    // 000000037CC0: BF800000
	s_nop 0                                                    // 000000037CC4: BF800000
	s_nop 0                                                    // 000000037CC8: BF800000
	s_nop 0                                                    // 000000037CCC: BF800000
	s_nop 0                                                    // 000000037CD0: BF800000
	s_nop 0                                                    // 000000037CD4: BF800000
	s_nop 0                                                    // 000000037CD8: BF800000
	s_nop 0                                                    // 000000037CDC: BF800000
	s_nop 0                                                    // 000000037CE0: BF800000
	s_nop 0                                                    // 000000037CE4: BF800000
	s_nop 0                                                    // 000000037CE8: BF800000
	s_nop 0                                                    // 000000037CEC: BF800000
	s_nop 0                                                    // 000000037CF0: BF800000
	s_nop 0                                                    // 000000037CF4: BF800000
	s_nop 0                                                    // 000000037CF8: BF800000
	s_nop 0                                                    // 000000037CFC: BF800000

0000000000037d00 <min_i64>:
	s_clause 0x1                                               // 000000037D00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000037D04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000037D0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000037D14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000037D1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000037D20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000037D24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000037D28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000037D2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000037D30: 81050405
	s_wait_kmcnt 0x0                                           // 000000037D34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000037D38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000037D40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000037D44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000037D48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000037D4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000037D50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000037D58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000037D5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000037D60: D4C4007E 00020203
	s_cbranch_execz 17                                         // 000000037D68: BFA50011 <min_i64+0xb0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000037D6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000037D74: 3402009F
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000037D78: BF8700A1
	v_lshlrev_b64_e32 v[4:5], 2, v[0:1]                        // 000000037D7C: 3E080082
	s_wait_kmcnt 0x0                                           // 000000037D80: BFC70000
	v_add_nc_u64_e32 v[0:1], s[2:3], v[4:5]                    // 000000037D84: 50000802
	v_add_nc_u64_e32 v[4:5], s[0:1], v[4:5]                    // 000000037D88: 50080800
	global_load_b128 v[0:3], v[0:1], off                       // 000000037D8C: EE05C07C 00000000 00000000
	s_wait_loadcnt 0x0                                         // 000000037D98: BFC00000
	v_min_i64 v[0:1], v[0:1], v[2:3]                           // 000000037D9C: D71A0000 00020500
	global_store_b64 v[4:5], v[0:1], off                       // 000000037DA4: EE06C07C 00000000 00000004
	s_endpgm                                                   // 000000037DB0: BFB00000
	s_nop 0                                                    // 000000037DB4: BF800000
	s_nop 0                                                    // 000000037DB8: BF800000
	s_nop 0                                                    // 000000037DBC: BF800000
	s_nop 0                                                    // 000000037DC0: BF800000
	s_nop 0                                                    // 000000037DC4: BF800000
	s_nop 0                                                    // 000000037DC8: BF800000
	s_nop 0                                                    // 000000037DCC: BF800000
	s_nop 0                                                    // 000000037DD0: BF800000
	s_nop 0                                                    // 000000037DD4: BF800000
	s_nop 0                                                    // 000000037DD8: BF800000
	s_nop 0                                                    // 000000037DDC: BF800000
	s_nop 0                                                    // 000000037DE0: BF800000
	s_nop 0                                                    // 000000037DE4: BF800000
	s_nop 0                                                    // 000000037DE8: BF800000
	s_nop 0                                                    // 000000037DEC: BF800000
	s_nop 0                                                    // 000000037DF0: BF800000
	s_nop 0                                                    // 000000037DF4: BF800000
	s_nop 0                                                    // 000000037DF8: BF800000
	s_nop 0                                                    // 000000037DFC: BF800000

0000000000037e00 <max_i64>:
	s_clause 0x1                                               // 000000037E00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000037E04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000037E0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000037E14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000037E1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000037E20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000037E24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000037E28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000037E2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000037E30: 81050405
	s_wait_kmcnt 0x0                                           // 000000037E34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000037E38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000037E40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000037E44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000037E48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000037E4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000037E50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000037E58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000037E5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000037E60: D4C4007E 00020203
	s_cbranch_execz 17                                         // 000000037E68: BFA50011 <max_i64+0xb0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000037E6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000037E74: 3402009F
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000037E78: BF8700A1
	v_lshlrev_b64_e32 v[4:5], 2, v[0:1]                        // 000000037E7C: 3E080082
	s_wait_kmcnt 0x0                                           // 000000037E80: BFC70000
	v_add_nc_u64_e32 v[0:1], s[2:3], v[4:5]                    // 000000037E84: 50000802
	v_add_nc_u64_e32 v[4:5], s[0:1], v[4:5]                    // 000000037E88: 50080800
	global_load_b128 v[0:3], v[0:1], off                       // 000000037E8C: EE05C07C 00000000 00000000
	s_wait_loadcnt 0x0                                         // 000000037E98: BFC00000
	v_max_i64 v[0:1], v[0:1], v[2:3]                           // 000000037E9C: D71B0000 00020500
	global_store_b64 v[4:5], v[0:1], off                       // 000000037EA4: EE06C07C 00000000 00000004
	s_endpgm                                                   // 000000037EB0: BFB00000
	s_nop 0                                                    // 000000037EB4: BF800000
	s_nop 0                                                    // 000000037EB8: BF800000
	s_nop 0                                                    // 000000037EBC: BF800000
	s_nop 0                                                    // 000000037EC0: BF800000
	s_nop 0                                                    // 000000037EC4: BF800000
	s_nop 0                                                    // 000000037EC8: BF800000
	s_nop 0                                                    // 000000037ECC: BF800000
	s_nop 0                                                    // 000000037ED0: BF800000
	s_nop 0                                                    // 000000037ED4: BF800000
	s_nop 0                                                    // 000000037ED8: BF800000
	s_nop 0                                                    // 000000037EDC: BF800000
	s_nop 0                                                    // 000000037EE0: BF800000
	s_nop 0                                                    // 000000037EE4: BF800000
	s_nop 0                                                    // 000000037EE8: BF800000
	s_nop 0                                                    // 000000037EEC: BF800000
	s_nop 0                                                    // 000000037EF0: BF800000
	s_nop 0                                                    // 000000037EF4: BF800000
	s_nop 0                                                    // 000000037EF8: BF800000
	s_nop 0                                                    // 000000037EFC: BF800000

0000000000037f00 <minimum_f64>:
	s_clause 0x1                                               // 000000037F00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000037F04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000037F0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000037F14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000037F1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000037F20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000037F24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000037F28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000037F2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000037F30: 81050405
	s_wait_kmcnt 0x0                                           // 000000037F34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000037F38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000037F40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000037F44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000037F48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000037F4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000037F50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000037F58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000037F5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000037F60: D4C4007E 00020203
	s_cbranch_execz 17                                         // 000000037F68: BFA50011 <minimum_f64+0xb0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000037F6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000037F74: 3402009F
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000037F78: BF8700A1
	v_lshlrev_b64_e32 v[4:5], 2, v[0:1]                        // 000000037F7C: 3E080082
	s_wait_kmcnt 0x0                                           // 000000037F80: BFC70000
	v_add_nc_u64_e32 v[0:1], s[2:3], v[4:5]                    // 000000037F84: 50000802
	v_add_nc_u64_e32 v[4:5], s[0:1], v[4:5]                    // 000000037F88: 50080800
	global_load_b128 v[0:3], v[0:1], off                       // 000000037F8C: EE05C07C 00000000 00000000
	s_wait_loadcnt 0x0                                         // 000000037F98: BFC00000
	v_minimum_f64 v[0:1], v[0:1], v[2:3]                       // 000000037F9C: D7410000 00020500
	global_store_b64 v[4:5], v[0:1], off                       // 000000037FA4: EE06C07C 00000000 00000004
	s_endpgm                                                   // 000000037FB0: BFB00000
	s_nop 0                                                    // 000000037FB4: BF800000
	s_nop 0                                                    // 000000037FB8: BF800000
	s_nop 0                                                    // 000000037FBC: BF800000
	s_nop 0                                                    // 000000037FC0: BF800000
	s_nop 0                                                    // 000000037FC4: BF800000
	s_nop 0                                                    // 000000037FC8: BF800000
	s_nop 0                                                    // 000000037FCC: BF800000
	s_nop 0                                                    // 000000037FD0: BF800000
	s_nop 0                                                    // 000000037FD4: BF800000
	s_nop 0                                                    // 000000037FD8: BF800000
	s_nop 0                                                    // 000000037FDC: BF800000
	s_nop 0                                                    // 000000037FE0: BF800000
	s_nop 0                                                    // 000000037FE4: BF800000
	s_nop 0                                                    // 000000037FE8: BF800000
	s_nop 0                                                    // 000000037FEC: BF800000
	s_nop 0                                                    // 000000037FF0: BF800000
	s_nop 0                                                    // 000000037FF4: BF800000
	s_nop 0                                                    // 000000037FF8: BF800000
	s_nop 0                                                    // 000000037FFC: BF800000

0000000000038000 <maximum_f64>:
	s_clause 0x1                                               // 000000038000: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000038004: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003800C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000038014: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003801C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000038020: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000038024: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000038028: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003802C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000038030: 81050405
	s_wait_kmcnt 0x0                                           // 000000038034: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000038038: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000038040: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000038044: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000038048: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003804C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000038050: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000038058: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003805C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000038060: D4C4007E 00020203
	s_cbranch_execz 17                                         // 000000038068: BFA50011 <maximum_f64+0xb0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003806C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000038074: 3402009F
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000038078: BF8700A1
	v_lshlrev_b64_e32 v[4:5], 2, v[0:1]                        // 00000003807C: 3E080082
	s_wait_kmcnt 0x0                                           // 000000038080: BFC70000
	v_add_nc_u64_e32 v[0:1], s[2:3], v[4:5]                    // 000000038084: 50000802
	v_add_nc_u64_e32 v[4:5], s[0:1], v[4:5]                    // 000000038088: 50080800
	global_load_b128 v[0:3], v[0:1], off                       // 00000003808C: EE05C07C 00000000 00000000
	s_wait_loadcnt 0x0                                         // 000000038098: BFC00000
	v_maximum_f64 v[0:1], v[0:1], v[2:3]                       // 00000003809C: D7420000 00020500
	global_store_b64 v[4:5], v[0:1], off                       // 0000000380A4: EE06C07C 00000000 00000004
	s_endpgm                                                   // 0000000380B0: BFB00000
	s_nop 0                                                    // 0000000380B4: BF800000
	s_nop 0                                                    // 0000000380B8: BF800000
	s_nop 0                                                    // 0000000380BC: BF800000
	s_nop 0                                                    // 0000000380C0: BF800000
	s_nop 0                                                    // 0000000380C4: BF800000
	s_nop 0                                                    // 0000000380C8: BF800000
	s_nop 0                                                    // 0000000380CC: BF800000
	s_nop 0                                                    // 0000000380D0: BF800000
	s_nop 0                                                    // 0000000380D4: BF800000
	s_nop 0                                                    // 0000000380D8: BF800000
	s_nop 0                                                    // 0000000380DC: BF800000
	s_nop 0                                                    // 0000000380E0: BF800000
	s_nop 0                                                    // 0000000380E4: BF800000
	s_nop 0                                                    // 0000000380E8: BF800000
	s_nop 0                                                    // 0000000380EC: BF800000
	s_nop 0                                                    // 0000000380F0: BF800000
	s_nop 0                                                    // 0000000380F4: BF800000
	s_nop 0                                                    // 0000000380F8: BF800000
	s_nop 0                                                    // 0000000380FC: BF800000

0000000000038100 <pk_fma_bf16>:
	s_clause 0x1                                               // 000000038100: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000038104: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003810C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000038114: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003811C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000038120: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000038124: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000038128: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003812C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000038130: 81050405
	s_wait_kmcnt 0x0                                           // 000000038134: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000038138: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000038140: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000038144: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000038148: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003814C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000038150: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000038158: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003815C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000038160: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000038168: BFA50010 <pk_fma_bf16+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003816C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000038174: 3402009F
	s_wait_kmcnt 0x0                                           // 000000038178: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003817C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000038180: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000038188: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000038194: BFC00000
	v_pk_fma_bf16 v5, v2, v3, v4                               // 000000038198: CC114005 1C120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000381A0: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000381AC: BFB00000
	s_nop 0                                                    // 0000000381B0: BF800000
	s_nop 0                                                    // 0000000381B4: BF800000
	s_nop 0                                                    // 0000000381B8: BF800000
	s_nop 0                                                    // 0000000381BC: BF800000
	s_nop 0                                                    // 0000000381C0: BF800000
	s_nop 0                                                    // 0000000381C4: BF800000
	s_nop 0                                                    // 0000000381C8: BF800000
	s_nop 0                                                    // 0000000381CC: BF800000
	s_nop 0                                                    // 0000000381D0: BF800000
	s_nop 0                                                    // 0000000381D4: BF800000
	s_nop 0                                                    // 0000000381D8: BF800000
	s_nop 0                                                    // 0000000381DC: BF800000
	s_nop 0                                                    // 0000000381E0: BF800000
	s_nop 0                                                    // 0000000381E4: BF800000
	s_nop 0                                                    // 0000000381E8: BF800000
	s_nop 0                                                    // 0000000381EC: BF800000
	s_nop 0                                                    // 0000000381F0: BF800000
	s_nop 0                                                    // 0000000381F4: BF800000
	s_nop 0                                                    // 0000000381F8: BF800000
	s_nop 0                                                    // 0000000381FC: BF800000

0000000000038200 <pk_fma_bf16_mods>:
	s_clause 0x1                                               // 000000038200: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000038204: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003820C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000038214: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003821C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000038220: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000038224: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000038228: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003822C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000038230: 81050405
	s_wait_kmcnt 0x0                                           // 000000038234: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000038238: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000038240: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000038244: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000038248: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003824C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000038250: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000038258: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003825C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000038260: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000038268: BFA50010 <pk_fma_bf16_mods+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003826C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000038274: 3402009F
	s_wait_kmcnt 0x0                                           // 000000038278: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003827C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000038280: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000038288: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000038294: BFC00000
	v_pk_fma_bf16 v5, v2, v3, v4 op_sel:[1,0,0] neg_lo:[1,0,0] neg_hi:[0,0,1] clamp// 000000038298: CC11CC05 3C120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000382A0: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000382AC: BFB00000
	s_nop 0                                                    // 0000000382B0: BF800000
	s_nop 0                                                    // 0000000382B4: BF800000
	s_nop 0                                                    // 0000000382B8: BF800000
	s_nop 0                                                    // 0000000382BC: BF800000
	s_nop 0                                                    // 0000000382C0: BF800000
	s_nop 0                                                    // 0000000382C4: BF800000
	s_nop 0                                                    // 0000000382C8: BF800000
	s_nop 0                                                    // 0000000382CC: BF800000
	s_nop 0                                                    // 0000000382D0: BF800000
	s_nop 0                                                    // 0000000382D4: BF800000
	s_nop 0                                                    // 0000000382D8: BF800000
	s_nop 0                                                    // 0000000382DC: BF800000
	s_nop 0                                                    // 0000000382E0: BF800000
	s_nop 0                                                    // 0000000382E4: BF800000
	s_nop 0                                                    // 0000000382E8: BF800000
	s_nop 0                                                    // 0000000382EC: BF800000
	s_nop 0                                                    // 0000000382F0: BF800000
	s_nop 0                                                    // 0000000382F4: BF800000
	s_nop 0                                                    // 0000000382F8: BF800000
	s_nop 0                                                    // 0000000382FC: BF800000

0000000000038300 <pk_add_bf16>:
	s_clause 0x1                                               // 000000038300: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000038304: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003830C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000038314: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003831C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000038320: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000038324: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000038328: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003832C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000038330: 81050405
	s_wait_kmcnt 0x0                                           // 000000038334: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000038338: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000038340: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000038344: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000038348: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003834C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000038350: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000038358: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003835C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000038360: D4C4007E 00020203
	s_cbranch_execz 20                                         // 000000038368: BFA50014 <pk_add_bf16+0xbc>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003836C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000038374: 3402009F
	s_wait_kmcnt 0x0                                           // 000000038378: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003837C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000038380: D6520002 00090500
	s_clause 0x1                                               // 000000038388: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 00000003838C: EE050002 00010001 00000C00
	global_load_b64 v[4:5], v[2:3], off                        // 000000038398: EE05407C 00000004 00000002
	s_wait_loadcnt 0x0                                         // 0000000383A4: BFC00000
	v_pk_add_bf16 v1, v4, v5                                   // 0000000383A8: CC234001 18020B04
	global_store_b32 v0, v1, s[0:1] scale_offset               // 0000000383B0: EE068000 00810000 00000000
	s_endpgm                                                   // 0000000383BC: BFB00000
	s_nop 0                                                    // 0000000383C0: BF800000
	s_nop 0                                                    // 0000000383C4: BF800000
	s_nop 0                                                    // 0000000383C8: BF800000
	s_nop 0                                                    // 0000000383CC: BF800000
	s_nop 0                                                    // 0000000383D0: BF800000
	s_nop 0                                                    // 0000000383D4: BF800000
	s_nop 0                                                    // 0000000383D8: BF800000
	s_nop 0                                                    // 0000000383DC: BF800000
	s_nop 0                                                    // 0000000383E0: BF800000
	s_nop 0                                                    // 0000000383E4: BF800000
	s_nop 0                                                    // 0000000383E8: BF800000
	s_nop 0                                                    // 0000000383EC: BF800000
	s_nop 0                                                    // 0000000383F0: BF800000
	s_nop 0                                                    // 0000000383F4: BF800000
	s_nop 0                                                    // 0000000383F8: BF800000
	s_nop 0                                                    // 0000000383FC: BF800000

0000000000038400 <pk_mul_bf16>:
	s_clause 0x1                                               // 000000038400: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000038404: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003840C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000038414: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003841C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000038420: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000038424: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000038428: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003842C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000038430: 81050405
	s_wait_kmcnt 0x0                                           // 000000038434: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000038438: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000038440: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000038444: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000038448: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003844C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000038450: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000038458: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003845C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000038460: D4C4007E 00020203
	s_cbranch_execz 20                                         // 000000038468: BFA50014 <pk_mul_bf16+0xbc>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003846C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000038474: 3402009F
	s_wait_kmcnt 0x0                                           // 000000038478: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003847C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000038480: D6520002 00090500
	s_clause 0x1                                               // 000000038488: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 00000003848C: EE050002 00010001 00000C00
	global_load_b64 v[4:5], v[2:3], off                        // 000000038498: EE05407C 00000004 00000002
	s_wait_loadcnt 0x0                                         // 0000000384A4: BFC00000
	v_pk_mul_bf16 v1, v4, v5                                   // 0000000384A8: CC2A4001 18020B04
	global_store_b32 v0, v1, s[0:1] scale_offset               // 0000000384B0: EE068000 00810000 00000000
	s_endpgm                                                   // 0000000384BC: BFB00000
	s_nop 0                                                    // 0000000384C0: BF800000
	s_nop 0                                                    // 0000000384C4: BF800000
	s_nop 0                                                    // 0000000384C8: BF800000
	s_nop 0                                                    // 0000000384CC: BF800000
	s_nop 0                                                    // 0000000384D0: BF800000
	s_nop 0                                                    // 0000000384D4: BF800000
	s_nop 0                                                    // 0000000384D8: BF800000
	s_nop 0                                                    // 0000000384DC: BF800000
	s_nop 0                                                    // 0000000384E0: BF800000
	s_nop 0                                                    // 0000000384E4: BF800000
	s_nop 0                                                    // 0000000384E8: BF800000
	s_nop 0                                                    // 0000000384EC: BF800000
	s_nop 0                                                    // 0000000384F0: BF800000
	s_nop 0                                                    // 0000000384F4: BF800000
	s_nop 0                                                    // 0000000384F8: BF800000
	s_nop 0                                                    // 0000000384FC: BF800000

0000000000038500 <pk_min_num_bf16>:
	s_clause 0x1                                               // 000000038500: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000038504: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003850C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000038514: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003851C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000038520: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000038524: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000038528: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003852C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000038530: 81050405
	s_wait_kmcnt 0x0                                           // 000000038534: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000038538: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000038540: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000038544: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000038548: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003854C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000038550: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000038558: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003855C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000038560: D4C4007E 00020203
	s_cbranch_execz 20                                         // 000000038568: BFA50014 <pk_min_num_bf16+0xbc>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003856C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000038574: 3402009F
	s_wait_kmcnt 0x0                                           // 000000038578: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003857C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000038580: D6520002 00090500
	s_clause 0x1                                               // 000000038588: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 00000003858C: EE050002 00010001 00000C00
	global_load_b64 v[4:5], v[2:3], off                        // 000000038598: EE05407C 00000004 00000002
	s_wait_loadcnt 0x0                                         // 0000000385A4: BFC00000
	v_pk_min_num_bf16 v1, v4, v5                               // 0000000385A8: CC2B4001 18020B04
	global_store_b32 v0, v1, s[0:1] scale_offset               // 0000000385B0: EE068000 00810000 00000000
	s_endpgm                                                   // 0000000385BC: BFB00000
	s_nop 0                                                    // 0000000385C0: BF800000
	s_nop 0                                                    // 0000000385C4: BF800000
	s_nop 0                                                    // 0000000385C8: BF800000
	s_nop 0                                                    // 0000000385CC: BF800000
	s_nop 0                                                    // 0000000385D0: BF800000
	s_nop 0                                                    // 0000000385D4: BF800000
	s_nop 0                                                    // 0000000385D8: BF800000
	s_nop 0                                                    // 0000000385DC: BF800000
	s_nop 0                                                    // 0000000385E0: BF800000
	s_nop 0                                                    // 0000000385E4: BF800000
	s_nop 0                                                    // 0000000385E8: BF800000
	s_nop 0                                                    // 0000000385EC: BF800000
	s_nop 0                                                    // 0000000385F0: BF800000
	s_nop 0                                                    // 0000000385F4: BF800000
	s_nop 0                                                    // 0000000385F8: BF800000
	s_nop 0                                                    // 0000000385FC: BF800000

0000000000038600 <pk_max_num_bf16>:
	s_clause 0x1                                               // 000000038600: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000038604: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003860C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000038614: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003861C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000038620: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000038624: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000038628: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003862C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000038630: 81050405
	s_wait_kmcnt 0x0                                           // 000000038634: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000038638: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000038640: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000038644: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000038648: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003864C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000038650: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000038658: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003865C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000038660: D4C4007E 00020203
	s_cbranch_execz 20                                         // 000000038668: BFA50014 <pk_max_num_bf16+0xbc>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003866C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000038674: 3402009F
	s_wait_kmcnt 0x0                                           // 000000038678: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003867C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000038680: D6520002 00090500
	s_clause 0x1                                               // 000000038688: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 00000003868C: EE050002 00010001 00000C00
	global_load_b64 v[4:5], v[2:3], off                        // 000000038698: EE05407C 00000004 00000002
	s_wait_loadcnt 0x0                                         // 0000000386A4: BFC00000
	v_pk_max_num_bf16 v1, v4, v5                               // 0000000386A8: CC2C4001 18020B04
	global_store_b32 v0, v1, s[0:1] scale_offset               // 0000000386B0: EE068000 00810000 00000000
	s_endpgm                                                   // 0000000386BC: BFB00000
	s_nop 0                                                    // 0000000386C0: BF800000
	s_nop 0                                                    // 0000000386C4: BF800000
	s_nop 0                                                    // 0000000386C8: BF800000
	s_nop 0                                                    // 0000000386CC: BF800000
	s_nop 0                                                    // 0000000386D0: BF800000
	s_nop 0                                                    // 0000000386D4: BF800000
	s_nop 0                                                    // 0000000386D8: BF800000
	s_nop 0                                                    // 0000000386DC: BF800000
	s_nop 0                                                    // 0000000386E0: BF800000
	s_nop 0                                                    // 0000000386E4: BF800000
	s_nop 0                                                    // 0000000386E8: BF800000
	s_nop 0                                                    // 0000000386EC: BF800000
	s_nop 0                                                    // 0000000386F0: BF800000
	s_nop 0                                                    // 0000000386F4: BF800000
	s_nop 0                                                    // 0000000386F8: BF800000
	s_nop 0                                                    // 0000000386FC: BF800000

0000000000038700 <pk_minimum_f16>:
	s_clause 0x1                                               // 000000038700: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000038704: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003870C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000038714: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003871C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000038720: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000038724: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000038728: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003872C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000038730: 81050405
	s_wait_kmcnt 0x0                                           // 000000038734: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000038738: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000038740: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000038744: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000038748: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003874C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000038750: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000038758: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003875C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000038760: D4C4007E 00020203
	s_cbranch_execz 20                                         // 000000038768: BFA50014 <pk_minimum_f16+0xbc>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003876C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000038774: 3402009F
	s_wait_kmcnt 0x0                                           // 000000038778: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003877C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000038780: D6520002 00090500
	s_clause 0x1                                               // 000000038788: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 00000003878C: EE050002 00010001 00000C00
	global_load_b64 v[4:5], v[2:3], off                        // 000000038798: EE05407C 00000004 00000002
	s_wait_loadcnt 0x0                                         // 0000000387A4: BFC00000
	v_pk_minimum_f16 v1, v4, v5                                // 0000000387A8: CC1D4001 18020B04
	global_store_b32 v0, v1, s[0:1] scale_offset               // 0000000387B0: EE068000 00810000 00000000
	s_endpgm                                                   // 0000000387BC: BFB00000
	s_nop 0                                                    // 0000000387C0: BF800000
	s_nop 0                                                    // 0000000387C4: BF800000
	s_nop 0                                                    // 0000000387C8: BF800000
	s_nop 0                                                    // 0000000387CC: BF800000
	s_nop 0                                                    // 0000000387D0: BF800000
	s_nop 0                                                    // 0000000387D4: BF800000
	s_nop 0                                                    // 0000000387D8: BF800000
	s_nop 0                                                    // 0000000387DC: BF800000
	s_nop 0                                                    // 0000000387E0: BF800000
	s_nop 0                                                    // 0000000387E4: BF800000
	s_nop 0                                                    // 0000000387E8: BF800000
	s_nop 0                                                    // 0000000387EC: BF800000
	s_nop 0                                                    // 0000000387F0: BF800000
	s_nop 0                                                    // 0000000387F4: BF800000
	s_nop 0                                                    // 0000000387F8: BF800000
	s_nop 0                                                    // 0000000387FC: BF800000

0000000000038800 <pk_maximum_f16>:
	s_clause 0x1                                               // 000000038800: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000038804: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003880C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000038814: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003881C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000038820: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000038824: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000038828: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003882C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000038830: 81050405
	s_wait_kmcnt 0x0                                           // 000000038834: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000038838: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000038840: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000038844: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000038848: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003884C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000038850: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000038858: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003885C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000038860: D4C4007E 00020203
	s_cbranch_execz 20                                         // 000000038868: BFA50014 <pk_maximum_f16+0xbc>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003886C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000038874: 3402009F
	s_wait_kmcnt 0x0                                           // 000000038878: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003887C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000038880: D6520002 00090500
	s_clause 0x1                                               // 000000038888: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 00000003888C: EE050002 00010001 00000C00
	global_load_b64 v[4:5], v[2:3], off                        // 000000038898: EE05407C 00000004 00000002
	s_wait_loadcnt 0x0                                         // 0000000388A4: BFC00000
	v_pk_maximum_f16 v1, v4, v5                                // 0000000388A8: CC1E4001 18020B04
	global_store_b32 v0, v1, s[0:1] scale_offset               // 0000000388B0: EE068000 00810000 00000000
	s_endpgm                                                   // 0000000388BC: BFB00000
	s_nop 0                                                    // 0000000388C0: BF800000
	s_nop 0                                                    // 0000000388C4: BF800000
	s_nop 0                                                    // 0000000388C8: BF800000
	s_nop 0                                                    // 0000000388CC: BF800000
	s_nop 0                                                    // 0000000388D0: BF800000
	s_nop 0                                                    // 0000000388D4: BF800000
	s_nop 0                                                    // 0000000388D8: BF800000
	s_nop 0                                                    // 0000000388DC: BF800000
	s_nop 0                                                    // 0000000388E0: BF800000
	s_nop 0                                                    // 0000000388E4: BF800000
	s_nop 0                                                    // 0000000388E8: BF800000
	s_nop 0                                                    // 0000000388EC: BF800000
	s_nop 0                                                    // 0000000388F0: BF800000
	s_nop 0                                                    // 0000000388F4: BF800000
	s_nop 0                                                    // 0000000388F8: BF800000
	s_nop 0                                                    // 0000000388FC: BF800000

0000000000038900 <pk_min3_num_f16>:
	s_clause 0x1                                               // 000000038900: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000038904: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003890C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000038914: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003891C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000038920: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000038924: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000038928: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003892C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000038930: 81050405
	s_wait_kmcnt 0x0                                           // 000000038934: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000038938: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000038940: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000038944: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000038948: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003894C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000038950: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000038958: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003895C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000038960: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000038968: BFA50010 <pk_min3_num_f16+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003896C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000038974: 3402009F
	s_wait_kmcnt 0x0                                           // 000000038978: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003897C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000038980: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000038988: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000038994: BFC00000
	v_pk_min3_num_f16 v5, v2, v3, v4                           // 000000038998: CC384005 1C120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000389A0: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000389AC: BFB00000
	s_nop 0                                                    // 0000000389B0: BF800000
	s_nop 0                                                    // 0000000389B4: BF800000
	s_nop 0                                                    // 0000000389B8: BF800000
	s_nop 0                                                    // 0000000389BC: BF800000
	s_nop 0                                                    // 0000000389C0: BF800000
	s_nop 0                                                    // 0000000389C4: BF800000
	s_nop 0                                                    // 0000000389C8: BF800000
	s_nop 0                                                    // 0000000389CC: BF800000
	s_nop 0                                                    // 0000000389D0: BF800000
	s_nop 0                                                    // 0000000389D4: BF800000
	s_nop 0                                                    // 0000000389D8: BF800000
	s_nop 0                                                    // 0000000389DC: BF800000
	s_nop 0                                                    // 0000000389E0: BF800000
	s_nop 0                                                    // 0000000389E4: BF800000
	s_nop 0                                                    // 0000000389E8: BF800000
	s_nop 0                                                    // 0000000389EC: BF800000
	s_nop 0                                                    // 0000000389F0: BF800000
	s_nop 0                                                    // 0000000389F4: BF800000
	s_nop 0                                                    // 0000000389F8: BF800000
	s_nop 0                                                    // 0000000389FC: BF800000

0000000000038a00 <pk_max3_num_f16>:
	s_clause 0x1                                               // 000000038A00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000038A04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000038A0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000038A14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000038A1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000038A20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000038A24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000038A28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000038A2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000038A30: 81050405
	s_wait_kmcnt 0x0                                           // 000000038A34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000038A38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000038A40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000038A44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000038A48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000038A4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000038A50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000038A58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000038A5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000038A60: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000038A68: BFA50010 <pk_max3_num_f16+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000038A6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000038A74: 3402009F
	s_wait_kmcnt 0x0                                           // 000000038A78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000038A7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000038A80: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000038A88: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000038A94: BFC00000
	v_pk_max3_num_f16 v5, v2, v3, v4                           // 000000038A98: CC394005 1C120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 000000038AA0: EE068000 02810000 00000000
	s_endpgm                                                   // 000000038AAC: BFB00000
	s_nop 0                                                    // 000000038AB0: BF800000
	s_nop 0                                                    // 000000038AB4: BF800000
	s_nop 0                                                    // 000000038AB8: BF800000
	s_nop 0                                                    // 000000038ABC: BF800000
	s_nop 0                                                    // 000000038AC0: BF800000
	s_nop 0                                                    // 000000038AC4: BF800000
	s_nop 0                                                    // 000000038AC8: BF800000
	s_nop 0                                                    // 000000038ACC: BF800000
	s_nop 0                                                    // 000000038AD0: BF800000
	s_nop 0                                                    // 000000038AD4: BF800000
	s_nop 0                                                    // 000000038AD8: BF800000
	s_nop 0                                                    // 000000038ADC: BF800000
	s_nop 0                                                    // 000000038AE0: BF800000
	s_nop 0                                                    // 000000038AE4: BF800000
	s_nop 0                                                    // 000000038AE8: BF800000
	s_nop 0                                                    // 000000038AEC: BF800000
	s_nop 0                                                    // 000000038AF0: BF800000
	s_nop 0                                                    // 000000038AF4: BF800000
	s_nop 0                                                    // 000000038AF8: BF800000
	s_nop 0                                                    // 000000038AFC: BF800000

0000000000038b00 <pk_add_max_i16>:
	s_clause 0x1                                               // 000000038B00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000038B04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000038B0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000038B14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000038B1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000038B20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000038B24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000038B28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000038B2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000038B30: 81050405
	s_wait_kmcnt 0x0                                           // 000000038B34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000038B38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000038B40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000038B44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000038B48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000038B4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000038B50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000038B58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000038B5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000038B60: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000038B68: BFA50010 <pk_add_max_i16+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000038B6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000038B74: 3402009F
	s_wait_kmcnt 0x0                                           // 000000038B78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000038B7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000038B80: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000038B88: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000038B94: BFC00000
	v_pk_add_max_i16 v5, v2, v3, v4                            // 000000038B98: CC144005 1C120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 000000038BA0: EE068000 02810000 00000000
	s_endpgm                                                   // 000000038BAC: BFB00000
	s_nop 0                                                    // 000000038BB0: BF800000
	s_nop 0                                                    // 000000038BB4: BF800000
	s_nop 0                                                    // 000000038BB8: BF800000
	s_nop 0                                                    // 000000038BBC: BF800000
	s_nop 0                                                    // 000000038BC0: BF800000
	s_nop 0                                                    // 000000038BC4: BF800000
	s_nop 0                                                    // 000000038BC8: BF800000
	s_nop 0                                                    // 000000038BCC: BF800000
	s_nop 0                                                    // 000000038BD0: BF800000
	s_nop 0                                                    // 000000038BD4: BF800000
	s_nop 0                                                    // 000000038BD8: BF800000
	s_nop 0                                                    // 000000038BDC: BF800000
	s_nop 0                                                    // 000000038BE0: BF800000
	s_nop 0                                                    // 000000038BE4: BF800000
	s_nop 0                                                    // 000000038BE8: BF800000
	s_nop 0                                                    // 000000038BEC: BF800000
	s_nop 0                                                    // 000000038BF0: BF800000
	s_nop 0                                                    // 000000038BF4: BF800000
	s_nop 0                                                    // 000000038BF8: BF800000
	s_nop 0                                                    // 000000038BFC: BF800000

0000000000038c00 <pk_add_max_u16>:
	s_clause 0x1                                               // 000000038C00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000038C04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000038C0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000038C14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000038C1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000038C20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000038C24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000038C28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000038C2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000038C30: 81050405
	s_wait_kmcnt 0x0                                           // 000000038C34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000038C38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000038C40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000038C44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000038C48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000038C4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000038C50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000038C58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000038C5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000038C60: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000038C68: BFA50010 <pk_add_max_u16+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000038C6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000038C74: 3402009F
	s_wait_kmcnt 0x0                                           // 000000038C78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000038C7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000038C80: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000038C88: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000038C94: BFC00000
	v_pk_add_max_u16 v5, v2, v3, v4                            // 000000038C98: CC154005 1C120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 000000038CA0: EE068000 02810000 00000000
	s_endpgm                                                   // 000000038CAC: BFB00000
	s_nop 0                                                    // 000000038CB0: BF800000
	s_nop 0                                                    // 000000038CB4: BF800000
	s_nop 0                                                    // 000000038CB8: BF800000
	s_nop 0                                                    // 000000038CBC: BF800000
	s_nop 0                                                    // 000000038CC0: BF800000
	s_nop 0                                                    // 000000038CC4: BF800000
	s_nop 0                                                    // 000000038CC8: BF800000
	s_nop 0                                                    // 000000038CCC: BF800000
	s_nop 0                                                    // 000000038CD0: BF800000
	s_nop 0                                                    // 000000038CD4: BF800000
	s_nop 0                                                    // 000000038CD8: BF800000
	s_nop 0                                                    // 000000038CDC: BF800000
	s_nop 0                                                    // 000000038CE0: BF800000
	s_nop 0                                                    // 000000038CE4: BF800000
	s_nop 0                                                    // 000000038CE8: BF800000
	s_nop 0                                                    // 000000038CEC: BF800000
	s_nop 0                                                    // 000000038CF0: BF800000
	s_nop 0                                                    // 000000038CF4: BF800000
	s_nop 0                                                    // 000000038CF8: BF800000
	s_nop 0                                                    // 000000038CFC: BF800000

0000000000038d00 <pk_add_min_i16>:
	s_clause 0x1                                               // 000000038D00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000038D04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000038D0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000038D14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000038D1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000038D20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000038D24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000038D28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000038D2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000038D30: 81050405
	s_wait_kmcnt 0x0                                           // 000000038D34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000038D38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000038D40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000038D44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000038D48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000038D4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000038D50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000038D58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000038D5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000038D60: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000038D68: BFA50010 <pk_add_min_i16+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000038D6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000038D74: 3402009F
	s_wait_kmcnt 0x0                                           // 000000038D78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000038D7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000038D80: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000038D88: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000038D94: BFC00000
	v_pk_add_min_i16 v5, v2, v3, v4                            // 000000038D98: CC2D4005 1C120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 000000038DA0: EE068000 02810000 00000000
	s_endpgm                                                   // 000000038DAC: BFB00000
	s_nop 0                                                    // 000000038DB0: BF800000
	s_nop 0                                                    // 000000038DB4: BF800000
	s_nop 0                                                    // 000000038DB8: BF800000
	s_nop 0                                                    // 000000038DBC: BF800000
	s_nop 0                                                    // 000000038DC0: BF800000
	s_nop 0                                                    // 000000038DC4: BF800000
	s_nop 0                                                    // 000000038DC8: BF800000
	s_nop 0                                                    // 000000038DCC: BF800000
	s_nop 0                                                    // 000000038DD0: BF800000
	s_nop 0                                                    // 000000038DD4: BF800000
	s_nop 0                                                    // 000000038DD8: BF800000
	s_nop 0                                                    // 000000038DDC: BF800000
	s_nop 0                                                    // 000000038DE0: BF800000
	s_nop 0                                                    // 000000038DE4: BF800000
	s_nop 0                                                    // 000000038DE8: BF800000
	s_nop 0                                                    // 000000038DEC: BF800000
	s_nop 0                                                    // 000000038DF0: BF800000
	s_nop 0                                                    // 000000038DF4: BF800000
	s_nop 0                                                    // 000000038DF8: BF800000
	s_nop 0                                                    // 000000038DFC: BF800000

0000000000038e00 <pk_add_min_u16>:
	s_clause 0x1                                               // 000000038E00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000038E04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000038E0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000038E14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000038E1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000038E20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000038E24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000038E28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000038E2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000038E30: 81050405
	s_wait_kmcnt 0x0                                           // 000000038E34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000038E38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000038E40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000038E44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000038E48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000038E4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000038E50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000038E58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000038E5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000038E60: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000038E68: BFA50010 <pk_add_min_u16+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000038E6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000038E74: 3402009F
	s_wait_kmcnt 0x0                                           // 000000038E78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000038E7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000038E80: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000038E88: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000038E94: BFC00000
	v_pk_add_min_u16 v5, v2, v3, v4                            // 000000038E98: CC2E4005 1C120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 000000038EA0: EE068000 02810000 00000000
	s_endpgm                                                   // 000000038EAC: BFB00000
	s_nop 0                                                    // 000000038EB0: BF800000
	s_nop 0                                                    // 000000038EB4: BF800000
	s_nop 0                                                    // 000000038EB8: BF800000
	s_nop 0                                                    // 000000038EBC: BF800000
	s_nop 0                                                    // 000000038EC0: BF800000
	s_nop 0                                                    // 000000038EC4: BF800000
	s_nop 0                                                    // 000000038EC8: BF800000
	s_nop 0                                                    // 000000038ECC: BF800000
	s_nop 0                                                    // 000000038ED0: BF800000
	s_nop 0                                                    // 000000038ED4: BF800000
	s_nop 0                                                    // 000000038ED8: BF800000
	s_nop 0                                                    // 000000038EDC: BF800000
	s_nop 0                                                    // 000000038EE0: BF800000
	s_nop 0                                                    // 000000038EE4: BF800000
	s_nop 0                                                    // 000000038EE8: BF800000
	s_nop 0                                                    // 000000038EEC: BF800000
	s_nop 0                                                    // 000000038EF0: BF800000
	s_nop 0                                                    // 000000038EF4: BF800000
	s_nop 0                                                    // 000000038EF8: BF800000
	s_nop 0                                                    // 000000038EFC: BF800000

0000000000038f00 <add_max_i32_clamp>:
	s_clause 0x1                                               // 000000038F00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000038F04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000038F0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000038F14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000038F1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000038F20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000038F24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000038F28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000038F2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000038F30: 81050405
	s_wait_kmcnt 0x0                                           // 000000038F34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000038F38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000038F40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000038F44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000038F48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000038F4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000038F50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000038F58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000038F5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000038F60: D4C4007E 00020203
	s_cbranch_execz 20                                         // 000000038F68: BFA50014 <add_max_i32_clamp+0xbc>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000038F6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000038F74: 3402009F
	s_wait_kmcnt 0x0                                           // 000000038F78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000038F7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000038F80: D6520002 00090500
	global_load_b96 v[6:8], v[2:3], off                        // 000000038F88: EE05807C 00000006 00000002
	s_wait_loadcnt 0x0                                         // 000000038F94: BFC00000
	v_mov_b32_e32 v2, v6                                       // 000000038F98: 7E040306
	v_mov_b32_e32 v3, v7                                       // 000000038F9C: 7E060307
	v_mov_b32_e32 v4, v8                                       // 000000038FA0: 7E080308
	.long 0xd65e8005                                           // 000000038FA4: D65E8005
	v_add_f64_e32 v[9:10], v[2:3], v[3:4]                      // 000000038FA8: 04120702
	v_mov_b32_e32 v1, v5                                       // 000000038FAC: 7E020305
	global_store_b32 v0, v1, s[0:1] scale_offset               // 000000038FB0: EE068000 00810000 00000000
	s_endpgm                                                   // 000000038FBC: BFB00000
	s_nop 0                                                    // 000000038FC0: BF800000
	s_nop 0                                                    // 000000038FC4: BF800000
	s_nop 0                                                    // 000000038FC8: BF800000
	s_nop 0                                                    // 000000038FCC: BF800000
	s_nop 0                                                    // 000000038FD0: BF800000
	s_nop 0                                                    // 000000038FD4: BF800000
	s_nop 0                                                    // 000000038FD8: BF800000
	s_nop 0                                                    // 000000038FDC: BF800000
	s_nop 0                                                    // 000000038FE0: BF800000
	s_nop 0                                                    // 000000038FE4: BF800000
	s_nop 0                                                    // 000000038FE8: BF800000
	s_nop 0                                                    // 000000038FEC: BF800000
	s_nop 0                                                    // 000000038FF0: BF800000
	s_nop 0                                                    // 000000038FF4: BF800000
	s_nop 0                                                    // 000000038FF8: BF800000
	s_nop 0                                                    // 000000038FFC: BF800000

0000000000039000 <add_min_i32_clamp>:
	s_clause 0x1                                               // 000000039000: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000039004: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003900C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000039014: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003901C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000039020: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000039024: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000039028: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003902C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000039030: 81050405
	s_wait_kmcnt 0x0                                           // 000000039034: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000039038: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000039040: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000039044: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000039048: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003904C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000039050: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000039058: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003905C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000039060: D4C4007E 00020203
	s_cbranch_execz 20                                         // 000000039068: BFA50014 <add_min_i32_clamp+0xbc>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003906C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000039074: 3402009F
	s_wait_kmcnt 0x0                                           // 000000039078: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003907C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000039080: D6520002 00090500
	global_load_b96 v[6:8], v[2:3], off                        // 000000039088: EE05807C 00000006 00000002
	s_wait_loadcnt 0x0                                         // 000000039094: BFC00000
	v_mov_b32_e32 v2, v6                                       // 000000039098: 7E040306
	v_mov_b32_e32 v3, v7                                       // 00000003909C: 7E060307
	v_mov_b32_e32 v4, v8                                       // 0000000390A0: 7E080308
	.long 0xd6608005                                           // 0000000390A4: D6608005
	v_add_f64_e32 v[9:10], v[2:3], v[3:4]                      // 0000000390A8: 04120702
	v_mov_b32_e32 v1, v5                                       // 0000000390AC: 7E020305
	global_store_b32 v0, v1, s[0:1] scale_offset               // 0000000390B0: EE068000 00810000 00000000
	s_endpgm                                                   // 0000000390BC: BFB00000
	s_nop 0                                                    // 0000000390C0: BF800000
	s_nop 0                                                    // 0000000390C4: BF800000
	s_nop 0                                                    // 0000000390C8: BF800000
	s_nop 0                                                    // 0000000390CC: BF800000
	s_nop 0                                                    // 0000000390D0: BF800000
	s_nop 0                                                    // 0000000390D4: BF800000
	s_nop 0                                                    // 0000000390D8: BF800000
	s_nop 0                                                    // 0000000390DC: BF800000
	s_nop 0                                                    // 0000000390E0: BF800000
	s_nop 0                                                    // 0000000390E4: BF800000
	s_nop 0                                                    // 0000000390E8: BF800000
	s_nop 0                                                    // 0000000390EC: BF800000
	s_nop 0                                                    // 0000000390F0: BF800000
	s_nop 0                                                    // 0000000390F4: BF800000
	s_nop 0                                                    // 0000000390F8: BF800000
	s_nop 0                                                    // 0000000390FC: BF800000

0000000000039100 <add_min_u32_clamp>:
	s_clause 0x1                                               // 000000039100: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000039104: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003910C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000039114: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003911C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000039120: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000039124: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000039128: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003912C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000039130: 81050405
	s_wait_kmcnt 0x0                                           // 000000039134: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000039138: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000039140: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000039144: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000039148: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003914C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000039150: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000039158: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003915C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000039160: D4C4007E 00020203
	s_cbranch_execz 20                                         // 000000039168: BFA50014 <add_min_u32_clamp+0xbc>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003916C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000039174: 3402009F
	s_wait_kmcnt 0x0                                           // 000000039178: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003917C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000039180: D6520002 00090500
	global_load_b96 v[6:8], v[2:3], off                        // 000000039188: EE05807C 00000006 00000002
	s_wait_loadcnt 0x0                                         // 000000039194: BFC00000
	v_mov_b32_e32 v2, v6                                       // 000000039198: 7E040306
	v_mov_b32_e32 v3, v7                                       // 00000003919C: 7E060307
	v_mov_b32_e32 v4, v8                                       // 0000000391A0: 7E080308
	.long 0xd6618005                                           // 0000000391A4: D6618005
	v_add_f64_e32 v[9:10], v[2:3], v[3:4]                      // 0000000391A8: 04120702
	v_mov_b32_e32 v1, v5                                       // 0000000391AC: 7E020305
	global_store_b32 v0, v1, s[0:1] scale_offset               // 0000000391B0: EE068000 00810000 00000000
	s_endpgm                                                   // 0000000391BC: BFB00000
	s_nop 0                                                    // 0000000391C0: BF800000
	s_nop 0                                                    // 0000000391C4: BF800000
	s_nop 0                                                    // 0000000391C8: BF800000
	s_nop 0                                                    // 0000000391CC: BF800000
	s_nop 0                                                    // 0000000391D0: BF800000
	s_nop 0                                                    // 0000000391D4: BF800000
	s_nop 0                                                    // 0000000391D8: BF800000
	s_nop 0                                                    // 0000000391DC: BF800000
	s_nop 0                                                    // 0000000391E0: BF800000
	s_nop 0                                                    // 0000000391E4: BF800000
	s_nop 0                                                    // 0000000391E8: BF800000
	s_nop 0                                                    // 0000000391EC: BF800000
	s_nop 0                                                    // 0000000391F0: BF800000
	s_nop 0                                                    // 0000000391F4: BF800000
	s_nop 0                                                    // 0000000391F8: BF800000
	s_nop 0                                                    // 0000000391FC: BF800000

0000000000039200 <pk_add_max_i16_clamp>:
	s_clause 0x1                                               // 000000039200: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000039204: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003920C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000039214: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003921C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000039220: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000039224: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000039228: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003922C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000039230: 81050405
	s_wait_kmcnt 0x0                                           // 000000039234: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000039238: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000039240: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000039244: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000039248: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003924C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000039250: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000039258: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003925C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000039260: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000039268: BFA50010 <pk_add_max_i16_clamp+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003926C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000039274: 3402009F
	s_wait_kmcnt 0x0                                           // 000000039278: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003927C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000039280: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000039288: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000039294: BFC00000
	v_pk_add_max_i16 v5, v2, v3, v4 clamp                      // 000000039298: CC14C005 1C120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000392A0: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000392AC: BFB00000
	s_nop 0                                                    // 0000000392B0: BF800000
	s_nop 0                                                    // 0000000392B4: BF800000
	s_nop 0                                                    // 0000000392B8: BF800000
	s_nop 0                                                    // 0000000392BC: BF800000
	s_nop 0                                                    // 0000000392C0: BF800000
	s_nop 0                                                    // 0000000392C4: BF800000
	s_nop 0                                                    // 0000000392C8: BF800000
	s_nop 0                                                    // 0000000392CC: BF800000
	s_nop 0                                                    // 0000000392D0: BF800000
	s_nop 0                                                    // 0000000392D4: BF800000
	s_nop 0                                                    // 0000000392D8: BF800000
	s_nop 0                                                    // 0000000392DC: BF800000
	s_nop 0                                                    // 0000000392E0: BF800000
	s_nop 0                                                    // 0000000392E4: BF800000
	s_nop 0                                                    // 0000000392E8: BF800000
	s_nop 0                                                    // 0000000392EC: BF800000
	s_nop 0                                                    // 0000000392F0: BF800000
	s_nop 0                                                    // 0000000392F4: BF800000
	s_nop 0                                                    // 0000000392F8: BF800000
	s_nop 0                                                    // 0000000392FC: BF800000

0000000000039300 <pk_add_min_i16_clamp>:
	s_clause 0x1                                               // 000000039300: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000039304: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003930C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000039314: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003931C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000039320: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000039324: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000039328: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003932C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000039330: 81050405
	s_wait_kmcnt 0x0                                           // 000000039334: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000039338: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000039340: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000039344: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000039348: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003934C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000039350: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000039358: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003935C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000039360: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000039368: BFA50010 <pk_add_min_i16_clamp+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003936C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000039374: 3402009F
	s_wait_kmcnt 0x0                                           // 000000039378: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003937C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000039380: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000039388: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000039394: BFC00000
	v_pk_add_min_i16 v5, v2, v3, v4 clamp                      // 000000039398: CC2DC005 1C120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000393A0: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000393AC: BFB00000
	s_nop 0                                                    // 0000000393B0: BF800000
	s_nop 0                                                    // 0000000393B4: BF800000
	s_nop 0                                                    // 0000000393B8: BF800000
	s_nop 0                                                    // 0000000393BC: BF800000
	s_nop 0                                                    // 0000000393C0: BF800000
	s_nop 0                                                    // 0000000393C4: BF800000
	s_nop 0                                                    // 0000000393C8: BF800000
	s_nop 0                                                    // 0000000393CC: BF800000
	s_nop 0                                                    // 0000000393D0: BF800000
	s_nop 0                                                    // 0000000393D4: BF800000
	s_nop 0                                                    // 0000000393D8: BF800000
	s_nop 0                                                    // 0000000393DC: BF800000
	s_nop 0                                                    // 0000000393E0: BF800000
	s_nop 0                                                    // 0000000393E4: BF800000
	s_nop 0                                                    // 0000000393E8: BF800000
	s_nop 0                                                    // 0000000393EC: BF800000
	s_nop 0                                                    // 0000000393F0: BF800000
	s_nop 0                                                    // 0000000393F4: BF800000
	s_nop 0                                                    // 0000000393F8: BF800000
	s_nop 0                                                    // 0000000393FC: BF800000

0000000000039400 <pk_add_min_u16_clamp>:
	s_clause 0x1                                               // 000000039400: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000039404: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003940C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000039414: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003941C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000039420: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000039424: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000039428: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003942C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000039430: 81050405
	s_wait_kmcnt 0x0                                           // 000000039434: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000039438: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000039440: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000039444: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000039448: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003944C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000039450: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000039458: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003945C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000039460: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000039468: BFA50010 <pk_add_min_u16_clamp+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003946C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000039474: 3402009F
	s_wait_kmcnt 0x0                                           // 000000039478: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003947C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000039480: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000039488: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000039494: BFC00000
	v_pk_add_min_u16 v5, v2, v3, v4 clamp                      // 000000039498: CC2EC005 1C120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000394A0: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000394AC: BFB00000
	s_nop 0                                                    // 0000000394B0: BF800000
	s_nop 0                                                    // 0000000394B4: BF800000
	s_nop 0                                                    // 0000000394B8: BF800000
	s_nop 0                                                    // 0000000394BC: BF800000
	s_nop 0                                                    // 0000000394C0: BF800000
	s_nop 0                                                    // 0000000394C4: BF800000
	s_nop 0                                                    // 0000000394C8: BF800000
	s_nop 0                                                    // 0000000394CC: BF800000
	s_nop 0                                                    // 0000000394D0: BF800000
	s_nop 0                                                    // 0000000394D4: BF800000
	s_nop 0                                                    // 0000000394D8: BF800000
	s_nop 0                                                    // 0000000394DC: BF800000
	s_nop 0                                                    // 0000000394E0: BF800000
	s_nop 0                                                    // 0000000394E4: BF800000
	s_nop 0                                                    // 0000000394E8: BF800000
	s_nop 0                                                    // 0000000394EC: BF800000
	s_nop 0                                                    // 0000000394F0: BF800000
	s_nop 0                                                    // 0000000394F4: BF800000
	s_nop 0                                                    // 0000000394F8: BF800000
	s_nop 0                                                    // 0000000394FC: BF800000

0000000000039500 <pk_max3_i16_clamp>:
	s_clause 0x1                                               // 000000039500: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000039504: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003950C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000039514: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003951C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000039520: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000039524: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000039528: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003952C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000039530: 81050405
	s_wait_kmcnt 0x0                                           // 000000039534: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000039538: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000039540: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000039544: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000039548: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003954C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000039550: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000039558: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003955C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000039560: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000039568: BFA50010 <pk_max3_i16_clamp+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003956C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000039574: 3402009F
	s_wait_kmcnt 0x0                                           // 000000039578: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003957C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000039580: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000039588: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000039594: BFC00000
	v_pk_max3_i16 v5, v2, v3, v4 clamp                         // 000000039598: CC2FC005 1C120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000395A0: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000395AC: BFB00000
	s_nop 0                                                    // 0000000395B0: BF800000
	s_nop 0                                                    // 0000000395B4: BF800000
	s_nop 0                                                    // 0000000395B8: BF800000
	s_nop 0                                                    // 0000000395BC: BF800000
	s_nop 0                                                    // 0000000395C0: BF800000
	s_nop 0                                                    // 0000000395C4: BF800000
	s_nop 0                                                    // 0000000395C8: BF800000
	s_nop 0                                                    // 0000000395CC: BF800000
	s_nop 0                                                    // 0000000395D0: BF800000
	s_nop 0                                                    // 0000000395D4: BF800000
	s_nop 0                                                    // 0000000395D8: BF800000
	s_nop 0                                                    // 0000000395DC: BF800000
	s_nop 0                                                    // 0000000395E0: BF800000
	s_nop 0                                                    // 0000000395E4: BF800000
	s_nop 0                                                    // 0000000395E8: BF800000
	s_nop 0                                                    // 0000000395EC: BF800000
	s_nop 0                                                    // 0000000395F0: BF800000
	s_nop 0                                                    // 0000000395F4: BF800000
	s_nop 0                                                    // 0000000395F8: BF800000
	s_nop 0                                                    // 0000000395FC: BF800000

0000000000039600 <pk_min3_i16_clamp>:
	s_clause 0x1                                               // 000000039600: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000039604: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003960C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000039614: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003961C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000039620: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000039624: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000039628: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003962C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000039630: 81050405
	s_wait_kmcnt 0x0                                           // 000000039634: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000039638: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000039640: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000039644: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000039648: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003964C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000039650: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000039658: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003965C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000039660: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000039668: BFA50010 <pk_min3_i16_clamp+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003966C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000039674: 3402009F
	s_wait_kmcnt 0x0                                           // 000000039678: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003967C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000039680: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000039688: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000039694: BFC00000
	v_pk_min3_i16 v5, v2, v3, v4 clamp                         // 000000039698: CC31C005 1C120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000396A0: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000396AC: BFB00000
	s_nop 0                                                    // 0000000396B0: BF800000
	s_nop 0                                                    // 0000000396B4: BF800000
	s_nop 0                                                    // 0000000396B8: BF800000
	s_nop 0                                                    // 0000000396BC: BF800000
	s_nop 0                                                    // 0000000396C0: BF800000
	s_nop 0                                                    // 0000000396C4: BF800000
	s_nop 0                                                    // 0000000396C8: BF800000
	s_nop 0                                                    // 0000000396CC: BF800000
	s_nop 0                                                    // 0000000396D0: BF800000
	s_nop 0                                                    // 0000000396D4: BF800000
	s_nop 0                                                    // 0000000396D8: BF800000
	s_nop 0                                                    // 0000000396DC: BF800000
	s_nop 0                                                    // 0000000396E0: BF800000
	s_nop 0                                                    // 0000000396E4: BF800000
	s_nop 0                                                    // 0000000396E8: BF800000
	s_nop 0                                                    // 0000000396EC: BF800000
	s_nop 0                                                    // 0000000396F0: BF800000
	s_nop 0                                                    // 0000000396F4: BF800000
	s_nop 0                                                    // 0000000396F8: BF800000
	s_nop 0                                                    // 0000000396FC: BF800000

0000000000039700 <pk_min3_u16_clamp>:
	s_clause 0x1                                               // 000000039700: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000039704: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003970C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000039714: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003971C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000039720: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000039724: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000039728: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003972C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000039730: 81050405
	s_wait_kmcnt 0x0                                           // 000000039734: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000039738: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000039740: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000039744: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000039748: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003974C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000039750: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000039758: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003975C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000039760: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000039768: BFA50010 <pk_min3_u16_clamp+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003976C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000039774: 3402009F
	s_wait_kmcnt 0x0                                           // 000000039778: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003977C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000039780: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000039788: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000039794: BFC00000
	v_pk_min3_u16 v5, v2, v3, v4 clamp                         // 000000039798: CC32C005 1C120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000397A0: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000397AC: BFB00000
	s_nop 0                                                    // 0000000397B0: BF800000
	s_nop 0                                                    // 0000000397B4: BF800000
	s_nop 0                                                    // 0000000397B8: BF800000
	s_nop 0                                                    // 0000000397BC: BF800000
	s_nop 0                                                    // 0000000397C0: BF800000
	s_nop 0                                                    // 0000000397C4: BF800000
	s_nop 0                                                    // 0000000397C8: BF800000
	s_nop 0                                                    // 0000000397CC: BF800000
	s_nop 0                                                    // 0000000397D0: BF800000
	s_nop 0                                                    // 0000000397D4: BF800000
	s_nop 0                                                    // 0000000397D8: BF800000
	s_nop 0                                                    // 0000000397DC: BF800000
	s_nop 0                                                    // 0000000397E0: BF800000
	s_nop 0                                                    // 0000000397E4: BF800000
	s_nop 0                                                    // 0000000397E8: BF800000
	s_nop 0                                                    // 0000000397EC: BF800000
	s_nop 0                                                    // 0000000397F0: BF800000
	s_nop 0                                                    // 0000000397F4: BF800000
	s_nop 0                                                    // 0000000397F8: BF800000
	s_nop 0                                                    // 0000000397FC: BF800000

0000000000039800 <pk_maximum3_f16_clamp>:
	s_clause 0x1                                               // 000000039800: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000039804: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003980C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000039814: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003981C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000039820: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000039824: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000039828: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003982C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000039830: 81050405
	s_wait_kmcnt 0x0                                           // 000000039834: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000039838: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000039840: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000039844: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000039848: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003984C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000039850: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000039858: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003985C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000039860: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000039868: BFA50010 <pk_maximum3_f16_clamp+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003986C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000039874: 3402009F
	s_wait_kmcnt 0x0                                           // 000000039878: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003987C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000039880: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000039888: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000039894: BFC00000
	v_pk_maximum3_f16 v5, v2, v3, v4 clamp                     // 000000039898: CC37C005 1C120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000398A0: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000398AC: BFB00000
	s_nop 0                                                    // 0000000398B0: BF800000
	s_nop 0                                                    // 0000000398B4: BF800000
	s_nop 0                                                    // 0000000398B8: BF800000
	s_nop 0                                                    // 0000000398BC: BF800000
	s_nop 0                                                    // 0000000398C0: BF800000
	s_nop 0                                                    // 0000000398C4: BF800000
	s_nop 0                                                    // 0000000398C8: BF800000
	s_nop 0                                                    // 0000000398CC: BF800000
	s_nop 0                                                    // 0000000398D0: BF800000
	s_nop 0                                                    // 0000000398D4: BF800000
	s_nop 0                                                    // 0000000398D8: BF800000
	s_nop 0                                                    // 0000000398DC: BF800000
	s_nop 0                                                    // 0000000398E0: BF800000
	s_nop 0                                                    // 0000000398E4: BF800000
	s_nop 0                                                    // 0000000398E8: BF800000
	s_nop 0                                                    // 0000000398EC: BF800000
	s_nop 0                                                    // 0000000398F0: BF800000
	s_nop 0                                                    // 0000000398F4: BF800000
	s_nop 0                                                    // 0000000398F8: BF800000
	s_nop 0                                                    // 0000000398FC: BF800000

0000000000039900 <pk_max3_i16>:
	s_clause 0x1                                               // 000000039900: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000039904: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003990C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000039914: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003991C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000039920: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000039924: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000039928: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003992C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000039930: 81050405
	s_wait_kmcnt 0x0                                           // 000000039934: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000039938: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000039940: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000039944: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000039948: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003994C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000039950: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000039958: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003995C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000039960: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000039968: BFA50010 <pk_max3_i16+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003996C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000039974: 3402009F
	s_wait_kmcnt 0x0                                           // 000000039978: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003997C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000039980: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000039988: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000039994: BFC00000
	v_pk_max3_i16 v5, v2, v3, v4                               // 000000039998: CC2F4005 1C120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 0000000399A0: EE068000 02810000 00000000
	s_endpgm                                                   // 0000000399AC: BFB00000
	s_nop 0                                                    // 0000000399B0: BF800000
	s_nop 0                                                    // 0000000399B4: BF800000
	s_nop 0                                                    // 0000000399B8: BF800000
	s_nop 0                                                    // 0000000399BC: BF800000
	s_nop 0                                                    // 0000000399C0: BF800000
	s_nop 0                                                    // 0000000399C4: BF800000
	s_nop 0                                                    // 0000000399C8: BF800000
	s_nop 0                                                    // 0000000399CC: BF800000
	s_nop 0                                                    // 0000000399D0: BF800000
	s_nop 0                                                    // 0000000399D4: BF800000
	s_nop 0                                                    // 0000000399D8: BF800000
	s_nop 0                                                    // 0000000399DC: BF800000
	s_nop 0                                                    // 0000000399E0: BF800000
	s_nop 0                                                    // 0000000399E4: BF800000
	s_nop 0                                                    // 0000000399E8: BF800000
	s_nop 0                                                    // 0000000399EC: BF800000
	s_nop 0                                                    // 0000000399F0: BF800000
	s_nop 0                                                    // 0000000399F4: BF800000
	s_nop 0                                                    // 0000000399F8: BF800000
	s_nop 0                                                    // 0000000399FC: BF800000

0000000000039a00 <pk_max3_u16>:
	s_clause 0x1                                               // 000000039A00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000039A04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000039A0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000039A14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000039A1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000039A20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000039A24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000039A28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000039A2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000039A30: 81050405
	s_wait_kmcnt 0x0                                           // 000000039A34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000039A38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000039A40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000039A44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000039A48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000039A4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000039A50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000039A58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000039A5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000039A60: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000039A68: BFA50010 <pk_max3_u16+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000039A6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000039A74: 3402009F
	s_wait_kmcnt 0x0                                           // 000000039A78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000039A7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000039A80: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000039A88: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000039A94: BFC00000
	v_pk_max3_u16 v5, v2, v3, v4                               // 000000039A98: CC304005 1C120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 000000039AA0: EE068000 02810000 00000000
	s_endpgm                                                   // 000000039AAC: BFB00000
	s_nop 0                                                    // 000000039AB0: BF800000
	s_nop 0                                                    // 000000039AB4: BF800000
	s_nop 0                                                    // 000000039AB8: BF800000
	s_nop 0                                                    // 000000039ABC: BF800000
	s_nop 0                                                    // 000000039AC0: BF800000
	s_nop 0                                                    // 000000039AC4: BF800000
	s_nop 0                                                    // 000000039AC8: BF800000
	s_nop 0                                                    // 000000039ACC: BF800000
	s_nop 0                                                    // 000000039AD0: BF800000
	s_nop 0                                                    // 000000039AD4: BF800000
	s_nop 0                                                    // 000000039AD8: BF800000
	s_nop 0                                                    // 000000039ADC: BF800000
	s_nop 0                                                    // 000000039AE0: BF800000
	s_nop 0                                                    // 000000039AE4: BF800000
	s_nop 0                                                    // 000000039AE8: BF800000
	s_nop 0                                                    // 000000039AEC: BF800000
	s_nop 0                                                    // 000000039AF0: BF800000
	s_nop 0                                                    // 000000039AF4: BF800000
	s_nop 0                                                    // 000000039AF8: BF800000
	s_nop 0                                                    // 000000039AFC: BF800000

0000000000039b00 <pk_min3_i16>:
	s_clause 0x1                                               // 000000039B00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000039B04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000039B0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000039B14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000039B1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000039B20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000039B24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000039B28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000039B2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000039B30: 81050405
	s_wait_kmcnt 0x0                                           // 000000039B34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000039B38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000039B40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000039B44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000039B48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000039B4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000039B50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000039B58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000039B5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000039B60: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000039B68: BFA50010 <pk_min3_i16+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000039B6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000039B74: 3402009F
	s_wait_kmcnt 0x0                                           // 000000039B78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000039B7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000039B80: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000039B88: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000039B94: BFC00000
	v_pk_min3_i16 v5, v2, v3, v4                               // 000000039B98: CC314005 1C120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 000000039BA0: EE068000 02810000 00000000
	s_endpgm                                                   // 000000039BAC: BFB00000
	s_nop 0                                                    // 000000039BB0: BF800000
	s_nop 0                                                    // 000000039BB4: BF800000
	s_nop 0                                                    // 000000039BB8: BF800000
	s_nop 0                                                    // 000000039BBC: BF800000
	s_nop 0                                                    // 000000039BC0: BF800000
	s_nop 0                                                    // 000000039BC4: BF800000
	s_nop 0                                                    // 000000039BC8: BF800000
	s_nop 0                                                    // 000000039BCC: BF800000
	s_nop 0                                                    // 000000039BD0: BF800000
	s_nop 0                                                    // 000000039BD4: BF800000
	s_nop 0                                                    // 000000039BD8: BF800000
	s_nop 0                                                    // 000000039BDC: BF800000
	s_nop 0                                                    // 000000039BE0: BF800000
	s_nop 0                                                    // 000000039BE4: BF800000
	s_nop 0                                                    // 000000039BE8: BF800000
	s_nop 0                                                    // 000000039BEC: BF800000
	s_nop 0                                                    // 000000039BF0: BF800000
	s_nop 0                                                    // 000000039BF4: BF800000
	s_nop 0                                                    // 000000039BF8: BF800000
	s_nop 0                                                    // 000000039BFC: BF800000

0000000000039c00 <pk_min3_u16>:
	s_clause 0x1                                               // 000000039C00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000039C04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000039C0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000039C14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000039C1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000039C20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000039C24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000039C28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000039C2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000039C30: 81050405
	s_wait_kmcnt 0x0                                           // 000000039C34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000039C38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000039C40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000039C44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000039C48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000039C4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000039C50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000039C58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000039C5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000039C60: D4C4007E 00020203
	s_cbranch_execz 16                                         // 000000039C68: BFA50010 <pk_min3_u16+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000039C6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000039C74: 3402009F
	s_wait_kmcnt 0x0                                           // 000000039C78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000039C7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000039C80: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 000000039C88: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 000000039C94: BFC00000
	v_pk_min3_u16 v5, v2, v3, v4                               // 000000039C98: CC324005 1C120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 000000039CA0: EE068000 02810000 00000000
	s_endpgm                                                   // 000000039CAC: BFB00000
	s_nop 0                                                    // 000000039CB0: BF800000
	s_nop 0                                                    // 000000039CB4: BF800000
	s_nop 0                                                    // 000000039CB8: BF800000
	s_nop 0                                                    // 000000039CBC: BF800000
	s_nop 0                                                    // 000000039CC0: BF800000
	s_nop 0                                                    // 000000039CC4: BF800000
	s_nop 0                                                    // 000000039CC8: BF800000
	s_nop 0                                                    // 000000039CCC: BF800000
	s_nop 0                                                    // 000000039CD0: BF800000
	s_nop 0                                                    // 000000039CD4: BF800000
	s_nop 0                                                    // 000000039CD8: BF800000
	s_nop 0                                                    // 000000039CDC: BF800000
	s_nop 0                                                    // 000000039CE0: BF800000
	s_nop 0                                                    // 000000039CE4: BF800000
	s_nop 0                                                    // 000000039CE8: BF800000
	s_nop 0                                                    // 000000039CEC: BF800000
	s_nop 0                                                    // 000000039CF0: BF800000
	s_nop 0                                                    // 000000039CF4: BF800000
	s_nop 0                                                    // 000000039CF8: BF800000
	s_nop 0                                                    // 000000039CFC: BF800000

0000000000039d00 <not_b16_true16>:
	s_clause 0x1                                               // 000000039D00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000039D04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000039D0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000039D14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000039D1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000039D20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000039D24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000039D28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000039D2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000039D30: 81050405
	s_wait_kmcnt 0x0                                           // 000000039D34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000039D38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000039D40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000039D44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000039D48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000039D4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000039D50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000039D58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000039D5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000039D60: D4C4007E 00020203
	s_cbranch_execz 18                                         // 000000039D68: BFA50012 <not_b16_true16+0xb4>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000039D6C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 000000039D74: BFC70000
	s_clause 0x1                                               // 000000039D78: BF850001
	global_load_b32 v1, v0, s[2:3] offset:12 scale_offset      // 000000039D7C: EE050002 00010001 00000C00
	global_load_b32 v4, v0, s[2:3] scale_offset                // 000000039D88: EE050002 00010004 00000000
	s_wait_loadcnt 0x0                                         // 000000039D94: BFC00000
	v_mov_b32_e32 v2, v1                                       // 000000039D98: 7E040301
	v_mov_b32_e32 v3, v4                                       // 000000039D9C: 7E060304
	.long 0x7f04d383                                           // 000000039DA0: 7F04D383
	v_mov_b32_e32 v1, v2                                       // 000000039DA4: 7E020302
	global_store_b32 v0, v1, s[0:1] scale_offset               // 000000039DA8: EE068000 00810000 00000000
	s_endpgm                                                   // 000000039DB4: BFB00000
	s_nop 0                                                    // 000000039DB8: BF800000
	s_nop 0                                                    // 000000039DBC: BF800000
	s_nop 0                                                    // 000000039DC0: BF800000
	s_nop 0                                                    // 000000039DC4: BF800000
	s_nop 0                                                    // 000000039DC8: BF800000
	s_nop 0                                                    // 000000039DCC: BF800000
	s_nop 0                                                    // 000000039DD0: BF800000
	s_nop 0                                                    // 000000039DD4: BF800000
	s_nop 0                                                    // 000000039DD8: BF800000
	s_nop 0                                                    // 000000039DDC: BF800000
	s_nop 0                                                    // 000000039DE0: BF800000
	s_nop 0                                                    // 000000039DE4: BF800000
	s_nop 0                                                    // 000000039DE8: BF800000
	s_nop 0                                                    // 000000039DEC: BF800000
	s_nop 0                                                    // 000000039DF0: BF800000
	s_nop 0                                                    // 000000039DF4: BF800000
	s_nop 0                                                    // 000000039DF8: BF800000
	s_nop 0                                                    // 000000039DFC: BF800000

0000000000039e00 <cvt_i32_i16_hi>:
	s_clause 0x1                                               // 000000039E00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000039E04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000039E0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000039E14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000039E1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000039E20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000039E24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000039E28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000039E2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000039E30: 81050405
	s_wait_kmcnt 0x0                                           // 000000039E34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000039E38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000039E40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000039E44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000039E48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000039E4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000039E50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000039E58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000039E5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000039E60: D4C4007E 00020203
	s_cbranch_execz 14                                         // 000000039E68: BFA5000E <cvt_i32_i16_hi+0xa4>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000039E6C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 000000039E74: BFC70000
	global_load_b32 v1, v0, s[2:3] scale_offset                // 000000039E78: EE050002 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000039E84: BFC00000
	v_mov_b32_e32 v3, v1                                       // 000000039E88: 7E060301
	v_cvt_i32_i16_e64 v2, v3                                   // 000000039E8C: D5EA0802 00000103
	v_mov_b32_e32 v1, v2                                       // 000000039E94: 7E020302
	global_store_b32 v0, v1, s[0:1] scale_offset               // 000000039E98: EE068000 00810000 00000000
	s_endpgm                                                   // 000000039EA4: BFB00000
	s_nop 0                                                    // 000000039EA8: BF800000
	s_nop 0                                                    // 000000039EAC: BF800000
	s_nop 0                                                    // 000000039EB0: BF800000
	s_nop 0                                                    // 000000039EB4: BF800000
	s_nop 0                                                    // 000000039EB8: BF800000
	s_nop 0                                                    // 000000039EBC: BF800000
	s_nop 0                                                    // 000000039EC0: BF800000
	s_nop 0                                                    // 000000039EC4: BF800000
	s_nop 0                                                    // 000000039EC8: BF800000
	s_nop 0                                                    // 000000039ECC: BF800000
	s_nop 0                                                    // 000000039ED0: BF800000
	s_nop 0                                                    // 000000039ED4: BF800000
	s_nop 0                                                    // 000000039ED8: BF800000
	s_nop 0                                                    // 000000039EDC: BF800000
	s_nop 0                                                    // 000000039EE0: BF800000
	s_nop 0                                                    // 000000039EE4: BF800000
	s_nop 0                                                    // 000000039EE8: BF800000
	s_nop 0                                                    // 000000039EEC: BF800000
	s_nop 0                                                    // 000000039EF0: BF800000
	s_nop 0                                                    // 000000039EF4: BF800000
	s_nop 0                                                    // 000000039EF8: BF800000
	s_nop 0                                                    // 000000039EFC: BF800000

0000000000039f00 <permlane16_var>:
	s_clause 0x1                                               // 000000039F00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000039F04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 000000039F0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000039F14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000039F1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000039F20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000039F24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000039F28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000039F2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000039F30: 81050405
	s_wait_kmcnt 0x0                                           // 000000039F34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000039F38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000039F40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000039F44: 98040575
	s_mul_i32 s4, s4, s2                                       // 000000039F48: 96040204
	s_mov_b32 s2, exec_lo                                      // 000000039F4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 000000039F50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000039F58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 000000039F5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 000000039F60: D4C4007E 00020203
	s_cbranch_execz 25                                         // 000000039F68: BFA50019 <permlane16_var+0xd0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000039F6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000039F74: 3402009F
	s_wait_kmcnt 0x0                                           // 000000039F78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000039F7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 000000039F80: D6520002 00090500
	s_clause 0x1                                               // 000000039F88: BF850001
	global_load_b64 v[4:5], v[2:3], off offset:12              // 000000039F8C: EE05407C 00000004 00000C02
	global_load_b64 v[6:7], v[2:3], off                        // 000000039F98: EE05407C 00000006 00000002
	s_wait_loadcnt 0x1                                         // 000000039FA4: BFC00001
	v_and_b32_e32 v1, 1, v5                                    // 000000039FA8: 36020A81
	s_wait_loadcnt 0x0                                         // 000000039FAC: BFC00000
	v_cmp_ne_u32_e32 vcc_lo, 0, v1                             // 000000039FB0: 7C9A0280
	s_and_saveexec_b32 s20, vcc_lo                             // 000000039FB4: BE94206A
	v_permlane16_var_b32 v4, v6, v7                            // 000000039FB8: D70F0004 00020F06
	s_mov_b32 exec_lo, s20                                     // 000000039FC0: BEFE0014
	global_store_b32 v0, v4, s[0:1] scale_offset               // 000000039FC4: EE068000 02010000 00000000
	s_endpgm                                                   // 000000039FD0: BFB00000
	s_nop 0                                                    // 000000039FD4: BF800000
	s_nop 0                                                    // 000000039FD8: BF800000
	s_nop 0                                                    // 000000039FDC: BF800000
	s_nop 0                                                    // 000000039FE0: BF800000
	s_nop 0                                                    // 000000039FE4: BF800000
	s_nop 0                                                    // 000000039FE8: BF800000
	s_nop 0                                                    // 000000039FEC: BF800000
	s_nop 0                                                    // 000000039FF0: BF800000
	s_nop 0                                                    // 000000039FF4: BF800000
	s_nop 0                                                    // 000000039FF8: BF800000
	s_nop 0                                                    // 000000039FFC: BF800000

000000000003a000 <permlanex16_var>:
	s_clause 0x1                                               // 00000003A000: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003A004: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003A00C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003A014: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003A01C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003A020: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003A024: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003A028: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003A02C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003A030: 81050405
	s_wait_kmcnt 0x0                                           // 00000003A034: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003A038: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003A040: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003A044: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003A048: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003A04C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003A050: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003A058: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003A05C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003A060: D4C4007E 00020203
	s_cbranch_execz 25                                         // 00000003A068: BFA50019 <permlanex16_var+0xd0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003A06C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003A074: 3402009F
	s_wait_kmcnt 0x0                                           // 00000003A078: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003A07C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 00000003A080: D6520002 00090500
	s_clause 0x1                                               // 00000003A088: BF850001
	global_load_b64 v[4:5], v[2:3], off offset:12              // 00000003A08C: EE05407C 00000004 00000C02
	global_load_b64 v[6:7], v[2:3], off                        // 00000003A098: EE05407C 00000006 00000002
	s_wait_loadcnt 0x1                                         // 00000003A0A4: BFC00001
	v_and_b32_e32 v1, 1, v5                                    // 00000003A0A8: 36020A81
	s_wait_loadcnt 0x0                                         // 00000003A0AC: BFC00000
	v_cmp_ne_u32_e32 vcc_lo, 0, v1                             // 00000003A0B0: 7C9A0280
	s_and_saveexec_b32 s20, vcc_lo                             // 00000003A0B4: BE94206A
	v_permlanex16_var_b32 v4, v6, v7                           // 00000003A0B8: D7100004 00020F06
	s_mov_b32 exec_lo, s20                                     // 00000003A0C0: BEFE0014
	global_store_b32 v0, v4, s[0:1] scale_offset               // 00000003A0C4: EE068000 02010000 00000000
	s_endpgm                                                   // 00000003A0D0: BFB00000
	s_nop 0                                                    // 00000003A0D4: BF800000
	s_nop 0                                                    // 00000003A0D8: BF800000
	s_nop 0                                                    // 00000003A0DC: BF800000
	s_nop 0                                                    // 00000003A0E0: BF800000
	s_nop 0                                                    // 00000003A0E4: BF800000
	s_nop 0                                                    // 00000003A0E8: BF800000
	s_nop 0                                                    // 00000003A0EC: BF800000
	s_nop 0                                                    // 00000003A0F0: BF800000
	s_nop 0                                                    // 00000003A0F4: BF800000
	s_nop 0                                                    // 00000003A0F8: BF800000
	s_nop 0                                                    // 00000003A0FC: BF800000

000000000003a100 <permlane16_var_fi>:
	s_clause 0x1                                               // 00000003A100: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003A104: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003A10C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003A114: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003A11C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003A120: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003A124: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003A128: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003A12C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003A130: 81050405
	s_wait_kmcnt 0x0                                           // 00000003A134: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003A138: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003A140: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003A144: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003A148: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003A14C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003A150: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003A158: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003A15C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003A160: D4C4007E 00020203
	s_cbranch_execz 25                                         // 00000003A168: BFA50019 <permlane16_var_fi+0xd0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003A16C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003A174: 3402009F
	s_wait_kmcnt 0x0                                           // 00000003A178: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003A17C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 00000003A180: D6520002 00090500
	s_clause 0x1                                               // 00000003A188: BF850001
	global_load_b64 v[4:5], v[2:3], off offset:12              // 00000003A18C: EE05407C 00000004 00000C02
	global_load_b64 v[6:7], v[2:3], off                        // 00000003A198: EE05407C 00000006 00000002
	s_wait_loadcnt 0x1                                         // 00000003A1A4: BFC00001
	v_and_b32_e32 v1, 1, v5                                    // 00000003A1A8: 36020A81
	s_wait_loadcnt 0x0                                         // 00000003A1AC: BFC00000
	v_cmp_ne_u32_e32 vcc_lo, 0, v1                             // 00000003A1B0: 7C9A0280
	s_and_saveexec_b32 s20, vcc_lo                             // 00000003A1B4: BE94206A
	v_permlane16_var_b32 v4, v6, v7 op_sel:[1,0]               // 00000003A1B8: D70F0804 00020F06
	s_mov_b32 exec_lo, s20                                     // 00000003A1C0: BEFE0014
	global_store_b32 v0, v4, s[0:1] scale_offset               // 00000003A1C4: EE068000 02010000 00000000
	s_endpgm                                                   // 00000003A1D0: BFB00000
	s_nop 0                                                    // 00000003A1D4: BF800000
	s_nop 0                                                    // 00000003A1D8: BF800000
	s_nop 0                                                    // 00000003A1DC: BF800000
	s_nop 0                                                    // 00000003A1E0: BF800000
	s_nop 0                                                    // 00000003A1E4: BF800000
	s_nop 0                                                    // 00000003A1E8: BF800000
	s_nop 0                                                    // 00000003A1EC: BF800000
	s_nop 0                                                    // 00000003A1F0: BF800000
	s_nop 0                                                    // 00000003A1F4: BF800000
	s_nop 0                                                    // 00000003A1F8: BF800000
	s_nop 0                                                    // 00000003A1FC: BF800000

000000000003a200 <permlanex16_var_bc>:
	s_clause 0x1                                               // 00000003A200: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003A204: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003A20C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003A214: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003A21C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003A220: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003A224: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003A228: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003A22C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003A230: 81050405
	s_wait_kmcnt 0x0                                           // 00000003A234: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003A238: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003A240: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003A244: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003A248: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003A24C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003A250: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003A258: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003A25C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003A260: D4C4007E 00020203
	s_cbranch_execz 25                                         // 00000003A268: BFA50019 <permlanex16_var_bc+0xd0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003A26C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003A274: 3402009F
	s_wait_kmcnt 0x0                                           // 00000003A278: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003A27C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 00000003A280: D6520002 00090500
	s_clause 0x1                                               // 00000003A288: BF850001
	global_load_b64 v[4:5], v[2:3], off offset:12              // 00000003A28C: EE05407C 00000004 00000C02
	global_load_b64 v[6:7], v[2:3], off                        // 00000003A298: EE05407C 00000006 00000002
	s_wait_loadcnt 0x1                                         // 00000003A2A4: BFC00001
	v_and_b32_e32 v1, 1, v5                                    // 00000003A2A8: 36020A81
	s_wait_loadcnt 0x0                                         // 00000003A2AC: BFC00000
	v_cmp_ne_u32_e32 vcc_lo, 0, v1                             // 00000003A2B0: 7C9A0280
	s_and_saveexec_b32 s20, vcc_lo                             // 00000003A2B4: BE94206A
	v_permlanex16_var_b32 v4, v6, v7 op_sel:[0,1]              // 00000003A2B8: D7101004 00020F06
	s_mov_b32 exec_lo, s20                                     // 00000003A2C0: BEFE0014
	global_store_b32 v0, v4, s[0:1] scale_offset               // 00000003A2C4: EE068000 02010000 00000000
	s_endpgm                                                   // 00000003A2D0: BFB00000
	s_nop 0                                                    // 00000003A2D4: BF800000
	s_nop 0                                                    // 00000003A2D8: BF800000
	s_nop 0                                                    // 00000003A2DC: BF800000
	s_nop 0                                                    // 00000003A2E0: BF800000
	s_nop 0                                                    // 00000003A2E4: BF800000
	s_nop 0                                                    // 00000003A2E8: BF800000
	s_nop 0                                                    // 00000003A2EC: BF800000
	s_nop 0                                                    // 00000003A2F0: BF800000
	s_nop 0                                                    // 00000003A2F4: BF800000
	s_nop 0                                                    // 00000003A2F8: BF800000
	s_nop 0                                                    // 00000003A2FC: BF800000

000000000003a300 <movrelsd_2>:
	s_clause 0x1                                               // 00000003A300: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003A304: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003A30C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003A314: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003A31C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003A320: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003A324: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003A328: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003A32C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003A330: 81050405
	s_wait_kmcnt 0x0                                           // 00000003A334: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003A338: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003A340: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003A344: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003A348: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003A34C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003A350: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003A358: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003A35C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003A360: D4C4007E 00020203
	s_cbranch_execz 39                                         // 00000003A368: BFA50027 <movrelsd_2+0x108>
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000003A36C: F4004100 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003A374: 3402009F
	s_wait_xcnt 0x0                                            // 00000003A378: BFC50000
	s_load_b64 s[0:1], s[0:1], 0x10                            // 00000003A37C: F4002000 F8000010
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000003A384: BF8700A1
	v_lshlrev_b64_e32 v[8:9], 2, v[0:1]                        // 00000003A388: 3E100082
	s_wait_kmcnt 0x0                                           // 00000003A38C: BFC70000
	v_add_nc_u64_e32 v[10:11], s[6:7], v[8:9]                  // 00000003A390: 50141006
	v_add_nc_u64_e32 v[8:9], s[4:5], v[8:9]                    // 00000003A394: 50101004
	s_clause 0x1                                               // 00000003A398: BF850001
	global_load_b128 v[0:3], v[10:11], off                     // 00000003A39C: EE05C07C 00000000 0000000A
	global_load_b128 v[4:7], v[10:11], off offset:16           // 00000003A3A8: EE05C07C 00000004 0000100A
	s_load_b32 s0, s[0:1], 0x0                                 // 00000003A3B4: F4000000 F8000000
	s_wait_loadcnt 0x0                                         // 00000003A3BC: BFC00000
	s_wait_kmcnt 0x0                                           // 00000003A3C0: BFC70000
	s_mov_b32 m0, s0                                           // 00000003A3C4: BEFD0000
	v_mov_b32_e32 v40, v0                                      // 00000003A3C8: 7E500300
	v_mov_b32_e32 v41, v1                                      // 00000003A3CC: 7E520301
	v_mov_b32_e32 v42, v2                                      // 00000003A3D0: 7E540302
	v_mov_b32_e32 v43, v3                                      // 00000003A3D4: 7E560303
	v_mov_b32_e32 v44, v4                                      // 00000003A3D8: 7E580304
	v_mov_b32_e32 v45, v5                                      // 00000003A3DC: 7E5A0305
	v_mov_b32_e32 v46, v6                                      // 00000003A3E0: 7E5C0306
	v_mov_b32_e32 v47, v7                                      // 00000003A3E4: 7E5E0307
	v_movrelsd_2_b32_e32 v40, v44                              // 00000003A3E8: 7E50912C
	global_store_b128 v[8:9], v[40:43], off                    // 00000003A3EC: EE07407C 14000000 00000008
	global_store_b128 v[8:9], v[44:47], off offset:16          // 00000003A3F8: EE07407C 16000000 00001008
	s_wait_storecnt 0x0                                        // 00000003A404: BFC10000
	s_endpgm                                                   // 00000003A408: BFB00000
	s_nop 0                                                    // 00000003A40C: BF800000
	s_nop 0                                                    // 00000003A410: BF800000
	s_nop 0                                                    // 00000003A414: BF800000
	s_nop 0                                                    // 00000003A418: BF800000
	s_nop 0                                                    // 00000003A41C: BF800000
	s_nop 0                                                    // 00000003A420: BF800000
	s_nop 0                                                    // 00000003A424: BF800000
	s_nop 0                                                    // 00000003A428: BF800000
	s_nop 0                                                    // 00000003A42C: BF800000
	s_nop 0                                                    // 00000003A430: BF800000
	s_nop 0                                                    // 00000003A434: BF800000
	s_nop 0                                                    // 00000003A438: BF800000
	s_nop 0                                                    // 00000003A43C: BF800000
	s_nop 0                                                    // 00000003A440: BF800000
	s_nop 0                                                    // 00000003A444: BF800000
	s_nop 0                                                    // 00000003A448: BF800000
	s_nop 0                                                    // 00000003A44C: BF800000
	s_nop 0                                                    // 00000003A450: BF800000
	s_nop 0                                                    // 00000003A454: BF800000
	s_nop 0                                                    // 00000003A458: BF800000
	s_nop 0                                                    // 00000003A45C: BF800000
	s_nop 0                                                    // 00000003A460: BF800000
	s_nop 0                                                    // 00000003A464: BF800000
	s_nop 0                                                    // 00000003A468: BF800000
	s_nop 0                                                    // 00000003A46C: BF800000
	s_nop 0                                                    // 00000003A470: BF800000
	s_nop 0                                                    // 00000003A474: BF800000
	s_nop 0                                                    // 00000003A478: BF800000
	s_nop 0                                                    // 00000003A47C: BF800000
	s_nop 0                                                    // 00000003A480: BF800000
	s_nop 0                                                    // 00000003A484: BF800000
	s_nop 0                                                    // 00000003A488: BF800000
	s_nop 0                                                    // 00000003A48C: BF800000
	s_nop 0                                                    // 00000003A490: BF800000
	s_nop 0                                                    // 00000003A494: BF800000
	s_nop 0                                                    // 00000003A498: BF800000
	s_nop 0                                                    // 00000003A49C: BF800000
	s_nop 0                                                    // 00000003A4A0: BF800000
	s_nop 0                                                    // 00000003A4A4: BF800000
	s_nop 0                                                    // 00000003A4A8: BF800000
	s_nop 0                                                    // 00000003A4AC: BF800000
	s_nop 0                                                    // 00000003A4B0: BF800000
	s_nop 0                                                    // 00000003A4B4: BF800000
	s_nop 0                                                    // 00000003A4B8: BF800000
	s_nop 0                                                    // 00000003A4BC: BF800000
	s_nop 0                                                    // 00000003A4C0: BF800000
	s_nop 0                                                    // 00000003A4C4: BF800000
	s_nop 0                                                    // 00000003A4C8: BF800000
	s_nop 0                                                    // 00000003A4CC: BF800000
	s_nop 0                                                    // 00000003A4D0: BF800000
	s_nop 0                                                    // 00000003A4D4: BF800000
	s_nop 0                                                    // 00000003A4D8: BF800000
	s_nop 0                                                    // 00000003A4DC: BF800000
	s_nop 0                                                    // 00000003A4E0: BF800000
	s_nop 0                                                    // 00000003A4E4: BF800000
	s_nop 0                                                    // 00000003A4E8: BF800000
	s_nop 0                                                    // 00000003A4EC: BF800000
	s_nop 0                                                    // 00000003A4F0: BF800000
	s_nop 0                                                    // 00000003A4F4: BF800000
	s_nop 0                                                    // 00000003A4F8: BF800000
	s_nop 0                                                    // 00000003A4FC: BF800000

000000000003a500 <swaprel>:
	s_clause 0x1                                               // 00000003A500: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003A504: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003A50C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003A514: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003A51C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003A520: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003A524: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003A528: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003A52C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003A530: 81050405
	s_wait_kmcnt 0x0                                           // 00000003A534: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003A538: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003A540: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003A544: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003A548: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003A54C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003A550: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003A558: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003A55C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003A560: D4C4007E 00020203
	s_cbranch_execz 39                                         // 00000003A568: BFA50027 <swaprel+0x108>
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000003A56C: F4004100 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003A574: 3402009F
	s_wait_xcnt 0x0                                            // 00000003A578: BFC50000
	s_load_b64 s[0:1], s[0:1], 0x10                            // 00000003A57C: F4002000 F8000010
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000003A584: BF8700A1
	v_lshlrev_b64_e32 v[8:9], 2, v[0:1]                        // 00000003A588: 3E100082
	s_wait_kmcnt 0x0                                           // 00000003A58C: BFC70000
	v_add_nc_u64_e32 v[10:11], s[6:7], v[8:9]                  // 00000003A590: 50141006
	v_add_nc_u64_e32 v[8:9], s[4:5], v[8:9]                    // 00000003A594: 50101004
	s_clause 0x1                                               // 00000003A598: BF850001
	global_load_b128 v[0:3], v[10:11], off                     // 00000003A59C: EE05C07C 00000000 0000000A
	global_load_b128 v[4:7], v[10:11], off offset:16           // 00000003A5A8: EE05C07C 00000004 0000100A
	s_load_b32 s0, s[0:1], 0x0                                 // 00000003A5B4: F4000000 F8000000
	s_wait_loadcnt 0x0                                         // 00000003A5BC: BFC00000
	s_wait_kmcnt 0x0                                           // 00000003A5C0: BFC70000
	s_mov_b32 m0, s0                                           // 00000003A5C4: BEFD0000
	v_mov_b32_e32 v40, v0                                      // 00000003A5C8: 7E500300
	v_mov_b32_e32 v41, v1                                      // 00000003A5CC: 7E520301
	v_mov_b32_e32 v42, v2                                      // 00000003A5D0: 7E540302
	v_mov_b32_e32 v43, v3                                      // 00000003A5D4: 7E560303
	v_mov_b32_e32 v44, v4                                      // 00000003A5D8: 7E580304
	v_mov_b32_e32 v45, v5                                      // 00000003A5DC: 7E5A0305
	v_mov_b32_e32 v46, v6                                      // 00000003A5E0: 7E5C0306
	v_mov_b32_e32 v47, v7                                      // 00000003A5E4: 7E5E0307
	v_swaprel_b32 v40, v44                                     // 00000003A5E8: 7E50D12C
	global_store_b128 v[8:9], v[40:43], off                    // 00000003A5EC: EE07407C 14000000 00000008
	global_store_b128 v[8:9], v[44:47], off offset:16          // 00000003A5F8: EE07407C 16000000 00001008
	s_wait_storecnt 0x0                                        // 00000003A604: BFC10000
	s_endpgm                                                   // 00000003A608: BFB00000
	s_nop 0                                                    // 00000003A60C: BF800000
	s_nop 0                                                    // 00000003A610: BF800000
	s_nop 0                                                    // 00000003A614: BF800000
	s_nop 0                                                    // 00000003A618: BF800000
	s_nop 0                                                    // 00000003A61C: BF800000
	s_nop 0                                                    // 00000003A620: BF800000
	s_nop 0                                                    // 00000003A624: BF800000
	s_nop 0                                                    // 00000003A628: BF800000
	s_nop 0                                                    // 00000003A62C: BF800000
	s_nop 0                                                    // 00000003A630: BF800000
	s_nop 0                                                    // 00000003A634: BF800000
	s_nop 0                                                    // 00000003A638: BF800000
	s_nop 0                                                    // 00000003A63C: BF800000
	s_nop 0                                                    // 00000003A640: BF800000
	s_nop 0                                                    // 00000003A644: BF800000
	s_nop 0                                                    // 00000003A648: BF800000
	s_nop 0                                                    // 00000003A64C: BF800000
	s_nop 0                                                    // 00000003A650: BF800000
	s_nop 0                                                    // 00000003A654: BF800000
	s_nop 0                                                    // 00000003A658: BF800000
	s_nop 0                                                    // 00000003A65C: BF800000
	s_nop 0                                                    // 00000003A660: BF800000
	s_nop 0                                                    // 00000003A664: BF800000
	s_nop 0                                                    // 00000003A668: BF800000
	s_nop 0                                                    // 00000003A66C: BF800000
	s_nop 0                                                    // 00000003A670: BF800000
	s_nop 0                                                    // 00000003A674: BF800000
	s_nop 0                                                    // 00000003A678: BF800000
	s_nop 0                                                    // 00000003A67C: BF800000
	s_nop 0                                                    // 00000003A680: BF800000
	s_nop 0                                                    // 00000003A684: BF800000
	s_nop 0                                                    // 00000003A688: BF800000
	s_nop 0                                                    // 00000003A68C: BF800000
	s_nop 0                                                    // 00000003A690: BF800000
	s_nop 0                                                    // 00000003A694: BF800000
	s_nop 0                                                    // 00000003A698: BF800000
	s_nop 0                                                    // 00000003A69C: BF800000
	s_nop 0                                                    // 00000003A6A0: BF800000
	s_nop 0                                                    // 00000003A6A4: BF800000
	s_nop 0                                                    // 00000003A6A8: BF800000
	s_nop 0                                                    // 00000003A6AC: BF800000
	s_nop 0                                                    // 00000003A6B0: BF800000
	s_nop 0                                                    // 00000003A6B4: BF800000
	s_nop 0                                                    // 00000003A6B8: BF800000
	s_nop 0                                                    // 00000003A6BC: BF800000
	s_nop 0                                                    // 00000003A6C0: BF800000
	s_nop 0                                                    // 00000003A6C4: BF800000
	s_nop 0                                                    // 00000003A6C8: BF800000
	s_nop 0                                                    // 00000003A6CC: BF800000
	s_nop 0                                                    // 00000003A6D0: BF800000
	s_nop 0                                                    // 00000003A6D4: BF800000
	s_nop 0                                                    // 00000003A6D8: BF800000
	s_nop 0                                                    // 00000003A6DC: BF800000
	s_nop 0                                                    // 00000003A6E0: BF800000
	s_nop 0                                                    // 00000003A6E4: BF800000
	s_nop 0                                                    // 00000003A6E8: BF800000
	s_nop 0                                                    // 00000003A6EC: BF800000
	s_nop 0                                                    // 00000003A6F0: BF800000
	s_nop 0                                                    // 00000003A6F4: BF800000
	s_nop 0                                                    // 00000003A6F8: BF800000
	s_nop 0                                                    // 00000003A6FC: BF800000

000000000003a700 <perm_pk16_b4_u4>:
	s_clause 0x1                                               // 00000003A700: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003A704: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003A70C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003A714: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003A71C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003A720: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003A724: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003A728: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003A72C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003A730: 81050405
	s_wait_kmcnt 0x0                                           // 00000003A734: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003A738: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003A740: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003A744: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003A748: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003A74C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003A750: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003A758: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003A75C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003A760: D4C4007E 00020203
	s_cbranch_execz 17                                         // 00000003A768: BFA50011 <perm_pk16_b4_u4+0xb0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003A76C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003A774: 3402009F
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000003A778: BF8700A1
	v_lshlrev_b64_e32 v[4:5], 2, v[0:1]                        // 00000003A77C: 3E080082
	s_wait_kmcnt 0x0                                           // 00000003A780: BFC70000
	v_add_nc_u64_e32 v[0:1], s[2:3], v[4:5]                    // 00000003A784: 50000802
	v_add_nc_u64_e32 v[4:5], s[0:1], v[4:5]                    // 00000003A788: 50080800
	global_load_b128 v[0:3], v[0:1], off                       // 00000003A78C: EE05C07C 00000000 00000000
	s_wait_loadcnt 0x0                                         // 00000003A798: BFC00000
	v_perm_pk16_b4_u4 v[0:1], v0, v1, v[2:3]                   // 00000003A79C: D63F0000 040A0300
	global_store_b64 v[4:5], v[0:1], off                       // 00000003A7A4: EE06C07C 00000000 00000004
	s_endpgm                                                   // 00000003A7B0: BFB00000
	s_nop 0                                                    // 00000003A7B4: BF800000
	s_nop 0                                                    // 00000003A7B8: BF800000
	s_nop 0                                                    // 00000003A7BC: BF800000
	s_nop 0                                                    // 00000003A7C0: BF800000
	s_nop 0                                                    // 00000003A7C4: BF800000
	s_nop 0                                                    // 00000003A7C8: BF800000
	s_nop 0                                                    // 00000003A7CC: BF800000
	s_nop 0                                                    // 00000003A7D0: BF800000
	s_nop 0                                                    // 00000003A7D4: BF800000
	s_nop 0                                                    // 00000003A7D8: BF800000
	s_nop 0                                                    // 00000003A7DC: BF800000
	s_nop 0                                                    // 00000003A7E0: BF800000
	s_nop 0                                                    // 00000003A7E4: BF800000
	s_nop 0                                                    // 00000003A7E8: BF800000
	s_nop 0                                                    // 00000003A7EC: BF800000
	s_nop 0                                                    // 00000003A7F0: BF800000
	s_nop 0                                                    // 00000003A7F4: BF800000
	s_nop 0                                                    // 00000003A7F8: BF800000
	s_nop 0                                                    // 00000003A7FC: BF800000

000000000003a800 <perm_pk16_b6_u4>:
	s_clause 0x1                                               // 00000003A800: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003A804: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003A80C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003A814: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003A81C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003A820: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003A824: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003A828: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003A82C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003A830: 81050405
	s_wait_kmcnt 0x0                                           // 00000003A834: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003A838: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003A840: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003A844: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003A848: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003A84C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003A850: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003A858: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003A85C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003A860: D4C4007E 00020203
	s_cbranch_execz 26                                         // 00000003A868: BFA5001A <perm_pk16_b6_u4+0xd4>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003A86C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003A874: 3402009F
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000003A878: BF8700A1
	v_lshlrev_b64_e32 v[6:7], 2, v[0:1]                        // 00000003A87C: 3E0C0082
	s_wait_kmcnt 0x0                                           // 00000003A880: BFC70000
	v_add_nc_u64_e32 v[8:9], s[2:3], v[6:7]                    // 00000003A884: 50100C02
	v_add_nc_u64_e32 v[6:7], s[0:1], v[6:7]                    // 00000003A888: 500C0C00
	s_clause 0x1                                               // 00000003A88C: BF850001
	global_load_b128 v[2:5], v[8:9], off                       // 00000003A890: EE05C07C 00000002 00000008
	global_load_b32 v1, v0, s[2:3] offset:16 scale_offset      // 00000003A89C: EE050002 00010001 00001000
	s_wait_loadcnt 0x1                                         // 00000003A8A8: BFC00001
	s_wait_xcnt 0x0                                            // 00000003A8AC: BFC50000
	v_dual_mov_b32 v9, v4 :: v_dual_mov_b32 v0, v5             // 00000003A8B0: CA100104 09000105
	v_mov_b32_e32 v8, v3                                       // 00000003A8B8: 7E100303
	s_wait_loadcnt 0x0                                         // 00000003A8BC: BFC00000
	v_perm_pk16_b6_u4 v[0:2], v2, v[8:9], v[0:1]               // 00000003A8C0: D6420000 04021102
	global_store_b96 v[6:7], v[0:2], off                       // 00000003A8C8: EE07007C 00000000 00000006
	s_endpgm                                                   // 00000003A8D4: BFB00000
	s_nop 0                                                    // 00000003A8D8: BF800000
	s_nop 0                                                    // 00000003A8DC: BF800000
	s_nop 0                                                    // 00000003A8E0: BF800000
	s_nop 0                                                    // 00000003A8E4: BF800000
	s_nop 0                                                    // 00000003A8E8: BF800000
	s_nop 0                                                    // 00000003A8EC: BF800000
	s_nop 0                                                    // 00000003A8F0: BF800000
	s_nop 0                                                    // 00000003A8F4: BF800000
	s_nop 0                                                    // 00000003A8F8: BF800000
	s_nop 0                                                    // 00000003A8FC: BF800000

000000000003a900 <perm_pk16_b8_u4>:
	s_clause 0x1                                               // 00000003A900: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003A904: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003A90C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003A914: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003A91C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003A920: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003A924: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003A928: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003A92C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003A930: 81050405
	s_wait_kmcnt 0x0                                           // 00000003A934: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003A938: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003A940: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003A944: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003A948: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003A94C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003A950: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003A958: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003A95C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003A960: D4C4007E 00020203
	s_cbranch_execz 21                                         // 00000003A968: BFA50015 <perm_pk16_b8_u4+0xc0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003A96C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003A974: 3402009F
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000003A978: BF8700A1
	v_lshlrev_b64_e32 v[4:5], 2, v[0:1]                        // 00000003A97C: 3E080082
	s_wait_kmcnt 0x0                                           // 00000003A980: BFC70000
	v_add_nc_u64_e32 v[6:7], s[2:3], v[4:5]                    // 00000003A984: 500C0802
	v_add_nc_u64_e32 v[4:5], s[0:1], v[4:5]                    // 00000003A988: 50080800
	s_clause 0x1                                               // 00000003A98C: BF850001
	global_load_b64 v[8:9], v[6:7], off offset:16              // 00000003A990: EE05407C 00000008 00001006
	global_load_b128 v[0:3], v[6:7], off                       // 00000003A99C: EE05C07C 00000000 00000006
	s_wait_loadcnt 0x0                                         // 00000003A9A8: BFC00000
	v_perm_pk16_b8_u4 v[0:3], v[0:1], v[2:3], v[8:9]           // 00000003A9AC: D6430000 04220500
	global_store_b128 v[4:5], v[0:3], off                      // 00000003A9B4: EE07407C 00000000 00000004
	s_endpgm                                                   // 00000003A9C0: BFB00000
	s_nop 0                                                    // 00000003A9C4: BF800000
	s_nop 0                                                    // 00000003A9C8: BF800000
	s_nop 0                                                    // 00000003A9CC: BF800000
	s_nop 0                                                    // 00000003A9D0: BF800000
	s_nop 0                                                    // 00000003A9D4: BF800000
	s_nop 0                                                    // 00000003A9D8: BF800000
	s_nop 0                                                    // 00000003A9DC: BF800000
	s_nop 0                                                    // 00000003A9E0: BF800000
	s_nop 0                                                    // 00000003A9E4: BF800000
	s_nop 0                                                    // 00000003A9E8: BF800000
	s_nop 0                                                    // 00000003A9EC: BF800000
	s_nop 0                                                    // 00000003A9F0: BF800000
	s_nop 0                                                    // 00000003A9F4: BF800000
	s_nop 0                                                    // 00000003A9F8: BF800000
	s_nop 0                                                    // 00000003A9FC: BF800000

000000000003aa00 <s_exp_f32>:
	s_clause 0x1                                               // 00000003AA00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003AA04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003AA0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003AA14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003AA1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003AA20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003AA24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003AA28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003AA2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003AA30: 81050405
	s_wait_kmcnt 0x0                                           // 00000003AA34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003AA38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003AA40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003AA44: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003AA48: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003AA4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003AA50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003AA58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003AA5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003AA60: D4C4007E 00020203
	s_cbranch_execz 17                                         // 00000003AA68: BFA50011 <s_exp_f32+0xb0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003AA6C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 00000003AA74: BFC70000
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000003AA78: EE050002 00010001 00000000
	s_wait_loadcnt 0x0                                         // 00000003AA84: BFC00000
	v_readfirstlane_b32 s20, v1                                // 00000003AA88: 7E280501
	s_mov_b32 s21, exec_lo                                     // 00000003AA8C: BE95007E
	s_mov_b32 exec_lo, 0                                       // 00000003AA90: BEFE0080
	v_s_exp_f32 s22, s20                                       // 00000003AA94: D6800016 00000014
	s_mov_b32 exec_lo, s21                                     // 00000003AA9C: BEFE0015
	v_mov_b32_e32 v1, s22                                      // 00000003AAA0: 7E020216
	global_store_b32 v0, v1, s[0:1] scale_offset               // 00000003AAA4: EE068000 00810000 00000000
	s_endpgm                                                   // 00000003AAB0: BFB00000
	s_nop 0                                                    // 00000003AAB4: BF800000
	s_nop 0                                                    // 00000003AAB8: BF800000
	s_nop 0                                                    // 00000003AABC: BF800000
	s_nop 0                                                    // 00000003AAC0: BF800000
	s_nop 0                                                    // 00000003AAC4: BF800000
	s_nop 0                                                    // 00000003AAC8: BF800000
	s_nop 0                                                    // 00000003AACC: BF800000
	s_nop 0                                                    // 00000003AAD0: BF800000
	s_nop 0                                                    // 00000003AAD4: BF800000
	s_nop 0                                                    // 00000003AAD8: BF800000
	s_nop 0                                                    // 00000003AADC: BF800000
	s_nop 0                                                    // 00000003AAE0: BF800000
	s_nop 0                                                    // 00000003AAE4: BF800000
	s_nop 0                                                    // 00000003AAE8: BF800000
	s_nop 0                                                    // 00000003AAEC: BF800000
	s_nop 0                                                    // 00000003AAF0: BF800000
	s_nop 0                                                    // 00000003AAF4: BF800000
	s_nop 0                                                    // 00000003AAF8: BF800000
	s_nop 0                                                    // 00000003AAFC: BF800000

000000000003ab00 <s_log_f32>:
	s_clause 0x1                                               // 00000003AB00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003AB04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003AB0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003AB14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003AB1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003AB20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003AB24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003AB28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003AB2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003AB30: 81050405
	s_wait_kmcnt 0x0                                           // 00000003AB34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003AB38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003AB40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003AB44: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003AB48: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003AB4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003AB50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003AB58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003AB5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003AB60: D4C4007E 00020203
	s_cbranch_execz 17                                         // 00000003AB68: BFA50011 <s_log_f32+0xb0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003AB6C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 00000003AB74: BFC70000
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000003AB78: EE050002 00010001 00000000
	s_wait_loadcnt 0x0                                         // 00000003AB84: BFC00000
	v_readfirstlane_b32 s20, v1                                // 00000003AB88: 7E280501
	s_mov_b32 s21, exec_lo                                     // 00000003AB8C: BE95007E
	s_mov_b32 exec_lo, 0                                       // 00000003AB90: BEFE0080
	v_s_log_f32 s22, s20                                       // 00000003AB94: D6820016 00000014
	s_mov_b32 exec_lo, s21                                     // 00000003AB9C: BEFE0015
	v_mov_b32_e32 v1, s22                                      // 00000003ABA0: 7E020216
	global_store_b32 v0, v1, s[0:1] scale_offset               // 00000003ABA4: EE068000 00810000 00000000
	s_endpgm                                                   // 00000003ABB0: BFB00000
	s_nop 0                                                    // 00000003ABB4: BF800000
	s_nop 0                                                    // 00000003ABB8: BF800000
	s_nop 0                                                    // 00000003ABBC: BF800000
	s_nop 0                                                    // 00000003ABC0: BF800000
	s_nop 0                                                    // 00000003ABC4: BF800000
	s_nop 0                                                    // 00000003ABC8: BF800000
	s_nop 0                                                    // 00000003ABCC: BF800000
	s_nop 0                                                    // 00000003ABD0: BF800000
	s_nop 0                                                    // 00000003ABD4: BF800000
	s_nop 0                                                    // 00000003ABD8: BF800000
	s_nop 0                                                    // 00000003ABDC: BF800000
	s_nop 0                                                    // 00000003ABE0: BF800000
	s_nop 0                                                    // 00000003ABE4: BF800000
	s_nop 0                                                    // 00000003ABE8: BF800000
	s_nop 0                                                    // 00000003ABEC: BF800000
	s_nop 0                                                    // 00000003ABF0: BF800000
	s_nop 0                                                    // 00000003ABF4: BF800000
	s_nop 0                                                    // 00000003ABF8: BF800000
	s_nop 0                                                    // 00000003ABFC: BF800000

000000000003ac00 <s_rcp_f32>:
	s_clause 0x1                                               // 00000003AC00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003AC04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003AC0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003AC14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003AC1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003AC20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003AC24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003AC28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003AC2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003AC30: 81050405
	s_wait_kmcnt 0x0                                           // 00000003AC34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003AC38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003AC40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003AC44: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003AC48: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003AC4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003AC50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003AC58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003AC5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003AC60: D4C4007E 00020203
	s_cbranch_execz 17                                         // 00000003AC68: BFA50011 <s_rcp_f32+0xb0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003AC6C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 00000003AC74: BFC70000
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000003AC78: EE050002 00010001 00000000
	s_wait_loadcnt 0x0                                         // 00000003AC84: BFC00000
	v_readfirstlane_b32 s20, v1                                // 00000003AC88: 7E280501
	s_mov_b32 s21, exec_lo                                     // 00000003AC8C: BE95007E
	s_mov_b32 exec_lo, 0                                       // 00000003AC90: BEFE0080
	v_s_rcp_f32 s22, s20                                       // 00000003AC94: D6840016 00000014
	s_mov_b32 exec_lo, s21                                     // 00000003AC9C: BEFE0015
	v_mov_b32_e32 v1, s22                                      // 00000003ACA0: 7E020216
	global_store_b32 v0, v1, s[0:1] scale_offset               // 00000003ACA4: EE068000 00810000 00000000
	s_endpgm                                                   // 00000003ACB0: BFB00000
	s_nop 0                                                    // 00000003ACB4: BF800000
	s_nop 0                                                    // 00000003ACB8: BF800000
	s_nop 0                                                    // 00000003ACBC: BF800000
	s_nop 0                                                    // 00000003ACC0: BF800000
	s_nop 0                                                    // 00000003ACC4: BF800000
	s_nop 0                                                    // 00000003ACC8: BF800000
	s_nop 0                                                    // 00000003ACCC: BF800000
	s_nop 0                                                    // 00000003ACD0: BF800000
	s_nop 0                                                    // 00000003ACD4: BF800000
	s_nop 0                                                    // 00000003ACD8: BF800000
	s_nop 0                                                    // 00000003ACDC: BF800000
	s_nop 0                                                    // 00000003ACE0: BF800000
	s_nop 0                                                    // 00000003ACE4: BF800000
	s_nop 0                                                    // 00000003ACE8: BF800000
	s_nop 0                                                    // 00000003ACEC: BF800000
	s_nop 0                                                    // 00000003ACF0: BF800000
	s_nop 0                                                    // 00000003ACF4: BF800000
	s_nop 0                                                    // 00000003ACF8: BF800000
	s_nop 0                                                    // 00000003ACFC: BF800000

000000000003ad00 <s_rsq_f32>:
	s_clause 0x1                                               // 00000003AD00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003AD04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003AD0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003AD14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003AD1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003AD20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003AD24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003AD28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003AD2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003AD30: 81050405
	s_wait_kmcnt 0x0                                           // 00000003AD34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003AD38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003AD40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003AD44: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003AD48: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003AD4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003AD50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003AD58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003AD5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003AD60: D4C4007E 00020203
	s_cbranch_execz 17                                         // 00000003AD68: BFA50011 <s_rsq_f32+0xb0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003AD6C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 00000003AD74: BFC70000
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000003AD78: EE050002 00010001 00000000
	s_wait_loadcnt 0x0                                         // 00000003AD84: BFC00000
	v_readfirstlane_b32 s20, v1                                // 00000003AD88: 7E280501
	s_mov_b32 s21, exec_lo                                     // 00000003AD8C: BE95007E
	s_mov_b32 exec_lo, 0                                       // 00000003AD90: BEFE0080
	v_s_rsq_f32 s22, s20                                       // 00000003AD94: D6860016 00000014
	s_mov_b32 exec_lo, s21                                     // 00000003AD9C: BEFE0015
	v_mov_b32_e32 v1, s22                                      // 00000003ADA0: 7E020216
	global_store_b32 v0, v1, s[0:1] scale_offset               // 00000003ADA4: EE068000 00810000 00000000
	s_endpgm                                                   // 00000003ADB0: BFB00000
	s_nop 0                                                    // 00000003ADB4: BF800000
	s_nop 0                                                    // 00000003ADB8: BF800000
	s_nop 0                                                    // 00000003ADBC: BF800000
	s_nop 0                                                    // 00000003ADC0: BF800000
	s_nop 0                                                    // 00000003ADC4: BF800000
	s_nop 0                                                    // 00000003ADC8: BF800000
	s_nop 0                                                    // 00000003ADCC: BF800000
	s_nop 0                                                    // 00000003ADD0: BF800000
	s_nop 0                                                    // 00000003ADD4: BF800000
	s_nop 0                                                    // 00000003ADD8: BF800000
	s_nop 0                                                    // 00000003ADDC: BF800000
	s_nop 0                                                    // 00000003ADE0: BF800000
	s_nop 0                                                    // 00000003ADE4: BF800000
	s_nop 0                                                    // 00000003ADE8: BF800000
	s_nop 0                                                    // 00000003ADEC: BF800000
	s_nop 0                                                    // 00000003ADF0: BF800000
	s_nop 0                                                    // 00000003ADF4: BF800000
	s_nop 0                                                    // 00000003ADF8: BF800000
	s_nop 0                                                    // 00000003ADFC: BF800000

000000000003ae00 <s_sqrt_f32>:
	s_clause 0x1                                               // 00000003AE00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003AE04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003AE0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003AE14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003AE1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003AE20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003AE24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003AE28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003AE2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003AE30: 81050405
	s_wait_kmcnt 0x0                                           // 00000003AE34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003AE38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003AE40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003AE44: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003AE48: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003AE4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003AE50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003AE58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003AE5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003AE60: D4C4007E 00020203
	s_cbranch_execz 17                                         // 00000003AE68: BFA50011 <s_sqrt_f32+0xb0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003AE6C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 00000003AE74: BFC70000
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000003AE78: EE050002 00010001 00000000
	s_wait_loadcnt 0x0                                         // 00000003AE84: BFC00000
	v_readfirstlane_b32 s20, v1                                // 00000003AE88: 7E280501
	s_mov_b32 s21, exec_lo                                     // 00000003AE8C: BE95007E
	s_mov_b32 exec_lo, 0                                       // 00000003AE90: BEFE0080
	v_s_sqrt_f32 s22, s20                                      // 00000003AE94: D6880016 00000014
	s_mov_b32 exec_lo, s21                                     // 00000003AE9C: BEFE0015
	v_mov_b32_e32 v1, s22                                      // 00000003AEA0: 7E020216
	global_store_b32 v0, v1, s[0:1] scale_offset               // 00000003AEA4: EE068000 00810000 00000000
	s_endpgm                                                   // 00000003AEB0: BFB00000
	s_nop 0                                                    // 00000003AEB4: BF800000
	s_nop 0                                                    // 00000003AEB8: BF800000
	s_nop 0                                                    // 00000003AEBC: BF800000
	s_nop 0                                                    // 00000003AEC0: BF800000
	s_nop 0                                                    // 00000003AEC4: BF800000
	s_nop 0                                                    // 00000003AEC8: BF800000
	s_nop 0                                                    // 00000003AECC: BF800000
	s_nop 0                                                    // 00000003AED0: BF800000
	s_nop 0                                                    // 00000003AED4: BF800000
	s_nop 0                                                    // 00000003AED8: BF800000
	s_nop 0                                                    // 00000003AEDC: BF800000
	s_nop 0                                                    // 00000003AEE0: BF800000
	s_nop 0                                                    // 00000003AEE4: BF800000
	s_nop 0                                                    // 00000003AEE8: BF800000
	s_nop 0                                                    // 00000003AEEC: BF800000
	s_nop 0                                                    // 00000003AEF0: BF800000
	s_nop 0                                                    // 00000003AEF4: BF800000
	s_nop 0                                                    // 00000003AEF8: BF800000
	s_nop 0                                                    // 00000003AEFC: BF800000

000000000003af00 <s_exp_f16>:
	s_clause 0x1                                               // 00000003AF00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003AF04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003AF0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003AF14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003AF1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003AF20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003AF24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003AF28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003AF2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003AF30: 81050405
	s_wait_kmcnt 0x0                                           // 00000003AF34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003AF38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003AF40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003AF44: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003AF48: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003AF4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003AF50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003AF58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003AF5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003AF60: D4C4007E 00020203
	s_cbranch_execz 17                                         // 00000003AF68: BFA50011 <s_exp_f16+0xb0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003AF6C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 00000003AF74: BFC70000
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000003AF78: EE050002 00010001 00000000
	s_wait_loadcnt 0x0                                         // 00000003AF84: BFC00000
	v_readfirstlane_b32 s20, v1                                // 00000003AF88: 7E280501
	s_mov_b32 s21, exec_lo                                     // 00000003AF8C: BE95007E
	s_mov_b32 exec_lo, 0                                       // 00000003AF90: BEFE0080
	v_s_exp_f16 s22, s20                                       // 00000003AF94: D6810016 00000014
	s_mov_b32 exec_lo, s21                                     // 00000003AF9C: BEFE0015
	v_mov_b32_e32 v1, s22                                      // 00000003AFA0: 7E020216
	global_store_b32 v0, v1, s[0:1] scale_offset               // 00000003AFA4: EE068000 00810000 00000000
	s_endpgm                                                   // 00000003AFB0: BFB00000
	s_nop 0                                                    // 00000003AFB4: BF800000
	s_nop 0                                                    // 00000003AFB8: BF800000
	s_nop 0                                                    // 00000003AFBC: BF800000
	s_nop 0                                                    // 00000003AFC0: BF800000
	s_nop 0                                                    // 00000003AFC4: BF800000
	s_nop 0                                                    // 00000003AFC8: BF800000
	s_nop 0                                                    // 00000003AFCC: BF800000
	s_nop 0                                                    // 00000003AFD0: BF800000
	s_nop 0                                                    // 00000003AFD4: BF800000
	s_nop 0                                                    // 00000003AFD8: BF800000
	s_nop 0                                                    // 00000003AFDC: BF800000
	s_nop 0                                                    // 00000003AFE0: BF800000
	s_nop 0                                                    // 00000003AFE4: BF800000
	s_nop 0                                                    // 00000003AFE8: BF800000
	s_nop 0                                                    // 00000003AFEC: BF800000
	s_nop 0                                                    // 00000003AFF0: BF800000
	s_nop 0                                                    // 00000003AFF4: BF800000
	s_nop 0                                                    // 00000003AFF8: BF800000
	s_nop 0                                                    // 00000003AFFC: BF800000

000000000003b000 <s_log_f16>:
	s_clause 0x1                                               // 00000003B000: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003B004: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003B00C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003B014: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003B01C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003B020: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003B024: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003B028: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003B02C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003B030: 81050405
	s_wait_kmcnt 0x0                                           // 00000003B034: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003B038: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003B040: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003B044: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003B048: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003B04C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003B050: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003B058: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003B05C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003B060: D4C4007E 00020203
	s_cbranch_execz 17                                         // 00000003B068: BFA50011 <s_log_f16+0xb0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003B06C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 00000003B074: BFC70000
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000003B078: EE050002 00010001 00000000
	s_wait_loadcnt 0x0                                         // 00000003B084: BFC00000
	v_readfirstlane_b32 s20, v1                                // 00000003B088: 7E280501
	s_mov_b32 s21, exec_lo                                     // 00000003B08C: BE95007E
	s_mov_b32 exec_lo, 0                                       // 00000003B090: BEFE0080
	v_s_log_f16 s22, s20                                       // 00000003B094: D6830016 00000014
	s_mov_b32 exec_lo, s21                                     // 00000003B09C: BEFE0015
	v_mov_b32_e32 v1, s22                                      // 00000003B0A0: 7E020216
	global_store_b32 v0, v1, s[0:1] scale_offset               // 00000003B0A4: EE068000 00810000 00000000
	s_endpgm                                                   // 00000003B0B0: BFB00000
	s_nop 0                                                    // 00000003B0B4: BF800000
	s_nop 0                                                    // 00000003B0B8: BF800000
	s_nop 0                                                    // 00000003B0BC: BF800000
	s_nop 0                                                    // 00000003B0C0: BF800000
	s_nop 0                                                    // 00000003B0C4: BF800000
	s_nop 0                                                    // 00000003B0C8: BF800000
	s_nop 0                                                    // 00000003B0CC: BF800000
	s_nop 0                                                    // 00000003B0D0: BF800000
	s_nop 0                                                    // 00000003B0D4: BF800000
	s_nop 0                                                    // 00000003B0D8: BF800000
	s_nop 0                                                    // 00000003B0DC: BF800000
	s_nop 0                                                    // 00000003B0E0: BF800000
	s_nop 0                                                    // 00000003B0E4: BF800000
	s_nop 0                                                    // 00000003B0E8: BF800000
	s_nop 0                                                    // 00000003B0EC: BF800000
	s_nop 0                                                    // 00000003B0F0: BF800000
	s_nop 0                                                    // 00000003B0F4: BF800000
	s_nop 0                                                    // 00000003B0F8: BF800000
	s_nop 0                                                    // 00000003B0FC: BF800000

000000000003b100 <s_rcp_f16>:
	s_clause 0x1                                               // 00000003B100: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003B104: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003B10C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003B114: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003B11C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003B120: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003B124: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003B128: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003B12C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003B130: 81050405
	s_wait_kmcnt 0x0                                           // 00000003B134: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003B138: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003B140: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003B144: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003B148: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003B14C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003B150: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003B158: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003B15C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003B160: D4C4007E 00020203
	s_cbranch_execz 17                                         // 00000003B168: BFA50011 <s_rcp_f16+0xb0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003B16C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 00000003B174: BFC70000
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000003B178: EE050002 00010001 00000000
	s_wait_loadcnt 0x0                                         // 00000003B184: BFC00000
	v_readfirstlane_b32 s20, v1                                // 00000003B188: 7E280501
	s_mov_b32 s21, exec_lo                                     // 00000003B18C: BE95007E
	s_mov_b32 exec_lo, 0                                       // 00000003B190: BEFE0080
	v_s_rcp_f16 s22, s20                                       // 00000003B194: D6850016 00000014
	s_mov_b32 exec_lo, s21                                     // 00000003B19C: BEFE0015
	v_mov_b32_e32 v1, s22                                      // 00000003B1A0: 7E020216
	global_store_b32 v0, v1, s[0:1] scale_offset               // 00000003B1A4: EE068000 00810000 00000000
	s_endpgm                                                   // 00000003B1B0: BFB00000
	s_nop 0                                                    // 00000003B1B4: BF800000
	s_nop 0                                                    // 00000003B1B8: BF800000
	s_nop 0                                                    // 00000003B1BC: BF800000
	s_nop 0                                                    // 00000003B1C0: BF800000
	s_nop 0                                                    // 00000003B1C4: BF800000
	s_nop 0                                                    // 00000003B1C8: BF800000
	s_nop 0                                                    // 00000003B1CC: BF800000
	s_nop 0                                                    // 00000003B1D0: BF800000
	s_nop 0                                                    // 00000003B1D4: BF800000
	s_nop 0                                                    // 00000003B1D8: BF800000
	s_nop 0                                                    // 00000003B1DC: BF800000
	s_nop 0                                                    // 00000003B1E0: BF800000
	s_nop 0                                                    // 00000003B1E4: BF800000
	s_nop 0                                                    // 00000003B1E8: BF800000
	s_nop 0                                                    // 00000003B1EC: BF800000
	s_nop 0                                                    // 00000003B1F0: BF800000
	s_nop 0                                                    // 00000003B1F4: BF800000
	s_nop 0                                                    // 00000003B1F8: BF800000
	s_nop 0                                                    // 00000003B1FC: BF800000

000000000003b200 <s_rsq_f16>:
	s_clause 0x1                                               // 00000003B200: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003B204: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003B20C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003B214: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003B21C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003B220: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003B224: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003B228: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003B22C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003B230: 81050405
	s_wait_kmcnt 0x0                                           // 00000003B234: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003B238: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003B240: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003B244: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003B248: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003B24C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003B250: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003B258: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003B25C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003B260: D4C4007E 00020203
	s_cbranch_execz 17                                         // 00000003B268: BFA50011 <s_rsq_f16+0xb0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003B26C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 00000003B274: BFC70000
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000003B278: EE050002 00010001 00000000
	s_wait_loadcnt 0x0                                         // 00000003B284: BFC00000
	v_readfirstlane_b32 s20, v1                                // 00000003B288: 7E280501
	s_mov_b32 s21, exec_lo                                     // 00000003B28C: BE95007E
	s_mov_b32 exec_lo, 0                                       // 00000003B290: BEFE0080
	v_s_rsq_f16 s22, s20                                       // 00000003B294: D6870016 00000014
	s_mov_b32 exec_lo, s21                                     // 00000003B29C: BEFE0015
	v_mov_b32_e32 v1, s22                                      // 00000003B2A0: 7E020216
	global_store_b32 v0, v1, s[0:1] scale_offset               // 00000003B2A4: EE068000 00810000 00000000
	s_endpgm                                                   // 00000003B2B0: BFB00000
	s_nop 0                                                    // 00000003B2B4: BF800000
	s_nop 0                                                    // 00000003B2B8: BF800000
	s_nop 0                                                    // 00000003B2BC: BF800000
	s_nop 0                                                    // 00000003B2C0: BF800000
	s_nop 0                                                    // 00000003B2C4: BF800000
	s_nop 0                                                    // 00000003B2C8: BF800000
	s_nop 0                                                    // 00000003B2CC: BF800000
	s_nop 0                                                    // 00000003B2D0: BF800000
	s_nop 0                                                    // 00000003B2D4: BF800000
	s_nop 0                                                    // 00000003B2D8: BF800000
	s_nop 0                                                    // 00000003B2DC: BF800000
	s_nop 0                                                    // 00000003B2E0: BF800000
	s_nop 0                                                    // 00000003B2E4: BF800000
	s_nop 0                                                    // 00000003B2E8: BF800000
	s_nop 0                                                    // 00000003B2EC: BF800000
	s_nop 0                                                    // 00000003B2F0: BF800000
	s_nop 0                                                    // 00000003B2F4: BF800000
	s_nop 0                                                    // 00000003B2F8: BF800000
	s_nop 0                                                    // 00000003B2FC: BF800000

000000000003b300 <s_sqrt_f16>:
	s_clause 0x1                                               // 00000003B300: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003B304: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003B30C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003B314: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003B31C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003B320: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003B324: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003B328: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003B32C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003B330: 81050405
	s_wait_kmcnt 0x0                                           // 00000003B334: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003B338: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003B340: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003B344: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003B348: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003B34C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003B350: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003B358: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003B35C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003B360: D4C4007E 00020203
	s_cbranch_execz 17                                         // 00000003B368: BFA50011 <s_sqrt_f16+0xb0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003B36C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 00000003B374: BFC70000
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000003B378: EE050002 00010001 00000000
	s_wait_loadcnt 0x0                                         // 00000003B384: BFC00000
	v_readfirstlane_b32 s20, v1                                // 00000003B388: 7E280501
	s_mov_b32 s21, exec_lo                                     // 00000003B38C: BE95007E
	s_mov_b32 exec_lo, 0                                       // 00000003B390: BEFE0080
	v_s_sqrt_f16 s22, s20                                      // 00000003B394: D6890016 00000014
	s_mov_b32 exec_lo, s21                                     // 00000003B39C: BEFE0015
	v_mov_b32_e32 v1, s22                                      // 00000003B3A0: 7E020216
	global_store_b32 v0, v1, s[0:1] scale_offset               // 00000003B3A4: EE068000 00810000 00000000
	s_endpgm                                                   // 00000003B3B0: BFB00000
	s_nop 0                                                    // 00000003B3B4: BF800000
	s_nop 0                                                    // 00000003B3B8: BF800000
	s_nop 0                                                    // 00000003B3BC: BF800000
	s_nop 0                                                    // 00000003B3C0: BF800000
	s_nop 0                                                    // 00000003B3C4: BF800000
	s_nop 0                                                    // 00000003B3C8: BF800000
	s_nop 0                                                    // 00000003B3CC: BF800000
	s_nop 0                                                    // 00000003B3D0: BF800000
	s_nop 0                                                    // 00000003B3D4: BF800000
	s_nop 0                                                    // 00000003B3D8: BF800000
	s_nop 0                                                    // 00000003B3DC: BF800000
	s_nop 0                                                    // 00000003B3E0: BF800000
	s_nop 0                                                    // 00000003B3E4: BF800000
	s_nop 0                                                    // 00000003B3E8: BF800000
	s_nop 0                                                    // 00000003B3EC: BF800000
	s_nop 0                                                    // 00000003B3F0: BF800000
	s_nop 0                                                    // 00000003B3F4: BF800000
	s_nop 0                                                    // 00000003B3F8: BF800000
	s_nop 0                                                    // 00000003B3FC: BF800000

000000000003b400 <s_exp_f32_mods>:
	s_clause 0x1                                               // 00000003B400: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003B404: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003B40C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003B414: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003B41C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003B420: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003B424: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003B428: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003B42C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003B430: 81050405
	s_wait_kmcnt 0x0                                           // 00000003B434: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003B438: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003B440: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003B444: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003B448: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003B44C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003B450: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003B458: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003B45C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003B460: D4C4007E 00020203
	s_cbranch_execz 17                                         // 00000003B468: BFA50011 <s_exp_f32_mods+0xb0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003B46C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 00000003B474: BFC70000
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000003B478: EE050002 00010001 00000000
	s_wait_loadcnt 0x0                                         // 00000003B484: BFC00000
	v_readfirstlane_b32 s20, v1                                // 00000003B488: 7E280501
	s_mov_b32 s21, exec_lo                                     // 00000003B48C: BE95007E
	s_mov_b32 exec_lo, 0                                       // 00000003B490: BEFE0080
	v_s_exp_f32 s22, -|s20| clamp                              // 00000003B494: D6808116 20000014
	s_mov_b32 exec_lo, s21                                     // 00000003B49C: BEFE0015
	v_mov_b32_e32 v1, s22                                      // 00000003B4A0: 7E020216
	global_store_b32 v0, v1, s[0:1] scale_offset               // 00000003B4A4: EE068000 00810000 00000000
	s_endpgm                                                   // 00000003B4B0: BFB00000
	s_nop 0                                                    // 00000003B4B4: BF800000
	s_nop 0                                                    // 00000003B4B8: BF800000
	s_nop 0                                                    // 00000003B4BC: BF800000
	s_nop 0                                                    // 00000003B4C0: BF800000
	s_nop 0                                                    // 00000003B4C4: BF800000
	s_nop 0                                                    // 00000003B4C8: BF800000
	s_nop 0                                                    // 00000003B4CC: BF800000
	s_nop 0                                                    // 00000003B4D0: BF800000
	s_nop 0                                                    // 00000003B4D4: BF800000
	s_nop 0                                                    // 00000003B4D8: BF800000
	s_nop 0                                                    // 00000003B4DC: BF800000
	s_nop 0                                                    // 00000003B4E0: BF800000
	s_nop 0                                                    // 00000003B4E4: BF800000
	s_nop 0                                                    // 00000003B4E8: BF800000
	s_nop 0                                                    // 00000003B4EC: BF800000
	s_nop 0                                                    // 00000003B4F0: BF800000
	s_nop 0                                                    // 00000003B4F4: BF800000
	s_nop 0                                                    // 00000003B4F8: BF800000
	s_nop 0                                                    // 00000003B4FC: BF800000

000000000003b500 <s_sqrt_f16_mul2>:
	s_clause 0x1                                               // 00000003B500: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003B504: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003B50C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003B514: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003B51C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003B520: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003B524: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003B528: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003B52C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003B530: 81050405
	s_wait_kmcnt 0x0                                           // 00000003B534: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003B538: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003B540: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003B544: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003B548: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003B54C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003B550: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003B558: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003B55C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003B560: D4C4007E 00020203
	s_cbranch_execz 17                                         // 00000003B568: BFA50011 <s_sqrt_f16_mul2+0xb0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003B56C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 00000003B574: BFC70000
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000003B578: EE050002 00010001 00000000
	s_wait_loadcnt 0x0                                         // 00000003B584: BFC00000
	v_readfirstlane_b32 s20, v1                                // 00000003B588: 7E280501
	s_mov_b32 s21, exec_lo                                     // 00000003B58C: BE95007E
	s_mov_b32 exec_lo, 0                                       // 00000003B590: BEFE0080
	v_s_sqrt_f16 s22, s20 mul:2                                // 00000003B594: D6890016 08000014
	s_mov_b32 exec_lo, s21                                     // 00000003B59C: BEFE0015
	v_mov_b32_e32 v1, s22                                      // 00000003B5A0: 7E020216
	global_store_b32 v0, v1, s[0:1] scale_offset               // 00000003B5A4: EE068000 00810000 00000000
	s_endpgm                                                   // 00000003B5B0: BFB00000
	s_nop 0                                                    // 00000003B5B4: BF800000
	s_nop 0                                                    // 00000003B5B8: BF800000
	s_nop 0                                                    // 00000003B5BC: BF800000
	s_nop 0                                                    // 00000003B5C0: BF800000
	s_nop 0                                                    // 00000003B5C4: BF800000
	s_nop 0                                                    // 00000003B5C8: BF800000
	s_nop 0                                                    // 00000003B5CC: BF800000
	s_nop 0                                                    // 00000003B5D0: BF800000
	s_nop 0                                                    // 00000003B5D4: BF800000
	s_nop 0                                                    // 00000003B5D8: BF800000
	s_nop 0                                                    // 00000003B5DC: BF800000
	s_nop 0                                                    // 00000003B5E0: BF800000
	s_nop 0                                                    // 00000003B5E4: BF800000
	s_nop 0                                                    // 00000003B5E8: BF800000
	s_nop 0                                                    // 00000003B5EC: BF800000
	s_nop 0                                                    // 00000003B5F0: BF800000
	s_nop 0                                                    // 00000003B5F4: BF800000
	s_nop 0                                                    // 00000003B5F8: BF800000
	s_nop 0                                                    // 00000003B5FC: BF800000

000000000003b600 <s_constants>:
	s_clause 0x1                                               // 00000003B600: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003B604: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003B60C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003B614: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003B61C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003B620: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003B624: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003B628: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003B62C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003B630: 81050405
	s_wait_kmcnt 0x0                                           // 00000003B634: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003B638: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003B640: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003B644: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003B648: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003B64C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003B650: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003B658: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003B65C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003B660: D4C4007E 00020203
	s_cbranch_execz 22                                         // 00000003B668: BFA50016 <s_constants+0xc4>
	s_load_b64 s[0:1], s[0:1], 0x0                             // 00000003B66C: F4002000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003B674: 3402009F
	s_wait_kmcnt 0x0                                           // 00000003B678: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003B67C: BF870001
	v_lshl_add_u64 v[4:5], v[0:1], 2, s[0:1]                   // 00000003B680: D6520004 00010500
	v_s_sqrt_f32 s20, 4.0                                      // 00000003B688: D6880014 000000F6
	v_s_rcp_f16 s21, 2.0                                       // 00000003B690: D6850015 000000F4
	v_s_log_f32 s22, null                                      // 00000003B698: D6820016 0000007C
	v_s_rsq_f32 s23, 0.5                                       // 00000003B6A0: D6860017 000000F0
	v_mov_b32_e32 v0, s20                                      // 00000003B6A8: 7E000214
	v_mov_b32_e32 v1, s21                                      // 00000003B6AC: 7E020215
	v_mov_b32_e32 v2, s22                                      // 00000003B6B0: 7E040216
	v_mov_b32_e32 v3, s23                                      // 00000003B6B4: 7E060217
	global_store_b128 v[4:5], v[0:3], off                      // 00000003B6B8: EE07407C 00000000 00000004
	s_endpgm                                                   // 00000003B6C4: BFB00000
	s_nop 0                                                    // 00000003B6C8: BF800000
	s_nop 0                                                    // 00000003B6CC: BF800000
	s_nop 0                                                    // 00000003B6D0: BF800000
	s_nop 0                                                    // 00000003B6D4: BF800000
	s_nop 0                                                    // 00000003B6D8: BF800000
	s_nop 0                                                    // 00000003B6DC: BF800000
	s_nop 0                                                    // 00000003B6E0: BF800000
	s_nop 0                                                    // 00000003B6E4: BF800000
	s_nop 0                                                    // 00000003B6E8: BF800000
	s_nop 0                                                    // 00000003B6EC: BF800000
	s_nop 0                                                    // 00000003B6F0: BF800000
	s_nop 0                                                    // 00000003B6F4: BF800000
	s_nop 0                                                    // 00000003B6F8: BF800000
	s_nop 0                                                    // 00000003B6FC: BF800000

000000000003b700 <cndmask_b16>:
	s_clause 0x1                                               // 00000003B700: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003B704: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003B70C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003B714: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003B71C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003B720: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003B724: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003B728: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003B72C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003B730: 81050405
	s_wait_kmcnt 0x0                                           // 00000003B734: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003B738: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003B740: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003B744: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003B748: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003B74C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003B750: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003B758: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003B75C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003B760: D4C4007E 00020203
	s_cbranch_execz 24                                         // 00000003B768: BFA50018 <cndmask_b16+0xcc>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003B76C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003B774: 3402009F
	s_wait_kmcnt 0x0                                           // 00000003B778: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003B77C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 00000003B780: D6520002 00090500
	s_clause 0x1                                               // 00000003B788: BF850001
	global_load_b64 v[4:5], v[2:3], off offset:12              // 00000003B78C: EE05407C 00000004 00000C02
	global_load_b64 v[6:7], v[2:3], off                        // 00000003B798: EE05407C 00000006 00000002
	s_wait_loadcnt 0x1                                         // 00000003B7A4: BFC00001
	v_and_b32_e32 v1, 1, v5                                    // 00000003B7A8: 36020A81
	s_wait_loadcnt 0x0                                         // 00000003B7AC: BFC00000
	v_cmp_ne_u32_e64 s20, 0, v1                                // 00000003B7B0: D44D0014 00020280
	v_cndmask_b16 v4, v6, v7, s20                              // 00000003B7B8: D65D0004 00520F06
	global_store_b32 v0, v4, s[0:1] scale_offset               // 00000003B7C0: EE068000 02010000 00000000
	s_endpgm                                                   // 00000003B7CC: BFB00000
	s_nop 0                                                    // 00000003B7D0: BF800000
	s_nop 0                                                    // 00000003B7D4: BF800000
	s_nop 0                                                    // 00000003B7D8: BF800000
	s_nop 0                                                    // 00000003B7DC: BF800000
	s_nop 0                                                    // 00000003B7E0: BF800000
	s_nop 0                                                    // 00000003B7E4: BF800000
	s_nop 0                                                    // 00000003B7E8: BF800000
	s_nop 0                                                    // 00000003B7EC: BF800000
	s_nop 0                                                    // 00000003B7F0: BF800000
	s_nop 0                                                    // 00000003B7F4: BF800000
	s_nop 0                                                    // 00000003B7F8: BF800000
	s_nop 0                                                    // 00000003B7FC: BF800000

000000000003b800 <cndmask_b16_mods>:
	s_clause 0x1                                               // 00000003B800: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003B804: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003B80C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003B814: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003B81C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003B820: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003B824: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003B828: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003B82C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003B830: 81050405
	s_wait_kmcnt 0x0                                           // 00000003B834: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003B838: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003B840: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003B844: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003B848: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003B84C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003B850: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003B858: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003B85C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003B860: D4C4007E 00020203
	s_cbranch_execz 24                                         // 00000003B868: BFA50018 <cndmask_b16_mods+0xcc>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003B86C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003B874: 3402009F
	s_wait_kmcnt 0x0                                           // 00000003B878: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003B87C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 00000003B880: D6520002 00090500
	s_clause 0x1                                               // 00000003B888: BF850001
	global_load_b64 v[4:5], v[2:3], off offset:12              // 00000003B88C: EE05407C 00000004 00000C02
	global_load_b64 v[6:7], v[2:3], off                        // 00000003B898: EE05407C 00000006 00000002
	s_wait_loadcnt 0x1                                         // 00000003B8A4: BFC00001
	v_and_b32_e32 v1, 1, v5                                    // 00000003B8A8: 36020A81
	s_wait_loadcnt 0x0                                         // 00000003B8AC: BFC00000
	v_cmp_ne_u32_e64 s20, 0, v1                                // 00000003B8B0: D44D0014 00020280
	v_cndmask_b16 v4, -v6, |v7|, s20                           // 00000003B8B8: D65D0204 20520F06
	global_store_b32 v0, v4, s[0:1] scale_offset               // 00000003B8C0: EE068000 02010000 00000000
	s_endpgm                                                   // 00000003B8CC: BFB00000
	s_nop 0                                                    // 00000003B8D0: BF800000
	s_nop 0                                                    // 00000003B8D4: BF800000
	s_nop 0                                                    // 00000003B8D8: BF800000
	s_nop 0                                                    // 00000003B8DC: BF800000
	s_nop 0                                                    // 00000003B8E0: BF800000
	s_nop 0                                                    // 00000003B8E4: BF800000
	s_nop 0                                                    // 00000003B8E8: BF800000
	s_nop 0                                                    // 00000003B8EC: BF800000
	s_nop 0                                                    // 00000003B8F0: BF800000
	s_nop 0                                                    // 00000003B8F4: BF800000
	s_nop 0                                                    // 00000003B8F8: BF800000
	s_nop 0                                                    // 00000003B8FC: BF800000

000000000003b900 <cndmask_b16_sel>:
	s_clause 0x1                                               // 00000003B900: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003B904: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003B90C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003B914: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003B91C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003B920: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003B924: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003B928: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003B92C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003B930: 81050405
	s_wait_kmcnt 0x0                                           // 00000003B934: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003B938: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003B940: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003B944: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003B948: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003B94C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003B950: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003B958: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003B95C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003B960: D4C4007E 00020203
	s_cbranch_execz 28                                         // 00000003B968: BFA5001C <cndmask_b16_sel+0xdc>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003B96C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003B974: 3402009F
	s_wait_kmcnt 0x0                                           // 00000003B978: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003B97C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 00000003B980: D6520002 00090500
	s_clause 0x1                                               // 00000003B988: BF850001
	global_load_b64 v[4:5], v[2:3], off offset:12              // 00000003B98C: EE05407C 00000004 00000C02
	global_load_b64 v[6:7], v[2:3], off                        // 00000003B998: EE05407C 00000006 00000002
	s_wait_loadcnt 0x1                                         // 00000003B9A4: BFC00001
	v_and_b32_e32 v1, 1, v5                                    // 00000003B9A8: 36020A81
	s_wait_loadcnt 0x0                                         // 00000003B9AC: BFC00000
	v_cmp_ne_u32_e64 s20, 0, v1                                // 00000003B9B0: D44D0014 00020280
	v_mov_b32_e32 v2, v6                                       // 00000003B9B8: 7E040306
	v_mov_b32_e32 v3, v7                                       // 00000003B9BC: 7E060307
	v_mov_b32_e32 v4, v4                                       // 00000003B9C0: 7E080304
	v_cndmask_b16 v4, v2, v3, s20                              // 00000003B9C4: D65D4804 00520702
	v_mov_b32_e32 v4, v4                                       // 00000003B9CC: 7E080304
	global_store_b32 v0, v4, s[0:1] scale_offset               // 00000003B9D0: EE068000 02010000 00000000
	s_endpgm                                                   // 00000003B9DC: BFB00000
	s_nop 0                                                    // 00000003B9E0: BF800000
	s_nop 0                                                    // 00000003B9E4: BF800000
	s_nop 0                                                    // 00000003B9E8: BF800000
	s_nop 0                                                    // 00000003B9EC: BF800000
	s_nop 0                                                    // 00000003B9F0: BF800000
	s_nop 0                                                    // 00000003B9F4: BF800000
	s_nop 0                                                    // 00000003B9F8: BF800000
	s_nop 0                                                    // 00000003B9FC: BF800000

000000000003ba00 <permlane_down>:
	s_clause 0x1                                               // 00000003BA00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003BA04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003BA0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003BA14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003BA1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003BA20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003BA24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003BA28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003BA2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003BA30: 81050405
	s_wait_kmcnt 0x0                                           // 00000003BA34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003BA38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003BA40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003BA44: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003BA48: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003BA4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003BA50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003BA58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003BA5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003BA60: D4C4007E 00020203
	s_cbranch_execz 34                                         // 00000003BA68: BFA50022 <permlane_down+0xf4>
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000003BA6C: F4004100 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003BA74: 3402009F
	s_wait_xcnt 0x0                                            // 00000003BA78: BFC50000
	s_load_b64 s[0:1], s[0:1], 0x10                            // 00000003BA7C: F4002000 F8000010
	s_wait_kmcnt 0x0                                           // 00000003BA84: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003BA88: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[6:7]                   // 00000003BA8C: D6520002 00190500
	s_clause 0x1                                               // 00000003BA94: BF850001
	global_load_b64 v[4:5], v[2:3], off offset:12              // 00000003BA98: EE05407C 00000004 00000C02
	global_load_b32 v1, v0, s[6:7] scale_offset                // 00000003BAA4: EE050006 00010001 00000000
	s_load_b32 s0, s[0:1], 0x0                                 // 00000003BAB0: F4000000 F8000000
	s_wait_kmcnt 0x0                                           // 00000003BAB8: BFC70000
	s_and_b32 s1, s0, 0xffff                                   // 00000003BABC: 8B01FF00 0000FFFF
	s_lshr_b32 s0, s0, 16                                      // 00000003BAC4: 85009000
	s_wait_loadcnt 0x1                                         // 00000003BAC8: BFC00001
	v_and_b32_e32 v2, 1, v5                                    // 00000003BACC: 36040A81
	s_wait_loadcnt 0x0                                         // 00000003BAD0: BFC00000
	v_cmp_ne_u32_e32 vcc_lo, 0, v2                             // 00000003BAD4: 7C9A0480
	s_and_saveexec_b32 s20, vcc_lo                             // 00000003BAD8: BE94206A
	v_permlane_down_b32 v4, v1, s1, s0                         // 00000003BADC: D6720004 00000301
	s_mov_b32 exec_lo, s20                                     // 00000003BAE4: BEFE0014
	global_store_b32 v0, v4, s[4:5] scale_offset               // 00000003BAE8: EE068004 02010000 00000000
	s_endpgm                                                   // 00000003BAF4: BFB00000
	s_nop 0                                                    // 00000003BAF8: BF800000
	s_nop 0                                                    // 00000003BAFC: BF800000

000000000003bb00 <permlane_xor>:
	s_clause 0x1                                               // 00000003BB00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003BB04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003BB0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003BB14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003BB1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003BB20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003BB24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003BB28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003BB2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003BB30: 81050405
	s_wait_kmcnt 0x0                                           // 00000003BB34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003BB38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003BB40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003BB44: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003BB48: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003BB4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003BB50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003BB58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003BB5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003BB60: D4C4007E 00020203
	s_cbranch_execz 34                                         // 00000003BB68: BFA50022 <permlane_xor+0xf4>
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000003BB6C: F4004100 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003BB74: 3402009F
	s_wait_xcnt 0x0                                            // 00000003BB78: BFC50000
	s_load_b64 s[0:1], s[0:1], 0x10                            // 00000003BB7C: F4002000 F8000010
	s_wait_kmcnt 0x0                                           // 00000003BB84: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003BB88: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[6:7]                   // 00000003BB8C: D6520002 00190500
	s_clause 0x1                                               // 00000003BB94: BF850001
	global_load_b64 v[4:5], v[2:3], off offset:12              // 00000003BB98: EE05407C 00000004 00000C02
	global_load_b32 v1, v0, s[6:7] scale_offset                // 00000003BBA4: EE050006 00010001 00000000
	s_load_b32 s0, s[0:1], 0x0                                 // 00000003BBB0: F4000000 F8000000
	s_wait_kmcnt 0x0                                           // 00000003BBB8: BFC70000
	s_and_b32 s1, s0, 0xffff                                   // 00000003BBBC: 8B01FF00 0000FFFF
	s_lshr_b32 s0, s0, 16                                      // 00000003BBC4: 85009000
	s_wait_loadcnt 0x1                                         // 00000003BBC8: BFC00001
	v_and_b32_e32 v2, 1, v5                                    // 00000003BBCC: 36040A81
	s_wait_loadcnt 0x0                                         // 00000003BBD0: BFC00000
	v_cmp_ne_u32_e32 vcc_lo, 0, v2                             // 00000003BBD4: 7C9A0480
	s_and_saveexec_b32 s20, vcc_lo                             // 00000003BBD8: BE94206A
	v_permlane_xor_b32 v4, v1, s1, s0                          // 00000003BBDC: D6730004 00000301
	s_mov_b32 exec_lo, s20                                     // 00000003BBE4: BEFE0014
	global_store_b32 v0, v4, s[4:5] scale_offset               // 00000003BBE8: EE068004 02010000 00000000
	s_endpgm                                                   // 00000003BBF4: BFB00000
	s_nop 0                                                    // 00000003BBF8: BF800000
	s_nop 0                                                    // 00000003BBFC: BF800000

000000000003bc00 <permlane_idx_gen>:
	s_clause 0x1                                               // 00000003BC00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003BC04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003BC0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003BC14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003BC1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003BC20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003BC24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003BC28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003BC2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003BC30: 81050405
	s_wait_kmcnt 0x0                                           // 00000003BC34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003BC38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003BC40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003BC44: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003BC48: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003BC4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003BC50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003BC58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003BC5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003BC60: D4C4007E 00020203
	s_cbranch_execz 18                                         // 00000003BC68: BFA50012 <permlane_idx_gen+0xb4>
	s_clause 0x1                                               // 00000003BC6C: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000003BC70: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000003BC78: F4002080 F8000010
	s_wait_kmcnt 0x0                                           // 00000003BC80: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 00000003BC84: EE050006 00010001 00000000
	s_load_b32 s0, s[2:3], 0x0                                 // 00000003BC90: F4000001 F8000000
	s_wait_loadcnt 0x0                                         // 00000003BC98: BFC00000
	s_wait_kmcnt 0x0                                           // 00000003BC9C: BFC70000
	v_permlane_idx_gen_b32 v1, v1, s0                          // 00000003BCA0: D7140001 00000101
	global_store_b32 v0, v1, s[4:5] scale_offset               // 00000003BCA8: EE068004 00810000 00000000
	s_endpgm                                                   // 00000003BCB4: BFB00000
	s_nop 0                                                    // 00000003BCB8: BF800000
	s_nop 0                                                    // 00000003BCBC: BF800000
	s_nop 0                                                    // 00000003BCC0: BF800000
	s_nop 0                                                    // 00000003BCC4: BF800000
	s_nop 0                                                    // 00000003BCC8: BF800000
	s_nop 0                                                    // 00000003BCCC: BF800000
	s_nop 0                                                    // 00000003BCD0: BF800000
	s_nop 0                                                    // 00000003BCD4: BF800000
	s_nop 0                                                    // 00000003BCD8: BF800000
	s_nop 0                                                    // 00000003BCDC: BF800000
	s_nop 0                                                    // 00000003BCE0: BF800000
	s_nop 0                                                    // 00000003BCE4: BF800000
	s_nop 0                                                    // 00000003BCE8: BF800000
	s_nop 0                                                    // 00000003BCEC: BF800000
	s_nop 0                                                    // 00000003BCF0: BF800000
	s_nop 0                                                    // 00000003BCF4: BF800000
	s_nop 0                                                    // 00000003BCF8: BF800000
	s_nop 0                                                    // 00000003BCFC: BF800000

000000000003bd00 <perm_dpp>:
	s_clause 0x1                                               // 00000003BD00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003BD04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003BD0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003BD14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003BD1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003BD20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003BD24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003BD28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003BD2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003BD30: 81050405
	s_wait_kmcnt 0x0                                           // 00000003BD34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003BD38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003BD40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003BD44: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003BD48: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003BD4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003BD50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003BD58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003BD5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003BD60: D4C4007E 00020203
	s_cbranch_execz 17                                         // 00000003BD68: BFA50011 <perm_dpp+0xb0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003BD6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003BD74: 3402009F
	s_wait_kmcnt 0x0                                           // 00000003BD78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003BD7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 00000003BD80: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 00000003BD88: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 00000003BD94: BFC00000
	v_perm_b32_e64_dpp v5, v2, v3, v4 quad_perm:[3,2,1,0] row_mask:0xf bank_mask:0xf// 00000003BD98: D6440005 041206FA FF001B02
	global_store_b32 v0, v5, s[0:1] scale_offset               // 00000003BDA4: EE068000 02810000 00000000
	s_endpgm                                                   // 00000003BDB0: BFB00000
	s_nop 0                                                    // 00000003BDB4: BF800000
	s_nop 0                                                    // 00000003BDB8: BF800000
	s_nop 0                                                    // 00000003BDBC: BF800000
	s_nop 0                                                    // 00000003BDC0: BF800000
	s_nop 0                                                    // 00000003BDC4: BF800000
	s_nop 0                                                    // 00000003BDC8: BF800000
	s_nop 0                                                    // 00000003BDCC: BF800000
	s_nop 0                                                    // 00000003BDD0: BF800000
	s_nop 0                                                    // 00000003BDD4: BF800000
	s_nop 0                                                    // 00000003BDD8: BF800000
	s_nop 0                                                    // 00000003BDDC: BF800000
	s_nop 0                                                    // 00000003BDE0: BF800000
	s_nop 0                                                    // 00000003BDE4: BF800000
	s_nop 0                                                    // 00000003BDE8: BF800000
	s_nop 0                                                    // 00000003BDEC: BF800000
	s_nop 0                                                    // 00000003BDF0: BF800000
	s_nop 0                                                    // 00000003BDF4: BF800000
	s_nop 0                                                    // 00000003BDF8: BF800000
	s_nop 0                                                    // 00000003BDFC: BF800000

000000000003be00 <perm_dpp8>:
	s_clause 0x1                                               // 00000003BE00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003BE04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003BE0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003BE14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003BE1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003BE20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003BE24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003BE28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003BE2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003BE30: 81050405
	s_wait_kmcnt 0x0                                           // 00000003BE34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003BE38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003BE40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003BE44: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003BE48: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003BE4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003BE50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003BE58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003BE5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003BE60: D4C4007E 00020203
	s_cbranch_execz 17                                         // 00000003BE68: BFA50011 <perm_dpp8+0xb0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003BE6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003BE74: 3402009F
	s_wait_kmcnt 0x0                                           // 00000003BE78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003BE7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 00000003BE80: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 00000003BE88: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 00000003BE94: BFC00000
	v_perm_b32_e64_dpp v5, v2, v3, v4 dpp8:[7,6,5,4,3,2,1,0]   // 00000003BE98: D6440005 041206E9 05397702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 00000003BEA4: EE068000 02810000 00000000
	s_endpgm                                                   // 00000003BEB0: BFB00000
	s_nop 0                                                    // 00000003BEB4: BF800000
	s_nop 0                                                    // 00000003BEB8: BF800000
	s_nop 0                                                    // 00000003BEBC: BF800000
	s_nop 0                                                    // 00000003BEC0: BF800000
	s_nop 0                                                    // 00000003BEC4: BF800000
	s_nop 0                                                    // 00000003BEC8: BF800000
	s_nop 0                                                    // 00000003BECC: BF800000
	s_nop 0                                                    // 00000003BED0: BF800000
	s_nop 0                                                    // 00000003BED4: BF800000
	s_nop 0                                                    // 00000003BED8: BF800000
	s_nop 0                                                    // 00000003BEDC: BF800000
	s_nop 0                                                    // 00000003BEE0: BF800000
	s_nop 0                                                    // 00000003BEE4: BF800000
	s_nop 0                                                    // 00000003BEE8: BF800000
	s_nop 0                                                    // 00000003BEEC: BF800000
	s_nop 0                                                    // 00000003BEF0: BF800000
	s_nop 0                                                    // 00000003BEF4: BF800000
	s_nop 0                                                    // 00000003BEF8: BF800000
	s_nop 0                                                    // 00000003BEFC: BF800000

000000000003bf00 <bitop3_dpp>:
	s_clause 0x1                                               // 00000003BF00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003BF04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003BF0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003BF14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003BF1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003BF20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003BF24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003BF28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003BF2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003BF30: 81050405
	s_wait_kmcnt 0x0                                           // 00000003BF34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003BF38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003BF40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003BF44: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003BF48: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003BF4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003BF50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003BF58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003BF5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003BF60: D4C4007E 00020203
	s_cbranch_execz 17                                         // 00000003BF68: BFA50011 <bitop3_dpp+0xb0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003BF6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003BF74: 3402009F
	s_wait_kmcnt 0x0                                           // 00000003BF78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003BF7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 00000003BF80: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 00000003BF88: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 00000003BF94: BFC00000
	v_bitop3_b32_e64_dpp v5, v2, v3, v4 bitop3:0xe8 row_shr:1 row_mask:0xf bank_mask:0xf// 00000003BF98: D6340505 1C1206FA FF011102
	global_store_b32 v0, v5, s[0:1] scale_offset               // 00000003BFA4: EE068000 02810000 00000000
	s_endpgm                                                   // 00000003BFB0: BFB00000
	s_nop 0                                                    // 00000003BFB4: BF800000
	s_nop 0                                                    // 00000003BFB8: BF800000
	s_nop 0                                                    // 00000003BFBC: BF800000
	s_nop 0                                                    // 00000003BFC0: BF800000
	s_nop 0                                                    // 00000003BFC4: BF800000
	s_nop 0                                                    // 00000003BFC8: BF800000
	s_nop 0                                                    // 00000003BFCC: BF800000
	s_nop 0                                                    // 00000003BFD0: BF800000
	s_nop 0                                                    // 00000003BFD4: BF800000
	s_nop 0                                                    // 00000003BFD8: BF800000
	s_nop 0                                                    // 00000003BFDC: BF800000
	s_nop 0                                                    // 00000003BFE0: BF800000
	s_nop 0                                                    // 00000003BFE4: BF800000
	s_nop 0                                                    // 00000003BFE8: BF800000
	s_nop 0                                                    // 00000003BFEC: BF800000
	s_nop 0                                                    // 00000003BFF0: BF800000
	s_nop 0                                                    // 00000003BFF4: BF800000
	s_nop 0                                                    // 00000003BFF8: BF800000
	s_nop 0                                                    // 00000003BFFC: BF800000

000000000003c000 <bitop3_dpp_masks>:
	s_clause 0x1                                               // 00000003C000: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003C004: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003C00C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003C014: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003C01C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003C020: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003C024: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003C028: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003C02C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003C030: 81050405
	s_wait_kmcnt 0x0                                           // 00000003C034: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003C038: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003C040: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003C044: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003C048: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003C04C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003C050: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003C058: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003C05C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003C060: D4C4007E 00020203
	s_cbranch_execz 17                                         // 00000003C068: BFA50011 <bitop3_dpp_masks+0xb0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003C06C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003C074: 3402009F
	s_wait_kmcnt 0x0                                           // 00000003C078: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003C07C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 00000003C080: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 00000003C088: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 00000003C094: BFC00000
	v_bitop3_b32_e64_dpp v5, v2, v3, v4 bitop3:0x96 row_shr:1 row_mask:0x2 bank_mask:0xd bound_ctrl:1// 00000003C098: D6340205 D41206FA 2D091102
	global_store_b32 v0, v5, s[0:1] scale_offset               // 00000003C0A4: EE068000 02810000 00000000
	s_endpgm                                                   // 00000003C0B0: BFB00000
	s_nop 0                                                    // 00000003C0B4: BF800000
	s_nop 0                                                    // 00000003C0B8: BF800000
	s_nop 0                                                    // 00000003C0BC: BF800000
	s_nop 0                                                    // 00000003C0C0: BF800000
	s_nop 0                                                    // 00000003C0C4: BF800000
	s_nop 0                                                    // 00000003C0C8: BF800000
	s_nop 0                                                    // 00000003C0CC: BF800000
	s_nop 0                                                    // 00000003C0D0: BF800000
	s_nop 0                                                    // 00000003C0D4: BF800000
	s_nop 0                                                    // 00000003C0D8: BF800000
	s_nop 0                                                    // 00000003C0DC: BF800000
	s_nop 0                                                    // 00000003C0E0: BF800000
	s_nop 0                                                    // 00000003C0E4: BF800000
	s_nop 0                                                    // 00000003C0E8: BF800000
	s_nop 0                                                    // 00000003C0EC: BF800000
	s_nop 0                                                    // 00000003C0F0: BF800000
	s_nop 0                                                    // 00000003C0F4: BF800000
	s_nop 0                                                    // 00000003C0F8: BF800000
	s_nop 0                                                    // 00000003C0FC: BF800000

000000000003c100 <bitop3_b16_sel>:
	s_clause 0x1                                               // 00000003C100: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003C104: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003C10C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003C114: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003C11C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003C120: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003C124: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003C128: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003C12C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003C130: 81050405
	s_wait_kmcnt 0x0                                           // 00000003C134: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003C138: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003C140: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003C144: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003C148: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003C14C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003C150: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003C158: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003C15C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003C160: D4C4007E 00020203
	s_cbranch_execz 16                                         // 00000003C168: BFA50010 <bitop3_b16_sel+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003C16C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003C174: 3402009F
	s_wait_kmcnt 0x0                                           // 00000003C178: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003C17C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 00000003C180: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 00000003C188: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 00000003C194: BFC00000
	v_bitop3_b16 v5, v2, v3, v4 bitop3:0x96 op_sel:[1,0,1,1]   // 00000003C198: D6336A05 D4120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 00000003C1A0: EE068000 02810000 00000000
	s_endpgm                                                   // 00000003C1AC: BFB00000
	s_nop 0                                                    // 00000003C1B0: BF800000
	s_nop 0                                                    // 00000003C1B4: BF800000
	s_nop 0                                                    // 00000003C1B8: BF800000
	s_nop 0                                                    // 00000003C1BC: BF800000
	s_nop 0                                                    // 00000003C1C0: BF800000
	s_nop 0                                                    // 00000003C1C4: BF800000
	s_nop 0                                                    // 00000003C1C8: BF800000
	s_nop 0                                                    // 00000003C1CC: BF800000
	s_nop 0                                                    // 00000003C1D0: BF800000
	s_nop 0                                                    // 00000003C1D4: BF800000
	s_nop 0                                                    // 00000003C1D8: BF800000
	s_nop 0                                                    // 00000003C1DC: BF800000
	s_nop 0                                                    // 00000003C1E0: BF800000
	s_nop 0                                                    // 00000003C1E4: BF800000
	s_nop 0                                                    // 00000003C1E8: BF800000
	s_nop 0                                                    // 00000003C1EC: BF800000
	s_nop 0                                                    // 00000003C1F0: BF800000
	s_nop 0                                                    // 00000003C1F4: BF800000
	s_nop 0                                                    // 00000003C1F8: BF800000
	s_nop 0                                                    // 00000003C1FC: BF800000

000000000003c200 <bitop3_b16_dpp8>:
	s_clause 0x1                                               // 00000003C200: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003C204: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003C20C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003C214: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003C21C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003C220: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003C224: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003C228: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003C22C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003C230: 81050405
	s_wait_kmcnt 0x0                                           // 00000003C234: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003C238: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003C240: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003C244: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003C248: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003C24C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003C250: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003C258: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003C25C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003C260: D4C4007E 00020203
	s_cbranch_execz 17                                         // 00000003C268: BFA50011 <bitop3_b16_dpp8+0xb0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003C26C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003C274: 3402009F
	s_wait_kmcnt 0x0                                           // 00000003C278: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003C27C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 00000003C280: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 00000003C288: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 00000003C294: BFC00000
	v_bitop3_b16_e64_dpp v5, v2, v3, v4 bitop3:0x6c dpp8:[1,0,3,2,5,4,7,6]// 00000003C298: D6330505 8C1206E9 DE54C102
	global_store_b32 v0, v5, s[0:1] scale_offset               // 00000003C2A4: EE068000 02810000 00000000
	s_endpgm                                                   // 00000003C2B0: BFB00000
	s_nop 0                                                    // 00000003C2B4: BF800000
	s_nop 0                                                    // 00000003C2B8: BF800000
	s_nop 0                                                    // 00000003C2BC: BF800000
	s_nop 0                                                    // 00000003C2C0: BF800000
	s_nop 0                                                    // 00000003C2C4: BF800000
	s_nop 0                                                    // 00000003C2C8: BF800000
	s_nop 0                                                    // 00000003C2CC: BF800000
	s_nop 0                                                    // 00000003C2D0: BF800000
	s_nop 0                                                    // 00000003C2D4: BF800000
	s_nop 0                                                    // 00000003C2D8: BF800000
	s_nop 0                                                    // 00000003C2DC: BF800000
	s_nop 0                                                    // 00000003C2E0: BF800000
	s_nop 0                                                    // 00000003C2E4: BF800000
	s_nop 0                                                    // 00000003C2E8: BF800000
	s_nop 0                                                    // 00000003C2EC: BF800000
	s_nop 0                                                    // 00000003C2F0: BF800000
	s_nop 0                                                    // 00000003C2F4: BF800000
	s_nop 0                                                    // 00000003C2F8: BF800000
	s_nop 0                                                    // 00000003C2FC: BF800000

000000000003c300 <fma_mix_f32_bf16>:
	s_clause 0x1                                               // 00000003C300: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003C304: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003C30C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003C314: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003C31C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003C320: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003C324: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003C328: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003C32C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003C330: 81050405
	s_wait_kmcnt 0x0                                           // 00000003C334: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003C338: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003C340: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003C344: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003C348: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003C34C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003C350: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003C358: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003C35C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003C360: D4C4007E 00020203
	s_cbranch_execz 16                                         // 00000003C368: BFA50010 <fma_mix_f32_bf16+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003C36C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003C374: 3402009F
	s_wait_kmcnt 0x0                                           // 00000003C378: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003C37C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 00000003C380: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 00000003C388: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 00000003C394: BFC00000
	v_fma_mix_f32_bf16 v5, v2, -v3, v4 op_sel:[1,0,0] op_sel_hi:[1,1,0]// 00000003C398: CC3D0805 5C120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 00000003C3A0: EE068000 02810000 00000000
	s_endpgm                                                   // 00000003C3AC: BFB00000
	s_nop 0                                                    // 00000003C3B0: BF800000
	s_nop 0                                                    // 00000003C3B4: BF800000
	s_nop 0                                                    // 00000003C3B8: BF800000
	s_nop 0                                                    // 00000003C3BC: BF800000
	s_nop 0                                                    // 00000003C3C0: BF800000
	s_nop 0                                                    // 00000003C3C4: BF800000
	s_nop 0                                                    // 00000003C3C8: BF800000
	s_nop 0                                                    // 00000003C3CC: BF800000
	s_nop 0                                                    // 00000003C3D0: BF800000
	s_nop 0                                                    // 00000003C3D4: BF800000
	s_nop 0                                                    // 00000003C3D8: BF800000
	s_nop 0                                                    // 00000003C3DC: BF800000
	s_nop 0                                                    // 00000003C3E0: BF800000
	s_nop 0                                                    // 00000003C3E4: BF800000
	s_nop 0                                                    // 00000003C3E8: BF800000
	s_nop 0                                                    // 00000003C3EC: BF800000
	s_nop 0                                                    // 00000003C3F0: BF800000
	s_nop 0                                                    // 00000003C3F4: BF800000
	s_nop 0                                                    // 00000003C3F8: BF800000
	s_nop 0                                                    // 00000003C3FC: BF800000

000000000003c400 <fma_mixlo_bf16>:
	s_clause 0x1                                               // 00000003C400: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003C404: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003C40C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003C414: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003C41C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003C420: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003C424: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003C428: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003C42C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003C430: 81050405
	s_wait_kmcnt 0x0                                           // 00000003C434: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003C438: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003C440: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003C444: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003C448: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003C44C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003C450: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003C458: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003C45C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003C460: D4C4007E 00020203
	s_cbranch_execz 16                                         // 00000003C468: BFA50010 <fma_mixlo_bf16+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003C46C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003C474: 3402009F
	s_wait_kmcnt 0x0                                           // 00000003C478: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003C47C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 00000003C480: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 00000003C488: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 00000003C494: BFC00000
	v_fma_mixlo_bf16 v5, |v2|, v3, v4 op_sel_hi:[1,1,1]        // 00000003C498: CC3E4105 1C120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 00000003C4A0: EE068000 02810000 00000000
	s_endpgm                                                   // 00000003C4AC: BFB00000
	s_nop 0                                                    // 00000003C4B0: BF800000
	s_nop 0                                                    // 00000003C4B4: BF800000
	s_nop 0                                                    // 00000003C4B8: BF800000
	s_nop 0                                                    // 00000003C4BC: BF800000
	s_nop 0                                                    // 00000003C4C0: BF800000
	s_nop 0                                                    // 00000003C4C4: BF800000
	s_nop 0                                                    // 00000003C4C8: BF800000
	s_nop 0                                                    // 00000003C4CC: BF800000
	s_nop 0                                                    // 00000003C4D0: BF800000
	s_nop 0                                                    // 00000003C4D4: BF800000
	s_nop 0                                                    // 00000003C4D8: BF800000
	s_nop 0                                                    // 00000003C4DC: BF800000
	s_nop 0                                                    // 00000003C4E0: BF800000
	s_nop 0                                                    // 00000003C4E4: BF800000
	s_nop 0                                                    // 00000003C4E8: BF800000
	s_nop 0                                                    // 00000003C4EC: BF800000
	s_nop 0                                                    // 00000003C4F0: BF800000
	s_nop 0                                                    // 00000003C4F4: BF800000
	s_nop 0                                                    // 00000003C4F8: BF800000
	s_nop 0                                                    // 00000003C4FC: BF800000

000000000003c500 <fma_mixhi_bf16>:
	s_clause 0x1                                               // 00000003C500: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003C504: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003C50C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003C514: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003C51C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003C520: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003C524: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003C528: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003C52C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003C530: 81050405
	s_wait_kmcnt 0x0                                           // 00000003C534: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003C538: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003C540: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003C544: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003C548: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003C54C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003C550: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003C558: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003C55C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003C560: D4C4007E 00020203
	s_cbranch_execz 16                                         // 00000003C568: BFA50010 <fma_mixhi_bf16+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003C56C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003C574: 3402009F
	s_wait_kmcnt 0x0                                           // 00000003C578: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003C57C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 00000003C580: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 00000003C588: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 00000003C594: BFC00000
	v_fma_mixhi_bf16 v5, v2, v3, v4 op_sel:[0,1,1] op_sel_hi:[1,1,1] clamp// 00000003C598: CC3FF005 1C120702
	global_store_b32 v0, v5, s[0:1] scale_offset               // 00000003C5A0: EE068000 02810000 00000000
	s_endpgm                                                   // 00000003C5AC: BFB00000
	s_nop 0                                                    // 00000003C5B0: BF800000
	s_nop 0                                                    // 00000003C5B4: BF800000
	s_nop 0                                                    // 00000003C5B8: BF800000
	s_nop 0                                                    // 00000003C5BC: BF800000
	s_nop 0                                                    // 00000003C5C0: BF800000
	s_nop 0                                                    // 00000003C5C4: BF800000
	s_nop 0                                                    // 00000003C5C8: BF800000
	s_nop 0                                                    // 00000003C5CC: BF800000
	s_nop 0                                                    // 00000003C5D0: BF800000
	s_nop 0                                                    // 00000003C5D4: BF800000
	s_nop 0                                                    // 00000003C5D8: BF800000
	s_nop 0                                                    // 00000003C5DC: BF800000
	s_nop 0                                                    // 00000003C5E0: BF800000
	s_nop 0                                                    // 00000003C5E4: BF800000
	s_nop 0                                                    // 00000003C5E8: BF800000
	s_nop 0                                                    // 00000003C5EC: BF800000
	s_nop 0                                                    // 00000003C5F0: BF800000
	s_nop 0                                                    // 00000003C5F4: BF800000
	s_nop 0                                                    // 00000003C5F8: BF800000
	s_nop 0                                                    // 00000003C5FC: BF800000

000000000003c600 <fma_mix_f32_bf16_const>:
	s_clause 0x1                                               // 00000003C600: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003C604: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003C60C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003C614: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003C61C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003C620: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003C624: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003C628: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003C62C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003C630: 81050405
	s_wait_kmcnt 0x0                                           // 00000003C634: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003C638: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003C640: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003C644: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003C648: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003C64C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003C650: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003C658: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003C65C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003C660: D4C4007E 00020203
	s_cbranch_execz 16                                         // 00000003C668: BFA50010 <fma_mix_f32_bf16_const+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003C66C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003C674: 3402009F
	s_wait_kmcnt 0x0                                           // 00000003C678: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003C67C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 00000003C680: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 00000003C688: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 00000003C694: BFC00000
	v_fma_mix_f32_bf16 v5, 2.0, v3, v4 op_sel:[1,0,0] op_sel_hi:[1,1,0]// 00000003C698: CC3D0805 1C1206F4
	global_store_b32 v0, v5, s[0:1] scale_offset               // 00000003C6A0: EE068000 02810000 00000000
	s_endpgm                                                   // 00000003C6AC: BFB00000
	s_nop 0                                                    // 00000003C6B0: BF800000
	s_nop 0                                                    // 00000003C6B4: BF800000
	s_nop 0                                                    // 00000003C6B8: BF800000
	s_nop 0                                                    // 00000003C6BC: BF800000
	s_nop 0                                                    // 00000003C6C0: BF800000
	s_nop 0                                                    // 00000003C6C4: BF800000
	s_nop 0                                                    // 00000003C6C8: BF800000
	s_nop 0                                                    // 00000003C6CC: BF800000
	s_nop 0                                                    // 00000003C6D0: BF800000
	s_nop 0                                                    // 00000003C6D4: BF800000
	s_nop 0                                                    // 00000003C6D8: BF800000
	s_nop 0                                                    // 00000003C6DC: BF800000
	s_nop 0                                                    // 00000003C6E0: BF800000
	s_nop 0                                                    // 00000003C6E4: BF800000
	s_nop 0                                                    // 00000003C6E8: BF800000
	s_nop 0                                                    // 00000003C6EC: BF800000
	s_nop 0                                                    // 00000003C6F0: BF800000
	s_nop 0                                                    // 00000003C6F4: BF800000
	s_nop 0                                                    // 00000003C6F8: BF800000
	s_nop 0                                                    // 00000003C6FC: BF800000

000000000003c700 <fma_mixlo_bf16_const>:
	s_clause 0x1                                               // 00000003C700: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003C704: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003C70C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003C714: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003C71C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003C720: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003C724: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003C728: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003C72C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003C730: 81050405
	s_wait_kmcnt 0x0                                           // 00000003C734: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003C738: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003C740: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003C744: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003C748: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003C74C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003C750: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003C758: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003C75C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003C760: D4C4007E 00020203
	s_cbranch_execz 16                                         // 00000003C768: BFA50010 <fma_mixlo_bf16_const+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003C76C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003C774: 3402009F
	s_wait_kmcnt 0x0                                           // 00000003C778: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003C77C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 00000003C780: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 00000003C788: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 00000003C794: BFC00000
	v_fma_mixlo_bf16 v5, -0.5, v3, v4 op_sel_hi:[1,1,1]        // 00000003C798: CC3E4005 1C1206F1
	global_store_b32 v0, v5, s[0:1] scale_offset               // 00000003C7A0: EE068000 02810000 00000000
	s_endpgm                                                   // 00000003C7AC: BFB00000
	s_nop 0                                                    // 00000003C7B0: BF800000
	s_nop 0                                                    // 00000003C7B4: BF800000
	s_nop 0                                                    // 00000003C7B8: BF800000
	s_nop 0                                                    // 00000003C7BC: BF800000
	s_nop 0                                                    // 00000003C7C0: BF800000
	s_nop 0                                                    // 00000003C7C4: BF800000
	s_nop 0                                                    // 00000003C7C8: BF800000
	s_nop 0                                                    // 00000003C7CC: BF800000
	s_nop 0                                                    // 00000003C7D0: BF800000
	s_nop 0                                                    // 00000003C7D4: BF800000
	s_nop 0                                                    // 00000003C7D8: BF800000
	s_nop 0                                                    // 00000003C7DC: BF800000
	s_nop 0                                                    // 00000003C7E0: BF800000
	s_nop 0                                                    // 00000003C7E4: BF800000
	s_nop 0                                                    // 00000003C7E8: BF800000
	s_nop 0                                                    // 00000003C7EC: BF800000
	s_nop 0                                                    // 00000003C7F0: BF800000
	s_nop 0                                                    // 00000003C7F4: BF800000
	s_nop 0                                                    // 00000003C7F8: BF800000
	s_nop 0                                                    // 00000003C7FC: BF800000

000000000003c800 <fma_mixhi_bf16_null>:
	s_clause 0x1                                               // 00000003C800: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003C804: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003C80C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003C814: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003C81C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003C820: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003C824: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003C828: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003C82C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003C830: 81050405
	s_wait_kmcnt 0x0                                           // 00000003C834: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003C838: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003C840: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003C844: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003C848: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003C84C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003C850: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003C858: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003C85C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003C860: D4C4007E 00020203
	s_cbranch_execz 16                                         // 00000003C868: BFA50010 <fma_mixhi_bf16_null+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003C86C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003C874: 3402009F
	s_wait_kmcnt 0x0                                           // 00000003C878: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003C87C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 00000003C880: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 00000003C888: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 00000003C894: BFC00000
	v_fma_mixhi_bf16 v5, null, v3, v4 op_sel_hi:[1,1,1]        // 00000003C898: CC3F4005 1C12067C
	global_store_b32 v0, v5, s[0:1] scale_offset               // 00000003C8A0: EE068000 02810000 00000000
	s_endpgm                                                   // 00000003C8AC: BFB00000
	s_nop 0                                                    // 00000003C8B0: BF800000
	s_nop 0                                                    // 00000003C8B4: BF800000
	s_nop 0                                                    // 00000003C8B8: BF800000
	s_nop 0                                                    // 00000003C8BC: BF800000
	s_nop 0                                                    // 00000003C8C0: BF800000
	s_nop 0                                                    // 00000003C8C4: BF800000
	s_nop 0                                                    // 00000003C8C8: BF800000
	s_nop 0                                                    // 00000003C8CC: BF800000
	s_nop 0                                                    // 00000003C8D0: BF800000
	s_nop 0                                                    // 00000003C8D4: BF800000
	s_nop 0                                                    // 00000003C8D8: BF800000
	s_nop 0                                                    // 00000003C8DC: BF800000
	s_nop 0                                                    // 00000003C8E0: BF800000
	s_nop 0                                                    // 00000003C8E4: BF800000
	s_nop 0                                                    // 00000003C8E8: BF800000
	s_nop 0                                                    // 00000003C8EC: BF800000
	s_nop 0                                                    // 00000003C8F0: BF800000
	s_nop 0                                                    // 00000003C8F4: BF800000
	s_nop 0                                                    // 00000003C8F8: BF800000
	s_nop 0                                                    // 00000003C8FC: BF800000

000000000003c900 <fma_mixhi_bf16_const_hi>:
	s_clause 0x1                                               // 00000003C900: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003C904: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003C90C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003C914: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003C91C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003C920: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003C924: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003C928: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003C92C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003C930: 81050405
	s_wait_kmcnt 0x0                                           // 00000003C934: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003C938: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003C940: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003C944: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003C948: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003C94C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003C950: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003C958: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003C95C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003C960: D4C4007E 00020203
	s_cbranch_execz 16                                         // 00000003C968: BFA50010 <fma_mixhi_bf16_const_hi+0xac>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003C96C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003C974: 3402009F
	s_wait_kmcnt 0x0                                           // 00000003C978: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003C97C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 00000003C980: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 00000003C988: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 00000003C994: BFC00000
	v_fma_mixhi_bf16 v5, v2, -4.0, v4 op_sel:[0,1,0] op_sel_hi:[1,1,1]// 00000003C998: CC3F5005 1C11EF02
	global_store_b32 v0, v5, s[0:1] scale_offset               // 00000003C9A0: EE068000 02810000 00000000
	s_endpgm                                                   // 00000003C9AC: BFB00000
	s_nop 0                                                    // 00000003C9B0: BF800000
	s_nop 0                                                    // 00000003C9B4: BF800000
	s_nop 0                                                    // 00000003C9B8: BF800000
	s_nop 0                                                    // 00000003C9BC: BF800000
	s_nop 0                                                    // 00000003C9C0: BF800000
	s_nop 0                                                    // 00000003C9C4: BF800000
	s_nop 0                                                    // 00000003C9C8: BF800000
	s_nop 0                                                    // 00000003C9CC: BF800000
	s_nop 0                                                    // 00000003C9D0: BF800000
	s_nop 0                                                    // 00000003C9D4: BF800000
	s_nop 0                                                    // 00000003C9D8: BF800000
	s_nop 0                                                    // 00000003C9DC: BF800000
	s_nop 0                                                    // 00000003C9E0: BF800000
	s_nop 0                                                    // 00000003C9E4: BF800000
	s_nop 0                                                    // 00000003C9E8: BF800000
	s_nop 0                                                    // 00000003C9EC: BF800000
	s_nop 0                                                    // 00000003C9F0: BF800000
	s_nop 0                                                    // 00000003C9F4: BF800000
	s_nop 0                                                    // 00000003C9F8: BF800000
	s_nop 0                                                    // 00000003C9FC: BF800000

000000000003ca00 <fma_mix_f32_dpp>:
	s_clause 0x1                                               // 00000003CA00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003CA04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003CA0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003CA14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003CA1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003CA20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003CA24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003CA28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003CA2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003CA30: 81050405
	s_wait_kmcnt 0x0                                           // 00000003CA34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003CA38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003CA40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003CA44: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003CA48: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003CA4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003CA50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003CA58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003CA5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003CA60: D4C4007E 00020203
	s_cbranch_execz 17                                         // 00000003CA68: BFA50011 <fma_mix_f32_dpp+0xb0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003CA6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003CA74: 3402009F
	s_wait_kmcnt 0x0                                           // 00000003CA78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003CA7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 00000003CA80: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 00000003CA88: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 00000003CA94: BFC00000
	v_fma_mix_f32_e64_dpp v5, v2, v3, v4 op_sel_hi:[1,1,0] quad_perm:[1,0,3,2] row_mask:0xf bank_mask:0xf// 00000003CA98: CC200005 1C1206FA FF00B102
	global_store_b32 v0, v5, s[0:1] scale_offset               // 00000003CAA4: EE068000 02810000 00000000
	s_endpgm                                                   // 00000003CAB0: BFB00000
	s_nop 0                                                    // 00000003CAB4: BF800000
	s_nop 0                                                    // 00000003CAB8: BF800000
	s_nop 0                                                    // 00000003CABC: BF800000
	s_nop 0                                                    // 00000003CAC0: BF800000
	s_nop 0                                                    // 00000003CAC4: BF800000
	s_nop 0                                                    // 00000003CAC8: BF800000
	s_nop 0                                                    // 00000003CACC: BF800000
	s_nop 0                                                    // 00000003CAD0: BF800000
	s_nop 0                                                    // 00000003CAD4: BF800000
	s_nop 0                                                    // 00000003CAD8: BF800000
	s_nop 0                                                    // 00000003CADC: BF800000
	s_nop 0                                                    // 00000003CAE0: BF800000
	s_nop 0                                                    // 00000003CAE4: BF800000
	s_nop 0                                                    // 00000003CAE8: BF800000
	s_nop 0                                                    // 00000003CAEC: BF800000
	s_nop 0                                                    // 00000003CAF0: BF800000
	s_nop 0                                                    // 00000003CAF4: BF800000
	s_nop 0                                                    // 00000003CAF8: BF800000
	s_nop 0                                                    // 00000003CAFC: BF800000

000000000003cb00 <fma_mixlo_f16_dpp>:
	s_clause 0x1                                               // 00000003CB00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003CB04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003CB0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003CB14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003CB1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003CB20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003CB24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003CB28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003CB2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003CB30: 81050405
	s_wait_kmcnt 0x0                                           // 00000003CB34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003CB38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003CB40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003CB44: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003CB48: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003CB4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003CB50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003CB58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003CB5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003CB60: D4C4007E 00020203
	s_cbranch_execz 17                                         // 00000003CB68: BFA50011 <fma_mixlo_f16_dpp+0xb0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003CB6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003CB74: 3402009F
	s_wait_kmcnt 0x0                                           // 00000003CB78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003CB7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 00000003CB80: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 00000003CB88: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 00000003CB94: BFC00000
	v_fma_mixlo_f16_e64_dpp v5, v2, v3, v4 op_sel:[1,0,0] op_sel_hi:[1,1,1] row_shr:2 row_mask:0xf bank_mask:0xf// 00000003CB98: CC214805 1C1206FA FF011202
	global_store_b32 v0, v5, s[0:1] scale_offset               // 00000003CBA4: EE068000 02810000 00000000
	s_endpgm                                                   // 00000003CBB0: BFB00000
	s_nop 0                                                    // 00000003CBB4: BF800000
	s_nop 0                                                    // 00000003CBB8: BF800000
	s_nop 0                                                    // 00000003CBBC: BF800000
	s_nop 0                                                    // 00000003CBC0: BF800000
	s_nop 0                                                    // 00000003CBC4: BF800000
	s_nop 0                                                    // 00000003CBC8: BF800000
	s_nop 0                                                    // 00000003CBCC: BF800000
	s_nop 0                                                    // 00000003CBD0: BF800000
	s_nop 0                                                    // 00000003CBD4: BF800000
	s_nop 0                                                    // 00000003CBD8: BF800000
	s_nop 0                                                    // 00000003CBDC: BF800000
	s_nop 0                                                    // 00000003CBE0: BF800000
	s_nop 0                                                    // 00000003CBE4: BF800000
	s_nop 0                                                    // 00000003CBE8: BF800000
	s_nop 0                                                    // 00000003CBEC: BF800000
	s_nop 0                                                    // 00000003CBF0: BF800000
	s_nop 0                                                    // 00000003CBF4: BF800000
	s_nop 0                                                    // 00000003CBF8: BF800000
	s_nop 0                                                    // 00000003CBFC: BF800000

000000000003cc00 <fma_mixhi_bf16_dpp8>:
	s_clause 0x1                                               // 00000003CC00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003CC04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003CC0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003CC14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003CC1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003CC20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003CC24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003CC28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003CC2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003CC30: 81050405
	s_wait_kmcnt 0x0                                           // 00000003CC34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003CC38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003CC40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003CC44: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003CC48: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003CC4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003CC50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003CC58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003CC5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003CC60: D4C4007E 00020203
	s_cbranch_execz 17                                         // 00000003CC68: BFA50011 <fma_mixhi_bf16_dpp8+0xb0>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003CC6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003CC74: 3402009F
	s_wait_kmcnt 0x0                                           // 00000003CC78: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000003CC7C: BF870001
	v_lshl_add_u64 v[2:3], v[0:1], 2, s[2:3]                   // 00000003CC80: D6520002 00090500
	global_load_b128 v[2:5], v[2:3], off                       // 00000003CC88: EE05C07C 00000002 00000002
	s_wait_loadcnt 0x0                                         // 00000003CC94: BFC00000
	v_fma_mixhi_bf16_e64_dpp v5, v2, v3, v4 op_sel_hi:[1,1,1] dpp8:[1,0,3,2,5,4,7,6]// 00000003CC98: CC3F4005 1C1206E9 DE54C102
	global_store_b32 v0, v5, s[0:1] scale_offset               // 00000003CCA4: EE068000 02810000 00000000
	s_endpgm                                                   // 00000003CCB0: BFB00000
	s_nop 0                                                    // 00000003CCB4: BF800000
	s_nop 0                                                    // 00000003CCB8: BF800000
	s_nop 0                                                    // 00000003CCBC: BF800000
	s_nop 0                                                    // 00000003CCC0: BF800000
	s_nop 0                                                    // 00000003CCC4: BF800000
	s_nop 0                                                    // 00000003CCC8: BF800000
	s_nop 0                                                    // 00000003CCCC: BF800000
	s_nop 0                                                    // 00000003CCD0: BF800000
	s_nop 0                                                    // 00000003CCD4: BF800000
	s_nop 0                                                    // 00000003CCD8: BF800000
	s_nop 0                                                    // 00000003CCDC: BF800000
	s_nop 0                                                    // 00000003CCE0: BF800000
	s_nop 0                                                    // 00000003CCE4: BF800000
	s_nop 0                                                    // 00000003CCE8: BF800000
	s_nop 0                                                    // 00000003CCEC: BF800000
	s_nop 0                                                    // 00000003CCF0: BF800000
	s_nop 0                                                    // 00000003CCF4: BF800000
	s_nop 0                                                    // 00000003CCF8: BF800000
	s_nop 0                                                    // 00000003CCFC: BF800000

000000000003cd00 <addc_dpp>:
	s_clause 0x1                                               // 00000003CD00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003CD04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003CD0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003CD14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003CD1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003CD20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003CD24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003CD28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003CD2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003CD30: 81050405
	s_wait_kmcnt 0x0                                           // 00000003CD34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003CD38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003CD40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003CD44: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003CD48: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003CD4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003CD50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003CD58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003CD5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003CD60: D4C4007E 00020203
	s_cbranch_execz 27                                         // 00000003CD68: BFA5001B <addc_dpp+0xd8>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003CD6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003CD74: 3402009F
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000003CD78: BF8700A1
	v_lshlrev_b64_e32 v[0:1], 2, v[0:1]                        // 00000003CD7C: 3E000082
	s_wait_kmcnt 0x0                                           // 00000003CD80: BFC70000
	v_add_nc_u64_e32 v[2:3], s[2:3], v[0:1]                    // 00000003CD84: 50040002
	v_add_nc_u64_e32 v[0:1], s[0:1], v[0:1]                    // 00000003CD88: 50000000
	s_clause 0x1                                               // 00000003CD8C: BF850001
	global_load_b64 v[4:5], v[2:3], off offset:12              // 00000003CD90: EE05407C 00000004 00000C02
	global_load_b64 v[6:7], v[2:3], off                        // 00000003CD9C: EE05407C 00000006 00000002
	s_wait_loadcnt 0x1                                         // 00000003CDA8: BFC00001
	s_wait_xcnt 0x0                                            // 00000003CDAC: BFC50000
	v_and_b32_e32 v2, 1, v5                                    // 00000003CDB0: 36040A81
	s_wait_loadcnt 0x0                                         // 00000003CDB4: BFC00000
	v_cmp_ne_u32_e32 vcc_lo, 0, v2                             // 00000003CDB8: 7C9A0480
	v_add_co_ci_u32_dpp v4, vcc_lo, v6, v7, vcc_lo quad_perm:[1,0,3,2] row_mask:0xf bank_mask:0xf// 00000003CDBC: 40080EFA FF00B106
	v_cndmask_b32_e64 v5, 0, 1, vcc_lo                         // 00000003CDC4: D5010005 01A90280
	global_store_b64 v[0:1], v[4:5], off                       // 00000003CDCC: EE06C07C 02000000 00000000
	s_endpgm                                                   // 00000003CDD8: BFB00000
	s_nop 0                                                    // 00000003CDDC: BF800000
	s_nop 0                                                    // 00000003CDE0: BF800000
	s_nop 0                                                    // 00000003CDE4: BF800000
	s_nop 0                                                    // 00000003CDE8: BF800000
	s_nop 0                                                    // 00000003CDEC: BF800000
	s_nop 0                                                    // 00000003CDF0: BF800000
	s_nop 0                                                    // 00000003CDF4: BF800000
	s_nop 0                                                    // 00000003CDF8: BF800000
	s_nop 0                                                    // 00000003CDFC: BF800000

000000000003ce00 <subb_dpp>:
	s_clause 0x1                                               // 00000003CE00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003CE04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003CE0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003CE14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003CE1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003CE20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003CE24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003CE28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003CE2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003CE30: 81050405
	s_wait_kmcnt 0x0                                           // 00000003CE34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003CE38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003CE40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003CE44: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003CE48: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003CE4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003CE50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003CE58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003CE5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003CE60: D4C4007E 00020203
	s_cbranch_execz 27                                         // 00000003CE68: BFA5001B <subb_dpp+0xd8>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003CE6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003CE74: 3402009F
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000003CE78: BF8700A1
	v_lshlrev_b64_e32 v[0:1], 2, v[0:1]                        // 00000003CE7C: 3E000082
	s_wait_kmcnt 0x0                                           // 00000003CE80: BFC70000
	v_add_nc_u64_e32 v[2:3], s[2:3], v[0:1]                    // 00000003CE84: 50040002
	v_add_nc_u64_e32 v[0:1], s[0:1], v[0:1]                    // 00000003CE88: 50000000
	s_clause 0x1                                               // 00000003CE8C: BF850001
	global_load_b64 v[4:5], v[2:3], off offset:12              // 00000003CE90: EE05407C 00000004 00000C02
	global_load_b64 v[6:7], v[2:3], off                        // 00000003CE9C: EE05407C 00000006 00000002
	s_wait_loadcnt 0x1                                         // 00000003CEA8: BFC00001
	s_wait_xcnt 0x0                                            // 00000003CEAC: BFC50000
	v_and_b32_e32 v2, 1, v5                                    // 00000003CEB0: 36040A81
	s_wait_loadcnt 0x0                                         // 00000003CEB4: BFC00000
	v_cmp_ne_u32_e32 vcc_lo, 0, v2                             // 00000003CEB8: 7C9A0480
	v_sub_co_ci_u32_dpp v4, vcc_lo, v6, v7, vcc_lo row_shr:1 row_mask:0xf bank_mask:0xf// 00000003CEBC: 42080EFA FF011106
	v_cndmask_b32_e64 v5, 0, 1, vcc_lo                         // 00000003CEC4: D5010005 01A90280
	global_store_b64 v[0:1], v[4:5], off                       // 00000003CECC: EE06C07C 02000000 00000000
	s_endpgm                                                   // 00000003CED8: BFB00000
	s_nop 0                                                    // 00000003CEDC: BF800000
	s_nop 0                                                    // 00000003CEE0: BF800000
	s_nop 0                                                    // 00000003CEE4: BF800000
	s_nop 0                                                    // 00000003CEE8: BF800000
	s_nop 0                                                    // 00000003CEEC: BF800000
	s_nop 0                                                    // 00000003CEF0: BF800000
	s_nop 0                                                    // 00000003CEF4: BF800000
	s_nop 0                                                    // 00000003CEF8: BF800000
	s_nop 0                                                    // 00000003CEFC: BF800000

000000000003cf00 <subbrev_dpp8>:
	s_clause 0x1                                               // 00000003CF00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003CF04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003CF0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003CF14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003CF1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003CF20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003CF24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003CF28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003CF2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003CF30: 81050405
	s_wait_kmcnt 0x0                                           // 00000003CF34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003CF38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003CF40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003CF44: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003CF48: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003CF4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003CF50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003CF58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003CF5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003CF60: D4C4007E 00020203
	s_cbranch_execz 27                                         // 00000003CF68: BFA5001B <subbrev_dpp8+0xd8>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000003CF6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003CF74: 3402009F
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000003CF78: BF8700A1
	v_lshlrev_b64_e32 v[0:1], 2, v[0:1]                        // 00000003CF7C: 3E000082
	s_wait_kmcnt 0x0                                           // 00000003CF80: BFC70000
	v_add_nc_u64_e32 v[2:3], s[2:3], v[0:1]                    // 00000003CF84: 50040002
	v_add_nc_u64_e32 v[0:1], s[0:1], v[0:1]                    // 00000003CF88: 50000000
	s_clause 0x1                                               // 00000003CF8C: BF850001
	global_load_b64 v[4:5], v[2:3], off offset:12              // 00000003CF90: EE05407C 00000004 00000C02
	global_load_b64 v[6:7], v[2:3], off                        // 00000003CF9C: EE05407C 00000006 00000002
	s_wait_loadcnt 0x1                                         // 00000003CFA8: BFC00001
	s_wait_xcnt 0x0                                            // 00000003CFAC: BFC50000
	v_and_b32_e32 v2, 1, v5                                    // 00000003CFB0: 36040A81
	s_wait_loadcnt 0x0                                         // 00000003CFB4: BFC00000
	v_cmp_ne_u32_e32 vcc_lo, 0, v2                             // 00000003CFB8: 7C9A0480
	v_subrev_co_ci_u32_dpp v4, vcc_lo, v6, v7, vcc_lo dpp8:[7,6,5,4,3,2,1,0]// 00000003CFBC: 44080EE9 05397706
	v_cndmask_b32_e64 v5, 0, 1, vcc_lo                         // 00000003CFC4: D5010005 01A90280
	global_store_b64 v[0:1], v[4:5], off                       // 00000003CFCC: EE06C07C 02000000 00000000
	s_endpgm                                                   // 00000003CFD8: BFB00000
	s_nop 0                                                    // 00000003CFDC: BF800000
	s_nop 0                                                    // 00000003CFE0: BF800000
	s_nop 0                                                    // 00000003CFE4: BF800000
	s_nop 0                                                    // 00000003CFE8: BF800000
	s_nop 0                                                    // 00000003CFEC: BF800000
	s_nop 0                                                    // 00000003CFF0: BF800000
	s_nop 0                                                    // 00000003CFF4: BF800000
	s_nop 0                                                    // 00000003CFF8: BF800000
	s_nop 0                                                    // 00000003CFFC: BF800000

000000000003d000 <movrelsd_2_dpp>:
	s_clause 0x1                                               // 00000003D000: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003D004: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003D00C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003D014: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003D01C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003D020: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003D024: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003D028: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003D02C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003D030: 81050405
	s_wait_kmcnt 0x0                                           // 00000003D034: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003D038: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003D040: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003D044: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003D048: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003D04C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003D050: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003D058: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003D05C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003D060: D4C4007E 00020203
	s_cbranch_execz 40                                         // 00000003D068: BFA50028 <movrelsd_2_dpp+0x10c>
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000003D06C: F4004100 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003D074: 3402009F
	s_wait_xcnt 0x0                                            // 00000003D078: BFC50000
	s_load_b64 s[0:1], s[0:1], 0x10                            // 00000003D07C: F4002000 F8000010
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000003D084: BF8700A1
	v_lshlrev_b64_e32 v[8:9], 2, v[0:1]                        // 00000003D088: 3E100082
	s_wait_kmcnt 0x0                                           // 00000003D08C: BFC70000
	v_add_nc_u64_e32 v[10:11], s[6:7], v[8:9]                  // 00000003D090: 50141006
	v_add_nc_u64_e32 v[8:9], s[4:5], v[8:9]                    // 00000003D094: 50101004
	s_clause 0x1                                               // 00000003D098: BF850001
	global_load_b128 v[0:3], v[10:11], off                     // 00000003D09C: EE05C07C 00000000 0000000A
	global_load_b128 v[4:7], v[10:11], off offset:16           // 00000003D0A8: EE05C07C 00000004 0000100A
	s_load_b32 s0, s[0:1], 0x0                                 // 00000003D0B4: F4000000 F8000000
	s_wait_loadcnt 0x0                                         // 00000003D0BC: BFC00000
	s_wait_kmcnt 0x0                                           // 00000003D0C0: BFC70000
	s_mov_b32 m0, s0                                           // 00000003D0C4: BEFD0000
	v_mov_b32_e32 v40, v0                                      // 00000003D0C8: 7E500300
	v_mov_b32_e32 v41, v1                                      // 00000003D0CC: 7E520301
	v_mov_b32_e32 v42, v2                                      // 00000003D0D0: 7E540302
	v_mov_b32_e32 v43, v3                                      // 00000003D0D4: 7E560303
	v_mov_b32_e32 v44, v4                                      // 00000003D0D8: 7E580304
	v_mov_b32_e32 v45, v5                                      // 00000003D0DC: 7E5A0305
	v_mov_b32_e32 v46, v6                                      // 00000003D0E0: 7E5C0306
	v_mov_b32_e32 v47, v7                                      // 00000003D0E4: 7E5E0307
	v_movrelsd_2_b32_dpp v40, v44 quad_perm:[1,0,3,2] row_mask:0xf bank_mask:0xf// 00000003D0E8: 7E5090FA FF00B12C
	global_store_b128 v[8:9], v[40:43], off                    // 00000003D0F0: EE07407C 14000000 00000008
	global_store_b128 v[8:9], v[44:47], off offset:16          // 00000003D0FC: EE07407C 16000000 00001008
	s_wait_storecnt 0x0                                        // 00000003D108: BFC10000
	s_endpgm                                                   // 00000003D10C: BFB00000
	s_nop 0                                                    // 00000003D110: BF800000
	s_nop 0                                                    // 00000003D114: BF800000
	s_nop 0                                                    // 00000003D118: BF800000
	s_nop 0                                                    // 00000003D11C: BF800000
	s_nop 0                                                    // 00000003D120: BF800000
	s_nop 0                                                    // 00000003D124: BF800000
	s_nop 0                                                    // 00000003D128: BF800000
	s_nop 0                                                    // 00000003D12C: BF800000
	s_nop 0                                                    // 00000003D130: BF800000
	s_nop 0                                                    // 00000003D134: BF800000
	s_nop 0                                                    // 00000003D138: BF800000
	s_nop 0                                                    // 00000003D13C: BF800000
	s_nop 0                                                    // 00000003D140: BF800000
	s_nop 0                                                    // 00000003D144: BF800000
	s_nop 0                                                    // 00000003D148: BF800000
	s_nop 0                                                    // 00000003D14C: BF800000
	s_nop 0                                                    // 00000003D150: BF800000
	s_nop 0                                                    // 00000003D154: BF800000
	s_nop 0                                                    // 00000003D158: BF800000
	s_nop 0                                                    // 00000003D15C: BF800000
	s_nop 0                                                    // 00000003D160: BF800000
	s_nop 0                                                    // 00000003D164: BF800000
	s_nop 0                                                    // 00000003D168: BF800000
	s_nop 0                                                    // 00000003D16C: BF800000
	s_nop 0                                                    // 00000003D170: BF800000
	s_nop 0                                                    // 00000003D174: BF800000
	s_nop 0                                                    // 00000003D178: BF800000
	s_nop 0                                                    // 00000003D17C: BF800000
	s_nop 0                                                    // 00000003D180: BF800000
	s_nop 0                                                    // 00000003D184: BF800000
	s_nop 0                                                    // 00000003D188: BF800000
	s_nop 0                                                    // 00000003D18C: BF800000
	s_nop 0                                                    // 00000003D190: BF800000
	s_nop 0                                                    // 00000003D194: BF800000
	s_nop 0                                                    // 00000003D198: BF800000
	s_nop 0                                                    // 00000003D19C: BF800000
	s_nop 0                                                    // 00000003D1A0: BF800000
	s_nop 0                                                    // 00000003D1A4: BF800000
	s_nop 0                                                    // 00000003D1A8: BF800000
	s_nop 0                                                    // 00000003D1AC: BF800000
	s_nop 0                                                    // 00000003D1B0: BF800000
	s_nop 0                                                    // 00000003D1B4: BF800000
	s_nop 0                                                    // 00000003D1B8: BF800000
	s_nop 0                                                    // 00000003D1BC: BF800000
	s_nop 0                                                    // 00000003D1C0: BF800000
	s_nop 0                                                    // 00000003D1C4: BF800000
	s_nop 0                                                    // 00000003D1C8: BF800000
	s_nop 0                                                    // 00000003D1CC: BF800000
	s_nop 0                                                    // 00000003D1D0: BF800000
	s_nop 0                                                    // 00000003D1D4: BF800000
	s_nop 0                                                    // 00000003D1D8: BF800000
	s_nop 0                                                    // 00000003D1DC: BF800000
	s_nop 0                                                    // 00000003D1E0: BF800000
	s_nop 0                                                    // 00000003D1E4: BF800000
	s_nop 0                                                    // 00000003D1E8: BF800000
	s_nop 0                                                    // 00000003D1EC: BF800000
	s_nop 0                                                    // 00000003D1F0: BF800000
	s_nop 0                                                    // 00000003D1F4: BF800000
	s_nop 0                                                    // 00000003D1F8: BF800000
	s_nop 0                                                    // 00000003D1FC: BF800000

000000000003d200 <movrelsd_2_dpp_shr>:
	s_clause 0x1                                               // 00000003D200: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003D204: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003D20C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003D214: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003D21C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003D220: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003D224: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003D228: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003D22C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003D230: 81050405
	s_wait_kmcnt 0x0                                           // 00000003D234: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003D238: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003D240: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003D244: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003D248: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003D24C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003D250: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003D258: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003D25C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003D260: D4C4007E 00020203
	s_cbranch_execz 40                                         // 00000003D268: BFA50028 <movrelsd_2_dpp_shr+0x10c>
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000003D26C: F4004100 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003D274: 3402009F
	s_wait_xcnt 0x0                                            // 00000003D278: BFC50000
	s_load_b64 s[0:1], s[0:1], 0x10                            // 00000003D27C: F4002000 F8000010
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000003D284: BF8700A1
	v_lshlrev_b64_e32 v[8:9], 2, v[0:1]                        // 00000003D288: 3E100082
	s_wait_kmcnt 0x0                                           // 00000003D28C: BFC70000
	v_add_nc_u64_e32 v[10:11], s[6:7], v[8:9]                  // 00000003D290: 50141006
	v_add_nc_u64_e32 v[8:9], s[4:5], v[8:9]                    // 00000003D294: 50101004
	s_clause 0x1                                               // 00000003D298: BF850001
	global_load_b128 v[0:3], v[10:11], off                     // 00000003D29C: EE05C07C 00000000 0000000A
	global_load_b128 v[4:7], v[10:11], off offset:16           // 00000003D2A8: EE05C07C 00000004 0000100A
	s_load_b32 s0, s[0:1], 0x0                                 // 00000003D2B4: F4000000 F8000000
	s_wait_loadcnt 0x0                                         // 00000003D2BC: BFC00000
	s_wait_kmcnt 0x0                                           // 00000003D2C0: BFC70000
	s_mov_b32 m0, s0                                           // 00000003D2C4: BEFD0000
	v_mov_b32_e32 v40, v0                                      // 00000003D2C8: 7E500300
	v_mov_b32_e32 v41, v1                                      // 00000003D2CC: 7E520301
	v_mov_b32_e32 v42, v2                                      // 00000003D2D0: 7E540302
	v_mov_b32_e32 v43, v3                                      // 00000003D2D4: 7E560303
	v_mov_b32_e32 v44, v4                                      // 00000003D2D8: 7E580304
	v_mov_b32_e32 v45, v5                                      // 00000003D2DC: 7E5A0305
	v_mov_b32_e32 v46, v6                                      // 00000003D2E0: 7E5C0306
	v_mov_b32_e32 v47, v7                                      // 00000003D2E4: 7E5E0307
	v_movrelsd_2_b32_dpp v40, v44 row_shr:1 row_mask:0xf bank_mask:0xf// 00000003D2E8: 7E5090FA FF01112C
	global_store_b128 v[8:9], v[40:43], off                    // 00000003D2F0: EE07407C 14000000 00000008
	global_store_b128 v[8:9], v[44:47], off offset:16          // 00000003D2FC: EE07407C 16000000 00001008
	s_wait_storecnt 0x0                                        // 00000003D308: BFC10000
	s_endpgm                                                   // 00000003D30C: BFB00000
	s_nop 0                                                    // 00000003D310: BF800000
	s_nop 0                                                    // 00000003D314: BF800000
	s_nop 0                                                    // 00000003D318: BF800000
	s_nop 0                                                    // 00000003D31C: BF800000
	s_nop 0                                                    // 00000003D320: BF800000
	s_nop 0                                                    // 00000003D324: BF800000
	s_nop 0                                                    // 00000003D328: BF800000
	s_nop 0                                                    // 00000003D32C: BF800000
	s_nop 0                                                    // 00000003D330: BF800000
	s_nop 0                                                    // 00000003D334: BF800000
	s_nop 0                                                    // 00000003D338: BF800000
	s_nop 0                                                    // 00000003D33C: BF800000
	s_nop 0                                                    // 00000003D340: BF800000
	s_nop 0                                                    // 00000003D344: BF800000
	s_nop 0                                                    // 00000003D348: BF800000
	s_nop 0                                                    // 00000003D34C: BF800000
	s_nop 0                                                    // 00000003D350: BF800000
	s_nop 0                                                    // 00000003D354: BF800000
	s_nop 0                                                    // 00000003D358: BF800000
	s_nop 0                                                    // 00000003D35C: BF800000
	s_nop 0                                                    // 00000003D360: BF800000
	s_nop 0                                                    // 00000003D364: BF800000
	s_nop 0                                                    // 00000003D368: BF800000
	s_nop 0                                                    // 00000003D36C: BF800000
	s_nop 0                                                    // 00000003D370: BF800000
	s_nop 0                                                    // 00000003D374: BF800000
	s_nop 0                                                    // 00000003D378: BF800000
	s_nop 0                                                    // 00000003D37C: BF800000
	s_nop 0                                                    // 00000003D380: BF800000
	s_nop 0                                                    // 00000003D384: BF800000
	s_nop 0                                                    // 00000003D388: BF800000
	s_nop 0                                                    // 00000003D38C: BF800000
	s_nop 0                                                    // 00000003D390: BF800000
	s_nop 0                                                    // 00000003D394: BF800000
	s_nop 0                                                    // 00000003D398: BF800000
	s_nop 0                                                    // 00000003D39C: BF800000
	s_nop 0                                                    // 00000003D3A0: BF800000
	s_nop 0                                                    // 00000003D3A4: BF800000
	s_nop 0                                                    // 00000003D3A8: BF800000
	s_nop 0                                                    // 00000003D3AC: BF800000
	s_nop 0                                                    // 00000003D3B0: BF800000
	s_nop 0                                                    // 00000003D3B4: BF800000
	s_nop 0                                                    // 00000003D3B8: BF800000
	s_nop 0                                                    // 00000003D3BC: BF800000
	s_nop 0                                                    // 00000003D3C0: BF800000
	s_nop 0                                                    // 00000003D3C4: BF800000
	s_nop 0                                                    // 00000003D3C8: BF800000
	s_nop 0                                                    // 00000003D3CC: BF800000
	s_nop 0                                                    // 00000003D3D0: BF800000
	s_nop 0                                                    // 00000003D3D4: BF800000
	s_nop 0                                                    // 00000003D3D8: BF800000
	s_nop 0                                                    // 00000003D3DC: BF800000
	s_nop 0                                                    // 00000003D3E0: BF800000
	s_nop 0                                                    // 00000003D3E4: BF800000
	s_nop 0                                                    // 00000003D3E8: BF800000
	s_nop 0                                                    // 00000003D3EC: BF800000
	s_nop 0                                                    // 00000003D3F0: BF800000
	s_nop 0                                                    // 00000003D3F4: BF800000
	s_nop 0                                                    // 00000003D3F8: BF800000
	s_nop 0                                                    // 00000003D3FC: BF800000

000000000003d400 <movrelsd_2_dpp8>:
	s_clause 0x1                                               // 00000003D400: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003D404: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003D40C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003D414: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003D41C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003D420: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003D424: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003D428: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003D42C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003D430: 81050405
	s_wait_kmcnt 0x0                                           // 00000003D434: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003D438: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003D440: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003D444: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003D448: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003D44C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003D450: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003D458: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003D45C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003D460: D4C4007E 00020203
	s_cbranch_execz 40                                         // 00000003D468: BFA50028 <movrelsd_2_dpp8+0x10c>
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000003D46C: F4004100 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003D474: 3402009F
	s_wait_xcnt 0x0                                            // 00000003D478: BFC50000
	s_load_b64 s[0:1], s[0:1], 0x10                            // 00000003D47C: F4002000 F8000010
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000003D484: BF8700A1
	v_lshlrev_b64_e32 v[8:9], 2, v[0:1]                        // 00000003D488: 3E100082
	s_wait_kmcnt 0x0                                           // 00000003D48C: BFC70000
	v_add_nc_u64_e32 v[10:11], s[6:7], v[8:9]                  // 00000003D490: 50141006
	v_add_nc_u64_e32 v[8:9], s[4:5], v[8:9]                    // 00000003D494: 50101004
	s_clause 0x1                                               // 00000003D498: BF850001
	global_load_b128 v[0:3], v[10:11], off                     // 00000003D49C: EE05C07C 00000000 0000000A
	global_load_b128 v[4:7], v[10:11], off offset:16           // 00000003D4A8: EE05C07C 00000004 0000100A
	s_load_b32 s0, s[0:1], 0x0                                 // 00000003D4B4: F4000000 F8000000
	s_wait_loadcnt 0x0                                         // 00000003D4BC: BFC00000
	s_wait_kmcnt 0x0                                           // 00000003D4C0: BFC70000
	s_mov_b32 m0, s0                                           // 00000003D4C4: BEFD0000
	v_mov_b32_e32 v40, v0                                      // 00000003D4C8: 7E500300
	v_mov_b32_e32 v41, v1                                      // 00000003D4CC: 7E520301
	v_mov_b32_e32 v42, v2                                      // 00000003D4D0: 7E540302
	v_mov_b32_e32 v43, v3                                      // 00000003D4D4: 7E560303
	v_mov_b32_e32 v44, v4                                      // 00000003D4D8: 7E580304
	v_mov_b32_e32 v45, v5                                      // 00000003D4DC: 7E5A0305
	v_mov_b32_e32 v46, v6                                      // 00000003D4E0: 7E5C0306
	v_mov_b32_e32 v47, v7                                      // 00000003D4E4: 7E5E0307
	v_movrelsd_2_b32_dpp v40, v44 dpp8:[1,0,3,2,5,4,7,6]       // 00000003D4E8: 7E5090E9 DE54C12C
	global_store_b128 v[8:9], v[40:43], off                    // 00000003D4F0: EE07407C 14000000 00000008
	global_store_b128 v[8:9], v[44:47], off offset:16          // 00000003D4FC: EE07407C 16000000 00001008
	s_wait_storecnt 0x0                                        // 00000003D508: BFC10000
	s_endpgm                                                   // 00000003D50C: BFB00000
	s_nop 0                                                    // 00000003D510: BF800000
	s_nop 0                                                    // 00000003D514: BF800000
	s_nop 0                                                    // 00000003D518: BF800000
	s_nop 0                                                    // 00000003D51C: BF800000
	s_nop 0                                                    // 00000003D520: BF800000
	s_nop 0                                                    // 00000003D524: BF800000
	s_nop 0                                                    // 00000003D528: BF800000
	s_nop 0                                                    // 00000003D52C: BF800000
	s_nop 0                                                    // 00000003D530: BF800000
	s_nop 0                                                    // 00000003D534: BF800000
	s_nop 0                                                    // 00000003D538: BF800000
	s_nop 0                                                    // 00000003D53C: BF800000
	s_nop 0                                                    // 00000003D540: BF800000
	s_nop 0                                                    // 00000003D544: BF800000
	s_nop 0                                                    // 00000003D548: BF800000
	s_nop 0                                                    // 00000003D54C: BF800000
	s_nop 0                                                    // 00000003D550: BF800000
	s_nop 0                                                    // 00000003D554: BF800000
	s_nop 0                                                    // 00000003D558: BF800000
	s_nop 0                                                    // 00000003D55C: BF800000
	s_nop 0                                                    // 00000003D560: BF800000
	s_nop 0                                                    // 00000003D564: BF800000
	s_nop 0                                                    // 00000003D568: BF800000
	s_nop 0                                                    // 00000003D56C: BF800000
	s_nop 0                                                    // 00000003D570: BF800000
	s_nop 0                                                    // 00000003D574: BF800000
	s_nop 0                                                    // 00000003D578: BF800000
	s_nop 0                                                    // 00000003D57C: BF800000
	s_nop 0                                                    // 00000003D580: BF800000
	s_nop 0                                                    // 00000003D584: BF800000
	s_nop 0                                                    // 00000003D588: BF800000
	s_nop 0                                                    // 00000003D58C: BF800000
	s_nop 0                                                    // 00000003D590: BF800000
	s_nop 0                                                    // 00000003D594: BF800000
	s_nop 0                                                    // 00000003D598: BF800000
	s_nop 0                                                    // 00000003D59C: BF800000
	s_nop 0                                                    // 00000003D5A0: BF800000
	s_nop 0                                                    // 00000003D5A4: BF800000
	s_nop 0                                                    // 00000003D5A8: BF800000
	s_nop 0                                                    // 00000003D5AC: BF800000
	s_nop 0                                                    // 00000003D5B0: BF800000
	s_nop 0                                                    // 00000003D5B4: BF800000
	s_nop 0                                                    // 00000003D5B8: BF800000
	s_nop 0                                                    // 00000003D5BC: BF800000
	s_nop 0                                                    // 00000003D5C0: BF800000
	s_nop 0                                                    // 00000003D5C4: BF800000
	s_nop 0                                                    // 00000003D5C8: BF800000
	s_nop 0                                                    // 00000003D5CC: BF800000
	s_nop 0                                                    // 00000003D5D0: BF800000
	s_nop 0                                                    // 00000003D5D4: BF800000
	s_nop 0                                                    // 00000003D5D8: BF800000
	s_nop 0                                                    // 00000003D5DC: BF800000
	s_nop 0                                                    // 00000003D5E0: BF800000
	s_nop 0                                                    // 00000003D5E4: BF800000
	s_nop 0                                                    // 00000003D5E8: BF800000
	s_nop 0                                                    // 00000003D5EC: BF800000
	s_nop 0                                                    // 00000003D5F0: BF800000
	s_nop 0                                                    // 00000003D5F4: BF800000
	s_nop 0                                                    // 00000003D5F8: BF800000
	s_nop 0                                                    // 00000003D5FC: BF800000

000000000003d600 <movrelsd_2_e64_dpp>:
	s_clause 0x1                                               // 00000003D600: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003D604: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003D60C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003D614: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003D61C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003D620: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003D624: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003D628: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003D62C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003D630: 81050405
	s_wait_kmcnt 0x0                                           // 00000003D634: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003D638: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003D640: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003D644: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003D648: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003D64C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003D650: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003D658: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003D65C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003D660: D4C4007E 00020203
	s_cbranch_execz 41                                         // 00000003D668: BFA50029 <movrelsd_2_e64_dpp+0x110>
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000003D66C: F4004100 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003D674: 3402009F
	s_wait_xcnt 0x0                                            // 00000003D678: BFC50000
	s_load_b64 s[0:1], s[0:1], 0x10                            // 00000003D67C: F4002000 F8000010
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000003D684: BF8700A1
	v_lshlrev_b64_e32 v[8:9], 2, v[0:1]                        // 00000003D688: 3E100082
	s_wait_kmcnt 0x0                                           // 00000003D68C: BFC70000
	v_add_nc_u64_e32 v[10:11], s[6:7], v[8:9]                  // 00000003D690: 50141006
	v_add_nc_u64_e32 v[8:9], s[4:5], v[8:9]                    // 00000003D694: 50101004
	s_clause 0x1                                               // 00000003D698: BF850001
	global_load_b128 v[0:3], v[10:11], off                     // 00000003D69C: EE05C07C 00000000 0000000A
	global_load_b128 v[4:7], v[10:11], off offset:16           // 00000003D6A8: EE05C07C 00000004 0000100A
	s_load_b32 s0, s[0:1], 0x0                                 // 00000003D6B4: F4000000 F8000000
	s_wait_loadcnt 0x0                                         // 00000003D6BC: BFC00000
	s_wait_kmcnt 0x0                                           // 00000003D6C0: BFC70000
	s_mov_b32 m0, s0                                           // 00000003D6C4: BEFD0000
	v_mov_b32_e32 v40, v0                                      // 00000003D6C8: 7E500300
	v_mov_b32_e32 v41, v1                                      // 00000003D6CC: 7E520301
	v_mov_b32_e32 v42, v2                                      // 00000003D6D0: 7E540302
	v_mov_b32_e32 v43, v3                                      // 00000003D6D4: 7E560303
	v_mov_b32_e32 v44, v4                                      // 00000003D6D8: 7E580304
	v_mov_b32_e32 v45, v5                                      // 00000003D6DC: 7E5A0305
	v_mov_b32_e32 v46, v6                                      // 00000003D6E0: 7E5C0306
	v_mov_b32_e32 v47, v7                                      // 00000003D6E4: 7E5E0307
	v_movrelsd_2_b32_e64_dpp v40, v44 row_xmask:3 row_mask:0xf bank_mask:0xf// 00000003D6E8: D5C80028 000000FA FF01632C
	global_store_b128 v[8:9], v[40:43], off                    // 00000003D6F4: EE07407C 14000000 00000008
	global_store_b128 v[8:9], v[44:47], off offset:16          // 00000003D700: EE07407C 16000000 00001008
	s_wait_storecnt 0x0                                        // 00000003D70C: BFC10000
	s_endpgm                                                   // 00000003D710: BFB00000
	s_nop 0                                                    // 00000003D714: BF800000
	s_nop 0                                                    // 00000003D718: BF800000
	s_nop 0                                                    // 00000003D71C: BF800000
	s_nop 0                                                    // 00000003D720: BF800000
	s_nop 0                                                    // 00000003D724: BF800000
	s_nop 0                                                    // 00000003D728: BF800000
	s_nop 0                                                    // 00000003D72C: BF800000
	s_nop 0                                                    // 00000003D730: BF800000
	s_nop 0                                                    // 00000003D734: BF800000
	s_nop 0                                                    // 00000003D738: BF800000
	s_nop 0                                                    // 00000003D73C: BF800000
	s_nop 0                                                    // 00000003D740: BF800000
	s_nop 0                                                    // 00000003D744: BF800000
	s_nop 0                                                    // 00000003D748: BF800000
	s_nop 0                                                    // 00000003D74C: BF800000
	s_nop 0                                                    // 00000003D750: BF800000
	s_nop 0                                                    // 00000003D754: BF800000
	s_nop 0                                                    // 00000003D758: BF800000
	s_nop 0                                                    // 00000003D75C: BF800000
	s_nop 0                                                    // 00000003D760: BF800000
	s_nop 0                                                    // 00000003D764: BF800000
	s_nop 0                                                    // 00000003D768: BF800000
	s_nop 0                                                    // 00000003D76C: BF800000
	s_nop 0                                                    // 00000003D770: BF800000
	s_nop 0                                                    // 00000003D774: BF800000
	s_nop 0                                                    // 00000003D778: BF800000
	s_nop 0                                                    // 00000003D77C: BF800000
	s_nop 0                                                    // 00000003D780: BF800000
	s_nop 0                                                    // 00000003D784: BF800000
	s_nop 0                                                    // 00000003D788: BF800000
	s_nop 0                                                    // 00000003D78C: BF800000
	s_nop 0                                                    // 00000003D790: BF800000
	s_nop 0                                                    // 00000003D794: BF800000
	s_nop 0                                                    // 00000003D798: BF800000
	s_nop 0                                                    // 00000003D79C: BF800000
	s_nop 0                                                    // 00000003D7A0: BF800000
	s_nop 0                                                    // 00000003D7A4: BF800000
	s_nop 0                                                    // 00000003D7A8: BF800000
	s_nop 0                                                    // 00000003D7AC: BF800000
	s_nop 0                                                    // 00000003D7B0: BF800000
	s_nop 0                                                    // 00000003D7B4: BF800000
	s_nop 0                                                    // 00000003D7B8: BF800000
	s_nop 0                                                    // 00000003D7BC: BF800000
	s_nop 0                                                    // 00000003D7C0: BF800000
	s_nop 0                                                    // 00000003D7C4: BF800000
	s_nop 0                                                    // 00000003D7C8: BF800000
	s_nop 0                                                    // 00000003D7CC: BF800000
	s_nop 0                                                    // 00000003D7D0: BF800000
	s_nop 0                                                    // 00000003D7D4: BF800000
	s_nop 0                                                    // 00000003D7D8: BF800000
	s_nop 0                                                    // 00000003D7DC: BF800000
	s_nop 0                                                    // 00000003D7E0: BF800000
	s_nop 0                                                    // 00000003D7E4: BF800000
	s_nop 0                                                    // 00000003D7E8: BF800000
	s_nop 0                                                    // 00000003D7EC: BF800000
	s_nop 0                                                    // 00000003D7F0: BF800000
	s_nop 0                                                    // 00000003D7F4: BF800000
	s_nop 0                                                    // 00000003D7F8: BF800000
	s_nop 0                                                    // 00000003D7FC: BF800000

000000000003d800 <null_sources>:
	s_clause 0x1                                               // 00000003D800: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003D804: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003D80C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003D814: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003D81C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003D820: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003D824: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003D828: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003D82C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003D830: 81050405
	s_wait_kmcnt 0x0                                           // 00000003D834: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003D838: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003D840: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003D844: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003D848: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003D84C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003D850: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003D858: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003D85C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003D860: D4C4007E 00020203
	s_cbranch_execz 43                                         // 00000003D868: BFA5002B <null_sources+0x118>
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000003D86C: F4004100 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000003D874: 3402009F
	s_wait_xcnt 0x0                                            // 00000003D878: BFC50000
	s_load_b64 s[0:1], s[0:1], 0x10                            // 00000003D87C: F4002000 F8000010
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000003D884: BF8700A1
	v_lshlrev_b64_e32 v[8:9], 2, v[0:1]                        // 00000003D888: 3E100082
	s_wait_kmcnt 0x0                                           // 00000003D88C: BFC70000
	v_add_nc_u64_e32 v[10:11], s[6:7], v[8:9]                  // 00000003D890: 50141006
	v_add_nc_u64_e32 v[8:9], s[4:5], v[8:9]                    // 00000003D894: 50101004
	s_clause 0x1                                               // 00000003D898: BF850001
	global_load_b128 v[0:3], v[10:11], off                     // 00000003D89C: EE05C07C 00000000 0000000A
	global_load_b128 v[4:7], v[10:11], off offset:16           // 00000003D8A8: EE05C07C 00000004 0000100A
	s_load_b32 s0, s[0:1], 0x0                                 // 00000003D8B4: F4000000 F8000000
	s_wait_loadcnt 0x0                                         // 00000003D8BC: BFC00000
	s_wait_kmcnt 0x0                                           // 00000003D8C0: BFC70000
	s_mov_b32 m0, s0                                           // 00000003D8C4: BEFD0000
	v_mov_b32_e32 v40, v0                                      // 00000003D8C8: 7E500300
	v_mov_b32_e32 v41, v1                                      // 00000003D8CC: 7E520301
	v_mov_b32_e32 v42, v2                                      // 00000003D8D0: 7E540302
	v_mov_b32_e32 v43, v3                                      // 00000003D8D4: 7E560303
	v_mov_b32_e32 v44, v4                                      // 00000003D8D8: 7E580304
	v_mov_b32_e32 v45, v5                                      // 00000003D8DC: 7E5A0305
	v_mov_b32_e32 v46, v6                                      // 00000003D8E0: 7E5C0306
	v_mov_b32_e32 v47, v7                                      // 00000003D8E4: 7E5E0307
	v_movrels_b32_e32 v40, null                                // 00000003D8E8: 7E50867C
	v_swap_b32 v41, null                                       // 00000003D8EC: 7E52CA7C
	v_permlane16_swap_b32_e32 v42, null                        // 00000003D8F0: 7E54927C
	v_swaprel_b32 v43, null                                    // 00000003D8F4: 7E56D07C
	v_movrelsd_2_b32_e32 v44, null                             // 00000003D8F8: 7E58907C
	global_store_b128 v[8:9], v[40:43], off                    // 00000003D8FC: EE07407C 14000000 00000008
	global_store_b128 v[8:9], v[44:47], off offset:16          // 00000003D908: EE07407C 16000000 00001008
	s_wait_storecnt 0x0                                        // 00000003D914: BFC10000
	s_endpgm                                                   // 00000003D918: BFB00000
	s_nop 0                                                    // 00000003D91C: BF800000
	s_nop 0                                                    // 00000003D920: BF800000
	s_nop 0                                                    // 00000003D924: BF800000
	s_nop 0                                                    // 00000003D928: BF800000
	s_nop 0                                                    // 00000003D92C: BF800000
	s_nop 0                                                    // 00000003D930: BF800000
	s_nop 0                                                    // 00000003D934: BF800000
	s_nop 0                                                    // 00000003D938: BF800000
	s_nop 0                                                    // 00000003D93C: BF800000
	s_nop 0                                                    // 00000003D940: BF800000
	s_nop 0                                                    // 00000003D944: BF800000
	s_nop 0                                                    // 00000003D948: BF800000
	s_nop 0                                                    // 00000003D94C: BF800000
	s_nop 0                                                    // 00000003D950: BF800000
	s_nop 0                                                    // 00000003D954: BF800000
	s_nop 0                                                    // 00000003D958: BF800000
	s_nop 0                                                    // 00000003D95C: BF800000
	s_nop 0                                                    // 00000003D960: BF800000
	s_nop 0                                                    // 00000003D964: BF800000
	s_nop 0                                                    // 00000003D968: BF800000
	s_nop 0                                                    // 00000003D96C: BF800000
	s_nop 0                                                    // 00000003D970: BF800000
	s_nop 0                                                    // 00000003D974: BF800000
	s_nop 0                                                    // 00000003D978: BF800000
	s_nop 0                                                    // 00000003D97C: BF800000
	s_nop 0                                                    // 00000003D980: BF800000
	s_nop 0                                                    // 00000003D984: BF800000
	s_nop 0                                                    // 00000003D988: BF800000
	s_nop 0                                                    // 00000003D98C: BF800000
	s_nop 0                                                    // 00000003D990: BF800000
	s_nop 0                                                    // 00000003D994: BF800000
	s_nop 0                                                    // 00000003D998: BF800000
	s_nop 0                                                    // 00000003D99C: BF800000
	s_nop 0                                                    // 00000003D9A0: BF800000
	s_nop 0                                                    // 00000003D9A4: BF800000
	s_nop 0                                                    // 00000003D9A8: BF800000
	s_nop 0                                                    // 00000003D9AC: BF800000
	s_nop 0                                                    // 00000003D9B0: BF800000
	s_nop 0                                                    // 00000003D9B4: BF800000
	s_nop 0                                                    // 00000003D9B8: BF800000
	s_nop 0                                                    // 00000003D9BC: BF800000
	s_nop 0                                                    // 00000003D9C0: BF800000
	s_nop 0                                                    // 00000003D9C4: BF800000
	s_nop 0                                                    // 00000003D9C8: BF800000
	s_nop 0                                                    // 00000003D9CC: BF800000
	s_nop 0                                                    // 00000003D9D0: BF800000
	s_nop 0                                                    // 00000003D9D4: BF800000
	s_nop 0                                                    // 00000003D9D8: BF800000
	s_nop 0                                                    // 00000003D9DC: BF800000
	s_nop 0                                                    // 00000003D9E0: BF800000
	s_nop 0                                                    // 00000003D9E4: BF800000
	s_nop 0                                                    // 00000003D9E8: BF800000
	s_nop 0                                                    // 00000003D9EC: BF800000
	s_nop 0                                                    // 00000003D9F0: BF800000
	s_nop 0                                                    // 00000003D9F4: BF800000
	s_nop 0                                                    // 00000003D9F8: BF800000
	s_nop 0                                                    // 00000003D9FC: BF800000

000000000003da00 <readfirstlane_scc>:
	s_clause 0x1                                               // 00000003DA00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 00000003DA04: F4000080 F800002C
	s_load_b32 s3, s[0:1], 0x18                                // 00000003DA0C: F40000C0 F8000018
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 00000003DA14: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000003DA1C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 00000003DA20: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000003DA24: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 00000003DA28: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000003DA2C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 00000003DA30: 81050405
	s_wait_kmcnt 0x0                                           // 00000003DA34: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000003DA38: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 00000003DA40: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 00000003DA44: 98040575
	s_mul_i32 s4, s4, s2                                       // 00000003DA48: 96040204
	s_mov_b32 s2, exec_lo                                      // 00000003DA4C: BE82007E
	v_add_lshl_u32 v0, s4, v0, 3                               // 00000003DA50: D6470000 020E0004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000003DA58: BF870091
	v_or_b32_e32 v1, 7, v0                                     // 00000003DA5C: 38020087
	v_cmpx_gt_i32_e64 s3, v1                                   // 00000003DA60: D4C4007E 00020203
	s_cbranch_execz 11                                         // 00000003DA68: BFA5000B <readfirstlane_scc+0x98>
	s_load_b64 s[0:1], s[0:1], 0x0                             // 00000003DA6C: F4002000 F8000000
	v_mov_b32_e32 v40, 0                                       // 00000003DA74: 7E500280
	s_cmp_eq_u32 0, 0                                          // 00000003DA78: BF068080
	v_readfirstlane_b32 src_scc, v40                           // 00000003DA7C: 7FFA0528
	s_cselect_b32 s20, 1, 2                                    // 00000003DA80: 98148281
	v_mov_b32_e32 v1, s20                                      // 00000003DA84: 7E020214
	s_wait_kmcnt 0x0                                           // 00000003DA88: BFC70000
	global_store_b32 v0, v1, s[0:1] scale_offset               // 00000003DA8C: EE068000 00810000 00000000
	s_endpgm                                                   // 00000003DA98: BFB00000
	s_code_end                                                 // 00000003DA9C: BF9F0000
	s_code_end                                                 // 00000003DAA0: BF9F0000
	s_code_end                                                 // 00000003DAA4: BF9F0000
	s_code_end                                                 // 00000003DAA8: BF9F0000
	s_code_end                                                 // 00000003DAAC: BF9F0000
	s_code_end                                                 // 00000003DAB0: BF9F0000
	s_code_end                                                 // 00000003DAB4: BF9F0000
	s_code_end                                                 // 00000003DAB8: BF9F0000
	s_code_end                                                 // 00000003DABC: BF9F0000
	s_code_end                                                 // 00000003DAC0: BF9F0000
	s_code_end                                                 // 00000003DAC4: BF9F0000
	s_code_end                                                 // 00000003DAC8: BF9F0000
	s_code_end                                                 // 00000003DACC: BF9F0000
	s_code_end                                                 // 00000003DAD0: BF9F0000
	s_code_end                                                 // 00000003DAD4: BF9F0000
	s_code_end                                                 // 00000003DAD8: BF9F0000
	s_code_end                                                 // 00000003DADC: BF9F0000
	s_code_end                                                 // 00000003DAE0: BF9F0000
	s_code_end                                                 // 00000003DAE4: BF9F0000
	s_code_end                                                 // 00000003DAE8: BF9F0000
	s_code_end                                                 // 00000003DAEC: BF9F0000
	s_code_end                                                 // 00000003DAF0: BF9F0000
	s_code_end                                                 // 00000003DAF4: BF9F0000
	s_code_end                                                 // 00000003DAF8: BF9F0000
	s_code_end                                                 // 00000003DAFC: BF9F0000
	s_code_end                                                 // 00000003DB00: BF9F0000
	s_code_end                                                 // 00000003DB04: BF9F0000
	s_code_end                                                 // 00000003DB08: BF9F0000
	s_code_end                                                 // 00000003DB0C: BF9F0000
	s_code_end                                                 // 00000003DB10: BF9F0000
	s_code_end                                                 // 00000003DB14: BF9F0000
	s_code_end                                                 // 00000003DB18: BF9F0000
	s_code_end                                                 // 00000003DB1C: BF9F0000
	s_code_end                                                 // 00000003DB20: BF9F0000
	s_code_end                                                 // 00000003DB24: BF9F0000
	s_code_end                                                 // 00000003DB28: BF9F0000
	s_code_end                                                 // 00000003DB2C: BF9F0000
	s_code_end                                                 // 00000003DB30: BF9F0000
	s_code_end                                                 // 00000003DB34: BF9F0000
	s_code_end                                                 // 00000003DB38: BF9F0000
	s_code_end                                                 // 00000003DB3C: BF9F0000
	s_code_end                                                 // 00000003DB40: BF9F0000
	s_code_end                                                 // 00000003DB44: BF9F0000
	s_code_end                                                 // 00000003DB48: BF9F0000
	s_code_end                                                 // 00000003DB4C: BF9F0000
	s_code_end                                                 // 00000003DB50: BF9F0000
	s_code_end                                                 // 00000003DB54: BF9F0000
	s_code_end                                                 // 00000003DB58: BF9F0000
	s_code_end                                                 // 00000003DB5C: BF9F0000
	s_code_end                                                 // 00000003DB60: BF9F0000
	s_code_end                                                 // 00000003DB64: BF9F0000
	s_code_end                                                 // 00000003DB68: BF9F0000
	s_code_end                                                 // 00000003DB6C: BF9F0000
	s_code_end                                                 // 00000003DB70: BF9F0000
	s_code_end                                                 // 00000003DB74: BF9F0000
	s_code_end                                                 // 00000003DB78: BF9F0000
	s_code_end                                                 // 00000003DB7C: BF9F0000
	s_code_end                                                 // 00000003DB80: BF9F0000
	s_code_end                                                 // 00000003DB84: BF9F0000
	s_code_end                                                 // 00000003DB88: BF9F0000
	s_code_end                                                 // 00000003DB8C: BF9F0000
	s_code_end                                                 // 00000003DB90: BF9F0000
	s_code_end                                                 // 00000003DB94: BF9F0000
	s_code_end                                                 // 00000003DB98: BF9F0000
	s_code_end                                                 // 00000003DB9C: BF9F0000
	s_code_end                                                 // 00000003DBA0: BF9F0000
	s_code_end                                                 // 00000003DBA4: BF9F0000
	s_code_end                                                 // 00000003DBA8: BF9F0000
	s_code_end                                                 // 00000003DBAC: BF9F0000
	s_code_end                                                 // 00000003DBB0: BF9F0000
	s_code_end                                                 // 00000003DBB4: BF9F0000
	s_code_end                                                 // 00000003DBB8: BF9F0000
	s_code_end                                                 // 00000003DBBC: BF9F0000
	s_code_end                                                 // 00000003DBC0: BF9F0000
	s_code_end                                                 // 00000003DBC4: BF9F0000
	s_code_end                                                 // 00000003DBC8: BF9F0000
	s_code_end                                                 // 00000003DBCC: BF9F0000
	s_code_end                                                 // 00000003DBD0: BF9F0000
	s_code_end                                                 // 00000003DBD4: BF9F0000
	s_code_end                                                 // 00000003DBD8: BF9F0000
	s_code_end                                                 // 00000003DBDC: BF9F0000
	s_code_end                                                 // 00000003DBE0: BF9F0000
	s_code_end                                                 // 00000003DBE4: BF9F0000
	s_code_end                                                 // 00000003DBE8: BF9F0000
	s_code_end                                                 // 00000003DBEC: BF9F0000
	s_code_end                                                 // 00000003DBF0: BF9F0000
	s_code_end                                                 // 00000003DBF4: BF9F0000
	s_code_end                                                 // 00000003DBF8: BF9F0000
	s_code_end                                                 // 00000003DBFC: BF9F0000
	s_code_end                                                 // 00000003DC00: BF9F0000
	s_code_end                                                 // 00000003DC04: BF9F0000
	s_code_end                                                 // 00000003DC08: BF9F0000
	s_code_end                                                 // 00000003DC0C: BF9F0000
	s_code_end                                                 // 00000003DC10: BF9F0000
	s_code_end                                                 // 00000003DC14: BF9F0000
	s_code_end                                                 // 00000003DC18: BF9F0000
	s_code_end                                                 // 00000003DC1C: BF9F0000
	s_code_end                                                 // 00000003DC20: BF9F0000
	s_code_end                                                 // 00000003DC24: BF9F0000
	s_code_end                                                 // 00000003DC28: BF9F0000
	s_code_end                                                 // 00000003DC2C: BF9F0000
	s_code_end                                                 // 00000003DC30: BF9F0000
	s_code_end                                                 // 00000003DC34: BF9F0000
	s_code_end                                                 // 00000003DC38: BF9F0000
	s_code_end                                                 // 00000003DC3C: BF9F0000
	s_code_end                                                 // 00000003DC40: BF9F0000
	s_code_end                                                 // 00000003DC44: BF9F0000
	s_code_end                                                 // 00000003DC48: BF9F0000
	s_code_end                                                 // 00000003DC4C: BF9F0000
	s_code_end                                                 // 00000003DC50: BF9F0000
	s_code_end                                                 // 00000003DC54: BF9F0000
	s_code_end                                                 // 00000003DC58: BF9F0000
	s_code_end                                                 // 00000003DC5C: BF9F0000
	s_code_end                                                 // 00000003DC60: BF9F0000
	s_code_end                                                 // 00000003DC64: BF9F0000
	s_code_end                                                 // 00000003DC68: BF9F0000
	s_code_end                                                 // 00000003DC6C: BF9F0000
	s_code_end                                                 // 00000003DC70: BF9F0000
	s_code_end                                                 // 00000003DC74: BF9F0000
	s_code_end                                                 // 00000003DC78: BF9F0000
	s_code_end                                                 // 00000003DC7C: BF9F0000
