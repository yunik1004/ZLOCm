
/data/gfx1250/scalar.co:	file format elf64-amdgpu

Disassembly of section .text:

0000000000002500 <lane_masks>:
	s_load_b32 s18, s[0:1], 0x18                               // 000000002500: F4000480 F8000018
	s_wait_kmcnt 0x0                                           // 000000002508: BFC70000
	s_cmp_lt_i32 s18, 1                                        // 00000000250C: BF048112
	s_cbranch_scc1 205                                         // 000000002510: BFA200CD <lane_masks+0x348>
	s_clause 0x1                                               // 000000002514: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000002518: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 000000002520: F4002080 F8000010
	v_cmp_eq_u32_e32 vcc_lo, 0, v0                             // 000000002528: 7C940080
	v_mov_b32_e32 v0, 0                                        // 00000000252C: 7E000280
	s_mov_b32 s9, 0                                            // 000000002530: BE890080
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000002534: BF870009
	s_mov_b32 s8, s9                                           // 000000002538: BE880009
	s_branch 8                                                 // 00000000253C: BFA00008 <lane_masks+0x60>
	s_wait_xcnt 0x0                                            // 000000002540: BFC50000
	s_or_b32 exec_lo, exec_lo, s0                              // 000000002544: 8C7E007E
	s_add_co_i32 s18, s18, -1                                  // 000000002548: 8112C112
	s_add_co_i32 s8, s8, 48                                    // 00000000254C: 8108B008
	s_add_nc_u64 s[6:7], s[6:7], 4                             // 000000002550: A9868406
	s_cmp_eq_u32 s18, 0                                        // 000000002554: BF068012
	s_add_nc_u64 s[2:3], s[2:3], 4                             // 000000002558: A9828402
	s_cbranch_scc1 186                                         // 00000000255C: BFA200BA <lane_masks+0x348>
	s_wait_kmcnt 0x0                                           // 000000002560: BFC70000
	s_clause 0x1                                               // 000000002564: BF850001
	global_load_b32 v1, v0, s[6:7]                             // 000000002568: EE050006 00000001 00000000
	global_load_b32 v2, v0, s[2:3]                             // 000000002574: EE050002 00000002 00000000
	s_wait_loadcnt 0x1                                         // 000000002580: BFC00001
	v_readfirstlane_b32 s56, v1                                // 000000002584: 7E700501
	s_wait_loadcnt 0x0                                         // 000000002588: BFC00000
	v_readfirstlane_b32 s57, v2                                // 00000000258C: 7E720502
	s_wqm_b32 s55, s56                                         // 000000002590: BEB71C38
	s_cselect_b32 s54, 1, 0                                    // 000000002594: 98368081
	s_wqm_b64 s[16:17], s[56:57]                               // 000000002598: BE901D38
	s_quadmask_b32 s52, s56                                    // 00000000259C: BEB41A38
	s_lshl_b32 s1, s56, 1                                      // 0000000025A0: 84018138
	s_lshl_b32 s12, s57, 16                                    // 0000000025A4: 840C9039
	s_and_b32 s0, s56, 3                                       // 0000000025A8: 8B008338
	s_and_b32 s19, s12, 0x30000                                // 0000000025AC: 8B13FF0C 00030000
	s_and_b32 s1, s1, 2                                        // 0000000025B4: 8B018201
	s_quadmask_b64 s[14:15], s[56:57]                          // 0000000025B8: BE8E1B38
	s_bitreplicate_b64_b32 s[10:11], s56                       // 0000000025BC: BE8A1438
	s_mov_b32 s20, s57                                         // 0000000025C0: BE940039
	s_add_co_u32 s21, s57, 1                                   // 0000000025C4: 80158139
	s_add_co_u32 s22, s57, 2                                   // 0000000025C8: 80168239
	s_add_co_u32 s23, s57, 3                                   // 0000000025CC: 80178339
	s_mov_b32 m0, s0                                           // 0000000025D0: BEFD0000
	s_movrels_b32 s53, s20                                     // 0000000025D4: BEB54014
	s_mov_b32 m0, s1                                           // 0000000025D8: BEFD0001
	s_movrels_b64 s[12:13], s[20:21]                           // 0000000025DC: BE8C4114
	s_mov_b64 s[20:21], 0                                      // 0000000025E0: BE940180
	s_mov_b64 s[22:23], 0                                      // 0000000025E4: BE960180
	s_mov_b32 m0, s0                                           // 0000000025E8: BEFD0000
	s_movreld_b32 s20, s57                                     // 0000000025EC: BE944239
	s_mov_b32 s51, s20                                         // 0000000025F0: BEB30014
	s_mov_b32 s50, s21                                         // 0000000025F4: BEB20015
	s_mov_b32 s49, s22                                         // 0000000025F8: BEB10016
	s_mov_b32 s47, s23                                         // 0000000025FC: BEAF0017
	s_mov_b64 s[20:21], 0                                      // 000000002600: BE940180
	s_mov_b64 s[22:23], 0                                      // 000000002604: BE960180
	s_mov_b32 m0, s1                                           // 000000002608: BEFD0001
	s_movreld_b64 s[20:21], s[56:57]                           // 00000000260C: BE944338
	s_mov_b32 s48, s20                                         // 000000002610: BEB00014
	s_mov_b32 s46, s21                                         // 000000002614: BEAE0015
	s_mov_b32 s43, s22                                         // 000000002618: BEAB0016
	s_mov_b32 s42, s23                                         // 00000000261C: BEAA0017
	s_mov_b64 s[20:21], 0                                      // 000000002620: BE940180
	s_mov_b64 s[22:23], 0                                      // 000000002624: BE960180
	s_mov_b32 m0, s0                                           // 000000002628: BEFD0000
	s_movreld_b32 s20, 7                                       // 00000000262C: BE944287
	s_mov_b32 s38, s20                                         // 000000002630: BEA60014
	s_mov_b32 s37, s21                                         // 000000002634: BEA50015
	s_mov_b32 s35, s22                                         // 000000002638: BEA30016
	s_mov_b32 s34, s23                                         // 00000000263C: BEA20017
	s_or_b32 s58, s19, s0                                      // 000000002640: 8C3A0013
	s_mov_b64 s[20:21], 0                                      // 000000002644: BE940180
	s_mov_b64 s[22:23], 0                                      // 000000002648: BE960180
	s_mov_b32 m0, s1                                           // 00000000264C: BEFD0001
	s_movreld_b64 s[20:21], -2                                 // 000000002650: BE9443C2
	s_mov_b32 s36, s20                                         // 000000002654: BEA40014
	s_mov_b32 s33, s21                                         // 000000002658: BEA10015
	s_mov_b32 s30, s22                                         // 00000000265C: BE9E0016
	s_mov_b32 s29, s23                                         // 000000002660: BE9D0017
	s_mov_b64 s[20:21], 0                                      // 000000002664: BE940180
	s_mov_b64 s[22:23], 0                                      // 000000002668: BE960180
	s_mov_b32 s0, s56                                          // 00000000266C: BE800038
	s_mov_b32 m0, s58                                          // 000000002670: BEFD003A
	s_movrelsd_2_b32 s20, 5                                    // 000000002674: BE944485
	s_mov_b32 s31, s20                                         // 000000002678: BE9F0014
	s_mov_b32 s28, s21                                         // 00000000267C: BE9C0015
	s_mov_b32 s19, s22                                         // 000000002680: BE930016
	s_mov_b32 s1, s23                                          // 000000002684: BE810017
	s_pack_hl_b32_b16 s45, s56, s57                            // 000000002688: 9AAD3938
	s_mov_b64 s[20:21], 0                                      // 00000000268C: BE940180
	s_mov_b64 s[22:23], 0                                      // 000000002690: BE960180
	s_mov_b32 s24, s56                                         // 000000002694: BE980038
	s_add_co_u32 s25, s56, 1                                   // 000000002698: 80198138
	s_add_co_u32 s26, s56, 2                                   // 00000000269C: 801A8238
	s_add_co_u32 s27, s56, 3                                   // 0000000026A0: 801B8338
	s_mov_b32 m0, s58                                          // 0000000026A4: BEFD003A
	s_movrelsd_2_b32 s20, s24                                  // 0000000026A8: BE944418
	s_mov_b32 s44, s20                                         // 0000000026AC: BEAC0014
	s_mov_b32 s41, s21                                         // 0000000026B0: BEA90015
	s_mov_b32 s40, s22                                         // 0000000026B4: BEA80016
	s_mov_b32 s39, s23                                         // 0000000026B8: BEA70017
	s_wait_xcnt 0x0                                            // 0000000026BC: BFC50000
	s_and_saveexec_b32 s0, vcc_lo                              // 0000000026C0: BE80206A
	s_cbranch_execz 65438                                      // 0000000026C4: BFA5FF9E <lane_masks+0x40>
	v_dual_mov_b32 v2, s55 :: v_dual_mov_b32 v3, s54           // 0000000026C8: CA100037 02020036
	v_dual_mov_b32 v4, s16 :: v_dual_mov_b32 v5, s17           // 0000000026D0: CA100010 04040011
	s_lshl_b64 s[20:21], s[8:9], 2                             // 0000000026D8: 84948208
	v_dual_mov_b32 v6, s52 :: v_dual_mov_b32 v7, s14           // 0000000026DC: CA100034 0606000E
	v_dual_mov_b32 v8, s15 :: v_dual_mov_b32 v22, s10          // 0000000026E4: CF20800F 0000000A 16000008
	s_add_nc_u64 s[16:17], s[4:5], s[20:21]                    // 0000000026F0: A9901404
	v_dual_mov_b32 v23, s11 :: v_dual_mov_b32 v24, s53         // 0000000026F4: CA10000B 17180035
	s_clause 0x1                                               // 0000000026FC: BF850001
	global_store_b128 v0, v[2:5], s[16:17]                     // 000000002700: EE074010 01000000 00000000
	global_store_b96 v0, v[6:8], s[16:17] offset:16            // 00000000270C: EE070010 03000000 00001000
	s_wait_xcnt 0x1                                            // 000000002718: BFC50001
	v_dual_mov_b32 v2, s12 :: v_dual_mov_b32 v3, s13           // 00000000271C: CA10000C 0202000D
	v_dual_mov_b32 v4, s51 :: v_dual_mov_b32 v5, s50           // 000000002724: CA100033 04040032
	s_wait_xcnt 0x0                                            // 00000000272C: BFC50000
	v_dual_mov_b32 v6, s49 :: v_dual_mov_b32 v7, s47           // 000000002730: CA100031 0606002F
	v_dual_mov_b32 v8, s48 :: v_dual_mov_b32 v9, s46           // 000000002738: CA100030 0808002E
	v_dual_mov_b32 v10, s43 :: v_dual_mov_b32 v11, s42         // 000000002740: CA10002B 0A0A002A
	v_dual_mov_b32 v12, s45 :: v_dual_mov_b32 v13, s44         // 000000002748: CA10002D 0C0C002C
	s_mov_b32 s12, s9                                          // 000000002750: BE8C0009
	s_mov_b32 s13, s9                                          // 000000002754: BE8D0009
	v_dual_mov_b32 v14, s41 :: v_dual_mov_b32 v15, s40         // 000000002758: CA100029 0E0E0028
	v_dual_mov_b32 v16, s39 :: v_dual_mov_b32 v17, s38         // 000000002760: CA100027 10100026
	s_mov_b32 s14, s9                                          // 000000002768: BE8E0009
	s_mov_b32 s15, s9                                          // 00000000276C: BE8F0009
	v_dual_mov_b32 v18, s37 :: v_dual_mov_b32 v19, s35         // 000000002770: CA100025 12120023
	v_dual_mov_b32 v20, s34 :: v_dual_mov_b32 v21, s36         // 000000002778: CA100022 14140024
	s_clause 0x5                                               // 000000002780: BF850005
	global_store_b96 v0, v[22:24], s[16:17] offset:28          // 000000002784: EE070010 0B000000 00001C00
	global_store_b128 v0, v[2:5], s[16:17] offset:40           // 000000002790: EE074010 01000000 00002800
	global_store_b128 v0, v[6:9], s[16:17] offset:56           // 00000000279C: EE074010 03000000 00003800
	global_store_b128 v0, v[10:13], s[16:17] offset:72         // 0000000027A8: EE074010 05000000 00004800
	global_store_b128 v0, v[14:17], s[16:17] offset:88         // 0000000027B4: EE074010 07000000 00005800
	global_store_b128 v0, v[18:21], s[16:17] offset:104        // 0000000027C0: EE074010 09000000 00006800
	s_wait_xcnt 0x2                                            // 0000000027CC: BFC50002
	v_mov_b64_e32 v[8:9], s[12:13]                             // 0000000027D0: 7E103A0C
	v_dual_mov_b32 v4, s33 :: v_dual_mov_b32 v5, s30           // 0000000027D4: CA100021 0404001E
	v_dual_mov_b32 v6, s29 :: v_dual_mov_b32 v7, s31           // 0000000027DC: CA10001D 0606001F
	s_wait_xcnt 0x1                                            // 0000000027E4: BFC50001
	v_dual_mov_b32 v14, s1 :: v_dual_mov_b32 v1, v0            // 0000000027E8: CA100001 0E000100
	v_mov_b64_e32 v[10:11], s[14:15]                           // 0000000027F0: 7E143A0E
	v_dual_mov_b32 v2, v0 :: v_dual_mov_b32 v12, s28           // 0000000027F4: CF208100 0000001C 0C000002
	v_mov_b32_e32 v13, s19                                     // 000000002800: 7E1A0213
	s_clause 0x4                                               // 000000002804: BF850004
	global_store_b128 v0, v[4:7], s[16:17] offset:120          // 000000002808: EE074010 02000000 00007800
	global_store_b96 v0, v[12:14], s[16:17] offset:136         // 000000002814: EE070010 06000000 00008800
	global_store_b128 v0, v[8:11], s[16:17] offset:148         // 000000002820: EE074010 04000000 00009400
	global_store_b128 v0, v[8:11], s[16:17] offset:164         // 00000000282C: EE074010 04000000 0000A400
	global_store_b96 v0, v[0:2], s[16:17] offset:180           // 000000002838: EE070010 00000000 0000B400
	s_branch 65342                                             // 000000002844: BFA0FF3E <lane_masks+0x40>
	s_endpgm                                                   // 000000002848: BFB00000
	s_nop 0                                                    // 00000000284C: BF800000
	s_nop 0                                                    // 000000002850: BF800000
	s_nop 0                                                    // 000000002854: BF800000
	s_nop 0                                                    // 000000002858: BF800000
	s_nop 0                                                    // 00000000285C: BF800000
	s_nop 0                                                    // 000000002860: BF800000
	s_nop 0                                                    // 000000002864: BF800000
	s_nop 0                                                    // 000000002868: BF800000
	s_nop 0                                                    // 00000000286C: BF800000
	s_nop 0                                                    // 000000002870: BF800000
	s_nop 0                                                    // 000000002874: BF800000
	s_nop 0                                                    // 000000002878: BF800000
	s_nop 0                                                    // 00000000287C: BF800000
	s_nop 0                                                    // 000000002880: BF800000
	s_nop 0                                                    // 000000002884: BF800000
	s_nop 0                                                    // 000000002888: BF800000
	s_nop 0                                                    // 00000000288C: BF800000
	s_nop 0                                                    // 000000002890: BF800000
	s_nop 0                                                    // 000000002894: BF800000
	s_nop 0                                                    // 000000002898: BF800000
	s_nop 0                                                    // 00000000289C: BF800000
	s_nop 0                                                    // 0000000028A0: BF800000
	s_nop 0                                                    // 0000000028A4: BF800000
	s_nop 0                                                    // 0000000028A8: BF800000
	s_nop 0                                                    // 0000000028AC: BF800000
	s_nop 0                                                    // 0000000028B0: BF800000
	s_nop 0                                                    // 0000000028B4: BF800000
	s_nop 0                                                    // 0000000028B8: BF800000
	s_nop 0                                                    // 0000000028BC: BF800000
	s_nop 0                                                    // 0000000028C0: BF800000
	s_nop 0                                                    // 0000000028C4: BF800000
	s_nop 0                                                    // 0000000028C8: BF800000
	s_nop 0                                                    // 0000000028CC: BF800000
	s_nop 0                                                    // 0000000028D0: BF800000
	s_nop 0                                                    // 0000000028D4: BF800000
	s_nop 0                                                    // 0000000028D8: BF800000
	s_nop 0                                                    // 0000000028DC: BF800000
	s_nop 0                                                    // 0000000028E0: BF800000
	s_nop 0                                                    // 0000000028E4: BF800000
	s_nop 0                                                    // 0000000028E8: BF800000
	s_nop 0                                                    // 0000000028EC: BF800000
	s_nop 0                                                    // 0000000028F0: BF800000
	s_nop 0                                                    // 0000000028F4: BF800000
	s_nop 0                                                    // 0000000028F8: BF800000
	s_nop 0                                                    // 0000000028FC: BF800000

0000000000002900 <modes>:
	s_clause 0x1                                               // 000000002900: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000002904: F4004100 F8000000
	s_load_b32 s2, s[0:1], 0x2c                                // 00000000290C: F4000080 F800002C
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v2, 2, v0       // 000000002914: CA220080 03020082
	s_mov_b32 s3, 0                                            // 00000000291C: BE830080
	s_wait_xcnt 0x0                                            // 000000002920: BFC50000
	s_load_b64 s[0:1], s[0:1], 0x10                            // 000000002924: F4002000 F8000010
	s_wait_kmcnt 0x0                                           // 00000000292C: BFC70000
	v_add_nc_u64_e32 v[4:5], s[6:7], v[2:3]                    // 000000002930: 50080406
	s_and_b32 s8, s2, 0xffff                                   // 000000002934: 8B08FF02 0000FFFF
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000293C: BF870009
	s_lshl_b32 s2, s8, 2                                       // 000000002940: 84028208
	s_delay_alu instid0(VALU_DEP_1) | instid1(SALU_CYCLE_1)    // 000000002944: BF870481
	v_add_nc_u64_e32 v[4:5], s[2:3], v[4:5]                    // 000000002948: 50080802
	s_clause 0x1                                               // 00000000294C: BF850001
	global_load_b32 v11, v0, s[6:7] scale_offset               // 000000002950: EE050006 0001000B 00000000
	global_load_b32 v12, v[4:5], off                           // 00000000295C: EE05007C 0000000C 00000004
	s_wait_xcnt 0x1                                            // 000000002968: BFC50001
	s_lshl_b32 s6, s8, 4                                       // 00000000296C: 84068408
	s_wait_xcnt 0x0                                            // 000000002970: BFC50000
	v_add_nc_u64_e32 v[4:5], s[4:5], v[2:3]                    // 000000002974: 50080404
	v_add3_u32 v1, s6, s8, v0                                  // 000000002978: D6550001 04001006
	s_getreg_b32 s6, hwreg(HW_REG_WAVE_MODE, 0, 8)             // 000000002980: B8863801
	v_mov_b32_e32 v9, s6                                       // 000000002984: 7E120206
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_4)// 000000002988: BF870212
	v_mad_u32 v6, s8, -15, v1                                  // 00000000298C: D6350006 04059E08
	v_add_nc_u64_e32 v[4:5], s[2:3], v[4:5]                    // 000000002994: 50080802
	global_store_b32 v1, v9, s[4:5] scale_offset               // 000000002998: EE068004 04810000 00000001
	s_wait_loadcnt 0x0                                         // 0000000029A4: BFC00000
	s_setreg_imm32_b32 hwreg(HW_REG_WAVE_MODE, 0, 2), 0        // 0000000029A8: B9800801 00000000
	v_add_f32_e32 v1, v11, v12                                 // 0000000029B0: 0602190B
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 0, 8), s6             // 0000000029B4: B9063801
	v_add_nc_u32_e32 v7, s8, v6                                // 0000000029B8: 4A0E0C08
	global_store_b32 v0, v1, s[4:5] scale_offset               // 0000000029BC: EE068004 00810000 00000000
	s_wait_xcnt 0x0                                            // 0000000029C8: BFC50000
	s_setreg_imm32_b32 hwreg(HW_REG_WAVE_MODE, 0, 2), 1        // 0000000029CC: B9800801 00000001
	v_add_f32_e32 v0, v11, v12                                 // 0000000029D4: 0600190B
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 0, 8), s6             // 0000000029D8: B9063801
	global_store_b32 v[4:5], v0, off                           // 0000000029DC: EE06807C 00000000 00000004
	s_wait_xcnt 0x0                                            // 0000000029E8: BFC50000
	s_setreg_imm32_b32 hwreg(HW_REG_WAVE_MODE, 0, 2), 2        // 0000000029EC: B9800801 00000002
	v_add_f32_e32 v0, v11, v12                                 // 0000000029F4: 0600190B
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 0, 8), s6             // 0000000029F8: B9063801
	v_add_nc_u32_e32 v8, s8, v7                                // 0000000029FC: 4A100E08
	global_store_b32 v6, v0, s[4:5] scale_offset               // 000000002A00: EE068004 00010000 00000006
	s_wait_xcnt 0x0                                            // 000000002A0C: BFC50000
	s_setreg_imm32_b32 hwreg(HW_REG_WAVE_MODE, 0, 2), 3        // 000000002A10: B9800801 00000003
	v_add_f32_e32 v0, v11, v12                                 // 000000002A18: 0600190B
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 0, 8), s6             // 000000002A1C: B9063801
	v_add_nc_u32_e32 v2, s8, v8                                // 000000002A20: 4A041008
	global_store_b32 v7, v0, s[4:5] scale_offset               // 000000002A24: EE068004 00010000 00000007
	s_wait_xcnt 0x0                                            // 000000002A30: BFC50000
	s_setreg_imm32_b32 hwreg(HW_REG_WAVE_MODE, 0, 2), 0        // 000000002A34: B9800801 00000000
	v_mul_f32_e32 v0, v11, v12                                 // 000000002A3C: 1000190B
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 0, 8), s6             // 000000002A40: B9063801
	global_store_b32 v8, v0, s[4:5] scale_offset               // 000000002A44: EE068004 00010000 00000008
	s_wait_xcnt 0x0                                            // 000000002A50: BFC50000
	s_setreg_imm32_b32 hwreg(HW_REG_WAVE_MODE, 0, 2), 1        // 000000002A54: B9800801 00000001
	v_mul_f32_e32 v0, v11, v12                                 // 000000002A5C: 1000190B
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 0, 8), s6             // 000000002A60: B9063801
	v_add_nc_u32_e32 v10, s8, v2                               // 000000002A64: 4A140408
	global_store_b32 v2, v0, s[4:5] scale_offset               // 000000002A68: EE068004 00010000 00000002
	s_wait_xcnt 0x0                                            // 000000002A74: BFC50000
	s_setreg_imm32_b32 hwreg(HW_REG_WAVE_MODE, 0, 2), 2        // 000000002A78: B9800801 00000002
	v_mul_f32_e32 v0, v11, v12                                 // 000000002A80: 1000190B
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 0, 8), s6             // 000000002A84: B9063801
	v_add_nc_u32_e32 v9, s8, v10                               // 000000002A88: 4A121408
	s_delay_alu instid0(VALU_DEP_1)                            // 000000002A8C: BF870001
	v_add_nc_u32_e32 v4, s8, v9                                // 000000002A90: 4A081208
	global_store_b32 v10, v0, s[4:5] scale_offset              // 000000002A94: EE068004 00010000 0000000A
	s_wait_xcnt 0x0                                            // 000000002AA0: BFC50000
	s_setreg_imm32_b32 hwreg(HW_REG_WAVE_MODE, 0, 2), 3        // 000000002AA4: B9800801 00000003
	v_mul_f32_e32 v0, v11, v12                                 // 000000002AAC: 1000190B
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 0, 8), s6             // 000000002AB0: B9063801
	v_add_nc_u32_e32 v5, s8, v4                                // 000000002AB4: 4A0A0808
	global_store_b32 v9, v0, s[4:5] scale_offset               // 000000002AB8: EE068004 00010000 00000009
	global_load_b128 v[0:3], v3, s[0:1]                        // 000000002AC4: EE05C000 00000000 00000003
	v_add_nc_u32_e32 v6, s8, v5                                // 000000002AD0: 4A0C0A08
	s_wait_loadcnt 0x0                                         // 000000002AD4: BFC00000
	v_readfirstlane_b32 s0, v0                                 // 000000002AD8: 7E000500
	v_readfirstlane_b32 s1, v1                                 // 000000002ADC: 7E020501
	v_readfirstlane_b32 s2, v2                                 // 000000002AE0: 7E040502
	s_and_b32 s0, s0, 3                                        // 000000002AE4: 8B008300
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 0, 2), s0             // 000000002AE8: B9000801
	v_add_f32_e32 v1, v11, v12                                 // 000000002AEC: 0602190B
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 0, 8), s6             // 000000002AF0: B9063801
	global_store_b32 v4, v1, s[4:5] scale_offset               // 000000002AF4: EE068004 00810000 00000004
	s_wait_xcnt 0x0                                            // 000000002B00: BFC50000
	s_setreg_imm32_b32 hwreg(HW_REG_WAVE_MODE, 4, 2), 0        // 000000002B04: B9800901 00000000
	v_mul_f32_e32 v1, v11, v12                                 // 000000002B0C: 1002190B
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 0, 8), s6             // 000000002B10: B9063801
	s_and_b32 s1, s1, 3                                        // 000000002B14: 8B018301
	global_store_b32 v5, v1, s[4:5] scale_offset               // 000000002B18: EE068004 00810000 00000005
	s_wait_xcnt 0x0                                            // 000000002B24: BFC50000
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 4, 2), s1             // 000000002B28: B9010901
	v_mul_f32_e32 v1, v11, v12                                 // 000000002B2C: 1002190B
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 0, 8), s6             // 000000002B30: B9063801
	s_and_b32 s2, s2, 0xff                                     // 000000002B34: 8B02FF02 000000FF
	global_store_b32 v6, v1, s[4:5] scale_offset               // 000000002B3C: EE068004 00810000 00000006
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 0, 8), s2             // 000000002B48: B9023801
	s_getreg_b32 s0, hwreg(HW_REG_WAVE_MODE, 0, 8)             // 000000002B4C: B8803801
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 0, 8), s6             // 000000002B50: B9063801
	s_wait_xcnt 0x0                                            // 000000002B54: BFC50000
	v_dual_mov_b32 v1, s0 :: v_dual_add_nc_u32 v0, s8, v6      // 000000002B58: CA200000 01000C08
	v_readfirstlane_b32 s0, v3                                 // 000000002B60: 7E000503
	s_delay_alu instid0(VALU_DEP_2)                            // 000000002B64: BF870002
	v_add_nc_u32_e32 v2, s8, v0                                // 000000002B68: 4A040008
	global_store_b32 v0, v1, s[4:5] scale_offset               // 000000002B6C: EE068004 00810000 00000000
	s_wait_xcnt 0x0                                            // 000000002B78: BFC50000
	s_setreg_imm32_b32 hwreg(HW_REG_WAVE_MODE, 2, 2), 3        // 000000002B7C: B9800881 00000003
	v_cvt_f16_f32_e32 v0, v11                                  // 000000002B84: 7E00150B
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 0, 8), s6             // 000000002B88: B9063801
	v_and_b32_e32 v0, 0xffff, v0                               // 000000002B8C: 360000FF 0000FFFF
	v_add_nc_u32_e32 v1, s8, v2                                // 000000002B94: 4A020408
	global_store_b32 v2, v0, s[4:5] scale_offset               // 000000002B98: EE068004 00010000 00000002
	s_wait_xcnt 0x0                                            // 000000002BA4: BFC50000
	s_mov_b32 s20, s0                                          // 000000002BA8: BE940000
	s_cmp_eq_u32 s20, 0                                        // 000000002BAC: BF068014
	s_cbranch_scc1 9                                           // 000000002BB0: BFA20009 <modes+0x2d8>
	s_setreg_imm32_b32 hwreg(HW_REG_WAVE_MODE, 0, 2), 3        // 000000002BB4: B9800801 00000003
	s_add_co_u32 s20, s20, -1                                  // 000000002BBC: 8014C114
	s_cmp_eq_u32 s20, 0                                        // 000000002BC0: BF068014
	s_cbranch_scc1 4                                           // 000000002BC4: BFA20004 <modes+0x2d8>
	s_setreg_imm32_b32 hwreg(HW_REG_WAVE_MODE, 0, 2), 0        // 000000002BC8: B9800801 00000000
	s_add_co_u32 s20, s20, -1                                  // 000000002BD0: 8014C114
	s_branch 65525                                             // 000000002BD4: BFA0FFF5 <modes+0x2ac>
	v_add_f32_e32 v0, v11, v12                                 // 000000002BD8: 0600190B
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 0, 8), s6             // 000000002BDC: B9063801
	global_store_b32 v1, v0, s[4:5] scale_offset               // 000000002BE0: EE068004 00010000 00000001
	s_endpgm                                                   // 000000002BEC: BFB00000
	s_nop 0                                                    // 000000002BF0: BF800000
	s_nop 0                                                    // 000000002BF4: BF800000
	s_nop 0                                                    // 000000002BF8: BF800000
	s_nop 0                                                    // 000000002BFC: BF800000

0000000000002c00 <float_gfx1250>:
	s_load_b32 s8, s[0:1], 0x18                                // 000000002C00: F4000200 F8000018
	s_wait_kmcnt 0x0                                           // 000000002C08: BFC70000
	s_cmp_lt_i32 s8, 2                                         // 000000002C0C: BF048208
	s_cbranch_scc1 200                                         // 000000002C10: BFA200C8 <float_gfx1250+0x334>
	s_clause 0x1                                               // 000000002C14: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000002C18: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 000000002C20: F4002080 F8000010
	s_wait_xcnt 0x0                                            // 000000002C28: BFC50000
	s_lshr_b32 s0, s8, 31                                      // 000000002C2C: 85009F08
	s_mov_b32 s9, 0                                            // 000000002C30: BE890080
	s_add_co_i32 s8, s8, s0                                    // 000000002C34: 81080008
	v_cmp_eq_u32_e32 vcc_lo, 0, v0                             // 000000002C38: 7C940080
	v_mov_b32_e32 v0, 0                                        // 000000002C3C: 7E000280
	s_ashr_i32 s0, s8, 1                                       // 000000002C40: 86008108
	s_mov_b32 s1, s9                                           // 000000002C44: BE810009
	s_mov_b32 s8, s9                                           // 000000002C48: BE880009
	s_lshl_b64 s[10:11], s[0:1], 2                             // 000000002C4C: 848A8200
	s_branch 8                                                 // 000000002C50: BFA00008 <float_gfx1250+0x74>
	s_wait_xcnt 0x0                                            // 000000002C54: BFC50000
	s_or_b32 exec_lo, exec_lo, s1                              // 000000002C58: 8C7E017E
	s_add_co_i32 s0, s0, -1                                    // 000000002C5C: 8100C100
	s_add_co_i32 s8, s8, 32                                    // 000000002C60: 8108A008
	s_add_nc_u64 s[2:3], s[2:3], 4                             // 000000002C64: A9828402
	s_cmp_eq_u32 s0, 0                                         // 000000002C68: BF068000
	s_add_nc_u64 s[6:7], s[6:7], 4                             // 000000002C6C: A9868406
	s_cbranch_scc1 176                                         // 000000002C70: BFA200B0 <float_gfx1250+0x334>
	s_wait_kmcnt 0x0                                           // 000000002C74: BFC70000
	s_clause 0x1                                               // 000000002C78: BF850001
	global_load_b32 v1, v0, s[6:7]                             // 000000002C7C: EE050006 00000001 00000000
	global_load_b32 v2, v0, s[2:3]                             // 000000002C88: EE050002 00000002 00000000
	s_add_nc_u64 s[12:13], s[6:7], s[10:11]                    // 000000002C94: A98C0A06
	s_add_nc_u64 s[14:15], s[2:3], s[10:11]                    // 000000002C98: A98E0A02
	s_clause 0x1                                               // 000000002C9C: BF850001
	global_load_b32 v3, v0, s[12:13]                           // 000000002CA0: EE05000C 00000003 00000000
	global_load_b32 v4, v0, s[14:15]                           // 000000002CAC: EE05000E 00000004 00000000
	s_wait_loadcnt 0x3                                         // 000000002CB8: BFC00003
	v_readfirstlane_b32 s1, v1                                 // 000000002CBC: 7E020501
	s_wait_loadcnt 0x2                                         // 000000002CC0: BFC00002
	s_wait_xcnt 0x1                                            // 000000002CC4: BFC50001
	v_readfirstlane_b32 s13, v2                                // 000000002CC8: 7E1A0502
	s_add_f16 s28, s1, s13                                     // 000000002CCC: A49C0D01
	s_wait_loadcnt 0x1                                         // 000000002CD0: BFC00001
	v_readfirstlane_b32 s43, v3                                // 000000002CD4: 7E560503
	s_wait_loadcnt 0x0                                         // 000000002CD8: BFC00000
	v_readfirstlane_b32 s52, v4                                // 000000002CDC: 7E680504
	s_sub_f16 s29, s1, s13                                     // 000000002CE0: A51D0D01
	s_lshr_b32 s30, s13, 16                                    // 000000002CE4: 851E900D
	s_mul_f16 s31, s1, s13                                     // 000000002CE8: A69F0D01
	s_fmac_f16 s30, s1, s13                                    // 000000002CEC: A71E0D01
	s_min_num_f16 s24, s1, s13                                 // 000000002CF0: A5980D01
	s_max_num_f16 s25, s1, s13                                 // 000000002CF4: A6190D01
	s_minimum_f16 s26, s1, s13                                 // 000000002CF8: A89A0D01
	s_maximum_f16 s27, s1, s13                                 // 000000002CFC: A91B0D01
	s_minimum_f32 s21, s43, s52                                // 000000002D00: A795342B
	s_maximum_f32 s22, s43, s52                                // 000000002D04: A816342B
	s_cvt_f16_f32 s23, s43                                     // 000000002D08: BE97682B
	s_cvt_f32_f16 s20, s1                                      // 000000002D0C: BE946901
	s_cvt_hi_f32_f16 s19, s1                                   // 000000002D10: BE936A01
	s_cvt_pk_rtz_f16_f32 s18, s43, s52                         // 000000002D14: A412342B
	s_ceil_f16 s17, s1                                         // 000000002D18: BE916B01
	s_floor_f16 s16, s1                                        // 000000002D1C: BE906C01
	s_wait_xcnt 0x0                                            // 000000002D20: BFC50000
	s_trunc_f16 s14, s1                                        // 000000002D24: BE8E6D01
	s_rndne_f16 s15, s1                                        // 000000002D28: BE8F6E01
	s_cmp_lt_f16 s1, s13                                       // 000000002D2C: BF510D01
	s_cselect_b32 s38, 1, 0                                    // 000000002D30: 98268081
	s_cmp_eq_f16 s1, s13                                       // 000000002D34: BF520D01
	s_cselect_b32 s40, 1, 0                                    // 000000002D38: 98288081
	s_cmp_le_f16 s1, s13                                       // 000000002D3C: BF530D01
	s_cselect_b32 s39, 1, 0                                    // 000000002D40: 98278081
	s_cmp_gt_f16 s1, s13                                       // 000000002D44: BF540D01
	s_cselect_b32 s36, 1, 0                                    // 000000002D48: 98248081
	s_cmp_lg_f16 s1, s13                                       // 000000002D4C: BF550D01
	s_cselect_b32 s35, 1, 0                                    // 000000002D50: 98238081
	s_cmp_ge_f16 s1, s13                                       // 000000002D54: BF560D01
	s_cselect_b32 s34, 1, 0                                    // 000000002D58: 98228081
	s_cmp_o_f16 s1, s13                                        // 000000002D5C: BF570D01
	s_cselect_b32 s33, 1, 0                                    // 000000002D60: 98218081
	s_cmp_u_f16 s1, s13                                        // 000000002D64: BF580D01
	s_cselect_b32 s12, 1, 0                                    // 000000002D68: 980C8081
	s_cmp_nge_f16 s1, s13                                      // 000000002D6C: BF590D01
	s_cselect_b32 s48, 1, 0                                    // 000000002D70: 98308081
	s_cmp_nlg_f16 s1, s13                                      // 000000002D74: BF5A0D01
	s_cselect_b32 s47, 1, 0                                    // 000000002D78: 982F8081
	s_cmp_ngt_f16 s1, s13                                      // 000000002D7C: BF5B0D01
	s_cselect_b32 s46, 1, 0                                    // 000000002D80: 982E8081
	s_cmp_nle_f16 s1, s13                                      // 000000002D84: BF5C0D01
	s_cselect_b32 s42, 1, 0                                    // 000000002D88: 982A8081
	s_cmp_neq_f16 s1, s13                                      // 000000002D8C: BF5D0D01
	s_cselect_b32 s41, 1, 0                                    // 000000002D90: 98298081
	s_cmp_nlt_f16 s1, s13                                      // 000000002D94: BF5E0D01
	s_cselect_b32 s37, 1, 0                                    // 000000002D98: 98258081
	s_cmp_o_f32 s43, s52                                       // 000000002D9C: BF47342B
	s_cselect_b32 s13, 1, 0                                    // 000000002DA0: 980D8081
	s_cmp_u_f32 s43, s52                                       // 000000002DA4: BF48342B
	s_cselect_b32 s51, 1, 0                                    // 000000002DA8: 98338081
	s_cmp_nge_f32 s43, s52                                     // 000000002DAC: BF49342B
	s_cselect_b32 s50, 1, 0                                    // 000000002DB0: 98328081
	s_cmp_nlg_f32 s43, s52                                     // 000000002DB4: BF4A342B
	s_cselect_b32 s49, 1, 0                                    // 000000002DB8: 98318081
	s_cmp_ngt_f32 s43, s52                                     // 000000002DBC: BF4B342B
	s_cselect_b32 s45, 1, 0                                    // 000000002DC0: 982D8081
	s_cmp_nle_f32 s43, s52                                     // 000000002DC4: BF4C342B
	s_cselect_b32 s44, 1, 0                                    // 000000002DC8: 982C8081
	s_cmp_nlt_f32 s43, s52                                     // 000000002DCC: BF4E342B
	s_cselect_b32 s43, 1, 0                                    // 000000002DD0: 982B8081
	s_and_saveexec_b32 s1, vcc_lo                              // 000000002DD4: BE81206A
	s_cbranch_execz 65438                                      // 000000002DD8: BFA5FF9E <float_gfx1250+0x54>
	s_lshl_b32 s40, s40, 1                                     // 000000002DDC: 84288128
	s_lshl_b32 s39, s39, 2                                     // 000000002DE0: 84278227
	s_or_b32 s38, s40, s38                                     // 000000002DE4: 8C262628
	s_lshl_b32 s36, s36, 3                                     // 000000002DE8: 84248324
	s_or_b32 s38, s38, s39                                     // 000000002DEC: 8C262726
	s_lshl_b32 s35, s35, 4                                     // 000000002DF0: 84238423
	s_or_b32 s36, s38, s36                                     // 000000002DF4: 8C242426
	s_lshl_b32 s34, s34, 5                                     // 000000002DF8: 84228522
	s_or_b32 s36, s36, s35                                     // 000000002DFC: 8C242324
	s_lshl_b32 s33, s33, 6                                     // 000000002E00: 84218621
	s_or_b32 s36, s36, s34                                     // 000000002E04: 8C242224
	s_lshl_b32 s12, s12, 7                                     // 000000002E08: 840C870C
	s_or_b32 s33, s36, s33                                     // 000000002E0C: 8C212124
	s_lshl_b32 s53, s51, 1                                     // 000000002E10: 84358133
	s_lshl_b32 s52, s48, 8                                     // 000000002E14: 84348830
	s_or_b32 s12, s33, s12                                     // 000000002E18: 8C0C0C21
	s_lshl_b32 s51, s50, 2                                     // 000000002E1C: 84338232
	s_lshl_b32 s50, s47, 9                                     // 000000002E20: 8432892F
	s_or_b64 s[12:13], s[52:53], s[12:13]                      // 000000002E24: 8C8C0C34
	s_lshl_b32 s47, s49, 3                                     // 000000002E28: 842F8331
	s_lshl_b32 s46, s46, 10                                    // 000000002E2C: 842E8A2E
	s_or_b64 s[12:13], s[12:13], s[50:51]                      // 000000002E30: 8C8C320C
	s_lshl_b32 s49, s45, 4                                     // 000000002E34: 8431842D
	s_lshl_b32 s48, s42, 11                                    // 000000002E38: 84308B2A
	s_or_b64 s[12:13], s[12:13], s[46:47]                      // 000000002E3C: 8C8C2E0C
	s_lshl_b32 s39, s44, 5                                     // 000000002E40: 8427852C
	s_lshl_b32 s38, s41, 12                                    // 000000002E44: 84268C29
	s_or_b64 s[12:13], s[12:13], s[48:49]                      // 000000002E48: 8C8C300C
	s_lshl_b32 s35, s43, 6                                     // 000000002E4C: 8423862B
	s_lshl_b32 s34, s37, 13                                    // 000000002E50: 84228D25
	s_or_b64 s[12:13], s[12:13], s[38:39]                      // 000000002E54: 8C8C260C
	v_dual_mov_b32 v2, s28 :: v_dual_mov_b32 v3, s29           // 000000002E58: CA10001C 0202001D
	v_dual_mov_b32 v4, s31 :: v_dual_mov_b32 v5, s30           // 000000002E60: CA10001F 0404001E
	v_dual_mov_b32 v18, s14 :: v_dual_mov_b32 v19, s15         // 000000002E68: CA10000E 1212000F
	s_mov_b32 s14, s9                                          // 000000002E70: BE8E0009
	s_mov_b32 s15, s9                                          // 000000002E74: BE8F0009
	s_lshl_b64 s[36:37], s[8:9], 2                             // 000000002E78: 84A48208
	v_dual_mov_b32 v6, s24 :: v_dual_mov_b32 v7, s25           // 000000002E7C: CA100018 06060019
	v_dual_mov_b32 v8, s26 :: v_dual_mov_b32 v9, s27           // 000000002E84: CA10001A 0808001B
	v_dual_mov_b32 v16, s17 :: v_dual_mov_b32 v17, s16         // 000000002E8C: CA100011 10100010
	s_or_b64 s[16:17], s[12:13], s[34:35]                      // 000000002E94: 8C90220C
	s_mov_b32 s12, s9                                          // 000000002E98: BE8C0009
	s_mov_b32 s13, s9                                          // 000000002E9C: BE8D0009
	v_dual_mov_b32 v10, s21 :: v_dual_mov_b32 v11, s22         // 000000002EA0: CA100015 0A0A0016
	v_dual_mov_b32 v12, s23 :: v_dual_mov_b32 v13, s20         // 000000002EA8: CA100017 0C0C0014
	v_mov_b64_e32 v[24:25], s[14:15]                           // 000000002EB0: 7E303A0E
	s_add_nc_u64 s[36:37], s[4:5], s[36:37]                    // 000000002EB4: A9A42404
	v_dual_mov_b32 v14, s19 :: v_dual_mov_b32 v15, s18         // 000000002EB8: CA100013 0E0E0012
	v_mov_b64_e32 v[22:23], s[12:13]                           // 000000002EC0: 7E2C3A0C
	v_dual_mov_b32 v20, s16 :: v_dual_mov_b32 v21, s17         // 000000002EC4: CA100010 14140011
	s_clause 0x7                                               // 000000002ECC: BF850007
	global_store_b128 v0, v[2:5], s[36:37]                     // 000000002ED0: EE074024 01000000 00000000
	global_store_b128 v0, v[6:9], s[36:37] offset:16           // 000000002EDC: EE074024 03000000 00001000
	global_store_b128 v0, v[10:13], s[36:37] offset:32         // 000000002EE8: EE074024 05000000 00002000
	global_store_b128 v0, v[14:17], s[36:37] offset:48         // 000000002EF4: EE074024 07000000 00003000
	global_store_b128 v0, v[18:21], s[36:37] offset:64         // 000000002F00: EE074024 09000000 00004000
	global_store_b128 v0, v[22:25], s[36:37] offset:80         // 000000002F0C: EE074024 0B000000 00005000
	global_store_b128 v0, v[22:25], s[36:37] offset:96         // 000000002F18: EE074024 0B000000 00006000
	global_store_b128 v0, v[22:25], s[36:37] offset:112        // 000000002F24: EE074024 0B000000 00007000
	s_branch 65352                                             // 000000002F30: BFA0FF48 <float_gfx1250+0x54>
	s_endpgm                                                   // 000000002F34: BFB00000
	s_nop 0                                                    // 000000002F38: BF800000
	s_nop 0                                                    // 000000002F3C: BF800000
	s_nop 0                                                    // 000000002F40: BF800000
	s_nop 0                                                    // 000000002F44: BF800000
	s_nop 0                                                    // 000000002F48: BF800000
	s_nop 0                                                    // 000000002F4C: BF800000
	s_nop 0                                                    // 000000002F50: BF800000
	s_nop 0                                                    // 000000002F54: BF800000
	s_nop 0                                                    // 000000002F58: BF800000
	s_nop 0                                                    // 000000002F5C: BF800000
	s_nop 0                                                    // 000000002F60: BF800000
	s_nop 0                                                    // 000000002F64: BF800000
	s_nop 0                                                    // 000000002F68: BF800000
	s_nop 0                                                    // 000000002F6C: BF800000
	s_nop 0                                                    // 000000002F70: BF800000
	s_nop 0                                                    // 000000002F74: BF800000
	s_nop 0                                                    // 000000002F78: BF800000
	s_nop 0                                                    // 000000002F7C: BF800000
	s_nop 0                                                    // 000000002F80: BF800000
	s_nop 0                                                    // 000000002F84: BF800000
	s_nop 0                                                    // 000000002F88: BF800000
	s_nop 0                                                    // 000000002F8C: BF800000
	s_nop 0                                                    // 000000002F90: BF800000
	s_nop 0                                                    // 000000002F94: BF800000
	s_nop 0                                                    // 000000002F98: BF800000
	s_nop 0                                                    // 000000002F9C: BF800000
	s_nop 0                                                    // 000000002FA0: BF800000
	s_nop 0                                                    // 000000002FA4: BF800000
	s_nop 0                                                    // 000000002FA8: BF800000
	s_nop 0                                                    // 000000002FAC: BF800000
	s_nop 0                                                    // 000000002FB0: BF800000
	s_nop 0                                                    // 000000002FB4: BF800000
	s_nop 0                                                    // 000000002FB8: BF800000
	s_nop 0                                                    // 000000002FBC: BF800000
	s_nop 0                                                    // 000000002FC0: BF800000
	s_nop 0                                                    // 000000002FC4: BF800000
	s_nop 0                                                    // 000000002FC8: BF800000
	s_nop 0                                                    // 000000002FCC: BF800000
	s_nop 0                                                    // 000000002FD0: BF800000
	s_nop 0                                                    // 000000002FD4: BF800000
	s_nop 0                                                    // 000000002FD8: BF800000
	s_nop 0                                                    // 000000002FDC: BF800000
	s_nop 0                                                    // 000000002FE0: BF800000
	s_nop 0                                                    // 000000002FE4: BF800000
	s_nop 0                                                    // 000000002FE8: BF800000
	s_nop 0                                                    // 000000002FEC: BF800000
	s_nop 0                                                    // 000000002FF0: BF800000
	s_nop 0                                                    // 000000002FF4: BF800000
	s_nop 0                                                    // 000000002FF8: BF800000
	s_nop 0                                                    // 000000002FFC: BF800000

0000000000003000 <vgpr_msb_gfx1250>:
	s_load_b64 s[2:3], s[0:1], 0x10                            // 000000003000: F4002080 F8000010
	v_mul_u32_u24_e32 v11, 0x3e8, v0                           // 000000003008: 161600FF 000003E8
	v_mov_b32_e32 v3, 0                                        // 000000003010: 7E060280
	s_wait_kmcnt 0x0                                           // 000000003014: BFC70000
	s_load_b32 s6, s[2:3], 0x0                                 // 000000003018: F4000181 F8000000
	s_load_b64 s[4:5], s[0:1], 0x0                             // 000000003020: F4002100 F8000000
	s_wait_xcnt 0x0                                            // 000000003028: BFC50000
	s_mov_b32 s0, 0                                            // 00000000302C: BE800080
	s_wait_kmcnt 0x0                                           // 000000003030: BFC70000
	s_and_b32 s1, s6, 3                                        // 000000003034: 8B018306
	v_add_nc_u32_e32 v1, 11, v11                               // 000000003038: 4A02168B
	s_set_vgpr_msb 64                                          // 00000000303C: BF860040
	v_add_nc_u32_e32 v1 /*v257*/, 22, v11                      // 000000003040: 4A021696
	s_set_vgpr_msb 0x80                                        // 000000003044: BF860080
	v_add_nc_u32_e32 v1 /*v513*/, 33, v11                      // 000000003048: 4A0216A1
	s_set_vgpr_msb 0xc0                                        // 00000000304C: BF8600C0
	v_add_nc_u32_e32 v1 /*v769*/, 44, v11                      // 000000003050: 4A0216AC
	s_set_vgpr_msb 0                                           // 000000003054: BF860000
	v_mov_b32_e32 v2, 0                                        // 000000003058: 7E040280
	s_set_vgpr_msb 64                                          // 00000000305C: BF860040
	v_mov_b32_e32 v2 /*v258*/, 0                               // 000000003060: 7E040280
	s_set_vgpr_msb 0x80                                        // 000000003064: BF860080
	v_mov_b32_e32 v2 /*v514*/, 0                               // 000000003068: 7E040280
	s_set_vgpr_msb 0xc0                                        // 00000000306C: BF8600C0
	v_mov_b32_e32 v2 /*v770*/, 0                               // 000000003070: 7E040280
	s_set_vgpr_msb 0                                           // 000000003074: BF860000
	s_lshl_b32 s20, s1, 2                                      // 000000003078: 84148201
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 12, 8), s20           // 00000000307C: B9143B01
	v_mov_b32_e32 v4, v1                                       // 000000003080: 7E080301
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 12, 8), s1            // 000000003084: B9013B01
	v_add_nc_u32_e32 v2, 55, v11                               // 000000003088: 4A0416B7
	s_set_vgpr_msb 0                                           // 00000000308C: BF860000
	v_mov_b32_e32 v5, v2                                       // 000000003090: 7E0A0302
	s_set_vgpr_msb 1                                           // 000000003094: BF860001
	v_mov_b32_e32 v6, v2 /*v258*/                              // 000000003098: 7E0C0302
	s_set_vgpr_msb 2                                           // 00000000309C: BF860002
	v_mov_b32_e32 v7, v2 /*v514*/                              // 0000000030A0: 7E0E0302
	s_set_vgpr_msb 3                                           // 0000000030A4: BF860003
	v_mov_b32_e32 v8, v2 /*v770*/                              // 0000000030A8: 7E100302
	s_set_vgpr_msb 0                                           // 0000000030AC: BF860000
	v_add_nc_u32_e32 v1, 11, v11                               // 0000000030B0: 4A02168B
	s_set_vgpr_msb 64                                          // 0000000030B4: BF860040
	v_add_nc_u32_e32 v1 /*v257*/, 22, v11                      // 0000000030B8: 4A021696
	s_set_vgpr_msb 0x80                                        // 0000000030BC: BF860080
	v_add_nc_u32_e32 v1 /*v513*/, 33, v11                      // 0000000030C0: 4A0216A1
	s_set_vgpr_msb 0xc0                                        // 0000000030C4: BF8600C0
	v_add_nc_u32_e32 v1 /*v769*/, 44, v11                      // 0000000030C8: 4A0216AC
	s_set_vgpr_msb 1                                           // 0000000030CC: BF860001
	s_cmp_eq_u32 s0, 1                                         // 0000000030D0: BF068100
	s_cbranch_scc1 1                                           // 0000000030D4: BFA20001 <vgpr_msb_gfx1250+0xdc>
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 14, 2), s1            // 0000000030D8: B9010B81
	v_mov_b32_e32 v9, v1                                       // 0000000030DC: 7E120301
	s_set_vgpr_msb 0x41                                        // 0000000030E0: BF860041
	s_getreg_b32 s6, hwreg(HW_REG_WAVE_MODE, 12, 8)            // 0000000030E4: B8863B01
	s_set_vgpr_msb 0                                           // 0000000030E8: BF860000
	v_dual_lshlrev_b32 v0, 7, v0 :: v_dual_mov_b32 v10, s6     // 0000000030EC: CF448087 00000006 0A000000
	s_clause 0x1                                               // 0000000030F8: BF850001
	global_store_b128 v0, v[4:7], s[4:5]                       // 0000000030FC: EE074004 02000000 00000000
	global_store_b96 v0, v[8:10], s[4:5] offset:16             // 000000003108: EE070004 04000000 00001000
	global_load_b32 v1, v3, s[2:3] offset:4                    // 000000003114: EE050002 00000001 00000403
	s_mov_b32 s6, 1                                            // 000000003120: BE860081
	s_wait_loadcnt 0x0                                         // 000000003124: BFC00000
	v_readfirstlane_b32 s1, v1                                 // 000000003128: 7E020501
	s_and_b32 s1, s1, 3                                        // 00000000312C: 8B018301
	s_wait_xcnt 0x1                                            // 000000003130: BFC50001
	v_add_nc_u32_e32 v1, 11, v11                               // 000000003134: 4A02168B
	s_set_vgpr_msb 64                                          // 000000003138: BF860040
	v_add_nc_u32_e32 v1 /*v257*/, 22, v11                      // 00000000313C: 4A021696
	s_set_vgpr_msb 0x80                                        // 000000003140: BF860080
	v_add_nc_u32_e32 v1 /*v513*/, 33, v11                      // 000000003144: 4A0216A1
	s_set_vgpr_msb 0xc0                                        // 000000003148: BF8600C0
	v_add_nc_u32_e32 v1 /*v769*/, 44, v11                      // 00000000314C: 4A0216AC
	s_set_vgpr_msb 0                                           // 000000003150: BF860000
	v_mov_b32_e32 v2, 0                                        // 000000003154: 7E040280
	s_set_vgpr_msb 64                                          // 000000003158: BF860040
	v_mov_b32_e32 v2 /*v258*/, 0                               // 00000000315C: 7E040280
	s_set_vgpr_msb 0x80                                        // 000000003160: BF860080
	v_mov_b32_e32 v2 /*v514*/, 0                               // 000000003164: 7E040280
	s_set_vgpr_msb 0xc0                                        // 000000003168: BF8600C0
	v_mov_b32_e32 v2 /*v770*/, 0                               // 00000000316C: 7E040280
	s_set_vgpr_msb 0                                           // 000000003170: BF860000
	s_lshl_b32 s20, s1, 2                                      // 000000003174: 84148201
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 12, 8), s20           // 000000003178: B9143B01
	v_mov_b32_e32 v4, v1                                       // 00000000317C: 7E080301
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 12, 8), s1            // 000000003180: B9013B01
	v_add_nc_u32_e32 v2, 55, v11                               // 000000003184: 4A0416B7
	s_set_vgpr_msb 0                                           // 000000003188: BF860000
	v_mov_b32_e32 v5, v2                                       // 00000000318C: 7E0A0302
	s_set_vgpr_msb 1                                           // 000000003190: BF860001
	v_mov_b32_e32 v6, v2 /*v258*/                              // 000000003194: 7E0C0302
	s_set_vgpr_msb 2                                           // 000000003198: BF860002
	v_mov_b32_e32 v7, v2 /*v514*/                              // 00000000319C: 7E0E0302
	s_set_vgpr_msb 3                                           // 0000000031A0: BF860003
	v_mov_b32_e32 v8, v2 /*v770*/                              // 0000000031A4: 7E100302
	s_set_vgpr_msb 0                                           // 0000000031A8: BF860000
	v_add_nc_u32_e32 v1, 11, v11                               // 0000000031AC: 4A02168B
	s_set_vgpr_msb 64                                          // 0000000031B0: BF860040
	v_add_nc_u32_e32 v1 /*v257*/, 22, v11                      // 0000000031B4: 4A021696
	s_set_vgpr_msb 0x80                                        // 0000000031B8: BF860080
	v_add_nc_u32_e32 v1 /*v513*/, 33, v11                      // 0000000031BC: 4A0216A1
	s_set_vgpr_msb 0xc0                                        // 0000000031C0: BF8600C0
	v_add_nc_u32_e32 v1 /*v769*/, 44, v11                      // 0000000031C4: 4A0216AC
	s_set_vgpr_msb 1                                           // 0000000031C8: BF860001
	s_cmp_eq_u32 s6, 1                                         // 0000000031CC: BF068106
	s_cbranch_scc1 1                                           // 0000000031D0: BFA20001 <vgpr_msb_gfx1250+0x1d8>
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 14, 2), s1            // 0000000031D4: B9010B81
	v_mov_b32_e32 v9, v1                                       // 0000000031D8: 7E120301
	s_set_vgpr_msb 0x41                                        // 0000000031DC: BF860041
	s_getreg_b32 s7, hwreg(HW_REG_WAVE_MODE, 12, 8)            // 0000000031E0: B8873B01
	s_set_vgpr_msb 0                                           // 0000000031E4: BF860000
	v_mov_b32_e32 v10, s7                                      // 0000000031E8: 7E140207
	s_clause 0x1                                               // 0000000031EC: BF850001
	global_store_b128 v0, v[4:7], s[4:5] offset:32             // 0000000031F0: EE074004 02000000 00002000
	global_store_b96 v0, v[8:10], s[4:5] offset:48             // 0000000031FC: EE070004 04000000 00003000
	global_load_b32 v1, v3, s[2:3] offset:8                    // 000000003208: EE050002 00000001 00000803
	s_wait_loadcnt 0x0                                         // 000000003214: BFC00000
	v_readfirstlane_b32 s1, v1                                 // 000000003218: 7E020501
	s_and_b32 s1, s1, 3                                        // 00000000321C: 8B018301
	s_wait_xcnt 0x1                                            // 000000003220: BFC50001
	v_add_nc_u32_e32 v1, 11, v11                               // 000000003224: 4A02168B
	s_set_vgpr_msb 64                                          // 000000003228: BF860040
	v_add_nc_u32_e32 v1 /*v257*/, 22, v11                      // 00000000322C: 4A021696
	s_set_vgpr_msb 0x80                                        // 000000003230: BF860080
	v_add_nc_u32_e32 v1 /*v513*/, 33, v11                      // 000000003234: 4A0216A1
	s_set_vgpr_msb 0xc0                                        // 000000003238: BF8600C0
	v_add_nc_u32_e32 v1 /*v769*/, 44, v11                      // 00000000323C: 4A0216AC
	s_set_vgpr_msb 0                                           // 000000003240: BF860000
	v_mov_b32_e32 v2, 0                                        // 000000003244: 7E040280
	s_set_vgpr_msb 64                                          // 000000003248: BF860040
	v_mov_b32_e32 v2 /*v258*/, 0                               // 00000000324C: 7E040280
	s_set_vgpr_msb 0x80                                        // 000000003250: BF860080
	v_mov_b32_e32 v2 /*v514*/, 0                               // 000000003254: 7E040280
	s_set_vgpr_msb 0xc0                                        // 000000003258: BF8600C0
	v_mov_b32_e32 v2 /*v770*/, 0                               // 00000000325C: 7E040280
	s_set_vgpr_msb 0                                           // 000000003260: BF860000
	s_lshl_b32 s20, s1, 2                                      // 000000003264: 84148201
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 12, 8), s20           // 000000003268: B9143B01
	v_mov_b32_e32 v4, v1                                       // 00000000326C: 7E080301
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 12, 8), s1            // 000000003270: B9013B01
	v_add_nc_u32_e32 v2, 55, v11                               // 000000003274: 4A0416B7
	s_set_vgpr_msb 0                                           // 000000003278: BF860000
	v_mov_b32_e32 v5, v2                                       // 00000000327C: 7E0A0302
	s_set_vgpr_msb 1                                           // 000000003280: BF860001
	v_mov_b32_e32 v6, v2 /*v258*/                              // 000000003284: 7E0C0302
	s_set_vgpr_msb 2                                           // 000000003288: BF860002
	v_mov_b32_e32 v7, v2 /*v514*/                              // 00000000328C: 7E0E0302
	s_set_vgpr_msb 3                                           // 000000003290: BF860003
	v_mov_b32_e32 v8, v2 /*v770*/                              // 000000003294: 7E100302
	s_set_vgpr_msb 0                                           // 000000003298: BF860000
	v_add_nc_u32_e32 v1, 11, v11                               // 00000000329C: 4A02168B
	s_set_vgpr_msb 64                                          // 0000000032A0: BF860040
	v_add_nc_u32_e32 v1 /*v257*/, 22, v11                      // 0000000032A4: 4A021696
	s_set_vgpr_msb 0x80                                        // 0000000032A8: BF860080
	v_add_nc_u32_e32 v1 /*v513*/, 33, v11                      // 0000000032AC: 4A0216A1
	s_set_vgpr_msb 0xc0                                        // 0000000032B0: BF8600C0
	v_add_nc_u32_e32 v1 /*v769*/, 44, v11                      // 0000000032B4: 4A0216AC
	s_set_vgpr_msb 1                                           // 0000000032B8: BF860001
	s_cmp_eq_u32 s0, 1                                         // 0000000032BC: BF068100
	s_cbranch_scc1 1                                           // 0000000032C0: BFA20001 <vgpr_msb_gfx1250+0x2c8>
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 14, 2), s1            // 0000000032C4: B9010B81
	v_mov_b32_e32 v9, v1                                       // 0000000032C8: 7E120301
	s_set_vgpr_msb 0x41                                        // 0000000032CC: BF860041
	s_getreg_b32 s7, hwreg(HW_REG_WAVE_MODE, 12, 8)            // 0000000032D0: B8873B01
	s_set_vgpr_msb 0                                           // 0000000032D4: BF860000
	v_mov_b32_e32 v10, s7                                      // 0000000032D8: 7E140207
	s_clause 0x1                                               // 0000000032DC: BF850001
	global_store_b128 v0, v[4:7], s[4:5] offset:64             // 0000000032E0: EE074004 02000000 00004000
	global_store_b96 v0, v[8:10], s[4:5] offset:80             // 0000000032EC: EE070004 04000000 00005000
	global_load_b32 v1, v3, s[2:3] offset:12                   // 0000000032F8: EE050002 00000001 00000C03
	s_wait_loadcnt 0x0                                         // 000000003304: BFC00000
	v_readfirstlane_b32 s0, v1                                 // 000000003308: 7E000501
	s_and_b32 s0, s0, 3                                        // 00000000330C: 8B008300
	s_wait_xcnt 0x1                                            // 000000003310: BFC50001
	v_add_nc_u32_e32 v1, 11, v11                               // 000000003314: 4A02168B
	s_set_vgpr_msb 64                                          // 000000003318: BF860040
	v_add_nc_u32_e32 v1 /*v257*/, 22, v11                      // 00000000331C: 4A021696
	s_set_vgpr_msb 0x80                                        // 000000003320: BF860080
	v_add_nc_u32_e32 v1 /*v513*/, 33, v11                      // 000000003324: 4A0216A1
	s_set_vgpr_msb 0xc0                                        // 000000003328: BF8600C0
	v_add_nc_u32_e32 v1 /*v769*/, 44, v11                      // 00000000332C: 4A0216AC
	s_set_vgpr_msb 0                                           // 000000003330: BF860000
	v_mov_b32_e32 v2, 0                                        // 000000003334: 7E040280
	s_set_vgpr_msb 64                                          // 000000003338: BF860040
	v_mov_b32_e32 v2 /*v258*/, 0                               // 00000000333C: 7E040280
	s_set_vgpr_msb 0x80                                        // 000000003340: BF860080
	v_mov_b32_e32 v2 /*v514*/, 0                               // 000000003344: 7E040280
	s_set_vgpr_msb 0xc0                                        // 000000003348: BF8600C0
	v_mov_b32_e32 v2 /*v770*/, 0                               // 00000000334C: 7E040280
	s_set_vgpr_msb 0                                           // 000000003350: BF860000
	s_lshl_b32 s20, s0, 2                                      // 000000003354: 84148200
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 12, 8), s20           // 000000003358: B9143B01
	v_mov_b32_e32 v4, v1                                       // 00000000335C: 7E080301
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 12, 8), s0            // 000000003360: B9003B01
	v_add_nc_u32_e32 v2, 55, v11                               // 000000003364: 4A0416B7
	s_set_vgpr_msb 0                                           // 000000003368: BF860000
	v_mov_b32_e32 v5, v2                                       // 00000000336C: 7E0A0302
	s_set_vgpr_msb 1                                           // 000000003370: BF860001
	v_mov_b32_e32 v6, v2 /*v258*/                              // 000000003374: 7E0C0302
	s_set_vgpr_msb 2                                           // 000000003378: BF860002
	v_mov_b32_e32 v7, v2 /*v514*/                              // 00000000337C: 7E0E0302
	s_set_vgpr_msb 3                                           // 000000003380: BF860003
	v_mov_b32_e32 v8, v2 /*v770*/                              // 000000003384: 7E100302
	s_set_vgpr_msb 0                                           // 000000003388: BF860000
	v_add_nc_u32_e32 v1, 11, v11                               // 00000000338C: 4A02168B
	s_set_vgpr_msb 64                                          // 000000003390: BF860040
	v_add_nc_u32_e32 v1 /*v257*/, 22, v11                      // 000000003394: 4A021696
	s_set_vgpr_msb 0x80                                        // 000000003398: BF860080
	v_add_nc_u32_e32 v1 /*v513*/, 33, v11                      // 00000000339C: 4A0216A1
	s_set_vgpr_msb 0xc0                                        // 0000000033A0: BF8600C0
	v_add_nc_u32_e32 v1 /*v769*/, 44, v11                      // 0000000033A4: 4A0216AC
	s_set_vgpr_msb 1                                           // 0000000033A8: BF860001
	s_cmp_eq_u32 s6, 1                                         // 0000000033AC: BF068106
	s_cbranch_scc1 1                                           // 0000000033B0: BFA20001 <vgpr_msb_gfx1250+0x3b8>
	s_setreg_b32 hwreg(HW_REG_WAVE_MODE, 14, 2), s0            // 0000000033B4: B9000B81
	v_mov_b32_e32 v9, v1                                       // 0000000033B8: 7E120301
	s_set_vgpr_msb 0x41                                        // 0000000033BC: BF860041
	s_getreg_b32 s1, hwreg(HW_REG_WAVE_MODE, 12, 8)            // 0000000033C0: B8813B01
	s_set_vgpr_msb 0                                           // 0000000033C4: BF860000
	v_mov_b32_e32 v10, s1                                      // 0000000033C8: 7E140201
	s_clause 0x1                                               // 0000000033CC: BF850001
	global_store_b128 v0, v[4:7], s[4:5] offset:96             // 0000000033D0: EE074004 02000000 00006000
	global_store_b96 v0, v[8:10], s[4:5] offset:112            // 0000000033DC: EE070004 04000000 00007000
	s_endpgm                                                   // 0000000033E8: BFB00000
	s_nop 0                                                    // 0000000033EC: BF800000
	s_nop 0                                                    // 0000000033F0: BF800000
	s_nop 0                                                    // 0000000033F4: BF800000
	s_nop 0                                                    // 0000000033F8: BF800000
	s_nop 0                                                    // 0000000033FC: BF800000

0000000000003400 <control_gfx1250>:
	s_load_b64 s[2:3], s[0:1], 0x0                             // 000000003400: F4002080 F8000000
	v_dual_mov_b32 v1, 7 :: v_dual_mov_b32 v2, 7               // 000000003408: CA100087 01020087
	v_cmp_eq_u32_e32 vcc_lo, 0, v0                             // 000000003410: 7C940080
	s_add_pc_i64 4                                             // 000000003414: BE804B84
	v_mov_b32_e32 v2, 9                                        // 000000003418: 7E040289
	s_and_saveexec_b32 s4, vcc_lo                              // 00000000341C: BE84206A
	s_cbranch_execz 5                                          // 000000003420: BFA50005 <control_gfx1250+0x38>
	v_mov_b32_e32 v0, 0                                        // 000000003424: 7E000280
	s_wait_kmcnt 0x0                                           // 000000003428: BFC70000
	global_store_b32 v0, v2, s[2:3]                            // 00000000342C: EE068002 01000000 00000000
	s_wait_xcnt 0x0                                            // 000000003438: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 00000000343C: 8C7E047E
	s_get_pc_i64 s[42:43]                                      // 000000003440: BEAA4700
	s_add_co_u32 s42, s42, 20                                  // 000000003444: 802AFF2A 00000014
	s_add_co_ci_u32 s43, s43, 0                                // 00000000344C: 822B802B
	s_rfe_i64 s[42:43]                                         // 000000003450: BE804A2A
	v_mov_b32_e32 v1, 9                                        // 000000003454: 7E020289
	s_and_saveexec_b32 s4, vcc_lo                              // 000000003458: BE84206A
	s_cbranch_execz 5                                          // 00000000345C: BFA50005 <control_gfx1250+0x74>
	v_mov_b32_e32 v0, 0                                        // 000000003460: 7E000280
	s_wait_kmcnt 0x0                                           // 000000003464: BFC70000
	global_store_b32 v0, v1, s[2:3] offset:4                   // 000000003468: EE068002 00800000 00000400
	s_wait_xcnt 0x0                                            // 000000003474: BFC50000
	s_or_b32 exec_lo, exec_lo, s4                              // 000000003478: 8C7E047E
	s_load_b32 s4, s[0:1], 0x18                                // 00000000347C: F4000100 F8000018
	s_alloc_vgpr 64                                            // 000000003484: BE8053C0
	s_cselect_b32 s10, 1, 0                                    // 000000003488: 980A8081
	s_dcache_inv                                               // 00000000348C: F4042000 00000000
	s_wait_xcnt 0x0                                            // 000000003494: BFC50000
	s_get_shader_cycles_u64 s[0:1]                             // 000000003498: BE800600
	s_wait_kmcnt 0x0                                           // 00000000349C: BFC70000
	s_cmp_lt_i32 s4, 1                                         // 0000000034A0: BF048104
	s_cbranch_scc1 9                                           // 0000000034A4: BFA20009 <control_gfx1250+0xcc>
	s_mov_b32 s5, 0                                            // 0000000034A8: BE850080
	s_sleep_var s5                                             // 0000000034AC: BE805805
	s_monitor_sleep 1                                          // 0000000034B0: BF840001
	s_ttracedata_imm 0x0                                       // 0000000034B4: BFBB0000
	s_sethalt 0                                                // 0000000034B8: BF820000
	s_add_co_i32 s5, s5, 1                                     // 0000000034BC: 81058105
	s_delay_alu instid0(SALU_CYCLE_1)                          // 0000000034C0: BF870009
	s_cmp_eq_u32 s4, s5                                        // 0000000034C4: BF060504
	s_cbranch_scc0 65528                                       // 0000000034C8: BFA1FFF8 <control_gfx1250+0xac>
	s_setreg_imm32_b32 hwreg(HW_REG_WAVE_STATE_PRIV, 24, 1), 1 // 0000000034CC: B9800604 00000001
	s_setreg_b32 hwreg(HW_REG_PERF_SNAPSHOT_DATA2, 0, 1), s4   // 0000000034D4: B9040010
	s_get_shader_cycles_u64 s[4:5]                             // 0000000034D8: BE840600
	s_sendmsg_rtn_b64 s[8:9], sendmsg(MSG_RTN_GET_REALTIME)    // 0000000034DC: BE884D83
	s_wait_kmcnt 0x0                                           // 0000000034E0: BFC70000
	s_sendmsg_rtn_b32 s11, sendmsg(MSG_RTN_GET_REALTIME)       // 0000000034E4: BE8B4C83
	s_wait_kmcnt 0x0                                           // 0000000034E8: BFC70000
	s_sendmsg_rtn_b64 s[6:7], sendmsg(MSG_RTN_GET_REALTIME)    // 0000000034EC: BE864D83
	s_wait_kmcnt 0x0                                           // 0000000034F0: BFC70000
	s_and_saveexec_b32 s12, vcc_lo                             // 0000000034F4: BE8C206A
	s_cbranch_execz 22                                         // 0000000034F8: BFA50016 <control_gfx1250+0x154>
	v_cmp_gt_u64_e64 s0, s[4:5], s[0:1]                        // 0000000034FC: D45C0000 00000004
	s_sub_co_i32 s11, s11, s8                                  // 000000003504: 818B080B
	s_sub_co_i32 s12, s6, s8                                   // 000000003508: 818C0806
	s_add_nc_u64 s[8:9], s[8:9], -1                            // 00000000350C: A988C108
	s_cmp_le_u32 s11, s12                                      // 000000003510: BF0B0C0B
	v_dual_mov_b32 v4, 0 :: v_dual_mov_b32 v0, s10             // 000000003514: CF208080 0000000A 00000004
	v_cndmask_b32_e64 v1, 0, 1, s0                             // 000000003520: D5010001 00010280
	v_cmp_gt_u64_e64 s0, s[6:7], s[8:9]                        // 000000003528: D45C0000 00001006
	s_cselect_b32 s11, -1, 0                                   // 000000003530: 980B80C1
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000003534: BF870009
	v_cndmask_b32_e64 v3, 0, 1, s11                            // 000000003538: D5010003 002D0280
	v_cndmask_b32_e64 v2, 0, 1, s0                             // 000000003540: D5010002 00010280
	global_store_b128 v4, v[0:3], s[2:3] offset:8              // 000000003548: EE074002 00000000 00000804
	s_endpgm                                                   // 000000003554: BFB00000
	s_code_end                                                 // 000000003558: BF9F0000
	s_code_end                                                 // 00000000355C: BF9F0000
	s_code_end                                                 // 000000003560: BF9F0000
	s_code_end                                                 // 000000003564: BF9F0000
	s_code_end                                                 // 000000003568: BF9F0000
	s_code_end                                                 // 00000000356C: BF9F0000
	s_code_end                                                 // 000000003570: BF9F0000
	s_code_end                                                 // 000000003574: BF9F0000
	s_code_end                                                 // 000000003578: BF9F0000
	s_code_end                                                 // 00000000357C: BF9F0000
	s_code_end                                                 // 000000003580: BF9F0000
	s_code_end                                                 // 000000003584: BF9F0000
	s_code_end                                                 // 000000003588: BF9F0000
	s_code_end                                                 // 00000000358C: BF9F0000
	s_code_end                                                 // 000000003590: BF9F0000
	s_code_end                                                 // 000000003594: BF9F0000
	s_code_end                                                 // 000000003598: BF9F0000
	s_code_end                                                 // 00000000359C: BF9F0000
	s_code_end                                                 // 0000000035A0: BF9F0000
	s_code_end                                                 // 0000000035A4: BF9F0000
	s_code_end                                                 // 0000000035A8: BF9F0000
	s_code_end                                                 // 0000000035AC: BF9F0000
	s_code_end                                                 // 0000000035B0: BF9F0000
	s_code_end                                                 // 0000000035B4: BF9F0000
	s_code_end                                                 // 0000000035B8: BF9F0000
	s_code_end                                                 // 0000000035BC: BF9F0000
	s_code_end                                                 // 0000000035C0: BF9F0000
	s_code_end                                                 // 0000000035C4: BF9F0000
	s_code_end                                                 // 0000000035C8: BF9F0000
	s_code_end                                                 // 0000000035CC: BF9F0000
	s_code_end                                                 // 0000000035D0: BF9F0000
	s_code_end                                                 // 0000000035D4: BF9F0000
	s_code_end                                                 // 0000000035D8: BF9F0000
	s_code_end                                                 // 0000000035DC: BF9F0000
	s_code_end                                                 // 0000000035E0: BF9F0000
	s_code_end                                                 // 0000000035E4: BF9F0000
	s_code_end                                                 // 0000000035E8: BF9F0000
	s_code_end                                                 // 0000000035EC: BF9F0000
	s_code_end                                                 // 0000000035F0: BF9F0000
	s_code_end                                                 // 0000000035F4: BF9F0000
	s_code_end                                                 // 0000000035F8: BF9F0000
	s_code_end                                                 // 0000000035FC: BF9F0000
	s_code_end                                                 // 000000003600: BF9F0000
	s_code_end                                                 // 000000003604: BF9F0000
	s_code_end                                                 // 000000003608: BF9F0000
	s_code_end                                                 // 00000000360C: BF9F0000
	s_code_end                                                 // 000000003610: BF9F0000
	s_code_end                                                 // 000000003614: BF9F0000
	s_code_end                                                 // 000000003618: BF9F0000
	s_code_end                                                 // 00000000361C: BF9F0000
	s_code_end                                                 // 000000003620: BF9F0000
	s_code_end                                                 // 000000003624: BF9F0000
	s_code_end                                                 // 000000003628: BF9F0000
	s_code_end                                                 // 00000000362C: BF9F0000
	s_code_end                                                 // 000000003630: BF9F0000
	s_code_end                                                 // 000000003634: BF9F0000
	s_code_end                                                 // 000000003638: BF9F0000
	s_code_end                                                 // 00000000363C: BF9F0000
	s_code_end                                                 // 000000003640: BF9F0000
	s_code_end                                                 // 000000003644: BF9F0000
	s_code_end                                                 // 000000003648: BF9F0000
	s_code_end                                                 // 00000000364C: BF9F0000
	s_code_end                                                 // 000000003650: BF9F0000
	s_code_end                                                 // 000000003654: BF9F0000
	s_code_end                                                 // 000000003658: BF9F0000
	s_code_end                                                 // 00000000365C: BF9F0000
	s_code_end                                                 // 000000003660: BF9F0000
	s_code_end                                                 // 000000003664: BF9F0000
	s_code_end                                                 // 000000003668: BF9F0000
	s_code_end                                                 // 00000000366C: BF9F0000
	s_code_end                                                 // 000000003670: BF9F0000
	s_code_end                                                 // 000000003674: BF9F0000
	s_code_end                                                 // 000000003678: BF9F0000
	s_code_end                                                 // 00000000367C: BF9F0000
	s_code_end                                                 // 000000003680: BF9F0000
	s_code_end                                                 // 000000003684: BF9F0000
	s_code_end                                                 // 000000003688: BF9F0000
	s_code_end                                                 // 00000000368C: BF9F0000
	s_code_end                                                 // 000000003690: BF9F0000
	s_code_end                                                 // 000000003694: BF9F0000
	s_code_end                                                 // 000000003698: BF9F0000
	s_code_end                                                 // 00000000369C: BF9F0000
	s_code_end                                                 // 0000000036A0: BF9F0000
	s_code_end                                                 // 0000000036A4: BF9F0000
	s_code_end                                                 // 0000000036A8: BF9F0000
	s_code_end                                                 // 0000000036AC: BF9F0000
	s_code_end                                                 // 0000000036B0: BF9F0000
	s_code_end                                                 // 0000000036B4: BF9F0000
	s_code_end                                                 // 0000000036B8: BF9F0000
	s_code_end                                                 // 0000000036BC: BF9F0000
	s_code_end                                                 // 0000000036C0: BF9F0000
	s_code_end                                                 // 0000000036C4: BF9F0000
	s_code_end                                                 // 0000000036C8: BF9F0000
	s_code_end                                                 // 0000000036CC: BF9F0000
	s_code_end                                                 // 0000000036D0: BF9F0000
	s_code_end                                                 // 0000000036D4: BF9F0000
	s_code_end                                                 // 0000000036D8: BF9F0000
	s_code_end                                                 // 0000000036DC: BF9F0000
	s_code_end                                                 // 0000000036E0: BF9F0000
	s_code_end                                                 // 0000000036E4: BF9F0000
	s_code_end                                                 // 0000000036E8: BF9F0000
	s_code_end                                                 // 0000000036EC: BF9F0000
	s_code_end                                                 // 0000000036F0: BF9F0000
	s_code_end                                                 // 0000000036F4: BF9F0000
	s_code_end                                                 // 0000000036F8: BF9F0000
	s_code_end                                                 // 0000000036FC: BF9F0000
