
/data/gfx1250/tdm.co:	file format elf64-amdgpu

Disassembly of section .text:

0000000000001700 <tdm_iterate>:
	v_lshlrev_b32_e32 v2, 2, v0                                // 000000001700: 30040082
	s_mov_b32 s3, exec_lo                                      // 000000001704: BE83007E
	v_cmpx_gt_u32_e32 64, v0                                   // 000000001708: 7D9800C0
	s_cbranch_execz 43                                         // 00000000170C: BFA5002B <tdm_iterate+0xbc>
	v_sub_nc_u32_e64 v1, 32, v0 clamp                          // 000000001710: D5268001 000200A0
	v_mov_b32_e32 v6, 0xdead                                   // 000000001718: 7E0C02FF 0000DEAD
	s_mov_b32 s6, 0                                            // 000000001720: BE860080
	s_mov_b32 s4, 0                                            // 000000001724: BE840080
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000001728: BF870092
	v_dual_lshlrev_b32 v3, 2, v0 :: v_dual_add_nc_u32 v1, 31, v1// 00000000172C: CF450082 0000009F 01000103
	v_lshrrev_b32_e32 v4, 5, v1                                // 000000001738: 32080285
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000173C: BF870091
	v_dual_add_nc_u32 v5, 2, v4 :: v_dual_mov_b32 v1, v4       // 000000001740: CF408082 00040104 01000005
	v_and_b32_e32 v5, 6, v5                                    // 00000000174C: 360A0A86
	s_branch 9                                                 // 000000001750: BFA00009 <tdm_iterate+0x78>
	s_or_b32 exec_lo, exec_lo, s2                              // 000000001754: 8C7E027E
	s_add_co_i32 s4, s4, 2                                     // 000000001758: 81048204
	v_add_nc_u32_e32 v3, 0x100, v3                             // 00000000175C: 4A0606FF 00000100
	v_cmp_eq_u32_e32 vcc_lo, s4, v5                            // 000000001764: 7C940A04
	s_or_b32 s6, vcc_lo, s6                                    // 000000001768: 8C06066A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000176C: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s6                        // 000000001770: 917E067E
	s_cbranch_execz 17                                         // 000000001774: BFA50011 <tdm_iterate+0xbc>
	s_mov_b32 s5, s4                                           // 000000001778: BE850004
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000177C: BF870009
	s_or_b64 s[8:9], s[4:5], lit64(0x100000000)                // 000000001780: 8C88FE04 00000000 00000001
	s_mov_b32 s5, exec_lo                                      // 00000000178C: BE85007E
	v_cmp_le_u32_e32 vcc_lo, s9, v1                            // 000000001790: 7C960209
	v_cmpx_le_u32_e64 s8, v4                                   // 000000001794: D4CB007E 00020808
	ds_store_b32 v3, v6                                        // 00000000179C: D8340000 00000603
	s_or_b32 exec_lo, exec_lo, s5                              // 0000000017A4: 8C7E057E
	s_and_saveexec_b32 s2, vcc_lo                              // 0000000017A8: BE82206A
	s_cbranch_execz 65513                                      // 0000000017AC: BFA5FFE9 <tdm_iterate+0x54>
	ds_store_b32 v3, v6 offset:128                             // 0000000017B0: D8340080 00000603
	s_branch 65510                                             // 0000000017B8: BFA0FFE6 <tdm_iterate+0x54>
	s_or_b32 exec_lo, exec_lo, s3                              // 0000000017BC: 8C7E037E
	s_mov_b32 s5, 0                                            // 0000000017C0: BE850080
	s_mov_b32 s2, exec_lo                                      // 0000000017C4: BE82007E
	v_cmpx_eq_u32_e32 0, v0                                    // 0000000017C8: 7D940080
	v_mov_b64_e32 v[4:5], lit64(0x500000005)                   // 0000000017CC: 7E083AFE 00000005 00000005
	v_mov_b32_e32 v1, 0                                        // 0000000017D8: 7E020280
	ds_store_b64 v1, v[4:5] offset:160                         // 0000000017DC: D93400A0 00000401
	s_or_b32 exec_lo, exec_lo, s2                              // 0000000017E4: 8C7E027E
	s_load_b128 s[0:3], s[0:1], 0x0                            // 0000000017E8: F4004000 F8000000
	s_mov_b32 s4, 1                                            // 0000000017F0: BE840081
	s_wait_dscnt 0x0                                           // 0000000017F4: BFC60000
	s_barrier_signal -1                                        // 0000000017F8: BE804EC1
	s_barrier_wait 0xffff                                      // 0000000017FC: BF94FFFF
	s_mov_b32 s13, 16                                          // 000000001800: BE8D0090
	s_mov_b32 s12, 2                                           // 000000001804: BE8C0082
	s_mov_b32 s11, 0x40000                                     // 000000001808: BE8B00FF 00040000
	s_mov_b32 s10, 0x640000                                    // 000000001810: BE8A00FF 00640000
	s_mov_b32 s9, 0x40014                                      // 000000001818: BE8900FF 00040014
	s_mov_b32 s8, 0xe0000                                      // 000000001820: BE8800FF 000E0000
	s_mov_b32 s14, s5                                          // 000000001828: BE8E0005
	s_mov_b32 s15, s5                                          // 00000000182C: BE8F0005
	s_mov_b32 s19, 0x20000                                     // 000000001830: BE9300FF 00020000
	s_mov_b32 s18, 4                                           // 000000001838: BE920084
	s_mov_b32 s17, 8                                           // 00000000183C: BE910088
	s_mov_b32 s20, s5                                          // 000000001840: BE940005
	s_mov_b32 s21, s5                                          // 000000001844: BE950005
	s_mov_b32 s16, s4                                          // 000000001848: BE900004
	s_mov_b32 s22, s5                                          // 00000000184C: BE960005
	s_wait_kmcnt 0x0                                           // 000000001850: BFC70000
	s_mov_b32 s6, s2                                           // 000000001854: BE860002
	s_mov_b32 s7, s3                                           // 000000001858: BE870003
	s_mov_b32 s23, s5                                          // 00000000185C: BE970005
	tensor_load_to_lds s[4:7], s[8:15], s[16:19], s[20:23]     // 000000001860: D0710001 00000000 14100804
	s_wait_tensorcnt 0x0                                       // 00000000186C: BFCB0000
	s_barrier_signal -1                                        // 000000001870: BE804EC1
	s_barrier_wait 0xffff                                      // 000000001874: BF94FFFF
	s_mov_b32 s2, exec_lo                                      // 000000001878: BE82007E
	v_cmpx_gt_u32_e32 34, v0                                   // 00000000187C: 7D9800A2
	s_cbranch_execz 31                                         // 000000001880: BFA5001F <tdm_iterate+0x200>
	v_dual_mov_b32 v3, 0 :: v_dual_bitop2_b32 v1, 32, v0 bitop3:0x40// 000000001884: CF212080 000000A0 01400003
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_2)// 000000001890: BF870111
	v_add_nc_u64_e32 v[4:5], s[0:1], v[2:3]                    // 000000001894: 50080400
	v_cmp_ne_u32_e64 s0, 0, v1                                 // 000000001898: D44D0000 00020280
	s_mov_b32 s1, 0                                            // 0000000018A0: BE810080
	v_cndmask_b32_e64 v1, 0, 1, s0                             // 0000000018A4: D5010001 00010280
	v_add_nc_u32_e32 v3, 32, v0                                // 0000000018AC: 4A0600A0
	v_cmp_lt_u32_e32 vcc_lo, 1, v0                             // 0000000018B0: 7C920081
	s_xor_b32 s0, s0, -1                                       // 0000000018B4: 8D00C100
	s_delay_alu instid0(VALU_DEP_3)                            // 0000000018B8: BF870003
	v_lshl_add_u32 v1, v1, 5, v2                               // 0000000018BC: D6460001 04090B01
	v_add_nc_u32_e32 v2, 0x80, v2                              // 0000000018C4: 4A0404FF 00000080
	v_mov_b32_e32 v0, v3                                       // 0000000018CC: 7E000303
	s_or_b32 s1, vcc_lo, s1                                    // 0000000018D0: 8C01016A
	ds_load_b32 v1, v1                                         // 0000000018D4: D8D80000 01000001
	s_wait_dscnt 0x0                                           // 0000000018DC: BFC60000
	global_store_b32 v[4:5], v1, off                           // 0000000018E0: EE06807C 00800000 00000004
	s_wait_xcnt 0x0                                            // 0000000018EC: BFC50000
	v_add_nc_u64_e32 v[4:5], 0x80, v[4:5]                      // 0000000018F0: 500808FF 00000080
	s_and_not1_b32 exec_lo, exec_lo, s1                        // 0000000018F8: 917E017E
	s_cbranch_execnz 65513                                     // 0000000018FC: BFA6FFE9 <tdm_iterate+0x1a4>
	s_endpgm                                                   // 000000001900: BFB00000
	s_code_end                                                 // 000000001904: BF9F0000
	s_code_end                                                 // 000000001908: BF9F0000
	s_code_end                                                 // 00000000190C: BF9F0000
	s_code_end                                                 // 000000001910: BF9F0000
	s_code_end                                                 // 000000001914: BF9F0000
	s_code_end                                                 // 000000001918: BF9F0000
	s_code_end                                                 // 00000000191C: BF9F0000
	s_code_end                                                 // 000000001920: BF9F0000
	s_code_end                                                 // 000000001924: BF9F0000
	s_code_end                                                 // 000000001928: BF9F0000
	s_code_end                                                 // 00000000192C: BF9F0000
	s_code_end                                                 // 000000001930: BF9F0000
	s_code_end                                                 // 000000001934: BF9F0000
	s_code_end                                                 // 000000001938: BF9F0000
	s_code_end                                                 // 00000000193C: BF9F0000
	s_code_end                                                 // 000000001940: BF9F0000
	s_code_end                                                 // 000000001944: BF9F0000
	s_code_end                                                 // 000000001948: BF9F0000
	s_code_end                                                 // 00000000194C: BF9F0000
	s_code_end                                                 // 000000001950: BF9F0000
	s_code_end                                                 // 000000001954: BF9F0000
	s_code_end                                                 // 000000001958: BF9F0000
	s_code_end                                                 // 00000000195C: BF9F0000
	s_code_end                                                 // 000000001960: BF9F0000
	s_code_end                                                 // 000000001964: BF9F0000
	s_code_end                                                 // 000000001968: BF9F0000
	s_code_end                                                 // 00000000196C: BF9F0000
	s_code_end                                                 // 000000001970: BF9F0000
	s_code_end                                                 // 000000001974: BF9F0000
	s_code_end                                                 // 000000001978: BF9F0000
	s_code_end                                                 // 00000000197C: BF9F0000
	s_code_end                                                 // 000000001980: BF9F0000
	s_code_end                                                 // 000000001984: BF9F0000
	s_code_end                                                 // 000000001988: BF9F0000
	s_code_end                                                 // 00000000198C: BF9F0000
	s_code_end                                                 // 000000001990: BF9F0000
	s_code_end                                                 // 000000001994: BF9F0000
	s_code_end                                                 // 000000001998: BF9F0000
	s_code_end                                                 // 00000000199C: BF9F0000
	s_code_end                                                 // 0000000019A0: BF9F0000
	s_code_end                                                 // 0000000019A4: BF9F0000
	s_code_end                                                 // 0000000019A8: BF9F0000
	s_code_end                                                 // 0000000019AC: BF9F0000
	s_code_end                                                 // 0000000019B0: BF9F0000
	s_code_end                                                 // 0000000019B4: BF9F0000
	s_code_end                                                 // 0000000019B8: BF9F0000
	s_code_end                                                 // 0000000019BC: BF9F0000
	s_code_end                                                 // 0000000019C0: BF9F0000
	s_code_end                                                 // 0000000019C4: BF9F0000
	s_code_end                                                 // 0000000019C8: BF9F0000
	s_code_end                                                 // 0000000019CC: BF9F0000
	s_code_end                                                 // 0000000019D0: BF9F0000
	s_code_end                                                 // 0000000019D4: BF9F0000
	s_code_end                                                 // 0000000019D8: BF9F0000
	s_code_end                                                 // 0000000019DC: BF9F0000
	s_code_end                                                 // 0000000019E0: BF9F0000
	s_code_end                                                 // 0000000019E4: BF9F0000
	s_code_end                                                 // 0000000019E8: BF9F0000
	s_code_end                                                 // 0000000019EC: BF9F0000
	s_code_end                                                 // 0000000019F0: BF9F0000
	s_code_end                                                 // 0000000019F4: BF9F0000
	s_code_end                                                 // 0000000019F8: BF9F0000
	s_code_end                                                 // 0000000019FC: BF9F0000
	s_code_end                                                 // 000000001A00: BF9F0000
	s_code_end                                                 // 000000001A04: BF9F0000
	s_code_end                                                 // 000000001A08: BF9F0000
	s_code_end                                                 // 000000001A0C: BF9F0000
	s_code_end                                                 // 000000001A10: BF9F0000
	s_code_end                                                 // 000000001A14: BF9F0000
	s_code_end                                                 // 000000001A18: BF9F0000
	s_code_end                                                 // 000000001A1C: BF9F0000
	s_code_end                                                 // 000000001A20: BF9F0000
	s_code_end                                                 // 000000001A24: BF9F0000
	s_code_end                                                 // 000000001A28: BF9F0000
	s_code_end                                                 // 000000001A2C: BF9F0000
	s_code_end                                                 // 000000001A30: BF9F0000
	s_code_end                                                 // 000000001A34: BF9F0000
	s_code_end                                                 // 000000001A38: BF9F0000
	s_code_end                                                 // 000000001A3C: BF9F0000
	s_code_end                                                 // 000000001A40: BF9F0000
	s_code_end                                                 // 000000001A44: BF9F0000
	s_code_end                                                 // 000000001A48: BF9F0000
	s_code_end                                                 // 000000001A4C: BF9F0000
	s_code_end                                                 // 000000001A50: BF9F0000
	s_code_end                                                 // 000000001A54: BF9F0000
	s_code_end                                                 // 000000001A58: BF9F0000
	s_code_end                                                 // 000000001A5C: BF9F0000
	s_code_end                                                 // 000000001A60: BF9F0000
	s_code_end                                                 // 000000001A64: BF9F0000
	s_code_end                                                 // 000000001A68: BF9F0000
	s_code_end                                                 // 000000001A6C: BF9F0000
	s_code_end                                                 // 000000001A70: BF9F0000
	s_code_end                                                 // 000000001A74: BF9F0000
	s_code_end                                                 // 000000001A78: BF9F0000
	s_code_end                                                 // 000000001A7C: BF9F0000
	s_code_end                                                 // 000000001A80: BF9F0000
	s_code_end                                                 // 000000001A84: BF9F0000
	s_code_end                                                 // 000000001A88: BF9F0000
	s_code_end                                                 // 000000001A8C: BF9F0000
	s_code_end                                                 // 000000001A90: BF9F0000
	s_code_end                                                 // 000000001A94: BF9F0000
	s_code_end                                                 // 000000001A98: BF9F0000
	s_code_end                                                 // 000000001A9C: BF9F0000
	s_code_end                                                 // 000000001AA0: BF9F0000
	s_code_end                                                 // 000000001AA4: BF9F0000
	s_code_end                                                 // 000000001AA8: BF9F0000
	s_code_end                                                 // 000000001AAC: BF9F0000
	s_code_end                                                 // 000000001AB0: BF9F0000
	s_code_end                                                 // 000000001AB4: BF9F0000
	s_code_end                                                 // 000000001AB8: BF9F0000
	s_code_end                                                 // 000000001ABC: BF9F0000
	s_code_end                                                 // 000000001AC0: BF9F0000
	s_code_end                                                 // 000000001AC4: BF9F0000
	s_code_end                                                 // 000000001AC8: BF9F0000
	s_code_end                                                 // 000000001ACC: BF9F0000
	s_code_end                                                 // 000000001AD0: BF9F0000
	s_code_end                                                 // 000000001AD4: BF9F0000
	s_code_end                                                 // 000000001AD8: BF9F0000
	s_code_end                                                 // 000000001ADC: BF9F0000
	s_code_end                                                 // 000000001AE0: BF9F0000
	s_code_end                                                 // 000000001AE4: BF9F0000
	s_code_end                                                 // 000000001AE8: BF9F0000
	s_code_end                                                 // 000000001AEC: BF9F0000
	s_code_end                                                 // 000000001AF0: BF9F0000
	s_code_end                                                 // 000000001AF4: BF9F0000
	s_code_end                                                 // 000000001AF8: BF9F0000
	s_code_end                                                 // 000000001AFC: BF9F0000
