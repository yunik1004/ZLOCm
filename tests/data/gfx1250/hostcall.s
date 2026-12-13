
/data/gfx1250/hostcall.co:	file format elf64-amdgpu

Disassembly of section .text:

0000000000002000 <print>:
	s_clause 0x1                                               // 000000002000: BF850001
	s_load_b32 s2, s[0:1], 0x24                                // 000000002004: F4000080 F8000024
	s_load_b32 s3, s[0:1], 0x0                                 // 00000000200C: F40000C0 F8000000
	s_bfe_u32 s4, ttmp6, 0x4000c                               // 000000002014: 9304FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 00000000201C: 8B058F72
	s_add_co_i32 s4, s4, 1                                     // 000000002020: 81048104
	s_getreg_b32 s6, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000002024: B886199C
	s_mul_i32 s4, ttmp9, s4                                    // 000000002028: 96040475
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_4) | instid1(SALU_CYCLE_1)// 00000000202C: BF8704D9
	s_add_co_i32 s5, s5, s4                                    // 000000002030: 81050405
	s_wait_kmcnt 0x0                                           // 000000002034: BFC70000
	s_and_b32 s2, s2, 0xffff                                   // 000000002038: 8B02FF02 0000FFFF
	s_cmp_eq_u32 s6, 0                                         // 000000002040: BF068006
	s_cselect_b32 s4, ttmp9, s5                                // 000000002044: 98040575
	v_mad_u32 v4, s4, s2, v0                                   // 000000002048: D6350004 04000404
	s_mov_b32 s2, exec_lo                                      // 000000002050: BE82007E
	s_delay_alu instid0(VALU_DEP_1)                            // 000000002054: BF870001
	v_cmpx_gt_i32_e64 s3, v4                                   // 000000002058: D4C4007E 00020803
	s_cbranch_execz 5153                                       // 000000002060: BFA51421 <print+0x50e8>
	s_add_nc_u64 s[2:3], s[0:1], 24                            // 000000002064: A9829800
	v_mbcnt_lo_u32_b32 v36, -1, 0                              // 000000002068: D71F0024 000100C1
	s_load_b64 s[8:9], s[2:3], 0x50                            // 000000002070: F4002201 F8000050
	v_mov_b64_e32 v[2:3], 0                                    // 000000002078: 7E043A80
	s_wait_xcnt 0x0                                            // 00000000207C: BFC50000
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000002080: BF870092
	v_readfirstlane_b32 s2, v36                                // 000000002084: 7E040524
	v_cmp_eq_u32_e64 s2, s2, v36                               // 000000002088: D44A0002 00024802
	s_and_saveexec_b32 s3, s2                                  // 000000002090: BE832002
	s_cbranch_execz 80                                         // 000000002094: BFA50050 <print+0x1d8>
	v_mov_b32_e32 v0, 0                                        // 000000002098: 7E000280
	s_mov_b32 s4, exec_lo                                      // 00000000209C: BE84007E
	s_wait_kmcnt 0x0                                           // 0000000020A0: BFC70000
	global_load_b64 v[8:9], v0, s[8:9] offset:24 scope:SCOPE_SYS// 0000000020A4: EE054008 000C0008 00001800
	s_wait_loadcnt 0x0                                         // 0000000020B0: BFC00000
	global_inv scope:SCOPE_SYS                                 // 0000000020B4: EE0AC07C 000C0000 00000000
	s_clause 0x1                                               // 0000000020C0: BF850001
	global_load_b64 v[2:3], v0, s[8:9] offset:40               // 0000000020C4: EE054008 00000002 00002800
	global_load_b64 v[6:7], v0, s[8:9]                         // 0000000020D0: EE054008 00000006 00000000
	s_wait_loadcnt 0x1                                         // 0000000020DC: BFC00001
	v_and_b32_e32 v2, v2, v8                                   // 0000000020E0: 36041102
	v_and_b32_e32 v3, v3, v9                                   // 0000000020E4: 36061303
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 0000000020E8: BF8700A1
	v_mul_u64_e32 v[2:3], 24, v[2:3]                           // 0000000020EC: 54040498
	s_wait_loadcnt 0x0                                         // 0000000020F0: BFC00000
	v_add_nc_u64_e32 v[2:3], v[6:7], v[2:3]                    // 0000000020F4: 50040506
	global_load_b64 v[6:7], v[2:3], off scope:SCOPE_SYS        // 0000000020F8: EE05407C 000C0006 00000002
	s_wait_xcnt 0x0                                            // 000000002104: BFC50000
	s_wait_loadcnt 0x0                                         // 000000002108: BFC00000
	global_atomic_cmpswap_b64 v[2:3], v0, v[6:9], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000210C: EE108008 031C0002 00001800
	s_wait_loadcnt 0x0                                         // 000000002118: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000211C: EE0AC07C 000C0000 00000000
	s_wait_xcnt 0x0                                            // 000000002128: BFC50000
	v_cmpx_ne_u64_e64 v[2:3], v[8:9]                           // 00000000212C: D4DD007E 00021102
	s_cbranch_execz 38                                         // 000000002134: BFA50026 <print+0x1d0>
	s_mov_b32 s5, 0                                            // 000000002138: BE850080
	s_sleep 1                                                  // 00000000213C: BF830001
	s_clause 0x1                                               // 000000002140: BF850001
	global_load_b64 v[6:7], v0, s[8:9] offset:40               // 000000002144: EE054008 00000006 00002800
	global_load_b64 v[10:11], v0, s[8:9]                       // 000000002150: EE054008 0000000A 00000000
	v_mov_b64_e32 v[8:9], v[2:3]                               // 00000000215C: 7E103B02
	s_wait_loadcnt 0x1                                         // 000000002160: BFC00001
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000002164: BF8700A1
	v_and_b32_e32 v1, v6, v8                                   // 000000002168: 36021106
	s_wait_loadcnt 0x0                                         // 00000000216C: BFC00000
	v_mad_nc_u64_u32 v[2:3], v1, 24, v[10:11]                  // 000000002170: D6FA0002 04293101
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000002178: BF870093
	v_and_b32_e32 v1, v7, v9                                   // 00000000217C: 36021307
	v_mad_u32 v3, v1, 24, v3                                   // 000000002180: D6350003 040D3101
	global_load_b64 v[6:7], v[2:3], off scope:SCOPE_SYS        // 000000002188: EE05407C 000C0006 00000002
	s_wait_xcnt 0x0                                            // 000000002194: BFC50000
	s_wait_loadcnt 0x0                                         // 000000002198: BFC00000
	global_atomic_cmpswap_b64 v[2:3], v0, v[6:9], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000219C: EE108008 031C0002 00001800
	s_wait_loadcnt 0x0                                         // 0000000021A8: BFC00000
	global_inv scope:SCOPE_SYS                                 // 0000000021AC: EE0AC07C 000C0000 00000000
	v_cmp_eq_u64_e32 vcc_lo, v[2:3], v[8:9]                    // 0000000021B8: 7CB41102
	s_or_b32 s5, vcc_lo, s5                                    // 0000000021BC: 8C05056A
	s_wait_xcnt 0x0                                            // 0000000021C0: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s5                        // 0000000021C4: 917E057E
	s_cbranch_execnz 65500                                     // 0000000021C8: BFA6FFDC <print+0x13c>
	s_or_b32 exec_lo, exec_lo, s5                              // 0000000021CC: 8C7E057E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000021D0: BF870009
	s_or_b32 exec_lo, exec_lo, s4                              // 0000000021D4: 8C7E047E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000021D8: BF870009
	s_or_b32 exec_lo, exec_lo, s3                              // 0000000021DC: 8C7E037E
	v_readfirstlane_b32 s4, v2                                 // 0000000021E0: 7E080502
	v_mov_b32_e32 v1, 0                                        // 0000000021E4: 7E020280
	v_readfirstlane_b32 s5, v3                                 // 0000000021E8: 7E0A0503
	s_mov_b32 s3, exec_lo                                      // 0000000021EC: BE83007E
	s_wait_kmcnt 0x0                                           // 0000000021F0: BFC70000
	s_clause 0x1                                               // 0000000021F4: BF850001
	global_load_b64 v[10:11], v1, s[8:9] offset:40             // 0000000021F8: EE054008 0000000A 00002801
	global_load_b128 v[6:9], v1, s[8:9]                        // 000000002204: EE05C008 00000006 00000001
	s_wait_loadcnt 0x1                                         // 000000002210: BFC00001
	v_and_b32_e32 v12, s4, v10                                 // 000000002214: 36181404
	v_and_b32_e32 v13, s5, v11                                 // 000000002218: 361A1605
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000221C: BF8700A1
	v_mul_u64_e32 v[2:3], 24, v[12:13]                         // 000000002220: 54041898
	s_wait_loadcnt 0x0                                         // 000000002224: BFC00000
	v_add_nc_u64_e32 v[10:11], v[6:7], v[2:3]                  // 000000002228: 50140506
	s_and_saveexec_b32 s6, s2                                  // 00000000222C: BE862002
	s_cbranch_execz 7                                          // 000000002230: BFA50007 <print+0x250>
	v_mov_b64_e32 v[2:3], lit64(0x100000002)                   // 000000002234: 7E043AFE 00000002 00000001
	v_mov_b32_e32 v0, s3                                       // 000000002240: 7E000203
	global_store_b128 v[10:11], v[0:3], off offset:8           // 000000002244: EE07407C 00000000 0000080A
	s_wait_xcnt 0x0                                            // 000000002250: BFC50000
	s_or_b32 exec_lo, exec_lo, s6                              // 000000002254: 8C7E067E
	v_lshlrev_b64_e32 v[2:3], 12, v[12:13]                     // 000000002258: 3E04188C
	s_mov_b32 s12, 0                                           // 00000000225C: BE8C0080
	v_dual_lshlrev_b32 v0, 6, v36 :: v_dual_mov_b32 v12, 33    // 000000002260: CF448086 002400A1 0C000000
	s_mov_b32 s14, s12                                         // 00000000226C: BE8E000C
	s_mov_b32 s15, s12                                         // 000000002270: BE8F000C
	s_mov_b32 s13, s12                                         // 000000002274: BE8D000C
	s_delay_alu instid0(VALU_DEP_2)                            // 000000002278: BF870002
	v_add_nc_u64_e32 v[2:3], v[8:9], v[2:3]                    // 00000000227C: 50040508
	v_mov_b64_e32 v[18:19], s[14:15]                           // 000000002280: 7E243A0E
	v_mov_b64_e32 v[16:17], s[12:13]                           // 000000002284: 7E203A0C
	v_dual_mov_b32 v13, v1 :: v_dual_mov_b32 v14, v1           // 000000002288: CA100101 0D0E0101
	v_mov_b32_e32 v15, v1                                      // 000000002290: 7E1E0301
	v_readfirstlane_b32 s6, v2                                 // 000000002294: 7E0C0502
	v_readfirstlane_b32 s7, v3                                 // 000000002298: 7E0E0503
	s_clause 0x3                                               // 00000000229C: BF850003
	global_store_b128 v0, v[12:15], s[6:7]                     // 0000000022A0: EE074006 06000000 00000000
	global_store_b128 v0, v[16:19], s[6:7] offset:16           // 0000000022AC: EE074006 08000000 00001000
	global_store_b128 v0, v[16:19], s[6:7] offset:32           // 0000000022B8: EE074006 08000000 00002000
	global_store_b128 v0, v[16:19], s[6:7] offset:48           // 0000000022C4: EE074006 08000000 00003000
	s_wait_xcnt 0x0                                            // 0000000022D0: BFC50000
	s_and_saveexec_b32 s3, s2                                  // 0000000022D4: BE832002
	s_cbranch_execz 105                                        // 0000000022D8: BFA50069 <print+0x480>
	v_dual_mov_b32 v5, 0 :: v_dual_mov_b32 v15, s5             // 0000000022DC: CF208080 00000005 0F000005
	s_mov_b32 s6, exec_lo                                      // 0000000022E8: BE86007E
	s_clause 0x1                                               // 0000000022EC: BF850001
	global_load_b64 v[16:17], v5, s[8:9] offset:32 scope:SCOPE_SYS// 0000000022F0: EE054008 000C0010 00002005
	global_load_b64 v[8:9], v5, s[8:9] offset:40               // 0000000022FC: EE054008 00000008 00002805
	s_wait_loadcnt 0x0                                         // 000000002308: BFC00000
	v_dual_mov_b32 v14, s4 :: v_dual_bitop2_b32 v9, s5, v9 bitop3:0x40// 00000000230C: CF212004 00000005 0940090E
	v_and_b32_e32 v8, s4, v8                                   // 000000002318: 36101004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000231C: BF870091
	v_mul_u64_e32 v[8:9], 24, v[8:9]                           // 000000002320: 54101098
	v_add_nc_u64_e32 v[12:13], v[6:7], v[8:9]                  // 000000002324: 50181106
	global_store_b64 v[12:13], v[16:17], off                   // 000000002328: EE06C07C 08000000 0000000C
	global_wb scope:SCOPE_SYS                                  // 000000002334: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000002340: BFC10000
	s_wait_xcnt 0x0                                            // 000000002344: BFC50000
	global_atomic_cmpswap_b64 v[8:9], v5, v[14:17], s[8:9] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000002348: EE108008 071C0008 00002005
	s_wait_loadcnt 0x0                                         // 000000002354: BFC00000
	v_cmpx_ne_u64_e64 v[8:9], v[16:17]                         // 000000002358: D4DD007E 00022108
	s_cbranch_execz 22                                         // 000000002360: BFA50016 <print+0x3bc>
	s_mov_b32 s7, 0                                            // 000000002364: BE870080
	v_dual_mov_b32 v6, s4 :: v_dual_mov_b32 v7, s5             // 000000002368: CA100004 06060005
	s_sleep 1                                                  // 000000002370: BF830001
	global_store_b64 v[12:13], v[8:9], off                     // 000000002374: EE06C07C 04000000 0000000C
	global_wb scope:SCOPE_SYS                                  // 000000002380: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000238C: BFC10000
	s_wait_xcnt 0x0                                            // 000000002390: BFC50000
	global_atomic_cmpswap_b64 v[6:7], v5, v[6:9], s[8:9] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000002394: EE108008 031C0006 00002005
	s_wait_loadcnt 0x0                                         // 0000000023A0: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[6:7], v[8:9]                    // 0000000023A4: 7CB41106
	v_mov_b64_e32 v[8:9], v[6:7]                               // 0000000023A8: 7E103B06
	s_or_b32 s7, vcc_lo, s7                                    // 0000000023AC: 8C07076A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000023B0: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s7                        // 0000000023B4: 917E077E
	s_cbranch_execnz 65515                                     // 0000000023B8: BFA6FFEB <print+0x368>
	s_or_b32 exec_lo, exec_lo, s6                              // 0000000023BC: 8C7E067E
	v_mov_b32_e32 v9, 0                                        // 0000000023C0: 7E120280
	s_mov_b32 s7, exec_lo                                      // 0000000023C4: BE87007E
	s_mov_b32 s6, exec_lo                                      // 0000000023C8: BE86007E
	v_mbcnt_lo_u32_b32 v5, s7, 0                               // 0000000023CC: D71F0005 00010007
	global_load_b64 v[6:7], v9, s[8:9] offset:16               // 0000000023D4: EE054008 00000006 00001009
	s_wait_xcnt 0x0                                            // 0000000023E0: BFC50000
	v_cmpx_eq_u32_e32 0, v5                                    // 0000000023E4: 7D940A80
	s_cbranch_execz 11                                         // 0000000023E8: BFA5000B <print+0x418>
	s_bcnt1_i32_b32 s7, s7                                     // 0000000023EC: BE871807
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000023F0: BF870009
	v_mov_b32_e32 v8, s7                                       // 0000000023F4: 7E100207
	global_wb scope:SCOPE_SYS                                  // 0000000023F8: EE0B007C 000C0000 00000000
	s_wait_loadcnt 0x0                                         // 000000002404: BFC00000
	s_wait_storecnt 0x0                                        // 000000002408: BFC10000
	global_atomic_add_u64 v[6:7], v[8:9], off offset:8 scope:SCOPE_SYS// 00000000240C: EE10C07C 040C0000 00000806
	s_wait_xcnt 0x0                                            // 000000002418: BFC50000
	s_or_b32 exec_lo, exec_lo, s6                              // 00000000241C: 8C7E067E
	s_wait_loadcnt 0x0                                         // 000000002420: BFC00000
	global_load_b64 v[8:9], v[6:7], off offset:16              // 000000002424: EE05407C 00000008 00001006
	s_wait_loadcnt 0x0                                         // 000000002430: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, 0, v[8:9]                         // 000000002434: 7CB41080
	s_cbranch_vccnz 17                                         // 000000002438: BFA40011 <print+0x480>
	global_load_b32 v6, v[6:7], off offset:24                  // 00000000243C: EE05007C 00000006 00001806
	s_wait_xcnt 0x0                                            // 000000002448: BFC50000
	v_mov_b32_e32 v7, 0                                        // 00000000244C: 7E0E0280
	s_wait_loadcnt 0x0                                         // 000000002450: BFC00000
	v_readfirstlane_b32 s6, v6                                 // 000000002454: 7E0C0506
	global_wb scope:SCOPE_SYS                                  // 000000002458: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000002464: BFC10000
	global_store_b64 v[8:9], v[6:7], off scope:SCOPE_SYS       // 000000002468: EE06C07C 030C0000 00000008
	s_and_b32 m0, s6, 0xffffff                                 // 000000002474: 8B7DFF06 00FFFFFF
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 00000000247C: BFB60001
	s_wait_xcnt 0x0                                            // 000000002480: BFC50000
	s_or_b32 exec_lo, exec_lo, s3                              // 000000002484: 8C7E037E
	v_add_nc_u64_e32 v[2:3], v[2:3], v[0:1]                    // 000000002488: 50040102
	s_branch 10                                                // 00000000248C: BFA0000A <print+0x4b8>
	s_wait_xcnt 0x0                                            // 000000002490: BFC50000
	s_or_b32 exec_lo, exec_lo, s3                              // 000000002494: 8C7E037E
	s_delay_alu instid0(VALU_DEP_1)                            // 000000002498: BF870001
	v_readfirstlane_b32 s3, v1                                 // 00000000249C: 7E060501
	s_cmp_eq_u32 s3, 0                                         // 0000000024A0: BF068003
	s_cbranch_scc1 3                                           // 0000000024A4: BFA20003 <print+0x4b4>
	s_sleep 1                                                  // 0000000024A8: BF830001
	s_cbranch_execnz 2                                         // 0000000024AC: BFA60002 <print+0x4b8>
	s_branch 13                                                // 0000000024B0: BFA0000D <print+0x4e8>
	s_branch 12                                                // 0000000024B4: BFA0000C <print+0x4e8>
	v_mov_b32_e32 v1, 1                                        // 0000000024B8: 7E020281
	s_and_saveexec_b32 s3, s2                                  // 0000000024BC: BE832002
	s_cbranch_execz 65523                                      // 0000000024C0: BFA5FFF3 <print+0x490>
	global_load_b32 v1, v[10:11], off offset:20 scope:SCOPE_SYS// 0000000024C4: EE05007C 000C0001 0000140A
	s_wait_loadcnt 0x0                                         // 0000000024D0: BFC00000
	global_inv scope:SCOPE_SYS                                 // 0000000024D4: EE0AC07C 000C0000 00000000
	v_and_b32_e32 v1, 1, v1                                    // 0000000024E0: 36020281
	s_branch 65514                                             // 0000000024E4: BFA0FFEA <print+0x490>
	global_load_b64 v[6:7], v[2:3], off                        // 0000000024E8: EE05407C 00000006 00000002
	s_wait_xcnt 0x0                                            // 0000000024F4: BFC50000
	s_and_saveexec_b32 s6, s2                                  // 0000000024F8: BE862002
	s_cbranch_execz 63                                         // 0000000024FC: BFA5003F <print+0x5fc>
	v_mov_b32_e32 v1, 0                                        // 000000002500: 7E020280
	s_clause 0x2                                               // 000000002504: BF850002
	global_load_b64 v[2:3], v1, s[8:9] offset:40               // 000000002508: EE054008 00000002 00002801
	global_load_b64 v[12:13], v1, s[8:9] offset:24 scope:SCOPE_SYS// 000000002514: EE054008 000C000C 00001801
	global_load_b64 v[8:9], v1, s[8:9]                         // 000000002520: EE054008 00000008 00000001
	s_wait_loadcnt 0x2                                         // 00000000252C: BFC00002
	v_readfirstlane_b32 s10, v2                                // 000000002530: 7E140502
	v_readfirstlane_b32 s11, v3                                // 000000002534: 7E160503
	s_add_nc_u64 s[2:3], s[10:11], 1                           // 000000002538: A982810A
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000253C: BF870499
	s_add_nc_u64 s[4:5], s[2:3], s[4:5]                        // 000000002540: A9840402
	s_cmp_eq_u64 s[4:5], 0                                     // 000000002544: BF108004
	s_cselect_b32 s3, s3, s5                                   // 000000002548: 98030503
	s_cselect_b32 s2, s2, s4                                   // 00000000254C: 98020402
	v_mov_b32_e32 v11, s3                                      // 000000002550: 7E160203
	s_and_b64 s[4:5], s[2:3], s[10:11]                         // 000000002554: 8B840A02
	v_mov_b32_e32 v10, s2                                      // 000000002558: 7E140202
	s_mul_u64 s[4:5], s[4:5], 24                               // 00000000255C: AA849804
	s_wait_loadcnt 0x0                                         // 000000002560: BFC00000
	v_add_nc_u64_e32 v[2:3], s[4:5], v[8:9]                    // 000000002564: 50041004
	global_store_b64 v[2:3], v[12:13], off                     // 000000002568: EE06C07C 06000000 00000002
	global_wb scope:SCOPE_SYS                                  // 000000002574: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000002580: BFC10000
	s_wait_xcnt 0x0                                            // 000000002584: BFC50000
	global_atomic_cmpswap_b64 v[10:11], v1, v[10:13], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000002588: EE108008 051C000A 00001801
	s_wait_loadcnt 0x0                                         // 000000002594: BFC00000
	v_cmp_ne_u64_e32 vcc_lo, v[10:11], v[12:13]                // 000000002598: 7CBA190A
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 00000000259C: 8B7E6A7E
	s_cbranch_execz 22                                         // 0000000025A0: BFA50016 <print+0x5fc>
	s_mov_b32 s4, 0                                            // 0000000025A4: BE840080
	v_dual_mov_b32 v8, s2 :: v_dual_mov_b32 v9, s3             // 0000000025A8: CA100002 08080003
	s_sleep 1                                                  // 0000000025B0: BF830001
	global_store_b64 v[2:3], v[10:11], off                     // 0000000025B4: EE06C07C 05000000 00000002
	global_wb scope:SCOPE_SYS                                  // 0000000025C0: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 0000000025CC: BFC10000
	s_wait_xcnt 0x0                                            // 0000000025D0: BFC50000
	global_atomic_cmpswap_b64 v[8:9], v1, v[8:11], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 0000000025D4: EE108008 041C0008 00001801
	s_wait_loadcnt 0x0                                         // 0000000025E0: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[8:9], v[10:11]                  // 0000000025E4: 7CB41508
	v_mov_b64_e32 v[10:11], v[8:9]                             // 0000000025E8: 7E143B08
	s_or_b32 s4, vcc_lo, s4                                    // 0000000025EC: 8C04046A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000025F0: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s4                        // 0000000025F4: 917E047E
	s_cbranch_execnz 65515                                     // 0000000025F8: BFA6FFEB <print+0x5a8>
	s_or_b32 exec_lo, exec_lo, s6                              // 0000000025FC: 8C7E067E
	s_get_pc_i64 s[4:5]                                        // 000000002600: BE844700
	s_add_nc_u64 s[4:5], s[4:5], lit64(0xffffffffffffe97c)     // 000000002604: A984FE04 FFFFE97C FFFFFFFF
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000002610: BF870009
	s_cmp_lg_u64 s[4:5], 0                                     // 000000002614: BF118004
	s_cbranch_scc0 628                                         // 000000002618: BFA10274 <print+0xfec>
	v_mov_b64_e32 v[14:15], lit64(0x100000002)                 // 00000000261C: 7E1C3AFE 00000002 00000001
	s_wait_loadcnt 0x0                                         // 000000002628: BFC00000
	v_dual_mov_b32 v13, 0 :: v_dual_bitop2_b32 v2, 2, v6 bitop3:0x40// 00000000262C: CF212080 00000082 0240060D
	v_dual_mov_b32 v9, v7 :: v_dual_bitop2_b32 v8, -3, v6 bitop3:0x40// 000000002638: CF212107 000000C3 08400609
	s_mov_b64 s[6:7], 53                                       // 000000002644: BE8601B5
	s_branch 5                                                 // 000000002648: BFA00005 <print+0x660>
	s_or_b32 exec_lo, exec_lo, s14                             // 00000000264C: 8C7E0E7E
	s_sub_nc_u64 s[6:7], s[6:7], s[10:11]                      // 000000002650: AA060A06
	s_add_nc_u64 s[4:5], s[4:5], s[10:11]                      // 000000002654: A9840A04
	s_cmp_lg_u64 s[6:7], 0                                     // 000000002658: BF118006
	s_cbranch_scc0 610                                         // 00000000265C: BFA10262 <print+0xfe8>
	v_min_u64 v[10:11], s[6:7], 56                             // 000000002660: D718000A 00017006
	v_cmp_gt_u64_e64 s2, s[6:7], 7                             // 000000002668: D45C0002 00010E06
	s_and_b32 vcc_lo, exec_lo, s2                              // 000000002670: 8B6A027E
	v_readfirstlane_b32 s10, v10                               // 000000002674: 7E14050A
	v_readfirstlane_b32 s11, v11                               // 000000002678: 7E16050B
	s_cbranch_vccnz 26                                         // 00000000267C: BFA4001A <print+0x6e8>
	v_mov_b64_e32 v[10:11], 0                                  // 000000002680: 7E143A80
	s_cmp_eq_u64 s[6:7], 0                                     // 000000002684: BF108006
	s_cbranch_scc1 19                                          // 000000002688: BFA20013 <print+0x6d8>
	s_mov_b64 s[2:3], 0                                        // 00000000268C: BE820180
	s_mov_b64 s[12:13], 0                                      // 000000002690: BE8C0180
	s_wait_xcnt 0x0                                            // 000000002694: BFC50000
	s_add_nc_u64 s[14:15], s[4:5], s[12:13]                    // 000000002698: A98E0C04
	s_add_nc_u64 s[12:13], s[12:13], 1                         // 00000000269C: A98C810C
	global_load_u8 v1, v13, s[14:15]                           // 0000000026A0: EE04000E 00000001 0000000D
	s_cmp_lg_u32 s10, s12                                      // 0000000026AC: BF070C0A
	s_wait_loadcnt 0x0                                         // 0000000026B0: BFC00000
	v_and_b32_e32 v12, 0xffff, v1                              // 0000000026B4: 361802FF 0000FFFF
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 0000000026BC: BF8700A1
	v_lshlrev_b64_e32 v[16:17], s2, v[12:13]                   // 0000000026C0: 3E201802
	s_add_nc_u64 s[2:3], s[2:3], 8                             // 0000000026C4: A9828802
	v_or_b32_e32 v10, v16, v10                                 // 0000000026C8: 38141510
	s_delay_alu instid0(VALU_DEP_2)                            // 0000000026CC: BF870002
	v_or_b32_e32 v11, v17, v11                                 // 0000000026D0: 38161711
	s_cbranch_scc1 65519                                       // 0000000026D4: BFA2FFEF <print+0x694>
	s_mov_b64 s[12:13], s[4:5]                                 // 0000000026D8: BE8C0104
	s_mov_b32 s16, 0                                           // 0000000026DC: BE900080
	s_cbranch_execz 3                                          // 0000000026E0: BFA50003 <print+0x6f0>
	s_branch 6                                                 // 0000000026E4: BFA00006 <print+0x700>
	s_add_nc_u64 s[12:13], s[4:5], 8                           // 0000000026E8: A98C8804
	s_mov_b32 s16, 0                                           // 0000000026EC: BE900080
	global_load_b64 v[10:11], v13, s[4:5]                      // 0000000026F0: EE054004 0000000A 0000000D
	s_add_co_i32 s16, s10, -8                                  // 0000000026FC: 8110C80A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000002700: BF870009
	s_cmp_gt_u32 s16, 7                                        // 000000002704: BF088710
	s_cbranch_scc1 28                                          // 000000002708: BFA2001C <print+0x77c>
	v_mov_b64_e32 v[16:17], 0                                  // 00000000270C: 7E203A80
	s_cmp_eq_u32 s16, 0                                        // 000000002710: BF068010
	s_cbranch_scc1 20                                          // 000000002714: BFA20014 <print+0x768>
	s_mov_b64 s[2:3], 0                                        // 000000002718: BE820180
	s_wait_xcnt 0x0                                            // 00000000271C: BFC50000
	s_mov_b64 s[14:15], 0                                      // 000000002720: BE8E0180
	s_wait_xcnt 0x0                                            // 000000002724: BFC50000
	s_add_nc_u64 s[18:19], s[12:13], s[14:15]                  // 000000002728: A9920E0C
	s_add_nc_u64 s[14:15], s[14:15], 1                         // 00000000272C: A98E810E
	global_load_u8 v1, v13, s[18:19]                           // 000000002730: EE040012 00000001 0000000D
	s_cmp_lg_u32 s16, s14                                      // 00000000273C: BF070E10
	s_wait_loadcnt 0x0                                         // 000000002740: BFC00000
	v_and_b32_e32 v12, 0xffff, v1                              // 000000002744: 361802FF 0000FFFF
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000274C: BF8700A1
	v_lshlrev_b64_e32 v[18:19], s2, v[12:13]                   // 000000002750: 3E241802
	s_add_nc_u64 s[2:3], s[2:3], 8                             // 000000002754: A9828802
	v_or_b32_e32 v16, v18, v16                                 // 000000002758: 38202112
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000275C: BF870002
	v_or_b32_e32 v17, v19, v17                                 // 000000002760: 38222313
	s_cbranch_scc1 65519                                       // 000000002764: BFA2FFEF <print+0x724>
	s_wait_xcnt 0x0                                            // 000000002768: BFC50000
	s_mov_b64 s[2:3], s[12:13]                                 // 00000000276C: BE82010C
	s_mov_b32 s17, 0                                           // 000000002770: BE910080
	s_cbranch_execz 4                                          // 000000002774: BFA50004 <print+0x788>
	s_branch 7                                                 // 000000002778: BFA00007 <print+0x798>
	s_add_nc_u64 s[2:3], s[12:13], 8                           // 00000000277C: A982880C
	s_wait_xcnt 0x0                                            // 000000002780: BFC50000
	s_mov_b32 s17, 0                                           // 000000002784: BE910080
	global_load_b64 v[16:17], v13, s[12:13]                    // 000000002788: EE05400C 00000010 0000000D
	s_add_co_i32 s17, s16, -8                                  // 000000002794: 8111C810
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000002798: BF870009
	s_cmp_gt_u32 s17, 7                                        // 00000000279C: BF088711
	s_cbranch_scc1 28                                          // 0000000027A0: BFA2001C <print+0x814>
	v_mov_b64_e32 v[18:19], 0                                  // 0000000027A4: 7E243A80
	s_cmp_eq_u32 s17, 0                                        // 0000000027A8: BF068011
	s_cbranch_scc1 20                                          // 0000000027AC: BFA20014 <print+0x800>
	s_wait_xcnt 0x0                                            // 0000000027B0: BFC50000
	s_mov_b64 s[12:13], 0                                      // 0000000027B4: BE8C0180
	s_mov_b64 s[14:15], 0                                      // 0000000027B8: BE8E0180
	s_wait_xcnt 0x0                                            // 0000000027BC: BFC50000
	s_add_nc_u64 s[18:19], s[2:3], s[14:15]                    // 0000000027C0: A9920E02
	s_add_nc_u64 s[14:15], s[14:15], 1                         // 0000000027C4: A98E810E
	global_load_u8 v1, v13, s[18:19]                           // 0000000027C8: EE040012 00000001 0000000D
	s_cmp_lg_u32 s17, s14                                      // 0000000027D4: BF070E11
	s_wait_loadcnt 0x0                                         // 0000000027D8: BFC00000
	v_and_b32_e32 v12, 0xffff, v1                              // 0000000027DC: 361802FF 0000FFFF
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 0000000027E4: BF8700A1
	v_lshlrev_b64_e32 v[20:21], s12, v[12:13]                  // 0000000027E8: 3E28180C
	s_add_nc_u64 s[12:13], s[12:13], 8                         // 0000000027EC: A98C880C
	v_or_b32_e32 v18, v20, v18                                 // 0000000027F0: 38242514
	s_delay_alu instid0(VALU_DEP_2)                            // 0000000027F4: BF870002
	v_or_b32_e32 v19, v21, v19                                 // 0000000027F8: 38262715
	s_cbranch_scc1 65519                                       // 0000000027FC: BFA2FFEF <print+0x7bc>
	s_wait_xcnt 0x0                                            // 000000002800: BFC50000
	s_mov_b64 s[12:13], s[2:3]                                 // 000000002804: BE8C0102
	s_mov_b32 s16, 0                                           // 000000002808: BE900080
	s_cbranch_execz 4                                          // 00000000280C: BFA50004 <print+0x820>
	s_branch 7                                                 // 000000002810: BFA00007 <print+0x830>
	s_wait_xcnt 0x0                                            // 000000002814: BFC50000
	s_add_nc_u64 s[12:13], s[2:3], 8                           // 000000002818: A98C8802
	s_mov_b32 s16, 0                                           // 00000000281C: BE900080
	global_load_b64 v[18:19], v13, s[2:3]                      // 000000002820: EE054002 00000012 0000000D
	s_add_co_i32 s16, s17, -8                                  // 00000000282C: 8110C811
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000002830: BF870009
	s_cmp_gt_u32 s16, 7                                        // 000000002834: BF088710
	s_cbranch_scc1 28                                          // 000000002838: BFA2001C <print+0x8ac>
	v_mov_b64_e32 v[20:21], 0                                  // 00000000283C: 7E283A80
	s_cmp_eq_u32 s16, 0                                        // 000000002840: BF068010
	s_cbranch_scc1 20                                          // 000000002844: BFA20014 <print+0x898>
	s_wait_xcnt 0x0                                            // 000000002848: BFC50000
	s_mov_b64 s[2:3], 0                                        // 00000000284C: BE820180
	s_mov_b64 s[14:15], 0                                      // 000000002850: BE8E0180
	s_wait_xcnt 0x0                                            // 000000002854: BFC50000
	s_add_nc_u64 s[18:19], s[12:13], s[14:15]                  // 000000002858: A9920E0C
	s_add_nc_u64 s[14:15], s[14:15], 1                         // 00000000285C: A98E810E
	global_load_u8 v1, v13, s[18:19]                           // 000000002860: EE040012 00000001 0000000D
	s_cmp_lg_u32 s16, s14                                      // 00000000286C: BF070E10
	s_wait_loadcnt 0x0                                         // 000000002870: BFC00000
	v_and_b32_e32 v12, 0xffff, v1                              // 000000002874: 361802FF 0000FFFF
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000287C: BF8700A1
	v_lshlrev_b64_e32 v[22:23], s2, v[12:13]                   // 000000002880: 3E2C1802
	s_add_nc_u64 s[2:3], s[2:3], 8                             // 000000002884: A9828802
	v_or_b32_e32 v20, v22, v20                                 // 000000002888: 38282916
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000288C: BF870002
	v_or_b32_e32 v21, v23, v21                                 // 000000002890: 382A2B17
	s_cbranch_scc1 65519                                       // 000000002894: BFA2FFEF <print+0x854>
	s_wait_xcnt 0x0                                            // 000000002898: BFC50000
	s_mov_b64 s[2:3], s[12:13]                                 // 00000000289C: BE82010C
	s_mov_b32 s17, 0                                           // 0000000028A0: BE910080
	s_cbranch_execz 4                                          // 0000000028A4: BFA50004 <print+0x8b8>
	s_branch 7                                                 // 0000000028A8: BFA00007 <print+0x8c8>
	s_wait_xcnt 0x0                                            // 0000000028AC: BFC50000
	s_add_nc_u64 s[2:3], s[12:13], 8                           // 0000000028B0: A982880C
	s_mov_b32 s17, 0                                           // 0000000028B4: BE910080
	global_load_b64 v[20:21], v13, s[12:13]                    // 0000000028B8: EE05400C 00000014 0000000D
	s_add_co_i32 s17, s16, -8                                  // 0000000028C4: 8111C810
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000028C8: BF870009
	s_cmp_gt_u32 s17, 7                                        // 0000000028CC: BF088711
	s_cbranch_scc1 28                                          // 0000000028D0: BFA2001C <print+0x944>
	v_mov_b64_e32 v[22:23], 0                                  // 0000000028D4: 7E2C3A80
	s_cmp_eq_u32 s17, 0                                        // 0000000028D8: BF068011
	s_cbranch_scc1 20                                          // 0000000028DC: BFA20014 <print+0x930>
	s_wait_xcnt 0x0                                            // 0000000028E0: BFC50000
	s_mov_b64 s[12:13], 0                                      // 0000000028E4: BE8C0180
	s_mov_b64 s[14:15], 0                                      // 0000000028E8: BE8E0180
	s_wait_xcnt 0x0                                            // 0000000028EC: BFC50000
	s_add_nc_u64 s[18:19], s[2:3], s[14:15]                    // 0000000028F0: A9920E02
	s_add_nc_u64 s[14:15], s[14:15], 1                         // 0000000028F4: A98E810E
	global_load_u8 v1, v13, s[18:19]                           // 0000000028F8: EE040012 00000001 0000000D
	s_cmp_lg_u32 s17, s14                                      // 000000002904: BF070E11
	s_wait_loadcnt 0x0                                         // 000000002908: BFC00000
	v_and_b32_e32 v12, 0xffff, v1                              // 00000000290C: 361802FF 0000FFFF
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000002914: BF8700A1
	v_lshlrev_b64_e32 v[24:25], s12, v[12:13]                  // 000000002918: 3E30180C
	s_add_nc_u64 s[12:13], s[12:13], 8                         // 00000000291C: A98C880C
	v_or_b32_e32 v22, v24, v22                                 // 000000002920: 382C2D18
	s_delay_alu instid0(VALU_DEP_2)                            // 000000002924: BF870002
	v_or_b32_e32 v23, v25, v23                                 // 000000002928: 382E2F19
	s_cbranch_scc1 65519                                       // 00000000292C: BFA2FFEF <print+0x8ec>
	s_wait_xcnt 0x0                                            // 000000002930: BFC50000
	s_mov_b64 s[12:13], s[2:3]                                 // 000000002934: BE8C0102
	s_mov_b32 s16, 0                                           // 000000002938: BE900080
	s_cbranch_execz 4                                          // 00000000293C: BFA50004 <print+0x950>
	s_branch 7                                                 // 000000002940: BFA00007 <print+0x960>
	s_wait_xcnt 0x0                                            // 000000002944: BFC50000
	s_add_nc_u64 s[12:13], s[2:3], 8                           // 000000002948: A98C8802
	s_mov_b32 s16, 0                                           // 00000000294C: BE900080
	global_load_b64 v[22:23], v13, s[2:3]                      // 000000002950: EE054002 00000016 0000000D
	s_add_co_i32 s16, s17, -8                                  // 00000000295C: 8110C811
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000002960: BF870009
	s_cmp_gt_u32 s16, 7                                        // 000000002964: BF088710
	s_cbranch_scc1 28                                          // 000000002968: BFA2001C <print+0x9dc>
	v_mov_b64_e32 v[24:25], 0                                  // 00000000296C: 7E303A80
	s_cmp_eq_u32 s16, 0                                        // 000000002970: BF068010
	s_cbranch_scc1 20                                          // 000000002974: BFA20014 <print+0x9c8>
	s_wait_xcnt 0x0                                            // 000000002978: BFC50000
	s_mov_b64 s[2:3], 0                                        // 00000000297C: BE820180
	s_mov_b64 s[14:15], 0                                      // 000000002980: BE8E0180
	s_wait_xcnt 0x0                                            // 000000002984: BFC50000
	s_add_nc_u64 s[18:19], s[12:13], s[14:15]                  // 000000002988: A9920E0C
	s_add_nc_u64 s[14:15], s[14:15], 1                         // 00000000298C: A98E810E
	global_load_u8 v1, v13, s[18:19]                           // 000000002990: EE040012 00000001 0000000D
	s_cmp_lg_u32 s16, s14                                      // 00000000299C: BF070E10
	s_wait_loadcnt 0x0                                         // 0000000029A0: BFC00000
	v_and_b32_e32 v12, 0xffff, v1                              // 0000000029A4: 361802FF 0000FFFF
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 0000000029AC: BF8700A1
	v_lshlrev_b64_e32 v[26:27], s2, v[12:13]                   // 0000000029B0: 3E341802
	s_add_nc_u64 s[2:3], s[2:3], 8                             // 0000000029B4: A9828802
	v_or_b32_e32 v24, v26, v24                                 // 0000000029B8: 3830311A
	s_delay_alu instid0(VALU_DEP_2)                            // 0000000029BC: BF870002
	v_or_b32_e32 v25, v27, v25                                 // 0000000029C0: 3832331B
	s_cbranch_scc1 65519                                       // 0000000029C4: BFA2FFEF <print+0x984>
	s_wait_xcnt 0x0                                            // 0000000029C8: BFC50000
	s_mov_b64 s[2:3], s[12:13]                                 // 0000000029CC: BE82010C
	s_mov_b32 s17, 0                                           // 0000000029D0: BE910080
	s_cbranch_execz 4                                          // 0000000029D4: BFA50004 <print+0x9e8>
	s_branch 7                                                 // 0000000029D8: BFA00007 <print+0x9f8>
	s_wait_xcnt 0x0                                            // 0000000029DC: BFC50000
	s_add_nc_u64 s[2:3], s[12:13], 8                           // 0000000029E0: A982880C
	s_mov_b32 s17, 0                                           // 0000000029E4: BE910080
	global_load_b64 v[24:25], v13, s[12:13]                    // 0000000029E8: EE05400C 00000018 0000000D
	s_add_co_i32 s17, s16, -8                                  // 0000000029F4: 8111C810
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000029F8: BF870009
	s_cmp_gt_u32 s17, 7                                        // 0000000029FC: BF088711
	s_cbranch_scc1 26                                          // 000000002A00: BFA2001A <print+0xa6c>
	v_mov_b64_e32 v[26:27], 0                                  // 000000002A04: 7E343A80
	s_cmp_eq_u32 s17, 0                                        // 000000002A08: BF068011
	s_cbranch_scc1 20                                          // 000000002A0C: BFA20014 <print+0xa60>
	s_wait_xcnt 0x0                                            // 000000002A10: BFC50000
	s_mov_b64 s[12:13], 0                                      // 000000002A14: BE8C0180
	s_mov_b64 s[14:15], s[2:3]                                 // 000000002A18: BE8E0102
	global_load_u8 v1, v13, s[14:15]                           // 000000002A1C: EE04000E 00000001 0000000D
	s_add_co_i32 s17, s17, -1                                  // 000000002A28: 8111C111
	s_wait_xcnt 0x0                                            // 000000002A2C: BFC50000
	s_add_nc_u64 s[14:15], s[14:15], 1                         // 000000002A30: A98E810E
	s_cmp_lg_u32 s17, 0                                        // 000000002A34: BF078011
	s_wait_loadcnt 0x0                                         // 000000002A38: BFC00000
	v_and_b32_e32 v12, 0xffff, v1                              // 000000002A3C: 361802FF 0000FFFF
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000002A44: BF8700A1
	v_lshlrev_b64_e32 v[28:29], s12, v[12:13]                  // 000000002A48: 3E38180C
	s_add_nc_u64 s[12:13], s[12:13], 8                         // 000000002A4C: A98C880C
	v_or_b32_e32 v26, v28, v26                                 // 000000002A50: 3834351C
	s_delay_alu instid0(VALU_DEP_2)                            // 000000002A54: BF870002
	v_or_b32_e32 v27, v29, v27                                 // 000000002A58: 3836371D
	s_cbranch_scc1 65519                                       // 000000002A5C: BFA2FFEF <print+0xa1c>
	s_wait_xcnt 0x0                                            // 000000002A60: BFC50000
	s_cbranch_execz 2                                          // 000000002A64: BFA50002 <print+0xa70>
	s_branch 4                                                 // 000000002A68: BFA00004 <print+0xa7c>
	s_wait_xcnt 0x0                                            // 000000002A6C: BFC50000
	global_load_b64 v[26:27], v13, s[2:3]                      // 000000002A70: EE054002 0000001A 0000000D
	s_wait_xcnt 0x0                                            // 000000002A7C: BFC50000
	v_readfirstlane_b32 s2, v36                                // 000000002A80: 7E040524
	v_mov_b64_e32 v[32:33], 0                                  // 000000002A84: 7E403A80
	s_delay_alu instid0(VALU_DEP_2)                            // 000000002A88: BF870002
	v_cmp_eq_u32_e64 s2, s2, v36                               // 000000002A8C: D44A0002 00024802
	s_and_saveexec_b32 s3, s2                                  // 000000002A94: BE832002
	s_cbranch_execz 78                                         // 000000002A98: BFA5004E <print+0xbd4>
	global_load_b64 v[30:31], v13, s[8:9] offset:24 scope:SCOPE_SYS// 000000002A9C: EE054008 000C001E 0000180D
	s_wait_loadcnt 0x0                                         // 000000002AA8: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000002AAC: EE0AC07C 000C0000 00000000
	s_clause 0x1                                               // 000000002AB8: BF850001
	global_load_b64 v[28:29], v13, s[8:9] offset:40            // 000000002ABC: EE054008 0000001C 0000280D
	global_load_b64 v[32:33], v13, s[8:9]                      // 000000002AC8: EE054008 00000020 0000000D
	s_mov_b32 s12, exec_lo                                     // 000000002AD4: BE8C007E
	s_wait_loadcnt 0x1                                         // 000000002AD8: BFC00001
	v_and_b32_e32 v28, v28, v30                                // 000000002ADC: 36383D1C
	v_and_b32_e32 v29, v29, v31                                // 000000002AE0: 363A3F1D
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000002AE4: BF8700A1
	v_mul_u64_e32 v[28:29], 24, v[28:29]                       // 000000002AE8: 54383898
	s_wait_loadcnt 0x0                                         // 000000002AEC: BFC00000
	v_add_nc_u64_e32 v[28:29], v[32:33], v[28:29]              // 000000002AF0: 50383920
	global_load_b64 v[28:29], v[28:29], off scope:SCOPE_SYS    // 000000002AF4: EE05407C 000C001C 0000001C
	s_wait_xcnt 0x0                                            // 000000002B00: BFC50000
	s_wait_loadcnt 0x0                                         // 000000002B04: BFC00000
	global_atomic_cmpswap_b64 v[32:33], v13, v[28:31], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000002B08: EE108008 0E1C0020 0000180D
	s_wait_loadcnt 0x0                                         // 000000002B14: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000002B18: EE0AC07C 000C0000 00000000
	s_wait_xcnt 0x0                                            // 000000002B24: BFC50000
	v_cmpx_ne_u64_e64 v[32:33], v[30:31]                       // 000000002B28: D4DD007E 00023D20
	s_cbranch_execz 38                                         // 000000002B30: BFA50026 <print+0xbcc>
	s_mov_b32 s13, 0                                           // 000000002B34: BE8D0080
	s_sleep 1                                                  // 000000002B38: BF830001
	s_clause 0x1                                               // 000000002B3C: BF850001
	global_load_b64 v[28:29], v13, s[8:9] offset:40            // 000000002B40: EE054008 0000001C 0000280D
	global_load_b64 v[34:35], v13, s[8:9]                      // 000000002B4C: EE054008 00000022 0000000D
	v_mov_b64_e32 v[30:31], v[32:33]                           // 000000002B58: 7E3C3B20
	s_wait_loadcnt 0x1                                         // 000000002B5C: BFC00001
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000002B60: BF8700A1
	v_and_b32_e32 v1, v28, v30                                 // 000000002B64: 36023D1C
	s_wait_loadcnt 0x0                                         // 000000002B68: BFC00000
	v_mad_nc_u64_u32 v[32:33], v1, 24, v[34:35]                // 000000002B6C: D6FA0020 04893101
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000002B74: BF870093
	v_and_b32_e32 v1, v29, v31                                 // 000000002B78: 36023F1D
	v_mad_u32 v33, v1, 24, v33                                 // 000000002B7C: D6350021 04853101
	global_load_b64 v[28:29], v[32:33], off scope:SCOPE_SYS    // 000000002B84: EE05407C 000C001C 00000020
	s_wait_xcnt 0x0                                            // 000000002B90: BFC50000
	s_wait_loadcnt 0x0                                         // 000000002B94: BFC00000
	global_atomic_cmpswap_b64 v[32:33], v13, v[28:31], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000002B98: EE108008 0E1C0020 0000180D
	s_wait_loadcnt 0x0                                         // 000000002BA4: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000002BA8: EE0AC07C 000C0000 00000000
	v_cmp_eq_u64_e32 vcc_lo, v[32:33], v[30:31]                // 000000002BB4: 7CB43D20
	s_or_b32 s13, vcc_lo, s13                                  // 000000002BB8: 8C0D0D6A
	s_wait_xcnt 0x0                                            // 000000002BBC: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s13                       // 000000002BC0: 917E0D7E
	s_cbranch_execnz 65500                                     // 000000002BC4: BFA6FFDC <print+0xb38>
	s_or_b32 exec_lo, exec_lo, s13                             // 000000002BC8: 8C7E0D7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000002BCC: BF870009
	s_or_b32 exec_lo, exec_lo, s12                             // 000000002BD0: 8C7E0C7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000002BD4: BF870009
	s_or_b32 exec_lo, exec_lo, s3                              // 000000002BD8: 8C7E037E
	s_clause 0x1                                               // 000000002BDC: BF850001
	global_load_b64 v[34:35], v13, s[8:9] offset:40            // 000000002BE0: EE054008 00000022 0000280D
	global_load_b128 v[28:31], v13, s[8:9]                     // 000000002BEC: EE05C008 0000001C 0000000D
	v_readfirstlane_b32 s12, v32                               // 000000002BF8: 7E180520
	v_readfirstlane_b32 s13, v33                               // 000000002BFC: 7E1A0521
	s_mov_b32 s3, exec_lo                                      // 000000002C00: BE83007E
	s_wait_loadcnt 0x1                                         // 000000002C04: BFC00001
	v_and_b32_e32 v34, s12, v34                                // 000000002C08: 3644440C
	v_and_b32_e32 v35, s13, v35                                // 000000002C0C: 3646460D
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000002C10: BF8700A1
	v_mul_u64_e32 v[32:33], 24, v[34:35]                       // 000000002C14: 54404498
	s_wait_loadcnt 0x0                                         // 000000002C18: BFC00000
	v_add_nc_u64_e32 v[32:33], v[28:29], v[32:33]              // 000000002C1C: 5040411C
	s_wait_xcnt 0x0                                            // 000000002C20: BFC50000
	s_and_saveexec_b32 s14, s2                                 // 000000002C24: BE8E2002
	s_cbranch_execz 4                                          // 000000002C28: BFA50004 <print+0xc3c>
	v_mov_b32_e32 v12, s3                                      // 000000002C2C: 7E180203
	global_store_b128 v[32:33], v[12:15], off offset:8         // 000000002C30: EE07407C 06000000 00000820
	s_wait_xcnt 0x0                                            // 000000002C3C: BFC50000
	s_or_b32 exec_lo, exec_lo, s14                             // 000000002C40: 8C7E0E7E
	v_cmp_lt_u64_e64 vcc_lo, s[6:7], 57                        // 000000002C44: D459006A 00017206
	v_lshlrev_b64_e32 v[34:35], 12, v[34:35]                   // 000000002C4C: 3E44448C
	v_and_b32_e32 v3, 0xffffff1f, v8                           // 000000002C50: 360610FF FFFFFF1F
	s_lshl_b32 s3, s10, 2                                      // 000000002C58: 8403820A
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(VALU_DEP_3)// 000000002C5C: BF8701A9
	s_add_co_i32 s3, s3, 28                                    // 000000002C60: 81039C03
	v_cndmask_b32_e32 v1, 0, v2, vcc_lo                        // 000000002C64: 02020480
	v_add_nc_u64_e32 v[30:31], v[30:31], v[34:35]              // 000000002C68: 503C451E
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000002C6C: BF870112
	v_or_b32_e32 v1, v3, v1                                    // 000000002C70: 38020303
	v_readfirstlane_b32 s14, v30                               // 000000002C74: 7E1C051E
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_3)// 000000002C78: BF870193
	v_readfirstlane_b32 s15, v31                               // 000000002C7C: 7E1E051F
	v_and_or_b32 v8, 0x1e0, s3, v1                             // 000000002C80: D6570008 040406FF 000001E0
	s_clause 0x3                                               // 000000002C8C: BF850003
	global_store_b128 v0, v[8:11], s[14:15]                    // 000000002C90: EE07400E 04000000 00000000
	global_store_b128 v0, v[16:19], s[14:15] offset:16         // 000000002C9C: EE07400E 08000000 00001000
	global_store_b128 v0, v[20:23], s[14:15] offset:32         // 000000002CA8: EE07400E 0A000000 00002000
	global_store_b128 v0, v[24:27], s[14:15] offset:48         // 000000002CB4: EE07400E 0C000000 00003000
	s_wait_xcnt 0x0                                            // 000000002CC0: BFC50000
	s_and_saveexec_b32 s3, s2                                  // 000000002CC4: BE832002
	s_cbranch_execz 101                                        // 000000002CC8: BFA50065 <print+0xe60>
	s_clause 0x1                                               // 000000002CCC: BF850001
	global_load_b64 v[20:21], v13, s[8:9] offset:32 scope:SCOPE_SYS// 000000002CD0: EE054008 000C0014 0000200D
	global_load_b64 v[8:9], v13, s[8:9] offset:40              // 000000002CDC: EE054008 00000008 0000280D
	s_mov_b32 s14, exec_lo                                     // 000000002CE8: BE8E007E
	v_dual_mov_b32 v18, s12 :: v_dual_mov_b32 v19, s13         // 000000002CEC: CA10000C 1212000D
	s_wait_loadcnt 0x0                                         // 000000002CF4: BFC00000
	v_and_b32_e32 v9, s13, v9                                  // 000000002CF8: 3612120D
	v_and_b32_e32 v8, s12, v8                                  // 000000002CFC: 3610100C
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000002D00: BF870091
	v_mul_u64_e32 v[8:9], 24, v[8:9]                           // 000000002D04: 54101098
	v_add_nc_u64_e32 v[16:17], v[28:29], v[8:9]                // 000000002D08: 5020111C
	global_store_b64 v[16:17], v[20:21], off                   // 000000002D0C: EE06C07C 0A000000 00000010
	global_wb scope:SCOPE_SYS                                  // 000000002D18: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000002D24: BFC10000
	s_wait_xcnt 0x0                                            // 000000002D28: BFC50000
	global_atomic_cmpswap_b64 v[10:11], v13, v[18:21], s[8:9] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000002D2C: EE108008 091C000A 0000200D
	s_wait_loadcnt 0x0                                         // 000000002D38: BFC00000
	v_cmpx_ne_u64_e64 v[10:11], v[20:21]                       // 000000002D3C: D4DD007E 0002290A
	s_cbranch_execz 22                                         // 000000002D44: BFA50016 <print+0xda0>
	s_mov_b32 s15, 0                                           // 000000002D48: BE8F0080
	v_dual_mov_b32 v8, s12 :: v_dual_mov_b32 v9, s13           // 000000002D4C: CA10000C 0808000D
	s_sleep 1                                                  // 000000002D54: BF830001
	global_store_b64 v[16:17], v[10:11], off                   // 000000002D58: EE06C07C 05000000 00000010
	global_wb scope:SCOPE_SYS                                  // 000000002D64: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000002D70: BFC10000
	s_wait_xcnt 0x0                                            // 000000002D74: BFC50000
	global_atomic_cmpswap_b64 v[8:9], v13, v[8:11], s[8:9] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000002D78: EE108008 041C0008 0000200D
	s_wait_loadcnt 0x0                                         // 000000002D84: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[8:9], v[10:11]                  // 000000002D88: 7CB41508
	v_mov_b64_e32 v[10:11], v[8:9]                             // 000000002D8C: 7E143B08
	s_or_b32 s15, vcc_lo, s15                                  // 000000002D90: 8C0F0F6A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000002D94: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s15                       // 000000002D98: 917E0F7E
	s_cbranch_execnz 65515                                     // 000000002D9C: BFA6FFEB <print+0xd4c>
	s_or_b32 exec_lo, exec_lo, s14                             // 000000002DA0: 8C7E0E7E
	global_load_b64 v[8:9], v13, s[8:9] offset:16              // 000000002DA4: EE054008 00000008 0000100D
	s_mov_b32 s15, exec_lo                                     // 000000002DB0: BE8F007E
	s_mov_b32 s14, exec_lo                                     // 000000002DB4: BE8E007E
	v_mbcnt_lo_u32_b32 v1, s15, 0                              // 000000002DB8: D71F0001 0001000F
	s_wait_xcnt 0x0                                            // 000000002DC0: BFC50000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000002DC4: BF870001
	v_cmpx_eq_u32_e32 0, v1                                    // 000000002DC8: 7D940280
	s_cbranch_execz 11                                         // 000000002DCC: BFA5000B <print+0xdfc>
	s_bcnt1_i32_b32 s15, s15                                   // 000000002DD0: BE8F180F
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000002DD4: BF870009
	v_mov_b32_e32 v12, s15                                     // 000000002DD8: 7E18020F
	global_wb scope:SCOPE_SYS                                  // 000000002DDC: EE0B007C 000C0000 00000000
	s_wait_loadcnt 0x0                                         // 000000002DE8: BFC00000
	s_wait_storecnt 0x0                                        // 000000002DEC: BFC10000
	global_atomic_add_u64 v[8:9], v[12:13], off offset:8 scope:SCOPE_SYS// 000000002DF0: EE10C07C 060C0000 00000808
	s_wait_xcnt 0x0                                            // 000000002DFC: BFC50000
	s_or_b32 exec_lo, exec_lo, s14                             // 000000002E00: 8C7E0E7E
	s_wait_loadcnt 0x0                                         // 000000002E04: BFC00000
	global_load_b64 v[10:11], v[8:9], off offset:16            // 000000002E08: EE05407C 0000000A 00001008
	s_wait_loadcnt 0x0                                         // 000000002E14: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, 0, v[10:11]                       // 000000002E18: 7CB41480
	s_cbranch_vccnz 16                                         // 000000002E1C: BFA40010 <print+0xe60>
	global_load_b32 v12, v[8:9], off offset:24                 // 000000002E20: EE05007C 0000000C 00001808
	s_wait_loadcnt 0x0                                         // 000000002E2C: BFC00000
	v_readfirstlane_b32 s14, v12                               // 000000002E30: 7E1C050C
	global_wb scope:SCOPE_SYS                                  // 000000002E34: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000002E40: BFC10000
	s_wait_xcnt 0x0                                            // 000000002E44: BFC50000
	global_store_b64 v[10:11], v[12:13], off scope:SCOPE_SYS   // 000000002E48: EE06C07C 060C0000 0000000A
	s_and_b32 m0, s14, 0xffffff                                // 000000002E54: 8B7DFF0E 00FFFFFF
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000002E5C: BFB60001
	s_wait_xcnt 0x0                                            // 000000002E60: BFC50000
	s_or_b32 exec_lo, exec_lo, s3                              // 000000002E64: 8C7E037E
	v_mov_b32_e32 v1, v13                                      // 000000002E68: 7E02030D
	s_delay_alu instid0(VALU_DEP_1)                            // 000000002E6C: BF870001
	v_add_nc_u64_e32 v[8:9], v[30:31], v[0:1]                  // 000000002E70: 5010011E
	s_branch 10                                                // 000000002E74: BFA0000A <print+0xea0>
	s_wait_xcnt 0x0                                            // 000000002E78: BFC50000
	s_or_b32 exec_lo, exec_lo, s3                              // 000000002E7C: 8C7E037E
	s_delay_alu instid0(VALU_DEP_1)                            // 000000002E80: BF870001
	v_readfirstlane_b32 s3, v1                                 // 000000002E84: 7E060501
	s_cmp_eq_u32 s3, 0                                         // 000000002E88: BF068003
	s_cbranch_scc1 3                                           // 000000002E8C: BFA20003 <print+0xe9c>
	s_sleep 1                                                  // 000000002E90: BF830001
	s_cbranch_execnz 2                                         // 000000002E94: BFA60002 <print+0xea0>
	s_branch 13                                                // 000000002E98: BFA0000D <print+0xed0>
	s_branch 12                                                // 000000002E9C: BFA0000C <print+0xed0>
	v_mov_b32_e32 v1, 1                                        // 000000002EA0: 7E020281
	s_and_saveexec_b32 s3, s2                                  // 000000002EA4: BE832002
	s_cbranch_execz 65523                                      // 000000002EA8: BFA5FFF3 <print+0xe78>
	global_load_b32 v1, v[32:33], off offset:20 scope:SCOPE_SYS// 000000002EAC: EE05007C 000C0001 00001420
	s_wait_loadcnt 0x0                                         // 000000002EB8: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000002EBC: EE0AC07C 000C0000 00000000
	v_and_b32_e32 v1, 1, v1                                    // 000000002EC8: 36020281
	s_branch 65514                                             // 000000002ECC: BFA0FFEA <print+0xe78>
	global_load_b64 v[8:9], v[8:9], off                        // 000000002ED0: EE05407C 00000008 00000008
	s_wait_xcnt 0x0                                            // 000000002EDC: BFC50000
	s_and_saveexec_b32 s14, s2                                 // 000000002EE0: BE8E2002
	s_cbranch_execz 64985                                      // 000000002EE4: BFA5FDD9 <print+0x64c>
	s_clause 0x2                                               // 000000002EE8: BF850002
	global_load_b64 v[10:11], v13, s[8:9] offset:40            // 000000002EEC: EE054008 0000000A 0000280D
	global_load_b64 v[20:21], v13, s[8:9] offset:24 scope:SCOPE_SYS// 000000002EF8: EE054008 000C0014 0000180D
	global_load_b64 v[16:17], v13, s[8:9]                      // 000000002F04: EE054008 00000010 0000000D
	s_wait_loadcnt 0x2                                         // 000000002F10: BFC00002
	v_readfirstlane_b32 s16, v10                               // 000000002F14: 7E20050A
	v_readfirstlane_b32 s17, v11                               // 000000002F18: 7E22050B
	s_add_nc_u64 s[2:3], s[16:17], 1                           // 000000002F1C: A9828110
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 000000002F20: BF870499
	s_add_nc_u64 s[12:13], s[2:3], s[12:13]                    // 000000002F24: A98C0C02
	s_cmp_eq_u64 s[12:13], 0                                   // 000000002F28: BF10800C
	s_cselect_b32 s3, s3, s13                                  // 000000002F2C: 98030D03
	s_cselect_b32 s2, s2, s12                                  // 000000002F30: 98020C02
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 000000002F34: BF8704A9
	v_dual_mov_b32 v19, s3 :: v_dual_mov_b32 v18, s2           // 000000002F38: CA100003 13120002
	s_and_b64 s[12:13], s[2:3], s[16:17]                       // 000000002F40: 8B8C1002
	s_mul_u64 s[12:13], s[12:13], 24                           // 000000002F44: AA8C980C
	s_wait_loadcnt 0x0                                         // 000000002F48: BFC00000
	v_add_nc_u64_e32 v[10:11], s[12:13], v[16:17]              // 000000002F4C: 5014200C
	global_store_b64 v[10:11], v[20:21], off                   // 000000002F50: EE06C07C 0A000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 000000002F5C: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000002F68: BFC10000
	s_wait_xcnt 0x0                                            // 000000002F6C: BFC50000
	global_atomic_cmpswap_b64 v[18:19], v13, v[18:21], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000002F70: EE108008 091C0012 0000180D
	s_wait_loadcnt 0x0                                         // 000000002F7C: BFC00000
	v_cmp_ne_u64_e32 vcc_lo, v[18:19], v[20:21]                // 000000002F80: 7CBA2912
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 000000002F84: 8B7E6A7E
	s_cbranch_execz 64944                                      // 000000002F88: BFA5FDB0 <print+0x64c>
	s_mov_b32 s12, 0                                           // 000000002F8C: BE8C0080
	v_dual_mov_b32 v16, s2 :: v_dual_mov_b32 v17, s3           // 000000002F90: CA100002 10100003
	s_sleep 1                                                  // 000000002F98: BF830001
	global_store_b64 v[10:11], v[18:19], off                   // 000000002F9C: EE06C07C 09000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 000000002FA8: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000002FB4: BFC10000
	s_wait_xcnt 0x0                                            // 000000002FB8: BFC50000
	global_atomic_cmpswap_b64 v[16:17], v13, v[16:19], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000002FBC: EE108008 081C0010 0000180D
	s_wait_loadcnt 0x0                                         // 000000002FC8: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[16:17], v[18:19]                // 000000002FCC: 7CB42510
	v_mov_b64_e32 v[18:19], v[16:17]                           // 000000002FD0: 7E243B10
	s_or_b32 s12, vcc_lo, s12                                  // 000000002FD4: 8C0C0C6A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000002FD8: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s12                       // 000000002FDC: 917E0C7E
	s_cbranch_execnz 65515                                     // 000000002FE0: BFA6FFEB <print+0xf90>
	s_branch 64921                                             // 000000002FE4: BFA0FD99 <print+0x64c>
	s_branch 354                                               // 000000002FE8: BFA00162 <print+0x1574>
	s_cbranch_execz 353                                        // 000000002FEC: BFA50161 <print+0x1574>
	v_readfirstlane_b32 s2, v36                                // 000000002FF0: 7E040524
	v_mov_b64_e32 v[2:3], 0                                    // 000000002FF4: 7E043A80
	s_delay_alu instid0(VALU_DEP_2)                            // 000000002FF8: BF870002
	v_cmp_eq_u32_e64 s2, s2, v36                               // 000000002FFC: D44A0002 00024802
	s_and_saveexec_b32 s3, s2                                  // 000000003004: BE832002
	s_cbranch_execz 79                                         // 000000003008: BFA5004F <print+0x1148>
	v_mov_b32_e32 v1, 0                                        // 00000000300C: 7E020280
	s_mov_b32 s4, exec_lo                                      // 000000003010: BE84007E
	global_load_b64 v[10:11], v1, s[8:9] offset:24 scope:SCOPE_SYS// 000000003014: EE054008 000C000A 00001801
	s_wait_loadcnt 0x0                                         // 000000003020: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000003024: EE0AC07C 000C0000 00000000
	s_clause 0x1                                               // 000000003030: BF850001
	global_load_b64 v[2:3], v1, s[8:9] offset:40               // 000000003034: EE054008 00000002 00002801
	global_load_b64 v[8:9], v1, s[8:9]                         // 000000003040: EE054008 00000008 00000001
	s_wait_loadcnt 0x1                                         // 00000000304C: BFC00001
	v_and_b32_e32 v2, v2, v10                                  // 000000003050: 36041502
	v_and_b32_e32 v3, v3, v11                                  // 000000003054: 36061703
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000003058: BF8700A1
	v_mul_u64_e32 v[2:3], 24, v[2:3]                           // 00000000305C: 54040498
	s_wait_loadcnt 0x0                                         // 000000003060: BFC00000
	v_add_nc_u64_e32 v[2:3], v[8:9], v[2:3]                    // 000000003064: 50040508
	global_load_b64 v[8:9], v[2:3], off scope:SCOPE_SYS        // 000000003068: EE05407C 000C0008 00000002
	s_wait_xcnt 0x0                                            // 000000003074: BFC50000
	s_wait_loadcnt 0x0                                         // 000000003078: BFC00000
	global_atomic_cmpswap_b64 v[2:3], v1, v[8:11], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000307C: EE108008 041C0002 00001801
	s_wait_loadcnt 0x0                                         // 000000003088: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000308C: EE0AC07C 000C0000 00000000
	s_wait_xcnt 0x0                                            // 000000003098: BFC50000
	v_cmpx_ne_u64_e64 v[2:3], v[10:11]                         // 00000000309C: D4DD007E 00021502
	s_cbranch_execz 38                                         // 0000000030A4: BFA50026 <print+0x1140>
	s_mov_b32 s5, 0                                            // 0000000030A8: BE850080
	s_sleep 1                                                  // 0000000030AC: BF830001
	s_clause 0x1                                               // 0000000030B0: BF850001
	global_load_b64 v[8:9], v1, s[8:9] offset:40               // 0000000030B4: EE054008 00000008 00002801
	global_load_b64 v[12:13], v1, s[8:9]                       // 0000000030C0: EE054008 0000000C 00000001
	v_mov_b64_e32 v[10:11], v[2:3]                             // 0000000030CC: 7E143B02
	s_wait_loadcnt 0x1                                         // 0000000030D0: BFC00001
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 0000000030D4: BF870111
	v_and_b32_e32 v2, v8, v10                                  // 0000000030D8: 36041508
	v_and_b32_e32 v5, v9, v11                                  // 0000000030DC: 360A1709
	s_wait_loadcnt 0x0                                         // 0000000030E0: BFC00000
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000030E4: BF870092
	v_mad_nc_u64_u32 v[2:3], v2, 24, v[12:13]                  // 0000000030E8: D6FA0002 04313102
	v_mad_u32 v3, v5, 24, v3                                   // 0000000030F0: D6350003 040D3105
	global_load_b64 v[8:9], v[2:3], off scope:SCOPE_SYS        // 0000000030F8: EE05407C 000C0008 00000002
	s_wait_xcnt 0x0                                            // 000000003104: BFC50000
	s_wait_loadcnt 0x0                                         // 000000003108: BFC00000
	global_atomic_cmpswap_b64 v[2:3], v1, v[8:11], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000310C: EE108008 041C0002 00001801
	s_wait_loadcnt 0x0                                         // 000000003118: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000311C: EE0AC07C 000C0000 00000000
	v_cmp_eq_u64_e32 vcc_lo, v[2:3], v[10:11]                  // 000000003128: 7CB41502
	s_or_b32 s5, vcc_lo, s5                                    // 00000000312C: 8C05056A
	s_wait_xcnt 0x0                                            // 000000003130: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s5                        // 000000003134: 917E057E
	s_cbranch_execnz 65500                                     // 000000003138: BFA6FFDC <print+0x10ac>
	s_or_b32 exec_lo, exec_lo, s5                              // 00000000313C: 8C7E057E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000003140: BF870009
	s_or_b32 exec_lo, exec_lo, s4                              // 000000003144: 8C7E047E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000003148: BF870009
	s_or_b32 exec_lo, exec_lo, s3                              // 00000000314C: 8C7E037E
	v_readfirstlane_b32 s4, v2                                 // 000000003150: 7E080502
	v_mov_b32_e32 v1, 0                                        // 000000003154: 7E020280
	v_readfirstlane_b32 s5, v3                                 // 000000003158: 7E0A0503
	s_mov_b32 s3, exec_lo                                      // 00000000315C: BE83007E
	s_wait_loadcnt 0x0                                         // 000000003160: BFC00000
	s_clause 0x1                                               // 000000003164: BF850001
	global_load_b64 v[8:9], v1, s[8:9] offset:40               // 000000003168: EE054008 00000008 00002801
	global_load_b128 v[10:13], v1, s[8:9]                      // 000000003174: EE05C008 0000000A 00000001
	s_wait_loadcnt 0x1                                         // 000000003180: BFC00001
	v_and_b32_e32 v8, s4, v8                                   // 000000003184: 36101004
	v_and_b32_e32 v9, s5, v9                                   // 000000003188: 36121205
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000318C: BF8700A1
	v_mul_u64_e32 v[2:3], 24, v[8:9]                           // 000000003190: 54041098
	s_wait_loadcnt 0x0                                         // 000000003194: BFC00000
	v_add_nc_u64_e32 v[2:3], v[10:11], v[2:3]                  // 000000003198: 5004050A
	s_wait_xcnt 0x0                                            // 00000000319C: BFC50000
	s_and_saveexec_b32 s6, s2                                  // 0000000031A0: BE862002
	s_cbranch_execz 8                                          // 0000000031A4: BFA50008 <print+0x11c8>
	v_mov_b64_e32 v[16:17], lit64(0x100000002)                 // 0000000031A8: 7E203AFE 00000002 00000001
	v_dual_mov_b32 v14, s3 :: v_dual_mov_b32 v15, v1           // 0000000031B4: CA100003 0E0E0101
	global_store_b128 v[2:3], v[14:17], off offset:8           // 0000000031BC: EE07407C 07000000 00000802
	s_wait_xcnt 0x0                                            // 0000000031C8: BFC50000
	s_or_b32 exec_lo, exec_lo, s6                              // 0000000031CC: 8C7E067E
	v_lshlrev_b64_e32 v[8:9], 12, v[8:9]                       // 0000000031D0: 3E10108C
	s_mov_b32 s12, 0                                           // 0000000031D4: BE8C0080
	v_and_or_b32 v6, 0xffffff1f, v6, 32                        // 0000000031D8: D6570006 02820CFF FFFFFF1F
	s_mov_b32 s14, s12                                         // 0000000031E4: BE8E000C
	s_mov_b32 s15, s12                                         // 0000000031E8: BE8F000C
	s_mov_b32 s13, s12                                         // 0000000031EC: BE8D000C
	v_mov_b64_e32 v[16:17], s[14:15]                           // 0000000031F0: 7E203A0E
	v_add_nc_u64_e32 v[12:13], v[12:13], v[8:9]                // 0000000031F4: 5018110C
	v_mov_b64_e32 v[14:15], s[12:13]                           // 0000000031F8: 7E1C3A0C
	v_dual_mov_b32 v8, v1 :: v_dual_mov_b32 v9, v1             // 0000000031FC: CA100101 08080101
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_4)// 000000003204: BF870213
	v_readfirstlane_b32 s6, v12                                // 000000003208: 7E0C050C
	v_readfirstlane_b32 s7, v13                                // 00000000320C: 7E0E050D
	s_clause 0x3                                               // 000000003210: BF850003
	global_store_b128 v0, v[6:9], s[6:7]                       // 000000003214: EE074006 03000000 00000000
	global_store_b128 v0, v[14:17], s[6:7] offset:16           // 000000003220: EE074006 07000000 00001000
	global_store_b128 v0, v[14:17], s[6:7] offset:32           // 00000000322C: EE074006 07000000 00002000
	global_store_b128 v0, v[14:17], s[6:7] offset:48           // 000000003238: EE074006 07000000 00003000
	s_wait_xcnt 0x0                                            // 000000003244: BFC50000
	s_and_saveexec_b32 s3, s2                                  // 000000003248: BE832002
	s_cbranch_execz 105                                        // 00000000324C: BFA50069 <print+0x13f4>
	v_dual_mov_b32 v5, 0 :: v_dual_mov_b32 v15, s5             // 000000003250: CF208080 00000005 0F000005
	s_mov_b32 s6, exec_lo                                      // 00000000325C: BE86007E
	s_clause 0x1                                               // 000000003260: BF850001
	global_load_b64 v[16:17], v5, s[8:9] offset:32 scope:SCOPE_SYS// 000000003264: EE054008 000C0010 00002005
	global_load_b64 v[6:7], v5, s[8:9] offset:40               // 000000003270: EE054008 00000006 00002805
	s_wait_loadcnt 0x0                                         // 00000000327C: BFC00000
	v_dual_mov_b32 v14, s4 :: v_dual_bitop2_b32 v7, s5, v7 bitop3:0x40// 000000003280: CF212004 00000005 0740070E
	v_and_b32_e32 v6, s4, v6                                   // 00000000328C: 360C0C04
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000003290: BF870091
	v_mul_u64_e32 v[6:7], 24, v[6:7]                           // 000000003294: 540C0C98
	v_add_nc_u64_e32 v[10:11], v[10:11], v[6:7]                // 000000003298: 50140D0A
	global_store_b64 v[10:11], v[16:17], off                   // 00000000329C: EE06C07C 08000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 0000000032A8: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 0000000032B4: BFC10000
	s_wait_xcnt 0x0                                            // 0000000032B8: BFC50000
	global_atomic_cmpswap_b64 v[8:9], v5, v[14:17], s[8:9] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 0000000032BC: EE108008 071C0008 00002005
	s_wait_loadcnt 0x0                                         // 0000000032C8: BFC00000
	v_cmpx_ne_u64_e64 v[8:9], v[16:17]                         // 0000000032CC: D4DD007E 00022108
	s_cbranch_execz 22                                         // 0000000032D4: BFA50016 <print+0x1330>
	s_mov_b32 s7, 0                                            // 0000000032D8: BE870080
	v_dual_mov_b32 v6, s4 :: v_dual_mov_b32 v7, s5             // 0000000032DC: CA100004 06060005
	s_sleep 1                                                  // 0000000032E4: BF830001
	global_store_b64 v[10:11], v[8:9], off                     // 0000000032E8: EE06C07C 04000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 0000000032F4: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000003300: BFC10000
	s_wait_xcnt 0x0                                            // 000000003304: BFC50000
	global_atomic_cmpswap_b64 v[6:7], v5, v[6:9], s[8:9] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000003308: EE108008 031C0006 00002005
	s_wait_loadcnt 0x0                                         // 000000003314: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[6:7], v[8:9]                    // 000000003318: 7CB41106
	v_mov_b64_e32 v[8:9], v[6:7]                               // 00000000331C: 7E103B06
	s_or_b32 s7, vcc_lo, s7                                    // 000000003320: 8C07076A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000003324: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s7                        // 000000003328: 917E077E
	s_cbranch_execnz 65515                                     // 00000000332C: BFA6FFEB <print+0x12dc>
	s_or_b32 exec_lo, exec_lo, s6                              // 000000003330: 8C7E067E
	v_mov_b32_e32 v9, 0                                        // 000000003334: 7E120280
	s_mov_b32 s7, exec_lo                                      // 000000003338: BE87007E
	s_mov_b32 s6, exec_lo                                      // 00000000333C: BE86007E
	v_mbcnt_lo_u32_b32 v5, s7, 0                               // 000000003340: D71F0005 00010007
	global_load_b64 v[6:7], v9, s[8:9] offset:16               // 000000003348: EE054008 00000006 00001009
	s_wait_xcnt 0x0                                            // 000000003354: BFC50000
	v_cmpx_eq_u32_e32 0, v5                                    // 000000003358: 7D940A80
	s_cbranch_execz 11                                         // 00000000335C: BFA5000B <print+0x138c>
	s_bcnt1_i32_b32 s7, s7                                     // 000000003360: BE871807
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000003364: BF870009
	v_mov_b32_e32 v8, s7                                       // 000000003368: 7E100207
	global_wb scope:SCOPE_SYS                                  // 00000000336C: EE0B007C 000C0000 00000000
	s_wait_loadcnt 0x0                                         // 000000003378: BFC00000
	s_wait_storecnt 0x0                                        // 00000000337C: BFC10000
	global_atomic_add_u64 v[6:7], v[8:9], off offset:8 scope:SCOPE_SYS// 000000003380: EE10C07C 040C0000 00000806
	s_wait_xcnt 0x0                                            // 00000000338C: BFC50000
	s_or_b32 exec_lo, exec_lo, s6                              // 000000003390: 8C7E067E
	s_wait_loadcnt 0x0                                         // 000000003394: BFC00000
	global_load_b64 v[8:9], v[6:7], off offset:16              // 000000003398: EE05407C 00000008 00001006
	s_wait_loadcnt 0x0                                         // 0000000033A4: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, 0, v[8:9]                         // 0000000033A8: 7CB41080
	s_cbranch_vccnz 17                                         // 0000000033AC: BFA40011 <print+0x13f4>
	global_load_b32 v6, v[6:7], off offset:24                  // 0000000033B0: EE05007C 00000006 00001806
	s_wait_xcnt 0x0                                            // 0000000033BC: BFC50000
	v_mov_b32_e32 v7, 0                                        // 0000000033C0: 7E0E0280
	s_wait_loadcnt 0x0                                         // 0000000033C4: BFC00000
	v_readfirstlane_b32 s6, v6                                 // 0000000033C8: 7E0C0506
	global_wb scope:SCOPE_SYS                                  // 0000000033CC: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 0000000033D8: BFC10000
	global_store_b64 v[8:9], v[6:7], off scope:SCOPE_SYS       // 0000000033DC: EE06C07C 030C0000 00000008
	s_and_b32 m0, s6, 0xffffff                                 // 0000000033E8: 8B7DFF06 00FFFFFF
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 0000000033F0: BFB60001
	s_wait_xcnt 0x0                                            // 0000000033F4: BFC50000
	s_or_b32 exec_lo, exec_lo, s3                              // 0000000033F8: 8C7E037E
	v_add_nc_u64_e32 v[6:7], v[12:13], v[0:1]                  // 0000000033FC: 500C010C
	s_branch 10                                                // 000000003400: BFA0000A <print+0x142c>
	s_wait_xcnt 0x0                                            // 000000003404: BFC50000
	s_or_b32 exec_lo, exec_lo, s3                              // 000000003408: 8C7E037E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000340C: BF870001
	v_readfirstlane_b32 s3, v1                                 // 000000003410: 7E060501
	s_cmp_eq_u32 s3, 0                                         // 000000003414: BF068003
	s_cbranch_scc1 3                                           // 000000003418: BFA20003 <print+0x1428>
	s_sleep 1                                                  // 00000000341C: BF830001
	s_cbranch_execnz 2                                         // 000000003420: BFA60002 <print+0x142c>
	s_branch 13                                                // 000000003424: BFA0000D <print+0x145c>
	s_branch 12                                                // 000000003428: BFA0000C <print+0x145c>
	v_mov_b32_e32 v1, 1                                        // 00000000342C: 7E020281
	s_and_saveexec_b32 s3, s2                                  // 000000003430: BE832002
	s_cbranch_execz 65523                                      // 000000003434: BFA5FFF3 <print+0x1404>
	global_load_b32 v1, v[2:3], off offset:20 scope:SCOPE_SYS  // 000000003438: EE05007C 000C0001 00001402
	s_wait_loadcnt 0x0                                         // 000000003444: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000003448: EE0AC07C 000C0000 00000000
	v_and_b32_e32 v1, 1, v1                                    // 000000003454: 36020281
	s_branch 65514                                             // 000000003458: BFA0FFEA <print+0x1404>
	global_load_b64 v[8:9], v[6:7], off                        // 00000000345C: EE05407C 00000008 00000006
	s_wait_xcnt 0x0                                            // 000000003468: BFC50000
	s_and_saveexec_b32 s6, s2                                  // 00000000346C: BE862002
	s_cbranch_execz 63                                         // 000000003470: BFA5003F <print+0x1570>
	v_mov_b32_e32 v1, 0                                        // 000000003474: 7E020280
	s_clause 0x2                                               // 000000003478: BF850002
	global_load_b64 v[2:3], v1, s[8:9] offset:40               // 00000000347C: EE054008 00000002 00002801
	global_load_b64 v[14:15], v1, s[8:9] offset:24 scope:SCOPE_SYS// 000000003488: EE054008 000C000E 00001801
	global_load_b64 v[6:7], v1, s[8:9]                         // 000000003494: EE054008 00000006 00000001
	s_wait_loadcnt 0x2                                         // 0000000034A0: BFC00002
	v_readfirstlane_b32 s10, v2                                // 0000000034A4: 7E140502
	v_readfirstlane_b32 s11, v3                                // 0000000034A8: 7E160503
	s_add_nc_u64 s[2:3], s[10:11], 1                           // 0000000034AC: A982810A
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 0000000034B0: BF870499
	s_add_nc_u64 s[4:5], s[2:3], s[4:5]                        // 0000000034B4: A9840402
	s_cmp_eq_u64 s[4:5], 0                                     // 0000000034B8: BF108004
	s_cselect_b32 s3, s3, s5                                   // 0000000034BC: 98030503
	s_cselect_b32 s2, s2, s4                                   // 0000000034C0: 98020402
	v_mov_b32_e32 v13, s3                                      // 0000000034C4: 7E1A0203
	s_and_b64 s[4:5], s[2:3], s[10:11]                         // 0000000034C8: 8B840A02
	v_mov_b32_e32 v12, s2                                      // 0000000034CC: 7E180202
	s_mul_u64 s[4:5], s[4:5], 24                               // 0000000034D0: AA849804
	s_wait_loadcnt 0x0                                         // 0000000034D4: BFC00000
	v_add_nc_u64_e32 v[2:3], s[4:5], v[6:7]                    // 0000000034D8: 50040C04
	global_store_b64 v[2:3], v[14:15], off                     // 0000000034DC: EE06C07C 07000000 00000002
	global_wb scope:SCOPE_SYS                                  // 0000000034E8: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 0000000034F4: BFC10000
	s_wait_xcnt 0x0                                            // 0000000034F8: BFC50000
	global_atomic_cmpswap_b64 v[12:13], v1, v[12:15], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 0000000034FC: EE108008 061C000C 00001801
	s_wait_loadcnt 0x0                                         // 000000003508: BFC00000
	v_cmp_ne_u64_e32 vcc_lo, v[12:13], v[14:15]                // 00000000350C: 7CBA1D0C
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 000000003510: 8B7E6A7E
	s_cbranch_execz 22                                         // 000000003514: BFA50016 <print+0x1570>
	s_mov_b32 s4, 0                                            // 000000003518: BE840080
	v_dual_mov_b32 v10, s2 :: v_dual_mov_b32 v11, s3           // 00000000351C: CA100002 0A0A0003
	s_sleep 1                                                  // 000000003524: BF830001
	global_store_b64 v[2:3], v[12:13], off                     // 000000003528: EE06C07C 06000000 00000002
	global_wb scope:SCOPE_SYS                                  // 000000003534: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000003540: BFC10000
	s_wait_xcnt 0x0                                            // 000000003544: BFC50000
	global_atomic_cmpswap_b64 v[6:7], v1, v[10:13], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000003548: EE108008 051C0006 00001801
	s_wait_loadcnt 0x0                                         // 000000003554: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[6:7], v[12:13]                  // 000000003558: 7CB41906
	v_mov_b64_e32 v[12:13], v[6:7]                             // 00000000355C: 7E183B06
	s_or_b32 s4, vcc_lo, s4                                    // 000000003560: 8C04046A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000003564: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s4                        // 000000003568: 917E047E
	s_cbranch_execnz 65515                                     // 00000000356C: BFA6FFEB <print+0x151c>
	s_or_b32 exec_lo, exec_lo, s6                              // 000000003570: 8C7E067E
	v_readfirstlane_b32 s2, v36                                // 000000003574: 7E040524
	v_mov_b64_e32 v[2:3], 0                                    // 000000003578: 7E043A80
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000357C: BF870002
	v_cmp_eq_u32_e64 s2, s2, v36                               // 000000003580: D44A0002 00024802
	s_and_saveexec_b32 s3, s2                                  // 000000003588: BE832002
	s_cbranch_execz 79                                         // 00000000358C: BFA5004F <print+0x16cc>
	v_mov_b32_e32 v1, 0                                        // 000000003590: 7E020280
	s_mov_b32 s4, exec_lo                                      // 000000003594: BE84007E
	global_load_b64 v[12:13], v1, s[8:9] offset:24 scope:SCOPE_SYS// 000000003598: EE054008 000C000C 00001801
	s_wait_loadcnt 0x0                                         // 0000000035A4: BFC00000
	global_inv scope:SCOPE_SYS                                 // 0000000035A8: EE0AC07C 000C0000 00000000
	s_clause 0x1                                               // 0000000035B4: BF850001
	global_load_b64 v[2:3], v1, s[8:9] offset:40               // 0000000035B8: EE054008 00000002 00002801
	global_load_b64 v[6:7], v1, s[8:9]                         // 0000000035C4: EE054008 00000006 00000001
	s_wait_loadcnt 0x1                                         // 0000000035D0: BFC00001
	v_and_b32_e32 v2, v2, v12                                  // 0000000035D4: 36041902
	v_and_b32_e32 v3, v3, v13                                  // 0000000035D8: 36061B03
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 0000000035DC: BF8700A1
	v_mul_u64_e32 v[2:3], 24, v[2:3]                           // 0000000035E0: 54040498
	s_wait_loadcnt 0x0                                         // 0000000035E4: BFC00000
	v_add_nc_u64_e32 v[2:3], v[6:7], v[2:3]                    // 0000000035E8: 50040506
	global_load_b64 v[10:11], v[2:3], off scope:SCOPE_SYS      // 0000000035EC: EE05407C 000C000A 00000002
	s_wait_xcnt 0x0                                            // 0000000035F8: BFC50000
	s_wait_loadcnt 0x0                                         // 0000000035FC: BFC00000
	global_atomic_cmpswap_b64 v[2:3], v1, v[10:13], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000003600: EE108008 051C0002 00001801
	s_wait_loadcnt 0x0                                         // 00000000360C: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000003610: EE0AC07C 000C0000 00000000
	s_wait_xcnt 0x0                                            // 00000000361C: BFC50000
	v_cmpx_ne_u64_e64 v[2:3], v[12:13]                         // 000000003620: D4DD007E 00021902
	s_cbranch_execz 38                                         // 000000003628: BFA50026 <print+0x16c4>
	s_mov_b32 s5, 0                                            // 00000000362C: BE850080
	s_sleep 1                                                  // 000000003630: BF830001
	s_clause 0x1                                               // 000000003634: BF850001
	global_load_b64 v[6:7], v1, s[8:9] offset:40               // 000000003638: EE054008 00000006 00002801
	global_load_b64 v[10:11], v1, s[8:9]                       // 000000003644: EE054008 0000000A 00000001
	v_mov_b64_e32 v[12:13], v[2:3]                             // 000000003650: 7E183B02
	s_wait_loadcnt 0x1                                         // 000000003654: BFC00001
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000003658: BF870111
	v_and_b32_e32 v2, v6, v12                                  // 00000000365C: 36041906
	v_and_b32_e32 v5, v7, v13                                  // 000000003660: 360A1B07
	s_wait_loadcnt 0x0                                         // 000000003664: BFC00000
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000003668: BF870092
	v_mad_nc_u64_u32 v[2:3], v2, 24, v[10:11]                  // 00000000366C: D6FA0002 04293102
	v_mad_u32 v3, v5, 24, v3                                   // 000000003674: D6350003 040D3105
	global_load_b64 v[10:11], v[2:3], off scope:SCOPE_SYS      // 00000000367C: EE05407C 000C000A 00000002
	s_wait_xcnt 0x0                                            // 000000003688: BFC50000
	s_wait_loadcnt 0x0                                         // 00000000368C: BFC00000
	global_atomic_cmpswap_b64 v[2:3], v1, v[10:13], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000003690: EE108008 051C0002 00001801
	s_wait_loadcnt 0x0                                         // 00000000369C: BFC00000
	global_inv scope:SCOPE_SYS                                 // 0000000036A0: EE0AC07C 000C0000 00000000
	v_cmp_eq_u64_e32 vcc_lo, v[2:3], v[12:13]                  // 0000000036AC: 7CB41902
	s_or_b32 s5, vcc_lo, s5                                    // 0000000036B0: 8C05056A
	s_wait_xcnt 0x0                                            // 0000000036B4: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s5                        // 0000000036B8: 917E057E
	s_cbranch_execnz 65500                                     // 0000000036BC: BFA6FFDC <print+0x1630>
	s_or_b32 exec_lo, exec_lo, s5                              // 0000000036C0: 8C7E057E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000036C4: BF870009
	s_or_b32 exec_lo, exec_lo, s4                              // 0000000036C8: 8C7E047E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000036CC: BF870009
	s_or_b32 exec_lo, exec_lo, s3                              // 0000000036D0: 8C7E037E
	v_readfirstlane_b32 s4, v2                                 // 0000000036D4: 7E080502
	v_mov_b32_e32 v5, 0                                        // 0000000036D8: 7E0A0280
	v_readfirstlane_b32 s5, v3                                 // 0000000036DC: 7E0A0503
	s_mov_b32 s3, exec_lo                                      // 0000000036E0: BE83007E
	s_wait_loadcnt 0x0                                         // 0000000036E4: BFC00000
	s_clause 0x1                                               // 0000000036E8: BF850001
	global_load_b64 v[6:7], v5, s[8:9] offset:40               // 0000000036EC: EE054008 00000006 00002805
	global_load_b128 v[12:15], v5, s[8:9]                      // 0000000036F8: EE05C008 0000000C 00000005
	s_wait_loadcnt 0x1                                         // 000000003704: BFC00001
	v_and_b32_e32 v6, s4, v6                                   // 000000003708: 360C0C04
	v_and_b32_e32 v7, s5, v7                                   // 00000000370C: 360E0E05
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000003710: BF8700A1
	v_mul_u64_e32 v[2:3], 24, v[6:7]                           // 000000003714: 54040C98
	s_wait_loadcnt 0x0                                         // 000000003718: BFC00000
	v_add_nc_u64_e32 v[2:3], v[12:13], v[2:3]                  // 00000000371C: 5004050C
	s_wait_xcnt 0x0                                            // 000000003720: BFC50000
	s_and_saveexec_b32 s6, s2                                  // 000000003724: BE862002
	s_cbranch_execz 8                                          // 000000003728: BFA50008 <print+0x174c>
	v_mov_b64_e32 v[18:19], lit64(0x100000002)                 // 00000000372C: 7E243AFE 00000002 00000001
	v_dual_mov_b32 v16, s3 :: v_dual_mov_b32 v17, v5           // 000000003738: CA100003 10100105
	global_store_b128 v[2:3], v[16:19], off offset:8           // 000000003740: EE07407C 08000000 00000802
	s_wait_xcnt 0x0                                            // 00000000374C: BFC50000
	s_or_b32 exec_lo, exec_lo, s6                              // 000000003750: 8C7E067E
	v_lshlrev_b64_e32 v[6:7], 12, v[6:7]                       // 000000003754: 3E0C0C8C
	s_mov_b32 s12, 0                                           // 000000003758: BE8C0080
	v_and_or_b32 v8, 0xffffff1f, v8, 32                        // 00000000375C: D6570008 028210FF FFFFFF1F
	s_mov_b32 s14, s12                                         // 000000003768: BE8E000C
	s_mov_b32 s15, s12                                         // 00000000376C: BE8F000C
	s_mov_b32 s13, s12                                         // 000000003770: BE8D000C
	v_mov_b64_e32 v[18:19], s[14:15]                           // 000000003774: 7E243A0E
	v_add_nc_u64_e32 v[14:15], v[14:15], v[6:7]                // 000000003778: 501C0D0E
	v_mov_b64_e32 v[16:17], s[12:13]                           // 00000000377C: 7E203A0C
	v_dual_mov_b32 v10, v4 :: v_dual_mov_b32 v11, v5           // 000000003780: CA100104 0A0A0105
	v_mov_b32_e32 v1, v5                                       // 000000003788: 7E020305
	s_delay_alu instid0(VALU_DEP_4)                            // 00000000378C: BF870004
	v_readfirstlane_b32 s6, v14                                // 000000003790: 7E0C050E
	v_readfirstlane_b32 s7, v15                                // 000000003794: 7E0E050F
	s_clause 0x3                                               // 000000003798: BF850003
	global_store_b128 v0, v[8:11], s[6:7]                      // 00000000379C: EE074006 04000000 00000000
	global_store_b128 v0, v[16:19], s[6:7] offset:16           // 0000000037A8: EE074006 08000000 00001000
	global_store_b128 v0, v[16:19], s[6:7] offset:32           // 0000000037B4: EE074006 08000000 00002000
	global_store_b128 v0, v[16:19], s[6:7] offset:48           // 0000000037C0: EE074006 08000000 00003000
	s_wait_xcnt 0x0                                            // 0000000037CC: BFC50000
	s_and_saveexec_b32 s3, s2                                  // 0000000037D0: BE832002
	s_cbranch_execz 104                                        // 0000000037D4: BFA50068 <print+0x1978>
	v_dual_mov_b32 v16, 0 :: v_dual_mov_b32 v19, s5            // 0000000037D8: CA100080 10120005
	s_mov_b32 s6, exec_lo                                      // 0000000037E0: BE86007E
	s_clause 0x1                                               // 0000000037E4: BF850001
	global_load_b64 v[20:21], v16, s[8:9] offset:32 scope:SCOPE_SYS// 0000000037E8: EE054008 000C0014 00002010
	global_load_b64 v[6:7], v16, s[8:9] offset:40              // 0000000037F4: EE054008 00000006 00002810
	s_wait_loadcnt 0x0                                         // 000000003800: BFC00000
	v_dual_mov_b32 v18, s4 :: v_dual_bitop2_b32 v7, s5, v7 bitop3:0x40// 000000003804: CF212004 00000005 07400712
	v_and_b32_e32 v6, s4, v6                                   // 000000003810: 360C0C04
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000003814: BF870091
	v_mul_u64_e32 v[6:7], 24, v[6:7]                           // 000000003818: 540C0C98
	v_add_nc_u64_e32 v[10:11], v[12:13], v[6:7]                // 00000000381C: 50140D0C
	global_store_b64 v[10:11], v[20:21], off                   // 000000003820: EE06C07C 0A000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 00000000382C: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000003838: BFC10000
	s_wait_xcnt 0x0                                            // 00000000383C: BFC50000
	global_atomic_cmpswap_b64 v[8:9], v16, v[18:21], s[8:9] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000003840: EE108008 091C0008 00002010
	s_wait_loadcnt 0x0                                         // 00000000384C: BFC00000
	v_cmpx_ne_u64_e64 v[8:9], v[20:21]                         // 000000003850: D4DD007E 00022908
	s_cbranch_execz 22                                         // 000000003858: BFA50016 <print+0x18b4>
	s_mov_b32 s7, 0                                            // 00000000385C: BE870080
	v_dual_mov_b32 v6, s4 :: v_dual_mov_b32 v7, s5             // 000000003860: CA100004 06060005
	s_sleep 1                                                  // 000000003868: BF830001
	global_store_b64 v[10:11], v[8:9], off                     // 00000000386C: EE06C07C 04000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 000000003878: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000003884: BFC10000
	s_wait_xcnt 0x0                                            // 000000003888: BFC50000
	global_atomic_cmpswap_b64 v[6:7], v16, v[6:9], s[8:9] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000388C: EE108008 031C0006 00002010
	s_wait_loadcnt 0x0                                         // 000000003898: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[6:7], v[8:9]                    // 00000000389C: 7CB41106
	v_mov_b64_e32 v[8:9], v[6:7]                               // 0000000038A0: 7E103B06
	s_or_b32 s7, vcc_lo, s7                                    // 0000000038A4: 8C07076A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000038A8: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s7                        // 0000000038AC: 917E077E
	s_cbranch_execnz 65515                                     // 0000000038B0: BFA6FFEB <print+0x1860>
	s_or_b32 exec_lo, exec_lo, s6                              // 0000000038B4: 8C7E067E
	v_mov_b32_e32 v9, 0                                        // 0000000038B8: 7E120280
	s_mov_b32 s7, exec_lo                                      // 0000000038BC: BE87007E
	s_mov_b32 s6, exec_lo                                      // 0000000038C0: BE86007E
	v_mbcnt_lo_u32_b32 v8, s7, 0                               // 0000000038C4: D71F0008 00010007
	global_load_b64 v[6:7], v9, s[8:9] offset:16               // 0000000038CC: EE054008 00000006 00001009
	s_wait_xcnt 0x0                                            // 0000000038D8: BFC50000
	v_cmpx_eq_u32_e32 0, v8                                    // 0000000038DC: 7D941080
	s_cbranch_execz 11                                         // 0000000038E0: BFA5000B <print+0x1910>
	s_bcnt1_i32_b32 s7, s7                                     // 0000000038E4: BE871807
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000038E8: BF870009
	v_mov_b32_e32 v8, s7                                       // 0000000038EC: 7E100207
	global_wb scope:SCOPE_SYS                                  // 0000000038F0: EE0B007C 000C0000 00000000
	s_wait_loadcnt 0x0                                         // 0000000038FC: BFC00000
	s_wait_storecnt 0x0                                        // 000000003900: BFC10000
	global_atomic_add_u64 v[6:7], v[8:9], off offset:8 scope:SCOPE_SYS// 000000003904: EE10C07C 040C0000 00000806
	s_wait_xcnt 0x0                                            // 000000003910: BFC50000
	s_or_b32 exec_lo, exec_lo, s6                              // 000000003914: 8C7E067E
	s_wait_loadcnt 0x0                                         // 000000003918: BFC00000
	global_load_b64 v[8:9], v[6:7], off offset:16              // 00000000391C: EE05407C 00000008 00001006
	s_wait_loadcnt 0x0                                         // 000000003928: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, 0, v[8:9]                         // 00000000392C: 7CB41080
	s_cbranch_vccnz 17                                         // 000000003930: BFA40011 <print+0x1978>
	global_load_b32 v6, v[6:7], off offset:24                  // 000000003934: EE05007C 00000006 00001806
	s_wait_xcnt 0x0                                            // 000000003940: BFC50000
	v_mov_b32_e32 v7, 0                                        // 000000003944: 7E0E0280
	s_wait_loadcnt 0x0                                         // 000000003948: BFC00000
	v_readfirstlane_b32 s6, v6                                 // 00000000394C: 7E0C0506
	global_wb scope:SCOPE_SYS                                  // 000000003950: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000395C: BFC10000
	global_store_b64 v[8:9], v[6:7], off scope:SCOPE_SYS       // 000000003960: EE06C07C 030C0000 00000008
	s_and_b32 m0, s6, 0xffffff                                 // 00000000396C: 8B7DFF06 00FFFFFF
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000003974: BFB60001
	s_wait_xcnt 0x0                                            // 000000003978: BFC50000
	s_or_b32 exec_lo, exec_lo, s3                              // 00000000397C: 8C7E037E
	v_add_nc_u64_e32 v[6:7], v[14:15], v[0:1]                  // 000000003980: 500C010E
	s_branch 10                                                // 000000003984: BFA0000A <print+0x19b0>
	s_wait_xcnt 0x0                                            // 000000003988: BFC50000
	s_or_b32 exec_lo, exec_lo, s3                              // 00000000398C: 8C7E037E
	s_delay_alu instid0(VALU_DEP_1)                            // 000000003990: BF870001
	v_readfirstlane_b32 s3, v1                                 // 000000003994: 7E060501
	s_cmp_eq_u32 s3, 0                                         // 000000003998: BF068003
	s_cbranch_scc1 3                                           // 00000000399C: BFA20003 <print+0x19ac>
	s_sleep 1                                                  // 0000000039A0: BF830001
	s_cbranch_execnz 2                                         // 0000000039A4: BFA60002 <print+0x19b0>
	s_branch 13                                                // 0000000039A8: BFA0000D <print+0x19e0>
	s_branch 12                                                // 0000000039AC: BFA0000C <print+0x19e0>
	v_mov_b32_e32 v1, 1                                        // 0000000039B0: 7E020281
	s_and_saveexec_b32 s3, s2                                  // 0000000039B4: BE832002
	s_cbranch_execz 65523                                      // 0000000039B8: BFA5FFF3 <print+0x1988>
	global_load_b32 v1, v[2:3], off offset:20 scope:SCOPE_SYS  // 0000000039BC: EE05007C 000C0001 00001402
	s_wait_loadcnt 0x0                                         // 0000000039C8: BFC00000
	global_inv scope:SCOPE_SYS                                 // 0000000039CC: EE0AC07C 000C0000 00000000
	v_and_b32_e32 v1, 1, v1                                    // 0000000039D8: 36020281
	s_branch 65514                                             // 0000000039DC: BFA0FFEA <print+0x1988>
	global_load_b64 v[6:7], v[6:7], off                        // 0000000039E0: EE05407C 00000006 00000006
	s_wait_xcnt 0x0                                            // 0000000039EC: BFC50000
	s_and_saveexec_b32 s6, s2                                  // 0000000039F0: BE862002
	s_cbranch_execz 63                                         // 0000000039F4: BFA5003F <print+0x1af4>
	v_mov_b32_e32 v1, 0                                        // 0000000039F8: 7E020280
	s_clause 0x2                                               // 0000000039FC: BF850002
	global_load_b64 v[2:3], v1, s[8:9] offset:40               // 000000003A00: EE054008 00000002 00002801
	global_load_b64 v[12:13], v1, s[8:9] offset:24 scope:SCOPE_SYS// 000000003A0C: EE054008 000C000C 00001801
	global_load_b64 v[8:9], v1, s[8:9]                         // 000000003A18: EE054008 00000008 00000001
	s_wait_loadcnt 0x2                                         // 000000003A24: BFC00002
	v_readfirstlane_b32 s10, v2                                // 000000003A28: 7E140502
	v_readfirstlane_b32 s11, v3                                // 000000003A2C: 7E160503
	s_add_nc_u64 s[2:3], s[10:11], 1                           // 000000003A30: A982810A
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 000000003A34: BF870499
	s_add_nc_u64 s[4:5], s[2:3], s[4:5]                        // 000000003A38: A9840402
	s_cmp_eq_u64 s[4:5], 0                                     // 000000003A3C: BF108004
	s_cselect_b32 s3, s3, s5                                   // 000000003A40: 98030503
	s_cselect_b32 s2, s2, s4                                   // 000000003A44: 98020402
	v_mov_b32_e32 v11, s3                                      // 000000003A48: 7E160203
	s_and_b64 s[4:5], s[2:3], s[10:11]                         // 000000003A4C: 8B840A02
	v_mov_b32_e32 v10, s2                                      // 000000003A50: 7E140202
	s_mul_u64 s[4:5], s[4:5], 24                               // 000000003A54: AA849804
	s_wait_loadcnt 0x0                                         // 000000003A58: BFC00000
	v_add_nc_u64_e32 v[2:3], s[4:5], v[8:9]                    // 000000003A5C: 50041004
	global_store_b64 v[2:3], v[12:13], off                     // 000000003A60: EE06C07C 06000000 00000002
	global_wb scope:SCOPE_SYS                                  // 000000003A6C: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000003A78: BFC10000
	s_wait_xcnt 0x0                                            // 000000003A7C: BFC50000
	global_atomic_cmpswap_b64 v[10:11], v1, v[10:13], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000003A80: EE108008 051C000A 00001801
	s_wait_loadcnt 0x0                                         // 000000003A8C: BFC00000
	v_cmp_ne_u64_e32 vcc_lo, v[10:11], v[12:13]                // 000000003A90: 7CBA190A
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 000000003A94: 8B7E6A7E
	s_cbranch_execz 22                                         // 000000003A98: BFA50016 <print+0x1af4>
	s_mov_b32 s4, 0                                            // 000000003A9C: BE840080
	v_dual_mov_b32 v8, s2 :: v_dual_mov_b32 v9, s3             // 000000003AA0: CA100002 08080003
	s_sleep 1                                                  // 000000003AA8: BF830001
	global_store_b64 v[2:3], v[10:11], off                     // 000000003AAC: EE06C07C 05000000 00000002
	global_wb scope:SCOPE_SYS                                  // 000000003AB8: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000003AC4: BFC10000
	s_wait_xcnt 0x0                                            // 000000003AC8: BFC50000
	global_atomic_cmpswap_b64 v[8:9], v1, v[8:11], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000003ACC: EE108008 041C0008 00001801
	s_wait_loadcnt 0x0                                         // 000000003AD8: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[8:9], v[10:11]                  // 000000003ADC: 7CB41508
	v_mov_b64_e32 v[10:11], v[8:9]                             // 000000003AE0: 7E143B08
	s_or_b32 s4, vcc_lo, s4                                    // 000000003AE4: 8C04046A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000003AE8: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s4                        // 000000003AEC: 917E047E
	s_cbranch_execnz 65515                                     // 000000003AF0: BFA6FFEB <print+0x1aa0>
	s_or_b32 exec_lo, exec_lo, s6                              // 000000003AF4: 8C7E067E
	s_load_b128 s[4:7], s[0:1], 0x8                            // 000000003AF8: F4004100 F8000008
	s_mov_b64 s[2:3], 0                                        // 000000003B00: BE820180
	s_wait_kmcnt 0x0                                           // 000000003B04: BFC70000
	s_cmp_eq_u64 s[4:5], 0                                     // 000000003B08: BF108004
	s_cbranch_scc1 13                                          // 000000003B0C: BFA2000D <print+0x1b44>
	v_mov_b32_e32 v1, 0                                        // 000000003B10: 7E020280
	s_add_nc_u64 s[0:1], s[4:5], -1                            // 000000003B14: A980C104
	global_load_u8 v2, v1, s[0:1] offset:1                     // 000000003B18: EE040000 00000002 00000101
	s_wait_xcnt 0x0                                            // 000000003B24: BFC50000
	s_add_nc_u64 s[0:1], s[0:1], 1                             // 000000003B28: A9808100
	s_wait_loadcnt 0x0                                         // 000000003B2C: BFC00000
	v_cmp_ne_u32_e32 vcc_lo, 0, v2                             // 000000003B30: 7C9A0480
	s_cbranch_vccnz 65528                                      // 000000003B34: BFA4FFF8 <print+0x1b18>
	s_sub_nc_u64 s[0:1], s[0:1], s[4:5]                        // 000000003B38: AA000400
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000003B3C: BF870009
	s_add_nc_u64 s[2:3], s[0:1], 1                             // 000000003B40: A9828100
	s_cmp_lg_u64 s[4:5], 0                                     // 000000003B44: BF118004
	s_cbranch_scc0 626                                         // 000000003B48: BFA10272 <print+0x2514>
	v_mov_b64_e32 v[14:15], lit64(0x100000002)                 // 000000003B4C: 7E1C3AFE 00000002 00000001
	s_wait_loadcnt 0x0                                         // 000000003B58: BFC00000
	v_dual_mov_b32 v13, 0 :: v_dual_bitop2_b32 v2, 2, v6 bitop3:0x40// 000000003B5C: CF212080 00000082 0240060D
	v_dual_mov_b32 v9, v7 :: v_dual_bitop2_b32 v8, -3, v6 bitop3:0x40// 000000003B68: CF212107 000000C3 08400609
	s_branch 5                                                 // 000000003B74: BFA00005 <print+0x1b8c>
	s_or_b32 exec_lo, exec_lo, s14                             // 000000003B78: 8C7E0E7E
	s_sub_nc_u64 s[2:3], s[2:3], s[10:11]                      // 000000003B7C: AA020A02
	s_add_nc_u64 s[4:5], s[4:5], s[10:11]                      // 000000003B80: A9840A04
	s_cmp_lg_u64 s[2:3], 0                                     // 000000003B84: BF118002
	s_cbranch_scc0 609                                         // 000000003B88: BFA10261 <print+0x2510>
	v_min_u64 v[10:11], s[2:3], 56                             // 000000003B8C: D718000A 00017002
	v_cmp_gt_u64_e64 s0, s[2:3], 7                             // 000000003B94: D45C0000 00010E02
	s_and_b32 vcc_lo, exec_lo, s0                              // 000000003B9C: 8B6A007E
	v_readfirstlane_b32 s10, v10                               // 000000003BA0: 7E14050A
	v_readfirstlane_b32 s11, v11                               // 000000003BA4: 7E16050B
	s_cbranch_vccnz 26                                         // 000000003BA8: BFA4001A <print+0x1c14>
	v_mov_b64_e32 v[10:11], 0                                  // 000000003BAC: 7E143A80
	s_cmp_eq_u64 s[2:3], 0                                     // 000000003BB0: BF108002
	s_cbranch_scc1 19                                          // 000000003BB4: BFA20013 <print+0x1c04>
	s_lshl_b32 s14, s10, 3                                     // 000000003BB8: 840E830A
	s_mov_b64 s[0:1], 0                                        // 000000003BBC: BE800180
	s_mov_b64 s[12:13], s[4:5]                                 // 000000003BC0: BE8C0104
	global_load_u8 v1, v13, s[12:13]                           // 000000003BC4: EE04000C 00000001 0000000D
	s_wait_xcnt 0x0                                            // 000000003BD0: BFC50000
	s_add_nc_u64 s[12:13], s[12:13], 1                         // 000000003BD4: A98C810C
	s_wait_loadcnt 0x0                                         // 000000003BD8: BFC00000
	v_and_b32_e32 v12, 0xffff, v1                              // 000000003BDC: 361802FF 0000FFFF
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 000000003BE4: BF8704A1
	v_lshlrev_b64_e32 v[16:17], s0, v[12:13]                   // 000000003BE8: 3E201800
	s_add_nc_u64 s[0:1], s[0:1], 8                             // 000000003BEC: A9808800
	s_cmp_lg_u32 s14, s0                                       // 000000003BF0: BF07000E
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000003BF4: BF870111
	v_or_b32_e32 v10, v16, v10                                 // 000000003BF8: 38141510
	v_or_b32_e32 v11, v17, v11                                 // 000000003BFC: 38161711
	s_cbranch_scc1 65520                                       // 000000003C00: BFA2FFF0 <print+0x1bc4>
	s_mov_b64 s[12:13], s[4:5]                                 // 000000003C04: BE8C0104
	s_mov_b32 s16, 0                                           // 000000003C08: BE900080
	s_cbranch_execz 3                                          // 000000003C0C: BFA50003 <print+0x1c1c>
	s_branch 6                                                 // 000000003C10: BFA00006 <print+0x1c2c>
	s_add_nc_u64 s[12:13], s[4:5], 8                           // 000000003C14: A98C8804
	s_mov_b32 s16, 0                                           // 000000003C18: BE900080
	global_load_b64 v[10:11], v13, s[4:5]                      // 000000003C1C: EE054004 0000000A 0000000D
	s_add_co_i32 s16, s10, -8                                  // 000000003C28: 8110C80A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000003C2C: BF870009
	s_cmp_gt_u32 s16, 7                                        // 000000003C30: BF088710
	s_cbranch_scc1 26                                          // 000000003C34: BFA2001A <print+0x1ca0>
	v_mov_b64_e32 v[16:17], 0                                  // 000000003C38: 7E203A80
	s_cmp_eq_u32 s16, 0                                        // 000000003C3C: BF068010
	s_cbranch_scc1 19                                          // 000000003C40: BFA20013 <print+0x1c90>
	s_mov_b64 s[0:1], 0                                        // 000000003C44: BE800180
	s_mov_b64 s[14:15], 0                                      // 000000003C48: BE8E0180
	s_wait_xcnt 0x0                                            // 000000003C4C: BFC50000
	s_add_nc_u64 s[18:19], s[12:13], s[14:15]                  // 000000003C50: A9920E0C
	s_add_nc_u64 s[14:15], s[14:15], 1                         // 000000003C54: A98E810E
	global_load_u8 v1, v13, s[18:19]                           // 000000003C58: EE040012 00000001 0000000D
	s_cmp_lg_u32 s16, s14                                      // 000000003C64: BF070E10
	s_wait_loadcnt 0x0                                         // 000000003C68: BFC00000
	v_and_b32_e32 v12, 0xffff, v1                              // 000000003C6C: 361802FF 0000FFFF
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000003C74: BF8700A1
	v_lshlrev_b64_e32 v[18:19], s0, v[12:13]                   // 000000003C78: 3E241800
	s_add_nc_u64 s[0:1], s[0:1], 8                             // 000000003C7C: A9808800
	v_or_b32_e32 v16, v18, v16                                 // 000000003C80: 38202112
	s_delay_alu instid0(VALU_DEP_2)                            // 000000003C84: BF870002
	v_or_b32_e32 v17, v19, v17                                 // 000000003C88: 38222313
	s_cbranch_scc1 65519                                       // 000000003C8C: BFA2FFEF <print+0x1c4c>
	s_mov_b64 s[0:1], s[12:13]                                 // 000000003C90: BE80010C
	s_mov_b32 s17, 0                                           // 000000003C94: BE910080
	s_cbranch_execz 3                                          // 000000003C98: BFA50003 <print+0x1ca8>
	s_branch 6                                                 // 000000003C9C: BFA00006 <print+0x1cb8>
	s_add_nc_u64 s[0:1], s[12:13], 8                           // 000000003CA0: A980880C
	s_mov_b32 s17, 0                                           // 000000003CA4: BE910080
	global_load_b64 v[16:17], v13, s[12:13]                    // 000000003CA8: EE05400C 00000010 0000000D
	s_add_co_i32 s17, s16, -8                                  // 000000003CB4: 8111C810
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000003CB8: BF870009
	s_cmp_gt_u32 s17, 7                                        // 000000003CBC: BF088711
	s_cbranch_scc1 28                                          // 000000003CC0: BFA2001C <print+0x1d34>
	v_mov_b64_e32 v[18:19], 0                                  // 000000003CC4: 7E243A80
	s_cmp_eq_u32 s17, 0                                        // 000000003CC8: BF068011
	s_cbranch_scc1 20                                          // 000000003CCC: BFA20014 <print+0x1d20>
	s_wait_xcnt 0x0                                            // 000000003CD0: BFC50000
	s_mov_b64 s[12:13], 0                                      // 000000003CD4: BE8C0180
	s_mov_b64 s[14:15], 0                                      // 000000003CD8: BE8E0180
	s_wait_xcnt 0x0                                            // 000000003CDC: BFC50000
	s_add_nc_u64 s[18:19], s[0:1], s[14:15]                    // 000000003CE0: A9920E00
	s_add_nc_u64 s[14:15], s[14:15], 1                         // 000000003CE4: A98E810E
	global_load_u8 v1, v13, s[18:19]                           // 000000003CE8: EE040012 00000001 0000000D
	s_cmp_lg_u32 s17, s14                                      // 000000003CF4: BF070E11
	s_wait_loadcnt 0x0                                         // 000000003CF8: BFC00000
	v_and_b32_e32 v12, 0xffff, v1                              // 000000003CFC: 361802FF 0000FFFF
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000003D04: BF8700A1
	v_lshlrev_b64_e32 v[20:21], s12, v[12:13]                  // 000000003D08: 3E28180C
	s_add_nc_u64 s[12:13], s[12:13], 8                         // 000000003D0C: A98C880C
	v_or_b32_e32 v18, v20, v18                                 // 000000003D10: 38242514
	s_delay_alu instid0(VALU_DEP_2)                            // 000000003D14: BF870002
	v_or_b32_e32 v19, v21, v19                                 // 000000003D18: 38262715
	s_cbranch_scc1 65519                                       // 000000003D1C: BFA2FFEF <print+0x1cdc>
	s_wait_xcnt 0x0                                            // 000000003D20: BFC50000
	s_mov_b64 s[12:13], s[0:1]                                 // 000000003D24: BE8C0100
	s_mov_b32 s16, 0                                           // 000000003D28: BE900080
	s_cbranch_execz 4                                          // 000000003D2C: BFA50004 <print+0x1d40>
	s_branch 7                                                 // 000000003D30: BFA00007 <print+0x1d50>
	s_wait_xcnt 0x0                                            // 000000003D34: BFC50000
	s_add_nc_u64 s[12:13], s[0:1], 8                           // 000000003D38: A98C8800
	s_mov_b32 s16, 0                                           // 000000003D3C: BE900080
	global_load_b64 v[18:19], v13, s[0:1]                      // 000000003D40: EE054000 00000012 0000000D
	s_add_co_i32 s16, s17, -8                                  // 000000003D4C: 8110C811
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000003D50: BF870009
	s_cmp_gt_u32 s16, 7                                        // 000000003D54: BF088710
	s_cbranch_scc1 28                                          // 000000003D58: BFA2001C <print+0x1dcc>
	v_mov_b64_e32 v[20:21], 0                                  // 000000003D5C: 7E283A80
	s_cmp_eq_u32 s16, 0                                        // 000000003D60: BF068010
	s_cbranch_scc1 20                                          // 000000003D64: BFA20014 <print+0x1db8>
	s_wait_xcnt 0x0                                            // 000000003D68: BFC50000
	s_mov_b64 s[0:1], 0                                        // 000000003D6C: BE800180
	s_mov_b64 s[14:15], 0                                      // 000000003D70: BE8E0180
	s_wait_xcnt 0x0                                            // 000000003D74: BFC50000
	s_add_nc_u64 s[18:19], s[12:13], s[14:15]                  // 000000003D78: A9920E0C
	s_add_nc_u64 s[14:15], s[14:15], 1                         // 000000003D7C: A98E810E
	global_load_u8 v1, v13, s[18:19]                           // 000000003D80: EE040012 00000001 0000000D
	s_cmp_lg_u32 s16, s14                                      // 000000003D8C: BF070E10
	s_wait_loadcnt 0x0                                         // 000000003D90: BFC00000
	v_and_b32_e32 v12, 0xffff, v1                              // 000000003D94: 361802FF 0000FFFF
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000003D9C: BF8700A1
	v_lshlrev_b64_e32 v[22:23], s0, v[12:13]                   // 000000003DA0: 3E2C1800
	s_add_nc_u64 s[0:1], s[0:1], 8                             // 000000003DA4: A9808800
	v_or_b32_e32 v20, v22, v20                                 // 000000003DA8: 38282916
	s_delay_alu instid0(VALU_DEP_2)                            // 000000003DAC: BF870002
	v_or_b32_e32 v21, v23, v21                                 // 000000003DB0: 382A2B17
	s_cbranch_scc1 65519                                       // 000000003DB4: BFA2FFEF <print+0x1d74>
	s_wait_xcnt 0x0                                            // 000000003DB8: BFC50000
	s_mov_b64 s[0:1], s[12:13]                                 // 000000003DBC: BE80010C
	s_mov_b32 s17, 0                                           // 000000003DC0: BE910080
	s_cbranch_execz 4                                          // 000000003DC4: BFA50004 <print+0x1dd8>
	s_branch 7                                                 // 000000003DC8: BFA00007 <print+0x1de8>
	s_wait_xcnt 0x0                                            // 000000003DCC: BFC50000
	s_add_nc_u64 s[0:1], s[12:13], 8                           // 000000003DD0: A980880C
	s_mov_b32 s17, 0                                           // 000000003DD4: BE910080
	global_load_b64 v[20:21], v13, s[12:13]                    // 000000003DD8: EE05400C 00000014 0000000D
	s_add_co_i32 s17, s16, -8                                  // 000000003DE4: 8111C810
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000003DE8: BF870009
	s_cmp_gt_u32 s17, 7                                        // 000000003DEC: BF088711
	s_cbranch_scc1 28                                          // 000000003DF0: BFA2001C <print+0x1e64>
	v_mov_b64_e32 v[22:23], 0                                  // 000000003DF4: 7E2C3A80
	s_cmp_eq_u32 s17, 0                                        // 000000003DF8: BF068011
	s_cbranch_scc1 20                                          // 000000003DFC: BFA20014 <print+0x1e50>
	s_wait_xcnt 0x0                                            // 000000003E00: BFC50000
	s_mov_b64 s[12:13], 0                                      // 000000003E04: BE8C0180
	s_mov_b64 s[14:15], 0                                      // 000000003E08: BE8E0180
	s_wait_xcnt 0x0                                            // 000000003E0C: BFC50000
	s_add_nc_u64 s[18:19], s[0:1], s[14:15]                    // 000000003E10: A9920E00
	s_add_nc_u64 s[14:15], s[14:15], 1                         // 000000003E14: A98E810E
	global_load_u8 v1, v13, s[18:19]                           // 000000003E18: EE040012 00000001 0000000D
	s_cmp_lg_u32 s17, s14                                      // 000000003E24: BF070E11
	s_wait_loadcnt 0x0                                         // 000000003E28: BFC00000
	v_and_b32_e32 v12, 0xffff, v1                              // 000000003E2C: 361802FF 0000FFFF
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000003E34: BF8700A1
	v_lshlrev_b64_e32 v[24:25], s12, v[12:13]                  // 000000003E38: 3E30180C
	s_add_nc_u64 s[12:13], s[12:13], 8                         // 000000003E3C: A98C880C
	v_or_b32_e32 v22, v24, v22                                 // 000000003E40: 382C2D18
	s_delay_alu instid0(VALU_DEP_2)                            // 000000003E44: BF870002
	v_or_b32_e32 v23, v25, v23                                 // 000000003E48: 382E2F19
	s_cbranch_scc1 65519                                       // 000000003E4C: BFA2FFEF <print+0x1e0c>
	s_wait_xcnt 0x0                                            // 000000003E50: BFC50000
	s_mov_b64 s[12:13], s[0:1]                                 // 000000003E54: BE8C0100
	s_mov_b32 s16, 0                                           // 000000003E58: BE900080
	s_cbranch_execz 4                                          // 000000003E5C: BFA50004 <print+0x1e70>
	s_branch 7                                                 // 000000003E60: BFA00007 <print+0x1e80>
	s_wait_xcnt 0x0                                            // 000000003E64: BFC50000
	s_add_nc_u64 s[12:13], s[0:1], 8                           // 000000003E68: A98C8800
	s_mov_b32 s16, 0                                           // 000000003E6C: BE900080
	global_load_b64 v[22:23], v13, s[0:1]                      // 000000003E70: EE054000 00000016 0000000D
	s_add_co_i32 s16, s17, -8                                  // 000000003E7C: 8110C811
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000003E80: BF870009
	s_cmp_gt_u32 s16, 7                                        // 000000003E84: BF088710
	s_cbranch_scc1 28                                          // 000000003E88: BFA2001C <print+0x1efc>
	v_mov_b64_e32 v[24:25], 0                                  // 000000003E8C: 7E303A80
	s_cmp_eq_u32 s16, 0                                        // 000000003E90: BF068010
	s_cbranch_scc1 20                                          // 000000003E94: BFA20014 <print+0x1ee8>
	s_wait_xcnt 0x0                                            // 000000003E98: BFC50000
	s_mov_b64 s[0:1], 0                                        // 000000003E9C: BE800180
	s_mov_b64 s[14:15], 0                                      // 000000003EA0: BE8E0180
	s_wait_xcnt 0x0                                            // 000000003EA4: BFC50000
	s_add_nc_u64 s[18:19], s[12:13], s[14:15]                  // 000000003EA8: A9920E0C
	s_add_nc_u64 s[14:15], s[14:15], 1                         // 000000003EAC: A98E810E
	global_load_u8 v1, v13, s[18:19]                           // 000000003EB0: EE040012 00000001 0000000D
	s_cmp_lg_u32 s16, s14                                      // 000000003EBC: BF070E10
	s_wait_loadcnt 0x0                                         // 000000003EC0: BFC00000
	v_and_b32_e32 v12, 0xffff, v1                              // 000000003EC4: 361802FF 0000FFFF
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000003ECC: BF8700A1
	v_lshlrev_b64_e32 v[26:27], s0, v[12:13]                   // 000000003ED0: 3E341800
	s_add_nc_u64 s[0:1], s[0:1], 8                             // 000000003ED4: A9808800
	v_or_b32_e32 v24, v26, v24                                 // 000000003ED8: 3830311A
	s_delay_alu instid0(VALU_DEP_2)                            // 000000003EDC: BF870002
	v_or_b32_e32 v25, v27, v25                                 // 000000003EE0: 3832331B
	s_cbranch_scc1 65519                                       // 000000003EE4: BFA2FFEF <print+0x1ea4>
	s_wait_xcnt 0x0                                            // 000000003EE8: BFC50000
	s_mov_b64 s[0:1], s[12:13]                                 // 000000003EEC: BE80010C
	s_mov_b32 s17, 0                                           // 000000003EF0: BE910080
	s_cbranch_execz 4                                          // 000000003EF4: BFA50004 <print+0x1f08>
	s_branch 7                                                 // 000000003EF8: BFA00007 <print+0x1f18>
	s_wait_xcnt 0x0                                            // 000000003EFC: BFC50000
	s_add_nc_u64 s[0:1], s[12:13], 8                           // 000000003F00: A980880C
	s_mov_b32 s17, 0                                           // 000000003F04: BE910080
	global_load_b64 v[24:25], v13, s[12:13]                    // 000000003F08: EE05400C 00000018 0000000D
	s_add_co_i32 s17, s16, -8                                  // 000000003F14: 8111C810
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000003F18: BF870009
	s_cmp_gt_u32 s17, 7                                        // 000000003F1C: BF088711
	s_cbranch_scc1 26                                          // 000000003F20: BFA2001A <print+0x1f8c>
	v_mov_b64_e32 v[26:27], 0                                  // 000000003F24: 7E343A80
	s_cmp_eq_u32 s17, 0                                        // 000000003F28: BF068011
	s_cbranch_scc1 20                                          // 000000003F2C: BFA20014 <print+0x1f80>
	s_wait_xcnt 0x0                                            // 000000003F30: BFC50000
	s_mov_b64 s[12:13], 0                                      // 000000003F34: BE8C0180
	s_mov_b64 s[14:15], s[0:1]                                 // 000000003F38: BE8E0100
	global_load_u8 v1, v13, s[14:15]                           // 000000003F3C: EE04000E 00000001 0000000D
	s_add_co_i32 s17, s17, -1                                  // 000000003F48: 8111C111
	s_wait_xcnt 0x0                                            // 000000003F4C: BFC50000
	s_add_nc_u64 s[14:15], s[14:15], 1                         // 000000003F50: A98E810E
	s_cmp_lg_u32 s17, 0                                        // 000000003F54: BF078011
	s_wait_loadcnt 0x0                                         // 000000003F58: BFC00000
	v_and_b32_e32 v12, 0xffff, v1                              // 000000003F5C: 361802FF 0000FFFF
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000003F64: BF8700A1
	v_lshlrev_b64_e32 v[28:29], s12, v[12:13]                  // 000000003F68: 3E38180C
	s_add_nc_u64 s[12:13], s[12:13], 8                         // 000000003F6C: A98C880C
	v_or_b32_e32 v26, v28, v26                                 // 000000003F70: 3834351C
	s_delay_alu instid0(VALU_DEP_2)                            // 000000003F74: BF870002
	v_or_b32_e32 v27, v29, v27                                 // 000000003F78: 3836371D
	s_cbranch_scc1 65519                                       // 000000003F7C: BFA2FFEF <print+0x1f3c>
	s_wait_xcnt 0x0                                            // 000000003F80: BFC50000
	s_cbranch_execz 2                                          // 000000003F84: BFA50002 <print+0x1f90>
	s_branch 4                                                 // 000000003F88: BFA00004 <print+0x1f9c>
	s_wait_xcnt 0x0                                            // 000000003F8C: BFC50000
	global_load_b64 v[26:27], v13, s[0:1]                      // 000000003F90: EE054000 0000001A 0000000D
	s_wait_xcnt 0x0                                            // 000000003F9C: BFC50000
	v_readfirstlane_b32 s0, v36                                // 000000003FA0: 7E000524
	v_mov_b64_e32 v[32:33], 0                                  // 000000003FA4: 7E403A80
	s_delay_alu instid0(VALU_DEP_2)                            // 000000003FA8: BF870002
	v_cmp_eq_u32_e64 s0, s0, v36                               // 000000003FAC: D44A0000 00024800
	s_and_saveexec_b32 s1, s0                                  // 000000003FB4: BE812000
	s_cbranch_execz 78                                         // 000000003FB8: BFA5004E <print+0x20f4>
	global_load_b64 v[30:31], v13, s[8:9] offset:24 scope:SCOPE_SYS// 000000003FBC: EE054008 000C001E 0000180D
	s_wait_loadcnt 0x0                                         // 000000003FC8: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000003FCC: EE0AC07C 000C0000 00000000
	s_clause 0x1                                               // 000000003FD8: BF850001
	global_load_b64 v[28:29], v13, s[8:9] offset:40            // 000000003FDC: EE054008 0000001C 0000280D
	global_load_b64 v[32:33], v13, s[8:9]                      // 000000003FE8: EE054008 00000020 0000000D
	s_mov_b32 s12, exec_lo                                     // 000000003FF4: BE8C007E
	s_wait_loadcnt 0x1                                         // 000000003FF8: BFC00001
	v_and_b32_e32 v28, v28, v30                                // 000000003FFC: 36383D1C
	v_and_b32_e32 v29, v29, v31                                // 000000004000: 363A3F1D
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000004004: BF8700A1
	v_mul_u64_e32 v[28:29], 24, v[28:29]                       // 000000004008: 54383898
	s_wait_loadcnt 0x0                                         // 00000000400C: BFC00000
	v_add_nc_u64_e32 v[28:29], v[32:33], v[28:29]              // 000000004010: 50383920
	global_load_b64 v[28:29], v[28:29], off scope:SCOPE_SYS    // 000000004014: EE05407C 000C001C 0000001C
	s_wait_xcnt 0x0                                            // 000000004020: BFC50000
	s_wait_loadcnt 0x0                                         // 000000004024: BFC00000
	global_atomic_cmpswap_b64 v[32:33], v13, v[28:31], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000004028: EE108008 0E1C0020 0000180D
	s_wait_loadcnt 0x0                                         // 000000004034: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000004038: EE0AC07C 000C0000 00000000
	s_wait_xcnt 0x0                                            // 000000004044: BFC50000
	v_cmpx_ne_u64_e64 v[32:33], v[30:31]                       // 000000004048: D4DD007E 00023D20
	s_cbranch_execz 38                                         // 000000004050: BFA50026 <print+0x20ec>
	s_mov_b32 s13, 0                                           // 000000004054: BE8D0080
	s_sleep 1                                                  // 000000004058: BF830001
	s_clause 0x1                                               // 00000000405C: BF850001
	global_load_b64 v[28:29], v13, s[8:9] offset:40            // 000000004060: EE054008 0000001C 0000280D
	global_load_b64 v[34:35], v13, s[8:9]                      // 00000000406C: EE054008 00000022 0000000D
	v_mov_b64_e32 v[30:31], v[32:33]                           // 000000004078: 7E3C3B20
	s_wait_loadcnt 0x1                                         // 00000000407C: BFC00001
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000004080: BF8700A1
	v_and_b32_e32 v1, v28, v30                                 // 000000004084: 36023D1C
	s_wait_loadcnt 0x0                                         // 000000004088: BFC00000
	v_mad_nc_u64_u32 v[32:33], v1, 24, v[34:35]                // 00000000408C: D6FA0020 04893101
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000004094: BF870093
	v_and_b32_e32 v1, v29, v31                                 // 000000004098: 36023F1D
	v_mad_u32 v33, v1, 24, v33                                 // 00000000409C: D6350021 04853101
	global_load_b64 v[28:29], v[32:33], off scope:SCOPE_SYS    // 0000000040A4: EE05407C 000C001C 00000020
	s_wait_xcnt 0x0                                            // 0000000040B0: BFC50000
	s_wait_loadcnt 0x0                                         // 0000000040B4: BFC00000
	global_atomic_cmpswap_b64 v[32:33], v13, v[28:31], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 0000000040B8: EE108008 0E1C0020 0000180D
	s_wait_loadcnt 0x0                                         // 0000000040C4: BFC00000
	global_inv scope:SCOPE_SYS                                 // 0000000040C8: EE0AC07C 000C0000 00000000
	v_cmp_eq_u64_e32 vcc_lo, v[32:33], v[30:31]                // 0000000040D4: 7CB43D20
	s_or_b32 s13, vcc_lo, s13                                  // 0000000040D8: 8C0D0D6A
	s_wait_xcnt 0x0                                            // 0000000040DC: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s13                       // 0000000040E0: 917E0D7E
	s_cbranch_execnz 65500                                     // 0000000040E4: BFA6FFDC <print+0x2058>
	s_or_b32 exec_lo, exec_lo, s13                             // 0000000040E8: 8C7E0D7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000040EC: BF870009
	s_or_b32 exec_lo, exec_lo, s12                             // 0000000040F0: 8C7E0C7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000040F4: BF870009
	s_or_b32 exec_lo, exec_lo, s1                              // 0000000040F8: 8C7E017E
	s_clause 0x1                                               // 0000000040FC: BF850001
	global_load_b64 v[34:35], v13, s[8:9] offset:40            // 000000004100: EE054008 00000022 0000280D
	global_load_b128 v[28:31], v13, s[8:9]                     // 00000000410C: EE05C008 0000001C 0000000D
	v_readfirstlane_b32 s12, v32                               // 000000004118: 7E180520
	v_readfirstlane_b32 s13, v33                               // 00000000411C: 7E1A0521
	s_mov_b32 s1, exec_lo                                      // 000000004120: BE81007E
	s_wait_loadcnt 0x1                                         // 000000004124: BFC00001
	v_and_b32_e32 v34, s12, v34                                // 000000004128: 3644440C
	v_and_b32_e32 v35, s13, v35                                // 00000000412C: 3646460D
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000004130: BF8700A1
	v_mul_u64_e32 v[32:33], 24, v[34:35]                       // 000000004134: 54404498
	s_wait_loadcnt 0x0                                         // 000000004138: BFC00000
	v_add_nc_u64_e32 v[32:33], v[28:29], v[32:33]              // 00000000413C: 5040411C
	s_wait_xcnt 0x0                                            // 000000004140: BFC50000
	s_and_saveexec_b32 s14, s0                                 // 000000004144: BE8E2000
	s_cbranch_execz 4                                          // 000000004148: BFA50004 <print+0x215c>
	v_mov_b32_e32 v12, s1                                      // 00000000414C: 7E180201
	global_store_b128 v[32:33], v[12:15], off offset:8         // 000000004150: EE07407C 06000000 00000820
	s_wait_xcnt 0x0                                            // 00000000415C: BFC50000
	s_or_b32 exec_lo, exec_lo, s14                             // 000000004160: 8C7E0E7E
	v_cmp_lt_u64_e64 vcc_lo, s[2:3], 57                        // 000000004164: D459006A 00017202
	v_lshlrev_b64_e32 v[34:35], 12, v[34:35]                   // 00000000416C: 3E44448C
	v_and_b32_e32 v3, 0xffffff1f, v8                           // 000000004170: 360610FF FFFFFF1F
	s_lshl_b32 s1, s10, 2                                      // 000000004178: 8401820A
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(VALU_DEP_3)// 00000000417C: BF8701A9
	s_add_co_i32 s1, s1, 28                                    // 000000004180: 81019C01
	v_cndmask_b32_e32 v1, 0, v2, vcc_lo                        // 000000004184: 02020480
	v_add_nc_u64_e32 v[30:31], v[30:31], v[34:35]              // 000000004188: 503C451E
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000418C: BF870112
	v_or_b32_e32 v1, v3, v1                                    // 000000004190: 38020303
	v_readfirstlane_b32 s14, v30                               // 000000004194: 7E1C051E
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_3)// 000000004198: BF870193
	v_readfirstlane_b32 s15, v31                               // 00000000419C: 7E1E051F
	v_and_or_b32 v8, 0x1e0, s1, v1                             // 0000000041A0: D6570008 040402FF 000001E0
	s_clause 0x3                                               // 0000000041AC: BF850003
	global_store_b128 v0, v[8:11], s[14:15]                    // 0000000041B0: EE07400E 04000000 00000000
	global_store_b128 v0, v[16:19], s[14:15] offset:16         // 0000000041BC: EE07400E 08000000 00001000
	global_store_b128 v0, v[20:23], s[14:15] offset:32         // 0000000041C8: EE07400E 0A000000 00002000
	global_store_b128 v0, v[24:27], s[14:15] offset:48         // 0000000041D4: EE07400E 0C000000 00003000
	s_wait_xcnt 0x0                                            // 0000000041E0: BFC50000
	s_and_saveexec_b32 s1, s0                                  // 0000000041E4: BE812000
	s_cbranch_execz 103                                        // 0000000041E8: BFA50067 <print+0x2388>
	s_clause 0x1                                               // 0000000041EC: BF850001
	global_load_b64 v[20:21], v13, s[8:9] offset:32 scope:SCOPE_SYS// 0000000041F0: EE054008 000C0014 0000200D
	global_load_b64 v[8:9], v13, s[8:9] offset:40              // 0000000041FC: EE054008 00000008 0000280D
	s_mov_b32 s14, exec_lo                                     // 000000004208: BE8E007E
	v_dual_mov_b32 v18, s12 :: v_dual_mov_b32 v19, s13         // 00000000420C: CA10000C 1212000D
	s_wait_loadcnt 0x0                                         // 000000004214: BFC00000
	v_and_b32_e32 v9, s13, v9                                  // 000000004218: 3612120D
	v_and_b32_e32 v8, s12, v8                                  // 00000000421C: 3610100C
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000004220: BF870091
	v_mul_u64_e32 v[8:9], 24, v[8:9]                           // 000000004224: 54101098
	v_add_nc_u64_e32 v[16:17], v[28:29], v[8:9]                // 000000004228: 5020111C
	global_store_b64 v[16:17], v[20:21], off                   // 00000000422C: EE06C07C 0A000000 00000010
	global_wb scope:SCOPE_SYS                                  // 000000004238: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000004244: BFC10000
	s_wait_xcnt 0x0                                            // 000000004248: BFC50000
	global_atomic_cmpswap_b64 v[10:11], v13, v[18:21], s[8:9] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000424C: EE108008 091C000A 0000200D
	s_wait_loadcnt 0x0                                         // 000000004258: BFC00000
	s_wait_xcnt 0x0                                            // 00000000425C: BFC50000
	v_cmpx_ne_u64_e64 v[10:11], v[20:21]                       // 000000004260: D4DD007E 0002290A
	s_cbranch_execz 23                                         // 000000004268: BFA50017 <print+0x22c8>
	s_mov_b32 s15, 0                                           // 00000000426C: BE8F0080
	v_dual_mov_b32 v8, s12 :: v_dual_mov_b32 v9, s13           // 000000004270: CA10000C 0808000D
	s_sleep 1                                                  // 000000004278: BF830001
	global_store_b64 v[16:17], v[10:11], off                   // 00000000427C: EE06C07C 05000000 00000010
	global_wb scope:SCOPE_SYS                                  // 000000004288: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000004294: BFC10000
	s_wait_xcnt 0x0                                            // 000000004298: BFC50000
	global_atomic_cmpswap_b64 v[8:9], v13, v[8:11], s[8:9] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000429C: EE108008 041C0008 0000200D
	s_wait_loadcnt 0x0                                         // 0000000042A8: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[8:9], v[10:11]                  // 0000000042AC: 7CB41508
	s_wait_xcnt 0x0                                            // 0000000042B0: BFC50000
	v_mov_b64_e32 v[10:11], v[8:9]                             // 0000000042B4: 7E143B08
	s_or_b32 s15, vcc_lo, s15                                  // 0000000042B8: 8C0F0F6A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000042BC: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s15                       // 0000000042C0: 917E0F7E
	s_cbranch_execnz 65514                                     // 0000000042C4: BFA6FFEA <print+0x2270>
	s_or_b32 exec_lo, exec_lo, s14                             // 0000000042C8: 8C7E0E7E
	global_load_b64 v[8:9], v13, s[8:9] offset:16              // 0000000042CC: EE054008 00000008 0000100D
	s_mov_b32 s15, exec_lo                                     // 0000000042D8: BE8F007E
	s_mov_b32 s14, exec_lo                                     // 0000000042DC: BE8E007E
	v_mbcnt_lo_u32_b32 v1, s15, 0                              // 0000000042E0: D71F0001 0001000F
	s_wait_xcnt 0x0                                            // 0000000042E8: BFC50000
	s_delay_alu instid0(VALU_DEP_1)                            // 0000000042EC: BF870001
	v_cmpx_eq_u32_e32 0, v1                                    // 0000000042F0: 7D940280
	s_cbranch_execz 11                                         // 0000000042F4: BFA5000B <print+0x2324>
	s_bcnt1_i32_b32 s15, s15                                   // 0000000042F8: BE8F180F
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000042FC: BF870009
	v_mov_b32_e32 v12, s15                                     // 000000004300: 7E18020F
	global_wb scope:SCOPE_SYS                                  // 000000004304: EE0B007C 000C0000 00000000
	s_wait_loadcnt 0x0                                         // 000000004310: BFC00000
	s_wait_storecnt 0x0                                        // 000000004314: BFC10000
	global_atomic_add_u64 v[8:9], v[12:13], off offset:8 scope:SCOPE_SYS// 000000004318: EE10C07C 060C0000 00000808
	s_wait_xcnt 0x0                                            // 000000004324: BFC50000
	s_or_b32 exec_lo, exec_lo, s14                             // 000000004328: 8C7E0E7E
	s_wait_loadcnt 0x0                                         // 00000000432C: BFC00000
	global_load_b64 v[10:11], v[8:9], off offset:16            // 000000004330: EE05407C 0000000A 00001008
	s_wait_loadcnt 0x0                                         // 00000000433C: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, 0, v[10:11]                       // 000000004340: 7CB41480
	s_cbranch_vccnz 16                                         // 000000004344: BFA40010 <print+0x2388>
	global_load_b32 v12, v[8:9], off offset:24                 // 000000004348: EE05007C 0000000C 00001808
	s_wait_loadcnt 0x0                                         // 000000004354: BFC00000
	v_readfirstlane_b32 s14, v12                               // 000000004358: 7E1C050C
	global_wb scope:SCOPE_SYS                                  // 00000000435C: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000004368: BFC10000
	s_wait_xcnt 0x0                                            // 00000000436C: BFC50000
	global_store_b64 v[10:11], v[12:13], off scope:SCOPE_SYS   // 000000004370: EE06C07C 060C0000 0000000A
	s_and_b32 m0, s14, 0xffffff                                // 00000000437C: 8B7DFF0E 00FFFFFF
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000004384: BFB60001
	s_wait_xcnt 0x0                                            // 000000004388: BFC50000
	s_or_b32 exec_lo, exec_lo, s1                              // 00000000438C: 8C7E017E
	v_mov_b32_e32 v1, v13                                      // 000000004390: 7E02030D
	s_delay_alu instid0(VALU_DEP_1)                            // 000000004394: BF870001
	v_add_nc_u64_e32 v[8:9], v[30:31], v[0:1]                  // 000000004398: 5010011E
	s_branch 10                                                // 00000000439C: BFA0000A <print+0x23c8>
	s_wait_xcnt 0x0                                            // 0000000043A0: BFC50000
	s_or_b32 exec_lo, exec_lo, s1                              // 0000000043A4: 8C7E017E
	s_delay_alu instid0(VALU_DEP_1)                            // 0000000043A8: BF870001
	v_readfirstlane_b32 s1, v1                                 // 0000000043AC: 7E020501
	s_cmp_eq_u32 s1, 0                                         // 0000000043B0: BF068001
	s_cbranch_scc1 3                                           // 0000000043B4: BFA20003 <print+0x23c4>
	s_sleep 1                                                  // 0000000043B8: BF830001
	s_cbranch_execnz 2                                         // 0000000043BC: BFA60002 <print+0x23c8>
	s_branch 13                                                // 0000000043C0: BFA0000D <print+0x23f8>
	s_branch 12                                                // 0000000043C4: BFA0000C <print+0x23f8>
	v_mov_b32_e32 v1, 1                                        // 0000000043C8: 7E020281
	s_and_saveexec_b32 s1, s0                                  // 0000000043CC: BE812000
	s_cbranch_execz 65523                                      // 0000000043D0: BFA5FFF3 <print+0x23a0>
	global_load_b32 v1, v[32:33], off offset:20 scope:SCOPE_SYS// 0000000043D4: EE05007C 000C0001 00001420
	s_wait_loadcnt 0x0                                         // 0000000043E0: BFC00000
	global_inv scope:SCOPE_SYS                                 // 0000000043E4: EE0AC07C 000C0000 00000000
	v_and_b32_e32 v1, 1, v1                                    // 0000000043F0: 36020281
	s_branch 65514                                             // 0000000043F4: BFA0FFEA <print+0x23a0>
	global_load_b64 v[8:9], v[8:9], off                        // 0000000043F8: EE05407C 00000008 00000008
	s_wait_xcnt 0x0                                            // 000000004404: BFC50000
	s_and_saveexec_b32 s14, s0                                 // 000000004408: BE8E2000
	s_cbranch_execz 64986                                      // 00000000440C: BFA5FDDA <print+0x1b78>
	s_clause 0x2                                               // 000000004410: BF850002
	global_load_b64 v[10:11], v13, s[8:9] offset:40            // 000000004414: EE054008 0000000A 0000280D
	global_load_b64 v[20:21], v13, s[8:9] offset:24 scope:SCOPE_SYS// 000000004420: EE054008 000C0014 0000180D
	global_load_b64 v[16:17], v13, s[8:9]                      // 00000000442C: EE054008 00000010 0000000D
	s_wait_loadcnt 0x2                                         // 000000004438: BFC00002
	v_readfirstlane_b32 s16, v10                               // 00000000443C: 7E20050A
	v_readfirstlane_b32 s17, v11                               // 000000004440: 7E22050B
	s_add_nc_u64 s[0:1], s[16:17], 1                           // 000000004444: A9808110
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 000000004448: BF870499
	s_add_nc_u64 s[12:13], s[0:1], s[12:13]                    // 00000000444C: A98C0C00
	s_cmp_eq_u64 s[12:13], 0                                   // 000000004450: BF10800C
	s_cselect_b32 s1, s1, s13                                  // 000000004454: 98010D01
	s_cselect_b32 s0, s0, s12                                  // 000000004458: 98000C00
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 00000000445C: BF8704A9
	v_dual_mov_b32 v19, s1 :: v_dual_mov_b32 v18, s0           // 000000004460: CA100001 13120000
	s_and_b64 s[12:13], s[0:1], s[16:17]                       // 000000004468: 8B8C1000
	s_mul_u64 s[12:13], s[12:13], 24                           // 00000000446C: AA8C980C
	s_wait_loadcnt 0x0                                         // 000000004470: BFC00000
	v_add_nc_u64_e32 v[10:11], s[12:13], v[16:17]              // 000000004474: 5014200C
	global_store_b64 v[10:11], v[20:21], off                   // 000000004478: EE06C07C 0A000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 000000004484: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000004490: BFC10000
	s_wait_xcnt 0x0                                            // 000000004494: BFC50000
	global_atomic_cmpswap_b64 v[18:19], v13, v[18:21], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000004498: EE108008 091C0012 0000180D
	s_wait_loadcnt 0x0                                         // 0000000044A4: BFC00000
	v_cmp_ne_u64_e32 vcc_lo, v[18:19], v[20:21]                // 0000000044A8: 7CBA2912
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 0000000044AC: 8B7E6A7E
	s_cbranch_execz 64945                                      // 0000000044B0: BFA5FDB1 <print+0x1b78>
	s_mov_b32 s12, 0                                           // 0000000044B4: BE8C0080
	v_dual_mov_b32 v16, s0 :: v_dual_mov_b32 v17, s1           // 0000000044B8: CA100000 10100001
	s_sleep 1                                                  // 0000000044C0: BF830001
	global_store_b64 v[10:11], v[18:19], off                   // 0000000044C4: EE06C07C 09000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 0000000044D0: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 0000000044DC: BFC10000
	s_wait_xcnt 0x0                                            // 0000000044E0: BFC50000
	global_atomic_cmpswap_b64 v[16:17], v13, v[16:19], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 0000000044E4: EE108008 081C0010 0000180D
	s_wait_loadcnt 0x0                                         // 0000000044F0: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[16:17], v[18:19]                // 0000000044F4: 7CB42510
	v_mov_b64_e32 v[18:19], v[16:17]                           // 0000000044F8: 7E243B10
	s_or_b32 s12, vcc_lo, s12                                  // 0000000044FC: 8C0C0C6A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000004500: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s12                       // 000000004504: 917E0C7E
	s_cbranch_execnz 65515                                     // 000000004508: BFA6FFEB <print+0x24b8>
	s_branch 64922                                             // 00000000450C: BFA0FD9A <print+0x1b78>
	s_branch 353                                               // 000000004510: BFA00161 <print+0x2a98>
	s_cbranch_execz 352                                        // 000000004514: BFA50160 <print+0x2a98>
	v_readfirstlane_b32 s0, v36                                // 000000004518: 7E000524
	v_mov_b64_e32 v[2:3], 0                                    // 00000000451C: 7E043A80
	s_delay_alu instid0(VALU_DEP_2)                            // 000000004520: BF870002
	v_cmp_eq_u32_e64 s0, s0, v36                               // 000000004524: D44A0000 00024800
	s_and_saveexec_b32 s1, s0                                  // 00000000452C: BE812000
	s_cbranch_execz 79                                         // 000000004530: BFA5004F <print+0x2670>
	v_mov_b32_e32 v1, 0                                        // 000000004534: 7E020280
	s_mov_b32 s2, exec_lo                                      // 000000004538: BE82007E
	global_load_b64 v[10:11], v1, s[8:9] offset:24 scope:SCOPE_SYS// 00000000453C: EE054008 000C000A 00001801
	s_wait_loadcnt 0x0                                         // 000000004548: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000454C: EE0AC07C 000C0000 00000000
	s_clause 0x1                                               // 000000004558: BF850001
	global_load_b64 v[2:3], v1, s[8:9] offset:40               // 00000000455C: EE054008 00000002 00002801
	global_load_b64 v[8:9], v1, s[8:9]                         // 000000004568: EE054008 00000008 00000001
	s_wait_loadcnt 0x1                                         // 000000004574: BFC00001
	v_and_b32_e32 v2, v2, v10                                  // 000000004578: 36041502
	v_and_b32_e32 v3, v3, v11                                  // 00000000457C: 36061703
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000004580: BF8700A1
	v_mul_u64_e32 v[2:3], 24, v[2:3]                           // 000000004584: 54040498
	s_wait_loadcnt 0x0                                         // 000000004588: BFC00000
	v_add_nc_u64_e32 v[2:3], v[8:9], v[2:3]                    // 00000000458C: 50040508
	global_load_b64 v[8:9], v[2:3], off scope:SCOPE_SYS        // 000000004590: EE05407C 000C0008 00000002
	s_wait_xcnt 0x0                                            // 00000000459C: BFC50000
	s_wait_loadcnt 0x0                                         // 0000000045A0: BFC00000
	global_atomic_cmpswap_b64 v[2:3], v1, v[8:11], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 0000000045A4: EE108008 041C0002 00001801
	s_wait_loadcnt 0x0                                         // 0000000045B0: BFC00000
	global_inv scope:SCOPE_SYS                                 // 0000000045B4: EE0AC07C 000C0000 00000000
	s_wait_xcnt 0x0                                            // 0000000045C0: BFC50000
	v_cmpx_ne_u64_e64 v[2:3], v[10:11]                         // 0000000045C4: D4DD007E 00021502
	s_cbranch_execz 38                                         // 0000000045CC: BFA50026 <print+0x2668>
	s_mov_b32 s3, 0                                            // 0000000045D0: BE830080
	s_sleep 1                                                  // 0000000045D4: BF830001
	s_clause 0x1                                               // 0000000045D8: BF850001
	global_load_b64 v[8:9], v1, s[8:9] offset:40               // 0000000045DC: EE054008 00000008 00002801
	global_load_b64 v[12:13], v1, s[8:9]                       // 0000000045E8: EE054008 0000000C 00000001
	v_mov_b64_e32 v[10:11], v[2:3]                             // 0000000045F4: 7E143B02
	s_wait_loadcnt 0x1                                         // 0000000045F8: BFC00001
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 0000000045FC: BF870111
	v_and_b32_e32 v2, v8, v10                                  // 000000004600: 36041508
	v_and_b32_e32 v8, v9, v11                                  // 000000004604: 36101709
	s_wait_loadcnt 0x0                                         // 000000004608: BFC00000
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000460C: BF870092
	v_mad_nc_u64_u32 v[2:3], v2, 24, v[12:13]                  // 000000004610: D6FA0002 04313102
	v_mad_u32 v3, v8, 24, v3                                   // 000000004618: D6350003 040D3108
	global_load_b64 v[8:9], v[2:3], off scope:SCOPE_SYS        // 000000004620: EE05407C 000C0008 00000002
	s_wait_xcnt 0x0                                            // 00000000462C: BFC50000
	s_wait_loadcnt 0x0                                         // 000000004630: BFC00000
	global_atomic_cmpswap_b64 v[2:3], v1, v[8:11], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000004634: EE108008 041C0002 00001801
	s_wait_loadcnt 0x0                                         // 000000004640: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000004644: EE0AC07C 000C0000 00000000
	v_cmp_eq_u64_e32 vcc_lo, v[2:3], v[10:11]                  // 000000004650: 7CB41502
	s_or_b32 s3, vcc_lo, s3                                    // 000000004654: 8C03036A
	s_wait_xcnt 0x0                                            // 000000004658: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s3                        // 00000000465C: 917E037E
	s_cbranch_execnz 65500                                     // 000000004660: BFA6FFDC <print+0x25d4>
	s_or_b32 exec_lo, exec_lo, s3                              // 000000004664: 8C7E037E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000004668: BF870009
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000466C: 8C7E027E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000004670: BF870009
	s_or_b32 exec_lo, exec_lo, s1                              // 000000004674: 8C7E017E
	v_readfirstlane_b32 s2, v2                                 // 000000004678: 7E040502
	v_mov_b32_e32 v1, 0                                        // 00000000467C: 7E020280
	v_readfirstlane_b32 s3, v3                                 // 000000004680: 7E060503
	s_mov_b32 s1, exec_lo                                      // 000000004684: BE81007E
	s_wait_loadcnt 0x0                                         // 000000004688: BFC00000
	s_clause 0x1                                               // 00000000468C: BF850001
	global_load_b64 v[8:9], v1, s[8:9] offset:40               // 000000004690: EE054008 00000008 00002801
	global_load_b128 v[10:13], v1, s[8:9]                      // 00000000469C: EE05C008 0000000A 00000001
	s_wait_loadcnt 0x1                                         // 0000000046A8: BFC00001
	v_and_b32_e32 v8, s2, v8                                   // 0000000046AC: 36101002
	v_and_b32_e32 v9, s3, v9                                   // 0000000046B0: 36121203
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 0000000046B4: BF8700A1
	v_mul_u64_e32 v[2:3], 24, v[8:9]                           // 0000000046B8: 54041098
	s_wait_loadcnt 0x0                                         // 0000000046BC: BFC00000
	v_add_nc_u64_e32 v[2:3], v[10:11], v[2:3]                  // 0000000046C0: 5004050A
	s_wait_xcnt 0x0                                            // 0000000046C4: BFC50000
	s_and_saveexec_b32 s4, s0                                  // 0000000046C8: BE842000
	s_cbranch_execz 8                                          // 0000000046CC: BFA50008 <print+0x26f0>
	v_mov_b64_e32 v[16:17], lit64(0x100000002)                 // 0000000046D0: 7E203AFE 00000002 00000001
	v_dual_mov_b32 v14, s1 :: v_dual_mov_b32 v15, v1           // 0000000046DC: CA100001 0E0E0101
	global_store_b128 v[2:3], v[14:17], off offset:8           // 0000000046E4: EE07407C 07000000 00000802
	s_wait_xcnt 0x0                                            // 0000000046F0: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 0000000046F4: 8C7E047E
	v_lshlrev_b64_e32 v[8:9], 12, v[8:9]                       // 0000000046F8: 3E10108C
	s_mov_b32 s12, 0                                           // 0000000046FC: BE8C0080
	v_and_or_b32 v6, 0xffffff1f, v6, 32                        // 000000004700: D6570006 02820CFF FFFFFF1F
	s_mov_b32 s14, s12                                         // 00000000470C: BE8E000C
	s_mov_b32 s15, s12                                         // 000000004710: BE8F000C
	s_mov_b32 s13, s12                                         // 000000004714: BE8D000C
	v_mov_b64_e32 v[16:17], s[14:15]                           // 000000004718: 7E203A0E
	v_add_nc_u64_e32 v[12:13], v[12:13], v[8:9]                // 00000000471C: 5018110C
	v_mov_b64_e32 v[14:15], s[12:13]                           // 000000004720: 7E1C3A0C
	v_dual_mov_b32 v8, v1 :: v_dual_mov_b32 v9, v1             // 000000004724: CA100101 08080101
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000472C: BF870213
	v_readfirstlane_b32 s4, v12                                // 000000004730: 7E08050C
	v_readfirstlane_b32 s5, v13                                // 000000004734: 7E0A050D
	s_clause 0x3                                               // 000000004738: BF850003
	global_store_b128 v0, v[6:9], s[4:5]                       // 00000000473C: EE074004 03000000 00000000
	global_store_b128 v0, v[14:17], s[4:5] offset:16           // 000000004748: EE074004 07000000 00001000
	global_store_b128 v0, v[14:17], s[4:5] offset:32           // 000000004754: EE074004 07000000 00002000
	global_store_b128 v0, v[14:17], s[4:5] offset:48           // 000000004760: EE074004 07000000 00003000
	s_wait_xcnt 0x0                                            // 00000000476C: BFC50000
	s_and_saveexec_b32 s1, s0                                  // 000000004770: BE812000
	s_cbranch_execz 104                                        // 000000004774: BFA50068 <print+0x2918>
	v_dual_mov_b32 v14, 0 :: v_dual_mov_b32 v17, s3            // 000000004778: CA100080 0E100003
	s_mov_b32 s4, exec_lo                                      // 000000004780: BE84007E
	s_clause 0x1                                               // 000000004784: BF850001
	global_load_b64 v[18:19], v14, s[8:9] offset:32 scope:SCOPE_SYS// 000000004788: EE054008 000C0012 0000200E
	global_load_b64 v[6:7], v14, s[8:9] offset:40              // 000000004794: EE054008 00000006 0000280E
	s_wait_loadcnt 0x0                                         // 0000000047A0: BFC00000
	v_dual_mov_b32 v16, s2 :: v_dual_bitop2_b32 v7, s3, v7 bitop3:0x40// 0000000047A4: CF212002 00000003 07400710
	v_and_b32_e32 v6, s2, v6                                   // 0000000047B0: 360C0C02
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000047B4: BF870091
	v_mul_u64_e32 v[6:7], 24, v[6:7]                           // 0000000047B8: 540C0C98
	v_add_nc_u64_e32 v[10:11], v[10:11], v[6:7]                // 0000000047BC: 50140D0A
	global_store_b64 v[10:11], v[18:19], off                   // 0000000047C0: EE06C07C 09000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 0000000047CC: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 0000000047D8: BFC10000
	s_wait_xcnt 0x0                                            // 0000000047DC: BFC50000
	global_atomic_cmpswap_b64 v[8:9], v14, v[16:19], s[8:9] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 0000000047E0: EE108008 081C0008 0000200E
	s_wait_loadcnt 0x0                                         // 0000000047EC: BFC00000
	v_cmpx_ne_u64_e64 v[8:9], v[18:19]                         // 0000000047F0: D4DD007E 00022508
	s_cbranch_execz 22                                         // 0000000047F8: BFA50016 <print+0x2854>
	s_mov_b32 s5, 0                                            // 0000000047FC: BE850080
	v_dual_mov_b32 v6, s2 :: v_dual_mov_b32 v7, s3             // 000000004800: CA100002 06060003
	s_sleep 1                                                  // 000000004808: BF830001
	global_store_b64 v[10:11], v[8:9], off                     // 00000000480C: EE06C07C 04000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 000000004818: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000004824: BFC10000
	s_wait_xcnt 0x0                                            // 000000004828: BFC50000
	global_atomic_cmpswap_b64 v[6:7], v14, v[6:9], s[8:9] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000482C: EE108008 031C0006 0000200E
	s_wait_loadcnt 0x0                                         // 000000004838: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[6:7], v[8:9]                    // 00000000483C: 7CB41106
	v_mov_b64_e32 v[8:9], v[6:7]                               // 000000004840: 7E103B06
	s_or_b32 s5, vcc_lo, s5                                    // 000000004844: 8C05056A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000004848: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s5                        // 00000000484C: 917E057E
	s_cbranch_execnz 65515                                     // 000000004850: BFA6FFEB <print+0x2800>
	s_or_b32 exec_lo, exec_lo, s4                              // 000000004854: 8C7E047E
	v_mov_b32_e32 v9, 0                                        // 000000004858: 7E120280
	s_mov_b32 s5, exec_lo                                      // 00000000485C: BE85007E
	s_mov_b32 s4, exec_lo                                      // 000000004860: BE84007E
	v_mbcnt_lo_u32_b32 v8, s5, 0                               // 000000004864: D71F0008 00010005
	global_load_b64 v[6:7], v9, s[8:9] offset:16               // 00000000486C: EE054008 00000006 00001009
	s_wait_xcnt 0x0                                            // 000000004878: BFC50000
	v_cmpx_eq_u32_e32 0, v8                                    // 00000000487C: 7D941080
	s_cbranch_execz 11                                         // 000000004880: BFA5000B <print+0x28b0>
	s_bcnt1_i32_b32 s5, s5                                     // 000000004884: BE851805
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000004888: BF870009
	v_mov_b32_e32 v8, s5                                       // 00000000488C: 7E100205
	global_wb scope:SCOPE_SYS                                  // 000000004890: EE0B007C 000C0000 00000000
	s_wait_loadcnt 0x0                                         // 00000000489C: BFC00000
	s_wait_storecnt 0x0                                        // 0000000048A0: BFC10000
	global_atomic_add_u64 v[6:7], v[8:9], off offset:8 scope:SCOPE_SYS// 0000000048A4: EE10C07C 040C0000 00000806
	s_wait_xcnt 0x0                                            // 0000000048B0: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 0000000048B4: 8C7E047E
	s_wait_loadcnt 0x0                                         // 0000000048B8: BFC00000
	global_load_b64 v[8:9], v[6:7], off offset:16              // 0000000048BC: EE05407C 00000008 00001006
	s_wait_loadcnt 0x0                                         // 0000000048C8: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, 0, v[8:9]                         // 0000000048CC: 7CB41080
	s_cbranch_vccnz 17                                         // 0000000048D0: BFA40011 <print+0x2918>
	global_load_b32 v6, v[6:7], off offset:24                  // 0000000048D4: EE05007C 00000006 00001806
	s_wait_xcnt 0x0                                            // 0000000048E0: BFC50000
	v_mov_b32_e32 v7, 0                                        // 0000000048E4: 7E0E0280
	s_wait_loadcnt 0x0                                         // 0000000048E8: BFC00000
	v_readfirstlane_b32 s4, v6                                 // 0000000048EC: 7E080506
	global_wb scope:SCOPE_SYS                                  // 0000000048F0: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 0000000048FC: BFC10000
	global_store_b64 v[8:9], v[6:7], off scope:SCOPE_SYS       // 000000004900: EE06C07C 030C0000 00000008
	s_and_b32 m0, s4, 0xffffff                                 // 00000000490C: 8B7DFF04 00FFFFFF
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000004914: BFB60001
	s_wait_xcnt 0x0                                            // 000000004918: BFC50000
	s_or_b32 exec_lo, exec_lo, s1                              // 00000000491C: 8C7E017E
	v_add_nc_u64_e32 v[6:7], v[12:13], v[0:1]                  // 000000004920: 500C010C
	s_branch 10                                                // 000000004924: BFA0000A <print+0x2950>
	s_wait_xcnt 0x0                                            // 000000004928: BFC50000
	s_or_b32 exec_lo, exec_lo, s1                              // 00000000492C: 8C7E017E
	s_delay_alu instid0(VALU_DEP_1)                            // 000000004930: BF870001
	v_readfirstlane_b32 s1, v1                                 // 000000004934: 7E020501
	s_cmp_eq_u32 s1, 0                                         // 000000004938: BF068001
	s_cbranch_scc1 3                                           // 00000000493C: BFA20003 <print+0x294c>
	s_sleep 1                                                  // 000000004940: BF830001
	s_cbranch_execnz 2                                         // 000000004944: BFA60002 <print+0x2950>
	s_branch 13                                                // 000000004948: BFA0000D <print+0x2980>
	s_branch 12                                                // 00000000494C: BFA0000C <print+0x2980>
	v_mov_b32_e32 v1, 1                                        // 000000004950: 7E020281
	s_and_saveexec_b32 s1, s0                                  // 000000004954: BE812000
	s_cbranch_execz 65523                                      // 000000004958: BFA5FFF3 <print+0x2928>
	global_load_b32 v1, v[2:3], off offset:20 scope:SCOPE_SYS  // 00000000495C: EE05007C 000C0001 00001402
	s_wait_loadcnt 0x0                                         // 000000004968: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000496C: EE0AC07C 000C0000 00000000
	v_and_b32_e32 v1, 1, v1                                    // 000000004978: 36020281
	s_branch 65514                                             // 00000000497C: BFA0FFEA <print+0x2928>
	global_load_b64 v[8:9], v[6:7], off                        // 000000004980: EE05407C 00000008 00000006
	s_wait_xcnt 0x0                                            // 00000000498C: BFC50000
	s_and_saveexec_b32 s4, s0                                  // 000000004990: BE842000
	s_cbranch_execz 63                                         // 000000004994: BFA5003F <print+0x2a94>
	v_mov_b32_e32 v1, 0                                        // 000000004998: 7E020280
	s_clause 0x2                                               // 00000000499C: BF850002
	global_load_b64 v[2:3], v1, s[8:9] offset:40               // 0000000049A0: EE054008 00000002 00002801
	global_load_b64 v[14:15], v1, s[8:9] offset:24 scope:SCOPE_SYS// 0000000049AC: EE054008 000C000E 00001801
	global_load_b64 v[6:7], v1, s[8:9]                         // 0000000049B8: EE054008 00000006 00000001
	s_wait_loadcnt 0x2                                         // 0000000049C4: BFC00002
	v_readfirstlane_b32 s10, v2                                // 0000000049C8: 7E140502
	v_readfirstlane_b32 s11, v3                                // 0000000049CC: 7E160503
	s_add_nc_u64 s[0:1], s[10:11], 1                           // 0000000049D0: A980810A
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 0000000049D4: BF870499
	s_add_nc_u64 s[2:3], s[0:1], s[2:3]                        // 0000000049D8: A9820200
	s_cmp_eq_u64 s[2:3], 0                                     // 0000000049DC: BF108002
	s_cselect_b32 s1, s1, s3                                   // 0000000049E0: 98010301
	s_cselect_b32 s0, s0, s2                                   // 0000000049E4: 98000200
	v_mov_b32_e32 v13, s1                                      // 0000000049E8: 7E1A0201
	s_and_b64 s[2:3], s[0:1], s[10:11]                         // 0000000049EC: 8B820A00
	v_mov_b32_e32 v12, s0                                      // 0000000049F0: 7E180200
	s_mul_u64 s[2:3], s[2:3], 24                               // 0000000049F4: AA829802
	s_wait_loadcnt 0x0                                         // 0000000049F8: BFC00000
	v_add_nc_u64_e32 v[2:3], s[2:3], v[6:7]                    // 0000000049FC: 50040C02
	global_store_b64 v[2:3], v[14:15], off                     // 000000004A00: EE06C07C 07000000 00000002
	global_wb scope:SCOPE_SYS                                  // 000000004A0C: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000004A18: BFC10000
	s_wait_xcnt 0x0                                            // 000000004A1C: BFC50000
	global_atomic_cmpswap_b64 v[12:13], v1, v[12:15], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000004A20: EE108008 061C000C 00001801
	s_wait_loadcnt 0x0                                         // 000000004A2C: BFC00000
	v_cmp_ne_u64_e32 vcc_lo, v[12:13], v[14:15]                // 000000004A30: 7CBA1D0C
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 000000004A34: 8B7E6A7E
	s_cbranch_execz 22                                         // 000000004A38: BFA50016 <print+0x2a94>
	s_mov_b32 s2, 0                                            // 000000004A3C: BE820080
	v_dual_mov_b32 v10, s0 :: v_dual_mov_b32 v11, s1           // 000000004A40: CA100000 0A0A0001
	s_sleep 1                                                  // 000000004A48: BF830001
	global_store_b64 v[2:3], v[12:13], off                     // 000000004A4C: EE06C07C 06000000 00000002
	global_wb scope:SCOPE_SYS                                  // 000000004A58: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000004A64: BFC10000
	s_wait_xcnt 0x0                                            // 000000004A68: BFC50000
	global_atomic_cmpswap_b64 v[6:7], v1, v[10:13], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000004A6C: EE108008 051C0006 00001801
	s_wait_loadcnt 0x0                                         // 000000004A78: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[6:7], v[12:13]                  // 000000004A7C: 7CB41906
	v_mov_b64_e32 v[12:13], v[6:7]                             // 000000004A80: 7E183B06
	s_or_b32 s2, vcc_lo, s2                                    // 000000004A84: 8C02026A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000004A88: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s2                        // 000000004A8C: 917E027E
	s_cbranch_execnz 65515                                     // 000000004A90: BFA6FFEB <print+0x2a40>
	s_or_b32 exec_lo, exec_lo, s4                              // 000000004A94: 8C7E047E
	v_readfirstlane_b32 s0, v36                                // 000000004A98: 7E000524
	v_mov_b64_e32 v[2:3], 0                                    // 000000004A9C: 7E043A80
	s_delay_alu instid0(VALU_DEP_2)                            // 000000004AA0: BF870002
	v_cmp_eq_u32_e64 s0, s0, v36                               // 000000004AA4: D44A0000 00024800
	s_and_saveexec_b32 s1, s0                                  // 000000004AAC: BE812000
	s_cbranch_execz 79                                         // 000000004AB0: BFA5004F <print+0x2bf0>
	v_mov_b32_e32 v1, 0                                        // 000000004AB4: 7E020280
	s_mov_b32 s2, exec_lo                                      // 000000004AB8: BE82007E
	global_load_b64 v[12:13], v1, s[8:9] offset:24 scope:SCOPE_SYS// 000000004ABC: EE054008 000C000C 00001801
	s_wait_loadcnt 0x0                                         // 000000004AC8: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000004ACC: EE0AC07C 000C0000 00000000
	s_clause 0x1                                               // 000000004AD8: BF850001
	global_load_b64 v[2:3], v1, s[8:9] offset:40               // 000000004ADC: EE054008 00000002 00002801
	global_load_b64 v[6:7], v1, s[8:9]                         // 000000004AE8: EE054008 00000006 00000001
	s_wait_loadcnt 0x1                                         // 000000004AF4: BFC00001
	v_and_b32_e32 v2, v2, v12                                  // 000000004AF8: 36041902
	v_and_b32_e32 v3, v3, v13                                  // 000000004AFC: 36061B03
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000004B00: BF8700A1
	v_mul_u64_e32 v[2:3], 24, v[2:3]                           // 000000004B04: 54040498
	s_wait_loadcnt 0x0                                         // 000000004B08: BFC00000
	v_add_nc_u64_e32 v[2:3], v[6:7], v[2:3]                    // 000000004B0C: 50040506
	global_load_b64 v[10:11], v[2:3], off scope:SCOPE_SYS      // 000000004B10: EE05407C 000C000A 00000002
	s_wait_xcnt 0x0                                            // 000000004B1C: BFC50000
	s_wait_loadcnt 0x0                                         // 000000004B20: BFC00000
	global_atomic_cmpswap_b64 v[2:3], v1, v[10:13], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000004B24: EE108008 051C0002 00001801
	s_wait_loadcnt 0x0                                         // 000000004B30: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000004B34: EE0AC07C 000C0000 00000000
	s_wait_xcnt 0x0                                            // 000000004B40: BFC50000
	v_cmpx_ne_u64_e64 v[2:3], v[12:13]                         // 000000004B44: D4DD007E 00021902
	s_cbranch_execz 38                                         // 000000004B4C: BFA50026 <print+0x2be8>
	s_mov_b32 s3, 0                                            // 000000004B50: BE830080
	s_sleep 1                                                  // 000000004B54: BF830001
	s_clause 0x1                                               // 000000004B58: BF850001
	global_load_b64 v[6:7], v1, s[8:9] offset:40               // 000000004B5C: EE054008 00000006 00002801
	global_load_b64 v[10:11], v1, s[8:9]                       // 000000004B68: EE054008 0000000A 00000001
	v_mov_b64_e32 v[12:13], v[2:3]                             // 000000004B74: 7E183B02
	s_wait_loadcnt 0x1                                         // 000000004B78: BFC00001
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000004B7C: BF870111
	v_and_b32_e32 v2, v6, v12                                  // 000000004B80: 36041906
	v_and_b32_e32 v6, v7, v13                                  // 000000004B84: 360C1B07
	s_wait_loadcnt 0x0                                         // 000000004B88: BFC00000
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000004B8C: BF870092
	v_mad_nc_u64_u32 v[2:3], v2, 24, v[10:11]                  // 000000004B90: D6FA0002 04293102
	v_mad_u32 v3, v6, 24, v3                                   // 000000004B98: D6350003 040D3106
	global_load_b64 v[10:11], v[2:3], off scope:SCOPE_SYS      // 000000004BA0: EE05407C 000C000A 00000002
	s_wait_xcnt 0x0                                            // 000000004BAC: BFC50000
	s_wait_loadcnt 0x0                                         // 000000004BB0: BFC00000
	global_atomic_cmpswap_b64 v[2:3], v1, v[10:13], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000004BB4: EE108008 051C0002 00001801
	s_wait_loadcnt 0x0                                         // 000000004BC0: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000004BC4: EE0AC07C 000C0000 00000000
	v_cmp_eq_u64_e32 vcc_lo, v[2:3], v[12:13]                  // 000000004BD0: 7CB41902
	s_or_b32 s3, vcc_lo, s3                                    // 000000004BD4: 8C03036A
	s_wait_xcnt 0x0                                            // 000000004BD8: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s3                        // 000000004BDC: 917E037E
	s_cbranch_execnz 65500                                     // 000000004BE0: BFA6FFDC <print+0x2b54>
	s_or_b32 exec_lo, exec_lo, s3                              // 000000004BE4: 8C7E037E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000004BE8: BF870009
	s_or_b32 exec_lo, exec_lo, s2                              // 000000004BEC: 8C7E027E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000004BF0: BF870009
	s_or_b32 exec_lo, exec_lo, s1                              // 000000004BF4: 8C7E017E
	v_readfirstlane_b32 s2, v2                                 // 000000004BF8: 7E040502
	v_mov_b32_e32 v1, 0                                        // 000000004BFC: 7E020280
	v_readfirstlane_b32 s3, v3                                 // 000000004C00: 7E060503
	s_mov_b32 s1, exec_lo                                      // 000000004C04: BE81007E
	s_wait_loadcnt 0x0                                         // 000000004C08: BFC00000
	s_clause 0x1                                               // 000000004C0C: BF850001
	global_load_b64 v[6:7], v1, s[8:9] offset:40               // 000000004C10: EE054008 00000006 00002801
	global_load_b128 v[12:15], v1, s[8:9]                      // 000000004C1C: EE05C008 0000000C 00000001
	s_wait_loadcnt 0x1                                         // 000000004C28: BFC00001
	v_and_b32_e32 v6, s2, v6                                   // 000000004C2C: 360C0C02
	v_and_b32_e32 v7, s3, v7                                   // 000000004C30: 360E0E03
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000004C34: BF8700A1
	v_mul_u64_e32 v[2:3], 24, v[6:7]                           // 000000004C38: 54040C98
	s_wait_loadcnt 0x0                                         // 000000004C3C: BFC00000
	v_add_nc_u64_e32 v[2:3], v[12:13], v[2:3]                  // 000000004C40: 5004050C
	s_wait_xcnt 0x0                                            // 000000004C44: BFC50000
	s_and_saveexec_b32 s4, s0                                  // 000000004C48: BE842000
	s_cbranch_execz 8                                          // 000000004C4C: BFA50008 <print+0x2c70>
	v_mov_b64_e32 v[18:19], lit64(0x100000002)                 // 000000004C50: 7E243AFE 00000002 00000001
	v_dual_mov_b32 v16, s1 :: v_dual_mov_b32 v17, v1           // 000000004C5C: CA100001 10100101
	global_store_b128 v[2:3], v[16:19], off offset:8           // 000000004C64: EE07407C 08000000 00000802
	s_wait_xcnt 0x0                                            // 000000004C70: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 000000004C74: 8C7E047E
	v_cvt_f64_i32_e32 v[10:11], v4                             // 000000004C78: 7E140904
	v_lshlrev_b64_e32 v[6:7], 12, v[6:7]                       // 000000004C7C: 3E0C0C8C
	s_mov_b32 s12, 0                                           // 000000004C80: BE8C0080
	v_and_or_b32 v8, 0xffffff1f, v8, 32                        // 000000004C84: D6570008 028210FF FFFFFF1F
	s_mov_b32 s14, s12                                         // 000000004C90: BE8E000C
	s_mov_b32 s15, s12                                         // 000000004C94: BE8F000C
	s_mov_b32 s13, s12                                         // 000000004C98: BE8D000C
	v_mov_b64_e32 v[18:19], s[14:15]                           // 000000004C9C: 7E243A0E
	v_add_nc_u64_e32 v[14:15], v[14:15], v[6:7]                // 000000004CA0: 501C0D0E
	v_mov_b64_e32 v[16:17], s[12:13]                           // 000000004CA4: 7E203A0C
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_3)// 000000004CA8: BF870192
	v_readfirstlane_b32 s4, v14                                // 000000004CAC: 7E08050E
	v_readfirstlane_b32 s5, v15                                // 000000004CB0: 7E0A050F
	v_mul_f64_e32 v[10:11], s[6:7], v[10:11]                   // 000000004CB4: 0C141406
	s_clause 0x3                                               // 000000004CB8: BF850003
	global_store_b128 v0, v[8:11], s[4:5]                      // 000000004CBC: EE074004 04000000 00000000
	global_store_b128 v0, v[16:19], s[4:5] offset:16           // 000000004CC8: EE074004 08000000 00001000
	global_store_b128 v0, v[16:19], s[4:5] offset:32           // 000000004CD4: EE074004 08000000 00002000
	global_store_b128 v0, v[16:19], s[4:5] offset:48           // 000000004CE0: EE074004 08000000 00003000
	s_wait_xcnt 0x0                                            // 000000004CEC: BFC50000
	s_and_saveexec_b32 s1, s0                                  // 000000004CF0: BE812000
	s_cbranch_execz 104                                        // 000000004CF4: BFA50068 <print+0x2e98>
	v_dual_mov_b32 v16, 0 :: v_dual_mov_b32 v19, s3            // 000000004CF8: CA100080 10120003
	s_mov_b32 s4, exec_lo                                      // 000000004D00: BE84007E
	s_clause 0x1                                               // 000000004D04: BF850001
	global_load_b64 v[20:21], v16, s[8:9] offset:32 scope:SCOPE_SYS// 000000004D08: EE054008 000C0014 00002010
	global_load_b64 v[6:7], v16, s[8:9] offset:40              // 000000004D14: EE054008 00000006 00002810
	s_wait_loadcnt 0x0                                         // 000000004D20: BFC00000
	v_dual_mov_b32 v18, s2 :: v_dual_bitop2_b32 v7, s3, v7 bitop3:0x40// 000000004D24: CF212002 00000003 07400712
	v_and_b32_e32 v6, s2, v6                                   // 000000004D30: 360C0C02
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000004D34: BF870091
	v_mul_u64_e32 v[6:7], 24, v[6:7]                           // 000000004D38: 540C0C98
	v_add_nc_u64_e32 v[10:11], v[12:13], v[6:7]                // 000000004D3C: 50140D0C
	global_store_b64 v[10:11], v[20:21], off                   // 000000004D40: EE06C07C 0A000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 000000004D4C: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000004D58: BFC10000
	s_wait_xcnt 0x0                                            // 000000004D5C: BFC50000
	global_atomic_cmpswap_b64 v[8:9], v16, v[18:21], s[8:9] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000004D60: EE108008 091C0008 00002010
	s_wait_loadcnt 0x0                                         // 000000004D6C: BFC00000
	v_cmpx_ne_u64_e64 v[8:9], v[20:21]                         // 000000004D70: D4DD007E 00022908
	s_cbranch_execz 22                                         // 000000004D78: BFA50016 <print+0x2dd4>
	s_mov_b32 s5, 0                                            // 000000004D7C: BE850080
	v_dual_mov_b32 v6, s2 :: v_dual_mov_b32 v7, s3             // 000000004D80: CA100002 06060003
	s_sleep 1                                                  // 000000004D88: BF830001
	global_store_b64 v[10:11], v[8:9], off                     // 000000004D8C: EE06C07C 04000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 000000004D98: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000004DA4: BFC10000
	s_wait_xcnt 0x0                                            // 000000004DA8: BFC50000
	global_atomic_cmpswap_b64 v[6:7], v16, v[6:9], s[8:9] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000004DAC: EE108008 031C0006 00002010
	s_wait_loadcnt 0x0                                         // 000000004DB8: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[6:7], v[8:9]                    // 000000004DBC: 7CB41106
	v_mov_b64_e32 v[8:9], v[6:7]                               // 000000004DC0: 7E103B06
	s_or_b32 s5, vcc_lo, s5                                    // 000000004DC4: 8C05056A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000004DC8: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s5                        // 000000004DCC: 917E057E
	s_cbranch_execnz 65515                                     // 000000004DD0: BFA6FFEB <print+0x2d80>
	s_or_b32 exec_lo, exec_lo, s4                              // 000000004DD4: 8C7E047E
	v_mov_b32_e32 v9, 0                                        // 000000004DD8: 7E120280
	s_mov_b32 s5, exec_lo                                      // 000000004DDC: BE85007E
	s_mov_b32 s4, exec_lo                                      // 000000004DE0: BE84007E
	v_mbcnt_lo_u32_b32 v8, s5, 0                               // 000000004DE4: D71F0008 00010005
	global_load_b64 v[6:7], v9, s[8:9] offset:16               // 000000004DEC: EE054008 00000006 00001009
	s_wait_xcnt 0x0                                            // 000000004DF8: BFC50000
	v_cmpx_eq_u32_e32 0, v8                                    // 000000004DFC: 7D941080
	s_cbranch_execz 11                                         // 000000004E00: BFA5000B <print+0x2e30>
	s_bcnt1_i32_b32 s5, s5                                     // 000000004E04: BE851805
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000004E08: BF870009
	v_mov_b32_e32 v8, s5                                       // 000000004E0C: 7E100205
	global_wb scope:SCOPE_SYS                                  // 000000004E10: EE0B007C 000C0000 00000000
	s_wait_loadcnt 0x0                                         // 000000004E1C: BFC00000
	s_wait_storecnt 0x0                                        // 000000004E20: BFC10000
	global_atomic_add_u64 v[6:7], v[8:9], off offset:8 scope:SCOPE_SYS// 000000004E24: EE10C07C 040C0000 00000806
	s_wait_xcnt 0x0                                            // 000000004E30: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 000000004E34: 8C7E047E
	s_wait_loadcnt 0x0                                         // 000000004E38: BFC00000
	global_load_b64 v[8:9], v[6:7], off offset:16              // 000000004E3C: EE05407C 00000008 00001006
	s_wait_loadcnt 0x0                                         // 000000004E48: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, 0, v[8:9]                         // 000000004E4C: 7CB41080
	s_cbranch_vccnz 17                                         // 000000004E50: BFA40011 <print+0x2e98>
	global_load_b32 v6, v[6:7], off offset:24                  // 000000004E54: EE05007C 00000006 00001806
	s_wait_xcnt 0x0                                            // 000000004E60: BFC50000
	v_mov_b32_e32 v7, 0                                        // 000000004E64: 7E0E0280
	s_wait_loadcnt 0x0                                         // 000000004E68: BFC00000
	v_readfirstlane_b32 s4, v6                                 // 000000004E6C: 7E080506
	global_wb scope:SCOPE_SYS                                  // 000000004E70: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000004E7C: BFC10000
	global_store_b64 v[8:9], v[6:7], off scope:SCOPE_SYS       // 000000004E80: EE06C07C 030C0000 00000008
	s_and_b32 m0, s4, 0xffffff                                 // 000000004E8C: 8B7DFF04 00FFFFFF
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000004E94: BFB60001
	s_wait_xcnt 0x0                                            // 000000004E98: BFC50000
	s_or_b32 exec_lo, exec_lo, s1                              // 000000004E9C: 8C7E017E
	v_add_nc_u64_e32 v[6:7], v[14:15], v[0:1]                  // 000000004EA0: 500C010E
	s_branch 10                                                // 000000004EA4: BFA0000A <print+0x2ed0>
	s_wait_xcnt 0x0                                            // 000000004EA8: BFC50000
	s_or_b32 exec_lo, exec_lo, s1                              // 000000004EAC: 8C7E017E
	s_delay_alu instid0(VALU_DEP_1)                            // 000000004EB0: BF870001
	v_readfirstlane_b32 s1, v1                                 // 000000004EB4: 7E020501
	s_cmp_eq_u32 s1, 0                                         // 000000004EB8: BF068001
	s_cbranch_scc1 3                                           // 000000004EBC: BFA20003 <print+0x2ecc>
	s_sleep 1                                                  // 000000004EC0: BF830001
	s_cbranch_execnz 2                                         // 000000004EC4: BFA60002 <print+0x2ed0>
	s_branch 13                                                // 000000004EC8: BFA0000D <print+0x2f00>
	s_branch 12                                                // 000000004ECC: BFA0000C <print+0x2f00>
	v_mov_b32_e32 v1, 1                                        // 000000004ED0: 7E020281
	s_and_saveexec_b32 s1, s0                                  // 000000004ED4: BE812000
	s_cbranch_execz 65523                                      // 000000004ED8: BFA5FFF3 <print+0x2ea8>
	global_load_b32 v1, v[2:3], off offset:20 scope:SCOPE_SYS  // 000000004EDC: EE05007C 000C0001 00001402
	s_wait_loadcnt 0x0                                         // 000000004EE8: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000004EEC: EE0AC07C 000C0000 00000000
	v_and_b32_e32 v1, 1, v1                                    // 000000004EF8: 36020281
	s_branch 65514                                             // 000000004EFC: BFA0FFEA <print+0x2ea8>
	global_load_b64 v[2:3], v[6:7], off                        // 000000004F00: EE05407C 00000002 00000006
	s_wait_xcnt 0x0                                            // 000000004F0C: BFC50000
	s_and_saveexec_b32 s4, s0                                  // 000000004F10: BE842000
	s_cbranch_execz 63                                         // 000000004F14: BFA5003F <print+0x3014>
	v_mov_b32_e32 v1, 0                                        // 000000004F18: 7E020280
	s_clause 0x2                                               // 000000004F1C: BF850002
	global_load_b64 v[6:7], v1, s[8:9] offset:40               // 000000004F20: EE054008 00000006 00002801
	global_load_b64 v[14:15], v1, s[8:9] offset:24 scope:SCOPE_SYS// 000000004F2C: EE054008 000C000E 00001801
	global_load_b64 v[8:9], v1, s[8:9]                         // 000000004F38: EE054008 00000008 00000001
	s_wait_loadcnt 0x2                                         // 000000004F44: BFC00002
	v_readfirstlane_b32 s10, v6                                // 000000004F48: 7E140506
	v_readfirstlane_b32 s11, v7                                // 000000004F4C: 7E160507
	s_add_nc_u64 s[0:1], s[10:11], 1                           // 000000004F50: A980810A
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 000000004F54: BF870499
	s_add_nc_u64 s[2:3], s[0:1], s[2:3]                        // 000000004F58: A9820200
	s_cmp_eq_u64 s[2:3], 0                                     // 000000004F5C: BF108002
	s_cselect_b32 s1, s1, s3                                   // 000000004F60: 98010301
	s_cselect_b32 s0, s0, s2                                   // 000000004F64: 98000200
	v_mov_b32_e32 v13, s1                                      // 000000004F68: 7E1A0201
	s_and_b64 s[2:3], s[0:1], s[10:11]                         // 000000004F6C: 8B820A00
	v_mov_b32_e32 v12, s0                                      // 000000004F70: 7E180200
	s_mul_u64 s[2:3], s[2:3], 24                               // 000000004F74: AA829802
	s_wait_loadcnt 0x0                                         // 000000004F78: BFC00000
	v_add_nc_u64_e32 v[10:11], s[2:3], v[8:9]                  // 000000004F7C: 50141002
	global_store_b64 v[10:11], v[14:15], off                   // 000000004F80: EE06C07C 07000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 000000004F8C: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000004F98: BFC10000
	s_wait_xcnt 0x0                                            // 000000004F9C: BFC50000
	global_atomic_cmpswap_b64 v[8:9], v1, v[12:15], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000004FA0: EE108008 061C0008 00001801
	s_wait_loadcnt 0x0                                         // 000000004FAC: BFC00000
	v_cmp_ne_u64_e32 vcc_lo, v[8:9], v[14:15]                  // 000000004FB0: 7CBA1D08
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 000000004FB4: 8B7E6A7E
	s_cbranch_execz 22                                         // 000000004FB8: BFA50016 <print+0x3014>
	s_mov_b32 s2, 0                                            // 000000004FBC: BE820080
	v_dual_mov_b32 v6, s0 :: v_dual_mov_b32 v7, s1             // 000000004FC0: CA100000 06060001
	s_sleep 1                                                  // 000000004FC8: BF830001
	global_store_b64 v[10:11], v[8:9], off                     // 000000004FCC: EE06C07C 04000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 000000004FD8: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000004FE4: BFC10000
	s_wait_xcnt 0x0                                            // 000000004FE8: BFC50000
	global_atomic_cmpswap_b64 v[6:7], v1, v[6:9], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000004FEC: EE108008 031C0006 00001801
	s_wait_loadcnt 0x0                                         // 000000004FF8: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[6:7], v[8:9]                    // 000000004FFC: 7CB41106
	v_mov_b64_e32 v[8:9], v[6:7]                               // 000000005000: 7E103B06
	s_or_b32 s2, vcc_lo, s2                                    // 000000005004: 8C02026A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000005008: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s2                        // 00000000500C: 917E027E
	s_cbranch_execnz 65515                                     // 000000005010: BFA6FFEB <print+0x2fc0>
	s_or_b32 exec_lo, exec_lo, s4                              // 000000005014: 8C7E047E
	v_readfirstlane_b32 s0, v36                                // 000000005018: 7E000524
	v_mov_b64_e32 v[10:11], 0                                  // 00000000501C: 7E143A80
	s_delay_alu instid0(VALU_DEP_2)                            // 000000005020: BF870002
	v_cmp_eq_u32_e64 s0, s0, v36                               // 000000005024: D44A0000 00024800
	s_and_saveexec_b32 s1, s0                                  // 00000000502C: BE812000
	s_cbranch_execz 79                                         // 000000005030: BFA5004F <print+0x3170>
	v_mov_b32_e32 v1, 0                                        // 000000005034: 7E020280
	s_mov_b32 s2, exec_lo                                      // 000000005038: BE82007E
	global_load_b64 v[8:9], v1, s[8:9] offset:24 scope:SCOPE_SYS// 00000000503C: EE054008 000C0008 00001801
	s_wait_loadcnt 0x0                                         // 000000005048: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000504C: EE0AC07C 000C0000 00000000
	s_clause 0x1                                               // 000000005058: BF850001
	global_load_b64 v[6:7], v1, s[8:9] offset:40               // 00000000505C: EE054008 00000006 00002801
	global_load_b64 v[10:11], v1, s[8:9]                       // 000000005068: EE054008 0000000A 00000001
	s_wait_loadcnt 0x1                                         // 000000005074: BFC00001
	v_and_b32_e32 v6, v6, v8                                   // 000000005078: 360C1106
	v_and_b32_e32 v7, v7, v9                                   // 00000000507C: 360E1307
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000005080: BF8700A1
	v_mul_u64_e32 v[6:7], 24, v[6:7]                           // 000000005084: 540C0C98
	s_wait_loadcnt 0x0                                         // 000000005088: BFC00000
	v_add_nc_u64_e32 v[6:7], v[10:11], v[6:7]                  // 00000000508C: 500C0D0A
	global_load_b64 v[6:7], v[6:7], off scope:SCOPE_SYS        // 000000005090: EE05407C 000C0006 00000006
	s_wait_xcnt 0x0                                            // 00000000509C: BFC50000
	s_wait_loadcnt 0x0                                         // 0000000050A0: BFC00000
	global_atomic_cmpswap_b64 v[10:11], v1, v[6:9], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 0000000050A4: EE108008 031C000A 00001801
	s_wait_loadcnt 0x0                                         // 0000000050B0: BFC00000
	global_inv scope:SCOPE_SYS                                 // 0000000050B4: EE0AC07C 000C0000 00000000
	s_wait_xcnt 0x0                                            // 0000000050C0: BFC50000
	v_cmpx_ne_u64_e64 v[10:11], v[8:9]                         // 0000000050C4: D4DD007E 0002110A
	s_cbranch_execz 38                                         // 0000000050CC: BFA50026 <print+0x3168>
	s_mov_b32 s3, 0                                            // 0000000050D0: BE830080
	s_sleep 1                                                  // 0000000050D4: BF830001
	s_clause 0x1                                               // 0000000050D8: BF850001
	global_load_b64 v[6:7], v1, s[8:9] offset:40               // 0000000050DC: EE054008 00000006 00002801
	global_load_b64 v[12:13], v1, s[8:9]                       // 0000000050E8: EE054008 0000000C 00000001
	v_mov_b64_e32 v[8:9], v[10:11]                             // 0000000050F4: 7E103B0A
	s_wait_loadcnt 0x1                                         // 0000000050F8: BFC00001
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 0000000050FC: BF8700A1
	v_and_b32_e32 v6, v6, v8                                   // 000000005100: 360C1106
	s_wait_loadcnt 0x0                                         // 000000005104: BFC00000
	v_mad_nc_u64_u32 v[10:11], v6, 24, v[12:13]                // 000000005108: D6FA000A 04313106
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000005110: BF870093
	v_and_b32_e32 v6, v7, v9                                   // 000000005114: 360C1307
	v_mad_u32 v11, v6, 24, v11                                 // 000000005118: D635000B 042D3106
	global_load_b64 v[6:7], v[10:11], off scope:SCOPE_SYS      // 000000005120: EE05407C 000C0006 0000000A
	s_wait_xcnt 0x0                                            // 00000000512C: BFC50000
	s_wait_loadcnt 0x0                                         // 000000005130: BFC00000
	global_atomic_cmpswap_b64 v[10:11], v1, v[6:9], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000005134: EE108008 031C000A 00001801
	s_wait_loadcnt 0x0                                         // 000000005140: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000005144: EE0AC07C 000C0000 00000000
	v_cmp_eq_u64_e32 vcc_lo, v[10:11], v[8:9]                  // 000000005150: 7CB4110A
	s_or_b32 s3, vcc_lo, s3                                    // 000000005154: 8C03036A
	s_wait_xcnt 0x0                                            // 000000005158: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s3                        // 00000000515C: 917E037E
	s_cbranch_execnz 65500                                     // 000000005160: BFA6FFDC <print+0x30d4>
	s_or_b32 exec_lo, exec_lo, s3                              // 000000005164: 8C7E037E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000005168: BF870009
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000516C: 8C7E027E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000005170: BF870009
	s_or_b32 exec_lo, exec_lo, s1                              // 000000005174: 8C7E017E
	v_readfirstlane_b32 s2, v10                                // 000000005178: 7E04050A
	v_mov_b32_e32 v1, 0                                        // 00000000517C: 7E020280
	v_readfirstlane_b32 s3, v11                                // 000000005180: 7E06050B
	s_mov_b32 s1, exec_lo                                      // 000000005184: BE81007E
	s_clause 0x1                                               // 000000005188: BF850001
	global_load_b64 v[12:13], v1, s[8:9] offset:40             // 00000000518C: EE054008 0000000C 00002801
	global_load_b128 v[6:9], v1, s[8:9]                        // 000000005198: EE05C008 00000006 00000001
	s_wait_loadcnt 0x1                                         // 0000000051A4: BFC00001
	v_and_b32_e32 v12, s2, v12                                 // 0000000051A8: 36181802
	v_and_b32_e32 v13, s3, v13                                 // 0000000051AC: 361A1A03
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 0000000051B0: BF8700A1
	v_mul_u64_e32 v[10:11], 24, v[12:13]                       // 0000000051B4: 54141898
	s_wait_loadcnt 0x0                                         // 0000000051B8: BFC00000
	v_add_nc_u64_e32 v[10:11], v[6:7], v[10:11]                // 0000000051BC: 50141506
	s_wait_xcnt 0x0                                            // 0000000051C0: BFC50000
	s_and_saveexec_b32 s4, s0                                  // 0000000051C4: BE842000
	s_cbranch_execz 8                                          // 0000000051C8: BFA50008 <print+0x31ec>
	v_mov_b64_e32 v[16:17], lit64(0x100000002)                 // 0000000051CC: 7E203AFE 00000002 00000001
	v_dual_mov_b32 v14, s1 :: v_dual_mov_b32 v15, v1           // 0000000051D8: CA100001 0E0E0101
	global_store_b128 v[10:11], v[14:17], off offset:8         // 0000000051E0: EE07407C 07000000 0000080A
	s_wait_xcnt 0x0                                            // 0000000051EC: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 0000000051F0: 8C7E047E
	v_lshlrev_b64_e32 v[12:13], 12, v[12:13]                   // 0000000051F4: 3E18188C
	s_mov_b32 s12, 0                                           // 0000000051F8: BE8C0080
	v_and_or_b32 v2, 0xffffff1f, v2, 32                        // 0000000051FC: D6570002 028204FF FFFFFF1F
	s_mov_b32 s14, s12                                         // 000000005208: BE8E000C
	s_mov_b32 s15, s12                                         // 00000000520C: BE8F000C
	s_mov_b32 s13, s12                                         // 000000005210: BE8D000C
	v_mov_b64_e32 v[16:17], s[14:15]                           // 000000005214: 7E203A0E
	v_add_nc_u64_e32 v[12:13], v[8:9], v[12:13]                // 000000005218: 50181908
	v_mov_b64_e32 v[14:15], s[12:13]                           // 00000000521C: 7E1C3A0C
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_3)// 000000005220: BF870192
	v_readfirstlane_b32 s4, v12                                // 000000005224: 7E08050C
	v_readfirstlane_b32 s5, v13                                // 000000005228: 7E0A050D
	s_clause 0x3                                               // 00000000522C: BF850003
	global_store_b128 v0, v[2:5], s[4:5]                       // 000000005230: EE074004 01000000 00000000
	global_store_b128 v0, v[14:17], s[4:5] offset:16           // 00000000523C: EE074004 07000000 00001000
	global_store_b128 v0, v[14:17], s[4:5] offset:32           // 000000005248: EE074004 07000000 00002000
	global_store_b128 v0, v[14:17], s[4:5] offset:48           // 000000005254: EE074004 07000000 00003000
	s_wait_xcnt 0x0                                            // 000000005260: BFC50000
	s_and_saveexec_b32 s1, s0                                  // 000000005264: BE812000
	s_cbranch_execz 104                                        // 000000005268: BFA50068 <print+0x340c>
	v_dual_mov_b32 v14, 0 :: v_dual_mov_b32 v17, s3            // 00000000526C: CA100080 0E100003
	s_mov_b32 s4, exec_lo                                      // 000000005274: BE84007E
	s_clause 0x1                                               // 000000005278: BF850001
	global_load_b64 v[18:19], v14, s[8:9] offset:32 scope:SCOPE_SYS// 00000000527C: EE054008 000C0012 0000200E
	global_load_b64 v[2:3], v14, s[8:9] offset:40              // 000000005288: EE054008 00000002 0000280E
	s_wait_loadcnt 0x0                                         // 000000005294: BFC00000
	v_dual_mov_b32 v16, s2 :: v_dual_bitop2_b32 v3, s3, v3 bitop3:0x40// 000000005298: CF212002 00000003 03400310
	v_and_b32_e32 v2, s2, v2                                   // 0000000052A4: 36040402
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000052A8: BF870091
	v_mul_u64_e32 v[2:3], 24, v[2:3]                           // 0000000052AC: 54040498
	v_add_nc_u64_e32 v[2:3], v[6:7], v[2:3]                    // 0000000052B0: 50040506
	global_store_b64 v[2:3], v[18:19], off                     // 0000000052B4: EE06C07C 09000000 00000002
	global_wb scope:SCOPE_SYS                                  // 0000000052C0: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 0000000052CC: BFC10000
	s_wait_xcnt 0x0                                            // 0000000052D0: BFC50000
	global_atomic_cmpswap_b64 v[8:9], v14, v[16:19], s[8:9] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 0000000052D4: EE108008 081C0008 0000200E
	s_wait_loadcnt 0x0                                         // 0000000052E0: BFC00000
	v_cmpx_ne_u64_e64 v[8:9], v[18:19]                         // 0000000052E4: D4DD007E 00022508
	s_cbranch_execz 22                                         // 0000000052EC: BFA50016 <print+0x3348>
	s_mov_b32 s5, 0                                            // 0000000052F0: BE850080
	v_dual_mov_b32 v6, s2 :: v_dual_mov_b32 v7, s3             // 0000000052F4: CA100002 06060003
	s_sleep 1                                                  // 0000000052FC: BF830001
	global_store_b64 v[2:3], v[8:9], off                       // 000000005300: EE06C07C 04000000 00000002
	global_wb scope:SCOPE_SYS                                  // 00000000530C: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000005318: BFC10000
	s_wait_xcnt 0x0                                            // 00000000531C: BFC50000
	global_atomic_cmpswap_b64 v[6:7], v14, v[6:9], s[8:9] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000005320: EE108008 031C0006 0000200E
	s_wait_loadcnt 0x0                                         // 00000000532C: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[6:7], v[8:9]                    // 000000005330: 7CB41106
	v_mov_b64_e32 v[8:9], v[6:7]                               // 000000005334: 7E103B06
	s_or_b32 s5, vcc_lo, s5                                    // 000000005338: 8C05056A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000533C: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s5                        // 000000005340: 917E057E
	s_cbranch_execnz 65515                                     // 000000005344: BFA6FFEB <print+0x32f4>
	s_or_b32 exec_lo, exec_lo, s4                              // 000000005348: 8C7E047E
	v_mov_b32_e32 v7, 0                                        // 00000000534C: 7E0E0280
	s_mov_b32 s5, exec_lo                                      // 000000005350: BE85007E
	s_mov_b32 s4, exec_lo                                      // 000000005354: BE84007E
	v_mbcnt_lo_u32_b32 v6, s5, 0                               // 000000005358: D71F0006 00010005
	global_load_b64 v[2:3], v7, s[8:9] offset:16               // 000000005360: EE054008 00000002 00001007
	s_wait_xcnt 0x0                                            // 00000000536C: BFC50000
	v_cmpx_eq_u32_e32 0, v6                                    // 000000005370: 7D940C80
	s_cbranch_execz 11                                         // 000000005374: BFA5000B <print+0x33a4>
	s_bcnt1_i32_b32 s5, s5                                     // 000000005378: BE851805
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000537C: BF870009
	v_mov_b32_e32 v6, s5                                       // 000000005380: 7E0C0205
	global_wb scope:SCOPE_SYS                                  // 000000005384: EE0B007C 000C0000 00000000
	s_wait_loadcnt 0x0                                         // 000000005390: BFC00000
	s_wait_storecnt 0x0                                        // 000000005394: BFC10000
	global_atomic_add_u64 v[2:3], v[6:7], off offset:8 scope:SCOPE_SYS// 000000005398: EE10C07C 030C0000 00000802
	s_wait_xcnt 0x0                                            // 0000000053A4: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 0000000053A8: 8C7E047E
	s_wait_loadcnt 0x0                                         // 0000000053AC: BFC00000
	global_load_b64 v[6:7], v[2:3], off offset:16              // 0000000053B0: EE05407C 00000006 00001002
	s_wait_loadcnt 0x0                                         // 0000000053BC: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, 0, v[6:7]                         // 0000000053C0: 7CB40C80
	s_cbranch_vccnz 17                                         // 0000000053C4: BFA40011 <print+0x340c>
	global_load_b32 v2, v[2:3], off offset:24                  // 0000000053C8: EE05007C 00000002 00001802
	s_wait_xcnt 0x0                                            // 0000000053D4: BFC50000
	v_mov_b32_e32 v3, 0                                        // 0000000053D8: 7E060280
	s_wait_loadcnt 0x0                                         // 0000000053DC: BFC00000
	v_readfirstlane_b32 s4, v2                                 // 0000000053E0: 7E080502
	global_wb scope:SCOPE_SYS                                  // 0000000053E4: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 0000000053F0: BFC10000
	global_store_b64 v[6:7], v[2:3], off scope:SCOPE_SYS       // 0000000053F4: EE06C07C 010C0000 00000006
	s_and_b32 m0, s4, 0xffffff                                 // 000000005400: 8B7DFF04 00FFFFFF
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000005408: BFB60001
	s_wait_xcnt 0x0                                            // 00000000540C: BFC50000
	s_or_b32 exec_lo, exec_lo, s1                              // 000000005410: 8C7E017E
	v_add_nc_u64_e32 v[2:3], v[12:13], v[0:1]                  // 000000005414: 5004010C
	s_branch 10                                                // 000000005418: BFA0000A <print+0x3444>
	s_wait_xcnt 0x0                                            // 00000000541C: BFC50000
	s_or_b32 exec_lo, exec_lo, s1                              // 000000005420: 8C7E017E
	s_delay_alu instid0(VALU_DEP_1)                            // 000000005424: BF870001
	v_readfirstlane_b32 s1, v1                                 // 000000005428: 7E020501
	s_cmp_eq_u32 s1, 0                                         // 00000000542C: BF068001
	s_cbranch_scc1 3                                           // 000000005430: BFA20003 <print+0x3440>
	s_sleep 1                                                  // 000000005434: BF830001
	s_cbranch_execnz 2                                         // 000000005438: BFA60002 <print+0x3444>
	s_branch 13                                                // 00000000543C: BFA0000D <print+0x3474>
	s_branch 12                                                // 000000005440: BFA0000C <print+0x3474>
	v_mov_b32_e32 v1, 1                                        // 000000005444: 7E020281
	s_and_saveexec_b32 s1, s0                                  // 000000005448: BE812000
	s_cbranch_execz 65523                                      // 00000000544C: BFA5FFF3 <print+0x341c>
	global_load_b32 v1, v[10:11], off offset:20 scope:SCOPE_SYS// 000000005450: EE05007C 000C0001 0000140A
	s_wait_loadcnt 0x0                                         // 00000000545C: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000005460: EE0AC07C 000C0000 00000000
	v_and_b32_e32 v1, 1, v1                                    // 00000000546C: 36020281
	s_branch 65514                                             // 000000005470: BFA0FFEA <print+0x341c>
	global_load_b64 v[6:7], v[2:3], off                        // 000000005474: EE05407C 00000006 00000002
	s_wait_xcnt 0x0                                            // 000000005480: BFC50000
	s_and_saveexec_b32 s4, s0                                  // 000000005484: BE842000
	s_cbranch_execz 63                                         // 000000005488: BFA5003F <print+0x3588>
	v_mov_b32_e32 v1, 0                                        // 00000000548C: 7E020280
	s_clause 0x2                                               // 000000005490: BF850002
	global_load_b64 v[2:3], v1, s[8:9] offset:40               // 000000005494: EE054008 00000002 00002801
	global_load_b64 v[12:13], v1, s[8:9] offset:24 scope:SCOPE_SYS// 0000000054A0: EE054008 000C000C 00001801
	global_load_b64 v[8:9], v1, s[8:9]                         // 0000000054AC: EE054008 00000008 00000001
	s_wait_loadcnt 0x2                                         // 0000000054B8: BFC00002
	v_readfirstlane_b32 s10, v2                                // 0000000054BC: 7E140502
	v_readfirstlane_b32 s11, v3                                // 0000000054C0: 7E160503
	s_add_nc_u64 s[0:1], s[10:11], 1                           // 0000000054C4: A980810A
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 0000000054C8: BF870499
	s_add_nc_u64 s[2:3], s[0:1], s[2:3]                        // 0000000054CC: A9820200
	s_cmp_eq_u64 s[2:3], 0                                     // 0000000054D0: BF108002
	s_cselect_b32 s1, s1, s3                                   // 0000000054D4: 98010301
	s_cselect_b32 s0, s0, s2                                   // 0000000054D8: 98000200
	v_mov_b32_e32 v11, s1                                      // 0000000054DC: 7E160201
	s_and_b64 s[2:3], s[0:1], s[10:11]                         // 0000000054E0: 8B820A00
	v_mov_b32_e32 v10, s0                                      // 0000000054E4: 7E140200
	s_mul_u64 s[2:3], s[2:3], 24                               // 0000000054E8: AA829802
	s_wait_loadcnt 0x0                                         // 0000000054EC: BFC00000
	v_add_nc_u64_e32 v[2:3], s[2:3], v[8:9]                    // 0000000054F0: 50041002
	global_store_b64 v[2:3], v[12:13], off                     // 0000000054F4: EE06C07C 06000000 00000002
	global_wb scope:SCOPE_SYS                                  // 000000005500: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000550C: BFC10000
	s_wait_xcnt 0x0                                            // 000000005510: BFC50000
	global_atomic_cmpswap_b64 v[10:11], v1, v[10:13], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000005514: EE108008 051C000A 00001801
	s_wait_loadcnt 0x0                                         // 000000005520: BFC00000
	v_cmp_ne_u64_e32 vcc_lo, v[10:11], v[12:13]                // 000000005524: 7CBA190A
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 000000005528: 8B7E6A7E
	s_cbranch_execz 22                                         // 00000000552C: BFA50016 <print+0x3588>
	s_mov_b32 s2, 0                                            // 000000005530: BE820080
	v_dual_mov_b32 v8, s0 :: v_dual_mov_b32 v9, s1             // 000000005534: CA100000 08080001
	s_sleep 1                                                  // 00000000553C: BF830001
	global_store_b64 v[2:3], v[10:11], off                     // 000000005540: EE06C07C 05000000 00000002
	global_wb scope:SCOPE_SYS                                  // 00000000554C: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000005558: BFC10000
	s_wait_xcnt 0x0                                            // 00000000555C: BFC50000
	global_atomic_cmpswap_b64 v[8:9], v1, v[8:11], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000005560: EE108008 041C0008 00001801
	s_wait_loadcnt 0x0                                         // 00000000556C: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[8:9], v[10:11]                  // 000000005570: 7CB41508
	v_mov_b64_e32 v[10:11], v[8:9]                             // 000000005574: 7E143B08
	s_or_b32 s2, vcc_lo, s2                                    // 000000005578: 8C02026A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000557C: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s2                        // 000000005580: 917E027E
	s_cbranch_execnz 65515                                     // 000000005584: BFA6FFEB <print+0x3534>
	s_or_b32 exec_lo, exec_lo, s4                              // 000000005588: 8C7E047E
	v_readfirstlane_b32 s0, v36                                // 00000000558C: 7E000524
	v_mov_b64_e32 v[2:3], 0                                    // 000000005590: 7E043A80
	s_delay_alu instid0(VALU_DEP_2)                            // 000000005594: BF870002
	v_cmp_eq_u32_e64 s0, s0, v36                               // 000000005598: D44A0000 00024800
	s_and_saveexec_b32 s1, s0                                  // 0000000055A0: BE812000
	s_cbranch_execz 79                                         // 0000000055A4: BFA5004F <print+0x36e4>
	v_mov_b32_e32 v1, 0                                        // 0000000055A8: 7E020280
	s_mov_b32 s2, exec_lo                                      // 0000000055AC: BE82007E
	global_load_b64 v[10:11], v1, s[8:9] offset:24 scope:SCOPE_SYS// 0000000055B0: EE054008 000C000A 00001801
	s_wait_loadcnt 0x0                                         // 0000000055BC: BFC00000
	global_inv scope:SCOPE_SYS                                 // 0000000055C0: EE0AC07C 000C0000 00000000
	s_clause 0x1                                               // 0000000055CC: BF850001
	global_load_b64 v[2:3], v1, s[8:9] offset:40               // 0000000055D0: EE054008 00000002 00002801
	global_load_b64 v[8:9], v1, s[8:9]                         // 0000000055DC: EE054008 00000008 00000001
	s_wait_loadcnt 0x1                                         // 0000000055E8: BFC00001
	v_and_b32_e32 v2, v2, v10                                  // 0000000055EC: 36041502
	v_and_b32_e32 v3, v3, v11                                  // 0000000055F0: 36061703
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 0000000055F4: BF8700A1
	v_mul_u64_e32 v[2:3], 24, v[2:3]                           // 0000000055F8: 54040498
	s_wait_loadcnt 0x0                                         // 0000000055FC: BFC00000
	v_add_nc_u64_e32 v[2:3], v[8:9], v[2:3]                    // 000000005600: 50040508
	global_load_b64 v[8:9], v[2:3], off scope:SCOPE_SYS        // 000000005604: EE05407C 000C0008 00000002
	s_wait_xcnt 0x0                                            // 000000005610: BFC50000
	s_wait_loadcnt 0x0                                         // 000000005614: BFC00000
	global_atomic_cmpswap_b64 v[2:3], v1, v[8:11], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000005618: EE108008 041C0002 00001801
	s_wait_loadcnt 0x0                                         // 000000005624: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000005628: EE0AC07C 000C0000 00000000
	s_wait_xcnt 0x0                                            // 000000005634: BFC50000
	v_cmpx_ne_u64_e64 v[2:3], v[10:11]                         // 000000005638: D4DD007E 00021502
	s_cbranch_execz 38                                         // 000000005640: BFA50026 <print+0x36dc>
	s_mov_b32 s3, 0                                            // 000000005644: BE830080
	s_sleep 1                                                  // 000000005648: BF830001
	s_clause 0x1                                               // 00000000564C: BF850001
	global_load_b64 v[8:9], v1, s[8:9] offset:40               // 000000005650: EE054008 00000008 00002801
	global_load_b64 v[12:13], v1, s[8:9]                       // 00000000565C: EE054008 0000000C 00000001
	v_mov_b64_e32 v[10:11], v[2:3]                             // 000000005668: 7E143B02
	s_wait_loadcnt 0x1                                         // 00000000566C: BFC00001
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000005670: BF870111
	v_and_b32_e32 v2, v8, v10                                  // 000000005674: 36041508
	v_and_b32_e32 v8, v9, v11                                  // 000000005678: 36101709
	s_wait_loadcnt 0x0                                         // 00000000567C: BFC00000
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000005680: BF870092
	v_mad_nc_u64_u32 v[2:3], v2, 24, v[12:13]                  // 000000005684: D6FA0002 04313102
	v_mad_u32 v3, v8, 24, v3                                   // 00000000568C: D6350003 040D3108
	global_load_b64 v[8:9], v[2:3], off scope:SCOPE_SYS        // 000000005694: EE05407C 000C0008 00000002
	s_wait_xcnt 0x0                                            // 0000000056A0: BFC50000
	s_wait_loadcnt 0x0                                         // 0000000056A4: BFC00000
	global_atomic_cmpswap_b64 v[2:3], v1, v[8:11], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 0000000056A8: EE108008 041C0002 00001801
	s_wait_loadcnt 0x0                                         // 0000000056B4: BFC00000
	global_inv scope:SCOPE_SYS                                 // 0000000056B8: EE0AC07C 000C0000 00000000
	v_cmp_eq_u64_e32 vcc_lo, v[2:3], v[10:11]                  // 0000000056C4: 7CB41502
	s_or_b32 s3, vcc_lo, s3                                    // 0000000056C8: 8C03036A
	s_wait_xcnt 0x0                                            // 0000000056CC: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s3                        // 0000000056D0: 917E037E
	s_cbranch_execnz 65500                                     // 0000000056D4: BFA6FFDC <print+0x3648>
	s_or_b32 exec_lo, exec_lo, s3                              // 0000000056D8: 8C7E037E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000056DC: BF870009
	s_or_b32 exec_lo, exec_lo, s2                              // 0000000056E0: 8C7E027E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000056E4: BF870009
	s_or_b32 exec_lo, exec_lo, s1                              // 0000000056E8: 8C7E017E
	v_readfirstlane_b32 s2, v2                                 // 0000000056EC: 7E040502
	v_mov_b32_e32 v1, 0                                        // 0000000056F0: 7E020280
	v_readfirstlane_b32 s3, v3                                 // 0000000056F4: 7E060503
	s_mov_b32 s1, exec_lo                                      // 0000000056F8: BE81007E
	s_clause 0x1                                               // 0000000056FC: BF850001
	global_load_b64 v[8:9], v1, s[8:9] offset:40               // 000000005700: EE054008 00000008 00002801
	global_load_b128 v[10:13], v1, s[8:9]                      // 00000000570C: EE05C008 0000000A 00000001
	s_wait_loadcnt 0x1                                         // 000000005718: BFC00001
	v_and_b32_e32 v8, s2, v8                                   // 00000000571C: 36101002
	v_and_b32_e32 v9, s3, v9                                   // 000000005720: 36121203
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000005724: BF8700A1
	v_mul_u64_e32 v[2:3], 24, v[8:9]                           // 000000005728: 54041098
	s_wait_loadcnt 0x0                                         // 00000000572C: BFC00000
	v_add_nc_u64_e32 v[2:3], v[10:11], v[2:3]                  // 000000005730: 5004050A
	s_wait_xcnt 0x0                                            // 000000005734: BFC50000
	s_and_saveexec_b32 s4, s0                                  // 000000005738: BE842000
	s_cbranch_execz 8                                          // 00000000573C: BFA50008 <print+0x3760>
	v_mov_b64_e32 v[16:17], lit64(0x100000002)                 // 000000005740: 7E203AFE 00000002 00000001
	v_dual_mov_b32 v14, s1 :: v_dual_mov_b32 v15, v1           // 00000000574C: CA100001 0E0E0101
	global_store_b128 v[2:3], v[14:17], off offset:8           // 000000005754: EE07407C 07000000 00000802
	s_wait_xcnt 0x0                                            // 000000005760: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 000000005764: 8C7E047E
	v_lshlrev_b64_e32 v[14:15], 12, v[8:9]                     // 000000005768: 3E1C108C
	s_mov_b32 s12, 0                                           // 00000000576C: BE8C0080
	v_dual_mov_b32 v9, v1 :: v_dual_add_nc_u32 v8, 0x61, v4    // 000000005770: CA200101 090808FF 00000061
	s_mov_b32 s14, s12                                         // 00000000577C: BE8E000C
	s_mov_b32 s15, s12                                         // 000000005780: BE8F000C
	s_mov_b32 s13, s12                                         // 000000005784: BE8D000C
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_3) | instid1(VALU_DEP_4)// 000000005788: BF870242
	v_add_nc_u64_e32 v[12:13], v[12:13], v[14:15]              // 00000000578C: 50181D0C
	v_mov_b64_e32 v[16:17], s[14:15]                           // 000000005790: 7E203A0E
	v_mov_b64_e32 v[14:15], s[12:13]                           // 000000005794: 7E1C3A0C
	v_and_or_b32 v6, 0xffffff1f, v6, 32                        // 000000005798: D6570006 02820CFF FFFFFF1F
	v_readfirstlane_b32 s4, v12                                // 0000000057A4: 7E08050C
	v_readfirstlane_b32 s5, v13                                // 0000000057A8: 7E0A050D
	s_clause 0x3                                               // 0000000057AC: BF850003
	global_store_b128 v0, v[6:9], s[4:5]                       // 0000000057B0: EE074004 03000000 00000000
	global_store_b128 v0, v[14:17], s[4:5] offset:16           // 0000000057BC: EE074004 07000000 00001000
	global_store_b128 v0, v[14:17], s[4:5] offset:32           // 0000000057C8: EE074004 07000000 00002000
	global_store_b128 v0, v[14:17], s[4:5] offset:48           // 0000000057D4: EE074004 07000000 00003000
	s_wait_xcnt 0x0                                            // 0000000057E0: BFC50000
	s_and_saveexec_b32 s1, s0                                  // 0000000057E4: BE812000
	s_cbranch_execz 104                                        // 0000000057E8: BFA50068 <print+0x398c>
	v_dual_mov_b32 v14, 0 :: v_dual_mov_b32 v17, s3            // 0000000057EC: CA100080 0E100003
	s_mov_b32 s4, exec_lo                                      // 0000000057F4: BE84007E
	s_clause 0x1                                               // 0000000057F8: BF850001
	global_load_b64 v[18:19], v14, s[8:9] offset:32 scope:SCOPE_SYS// 0000000057FC: EE054008 000C0012 0000200E
	global_load_b64 v[6:7], v14, s[8:9] offset:40              // 000000005808: EE054008 00000006 0000280E
	s_wait_loadcnt 0x0                                         // 000000005814: BFC00000
	v_dual_mov_b32 v16, s2 :: v_dual_bitop2_b32 v7, s3, v7 bitop3:0x40// 000000005818: CF212002 00000003 07400710
	v_and_b32_e32 v6, s2, v6                                   // 000000005824: 360C0C02
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000005828: BF870091
	v_mul_u64_e32 v[6:7], 24, v[6:7]                           // 00000000582C: 540C0C98
	v_add_nc_u64_e32 v[10:11], v[10:11], v[6:7]                // 000000005830: 50140D0A
	global_store_b64 v[10:11], v[18:19], off                   // 000000005834: EE06C07C 09000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 000000005840: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000584C: BFC10000
	s_wait_xcnt 0x0                                            // 000000005850: BFC50000
	global_atomic_cmpswap_b64 v[8:9], v14, v[16:19], s[8:9] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000005854: EE108008 081C0008 0000200E
	s_wait_loadcnt 0x0                                         // 000000005860: BFC00000
	v_cmpx_ne_u64_e64 v[8:9], v[18:19]                         // 000000005864: D4DD007E 00022508
	s_cbranch_execz 22                                         // 00000000586C: BFA50016 <print+0x38c8>
	s_mov_b32 s5, 0                                            // 000000005870: BE850080
	v_dual_mov_b32 v6, s2 :: v_dual_mov_b32 v7, s3             // 000000005874: CA100002 06060003
	s_sleep 1                                                  // 00000000587C: BF830001
	global_store_b64 v[10:11], v[8:9], off                     // 000000005880: EE06C07C 04000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 00000000588C: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000005898: BFC10000
	s_wait_xcnt 0x0                                            // 00000000589C: BFC50000
	global_atomic_cmpswap_b64 v[6:7], v14, v[6:9], s[8:9] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 0000000058A0: EE108008 031C0006 0000200E
	s_wait_loadcnt 0x0                                         // 0000000058AC: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[6:7], v[8:9]                    // 0000000058B0: 7CB41106
	v_mov_b64_e32 v[8:9], v[6:7]                               // 0000000058B4: 7E103B06
	s_or_b32 s5, vcc_lo, s5                                    // 0000000058B8: 8C05056A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000058BC: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s5                        // 0000000058C0: 917E057E
	s_cbranch_execnz 65515                                     // 0000000058C4: BFA6FFEB <print+0x3874>
	s_or_b32 exec_lo, exec_lo, s4                              // 0000000058C8: 8C7E047E
	v_mov_b32_e32 v9, 0                                        // 0000000058CC: 7E120280
	s_mov_b32 s5, exec_lo                                      // 0000000058D0: BE85007E
	s_mov_b32 s4, exec_lo                                      // 0000000058D4: BE84007E
	v_mbcnt_lo_u32_b32 v8, s5, 0                               // 0000000058D8: D71F0008 00010005
	global_load_b64 v[6:7], v9, s[8:9] offset:16               // 0000000058E0: EE054008 00000006 00001009
	s_wait_xcnt 0x0                                            // 0000000058EC: BFC50000
	v_cmpx_eq_u32_e32 0, v8                                    // 0000000058F0: 7D941080
	s_cbranch_execz 11                                         // 0000000058F4: BFA5000B <print+0x3924>
	s_bcnt1_i32_b32 s5, s5                                     // 0000000058F8: BE851805
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000058FC: BF870009
	v_mov_b32_e32 v8, s5                                       // 000000005900: 7E100205
	global_wb scope:SCOPE_SYS                                  // 000000005904: EE0B007C 000C0000 00000000
	s_wait_loadcnt 0x0                                         // 000000005910: BFC00000
	s_wait_storecnt 0x0                                        // 000000005914: BFC10000
	global_atomic_add_u64 v[6:7], v[8:9], off offset:8 scope:SCOPE_SYS// 000000005918: EE10C07C 040C0000 00000806
	s_wait_xcnt 0x0                                            // 000000005924: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 000000005928: 8C7E047E
	s_wait_loadcnt 0x0                                         // 00000000592C: BFC00000
	global_load_b64 v[8:9], v[6:7], off offset:16              // 000000005930: EE05407C 00000008 00001006
	s_wait_loadcnt 0x0                                         // 00000000593C: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, 0, v[8:9]                         // 000000005940: 7CB41080
	s_cbranch_vccnz 17                                         // 000000005944: BFA40011 <print+0x398c>
	global_load_b32 v6, v[6:7], off offset:24                  // 000000005948: EE05007C 00000006 00001806
	s_wait_xcnt 0x0                                            // 000000005954: BFC50000
	v_mov_b32_e32 v7, 0                                        // 000000005958: 7E0E0280
	s_wait_loadcnt 0x0                                         // 00000000595C: BFC00000
	v_readfirstlane_b32 s4, v6                                 // 000000005960: 7E080506
	global_wb scope:SCOPE_SYS                                  // 000000005964: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000005970: BFC10000
	global_store_b64 v[8:9], v[6:7], off scope:SCOPE_SYS       // 000000005974: EE06C07C 030C0000 00000008
	s_and_b32 m0, s4, 0xffffff                                 // 000000005980: 8B7DFF04 00FFFFFF
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000005988: BFB60001
	s_wait_xcnt 0x0                                            // 00000000598C: BFC50000
	s_or_b32 exec_lo, exec_lo, s1                              // 000000005990: 8C7E017E
	v_add_nc_u64_e32 v[6:7], v[12:13], v[0:1]                  // 000000005994: 500C010C
	s_branch 10                                                // 000000005998: BFA0000A <print+0x39c4>
	s_wait_xcnt 0x0                                            // 00000000599C: BFC50000
	s_or_b32 exec_lo, exec_lo, s1                              // 0000000059A0: 8C7E017E
	s_delay_alu instid0(VALU_DEP_1)                            // 0000000059A4: BF870001
	v_readfirstlane_b32 s1, v1                                 // 0000000059A8: 7E020501
	s_cmp_eq_u32 s1, 0                                         // 0000000059AC: BF068001
	s_cbranch_scc1 3                                           // 0000000059B0: BFA20003 <print+0x39c0>
	s_sleep 1                                                  // 0000000059B4: BF830001
	s_cbranch_execnz 2                                         // 0000000059B8: BFA60002 <print+0x39c4>
	s_branch 13                                                // 0000000059BC: BFA0000D <print+0x39f4>
	s_branch 12                                                // 0000000059C0: BFA0000C <print+0x39f4>
	v_mov_b32_e32 v1, 1                                        // 0000000059C4: 7E020281
	s_and_saveexec_b32 s1, s0                                  // 0000000059C8: BE812000
	s_cbranch_execz 65523                                      // 0000000059CC: BFA5FFF3 <print+0x399c>
	global_load_b32 v1, v[2:3], off offset:20 scope:SCOPE_SYS  // 0000000059D0: EE05007C 000C0001 00001402
	s_wait_loadcnt 0x0                                         // 0000000059DC: BFC00000
	global_inv scope:SCOPE_SYS                                 // 0000000059E0: EE0AC07C 000C0000 00000000
	v_and_b32_e32 v1, 1, v1                                    // 0000000059EC: 36020281
	s_branch 65514                                             // 0000000059F0: BFA0FFEA <print+0x399c>
	global_load_b64 v[6:7], v[6:7], off                        // 0000000059F4: EE05407C 00000006 00000006
	s_wait_xcnt 0x0                                            // 000000005A00: BFC50000
	s_and_saveexec_b32 s4, s0                                  // 000000005A04: BE842000
	s_cbranch_execz 63                                         // 000000005A08: BFA5003F <print+0x3b08>
	v_mov_b32_e32 v1, 0                                        // 000000005A0C: 7E020280
	s_clause 0x2                                               // 000000005A10: BF850002
	global_load_b64 v[2:3], v1, s[8:9] offset:40               // 000000005A14: EE054008 00000002 00002801
	global_load_b64 v[12:13], v1, s[8:9] offset:24 scope:SCOPE_SYS// 000000005A20: EE054008 000C000C 00001801
	global_load_b64 v[8:9], v1, s[8:9]                         // 000000005A2C: EE054008 00000008 00000001
	s_wait_loadcnt 0x2                                         // 000000005A38: BFC00002
	v_readfirstlane_b32 s10, v2                                // 000000005A3C: 7E140502
	v_readfirstlane_b32 s11, v3                                // 000000005A40: 7E160503
	s_add_nc_u64 s[0:1], s[10:11], 1                           // 000000005A44: A980810A
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 000000005A48: BF870499
	s_add_nc_u64 s[2:3], s[0:1], s[2:3]                        // 000000005A4C: A9820200
	s_cmp_eq_u64 s[2:3], 0                                     // 000000005A50: BF108002
	s_cselect_b32 s1, s1, s3                                   // 000000005A54: 98010301
	s_cselect_b32 s0, s0, s2                                   // 000000005A58: 98000200
	v_mov_b32_e32 v11, s1                                      // 000000005A5C: 7E160201
	s_and_b64 s[2:3], s[0:1], s[10:11]                         // 000000005A60: 8B820A00
	v_mov_b32_e32 v10, s0                                      // 000000005A64: 7E140200
	s_mul_u64 s[2:3], s[2:3], 24                               // 000000005A68: AA829802
	s_wait_loadcnt 0x0                                         // 000000005A6C: BFC00000
	v_add_nc_u64_e32 v[2:3], s[2:3], v[8:9]                    // 000000005A70: 50041002
	global_store_b64 v[2:3], v[12:13], off                     // 000000005A74: EE06C07C 06000000 00000002
	global_wb scope:SCOPE_SYS                                  // 000000005A80: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000005A8C: BFC10000
	s_wait_xcnt 0x0                                            // 000000005A90: BFC50000
	global_atomic_cmpswap_b64 v[10:11], v1, v[10:13], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000005A94: EE108008 051C000A 00001801
	s_wait_loadcnt 0x0                                         // 000000005AA0: BFC00000
	v_cmp_ne_u64_e32 vcc_lo, v[10:11], v[12:13]                // 000000005AA4: 7CBA190A
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 000000005AA8: 8B7E6A7E
	s_cbranch_execz 22                                         // 000000005AAC: BFA50016 <print+0x3b08>
	s_mov_b32 s2, 0                                            // 000000005AB0: BE820080
	v_dual_mov_b32 v8, s0 :: v_dual_mov_b32 v9, s1             // 000000005AB4: CA100000 08080001
	s_sleep 1                                                  // 000000005ABC: BF830001
	global_store_b64 v[2:3], v[10:11], off                     // 000000005AC0: EE06C07C 05000000 00000002
	global_wb scope:SCOPE_SYS                                  // 000000005ACC: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000005AD8: BFC10000
	s_wait_xcnt 0x0                                            // 000000005ADC: BFC50000
	global_atomic_cmpswap_b64 v[8:9], v1, v[8:11], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000005AE0: EE108008 041C0008 00001801
	s_wait_loadcnt 0x0                                         // 000000005AEC: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[8:9], v[10:11]                  // 000000005AF0: 7CB41508
	v_mov_b64_e32 v[10:11], v[8:9]                             // 000000005AF4: 7E143B08
	s_or_b32 s2, vcc_lo, s2                                    // 000000005AF8: 8C02026A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000005AFC: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s2                        // 000000005B00: 917E027E
	s_cbranch_execnz 65515                                     // 000000005B04: BFA6FFEB <print+0x3ab4>
	s_or_b32 exec_lo, exec_lo, s4                              // 000000005B08: 8C7E047E
	v_readfirstlane_b32 s0, v36                                // 000000005B0C: 7E000524
	v_mov_b64_e32 v[2:3], 0                                    // 000000005B10: 7E043A80
	s_delay_alu instid0(VALU_DEP_2)                            // 000000005B14: BF870002
	v_cmp_eq_u32_e64 s0, s0, v36                               // 000000005B18: D44A0000 00024800
	s_and_saveexec_b32 s1, s0                                  // 000000005B20: BE812000
	s_cbranch_execz 79                                         // 000000005B24: BFA5004F <print+0x3c64>
	v_mov_b32_e32 v1, 0                                        // 000000005B28: 7E020280
	s_mov_b32 s2, exec_lo                                      // 000000005B2C: BE82007E
	global_load_b64 v[10:11], v1, s[8:9] offset:24 scope:SCOPE_SYS// 000000005B30: EE054008 000C000A 00001801
	s_wait_loadcnt 0x0                                         // 000000005B3C: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000005B40: EE0AC07C 000C0000 00000000
	s_clause 0x1                                               // 000000005B4C: BF850001
	global_load_b64 v[2:3], v1, s[8:9] offset:40               // 000000005B50: EE054008 00000002 00002801
	global_load_b64 v[8:9], v1, s[8:9]                         // 000000005B5C: EE054008 00000008 00000001
	s_wait_loadcnt 0x1                                         // 000000005B68: BFC00001
	v_and_b32_e32 v2, v2, v10                                  // 000000005B6C: 36041502
	v_and_b32_e32 v3, v3, v11                                  // 000000005B70: 36061703
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000005B74: BF8700A1
	v_mul_u64_e32 v[2:3], 24, v[2:3]                           // 000000005B78: 54040498
	s_wait_loadcnt 0x0                                         // 000000005B7C: BFC00000
	v_add_nc_u64_e32 v[2:3], v[8:9], v[2:3]                    // 000000005B80: 50040508
	global_load_b64 v[8:9], v[2:3], off scope:SCOPE_SYS        // 000000005B84: EE05407C 000C0008 00000002
	s_wait_xcnt 0x0                                            // 000000005B90: BFC50000
	s_wait_loadcnt 0x0                                         // 000000005B94: BFC00000
	global_atomic_cmpswap_b64 v[2:3], v1, v[8:11], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000005B98: EE108008 041C0002 00001801
	s_wait_loadcnt 0x0                                         // 000000005BA4: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000005BA8: EE0AC07C 000C0000 00000000
	s_wait_xcnt 0x0                                            // 000000005BB4: BFC50000
	v_cmpx_ne_u64_e64 v[2:3], v[10:11]                         // 000000005BB8: D4DD007E 00021502
	s_cbranch_execz 38                                         // 000000005BC0: BFA50026 <print+0x3c5c>
	s_mov_b32 s3, 0                                            // 000000005BC4: BE830080
	s_sleep 1                                                  // 000000005BC8: BF830001
	s_clause 0x1                                               // 000000005BCC: BF850001
	global_load_b64 v[8:9], v1, s[8:9] offset:40               // 000000005BD0: EE054008 00000008 00002801
	global_load_b64 v[12:13], v1, s[8:9]                       // 000000005BDC: EE054008 0000000C 00000001
	v_mov_b64_e32 v[10:11], v[2:3]                             // 000000005BE8: 7E143B02
	s_wait_loadcnt 0x1                                         // 000000005BEC: BFC00001
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000005BF0: BF870111
	v_and_b32_e32 v2, v8, v10                                  // 000000005BF4: 36041508
	v_and_b32_e32 v8, v9, v11                                  // 000000005BF8: 36101709
	s_wait_loadcnt 0x0                                         // 000000005BFC: BFC00000
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000005C00: BF870092
	v_mad_nc_u64_u32 v[2:3], v2, 24, v[12:13]                  // 000000005C04: D6FA0002 04313102
	v_mad_u32 v3, v8, 24, v3                                   // 000000005C0C: D6350003 040D3108
	global_load_b64 v[8:9], v[2:3], off scope:SCOPE_SYS        // 000000005C14: EE05407C 000C0008 00000002
	s_wait_xcnt 0x0                                            // 000000005C20: BFC50000
	s_wait_loadcnt 0x0                                         // 000000005C24: BFC00000
	global_atomic_cmpswap_b64 v[2:3], v1, v[8:11], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000005C28: EE108008 041C0002 00001801
	s_wait_loadcnt 0x0                                         // 000000005C34: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000005C38: EE0AC07C 000C0000 00000000
	v_cmp_eq_u64_e32 vcc_lo, v[2:3], v[10:11]                  // 000000005C44: 7CB41502
	s_or_b32 s3, vcc_lo, s3                                    // 000000005C48: 8C03036A
	s_wait_xcnt 0x0                                            // 000000005C4C: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s3                        // 000000005C50: 917E037E
	s_cbranch_execnz 65500                                     // 000000005C54: BFA6FFDC <print+0x3bc8>
	s_or_b32 exec_lo, exec_lo, s3                              // 000000005C58: 8C7E037E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000005C5C: BF870009
	s_or_b32 exec_lo, exec_lo, s2                              // 000000005C60: 8C7E027E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000005C64: BF870009
	s_or_b32 exec_lo, exec_lo, s1                              // 000000005C68: 8C7E017E
	v_readfirstlane_b32 s2, v2                                 // 000000005C6C: 7E040502
	v_mov_b32_e32 v1, 0                                        // 000000005C70: 7E020280
	v_readfirstlane_b32 s3, v3                                 // 000000005C74: 7E060503
	s_mov_b32 s1, exec_lo                                      // 000000005C78: BE81007E
	s_clause 0x1                                               // 000000005C7C: BF850001
	global_load_b64 v[8:9], v1, s[8:9] offset:40               // 000000005C80: EE054008 00000008 00002801
	global_load_b128 v[10:13], v1, s[8:9]                      // 000000005C8C: EE05C008 0000000A 00000001
	s_wait_loadcnt 0x1                                         // 000000005C98: BFC00001
	v_and_b32_e32 v14, s2, v8                                  // 000000005C9C: 361C1002
	v_and_b32_e32 v15, s3, v9                                  // 000000005CA0: 361E1203
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000005CA4: BF8700A1
	v_mul_u64_e32 v[2:3], 24, v[14:15]                         // 000000005CA8: 54041C98
	s_wait_loadcnt 0x0                                         // 000000005CAC: BFC00000
	v_add_nc_u64_e32 v[2:3], v[10:11], v[2:3]                  // 000000005CB0: 5004050A
	s_wait_xcnt 0x0                                            // 000000005CB4: BFC50000
	s_and_saveexec_b32 s4, s0                                  // 000000005CB8: BE842000
	s_cbranch_execz 8                                          // 000000005CBC: BFA50008 <print+0x3ce0>
	v_mov_b64_e32 v[18:19], lit64(0x100000002)                 // 000000005CC0: 7E243AFE 00000002 00000001
	v_dual_mov_b32 v16, s1 :: v_dual_mov_b32 v17, v1           // 000000005CCC: CA100001 10100101
	global_store_b128 v[2:3], v[16:19], off offset:8           // 000000005CD4: EE07407C 08000000 00000802
	s_wait_xcnt 0x0                                            // 000000005CE0: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 000000005CE4: 8C7E047E
	v_dual_mov_b32 v8, v4 :: v_dual_ashrrev_i32 v9, 31, v4     // 000000005CE8: CA2C0104 0808089F
	v_lshlrev_b64_e32 v[14:15], 12, v[14:15]                   // 000000005CF0: 3E1C1C8C
	s_mov_b32 s12, 0                                           // 000000005CF4: BE8C0080
	v_and_or_b32 v6, 0xffffff1f, v6, 32                        // 000000005CF8: D6570006 02820CFF FFFFFF1F
	s_mov_b32 s14, s12                                         // 000000005D04: BE8E000C
	v_mul_u64_e32 v[8:9], 0x10001, v[8:9]                      // 000000005D08: 541010FF 00010001
	s_mov_b32 s15, s12                                         // 000000005D10: BE8F000C
	s_mov_b32 s13, s12                                         // 000000005D14: BE8D000C
	v_add_nc_u64_e32 v[12:13], v[12:13], v[14:15]              // 000000005D18: 50181D0C
	v_mov_b64_e32 v[16:17], s[14:15]                           // 000000005D1C: 7E203A0E
	v_mov_b64_e32 v[14:15], s[12:13]                           // 000000005D20: 7E1C3A0C
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_4)// 000000005D24: BF870213
	v_readfirstlane_b32 s4, v12                                // 000000005D28: 7E08050C
	v_readfirstlane_b32 s5, v13                                // 000000005D2C: 7E0A050D
	s_clause 0x3                                               // 000000005D30: BF850003
	global_store_b128 v0, v[6:9], s[4:5]                       // 000000005D34: EE074004 03000000 00000000
	global_store_b128 v0, v[14:17], s[4:5] offset:16           // 000000005D40: EE074004 07000000 00001000
	global_store_b128 v0, v[14:17], s[4:5] offset:32           // 000000005D4C: EE074004 07000000 00002000
	global_store_b128 v0, v[14:17], s[4:5] offset:48           // 000000005D58: EE074004 07000000 00003000
	s_wait_xcnt 0x0                                            // 000000005D64: BFC50000
	s_and_saveexec_b32 s1, s0                                  // 000000005D68: BE812000
	s_cbranch_execz 104                                        // 000000005D6C: BFA50068 <print+0x3f10>
	v_dual_mov_b32 v14, 0 :: v_dual_mov_b32 v17, s3            // 000000005D70: CA100080 0E100003
	s_mov_b32 s4, exec_lo                                      // 000000005D78: BE84007E
	s_clause 0x1                                               // 000000005D7C: BF850001
	global_load_b64 v[18:19], v14, s[8:9] offset:32 scope:SCOPE_SYS// 000000005D80: EE054008 000C0012 0000200E
	global_load_b64 v[6:7], v14, s[8:9] offset:40              // 000000005D8C: EE054008 00000006 0000280E
	s_wait_loadcnt 0x0                                         // 000000005D98: BFC00000
	v_dual_mov_b32 v16, s2 :: v_dual_bitop2_b32 v7, s3, v7 bitop3:0x40// 000000005D9C: CF212002 00000003 07400710
	v_and_b32_e32 v6, s2, v6                                   // 000000005DA8: 360C0C02
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000005DAC: BF870091
	v_mul_u64_e32 v[6:7], 24, v[6:7]                           // 000000005DB0: 540C0C98
	v_add_nc_u64_e32 v[10:11], v[10:11], v[6:7]                // 000000005DB4: 50140D0A
	global_store_b64 v[10:11], v[18:19], off                   // 000000005DB8: EE06C07C 09000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 000000005DC4: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000005DD0: BFC10000
	s_wait_xcnt 0x0                                            // 000000005DD4: BFC50000
	global_atomic_cmpswap_b64 v[8:9], v14, v[16:19], s[8:9] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000005DD8: EE108008 081C0008 0000200E
	s_wait_loadcnt 0x0                                         // 000000005DE4: BFC00000
	v_cmpx_ne_u64_e64 v[8:9], v[18:19]                         // 000000005DE8: D4DD007E 00022508
	s_cbranch_execz 22                                         // 000000005DF0: BFA50016 <print+0x3e4c>
	s_mov_b32 s5, 0                                            // 000000005DF4: BE850080
	v_dual_mov_b32 v6, s2 :: v_dual_mov_b32 v7, s3             // 000000005DF8: CA100002 06060003
	s_sleep 1                                                  // 000000005E00: BF830001
	global_store_b64 v[10:11], v[8:9], off                     // 000000005E04: EE06C07C 04000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 000000005E10: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000005E1C: BFC10000
	s_wait_xcnt 0x0                                            // 000000005E20: BFC50000
	global_atomic_cmpswap_b64 v[6:7], v14, v[6:9], s[8:9] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000005E24: EE108008 031C0006 0000200E
	s_wait_loadcnt 0x0                                         // 000000005E30: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[6:7], v[8:9]                    // 000000005E34: 7CB41106
	v_mov_b64_e32 v[8:9], v[6:7]                               // 000000005E38: 7E103B06
	s_or_b32 s5, vcc_lo, s5                                    // 000000005E3C: 8C05056A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000005E40: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s5                        // 000000005E44: 917E057E
	s_cbranch_execnz 65515                                     // 000000005E48: BFA6FFEB <print+0x3df8>
	s_or_b32 exec_lo, exec_lo, s4                              // 000000005E4C: 8C7E047E
	v_mov_b32_e32 v9, 0                                        // 000000005E50: 7E120280
	s_mov_b32 s5, exec_lo                                      // 000000005E54: BE85007E
	s_mov_b32 s4, exec_lo                                      // 000000005E58: BE84007E
	v_mbcnt_lo_u32_b32 v8, s5, 0                               // 000000005E5C: D71F0008 00010005
	global_load_b64 v[6:7], v9, s[8:9] offset:16               // 000000005E64: EE054008 00000006 00001009
	s_wait_xcnt 0x0                                            // 000000005E70: BFC50000
	v_cmpx_eq_u32_e32 0, v8                                    // 000000005E74: 7D941080
	s_cbranch_execz 11                                         // 000000005E78: BFA5000B <print+0x3ea8>
	s_bcnt1_i32_b32 s5, s5                                     // 000000005E7C: BE851805
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000005E80: BF870009
	v_mov_b32_e32 v8, s5                                       // 000000005E84: 7E100205
	global_wb scope:SCOPE_SYS                                  // 000000005E88: EE0B007C 000C0000 00000000
	s_wait_loadcnt 0x0                                         // 000000005E94: BFC00000
	s_wait_storecnt 0x0                                        // 000000005E98: BFC10000
	global_atomic_add_u64 v[6:7], v[8:9], off offset:8 scope:SCOPE_SYS// 000000005E9C: EE10C07C 040C0000 00000806
	s_wait_xcnt 0x0                                            // 000000005EA8: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 000000005EAC: 8C7E047E
	s_wait_loadcnt 0x0                                         // 000000005EB0: BFC00000
	global_load_b64 v[8:9], v[6:7], off offset:16              // 000000005EB4: EE05407C 00000008 00001006
	s_wait_loadcnt 0x0                                         // 000000005EC0: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, 0, v[8:9]                         // 000000005EC4: 7CB41080
	s_cbranch_vccnz 17                                         // 000000005EC8: BFA40011 <print+0x3f10>
	global_load_b32 v6, v[6:7], off offset:24                  // 000000005ECC: EE05007C 00000006 00001806
	s_wait_xcnt 0x0                                            // 000000005ED8: BFC50000
	v_mov_b32_e32 v7, 0                                        // 000000005EDC: 7E0E0280
	s_wait_loadcnt 0x0                                         // 000000005EE0: BFC00000
	v_readfirstlane_b32 s4, v6                                 // 000000005EE4: 7E080506
	global_wb scope:SCOPE_SYS                                  // 000000005EE8: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000005EF4: BFC10000
	global_store_b64 v[8:9], v[6:7], off scope:SCOPE_SYS       // 000000005EF8: EE06C07C 030C0000 00000008
	s_and_b32 m0, s4, 0xffffff                                 // 000000005F04: 8B7DFF04 00FFFFFF
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000005F0C: BFB60001
	s_wait_xcnt 0x0                                            // 000000005F10: BFC50000
	s_or_b32 exec_lo, exec_lo, s1                              // 000000005F14: 8C7E017E
	v_add_nc_u64_e32 v[6:7], v[12:13], v[0:1]                  // 000000005F18: 500C010C
	s_branch 10                                                // 000000005F1C: BFA0000A <print+0x3f48>
	s_wait_xcnt 0x0                                            // 000000005F20: BFC50000
	s_or_b32 exec_lo, exec_lo, s1                              // 000000005F24: 8C7E017E
	s_delay_alu instid0(VALU_DEP_1)                            // 000000005F28: BF870001
	v_readfirstlane_b32 s1, v1                                 // 000000005F2C: 7E020501
	s_cmp_eq_u32 s1, 0                                         // 000000005F30: BF068001
	s_cbranch_scc1 3                                           // 000000005F34: BFA20003 <print+0x3f44>
	s_sleep 1                                                  // 000000005F38: BF830001
	s_cbranch_execnz 2                                         // 000000005F3C: BFA60002 <print+0x3f48>
	s_branch 13                                                // 000000005F40: BFA0000D <print+0x3f78>
	s_branch 12                                                // 000000005F44: BFA0000C <print+0x3f78>
	v_mov_b32_e32 v1, 1                                        // 000000005F48: 7E020281
	s_and_saveexec_b32 s1, s0                                  // 000000005F4C: BE812000
	s_cbranch_execz 65523                                      // 000000005F50: BFA5FFF3 <print+0x3f20>
	global_load_b32 v1, v[2:3], off offset:20 scope:SCOPE_SYS  // 000000005F54: EE05007C 000C0001 00001402
	s_wait_loadcnt 0x0                                         // 000000005F60: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000005F64: EE0AC07C 000C0000 00000000
	v_and_b32_e32 v1, 1, v1                                    // 000000005F70: 36020281
	s_branch 65514                                             // 000000005F74: BFA0FFEA <print+0x3f20>
	global_load_b64 v[6:7], v[6:7], off                        // 000000005F78: EE05407C 00000006 00000006
	s_wait_xcnt 0x0                                            // 000000005F84: BFC50000
	s_and_saveexec_b32 s4, s0                                  // 000000005F88: BE842000
	s_cbranch_execz 63                                         // 000000005F8C: BFA5003F <print+0x408c>
	v_mov_b32_e32 v1, 0                                        // 000000005F90: 7E020280
	s_clause 0x2                                               // 000000005F94: BF850002
	global_load_b64 v[2:3], v1, s[8:9] offset:40               // 000000005F98: EE054008 00000002 00002801
	global_load_b64 v[12:13], v1, s[8:9] offset:24 scope:SCOPE_SYS// 000000005FA4: EE054008 000C000C 00001801
	global_load_b64 v[8:9], v1, s[8:9]                         // 000000005FB0: EE054008 00000008 00000001
	s_wait_loadcnt 0x2                                         // 000000005FBC: BFC00002
	v_readfirstlane_b32 s10, v2                                // 000000005FC0: 7E140502
	v_readfirstlane_b32 s11, v3                                // 000000005FC4: 7E160503
	s_add_nc_u64 s[0:1], s[10:11], 1                           // 000000005FC8: A980810A
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 000000005FCC: BF870499
	s_add_nc_u64 s[2:3], s[0:1], s[2:3]                        // 000000005FD0: A9820200
	s_cmp_eq_u64 s[2:3], 0                                     // 000000005FD4: BF108002
	s_cselect_b32 s1, s1, s3                                   // 000000005FD8: 98010301
	s_cselect_b32 s0, s0, s2                                   // 000000005FDC: 98000200
	v_mov_b32_e32 v11, s1                                      // 000000005FE0: 7E160201
	s_and_b64 s[2:3], s[0:1], s[10:11]                         // 000000005FE4: 8B820A00
	v_mov_b32_e32 v10, s0                                      // 000000005FE8: 7E140200
	s_mul_u64 s[2:3], s[2:3], 24                               // 000000005FEC: AA829802
	s_wait_loadcnt 0x0                                         // 000000005FF0: BFC00000
	v_add_nc_u64_e32 v[2:3], s[2:3], v[8:9]                    // 000000005FF4: 50041002
	global_store_b64 v[2:3], v[12:13], off                     // 000000005FF8: EE06C07C 06000000 00000002
	global_wb scope:SCOPE_SYS                                  // 000000006004: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000006010: BFC10000
	s_wait_xcnt 0x0                                            // 000000006014: BFC50000
	global_atomic_cmpswap_b64 v[10:11], v1, v[10:13], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000006018: EE108008 051C000A 00001801
	s_wait_loadcnt 0x0                                         // 000000006024: BFC00000
	v_cmp_ne_u64_e32 vcc_lo, v[10:11], v[12:13]                // 000000006028: 7CBA190A
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 00000000602C: 8B7E6A7E
	s_cbranch_execz 22                                         // 000000006030: BFA50016 <print+0x408c>
	s_mov_b32 s2, 0                                            // 000000006034: BE820080
	v_dual_mov_b32 v8, s0 :: v_dual_mov_b32 v9, s1             // 000000006038: CA100000 08080001
	s_sleep 1                                                  // 000000006040: BF830001
	global_store_b64 v[2:3], v[10:11], off                     // 000000006044: EE06C07C 05000000 00000002
	global_wb scope:SCOPE_SYS                                  // 000000006050: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000605C: BFC10000
	s_wait_xcnt 0x0                                            // 000000006060: BFC50000
	global_atomic_cmpswap_b64 v[8:9], v1, v[8:11], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000006064: EE108008 041C0008 00001801
	s_wait_loadcnt 0x0                                         // 000000006070: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[8:9], v[10:11]                  // 000000006074: 7CB41508
	v_mov_b64_e32 v[10:11], v[8:9]                             // 000000006078: 7E143B08
	s_or_b32 s2, vcc_lo, s2                                    // 00000000607C: 8C02026A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000006080: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s2                        // 000000006084: 917E027E
	s_cbranch_execnz 65515                                     // 000000006088: BFA6FFEB <print+0x4038>
	s_or_b32 exec_lo, exec_lo, s4                              // 00000000608C: 8C7E047E
	v_readfirstlane_b32 s0, v36                                // 000000006090: 7E000524
	v_mov_b64_e32 v[2:3], 0                                    // 000000006094: 7E043A80
	s_delay_alu instid0(VALU_DEP_2)                            // 000000006098: BF870002
	v_cmp_eq_u32_e64 s0, s0, v36                               // 00000000609C: D44A0000 00024800
	s_and_saveexec_b32 s1, s0                                  // 0000000060A4: BE812000
	s_cbranch_execz 79                                         // 0000000060A8: BFA5004F <print+0x41e8>
	v_mov_b32_e32 v1, 0                                        // 0000000060AC: 7E020280
	s_mov_b32 s2, exec_lo                                      // 0000000060B0: BE82007E
	global_load_b64 v[10:11], v1, s[8:9] offset:24 scope:SCOPE_SYS// 0000000060B4: EE054008 000C000A 00001801
	s_wait_loadcnt 0x0                                         // 0000000060C0: BFC00000
	global_inv scope:SCOPE_SYS                                 // 0000000060C4: EE0AC07C 000C0000 00000000
	s_clause 0x1                                               // 0000000060D0: BF850001
	global_load_b64 v[2:3], v1, s[8:9] offset:40               // 0000000060D4: EE054008 00000002 00002801
	global_load_b64 v[8:9], v1, s[8:9]                         // 0000000060E0: EE054008 00000008 00000001
	s_wait_loadcnt 0x1                                         // 0000000060EC: BFC00001
	v_and_b32_e32 v2, v2, v10                                  // 0000000060F0: 36041502
	v_and_b32_e32 v3, v3, v11                                  // 0000000060F4: 36061703
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 0000000060F8: BF8700A1
	v_mul_u64_e32 v[2:3], 24, v[2:3]                           // 0000000060FC: 54040498
	s_wait_loadcnt 0x0                                         // 000000006100: BFC00000
	v_add_nc_u64_e32 v[2:3], v[8:9], v[2:3]                    // 000000006104: 50040508
	global_load_b64 v[8:9], v[2:3], off scope:SCOPE_SYS        // 000000006108: EE05407C 000C0008 00000002
	s_wait_xcnt 0x0                                            // 000000006114: BFC50000
	s_wait_loadcnt 0x0                                         // 000000006118: BFC00000
	global_atomic_cmpswap_b64 v[2:3], v1, v[8:11], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000611C: EE108008 041C0002 00001801
	s_wait_loadcnt 0x0                                         // 000000006128: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000612C: EE0AC07C 000C0000 00000000
	s_wait_xcnt 0x0                                            // 000000006138: BFC50000
	v_cmpx_ne_u64_e64 v[2:3], v[10:11]                         // 00000000613C: D4DD007E 00021502
	s_cbranch_execz 38                                         // 000000006144: BFA50026 <print+0x41e0>
	s_mov_b32 s3, 0                                            // 000000006148: BE830080
	s_sleep 1                                                  // 00000000614C: BF830001
	s_clause 0x1                                               // 000000006150: BF850001
	global_load_b64 v[8:9], v1, s[8:9] offset:40               // 000000006154: EE054008 00000008 00002801
	global_load_b64 v[12:13], v1, s[8:9]                       // 000000006160: EE054008 0000000C 00000001
	v_mov_b64_e32 v[10:11], v[2:3]                             // 00000000616C: 7E143B02
	s_wait_loadcnt 0x1                                         // 000000006170: BFC00001
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000006174: BF870111
	v_and_b32_e32 v2, v8, v10                                  // 000000006178: 36041508
	v_and_b32_e32 v8, v9, v11                                  // 00000000617C: 36101709
	s_wait_loadcnt 0x0                                         // 000000006180: BFC00000
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000006184: BF870092
	v_mad_nc_u64_u32 v[2:3], v2, 24, v[12:13]                  // 000000006188: D6FA0002 04313102
	v_mad_u32 v3, v8, 24, v3                                   // 000000006190: D6350003 040D3108
	global_load_b64 v[8:9], v[2:3], off scope:SCOPE_SYS        // 000000006198: EE05407C 000C0008 00000002
	s_wait_xcnt 0x0                                            // 0000000061A4: BFC50000
	s_wait_loadcnt 0x0                                         // 0000000061A8: BFC00000
	global_atomic_cmpswap_b64 v[2:3], v1, v[8:11], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 0000000061AC: EE108008 041C0002 00001801
	s_wait_loadcnt 0x0                                         // 0000000061B8: BFC00000
	global_inv scope:SCOPE_SYS                                 // 0000000061BC: EE0AC07C 000C0000 00000000
	v_cmp_eq_u64_e32 vcc_lo, v[2:3], v[10:11]                  // 0000000061C8: 7CB41502
	s_or_b32 s3, vcc_lo, s3                                    // 0000000061CC: 8C03036A
	s_wait_xcnt 0x0                                            // 0000000061D0: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s3                        // 0000000061D4: 917E037E
	s_cbranch_execnz 65500                                     // 0000000061D8: BFA6FFDC <print+0x414c>
	s_or_b32 exec_lo, exec_lo, s3                              // 0000000061DC: 8C7E037E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000061E0: BF870009
	s_or_b32 exec_lo, exec_lo, s2                              // 0000000061E4: 8C7E027E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000061E8: BF870009
	s_or_b32 exec_lo, exec_lo, s1                              // 0000000061EC: 8C7E017E
	v_readfirstlane_b32 s2, v2                                 // 0000000061F0: 7E040502
	v_mov_b32_e32 v1, 0                                        // 0000000061F4: 7E020280
	v_readfirstlane_b32 s3, v3                                 // 0000000061F8: 7E060503
	s_mov_b32 s1, exec_lo                                      // 0000000061FC: BE81007E
	s_clause 0x1                                               // 000000006200: BF850001
	global_load_b64 v[8:9], v1, s[8:9] offset:40               // 000000006204: EE054008 00000008 00002801
	global_load_b128 v[10:13], v1, s[8:9]                      // 000000006210: EE05C008 0000000A 00000001
	s_wait_loadcnt 0x1                                         // 00000000621C: BFC00001
	v_and_b32_e32 v8, s2, v8                                   // 000000006220: 36101002
	v_and_b32_e32 v9, s3, v9                                   // 000000006224: 36121203
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000006228: BF8700A1
	v_mul_u64_e32 v[2:3], 24, v[8:9]                           // 00000000622C: 54041098
	s_wait_loadcnt 0x0                                         // 000000006230: BFC00000
	v_add_nc_u64_e32 v[2:3], v[10:11], v[2:3]                  // 000000006234: 5004050A
	s_wait_xcnt 0x0                                            // 000000006238: BFC50000
	s_and_saveexec_b32 s4, s0                                  // 00000000623C: BE842000
	s_cbranch_execz 8                                          // 000000006240: BFA50008 <print+0x4264>
	v_mov_b64_e32 v[16:17], lit64(0x100000002)                 // 000000006244: 7E203AFE 00000002 00000001
	v_dual_mov_b32 v14, s1 :: v_dual_mov_b32 v15, v1           // 000000006250: CA100001 0E0E0101
	global_store_b128 v[2:3], v[14:17], off offset:8           // 000000006258: EE07407C 07000000 00000802
	s_wait_xcnt 0x0                                            // 000000006264: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 000000006268: 8C7E047E
	v_lshlrev_b64_e32 v[8:9], 12, v[8:9]                       // 00000000626C: 3E10108C
	s_mov_b32 s12, 0                                           // 000000006270: BE8C0080
	v_and_or_b32 v6, 0xffffff1f, v6, 32                        // 000000006274: D6570006 02820CFF FFFFFF1F
	s_mov_b32 s14, s12                                         // 000000006280: BE8E000C
	s_mov_b32 s15, s12                                         // 000000006284: BE8F000C
	s_mov_b32 s13, s12                                         // 000000006288: BE8D000C
	v_mov_b64_e32 v[16:17], s[14:15]                           // 00000000628C: 7E203A0E
	v_add_nc_u64_e32 v[12:13], v[12:13], v[8:9]                // 000000006290: 5018110C
	v_mov_b64_e32 v[14:15], s[12:13]                           // 000000006294: 7E1C3A0C
	v_dual_mov_b32 v8, 4 :: v_dual_mov_b32 v9, v1              // 000000006298: CA100084 08080101
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_4)// 0000000062A0: BF870213
	v_readfirstlane_b32 s4, v12                                // 0000000062A4: 7E08050C
	v_readfirstlane_b32 s5, v13                                // 0000000062A8: 7E0A050D
	s_clause 0x3                                               // 0000000062AC: BF850003
	global_store_b128 v0, v[6:9], s[4:5]                       // 0000000062B0: EE074004 03000000 00000000
	global_store_b128 v0, v[14:17], s[4:5] offset:16           // 0000000062BC: EE074004 07000000 00001000
	global_store_b128 v0, v[14:17], s[4:5] offset:32           // 0000000062C8: EE074004 07000000 00002000
	global_store_b128 v0, v[14:17], s[4:5] offset:48           // 0000000062D4: EE074004 07000000 00003000
	s_wait_xcnt 0x0                                            // 0000000062E0: BFC50000
	s_and_saveexec_b32 s1, s0                                  // 0000000062E4: BE812000
	s_cbranch_execz 104                                        // 0000000062E8: BFA50068 <print+0x448c>
	v_dual_mov_b32 v14, 0 :: v_dual_mov_b32 v17, s3            // 0000000062EC: CA100080 0E100003
	s_mov_b32 s4, exec_lo                                      // 0000000062F4: BE84007E
	s_clause 0x1                                               // 0000000062F8: BF850001
	global_load_b64 v[18:19], v14, s[8:9] offset:32 scope:SCOPE_SYS// 0000000062FC: EE054008 000C0012 0000200E
	global_load_b64 v[6:7], v14, s[8:9] offset:40              // 000000006308: EE054008 00000006 0000280E
	s_wait_loadcnt 0x0                                         // 000000006314: BFC00000
	v_dual_mov_b32 v16, s2 :: v_dual_bitop2_b32 v7, s3, v7 bitop3:0x40// 000000006318: CF212002 00000003 07400710
	v_and_b32_e32 v6, s2, v6                                   // 000000006324: 360C0C02
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000006328: BF870091
	v_mul_u64_e32 v[6:7], 24, v[6:7]                           // 00000000632C: 540C0C98
	v_add_nc_u64_e32 v[10:11], v[10:11], v[6:7]                // 000000006330: 50140D0A
	global_store_b64 v[10:11], v[18:19], off                   // 000000006334: EE06C07C 09000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 000000006340: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000634C: BFC10000
	s_wait_xcnt 0x0                                            // 000000006350: BFC50000
	global_atomic_cmpswap_b64 v[8:9], v14, v[16:19], s[8:9] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000006354: EE108008 081C0008 0000200E
	s_wait_loadcnt 0x0                                         // 000000006360: BFC00000
	v_cmpx_ne_u64_e64 v[8:9], v[18:19]                         // 000000006364: D4DD007E 00022508
	s_cbranch_execz 22                                         // 00000000636C: BFA50016 <print+0x43c8>
	s_mov_b32 s5, 0                                            // 000000006370: BE850080
	v_dual_mov_b32 v6, s2 :: v_dual_mov_b32 v7, s3             // 000000006374: CA100002 06060003
	s_sleep 1                                                  // 00000000637C: BF830001
	global_store_b64 v[10:11], v[8:9], off                     // 000000006380: EE06C07C 04000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 00000000638C: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000006398: BFC10000
	s_wait_xcnt 0x0                                            // 00000000639C: BFC50000
	global_atomic_cmpswap_b64 v[6:7], v14, v[6:9], s[8:9] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 0000000063A0: EE108008 031C0006 0000200E
	s_wait_loadcnt 0x0                                         // 0000000063AC: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[6:7], v[8:9]                    // 0000000063B0: 7CB41106
	v_mov_b64_e32 v[8:9], v[6:7]                               // 0000000063B4: 7E103B06
	s_or_b32 s5, vcc_lo, s5                                    // 0000000063B8: 8C05056A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000063BC: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s5                        // 0000000063C0: 917E057E
	s_cbranch_execnz 65515                                     // 0000000063C4: BFA6FFEB <print+0x4374>
	s_or_b32 exec_lo, exec_lo, s4                              // 0000000063C8: 8C7E047E
	v_mov_b32_e32 v9, 0                                        // 0000000063CC: 7E120280
	s_mov_b32 s5, exec_lo                                      // 0000000063D0: BE85007E
	s_mov_b32 s4, exec_lo                                      // 0000000063D4: BE84007E
	v_mbcnt_lo_u32_b32 v8, s5, 0                               // 0000000063D8: D71F0008 00010005
	global_load_b64 v[6:7], v9, s[8:9] offset:16               // 0000000063E0: EE054008 00000006 00001009
	s_wait_xcnt 0x0                                            // 0000000063EC: BFC50000
	v_cmpx_eq_u32_e32 0, v8                                    // 0000000063F0: 7D941080
	s_cbranch_execz 11                                         // 0000000063F4: BFA5000B <print+0x4424>
	s_bcnt1_i32_b32 s5, s5                                     // 0000000063F8: BE851805
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000063FC: BF870009
	v_mov_b32_e32 v8, s5                                       // 000000006400: 7E100205
	global_wb scope:SCOPE_SYS                                  // 000000006404: EE0B007C 000C0000 00000000
	s_wait_loadcnt 0x0                                         // 000000006410: BFC00000
	s_wait_storecnt 0x0                                        // 000000006414: BFC10000
	global_atomic_add_u64 v[6:7], v[8:9], off offset:8 scope:SCOPE_SYS// 000000006418: EE10C07C 040C0000 00000806
	s_wait_xcnt 0x0                                            // 000000006424: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 000000006428: 8C7E047E
	s_wait_loadcnt 0x0                                         // 00000000642C: BFC00000
	global_load_b64 v[8:9], v[6:7], off offset:16              // 000000006430: EE05407C 00000008 00001006
	s_wait_loadcnt 0x0                                         // 00000000643C: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, 0, v[8:9]                         // 000000006440: 7CB41080
	s_cbranch_vccnz 17                                         // 000000006444: BFA40011 <print+0x448c>
	global_load_b32 v6, v[6:7], off offset:24                  // 000000006448: EE05007C 00000006 00001806
	s_wait_xcnt 0x0                                            // 000000006454: BFC50000
	v_mov_b32_e32 v7, 0                                        // 000000006458: 7E0E0280
	s_wait_loadcnt 0x0                                         // 00000000645C: BFC00000
	v_readfirstlane_b32 s4, v6                                 // 000000006460: 7E080506
	global_wb scope:SCOPE_SYS                                  // 000000006464: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000006470: BFC10000
	global_store_b64 v[8:9], v[6:7], off scope:SCOPE_SYS       // 000000006474: EE06C07C 030C0000 00000008
	s_and_b32 m0, s4, 0xffffff                                 // 000000006480: 8B7DFF04 00FFFFFF
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000006488: BFB60001
	s_wait_xcnt 0x0                                            // 00000000648C: BFC50000
	s_or_b32 exec_lo, exec_lo, s1                              // 000000006490: 8C7E017E
	v_add_nc_u64_e32 v[6:7], v[12:13], v[0:1]                  // 000000006494: 500C010C
	s_branch 10                                                // 000000006498: BFA0000A <print+0x44c4>
	s_wait_xcnt 0x0                                            // 00000000649C: BFC50000
	s_or_b32 exec_lo, exec_lo, s1                              // 0000000064A0: 8C7E017E
	s_delay_alu instid0(VALU_DEP_1)                            // 0000000064A4: BF870001
	v_readfirstlane_b32 s1, v1                                 // 0000000064A8: 7E020501
	s_cmp_eq_u32 s1, 0                                         // 0000000064AC: BF068001
	s_cbranch_scc1 3                                           // 0000000064B0: BFA20003 <print+0x44c0>
	s_sleep 1                                                  // 0000000064B4: BF830001
	s_cbranch_execnz 2                                         // 0000000064B8: BFA60002 <print+0x44c4>
	s_branch 13                                                // 0000000064BC: BFA0000D <print+0x44f4>
	s_branch 12                                                // 0000000064C0: BFA0000C <print+0x44f4>
	v_mov_b32_e32 v1, 1                                        // 0000000064C4: 7E020281
	s_and_saveexec_b32 s1, s0                                  // 0000000064C8: BE812000
	s_cbranch_execz 65523                                      // 0000000064CC: BFA5FFF3 <print+0x449c>
	global_load_b32 v1, v[2:3], off offset:20 scope:SCOPE_SYS  // 0000000064D0: EE05007C 000C0001 00001402
	s_wait_loadcnt 0x0                                         // 0000000064DC: BFC00000
	global_inv scope:SCOPE_SYS                                 // 0000000064E0: EE0AC07C 000C0000 00000000
	v_and_b32_e32 v1, 1, v1                                    // 0000000064EC: 36020281
	s_branch 65514                                             // 0000000064F0: BFA0FFEA <print+0x449c>
	global_load_b64 v[2:3], v[6:7], off                        // 0000000064F4: EE05407C 00000002 00000006
	s_wait_xcnt 0x0                                            // 000000006500: BFC50000
	s_and_saveexec_b32 s4, s0                                  // 000000006504: BE842000
	s_cbranch_execz 63                                         // 000000006508: BFA5003F <print+0x4608>
	v_mov_b32_e32 v1, 0                                        // 00000000650C: 7E020280
	s_clause 0x2                                               // 000000006510: BF850002
	global_load_b64 v[6:7], v1, s[8:9] offset:40               // 000000006514: EE054008 00000006 00002801
	global_load_b64 v[14:15], v1, s[8:9] offset:24 scope:SCOPE_SYS// 000000006520: EE054008 000C000E 00001801
	global_load_b64 v[8:9], v1, s[8:9]                         // 00000000652C: EE054008 00000008 00000001
	s_wait_loadcnt 0x2                                         // 000000006538: BFC00002
	v_readfirstlane_b32 s10, v6                                // 00000000653C: 7E140506
	v_readfirstlane_b32 s11, v7                                // 000000006540: 7E160507
	s_add_nc_u64 s[0:1], s[10:11], 1                           // 000000006544: A980810A
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 000000006548: BF870499
	s_add_nc_u64 s[2:3], s[0:1], s[2:3]                        // 00000000654C: A9820200
	s_cmp_eq_u64 s[2:3], 0                                     // 000000006550: BF108002
	s_cselect_b32 s1, s1, s3                                   // 000000006554: 98010301
	s_cselect_b32 s0, s0, s2                                   // 000000006558: 98000200
	v_mov_b32_e32 v13, s1                                      // 00000000655C: 7E1A0201
	s_and_b64 s[2:3], s[0:1], s[10:11]                         // 000000006560: 8B820A00
	v_mov_b32_e32 v12, s0                                      // 000000006564: 7E180200
	s_mul_u64 s[2:3], s[2:3], 24                               // 000000006568: AA829802
	s_wait_loadcnt 0x0                                         // 00000000656C: BFC00000
	v_add_nc_u64_e32 v[10:11], s[2:3], v[8:9]                  // 000000006570: 50141002
	global_store_b64 v[10:11], v[14:15], off                   // 000000006574: EE06C07C 07000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 000000006580: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000658C: BFC10000
	s_wait_xcnt 0x0                                            // 000000006590: BFC50000
	global_atomic_cmpswap_b64 v[8:9], v1, v[12:15], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000006594: EE108008 061C0008 00001801
	s_wait_loadcnt 0x0                                         // 0000000065A0: BFC00000
	v_cmp_ne_u64_e32 vcc_lo, v[8:9], v[14:15]                  // 0000000065A4: 7CBA1D08
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 0000000065A8: 8B7E6A7E
	s_cbranch_execz 22                                         // 0000000065AC: BFA50016 <print+0x4608>
	s_mov_b32 s2, 0                                            // 0000000065B0: BE820080
	v_dual_mov_b32 v6, s0 :: v_dual_mov_b32 v7, s1             // 0000000065B4: CA100000 06060001
	s_sleep 1                                                  // 0000000065BC: BF830001
	global_store_b64 v[10:11], v[8:9], off                     // 0000000065C0: EE06C07C 04000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 0000000065CC: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 0000000065D8: BFC10000
	s_wait_xcnt 0x0                                            // 0000000065DC: BFC50000
	global_atomic_cmpswap_b64 v[6:7], v1, v[6:9], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 0000000065E0: EE108008 031C0006 00001801
	s_wait_loadcnt 0x0                                         // 0000000065EC: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[6:7], v[8:9]                    // 0000000065F0: 7CB41106
	v_mov_b64_e32 v[8:9], v[6:7]                               // 0000000065F4: 7E103B06
	s_or_b32 s2, vcc_lo, s2                                    // 0000000065F8: 8C02026A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000065FC: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s2                        // 000000006600: 917E027E
	s_cbranch_execnz 65515                                     // 000000006604: BFA6FFEB <print+0x45b4>
	s_or_b32 exec_lo, exec_lo, s4                              // 000000006608: 8C7E047E
	v_readfirstlane_b32 s0, v36                                // 00000000660C: 7E000524
	v_mov_b64_e32 v[10:11], 0                                  // 000000006610: 7E143A80
	s_delay_alu instid0(VALU_DEP_2)                            // 000000006614: BF870002
	v_cmp_eq_u32_e64 s0, s0, v36                               // 000000006618: D44A0000 00024800
	s_and_saveexec_b32 s1, s0                                  // 000000006620: BE812000
	s_cbranch_execz 79                                         // 000000006624: BFA5004F <print+0x4764>
	v_mov_b32_e32 v1, 0                                        // 000000006628: 7E020280
	s_mov_b32 s2, exec_lo                                      // 00000000662C: BE82007E
	global_load_b64 v[8:9], v1, s[8:9] offset:24 scope:SCOPE_SYS// 000000006630: EE054008 000C0008 00001801
	s_wait_loadcnt 0x0                                         // 00000000663C: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000006640: EE0AC07C 000C0000 00000000
	s_clause 0x1                                               // 00000000664C: BF850001
	global_load_b64 v[6:7], v1, s[8:9] offset:40               // 000000006650: EE054008 00000006 00002801
	global_load_b64 v[10:11], v1, s[8:9]                       // 00000000665C: EE054008 0000000A 00000001
	s_wait_loadcnt 0x1                                         // 000000006668: BFC00001
	v_and_b32_e32 v6, v6, v8                                   // 00000000666C: 360C1106
	v_and_b32_e32 v7, v7, v9                                   // 000000006670: 360E1307
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000006674: BF8700A1
	v_mul_u64_e32 v[6:7], 24, v[6:7]                           // 000000006678: 540C0C98
	s_wait_loadcnt 0x0                                         // 00000000667C: BFC00000
	v_add_nc_u64_e32 v[6:7], v[10:11], v[6:7]                  // 000000006680: 500C0D0A
	global_load_b64 v[6:7], v[6:7], off scope:SCOPE_SYS        // 000000006684: EE05407C 000C0006 00000006
	s_wait_xcnt 0x0                                            // 000000006690: BFC50000
	s_wait_loadcnt 0x0                                         // 000000006694: BFC00000
	global_atomic_cmpswap_b64 v[10:11], v1, v[6:9], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000006698: EE108008 031C000A 00001801
	s_wait_loadcnt 0x0                                         // 0000000066A4: BFC00000
	global_inv scope:SCOPE_SYS                                 // 0000000066A8: EE0AC07C 000C0000 00000000
	s_wait_xcnt 0x0                                            // 0000000066B4: BFC50000
	v_cmpx_ne_u64_e64 v[10:11], v[8:9]                         // 0000000066B8: D4DD007E 0002110A
	s_cbranch_execz 38                                         // 0000000066C0: BFA50026 <print+0x475c>
	s_mov_b32 s3, 0                                            // 0000000066C4: BE830080
	s_sleep 1                                                  // 0000000066C8: BF830001
	s_clause 0x1                                               // 0000000066CC: BF850001
	global_load_b64 v[6:7], v1, s[8:9] offset:40               // 0000000066D0: EE054008 00000006 00002801
	global_load_b64 v[12:13], v1, s[8:9]                       // 0000000066DC: EE054008 0000000C 00000001
	v_mov_b64_e32 v[8:9], v[10:11]                             // 0000000066E8: 7E103B0A
	s_wait_loadcnt 0x1                                         // 0000000066EC: BFC00001
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 0000000066F0: BF8700A1
	v_and_b32_e32 v6, v6, v8                                   // 0000000066F4: 360C1106
	s_wait_loadcnt 0x0                                         // 0000000066F8: BFC00000
	v_mad_nc_u64_u32 v[10:11], v6, 24, v[12:13]                // 0000000066FC: D6FA000A 04313106
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000006704: BF870093
	v_and_b32_e32 v6, v7, v9                                   // 000000006708: 360C1307
	v_mad_u32 v11, v6, 24, v11                                 // 00000000670C: D635000B 042D3106
	global_load_b64 v[6:7], v[10:11], off scope:SCOPE_SYS      // 000000006714: EE05407C 000C0006 0000000A
	s_wait_xcnt 0x0                                            // 000000006720: BFC50000
	s_wait_loadcnt 0x0                                         // 000000006724: BFC00000
	global_atomic_cmpswap_b64 v[10:11], v1, v[6:9], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000006728: EE108008 031C000A 00001801
	s_wait_loadcnt 0x0                                         // 000000006734: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000006738: EE0AC07C 000C0000 00000000
	v_cmp_eq_u64_e32 vcc_lo, v[10:11], v[8:9]                  // 000000006744: 7CB4110A
	s_or_b32 s3, vcc_lo, s3                                    // 000000006748: 8C03036A
	s_wait_xcnt 0x0                                            // 00000000674C: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s3                        // 000000006750: 917E037E
	s_cbranch_execnz 65500                                     // 000000006754: BFA6FFDC <print+0x46c8>
	s_or_b32 exec_lo, exec_lo, s3                              // 000000006758: 8C7E037E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000675C: BF870009
	s_or_b32 exec_lo, exec_lo, s2                              // 000000006760: 8C7E027E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000006764: BF870009
	s_or_b32 exec_lo, exec_lo, s1                              // 000000006768: 8C7E017E
	v_readfirstlane_b32 s2, v10                                // 00000000676C: 7E04050A
	v_mov_b32_e32 v1, 0                                        // 000000006770: 7E020280
	v_readfirstlane_b32 s3, v11                                // 000000006774: 7E06050B
	s_mov_b32 s1, exec_lo                                      // 000000006778: BE81007E
	s_clause 0x1                                               // 00000000677C: BF850001
	global_load_b64 v[12:13], v1, s[8:9] offset:40             // 000000006780: EE054008 0000000C 00002801
	global_load_b128 v[6:9], v1, s[8:9]                        // 00000000678C: EE05C008 00000006 00000001
	s_wait_loadcnt 0x1                                         // 000000006798: BFC00001
	v_and_b32_e32 v12, s2, v12                                 // 00000000679C: 36181802
	v_and_b32_e32 v13, s3, v13                                 // 0000000067A0: 361A1A03
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 0000000067A4: BF8700A1
	v_mul_u64_e32 v[10:11], 24, v[12:13]                       // 0000000067A8: 54141898
	s_wait_loadcnt 0x0                                         // 0000000067AC: BFC00000
	v_add_nc_u64_e32 v[10:11], v[6:7], v[10:11]                // 0000000067B0: 50141506
	s_wait_xcnt 0x0                                            // 0000000067B4: BFC50000
	s_and_saveexec_b32 s4, s0                                  // 0000000067B8: BE842000
	s_cbranch_execz 8                                          // 0000000067BC: BFA50008 <print+0x47e0>
	v_mov_b64_e32 v[16:17], lit64(0x100000002)                 // 0000000067C0: 7E203AFE 00000002 00000001
	v_dual_mov_b32 v14, s1 :: v_dual_mov_b32 v15, v1           // 0000000067CC: CA100001 0E0E0101
	global_store_b128 v[10:11], v[14:17], off offset:8         // 0000000067D4: EE07407C 07000000 0000080A
	s_wait_xcnt 0x0                                            // 0000000067E0: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 0000000067E4: 8C7E047E
	v_lshlrev_b64_e32 v[12:13], 12, v[12:13]                   // 0000000067E8: 3E18188C
	s_mov_b32 s12, 0                                           // 0000000067EC: BE8C0080
	v_and_or_b32 v2, 0xffffff1f, v2, 32                        // 0000000067F0: D6570002 028204FF FFFFFF1F
	s_mov_b32 s13, s12                                         // 0000000067FC: BE8D000C
	s_mov_b32 s14, s12                                         // 000000006800: BE8E000C
	s_mov_b32 s15, s12                                         // 000000006804: BE8F000C
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 000000006808: BF8701B2
	v_add_nc_u64_e32 v[8:9], v[8:9], v[12:13]                  // 00000000680C: 50101908
	v_mov_b64_e32 v[12:13], s[12:13]                           // 000000006810: 7E183A0C
	v_mov_b64_e32 v[14:15], s[14:15]                           // 000000006814: 7E1C3A0E
	v_readfirstlane_b32 s4, v8                                 // 000000006818: 7E080508
	s_delay_alu instid0(VALU_DEP_4)                            // 00000000681C: BF870004
	v_readfirstlane_b32 s5, v9                                 // 000000006820: 7E0A0509
	s_clause 0x3                                               // 000000006824: BF850003
	global_store_b128 v0, v[2:5], s[4:5]                       // 000000006828: EE074004 01000000 00000000
	global_store_b128 v0, v[12:15], s[4:5] offset:16           // 000000006834: EE074004 06000000 00001000
	global_store_b128 v0, v[12:15], s[4:5] offset:32           // 000000006840: EE074004 06000000 00002000
	global_store_b128 v0, v[12:15], s[4:5] offset:48           // 00000000684C: EE074004 06000000 00003000
	s_wait_xcnt 0x0                                            // 000000006858: BFC50000
	s_and_saveexec_b32 s1, s0                                  // 00000000685C: BE812000
	s_cbranch_execz 104                                        // 000000006860: BFA50068 <print+0x4a04>
	v_dual_mov_b32 v12, 0 :: v_dual_mov_b32 v15, s3            // 000000006864: CA100080 0C0E0003
	s_mov_b32 s4, exec_lo                                      // 00000000686C: BE84007E
	s_clause 0x1                                               // 000000006870: BF850001
	global_load_b64 v[16:17], v12, s[8:9] offset:32 scope:SCOPE_SYS// 000000006874: EE054008 000C0010 0000200C
	global_load_b64 v[2:3], v12, s[8:9] offset:40              // 000000006880: EE054008 00000002 0000280C
	s_wait_loadcnt 0x0                                         // 00000000688C: BFC00000
	v_dual_mov_b32 v14, s2 :: v_dual_bitop2_b32 v3, s3, v3 bitop3:0x40// 000000006890: CF212002 00000003 0340030E
	v_and_b32_e32 v2, s2, v2                                   // 00000000689C: 36040402
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000068A0: BF870091
	v_mul_u64_e32 v[2:3], 24, v[2:3]                           // 0000000068A4: 54040498
	v_add_nc_u64_e32 v[6:7], v[6:7], v[2:3]                    // 0000000068A8: 500C0506
	global_store_b64 v[6:7], v[16:17], off                     // 0000000068AC: EE06C07C 08000000 00000006
	global_wb scope:SCOPE_SYS                                  // 0000000068B8: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 0000000068C4: BFC10000
	s_wait_xcnt 0x0                                            // 0000000068C8: BFC50000
	global_atomic_cmpswap_b64 v[4:5], v12, v[14:17], s[8:9] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 0000000068CC: EE108008 071C0004 0000200C
	s_wait_loadcnt 0x0                                         // 0000000068D8: BFC00000
	v_cmpx_ne_u64_e64 v[4:5], v[16:17]                         // 0000000068DC: D4DD007E 00022104
	s_cbranch_execz 22                                         // 0000000068E4: BFA50016 <print+0x4940>
	s_mov_b32 s5, 0                                            // 0000000068E8: BE850080
	v_dual_mov_b32 v2, s2 :: v_dual_mov_b32 v3, s3             // 0000000068EC: CA100002 02020003
	s_sleep 1                                                  // 0000000068F4: BF830001
	global_store_b64 v[6:7], v[4:5], off                       // 0000000068F8: EE06C07C 02000000 00000006
	global_wb scope:SCOPE_SYS                                  // 000000006904: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000006910: BFC10000
	s_wait_xcnt 0x0                                            // 000000006914: BFC50000
	global_atomic_cmpswap_b64 v[2:3], v12, v[2:5], s[8:9] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000006918: EE108008 011C0002 0000200C
	s_wait_loadcnt 0x0                                         // 000000006924: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[2:3], v[4:5]                    // 000000006928: 7CB40902
	v_mov_b64_e32 v[4:5], v[2:3]                               // 00000000692C: 7E083B02
	s_or_b32 s5, vcc_lo, s5                                    // 000000006930: 8C05056A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000006934: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s5                        // 000000006938: 917E057E
	s_cbranch_execnz 65515                                     // 00000000693C: BFA6FFEB <print+0x48ec>
	s_or_b32 exec_lo, exec_lo, s4                              // 000000006940: 8C7E047E
	v_mov_b32_e32 v5, 0                                        // 000000006944: 7E0A0280
	s_mov_b32 s5, exec_lo                                      // 000000006948: BE85007E
	s_mov_b32 s4, exec_lo                                      // 00000000694C: BE84007E
	v_mbcnt_lo_u32_b32 v4, s5, 0                               // 000000006950: D71F0004 00010005
	global_load_b64 v[2:3], v5, s[8:9] offset:16               // 000000006958: EE054008 00000002 00001005
	s_wait_xcnt 0x0                                            // 000000006964: BFC50000
	v_cmpx_eq_u32_e32 0, v4                                    // 000000006968: 7D940880
	s_cbranch_execz 11                                         // 00000000696C: BFA5000B <print+0x499c>
	s_bcnt1_i32_b32 s5, s5                                     // 000000006970: BE851805
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000006974: BF870009
	v_mov_b32_e32 v4, s5                                       // 000000006978: 7E080205
	global_wb scope:SCOPE_SYS                                  // 00000000697C: EE0B007C 000C0000 00000000
	s_wait_loadcnt 0x0                                         // 000000006988: BFC00000
	s_wait_storecnt 0x0                                        // 00000000698C: BFC10000
	global_atomic_add_u64 v[2:3], v[4:5], off offset:8 scope:SCOPE_SYS// 000000006990: EE10C07C 020C0000 00000802
	s_wait_xcnt 0x0                                            // 00000000699C: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 0000000069A0: 8C7E047E
	s_wait_loadcnt 0x0                                         // 0000000069A4: BFC00000
	global_load_b64 v[4:5], v[2:3], off offset:16              // 0000000069A8: EE05407C 00000004 00001002
	s_wait_loadcnt 0x0                                         // 0000000069B4: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, 0, v[4:5]                         // 0000000069B8: 7CB40880
	s_cbranch_vccnz 17                                         // 0000000069BC: BFA40011 <print+0x4a04>
	global_load_b32 v2, v[2:3], off offset:24                  // 0000000069C0: EE05007C 00000002 00001802
	s_wait_xcnt 0x0                                            // 0000000069CC: BFC50000
	v_mov_b32_e32 v3, 0                                        // 0000000069D0: 7E060280
	s_wait_loadcnt 0x0                                         // 0000000069D4: BFC00000
	v_readfirstlane_b32 s4, v2                                 // 0000000069D8: 7E080502
	global_wb scope:SCOPE_SYS                                  // 0000000069DC: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 0000000069E8: BFC10000
	global_store_b64 v[4:5], v[2:3], off scope:SCOPE_SYS       // 0000000069EC: EE06C07C 010C0000 00000004
	s_and_b32 m0, s4, 0xffffff                                 // 0000000069F8: 8B7DFF04 00FFFFFF
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000006A00: BFB60001
	s_wait_xcnt 0x0                                            // 000000006A04: BFC50000
	s_or_b32 exec_lo, exec_lo, s1                              // 000000006A08: 8C7E017E
	v_add_nc_u64_e32 v[2:3], v[8:9], v[0:1]                    // 000000006A0C: 50040108
	s_branch 10                                                // 000000006A10: BFA0000A <print+0x4a3c>
	s_wait_xcnt 0x0                                            // 000000006A14: BFC50000
	s_or_b32 exec_lo, exec_lo, s1                              // 000000006A18: 8C7E017E
	s_delay_alu instid0(VALU_DEP_1)                            // 000000006A1C: BF870001
	v_readfirstlane_b32 s1, v1                                 // 000000006A20: 7E020501
	s_cmp_eq_u32 s1, 0                                         // 000000006A24: BF068001
	s_cbranch_scc1 3                                           // 000000006A28: BFA20003 <print+0x4a38>
	s_sleep 1                                                  // 000000006A2C: BF830001
	s_cbranch_execnz 2                                         // 000000006A30: BFA60002 <print+0x4a3c>
	s_branch 13                                                // 000000006A34: BFA0000D <print+0x4a6c>
	s_branch 12                                                // 000000006A38: BFA0000C <print+0x4a6c>
	v_mov_b32_e32 v1, 1                                        // 000000006A3C: 7E020281
	s_and_saveexec_b32 s1, s0                                  // 000000006A40: BE812000
	s_cbranch_execz 65523                                      // 000000006A44: BFA5FFF3 <print+0x4a14>
	global_load_b32 v1, v[10:11], off offset:20 scope:SCOPE_SYS// 000000006A48: EE05007C 000C0001 0000140A
	s_wait_loadcnt 0x0                                         // 000000006A54: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000006A58: EE0AC07C 000C0000 00000000
	v_and_b32_e32 v1, 1, v1                                    // 000000006A64: 36020281
	s_branch 65514                                             // 000000006A68: BFA0FFEA <print+0x4a14>
	global_load_b64 v[2:3], v[2:3], off                        // 000000006A6C: EE05407C 00000002 00000002
	s_wait_xcnt 0x0                                            // 000000006A78: BFC50000
	s_and_saveexec_b32 s4, s0                                  // 000000006A7C: BE842000
	s_cbranch_execz 63                                         // 000000006A80: BFA5003F <print+0x4b80>
	v_mov_b32_e32 v1, 0                                        // 000000006A84: 7E020280
	s_clause 0x2                                               // 000000006A88: BF850002
	global_load_b64 v[4:5], v1, s[8:9] offset:40               // 000000006A8C: EE054008 00000004 00002801
	global_load_b64 v[12:13], v1, s[8:9] offset:24 scope:SCOPE_SYS// 000000006A98: EE054008 000C000C 00001801
	global_load_b64 v[6:7], v1, s[8:9]                         // 000000006AA4: EE054008 00000006 00000001
	s_wait_loadcnt 0x2                                         // 000000006AB0: BFC00002
	v_readfirstlane_b32 s10, v4                                // 000000006AB4: 7E140504
	v_readfirstlane_b32 s11, v5                                // 000000006AB8: 7E160505
	s_add_nc_u64 s[0:1], s[10:11], 1                           // 000000006ABC: A980810A
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 000000006AC0: BF870499
	s_add_nc_u64 s[2:3], s[0:1], s[2:3]                        // 000000006AC4: A9820200
	s_cmp_eq_u64 s[2:3], 0                                     // 000000006AC8: BF108002
	s_cselect_b32 s1, s1, s3                                   // 000000006ACC: 98010301
	s_cselect_b32 s0, s0, s2                                   // 000000006AD0: 98000200
	v_mov_b32_e32 v11, s1                                      // 000000006AD4: 7E160201
	s_and_b64 s[2:3], s[0:1], s[10:11]                         // 000000006AD8: 8B820A00
	v_mov_b32_e32 v10, s0                                      // 000000006ADC: 7E140200
	s_mul_u64 s[2:3], s[2:3], 24                               // 000000006AE0: AA829802
	s_wait_loadcnt 0x0                                         // 000000006AE4: BFC00000
	v_add_nc_u64_e32 v[8:9], s[2:3], v[6:7]                    // 000000006AE8: 50100C02
	global_store_b64 v[8:9], v[12:13], off                     // 000000006AEC: EE06C07C 06000000 00000008
	global_wb scope:SCOPE_SYS                                  // 000000006AF8: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000006B04: BFC10000
	s_wait_xcnt 0x0                                            // 000000006B08: BFC50000
	global_atomic_cmpswap_b64 v[6:7], v1, v[10:13], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000006B0C: EE108008 051C0006 00001801
	s_wait_loadcnt 0x0                                         // 000000006B18: BFC00000
	v_cmp_ne_u64_e32 vcc_lo, v[6:7], v[12:13]                  // 000000006B1C: 7CBA1906
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 000000006B20: 8B7E6A7E
	s_cbranch_execz 22                                         // 000000006B24: BFA50016 <print+0x4b80>
	s_mov_b32 s2, 0                                            // 000000006B28: BE820080
	v_dual_mov_b32 v4, s0 :: v_dual_mov_b32 v5, s1             // 000000006B2C: CA100000 04040001
	s_sleep 1                                                  // 000000006B34: BF830001
	global_store_b64 v[8:9], v[6:7], off                       // 000000006B38: EE06C07C 03000000 00000008
	global_wb scope:SCOPE_SYS                                  // 000000006B44: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000006B50: BFC10000
	s_wait_xcnt 0x0                                            // 000000006B54: BFC50000
	global_atomic_cmpswap_b64 v[4:5], v1, v[4:7], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000006B58: EE108008 021C0004 00001801
	s_wait_loadcnt 0x0                                         // 000000006B64: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[4:5], v[6:7]                    // 000000006B68: 7CB40D04
	v_mov_b64_e32 v[6:7], v[4:5]                               // 000000006B6C: 7E0C3B04
	s_or_b32 s2, vcc_lo, s2                                    // 000000006B70: 8C02026A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000006B74: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s2                        // 000000006B78: 917E027E
	s_cbranch_execnz 65515                                     // 000000006B7C: BFA6FFEB <print+0x4b2c>
	s_or_b32 exec_lo, exec_lo, s4                              // 000000006B80: 8C7E047E
	v_readfirstlane_b32 s0, v36                                // 000000006B84: 7E000524
	v_mov_b64_e32 v[4:5], 0                                    // 000000006B88: 7E083A80
	s_delay_alu instid0(VALU_DEP_2)                            // 000000006B8C: BF870002
	v_cmp_eq_u32_e64 s0, s0, v36                               // 000000006B90: D44A0000 00024800
	s_and_saveexec_b32 s1, s0                                  // 000000006B98: BE812000
	s_cbranch_execz 79                                         // 000000006B9C: BFA5004F <print+0x4cdc>
	v_mov_b32_e32 v1, 0                                        // 000000006BA0: 7E020280
	s_mov_b32 s2, exec_lo                                      // 000000006BA4: BE82007E
	global_load_b64 v[6:7], v1, s[8:9] offset:24 scope:SCOPE_SYS// 000000006BA8: EE054008 000C0006 00001801
	s_wait_loadcnt 0x0                                         // 000000006BB4: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000006BB8: EE0AC07C 000C0000 00000000
	s_clause 0x1                                               // 000000006BC4: BF850001
	global_load_b64 v[4:5], v1, s[8:9] offset:40               // 000000006BC8: EE054008 00000004 00002801
	global_load_b64 v[8:9], v1, s[8:9]                         // 000000006BD4: EE054008 00000008 00000001
	s_wait_loadcnt 0x1                                         // 000000006BE0: BFC00001
	v_and_b32_e32 v4, v4, v6                                   // 000000006BE4: 36080D04
	v_and_b32_e32 v5, v5, v7                                   // 000000006BE8: 360A0F05
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000006BEC: BF8700A1
	v_mul_u64_e32 v[4:5], 24, v[4:5]                           // 000000006BF0: 54080898
	s_wait_loadcnt 0x0                                         // 000000006BF4: BFC00000
	v_add_nc_u64_e32 v[4:5], v[8:9], v[4:5]                    // 000000006BF8: 50080908
	global_load_b64 v[4:5], v[4:5], off scope:SCOPE_SYS        // 000000006BFC: EE05407C 000C0004 00000004
	s_wait_xcnt 0x0                                            // 000000006C08: BFC50000
	s_wait_loadcnt 0x0                                         // 000000006C0C: BFC00000
	global_atomic_cmpswap_b64 v[4:5], v1, v[4:7], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000006C10: EE108008 021C0004 00001801
	s_wait_loadcnt 0x0                                         // 000000006C1C: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000006C20: EE0AC07C 000C0000 00000000
	s_wait_xcnt 0x0                                            // 000000006C2C: BFC50000
	v_cmpx_ne_u64_e64 v[4:5], v[6:7]                           // 000000006C30: D4DD007E 00020D04
	s_cbranch_execz 38                                         // 000000006C38: BFA50026 <print+0x4cd4>
	s_mov_b32 s3, 0                                            // 000000006C3C: BE830080
	s_sleep 1                                                  // 000000006C40: BF830001
	s_clause 0x1                                               // 000000006C44: BF850001
	global_load_b64 v[8:9], v1, s[8:9] offset:40               // 000000006C48: EE054008 00000008 00002801
	global_load_b64 v[10:11], v1, s[8:9]                       // 000000006C54: EE054008 0000000A 00000001
	v_mov_b64_e32 v[6:7], v[4:5]                               // 000000006C60: 7E0C3B04
	s_wait_loadcnt 0x1                                         // 000000006C64: BFC00001
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000006C68: BF870111
	v_and_b32_e32 v4, v8, v6                                   // 000000006C6C: 36080D08
	v_and_b32_e32 v8, v9, v7                                   // 000000006C70: 36100F09
	s_wait_loadcnt 0x0                                         // 000000006C74: BFC00000
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000006C78: BF870092
	v_mad_nc_u64_u32 v[4:5], v4, 24, v[10:11]                  // 000000006C7C: D6FA0004 04293104
	v_mad_u32 v5, v8, 24, v5                                   // 000000006C84: D6350005 04153108
	global_load_b64 v[4:5], v[4:5], off scope:SCOPE_SYS        // 000000006C8C: EE05407C 000C0004 00000004
	s_wait_xcnt 0x0                                            // 000000006C98: BFC50000
	s_wait_loadcnt 0x0                                         // 000000006C9C: BFC00000
	global_atomic_cmpswap_b64 v[4:5], v1, v[4:7], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000006CA0: EE108008 021C0004 00001801
	s_wait_loadcnt 0x0                                         // 000000006CAC: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000006CB0: EE0AC07C 000C0000 00000000
	v_cmp_eq_u64_e32 vcc_lo, v[4:5], v[6:7]                    // 000000006CBC: 7CB40D04
	s_or_b32 s3, vcc_lo, s3                                    // 000000006CC0: 8C03036A
	s_wait_xcnt 0x0                                            // 000000006CC4: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s3                        // 000000006CC8: 917E037E
	s_cbranch_execnz 65500                                     // 000000006CCC: BFA6FFDC <print+0x4c40>
	s_or_b32 exec_lo, exec_lo, s3                              // 000000006CD0: 8C7E037E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000006CD4: BF870009
	s_or_b32 exec_lo, exec_lo, s2                              // 000000006CD8: 8C7E027E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000006CDC: BF870009
	s_or_b32 exec_lo, exec_lo, s1                              // 000000006CE0: 8C7E017E
	v_readfirstlane_b32 s2, v4                                 // 000000006CE4: 7E040504
	v_mov_b32_e32 v11, 0                                       // 000000006CE8: 7E160280
	v_readfirstlane_b32 s3, v5                                 // 000000006CEC: 7E060505
	s_mov_b32 s1, exec_lo                                      // 000000006CF0: BE81007E
	s_clause 0x1                                               // 000000006CF4: BF850001
	global_load_b64 v[12:13], v11, s[8:9] offset:40            // 000000006CF8: EE054008 0000000C 0000280B
	global_load_b128 v[6:9], v11, s[8:9]                       // 000000006D04: EE05C008 00000006 0000000B
	s_wait_loadcnt 0x1                                         // 000000006D10: BFC00001
	v_and_b32_e32 v4, s2, v12                                  // 000000006D14: 36081802
	v_and_b32_e32 v5, s3, v13                                  // 000000006D18: 360A1A03
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000006D1C: BF8700A1
	v_mul_u64_e32 v[12:13], 24, v[4:5]                         // 000000006D20: 54180898
	s_wait_loadcnt 0x0                                         // 000000006D24: BFC00000
	v_add_nc_u64_e32 v[14:15], v[6:7], v[12:13]                // 000000006D28: 501C1906
	s_wait_xcnt 0x0                                            // 000000006D2C: BFC50000
	s_and_saveexec_b32 s4, s0                                  // 000000006D30: BE842000
	s_cbranch_execz 7                                          // 000000006D34: BFA50007 <print+0x4d54>
	v_mov_b64_e32 v[12:13], lit64(0x100000002)                 // 000000006D38: 7E183AFE 00000002 00000001
	v_mov_b32_e32 v10, s1                                      // 000000006D44: 7E140201
	global_store_b128 v[14:15], v[10:13], off offset:8         // 000000006D48: EE07407C 05000000 0000080E
	s_wait_xcnt 0x0                                            // 000000006D54: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 000000006D58: 8C7E047E
	v_lshlrev_b64_e32 v[4:5], 12, v[4:5]                       // 000000006D5C: 3E08088C
	s_mov_b32 s4, 0                                            // 000000006D60: BE840080
	v_and_or_b32 v2, 0xffffff1d, v2, 34                        // 000000006D64: D6570002 028A04FF FFFFFF1D
	s_mov_b32 s5, s4                                           // 000000006D70: BE850004
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_3) | instid1(VALU_DEP_2)// 000000006D74: BF870142
	v_add_nc_u64_e32 v[8:9], v[8:9], v[4:5]                    // 000000006D78: 50100908
	v_dual_mov_b32 v4, s6 :: v_dual_mov_b32 v5, s7             // 000000006D7C: CA100006 04040007
	s_mov_b32 s6, s4                                           // 000000006D84: BE860004
	s_mov_b32 s7, s4                                           // 000000006D88: BE870004
	v_readfirstlane_b32 s10, v8                                // 000000006D8C: 7E140508
	s_delay_alu instid0(VALU_DEP_3)                            // 000000006D90: BF870003
	v_readfirstlane_b32 s11, v9                                // 000000006D94: 7E160509
	v_mov_b64_e32 v[10:11], s[6:7]                             // 000000006D98: 7E143A06
	v_mov_b64_e32 v[8:9], s[4:5]                               // 000000006D9C: 7E103A04
	s_clause 0x3                                               // 000000006DA0: BF850003
	global_store_b128 v0, v[2:5], s[10:11]                     // 000000006DA4: EE07400A 01000000 00000000
	global_store_b128 v0, v[8:11], s[10:11] offset:16          // 000000006DB0: EE07400A 04000000 00001000
	global_store_b128 v0, v[8:11], s[10:11] offset:32          // 000000006DBC: EE07400A 04000000 00002000
	global_store_b128 v0, v[8:11], s[10:11] offset:48          // 000000006DC8: EE07400A 04000000 00003000
	s_wait_xcnt 0x0                                            // 000000006DD4: BFC50000
	s_and_saveexec_b32 s1, s0                                  // 000000006DD8: BE812000
	s_cbranch_execz 104                                        // 000000006DDC: BFA50068 <print+0x4f80>
	v_dual_mov_b32 v8, 0 :: v_dual_mov_b32 v11, s3             // 000000006DE0: CA100080 080A0003
	s_mov_b32 s4, exec_lo                                      // 000000006DE8: BE84007E
	s_clause 0x1                                               // 000000006DEC: BF850001
	global_load_b64 v[12:13], v8, s[8:9] offset:32 scope:SCOPE_SYS// 000000006DF0: EE054008 000C000C 00002008
	global_load_b64 v[0:1], v8, s[8:9] offset:40               // 000000006DFC: EE054008 00000000 00002808
	s_wait_loadcnt 0x0                                         // 000000006E08: BFC00000
	v_dual_mov_b32 v10, s2 :: v_dual_bitop2_b32 v1, s3, v1 bitop3:0x40// 000000006E0C: CF212002 00000003 0140010A
	v_and_b32_e32 v0, s2, v0                                   // 000000006E18: 36000002
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000006E1C: BF870091
	v_mul_u64_e32 v[0:1], 24, v[0:1]                           // 000000006E20: 54000098
	v_add_nc_u64_e32 v[4:5], v[6:7], v[0:1]                    // 000000006E24: 50080106
	global_store_b64 v[4:5], v[12:13], off                     // 000000006E28: EE06C07C 06000000 00000004
	global_wb scope:SCOPE_SYS                                  // 000000006E34: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000006E40: BFC10000
	s_wait_xcnt 0x0                                            // 000000006E44: BFC50000
	global_atomic_cmpswap_b64 v[2:3], v8, v[10:13], s[8:9] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000006E48: EE108008 051C0002 00002008
	s_wait_loadcnt 0x0                                         // 000000006E54: BFC00000
	v_cmpx_ne_u64_e64 v[2:3], v[12:13]                         // 000000006E58: D4DD007E 00021902
	s_cbranch_execz 22                                         // 000000006E60: BFA50016 <print+0x4ebc>
	s_mov_b32 s5, 0                                            // 000000006E64: BE850080
	v_dual_mov_b32 v0, s2 :: v_dual_mov_b32 v1, s3             // 000000006E68: CA100002 00000003
	s_sleep 1                                                  // 000000006E70: BF830001
	global_store_b64 v[4:5], v[2:3], off                       // 000000006E74: EE06C07C 01000000 00000004
	global_wb scope:SCOPE_SYS                                  // 000000006E80: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000006E8C: BFC10000
	s_wait_xcnt 0x0                                            // 000000006E90: BFC50000
	global_atomic_cmpswap_b64 v[0:1], v8, v[0:3], s[8:9] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000006E94: EE108008 001C0000 00002008
	s_wait_loadcnt 0x0                                         // 000000006EA0: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[0:1], v[2:3]                    // 000000006EA4: 7CB40500
	v_mov_b64_e32 v[2:3], v[0:1]                               // 000000006EA8: 7E043B00
	s_or_b32 s5, vcc_lo, s5                                    // 000000006EAC: 8C05056A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000006EB0: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s5                        // 000000006EB4: 917E057E
	s_cbranch_execnz 65515                                     // 000000006EB8: BFA6FFEB <print+0x4e68>
	s_or_b32 exec_lo, exec_lo, s4                              // 000000006EBC: 8C7E047E
	v_mov_b32_e32 v3, 0                                        // 000000006EC0: 7E060280
	s_mov_b32 s5, exec_lo                                      // 000000006EC4: BE85007E
	s_mov_b32 s4, exec_lo                                      // 000000006EC8: BE84007E
	v_mbcnt_lo_u32_b32 v2, s5, 0                               // 000000006ECC: D71F0002 00010005
	global_load_b64 v[0:1], v3, s[8:9] offset:16               // 000000006ED4: EE054008 00000000 00001003
	s_wait_xcnt 0x0                                            // 000000006EE0: BFC50000
	v_cmpx_eq_u32_e32 0, v2                                    // 000000006EE4: 7D940480
	s_cbranch_execz 11                                         // 000000006EE8: BFA5000B <print+0x4f18>
	s_bcnt1_i32_b32 s5, s5                                     // 000000006EEC: BE851805
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000006EF0: BF870009
	v_mov_b32_e32 v2, s5                                       // 000000006EF4: 7E040205
	global_wb scope:SCOPE_SYS                                  // 000000006EF8: EE0B007C 000C0000 00000000
	s_wait_loadcnt 0x0                                         // 000000006F04: BFC00000
	s_wait_storecnt 0x0                                        // 000000006F08: BFC10000
	global_atomic_add_u64 v[0:1], v[2:3], off offset:8 scope:SCOPE_SYS// 000000006F0C: EE10C07C 010C0000 00000800
	s_wait_xcnt 0x0                                            // 000000006F18: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 000000006F1C: 8C7E047E
	s_wait_loadcnt 0x0                                         // 000000006F20: BFC00000
	global_load_b64 v[2:3], v[0:1], off offset:16              // 000000006F24: EE05407C 00000002 00001000
	s_wait_loadcnt 0x0                                         // 000000006F30: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, 0, v[2:3]                         // 000000006F34: 7CB40480
	s_cbranch_vccnz 17                                         // 000000006F38: BFA40011 <print+0x4f80>
	global_load_b32 v0, v[0:1], off offset:24                  // 000000006F3C: EE05007C 00000000 00001800
	s_wait_xcnt 0x0                                            // 000000006F48: BFC50000
	v_mov_b32_e32 v1, 0                                        // 000000006F4C: 7E020280
	s_wait_loadcnt 0x0                                         // 000000006F50: BFC00000
	v_readfirstlane_b32 s4, v0                                 // 000000006F54: 7E080500
	global_wb scope:SCOPE_SYS                                  // 000000006F58: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000006F64: BFC10000
	global_store_b64 v[2:3], v[0:1], off scope:SCOPE_SYS       // 000000006F68: EE06C07C 000C0000 00000002
	s_and_b32 m0, s4, 0xffffff                                 // 000000006F74: 8B7DFF04 00FFFFFF
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000006F7C: BFB60001
	s_wait_xcnt 0x0                                            // 000000006F80: BFC50000
	s_or_b32 exec_lo, exec_lo, s1                              // 000000006F84: 8C7E017E
	s_branch 10                                                // 000000006F88: BFA0000A <print+0x4fb4>
	s_wait_xcnt 0x0                                            // 000000006F8C: BFC50000
	s_or_b32 exec_lo, exec_lo, s1                              // 000000006F90: 8C7E017E
	s_delay_alu instid0(VALU_DEP_1)                            // 000000006F94: BF870001
	v_readfirstlane_b32 s1, v0                                 // 000000006F98: 7E020500
	s_cmp_eq_u32 s1, 0                                         // 000000006F9C: BF068001
	s_cbranch_scc1 3                                           // 000000006FA0: BFA20003 <print+0x4fb0>
	s_sleep 1                                                  // 000000006FA4: BF830001
	s_cbranch_execnz 2                                         // 000000006FA8: BFA60002 <print+0x4fb4>
	s_branch 13                                                // 000000006FAC: BFA0000D <print+0x4fe4>
	s_branch 12                                                // 000000006FB0: BFA0000C <print+0x4fe4>
	v_mov_b32_e32 v0, 1                                        // 000000006FB4: 7E000281
	s_and_saveexec_b32 s1, s0                                  // 000000006FB8: BE812000
	s_cbranch_execz 65523                                      // 000000006FBC: BFA5FFF3 <print+0x4f8c>
	global_load_b32 v0, v[14:15], off offset:20 scope:SCOPE_SYS// 000000006FC0: EE05007C 000C0000 0000140E
	s_wait_loadcnt 0x0                                         // 000000006FCC: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000006FD0: EE0AC07C 000C0000 00000000
	v_and_b32_e32 v0, 1, v0                                    // 000000006FDC: 36000081
	s_branch 65514                                             // 000000006FE0: BFA0FFEA <print+0x4f8c>
	s_and_b32 exec_lo, exec_lo, s0                             // 000000006FE4: 8B7E007E
	s_cbranch_execz 63                                         // 000000006FE8: BFA5003F <print+0x50e8>
	v_mov_b32_e32 v6, 0                                        // 000000006FEC: 7E0C0280
	s_clause 0x2                                               // 000000006FF0: BF850002
	global_load_b64 v[0:1], v6, s[8:9] offset:40               // 000000006FF4: EE054008 00000000 00002806
	global_load_b64 v[10:11], v6, s[8:9] offset:24 scope:SCOPE_SYS// 000000007000: EE054008 000C000A 00001806
	global_load_b64 v[2:3], v6, s[8:9]                         // 00000000700C: EE054008 00000002 00000006
	s_wait_loadcnt 0x2                                         // 000000007018: BFC00002
	v_readfirstlane_b32 s4, v0                                 // 00000000701C: 7E080500
	v_readfirstlane_b32 s5, v1                                 // 000000007020: 7E0A0501
	s_add_nc_u64 s[0:1], s[4:5], 1                             // 000000007024: A9808104
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 000000007028: BF870499
	s_add_nc_u64 s[2:3], s[0:1], s[2:3]                        // 00000000702C: A9820200
	s_cmp_eq_u64 s[2:3], 0                                     // 000000007030: BF108002
	s_cselect_b32 s1, s1, s3                                   // 000000007034: 98010301
	s_cselect_b32 s0, s0, s2                                   // 000000007038: 98000200
	v_mov_b32_e32 v9, s1                                       // 00000000703C: 7E120201
	s_and_b64 s[2:3], s[0:1], s[4:5]                           // 000000007040: 8B820400
	v_mov_b32_e32 v8, s0                                       // 000000007044: 7E100200
	s_mul_u64 s[2:3], s[2:3], 24                               // 000000007048: AA829802
	s_wait_loadcnt 0x0                                         // 00000000704C: BFC00000
	v_add_nc_u64_e32 v[4:5], s[2:3], v[2:3]                    // 000000007050: 50080402
	global_store_b64 v[4:5], v[10:11], off                     // 000000007054: EE06C07C 05000000 00000004
	global_wb scope:SCOPE_SYS                                  // 000000007060: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000706C: BFC10000
	s_wait_xcnt 0x0                                            // 000000007070: BFC50000
	global_atomic_cmpswap_b64 v[2:3], v6, v[8:11], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000007074: EE108008 041C0002 00001806
	s_wait_loadcnt 0x0                                         // 000000007080: BFC00000
	v_cmp_ne_u64_e32 vcc_lo, v[2:3], v[10:11]                  // 000000007084: 7CBA1502
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 000000007088: 8B7E6A7E
	s_cbranch_execz 22                                         // 00000000708C: BFA50016 <print+0x50e8>
	s_mov_b32 s2, 0                                            // 000000007090: BE820080
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1             // 000000007094: CA100000 00000001
	s_sleep 1                                                  // 00000000709C: BF830001
	global_store_b64 v[4:5], v[2:3], off                       // 0000000070A0: EE06C07C 01000000 00000004
	global_wb scope:SCOPE_SYS                                  // 0000000070AC: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 0000000070B8: BFC10000
	s_wait_xcnt 0x0                                            // 0000000070BC: BFC50000
	global_atomic_cmpswap_b64 v[0:1], v6, v[0:3], s[8:9] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 0000000070C0: EE108008 001C0000 00001806
	s_wait_loadcnt 0x0                                         // 0000000070CC: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[0:1], v[2:3]                    // 0000000070D0: 7CB40500
	v_mov_b64_e32 v[2:3], v[0:1]                               // 0000000070D4: 7E043B00
	s_or_b32 s2, vcc_lo, s2                                    // 0000000070D8: 8C02026A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000070DC: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s2                        // 0000000070E0: 917E027E
	s_cbranch_execnz 65515                                     // 0000000070E4: BFA6FFEB <print+0x5094>
	s_endpgm                                                   // 0000000070E8: BFB00000
	s_code_end                                                 // 0000000070EC: BF9F0000
	s_code_end                                                 // 0000000070F0: BF9F0000
	s_code_end                                                 // 0000000070F4: BF9F0000
	s_code_end                                                 // 0000000070F8: BF9F0000
	s_code_end                                                 // 0000000070FC: BF9F0000
	s_code_end                                                 // 000000007100: BF9F0000
	s_code_end                                                 // 000000007104: BF9F0000
	s_code_end                                                 // 000000007108: BF9F0000
	s_code_end                                                 // 00000000710C: BF9F0000
	s_code_end                                                 // 000000007110: BF9F0000
	s_code_end                                                 // 000000007114: BF9F0000
	s_code_end                                                 // 000000007118: BF9F0000
	s_code_end                                                 // 00000000711C: BF9F0000
	s_code_end                                                 // 000000007120: BF9F0000
	s_code_end                                                 // 000000007124: BF9F0000
	s_code_end                                                 // 000000007128: BF9F0000
	s_code_end                                                 // 00000000712C: BF9F0000
	s_code_end                                                 // 000000007130: BF9F0000
	s_code_end                                                 // 000000007134: BF9F0000
	s_code_end                                                 // 000000007138: BF9F0000
	s_code_end                                                 // 00000000713C: BF9F0000
	s_code_end                                                 // 000000007140: BF9F0000
	s_code_end                                                 // 000000007144: BF9F0000
	s_code_end                                                 // 000000007148: BF9F0000
	s_code_end                                                 // 00000000714C: BF9F0000
	s_code_end                                                 // 000000007150: BF9F0000
	s_code_end                                                 // 000000007154: BF9F0000
	s_code_end                                                 // 000000007158: BF9F0000
	s_code_end                                                 // 00000000715C: BF9F0000
	s_code_end                                                 // 000000007160: BF9F0000
	s_code_end                                                 // 000000007164: BF9F0000
	s_code_end                                                 // 000000007168: BF9F0000
	s_code_end                                                 // 00000000716C: BF9F0000
	s_code_end                                                 // 000000007170: BF9F0000
	s_code_end                                                 // 000000007174: BF9F0000
	s_code_end                                                 // 000000007178: BF9F0000
	s_code_end                                                 // 00000000717C: BF9F0000
	s_code_end                                                 // 000000007180: BF9F0000
	s_code_end                                                 // 000000007184: BF9F0000
	s_code_end                                                 // 000000007188: BF9F0000
	s_code_end                                                 // 00000000718C: BF9F0000
	s_code_end                                                 // 000000007190: BF9F0000
	s_code_end                                                 // 000000007194: BF9F0000
	s_code_end                                                 // 000000007198: BF9F0000
	s_code_end                                                 // 00000000719C: BF9F0000
	s_code_end                                                 // 0000000071A0: BF9F0000
	s_code_end                                                 // 0000000071A4: BF9F0000
	s_code_end                                                 // 0000000071A8: BF9F0000
	s_code_end                                                 // 0000000071AC: BF9F0000
	s_code_end                                                 // 0000000071B0: BF9F0000
	s_code_end                                                 // 0000000071B4: BF9F0000
	s_code_end                                                 // 0000000071B8: BF9F0000
	s_code_end                                                 // 0000000071BC: BF9F0000
	s_code_end                                                 // 0000000071C0: BF9F0000
	s_code_end                                                 // 0000000071C4: BF9F0000
	s_code_end                                                 // 0000000071C8: BF9F0000
	s_code_end                                                 // 0000000071CC: BF9F0000
	s_code_end                                                 // 0000000071D0: BF9F0000
	s_code_end                                                 // 0000000071D4: BF9F0000
	s_code_end                                                 // 0000000071D8: BF9F0000
	s_code_end                                                 // 0000000071DC: BF9F0000
	s_code_end                                                 // 0000000071E0: BF9F0000
	s_code_end                                                 // 0000000071E4: BF9F0000
	s_code_end                                                 // 0000000071E8: BF9F0000
	s_code_end                                                 // 0000000071EC: BF9F0000
	s_code_end                                                 // 0000000071F0: BF9F0000
	s_code_end                                                 // 0000000071F4: BF9F0000
	s_code_end                                                 // 0000000071F8: BF9F0000
	s_code_end                                                 // 0000000071FC: BF9F0000
	s_code_end                                                 // 000000007200: BF9F0000
	s_code_end                                                 // 000000007204: BF9F0000
	s_code_end                                                 // 000000007208: BF9F0000
	s_code_end                                                 // 00000000720C: BF9F0000
	s_code_end                                                 // 000000007210: BF9F0000
	s_code_end                                                 // 000000007214: BF9F0000
	s_code_end                                                 // 000000007218: BF9F0000
	s_code_end                                                 // 00000000721C: BF9F0000
	s_code_end                                                 // 000000007220: BF9F0000
	s_code_end                                                 // 000000007224: BF9F0000
	s_code_end                                                 // 000000007228: BF9F0000
	s_code_end                                                 // 00000000722C: BF9F0000
	s_code_end                                                 // 000000007230: BF9F0000
	s_code_end                                                 // 000000007234: BF9F0000
	s_code_end                                                 // 000000007238: BF9F0000
	s_code_end                                                 // 00000000723C: BF9F0000
	s_code_end                                                 // 000000007240: BF9F0000
	s_code_end                                                 // 000000007244: BF9F0000
	s_code_end                                                 // 000000007248: BF9F0000
	s_code_end                                                 // 00000000724C: BF9F0000
	s_code_end                                                 // 000000007250: BF9F0000
	s_code_end                                                 // 000000007254: BF9F0000
	s_code_end                                                 // 000000007258: BF9F0000
	s_code_end                                                 // 00000000725C: BF9F0000
	s_code_end                                                 // 000000007260: BF9F0000
	s_code_end                                                 // 000000007264: BF9F0000
	s_code_end                                                 // 000000007268: BF9F0000
	s_code_end                                                 // 00000000726C: BF9F0000
	s_code_end                                                 // 000000007270: BF9F0000
	s_code_end                                                 // 000000007274: BF9F0000
	s_code_end                                                 // 000000007278: BF9F0000
	s_code_end                                                 // 00000000727C: BF9F0000
		...

0000000000007300 <__ockl_dm_alloc>:
	s_wait_loadcnt_dscnt 0x0                                   // 000000007300: BFC80000
	s_wait_kmcnt 0x0                                           // 000000007304: BFC70000
	v_dual_mov_b32 v3, v1 :: v_dual_mov_b32 v2, v0             // 000000007308: CA100101 03020100
	v_mov_b64_e32 v[0:1], 0                                    // 000000007310: 7E003A80
	s_mov_b32 s26, exec_lo                                     // 000000007314: BE9A007E
	s_delay_alu instid0(VALU_DEP_2)                            // 000000007318: BF870002
	v_cmpx_ne_u64_e32 0, v[2:3]                                // 00000000731C: 7DBA0480
	s_cbranch_execz 5697                                       // 000000007320: BFA51641 <__ockl_dm_alloc+0x5928>
	v_mbcnt_lo_u32_b32 v82, -1, 0                              // 000000007324: D71F0052 000100C1
	s_mov_b32 s0, exec_lo                                      // 00000000732C: BE80007E
	v_cmpx_gt_u64_e32 0xc01, v[2:3]                            // 000000007330: 7DB804FF 00000C01
	s_xor_b32 s27, exec_lo, s0                                 // 000000007338: 8D1B007E
	s_cbranch_execz 5295                                       // 00000000733C: BFA514AF <__ockl_dm_alloc+0x52fc>
	v_max_u32_e32 v0, 16, v2                                   // 000000007340: 28000490
	s_load_b64 s[16:17], s[8:9], 0x60                          // 000000007344: F4002404 F8000060
	s_get_pc_i64 s[18:19]                                      // 00000000734C: BE924700
	s_add_nc_u64 s[18:19], s[18:19], lit64(0xffffffffffff9a70) // 000000007350: A992FE12 FFFF9A70 FFFFFFFF
	v_mov_b64_e32 v[34:35], 0                                  // 00000000735C: 7E443A80
	v_mov_b64_e32 v[36:37], 0x100                              // 000000007360: 7E483AFF 00000100
	v_clz_i32_u32_e32 v1, v0                                   // 000000007368: 7E027300
	v_mov_b64_e32 v[12:13], lit64(0x100000003)                 // 00000000736C: 7E183AFE 00000003 00000001
	s_mov_b32 s13, 0                                           // 000000007378: BE8D0080
	s_get_pc_i64 s[20:21]                                      // 00000000737C: BE944700
	s_add_nc_u64 s[20:21], s[20:21], lit64(0xffffffffffff9a44) // 000000007380: A994FE14 FFFF9A44 FFFFFFFF
	v_dual_mov_b32 v4, 0 :: v_dual_bitop2_b32 v2, 31, v1 bitop3:0x14// 00000000738C: CF212080 0000009F 02140104
	v_dual_mov_b32 v84, 0x100 :: v_dual_lshlrev_b32 v1, 1, v1  // 000000007398: CA2200FF 54000281 00000100
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_3)// 0000000073A4: BF870192
	v_dual_mov_b32 v16, 0x1800 :: v_dual_mov_b32 v9, v4        // 0000000073A8: CA1000FF 10080104 00001800
	v_lshlrev_b32_e64 v2, v2, 1                                // 0000000073B4: D5180002 00010302
	v_dual_mov_b32 v7, v4 :: v_dual_mov_b32 v83, 1             // 0000000073BC: CF208104 00000081 53000007
	v_dual_mov_b32 v8, v4 :: v_dual_mov_b32 v85, 1             // 0000000073C8: CA100104 08540081
	s_delay_alu instid0(VALU_DEP_3) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 0000000073D0: BF8700B3
	v_lshrrev_b32_e32 v3, 1, v2                                // 0000000073D4: 32060481
	v_cmp_gt_u32_e32 vcc_lo, v0, v2                            // 0000000073D8: 7C980500
	v_cndmask_b32_e64 v5, 0, 1, vcc_lo                         // 0000000073DC: D5010005 01A90280
	v_dual_sub_nc_u32 v1, v5, v1 :: v_dual_bitop2_b32 v2, v3, v2 bitop3:0x54// 0000000073E4: CF512105 00010103 02540201
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 0000000073F0: BF870111
	v_cmp_gt_u32_e32 vcc_lo, v0, v2                            // 0000000073F4: 7C980500
	v_add_co_ci_u32_e64 v6, null, 54, v1, vcc_lo               // 0000000073F8: D5207C06 01AA02B6
	s_delay_alu instid0(VALU_DEP_1)                            // 000000007400: BF870001
	v_lshlrev_b64_e32 v[0:1], 7, v[6:7]                        // 000000007404: 3E000C87
	v_lshlrev_b64_e64 v[2:3], v6, 1                            // 000000007408: D51F0002 00010306
	v_mov_b32_e32 v3, v4                                       // 000000007410: 7E060304
	v_mad_nc_u64_u32 v[48:49], v6, 28, s[18:19]                // 000000007414: D6FA0030 00493906
	v_cmp_ne_u32_e64 s0, 2, v6                                 // 00000000741C: D44D0000 00020C82
	s_wait_kmcnt 0x0                                           // 000000007424: BFC70000
	v_add_nc_u64_e32 v[30:31], s[16:17], v[0:1]                // 000000007428: 503C0010
	v_and_b32_e32 v2, 0xbf, v2                                 // 00000000742C: 360404FF 000000BF
	v_mov_b64_e32 v[0:1], 0                                    // 000000007434: 7E003A80
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_4)// 000000007438: BF870212
	v_cmp_ne_u64_e64 s1, 0, v[2:3]                             // 00000000743C: D45D0001 00020480
	v_mad_nc_u64_u32 v[32:33], 0x1780, v6, v[30:31]            // 000000007444: D6FA0020 047A0CFF 00001780
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000007450: BF870121
	v_mad_nc_u64_u32 v[38:39], 0xffffe880, v6, v[32:33]        // 000000007454: D6FA0026 04820CFF FFFFE880
	v_add_nc_u64_e32 v[50:51], 0x2800, v[32:33]                // 000000007460: 506440FF 00002800
	v_dual_mov_b32 v20, 0x200000 :: v_dual_sub_nc_u32 v39, v39, v6// 000000007468: CA2800FF 14260D27 00200000
	v_cmp_ne_u32_e32 vcc_lo, 0, v85                            // 000000007474: 7C9AAA80
	v_mov_b32_e32 v85, v4                                      // 000000007478: 7EAA0304
	s_and_saveexec_b32 s28, vcc_lo                             // 00000000747C: BE9C206A
	s_cbranch_execz 5210                                       // 000000007480: BFA5145A <__ockl_dm_alloc+0x52ec>
	v_readfirstlane_b32 s2, v6                                 // 000000007484: 7E040506
	v_mov_b32_e32 v85, 1                                       // 000000007488: 7EAA0281
	s_mov_b32 s29, exec_lo                                     // 00000000748C: BE9D007E
	v_cmpx_eq_u32_e64 s2, v6                                   // 000000007490: D4CA007E 00020C02
	s_cbranch_execz 5203                                       // 000000007498: BFA51453 <__ockl_dm_alloc+0x52e8>
	v_dual_mov_b32 v85, 1 :: v_dual_mov_b32 v5, 1              // 00000000749C: CF208081 00000081 05000055
	s_delay_alu instid0(VALU_DEP_1)                            // 0000000074A8: BF870001
	v_cmp_ne_u32_e32 vcc_lo, 0, v5                             // 0000000074AC: 7C9A0A80
	v_mov_b32_e32 v5, 0                                        // 0000000074B0: 7E0A0280
	s_mov_b32 s2, 0                                            // 0000000074B4: BE820080
	s_and_saveexec_b32 s40, vcc_lo                             // 0000000074B8: BEA8206A
	s_cbranch_execz 5188                                       // 0000000074BC: BFA51444 <__ockl_dm_alloc+0x52d0>
	v_mbcnt_lo_u32_b32 v3, exec_lo, 0                          // 0000000074C0: D71F0003 0001007E
	v_mov_b32_e32 v2, 0                                        // 0000000074C8: 7E040280
	s_mov_b32 s2, exec_lo                                      // 0000000074CC: BE82007E
	s_delay_alu instid0(VALU_DEP_2)                            // 0000000074D0: BF870002
	v_cmpx_eq_u32_e32 0, v3                                    // 0000000074D4: 7D940680
	s_cbranch_execz 3                                          // 0000000074D8: BFA50003 <__ockl_dm_alloc+0x1e8>
	global_load_b32 v2, v[30:31], off offset:2048 scope:SCOPE_DEV// 0000000074DC: EE05007C 00080002 0008001E
	s_wait_xcnt 0x0                                            // 0000000074E8: BFC50000
	s_or_b32 exec_lo, exec_lo, s2                              // 0000000074EC: 8C7E027E
	s_wait_loadcnt 0x0                                         // 0000000074F0: BFC00000
	v_readfirstlane_b32 s41, v2                                // 0000000074F4: 7E520502
	s_mov_b32 s2, -1                                           // 0000000074F8: BE8200C1
	s_cmp_gt_u32 s41, 0x100ff                                  // 0000000074FC: BF08FF29 000100FF
	s_cbranch_scc0 2575                                        // 000000007504: BFA10A0F <__ockl_dm_alloc+0x2a44>
	v_mbcnt_lo_u32_b32 v86, exec_lo, 0                         // 000000007508: D71F0056 0001007E
	v_mov_b32_e32 v22, v6                                      // 000000007510: 7E2C0306
	s_mov_b32 s42, 0                                           // 000000007514: BEAA0080
	s_bcnt1_i32_b32 s43, exec_lo                               // 000000007518: BEAB187E
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000751C: BF870002
	v_cmp_eq_u32_e64 s2, 0, v86                                // 000000007520: D44A0002 0002AC80
	v_dual_mov_b32 v23, v4 :: v_dual_mov_b32 v2, 0             // 000000007528: CA100104 17020080
	s_delay_alu instid0(VALU_DEP_2)                            // 000000007530: BF870002
	s_and_saveexec_b32 s3, s2                                  // 000000007534: BE832002
	s_cbranch_execz 6                                          // 000000007538: BFA50006 <__ockl_dm_alloc+0x254>
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000753C: BF870091
	v_lshlrev_b64_e32 v[2:3], 7, v[22:23]                      // 000000007540: 3E042C87
	v_add_nc_u64_e32 v[2:3], s[16:17], v[2:3]                  // 000000007544: 50040410
	global_load_b32 v2, v[2:3], off scope:SCOPE_DEV            // 000000007548: EE05007C 00080002 00000002
	s_wait_xcnt 0x0                                            // 000000007554: BFC50000
	s_or_b32 exec_lo, exec_lo, s3                              // 000000007558: 8C7E037E
	v_mad_nc_u64_u32 v[10:11], v22, 28, s[20:21]               // 00000000755C: D6FA000A 00513916
	s_wait_loadcnt 0x0                                         // 000000007564: BFC00000
	v_readfirstlane_b32 s3, v2                                 // 000000007568: 7E060502
	v_mad_nc_u64_u32 v[2:3], 0x1800, v22, s[16:17]             // 00000000756C: D6FA0002 00422CFF 00001800
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_4) | instid1(VALU_DEP_1)// 000000007578: BF8700D2
	v_add_nc_u32_e32 v17, s3, v86                              // 00000000757C: 4A22AC03
	s_mov_b32 s3, 0x10100                                      // 000000007580: BE8300FF 00010100
	global_load_b32 v5, v[10:11], off                          // 000000007588: EE05007C 00000005 0000000A
	s_wait_xcnt 0x0                                            // 000000007594: BFC50000
	v_mul_hi_u32 v10, 0xff00ff01, v17                          // 000000007598: D72D000A 000222FF FF00FF01
	v_lshrrev_b32_e32 v14, 16, v10                             // 0000000075A4: 321C1490
	v_mad_nc_u64_u32 v[10:11], 0xffffe880, v22, v[2:3]         // 0000000075A8: D6FA000A 040A2CFF FFFFE880
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 0000000075B4: BF870122
	v_mul_u32_u24_e32 v18, 0x10100, v14                        // 0000000075B8: 16241CFF 00010100
	v_add_nc_u64_e32 v[14:15], 0x2800, v[2:3]                  // 0000000075C0: 501C04FF 00002800
	v_sub_nc_u32_e32 v17, v17, v18                             // 0000000075C8: 4C222511
	s_delay_alu instid0(VALU_DEP_4)                            // 0000000075CC: BF870004
	v_sub_nc_u32_e32 v11, v11, v22                             // 0000000075D0: 4C162D0B
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_3)// 0000000075D4: BF870193
	v_mov_b64_e32 v[18:19], v[14:15]                           // 0000000075D8: 7E243B0E
	v_mov_b32_e32 v21, v17                                     // 0000000075DC: 7E2A0311
	s_mov_b32 s4, exec_lo                                      // 0000000075E0: BE84007E
	v_cmpx_lt_u32_e32 0xff, v17                                // 0000000075E4: 7D9222FF 000000FF
	s_cbranch_execz 11                                         // 0000000075EC: BFA5000B <__ockl_dm_alloc+0x31c>
	v_add_nc_u32_e32 v18, 0xffffff00, v17                      // 0000000075F0: 4A2422FF FFFFFF00
	v_and_b32_e32 v21, 0xff, v17                               // 0000000075F8: 362A22FF 000000FF
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000007600: BF870092
	v_lshrrev_b32_e32 v18, 8, v18                              // 000000007604: 32242488
	v_mad_nc_u64_u32 v[18:19], v18, 24, v[2:3]                 // 000000007608: D6FA0012 04093112
	global_load_b64 v[18:19], v[18:19], off offset:10240 scope:SCOPE_DEV// 000000007610: EE05407C 00080012 00280012
	s_wait_xcnt 0x0                                            // 00000000761C: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 000000007620: 8C7E047E
	s_wait_loadcnt 0x0                                         // 000000007624: BFC00000
	v_mad_nc_u64_u32 v[18:19], v21, 24, v[18:19]               // 000000007628: D6FA0012 04493115
	global_load_b32 v18, v[18:19], off offset:16 scope:SCOPE_DEV// 000000007630: EE05007C 00080012 00001012
	s_wait_loadcnt 0x0                                         // 00000000763C: BFC00000
	v_cmp_lt_u32_e32 vcc_lo, v18, v5                           // 000000007640: 7C920B12
	s_cbranch_vccz 8                                           // 000000007644: BFA30008 <__ockl_dm_alloc+0x368>
	s_ctz_i32_b32 s4, vcc_lo                                   // 000000007648: BE84086A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000764C: BF870009
	s_lshl_b32 s4, s4, 2                                       // 000000007650: 84048204
	s_wait_xcnt 0x0                                            // 000000007654: BFC50000
	v_mov_b32_e32 v18, s4                                      // 000000007658: 7E240204
	ds_bpermute_b32 v18, v18, v17                              // 00000000765C: DACC0000 12001112
	s_branch 2                                                 // 000000007664: BFA00002 <__ockl_dm_alloc+0x370>
	s_wait_xcnt 0x0                                            // 000000007668: BFC50000
	v_mov_b32_e32 v18, -1                                      // 00000000766C: 7E2402C1
	s_wait_dscnt 0x0                                           // 000000007670: BFC60000
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_3) | instid1(SALU_CYCLE_1)// 000000007674: BF8704C1
	v_readfirstlane_b32 s5, v18                                // 000000007678: 7E0A0512
	s_mov_b32 s6, -1                                           // 00000000767C: BE8600C1
	s_cmp_eq_u32 s5, -1                                        // 000000007680: BF06C105
	s_cselect_b32 s4, -1, 0                                    // 000000007684: 980480C1
	s_and_b32 vcc_lo, exec_lo, s4                              // 000000007688: 8B6A047E
	s_cbranch_vccnz 21                                         // 00000000768C: BFA40015 <__ockl_dm_alloc+0x3e4>
	v_mov_b64_e32 v[18:19], v[14:15]                           // 000000007690: 7E243B0E
	s_cmp_lt_u32 s5, 0x100                                     // 000000007694: BF0AFF05 00000100
	s_cbranch_scc1 11                                          // 00000000769C: BFA2000B <__ockl_dm_alloc+0x3cc>
	s_add_co_i32 s6, s5, 0xffffff00                            // 0000000076A0: 8106FF05 FFFFFF00
	s_and_b32 s5, s5, 0xff                                     // 0000000076A8: 8B05FF05 000000FF
	s_lshr_b32 s6, s6, 8                                       // 0000000076B0: 85068806
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000076B4: BF870009
	v_mad_nc_u64_u32 v[18:19], s6, 24, v[2:3]                  // 0000000076B8: D6FA0012 04093006
	global_load_b64 v[18:19], v[18:19], off offset:10240 scope:SCOPE_DEV// 0000000076C0: EE05407C 00080012 00280012
	s_wait_loadcnt 0x0                                         // 0000000076CC: BFC00000
	s_wait_xcnt 0x0                                            // 0000000076D0: BFC50000
	s_delay_alu instid0(VALU_DEP_1)                            // 0000000076D4: BF870001
	v_mad_nc_u64_u32 v[18:19], s5, 24, v[18:19]                // 0000000076D8: D6FA0012 04493005
	s_mov_b32 s6, 0                                            // 0000000076E0: BE860080
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000076E4: BF870009
	s_and_b32 vcc_lo, exec_lo, s6                              // 0000000076E8: 8B6A067E
	s_cbranch_vccz 19                                          // 0000000076EC: BFA30013 <__ockl_dm_alloc+0x43c>
	v_add_nc_u32_e32 v17, s43, v17                             // 0000000076F0: 4A22222B
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000076F4: BF870091
	v_mul_hi_u32 v18, 0xff00ff01, v17                          // 0000000076F8: D72D0012 000222FF FF00FF01
	v_lshrrev_b32_e32 v18, 16, v18                             // 000000007704: 32242490
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000007708: BF870091
	v_mul_u32_u24_e32 v18, 0x10100, v18                        // 00000000770C: 162424FF 00010100
	v_sub_nc_u32_e32 v17, v17, v18                             // 000000007714: 4C222511
	s_and_saveexec_b32 s5, s2                                  // 000000007718: BE852002
	s_cbranch_execz 3                                          // 00000000771C: BFA50003 <__ockl_dm_alloc+0x42c>
	global_store_b32 v[10:11], v17, off scope:SCOPE_DEV        // 000000007720: EE06807C 08880000 0000000A
	s_wait_xcnt 0x0                                            // 00000000772C: BFC50000
	s_or_b32 exec_lo, exec_lo, s5                              // 000000007730: 8C7E057E
	s_sub_co_i32 s3, s3, s43                                   // 000000007734: 81832B03
	s_branch 2                                                 // 000000007738: BFA00002 <__ockl_dm_alloc+0x444>
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000773C: BF870001
	v_mov_b64_e32 v[52:53], v[18:19]                           // 000000007740: 7E683B12
	s_mov_b32 s5, -1                                           // 000000007744: BE8500C1
	s_and_not1_b32 vcc_lo, exec_lo, s4                         // 000000007748: 916A047E
	s_mov_b32 s4, -1                                           // 00000000774C: BE8400C1
	s_cbranch_vccnz 3                                          // 000000007750: BFA40003 <__ockl_dm_alloc+0x460>
	s_cmp_lt_i32 s3, 1                                         // 000000007754: BF048103
	s_mov_b32 s5, 0                                            // 000000007758: BE850080
	s_cselect_b32 s4, -1, 0                                    // 00000000775C: 980480C1
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000007760: BF870009
	s_and_not1_b32 vcc_lo, exec_lo, s4                         // 000000007764: 916A047E
	s_cbranch_vccnz 65434                                      // 000000007768: BFA4FF9A <__ockl_dm_alloc+0x2d4>
	s_and_not1_b32 vcc_lo, exec_lo, s5                         // 00000000776C: 916A057E
	s_mov_b32 s3, 0                                            // 000000007770: BE830080
	s_cbranch_vccz 2410                                        // 000000007774: BFA3096A <__ockl_dm_alloc+0x2a20>
	v_cmp_eq_u32_e32 vcc_lo, v22, v6                           // 000000007778: 7C940D16
	v_cmp_gt_u32_e64 s3, 14, v22                               // 00000000777C: D44C0003 00022C8E
	v_mov_b64_e32 v[2:3], 0                                    // 000000007784: 7E043A80
	s_and_b32 s4, vcc_lo, s3                                   // 000000007788: 8B04036A
	s_mov_b32 s3, 0                                            // 00000000778C: BE830080
	s_and_saveexec_b32 s44, s4                                 // 000000007790: BEAC2004
	s_cbranch_execz 2399                                       // 000000007794: BFA5095F <__ockl_dm_alloc+0x2a14>
	v_dual_mov_b32 v3, 0 :: v_dual_bitop2_b32 v2, -2, v22 bitop3:0x40// 000000007798: CF212080 000000C2 02401603
	s_and_saveexec_b32 s3, s2                                  // 0000000077A4: BE832002
	s_cbranch_execz 7                                          // 0000000077A8: BFA50007 <__ockl_dm_alloc+0x4c8>
	v_mov_b32_e32 v3, v4                                       // 0000000077AC: 7E060304
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000077B0: BF870091
	v_lshlrev_b64_e32 v[10:11], 7, v[2:3]                      // 0000000077B4: 3E140487
	v_add_nc_u64_e32 v[10:11], s[16:17], v[10:11]              // 0000000077B8: 50141410
	global_load_b32 v3, v[10:11], off offset:2304 scope:SCOPE_DEV// 0000000077BC: EE05007C 00080003 0009000A
	s_wait_xcnt 0x0                                            // 0000000077C8: BFC50000
	s_or_b32 exec_lo, exec_lo, s3                              // 0000000077CC: 8C7E037E
	s_wait_loadcnt 0x0                                         // 0000000077D0: BFC00000
	v_readfirstlane_b32 s45, v3                                // 0000000077D4: 7E5A0503
	v_add_nc_u32_e32 v22, 2, v2                                // 0000000077D8: 4A2C0482
	s_mov_b32 s3, -1                                           // 0000000077DC: BE8300C1
	s_cmp_gt_u32 s45, 0x100ff                                  // 0000000077E0: BF08FF2D 000100FF
	s_cbranch_scc1 2375                                        // 0000000077E8: BFA20947 <__ockl_dm_alloc+0x2a08>
	v_mov_b32_e32 v3, v4                                       // 0000000077EC: 7E060304
	v_lshlrev_b64_e64 v[10:11], v22, 1                         // 0000000077F0: D51F000A 00010316
	v_mad_nc_u64_u32 v[54:55], 0x1800, v2, s[16:17]            // 0000000077F8: D6FA0036 004204FF 00001800
	v_mov_b32_e32 v11, v4                                      // 000000007804: 7E160304
	v_mad_nc_u64_u32 v[64:65], v2, 28, s[18:19]                // 000000007808: D6FA0040 00493902
	v_lshlrev_b64_e32 v[14:15], 7, v[2:3]                      // 000000007810: 3E1C0487
	v_mbcnt_lo_u32_b32 v87, exec_lo, 0                         // 000000007814: D71F0057 0001007E
	v_dual_mov_b32 v23, v4 :: v_dual_bitop2_b32 v10, 20, v10 bitop3:0x40// 00000000781C: CF212104 00000094 0A400A17
	v_cmp_ne_u32_e64 s3, 0, v2                                 // 000000007828: D44D0003 00020480
	v_dual_mov_b32 v24, v4 :: v_dual_mov_b32 v25, v4           // 000000007830: CA100104 18180104
	v_add_nc_u64_e32 v[68:69], s[16:17], v[14:15]              // 000000007838: 50881C10
	v_add_nc_u64_e32 v[66:67], 0x5800, v[54:55]                // 00000000783C: 50846CFF 00005800
	v_cmp_ne_u64_e64 s5, 0, v[10:11]                           // 000000007844: D45D0005 00021480
	v_cmp_eq_u32_e64 s4, 0, v87                                // 00000000784C: D44A0004 0002AE80
	s_bcnt1_i32_b32 s46, exec_lo                               // 000000007854: BEAE187E
	s_delay_alu instid0(VALU_DEP_1)                            // 000000007858: BF870001
	s_cmp_eq_u32 s45, 0                                        // 00000000785C: BF06802D
	s_mov_b32 s14, -1                                          // 000000007860: BE8E00C1
	s_cbranch_scc1 153                                         // 000000007864: BFA20099 <__ockl_dm_alloc+0x7cc>
	v_mov_b32_e32 v2, 0                                        // 000000007868: 7E040280
	s_and_saveexec_b32 s6, s4                                  // 00000000786C: BE862004
	s_cbranch_execz 3                                          // 000000007870: BFA50003 <__ockl_dm_alloc+0x580>
	global_load_b32 v2, v[68:69], off offset:256 scope:SCOPE_DEV// 000000007874: EE05007C 00080002 00010044
	s_wait_xcnt 0x0                                            // 000000007880: BFC50000
	s_or_b32 exec_lo, exec_lo, s6                              // 000000007884: 8C7E067E
	global_load_b32 v5, v[64:65], off offset:64                // 000000007888: EE05007C 00000005 00004040
	s_cvt_f32_u32 s6, s45                                      // 000000007894: BE86652D
	s_wait_loadcnt 0x1                                         // 000000007898: BFC00001
	v_readfirstlane_b32 s7, v2                                 // 00000000789C: 7E0E0502
	s_sub_co_i32 s10, 0, s45                                   // 0000000078A0: 818A2D80
	v_rcp_iflag_f32_e32 v3, s6                                 // 0000000078A4: 7E065606
	v_add_nc_u32_e32 v2, s7, v87                               // 0000000078A8: 4A04AE07
	s_delay_alu instid0(TRANS32_DEP_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_3)// 0000000078AC: BF8705A5
	v_readfirstlane_b32 s6, v3                                 // 0000000078B0: 7E0C0503
	s_mul_f32 s6, s6, 0x4f7ffffe                               // 0000000078B4: A206FF06 4F7FFFFE
	s_cvt_u32_f32 s6, s6                                       // 0000000078BC: BE866706
	s_delay_alu instid0(SALU_CYCLE_3) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 0000000078C0: BF87049B
	s_mul_i32 s10, s10, s6                                     // 0000000078C4: 960A060A
	s_mul_hi_u32 s7, s6, s10                                   // 0000000078C8: 96870A06
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 0000000078CC: BF8700B9
	s_add_co_i32 s12, s6, s7                                   // 0000000078D0: 810C0706
	s_mov_b32 s6, s45                                          // 0000000078D4: BE86002D
	v_mul_hi_u32 v3, v2, s12                                   // 0000000078D8: D72D0003 00001902
	v_mul_lo_u32 v3, v3, s45                                   // 0000000078E0: D72C0003 00005B03
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000078E8: BF870091
	v_sub_nc_u32_e32 v2, v2, v3                                // 0000000078EC: 4C040702
	v_subrev_nc_u32_e32 v3, s45, v2                            // 0000000078F0: 4E06042D
	v_cmp_le_u32_e32 vcc_lo, s45, v2                           // 0000000078F4: 7C96042D
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000078F8: BF870092
	v_cndmask_b32_e32 v2, v2, v3, vcc_lo                       // 0000000078FC: 02040702
	v_subrev_nc_u32_e32 v3, s45, v2                            // 000000007900: 4E06042D
	v_cmp_le_u32_e32 vcc_lo, s45, v2                           // 000000007904: 7C96042D
	s_delay_alu instid0(VALU_DEP_2)                            // 000000007908: BF870002
	v_cndmask_b32_e32 v10, v2, v3, vcc_lo                      // 00000000790C: 02140702
	v_mov_b64_e32 v[2:3], v[66:67]                             // 000000007910: 7E043B42
	s_delay_alu instid0(VALU_DEP_2)                            // 000000007914: BF870002
	v_mov_b32_e32 v11, v10                                     // 000000007918: 7E16030A
	s_mov_b32 s7, exec_lo                                      // 00000000791C: BE87007E
	s_wait_xcnt 0x0                                            // 000000007920: BFC50000
	v_cmpx_lt_u32_e32 0xff, v10                                // 000000007924: 7D9214FF 000000FF
	s_cbranch_execz 11                                         // 00000000792C: BFA5000B <__ockl_dm_alloc+0x65c>
	v_add_nc_u32_e32 v2, 0xffffff00, v10                       // 000000007930: 4A0414FF FFFFFF00
	v_and_b32_e32 v11, 0xff, v10                               // 000000007938: 361614FF 000000FF
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000007940: BF870092
	v_lshrrev_b32_e32 v2, 8, v2                                // 000000007944: 32040488
	v_mad_nc_u64_u32 v[2:3], v2, 24, v[54:55]                  // 000000007948: D6FA0002 04D93102
	global_load_b64 v[2:3], v[2:3], off offset:22528 scope:SCOPE_DEV// 000000007950: EE05407C 00080002 00580002
	s_wait_xcnt 0x0                                            // 00000000795C: BFC50000
	s_or_b32 exec_lo, exec_lo, s7                              // 000000007960: 8C7E077E
	s_wait_loadcnt 0x0                                         // 000000007964: BFC00000
	v_mad_nc_u64_u32 v[2:3], v11, 24, v[2:3]                   // 000000007968: D6FA0002 0409310B
	global_load_b32 v2, v[2:3], off offset:16 scope:SCOPE_DEV  // 000000007970: EE05007C 00080002 00001002
	s_wait_loadcnt 0x0                                         // 00000000797C: BFC00000
	v_cmp_lt_u32_e32 vcc_lo, v2, v5                            // 000000007980: 7C920B02
	s_cbranch_vccz 8                                           // 000000007984: BFA30008 <__ockl_dm_alloc+0x6a8>
	s_ctz_i32_b32 s7, vcc_lo                                   // 000000007988: BE87086A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000798C: BF870009
	s_lshl_b32 s7, s7, 2                                       // 000000007990: 84078207
	s_wait_xcnt 0x0                                            // 000000007994: BFC50000
	v_mov_b32_e32 v2, s7                                       // 000000007998: 7E040207
	ds_bpermute_b32 v2, v2, v10                                // 00000000799C: DACC0000 02000A02
	s_branch 2                                                 // 0000000079A4: BFA00002 <__ockl_dm_alloc+0x6b0>
	s_wait_xcnt 0x0                                            // 0000000079A8: BFC50000
	v_mov_b32_e32 v2, -1                                       // 0000000079AC: 7E0402C1
	s_wait_dscnt 0x0                                           // 0000000079B0: BFC60000
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_3) | instid1(SALU_CYCLE_1)// 0000000079B4: BF8704C1
	v_readfirstlane_b32 s10, v2                                // 0000000079B8: 7E140502
	s_mov_b32 s11, -1                                          // 0000000079BC: BE8B00C1
	s_cmp_eq_u32 s10, -1                                       // 0000000079C0: BF06C10A
	s_cselect_b32 s7, -1, 0                                    // 0000000079C4: 980780C1
	s_and_b32 vcc_lo, exec_lo, s7                              // 0000000079C8: 8B6A077E
	s_cbranch_vccnz 21                                         // 0000000079CC: BFA40015 <__ockl_dm_alloc+0x724>
	v_mov_b64_e32 v[2:3], v[66:67]                             // 0000000079D0: 7E043B42
	s_cmp_lt_u32 s10, 0x100                                    // 0000000079D4: BF0AFF0A 00000100
	s_cbranch_scc1 11                                          // 0000000079DC: BFA2000B <__ockl_dm_alloc+0x70c>
	s_add_co_i32 s11, s10, 0xffffff00                          // 0000000079E0: 810BFF0A FFFFFF00
	s_and_b32 s10, s10, 0xff                                   // 0000000079E8: 8B0AFF0A 000000FF
	s_lshr_b32 s11, s11, 8                                     // 0000000079F0: 850B880B
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000079F4: BF870009
	v_mad_nc_u64_u32 v[2:3], s11, 24, v[54:55]                 // 0000000079F8: D6FA0002 04D9300B
	global_load_b64 v[2:3], v[2:3], off offset:22528 scope:SCOPE_DEV// 000000007A00: EE05407C 00080002 00580002
	s_wait_loadcnt 0x0                                         // 000000007A0C: BFC00000
	s_wait_xcnt 0x0                                            // 000000007A10: BFC50000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000007A14: BF870001
	v_mad_nc_u64_u32 v[2:3], s10, 24, v[2:3]                   // 000000007A18: D6FA0002 0409300A
	s_mov_b32 s11, 0                                           // 000000007A20: BE8B0080
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000007A24: BF870009
	s_and_b32 vcc_lo, exec_lo, s11                             // 000000007A28: 8B6A0B7E
	s_cbranch_vccz 25                                          // 000000007A2C: BFA30019 <__ockl_dm_alloc+0x794>
	v_dual_mov_b32 v3, v4 :: v_dual_add_nc_u32 v2, s46, v10    // 000000007A30: CA200104 0302142E
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000007A38: BF870091
	v_mul_u64_e32 v[10:11], s[12:13], v[2:3]                   // 000000007A3C: 5414040C
	v_mul_lo_u32 v3, v11, s45                                  // 000000007A40: D72C0003 00005B0B
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000007A48: BF870091
	v_sub_nc_u32_e32 v2, v2, v3                                // 000000007A4C: 4C040702
	v_subrev_nc_u32_e32 v3, s45, v2                            // 000000007A50: 4E06042D
	v_cmp_le_u32_e32 vcc_lo, s45, v2                           // 000000007A54: 7C96042D
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000007A58: BF870092
	v_cndmask_b32_e32 v2, v2, v3, vcc_lo                       // 000000007A5C: 02040702
	v_subrev_nc_u32_e32 v3, s45, v2                            // 000000007A60: 4E06042D
	v_cmp_le_u32_e32 vcc_lo, s45, v2                           // 000000007A64: 7C96042D
	s_delay_alu instid0(VALU_DEP_2)                            // 000000007A68: BF870002
	v_cndmask_b32_e32 v10, v2, v3, vcc_lo                      // 000000007A6C: 02140702
	s_and_saveexec_b32 s10, s4                                 // 000000007A70: BE8A2004
	s_cbranch_execz 3                                          // 000000007A74: BFA50003 <__ockl_dm_alloc+0x784>
	global_store_b32 v[68:69], v10, off offset:256 scope:SCOPE_DEV// 000000007A78: EE06807C 05080000 00010044
	s_wait_xcnt 0x0                                            // 000000007A84: BFC50000
	s_or_b32 exec_lo, exec_lo, s10                             // 000000007A88: 8C7E0A7E
	s_sub_co_i32 s6, s6, s46                                   // 000000007A8C: 81862E06
	s_branch 2                                                 // 000000007A90: BFA00002 <__ockl_dm_alloc+0x79c>
	s_delay_alu instid0(VALU_DEP_1)                            // 000000007A94: BF870001
	v_mov_b64_e32 v[52:53], v[2:3]                             // 000000007A98: 7E683B02
	s_mov_b32 s10, -1                                          // 000000007A9C: BE8A00C1
	s_and_not1_b32 vcc_lo, exec_lo, s7                         // 000000007AA0: 916A077E
	s_mov_b32 s7, -1                                           // 000000007AA4: BE8700C1
	s_cbranch_vccnz 3                                          // 000000007AA8: BFA40003 <__ockl_dm_alloc+0x7b8>
	s_cmp_lt_i32 s6, 1                                         // 000000007AAC: BF048106
	s_mov_b32 s10, 0                                           // 000000007AB0: BE8A0080
	s_cselect_b32 s7, -1, 0                                    // 000000007AB4: 980780C1
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000007AB8: BF870009
	s_and_not1_b32 vcc_lo, exec_lo, s7                         // 000000007ABC: 916A077E
	s_cbranch_vccnz 65427                                      // 000000007AC0: BFA4FF93 <__ockl_dm_alloc+0x610>
	s_xor_b32 s6, s10, -1                                      // 000000007AC4: 8D06C10A
	s_branch 1                                                 // 000000007AC8: BFA00001 <__ockl_dm_alloc+0x7d0>
	s_mov_b32 s6, -1                                           // 000000007ACC: BE8600C1
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000007AD0: BF870009
	s_and_b32 vcc_lo, exec_lo, s6                              // 000000007AD4: 8B6A067E
	s_cbranch_vccz 2065                                        // 000000007AD8: BFA30811 <__ockl_dm_alloc+0x2820>
	v_mbcnt_lo_u32_b32 v2, exec_lo, 0                          // 000000007ADC: D71F0002 0001007E
	s_delay_alu instid0(VALU_DEP_1)                            // 000000007AE4: BF870001
	v_cmp_eq_u32_e64 s6, 0, v2                                 // 000000007AE8: D44A0006 00020480
	v_mov_b32_e32 v2, 0                                        // 000000007AF0: 7E040280
	s_delay_alu instid0(VALU_DEP_2)                            // 000000007AF4: BF870002
	s_and_saveexec_b32 s7, s6                                  // 000000007AF8: BE872006
	s_cbranch_execz 3                                          // 000000007AFC: BFA50003 <__ockl_dm_alloc+0x80c>
	global_load_b32 v2, v[68:69], off offset:2304 scope:SCOPE_DEV// 000000007B00: EE05007C 00080002 00090044
	s_wait_xcnt 0x0                                            // 000000007B0C: BFC50000
	s_or_b32 exec_lo, exec_lo, s7                              // 000000007B10: 8C7E077E
	s_wait_loadcnt 0x0                                         // 000000007B14: BFC00000
	v_readfirstlane_b32 s47, v2                                // 000000007B18: 7E5E0502
	s_cmp_eq_u32 s47, 0x10100                                  // 000000007B1C: BF06FF2F 00010100
	s_cbranch_scc1 991                                         // 000000007B24: BFA203DF <__ockl_dm_alloc+0x17a4>
	v_mov_b32_e32 v2, 0                                        // 000000007B28: 7E040280
	s_and_saveexec_b32 s7, s6                                  // 000000007B2C: BE872006
	s_cbranch_execz 7                                          // 000000007B30: BFA50007 <__ockl_dm_alloc+0x850>
	global_atomic_cmpswap_b32 v2, v[68:69], v[36:37], off offset:4352 th:TH_ATOMIC_RETURN scope:SCOPE_DEV// 000000007B34: EE0D007C 12180002 00110044
	s_wait_loadcnt 0x0                                         // 000000007B40: BFC00000
	v_cmp_ne_u32_e32 vcc_lo, 0, v2                             // 000000007B44: 7C9A0480
	v_cndmask_b32_e32 v2, 0x100, v2, vcc_lo                    // 000000007B48: 020404FF 00000100
	s_wait_xcnt 0x0                                            // 000000007B50: BFC50000
	s_or_b32 exec_lo, exec_lo, s7                              // 000000007B54: 8C7E077E
	s_delay_alu instid0(VALU_DEP_1)                            // 000000007B58: BF870001
	v_readfirstlane_b32 s56, v2                                // 000000007B5C: 7E700502
	s_cmp_lg_u32 s47, s56                                      // 000000007B60: BF07382F
	s_cbranch_scc1 978                                         // 000000007B64: BFA203D2 <__ockl_dm_alloc+0x17b0>
	v_mbcnt_lo_u32_b32 v3, exec_lo, 0                          // 000000007B68: D71F0003 0001007E
	v_mov_b32_e32 v2, 0                                        // 000000007B70: 7E040280
	s_delay_alu instid0(VALU_DEP_2)                            // 000000007B74: BF870002
	v_cmp_eq_u32_e64 s7, 0, v3                                 // 000000007B78: D44A0007 00020680
	s_and_saveexec_b32 s10, s7                                 // 000000007B80: BE8A2007
	s_cbranch_execz 3                                          // 000000007B84: BFA50003 <__ockl_dm_alloc+0x894>
	global_load_b32 v2, v[68:69], off offset:4352 scope:SCOPE_DEV// 000000007B88: EE05007C 00080002 00110044
	s_wait_xcnt 0x0                                            // 000000007B94: BFC50000
	s_or_b32 exec_lo, exec_lo, s10                             // 000000007B98: 8C7E0A7E
	s_wait_loadcnt 0x0                                         // 000000007B9C: BFC00000
	v_readfirstlane_b32 s58, v2                                // 000000007BA0: 7E740502
	s_mov_b32 s22, 2                                           // 000000007BA4: BE960082
	s_cmp_eq_u32 s58, 0x10100                                  // 000000007BA8: BF06FF3A 00010100
	s_cbranch_scc1 837                                         // 000000007BB0: BFA20345 <__ockl_dm_alloc+0x15c8>
	v_mov_b32_e32 v2, 1                                        // 000000007BB4: 7E040281
	s_and_saveexec_b32 s12, s7                                 // 000000007BB8: BE8C2007
	s_cbranch_execz 25                                         // 000000007BBC: BFA50019 <__ockl_dm_alloc+0x924>
	global_load_b64 v[28:29], v[68:69], off offset:8448 scope:SCOPE_DEV// 000000007BC0: EE05407C 0008001C 00210044
	s_sendmsg_rtn_b64 s[10:11], sendmsg(MSG_RTN_GET_REALTIME)  // 000000007BCC: BE8A4D83
	s_wait_loadcnt 0x0                                         // 000000007BD0: BFC00000
	s_wait_kmcnt 0x0                                           // 000000007BD4: BFC70000
	v_sub_nc_u64_e32 v[2:3], s[10:11], v[28:29]                // 000000007BD8: 5204380A
	s_delay_alu instid0(VALU_DEP_1)                            // 000000007BDC: BF870001
	v_cmp_lt_u64_e32 vcc_lo, 0x752f, v[2:3]                    // 000000007BE0: 7CB204FF 0000752F
	v_mov_b32_e32 v2, 1                                        // 000000007BE8: 7E040281
	s_wait_xcnt 0x0                                            // 000000007BEC: BFC50000
	s_and_saveexec_b32 s14, vcc_lo                             // 000000007BF0: BE8E206A
	s_cbranch_execz 9                                          // 000000007BF4: BFA50009 <__ockl_dm_alloc+0x91c>
	v_dual_mov_b32 v26, s10 :: v_dual_mov_b32 v27, s11         // 000000007BF8: CA10000A 1A1A000B
	global_atomic_cmpswap_b64 v[2:3], v[68:69], v[26:29], off offset:8448 th:TH_ATOMIC_RETURN scope:SCOPE_DEV// 000000007C00: EE10807C 0D180002 00210044
	s_wait_loadcnt 0x0                                         // 000000007C0C: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[2:3], v[28:29]                  // 000000007C10: 7CB43902
	v_cndmask_b32_e64 v2, 1, 2, vcc_lo                         // 000000007C14: D5010002 01A90481
	s_wait_xcnt 0x0                                            // 000000007C1C: BFC50000
	s_or_b32 exec_lo, exec_lo, s14                             // 000000007C20: 8C7E0E7E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000007C24: BF870099
	s_or_b32 exec_lo, exec_lo, s12                             // 000000007C28: 8C7E0C7E
	v_readfirstlane_b32 s57, v2                                // 000000007C2C: 7E720502
	s_mov_b32 s22, 1                                           // 000000007C30: BE960081
	s_cmp_eq_u32 s57, 1                                        // 000000007C34: BF068139
	s_cbranch_scc1 803                                         // 000000007C38: BFA20323 <__ockl_dm_alloc+0x15c8>
	v_mov_b32_e32 v3, 0                                        // 000000007C3C: 7E060280
	s_delay_alu instid0(VALU_DEP_1)                            // 000000007C40: BF870001
	v_mov_b32_e32 v2, v3                                       // 000000007C44: 7E040303
	s_and_saveexec_b32 s59, s7                                 // 000000007C48: BEBB2007
	s_cbranch_execz 350                                        // 000000007C4C: BFA5015E <__ockl_dm_alloc+0xec8>
	s_load_b64 s[22:23], s[8:9], 0x50                          // 000000007C50: F4002584 F8000050
	v_readfirstlane_b32 s10, v82                               // 000000007C58: 7E140552
	v_mov_b64_e32 v[2:3], 0                                    // 000000007C5C: 7E043A80
	s_delay_alu instid0(VALU_DEP_2)                            // 000000007C60: BF870002
	v_cmp_eq_u32_e64 s10, s10, v82                             // 000000007C64: D44A000A 0002A40A
	s_and_saveexec_b32 s11, s10                                // 000000007C6C: BE8B200A
	s_cbranch_execz 79                                         // 000000007C70: BFA5004F <__ockl_dm_alloc+0xab0>
	s_wait_kmcnt 0x0                                           // 000000007C74: BFC70000
	global_load_b64 v[28:29], v4, s[22:23] offset:24 scope:SCOPE_SYS// 000000007C78: EE054016 000C001C 00001804
	s_wait_loadcnt 0x0                                         // 000000007C84: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000007C88: EE0AC07C 000C0000 00000000
	s_clause 0x1                                               // 000000007C94: BF850001
	global_load_b64 v[2:3], v4, s[22:23] offset:40             // 000000007C98: EE054016 00000002 00002804
	global_load_b64 v[10:11], v4, s[22:23]                     // 000000007CA4: EE054016 0000000A 00000004
	s_mov_b32 s12, exec_lo                                     // 000000007CB0: BE8C007E
	s_wait_loadcnt 0x1                                         // 000000007CB4: BFC00001
	v_and_b32_e32 v2, v2, v28                                  // 000000007CB8: 36043902
	v_and_b32_e32 v3, v3, v29                                  // 000000007CBC: 36063B03
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000007CC0: BF8700A1
	v_mul_u64_e32 v[2:3], 24, v[2:3]                           // 000000007CC4: 54040498
	s_wait_loadcnt 0x0                                         // 000000007CC8: BFC00000
	v_add_nc_u64_e32 v[2:3], v[10:11], v[2:3]                  // 000000007CCC: 5004050A
	global_load_b64 v[26:27], v[2:3], off scope:SCOPE_SYS      // 000000007CD0: EE05407C 000C001A 00000002
	s_wait_xcnt 0x0                                            // 000000007CDC: BFC50000
	s_wait_loadcnt 0x0                                         // 000000007CE0: BFC00000
	global_atomic_cmpswap_b64 v[2:3], v4, v[26:29], s[22:23] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000007CE4: EE108016 0D1C0002 00001804
	s_wait_loadcnt 0x0                                         // 000000007CF0: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000007CF4: EE0AC07C 000C0000 00000000
	s_wait_xcnt 0x0                                            // 000000007D00: BFC50000
	v_cmpx_ne_u64_e64 v[2:3], v[28:29]                         // 000000007D04: D4DD007E 00023902
	s_cbranch_execz 38                                         // 000000007D0C: BFA50026 <__ockl_dm_alloc+0xaa8>
	s_mov_b32 s14, 0                                           // 000000007D10: BE8E0080
	s_sleep 1                                                  // 000000007D14: BF830001
	s_clause 0x1                                               // 000000007D18: BF850001
	global_load_b64 v[10:11], v4, s[22:23] offset:40           // 000000007D1C: EE054016 0000000A 00002804
	global_load_b64 v[14:15], v4, s[22:23]                     // 000000007D28: EE054016 0000000E 00000004
	v_mov_b64_e32 v[28:29], v[2:3]                             // 000000007D34: 7E383B02
	s_wait_loadcnt 0x1                                         // 000000007D38: BFC00001
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000007D3C: BF870111
	v_and_b32_e32 v2, v10, v28                                 // 000000007D40: 3604390A
	v_and_b32_e32 v5, v11, v29                                 // 000000007D44: 360A3B0B
	s_wait_loadcnt 0x0                                         // 000000007D48: BFC00000
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000007D4C: BF870092
	v_mad_nc_u64_u32 v[2:3], v2, 24, v[14:15]                  // 000000007D50: D6FA0002 04393102
	v_mad_u32 v3, v5, 24, v3                                   // 000000007D58: D6350003 040D3105
	global_load_b64 v[26:27], v[2:3], off scope:SCOPE_SYS      // 000000007D60: EE05407C 000C001A 00000002
	s_wait_xcnt 0x0                                            // 000000007D6C: BFC50000
	s_wait_loadcnt 0x0                                         // 000000007D70: BFC00000
	global_atomic_cmpswap_b64 v[2:3], v4, v[26:29], s[22:23] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000007D74: EE108016 0D1C0002 00001804
	s_wait_loadcnt 0x0                                         // 000000007D80: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000007D84: EE0AC07C 000C0000 00000000
	v_cmp_eq_u64_e32 vcc_lo, v[2:3], v[28:29]                  // 000000007D90: 7CB43902
	s_or_b32 s14, vcc_lo, s14                                  // 000000007D94: 8C0E0E6A
	s_wait_xcnt 0x0                                            // 000000007D98: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s14                       // 000000007D9C: 917E0E7E
	s_cbranch_execnz 65500                                     // 000000007DA0: BFA6FFDC <__ockl_dm_alloc+0xa14>
	s_or_b32 exec_lo, exec_lo, s14                             // 000000007DA4: 8C7E0E7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000007DA8: BF870009
	s_or_b32 exec_lo, exec_lo, s12                             // 000000007DAC: 8C7E0C7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000007DB0: BF870009
	s_or_b32 exec_lo, exec_lo, s11                             // 000000007DB4: 8C7E0B7E
	s_wait_kmcnt 0x0                                           // 000000007DB8: BFC70000
	s_clause 0x1                                               // 000000007DBC: BF850001
	global_load_b64 v[10:11], v4, s[22:23] offset:40           // 000000007DC0: EE054016 0000000A 00002804
	global_load_b128 v[26:29], v4, s[22:23]                    // 000000007DCC: EE05C016 0000001A 00000004
	v_readfirstlane_b32 s24, v2                                // 000000007DD8: 7E300502
	v_readfirstlane_b32 s25, v3                                // 000000007DDC: 7E320503
	s_mov_b32 s11, exec_lo                                     // 000000007DE0: BE8B007E
	s_wait_loadcnt 0x1                                         // 000000007DE4: BFC00001
	v_and_b32_e32 v14, s24, v10                                // 000000007DE8: 361C1418
	v_and_b32_e32 v15, s25, v11                                // 000000007DEC: 361E1619
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000007DF0: BF8700A1
	v_mul_u64_e32 v[2:3], 24, v[14:15]                         // 000000007DF4: 54041C98
	s_wait_loadcnt 0x0                                         // 000000007DF8: BFC00000
	v_add_nc_u64_e32 v[2:3], v[26:27], v[2:3]                  // 000000007DFC: 5004051A
	s_wait_xcnt 0x0                                            // 000000007E00: BFC50000
	s_and_saveexec_b32 s12, s10                                // 000000007E04: BE8C200A
	s_cbranch_execz 5                                          // 000000007E08: BFA50005 <__ockl_dm_alloc+0xb20>
	v_dual_mov_b32 v10, s11 :: v_dual_mov_b32 v11, v4          // 000000007E0C: CA10000B 0A0A0104
	global_store_b128 v[2:3], v[10:13], off offset:8           // 000000007E14: EE07407C 05000000 00000802
	s_wait_xcnt 0x0                                            // 000000007E20: BFC50000
	s_or_b32 exec_lo, exec_lo, s12                             // 000000007E24: 8C7E0C7E
	v_lshlrev_b64_e32 v[14:15], 12, v[14:15]                   // 000000007E28: 3E1C1C8C
	s_mov_b32 s14, s13                                         // 000000007E2C: BE8E000D
	s_mov_b32 s15, s13                                         // 000000007E30: BE8F000D
	s_mov_b32 s12, s13                                         // 000000007E34: BE8C000D
	v_mov_b64_e32 v[98:99], s[14:15]                           // 000000007E38: 7EC43A0E
	v_mov_b64_e32 v[96:97], s[12:13]                           // 000000007E3C: 7EC03A0C
	v_lshlrev_b32_e32 v10, 6, v82                              // 000000007E40: 3014A486
	v_add_nc_u64_e32 v[18:19], v[28:29], v[14:15]              // 000000007E44: 50241D1C
	v_dual_mov_b32 v14, v4 :: v_dual_mov_b32 v15, v4           // 000000007E48: CA100104 0E0E0104
	v_mov_b32_e32 v17, v4                                      // 000000007E50: 7E220304
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_4)// 000000007E54: BF870213
	v_readfirstlane_b32 s60, v18                               // 000000007E58: 7E780512
	v_readfirstlane_b32 s61, v19                               // 000000007E5C: 7E7A0513
	s_clause 0x3                                               // 000000007E60: BF850003
	global_store_b128 v10, v[14:17], s[60:61]                  // 000000007E64: EE07403C 07000000 0000000A
	global_store_b128 v10, v[96:99], s[60:61] offset:16        // 000000007E70: EE07403C 30000000 0000100A
	global_store_b128 v10, v[96:99], s[60:61] offset:32        // 000000007E7C: EE07403C 30000000 0000200A
	global_store_b128 v10, v[96:99], s[60:61] offset:48        // 000000007E88: EE07403C 30000000 0000300A
	s_wait_xcnt 0x0                                            // 000000007E94: BFC50000
	s_and_saveexec_b32 s11, s10                                // 000000007E98: BE8B200A
	s_cbranch_execz 103                                        // 000000007E9C: BFA50067 <__ockl_dm_alloc+0xd3c>
	s_clause 0x1                                               // 000000007EA0: BF850001
	global_load_b64 v[98:99], v4, s[22:23] offset:32 scope:SCOPE_SYS// 000000007EA4: EE054016 000C0062 00002004
	global_load_b64 v[14:15], v4, s[22:23] offset:40           // 000000007EB0: EE054016 0000000E 00002804
	s_mov_b32 s12, exec_lo                                     // 000000007EBC: BE8C007E
	v_dual_mov_b32 v96, s24 :: v_dual_mov_b32 v97, s25         // 000000007EC0: CA100018 60600019
	s_wait_loadcnt 0x0                                         // 000000007EC8: BFC00000
	v_and_b32_e32 v15, s25, v15                                // 000000007ECC: 361E1E19
	v_and_b32_e32 v14, s24, v14                                // 000000007ED0: 361C1C18
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000007ED4: BF870091
	v_mul_u64_e32 v[14:15], 24, v[14:15]                       // 000000007ED8: 541C1C98
	v_add_nc_u64_e32 v[14:15], v[26:27], v[14:15]              // 000000007EDC: 501C1D1A
	global_store_b64 v[14:15], v[98:99], off                   // 000000007EE0: EE06C07C 31000000 0000000E
	global_wb scope:SCOPE_SYS                                  // 000000007EEC: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000007EF8: BFC10000
	s_wait_xcnt 0x0                                            // 000000007EFC: BFC50000
	global_atomic_cmpswap_b64 v[28:29], v4, v[96:99], s[22:23] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000007F00: EE108016 301C001C 00002004
	s_wait_loadcnt 0x0                                         // 000000007F0C: BFC00000
	v_cmpx_ne_u64_e64 v[28:29], v[98:99]                       // 000000007F10: D4DD007E 0002C51C
	s_cbranch_execz 22                                         // 000000007F18: BFA50016 <__ockl_dm_alloc+0xc74>
	s_mov_b32 s14, 0                                           // 000000007F1C: BE8E0080
	v_dual_mov_b32 v26, s24 :: v_dual_mov_b32 v27, s25         // 000000007F20: CA100018 1A1A0019
	s_sleep 1                                                  // 000000007F28: BF830001
	global_store_b64 v[14:15], v[28:29], off                   // 000000007F2C: EE06C07C 0E000000 0000000E
	global_wb scope:SCOPE_SYS                                  // 000000007F38: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000007F44: BFC10000
	s_wait_xcnt 0x0                                            // 000000007F48: BFC50000
	global_atomic_cmpswap_b64 v[26:27], v4, v[26:29], s[22:23] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000007F4C: EE108016 0D1C001A 00002004
	s_wait_loadcnt 0x0                                         // 000000007F58: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[26:27], v[28:29]                // 000000007F5C: 7CB4391A
	v_mov_b64_e32 v[28:29], v[26:27]                           // 000000007F60: 7E383B1A
	s_or_b32 s14, vcc_lo, s14                                  // 000000007F64: 8C0E0E6A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000007F68: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s14                       // 000000007F6C: 917E0E7E
	s_cbranch_execnz 65515                                     // 000000007F70: BFA6FFEB <__ockl_dm_alloc+0xc20>
	s_or_b32 exec_lo, exec_lo, s12                             // 000000007F74: 8C7E0C7E
	global_load_b64 v[14:15], v4, s[22:23] offset:16           // 000000007F78: EE054016 0000000E 00001004
	s_mov_b32 s14, exec_lo                                     // 000000007F84: BE8E007E
	s_mov_b32 s12, exec_lo                                     // 000000007F88: BE8C007E
	v_mbcnt_lo_u32_b32 v5, s14, 0                              // 000000007F8C: D71F0005 0001000E
	s_wait_xcnt 0x0                                            // 000000007F94: BFC50000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000007F98: BF870001
	v_cmpx_eq_u32_e32 0, v5                                    // 000000007F9C: 7D940A80
	s_cbranch_execz 12                                         // 000000007FA0: BFA5000C <__ockl_dm_alloc+0xcd4>
	s_bcnt1_i32_b32 s14, s14                                   // 000000007FA4: BE8E180E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000007FA8: BF870009
	v_dual_mov_b32 v27, v4 :: v_dual_mov_b32 v26, s14          // 000000007FAC: CA100104 1B1A000E
	global_wb scope:SCOPE_SYS                                  // 000000007FB4: EE0B007C 000C0000 00000000
	s_wait_loadcnt 0x0                                         // 000000007FC0: BFC00000
	s_wait_storecnt 0x0                                        // 000000007FC4: BFC10000
	global_atomic_add_u64 v[14:15], v[26:27], off offset:8 scope:SCOPE_SYS// 000000007FC8: EE10C07C 0D0C0000 0000080E
	s_wait_xcnt 0x0                                            // 000000007FD4: BFC50000
	s_or_b32 exec_lo, exec_lo, s12                             // 000000007FD8: 8C7E0C7E
	s_wait_loadcnt 0x0                                         // 000000007FDC: BFC00000
	global_load_b64 v[26:27], v[14:15], off offset:16          // 000000007FE0: EE05407C 0000001A 0000100E
	s_wait_loadcnt 0x0                                         // 000000007FEC: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, 0, v[26:27]                       // 000000007FF0: 7CB43480
	s_cbranch_vccnz 17                                         // 000000007FF4: BFA40011 <__ockl_dm_alloc+0xd3c>
	global_load_b32 v14, v[14:15], off offset:24               // 000000007FF8: EE05007C 0000000E 0000180E
	s_wait_xcnt 0x0                                            // 000000008004: BFC50000
	v_mov_b32_e32 v15, v4                                      // 000000008008: 7E1E0304
	s_wait_loadcnt 0x0                                         // 00000000800C: BFC00000
	v_readfirstlane_b32 s12, v14                               // 000000008010: 7E18050E
	global_wb scope:SCOPE_SYS                                  // 000000008014: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000008020: BFC10000
	global_store_b64 v[26:27], v[14:15], off scope:SCOPE_SYS   // 000000008024: EE06C07C 070C0000 0000001A
	s_and_b32 m0, s12, 0xffffff                                // 000000008030: 8B7DFF0C 00FFFFFF
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000008038: BFB60001
	s_wait_xcnt 0x0                                            // 00000000803C: BFC50000
	s_or_b32 exec_lo, exec_lo, s11                             // 000000008040: 8C7E0B7E
	v_mov_b32_e32 v11, v4                                      // 000000008044: 7E160304
	s_delay_alu instid0(VALU_DEP_1)                            // 000000008048: BF870001
	v_add_nc_u64_e32 v[10:11], v[18:19], v[10:11]              // 00000000804C: 50141512
	v_mov_b32_e32 v5, 1                                        // 000000008050: 7E0A0281
	s_and_saveexec_b32 s11, s10                                // 000000008054: BE8B200A
	s_cbranch_execz 8                                          // 000000008058: BFA50008 <__ockl_dm_alloc+0xd7c>
	global_load_b32 v5, v[2:3], off offset:20 scope:SCOPE_SYS  // 00000000805C: EE05007C 000C0005 00001402
	s_wait_loadcnt 0x0                                         // 000000008068: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000806C: EE0AC07C 000C0000 00000000
	v_and_b32_e32 v5, 1, v5                                    // 000000008078: 360A0A81
	s_wait_xcnt 0x0                                            // 00000000807C: BFC50000
	s_or_b32 exec_lo, exec_lo, s11                             // 000000008080: 8C7E0B7E
	s_delay_alu instid0(VALU_DEP_1)                            // 000000008084: BF870001
	v_readfirstlane_b32 s11, v5                                // 000000008088: 7E160505
	s_cmp_eq_u32 s11, 0                                        // 00000000808C: BF06800B
	s_cbranch_scc1 3                                           // 000000008090: BFA20003 <__ockl_dm_alloc+0xda0>
	s_mov_b32 s11, 0                                           // 000000008094: BE8B0080
	s_sleep 1                                                  // 000000008098: BF830001
	s_branch 1                                                 // 00000000809C: BFA00001 <__ockl_dm_alloc+0xda4>
	s_mov_b32 s11, -1                                          // 0000000080A0: BE8B00C1
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000080A4: BF870009
	s_and_not1_b32 vcc_lo, exec_lo, s11                        // 0000000080A8: 916A0B7E
	s_cbranch_vccnz 65512                                      // 0000000080AC: BFA4FFE8 <__ockl_dm_alloc+0xd50>
	global_load_b64 v[2:3], v[10:11], off                      // 0000000080B0: EE05407C 00000002 0000000A
	s_wait_xcnt 0x0                                            // 0000000080BC: BFC50000
	s_and_saveexec_b32 s12, s10                                // 0000000080C0: BE8C200A
	s_cbranch_execz 63                                         // 0000000080C4: BFA5003F <__ockl_dm_alloc+0xec4>
	s_clause 0x2                                               // 0000000080C8: BF850002
	global_load_b64 v[10:11], v4, s[22:23] offset:40           // 0000000080CC: EE054016 0000000A 00002804
	global_load_b64 v[98:99], v4, s[22:23] offset:24 scope:SCOPE_SYS// 0000000080D8: EE054016 000C0062 00001804
	global_load_b64 v[14:15], v4, s[22:23]                     // 0000000080E4: EE054016 0000000E 00000004
	s_wait_loadcnt 0x2                                         // 0000000080F0: BFC00002
	v_readfirstlane_b32 s14, v10                               // 0000000080F4: 7E1C050A
	v_readfirstlane_b32 s15, v11                               // 0000000080F8: 7E1E050B
	s_add_nc_u64 s[10:11], s[14:15], 1                         // 0000000080FC: A98A810E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 000000008100: BF870499
	s_add_nc_u64 s[24:25], s[10:11], s[24:25]                  // 000000008104: A998180A
	s_cmp_eq_u64 s[24:25], 0                                   // 000000008108: BF108018
	s_cselect_b32 s11, s11, s25                                // 00000000810C: 980B190B
	s_cselect_b32 s10, s10, s24                                // 000000008110: 980A180A
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 000000008114: BF8704A9
	v_dual_mov_b32 v97, s11 :: v_dual_mov_b32 v96, s10         // 000000008118: CA10000B 6160000A
	s_and_b64 s[14:15], s[10:11], s[14:15]                     // 000000008120: 8B8E0E0A
	s_mul_u64 s[14:15], s[14:15], 24                           // 000000008124: AA8E980E
	s_wait_loadcnt 0x0                                         // 000000008128: BFC00000
	v_add_nc_u64_e32 v[10:11], s[14:15], v[14:15]              // 00000000812C: 50141C0E
	global_store_b64 v[10:11], v[98:99], off                   // 000000008130: EE06C07C 31000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 00000000813C: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000008148: BFC10000
	s_wait_xcnt 0x0                                            // 00000000814C: BFC50000
	global_atomic_cmpswap_b64 v[28:29], v4, v[96:99], s[22:23] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000008150: EE108016 301C001C 00001804
	s_wait_loadcnt 0x0                                         // 00000000815C: BFC00000
	v_cmp_ne_u64_e32 vcc_lo, v[28:29], v[98:99]                // 000000008160: 7CBAC51C
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 000000008164: 8B7E6A7E
	s_cbranch_execz 22                                         // 000000008168: BFA50016 <__ockl_dm_alloc+0xec4>
	s_mov_b32 s14, 0                                           // 00000000816C: BE8E0080
	v_dual_mov_b32 v26, s10 :: v_dual_mov_b32 v27, s11         // 000000008170: CA10000A 1A1A000B
	s_sleep 1                                                  // 000000008178: BF830001
	global_store_b64 v[10:11], v[28:29], off                   // 00000000817C: EE06C07C 0E000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 000000008188: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000008194: BFC10000
	s_wait_xcnt 0x0                                            // 000000008198: BFC50000
	global_atomic_cmpswap_b64 v[14:15], v4, v[26:29], s[22:23] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000819C: EE108016 0D1C000E 00001804
	s_wait_loadcnt 0x0                                         // 0000000081A8: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[14:15], v[28:29]                // 0000000081AC: 7CB4390E
	v_mov_b64_e32 v[28:29], v[14:15]                           // 0000000081B0: 7E383B0E
	s_or_b32 s14, vcc_lo, s14                                  // 0000000081B4: 8C0E0E6A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000081B8: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s14                       // 0000000081BC: 917E0E7E
	s_cbranch_execnz 65515                                     // 0000000081C0: BFA6FFEB <__ockl_dm_alloc+0xe70>
	s_or_b32 exec_lo, exec_lo, s12                             // 0000000081C4: 8C7E0C7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000081C8: BF870009
	s_or_b32 exec_lo, exec_lo, s59                             // 0000000081CC: 8C7E3B7E
	s_wait_loadcnt 0x0                                         // 0000000081D0: BFC00000
	v_readfirstlane_b32 s14, v2                                // 0000000081D4: 7E1C0502
	v_readfirstlane_b32 s15, v3                                // 0000000081D8: 7E1E0503
	s_cmp_eq_u64 s[14:15], 0                                   // 0000000081DC: BF10800E
	s_cbranch_scc1 439                                         // 0000000081E0: BFA201B7 <__ockl_dm_alloc+0x15c0>
	s_mov_b32 s11, exec_lo                                     // 0000000081E4: BE8B007E
	s_mov_b32 s10, exec_lo                                     // 0000000081E8: BE8A007E
	v_mbcnt_lo_u32_b32 v5, s11, 0                              // 0000000081EC: D71F0005 0001000B
	s_delay_alu instid0(VALU_DEP_1)                            // 0000000081F4: BF870001
	v_cmpx_gt_u32_e32 0x300, v5                                // 0000000081F8: 7D980AFF 00000300
	s_cbranch_execz 19                                         // 000000008200: BFA50013 <__ockl_dm_alloc+0xf50>
	v_dual_mov_b32 v3, v4 :: v_dual_lshlrev_b32 v2, 3, v5      // 000000008204: CA220104 03020A83
	s_bcnt1_i32_b32 s11, s11                                   // 00000000820C: BE8B180B
	s_mov_b32 s22, 0                                           // 000000008210: BE960080
	s_lshl_b32 s12, s11, 3                                     // 000000008214: 840C830B
	s_delay_alu instid0(VALU_DEP_1)                            // 000000008218: BF870001
	v_add_nc_u64_e32 v[2:3], s[14:15], v[2:3]                  // 00000000821C: 5004040E
	v_add_nc_u32_e32 v5, s11, v5                               // 000000008220: 4A0A0A0B
	global_store_b64 v[2:3], v[34:35], off                     // 000000008224: EE06C07C 11000000 00000002
	s_wait_xcnt 0x0                                            // 000000008230: BFC50000
	v_add_nc_u64_e32 v[2:3], s[12:13], v[2:3]                  // 000000008234: 5004040C
	v_cmp_lt_u32_e32 vcc_lo, 0x2ff, v5                         // 000000008238: 7C920AFF 000002FF
	s_or_b32 s22, vcc_lo, s22                                  // 000000008240: 8C16166A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000008244: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s22                       // 000000008248: 917E167E
	s_cbranch_execnz 65524                                     // 00000000824C: BFA6FFF4 <__ockl_dm_alloc+0xf20>
	s_or_b32 exec_lo, exec_lo, s10                             // 000000008250: 8C7E0A7E
	v_mov_b32_e32 v2, s58                                      // 000000008254: 7E04023A
	s_and_saveexec_b32 s10, s7                                 // 000000008258: BE8A2007
	s_cbranch_execz 3                                          // 00000000825C: BFA50003 <__ockl_dm_alloc+0xf6c>
	global_load_b32 v2, v[68:69], off offset:4352 scope:SCOPE_DEV// 000000008260: EE05007C 00080002 00110044
	s_wait_xcnt 0x0                                            // 00000000826C: BFC50000
	s_or_b32 exec_lo, exec_lo, s10                             // 000000008270: 8C7E0A7E
	s_wait_loadcnt 0x0                                         // 000000008274: BFC00000
	v_readfirstlane_b32 s58, v2                                // 000000008278: 7E740502
	s_mov_b32 s11, -1                                          // 00000000827C: BE8B00C1
	s_cmp_lg_u32 s58, 0x10100                                  // 000000008280: BF07FF3A 00010100
	s_cbranch_scc0 39                                          // 000000008288: BFA10027 <__ockl_dm_alloc+0x1028>
	v_mov_b32_e32 v2, s57                                      // 00000000828C: 7E040239
	s_and_saveexec_b32 s10, s7                                 // 000000008290: BE8A2007
	s_cbranch_execz 27                                         // 000000008294: BFA5001B <__ockl_dm_alloc+0x1004>
	s_add_co_i32 s11, s58, 0xffffff00                          // 000000008298: 810BFF3A FFFFFF00
	v_dual_mov_b32 v2, s14 :: v_dual_mov_b32 v3, s15           // 0000000082A0: CA10000E 0202000F
	s_lshr_b32 s11, s11, 8                                     // 0000000082A8: 850B880B
	v_mov_b32_e32 v5, v4                                       // 0000000082AC: 7E0A0304
	v_mad_nc_u64_u32 v[10:11], s11, 24, v[54:55]               // 0000000082B0: D6FA000A 04D9300B
	global_atomic_cmpswap_b64 v[2:3], v[10:11], v[2:5], off offset:22528 th:TH_ATOMIC_RETURN scope:SCOPE_DEV// 0000000082B8: EE10807C 01180002 0058000A
	s_wait_loadcnt 0x0                                         // 0000000082C4: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, 0, v[2:3]                         // 0000000082C8: 7CB40480
	s_wait_xcnt 0x0                                            // 0000000082CC: BFC50000
	v_mov_b32_e32 v2, s57                                      // 0000000082D0: 7E040239
	s_and_saveexec_b32 s11, vcc_lo                             // 0000000082D4: BE8B206A
	s_cbranch_execz 8                                          // 0000000082D8: BFA50008 <__ockl_dm_alloc+0xffc>
	global_wb scope:SCOPE_DEV                                  // 0000000082DC: EE0B007C 00080000 00000000
	s_wait_storecnt 0x0                                        // 0000000082E8: BFC10000
	global_atomic_add_u32 v[68:69], v84, off offset:4352 scope:SCOPE_DEV// 0000000082EC: EE0D407C 2A080000 00110044
	v_mov_b32_e32 v2, 0                                        // 0000000082F8: 7E040280
	s_wait_xcnt 0x0                                            // 0000000082FC: BFC50000
	s_or_b32 exec_lo, exec_lo, s11                             // 000000008300: 8C7E0B7E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000008304: BF870099
	s_or_b32 exec_lo, exec_lo, s10                             // 000000008308: 8C7E0A7E
	v_readfirstlane_b32 s11, v2                                // 00000000830C: 7E160502
	s_cmp_eq_u32 s11, 0                                        // 000000008310: BF06800B
	s_cbranch_scc1 6                                           // 000000008314: BFA20006 <__ockl_dm_alloc+0x1030>
	s_mov_b32 s10, 0                                           // 000000008318: BE8A0080
	s_mov_b32 s57, s11                                         // 00000000831C: BEB9000B
	s_sleep 2                                                  // 000000008320: BF830002
	s_branch 3                                                 // 000000008324: BFA00003 <__ockl_dm_alloc+0x1034>
	s_mov_b32 s10, -1                                          // 000000008328: BE8A00C1
	s_branch 2                                                 // 00000000832C: BFA00002 <__ockl_dm_alloc+0x1038>
	s_mov_b32 s10, -1                                          // 000000008330: BE8A00C1
	s_mov_b32 s11, 0                                           // 000000008334: BE8B0080
	s_and_b32 vcc_lo, exec_lo, s10                             // 000000008338: 8B6A0A7E
	s_cbranch_vccz 65477                                       // 00000000833C: BFA3FFC5 <__ockl_dm_alloc+0xf54>
	s_and_b32 vcc_lo, exec_lo, s11                             // 000000008340: 8B6A0B7E
	s_mov_b32 s10, 0                                           // 000000008344: BE8A0080
	s_cbranch_vccz 347                                         // 000000008348: BFA3015B <__ockl_dm_alloc+0x15b8>
	s_and_saveexec_b32 s24, s7                                 // 00000000834C: BE982007
	s_cbranch_execz 343                                        // 000000008350: BFA50157 <__ockl_dm_alloc+0x15b0>
	s_load_b64 s[10:11], s[8:9], 0x50                          // 000000008354: F4002284 F8000050
	v_readfirstlane_b32 s7, v82                                // 00000000835C: 7E0E0552
	v_mov_b64_e32 v[2:3], 0                                    // 000000008360: 7E043A80
	s_delay_alu instid0(VALU_DEP_2)                            // 000000008364: BF870002
	v_cmp_eq_u32_e64 s7, s7, v82                               // 000000008368: D44A0007 0002A407
	s_and_saveexec_b32 s12, s7                                 // 000000008370: BE8C2007
	s_cbranch_execz 79                                         // 000000008374: BFA5004F <__ockl_dm_alloc+0x11b4>
	s_wait_kmcnt 0x0                                           // 000000008378: BFC70000
	global_load_b64 v[28:29], v4, s[10:11] offset:24 scope:SCOPE_SYS// 00000000837C: EE05400A 000C001C 00001804
	s_wait_loadcnt 0x0                                         // 000000008388: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000838C: EE0AC07C 000C0000 00000000
	s_clause 0x1                                               // 000000008398: BF850001
	global_load_b64 v[2:3], v4, s[10:11] offset:40             // 00000000839C: EE05400A 00000002 00002804
	global_load_b64 v[10:11], v4, s[10:11]                     // 0000000083A8: EE05400A 0000000A 00000004
	s_mov_b32 s22, exec_lo                                     // 0000000083B4: BE96007E
	s_wait_loadcnt 0x1                                         // 0000000083B8: BFC00001
	v_and_b32_e32 v2, v2, v28                                  // 0000000083BC: 36043902
	v_and_b32_e32 v3, v3, v29                                  // 0000000083C0: 36063B03
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 0000000083C4: BF8700A1
	v_mul_u64_e32 v[2:3], 24, v[2:3]                           // 0000000083C8: 54040498
	s_wait_loadcnt 0x0                                         // 0000000083CC: BFC00000
	v_add_nc_u64_e32 v[2:3], v[10:11], v[2:3]                  // 0000000083D0: 5004050A
	global_load_b64 v[26:27], v[2:3], off scope:SCOPE_SYS      // 0000000083D4: EE05407C 000C001A 00000002
	s_wait_xcnt 0x0                                            // 0000000083E0: BFC50000
	s_wait_loadcnt 0x0                                         // 0000000083E4: BFC00000
	global_atomic_cmpswap_b64 v[2:3], v4, v[26:29], s[10:11] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 0000000083E8: EE10800A 0D1C0002 00001804
	s_wait_loadcnt 0x0                                         // 0000000083F4: BFC00000
	global_inv scope:SCOPE_SYS                                 // 0000000083F8: EE0AC07C 000C0000 00000000
	s_wait_xcnt 0x0                                            // 000000008404: BFC50000
	v_cmpx_ne_u64_e64 v[2:3], v[28:29]                         // 000000008408: D4DD007E 00023902
	s_cbranch_execz 38                                         // 000000008410: BFA50026 <__ockl_dm_alloc+0x11ac>
	s_mov_b32 s23, 0                                           // 000000008414: BE970080
	s_sleep 1                                                  // 000000008418: BF830001
	s_clause 0x1                                               // 00000000841C: BF850001
	global_load_b64 v[10:11], v4, s[10:11] offset:40           // 000000008420: EE05400A 0000000A 00002804
	global_load_b64 v[14:15], v4, s[10:11]                     // 00000000842C: EE05400A 0000000E 00000004
	v_mov_b64_e32 v[28:29], v[2:3]                             // 000000008438: 7E383B02
	s_wait_loadcnt 0x1                                         // 00000000843C: BFC00001
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000008440: BF870111
	v_and_b32_e32 v2, v10, v28                                 // 000000008444: 3604390A
	v_and_b32_e32 v5, v11, v29                                 // 000000008448: 360A3B0B
	s_wait_loadcnt 0x0                                         // 00000000844C: BFC00000
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000008450: BF870092
	v_mad_nc_u64_u32 v[2:3], v2, 24, v[14:15]                  // 000000008454: D6FA0002 04393102
	v_mad_u32 v3, v5, 24, v3                                   // 00000000845C: D6350003 040D3105
	global_load_b64 v[26:27], v[2:3], off scope:SCOPE_SYS      // 000000008464: EE05407C 000C001A 00000002
	s_wait_xcnt 0x0                                            // 000000008470: BFC50000
	s_wait_loadcnt 0x0                                         // 000000008474: BFC00000
	global_atomic_cmpswap_b64 v[2:3], v4, v[26:29], s[10:11] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000008478: EE10800A 0D1C0002 00001804
	s_wait_loadcnt 0x0                                         // 000000008484: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000008488: EE0AC07C 000C0000 00000000
	v_cmp_eq_u64_e32 vcc_lo, v[2:3], v[28:29]                  // 000000008494: 7CB43902
	s_or_b32 s23, vcc_lo, s23                                  // 000000008498: 8C17176A
	s_wait_xcnt 0x0                                            // 00000000849C: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s23                       // 0000000084A0: 917E177E
	s_cbranch_execnz 65500                                     // 0000000084A4: BFA6FFDC <__ockl_dm_alloc+0x1118>
	s_or_b32 exec_lo, exec_lo, s23                             // 0000000084A8: 8C7E177E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000084AC: BF870009
	s_or_b32 exec_lo, exec_lo, s22                             // 0000000084B0: 8C7E167E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000084B4: BF870009
	s_or_b32 exec_lo, exec_lo, s12                             // 0000000084B8: 8C7E0C7E
	s_wait_kmcnt 0x0                                           // 0000000084BC: BFC70000
	s_clause 0x1                                               // 0000000084C0: BF850001
	global_load_b64 v[10:11], v4, s[10:11] offset:40           // 0000000084C4: EE05400A 0000000A 00002804
	global_load_b128 v[26:29], v4, s[10:11]                    // 0000000084D0: EE05C00A 0000001A 00000004
	v_readfirstlane_b32 s22, v2                                // 0000000084DC: 7E2C0502
	v_readfirstlane_b32 s23, v3                                // 0000000084E0: 7E2E0503
	s_mov_b32 s12, exec_lo                                     // 0000000084E4: BE8C007E
	s_wait_loadcnt 0x1                                         // 0000000084E8: BFC00001
	v_and_b32_e32 v14, s22, v10                                // 0000000084EC: 361C1416
	v_and_b32_e32 v15, s23, v11                                // 0000000084F0: 361E1617
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 0000000084F4: BF8700A1
	v_mul_u64_e32 v[2:3], 24, v[14:15]                         // 0000000084F8: 54041C98
	s_wait_loadcnt 0x0                                         // 0000000084FC: BFC00000
	v_add_nc_u64_e32 v[2:3], v[26:27], v[2:3]                  // 000000008500: 5004051A
	s_wait_xcnt 0x0                                            // 000000008504: BFC50000
	s_and_saveexec_b32 s25, s7                                 // 000000008508: BE992007
	s_cbranch_execz 5                                          // 00000000850C: BFA50005 <__ockl_dm_alloc+0x1224>
	v_dual_mov_b32 v10, s12 :: v_dual_mov_b32 v11, v4          // 000000008510: CA10000C 0A0A0104
	global_store_b128 v[2:3], v[10:13], off offset:8           // 000000008518: EE07407C 05000000 00000802
	s_wait_xcnt 0x0                                            // 000000008524: BFC50000
	s_or_b32 exec_lo, exec_lo, s25                             // 000000008528: 8C7E197E
	v_lshlrev_b64_e32 v[10:11], 12, v[14:15]                   // 00000000852C: 3E141C8C
	v_mov_b64_e32 v[14:15], s[14:15]                           // 000000008530: 7E1C3A0E
	s_mov_b32 s14, s13                                         // 000000008534: BE8E000D
	s_mov_b32 s15, s13                                         // 000000008538: BE8F000D
	s_mov_b32 s12, s13                                         // 00000000853C: BE8C000D
	v_mov_b64_e32 v[98:99], s[14:15]                           // 000000008540: 7EC43A0E
	v_mov_b64_e32 v[96:97], s[12:13]                           // 000000008544: 7EC03A0C
	v_add_nc_u64_e32 v[10:11], v[28:29], v[10:11]              // 000000008548: 5014151C
	v_lshlrev_b32_e32 v5, 6, v82                               // 00000000854C: 300AA486
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_3)// 000000008550: BF870192
	v_readfirstlane_b32 s58, v10                               // 000000008554: 7E74050A
	v_readfirstlane_b32 s59, v11                               // 000000008558: 7E76050B
	s_clause 0x4                                               // 00000000855C: BF850004
	global_store_b64 v5, v[14:15], s[58:59]                    // 000000008560: EE06C03A 07000000 00000005
	global_store_b128 v5, v[96:99], s[58:59] offset:8          // 00000000856C: EE07403A 30000000 00000805
	global_store_b128 v5, v[96:99], s[58:59] offset:24         // 000000008578: EE07403A 30000000 00001805
	global_store_b128 v5, v[96:99], s[58:59] offset:40         // 000000008584: EE07403A 30000000 00002805
	global_store_b64 v5, v[34:35], s[58:59] offset:56          // 000000008590: EE06C03A 11000000 00003805
	s_wait_xcnt 0x0                                            // 00000000859C: BFC50000
	s_and_saveexec_b32 s12, s7                                 // 0000000085A0: BE8C2007
	s_cbranch_execz 103                                        // 0000000085A4: BFA50067 <__ockl_dm_alloc+0x1444>
	s_clause 0x1                                               // 0000000085A8: BF850001
	global_load_b64 v[98:99], v4, s[10:11] offset:32 scope:SCOPE_SYS// 0000000085AC: EE05400A 000C0062 00002004
	global_load_b64 v[10:11], v4, s[10:11] offset:40           // 0000000085B8: EE05400A 0000000A 00002804
	s_mov_b32 s14, exec_lo                                     // 0000000085C4: BE8E007E
	v_dual_mov_b32 v96, s22 :: v_dual_mov_b32 v97, s23         // 0000000085C8: CA100016 60600017
	s_wait_loadcnt 0x0                                         // 0000000085D0: BFC00000
	v_and_b32_e32 v11, s23, v11                                // 0000000085D4: 36161617
	v_and_b32_e32 v10, s22, v10                                // 0000000085D8: 36141416
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000085DC: BF870091
	v_mul_u64_e32 v[10:11], 24, v[10:11]                       // 0000000085E0: 54141498
	v_add_nc_u64_e32 v[10:11], v[26:27], v[10:11]              // 0000000085E4: 5014151A
	global_store_b64 v[10:11], v[98:99], off                   // 0000000085E8: EE06C07C 31000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 0000000085F4: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000008600: BFC10000
	s_wait_xcnt 0x0                                            // 000000008604: BFC50000
	global_atomic_cmpswap_b64 v[28:29], v4, v[96:99], s[10:11] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000008608: EE10800A 301C001C 00002004
	s_wait_loadcnt 0x0                                         // 000000008614: BFC00000
	v_cmpx_ne_u64_e64 v[28:29], v[98:99]                       // 000000008618: D4DD007E 0002C51C
	s_cbranch_execz 22                                         // 000000008620: BFA50016 <__ockl_dm_alloc+0x137c>
	s_mov_b32 s15, 0                                           // 000000008624: BE8F0080
	v_dual_mov_b32 v26, s22 :: v_dual_mov_b32 v27, s23         // 000000008628: CA100016 1A1A0017
	s_sleep 1                                                  // 000000008630: BF830001
	global_store_b64 v[10:11], v[28:29], off                   // 000000008634: EE06C07C 0E000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 000000008640: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000864C: BFC10000
	s_wait_xcnt 0x0                                            // 000000008650: BFC50000
	global_atomic_cmpswap_b64 v[14:15], v4, v[26:29], s[10:11] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000008654: EE10800A 0D1C000E 00002004
	s_wait_loadcnt 0x0                                         // 000000008660: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[14:15], v[28:29]                // 000000008664: 7CB4390E
	v_mov_b64_e32 v[28:29], v[14:15]                           // 000000008668: 7E383B0E
	s_or_b32 s15, vcc_lo, s15                                  // 00000000866C: 8C0F0F6A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000008670: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s15                       // 000000008674: 917E0F7E
	s_cbranch_execnz 65515                                     // 000000008678: BFA6FFEB <__ockl_dm_alloc+0x1328>
	s_or_b32 exec_lo, exec_lo, s14                             // 00000000867C: 8C7E0E7E
	global_load_b64 v[10:11], v4, s[10:11] offset:16           // 000000008680: EE05400A 0000000A 00001004
	s_mov_b32 s15, exec_lo                                     // 00000000868C: BE8F007E
	s_mov_b32 s14, exec_lo                                     // 000000008690: BE8E007E
	v_mbcnt_lo_u32_b32 v5, s15, 0                              // 000000008694: D71F0005 0001000F
	s_wait_xcnt 0x0                                            // 00000000869C: BFC50000
	s_delay_alu instid0(VALU_DEP_1)                            // 0000000086A0: BF870001
	v_cmpx_eq_u32_e32 0, v5                                    // 0000000086A4: 7D940A80
	s_cbranch_execz 12                                         // 0000000086A8: BFA5000C <__ockl_dm_alloc+0x13dc>
	s_bcnt1_i32_b32 s15, s15                                   // 0000000086AC: BE8F180F
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000086B0: BF870009
	v_dual_mov_b32 v15, v4 :: v_dual_mov_b32 v14, s15          // 0000000086B4: CA100104 0F0E000F
	global_wb scope:SCOPE_SYS                                  // 0000000086BC: EE0B007C 000C0000 00000000
	s_wait_loadcnt 0x0                                         // 0000000086C8: BFC00000
	s_wait_storecnt 0x0                                        // 0000000086CC: BFC10000
	global_atomic_add_u64 v[10:11], v[14:15], off offset:8 scope:SCOPE_SYS// 0000000086D0: EE10C07C 070C0000 0000080A
	s_wait_xcnt 0x0                                            // 0000000086DC: BFC50000
	s_or_b32 exec_lo, exec_lo, s14                             // 0000000086E0: 8C7E0E7E
	s_wait_loadcnt 0x0                                         // 0000000086E4: BFC00000
	global_load_b64 v[14:15], v[10:11], off offset:16          // 0000000086E8: EE05407C 0000000E 0000100A
	s_wait_loadcnt 0x0                                         // 0000000086F4: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, 0, v[14:15]                       // 0000000086F8: 7CB41C80
	s_cbranch_vccnz 17                                         // 0000000086FC: BFA40011 <__ockl_dm_alloc+0x1444>
	global_load_b32 v10, v[10:11], off offset:24               // 000000008700: EE05007C 0000000A 0000180A
	s_wait_xcnt 0x0                                            // 00000000870C: BFC50000
	v_mov_b32_e32 v11, v4                                      // 000000008710: 7E160304
	s_wait_loadcnt 0x0                                         // 000000008714: BFC00000
	v_readfirstlane_b32 s14, v10                               // 000000008718: 7E1C050A
	global_wb scope:SCOPE_SYS                                  // 00000000871C: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000008728: BFC10000
	global_store_b64 v[14:15], v[10:11], off scope:SCOPE_SYS   // 00000000872C: EE06C07C 050C0000 0000000E
	s_and_b32 m0, s14, 0xffffff                                // 000000008738: 8B7DFF0E 00FFFFFF
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000008740: BFB60001
	s_wait_xcnt 0x0                                            // 000000008744: BFC50000
	s_or_b32 exec_lo, exec_lo, s12                             // 000000008748: 8C7E0C7E
	v_mov_b32_e32 v5, 1                                        // 00000000874C: 7E0A0281
	s_and_saveexec_b32 s12, s7                                 // 000000008750: BE8C2007
	s_cbranch_execz 8                                          // 000000008754: BFA50008 <__ockl_dm_alloc+0x1478>
	global_load_b32 v5, v[2:3], off offset:20 scope:SCOPE_SYS  // 000000008758: EE05007C 000C0005 00001402
	s_wait_loadcnt 0x0                                         // 000000008764: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000008768: EE0AC07C 000C0000 00000000
	v_and_b32_e32 v5, 1, v5                                    // 000000008774: 360A0A81
	s_wait_xcnt 0x0                                            // 000000008778: BFC50000
	s_or_b32 exec_lo, exec_lo, s12                             // 00000000877C: 8C7E0C7E
	s_delay_alu instid0(VALU_DEP_1)                            // 000000008780: BF870001
	v_readfirstlane_b32 s12, v5                                // 000000008784: 7E180505
	s_cmp_eq_u32 s12, 0                                        // 000000008788: BF06800C
	s_cbranch_scc1 3                                           // 00000000878C: BFA20003 <__ockl_dm_alloc+0x149c>
	s_mov_b32 s12, 0                                           // 000000008790: BE8C0080
	s_sleep 1                                                  // 000000008794: BF830001
	s_branch 1                                                 // 000000008798: BFA00001 <__ockl_dm_alloc+0x14a0>
	s_mov_b32 s12, -1                                          // 00000000879C: BE8C00C1
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000087A0: BF870009
	s_and_not1_b32 vcc_lo, exec_lo, s12                        // 0000000087A4: 916A0C7E
	s_cbranch_vccnz 65512                                      // 0000000087A8: BFA4FFE8 <__ockl_dm_alloc+0x144c>
	s_and_b32 exec_lo, exec_lo, s7                             // 0000000087AC: 8B7E077E
	s_cbranch_execz 63                                         // 0000000087B0: BFA5003F <__ockl_dm_alloc+0x15b0>
	s_clause 0x2                                               // 0000000087B4: BF850002
	global_load_b64 v[2:3], v4, s[10:11] offset:40             // 0000000087B8: EE05400A 00000002 00002804
	global_load_b64 v[98:99], v4, s[10:11] offset:24 scope:SCOPE_SYS// 0000000087C4: EE05400A 000C0062 00001804
	global_load_b64 v[10:11], v4, s[10:11]                     // 0000000087D0: EE05400A 0000000A 00000004
	s_wait_loadcnt 0x2                                         // 0000000087DC: BFC00002
	v_readfirstlane_b32 s58, v2                                // 0000000087E0: 7E740502
	v_readfirstlane_b32 s59, v3                                // 0000000087E4: 7E760503
	s_add_nc_u64 s[14:15], s[58:59], 1                         // 0000000087E8: A98E813A
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 0000000087EC: BF870499
	s_add_nc_u64 s[22:23], s[14:15], s[22:23]                  // 0000000087F0: A996160E
	s_cmp_eq_u64 s[22:23], 0                                   // 0000000087F4: BF108016
	s_cselect_b32 s15, s15, s23                                // 0000000087F8: 980F170F
	s_cselect_b32 s14, s14, s22                                // 0000000087FC: 980E160E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 000000008800: BF8704A9
	v_dual_mov_b32 v97, s15 :: v_dual_mov_b32 v96, s14         // 000000008804: CA10000F 6160000E
	s_and_b64 s[22:23], s[14:15], s[58:59]                     // 00000000880C: 8B963A0E
	s_mul_u64 s[22:23], s[22:23], 24                           // 000000008810: AA969816
	s_wait_loadcnt 0x0                                         // 000000008814: BFC00000
	v_add_nc_u64_e32 v[2:3], s[22:23], v[10:11]                // 000000008818: 50041416
	global_store_b64 v[2:3], v[98:99], off                     // 00000000881C: EE06C07C 31000000 00000002
	global_wb scope:SCOPE_SYS                                  // 000000008828: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000008834: BFC10000
	s_wait_xcnt 0x0                                            // 000000008838: BFC50000
	global_atomic_cmpswap_b64 v[28:29], v4, v[96:99], s[10:11] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000883C: EE10800A 301C001C 00001804
	s_wait_loadcnt 0x0                                         // 000000008848: BFC00000
	v_cmp_ne_u64_e32 vcc_lo, v[28:29], v[98:99]                // 00000000884C: 7CBAC51C
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 000000008850: 8B7E6A7E
	s_cbranch_execz 22                                         // 000000008854: BFA50016 <__ockl_dm_alloc+0x15b0>
	s_mov_b32 s7, 0                                            // 000000008858: BE870080
	v_dual_mov_b32 v26, s14 :: v_dual_mov_b32 v27, s15         // 00000000885C: CA10000E 1A1A000F
	s_sleep 1                                                  // 000000008864: BF830001
	global_store_b64 v[2:3], v[28:29], off                     // 000000008868: EE06C07C 0E000000 00000002
	global_wb scope:SCOPE_SYS                                  // 000000008874: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000008880: BFC10000
	s_wait_xcnt 0x0                                            // 000000008884: BFC50000
	global_atomic_cmpswap_b64 v[10:11], v4, v[26:29], s[10:11] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000008888: EE10800A 0D1C000A 00001804
	s_wait_loadcnt 0x0                                         // 000000008894: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[10:11], v[28:29]                // 000000008898: 7CB4390A
	v_mov_b64_e32 v[28:29], v[10:11]                           // 00000000889C: 7E383B0A
	s_or_b32 s7, vcc_lo, s7                                    // 0000000088A0: 8C07076A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000088A4: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s7                        // 0000000088A8: 917E077E
	s_cbranch_execnz 65515                                     // 0000000088AC: BFA6FFEB <__ockl_dm_alloc+0x155c>
	s_or_b32 exec_lo, exec_lo, s24                             // 0000000088B0: 8C7E187E
	s_mov_b32 s10, s57                                         // 0000000088B4: BE8A0039
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000088B8: BF870009
	s_mov_b32 s57, s10                                         // 0000000088BC: BEB9000A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000088C0: BF870009
	s_mov_b32 s22, s57                                         // 0000000088C4: BE960039
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 0000000088C8: BF8704A9
	s_cmp_eq_u32 s22, 0                                        // 0000000088CC: BF068016
	s_cselect_b32 s7, -1, 0                                    // 0000000088D0: 980780C1
	s_and_b32 vcc_lo, exec_lo, s7                              // 0000000088D4: 8B6A077E
	s_cbranch_vccnz 118                                        // 0000000088D8: BFA40076 <__ockl_dm_alloc+0x17b4>
	v_mbcnt_lo_u32_b32 v2, exec_lo, 0                          // 0000000088DC: D71F0002 0001007E
	s_mov_b32 s23, exec_lo                                     // 0000000088E4: BE97007E
	s_delay_alu instid0(VALU_DEP_1)                            // 0000000088E8: BF870001
	v_cmpx_eq_u32_e32 0, v2                                    // 0000000088EC: 7D940480
	s_cbranch_execz 100                                        // 0000000088F0: BFA50064 <__ockl_dm_alloc+0x1784>
	global_load_b64 v[2:3], v[68:69], off offset:8448 scope:SCOPE_DEV// 0000000088F4: EE05407C 00080002 00210044
	s_sendmsg_rtn_b64 s[10:11], sendmsg(MSG_RTN_GET_REALTIME)  // 000000008900: BE8A4D83
	s_wait_loadcnt 0x0                                         // 000000008904: BFC00000
	s_wait_kmcnt 0x0                                           // 000000008908: BFC70000
	v_sub_nc_u64_e32 v[2:3], s[10:11], v[2:3]                  // 00000000890C: 5204040A
	s_delay_alu instid0(VALU_DEP_1)                            // 000000008910: BF870001
	v_cmp_gt_u64_e32 vcc_lo, 0x7530, v[2:3]                    // 000000008914: 7CB804FF 00007530
	s_wait_xcnt 0x0                                            // 00000000891C: BFC50000
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 000000008920: 8B7E6A7E
	s_cbranch_execz 87                                         // 000000008924: BFA50057 <__ockl_dm_alloc+0x1784>
	v_readfirstlane_b32 s10, v2                                // 000000008928: 7E140502
	s_sendmsg_rtn_b64 s[14:15], sendmsg(MSG_RTN_GET_REALTIME)  // 00000000892C: BE8E4D83
	s_sub_co_i32 s12, 0x7530, s10                              // 000000008930: 818C0AFF 00007530
	s_wait_kmcnt 0x0                                           // 000000008938: BFC70000
	s_add_nc_u64 s[10:11], s[12:13], s[14:15]                  // 00000000893C: A98A0E0C
	s_wait_kmcnt 0x0                                           // 000000008940: BFC70000
	s_add_nc_u64 s[24:25], s[14:15], 0x659                     // 000000008944: A998FF0E 00000659
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000894C: BF870009
	v_cmp_le_u64_e64 s12, s[10:11], s[24:25]                   // 000000008950: D45B000C 0000300A
	s_and_b32 vcc_lo, exec_lo, s12                             // 000000008958: 8B6A0C7E
	s_cbranch_vccnz 5                                          // 00000000895C: BFA40005 <__ockl_dm_alloc+0x1674>
	s_sleep 0x7f                                               // 000000008960: BF83007F
	s_sendmsg_rtn_b64 s[14:15], sendmsg(MSG_RTN_GET_REALTIME)  // 000000008964: BE8E4D83
	s_branch 65525                                             // 000000008968: BFA0FFF5 <__ockl_dm_alloc+0x1640>
	s_sleep 63                                                 // 00000000896C: BF83003F
	s_sendmsg_rtn_b64 s[14:15], sendmsg(MSG_RTN_GET_REALTIME)  // 000000008970: BE8E4D83
	s_wait_kmcnt 0x0                                           // 000000008974: BFC70000
	s_add_nc_u64 s[24:25], s[14:15], 0x326                     // 000000008978: A998FF0E 00000326
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000008980: BF870009
	v_cmp_le_u64_e64 s12, s[10:11], s[24:25]                   // 000000008984: D45B000C 0000300A
	s_and_b32 vcc_lo, exec_lo, s12                             // 00000000898C: 8B6A0C7E
	s_cbranch_vccz 65526                                       // 000000008990: BFA3FFF6 <__ockl_dm_alloc+0x166c>
	s_add_nc_u64 s[24:25], s[14:15], 0x18c                     // 000000008994: A998FF0E 0000018C
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000899C: BF870009
	v_cmp_le_u64_e64 s12, s[10:11], s[24:25]                   // 0000000089A0: D45B000C 0000300A
	s_and_b32 vcc_lo, exec_lo, s12                             // 0000000089A8: 8B6A0C7E
	s_cbranch_vccnz 13                                         // 0000000089AC: BFA4000D <__ockl_dm_alloc+0x16e4>
	s_sleep 31                                                 // 0000000089B0: BF83001F
	s_sendmsg_rtn_b64 s[14:15], sendmsg(MSG_RTN_GET_REALTIME)  // 0000000089B4: BE8E4D83
	s_wait_kmcnt 0x0                                           // 0000000089B8: BFC70000
	s_add_nc_u64 s[24:25], s[14:15], 0x18c                     // 0000000089BC: A998FF0E 0000018C
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000089C4: BF870009
	v_cmp_gt_u64_e64 s12, s[10:11], s[24:25]                   // 0000000089C8: D45C000C 0000300A
	s_and_b32 vcc_lo, exec_lo, s12                             // 0000000089D0: 8B6A0C7E
	s_cbranch_vccnz 65526                                      // 0000000089D4: BFA4FFF6 <__ockl_dm_alloc+0x16b0>
	s_branch 2                                                 // 0000000089D8: BFA00002 <__ockl_dm_alloc+0x16e4>
	s_sleep 15                                                 // 0000000089DC: BF83000F
	s_sendmsg_rtn_b64 s[14:15], sendmsg(MSG_RTN_GET_REALTIME)  // 0000000089E0: BE8E4D83
	s_wait_kmcnt 0x0                                           // 0000000089E4: BFC70000
	s_add_nc_u64 s[24:25], s[14:15], 0xc0                      // 0000000089E8: A998FF0E 000000C0
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000089F0: BF870009
	v_cmp_le_u64_e64 s12, s[10:11], s[24:25]                   // 0000000089F4: D45B000C 0000300A
	s_and_b32 vcc_lo, exec_lo, s12                             // 0000000089FC: 8B6A0C7E
	s_cbranch_vccz 65526                                       // 000000008A00: BFA3FFF6 <__ockl_dm_alloc+0x16dc>
	s_branch 2                                                 // 000000008A04: BFA00002 <__ockl_dm_alloc+0x1710>
	s_sleep 7                                                  // 000000008A08: BF830007
	s_sendmsg_rtn_b64 s[14:15], sendmsg(MSG_RTN_GET_REALTIME)  // 000000008A0C: BE8E4D83
	s_wait_kmcnt 0x0                                           // 000000008A10: BFC70000
	s_add_nc_u64 s[24:25], s[14:15], 0x59                      // 000000008A14: A998FF0E 00000059
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000008A1C: BF870009
	v_cmp_le_u64_e64 s12, s[10:11], s[24:25]                   // 000000008A20: D45B000C 0000300A
	s_and_b32 vcc_lo, exec_lo, s12                             // 000000008A28: 8B6A0C7E
	s_cbranch_vccz 65526                                       // 000000008A2C: BFA3FFF6 <__ockl_dm_alloc+0x1708>
	s_branch 2                                                 // 000000008A30: BFA00002 <__ockl_dm_alloc+0x173c>
	s_sleep 3                                                  // 000000008A34: BF830003
	s_sendmsg_rtn_b64 s[14:15], sendmsg(MSG_RTN_GET_REALTIME)  // 000000008A38: BE8E4D83
	s_wait_kmcnt 0x0                                           // 000000008A3C: BFC70000
	s_add_nc_u64 s[24:25], s[14:15], 38                        // 000000008A40: A998A60E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000008A44: BF870009
	v_cmp_le_u64_e64 s12, s[10:11], s[24:25]                   // 000000008A48: D45B000C 0000300A
	s_and_b32 vcc_lo, exec_lo, s12                             // 000000008A50: 8B6A0C7E
	s_cbranch_vccz 65527                                       // 000000008A54: BFA3FFF7 <__ockl_dm_alloc+0x1734>
	v_cmp_le_u64_e64 s12, s[10:11], s[14:15]                   // 000000008A58: D45B000C 00001C0A
	s_and_b32 vcc_lo, exec_lo, s12                             // 000000008A60: 8B6A0C7E
	s_cbranch_vccnz 7                                          // 000000008A64: BFA40007 <__ockl_dm_alloc+0x1784>
	s_sleep 1                                                  // 000000008A68: BF830001
	s_sendmsg_rtn_b64 s[14:15], sendmsg(MSG_RTN_GET_REALTIME)  // 000000008A6C: BE8E4D83
	s_wait_kmcnt 0x0                                           // 000000008A70: BFC70000
	v_cmp_gt_u64_e64 s12, s[10:11], s[14:15]                   // 000000008A74: D45C000C 00001C0A
	s_and_b32 vcc_lo, exec_lo, s12                             // 000000008A7C: 8B6A0C7E
	s_cbranch_vccnz 65529                                      // 000000008A80: BFA4FFF9 <__ockl_dm_alloc+0x1768>
	s_or_b32 exec_lo, exec_lo, s23                             // 000000008A84: 8C7E177E
	s_cmp_lg_u32 s22, 2                                        // 000000008A88: BF078216
	v_mov_b32_e32 v71, s13                                     // 000000008A8C: 7E8E020D
	s_cselect_b32 s10, -1, 0                                   // 000000008A90: 980A80C1
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000008A94: BF870009
	v_cndmask_b32_e64 v70, 0, 1, s10                           // 000000008A98: D5010046 00290280
	s_branch 4                                                 // 000000008AA0: BFA00004 <__ockl_dm_alloc+0x17b4>
	v_mov_b64_e32 v[70:71], 0                                  // 000000008AA4: 7E8C3A80
	s_mov_b32 s7, 0                                            // 000000008AA8: BE870080
	s_branch 1041                                              // 000000008AAC: BFA00411 <__ockl_dm_alloc+0x27f4>
	s_mov_b32 s7, -1                                           // 000000008AB0: BE8700C1
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000008AB4: BF870009
	s_and_b32 vcc_lo, exec_lo, s7                              // 000000008AB8: 8B6A077E
	s_mov_b32 s7, 0                                            // 000000008ABC: BE870080
	s_cbranch_vccz 1036                                        // 000000008AC0: BFA3040C <__ockl_dm_alloc+0x27f4>
	v_mov_b32_e32 v2, 1                                        // 000000008AC4: 7E040281
	s_and_saveexec_b32 s7, s6                                  // 000000008AC8: BE872006
	s_cbranch_execz 25                                         // 000000008ACC: BFA50019 <__ockl_dm_alloc+0x1834>
	global_load_b64 v[28:29], v[68:69], off offset:6400 scope:SCOPE_DEV// 000000008AD0: EE05407C 0008001C 00190044
	s_sendmsg_rtn_b64 s[10:11], sendmsg(MSG_RTN_GET_REALTIME)  // 000000008ADC: BE8A4D83
	s_wait_loadcnt 0x0                                         // 000000008AE0: BFC00000
	s_wait_kmcnt 0x0                                           // 000000008AE4: BFC70000
	v_sub_nc_u64_e32 v[2:3], s[10:11], v[28:29]                // 000000008AE8: 5204380A
	s_delay_alu instid0(VALU_DEP_1)                            // 000000008AEC: BF870001
	v_cmp_lt_u64_e32 vcc_lo, 0x4e1f, v[2:3]                    // 000000008AF0: 7CB204FF 00004E1F
	v_mov_b32_e32 v2, 1                                        // 000000008AF8: 7E040281
	s_wait_xcnt 0x0                                            // 000000008AFC: BFC50000
	s_and_saveexec_b32 s12, vcc_lo                             // 000000008B00: BE8C206A
	s_cbranch_execz 9                                          // 000000008B04: BFA50009 <__ockl_dm_alloc+0x182c>
	v_dual_mov_b32 v26, s10 :: v_dual_mov_b32 v27, s11         // 000000008B08: CA10000A 1A1A000B
	global_atomic_cmpswap_b64 v[2:3], v[68:69], v[26:29], off offset:6400 th:TH_ATOMIC_RETURN scope:SCOPE_DEV// 000000008B10: EE10807C 0D180002 00190044
	s_wait_loadcnt 0x0                                         // 000000008B1C: BFC00000
	v_cmp_ne_u64_e32 vcc_lo, v[2:3], v[28:29]                  // 000000008B20: 7CBA3902
	v_cndmask_b32_e64 v2, 0, 1, vcc_lo                         // 000000008B24: D5010002 01A90280
	s_wait_xcnt 0x0                                            // 000000008B2C: BFC50000
	s_or_b32 exec_lo, exec_lo, s12                             // 000000008B30: 8C7E0C7E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000008B34: BF870099
	s_or_b32 exec_lo, exec_lo, s7                              // 000000008B38: 8C7E077E
	v_readfirstlane_b32 s12, v2                                // 000000008B3C: 7E180502
	s_mov_b32 s7, 0                                            // 000000008B40: BE870080
	v_mov_b64_e32 v[2:3], s[12:13]                             // 000000008B44: 7E043A0C
	s_cmp_lg_u64 s[12:13], 0                                   // 000000008B48: BF11800C
	s_cbranch_scc1 999                                         // 000000008B4C: BFA203E7 <__ockl_dm_alloc+0x27ec>
	v_mov_b64_e32 v[2:3], 0                                    // 000000008B50: 7E043A80
	v_mov_b64_e32 v[10:11], 0                                  // 000000008B54: 7E143A80
	s_and_saveexec_b32 s24, s6                                 // 000000008B58: BE982006
	s_cbranch_execz 394                                        // 000000008B5C: BFA5018A <__ockl_dm_alloc+0x1e88>
	s_clause 0x1                                               // 000000008B60: BF850001
	global_load_b64 v[10:11], v4, s[16:17] offset:108544 scope:SCOPE_DEV// 000000008B64: EE054010 0008000A 01A80004
	global_load_b64 v[14:15], v4, s[16:17] offset:108552       // 000000008B70: EE054010 0000000E 01A80804
	s_mov_b32 s7, -1                                           // 000000008B7C: BE8700C1
	s_wait_loadcnt 0x0                                         // 000000008B80: BFC00000
	v_cmp_ge_u64_e32 vcc_lo, v[10:11], v[14:15]                // 000000008B84: 7CBC1D0A
	s_cbranch_vccnz 27                                         // 000000008B88: BFA4001B <__ockl_dm_alloc+0x18f8>
	s_mov_b32 s10, exec_lo                                     // 000000008B8C: BE8A007E
	s_mov_b32 s7, exec_lo                                      // 000000008B90: BE87007E
	v_mbcnt_lo_u32_b32 v5, s10, 0                              // 000000008B94: D71F0005 0001000A
	s_wait_xcnt 0x0                                            // 000000008B9C: BFC50000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000008BA0: BF870001
	v_cmpx_eq_u32_e32 0, v5                                    // 000000008BA4: 7D940A80
	s_cbranch_execz 8                                          // 000000008BA8: BFA50008 <__ockl_dm_alloc+0x18cc>
	s_bcnt1_i32_b32 s10, s10                                   // 000000008BAC: BE8A180A
	v_mov_b32_e32 v11, v4                                      // 000000008BB0: 7E160304
	s_lshl_b32 s10, s10, 21                                    // 000000008BB4: 840A950A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000008BB8: BF870009
	v_mov_b32_e32 v10, s10                                     // 000000008BBC: 7E14020A
	global_atomic_add_u64 v[10:11], v4, v[10:11], s[16:17] offset:108544 th:TH_ATOMIC_RETURN scope:SCOPE_DEV// 000000008BC0: EE10C010 0518000A 01A80004
	s_wait_xcnt 0x0                                            // 000000008BCC: BFC50000
	s_or_b32 exec_lo, exec_lo, s7                              // 000000008BD0: 8C7E077E
	s_wait_loadcnt 0x0                                         // 000000008BD4: BFC00000
	v_readfirstlane_b32 s11, v11                               // 000000008BD8: 7E16050B
	v_readfirstlane_b32 s10, v10                               // 000000008BDC: 7E14050A
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000008BE0: BF870091
	v_mad_nc_u64_u32 v[10:11], 0x200000, v5, s[10:11]          // 000000008BE4: D6FA000A 002A0AFF 00200000
	v_cmp_ge_u64_e64 s7, v[10:11], v[14:15]                    // 000000008BF0: D45E0007 00021D0A
	s_wait_xcnt 0x0                                            // 000000008BF8: BFC50000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000008BFC: BF870001
	s_and_saveexec_b32 s25, s7                                 // 000000008C00: BE992007
	s_cbranch_execz 350                                        // 000000008C04: BFA5015E <__ockl_dm_alloc+0x1e80>
	s_load_b64 s[10:11], s[8:9], 0x50                          // 000000008C08: F4002284 F8000050
	v_readfirstlane_b32 s7, v82                                // 000000008C10: 7E0E0552
	v_mov_b64_e32 v[10:11], 0                                  // 000000008C14: 7E143A80
	s_delay_alu instid0(VALU_DEP_2)                            // 000000008C18: BF870002
	v_cmp_eq_u32_e64 s7, s7, v82                               // 000000008C1C: D44A0007 0002A407
	s_and_saveexec_b32 s12, s7                                 // 000000008C24: BE8C2007
	s_cbranch_execz 79                                         // 000000008C28: BFA5004F <__ockl_dm_alloc+0x1a68>
	s_wait_kmcnt 0x0                                           // 000000008C2C: BFC70000
	global_load_b64 v[28:29], v4, s[10:11] offset:24 scope:SCOPE_SYS// 000000008C30: EE05400A 000C001C 00001804
	s_wait_loadcnt 0x0                                         // 000000008C3C: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000008C40: EE0AC07C 000C0000 00000000
	s_clause 0x1                                               // 000000008C4C: BF850001
	global_load_b64 v[10:11], v4, s[10:11] offset:40           // 000000008C50: EE05400A 0000000A 00002804
	global_load_b64 v[14:15], v4, s[10:11]                     // 000000008C5C: EE05400A 0000000E 00000004
	s_mov_b32 s14, exec_lo                                     // 000000008C68: BE8E007E
	s_wait_loadcnt 0x1                                         // 000000008C6C: BFC00001
	v_and_b32_e32 v10, v10, v28                                // 000000008C70: 3614390A
	v_and_b32_e32 v11, v11, v29                                // 000000008C74: 36163B0B
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000008C78: BF8700A1
	v_mul_u64_e32 v[10:11], 24, v[10:11]                       // 000000008C7C: 54141498
	s_wait_loadcnt 0x0                                         // 000000008C80: BFC00000
	v_add_nc_u64_e32 v[10:11], v[14:15], v[10:11]              // 000000008C84: 5014150E
	global_load_b64 v[26:27], v[10:11], off scope:SCOPE_SYS    // 000000008C88: EE05407C 000C001A 0000000A
	s_wait_xcnt 0x0                                            // 000000008C94: BFC50000
	s_wait_loadcnt 0x0                                         // 000000008C98: BFC00000
	global_atomic_cmpswap_b64 v[10:11], v4, v[26:29], s[10:11] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000008C9C: EE10800A 0D1C000A 00001804
	s_wait_loadcnt 0x0                                         // 000000008CA8: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000008CAC: EE0AC07C 000C0000 00000000
	s_wait_xcnt 0x0                                            // 000000008CB8: BFC50000
	v_cmpx_ne_u64_e64 v[10:11], v[28:29]                       // 000000008CBC: D4DD007E 0002390A
	s_cbranch_execz 38                                         // 000000008CC4: BFA50026 <__ockl_dm_alloc+0x1a60>
	s_mov_b32 s15, 0                                           // 000000008CC8: BE8F0080
	s_sleep 1                                                  // 000000008CCC: BF830001
	s_clause 0x1                                               // 000000008CD0: BF850001
	global_load_b64 v[14:15], v4, s[10:11] offset:40           // 000000008CD4: EE05400A 0000000E 00002804
	global_load_b64 v[18:19], v4, s[10:11]                     // 000000008CE0: EE05400A 00000012 00000004
	v_mov_b64_e32 v[28:29], v[10:11]                           // 000000008CEC: 7E383B0A
	s_wait_loadcnt 0x1                                         // 000000008CF0: BFC00001
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000008CF4: BF8700A1
	v_and_b32_e32 v5, v14, v28                                 // 000000008CF8: 360A390E
	s_wait_loadcnt 0x0                                         // 000000008CFC: BFC00000
	v_mad_nc_u64_u32 v[10:11], v5, 24, v[18:19]                // 000000008D00: D6FA000A 04493105
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000008D08: BF870093
	v_and_b32_e32 v5, v15, v29                                 // 000000008D0C: 360A3B0F
	v_mad_u32 v11, v5, 24, v11                                 // 000000008D10: D635000B 042D3105
	global_load_b64 v[26:27], v[10:11], off scope:SCOPE_SYS    // 000000008D18: EE05407C 000C001A 0000000A
	s_wait_xcnt 0x0                                            // 000000008D24: BFC50000
	s_wait_loadcnt 0x0                                         // 000000008D28: BFC00000
	global_atomic_cmpswap_b64 v[10:11], v4, v[26:29], s[10:11] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000008D2C: EE10800A 0D1C000A 00001804
	s_wait_loadcnt 0x0                                         // 000000008D38: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000008D3C: EE0AC07C 000C0000 00000000
	v_cmp_eq_u64_e32 vcc_lo, v[10:11], v[28:29]                // 000000008D48: 7CB4390A
	s_or_b32 s15, vcc_lo, s15                                  // 000000008D4C: 8C0F0F6A
	s_wait_xcnt 0x0                                            // 000000008D50: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s15                       // 000000008D54: 917E0F7E
	s_cbranch_execnz 65500                                     // 000000008D58: BFA6FFDC <__ockl_dm_alloc+0x19cc>
	s_or_b32 exec_lo, exec_lo, s15                             // 000000008D5C: 8C7E0F7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000008D60: BF870009
	s_or_b32 exec_lo, exec_lo, s14                             // 000000008D64: 8C7E0E7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000008D68: BF870009
	s_or_b32 exec_lo, exec_lo, s12                             // 000000008D6C: 8C7E0C7E
	s_wait_kmcnt 0x0                                           // 000000008D70: BFC70000
	s_clause 0x1                                               // 000000008D74: BF850001
	global_load_b64 v[14:15], v4, s[10:11] offset:40           // 000000008D78: EE05400A 0000000E 00002804
	global_load_b128 v[26:29], v4, s[10:11]                    // 000000008D84: EE05C00A 0000001A 00000004
	v_readfirstlane_b32 s22, v10                               // 000000008D90: 7E2C050A
	v_readfirstlane_b32 s23, v11                               // 000000008D94: 7E2E050B
	s_mov_b32 s12, exec_lo                                     // 000000008D98: BE8C007E
	s_wait_loadcnt 0x1                                         // 000000008D9C: BFC00001
	v_and_b32_e32 v18, s22, v14                                // 000000008DA0: 36241C16
	v_and_b32_e32 v19, s23, v15                                // 000000008DA4: 36261E17
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000008DA8: BF8700A1
	v_mul_u64_e32 v[10:11], 24, v[18:19]                       // 000000008DAC: 54142498
	s_wait_loadcnt 0x0                                         // 000000008DB0: BFC00000
	v_add_nc_u64_e32 v[14:15], v[26:27], v[10:11]              // 000000008DB4: 501C151A
	s_wait_xcnt 0x0                                            // 000000008DB8: BFC50000
	s_and_saveexec_b32 s14, s7                                 // 000000008DBC: BE8E2007
	s_cbranch_execz 5                                          // 000000008DC0: BFA50005 <__ockl_dm_alloc+0x1ad8>
	v_dual_mov_b32 v10, s12 :: v_dual_mov_b32 v11, v4          // 000000008DC4: CA10000C 0A0A0104
	global_store_b128 v[14:15], v[10:13], off offset:8         // 000000008DCC: EE07407C 05000000 0000080E
	s_wait_xcnt 0x0                                            // 000000008DD8: BFC50000
	s_or_b32 exec_lo, exec_lo, s14                             // 000000008DDC: 8C7E0E7E
	v_lshlrev_b64_e32 v[18:19], 12, v[18:19]                   // 000000008DE0: 3E24248C
	s_mov_b32 s14, s13                                         // 000000008DE4: BE8E000D
	s_mov_b32 s15, s13                                         // 000000008DE8: BE8F000D
	s_mov_b32 s12, s13                                         // 000000008DEC: BE8C000D
	v_mov_b64_e32 v[98:99], s[14:15]                           // 000000008DF0: 7EC43A0E
	v_mov_b64_e32 v[96:97], s[12:13]                           // 000000008DF4: 7EC03A0C
	v_lshlrev_b32_e32 v10, 6, v82                              // 000000008DF8: 3014A486
	v_add_nc_u64_e32 v[80:81], v[28:29], v[18:19]              // 000000008DFC: 50A0251C
	v_dual_mov_b32 v18, v4 :: v_dual_mov_b32 v19, v4           // 000000008E00: CA100104 12120104
	v_mov_b32_e32 v21, v4                                      // 000000008E08: 7E2A0304
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_4)// 000000008E0C: BF870213
	v_readfirstlane_b32 s58, v80                               // 000000008E10: 7E740550
	v_readfirstlane_b32 s59, v81                               // 000000008E14: 7E760551
	s_clause 0x3                                               // 000000008E18: BF850003
	global_store_b128 v10, v[18:21], s[58:59]                  // 000000008E1C: EE07403A 09000000 0000000A
	global_store_b128 v10, v[96:99], s[58:59] offset:16        // 000000008E28: EE07403A 30000000 0000100A
	global_store_b128 v10, v[96:99], s[58:59] offset:32        // 000000008E34: EE07403A 30000000 0000200A
	global_store_b128 v10, v[96:99], s[58:59] offset:48        // 000000008E40: EE07403A 30000000 0000300A
	s_wait_xcnt 0x0                                            // 000000008E4C: BFC50000
	s_and_saveexec_b32 s12, s7                                 // 000000008E50: BE8C2007
	s_cbranch_execz 103                                        // 000000008E54: BFA50067 <__ockl_dm_alloc+0x1cf4>
	s_clause 0x1                                               // 000000008E58: BF850001
	global_load_b64 v[98:99], v4, s[10:11] offset:32 scope:SCOPE_SYS// 000000008E5C: EE05400A 000C0062 00002004
	global_load_b64 v[18:19], v4, s[10:11] offset:40           // 000000008E68: EE05400A 00000012 00002804
	s_mov_b32 s14, exec_lo                                     // 000000008E74: BE8E007E
	v_dual_mov_b32 v96, s22 :: v_dual_mov_b32 v97, s23         // 000000008E78: CA100016 60600017
	s_wait_loadcnt 0x0                                         // 000000008E80: BFC00000
	v_and_b32_e32 v19, s23, v19                                // 000000008E84: 36262617
	v_and_b32_e32 v18, s22, v18                                // 000000008E88: 36242416
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000008E8C: BF870091
	v_mul_u64_e32 v[18:19], 24, v[18:19]                       // 000000008E90: 54242498
	v_add_nc_u64_e32 v[18:19], v[26:27], v[18:19]              // 000000008E94: 5024251A
	global_store_b64 v[18:19], v[98:99], off                   // 000000008E98: EE06C07C 31000000 00000012
	global_wb scope:SCOPE_SYS                                  // 000000008EA4: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000008EB0: BFC10000
	s_wait_xcnt 0x0                                            // 000000008EB4: BFC50000
	global_atomic_cmpswap_b64 v[28:29], v4, v[96:99], s[10:11] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000008EB8: EE10800A 301C001C 00002004
	s_wait_loadcnt 0x0                                         // 000000008EC4: BFC00000
	v_cmpx_ne_u64_e64 v[28:29], v[98:99]                       // 000000008EC8: D4DD007E 0002C51C
	s_cbranch_execz 22                                         // 000000008ED0: BFA50016 <__ockl_dm_alloc+0x1c2c>
	s_mov_b32 s15, 0                                           // 000000008ED4: BE8F0080
	v_dual_mov_b32 v26, s22 :: v_dual_mov_b32 v27, s23         // 000000008ED8: CA100016 1A1A0017
	s_sleep 1                                                  // 000000008EE0: BF830001
	global_store_b64 v[18:19], v[28:29], off                   // 000000008EE4: EE06C07C 0E000000 00000012
	global_wb scope:SCOPE_SYS                                  // 000000008EF0: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000008EFC: BFC10000
	s_wait_xcnt 0x0                                            // 000000008F00: BFC50000
	global_atomic_cmpswap_b64 v[26:27], v4, v[26:29], s[10:11] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000008F04: EE10800A 0D1C001A 00002004
	s_wait_loadcnt 0x0                                         // 000000008F10: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[26:27], v[28:29]                // 000000008F14: 7CB4391A
	v_mov_b64_e32 v[28:29], v[26:27]                           // 000000008F18: 7E383B1A
	s_or_b32 s15, vcc_lo, s15                                  // 000000008F1C: 8C0F0F6A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000008F20: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s15                       // 000000008F24: 917E0F7E
	s_cbranch_execnz 65515                                     // 000000008F28: BFA6FFEB <__ockl_dm_alloc+0x1bd8>
	s_or_b32 exec_lo, exec_lo, s14                             // 000000008F2C: 8C7E0E7E
	global_load_b64 v[18:19], v4, s[10:11] offset:16           // 000000008F30: EE05400A 00000012 00001004
	s_mov_b32 s15, exec_lo                                     // 000000008F3C: BE8F007E
	s_mov_b32 s14, exec_lo                                     // 000000008F40: BE8E007E
	v_mbcnt_lo_u32_b32 v5, s15, 0                              // 000000008F44: D71F0005 0001000F
	s_wait_xcnt 0x0                                            // 000000008F4C: BFC50000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000008F50: BF870001
	v_cmpx_eq_u32_e32 0, v5                                    // 000000008F54: 7D940A80
	s_cbranch_execz 12                                         // 000000008F58: BFA5000C <__ockl_dm_alloc+0x1c8c>
	s_bcnt1_i32_b32 s15, s15                                   // 000000008F5C: BE8F180F
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000008F60: BF870009
	v_dual_mov_b32 v27, v4 :: v_dual_mov_b32 v26, s15          // 000000008F64: CA100104 1B1A000F
	global_wb scope:SCOPE_SYS                                  // 000000008F6C: EE0B007C 000C0000 00000000
	s_wait_loadcnt 0x0                                         // 000000008F78: BFC00000
	s_wait_storecnt 0x0                                        // 000000008F7C: BFC10000
	global_atomic_add_u64 v[18:19], v[26:27], off offset:8 scope:SCOPE_SYS// 000000008F80: EE10C07C 0D0C0000 00000812
	s_wait_xcnt 0x0                                            // 000000008F8C: BFC50000
	s_or_b32 exec_lo, exec_lo, s14                             // 000000008F90: 8C7E0E7E
	s_wait_loadcnt 0x0                                         // 000000008F94: BFC00000
	global_load_b64 v[26:27], v[18:19], off offset:16          // 000000008F98: EE05407C 0000001A 00001012
	s_wait_loadcnt 0x0                                         // 000000008FA4: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, 0, v[26:27]                       // 000000008FA8: 7CB43480
	s_cbranch_vccnz 17                                         // 000000008FAC: BFA40011 <__ockl_dm_alloc+0x1cf4>
	global_load_b32 v18, v[18:19], off offset:24               // 000000008FB0: EE05007C 00000012 00001812
	s_wait_xcnt 0x0                                            // 000000008FBC: BFC50000
	v_mov_b32_e32 v19, v4                                      // 000000008FC0: 7E260304
	s_wait_loadcnt 0x0                                         // 000000008FC4: BFC00000
	v_readfirstlane_b32 s14, v18                               // 000000008FC8: 7E1C0512
	global_wb scope:SCOPE_SYS                                  // 000000008FCC: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000008FD8: BFC10000
	global_store_b64 v[26:27], v[18:19], off scope:SCOPE_SYS   // 000000008FDC: EE06C07C 090C0000 0000001A
	s_and_b32 m0, s14, 0xffffff                                // 000000008FE8: 8B7DFF0E 00FFFFFF
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000008FF0: BFB60001
	s_wait_xcnt 0x0                                            // 000000008FF4: BFC50000
	s_or_b32 exec_lo, exec_lo, s12                             // 000000008FF8: 8C7E0C7E
	v_mov_b32_e32 v11, v4                                      // 000000008FFC: 7E160304
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009000: BF870001
	v_add_nc_u64_e32 v[10:11], v[80:81], v[10:11]              // 000000009004: 50141550
	v_mov_b32_e32 v5, 1                                        // 000000009008: 7E0A0281
	s_and_saveexec_b32 s12, s7                                 // 00000000900C: BE8C2007
	s_cbranch_execz 8                                          // 000000009010: BFA50008 <__ockl_dm_alloc+0x1d34>
	global_load_b32 v5, v[14:15], off offset:20 scope:SCOPE_SYS// 000000009014: EE05007C 000C0005 0000140E
	s_wait_loadcnt 0x0                                         // 000000009020: BFC00000
	global_inv scope:SCOPE_SYS                                 // 000000009024: EE0AC07C 000C0000 00000000
	v_and_b32_e32 v5, 1, v5                                    // 000000009030: 360A0A81
	s_wait_xcnt 0x0                                            // 000000009034: BFC50000
	s_or_b32 exec_lo, exec_lo, s12                             // 000000009038: 8C7E0C7E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000903C: BF870001
	v_readfirstlane_b32 s12, v5                                // 000000009040: 7E180505
	s_cmp_eq_u32 s12, 0                                        // 000000009044: BF06800C
	s_cbranch_scc1 3                                           // 000000009048: BFA20003 <__ockl_dm_alloc+0x1d58>
	s_mov_b32 s12, 0                                           // 00000000904C: BE8C0080
	s_sleep 1                                                  // 000000009050: BF830001
	s_branch 1                                                 // 000000009054: BFA00001 <__ockl_dm_alloc+0x1d5c>
	s_mov_b32 s12, -1                                          // 000000009058: BE8C00C1
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000905C: BF870009
	s_and_not1_b32 vcc_lo, exec_lo, s12                        // 000000009060: 916A0C7E
	s_cbranch_vccnz 65512                                      // 000000009064: BFA4FFE8 <__ockl_dm_alloc+0x1d08>
	global_load_b64 v[10:11], v[10:11], off                    // 000000009068: EE05407C 0000000A 0000000A
	s_wait_xcnt 0x0                                            // 000000009074: BFC50000
	s_and_saveexec_b32 s12, s7                                 // 000000009078: BE8C2007
	s_cbranch_execz 63                                         // 00000000907C: BFA5003F <__ockl_dm_alloc+0x1e7c>
	s_clause 0x2                                               // 000000009080: BF850002
	global_load_b64 v[14:15], v4, s[10:11] offset:40           // 000000009084: EE05400A 0000000E 00002804
	global_load_b64 v[98:99], v4, s[10:11] offset:24 scope:SCOPE_SYS// 000000009090: EE05400A 000C0062 00001804
	global_load_b64 v[18:19], v4, s[10:11]                     // 00000000909C: EE05400A 00000012 00000004
	s_wait_loadcnt 0x2                                         // 0000000090A8: BFC00002
	v_readfirstlane_b32 s58, v14                               // 0000000090AC: 7E74050E
	v_readfirstlane_b32 s59, v15                               // 0000000090B0: 7E76050F
	s_add_nc_u64 s[14:15], s[58:59], 1                         // 0000000090B4: A98E813A
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 0000000090B8: BF870499
	s_add_nc_u64 s[22:23], s[14:15], s[22:23]                  // 0000000090BC: A996160E
	s_cmp_eq_u64 s[22:23], 0                                   // 0000000090C0: BF108016
	s_cselect_b32 s15, s15, s23                                // 0000000090C4: 980F170F
	s_cselect_b32 s14, s14, s22                                // 0000000090C8: 980E160E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 0000000090CC: BF8704A9
	v_dual_mov_b32 v97, s15 :: v_dual_mov_b32 v96, s14         // 0000000090D0: CA10000F 6160000E
	s_and_b64 s[22:23], s[14:15], s[58:59]                     // 0000000090D8: 8B963A0E
	s_mul_u64 s[22:23], s[22:23], 24                           // 0000000090DC: AA969816
	s_wait_loadcnt 0x0                                         // 0000000090E0: BFC00000
	v_add_nc_u64_e32 v[14:15], s[22:23], v[18:19]              // 0000000090E4: 501C2416
	global_store_b64 v[14:15], v[98:99], off                   // 0000000090E8: EE06C07C 31000000 0000000E
	global_wb scope:SCOPE_SYS                                  // 0000000090F4: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000009100: BFC10000
	s_wait_xcnt 0x0                                            // 000000009104: BFC50000
	global_atomic_cmpswap_b64 v[28:29], v4, v[96:99], s[10:11] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000009108: EE10800A 301C001C 00001804
	s_wait_loadcnt 0x0                                         // 000000009114: BFC00000
	v_cmp_ne_u64_e32 vcc_lo, v[28:29], v[98:99]                // 000000009118: 7CBAC51C
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 00000000911C: 8B7E6A7E
	s_cbranch_execz 22                                         // 000000009120: BFA50016 <__ockl_dm_alloc+0x1e7c>
	s_mov_b32 s7, 0                                            // 000000009124: BE870080
	v_dual_mov_b32 v26, s14 :: v_dual_mov_b32 v27, s15         // 000000009128: CA10000E 1A1A000F
	s_sleep 1                                                  // 000000009130: BF830001
	global_store_b64 v[14:15], v[28:29], off                   // 000000009134: EE06C07C 0E000000 0000000E
	global_wb scope:SCOPE_SYS                                  // 000000009140: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000914C: BFC10000
	s_wait_xcnt 0x0                                            // 000000009150: BFC50000
	global_atomic_cmpswap_b64 v[18:19], v4, v[26:29], s[10:11] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000009154: EE10800A 0D1C0012 00001804
	s_wait_loadcnt 0x0                                         // 000000009160: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[18:19], v[28:29]                // 000000009164: 7CB43912
	v_mov_b64_e32 v[28:29], v[18:19]                           // 000000009168: 7E383B12
	s_or_b32 s7, vcc_lo, s7                                    // 00000000916C: 8C07076A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009170: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s7                        // 000000009174: 917E077E
	s_cbranch_execnz 65515                                     // 000000009178: BFA6FFEB <__ockl_dm_alloc+0x1e28>
	s_or_b32 exec_lo, exec_lo, s12                             // 00000000917C: 8C7E0C7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009180: BF870009
	s_or_b32 exec_lo, exec_lo, s25                             // 000000009184: 8C7E197E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000009188: BF8700A9
	s_or_b32 exec_lo, exec_lo, s24                             // 00000000918C: 8C7E187E
	s_wait_loadcnt 0x0                                         // 000000009190: BFC00000
	v_readfirstlane_b32 s10, v10                               // 000000009194: 7E14050A
	s_delay_alu instid0(VALU_DEP_2)                            // 000000009198: BF870002
	v_readfirstlane_b32 s11, v11                               // 00000000919C: 7E16050B
	s_cmp_eq_u64 s[10:11], 0                                   // 0000000091A0: BF10800A
	s_cbranch_scc1 592                                         // 0000000091A4: BFA20250 <__ockl_dm_alloc+0x27e8>
	global_load_b32 v5, v[64:65], off offset:56                // 0000000091A8: EE05007C 00000005 00003840
	v_mbcnt_lo_u32_b32 v11, exec_lo, 0                         // 0000000091B4: D71F000B 0001007E
	s_bcnt1_i32_b32 s7, exec_lo                                // 0000000091BC: BE87187E
	s_wait_loadcnt 0x0                                         // 0000000091C0: BFC00000
	v_add_nc_u32_e32 v2, 31, v5                                // 0000000091C4: 4A040A9F
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(SALU_CYCLE_1)// 0000000091C8: BF8704B1
	v_lshrrev_b32_e32 v10, 5, v2                               // 0000000091CC: 32140485
	s_wait_xcnt 0x0                                            // 0000000091D0: BFC50000
	s_and_saveexec_b32 s12, s5                                 // 0000000091D4: BE8C2005
	s_xor_b32 s14, exec_lo, s12                                // 0000000091D8: 8D0E0C7E
	s_cbranch_execz 61                                         // 0000000091DC: BFA5003D <__ockl_dm_alloc+0x1fd4>
	global_load_b32 v14, v[64:65], off offset:76               // 0000000091E0: EE05007C 0000000E 00004C40
	s_mov_b32 s15, exec_lo                                     // 0000000091EC: BE8F007E
	s_wait_xcnt 0x0                                            // 0000000091F0: BFC50000
	v_cmpx_lt_u32_e64 v11, v10                                 // 0000000091F4: D4C9007E 0002150B
	s_cbranch_execz 19                                         // 0000000091FC: BFA50013 <__ockl_dm_alloc+0x1f4c>
	v_dual_mov_b32 v3, v4 :: v_dual_lshlrev_b32 v2, 2, v11     // 000000009200: CA220104 03021682
	v_mov_b32_e32 v15, v11                                     // 000000009208: 7E1E030B
	s_lshl_b32 s12, s7, 2                                      // 00000000920C: 840C8207
	s_mov_b32 s22, 0                                           // 000000009210: BE960080
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000009214: BF870092
	v_add_nc_u64_e32 v[2:3], s[10:11], v[2:3]                  // 000000009218: 5004040A
	v_add_nc_u64_e32 v[2:3], 16, v[2:3]                        // 00000000921C: 50040490
	v_add_nc_u32_e32 v15, s7, v15                              // 000000009220: 4A1E1E07
	global_store_b32 v[2:3], v4, off                           // 000000009224: EE06807C 02000000 00000002
	s_wait_xcnt 0x0                                            // 000000009230: BFC50000
	v_add_nc_u64_e32 v[2:3], s[12:13], v[2:3]                  // 000000009234: 5004040C
	v_cmp_ge_u32_e32 vcc_lo, v15, v10                          // 000000009238: 7C9C150F
	s_or_b32 s22, vcc_lo, s22                                  // 00000000923C: 8C16166A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009240: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s22                       // 000000009244: 917E167E
	s_cbranch_execnz 65525                                     // 000000009248: BFA6FFF5 <__ockl_dm_alloc+0x1f20>
	s_or_b32 exec_lo, exec_lo, s15                             // 00000000924C: 8C7E0F7E
	global_load_b32 v2, v[64:65], off offset:72                // 000000009250: EE05007C 00000002 00004840
	s_mov_b32 s12, exec_lo                                     // 00000000925C: BE8C007E
	s_wait_loadcnt 0x0                                         // 000000009260: BFC00000
	v_mad_u32 v2, v14, v11, v2                                 // 000000009264: D6350002 040A170E
	s_wait_xcnt 0x0                                            // 00000000926C: BFC50000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009270: BF870001
	v_cmpx_lt_u32_e64 v2, v5                                   // 000000009274: D4C9007E 00020B02
	s_cbranch_execz 20                                         // 00000000927C: BFA50014 <__ockl_dm_alloc+0x1fd0>
	v_mul_lo_u32 v3, v14, s7                                   // 000000009280: D72C0003 00000F0E
	s_mov_b32 s15, 0                                           // 000000009288: BE8F0080
	v_lshlrev_b32_e64 v14, v2, 1                               // 00000000928C: D518000E 00010302
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000009294: BF870092
	v_dual_lshrrev_b32 v15, 3, v2 :: v_dual_add_nc_u32 v2, v2, v3// 000000009298: CF550083 00020102 0200030F
	v_and_b32_e32 v15, 0x1ffffffc, v15                         // 0000000092A4: 361E1EFF 1FFFFFFC
	s_delay_alu instid0(VALU_DEP_2)                            // 0000000092AC: BF870002
	v_cmp_ge_u32_e32 vcc_lo, v2, v5                            // 0000000092B0: 7C9C0B02
	global_store_b32 v15, v14, s[10:11] offset:16              // 0000000092B4: EE06800A 07000000 0000100F
	s_or_b32 s15, vcc_lo, s15                                  // 0000000092C0: 8C0F0F6A
	s_wait_xcnt 0x0                                            // 0000000092C4: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s15                       // 0000000092C8: 917E0F7E
	s_cbranch_execnz 65519                                     // 0000000092CC: BFA6FFEF <__ockl_dm_alloc+0x1f8c>
	s_or_b32 exec_lo, exec_lo, s12                             // 0000000092D0: 8C7E0C7E
	s_and_not1_saveexec_b32 s14, s14                           // 0000000092D4: BE8E300E
	s_cbranch_execz 28                                         // 0000000092D8: BFA5001C <__ockl_dm_alloc+0x204c>
	s_mov_b32 s15, exec_lo                                     // 0000000092DC: BE8F007E
	v_cmpx_lt_u32_e64 v11, v10                                 // 0000000092E0: D4C9007E 0002150B
	s_cbranch_execz 23                                         // 0000000092E8: BFA50017 <__ockl_dm_alloc+0x2048>
	global_load_b32 v14, v[64:65], off offset:80               // 0000000092EC: EE05007C 0000000E 00005040
	v_dual_mov_b32 v3, v4 :: v_dual_lshlrev_b32 v2, 2, v11     // 0000000092F8: CA220104 03021682
	v_mov_b32_e32 v15, v11                                     // 000000009300: 7E1E030B
	s_lshl_b32 s12, s7, 2                                      // 000000009304: 840C8207
	s_mov_b32 s22, 0                                           // 000000009308: BE960080
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000930C: BF870092
	v_add_nc_u64_e32 v[2:3], s[10:11], v[2:3]                  // 000000009310: 5004040A
	v_add_nc_u64_e32 v[2:3], 16, v[2:3]                        // 000000009314: 50040490
	v_add_nc_u32_e32 v15, s7, v15                              // 000000009318: 4A1E1E07
	s_wait_loadcnt 0x0                                         // 00000000931C: BFC00000
	global_store_b32 v[2:3], v14, off                          // 000000009320: EE06807C 07000000 00000002
	s_wait_xcnt 0x0                                            // 00000000932C: BFC50000
	v_add_nc_u64_e32 v[2:3], s[12:13], v[2:3]                  // 000000009330: 5004040C
	v_cmp_ge_u32_e32 vcc_lo, v15, v10                          // 000000009334: 7C9C150F
	s_or_b32 s22, vcc_lo, s22                                  // 000000009338: 8C16166A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000933C: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s22                       // 000000009340: 917E167E
	s_cbranch_execnz 65524                                     // 000000009344: BFA6FFF4 <__ockl_dm_alloc+0x2018>
	s_or_b32 exec_lo, exec_lo, s15                             // 000000009348: 8C7E0F7E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000934C: BF870499
	s_or_b32 exec_lo, exec_lo, s14                             // 000000009350: 8C7E0E7E
	s_mov_b32 s7, exec_lo                                      // 000000009354: BE87007E
	v_cmpx_eq_u32_e32 0, v11                                   // 000000009358: 7D941680
	s_cbranch_execz 17                                         // 00000000935C: BFA50011 <__ockl_dm_alloc+0x20a4>
	s_and_saveexec_b32 s12, s3                                 // 000000009360: BE8C2003
	s_cbranch_execz 10                                         // 000000009364: BFA5000A <__ockl_dm_alloc+0x2090>
	v_add_nc_u32_e32 v2, -1, v10                               // 000000009368: 4A0414C1
	global_load_b32 v3, v2, s[10:11] offset:16 scale_offset    // 00000000936C: EE05000A 00010003 00001002
	s_wait_loadcnt 0x0                                         // 000000009378: BFC00000
	v_lshl_or_b32 v3, -1, v5, v3                               // 00000000937C: D6560003 040E0AC1
	global_store_b32 v2, v3, s[10:11] offset:16 scale_offset   // 000000009384: EE06800A 01810000 00001002
	s_wait_xcnt 0x0                                            // 000000009390: BFC50000
	s_or_b32 exec_lo, exec_lo, s12                             // 000000009394: 8C7E0C7E
	global_store_b128 v4, v[22:25], s[10:11]                   // 000000009398: EE07400A 0B000000 00000004
	s_wait_xcnt 0x0                                            // 0000000093A4: BFC50000
	s_or_b32 exec_lo, exec_lo, s7                              // 0000000093A8: 8C7E077E
	v_mov_b32_e32 v2, s47                                      // 0000000093AC: 7E04022F
	s_and_saveexec_b32 s7, s6                                  // 0000000093B0: BE872006
	s_cbranch_execz 3                                          // 0000000093B4: BFA50003 <__ockl_dm_alloc+0x20c4>
	global_load_b32 v2, v[68:69], off offset:2304 scope:SCOPE_DEV// 0000000093B8: EE05007C 00080002 00090044
	s_wait_xcnt 0x0                                            // 0000000093C4: BFC50000
	s_or_b32 exec_lo, exec_lo, s7                              // 0000000093C8: 8C7E077E
	s_wait_loadcnt 0x0                                         // 0000000093CC: BFC00000
	v_readfirstlane_b32 s47, v2                                // 0000000093D0: 7E5E0502
	s_cmp_eq_u32 s47, 0x10100                                  // 0000000093D4: BF06FF2F 00010100
	s_cbranch_scc1 82                                          // 0000000093DC: BFA20052 <__ockl_dm_alloc+0x2228>
	v_mov_b32_e32 v2, s56                                      // 0000000093E0: 7E040238
	s_and_saveexec_b32 s7, s6                                  // 0000000093E4: BE872006
	s_cbranch_execz 3                                          // 0000000093E8: BFA50003 <__ockl_dm_alloc+0x20f8>
	global_load_b32 v2, v[68:69], off offset:4352 scope:SCOPE_DEV// 0000000093EC: EE05007C 00080002 00110044
	s_wait_xcnt 0x0                                            // 0000000093F8: BFC50000
	s_or_b32 exec_lo, exec_lo, s7                              // 0000000093FC: 8C7E077E
	s_wait_loadcnt 0x0                                         // 000000009400: BFC00000
	v_readfirstlane_b32 s56, v2                                // 000000009404: 7E700502
	s_mov_b32 s7, -1                                           // 000000009408: BE8700C1
	s_mov_b32 s12, -1                                          // 00000000940C: BE8C00C1
	s_cmp_lg_u32 s47, s56                                      // 000000009410: BF07382F
	s_cbranch_scc0 66                                          // 000000009414: BFA10042 <__ockl_dm_alloc+0x2220>
	v_dual_mov_b32 v2, 0 :: v_dual_mov_b32 v3, 0               // 000000009418: CA100080 02020080
	s_and_saveexec_b32 s7, s6                                  // 000000009420: BE872006
	s_cbranch_execz 52                                         // 000000009424: BFA50034 <__ockl_dm_alloc+0x21f8>
	v_mov_b64_e32 v[2:3], v[66:67]                             // 000000009428: 7E043B42
	s_cmp_lt_u32 s47, 0x100                                    // 00000000942C: BF0AFF2F 00000100
	s_mov_b32 s12, s47                                         // 000000009434: BE8C002F
	s_cbranch_scc1 11                                          // 000000009438: BFA2000B <__ockl_dm_alloc+0x2168>
	s_add_co_i32 s12, s47, 0xffffff00                          // 00000000943C: 810CFF2F FFFFFF00
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 000000009444: BF870499
	s_lshr_b32 s12, s12, 8                                     // 000000009448: 850C880C
	v_mad_nc_u64_u32 v[2:3], s12, 24, v[54:55]                 // 00000000944C: D6FA0002 04D9300C
	s_and_b32 s12, s47, 0xff                                   // 000000009454: 8B0CFF2F 000000FF
	global_load_b64 v[2:3], v[2:3], off offset:22528 scope:SCOPE_DEV// 00000000945C: EE05407C 00080002 00580002
	s_wait_loadcnt 0x0                                         // 000000009468: BFC00000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000946C: BF870001
	v_mad_nc_u64_u32 v[10:11], s12, 24, v[2:3]                 // 000000009470: D6FA000A 0409300C
	s_wait_xcnt 0x0                                            // 000000009478: BFC50000
	v_dual_mov_b32 v14, s47 :: v_dual_mov_b32 v2, s10          // 00000000947C: CF20802F 0000000A 0200000E
	v_dual_mov_b32 v3, s11 :: v_dual_mov_b32 v5, v4            // 000000009488: CF20800B 00000104 05000003
	global_store_b32 v4, v14, s[10:11] offset:4                // 000000009494: EE06800A 07000000 00000404
	s_wait_xcnt 0x0                                            // 0000000094A0: BFC50000
	global_atomic_cmpswap_b64 v[2:3], v[10:11], v[2:5], off offset:8 th:TH_ATOMIC_RETURN scope:SCOPE_DEV// 0000000094A4: EE10807C 01180002 0000080A
	s_wait_loadcnt 0x0                                         // 0000000094B0: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, 0, v[2:3]                         // 0000000094B4: 7CB40480
	s_wait_xcnt 0x0                                            // 0000000094B8: BFC50000
	v_dual_mov_b32 v2, 0 :: v_dual_mov_b32 v3, 0               // 0000000094BC: CA100080 02020080
	s_and_saveexec_b32 s12, vcc_lo                             // 0000000094C4: BE8C206A
	s_cbranch_execz 9                                          // 0000000094C8: BFA50009 <__ockl_dm_alloc+0x21f0>
	global_wb scope:SCOPE_DEV                                  // 0000000094CC: EE0B007C 00080000 00000000
	s_wait_storecnt 0x0                                        // 0000000094D8: BFC10000
	global_atomic_add_u32 v[68:69], v83, off offset:2304 scope:SCOPE_DEV// 0000000094DC: EE0D407C 29880000 00090044
	v_dual_mov_b32 v2, v11 :: v_dual_mov_b32 v3, v10           // 0000000094E8: CA10010B 0202010A
	s_wait_xcnt 0x0                                            // 0000000094F0: BFC50000
	s_or_b32 exec_lo, exec_lo, s12                             // 0000000094F4: 8C7E0C7E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 0000000094F8: BF870099
	s_or_b32 exec_lo, exec_lo, s7                              // 0000000094FC: 8C7E077E
	v_readfirstlane_b32 s14, v3                                // 000000009500: 7E1C0503
	v_readfirstlane_b32 s15, v2                                // 000000009504: 7E1E0502
	s_mov_b32 s12, -1                                          // 000000009508: BE8C00C1
	s_cmp_lg_u64 s[14:15], 0                                   // 00000000950C: BF11800E
	s_cbranch_scc1 2                                           // 000000009510: BFA20002 <__ockl_dm_alloc+0x221c>
	s_mov_b32 s12, 0                                           // 000000009514: BE8C0080
	s_sleep 2                                                  // 000000009518: BF830002
	s_mov_b32 s7, 0                                            // 00000000951C: BE870080
	s_mov_b32 s22, 0                                           // 000000009520: BE960080
	s_branch 3                                                 // 000000009524: BFA00003 <__ockl_dm_alloc+0x2234>
	s_mov_b32 s22, -1                                          // 000000009528: BE9600C1
	s_mov_b32 s7, 0                                            // 00000000952C: BE870080
	s_mov_b32 s12, -1                                          // 000000009530: BE8C00C1
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009534: BF870009
	s_and_b32 vcc_lo, exec_lo, s12                             // 000000009538: 8B6A0C7E
	s_cbranch_vccz 65435                                       // 00000000953C: BFA3FF9B <__ockl_dm_alloc+0x20ac>
	s_and_b32 vcc_lo, exec_lo, s22                             // 000000009540: 8B6A167E
	s_cbranch_vccnz 359                                        // 000000009544: BFA40167 <__ockl_dm_alloc+0x27e4>
	s_xor_b32 s7, s7, -1                                       // 000000009548: 8D07C107
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000954C: BF870009
	s_and_b32 vcc_lo, exec_lo, s7                              // 000000009550: 8B6A077E
	s_mov_b32 s7, -1                                           // 000000009554: BE8700C1
	s_cbranch_vccz 1                                           // 000000009558: BFA30001 <__ockl_dm_alloc+0x2260>
	s_mov_b32 s7, 0                                            // 00000000955C: BE870080
	v_mov_b64_e32 v[2:3], s[14:15]                             // 000000009560: 7E043A0E
	s_and_not1_b32 vcc_lo, exec_lo, s7                         // 000000009564: 916A077E
	s_mov_b32 s7, 0                                            // 000000009568: BE870080
	s_cbranch_vccnz 351                                        // 00000000956C: BFA4015F <__ockl_dm_alloc+0x27ec>
	s_and_saveexec_b32 s47, s6                                 // 000000009570: BEAF2006
	s_cbranch_execz 343                                        // 000000009574: BFA50157 <__ockl_dm_alloc+0x27d4>
	s_load_b64 s[22:23], s[8:9], 0x50                          // 000000009578: F4002584 F8000050
	v_readfirstlane_b32 s7, v82                                // 000000009580: 7E0E0552
	v_mov_b64_e32 v[2:3], 0                                    // 000000009584: 7E043A80
	s_delay_alu instid0(VALU_DEP_2)                            // 000000009588: BF870002
	v_cmp_eq_u32_e64 s7, s7, v82                               // 00000000958C: D44A0007 0002A407
	s_and_saveexec_b32 s12, s7                                 // 000000009594: BE8C2007
	s_cbranch_execz 79                                         // 000000009598: BFA5004F <__ockl_dm_alloc+0x23d8>
	s_wait_kmcnt 0x0                                           // 00000000959C: BFC70000
	global_load_b64 v[28:29], v4, s[22:23] offset:24 scope:SCOPE_SYS// 0000000095A0: EE054016 000C001C 00001804
	s_wait_loadcnt 0x0                                         // 0000000095AC: BFC00000
	global_inv scope:SCOPE_SYS                                 // 0000000095B0: EE0AC07C 000C0000 00000000
	s_clause 0x1                                               // 0000000095BC: BF850001
	global_load_b64 v[2:3], v4, s[22:23] offset:40             // 0000000095C0: EE054016 00000002 00002804
	global_load_b64 v[10:11], v4, s[22:23]                     // 0000000095CC: EE054016 0000000A 00000004
	s_mov_b32 s14, exec_lo                                     // 0000000095D8: BE8E007E
	s_wait_loadcnt 0x1                                         // 0000000095DC: BFC00001
	v_and_b32_e32 v2, v2, v28                                  // 0000000095E0: 36043902
	v_and_b32_e32 v3, v3, v29                                  // 0000000095E4: 36063B03
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 0000000095E8: BF8700A1
	v_mul_u64_e32 v[2:3], 24, v[2:3]                           // 0000000095EC: 54040498
	s_wait_loadcnt 0x0                                         // 0000000095F0: BFC00000
	v_add_nc_u64_e32 v[2:3], v[10:11], v[2:3]                  // 0000000095F4: 5004050A
	global_load_b64 v[26:27], v[2:3], off scope:SCOPE_SYS      // 0000000095F8: EE05407C 000C001A 00000002
	s_wait_xcnt 0x0                                            // 000000009604: BFC50000
	s_wait_loadcnt 0x0                                         // 000000009608: BFC00000
	global_atomic_cmpswap_b64 v[2:3], v4, v[26:29], s[22:23] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000960C: EE108016 0D1C0002 00001804
	s_wait_loadcnt 0x0                                         // 000000009618: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000961C: EE0AC07C 000C0000 00000000
	s_wait_xcnt 0x0                                            // 000000009628: BFC50000
	v_cmpx_ne_u64_e64 v[2:3], v[28:29]                         // 00000000962C: D4DD007E 00023902
	s_cbranch_execz 38                                         // 000000009634: BFA50026 <__ockl_dm_alloc+0x23d0>
	s_mov_b32 s15, 0                                           // 000000009638: BE8F0080
	s_sleep 1                                                  // 00000000963C: BF830001
	s_clause 0x1                                               // 000000009640: BF850001
	global_load_b64 v[10:11], v4, s[22:23] offset:40           // 000000009644: EE054016 0000000A 00002804
	global_load_b64 v[14:15], v4, s[22:23]                     // 000000009650: EE054016 0000000E 00000004
	v_mov_b64_e32 v[28:29], v[2:3]                             // 00000000965C: 7E383B02
	s_wait_loadcnt 0x1                                         // 000000009660: BFC00001
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000009664: BF870111
	v_and_b32_e32 v2, v10, v28                                 // 000000009668: 3604390A
	v_and_b32_e32 v5, v11, v29                                 // 00000000966C: 360A3B0B
	s_wait_loadcnt 0x0                                         // 000000009670: BFC00000
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000009674: BF870092
	v_mad_nc_u64_u32 v[2:3], v2, 24, v[14:15]                  // 000000009678: D6FA0002 04393102
	v_mad_u32 v3, v5, 24, v3                                   // 000000009680: D6350003 040D3105
	global_load_b64 v[26:27], v[2:3], off scope:SCOPE_SYS      // 000000009688: EE05407C 000C001A 00000002
	s_wait_xcnt 0x0                                            // 000000009694: BFC50000
	s_wait_loadcnt 0x0                                         // 000000009698: BFC00000
	global_atomic_cmpswap_b64 v[2:3], v4, v[26:29], s[22:23] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000969C: EE108016 0D1C0002 00001804
	s_wait_loadcnt 0x0                                         // 0000000096A8: BFC00000
	global_inv scope:SCOPE_SYS                                 // 0000000096AC: EE0AC07C 000C0000 00000000
	v_cmp_eq_u64_e32 vcc_lo, v[2:3], v[28:29]                  // 0000000096B8: 7CB43902
	s_or_b32 s15, vcc_lo, s15                                  // 0000000096BC: 8C0F0F6A
	s_wait_xcnt 0x0                                            // 0000000096C0: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s15                       // 0000000096C4: 917E0F7E
	s_cbranch_execnz 65500                                     // 0000000096C8: BFA6FFDC <__ockl_dm_alloc+0x233c>
	s_or_b32 exec_lo, exec_lo, s15                             // 0000000096CC: 8C7E0F7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000096D0: BF870009
	s_or_b32 exec_lo, exec_lo, s14                             // 0000000096D4: 8C7E0E7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000096D8: BF870009
	s_or_b32 exec_lo, exec_lo, s12                             // 0000000096DC: 8C7E0C7E
	s_wait_kmcnt 0x0                                           // 0000000096E0: BFC70000
	s_clause 0x1                                               // 0000000096E4: BF850001
	global_load_b64 v[10:11], v4, s[22:23] offset:40           // 0000000096E8: EE054016 0000000A 00002804
	global_load_b128 v[26:29], v4, s[22:23]                    // 0000000096F4: EE05C016 0000001A 00000004
	v_readfirstlane_b32 s24, v2                                // 000000009700: 7E300502
	v_readfirstlane_b32 s25, v3                                // 000000009704: 7E320503
	s_mov_b32 s12, exec_lo                                     // 000000009708: BE8C007E
	s_wait_loadcnt 0x1                                         // 00000000970C: BFC00001
	v_and_b32_e32 v14, s24, v10                                // 000000009710: 361C1418
	v_and_b32_e32 v15, s25, v11                                // 000000009714: 361E1619
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 000000009718: BF8700A1
	v_mul_u64_e32 v[2:3], 24, v[14:15]                         // 00000000971C: 54041C98
	s_wait_loadcnt 0x0                                         // 000000009720: BFC00000
	v_add_nc_u64_e32 v[2:3], v[26:27], v[2:3]                  // 000000009724: 5004051A
	s_wait_xcnt 0x0                                            // 000000009728: BFC50000
	s_and_saveexec_b32 s14, s7                                 // 00000000972C: BE8E2007
	s_cbranch_execz 5                                          // 000000009730: BFA50005 <__ockl_dm_alloc+0x2448>
	v_dual_mov_b32 v10, s12 :: v_dual_mov_b32 v11, v4          // 000000009734: CA10000C 0A0A0104
	global_store_b128 v[2:3], v[10:13], off offset:8           // 00000000973C: EE07407C 05000000 00000802
	s_wait_xcnt 0x0                                            // 000000009748: BFC50000
	s_or_b32 exec_lo, exec_lo, s14                             // 00000000974C: 8C7E0E7E
	v_lshlrev_b64_e32 v[10:11], 12, v[14:15]                   // 000000009750: 3E141C8C
	s_mov_b32 s14, s13                                         // 000000009754: BE8E000D
	s_mov_b32 s15, s13                                         // 000000009758: BE8F000D
	s_mov_b32 s12, s13                                         // 00000000975C: BE8C000D
	v_mov_b64_e32 v[14:15], s[10:11]                           // 000000009760: 7E1C3A0A
	v_mov_b64_e32 v[98:99], s[14:15]                           // 000000009764: 7EC43A0E
	v_mov_b64_e32 v[96:97], s[12:13]                           // 000000009768: 7EC03A0C
	v_add_nc_u64_e32 v[10:11], v[28:29], v[10:11]              // 00000000976C: 5014151C
	v_lshlrev_b32_e32 v5, 6, v82                               // 000000009770: 300AA486
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_3)// 000000009774: BF870192
	v_readfirstlane_b32 s10, v10                               // 000000009778: 7E14050A
	v_readfirstlane_b32 s11, v11                               // 00000000977C: 7E16050B
	s_clause 0x4                                               // 000000009780: BF850004
	global_store_b64 v5, v[14:15], s[10:11]                    // 000000009784: EE06C00A 07000000 00000005
	global_store_b128 v5, v[96:99], s[10:11] offset:8          // 000000009790: EE07400A 30000000 00000805
	global_store_b128 v5, v[96:99], s[10:11] offset:24         // 00000000979C: EE07400A 30000000 00001805
	global_store_b128 v5, v[96:99], s[10:11] offset:40         // 0000000097A8: EE07400A 30000000 00002805
	global_store_b64 v5, v[34:35], s[10:11] offset:56          // 0000000097B4: EE06C00A 11000000 00003805
	s_wait_xcnt 0x0                                            // 0000000097C0: BFC50000
	s_and_saveexec_b32 s10, s7                                 // 0000000097C4: BE8A2007
	s_cbranch_execz 103                                        // 0000000097C8: BFA50067 <__ockl_dm_alloc+0x2668>
	s_clause 0x1                                               // 0000000097CC: BF850001
	global_load_b64 v[98:99], v4, s[22:23] offset:32 scope:SCOPE_SYS// 0000000097D0: EE054016 000C0062 00002004
	global_load_b64 v[10:11], v4, s[22:23] offset:40           // 0000000097DC: EE054016 0000000A 00002804
	s_mov_b32 s11, exec_lo                                     // 0000000097E8: BE8B007E
	v_dual_mov_b32 v96, s24 :: v_dual_mov_b32 v97, s25         // 0000000097EC: CA100018 60600019
	s_wait_loadcnt 0x0                                         // 0000000097F4: BFC00000
	v_and_b32_e32 v11, s25, v11                                // 0000000097F8: 36161619
	v_and_b32_e32 v10, s24, v10                                // 0000000097FC: 36141418
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000009800: BF870091
	v_mul_u64_e32 v[10:11], 24, v[10:11]                       // 000000009804: 54141498
	v_add_nc_u64_e32 v[10:11], v[26:27], v[10:11]              // 000000009808: 5014151A
	global_store_b64 v[10:11], v[98:99], off                   // 00000000980C: EE06C07C 31000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 000000009818: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000009824: BFC10000
	s_wait_xcnt 0x0                                            // 000000009828: BFC50000
	global_atomic_cmpswap_b64 v[28:29], v4, v[96:99], s[22:23] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000982C: EE108016 301C001C 00002004
	s_wait_loadcnt 0x0                                         // 000000009838: BFC00000
	v_cmpx_ne_u64_e64 v[28:29], v[98:99]                       // 00000000983C: D4DD007E 0002C51C
	s_cbranch_execz 22                                         // 000000009844: BFA50016 <__ockl_dm_alloc+0x25a0>
	s_mov_b32 s12, 0                                           // 000000009848: BE8C0080
	v_dual_mov_b32 v26, s24 :: v_dual_mov_b32 v27, s25         // 00000000984C: CA100018 1A1A0019
	s_sleep 1                                                  // 000000009854: BF830001
	global_store_b64 v[10:11], v[28:29], off                   // 000000009858: EE06C07C 0E000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 000000009864: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000009870: BFC10000
	s_wait_xcnt 0x0                                            // 000000009874: BFC50000
	global_atomic_cmpswap_b64 v[14:15], v4, v[26:29], s[22:23] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000009878: EE108016 0D1C000E 00002004
	s_wait_loadcnt 0x0                                         // 000000009884: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[14:15], v[28:29]                // 000000009888: 7CB4390E
	v_mov_b64_e32 v[28:29], v[14:15]                           // 00000000988C: 7E383B0E
	s_or_b32 s12, vcc_lo, s12                                  // 000000009890: 8C0C0C6A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009894: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s12                       // 000000009898: 917E0C7E
	s_cbranch_execnz 65515                                     // 00000000989C: BFA6FFEB <__ockl_dm_alloc+0x254c>
	s_or_b32 exec_lo, exec_lo, s11                             // 0000000098A0: 8C7E0B7E
	global_load_b64 v[10:11], v4, s[22:23] offset:16           // 0000000098A4: EE054016 0000000A 00001004
	s_mov_b32 s12, exec_lo                                     // 0000000098B0: BE8C007E
	s_mov_b32 s11, exec_lo                                     // 0000000098B4: BE8B007E
	v_mbcnt_lo_u32_b32 v5, s12, 0                              // 0000000098B8: D71F0005 0001000C
	s_wait_xcnt 0x0                                            // 0000000098C0: BFC50000
	s_delay_alu instid0(VALU_DEP_1)                            // 0000000098C4: BF870001
	v_cmpx_eq_u32_e32 0, v5                                    // 0000000098C8: 7D940A80
	s_cbranch_execz 12                                         // 0000000098CC: BFA5000C <__ockl_dm_alloc+0x2600>
	s_bcnt1_i32_b32 s12, s12                                   // 0000000098D0: BE8C180C
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000098D4: BF870009
	v_dual_mov_b32 v15, v4 :: v_dual_mov_b32 v14, s12          // 0000000098D8: CA100104 0F0E000C
	global_wb scope:SCOPE_SYS                                  // 0000000098E0: EE0B007C 000C0000 00000000
	s_wait_loadcnt 0x0                                         // 0000000098EC: BFC00000
	s_wait_storecnt 0x0                                        // 0000000098F0: BFC10000
	global_atomic_add_u64 v[10:11], v[14:15], off offset:8 scope:SCOPE_SYS// 0000000098F4: EE10C07C 070C0000 0000080A
	s_wait_xcnt 0x0                                            // 000000009900: BFC50000
	s_or_b32 exec_lo, exec_lo, s11                             // 000000009904: 8C7E0B7E
	s_wait_loadcnt 0x0                                         // 000000009908: BFC00000
	global_load_b64 v[14:15], v[10:11], off offset:16          // 00000000990C: EE05407C 0000000E 0000100A
	s_wait_loadcnt 0x0                                         // 000000009918: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, 0, v[14:15]                       // 00000000991C: 7CB41C80
	s_cbranch_vccnz 17                                         // 000000009920: BFA40011 <__ockl_dm_alloc+0x2668>
	global_load_b32 v10, v[10:11], off offset:24               // 000000009924: EE05007C 0000000A 0000180A
	s_wait_xcnt 0x0                                            // 000000009930: BFC50000
	v_mov_b32_e32 v11, v4                                      // 000000009934: 7E160304
	s_wait_loadcnt 0x0                                         // 000000009938: BFC00000
	v_readfirstlane_b32 s11, v10                               // 00000000993C: 7E16050A
	global_wb scope:SCOPE_SYS                                  // 000000009940: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000994C: BFC10000
	global_store_b64 v[14:15], v[10:11], off scope:SCOPE_SYS   // 000000009950: EE06C07C 050C0000 0000000E
	s_and_b32 m0, s11, 0xffffff                                // 00000000995C: 8B7DFF0B 00FFFFFF
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 000000009964: BFB60001
	s_wait_xcnt 0x0                                            // 000000009968: BFC50000
	s_or_b32 exec_lo, exec_lo, s10                             // 00000000996C: 8C7E0A7E
	v_mov_b32_e32 v5, 1                                        // 000000009970: 7E0A0281
	s_and_saveexec_b32 s10, s7                                 // 000000009974: BE8A2007
	s_cbranch_execz 8                                          // 000000009978: BFA50008 <__ockl_dm_alloc+0x269c>
	global_load_b32 v5, v[2:3], off offset:20 scope:SCOPE_SYS  // 00000000997C: EE05007C 000C0005 00001402
	s_wait_loadcnt 0x0                                         // 000000009988: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000998C: EE0AC07C 000C0000 00000000
	v_and_b32_e32 v5, 1, v5                                    // 000000009998: 360A0A81
	s_wait_xcnt 0x0                                            // 00000000999C: BFC50000
	s_or_b32 exec_lo, exec_lo, s10                             // 0000000099A0: 8C7E0A7E
	s_delay_alu instid0(VALU_DEP_1)                            // 0000000099A4: BF870001
	v_readfirstlane_b32 s10, v5                                // 0000000099A8: 7E140505
	s_cmp_eq_u32 s10, 0                                        // 0000000099AC: BF06800A
	s_cbranch_scc1 3                                           // 0000000099B0: BFA20003 <__ockl_dm_alloc+0x26c0>
	s_mov_b32 s10, 0                                           // 0000000099B4: BE8A0080
	s_sleep 1                                                  // 0000000099B8: BF830001
	s_branch 1                                                 // 0000000099BC: BFA00001 <__ockl_dm_alloc+0x26c4>
	s_mov_b32 s10, -1                                          // 0000000099C0: BE8A00C1
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000099C4: BF870009
	s_and_not1_b32 vcc_lo, exec_lo, s10                        // 0000000099C8: 916A0A7E
	s_cbranch_vccnz 65512                                      // 0000000099CC: BFA4FFE8 <__ockl_dm_alloc+0x2670>
	s_and_b32 exec_lo, exec_lo, s7                             // 0000000099D0: 8B7E077E
	s_cbranch_execz 63                                         // 0000000099D4: BFA5003F <__ockl_dm_alloc+0x27d4>
	s_clause 0x2                                               // 0000000099D8: BF850002
	global_load_b64 v[2:3], v4, s[22:23] offset:40             // 0000000099DC: EE054016 00000002 00002804
	global_load_b64 v[98:99], v4, s[22:23] offset:24 scope:SCOPE_SYS// 0000000099E8: EE054016 000C0062 00001804
	global_load_b64 v[10:11], v4, s[22:23]                     // 0000000099F4: EE054016 0000000A 00000004
	s_wait_loadcnt 0x2                                         // 000000009A00: BFC00002
	v_readfirstlane_b32 s14, v2                                // 000000009A04: 7E1C0502
	v_readfirstlane_b32 s15, v3                                // 000000009A08: 7E1E0503
	s_add_nc_u64 s[10:11], s[14:15], 1                         // 000000009A0C: A98A810E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 000000009A10: BF870499
	s_add_nc_u64 s[24:25], s[10:11], s[24:25]                  // 000000009A14: A998180A
	s_cmp_eq_u64 s[24:25], 0                                   // 000000009A18: BF108018
	s_cselect_b32 s11, s11, s25                                // 000000009A1C: 980B190B
	s_cselect_b32 s10, s10, s24                                // 000000009A20: 980A180A
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 000000009A24: BF8704A9
	v_dual_mov_b32 v97, s11 :: v_dual_mov_b32 v96, s10         // 000000009A28: CA10000B 6160000A
	s_and_b64 s[14:15], s[10:11], s[14:15]                     // 000000009A30: 8B8E0E0A
	s_mul_u64 s[14:15], s[14:15], 24                           // 000000009A34: AA8E980E
	s_wait_loadcnt 0x0                                         // 000000009A38: BFC00000
	v_add_nc_u64_e32 v[2:3], s[14:15], v[10:11]                // 000000009A3C: 5004140E
	global_store_b64 v[2:3], v[98:99], off                     // 000000009A40: EE06C07C 31000000 00000002
	global_wb scope:SCOPE_SYS                                  // 000000009A4C: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000009A58: BFC10000
	s_wait_xcnt 0x0                                            // 000000009A5C: BFC50000
	global_atomic_cmpswap_b64 v[28:29], v4, v[96:99], s[22:23] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000009A60: EE108016 301C001C 00001804
	s_wait_loadcnt 0x0                                         // 000000009A6C: BFC00000
	v_cmp_ne_u64_e32 vcc_lo, v[28:29], v[98:99]                // 000000009A70: 7CBAC51C
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 000000009A74: 8B7E6A7E
	s_cbranch_execz 22                                         // 000000009A78: BFA50016 <__ockl_dm_alloc+0x27d4>
	s_mov_b32 s7, 0                                            // 000000009A7C: BE870080
	v_dual_mov_b32 v26, s10 :: v_dual_mov_b32 v27, s11         // 000000009A80: CA10000A 1A1A000B
	s_sleep 1                                                  // 000000009A88: BF830001
	global_store_b64 v[2:3], v[28:29], off                     // 000000009A8C: EE06C07C 0E000000 00000002
	global_wb scope:SCOPE_SYS                                  // 000000009A98: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 000000009AA4: BFC10000
	s_wait_xcnt 0x0                                            // 000000009AA8: BFC50000
	global_atomic_cmpswap_b64 v[10:11], v4, v[26:29], s[22:23] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 000000009AAC: EE108016 0D1C000A 00001804
	s_wait_loadcnt 0x0                                         // 000000009AB8: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[10:11], v[28:29]                // 000000009ABC: 7CB4390A
	v_mov_b64_e32 v[28:29], v[10:11]                           // 000000009AC0: 7E383B0A
	s_or_b32 s7, vcc_lo, s7                                    // 000000009AC4: 8C07076A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009AC8: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s7                        // 000000009ACC: 917E077E
	s_cbranch_execnz 65515                                     // 000000009AD0: BFA6FFEB <__ockl_dm_alloc+0x2780>
	s_or_b32 exec_lo, exec_lo, s47                             // 000000009AD4: 8C7E2F7E
	v_mov_b64_e32 v[2:3], v[70:71]                             // 000000009AD8: 7E043B46
	s_mov_b32 s7, -1                                           // 000000009ADC: BE8700C1
	s_branch 2                                                 // 000000009AE0: BFA00002 <__ockl_dm_alloc+0x27ec>
	v_mov_b64_e32 v[2:3], 0                                    // 000000009AE4: 7E043A80
	s_mov_b32 s7, 0                                            // 000000009AE8: BE870080
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009AEC: BF870001
	v_mov_b64_e32 v[70:71], v[2:3]                             // 000000009AF0: 7E8C3B02
	s_xor_b32 s7, s7, -1                                       // 000000009AF4: 8D07C107
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009AF8: BF870009
	s_and_not1_b32 vcc_lo, exec_lo, s7                         // 000000009AFC: 916A077E
	s_cbranch_vccnz 63483                                      // 000000009B00: BFA4F7FB <__ockl_dm_alloc+0x7f0>
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009B04: BF870001
	v_cmp_ne_u64_e64 s14, 1, v[70:71]                          // 000000009B08: D45D000E 00028C81
	s_and_b32 vcc_lo, exec_lo, s14                             // 000000009B10: 8B6A0E7E
	s_cbranch_vccz 3                                           // 000000009B14: BFA30003 <__ockl_dm_alloc+0x2824>
	v_mov_b64_e32 v[52:53], v[70:71]                           // 000000009B18: 7E683B46
	s_branch 118                                               // 000000009B1C: BFA00076 <__ockl_dm_alloc+0x29f8>
	s_branch 117                                               // 000000009B20: BFA00075 <__ockl_dm_alloc+0x29f8>
	v_mbcnt_lo_u32_b32 v2, exec_lo, 0                          // 000000009B24: D71F0002 0001007E
	s_mov_b32 s15, exec_lo                                     // 000000009B2C: BE8F007E
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009B30: BF870001
	v_cmpx_eq_u32_e32 0, v2                                    // 000000009B34: 7D940480
	s_cbranch_execz 100                                        // 000000009B38: BFA50064 <__ockl_dm_alloc+0x29cc>
	global_load_b64 v[2:3], v[68:69], off offset:6400 scope:SCOPE_DEV// 000000009B3C: EE05407C 00080002 00190044
	s_sendmsg_rtn_b64 s[6:7], sendmsg(MSG_RTN_GET_REALTIME)    // 000000009B48: BE864D83
	s_wait_loadcnt 0x0                                         // 000000009B4C: BFC00000
	s_wait_kmcnt 0x0                                           // 000000009B50: BFC70000
	v_sub_nc_u64_e32 v[2:3], s[6:7], v[2:3]                    // 000000009B54: 52040406
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009B58: BF870001
	v_cmp_gt_u64_e32 vcc_lo, 0x4e20, v[2:3]                    // 000000009B5C: 7CB804FF 00004E20
	s_wait_xcnt 0x0                                            // 000000009B64: BFC50000
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 000000009B68: 8B7E6A7E
	s_cbranch_execz 87                                         // 000000009B6C: BFA50057 <__ockl_dm_alloc+0x29cc>
	v_readfirstlane_b32 s6, v2                                 // 000000009B70: 7E0C0502
	s_sendmsg_rtn_b64 s[10:11], sendmsg(MSG_RTN_GET_REALTIME)  // 000000009B74: BE8A4D83
	s_sub_co_i32 s12, 0x4e20, s6                               // 000000009B78: 818C06FF 00004E20
	s_wait_kmcnt 0x0                                           // 000000009B80: BFC70000
	s_add_nc_u64 s[6:7], s[12:13], s[10:11]                    // 000000009B84: A9860A0C
	s_wait_kmcnt 0x0                                           // 000000009B88: BFC70000
	s_add_nc_u64 s[22:23], s[10:11], 0x659                     // 000000009B8C: A996FF0A 00000659
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009B94: BF870009
	v_cmp_le_u64_e64 s12, s[6:7], s[22:23]                     // 000000009B98: D45B000C 00002C06
	s_and_b32 vcc_lo, exec_lo, s12                             // 000000009BA0: 8B6A0C7E
	s_cbranch_vccnz 5                                          // 000000009BA4: BFA40005 <__ockl_dm_alloc+0x28bc>
	s_sleep 0x7f                                               // 000000009BA8: BF83007F
	s_sendmsg_rtn_b64 s[10:11], sendmsg(MSG_RTN_GET_REALTIME)  // 000000009BAC: BE8A4D83
	s_branch 65525                                             // 000000009BB0: BFA0FFF5 <__ockl_dm_alloc+0x2888>
	s_sleep 63                                                 // 000000009BB4: BF83003F
	s_sendmsg_rtn_b64 s[10:11], sendmsg(MSG_RTN_GET_REALTIME)  // 000000009BB8: BE8A4D83
	s_wait_kmcnt 0x0                                           // 000000009BBC: BFC70000
	s_add_nc_u64 s[22:23], s[10:11], 0x326                     // 000000009BC0: A996FF0A 00000326
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009BC8: BF870009
	v_cmp_le_u64_e64 s12, s[6:7], s[22:23]                     // 000000009BCC: D45B000C 00002C06
	s_and_b32 vcc_lo, exec_lo, s12                             // 000000009BD4: 8B6A0C7E
	s_cbranch_vccz 65526                                       // 000000009BD8: BFA3FFF6 <__ockl_dm_alloc+0x28b4>
	s_add_nc_u64 s[22:23], s[10:11], 0x18c                     // 000000009BDC: A996FF0A 0000018C
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009BE4: BF870009
	v_cmp_le_u64_e64 s12, s[6:7], s[22:23]                     // 000000009BE8: D45B000C 00002C06
	s_and_b32 vcc_lo, exec_lo, s12                             // 000000009BF0: 8B6A0C7E
	s_cbranch_vccnz 13                                         // 000000009BF4: BFA4000D <__ockl_dm_alloc+0x292c>
	s_sleep 31                                                 // 000000009BF8: BF83001F
	s_sendmsg_rtn_b64 s[10:11], sendmsg(MSG_RTN_GET_REALTIME)  // 000000009BFC: BE8A4D83
	s_wait_kmcnt 0x0                                           // 000000009C00: BFC70000
	s_add_nc_u64 s[22:23], s[10:11], 0x18c                     // 000000009C04: A996FF0A 0000018C
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009C0C: BF870009
	v_cmp_gt_u64_e64 s12, s[6:7], s[22:23]                     // 000000009C10: D45C000C 00002C06
	s_and_b32 vcc_lo, exec_lo, s12                             // 000000009C18: 8B6A0C7E
	s_cbranch_vccnz 65526                                      // 000000009C1C: BFA4FFF6 <__ockl_dm_alloc+0x28f8>
	s_branch 2                                                 // 000000009C20: BFA00002 <__ockl_dm_alloc+0x292c>
	s_sleep 15                                                 // 000000009C24: BF83000F
	s_sendmsg_rtn_b64 s[10:11], sendmsg(MSG_RTN_GET_REALTIME)  // 000000009C28: BE8A4D83
	s_wait_kmcnt 0x0                                           // 000000009C2C: BFC70000
	s_add_nc_u64 s[22:23], s[10:11], 0xc0                      // 000000009C30: A996FF0A 000000C0
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009C38: BF870009
	v_cmp_le_u64_e64 s12, s[6:7], s[22:23]                     // 000000009C3C: D45B000C 00002C06
	s_and_b32 vcc_lo, exec_lo, s12                             // 000000009C44: 8B6A0C7E
	s_cbranch_vccz 65526                                       // 000000009C48: BFA3FFF6 <__ockl_dm_alloc+0x2924>
	s_branch 2                                                 // 000000009C4C: BFA00002 <__ockl_dm_alloc+0x2958>
	s_sleep 7                                                  // 000000009C50: BF830007
	s_sendmsg_rtn_b64 s[10:11], sendmsg(MSG_RTN_GET_REALTIME)  // 000000009C54: BE8A4D83
	s_wait_kmcnt 0x0                                           // 000000009C58: BFC70000
	s_add_nc_u64 s[22:23], s[10:11], 0x59                      // 000000009C5C: A996FF0A 00000059
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009C64: BF870009
	v_cmp_le_u64_e64 s12, s[6:7], s[22:23]                     // 000000009C68: D45B000C 00002C06
	s_and_b32 vcc_lo, exec_lo, s12                             // 000000009C70: 8B6A0C7E
	s_cbranch_vccz 65526                                       // 000000009C74: BFA3FFF6 <__ockl_dm_alloc+0x2950>
	s_branch 2                                                 // 000000009C78: BFA00002 <__ockl_dm_alloc+0x2984>
	s_sleep 3                                                  // 000000009C7C: BF830003
	s_sendmsg_rtn_b64 s[10:11], sendmsg(MSG_RTN_GET_REALTIME)  // 000000009C80: BE8A4D83
	s_wait_kmcnt 0x0                                           // 000000009C84: BFC70000
	s_add_nc_u64 s[22:23], s[10:11], 38                        // 000000009C88: A996A60A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009C8C: BF870009
	v_cmp_le_u64_e64 s12, s[6:7], s[22:23]                     // 000000009C90: D45B000C 00002C06
	s_and_b32 vcc_lo, exec_lo, s12                             // 000000009C98: 8B6A0C7E
	s_cbranch_vccz 65527                                       // 000000009C9C: BFA3FFF7 <__ockl_dm_alloc+0x297c>
	v_cmp_le_u64_e64 s10, s[6:7], s[10:11]                     // 000000009CA0: D45B000A 00001406
	s_and_b32 vcc_lo, exec_lo, s10                             // 000000009CA8: 8B6A0A7E
	s_cbranch_vccnz 7                                          // 000000009CAC: BFA40007 <__ockl_dm_alloc+0x29cc>
	s_sleep 1                                                  // 000000009CB0: BF830001
	s_sendmsg_rtn_b64 s[10:11], sendmsg(MSG_RTN_GET_REALTIME)  // 000000009CB4: BE8A4D83
	s_wait_kmcnt 0x0                                           // 000000009CB8: BFC70000
	v_cmp_gt_u64_e64 s10, s[6:7], s[10:11]                     // 000000009CBC: D45C000A 00001406
	s_and_b32 vcc_lo, exec_lo, s10                             // 000000009CC4: 8B6A0A7E
	s_cbranch_vccnz 65529                                      // 000000009CC8: BFA4FFF9 <__ockl_dm_alloc+0x29b0>
	s_or_b32 exec_lo, exec_lo, s15                             // 000000009CCC: 8C7E0F7E
	v_mov_b32_e32 v2, s45                                      // 000000009CD0: 7E04022D
	s_and_saveexec_b32 s6, s4                                  // 000000009CD4: BE862004
	s_cbranch_execz 3                                          // 000000009CD8: BFA50003 <__ockl_dm_alloc+0x29e8>
	global_load_b32 v2, v[68:69], off offset:2304 scope:SCOPE_DEV// 000000009CDC: EE05007C 00080002 00090044
	s_wait_xcnt 0x0                                            // 000000009CE8: BFC50000
	s_or_b32 exec_lo, exec_lo, s6                              // 000000009CEC: 8C7E067E
	s_wait_loadcnt 0x0                                         // 000000009CF0: BFC00000
	v_readfirstlane_b32 s45, v2                                // 000000009CF4: 7E5A0502
	s_and_b32 vcc_lo, exec_lo, s14                             // 000000009CF8: 8B6A0E7E
	s_cbranch_vccz 63190                                       // 000000009CFC: BFA3F6D6 <__ockl_dm_alloc+0x558>
	v_mov_b32_e32 v22, v6                                      // 000000009D00: 7E2C0306
	s_mov_b32 s3, 0                                            // 000000009D04: BE830080
	s_delay_alu instid0(VALU_DEP_2)                            // 000000009D08: BF870002
	v_mov_b64_e32 v[2:3], v[52:53]                             // 000000009D0C: 7E043B34
	s_and_b32 s3, s3, exec_lo                                  // 000000009D10: 8B037E03
	s_or_b32 exec_lo, exec_lo, s44                             // 000000009D14: 8C7E2C7E
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009D18: BF870001
	v_mov_b64_e32 v[52:53], v[2:3]                             // 000000009D1C: 7E683B02
	s_xor_b32 s3, s3, -1                                       // 000000009D20: 8D03C103
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 000000009D24: BF870499
	s_and_b32 s3, exec_lo, s3                                  // 000000009D28: 8B03037E
	s_or_b32 s42, s3, s42                                      // 000000009D2C: 8C2A2A03
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009D30: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s42                       // 000000009D34: 917E2A7E
	s_cbranch_execnz 62971                                     // 000000009D38: BFA6F5FB <__ockl_dm_alloc+0x228>
	s_or_b32 exec_lo, exec_lo, s42                             // 000000009D3C: 8C7E2A7E
	s_mov_b32 s2, 0                                            // 000000009D40: BE820080
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009D44: BF870009
	s_and_b32 vcc_lo, exec_lo, s2                              // 000000009D48: 8B6A027E
	s_cbranch_vccz 2350                                        // 000000009D4C: BFA3092E <__ockl_dm_alloc+0x4f08>
	v_mbcnt_lo_u32_b32 v54, exec_lo, 0                         // 000000009D50: D71F0036 0001007E
	s_bcnt1_i32_b32 s24, exec_lo                               // 000000009D58: BE98187E
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009D5C: BF870001
	v_cmp_eq_u32_e64 s2, 0, v54                                // 000000009D60: D44A0002 00026C80
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009D68: BF870001
	s_cmp_eq_u32 s41, 0                                        // 000000009D6C: BF068029
	s_mov_b32 s3, -1                                           // 000000009D70: BE8300C1
	s_cbranch_scc1 152                                         // 000000009D74: BFA20098 <__ockl_dm_alloc+0x2cd8>
	v_mov_b32_e32 v2, 0                                        // 000000009D78: 7E040280
	s_and_saveexec_b32 s4, s2                                  // 000000009D7C: BE842002
	s_cbranch_execz 3                                          // 000000009D80: BFA50003 <__ockl_dm_alloc+0x2a90>
	global_load_b32 v2, v[30:31], off scope:SCOPE_DEV          // 000000009D84: EE05007C 00080002 0000001E
	s_wait_xcnt 0x0                                            // 000000009D90: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 000000009D94: 8C7E047E
	global_load_b32 v5, v[48:49], off offset:8                 // 000000009D98: EE05007C 00000005 00000830
	s_cvt_f32_u32 s4, s41                                      // 000000009DA4: BE846529
	s_wait_loadcnt 0x1                                         // 000000009DA8: BFC00001
	v_readfirstlane_b32 s5, v2                                 // 000000009DAC: 7E0A0502
	s_sub_co_i32 s6, 0, s41                                    // 000000009DB0: 81862980
	v_rcp_iflag_f32_e32 v3, s4                                 // 000000009DB4: 7E065604
	v_add_nc_u32_e32 v2, s5, v54                               // 000000009DB8: 4A046C05
	s_delay_alu instid0(TRANS32_DEP_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_3)// 000000009DBC: BF8705A5
	v_readfirstlane_b32 s4, v3                                 // 000000009DC0: 7E080503
	s_mul_f32 s4, s4, 0x4f7ffffe                               // 000000009DC4: A204FF04 4F7FFFFE
	s_cvt_u32_f32 s4, s4                                       // 000000009DCC: BE846704
	s_delay_alu instid0(SALU_CYCLE_3) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 000000009DD0: BF87049B
	s_mul_i32 s6, s6, s4                                       // 000000009DD4: 96060406
	s_mul_hi_u32 s5, s4, s6                                    // 000000009DD8: 96850604
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 000000009DDC: BF8700B9
	s_add_co_i32 s12, s4, s5                                   // 000000009DE0: 810C0504
	s_mov_b32 s4, s41                                          // 000000009DE4: BE840029
	v_mul_hi_u32 v3, v2, s12                                   // 000000009DE8: D72D0003 00001902
	v_mul_lo_u32 v3, v3, s41                                   // 000000009DF0: D72C0003 00005303
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000009DF8: BF870091
	v_sub_nc_u32_e32 v2, v2, v3                                // 000000009DFC: 4C040702
	v_subrev_nc_u32_e32 v3, s41, v2                            // 000000009E00: 4E060429
	v_cmp_le_u32_e32 vcc_lo, s41, v2                           // 000000009E04: 7C960429
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000009E08: BF870092
	v_cndmask_b32_e32 v2, v2, v3, vcc_lo                       // 000000009E0C: 02040702
	v_subrev_nc_u32_e32 v3, s41, v2                            // 000000009E10: 4E060429
	v_cmp_le_u32_e32 vcc_lo, s41, v2                           // 000000009E14: 7C960429
	s_delay_alu instid0(VALU_DEP_2)                            // 000000009E18: BF870002
	v_cndmask_b32_e32 v10, v2, v3, vcc_lo                      // 000000009E1C: 02140702
	v_mov_b64_e32 v[2:3], v[50:51]                             // 000000009E20: 7E043B32
	s_delay_alu instid0(VALU_DEP_2)                            // 000000009E24: BF870002
	v_mov_b32_e32 v11, v10                                     // 000000009E28: 7E16030A
	s_mov_b32 s5, exec_lo                                      // 000000009E2C: BE85007E
	s_wait_xcnt 0x0                                            // 000000009E30: BFC50000
	v_cmpx_lt_u32_e32 0xff, v10                                // 000000009E34: 7D9214FF 000000FF
	s_cbranch_execz 11                                         // 000000009E3C: BFA5000B <__ockl_dm_alloc+0x2b6c>
	v_add_nc_u32_e32 v2, 0xffffff00, v10                       // 000000009E40: 4A0414FF FFFFFF00
	v_and_b32_e32 v11, 0xff, v10                               // 000000009E48: 361614FF 000000FF
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000009E50: BF870092
	v_lshrrev_b32_e32 v2, 8, v2                                // 000000009E54: 32040488
	v_mad_nc_u64_u32 v[2:3], v2, 24, v[32:33]                  // 000000009E58: D6FA0002 04813102
	global_load_b64 v[2:3], v[2:3], off offset:10240 scope:SCOPE_DEV// 000000009E60: EE05407C 00080002 00280002
	s_wait_xcnt 0x0                                            // 000000009E6C: BFC50000
	s_or_b32 exec_lo, exec_lo, s5                              // 000000009E70: 8C7E057E
	s_wait_loadcnt 0x0                                         // 000000009E74: BFC00000
	v_mad_nc_u64_u32 v[2:3], v11, 24, v[2:3]                   // 000000009E78: D6FA0002 0409310B
	global_load_b32 v2, v[2:3], off offset:16 scope:SCOPE_DEV  // 000000009E80: EE05007C 00080002 00001002
	s_wait_loadcnt 0x0                                         // 000000009E8C: BFC00000
	v_cmp_lt_u32_e32 vcc_lo, v2, v5                            // 000000009E90: 7C920B02
	s_cbranch_vccz 8                                           // 000000009E94: BFA30008 <__ockl_dm_alloc+0x2bb8>
	s_ctz_i32_b32 s5, vcc_lo                                   // 000000009E98: BE85086A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009E9C: BF870009
	s_lshl_b32 s5, s5, 2                                       // 000000009EA0: 84058205
	s_wait_xcnt 0x0                                            // 000000009EA4: BFC50000
	v_mov_b32_e32 v2, s5                                       // 000000009EA8: 7E040205
	ds_bpermute_b32 v2, v2, v10                                // 000000009EAC: DACC0000 02000A02
	s_branch 2                                                 // 000000009EB4: BFA00002 <__ockl_dm_alloc+0x2bc0>
	s_wait_xcnt 0x0                                            // 000000009EB8: BFC50000
	v_mov_b32_e32 v2, -1                                       // 000000009EBC: 7E0402C1
	s_wait_dscnt 0x0                                           // 000000009EC0: BFC60000
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_3) | instid1(SALU_CYCLE_1)// 000000009EC4: BF8704C1
	v_readfirstlane_b32 s6, v2                                 // 000000009EC8: 7E0C0502
	s_mov_b32 s7, -1                                           // 000000009ECC: BE8700C1
	s_cmp_eq_u32 s6, -1                                        // 000000009ED0: BF06C106
	s_cselect_b32 s5, -1, 0                                    // 000000009ED4: 980580C1
	s_and_b32 vcc_lo, exec_lo, s5                              // 000000009ED8: 8B6A057E
	s_cbranch_vccnz 20                                         // 000000009EDC: BFA40014 <__ockl_dm_alloc+0x2c30>
	v_mov_b64_e32 v[2:3], v[50:51]                             // 000000009EE0: 7E043B32
	s_cmp_lt_u32 s6, 0x100                                     // 000000009EE4: BF0AFF06 00000100
	s_cbranch_scc1 11                                          // 000000009EEC: BFA2000B <__ockl_dm_alloc+0x2c1c>
	s_add_co_i32 s7, s6, 0xffffff00                            // 000000009EF0: 8107FF06 FFFFFF00
	s_and_b32 s6, s6, 0xff                                     // 000000009EF8: 8B06FF06 000000FF
	s_lshr_b32 s7, s7, 8                                       // 000000009F00: 85078807
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009F04: BF870009
	v_mad_nc_u64_u32 v[2:3], s7, 24, v[32:33]                  // 000000009F08: D6FA0002 04813007
	global_load_b64 v[2:3], v[2:3], off offset:10240 scope:SCOPE_DEV// 000000009F10: EE05407C 00080002 00280002
	s_wait_loadcnt 0x0                                         // 000000009F1C: BFC00000
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009F20: BF870001
	v_mad_nc_u64_u32 v[2:3], s6, 24, v[2:3]                    // 000000009F24: D6FA0002 04093006
	s_mov_b32 s7, 0                                            // 000000009F2C: BE870080
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009F30: BF870009
	s_and_b32 vcc_lo, exec_lo, s7                              // 000000009F34: 8B6A077E
	s_cbranch_vccz 25                                          // 000000009F38: BFA30019 <__ockl_dm_alloc+0x2ca0>
	v_dual_mov_b32 v3, v4 :: v_dual_add_nc_u32 v2, s24, v10    // 000000009F3C: CA200104 03021418
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000009F44: BF870091
	v_mul_u64_e32 v[10:11], s[12:13], v[2:3]                   // 000000009F48: 5414040C
	v_mul_lo_u32 v3, v11, s41                                  // 000000009F4C: D72C0003 0000530B
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000009F54: BF870091
	v_sub_nc_u32_e32 v2, v2, v3                                // 000000009F58: 4C040702
	v_subrev_nc_u32_e32 v3, s41, v2                            // 000000009F5C: 4E060429
	v_cmp_le_u32_e32 vcc_lo, s41, v2                           // 000000009F60: 7C960429
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000009F64: BF870092
	v_cndmask_b32_e32 v2, v2, v3, vcc_lo                       // 000000009F68: 02040702
	v_subrev_nc_u32_e32 v3, s41, v2                            // 000000009F6C: 4E060429
	v_cmp_le_u32_e32 vcc_lo, s41, v2                           // 000000009F70: 7C960429
	s_delay_alu instid0(VALU_DEP_2)                            // 000000009F74: BF870002
	v_cndmask_b32_e32 v10, v2, v3, vcc_lo                      // 000000009F78: 02140702
	s_and_saveexec_b32 s6, s2                                  // 000000009F7C: BE862002
	s_cbranch_execz 3                                          // 000000009F80: BFA50003 <__ockl_dm_alloc+0x2c90>
	global_store_b32 v[30:31], v10, off scope:SCOPE_DEV        // 000000009F84: EE06807C 05080000 0000001E
	s_wait_xcnt 0x0                                            // 000000009F90: BFC50000
	s_or_b32 exec_lo, exec_lo, s6                              // 000000009F94: 8C7E067E
	s_sub_co_i32 s4, s4, s24                                   // 000000009F98: 81841804
	s_branch 2                                                 // 000000009F9C: BFA00002 <__ockl_dm_alloc+0x2ca8>
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009FA0: BF870001
	v_mov_b64_e32 v[52:53], v[2:3]                             // 000000009FA4: 7E683B02
	s_mov_b32 s6, -1                                           // 000000009FA8: BE8600C1
	s_and_not1_b32 vcc_lo, exec_lo, s5                         // 000000009FAC: 916A057E
	s_mov_b32 s5, -1                                           // 000000009FB0: BE8500C1
	s_cbranch_vccnz 3                                          // 000000009FB4: BFA40003 <__ockl_dm_alloc+0x2cc4>
	s_cmp_lt_i32 s4, 1                                         // 000000009FB8: BF048104
	s_mov_b32 s6, 0                                            // 000000009FBC: BE860080
	s_cselect_b32 s5, -1, 0                                    // 000000009FC0: 980580C1
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009FC4: BF870009
	s_and_not1_b32 vcc_lo, exec_lo, s5                         // 000000009FC8: 916A057E
	s_cbranch_vccnz 65428                                      // 000000009FCC: BFA4FF94 <__ockl_dm_alloc+0x2b20>
	s_xor_b32 s4, s6, -1                                       // 000000009FD0: 8D04C106
	s_branch 1                                                 // 000000009FD4: BFA00001 <__ockl_dm_alloc+0x2cdc>
	s_mov_b32 s4, -1                                           // 000000009FD8: BE8400C1
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009FDC: BF870009
	s_and_b32 vcc_lo, exec_lo, s4                              // 000000009FE0: 8B6A047E
	s_cbranch_vccz 2064                                        // 000000009FE4: BFA30810 <__ockl_dm_alloc+0x4d28>
	v_mbcnt_lo_u32_b32 v2, exec_lo, 0                          // 000000009FE8: D71F0002 0001007E
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009FF0: BF870001
	v_cmp_eq_u32_e64 s3, 0, v2                                 // 000000009FF4: D44A0003 00020480
	v_mov_b32_e32 v2, 0                                        // 000000009FFC: 7E040280
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000A000: BF870002
	s_and_saveexec_b32 s4, s3                                  // 00000000A004: BE842003
	s_cbranch_execz 3                                          // 00000000A008: BFA50003 <__ockl_dm_alloc+0x2d18>
	global_load_b32 v2, v[30:31], off offset:2048 scope:SCOPE_DEV// 00000000A00C: EE05007C 00080002 0008001E
	s_wait_xcnt 0x0                                            // 00000000A018: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 00000000A01C: 8C7E047E
	s_wait_loadcnt 0x0                                         // 00000000A020: BFC00000
	v_readfirstlane_b32 s25, v2                                // 00000000A024: 7E320502
	s_cmp_eq_u32 s25, 0x10100                                  // 00000000A028: BF06FF19 00010100
	s_cbranch_scc1 991                                         // 00000000A030: BFA203DF <__ockl_dm_alloc+0x3cb0>
	v_mov_b32_e32 v2, 0                                        // 00000000A034: 7E040280
	s_and_saveexec_b32 s4, s3                                  // 00000000A038: BE842003
	s_cbranch_execz 7                                          // 00000000A03C: BFA50007 <__ockl_dm_alloc+0x2d5c>
	global_atomic_cmpswap_b32 v2, v[38:39], v[36:37], off offset:4096 th:TH_ATOMIC_RETURN scope:SCOPE_DEV// 00000000A040: EE0D007C 12180002 00100026
	s_wait_loadcnt 0x0                                         // 00000000A04C: BFC00000
	v_cmp_ne_u32_e32 vcc_lo, 0, v2                             // 00000000A050: 7C9A0480
	v_cndmask_b32_e32 v2, 0x100, v2, vcc_lo                    // 00000000A054: 020404FF 00000100
	s_wait_xcnt 0x0                                            // 00000000A05C: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 00000000A060: 8C7E047E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A064: BF870001
	v_readfirstlane_b32 s42, v2                                // 00000000A068: 7E540502
	s_cmp_lg_u32 s25, s42                                      // 00000000A06C: BF072A19
	s_cbranch_scc1 978                                         // 00000000A070: BFA203D2 <__ockl_dm_alloc+0x3cbc>
	v_mbcnt_lo_u32_b32 v3, exec_lo, 0                          // 00000000A074: D71F0003 0001007E
	v_mov_b32_e32 v2, 0                                        // 00000000A07C: 7E040280
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000A080: BF870002
	v_cmp_eq_u32_e64 s4, 0, v3                                 // 00000000A084: D44A0004 00020680
	s_and_saveexec_b32 s5, s4                                  // 00000000A08C: BE852004
	s_cbranch_execz 3                                          // 00000000A090: BFA50003 <__ockl_dm_alloc+0x2da0>
	global_load_b32 v2, v[38:39], off offset:4096 scope:SCOPE_DEV// 00000000A094: EE05007C 00080002 00100026
	s_wait_xcnt 0x0                                            // 00000000A0A0: BFC50000
	s_or_b32 exec_lo, exec_lo, s5                              // 00000000A0A4: 8C7E057E
	s_wait_loadcnt 0x0                                         // 00000000A0A8: BFC00000
	v_readfirstlane_b32 s22, v2                                // 00000000A0AC: 7E2C0502
	s_mov_b32 s11, 2                                           // 00000000A0B0: BE8B0082
	s_cmp_eq_u32 s22, 0x10100                                  // 00000000A0B4: BF06FF16 00010100
	s_cbranch_scc1 837                                         // 00000000A0BC: BFA20345 <__ockl_dm_alloc+0x3ad4>
	v_mov_b32_e32 v2, 1                                        // 00000000A0C0: 7E040281
	s_and_saveexec_b32 s5, s4                                  // 00000000A0C4: BE852004
	s_cbranch_execz 25                                         // 00000000A0C8: BFA50019 <__ockl_dm_alloc+0x2e30>
	global_load_b64 v[24:25], v[38:39], off offset:8192 scope:SCOPE_DEV// 00000000A0CC: EE05407C 00080018 00200026
	s_sendmsg_rtn_b64 s[6:7], sendmsg(MSG_RTN_GET_REALTIME)    // 00000000A0D8: BE864D83
	s_wait_loadcnt 0x0                                         // 00000000A0DC: BFC00000
	s_wait_kmcnt 0x0                                           // 00000000A0E0: BFC70000
	v_sub_nc_u64_e32 v[2:3], s[6:7], v[24:25]                  // 00000000A0E4: 52043006
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A0E8: BF870001
	v_cmp_lt_u64_e32 vcc_lo, 0x752f, v[2:3]                    // 00000000A0EC: 7CB204FF 0000752F
	v_mov_b32_e32 v2, 1                                        // 00000000A0F4: 7E040281
	s_wait_xcnt 0x0                                            // 00000000A0F8: BFC50000
	s_and_saveexec_b32 s10, vcc_lo                             // 00000000A0FC: BE8A206A
	s_cbranch_execz 9                                          // 00000000A100: BFA50009 <__ockl_dm_alloc+0x2e28>
	v_dual_mov_b32 v22, s6 :: v_dual_mov_b32 v23, s7           // 00000000A104: CA100006 16160007
	global_atomic_cmpswap_b64 v[2:3], v[38:39], v[22:25], off offset:8192 th:TH_ATOMIC_RETURN scope:SCOPE_DEV// 00000000A10C: EE10807C 0B180002 00200026
	s_wait_loadcnt 0x0                                         // 00000000A118: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[2:3], v[24:25]                  // 00000000A11C: 7CB43102
	v_cndmask_b32_e64 v2, 1, 2, vcc_lo                         // 00000000A120: D5010002 01A90481
	s_wait_xcnt 0x0                                            // 00000000A128: BFC50000
	s_or_b32 exec_lo, exec_lo, s10                             // 00000000A12C: 8C7E0A7E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A130: BF870099
	s_or_b32 exec_lo, exec_lo, s5                              // 00000000A134: 8C7E057E
	v_readfirstlane_b32 s43, v2                                // 00000000A138: 7E560502
	s_mov_b32 s11, 1                                           // 00000000A13C: BE8B0081
	s_cmp_eq_u32 s43, 1                                        // 00000000A140: BF06812B
	s_cbranch_scc1 803                                         // 00000000A144: BFA20323 <__ockl_dm_alloc+0x3ad4>
	v_mov_b32_e32 v3, 0                                        // 00000000A148: 7E060280
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A14C: BF870001
	v_mov_b32_e32 v2, v3                                       // 00000000A150: 7E040303
	s_and_saveexec_b32 s23, s4                                 // 00000000A154: BE972004
	s_cbranch_execz 350                                        // 00000000A158: BFA5015E <__ockl_dm_alloc+0x33d4>
	s_load_b64 s[6:7], s[8:9], 0x50                            // 00000000A15C: F4002184 F8000050
	v_readfirstlane_b32 s5, v82                                // 00000000A164: 7E0A0552
	v_mov_b64_e32 v[2:3], 0                                    // 00000000A168: 7E043A80
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000A16C: BF870002
	v_cmp_eq_u32_e64 s5, s5, v82                               // 00000000A170: D44A0005 0002A405
	s_and_saveexec_b32 s10, s5                                 // 00000000A178: BE8A2005
	s_cbranch_execz 79                                         // 00000000A17C: BFA5004F <__ockl_dm_alloc+0x2fbc>
	s_wait_kmcnt 0x0                                           // 00000000A180: BFC70000
	global_load_b64 v[24:25], v4, s[6:7] offset:24 scope:SCOPE_SYS// 00000000A184: EE054006 000C0018 00001804
	s_wait_loadcnt 0x0                                         // 00000000A190: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000A194: EE0AC07C 000C0000 00000000
	s_clause 0x1                                               // 00000000A1A0: BF850001
	global_load_b64 v[2:3], v4, s[6:7] offset:40               // 00000000A1A4: EE054006 00000002 00002804
	global_load_b64 v[10:11], v4, s[6:7]                       // 00000000A1B0: EE054006 0000000A 00000004
	s_mov_b32 s11, exec_lo                                     // 00000000A1BC: BE8B007E
	s_wait_loadcnt 0x1                                         // 00000000A1C0: BFC00001
	v_and_b32_e32 v2, v2, v24                                  // 00000000A1C4: 36043102
	v_and_b32_e32 v3, v3, v25                                  // 00000000A1C8: 36063303
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000A1CC: BF8700A1
	v_mul_u64_e32 v[2:3], 24, v[2:3]                           // 00000000A1D0: 54040498
	s_wait_loadcnt 0x0                                         // 00000000A1D4: BFC00000
	v_add_nc_u64_e32 v[2:3], v[10:11], v[2:3]                  // 00000000A1D8: 5004050A
	global_load_b64 v[22:23], v[2:3], off scope:SCOPE_SYS      // 00000000A1DC: EE05407C 000C0016 00000002
	s_wait_xcnt 0x0                                            // 00000000A1E8: BFC50000
	s_wait_loadcnt 0x0                                         // 00000000A1EC: BFC00000
	global_atomic_cmpswap_b64 v[2:3], v4, v[22:25], s[6:7] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000A1F0: EE108006 0B1C0002 00001804
	s_wait_loadcnt 0x0                                         // 00000000A1FC: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000A200: EE0AC07C 000C0000 00000000
	s_wait_xcnt 0x0                                            // 00000000A20C: BFC50000
	v_cmpx_ne_u64_e64 v[2:3], v[24:25]                         // 00000000A210: D4DD007E 00023102
	s_cbranch_execz 38                                         // 00000000A218: BFA50026 <__ockl_dm_alloc+0x2fb4>
	s_mov_b32 s12, 0                                           // 00000000A21C: BE8C0080
	s_sleep 1                                                  // 00000000A220: BF830001
	s_clause 0x1                                               // 00000000A224: BF850001
	global_load_b64 v[10:11], v4, s[6:7] offset:40             // 00000000A228: EE054006 0000000A 00002804
	global_load_b64 v[14:15], v4, s[6:7]                       // 00000000A234: EE054006 0000000E 00000004
	v_mov_b64_e32 v[24:25], v[2:3]                             // 00000000A240: 7E303B02
	s_wait_loadcnt 0x1                                         // 00000000A244: BFC00001
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000A248: BF870111
	v_and_b32_e32 v2, v10, v24                                 // 00000000A24C: 3604310A
	v_and_b32_e32 v5, v11, v25                                 // 00000000A250: 360A330B
	s_wait_loadcnt 0x0                                         // 00000000A254: BFC00000
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A258: BF870092
	v_mad_nc_u64_u32 v[2:3], v2, 24, v[14:15]                  // 00000000A25C: D6FA0002 04393102
	v_mad_u32 v3, v5, 24, v3                                   // 00000000A264: D6350003 040D3105
	global_load_b64 v[22:23], v[2:3], off scope:SCOPE_SYS      // 00000000A26C: EE05407C 000C0016 00000002
	s_wait_xcnt 0x0                                            // 00000000A278: BFC50000
	s_wait_loadcnt 0x0                                         // 00000000A27C: BFC00000
	global_atomic_cmpswap_b64 v[2:3], v4, v[22:25], s[6:7] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000A280: EE108006 0B1C0002 00001804
	s_wait_loadcnt 0x0                                         // 00000000A28C: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000A290: EE0AC07C 000C0000 00000000
	v_cmp_eq_u64_e32 vcc_lo, v[2:3], v[24:25]                  // 00000000A29C: 7CB43102
	s_or_b32 s12, vcc_lo, s12                                  // 00000000A2A0: 8C0C0C6A
	s_wait_xcnt 0x0                                            // 00000000A2A4: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s12                       // 00000000A2A8: 917E0C7E
	s_cbranch_execnz 65500                                     // 00000000A2AC: BFA6FFDC <__ockl_dm_alloc+0x2f20>
	s_or_b32 exec_lo, exec_lo, s12                             // 00000000A2B0: 8C7E0C7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000A2B4: BF870009
	s_or_b32 exec_lo, exec_lo, s11                             // 00000000A2B8: 8C7E0B7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000A2BC: BF870009
	s_or_b32 exec_lo, exec_lo, s10                             // 00000000A2C0: 8C7E0A7E
	s_wait_kmcnt 0x0                                           // 00000000A2C4: BFC70000
	s_clause 0x1                                               // 00000000A2C8: BF850001
	global_load_b64 v[10:11], v4, s[6:7] offset:40             // 00000000A2CC: EE054006 0000000A 00002804
	global_load_b128 v[22:25], v4, s[6:7]                      // 00000000A2D8: EE05C006 00000016 00000004
	v_readfirstlane_b32 s10, v2                                // 00000000A2E4: 7E140502
	v_readfirstlane_b32 s11, v3                                // 00000000A2E8: 7E160503
	s_mov_b32 s12, exec_lo                                     // 00000000A2EC: BE8C007E
	s_wait_loadcnt 0x1                                         // 00000000A2F0: BFC00001
	v_and_b32_e32 v14, s10, v10                                // 00000000A2F4: 361C140A
	v_and_b32_e32 v15, s11, v11                                // 00000000A2F8: 361E160B
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000A2FC: BF8700A1
	v_mul_u64_e32 v[2:3], 24, v[14:15]                         // 00000000A300: 54041C98
	s_wait_loadcnt 0x0                                         // 00000000A304: BFC00000
	v_add_nc_u64_e32 v[2:3], v[22:23], v[2:3]                  // 00000000A308: 50040516
	s_wait_xcnt 0x0                                            // 00000000A30C: BFC50000
	s_and_saveexec_b32 s14, s5                                 // 00000000A310: BE8E2005
	s_cbranch_execz 5                                          // 00000000A314: BFA50005 <__ockl_dm_alloc+0x302c>
	v_dual_mov_b32 v10, s12 :: v_dual_mov_b32 v11, v4          // 00000000A318: CA10000C 0A0A0104
	global_store_b128 v[2:3], v[10:13], off offset:8           // 00000000A320: EE07407C 05000000 00000802
	s_wait_xcnt 0x0                                            // 00000000A32C: BFC50000
	s_or_b32 exec_lo, exec_lo, s14                             // 00000000A330: 8C7E0E7E
	v_lshlrev_b64_e32 v[14:15], 12, v[14:15]                   // 00000000A334: 3E1C1C8C
	s_mov_b32 s14, s13                                         // 00000000A338: BE8E000D
	s_mov_b32 s15, s13                                         // 00000000A33C: BE8F000D
	s_mov_b32 s12, s13                                         // 00000000A340: BE8C000D
	v_mov_b64_e32 v[66:67], s[14:15]                           // 00000000A344: 7E843A0E
	v_mov_b64_e32 v[64:65], s[12:13]                           // 00000000A348: 7E803A0C
	v_lshlrev_b32_e32 v10, 6, v82                              // 00000000A34C: 3014A486
	v_add_nc_u64_e32 v[18:19], v[24:25], v[14:15]              // 00000000A350: 50241D18
	v_dual_mov_b32 v14, v4 :: v_dual_mov_b32 v15, v4           // 00000000A354: CA100104 0E0E0104
	v_mov_b32_e32 v17, v4                                      // 00000000A35C: 7E220304
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000A360: BF870213
	v_readfirstlane_b32 s44, v18                               // 00000000A364: 7E580512
	v_readfirstlane_b32 s45, v19                               // 00000000A368: 7E5A0513
	s_clause 0x3                                               // 00000000A36C: BF850003
	global_store_b128 v10, v[14:17], s[44:45]                  // 00000000A370: EE07402C 07000000 0000000A
	global_store_b128 v10, v[64:67], s[44:45] offset:16        // 00000000A37C: EE07402C 20000000 0000100A
	global_store_b128 v10, v[64:67], s[44:45] offset:32        // 00000000A388: EE07402C 20000000 0000200A
	global_store_b128 v10, v[64:67], s[44:45] offset:48        // 00000000A394: EE07402C 20000000 0000300A
	s_wait_xcnt 0x0                                            // 00000000A3A0: BFC50000
	s_and_saveexec_b32 s12, s5                                 // 00000000A3A4: BE8C2005
	s_cbranch_execz 103                                        // 00000000A3A8: BFA50067 <__ockl_dm_alloc+0x3248>
	s_clause 0x1                                               // 00000000A3AC: BF850001
	global_load_b64 v[66:67], v4, s[6:7] offset:32 scope:SCOPE_SYS// 00000000A3B0: EE054006 000C0042 00002004
	global_load_b64 v[14:15], v4, s[6:7] offset:40             // 00000000A3BC: EE054006 0000000E 00002804
	s_mov_b32 s14, exec_lo                                     // 00000000A3C8: BE8E007E
	v_dual_mov_b32 v64, s10 :: v_dual_mov_b32 v65, s11         // 00000000A3CC: CA10000A 4040000B
	s_wait_loadcnt 0x0                                         // 00000000A3D4: BFC00000
	v_and_b32_e32 v15, s11, v15                                // 00000000A3D8: 361E1E0B
	v_and_b32_e32 v14, s10, v14                                // 00000000A3DC: 361C1C0A
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A3E0: BF870091
	v_mul_u64_e32 v[14:15], 24, v[14:15]                       // 00000000A3E4: 541C1C98
	v_add_nc_u64_e32 v[14:15], v[22:23], v[14:15]              // 00000000A3E8: 501C1D16
	global_store_b64 v[14:15], v[66:67], off                   // 00000000A3EC: EE06C07C 21000000 0000000E
	global_wb scope:SCOPE_SYS                                  // 00000000A3F8: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000A404: BFC10000
	s_wait_xcnt 0x0                                            // 00000000A408: BFC50000
	global_atomic_cmpswap_b64 v[24:25], v4, v[64:67], s[6:7] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000A40C: EE108006 201C0018 00002004
	s_wait_loadcnt 0x0                                         // 00000000A418: BFC00000
	v_cmpx_ne_u64_e64 v[24:25], v[66:67]                       // 00000000A41C: D4DD007E 00028518
	s_cbranch_execz 22                                         // 00000000A424: BFA50016 <__ockl_dm_alloc+0x3180>
	s_mov_b32 s15, 0                                           // 00000000A428: BE8F0080
	v_dual_mov_b32 v22, s10 :: v_dual_mov_b32 v23, s11         // 00000000A42C: CA10000A 1616000B
	s_sleep 1                                                  // 00000000A434: BF830001
	global_store_b64 v[14:15], v[24:25], off                   // 00000000A438: EE06C07C 0C000000 0000000E
	global_wb scope:SCOPE_SYS                                  // 00000000A444: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000A450: BFC10000
	s_wait_xcnt 0x0                                            // 00000000A454: BFC50000
	global_atomic_cmpswap_b64 v[22:23], v4, v[22:25], s[6:7] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000A458: EE108006 0B1C0016 00002004
	s_wait_loadcnt 0x0                                         // 00000000A464: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[22:23], v[24:25]                // 00000000A468: 7CB43116
	v_mov_b64_e32 v[24:25], v[22:23]                           // 00000000A46C: 7E303B16
	s_or_b32 s15, vcc_lo, s15                                  // 00000000A470: 8C0F0F6A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000A474: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s15                       // 00000000A478: 917E0F7E
	s_cbranch_execnz 65515                                     // 00000000A47C: BFA6FFEB <__ockl_dm_alloc+0x312c>
	s_or_b32 exec_lo, exec_lo, s14                             // 00000000A480: 8C7E0E7E
	global_load_b64 v[14:15], v4, s[6:7] offset:16             // 00000000A484: EE054006 0000000E 00001004
	s_mov_b32 s15, exec_lo                                     // 00000000A490: BE8F007E
	s_mov_b32 s14, exec_lo                                     // 00000000A494: BE8E007E
	v_mbcnt_lo_u32_b32 v5, s15, 0                              // 00000000A498: D71F0005 0001000F
	s_wait_xcnt 0x0                                            // 00000000A4A0: BFC50000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A4A4: BF870001
	v_cmpx_eq_u32_e32 0, v5                                    // 00000000A4A8: 7D940A80
	s_cbranch_execz 12                                         // 00000000A4AC: BFA5000C <__ockl_dm_alloc+0x31e0>
	s_bcnt1_i32_b32 s15, s15                                   // 00000000A4B0: BE8F180F
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000A4B4: BF870009
	v_dual_mov_b32 v23, v4 :: v_dual_mov_b32 v22, s15          // 00000000A4B8: CA100104 1716000F
	global_wb scope:SCOPE_SYS                                  // 00000000A4C0: EE0B007C 000C0000 00000000
	s_wait_loadcnt 0x0                                         // 00000000A4CC: BFC00000
	s_wait_storecnt 0x0                                        // 00000000A4D0: BFC10000
	global_atomic_add_u64 v[14:15], v[22:23], off offset:8 scope:SCOPE_SYS// 00000000A4D4: EE10C07C 0B0C0000 0000080E
	s_wait_xcnt 0x0                                            // 00000000A4E0: BFC50000
	s_or_b32 exec_lo, exec_lo, s14                             // 00000000A4E4: 8C7E0E7E
	s_wait_loadcnt 0x0                                         // 00000000A4E8: BFC00000
	global_load_b64 v[22:23], v[14:15], off offset:16          // 00000000A4EC: EE05407C 00000016 0000100E
	s_wait_loadcnt 0x0                                         // 00000000A4F8: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, 0, v[22:23]                       // 00000000A4FC: 7CB42C80
	s_cbranch_vccnz 17                                         // 00000000A500: BFA40011 <__ockl_dm_alloc+0x3248>
	global_load_b32 v14, v[14:15], off offset:24               // 00000000A504: EE05007C 0000000E 0000180E
	s_wait_xcnt 0x0                                            // 00000000A510: BFC50000
	v_mov_b32_e32 v15, v4                                      // 00000000A514: 7E1E0304
	s_wait_loadcnt 0x0                                         // 00000000A518: BFC00000
	v_readfirstlane_b32 s14, v14                               // 00000000A51C: 7E1C050E
	global_wb scope:SCOPE_SYS                                  // 00000000A520: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000A52C: BFC10000
	global_store_b64 v[22:23], v[14:15], off scope:SCOPE_SYS   // 00000000A530: EE06C07C 070C0000 00000016
	s_and_b32 m0, s14, 0xffffff                                // 00000000A53C: 8B7DFF0E 00FFFFFF
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 00000000A544: BFB60001
	s_wait_xcnt 0x0                                            // 00000000A548: BFC50000
	s_or_b32 exec_lo, exec_lo, s12                             // 00000000A54C: 8C7E0C7E
	v_mov_b32_e32 v11, v4                                      // 00000000A550: 7E160304
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A554: BF870001
	v_add_nc_u64_e32 v[10:11], v[18:19], v[10:11]              // 00000000A558: 50141512
	v_mov_b32_e32 v5, 1                                        // 00000000A55C: 7E0A0281
	s_and_saveexec_b32 s12, s5                                 // 00000000A560: BE8C2005
	s_cbranch_execz 8                                          // 00000000A564: BFA50008 <__ockl_dm_alloc+0x3288>
	global_load_b32 v5, v[2:3], off offset:20 scope:SCOPE_SYS  // 00000000A568: EE05007C 000C0005 00001402
	s_wait_loadcnt 0x0                                         // 00000000A574: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000A578: EE0AC07C 000C0000 00000000
	v_and_b32_e32 v5, 1, v5                                    // 00000000A584: 360A0A81
	s_wait_xcnt 0x0                                            // 00000000A588: BFC50000
	s_or_b32 exec_lo, exec_lo, s12                             // 00000000A58C: 8C7E0C7E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A590: BF870001
	v_readfirstlane_b32 s12, v5                                // 00000000A594: 7E180505
	s_cmp_eq_u32 s12, 0                                        // 00000000A598: BF06800C
	s_cbranch_scc1 3                                           // 00000000A59C: BFA20003 <__ockl_dm_alloc+0x32ac>
	s_mov_b32 s12, 0                                           // 00000000A5A0: BE8C0080
	s_sleep 1                                                  // 00000000A5A4: BF830001
	s_branch 1                                                 // 00000000A5A8: BFA00001 <__ockl_dm_alloc+0x32b0>
	s_mov_b32 s12, -1                                          // 00000000A5AC: BE8C00C1
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000A5B0: BF870009
	s_and_not1_b32 vcc_lo, exec_lo, s12                        // 00000000A5B4: 916A0C7E
	s_cbranch_vccnz 65512                                      // 00000000A5B8: BFA4FFE8 <__ockl_dm_alloc+0x325c>
	global_load_b64 v[2:3], v[10:11], off                      // 00000000A5BC: EE05407C 00000002 0000000A
	s_wait_xcnt 0x0                                            // 00000000A5C8: BFC50000
	s_and_saveexec_b32 s12, s5                                 // 00000000A5CC: BE8C2005
	s_cbranch_execz 63                                         // 00000000A5D0: BFA5003F <__ockl_dm_alloc+0x33d0>
	s_clause 0x2                                               // 00000000A5D4: BF850002
	global_load_b64 v[10:11], v4, s[6:7] offset:40             // 00000000A5D8: EE054006 0000000A 00002804
	global_load_b64 v[66:67], v4, s[6:7] offset:24 scope:SCOPE_SYS// 00000000A5E4: EE054006 000C0042 00001804
	global_load_b64 v[14:15], v4, s[6:7]                       // 00000000A5F0: EE054006 0000000E 00000004
	s_wait_loadcnt 0x2                                         // 00000000A5FC: BFC00002
	v_readfirstlane_b32 s14, v10                               // 00000000A600: 7E1C050A
	v_readfirstlane_b32 s15, v11                               // 00000000A604: 7E1E050B
	s_add_nc_u64 s[44:45], s[14:15], 1                         // 00000000A608: A9AC810E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000A60C: BF870499
	s_add_nc_u64 s[10:11], s[44:45], s[10:11]                  // 00000000A610: A98A0A2C
	s_cmp_eq_u64 s[10:11], 0                                   // 00000000A614: BF10800A
	s_cselect_b32 s11, s45, s11                                // 00000000A618: 980B0B2D
	s_cselect_b32 s10, s44, s10                                // 00000000A61C: 980A0A2C
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 00000000A620: BF8704A9
	v_dual_mov_b32 v65, s11 :: v_dual_mov_b32 v64, s10         // 00000000A624: CA10000B 4140000A
	s_and_b64 s[14:15], s[10:11], s[14:15]                     // 00000000A62C: 8B8E0E0A
	s_mul_u64 s[14:15], s[14:15], 24                           // 00000000A630: AA8E980E
	s_wait_loadcnt 0x0                                         // 00000000A634: BFC00000
	v_add_nc_u64_e32 v[10:11], s[14:15], v[14:15]              // 00000000A638: 50141C0E
	global_store_b64 v[10:11], v[66:67], off                   // 00000000A63C: EE06C07C 21000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 00000000A648: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000A654: BFC10000
	s_wait_xcnt 0x0                                            // 00000000A658: BFC50000
	global_atomic_cmpswap_b64 v[24:25], v4, v[64:67], s[6:7] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000A65C: EE108006 201C0018 00001804
	s_wait_loadcnt 0x0                                         // 00000000A668: BFC00000
	v_cmp_ne_u64_e32 vcc_lo, v[24:25], v[66:67]                // 00000000A66C: 7CBA8518
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 00000000A670: 8B7E6A7E
	s_cbranch_execz 22                                         // 00000000A674: BFA50016 <__ockl_dm_alloc+0x33d0>
	s_mov_b32 s5, 0                                            // 00000000A678: BE850080
	v_dual_mov_b32 v22, s10 :: v_dual_mov_b32 v23, s11         // 00000000A67C: CA10000A 1616000B
	s_sleep 1                                                  // 00000000A684: BF830001
	global_store_b64 v[10:11], v[24:25], off                   // 00000000A688: EE06C07C 0C000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 00000000A694: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000A6A0: BFC10000
	s_wait_xcnt 0x0                                            // 00000000A6A4: BFC50000
	global_atomic_cmpswap_b64 v[14:15], v4, v[22:25], s[6:7] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000A6A8: EE108006 0B1C000E 00001804
	s_wait_loadcnt 0x0                                         // 00000000A6B4: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[14:15], v[24:25]                // 00000000A6B8: 7CB4310E
	v_mov_b64_e32 v[24:25], v[14:15]                           // 00000000A6BC: 7E303B0E
	s_or_b32 s5, vcc_lo, s5                                    // 00000000A6C0: 8C05056A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000A6C4: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s5                        // 00000000A6C8: 917E057E
	s_cbranch_execnz 65515                                     // 00000000A6CC: BFA6FFEB <__ockl_dm_alloc+0x337c>
	s_or_b32 exec_lo, exec_lo, s12                             // 00000000A6D0: 8C7E0C7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000A6D4: BF870009
	s_or_b32 exec_lo, exec_lo, s23                             // 00000000A6D8: 8C7E177E
	s_wait_loadcnt 0x0                                         // 00000000A6DC: BFC00000
	v_readfirstlane_b32 s10, v2                                // 00000000A6E0: 7E140502
	v_readfirstlane_b32 s11, v3                                // 00000000A6E4: 7E160503
	s_cmp_eq_u64 s[10:11], 0                                   // 00000000A6E8: BF10800A
	s_cbranch_scc1 439                                         // 00000000A6EC: BFA201B7 <__ockl_dm_alloc+0x3acc>
	s_mov_b32 s6, exec_lo                                      // 00000000A6F0: BE86007E
	s_mov_b32 s5, exec_lo                                      // 00000000A6F4: BE85007E
	v_mbcnt_lo_u32_b32 v5, s6, 0                               // 00000000A6F8: D71F0005 00010006
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A700: BF870001
	v_cmpx_gt_u32_e32 0x300, v5                                // 00000000A704: 7D980AFF 00000300
	s_cbranch_execz 19                                         // 00000000A70C: BFA50013 <__ockl_dm_alloc+0x345c>
	v_dual_mov_b32 v3, v4 :: v_dual_lshlrev_b32 v2, 3, v5      // 00000000A710: CA220104 03020A83
	s_bcnt1_i32_b32 s6, s6                                     // 00000000A718: BE861806
	s_mov_b32 s7, 0                                            // 00000000A71C: BE870080
	s_lshl_b32 s12, s6, 3                                      // 00000000A720: 840C8306
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A724: BF870001
	v_add_nc_u64_e32 v[2:3], s[10:11], v[2:3]                  // 00000000A728: 5004040A
	v_add_nc_u32_e32 v5, s6, v5                                // 00000000A72C: 4A0A0A06
	global_store_b64 v[2:3], v[34:35], off                     // 00000000A730: EE06C07C 11000000 00000002
	s_wait_xcnt 0x0                                            // 00000000A73C: BFC50000
	v_add_nc_u64_e32 v[2:3], s[12:13], v[2:3]                  // 00000000A740: 5004040C
	v_cmp_lt_u32_e32 vcc_lo, 0x2ff, v5                         // 00000000A744: 7C920AFF 000002FF
	s_or_b32 s7, vcc_lo, s7                                    // 00000000A74C: 8C07076A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000A750: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s7                        // 00000000A754: 917E077E
	s_cbranch_execnz 65524                                     // 00000000A758: BFA6FFF4 <__ockl_dm_alloc+0x342c>
	s_or_b32 exec_lo, exec_lo, s5                              // 00000000A75C: 8C7E057E
	v_mov_b32_e32 v2, s22                                      // 00000000A760: 7E040216
	s_and_saveexec_b32 s5, s4                                  // 00000000A764: BE852004
	s_cbranch_execz 3                                          // 00000000A768: BFA50003 <__ockl_dm_alloc+0x3478>
	global_load_b32 v2, v[38:39], off offset:4096 scope:SCOPE_DEV// 00000000A76C: EE05007C 00080002 00100026
	s_wait_xcnt 0x0                                            // 00000000A778: BFC50000
	s_or_b32 exec_lo, exec_lo, s5                              // 00000000A77C: 8C7E057E
	s_wait_loadcnt 0x0                                         // 00000000A780: BFC00000
	v_readfirstlane_b32 s22, v2                                // 00000000A784: 7E2C0502
	s_mov_b32 s6, -1                                           // 00000000A788: BE8600C1
	s_cmp_lg_u32 s22, 0x10100                                  // 00000000A78C: BF07FF16 00010100
	s_cbranch_scc0 39                                          // 00000000A794: BFA10027 <__ockl_dm_alloc+0x3534>
	v_mov_b32_e32 v2, s43                                      // 00000000A798: 7E04022B
	s_and_saveexec_b32 s5, s4                                  // 00000000A79C: BE852004
	s_cbranch_execz 27                                         // 00000000A7A0: BFA5001B <__ockl_dm_alloc+0x3510>
	s_add_co_i32 s6, s22, 0xffffff00                           // 00000000A7A4: 8106FF16 FFFFFF00
	v_dual_mov_b32 v2, s10 :: v_dual_mov_b32 v3, s11           // 00000000A7AC: CA10000A 0202000B
	s_lshr_b32 s6, s6, 8                                       // 00000000A7B4: 85068806
	v_mov_b32_e32 v5, v4                                       // 00000000A7B8: 7E0A0304
	v_mad_nc_u64_u32 v[10:11], s6, 24, v[32:33]                // 00000000A7BC: D6FA000A 04813006
	global_atomic_cmpswap_b64 v[2:3], v[10:11], v[2:5], off offset:10240 th:TH_ATOMIC_RETURN scope:SCOPE_DEV// 00000000A7C4: EE10807C 01180002 0028000A
	s_wait_loadcnt 0x0                                         // 00000000A7D0: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, 0, v[2:3]                         // 00000000A7D4: 7CB40480
	s_wait_xcnt 0x0                                            // 00000000A7D8: BFC50000
	v_mov_b32_e32 v2, s43                                      // 00000000A7DC: 7E04022B
	s_and_saveexec_b32 s6, vcc_lo                              // 00000000A7E0: BE86206A
	s_cbranch_execz 8                                          // 00000000A7E4: BFA50008 <__ockl_dm_alloc+0x3508>
	global_wb scope:SCOPE_DEV                                  // 00000000A7E8: EE0B007C 00080000 00000000
	s_wait_storecnt 0x0                                        // 00000000A7F4: BFC10000
	global_atomic_add_u32 v[38:39], v84, off offset:4096 scope:SCOPE_DEV// 00000000A7F8: EE0D407C 2A080000 00100026
	v_mov_b32_e32 v2, 0                                        // 00000000A804: 7E040280
	s_wait_xcnt 0x0                                            // 00000000A808: BFC50000
	s_or_b32 exec_lo, exec_lo, s6                              // 00000000A80C: 8C7E067E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A810: BF870099
	s_or_b32 exec_lo, exec_lo, s5                              // 00000000A814: 8C7E057E
	v_readfirstlane_b32 s6, v2                                 // 00000000A818: 7E0C0502
	s_cmp_eq_u32 s6, 0                                         // 00000000A81C: BF068006
	s_cbranch_scc1 6                                           // 00000000A820: BFA20006 <__ockl_dm_alloc+0x353c>
	s_mov_b32 s5, 0                                            // 00000000A824: BE850080
	s_mov_b32 s43, s6                                          // 00000000A828: BEAB0006
	s_sleep 2                                                  // 00000000A82C: BF830002
	s_branch 3                                                 // 00000000A830: BFA00003 <__ockl_dm_alloc+0x3540>
	s_mov_b32 s5, -1                                           // 00000000A834: BE8500C1
	s_branch 2                                                 // 00000000A838: BFA00002 <__ockl_dm_alloc+0x3544>
	s_mov_b32 s5, -1                                           // 00000000A83C: BE8500C1
	s_mov_b32 s6, 0                                            // 00000000A840: BE860080
	s_and_b32 vcc_lo, exec_lo, s5                              // 00000000A844: 8B6A057E
	s_cbranch_vccz 65477                                       // 00000000A848: BFA3FFC5 <__ockl_dm_alloc+0x3460>
	s_and_b32 vcc_lo, exec_lo, s6                              // 00000000A84C: 8B6A067E
	s_mov_b32 s5, 0                                            // 00000000A850: BE850080
	s_cbranch_vccz 347                                         // 00000000A854: BFA3015B <__ockl_dm_alloc+0x3ac4>
	s_and_saveexec_b32 s44, s4                                 // 00000000A858: BEAC2004
	s_cbranch_execz 343                                        // 00000000A85C: BFA50157 <__ockl_dm_alloc+0x3abc>
	s_load_b64 s[6:7], s[8:9], 0x50                            // 00000000A860: F4002184 F8000050
	v_readfirstlane_b32 s4, v82                                // 00000000A868: 7E080552
	v_mov_b64_e32 v[2:3], 0                                    // 00000000A86C: 7E043A80
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000A870: BF870002
	v_cmp_eq_u32_e64 s4, s4, v82                               // 00000000A874: D44A0004 0002A404
	s_and_saveexec_b32 s5, s4                                  // 00000000A87C: BE852004
	s_cbranch_execz 79                                         // 00000000A880: BFA5004F <__ockl_dm_alloc+0x36c0>
	s_wait_kmcnt 0x0                                           // 00000000A884: BFC70000
	global_load_b64 v[24:25], v4, s[6:7] offset:24 scope:SCOPE_SYS// 00000000A888: EE054006 000C0018 00001804
	s_wait_loadcnt 0x0                                         // 00000000A894: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000A898: EE0AC07C 000C0000 00000000
	s_clause 0x1                                               // 00000000A8A4: BF850001
	global_load_b64 v[2:3], v4, s[6:7] offset:40               // 00000000A8A8: EE054006 00000002 00002804
	global_load_b64 v[10:11], v4, s[6:7]                       // 00000000A8B4: EE054006 0000000A 00000004
	s_mov_b32 s12, exec_lo                                     // 00000000A8C0: BE8C007E
	s_wait_loadcnt 0x1                                         // 00000000A8C4: BFC00001
	v_and_b32_e32 v2, v2, v24                                  // 00000000A8C8: 36043102
	v_and_b32_e32 v3, v3, v25                                  // 00000000A8CC: 36063303
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000A8D0: BF8700A1
	v_mul_u64_e32 v[2:3], 24, v[2:3]                           // 00000000A8D4: 54040498
	s_wait_loadcnt 0x0                                         // 00000000A8D8: BFC00000
	v_add_nc_u64_e32 v[2:3], v[10:11], v[2:3]                  // 00000000A8DC: 5004050A
	global_load_b64 v[22:23], v[2:3], off scope:SCOPE_SYS      // 00000000A8E0: EE05407C 000C0016 00000002
	s_wait_xcnt 0x0                                            // 00000000A8EC: BFC50000
	s_wait_loadcnt 0x0                                         // 00000000A8F0: BFC00000
	global_atomic_cmpswap_b64 v[2:3], v4, v[22:25], s[6:7] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000A8F4: EE108006 0B1C0002 00001804
	s_wait_loadcnt 0x0                                         // 00000000A900: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000A904: EE0AC07C 000C0000 00000000
	s_wait_xcnt 0x0                                            // 00000000A910: BFC50000
	v_cmpx_ne_u64_e64 v[2:3], v[24:25]                         // 00000000A914: D4DD007E 00023102
	s_cbranch_execz 38                                         // 00000000A91C: BFA50026 <__ockl_dm_alloc+0x36b8>
	s_mov_b32 s14, 0                                           // 00000000A920: BE8E0080
	s_sleep 1                                                  // 00000000A924: BF830001
	s_clause 0x1                                               // 00000000A928: BF850001
	global_load_b64 v[10:11], v4, s[6:7] offset:40             // 00000000A92C: EE054006 0000000A 00002804
	global_load_b64 v[14:15], v4, s[6:7]                       // 00000000A938: EE054006 0000000E 00000004
	v_mov_b64_e32 v[24:25], v[2:3]                             // 00000000A944: 7E303B02
	s_wait_loadcnt 0x1                                         // 00000000A948: BFC00001
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000A94C: BF870111
	v_and_b32_e32 v2, v10, v24                                 // 00000000A950: 3604310A
	v_and_b32_e32 v5, v11, v25                                 // 00000000A954: 360A330B
	s_wait_loadcnt 0x0                                         // 00000000A958: BFC00000
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A95C: BF870092
	v_mad_nc_u64_u32 v[2:3], v2, 24, v[14:15]                  // 00000000A960: D6FA0002 04393102
	v_mad_u32 v3, v5, 24, v3                                   // 00000000A968: D6350003 040D3105
	global_load_b64 v[22:23], v[2:3], off scope:SCOPE_SYS      // 00000000A970: EE05407C 000C0016 00000002
	s_wait_xcnt 0x0                                            // 00000000A97C: BFC50000
	s_wait_loadcnt 0x0                                         // 00000000A980: BFC00000
	global_atomic_cmpswap_b64 v[2:3], v4, v[22:25], s[6:7] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000A984: EE108006 0B1C0002 00001804
	s_wait_loadcnt 0x0                                         // 00000000A990: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000A994: EE0AC07C 000C0000 00000000
	v_cmp_eq_u64_e32 vcc_lo, v[2:3], v[24:25]                  // 00000000A9A0: 7CB43102
	s_or_b32 s14, vcc_lo, s14                                  // 00000000A9A4: 8C0E0E6A
	s_wait_xcnt 0x0                                            // 00000000A9A8: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s14                       // 00000000A9AC: 917E0E7E
	s_cbranch_execnz 65500                                     // 00000000A9B0: BFA6FFDC <__ockl_dm_alloc+0x3624>
	s_or_b32 exec_lo, exec_lo, s14                             // 00000000A9B4: 8C7E0E7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000A9B8: BF870009
	s_or_b32 exec_lo, exec_lo, s12                             // 00000000A9BC: 8C7E0C7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000A9C0: BF870009
	s_or_b32 exec_lo, exec_lo, s5                              // 00000000A9C4: 8C7E057E
	s_wait_kmcnt 0x0                                           // 00000000A9C8: BFC70000
	s_clause 0x1                                               // 00000000A9CC: BF850001
	global_load_b64 v[10:11], v4, s[6:7] offset:40             // 00000000A9D0: EE054006 0000000A 00002804
	global_load_b128 v[22:25], v4, s[6:7]                      // 00000000A9DC: EE05C006 00000016 00000004
	v_readfirstlane_b32 s22, v2                                // 00000000A9E8: 7E2C0502
	v_readfirstlane_b32 s23, v3                                // 00000000A9EC: 7E2E0503
	s_mov_b32 s5, exec_lo                                      // 00000000A9F0: BE85007E
	s_wait_loadcnt 0x1                                         // 00000000A9F4: BFC00001
	v_and_b32_e32 v14, s22, v10                                // 00000000A9F8: 361C1416
	v_and_b32_e32 v15, s23, v11                                // 00000000A9FC: 361E1617
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000AA00: BF8700A1
	v_mul_u64_e32 v[2:3], 24, v[14:15]                         // 00000000AA04: 54041C98
	s_wait_loadcnt 0x0                                         // 00000000AA08: BFC00000
	v_add_nc_u64_e32 v[2:3], v[22:23], v[2:3]                  // 00000000AA0C: 50040516
	s_wait_xcnt 0x0                                            // 00000000AA10: BFC50000
	s_and_saveexec_b32 s12, s4                                 // 00000000AA14: BE8C2004
	s_cbranch_execz 5                                          // 00000000AA18: BFA50005 <__ockl_dm_alloc+0x3730>
	v_dual_mov_b32 v10, s5 :: v_dual_mov_b32 v11, v4           // 00000000AA1C: CA100005 0A0A0104
	global_store_b128 v[2:3], v[10:13], off offset:8           // 00000000AA24: EE07407C 05000000 00000802
	s_wait_xcnt 0x0                                            // 00000000AA30: BFC50000
	s_or_b32 exec_lo, exec_lo, s12                             // 00000000AA34: 8C7E0C7E
	v_lshlrev_b64_e32 v[10:11], 12, v[14:15]                   // 00000000AA38: 3E141C8C
	s_mov_b32 s14, s13                                         // 00000000AA3C: BE8E000D
	s_mov_b32 s15, s13                                         // 00000000AA40: BE8F000D
	s_mov_b32 s12, s13                                         // 00000000AA44: BE8C000D
	v_mov_b64_e32 v[14:15], s[10:11]                           // 00000000AA48: 7E1C3A0A
	v_mov_b64_e32 v[66:67], s[14:15]                           // 00000000AA4C: 7E843A0E
	v_mov_b64_e32 v[64:65], s[12:13]                           // 00000000AA50: 7E803A0C
	v_add_nc_u64_e32 v[10:11], v[24:25], v[10:11]              // 00000000AA54: 50141518
	v_lshlrev_b32_e32 v5, 6, v82                               // 00000000AA58: 300AA486
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000AA5C: BF870192
	v_readfirstlane_b32 s10, v10                               // 00000000AA60: 7E14050A
	v_readfirstlane_b32 s11, v11                               // 00000000AA64: 7E16050B
	s_clause 0x4                                               // 00000000AA68: BF850004
	global_store_b64 v5, v[14:15], s[10:11]                    // 00000000AA6C: EE06C00A 07000000 00000005
	global_store_b128 v5, v[64:67], s[10:11] offset:8          // 00000000AA78: EE07400A 20000000 00000805
	global_store_b128 v5, v[64:67], s[10:11] offset:24         // 00000000AA84: EE07400A 20000000 00001805
	global_store_b128 v5, v[64:67], s[10:11] offset:40         // 00000000AA90: EE07400A 20000000 00002805
	global_store_b64 v5, v[34:35], s[10:11] offset:56          // 00000000AA9C: EE06C00A 11000000 00003805
	s_wait_xcnt 0x0                                            // 00000000AAA8: BFC50000
	s_and_saveexec_b32 s5, s4                                  // 00000000AAAC: BE852004
	s_cbranch_execz 103                                        // 00000000AAB0: BFA50067 <__ockl_dm_alloc+0x3950>
	s_clause 0x1                                               // 00000000AAB4: BF850001
	global_load_b64 v[66:67], v4, s[6:7] offset:32 scope:SCOPE_SYS// 00000000AAB8: EE054006 000C0042 00002004
	global_load_b64 v[10:11], v4, s[6:7] offset:40             // 00000000AAC4: EE054006 0000000A 00002804
	s_mov_b32 s10, exec_lo                                     // 00000000AAD0: BE8A007E
	v_dual_mov_b32 v64, s22 :: v_dual_mov_b32 v65, s23         // 00000000AAD4: CA100016 40400017
	s_wait_loadcnt 0x0                                         // 00000000AADC: BFC00000
	v_and_b32_e32 v11, s23, v11                                // 00000000AAE0: 36161617
	v_and_b32_e32 v10, s22, v10                                // 00000000AAE4: 36141416
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000AAE8: BF870091
	v_mul_u64_e32 v[10:11], 24, v[10:11]                       // 00000000AAEC: 54141498
	v_add_nc_u64_e32 v[10:11], v[22:23], v[10:11]              // 00000000AAF0: 50141516
	global_store_b64 v[10:11], v[66:67], off                   // 00000000AAF4: EE06C07C 21000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 00000000AB00: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000AB0C: BFC10000
	s_wait_xcnt 0x0                                            // 00000000AB10: BFC50000
	global_atomic_cmpswap_b64 v[24:25], v4, v[64:67], s[6:7] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000AB14: EE108006 201C0018 00002004
	s_wait_loadcnt 0x0                                         // 00000000AB20: BFC00000
	v_cmpx_ne_u64_e64 v[24:25], v[66:67]                       // 00000000AB24: D4DD007E 00028518
	s_cbranch_execz 22                                         // 00000000AB2C: BFA50016 <__ockl_dm_alloc+0x3888>
	s_mov_b32 s11, 0                                           // 00000000AB30: BE8B0080
	v_dual_mov_b32 v22, s22 :: v_dual_mov_b32 v23, s23         // 00000000AB34: CA100016 16160017
	s_sleep 1                                                  // 00000000AB3C: BF830001
	global_store_b64 v[10:11], v[24:25], off                   // 00000000AB40: EE06C07C 0C000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 00000000AB4C: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000AB58: BFC10000
	s_wait_xcnt 0x0                                            // 00000000AB5C: BFC50000
	global_atomic_cmpswap_b64 v[14:15], v4, v[22:25], s[6:7] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000AB60: EE108006 0B1C000E 00002004
	s_wait_loadcnt 0x0                                         // 00000000AB6C: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[14:15], v[24:25]                // 00000000AB70: 7CB4310E
	v_mov_b64_e32 v[24:25], v[14:15]                           // 00000000AB74: 7E303B0E
	s_or_b32 s11, vcc_lo, s11                                  // 00000000AB78: 8C0B0B6A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000AB7C: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s11                       // 00000000AB80: 917E0B7E
	s_cbranch_execnz 65515                                     // 00000000AB84: BFA6FFEB <__ockl_dm_alloc+0x3834>
	s_or_b32 exec_lo, exec_lo, s10                             // 00000000AB88: 8C7E0A7E
	global_load_b64 v[10:11], v4, s[6:7] offset:16             // 00000000AB8C: EE054006 0000000A 00001004
	s_mov_b32 s11, exec_lo                                     // 00000000AB98: BE8B007E
	s_mov_b32 s10, exec_lo                                     // 00000000AB9C: BE8A007E
	v_mbcnt_lo_u32_b32 v5, s11, 0                              // 00000000ABA0: D71F0005 0001000B
	s_wait_xcnt 0x0                                            // 00000000ABA8: BFC50000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000ABAC: BF870001
	v_cmpx_eq_u32_e32 0, v5                                    // 00000000ABB0: 7D940A80
	s_cbranch_execz 12                                         // 00000000ABB4: BFA5000C <__ockl_dm_alloc+0x38e8>
	s_bcnt1_i32_b32 s11, s11                                   // 00000000ABB8: BE8B180B
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000ABBC: BF870009
	v_dual_mov_b32 v15, v4 :: v_dual_mov_b32 v14, s11          // 00000000ABC0: CA100104 0F0E000B
	global_wb scope:SCOPE_SYS                                  // 00000000ABC8: EE0B007C 000C0000 00000000
	s_wait_loadcnt 0x0                                         // 00000000ABD4: BFC00000
	s_wait_storecnt 0x0                                        // 00000000ABD8: BFC10000
	global_atomic_add_u64 v[10:11], v[14:15], off offset:8 scope:SCOPE_SYS// 00000000ABDC: EE10C07C 070C0000 0000080A
	s_wait_xcnt 0x0                                            // 00000000ABE8: BFC50000
	s_or_b32 exec_lo, exec_lo, s10                             // 00000000ABEC: 8C7E0A7E
	s_wait_loadcnt 0x0                                         // 00000000ABF0: BFC00000
	global_load_b64 v[14:15], v[10:11], off offset:16          // 00000000ABF4: EE05407C 0000000E 0000100A
	s_wait_loadcnt 0x0                                         // 00000000AC00: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, 0, v[14:15]                       // 00000000AC04: 7CB41C80
	s_cbranch_vccnz 17                                         // 00000000AC08: BFA40011 <__ockl_dm_alloc+0x3950>
	global_load_b32 v10, v[10:11], off offset:24               // 00000000AC0C: EE05007C 0000000A 0000180A
	s_wait_xcnt 0x0                                            // 00000000AC18: BFC50000
	v_mov_b32_e32 v11, v4                                      // 00000000AC1C: 7E160304
	s_wait_loadcnt 0x0                                         // 00000000AC20: BFC00000
	v_readfirstlane_b32 s10, v10                               // 00000000AC24: 7E14050A
	global_wb scope:SCOPE_SYS                                  // 00000000AC28: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000AC34: BFC10000
	global_store_b64 v[14:15], v[10:11], off scope:SCOPE_SYS   // 00000000AC38: EE06C07C 050C0000 0000000E
	s_and_b32 m0, s10, 0xffffff                                // 00000000AC44: 8B7DFF0A 00FFFFFF
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 00000000AC4C: BFB60001
	s_wait_xcnt 0x0                                            // 00000000AC50: BFC50000
	s_or_b32 exec_lo, exec_lo, s5                              // 00000000AC54: 8C7E057E
	v_mov_b32_e32 v5, 1                                        // 00000000AC58: 7E0A0281
	s_and_saveexec_b32 s5, s4                                  // 00000000AC5C: BE852004
	s_cbranch_execz 8                                          // 00000000AC60: BFA50008 <__ockl_dm_alloc+0x3984>
	global_load_b32 v5, v[2:3], off offset:20 scope:SCOPE_SYS  // 00000000AC64: EE05007C 000C0005 00001402
	s_wait_loadcnt 0x0                                         // 00000000AC70: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000AC74: EE0AC07C 000C0000 00000000
	v_and_b32_e32 v5, 1, v5                                    // 00000000AC80: 360A0A81
	s_wait_xcnt 0x0                                            // 00000000AC84: BFC50000
	s_or_b32 exec_lo, exec_lo, s5                              // 00000000AC88: 8C7E057E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000AC8C: BF870001
	v_readfirstlane_b32 s5, v5                                 // 00000000AC90: 7E0A0505
	s_cmp_eq_u32 s5, 0                                         // 00000000AC94: BF068005
	s_cbranch_scc1 3                                           // 00000000AC98: BFA20003 <__ockl_dm_alloc+0x39a8>
	s_mov_b32 s5, 0                                            // 00000000AC9C: BE850080
	s_sleep 1                                                  // 00000000ACA0: BF830001
	s_branch 1                                                 // 00000000ACA4: BFA00001 <__ockl_dm_alloc+0x39ac>
	s_mov_b32 s5, -1                                           // 00000000ACA8: BE8500C1
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000ACAC: BF870009
	s_and_not1_b32 vcc_lo, exec_lo, s5                         // 00000000ACB0: 916A057E
	s_cbranch_vccnz 65512                                      // 00000000ACB4: BFA4FFE8 <__ockl_dm_alloc+0x3958>
	s_and_b32 exec_lo, exec_lo, s4                             // 00000000ACB8: 8B7E047E
	s_cbranch_execz 63                                         // 00000000ACBC: BFA5003F <__ockl_dm_alloc+0x3abc>
	s_clause 0x2                                               // 00000000ACC0: BF850002
	global_load_b64 v[2:3], v4, s[6:7] offset:40               // 00000000ACC4: EE054006 00000002 00002804
	global_load_b64 v[66:67], v4, s[6:7] offset:24 scope:SCOPE_SYS// 00000000ACD0: EE054006 000C0042 00001804
	global_load_b64 v[10:11], v4, s[6:7]                       // 00000000ACDC: EE054006 0000000A 00000004
	s_wait_loadcnt 0x2                                         // 00000000ACE8: BFC00002
	v_readfirstlane_b32 s10, v2                                // 00000000ACEC: 7E140502
	v_readfirstlane_b32 s11, v3                                // 00000000ACF0: 7E160503
	s_add_nc_u64 s[4:5], s[10:11], 1                           // 00000000ACF4: A984810A
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000ACF8: BF870499
	s_add_nc_u64 s[14:15], s[4:5], s[22:23]                    // 00000000ACFC: A98E1604
	s_cmp_eq_u64 s[14:15], 0                                   // 00000000AD00: BF10800E
	s_cselect_b32 s5, s5, s15                                  // 00000000AD04: 98050F05
	s_cselect_b32 s4, s4, s14                                  // 00000000AD08: 98040E04
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 00000000AD0C: BF8704A9
	v_dual_mov_b32 v65, s5 :: v_dual_mov_b32 v64, s4           // 00000000AD10: CA100005 41400004
	s_and_b64 s[10:11], s[4:5], s[10:11]                       // 00000000AD18: 8B8A0A04
	s_mul_u64 s[10:11], s[10:11], 24                           // 00000000AD1C: AA8A980A
	s_wait_loadcnt 0x0                                         // 00000000AD20: BFC00000
	v_add_nc_u64_e32 v[2:3], s[10:11], v[10:11]                // 00000000AD24: 5004140A
	global_store_b64 v[2:3], v[66:67], off                     // 00000000AD28: EE06C07C 21000000 00000002
	global_wb scope:SCOPE_SYS                                  // 00000000AD34: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000AD40: BFC10000
	s_wait_xcnt 0x0                                            // 00000000AD44: BFC50000
	global_atomic_cmpswap_b64 v[24:25], v4, v[64:67], s[6:7] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000AD48: EE108006 201C0018 00001804
	s_wait_loadcnt 0x0                                         // 00000000AD54: BFC00000
	v_cmp_ne_u64_e32 vcc_lo, v[24:25], v[66:67]                // 00000000AD58: 7CBA8518
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 00000000AD5C: 8B7E6A7E
	s_cbranch_execz 22                                         // 00000000AD60: BFA50016 <__ockl_dm_alloc+0x3abc>
	s_mov_b32 s10, 0                                           // 00000000AD64: BE8A0080
	v_dual_mov_b32 v22, s4 :: v_dual_mov_b32 v23, s5           // 00000000AD68: CA100004 16160005
	s_sleep 1                                                  // 00000000AD70: BF830001
	global_store_b64 v[2:3], v[24:25], off                     // 00000000AD74: EE06C07C 0C000000 00000002
	global_wb scope:SCOPE_SYS                                  // 00000000AD80: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000AD8C: BFC10000
	s_wait_xcnt 0x0                                            // 00000000AD90: BFC50000
	global_atomic_cmpswap_b64 v[10:11], v4, v[22:25], s[6:7] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000AD94: EE108006 0B1C000A 00001804
	s_wait_loadcnt 0x0                                         // 00000000ADA0: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[10:11], v[24:25]                // 00000000ADA4: 7CB4310A
	v_mov_b64_e32 v[24:25], v[10:11]                           // 00000000ADA8: 7E303B0A
	s_or_b32 s10, vcc_lo, s10                                  // 00000000ADAC: 8C0A0A6A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000ADB0: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s10                       // 00000000ADB4: 917E0A7E
	s_cbranch_execnz 65515                                     // 00000000ADB8: BFA6FFEB <__ockl_dm_alloc+0x3a68>
	s_or_b32 exec_lo, exec_lo, s44                             // 00000000ADBC: 8C7E2C7E
	s_mov_b32 s5, s43                                          // 00000000ADC0: BE85002B
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000ADC4: BF870009
	s_mov_b32 s43, s5                                          // 00000000ADC8: BEAB0005
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000ADCC: BF870009
	s_mov_b32 s11, s43                                         // 00000000ADD0: BE8B002B
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 00000000ADD4: BF8704A9
	s_cmp_eq_u32 s11, 0                                        // 00000000ADD8: BF06800B
	s_cselect_b32 s10, -1, 0                                   // 00000000ADDC: 980A80C1
	s_and_b32 vcc_lo, exec_lo, s10                             // 00000000ADE0: 8B6A0A7E
	s_cbranch_vccnz 118                                        // 00000000ADE4: BFA40076 <__ockl_dm_alloc+0x3cc0>
	v_mbcnt_lo_u32_b32 v2, exec_lo, 0                          // 00000000ADE8: D71F0002 0001007E
	s_mov_b32 s14, exec_lo                                     // 00000000ADF0: BE8E007E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000ADF4: BF870001
	v_cmpx_eq_u32_e32 0, v2                                    // 00000000ADF8: 7D940480
	s_cbranch_execz 100                                        // 00000000ADFC: BFA50064 <__ockl_dm_alloc+0x3c90>
	global_load_b64 v[2:3], v[38:39], off offset:8192 scope:SCOPE_DEV// 00000000AE00: EE05407C 00080002 00200026
	s_sendmsg_rtn_b64 s[4:5], sendmsg(MSG_RTN_GET_REALTIME)    // 00000000AE0C: BE844D83
	s_wait_loadcnt 0x0                                         // 00000000AE10: BFC00000
	s_wait_kmcnt 0x0                                           // 00000000AE14: BFC70000
	v_sub_nc_u64_e32 v[2:3], s[4:5], v[2:3]                    // 00000000AE18: 52040404
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000AE1C: BF870001
	v_cmp_gt_u64_e32 vcc_lo, 0x7530, v[2:3]                    // 00000000AE20: 7CB804FF 00007530
	s_wait_xcnt 0x0                                            // 00000000AE28: BFC50000
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 00000000AE2C: 8B7E6A7E
	s_cbranch_execz 87                                         // 00000000AE30: BFA50057 <__ockl_dm_alloc+0x3c90>
	v_readfirstlane_b32 s4, v2                                 // 00000000AE34: 7E080502
	s_sendmsg_rtn_b64 s[6:7], sendmsg(MSG_RTN_GET_REALTIME)    // 00000000AE38: BE864D83
	s_sub_co_i32 s12, 0x7530, s4                               // 00000000AE3C: 818C04FF 00007530
	s_wait_kmcnt 0x0                                           // 00000000AE44: BFC70000
	s_add_nc_u64 s[4:5], s[12:13], s[6:7]                      // 00000000AE48: A984060C
	s_wait_kmcnt 0x0                                           // 00000000AE4C: BFC70000
	s_add_nc_u64 s[22:23], s[6:7], 0x659                       // 00000000AE50: A996FF06 00000659
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000AE58: BF870009
	v_cmp_le_u64_e64 s12, s[4:5], s[22:23]                     // 00000000AE5C: D45B000C 00002C04
	s_and_b32 vcc_lo, exec_lo, s12                             // 00000000AE64: 8B6A0C7E
	s_cbranch_vccnz 5                                          // 00000000AE68: BFA40005 <__ockl_dm_alloc+0x3b80>
	s_sleep 0x7f                                               // 00000000AE6C: BF83007F
	s_sendmsg_rtn_b64 s[6:7], sendmsg(MSG_RTN_GET_REALTIME)    // 00000000AE70: BE864D83
	s_branch 65525                                             // 00000000AE74: BFA0FFF5 <__ockl_dm_alloc+0x3b4c>
	s_sleep 63                                                 // 00000000AE78: BF83003F
	s_sendmsg_rtn_b64 s[6:7], sendmsg(MSG_RTN_GET_REALTIME)    // 00000000AE7C: BE864D83
	s_wait_kmcnt 0x0                                           // 00000000AE80: BFC70000
	s_add_nc_u64 s[22:23], s[6:7], 0x326                       // 00000000AE84: A996FF06 00000326
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000AE8C: BF870009
	v_cmp_le_u64_e64 s12, s[4:5], s[22:23]                     // 00000000AE90: D45B000C 00002C04
	s_and_b32 vcc_lo, exec_lo, s12                             // 00000000AE98: 8B6A0C7E
	s_cbranch_vccz 65526                                       // 00000000AE9C: BFA3FFF6 <__ockl_dm_alloc+0x3b78>
	s_add_nc_u64 s[22:23], s[6:7], 0x18c                       // 00000000AEA0: A996FF06 0000018C
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000AEA8: BF870009
	v_cmp_le_u64_e64 s12, s[4:5], s[22:23]                     // 00000000AEAC: D45B000C 00002C04
	s_and_b32 vcc_lo, exec_lo, s12                             // 00000000AEB4: 8B6A0C7E
	s_cbranch_vccnz 13                                         // 00000000AEB8: BFA4000D <__ockl_dm_alloc+0x3bf0>
	s_sleep 31                                                 // 00000000AEBC: BF83001F
	s_sendmsg_rtn_b64 s[6:7], sendmsg(MSG_RTN_GET_REALTIME)    // 00000000AEC0: BE864D83
	s_wait_kmcnt 0x0                                           // 00000000AEC4: BFC70000
	s_add_nc_u64 s[22:23], s[6:7], 0x18c                       // 00000000AEC8: A996FF06 0000018C
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000AED0: BF870009
	v_cmp_gt_u64_e64 s12, s[4:5], s[22:23]                     // 00000000AED4: D45C000C 00002C04
	s_and_b32 vcc_lo, exec_lo, s12                             // 00000000AEDC: 8B6A0C7E
	s_cbranch_vccnz 65526                                      // 00000000AEE0: BFA4FFF6 <__ockl_dm_alloc+0x3bbc>
	s_branch 2                                                 // 00000000AEE4: BFA00002 <__ockl_dm_alloc+0x3bf0>
	s_sleep 15                                                 // 00000000AEE8: BF83000F
	s_sendmsg_rtn_b64 s[6:7], sendmsg(MSG_RTN_GET_REALTIME)    // 00000000AEEC: BE864D83
	s_wait_kmcnt 0x0                                           // 00000000AEF0: BFC70000
	s_add_nc_u64 s[22:23], s[6:7], 0xc0                        // 00000000AEF4: A996FF06 000000C0
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000AEFC: BF870009
	v_cmp_le_u64_e64 s12, s[4:5], s[22:23]                     // 00000000AF00: D45B000C 00002C04
	s_and_b32 vcc_lo, exec_lo, s12                             // 00000000AF08: 8B6A0C7E
	s_cbranch_vccz 65526                                       // 00000000AF0C: BFA3FFF6 <__ockl_dm_alloc+0x3be8>
	s_branch 2                                                 // 00000000AF10: BFA00002 <__ockl_dm_alloc+0x3c1c>
	s_sleep 7                                                  // 00000000AF14: BF830007
	s_sendmsg_rtn_b64 s[6:7], sendmsg(MSG_RTN_GET_REALTIME)    // 00000000AF18: BE864D83
	s_wait_kmcnt 0x0                                           // 00000000AF1C: BFC70000
	s_add_nc_u64 s[22:23], s[6:7], 0x59                        // 00000000AF20: A996FF06 00000059
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000AF28: BF870009
	v_cmp_le_u64_e64 s12, s[4:5], s[22:23]                     // 00000000AF2C: D45B000C 00002C04
	s_and_b32 vcc_lo, exec_lo, s12                             // 00000000AF34: 8B6A0C7E
	s_cbranch_vccz 65526                                       // 00000000AF38: BFA3FFF6 <__ockl_dm_alloc+0x3c14>
	s_branch 2                                                 // 00000000AF3C: BFA00002 <__ockl_dm_alloc+0x3c48>
	s_sleep 3                                                  // 00000000AF40: BF830003
	s_sendmsg_rtn_b64 s[6:7], sendmsg(MSG_RTN_GET_REALTIME)    // 00000000AF44: BE864D83
	s_wait_kmcnt 0x0                                           // 00000000AF48: BFC70000
	s_add_nc_u64 s[22:23], s[6:7], 38                          // 00000000AF4C: A996A606
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000AF50: BF870009
	v_cmp_le_u64_e64 s12, s[4:5], s[22:23]                     // 00000000AF54: D45B000C 00002C04
	s_and_b32 vcc_lo, exec_lo, s12                             // 00000000AF5C: 8B6A0C7E
	s_cbranch_vccz 65527                                       // 00000000AF60: BFA3FFF7 <__ockl_dm_alloc+0x3c40>
	v_cmp_le_u64_e64 s6, s[4:5], s[6:7]                        // 00000000AF64: D45B0006 00000C04
	s_and_b32 vcc_lo, exec_lo, s6                              // 00000000AF6C: 8B6A067E
	s_cbranch_vccnz 7                                          // 00000000AF70: BFA40007 <__ockl_dm_alloc+0x3c90>
	s_sleep 1                                                  // 00000000AF74: BF830001
	s_sendmsg_rtn_b64 s[6:7], sendmsg(MSG_RTN_GET_REALTIME)    // 00000000AF78: BE864D83
	s_wait_kmcnt 0x0                                           // 00000000AF7C: BFC70000
	v_cmp_gt_u64_e64 s6, s[4:5], s[6:7]                        // 00000000AF80: D45C0006 00000C04
	s_and_b32 vcc_lo, exec_lo, s6                              // 00000000AF88: 8B6A067E
	s_cbranch_vccnz 65529                                      // 00000000AF8C: BFA4FFF9 <__ockl_dm_alloc+0x3c74>
	s_or_b32 exec_lo, exec_lo, s14                             // 00000000AF90: 8C7E0E7E
	s_cmp_lg_u32 s11, 2                                        // 00000000AF94: BF07820B
	v_mov_b32_e32 v27, s13                                     // 00000000AF98: 7E36020D
	s_cselect_b32 s4, -1, 0                                    // 00000000AF9C: 980480C1
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000AFA0: BF870009
	v_cndmask_b32_e64 v26, 0, 1, s4                            // 00000000AFA4: D501001A 00110280
	s_branch 4                                                 // 00000000AFAC: BFA00004 <__ockl_dm_alloc+0x3cc0>
	v_mov_b64_e32 v[26:27], 0                                  // 00000000AFB0: 7E343A80
	s_mov_b32 s4, 0                                            // 00000000AFB4: BE840080
	s_branch 1040                                              // 00000000AFB8: BFA00410 <__ockl_dm_alloc+0x4cfc>
	s_mov_b32 s10, -1                                          // 00000000AFBC: BE8A00C1
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000AFC0: BF870009
	s_and_b32 vcc_lo, exec_lo, s10                             // 00000000AFC4: 8B6A0A7E
	s_mov_b32 s4, 0                                            // 00000000AFC8: BE840080
	s_cbranch_vccz 1035                                        // 00000000AFCC: BFA3040B <__ockl_dm_alloc+0x4cfc>
	v_mov_b32_e32 v2, 1                                        // 00000000AFD0: 7E040281
	s_and_saveexec_b32 s6, s3                                  // 00000000AFD4: BE862003
	s_cbranch_execz 25                                         // 00000000AFD8: BFA50019 <__ockl_dm_alloc+0x3d40>
	global_load_b64 v[24:25], v[38:39], off offset:6144 scope:SCOPE_DEV// 00000000AFDC: EE05407C 00080018 00180026
	s_sendmsg_rtn_b64 s[4:5], sendmsg(MSG_RTN_GET_REALTIME)    // 00000000AFE8: BE844D83
	s_wait_loadcnt 0x0                                         // 00000000AFEC: BFC00000
	s_wait_kmcnt 0x0                                           // 00000000AFF0: BFC70000
	v_sub_nc_u64_e32 v[2:3], s[4:5], v[24:25]                  // 00000000AFF4: 52043004
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000AFF8: BF870001
	v_cmp_lt_u64_e32 vcc_lo, 0x4e1f, v[2:3]                    // 00000000AFFC: 7CB204FF 00004E1F
	v_mov_b32_e32 v2, 1                                        // 00000000B004: 7E040281
	s_wait_xcnt 0x0                                            // 00000000B008: BFC50000
	s_and_saveexec_b32 s7, vcc_lo                              // 00000000B00C: BE87206A
	s_cbranch_execz 9                                          // 00000000B010: BFA50009 <__ockl_dm_alloc+0x3d38>
	v_dual_mov_b32 v22, s4 :: v_dual_mov_b32 v23, s5           // 00000000B014: CA100004 16160005
	global_atomic_cmpswap_b64 v[2:3], v[38:39], v[22:25], off offset:6144 th:TH_ATOMIC_RETURN scope:SCOPE_DEV// 00000000B01C: EE10807C 0B180002 00180026
	s_wait_loadcnt 0x0                                         // 00000000B028: BFC00000
	v_cmp_ne_u64_e32 vcc_lo, v[2:3], v[24:25]                  // 00000000B02C: 7CBA3102
	v_cndmask_b32_e64 v2, 0, 1, vcc_lo                         // 00000000B030: D5010002 01A90280
	s_wait_xcnt 0x0                                            // 00000000B038: BFC50000
	s_or_b32 exec_lo, exec_lo, s7                              // 00000000B03C: 8C7E077E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B040: BF870099
	s_or_b32 exec_lo, exec_lo, s6                              // 00000000B044: 8C7E067E
	v_readfirstlane_b32 s12, v2                                // 00000000B048: 7E180502
	s_mov_b32 s4, 0                                            // 00000000B04C: BE840080
	v_mov_b64_e32 v[2:3], s[12:13]                             // 00000000B050: 7E043A0C
	s_cmp_lg_u64 s[12:13], 0                                   // 00000000B054: BF11800C
	s_cbranch_scc1 998                                         // 00000000B058: BFA203E6 <__ockl_dm_alloc+0x4cf4>
	v_mov_b64_e32 v[2:3], 0                                    // 00000000B05C: 7E043A80
	v_mov_b64_e32 v[10:11], 0                                  // 00000000B060: 7E143A80
	s_and_saveexec_b32 s22, s3                                 // 00000000B064: BE962003
	s_cbranch_execz 394                                        // 00000000B068: BFA5018A <__ockl_dm_alloc+0x4394>
	s_clause 0x1                                               // 00000000B06C: BF850001
	global_load_b64 v[10:11], v4, s[16:17] offset:108544 scope:SCOPE_DEV// 00000000B070: EE054010 0008000A 01A80004
	global_load_b64 v[14:15], v4, s[16:17] offset:108552       // 00000000B07C: EE054010 0000000E 01A80804
	s_mov_b32 s4, -1                                           // 00000000B088: BE8400C1
	s_wait_loadcnt 0x0                                         // 00000000B08C: BFC00000
	v_cmp_ge_u64_e32 vcc_lo, v[10:11], v[14:15]                // 00000000B090: 7CBC1D0A
	s_cbranch_vccnz 27                                         // 00000000B094: BFA4001B <__ockl_dm_alloc+0x3e04>
	s_mov_b32 s5, exec_lo                                      // 00000000B098: BE85007E
	s_mov_b32 s4, exec_lo                                      // 00000000B09C: BE84007E
	v_mbcnt_lo_u32_b32 v5, s5, 0                               // 00000000B0A0: D71F0005 00010005
	s_wait_xcnt 0x0                                            // 00000000B0A8: BFC50000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000B0AC: BF870001
	v_cmpx_eq_u32_e32 0, v5                                    // 00000000B0B0: 7D940A80
	s_cbranch_execz 8                                          // 00000000B0B4: BFA50008 <__ockl_dm_alloc+0x3dd8>
	s_bcnt1_i32_b32 s5, s5                                     // 00000000B0B8: BE851805
	v_mov_b32_e32 v11, v4                                      // 00000000B0BC: 7E160304
	s_lshl_b32 s5, s5, 21                                      // 00000000B0C0: 84059505
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000B0C4: BF870009
	v_mov_b32_e32 v10, s5                                      // 00000000B0C8: 7E140205
	global_atomic_add_u64 v[10:11], v4, v[10:11], s[16:17] offset:108544 th:TH_ATOMIC_RETURN scope:SCOPE_DEV// 00000000B0CC: EE10C010 0518000A 01A80004
	s_wait_xcnt 0x0                                            // 00000000B0D8: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 00000000B0DC: 8C7E047E
	s_wait_loadcnt 0x0                                         // 00000000B0E0: BFC00000
	v_readfirstlane_b32 s5, v11                                // 00000000B0E4: 7E0A050B
	v_readfirstlane_b32 s4, v10                                // 00000000B0E8: 7E08050A
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B0EC: BF870091
	v_mad_nc_u64_u32 v[10:11], 0x200000, v5, s[4:5]            // 00000000B0F0: D6FA000A 00120AFF 00200000
	v_cmp_ge_u64_e64 s4, v[10:11], v[14:15]                    // 00000000B0FC: D45E0004 00021D0A
	s_wait_xcnt 0x0                                            // 00000000B104: BFC50000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000B108: BF870001
	s_and_saveexec_b32 s23, s4                                 // 00000000B10C: BE972004
	s_cbranch_execz 350                                        // 00000000B110: BFA5015E <__ockl_dm_alloc+0x438c>
	s_load_b64 s[6:7], s[8:9], 0x50                            // 00000000B114: F4002184 F8000050
	v_readfirstlane_b32 s4, v82                                // 00000000B11C: 7E080552
	v_mov_b64_e32 v[10:11], 0                                  // 00000000B120: 7E143A80
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000B124: BF870002
	v_cmp_eq_u32_e64 s4, s4, v82                               // 00000000B128: D44A0004 0002A404
	s_and_saveexec_b32 s5, s4                                  // 00000000B130: BE852004
	s_cbranch_execz 79                                         // 00000000B134: BFA5004F <__ockl_dm_alloc+0x3f74>
	s_wait_kmcnt 0x0                                           // 00000000B138: BFC70000
	global_load_b64 v[24:25], v4, s[6:7] offset:24 scope:SCOPE_SYS// 00000000B13C: EE054006 000C0018 00001804
	s_wait_loadcnt 0x0                                         // 00000000B148: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000B14C: EE0AC07C 000C0000 00000000
	s_clause 0x1                                               // 00000000B158: BF850001
	global_load_b64 v[10:11], v4, s[6:7] offset:40             // 00000000B15C: EE054006 0000000A 00002804
	global_load_b64 v[14:15], v4, s[6:7]                       // 00000000B168: EE054006 0000000E 00000004
	s_mov_b32 s10, exec_lo                                     // 00000000B174: BE8A007E
	s_wait_loadcnt 0x1                                         // 00000000B178: BFC00001
	v_and_b32_e32 v10, v10, v24                                // 00000000B17C: 3614310A
	v_and_b32_e32 v11, v11, v25                                // 00000000B180: 3616330B
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000B184: BF8700A1
	v_mul_u64_e32 v[10:11], 24, v[10:11]                       // 00000000B188: 54141498
	s_wait_loadcnt 0x0                                         // 00000000B18C: BFC00000
	v_add_nc_u64_e32 v[10:11], v[14:15], v[10:11]              // 00000000B190: 5014150E
	global_load_b64 v[22:23], v[10:11], off scope:SCOPE_SYS    // 00000000B194: EE05407C 000C0016 0000000A
	s_wait_xcnt 0x0                                            // 00000000B1A0: BFC50000
	s_wait_loadcnt 0x0                                         // 00000000B1A4: BFC00000
	global_atomic_cmpswap_b64 v[10:11], v4, v[22:25], s[6:7] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000B1A8: EE108006 0B1C000A 00001804
	s_wait_loadcnt 0x0                                         // 00000000B1B4: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000B1B8: EE0AC07C 000C0000 00000000
	s_wait_xcnt 0x0                                            // 00000000B1C4: BFC50000
	v_cmpx_ne_u64_e64 v[10:11], v[24:25]                       // 00000000B1C8: D4DD007E 0002310A
	s_cbranch_execz 38                                         // 00000000B1D0: BFA50026 <__ockl_dm_alloc+0x3f6c>
	s_mov_b32 s11, 0                                           // 00000000B1D4: BE8B0080
	s_sleep 1                                                  // 00000000B1D8: BF830001
	s_clause 0x1                                               // 00000000B1DC: BF850001
	global_load_b64 v[14:15], v4, s[6:7] offset:40             // 00000000B1E0: EE054006 0000000E 00002804
	global_load_b64 v[18:19], v4, s[6:7]                       // 00000000B1EC: EE054006 00000012 00000004
	v_mov_b64_e32 v[24:25], v[10:11]                           // 00000000B1F8: 7E303B0A
	s_wait_loadcnt 0x1                                         // 00000000B1FC: BFC00001
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000B200: BF8700A1
	v_and_b32_e32 v5, v14, v24                                 // 00000000B204: 360A310E
	s_wait_loadcnt 0x0                                         // 00000000B208: BFC00000
	v_mad_nc_u64_u32 v[10:11], v5, 24, v[18:19]                // 00000000B20C: D6FA000A 04493105
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B214: BF870093
	v_and_b32_e32 v5, v15, v25                                 // 00000000B218: 360A330F
	v_mad_u32 v11, v5, 24, v11                                 // 00000000B21C: D635000B 042D3105
	global_load_b64 v[22:23], v[10:11], off scope:SCOPE_SYS    // 00000000B224: EE05407C 000C0016 0000000A
	s_wait_xcnt 0x0                                            // 00000000B230: BFC50000
	s_wait_loadcnt 0x0                                         // 00000000B234: BFC00000
	global_atomic_cmpswap_b64 v[10:11], v4, v[22:25], s[6:7] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000B238: EE108006 0B1C000A 00001804
	s_wait_loadcnt 0x0                                         // 00000000B244: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000B248: EE0AC07C 000C0000 00000000
	v_cmp_eq_u64_e32 vcc_lo, v[10:11], v[24:25]                // 00000000B254: 7CB4310A
	s_or_b32 s11, vcc_lo, s11                                  // 00000000B258: 8C0B0B6A
	s_wait_xcnt 0x0                                            // 00000000B25C: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s11                       // 00000000B260: 917E0B7E
	s_cbranch_execnz 65500                                     // 00000000B264: BFA6FFDC <__ockl_dm_alloc+0x3ed8>
	s_or_b32 exec_lo, exec_lo, s11                             // 00000000B268: 8C7E0B7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000B26C: BF870009
	s_or_b32 exec_lo, exec_lo, s10                             // 00000000B270: 8C7E0A7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000B274: BF870009
	s_or_b32 exec_lo, exec_lo, s5                              // 00000000B278: 8C7E057E
	s_wait_kmcnt 0x0                                           // 00000000B27C: BFC70000
	s_clause 0x1                                               // 00000000B280: BF850001
	global_load_b64 v[14:15], v4, s[6:7] offset:40             // 00000000B284: EE054006 0000000E 00002804
	global_load_b128 v[22:25], v4, s[6:7]                      // 00000000B290: EE05C006 00000016 00000004
	v_readfirstlane_b32 s10, v10                               // 00000000B29C: 7E14050A
	v_readfirstlane_b32 s11, v11                               // 00000000B2A0: 7E16050B
	s_mov_b32 s5, exec_lo                                      // 00000000B2A4: BE85007E
	s_wait_loadcnt 0x1                                         // 00000000B2A8: BFC00001
	v_and_b32_e32 v18, s10, v14                                // 00000000B2AC: 36241C0A
	v_and_b32_e32 v19, s11, v15                                // 00000000B2B0: 36261E0B
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000B2B4: BF8700A1
	v_mul_u64_e32 v[10:11], 24, v[18:19]                       // 00000000B2B8: 54142498
	s_wait_loadcnt 0x0                                         // 00000000B2BC: BFC00000
	v_add_nc_u64_e32 v[14:15], v[22:23], v[10:11]              // 00000000B2C0: 501C1516
	s_wait_xcnt 0x0                                            // 00000000B2C4: BFC50000
	s_and_saveexec_b32 s12, s4                                 // 00000000B2C8: BE8C2004
	s_cbranch_execz 5                                          // 00000000B2CC: BFA50005 <__ockl_dm_alloc+0x3fe4>
	v_dual_mov_b32 v10, s5 :: v_dual_mov_b32 v11, v4           // 00000000B2D0: CA100005 0A0A0104
	global_store_b128 v[14:15], v[10:13], off offset:8         // 00000000B2D8: EE07407C 05000000 0000080E
	s_wait_xcnt 0x0                                            // 00000000B2E4: BFC50000
	s_or_b32 exec_lo, exec_lo, s12                             // 00000000B2E8: 8C7E0C7E
	v_lshlrev_b64_e32 v[18:19], 12, v[18:19]                   // 00000000B2EC: 3E24248C
	s_mov_b32 s14, s13                                         // 00000000B2F0: BE8E000D
	s_mov_b32 s15, s13                                         // 00000000B2F4: BE8F000D
	s_mov_b32 s12, s13                                         // 00000000B2F8: BE8C000D
	v_mov_b64_e32 v[66:67], s[14:15]                           // 00000000B2FC: 7E843A0E
	v_mov_b64_e32 v[64:65], s[12:13]                           // 00000000B300: 7E803A0C
	v_lshlrev_b32_e32 v10, 6, v82                              // 00000000B304: 3014A486
	v_add_nc_u64_e32 v[28:29], v[24:25], v[18:19]              // 00000000B308: 50382518
	v_dual_mov_b32 v18, v4 :: v_dual_mov_b32 v19, v4           // 00000000B30C: CA100104 12120104
	v_mov_b32_e32 v21, v4                                      // 00000000B314: 7E2A0304
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000B318: BF870213
	v_readfirstlane_b32 s44, v28                               // 00000000B31C: 7E58051C
	v_readfirstlane_b32 s45, v29                               // 00000000B320: 7E5A051D
	s_clause 0x3                                               // 00000000B324: BF850003
	global_store_b128 v10, v[18:21], s[44:45]                  // 00000000B328: EE07402C 09000000 0000000A
	global_store_b128 v10, v[64:67], s[44:45] offset:16        // 00000000B334: EE07402C 20000000 0000100A
	global_store_b128 v10, v[64:67], s[44:45] offset:32        // 00000000B340: EE07402C 20000000 0000200A
	global_store_b128 v10, v[64:67], s[44:45] offset:48        // 00000000B34C: EE07402C 20000000 0000300A
	s_wait_xcnt 0x0                                            // 00000000B358: BFC50000
	s_and_saveexec_b32 s5, s4                                  // 00000000B35C: BE852004
	s_cbranch_execz 103                                        // 00000000B360: BFA50067 <__ockl_dm_alloc+0x4200>
	s_clause 0x1                                               // 00000000B364: BF850001
	global_load_b64 v[66:67], v4, s[6:7] offset:32 scope:SCOPE_SYS// 00000000B368: EE054006 000C0042 00002004
	global_load_b64 v[18:19], v4, s[6:7] offset:40             // 00000000B374: EE054006 00000012 00002804
	s_mov_b32 s12, exec_lo                                     // 00000000B380: BE8C007E
	v_dual_mov_b32 v64, s10 :: v_dual_mov_b32 v65, s11         // 00000000B384: CA10000A 4040000B
	s_wait_loadcnt 0x0                                         // 00000000B38C: BFC00000
	v_and_b32_e32 v19, s11, v19                                // 00000000B390: 3626260B
	v_and_b32_e32 v18, s10, v18                                // 00000000B394: 3624240A
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B398: BF870091
	v_mul_u64_e32 v[18:19], 24, v[18:19]                       // 00000000B39C: 54242498
	v_add_nc_u64_e32 v[18:19], v[22:23], v[18:19]              // 00000000B3A0: 50242516
	global_store_b64 v[18:19], v[66:67], off                   // 00000000B3A4: EE06C07C 21000000 00000012
	global_wb scope:SCOPE_SYS                                  // 00000000B3B0: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000B3BC: BFC10000
	s_wait_xcnt 0x0                                            // 00000000B3C0: BFC50000
	global_atomic_cmpswap_b64 v[24:25], v4, v[64:67], s[6:7] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000B3C4: EE108006 201C0018 00002004
	s_wait_loadcnt 0x0                                         // 00000000B3D0: BFC00000
	v_cmpx_ne_u64_e64 v[24:25], v[66:67]                       // 00000000B3D4: D4DD007E 00028518
	s_cbranch_execz 22                                         // 00000000B3DC: BFA50016 <__ockl_dm_alloc+0x4138>
	s_mov_b32 s14, 0                                           // 00000000B3E0: BE8E0080
	v_dual_mov_b32 v22, s10 :: v_dual_mov_b32 v23, s11         // 00000000B3E4: CA10000A 1616000B
	s_sleep 1                                                  // 00000000B3EC: BF830001
	global_store_b64 v[18:19], v[24:25], off                   // 00000000B3F0: EE06C07C 0C000000 00000012
	global_wb scope:SCOPE_SYS                                  // 00000000B3FC: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000B408: BFC10000
	s_wait_xcnt 0x0                                            // 00000000B40C: BFC50000
	global_atomic_cmpswap_b64 v[22:23], v4, v[22:25], s[6:7] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000B410: EE108006 0B1C0016 00002004
	s_wait_loadcnt 0x0                                         // 00000000B41C: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[22:23], v[24:25]                // 00000000B420: 7CB43116
	v_mov_b64_e32 v[24:25], v[22:23]                           // 00000000B424: 7E303B16
	s_or_b32 s14, vcc_lo, s14                                  // 00000000B428: 8C0E0E6A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000B42C: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s14                       // 00000000B430: 917E0E7E
	s_cbranch_execnz 65515                                     // 00000000B434: BFA6FFEB <__ockl_dm_alloc+0x40e4>
	s_or_b32 exec_lo, exec_lo, s12                             // 00000000B438: 8C7E0C7E
	global_load_b64 v[18:19], v4, s[6:7] offset:16             // 00000000B43C: EE054006 00000012 00001004
	s_mov_b32 s14, exec_lo                                     // 00000000B448: BE8E007E
	s_mov_b32 s12, exec_lo                                     // 00000000B44C: BE8C007E
	v_mbcnt_lo_u32_b32 v5, s14, 0                              // 00000000B450: D71F0005 0001000E
	s_wait_xcnt 0x0                                            // 00000000B458: BFC50000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000B45C: BF870001
	v_cmpx_eq_u32_e32 0, v5                                    // 00000000B460: 7D940A80
	s_cbranch_execz 12                                         // 00000000B464: BFA5000C <__ockl_dm_alloc+0x4198>
	s_bcnt1_i32_b32 s14, s14                                   // 00000000B468: BE8E180E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000B46C: BF870009
	v_dual_mov_b32 v23, v4 :: v_dual_mov_b32 v22, s14          // 00000000B470: CA100104 1716000E
	global_wb scope:SCOPE_SYS                                  // 00000000B478: EE0B007C 000C0000 00000000
	s_wait_loadcnt 0x0                                         // 00000000B484: BFC00000
	s_wait_storecnt 0x0                                        // 00000000B488: BFC10000
	global_atomic_add_u64 v[18:19], v[22:23], off offset:8 scope:SCOPE_SYS// 00000000B48C: EE10C07C 0B0C0000 00000812
	s_wait_xcnt 0x0                                            // 00000000B498: BFC50000
	s_or_b32 exec_lo, exec_lo, s12                             // 00000000B49C: 8C7E0C7E
	s_wait_loadcnt 0x0                                         // 00000000B4A0: BFC00000
	global_load_b64 v[22:23], v[18:19], off offset:16          // 00000000B4A4: EE05407C 00000016 00001012
	s_wait_loadcnt 0x0                                         // 00000000B4B0: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, 0, v[22:23]                       // 00000000B4B4: 7CB42C80
	s_cbranch_vccnz 17                                         // 00000000B4B8: BFA40011 <__ockl_dm_alloc+0x4200>
	global_load_b32 v18, v[18:19], off offset:24               // 00000000B4BC: EE05007C 00000012 00001812
	s_wait_xcnt 0x0                                            // 00000000B4C8: BFC50000
	v_mov_b32_e32 v19, v4                                      // 00000000B4CC: 7E260304
	s_wait_loadcnt 0x0                                         // 00000000B4D0: BFC00000
	v_readfirstlane_b32 s12, v18                               // 00000000B4D4: 7E180512
	global_wb scope:SCOPE_SYS                                  // 00000000B4D8: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000B4E4: BFC10000
	global_store_b64 v[22:23], v[18:19], off scope:SCOPE_SYS   // 00000000B4E8: EE06C07C 090C0000 00000016
	s_and_b32 m0, s12, 0xffffff                                // 00000000B4F4: 8B7DFF0C 00FFFFFF
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 00000000B4FC: BFB60001
	s_wait_xcnt 0x0                                            // 00000000B500: BFC50000
	s_or_b32 exec_lo, exec_lo, s5                              // 00000000B504: 8C7E057E
	v_mov_b32_e32 v11, v4                                      // 00000000B508: 7E160304
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000B50C: BF870001
	v_add_nc_u64_e32 v[10:11], v[28:29], v[10:11]              // 00000000B510: 5014151C
	v_mov_b32_e32 v5, 1                                        // 00000000B514: 7E0A0281
	s_and_saveexec_b32 s5, s4                                  // 00000000B518: BE852004
	s_cbranch_execz 8                                          // 00000000B51C: BFA50008 <__ockl_dm_alloc+0x4240>
	global_load_b32 v5, v[14:15], off offset:20 scope:SCOPE_SYS// 00000000B520: EE05007C 000C0005 0000140E
	s_wait_loadcnt 0x0                                         // 00000000B52C: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000B530: EE0AC07C 000C0000 00000000
	v_and_b32_e32 v5, 1, v5                                    // 00000000B53C: 360A0A81
	s_wait_xcnt 0x0                                            // 00000000B540: BFC50000
	s_or_b32 exec_lo, exec_lo, s5                              // 00000000B544: 8C7E057E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000B548: BF870001
	v_readfirstlane_b32 s5, v5                                 // 00000000B54C: 7E0A0505
	s_cmp_eq_u32 s5, 0                                         // 00000000B550: BF068005
	s_cbranch_scc1 3                                           // 00000000B554: BFA20003 <__ockl_dm_alloc+0x4264>
	s_mov_b32 s5, 0                                            // 00000000B558: BE850080
	s_sleep 1                                                  // 00000000B55C: BF830001
	s_branch 1                                                 // 00000000B560: BFA00001 <__ockl_dm_alloc+0x4268>
	s_mov_b32 s5, -1                                           // 00000000B564: BE8500C1
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000B568: BF870009
	s_and_not1_b32 vcc_lo, exec_lo, s5                         // 00000000B56C: 916A057E
	s_cbranch_vccnz 65512                                      // 00000000B570: BFA4FFE8 <__ockl_dm_alloc+0x4214>
	global_load_b64 v[10:11], v[10:11], off                    // 00000000B574: EE05407C 0000000A 0000000A
	s_wait_xcnt 0x0                                            // 00000000B580: BFC50000
	s_and_saveexec_b32 s12, s4                                 // 00000000B584: BE8C2004
	s_cbranch_execz 63                                         // 00000000B588: BFA5003F <__ockl_dm_alloc+0x4388>
	s_clause 0x2                                               // 00000000B58C: BF850002
	global_load_b64 v[14:15], v4, s[6:7] offset:40             // 00000000B590: EE054006 0000000E 00002804
	global_load_b64 v[66:67], v4, s[6:7] offset:24 scope:SCOPE_SYS// 00000000B59C: EE054006 000C0042 00001804
	global_load_b64 v[18:19], v4, s[6:7]                       // 00000000B5A8: EE054006 00000012 00000004
	s_wait_loadcnt 0x2                                         // 00000000B5B4: BFC00002
	v_readfirstlane_b32 s14, v14                               // 00000000B5B8: 7E1C050E
	v_readfirstlane_b32 s15, v15                               // 00000000B5BC: 7E1E050F
	s_add_nc_u64 s[4:5], s[14:15], 1                           // 00000000B5C0: A984810E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000B5C4: BF870499
	s_add_nc_u64 s[10:11], s[4:5], s[10:11]                    // 00000000B5C8: A98A0A04
	s_cmp_eq_u64 s[10:11], 0                                   // 00000000B5CC: BF10800A
	s_cselect_b32 s5, s5, s11                                  // 00000000B5D0: 98050B05
	s_cselect_b32 s4, s4, s10                                  // 00000000B5D4: 98040A04
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 00000000B5D8: BF8704A9
	v_dual_mov_b32 v65, s5 :: v_dual_mov_b32 v64, s4           // 00000000B5DC: CA100005 41400004
	s_and_b64 s[10:11], s[4:5], s[14:15]                       // 00000000B5E4: 8B8A0E04
	s_mul_u64 s[10:11], s[10:11], 24                           // 00000000B5E8: AA8A980A
	s_wait_loadcnt 0x0                                         // 00000000B5EC: BFC00000
	v_add_nc_u64_e32 v[14:15], s[10:11], v[18:19]              // 00000000B5F0: 501C240A
	global_store_b64 v[14:15], v[66:67], off                   // 00000000B5F4: EE06C07C 21000000 0000000E
	global_wb scope:SCOPE_SYS                                  // 00000000B600: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000B60C: BFC10000
	s_wait_xcnt 0x0                                            // 00000000B610: BFC50000
	global_atomic_cmpswap_b64 v[24:25], v4, v[64:67], s[6:7] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000B614: EE108006 201C0018 00001804
	s_wait_loadcnt 0x0                                         // 00000000B620: BFC00000
	v_cmp_ne_u64_e32 vcc_lo, v[24:25], v[66:67]                // 00000000B624: 7CBA8518
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 00000000B628: 8B7E6A7E
	s_cbranch_execz 22                                         // 00000000B62C: BFA50016 <__ockl_dm_alloc+0x4388>
	s_mov_b32 s10, 0                                           // 00000000B630: BE8A0080
	v_dual_mov_b32 v22, s4 :: v_dual_mov_b32 v23, s5           // 00000000B634: CA100004 16160005
	s_sleep 1                                                  // 00000000B63C: BF830001
	global_store_b64 v[14:15], v[24:25], off                   // 00000000B640: EE06C07C 0C000000 0000000E
	global_wb scope:SCOPE_SYS                                  // 00000000B64C: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000B658: BFC10000
	s_wait_xcnt 0x0                                            // 00000000B65C: BFC50000
	global_atomic_cmpswap_b64 v[18:19], v4, v[22:25], s[6:7] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000B660: EE108006 0B1C0012 00001804
	s_wait_loadcnt 0x0                                         // 00000000B66C: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[18:19], v[24:25]                // 00000000B670: 7CB43112
	v_mov_b64_e32 v[24:25], v[18:19]                           // 00000000B674: 7E303B12
	s_or_b32 s10, vcc_lo, s10                                  // 00000000B678: 8C0A0A6A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000B67C: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s10                       // 00000000B680: 917E0A7E
	s_cbranch_execnz 65515                                     // 00000000B684: BFA6FFEB <__ockl_dm_alloc+0x4334>
	s_or_b32 exec_lo, exec_lo, s12                             // 00000000B688: 8C7E0C7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000B68C: BF870009
	s_or_b32 exec_lo, exec_lo, s23                             // 00000000B690: 8C7E177E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000B694: BF8700A9
	s_or_b32 exec_lo, exec_lo, s22                             // 00000000B698: 8C7E167E
	s_wait_loadcnt 0x0                                         // 00000000B69C: BFC00000
	v_readfirstlane_b32 s6, v10                                // 00000000B6A0: 7E0C050A
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000B6A4: BF870002
	v_readfirstlane_b32 s7, v11                                // 00000000B6A8: 7E0E050B
	s_cmp_eq_u64 s[6:7], 0                                     // 00000000B6AC: BF108006
	s_cbranch_scc1 591                                         // 00000000B6B0: BFA2024F <__ockl_dm_alloc+0x4cf0>
	global_load_b32 v5, v[48:49], off                          // 00000000B6B4: EE05007C 00000005 00000030
	v_mbcnt_lo_u32_b32 v11, exec_lo, 0                         // 00000000B6C0: D71F000B 0001007E
	s_bcnt1_i32_b32 s4, exec_lo                                // 00000000B6C8: BE84187E
	s_wait_loadcnt 0x0                                         // 00000000B6CC: BFC00000
	v_add_nc_u32_e32 v2, 31, v5                                // 00000000B6D0: 4A040A9F
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(SALU_CYCLE_1)// 00000000B6D4: BF8704B1
	v_lshrrev_b32_e32 v10, 5, v2                               // 00000000B6D8: 32140485
	s_wait_xcnt 0x0                                            // 00000000B6DC: BFC50000
	s_and_saveexec_b32 s5, s1                                  // 00000000B6E0: BE852001
	s_xor_b32 s5, exec_lo, s5                                  // 00000000B6E4: 8D05057E
	s_cbranch_execz 61                                         // 00000000B6E8: BFA5003D <__ockl_dm_alloc+0x44e0>
	global_load_b32 v14, v[48:49], off offset:20               // 00000000B6EC: EE05007C 0000000E 00001430
	s_mov_b32 s10, exec_lo                                     // 00000000B6F8: BE8A007E
	s_wait_xcnt 0x0                                            // 00000000B6FC: BFC50000
	v_cmpx_lt_u32_e64 v11, v10                                 // 00000000B700: D4C9007E 0002150B
	s_cbranch_execz 19                                         // 00000000B708: BFA50013 <__ockl_dm_alloc+0x4458>
	v_dual_mov_b32 v3, v4 :: v_dual_lshlrev_b32 v2, 2, v11     // 00000000B70C: CA220104 03021682
	v_mov_b32_e32 v15, v11                                     // 00000000B714: 7E1E030B
	s_lshl_b32 s12, s4, 2                                      // 00000000B718: 840C8204
	s_mov_b32 s11, 0                                           // 00000000B71C: BE8B0080
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B720: BF870092
	v_add_nc_u64_e32 v[2:3], s[6:7], v[2:3]                    // 00000000B724: 50040406
	v_add_nc_u64_e32 v[2:3], 16, v[2:3]                        // 00000000B728: 50040490
	v_add_nc_u32_e32 v15, s4, v15                              // 00000000B72C: 4A1E1E04
	global_store_b32 v[2:3], v4, off                           // 00000000B730: EE06807C 02000000 00000002
	s_wait_xcnt 0x0                                            // 00000000B73C: BFC50000
	v_add_nc_u64_e32 v[2:3], s[12:13], v[2:3]                  // 00000000B740: 5004040C
	v_cmp_ge_u32_e32 vcc_lo, v15, v10                          // 00000000B744: 7C9C150F
	s_or_b32 s11, vcc_lo, s11                                  // 00000000B748: 8C0B0B6A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000B74C: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s11                       // 00000000B750: 917E0B7E
	s_cbranch_execnz 65525                                     // 00000000B754: BFA6FFF5 <__ockl_dm_alloc+0x442c>
	s_or_b32 exec_lo, exec_lo, s10                             // 00000000B758: 8C7E0A7E
	global_load_b32 v2, v[48:49], off offset:16                // 00000000B75C: EE05007C 00000002 00001030
	s_mov_b32 s10, exec_lo                                     // 00000000B768: BE8A007E
	s_wait_loadcnt 0x0                                         // 00000000B76C: BFC00000
	v_mad_u32 v2, v14, v11, v2                                 // 00000000B770: D6350002 040A170E
	s_wait_xcnt 0x0                                            // 00000000B778: BFC50000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000B77C: BF870001
	v_cmpx_lt_u32_e64 v2, v5                                   // 00000000B780: D4C9007E 00020B02
	s_cbranch_execz 20                                         // 00000000B788: BFA50014 <__ockl_dm_alloc+0x44dc>
	v_mul_lo_u32 v3, v14, s4                                   // 00000000B78C: D72C0003 0000090E
	s_mov_b32 s11, 0                                           // 00000000B794: BE8B0080
	v_lshlrev_b32_e64 v14, v2, 1                               // 00000000B798: D518000E 00010302
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B7A0: BF870092
	v_dual_lshrrev_b32 v15, 3, v2 :: v_dual_add_nc_u32 v2, v2, v3// 00000000B7A4: CF550083 00020102 0200030F
	v_and_b32_e32 v15, 0x1ffffffc, v15                         // 00000000B7B0: 361E1EFF 1FFFFFFC
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000B7B8: BF870002
	v_cmp_ge_u32_e32 vcc_lo, v2, v5                            // 00000000B7BC: 7C9C0B02
	global_store_b32 v15, v14, s[6:7] offset:16                // 00000000B7C0: EE068006 07000000 0000100F
	s_or_b32 s11, vcc_lo, s11                                  // 00000000B7CC: 8C0B0B6A
	s_wait_xcnt 0x0                                            // 00000000B7D0: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s11                       // 00000000B7D4: 917E0B7E
	s_cbranch_execnz 65519                                     // 00000000B7D8: BFA6FFEF <__ockl_dm_alloc+0x4498>
	s_or_b32 exec_lo, exec_lo, s10                             // 00000000B7DC: 8C7E0A7E
	s_and_not1_saveexec_b32 s5, s5                             // 00000000B7E0: BE853005
	s_cbranch_execz 28                                         // 00000000B7E4: BFA5001C <__ockl_dm_alloc+0x4558>
	s_mov_b32 s10, exec_lo                                     // 00000000B7E8: BE8A007E
	v_cmpx_lt_u32_e64 v11, v10                                 // 00000000B7EC: D4C9007E 0002150B
	s_cbranch_execz 23                                         // 00000000B7F4: BFA50017 <__ockl_dm_alloc+0x4554>
	global_load_b32 v14, v[48:49], off offset:24               // 00000000B7F8: EE05007C 0000000E 00001830
	v_dual_mov_b32 v3, v4 :: v_dual_lshlrev_b32 v2, 2, v11     // 00000000B804: CA220104 03021682
	v_mov_b32_e32 v15, v11                                     // 00000000B80C: 7E1E030B
	s_lshl_b32 s12, s4, 2                                      // 00000000B810: 840C8204
	s_mov_b32 s11, 0                                           // 00000000B814: BE8B0080
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000B818: BF870092
	v_add_nc_u64_e32 v[2:3], s[6:7], v[2:3]                    // 00000000B81C: 50040406
	v_add_nc_u64_e32 v[2:3], 16, v[2:3]                        // 00000000B820: 50040490
	v_add_nc_u32_e32 v15, s4, v15                              // 00000000B824: 4A1E1E04
	s_wait_loadcnt 0x0                                         // 00000000B828: BFC00000
	global_store_b32 v[2:3], v14, off                          // 00000000B82C: EE06807C 07000000 00000002
	s_wait_xcnt 0x0                                            // 00000000B838: BFC50000
	v_add_nc_u64_e32 v[2:3], s[12:13], v[2:3]                  // 00000000B83C: 5004040C
	v_cmp_ge_u32_e32 vcc_lo, v15, v10                          // 00000000B840: 7C9C150F
	s_or_b32 s11, vcc_lo, s11                                  // 00000000B844: 8C0B0B6A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000B848: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s11                       // 00000000B84C: 917E0B7E
	s_cbranch_execnz 65524                                     // 00000000B850: BFA6FFF4 <__ockl_dm_alloc+0x4524>
	s_or_b32 exec_lo, exec_lo, s10                             // 00000000B854: 8C7E0A7E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000B858: BF870499
	s_or_b32 exec_lo, exec_lo, s5                              // 00000000B85C: 8C7E057E
	s_mov_b32 s4, exec_lo                                      // 00000000B860: BE84007E
	v_cmpx_eq_u32_e32 0, v11                                   // 00000000B864: 7D941680
	s_cbranch_execz 17                                         // 00000000B868: BFA50011 <__ockl_dm_alloc+0x45b0>
	s_and_saveexec_b32 s5, s0                                  // 00000000B86C: BE852000
	s_cbranch_execz 10                                         // 00000000B870: BFA5000A <__ockl_dm_alloc+0x459c>
	v_add_nc_u32_e32 v2, -1, v10                               // 00000000B874: 4A0414C1
	global_load_b32 v3, v2, s[6:7] offset:16 scale_offset      // 00000000B878: EE050006 00010003 00001002
	s_wait_loadcnt 0x0                                         // 00000000B884: BFC00000
	v_lshl_or_b32 v3, -1, v5, v3                               // 00000000B888: D6560003 040E0AC1
	global_store_b32 v2, v3, s[6:7] offset:16 scale_offset     // 00000000B890: EE068006 01810000 00001002
	s_wait_xcnt 0x0                                            // 00000000B89C: BFC50000
	s_or_b32 exec_lo, exec_lo, s5                              // 00000000B8A0: 8C7E057E
	global_store_b128 v4, v[6:9], s[6:7]                       // 00000000B8A4: EE074006 03000000 00000004
	s_wait_xcnt 0x0                                            // 00000000B8B0: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 00000000B8B4: 8C7E047E
	v_mov_b32_e32 v2, s25                                      // 00000000B8B8: 7E040219
	s_and_saveexec_b32 s4, s3                                  // 00000000B8BC: BE842003
	s_cbranch_execz 3                                          // 00000000B8C0: BFA50003 <__ockl_dm_alloc+0x45d0>
	global_load_b32 v2, v[30:31], off offset:2048 scope:SCOPE_DEV// 00000000B8C4: EE05007C 00080002 0008001E
	s_wait_xcnt 0x0                                            // 00000000B8D0: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 00000000B8D4: 8C7E047E
	s_wait_loadcnt 0x0                                         // 00000000B8D8: BFC00000
	v_readfirstlane_b32 s25, v2                                // 00000000B8DC: 7E320502
	s_cmp_eq_u32 s25, 0x10100                                  // 00000000B8E0: BF06FF19 00010100
	s_cbranch_scc1 81                                          // 00000000B8E8: BFA20051 <__ockl_dm_alloc+0x4730>
	v_mov_b32_e32 v2, s42                                      // 00000000B8EC: 7E04022A
	s_and_saveexec_b32 s4, s3                                  // 00000000B8F0: BE842003
	s_cbranch_execz 3                                          // 00000000B8F4: BFA50003 <__ockl_dm_alloc+0x4604>
	global_load_b32 v2, v[38:39], off offset:4096 scope:SCOPE_DEV// 00000000B8F8: EE05007C 00080002 00100026
	s_wait_xcnt 0x0                                            // 00000000B904: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 00000000B908: 8C7E047E
	s_wait_loadcnt 0x0                                         // 00000000B90C: BFC00000
	v_readfirstlane_b32 s42, v2                                // 00000000B910: 7E540502
	s_mov_b32 s10, -1                                          // 00000000B914: BE8A00C1
	s_mov_b32 s11, -1                                          // 00000000B918: BE8B00C1
	s_cmp_lg_u32 s25, s42                                      // 00000000B91C: BF072A19
	s_cbranch_scc0 65                                          // 00000000B920: BFA10041 <__ockl_dm_alloc+0x4728>
	v_dual_mov_b32 v2, 0 :: v_dual_mov_b32 v3, 0               // 00000000B924: CA100080 02020080
	s_and_saveexec_b32 s4, s3                                  // 00000000B92C: BE842003
	s_cbranch_execz 52                                         // 00000000B930: BFA50034 <__ockl_dm_alloc+0x4704>
	v_mov_b64_e32 v[2:3], v[50:51]                             // 00000000B934: 7E043B32
	s_cmp_lt_u32 s25, 0x100                                    // 00000000B938: BF0AFF19 00000100
	s_mov_b32 s5, s25                                          // 00000000B940: BE850019
	s_cbranch_scc1 11                                          // 00000000B944: BFA2000B <__ockl_dm_alloc+0x4674>
	s_add_co_i32 s5, s25, 0xffffff00                           // 00000000B948: 8105FF19 FFFFFF00
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000B950: BF870499
	s_lshr_b32 s5, s5, 8                                       // 00000000B954: 85058805
	v_mad_nc_u64_u32 v[2:3], s5, 24, v[32:33]                  // 00000000B958: D6FA0002 04813005
	s_and_b32 s5, s25, 0xff                                    // 00000000B960: 8B05FF19 000000FF
	global_load_b64 v[2:3], v[2:3], off offset:10240 scope:SCOPE_DEV// 00000000B968: EE05407C 00080002 00280002
	s_wait_loadcnt 0x0                                         // 00000000B974: BFC00000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000B978: BF870001
	v_mad_nc_u64_u32 v[10:11], s5, 24, v[2:3]                  // 00000000B97C: D6FA000A 04093005
	s_wait_xcnt 0x0                                            // 00000000B984: BFC50000
	v_dual_mov_b32 v14, s25 :: v_dual_mov_b32 v2, s6           // 00000000B988: CF208019 00000006 0200000E
	v_dual_mov_b32 v3, s7 :: v_dual_mov_b32 v5, v4             // 00000000B994: CF208007 00000104 05000003
	global_store_b32 v4, v14, s[6:7] offset:4                  // 00000000B9A0: EE068006 07000000 00000404
	s_wait_xcnt 0x0                                            // 00000000B9AC: BFC50000
	global_atomic_cmpswap_b64 v[2:3], v[10:11], v[2:5], off offset:8 th:TH_ATOMIC_RETURN scope:SCOPE_DEV// 00000000B9B0: EE10807C 01180002 0000080A
	s_wait_loadcnt 0x0                                         // 00000000B9BC: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, 0, v[2:3]                         // 00000000B9C0: 7CB40480
	s_wait_xcnt 0x0                                            // 00000000B9C4: BFC50000
	v_dual_mov_b32 v2, 0 :: v_dual_mov_b32 v3, 0               // 00000000B9C8: CA100080 02020080
	s_and_saveexec_b32 s5, vcc_lo                              // 00000000B9D0: BE85206A
	s_cbranch_execz 9                                          // 00000000B9D4: BFA50009 <__ockl_dm_alloc+0x46fc>
	global_wb scope:SCOPE_DEV                                  // 00000000B9D8: EE0B007C 00080000 00000000
	s_wait_storecnt 0x0                                        // 00000000B9E4: BFC10000
	global_atomic_add_u32 v[30:31], v83, off offset:2048 scope:SCOPE_DEV// 00000000B9E8: EE0D407C 29880000 0008001E
	v_dual_mov_b32 v2, v11 :: v_dual_mov_b32 v3, v10           // 00000000B9F4: CA10010B 0202010A
	s_wait_xcnt 0x0                                            // 00000000B9FC: BFC50000
	s_or_b32 exec_lo, exec_lo, s5                              // 00000000BA00: 8C7E057E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000BA04: BF870099
	s_or_b32 exec_lo, exec_lo, s4                              // 00000000BA08: 8C7E047E
	v_readfirstlane_b32 s4, v3                                 // 00000000BA0C: 7E080503
	v_readfirstlane_b32 s5, v2                                 // 00000000BA10: 7E0A0502
	s_cmp_lg_u64 s[4:5], 0                                     // 00000000BA14: BF118004
	s_cbranch_scc1 2                                           // 00000000BA18: BFA20002 <__ockl_dm_alloc+0x4724>
	s_mov_b32 s11, 0                                           // 00000000BA1C: BE8B0080
	s_sleep 2                                                  // 00000000BA20: BF830002
	s_mov_b32 s10, 0                                           // 00000000BA24: BE8A0080
	s_mov_b32 s12, 0                                           // 00000000BA28: BE8C0080
	s_branch 3                                                 // 00000000BA2C: BFA00003 <__ockl_dm_alloc+0x473c>
	s_mov_b32 s12, -1                                          // 00000000BA30: BE8C00C1
	s_mov_b32 s10, 0                                           // 00000000BA34: BE8A0080
	s_mov_b32 s11, -1                                          // 00000000BA38: BE8B00C1
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000BA3C: BF870009
	s_and_b32 vcc_lo, exec_lo, s11                             // 00000000BA40: 8B6A0B7E
	s_cbranch_vccz 65436                                       // 00000000BA44: BFA3FF9C <__ockl_dm_alloc+0x45b8>
	s_and_b32 vcc_lo, exec_lo, s12                             // 00000000BA48: 8B6A0C7E
	s_cbranch_vccnz 359                                        // 00000000BA4C: BFA40167 <__ockl_dm_alloc+0x4cec>
	s_xor_b32 s10, s10, -1                                     // 00000000BA50: 8D0AC10A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000BA54: BF870009
	s_and_b32 vcc_lo, exec_lo, s10                             // 00000000BA58: 8B6A0A7E
	s_mov_b32 s10, -1                                          // 00000000BA5C: BE8A00C1
	s_cbranch_vccz 1                                           // 00000000BA60: BFA30001 <__ockl_dm_alloc+0x4768>
	s_mov_b32 s10, 0                                           // 00000000BA64: BE8A0080
	v_mov_b64_e32 v[2:3], s[4:5]                               // 00000000BA68: 7E043A04
	s_and_not1_b32 vcc_lo, exec_lo, s10                        // 00000000BA6C: 916A0A7E
	s_mov_b32 s4, 0                                            // 00000000BA70: BE840080
	s_cbranch_vccnz 351                                        // 00000000BA74: BFA4015F <__ockl_dm_alloc+0x4cf4>
	s_and_saveexec_b32 s25, s3                                 // 00000000BA78: BE992003
	s_cbranch_execz 343                                        // 00000000BA7C: BFA50157 <__ockl_dm_alloc+0x4cdc>
	s_load_b64 s[10:11], s[8:9], 0x50                          // 00000000BA80: F4002284 F8000050
	v_readfirstlane_b32 s4, v82                                // 00000000BA88: 7E080552
	v_mov_b64_e32 v[2:3], 0                                    // 00000000BA8C: 7E043A80
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000BA90: BF870002
	v_cmp_eq_u32_e64 s4, s4, v82                               // 00000000BA94: D44A0004 0002A404
	s_and_saveexec_b32 s5, s4                                  // 00000000BA9C: BE852004
	s_cbranch_execz 79                                         // 00000000BAA0: BFA5004F <__ockl_dm_alloc+0x48e0>
	s_wait_kmcnt 0x0                                           // 00000000BAA4: BFC70000
	global_load_b64 v[24:25], v4, s[10:11] offset:24 scope:SCOPE_SYS// 00000000BAA8: EE05400A 000C0018 00001804
	s_wait_loadcnt 0x0                                         // 00000000BAB4: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000BAB8: EE0AC07C 000C0000 00000000
	s_clause 0x1                                               // 00000000BAC4: BF850001
	global_load_b64 v[2:3], v4, s[10:11] offset:40             // 00000000BAC8: EE05400A 00000002 00002804
	global_load_b64 v[10:11], v4, s[10:11]                     // 00000000BAD4: EE05400A 0000000A 00000004
	s_mov_b32 s12, exec_lo                                     // 00000000BAE0: BE8C007E
	s_wait_loadcnt 0x1                                         // 00000000BAE4: BFC00001
	v_and_b32_e32 v2, v2, v24                                  // 00000000BAE8: 36043102
	v_and_b32_e32 v3, v3, v25                                  // 00000000BAEC: 36063303
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000BAF0: BF8700A1
	v_mul_u64_e32 v[2:3], 24, v[2:3]                           // 00000000BAF4: 54040498
	s_wait_loadcnt 0x0                                         // 00000000BAF8: BFC00000
	v_add_nc_u64_e32 v[2:3], v[10:11], v[2:3]                  // 00000000BAFC: 5004050A
	global_load_b64 v[22:23], v[2:3], off scope:SCOPE_SYS      // 00000000BB00: EE05407C 000C0016 00000002
	s_wait_xcnt 0x0                                            // 00000000BB0C: BFC50000
	s_wait_loadcnt 0x0                                         // 00000000BB10: BFC00000
	global_atomic_cmpswap_b64 v[2:3], v4, v[22:25], s[10:11] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000BB14: EE10800A 0B1C0002 00001804
	s_wait_loadcnt 0x0                                         // 00000000BB20: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000BB24: EE0AC07C 000C0000 00000000
	s_wait_xcnt 0x0                                            // 00000000BB30: BFC50000
	v_cmpx_ne_u64_e64 v[2:3], v[24:25]                         // 00000000BB34: D4DD007E 00023102
	s_cbranch_execz 38                                         // 00000000BB3C: BFA50026 <__ockl_dm_alloc+0x48d8>
	s_mov_b32 s14, 0                                           // 00000000BB40: BE8E0080
	s_sleep 1                                                  // 00000000BB44: BF830001
	s_clause 0x1                                               // 00000000BB48: BF850001
	global_load_b64 v[10:11], v4, s[10:11] offset:40           // 00000000BB4C: EE05400A 0000000A 00002804
	global_load_b64 v[14:15], v4, s[10:11]                     // 00000000BB58: EE05400A 0000000E 00000004
	v_mov_b64_e32 v[24:25], v[2:3]                             // 00000000BB64: 7E303B02
	s_wait_loadcnt 0x1                                         // 00000000BB68: BFC00001
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000BB6C: BF870111
	v_and_b32_e32 v2, v10, v24                                 // 00000000BB70: 3604310A
	v_and_b32_e32 v5, v11, v25                                 // 00000000BB74: 360A330B
	s_wait_loadcnt 0x0                                         // 00000000BB78: BFC00000
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000BB7C: BF870092
	v_mad_nc_u64_u32 v[2:3], v2, 24, v[14:15]                  // 00000000BB80: D6FA0002 04393102
	v_mad_u32 v3, v5, 24, v3                                   // 00000000BB88: D6350003 040D3105
	global_load_b64 v[22:23], v[2:3], off scope:SCOPE_SYS      // 00000000BB90: EE05407C 000C0016 00000002
	s_wait_xcnt 0x0                                            // 00000000BB9C: BFC50000
	s_wait_loadcnt 0x0                                         // 00000000BBA0: BFC00000
	global_atomic_cmpswap_b64 v[2:3], v4, v[22:25], s[10:11] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000BBA4: EE10800A 0B1C0002 00001804
	s_wait_loadcnt 0x0                                         // 00000000BBB0: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000BBB4: EE0AC07C 000C0000 00000000
	v_cmp_eq_u64_e32 vcc_lo, v[2:3], v[24:25]                  // 00000000BBC0: 7CB43102
	s_or_b32 s14, vcc_lo, s14                                  // 00000000BBC4: 8C0E0E6A
	s_wait_xcnt 0x0                                            // 00000000BBC8: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s14                       // 00000000BBCC: 917E0E7E
	s_cbranch_execnz 65500                                     // 00000000BBD0: BFA6FFDC <__ockl_dm_alloc+0x4844>
	s_or_b32 exec_lo, exec_lo, s14                             // 00000000BBD4: 8C7E0E7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000BBD8: BF870009
	s_or_b32 exec_lo, exec_lo, s12                             // 00000000BBDC: 8C7E0C7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000BBE0: BF870009
	s_or_b32 exec_lo, exec_lo, s5                              // 00000000BBE4: 8C7E057E
	s_wait_kmcnt 0x0                                           // 00000000BBE8: BFC70000
	s_clause 0x1                                               // 00000000BBEC: BF850001
	global_load_b64 v[10:11], v4, s[10:11] offset:40           // 00000000BBF0: EE05400A 0000000A 00002804
	global_load_b128 v[22:25], v4, s[10:11]                    // 00000000BBFC: EE05C00A 00000016 00000004
	v_readfirstlane_b32 s22, v2                                // 00000000BC08: 7E2C0502
	v_readfirstlane_b32 s23, v3                                // 00000000BC0C: 7E2E0503
	s_mov_b32 s5, exec_lo                                      // 00000000BC10: BE85007E
	s_wait_loadcnt 0x1                                         // 00000000BC14: BFC00001
	v_and_b32_e32 v14, s22, v10                                // 00000000BC18: 361C1416
	v_and_b32_e32 v15, s23, v11                                // 00000000BC1C: 361E1617
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000BC20: BF8700A1
	v_mul_u64_e32 v[2:3], 24, v[14:15]                         // 00000000BC24: 54041C98
	s_wait_loadcnt 0x0                                         // 00000000BC28: BFC00000
	v_add_nc_u64_e32 v[2:3], v[22:23], v[2:3]                  // 00000000BC2C: 50040516
	s_wait_xcnt 0x0                                            // 00000000BC30: BFC50000
	s_and_saveexec_b32 s12, s4                                 // 00000000BC34: BE8C2004
	s_cbranch_execz 5                                          // 00000000BC38: BFA50005 <__ockl_dm_alloc+0x4950>
	v_dual_mov_b32 v10, s5 :: v_dual_mov_b32 v11, v4           // 00000000BC3C: CA100005 0A0A0104
	global_store_b128 v[2:3], v[10:13], off offset:8           // 00000000BC44: EE07407C 05000000 00000802
	s_wait_xcnt 0x0                                            // 00000000BC50: BFC50000
	s_or_b32 exec_lo, exec_lo, s12                             // 00000000BC54: 8C7E0C7E
	v_lshlrev_b64_e32 v[10:11], 12, v[14:15]                   // 00000000BC58: 3E141C8C
	s_mov_b32 s14, s13                                         // 00000000BC5C: BE8E000D
	s_mov_b32 s15, s13                                         // 00000000BC60: BE8F000D
	s_mov_b32 s12, s13                                         // 00000000BC64: BE8C000D
	v_mov_b64_e32 v[14:15], s[6:7]                             // 00000000BC68: 7E1C3A06
	v_mov_b64_e32 v[66:67], s[14:15]                           // 00000000BC6C: 7E843A0E
	v_mov_b64_e32 v[64:65], s[12:13]                           // 00000000BC70: 7E803A0C
	v_add_nc_u64_e32 v[10:11], v[24:25], v[10:11]              // 00000000BC74: 50141518
	v_lshlrev_b32_e32 v5, 6, v82                               // 00000000BC78: 300AA486
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000BC7C: BF870192
	v_readfirstlane_b32 s6, v10                                // 00000000BC80: 7E0C050A
	v_readfirstlane_b32 s7, v11                                // 00000000BC84: 7E0E050B
	s_clause 0x4                                               // 00000000BC88: BF850004
	global_store_b64 v5, v[14:15], s[6:7]                      // 00000000BC8C: EE06C006 07000000 00000005
	global_store_b128 v5, v[64:67], s[6:7] offset:8            // 00000000BC98: EE074006 20000000 00000805
	global_store_b128 v5, v[64:67], s[6:7] offset:24           // 00000000BCA4: EE074006 20000000 00001805
	global_store_b128 v5, v[64:67], s[6:7] offset:40           // 00000000BCB0: EE074006 20000000 00002805
	global_store_b64 v5, v[34:35], s[6:7] offset:56            // 00000000BCBC: EE06C006 11000000 00003805
	s_wait_xcnt 0x0                                            // 00000000BCC8: BFC50000
	s_and_saveexec_b32 s5, s4                                  // 00000000BCCC: BE852004
	s_cbranch_execz 103                                        // 00000000BCD0: BFA50067 <__ockl_dm_alloc+0x4b70>
	s_clause 0x1                                               // 00000000BCD4: BF850001
	global_load_b64 v[66:67], v4, s[10:11] offset:32 scope:SCOPE_SYS// 00000000BCD8: EE05400A 000C0042 00002004
	global_load_b64 v[10:11], v4, s[10:11] offset:40           // 00000000BCE4: EE05400A 0000000A 00002804
	s_mov_b32 s6, exec_lo                                      // 00000000BCF0: BE86007E
	v_dual_mov_b32 v64, s22 :: v_dual_mov_b32 v65, s23         // 00000000BCF4: CA100016 40400017
	s_wait_loadcnt 0x0                                         // 00000000BCFC: BFC00000
	v_and_b32_e32 v11, s23, v11                                // 00000000BD00: 36161617
	v_and_b32_e32 v10, s22, v10                                // 00000000BD04: 36141416
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000BD08: BF870091
	v_mul_u64_e32 v[10:11], 24, v[10:11]                       // 00000000BD0C: 54141498
	v_add_nc_u64_e32 v[10:11], v[22:23], v[10:11]              // 00000000BD10: 50141516
	global_store_b64 v[10:11], v[66:67], off                   // 00000000BD14: EE06C07C 21000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 00000000BD20: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000BD2C: BFC10000
	s_wait_xcnt 0x0                                            // 00000000BD30: BFC50000
	global_atomic_cmpswap_b64 v[24:25], v4, v[64:67], s[10:11] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000BD34: EE10800A 201C0018 00002004
	s_wait_loadcnt 0x0                                         // 00000000BD40: BFC00000
	v_cmpx_ne_u64_e64 v[24:25], v[66:67]                       // 00000000BD44: D4DD007E 00028518
	s_cbranch_execz 22                                         // 00000000BD4C: BFA50016 <__ockl_dm_alloc+0x4aa8>
	s_mov_b32 s7, 0                                            // 00000000BD50: BE870080
	v_dual_mov_b32 v22, s22 :: v_dual_mov_b32 v23, s23         // 00000000BD54: CA100016 16160017
	s_sleep 1                                                  // 00000000BD5C: BF830001
	global_store_b64 v[10:11], v[24:25], off                   // 00000000BD60: EE06C07C 0C000000 0000000A
	global_wb scope:SCOPE_SYS                                  // 00000000BD6C: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000BD78: BFC10000
	s_wait_xcnt 0x0                                            // 00000000BD7C: BFC50000
	global_atomic_cmpswap_b64 v[14:15], v4, v[22:25], s[10:11] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000BD80: EE10800A 0B1C000E 00002004
	s_wait_loadcnt 0x0                                         // 00000000BD8C: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[14:15], v[24:25]                // 00000000BD90: 7CB4310E
	v_mov_b64_e32 v[24:25], v[14:15]                           // 00000000BD94: 7E303B0E
	s_or_b32 s7, vcc_lo, s7                                    // 00000000BD98: 8C07076A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000BD9C: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s7                        // 00000000BDA0: 917E077E
	s_cbranch_execnz 65515                                     // 00000000BDA4: BFA6FFEB <__ockl_dm_alloc+0x4a54>
	s_or_b32 exec_lo, exec_lo, s6                              // 00000000BDA8: 8C7E067E
	global_load_b64 v[10:11], v4, s[10:11] offset:16           // 00000000BDAC: EE05400A 0000000A 00001004
	s_mov_b32 s7, exec_lo                                      // 00000000BDB8: BE87007E
	s_mov_b32 s6, exec_lo                                      // 00000000BDBC: BE86007E
	v_mbcnt_lo_u32_b32 v5, s7, 0                               // 00000000BDC0: D71F0005 00010007
	s_wait_xcnt 0x0                                            // 00000000BDC8: BFC50000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000BDCC: BF870001
	v_cmpx_eq_u32_e32 0, v5                                    // 00000000BDD0: 7D940A80
	s_cbranch_execz 12                                         // 00000000BDD4: BFA5000C <__ockl_dm_alloc+0x4b08>
	s_bcnt1_i32_b32 s7, s7                                     // 00000000BDD8: BE871807
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000BDDC: BF870009
	v_dual_mov_b32 v15, v4 :: v_dual_mov_b32 v14, s7           // 00000000BDE0: CA100104 0F0E0007
	global_wb scope:SCOPE_SYS                                  // 00000000BDE8: EE0B007C 000C0000 00000000
	s_wait_loadcnt 0x0                                         // 00000000BDF4: BFC00000
	s_wait_storecnt 0x0                                        // 00000000BDF8: BFC10000
	global_atomic_add_u64 v[10:11], v[14:15], off offset:8 scope:SCOPE_SYS// 00000000BDFC: EE10C07C 070C0000 0000080A
	s_wait_xcnt 0x0                                            // 00000000BE08: BFC50000
	s_or_b32 exec_lo, exec_lo, s6                              // 00000000BE0C: 8C7E067E
	s_wait_loadcnt 0x0                                         // 00000000BE10: BFC00000
	global_load_b64 v[14:15], v[10:11], off offset:16          // 00000000BE14: EE05407C 0000000E 0000100A
	s_wait_loadcnt 0x0                                         // 00000000BE20: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, 0, v[14:15]                       // 00000000BE24: 7CB41C80
	s_cbranch_vccnz 17                                         // 00000000BE28: BFA40011 <__ockl_dm_alloc+0x4b70>
	global_load_b32 v10, v[10:11], off offset:24               // 00000000BE2C: EE05007C 0000000A 0000180A
	s_wait_xcnt 0x0                                            // 00000000BE38: BFC50000
	v_mov_b32_e32 v11, v4                                      // 00000000BE3C: 7E160304
	s_wait_loadcnt 0x0                                         // 00000000BE40: BFC00000
	v_readfirstlane_b32 s6, v10                                // 00000000BE44: 7E0C050A
	global_wb scope:SCOPE_SYS                                  // 00000000BE48: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000BE54: BFC10000
	global_store_b64 v[14:15], v[10:11], off scope:SCOPE_SYS   // 00000000BE58: EE06C07C 050C0000 0000000E
	s_and_b32 m0, s6, 0xffffff                                 // 00000000BE64: 8B7DFF06 00FFFFFF
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 00000000BE6C: BFB60001
	s_wait_xcnt 0x0                                            // 00000000BE70: BFC50000
	s_or_b32 exec_lo, exec_lo, s5                              // 00000000BE74: 8C7E057E
	v_mov_b32_e32 v5, 1                                        // 00000000BE78: 7E0A0281
	s_and_saveexec_b32 s5, s4                                  // 00000000BE7C: BE852004
	s_cbranch_execz 8                                          // 00000000BE80: BFA50008 <__ockl_dm_alloc+0x4ba4>
	global_load_b32 v5, v[2:3], off offset:20 scope:SCOPE_SYS  // 00000000BE84: EE05007C 000C0005 00001402
	s_wait_loadcnt 0x0                                         // 00000000BE90: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000BE94: EE0AC07C 000C0000 00000000
	v_and_b32_e32 v5, 1, v5                                    // 00000000BEA0: 360A0A81
	s_wait_xcnt 0x0                                            // 00000000BEA4: BFC50000
	s_or_b32 exec_lo, exec_lo, s5                              // 00000000BEA8: 8C7E057E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000BEAC: BF870001
	v_readfirstlane_b32 s5, v5                                 // 00000000BEB0: 7E0A0505
	s_cmp_eq_u32 s5, 0                                         // 00000000BEB4: BF068005
	s_cbranch_scc1 3                                           // 00000000BEB8: BFA20003 <__ockl_dm_alloc+0x4bc8>
	s_mov_b32 s5, 0                                            // 00000000BEBC: BE850080
	s_sleep 1                                                  // 00000000BEC0: BF830001
	s_branch 1                                                 // 00000000BEC4: BFA00001 <__ockl_dm_alloc+0x4bcc>
	s_mov_b32 s5, -1                                           // 00000000BEC8: BE8500C1
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000BECC: BF870009
	s_and_not1_b32 vcc_lo, exec_lo, s5                         // 00000000BED0: 916A057E
	s_cbranch_vccnz 65512                                      // 00000000BED4: BFA4FFE8 <__ockl_dm_alloc+0x4b78>
	s_and_b32 exec_lo, exec_lo, s4                             // 00000000BED8: 8B7E047E
	s_cbranch_execz 63                                         // 00000000BEDC: BFA5003F <__ockl_dm_alloc+0x4cdc>
	s_clause 0x2                                               // 00000000BEE0: BF850002
	global_load_b64 v[2:3], v4, s[10:11] offset:40             // 00000000BEE4: EE05400A 00000002 00002804
	global_load_b64 v[66:67], v4, s[10:11] offset:24 scope:SCOPE_SYS// 00000000BEF0: EE05400A 000C0042 00001804
	global_load_b64 v[10:11], v4, s[10:11]                     // 00000000BEFC: EE05400A 0000000A 00000004
	s_wait_loadcnt 0x2                                         // 00000000BF08: BFC00002
	v_readfirstlane_b32 s6, v2                                 // 00000000BF0C: 7E0C0502
	v_readfirstlane_b32 s7, v3                                 // 00000000BF10: 7E0E0503
	s_add_nc_u64 s[4:5], s[6:7], 1                             // 00000000BF14: A9848106
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000BF18: BF870499
	s_add_nc_u64 s[14:15], s[4:5], s[22:23]                    // 00000000BF1C: A98E1604
	s_cmp_eq_u64 s[14:15], 0                                   // 00000000BF20: BF10800E
	s_cselect_b32 s5, s5, s15                                  // 00000000BF24: 98050F05
	s_cselect_b32 s4, s4, s14                                  // 00000000BF28: 98040E04
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 00000000BF2C: BF8704A9
	v_dual_mov_b32 v65, s5 :: v_dual_mov_b32 v64, s4           // 00000000BF30: CA100005 41400004
	s_and_b64 s[6:7], s[4:5], s[6:7]                           // 00000000BF38: 8B860604
	s_mul_u64 s[6:7], s[6:7], 24                               // 00000000BF3C: AA869806
	s_wait_loadcnt 0x0                                         // 00000000BF40: BFC00000
	v_add_nc_u64_e32 v[2:3], s[6:7], v[10:11]                  // 00000000BF44: 50041406
	global_store_b64 v[2:3], v[66:67], off                     // 00000000BF48: EE06C07C 21000000 00000002
	global_wb scope:SCOPE_SYS                                  // 00000000BF54: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000BF60: BFC10000
	s_wait_xcnt 0x0                                            // 00000000BF64: BFC50000
	global_atomic_cmpswap_b64 v[24:25], v4, v[64:67], s[10:11] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000BF68: EE10800A 201C0018 00001804
	s_wait_loadcnt 0x0                                         // 00000000BF74: BFC00000
	v_cmp_ne_u64_e32 vcc_lo, v[24:25], v[66:67]                // 00000000BF78: 7CBA8518
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 00000000BF7C: 8B7E6A7E
	s_cbranch_execz 22                                         // 00000000BF80: BFA50016 <__ockl_dm_alloc+0x4cdc>
	s_mov_b32 s6, 0                                            // 00000000BF84: BE860080
	v_dual_mov_b32 v22, s4 :: v_dual_mov_b32 v23, s5           // 00000000BF88: CA100004 16160005
	s_sleep 1                                                  // 00000000BF90: BF830001
	global_store_b64 v[2:3], v[24:25], off                     // 00000000BF94: EE06C07C 0C000000 00000002
	global_wb scope:SCOPE_SYS                                  // 00000000BFA0: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000BFAC: BFC10000
	s_wait_xcnt 0x0                                            // 00000000BFB0: BFC50000
	global_atomic_cmpswap_b64 v[10:11], v4, v[22:25], s[10:11] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000BFB4: EE10800A 0B1C000A 00001804
	s_wait_loadcnt 0x0                                         // 00000000BFC0: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[10:11], v[24:25]                // 00000000BFC4: 7CB4310A
	v_mov_b64_e32 v[24:25], v[10:11]                           // 00000000BFC8: 7E303B0A
	s_or_b32 s6, vcc_lo, s6                                    // 00000000BFCC: 8C06066A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000BFD0: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s6                        // 00000000BFD4: 917E067E
	s_cbranch_execnz 65515                                     // 00000000BFD8: BFA6FFEB <__ockl_dm_alloc+0x4c88>
	s_or_b32 exec_lo, exec_lo, s25                             // 00000000BFDC: 8C7E197E
	v_mov_b64_e32 v[2:3], v[26:27]                             // 00000000BFE0: 7E043B1A
	s_mov_b32 s4, -1                                           // 00000000BFE4: BE8400C1
	s_branch 2                                                 // 00000000BFE8: BFA00002 <__ockl_dm_alloc+0x4cf4>
	v_mov_b64_e32 v[2:3], 0                                    // 00000000BFEC: 7E043A80
	s_mov_b32 s4, 0                                            // 00000000BFF0: BE840080
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000BFF4: BF870001
	v_mov_b64_e32 v[26:27], v[2:3]                             // 00000000BFF8: 7E343B02
	s_xor_b32 s4, s4, -1                                       // 00000000BFFC: 8D04C104
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000C000: BF870009
	s_and_not1_b32 vcc_lo, exec_lo, s4                         // 00000000C004: 916A047E
	s_cbranch_vccnz 63484                                      // 00000000C008: BFA4F7FC <__ockl_dm_alloc+0x2cfc>
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000C00C: BF870001
	v_cmp_ne_u64_e64 s3, 1, v[26:27]                           // 00000000C010: D45D0003 00023481
	s_and_b32 vcc_lo, exec_lo, s3                              // 00000000C018: 8B6A037E
	s_cbranch_vccz 3                                           // 00000000C01C: BFA30003 <__ockl_dm_alloc+0x4d2c>
	v_mov_b64_e32 v[52:53], v[26:27]                           // 00000000C020: 7E683B1A
	s_branch 118                                               // 00000000C024: BFA00076 <__ockl_dm_alloc+0x4f00>
	s_branch 117                                               // 00000000C028: BFA00075 <__ockl_dm_alloc+0x4f00>
	v_mbcnt_lo_u32_b32 v2, exec_lo, 0                          // 00000000C02C: D71F0002 0001007E
	s_mov_b32 s10, exec_lo                                     // 00000000C034: BE8A007E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000C038: BF870001
	v_cmpx_eq_u32_e32 0, v2                                    // 00000000C03C: 7D940480
	s_cbranch_execz 100                                        // 00000000C040: BFA50064 <__ockl_dm_alloc+0x4ed4>
	global_load_b64 v[2:3], v[38:39], off offset:6144 scope:SCOPE_DEV// 00000000C044: EE05407C 00080002 00180026
	s_sendmsg_rtn_b64 s[4:5], sendmsg(MSG_RTN_GET_REALTIME)    // 00000000C050: BE844D83
	s_wait_loadcnt 0x0                                         // 00000000C054: BFC00000
	s_wait_kmcnt 0x0                                           // 00000000C058: BFC70000
	v_sub_nc_u64_e32 v[2:3], s[4:5], v[2:3]                    // 00000000C05C: 52040404
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000C060: BF870001
	v_cmp_gt_u64_e32 vcc_lo, 0x4e20, v[2:3]                    // 00000000C064: 7CB804FF 00004E20
	s_wait_xcnt 0x0                                            // 00000000C06C: BFC50000
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 00000000C070: 8B7E6A7E
	s_cbranch_execz 87                                         // 00000000C074: BFA50057 <__ockl_dm_alloc+0x4ed4>
	v_readfirstlane_b32 s4, v2                                 // 00000000C078: 7E080502
	s_sendmsg_rtn_b64 s[6:7], sendmsg(MSG_RTN_GET_REALTIME)    // 00000000C07C: BE864D83
	s_sub_co_i32 s12, 0x4e20, s4                               // 00000000C080: 818C04FF 00004E20
	s_wait_kmcnt 0x0                                           // 00000000C088: BFC70000
	s_add_nc_u64 s[4:5], s[12:13], s[6:7]                      // 00000000C08C: A984060C
	s_wait_kmcnt 0x0                                           // 00000000C090: BFC70000
	s_add_nc_u64 s[14:15], s[6:7], 0x659                       // 00000000C094: A98EFF06 00000659
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000C09C: BF870009
	v_cmp_le_u64_e64 s11, s[4:5], s[14:15]                     // 00000000C0A0: D45B000B 00001C04
	s_and_b32 vcc_lo, exec_lo, s11                             // 00000000C0A8: 8B6A0B7E
	s_cbranch_vccnz 5                                          // 00000000C0AC: BFA40005 <__ockl_dm_alloc+0x4dc4>
	s_sleep 0x7f                                               // 00000000C0B0: BF83007F
	s_sendmsg_rtn_b64 s[6:7], sendmsg(MSG_RTN_GET_REALTIME)    // 00000000C0B4: BE864D83
	s_branch 65525                                             // 00000000C0B8: BFA0FFF5 <__ockl_dm_alloc+0x4d90>
	s_sleep 63                                                 // 00000000C0BC: BF83003F
	s_sendmsg_rtn_b64 s[6:7], sendmsg(MSG_RTN_GET_REALTIME)    // 00000000C0C0: BE864D83
	s_wait_kmcnt 0x0                                           // 00000000C0C4: BFC70000
	s_add_nc_u64 s[14:15], s[6:7], 0x326                       // 00000000C0C8: A98EFF06 00000326
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000C0D0: BF870009
	v_cmp_le_u64_e64 s11, s[4:5], s[14:15]                     // 00000000C0D4: D45B000B 00001C04
	s_and_b32 vcc_lo, exec_lo, s11                             // 00000000C0DC: 8B6A0B7E
	s_cbranch_vccz 65526                                       // 00000000C0E0: BFA3FFF6 <__ockl_dm_alloc+0x4dbc>
	s_add_nc_u64 s[14:15], s[6:7], 0x18c                       // 00000000C0E4: A98EFF06 0000018C
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000C0EC: BF870009
	v_cmp_le_u64_e64 s11, s[4:5], s[14:15]                     // 00000000C0F0: D45B000B 00001C04
	s_and_b32 vcc_lo, exec_lo, s11                             // 00000000C0F8: 8B6A0B7E
	s_cbranch_vccnz 13                                         // 00000000C0FC: BFA4000D <__ockl_dm_alloc+0x4e34>
	s_sleep 31                                                 // 00000000C100: BF83001F
	s_sendmsg_rtn_b64 s[6:7], sendmsg(MSG_RTN_GET_REALTIME)    // 00000000C104: BE864D83
	s_wait_kmcnt 0x0                                           // 00000000C108: BFC70000
	s_add_nc_u64 s[14:15], s[6:7], 0x18c                       // 00000000C10C: A98EFF06 0000018C
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000C114: BF870009
	v_cmp_gt_u64_e64 s11, s[4:5], s[14:15]                     // 00000000C118: D45C000B 00001C04
	s_and_b32 vcc_lo, exec_lo, s11                             // 00000000C120: 8B6A0B7E
	s_cbranch_vccnz 65526                                      // 00000000C124: BFA4FFF6 <__ockl_dm_alloc+0x4e00>
	s_branch 2                                                 // 00000000C128: BFA00002 <__ockl_dm_alloc+0x4e34>
	s_sleep 15                                                 // 00000000C12C: BF83000F
	s_sendmsg_rtn_b64 s[6:7], sendmsg(MSG_RTN_GET_REALTIME)    // 00000000C130: BE864D83
	s_wait_kmcnt 0x0                                           // 00000000C134: BFC70000
	s_add_nc_u64 s[14:15], s[6:7], 0xc0                        // 00000000C138: A98EFF06 000000C0
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000C140: BF870009
	v_cmp_le_u64_e64 s11, s[4:5], s[14:15]                     // 00000000C144: D45B000B 00001C04
	s_and_b32 vcc_lo, exec_lo, s11                             // 00000000C14C: 8B6A0B7E
	s_cbranch_vccz 65526                                       // 00000000C150: BFA3FFF6 <__ockl_dm_alloc+0x4e2c>
	s_branch 2                                                 // 00000000C154: BFA00002 <__ockl_dm_alloc+0x4e60>
	s_sleep 7                                                  // 00000000C158: BF830007
	s_sendmsg_rtn_b64 s[6:7], sendmsg(MSG_RTN_GET_REALTIME)    // 00000000C15C: BE864D83
	s_wait_kmcnt 0x0                                           // 00000000C160: BFC70000
	s_add_nc_u64 s[14:15], s[6:7], 0x59                        // 00000000C164: A98EFF06 00000059
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000C16C: BF870009
	v_cmp_le_u64_e64 s11, s[4:5], s[14:15]                     // 00000000C170: D45B000B 00001C04
	s_and_b32 vcc_lo, exec_lo, s11                             // 00000000C178: 8B6A0B7E
	s_cbranch_vccz 65526                                       // 00000000C17C: BFA3FFF6 <__ockl_dm_alloc+0x4e58>
	s_branch 2                                                 // 00000000C180: BFA00002 <__ockl_dm_alloc+0x4e8c>
	s_sleep 3                                                  // 00000000C184: BF830003
	s_sendmsg_rtn_b64 s[6:7], sendmsg(MSG_RTN_GET_REALTIME)    // 00000000C188: BE864D83
	s_wait_kmcnt 0x0                                           // 00000000C18C: BFC70000
	s_add_nc_u64 s[14:15], s[6:7], 38                          // 00000000C190: A98EA606
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000C194: BF870009
	v_cmp_le_u64_e64 s11, s[4:5], s[14:15]                     // 00000000C198: D45B000B 00001C04
	s_and_b32 vcc_lo, exec_lo, s11                             // 00000000C1A0: 8B6A0B7E
	s_cbranch_vccz 65527                                       // 00000000C1A4: BFA3FFF7 <__ockl_dm_alloc+0x4e84>
	v_cmp_le_u64_e64 s6, s[4:5], s[6:7]                        // 00000000C1A8: D45B0006 00000C04
	s_and_b32 vcc_lo, exec_lo, s6                              // 00000000C1B0: 8B6A067E
	s_cbranch_vccnz 7                                          // 00000000C1B4: BFA40007 <__ockl_dm_alloc+0x4ed4>
	s_sleep 1                                                  // 00000000C1B8: BF830001
	s_sendmsg_rtn_b64 s[6:7], sendmsg(MSG_RTN_GET_REALTIME)    // 00000000C1BC: BE864D83
	s_wait_kmcnt 0x0                                           // 00000000C1C0: BFC70000
	v_cmp_gt_u64_e64 s6, s[4:5], s[6:7]                        // 00000000C1C4: D45C0006 00000C04
	s_and_b32 vcc_lo, exec_lo, s6                              // 00000000C1CC: 8B6A067E
	s_cbranch_vccnz 65529                                      // 00000000C1D0: BFA4FFF9 <__ockl_dm_alloc+0x4eb8>
	s_or_b32 exec_lo, exec_lo, s10                             // 00000000C1D4: 8C7E0A7E
	v_mov_b32_e32 v2, s41                                      // 00000000C1D8: 7E040229
	s_and_saveexec_b32 s4, s2                                  // 00000000C1DC: BE842002
	s_cbranch_execz 3                                          // 00000000C1E0: BFA50003 <__ockl_dm_alloc+0x4ef0>
	global_load_b32 v2, v[30:31], off offset:2048 scope:SCOPE_DEV// 00000000C1E4: EE05007C 00080002 0008001E
	s_wait_xcnt 0x0                                            // 00000000C1F0: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 00000000C1F4: 8C7E047E
	s_wait_loadcnt 0x0                                         // 00000000C1F8: BFC00000
	v_readfirstlane_b32 s41, v2                                // 00000000C1FC: 7E520502
	s_and_b32 vcc_lo, exec_lo, s3                              // 00000000C200: 8B6A037E
	s_cbranch_vccz 63192                                       // 00000000C204: BFA3F6D8 <__ockl_dm_alloc+0x2a68>
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000C208: BF870111
	v_readfirstlane_b32 s4, v52                                // 00000000C20C: 7E080534
	v_readfirstlane_b32 s5, v53                                // 00000000C210: 7E0A0535
	s_cmp_eq_u64 s[4:5], 0                                     // 00000000C214: BF108004
	s_cbranch_scc1 231                                         // 00000000C218: BFA200E7 <__ockl_dm_alloc+0x52b8>
	v_mov_b32_e32 v10, 0                                       // 00000000C21C: 7E140280
	s_mov_b32 s6, exec_lo                                      // 00000000C220: BE86007E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000C224: BF870009
	v_mbcnt_lo_u32_b32 v5, s6, 0                               // 00000000C228: D71F0005 00010006
	global_load_b64 v[0:1], v10, s[4:5] offset:8 scope:SCOPE_DEV// 00000000C230: EE054004 00080000 0000080A
	v_cmp_eq_u32_e32 vcc_lo, 0, v5                             // 00000000C23C: 7C940A80
	s_wait_loadcnt 0x0                                         // 00000000C240: BFC00000
	global_load_b32 v2, v[0:1], off                            // 00000000C244: EE05007C 00000002 00000000
	s_wait_loadcnt 0x0                                         // 00000000C250: BFC00000
	v_readfirstlane_b32 s12, v2                                // 00000000C254: 7E180502
	s_wait_xcnt 0x0                                            // 00000000C258: BFC50000
	s_and_saveexec_b32 s3, vcc_lo                              // 00000000C25C: BE83206A
	s_cbranch_execz 22                                         // 00000000C260: BFA50016 <__ockl_dm_alloc+0x4fbc>
	s_mov_b32 s10, exec_lo                                     // 00000000C264: BE8A007E
	s_bcnt1_i32_b32 s6, s6                                     // 00000000C268: BE861806
	v_mbcnt_lo_u32_b32 v2, s10, 0                              // 00000000C26C: D71F0002 0001000A
	s_mov_b32 s7, exec_lo                                      // 00000000C274: BE87007E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000C278: BF870001
	v_cmpx_eq_u32_e32 0, v2                                    // 00000000C27C: 7D940480
	s_cbranch_execz 7                                          // 00000000C280: BFA50007 <__ockl_dm_alloc+0x4fa0>
	s_bcnt1_i32_b32 s2, s10                                    // 00000000C284: BE82180A
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000C288: BF870499
	s_mul_i32 s2, s6, s2                                       // 00000000C28C: 96020206
	v_mov_b32_e32 v3, s2                                       // 00000000C290: 7E060202
	global_atomic_add_u32 v3, v[0:1], v3, off offset:8 th:TH_ATOMIC_RETURN scope:SCOPE_DEV// 00000000C294: EE0D407C 01980003 00000800
	s_wait_xcnt 0x0                                            // 00000000C2A0: BFC50000
	s_or_b32 exec_lo, exec_lo, s7                              // 00000000C2A4: 8C7E077E
	s_wait_loadcnt 0x0                                         // 00000000C2A8: BFC00000
	v_readfirstlane_b32 s2, v3                                 // 00000000C2AC: 7E040503
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000C2B0: BF870001
	v_mad_u32_u24 v10, s6, v2, s2                              // 00000000C2B4: D60B000A 000A0406
	s_or_b32 exec_lo, exec_lo, s3                              // 00000000C2BC: 8C7E037E
	s_mul_u64 s[2:3], s[12:13], 28                             // 00000000C2C0: AA829C0C
	v_mov_b64_e32 v[2:3], 0                                    // 00000000C2C4: 7E043A80
	s_add_nc_u64 s[6:7], s[18:19], s[2:3]                      // 00000000C2C8: A9860212
	v_readfirstlane_b32 s10, v10                               // 00000000C2CC: 7E14050A
	s_load_b32 s3, s[6:7], 0x0                                 // 00000000C2D0: F40000C3 F8000000
	s_wait_kmcnt 0x0                                           // 00000000C2D8: BFC70000
	s_add_co_i32 s2, s3, 31                                    // 00000000C2DC: 81029F03
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000C2E0: BF870009
	s_cmp_lt_u32 s2, 32                                        // 00000000C2E4: BF0AA002
	s_cbranch_scc1 144                                         // 00000000C2E8: BFA20090 <__ockl_dm_alloc+0x522c>
	s_cvt_f32_u32 s11, s3                                      // 00000000C2EC: BE8B6503
	s_sub_co_i32 s14, 0, s3                                    // 00000000C2F0: 818E0380
	s_mov_b32 s15, 0                                           // 00000000C2F4: BE8F0080
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(TRANS32_DEP_1)// 00000000C2F8: BF8702A9
	v_rcp_iflag_f32_e32 v2, s11                                // 00000000C2FC: 7E04560B
	v_nop                                                      // 00000000C300: 7E000000
	v_readfirstlane_b32 s11, v2                                // 00000000C304: 7E160502
	v_add_lshl_u32 v2, s10, v5, 5                              // 00000000C308: D6470002 02160A0A
	s_mul_f32 s11, s11, 0x4f7ffffe                             // 00000000C310: A20BFF0B 4F7FFFFE
	s_delay_alu instid0(SALU_CYCLE_3) | instskip(NEXT) | instid1(SALU_CYCLE_3)// 00000000C318: BF87059B
	s_cvt_u32_f32 s11, s11                                     // 00000000C31C: BE8B670B
	s_mul_i32 s14, s14, s11                                    // 00000000C320: 960E0B0E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000C324: BF870009
	s_mul_hi_u32 s10, s11, s14                                 // 00000000C328: 968A0E0B
	s_lshr_b32 s14, s2, 5                                      // 00000000C32C: 850E8502
	s_add_co_i32 s11, s11, s10                                 // 00000000C330: 810B0A0B
	s_cvt_f32_u32 s2, s14                                      // 00000000C334: BE82650E
	v_mul_hi_u32 v3, v2, s11                                   // 00000000C338: D72D0003 00001702
	s_lshr_b32 s10, s12, 1                                     // 00000000C340: 850A810C
	s_bfe_i32 s11, s12, 0x10000                                // 00000000C344: 938BFF0C 00010000
	s_add_co_i32 s10, s10, 4                                   // 00000000C34C: 810A840A
	s_sub_co_i32 s22, 0, s14                                   // 00000000C350: 81960E80
	s_lshl_b32 s10, 1, s10                                     // 00000000C354: 840A0A81
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C358: BF870091
	v_mul_lo_u32 v3, v3, s3                                    // 00000000C35C: D72C0003 00000703
	v_sub_nc_u32_e32 v2, v2, v3                                // 00000000C364: 4C040702
	v_rcp_iflag_f32_e32 v3, s2                                 // 00000000C368: 7E065602
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(TRANS32_DEP_1)// 00000000C36C: BF8702A1
	v_subrev_nc_u32_e32 v5, s3, v2                             // 00000000C370: 4E0A0403
	v_cmp_le_u32_e64 s2, s3, v2                                // 00000000C374: D44B0002 00020403
	v_readfirstlane_b32 s12, v3                                // 00000000C37C: 7E180503
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_3) | instid1(VALU_DEP_2)// 00000000C380: BF870142
	v_cndmask_b32_e64 v5, v2, v5, s2                           // 00000000C384: D5010005 000A0B02
	v_mov_b64_e32 v[2:3], 0                                    // 00000000C38C: 7E043A80
	s_mul_f32 s2, s12, 0x4f7ffffe                              // 00000000C390: A202FF0C 4F7FFFFE
	s_add_co_i32 s12, s14, -1                                  // 00000000C398: 810CC10E
	v_subrev_nc_u32_e32 v10, s3, v5                            // 00000000C39C: 4E140A03
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_2)// 00000000C3A0: BF870529
	s_cvt_u32_f32 s23, s2                                      // 00000000C3A4: BE976702
	v_cmp_le_u32_e64 s2, s3, v5                                // 00000000C3A8: D44B0002 00020A03
	s_mul_i32 s22, s22, s23                                    // 00000000C3B0: 96161716
	v_cndmask_b32_e64 v5, v5, v10, s2                          // 00000000C3B4: D5010005 000A1505
	s_lshr_b32 s2, s10, 1                                      // 00000000C3BC: 8502810A
	s_mul_hi_u32 s3, s23, s22                                  // 00000000C3C0: 96831617
	s_and_b32 s2, s11, s2                                      // 00000000C3C4: 8B02020B
	s_mov_b32 s11, s13                                         // 00000000C3C8: BE8B000D
	v_dual_mov_b32 v5, s12 :: v_dual_lshrrev_b32 v10, 5, v5    // 00000000C3CC: CA2A000C 050A0A85
	s_add_co_i32 s22, s2, s10                                  // 00000000C3D4: 81160A02
	s_add_co_i32 s10, s23, s3                                  // 00000000C3D8: 810A0317
	v_readfirstlane_b32 s2, v0                                 // 00000000C3DC: 7E040500
	v_readfirstlane_b32 s3, v1                                 // 00000000C3E0: 7E060501
	s_mov_b32 s12, -1                                          // 00000000C3E4: BE8C00C1
	s_mov_b32 s23, exec_lo                                     // 00000000C3E8: BE97007E
	global_load_b32 v14, v10, s[2:3] offset:16 scale_offset scope:SCOPE_DEV// 00000000C3EC: EE050002 0009000E 0000100A
	s_wait_loadcnt 0x0                                         // 00000000C3F8: BFC00000
	v_cmpx_ne_u32_e32 -1, v14                                  // 00000000C3FC: 7D9A1CC1
	s_cbranch_execz 37                                         // 00000000C400: BFA50025 <__ockl_dm_alloc+0x5198>
	v_not_b32_e32 v14, v14                                     // 00000000C404: 7E1C6F0E
	v_mov_b32_e32 v11, v4                                      // 00000000C408: 7E160304
	s_mov_b32 s24, exec_lo                                     // 00000000C40C: BE98007E
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000C410: BF870112
	v_ctz_i32_b32_e32 v14, v14                                 // 00000000C414: 7E1C750E
	v_lshl_add_u64 v[18:19], v[10:11], 2, v[0:1]               // 00000000C418: D6520012 0401050A
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_3) | instid1(VALU_DEP_1)// 00000000C420: BF8700C2
	v_lshlrev_b32_e64 v11, v14, 1                              // 00000000C424: D518000B 0001030E
	global_atomic_or_b32 v15, v[18:19], v11, off offset:16 th:TH_ATOMIC_RETURN scope:SCOPE_DEV// 00000000C42C: EE0F407C 0598000F 00001012
	s_wait_loadcnt 0x0                                         // 00000000C438: BFC00000
	v_dual_mov_b32 v11, 0 :: v_dual_bitop2_b32 v15, v15, v11 bitop3:0x40// 00000000C43C: CF212080 0000010F 0F400B0B
	v_cmp_ne_u32_e64 s2, 0, v15                                // 00000000C448: D44D0002 00021E80
	v_cmpx_eq_u32_e32 0, v15                                   // 00000000C450: 7D941E80
	s_cbranch_execz 13                                         // 00000000C454: BFA5000D <__ockl_dm_alloc+0x518c>
	s_load_b32 s12, s[6:7], 0xc                                // 00000000C458: F4000303 F800000C
	v_lshl_or_b32 v2, v10, 5, v14                              // 00000000C460: D6560002 04390B0A
	v_dual_mov_b32 v3, v4 :: v_dual_mov_b32 v11, 2             // 00000000C468: CF208104 00000082 0B000003
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 00000000C474: BF8700B2
	v_mul_lo_u32 v2, v2, s22                                   // 00000000C478: D72C0002 00002D02
	s_wait_kmcnt 0x0                                           // 00000000C480: BFC70000
	v_add_nc_u64_e32 v[14:15], s[12:13], v[0:1]                // 00000000C484: 501C000C
	v_add_nc_u64_e32 v[2:3], v[14:15], v[2:3]                  // 00000000C488: 5004050E
	s_or_b32 exec_lo, exec_lo, s24                             // 00000000C48C: 8C7E187E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000C490: BF870009
	s_or_not1_b32 s12, s2, exec_lo                             // 00000000C494: 920C7E02
	s_or_b32 exec_lo, exec_lo, s23                             // 00000000C498: 8C7E177E
	s_and_saveexec_b32 s3, s12                                 // 00000000C49C: BE83200C
	s_cbranch_execz 21                                         // 00000000C4A0: BFA50015 <__ockl_dm_alloc+0x51f8>
	v_dual_mov_b32 v11, v4 :: v_dual_add_nc_u32 v10, 1, v10    // 00000000C4A4: CA200104 0B0A1481
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C4AC: BF870091
	v_mul_u64_e32 v[14:15], s[10:11], v[10:11]                 // 00000000C4B0: 541C140A
	v_mul_lo_u32 v11, v15, s14                                 // 00000000C4B4: D72C000B 00001D0F
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C4BC: BF870091
	v_sub_nc_u32_e32 v10, v10, v11                             // 00000000C4C0: 4C14170A
	v_subrev_nc_u32_e32 v11, s14, v10                          // 00000000C4C4: 4E16140E
	v_cmp_le_u32_e64 s2, s14, v10                              // 00000000C4C8: D44B0002 0002140E
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C4D0: BF870091
	v_cndmask_b32_e64 v10, v10, v11, s2                        // 00000000C4D4: D501000A 000A170A
	v_subrev_nc_u32_e32 v11, s14, v10                          // 00000000C4DC: 4E16140E
	v_cmp_le_u32_e64 s2, s14, v10                              // 00000000C4E0: D44B0002 0002140E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000C4E8: BF870001
	v_dual_cndmask_b32 v10, v10, v11, s2 :: v_dual_mov_b32 v11, 0// 00000000C4EC: CF24810A 020B0080 0B00000A
	s_or_b32 exec_lo, exec_lo, s3                              // 00000000C4F8: 8C7E037E
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(SALU_CYCLE_1)// 00000000C4FC: BF8704B1
	v_cmp_ne_u32_e64 s2, 0, v11                                // 00000000C500: D44D0002 00021680
	v_sub_co_u32 v5, s3, v5, 1                                 // 00000000C508: D7010305 00010305
	s_or_b32 s2, s2, s3                                        // 00000000C510: 8C020302
	s_and_b32 s2, exec_lo, s2                                  // 00000000C514: 8B02027E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000C518: BF870499
	s_or_b32 s15, s2, s15                                      // 00000000C51C: 8C0F0F02
	s_and_not1_b32 exec_lo, exec_lo, s15                       // 00000000C520: 917E0F7E
	s_cbranch_execnz 65453                                     // 00000000C524: BFA6FFAD <__ockl_dm_alloc+0x50dc>
	s_or_b32 exec_lo, exec_lo, s15                             // 00000000C528: 8C7E0F7E
	v_cmp_ne_u64_e64 s2, 0, v[2:3]                             // 00000000C52C: D45D0002 00020480
	s_and_saveexec_b32 s3, vcc_lo                              // 00000000C534: BE83206A
	s_cbranch_execz 17                                         // 00000000C538: BFA50011 <__ockl_dm_alloc+0x5280>
	s_mov_b32 s6, exec_lo                                      // 00000000C53C: BE86007E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C540: BF870099
	v_mbcnt_lo_u32_b32 v0, s6, 0                               // 00000000C544: D71F0000 00010006
	v_cmp_eq_u32_e32 vcc_lo, 0, v0                             // 00000000C54C: 7C940080
	s_and_b32 s7, exec_lo, vcc_lo                              // 00000000C550: 8B076A7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000C554: BF870009
	s_mov_b32 exec_lo, s7                                      // 00000000C558: BEFE0007
	s_cbranch_execz 8                                          // 00000000C55C: BFA50008 <__ockl_dm_alloc+0x5280>
	s_bcnt1_i32_b32 s2, s2                                     // 00000000C560: BE821802
	s_bcnt1_i32_b32 s6, s6                                     // 00000000C564: BE861806
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000C568: BF870499
	s_mul_i32 s2, s2, s6                                       // 00000000C56C: 96020602
	v_mov_b32_e32 v0, s2                                       // 00000000C570: 7E000202
	global_atomic_add_u32 v4, v0, s[4:5] offset:16 scope:SCOPE_DEV// 00000000C574: EE0D4004 00080000 00001004
	s_wait_xcnt 0x0                                            // 00000000C580: BFC50000
	s_or_b32 exec_lo, exec_lo, s3                              // 00000000C584: 8C7E037E
	v_mov_b64_e32 v[0:1], 0                                    // 00000000C588: 7E003A80
	v_mov_b32_e32 v5, 1                                        // 00000000C58C: 7E0A0281
	s_mov_b32 s2, -1                                           // 00000000C590: BE8200C1
	s_mov_b32 s3, exec_lo                                      // 00000000C594: BE83007E
	v_cmpx_ne_u64_e32 0, v[2:3]                                // 00000000C598: 7DBA0480
	v_mov_b64_e32 v[0:1], v[2:3]                               // 00000000C59C: 7E003B02
	v_dual_mov_b32 v5, 0 :: v_dual_mov_b32 v85, 0              // 00000000C5A0: CF208080 00000080 55000005
	s_xor_b32 s2, exec_lo, -1                                  // 00000000C5AC: 8D02C17E
	s_or_b32 exec_lo, exec_lo, s3                              // 00000000C5B0: 8C7E037E
	s_branch 4                                                 // 00000000C5B4: BFA00004 <__ockl_dm_alloc+0x52c8>
	v_dual_mov_b32 v5, 0 :: v_dual_mov_b32 v85, 0              // 00000000C5B8: CF208080 00000080 55000005
	s_mov_b32 s2, 0                                            // 00000000C5C4: BE820080
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000C5C8: BF870009
	s_and_b32 s2, s2, exec_lo                                  // 00000000C5CC: 8B027E02
	s_or_b32 exec_lo, exec_lo, s40                             // 00000000C5D0: 8C7E287E
	v_cndmask_b32_e64 v2, 0, 1, s2                             // 00000000C5D4: D5010002 00090280
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000C5DC: BF870001
	v_cmp_ne_u32_e32 vcc_lo, 0, v2                             // 00000000C5E0: 7C9A0480
	s_cbranch_vccnz 60336                                      // 00000000C5E4: BFA4EBB0 <__ockl_dm_alloc+0x1a8>
	s_or_b32 exec_lo, exec_lo, s29                             // 00000000C5E8: 8C7E1D7E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C5EC: BF870099
	s_or_b32 exec_lo, exec_lo, s28                             // 00000000C5F0: 8C7E1C7E
	v_cmp_ne_u32_e32 vcc_lo, 0, v85                            // 00000000C5F4: 7C9AAA80
	s_cbranch_vccnz 60318                                      // 00000000C5F8: BFA4EB9E <__ockl_dm_alloc+0x174>
	s_and_not1_saveexec_b32 s6, s27                            // 00000000C5FC: BE86301B
	s_cbranch_execz 391                                        // 00000000C600: BFA50187 <__ockl_dm_alloc+0x5920>
	s_load_b64 s[2:3], s[8:9], 0x50                            // 00000000C604: F4002084 F8000050
	v_readfirstlane_b32 s0, v82                                // 00000000C60C: 7E000552
	v_mov_b64_e32 v[0:1], 0                                    // 00000000C610: 7E003A80
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000C614: BF870002
	v_cmp_eq_u32_e64 s0, s0, v82                               // 00000000C618: D44A0000 0002A400
	s_and_saveexec_b32 s1, s0                                  // 00000000C620: BE812000
	s_cbranch_execz 80                                         // 00000000C624: BFA50050 <__ockl_dm_alloc+0x5468>
	v_mov_b32_e32 v4, 0                                        // 00000000C628: 7E080280
	s_mov_b32 s4, exec_lo                                      // 00000000C62C: BE84007E
	s_wait_kmcnt 0x0                                           // 00000000C630: BFC70000
	global_load_b64 v[8:9], v4, s[2:3] offset:24 scope:SCOPE_SYS// 00000000C634: EE054002 000C0008 00001804
	s_wait_loadcnt 0x0                                         // 00000000C640: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000C644: EE0AC07C 000C0000 00000000
	s_clause 0x1                                               // 00000000C650: BF850001
	global_load_b64 v[0:1], v4, s[2:3] offset:40               // 00000000C654: EE054002 00000000 00002804
	global_load_b64 v[6:7], v4, s[2:3]                         // 00000000C660: EE054002 00000006 00000004
	s_wait_loadcnt 0x1                                         // 00000000C66C: BFC00001
	v_and_b32_e32 v0, v0, v8                                   // 00000000C670: 36001100
	v_and_b32_e32 v1, v1, v9                                   // 00000000C674: 36021301
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000C678: BF8700A1
	v_mul_u64_e32 v[0:1], 24, v[0:1]                           // 00000000C67C: 54000098
	s_wait_loadcnt 0x0                                         // 00000000C680: BFC00000
	v_add_nc_u64_e32 v[0:1], v[6:7], v[0:1]                    // 00000000C684: 50000106
	global_load_b64 v[6:7], v[0:1], off scope:SCOPE_SYS        // 00000000C688: EE05407C 000C0006 00000000
	s_wait_xcnt 0x0                                            // 00000000C694: BFC50000
	s_wait_loadcnt 0x0                                         // 00000000C698: BFC00000
	global_atomic_cmpswap_b64 v[0:1], v4, v[6:9], s[2:3] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000C69C: EE108002 031C0000 00001804
	s_wait_loadcnt 0x0                                         // 00000000C6A8: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000C6AC: EE0AC07C 000C0000 00000000
	s_wait_xcnt 0x0                                            // 00000000C6B8: BFC50000
	v_cmpx_ne_u64_e64 v[0:1], v[8:9]                           // 00000000C6BC: D4DD007E 00021100
	s_cbranch_execz 38                                         // 00000000C6C4: BFA50026 <__ockl_dm_alloc+0x5460>
	s_mov_b32 s5, 0                                            // 00000000C6C8: BE850080
	s_sleep 1                                                  // 00000000C6CC: BF830001
	s_clause 0x1                                               // 00000000C6D0: BF850001
	global_load_b64 v[6:7], v4, s[2:3] offset:40               // 00000000C6D4: EE054002 00000006 00002804
	global_load_b64 v[10:11], v4, s[2:3]                       // 00000000C6E0: EE054002 0000000A 00000004
	v_mov_b64_e32 v[8:9], v[0:1]                               // 00000000C6EC: 7E103B00
	s_wait_loadcnt 0x1                                         // 00000000C6F0: BFC00001
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000C6F4: BF870111
	v_and_b32_e32 v0, v6, v8                                   // 00000000C6F8: 36001106
	v_and_b32_e32 v5, v7, v9                                   // 00000000C6FC: 360A1307
	s_wait_loadcnt 0x0                                         // 00000000C700: BFC00000
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C704: BF870092
	v_mad_nc_u64_u32 v[0:1], v0, 24, v[10:11]                  // 00000000C708: D6FA0000 04293100
	v_mad_u32 v1, v5, 24, v1                                   // 00000000C710: D6350001 04053105
	global_load_b64 v[6:7], v[0:1], off scope:SCOPE_SYS        // 00000000C718: EE05407C 000C0006 00000000
	s_wait_xcnt 0x0                                            // 00000000C724: BFC50000
	s_wait_loadcnt 0x0                                         // 00000000C728: BFC00000
	global_atomic_cmpswap_b64 v[0:1], v4, v[6:9], s[2:3] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000C72C: EE108002 031C0000 00001804
	s_wait_loadcnt 0x0                                         // 00000000C738: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000C73C: EE0AC07C 000C0000 00000000
	v_cmp_eq_u64_e32 vcc_lo, v[0:1], v[8:9]                    // 00000000C748: 7CB41100
	s_or_b32 s5, vcc_lo, s5                                    // 00000000C74C: 8C05056A
	s_wait_xcnt 0x0                                            // 00000000C750: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s5                        // 00000000C754: 917E057E
	s_cbranch_execnz 65500                                     // 00000000C758: BFA6FFDC <__ockl_dm_alloc+0x53cc>
	s_or_b32 exec_lo, exec_lo, s5                              // 00000000C75C: 8C7E057E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000C760: BF870009
	s_or_b32 exec_lo, exec_lo, s4                              // 00000000C764: 8C7E047E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000C768: BF870009
	s_or_b32 exec_lo, exec_lo, s1                              // 00000000C76C: 8C7E017E
	v_readfirstlane_b32 s4, v0                                 // 00000000C770: 7E080500
	v_mov_b32_e32 v5, 0                                        // 00000000C774: 7E0A0280
	v_readfirstlane_b32 s5, v1                                 // 00000000C778: 7E0A0501
	s_mov_b32 s1, exec_lo                                      // 00000000C77C: BE81007E
	s_wait_kmcnt 0x0                                           // 00000000C780: BFC70000
	s_clause 0x1                                               // 00000000C784: BF850001
	global_load_b64 v[6:7], v5, s[2:3] offset:40               // 00000000C788: EE054002 00000006 00002805
	global_load_b128 v[8:11], v5, s[2:3]                       // 00000000C794: EE05C002 00000008 00000005
	s_wait_loadcnt 0x1                                         // 00000000C7A0: BFC00001
	v_and_b32_e32 v0, s4, v6                                   // 00000000C7A4: 36000C04
	v_and_b32_e32 v1, s5, v7                                   // 00000000C7A8: 36020E05
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000C7AC: BF8700A1
	v_mul_u64_e32 v[6:7], 24, v[0:1]                           // 00000000C7B0: 540C0098
	s_wait_loadcnt 0x0                                         // 00000000C7B4: BFC00000
	v_add_nc_u64_e32 v[12:13], v[8:9], v[6:7]                  // 00000000C7B8: 50180D08
	s_wait_xcnt 0x0                                            // 00000000C7BC: BFC50000
	s_and_saveexec_b32 s7, s0                                  // 00000000C7C0: BE872000
	s_cbranch_execz 7                                          // 00000000C7C4: BFA50007 <__ockl_dm_alloc+0x54e4>
	v_mov_b64_e32 v[6:7], lit64(0x100000003)                   // 00000000C7C8: 7E0C3AFE 00000003 00000001
	v_mov_b32_e32 v4, s1                                       // 00000000C7D4: 7E080201
	global_store_b128 v[12:13], v[4:7], off offset:8           // 00000000C7D8: EE07407C 02000000 0000080C
	s_wait_xcnt 0x0                                            // 00000000C7E4: BFC50000
	s_or_b32 exec_lo, exec_lo, s7                              // 00000000C7E8: 8C7E077E
	v_lshlrev_b64_e32 v[0:1], 12, v[0:1]                       // 00000000C7EC: 3E00008C
	s_mov_b32 s12, 0                                           // 00000000C7F0: BE8C0080
	v_lshlrev_b32_e32 v4, 6, v82                               // 00000000C7F4: 3008A486
	s_mov_b32 s14, s12                                         // 00000000C7F8: BE8E000C
	s_mov_b32 s15, s12                                         // 00000000C7FC: BE8F000C
	s_mov_b32 s13, s12                                         // 00000000C800: BE8D000C
	v_mov_b64_e32 v[16:17], s[14:15]                           // 00000000C804: 7E203A0E
	v_add_nc_u64_e32 v[6:7], v[10:11], v[0:1]                  // 00000000C808: 500C010A
	v_mov_b64_e32 v[14:15], s[12:13]                           // 00000000C80C: 7E1C3A0C
	v_dual_mov_b32 v0, v5 :: v_dual_mov_b32 v1, v5             // 00000000C810: CA100105 00000105
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000C818: BF870213
	v_readfirstlane_b32 s10, v6                                // 00000000C81C: 7E140506
	v_readfirstlane_b32 s11, v7                                // 00000000C820: 7E160507
	s_clause 0x3                                               // 00000000C824: BF850003
	global_store_b128 v4, v[0:3], s[10:11]                     // 00000000C828: EE07400A 00000000 00000004
	global_store_b128 v4, v[14:17], s[10:11] offset:16         // 00000000C834: EE07400A 07000000 00001004
	global_store_b128 v4, v[14:17], s[10:11] offset:32         // 00000000C840: EE07400A 07000000 00002004
	global_store_b128 v4, v[14:17], s[10:11] offset:48         // 00000000C84C: EE07400A 07000000 00003004
	s_wait_xcnt 0x0                                            // 00000000C858: BFC50000
	s_and_saveexec_b32 s1, s0                                  // 00000000C85C: BE812000
	s_cbranch_execz 104                                        // 00000000C860: BFA50068 <__ockl_dm_alloc+0x5704>
	v_dual_mov_b32 v10, 0 :: v_dual_mov_b32 v15, s5            // 00000000C864: CA100080 0A0E0005
	s_mov_b32 s7, exec_lo                                      // 00000000C86C: BE87007E
	s_clause 0x1                                               // 00000000C870: BF850001
	global_load_b64 v[16:17], v10, s[2:3] offset:32 scope:SCOPE_SYS// 00000000C874: EE054002 000C0010 0000200A
	global_load_b64 v[0:1], v10, s[2:3] offset:40              // 00000000C880: EE054002 00000000 0000280A
	s_wait_loadcnt 0x0                                         // 00000000C88C: BFC00000
	v_dual_mov_b32 v14, s4 :: v_dual_bitop2_b32 v1, s5, v1 bitop3:0x40// 00000000C890: CF212004 00000005 0140010E
	v_and_b32_e32 v0, s4, v0                                   // 00000000C89C: 36000004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000C8A0: BF870091
	v_mul_u64_e32 v[0:1], 24, v[0:1]                           // 00000000C8A4: 54000098
	v_add_nc_u64_e32 v[8:9], v[8:9], v[0:1]                    // 00000000C8A8: 50100108
	global_store_b64 v[8:9], v[16:17], off                     // 00000000C8AC: EE06C07C 08000000 00000008
	global_wb scope:SCOPE_SYS                                  // 00000000C8B8: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000C8C4: BFC10000
	s_wait_xcnt 0x0                                            // 00000000C8C8: BFC50000
	global_atomic_cmpswap_b64 v[2:3], v10, v[14:17], s[2:3] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000C8CC: EE108002 071C0002 0000200A
	s_wait_loadcnt 0x0                                         // 00000000C8D8: BFC00000
	v_cmpx_ne_u64_e64 v[2:3], v[16:17]                         // 00000000C8DC: D4DD007E 00022102
	s_cbranch_execz 22                                         // 00000000C8E4: BFA50016 <__ockl_dm_alloc+0x5640>
	s_mov_b32 s10, 0                                           // 00000000C8E8: BE8A0080
	v_dual_mov_b32 v0, s4 :: v_dual_mov_b32 v1, s5             // 00000000C8EC: CA100004 00000005
	s_sleep 1                                                  // 00000000C8F4: BF830001
	global_store_b64 v[8:9], v[2:3], off                       // 00000000C8F8: EE06C07C 01000000 00000008
	global_wb scope:SCOPE_SYS                                  // 00000000C904: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000C910: BFC10000
	s_wait_xcnt 0x0                                            // 00000000C914: BFC50000
	global_atomic_cmpswap_b64 v[0:1], v10, v[0:3], s[2:3] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000C918: EE108002 001C0000 0000200A
	s_wait_loadcnt 0x0                                         // 00000000C924: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[0:1], v[2:3]                    // 00000000C928: 7CB40500
	v_mov_b64_e32 v[2:3], v[0:1]                               // 00000000C92C: 7E043B00
	s_or_b32 s10, vcc_lo, s10                                  // 00000000C930: 8C0A0A6A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000C934: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s10                       // 00000000C938: 917E0A7E
	s_cbranch_execnz 65515                                     // 00000000C93C: BFA6FFEB <__ockl_dm_alloc+0x55ec>
	s_or_b32 exec_lo, exec_lo, s7                              // 00000000C940: 8C7E077E
	v_mov_b32_e32 v3, 0                                        // 00000000C944: 7E060280
	s_mov_b32 s10, exec_lo                                     // 00000000C948: BE8A007E
	s_mov_b32 s7, exec_lo                                      // 00000000C94C: BE87007E
	v_mbcnt_lo_u32_b32 v2, s10, 0                              // 00000000C950: D71F0002 0001000A
	global_load_b64 v[0:1], v3, s[2:3] offset:16               // 00000000C958: EE054002 00000000 00001003
	s_wait_xcnt 0x0                                            // 00000000C964: BFC50000
	v_cmpx_eq_u32_e32 0, v2                                    // 00000000C968: 7D940480
	s_cbranch_execz 11                                         // 00000000C96C: BFA5000B <__ockl_dm_alloc+0x569c>
	s_bcnt1_i32_b32 s10, s10                                   // 00000000C970: BE8A180A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000C974: BF870009
	v_mov_b32_e32 v2, s10                                      // 00000000C978: 7E04020A
	global_wb scope:SCOPE_SYS                                  // 00000000C97C: EE0B007C 000C0000 00000000
	s_wait_loadcnt 0x0                                         // 00000000C988: BFC00000
	s_wait_storecnt 0x0                                        // 00000000C98C: BFC10000
	global_atomic_add_u64 v[0:1], v[2:3], off offset:8 scope:SCOPE_SYS// 00000000C990: EE10C07C 010C0000 00000800
	s_wait_xcnt 0x0                                            // 00000000C99C: BFC50000
	s_or_b32 exec_lo, exec_lo, s7                              // 00000000C9A0: 8C7E077E
	s_wait_loadcnt 0x0                                         // 00000000C9A4: BFC00000
	global_load_b64 v[2:3], v[0:1], off offset:16              // 00000000C9A8: EE05407C 00000002 00001000
	s_wait_loadcnt 0x0                                         // 00000000C9B4: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, 0, v[2:3]                         // 00000000C9B8: 7CB40480
	s_cbranch_vccnz 17                                         // 00000000C9BC: BFA40011 <__ockl_dm_alloc+0x5704>
	global_load_b32 v0, v[0:1], off offset:24                  // 00000000C9C0: EE05007C 00000000 00001800
	s_wait_xcnt 0x0                                            // 00000000C9CC: BFC50000
	v_mov_b32_e32 v1, 0                                        // 00000000C9D0: 7E020280
	s_wait_loadcnt 0x0                                         // 00000000C9D4: BFC00000
	v_readfirstlane_b32 s7, v0                                 // 00000000C9D8: 7E0E0500
	global_wb scope:SCOPE_SYS                                  // 00000000C9DC: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000C9E8: BFC10000
	global_store_b64 v[2:3], v[0:1], off scope:SCOPE_SYS       // 00000000C9EC: EE06C07C 000C0000 00000002
	s_and_b32 m0, s7, 0xffffff                                 // 00000000C9F8: 8B7DFF07 00FFFFFF
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 00000000CA00: BFB60001
	s_wait_xcnt 0x0                                            // 00000000CA04: BFC50000
	s_or_b32 exec_lo, exec_lo, s1                              // 00000000CA08: 8C7E017E
	v_add_nc_u64_e32 v[0:1], v[6:7], v[4:5]                    // 00000000CA0C: 50000906
	v_mov_b32_e32 v2, 1                                        // 00000000CA10: 7E040281
	s_and_saveexec_b32 s1, s0                                  // 00000000CA14: BE812000
	s_cbranch_execz 8                                          // 00000000CA18: BFA50008 <__ockl_dm_alloc+0x573c>
	global_load_b32 v2, v[12:13], off offset:20 scope:SCOPE_SYS// 00000000CA1C: EE05007C 000C0002 0000140C
	s_wait_loadcnt 0x0                                         // 00000000CA28: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000CA2C: EE0AC07C 000C0000 00000000
	v_and_b32_e32 v2, 1, v2                                    // 00000000CA38: 36040481
	s_wait_xcnt 0x0                                            // 00000000CA3C: BFC50000
	s_or_b32 exec_lo, exec_lo, s1                              // 00000000CA40: 8C7E017E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000CA44: BF870001
	v_readfirstlane_b32 s1, v2                                 // 00000000CA48: 7E020502
	s_cmp_eq_u32 s1, 0                                         // 00000000CA4C: BF068001
	s_cbranch_scc1 3                                           // 00000000CA50: BFA20003 <__ockl_dm_alloc+0x5760>
	s_mov_b32 s1, 0                                            // 00000000CA54: BE810080
	s_sleep 1                                                  // 00000000CA58: BF830001
	s_branch 1                                                 // 00000000CA5C: BFA00001 <__ockl_dm_alloc+0x5764>
	s_mov_b32 s1, -1                                           // 00000000CA60: BE8100C1
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000CA64: BF870009
	s_and_not1_b32 vcc_lo, exec_lo, s1                         // 00000000CA68: 916A017E
	s_cbranch_vccnz 65512                                      // 00000000CA6C: BFA4FFE8 <__ockl_dm_alloc+0x5710>
	global_load_b64 v[0:1], v[0:1], off                        // 00000000CA70: EE05407C 00000000 00000000
	s_wait_xcnt 0x0                                            // 00000000CA7C: BFC50000
	s_and_saveexec_b32 s7, s0                                  // 00000000CA80: BE872000
	s_cbranch_execz 63                                         // 00000000CA84: BFA5003F <__ockl_dm_alloc+0x5884>
	v_mov_b32_e32 v8, 0                                        // 00000000CA88: 7E100280
	s_clause 0x2                                               // 00000000CA8C: BF850002
	global_load_b64 v[2:3], v8, s[2:3] offset:40               // 00000000CA90: EE054002 00000002 00002808
	global_load_b64 v[12:13], v8, s[2:3] offset:24 scope:SCOPE_SYS// 00000000CA9C: EE054002 000C000C 00001808
	global_load_b64 v[4:5], v8, s[2:3]                         // 00000000CAA8: EE054002 00000004 00000008
	s_wait_loadcnt 0x2                                         // 00000000CAB4: BFC00002
	v_readfirstlane_b32 s10, v2                                // 00000000CAB8: 7E140502
	v_readfirstlane_b32 s11, v3                                // 00000000CABC: 7E160503
	s_add_nc_u64 s[0:1], s[10:11], 1                           // 00000000CAC0: A980810A
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000CAC4: BF870499
	s_add_nc_u64 s[4:5], s[0:1], s[4:5]                        // 00000000CAC8: A9840400
	s_cmp_eq_u64 s[4:5], 0                                     // 00000000CACC: BF108004
	s_cselect_b32 s1, s1, s5                                   // 00000000CAD0: 98010501
	s_cselect_b32 s0, s0, s4                                   // 00000000CAD4: 98000400
	v_mov_b32_e32 v11, s1                                      // 00000000CAD8: 7E160201
	s_and_b64 s[4:5], s[0:1], s[10:11]                         // 00000000CADC: 8B840A00
	v_mov_b32_e32 v10, s0                                      // 00000000CAE0: 7E140200
	s_mul_u64 s[4:5], s[4:5], 24                               // 00000000CAE4: AA849804
	s_wait_loadcnt 0x0                                         // 00000000CAE8: BFC00000
	v_add_nc_u64_e32 v[6:7], s[4:5], v[4:5]                    // 00000000CAEC: 500C0804
	global_store_b64 v[6:7], v[12:13], off                     // 00000000CAF0: EE06C07C 06000000 00000006
	global_wb scope:SCOPE_SYS                                  // 00000000CAFC: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000CB08: BFC10000
	s_wait_xcnt 0x0                                            // 00000000CB0C: BFC50000
	global_atomic_cmpswap_b64 v[4:5], v8, v[10:13], s[2:3] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000CB10: EE108002 051C0004 00001808
	s_wait_loadcnt 0x0                                         // 00000000CB1C: BFC00000
	v_cmp_ne_u64_e32 vcc_lo, v[4:5], v[12:13]                  // 00000000CB20: 7CBA1904
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 00000000CB24: 8B7E6A7E
	s_cbranch_execz 22                                         // 00000000CB28: BFA50016 <__ockl_dm_alloc+0x5884>
	s_mov_b32 s4, 0                                            // 00000000CB2C: BE840080
	v_dual_mov_b32 v2, s0 :: v_dual_mov_b32 v3, s1             // 00000000CB30: CA100000 02020001
	s_sleep 1                                                  // 00000000CB38: BF830001
	global_store_b64 v[6:7], v[4:5], off                       // 00000000CB3C: EE06C07C 02000000 00000006
	global_wb scope:SCOPE_SYS                                  // 00000000CB48: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000CB54: BFC10000
	s_wait_xcnt 0x0                                            // 00000000CB58: BFC50000
	global_atomic_cmpswap_b64 v[2:3], v8, v[2:5], s[2:3] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000CB5C: EE108002 011C0002 00001808
	s_wait_loadcnt 0x0                                         // 00000000CB68: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[2:3], v[4:5]                    // 00000000CB6C: 7CB40902
	v_mov_b64_e32 v[4:5], v[2:3]                               // 00000000CB70: 7E083B02
	s_or_b32 s4, vcc_lo, s4                                    // 00000000CB74: 8C04046A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000CB78: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s4                        // 00000000CB7C: 917E047E
	s_cbranch_execnz 65515                                     // 00000000CB80: BFA6FFEB <__ockl_dm_alloc+0x5830>
	s_or_b32 exec_lo, exec_lo, s7                              // 00000000CB84: 8C7E077E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000CB88: BF870009
	s_mov_b32 s0, exec_lo                                      // 00000000CB8C: BE80007E
	s_wait_loadcnt 0x0                                         // 00000000CB90: BFC00000
	v_cmpx_ne_u64_e32 0, v[0:1]                                // 00000000CB94: 7DBA0080
	s_cbranch_execz 31                                         // 00000000CB98: BFA5001F <__ockl_dm_alloc+0x5918>
	s_mov_b32 s1, exec_lo                                      // 00000000CB9C: BE81007E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CBA0: BF870099
	v_mbcnt_lo_u32_b32 v2, s1, 0                               // 00000000CBA4: D71F0002 00010001
	v_cmp_eq_u32_e32 vcc_lo, 0, v2                             // 00000000CBAC: 7C940480
	s_and_b32 s2, exec_lo, vcc_lo                              // 00000000CBB0: 8B026A7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000CBB4: BF870009
	s_mov_b32 exec_lo, s2                                      // 00000000CBB8: BEFE0002
	s_cbranch_execz 22                                         // 00000000CBBC: BFA50016 <__ockl_dm_alloc+0x5918>
	s_mov_b32 s2, exec_lo                                      // 00000000CBC0: BE82007E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CBC4: BF870099
	v_mbcnt_lo_u32_b32 v2, s2, 0                               // 00000000CBC8: D71F0002 00010002
	v_cmp_eq_u32_e32 vcc_lo, 0, v2                             // 00000000CBD0: 7C940480
	s_and_b32 s3, exec_lo, vcc_lo                              // 00000000CBD4: 8B036A7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000CBD8: BF870009
	s_mov_b32 exec_lo, s3                                      // 00000000CBDC: BEFE0003
	s_cbranch_execz 13                                         // 00000000CBE0: BFA5000D <__ockl_dm_alloc+0x5918>
	s_load_b64 s[4:5], s[8:9], 0x60                            // 00000000CBE4: F4002104 F8000060
	s_bcnt1_i32_b32 s1, s1                                     // 00000000CBEC: BE811801
	s_bcnt1_i32_b32 s2, s2                                     // 00000000CBF0: BE821802
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000CBF4: BF870499
	s_mul_i32 s1, s1, s2                                       // 00000000CBF8: 96010201
	v_dual_mov_b32 v3, 0 :: v_dual_mov_b32 v2, s1              // 00000000CBFC: CA100080 03020001
	s_wait_xcnt 0x0                                            // 00000000CC04: BFC50000
	s_wait_kmcnt 0x0                                           // 00000000CC08: BFC70000
	global_atomic_add_u64 v3, v[2:3], s[4:5] offset:108680 scope:SCOPE_DEV// 00000000CC0C: EE10C004 01080000 01A88803
	s_wait_xcnt 0x0                                            // 00000000CC18: BFC50000
	s_or_b32 exec_lo, exec_lo, s0                              // 00000000CC1C: 8C7E007E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000CC20: BF870009
	s_or_b32 exec_lo, exec_lo, s6                              // 00000000CC24: 8C7E067E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000CC28: BF870009
	s_or_b32 exec_lo, exec_lo, s26                             // 00000000CC2C: 8C7E1A7E
	s_wait_loadcnt 0x0                                         // 00000000CC30: BFC00000
	s_wait_kmcnt 0x0                                           // 00000000CC34: BFC70000
	s_set_pc_i64 s[30:31]                                      // 00000000CC38: BE80481E

000000000000cc3c <__ockl_dm_dealloc>:
	s_wait_loadcnt_dscnt 0x0                                   // 00000000CC3C: BFC80000
	s_wait_kmcnt 0x0                                           // 00000000CC40: BFC70000
	v_and_b32_e32 v2, 0xfff, v0                                // 00000000CC44: 360400FF 00000FFF
	v_mov_b32_e32 v3, 0                                        // 00000000CC4C: 7E060280
	s_mov_b32 s0, exec_lo                                      // 00000000CC50: BE80007E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000CC54: BF870001
	v_cmpx_ne_u64_e32 0, v[2:3]                                // 00000000CC58: 7DBA0480
	s_xor_b32 s4, exec_lo, s0                                  // 00000000CC5C: 8D04007E
	s_cbranch_execz 181                                        // 00000000CC60: BFA500B5 <__ockl_dm_dealloc+0x2fc>
	v_and_b32_e32 v4, 0xffe00000, v0                           // 00000000CC64: 360800FF FFE00000
	v_mov_b32_e32 v5, v1                                       // 00000000CC6C: 7E0A0301
	s_load_b64 s[0:1], s[8:9], 0x60                            // 00000000CC70: F4002004 F8000060
	v_and_b32_e32 v17, 0x1fffff, v0                            // 00000000CC78: 362200FF 001FFFFF
	v_mov_b32_e32 v15, v3                                      // 00000000CC80: 7E1E0303
	global_load_b64 v[6:7], v[4:5], off                        // 00000000CC84: EE05407C 00000006 00000004
	s_wait_loadcnt 0x0                                         // 00000000CC90: BFC00000
	v_lshrrev_b32_e32 v1, 1, v6                                // 00000000CC94: 32020C81
	v_bfe_i32 v2, v6, 0, 1                                     // 00000000CC98: D6110002 02050106
	s_wait_kmcnt 0x0                                           // 00000000CCA0: BFC70000
	v_mad_nc_u64_u32 v[12:13], 0x1800, v6, s[0:1]              // 00000000CCA4: D6FA000C 00020CFF 00001800
	s_get_pc_i64 s[0:1]                                        // 00000000CCB0: BE804700
	s_add_nc_u64 s[0:1], s[0:1], lit64(0xffffffffffff410c)     // 00000000CCB4: A980FE00 FFFF410C FFFFFFFF
	v_and_b32_e32 v18, 0xff, v7                                // 00000000CCC0: 36240EFF 000000FF
	v_add_nc_u32_e32 v1, 4, v1                                 // 00000000CCC8: 4A020284
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CCCC: BF870091
	v_lshlrev_b32_e64 v1, v1, 1                                // 00000000CCD0: D5180001 00010301
	v_lshrrev_b32_e32 v8, 1, v1                                // 00000000CCD8: 32100281
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000CCDC: BF870121
	v_and_b32_e32 v2, v2, v8                                   // 00000000CCE0: 36041102
	v_add_nc_u32_e32 v8, 0xffffff00, v7                        // 00000000CCE4: 4A100EFF FFFFFF00
	v_add_nc_u32_e32 v16, v2, v1                               // 00000000CCEC: 4A200302
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000CCF0: BF870121
	v_cvt_f32_u32_e32 v1, v16                                  // 00000000CCF4: 7E020D10
	v_sub_nc_u32_e32 v2, 0, v16                                // 00000000CCF8: 4C042080
	v_rcp_iflag_f32_e32 v1, v1                                 // 00000000CCFC: 7E025701
	v_nop                                                      // 00000000CD00: 7E000000
	s_delay_alu instid0(TRANS32_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CD04: BF870095
	v_mul_f32_e32 v1, 0x4f7ffffe, v1                           // 00000000CD08: 100202FF 4F7FFFFE
	v_cvt_u32_f32_e32 v1, v1                                   // 00000000CD10: 7E020F01
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CD14: BF870091
	v_mul_lo_u32 v2, v2, v1                                    // 00000000CD18: D72C0002 00020302
	v_mul_hi_u32 v14, v1, v2                                   // 00000000CD20: D72D000E 00020501
	v_lshrrev_b32_e32 v2, 8, v8                                // 00000000CD28: 32041088
	v_mad_nc_u64_u32 v[8:9], v6, 28, s[0:1]                    // 00000000CD2C: D6FA0008 00013906
	v_cmp_lt_u32_e64 s0, 0xff, v7                              // 00000000CD34: D4490000 00020EFF 000000FF
	s_delay_alu instid0(VALU_DEP_4) | instskip(NEXT) | instid1(VALU_DEP_4)// 00000000CD40: BF870214
	v_add_nc_u32_e32 v14, v1, v14                              // 00000000CD44: 4A1C1D01
	v_mad_nc_u64_u32 v[10:11], v2, 24, v[12:13]                // 00000000CD48: D6FA000A 04313102
	v_add_nc_u64_e32 v[12:13], 0x2800, v[12:13]                // 00000000CD50: 501818FF 00002800
	v_mov_b32_e32 v2, 1                                        // 00000000CD58: 7E040281
	v_mov_b32_e32 v0, 0                                        // 00000000CD5C: 7E000280
	s_and_not1_b32 s5, s5, exec_lo                             // 00000000CD60: 91057E05
	s_mov_b32 s6, exec_lo                                      // 00000000CD64: BE86007E
	s_wait_xcnt 0x0                                            // 00000000CD68: BFC50000
	v_cmpx_ne_u32_e32 0, v2                                    // 00000000CD6C: 7D9A0480
	s_cbranch_execz 106                                        // 00000000CD70: BFA5006A <__ockl_dm_dealloc+0x2e0>
	v_readfirstlane_b32 s1, v6                                 // 00000000CD74: 7E020506
	v_readfirstlane_b32 s2, v7                                 // 00000000CD78: 7E040507
	v_mov_b32_e32 v0, 1                                        // 00000000CD7C: 7E000281
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000CD80: BF870193
	v_cmp_eq_u32_e32 vcc_lo, s1, v6                            // 00000000CD84: 7C940C01
	v_cmp_eq_u32_e64 s1, s2, v7                                // 00000000CD88: D44A0001 00020E02
	s_and_b32 s2, vcc_lo, s1                                   // 00000000CD90: 8B02016A
	s_mov_b32 s1, -1                                           // 00000000CD94: BE8100C1
	s_and_saveexec_b32 s7, s2                                  // 00000000CD98: BE872002
	s_cbranch_execz 90                                         // 00000000CD9C: BFA5005A <__ockl_dm_dealloc+0x2cc>
	s_mov_b32 s10, exec_lo                                     // 00000000CDA0: BE8A007E
	v_mov_b32_e32 v1, 0                                        // 00000000CDA4: 7E020280
	v_mbcnt_lo_u32_b32 v0, s10, 0                              // 00000000CDA8: D71F0000 0001000A
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000CDB0: BF870001
	v_cmp_eq_u32_e32 vcc_lo, 0, v0                             // 00000000CDB4: 7C940080
	v_mov_b32_e32 v0, 0                                        // 00000000CDB8: 7E000280
	s_and_saveexec_b32 s1, vcc_lo                              // 00000000CDBC: BE81206A
	s_cbranch_execz 14                                         // 00000000CDC0: BFA5000E <__ockl_dm_dealloc+0x1c0>
	v_mov_b64_e32 v[0:1], v[12:13]                             // 00000000CDC4: 7E003B0C
	v_mov_b32_e32 v2, v7                                       // 00000000CDC8: 7E040307
	s_and_saveexec_b32 s2, s0                                  // 00000000CDCC: BE822000
	s_cbranch_execz 4                                          // 00000000CDD0: BFA50004 <__ockl_dm_dealloc+0x1a8>
	global_load_b64 v[0:1], v[10:11], off offset:10240 scope:SCOPE_DEV// 00000000CDD4: EE05407C 00080000 0028000A
	v_mov_b32_e32 v2, v18                                      // 00000000CDE0: 7E040312
	s_wait_xcnt 0x0                                            // 00000000CDE4: BFC50000
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000CDE8: 8C7E027E
	s_wait_loadcnt 0x0                                         // 00000000CDEC: BFC00000
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000CDF0: BF870001
	v_mad_nc_u64_u32 v[0:1], v2, 24, v[0:1]                    // 00000000CDF4: D6FA0000 04013102
	s_or_b32 exec_lo, exec_lo, s1                              // 00000000CDFC: 8C7E017E
	global_load_b32 v2, v[8:9], off offset:12                  // 00000000CE00: EE05007C 00000002 00000C08
	v_readfirstlane_b32 s2, v0                                 // 00000000CE0C: 7E040500
	v_readfirstlane_b32 s3, v1                                 // 00000000CE10: 7E060501
	s_wait_loadcnt 0x0                                         // 00000000CE14: BFC00000
	v_sub_nc_u32_e32 v2, v17, v2                               // 00000000CE18: 4C040511
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CE1C: BF870091
	v_mul_u64_e32 v[20:21], v[2:3], v[14:15]                   // 00000000CE20: 54281D02
	v_mul_lo_u32 v19, v21, v16                                 // 00000000CE24: D72C0013 00022115
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CE2C: BF870091
	v_dual_sub_nc_u32 v2, v2, v19 :: v_dual_add_nc_u32 v19, 1, v21// 00000000CE30: CF510102 00130081 13001502
	v_cmp_ge_u32_e64 s1, v2, v16                               // 00000000CE3C: D44E0001 00022102
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CE44: BF870091
	v_dual_cndmask_b32 v19, v21, v19, s1 :: v_dual_sub_nc_u32 v20, v2, v16// 00000000CE48: CF254115 01130102 14001013
	v_dual_cndmask_b32 v2, v2, v20, s1 :: v_dual_add_nc_u32 v20, 1, v19// 00000000CE54: CF250102 01140081 14001302
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CE60: BF870091
	v_cmp_ge_u32_e64 s1, v2, v16                               // 00000000CE64: D44E0001 00022102
	v_cndmask_b32_e64 v19, v19, v20, s1                        // 00000000CE6C: D5010013 00062913
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 00000000CE74: BF870121
	v_lshrrev_b32_e32 v2, 3, v19                               // 00000000CE78: 32042683
	v_lshlrev_b32_e64 v19, v19, 1                              // 00000000CE7C: D5180013 00010313
	v_and_b32_e32 v2, 0x1ffffffc, v2                           // 00000000CE84: 360404FF 1FFFFFFC
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_3)// 00000000CE8C: BF870191
	v_add_nc_u64_e32 v[20:21], v[4:5], v[2:3]                  // 00000000CE90: 50280504
	v_not_b32_e32 v2, v19                                      // 00000000CE94: 7E046F13
	s_wait_xcnt 0x0                                            // 00000000CE98: BFC50000
	global_atomic_and_b32 v[20:21], v2, off offset:16 scope:SCOPE_DEV// 00000000CE9C: EE0F007C 01080000 00001014
	s_wait_xcnt 0x0                                            // 00000000CEA8: BFC50000
	s_and_saveexec_b32 s1, vcc_lo                              // 00000000CEAC: BE81206A
	s_cbranch_execz 17                                         // 00000000CEB0: BFA50011 <__ockl_dm_dealloc+0x2bc>
	s_mov_b32 s11, exec_lo                                     // 00000000CEB4: BE8B007E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CEB8: BF870099
	v_mbcnt_lo_u32_b32 v0, s11, 0                              // 00000000CEBC: D71F0000 0001000B
	v_cmp_eq_u32_e32 vcc_lo, 0, v0                             // 00000000CEC4: 7C940080
	s_and_b32 s12, exec_lo, vcc_lo                             // 00000000CEC8: 8B0C6A7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000CECC: BF870009
	s_mov_b32 exec_lo, s12                                     // 00000000CED0: BEFE000C
	s_cbranch_execz 8                                          // 00000000CED4: BFA50008 <__ockl_dm_dealloc+0x2bc>
	s_bcnt1_i32_b32 s10, s10                                   // 00000000CED8: BE8A180A
	s_bcnt1_i32_b32 s11, s11                                   // 00000000CEDC: BE8B180B
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000CEE0: BF870499
	s_mul_i32 s10, s10, s11                                    // 00000000CEE4: 960A0B0A
	v_mov_b32_e32 v0, s10                                      // 00000000CEE8: 7E00020A
	global_atomic_sub_u32 v3, v0, s[2:3] offset:16 scope:SCOPE_DEV// 00000000CEEC: EE0D8002 00080000 00001003
	s_wait_xcnt 0x0                                            // 00000000CEF8: BFC50000
	s_or_b32 exec_lo, exec_lo, s1                              // 00000000CEFC: 8C7E017E
	v_mov_b32_e32 v0, 0                                        // 00000000CF00: 7E000280
	s_xor_b32 s1, exec_lo, -1                                  // 00000000CF04: 8D01C17E
	s_or_b32 exec_lo, exec_lo, s7                              // 00000000CF08: 8C7E077E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 00000000CF0C: BF8704A9
	s_and_not1_b32 s2, s5, exec_lo                             // 00000000CF10: 91027E05
	s_and_b32 s1, s1, exec_lo                                  // 00000000CF14: 8B017E01
	s_or_b32 s5, s2, s1                                        // 00000000CF18: 8C050102
	s_or_b32 exec_lo, exec_lo, s6                              // 00000000CF1C: 8C7E067E
	v_cndmask_b32_e64 v1, 0, 1, s5                             // 00000000CF20: D5010001 00150280
	v_mov_b32_e32 v2, v0                                       // 00000000CF28: 7E040300
	s_delay_alu instid0(VALU_DEP_2)                            // 00000000CF2C: BF870002
	v_cmp_ne_u32_e32 vcc_lo, 0, v1                             // 00000000CF30: 7C9A0280
	s_cbranch_vccnz 65417                                      // 00000000CF34: BFA4FF89 <__ockl_dm_dealloc+0x120>
	s_and_not1_saveexec_b32 s6, s4                             // 00000000CF38: BE863004
	s_cbranch_execz 387                                        // 00000000CF3C: BFA50183 <__ockl_dm_dealloc+0x910>
	s_mov_b32 s7, exec_lo                                      // 00000000CF40: BE87007E
	v_cmpx_ne_u64_e32 0, v[0:1]                                // 00000000CF44: 7DBA0080
	s_cbranch_execz 382                                        // 00000000CF48: BFA5017E <__ockl_dm_dealloc+0x908>
	s_load_b64 s[2:3], s[8:9], 0x50                            // 00000000CF4C: F4002084 F8000050
	v_mbcnt_lo_u32_b32 v3, -1, 0                               // 00000000CF54: D71F0003 000100C1
	v_mov_b64_e32 v[8:9], 0                                    // 00000000CF5C: 7E103A80
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000CF60: BF870092
	v_readfirstlane_b32 s0, v3                                 // 00000000CF64: 7E000503
	v_cmp_eq_u32_e64 s0, s0, v3                                // 00000000CF68: D44A0000 00020600
	s_and_saveexec_b32 s1, s0                                  // 00000000CF70: BE812000
	s_cbranch_execz 80                                         // 00000000CF74: BFA50050 <__ockl_dm_dealloc+0x47c>
	v_mov_b32_e32 v2, 0                                        // 00000000CF78: 7E040280
	s_mov_b32 s4, exec_lo                                      // 00000000CF7C: BE84007E
	s_wait_kmcnt 0x0                                           // 00000000CF80: BFC70000
	global_load_b64 v[6:7], v2, s[2:3] offset:24 scope:SCOPE_SYS// 00000000CF84: EE054002 000C0006 00001802
	s_wait_loadcnt 0x0                                         // 00000000CF90: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000CF94: EE0AC07C 000C0000 00000000
	s_clause 0x1                                               // 00000000CFA0: BF850001
	global_load_b64 v[4:5], v2, s[2:3] offset:40               // 00000000CFA4: EE054002 00000004 00002802
	global_load_b64 v[8:9], v2, s[2:3]                         // 00000000CFB0: EE054002 00000008 00000002
	s_wait_loadcnt 0x1                                         // 00000000CFBC: BFC00001
	v_and_b32_e32 v4, v4, v6                                   // 00000000CFC0: 36080D04
	v_and_b32_e32 v5, v5, v7                                   // 00000000CFC4: 360A0F05
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000CFC8: BF8700A1
	v_mul_u64_e32 v[4:5], 24, v[4:5]                           // 00000000CFCC: 54080898
	s_wait_loadcnt 0x0                                         // 00000000CFD0: BFC00000
	v_add_nc_u64_e32 v[4:5], v[8:9], v[4:5]                    // 00000000CFD4: 50080908
	global_load_b64 v[4:5], v[4:5], off scope:SCOPE_SYS        // 00000000CFD8: EE05407C 000C0004 00000004
	s_wait_xcnt 0x0                                            // 00000000CFE4: BFC50000
	s_wait_loadcnt 0x0                                         // 00000000CFE8: BFC00000
	global_atomic_cmpswap_b64 v[8:9], v2, v[4:7], s[2:3] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000CFEC: EE108002 021C0008 00001802
	s_wait_loadcnt 0x0                                         // 00000000CFF8: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000CFFC: EE0AC07C 000C0000 00000000
	s_wait_xcnt 0x0                                            // 00000000D008: BFC50000
	v_cmpx_ne_u64_e64 v[8:9], v[6:7]                           // 00000000D00C: D4DD007E 00020D08
	s_cbranch_execz 38                                         // 00000000D014: BFA50026 <__ockl_dm_dealloc+0x474>
	s_mov_b32 s5, 0                                            // 00000000D018: BE850080
	s_sleep 1                                                  // 00000000D01C: BF830001
	s_clause 0x1                                               // 00000000D020: BF850001
	global_load_b64 v[4:5], v2, s[2:3] offset:40               // 00000000D024: EE054002 00000004 00002802
	global_load_b64 v[10:11], v2, s[2:3]                       // 00000000D030: EE054002 0000000A 00000002
	v_mov_b64_e32 v[6:7], v[8:9]                               // 00000000D03C: 7E0C3B08
	s_wait_loadcnt 0x1                                         // 00000000D040: BFC00001
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000D044: BF8700A1
	v_and_b32_e32 v4, v4, v6                                   // 00000000D048: 36080D04
	s_wait_loadcnt 0x0                                         // 00000000D04C: BFC00000
	v_mad_nc_u64_u32 v[8:9], v4, 24, v[10:11]                  // 00000000D050: D6FA0008 04293104
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D058: BF870093
	v_and_b32_e32 v4, v5, v7                                   // 00000000D05C: 36080F05
	v_mad_u32 v9, v4, 24, v9                                   // 00000000D060: D6350009 04253104
	global_load_b64 v[4:5], v[8:9], off scope:SCOPE_SYS        // 00000000D068: EE05407C 000C0004 00000008
	s_wait_xcnt 0x0                                            // 00000000D074: BFC50000
	s_wait_loadcnt 0x0                                         // 00000000D078: BFC00000
	global_atomic_cmpswap_b64 v[8:9], v2, v[4:7], s[2:3] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000D07C: EE108002 021C0008 00001802
	s_wait_loadcnt 0x0                                         // 00000000D088: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000D08C: EE0AC07C 000C0000 00000000
	v_cmp_eq_u64_e32 vcc_lo, v[8:9], v[6:7]                    // 00000000D098: 7CB40D08
	s_or_b32 s5, vcc_lo, s5                                    // 00000000D09C: 8C05056A
	s_wait_xcnt 0x0                                            // 00000000D0A0: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s5                        // 00000000D0A4: 917E057E
	s_cbranch_execnz 65500                                     // 00000000D0A8: BFA6FFDC <__ockl_dm_dealloc+0x3e0>
	s_or_b32 exec_lo, exec_lo, s5                              // 00000000D0AC: 8C7E057E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000D0B0: BF870009
	s_or_b32 exec_lo, exec_lo, s4                              // 00000000D0B4: 8C7E047E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000D0B8: BF870009
	s_or_b32 exec_lo, exec_lo, s1                              // 00000000D0BC: 8C7E017E
	v_readfirstlane_b32 s4, v8                                 // 00000000D0C0: 7E080508
	v_mov_b32_e32 v2, 0                                        // 00000000D0C4: 7E040280
	v_readfirstlane_b32 s5, v9                                 // 00000000D0C8: 7E0A0509
	s_mov_b32 s1, exec_lo                                      // 00000000D0CC: BE81007E
	s_wait_kmcnt 0x0                                           // 00000000D0D0: BFC70000
	s_clause 0x1                                               // 00000000D0D4: BF850001
	global_load_b64 v[10:11], v2, s[2:3] offset:40             // 00000000D0D8: EE054002 0000000A 00002802
	global_load_b128 v[4:7], v2, s[2:3]                        // 00000000D0E4: EE05C002 00000004 00000002
	s_wait_loadcnt 0x1                                         // 00000000D0F0: BFC00001
	v_and_b32_e32 v10, s4, v10                                 // 00000000D0F4: 36141404
	v_and_b32_e32 v11, s5, v11                                 // 00000000D0F8: 36161605
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000D0FC: BF8700A1
	v_mul_u64_e32 v[8:9], 24, v[10:11]                         // 00000000D100: 54101498
	s_wait_loadcnt 0x0                                         // 00000000D104: BFC00000
	v_add_nc_u64_e32 v[8:9], v[4:5], v[8:9]                    // 00000000D108: 50101104
	s_wait_xcnt 0x0                                            // 00000000D10C: BFC50000
	s_and_saveexec_b32 s10, s0                                 // 00000000D110: BE8A2000
	s_cbranch_execz 8                                          // 00000000D114: BFA50008 <__ockl_dm_dealloc+0x4fc>
	v_mov_b64_e32 v[14:15], lit64(0x100000003)                 // 00000000D118: 7E1C3AFE 00000003 00000001
	v_dual_mov_b32 v12, s1 :: v_dual_mov_b32 v13, v2           // 00000000D124: CA100001 0C0C0102
	global_store_b128 v[8:9], v[12:15], off offset:8           // 00000000D12C: EE07407C 06000000 00000808
	s_wait_xcnt 0x0                                            // 00000000D138: BFC50000
	s_or_b32 exec_lo, exec_lo, s10                             // 00000000D13C: 8C7E0A7E
	v_lshlrev_b64_e32 v[10:11], 12, v[10:11]                   // 00000000D140: 3E14148C
	s_mov_b32 s12, 0                                           // 00000000D144: BE8C0080
	v_dual_mov_b32 v3, v2 :: v_dual_lshlrev_b32 v14, 6, v3     // 00000000D148: CA220102 030E0686
	s_mov_b32 s13, s12                                         // 00000000D150: BE8D000C
	s_mov_b32 s14, s12                                         // 00000000D154: BE8E000C
	s_mov_b32 s15, s12                                         // 00000000D158: BE8F000C
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_2) | instid1(VALU_DEP_3)// 00000000D15C: BF8701B2
	v_add_nc_u64_e32 v[6:7], v[6:7], v[10:11]                  // 00000000D160: 500C1506
	v_mov_b64_e32 v[10:11], s[12:13]                           // 00000000D164: 7E143A0C
	v_mov_b64_e32 v[12:13], s[14:15]                           // 00000000D168: 7E183A0E
	v_readfirstlane_b32 s10, v6                                // 00000000D16C: 7E140506
	s_delay_alu instid0(VALU_DEP_4)                            // 00000000D170: BF870004
	v_readfirstlane_b32 s11, v7                                // 00000000D174: 7E160507
	s_clause 0x3                                               // 00000000D178: BF850003
	global_store_b128 v14, v[0:3], s[10:11]                    // 00000000D17C: EE07400A 00000000 0000000E
	global_store_b128 v14, v[10:13], s[10:11] offset:16        // 00000000D188: EE07400A 05000000 0000100E
	global_store_b128 v14, v[10:13], s[10:11] offset:32        // 00000000D194: EE07400A 05000000 0000200E
	global_store_b128 v14, v[10:13], s[10:11] offset:48        // 00000000D1A0: EE07400A 05000000 0000300E
	s_wait_xcnt 0x0                                            // 00000000D1AC: BFC50000
	s_and_saveexec_b32 s1, s0                                  // 00000000D1B0: BE812000
	s_cbranch_execz 104                                        // 00000000D1B4: BFA50068 <__ockl_dm_dealloc+0x71c>
	v_dual_mov_b32 v6, 0 :: v_dual_mov_b32 v11, s5             // 00000000D1B8: CA100080 060A0005
	s_mov_b32 s10, exec_lo                                     // 00000000D1C0: BE8A007E
	s_clause 0x1                                               // 00000000D1C4: BF850001
	global_load_b64 v[12:13], v6, s[2:3] offset:32 scope:SCOPE_SYS// 00000000D1C8: EE054002 000C000C 00002006
	global_load_b64 v[0:1], v6, s[2:3] offset:40               // 00000000D1D4: EE054002 00000000 00002806
	s_wait_loadcnt 0x0                                         // 00000000D1E0: BFC00000
	v_dual_mov_b32 v10, s4 :: v_dual_bitop2_b32 v1, s5, v1 bitop3:0x40// 00000000D1E4: CF212004 00000005 0140010A
	v_and_b32_e32 v0, s4, v0                                   // 00000000D1F0: 36000004
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D1F4: BF870091
	v_mul_u64_e32 v[0:1], 24, v[0:1]                           // 00000000D1F8: 54000098
	v_add_nc_u64_e32 v[4:5], v[4:5], v[0:1]                    // 00000000D1FC: 50080104
	global_store_b64 v[4:5], v[12:13], off                     // 00000000D200: EE06C07C 06000000 00000004
	global_wb scope:SCOPE_SYS                                  // 00000000D20C: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000D218: BFC10000
	s_wait_xcnt 0x0                                            // 00000000D21C: BFC50000
	global_atomic_cmpswap_b64 v[2:3], v6, v[10:13], s[2:3] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000D220: EE108002 051C0002 00002006
	s_wait_loadcnt 0x0                                         // 00000000D22C: BFC00000
	v_cmpx_ne_u64_e64 v[2:3], v[12:13]                         // 00000000D230: D4DD007E 00021902
	s_cbranch_execz 22                                         // 00000000D238: BFA50016 <__ockl_dm_dealloc+0x658>
	s_mov_b32 s11, 0                                           // 00000000D23C: BE8B0080
	v_dual_mov_b32 v0, s4 :: v_dual_mov_b32 v1, s5             // 00000000D240: CA100004 00000005
	s_sleep 1                                                  // 00000000D248: BF830001
	global_store_b64 v[4:5], v[2:3], off                       // 00000000D24C: EE06C07C 01000000 00000004
	global_wb scope:SCOPE_SYS                                  // 00000000D258: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000D264: BFC10000
	s_wait_xcnt 0x0                                            // 00000000D268: BFC50000
	global_atomic_cmpswap_b64 v[0:1], v6, v[0:3], s[2:3] offset:32 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000D26C: EE108002 001C0000 00002006
	s_wait_loadcnt 0x0                                         // 00000000D278: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[0:1], v[2:3]                    // 00000000D27C: 7CB40500
	v_mov_b64_e32 v[2:3], v[0:1]                               // 00000000D280: 7E043B00
	s_or_b32 s11, vcc_lo, s11                                  // 00000000D284: 8C0B0B6A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000D288: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s11                       // 00000000D28C: 917E0B7E
	s_cbranch_execnz 65515                                     // 00000000D290: BFA6FFEB <__ockl_dm_dealloc+0x604>
	s_or_b32 exec_lo, exec_lo, s10                             // 00000000D294: 8C7E0A7E
	v_mov_b32_e32 v3, 0                                        // 00000000D298: 7E060280
	s_mov_b32 s11, exec_lo                                     // 00000000D29C: BE8B007E
	s_mov_b32 s10, exec_lo                                     // 00000000D2A0: BE8A007E
	v_mbcnt_lo_u32_b32 v2, s11, 0                              // 00000000D2A4: D71F0002 0001000B
	global_load_b64 v[0:1], v3, s[2:3] offset:16               // 00000000D2AC: EE054002 00000000 00001003
	s_wait_xcnt 0x0                                            // 00000000D2B8: BFC50000
	v_cmpx_eq_u32_e32 0, v2                                    // 00000000D2BC: 7D940480
	s_cbranch_execz 11                                         // 00000000D2C0: BFA5000B <__ockl_dm_dealloc+0x6b4>
	s_bcnt1_i32_b32 s11, s11                                   // 00000000D2C4: BE8B180B
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000D2C8: BF870009
	v_mov_b32_e32 v2, s11                                      // 00000000D2CC: 7E04020B
	global_wb scope:SCOPE_SYS                                  // 00000000D2D0: EE0B007C 000C0000 00000000
	s_wait_loadcnt 0x0                                         // 00000000D2DC: BFC00000
	s_wait_storecnt 0x0                                        // 00000000D2E0: BFC10000
	global_atomic_add_u64 v[0:1], v[2:3], off offset:8 scope:SCOPE_SYS// 00000000D2E4: EE10C07C 010C0000 00000800
	s_wait_xcnt 0x0                                            // 00000000D2F0: BFC50000
	s_or_b32 exec_lo, exec_lo, s10                             // 00000000D2F4: 8C7E0A7E
	s_wait_loadcnt 0x0                                         // 00000000D2F8: BFC00000
	global_load_b64 v[2:3], v[0:1], off offset:16              // 00000000D2FC: EE05407C 00000002 00001000
	s_wait_loadcnt 0x0                                         // 00000000D308: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, 0, v[2:3]                         // 00000000D30C: 7CB40480
	s_cbranch_vccnz 17                                         // 00000000D310: BFA40011 <__ockl_dm_dealloc+0x71c>
	global_load_b32 v0, v[0:1], off offset:24                  // 00000000D314: EE05007C 00000000 00001800
	s_wait_xcnt 0x0                                            // 00000000D320: BFC50000
	v_mov_b32_e32 v1, 0                                        // 00000000D324: 7E020280
	s_wait_loadcnt 0x0                                         // 00000000D328: BFC00000
	v_readfirstlane_b32 s10, v0                                // 00000000D32C: 7E140500
	global_wb scope:SCOPE_SYS                                  // 00000000D330: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000D33C: BFC10000
	global_store_b64 v[2:3], v[0:1], off scope:SCOPE_SYS       // 00000000D340: EE06C07C 000C0000 00000002
	s_and_b32 m0, s10, 0xffffff                                // 00000000D34C: 8B7DFF0A 00FFFFFF
	s_sendmsg sendmsg(MSG_INTERRUPT)                           // 00000000D354: BFB60001
	s_wait_xcnt 0x0                                            // 00000000D358: BFC50000
	s_or_b32 exec_lo, exec_lo, s1                              // 00000000D35C: 8C7E017E
	v_mov_b32_e32 v0, 1                                        // 00000000D360: 7E000281
	s_and_saveexec_b32 s1, s0                                  // 00000000D364: BE812000
	s_cbranch_execz 8                                          // 00000000D368: BFA50008 <__ockl_dm_dealloc+0x750>
	global_load_b32 v0, v[8:9], off offset:20 scope:SCOPE_SYS  // 00000000D36C: EE05007C 000C0000 00001408
	s_wait_loadcnt 0x0                                         // 00000000D378: BFC00000
	global_inv scope:SCOPE_SYS                                 // 00000000D37C: EE0AC07C 000C0000 00000000
	v_and_b32_e32 v0, 1, v0                                    // 00000000D388: 36000081
	s_wait_xcnt 0x0                                            // 00000000D38C: BFC50000
	s_or_b32 exec_lo, exec_lo, s1                              // 00000000D390: 8C7E017E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000D394: BF870001
	v_readfirstlane_b32 s1, v0                                 // 00000000D398: 7E020500
	s_cmp_eq_u32 s1, 0                                         // 00000000D39C: BF068001
	s_cbranch_scc1 3                                           // 00000000D3A0: BFA20003 <__ockl_dm_dealloc+0x774>
	s_mov_b32 s1, 0                                            // 00000000D3A4: BE810080
	s_sleep 1                                                  // 00000000D3A8: BF830001
	s_branch 1                                                 // 00000000D3AC: BFA00001 <__ockl_dm_dealloc+0x778>
	s_mov_b32 s1, -1                                           // 00000000D3B0: BE8100C1
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000D3B4: BF870009
	s_and_not1_b32 vcc_lo, exec_lo, s1                         // 00000000D3B8: 916A017E
	s_cbranch_vccnz 65512                                      // 00000000D3BC: BFA4FFE8 <__ockl_dm_dealloc+0x724>
	s_and_saveexec_b32 s10, s0                                 // 00000000D3C0: BE8A2000
	s_cbranch_execz 63                                         // 00000000D3C4: BFA5003F <__ockl_dm_dealloc+0x888>
	v_mov_b32_e32 v6, 0                                        // 00000000D3C8: 7E0C0280
	s_clause 0x2                                               // 00000000D3CC: BF850002
	global_load_b64 v[0:1], v6, s[2:3] offset:40               // 00000000D3D0: EE054002 00000000 00002806
	global_load_b64 v[10:11], v6, s[2:3] offset:24 scope:SCOPE_SYS// 00000000D3DC: EE054002 000C000A 00001806
	global_load_b64 v[2:3], v6, s[2:3]                         // 00000000D3E8: EE054002 00000002 00000006
	s_wait_loadcnt 0x2                                         // 00000000D3F4: BFC00002
	v_readfirstlane_b32 s12, v0                                // 00000000D3F8: 7E180500
	v_readfirstlane_b32 s13, v1                                // 00000000D3FC: 7E1A0501
	s_add_nc_u64 s[0:1], s[12:13], 1                           // 00000000D400: A980810C
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000D404: BF870499
	s_add_nc_u64 s[4:5], s[0:1], s[4:5]                        // 00000000D408: A9840400
	s_cmp_eq_u64 s[4:5], 0                                     // 00000000D40C: BF108004
	s_cselect_b32 s1, s1, s5                                   // 00000000D410: 98010501
	s_cselect_b32 s0, s0, s4                                   // 00000000D414: 98000400
	v_mov_b32_e32 v9, s1                                       // 00000000D418: 7E120201
	s_and_b64 s[4:5], s[0:1], s[12:13]                         // 00000000D41C: 8B840C00
	v_mov_b32_e32 v8, s0                                       // 00000000D420: 7E100200
	s_mul_u64 s[4:5], s[4:5], 24                               // 00000000D424: AA849804
	s_wait_loadcnt 0x0                                         // 00000000D428: BFC00000
	v_add_nc_u64_e32 v[4:5], s[4:5], v[2:3]                    // 00000000D42C: 50080404
	global_store_b64 v[4:5], v[10:11], off                     // 00000000D430: EE06C07C 05000000 00000004
	global_wb scope:SCOPE_SYS                                  // 00000000D43C: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000D448: BFC10000
	s_wait_xcnt 0x0                                            // 00000000D44C: BFC50000
	global_atomic_cmpswap_b64 v[2:3], v6, v[8:11], s[2:3] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000D450: EE108002 041C0002 00001806
	s_wait_loadcnt 0x0                                         // 00000000D45C: BFC00000
	v_cmp_ne_u64_e32 vcc_lo, v[2:3], v[10:11]                  // 00000000D460: 7CBA1502
	s_and_b32 exec_lo, exec_lo, vcc_lo                         // 00000000D464: 8B7E6A7E
	s_cbranch_execz 22                                         // 00000000D468: BFA50016 <__ockl_dm_dealloc+0x888>
	s_mov_b32 s4, 0                                            // 00000000D46C: BE840080
	v_dual_mov_b32 v0, s0 :: v_dual_mov_b32 v1, s1             // 00000000D470: CA100000 00000001
	s_sleep 1                                                  // 00000000D478: BF830001
	global_store_b64 v[4:5], v[2:3], off                       // 00000000D47C: EE06C07C 01000000 00000004
	global_wb scope:SCOPE_SYS                                  // 00000000D488: EE0B007C 000C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000D494: BFC10000
	s_wait_xcnt 0x0                                            // 00000000D498: BFC50000
	global_atomic_cmpswap_b64 v[0:1], v6, v[0:3], s[2:3] offset:24 th:TH_ATOMIC_RETURN scope:SCOPE_SYS// 00000000D49C: EE108002 001C0000 00001806
	s_wait_loadcnt 0x0                                         // 00000000D4A8: BFC00000
	v_cmp_eq_u64_e32 vcc_lo, v[0:1], v[2:3]                    // 00000000D4AC: 7CB40500
	v_mov_b64_e32 v[2:3], v[0:1]                               // 00000000D4B0: 7E043B00
	s_or_b32 s4, vcc_lo, s4                                    // 00000000D4B4: 8C04046A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000D4B8: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s4                        // 00000000D4BC: 917E047E
	s_cbranch_execnz 65515                                     // 00000000D4C0: BFA6FFEB <__ockl_dm_dealloc+0x834>
	s_or_b32 exec_lo, exec_lo, s10                             // 00000000D4C4: 8C7E0A7E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000D4C8: BF870499
	s_mov_b32 s0, exec_lo                                      // 00000000D4CC: BE80007E
	v_mbcnt_lo_u32_b32 v0, s0, 0                               // 00000000D4D0: D71F0000 00010000
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 00000000D4D8: BF8704A1
	v_cmp_eq_u32_e32 vcc_lo, 0, v0                             // 00000000D4DC: 7C940080
	s_and_b32 s1, exec_lo, vcc_lo                              // 00000000D4E0: 8B016A7E
	s_mov_b32 exec_lo, s1                                      // 00000000D4E4: BEFE0001
	s_cbranch_execz 22                                         // 00000000D4E8: BFA50016 <__ockl_dm_dealloc+0x908>
	s_mov_b32 s1, exec_lo                                      // 00000000D4EC: BE81007E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000D4F0: BF870099
	v_mbcnt_lo_u32_b32 v0, s1, 0                               // 00000000D4F4: D71F0000 00010001
	v_cmp_eq_u32_e32 vcc_lo, 0, v0                             // 00000000D4FC: 7C940080
	s_and_b32 s2, exec_lo, vcc_lo                              // 00000000D500: 8B026A7E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000D504: BF870009
	s_mov_b32 exec_lo, s2                                      // 00000000D508: BEFE0002
	s_cbranch_execz 13                                         // 00000000D50C: BFA5000D <__ockl_dm_dealloc+0x908>
	s_load_b64 s[2:3], s[8:9], 0x60                            // 00000000D510: F4002084 F8000060
	s_bcnt1_i32_b32 s0, s0                                     // 00000000D518: BE801800
	s_bcnt1_i32_b32 s1, s1                                     // 00000000D51C: BE811801
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000D520: BF870499
	s_mul_i32 s0, s0, s1                                       // 00000000D524: 96000100
	v_dual_mov_b32 v1, 0 :: v_dual_mov_b32 v0, s0              // 00000000D528: CA100080 01000000
	s_wait_xcnt 0x0                                            // 00000000D530: BFC50000
	s_wait_kmcnt 0x0                                           // 00000000D534: BFC70000
	global_atomic_sub_u64 v1, v[0:1], s[2:3] offset:108680 scope:SCOPE_DEV// 00000000D538: EE110002 00080000 01A88801
	s_wait_xcnt 0x0                                            // 00000000D544: BFC50000
	s_or_b32 exec_lo, exec_lo, s7                              // 00000000D548: 8C7E077E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000D54C: BF870009
	s_or_b32 exec_lo, exec_lo, s6                              // 00000000D550: 8C7E067E
	s_wait_loadcnt 0x0                                         // 00000000D554: BFC00000
	s_wait_kmcnt 0x0                                           // 00000000D558: BFC70000
	s_set_pc_i64 s[30:31]                                      // 00000000D55C: BE80481E
	s_nop 0                                                    // 00000000D560: BF800000
	s_nop 0                                                    // 00000000D564: BF800000
	s_nop 0                                                    // 00000000D568: BF800000
	s_nop 0                                                    // 00000000D56C: BF800000
	s_nop 0                                                    // 00000000D570: BF800000
	s_nop 0                                                    // 00000000D574: BF800000
	s_nop 0                                                    // 00000000D578: BF800000
	s_nop 0                                                    // 00000000D57C: BF800000
	s_nop 0                                                    // 00000000D580: BF800000
	s_nop 0                                                    // 00000000D584: BF800000
	s_nop 0                                                    // 00000000D588: BF800000
	s_nop 0                                                    // 00000000D58C: BF800000
	s_nop 0                                                    // 00000000D590: BF800000
	s_nop 0                                                    // 00000000D594: BF800000
	s_nop 0                                                    // 00000000D598: BF800000
	s_nop 0                                                    // 00000000D59C: BF800000
	s_nop 0                                                    // 00000000D5A0: BF800000
	s_nop 0                                                    // 00000000D5A4: BF800000
	s_nop 0                                                    // 00000000D5A8: BF800000
	s_nop 0                                                    // 00000000D5AC: BF800000
	s_nop 0                                                    // 00000000D5B0: BF800000
	s_nop 0                                                    // 00000000D5B4: BF800000
	s_nop 0                                                    // 00000000D5B8: BF800000
	s_nop 0                                                    // 00000000D5BC: BF800000
	s_nop 0                                                    // 00000000D5C0: BF800000
	s_nop 0                                                    // 00000000D5C4: BF800000
	s_nop 0                                                    // 00000000D5C8: BF800000
	s_nop 0                                                    // 00000000D5CC: BF800000
	s_nop 0                                                    // 00000000D5D0: BF800000
	s_nop 0                                                    // 00000000D5D4: BF800000
	s_nop 0                                                    // 00000000D5D8: BF800000
	s_nop 0                                                    // 00000000D5DC: BF800000
	s_nop 0                                                    // 00000000D5E0: BF800000
	s_nop 0                                                    // 00000000D5E4: BF800000
	s_nop 0                                                    // 00000000D5E8: BF800000
	s_nop 0                                                    // 00000000D5EC: BF800000
	s_nop 0                                                    // 00000000D5F0: BF800000
	s_nop 0                                                    // 00000000D5F4: BF800000
	s_nop 0                                                    // 00000000D5F8: BF800000
	s_nop 0                                                    // 00000000D5FC: BF800000

000000000000d600 <allocate>:
	s_mov_b64 s[34:35], s[0:1]                                 // 00000000D600: BEA20100
	s_load_b32 s0, s[0:1], 0x1c                                // 00000000D604: F4000000 F800001C
	s_nop 0                                                    // 00000000D60C: BF800000
	s_load_b64 s[36:37], s[34:35], 0x8                         // 00000000D610: F4002911 F8000008
	s_wait_xcnt 0x0                                            // 00000000D618: BFC50000
	s_bfe_u32 s1, ttmp6, 0x4000c                               // 00000000D61C: 9301FF72 0004000C
	s_and_b32 s2, ttmp6, 15                                    // 00000000D624: 8B028F72
	s_add_co_i32 s1, s1, 1                                     // 00000000D628: 81018101
	s_getreg_b32 s3, hwreg(HW_REG_IB_STS2, 6, 4)               // 00000000D62C: B883199C
	s_mul_i32 s1, ttmp9, s1                                    // 00000000D630: 96010175
	v_mov_b32_e32 v40, v0                                      // 00000000D634: 7E500300
	s_add_co_i32 s2, s2, s1                                    // 00000000D638: 81020102
	s_get_pc_i64 s[48:49]                                      // 00000000D63C: BEB04700
	s_add_nc_u64 s[48:49], s[48:49], lit64(0xffffffffffff9cc0) // 00000000D640: A9B0FE30 FFFF9CC0 FFFFFFFF
	s_add_nc_u64 s[8:9], s[34:35], 16                          // 00000000D64C: A9889022
	s_mov_b32 s32, 0                                           // 00000000D650: BEA00080
	s_wait_kmcnt 0x0                                           // 00000000D654: BFC70000
	s_and_b32 s0, s0, 0xffff                                   // 00000000D658: 8B00FF00 0000FFFF
	s_cmp_eq_u32 s3, 0                                         // 00000000D660: BF068003
	v_mov_b32_e32 v0, s36                                      // 00000000D664: 7E000224
	s_cselect_b32 s38, ttmp9, s2                               // 00000000D668: 98260275
	s_ashr_i32 s39, s36, 31                                    // 00000000D66C: 86279F24
	s_mul_i32 s38, s38, s0                                     // 00000000D670: 96260026
	v_mov_b32_e32 v1, s39                                      // 00000000D674: 7E020227
	s_swap_pc_i64 s[30:31], s[48:49]                           // 00000000D678: BE9E4930
	s_ashr_i32 s33, s37, 31                                    // 00000000D67C: 86219F25
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_2) | instid1(VALU_DEP_1)// 00000000D680: BF8700B1
	v_dual_mov_b32 v42, v0 :: v_dual_mov_b32 v43, v1           // 00000000D684: CA100100 2A2A0101
	v_dual_mov_b32 v0, s37 :: v_dual_mov_b32 v1, s33           // 00000000D68C: CA100025 00000021
	s_swap_pc_i64 s[30:31], s[48:49]                           // 00000000D694: BE9E4930
	v_dual_mov_b32 v22, v0 :: v_dual_mov_b32 v23, v1           // 00000000D698: CA100100 16160101
	s_delay_alu instid0(VALU_DEP_3) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000D6A0: BF870113
	v_cmp_eq_u64_e32 vcc_lo, 0, v[42:43]                       // 00000000D6A4: 7CB45480
	v_cmp_eq_u64_e64 s0, 0, v[22:23]                           // 00000000D6A8: D45A0000 00022C80
	v_mov_b64_e32 v[0:1], v[22:23]                             // 00000000D6B0: 7E003B16
	s_or_b32 s0, vcc_lo, s0                                    // 00000000D6B4: 8C00006A
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000D6B8: BF870499
	s_and_saveexec_b32 s1, s0                                  // 00000000D6BC: BE812000
	s_xor_b32 s0, exec_lo, s1                                  // 00000000D6C0: 8D00017E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000D6C4: BF870009
	s_or_saveexec_b32 s0, s0                                   // 00000000D6C8: BE802200
	v_mov_b64_e32 v[26:27], 0                                  // 00000000D6CC: 7E343A80
	v_add_nc_u32_e32 v24, s38, v40                             // 00000000D6D0: 4A305026
	s_xor_b32 exec_lo, exec_lo, s0                             // 00000000D6D4: 8D7E007E
	s_cbranch_execz 156                                        // 00000000D6D8: BFA5009C <allocate+0x34c>
	s_lshr_b32 s1, s39, 30                                     // 00000000D6DC: 85019E27
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000D6E0: BF870499
	s_add_co_i32 s1, s36, s1                                   // 00000000D6E4: 81010124
	s_ashr_i32 s1, s1, 2                                       // 00000000D6E8: 86018201
	s_cmp_gt_i32 s36, 3                                        // 00000000D6EC: BF028324
	s_cselect_b32 s2, -1, 0                                    // 00000000D6F0: 980280C1
	s_cmp_lt_i32 s36, 4                                        // 00000000D6F4: BF048424
	s_cbranch_scc1 46                                          // 00000000D6F8: BFA2002E <allocate+0x1b4>
	s_cmp_lt_u32 s1, 2                                         // 00000000D6FC: BF0A8201
	s_cbranch_scc1 26                                          // 00000000D700: BFA2001A <allocate+0x16c>
	v_mov_b64_e32 v[4:5], v[42:43]                             // 00000000D704: 7E083B2A
	v_mov_b32_e32 v3, v24                                      // 00000000D708: 7E060318
	s_and_b32 s3, s1, 0x1ffffffe                               // 00000000D70C: 8B03FF01 1FFFFFFE
	s_mov_b32 s4, 1                                            // 00000000D714: BE840081
	s_mov_b32 s5, 0                                            // 00000000D718: BE850080
	s_mov_b32 s6, s3                                           // 00000000D71C: BE860003
	v_dual_add_nc_u32 v7, s4, v3 :: v_dual_add_nc_u32 v6, s5, v24// 00000000D720: CF410004 00030005 06001807
	s_add_co_i32 s6, s6, -2                                    // 00000000D72C: 8106C206
	s_add_co_i32 s5, s5, 2                                     // 00000000D730: 81058205
	s_add_co_i32 s4, s4, 2                                     // 00000000D734: 81048204
	s_cmp_lg_u32 s6, 0                                         // 00000000D738: BF078006
	global_store_b64 v[4:5], v[6:7], off                       // 00000000D73C: EE06C07C 03000000 00000004
	s_wait_xcnt 0x0                                            // 00000000D748: BFC50000
	v_add_nc_u64_e32 v[4:5], 8, v[4:5]                         // 00000000D74C: 50080888
	s_cbranch_scc1 65523                                       // 00000000D750: BFA2FFF3 <allocate+0x120>
	s_cmp_lg_u32 s1, s3                                        // 00000000D754: BF070301
	s_cselect_b32 s4, -1, 0                                    // 00000000D758: 980480C1
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000D75C: BF870009
	s_and_b32 vcc_lo, exec_lo, s4                              // 00000000D760: 8B6A047E
	s_cbranch_vccnz 3                                          // 00000000D764: BFA40003 <allocate+0x174>
	s_branch 18                                                // 00000000D768: BFA00012 <allocate+0x1b4>
	s_mov_b32 s3, 0                                            // 00000000D76C: BE830080
	s_cbranch_execz 16                                         // 00000000D770: BFA50010 <allocate+0x1b4>
	s_lshl_b32 s4, s3, 2                                       // 00000000D774: 84048203
	s_mov_b32 s5, 0                                            // 00000000D778: BE850080
	v_add3_u32 v4, s38, s3, v40                                // 00000000D77C: D6550004 04A00626
	v_add_nc_u64_e32 v[2:3], s[4:5], v[42:43]                  // 00000000D784: 50045404
	s_sub_co_i32 s3, s1, s3                                    // 00000000D788: 81830301
	global_store_b32 v[2:3], v4, off                           // 00000000D78C: EE06807C 02000000 00000002
	s_wait_xcnt 0x0                                            // 00000000D798: BFC50000
	v_add_nc_u64_e32 v[2:3], 4, v[2:3]                         // 00000000D79C: 50040484
	v_add_nc_u32_e32 v4, 1, v4                                 // 00000000D7A0: 4A080881
	s_add_co_i32 s3, s3, -1                                    // 00000000D7A4: 8103C103
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000D7A8: BF870009
	s_cmp_eq_u32 s3, 0                                         // 00000000D7AC: BF068003
	s_cbranch_scc0 65526                                       // 00000000D7B0: BFA1FFF6 <allocate+0x18c>
	s_lshr_b32 s3, s33, 30                                     // 00000000D7B4: 85039E21
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000D7B8: BF870499
	s_add_co_i32 s3, s37, s3                                   // 00000000D7BC: 81030325
	s_ashr_i32 s3, s3, 2                                       // 00000000D7C0: 86038203
	s_cmp_gt_i32 s37, 3                                        // 00000000D7C4: BF028325
	s_cselect_b32 s4, -1, 0                                    // 00000000D7C8: 980480C1
	s_cmp_lt_i32 s37, 4                                        // 00000000D7CC: BF048425
	s_cbranch_scc1 47                                          // 00000000D7D0: BFA2002F <allocate+0x290>
	v_lshlrev_b32_e32 v2, 1, v24                               // 00000000D7D4: 30043081
	s_cmp_lt_u32 s3, 2                                         // 00000000D7D8: BF0A8203
	s_mov_b32 s6, 1                                            // 00000000D7DC: BE860081
	s_cbranch_scc1 26                                          // 00000000D7E0: BFA2001A <allocate+0x24c>
	v_mov_b64_e32 v[4:5], v[0:1]                               // 00000000D7E4: 7E083B00
	v_mov_b32_e32 v3, v2                                       // 00000000D7E8: 7E060302
	s_and_b32 s5, s3, 0x1ffffffe                               // 00000000D7EC: 8B05FF03 1FFFFFFE
	s_mov_b32 s7, 0                                            // 00000000D7F4: BE870080
	s_mov_b32 s10, s5                                          // 00000000D7F8: BE8A0005
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000D7FC: BF870001
	v_dual_add_nc_u32 v7, s6, v3 :: v_dual_add_nc_u32 v6, s7, v2// 00000000D800: CF410006 00030007 06000207
	s_add_co_i32 s10, s10, -2                                  // 00000000D80C: 810AC20A
	s_add_co_i32 s7, s7, 2                                     // 00000000D810: 81078207
	s_add_co_i32 s6, s6, 2                                     // 00000000D814: 81068206
	s_cmp_lg_u32 s10, 0                                        // 00000000D818: BF07800A
	global_store_b64 v[4:5], v[6:7], off                       // 00000000D81C: EE06C07C 03000000 00000004
	s_wait_xcnt 0x0                                            // 00000000D828: BFC50000
	v_add_nc_u64_e32 v[4:5], 8, v[4:5]                         // 00000000D82C: 50080888
	s_cbranch_scc1 65522                                       // 00000000D830: BFA2FFF2 <allocate+0x1fc>
	s_cmp_lg_u32 s3, s5                                        // 00000000D834: BF070503
	s_cselect_b32 s6, -1, 0                                    // 00000000D838: 980680C1
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000D83C: BF870009
	s_and_b32 vcc_lo, exec_lo, s6                              // 00000000D840: 8B6A067E
	s_cbranch_vccnz 3                                          // 00000000D844: BFA40003 <allocate+0x254>
	s_branch 17                                                // 00000000D848: BFA00011 <allocate+0x290>
	s_mov_b32 s5, 0                                            // 00000000D84C: BE850080
	s_cbranch_execz 15                                         // 00000000D850: BFA5000F <allocate+0x290>
	s_lshl_b32 s6, s5, 2                                       // 00000000D854: 84068205
	s_mov_b32 s7, 0                                            // 00000000D858: BE870080
	v_add_nc_u32_e32 v2, s5, v2                                // 00000000D85C: 4A040405
	v_add_nc_u64_e32 v[4:5], s[6:7], v[22:23]                  // 00000000D860: 50082C06
	s_sub_co_i32 s5, s3, s5                                    // 00000000D864: 81850503
	global_store_b32 v[4:5], v2, off                           // 00000000D868: EE06807C 01000000 00000004
	s_wait_xcnt 0x0                                            // 00000000D874: BFC50000
	v_add_nc_u64_e32 v[4:5], 4, v[4:5]                         // 00000000D878: 50080884
	v_add_nc_u32_e32 v2, 1, v2                                 // 00000000D87C: 4A040481
	s_add_co_i32 s5, s5, -1                                    // 00000000D880: 8105C105
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000D884: BF870009
	s_cmp_eq_u32 s5, 0                                         // 00000000D888: BF068005
	s_cbranch_scc0 65526                                       // 00000000D88C: BFA1FFF6 <allocate+0x268>
	v_mov_b64_e32 v[2:3], 0                                    // 00000000D890: 7E043A80
	s_and_not1_b32 vcc_lo, exec_lo, s2                         // 00000000D894: 916A027E
	s_cbranch_vccnz 14                                         // 00000000D898: BFA4000E <allocate+0x2d4>
	v_mov_b64_e32 v[2:3], 0                                    // 00000000D89C: 7E043A80
	v_mov_b64_e32 v[6:7], v[42:43]                             // 00000000D8A0: 7E0C3B2A
	v_mov_b32_e32 v5, 0                                        // 00000000D8A4: 7E0A0280
	global_load_b32 v4, v[6:7], off                            // 00000000D8A8: EE05007C 00000004 00000006
	s_wait_xcnt 0x0                                            // 00000000D8B4: BFC50000
	v_add_nc_u64_e32 v[6:7], 4, v[6:7]                         // 00000000D8B8: 500C0C84
	s_add_co_i32 s1, s1, -1                                    // 00000000D8BC: 8101C101
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000D8C0: BF870009
	s_cmp_eq_u32 s1, 0                                         // 00000000D8C4: BF068001
	s_wait_loadcnt 0x0                                         // 00000000D8C8: BFC00000
	v_add_nc_u64_e32 v[2:3], v[2:3], v[4:5]                    // 00000000D8CC: 50040902
	s_cbranch_scc0 65525                                       // 00000000D8D0: BFA1FFF5 <allocate+0x2a8>
	s_and_not1_b32 vcc_lo, exec_lo, s4                         // 00000000D8D4: 916A047E
	s_cbranch_vccnz 12                                         // 00000000D8D8: BFA4000C <allocate+0x30c>
	v_mov_b32_e32 v5, 0                                        // 00000000D8DC: 7E0A0280
	global_load_b32 v4, v[0:1], off                            // 00000000D8E0: EE05007C 00000004 00000000
	s_wait_xcnt 0x0                                            // 00000000D8EC: BFC50000
	v_add_nc_u64_e32 v[0:1], 4, v[0:1]                         // 00000000D8F0: 50000084
	s_add_co_i32 s3, s3, -1                                    // 00000000D8F4: 8103C103
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000D8F8: BF870009
	s_cmp_eq_u32 s3, 0                                         // 00000000D8FC: BF068003
	s_wait_loadcnt 0x0                                         // 00000000D900: BFC00000
	v_add_nc_u64_e32 v[2:3], v[2:3], v[4:5]                    // 00000000D904: 50040902
	s_cbranch_scc0 65525                                       // 00000000D908: BFA1FFF5 <allocate+0x2e0>
	v_cmp_eq_u64_e32 vcc_lo, v[42:43], v[22:23]                // 00000000D90C: 7CB42D2A
	v_and_b32_e32 v0, 0xfff, v22                               // 00000000D910: 36002CFF 00000FFF
	v_mov_b32_e32 v1, 0                                        // 00000000D918: 7E020280
	s_delay_alu instid0(VALU_DEP_4) | instskip(SKIP_1) | instid1(VALU_DEP_3)// 00000000D91C: BF8701A4
	v_or3_b32 v26, 0, 0, v2                                    // 00000000D920: D658001A 04090080
	v_cndmask_b32_e64 v4, 0x80000000, 0, vcc_lo                // 00000000D928: D5010004 01A900FF 80000000
	v_cmp_eq_u64_e32 vcc_lo, 0, v[0:1]                         // 00000000D934: 7CB40080
	v_cndmask_b32_e64 v0, 0, 2.0, vcc_lo                       // 00000000D938: D5010000 01A9E880
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000D940: BF870001
	v_or3_b32 v27, v0, v4, v3                                  // 00000000D944: D658001B 040E0900
	s_or_b32 exec_lo, exec_lo, s0                              // 00000000D94C: 8C7E007E
	s_load_b64 s[16:17], s[34:35], 0x0                         // 00000000D950: F4002411 F8000000
	v_mov_b64_e32 v[0:1], v[42:43]                             // 00000000D958: 7E003B2A
	s_get_pc_i64 s[18:19]                                      // 00000000D95C: BE924700
	s_add_nc_u64 s[18:19], s[18:19], lit64(0xfffffffffffff2dc) // 00000000D960: A992FE12 FFFFF2DC FFFFFFFF
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000D96C: BF870009
	s_swap_pc_i64 s[30:31], s[18:19]                           // 00000000D970: BE9E4912
	v_dual_mov_b32 v0, v22 :: v_dual_mov_b32 v1, v23           // 00000000D974: CA100116 00000117
	s_swap_pc_i64 s[30:31], s[18:19]                           // 00000000D97C: BE9E4912
	global_store_b64 v24, v[26:27], s[16:17] scale_offset      // 00000000D980: EE06C010 0D010000 00000018
	s_endpgm                                                   // 00000000D98C: BFB00000
