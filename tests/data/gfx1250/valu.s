
/data/gfx1250/valu.co:	file format elf64-amdgpu

Disassembly of section .text:

0000000000004500 <valu_words>:
	s_load_b32 s2, s[0:1], 0x2c                                // 000000004500: F4000080 F800002C
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 000000004508: 9303FF72 0004000C
	s_and_b32 s4, ttmp6, 15                                    // 000000004510: 8B048F72
	s_add_co_i32 s3, s3, 1                                     // 000000004514: 81038103
	s_getreg_b32 s5, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000004518: B885199C
	s_mul_i32 s3, ttmp9, s3                                    // 00000000451C: 96030375
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000004520: BF8704D9
	s_add_co_i32 s4, s4, s3                                    // 000000004524: 81040304
	s_wait_kmcnt 0x0                                           // 000000004528: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000000452C: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s5, 0                                         // 000000004534: BF068005
	s_cselect_b32 s3, ttmp9, s4                                // 000000004538: 98030475
	v_mad_u32 v2, s3, s2, v0                                   // 00000000453C: D6350002 04000403
	s_load_b32 s2, s[0:1], 0x18                                // 000000004544: F4000080 F8000018
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000454C: BF870091
	v_lshlrev_b32_e32 v0, 2, v2                                // 000000004550: 30000482
	v_or_b32_e32 v1, 3, v0                                     // 000000004554: 38020083
	s_wait_kmcnt 0x0                                           // 000000004558: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000455C: BF870001
	v_cmp_gt_i32_e32 vcc_lo, s2, v1                            // 000000004560: 7C880202
	s_and_saveexec_b32 s2, vcc_lo                              // 000000004564: BE82206A
	s_cbranch_execz 66                                         // 000000004568: BFA50042 <valu_words+0x174>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000000456C: F4004000 F8000000
	v_dual_ashrrev_i32 v1, 31, v0 :: v_dual_lshlrev_b32 v16, 4, v2// 000000004574: CF59109F 00000084 10000201
	s_wait_kmcnt 0x0                                           // 000000004580: BFC70000
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_3) | instid1(VALU_DEP_1)// 000000004584: BF8700C1
	v_lshl_add_u64 v[0:1], v[0:1], 2, s[2:3]                   // 000000004588: D6520000 00090500
	global_load_b128 v[4:7], v[0:1], off                       // 000000004590: EE05C07C 00000004 00000000
	s_wait_loadcnt 0x0                                         // 00000000459C: BFC00000
	v_dual_mov_b32 v0, v7 :: v_dual_ashrrev_i32 v17, 31, v16   // 0000000045A0: CA2C0107 0010209F
	v_lshl_add_u64 v[18:19], v[16:17], 2, s[0:1]               // 0000000045A8: D6520012 00010510
	v_dual_mov_b32 v1, v7 :: v_dual_mov_b32 v2, v7             // 0000000045B0: CA100107 01020107
	v_dual_mov_b32 v3, v7 :: v_dual_mov_b32 v8, v7             // 0000000045B8: CA100107 03080107
	v_dual_mov_b32 v9, v7 :: v_dual_mov_b32 v10, v7            // 0000000045C0: CA100107 090A0107
	v_dual_mov_b32 v11, v7 :: v_dual_mov_b32 v12, v7           // 0000000045C8: CA100107 0B0C0107
	v_dual_mov_b32 v13, v7 :: v_dual_mov_b32 v14, v7           // 0000000045D0: CA100107 0D0E0107
	v_cvt_off_f32_i4_e32 v0, v4                                // 0000000045D8: 7E001D04
	v_prng_b32_e32 v1, v4                                      // 0000000045DC: 7E029704
	v_lerp_u8 v2, v4, v5, v6                                   // 0000000045E0: D6150002 041A0B04
	v_sad_u8 v3, v4, v5, v6                                    // 0000000045E8: D6220003 041A0B04
	v_sad_hi_u8 v8, v4, v5, v6                                 // 0000000045F0: D6230008 041A0B04
	v_sad_u16 v9, v4, v5, v6                                   // 0000000045F8: D6240009 041A0B04
	v_sad_u32 v10, v4, v5, v6                                  // 000000004600: D625000A 041A0B04
	v_msad_u8 v11, v4, v5, v6                                  // 000000004608: D639000B 041A0B04
	v_sad_u32 v12, v4, v5, v6 clamp                            // 000000004610: D625800C 041A0B04
	v_cvt_off_f32_i4_e64 v13, v4 mul:2                         // 000000004618: D58E000D 08000104
	v_prng_b32_e64 v14, v5                                     // 000000004620: D5CB000E 00000105
	v_dual_mov_b32 v4, v7 :: v_dual_mov_b32 v5, v7             // 000000004628: CA100107 04040107
	v_mov_b32_e32 v6, v7                                       // 000000004630: 7E0C0307
	s_clause 0x4                                               // 000000004634: BF850004
	global_store_b128 v[18:19], v[8:11], off offset:16         // 000000004638: EE07407C 04000000 00001012
	global_store_b96 v[18:19], v[12:14], off offset:32         // 000000004644: EE07007C 06000000 00002012
	global_store_b128 v[18:19], v[4:7], off offset:44          // 000000004650: EE07407C 02000000 00002C12
	global_store_b128 v[18:19], v[0:3], off                    // 00000000465C: EE07407C 00000000 00000012
	global_store_b32 v16, v7, s[0:1] offset:60 scale_offset    // 000000004668: EE068000 03810000 00003C10
	s_endpgm                                                   // 000000004674: BFB00000
	s_nop 0                                                    // 000000004678: BF800000
	s_nop 0                                                    // 00000000467C: BF800000
	s_nop 0                                                    // 000000004680: BF800000
	s_nop 0                                                    // 000000004684: BF800000
	s_nop 0                                                    // 000000004688: BF800000
	s_nop 0                                                    // 00000000468C: BF800000
	s_nop 0                                                    // 000000004690: BF800000
	s_nop 0                                                    // 000000004694: BF800000
	s_nop 0                                                    // 000000004698: BF800000
	s_nop 0                                                    // 00000000469C: BF800000
	s_nop 0                                                    // 0000000046A0: BF800000
	s_nop 0                                                    // 0000000046A4: BF800000
	s_nop 0                                                    // 0000000046A8: BF800000
	s_nop 0                                                    // 0000000046AC: BF800000
	s_nop 0                                                    // 0000000046B0: BF800000
	s_nop 0                                                    // 0000000046B4: BF800000
	s_nop 0                                                    // 0000000046B8: BF800000
	s_nop 0                                                    // 0000000046BC: BF800000
	s_nop 0                                                    // 0000000046C0: BF800000
	s_nop 0                                                    // 0000000046C4: BF800000
	s_nop 0                                                    // 0000000046C8: BF800000
	s_nop 0                                                    // 0000000046CC: BF800000
	s_nop 0                                                    // 0000000046D0: BF800000
	s_nop 0                                                    // 0000000046D4: BF800000
	s_nop 0                                                    // 0000000046D8: BF800000
	s_nop 0                                                    // 0000000046DC: BF800000
	s_nop 0                                                    // 0000000046E0: BF800000
	s_nop 0                                                    // 0000000046E4: BF800000
	s_nop 0                                                    // 0000000046E8: BF800000
	s_nop 0                                                    // 0000000046EC: BF800000
	s_nop 0                                                    // 0000000046F0: BF800000
	s_nop 0                                                    // 0000000046F4: BF800000
	s_nop 0                                                    // 0000000046F8: BF800000
	s_nop 0                                                    // 0000000046FC: BF800000

0000000000004700 <valu_cube>:
	s_load_b32 s2, s[0:1], 0x2c                                // 000000004700: F4000080 F800002C
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 000000004708: 9303FF72 0004000C
	s_and_b32 s4, ttmp6, 15                                    // 000000004710: 8B048F72
	s_add_co_i32 s3, s3, 1                                     // 000000004714: 81038103
	s_getreg_b32 s5, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000004718: B885199C
	s_mul_i32 s3, ttmp9, s3                                    // 00000000471C: 96030375
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000004720: BF8704D9
	s_add_co_i32 s4, s4, s3                                    // 000000004724: 81040304
	s_wait_kmcnt 0x0                                           // 000000004728: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000000472C: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s5, 0                                         // 000000004734: BF068005
	s_cselect_b32 s3, ttmp9, s4                                // 000000004738: 98030475
	v_mad_u32 v2, s3, s2, v0                                   // 00000000473C: D6350002 04000403
	s_load_b32 s2, s[0:1], 0x18                                // 000000004744: F4000080 F8000018
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000474C: BF870091
	v_lshlrev_b32_e32 v0, 2, v2                                // 000000004750: 30000482
	v_or_b32_e32 v1, 3, v0                                     // 000000004754: 38020083
	s_wait_kmcnt 0x0                                           // 000000004758: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000475C: BF870001
	v_cmp_gt_i32_e32 vcc_lo, s2, v1                            // 000000004760: 7C880202
	s_and_saveexec_b32 s2, vcc_lo                              // 000000004764: BE82206A
	s_cbranch_execz 57                                         // 000000004768: BFA50039 <valu_cube+0x150>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000000476C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000004774: 3402009F
	s_wait_kmcnt 0x0                                           // 000000004778: BFC70000
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_3) | instid1(VALU_DEP_1)// 00000000477C: BF8700C1
	v_lshl_add_u64 v[0:1], v[0:1], 2, s[2:3]                   // 000000004780: D6520000 00090500
	global_load_b128 v[4:7], v[0:1], off                       // 000000004788: EE05C07C 00000004 00000000
	s_wait_xcnt 0x0                                            // 000000004794: BFC50000
	v_lshlrev_b32_e32 v0, 4, v2                                // 000000004798: 30000484
	v_ashrrev_i32_e32 v1, 31, v0                               // 00000000479C: 3402009F
	s_delay_alu instid0(VALU_DEP_1)                            // 0000000047A0: BF870001
	v_lshl_add_u64 v[12:13], v[0:1], 2, s[0:1]                 // 0000000047A4: D652000C 00010500
	s_wait_loadcnt 0x0                                         // 0000000047AC: BFC00000
	v_dual_mov_b32 v0, v7 :: v_dual_mov_b32 v1, v7             // 0000000047B0: CA100107 00000107
	v_dual_mov_b32 v2, v7 :: v_dual_mov_b32 v3, v7             // 0000000047B8: CA100107 02020107
	v_dual_mov_b32 v8, v7 :: v_dual_mov_b32 v9, v7             // 0000000047C0: CA100107 08080107
	v_dual_mov_b32 v10, v7 :: v_dual_mov_b32 v11, v7           // 0000000047C8: CA100107 0A0A0107
	v_cubeid_f32 v0, v4, v5, v6                                // 0000000047D0: D60C0000 041A0B04
	v_cubesc_f32 v1, v4, v5, v6                                // 0000000047D8: D60D0001 041A0B04
	v_cubetc_f32 v2, v4, v5, v6                                // 0000000047E0: D60E0002 041A0B04
	v_cubema_f32 v3, v4, v5, v6                                // 0000000047E8: D60F0003 041A0B04
	v_cubema_f32 v8, -v4, |v5|, v6                             // 0000000047F0: D60F0208 241A0B04
	v_cubesc_f32 v9, v4, -v5, v6 mul:2                         // 0000000047F8: D60D0009 4C1A0B04
	v_cubeid_f32 v10, v4, v5, v6 clamp                         // 000000004800: D60C800A 041A0B04
	v_cubetc_f32 v11, v4, v5, -|v6|                            // 000000004808: D60E040B 841A0B04
	v_dual_mov_b32 v4, v7 :: v_dual_mov_b32 v5, v7             // 000000004810: CA100107 04040107
	v_mov_b32_e32 v6, v7                                       // 000000004818: 7E0C0307
	s_clause 0x3                                               // 00000000481C: BF850003
	global_store_b128 v[12:13], v[0:3], off                    // 000000004820: EE07407C 00000000 0000000C
	global_store_b128 v[12:13], v[8:11], off offset:16         // 00000000482C: EE07407C 04000000 0000100C
	global_store_b128 v[12:13], v[4:7], off offset:32          // 000000004838: EE07407C 02000000 0000200C
	global_store_b128 v[12:13], v[4:7], off offset:48          // 000000004844: EE07407C 02000000 0000300C
	s_endpgm                                                   // 000000004850: BFB00000
	s_nop 0                                                    // 000000004854: BF800000
	s_nop 0                                                    // 000000004858: BF800000
	s_nop 0                                                    // 00000000485C: BF800000
	s_nop 0                                                    // 000000004860: BF800000
	s_nop 0                                                    // 000000004864: BF800000
	s_nop 0                                                    // 000000004868: BF800000
	s_nop 0                                                    // 00000000486C: BF800000
	s_nop 0                                                    // 000000004870: BF800000
	s_nop 0                                                    // 000000004874: BF800000
	s_nop 0                                                    // 000000004878: BF800000
	s_nop 0                                                    // 00000000487C: BF800000
	s_nop 0                                                    // 000000004880: BF800000
	s_nop 0                                                    // 000000004884: BF800000
	s_nop 0                                                    // 000000004888: BF800000
	s_nop 0                                                    // 00000000488C: BF800000
	s_nop 0                                                    // 000000004890: BF800000
	s_nop 0                                                    // 000000004894: BF800000
	s_nop 0                                                    // 000000004898: BF800000
	s_nop 0                                                    // 00000000489C: BF800000
	s_nop 0                                                    // 0000000048A0: BF800000
	s_nop 0                                                    // 0000000048A4: BF800000
	s_nop 0                                                    // 0000000048A8: BF800000
	s_nop 0                                                    // 0000000048AC: BF800000
	s_nop 0                                                    // 0000000048B0: BF800000
	s_nop 0                                                    // 0000000048B4: BF800000
	s_nop 0                                                    // 0000000048B8: BF800000
	s_nop 0                                                    // 0000000048BC: BF800000
	s_nop 0                                                    // 0000000048C0: BF800000
	s_nop 0                                                    // 0000000048C4: BF800000
	s_nop 0                                                    // 0000000048C8: BF800000
	s_nop 0                                                    // 0000000048CC: BF800000
	s_nop 0                                                    // 0000000048D0: BF800000
	s_nop 0                                                    // 0000000048D4: BF800000
	s_nop 0                                                    // 0000000048D8: BF800000
	s_nop 0                                                    // 0000000048DC: BF800000
	s_nop 0                                                    // 0000000048E0: BF800000
	s_nop 0                                                    // 0000000048E4: BF800000
	s_nop 0                                                    // 0000000048E8: BF800000
	s_nop 0                                                    // 0000000048EC: BF800000
	s_nop 0                                                    // 0000000048F0: BF800000
	s_nop 0                                                    // 0000000048F4: BF800000
	s_nop 0                                                    // 0000000048F8: BF800000
	s_nop 0                                                    // 0000000048FC: BF800000

0000000000004900 <valu_qsad>:
	s_load_b32 s2, s[0:1], 0x2c                                // 000000004900: F4000080 F800002C
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 000000004908: 9303FF72 0004000C
	s_and_b32 s4, ttmp6, 15                                    // 000000004910: 8B048F72
	s_add_co_i32 s3, s3, 1                                     // 000000004914: 81038103
	s_getreg_b32 s5, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000004918: B885199C
	s_mul_i32 s3, ttmp9, s3                                    // 00000000491C: 96030375
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000004920: BF8704D9
	s_add_co_i32 s4, s4, s3                                    // 000000004924: 81040304
	s_wait_kmcnt 0x0                                           // 000000004928: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000000492C: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s5, 0                                         // 000000004934: BF068005
	s_cselect_b32 s3, ttmp9, s4                                // 000000004938: 98030475
	v_mad_u32 v2, s3, s2, v0                                   // 00000000493C: D6350002 04000403
	s_load_b32 s2, s[0:1], 0x18                                // 000000004944: F4000080 F8000018
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000494C: BF870091
	v_lshlrev_b32_e32 v0, 2, v2                                // 000000004950: 30000482
	v_or_b32_e32 v1, 3, v0                                     // 000000004954: 38020083
	s_wait_kmcnt 0x0                                           // 000000004958: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000495C: BF870001
	v_cmp_gt_i32_e32 vcc_lo, s2, v1                            // 000000004960: 7C880202
	s_and_saveexec_b32 s2, vcc_lo                              // 000000004964: BE82206A
	s_cbranch_execz 45                                         // 000000004968: BFA5002D <valu_qsad+0x120>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000000496C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000004974: 3402009F
	s_wait_kmcnt 0x0                                           // 000000004978: BFC70000
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_4) | instid1(VALU_DEP_1)// 00000000497C: BF8700D1
	v_lshl_add_u64 v[0:1], v[0:1], 2, s[2:3]                   // 000000004980: D6520000 00090500
	global_load_b128 v[4:7], v[0:1], off                       // 000000004988: EE05C07C 00000004 00000000
	s_wait_xcnt 0x0                                            // 000000004994: BFC50000
	v_lshlrev_b32_e32 v0, 4, v2                                // 000000004998: 30000484
	s_wait_loadcnt 0x0                                         // 00000000499C: BFC00000
	v_dual_mov_b32 v14, v5 :: v_dual_ashrrev_i32 v1, 31, v0    // 0000000049A0: CA2C0105 0E00009F
	s_delay_alu instid0(VALU_DEP_1)                            // 0000000049A8: BF870001
	v_lshl_add_u64 v[16:17], v[0:1], 2, s[0:1]                 // 0000000049AC: D6520010 00010500
	v_mov_b32_e32 v15, v4                                      // 0000000049B4: 7E1E0304
	v_qsad_pk_u16_u8 v[0:1], v[4:5], v6, v[14:15]              // 0000000049B8: D63A0000 043A0D04
	v_mqsad_pk_u16_u8 v[2:3], v[4:5], v6, v[14:15]             // 0000000049C0: D63B0002 043A0D04
	v_mqsad_u32_u8 v[8:11], v[4:5], v6, v[4:7]                 // 0000000049C8: D63D0008 04120D04
	v_qsad_pk_u16_u8 v[12:13], v[4:5], v6, v[14:15] clamp      // 0000000049D0: D63A800C 043A0D04
	v_qsad_pk_u16_u8 v[14:15], v[4:5], v6, 1.0                 // 0000000049D8: D63A000E 03CA0D04
	v_dual_mov_b32 v4, v7 :: v_dual_mov_b32 v5, v7             // 0000000049E0: CA100107 04040107
	v_mov_b32_e32 v6, v7                                       // 0000000049E8: 7E0C0307
	s_clause 0x3                                               // 0000000049EC: BF850003
	global_store_b128 v[16:17], v[0:3], off                    // 0000000049F0: EE07407C 00000000 00000010
	global_store_b128 v[16:17], v[8:11], off offset:16         // 0000000049FC: EE07407C 04000000 00001010
	global_store_b128 v[16:17], v[12:15], off offset:32        // 000000004A08: EE07407C 06000000 00002010
	global_store_b128 v[16:17], v[4:7], off offset:48          // 000000004A14: EE07407C 02000000 00003010
	s_endpgm                                                   // 000000004A20: BFB00000
	s_nop 0                                                    // 000000004A24: BF800000
	s_nop 0                                                    // 000000004A28: BF800000
	s_nop 0                                                    // 000000004A2C: BF800000
	s_nop 0                                                    // 000000004A30: BF800000
	s_nop 0                                                    // 000000004A34: BF800000
	s_nop 0                                                    // 000000004A38: BF800000
	s_nop 0                                                    // 000000004A3C: BF800000
	s_nop 0                                                    // 000000004A40: BF800000
	s_nop 0                                                    // 000000004A44: BF800000
	s_nop 0                                                    // 000000004A48: BF800000
	s_nop 0                                                    // 000000004A4C: BF800000
	s_nop 0                                                    // 000000004A50: BF800000
	s_nop 0                                                    // 000000004A54: BF800000
	s_nop 0                                                    // 000000004A58: BF800000
	s_nop 0                                                    // 000000004A5C: BF800000
	s_nop 0                                                    // 000000004A60: BF800000
	s_nop 0                                                    // 000000004A64: BF800000
	s_nop 0                                                    // 000000004A68: BF800000
	s_nop 0                                                    // 000000004A6C: BF800000
	s_nop 0                                                    // 000000004A70: BF800000
	s_nop 0                                                    // 000000004A74: BF800000
	s_nop 0                                                    // 000000004A78: BF800000
	s_nop 0                                                    // 000000004A7C: BF800000
	s_nop 0                                                    // 000000004A80: BF800000
	s_nop 0                                                    // 000000004A84: BF800000
	s_nop 0                                                    // 000000004A88: BF800000
	s_nop 0                                                    // 000000004A8C: BF800000
	s_nop 0                                                    // 000000004A90: BF800000
	s_nop 0                                                    // 000000004A94: BF800000
	s_nop 0                                                    // 000000004A98: BF800000
	s_nop 0                                                    // 000000004A9C: BF800000
	s_nop 0                                                    // 000000004AA0: BF800000
	s_nop 0                                                    // 000000004AA4: BF800000
	s_nop 0                                                    // 000000004AA8: BF800000
	s_nop 0                                                    // 000000004AAC: BF800000
	s_nop 0                                                    // 000000004AB0: BF800000
	s_nop 0                                                    // 000000004AB4: BF800000
	s_nop 0                                                    // 000000004AB8: BF800000
	s_nop 0                                                    // 000000004ABC: BF800000
	s_nop 0                                                    // 000000004AC0: BF800000
	s_nop 0                                                    // 000000004AC4: BF800000
	s_nop 0                                                    // 000000004AC8: BF800000
	s_nop 0                                                    // 000000004ACC: BF800000
	s_nop 0                                                    // 000000004AD0: BF800000
	s_nop 0                                                    // 000000004AD4: BF800000
	s_nop 0                                                    // 000000004AD8: BF800000
	s_nop 0                                                    // 000000004ADC: BF800000
	s_nop 0                                                    // 000000004AE0: BF800000
	s_nop 0                                                    // 000000004AE4: BF800000
	s_nop 0                                                    // 000000004AE8: BF800000
	s_nop 0                                                    // 000000004AEC: BF800000
	s_nop 0                                                    // 000000004AF0: BF800000
	s_nop 0                                                    // 000000004AF4: BF800000
	s_nop 0                                                    // 000000004AF8: BF800000
	s_nop 0                                                    // 000000004AFC: BF800000

0000000000004b00 <valu_pack>:
	s_load_b32 s2, s[0:1], 0x2c                                // 000000004B00: F4000080 F800002C
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 000000004B08: 9303FF72 0004000C
	s_and_b32 s4, ttmp6, 15                                    // 000000004B10: 8B048F72
	s_add_co_i32 s3, s3, 1                                     // 000000004B14: 81038103
	s_getreg_b32 s5, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000004B18: B885199C
	s_mul_i32 s3, ttmp9, s3                                    // 000000004B1C: 96030375
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000004B20: BF8704D9
	s_add_co_i32 s4, s4, s3                                    // 000000004B24: 81040304
	s_wait_kmcnt 0x0                                           // 000000004B28: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000004B2C: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s5, 0                                         // 000000004B34: BF068005
	s_cselect_b32 s3, ttmp9, s4                                // 000000004B38: 98030475
	v_mad_u32 v2, s3, s2, v0                                   // 000000004B3C: D6350002 04000403
	s_load_b32 s2, s[0:1], 0x18                                // 000000004B44: F4000080 F8000018
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000004B4C: BF870091
	v_lshlrev_b32_e32 v0, 2, v2                                // 000000004B50: 30000482
	v_or_b32_e32 v1, 3, v0                                     // 000000004B54: 38020083
	s_wait_kmcnt 0x0                                           // 000000004B58: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000004B5C: BF870001
	v_cmp_gt_i32_e32 vcc_lo, s2, v1                            // 000000004B60: 7C880202
	s_and_saveexec_b32 s2, vcc_lo                              // 000000004B64: BE82206A
	s_cbranch_execz 69                                         // 000000004B68: BFA50045 <valu_pack+0x180>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000004B6C: F4004000 F8000000
	v_dual_ashrrev_i32 v1, 31, v0 :: v_dual_lshlrev_b32 v16, 4, v2// 000000004B74: CF59109F 00000084 10000201
	s_wait_kmcnt 0x0                                           // 000000004B80: BFC70000
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_3) | instid1(VALU_DEP_1)// 000000004B84: BF8700C1
	v_lshl_add_u64 v[0:1], v[0:1], 2, s[2:3]                   // 000000004B88: D6520000 00090500
	global_load_b128 v[4:7], v[0:1], off                       // 000000004B90: EE05C07C 00000004 00000000
	s_wait_loadcnt 0x0                                         // 000000004B9C: BFC00000
	v_dual_mov_b32 v0, v7 :: v_dual_ashrrev_i32 v17, 31, v16   // 000000004BA0: CA2C0107 0010209F
	v_lshl_add_u64 v[18:19], v[16:17], 2, s[0:1]               // 000000004BA8: D6520012 00010510
	v_dual_mov_b32 v10, v7 :: v_dual_mov_b32 v11, v7           // 000000004BB0: CA100107 0A0A0107
	v_dual_mov_b32 v14, v7 :: v_dual_mov_b32 v2, v7            // 000000004BB8: CF208107 00000107 0200000E
	v_dual_mov_b32 v3, v7 :: v_dual_mov_b32 v8, v7             // 000000004BC4: CA100107 03080107
	v_dual_mov_b32 v9, v7 :: v_dual_mov_b32 v12, v7            // 000000004BCC: CA100107 090C0107
	v_mul_f32_e32 v15, 0x43480000, v5                          // 000000004BD4: 101E0AFF 43480000
	v_mov_b32_e32 v13, v7                                      // 000000004BDC: 7E1A0307
	v_cvt_pk_u8_f32 v0, v5, v6, v4                             // 000000004BE0: D6260000 04120D05
	v_ashr_pk_i8_i32 v10, v6, v7, v5                           // 000000004BE8: D690000A 04160F06
	v_ashr_pk_u8_i32 v11, v6, v7, v5                           // 000000004BF0: D691000B 04160F06
	v_cvt_pk_u8_f32 v14, -v5, 3, v6                            // 000000004BF8: D626000E 24190705
	v_cvt_pk_norm_i16_f32 v2, v4, v5                           // 000000004C00: D7210002 00020B04
	v_cvt_pk_norm_u16_f32 v3, v4, -v4                          // 000000004C08: D7220003 40020904
	v_cvt_pk_norm_i16_f16 v8, v7, v7 op_sel:[0,1,0]            // 000000004C10: D7121008 00020F07
	v_cvt_pk_norm_u16_f16 v9, -v7, v7 op_sel:[1,0,0]           // 000000004C18: D7130809 20020F07
	v_cvt_pk_i16_f32 v12, v15, v4                              // 000000004C20: D706000C 0002090F
	v_dual_mov_b32 v4, v7 :: v_dual_mov_b32 v5, v7             // 000000004C28: CA100107 04040107
	v_dual_mov_b32 v6, v7 :: v_dual_mov_b32 v1, v7             // 000000004C30: CA100107 06000107
	v_cvt_pk_u16_f32 v13, v15, -v15                            // 000000004C38: D707000D 40021F0F
	s_clause 0x4                                               // 000000004C40: BF850004
	global_store_b128 v[18:19], v[8:11], off offset:16         // 000000004C44: EE07407C 04000000 00001012
	global_store_b96 v[18:19], v[12:14], off offset:32         // 000000004C50: EE07007C 06000000 00002012
	global_store_b128 v[18:19], v[4:7], off offset:44          // 000000004C5C: EE07407C 02000000 00002C12
	global_store_b128 v[18:19], v[0:3], off                    // 000000004C68: EE07407C 00000000 00000012
	global_store_b32 v16, v7, s[0:1] offset:60 scale_offset    // 000000004C74: EE068000 03810000 00003C10
	s_endpgm                                                   // 000000004C80: BFB00000
	s_nop 0                                                    // 000000004C84: BF800000
	s_nop 0                                                    // 000000004C88: BF800000
	s_nop 0                                                    // 000000004C8C: BF800000
	s_nop 0                                                    // 000000004C90: BF800000
	s_nop 0                                                    // 000000004C94: BF800000
	s_nop 0                                                    // 000000004C98: BF800000
	s_nop 0                                                    // 000000004C9C: BF800000
	s_nop 0                                                    // 000000004CA0: BF800000
	s_nop 0                                                    // 000000004CA4: BF800000
	s_nop 0                                                    // 000000004CA8: BF800000
	s_nop 0                                                    // 000000004CAC: BF800000
	s_nop 0                                                    // 000000004CB0: BF800000
	s_nop 0                                                    // 000000004CB4: BF800000
	s_nop 0                                                    // 000000004CB8: BF800000
	s_nop 0                                                    // 000000004CBC: BF800000
	s_nop 0                                                    // 000000004CC0: BF800000
	s_nop 0                                                    // 000000004CC4: BF800000
	s_nop 0                                                    // 000000004CC8: BF800000
	s_nop 0                                                    // 000000004CCC: BF800000
	s_nop 0                                                    // 000000004CD0: BF800000
	s_nop 0                                                    // 000000004CD4: BF800000
	s_nop 0                                                    // 000000004CD8: BF800000
	s_nop 0                                                    // 000000004CDC: BF800000
	s_nop 0                                                    // 000000004CE0: BF800000
	s_nop 0                                                    // 000000004CE4: BF800000
	s_nop 0                                                    // 000000004CE8: BF800000
	s_nop 0                                                    // 000000004CEC: BF800000
	s_nop 0                                                    // 000000004CF0: BF800000
	s_nop 0                                                    // 000000004CF4: BF800000
	s_nop 0                                                    // 000000004CF8: BF800000
	s_nop 0                                                    // 000000004CFC: BF800000

0000000000004d00 <valu_half>:
	s_load_b32 s2, s[0:1], 0x2c                                // 000000004D00: F4000080 F800002C
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 000000004D08: 9303FF72 0004000C
	s_and_b32 s4, ttmp6, 15                                    // 000000004D10: 8B048F72
	s_add_co_i32 s3, s3, 1                                     // 000000004D14: 81038103
	s_getreg_b32 s5, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000004D18: B885199C
	s_mul_i32 s3, ttmp9, s3                                    // 000000004D1C: 96030375
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000004D20: BF8704D9
	s_add_co_i32 s4, s4, s3                                    // 000000004D24: 81040304
	s_wait_kmcnt 0x0                                           // 000000004D28: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000004D2C: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s5, 0                                         // 000000004D34: BF068005
	s_cselect_b32 s3, ttmp9, s4                                // 000000004D38: 98030475
	v_mad_u32 v2, s3, s2, v0                                   // 000000004D3C: D6350002 04000403
	s_load_b32 s2, s[0:1], 0x18                                // 000000004D44: F4000080 F8000018
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000004D4C: BF870091
	v_lshlrev_b32_e32 v0, 2, v2                                // 000000004D50: 30000482
	v_or_b32_e32 v1, 3, v0                                     // 000000004D54: 38020083
	s_wait_kmcnt 0x0                                           // 000000004D58: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000004D5C: BF870001
	v_cmp_gt_i32_e32 vcc_lo, s2, v1                            // 000000004D60: 7C880202
	s_and_saveexec_b32 s2, vcc_lo                              // 000000004D64: BE82206A
	s_cbranch_execz 68                                         // 000000004D68: BFA50044 <valu_half+0x17c>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000004D6C: F4004000 F8000000
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000004D74: 3402009F
	s_wait_kmcnt 0x0                                           // 000000004D78: BFC70000
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_3) | instid1(VALU_DEP_1)// 000000004D7C: BF8700C1
	v_lshl_add_u64 v[0:1], v[0:1], 2, s[2:3]                   // 000000004D80: D6520000 00090500
	global_load_b128 v[4:7], v[0:1], off                       // 000000004D88: EE05C07C 00000004 00000000
	s_wait_xcnt 0x0                                            // 000000004D94: BFC50000
	v_lshlrev_b32_e32 v0, 4, v2                                // 000000004D98: 30000484
	v_ashrrev_i32_e32 v1, 31, v0                               // 000000004D9C: 3402009F
	s_delay_alu instid0(VALU_DEP_1)                            // 000000004DA0: BF870001
	v_lshl_add_u64 v[20:21], v[0:1], 2, s[0:1]                 // 000000004DA4: D6520014 00010500
	s_wait_loadcnt 0x0                                         // 000000004DAC: BFC00000
	v_dual_mov_b32 v9, v7 :: v_dual_mov_b32 v10, v7            // 000000004DB0: CA100107 090A0107
	v_dual_mov_b32 v11, v7 :: v_dual_mov_b32 v0, v7            // 000000004DB8: CA100107 0B000107
	v_dual_mov_b32 v1, v7 :: v_dual_mov_b32 v2, v7             // 000000004DC0: CA100107 01020107
	v_dual_mov_b32 v3, v7 :: v_dual_mov_b32 v8, v7             // 000000004DC8: CA100107 03080107
	v_dual_mov_b32 v12, v7 :: v_dual_mov_b32 v13, v7           // 000000004DD0: CA100107 0C0C0107
	v_dual_mov_b32 v14, v7 :: v_dual_mov_b32 v15, v7           // 000000004DD8: CA100107 0E0E0107
	v_dual_mov_b32 v16, v7 :: v_dual_mov_b32 v17, v7           // 000000004DE0: CA100107 10100107
	v_dual_mov_b32 v18, v7 :: v_dual_mov_b32 v19, v7           // 000000004DE8: CA100107 12120107
	v_add_nc_i16 v0, v4, v5                                    // 000000004DF0: D70D0000 00020B04
	v_add_nc_i16 v1, v4, v5 op_sel:[1,0,1]                     // 000000004DF8: D70D4801 00020B04
	v_sub_nc_i16 v2, v4, v5 clamp                              // 000000004E00: D70E8002 00020B04
	v_med3_num_f16 v3, v4, v5, v6                              // 000000004E08: D6320003 041A0B04
	v_med3_num_f16 v8, -v4, v5, |v6| op_sel:[1,1,0,1]          // 000000004E10: D6325C08 241A0B04
	v_frexp_mant_f16_e32 v12, v4                               // 000000004E18: 7E18B304
	v_frexp_exp_i16_f16_e32 v13, v4                            // 000000004E1C: 7E1AB504
	v_cvt_norm_i16_f16_e32 v14, v4                             // 000000004E20: 7E1CC704
	v_cvt_norm_u16_f16_e32 v15, v4                             // 000000004E24: 7E1EC904
	v_frexp_mant_f16_e64 v16, -v4 clamp                        // 000000004E28: D5D98010 20000104
	v_fmamk_f16 v17, v4, 0x3e00, v5                            // 000000004E30: 6E220B04 00003E00
	v_fmaak_f16 v18, v4, v5, 0xbc00                            // 000000004E38: 70240B04 0000BC00
	v_cvt_norm_i16_f16_e64 v19, -|v4|                          // 000000004E40: D5E30113 20000104
	s_clause 0x3                                               // 000000004E48: BF850003
	global_store_b128 v[20:21], v[0:3], off                    // 000000004E4C: EE07407C 00000000 00000014
	global_store_b128 v[20:21], v[8:11], off offset:16         // 000000004E58: EE07407C 04000000 00001014
	global_store_b128 v[20:21], v[12:15], off offset:32        // 000000004E64: EE07407C 06000000 00002014
	global_store_b128 v[20:21], v[16:19], off offset:48        // 000000004E70: EE07407C 08000000 00003014
	s_endpgm                                                   // 000000004E7C: BFB00000
	s_nop 0                                                    // 000000004E80: BF800000
	s_nop 0                                                    // 000000004E84: BF800000
	s_nop 0                                                    // 000000004E88: BF800000
	s_nop 0                                                    // 000000004E8C: BF800000
	s_nop 0                                                    // 000000004E90: BF800000
	s_nop 0                                                    // 000000004E94: BF800000
	s_nop 0                                                    // 000000004E98: BF800000
	s_nop 0                                                    // 000000004E9C: BF800000
	s_nop 0                                                    // 000000004EA0: BF800000
	s_nop 0                                                    // 000000004EA4: BF800000
	s_nop 0                                                    // 000000004EA8: BF800000
	s_nop 0                                                    // 000000004EAC: BF800000
	s_nop 0                                                    // 000000004EB0: BF800000
	s_nop 0                                                    // 000000004EB4: BF800000
	s_nop 0                                                    // 000000004EB8: BF800000
	s_nop 0                                                    // 000000004EBC: BF800000
	s_nop 0                                                    // 000000004EC0: BF800000
	s_nop 0                                                    // 000000004EC4: BF800000
	s_nop 0                                                    // 000000004EC8: BF800000
	s_nop 0                                                    // 000000004ECC: BF800000
	s_nop 0                                                    // 000000004ED0: BF800000
	s_nop 0                                                    // 000000004ED4: BF800000
	s_nop 0                                                    // 000000004ED8: BF800000
	s_nop 0                                                    // 000000004EDC: BF800000
	s_nop 0                                                    // 000000004EE0: BF800000
	s_nop 0                                                    // 000000004EE4: BF800000
	s_nop 0                                                    // 000000004EE8: BF800000
	s_nop 0                                                    // 000000004EEC: BF800000
	s_nop 0                                                    // 000000004EF0: BF800000
	s_nop 0                                                    // 000000004EF4: BF800000
	s_nop 0                                                    // 000000004EF8: BF800000
	s_nop 0                                                    // 000000004EFC: BF800000

0000000000004f00 <valu_forms>:
	s_load_b32 s2, s[0:1], 0x2c                                // 000000004F00: F4000080 F800002C
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 000000004F08: 9303FF72 0004000C
	s_and_b32 s4, ttmp6, 15                                    // 000000004F10: 8B048F72
	s_add_co_i32 s3, s3, 1                                     // 000000004F14: 81038103
	s_getreg_b32 s5, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000004F18: B885199C
	s_mul_i32 s3, ttmp9, s3                                    // 000000004F1C: 96030375
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000004F20: BF8704D9
	s_add_co_i32 s4, s4, s3                                    // 000000004F24: 81040304
	s_wait_kmcnt 0x0                                           // 000000004F28: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000004F2C: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s5, 0                                         // 000000004F34: BF068005
	s_cselect_b32 s3, ttmp9, s4                                // 000000004F38: 98030475
	v_mad_u32 v0, s3, s2, v0                                   // 000000004F3C: D6350000 04000403
	s_load_b32 s2, s[0:1], 0x18                                // 000000004F44: F4000080 F8000018
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000004F4C: BF870091
	v_lshlrev_b32_e32 v1, 2, v0                                // 000000004F50: 30020082
	v_or_b32_e32 v2, 3, v1                                     // 000000004F54: 38040283
	s_wait_kmcnt 0x0                                           // 000000004F58: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000004F5C: BF870001
	v_cmp_gt_i32_e32 vcc_lo, s2, v2                            // 000000004F60: 7C880402
	s_and_saveexec_b32 s2, vcc_lo                              // 000000004F64: BE82206A
	s_cbranch_execz 28                                         // 000000004F68: BFA5001C <valu_forms+0xdc>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 000000004F6C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 000000004F74: BFC70000
	global_load_b32 v2, v1, s[2:3] offset:12 scale_offset      // 000000004F78: EE050002 00010002 00000C01
	s_wait_loadcnt 0x0                                         // 000000004F84: BFC00000
	v_dual_mov_b32 v3, v2 :: v_dual_lshlrev_b32 v0, 4, v0      // 000000004F88: CA220102 03000084
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000004F90: BF870121
	v_dual_mov_b32 v4, v2 :: v_dual_ashrrev_i32 v1, 31, v0     // 000000004F94: CA2C0102 0400009F
	v_mov_b32_e32 v5, v2                                       // 000000004F9C: 7E0A0302
	v_lshl_add_u64 v[0:1], v[0:1], 2, s[0:1]                   // 000000004FA0: D6520000 00010500
	s_clause 0x3                                               // 000000004FA8: BF850003
	global_store_b128 v[0:1], v[2:5], off                      // 000000004FAC: EE07407C 01000000 00000000
	global_store_b128 v[0:1], v[2:5], off offset:16            // 000000004FB8: EE07407C 01000000 00001000
	global_store_b128 v[0:1], v[2:5], off offset:32            // 000000004FC4: EE07407C 01000000 00002000
	global_store_b128 v[0:1], v[2:5], off offset:48            // 000000004FD0: EE07407C 01000000 00003000
	s_endpgm                                                   // 000000004FDC: BFB00000
	s_nop 0                                                    // 000000004FE0: BF800000
	s_nop 0                                                    // 000000004FE4: BF800000
	s_nop 0                                                    // 000000004FE8: BF800000
	s_nop 0                                                    // 000000004FEC: BF800000
	s_nop 0                                                    // 000000004FF0: BF800000
	s_nop 0                                                    // 000000004FF4: BF800000
	s_nop 0                                                    // 000000004FF8: BF800000
	s_nop 0                                                    // 000000004FFC: BF800000

0000000000005000 <valu_clamp>:
	s_load_b32 s2, s[0:1], 0x2c                                // 000000005000: F4000080 F800002C
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 000000005008: 9303FF72 0004000C
	s_and_b32 s4, ttmp6, 15                                    // 000000005010: 8B048F72
	s_add_co_i32 s3, s3, 1                                     // 000000005014: 81038103
	s_getreg_b32 s5, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000005018: B885199C
	s_mul_i32 s3, ttmp9, s3                                    // 00000000501C: 96030375
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000005020: BF8704D9
	s_add_co_i32 s4, s4, s3                                    // 000000005024: 81040304
	s_wait_kmcnt 0x0                                           // 000000005028: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000000502C: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s5, 0                                         // 000000005034: BF068005
	s_cselect_b32 s3, ttmp9, s4                                // 000000005038: 98030475
	v_mad_u32 v2, s3, s2, v0                                   // 00000000503C: D6350002 04000403
	s_load_b32 s2, s[0:1], 0x18                                // 000000005044: F4000080 F8000018
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000504C: BF870091
	v_lshlrev_b32_e32 v0, 2, v2                                // 000000005050: 30000482
	v_or_b32_e32 v1, 3, v0                                     // 000000005054: 38020083
	s_wait_kmcnt 0x0                                           // 000000005058: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000505C: BF870001
	v_cmp_gt_i32_e32 vcc_lo, s2, v1                            // 000000005060: 7C880202
	s_and_saveexec_b32 s2, vcc_lo                              // 000000005064: BE82206A
	s_cbranch_execz 64                                         // 000000005068: BFA50040 <valu_clamp+0x16c>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000000506C: F4004000 F8000000
	v_dual_ashrrev_i32 v1, 31, v0 :: v_dual_lshlrev_b32 v16, 4, v2// 000000005074: CF59109F 00000084 10000201
	s_wait_kmcnt 0x0                                           // 000000005080: BFC70000
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_3) | instid1(VALU_DEP_1)// 000000005084: BF8700C1
	v_lshl_add_u64 v[0:1], v[0:1], 2, s[2:3]                   // 000000005088: D6520000 00090500
	global_load_b128 v[4:7], v[0:1], off                       // 000000005090: EE05C07C 00000004 00000000
	s_wait_loadcnt 0x0                                         // 00000000509C: BFC00000
	v_dual_mov_b32 v0, v7 :: v_dual_ashrrev_i32 v17, 31, v16   // 0000000050A0: CA2C0107 0010209F
	v_lshl_add_u64 v[18:19], v[16:17], 2, s[0:1]               // 0000000050A8: D6520012 00010510
	v_dual_mov_b32 v1, v7 :: v_dual_mov_b32 v2, v7             // 0000000050B0: CA100107 01020107
	v_dual_mov_b32 v3, v7 :: v_dual_mov_b32 v8, v7             // 0000000050B8: CA100107 03080107
	v_dual_mov_b32 v9, v7 :: v_dual_mov_b32 v10, v7            // 0000000050C0: CA100107 090A0107
	v_dual_mov_b32 v11, v7 :: v_dual_mov_b32 v12, v7           // 0000000050C8: CA100107 0B0C0107
	v_dual_mov_b32 v13, v7 :: v_dual_mov_b32 v14, v7           // 0000000050D0: CA100107 0D0E0107
	v_mul_i32_i24_e64 v0, v4, v5 clamp                         // 0000000050D8: D5098000 00020B04
	v_mul_u32_u24_e64 v1, v4, v5 clamp                         // 0000000050E0: D50B8001 00020B04
	v_mad_i32_i24 v2, v4, v5, v6 clamp                         // 0000000050E8: D60A8002 041A0B04
	v_mad_u32_u24 v3, v4, v5, v6 clamp                         // 0000000050F0: D60B8003 041A0B04
	v_mad_u16 v8, v4, v5, v6 clamp                             // 0000000050F8: D6418008 041A0B04
	v_mad_i16 v9, v4, v5, v6 op_sel:[1,0,1,1] clamp            // 000000005100: D653E809 041A0B04
	v_mad_u32_u16 v10, v4, v5, v6 clamp                        // 000000005108: D659800A 041A0B04
	v_mad_i32_i16 v11, v4, v5, v6 op_sel:[0,1,0,0] clamp       // 000000005110: D65A900B 041A0B04
	v_mad_u16 v12, v4, v5, v6                                  // 000000005118: D641000C 041A0B04
	v_dual_mov_b32 v4, v7 :: v_dual_mov_b32 v5, v7             // 000000005120: CA100107 04040107
	v_mov_b32_e32 v6, v7                                       // 000000005128: 7E0C0307
	s_clause 0x4                                               // 00000000512C: BF850004
	global_store_b128 v[18:19], v[8:11], off offset:16         // 000000005130: EE07407C 04000000 00001012
	global_store_b96 v[18:19], v[12:14], off offset:32         // 00000000513C: EE07007C 06000000 00002012
	global_store_b128 v[18:19], v[4:7], off offset:44          // 000000005148: EE07407C 02000000 00002C12
	global_store_b128 v[18:19], v[0:3], off                    // 000000005154: EE07407C 00000000 00000012
	global_store_b32 v16, v7, s[0:1] offset:60 scale_offset    // 000000005160: EE068000 03810000 00003C10
	s_endpgm                                                   // 00000000516C: BFB00000
	s_nop 0                                                    // 000000005170: BF800000
	s_nop 0                                                    // 000000005174: BF800000
	s_nop 0                                                    // 000000005178: BF800000
	s_nop 0                                                    // 00000000517C: BF800000
	s_nop 0                                                    // 000000005180: BF800000
	s_nop 0                                                    // 000000005184: BF800000
	s_nop 0                                                    // 000000005188: BF800000
	s_nop 0                                                    // 00000000518C: BF800000
	s_nop 0                                                    // 000000005190: BF800000
	s_nop 0                                                    // 000000005194: BF800000
	s_nop 0                                                    // 000000005198: BF800000
	s_nop 0                                                    // 00000000519C: BF800000
	s_nop 0                                                    // 0000000051A0: BF800000
	s_nop 0                                                    // 0000000051A4: BF800000
	s_nop 0                                                    // 0000000051A8: BF800000
	s_nop 0                                                    // 0000000051AC: BF800000
	s_nop 0                                                    // 0000000051B0: BF800000
	s_nop 0                                                    // 0000000051B4: BF800000
	s_nop 0                                                    // 0000000051B8: BF800000
	s_nop 0                                                    // 0000000051BC: BF800000
	s_nop 0                                                    // 0000000051C0: BF800000
	s_nop 0                                                    // 0000000051C4: BF800000
	s_nop 0                                                    // 0000000051C8: BF800000
	s_nop 0                                                    // 0000000051CC: BF800000
	s_nop 0                                                    // 0000000051D0: BF800000
	s_nop 0                                                    // 0000000051D4: BF800000
	s_nop 0                                                    // 0000000051D8: BF800000
	s_nop 0                                                    // 0000000051DC: BF800000
	s_nop 0                                                    // 0000000051E0: BF800000
	s_nop 0                                                    // 0000000051E4: BF800000
	s_nop 0                                                    // 0000000051E8: BF800000
	s_nop 0                                                    // 0000000051EC: BF800000
	s_nop 0                                                    // 0000000051F0: BF800000
	s_nop 0                                                    // 0000000051F4: BF800000
	s_nop 0                                                    // 0000000051F8: BF800000
	s_nop 0                                                    // 0000000051FC: BF800000

0000000000005200 <valu_sgpr>:
	s_load_b32 s2, s[0:1], 0x2c                                // 000000005200: F4000080 F800002C
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 000000005208: 9303FF72 0004000C
	s_and_b32 s4, ttmp6, 15                                    // 000000005210: 8B048F72
	s_add_co_i32 s3, s3, 1                                     // 000000005214: 81038103
	s_getreg_b32 s5, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000005218: B885199C
	s_mul_i32 s3, ttmp9, s3                                    // 00000000521C: 96030375
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000005220: BF8704D9
	s_add_co_i32 s4, s4, s3                                    // 000000005224: 81040304
	s_wait_kmcnt 0x0                                           // 000000005228: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000000522C: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s5, 0                                         // 000000005234: BF068005
	s_cselect_b32 s3, ttmp9, s4                                // 000000005238: 98030475
	v_mad_u32 v2, s3, s2, v0                                   // 00000000523C: D6350002 04000403
	s_load_b32 s2, s[0:1], 0x18                                // 000000005244: F4000080 F8000018
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000524C: BF870091
	v_lshlrev_b32_e32 v0, 2, v2                                // 000000005250: 30000482
	v_or_b32_e32 v1, 3, v0                                     // 000000005254: 38020083
	s_wait_kmcnt 0x0                                           // 000000005258: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000525C: BF870001
	v_cmp_gt_i32_e32 vcc_lo, s2, v1                            // 000000005260: 7C880202
	s_and_saveexec_b32 s2, vcc_lo                              // 000000005264: BE82206A
	s_cbranch_execz 49                                         // 000000005268: BFA50031 <valu_sgpr+0x130>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000000526C: F4004000 F8000000
	v_dual_ashrrev_i32 v1, 31, v0 :: v_dual_lshlrev_b32 v12, 4, v2// 000000005274: CF59109F 00000084 0C000201
	s_wait_kmcnt 0x0                                           // 000000005280: BFC70000
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_3) | instid1(VALU_DEP_1)// 000000005284: BF8700C1
	v_lshl_add_u64 v[0:1], v[0:1], 2, s[2:3]                   // 000000005288: D6520000 00090500
	global_load_b128 v[4:7], v[0:1], off                       // 000000005290: EE05C07C 00000004 00000000
	s_wait_loadcnt 0x0                                         // 00000000529C: BFC00000
	v_dual_mov_b32 v0, v7 :: v_dual_ashrrev_i32 v13, 31, v12   // 0000000052A0: CA2C0107 000C189F
	v_lshl_add_u64 v[14:15], v[12:13], 2, s[0:1]               // 0000000052A8: D652000E 0001050C
	v_dual_mov_b32 v3, v7 :: v_dual_mov_b32 v8, v7             // 0000000052B0: CA100107 03080107
	v_dual_mov_b32 v9, v7 :: v_dual_mov_b32 v10, v7            // 0000000052B8: CA100107 090A0107
	v_readfirstlane_b32 s2, v6                                 // 0000000052C0: 7E040506
	v_mov_b32_e32 v6, v7                                       // 0000000052C4: 7E0C0307
	v_med3_num_f16 v0, s2, v4, v5                              // 0000000052C8: D6320000 04160802
	v_fmaak_f16 v3, s2, v4, 0x3c00                             // 0000000052D0: 70060802 00003C00
	v_fmamk_f16 v8, s2, 0x3e00, v4                             // 0000000052D8: 6E100802 00003E00
	v_dual_mov_b32 v4, v7 :: v_dual_mov_b32 v5, v7             // 0000000052E0: CA100107 04040107
	v_dual_mov_b32 v1, v7 :: v_dual_mov_b32 v2, v7             // 0000000052E8: CA100107 01020107
	s_clause 0x4                                               // 0000000052F0: BF850004
	global_store_b96 v[14:15], v[8:10], off offset:16          // 0000000052F4: EE07007C 04000000 0000100E
	global_store_b128 v[14:15], v[4:7], off offset:28          // 000000005300: EE07407C 02000000 00001C0E
	global_store_b128 v[14:15], v[4:7], off offset:44          // 00000000530C: EE07407C 02000000 00002C0E
	global_store_b128 v[14:15], v[0:3], off                    // 000000005318: EE07407C 00000000 0000000E
	global_store_b32 v12, v7, s[0:1] offset:60 scale_offset    // 000000005324: EE068000 03810000 00003C0C
	s_endpgm                                                   // 000000005330: BFB00000
	s_nop 0                                                    // 000000005334: BF800000
	s_nop 0                                                    // 000000005338: BF800000
	s_nop 0                                                    // 00000000533C: BF800000
	s_nop 0                                                    // 000000005340: BF800000
	s_nop 0                                                    // 000000005344: BF800000
	s_nop 0                                                    // 000000005348: BF800000
	s_nop 0                                                    // 00000000534C: BF800000
	s_nop 0                                                    // 000000005350: BF800000
	s_nop 0                                                    // 000000005354: BF800000
	s_nop 0                                                    // 000000005358: BF800000
	s_nop 0                                                    // 00000000535C: BF800000
	s_nop 0                                                    // 000000005360: BF800000
	s_nop 0                                                    // 000000005364: BF800000
	s_nop 0                                                    // 000000005368: BF800000
	s_nop 0                                                    // 00000000536C: BF800000
	s_nop 0                                                    // 000000005370: BF800000
	s_nop 0                                                    // 000000005374: BF800000
	s_nop 0                                                    // 000000005378: BF800000
	s_nop 0                                                    // 00000000537C: BF800000
	s_nop 0                                                    // 000000005380: BF800000
	s_nop 0                                                    // 000000005384: BF800000
	s_nop 0                                                    // 000000005388: BF800000
	s_nop 0                                                    // 00000000538C: BF800000
	s_nop 0                                                    // 000000005390: BF800000
	s_nop 0                                                    // 000000005394: BF800000
	s_nop 0                                                    // 000000005398: BF800000
	s_nop 0                                                    // 00000000539C: BF800000
	s_nop 0                                                    // 0000000053A0: BF800000
	s_nop 0                                                    // 0000000053A4: BF800000
	s_nop 0                                                    // 0000000053A8: BF800000
	s_nop 0                                                    // 0000000053AC: BF800000
	s_nop 0                                                    // 0000000053B0: BF800000
	s_nop 0                                                    // 0000000053B4: BF800000
	s_nop 0                                                    // 0000000053B8: BF800000
	s_nop 0                                                    // 0000000053BC: BF800000
	s_nop 0                                                    // 0000000053C0: BF800000
	s_nop 0                                                    // 0000000053C4: BF800000
	s_nop 0                                                    // 0000000053C8: BF800000
	s_nop 0                                                    // 0000000053CC: BF800000
	s_nop 0                                                    // 0000000053D0: BF800000
	s_nop 0                                                    // 0000000053D4: BF800000
	s_nop 0                                                    // 0000000053D8: BF800000
	s_nop 0                                                    // 0000000053DC: BF800000
	s_nop 0                                                    // 0000000053E0: BF800000
	s_nop 0                                                    // 0000000053E4: BF800000
	s_nop 0                                                    // 0000000053E8: BF800000
	s_nop 0                                                    // 0000000053EC: BF800000
	s_nop 0                                                    // 0000000053F0: BF800000
	s_nop 0                                                    // 0000000053F4: BF800000
	s_nop 0                                                    // 0000000053F8: BF800000
	s_nop 0                                                    // 0000000053FC: BF800000

0000000000005400 <valu_dpp64>:
	s_load_b32 s2, s[0:1], 0x2c                                // 000000005400: F4000080 F800002C
	s_bfe_u32 s3, ttmp6, 0x4000c                               // 000000005408: 9303FF72 0004000C
	s_and_b32 s4, ttmp6, 15                                    // 000000005410: 8B048F72
	s_add_co_i32 s3, s3, 1                                     // 000000005414: 81038103
	s_getreg_b32 s5, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000005418: B885199C
	s_mul_i32 s3, ttmp9, s3                                    // 00000000541C: 96030375
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 000000005420: BF8704D9
	s_add_co_i32 s4, s4, s3                                    // 000000005424: 81040304
	s_wait_kmcnt 0x0                                           // 000000005428: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 00000000542C: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s5, 0                                         // 000000005434: BF068005
	s_cselect_b32 s3, ttmp9, s4                                // 000000005438: 98030475
	v_mad_u32 v0, s3, s2, v0                                   // 00000000543C: D6350000 04000403
	s_load_b32 s2, s[0:1], 0x18                                // 000000005444: F4000080 F8000018
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000544C: BF870091
	v_lshlrev_b32_e32 v1, 2, v0                                // 000000005450: 30020082
	v_or_b32_e32 v2, 3, v1                                     // 000000005454: 38040283
	s_wait_kmcnt 0x0                                           // 000000005458: BFC70000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000545C: BF870001
	v_cmp_gt_i32_e32 vcc_lo, s2, v2                            // 000000005460: 7C880402
	s_and_saveexec_b32 s2, vcc_lo                              // 000000005464: BE82206A
	s_cbranch_execz 28                                         // 000000005468: BFA5001C <valu_dpp64+0xdc>
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000000546C: F4004000 F8000000
	s_wait_kmcnt 0x0                                           // 000000005474: BFC70000
	global_load_b32 v2, v1, s[2:3] offset:12 scale_offset      // 000000005478: EE050002 00010002 00000C01
	s_wait_loadcnt 0x0                                         // 000000005484: BFC00000
	v_dual_mov_b32 v3, v2 :: v_dual_lshlrev_b32 v0, 4, v0      // 000000005488: CA220102 03000084
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000005490: BF870121
	v_dual_mov_b32 v4, v2 :: v_dual_ashrrev_i32 v1, 31, v0     // 000000005494: CA2C0102 0400009F
	v_mov_b32_e32 v5, v2                                       // 00000000549C: 7E0A0302
	v_lshl_add_u64 v[0:1], v[0:1], 2, s[0:1]                   // 0000000054A0: D6520000 00010500
	s_clause 0x3                                               // 0000000054A8: BF850003
	global_store_b128 v[0:1], v[2:5], off                      // 0000000054AC: EE07407C 01000000 00000000
	global_store_b128 v[0:1], v[2:5], off offset:16            // 0000000054B8: EE07407C 01000000 00001000
	global_store_b128 v[0:1], v[2:5], off offset:32            // 0000000054C4: EE07407C 01000000 00002000
	global_store_b128 v[0:1], v[2:5], off offset:48            // 0000000054D0: EE07407C 01000000 00003000
	s_endpgm                                                   // 0000000054DC: BFB00000
	s_code_end                                                 // 0000000054E0: BF9F0000
	s_code_end                                                 // 0000000054E4: BF9F0000
	s_code_end                                                 // 0000000054E8: BF9F0000
	s_code_end                                                 // 0000000054EC: BF9F0000
	s_code_end                                                 // 0000000054F0: BF9F0000
	s_code_end                                                 // 0000000054F4: BF9F0000
	s_code_end                                                 // 0000000054F8: BF9F0000
	s_code_end                                                 // 0000000054FC: BF9F0000
	s_code_end                                                 // 000000005500: BF9F0000
	s_code_end                                                 // 000000005504: BF9F0000
	s_code_end                                                 // 000000005508: BF9F0000
	s_code_end                                                 // 00000000550C: BF9F0000
	s_code_end                                                 // 000000005510: BF9F0000
	s_code_end                                                 // 000000005514: BF9F0000
	s_code_end                                                 // 000000005518: BF9F0000
	s_code_end                                                 // 00000000551C: BF9F0000
	s_code_end                                                 // 000000005520: BF9F0000
	s_code_end                                                 // 000000005524: BF9F0000
	s_code_end                                                 // 000000005528: BF9F0000
	s_code_end                                                 // 00000000552C: BF9F0000
	s_code_end                                                 // 000000005530: BF9F0000
	s_code_end                                                 // 000000005534: BF9F0000
	s_code_end                                                 // 000000005538: BF9F0000
	s_code_end                                                 // 00000000553C: BF9F0000
	s_code_end                                                 // 000000005540: BF9F0000
	s_code_end                                                 // 000000005544: BF9F0000
	s_code_end                                                 // 000000005548: BF9F0000
	s_code_end                                                 // 00000000554C: BF9F0000
	s_code_end                                                 // 000000005550: BF9F0000
	s_code_end                                                 // 000000005554: BF9F0000
	s_code_end                                                 // 000000005558: BF9F0000
	s_code_end                                                 // 00000000555C: BF9F0000
	s_code_end                                                 // 000000005560: BF9F0000
	s_code_end                                                 // 000000005564: BF9F0000
	s_code_end                                                 // 000000005568: BF9F0000
	s_code_end                                                 // 00000000556C: BF9F0000
	s_code_end                                                 // 000000005570: BF9F0000
	s_code_end                                                 // 000000005574: BF9F0000
	s_code_end                                                 // 000000005578: BF9F0000
	s_code_end                                                 // 00000000557C: BF9F0000
	s_code_end                                                 // 000000005580: BF9F0000
	s_code_end                                                 // 000000005584: BF9F0000
	s_code_end                                                 // 000000005588: BF9F0000
	s_code_end                                                 // 00000000558C: BF9F0000
	s_code_end                                                 // 000000005590: BF9F0000
	s_code_end                                                 // 000000005594: BF9F0000
	s_code_end                                                 // 000000005598: BF9F0000
	s_code_end                                                 // 00000000559C: BF9F0000
	s_code_end                                                 // 0000000055A0: BF9F0000
	s_code_end                                                 // 0000000055A4: BF9F0000
	s_code_end                                                 // 0000000055A8: BF9F0000
	s_code_end                                                 // 0000000055AC: BF9F0000
	s_code_end                                                 // 0000000055B0: BF9F0000
	s_code_end                                                 // 0000000055B4: BF9F0000
	s_code_end                                                 // 0000000055B8: BF9F0000
	s_code_end                                                 // 0000000055BC: BF9F0000
	s_code_end                                                 // 0000000055C0: BF9F0000
	s_code_end                                                 // 0000000055C4: BF9F0000
	s_code_end                                                 // 0000000055C8: BF9F0000
	s_code_end                                                 // 0000000055CC: BF9F0000
	s_code_end                                                 // 0000000055D0: BF9F0000
	s_code_end                                                 // 0000000055D4: BF9F0000
	s_code_end                                                 // 0000000055D8: BF9F0000
	s_code_end                                                 // 0000000055DC: BF9F0000
	s_code_end                                                 // 0000000055E0: BF9F0000
	s_code_end                                                 // 0000000055E4: BF9F0000
	s_code_end                                                 // 0000000055E8: BF9F0000
	s_code_end                                                 // 0000000055EC: BF9F0000
	s_code_end                                                 // 0000000055F0: BF9F0000
	s_code_end                                                 // 0000000055F4: BF9F0000
	s_code_end                                                 // 0000000055F8: BF9F0000
	s_code_end                                                 // 0000000055FC: BF9F0000
	s_code_end                                                 // 000000005600: BF9F0000
	s_code_end                                                 // 000000005604: BF9F0000
	s_code_end                                                 // 000000005608: BF9F0000
	s_code_end                                                 // 00000000560C: BF9F0000
	s_code_end                                                 // 000000005610: BF9F0000
	s_code_end                                                 // 000000005614: BF9F0000
	s_code_end                                                 // 000000005618: BF9F0000
	s_code_end                                                 // 00000000561C: BF9F0000
	s_code_end                                                 // 000000005620: BF9F0000
	s_code_end                                                 // 000000005624: BF9F0000
	s_code_end                                                 // 000000005628: BF9F0000
	s_code_end                                                 // 00000000562C: BF9F0000
	s_code_end                                                 // 000000005630: BF9F0000
	s_code_end                                                 // 000000005634: BF9F0000
	s_code_end                                                 // 000000005638: BF9F0000
	s_code_end                                                 // 00000000563C: BF9F0000
	s_code_end                                                 // 000000005640: BF9F0000
	s_code_end                                                 // 000000005644: BF9F0000
	s_code_end                                                 // 000000005648: BF9F0000
	s_code_end                                                 // 00000000564C: BF9F0000
	s_code_end                                                 // 000000005650: BF9F0000
	s_code_end                                                 // 000000005654: BF9F0000
	s_code_end                                                 // 000000005658: BF9F0000
	s_code_end                                                 // 00000000565C: BF9F0000
	s_code_end                                                 // 000000005660: BF9F0000
	s_code_end                                                 // 000000005664: BF9F0000
	s_code_end                                                 // 000000005668: BF9F0000
	s_code_end                                                 // 00000000566C: BF9F0000
	s_code_end                                                 // 000000005670: BF9F0000
	s_code_end                                                 // 000000005674: BF9F0000
	s_code_end                                                 // 000000005678: BF9F0000
	s_code_end                                                 // 00000000567C: BF9F0000
