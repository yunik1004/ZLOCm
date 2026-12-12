
/data/gfx1250/fft_callbacks.co:	file format elf64-amdgpu

Disassembly of section .text:

0000000000001700 <_Z8load_r32PvmS_S_>:
	s_wait_loadcnt_dscnt 0x0                                   // 000000001700: BFC80000
	s_wait_kmcnt 0x0                                           // 000000001704: BFC70000
	v_lshl_add_u64 v[0:1], v[2:3], 2, v[0:1]                   // 000000001708: D6520000 04010502
	s_mov_b64 s[0:1], lit64(0xaaaaaaab)                        // 000000001710: BE8001FE AAAAAAAB 00000000
	flat_load_b32 v6, v[0:1]                                   // 00000000171C: EC05007C 00000006 00000000
	flat_load_b32 v7, v[4:5]                                   // 000000001728: EC05007C 00000007 00000004
	s_wait_xcnt 0x1                                            // 000000001734: BFC50001
	v_dual_mov_b32 v1, 0 :: v_dual_mov_b32 v0, v2              // 000000001738: CA100080 01000102
	s_wait_xcnt 0x0                                            // 000000001740: BFC50000
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001744: BF870091
	v_mul_u64_e32 v[4:5], s[0:1], v[0:1]                       // 000000001748: 54080000
	v_mov_b32_e32 v0, v5                                       // 00000000174C: 7E000305
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001750: BF870091
	v_mad_nc_u64_u32 v[4:5], 0xaaaaaaab, v3, v[0:1]            // 000000001754: D6FA0004 040206FF AAAAAAAB
	v_dual_mov_b32 v0, v5 :: v_dual_mov_b32 v5, v1             // 000000001760: CA100105 00040101
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001768: BF870091
	v_mad_nc_u64_u32 v[4:5], 0xaaaaaaaa, v2, v[4:5]            // 00000000176C: D6FA0004 041204FF AAAAAAAA
	v_dual_mov_b32 v4, v5 :: v_dual_mov_b32 v5, v1             // 000000001778: CA100105 04040101
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001780: BF870091
	v_add_nc_u64_e32 v[0:1], v[0:1], v[4:5]                    // 000000001784: 50000900
	v_mad_nc_u64_u32 v[0:1], 0xaaaaaaaa, v3, v[0:1]            // 000000001788: D6FA0000 040206FF AAAAAAAA
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001794: BF870091
	v_lshrrev_b64 v[0:1], 1, v[0:1]                            // 000000001798: D73D0000 00020081
	v_mul_u64_e32 v[0:1], 3, v[0:1]                            // 0000000017A0: 54000083
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000017A4: BF870091
	v_sub_nc_u64_e32 v[0:1], v[2:3], v[0:1]                    // 0000000017A8: 52000102
	v_clz_i32_u32_e32 v2, v1                                   // 0000000017AC: 7E047301
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000017B0: BF870091
	v_min_u32_e32 v2, 32, v2                                   // 0000000017B4: 260404A0
	v_lshlrev_b64_e32 v[0:1], v2, v[0:1]                       // 0000000017B8: 3E000102
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000017BC: BF870091
	v_min_u32_e32 v0, 1, v0                                    // 0000000017C0: 26000081
	v_dual_sub_nc_u32 v1, 32, v2 :: v_dual_bitop2_b32 v0, v1, v0 bitop3:0x54// 0000000017C4: CF5120A0 00020101 00540001
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000017D0: BF870091
	v_cvt_f32_u32_e32 v0, v0                                   // 0000000017D4: 7E000D00
	v_ldexp_f32 v0, v0, v1                                     // 0000000017D8: D71C0000 00020300
	s_wait_loadcnt_dscnt 0x0                                   // 0000000017E0: BFC80000
	s_delay_alu instid0(VALU_DEP_1)                            // 0000000017E4: BF870001
	v_fmac_f32_e32 v0, v6, v7                                  // 0000000017E8: 56000F06
	s_set_pc_i64 s[30:31]                                      // 0000000017EC: BE80481E

00000000000017f0 <_Z8load_r64PvmS_S_>:
	s_wait_loadcnt_dscnt 0x0                                   // 0000000017F0: BFC80000
	s_wait_kmcnt 0x0                                           // 0000000017F4: BFC70000
	v_lshl_add_u64 v[0:1], v[2:3], 3, v[0:1]                   // 0000000017F8: D6520000 04010702
	s_mov_b64 s[0:1], lit64(0xaaaaaaab)                        // 000000001800: BE8001FE AAAAAAAB 00000000
	flat_load_b64 v[6:7], v[4:5]                               // 00000000180C: EC05407C 00000006 00000004
	flat_load_b64 v[8:9], v[0:1]                               // 000000001818: EC05407C 00000008 00000000
	s_wait_xcnt 0x0                                            // 000000001824: BFC50000
	v_dual_mov_b32 v1, 0 :: v_dual_mov_b32 v0, v2              // 000000001828: CA100080 01000102
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000001830: BF870111
	v_mov_b32_e32 v11, v1                                      // 000000001834: 7E160301
	v_mul_u64_e32 v[4:5], s[0:1], v[0:1]                       // 000000001838: 54080000
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000183C: BF870091
	v_mov_b32_e32 v0, v5                                       // 000000001840: 7E000305
	v_mad_nc_u64_u32 v[4:5], 0xaaaaaaab, v3, v[0:1]            // 000000001844: D6FA0004 040206FF AAAAAAAB
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001850: BF870091
	v_dual_mov_b32 v0, v5 :: v_dual_mov_b32 v5, v1             // 000000001854: CA100105 00040101
	v_mad_nc_u64_u32 v[4:5], 0xaaaaaaaa, v2, v[4:5]            // 00000000185C: D6FA0004 041204FF AAAAAAAA
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001868: BF870091
	v_mov_b32_e32 v10, v5                                      // 00000000186C: 7E140305
	v_add_nc_u64_e32 v[0:1], v[0:1], v[10:11]                  // 000000001870: 50001500
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001874: BF870091
	v_mad_nc_u64_u32 v[0:1], 0xaaaaaaaa, v3, v[0:1]            // 000000001878: D6FA0000 040206FF AAAAAAAA
	v_lshrrev_b64 v[0:1], 1, v[0:1]                            // 000000001884: D73D0000 00020081
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000188C: BF870091
	v_mul_u64_e32 v[0:1], 3, v[0:1]                            // 000000001890: 54000083
	v_sub_nc_u64_e32 v[0:1], v[2:3], v[0:1]                    // 000000001894: 52000102
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000001898: BF870111
	v_cvt_f64_u32_e32 v[2:3], v1                               // 00000000189C: 7E042D01
	v_cvt_f64_u32_e32 v[0:1], v0                               // 0000000018A0: 7E002D00
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000018A4: BF870092
	v_ldexp_f64 v[2:3], v[2:3], 32                             // 0000000018A8: D72B0002 00014102
	v_add_f64_e32 v[0:1], v[2:3], v[0:1]                       // 0000000018B0: 04000102
	s_wait_loadcnt_dscnt 0x0                                   // 0000000018B4: BFC80000
	s_delay_alu instid0(VALU_DEP_1)                            // 0000000018B8: BF870001
	v_fmac_f64_e32 v[0:1], v[8:9], v[6:7]                      // 0000000018BC: 2E000D08
	s_set_pc_i64 s[30:31]                                      // 0000000018C0: BE80481E

00000000000018c4 <_Z8load_r16PvmS_S_>:
	s_wait_loadcnt_dscnt 0x0                                   // 0000000018C4: BFC80000
	s_wait_kmcnt 0x0                                           // 0000000018C8: BFC70000
	v_lshl_add_u64 v[0:1], v[2:3], 1, v[0:1]                   // 0000000018CC: D6520000 04010302
	s_mov_b64 s[0:1], lit64(0xaaaaaaab)                        // 0000000018D4: BE8001FE AAAAAAAB 00000000
	flat_load_u16 v6, v[0:1]                                   // 0000000018E0: EC04807C 00000006 00000000
	flat_load_b32 v7, v[4:5]                                   // 0000000018EC: EC05007C 00000007 00000004
	s_wait_xcnt 0x1                                            // 0000000018F8: BFC50001
	v_dual_mov_b32 v1, 0 :: v_dual_mov_b32 v0, v2              // 0000000018FC: CA100080 01000102
	s_wait_xcnt 0x0                                            // 000000001904: BFC50000
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001908: BF870091
	v_mul_u64_e32 v[4:5], s[0:1], v[0:1]                       // 00000000190C: 54080000
	v_mov_b32_e32 v0, v5                                       // 000000001910: 7E000305
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001914: BF870091
	v_mad_nc_u64_u32 v[4:5], 0xaaaaaaab, v3, v[0:1]            // 000000001918: D6FA0004 040206FF AAAAAAAB
	v_dual_mov_b32 v0, v5 :: v_dual_mov_b32 v5, v1             // 000000001924: CA100105 00040101
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000192C: BF870091
	v_mad_nc_u64_u32 v[4:5], 0xaaaaaaaa, v2, v[4:5]            // 000000001930: D6FA0004 041204FF AAAAAAAA
	v_dual_mov_b32 v4, v5 :: v_dual_mov_b32 v5, v1             // 00000000193C: CA100105 04040101
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001944: BF870091
	v_add_nc_u64_e32 v[0:1], v[0:1], v[4:5]                    // 000000001948: 50000900
	v_mad_nc_u64_u32 v[0:1], 0xaaaaaaaa, v3, v[0:1]            // 00000000194C: D6FA0000 040206FF AAAAAAAA
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001958: BF870091
	v_lshrrev_b64 v[0:1], 1, v[0:1]                            // 00000000195C: D73D0000 00020081
	v_mul_u64_e32 v[0:1], 3, v[0:1]                            // 000000001964: 54000083
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001968: BF870091
	v_sub_nc_u64_e32 v[0:1], v[2:3], v[0:1]                    // 00000000196C: 52000102
	v_clz_i32_u32_e32 v2, v1                                   // 000000001970: 7E047301
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001974: BF870091
	v_min_u32_e32 v2, 32, v2                                   // 000000001978: 260404A0
	v_lshlrev_b64_e32 v[0:1], v2, v[0:1]                       // 00000000197C: 3E000102
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001980: BF870091
	v_min_u32_e32 v0, 1, v0                                    // 000000001984: 26000081
	v_dual_sub_nc_u32 v1, 32, v2 :: v_dual_bitop2_b32 v0, v1, v0 bitop3:0x54// 000000001988: CF5120A0 00020101 00540001
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001994: BF870091
	v_cvt_f32_u32_e32 v0, v0                                   // 000000001998: 7E000D00
	v_ldexp_f32 v0, v0, v1                                     // 00000000199C: D71C0000 00020300
	s_wait_loadcnt_dscnt 0x0                                   // 0000000019A4: BFC80000
	s_delay_alu instid0(VALU_DEP_1)                            // 0000000019A8: BF870001
	v_fma_mixlo_f16 v0, v7, v6, v0 op_sel_hi:[0,1,0]           // 0000000019AC: CC210000 14020D07
	s_set_pc_i64 s[30:31]                                      // 0000000019B4: BE80481E

00000000000019b8 <_Z8load_c32PvmS_S_>:
	s_wait_loadcnt_dscnt 0x0                                   // 0000000019B8: BFC80000
	s_wait_kmcnt 0x0                                           // 0000000019BC: BFC70000
	v_lshl_add_u64 v[0:1], v[2:3], 3, v[0:1]                   // 0000000019C0: D6520000 04010702
	s_mov_b64 s[0:1], lit64(0xaaaaaaab)                        // 0000000019C8: BE8001FE AAAAAAAB 00000000
	flat_load_b32 v10, v[4:5]                                  // 0000000019D4: EC05007C 0000000A 00000004
	flat_load_b64 v[6:7], v[0:1]                               // 0000000019E0: EC05407C 00000006 00000000
	s_wait_xcnt 0x0                                            // 0000000019EC: BFC50000
	v_dual_mov_b32 v1, 0 :: v_dual_mov_b32 v0, v2              // 0000000019F0: CA100080 01000102
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 0000000019F8: BF870111
	v_mov_b32_e32 v9, v1                                       // 0000000019FC: 7E120301
	v_mul_u64_e32 v[4:5], s[0:1], v[0:1]                       // 000000001A00: 54080000
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001A04: BF870091
	v_mov_b32_e32 v0, v5                                       // 000000001A08: 7E000305
	v_mad_nc_u64_u32 v[4:5], 0xaaaaaaab, v3, v[0:1]            // 000000001A0C: D6FA0004 040206FF AAAAAAAB
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001A18: BF870091
	v_dual_mov_b32 v0, v5 :: v_dual_mov_b32 v5, v1             // 000000001A1C: CA100105 00040101
	v_mad_nc_u64_u32 v[4:5], 0xaaaaaaaa, v2, v[4:5]            // 000000001A24: D6FA0004 041204FF AAAAAAAA
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001A30: BF870091
	v_mov_b32_e32 v8, v5                                       // 000000001A34: 7E100305
	v_add_nc_u64_e32 v[0:1], v[0:1], v[8:9]                    // 000000001A38: 50001100
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001A3C: BF870091
	v_mad_nc_u64_u32 v[0:1], 0xaaaaaaaa, v3, v[0:1]            // 000000001A40: D6FA0000 040206FF AAAAAAAA
	v_lshrrev_b64 v[0:1], 1, v[0:1]                            // 000000001A4C: D73D0000 00020081
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001A54: BF870091
	v_mul_u64_e32 v[0:1], 3, v[0:1]                            // 000000001A58: 54000083
	v_sub_nc_u64_e32 v[0:1], v[2:3], v[0:1]                    // 000000001A5C: 52000102
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001A60: BF870091
	v_clz_i32_u32_e32 v2, v1                                   // 000000001A64: 7E047301
	v_min_u32_e32 v2, 32, v2                                   // 000000001A68: 260404A0
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001A6C: BF870091
	v_lshlrev_b64_e32 v[0:1], v2, v[0:1]                       // 000000001A70: 3E000102
	v_min_u32_e32 v0, 1, v0                                    // 000000001A74: 26000081
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001A78: BF870091
	v_dual_sub_nc_u32 v1, 32, v2 :: v_dual_bitop2_b32 v0, v1, v0 bitop3:0x54// 000000001A7C: CF5120A0 00020101 00540001
	v_cvt_f32_u32_e32 v0, v0                                   // 000000001A88: 7E000D00
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000001A8C: BF8700A1
	v_ldexp_f32 v0, v0, v1                                     // 000000001A90: D71C0000 00020300
	s_wait_loadcnt_dscnt 0x0                                   // 000000001A98: BFC80000
	v_dual_fmac_f32 v0, v6, v10 :: v_dual_mul_f32 v1, v7, v10  // 000000001A9C: C8061506 00001507
	s_set_pc_i64 s[30:31]                                      // 000000001AA4: BE80481E

0000000000001aa8 <_Z8load_c64PvmS_S_>:
	s_wait_loadcnt_dscnt 0x0                                   // 000000001AA8: BFC80000
	s_wait_kmcnt 0x0                                           // 000000001AAC: BFC70000
	v_lshl_add_u64 v[0:1], v[2:3], 4, v[0:1]                   // 000000001AB0: D6520000 04010902
	s_mov_b64 s[0:1], lit64(0xaaaaaaab)                        // 000000001AB8: BE8001FE AAAAAAAB 00000000
	flat_load_b64 v[10:11], v[4:5]                             // 000000001AC4: EC05407C 0000000A 00000004
	flat_load_b128 v[6:9], v[0:1]                              // 000000001AD0: EC05C07C 00000006 00000000
	s_wait_xcnt 0x0                                            // 000000001ADC: BFC50000
	v_dual_mov_b32 v1, 0 :: v_dual_mov_b32 v0, v2              // 000000001AE0: CA100080 01000102
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000001AE8: BF870111
	v_mov_b32_e32 v13, v1                                      // 000000001AEC: 7E1A0301
	v_mul_u64_e32 v[4:5], s[0:1], v[0:1]                       // 000000001AF0: 54080000
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001AF4: BF870091
	v_mov_b32_e32 v0, v5                                       // 000000001AF8: 7E000305
	v_mad_nc_u64_u32 v[4:5], 0xaaaaaaab, v3, v[0:1]            // 000000001AFC: D6FA0004 040206FF AAAAAAAB
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001B08: BF870091
	v_dual_mov_b32 v0, v5 :: v_dual_mov_b32 v5, v1             // 000000001B0C: CA100105 00040101
	v_mad_nc_u64_u32 v[4:5], 0xaaaaaaaa, v2, v[4:5]            // 000000001B14: D6FA0004 041204FF AAAAAAAA
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001B20: BF870091
	v_mov_b32_e32 v12, v5                                      // 000000001B24: 7E180305
	v_add_nc_u64_e32 v[0:1], v[0:1], v[12:13]                  // 000000001B28: 50001900
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001B2C: BF870091
	v_mad_nc_u64_u32 v[0:1], 0xaaaaaaaa, v3, v[0:1]            // 000000001B30: D6FA0000 040206FF AAAAAAAA
	v_lshrrev_b64 v[0:1], 1, v[0:1]                            // 000000001B3C: D73D0000 00020081
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001B44: BF870091
	v_mul_u64_e32 v[0:1], 3, v[0:1]                            // 000000001B48: 54000083
	v_sub_nc_u64_e32 v[0:1], v[2:3], v[0:1]                    // 000000001B4C: 52000102
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000001B50: BF870111
	v_cvt_f64_u32_e32 v[2:3], v1                               // 000000001B54: 7E042D01
	v_cvt_f64_u32_e32 v[0:1], v0                               // 000000001B58: 7E002D00
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001B5C: BF870092
	v_ldexp_f64 v[2:3], v[2:3], 32                             // 000000001B60: D72B0002 00014102
	v_add_f64_e32 v[0:1], v[2:3], v[0:1]                       // 000000001B68: 04000102
	s_wait_loadcnt_dscnt 0x0                                   // 000000001B6C: BFC80000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000001B70: BF870001
	v_fmac_f64_e32 v[0:1], v[6:7], v[10:11]                    // 000000001B74: 2E001506
	v_mul_f64_e32 v[2:3], v[8:9], v[10:11]                     // 000000001B78: 0C041508
	s_set_pc_i64 s[30:31]                                      // 000000001B7C: BE80481E

0000000000001b80 <_Z8load_c16PvmS_S_>:
	s_wait_loadcnt_dscnt 0x0                                   // 000000001B80: BFC80000
	s_wait_kmcnt 0x0                                           // 000000001B84: BFC70000
	v_lshl_add_u64 v[0:1], v[2:3], 2, v[0:1]                   // 000000001B88: D6520000 04010502
	s_mov_b64 s[0:1], lit64(0xaaaaaaab)                        // 000000001B90: BE8001FE AAAAAAAB 00000000
	flat_load_b32 v8, v[4:5]                                   // 000000001B9C: EC05007C 00000008 00000004
	flat_load_b32 v9, v[0:1]                                   // 000000001BA8: EC05007C 00000009 00000000
	s_wait_xcnt 0x0                                            // 000000001BB4: BFC50000
	v_dual_mov_b32 v1, 0 :: v_dual_mov_b32 v0, v2              // 000000001BB8: CA100080 01000102
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000001BC0: BF870111
	v_mov_b32_e32 v7, v1                                       // 000000001BC4: 7E0E0301
	v_mul_u64_e32 v[4:5], s[0:1], v[0:1]                       // 000000001BC8: 54080000
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001BCC: BF870091
	v_mov_b32_e32 v0, v5                                       // 000000001BD0: 7E000305
	v_mad_nc_u64_u32 v[4:5], 0xaaaaaaab, v3, v[0:1]            // 000000001BD4: D6FA0004 040206FF AAAAAAAB
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001BE0: BF870091
	v_dual_mov_b32 v0, v5 :: v_dual_mov_b32 v5, v1             // 000000001BE4: CA100105 00040101
	v_mad_nc_u64_u32 v[4:5], 0xaaaaaaaa, v2, v[4:5]            // 000000001BEC: D6FA0004 041204FF AAAAAAAA
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001BF8: BF870091
	v_mov_b32_e32 v6, v5                                       // 000000001BFC: 7E0C0305
	v_add_nc_u64_e32 v[0:1], v[0:1], v[6:7]                    // 000000001C00: 50000D00
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001C04: BF870091
	v_mad_nc_u64_u32 v[0:1], 0xaaaaaaaa, v3, v[0:1]            // 000000001C08: D6FA0000 040206FF AAAAAAAA
	v_lshrrev_b64 v[0:1], 1, v[0:1]                            // 000000001C14: D73D0000 00020081
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001C1C: BF870091
	v_mul_u64_e32 v[0:1], 3, v[0:1]                            // 000000001C20: 54000083
	v_sub_nc_u64_e32 v[0:1], v[2:3], v[0:1]                    // 000000001C24: 52000102
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001C28: BF870091
	v_clz_i32_u32_e32 v2, v1                                   // 000000001C2C: 7E047301
	v_min_u32_e32 v2, 32, v2                                   // 000000001C30: 260404A0
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001C34: BF870091
	v_lshlrev_b64_e32 v[0:1], v2, v[0:1]                       // 000000001C38: 3E000102
	v_min_u32_e32 v0, 1, v0                                    // 000000001C3C: 26000081
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001C40: BF870091
	v_dual_sub_nc_u32 v1, 32, v2 :: v_dual_bitop2_b32 v0, v1, v0 bitop3:0x54// 000000001C44: CF5120A0 00020101 00540001
	v_cvt_f32_u32_e32 v0, v0                                   // 000000001C50: 7E000D00
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_2)// 000000001C54: BF870131
	v_ldexp_f32 v0, v0, v1                                     // 000000001C58: D71C0000 00020300
	s_wait_loadcnt_dscnt 0x0                                   // 000000001C60: BFC80000
	v_fma_mixlo_f16 v1, v8, v9, 0 op_sel:[0,1,0] op_sel_hi:[0,1,0]// 000000001C64: CC211001 12021308
	v_fma_mixlo_f16 v0, v8, v9, v0 op_sel_hi:[0,1,0]           // 000000001C6C: CC210000 14021308
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000001C74: BF870112
	v_lshlrev_b32_e32 v1, 16, v1                               // 000000001C78: 30020290
	v_and_b32_e32 v0, 0xffff, v0                               // 000000001C7C: 360000FF 0000FFFF
	s_delay_alu instid0(VALU_DEP_1)                            // 000000001C84: BF870001
	v_or_b32_e32 v0, v1, v0                                    // 000000001C88: 38000101
	s_set_pc_i64 s[30:31]                                      // 000000001C8C: BE80481E

0000000000001c90 <_Z9store_r32PvmfS_S_>:
	s_wait_loadcnt_dscnt 0x0                                   // 000000001C90: BFC80000
	s_wait_kmcnt 0x0                                           // 000000001C94: BFC70000
	v_dual_mov_b32 v7, v6 :: v_dual_mov_b32 v6, v5             // 000000001C98: CA100106 07060105
	s_clz_i32_u32 s0, 0                                        // 000000001CA0: BE800A80
	v_lshl_add_u64 v[0:1], v[2:3], 2, v[0:1]                   // 000000001CA4: D6520000 04010502
	s_min_u32 s0, s0, 32                                       // 000000001CAC: 8980A000
	flat_load_b32 v5, v[6:7]                                   // 000000001CB0: EC05007C 00000005 00000006
	s_wait_xcnt 0x0                                            // 000000001CBC: BFC50000
	v_dual_mov_b32 v7, 0 :: v_dual_bitop2_b32 v6, 1, v2 bitop3:0x40// 000000001CC0: CF212080 00000081 06400207
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000001CCC: BF8700A1
	v_lshlrev_b64_e32 v[6:7], s0, v[6:7]                       // 000000001CD0: 3E0C0C00
	s_sub_co_i32 s0, 32, s0                                    // 000000001CD4: 818000A0
	v_min_u32_e32 v6, 1, v6                                    // 000000001CD8: 260C0C81
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001CDC: BF870091
	v_or_b32_e32 v6, v7, v6                                    // 000000001CE0: 380C0D07
	v_cvt_f32_u32_e32 v6, v6                                   // 000000001CE4: 7E0C0D06
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000001CE8: BF8700A1
	v_ldexp_f32 v6, v6, s0                                     // 000000001CEC: D71C0006 00000106
	s_wait_loadcnt_dscnt 0x0                                   // 000000001CF4: BFC80000
	v_fmac_f32_e32 v6, v4, v5                                  // 000000001CF8: 560C0B04
	flat_store_b32 v[0:1], v6                                  // 000000001CFC: EC06807C 03000000 00000000
	s_wait_dscnt 0x0                                           // 000000001D08: BFC60000
	s_set_pc_i64 s[30:31]                                      // 000000001D0C: BE80481E

0000000000001d10 <_Z9store_r64PvmdS_S_>:
	s_wait_loadcnt_dscnt 0x0                                   // 000000001D10: BFC80000
	s_wait_kmcnt 0x0                                           // 000000001D14: BFC70000
	flat_load_b64 v[6:7], v[6:7]                               // 000000001D18: EC05407C 00000006 00000006
	v_and_b32_e32 v10, 1, v2                                   // 000000001D24: 36140481
	v_ldexp_f64 v[8:9], 0, 32                                  // 000000001D28: D72B0008 00014080
	v_lshl_add_u64 v[0:1], v[2:3], 3, v[0:1]                   // 000000001D30: D6520000 04010702
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001D38: BF870093
	v_cvt_f64_u32_e32 v[10:11], v10                            // 000000001D3C: 7E142D0A
	v_add_f64_e32 v[8:9], v[8:9], v[10:11]                     // 000000001D40: 04101508
	s_wait_loadcnt_dscnt 0x0                                   // 000000001D44: BFC80000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000001D48: BF870001
	v_fmac_f64_e32 v[8:9], v[4:5], v[6:7]                      // 000000001D4C: 2E100D04
	flat_store_b64 v[0:1], v[8:9]                              // 000000001D50: EC06C07C 04000000 00000000
	s_wait_dscnt 0x0                                           // 000000001D5C: BFC60000
	s_set_pc_i64 s[30:31]                                      // 000000001D60: BE80481E

0000000000001d64 <_Z9store_r16PvmDF16_S_S_>:
	s_wait_loadcnt_dscnt 0x0                                   // 000000001D64: BFC80000
	s_wait_kmcnt 0x0                                           // 000000001D68: BFC70000
	v_dual_mov_b32 v7, v6 :: v_dual_mov_b32 v6, v5             // 000000001D6C: CA100106 07060105
	s_clz_i32_u32 s0, 0                                        // 000000001D74: BE800A80
	v_lshl_add_u64 v[0:1], v[2:3], 1, v[0:1]                   // 000000001D78: D6520000 04010302
	s_min_u32 s0, s0, 32                                       // 000000001D80: 8980A000
	flat_load_b32 v5, v[6:7]                                   // 000000001D84: EC05007C 00000005 00000006
	s_wait_xcnt 0x0                                            // 000000001D90: BFC50000
	v_dual_mov_b32 v7, 0 :: v_dual_bitop2_b32 v6, 1, v2 bitop3:0x40// 000000001D94: CF212080 00000081 06400207
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000001DA0: BF8700A1
	v_lshlrev_b64_e32 v[6:7], s0, v[6:7]                       // 000000001DA4: 3E0C0C00
	s_sub_co_i32 s0, 32, s0                                    // 000000001DA8: 818000A0
	v_min_u32_e32 v6, 1, v6                                    // 000000001DAC: 260C0C81
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001DB0: BF870091
	v_or_b32_e32 v6, v7, v6                                    // 000000001DB4: 380C0D07
	v_cvt_f32_u32_e32 v6, v6                                   // 000000001DB8: 7E0C0D06
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000001DBC: BF8700A1
	v_ldexp_f32 v6, v6, s0                                     // 000000001DC0: D71C0006 00000106
	s_wait_loadcnt_dscnt 0x0                                   // 000000001DC8: BFC80000
	v_fma_mixlo_f16 v4, v5, v4, v6 op_sel_hi:[0,1,0]           // 000000001DCC: CC210004 141A0905
	flat_store_b16 v[0:1], v4                                  // 000000001DD4: EC06407C 02000000 00000000
	s_wait_dscnt 0x0                                           // 000000001DE0: BFC60000
	s_set_pc_i64 s[30:31]                                      // 000000001DE4: BE80481E

0000000000001de8 <_Z9store_c32Pvm15HIP_vector_typeIfLj2EES_S_>:
	s_wait_loadcnt_dscnt 0x0                                   // 000000001DE8: BFC80000
	s_wait_kmcnt 0x0                                           // 000000001DEC: BFC70000
	flat_load_b32 v8, v[6:7]                                   // 000000001DF0: EC05007C 00000008 00000006
	s_wait_xcnt 0x0                                            // 000000001DFC: BFC50000
	v_dual_mov_b32 v7, 0 :: v_dual_bitop2_b32 v6, 1, v2 bitop3:0x40// 000000001E00: CF212080 00000081 06400207
	s_clz_i32_u32 s0, 0                                        // 000000001E0C: BE800A80
	v_lshl_add_u64 v[0:1], v[2:3], 3, v[0:1]                   // 000000001E10: D6520000 04010702
	s_min_u32 s0, s0, 32                                       // 000000001E18: 8980A000
	s_delay_alu instid0(VALU_DEP_2) | instid1(SALU_CYCLE_1)    // 000000001E1C: BF870482
	v_lshlrev_b64_e32 v[6:7], s0, v[6:7]                       // 000000001E20: 3E0C0C00
	s_sub_co_i32 s0, 32, s0                                    // 000000001E24: 818000A0
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000001E28: BF8700A1
	v_min_u32_e32 v6, 1, v6                                    // 000000001E2C: 260C0C81
	s_wait_loadcnt_dscnt 0x0                                   // 000000001E30: BFC80000
	v_dual_mul_f32 v7, v8, v5 :: v_dual_bitop2_b32 v6, v7, v6 bitop3:0x54// 000000001E34: CF0D2108 00050107 06540607
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001E40: BF870091
	v_cvt_f32_u32_e32 v6, v6                                   // 000000001E44: 7E0C0D06
	v_ldexp_f32 v6, v6, s0                                     // 000000001E48: D71C0006 00000106
	s_delay_alu instid0(VALU_DEP_1)                            // 000000001E50: BF870001
	v_fmac_f32_e32 v6, v8, v4                                  // 000000001E54: 560C0908
	flat_store_b64 v[0:1], v[6:7]                              // 000000001E58: EC06C07C 03000000 00000000
	s_wait_dscnt 0x0                                           // 000000001E64: BFC60000
	s_set_pc_i64 s[30:31]                                      // 000000001E68: BE80481E

0000000000001e6c <_Z9store_c64Pvm15HIP_vector_typeIdLj2EES_S_>:
	s_wait_loadcnt_dscnt 0x0                                   // 000000001E6C: BFC80000
	s_wait_kmcnt 0x0                                           // 000000001E70: BFC70000
	flat_load_b64 v[10:11], v[8:9]                             // 000000001E74: EC05407C 0000000A 00000008
	v_and_b32_e32 v12, 1, v2                                   // 000000001E80: 36180481
	s_wait_xcnt 0x0                                            // 000000001E84: BFC50000
	v_ldexp_f64 v[8:9], 0, 32                                  // 000000001E88: D72B0008 00014080
	v_lshl_add_u64 v[0:1], v[2:3], 4, v[0:1]                   // 000000001E90: D6520000 04010902
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001E98: BF870093
	v_cvt_f64_u32_e32 v[12:13], v12                            // 000000001E9C: 7E182D0C
	v_add_f64_e32 v[8:9], v[8:9], v[12:13]                     // 000000001EA0: 04101908
	s_wait_loadcnt_dscnt 0x0                                   // 000000001EA4: BFC80000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000001EA8: BF870001
	v_fmac_f64_e32 v[8:9], v[4:5], v[10:11]                    // 000000001EAC: 2E101504
	v_mul_f64_e32 v[10:11], v[6:7], v[10:11]                   // 000000001EB0: 0C141506
	flat_store_b128 v[0:1], v[8:11]                            // 000000001EB4: EC07407C 04000000 00000000
	s_wait_dscnt 0x0                                           // 000000001EC0: BFC60000
	s_set_pc_i64 s[30:31]                                      // 000000001EC4: BE80481E

0000000000001ec8 <_Z9store_c16Pvm3c16S_S_>:
	s_wait_loadcnt_dscnt 0x0                                   // 000000001EC8: BFC80000
	s_wait_kmcnt 0x0                                           // 000000001ECC: BFC70000
	v_dual_mov_b32 v7, v6 :: v_dual_mov_b32 v6, v5             // 000000001ED0: CA100106 07060105
	s_clz_i32_u32 s0, 0                                        // 000000001ED8: BE800A80
	v_lshl_add_u64 v[0:1], v[2:3], 2, v[0:1]                   // 000000001EDC: D6520000 04010502
	s_min_u32 s0, s0, 32                                       // 000000001EE4: 8980A000
	flat_load_b32 v5, v[6:7]                                   // 000000001EE8: EC05007C 00000005 00000006
	s_wait_xcnt 0x0                                            // 000000001EF4: BFC50000
	v_dual_mov_b32 v7, 0 :: v_dual_bitop2_b32 v6, 1, v2 bitop3:0x40// 000000001EF8: CF212080 00000081 06400207
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000001F04: BF8700A1
	v_lshlrev_b64_e32 v[6:7], s0, v[6:7]                       // 000000001F08: 3E0C0C00
	s_sub_co_i32 s0, 32, s0                                    // 000000001F0C: 818000A0
	v_min_u32_e32 v6, 1, v6                                    // 000000001F10: 260C0C81
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001F14: BF870091
	v_dual_lshrrev_b32 v7, 16, v4 :: v_dual_bitop2_b32 v6, v7, v6 bitop3:0x54// 000000001F18: CF552090 00040107 06540607
	v_cvt_f32_u32_e32 v6, v6                                   // 000000001F24: 7E0C0D06
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000001F28: BF870112
	v_cvt_f32_f16_e32 v7, v7                                   // 000000001F2C: 7E0E1707
	v_ldexp_f32 v6, v6, s0                                     // 000000001F30: D71C0006 00000106
	s_wait_loadcnt_dscnt 0x0                                   // 000000001F38: BFC80000
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_3)// 000000001F3C: BF870191
	v_fma_mix_f32 v4, v5, v4, v6 op_sel_hi:[0,1,0]             // 000000001F40: CC200004 141A0905
	v_mul_f32_e32 v5, v5, v7                                   // 000000001F48: 100A0F05
	s_delay_alu instid0(VALU_DEP_1)                            // 000000001F4C: BF870001
	v_cvt_pk_f16_f32 v2, v4, v5                                // 000000001F50: D76F0002 00020B04
	flat_store_b32 v[0:1], v2                                  // 000000001F58: EC06807C 01000000 00000000
	s_wait_dscnt 0x0                                           // 000000001F64: BFC60000
	s_set_pc_i64 s[30:31]                                      // 000000001F68: BE80481E
	s_code_end                                                 // 000000001F6C: BF9F0000
	s_code_end                                                 // 000000001F70: BF9F0000
	s_code_end                                                 // 000000001F74: BF9F0000
	s_code_end                                                 // 000000001F78: BF9F0000
	s_code_end                                                 // 000000001F7C: BF9F0000
	s_code_end                                                 // 000000001F80: BF9F0000
	s_code_end                                                 // 000000001F84: BF9F0000
	s_code_end                                                 // 000000001F88: BF9F0000
	s_code_end                                                 // 000000001F8C: BF9F0000
	s_code_end                                                 // 000000001F90: BF9F0000
	s_code_end                                                 // 000000001F94: BF9F0000
	s_code_end                                                 // 000000001F98: BF9F0000
	s_code_end                                                 // 000000001F9C: BF9F0000
	s_code_end                                                 // 000000001FA0: BF9F0000
	s_code_end                                                 // 000000001FA4: BF9F0000
	s_code_end                                                 // 000000001FA8: BF9F0000
	s_code_end                                                 // 000000001FAC: BF9F0000
	s_code_end                                                 // 000000001FB0: BF9F0000
	s_code_end                                                 // 000000001FB4: BF9F0000
	s_code_end                                                 // 000000001FB8: BF9F0000
	s_code_end                                                 // 000000001FBC: BF9F0000
	s_code_end                                                 // 000000001FC0: BF9F0000
	s_code_end                                                 // 000000001FC4: BF9F0000
	s_code_end                                                 // 000000001FC8: BF9F0000
	s_code_end                                                 // 000000001FCC: BF9F0000
	s_code_end                                                 // 000000001FD0: BF9F0000
	s_code_end                                                 // 000000001FD4: BF9F0000
	s_code_end                                                 // 000000001FD8: BF9F0000
	s_code_end                                                 // 000000001FDC: BF9F0000
	s_code_end                                                 // 000000001FE0: BF9F0000
	s_code_end                                                 // 000000001FE4: BF9F0000
	s_code_end                                                 // 000000001FE8: BF9F0000
	s_code_end                                                 // 000000001FEC: BF9F0000
	s_code_end                                                 // 000000001FF0: BF9F0000
	s_code_end                                                 // 000000001FF4: BF9F0000
	s_code_end                                                 // 000000001FF8: BF9F0000
	s_code_end                                                 // 000000001FFC: BF9F0000
	s_code_end                                                 // 000000002000: BF9F0000
	s_code_end                                                 // 000000002004: BF9F0000
	s_code_end                                                 // 000000002008: BF9F0000
	s_code_end                                                 // 00000000200C: BF9F0000
	s_code_end                                                 // 000000002010: BF9F0000
	s_code_end                                                 // 000000002014: BF9F0000
	s_code_end                                                 // 000000002018: BF9F0000
	s_code_end                                                 // 00000000201C: BF9F0000
	s_code_end                                                 // 000000002020: BF9F0000
	s_code_end                                                 // 000000002024: BF9F0000
	s_code_end                                                 // 000000002028: BF9F0000
	s_code_end                                                 // 00000000202C: BF9F0000
	s_code_end                                                 // 000000002030: BF9F0000
	s_code_end                                                 // 000000002034: BF9F0000
	s_code_end                                                 // 000000002038: BF9F0000
	s_code_end                                                 // 00000000203C: BF9F0000
	s_code_end                                                 // 000000002040: BF9F0000
	s_code_end                                                 // 000000002044: BF9F0000
	s_code_end                                                 // 000000002048: BF9F0000
	s_code_end                                                 // 00000000204C: BF9F0000
	s_code_end                                                 // 000000002050: BF9F0000
	s_code_end                                                 // 000000002054: BF9F0000
	s_code_end                                                 // 000000002058: BF9F0000
	s_code_end                                                 // 00000000205C: BF9F0000
	s_code_end                                                 // 000000002060: BF9F0000
	s_code_end                                                 // 000000002064: BF9F0000
	s_code_end                                                 // 000000002068: BF9F0000
	s_code_end                                                 // 00000000206C: BF9F0000
	s_code_end                                                 // 000000002070: BF9F0000
	s_code_end                                                 // 000000002074: BF9F0000
	s_code_end                                                 // 000000002078: BF9F0000
	s_code_end                                                 // 00000000207C: BF9F0000
	s_code_end                                                 // 000000002080: BF9F0000
	s_code_end                                                 // 000000002084: BF9F0000
	s_code_end                                                 // 000000002088: BF9F0000
	s_code_end                                                 // 00000000208C: BF9F0000
	s_code_end                                                 // 000000002090: BF9F0000
	s_code_end                                                 // 000000002094: BF9F0000
	s_code_end                                                 // 000000002098: BF9F0000
	s_code_end                                                 // 00000000209C: BF9F0000
	s_code_end                                                 // 0000000020A0: BF9F0000
	s_code_end                                                 // 0000000020A4: BF9F0000
	s_code_end                                                 // 0000000020A8: BF9F0000
	s_code_end                                                 // 0000000020AC: BF9F0000
	s_code_end                                                 // 0000000020B0: BF9F0000
	s_code_end                                                 // 0000000020B4: BF9F0000
	s_code_end                                                 // 0000000020B8: BF9F0000
	s_code_end                                                 // 0000000020BC: BF9F0000
	s_code_end                                                 // 0000000020C0: BF9F0000
	s_code_end                                                 // 0000000020C4: BF9F0000
	s_code_end                                                 // 0000000020C8: BF9F0000
	s_code_end                                                 // 0000000020CC: BF9F0000
	s_code_end                                                 // 0000000020D0: BF9F0000
	s_code_end                                                 // 0000000020D4: BF9F0000
	s_code_end                                                 // 0000000020D8: BF9F0000
	s_code_end                                                 // 0000000020DC: BF9F0000
	s_code_end                                                 // 0000000020E0: BF9F0000
	s_code_end                                                 // 0000000020E4: BF9F0000
	s_code_end                                                 // 0000000020E8: BF9F0000
	s_code_end                                                 // 0000000020EC: BF9F0000
	s_code_end                                                 // 0000000020F0: BF9F0000
	s_code_end                                                 // 0000000020F4: BF9F0000
	s_code_end                                                 // 0000000020F8: BF9F0000
	s_code_end                                                 // 0000000020FC: BF9F0000
