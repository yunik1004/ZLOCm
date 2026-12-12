
/data/gfx950/scalar.co:	file format elf64-amdgpu

Disassembly of section .text:

0000000000002b00 <lane_masks>:
	s_load_dword s18, s[0:1], 0x18                             // 000000002B00: C0020480 00000018
	s_waitcnt lgkmcnt(0)                                       // 000000002B08: BF8CC07F
	s_cmp_lt_i32 s18, 1                                        // 000000002B0C: BF048112
	s_cbranch_scc1 156                                         // 000000002B10: BF85009C <lane_masks+0x284>
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000002B14: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 000000002B1C: C0060080 00000010
	s_mov_b32 s1, 0                                            // 000000002B24: BE810080
	v_mov_b32_e32 v2, 0                                        // 000000002B28: 7E040280
	v_cmp_eq_u32_e32 vcc, 0, v0                                // 000000002B2C: 7D940080
	v_mov_b32_e32 v4, v2                                       // 000000002B30: 7E080302
	v_mov_b32_e32 v5, v2                                       // 000000002B34: 7E0A0302
	v_mov_b32_e32 v6, v2                                       // 000000002B38: 7E0C0302
	s_mov_b32 s0, s1                                           // 000000002B3C: BE800001
	s_branch 9                                                 // 000000002B40: BF820009 <lane_masks+0x68>
	s_or_b64 exec, exec, s[8:9]                                // 000000002B44: 87FE087E
	s_add_i32 s18, s18, -1                                     // 000000002B48: 8112C112
	s_add_i32 s0, s0, 48                                       // 000000002B4C: 8100B000
	s_add_u32 s6, s6, 4                                        // 000000002B50: 80068406
	s_addc_u32 s7, s7, 0                                       // 000000002B54: 82078007
	s_add_u32 s2, s2, 4                                        // 000000002B58: 80028402
	s_addc_u32 s3, s3, 0                                       // 000000002B5C: 82038003
	s_cmp_eq_u32 s18, 0                                        // 000000002B60: BF068012
	s_cbranch_scc1 135                                         // 000000002B64: BF850087 <lane_masks+0x284>
	s_waitcnt lgkmcnt(0)                                       // 000000002B68: BF8CC07F
	global_load_dword v0, v2, s[6:7]                           // 000000002B6C: DC508000 00060002
	global_load_dword v1, v2, s[2:3]                           // 000000002B74: DC508000 01020002
	s_waitcnt vmcnt(1)                                         // 000000002B7C: BF8C0F71
	v_readfirstlane_b32 s8, v0                                 // 000000002B80: 7E100500
	s_waitcnt vmcnt(0)                                         // 000000002B84: BF8C0F70
	v_readfirstlane_b32 s9, v1                                 // 000000002B88: 7E120501
	s_and_b32 s19, s8, 3                                       // 000000002B8C: 86138308
	s_lshl_b32 s10, s8, 1                                      // 000000002B90: 8E0A8108
	s_wqm_b32 s43, s8                                          // 000000002B94: BEAB0608
	s_cselect_b32 s42, 1, 0                                    // 000000002B98: 852A8081
	s_and_b32 s44, s10, 2                                      // 000000002B9C: 862C820A
	s_wqm_b64 s[16:17], s[8:9]                                 // 000000002BA0: BE900708
	s_nop 0                                                    // 000000002BA4: BF800000
	s_quadmask_b32 s41, s8                                     // 000000002BA8: BEA92808
	s_nop 0                                                    // 000000002BAC: BF800000
	s_quadmask_b64 s[14:15], s[8:9]                            // 000000002BB0: BE8E2908
	s_bitreplicate_b64_b32 s[12:13], s8                        // 000000002BB4: BE8C3708
	s_nop 0                                                    // 000000002BB8: BF800000
	s_mov_b32 s20, s9                                          // 000000002BBC: BE940009
	s_add_u32 s21, s9, 1                                       // 000000002BC0: 80158109
	s_add_u32 s22, s9, 2                                       // 000000002BC4: 80168209
	s_add_u32 s23, s9, 3                                       // 000000002BC8: 80178309
	s_mov_b32 m0, s19                                          // 000000002BCC: BEFC0013
	s_movrels_b32 s40, s20                                     // 000000002BD0: BEA82A14
	s_mov_b32 m0, s44                                          // 000000002BD4: BEFC002C
	s_movrels_b64 s[10:11], s[20:21]                           // 000000002BD8: BE8A2B14
	s_nop 0                                                    // 000000002BDC: BF800000
	s_mov_b64 s[20:21], 0                                      // 000000002BE0: BE940180
	s_mov_b64 s[22:23], 0                                      // 000000002BE4: BE960180
	s_mov_b32 m0, s19                                          // 000000002BE8: BEFC0013
	s_movreld_b32 s20, s9                                      // 000000002BEC: BE942C09
	s_mov_b32 s39, s20                                         // 000000002BF0: BEA70014
	s_mov_b32 s38, s21                                         // 000000002BF4: BEA60015
	s_mov_b32 s37, s22                                         // 000000002BF8: BEA50016
	s_mov_b32 s35, s23                                         // 000000002BFC: BEA30017
	s_nop 0                                                    // 000000002C00: BF800000
	s_mov_b64 s[20:21], 0                                      // 000000002C04: BE940180
	s_mov_b64 s[22:23], 0                                      // 000000002C08: BE960180
	s_mov_b32 m0, s44                                          // 000000002C0C: BEFC002C
	s_movreld_b64 s[20:21], s[8:9]                             // 000000002C10: BE942D08
	s_mov_b32 s36, s20                                         // 000000002C14: BEA40014
	s_mov_b32 s34, s21                                         // 000000002C18: BEA20015
	s_mov_b32 s33, s22                                         // 000000002C1C: BEA10016
	s_mov_b32 s31, s23                                         // 000000002C20: BE9F0017
	s_nop 0                                                    // 000000002C24: BF800000
	s_mov_b64 s[20:21], 0                                      // 000000002C28: BE940180
	s_mov_b64 s[22:23], 0                                      // 000000002C2C: BE960180
	s_mov_b32 m0, s19                                          // 000000002C30: BEFC0013
	s_movreld_b32 s20, 7                                       // 000000002C34: BE942C87
	s_mov_b32 s30, s20                                         // 000000002C38: BE9E0014
	s_mov_b32 s29, s21                                         // 000000002C3C: BE9D0015
	s_mov_b32 s28, s22                                         // 000000002C40: BE9C0016
	s_mov_b32 s26, s23                                         // 000000002C44: BE9A0017
	s_nop 0                                                    // 000000002C48: BF800000
	s_mov_b64 s[20:21], 0                                      // 000000002C4C: BE940180
	s_mov_b64 s[22:23], 0                                      // 000000002C50: BE960180
	s_mov_b32 m0, s44                                          // 000000002C54: BEFC002C
	s_movreld_b64 s[20:21], -2                                 // 000000002C58: BE942DC2
	s_mov_b32 s27, s20                                         // 000000002C5C: BE9B0014
	s_mov_b32 s25, s21                                         // 000000002C60: BE990015
	s_mov_b32 s24, s22                                         // 000000002C64: BE980016
	s_mov_b32 s19, s23                                         // 000000002C68: BE930017
	s_and_saveexec_b64 s[8:9], vcc                             // 000000002C6C: BE88206A
	s_cbranch_execz 65460                                      // 000000002C70: BF88FFB4 <lane_masks+0x44>
	s_lshl_b64 s[20:21], s[0:1], 2                             // 000000002C74: 8E948200
	s_add_u32 s20, s4, s20                                     // 000000002C78: 80141404
	s_addc_u32 s21, s5, s21                                    // 000000002C7C: 82151505
	v_mov_b32_e32 v8, s43                                      // 000000002C80: 7E10022B
	v_mov_b32_e32 v9, s42                                      // 000000002C84: 7E12022A
	v_mov_b32_e32 v10, s16                                     // 000000002C88: 7E140210
	v_mov_b32_e32 v11, s17                                     // 000000002C8C: 7E160211
	global_store_dwordx4 v2, v[8:11], s[20:21]                 // 000000002C90: DC7C8000 00140802
	v_mov_b32_e32 v0, s33                                      // 000000002C98: 7E000221
	v_mov_b32_e32 v1, s31                                      // 000000002C9C: 7E02021F
	v_mov_b32_e32 v8, s41                                      // 000000002CA0: 7E100229
	v_mov_b32_e32 v9, s14                                      // 000000002CA4: 7E12020E
	v_mov_b32_e32 v10, s15                                     // 000000002CA8: 7E14020F
	global_store_dwordx3 v2, v[8:10], s[20:21] offset:16       // 000000002CAC: DC788010 00140802
	v_mov_b32_e32 v11, s38                                     // 000000002CB4: 7E160226
	v_mov_b32_e32 v3, v2                                       // 000000002CB8: 7E060302
	v_mov_b32_e32 v8, s12                                      // 000000002CBC: 7E10020C
	v_mov_b32_e32 v9, s13                                      // 000000002CC0: 7E12020D
	v_mov_b32_e32 v10, s40                                     // 000000002CC4: 7E140228
	global_store_dwordx3 v2, v[8:10], s[20:21] offset:28       // 000000002CC8: DC78801C 00140802
	s_mov_b32 s12, s1                                          // 000000002CD0: BE8C0001
	s_mov_b32 s13, s1                                          // 000000002CD4: BE8D0001
	v_mov_b32_e32 v8, s10                                      // 000000002CD8: 7E10020A
	v_mov_b32_e32 v9, s11                                      // 000000002CDC: 7E12020B
	v_mov_b32_e32 v10, s39                                     // 000000002CE0: 7E140227
	global_store_dwordx4 v2, v[8:11], s[20:21] offset:40       // 000000002CE4: DC7C8028 00140802
	s_mov_b32 s14, s1                                          // 000000002CEC: BE8E0001
	s_mov_b32 s15, s1                                          // 000000002CF0: BE8F0001
	v_mov_b32_e32 v8, s37                                      // 000000002CF4: 7E100225
	v_mov_b32_e32 v9, s35                                      // 000000002CF8: 7E120223
	v_mov_b32_e32 v10, s36                                     // 000000002CFC: 7E140224
	v_mov_b32_e32 v11, s34                                     // 000000002D00: 7E160222
	global_store_dwordx4 v2, v[8:11], s[20:21] offset:56       // 000000002D04: DC7C8038 00140802
	global_store_dwordx4 v2, v[0:3], s[20:21] offset:72        // 000000002D0C: DC7C8048 00140002
	s_nop 0                                                    // 000000002D14: BF800000
	v_mov_b32_e32 v8, s29                                      // 000000002D18: 7E10021D
	v_mov_b32_e32 v9, s28                                      // 000000002D1C: 7E12021C
	v_mov_b32_e32 v10, s26                                     // 000000002D20: 7E14021A
	v_mov_b32_e32 v11, s27                                     // 000000002D24: 7E16021B
	global_store_dwordx4 v2, v[8:11], s[20:21] offset:104      // 000000002D28: DC7C8068 00140802
	v_mov_b32_e32 v3, s30                                      // 000000002D30: 7E06021E
	v_mov_b32_e32 v0, v2                                       // 000000002D34: 7E000302
	v_mov_b32_e32 v8, s25                                      // 000000002D38: 7E100219
	v_mov_b32_e32 v9, s24                                      // 000000002D3C: 7E120218
	v_mov_b32_e32 v10, s19                                     // 000000002D40: 7E140213
	global_store_dwordx3 v2, v[8:10], s[20:21] offset:120      // 000000002D44: DC788078 00140802
	v_mov_b32_e32 v1, v2                                       // 000000002D4C: 7E020302
	global_store_dwordx4 v2, v[0:3], s[20:21] offset:88        // 000000002D50: DC7C8058 00140002
	v_mov_b64_e32 v[8:9], s[12:13]                             // 000000002D58: 7E10700C
	v_mov_b64_e32 v[10:11], s[14:15]                           // 000000002D5C: 7E14700E
	global_store_dwordx4 v2, v[8:11], s[20:21] offset:132      // 000000002D60: DC7C8084 00140802
	global_store_dwordx4 v2, v[8:11], s[20:21] offset:148      // 000000002D68: DC7C8094 00140802
	global_store_dwordx4 v2, v[8:11], s[20:21] offset:164      // 000000002D70: DC7C80A4 00140802
	global_store_dwordx3 v2, v[4:6], s[20:21] offset:180       // 000000002D78: DC7880B4 00140402
	s_branch 65392                                             // 000000002D80: BF82FF70 <lane_masks+0x44>
	s_endpgm                                                   // 000000002D84: BF810000
	s_nop 0                                                    // 000000002D88: BF800000
	s_nop 0                                                    // 000000002D8C: BF800000
	s_nop 0                                                    // 000000002D90: BF800000
	s_nop 0                                                    // 000000002D94: BF800000
	s_nop 0                                                    // 000000002D98: BF800000
	s_nop 0                                                    // 000000002D9C: BF800000
	s_nop 0                                                    // 000000002DA0: BF800000
	s_nop 0                                                    // 000000002DA4: BF800000
	s_nop 0                                                    // 000000002DA8: BF800000
	s_nop 0                                                    // 000000002DAC: BF800000
	s_nop 0                                                    // 000000002DB0: BF800000
	s_nop 0                                                    // 000000002DB4: BF800000
	s_nop 0                                                    // 000000002DB8: BF800000
	s_nop 0                                                    // 000000002DBC: BF800000
	s_nop 0                                                    // 000000002DC0: BF800000
	s_nop 0                                                    // 000000002DC4: BF800000
	s_nop 0                                                    // 000000002DC8: BF800000
	s_nop 0                                                    // 000000002DCC: BF800000
	s_nop 0                                                    // 000000002DD0: BF800000
	s_nop 0                                                    // 000000002DD4: BF800000
	s_nop 0                                                    // 000000002DD8: BF800000
	s_nop 0                                                    // 000000002DDC: BF800000
	s_nop 0                                                    // 000000002DE0: BF800000
	s_nop 0                                                    // 000000002DE4: BF800000
	s_nop 0                                                    // 000000002DE8: BF800000
	s_nop 0                                                    // 000000002DEC: BF800000
	s_nop 0                                                    // 000000002DF0: BF800000
	s_nop 0                                                    // 000000002DF4: BF800000
	s_nop 0                                                    // 000000002DF8: BF800000
	s_nop 0                                                    // 000000002DFC: BF800000

0000000000002e00 <modes>:
	s_load_dword s8, s[0:1], 0x2c                              // 000000002E00: C0020200 0000002C
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000002E08: C00A0100 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x10                        // 000000002E10: C0060080 00000010
	v_mov_b32_e32 v3, 0                                        // 000000002E18: 7E060280
	v_lshlrev_b32_e32 v2, 2, v0                                // 000000002E1C: 24040082
	s_mov_b32 s1, 0                                            // 000000002E20: BE810080
	s_waitcnt lgkmcnt(0)                                       // 000000002E24: BF8CC07F
	s_and_b32 s8, s8, 0xffff                                   // 000000002E28: 8608FF08 0000FFFF
	v_lshl_add_u64 v[4:5], s[6:7], 0, v[2:3]                   // 000000002E30: D2080004 04090006
	s_lshl_b32 s0, s8, 2                                       // 000000002E38: 8E008208
	v_lshl_add_u64 v[4:5], v[4:5], 0, s[0:1]                   // 000000002E3C: D2080004 00010104
	global_load_dword v28, v2, s[6:7]                          // 000000002E44: DC508000 1C060002
	global_load_dword v29, v[4:5], off                         // 000000002E4C: DC508000 1D7F0004
	s_lshl_b32 s6, s8, 4                                       // 000000002E54: 8E068408
	s_add_i32 s6, s6, s8                                       // 000000002E58: 81060806
	v_lshl_add_u64 v[4:5], s[4:5], 0, v[2:3]                   // 000000002E5C: D2080004 04090004
	v_add_u32_e32 v0, s6, v0                                   // 000000002E64: 68000006
	v_lshl_add_u64 v[4:5], v[4:5], 0, s[0:1]                   // 000000002E68: D2080004 00010104
	v_lshlrev_b32_e32 v6, 2, v0                                // 000000002E70: 240C0082
	v_mad_u64_u32 v[0:1], s[0:1], s8, -15, v[0:1]              // 000000002E74: D1E80000 04019E08
	s_getreg_b32 s7, hwreg(HW_REG_MODE, 0, 8)                  // 000000002E7C: B8873801
	v_mov_b32_e32 v1, v3                                       // 000000002E80: 7E020303
	v_mov_b32_e32 v7, s7                                       // 000000002E84: 7E0E0207
	global_store_dword v6, v7, s[4:5]                          // 000000002E88: DC708000 00040706
	v_lshl_add_u64 v[6:7], v[0:1], 2, s[4:5]                   // 000000002E90: D2080006 00110500
	s_movk_i32 s0, 0xffd8                                      // 000000002E98: B000FFD8
	s_waitcnt vmcnt(1)                                         // 000000002E9C: BF8C0F71
	s_setreg_imm32_b32 hwreg(HW_REG_MODE, 0, 2), 0             // 000000002EA0: BA000801 00000000
	v_add_f32_e32 v1, v28, v29                                 // 000000002EA8: 02023B1C
	s_setreg_b32 hwreg(HW_REG_MODE, 0, 8), s7                  // 000000002EAC: B9073801
	global_store_dword v2, v1, s[4:5]                          // 000000002EB0: DC708000 00040102
	s_setreg_imm32_b32 hwreg(HW_REG_MODE, 0, 2), 1             // 000000002EB8: BA000801 00000001
	v_add_f32_e32 v1, v28, v29                                 // 000000002EC0: 02023B1C
	s_setreg_b32 hwreg(HW_REG_MODE, 0, 8), s7                  // 000000002EC4: B9073801
	v_add_u32_e32 v2, s8, v0                                   // 000000002EC8: 68040008
	global_store_dword v[4:5], v1, off                         // 000000002ECC: DC708000 007F0104
	s_setreg_imm32_b32 hwreg(HW_REG_MODE, 0, 2), 2             // 000000002ED4: BA000801 00000002
	v_add_f32_e32 v4, v28, v29                                 // 000000002EDC: 02083B1C
	s_setreg_b32 hwreg(HW_REG_MODE, 0, 8), s7                  // 000000002EE0: B9073801
	v_lshl_add_u64 v[0:1], v[2:3], 2, s[4:5]                   // 000000002EE4: D2080000 00110502
	v_add_u32_e32 v2, s8, v2                                   // 000000002EEC: 68040408
	global_store_dword v[6:7], v4, off                         // 000000002EF0: DC708000 007F0406
	v_lshl_add_u64 v[4:5], v[2:3], 2, s[4:5]                   // 000000002EF8: D2080004 00110502
	v_add_u32_e32 v2, s8, v2                                   // 000000002F00: 68040408
	s_setreg_imm32_b32 hwreg(HW_REG_MODE, 0, 2), 3             // 000000002F04: BA000801 00000003
	v_add_f32_e32 v6, v28, v29                                 // 000000002F0C: 020C3B1C
	s_setreg_b32 hwreg(HW_REG_MODE, 0, 8), s7                  // 000000002F10: B9073801
	global_store_dword v[0:1], v6, off                         // 000000002F14: DC708000 007F0600
	v_lshl_add_u64 v[0:1], v[2:3], 2, s[4:5]                   // 000000002F1C: D2080000 00110502
	v_add_u32_e32 v2, s8, v2                                   // 000000002F24: 68040408
	s_setreg_imm32_b32 hwreg(HW_REG_MODE, 0, 2), 0             // 000000002F28: BA000801 00000000
	v_mul_f32_e32 v6, v28, v29                                 // 000000002F30: 0A0C3B1C
	s_setreg_b32 hwreg(HW_REG_MODE, 0, 8), s7                  // 000000002F34: B9073801
	global_store_dword v[4:5], v6, off                         // 000000002F38: DC708000 007F0604
	v_lshl_add_u64 v[4:5], v[2:3], 2, s[4:5]                   // 000000002F40: D2080004 00110502
	v_add_u32_e32 v2, s8, v2                                   // 000000002F48: 68040408
	s_setreg_imm32_b32 hwreg(HW_REG_MODE, 0, 2), 1             // 000000002F4C: BA000801 00000001
	v_mul_f32_e32 v6, v28, v29                                 // 000000002F54: 0A0C3B1C
	s_setreg_b32 hwreg(HW_REG_MODE, 0, 8), s7                  // 000000002F58: B9073801
	global_store_dword v[0:1], v6, off                         // 000000002F5C: DC708000 007F0600
	v_lshl_add_u64 v[0:1], v[2:3], 2, s[4:5]                   // 000000002F64: D2080000 00110502
	s_setreg_imm32_b32 hwreg(HW_REG_MODE, 0, 2), 2             // 000000002F6C: BA000801 00000002
	v_mul_f32_e32 v6, v28, v29                                 // 000000002F74: 0A0C3B1C
	s_setreg_b32 hwreg(HW_REG_MODE, 0, 8), s7                  // 000000002F78: B9073801
	global_store_dword v[4:5], v6, off                         // 000000002F7C: DC708000 007F0604
	s_setreg_imm32_b32 hwreg(HW_REG_MODE, 0, 2), 3             // 000000002F84: BA000801 00000003
	v_mul_f32_e32 v4, v28, v29                                 // 000000002F8C: 0A083B1C
	s_setreg_b32 hwreg(HW_REG_MODE, 0, 8), s7                  // 000000002F90: B9073801
	global_store_dword v[0:1], v4, off                         // 000000002F94: DC708000 007F0400
	global_load_dwordx4 v[4:7], v3, s[2:3]                     // 000000002F9C: DC5C8000 04020003
	v_cvt_f64_f32_e32 v[8:9], v29                              // 000000002FA4: 7E10211D
	v_add_u32_e32 v2, s8, v2                                   // 000000002FA8: 68040408
	v_ldexp_f64 v[8:9], v[8:9], s0                             // 000000002FAC: D2840008 00000108
	v_lshl_add_u64 v[10:11], v[2:3], 2, s[4:5]                 // 000000002FB4: D208000A 00110502
	v_add_u32_e32 v2, s8, v2                                   // 000000002FBC: 68040408
	v_lshl_add_u64 v[12:13], v[2:3], 2, s[4:5]                 // 000000002FC0: D208000C 00110502
	v_add_u32_e32 v2, s8, v2                                   // 000000002FC8: 68040408
	v_lshl_add_u64 v[14:15], v[2:3], 2, s[4:5]                 // 000000002FCC: D208000E 00110502
	v_add_u32_e32 v2, s8, v2                                   // 000000002FD4: 68040408
	v_lshl_add_u64 v[16:17], v[2:3], 2, s[4:5]                 // 000000002FD8: D2080010 00110502
	v_add_u32_e32 v2, s8, v2                                   // 000000002FE0: 68040408
	v_lshl_add_u64 v[18:19], v[2:3], 2, s[4:5]                 // 000000002FE4: D2080012 00110502
	v_add_u32_e32 v2, s8, v2                                   // 000000002FEC: 68040408
	v_lshl_add_u64 v[20:21], v[2:3], 2, s[4:5]                 // 000000002FF0: D2080014 00110502
	v_add_u32_e32 v2, s8, v2                                   // 000000002FF8: 68040408
	v_cvt_f64_f32_e32 v[0:1], v28                              // 000000002FFC: 7E00211C
	v_lshl_add_u64 v[22:23], v[2:3], 2, s[4:5]                 // 000000003000: D2080016 00110502
	v_add_u32_e32 v2, s8, v2                                   // 000000003008: 68040408
	v_lshl_add_u64 v[24:25], v[2:3], 2, s[4:5]                 // 00000000300C: D2080018 00110502
	v_add_u32_e32 v2, s8, v2                                   // 000000003014: 68040408
	v_lshl_add_u64 v[26:27], v[2:3], 2, s[4:5]                 // 000000003018: D208001A 00110502
	v_lshl_add_u32 v2, s8, 1, v2                               // 000000003020: D1FD0002 04090208
	s_waitcnt vmcnt(0)                                         // 000000003028: BF8C0F70
	v_readfirstlane_b32 s0, v4                                 // 00000000302C: 7E000504
	s_and_b32 s0, s0, 3                                        // 000000003030: 86008300
	s_setreg_b32 hwreg(HW_REG_MODE, 0, 2), s0                  // 000000003034: B9000801
	v_add_f32_e32 v4, v28, v29                                 // 000000003038: 02083B1C
	s_setreg_b32 hwreg(HW_REG_MODE, 0, 8), s7                  // 00000000303C: B9073801
	v_readfirstlane_b32 s1, v5                                 // 000000003040: 7E020505
	global_store_dword v[10:11], v4, off                       // 000000003044: DC708000 007F040A
	s_setreg_imm32_b32 hwreg(HW_REG_MODE, 4, 2), 0             // 00000000304C: BA000901 00000000
	v_mul_f32_e32 v4, v28, v29                                 // 000000003054: 0A083B1C
	s_setreg_b32 hwreg(HW_REG_MODE, 0, 8), s7                  // 000000003058: B9073801
	v_readfirstlane_b32 s2, v6                                 // 00000000305C: 7E040506
	s_and_b32 s1, s1, 3                                        // 000000003060: 86018301
	global_store_dword v[12:13], v4, off                       // 000000003064: DC708000 007F040C
	s_setreg_b32 hwreg(HW_REG_MODE, 4, 2), s1                  // 00000000306C: B9010901
	v_mul_f32_e32 v4, v28, v29                                 // 000000003070: 0A083B1C
	s_setreg_b32 hwreg(HW_REG_MODE, 0, 8), s7                  // 000000003074: B9073801
	s_and_b32 s2, s2, 0xff                                     // 000000003078: 8602FF02 000000FF
	global_store_dword v[14:15], v4, off                       // 000000003080: DC708000 007F040E
	s_setreg_b32 hwreg(HW_REG_MODE, 0, 8), s2                  // 000000003088: B9023801
	s_getreg_b32 s0, hwreg(HW_REG_MODE, 0, 8)                  // 00000000308C: B8803801
	s_setreg_b32 hwreg(HW_REG_MODE, 0, 8), s7                  // 000000003090: B9073801
	v_readfirstlane_b32 s3, v7                                 // 000000003094: 7E060507
	v_mov_b32_e32 v4, s0                                       // 000000003098: 7E080200
	global_store_dword v[16:17], v4, off                       // 00000000309C: DC708000 007F0410
	s_setreg_imm32_b32 hwreg(HW_REG_MODE, 2, 2), 3             // 0000000030A4: BA000881 00000003
	v_cvt_f16_f32_e32 v4, v28                                  // 0000000030AC: 7E08151C
	s_setreg_b32 hwreg(HW_REG_MODE, 0, 8), s7                  // 0000000030B0: B9073801
	s_nop 0                                                    // 0000000030B4: BF800000
	v_and_b32_e32 v4, 0xffff, v4                               // 0000000030B8: 260808FF 0000FFFF
	global_store_dword v[18:19], v4, off                       // 0000000030C0: DC708000 007F0412
	s_mov_b32 s20, s3                                          // 0000000030C8: BE940003
	s_cmp_eq_u32 s20, 0                                        // 0000000030CC: BF068014
	s_cbranch_scc1 9                                           // 0000000030D0: BF850009 <modes+0x2f8>
	s_setreg_imm32_b32 hwreg(HW_REG_MODE, 0, 2), 3             // 0000000030D4: BA000801 00000003
	s_add_u32 s20, s20, -1                                     // 0000000030DC: 8014C114
	s_cmp_eq_u32 s20, 0                                        // 0000000030E0: BF068014
	s_cbranch_scc1 4                                           // 0000000030E4: BF850004 <modes+0x2f8>
	s_setreg_imm32_b32 hwreg(HW_REG_MODE, 0, 2), 0             // 0000000030E8: BA000801 00000000
	s_add_u32 s20, s20, -1                                     // 0000000030F0: 8014C114
	s_branch 65525                                             // 0000000030F4: BF82FFF5 <modes+0x2cc>
	v_add_f32_e32 v4, v28, v29                                 // 0000000030F8: 02083B1C
	s_setreg_b32 hwreg(HW_REG_MODE, 0, 8), s7                  // 0000000030FC: B9073801
	global_store_dword v[20:21], v4, off                       // 000000003100: DC708000 007F0414
	s_setreg_imm32_b32 hwreg(HW_REG_MODE, 2, 2), 3             // 000000003108: BA000881 00000003
	v_add_f64 v[0:1], v[0:1], v[8:9]                           // 000000003110: D2800000 00021100
	s_setreg_b32 hwreg(HW_REG_MODE, 0, 8), s7                  // 000000003118: B9073801
	global_store_dword v[22:23], v0, off                       // 00000000311C: DC708000 007F0016
	global_store_dword v[24:25], v1, off                       // 000000003124: DC708000 007F0118
	s_setreg_imm32_b32 hwreg(HW_REG_TRAPSTS, 0, 9), 0x1ff      // 00000000312C: BA004003 000001FF
	s_getreg_b32 s0, hwreg(HW_REG_TRAPSTS, 0, 9)               // 000000003134: B8804003
	s_nop 0                                                    // 000000003138: BF800000
	v_mov_b32_e32 v0, s0                                       // 00000000313C: 7E000200
	global_store_dword v[26:27], v0, off                       // 000000003140: DC708000 007F001A
	v_clrexcp                                                  // 000000003148: 7E006A00
	s_getreg_b32 s0, hwreg(HW_REG_TRAPSTS, 0, 9)               // 00000000314C: B8804003
	v_lshl_add_u64 v[0:1], v[2:3], 2, s[4:5]                   // 000000003150: D2080000 00110502
	v_mov_b32_e32 v2, s0                                       // 000000003158: 7E040200
	global_store_dword v[0:1], v2, off                         // 00000000315C: DC708000 007F0200
	s_endpgm                                                   // 000000003164: BF810000
	s_nop 0                                                    // 000000003168: BF800000
	s_nop 0                                                    // 00000000316C: BF800000
	s_nop 0                                                    // 000000003170: BF800000
	s_nop 0                                                    // 000000003174: BF800000
	s_nop 0                                                    // 000000003178: BF800000
	s_nop 0                                                    // 00000000317C: BF800000
	s_nop 0                                                    // 000000003180: BF800000
	s_nop 0                                                    // 000000003184: BF800000
	s_nop 0                                                    // 000000003188: BF800000
	s_nop 0                                                    // 00000000318C: BF800000
	s_nop 0                                                    // 000000003190: BF800000
	s_nop 0                                                    // 000000003194: BF800000
	s_nop 0                                                    // 000000003198: BF800000
	s_nop 0                                                    // 00000000319C: BF800000
	s_nop 0                                                    // 0000000031A0: BF800000
	s_nop 0                                                    // 0000000031A4: BF800000
	s_nop 0                                                    // 0000000031A8: BF800000
	s_nop 0                                                    // 0000000031AC: BF800000
	s_nop 0                                                    // 0000000031B0: BF800000
	s_nop 0                                                    // 0000000031B4: BF800000
	s_nop 0                                                    // 0000000031B8: BF800000
	s_nop 0                                                    // 0000000031BC: BF800000
	s_nop 0                                                    // 0000000031C0: BF800000
	s_nop 0                                                    // 0000000031C4: BF800000
	s_nop 0                                                    // 0000000031C8: BF800000
	s_nop 0                                                    // 0000000031CC: BF800000
	s_nop 0                                                    // 0000000031D0: BF800000
	s_nop 0                                                    // 0000000031D4: BF800000
	s_nop 0                                                    // 0000000031D8: BF800000
	s_nop 0                                                    // 0000000031DC: BF800000
	s_nop 0                                                    // 0000000031E0: BF800000
	s_nop 0                                                    // 0000000031E4: BF800000
	s_nop 0                                                    // 0000000031E8: BF800000
	s_nop 0                                                    // 0000000031EC: BF800000
	s_nop 0                                                    // 0000000031F0: BF800000
	s_nop 0                                                    // 0000000031F4: BF800000
	s_nop 0                                                    // 0000000031F8: BF800000
	s_nop 0                                                    // 0000000031FC: BF800000

0000000000003200 <control_gfx950>:
	s_load_dwordx4 s[8:11], s[0:1], 0x0                        // 000000003200: C00A0200 00000000
	s_load_dwordx2 s[12:13], s[0:1], 0x10                      // 000000003208: C0060300 00000010
	v_lshlrev_b32_e32 v2, 2, v0                                // 000000003210: 24040082
	v_mov_b32_e32 v3, 0                                        // 000000003214: 7E060280
	v_cmp_eq_u32_e32 vcc, 0, v0                                // 000000003218: 7D940080
	s_waitcnt lgkmcnt(0)                                       // 00000000321C: BF8CC07F
	global_load_dword v4, v2, s[10:11]                         // 000000003220: DC508000 040A0002
	v_lshl_add_u64 v[0:1], s[8:9], 0, v[2:3]                   // 000000003228: D2080000 04090008
	s_load_dwordx2 s[14:15], s[12:13], 0x0                     // 000000003230: C0060386 00000000
	s_waitcnt vmcnt(0)                                         // 000000003238: BF8C0F70
	v_mov_b32_e32 v5, v4                                       // 00000000323C: 7E0A0304
	s_waitcnt lgkmcnt(0)                                       // 000000003240: BF8CC07F
	s_getreg_b32 s11, hwreg(HW_REG_MODE, 29, 3)                // 000000003244: B88B1741
	s_mov_b64 s[40:41], exec                                   // 000000003248: BEA8017E
	s_cbranch_i_fork s[14:15], 4                               // 00000000324C: B80E0004
	v_mul_lo_u32 v5, v5, 3                                     // 000000003250: D2850005 00010705
	s_cbranch_join s11                                         // 000000003258: BE802E0B
	s_branch 3                                                 // 00000000325C: BF820003 <control_gfx950+0x6c>
	v_add_u32_e32 v5, 0x64, v5                                 // 000000003260: 680A0AFF 00000064
	s_cbranch_join s11                                         // 000000003268: BE802E0B
	s_mov_b64 exec, s[40:41]                                   // 00000000326C: BEFE0128
	s_getreg_b32 s10, hwreg(HW_REG_MODE, 29, 3)                // 000000003270: B88A1741
	global_store_dword v2, v5, s[8:9]                          // 000000003274: DC708000 00080502
	s_and_saveexec_b64 s[2:3], vcc                             // 00000000327C: BE82206A
	s_cbranch_execz 11                                         // 000000003280: BF88000B <control_gfx950+0xb0>
	v_mov_b32_e32 v2, s11                                      // 000000003284: 7E04020B
	v_mov_b32_e32 v5, 0xbad                                    // 000000003288: 7E0A02FF 00000BAD
	v_mov_b32_e32 v6, s10                                      // 000000003290: 7E0C020A
	v_cmp_eq_u32_e64 s[0:1], s10, v2                           // 000000003294: D0CA0000 0002040A
	s_nop 1                                                    // 00000000329C: BF800001
	v_cndmask_b32_e64 v2, v5, v6, s[0:1]                       // 0000000032A0: D1000002 00020D05
	global_store_dword v3, v2, s[8:9] offset:1024              // 0000000032A8: DC708400 00080203
	s_or_b64 exec, exec, s[2:3]                                // 0000000032B0: 87FE027E
	global_load_dwordx2 v[2:3], v3, s[12:13] offset:8          // 0000000032B4: DC548008 020C0003
	s_waitcnt vmcnt(0)                                         // 0000000032BC: BF8C0F70
	v_readfirstlane_b32 s14, v2                                // 0000000032C0: 7E1C0502
	v_mov_b32_e32 v2, v4                                       // 0000000032C4: 7E040304
	v_readfirstlane_b32 s15, v3                                // 0000000032C8: 7E1E0503
	s_getreg_b32 s11, hwreg(HW_REG_MODE, 29, 3)                // 0000000032CC: B88B1741
	s_mov_b64 s[40:41], exec                                   // 0000000032D0: BEA8017E
	s_getpc_b64 s[42:43]                                       // 0000000032D4: BEAA1C00
	s_add_u32 s42, s42, 32                                     // 0000000032D8: 802AFF2A 00000020
	s_addc_u32 s43, s43, 0                                     // 0000000032E0: 822B802B
	s_cbranch_g_fork s[14:15], s[42:43]                        // 0000000032E4: 94802A0E
	v_mul_lo_u32 v2, v2, 3                                     // 0000000032E8: D2850002 00010702
	s_cbranch_join s11                                         // 0000000032F0: BE802E0B
	s_branch 3                                                 // 0000000032F4: BF820003 <control_gfx950+0x104>
	v_add_u32_e32 v2, 0x64, v2                                 // 0000000032F8: 680404FF 00000064
	s_cbranch_join s11                                         // 000000003300: BE802E0B
	s_mov_b64 exec, s[40:41]                                   // 000000003304: BEFE0128
	s_getreg_b32 s10, hwreg(HW_REG_MODE, 29, 3)                // 000000003308: B88A1741
	global_store_dword v[0:1], v2, off offset:256              // 00000000330C: DC708100 007F0200
	s_and_saveexec_b64 s[2:3], vcc                             // 000000003314: BE82206A
	s_cbranch_execz 12                                         // 000000003318: BF88000C <control_gfx950+0x14c>
	v_mov_b32_e32 v3, s11                                      // 00000000331C: 7E06020B
	v_mov_b32_e32 v5, 0xbad                                    // 000000003320: 7E0A02FF 00000BAD
	v_mov_b32_e32 v6, s10                                      // 000000003328: 7E0C020A
	v_cmp_eq_u32_e64 s[0:1], s10, v3                           // 00000000332C: D0CA0000 0002060A
	v_mov_b32_e32 v2, 0                                        // 000000003334: 7E040280
	s_nop 0                                                    // 000000003338: BF800000
	v_cndmask_b32_e64 v3, v5, v6, s[0:1]                       // 00000000333C: D1000003 00020D05
	global_store_dword v2, v3, s[8:9] offset:1028              // 000000003344: DC708404 00080302
	s_or_b64 exec, exec, s[2:3]                                // 00000000334C: 87FE027E
	v_mov_b32_e32 v2, 0                                        // 000000003350: 7E040280
	global_load_dwordx2 v[6:7], v2, s[12:13] offset:16         // 000000003354: DC548010 060C0002
	v_mov_b32_e32 v3, v4                                       // 00000000335C: 7E060304
	s_waitcnt vmcnt(0)                                         // 000000003360: BF8C0F70
	v_readfirstlane_b32 s15, v7                                // 000000003364: 7E1E0507
	v_readfirstlane_b32 s14, v6                                // 000000003368: 7E1C0506
	s_getreg_b32 s11, hwreg(HW_REG_MODE, 29, 3)                // 00000000336C: B88B1741
	s_mov_b64 s[40:41], exec                                   // 000000003370: BEA8017E
	s_cbranch_i_fork s[14:15], 4                               // 000000003374: B80E0004
	v_mul_lo_u32 v3, v3, 3                                     // 000000003378: D2850003 00010703
	s_cbranch_join s11                                         // 000000003380: BE802E0B
	s_branch 3                                                 // 000000003384: BF820003 <control_gfx950+0x194>
	v_add_u32_e32 v3, 0x64, v3                                 // 000000003388: 680606FF 00000064
	s_cbranch_join s11                                         // 000000003390: BE802E0B
	s_mov_b64 exec, s[40:41]                                   // 000000003394: BEFE0128
	s_getreg_b32 s10, hwreg(HW_REG_MODE, 29, 3)                // 000000003398: B88A1741
	global_store_dword v[0:1], v3, off offset:512              // 00000000339C: DC708200 007F0300
	s_and_saveexec_b64 s[2:3], vcc                             // 0000000033A4: BE82206A
	s_cbranch_execz 11                                         // 0000000033A8: BF88000B <control_gfx950+0x1d8>
	v_mov_b32_e32 v3, s11                                      // 0000000033AC: 7E06020B
	v_mov_b32_e32 v5, 0xbad                                    // 0000000033B0: 7E0A02FF 00000BAD
	v_mov_b32_e32 v6, s10                                      // 0000000033B8: 7E0C020A
	v_cmp_eq_u32_e64 s[0:1], s10, v3                           // 0000000033BC: D0CA0000 0002060A
	s_nop 1                                                    // 0000000033C4: BF800001
	v_cndmask_b32_e64 v3, v5, v6, s[0:1]                       // 0000000033C8: D1000003 00020D05
	global_store_dword v2, v3, s[8:9] offset:1032              // 0000000033D0: DC708408 00080302
	s_or_b64 exec, exec, s[2:3]                                // 0000000033D8: 87FE027E
	global_load_dwordx2 v[2:3], v2, s[12:13] offset:24         // 0000000033DC: DC548018 020C0002
	s_waitcnt vmcnt(0)                                         // 0000000033E4: BF8C0F70
	v_readfirstlane_b32 s14, v2                                // 0000000033E8: 7E1C0502
	v_mov_b32_e32 v2, v4                                       // 0000000033EC: 7E040304
	v_readfirstlane_b32 s15, v3                                // 0000000033F0: 7E1E0503
	s_getreg_b32 s11, hwreg(HW_REG_MODE, 29, 3)                // 0000000033F4: B88B1741
	s_mov_b64 s[40:41], exec                                   // 0000000033F8: BEA8017E
	s_getpc_b64 s[42:43]                                       // 0000000033FC: BEAA1C00
	s_add_u32 s42, s42, 32                                     // 000000003400: 802AFF2A 00000020
	s_addc_u32 s43, s43, 0                                     // 000000003408: 822B802B
	s_cbranch_g_fork s[14:15], s[42:43]                        // 00000000340C: 94802A0E
	v_mul_lo_u32 v2, v2, 3                                     // 000000003410: D2850002 00010702
	s_cbranch_join s11                                         // 000000003418: BE802E0B
	s_branch 3                                                 // 00000000341C: BF820003 <control_gfx950+0x22c>
	v_add_u32_e32 v2, 0x64, v2                                 // 000000003420: 680404FF 00000064
	s_cbranch_join s11                                         // 000000003428: BE802E0B
	s_mov_b64 exec, s[40:41]                                   // 00000000342C: BEFE0128
	s_getreg_b32 s10, hwreg(HW_REG_MODE, 29, 3)                // 000000003430: B88A1741
	global_store_dword v[0:1], v2, off offset:768              // 000000003434: DC708300 007F0200
	s_and_saveexec_b64 s[0:1], vcc                             // 00000000343C: BE80206A
	s_cbranch_execz 10                                         // 000000003440: BF88000A <control_gfx950+0x26c>
	v_mov_b32_e32 v3, s11                                      // 000000003444: 7E06020B
	v_mov_b32_e32 v5, 0xbad                                    // 000000003448: 7E0A02FF 00000BAD
	v_mov_b32_e32 v6, s10                                      // 000000003450: 7E0C020A
	v_cmp_eq_u32_e32 vcc, s10, v3                              // 000000003454: 7D94060A
	v_mov_b32_e32 v2, 0                                        // 000000003458: 7E040280
	s_nop 0                                                    // 00000000345C: BF800000
	v_cndmask_b32_e32 v3, v5, v6, vcc                          // 000000003460: 00060D05
	global_store_dword v2, v3, s[8:9] offset:1036              // 000000003464: DC70840C 00080302
	s_or_b64 exec, exec, s[0:1]                                // 00000000346C: 87FE007E
	v_mov_b32_e32 v2, 0                                        // 000000003470: 7E040280
	global_load_dword v2, v2, s[12:13] offset:32               // 000000003474: DC508020 020C0002
	s_mov_b32 s0, 1                                            // 00000000347C: BE800081
	v_mov_b32_e32 v3, 7                                        // 000000003480: 7E060287
	v_mov_b32_e32 v5, 7                                        // 000000003484: 7E0A0287
	s_waitcnt vmcnt(0)                                         // 000000003488: BF8C0F70
	v_readfirstlane_b32 s1, v2                                 // 00000000348C: 7E020502
	s_and_b32 s1, s1, 3                                        // 000000003490: 86018301
	v_mov_b32_e32 v40, v4                                      // 000000003494: 7E500304
	v_add_u32_e32 v41, 1, v4                                   // 000000003498: 68520881
	v_add_u32_e32 v42, 2, v4                                   // 00000000349C: 68540882
	v_add_u32_e32 v43, 3, v4                                   // 0000000034A0: 68560883
	s_set_gpr_idx_on s0, gpr_idx(DST)                          // 0000000034A4: BF110800
	s_set_gpr_idx_idx s1                                       // 0000000034A8: BE803201
	s_set_gpr_idx_mode gpr_idx(SRC0)                           // 0000000034AC: BF9D0001
	v_mov_b32_e32 v2, v40                                      // 0000000034B0: 7E040328
	s_set_gpr_idx_off                                          // 0000000034B4: BF9C0000
	global_store_dword v[0:1], v2, off offset:1040             // 0000000034B8: DC708410 007F0200
	v_mov_b32_e32 v40, v4                                      // 0000000034C0: 7E500304
	v_add_u32_e32 v41, 1, v4                                   // 0000000034C4: 68520881
	v_add_u32_e32 v42, 2, v4                                   // 0000000034C8: 68540882
	v_add_u32_e32 v43, 3, v4                                   // 0000000034CC: 68560883
	s_set_gpr_idx_on 3, gpr_idx(SRC0)                          // 0000000034D0: BF110183
	v_mov_b32_e32 v2, v40                                      // 0000000034D4: 7E040328
	s_set_gpr_idx_off                                          // 0000000034D8: BF9C0000
	global_store_dword v[0:1], v2, off offset:1808             // 0000000034DC: DC708710 007F0200
	s_getpc_b64 s[42:43]                                       // 0000000034E4: BEAA1C00
	s_add_u32 s42, s42, 20                                     // 0000000034E8: 802AFF2A 00000014
	s_addc_u32 s43, s43, 0                                     // 0000000034F0: 822B802B
	s_rfe_b64 s[42:43]                                         // 0000000034F4: BE801F2A
	v_mov_b32_e32 v5, 9                                        // 0000000034F8: 7E0A0289
	global_store_dword v[0:1], v5, off offset:1296             // 0000000034FC: DC708510 007F0500
	s_setkill 0                                                // 000000003504: BF8B0000
	s_sethalt 0                                                // 000000003508: BF8D0000
	s_sleep 1                                                  // 00000000350C: BF8E0001
	s_cbranch_cdbguser 1                                       // 000000003510: BF980001 <control_gfx950+0x318>
	s_branch 1                                                 // 000000003514: BF820001 <control_gfx950+0x31c>
	v_mov_b32_e32 v3, 9                                        // 000000003518: 7E060289
	global_store_dword v[0:1], v3, off offset:1552             // 00000000351C: DC708610 007F0300
	s_endpgm                                                   // 000000003524: BF810000
	s_nop 0                                                    // 000000003528: BF800000
	s_nop 0                                                    // 00000000352C: BF800000
	s_nop 0                                                    // 000000003530: BF800000
	s_nop 0                                                    // 000000003534: BF800000
	s_nop 0                                                    // 000000003538: BF800000
	s_nop 0                                                    // 00000000353C: BF800000
	s_nop 0                                                    // 000000003540: BF800000
	s_nop 0                                                    // 000000003544: BF800000
	s_nop 0                                                    // 000000003548: BF800000
	s_nop 0                                                    // 00000000354C: BF800000
	s_nop 0                                                    // 000000003550: BF800000
	s_nop 0                                                    // 000000003554: BF800000
	s_nop 0                                                    // 000000003558: BF800000
	s_nop 0                                                    // 00000000355C: BF800000
	s_nop 0                                                    // 000000003560: BF800000
	s_nop 0                                                    // 000000003564: BF800000
	s_nop 0                                                    // 000000003568: BF800000
	s_nop 0                                                    // 00000000356C: BF800000
	s_nop 0                                                    // 000000003570: BF800000
	s_nop 0                                                    // 000000003574: BF800000
	s_nop 0                                                    // 000000003578: BF800000
	s_nop 0                                                    // 00000000357C: BF800000
	s_nop 0                                                    // 000000003580: BF800000
	s_nop 0                                                    // 000000003584: BF800000
	s_nop 0                                                    // 000000003588: BF800000
	s_nop 0                                                    // 00000000358C: BF800000
	s_nop 0                                                    // 000000003590: BF800000
	s_nop 0                                                    // 000000003594: BF800000
	s_nop 0                                                    // 000000003598: BF800000
	s_nop 0                                                    // 00000000359C: BF800000
	s_nop 0                                                    // 0000000035A0: BF800000
	s_nop 0                                                    // 0000000035A4: BF800000
	s_nop 0                                                    // 0000000035A8: BF800000
	s_nop 0                                                    // 0000000035AC: BF800000
	s_nop 0                                                    // 0000000035B0: BF800000
	s_nop 0                                                    // 0000000035B4: BF800000
	s_nop 0                                                    // 0000000035B8: BF800000
	s_nop 0                                                    // 0000000035BC: BF800000
	s_nop 0                                                    // 0000000035C0: BF800000
	s_nop 0                                                    // 0000000035C4: BF800000
	s_nop 0                                                    // 0000000035C8: BF800000
	s_nop 0                                                    // 0000000035CC: BF800000
	s_nop 0                                                    // 0000000035D0: BF800000
	s_nop 0                                                    // 0000000035D4: BF800000
	s_nop 0                                                    // 0000000035D8: BF800000
	s_nop 0                                                    // 0000000035DC: BF800000
	s_nop 0                                                    // 0000000035E0: BF800000
	s_nop 0                                                    // 0000000035E4: BF800000
	s_nop 0                                                    // 0000000035E8: BF800000
	s_nop 0                                                    // 0000000035EC: BF800000
	s_nop 0                                                    // 0000000035F0: BF800000
	s_nop 0                                                    // 0000000035F4: BF800000
	s_nop 0                                                    // 0000000035F8: BF800000
	s_nop 0                                                    // 0000000035FC: BF800000

0000000000003600 <scratch_gfx950>:
	s_load_dwordx2 s[12:13], s[0:1], 0x10                      // 000000003600: C0060300 00000010
	v_mul_u32_u24_e32 v1, 0x3e8, v0                            // 000000003608: 100200FF 000003E8
	v_cmp_eq_u32_e32 vcc, 0, v0                                // 000000003610: 7D940080
	s_waitcnt lgkmcnt(0)                                       // 000000003614: BF8CC07F
	s_load_dwordx8 s[4:11], s[12:13], 0x0                      // 000000003618: C00E0106 00000000
	s_load_dwordx2 s[2:3], s[0:1], 0x0                         // 000000003620: C0060080 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000003628: BF8CC07F
	s_lshl_b32 s1, s10, 2                                      // 00000000362C: 8E01820A
	s_lshl_b32 s0, s8, 2                                       // 000000003630: 8E008208
	s_addk_i32 s1, 0x100                                       // 000000003634: B7010100
	v_add_u32_e64 v40, v1, 0                                   // 000000003638: D1340028 00010101
	v_add_u32_e64 v41, v1, 1                                   // 000000003640: D1340029 00010301
	v_add_u32_e64 v42, v1, 2                                   // 000000003648: D134002A 00010501
	v_add_u32_e64 v43, v1, 3                                   // 000000003650: D134002B 00010701
	scratch_store_dwordx4 off, v[40:43], off                   // 000000003658: DC7C4000 007F2800
	s_waitcnt vmcnt(0)                                         // 000000003660: BF8C0F70
	s_mov_b32 s20, s4                                          // 000000003664: BE940004
	s_mov_b32 s21, s5                                          // 000000003668: BE950005
	s_mov_b32 s22, s6                                          // 00000000366C: BE960006
	s_mov_b32 s23, s7                                          // 000000003670: BE970007
	s_mov_b32 s24, s0                                          // 000000003674: BE980000
	s_mov_b32 s25, 0                                           // 000000003678: BE990080
	s_scratch_store_dwordx4 s[20:23], s[24:25], 0x0            // 00000000367C: C05E050C 00000000
	s_mov_b32 s24, s1                                          // 000000003684: BE980001
	s_mov_b32 s26, s9                                          // 000000003688: BE9A0009
	s_scratch_store_dword s26, s[24:25], 0x0                   // 00000000368C: C056068C 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000003694: BF8CC07F
	scratch_load_dwordx4 v[40:43], off, off                    // 000000003698: DC5C4000 287F0000
	s_waitcnt vmcnt(0)                                         // 0000000036A0: BF8C0F70
	v_mov_b32_e32 v2, v40                                      // 0000000036A4: 7E040328
	v_mov_b32_e32 v3, v41                                      // 0000000036A8: 7E060329
	v_mov_b32_e32 v4, v42                                      // 0000000036AC: 7E08032A
	v_mov_b32_e32 v5, v43                                      // 0000000036B0: 7E0A032B
	v_lshlrev_b32_e32 v1, 4, v0                                // 0000000036B4: 24020084
	global_store_dwordx4 v1, v[2:5], s[2:3]                    // 0000000036B8: DC7C8000 00020201
	s_lshl_b32 s8, s11, 2                                      // 0000000036C0: 8E08820B
	s_add_u32 s24, s8, 0x200                                   // 0000000036C4: 8018FF08 00000200
	s_mov_b32 s25, 0                                           // 0000000036CC: BE990080
	s_mov_b32 s26, 1                                           // 0000000036D0: BE9A0081
	s_scratch_load_dwordx4 s[20:23], s[24:25], s26             // 0000000036D4: C01C050C 0000001A
	s_sub_u32 s24, s24, 0x200                                  // 0000000036DC: 8098FF18 00000200
	s_scratch_load_dwordx2 s[28:29], s[24:25], 0x300           // 0000000036E4: C01A070C 00000300
	s_waitcnt lgkmcnt(0)                                       // 0000000036EC: BF8CC07F
	s_mov_b32 s7, s20                                          // 0000000036F0: BE870014
	s_mov_b32 s6, s21                                          // 0000000036F4: BE860015
	s_mov_b32 s5, s22                                          // 0000000036F8: BE850016
	s_mov_b32 s4, s23                                          // 0000000036FC: BE840017
	s_mov_b32 s1, s28                                          // 000000003700: BE81001C
	s_mov_b32 s0, s29                                          // 000000003704: BE80001D
	s_and_saveexec_b64 s[8:9], vcc                             // 000000003708: BE88206A
	s_cbranch_execz 12                                         // 00000000370C: BF88000C <scratch_gfx950+0x140>
	v_mov_b32_e32 v4, 0                                        // 000000003710: 7E080280
	v_mov_b32_e32 v0, s7                                       // 000000003714: 7E000207
	v_mov_b32_e32 v1, s6                                       // 000000003718: 7E020206
	v_mov_b32_e32 v2, s5                                       // 00000000371C: 7E040205
	v_mov_b32_e32 v3, s4                                       // 000000003720: 7E060204
	global_store_dwordx4 v4, v[0:3], s[2:3] offset:1024        // 000000003724: DC7C8400 00020004
	s_nop 1                                                    // 00000000372C: BF800001
	v_mov_b32_e32 v0, s1                                       // 000000003730: 7E000201
	v_mov_b32_e32 v1, s0                                       // 000000003734: 7E020200
	global_store_dwordx2 v4, v[0:1], s[2:3] offset:1040        // 000000003738: DC748410 00020004
	s_endpgm                                                   // 000000003740: BF810000
	s_nop 0                                                    // 000000003744: BF800000
	s_nop 0                                                    // 000000003748: BF800000
	s_nop 0                                                    // 00000000374C: BF800000
	s_nop 0                                                    // 000000003750: BF800000
	s_nop 0                                                    // 000000003754: BF800000
	s_nop 0                                                    // 000000003758: BF800000
	s_nop 0                                                    // 00000000375C: BF800000
	s_nop 0                                                    // 000000003760: BF800000
	s_nop 0                                                    // 000000003764: BF800000
	s_nop 0                                                    // 000000003768: BF800000
	s_nop 0                                                    // 00000000376C: BF800000
	s_nop 0                                                    // 000000003770: BF800000
	s_nop 0                                                    // 000000003774: BF800000
	s_nop 0                                                    // 000000003778: BF800000
	s_nop 0                                                    // 00000000377C: BF800000
	s_nop 0                                                    // 000000003780: BF800000
	s_nop 0                                                    // 000000003784: BF800000
	s_nop 0                                                    // 000000003788: BF800000
	s_nop 0                                                    // 00000000378C: BF800000
	s_nop 0                                                    // 000000003790: BF800000
	s_nop 0                                                    // 000000003794: BF800000
	s_nop 0                                                    // 000000003798: BF800000
	s_nop 0                                                    // 00000000379C: BF800000
	s_nop 0                                                    // 0000000037A0: BF800000
	s_nop 0                                                    // 0000000037A4: BF800000
	s_nop 0                                                    // 0000000037A8: BF800000
	s_nop 0                                                    // 0000000037AC: BF800000
	s_nop 0                                                    // 0000000037B0: BF800000
	s_nop 0                                                    // 0000000037B4: BF800000
	s_nop 0                                                    // 0000000037B8: BF800000
	s_nop 0                                                    // 0000000037BC: BF800000
	s_nop 0                                                    // 0000000037C0: BF800000
	s_nop 0                                                    // 0000000037C4: BF800000
	s_nop 0                                                    // 0000000037C8: BF800000
	s_nop 0                                                    // 0000000037CC: BF800000
	s_nop 0                                                    // 0000000037D0: BF800000
	s_nop 0                                                    // 0000000037D4: BF800000
	s_nop 0                                                    // 0000000037D8: BF800000
	s_nop 0                                                    // 0000000037DC: BF800000
	s_nop 0                                                    // 0000000037E0: BF800000
	s_nop 0                                                    // 0000000037E4: BF800000
	s_nop 0                                                    // 0000000037E8: BF800000
	s_nop 0                                                    // 0000000037EC: BF800000
	s_nop 0                                                    // 0000000037F0: BF800000
	s_nop 0                                                    // 0000000037F4: BF800000
	s_nop 0                                                    // 0000000037F8: BF800000
	s_nop 0                                                    // 0000000037FC: BF800000

0000000000003800 <gpr_index_gfx950>:
	s_load_dwordx2 s[2:3], s[0:1], 0x0                         // 000000003800: C0060080 00000000
	s_load_dwordx2 s[4:5], s[0:1], 0x10                        // 000000003808: C0060100 00000010
	v_mul_u32_u24_e32 v4, 0x64, v0                             // 000000003810: 100800FF 00000064
	v_lshlrev_b32_e32 v0, 2, v0                                // 000000003818: 24000082
	v_mov_b32_e32 v1, 0                                        // 00000000381C: 7E020280
	s_waitcnt lgkmcnt(0)                                       // 000000003820: BF8CC07F
	v_lshl_add_u64 v[2:3], s[2:3], 0, v[0:1]                   // 000000003824: D2080002 04010002
	s_add_u32 s0, s4, 4                                        // 00000000382C: 80008404
	s_addc_u32 s1, s5, 0                                       // 000000003830: 82018005
	s_mov_b32 s4, 0                                            // 000000003834: BE840080
	s_mov_b64 s[2:3], 0                                        // 000000003838: BE820180
	s_movk_i32 s5, 0x1000                                      // 00000000383C: B0051000
	global_load_dwordx2 v[6:7], v1, s[0:1] offset:-4           // 000000003840: DC549FFC 06000001
	s_and_b32 s6, s4, 1                                        // 000000003848: 86068104
	s_add_i32 s4, s4, 1                                        // 00000000384C: 81048104
	v_lshl_add_u64 v[8:9], v[2:3], 0, s[2:3]                   // 000000003850: D2080008 00090102
	v_add_co_u32_e32 v10, vcc, s5, v8                          // 000000003858: 32141005
	s_waitcnt vmcnt(0)                                         // 00000000385C: BF8C0F70
	v_readfirstlane_b32 s7, v6                                 // 000000003860: 7E0E0506
	v_readfirstlane_b32 s8, v7                                 // 000000003864: 7E100507
	s_and_b32 s7, s7, 1                                        // 000000003868: 86078107
	v_mov_b32_e32 v40, v4                                      // 00000000386C: 7E500304
	v_add_u32_e32 v41, 1, v4                                   // 000000003870: 68520881
	v_add_u32_e32 v42, 2, v4                                   // 000000003874: 68540882
	v_add_u32_e32 v43, 3, v4                                   // 000000003878: 68560883
	v_add_u32_e32 v44, 4, v4                                   // 00000000387C: 68580884
	v_add_u32_e32 v45, 5, v4                                   // 000000003880: 685A0885
	v_add_u32_e32 v46, 6, v4                                   // 000000003884: 685C0886
	v_add_u32_e32 v47, 7, v4                                   // 000000003888: 685E0887
	s_mov_b32 m0, s8                                           // 00000000388C: BEFC0008
	s_setreg_b32 hwreg(HW_REG_MODE, 27, 1), s7                 // 000000003890: B90706C1
	v_mov_b32_e32 v40, v41                                     // 000000003894: 7E500329
	s_setreg_imm32_b32 hwreg(HW_REG_MODE, 27, 1), 0            // 000000003898: BA0006C1 00000000
	v_mov_b32_e32 v0, v40                                      // 0000000038A0: 7E000328
	v_mov_b32_e32 v5, v41                                      // 0000000038A4: 7E0A0329
	v_mov_b32_e32 v6, v42                                      // 0000000038A8: 7E0C032A
	v_mov_b32_e32 v7, v43                                      // 0000000038AC: 7E0E032B
	v_mov_b32_e32 v12, v44                                     // 0000000038B0: 7E18032C
	v_mov_b32_e32 v13, v45                                     // 0000000038B4: 7E1A032D
	v_mov_b32_e32 v14, v46                                     // 0000000038B8: 7E1C032E
	v_mov_b32_e32 v15, v47                                     // 0000000038BC: 7E1E032F
	v_addc_co_u32_e32 v11, vcc, 0, v9, vcc                     // 0000000038C0: 38161280
	v_mov_b32_e32 v40, v4                                      // 0000000038C4: 7E500304
	v_add_u32_e32 v41, 1, v4                                   // 0000000038C8: 68520881
	v_add_u32_e32 v42, 2, v4                                   // 0000000038CC: 68540882
	v_add_u32_e32 v43, 3, v4                                   // 0000000038D0: 68560883
	v_add_u32_e32 v44, 4, v4                                   // 0000000038D4: 68580884
	v_add_u32_e32 v45, 5, v4                                   // 0000000038D8: 685A0885
	v_add_u32_e32 v46, 6, v4                                   // 0000000038DC: 685C0886
	v_add_u32_e32 v47, 7, v4                                   // 0000000038E0: 685E0887
	s_setreg_imm32_b32 hwreg(HW_REG_MODE, 27, 1), 1            // 0000000038E4: BA0006C1 00000001
	s_mov_b32 m0, s8                                           // 0000000038EC: BEFC0008
	v_mov_b32_e32 v40, v41                                     // 0000000038F0: 7E500329
	s_set_gpr_idx_off                                          // 0000000038F4: BF9C0000
	v_mov_b32_e32 v16, v40                                     // 0000000038F8: 7E200328
	v_mov_b32_e32 v17, v41                                     // 0000000038FC: 7E220329
	v_mov_b32_e32 v18, v42                                     // 000000003900: 7E24032A
	v_mov_b32_e32 v19, v43                                     // 000000003904: 7E26032B
	v_mov_b32_e32 v20, v44                                     // 000000003908: 7E28032C
	v_mov_b32_e32 v21, v45                                     // 00000000390C: 7E2A032D
	v_mov_b32_e32 v22, v46                                     // 000000003910: 7E2C032E
	v_mov_b32_e32 v23, v47                                     // 000000003914: 7E2E032F
	s_nop 0                                                    // 000000003918: BF800000
	v_mov_b32_e32 v40, v4                                      // 00000000391C: 7E500304
	v_add_u32_e32 v41, 1, v4                                   // 000000003920: 68520881
	v_add_u32_e32 v42, 2, v4                                   // 000000003924: 68540882
	v_add_u32_e32 v43, 3, v4                                   // 000000003928: 68560883
	v_add_u32_e32 v44, 4, v4                                   // 00000000392C: 68580884
	v_add_u32_e32 v45, 5, v4                                   // 000000003930: 685A0885
	v_add_u32_e32 v46, 6, v4                                   // 000000003934: 685C0886
	v_add_u32_e32 v47, 7, v4                                   // 000000003938: 685E0887
	s_mov_b32 m0, s8                                           // 00000000393C: BEFC0008
	s_setreg_b32 hwreg(HW_REG_MODE, 27, 1), s7                 // 000000003940: B90706C1
	s_cmp_eq_u32 s6, 1                                         // 000000003944: BF068106
	s_cbranch_scc1 2                                           // 000000003948: BF850002 <gpr_index_gfx950+0x154>
	s_setreg_imm32_b32 hwreg(HW_REG_MODE, 27, 1), 0            // 00000000394C: BA0006C1 00000000
	v_mov_b32_e32 v40, v41                                     // 000000003954: 7E500329
	s_setreg_imm32_b32 hwreg(HW_REG_MODE, 27, 1), 0            // 000000003958: BA0006C1 00000000
	v_mov_b32_e32 v24, v40                                     // 000000003960: 7E300328
	v_mov_b32_e32 v25, v41                                     // 000000003964: 7E320329
	v_mov_b32_e32 v26, v42                                     // 000000003968: 7E34032A
	v_mov_b32_e32 v27, v43                                     // 00000000396C: 7E36032B
	v_mov_b32_e32 v28, v44                                     // 000000003970: 7E38032C
	v_mov_b32_e32 v29, v45                                     // 000000003974: 7E3A032D
	v_mov_b32_e32 v30, v46                                     // 000000003978: 7E3C032E
	v_mov_b32_e32 v31, v47                                     // 00000000397C: 7E3E032F
	s_add_u32 s2, s2, 0x1800                                   // 000000003980: 8002FF02 00001800
	s_addc_u32 s3, s3, 0                                       // 000000003988: 82038003
	s_add_u32 s0, s0, 8                                        // 00000000398C: 80008800
	s_addc_u32 s1, s1, 0                                       // 000000003990: 82018001
	s_cmpk_eq_i32 s2, 0x6000                                   // 000000003994: B1026000
	global_store_dword v[8:9], v0, off                         // 000000003998: DC708000 007F0008
	global_store_dword v[8:9], v5, off offset:256              // 0000000039A0: DC708100 007F0508
	global_store_dword v[8:9], v6, off offset:512              // 0000000039A8: DC708200 007F0608
	global_store_dword v[8:9], v7, off offset:768              // 0000000039B0: DC708300 007F0708
	global_store_dword v[8:9], v12, off offset:1024            // 0000000039B8: DC708400 007F0C08
	global_store_dword v[8:9], v13, off offset:1280            // 0000000039C0: DC708500 007F0D08
	global_store_dword v[8:9], v14, off offset:1536            // 0000000039C8: DC708600 007F0E08
	global_store_dword v[8:9], v15, off offset:1792            // 0000000039D0: DC708700 007F0F08
	global_store_dword v[8:9], v16, off offset:2048            // 0000000039D8: DC708800 007F1008
	global_store_dword v[8:9], v17, off offset:2304            // 0000000039E0: DC708900 007F1108
	global_store_dword v[8:9], v18, off offset:2560            // 0000000039E8: DC708A00 007F1208
	global_store_dword v[8:9], v19, off offset:2816            // 0000000039F0: DC708B00 007F1308
	global_store_dword v[8:9], v20, off offset:3072            // 0000000039F8: DC708C00 007F1408
	global_store_dword v[8:9], v21, off offset:3328            // 000000003A00: DC708D00 007F1508
	global_store_dword v[8:9], v22, off offset:3584            // 000000003A08: DC708E00 007F1608
	global_store_dword v[8:9], v23, off offset:3840            // 000000003A10: DC708F00 007F1708
	global_store_dword v[10:11], v24, off                      // 000000003A18: DC708000 007F180A
	global_store_dword v[10:11], v25, off offset:256           // 000000003A20: DC708100 007F190A
	global_store_dword v[10:11], v26, off offset:512           // 000000003A28: DC708200 007F1A0A
	global_store_dword v[10:11], v27, off offset:768           // 000000003A30: DC708300 007F1B0A
	global_store_dword v[10:11], v28, off offset:1024          // 000000003A38: DC708400 007F1C0A
	global_store_dword v[10:11], v29, off offset:1280          // 000000003A40: DC708500 007F1D0A
	global_store_dword v[10:11], v30, off offset:1536          // 000000003A48: DC708600 007F1E0A
	global_store_dword v[10:11], v31, off offset:1792          // 000000003A50: DC708700 007F1F0A
	s_cbranch_scc0 65401                                       // 000000003A58: BF84FF79 <gpr_index_gfx950+0x40>
	s_endpgm                                                   // 000000003A5C: BF810000
	s_nop 0                                                    // 000000003A60: BF800000
	s_nop 0                                                    // 000000003A64: BF800000
	s_nop 0                                                    // 000000003A68: BF800000
	s_nop 0                                                    // 000000003A6C: BF800000
	s_nop 0                                                    // 000000003A70: BF800000
	s_nop 0                                                    // 000000003A74: BF800000
	s_nop 0                                                    // 000000003A78: BF800000
	s_nop 0                                                    // 000000003A7C: BF800000
	s_nop 0                                                    // 000000003A80: BF800000
	s_nop 0                                                    // 000000003A84: BF800000
	s_nop 0                                                    // 000000003A88: BF800000
	s_nop 0                                                    // 000000003A8C: BF800000
	s_nop 0                                                    // 000000003A90: BF800000
	s_nop 0                                                    // 000000003A94: BF800000
	s_nop 0                                                    // 000000003A98: BF800000
	s_nop 0                                                    // 000000003A9C: BF800000
	s_nop 0                                                    // 000000003AA0: BF800000
	s_nop 0                                                    // 000000003AA4: BF800000
	s_nop 0                                                    // 000000003AA8: BF800000
	s_nop 0                                                    // 000000003AAC: BF800000
	s_nop 0                                                    // 000000003AB0: BF800000
	s_nop 0                                                    // 000000003AB4: BF800000
	s_nop 0                                                    // 000000003AB8: BF800000
	s_nop 0                                                    // 000000003ABC: BF800000
	s_nop 0                                                    // 000000003AC0: BF800000
	s_nop 0                                                    // 000000003AC4: BF800000
	s_nop 0                                                    // 000000003AC8: BF800000
	s_nop 0                                                    // 000000003ACC: BF800000
	s_nop 0                                                    // 000000003AD0: BF800000
	s_nop 0                                                    // 000000003AD4: BF800000
	s_nop 0                                                    // 000000003AD8: BF800000
	s_nop 0                                                    // 000000003ADC: BF800000
	s_nop 0                                                    // 000000003AE0: BF800000
	s_nop 0                                                    // 000000003AE4: BF800000
	s_nop 0                                                    // 000000003AE8: BF800000
	s_nop 0                                                    // 000000003AEC: BF800000
	s_nop 0                                                    // 000000003AF0: BF800000
	s_nop 0                                                    // 000000003AF4: BF800000
	s_nop 0                                                    // 000000003AF8: BF800000
	s_nop 0                                                    // 000000003AFC: BF800000

0000000000003b00 <mode_restore_gfx950>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000003B00: C00A0100 00000000
	v_lshlrev_b32_e32 v1, 2, v0                                // 000000003B08: 24020082
	s_getreg_b32 s2, hwreg(HW_REG_MODE)                        // 000000003B0C: B882F801
	s_load_dwordx2 s[0:1], s[0:1], 0x10                        // 000000003B10: C0060000 00000010
	v_lshlrev_b32_e32 v8, 4, v0                                // 000000003B18: 24100084
	s_waitcnt lgkmcnt(0)                                       // 000000003B1C: BF8CC07F
	global_load_dword v6, v1, s[6:7]                           // 000000003B20: DC508000 06060001
	global_load_dwordx4 v[2:5], v8, s[6:7] offset:256          // 000000003B28: DC5C8100 02060008
	global_load_dword v7, v1, s[0:1]                           // 000000003B30: DC508000 07000001
	global_load_dword v9, v1, s[6:7] offset:1280               // 000000003B38: DC508500 09060001
	v_lshlrev_b32_e32 v0, 3, v0                                // 000000003B40: 24000083
	s_setreg_b32 hwreg(HW_REG_MODE), s2                        // 000000003B44: B902F801
	s_waitcnt vmcnt(1)                                         // 000000003B48: BF8C0F71
	v_mfma_f32_16x16x4_f32 v[2:5], v6, v7, v[2:5]              // 000000003B4C: D3C50002 040A0F06
	s_waitcnt vmcnt(0)                                         // 000000003B54: BF8C0F70
	v_cvt_pk_f32_fp8_e32 v[6:7], v9                            // 000000003B58: 7E0CAD09
	s_nop 7                                                    // 000000003B5C: BF800007
	global_store_dwordx4 v8, v[2:5], s[4:5]                    // 000000003B60: DC7C8000 00040208
	global_store_dwordx2 v0, v[6:7], s[4:5] offset:1024        // 000000003B68: DC748400 00040600
	s_endpgm                                                   // 000000003B70: BF810000
	s_nop 0                                                    // 000000003B74: BF800000
	s_nop 0                                                    // 000000003B78: BF800000
	s_nop 0                                                    // 000000003B7C: BF800000
	s_nop 0                                                    // 000000003B80: BF800000
	s_nop 0                                                    // 000000003B84: BF800000
	s_nop 0                                                    // 000000003B88: BF800000
	s_nop 0                                                    // 000000003B8C: BF800000
	s_nop 0                                                    // 000000003B90: BF800000
	s_nop 0                                                    // 000000003B94: BF800000
	s_nop 0                                                    // 000000003B98: BF800000
	s_nop 0                                                    // 000000003B9C: BF800000
	s_nop 0                                                    // 000000003BA0: BF800000
	s_nop 0                                                    // 000000003BA4: BF800000
	s_nop 0                                                    // 000000003BA8: BF800000
	s_nop 0                                                    // 000000003BAC: BF800000
	s_nop 0                                                    // 000000003BB0: BF800000
	s_nop 0                                                    // 000000003BB4: BF800000
	s_nop 0                                                    // 000000003BB8: BF800000
	s_nop 0                                                    // 000000003BBC: BF800000
	s_nop 0                                                    // 000000003BC0: BF800000
	s_nop 0                                                    // 000000003BC4: BF800000
	s_nop 0                                                    // 000000003BC8: BF800000
	s_nop 0                                                    // 000000003BCC: BF800000
	s_nop 0                                                    // 000000003BD0: BF800000
	s_nop 0                                                    // 000000003BD4: BF800000
	s_nop 0                                                    // 000000003BD8: BF800000
	s_nop 0                                                    // 000000003BDC: BF800000
	s_nop 0                                                    // 000000003BE0: BF800000
	s_nop 0                                                    // 000000003BE4: BF800000
	s_nop 0                                                    // 000000003BE8: BF800000
	s_nop 0                                                    // 000000003BEC: BF800000
	s_nop 0                                                    // 000000003BF0: BF800000
	s_nop 0                                                    // 000000003BF4: BF800000
	s_nop 0                                                    // 000000003BF8: BF800000
	s_nop 0                                                    // 000000003BFC: BF800000

0000000000003c00 <atomics_gfx950>:
	s_load_dwordx4 s[4:7], s[0:1], 0x0                         // 000000003C00: C00A0100 00000000
	s_load_dwordx2 s[8:9], s[0:1], 0x10                        // 000000003C08: C0060200 00000010
	v_cmp_gt_u32_e32 vcc, 8, v0                                // 000000003C10: 7D980088
	s_and_saveexec_b64 s[2:3], vcc                             // 000000003C14: BE82206A
	s_cbranch_execz 7                                          // 000000003C18: BF880007 <atomics_gfx950+0x38>
	v_lshlrev_b32_e32 v1, 2, v0                                // 000000003C1C: 24020082
	s_waitcnt lgkmcnt(0)                                       // 000000003C20: BF8CC07F
	global_load_dword v2, v1, s[6:7]                           // 000000003C24: DC508000 02060001
	s_waitcnt vmcnt(0)                                         // 000000003C2C: BF8C0F70
	global_store_dword v1, v2, s[4:5]                          // 000000003C30: DC708000 00040201
	s_or_b64 exec, exec, s[2:3]                                // 000000003C38: 87FE027E
	s_load_dword s16, s[0:1], 0x18                             // 000000003C3C: C0020400 00000018
	v_cmp_eq_u32_e64 s[0:1], 0, v0                             // 000000003C44: D0CA0000 00020080
	s_waitcnt lgkmcnt(0)                                       // 000000003C4C: BF8CC07F
	s_barrier                                                  // 000000003C50: BF8A0000
	s_cmp_lt_i32 s16, 1                                        // 000000003C54: BF048110
	s_cbranch_scc1 49                                          // 000000003C58: BF850031 <atomics_gfx950+0x120>
	s_add_u32 s2, s4, 32                                       // 000000003C5C: 8002A004
	s_addc_u32 s3, s5, 0                                       // 000000003C60: 82038005
	s_add_u32 s6, s8, 4                                        // 000000003C64: 80068408
	s_mov_b32 s17, 0                                           // 000000003C68: BE910080
	s_addc_u32 s7, s9, 0                                       // 000000003C6C: 82078009
	v_mov_b32_e32 v1, 0                                        // 000000003C70: 7E020280
	s_mov_b32 s18, 0                                           // 000000003C74: BE920080
	s_branch 9                                                 // 000000003C78: BF820009 <atomics_gfx950+0xa0>
	s_or_b64 exec, exec, s[8:9]                                // 000000003C7C: 87FE087E
	s_add_i32 s18, s18, 1                                      // 000000003C80: 81128112
	s_add_i32 s17, s17, 2                                      // 000000003C84: 81118211
	s_add_u32 s2, s2, 8                                        // 000000003C88: 80028802
	s_addc_u32 s3, s3, 0                                       // 000000003C8C: 82038003
	s_add_u32 s6, s6, 8                                        // 000000003C90: 80068806
	s_addc_u32 s7, s7, 0                                       // 000000003C94: 82078007
	s_cmp_eq_u32 s16, s18                                      // 000000003C98: BF061210
	s_cbranch_scc1 32                                          // 000000003C9C: BF850020 <atomics_gfx950+0x120>
	global_load_dwordx2 v[2:3], v1, s[6:7] offset:-4           // 000000003CA0: DC549FFC 02060001
	s_and_b32 s8, s17, 6                                       // 000000003CA8: 86088611
	s_lshl_b32 s8, s8, 2                                       // 000000003CAC: 8E088208
	s_add_u32 s8, s4, s8                                       // 000000003CB0: 80080804
	s_addc_u32 s9, s5, 0                                       // 000000003CB4: 82098005
	s_bitcmp1_b32 s18, 2                                       // 000000003CB8: BF0D8212
	s_mov_b64 s[14:15], -1                                     // 000000003CBC: BE8E01C1
	s_waitcnt vmcnt(0)                                         // 000000003CC0: BF8C0F70
	v_readfirstlane_b32 s13, v3                                // 000000003CC4: 7E1A0503
	v_readfirstlane_b32 s12, v2                                // 000000003CC8: 7E180502
	s_cbranch_scc1 5                                           // 000000003CCC: BF850005 <atomics_gfx950+0xe4>
	s_andn2_b64 vcc, exec, s[14:15]                            // 000000003CD0: 89EA0E7E
	s_cbranch_vccz 8                                           // 000000003CD4: BF860008 <atomics_gfx950+0xf8>
	s_and_saveexec_b64 s[8:9], s[0:1]                          // 000000003CD8: BE882000
	s_cbranch_execz 65511                                      // 000000003CDC: BF88FFE7 <atomics_gfx950+0x7c>
	s_branch 11                                                // 000000003CE0: BF82000B <atomics_gfx950+0x110>
	s_mov_b64 s[10:11], s[12:13]                               // 000000003CE4: BE8A010C
	s_atomic_dec_x2 s[10:11], s[8:9], 0x0 glc                  // 000000003CE8: C2B30284 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000003CF0: BF8CC07F
	s_cbranch_execnz 65528                                     // 000000003CF4: BF89FFF8 <atomics_gfx950+0xd8>
	s_mov_b64 s[10:11], s[12:13]                               // 000000003CF8: BE8A010C
	s_atomic_inc_x2 s[10:11], s[8:9], 0x0 glc                  // 000000003CFC: C2AF0284 00000000
	s_waitcnt lgkmcnt(0)                                       // 000000003D04: BF8CC07F
	s_and_saveexec_b64 s[8:9], s[0:1]                          // 000000003D08: BE882000
	s_cbranch_execz 65499                                      // 000000003D0C: BF88FFDB <atomics_gfx950+0x7c>
	v_mov_b64_e32 v[2:3], s[10:11]                             // 000000003D10: 7E04700A
	global_store_dwordx2 v1, v[2:3], s[2:3]                    // 000000003D14: DC748000 00020201
	s_branch 65495                                             // 000000003D1C: BF82FFD7 <atomics_gfx950+0x7c>
	s_and_b32 s9, s5, 0xffff                                   // 000000003D20: 8609FF05 0000FFFF
	s_mov_b32 s11, 0x27000                                     // 000000003D28: BE8B00FF 00027000
	s_mov_b32 s10, 64                                          // 000000003D30: BE8A00C0
	s_mov_b32 s8, s4                                           // 000000003D34: BE880004
	s_mov_b64 s[6:7], 5                                        // 000000003D38: BE860185
	s_mov_b64 s[2:3], s[6:7]                                   // 000000003D3C: BE820106
	s_buffer_atomic_inc_x2 s[2:3], s[8:11], 0x18 glc           // 000000003D40: C1AF0084 00000018
	s_waitcnt lgkmcnt(0)                                       // 000000003D48: BF8CC07F
	s_atc_probe 0, s[4:5], 0x0                                 // 000000003D4C: C09A0002 00000000
	s_atc_probe_buffer 0, s[8:11], 0x0                         // 000000003D54: C09E0004 00000000
	s_dcache_discard s[4:5], 0x0                               // 000000003D5C: C0A20002 00000000
	s_dcache_discard_x2 s[4:5], 0x0                            // 000000003D64: C0A60002 00000000
	s_mov_b64 s[0:1], s[6:7]                                   // 000000003D6C: BE800106
	s_buffer_atomic_dec_x2 s[0:1], s[8:11], 0x18 glc           // 000000003D70: C1B30004 00000018
	s_waitcnt lgkmcnt(0)                                       // 000000003D78: BF8CC07F
	v_cmp_eq_u32_e32 vcc, 0, v0                                // 000000003D7C: 7D940080
	s_and_saveexec_b64 s[6:7], vcc                             // 000000003D80: BE86206A
	s_cbranch_execz 12                                         // 000000003D84: BF88000C <atomics_gfx950+0x1b8>
	s_lshl_b32 s6, s16, 1                                      // 000000003D88: 8E068110
	s_ashr_i32 s7, s6, 31                                      // 000000003D8C: 90079F06
	s_lshl_b64 s[6:7], s[6:7], 2                               // 000000003D90: 8E868206
	s_add_u32 s4, s4, s6                                       // 000000003D94: 80040604
	s_addc_u32 s5, s5, s7                                      // 000000003D98: 82050705
	v_mov_b32_e32 v4, 0                                        // 000000003D9C: 7E080280
	v_mov_b32_e32 v0, s2                                       // 000000003DA0: 7E000202
	v_mov_b32_e32 v1, s3                                       // 000000003DA4: 7E020203
	v_mov_b32_e32 v2, s0                                       // 000000003DA8: 7E040200
	v_mov_b32_e32 v3, s1                                       // 000000003DAC: 7E060201
	global_store_dwordx4 v4, v[0:3], s[4:5] offset:32          // 000000003DB0: DC7C8020 00040004
	s_endpgm                                                   // 000000003DB8: BF810000
	s_nop 0                                                    // 000000003DBC: BF800000
	s_nop 0                                                    // 000000003DC0: BF800000
	s_nop 0                                                    // 000000003DC4: BF800000
	s_nop 0                                                    // 000000003DC8: BF800000
	s_nop 0                                                    // 000000003DCC: BF800000
	s_nop 0                                                    // 000000003DD0: BF800000
	s_nop 0                                                    // 000000003DD4: BF800000
	s_nop 0                                                    // 000000003DD8: BF800000
	s_nop 0                                                    // 000000003DDC: BF800000
	s_nop 0                                                    // 000000003DE0: BF800000
	s_nop 0                                                    // 000000003DE4: BF800000
	s_nop 0                                                    // 000000003DE8: BF800000
	s_nop 0                                                    // 000000003DEC: BF800000
	s_nop 0                                                    // 000000003DF0: BF800000
	s_nop 0                                                    // 000000003DF4: BF800000
	s_nop 0                                                    // 000000003DF8: BF800000
	s_nop 0                                                    // 000000003DFC: BF800000
	s_nop 0                                                    // 000000003E00: BF800000
	s_nop 0                                                    // 000000003E04: BF800000
	s_nop 0                                                    // 000000003E08: BF800000
	s_nop 0                                                    // 000000003E0C: BF800000
	s_nop 0                                                    // 000000003E10: BF800000
	s_nop 0                                                    // 000000003E14: BF800000
	s_nop 0                                                    // 000000003E18: BF800000
	s_nop 0                                                    // 000000003E1C: BF800000
	s_nop 0                                                    // 000000003E20: BF800000
	s_nop 0                                                    // 000000003E24: BF800000
	s_nop 0                                                    // 000000003E28: BF800000
	s_nop 0                                                    // 000000003E2C: BF800000
	s_nop 0                                                    // 000000003E30: BF800000
	s_nop 0                                                    // 000000003E34: BF800000
	s_nop 0                                                    // 000000003E38: BF800000
	s_nop 0                                                    // 000000003E3C: BF800000
	s_nop 0                                                    // 000000003E40: BF800000
	s_nop 0                                                    // 000000003E44: BF800000
	s_nop 0                                                    // 000000003E48: BF800000
	s_nop 0                                                    // 000000003E4C: BF800000
	s_nop 0                                                    // 000000003E50: BF800000
	s_nop 0                                                    // 000000003E54: BF800000
	s_nop 0                                                    // 000000003E58: BF800000
	s_nop 0                                                    // 000000003E5C: BF800000
	s_nop 0                                                    // 000000003E60: BF800000
	s_nop 0                                                    // 000000003E64: BF800000
	s_nop 0                                                    // 000000003E68: BF800000
	s_nop 0                                                    // 000000003E6C: BF800000
	s_nop 0                                                    // 000000003E70: BF800000
	s_nop 0                                                    // 000000003E74: BF800000
	s_nop 0                                                    // 000000003E78: BF800000
	s_nop 0                                                    // 000000003E7C: BF800000
	s_nop 0                                                    // 000000003E80: BF800000
	s_nop 0                                                    // 000000003E84: BF800000
	s_nop 0                                                    // 000000003E88: BF800000
	s_nop 0                                                    // 000000003E8C: BF800000
	s_nop 0                                                    // 000000003E90: BF800000
	s_nop 0                                                    // 000000003E94: BF800000
	s_nop 0                                                    // 000000003E98: BF800000
	s_nop 0                                                    // 000000003E9C: BF800000
	s_nop 0                                                    // 000000003EA0: BF800000
	s_nop 0                                                    // 000000003EA4: BF800000
	s_nop 0                                                    // 000000003EA8: BF800000
	s_nop 0                                                    // 000000003EAC: BF800000
	s_nop 0                                                    // 000000003EB0: BF800000
	s_nop 0                                                    // 000000003EB4: BF800000
	s_nop 0                                                    // 000000003EB8: BF800000
	s_nop 0                                                    // 000000003EBC: BF800000
	s_nop 0                                                    // 000000003EC0: BF800000
	s_nop 0                                                    // 000000003EC4: BF800000
	s_nop 0                                                    // 000000003EC8: BF800000
	s_nop 0                                                    // 000000003ECC: BF800000
	s_nop 0                                                    // 000000003ED0: BF800000
	s_nop 0                                                    // 000000003ED4: BF800000
	s_nop 0                                                    // 000000003ED8: BF800000
	s_nop 0                                                    // 000000003EDC: BF800000
	s_nop 0                                                    // 000000003EE0: BF800000
	s_nop 0                                                    // 000000003EE4: BF800000
	s_nop 0                                                    // 000000003EE8: BF800000
	s_nop 0                                                    // 000000003EEC: BF800000
	s_nop 0                                                    // 000000003EF0: BF800000
	s_nop 0                                                    // 000000003EF4: BF800000
	s_nop 0                                                    // 000000003EF8: BF800000
	s_nop 0                                                    // 000000003EFC: BF800000
	s_nop 0                                                    // 000000003F00: BF800000
	s_nop 0                                                    // 000000003F04: BF800000
	s_nop 0                                                    // 000000003F08: BF800000
	s_nop 0                                                    // 000000003F0C: BF800000
	s_nop 0                                                    // 000000003F10: BF800000
	s_nop 0                                                    // 000000003F14: BF800000
	s_nop 0                                                    // 000000003F18: BF800000
	s_nop 0                                                    // 000000003F1C: BF800000
	s_nop 0                                                    // 000000003F20: BF800000
	s_nop 0                                                    // 000000003F24: BF800000
	s_nop 0                                                    // 000000003F28: BF800000
	s_nop 0                                                    // 000000003F2C: BF800000
	s_nop 0                                                    // 000000003F30: BF800000
	s_nop 0                                                    // 000000003F34: BF800000
	s_nop 0                                                    // 000000003F38: BF800000
	s_nop 0                                                    // 000000003F3C: BF800000
	s_nop 0                                                    // 000000003F40: BF800000
	s_nop 0                                                    // 000000003F44: BF800000
	s_nop 0                                                    // 000000003F48: BF800000
	s_nop 0                                                    // 000000003F4C: BF800000
	s_nop 0                                                    // 000000003F50: BF800000
	s_nop 0                                                    // 000000003F54: BF800000
	s_nop 0                                                    // 000000003F58: BF800000
	s_nop 0                                                    // 000000003F5C: BF800000
	s_nop 0                                                    // 000000003F60: BF800000
	s_nop 0                                                    // 000000003F64: BF800000
	s_nop 0                                                    // 000000003F68: BF800000
	s_nop 0                                                    // 000000003F6C: BF800000
	s_nop 0                                                    // 000000003F70: BF800000
	s_nop 0                                                    // 000000003F74: BF800000
	s_nop 0                                                    // 000000003F78: BF800000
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
	s_nop 0                                                    // 000000004000: BF800000
	s_nop 0                                                    // 000000004004: BF800000
	s_nop 0                                                    // 000000004008: BF800000
	s_nop 0                                                    // 00000000400C: BF800000
	s_nop 0                                                    // 000000004010: BF800000
	s_nop 0                                                    // 000000004014: BF800000
	s_nop 0                                                    // 000000004018: BF800000
	s_nop 0                                                    // 00000000401C: BF800000
	s_nop 0                                                    // 000000004020: BF800000
	s_nop 0                                                    // 000000004024: BF800000
	s_nop 0                                                    // 000000004028: BF800000
	s_nop 0                                                    // 00000000402C: BF800000
	s_nop 0                                                    // 000000004030: BF800000
	s_nop 0                                                    // 000000004034: BF800000
	s_nop 0                                                    // 000000004038: BF800000
	s_nop 0                                                    // 00000000403C: BF800000
	s_nop 0                                                    // 000000004040: BF800000
	s_nop 0                                                    // 000000004044: BF800000
	s_nop 0                                                    // 000000004048: BF800000
	s_nop 0                                                    // 00000000404C: BF800000
	s_nop 0                                                    // 000000004050: BF800000
	s_nop 0                                                    // 000000004054: BF800000
	s_nop 0                                                    // 000000004058: BF800000
	s_nop 0                                                    // 00000000405C: BF800000
	s_nop 0                                                    // 000000004060: BF800000
	s_nop 0                                                    // 000000004064: BF800000
	s_nop 0                                                    // 000000004068: BF800000
	s_nop 0                                                    // 00000000406C: BF800000
	s_nop 0                                                    // 000000004070: BF800000
	s_nop 0                                                    // 000000004074: BF800000
	s_nop 0                                                    // 000000004078: BF800000
	s_nop 0                                                    // 00000000407C: BF800000
	s_nop 0                                                    // 000000004080: BF800000
	s_nop 0                                                    // 000000004084: BF800000
	s_nop 0                                                    // 000000004088: BF800000
	s_nop 0                                                    // 00000000408C: BF800000
	s_nop 0                                                    // 000000004090: BF800000
	s_nop 0                                                    // 000000004094: BF800000
	s_nop 0                                                    // 000000004098: BF800000
	s_nop 0                                                    // 00000000409C: BF800000
	s_nop 0                                                    // 0000000040A0: BF800000
	s_nop 0                                                    // 0000000040A4: BF800000
	s_nop 0                                                    // 0000000040A8: BF800000
	s_nop 0                                                    // 0000000040AC: BF800000
	s_nop 0                                                    // 0000000040B0: BF800000
	s_nop 0                                                    // 0000000040B4: BF800000
	s_nop 0                                                    // 0000000040B8: BF800000
	s_nop 0                                                    // 0000000040BC: BF800000
	s_nop 0                                                    // 0000000040C0: BF800000
	s_nop 0                                                    // 0000000040C4: BF800000
	s_nop 0                                                    // 0000000040C8: BF800000
	s_nop 0                                                    // 0000000040CC: BF800000
	s_nop 0                                                    // 0000000040D0: BF800000
	s_nop 0                                                    // 0000000040D4: BF800000
	s_nop 0                                                    // 0000000040D8: BF800000
	s_nop 0                                                    // 0000000040DC: BF800000
	s_nop 0                                                    // 0000000040E0: BF800000
	s_nop 0                                                    // 0000000040E4: BF800000
	s_nop 0                                                    // 0000000040E8: BF800000
	s_nop 0                                                    // 0000000040EC: BF800000
	s_nop 0                                                    // 0000000040F0: BF800000
	s_nop 0                                                    // 0000000040F4: BF800000
	s_nop 0                                                    // 0000000040F8: BF800000
	s_nop 0                                                    // 0000000040FC: BF800000
	s_nop 0                                                    // 000000004100: BF800000
	s_nop 0                                                    // 000000004104: BF800000
	s_nop 0                                                    // 000000004108: BF800000
	s_nop 0                                                    // 00000000410C: BF800000
	s_nop 0                                                    // 000000004110: BF800000
	s_nop 0                                                    // 000000004114: BF800000
	s_nop 0                                                    // 000000004118: BF800000
	s_nop 0                                                    // 00000000411C: BF800000
	s_nop 0                                                    // 000000004120: BF800000
	s_nop 0                                                    // 000000004124: BF800000
	s_nop 0                                                    // 000000004128: BF800000
	s_nop 0                                                    // 00000000412C: BF800000
	s_nop 0                                                    // 000000004130: BF800000
	s_nop 0                                                    // 000000004134: BF800000
	s_nop 0                                                    // 000000004138: BF800000
	s_nop 0                                                    // 00000000413C: BF800000
	s_nop 0                                                    // 000000004140: BF800000
	s_nop 0                                                    // 000000004144: BF800000
	s_nop 0                                                    // 000000004148: BF800000
	s_nop 0                                                    // 00000000414C: BF800000
	s_nop 0                                                    // 000000004150: BF800000
	s_nop 0                                                    // 000000004154: BF800000
	s_nop 0                                                    // 000000004158: BF800000
	s_nop 0                                                    // 00000000415C: BF800000
	s_nop 0                                                    // 000000004160: BF800000
	s_nop 0                                                    // 000000004164: BF800000
	s_nop 0                                                    // 000000004168: BF800000
	s_nop 0                                                    // 00000000416C: BF800000
	s_nop 0                                                    // 000000004170: BF800000
	s_nop 0                                                    // 000000004174: BF800000
	s_nop 0                                                    // 000000004178: BF800000
	s_nop 0                                                    // 00000000417C: BF800000
	s_nop 0                                                    // 000000004180: BF800000
	s_nop 0                                                    // 000000004184: BF800000
	s_nop 0                                                    // 000000004188: BF800000
	s_nop 0                                                    // 00000000418C: BF800000
	s_nop 0                                                    // 000000004190: BF800000
	s_nop 0                                                    // 000000004194: BF800000
	s_nop 0                                                    // 000000004198: BF800000
	s_nop 0                                                    // 00000000419C: BF800000
	s_nop 0                                                    // 0000000041A0: BF800000
	s_nop 0                                                    // 0000000041A4: BF800000
	s_nop 0                                                    // 0000000041A8: BF800000
	s_nop 0                                                    // 0000000041AC: BF800000
	s_nop 0                                                    // 0000000041B0: BF800000
	s_nop 0                                                    // 0000000041B4: BF800000
	s_nop 0                                                    // 0000000041B8: BF800000
	s_nop 0                                                    // 0000000041BC: BF800000
