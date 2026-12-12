
/data/gfx1250/convert.co:	file format elf64-amdgpu

Disassembly of section .text:

0000000000003400 <mods>:
	s_clause 0x1                                               // 000000003400: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000003404: F4000080 F800002C
	s_load_b96 s[4:6], s[0:1], 0x10                            // 00000000340C: F400A100 F8000010
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 000000003414: 9303FF72 0004000C
	s_and_b32 s7, ttmp6, 15                                    // 00000000341C: 8B078F72
	s_add_co_i32 s3, s3, 1                                     // 000000003420: 81038103
	s_getreg_b32 s8, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000003424: B888199C
	s_mul_i32 s3, ttmp9, s3                                    // 000000003428: 96030375
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000342C: BF870009
	s_add_co_i32 s7, s7, s3                                    // 000000003430: 81070307
	s_wait_kmcnt 0x0                                           // 000000003434: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000003438: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s8, 0                                         // 000000003440: BF068008
	s_cselect_b32 s3, ttmp9, s7                                // 000000003444: 98030775
	s_abs_i32 s6, s6                                           // 000000003448: BE861506
	v_mad_u32 v0, s3, s2, v0                                   // 00000000344C: D6350000 04000403
	s_cvt_f32_u32 s7, s6                                       // 000000003454: BE876506
	s_sub_co_i32 s3, 0, s6                                     // 000000003458: 81830680
	s_delay_alu instid0(SALU_CYCLE_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000345C: BF87009A
	v_rcp_iflag_f32_e32 v1, s7                                 // 000000003460: 7E025607
	v_sub_nc_u32_e32 v2, 0, v0                                 // 000000003464: 4C040080
	s_delay_alu instid0(TRANS32_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000003468: BF870115
	v_readfirstlane_b32 s2, v1                                 // 00000000346C: 7E040501
	v_dual_add_nc_u32 v1, 37, v0 :: v_dual_max_i32 v2, v0, v2  // 000000003470: CF4170A5 00000100 02000201
	s_mul_f32 s2, s2, 0x4f7ffffe                               // 00000000347C: A202FF02 4F7FFFFE
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(SALU_CYCLE_2)// 000000003484: BF870511
	v_sub_nc_u32_e32 v3, 0, v1                                 // 000000003488: 4C060280
	s_cvt_u32_f32 s2, s2                                       // 00000000348C: BE826702
	s_delay_alu instid0(SALU_CYCLE_3) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 000000003490: BF87049B
	s_mul_i32 s3, s3, s2                                       // 000000003494: 96030203
	s_mul_hi_u32 s3, s2, s3                                    // 000000003498: 96830302
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000349C: BF870499
	s_add_co_i32 s2, s2, s3                                    // 0000000034A0: 81020302
	v_mul_hi_u32 v4, v2, s2                                    // 0000000034A4: D72D0004 00000502
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 0000000034AC: BF870121
	v_mul_lo_u32 v4, v4, s6                                    // 0000000034B0: D72C0004 00000D04
	v_dual_ashrrev_i32 v1, 31, v1 :: v_dual_max_i32 v3, v1, v3 // 0000000034B8: CF59709F 00010101 03000301
	v_sub_nc_u32_e32 v2, v2, v4                                // 0000000034C4: 4C040902
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 0000000034C8: BF870122
	v_mul_hi_u32 v5, v3, s2                                    // 0000000034CC: D72D0005 00000503
	s_load_b128 s[0:3], s[0:1], 0x0                            // 0000000034D4: F4004000 F8000000
	v_subrev_nc_u32_e32 v4, s6, v2                             // 0000000034DC: 4E080406
	v_cmp_le_u32_e32 vcc_lo, s6, v2                            // 0000000034E0: 7C960406
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_4)// 0000000034E4: BF870212
	v_cndmask_b32_e32 v2, v2, v4, vcc_lo                       // 0000000034E8: 02040902
	v_mul_lo_u32 v5, v5, s6                                    // 0000000034EC: D72C0005 00000D05
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 0000000034F4: BF870112
	v_subrev_nc_u32_e32 v4, s6, v2                             // 0000000034F8: 4E080406
	v_sub_nc_u32_e32 v3, v3, v5                                // 0000000034FC: 4C060B03
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000003500: BF870121
	v_subrev_nc_u32_e32 v5, s6, v3                             // 000000003504: 4E0A0606
	v_cmp_le_u32_e32 vcc_lo, s6, v3                            // 000000003508: 7C960606
	v_dual_cndmask_b32 v3, v3, v5, vcc_lo :: v_dual_ashrrev_i32 v5, 31, v0// 00000000350C: CF256103 6A05009F 05000003
	v_cmp_le_u32_e32 vcc_lo, s6, v2                            // 000000003518: 7C960406
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_4) | instid1(VALU_DEP_4)// 00000000351C: BF870252
	v_subrev_nc_u32_e32 v6, s6, v3                             // 000000003520: 4E0C0606
	v_cndmask_b32_e32 v2, v2, v4, vcc_lo                       // 000000003524: 02040902
	v_cmp_le_u32_e32 vcc_lo, s6, v3                            // 000000003528: 7C960606
	v_mul_lo_u32 v4, v0, 6                                     // 00000000352C: D72C0004 00010D00
	v_mov_b32_e32 v0, 0x5a5a5a5a                               // 000000003534: 7E0002FF 5A5A5A5A
	v_dual_cndmask_b32 v3, v3, v6, vcc_lo :: v_dual_bitop2_b32 v2, v2, v5 bitop3:0x14// 00000000353C: CF252103 6A060102 02140503
	v_mov_b32_e32 v6, 0x5a5a5a5e                               // 000000003548: 7E0C02FF 5A5A5A5E
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_3)// 000000003550: BF870192
	v_sub_nc_u32_e32 v2, v2, v5                                // 000000003554: 4C040B02
	v_dual_ashrrev_i32 v5, 31, v4 :: v_dual_bitop2_b32 v3, v3, v1 bitop3:0x14// 000000003558: CF59209F 00040103 03140105
	s_delay_alu instid0(VALU_DEP_1)                            // 000000003564: BF870001
	v_sub_nc_u32_e32 v1, v3, v1                                // 000000003568: 4C020303
	s_wait_kmcnt 0x0                                           // 00000000356C: BFC70000
	s_clause 0x1                                               // 000000003570: BF850001
	global_load_b32 v8, v2, s[2:3] scale_offset                // 000000003574: EE050002 00010008 00000002
	global_load_b32 v9, v1, s[2:3] scale_offset                // 000000003580: EE050002 00010009 00000001
	global_load_b32 v10, v2, s[4:5] scale_offset               // 00000000358C: EE050004 0001000A 00000002
	s_wait_xcnt 0x0                                            // 000000003598: BFC50000
	v_mov_b32_e32 v2, 0x5a5a5a5c                               // 00000000359C: 7E0402FF 5A5A5A5C
	v_lshl_add_u64 v[4:5], v[4:5], 2, s[0:1]                   // 0000000035A4: D6520004 00010504
	v_mov_b32_e32 v1, 0x5a5a5a5b                               // 0000000035AC: 7E0202FF 5A5A5A5B
	v_mov_b32_e32 v3, 0x5a5a5a5d                               // 0000000035B4: 7E0602FF 5A5A5A5D
	s_wait_loadcnt 0x2                                         // 0000000035BC: BFC00002
	v_lshrrev_b32_e32 v7, 16, v8                               // 0000000035C0: 320E1090
	s_wait_loadcnt 0x1                                         // 0000000035C4: BFC00001
	s_delay_alu instid0(VALU_DEP_1)                            // 0000000035C8: BF870001
	v_and_or_b32 v11, 0xffff0000, v9, v7                       // 0000000035CC: D657000B 041E12FF FFFF0000
	v_mov_b32_e32 v7, 0x5a5a5a5f                               // 0000000035D8: 7E0E02FF 5A5A5A5F
	s_wait_loadcnt 0x0                                         // 0000000035E0: BFC00000
	v_cvt_sr_fp8_f16 v0, -v11, v10                             // 0000000035E4: D7740000 2002150B
	v_cvt_sr_bf8_f16 v1, |v11|, v10 op_sel:[1,0,0]             // 0000000035EC: D7750901 0002150B
	v_cvt_pk_fp8_f16 v2, |v11|                                 // 0000000035F4: D7720102 0000010B
	v_cvt_sr_pk_f16_f32 v3, -v8, |v9|, v10                     // 0000000035FC: D7700203 242A1308
	v_cvt_sr_pk_f16_f32 v6, 0.5, -1.0, v10                     // 000000003604: D7700006 0429E6F0
	v_cvt_sr_pk_bf16_f32 v7, 0.15915494, -v8, v10              // 00000000360C: D76E0007 442A10F8
	s_clause 0x1                                               // 000000003614: BF850001
	global_store_b128 v[4:5], v[0:3], off                      // 000000003618: EE07407C 00000000 00000004
	global_store_b64 v[4:5], v[6:7], off offset:16             // 000000003624: EE06C07C 03000000 00001004
	s_endpgm                                                   // 000000003630: BFB00000
	s_nop 0                                                    // 000000003634: BF800000
	s_nop 0                                                    // 000000003638: BF800000
	s_nop 0                                                    // 00000000363C: BF800000
	s_nop 0                                                    // 000000003640: BF800000
	s_nop 0                                                    // 000000003644: BF800000
	s_nop 0                                                    // 000000003648: BF800000
	s_nop 0                                                    // 00000000364C: BF800000
	s_nop 0                                                    // 000000003650: BF800000
	s_nop 0                                                    // 000000003654: BF800000
	s_nop 0                                                    // 000000003658: BF800000
	s_nop 0                                                    // 00000000365C: BF800000
	s_nop 0                                                    // 000000003660: BF800000
	s_nop 0                                                    // 000000003664: BF800000
	s_nop 0                                                    // 000000003668: BF800000
	s_nop 0                                                    // 00000000366C: BF800000
	s_nop 0                                                    // 000000003670: BF800000
	s_nop 0                                                    // 000000003674: BF800000
	s_nop 0                                                    // 000000003678: BF800000
	s_nop 0                                                    // 00000000367C: BF800000
	s_nop 0                                                    // 000000003680: BF800000
	s_nop 0                                                    // 000000003684: BF800000
	s_nop 0                                                    // 000000003688: BF800000
	s_nop 0                                                    // 00000000368C: BF800000
	s_nop 0                                                    // 000000003690: BF800000
	s_nop 0                                                    // 000000003694: BF800000
	s_nop 0                                                    // 000000003698: BF800000
	s_nop 0                                                    // 00000000369C: BF800000
	s_nop 0                                                    // 0000000036A0: BF800000
	s_nop 0                                                    // 0000000036A4: BF800000
	s_nop 0                                                    // 0000000036A8: BF800000
	s_nop 0                                                    // 0000000036AC: BF800000
	s_nop 0                                                    // 0000000036B0: BF800000
	s_nop 0                                                    // 0000000036B4: BF800000
	s_nop 0                                                    // 0000000036B8: BF800000
	s_nop 0                                                    // 0000000036BC: BF800000
	s_nop 0                                                    // 0000000036C0: BF800000
	s_nop 0                                                    // 0000000036C4: BF800000
	s_nop 0                                                    // 0000000036C8: BF800000
	s_nop 0                                                    // 0000000036CC: BF800000
	s_nop 0                                                    // 0000000036D0: BF800000
	s_nop 0                                                    // 0000000036D4: BF800000
	s_nop 0                                                    // 0000000036D8: BF800000
	s_nop 0                                                    // 0000000036DC: BF800000
	s_nop 0                                                    // 0000000036E0: BF800000
	s_nop 0                                                    // 0000000036E4: BF800000
	s_nop 0                                                    // 0000000036E8: BF800000
	s_nop 0                                                    // 0000000036EC: BF800000
	s_nop 0                                                    // 0000000036F0: BF800000
	s_nop 0                                                    // 0000000036F4: BF800000
	s_nop 0                                                    // 0000000036F8: BF800000
	s_nop 0                                                    // 0000000036FC: BF800000

0000000000003700 <small>:
	s_clause 0x1                                               // 000000003700: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000003704: F4000080 F800002C
	s_load_b96 s[4:6], s[0:1], 0x10                            // 00000000370C: F400A100 F8000010
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 000000003714: 9303FF72 0004000C
	s_and_b32 s7, ttmp6, 15                                    // 00000000371C: 8B078F72
	s_add_co_i32 s3, s3, 1                                     // 000000003720: 81038103
	s_getreg_b32 s8, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000003724: B888199C
	s_mul_i32 s3, ttmp9, s3                                    // 000000003728: 96030375
	v_mov_b32_e32 v7, 0x5a5a5a61                               // 00000000372C: 7E0E02FF 5A5A5A61
	s_add_co_i32 s7, s7, s3                                    // 000000003734: 81070307
	v_mov_b32_e32 v8, 0x5a5a5a62                               // 000000003738: 7E1002FF 5A5A5A62
	v_mov_b32_e32 v9, 0x5a5a5a63                               // 000000003740: 7E1202FF 5A5A5A63
	v_mov_b32_e32 v10, 0x5a5a5a64                              // 000000003748: 7E1402FF 5A5A5A64
	v_mov_b32_e32 v11, 0x5a5a5a65                              // 000000003750: 7E1602FF 5A5A5A65
	v_mov_b32_e32 v19, 0x5a5a5a66                              // 000000003758: 7E2602FF 5A5A5A66
	s_wait_kmcnt 0x0                                           // 000000003760: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000003764: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s8, 0                                         // 00000000376C: BF068008
	s_cselect_b32 s3, ttmp9, s7                                // 000000003770: 98030775
	s_abs_i32 s6, s6                                           // 000000003774: BE861506
	v_mad_u32 v2, s3, s2, v0                                   // 000000003778: D6350002 04000403
	s_cvt_f32_u32 s7, s6                                       // 000000003780: BE876506
	s_sub_co_i32 s3, 0, s6                                     // 000000003784: 81830680
	s_delay_alu instid0(SALU_CYCLE_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000003788: BF87009A
	v_rcp_iflag_f32_e32 v1, s7                                 // 00000000378C: 7E025607
	v_add_nc_u32_e32 v0, 37, v2                                // 000000003790: 4A0004A5
	s_delay_alu instid0(TRANS32_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_4)// 000000003794: BF870235
	v_readfirstlane_b32 s2, v1                                 // 000000003798: 7E040501
	v_sub_nc_u32_e32 v1, 0, v2                                 // 00000000379C: 4C020480
	v_mul_lo_u32 v12, v2, 13                                   // 0000000037A0: D72C000C 00011B02
	v_sub_nc_u32_e32 v3, 0, v0                                 // 0000000037A8: 4C060080
	s_mul_f32 s2, s2, 0x4f7ffffe                               // 0000000037AC: A202FF02 4F7FFFFE
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(SALU_CYCLE_2)// 0000000037B4: BF870513
	v_max_i32_e32 v1, v2, v1                                   // 0000000037B8: 24020302
	s_cvt_u32_f32 s2, s2                                       // 0000000037BC: BE826702
	s_delay_alu instid0(SALU_CYCLE_3) | instskip(NEXT) | instid1(VALU_DEP_3)// 0000000037C0: BF87019B
	s_mul_i32 s3, s3, s2                                       // 0000000037C4: 96030203
	v_ashrrev_i32_e32 v13, 31, v12                             // 0000000037C8: 341A189F
	s_mul_hi_u32 s3, s2, s3                                    // 0000000037CC: 96830302
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 0000000037D0: BF870499
	s_add_co_i32 s2, s2, s3                                    // 0000000037D4: 81020302
	v_mul_hi_u32 v4, v1, s2                                    // 0000000037D8: D72D0004 00000501
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000037E0: BF870091
	v_mul_lo_u32 v4, v4, s6                                    // 0000000037E4: D72C0004 00000D04
	v_dual_sub_nc_u32 v1, v1, v4 :: v_dual_max_i32 v3, v0, v3  // 0000000037EC: CF517101 00040100 03000301
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 0000000037F8: BF870121
	v_mul_hi_u32 v5, v3, s2                                    // 0000000037FC: D72D0005 00000503
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000003804: F4004000 F8000000
	v_subrev_nc_u32_e32 v4, s6, v1                             // 00000000380C: 4E080206
	v_cmp_le_u32_e32 vcc_lo, s6, v1                            // 000000003810: 7C960206
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_4)// 000000003814: BF870212
	v_cndmask_b32_e32 v1, v1, v4, vcc_lo                       // 000000003818: 02020901
	v_mul_lo_u32 v5, v5, s6                                    // 00000000381C: D72C0005 00000D05
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000003824: BF870112
	v_subrev_nc_u32_e32 v4, s6, v1                             // 000000003828: 4E080206
	v_sub_nc_u32_e32 v3, v3, v5                                // 00000000382C: 4C060B03
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000003830: BF870121
	v_subrev_nc_u32_e32 v5, s6, v3                             // 000000003834: 4E0A0606
	v_cmp_le_u32_e32 vcc_lo, s6, v3                            // 000000003838: 7C960606
	v_dual_cndmask_b32 v3, v3, v5, vcc_lo :: v_dual_ashrrev_i32 v5, 31, v2// 00000000383C: CF256103 6A05009F 05000203
	v_cmp_le_u32_e32 vcc_lo, s6, v1                            // 000000003848: 7C960206
	v_mov_b32_e32 v2, 0x5a5a5a5c                               // 00000000384C: 7E0402FF 5A5A5A5C
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 000000003854: BF8701B3
	v_subrev_nc_u32_e32 v6, s6, v3                             // 000000003858: 4E0C0606
	v_cndmask_b32_e32 v1, v1, v4, vcc_lo                       // 00000000385C: 02020901
	v_cmp_le_u32_e32 vcc_lo, s6, v3                            // 000000003860: 7C960606
	v_dual_mov_b32 v4, 0x5a5a5a5e :: v_dual_cndmask_b32 v3, v3, v6// 000000003864: CA1200FF 04020D03 5A5A5A5E
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000003870: BF870123
	v_dual_ashrrev_i32 v0, 31, v0 :: v_dual_bitop2_b32 v1, v1, v5 bitop3:0x14// 000000003874: CF59209F 00000101 01140500
	v_mov_b32_e32 v6, 0x5a5a5a60                               // 000000003880: 7E0C02FF 5A5A5A60
	v_dual_sub_nc_u32 v1, v1, v5 :: v_dual_bitop2_b32 v3, v3, v0 bitop3:0x14// 000000003888: CF512101 00050103 03140001
	s_delay_alu instid0(VALU_DEP_1)                            // 000000003894: BF870001
	v_dual_mov_b32 v5, 0x5a5a5a5f :: v_dual_sub_nc_u32 v0, v3, v0// 000000003898: CA2800FF 05000103 5A5A5A5F
	s_wait_kmcnt 0x0                                           // 0000000038A4: BFC70000
	s_clause 0x1                                               // 0000000038A8: BF850001
	global_load_b32 v16, v1, s[2:3] scale_offset               // 0000000038AC: EE050002 00010010 00000001
	global_load_b32 v17, v0, s[2:3] scale_offset               // 0000000038B8: EE050002 00010011 00000000
	global_load_b32 v18, v1, s[4:5] scale_offset               // 0000000038C4: EE050004 00010012 00000001
	s_wait_xcnt 0x1                                            // 0000000038D0: BFC50001
	v_mov_b32_e32 v0, 0x5a5a5a5a                               // 0000000038D4: 7E0002FF 5A5A5A5A
	v_mov_b32_e32 v3, 0x5a5a5a5d                               // 0000000038DC: 7E0602FF 5A5A5A5D
	s_wait_loadcnt 0x2                                         // 0000000038E4: BFC00002
	s_wait_xcnt 0x0                                            // 0000000038E8: BFC50000
	v_dual_mov_b32 v1, 0x5a5a5a5b :: v_dual_lshrrev_b32 v14, 16, v16// 0000000038EC: CA2A00FF 010E2090 5A5A5A5B
	s_wait_loadcnt 0x1                                         // 0000000038F8: BFC00001
	s_delay_alu instid0(VALU_DEP_1)                            // 0000000038FC: BF870001
	v_and_or_b32 v20, 0xffff0000, v17, v14                     // 000000003900: D6570014 043A22FF FFFF0000
	v_lshl_add_u64 v[14:15], v[12:13], 2, s[0:1]               // 00000000390C: D652000E 0001050C
	s_wait_loadcnt 0x0                                         // 000000003914: BFC00000
	v_cvt_sr_fp8_f32 v0, v16, v18 byte_sel:1                   // 000000003918: D76B2000 00022510
	v_cvt_sr_bf8_f32 v1, v16, v18 byte_sel:3                   // 000000003920: D76C6001 00022510
	v_cvt_sr_fp8_f16 v2, v20, v18 op_sel:[1,0,0] byte_sel:2    // 000000003928: D7744802 00022514
	v_cvt_sr_bf8_f16 v3, v20, v18                              // 000000003930: D7750003 00022514
	v_cvt_pk_fp8_f16 v4, v20 op_sel:[0,1]                      // 000000003938: D7724004 00000114
	v_cvt_pk_bf8_f16 v5, -v20                                  // 000000003940: D7730005 20000114
	v_cvt_sr_pk_f16_f32 v6, v16, v17, v18                      // 000000003948: D7700006 044A2310
	v_cvt_sr_pk_bf16_f32 v7, v16, v17, v18                     // 000000003950: D76E0007 044A2310
	v_cvt_pk_f16_fp8 v8, v16 op_sel:[1,0]                      // 000000003958: D5F50808 00000110
	v_cvt_pk_f16_bf8 v9, v16                                   // 000000003960: 7E12ED10
	v_cvt_f16_fp8_e64 v10, v16 byte_sel:1                      // 000000003964: D5F7100A 00000110
	v_cvt_f16_bf8_e64 v11, v16 op_sel:[0,1] byte_sel:2         // 00000000396C: D5F8480B 00000110
	v_cvt_f16_fp8_e32 v19, v16                                 // 000000003974: 7E26EF10
	s_clause 0x3                                               // 000000003978: BF850003
	global_store_b128 v[14:15], v[4:7], off offset:16          // 00000000397C: EE07407C 02000000 0000100E
	global_store_b128 v[14:15], v[8:11], off offset:32         // 000000003988: EE07407C 04000000 0000200E
	global_store_b128 v[14:15], v[0:3], off                    // 000000003994: EE07407C 00000000 0000000E
	global_store_b32 v12, v19, s[0:1] offset:48 scale_offset   // 0000000039A0: EE068000 09810000 0000300C
	s_endpgm                                                   // 0000000039AC: BFB00000
	s_nop 0                                                    // 0000000039B0: BF800000
	s_nop 0                                                    // 0000000039B4: BF800000
	s_nop 0                                                    // 0000000039B8: BF800000
	s_nop 0                                                    // 0000000039BC: BF800000
	s_nop 0                                                    // 0000000039C0: BF800000
	s_nop 0                                                    // 0000000039C4: BF800000
	s_nop 0                                                    // 0000000039C8: BF800000
	s_nop 0                                                    // 0000000039CC: BF800000
	s_nop 0                                                    // 0000000039D0: BF800000
	s_nop 0                                                    // 0000000039D4: BF800000
	s_nop 0                                                    // 0000000039D8: BF800000
	s_nop 0                                                    // 0000000039DC: BF800000
	s_nop 0                                                    // 0000000039E0: BF800000
	s_nop 0                                                    // 0000000039E4: BF800000
	s_nop 0                                                    // 0000000039E8: BF800000
	s_nop 0                                                    // 0000000039EC: BF800000
	s_nop 0                                                    // 0000000039F0: BF800000
	s_nop 0                                                    // 0000000039F4: BF800000
	s_nop 0                                                    // 0000000039F8: BF800000
	s_nop 0                                                    // 0000000039FC: BF800000

0000000000003a00 <sel>:
	s_clause 0x1                                               // 000000003A00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000003A04: F4000080 F800002C
	s_load_b96 s[4:6], s[0:1], 0x10                            // 000000003A0C: F400A100 F8000010
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 000000003A14: 9303FF72 0004000C
	s_and_b32 s7, ttmp6, 15                                    // 000000003A1C: 8B078F72
	s_add_co_i32 s3, s3, 1                                     // 000000003A20: 81038103
	s_getreg_b32 s8, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000003A24: B888199C
	s_mul_i32 s3, ttmp9, s3                                    // 000000003A28: 96030375
	v_mov_b32_e32 v7, 0x5a5a5a61                               // 000000003A2C: 7E0E02FF 5A5A5A61
	s_add_co_i32 s7, s7, s3                                    // 000000003A34: 81070307
	v_mov_b32_e32 v8, 0x5a5a5a62                               // 000000003A38: 7E1002FF 5A5A5A62
	v_mov_b32_e32 v9, 0x5a5a5a63                               // 000000003A40: 7E1202FF 5A5A5A63
	s_wait_kmcnt 0x0                                           // 000000003A48: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000003A4C: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s8, 0                                         // 000000003A54: BF068008
	s_cselect_b32 s3, ttmp9, s7                                // 000000003A58: 98030775
	s_abs_i32 s6, s6                                           // 000000003A5C: BE861506
	v_mad_u32 v0, s3, s2, v0                                   // 000000003A60: D6350000 04000403
	s_cvt_f32_u32 s7, s6                                       // 000000003A68: BE876506
	s_sub_co_i32 s3, 0, s6                                     // 000000003A6C: 81830680
	s_delay_alu instid0(SALU_CYCLE_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000003A70: BF87009A
	v_rcp_iflag_f32_e32 v1, s7                                 // 000000003A74: 7E025607
	v_sub_nc_u32_e32 v2, 0, v0                                 // 000000003A78: 4C040080
	s_delay_alu instid0(TRANS32_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_4)// 000000003A7C: BF870235
	v_readfirstlane_b32 s2, v1                                 // 000000003A80: 7E040501
	v_add_nc_u32_e32 v1, 37, v0                                // 000000003A84: 4A0200A5
	v_mul_lo_u32 v10, v0, 14                                   // 000000003A88: D72C000A 00011D00
	v_max_i32_e32 v2, v0, v2                                   // 000000003A90: 24040500
	s_mul_f32 s2, s2, 0x4f7ffffe                               // 000000003A94: A202FF02 4F7FFFFE
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(SALU_CYCLE_2)// 000000003A9C: BF870513
	v_sub_nc_u32_e32 v3, 0, v1                                 // 000000003AA0: 4C060280
	s_cvt_u32_f32 s2, s2                                       // 000000003AA4: BE826702
	s_delay_alu instid0(SALU_CYCLE_3) | instskip(NEXT) | instid1(VALU_DEP_3)// 000000003AA8: BF87019B
	s_mul_i32 s3, s3, s2                                       // 000000003AAC: 96030203
	v_ashrrev_i32_e32 v11, 31, v10                             // 000000003AB0: 3416149F
	s_mul_hi_u32 s3, s2, s3                                    // 000000003AB4: 96830302
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 000000003AB8: BF870499
	s_add_co_i32 s2, s2, s3                                    // 000000003ABC: 81020302
	v_mul_hi_u32 v4, v2, s2                                    // 000000003AC0: D72D0004 00000502
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000003AC8: BF870091
	v_mul_lo_u32 v4, v4, s6                                    // 000000003ACC: D72C0004 00000D04
	v_dual_sub_nc_u32 v2, v2, v4 :: v_dual_max_i32 v3, v1, v3  // 000000003AD4: CF517102 00040101 03000302
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000003AE0: BF870121
	v_mul_hi_u32 v5, v3, s2                                    // 000000003AE4: D72D0005 00000503
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000003AEC: F4004000 F8000000
	v_subrev_nc_u32_e32 v4, s6, v2                             // 000000003AF4: 4E080406
	v_cmp_le_u32_e32 vcc_lo, s6, v2                            // 000000003AF8: 7C960406
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_4)// 000000003AFC: BF870212
	v_cndmask_b32_e32 v2, v2, v4, vcc_lo                       // 000000003B00: 02040902
	v_mul_lo_u32 v5, v5, s6                                    // 000000003B04: D72C0005 00000D05
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 000000003B0C: BF8701B2
	v_subrev_nc_u32_e32 v4, s6, v2                             // 000000003B10: 4E080406
	s_wait_kmcnt 0x0                                           // 000000003B14: BFC70000
	v_lshl_add_u64 v[12:13], v[10:11], 2, s[0:1]               // 000000003B18: D652000C 0001050A
	v_sub_nc_u32_e32 v3, v3, v5                                // 000000003B20: 4C060B03
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000003B24: BF870121
	v_subrev_nc_u32_e32 v5, s6, v3                             // 000000003B28: 4E0A0606
	v_cmp_le_u32_e32 vcc_lo, s6, v3                            // 000000003B2C: 7C960606
	v_dual_cndmask_b32 v3, v3, v5, vcc_lo :: v_dual_ashrrev_i32 v5, 31, v0// 000000003B30: CF256103 6A05009F 05000003
	v_cmp_le_u32_e32 vcc_lo, s6, v2                            // 000000003B3C: 7C960406
	v_dual_mov_b32 v0, 0x5a5a5a5a :: v_dual_ashrrev_i32 v1, 31, v1// 000000003B40: CA2C00FF 0000029F 5A5A5A5A
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_3) | instid1(VALU_DEP_3)// 000000003B4C: BF8701C3
	v_subrev_nc_u32_e32 v6, s6, v3                             // 000000003B50: 4E0C0606
	v_cndmask_b32_e32 v2, v2, v4, vcc_lo                       // 000000003B54: 02040902
	v_cmp_le_u32_e32 vcc_lo, s6, v3                            // 000000003B58: 7C960606
	v_mov_b32_e32 v4, 0x5a5a5a5e                               // 000000003B5C: 7E0802FF 5A5A5A5E
	v_dual_cndmask_b32 v3, v3, v6, vcc_lo :: v_dual_bitop2_b32 v2, v2, v5 bitop3:0x14// 000000003B64: CF252103 6A060102 02140503
	v_mov_b32_e32 v6, 0x5a5a5a60                               // 000000003B70: 7E0C02FF 5A5A5A60
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_3)// 000000003B78: BF870192
	v_sub_nc_u32_e32 v2, v2, v5                                // 000000003B7C: 4C040B02
	v_xor_b32_e32 v3, v3, v1                                   // 000000003B80: 3A060303
	v_mov_b32_e32 v5, 0x5a5a5a5f                               // 000000003B84: 7E0A02FF 5A5A5A5F
	s_delay_alu instid0(VALU_DEP_2)                            // 000000003B8C: BF870002
	v_sub_nc_u32_e32 v1, v3, v1                                // 000000003B90: 4C020303
	s_clause 0x2                                               // 000000003B94: BF850002
	global_load_b32 v14, v2, s[4:5] scale_offset               // 000000003B98: EE050004 0001000E 00000002
	global_load_b32 v15, v2, s[2:3] scale_offset               // 000000003BA4: EE050002 0001000F 00000002
	global_load_b32 v16, v1, s[2:3] scale_offset               // 000000003BB0: EE050002 00010010 00000001
	s_wait_xcnt 0x0                                            // 000000003BBC: BFC50000
	v_mov_b32_e32 v1, 0x5a5a5a5b                               // 000000003BC0: 7E0202FF 5A5A5A5B
	v_mov_b32_e32 v2, 0x5a5a5a5c                               // 000000003BC8: 7E0402FF 5A5A5A5C
	v_mov_b32_e32 v3, 0x5a5a5a5d                               // 000000003BD0: 7E0602FF 5A5A5A5D
	s_wait_loadcnt 0x0                                         // 000000003BD8: BFC00000
	v_cvt_f32_fp8_e64 v0, v15 byte_sel:1                       // 000000003BDC: D5EC1000 0000010F
	v_cvt_f32_fp8_e64 v1, v15 byte_sel:2                       // 000000003BE4: D5EC0801 0000010F
	v_cvt_f32_bf8_e64 v2, v15 byte_sel:3                       // 000000003BEC: D5ED1802 0000010F
	v_cvt_f32_bf8_e64 v3, v15 byte_sel:1                       // 000000003BF4: D5ED1003 0000010F
	v_cvt_sr_fp8_f32 v4, v15, v14 byte_sel:2 clamp             // 000000003BFC: D76BC004 00021D0F
	v_cvt_sr_fp8_f32 v5, v16, v14 clamp                        // 000000003C04: D76B8005 00021D10
	v_cvt_pk_fp8_f32 v6, v15, v16 op_sel:[0,0,1] clamp         // 000000003C0C: D769C006 0002210F
	v_cvt_pk_fp8_f32 v7, v16, v15 clamp                        // 000000003C14: D7698007 00021F10
	v_cvt_f32_fp8_e64 v8, v15 byte_sel:2 clamp                 // 000000003C1C: D5EC8808 0000010F
	v_cvt_f32_fp8_e64 v9, v15 clamp                            // 000000003C24: D5EC8009 0000010F
	v_cvt_pk_f32_fp8_e64 v[10:11], v15 op_sel:[1,0]            // 000000003C2C: D5EE080A 0000010F
	v_cvt_pk_f32_bf8_e64 v[14:15], v15 op_sel:[1,0]            // 000000003C34: D5EF080E 0000010F
	s_clause 0x3                                               // 000000003C3C: BF850003
	global_store_b128 v[12:13], v[0:3], off                    // 000000003C40: EE07407C 00000000 0000000C
	global_store_b128 v[12:13], v[4:7], off offset:16          // 000000003C4C: EE07407C 02000000 0000100C
	global_store_b128 v[12:13], v[8:11], off offset:32         // 000000003C58: EE07407C 04000000 0000200C
	global_store_b64 v[12:13], v[14:15], off offset:48         // 000000003C64: EE06C07C 07000000 0000300C
	s_endpgm                                                   // 000000003C70: BFB00000
	s_nop 0                                                    // 000000003C74: BF800000
	s_nop 0                                                    // 000000003C78: BF800000
	s_nop 0                                                    // 000000003C7C: BF800000
	s_nop 0                                                    // 000000003C80: BF800000
	s_nop 0                                                    // 000000003C84: BF800000
	s_nop 0                                                    // 000000003C88: BF800000
	s_nop 0                                                    // 000000003C8C: BF800000
	s_nop 0                                                    // 000000003C90: BF800000
	s_nop 0                                                    // 000000003C94: BF800000
	s_nop 0                                                    // 000000003C98: BF800000
	s_nop 0                                                    // 000000003C9C: BF800000
	s_nop 0                                                    // 000000003CA0: BF800000
	s_nop 0                                                    // 000000003CA4: BF800000
	s_nop 0                                                    // 000000003CA8: BF800000
	s_nop 0                                                    // 000000003CAC: BF800000
	s_nop 0                                                    // 000000003CB0: BF800000
	s_nop 0                                                    // 000000003CB4: BF800000
	s_nop 0                                                    // 000000003CB8: BF800000
	s_nop 0                                                    // 000000003CBC: BF800000
	s_nop 0                                                    // 000000003CC0: BF800000
	s_nop 0                                                    // 000000003CC4: BF800000
	s_nop 0                                                    // 000000003CC8: BF800000
	s_nop 0                                                    // 000000003CCC: BF800000
	s_nop 0                                                    // 000000003CD0: BF800000
	s_nop 0                                                    // 000000003CD4: BF800000
	s_nop 0                                                    // 000000003CD8: BF800000
	s_nop 0                                                    // 000000003CDC: BF800000
	s_nop 0                                                    // 000000003CE0: BF800000
	s_nop 0                                                    // 000000003CE4: BF800000
	s_nop 0                                                    // 000000003CE8: BF800000
	s_nop 0                                                    // 000000003CEC: BF800000
	s_nop 0                                                    // 000000003CF0: BF800000
	s_nop 0                                                    // 000000003CF4: BF800000
	s_nop 0                                                    // 000000003CF8: BF800000
	s_nop 0                                                    // 000000003CFC: BF800000

0000000000003d00 <dpp>:
	s_clause 0x1                                               // 000000003D00: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000003D04: F4000080 F800002C
	s_load_b96 s[4:6], s[0:1], 0x10                            // 000000003D0C: F400A100 F8000010
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 000000003D14: 9303FF72 0004000C
	s_and_b32 s7, ttmp6, 15                                    // 000000003D1C: 8B078F72
	s_add_co_i32 s3, s3, 1                                     // 000000003D20: 81038103
	s_getreg_b32 s8, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000003D24: B888199C
	s_mul_i32 s3, ttmp9, s3                                    // 000000003D28: 96030375
	v_mov_b32_e32 v7, 0x5a5a5a61                               // 000000003D2C: 7E0E02FF 5A5A5A61
	s_add_co_i32 s7, s7, s3                                    // 000000003D34: 81070307
	v_mov_b32_e32 v10, 0x5a5a5a62                              // 000000003D38: 7E1402FF 5A5A5A62
	v_mov_b32_e32 v11, 0x5a5a5a63                              // 000000003D40: 7E1602FF 5A5A5A63
	s_wait_kmcnt 0x0                                           // 000000003D48: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000003D4C: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s8, 0                                         // 000000003D54: BF068008
	s_cselect_b32 s3, ttmp9, s7                                // 000000003D58: 98030775
	s_abs_i32 s6, s6                                           // 000000003D5C: BE861506
	v_mad_u32 v0, s3, s2, v0                                   // 000000003D60: D6350000 04000403
	s_cvt_f32_u32 s7, s6                                       // 000000003D68: BE876506
	s_sub_co_i32 s3, 0, s6                                     // 000000003D6C: 81830680
	s_delay_alu instid0(SALU_CYCLE_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000003D70: BF87009A
	v_rcp_iflag_f32_e32 v1, s7                                 // 000000003D74: 7E025607
	v_sub_nc_u32_e32 v2, 0, v0                                 // 000000003D78: 4C040080
	s_delay_alu instid0(TRANS32_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_4)// 000000003D7C: BF870235
	v_readfirstlane_b32 s2, v1                                 // 000000003D80: 7E040501
	v_add_nc_u32_e32 v1, 37, v0                                // 000000003D84: 4A0200A5
	v_mul_lo_u32 v8, v0, 10                                    // 000000003D88: D72C0008 00011500
	v_max_i32_e32 v2, v0, v2                                   // 000000003D90: 24040500
	s_mul_f32 s2, s2, 0x4f7ffffe                               // 000000003D94: A202FF02 4F7FFFFE
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(SALU_CYCLE_2)// 000000003D9C: BF870513
	v_sub_nc_u32_e32 v3, 0, v1                                 // 000000003DA0: 4C060280
	s_cvt_u32_f32 s2, s2                                       // 000000003DA4: BE826702
	s_delay_alu instid0(SALU_CYCLE_3) | instskip(NEXT) | instid1(VALU_DEP_3)// 000000003DA8: BF87019B
	s_mul_i32 s3, s3, s2                                       // 000000003DAC: 96030203
	v_ashrrev_i32_e32 v9, 31, v8                               // 000000003DB0: 3412109F
	s_mul_hi_u32 s3, s2, s3                                    // 000000003DB4: 96830302
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 000000003DB8: BF870499
	s_add_co_i32 s2, s2, s3                                    // 000000003DBC: 81020302
	v_mul_hi_u32 v4, v2, s2                                    // 000000003DC0: D72D0004 00000502
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000003DC8: BF870091
	v_mul_lo_u32 v4, v4, s6                                    // 000000003DCC: D72C0004 00000D04
	v_dual_sub_nc_u32 v2, v2, v4 :: v_dual_max_i32 v3, v1, v3  // 000000003DD4: CF517102 00040101 03000302
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000003DE0: BF870121
	v_mul_hi_u32 v5, v3, s2                                    // 000000003DE4: D72D0005 00000503
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000003DEC: F4004000 F8000000
	v_subrev_nc_u32_e32 v4, s6, v2                             // 000000003DF4: 4E080406
	v_cmp_le_u32_e32 vcc_lo, s6, v2                            // 000000003DF8: 7C960406
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_4)// 000000003DFC: BF870212
	v_cndmask_b32_e32 v2, v2, v4, vcc_lo                       // 000000003E00: 02040902
	v_mul_lo_u32 v5, v5, s6                                    // 000000003E04: D72C0005 00000D05
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 000000003E0C: BF8701B2
	v_subrev_nc_u32_e32 v4, s6, v2                             // 000000003E10: 4E080406
	s_wait_kmcnt 0x0                                           // 000000003E14: BFC70000
	v_lshl_add_u64 v[8:9], v[8:9], 2, s[0:1]                   // 000000003E18: D6520008 00010508
	v_sub_nc_u32_e32 v3, v3, v5                                // 000000003E20: 4C060B03
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000003E24: BF870121
	v_subrev_nc_u32_e32 v5, s6, v3                             // 000000003E28: 4E0A0606
	v_cmp_le_u32_e32 vcc_lo, s6, v3                            // 000000003E2C: 7C960606
	v_dual_cndmask_b32 v3, v3, v5, vcc_lo :: v_dual_ashrrev_i32 v5, 31, v0// 000000003E30: CF256103 6A05009F 05000003
	v_cmp_le_u32_e32 vcc_lo, s6, v2                            // 000000003E3C: 7C960406
	v_dual_mov_b32 v0, 0x5a5a5a5a :: v_dual_ashrrev_i32 v1, 31, v1// 000000003E40: CA2C00FF 0000029F 5A5A5A5A
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_3) | instid1(VALU_DEP_3)// 000000003E4C: BF8701C3
	v_subrev_nc_u32_e32 v6, s6, v3                             // 000000003E50: 4E0C0606
	v_cndmask_b32_e32 v2, v2, v4, vcc_lo                       // 000000003E54: 02040902
	v_cmp_le_u32_e32 vcc_lo, s6, v3                            // 000000003E58: 7C960606
	v_mov_b32_e32 v4, 0x5a5a5a5e                               // 000000003E5C: 7E0802FF 5A5A5A5E
	v_dual_cndmask_b32 v3, v3, v6, vcc_lo :: v_dual_bitop2_b32 v2, v2, v5 bitop3:0x14// 000000003E64: CF252103 6A060102 02140503
	v_mov_b32_e32 v6, 0x5a5a5a60                               // 000000003E70: 7E0C02FF 5A5A5A60
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_3)// 000000003E78: BF870192
	v_sub_nc_u32_e32 v2, v2, v5                                // 000000003E7C: 4C040B02
	v_xor_b32_e32 v3, v3, v1                                   // 000000003E80: 3A060303
	v_mov_b32_e32 v5, 0x5a5a5a5f                               // 000000003E84: 7E0A02FF 5A5A5A5F
	s_delay_alu instid0(VALU_DEP_2)                            // 000000003E8C: BF870002
	v_sub_nc_u32_e32 v1, v3, v1                                // 000000003E90: 4C020303
	s_clause 0x2                                               // 000000003E94: BF850002
	global_load_b32 v12, v2, s[4:5] scale_offset               // 000000003E98: EE050004 0001000C 00000002
	global_load_b32 v13, v2, s[2:3] scale_offset               // 000000003EA4: EE050002 0001000D 00000002
	global_load_b32 v14, v1, s[2:3] scale_offset               // 000000003EB0: EE050002 0001000E 00000001
	s_wait_xcnt 0x0                                            // 000000003EBC: BFC50000
	v_mov_b32_e32 v1, 0x5a5a5a5b                               // 000000003EC0: 7E0202FF 5A5A5A5B
	v_mov_b32_e32 v2, 0x5a5a5a5c                               // 000000003EC8: 7E0402FF 5A5A5A5C
	v_mov_b32_e32 v3, 0x5a5a5a5d                               // 000000003ED0: 7E0602FF 5A5A5A5D
	s_wait_loadcnt 0x0                                         // 000000003ED8: BFC00000
	s_nop 1                                                    // 000000003EDC: BF800001
	v_cvt_f32_fp8_dpp v0, v13 quad_perm:[1,0,3,2] row_mask:0xf bank_mask:0xf// 000000003EE0: 7E00D8FA FF00B10D
	v_cvt_f32_bf8_dpp v1, v13 dpp8:[7,6,5,4,3,2,1,0]           // 000000003EE8: 7E02DAE9 0539770D
	v_cvt_f32_fp8_e64_dpp v2, v13 byte_sel:2 row_shr:2 row_mask:0xf bank_mask:0xf// 000000003EF0: D5EC0802 000000FA FF01120D
	v_cvt_f32_bf8_e64_dpp v3, v13 byte_sel:1 dpp8:[1,0,3,2,5,4,7,6]// 000000003EFC: D5ED1003 000000E9 DE54C10D
	v_cvt_pk_fp8_f32_e64_dpp v4, v13, v14 op_sel:[0,0,1] row_mirror row_mask:0xf bank_mask:0x5// 000000003F08: D7694004 00021CFA F501400D
	v_cvt_pk_bf8_f32_e64_dpp v5, v13, v14 dpp8:[2,3,0,1,6,7,4,5]// 000000003F14: D76A0005 00021CE9 B3E21A0D
	v_cvt_sr_pk_f16_f32_e64_dpp v6, v13, v14, v12 quad_perm:[2,3,0,1] row_mask:0x1 bank_mask:0xf// 000000003F20: D7700006 04321CFA 1F004E0D
	v_cvt_sr_pk_bf16_f32_e64_dpp v7, v13, v14, v12 dpp8:[7,6,5,4,3,2,1,0]// 000000003F2C: D76E0007 04321CE9 0539770D
	v_cvt_f32_fp8_e64_dpp v10, v13 byte_sel:3 row_shl:1 row_mask:0xf bank_mask:0xf bound_ctrl:1// 000000003F38: D5EC180A 000000FA FF09010D
	v_cvt_pk_fp8_f32_e64_dpp v11, v13, v14 clamp quad_perm:[1,0,3,0] row_mask:0xf bank_mask:0xf// 000000003F44: D769800B 00021CFA FF00B10D
	s_clause 0x2                                               // 000000003F50: BF850002
	global_store_b128 v[8:9], v[0:3], off                      // 000000003F54: EE07407C 00000000 00000008
	global_store_b128 v[8:9], v[4:7], off offset:16            // 000000003F60: EE07407C 02000000 00001008
	global_store_b64 v[8:9], v[10:11], off offset:32           // 000000003F6C: EE06C07C 05000000 00002008
	s_endpgm                                                   // 000000003F78: BFB00000
	s_nop 0                                                    // 000000003F7C: BF800000
	s_nop 0                                                    // 000000003F80: BF800000
	s_nop 0                                                    // 000000003F84: BF800000
	s_nop 0                                                    // 000000003F88: BF800000
	s_nop 0                                                    // 000000003F8C: BF800000
	s_nop 0                                                    // 000000003F90: BF800000
	s_nop 0                                                    // 000000003F94: BF800000
	s_nop 0                                                    // 000000003F98: BF800000
	s_nop 0                                                    // 000000003F9C: BF800000
	s_nop 0                                                    // 000000003FA0: BF800000
	s_nop 0                                                    // 000000003FA4: BF800000
	s_nop 0                                                    // 000000003FA8: BF800000
	s_nop 0                                                    // 000000003FAC: BF800000
	s_nop 0                                                    // 000000003FB0: BF800000
	s_nop 0                                                    // 000000003FB4: BF800000
	s_nop 0                                                    // 000000003FB8: BF800000
	s_nop 0                                                    // 000000003FBC: BF800000
	s_nop 0                                                    // 000000003FC0: BF800000
	s_nop 0                                                    // 000000003FC4: BF800000
	s_nop 0                                                    // 000000003FC8: BF800000
	s_nop 0                                                    // 000000003FCC: BF800000
	s_nop 0                                                    // 000000003FD0: BF800000
	s_nop 0                                                    // 000000003FD4: BF800000
	s_nop 0                                                    // 000000003FD8: BF800000
	s_nop 0                                                    // 000000003FDC: BF800000
	s_nop 0                                                    // 000000003FE0: BF800000
	s_nop 0                                                    // 000000003FE4: BF800000
	s_nop 0                                                    // 000000003FE8: BF800000
	s_nop 0                                                    // 000000003FEC: BF800000
	s_nop 0                                                    // 000000003FF0: BF800000
	s_nop 0                                                    // 000000003FF4: BF800000
	s_nop 0                                                    // 000000003FF8: BF800000
	s_nop 0                                                    // 000000003FFC: BF800000

0000000000004000 <nulls>:
	s_clause 0x1                                               // 000000004000: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000004004: F4000080 F800002C
	s_load_b96 s[4:6], s[0:1], 0x10                            // 00000000400C: F400A100 F8000010
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 000000004014: 9303FF72 0004000C
	s_and_b32 s7, ttmp6, 15                                    // 00000000401C: 8B078F72
	s_add_co_i32 s3, s3, 1                                     // 000000004020: 81038103
	s_getreg_b32 s8, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000004024: B888199C
	s_mul_i32 s3, ttmp9, s3                                    // 000000004028: 96030375
	s_wait_xcnt 0x0                                            // 00000000402C: BFC50000
	s_load_b64 s[0:1], s[0:1], 0x0                             // 000000004030: F4002000 F8000000
	s_add_co_i32 s7, s7, s3                                    // 000000004038: 81070307
	s_wait_kmcnt 0x0                                           // 00000000403C: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000004040: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s8, 0                                         // 000000004048: BF068008
	s_cselect_b32 s3, ttmp9, s7                                // 00000000404C: 98030775
	s_abs_i32 s6, s6                                           // 000000004050: BE861506
	v_mad_u32 v0, s3, s2, v0                                   // 000000004054: D6350000 04000403
	s_cvt_f32_u32 s7, s6                                       // 00000000405C: BE876506
	s_sub_co_i32 s3, 0, s6                                     // 000000004060: 81830680
	s_delay_alu instid0(SALU_CYCLE_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000004064: BF87009A
	v_rcp_iflag_f32_e32 v1, s7                                 // 000000004068: 7E025607
	v_sub_nc_u32_e32 v2, 0, v0                                 // 00000000406C: 4C040080
	s_delay_alu instid0(TRANS32_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000004070: BF870115
	v_readfirstlane_b32 s2, v1                                 // 000000004074: 7E040501
	v_dual_add_nc_u32 v1, 1, v0 :: v_dual_max_i32 v2, v0, v2   // 000000004078: CF417081 00000100 02000201
	s_mul_f32 s2, s2, 0x4f7ffffe                               // 000000004084: A202FF02 4F7FFFFE
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(SALU_CYCLE_2)// 00000000408C: BF870511
	v_sub_nc_u32_e32 v3, 0, v1                                 // 000000004090: 4C060280
	s_cvt_u32_f32 s2, s2                                       // 000000004094: BE826702
	s_delay_alu instid0(SALU_CYCLE_3) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 000000004098: BF87049B
	s_mul_i32 s3, s3, s2                                       // 00000000409C: 96030203
	s_mul_hi_u32 s3, s2, s3                                    // 0000000040A0: 96830302
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 0000000040A4: BF870499
	s_add_co_i32 s2, s2, s3                                    // 0000000040A8: 81020302
	v_mul_hi_u32 v4, v2, s2                                    // 0000000040AC: D72D0004 00000502
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000040B4: BF870091
	v_mul_lo_u32 v4, v4, s6                                    // 0000000040B8: D72C0004 00000D04
	v_dual_sub_nc_u32 v2, v2, v4 :: v_dual_max_i32 v3, v1, v3  // 0000000040C0: CF517102 00040101 03000302
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 0000000040CC: BF870111
	v_mul_hi_u32 v5, v3, s2                                    // 0000000040D0: D72D0005 00000503
	v_subrev_nc_u32_e32 v4, s6, v2                             // 0000000040D8: 4E080406
	v_cmp_le_u32_e32 vcc_lo, s6, v2                            // 0000000040DC: 7C960406
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_4)// 0000000040E0: BF870212
	v_cndmask_b32_e32 v2, v2, v4, vcc_lo                       // 0000000040E4: 02040902
	v_mul_lo_u32 v5, v5, s6                                    // 0000000040E8: D72C0005 00000D05
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 0000000040F0: BF870112
	v_subrev_nc_u32_e32 v4, s6, v2                             // 0000000040F4: 4E080406
	v_sub_nc_u32_e32 v3, v3, v5                                // 0000000040F8: 4C060B03
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 0000000040FC: BF870121
	v_subrev_nc_u32_e32 v5, s6, v3                             // 000000004100: 4E0A0606
	v_cmp_le_u32_e32 vcc_lo, s6, v3                            // 000000004104: 7C960606
	v_dual_cndmask_b32 v3, v3, v5, vcc_lo :: v_dual_ashrrev_i32 v5, 31, v0// 000000004108: CF256103 6A05009F 05000003
	v_cmp_le_u32_e32 vcc_lo, s6, v2                            // 000000004114: 7C960406
	v_ashrrev_i32_e32 v1, 31, v1                               // 000000004118: 3402029F
	v_mul_lo_u32 v0, v0, 21                                    // 00000000411C: D72C0000 00012B00
	s_delay_alu instid0(VALU_DEP_4) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 000000004124: BF870134
	v_subrev_nc_u32_e32 v6, s6, v3                             // 000000004128: 4E0C0606
	v_cndmask_b32_e32 v2, v2, v4, vcc_lo                       // 00000000412C: 02040902
	v_cmp_le_u32_e32 vcc_lo, s6, v3                            // 000000004130: 7C960606
	v_dual_cndmask_b32 v3, v3, v6, vcc_lo :: v_dual_bitop2_b32 v2, v2, v5 bitop3:0x14// 000000004134: CF252103 6A060102 02140503
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000004140: BF870111
	v_sub_nc_u32_e32 v2, v2, v5                                // 000000004144: 4C040B02
	v_xor_b32_e32 v3, v3, v1                                   // 000000004148: 3A060303
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000414C: BF870001
	v_sub_nc_u32_e32 v1, v3, v1                                // 000000004150: 4C020303
	s_clause 0x1                                               // 000000004154: BF850001
	global_load_b32 v10, v2, s[4:5] scale_offset               // 000000004158: EE050004 0001000A 00000002
	global_load_b32 v11, v1, s[4:5] scale_offset               // 000000004164: EE050004 0001000B 00000001
	s_wait_xcnt 0x0                                            // 000000004170: BFC50000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000004174: 3402009F
	s_delay_alu instid0(VALU_DEP_1)                            // 000000004178: BF870001
	v_lshl_add_u64 v[8:9], v[0:1], 2, s[0:1]                   // 00000000417C: D6520008 00010500
	s_wait_loadcnt 0x0                                         // 000000004184: BFC00000
	v_mov_b32_e32 v50, v11                                     // 000000004188: 7E64030B
	v_mov_b32_e32 v51, v10                                     // 00000000418C: 7E66030A
	v_cvt_scalef32_pk8_fp8_f32 v[40:41], null, v50             // 000000004190: D6C30028 0002647C
	v_mov_b32_e32 v0, v40                                      // 000000004198: 7E000328
	v_mov_b32_e32 v1, v41                                      // 00000000419C: 7E020329
	v_mov_b32_e32 v2, v42                                      // 0000000041A0: 7E04032A
	v_mov_b32_e32 v3, v43                                      // 0000000041A4: 7E06032B
	v_mov_b32_e32 v4, v44                                      // 0000000041A8: 7E08032C
	v_mov_b32_e32 v5, v45                                      // 0000000041AC: 7E0A032D
	v_mov_b32_e32 v6, v46                                      // 0000000041B0: 7E0C032E
	v_mov_b32_e32 v7, v47                                      // 0000000041B4: 7E0E032F
	global_store_b64 v[8:9], v[0:1], off                       // 0000000041B8: EE06C07C 00000000 00000008
	s_wait_xcnt 0x0                                            // 0000000041C4: BFC50000
	v_mov_b32_e32 v50, v11                                     // 0000000041C8: 7E64030B
	v_mov_b32_e32 v51, v10                                     // 0000000041CC: 7E66030A
	v_cvt_scalef32_sr_pk16_bf6_f16 v[40:42], null, v51, v50    // 0000000041D0: D6D60028 04CA667C
	v_mov_b32_e32 v0, v40                                      // 0000000041D8: 7E000328
	v_mov_b32_e32 v1, v41                                      // 0000000041DC: 7E020329
	v_mov_b32_e32 v2, v42                                      // 0000000041E0: 7E04032A
	v_mov_b32_e32 v3, v43                                      // 0000000041E4: 7E06032B
	v_mov_b32_e32 v4, v44                                      // 0000000041E8: 7E08032C
	v_mov_b32_e32 v5, v45                                      // 0000000041EC: 7E0A032D
	v_mov_b32_e32 v6, v46                                      // 0000000041F0: 7E0C032E
	v_mov_b32_e32 v7, v47                                      // 0000000041F4: 7E0E032F
	global_store_b96 v[8:9], v[0:2], off offset:8              // 0000000041F8: EE07007C 00000000 00000808
	s_wait_xcnt 0x0                                            // 000000004204: BFC50000
	v_mov_b32_e32 v50, v11                                     // 000000004208: 7E64030B
	v_mov_b32_e32 v51, v10                                     // 00000000420C: 7E66030A
	v_cvt_scale_pk8_f32_fp8 v[40:47], null, v50                // 000000004210: D6AA0028 0002647C
	v_mov_b32_e32 v4, v40                                      // 000000004218: 7E080328
	v_mov_b32_e32 v5, v41                                      // 00000000421C: 7E0A0329
	v_mov_b32_e32 v6, v42                                      // 000000004220: 7E0C032A
	v_mov_b32_e32 v7, v43                                      // 000000004224: 7E0E032B
	v_mov_b32_e32 v0, v44                                      // 000000004228: 7E00032C
	v_mov_b32_e32 v1, v45                                      // 00000000422C: 7E02032D
	v_mov_b32_e32 v2, v46                                      // 000000004230: 7E04032E
	v_mov_b32_e32 v3, v47                                      // 000000004234: 7E06032F
	s_clause 0x1                                               // 000000004238: BF850001
	global_store_b128 v[8:9], v[4:7], off offset:20            // 00000000423C: EE07407C 02000000 00001408
	global_store_b128 v[8:9], v[0:3], off offset:36            // 000000004248: EE07407C 00000000 00002408
	s_wait_xcnt 0x0                                            // 000000004254: BFC50000
	v_mov_b32_e32 v50, v11                                     // 000000004258: 7E64030B
	v_mov_b32_e32 v51, v10                                     // 00000000425C: 7E66030A
	v_cvt_scale_pk16_f16_bf6 v[40:47], null, v50               // 000000004260: D6CA0028 0002647C
	v_mov_b32_e32 v4, v40                                      // 000000004268: 7E080328
	v_mov_b32_e32 v5, v41                                      // 00000000426C: 7E0A0329
	v_mov_b32_e32 v6, v42                                      // 000000004270: 7E0C032A
	v_mov_b32_e32 v7, v43                                      // 000000004274: 7E0E032B
	v_mov_b32_e32 v0, v44                                      // 000000004278: 7E00032C
	v_mov_b32_e32 v1, v45                                      // 00000000427C: 7E02032D
	v_mov_b32_e32 v2, v46                                      // 000000004280: 7E04032E
	v_mov_b32_e32 v3, v47                                      // 000000004284: 7E06032F
	s_clause 0x1                                               // 000000004288: BF850001
	global_store_b128 v[8:9], v[4:7], off offset:52            // 00000000428C: EE07407C 02000000 00003408
	global_store_b128 v[8:9], v[0:3], off offset:68            // 000000004298: EE07407C 00000000 00004408
	s_endpgm                                                   // 0000000042A4: BFB00000
	s_nop 0                                                    // 0000000042A8: BF800000
	s_nop 0                                                    // 0000000042AC: BF800000
	s_nop 0                                                    // 0000000042B0: BF800000
	s_nop 0                                                    // 0000000042B4: BF800000
	s_nop 0                                                    // 0000000042B8: BF800000
	s_nop 0                                                    // 0000000042BC: BF800000
	s_nop 0                                                    // 0000000042C0: BF800000
	s_nop 0                                                    // 0000000042C4: BF800000
	s_nop 0                                                    // 0000000042C8: BF800000
	s_nop 0                                                    // 0000000042CC: BF800000
	s_nop 0                                                    // 0000000042D0: BF800000
	s_nop 0                                                    // 0000000042D4: BF800000
	s_nop 0                                                    // 0000000042D8: BF800000
	s_nop 0                                                    // 0000000042DC: BF800000
	s_nop 0                                                    // 0000000042E0: BF800000
	s_nop 0                                                    // 0000000042E4: BF800000
	s_nop 0                                                    // 0000000042E8: BF800000
	s_nop 0                                                    // 0000000042EC: BF800000
	s_nop 0                                                    // 0000000042F0: BF800000
	s_nop 0                                                    // 0000000042F4: BF800000
	s_nop 0                                                    // 0000000042F8: BF800000
	s_nop 0                                                    // 0000000042FC: BF800000

0000000000004300 <pk>:
	s_clause 0x1                                               // 000000004300: BF850001
	s_load_b32 s2, s[0:1], 0x2c                                // 000000004304: F4000080 F800002C
	s_load_b96 s[4:6], s[0:1], 0x10                            // 00000000430C: F400A100 F8000010
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 000000004314: 9303FF72 0004000C
	s_and_b32 s7, ttmp6, 15                                    // 00000000431C: 8B078F72
	s_add_co_i32 s3, s3, 1                                     // 000000004320: 81038103
	s_getreg_b32 s8, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000004324: B888199C
	s_mul_i32 s3, ttmp9, s3                                    // 000000004328: 96030375
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000432C: BF870009
	s_add_co_i32 s7, s7, s3                                    // 000000004330: 81070307
	s_wait_kmcnt 0x0                                           // 000000004334: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000004338: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s8, 0                                         // 000000004340: BF068008
	s_cselect_b32 s3, ttmp9, s7                                // 000000004344: 98030775
	s_abs_i32 s6, s6                                           // 000000004348: BE861506
	v_mad_u32 v16, s3, s2, v0                                  // 00000000434C: D6350010 04000403
	s_cvt_f32_u32 s2, s6                                       // 000000004354: BE826506
	s_delay_alu instid0(SALU_CYCLE_3) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000004358: BF8700AB
	v_rcp_iflag_f32_e32 v0, s2                                 // 00000000435C: 7E005602
	s_sub_co_i32 s2, 0, s6                                     // 000000004360: 81820680
	v_sub_nc_u32_e32 v1, 0, v16                                // 000000004364: 4C022080
	s_delay_alu instid0(TRANS32_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_3)// 000000004368: BF8701A5
	v_readfirstlane_b32 s3, v0                                 // 00000000436C: 7E060500
	v_dual_add_nc_u32 v0, 1, v16 :: v_dual_add_nc_u32 v2, 37, v16// 000000004370: CF410081 001000A5 02001000
	v_dual_ashrrev_i32 v22, 31, v16 :: v_dual_max_i32 v1, v16, v1// 00000000437C: CF59709F 00100110 01000116
	s_mul_f32 s3, s3, 0x4f7ffffe                               // 000000004388: A203FF03 4F7FFFFE
	s_delay_alu instid0(SALU_CYCLE_3) | instskip(NEXT) | instid1(SALU_CYCLE_3)// 000000004390: BF87059B
	s_cvt_u32_f32 s7, s3                                       // 000000004394: BE876703
	s_mul_i32 s2, s2, s7                                       // 000000004398: 96020702
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000439C: BF870499
	s_mul_hi_u32 s2, s7, s2                                    // 0000000043A0: 96820207
	s_add_co_i32 s7, s7, s2                                    // 0000000043A4: 81070207
	s_load_b128 s[0:3], s[0:1], 0x0                            // 0000000043A8: F4004000 F8000000
	v_mul_hi_u32 v15, v1, s7                                   // 0000000043B0: D72D000F 00000F01
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000043B8: BF870091
	v_mul_lo_u32 v15, v15, s6                                  // 0000000043BC: D72C000F 00000D0F
	v_sub_nc_u32_e32 v1, v1, v15                               // 0000000043C4: 4C021F01
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 0000000043C8: BF870121
	v_subrev_nc_u32_e32 v15, s6, v1                            // 0000000043CC: 4E1E0206
	v_cmp_le_u32_e32 vcc_lo, s6, v1                            // 0000000043D0: 7C960206
	v_dual_cndmask_b32 v1, v1, v15 :: v_dual_add_nc_u32 v4, 0x4a, v16// 0000000043D4: CA601F01 010420FF 0000004A
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 0000000043E0: BF870111
	v_sub_nc_u32_e32 v12, 0, v4                                // 0000000043E4: 4C180880
	v_subrev_nc_u32_e32 v15, s6, v1                            // 0000000043E8: 4E1E0206
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000043EC: BF870092
	v_max_i32_e32 v12, v4, v12                                 // 0000000043F0: 24181904
	v_mul_hi_u32 v19, v12, s7                                  // 0000000043F4: D72D0013 00000F0C
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000043FC: BF870091
	v_mul_lo_u32 v19, v19, s6                                  // 000000004400: D72C0013 00000D13
	v_sub_nc_u32_e32 v12, v12, v19                             // 000000004408: 4C18270C
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000440C: BF8700A1
	v_subrev_nc_u32_e32 v19, s6, v12                           // 000000004410: 4E261806
	v_sub_nc_u32_e32 v3, 0xffffffdb, v16                       // 000000004414: 4C0620FF FFFFFFDB
	v_dual_sub_nc_u32 v11, 0, v0 :: v_dual_max_i32 v3, v2, v3  // 00000000441C: CF517080 00000102 0300030B
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000004428: BF870111
	v_dual_ashrrev_i32 v2, 31, v2 :: v_dual_max_i32 v11, v0, v11// 00000000442C: CF59709F 00020100 0B000B02
	v_mul_hi_u32 v18, v3, s7                                   // 000000004438: D72D0012 00000F03
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000004440: BF870112
	v_mul_hi_u32 v17, v11, s7                                  // 000000004444: D72D0011 00000F0B
	v_mul_lo_u32 v18, v18, s6                                  // 00000000444C: D72C0012 00000D12
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000004454: BF870112
	v_mul_lo_u32 v17, v17, s6                                  // 000000004458: D72C0011 00000D11
	v_sub_nc_u32_e32 v3, v3, v18                               // 000000004460: 4C062503
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000004464: BF870112
	v_sub_nc_u32_e32 v11, v11, v17                             // 000000004468: 4C16230B
	v_subrev_nc_u32_e32 v18, s6, v3                            // 00000000446C: 4E240606
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000004470: BF870122
	v_subrev_nc_u32_e32 v17, s6, v11                           // 000000004474: 4E221606
	v_cmp_le_u32_e32 vcc_lo, s6, v11                           // 000000004478: 7C961606
	v_dual_cndmask_b32 v11, v11, v17 :: v_dual_sub_nc_u32 v6, 0xffffff91, v16// 00000000447C: CA68230B 0B0620FF FFFFFF91
	v_cmp_le_u32_e32 vcc_lo, s6, v3                            // 000000004488: 7C960606
	v_add_nc_u32_e32 v8, 0xb9, v16                             // 00000000448C: 4A1020FF 000000B9
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 000000004494: BF870133
	v_subrev_nc_u32_e32 v17, s6, v11                           // 000000004498: 4E221606
	v_cndmask_b32_e32 v3, v3, v18, vcc_lo                      // 00000000449C: 02062503
	v_cmp_le_u32_e32 vcc_lo, s6, v12                           // 0000000044A0: 7C961806
	v_subrev_nc_u32_e32 v18, s6, v3                            // 0000000044A4: 4E240606
	v_cndmask_b32_e32 v12, v12, v19, vcc_lo                    // 0000000044A8: 0218270C
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 0000000044AC: BF8700A1
	v_subrev_nc_u32_e32 v19, s6, v12                           // 0000000044B0: 4E261806
	v_add_nc_u32_e32 v5, 0x6f, v16                             // 0000000044B4: 4A0A20FF 0000006F
	v_max_i32_e32 v6, v5, v6                                   // 0000000044BC: 240C0D05
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000044C0: BF870091
	v_mul_hi_u32 v20, v6, s7                                   // 0000000044C4: D72D0014 00000F06
	v_mul_lo_u32 v20, v20, s6                                  // 0000000044CC: D72C0014 00000D14
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000044D4: BF870091
	v_sub_nc_u32_e32 v6, v6, v20                               // 0000000044D8: 4C0C2906
	v_subrev_nc_u32_e32 v20, s6, v6                            // 0000000044DC: 4E280C06
	v_cmp_le_u32_e32 vcc_lo, s6, v6                            // 0000000044E0: 7C960C06
	s_delay_alu instid0(VALU_DEP_2)                            // 0000000044E4: BF870002
	v_cndmask_b32_e32 v6, v6, v20, vcc_lo                      // 0000000044E8: 020C2906
	v_cmp_le_u32_e32 vcc_lo, s6, v1                            // 0000000044EC: 7C960206
	v_dual_cndmask_b32 v1, v1, v15 :: v_dual_add_nc_u32 v10, 0xde, v16// 0000000044F0: CA601F01 010A20FF 000000DE
	v_cmp_le_u32_e32 vcc_lo, s6, v11                           // 0000000044FC: 7C961606
	v_cndmask_b32_e32 v11, v11, v17, vcc_lo                    // 000000004500: 0216230B
	v_cmp_le_u32_e32 vcc_lo, s6, v3                            // 000000004504: 7C960606
	v_subrev_nc_u32_e32 v15, s6, v6                            // 000000004508: 4E1E0C06
	v_cndmask_b32_e32 v3, v3, v18, vcc_lo                      // 00000000450C: 02062503
	v_cmp_le_u32_e32 vcc_lo, s6, v12                           // 000000004510: 7C961806
	v_cndmask_b32_e32 v12, v12, v19, vcc_lo                    // 000000004514: 0218270C
	v_cmp_le_u32_e32 vcc_lo, s6, v6                            // 000000004518: 7C960C06
	v_add_nc_u32_e32 v7, 0x94, v16                             // 00000000451C: 4A0E20FF 00000094
	v_dual_ashrrev_i32 v4, 31, v4 :: v_dual_ashrrev_i32 v5, 31, v5// 000000004524: CF59609F 0004009F 05000504
	v_dual_cndmask_b32 v6, v6, v15, vcc_lo :: v_dual_sub_nc_u32 v14, 0, v10// 000000004530: CF254106 6A0F0080 0E000A06
	v_ashrrev_i32_e32 v0, 31, v0                               // 00000000453C: 3400009F
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_4)// 000000004540: BF870223
	v_xor_b32_e32 v12, v12, v4                                 // 000000004544: 3A18090C
	v_xor_b32_e32 v3, v3, v2                                   // 000000004548: 3A060503
	v_max_i32_e32 v14, v10, v14                                // 00000000454C: 241C1D0A
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 000000004550: BF870214
	v_xor_b32_e32 v11, v11, v0                                 // 000000004554: 3A16010B
	v_dual_sub_nc_u32 v12, v12, v4 :: v_dual_bitop2_b32 v1, v1, v22 bitop3:0x14// 000000004558: CF51210C 00040101 0114160C
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 000000004564: BF870214
	v_dual_sub_nc_u32 v15, v3, v2 :: v_dual_bitop2_b32 v2, v6, v5 bitop3:0x14// 000000004568: CF512103 00020106 0214050F
	v_mul_hi_u32 v24, v14, s7                                  // 000000004574: D72D0018 00000F0E
	s_delay_alu instid0(VALU_DEP_3)                            // 00000000457C: BF870003
	v_dual_sub_nc_u32 v11, v11, v0 :: v_dual_sub_nc_u32 v1, v1, v22// 000000004580: CF51410B 00000101 0100160B
	s_clause 0x1                                               // 00000000458C: BF850001
	global_load_b32 v17, v1, s[4:5] scale_offset               // 000000004590: EE050004 00010011 00000001
	global_load_b32 v18, v11, s[4:5] scale_offset              // 00000000459C: EE050004 00010012 0000000B
	s_wait_kmcnt 0x0                                           // 0000000045A8: BFC70000
	global_load_b32 v0, v1, s[2:3] scale_offset                // 0000000045AC: EE050002 00010000 00000001
	v_add_nc_u32_e32 v22, 0x1bc, v16                           // 0000000045B8: 4A2C20FF 000001BC
	s_wait_xcnt 0x1                                            // 0000000045C0: BFC50001
	v_mul_lo_u32 v11, v24, s6                                  // 0000000045C4: D72C000B 00000D18
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 0000000045CC: BF870131
	v_sub_nc_u32_e32 v11, v14, v11                             // 0000000045D0: 4C16170E
	v_sub_nc_u32_e32 v9, 0xffffff47, v16                       // 0000000045D4: 4C1220FF FFFFFF47
	v_dual_sub_nc_u32 v13, 0, v7 :: v_dual_sub_nc_u32 v14, v2, v5// 0000000045DC: CF514080 00070102 0E00050D
	v_max_i32_e32 v9, v8, v9                                   // 0000000045E8: 24121308
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 0000000045EC: BF870112
	v_dual_ashrrev_i32 v8, 31, v8 :: v_dual_max_i32 v13, v7, v13// 0000000045F0: CF59709F 00080107 0D000D08
	v_mul_hi_u32 v23, v9, s7                                   // 0000000045FC: D72D0017 00000F09
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000004604: BF870112
	v_mul_hi_u32 v21, v13, s7                                  // 000000004608: D72D0015 00000F0D
	v_mul_lo_u32 v23, v23, s6                                  // 000000004610: D72C0017 00000D17
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000004618: BF870092
	v_mul_lo_u32 v21, v21, s6                                  // 00000000461C: D72C0015 00000D15
	v_sub_nc_u32_e32 v13, v13, v21                             // 000000004624: 4C1A2B0D
	s_wait_xcnt 0x0                                            // 000000004628: BFC50000
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000462C: BF870121
	v_subrev_nc_u32_e32 v1, s6, v13                            // 000000004630: 4E021A06
	v_cmp_le_u32_e32 vcc_lo, s6, v13                           // 000000004634: 7C961A06
	v_dual_cndmask_b32 v1, v13, v1 :: v_dual_sub_nc_u32 v4, 0xfffffefd, v16// 000000004638: CA68030D 010420FF FFFFFEFD
	v_sub_nc_u32_e32 v6, v9, v23                               // 000000004644: 4C0C2F09
	v_add_nc_u32_e32 v9, 0x128, v16                            // 000000004648: 4A1220FF 00000128
	v_ashrrev_i32_e32 v7, 31, v7                               // 000000004650: 340E0E9F
	s_delay_alu instid0(VALU_DEP_4) | instskip(SKIP_3) | instid1(VALU_DEP_4)// 000000004654: BF870244
	v_subrev_nc_u32_e32 v13, s6, v1                            // 000000004658: 4E1A0206
	v_cmp_le_u32_e32 vcc_lo, s6, v1                            // 00000000465C: 7C960206
	v_subrev_nc_u32_e32 v20, s6, v6                            // 000000004660: 4E280C06
	v_sub_nc_u32_e32 v19, 0, v9                                // 000000004664: 4C261280
	v_cndmask_b32_e32 v1, v1, v13, vcc_lo                      // 000000004668: 02021B01
	v_cmp_le_u32_e32 vcc_lo, s6, v6                            // 00000000466C: 7C960C06
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 000000004670: BF8701B3
	v_max_i32_e32 v13, v9, v19                                 // 000000004674: 241A2709
	v_subrev_nc_u32_e32 v19, s6, v11                           // 000000004678: 4E261606
	v_cndmask_b32_e32 v6, v6, v20, vcc_lo                      // 00000000467C: 020C2906
	v_mul_hi_u32 v2, v13, s7                                   // 000000004680: D72D0002 00000F0D
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000004688: BF870122
	v_subrev_nc_u32_e32 v5, s6, v6                             // 00000000468C: 4E0A0C06
	v_cmp_le_u32_e32 vcc_lo, s6, v6                            // 000000004690: 7C960C06
	v_dual_cndmask_b32 v5, v6, v5, vcc_lo :: v_dual_bitop2_b32 v1, v1, v7 bitop3:0x14// 000000004694: CF252106 6A050101 01140705
	v_cmp_le_u32_e32 vcc_lo, s6, v11                           // 0000000046A0: 7C961606
	v_cndmask_b32_e32 v6, v11, v19, vcc_lo                     // 0000000046A4: 020C270B
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_2) | instid1(VALU_DEP_4)// 0000000046A8: BF870233
	v_sub_nc_u32_e32 v11, v1, v7                               // 0000000046AC: 4C160F01
	v_mul_lo_u32 v1, v2, s6                                    // 0000000046B0: D72C0001 00000D02
	v_sub_nc_u32_e32 v19, 0xfffffeb3, v16                      // 0000000046B8: 4C2620FF FFFFFEB3
	v_subrev_nc_u32_e32 v7, s6, v6                             // 0000000046C0: 4E0E0C06
	v_cmp_le_u32_e32 vcc_lo, s6, v6                            // 0000000046C4: 7C960C06
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000046C8: BF870092
	v_dual_cndmask_b32 v6, v6, v7 :: v_dual_add_nc_u32 v3, 0x103, v16// 0000000046CC: CA600F06 060220FF 00000103
	v_max_i32_e32 v4, v3, v4                                   // 0000000046D8: 24080903
	v_dual_ashrrev_i32 v3, 31, v3 :: v_dual_bitop2_b32 v2, v5, v8 bitop3:0x14// 0000000046DC: CF59209F 00030105 02140803
	v_sub_nc_u32_e32 v1, v13, v1                               // 0000000046E8: 4C02030D
	v_add_nc_u32_e32 v13, 0x172, v16                           // 0000000046EC: 4A1A20FF 00000172
	s_delay_alu instid0(VALU_DEP_4) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 0000000046F4: BF870124
	v_mul_hi_u32 v21, v4, s7                                   // 0000000046F8: D72D0015 00000F04
	v_ashrrev_i32_e32 v5, 31, v10                              // 000000004700: 340A149F
	v_mul_lo_u32 v20, v21, s6                                  // 000000004704: D72C0014 00000D15
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000470C: BF870121
	v_sub_nc_u32_e32 v4, v4, v20                               // 000000004710: 4C082904
	v_sub_nc_u32_e32 v20, v2, v8                               // 000000004714: 4C281102
	v_subrev_nc_u32_e32 v2, s6, v4                             // 000000004718: 4E040806
	v_cmp_le_u32_e32 vcc_lo, s6, v4                            // 00000000471C: 7C960806
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 000000004720: BF870132
	v_cndmask_b32_e32 v2, v4, v2, vcc_lo                       // 000000004724: 02040504
	v_subrev_nc_u32_e32 v4, s6, v1                             // 000000004728: 4E080206
	v_cmp_le_u32_e32 vcc_lo, s6, v1                            // 00000000472C: 7C960206
	v_dual_cndmask_b32 v1, v1, v4, vcc_lo :: v_dual_bitop2_b32 v6, v6, v5 bitop3:0x14// 000000004730: CF252101 6A040106 06140501
	v_add_nc_u32_e32 v10, 0x14d, v16                           // 00000000473C: 4A1420FF 0000014D
	v_cmp_le_u32_e32 vcc_lo, s6, v2                            // 000000004744: 7C960406
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000004748: BF8700A2
	v_max_i32_e32 v7, v10, v19                                 // 00000000474C: 240E270A
	v_subrev_nc_u32_e32 v19, s6, v2                            // 000000004750: 4E260406
	v_dual_cndmask_b32 v2, v2, v19, vcc_lo :: v_dual_sub_nc_u32 v4, 0, v13// 000000004754: CF254102 6A130080 04000D02
	v_sub_nc_u32_e32 v19, v6, v5                               // 000000004760: 4C260B06
	v_subrev_nc_u32_e32 v5, s6, v1                             // 000000004764: 4E0A0206
	v_cmp_le_u32_e32 vcc_lo, s6, v1                            // 000000004768: 7C960206
	s_delay_alu instid0(VALU_DEP_4) | instskip(SKIP_1) | instid1(VALU_DEP_4)// 00000000476C: BF870224
	v_dual_ashrrev_i32 v4, 31, v9 :: v_dual_max_i32 v21, v13, v4// 000000004770: CF59709F 0009010D 15000404
	v_mul_hi_u32 v8, v7, s7                                    // 00000000477C: D72D0008 00000F07
	v_cndmask_b32_e32 v1, v1, v5, vcc_lo                       // 000000004784: 02020B01
	v_add_nc_u32_e32 v9, 0x197, v16                            // 000000004788: 4A1220FF 00000197
	s_delay_alu instid0(VALU_DEP_4) | instskip(SKIP_3) | instid1(VALU_DEP_4)// 000000004790: BF870244
	v_mul_hi_u32 v5, v21, s7                                   // 000000004794: D72D0005 00000F15
	v_ashrrev_i32_e32 v13, 31, v13                             // 00000000479C: 341A1A9F
	v_mul_lo_u32 v6, v8, s6                                    // 0000000047A0: D72C0006 00000D08
	v_xor_b32_e32 v2, v2, v3                                   // 0000000047A8: 3A040702
	v_mul_lo_u32 v28, v5, s6                                   // 0000000047AC: D72C001C 00000D05
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_3)// 0000000047B4: BF870193
	v_dual_sub_nc_u32 v23, v7, v6 :: v_dual_bitop2_b32 v1, v1, v4 bitop3:0x14// 0000000047B8: CF512107 00060101 01140417
	v_dual_sub_nc_u32 v24, v2, v3 :: v_dual_sub_nc_u32 v2, 0, v22// 0000000047C4: CF514102 00030080 02001618
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_4)// 0000000047D0: BF870232
	v_subrev_nc_u32_e32 v27, s6, v23                           // 0000000047D4: 4E362E06
	v_cmp_le_u32_e32 vcc_lo, s6, v23                           // 0000000047D8: 7C962E06
	v_sub_nc_u32_e32 v8, 0xfffffe69, v16                       // 0000000047DC: 4C1020FF FFFFFE69
	v_dual_sub_nc_u32 v26, v1, v4 :: v_dual_max_i32 v30, v22, v2// 0000000047E4: CF517101 00040116 1E00021A
	s_delay_alu instid0(VALU_DEP_2)                            // 0000000047F0: BF870002
	v_max_i32_e32 v25, v9, v8                                  // 0000000047F4: 24321109
	s_clause 0x7                                               // 0000000047F8: BF850007
	global_load_b32 v1, v15, s[2:3] scale_offset               // 0000000047FC: EE050002 00010001 0000000F
	global_load_b32 v2, v12, s[2:3] scale_offset               // 000000004808: EE050002 00010002 0000000C
	global_load_b32 v3, v14, s[2:3] scale_offset               // 000000004814: EE050002 00010003 0000000E
	global_load_b32 v4, v11, s[2:3] scale_offset               // 000000004820: EE050002 00010004 0000000B
	global_load_b32 v5, v20, s[2:3] scale_offset               // 00000000482C: EE050002 00010005 00000014
	global_load_b32 v6, v19, s[2:3] scale_offset               // 000000004838: EE050002 00010006 00000013
	global_load_b32 v7, v24, s[2:3] scale_offset               // 000000004844: EE050002 00010007 00000018
	global_load_b32 v8, v26, s[2:3] scale_offset               // 000000004850: EE050002 00010008 0000001A
	s_wait_xcnt 0x4                                            // 00000000485C: BFC50004
	v_cndmask_b32_e32 v11, v23, v27, vcc_lo                    // 000000004860: 02163717
	v_mul_hi_u32 v14, v30, s7                                  // 000000004864: D72D000E 00000F1E
	s_wait_xcnt 0x2                                            // 00000000486C: BFC50002
	v_dual_sub_nc_u32 v12, v21, v28 :: v_dual_ashrrev_i32 v19, 31, v10// 000000004870: CF516115 001C009F 13000A0C
	v_mul_hi_u32 v29, v25, s7                                  // 00000000487C: D72D001D 00000F19
	v_add_nc_u32_e32 v15, 0x206, v16                           // 000000004884: 4A1E20FF 00000206
	v_subrev_nc_u32_e32 v10, s6, v11                           // 00000000488C: 4E141606
	v_cmp_le_u32_e32 vcc_lo, s6, v11                           // 000000004890: 7C961606
	v_subrev_nc_u32_e32 v20, s6, v12                           // 000000004894: 4E281806
	v_sub_nc_u32_e32 v27, 0xfffffdd5, v16                      // 000000004898: 4C3620FF FFFFFDD5
	s_delay_alu instid0(VALU_DEP_4) | instskip(SKIP_3) | instid1(VALU_DEP_4)// 0000000048A0: BF870244
	v_cndmask_b32_e32 v11, v11, v10, vcc_lo                    // 0000000048A4: 0216150B
	v_cmp_le_u32_e32 vcc_lo, s6, v12                           // 0000000048A8: 7C961806
	v_sub_nc_u32_e32 v23, 0, v15                               // 0000000048AC: 4C2E1E80
	v_mul_lo_u32 v21, v29, s6                                  // 0000000048B0: D72C0015 00000D1D
	v_dual_ashrrev_i32 v22, 31, v22 :: v_dual_bitop2_b32 v11, v11, v19 bitop3:0x14// 0000000048B8: CF59209F 0016010B 0B141316
	v_cndmask_b32_e32 v10, v12, v20, vcc_lo                    // 0000000048C4: 0214290C
	v_mul_lo_u32 v12, v14, s6                                  // 0000000048C8: D72C000C 00000D0E
	v_max_i32_e32 v14, v15, v23                                // 0000000048D0: 241C2F0F
	s_delay_alu instid0(VALU_DEP_4)                            // 0000000048D4: BF870004
	v_sub_nc_u32_e32 v19, v11, v19                             // 0000000048D8: 4C26270B
	s_wait_xcnt 0x1                                            // 0000000048DC: BFC50001
	v_subrev_nc_u32_e32 v24, s6, v10                           // 0000000048E0: 4E301406
	v_cmp_le_u32_e32 vcc_lo, s6, v10                           // 0000000048E4: 7C961406
	s_wait_xcnt 0x0                                            // 0000000048E8: BFC50000
	v_mul_hi_u32 v26, v14, s7                                  // 0000000048EC: D72D001A 00000F0E
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 0000000048F4: BF870123
	v_dual_cndmask_b32 v10, v10, v24 :: v_dual_sub_nc_u32 v21, v25, v21// 0000000048F8: CA68310A 0A142B19
	v_sub_nc_u32_e32 v12, v30, v12                             // 000000004900: 4C18191E
	v_subrev_nc_u32_e32 v28, s6, v21                           // 000000004904: 4E382A06
	v_cmp_le_u32_e32 vcc_lo, s6, v21                           // 000000004908: 7C962A06
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000490C: BF870214
	v_xor_b32_e32 v10, v10, v13                                // 000000004910: 3A141B0A
	v_subrev_nc_u32_e32 v29, s6, v12                           // 000000004914: 4E3A1806
	v_mul_lo_u32 v26, v26, s6                                  // 000000004918: D72C001A 00000D1A
	v_cndmask_b32_e32 v21, v21, v28, vcc_lo                    // 000000004920: 022A3915
	v_cmp_le_u32_e32 vcc_lo, s6, v12                           // 000000004924: 7C961806
	v_sub_nc_u32_e32 v13, v10, v13                             // 000000004928: 4C1A1B0A
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000492C: BF870094
	v_dual_cndmask_b32 v12, v12, v29, vcc_lo :: v_dual_sub_nc_u32 v10, v14, v26// 000000004930: CF25410C 6A1D010E 0A001A0C
	v_subrev_nc_u32_e32 v26, s6, v12                           // 00000000493C: 4E341806
	v_cmp_le_u32_e32 vcc_lo, s6, v12                           // 000000004940: 7C961806
	v_subrev_nc_u32_e32 v14, s6, v21                           // 000000004944: 4E1C2A06
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 000000004948: BF870214
	v_subrev_nc_u32_e32 v29, s6, v10                           // 00000000494C: 4E3A1406
	v_cndmask_b32_e32 v12, v12, v26, vcc_lo                    // 000000004950: 0218350C
	v_cmp_le_u32_e32 vcc_lo, s6, v10                           // 000000004954: 7C961406
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_4)// 000000004958: BF870212
	v_dual_ashrrev_i32 v9, 31, v9 :: v_dual_bitop2_b32 v12, v12, v22 bitop3:0x14// 00000000495C: CF59209F 0009010C 0C141609
	v_cndmask_b32_e32 v10, v10, v29, vcc_lo                    // 000000004968: 02143B0A
	v_cmp_le_u32_e32 vcc_lo, s6, v21                           // 00000000496C: 7C962A06
	v_add_nc_u32_e32 v20, 0x1e1, v16                           // 000000004970: 4A2820FF 000001E1
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 000000004978: BF870214
	v_dual_ashrrev_i32 v15, 31, v15 :: v_dual_sub_nc_u32 v22, v12, v22// 00000000497C: CF59409F 000F010C 1600160F
	v_subrev_nc_u32_e32 v26, s6, v10                           // 000000004988: 4E341406
	v_sub_nc_u32_e32 v23, 0xfffffe1f, v16                      // 00000000498C: 4C2E20FF FFFFFE1F
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000004994: BF870121
	v_dual_cndmask_b32 v21, v21, v14, vcc_lo :: v_dual_max_i32 v23, v20, v23// 000000004998: CF257115 6A0E0114 17001715
	v_ashrrev_i32_e32 v20, 31, v20                             // 0000000049A4: 3428289F
	v_mul_hi_u32 v24, v23, s7                                  // 0000000049A8: D72D0018 00000F17
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000049B0: BF870091
	v_mul_lo_u32 v24, v24, s6                                  // 0000000049B4: D72C0018 00000D18
	v_sub_nc_u32_e32 v23, v23, v24                             // 0000000049BC: 4C2E3117
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 0000000049C0: BF870121
	v_subrev_nc_u32_e32 v14, s6, v23                           // 0000000049C4: 4E1C2E06
	v_cmp_le_u32_e32 vcc_lo, s6, v23                           // 0000000049C8: 7C962E06
	v_dual_cndmask_b32 v14, v23, v14 :: v_dual_add_nc_u32 v25, 0x22b, v16// 0000000049CC: CA601D17 0E1820FF 0000022B
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_4)// 0000000049D8: BF870231
	v_max_i32_e32 v27, v25, v27                                // 0000000049DC: 24363719
	v_cmp_le_u32_e32 vcc_lo, s6, v10                           // 0000000049E0: 7C961406
	v_ashrrev_i32_e32 v25, 31, v25                             // 0000000049E4: 3432329F
	v_subrev_nc_u32_e32 v12, s6, v14                           // 0000000049E8: 4E181C06
	s_delay_alu instid0(VALU_DEP_4) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 0000000049EC: BF8700A4
	v_mul_hi_u32 v30, v27, s7                                  // 0000000049F0: D72D001E 00000F1B
	v_cndmask_b32_e32 v10, v10, v26, vcc_lo                    // 0000000049F8: 0214350A
	v_xor_b32_e32 v10, v10, v15                                // 0000000049FC: 3A141F0A
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000004A00: BF870093
	v_mul_lo_u32 v28, v30, s6                                  // 000000004A04: D72C001C 00000D1E
	v_sub_nc_u32_e32 v24, v27, v28                             // 000000004A0C: 4C30391B
	v_mul_lo_u32 v28, 0x42, v16                                // 000000004A10: D72C001C 000220FF 00000042
	s_wait_loadcnt 0x8                                         // 000000004A1C: BFC00008
	v_lshrrev_b32_e32 v16, 16, v0                              // 000000004A20: 32200090
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000004A24: BF870123
	v_subrev_nc_u32_e32 v23, s6, v24                           // 000000004A28: 4E2E3006
	v_cmp_le_u32_e32 vcc_lo, s6, v24                           // 000000004A2C: 7C963006
	v_cndmask_b32_e32 v23, v24, v23, vcc_lo                    // 000000004A30: 022E2F18
	v_cmp_le_u32_e32 vcc_lo, s6, v14                           // 000000004A34: 7C961C06
	v_ashrrev_i32_e32 v29, 31, v28                             // 000000004A38: 343A389F
	s_delay_alu instid0(VALU_DEP_3)                            // 000000004A3C: BF870003
	v_subrev_nc_u32_e32 v24, s6, v23                           // 000000004A40: 4E302E06
	v_cndmask_b32_e32 v26, v14, v12, vcc_lo                    // 000000004A44: 0234190E
	v_cmp_le_u32_e32 vcc_lo, s6, v23                           // 000000004A48: 7C962E06
	v_sub_nc_u32_e32 v15, v10, v15                             // 000000004A4C: 4C1E1F0A
	v_lshl_add_u64 v[32:33], v[28:29], 2, s[0:1]               // 000000004A50: D6520020 0001051C
	v_cndmask_b32_e32 v23, v23, v24, vcc_lo                    // 000000004A58: 022E3117
	s_clause 0x2                                               // 000000004A5C: BF850002
	global_load_b32 v10, v13, s[2:3] scale_offset              // 000000004A60: EE050002 0001000A 0000000D
	global_load_b32 v12, v22, s[2:3] scale_offset              // 000000004A6C: EE050002 0001000C 00000016
	global_load_b32 v14, v15, s[2:3] scale_offset              // 000000004A78: EE050002 0001000E 0000000F
	s_wait_xcnt 0x2                                            // 000000004A84: BFC50002
	v_xor_b32_e32 v13, v21, v9                                 // 000000004A88: 3A1A1315
	s_wait_xcnt 0x0                                            // 000000004A8C: BFC50000
	v_xor_b32_e32 v15, v26, v20                                // 000000004A90: 3A1E291A
	v_xor_b32_e32 v21, v23, v25                                // 000000004A94: 3A2A3317
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000004A98: BF870112
	v_dual_sub_nc_u32 v22, v13, v9 :: v_dual_sub_nc_u32 v20, v15, v20// 000000004A9C: CF51410D 0009010F 14001416
	v_sub_nc_u32_e32 v21, v21, v25                             // 000000004AA8: 4C2A3315
	s_clause 0x3                                               // 000000004AAC: BF850003
	global_load_b32 v9, v19, s[2:3] scale_offset               // 000000004AB0: EE050002 00010009 00000013
	global_load_b32 v11, v22, s[2:3] scale_offset              // 000000004ABC: EE050002 0001000B 00000016
	global_load_b32 v13, v20, s[2:3] scale_offset              // 000000004AC8: EE050002 0001000D 00000014
	global_load_b32 v15, v21, s[2:3] scale_offset              // 000000004AD4: EE050002 0001000F 00000015
	s_wait_loadcnt 0x8                                         // 000000004AE0: BFC00008
	s_wait_xcnt 0x0                                            // 000000004AE4: BFC50000
	v_cvt_scalef32_pk8_fp8_f32 v[20:21], v[0:7], v18           // 000000004AE8: D6C30014 00022500
	v_dual_lshrrev_b32 v19, 16, v2 :: v_dual_lshrrev_b32 v22, 16, v4// 000000004AF0: CF555090 00020090 16000413
	v_lshrrev_b32_e32 v23, 16, v6                              // 000000004AFC: 322E0C90
	global_store_b64 v[32:33], v[20:21], off                   // 000000004B00: EE06C07C 0A000000 00000020
	s_wait_xcnt 0x0                                            // 000000004B0C: BFC50000
	v_cvt_scalef32_pk8_bf8_f32 v[20:21], v[0:7], v18           // 000000004B10: D6C50014 00022500
	global_store_b64 v[32:33], v[20:21], off offset:8          // 000000004B18: EE06C07C 0A000000 00000820
	s_wait_xcnt 0x0                                            // 000000004B24: BFC50000
	v_cvt_scalef32_pk8_fp4_f32 v20, v[0:7], v18                // 000000004B28: D6B00014 00022500
	global_store_b32 v28, v20, s[0:1] offset:16 scale_offset   // 000000004B30: EE068000 0A010000 0000101C
	s_wait_xcnt 0x0                                            // 000000004B3C: BFC50000
	v_and_or_b32 v20, 0xffff0000, v1, v16                      // 000000004B40: D6570014 044202FF FFFF0000
	v_and_or_b32 v21, 0xffff0000, v3, v19                      // 000000004B4C: D6570015 044E06FF FFFF0000
	v_and_or_b32 v22, 0xffff0000, v5, v22                      // 000000004B58: D6570016 045A0AFF FFFF0000
	v_and_or_b32 v23, 0xffff0000, v7, v23                      // 000000004B64: D6570017 045E0EFF FFFF0000
	v_cvt_scalef32_pk8_fp8_f16 v[30:31], v[20:23], v18         // 000000004B70: D6C4001E 00022514
	global_store_b64 v[32:33], v[30:31], off offset:20         // 000000004B78: EE06C07C 0F000000 00001420
	s_wait_xcnt 0x0                                            // 000000004B84: BFC50000
	v_cvt_scalef32_pk8_bf8_f16 v[30:31], v[20:23], v18         // 000000004B88: D6C6001E 00022514
	global_store_b64 v[32:33], v[30:31], off offset:28         // 000000004B90: EE06C07C 0F000000 00001C20
	s_wait_xcnt 0x0                                            // 000000004B9C: BFC50000
	v_cvt_scalef32_pk8_fp8_bf16 v[30:31], v[20:23], v18        // 000000004BA0: D6B4001E 00022514
	global_store_b64 v[32:33], v[30:31], off offset:36         // 000000004BA8: EE06C07C 0F000000 00002420
	s_wait_xcnt 0x0                                            // 000000004BB4: BFC50000
	v_cvt_scalef32_pk8_bf8_bf16 v[30:31], v[20:23], v18        // 000000004BB8: D6B5001E 00022514
	global_store_b64 v[32:33], v[30:31], off offset:44         // 000000004BC0: EE06C07C 0F000000 00002C20
	v_cvt_scalef32_pk8_fp4_f16 v16, v[20:23], v18              // 000000004BCC: D6B30010 00022514
	global_store_b32 v28, v16, s[0:1] offset:52 scale_offset   // 000000004BD4: EE068000 08010000 0000341C
	s_wait_xcnt 0x0                                            // 000000004BE0: BFC50000
	v_cvt_scalef32_pk8_fp4_bf16 v16, v[20:23], v18             // 000000004BE4: D6B80010 00022514
	global_store_b32 v28, v16, s[0:1] offset:56 scale_offset   // 000000004BEC: EE068000 08010000 0000381C
	v_cvt_scalef32_sr_pk8_fp8_f32 v[30:31], v[0:7], v17, v18   // 000000004BF8: D698001E 044A2300
	global_store_b64 v[32:33], v[30:31], off offset:60         // 000000004C00: EE06C07C 0F000000 00003C20
	s_wait_xcnt 0x0                                            // 000000004C0C: BFC50000
	v_cvt_scalef32_sr_pk8_bf8_f32 v[30:31], v[0:7], v17, v18   // 000000004C10: D699001E 044A2300
	global_store_b64 v[32:33], v[30:31], off offset:68         // 000000004C18: EE06C07C 0F000000 00004420
	v_cvt_scalef32_sr_pk8_fp4_f32 v16, v[0:7], v17, v18        // 000000004C24: D6970010 044A2300
	global_store_b32 v28, v16, s[0:1] offset:76 scale_offset   // 000000004C2C: EE068000 08010000 00004C1C
	s_wait_xcnt 0x1                                            // 000000004C38: BFC50001
	v_cvt_scalef32_sr_pk8_fp8_f16 v[30:31], v[20:23], v17, v18 // 000000004C3C: D6BF001E 044A2314
	s_wait_loadcnt 0x7                                         // 000000004C44: BFC00007
	v_lshrrev_b32_e32 v24, 16, v8                              // 000000004C48: 32301090
	global_store_b64 v[32:33], v[30:31], off offset:80         // 000000004C4C: EE06C07C 0F000000 00005020
	s_wait_xcnt 0x0                                            // 000000004C58: BFC50000
	v_cvt_scalef32_sr_pk8_bf8_f16 v[30:31], v[20:23], v17, v18 // 000000004C5C: D6C1001E 044A2314
	global_store_b64 v[32:33], v[30:31], off offset:88         // 000000004C64: EE06C07C 0F000000 00005820
	s_wait_xcnt 0x0                                            // 000000004C70: BFC50000
	v_cvt_scalef32_sr_pk8_fp8_bf16 v[30:31], v[20:23], v17, v18// 000000004C74: D6C0001E 044A2314
	global_store_b64 v[32:33], v[30:31], off offset:96         // 000000004C7C: EE06C07C 0F000000 00006020
	s_wait_xcnt 0x0                                            // 000000004C88: BFC50000
	v_cvt_scalef32_sr_pk8_bf8_bf16 v[30:31], v[20:23], v17, v18// 000000004C8C: D6C2001E 044A2314
	global_store_b64 v[32:33], v[30:31], off offset:104        // 000000004C94: EE06C07C 0F000000 00006820
	v_cvt_scalef32_sr_pk8_fp4_f16 v16, v[20:23], v17, v18      // 000000004CA0: D6B90010 044A2314
	global_store_b32 v28, v16, s[0:1] offset:112 scale_offset  // 000000004CA8: EE068000 08010000 0000701C
	s_wait_xcnt 0x0                                            // 000000004CB4: BFC50000
	v_cvt_scalef32_sr_pk8_fp4_bf16 v16, v[20:23], v17, v18     // 000000004CB8: D6BC0010 044A2314
	global_store_b32 v28, v16, s[0:1] offset:116 scale_offset  // 000000004CC0: EE068000 08010000 0000741C
	s_wait_loadcnt 0x0                                         // 000000004CCC: BFC00000
	v_cvt_scalef32_pk16_fp6_f32 v[28:30], v[0:15], v18         // 000000004CD0: D6CD001C 00022500
	v_dual_lshrrev_b32 v25, 16, v10 :: v_dual_lshrrev_b32 v26, 16, v12// 000000004CD8: CF555090 000A0090 1A000C19
	v_lshrrev_b32_e32 v27, 16, v14                             // 000000004CE4: 32361C90
	global_store_b96 v[32:33], v[28:30], off offset:120        // 000000004CE8: EE07007C 0E000000 00007820
	s_wait_xcnt 0x0                                            // 000000004CF4: BFC50000
	v_cvt_scalef32_pk16_bf6_f32 v[28:30], v[0:15], v18         // 000000004CF8: D6CE001C 00022500
	v_and_or_b32 v24, 0xffff0000, v9, v24                      // 000000004D00: D6570018 046212FF FFFF0000
	v_and_or_b32 v25, 0xffff0000, v11, v25                     // 000000004D0C: D6570019 046616FF FFFF0000
	v_and_or_b32 v26, 0xffff0000, v13, v26                     // 000000004D18: D657001A 046A1AFF FFFF0000
	v_and_or_b32 v27, 0xffff0000, v15, v27                     // 000000004D24: D657001B 046E1EFF FFFF0000
	global_store_b96 v[32:33], v[28:30], off offset:132        // 000000004D30: EE07007C 0E000000 00008420
	s_wait_xcnt 0x0                                            // 000000004D3C: BFC50000
	v_cvt_scalef32_pk16_fp6_f16 v[28:30], v[20:27], v18        // 000000004D40: D6CF001C 00022514
	global_store_b96 v[32:33], v[28:30], off offset:144        // 000000004D48: EE07007C 0E000000 00009020
	s_wait_xcnt 0x0                                            // 000000004D54: BFC50000
	v_cvt_scalef32_pk16_bf6_f16 v[28:30], v[20:27], v18        // 000000004D58: D6D0001C 00022514
	global_store_b96 v[32:33], v[28:30], off offset:156        // 000000004D60: EE07007C 0E000000 00009C20
	s_wait_xcnt 0x0                                            // 000000004D6C: BFC50000
	v_cvt_scalef32_pk16_fp6_bf16 v[28:30], v[20:27], v18       // 000000004D70: D6D1001C 00022514
	global_store_b96 v[32:33], v[28:30], off offset:168        // 000000004D78: EE07007C 0E000000 0000A820
	s_wait_xcnt 0x0                                            // 000000004D84: BFC50000
	v_cvt_scalef32_pk16_bf6_bf16 v[28:30], v[20:27], v18       // 000000004D88: D6D2001C 00022514
	global_store_b96 v[32:33], v[28:30], off offset:180        // 000000004D90: EE07007C 0E000000 0000B420
	s_wait_xcnt 0x0                                            // 000000004D9C: BFC50000
	v_cvt_scalef32_sr_pk16_fp6_f32 v[28:30], v[0:15], v17, v18 // 000000004DA0: D6D3001C 044A2300
	global_store_b96 v[32:33], v[28:30], off offset:192        // 000000004DA8: EE07007C 0E000000 0000C020
	s_wait_xcnt 0x0                                            // 000000004DB4: BFC50000
	v_cvt_scalef32_sr_pk16_bf6_f32 v[28:30], v[0:15], v17, v18 // 000000004DB8: D6D4001C 044A2300
	global_store_b96 v[32:33], v[28:30], off offset:204        // 000000004DC0: EE07007C 0E000000 0000CC20
	v_cvt_scalef32_sr_pk16_fp6_f16 v[0:2], v[20:27], v17, v18  // 000000004DCC: D6D50000 044A2314
	global_store_b96 v[32:33], v[0:2], off offset:216          // 000000004DD4: EE07007C 00000000 0000D820
	s_wait_xcnt 0x0                                            // 000000004DE0: BFC50000
	v_cvt_scalef32_sr_pk16_bf6_f16 v[0:2], v[20:27], v17, v18  // 000000004DE4: D6D60000 044A2314
	global_store_b96 v[32:33], v[0:2], off offset:228          // 000000004DEC: EE07007C 00000000 0000E420
	s_wait_xcnt 0x0                                            // 000000004DF8: BFC50000
	v_cvt_scalef32_sr_pk16_fp6_bf16 v[0:2], v[20:27], v17, v18 // 000000004DFC: D6D70000 044A2314
	global_store_b96 v[32:33], v[0:2], off offset:240          // 000000004E04: EE07007C 00000000 0000F020
	s_wait_xcnt 0x0                                            // 000000004E10: BFC50000
	v_cvt_scalef32_sr_pk16_bf6_bf16 v[0:2], v[20:27], v17, v18 // 000000004E14: D6D80000 044A2314
	global_store_b96 v[32:33], v[0:2], off offset:252          // 000000004E1C: EE07007C 00000000 0000FC20
	s_endpgm                                                   // 000000004E28: BFB00000
	s_code_end                                                 // 000000004E2C: BF9F0000
	s_code_end                                                 // 000000004E30: BF9F0000
	s_code_end                                                 // 000000004E34: BF9F0000
	s_code_end                                                 // 000000004E38: BF9F0000
	s_code_end                                                 // 000000004E3C: BF9F0000
	s_code_end                                                 // 000000004E40: BF9F0000
	s_code_end                                                 // 000000004E44: BF9F0000
	s_code_end                                                 // 000000004E48: BF9F0000
	s_code_end                                                 // 000000004E4C: BF9F0000
	s_code_end                                                 // 000000004E50: BF9F0000
	s_code_end                                                 // 000000004E54: BF9F0000
	s_code_end                                                 // 000000004E58: BF9F0000
	s_code_end                                                 // 000000004E5C: BF9F0000
	s_code_end                                                 // 000000004E60: BF9F0000
	s_code_end                                                 // 000000004E64: BF9F0000
	s_code_end                                                 // 000000004E68: BF9F0000
	s_code_end                                                 // 000000004E6C: BF9F0000
	s_code_end                                                 // 000000004E70: BF9F0000
	s_code_end                                                 // 000000004E74: BF9F0000
	s_code_end                                                 // 000000004E78: BF9F0000
	s_code_end                                                 // 000000004E7C: BF9F0000
	s_code_end                                                 // 000000004E80: BF9F0000
	s_code_end                                                 // 000000004E84: BF9F0000
	s_code_end                                                 // 000000004E88: BF9F0000
	s_code_end                                                 // 000000004E8C: BF9F0000
	s_code_end                                                 // 000000004E90: BF9F0000
	s_code_end                                                 // 000000004E94: BF9F0000
	s_code_end                                                 // 000000004E98: BF9F0000
	s_code_end                                                 // 000000004E9C: BF9F0000
	s_code_end                                                 // 000000004EA0: BF9F0000
	s_code_end                                                 // 000000004EA4: BF9F0000
	s_code_end                                                 // 000000004EA8: BF9F0000
	s_code_end                                                 // 000000004EAC: BF9F0000
	s_code_end                                                 // 000000004EB0: BF9F0000
	s_code_end                                                 // 000000004EB4: BF9F0000
	s_code_end                                                 // 000000004EB8: BF9F0000
	s_code_end                                                 // 000000004EBC: BF9F0000
	s_code_end                                                 // 000000004EC0: BF9F0000
	s_code_end                                                 // 000000004EC4: BF9F0000
	s_code_end                                                 // 000000004EC8: BF9F0000
	s_code_end                                                 // 000000004ECC: BF9F0000
	s_code_end                                                 // 000000004ED0: BF9F0000
	s_code_end                                                 // 000000004ED4: BF9F0000
	s_code_end                                                 // 000000004ED8: BF9F0000
	s_code_end                                                 // 000000004EDC: BF9F0000
	s_code_end                                                 // 000000004EE0: BF9F0000
	s_code_end                                                 // 000000004EE4: BF9F0000
	s_code_end                                                 // 000000004EE8: BF9F0000
	s_code_end                                                 // 000000004EEC: BF9F0000
	s_code_end                                                 // 000000004EF0: BF9F0000
	s_code_end                                                 // 000000004EF4: BF9F0000
	s_code_end                                                 // 000000004EF8: BF9F0000
	s_code_end                                                 // 000000004EFC: BF9F0000
	s_code_end                                                 // 000000004F00: BF9F0000
	s_code_end                                                 // 000000004F04: BF9F0000
	s_code_end                                                 // 000000004F08: BF9F0000
	s_code_end                                                 // 000000004F0C: BF9F0000
	s_code_end                                                 // 000000004F10: BF9F0000
	s_code_end                                                 // 000000004F14: BF9F0000
	s_code_end                                                 // 000000004F18: BF9F0000
	s_code_end                                                 // 000000004F1C: BF9F0000
	s_code_end                                                 // 000000004F20: BF9F0000
	s_code_end                                                 // 000000004F24: BF9F0000
	s_code_end                                                 // 000000004F28: BF9F0000
	s_code_end                                                 // 000000004F2C: BF9F0000
	s_code_end                                                 // 000000004F30: BF9F0000
	s_code_end                                                 // 000000004F34: BF9F0000
	s_code_end                                                 // 000000004F38: BF9F0000
	s_code_end                                                 // 000000004F3C: BF9F0000
	s_code_end                                                 // 000000004F40: BF9F0000
	s_code_end                                                 // 000000004F44: BF9F0000
	s_code_end                                                 // 000000004F48: BF9F0000
	s_code_end                                                 // 000000004F4C: BF9F0000
	s_code_end                                                 // 000000004F50: BF9F0000
	s_code_end                                                 // 000000004F54: BF9F0000
	s_code_end                                                 // 000000004F58: BF9F0000
	s_code_end                                                 // 000000004F5C: BF9F0000
	s_code_end                                                 // 000000004F60: BF9F0000
	s_code_end                                                 // 000000004F64: BF9F0000
	s_code_end                                                 // 000000004F68: BF9F0000
	s_code_end                                                 // 000000004F6C: BF9F0000
	s_code_end                                                 // 000000004F70: BF9F0000
	s_code_end                                                 // 000000004F74: BF9F0000
	s_code_end                                                 // 000000004F78: BF9F0000
	s_code_end                                                 // 000000004F7C: BF9F0000
	s_code_end                                                 // 000000004F80: BF9F0000
	s_code_end                                                 // 000000004F84: BF9F0000
	s_code_end                                                 // 000000004F88: BF9F0000
	s_code_end                                                 // 000000004F8C: BF9F0000
	s_code_end                                                 // 000000004F90: BF9F0000
	s_code_end                                                 // 000000004F94: BF9F0000
	s_code_end                                                 // 000000004F98: BF9F0000
	s_code_end                                                 // 000000004F9C: BF9F0000
	s_code_end                                                 // 000000004FA0: BF9F0000
	s_code_end                                                 // 000000004FA4: BF9F0000
	s_code_end                                                 // 000000004FA8: BF9F0000
	s_code_end                                                 // 000000004FAC: BF9F0000
	s_code_end                                                 // 000000004FB0: BF9F0000
	s_code_end                                                 // 000000004FB4: BF9F0000
	s_code_end                                                 // 000000004FB8: BF9F0000
	s_code_end                                                 // 000000004FBC: BF9F0000
	s_code_end                                                 // 000000004FC0: BF9F0000
	s_code_end                                                 // 000000004FC4: BF9F0000
	s_code_end                                                 // 000000004FC8: BF9F0000
	s_code_end                                                 // 000000004FCC: BF9F0000
	s_code_end                                                 // 000000004FD0: BF9F0000
	s_code_end                                                 // 000000004FD4: BF9F0000
	s_code_end                                                 // 000000004FD8: BF9F0000
	s_code_end                                                 // 000000004FDC: BF9F0000
	s_code_end                                                 // 000000004FE0: BF9F0000
	s_code_end                                                 // 000000004FE4: BF9F0000
	s_code_end                                                 // 000000004FE8: BF9F0000
	s_code_end                                                 // 000000004FEC: BF9F0000
	s_code_end                                                 // 000000004FF0: BF9F0000
	s_code_end                                                 // 000000004FF4: BF9F0000
	s_code_end                                                 // 000000004FF8: BF9F0000
	s_code_end                                                 // 000000004FFC: BF9F0000
